//! The frame around the recording: background, padding, corners, shadow, crop and canvas ratio (`Recordly-analysis.md`
//! §5.3, limits cited from `$RL` `projectPersistence.ts` and `projectCropNormalization.ts`).

use crate::read::overlay;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Largest padding of a side when all sides move together, and of left and right always.
const PADDING_MAX: f64 = 100.0;
/// Largest top and bottom padding when the sides are not linked.
const VERTICAL_PADDING_MAX: f64 = 250.0;
/// Smallest side of the crop, as a share of the recording.
const CROP_MIN: f64 = 0.01;
/// The canvas ratios of the list; `native` follows the recording.
const ASPECT_RATIOS: [&str; 8] = ["native", "16:9", "9:16", "1:1", "4:3", "4:5", "16:10", "10:16"];
/// Widest and tallest custom ratio (plan v8 K-07: 1:20 to 20:1).
const CUSTOM_RATIO_LIMIT: f64 = 20.0;

/// Space around the recording, per side.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Padding {
    /// Above.
    pub top: f64,
    /// Below.
    pub bottom: f64,
    /// Left.
    pub left: f64,
    /// Right.
    pub right: f64,
    /// All sides follow the top one.
    pub linked: bool,
}

impl Default for Padding {
    fn default() -> Self {
        Self::all(0.0)
    }
}

impl Padding {
    /// The same space on every side.
    pub fn all(value: f64) -> Self {
        Self {
            top: value,
            bottom: value,
            left: value,
            right: value,
            linked: true,
        }
    }

    /// Reads an object or, from old files, one number for all sides.
    fn read(source: &Value) -> Self {
        // One number was the format before the sides were split
        if let Some(value) = source.as_f64() {
            return Self::all(value.clamp(0.0, PADDING_MAX));
        }
        let raw: Self = overlay(source);
        // Linked sides all take the top value
        if raw.linked {
            return Self::all(raw.top.clamp(0.0, PADDING_MAX));
        }
        Self {
            top: raw.top.clamp(0.0, VERTICAL_PADDING_MAX),
            bottom: raw.bottom.clamp(0.0, VERTICAL_PADDING_MAX),
            left: raw.left.clamp(0.0, PADDING_MAX),
            right: raw.right.clamp(0.0, PADDING_MAX),
            linked: false,
        }
    }
}

/// The visible part of a picture, in shares of its size (0 to 1).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

impl Default for Crop {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        }
    }
}

impl Crop {
    /// The crop kept inside the picture and not empty.
    #[must_use]
    pub fn normalized(self) -> Self {
        // The edge stops short of the far side, so that the smallest crop still fits
        let x = self.x.clamp(0.0, 1.0 - CROP_MIN);
        let y = self.y.clamp(0.0, 1.0 - CROP_MIN);
        Self {
            x,
            y,
            width: self.width.clamp(CROP_MIN, 1.0 - x),
            height: self.height.clamp(CROP_MIN, 1.0 - y),
        }
    }
}

/// Everything around the recording.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameLook {
    /// A colour, a CSS gradient, `builtin:<id>` or the path of a picture.
    pub wallpaper: String,
    /// Shadow of the recording, 0 to 1.
    pub shadow_intensity: f64,
    /// Blur of the background, 0 (off) to 8.
    pub background_blur: f64,
    /// Space around the recording.
    pub padding: Padding,
    /// Corner radius in percent, 0 to 50.
    pub border_radius: f64,
    /// Visible part of the recording.
    pub crop_region: Crop,
    /// `native`, one of the listed ratios or a custom `w:h`.
    pub aspect_ratio: String,
}

impl Default for FrameLook {
    fn default() -> Self {
        Self {
            wallpaper: "linear-gradient(135deg, #1E3A8A, #9333EA)".into(),
            shadow_intensity: 0.5,
            background_blur: 0.0,
            padding: Padding::default(),
            border_radius: 4.0,
            crop_region: Crop::default(),
            aspect_ratio: "native".into(),
        }
    }
}

impl FrameLook {
    /// Reads the group from the editor object.
    pub(crate) fn read(editor: &Value) -> Self {
        let raw: Self = overlay(editor);
        let nested = |key: &str| editor.get(key).unwrap_or(&Value::Null);
        // A ratio outside the list must be a sound custom one
        let aspect_ratio = if aspect_ratio_value(&raw.aspect_ratio, 1.0).is_some() {
            raw.aspect_ratio
        } else {
            "native".into()
        };
        Self {
            wallpaper: raw.wallpaper,
            shadow_intensity: raw.shadow_intensity.clamp(0.0, 1.0),
            background_blur: raw.background_blur.clamp(0.0, 8.0),
            // Read on their own, so that one bad side does not cost the others
            padding: Padding::read(nested("padding")),
            border_radius: raw.border_radius.clamp(0.0, 50.0),
            crop_region: overlay::<Crop>(nested("cropRegion")).normalized(),
            aspect_ratio,
        }
    }
}

/// Width divided by height of a ratio name; `native` is `native_ratio`. `None` for a name that is not a sound ratio.
pub fn aspect_ratio_value(name: &str, native_ratio: f64) -> Option<f64> {
    // The recording's own ratio
    if name == "native" {
        return Some(native_ratio);
    }
    let (width, height) = name.split_once(':')?;
    // Whole numbers only, as the custom fields write them
    let (width, height) = (width.parse::<u32>().ok()?, height.parse::<u32>().ok()?);
    let ratio = f64::from(width) / f64::from(height);
    let sound = width > 0 && height > 0 && (1.0 / CUSTOM_RATIO_LIMIT..=CUSTOM_RATIO_LIMIT).contains(&ratio);
    // The listed ratios are always sound; this also refuses 0:n and n:0
    (ASPECT_RATIOS.contains(&name) || sound).then_some(ratio)
}
