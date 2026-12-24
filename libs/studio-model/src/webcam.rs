//! The webcam bubble (`Recordly-analysis.md` §5.3, defaults and limits cited from `$RL` `types.ts` and
//! `projectWebcamNormalization.ts`).

use crate::frame::Crop;
use crate::read::{overlay, round_ms};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Files without this number used a roundness that belonged to the shape.
const ROUNDNESS_VERSION: u32 = 1;
/// Roundness of a new bubble and of files older than [`ROUNDNESS_VERSION`].
const DEFAULT_ROUNDNESS: f64 = 20.0;
/// Smallest and largest side, in percent.
const SIDE: (f64, f64) = (10.0, 100.0);

/// Outline of the bubble.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WebcamShape {
    /// Round.
    Circle,
    /// A square with soft corners.
    Squircle,
    /// Straight sides.
    Rectangle,
}

/// Edge of the bubble.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WebcamFrame {
    /// A sharp edge.
    Standard,
    /// An edge that fades out.
    SoftBlur,
}

/// Where the bubble sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WebcamPosition {
    /// Top left.
    TopLeft,
    /// Top, middle.
    TopCenter,
    /// Top right.
    TopRight,
    /// Left, middle.
    CenterLeft,
    /// Middle.
    Center,
    /// Right, middle.
    CenterRight,
    /// Bottom left.
    BottomLeft,
    /// Bottom, middle.
    BottomCenter,
    /// Bottom right.
    BottomRight,
    /// At `position_x` and `position_y`.
    Custom,
}

/// A stretch of recording time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeRange {
    /// Start.
    #[serde(deserialize_with = "round_ms")]
    pub start_ms: i64,
    /// End.
    #[serde(deserialize_with = "round_ms")]
    pub end_ms: i64,
}

/// The webcam bubble.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Webcam {
    /// Show it.
    pub enabled: bool,
    /// The webcam recording.
    pub source_path: Option<String>,
    /// How much later than the screen the webcam started.
    #[serde(deserialize_with = "round_ms")]
    pub time_offset_ms: i64,
    /// Outline.
    pub shape: WebcamShape,
    /// Edge.
    pub preview_frame: WebcamFrame,
    /// Recording times with a webcam picture; `None` is always.
    pub visible_ranges: Option<Vec<TimeRange>>,
    /// Start again when the webcam recording ends.
    #[serde(rename = "loop")]
    pub repeat: bool,
    /// Like in a mirror.
    pub mirror: bool,
    /// Visible part of the webcam picture.
    pub crop_region: Crop,
    /// Where it sits.
    pub position_preset: WebcamPosition,
    /// Horizontal place for [`WebcamPosition::Custom`], 0 to 1.
    pub position_x: f64,
    /// Vertical place for [`WebcamPosition::Custom`], 0 to 1.
    pub position_y: f64,
    /// Width, 10 to 100.
    pub width: f64,
    /// Height, 10 to 100.
    pub height: f64,
    /// Shrink while the camera zooms in.
    pub react_to_zoom: bool,
    /// Corner roundness, 0 to 100.
    pub roundness: f64,
    /// Version of `roundness`.
    pub roundness_version: u32,
    /// Shadow, 0 to 1.
    pub shadow: f64,
    /// Space to the canvas edge, 0 to 96.
    pub margin: f64,
}

impl Default for Webcam {
    fn default() -> Self {
        Self {
            enabled: false,
            source_path: None,
            time_offset_ms: 0,
            shape: WebcamShape::Circle,
            preview_frame: WebcamFrame::SoftBlur,
            visible_ranges: None,
            repeat: false,
            mirror: true,
            crop_region: Crop::default(),
            position_preset: WebcamPosition::BottomRight,
            position_x: 1.0,
            position_y: 1.0,
            width: 50.0,
            height: 50.0,
            react_to_zoom: true,
            roundness: DEFAULT_ROUNDNESS,
            roundness_version: ROUNDNESS_VERSION,
            shadow: 0.2,
            margin: 24.0,
        }
    }
}

impl Webcam {
    /// Reads the group from the editor object.
    pub(crate) fn read(editor: &Value) -> Self {
        // A project without a webcam has the defaults of a new one
        let Some(source) = editor.get("webcam").filter(|webcam| webcam.is_object()) else {
            return Self::default();
        };
        let raw: Self = overlay(source);
        let has = |key: &str| source.get(key).is_some_and(|value| !value.is_null());
        // One size for both sides was the format before width and height
        let size = source.get("size").and_then(Value::as_f64);
        let side = |key: &str, value: f64| {
            // The side's own value wins over the old common size
            let value = if has(key) { value } else { size.unwrap_or(value) };
            value.clamp(SIDE.0, SIDE.1)
        };
        Self {
            // Old files without a shape were drawn as a squircle
            shape: if has("shape") {
                raw.shape
            } else {
                WebcamShape::Squircle
            },
            // Before the version number the value meant something else
            roundness: if source.get("roundnessVersion").and_then(Value::as_u64) == Some(1) {
                raw.roundness.clamp(0.0, 100.0)
            } else {
                DEFAULT_ROUNDNESS
            },
            roundness_version: ROUNDNESS_VERSION,
            visible_ranges: raw.visible_ranges.map(|ranges| {
                let sound = |range: &TimeRange| range.start_ms >= 0 && range.end_ms > range.start_ms;
                ranges.into_iter().filter(sound).collect()
            }),
            crop_region: overlay::<Crop>(source.get("cropRegion").unwrap_or(&Value::Null)).normalized(),
            position_x: raw.position_x.clamp(0.0, 1.0),
            position_y: raw.position_y.clamp(0.0, 1.0),
            width: side("width", raw.width),
            height: side("height", raw.height),
            shadow: raw.shadow.clamp(0.0, 1.0),
            margin: raw.margin.clamp(0.0, 96.0),
            ..raw
        }
    }
}
