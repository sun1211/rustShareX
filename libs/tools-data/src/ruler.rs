//! The ruler: pixel measuring over a frozen frame and the interaction model of the overlay (hover line, click, drag,
//! axis, tolerance, nudge, remove). Positions are picture pixels, (0, 0) is the top left.
//!
//! Original: `ShareX.Tools/Tools/Ruler/ScreenPixelBuffer.cs`, `ShareX.Tools/Controls/RulerOverlayControl.cs`.
//! Ported from: `$TS packages/core/src/features/tools/ruler/{measure,session}.ts`.

/// A frozen frame: RGBA bytes, row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PixelImage {
    /// Width in pixels.
    pub width: i32,
    /// Height in pixels.
    pub height: i32,
    /// `width * height * 4` bytes.
    pub data: Vec<u8>,
}

/// A pixel position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelPoint {
    /// Column.
    pub x: i32,
    /// Row.
    pub y: i32,
}

/// A pixel rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    /// Left.
    pub x: i32,
    /// Top.
    pub y: i32,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
}

/// The largest colour distance a tolerance of 100 % allows.
pub const MAX_COLOR_TOLERANCE: i32 = 255;

/// Tolerance percent (0–100) to the summed channel difference two colours may have to count as "the same".
pub fn tolerance_from_percent(percent: f64) -> i32 {
    (percent * f64::from(MAX_COLOR_TOLERANCE) / 100.0).round() as i32
}

const EMPTY: PixelRect = PixelRect {
    x: 0,
    y: 0,
    width: 0,
    height: 0,
};

/// The colour of a pixel as `[r, g, b]` (alpha is ignored, a frozen screen is opaque).
fn pixel_at(image: &PixelImage, x: i32, y: i32) -> [i32; 3] {
    let i = (i64::from(y) * i64::from(image.width) + i64::from(x)) * 4;
    let at = |k: i64| {
        usize::try_from(i + k)
            .ok()
            .and_then(|n| image.data.get(n))
            .map_or(0, |v| i32::from(*v))
    };
    [at(0), at(1), at(2)]
}

/// Original: `ColorsAreClose`: the summed channel differences stay within the tolerance.
fn colors_are_close(a: [i32; 3], b: [i32; 3], tolerance: i32) -> bool {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs() <= tolerance
}

/// Whether the point lies inside the picture.
pub fn contains_point(image: &PixelImage, p: PixelPoint) -> bool {
    p.x >= 0 && p.y >= 0 && p.x < image.width && p.y < image.height
}

/// Original: `ScreenPixelBuffer.Clamp(PixelPoint)`: the nearest pixel inside the picture.
pub fn clamp_point(image: &PixelImage, p: PixelPoint) -> PixelPoint {
    PixelPoint {
        x: p.x.max(0).min(image.width - 1),
        y: p.y.max(0).min(image.height - 1),
    }
}

/// Original: `ScreenPixelBuffer.Clamp(Rectangle)`: both edges are pulled inside the picture, the result is normalised.
pub fn clamp_rect(image: &PixelImage, r: PixelRect) -> PixelRect {
    // Each edge is pulled into 0..size, then the corners are put in order
    let left = r.x.clamp(0, image.width);
    let top = r.y.clamp(0, image.height);
    let right = (r.x + r.width).clamp(0, image.width);
    let bottom = (r.y + r.height).clamp(0, image.height);
    PixelRect {
        x: left.min(right),
        y: top.min(bottom),
        width: (right - left).abs(),
        height: (bottom - top).abs(),
    }
}

/// Original: `ScreenPixelBuffer.ClampPreservingSize`: the rectangle keeps its size and slides back inside the picture.
pub fn clamp_rect_preserving_size(image: &PixelImage, r: PixelRect) -> PixelRect {
    let width = r.width.min(image.width);
    let height = r.height.min(image.height);
    PixelRect {
        x: r.x.max(0).min(image.width - width),
        y: r.y.max(0).min(image.height - height),
        width,
        height,
    }
}

/// Original: `ScreenPixelBuffer.FindColorRun`: the 1 px thick run of similar colour through the point, along the axis.
pub fn find_color_run(image: &PixelImage, p: PixelPoint, horizontal: bool, tolerance: i32) -> PixelRect {
    // 1. A point outside the picture has no run
    if !contains_point(image, p) {
        return EMPTY;
    }
    let reference = pixel_at(image, p.x, p.y);
    // 2. Horizontal: walk left then right while the colour stays close to the colour under the point
    if horizontal {
        let mut left = p.x;
        // Stops at the picture edge or the first colour that differs
        while left > 0 && colors_are_close(reference, pixel_at(image, left - 1, p.y), tolerance) {
            left -= 1;
        }
        let mut right = p.x + 1;
        // Same walk to the right
        while right < image.width && colors_are_close(reference, pixel_at(image, right, p.y), tolerance) {
            right += 1;
        }
        // A degenerate run is the point itself
        return PixelRect {
            x: left,
            y: p.y,
            width: right - left,
            height: 1,
        };
    }
    // 3. Vertical: the same walk up and down
    let mut top = p.y;
    // Grow upward while the color matches
    while top > 0 && colors_are_close(reference, pixel_at(image, p.x, top - 1), tolerance) {
        top -= 1;
    }
    let mut bottom = p.y + 1;
    // Grow downward while the color matches
    while bottom < image.height && colors_are_close(reference, pixel_at(image, p.x, bottom), tolerance) {
        bottom += 1;
    }
    PixelRect {
        x: p.x,
        y: top,
        width: 1,
        height: bottom - top,
    }
}

/// Whether any pixel of a column (or row) differs from the background.
fn line_has_content(
    image: &PixelImage,
    rect: PixelRect,
    index: i32,
    column: bool,
    background: [i32; 3],
    tolerance: i32,
) -> bool {
    // A column is as long as the rect is tall
    let length = if column { rect.height } else { rect.width };
    // Look along the column (or row) for a pixel that is not the background
    (0..length).any(|k| {
        // Sample along the column or the row
        let color = if column {
            pixel_at(image, index, rect.y + k)
        } else {
            pixel_at(image, rect.x + k, index)
        };
        !colors_are_close(background, color, tolerance)
    })
}

/// Original: `ScreenPixelBuffer.FindContentBounds`: shrinks a selection to the content inside it. The background is
/// the colour of the selection's top-left pixel for the left and top edges and of its bottom-right pixel for the
/// right and bottom edges.
pub fn snap_to_content_bounds(image: &PixelImage, selection: PixelRect, tolerance: i32) -> PixelRect {
    let area = clamp_rect(image, selection);
    // A selection thinner than 2 px has nothing to shrink
    if area.width <= 1 || area.height <= 1 {
        return area;
    }
    let top_left = pixel_at(image, area.x, area.y);
    let bottom_right = pixel_at(image, area.x + area.width - 1, area.y + area.height - 1);
    let right0 = area.x + area.width;
    let bottom0 = area.y + area.height;
    // First column with content, scanning from the left
    let Some(left) = (area.x..right0).find(|x| line_has_content(image, area, *x, true, top_left, tolerance))
    else {
        // A selection with only background keeps its size
        return area;
    };
    // First row with content, from the top
    let top = (area.y..bottom0).find(|y| line_has_content(image, area, *y, false, top_left, tolerance));
    // Last column with content, from the right
    let right = (area.x..right0)
        .rev()
        .find(|x| line_has_content(image, area, *x, true, bottom_right, tolerance));
    // Last row with content, from the bottom
    let bottom = (area.y..bottom0)
        .rev()
        .find(|y| line_has_content(image, area, *y, false, bottom_right, tolerance));
    // The backgrounds disagree about where the content is: keep the selection
    match (top, right, bottom) {
        (Some(t), Some(r), Some(b)) if r >= left && b >= t => PixelRect {
            x: left,
            y: t,
            width: r + 1 - left,
            height: b + 1 - t,
        },
        _ => area,
    }
}

/// The measuring direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulerAxis {
    /// Along x.
    Horizontal,
    /// Along y.
    Vertical,
}

impl RulerAxis {
    /// The other axis.
    fn flipped(self) -> Self {
        match self {
            Self::Horizontal => Self::Vertical,
            Self::Vertical => Self::Horizontal,
        }
    }
}

/// A line or a rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeasurementKind {
    /// A colour run.
    Line,
    /// A dragged rectangle snapped to content.
    Rectangle,
}

/// One measurement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RulerMeasurement {
    /// Line or rectangle.
    pub kind: MeasurementKind,
    /// The run (line) or the snapped content bounds (rectangle).
    pub bounds: PixelRect,
    /// The axis it was measured on.
    pub axis: RulerAxis,
    /// The pixel a line was measured from.
    pub sample: PixelPoint,
    /// The rectangle the user dragged (before snapping); empty for lines.
    pub source: PixelRect,
}

/// What the overlay draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RulerView {
    /// The current axis.
    pub axis: RulerAxis,
    /// Colour tolerance in percent, 0–100.
    pub tolerance: i32,
    /// The kept measurements, oldest first.
    pub measurements: Vec<RulerMeasurement>,
    /// The live line under the cursor (hidden while dragging).
    pub hover: Option<RulerMeasurement>,
    /// The rectangle being dragged.
    pub drag: Option<PixelRect>,
}

/// Original: `DragThreshold`: the pointer must move this far before a press becomes a drag.
const DRAG_THRESHOLD: i32 = 4;
/// Original: `MinimumLineLength`: shorter runs are not measurements.
const MINIMUM_LINE_LENGTH: i32 = 2;
/// Original: `MeasurementHitTestPadding`: right click reaches this far around a shape.
const HIT_PADDING: i32 = 6;

/// Original: `GetMeasurementText`.
pub fn measurement_text(m: &RulerMeasurement) -> String {
    // Rectangles show both sides; lines the length along their axis
    match (m.kind, m.axis) {
        (MeasurementKind::Rectangle, _) => format!("{} × {} px", m.bounds.width, m.bounds.height),
        (MeasurementKind::Line, RulerAxis::Horizontal) => format!("{} px", m.bounds.width),
        (MeasurementKind::Line, RulerAxis::Vertical) => format!("{} px", m.bounds.height),
    }
}

/// Original: `CreateRectangle`: the rectangle between two pixels, both included.
fn rect_between(a: PixelPoint, b: PixelPoint) -> PixelRect {
    PixelRect {
        x: a.x.min(b.x),
        y: a.y.min(b.y),
        width: (b.x - a.x).abs() + 1,
        height: (b.y - a.y).abs() + 1,
    }
}

/// The area a right click reaches for one measurement: its shape plus the padding.
fn hit_area(m: &RulerMeasurement) -> PixelRect {
    let shape = match (m.kind, m.axis) {
        // A rectangle is hit anywhere inside it
        (MeasurementKind::Rectangle, _) => m.bounds,
        // A line is a segment: thin along the other axis
        (MeasurementKind::Line, RulerAxis::Horizontal) => PixelRect {
            x: m.bounds.x,
            y: m.sample.y,
            width: m.bounds.width,
            height: 0,
        },
        (MeasurementKind::Line, RulerAxis::Vertical) => PixelRect {
            x: m.sample.x,
            y: m.bounds.y,
            width: 0,
            height: m.bounds.height,
        },
    };
    PixelRect {
        x: shape.x - HIT_PADDING,
        y: shape.y - HIT_PADDING,
        width: shape.width + HIT_PADDING * 2,
        height: shape.height + HIT_PADDING * 2,
    }
}

/// Original: `RulerOverlayControl`: the frozen picture, the measurements and the pointer state.
pub struct RulerSession {
    image: PixelImage,
    axis: RulerAxis,
    tolerance: i32,
    pointer: Option<PixelPoint>,
    press: Option<PixelPoint>,
    dragging: bool,
    drag: Option<PixelRect>,
    hover: Option<RulerMeasurement>,
    measurements: Vec<RulerMeasurement>,
}

impl RulerSession {
    /// A session over the frozen picture, measuring horizontally at 0 % tolerance.
    pub fn new(image: PixelImage) -> Self {
        Self {
            image,
            axis: RulerAxis::Horizontal,
            tolerance: 0,
            pointer: None,
            press: None,
            dragging: false,
            drag: None,
            hover: None,
            measurements: Vec::new(),
        }
    }

    /// Original: `CreateLineMeasurement`: the run through the point, `None` outside the picture or when too short.
    fn line_at(&self, p: PixelPoint, axis: RulerAxis) -> Option<RulerMeasurement> {
        // Outside the picture there is nothing to measure
        if !contains_point(&self.image, p) {
            return None;
        }
        let bounds = find_color_run(
            &self.image,
            p,
            axis == RulerAxis::Horizontal,
            tolerance_from_percent(f64::from(self.tolerance)),
        );
        // A horizontal line runs the image width
        let length = if axis == RulerAxis::Horizontal {
            bounds.width
        } else {
            bounds.height
        };
        // A 1 px run is just the pixel itself
        if length < MINIMUM_LINE_LENGTH {
            return None;
        }
        Some(RulerMeasurement {
            kind: MeasurementKind::Line,
            bounds,
            axis,
            sample: p,
            source: EMPTY,
        })
    }

    /// The hover line follows the cursor.
    fn refresh_hover(&mut self) {
        self.hover = self.pointer.and_then(|p| self.line_at(p, self.axis));
    }

    /// Switches the axis and re-measures the hover line at the given point (else the last cursor position).
    fn set_axis_at(&mut self, axis: RulerAxis, point: Option<PixelPoint>) {
        self.axis = axis;
        // Only a real point sets the axis
        if point.is_some() {
            self.pointer = point;
        }
        self.refresh_hover();
    }

    /// The cursor moved (no button, or dragging when the left button is down).
    pub fn pointer_move(&mut self, p: PixelPoint) {
        let moved = self.pointer != Some(p);
        self.pointer = Some(p);
        // 1. A button is down: grow the drag once the pointer left the threshold
        if let Some(press) = self.press {
            self.dragging = self.dragging
                || (p.x - press.x).abs() >= DRAG_THRESHOLD
                || (p.y - press.y).abs() >= DRAG_THRESHOLD;
            // Below the threshold the press is still a click
            if self.dragging {
                self.drag = Some(clamp_rect(&self.image, rect_between(press, p)));
            }
            // Drag handled
            return;
        }
        // 2. No button: the hover line follows the cursor
        if moved {
            self.refresh_hover();
        }
    }

    /// The left button went down.
    pub fn pointer_down(&mut self, p: PixelPoint) {
        self.pointer = Some(p);
        self.press = Some(p);
        self.dragging = false;
        self.drag = None;
    }

    /// The left button went up: a click keeps the line, a drag keeps the snapped rectangle.
    pub fn pointer_up(&mut self, p: PixelPoint) {
        // A release without a press (the press happened elsewhere) is ignored
        let Some(press) = self.press else {
            return;
        };
        self.pointer = Some(p);
        // Only a drag ends in a measurement
        if self.dragging {
            // A drag keeps the dragged rectangle snapped to the content inside it
            let source = clamp_rect(&self.image, rect_between(press, p));
            let snapped = snap_to_content_bounds(
                &self.image,
                source,
                tolerance_from_percent(f64::from(self.tolerance)),
            );
            // An empty snap (the drag was outside the picture) adds nothing
            if snapped.width > 0 && snapped.height > 0 {
                self.measurements.push(RulerMeasurement {
                    kind: MeasurementKind::Rectangle,
                    bounds: snapped,
                    axis: self.axis,
                    sample: p,
                    source,
                });
            }
        } else if let Some(line) = self.line_at(p, self.axis) {
            // A click keeps the line under the cursor
            self.measurements.push(line);
        }
        self.hover = None;
        self.drag = None;
        self.press = None;
        self.dragging = false;
    }

    /// Middle click: switches the axis at the point.
    pub fn middle_click(&mut self, p: PixelPoint) {
        self.set_axis_at(self.axis.flipped(), Some(p));
    }

    /// Right click: removes the newest measurement under the point; false when there was none (the window then closes).
    pub fn remove_at(&mut self, p: PixelPoint) -> bool {
        // The newest measurement under the point goes first
        let hit = self.measurements.iter().rposition(|m| {
            let a = hit_area(m);
            // Inclusive bounds: a padded zero-height line still has a hit area
            p.x >= a.x && p.x <= a.x + a.width && p.y >= a.y && p.y <= a.y + a.height
        });
        // Remove whatever was hit
        match hit {
            Some(i) => {
                self.measurements.remove(i);
                true
            }
            None => false,
        }
    }

    /// The wheel changes the tolerance by 1 % per notch (up = more).
    pub fn wheel(&mut self, delta_y: f64, p: PixelPoint) {
        // No scroll, nothing to change
        if delta_y == 0.0 {
            return;
        }
        self.pointer = Some(p);
        // Wheel down moves forward, up moves back
        let notch = if delta_y > 0.0 { 1 } else { -1 };
        self.tolerance = (self.tolerance + notch).clamp(0, 100);
        self.refresh_hover();
    }

    /// Arrow keys move the newest measurement.
    pub fn nudge(&mut self, dx: i32, dy: i32) {
        // Nothing measured yet
        let Some(latest) = self.measurements.last().copied() else {
            return;
        };
        // Each kind of measurement moves its own way
        let moved = match latest.kind {
            // A line is measured again from the moved sample pixel, on its own axis; a move onto a 1 px run keeps the old line
            MeasurementKind::Line => {
                let at = clamp_point(
                    &self.image,
                    PixelPoint {
                        x: latest.sample.x + dx,
                        y: latest.sample.y + dy,
                    },
                );
                self.line_at(at, latest.axis)
            }
            // A rectangle moves its dragged source (keeping its size inside the picture) and snaps again
            MeasurementKind::Rectangle => {
                let source = clamp_rect_preserving_size(
                    &self.image,
                    PixelRect {
                        x: latest.source.x + dx,
                        y: latest.source.y + dy,
                        ..latest.source
                    },
                );
                let bounds = snap_to_content_bounds(
                    &self.image,
                    source,
                    tolerance_from_percent(f64::from(self.tolerance)),
                );
                Some(RulerMeasurement {
                    bounds,
                    source,
                    ..latest
                })
            }
        };
        // Store the moved copy over the latest
        if let (Some(m), Some(slot)) = (moved, self.measurements.last_mut()) {
            *slot = m;
        }
    }

    /// Sets the axis.
    pub fn set_axis(&mut self, axis: RulerAxis) {
        self.set_axis_at(axis, None);
    }

    /// Switches the axis.
    pub fn toggle_axis(&mut self) {
        self.set_axis_at(self.axis.flipped(), None);
    }

    /// Removes every measurement.
    pub fn clear(&mut self) {
        self.measurements.clear();
        self.refresh_hover();
    }

    /// "W px" / "H px" for a line, "W × H px" for a rectangle, of the newest measurement (Ctrl+C).
    pub fn copy_text(&self) -> Option<String> {
        self.measurements.last().map(measurement_text)
    }

    /// What the overlay draws now.
    pub fn view(&self) -> RulerView {
        RulerView {
            axis: self.axis,
            tolerance: self.tolerance,
            measurements: self.measurements.clone(),
            // The hover line is hidden while dragging
            hover: if self.dragging { None } else { self.hover },
            drag: self.drag,
        }
    }
}
