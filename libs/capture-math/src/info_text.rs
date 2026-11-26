//! Text shown by the region overlay.
//!
//! Original: `RegionCaptureWindow.GetPointerInfoText`, `UpdateSelectionInfo`, `RegionCaptureOptions.CustomInfoText`.
//! Ported from: `$TS features/capture/info-text.ts`. The `$r`/`$hex` token expansion is injected as a formatter.

/// The default custom template.
pub const DEFAULT_CUSTOM_INFO_TEXT: &str = "X: $x, Y: $y$nR: $r, G: $g, B: $b$nHex: $hex";

/// A pixel colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelColor {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
}

/// Options of the pointer text.
#[derive(Clone, Debug)]
pub struct InfoTextOptions {
    /// `UseCustomInfoText`.
    pub use_custom_info_text: bool,
    /// `CustomInfoText`.
    pub custom_info_text: String,
}

/// .NET `Math.Round(double)`: halves go to the even neighbour.
pub fn round_even(x: f64) -> f64 {
    let f = x.floor();
    let d = x - f;
    // Below half down, above half up, exactly half to the even neighbour
    if d < 0.5 {
        f
    } else if d > 0.5 || f % 2.0 != 0.0 {
        f + 1.0
    } else {
        f
    }
}

/// Two upper-case hex digits.
fn hex2(n: u8) -> String {
    format!("{n:02X}")
}

/// Expands a template for a colour, a screen position and the new-line text.
pub type TemplateExpander = dyn Fn(&str, PixelColor, (f64, f64), &str) -> String;

/// `GetPointerInfoText`: the pointer is rounded and clamped into the image; the screen position adds the origin.
/// `expand` expands a custom template for a colour and screen position (the token formatter).
pub fn pointer_info_text(
    image_point: (f64, f64),
    image_size: (usize, usize),
    screen_origin: (f64, f64),
    pixel_at: &dyn Fn(usize, usize) -> PixelColor,
    options: &InfoTextOptions,
    expand: &TemplateExpander,
    new_line: &str,
) -> String {
    // 1. Pointer in image pixels, never outside the image
    let max_x = (image_size.0 as f64 - 1.0).max(0.0);
    let max_y = (image_size.1 as f64 - 1.0).max(0.0);
    let image_x = round_even(image_point.0).clamp(0.0, max_x);
    let image_y = round_even(image_point.1).clamp(0.0, max_y);
    let screen = (screen_origin.0 + image_x, screen_origin.1 + image_y);
    // 2. Plain position unless the user asked for the long form
    if !options.use_custom_info_text {
        return format!("X: {} Y: {}", screen.0, screen.1);
    }
    let color = pixel_at(image_x as usize, image_y as usize);
    // 3. A custom template wins
    if !options.custom_info_text.is_empty() {
        return expand(&options.custom_info_text, color, screen, new_line);
    }
    // An empty template falls back to a fixed RGB / hex / position text
    format!(
        "RGB: {}, {}, {}{nl}Hex: {}{}{}{nl}X: {} Y: {}",
        color.r,
        color.g,
        color.b,
        hex2(color.r),
        hex2(color.g),
        hex2(color.b),
        screen.0,
        screen.1,
        nl = new_line
    )
}

/// `UpdateSelectionInfo` text: rounded size, at least 1 in each direction, "W × H".
pub fn selection_info_text(width: f64, height: f64) -> String {
    format!("{} × {}", round_even(width).max(1.0), round_even(height).max(1.0))
}

/// The label sits 8 DIP below the selection's bottom-left corner, inside the overlay horizontally; when it would run
/// off the bottom it goes above the selection (a label is 36 DIP tall).
pub fn selection_info_position(
    left: f64,
    top: f64,
    bottom: f64,
    scale: f64,
    overlay: (f64, f64),
) -> (f64, f64) {
    let s = scale.max(1.0);
    let x = (left / s).clamp(0.0, (overlay.0 - 100.0).max(0.0));
    let mut y = bottom / s + 8.0;
    // Not enough room below: flip above the selection
    if y + 36.0 > overlay.1 {
        y = (top / s - 36.0).max(0.0);
    }
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(_: usize, _: usize) -> PixelColor {
        PixelColor { r: 255, g: 128, b: 0 }
    }

    fn expand(t: &str, _: PixelColor, s: (f64, f64), _: &str) -> String {
        format!("{t}@{},{}", s.0, s.1)
    }

    fn opts(custom: bool, text: &str) -> InfoTextOptions {
        InfoTextOptions {
            use_custom_info_text: custom,
            custom_info_text: text.into(),
        }
    }

    /// Covers: [FS-05-12]
    #[test]
    fn rounds_halves_to_even() {
        assert_eq!(
            [
                round_even(0.5),
                round_even(1.5),
                round_even(2.5),
                round_even(2.4),
                round_even(2.6)
            ],
            [0.0, 2.0, 2.0, 2.0, 3.0]
        );
    }

    /// Covers: [FS-05-12]
    #[test]
    fn shows_the_pointer_position_clamped_into_the_image() {
        // Ported: capture.test.ts "shows the pointer position clamped into the image"
        let text = |p, o| pointer_info_text(p, (100, 50), (-1920.0, 10.0), &pixel, &o, &expand, "\n");
        assert_eq!(text((10.4, 20.6), opts(false, "")), "X: -1910 Y: 31");
        assert_eq!(text((-5.0, 999.0), opts(false, "")), "X: -1920 Y: 59");
        assert_eq!(text((2.5, 0.0), opts(true, "T")), "T@-1918,10");
        // An empty template falls back to the fixed text
        assert_eq!(
            text((0.0, 0.0), opts(true, "")),
            "RGB: 255, 128, 0\nHex: FF8000\nX: -1920 Y: 10"
        );
        // Edge: an empty image does not panic
        let _ = pointer_info_text(
            (1.0, 1.0),
            (0, 0),
            (0.0, 0.0),
            &pixel,
            &opts(false, ""),
            &expand,
            "\n",
        );
    }

    /// Covers: [FS-05-12]
    #[test]
    fn formats_the_selection_size_and_places_the_label() {
        // Ported: capture.test.ts "formats the selection size and places the label"
        assert_eq!(selection_info_text(300.4, 200.5), "300 × 200");
        assert_eq!(selection_info_text(0.0, 0.2), "1 × 1");
        assert_eq!(
            selection_info_position(100.0, 100.0, 300.0, 1.0, (1920.0, 1080.0)),
            (100.0, 308.0)
        );
        // Clamped to the right; flipped above at the bottom
        assert_eq!(
            selection_info_position(5000.0, 1000.0, 1070.0, 1.0, (1920.0, 1080.0)),
            (1820.0, 964.0)
        );
        assert_eq!(
            selection_info_position(-5.0, 10.0, 20.0, 1.0, (1920.0, 20.0)).1,
            0.0
        );
    }
}
