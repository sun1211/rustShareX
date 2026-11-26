//! Golden-image store: finds a golden by name, compares, writes failure artefacts and blesses (R3-02).
//!
//! Original: none. Ported from: `$TS packages/core/test/image-effects/` golden helpers.
//!
//! A name is `<effect>/<case>`. It resolves to `fixtures/golden/<effect>/<case>.png` first, then to the case
//! `<case>` of `fixtures/oracle/effects/<category>/<effect>.json` (pixels inline, or only a sha256 when large).

use crate::images::{Diff, ImageError, Rgba, Tolerance, compare_images, decode_png, diff_image, encode_png};
use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};

/// Environment variable that blesses new Rust-only goldens.
pub const BLESS_ENV: &str = "UPDATE_GOLDENS";

/// Why a golden check failed.
#[derive(Debug, thiserror::Error)]
pub enum GoldenError {
    /// The name is not a plain `<effect>/<case>` path.
    #[error("invalid golden name {0:?}: expected <effect>/<case> without dots or separators")]
    BadName(String),
    /// No golden exists for the name (a missing golden is a failure, never a pass).
    #[error("missing golden {name:?}: looked for {png} and an oracle case in {oracle}; bless a Rust-only golden with {BLESS_ENV}=1", png = .png.display(), oracle = .oracle.display())]
    Missing {
        /// The requested name.
        name: String,
        /// The PNG path that was tried.
        png: PathBuf,
        /// The oracle folder that was searched.
        oracle: PathBuf,
    },
    /// A golden file exists but cannot be read or parsed.
    #[error("golden {name:?} is unreadable: {reason}")]
    Unreadable {
        /// The requested name.
        name: String,
        /// What went wrong.
        reason: String,
    },
    /// The golden has another size than the actual image.
    #[error("golden {name:?}: {source}")]
    Size {
        /// The requested name.
        name: String,
        /// The size error.
        source: ImageError,
    },
    /// The pixels are outside the tolerance.
    #[error(
        "golden {name:?} differs: {} of {} pixels beyond delta {} ({:.4}% > allowed {:.4}%), max channel delta {}, first at {:?}, psnr {:.2} dB; wrote {} and {}",
        .diff.differing_pixels, .diff.total_pixels, .tolerance.max_channel_delta,
        .diff.differing_ratio() * 100.0, .tolerance.max_differing_ratio * 100.0,
        .diff.max_channel_delta, .diff.first_difference, .diff.psnr, .actual_path.display(), .diff_path.display()
    )]
    Mismatch {
        /// The requested name.
        name: String,
        /// The measured distance.
        diff: Box<Diff>,
        /// The tolerance that was applied.
        tolerance: Tolerance,
        /// Where the actual image was written.
        actual_path: PathBuf,
        /// Where the diff picture was written.
        diff_path: PathBuf,
    },
    /// The golden only stores a hash and the actual pixels hash differently.
    #[error("golden {name:?} is hash-only and differs: expected sha256 {expected}, actual {actual}; wrote {path}", path = .actual_path.display())]
    HashMismatch {
        /// The requested name.
        name: String,
        /// The stored digest.
        expected: String,
        /// The digest of the actual pixels.
        actual: String,
        /// Where the actual image was written.
        actual_path: PathBuf,
    },
    /// Blessing was requested for a golden owned by the `$TS` oracle, which is never rewritten.
    #[error("refusing to bless {0:?}: it is an oracle golden from $TS")]
    BlessRefused(String),
    /// Writing an artefact failed.
    #[error("cannot write {path}: {reason}", path = .path.display())]
    Io {
        /// The file that could not be written.
        path: PathBuf,
        /// The OS reason.
        reason: String,
    },
}

/// A golden found for a name.
enum Golden {
    /// Full pixels.
    Pixels(Rgba),
    /// Only the size and the sha256 of the raw RGBA bytes.
    Hash { width: u32, height: u32, sha256: String },
}

/// Where goldens are read from and artefacts are written to.
#[derive(Debug, Clone)]
pub struct GoldenStore {
    /// Rust goldens: `<dir>/<effect>/<case>.png`.
    pub golden_dir: PathBuf,
    /// `$TS` oracle effects: `<dir>/<category>/<effect>.json`.
    pub oracle_dir: PathBuf,
    /// Failure artefacts: `<dir>/<name>.{actual,diff}.png`.
    pub out_dir: PathBuf,
    /// Write new Rust-only goldens instead of failing.
    pub bless: bool,
}

impl GoldenStore {
    /// The repository folders; blessing follows the `UPDATE_GOLDENS` environment variable.
    pub fn from_env() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        Self {
            golden_dir: root.join("fixtures/golden"),
            oracle_dir: root.join("fixtures/oracle/effects"),
            out_dir: root.join("target/golden-diff"),
            // Only the literal value 1 blesses, so a stray `UPDATE_GOLDENS=0` cannot rewrite goldens.
            bless: std::env::var(BLESS_ENV).is_ok_and(|v| v == "1"),
        }
    }

    /// Compares `actual` with the golden called `name`.
    pub fn check(&self, name: &str, actual: &Rgba, tolerance: Tolerance) -> Result<(), GoldenError> {
        let (effect, case) = split_name(name)?;
        let png_path = self.golden_dir.join(effect).join(format!("{case}.png"));
        // A Rust PNG golden wins over the oracle.
        let golden = if png_path.is_file() {
            Some(read_png_golden(name, &png_path)?)
        } else {
            self.read_oracle(name, effect, case)?
        };
        // No golden: bless a new Rust-only one when asked, otherwise fail.
        let Some(golden) = golden else {
            return self.bless_or_missing(name, &png_path, actual);
        };
        // Full pixels get a tolerance comparison; a digest gets an exact one.
        match golden {
            Golden::Pixels(expected) => self.check_pixels(name, actual, &expected, tolerance, &png_path),
            Golden::Hash {
                width,
                height,
                sha256,
            } => self.check_hash(name, actual, width, height, &sha256),
        }
    }

    /// The full pixels of the golden `name`; hash-only oracle goldens have none and report as unreadable.
    pub fn load(&self, name: &str) -> Result<Rgba, GoldenError> {
        let (effect, case) = split_name(name)?;
        let png_path = self.golden_dir.join(effect).join(format!("{case}.png"));
        // Same precedence as `check`: the Rust PNG first, then the oracle.
        let golden = if png_path.is_file() {
            Some(read_png_golden(name, &png_path)?)
        } else {
            self.read_oracle(name, effect, case)?
        };
        // Only full pixels can be returned.
        match golden {
            Some(Golden::Pixels(image)) => Ok(image),
            // A digest cannot be turned back into pixels.
            Some(Golden::Hash { .. }) => Err(GoldenError::Unreadable {
                name: name.to_owned(),
                reason: "golden stores only a sha256".to_owned(),
            }),
            None => Err(GoldenError::Missing {
                name: name.to_owned(),
                png: png_path,
                oracle: self.oracle_dir.clone(),
            }),
        }
    }

    /// Writes the new Rust-only golden when blessing, else reports it missing.
    fn bless_or_missing(&self, name: &str, png_path: &Path, actual: &Rgba) -> Result<(), GoldenError> {
        // Without the opt-in a missing golden is an error.
        if !self.bless {
            return Err(GoldenError::Missing {
                name: name.to_owned(),
                png: png_path.to_path_buf(),
                oracle: self.oracle_dir.clone(),
            });
        }
        write_png(png_path, actual)
    }

    /// Compares full pixels; on failure writes the actual and diff pictures.
    fn check_pixels(
        &self,
        name: &str,
        actual: &Rgba,
        expected: &Rgba,
        tolerance: Tolerance,
        png_path: &Path,
    ) -> Result<(), GoldenError> {
        // Equal sizes give a measurement; unequal sizes either re-bless or fail.
        let diff = match compare_images(actual, expected, tolerance) {
            Ok(diff) => diff,
            // A resized Rust golden may be re-blessed; an oracle golden may not.
            Err(_) if self.bless && png_path.is_file() => return write_png(png_path, actual),
            Err(source) => {
                return Err(GoldenError::Size {
                    name: name.to_owned(),
                    source,
                });
            }
        };
        // Within tolerance: nothing to write.
        if diff.within(tolerance) {
            return Ok(());
        }
        // Blessing may replace only a Rust PNG golden, never an oracle one.
        if self.bless && png_path.is_file() {
            return write_png(png_path, actual);
        }
        // Refuse to bless over an oracle golden.
        if self.bless {
            return Err(GoldenError::BlessRefused(name.to_owned()));
        }
        let actual_path = self.out_dir.join(format!("{name}.actual.png"));
        let diff_path = self.out_dir.join(format!("{name}.diff.png"));
        write_png(&actual_path, actual)?;
        // The diff picture is best effort on equal sizes, which compare_images already guaranteed.
        let picture = diff_image(actual, expected, tolerance).map_err(|source| GoldenError::Size {
            name: name.to_owned(),
            source,
        })?;
        write_png(&diff_path, &picture)?;
        Err(GoldenError::Mismatch {
            name: name.to_owned(),
            diff: Box::new(diff),
            tolerance,
            actual_path,
            diff_path,
        })
    }

    /// Compares a hash-only golden: size and digest must match exactly.
    fn check_hash(
        &self,
        name: &str,
        actual: &Rgba,
        width: u32,
        height: u32,
        sha256: &str,
    ) -> Result<(), GoldenError> {
        // Blessing never touches an oracle golden.
        if self.bless {
            return Err(GoldenError::BlessRefused(name.to_owned()));
        }
        // A size difference is reported as such rather than as a hash miss.
        if actual.width() != width || actual.height() != height {
            return Err(GoldenError::Size {
                name: name.to_owned(),
                source: ImageError::SizeMismatch {
                    actual_width: actual.width(),
                    actual_height: actual.height(),
                    expected_width: width,
                    expected_height: height,
                },
            });
        }
        let digest = hex(&Sha256::digest(actual.data()));
        // Equal digest: identical bytes.
        if digest == sha256 {
            return Ok(());
        }
        let actual_path = self.out_dir.join(format!("{name}.actual.png"));
        write_png(&actual_path, actual)?;
        Err(GoldenError::HashMismatch {
            name: name.to_owned(),
            expected: sha256.to_owned(),
            actual: digest,
            actual_path,
        })
    }

    /// Looks the case up in the oracle JSON of any category; `None` when the effect or case is absent.
    fn read_oracle(&self, name: &str, effect: &str, case: &str) -> Result<Option<Golden>, GoldenError> {
        // An effect with no oracle file has no golden here.
        let Some(file) = self.oracle_file(effect) else {
            // Not an error: the caller decides between bless and missing.
            return Ok(None);
        };
        let unreadable = |reason: String| GoldenError::Unreadable {
            name: name.to_owned(),
            reason,
        };
        let text = std::fs::read_to_string(&file).map_err(|e| unreadable(e.to_string()))?;
        let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| unreadable(e.to_string()))?;
        // A case that the effect did not export counts as missing.
        let Some(entry) = json.get("results").and_then(|r| r.get(case)) else {
            return Ok(None);
        };
        let dim = |key: &str| {
            entry
                .get(key)
                .and_then(serde_json::Value::as_u64)
                .and_then(|v| u32::try_from(v).ok())
                .ok_or_else(|| unreadable(format!("case {case} has no numeric {key}")))
        };
        let (width, height) = (dim("width")?, dim("height")?);
        // Inline pixels give a full comparison; otherwise only the digest is known.
        match entry.get("rgba").and_then(serde_json::Value::as_str) {
            Some(b64) => {
                let bytes = base64_decode(b64).ok_or_else(|| unreadable("rgba is not base64".to_owned()))?;
                let image = Rgba::new(width, height, bytes).map_err(|e| unreadable(e.to_string()))?;
                Ok(Some(Golden::Pixels(image)))
            }
            None => {
                let sha256 = entry
                    .get("sha256")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| unreadable(format!("case {case} has neither rgba nor sha256")))?;
                Ok(Some(Golden::Hash {
                    width,
                    height,
                    sha256: sha256.to_owned(),
                }))
            }
        }
    }

    /// `oracle/<category>/<effect>.json`, searching every category folder.
    fn oracle_file(&self, effect: &str) -> Option<PathBuf> {
        let categories = std::fs::read_dir(&self.oracle_dir).ok()?;
        // The first category holding the effect wins; ids are unique across categories.
        categories
            .filter_map(Result::ok)
            .map(|c| c.path().join(format!("{effect}.json")))
            .find(|p| p.is_file())
    }

    /// The 16x12 source picture the oracle fed to `effect`.
    pub fn oracle_source(&self, effect: &str) -> Result<Rgba, GoldenError> {
        // Steps: locate the effect file, parse it, then read the size and base64 pixels of `source`.
        let name = format!("{effect}/source");
        let unreadable = |reason: String| GoldenError::Unreadable {
            name: name.clone(),
            reason,
        };
        let file = self.oracle_file(effect).ok_or_else(|| GoldenError::Missing {
            name: name.clone(),
            png: PathBuf::new(),
            oracle: self.oracle_dir.clone(),
        })?;
        let text = std::fs::read_to_string(&file).map_err(|e| unreadable(e.to_string()))?;
        let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| unreadable(e.to_string()))?;
        let source = json
            .get("source")
            .ok_or_else(|| unreadable("no source".to_owned()))?;
        let dim = |key: &str| {
            source
                .get(key)
                .and_then(serde_json::Value::as_u64)
                .and_then(|v| u32::try_from(v).ok())
                .ok_or_else(|| unreadable(format!("source has no numeric {key}")))
        };
        let b64 = source
            .get("rgba")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| unreadable("source has no rgba".to_owned()))?;
        let bytes = base64_decode(b64).ok_or_else(|| unreadable("source is not base64".to_owned()))?;
        Rgba::new(dim("width")?, dim("height")?, bytes).map_err(|e| unreadable(e.to_string()))
    }
}

/// Splits `<effect>/<case>`; both parts must be plain names.
fn split_name(name: &str) -> Result<(&str, &str), GoldenError> {
    let bad = || GoldenError::BadName(name.to_owned());
    let (effect, case) = name.split_once('/').ok_or_else(bad)?;
    // Each half must be a single normal path component, which also forbids `..` and nested folders.
    let plain = |part: &str| {
        let mut parts = Path::new(part).components();
        matches!(parts.next(), Some(Component::Normal(_))) && parts.next().is_none() && !part.contains('\\')
    };
    // Both halves plain: accept; anything else is a bad name.
    if plain(effect) && plain(case) {
        Ok((effect, case))
    } else {
        Err(bad())
    }
}

/// Reads and decodes a PNG golden.
fn read_png_golden(name: &str, path: &Path) -> Result<Golden, GoldenError> {
    let unreadable = |reason: String| GoldenError::Unreadable {
        name: name.to_owned(),
        reason,
    };
    let bytes = std::fs::read(path).map_err(|e| unreadable(e.to_string()))?;
    let image = decode_png(&bytes).map_err(|e| unreadable(e.to_string()))?;
    Ok(Golden::Pixels(image))
}

/// Writes `image` as a PNG, creating parent folders.
fn write_png(path: &Path, image: &Rgba) -> Result<(), GoldenError> {
    let io = |reason: String| GoldenError::Io {
        path: path.to_path_buf(),
        reason,
    };
    // The folder may not exist yet (first failure or first blessed golden).
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| io(e.to_string()))?;
    }
    let bytes = encode_png(image).map_err(|e| io(e.to_string()))?;
    std::fs::write(path, bytes).map_err(|e| io(e.to_string()))
}

/// Lower-case hex of a digest.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Standard base64 (with or without padding); `None` on any invalid character.
fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut acc = 0u32;
    let mut bits = 0u32;
    // Feed six bits per character and emit a byte whenever eight are available.
    for c in text.bytes() {
        // Map the alphabet character to its six-bit value.
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            // Padding ends the data.
            b'=' => break,
            // Any other character makes the whole text invalid.
            _ => return None,
        };
        acc = (acc << 6) | u32::from(value);
        bits += 6;
        // A full byte is ready: take the top eight bits.
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// Asserts that `$image` matches the golden `$name` (`<effect>/<case>`) within `$tolerance`.
#[macro_export]
macro_rules! assert_golden {
    ($name:expr, $image:expr, $tolerance:expr) => {
        // Panic with the full diagnosis so the test output shows paths and numbers.
        if let Err(error) = $crate::golden::GoldenStore::from_env().check($name, $image, $tolerance) {
            panic!("{error}");
        }
    };
}
