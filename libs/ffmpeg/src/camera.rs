//! The camera overlay of a screen recording: the camera input is scaled to a share of the capture width, optionally
//! masked to a circle, and overlaid in a corner with a margin. Only the filter text is built here.
//!
//! Original: `CameraOverlay` + `CameraCircleShader`.
//! Ported from: `$TS packages/core/src/formats/ffmpeg/camera-overlay.ts`.

/// The corner the overlay sits in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraOverlayPosition {
    /// Top left corner.
    TopLeft,
    /// Top right corner.
    TopRight,
    /// Bottom left corner.
    BottomLeft,
    /// Bottom right corner.
    BottomRight,
}

impl CameraOverlayPosition {
    /// Reads the settings name; an unknown name falls back to `TopLeft` like the `$TS` filter did.
    pub fn from_name(name: &str) -> Self {
        // Only the three right/bottom names differ from the default corner
        match name {
            "TopRight" => Self::TopRight,
            "BottomLeft" => Self::BottomLeft,
            "BottomRight" => Self::BottomRight,
            _ => Self::TopLeft,
        }
    }
}

/// The overlay shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraOverlayShape {
    /// Keeps the camera's aspect ratio.
    Rectangle,
    /// Square crop masked to the inscribed circle.
    Circle,
}

impl CameraOverlayShape {
    /// Reads the settings name; anything but `Circle` is a rectangle.
    pub fn from_name(name: &str) -> Self {
        // `Circle` is the only name with its own filter
        if name == "Circle" {
            Self::Circle
        } else {
            Self::Rectangle
        }
    }
}

/// A camera input and where it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct CameraOverlay {
    /// Complete input arguments of the camera, including its size and frame rate (platform specific).
    pub input_args: Vec<String>,
    /// The corner.
    pub position: CameraOverlayPosition,
    /// The shape.
    pub shape: CameraOverlayShape,
    /// Overlay width as a percent of the capture width (1..100).
    pub width_percent: f64,
    /// Distance from the corner in pixels.
    pub margin: f64,
}

/// The overlay's width in pixels: the share of the capture width, never below 2 and always even.
pub fn camera_overlay_width(capture_width: i32, width_percent: f64) -> i32 {
    // A non-finite percent counts as the default 20; the rest is clamped to 1..=100
    let percent = if width_percent.is_finite() {
        width_percent
    } else {
        20.0
    }
    .clamp(1.0, 100.0);
    let width = ((f64::from(capture_width) * percent) / 100.0).round().max(2.0) as i32;
    // Round down to an even number (yuv420p needs even sizes)
    width - (width % 2)
}

/// `x` and `y` for FFmpeg's `overlay` filter; the main video is `main_w`/`main_h`, the overlay `overlay_w`/`overlay_h`.
pub fn camera_overlay_position(position: CameraOverlayPosition, margin: f64) -> (String, String) {
    // The margin is a whole, non-negative number of pixels
    let m = if margin.is_finite() {
        margin.trunc().max(0.0)
    } else {
        0.0
    };
    let right = matches!(
        position,
        CameraOverlayPosition::TopRight | CameraOverlayPosition::BottomRight
    );
    let bottom = matches!(
        position,
        CameraOverlayPosition::BottomLeft | CameraOverlayPosition::BottomRight
    );
    // Right and bottom corners count from the far edge
    let x = if right {
        format!("main_w-overlay_w-{m}")
    } else {
        m.to_string()
    };
    // Vertical placement: bottom row or top row
    let y = if bottom {
        format!("main_h-overlay_h-{m}")
    } else {
        m.to_string()
    };
    (x, y)
}

/// The filter chain from the camera input (`camera`, e.g. `1:v`) over the main video (`main`, e.g. `0:v`) into
/// `[vout]`. A circle first crops the camera to a square, then makes everything outside the inscribed circle
/// transparent with `geq`.
pub fn build_camera_overlay_filter(
    main: &str,
    camera: &str,
    capture_width: i32,
    overlay: &CameraOverlay,
) -> String {
    let width = camera_overlay_width(capture_width, overlay.width_percent);
    let (x, y) = camera_overlay_position(overlay.position, overlay.margin);
    // A circle needs a square picture: crop the centre, scale to the width, then mask by distance from the centre
    let shaped = match overlay.shape {
        CameraOverlayShape::Circle => {
            let half = width / 2;
            format!(
                "[{camera}]crop='min(iw,ih)':'min(iw,ih)',scale={width}:{width},format=rgba,\
                 geq=r='r(X,Y)':g='g(X,Y)':b='b(X,Y)':a='if(lte(hypot(X-{half},Y-{half}),{half}),255,0)'[cam]"
            )
        }
        // A rectangle keeps the camera's aspect ratio (the height is kept even)
        CameraOverlayShape::Rectangle => format!("[{camera}]scale={width}:-2[cam]"),
    };
    format!("{shaped};[{main}][cam]overlay={x}:{y}[vout]")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlay(
        position: CameraOverlayPosition,
        shape: CameraOverlayShape,
        pct: f64,
        margin: f64,
    ) -> CameraOverlay {
        CameraOverlay {
            input_args: vec![],
            position,
            shape,
            width_percent: pct,
            margin,
        }
    }

    /// Covers: [F-REC-19]
    #[test]
    fn overlay_width_is_a_share_of_the_capture_width_even_and_at_least_two() {
        // Ported: audio-camera.test.ts "[F-REC-19] the overlay width is a share …"
        let got = [
            camera_overlay_width(1280, 20.0),
            camera_overlay_width(1001, 25.0),
            camera_overlay_width(100, 0.0),
            camera_overlay_width(100, 500.0),
            camera_overlay_width(2, 1.0),
            camera_overlay_width(1280, f64::NAN),
        ];
        assert_eq!(got, [256, 250, 2, 100, 2, 256]);
    }

    /// Covers: [F-REC-19]
    #[test]
    fn the_four_corners_use_the_margin_from_the_matching_edges() {
        // Ported: audio-camera.test.ts "[F-REC-19] the four corners use the margin …"
        use CameraOverlayPosition::*;
        assert_eq!(camera_overlay_position(TopLeft, 20.0), ("20".into(), "20".into()));
        assert_eq!(
            camera_overlay_position(TopRight, 20.0),
            ("main_w-overlay_w-20".into(), "20".into())
        );
        assert_eq!(
            camera_overlay_position(BottomLeft, 5.0),
            ("5".into(), "main_h-overlay_h-5".into())
        );
        // A negative margin counts as 0
        assert_eq!(
            camera_overlay_position(BottomRight, -3.0),
            ("main_w-overlay_w-0".into(), "main_h-overlay_h-0".into())
        );
    }

    /// Covers: [F-REC-19]
    #[test]
    fn rectangle_keeps_the_ratio_circle_masks_the_inscribed_circle() {
        // Ported: audio-camera.test.ts "[F-REC-19] a rectangle keeps the camera ratio; a circle crops …"
        let rect = overlay(
            CameraOverlayPosition::BottomRight,
            CameraOverlayShape::Rectangle,
            20.0,
            20.0,
        );
        assert_eq!(
            build_camera_overlay_filter("0:v", "2:v", 1280, &rect),
            "[2:v]scale=256:-2[cam];[0:v][cam]overlay=main_w-overlay_w-20:main_h-overlay_h-20[vout]"
        );
        let circle = overlay(
            CameraOverlayPosition::TopLeft,
            CameraOverlayShape::Circle,
            10.0,
            8.0,
        );
        let filter = build_camera_overlay_filter("0:v", "2:v", 1280, &circle);
        assert!(filter.contains("crop='min(iw,ih)':'min(iw,ih)',scale=128:128,format=rgba,geq="));
        assert!(filter.contains("hypot(X-64,Y-64),64)"));
        assert!(filter.ends_with("[0:v][cam]overlay=8:8[vout]"));
    }
}
