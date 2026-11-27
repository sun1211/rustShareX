//! Selection handles and the geometry of dragging them.
//!
//! Original: `EditorSelectionController.UpdateSelectionHandles / HandleResize / TryResizeRotatedAnnotation /
//! TryGetRotatedSquareResizeBounds / ApplyRotationToSelectedShape`, `SelectionResizeNode.Resize`, `CropAnnotation.ResizeBounds`,
//! `EditorInputController.SnapTo45Degrees`. Ported from: `$TS packages/core/src/features/editor/handles.ts`.
//! Everything here is pure arithmetic on points and boxes.

use sx_annotations::{
    Annotation, Bounds, Env, Kind, Pt, balloon_effective_tail_point, bounds_height, bounds_mid_x,
    bounds_mid_y, bounds_width, effective_curve_point, get_bounds, pt, resize_balloon_tail, rotate_point,
    supports_curve, unrotate_point,
};

/// Original: `SelectionResizeNode` is a 15 x 15 node centred on its position.
pub const HANDLE_SIZE: f64 = 15.0;
/// Original: the rotate handle sits 30 px above the top centre.
pub const ROTATION_HANDLE_OFFSET: f64 = 30.0;
/// Original: `CropAnnotation` minimum width and height.
pub const MIN_CROP_SIZE: f64 = 16.0;

/// Original: the tags of the handle nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum HandleKind {
    TopLeft,
    TopCenter,
    TopRight,
    RightCenter,
    BottomRight,
    BottomCenter,
    BottomLeft,
    LeftCenter,
    Rotate,
    SegmentStart,
    SegmentEnd,
    SegmentCenter,
    BalloonTail,
    StepTail,
}

/// One handle of the selection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Handle {
    /// Which handle.
    pub kind: HandleKind,
    /// Where it is drawn.
    pub position: Pt,
}

/// A rectangle as x, y, width, height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectXywh {
    /// Left.
    pub x: f64,
    /// Top.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

/// Original: the tags of the crop handles (`Crop_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum CropHandle {
    TopLeft,
    TopCenter,
    TopRight,
    RightCenter,
    BottomRight,
    BottomCenter,
    BottomLeft,
    LeftCenter,
    Move,
}

/// Original: `TryGetRotatableAnnotation`: the types that show a rotate handle.
#[must_use]
pub fn is_rotatable(a: &Annotation) -> bool {
    // Cursor images, smart erasers, freehand, lines and steps have no rotate handle
    matches!(
        a.kind,
        Kind::SpeechBalloon { .. }
            | Kind::Blur(_)
            | Kind::Pixelate(_)
            | Kind::Highlight(_)
            | Kind::Magnify(_)
            | Kind::Rectangle { .. }
            | Kind::Ellipse { .. }
            | Kind::Text { .. }
            | Kind::Emoji { .. }
            | Kind::Image { .. }
    )
}

/// Positions of the eight rectangle handles of `b`, rotated by `angle` around its centre.
fn rectangle_handles(b: &Bounds, angle: f64) -> Vec<Handle> {
    let center = pt(bounds_mid_x(b), bounds_mid_y(b));
    // Original `SelectionResizeNode.RectangleNodes` order
    let spots = [
        (HandleKind::TopLeft, pt(b.left, b.top)),
        (HandleKind::TopCenter, pt(center.x, b.top)),
        (HandleKind::TopRight, pt(b.right, b.top)),
        (HandleKind::RightCenter, pt(b.right, center.y)),
        (HandleKind::BottomRight, pt(b.right, b.bottom)),
        (HandleKind::BottomCenter, pt(center.x, b.bottom)),
        (HandleKind::BottomLeft, pt(b.left, b.bottom)),
        (HandleKind::LeftCenter, pt(b.left, center.y)),
    ];
    spots
        .iter()
        .map(|(kind, position)| Handle {
            kind: *kind,
            position: rotate_point(*position, center, angle),
        })
        .collect()
}

/// Original: `GetTailHandlePoint`: the effective tail point, rotated with the body.
#[must_use]
pub fn balloon_tail_handle(a: &Annotation) -> Pt {
    let b = get_bounds(a, None);
    rotate_point(
        balloon_effective_tail_point(a),
        pt(bounds_mid_x(&b), bounds_mid_y(&b)),
        a.rotation_angle,
    )
}

/// Original: `GetTailPointFromVisual`: a pointer position back into the unrotated body frame.
#[must_use]
pub fn balloon_tail_from_pointer(a: &Annotation, pointer: Pt) -> Pt {
    unrotate_point(pointer, &get_bounds(a, None), a.rotation_angle)
}

/// The handles of the selected annotation: ends and curve for lines and arrows, tail for balloons and steps, none for cursors and
/// freehand, rotatable boxes with a rotate handle, the plain eight otherwise.
#[must_use]
pub fn get_handles(a: &Annotation, env: Env<'_>) -> Vec<Handle> {
    // Each kind has its own handle layout
    match &a.kind {
        // Lines and arrows: the two ends and, when the style can curve, the curve point
        Kind::Line { .. } | Kind::Arrow { .. } => {
            let mut handles = vec![
                Handle {
                    kind: HandleKind::SegmentStart,
                    position: a.start_point,
                },
                Handle {
                    kind: HandleKind::SegmentEnd,
                    position: a.end_point,
                },
            ];
            // The curve handle sits on the curve (the midpoint until dragged)
            if supports_curve(a) {
                handles.push(Handle {
                    kind: HandleKind::SegmentCenter,
                    position: effective_curve_point(a),
                });
            }
            handles
        }
        // Step numbers can only move the tail
        Kind::Number {
            tail_enabled,
            tail_point_initialized,
            tail_point,
            ..
        } => {
            // A step number without a tail has nothing to drag
            if !*tail_enabled {
                return Vec::new();
            }
            let b = get_bounds(a, env);
            // Until the user moves it, the tail handle sits at the bottom-right corner
            let position = if *tail_point_initialized {
                *tail_point
            } else {
                pt(b.right, b.bottom)
            };
            vec![Handle {
                kind: HandleKind::StepTail,
                position,
            }]
        }
        // Cursor images and freehand paths have no handles
        Kind::Cursor { .. } | Kind::Freehand { .. } => Vec::new(),
        _ => {
            let b = get_bounds(a, env);
            // Rotatable shapes: eight rotated handles and the rotate handle (balloons add their tail)
            if is_rotatable(a) {
                let width = if bounds_width(&b) <= 0.0 {
                    20.0
                } else {
                    bounds_width(&b)
                };
                // A degenerate box gets a 20 px height so its handles remain reachable
                let height = if bounds_height(&b) <= 0.0 {
                    20.0
                } else {
                    bounds_height(&b)
                };
                let boxed = Bounds {
                    left: b.left,
                    top: b.top,
                    right: b.left + width,
                    bottom: b.top + height,
                };
                let center = pt(bounds_mid_x(&boxed), bounds_mid_y(&boxed));
                let mut handles = rectangle_handles(&boxed, a.rotation_angle);
                handles.push(Handle {
                    kind: HandleKind::Rotate,
                    position: rotate_point(
                        pt(center.x, boxed.top - ROTATION_HANDLE_OFFSET),
                        center,
                        a.rotation_angle,
                    ),
                });
                // The balloon's tail handle follows the rotation of the body
                if matches!(
                    a.kind,
                    Kind::SpeechBalloon {
                        tail_enabled: true,
                        ..
                    }
                ) {
                    handles.push(Handle {
                        kind: HandleKind::BalloonTail,
                        position: balloon_tail_handle(a),
                    });
                }
                // The rotatable layout is complete; the plain eight below do not apply
                return handles;
            }
            // Spotlights, smart erasers and the rest: the plain eight, unrotated
            if bounds_width(&b) <= 0.0 || bounds_height(&b) <= 0.0 {
                return Vec::new();
            }
            rectangle_handles(&b, 0.0)
        }
    }
}

/// The handle under `point` (each node is a square of `HANDLE_SIZE`), later handles first because they are drawn on top.
#[must_use]
pub fn hit_handle(handles: &[Handle], point: Pt) -> Option<HandleKind> {
    let half = HANDLE_SIZE / 2.0;
    // Topmost first
    handles
        .iter()
        .rev()
        .find(|h| (point.x - h.position.x).abs() <= half && (point.y - h.position.y).abs() <= half)
        .map(|h| h.kind)
}

/// Original: `TryGetDirection`: -1/0/1 per axis from the handle name.
#[must_use]
pub fn handle_direction(kind: HandleKind) -> Option<(f64, f64)> {
    use HandleKind::{
        BottomCenter, BottomLeft, BottomRight, LeftCenter, RightCenter, TopCenter, TopLeft, TopRight,
    };
    // Left handles pull toward -x, right ones toward +x
    let horizontal = match kind {
        TopLeft | BottomLeft | LeftCenter => -1.0,
        TopRight | BottomRight | RightCenter => 1.0,
        _ => 0.0,
    };
    // Top handles pull toward -y, bottom ones toward +y
    let vertical = match kind {
        TopLeft | TopRight | TopCenter => -1.0,
        BottomLeft | BottomRight | BottomCenter => 1.0,
        _ => 0.0,
    };
    // Rotate, segment and tail handles do not resize
    if horizontal == 0.0 && vertical == 0.0 {
        return None;
    }
    Some((horizontal, vertical))
}

/// Original: `SelectionResizeNode.Resize`: moves the dragged edges by `delta`, never below the minimum size.
#[must_use]
pub fn resize_rect(rect: RectXywh, kind: HandleKind, delta: Pt, min_width: f64, min_height: f64) -> RectXywh {
    // Not a resize handle
    let Some((horizontal, vertical)) = handle_direction(kind) else {
        return rect;
    };
    let RectXywh {
        mut x,
        mut y,
        mut width,
        mut height,
    } = rect;
    // Right edge grows; the left edge moves and shrinks the width
    if horizontal > 0.0 {
        width = min_width.max(width + delta.x);
    } else if horizontal < 0.0 {
        let change = (width - min_width).min(delta.x);
        x += change;
        width -= change;
    }
    // Bottom edge grows; the top edge moves and shrinks the height
    if vertical > 0.0 {
        height = min_height.max(height + delta.y);
    } else if vertical < 0.0 {
        let change = (height - min_height).min(delta.y);
        y += change;
        height -= change;
    }
    RectXywh { x, y, width, height }
}

/// Original: `TryResizeRotatedAnnotation`: the pointer is mapped into the unrotated frame, the opposite corner stays fixed.
#[must_use]
pub fn resize_rotated(
    bounds: &Bounds,
    rotation: f64,
    pointer: Pt,
    kind: HandleKind,
    min_width: f64,
    min_height: f64,
) -> Option<RectXywh> {
    let (horizontal, vertical) = handle_direction(kind)?;
    // An empty box cannot be resized
    if bounds_width(bounds) <= 0.0 || bounds_height(bounds) <= 0.0 {
        return None;
    }
    let origin = pt(0.0, 0.0);
    let local_center = unrotate_point(
        pt(bounds_mid_x(bounds), bounds_mid_y(bounds)),
        &Bounds::default(),
        rotation,
    );
    let local_pointer = rotate_point(pointer, origin, -rotation);
    let half_w = bounds_width(bounds) / 2.0;
    let half_h = bounds_height(bounds) / 2.0;
    let anchor_x = local_center.x - horizontal * half_w;
    let anchor_y = local_center.y - vertical * half_h;
    let (mut cx, mut cy) = (local_center.x, local_center.y);
    let (mut w, mut h) = (bounds_width(bounds), bounds_height(bounds));
    // Horizontal handles move the pointer's side, keeping the minimum width
    if horizontal != 0.0 {
        let clamped = if horizontal < 0.0 {
            local_pointer.x.min(anchor_x - min_width)
        } else {
            local_pointer.x.max(anchor_x + min_width)
        };
        w = (anchor_x - clamped).abs();
        cx = (anchor_x + clamped) / 2.0;
    }
    // Vertical handles likewise
    if vertical != 0.0 {
        let clamped = if vertical < 0.0 {
            local_pointer.y.min(anchor_y - min_height)
        } else {
            local_pointer.y.max(anchor_y + min_height)
        };
        h = (anchor_y - clamped).abs();
        cy = (anchor_y + clamped) / 2.0;
    }
    let world = rotate_point(pt(cx, cy), origin, rotation);
    Some(RectXywh {
        x: world.x - w / 2.0,
        y: world.y - h / 2.0,
        width: w,
        height: h,
    })
}

/// Distance the pointer is from the anchor along one axis, in the drag direction.
fn drag_extent(direction: f64, anchor: f64, pointer: f64) -> f64 {
    // A negative direction grows toward lower coordinates, so the anchor is the larger value
    if direction < 0.0 {
        anchor - pointer
    } else {
        pointer - anchor
    }
}

/// Original: `TryGetRotatedSquareResizeBounds`: emoji stay square; the opposite corner (or edge middle) stays fixed.
#[must_use]
pub fn resize_square(
    bounds: &Bounds,
    rotation: f64,
    pointer: Pt,
    kind: HandleKind,
    min_size: f64,
) -> Option<RectXywh> {
    let (horizontal, vertical) = handle_direction(kind)?;
    let size = bounds_width(bounds).max(bounds_height(bounds));
    // An empty box cannot be resized
    if size <= 0.0 {
        return None;
    }
    let origin = pt(0.0, 0.0);
    let local_center = rotate_point(pt(bounds_mid_x(bounds), bounds_mid_y(bounds)), origin, -rotation);
    let local_pointer = rotate_point(pointer, origin, -rotation);
    let half = size / 2.0;
    let (mut cx, mut cy) = (local_center.x, local_center.y);
    let new_size;
    // Only corner handles move both axes; edge handles are handled in the else branch
    if horizontal != 0.0 && vertical != 0.0 {
        // Corner handles: both axes decide the size, the larger wins
        let ax = local_center.x - horizontal * half;
        let ay = local_center.y - vertical * half;
        new_size = min_size.max(drag_extent(horizontal, ax, local_pointer.x).max(drag_extent(
            vertical,
            ay,
            local_pointer.y,
        )));
        cx = (ax + (ax + horizontal * new_size)) / 2.0;
        cy = (ay + (ay + vertical * new_size)) / 2.0;
    } else if horizontal != 0.0 {
        // Edge handles: one axis decides, the other keeps its centre
        let ax = local_center.x - horizontal * half;
        new_size = min_size.max(drag_extent(horizontal, ax, local_pointer.x));
        cx = (ax + (ax + horizontal * new_size)) / 2.0;
    } else {
        let ay = local_center.y - vertical * half;
        new_size = min_size.max(drag_extent(vertical, ay, local_pointer.y));
        cy = (ay + (ay + vertical * new_size)) / 2.0;
    }
    let world = rotate_point(pt(cx, cy), origin, rotation);
    Some(RectXywh {
        x: world.x - new_size / 2.0,
        y: world.y - new_size / 2.0,
        width: new_size,
        height: new_size,
    })
}

/// Original: `ApplyRotationToSelectedShape`: 0° is straight up, clockwise positive; Shift rounds to 45°.
#[must_use]
pub fn rotation_from_pointer(center: Pt, pointer: Pt, snap: bool) -> f64 {
    let degrees = (pointer.x - center.x).atan2(-(pointer.y - center.y)).to_degrees();
    // Snapping rounds to the nearest 45 degrees
    if snap {
        (degrees / 45.0).round() * 45.0
    } else {
        degrees
    }
}

/// Original: `SnapTo45Degrees`: the end on the nearest multiple of 45° from `start`, at the same distance.
#[must_use]
pub fn snap_to_45_degrees(start: Pt, end: Pt) -> Pt {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let length = dx.hypot(dy);
    // Too short to have a direction
    if length < 0.001 {
        return end;
    }
    let step = std::f64::consts::FRAC_PI_4;
    let snapped = (dy.atan2(dx) / step).round() * step;
    pt(start.x + length * snapped.cos(), start.y + length * snapped.sin())
}

/// Original: `ApplyResizedBounds`: sets the new box on an annotation; a balloon keeps its tail at the same relative spot.
#[must_use]
pub fn with_resized_bounds(a: &Annotation, rect: RectXywh) -> Annotation {
    let previous = get_bounds(a, None);
    let mut resized = a.clone();
    resized.start_point = pt(rect.x, rect.y);
    resized.end_point = pt(rect.x + rect.width, rect.y + rect.height);
    // A balloon moves its tail with the body
    if matches!(resized.kind, Kind::SpeechBalloon { .. }) {
        let next = Bounds {
            left: rect.x,
            top: rect.y,
            right: rect.x + rect.width,
            bottom: rect.y + rect.height,
        };
        // The balloon tail follows the resize
        return resize_balloon_tail(&resized, &previous, &next);
    }
    resized
}

/// `Math.min(Math.max(value, min), max)` that tolerates `max < min` (then `min` wins).
fn clamp_safe(value: f64, min: f64, max: f64) -> f64 {
    // An inverted range falls back to the minimum instead of panicking in clamp
    if max < min { min } else { value.max(min).min(max) }
}

/// Original: `CropAnnotation.ResizeBounds`: drags a crop handle (or moves the region) inside the canvas, 16 px minimum.
#[must_use]
pub fn crop_resize_bounds(
    tag: CropHandle,
    drag_start: Pt,
    current: Pt,
    original: RectXywh,
    canvas_width: f64,
    canvas_height: f64,
) -> RectXywh {
    let mut left = original.x;
    let mut top = original.y;
    let mut right = original.x + original.width;
    let mut bottom = original.y + original.height;
    let cx = clamp_safe(current.x, 0.0, canvas_width);
    let cy = clamp_safe(current.y, 0.0, canvas_height);
    // Each handle moves its own edges
    match tag {
        CropHandle::TopLeft => {
            left = clamp_safe(cx, 0.0, right - MIN_CROP_SIZE);
            top = clamp_safe(cy, 0.0, bottom - MIN_CROP_SIZE);
        }
        CropHandle::TopCenter => top = clamp_safe(cy, 0.0, bottom - MIN_CROP_SIZE),
        CropHandle::TopRight => {
            right = clamp_safe(cx, left + MIN_CROP_SIZE, canvas_width);
            top = clamp_safe(cy, 0.0, bottom - MIN_CROP_SIZE);
        }
        CropHandle::RightCenter => right = clamp_safe(cx, left + MIN_CROP_SIZE, canvas_width),
        CropHandle::BottomRight => {
            right = clamp_safe(cx, left + MIN_CROP_SIZE, canvas_width);
            bottom = clamp_safe(cy, top + MIN_CROP_SIZE, canvas_height);
        }
        CropHandle::BottomCenter => bottom = clamp_safe(cy, top + MIN_CROP_SIZE, canvas_height),
        CropHandle::BottomLeft => {
            left = clamp_safe(cx, 0.0, right - MIN_CROP_SIZE);
            bottom = clamp_safe(cy, top + MIN_CROP_SIZE, canvas_height);
        }
        CropHandle::LeftCenter => left = clamp_safe(cx, 0.0, right - MIN_CROP_SIZE),
        CropHandle::Move => {
            // Moving keeps the size and stays inside the canvas
            return RectXywh {
                x: clamp_safe(
                    original.x + (current.x - drag_start.x),
                    0.0,
                    (canvas_width - original.width).max(0.0),
                ),
                y: clamp_safe(
                    original.y + (current.y - drag_start.y),
                    0.0,
                    (canvas_height - original.height).max(0.0),
                ),
                width: original.width,
                height: original.height,
            };
        }
    }
    left = clamp_safe(left, 0.0, canvas_width - MIN_CROP_SIZE);
    top = clamp_safe(top, 0.0, canvas_height - MIN_CROP_SIZE);
    right = clamp_safe(right, left + MIN_CROP_SIZE, canvas_width);
    bottom = clamp_safe(bottom, top + MIN_CROP_SIZE, canvas_height);
    RectXywh {
        x: left,
        y: top,
        width: MIN_CROP_SIZE.max(right - left),
        height: MIN_CROP_SIZE.max(bottom - top),
    }
}
