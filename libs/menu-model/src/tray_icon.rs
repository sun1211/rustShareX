//! Tray icon pixels: the ShareX logo (`docs/design/icon/icon.svg`), optionally white, with a progress ring that fills
//! clockwise from the top. The same logo, framed, is the Dock icon.
//!
//! Original: `TrayIconService` + `LucideTrayIcon`. Ported from: `$TS features/app-menu/tray-icon.ts`.
//! Changed on request: the body is the logo of the design, not the flat blue disc of the port.

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};
use std::f64::consts::PI;
use std::sync::Arc;
use sx_contracts::image::RgbaImage;

/// The logo as the design keeps it (the one file that decides the icon, so the pixels cannot drift from it).
const LOGO_SVG: &[u8] = include_bytes!("../../../docs/design/icon/icon.svg");

/// How to draw the icon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrayIconOptions {
    /// Width and height in pixels.
    pub size: u32,
    /// 0..100 draws the progress ring; `None` draws the plain icon.
    pub progress: Option<f64>,
    /// `UseWhiteShareXIcon`: a white logo instead of the coloured one.
    pub white: bool,
    /// macOS template images are black-on-transparent; the OS tints them.
    pub template: bool,
}

/// The progress ring colour (`#1074C1`, [`crate::TRAY_PROGRESS_COLOR`]).
const RING: [u8; 3] = [16, 116, 193];

/// A transparent `size`×`size` image.
fn blank(size: u32) -> RgbaImage {
    RgbaImage {
        width: size,
        height: size,
        data: Arc::from(vec![0_u8; size as usize * size as usize * 4]),
    }
}

/// Draw the logo into a `size`×`size` image, with `inset` transparent pixels on every side (straight alpha, not premultiplied).
///
/// A size or margin that leaves no room, or a logo that cannot be read, gives a transparent image: the icon is then
/// invisible, and the app keeps running.
pub fn render_logo(size: u32, inset: u32) -> RgbaImage {
    // The square left for the logo once the margin is taken off both sides
    let inner = size.saturating_sub(inset.saturating_mul(2));
    // Nothing to draw into
    if inner == 0 {
        return blank(size);
    }
    // Parse the SVG (the `<style>` classes give each petal its colour and outline) and make the canvas
    let (Ok(tree), Some(mut canvas)) = (
        Tree::from_data(LOGO_SVG, &Options::default()),
        Pixmap::new(size, size),
    ) else {
        // The logo cannot be read or the canvas cannot be made: draw nothing
        return blank(size);
    };
    // Fit the logo's square into the inner square, then move it in by the margin
    let scale = inner as f32 / tree.size().width().max(tree.size().height());
    let transform = Transform::from_scale(scale, scale).post_translate(inset as f32, inset as f32);
    resvg::render(&tree, transform, &mut canvas.as_mut());
    // The canvas holds premultiplied colours; the image contract (and the OS icon calls) hold straight ones
    let mut data = Vec::with_capacity(size as usize * size as usize * 4);
    // One pixel at a time, row by row
    for pixel in canvas.pixels() {
        let straight = pixel.demultiply();
        data.extend_from_slice(&[
            straight.red(),
            straight.green(),
            straight.blue(),
            straight.alpha(),
        ]);
    }
    RgbaImage {
        width: size,
        height: size,
        data: Arc::from(data),
    }
}

/// Draw the icon.
pub fn render_tray_icon(options: &TrayIconOptions) -> RgbaImage {
    let size = options.size;
    let side = f64::from(size);
    let logo = render_logo(size, 0);
    let mut data = logo.data.to_vec();
    let centre = (side - 1.0) / 2.0;
    let outer = side / 2.0 - 0.5;
    let ring_width = (side / 8.0).max(2.0);
    // The template variant is black, the white variant white; otherwise the logo keeps its own colours
    let flat = if options.template {
        Some([0, 0, 0])
    } else if options.white {
        Some([255, 255, 255])
    } else {
        None
    };
    // A template icon is black so the OS can tint it
    let ring = if options.template { [0, 0, 0] } else { RING };
    let fraction = options.progress.map(|p| p.clamp(0.0, 100.0) / 100.0);
    // Walk every pixel of the logo: a flat variant repaints it, the ring band shows progress over it
    for y in 0..size {
        for x in 0..size {
            let at = (y as usize * size as usize + x as usize) * 4;
            // A flat variant keeps the shape (the alpha) of the logo and loses its colours
            if let Some(colour) = flat {
                data[at..at + 3].copy_from_slice(&colour);
            }
            let dx = f64::from(x) - centre;
            let dy = f64::from(y) - centre;
            let distance = dx.hypot(dy);
            // Only the band of the outer circle shows progress, and only while progress is shown
            let Some(fraction) = fraction.filter(|_| distance <= outer && distance > outer - ring_width)
            else {
                continue;
            };
            // Angle clockwise from the top, 0..1
            let angle = ((dx.atan2(-dy) + PI * 2.0) % (PI * 2.0)) / (PI * 2.0);
            // The part already reached is solid, the rest is dimmed
            let alpha = if angle <= fraction { 255 } else { 90 };
            data[at..at + 4].copy_from_slice(&[ring[0], ring[1], ring[2], alpha]);
        }
    }
    RgbaImage {
        width: size,
        height: size,
        data: Arc::from(data),
    }
}
