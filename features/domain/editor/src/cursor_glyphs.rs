//! Pictures for the Cursor annotation (28 cursor types). Ported from `$TS packages/ui-dom/src/editor/pickers/cursor-images.ts`.
//!
//! The original uses OS cursor images plus 13 bundled `.cur` files; the port draws one simple vector glyph per type so
//! the result is the same on every OS: white with a black outline on a 32 x 32 grid.

use sx_annotations::CursorType;
use sx_color::Rgba;
use sx_geometry::{Image, Rect};
use sx_raster::{Paint, PaintStyle, Path, RgbaImage, Surface};

/// The 28 cursor types.
pub const ALL_CURSOR_TYPES: [CursorType; 28] = [
    CursorType::AppStarting,
    CursorType::Arrow,
    CursorType::Cross,
    CursorType::Default,
    CursorType::Hand,
    CursorType::Help,
    CursorType::HSplit,
    CursorType::IBeam,
    CursorType::No,
    CursorType::NoMove2D,
    CursorType::NoMoveHoriz,
    CursorType::NoMoveVert,
    CursorType::PanEast,
    CursorType::PanNE,
    CursorType::PanNorth,
    CursorType::PanNW,
    CursorType::PanSE,
    CursorType::PanSouth,
    CursorType::PanSW,
    CursorType::PanWest,
    CursorType::SizeAll,
    CursorType::SizeNESW,
    CursorType::SizeNS,
    CursorType::SizeNWSE,
    CursorType::SizeWE,
    CursorType::UpArrow,
    CursorType::VSplit,
    CursorType::WaitCursor,
];

const ARROW: &str = "M4 2 L4 24 L10 18 L14 28 L18 26 L14 17 L22 17 Z";
const UP_ARROW: &str = "M16 2 L6 14 H12 V30 H20 V14 H26 Z";
const CROSS: &str = "M15 2 H17 V13 H28 V15 H17 V30 H15 V15 H2 V13 H15 Z";
const IBEAM: &str = "M10 4 H22 V6 H17 V26 H22 V28 H10 V26 H15 V6 H10 Z";
const HAND: &str =
    "M12 29 L6 19 L8 17 L12 21 V7 H15 V15 H17 V5 H20 V15 H22 V8 H25 V15 H27 V11 H30 V21 L26 29 Z";
const HOURGLASS: &str = "M8 3 H24 V7 L18 15 L24 23 V29 H8 V23 L14 15 L8 7 Z";
const SIZE_NS: &str = "M16 2 L23 11 H18 V21 H23 L16 30 L9 21 H14 V11 H9 Z";
const SPLIT_V: &str =
    "M16 2 L22 9 H18 V13 H14 V9 H10 Z M16 30 L22 23 H18 V19 H14 V23 H10 Z M3 15 H29 V17 H3 Z";
/// A small pan triangle pointing up inside a ring; rotated for the eight directions.
const PAN: &str = "M16 4 L22 12 H10 Z M16 16 m-4 0 a4 4 0 1 0 8 0 a4 4 0 1 0 -8 0";
const SIZE_ALL: &str =
    "M16 2 L23 11 H18 V21 H23 L16 30 L9 21 H14 V11 H9 Z M2 16 L11 9 V14 H21 V9 L30 16 L21 23 V18 H11 V23 Z";
const NO: &str = "M16 3 a13 13 0 1 0 0.01 0 Z M7 7 L25 25";
const NO_MOVE_2D: &str = "M16 2 L21 8 H11 Z M16 30 L21 24 H11 Z M2 16 L8 11 V21 Z M30 16 L24 11 V21 Z";
const NO_MOVE_HORIZ: &str = "M2 16 L8 11 V21 Z M30 16 L24 11 V21 Z";
const NO_MOVE_VERT: &str = "M16 2 L21 8 H11 Z M16 30 L21 24 H11 Z";

/// The path and rotation that draw a cursor type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    /// SVG-style path data on the 32 x 32 grid.
    pub path: &'static str,
    /// Degrees clockwise around the centre.
    pub angle: f64,
}

/// A glyph that reuses another type's path just turns it.
const fn turned(path: &'static str, angle: f64) -> Glyph {
    Glyph { path, angle }
}

/// The glyph of a type; every type has one.
#[must_use]
pub const fn cursor_glyph(kind: CursorType) -> Glyph {
    match kind {
        CursorType::SizeWE => turned(SIZE_NS, 90.0),
        CursorType::SizeNESW => turned(SIZE_NS, 45.0),
        CursorType::SizeNWSE => turned(SIZE_NS, -45.0),
        CursorType::HSplit => turned(SPLIT_V, 90.0),
        CursorType::PanNorth => turned(PAN, 0.0),
        CursorType::PanNE => turned(PAN, 45.0),
        CursorType::PanEast => turned(PAN, 90.0),
        CursorType::PanSE => turned(PAN, 135.0),
        CursorType::PanSouth => turned(PAN, 180.0),
        CursorType::PanSW => turned(PAN, 225.0),
        CursorType::PanWest => turned(PAN, 270.0),
        CursorType::PanNW => turned(PAN, 315.0),
        CursorType::Arrow | CursorType::Default | CursorType::Help | CursorType::AppStarting => {
            turned(ARROW, 0.0)
        }
        CursorType::Cross => turned(CROSS, 0.0),
        CursorType::IBeam => turned(IBEAM, 0.0),
        CursorType::Hand => turned(HAND, 0.0),
        CursorType::UpArrow => turned(UP_ARROW, 0.0),
        CursorType::WaitCursor => turned(HOURGLASS, 0.0),
        CursorType::SizeNS => turned(SIZE_NS, 0.0),
        CursorType::VSplit => turned(SPLIT_V, 0.0),
        CursorType::SizeAll => turned(SIZE_ALL, 0.0),
        CursorType::No => turned(NO, 0.0),
        CursorType::NoMove2D => turned(NO_MOVE_2D, 0.0),
        CursorType::NoMoveHoriz => turned(NO_MOVE_HORIZ, 0.0),
        CursorType::NoMoveVert => turned(NO_MOVE_VERT, 0.0),
    }
}

/// Tokens of path data: command letters and numbers.
fn tokens(data: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut number = String::new();
    // Split letters, spaces and signs into tokens; a minus sign starts a new number
    for ch in data.chars() {
        // Letters and separators close the pending number
        if ch.is_ascii_alphabetic() || ch == ' ' || ch == '-' {
            // A finished number goes out before the separator
            if !number.is_empty() {
                out.push(std::mem::take(&mut number));
            }
            // Letters are commands of their own; a minus starts the next number
            if ch.is_ascii_alphabetic() {
                out.push(ch.to_string());
            } else if ch == '-' {
                number.push(ch);
            }
        } else {
            number.push(ch);
        }
    }
    // The last number
    if !number.is_empty() {
        out.push(number);
    }
    out
}

/// Adds the circular arc from `from` to `to` (radius `r`, SVG large and sweep flags) to the path.
fn arc(path: &mut Path, from: (f64, f64), r: f64, large: bool, sweep: bool, to: (f64, f64)) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let chord = dx.hypot(dy);
    // A zero chord draws nothing
    if chord <= f64::EPSILON {
        return;
    }
    let (mx, my) = (f64::midpoint(from.0, to.0), f64::midpoint(from.1, to.1));
    let h = (r * r - chord * chord / 4.0).max(0.0).sqrt();
    let (nx, ny) = (-dy / chord, dx / chord);
    // Two circles pass through both points; the flags pick the one whose arc is as long as asked
    for sign in [1.0, -1.0] {
        let centre = (mx + sign * h * nx, my + sign * h * ny);
        let a1 = (from.1 - centre.1).atan2(from.0 - centre.0).to_degrees();
        let a2 = (to.1 - centre.1).atan2(to.0 - centre.0).to_degrees();
        // Clockwise (positive on screen) when the sweep flag is set
        let mut delta = (a2 - a1).rem_euclid(360.0);
        // The counter-clockwise sweep runs the other way round
        if !sweep {
            delta -= 360.0;
        }
        // The arc has the wanted length: over half the circle exactly when `large`
        if (delta.abs() > 180.0) == large || h == 0.0 {
            let oval = Rect::<Image>::new(centre.0 - r, centre.1 - r, 2.0 * r, 2.0 * r);
            path.arc_to(oval, a1, delta, false);
            // The first matching centre is the one used
            return;
        }
    }
}

/// Builds the path of an SVG-style data string (M, m, L, H, V, Z and circular `a` arcs).
fn build_path(data: &str) -> Path {
    let toks = tokens(data);
    let mut path = Path::new();
    let (mut x, mut y) = (0.0_f64, 0.0_f64);
    let (mut i, mut cmd) = (0, "");
    let num = |i: usize| toks.get(i).and_then(|t| t.parse::<f64>().ok()).unwrap_or(0.0);
    // Walk the tokens: a letter selects the command, numbers feed it
    while i < toks.len() {
        let t = toks[i].as_str();
        // A letter starts a command
        if t.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            cmd = t;
            i += 1;
            // Z takes no numbers
            if cmd == "Z" {
                path.close();
            }
            continue;
        }
        // Each command draws its segment
        match cmd {
            "M" => {
                (x, y) = (num(i), num(i + 1));
                path.move_to(x, y);
                i += 2;
            }
            "m" => {
                (x, y) = (x + num(i), y + num(i + 1));
                path.move_to(x, y);
                i += 2;
            }
            "L" => {
                (x, y) = (num(i), num(i + 1));
                path.line_to(x, y);
                i += 2;
            }
            "H" => {
                x = num(i);
                path.line_to(x, y);
                i += 1;
            }
            "V" => {
                y = num(i);
                path.line_to(x, y);
                i += 1;
            }
            "a" => {
                let to = (x + num(i + 5), y + num(i + 6));
                arc(&mut path, (x, y), num(i), num(i + 3) > 0.5, num(i + 4) > 0.5, to);
                (x, y) = to;
                i += 7;
            }
            // Unknown command data is skipped so the loop always ends
            _ => i += 1,
        }
    }
    path
}

/// The glyph as pixels (`size` x `size`); `None` for size 0.
#[must_use]
pub fn render_cursor_image(kind: CursorType, size: u32) -> Option<RgbaImage> {
    // Nothing to draw into
    if size == 0 {
        return None;
    }
    let glyph = cursor_glyph(kind);
    let mut surface = Surface::new(size, size).ok()?;
    let s = f64::from(size);
    surface.save();
    // Rotated glyphs turn around the centre of the canvas, then the 32 grid is scaled to the size
    surface.translate(s / 2.0, s / 2.0).ok()?;
    surface.rotate(glyph.angle).ok()?;
    surface.translate(-s / 2.0, -s / 2.0).ok()?;
    surface.scale(s / 32.0, s / 32.0).ok()?;
    let path = build_path(glyph.path);
    let fill = Paint {
        color: Rgba {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        },
        ..Paint::default()
    };
    let outline = Paint {
        color: Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        },
        style: PaintStyle::Stroke,
        stroke_width: 1.5,
        ..Paint::default()
    };
    surface.draw_path(&path, &fill).ok()?;
    surface.draw_path(&path, &outline).ok()?;
    surface.restore();
    surface.read_rgba().ok()
}
