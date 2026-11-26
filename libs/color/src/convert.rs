//! Conversions between RGB, HSB and CMYK and the colour picker's synchronised model. Original:
//! `ColorHelpers.{ColorToHSB,ColorToCMYK,HSBToColor,CMYKToColor}` and `MyColor`.

use crate::model::{Cmyk, Hsb, Rgba, create_cmyk, create_hsb, round_half_even, to_byte};

/// Original: `ColorToHSB` (the max/min/diff form, not the textbook one: results differ in the last bit).
pub fn color_to_hsb(c: &Rgba) -> Hsb {
    let (r, g, b) = (f64::from(c.r), f64::from(c.g), f64::from(c.b));
    // 1. Find the largest and smallest channel: R and G first, then B can raise the max or lower the min
    let (mut max, mut min) = if r > g { (r, g) } else { (g, r) };
    if b > max {
        max = b;
    } else if b < min {
        min = b;
    }
    // 2. Brightness is the max channel; saturation is the spread relative to it (black has none, avoids 0/0)
    let diff = max - min;
    let brightness = max / 255.0;
    // Black (max 0) has no saturation; this also avoids dividing by zero
    let saturation = if max == 0.0 { 0.0 } else { diff / max };
    // 3. Hue: 60° per sextant, scaled by the channel spread; grey (diff 0) has hue 0
    let q = if diff == 0.0 { 0.0 } else { 60.0 / diff };
    // The dominant channel picks the sextant offset: red 0°, green 120°, blue 240° (red with G < B wraps by +360°)
    let hue = if max == r {
        if g < b {
            (360.0 + q * (g - b)) / 360.0
        } else {
            (q * (g - b)) / 360.0
        }
    } else if max == g {
        (120.0 + q * (b - r)) / 360.0
    } else {
        (240.0 + q * (r - g)) / 360.0
    };
    create_hsb(hue, saturation, brightness, i32::from(c.a))
}

/// Original: `ColorToCMYK`. Pure black short-circuits to K = 1 (avoids 0/0 below).
pub fn color_to_cmyk(c: &Rgba) -> Cmyk {
    // Pure black short-circuits to K = 1
    if c.r == 0 && c.g == 0 && c.b == 0 {
        return create_cmyk(0.0, 0.0, 0.0, 1.0, i32::from(c.a));
    }
    // 1. Ink amounts without black: the complement of each channel
    let cyan = 1.0 - f64::from(c.r) / 255.0;
    let magenta = 1.0 - f64::from(c.g) / 255.0;
    let yellow = 1.0 - f64::from(c.b) / 255.0;
    // 2. Black (K) takes the common part of the three inks
    let key = cyan.min(magenta).min(yellow);
    // 3. Rescale the remaining ink to the space left after K (1 - key is non-zero here: pure black returned above)
    create_cmyk(
        (cyan - key) / (1.0 - key),
        (magenta - key) / (1.0 - key),
        (yellow - key) / (1.0 - key),
        key,
        i32::from(c.a),
    )
}

/// Original: `HSBToColor`. The 1530 = 6 × 255 factor maps a hue offset inside one sextant to a channel value.
pub fn hsb_to_color(hsb: &Hsb) -> Rgba {
    // 1. The brightest channel equals brightness; the dimmest is reduced by saturation
    let max = round_half_even(hsb.brightness * 255.0);
    let min = round_half_even((1.0 - hsb.saturation) * hsb.brightness * 255.0);
    // 2. q scales the hue position inside a sextant to the max-min range
    let q = (max - min) / 255.0;
    let h = hsb.hue;
    let rgba = |r: f64, g: f64, b: f64| Rgba {
        r: to_byte(r),
        g: to_byte(g),
        b: to_byte(b),
        a: hsb.alpha,
    };
    // 3. One branch per sextant (red→yellow→green→cyan→blue→magenta→red); the middle channel ramps up or down
    if (0.0..=1.0 / 6.0).contains(&h) {
        rgba(max, round_half_even((h - 0.0) * q * 1530.0 + min), min)
    } else if h <= 1.0 / 3.0 {
        rgba(round_half_even(-((h - 1.0 / 6.0) * q) * 1530.0 + max), max, min)
    } else if h <= 0.5 {
        rgba(min, max, round_half_even((h - 1.0 / 3.0) * q * 1530.0 + min))
    } else if h <= 2.0 / 3.0 {
        rgba(min, round_half_even(-((h - 0.5) * q) * 1530.0 + max), max)
    } else if h <= 5.0 / 6.0 {
        rgba(round_half_even((h - 2.0 / 3.0) * q * 1530.0 + min), min, max)
    } else if h <= 1.0 {
        rgba(max, min, round_half_even(-((h - 5.0 / 6.0) * q) * 1530.0 + max))
    } else {
        // Out of range (only reachable with a hand-built value): the original returns black
        rgba(0.0, 0.0, 0.0)
    }
}

/// Original: `CMYKToColor`.
pub fn cmyk_to_color(cmyk: &Cmyk) -> Rgba {
    // Pure K = 1 is black; return early so the general formula below needs no special case
    if cmyk.cyan == 0.0 && cmyk.magenta == 0.0 && cmyk.yellow == 0.0 && cmyk.key == 1.0 {
        return Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: cmyk.alpha,
        };
    }
    // Fold K back into each ink, then invert to the channel value
    let c = cmyk.cyan * (1.0 - cmyk.key) + cmyk.key;
    let m = cmyk.magenta * (1.0 - cmyk.key) + cmyk.key;
    let y = cmyk.yellow * (1.0 - cmyk.key) + cmyk.key;
    Rgba {
        r: to_byte(round_half_even((1.0 - c) * 255.0)),
        g: to_byte(round_half_even((1.0 - m) * 255.0)),
        b: to_byte(round_half_even((1.0 - y) * 255.0)),
        a: cmyk.alpha,
    }
}

/// The three views a colour picker keeps in sync. Edit one with the matching `color_model_from_*` function and the
/// rest follow. Original: `MyColor`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorModel {
    /// The RGB view.
    pub rgba: Rgba,
    /// The HSB view.
    pub hsb: Hsb,
    /// The CMYK view.
    pub cmyk: Cmyk,
}

/// A model edited in RGB: the other two views derive from it.
pub fn color_model_from_rgba(rgba: Rgba) -> ColorModel {
    ColorModel {
        rgba,
        hsb: color_to_hsb(&rgba),
        cmyk: color_to_cmyk(&rgba),
    }
}

/// A model edited in HSB: the edited view keeps its own values (the original does not round-trip it), the others
/// derive from RGB.
pub fn color_model_from_hsb(hsb: Hsb) -> ColorModel {
    let rgba = hsb_to_color(&hsb);
    ColorModel {
        rgba,
        hsb,
        cmyk: color_to_cmyk(&rgba),
    }
}

/// A model edited in CMYK: the edited view keeps its own values, the others derive from RGB.
pub fn color_model_from_cmyk(cmyk: Cmyk) -> ColorModel {
    let rgba = cmyk_to_color(&cmyk);
    ColorModel {
        rgba,
        hsb: color_to_hsb(&rgba),
        cmyk,
    }
}

/// True when the colour is not fully opaque.
pub fn is_transparent(c: &Rgba) -> bool {
    c.a < 255
}
