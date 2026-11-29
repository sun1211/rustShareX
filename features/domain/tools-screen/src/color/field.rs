//! The colour field and slider of the advanced colour picker. Original: `AdvancedColorPickerControl`; ported from
//! `$TS packages/core/src/features/tools/color-picker/field.ts`. A mode decides which colour axes the 2D field and the 1D
//! slider edit; all positions are fractions 0..=1 with y growing downwards.

use sx_color::{Rgba, clamp01, color_to_hsb};

/// Which axis the slider edits; the field edits the other two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DrawStyle {
    /// Hue on the slider.
    Hue,
    /// Saturation on the slider.
    Saturation,
    /// Brightness on the slider.
    Brightness,
    /// Red on the slider.
    Red,
    /// Green on the slider.
    Green,
    /// Blue on the slider.
    Blue,
}

impl DrawStyle {
    /// Every mode in the order of the mode box.
    pub const ALL: [DrawStyle; 6] = [
        DrawStyle::Hue,
        DrawStyle::Saturation,
        DrawStyle::Brightness,
        DrawStyle::Red,
        DrawStyle::Green,
        DrawStyle::Blue,
    ];

    /// The name the mode box carries as its value.
    pub fn id(self) -> &'static str {
        // One name per mode
        match self {
            DrawStyle::Hue => "Hue",
            DrawStyle::Saturation => "Saturation",
            DrawStyle::Brightness => "Brightness",
            DrawStyle::Red => "Red",
            DrawStyle::Green => "Green",
            DrawStyle::Blue => "Blue",
        }
    }

    /// The mode named `id`.
    pub fn from_id(id: &str) -> Option<DrawStyle> {
        DrawStyle::ALL.into_iter().find(|s| s.id() == id)
    }
}

/// A fraction as a byte, rounded half up like JavaScript's `Math.round`.
fn to_byte(value: f64) -> u8 {
    (clamp01(value) * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8
}

/// Original: `FromHsv` (the hue wraps, saturation and value clamp) with the sextant formula of the control.
pub fn color_from_hsv(hue: f64, saturation: f64, value: f64, alpha: u8) -> Rgba {
    // 1. Wrap the hue into 0..1 and clamp the others
    let h = ((hue % 1.0) + 1.0) % 1.0;
    let s = clamp01(saturation);
    let v = clamp01(value);
    // 2. Which of the six sextants, and how far into it
    let scaled = h * 6.0;
    let sector = (scaled.floor() as usize) % 6;
    let fraction = scaled - scaled.floor();
    let p = v * (1.0 - s);
    let q = v * (1.0 - fraction * s);
    let t = v * (1.0 - (1.0 - fraction) * s);
    // 3. The sextant picks the channel order
    let (r, g, b) = match sector {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    Rgba {
        r: to_byte(r),
        g: to_byte(g),
        b: to_byte(b),
        a: alpha,
    }
}

/// Original: `UpdateFromPointer`: the colour after the pointer is at (`x`, `y`) in the field, or at `y` on the slider.
pub fn color_from_field(style: DrawStyle, color: Rgba, x: f64, y: f64, slider: bool) -> Rgba {
    let hsb = color_to_hsb(&color);
    let a = color.a;
    // The slider edits the axis the mode is named after
    if slider {
        // Each mode edits its own axis
        return match style {
            DrawStyle::Hue => color_from_hsv(1.0 - y, hsb.saturation, hsb.brightness, a),
            DrawStyle::Saturation => color_from_hsv(hsb.hue, 1.0 - y, hsb.brightness, a),
            DrawStyle::Brightness => color_from_hsv(hsb.hue, hsb.saturation, 1.0 - y, a),
            DrawStyle::Red => Rgba {
                r: to_byte(1.0 - y),
                ..color
            },
            DrawStyle::Green => Rgba {
                g: to_byte(1.0 - y),
                ..color
            },
            DrawStyle::Blue => Rgba {
                b: to_byte(1.0 - y),
                ..color
            },
        };
    }
    // The field edits the two other axes
    match style {
        DrawStyle::Hue => color_from_hsv(hsb.hue, x, 1.0 - y, a),
        DrawStyle::Saturation => color_from_hsv(x, hsb.saturation, 1.0 - y, a),
        DrawStyle::Brightness => color_from_hsv(x, 1.0 - y, hsb.brightness, a),
        DrawStyle::Red => Rgba {
            r: color.r,
            g: to_byte(1.0 - y),
            b: to_byte(x),
            a,
        },
        DrawStyle::Green => Rgba {
            r: to_byte(1.0 - y),
            g: color.g,
            b: to_byte(x),
            a,
        },
        DrawStyle::Blue => Rgba {
            r: to_byte(x),
            g: to_byte(1.0 - y),
            b: color.b,
            a,
        },
    }
}

/// Original: `GetBoxPoint`: where the selected colour sits in the field.
pub fn field_point(style: DrawStyle, color: Rgba) -> (f64, f64) {
    let hsb = color_to_hsb(&color);
    let (r, g, b) = (
        f64::from(color.r) / 255.0,
        f64::from(color.g) / 255.0,
        f64::from(color.b) / 255.0,
    );
    // Each mode's field axes (x, y) and their direction
    match style {
        DrawStyle::Hue => (hsb.saturation, 1.0 - hsb.brightness),
        DrawStyle::Saturation => (hsb.hue, 1.0 - hsb.brightness),
        DrawStyle::Brightness => (hsb.hue, 1.0 - hsb.saturation),
        DrawStyle::Red => (b, 1.0 - g),
        DrawStyle::Green => (b, 1.0 - r),
        DrawStyle::Blue => (r, 1.0 - g),
    }
}

/// Original: `GetSliderY`: where the selected colour sits on the slider (0 top .. 1 bottom).
pub fn slider_position(style: DrawStyle, color: Rgba) -> f64 {
    let hsb = color_to_hsb(&color);
    // The slider axis of each mode, flipped so full is at the top
    match style {
        DrawStyle::Hue => 1.0 - hsb.hue,
        DrawStyle::Saturation => 1.0 - hsb.saturation,
        DrawStyle::Brightness => 1.0 - hsb.brightness,
        DrawStyle::Red => 1.0 - f64::from(color.r) / 255.0,
        DrawStyle::Green => 1.0 - f64::from(color.g) / 255.0,
        DrawStyle::Blue => 1.0 - f64::from(color.b) / 255.0,
    }
}

/// Original: `GetPixelColor`: the colour drawn at (`x`, `y`) of the field, or at `y` of the slider, for the selected colour.
pub fn field_pixel(style: DrawStyle, color: Rgba, x: f64, y: f64, slider: bool) -> Rgba {
    let hsb = color_to_hsb(&color);
    // The slider shows the whole range of its axis
    if slider {
        // Each mode paints its own axis
        return match style {
            DrawStyle::Hue => color_from_hsv(1.0 - y, 1.0, 1.0, 255),
            DrawStyle::Saturation => color_from_hsv(hsb.hue, 1.0 - y, hsb.brightness, 255),
            DrawStyle::Brightness => color_from_hsv(hsb.hue, hsb.saturation, 1.0 - y, 255),
            DrawStyle::Red => Rgba {
                r: to_byte(1.0 - y),
                a: 255,
                ..color
            },
            DrawStyle::Green => Rgba {
                g: to_byte(1.0 - y),
                a: 255,
                ..color
            },
            DrawStyle::Blue => Rgba {
                b: to_byte(1.0 - y),
                a: 255,
                ..color
            },
        };
    }
    // The field shows the two axes that are not the slider's
    match style {
        DrawStyle::Hue => color_from_hsv(hsb.hue, x, 1.0 - y, 255),
        DrawStyle::Saturation => color_from_hsv(x, hsb.saturation, 1.0 - y, 255),
        DrawStyle::Brightness => color_from_hsv(x, 1.0 - y, hsb.brightness, 255),
        DrawStyle::Red => Rgba {
            r: color.r,
            g: to_byte(1.0 - y),
            b: to_byte(x),
            a: 255,
        },
        DrawStyle::Green => Rgba {
            r: to_byte(1.0 - y),
            g: color.g,
            b: to_byte(x),
            a: 255,
        },
        DrawStyle::Blue => Rgba {
            r: to_byte(x),
            g: to_byte(1.0 - y),
            b: color.b,
            a: 255,
        },
    }
}
