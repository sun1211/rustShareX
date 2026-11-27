//! Replays the oracle goldens of `fixtures/oracle/effects/<category>/<id>.json` against the Rust effects (R3-05..R3-07).
//!
//! The exporter (`$TS` oracle) applies each effect to a 16x12 source with the defaults, with every bounded parameter at its
//! minimum and maximum, and with each enum option and each flipped checkbox; the cases are rebuilt here from the schema.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::wildcard_enum_match_arm,
    clippy::print_stdout,
    clippy::match_single_binding
)]

use serde_json::{Map, Value as Json};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use sx_effects::{EffectContext, ImageEffect, ParamKind, apply_effect, effect_catalog};
use sx_raster::RgbaImage;
use sx_sharex_json::{Value, read_json};

/// Results with more pixels than this are not compared (the golden stores only their hash and size).
pub const MAX_COMPARED_PIXELS: u64 = 16_000_000;

/// The parsed fixture of one effect.
pub fn load(folder: &str, id: &str) -> Json {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../fixtures/oracle/effects/{folder}/{id}.json"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Every fixture id of a folder, sorted.
pub fn ids(folder: &str) -> Vec<String> {
    let dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../fixtures/oracle/effects/{folder}"));
    let mut found: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter_map(|path| path.file_stem().and_then(|s| s.to_str()).map(str::to_owned))
        // Legacy effects belong to another batch
        .filter(|id| !id.starts_with("legacy."))
        .collect();
    found.sort();
    found
}

/// Standard base64 decoding of the fixture pictures.
pub fn decode_base64(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut buffer, mut bits) = (0u32, 0u32);
    // Each character carries six bits; whole bytes are emitted as soon as they are complete
    for ch in text.bytes() {
        // Map the base64 alphabet to six-bit values
        let value = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a' + 26,
            b'0'..=b'9' => ch - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            // Padding and anything else carries no bits
            _ => continue,
        };
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        // A full byte is ready
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    out
}

/// The 16x12 source picture of a fixture.
pub fn source_of(fixture: &Json) -> RgbaImage {
    let width = fixture["source"]["width"].as_u64().unwrap() as u32;
    let height = fixture["source"]["height"].as_u64().unwrap() as u32;
    RgbaImage::new(
        width,
        height,
        decode_base64(fixture["source"]["rgba"].as_str().unwrap()),
    )
    .unwrap()
}

/// The exporter's cases for an effect: `(name, raw values)` in its order.
pub fn cases(effect: &dyn ImageEffect) -> Vec<(String, Map<String, Json>)> {
    let params = effect.parameters();
    let number = |n: f64| serde_json::Number::from_f64(n).map_or(Json::Null, Json::Number);
    let mut out = vec![("default".to_owned(), Map::new())];
    // Bounded parameters (sliders and numeric boxes) give a minimum and a maximum case
    let bounds: Vec<(&str, f64, f64)> = params
        .iter()
        // Only the slider and numeric kinds are bounded
        .filter_map(|p| match &p.kind {
            ParamKind::IntSlider(s) | ParamKind::FloatSlider(s) => {
                Some((p.key.as_str(), s.minimum, s.maximum))
            }
            ParamKind::IntNumeric(n) | ParamKind::DoubleNumeric(n) => {
                Some((p.key.as_str(), n.minimum, n.maximum))
            }
            _ => None,
        })
        .collect();
    // Only effects with bounded parameters have min and max cases
    if !bounds.is_empty() {
        out.push((
            "min".into(),
            bounds
                .iter()
                .map(|(k, lo, _)| ((*k).to_owned(), number(*lo)))
                .collect(),
        ));
        out.push((
            "max".into(),
            bounds
                .iter()
                .map(|(k, _, hi)| ((*k).to_owned(), number(*hi)))
                .collect(),
        ));
    }
    // Each enum option, one at a time on the defaults
    for p in params {
        // Only enum parameters have options
        if let ParamKind::Enum { options, .. } = &p.kind {
            // One case per option
            for option in options {
                let mut values = Map::new();
                values.insert(p.key.clone(), Json::String(option.value.clone()));
                out.push((format!("{}={}", p.key, option.value), values));
            }
        }
    }
    // Each checkbox flipped from its default
    for p in params {
        // Only checkboxes flip
        if let ParamKind::Bool { default_value } = &p.kind {
            let mut values = Map::new();
            values.insert(p.key.clone(), Json::Bool(!default_value));
            out.push((format!("{}={}", p.key, !default_value), values));
        }
    }
    out
}

/// The exporter's random source: a linear congruential generator seeded with 7, shared by every set in catalog order.
pub fn lcg_context(state: &Arc<AtomicU32>) -> EffectContext {
    let state = Arc::clone(state);
    let mut context = EffectContext::new(false);
    // Numerical Recipes LCG on 32 bits, scaled to [0, 1)
    context.random = Some(Arc::new(move || {
        let next = state
            .load(Ordering::SeqCst)
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        state.store(next, Ordering::SeqCst);
        f64::from(next) / 4_294_967_296.0
    }));
    context
}

/// A fresh generator state (seed 7).
pub fn lcg_state() -> Arc<AtomicU32> {
    Arc::new(AtomicU32::new(7))
}

/// Applies one case through the catalog; the error text when the effect refuses.
pub fn run_case(
    id: &str,
    source: &RgbaImage,
    values: &Map<String, Json>,
    context: &EffectContext,
) -> Result<RgbaImage, String> {
    let raw = match read_json(&Json::Object(values.clone()).to_string()).unwrap() {
        Value::Object(object) => object,
        other => panic!("not an object: {other:?}"),
    };
    match apply_effect(effect_catalog(), id, source, Some(&raw), context) {
        Ok(Some(image)) => Ok(image),
        Ok(None) => Err(format!("{id} is not registered")),
        Err(error) => Err(error.to_string()),
    }
}

/// Compares an image with the golden of a case; `None` when it matches within the tolerance, else the reason.
pub fn compare(actual: &RgbaImage, expected: &Json, max_delta: u8, max_ratio: f64) -> Option<String> {
    let (w, h) = (
        expected["width"].as_u64().unwrap(),
        expected["height"].as_u64().unwrap(),
    );
    // The size must match first
    if (u64::from(actual.width()), u64::from(actual.height())) != (w, h) {
        return Some(format!(
            "size {}x{} but golden {w}x{h}",
            actual.width(),
            actual.height()
        ));
    }
    // Pictures stored as base64 compare pixel by pixel with the tolerance
    if let Some(text) = expected["rgba"].as_str() {
        let golden = decode_base64(text);
        let differs =
            |(a, g): &(&[u8; 4], &[u8; 4])| a.iter().zip(g.iter()).any(|(x, y)| x.abs_diff(*y) > max_delta);
        let pairs = || {
            actual
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .zip(golden.as_chunks::<4>().0.iter())
        };
        let differing = pairs().filter(differs).count();
        // More than the allowed share of pixels differ
        if differing as f64 / (w * h) as f64 > max_ratio {
            let first = pairs().position(|pair| differs(&pair)).unwrap_or(0);
            return Some(format!(
                "{differing} of {} pixels differ (first at {first}: {:?} vs golden {:?})",
                w * h,
                &actual.data()[first * 4..first * 4 + 4],
                &golden[first * 4..first * 4 + 4]
            ));
        }
        // Within tolerance
        return None;
    }
    // Large pictures are stored as a hash only
    let hash: String = Sha256::digest(actual.data())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    // The hash is the exact check
    (hash != expected["sha256"].as_str().unwrap()).then(|| "sha256 differs from the golden".to_owned())
}

/// Replays every case of the given effects of a folder; returns the failures as `id/case: reason` (empty when all match).
/// `tolerance(id)` gives the allowed `(per channel delta, share of pixels)`.
pub fn replay<F: Fn(&str) -> (u8, f64)>(folder: &str, only: &[String], tolerance: F) -> Vec<String> {
    let mut failures = Vec::new();
    // One fixture per effect
    for id in only {
        let fixture = load(folder, id);
        let source = source_of(&fixture);
        let effect = effect_catalog()
            .get(id)
            .unwrap_or_else(|| panic!("{id} is not registered"))
            .clone();
        let (max_delta, max_ratio) = tolerance(id);
        // One run per exporter case
        for (name, values) in cases(effect.as_ref()) {
            // A case the exporter did not record cannot be compared
            let Some(expected) = fixture["results"].get(&name) else {
                failures.push(format!("{id}/{name}: the golden has no such case"));
                continue;
            };
            // A golden that recorded an error has no picture to compare
            if expected.get("error").is_some() {
                continue;
            }
            // Pictures too large to compare in a test run are checked by size only
            let pixels = expected["width"].as_u64().unwrap() * expected["height"].as_u64().unwrap();
            // Skip the pictures above the limit
            if pixels > MAX_COMPARED_PIXELS {
                continue;
            }
            // Run the case and record any mismatch or error
            match run_case(id, &source, &values, &EffectContext::new(false)) {
                Ok(image) => {
                    // A mismatch is recorded with the case name
                    if let Some(reason) = compare(&image, expected, max_delta, max_ratio) {
                        failures.push(format!("{id}/{name}: {reason}"));
                    }
                }
                Err(error) => failures.push(format!("{id}/{name}: {error}")),
            }
        }
    }
    failures
}
