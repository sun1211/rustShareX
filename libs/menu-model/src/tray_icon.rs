//! Tray icon pixels: a filled disc, optionally white, with a progress ring that fills clockwise from the top.
//!
//! Original: `TrayIconService` + `LucideTrayIcon`. Ported from: `$TS features/app-menu/tray-icon.ts`.

use std::f64::consts::PI;
use std::sync::Arc;
use sx_contracts::image::RgbaImage;

/// How to draw the icon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrayIconOptions {
    /// Width and height in pixels.
    pub size: u32,
    /// 0..100 draws the progress ring; `None` draws the plain icon.
    pub progress: Option<f64>,
    /// `UseWhiteShareXIcon`: a white disc instead of the blue one.
    pub white: bool,
    /// macOS template images are black-on-transparent; the OS tints them.
    pub template: bool,
}

/// The blue disc colour (`#09AAFF`).
const BODY: [u8; 3] = [9, 170, 255];
/// The progress ring colour (`#1074C1`, [`crate::TRAY_PROGRESS_COLOR`]).
const RING: [u8; 3] = [16, 116, 193];

/// Draw the icon.
pub fn render_tray_icon(options: &TrayIconOptions) -> RgbaImage {
    let size = options.size;
    let side = f64::from(size);
    let mut data = vec![0_u8; size as usize * size as usize * 4];
    let centre = (side - 1.0) / 2.0;
    let outer = side / 2.0 - 0.5;
    let ring_width = (side / 8.0).max(2.0);
    // The template variant is black, the white variant white, otherwise the blue body
    let body = if options.template {
        [0, 0, 0]
    } else if options.white {
        [255, 255, 255]
    } else {
        BODY
    };
    // A template icon is black so the OS can tint it
    let ring = if options.template { [0, 0, 0] } else { RING };
    let fraction = options.progress.map(|p| p.clamp(0.0, 100.0) / 100.0);
    // Walk every pixel: outside the disc stays transparent, the ring band shows progress, the inside is the body
    for y in 0..size {
        for x in 0..size {
            let dx = f64::from(x) - centre;
            let dy = f64::from(y) - centre;
            let distance = dx.hypot(dy);
            // Outside the disc
            if distance > outer {
                continue;
            }
            let mut colour = body;
            let mut alpha = 255_u8;
            // Inside the ring band while progress is shown: filled part in the ring colour, the rest dimmed
            if let Some(fraction) = fraction.filter(|_| distance > outer - ring_width) {
                // Angle clockwise from the top, 0..1
                let angle = ((dx.atan2(-dy) + PI * 2.0) % (PI * 2.0)) / (PI * 2.0);
                colour = ring;
                // The part already reached is solid, the rest is dimmed
                alpha = if angle <= fraction { 255 } else { 90 };
            }
            let at = (y as usize * size as usize + x as usize) * 4;
            data[at..at + 4].copy_from_slice(&[colour[0], colour[1], colour[2], alpha]);
        }
    }
    RgbaImage {
        width: size,
        height: size,
        data: Arc::from(data),
    }
}
