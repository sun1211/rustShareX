//! The controls of the inspectors as a table: each one shows and changes one stored value. Ranges and names of the choices follow
//! `$RL` `settings/*.tsx`.
//!
//! Original: none (deviation X19, plan v8 U-34).

use crate::Tool;
use serde_json::{Map, Value, json};

/// How a value is changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ControlKind {
    /// A number between two bounds: lowest, highest, step, unit.
    Slider(f64, f64, f64, &'static str),
    /// On or off.
    Switch,
    /// One of some names: the stored one and the key of its text.
    Choice(&'static [(&'static str, &'static str)]),
    /// A colour, `#RRGGBB`.
    Color,
}

/// When a control is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// Always.
    Always,
    /// While the switch at this path is on.
    On(&'static str),
    /// While the switch at this path is off.
    Off(&'static str),
    /// While the name at this path is this one.
    Is(&'static str, &'static str),
    /// While the name at this path is another one.
    Not(&'static str, &'static str),
}

/// One control.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Control {
    /// The test id.
    pub id: &'static str,
    /// The key of its name.
    pub text: &'static str,
    /// Where the value is stored, with `/` between the levels.
    pub path: &'static str,
    /// How it is changed.
    pub kind: ControlKind,
    /// Only shown with the advanced ones.
    pub advanced: bool,
    /// When it is there.
    pub need: Need,
}

/// A control that is always there.
const fn basic(id: &'static str, text: &'static str, path: &'static str, kind: ControlKind) -> Control {
    Control {
        id,
        text,
        path,
        kind,
        advanced: false,
        need: Need::Always,
    }
}

impl Control {
    /// The same control among the advanced ones.
    const fn advanced(self) -> Self {
        Self {
            advanced: true,
            ..self
        }
    }

    /// The same control, only there when `need` is met.
    const fn when(self, need: Need) -> Self {
        Self { need, ..self }
    }

    /// Whether the control is shown for these values.
    pub fn is_shown(&self, values: &Value, advanced: bool) -> bool {
        let name = |path: &str| {
            get(values, path)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let is_on = |path: &str| get(values, path).and_then(Value::as_bool).unwrap_or(false);
        // One check per kind of need
        let met = match self.need {
            Need::Always => true,
            Need::On(path) => is_on(path),
            Need::Off(path) => !is_on(path),
            Need::Is(path, wanted) => name(path) == wanted,
            Need::Not(path, other) => name(path) != other,
        };
        met && (advanced || !self.advanced)
    }

    /// Its value.
    pub fn value<'a>(&self, values: &'a Value) -> Option<&'a Value> {
        get(values, self.path)
    }
}

/// The value at a path.
fn get<'a>(values: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('/').try_fold(values, |value, key| value.get(key))
}

/// The change that stores `value` at a path and nothing else.
pub fn get_patch(path: &str, value: Value) -> Map<String, Value> {
    let (first, rest) = path.split_once('/').unwrap_or((path, ""));
    // The levels below the first one, from the inside
    let inner = rest
        .rsplit('/')
        .filter(|key| !key.is_empty())
        .fold(value, |value, key| json!({ key: value }));
    Map::from_iter([(first.to_owned(), inner)])
}

use ControlKind::{Choice, Color, Slider, Switch};

/// The shapes of the canvas; any other `w:h` is typed.
pub const RATIOS: [&str; 8] = ["native", "16:9", "9:16", "1:1", "4:3", "4:5", "16:10", "10:16"];

/// Whether a typed shape of the canvas is one: two whole numbers, and neither side more than twenty times the other.
pub fn is_ratio(text: &str) -> bool {
    let sides = text.split_once(':');
    let sides = sides.and_then(|(w, h)| Some((w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?)));
    sides.is_some_and(|(w, h)| w > 0 && h > 0 && w <= h.saturating_mul(20) && h <= w.saturating_mul(20))
}

/// The recording on its background; shape, background and crop have controls of their own.
pub const SCENE: &[Control] = &[
    basic(
        "s-stu-13-padding",
        "studio-padding",
        "padding/top",
        Slider(0.0, 100.0, 1.0, ""),
    )
    .when(Need::On("padding/linked")),
    basic(
        "s-stu-13-radius",
        "studio-radius",
        "borderRadius",
        Slider(0.0, 50.0, 0.5, ""),
    ),
    basic(
        "s-stu-13-shadow",
        "studio-shadow",
        "shadowIntensity",
        Slider(0.0, 1.0, 0.01, ""),
    ),
    basic(
        "s-stu-13-linked",
        "studio-padding-linked",
        "padding/linked",
        Switch,
    )
    .advanced(),
    basic(
        "s-stu-13-top",
        "studio-padding-top",
        "padding/top",
        Slider(0.0, 250.0, 1.0, ""),
    )
    .advanced()
    .when(Need::Off("padding/linked")),
    basic(
        "s-stu-13-bottom",
        "studio-padding-bottom",
        "padding/bottom",
        Slider(0.0, 250.0, 1.0, ""),
    )
    .advanced()
    .when(Need::Off("padding/linked")),
    basic(
        "s-stu-13-left",
        "studio-padding-left",
        "padding/left",
        Slider(0.0, 100.0, 1.0, ""),
    )
    .advanced()
    .when(Need::Off("padding/linked")),
    basic(
        "s-stu-13-right",
        "studio-padding-right",
        "padding/right",
        Slider(0.0, 100.0, 1.0, ""),
    )
    .advanced()
    .when(Need::Off("padding/linked")),
    basic(
        "s-stu-13-blur",
        "studio-background-blur",
        "backgroundBlur",
        Slider(0.0, 8.0, 0.25, ""),
    )
    .advanced(),
];

const STYLES: &[(&str, &str)] = &[
    ("default", "studio-cursor-default"),
    ("inverted", "studio-cursor-inverted"),
    ("dot", "studio-cursor-dot"),
    ("bold-outline", "studio-cursor-bold"),
];
const EFFECTS: &[(&str, &str)] = &[
    ("none", "studio-off"),
    ("ripple", "studio-effect-ripple"),
    ("spotlight", "studio-effect-spotlight"),
    ("echo", "studio-effect-echo"),
    ("burst", "studio-effect-burst"),
];
const SHOWN: Need = Need::On("showCursor");
const WITH_EFFECT: Need = Need::Not("cursorClickEffect", "none");
const WITH_IDLE: Need = Need::On("cursorIdleHide/enabled");
/// Range of a spring multiplier.
const SPRING: ControlKind = Slider(0.25, 3.0, 0.01, "×");

/// The drawn cursor.
pub const CURSOR: &[Control] = &[
    basic("s-stu-14-show", "studio-cursor-show", "showCursor", Switch),
    basic(
        "s-stu-14-style",
        "studio-cursor-style",
        "cursorStyle",
        Choice(STYLES),
    )
    .when(SHOWN),
    basic(
        "s-stu-14-size",
        "studio-cursor-size",
        "cursorSize",
        Slider(0.5, 10.0, 0.05, "×"),
    )
    .when(SHOWN),
    basic(
        "s-stu-14-smoothing",
        "studio-cursor-smoothing",
        "cursorSmoothing",
        Slider(0.0, 2.0, 0.01, ""),
    )
    .when(SHOWN),
    basic(
        "s-stu-14-effect",
        "studio-effect",
        "cursorClickEffect",
        Choice(EFFECTS),
    ),
    basic(
        "s-stu-14-effect-color",
        "studio-effect-color",
        "cursorClickEffectColor",
        Color,
    )
    .when(WITH_EFFECT),
    basic(
        "s-stu-14-effect-size",
        "studio-effect-size",
        "cursorClickEffectScale",
        Slider(0.5, 2.0, 0.05, "×"),
    )
    .when(WITH_EFFECT),
    basic("s-stu-14-idle", "studio-idle", "cursorIdleHide/enabled", Switch).when(SHOWN),
    basic(
        "s-stu-14-effect-opacity",
        "studio-effect-opacity",
        "cursorClickEffectOpacity",
        Slider(0.0, 1.0, 0.01, ""),
    )
    .advanced()
    .when(WITH_EFFECT),
    basic(
        "s-stu-14-effect-time",
        "studio-effect-time",
        "cursorClickEffectDurationMs",
        Slider(120.0, 1200.0, 10.0, "ms"),
    )
    .advanced()
    .when(WITH_EFFECT),
    basic(
        "s-stu-14-pointer",
        "studio-cursor-pointer",
        "alwaysUsePointerCursor",
        Switch,
    )
    .advanced()
    .when(SHOWN),
    basic("s-stu-14-loop", "studio-cursor-loop", "loopCursor", Switch)
        .advanced()
        .when(SHOWN),
    basic(
        "s-stu-14-blur",
        "studio-cursor-blur",
        "cursorMotionBlur",
        Slider(0.0, 2.0, 0.05, ""),
    )
    .advanced()
    .when(SHOWN),
    basic(
        "s-stu-14-bounce",
        "studio-cursor-bounce",
        "cursorClickBounce",
        Slider(0.0, 5.0, 0.05, ""),
    )
    .advanced()
    .when(SHOWN),
    basic(
        "s-stu-14-bounce-time",
        "studio-cursor-bounce-time",
        "cursorClickBounceDuration",
        Slider(60.0, 500.0, 5.0, "ms"),
    )
    .advanced()
    .when(SHOWN),
    basic(
        "s-stu-14-sway",
        "studio-cursor-sway",
        "cursorSway",
        Slider(0.0, 2.0, 0.05, ""),
    )
    .advanced()
    .when(SHOWN),
    basic(
        "s-stu-14-stiffness",
        "studio-spring-stiffness",
        "cursorSpringStiffnessMultiplier",
        SPRING,
    )
    .advanced()
    .when(SHOWN),
    basic(
        "s-stu-14-damping",
        "studio-spring-damping",
        "cursorSpringDampingMultiplier",
        SPRING,
    )
    .advanced()
    .when(SHOWN),
    basic(
        "s-stu-14-mass",
        "studio-spring-mass",
        "cursorSpringMassMultiplier",
        SPRING,
    )
    .advanced()
    .when(SHOWN),
    basic(
        "s-stu-14-idle-after",
        "studio-idle-after",
        "cursorIdleHide/idleThresholdMs",
        Slider(500.0, 10_000.0, 100.0, "ms"),
    )
    .advanced()
    .when(WITH_IDLE),
    basic(
        "s-stu-14-idle-delay",
        "studio-idle-delay",
        "cursorIdleHide/fadeDelayMs",
        Slider(0.0, 2000.0, 50.0, "ms"),
    )
    .advanced()
    .when(WITH_IDLE),
    basic(
        "s-stu-14-idle-fade",
        "studio-idle-fade",
        "cursorIdleHide/fadeDurationMs",
        Slider(100.0, 1000.0, 50.0, "ms"),
    )
    .advanced()
    .when(WITH_IDLE),
    basic(
        "s-stu-14-idle-move",
        "studio-idle-move",
        "cursorIdleHide/movementTolerancePx",
        Slider(0.0, 10.0, 0.5, "px"),
    )
    .advanced()
    .when(WITH_IDLE),
];

const SHAPES: &[(&str, &str)] = &[
    ("circle", "studio-shape-circle"),
    ("squircle", "studio-shape-squircle"),
    ("rectangle", "studio-shape-rectangle"),
];
const FRAMES: &[(&str, &str)] = &[
    ("soft-blur", "studio-frame-soft"),
    ("standard", "studio-frame-standard"),
];
const POSITIONS: &[(&str, &str)] = &[
    ("top-left", "studio-at-top-left"),
    ("top-center", "studio-at-top-center"),
    ("top-right", "studio-at-top-right"),
    ("center-left", "studio-at-center-left"),
    ("center", "studio-at-center"),
    ("center-right", "studio-at-center-right"),
    ("bottom-left", "studio-at-bottom-left"),
    ("bottom-center", "studio-at-bottom-center"),
    ("bottom-right", "studio-at-bottom-right"),
    ("custom", "studio-at-custom"),
];
const CAMERA: Need = Need::On("webcam/enabled");
const OWN_PLACE: Need = Need::Is("webcam/positionPreset", "custom");

/// The webcam picture.
pub const WEBCAM: &[Control] = &[
    basic("s-stu-15-show", "studio-webcam-show", "webcam/enabled", Switch),
    basic(
        "s-stu-15-shape",
        "studio-webcam-shape",
        "webcam/shape",
        Choice(SHAPES),
    )
    .when(CAMERA),
    basic(
        "s-stu-15-position",
        "studio-webcam-position",
        "webcam/positionPreset",
        Choice(POSITIONS),
    )
    .when(CAMERA),
    basic(
        "s-stu-15-x",
        "studio-webcam-x",
        "webcam/positionX",
        Slider(0.0, 1.0, 0.01, ""),
    )
    .when(OWN_PLACE),
    basic(
        "s-stu-15-y",
        "studio-webcam-y",
        "webcam/positionY",
        Slider(0.0, 1.0, 0.01, ""),
    )
    .when(OWN_PLACE),
    basic(
        "s-stu-15-width",
        "studio-webcam-width",
        "webcam/width",
        Slider(10.0, 100.0, 1.0, ""),
    )
    .when(CAMERA),
    basic(
        "s-stu-15-height",
        "studio-webcam-height",
        "webcam/height",
        Slider(10.0, 100.0, 1.0, ""),
    )
    .when(CAMERA),
    basic("s-stu-15-mirror", "studio-webcam-mirror", "webcam/mirror", Switch).when(CAMERA),
    basic(
        "s-stu-15-frame",
        "studio-webcam-frame",
        "webcam/previewFrame",
        Choice(FRAMES),
    )
    .advanced()
    .when(CAMERA),
    basic(
        "s-stu-15-roundness",
        "studio-webcam-roundness",
        "webcam/roundness",
        Slider(0.0, 100.0, 1.0, ""),
    )
    .advanced()
    .when(CAMERA),
    basic(
        "s-stu-15-shadow",
        "studio-shadow",
        "webcam/shadow",
        Slider(0.0, 1.0, 0.01, ""),
    )
    .advanced()
    .when(CAMERA),
    basic(
        "s-stu-15-margin",
        "studio-webcam-margin",
        "webcam/margin",
        Slider(0.0, 96.0, 1.0, ""),
    )
    .advanced()
    .when(CAMERA),
    basic(
        "s-stu-15-react",
        "studio-webcam-react",
        "webcam/reactToZoom",
        Switch,
    )
    .advanced()
    .when(CAMERA),
    basic("s-stu-15-loop", "studio-webcam-loop", "webcam/loop", Switch)
        .advanced()
        .when(CAMERA),
    basic(
        "s-stu-15-offset",
        "studio-webcam-offset",
        "webcam/timeOffsetMs",
        Slider(-5000.0, 5000.0, 10.0, "ms"),
    )
    .advanced()
    .when(CAMERA),
];

const CURVES: &[(&str, &str)] = &[
    ("recordly", "studio-curve-soft"),
    ("glide", "studio-curve-glide"),
    ("smooth", "studio-curve-smooth"),
    ("snappy", "studio-curve-snappy"),
    ("linear", "studio-curve-linear"),
];
const CONNECTED: Need = Need::On("connectZooms");

/// How the camera moves in every zoom of the project.
pub const MOTION: &[Control] = &[
    basic(
        "s-stu-17-in",
        "studio-zoom-in-time",
        "zoomInDurationMs",
        Slider(100.0, 3000.0, 5.0, "ms"),
    ),
    basic(
        "s-stu-17-out",
        "studio-zoom-out-time",
        "zoomOutDurationMs",
        Slider(100.0, 3000.0, 5.0, "ms"),
    ),
    basic(
        "s-stu-17-blur",
        "studio-zoom-blur",
        "zoomMotionBlur",
        Slider(0.0, 2.0, 0.05, ""),
    ),
    basic("s-stu-17-connect", "studio-zoom-connect", "connectZooms", Switch),
    basic(
        "s-stu-17-gap",
        "studio-zoom-gap",
        "connectedZoomGapMs",
        Slider(0.0, 5000.0, 50.0, "ms"),
    )
    .advanced()
    .when(CONNECTED),
    basic(
        "s-stu-17-glide",
        "studio-zoom-glide",
        "connectedZoomDurationMs",
        Slider(100.0, 3000.0, 50.0, "ms"),
    )
    .advanced()
    .when(CONNECTED),
    basic(
        "s-stu-17-curve-in",
        "studio-curve-in",
        "zoomInEasing",
        Choice(CURVES),
    )
    .advanced(),
    basic(
        "s-stu-17-curve-out",
        "studio-curve-out",
        "zoomOutEasing",
        Choice(CURVES),
    )
    .advanced(),
    basic(
        "s-stu-17-curve-glide",
        "studio-curve-between",
        "connectedZoomEasing",
        Choice(CURVES),
    )
    .advanced()
    .when(CONNECTED),
];

const WEIGHTS: &[(&str, &str)] = &[("normal", "studio-text-normal"), ("bold", "studio-text-bold")];
const SLANTS: &[(&str, &str)] = &[("normal", "studio-text-normal"), ("italic", "studio-text-italic")];
const LINES: &[(&str, &str)] = &[
    ("none", "studio-text-normal"),
    ("underline", "studio-text-underline"),
];
const ALIGNS: &[(&str, &str)] = &[
    ("left", "studio-align-left"),
    ("center", "studio-align-center"),
    ("right", "studio-align-right"),
];
const ARROWS: &[(&str, &str)] = &[
    ("up", "studio-arrow-up"),
    ("down", "studio-arrow-down"),
    ("left", "studio-arrow-left"),
    ("right", "studio-arrow-right"),
    ("up-right", "studio-arrow-up-right"),
    ("up-left", "studio-arrow-up-left"),
    ("down-right", "studio-arrow-down-right"),
    ("down-left", "studio-arrow-down-left"),
];
const IS_TEXT: Need = Need::Is("type", "text");
const IS_ARROW: Need = Need::Is("type", "figure");
const IS_BLUR: Need = Need::Is("type", "blur");

/// One annotation; its text and its order have controls of their own. Places are in percent of the picture.
pub const ANNOTATION: &[Control] = &[
    basic(
        "s-stu-text-size",
        "studio-text-size",
        "style/fontSize",
        Slider(8.0, 128.0, 1.0, "px"),
    )
    .when(IS_TEXT),
    basic("s-stu-text-color", "studio-text-color", "style/color", Color).when(IS_TEXT),
    basic(
        "s-stu-text-fill",
        "studio-text-fill",
        "style/backgroundColor",
        Color,
    )
    .when(IS_TEXT),
    basic(
        "s-stu-text-weight",
        "studio-text-weight",
        "style/fontWeight",
        Choice(WEIGHTS),
    )
    .when(IS_TEXT),
    basic(
        "s-stu-text-slant",
        "studio-text-slant",
        "style/fontStyle",
        Choice(SLANTS),
    )
    .when(IS_TEXT),
    basic(
        "s-stu-text-line",
        "studio-text-line",
        "style/textDecoration",
        Choice(LINES),
    )
    .when(IS_TEXT),
    basic(
        "s-stu-text-align",
        "studio-text-align",
        "style/textAlign",
        Choice(ALIGNS),
    )
    .when(IS_TEXT),
    basic(
        "s-stu-arrow-direction",
        "studio-arrow-direction",
        "figureData/arrowDirection",
        Choice(ARROWS),
    )
    .when(IS_ARROW),
    basic(
        "s-stu-arrow-color",
        "studio-arrow-color",
        "figureData/color",
        Color,
    )
    .when(IS_ARROW),
    basic(
        "s-stu-arrow-width",
        "studio-arrow-width",
        "figureData/strokeWidth",
        Slider(1.0, 6.0, 1.0, ""),
    )
    .when(IS_ARROW),
    basic(
        "s-stu-blur-strength",
        "studio-blur-strength",
        "blurIntensity",
        Slider(1.0, 100.0, 1.0, ""),
    )
    .when(IS_BLUR),
    basic(
        "s-stu-annotation-x",
        "studio-place-x",
        "position/x",
        Slider(0.0, 100.0, 0.5, "%"),
    ),
    basic(
        "s-stu-annotation-y",
        "studio-place-y",
        "position/y",
        Slider(0.0, 100.0, 0.5, "%"),
    ),
    basic(
        "s-stu-annotation-width",
        "studio-place-width",
        "size/width",
        Slider(1.0, 100.0, 0.5, "%"),
    ),
    basic(
        "s-stu-annotation-height",
        "studio-place-height",
        "size/height",
        Slider(1.0, 100.0, 0.5, "%"),
    ),
];

const ANIMATIONS: &[(&str, &str)] = &[
    ("none", "studio-off"),
    ("fade", "studio-animation-fade"),
    ("rise", "studio-animation-rise"),
    ("pop", "studio-animation-pop"),
];
const CAPTIONS_ON: Need = Need::On("autoCaptionSettings/enabled");

/// How all captions look; the style has a control of its own because it changes several values.
pub const CAPTIONS: &[Control] = &[
    basic(
        "s-stu-16-show",
        "studio-caption-show",
        "autoCaptionSettings/enabled",
        Switch,
    ),
    basic(
        "s-stu-16-size",
        "studio-text-size",
        "autoCaptionSettings/fontSize",
        Slider(16.0, 72.0, 1.0, "px"),
    )
    .when(CAPTIONS_ON),
    basic(
        "s-stu-16-rows",
        "studio-caption-rows",
        "autoCaptionSettings/maxRows",
        Slider(1.0, 4.0, 1.0, ""),
    )
    .when(CAPTIONS_ON),
    basic(
        "s-stu-16-width",
        "studio-caption-width",
        "autoCaptionSettings/maxWidth",
        Slider(40.0, 95.0, 1.0, "%"),
    )
    .when(CAPTIONS_ON),
    basic(
        "s-stu-16-x",
        "studio-place-x",
        "autoCaptionSettings/horizontalPosition",
        Slider(0.0, 100.0, 1.0, "%"),
    )
    .when(CAPTIONS_ON),
    basic(
        "s-stu-16-bottom",
        "studio-caption-bottom",
        "autoCaptionSettings/bottomOffset",
        Slider(0.0, 100.0, 1.0, "%"),
    )
    .when(CAPTIONS_ON),
    basic(
        "s-stu-16-color",
        "studio-text-color",
        "autoCaptionSettings/textColor",
        Color,
    )
    .when(CAPTIONS_ON),
    basic(
        "s-stu-16-other-color",
        "studio-caption-other-color",
        "autoCaptionSettings/inactiveTextColor",
        Color,
    )
    .when(CAPTIONS_ON),
    basic(
        "s-stu-16-opacity",
        "studio-caption-opacity",
        "autoCaptionSettings/backgroundOpacity",
        Slider(0.0, 1.0, 0.01, ""),
    )
    .when(CAPTIONS_ON),
    basic(
        "s-stu-16-animation",
        "studio-animation",
        "autoCaptionSettings/animationStyle",
        Choice(ANIMATIONS),
    )
    .when(CAPTIONS_ON),
    basic(
        "s-stu-16-radius",
        "studio-caption-radius",
        "autoCaptionSettings/boxRadius",
        Slider(0.0, 40.0, 0.5, ""),
    )
    .advanced()
    .when(CAPTIONS_ON),
];

/// The table of a tool.
pub fn get_controls(tool: Tool) -> &'static [Control] {
    // One table per tool
    match tool {
        Tool::Scene => SCENE,
        Tool::Cursor => CURSOR,
        Tool::Webcam => WEBCAM,
        Tool::Captions => CAPTIONS,
        Tool::Settings => MOTION,
    }
}
