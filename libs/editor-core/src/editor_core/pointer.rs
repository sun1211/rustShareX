//! The pointer state machine: press, move and release for selection, drawing, handle drags and the crop session.
//!
//! Original: `EditorInputController` and `EditorSelectionController`. Ported from: `$TS editor-core.ts` (`pointerDown` ...
//! `dragHandle`).

use super::{CutOutOverlay, EditorCore, Interaction, MIN_SHAPE_SIZE};
use crate::events::{EditorEvent, PointerButton, PointerInput};
use crate::handles::{
    CropHandle, HandleKind, RectXywh, balloon_tail_from_pointer, crop_resize_bounds, get_handles,
    handle_direction, hit_handle, is_rotatable, resize_rect, resize_rotated, resize_square,
    rotation_from_pointer, snap_to_45_degrees, with_resized_bounds,
};
use crate::style::max_effect_strength;
use crate::tools::{EditorTool, is_size_based_tool, tool_of_annotation};
use sx_annotations::{
    Annotation, AnnotationType, CanvasSize, Kind, Pixels, Pt, bounds_height, bounds_mid_x, bounds_mid_y,
    bounds_width, configure_smart_eraser_fill, create_annotation, ensure_curve_activated, get_bounds,
    move_by, pt, set_curve_point, set_endpoints, supports_curve,
};

/// Original: `CUT_OUT_DIRECTION_THRESHOLD`: a cut-out drag shorter than this in both axes has no direction yet.
const CUT_OUT_DIRECTION_THRESHOLD: f64 = 15.0;
/// A speech balloon created by a click is this many font sizes wide ...
const BALLOON_CLICK_WIDTH_EM: f64 = 8.0;
/// ... and this many tall.
const BALLOON_CLICK_HEIGHT_EM: f64 = 3.0;
/// Hit tolerance in pixels for picking annotations.
const PICK_TOLERANCE: f64 = 5.0;
/// Types that can be moved with Ctrl while they are being drawn.
const MOVABLE_WHILE_DRAWING: [AnnotationType; 12] = [
    AnnotationType::Rectangle,
    AnnotationType::Ellipse,
    AnnotationType::SpeechBalloon,
    AnnotationType::Spotlight,
    AnnotationType::Freehand,
    AnnotationType::Line,
    AnnotationType::Arrow,
    AnnotationType::Blur,
    AnnotationType::Pixelate,
    AnnotationType::Highlight,
    AnnotationType::Magnify,
    AnnotationType::SmartEraser,
];

/// Original: `IsLight` of the balloon fill choice: unreadable colours count as light.
fn is_light(color: &str) -> bool {
    let hex = color.trim_start_matches('#');
    // Only #RRGGBB and #AARRGGBB are understood
    if !(hex.len() == 6 || hex.len() == 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return true;
    }
    let rgb = &hex[hex.len() - 6..];
    let channel = |i: usize| f64::from(u8::from_str_radix(&rgb[i..i + 2], 16).unwrap_or(0));
    (0.299 * channel(0) + 0.587 * channel(2) + 0.114 * channel(4)) / 255.0 > 0.5
}

/// The square or free rectangle between two corners: Shift makes it a square growing away from the start.
pub(super) fn square_if_shift(start: Pt, current: Pt, shift: bool) -> RectXywh {
    let mut left = start.x.min(current.x);
    let mut top = start.y.min(current.y);
    let mut width = (current.x - start.x).abs();
    let mut height = (current.y - start.y).abs();
    // Shift makes it a square
    if shift {
        width = width.max(height);
        height = width;
        // Dragging left of the start grows the square leftwards
        if current.x < start.x {
            left = start.x - width;
        }
        // Dragging above the start grows the square upwards
        if current.y < start.y {
            top = start.y - height;
        }
    }
    RectXywh {
        x: left,
        y: top,
        width,
        height,
    }
}

impl EditorCore {
    /// The point limited to the picture.
    fn clamp_to_canvas(&self, point: Pt) -> Pt {
        let (w, h) = self.canvas_size_f64();
        pt(point.x.max(0.0).min(w), point.y.max(0.0).min(h))
    }

    /// Original: `ShouldIgnoreSelection`: with a drawing tool, holding Ctrl lets you draw over existing annotations.
    fn ignores_selection(&self, ctrl: bool) -> bool {
        self.tool != EditorTool::Select && ctrl
    }

    /// A pointer press.
    pub fn pointer_down(&mut self, input: &PointerInput) {
        // The middle button pans: the host handles it
        if input.button == PointerButton::Middle {
            return;
        }
        // 1. A right click drops a region, drops an active crop, or opens the context menu
        if input.button == PointerButton::Right {
            self.press_right(input);
            return;
        }
        // 2. An active crop session takes the press first: handles, move, double click confirms, anything else ends it
        if self.crop_is_active && self.crop_region.is_some() {
            // A handled press stays in the crop session
            if self.press_in_crop(input) {
                return;
            }
            self.cancel_crop();
        }
        // 3. Selection: handles of the selected annotation, then annotations of the active tool's kind
        if !self.ignores_selection(input.ctrl) && self.press_for_selection(input) {
            return;
        }
        // 4. Starting to draw clears the selection (except for Select, Image and Emoji)
        if !matches!(
            self.tool,
            EditorTool::Select | EditorTool::Image | EditorTool::Emoji
        ) {
            self.set_selected(None);
        }
        // Region-like tools stay inside the picture
        let point = if matches!(
            self.tool,
            EditorTool::Crop | EditorTool::CutOut | EditorTool::SmartEraser
        ) {
            self.clamp_to_canvas(input.point)
        } else {
            input.point
        };
        self.start_creation(point, input.ctrl);
    }

    /// A right-button press.
    fn press_right(&mut self, input: &PointerInput) {
        let cutting = matches!(&self.interaction, Interaction::Draw { annotation, .. } if matches!(annotation.kind, Kind::CutOut { .. }));
        // A crop or cut-out region in progress is dropped
        if matches!(self.interaction, Interaction::CropDraw { .. }) || cutting {
            self.cancel_region_drawing();
            return;
        }
        // An unconfirmed crop is dropped
        if self.crop_is_active && self.tool == EditorTool::Crop {
            self.cancel_crop();
            return;
        }
        let hit = self.hit_test_annotation(input.point, PICK_TOLERANCE).cloned();
        // The annotation under the pointer is selected first
        if let Some(hit) = &hit
            && self.selected_id.as_deref() != Some(hit.id.as_str())
        {
            self.set_selected(Some(hit.id.clone()));
        }
        self.emit(EditorEvent::ContextMenuRequested {
            annotation: hit,
            point: input.point,
        });
        self.invalidate();
    }

    /// Selection part of a press; true when the press was used (handle, drag start, double click edit).
    fn press_for_selection(&mut self, input: &PointerInput) -> bool {
        // A handle of the selected annotation starts a resize, rotate, tail or curve drag
        if let Some(selected) = self.selected_annotation().cloned()
            && let Some(handle) = hit_handle(&get_handles(&selected, self.env()), input.point)
        {
            // Pressing the curve handle activates the curve so it can be dragged
            let curved =
                matches!(selected.kind, Kind::Line { .. } | Kind::Arrow { .. }) && supports_curve(&selected);
            // Only curve-capable lines and arrows have a draggable curve handle
            if handle == HandleKind::SegmentCenter && curved {
                self.replace(&selected.id, ensure_curve_activated);
            }
            self.interaction = Interaction::Handle {
                handle,
                last: input.point,
            };
            // The press began a handle drag
            return true;
        }
        let tool = self.tool;
        // Drawing tools (not Select, Spotlight, Freehand) pick shapes of their own kind only
        let own_kind = !matches!(
            tool,
            EditorTool::Select | EditorTool::Spotlight | EditorTool::Freehand
        );
        // Select and Spotlight pick from all annotations (the Spotlight tool only spotlights)
        let pick_any = matches!(tool, EditorTool::Select | EditorTool::Spotlight);
        // Neither kind of selection applies to this tool
        if !own_kind && !pick_any {
            return false;
        }
        let hit = self.hit_test_annotation(input.point, PICK_TOLERANCE).cloned();
        let eligible = hit.as_ref().is_some_and(|h| {
            // Drawing tools only re-pick their own kind; Select takes anything, Spotlight only spotlights
            if own_kind {
                tool_of_annotation(h.annotation_type()) == tool
            } else {
                tool == EditorTool::Select || h.annotation_type() == AnnotationType::Spotlight
            }
        });
        // Nothing eligible under the pointer: Select and Spotlight clear the selection, drawing tools go on to create
        let Some(hit) = hit.filter(|_| eligible) else {
            // Only the picking tools deselect; drawing tools keep the selection while they create
            if pick_any {
                self.set_selected(None);
            }
            // Let the caller fall through to creation
            return false;
        };
        // A double click on a text-like annotation edits it
        if input.click_count == 2 && matches!(hit.kind, Kind::Text { .. } | Kind::SpeechBalloon { .. }) {
            self.set_selected(Some(hit.id.clone()));
            self.emit(EditorEvent::EditAnnotation(hit));
            // The double click was handled as an edit request
            return true;
        }
        self.set_selected(Some(hit.id));
        self.interaction = Interaction::Drag { last: input.point };
        self.invalidate();
        true
    }

    /// Creates the annotation (or starts the crop or cut-out overlay) for the active tool.
    fn start_creation(&mut self, point: Pt, ctrl: bool) {
        // Each tool starts its own kind of creation
        match self.tool {
            // Tools that need the host first
            EditorTool::Image => self.emit(EditorEvent::ImageRequested { point }),
            EditorTool::Emoji => self.emit(EditorEvent::EmojiRequested { point }),
            // The select tool creates nothing
            EditorTool::Select => {}
            EditorTool::Crop => {
                // Quick crop commits on release; otherwise the region waits for confirmation
                if self.options.quick_crop {
                    self.crop_region = Some(RectXywh {
                        x: point.x,
                        y: point.y,
                        width: 0.0,
                        height: 0.0,
                    });
                    self.interaction = Interaction::CropDraw { start: point };
                } else if !self.crop_is_active {
                    self.activate_crop_to_content();
                }
                self.invalidate();
            }
            EditorTool::Text => {
                // The drag draws the box of the text; the release asks the host for its words
                self.interaction = Interaction::Draw {
                    annotation: self.create_text_draft(point),
                    start: point,
                    last: point,
                    ctrl_held: ctrl,
                    moving_shape: false,
                    cut_out_vertical: None,
                };
                self.invalidate();
            }
            tool => {
                // A cursor without pixels, or a tool with no annotation, starts nothing
                let Some(annotation) = self.create_for_tool(tool, point) else {
                    // Nothing to draw, so no interaction begins
                    return;
                };
                self.interaction = Interaction::Draw {
                    annotation,
                    start: point,
                    last: point,
                    ctrl_held: ctrl,
                    moving_shape: false,
                    cut_out_vertical: None,
                };
                self.invalidate();
            }
        }
    }

    /// A new annotation of `kind_type` at `point`.
    fn base_annotation(&mut self, kind_type: AnnotationType, point: Pt) -> Annotation {
        // Every annotation gets a fresh id and starts as a zero-length shape at the press point
        let id = self.next_id();
        let mut a = create_annotation(kind_type, &id);
        a.start_point = point;
        a.end_point = point;
        a
    }

    /// Applies the shadow settings of the options to a new annotation.
    fn with_shadow(&self, mut a: Annotation) -> Annotation {
        // Copy the global shadow options onto the annotation
        let o = &self.options;
        a.shadow_enabled = self.style.shadow_enabled;
        a.shadow_color.clone_from(&o.shadow_color_hex);
        a.shadow_blur_radius = o.shadow_blur_radius;
        a.shadow_opacity = o.shadow_opacity;
        a.shadow_offset_x = o.shadow_offset_x;
        a.shadow_offset_y = o.shadow_offset_y;
        a
    }

    /// Original: `HandleTextTool`: an empty text annotation with the current style; a transparent text colour falls back to the saved one.
    fn create_text_draft(&mut self, point: Pt) -> Annotation {
        let style = self.style.clone();
        let mut a = self.base_annotation(AnnotationType::Text, point);
        // Matches a fully transparent #AARRGGBB colour (alpha 00)
        let transparent = style.text_color.starts_with("#00") && style.text_color.len() == 9;
        // The draft keeps the shape style of the toolbar
        a.stroke_color = style.selected_color;
        a.fill_color = style.fill_color;
        a.stroke_width = style.stroke_width;
        // Only the Text kind carries font members
        if let Kind::Text {
            text_color,
            font_size,
            font_family,
            is_bold,
            is_italic,
            is_underline,
            horizontal_alignment,
            ..
        } = &mut a.kind
        {
            // A transparent text colour would be invisible, so use the saved option
            *text_color = if transparent {
                self.options.text_text_color_hex.clone()
            } else {
                style.text_color
            };
            *font_size = style.font_size;
            *font_family = style.font_family;
            *is_bold = style.text_bold;
            *is_italic = style.text_italic;
            *is_underline = style.text_underline;
            *horizontal_alignment = style.text_horizontal_alignment;
        }
        self.with_shadow(a)
    }

    /// The new annotation of a tool at the press point, with the current style.
    fn create_for_tool(&mut self, tool: EditorTool, point: Pt) -> Option<Annotation> {
        let style = self.style.clone();
        // One branch per tool
        let mut a = match tool {
            EditorTool::Rectangle => self.base_annotation(AnnotationType::Rectangle, point),
            EditorTool::Ellipse => self.base_annotation(AnnotationType::Ellipse, point),
            EditorTool::Line => self.base_annotation(AnnotationType::Line, point),
            EditorTool::Arrow => self.base_annotation(AnnotationType::Arrow, point),
            EditorTool::Freehand => self.base_annotation(AnnotationType::Freehand, point),
            // The cursor tool builds its own annotation and may produce none
            EditorTool::Cursor => return self.create_cursor(point),
            EditorTool::Spotlight => self.base_annotation(AnnotationType::Spotlight, point),
            EditorTool::Blur => self.base_annotation(AnnotationType::Blur, point),
            EditorTool::Pixelate => self.base_annotation(AnnotationType::Pixelate, point),
            EditorTool::Magnify => self.base_annotation(AnnotationType::Magnify, point),
            EditorTool::Highlight => self.base_annotation(AnnotationType::Highlight, point),
            EditorTool::SpeechBalloon => self.base_annotation(AnnotationType::SpeechBalloon, point),
            EditorTool::Step => self.base_annotation(AnnotationType::Number, point),
            EditorTool::SmartEraser => self.base_annotation(AnnotationType::SmartEraser, point),
            // The cut-out needs no style, so it returns before styling
            EditorTool::CutOut => return Some(self.base_annotation(AnnotationType::CutOut, point)),
            // Tools without an annotation create nothing
            _ => return None,
        };
        let canvas = self.canvas_size_f64();
        // Common style members, then the members of the type
        match tool {
            EditorTool::Highlight => a.fill_color.clone_from(&style.fill_color),
            EditorTool::Spotlight | EditorTool::Blur | EditorTool::Pixelate | EditorTool::Magnify => {}
            EditorTool::SmartEraser => {
                let sampled = self
                    .sample_canvas_color(point)
                    .unwrap_or_else(|| "#80FF0000".to_string());
                a.stroke_color.clone_from(&sampled);
                a.fill_color = sampled;
                a.stroke_width = 0.0;
            }
            _ => {
                // Number, shape and effect tools keep their own colours; shapes take the toolbar style
                a.stroke_color.clone_from(&style.selected_color);
                a.stroke_width = style.stroke_width;
                // Lines, arrows and freehand strokes have no fill; the closed shapes, balloon and step do
                if !matches!(tool, EditorTool::Line | EditorTool::Arrow | EditorTool::Freehand) {
                    a.fill_color.clone_from(&style.fill_color);
                }
            }
        }
        // A balloon's transparent fill would hide the text: pick black or white against the border colour
        if tool == EditorTool::SpeechBalloon
            && matches!(style.fill_color.as_str(), "" | "#00000000" | "Transparent")
        {
            // A light border gets a black fill, a dark one a white fill
            a.fill_color = if is_light(&style.selected_color) {
                "#FF000000"
            } else {
                "#FFFFFFFF"
            }
            .to_string();
        }
        let number = self.number_counter;
        // Type-specific members
        match &mut a.kind {
            Kind::Rectangle {
                border_style,
                corner_radius,
            } => {
                *border_style = style.border_style;
                *corner_radius = style.corner_radius;
            }
            Kind::Ellipse { border_style } | Kind::Line { border_style, .. } => {
                *border_style = style.border_style
            }
            Kind::Arrow {
                style: arrow_style, ..
            } => *arrow_style = style.arrow_style,
            Kind::Freehand {
                points,
                border_style,
                arrow_head,
                ..
            } => {
                *points = vec![point];
                *border_style = style.border_style;
                *arrow_head = style.freehand_arrow;
            }
            Kind::Spotlight {
                darken_opacity,
                blur_amount,
                is_ellipse,
                canvas_size,
            } => {
                *canvas_size = CanvasSize {
                    width: canvas.0,
                    height: canvas.1,
                };
                *darken_opacity = (style.effect_strength / max_effect_strength(EditorTool::Spotlight)
                    * 255.0)
                    .clamp(0.0, 255.0)
                    .trunc();
                *blur_amount = style.spotlight_blur;
                *is_ellipse = style.effect_ellipse;
            }
            Kind::Blur(e) | Kind::Pixelate(e) => e.amount = style.effect_strength,
            Kind::Magnify(e) => {
                e.amount = style.effect_strength;
                e.is_ellipse = style.effect_ellipse;
            }
            Kind::SpeechBalloon {
                tail_enabled,
                text_color,
                font_size,
                font_family,
                is_bold,
                is_italic,
                is_underline,
                horizontal_alignment,
                corner_radius,
                ..
            } => {
                *tail_enabled = style.tail;
                text_color.clone_from(&style.text_color);
                *font_size = style.font_size;
                font_family.clone_from(&style.font_family);
                *is_bold = style.text_bold;
                *is_italic = style.text_italic;
                *is_underline = style.text_underline;
                *horizontal_alignment = style.text_horizontal_alignment;
                *corner_radius = style.corner_radius;
            }
            Kind::Number {
                number: value,
                step_type,
                font_size,
                text_color,
                is_bold,
                tail_enabled,
                ..
            } => {
                *value = number;
                *step_type = style.step_type;
                *font_size = style.font_size;
                text_color.clone_from(&style.text_color);
                *is_bold = style.text_bold;
                *tail_enabled = style.tail;
            }
            _ => {}
        }
        // The next step takes the next number
        // Only a step annotation consumes a number
        if tool == EditorTool::Step {
            self.number_counter += 1;
        }
        // Spotlight, effects and the eraser have no shadow
        let shadowed = !matches!(
            tool,
            EditorTool::Spotlight
                | EditorTool::Blur
                | EditorTool::Pixelate
                | EditorTool::Magnify
                | EditorTool::Highlight
                | EditorTool::SmartEraser
        );
        // Only shadow-capable tools get the drop shadow added
        let mut a = if shadowed { self.with_shadow(a) } else { a };
        // The eraser takes its fill from the picture
        if let (Kind::SmartEraser { .. }, Some(image)) = (&a.kind, &self.image) {
            a = configure_smart_eraser_fill(&a, image);
        }
        Some(a)
    }

    /// A cursor annotation with the pixels of the chosen cursor type; none without a pixel provider.
    fn create_cursor(&mut self, point: Pt) -> Option<Annotation> {
        // Resolve the pixels of the chosen cursor; `?` yields none without a provider
        let cursor_type = self.style.cursor_type;
        let image = self
            .cursor_image
            .as_ref()
            .and_then(|provider| provider(cursor_type))?;
        let mut a = self.base_annotation(AnnotationType::Cursor, point);
        // The box is exactly the cursor image size
        a.end_point = pt(
            point.x + f64::from(image.width()),
            point.y + f64::from(image.height()),
        );
        // Store the cursor type and its pixels in the annotation
        if let Kind::Cursor {
            cursor_type: kind,
            image: pixels,
            ..
        } = &mut a.kind
        {
            *kind = cursor_type;
            *pixels = Pixels(Some(image));
        }
        Some(a)
    }

    /// A pointer move.
    pub fn pointer_move(&mut self, input: &PointerInput) {
        let interaction = self.interaction.clone();
        // Behaviour depends on what the pointer press started
        match interaction {
            Interaction::None => {}
            // Crop handles and region
            Interaction::CropDrag { tag, start, rect } => {
                let (w, h) = self.canvas_size_f64();
                self.crop_region = Some(crop_resize_bounds(tag, start, input.point, rect, w, h));
                self.invalidate();
            }
            // Drawing a crop region by dragging
            Interaction::CropDraw { start } => {
                self.crop_region = Some(square_if_shift(
                    start,
                    self.clamp_to_canvas(input.point),
                    input.shift,
                ));
                self.invalidate();
            }
            // Dragging a selection handle
            Interaction::Handle { handle, last } => {
                self.drag_handle(handle, input.point, input.shift, last);
                self.interaction = Interaction::Handle {
                    handle,
                    last: input.point,
                };
                self.invalidate();
            }
            // Dragging the selected annotation by the distance since the last event
            Interaction::Drag { last } => {
                let (dx, dy) = (input.point.x - last.x, input.point.y - last.y);
                // Only a selected annotation can be dragged
                if let Some(id) = self.selected_id.clone() {
                    self.replace(&id, |a| move_by(a, dx, dy));
                }
                self.interaction = Interaction::Drag { last: input.point };
                self.invalidate();
            }
            Interaction::Draw {
                annotation,
                start,
                last,
                ctrl_held,
                moving_shape,
                cut_out_vertical,
            } => {
                self.draw_move(
                    annotation,
                    (start, last),
                    (ctrl_held, moving_shape, cut_out_vertical),
                    input,
                );
            }
        }
    }

    /// Pointer move while an annotation is being created.
    fn draw_move(
        &mut self,
        annotation: Annotation,
        points: (Pt, Pt),
        state: (bool, bool, Option<bool>),
        input: &PointerInput,
    ) {
        let (start, last) = points;
        let (ctrl_held, moving_shape, cut_out_vertical) = state;
        let kind_type = annotation.annotation_type();
        // Region-like and eraser drawing stays inside the canvas
        let point = if matches!(kind_type, AnnotationType::SmartEraser | AnnotationType::CutOut) {
            self.clamp_to_canvas(input.point)
        } else {
            input.point
        };
        let ctrl = input.ctrl;
        // 1. Ctrl+drag moves the whole shape instead of resizing it
        if ctrl && MOVABLE_WHILE_DRAWING.contains(&kind_type) && (moving_shape || !ctrl_held) {
            let (dx, dy) = (point.x - last.x, point.y - last.y);
            // No movement: only the flags change
            if dx == 0.0 && dy == 0.0 {
                self.interaction = Interaction::Draw {
                    annotation,
                    start,
                    last: point,
                    ctrl_held: true,
                    moving_shape: true,
                    cut_out_vertical,
                };
                return; // The moved shape is already stored
            }
            self.interaction = Interaction::Draw {
                annotation: move_by(&annotation, dx, dy),
                start: pt(start.x + dx, start.y + dy),
                last: point,
                ctrl_held: true,
                moving_shape: true,
                cut_out_vertical,
            };
            self.invalidate();
            return; // A moving shape never grows, so skip the per-kind update
        }
        let mut cut_out_vertical = cut_out_vertical;
        // Each kind grows its own way as the pointer moves
        let updated = match &annotation.kind {
            Kind::Freehand { .. } => {
                let mut next = annotation.clone();
                // The path grows by the new point
                if let Kind::Freehand { points, .. } = &mut next.kind {
                    points.push(point);
                }
                next
            }
            Kind::CutOut { .. } => {
                cut_out_vertical = self.update_cut_out(start, point);
                annotation
            }
            // Lines and arrows follow the pointer, Shift snaps to 45 degrees
            Kind::Line { .. } | Kind::Arrow { .. } => {
                // Shift snaps the end to the nearest 45 degree step
                let end = if input.shift {
                    snap_to_45_degrees(start, point)
                } else {
                    point
                };
                set_endpoints(&annotation, annotation.start_point, end)
            }
            // The cursor keeps its size
            Kind::Cursor { .. } => {
                let bounds = get_bounds(&annotation, None);
                let (w, h) = (bounds_width(&bounds).max(1.0), bounds_height(&bounds).max(1.0));
                let mut next = annotation.clone();
                next.start_point = point;
                next.end_point = pt(point.x + w, point.y + h);
                next
            }
            // A step follows the pointer
            Kind::Number { .. } => {
                let mut next = annotation.clone();
                next.start_point = point;
                next.end_point = point;
                next
            }
            _ => self.resize_drawn(&annotation, start, point, input.shift),
        };
        self.interaction = Interaction::Draw {
            annotation: updated,
            start,
            last: point,
            ctrl_held: ctrl,
            moving_shape: false,
            cut_out_vertical,
        };
        self.invalidate();
    }

    /// A box-like annotation stretched between the start and the point.
    fn resize_drawn(&self, annotation: &Annotation, start: Pt, point: Pt, shift: bool) -> Annotation {
        let rect = square_if_shift(start, point, shift);
        let mut next = annotation.clone();
        next.start_point = pt(rect.x, rect.y);
        next.end_point = pt(rect.x + rect.width, rect.y + rect.height);
        // The smart eraser re-samples its edge while it grows
        if let (Kind::SmartEraser { .. }, Some(image)) = (&next.kind, &self.image) {
            next = configure_smart_eraser_fill(&next, image);
        }
        // A spotlight always knows the canvas size
        if let Kind::Spotlight { canvas_size, .. } = &mut next.kind {
            let (w, h) = self.canvas_size_f64();
            *canvas_size = CanvasSize { width: w, height: h };
        }
        next
    }

    /// The cut-out overlay for a drag from `start` to `point`; returns its direction (`None` while undecided).
    fn update_cut_out(&mut self, start: Pt, point: Pt) -> Option<bool> {
        let (dx, dy) = ((point.x - start.x).abs(), (point.y - start.y).abs());
        // Too close to the start: a small square preview with no direction yet
        if dx < CUT_OUT_DIRECTION_THRESHOLD && dy < CUT_OUT_DIRECTION_THRESHOLD {
            self.cut_out_region = Some(CutOutOverlay {
                rect: RectXywh {
                    x: start.x - 15.0,
                    y: start.y - 15.0,
                    width: 30.0,
                    height: 30.0,
                },
                vertical: None,
            });
            return None; // Too small to tell a direction: a placeholder strip only
        }
        // The larger drag direction decides: vertical = columns (a horizontal drag)
        let vertical = dx > dy;
        let (w, h) = self.canvas_size_f64();
        // A vertical cut spans the full height, a horizontal one the full width
        let rect = if vertical {
            RectXywh {
                x: start.x.min(point.x),
                y: 0.0,
                width: dx,
                height: h,
            }
        } else {
            RectXywh {
                x: 0.0,
                y: start.y.min(point.y),
                width: w,
                height: dy,
            }
        };
        self.cut_out_region = Some(CutOutOverlay {
            rect,
            vertical: Some(vertical),
        });
        Some(vertical)
    }

    /// A pointer release.
    pub fn pointer_up(&mut self, input: &PointerInput) {
        let interaction = std::mem::replace(&mut self.interaction, Interaction::None);
        // Finishing depends on which gesture was running
        match interaction {
            // Nothing was in progress
            Interaction::None => {}
            // Handle and drag gestures end without history, like the original
            Interaction::Handle { .. } | Interaction::Drag { .. } => self.invalidate(),
            // A crop handle drag stays in the session
            Interaction::CropDrag { .. } => {}
            Interaction::CropDraw { .. } => {
                // Big enough: the session opens (quick crop commits now), otherwise it is dropped
                let big = self
                    .crop_region
                    .is_some_and(|r| r.width >= MIN_SHAPE_SIZE && r.height >= MIN_SHAPE_SIZE);
                // A big region opens the crop session
                if big {
                    self.crop_is_active = true;
                    // Quick crop commits without waiting for confirmation
                    if self.options.quick_crop {
                        self.confirm_crop();
                    }
                } else {
                    self.cancel_crop();
                }
            }
            Interaction::Draw {
                annotation, start, ..
            } => self.finish_drawing(annotation, start, input),
        }
    }

    /// Original: the release branch of `OnCanvasPointerReleased` and `EditorCore.OnPointerReleased`.
    fn finish_drawing(&mut self, annotation: Annotation, start: Pt, input: &PointerInput) {
        let mut annotation = annotation;
        // Cut-out executes immediately from its overlay
        if matches!(annotation.kind, Kind::CutOut { .. }) {
            let region = self.cut_out_region.take();
            // Only with a direction decided and an area
            if let Some(CutOutOverlay {
                rect,
                vertical: Some(vertical),
            }) = region
                && rect.width > 0.0
                && rect.height > 0.0
            {
                // Columns for a vertical cut, rows otherwise
                let (from, to) = if vertical {
                    (rect.x, rect.x + rect.width)
                } else {
                    (rect.y, rect.y + rect.height)
                };
                self.cut_out(from.round() as i32, to.round() as i32, vertical);
            }
            self.invalidate();
            return; // A cut-out never becomes an annotation
        }
        // A text is asked for: the host shows an input in the drawn box and calls commit_text_creation
        if matches!(annotation.kind, Kind::Text { .. }) {
            let bounds = get_bounds(&annotation, None);
            // A click, or a hand that shook a little: no box, the text starts at the press
            if bounds_width(&bounds) < MIN_SHAPE_SIZE || bounds_height(&bounds) < MIN_SHAPE_SIZE {
                annotation.start_point = start;
                annotation.end_point = start;
            }
            let point = annotation.start_point;
            self.emit(EditorEvent::TextCreationRequested {
                draft: annotation,
                point,
            });
            self.invalidate();
            return; // It becomes an annotation when its words are there
        }
        // Size based tools discard a tiny drag (the smart eraser measures its own box)
        if is_size_based_tool(self.tool) {
            let bounds = get_bounds(&annotation, None);
            let eraser = matches!(annotation.kind, Kind::SmartEraser { .. });
            // The eraser's box comes from its bounds, other tools from the drag distance
            let width = if eraser {
                bounds_width(&bounds)
            } else {
                (input.point.x - start.x).abs()
            };
            // Same rule for the height
            let height = if eraser {
                bounds_height(&bounds)
            } else {
                (input.point.y - start.y).abs()
            };
            // A click without a drag: a balloon still opens with a box sized to its font, any other shape creates nothing
            if width < MIN_SHAPE_SIZE && height < MIN_SHAPE_SIZE {
                // The balloon's default box: room for about eight characters on two lines of its font
                if let Kind::SpeechBalloon { font_size, .. } = &annotation.kind {
                    annotation.end_point = pt(
                        annotation.start_point.x + font_size * BALLOON_CLICK_WIDTH_EM,
                        annotation.start_point.y + font_size * BALLOON_CLICK_HEIGHT_EM,
                    );
                } else {
                    self.invalidate();
                    return; // A plain click draws nothing
                }
            }
        }
        // Commit: history first, then the annotation joins the list
        self.record_annotations();
        self.annotations.push(annotation.clone());
        self.emit(EditorEvent::HistoryChanged);
        // Freehand paths are not selected after drawing (they cannot be resized); everything else is
        if !matches!(annotation.kind, Kind::Freehand { .. }) {
            self.set_selected(Some(annotation.id.clone()));
        }
        // A new balloon asks for its text
        if matches!(annotation.kind, Kind::SpeechBalloon { .. }) {
            self.emit(EditorEvent::EditAnnotation(annotation));
        }
        self.invalidate();
    }

    /// Cancels a crop or cut-out region being drawn (Original: `CancelActiveRegionDrawing`).
    fn cancel_region_drawing(&mut self) {
        // Forget every half-finished region gesture
        self.interaction = Interaction::None;
        self.cut_out_region = None;
        self.crop_region = None;
        self.crop_is_active = false;
        self.invalidate();
    }

    /// Arrow keys with Ctrl or Alt: resizes the selection from its bottom-right or top-left corner by (dx, dy), as a handle drag would.
    pub fn resize_selected_from_corner(&mut self, bottom_right: bool, dx: f64, dy: f64) {
        // Nothing selected
        let Some(selected) = self.selected_annotation().cloned() else {
            return;
        };
        let bounds = get_bounds(&selected, self.env());
        // The corner's current position is the drag start; the key delta moves it
        let from = if bottom_right {
            pt(bounds.right, bounds.bottom)
        } else {
            pt(bounds.left, bounds.top)
        };
        // The corner decides which handle the resize emulates
        let handle = if bottom_right {
            HandleKind::BottomRight
        } else {
            HandleKind::TopLeft
        };
        self.drag_handle(handle, pt(from.x + dx, from.y + dy), false, from);
        self.invalidate();
    }

    /// Original: `HandleResize`: one drag step from `last` to `point` on the selected annotation.
    fn drag_handle(&mut self, handle: HandleKind, point: Pt, shift: bool, last: Pt) {
        // Nothing selected anymore
        let Some(selected) = self.selected_annotation().cloned() else {
            return;
        };
        let delta = pt(point.x - last.x, point.y - last.y);
        let id = selected.id.clone();
        // 1. Segment handles of lines and arrows
        let segment = matches!(
            handle,
            HandleKind::SegmentStart | HandleKind::SegmentEnd | HandleKind::SegmentCenter
        );
        // Only lines and arrows have segment handles
        if matches!(selected.kind, Kind::Line { .. } | Kind::Arrow { .. }) && segment {
            // Pick the edit that matches the dragged handle
            self.replace(&id, |a| match handle {
                // Start moves against the fixed end, end against the fixed start; Shift snaps to 45 degrees
                HandleKind::SegmentStart => set_endpoints(
                    a,
                    // Shift snaps against the fixed end
                    if shift {
                        snap_to_45_degrees(a.end_point, point)
                    } else {
                        point
                    },
                    a.end_point,
                ),
                HandleKind::SegmentEnd => set_endpoints(
                    a,
                    a.start_point,
                    // Shift snaps against the fixed start
                    if shift {
                        snap_to_45_degrees(a.start_point, point)
                    } else {
                        point
                    },
                ),
                _ => set_curve_point(a, point),
            });
            return; // Segment handles are fully handled here
        }
        // 2. The balloon tail follows the pointer
        if handle == HandleKind::BalloonTail
            && let Kind::SpeechBalloon {
                tail_enabled: true, ..
            } = selected.kind
        {
            let tail = balloon_tail_from_pointer(&selected, point);
            self.replace(&id, |a| set_tail(a, tail));
            return; // The tail drag is complete
        }
        // A step number's tail point follows the pointer
        if handle == HandleKind::StepTail
            && let Kind::Number {
                tail_enabled: true, ..
            } = selected.kind
        {
            self.replace(&id, |a| set_tail(a, point));
            return; // The tail drag is complete
        }
        let bounds = get_bounds(&selected, self.env());
        // 3. Rotation
        if handle == HandleKind::Rotate && is_rotatable(&selected) {
            let angle = rotation_from_pointer(pt(bounds_mid_x(&bounds), bounds_mid_y(&bounds)), point, shift);
            self.replace(&id, |a| {
                let mut next = a.clone();
                next.rotation_angle = angle;
                next
            });
            return; // Rotation never resizes
        }
        let is_emoji = matches!(selected.kind, Kind::Emoji { .. });
        // 4. Resizing a rotated annotation works in its own frame
        if is_rotatable(&selected) && !is_emoji && selected.rotation_angle != 0.0 {
            let minimum = if matches!(selected.kind, Kind::Text { .. }) {
                10.0
            } else {
                1.0
            };
            // A handle that cannot resize leaves the shape alone
            if let Some(resized) =
                resize_rotated(&bounds, selected.rotation_angle, point, handle, minimum, minimum)
            {
                self.replace(&id, |a| with_resized_bounds(a, resized));
                self.refit_wrapped_text(&id, bounds_width(&bounds), handle);
                return; // The rotated resize is complete
            }
        }
        // 5. Emoji stay square
        if is_emoji {
            // Not a resize handle: nothing changes
            if let Some(square) = resize_square(&bounds, selected.rotation_angle, point, handle, 16.0) {
                self.replace(&id, |a| {
                    let mut next = a.clone();
                    next.start_point = pt(square.x, square.y);
                    next.end_point = pt(square.x + square.width, square.y + square.height);
                    next
                });
            }
            return; // Emoji never fall through to the free resize
        }
        // 6. Everything else: edge dragging with the minimum size of its kind (balloon 20, spotlight 10, others 1)
        let minimum = match selected.kind {
            Kind::SpeechBalloon { .. } => 20.0,
            Kind::Spotlight { .. } => 10.0,
            _ => 1.0,
        };
        // Only the eight rectangle handles resize
        if handle_direction(handle).is_none() {
            return;
        }
        let rect = RectXywh {
            x: bounds.left,
            y: bounds.top,
            width: bounds_width(&bounds),
            height: bounds_height(&bounds),
        };
        let next = resize_rect(rect, handle, delta, minimum, minimum);
        let (cw, ch) = self.canvas_size_f64();
        self.replace(&id, |a| {
            let mut resized = with_resized_bounds(a, next);
            // A spotlight always knows the canvas size
            if let Kind::Spotlight { canvas_size, .. } = &mut resized.kind {
                *canvas_size = CanvasSize {
                    width: cw,
                    height: ch,
                };
            }
            resized
        });
        self.refit_wrapped_text(&id, bounds_width(&bounds), handle);
    }

    /// A press while a crop session is active; true when it grabbed a handle, the region, or confirmed with a double click.
    fn press_in_crop(&mut self, input: &PointerInput) -> bool {
        // No region to interact with
        let Some(region) = self.crop_region else {
            return false;
        };
        // A handle starts resizing
        if let Some(tag) = crop_handle_at(region, input.point) {
            self.interaction = Interaction::CropDrag {
                tag,
                start: input.point,
                rect: region,
            };
            return true; // The press grabbed a crop handle
        }
        let inside = input.point.x >= region.x
            && input.point.x <= region.x + region.width
            && input.point.y >= region.y
            && input.point.y <= region.y + region.height;
        // Outside the region the session ends
        if !inside {
            return false;
        }
        // A double click inside the region confirms the crop
        if input.click_count == 2 {
            self.confirm_crop();
            return true;
        }
        // A press moves the region
        self.interaction = Interaction::CropDrag {
            tag: CropHandle::Move,
            start: input.point,
            rect: region,
        };
        true
    }
}

/// Sets the tail tip of a balloon or step number.
fn set_tail(a: &Annotation, tip: Pt) -> Annotation {
    let mut next = a.clone();
    // Only balloons and steps have a tail
    if let Kind::SpeechBalloon {
        tail_point,
        tail_point_initialized,
        ..
    }
    | Kind::Number {
        tail_point,
        tail_point_initialized,
        ..
    } = &mut next.kind
    {
        *tail_point = tip;
        *tail_point_initialized = true;
    }
    next
}

/// Which crop handle (or none) a press hits; handle zones are the original's 40 px corners and 40 x 28 edges.
fn crop_handle_at(region: RectXywh, point: Pt) -> Option<CropHandle> {
    let right = region.x + region.width;
    let bottom = region.y + region.height;
    let mid_x = region.x + region.width / 2.0;
    let mid_y = region.y + region.height / 2.0;
    let near =
        |cx: f64, cy: f64, w: f64, h: f64| (point.x - cx).abs() <= w / 2.0 && (point.y - cy).abs() <= h / 2.0;
    let zones = [
        (CropHandle::TopLeft, region.x, region.y, 40.0, 40.0),
        (CropHandle::TopRight, right, region.y, 40.0, 40.0),
        (CropHandle::BottomRight, right, bottom, 40.0, 40.0),
        (CropHandle::BottomLeft, region.x, bottom, 40.0, 40.0),
        (CropHandle::TopCenter, mid_x, region.y, 40.0, 28.0),
        (CropHandle::BottomCenter, mid_x, bottom, 40.0, 28.0),
        (CropHandle::RightCenter, right, mid_y, 28.0, 40.0),
        (CropHandle::LeftCenter, region.x, mid_y, 28.0, 40.0),
    ];
    // Corners first, then edges
    zones
        .iter()
        .find(|(_, cx, cy, w, h)| near(*cx, *cy, *w, *h))
        .map(|(tag, ..)| *tag)
}
