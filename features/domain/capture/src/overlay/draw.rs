//! The region overlay's picture as a list of drawing operations (S-CAP-01)..

use super::options::RegionCaptureOptions;
use super::state::{OverlayState, Pt};
use sx_capture_math::RgbaImage;
use sx_geometry::{Image, Rect};

/// A rectangle in the overlay's own pixels (the display's top-left is 0,0).
pub type LocalRect = Rect<Image>;

/// A colour with a fractional alpha (the `$TS` canvas strings).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha 0..=1.
    pub a: f64,
}

/// One drawing operation, in paint order.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// The whole frozen frame, scaled to the overlay.
    Frame,
    /// A filled rectangle.
    Fill {
        /// Where.
        rect: LocalRect,
        /// With what.
        color: Color,
    },
    /// Makes a rectangle fully transparent.
    Clear {
        /// Where.
        rect: LocalRect,
    },
    /// The frozen frame's part `src` (frame pixels) drawn un-dimmed at `dst`.
    CutOut {
        /// Frame pixels.
        src: LocalRect,
        /// Overlay pixels.
        dst: LocalRect,
    },
    /// A rectangle outline.
    Stroke {
        /// Where.
        rect: LocalRect,
        /// With what.
        color: Color,
        /// Line width.
        width: f64,
    },
    /// Line segments `[x0, y0, x1, y1]`.
    Lines {
        /// The segments.
        segments: Vec<[f64; 4]>,
        /// With what.
        color: Color,
        /// Line width.
        width: f64,
    },
    /// One line of text, baseline at `y`.
    Text {
        /// The text.
        text: String,
        /// Left.
        x: f64,
        /// Baseline.
        y: f64,
        /// Font size.
        size: f64,
        /// With what.
        color: Color,
    },
    /// The enlarged pixels with their grid.
    Magnifier {
        /// The box.
        rect: LocalRect,
        /// Clipped to a disc.
        circle: bool,
        /// The sampled block.
        block: RgbaImage,
        /// The grid cells and outlines.
        grid: sx_capture_math::magnifier::MagnifierGridLayout,
    },
}

/// What one overlay paints.
pub struct DrawInput<'a> {
    /// Live selection: the screen is behind the window.
    pub live: bool,
    /// Pixel size of the frozen frame when it differs from `size`.
    pub frame_size: Option<(f64, f64)>,
    /// The frame's pixels for the magnifier and the colour info.
    pub pixels: Option<&'a RgbaImage>,
    /// The display's origin in virtual physical pixels.
    pub origin: Pt,
    /// The overlay's size in its pixels.
    pub size: (f64, f64),
    /// Overlay pixels per DIP.
    pub scale_factor: f64,
    /// The state.
    pub state: &'a OverlayState,
    /// The options.
    pub options: &'a RegionCaptureOptions,
    /// The pointer is on this display, and a click beside every window takes the display.
    pub takes_display: bool,
}

// Design S-CAP-01: accent frame and handles, the HUD is always dark (kit .hud-text), the crosshair is 55 % white
const ACCENT: Color = Color {
    r: 0x09,
    g: 0xAA,
    b: 0xFF,
    a: 1.0,
};
const HUD_BACKGROUND: Color = Color {
    r: 15,
    g: 16,
    b: 20,
    a: 0.82,
};
const CROSSHAIR: Color = Color {
    r: 255,
    g: 255,
    b: 255,
    a: 0.55,
};
const WHITE: Color = Color {
    r: 255,
    g: 255,
    b: 255,
    a: 1.0,
};

fn lrect(x: f64, y: f64, w: f64, h: f64) -> LocalRect {
    Rect::new(x, y, w, h)
}

/// Dim strength is a percentage of black (Original: `BackgroundDimStrength`).
pub fn dim_color(strength: f64) -> Color {
    Color {
        r: 0,
        g: 0,
        b: 0,
        a: strength.clamp(0.0, 100.0) / 100.0,
    }
}

/// A virtual-pixel point in the overlay's own pixels.
fn local(p: Pt, origin: Pt) -> Pt {
    Pt {
        x: p.x - origin.x,
        y: p.y - origin.y,
    }
}

/// The operations that paint one frame.
pub fn build_scene(input: &DrawInput<'_>) -> Vec<Op> {
    let (width, height) = input.size;
    let state = input.state;
    let mut ops = Vec::new();
    let selection = state
        .selection
        .map(|s| lrect(s.x - input.origin.x, s.y - input.origin.y, s.width, s.height));
    // 1. The frozen screen (live selection: the real screen is behind the transparent window)
    if !input.live {
        ops.push(Op::Frame);
    }
    // 2. Dim everything, then draw the selection un-dimmed on top of the dim
    // Live: never fully transparent, because Windows lets clicks fall through pixels with alpha 0 and the overlay must catch them
    let strength = if input.live {
        input.options.background_dim_strength.max(1.0)
    } else {
        input.options.background_dim_strength
    };
    ops.push(Op::Fill {
        rect: lrect(0.0, 0.0, width, height),
        color: dim_color(strength),
    });
    // Only a selection in progress changes the picture
    if let Some(sel) = selection {
        if input.live {
            // Live: the selection is cut out of the dim and kept at a barely visible alpha so it still receives the pointer
            ops.push(Op::Clear { rect: sel });
            ops.push(Op::Fill {
                rect: sel,
                color: Color {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 0.01,
                },
            });
        } else {
            push_bright_cut_out(input, sel, &mut ops);
        }
        push_selection_frame(input, sel, &mut ops);
    }
    // 3. The hovered window outline while nothing is being created
    if let (Some(hover), None, super::state::Mode::Idle) = (&state.hover, selection, state.mode) {
        let b = hover.bounds;
        ops.push(Op::Stroke {
            rect: lrect(b.x - input.origin.x, b.y - input.origin.y, b.width, b.height),
            color: ACCENT,
            width: 2.0,
        });
    }
    // The Studio takes the whole display where no window is; the line is inside, or half of it would be off the screen
    if let (true, None, None) = (input.takes_display, &state.hover, selection) {
        ops.push(Op::Stroke {
            rect: lrect(1.0, 1.0, width - 2.0, height - 2.0),
            color: ACCENT,
            width: 2.0,
        });
    }
    push_crosshair(input, &mut ops);
    // 4. Magnifier and info follow the pointer
    if state.magnifier_on {
        push_magnifier(input, &mut ops);
    }
    // The info box is optional (the `ShowInfo` option)
    if input.options.show_info {
        push_pointer_info(input, &mut ops);
    }
    ops
}

/// Redraws only the selected part of the frozen frame over the dim: one source-rect blit of the selection.
fn push_bright_cut_out(input: &DrawInput<'_>, selection: LocalRect, ops: &mut Vec<Op>) {
    let (width, height) = input.size;
    // 1. The part of the selection on this display (a selection can span displays)
    let x0 = selection.x.max(0.0);
    let y0 = selection.y.max(0.0);
    let x1 = width.min(selection.x + selection.width);
    let y1 = height.min(selection.y + selection.height);
    // Nothing of the selection is on this display
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    // 2. Overlay pixels to frame pixels (the frame can be larger than the overlay on a scaled display)
    let (frame_w, frame_h) = input.frame_size.unwrap_or(input.size);
    let (sx, sy) = (frame_w / width, frame_h / height);
    ops.push(Op::CutOut {
        src: lrect(x0 * sx, y0 * sy, (x1 - x0) * sx, (y1 - y0) * sy),
        dst: lrect(x0, y0, x1 - x0, y1 - y0),
    });
}

fn push_selection_frame(input: &DrawInput<'_>, sel: LocalRect, ops: &mut Vec<Op>) {
    let scale = input.scale_factor;
    // Selection frame: 1.5 px accent line (design .sel-rect)
    ops.push(Op::Stroke {
        rect: lrect(sel.x + 0.5, sel.y + 0.5, sel.width, sel.height),
        color: ACCENT,
        width: 1.5,
    });
    // Resize nodes appear once the selection is big enough to adjust
    if sel.width >= 5.0 && sel.height >= 5.0 && input.state.mode != super::state::Mode::Creating {
        let physical = Rect::new(sel.x, sel.y, sel.width, sel.height);
        // Each handle is a white square with an accent border (design .handle-dot): accent 9 px under a white 6 px
        for node in super::state::NODES {
            let p = super::state::node_point(physical, node);
            ops.push(Op::Fill {
                rect: lrect(p.x - 4.5, p.y - 4.5, 9.0, 9.0),
                color: ACCENT,
            });
            ops.push(Op::Fill {
                rect: lrect(p.x - 3.0, p.y - 3.0, 6.0, 6.0),
                color: WHITE,
            });
        }
    }
    // Size label below (or above) the selection
    let label = sx_capture_math::info_text::selection_info_text(sel.width, sel.height);
    let (px, py) = sx_capture_math::info_text::selection_info_position(
        sel.x,
        sel.y,
        sel.y + sel.height,
        scale,
        (input.size.0 / scale, input.size.1 / scale),
    );
    ops.push(Op::Fill {
        rect: lrect(px * scale, py * scale, 100.0 * scale, 24.0 * scale),
        color: HUD_BACKGROUND,
    });
    ops.push(Op::Text {
        text: label,
        x: px * scale + 8.0,
        y: py * scale + 16.0 * scale,
        size: 11.0 * scale,
        color: WHITE,
    });
}

fn push_crosshair(input: &DrawInput<'_>, ops: &mut Vec<Op>) {
    let pointer = local(input.state.pointer, input.origin);
    // Full-screen lines through the pointer
    if input.options.show_screen_crosshair {
        ops.push(Op::Lines {
            segments: vec![
                [pointer.x + 0.5, 0.0, pointer.x + 0.5, input.size.1],
                [0.0, pointer.y + 0.5, input.size.0, pointer.y + 0.5],
            ],
            color: CROSSHAIR,
            width: 1.0,
        });
    }
    // A short cross at the pointer
    if input.options.show_center_crosshair {
        ops.push(Op::Lines {
            segments: vec![
                [pointer.x - 8.0, pointer.y + 0.5, pointer.x + 8.0, pointer.y + 0.5],
                [pointer.x + 0.5, pointer.y - 8.0, pointer.x + 0.5, pointer.y + 8.0],
            ],
            color: CROSSHAIR,
            width: 1.0,
        });
    }
}

fn push_magnifier(input: &DrawInput<'_>, ops: &mut Vec<Op>) {
    // Without readable pixels there is nothing to enlarge
    let Some(pixels) = input.pixels else {
        return;
    };
    let pointer = local(input.state.pointer, input.origin);
    let count = usize::try_from(input.state.magnifier_count).unwrap_or(1).max(1);
    // JS `Math.round`: halves go up
    let block = sx_capture_math::magnifier::sample_magnifier(
        pixels,
        (pointer.x + 0.5).floor() as i64,
        (pointer.y + 0.5).floor() as i64,
        count,
    );
    let size = input.options.magnifier_size;
    let boxed = size * input.scale_factor;
    // Place the magnifier right-below the pointer, flipping when it would leave the display
    let x = if pointer.x + 20.0 + boxed > input.size.0 {
        pointer.x - 20.0 - boxed
    } else {
        pointer.x + 20.0
    };
    // Flip the info box above the pointer when it would run off the display's bottom edge
    let y = if pointer.y + 20.0 + boxed > input.size.1 {
        pointer.y - 20.0 - boxed
    } else {
        pointer.y + 20.0
    };
    let grid = sx_capture_math::magnifier::layout_magnifier_grid(count, size, size, input.scale_factor, x, y);
    ops.push(Op::Magnifier {
        rect: lrect(x, y, boxed, boxed),
        circle: !input.options.use_square_magnifier,
        block,
        grid,
    });
}

/// The text beside the pointer: "X: x Y: y", or the custom template with the colour tokens expanded.
pub fn pointer_info_of(
    pointer: Pt,
    origin: Pt,
    size: (f64, f64),
    pixels: Option<&RgbaImage>,
    options: &RegionCaptureOptions,
) -> String {
    use sx_capture_math::info_text::{InfoTextOptions, PixelColor, pointer_info_text};
    // The colour under a pixel; black while the frame is still decoding
    let pixel_at = |x: usize, y: usize| {
        let at = pixels.map(|p| (y * p.width + x) * 4);
        // Both the pixels and a pointer position are needed to read the colour under the pointer
        match (pixels, at) {
            (Some(p), Some(at)) => PixelColor {
                r: p.data.get(at).copied().unwrap_or(0),
                g: p.data.get(at + 1).copied().unwrap_or(0),
                b: p.data.get(at + 2).copied().unwrap_or(0),
            },
            _ => PixelColor { r: 0, g: 0, b: 0 },
        }
    };
    let expand = |template: &str, c: PixelColor, pos: (f64, f64), new_line: &str| {
        sx_tokens::format_pixel_info(
            template,
            &sx_tokens::PixelColor {
                r: c.r,
                g: c.g,
                b: c.b,
            },
            &sx_tokens::PixelPosition {
                x: pos.0 as i32,
                y: pos.1 as i32,
            },
            new_line,
        )
    };
    let local_pointer = local(pointer, origin);
    pointer_info_text(
        (local_pointer.x, local_pointer.y),
        (size.0 as usize, size.1 as usize),
        (origin.x, origin.y),
        &pixel_at,
        &InfoTextOptions {
            use_custom_info_text: options.use_custom_info_text,
            custom_info_text: options.custom_info_text.clone(),
        },
        &expand,
        "\n",
    )
}

fn push_pointer_info(input: &DrawInput<'_>, ops: &mut Vec<Op>) {
    // 1. The info text for the pointer (custom template or position); 2. one line per row, drawn beside the pointer
    let pointer = local(input.state.pointer, input.origin);
    let text = pointer_info_of(
        input.state.pointer,
        input.origin,
        input.size,
        input.pixels,
        input.options,
    );
    let lines: Vec<&str> = text.split('\n').collect();
    let font = 11.0 * input.scale_factor;
    let line_height = 14.0 * input.scale_factor;
    // Dark HUD plate behind the text (design .hud-text), as wide as its longest line
    let widest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f64 * font * 0.62;
    ops.push(Op::Fill {
        rect: lrect(
            pointer.x + 24.0 - 8.0,
            pointer.y - 8.0 - font - 4.0,
            widest + 16.0,
            lines.len() as f64 * line_height + 10.0,
        ),
        color: HUD_BACKGROUND,
    });
    // Each template line sits 14 DIP below the previous one, starting just above the pointer
    for (row, line) in lines.iter().enumerate() {
        ops.push(Op::Text {
            text: (*line).to_owned(),
            x: pointer.x + 24.0,
            y: pointer.y - 8.0 + row as f64 * line_height,
            size: font,
            color: WHITE,
        });
    }
}

#[cfg(test)]
#[path = "draw_tests.rs"]
mod tests;
