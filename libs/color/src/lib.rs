//! Colour models and conversions (RGB, HSB, CMYK, hex, decimal), the colour picker's text parsing and recent-colour
//! rules, named colours and the analysis helpers. Gradients and colour matrices live in the raster/effects libs.
//!
//! Everything is pure arithmetic on plain values, with the original's rounding rules (half-to-even, truncation,
//! single-precision lerp) so results match it to the last bit.

mod analysis;
mod convert;
mod known;
mod model;
mod recent;
mod text;

pub use analysis::{
    BLACK, STANDARD_COLORS, WHITE, color_difference, colors_are_close, darker_color,
    deterministic_string_to_color, is_dark_color, is_light_color, lerp_color, lerp_float, lighter_color,
    perceived_brightness, random_color, visible_color,
};
pub use convert::{
    ColorModel, cmyk_to_color, color_model_from_cmyk, color_model_from_hsb, color_model_from_rgba,
    color_to_cmyk, color_to_hsb, hsb_to_color, is_transparent,
};
pub use known::{KnownColor, find_closest_known_color, known_colors};
pub use model::{
    Cmyk, ColorFormat, Hsb, Rgba, brightness100, clamp_byte, clamp01, create_cmyk, create_hsb, create_rgba,
    hsb_from_display, hue360, round_half_even, saturation100,
};
pub use recent::{RECENT_COLORS_MAX, add_recent_color, recent_color_to_text, recent_colors_from_settings};
pub use text::{
    color_to_decimal, color_to_hex, decimal_to_color, decimal_to_hex, describe_color_model, hex_to_color,
    parse_color,
};
