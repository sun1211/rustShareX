//! Background panel options and layout arithmetic.
//!
//! Original: `ImageEditorOptions` background fields, `MainViewModel.BackgroundState` / `CanvasState` (`ParseAspectRatio`,
//! `CalculateOutputPadding`, `NormalizeBackgroundColorHex`, `InitializeBackgroundSettingsFromOptions`), `ShadowEffectHelper`.
//! Ported from: `$TS packages/core/src/features/beautifier/options.ts`.

use sx_color::{ColorFormat, Rgba, color_to_hex, hex_to_color};

/// Original: `CanvasBackgroundMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackgroundType {
    /// Diagonal two-colour gradient.
    Gradient,
    /// One flat colour.
    Color,
    /// Nothing behind the card.
    #[default]
    Transparent,
    /// A picture drawn with the Fill layout.
    Image,
    /// The desktop wallpaper with the layout the system reports.
    Wallpaper,
}

/// Original: `DesktopWallpaperLayout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallpaperLayout {
    /// Covers the canvas, cropping the overflow.
    Fill,
    /// Shows the whole picture, leaving bars.
    Fit,
    /// Stretches to the canvas.
    Stretch,
    /// Original size, centred.
    Center,
    /// Repeats from the top-left corner.
    Tile,
    /// Spans the canvas (one monitor here: like Stretch).
    Span,
}

/// The output ratio buttons of the panel (Auto keeps the natural ratio).
pub const OUTPUT_RATIOS: [&str; 9] = ["Auto", "1:1", "4:3", "3:2", "16:9", "5:3", "9:16", "3:4", "2:3"];

/// The exact `ImageEditorOptions` fields and defaults of the Background panel.
#[derive(Debug, Clone, PartialEq)]
pub struct BeautifyOptions {
    /// Space between the output edge and the framed picture (`BackgroundMargin`).
    pub margin: f64,
    /// Space between the frame edge and the picture (`BackgroundPadding`).
    pub padding: f64,
    /// A padding of its own for each side; `None` uses `padding` on all of them. Only the Studio sets it (X19).
    pub padding_sides: Option<Thickness>,
    /// Crop away the uniform border around the content first (`BackgroundSmartPadding`).
    pub smart_padding: bool,
    /// Frame corner radius (`BackgroundRoundedCorner`).
    pub rounded_corner: f64,
    /// Frame shadow blur (`BackgroundShadowRadius`).
    pub shadow_radius: f64,
    /// What fills the output behind the frame.
    pub kind: BackgroundType,
    /// `#AARRGGBB` first gradient colour.
    pub gradient_color1_hex: String,
    /// `#AARRGGBB` second gradient colour.
    pub gradient_color2_hex: String,
    /// `#AARRGGBB` flat colour.
    pub color_hex: String,
    /// Path of the background picture (the host reads the file).
    pub image_path: String,
    /// Blur of the layer behind the frame, as the standard deviation in pixels; 0 is off. Only the Studio sets it (X19).
    pub background_blur: f64,
    /// The editor shadow colour; the frame shadow derives from it.
    pub shadow_color_hex: String,
    /// One of [`OUTPUT_RATIOS`].
    pub output_ratio: String,
}

impl BeautifyOptions {
    /// The space between the frame edge and the picture on each side, never negative.
    pub(crate) fn frame_padding(&self) -> Thickness {
        let sides = self.padding_sides.unwrap_or(Thickness {
            left: self.padding,
            top: self.padding,
            right: self.padding,
            bottom: self.padding,
        });
        Thickness {
            left: non_negative(sides.left),
            top: non_negative(sides.top),
            right: non_negative(sides.right),
            bottom: non_negative(sides.bottom),
        }
    }
}

impl Default for BeautifyOptions {
    fn default() -> Self {
        Self {
            margin: 80.0,
            padding: 40.0,
            padding_sides: None,
            smart_padding: true,
            rounded_corner: 20.0,
            shadow_radius: 30.0,
            kind: BackgroundType::Transparent,
            gradient_color1_hex: "#FFDD2476".into(),
            gradient_color2_hex: "#FFFF512F".into(),
            color_hex: "#FF222222".into(),
            image_path: String::new(),
            background_blur: 0.0,
            shadow_color_hex: "#80000000".into(),
            output_ratio: "Auto".into(),
        }
    }
}

/// The background fields of the saved editor options (the layers below `config` cannot see `ImageEditorOptions`).
#[derive(Debug, Clone, PartialEq)]
pub struct EditorBackgroundFields {
    /// `backgroundMargin`.
    pub margin: f64,
    /// `backgroundPadding`.
    pub padding: f64,
    /// `backgroundSmartPadding`.
    pub smart_padding: bool,
    /// `backgroundRoundedCorner`.
    pub rounded_corner: f64,
    /// `backgroundShadowRadius`.
    pub shadow_radius: f64,
    /// `backgroundType` as stored (a name).
    pub kind: String,
    /// `backgroundGradientColor1Hex`.
    pub gradient_color1_hex: String,
    /// `backgroundGradientColor2Hex`.
    pub gradient_color2_hex: String,
    /// `backgroundColorHex`.
    pub color_hex: String,
    /// `backgroundImagePath`.
    pub image_path: String,
    /// `shadowColorHex`.
    pub shadow_color_hex: String,
}

impl Default for EditorBackgroundFields {
    fn default() -> Self {
        let d = BeautifyOptions::default();
        Self {
            margin: d.margin,
            padding: d.padding,
            smart_padding: d.smart_padding,
            rounded_corner: d.rounded_corner,
            shadow_radius: d.shadow_radius,
            kind: "Transparent".into(),
            gradient_color1_hex: d.gradient_color1_hex,
            gradient_color2_hex: d.gradient_color2_hex,
            color_hex: d.color_hex,
            image_path: d.image_path,
            shadow_color_hex: d.shadow_color_hex,
        }
    }
}

/// Per-side space around the frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Thickness {
    /// Left side.
    pub left: f64,
    /// Top side.
    pub top: f64,
    /// Right side.
    pub right: f64,
    /// Bottom side.
    pub bottom: f64,
}

/// Original: `NormalizeBackgroundColorHex` — `#AARRGGBB` or `#RRGGBB` (the `#` is optional); anything else is the fallback.
pub fn parse_background_color(hex: &str, fallback: Rgba) -> Rgba {
    // The "#" is optional so both "#FF00FF" and "FF00FF" read the same
    let trimmed = hex.trim();
    let text = trimmed.strip_prefix('#').unwrap_or(trimmed);
    // A digit string of the wrong length (counted in bytes) can never be a colour
    let format = match text.len() {
        8 => ColorFormat::Argb,
        6 => ColorFormat::Rgb,
        // Any unrecognised digit count is not a colour, so keep the caller's fallback
        _ => return fallback,
    };
    // Bad digits (including multi-byte characters) are refused by the parser
    hex_to_color(text, format).unwrap_or(fallback)
}

/// Original: `ParseBackgroundMode` — case-insensitive; unknown names are Transparent.
pub fn parse_background_type(name: &str) -> BackgroundType {
    // Compare without case against every known name (no trimming, like `$TS`: " Color" is unknown)
    match name.to_ascii_lowercase().as_str() {
        "gradient" => BackgroundType::Gradient,
        "color" => BackgroundType::Color,
        "image" => BackgroundType::Image,
        "wallpaper" => BackgroundType::Wallpaper,
        _ => BackgroundType::Transparent,
    }
}

/// Original: `ParseAspectRatio` — `w:h` with both positive, otherwise `None` (Auto).
pub fn parse_aspect_ratio(ratio: &str) -> Option<f64> {
    let text = ratio.trim();
    // Blank or Auto keeps the natural ratio
    if text.is_empty() || text.eq_ignore_ascii_case("auto") {
        return None;
    }
    let mut parts = text.split(':');
    // Needs exactly width and height
    let (w, h) = (parts.next()?, parts.next()?);
    // A third segment ("a:b:c") makes the ratio malformed
    if parts.next().is_some() {
        // Reject it so the caller treats the ratio as absent
        return None;
    }
    // Both sides must be positive finite numbers
    let (w, h) = (w.trim().parse::<f64>().ok()?, h.trim().parse::<f64>().ok()?);
    // Only finite positive sides give a usable width/height ratio (no NaN, inf, zero or negatives)
    if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 {
        Some(w / h)
    } else {
        None
    }
}

/// Original: `CalculateOutputPadding` — `base` on every side, plus extra on two sides so the whole output reaches the target
/// ratio. The width and height compared are the picture viewport plus the margin only (the frame padding is not counted).
pub fn calculate_output_padding(
    base: f64,
    viewport_width: f64,
    viewport_height: f64,
    target_ratio: Option<f64>,
) -> Thickness {
    let uniform = Thickness {
        left: base,
        top: base,
        right: base,
        bottom: base,
    };
    // No target ratio or an empty picture: the plain margin
    let Some(ratio) = target_ratio else { return uniform };
    // A degenerate viewport or ratio cannot be fitted, so fall back to the uniform padding
    if viewport_width <= 0.0 || viewport_height <= 0.0 || !ratio.is_finite() || ratio <= 0.0 {
        return uniform;
    }
    let total_width = viewport_width + base * 2.0;
    let total_height = viewport_height + base * 2.0;
    let current = total_width / total_height;
    let epsilon = 0.0001;
    let (mut extra_x, mut extra_y) = (0.0, 0.0);
    // Too wide: add vertical space so the height reaches width / ratio
    if current > ratio + epsilon {
        extra_y = (total_width / ratio - total_height).max(0.0) / 2.0;
    // Too tall: add horizontal space so the width reaches height * ratio
    } else if current + epsilon < ratio {
        extra_x = (total_height * ratio - total_width).max(0.0) / 2.0;
    }
    Thickness {
        left: base + extra_x,
        top: base + extra_y,
        right: base + extra_x,
        bottom: base + extra_y,
    }
}

/// Original: `ShadowEffectHelper` — the canvas shadow is offset 10 px down.
pub const CANVAS_SHADOW_OFFSET_Y: f64 = 10.0;

/// Original: `CreateCanvasShadowColor` — the editor shadow colour with its alpha scaled by 80 / 128.
pub fn canvas_shadow_color(shadow_color_hex: &str) -> Rgba {
    // An unreadable colour is the editor default (black at 0x80)
    let color = parse_background_color(
        shadow_color_hex,
        Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0x80,
        },
    );
    // alpha * 80 / 128 rounded half away from zero (f64::round), kept in 0..=255
    let alpha = (f64::from(color.a) * (80.0 / 128.0)).round().clamp(0.0, 255.0) as u8;
    Rgba { a: alpha, ..color }
}

/// A colour as the `#AARRGGBB` text the options store.
fn hex_of(color: Rgba) -> String {
    format!("#{}", color_to_hex(&color, ColorFormat::Argb))
}

/// A size that is at least 0; NaN and infinities count as 0.
pub(crate) fn non_negative(value: f64) -> f64 {
    // Not finite or negative: nothing
    if value.is_finite() { value.max(0.0) } else { 0.0 }
}

/// Original: `InitializeBackgroundSettingsFromOptions` — the panel starts from the saved editor options: sizes are at least 0,
/// unreadable colours fall back to the panel defaults, an unknown type is Transparent.
pub fn beautify_options_from_editor(options: &EditorBackgroundFields, output_ratio: &str) -> BeautifyOptions {
    BeautifyOptions {
        margin: non_negative(options.margin),
        padding: non_negative(options.padding),
        padding_sides: None,
        smart_padding: options.smart_padding,
        rounded_corner: non_negative(options.rounded_corner),
        shadow_radius: non_negative(options.shadow_radius),
        kind: parse_background_type(&options.kind),
        gradient_color1_hex: hex_of(parse_background_color(
            &options.gradient_color1_hex,
            Rgba {
                r: 255,
                g: 126,
                b: 95,
                a: 255,
            },
        )),
        gradient_color2_hex: hex_of(parse_background_color(
            &options.gradient_color2_hex,
            Rgba {
                r: 254,
                g: 180,
                b: 123,
                a: 255,
            },
        )),
        color_hex: hex_of(parse_background_color(
            &options.color_hex,
            Rgba {
                r: 34,
                g: 34,
                b: 34,
                a: 255,
            },
        )),
        image_path: options.image_path.clone(),
        background_blur: 0.0,
        shadow_color_hex: options.shadow_color_hex.clone(),
        output_ratio: output_ratio.into(),
    }
}
