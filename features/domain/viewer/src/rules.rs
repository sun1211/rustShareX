//! The viewer rules: zoom, navigation, the status line and which files are pictures.
//! Original: `ImageViewer` (zoom and arrows); `$TS packages/core/src/features/image-viewer/viewer.ts`.

/// Smallest zoom.
const MIN_ZOOM: f64 = 0.1;
/// Largest zoom.
const MAX_ZOOM: f64 = 10.0;
/// Zoom factor of one wheel notch.
const ZOOM_FACTOR: f64 = 1.2;
/// Longest name shown in the status line.
const MAX_NAME: usize = 128;

/// Scale and translation of the picture inside the stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewerTransform {
    /// Zoom factor.
    pub scale: f64,
    /// Horizontal translation in points.
    pub x: f64,
    /// Vertical translation in points.
    pub y: f64,
}

/// Fit, no pan.
pub const IDENTITY_VIEWER_TRANSFORM: ViewerTransform = ViewerTransform {
    scale: 1.0,
    x: 0.0,
    y: 0.0,
};

/// Zooms by `notches` (positive in) around `local`, the pointer in stage coordinates, keeping that point fixed.
pub fn zoom_viewer_at(t: ViewerTransform, notches: f64, local: (f64, f64)) -> ViewerTransform {
    let scale = (t.scale * ZOOM_FACTOR.powf(notches)).clamp(MIN_ZOOM, MAX_ZOOM);
    // The translation absorbs the change so the picture point under the pointer stays put
    ViewerTransform {
        scale,
        x: t.x + local.0 * (t.scale - scale),
        y: t.y + local.1 * (t.scale - scale),
    }
}

/// More than one picture can be stepped through.
pub fn can_navigate(count: usize) -> bool {
    count > 1
}

/// The previous picture exists (always when wrapping).
pub fn can_navigate_left(index: usize, count: usize, wrap: bool) -> bool {
    can_navigate(count) && (wrap || index > 0)
}

/// The next picture exists (always when wrapping).
pub fn can_navigate_right(index: usize, count: usize, wrap: bool) -> bool {
    can_navigate(count) && (wrap || index + 1 < count)
}

/// The index after moving by `delta`: clamped at the ends, or round with `wrap`.
pub fn navigate_index(index: usize, count: usize, delta: i64, wrap: bool) -> usize {
    // Nothing to move through
    if count == 0 {
        return 0;
    }
    let target = index as i64 + delta;
    let last = count as i64 - 1;
    // Wrapping uses the positive modulo, otherwise the ends hold
    if wrap {
        target.rem_euclid(count as i64) as usize
    } else {
        target.clamp(0, last) as usize
    }
}

/// What the status line shows.
#[derive(Clone, Copy, Debug)]
pub struct StatusInfo<'a> {
    /// Zero-based position.
    pub index: usize,
    /// How many pictures.
    pub count: usize,
    /// File name, if any.
    pub name: Option<&'a str>,
    /// Picture size in pixels, if decoded.
    pub size: Option<(u32, u32)>,
}

/// "2 / 5  |  name  |  640 × 480": the position only for a list, the name cut at 128 characters.
pub fn viewer_status_text(info: &StatusInfo<'_>) -> String {
    let mut parts: Vec<String> = Vec::new();
    // The position only means something with several pictures
    if can_navigate(info.count) {
        parts.push(format!("{} / {}", info.index + 1, info.count));
    }
    // A blank name is left out; a long one is cut with an ellipsis
    if let Some(name) = info.name.filter(|n| !n.trim().is_empty()) {
        if name.chars().count() > MAX_NAME {
            let cut: String = name.chars().take(MAX_NAME - 3).collect();
            parts.push(format!("{cut}..."));
        } else {
            parts.push(name.to_owned());
        }
    }
    // The size is shown only when the picture is decoded
    if let Some((w, h)) = info.size {
        parts.push(format!("{w} × {h}"));
    }
    parts.join("  |  ")
}

/// Whether the path's extension (any case) is a picture the viewer opens.
pub fn is_viewer_image_path(path: &str) -> bool {
    // Only the last path component can carry the extension
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    // A name without a dot has no extension
    let Some((_, ext)) = name.rsplit_once('.') else {
        // So it is not a picture
        return false;
    };
    let ext = ext.to_ascii_lowercase();
    sx_pipeline_plan::TASK_IMAGE_EXTENSIONS.contains(&ext.as_str())
}
