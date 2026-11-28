//! The pin-to-screen rules: options with every clamp applied, window size and placement, wheel and key commands.
//! Pure functions; the window host applies the results.
//!
//! Original: `PinToScreenWindow.axaml.cs`, `PinToScreenContracts.cs`. Ported from: `$TS features/pin/{options,pin-state}.ts`.

use sx_sharex_json::{Object, Value};

/// Original: the 10 px margin around the picture that holds the shadow.
pub const PIN_SHADOW_MARGIN: i64 = 10;
/// Original: `PinToScreenWindow` scale clamp in percent.
pub const PIN_SCALE_RANGE: (i64, i64) = (20, 500);
/// Original: `PinToScreenWindow` opacity clamp in percent.
pub const PIN_OPACITY_RANGE: (i64, i64) = (10, 100);
/// Original: the border size clamp in pixels.
pub const PIN_BORDER_RANGE: (i64, i64) = (1, 30);

/// An 8-bit RGBA colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha.
    pub a: u8,
}

/// A size in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PinSize {
    /// Width.
    pub width: i64,
    /// Height.
    pub height: i64,
}

/// A point in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PinPoint {
    /// Horizontal position.
    pub x: i64,
    /// Vertical position.
    pub y: i64,
}

/// A rectangle in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PinRect {
    /// Left edge.
    pub x: i64,
    /// Top edge.
    pub y: i64,
    /// Width.
    pub width: i64,
    /// Height.
    pub height: i64,
}

/// Original: `ImageContentAlignment` — where a new pin appears on the work area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// Top-left corner.
    TopLeft,
    /// Top edge, centred.
    TopCenter,
    /// Top-right corner.
    TopRight,
    /// Left edge, centred.
    MiddleLeft,
    /// Centre.
    MiddleCenter,
    /// Right edge, centred.
    MiddleRight,
    /// Bottom-left corner.
    BottomLeft,
    /// Bottom edge, centred.
    BottomCenter,
    /// Bottom-right corner.
    BottomRight,
}

impl Placement {
    /// Every placement in the original's declaration order.
    pub const ALL: [Self; 9] = [
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::MiddleLeft,
        Self::MiddleCenter,
        Self::MiddleRight,
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
    ];

    /// The name stored in the settings file.
    pub fn name(self) -> &'static str {
        match self {
            Self::TopLeft => "TopLeft",
            Self::TopCenter => "TopCenter",
            Self::TopRight => "TopRight",
            Self::MiddleLeft => "MiddleLeft",
            Self::MiddleCenter => "MiddleCenter",
            Self::MiddleRight => "MiddleRight",
            Self::BottomLeft => "BottomLeft",
            Self::BottomCenter => "BottomCenter",
            Self::BottomRight => "BottomRight",
        }
    }

    /// The placement of a stored name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }
}

/// The options with every clamp applied and colours decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PinSettings {
    /// Scale of a new pin in percent.
    pub initial_scale: i64,
    /// Scale change per wheel notch or key.
    pub scale_step: i64,
    /// Smooth resampling when scaling.
    pub high_quality_scale: bool,
    /// Opacity of a new pin in percent.
    pub initial_opacity: i64,
    /// Opacity change per wheel notch or key.
    pub opacity_step: i64,
    /// Where a new pin appears.
    pub placement: Placement,
    /// Distance from the work-area edge.
    pub placement_offset: i64,
    /// Pins stay above other windows.
    pub top_most: bool,
    /// Resizing keeps the window centre.
    pub keep_center_location: bool,
    /// Colour behind transparent pictures.
    pub background_color: Rgba,
    /// Draw the drop shadow.
    pub shadow: bool,
    /// Draw the border.
    pub border: bool,
    /// Border width.
    pub border_size: i64,
    /// Border colour.
    pub border_color: Rgba,
    /// Size of the minimized preview.
    pub minimize_size: PinSize,
}

/// The state of one pinned window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PinState {
    /// Percent of the picture size.
    pub scale: i64,
    /// Percent.
    pub opacity: i64,
    /// Shows the small preview instead.
    pub minimized: bool,
}

/// The modifier keys of an input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PinMods {
    /// Control (Command on macOS).
    pub ctrl: bool,
    /// Shift.
    pub shift: bool,
    /// Alt.
    pub alt: bool,
    /// Meta.
    pub meta: bool,
}

/// What an input did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinCommand {
    /// A new state.
    State(PinState),
    /// Move the window by pixels.
    Move {
        /// Horizontal distance.
        dx: i64,
        /// Vertical distance.
        dy: i64,
    },
    /// Copy the picture to the clipboard.
    Copy,
    /// Close the pin.
    Close,
}

/// JavaScript `Math.round`: halves go towards positive infinity.
fn js_round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}

/// Rounds (JS rule), then clamps; non-finite values take the minimum.
fn clamp_int(value: f64, min: i64, max: i64) -> i64 {
    // NaN and infinities fall back to the minimum
    if !value.is_finite() {
        return min;
    }
    js_round(value).clamp(min, max)
}

/// A stored integer, or the default when absent or not a number.
fn number_or(object: Option<&Object>, key: &str, default: f64) -> f64 {
    object
        .and_then(|o| o.get(key))
        .and_then(Value::as_f64)
        .unwrap_or(default)
}

/// A stored flag, or the default.
fn flag_or(object: Option<&Object>, key: &str, default: bool) -> bool {
    object
        .and_then(|o| o.get(key))
        .and_then(Value::as_bool)
        .unwrap_or(default)
}

/// Parses 6 (`RRGGBB`) or 8 (`AARRGGBB`) hex digits.
fn parse_hex_color(text: &str) -> Option<Rgba> {
    // Only plain hex digits count
    if !text.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(text, 16).ok()?;
    let [a, r, g, b] = value.to_be_bytes();
    // Six digits carry no alpha: the colour is opaque
    match text.len() {
        6 => Some(Rgba { r, g, b, a: 255 }),
        8 => Some(Rgba { r, g, b, a }),
        _ => None,
    }
}

/// A stored colour: `#AARRGGBB` / `#RRGGBB` text, or an object with channels (any letter case); anything else is the fallback.
pub fn read_pin_color(stored: Option<&Value>, fallback: Rgba) -> Rgba {
    // Each stored colour form is read, an unusable one falls back
    match stored {
        // Text colours are hex
        Some(Value::String(text)) => parse_hex_color(text.trim_start_matches('#')).unwrap_or(fallback),
        // Object colours carry channels; a missing channel keeps the fallback's
        Some(Value::Object(object)) => {
            let channel = |upper: &str, lower: &str, default: u8| -> u8 {
                let found = object
                    .get(upper)
                    .or_else(|| object.get(lower))
                    .and_then(Value::as_f64);
                found.map_or(default, |v| clamp_int(v, 0, 255) as u8)
            };
            Rgba {
                r: channel("R", "r", fallback.r),
                g: channel("G", "g", fallback.g),
                b: channel("B", "b", fallback.b),
                a: channel("A", "a", fallback.a),
            }
        }
        Some(Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_)) | None => fallback,
    }
}

/// `#AARRGGBB`, the form this build writes.
pub fn pin_color_hex(color: Rgba) -> String {
    format!("#{:02X}{:02X}{:02X}{:02X}", color.a, color.r, color.g, color.b)
}

/// A stored size: `{Width, Height}` or `.NET` text `"100, 100"`; anything else is 100 × 100.
pub fn read_pin_size(stored: Option<&Value>) -> PinSize {
    let fallback = PinSize {
        width: 100,
        height: 100,
    };
    let clamp = |v: f64| clamp_int(v, 1, 1000);
    // The stored size is a string, an object or missing
    match stored {
        // Object form: both members must be numbers
        Some(Value::Object(object)) => {
            let w = object
                .get("Width")
                .or_else(|| object.get("width"))
                .and_then(Value::as_f64);
            let h = object
                .get("Height")
                .or_else(|| object.get("height"))
                .and_then(Value::as_f64);
            // Both numbers must be present to take the object form
            match (w, h) {
                (Some(w), Some(h)) => PinSize {
                    width: clamp(w),
                    height: clamp(h),
                },
                _ => fallback,
            }
        }
        // Text form: two plain integers split by a comma
        Some(Value::String(text)) => {
            let parts: Vec<&str> = text.split(',').map(str::trim).collect();
            // Exactly two all-digit parts
            let numbers: Vec<f64> = parts
                .iter()
                .filter(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
                .filter_map(|p| p.parse::<f64>().ok())
                .collect();
            // A "w, h" string needs exactly two numbers
            match (parts.len(), numbers.as_slice()) {
                (2, [w, h]) => PinSize {
                    width: clamp(*w),
                    height: clamp(*h),
                },
                _ => fallback,
            }
        }
        Some(Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_)) | None => fallback,
    }
}

/// Resolves the stored options object; any missing or out-of-range value takes the original's default or clamp.
pub fn resolve_pin_settings(stored: Option<&Value>) -> PinSettings {
    let o = stored.and_then(Value::as_object);
    let white = Rgba {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };
    // Original: Color.CornflowerBlue
    let cornflower = Rgba {
        r: 100,
        g: 149,
        b: 237,
        a: 255,
    };
    let placement = o
        .and_then(|o| o.get("Placement"))
        .and_then(Value::as_str)
        .and_then(Placement::from_name)
        .unwrap_or(Placement::BottomRight);
    PinSettings {
        initial_scale: clamp_int(
            number_or(o, "InitialScale", 100.0),
            PIN_SCALE_RANGE.0,
            PIN_SCALE_RANGE.1,
        ),
        scale_step: clamp_int(number_or(o, "ScaleStep", 10.0), 1, 100),
        high_quality_scale: flag_or(o, "HighQualityScale", true),
        initial_opacity: clamp_int(
            number_or(o, "InitialOpacity", 100.0),
            PIN_OPACITY_RANGE.0,
            PIN_OPACITY_RANGE.1,
        ),
        opacity_step: clamp_int(number_or(o, "OpacityStep", 10.0), 1, 90),
        placement,
        placement_offset: clamp_int(number_or(o, "PlacementOffset", 10.0), 0, 300),
        top_most: flag_or(o, "TopMost", true),
        keep_center_location: flag_or(o, "KeepCenterLocation", true),
        background_color: read_pin_color(o.and_then(|o| o.get("BackgroundColor")), white),
        shadow: flag_or(o, "Shadow", true),
        border: flag_or(o, "Border", true),
        border_size: clamp_int(
            number_or(o, "BorderSize", 2.0),
            PIN_BORDER_RANGE.0,
            PIN_BORDER_RANGE.1,
        ),
        border_color: read_pin_color(o.and_then(|o| o.get("BorderColor")), cornflower),
        minimize_size: read_pin_size(o.and_then(|o| o.get("MinimizeSize"))),
    }
}

/// The settings written back over the previous stored object; unknown keys stay.
pub fn pin_settings_to_options(settings: &PinSettings, previous: &Value) -> Value {
    // Writes the settings over the previous options so unknown keys survive
    // Start from the previous members so unknown keys survive
    let mut object = previous.as_object().cloned().unwrap_or_default();
    object.insert("InitialScale", settings.initial_scale.into());
    object.insert("ScaleStep", settings.scale_step.into());
    object.insert("HighQualityScale", settings.high_quality_scale.into());
    object.insert("InitialOpacity", settings.initial_opacity.into());
    object.insert("OpacityStep", settings.opacity_step.into());
    object.insert("Placement", settings.placement.name().into());
    object.insert("PlacementOffset", settings.placement_offset.into());
    object.insert("TopMost", settings.top_most.into());
    object.insert("KeepCenterLocation", settings.keep_center_location.into());
    object.insert("BackgroundColor", pin_color_hex(settings.background_color).into());
    object.insert("Shadow", settings.shadow.into());
    object.insert("Border", settings.border.into());
    object.insert("BorderSize", settings.border_size.into());
    object.insert("BorderColor", pin_color_hex(settings.border_color).into());
    let mut size = Object::new();
    size.insert("Width", settings.minimize_size.width.into());
    size.insert("Height", settings.minimize_size.height.into());
    object.insert("MinimizeSize", size.into());
    Value::Object(object)
}

/// Original: constructor — initial scale and opacity from the options.
pub fn initial_pin_state(settings: &PinSettings) -> PinState {
    PinState {
        scale: settings.initial_scale,
        opacity: settings.initial_opacity,
        minimized: false,
    }
}

/// Original: GetDisplayedImageSize — the preview size when minimized, else the picture times the scale (at least 1 px).
pub fn pin_image_size(state: &PinState, image: PinSize, settings: &PinSettings) -> PinSize {
    // Minimized windows show the fixed preview size
    if state.minimized {
        return PinSize {
            width: settings.minimize_size.width.max(1),
            height: settings.minimize_size.height.max(1),
        };
    }
    let factor = state.scale as f64 / 100.0;
    PinSize {
        width: js_round(image.width as f64 * factor).max(1),
        height: js_round(image.height as f64 * factor).max(1),
    }
}

/// Original: GetOuterInset — border plus shadow margin: how far the picture sits inside the window.
pub fn pin_outer_inset(settings: &PinSettings) -> i64 {
    // The outer inset is the border plus the shadow margin
    // No border, no border width
    let border = if settings.border { settings.border_size } else { 0 };
    // No shadow, no margin
    let shadow = if settings.shadow { PIN_SHADOW_MARGIN } else { 0 };
    border + shadow
}

/// Original: ResizeWindow — the picture plus the border and the shadow margin on both sides.
pub fn pin_window_size(state: &PinState, image: PinSize, settings: &PinSettings) -> PinSize {
    let shown = pin_image_size(state, image, settings);
    let frame = pin_outer_inset(settings) * 2;
    PinSize {
        width: (shown.width + frame).max(1),
        height: (shown.height + frame).max(1),
    }
}

/// Original: ChangeScale — ignored while minimized; clamped to 20–500.
pub fn change_pin_scale(state: &PinState, delta: i64) -> PinState {
    // Minimized windows ignore the change
    if state.minimized {
        return *state;
    }
    PinState {
        scale: (state.scale + delta).clamp(PIN_SCALE_RANGE.0, PIN_SCALE_RANGE.1),
        ..*state
    }
}

/// Original: ChangeOpacity — ignored while minimized; clamped to 10–100.
pub fn change_pin_opacity(state: &PinState, delta: i64) -> PinState {
    // Minimized windows ignore the change
    if state.minimized {
        return *state;
    }
    PinState {
        opacity: (state.opacity + delta).clamp(PIN_OPACITY_RANGE.0, PIN_OPACITY_RANGE.1),
        ..*state
    }
}

/// Original: ResetImage — 100 % scale and opacity.
pub fn reset_pin(state: &PinState) -> PinState {
    PinState {
        scale: 100,
        opacity: 100,
        ..*state
    }
}

/// Original: ToggleMinimized.
pub fn toggle_pin_minimized(state: &PinState) -> PinState {
    PinState {
        minimized: !state.minimized,
        ..*state
    }
}

/// The window opacity: minimized windows are fully opaque.
pub fn pin_window_opacity(state: &PinState) -> f64 {
    // Minimized: opaque
    if state.minimized {
        return 1.0;
    }
    state.opacity as f64 / 100.0
}

/// Original: UpdateToolbarVisibility — the hover toolbar needs a window of at least 155 × 55.
pub fn is_pin_toolbar_visible(pointer_inside: bool, size: PinSize) -> bool {
    pointer_inside && size.width >= 155 && size.height >= 55
}

/// Original: GetPosition — top-left of an object on an area; right and bottom offsets count inwards.
fn placement_position(placement: Placement, offset: i64, area: PinSize, object: PinSize) -> PinPoint {
    // .NET Math.Round: halves go to the even neighbour
    let mid_x = (area.width as f64 / 2.0 - object.width as f64 / 2.0).round_ties_even() as i64;
    let mid_y = (area.height as f64 / 2.0 - object.height as f64 / 2.0).round_ties_even() as i64;
    let right = area.width - object.width - offset;
    let bottom = area.height - object.height - offset;
    // Each placement picks which axes are centred, measured from the far edge, or from the origin
    let (x, y) = match placement {
        Placement::TopLeft => (offset, offset),
        Placement::TopCenter => (mid_x, offset),
        Placement::TopRight => (right, offset),
        Placement::MiddleLeft => (offset, mid_y),
        Placement::MiddleCenter => (mid_x, mid_y),
        Placement::MiddleRight => (right, mid_y),
        Placement::BottomLeft => (offset, bottom),
        Placement::BottomCenter => (mid_x, bottom),
        Placement::BottomRight => (right, bottom),
    };
    PinPoint { x, y }
}

/// Original: OnOpened — a requested location puts the picture (not the border) there; otherwise the placement on the work area.
pub fn pin_initial_position(
    requested: Option<PinPoint>,
    settings: &PinSettings,
    work_area: PinRect,
    window_size: PinSize,
) -> PinPoint {
    // A pin from a region capture appears exactly over the captured area
    if let Some(point) = requested {
        let inset = pin_outer_inset(settings);
        return PinPoint {
            x: point.x - inset,
            y: point.y - inset,
        };
    }
    let area = PinSize {
        width: work_area.width,
        height: work_area.height,
    };
    let at = placement_position(settings.placement, settings.placement_offset, area, window_size);
    PinPoint {
        x: work_area.x + at.x,
        y: work_area.y + at.y,
    }
}

/// Original: ResizeWindow(keepCenter) — the new top-left that keeps the window centre where it was.
pub fn pin_keep_center_position(position: PinPoint, previous: PinSize, next: PinSize) -> PinPoint {
    PinPoint {
        x: position.x + js_round((previous.width - next.width) as f64 / 2.0),
        y: position.y + js_round((previous.height - next.height) as f64 / 2.0),
    }
}

/// Original: OnPointerWheelChanged — Ctrl+wheel changes opacity, a plain wheel the scale; up is bigger / more opaque.
pub fn pin_wheel_command(
    delta_y: f64,
    mods: PinMods,
    state: &PinState,
    settings: &PinSettings,
) -> Option<PinCommand> {
    // Minimized windows ignore the wheel
    if state.minimized {
        return None;
    }
    // No scroll amount
    if delta_y == 0.0 || delta_y.is_nan() {
        return None;
    }
    // Wheel up grows, down shrinks
    let direction = if delta_y > 0.0 { 1 } else { -1 };
    // Ctrl: opacity
    if mods.ctrl {
        return Some(PinCommand::State(change_pin_opacity(
            state,
            direction * settings.opacity_step.max(1),
        )));
    }
    // Only an unmodified wheel scales (Shift / Alt / Meta wheels do nothing)
    if !mods.shift && !mods.alt && !mods.meta {
        return Some(PinCommand::State(change_pin_scale(
            state,
            direction * settings.scale_step.max(1),
        )));
    }
    None
}

/// Original: OnKeyDown — arrows move 1 px (Shift: 10), Ctrl+C copies, + / − change the scale (Ctrl: opacity).
/// `key` is a DOM-style key name.
pub fn pin_key_command(
    key: &str,
    mods: PinMods,
    state: &PinState,
    settings: &PinSettings,
) -> Option<PinCommand> {
    // Shift moves ten steps, plain one
    let distance = if mods.shift { 10 } else { 1 };
    // Arrows move, Escape closes
    match key {
        "Escape" => return Some(PinCommand::Close),
        "ArrowLeft" => return Some(PinCommand::Move { dx: -distance, dy: 0 }),
        "ArrowRight" => return Some(PinCommand::Move { dx: distance, dy: 0 }),
        "ArrowUp" => return Some(PinCommand::Move { dx: 0, dy: -distance }),
        "ArrowDown" => return Some(PinCommand::Move { dx: 0, dy: distance }),
        _ => {}
    }
    // Ctrl+C alone copies the picture
    if mods.ctrl && !mods.shift && key.eq_ignore_ascii_case("c") {
        return Some(PinCommand::Copy);
    }
    let plus = key == "+" || key == "=";
    let minus = key == "-" || key == "_";
    // Neither a zoom key nor allowed while minimized
    if state.minimized || (!plus && !minus) {
        return None;
    }
    // Plus grows, minus shrinks
    let direction = if plus { 1 } else { -1 };
    // Ctrl+plus / minus: opacity
    if mods.ctrl {
        return Some(PinCommand::State(change_pin_opacity(
            state,
            direction * settings.opacity_step.max(1),
        )));
    }
    Some(PinCommand::State(change_pin_scale(
        state,
        direction * settings.scale_step.max(1),
    )))
}
