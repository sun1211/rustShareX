//! Blur while the camera moves: the picture is the average of what the camera sees while its shutter is open. A pan smears it in
//! one direction and a zoom away from the middle, which itself stays sharp.
//!
//! Original: none (deviation X19, plan v8 U-27).

use sx_studio_model::BlurTuning;
use sx_studio_motion::Camera;

/// Pictures in the average (`$RL` `cameraMotionBlur.ts:7`).
const TAPS: u32 = 13;
/// The speeds are those from one frame to the next at this rate.
const FRAMES_PER_SECOND: f64 = 60.0;
/// How many frames the shutter is open for a pan and for a zoom, at a strength of 1 (`:11-13`).
const OPEN: (f64, f64) = (3.0, 4.0);
/// The tuning at which those numbers hold.
const USUAL: (f64, f64) = (41.8, 1.0);
/// Width of the canvas at which the longest blur is in pixels.
const REFERENCE_WIDTH: f64 = 1920.0;
/// Shorter blur is not visible, in pixels.
const LEAST: f64 = 0.5;

/// Length of the pan blur in pixels to the right and down.
fn pan_of(camera: &Camera, amount: f64, tuning: &BlurTuning, canvas: (u32, u32)) -> (f64, f64) {
    let (width, height) = (f64::from(canvas.0), f64::from(canvas.1));
    let speed = (camera.pan.0 * width, camera.pan.1 * height);
    let scale = width / REFERENCE_WIDTH;
    let total = speed.0.hypot(speed.1);
    // Too slow to blur
    if total <= tuning.pan_velocity_threshold * scale {
        return (0.0, 0.0);
    }
    let open = amount * OPEN.0 * tuning.max_directional_blur_px / USUAL.0 / FRAMES_PER_SECOND;
    // Never longer than the limit
    let factor = open.min(tuning.max_directional_blur_px * scale / total.max(f64::MIN_POSITIVE));
    (speed.0 * factor, speed.1 * factor)
}

/// How much the picture grows while the shutter is open, as a share of its size.
fn growth_of(camera: &Camera, amount: f64, tuning: &BlurTuning) -> f64 {
    // Too slow to blur
    if camera.growth.abs() <= tuning.zoom_velocity_threshold {
        return 0.0;
    }
    let most = tuning.max_radial_blur_strength;
    (camera.growth / FRAMES_PER_SECOND * amount * OPEN.1 * most / USUAL.1).clamp(-most, most)
}

/// The cameras whose pictures make the frame of `camera`: only itself while nothing moves or with a blur of 0.
pub(crate) fn taps(camera: &Camera, amount: f64, tuning: &BlurTuning, canvas: (u32, u32)) -> Vec<Camera> {
    let (width, height) = (f64::from(canvas.0), f64::from(canvas.1));
    let pan = pan_of(camera, amount, tuning, canvas);
    let growth = growth_of(camera, amount, tuning);
    // The farthest points are in the corners, half a diagonal away
    if pan.0.hypot(pan.1) < LEAST && growth.abs() * width.hypot(height) / 2.0 < LEAST {
        return vec![*camera];
    }
    // The point of the scene in the middle of the picture
    let middle = ((0.5 - camera.x) / camera.scale, (0.5 - camera.y) / camera.scale);
    (0..TAPS)
        .map(|number| {
            // From half the time before to half after: -1/2 to 1/2
            let part = f64::from(number) / f64::from(TAPS - 1) - 0.5;
            let scale = camera.scale * (1.0 + growth * part);
            Camera {
                scale,
                x: 0.5 - middle.0 * scale + pan.0 / width * part,
                y: 0.5 - middle.1 * scale + pan.1 / height * part,
                ..*camera
            }
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// U-U27-2: however fast the pan, the blur is at most 41.8 pixels of a picture 1920 wide, and at most as much of a smaller one.
    /// Covers: [F-RL-LK-16]
    #[test]
    fn the_blur_has_a_longest_length() {
        // From a slow pan to an absurdly fast one, at the default and the greatest strength
        for (speed, amount) in [(0.05, 0.35), (1.0, 0.35), (3.0, 0.35), (50.0, 2.0)] {
            // Two sizes of the same picture
            for (canvas, most) in [((1920, 1080), 41.8), ((960, 540), 20.9)] {
                let camera = Camera {
                    scale: 1.8,
                    pan: (speed, speed / 2.0),
                    ..Camera::default()
                };
                let taps = taps(&camera, amount, &BlurTuning::default(), canvas);
                let (first, last) = (taps.first().unwrap(), taps.last().unwrap());
                let across = (last.x - first.x) * f64::from(canvas.0);
                let down = (last.y - first.y) * f64::from(canvas.1);
                let length = across.hypot(down);
                assert!(length <= most + 1e-9, "{speed}: {length}");
                assert!(speed < 0.5 || length > most * 0.4, "{speed}: {length}");
            }
        }
    }
}
