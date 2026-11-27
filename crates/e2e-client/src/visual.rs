//! Visual baselines (`$TS` `support/visual.ts`): a screen is compared with its committed picture per OS and theme.

use crate::png::decode_png;
use crate::screens::Theme;
use std::path::{Path, PathBuf};

/// At most this share of pixels may differ (anti-aliasing and font smoothing differ between machines).
pub const MAX_DIFFERENT_SHARE: f64 = 0.002;
/// A channel may differ by this much before the pixel counts as different.
pub const CHANNEL_TOLERANCE: u8 = 8;

/// The baseline folder name of an OS (`std::env::consts::OS`): `mac`, `win` or `linux`.
pub fn visual_os(os: &str) -> &'static str {
    match os {
        "macos" => "mac",
        "windows" => "win",
        _ => "linux",
    }
}

/// Share of pixels that differ by more than the channel tolerance, or 1 when the sizes differ.
pub fn difference_share(a: &[u8], b: &[u8]) -> Result<f64, String> {
    let (first, second) = (decode_png(a)?, decode_png(b)?);
    // Different sizes can never match
    if first.width() != second.width() || first.height() != second.height() {
        return Ok(1.0);
    }
    // A pixel differs when any of R, G or B moved more than the tolerance (alpha is not compared, as in `$TS`)
    let different = first
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(second.data().as_chunks::<4>().0.iter())
        .filter(|(p, q)| (0..3).any(|c| p[c].abs_diff(q[c]) > CHANNEL_TOLERANCE))
        .count();
    Ok(different as f64 / (f64::from(first.width()) * f64::from(first.height())))
}

/// What a run may do with baselines (`UPDATE_BASELINES`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Update {
    /// Compare only; a missing baseline fails.
    Off,
    /// Write a missing baseline.
    Missing,
    /// Also overwrite a differing baseline (after an intended layout change; review the diff).
    All,
}

impl Update {
    /// Reads the value of `UPDATE_BASELINES` (`1` or `all`).
    pub fn from_env(value: Option<&str>) -> Self {
        match value {
            Some("1") => Self::Missing,
            Some("all") => Self::All,
            _ => Self::Off,
        }
    }
}

/// Compares `actual` with `<root>/<os>/<name>.<theme>.png`; returns a message when it differs (`None` = same).
pub fn compare_baseline(
    root: &Path,
    os: &str,
    name: &str,
    theme: Theme,
    actual: &[u8],
    update: Update,
) -> Result<Option<String>, String> {
    let folder: PathBuf = root.join(visual_os(os));
    let file = folder.join(format!("{name}.{}.png", theme.name()));
    // 1. No baseline yet: write it when asked to, fail otherwise
    if !file.exists() {
        // Only an explicit update run may create a baseline
        if update == Update::Off {
            return Ok(Some(format!(
                "No baseline {}; run with UPDATE_BASELINES=1",
                file.display()
            )));
        }
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        std::fs::write(&file, actual).map_err(|e| e.to_string())?;
        // A baseline that was just written or overwritten counts as the same picture
        return Ok(None);
    }
    // 2. Within tolerance is the same picture
    let share = difference_share(&std::fs::read(&file).map_err(|e| e.to_string())?, actual)?;
    // Close enough: the baseline holds
    if share <= MAX_DIFFERENT_SHARE {
        return Ok(None);
    }
    // An explicit overwrite run replaces a picture that changed on purpose
    if update == Update::All {
        std::fs::write(&file, actual).map_err(|e| e.to_string())?;
        return Ok(None);
    }
    // 3. A real difference keeps the new picture next to the baseline for review
    let kept = folder.join(format!("{name}.{}.actual.png", theme.name()));
    std::fs::write(&kept, actual).map_err(|e| e.to_string())?;
    Ok(Some(format!(
        "{name} ({}) differs from its baseline in {:.2}% of pixels",
        theme.name(),
        share * 100.0
    )))
}
