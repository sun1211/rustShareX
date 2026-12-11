//! Capture for the layout audit (plan v3 Stage F, `docs/plan/v3/07-layout-audit.md`): a screenshot of a Rust screen in one
//! theme, written under the name of its Electron baseline (`<id>.<theme>.png`) with a sidecar `<id>.<theme>.json` that
//! says what was photographed. `cargo xtask parity` reads both.
//!
//! Original: none. Ported from: `$TS` `apps/desktop/e2e/support/visual.ts` (`expectBaselines`: switch the theme, wait for the
//! re-render, take the picture of the screen root). The pictures never go into a baseline folder.

use crate::client::Client;
use crate::harness::trigger_job;
use crate::png::{crop, decode_png, encode_png};
use crate::screens::Theme;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What to photograph: a window, or one element of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shot {
    /// The viewport name of the window (`main`, `settings`, `image-combiner`, …).
    pub viewport: String,
    /// The accessibility id of the element to keep when the Electron picture is of that element and not of the window
    /// (a dialog or a panel drawn inside its parent window).
    pub crop_to: Option<String>,
}

impl Shot {
    /// The whole content of the window `viewport`.
    pub fn window(viewport: &str) -> Self {
        Self {
            viewport: viewport.to_owned(),
            crop_to: None,
        }
    }

    /// The element `root` of the window `viewport`.
    pub fn element(viewport: &str, root: &str) -> Self {
        Self {
            viewport: viewport.to_owned(),
            crop_to: Some(root.to_owned()),
        }
    }
}

/// The folder the Rust pictures go to: `SHAREX_PARITY_DIR`, else `target/parity/rust` of the workspace whose app
/// folder is `manifest_dir` (`apps/desktop`).
pub fn rust_dir(manifest_dir: &Path) -> PathBuf {
    // An explicit folder wins, so a run can keep its pictures apart
    if let Some(dir) = std::env::var_os("SHAREX_PARITY_DIR") {
        return PathBuf::from(dir);
    }
    manifest_dir.join("../../target/parity/rust")
}

/// Switches every window to `theme` the way the title-bar toggle does: stop following the system, then pick the theme
/// (`features/domain/main-window/src/theme.rs` `next_theme_settings`, in the document's own spelling), and waits until the windows have drawn again.
pub fn use_theme(client: &mut Client, theme: Theme) -> Result<(), String> {
    // 1. The setting the toggle writes first, so the OS appearance never decides
    trigger_job(
        client,
        "settings.set",
        json!({ "section": "application", "path": "ThemeOptions.UseSystemTheme", "value": false }),
    )?;
    // 2. The theme itself, in the spelling of the stored document
    let name = match theme {
        Theme::Light => "Light",
        Theme::Dark => "Dark",
    };
    trigger_job(
        client,
        "settings.set",
        json!({ "section": "application", "path": "ThemeOptions.Theme", "value": name }),
    )?;
    // A screen that keeps a job running (the region overlay waits for the pointer) never settles: waiting is best effort
    let _ = client.settle(Duration::from_secs(5));
    // 3. The windows restyle on their next frames: give them time before a picture is taken
    std::thread::sleep(Duration::from_millis(600));
    let _ = client.settle(Duration::from_secs(2));
    Ok(())
}

/// The device scale of a picture: 2 when the picture is about twice as wide as the content the window's elements fill
/// (a Retina display), else 1. `max_x` and `max_y` are the largest right and bottom edges of the window's elements in
/// logical points.
pub fn detect_scale(png_width: u32, png_height: u32, max_x: f64, max_y: f64) -> f64 {
    // Without any element bounds nothing says the picture is scaled
    if max_x <= 0.0 || max_y <= 0.0 {
        return 1.0;
    }
    // The picture can never be narrower than the content it shows; roughly double means a 2x display
    let ratio = (f64::from(png_width) / max_x).min(f64::from(png_height) / max_y);
    // 1.6 sits between "content fills the window" (1.0) and "content fills a 2x window" (2.0)
    if ratio > 1.6 { 2.0 } else { 1.0 }
}

/// The largest right and bottom edges of the elements of an inspect reply, in points.
fn extent_of(tree: &Value) -> (f64, f64) {
    let mut extent = (0.0_f64, 0.0_f64);
    // Every element with bounds `[x0, y0, x1, y1]` stretches the extent
    for node in tree["nodes"].as_array().into_iter().flatten() {
        // Containers without bounds take no space of their own
        if let (Some(x1), Some(y1)) = (node["bounds"][2].as_f64(), node["bounds"][3].as_f64()) {
            extent = (extent.0.max(x1), extent.1.max(y1));
        }
    }
    extent
}

/// The bounds `[x0, y0, x1, y1]` (points) of the element with this accessibility id.
fn bounds_of(tree: &Value, id: &str) -> Option<[f64; 4]> {
    let node = tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some(id))?;
    let b = &node["bounds"];
    Some([b[0].as_f64()?, b[1].as_f64()?, b[2].as_f64()?, b[3].as_f64()?])
}

/// Whether the console session is locked (the lock screen is up): a real screen capture then photographs the lock screen's
/// wallpaper and clock instead of the window. Read from `ioreg` (`IOConsoleLocked`); a Mac with no such key is not locked.
pub fn screen_locked() -> bool {
    // `ioreg -a` prints the registry root as an XML property list; no shell is involved
    let Ok(out) = std::process::Command::new("ioreg")
        .args(["-a", "-n", "Root", "-d1"])
        .output()
    else {
        // No `ioreg` (not a Mac): nothing can be locked in this sense
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    // The key is followed by `<true/>` or `<false/>`
    text.split("<key>IOConsoleLocked</key>")
        .nth(1)
        .is_some_and(|rest| rest.trim_start().starts_with("<true/>"))
}

/// Takes the picture of `shot` in `theme`, writes `<dir>/<id>.<theme>.png` and `<id>.<theme>.json`, and returns the
/// sidecar. The only failure is "the screen did not open or could not be photographed"; nothing here looks at layout.
pub fn capture(
    client: &mut Client,
    dir: &Path,
    id: &str,
    theme: Theme,
    shot: &Shot,
) -> Result<Value, String> {
    use_theme(client, theme)?;
    // A locked screen photographs as the lock screen: stop before writing a picture that is not the window
    if screen_locked() {
        return Err(
            "the screen is locked: unlock the Mac and keep it awake (caffeinate -dis), then rerun".to_owned(),
        );
    }
    // The accessibility tree gives the logical size and the element to crop to
    let tree = client.inspect(&shot.viewport)?;
    let bytes = client.screenshot(&shot.viewport)?;
    // The lock screen may have come up while the picture was taken
    if screen_locked() {
        return Err("the screen was locked while the picture was taken: nothing was written".to_owned());
    }
    let window = decode_png(&bytes)?;
    let (max_x, max_y) = extent_of(&tree);
    let scale = detect_scale(window.width(), window.height(), max_x, max_y);
    // The Electron picture of an element: keep only that element of the window picture
    let (picture, origin) = match &shot.crop_to {
        // No element: the whole window content
        None => (bytes, [0.0, 0.0]),
        Some(root) => {
            let [x0, y0, x1, y1] = bounds_of(&tree, root)
                .ok_or_else(|| format!("`{root}` has no bounds in `{}`", shot.viewport))?;
            // Points to picture pixels
            let kept = crop(
                &window,
                (x0 * scale).round() as u32,
                (y0 * scale).round() as u32,
                ((x1 - x0) * scale).round() as u32,
                ((y1 - y0) * scale).round() as u32,
            )?;
            (encode_png(&kept)?, [x0, y0])
        }
    };
    let kept = decode_png(&picture)?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // `<id>.<theme>` + the extension: the id and the theme are part of the name, so no `with_extension`
    let stem = format!("{id}.{}", theme.name());
    std::fs::write(dir.join(format!("{stem}.png")), &picture).map_err(|e| e.to_string())?;
    // The sidecar: what was photographed and at which scale, so the report can say "logical px"
    let meta = json!({
        "id": id,
        "theme": theme.name(),
        "viewport": shot.viewport,
        "crop_to": shot.crop_to,
        "crop_origin": origin,
        "png": [kept.width(), kept.height()],
        "scale": scale,
        "logical": [f64::from(kept.width()) / scale, f64::from(kept.height()) / scale],
        "elements": tree["nodes"].as_array().map_or(0, Vec::len),
    });
    std::fs::write(
        dir.join(format!("{stem}.json")),
        serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(meta)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture as wide as its content is 1x; one twice as wide is 2x; a window with no bounds is 1x.
    #[test]
    fn scale_is_two_only_when_the_picture_is_twice_the_content() {
        assert_eq!(detect_scale(900, 720, 900.0, 720.0), 1.0);
        assert_eq!(detect_scale(1800, 1440, 899.0, 718.0), 2.0);
        assert_eq!(detect_scale(900, 720, 0.0, 0.0), 1.0);
    }

    /// Bounds are found by id, and a node without an id or without bounds is skipped.
    #[test]
    fn bounds_and_extent_come_from_the_tree() {
        let tree = json!({"nodes": [
            {"id": null, "bounds": null},
            {"id": "a", "bounds": [1.0, 2.0, 30.0, 40.0]},
            {"id": "b", "bounds": [5.0, 6.0, 50.0, 20.0]},
        ]});
        assert_eq!(bounds_of(&tree, "a"), Some([1.0, 2.0, 30.0, 40.0]));
        assert_eq!(bounds_of(&tree, "missing"), None);
        assert_eq!(extent_of(&tree), (50.0, 40.0));
    }
}
