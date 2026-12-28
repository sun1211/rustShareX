//! The text box the Text tool and a double click open on the canvas (original: the text box of `ImageEditorForm`).
//!
//! The core only asks for it (`TextCreationRequested`, `EditAnnotation`); this host types into it and commits.

use super::window::EditorWindow;
use crate::text_measure::{TextStyle, measure_text_box};
use egui::{Context, Id, Key, Modifiers, Pos2, Vec2};
use sx_annotations::{
    Annotation, BALLOON_TEXT_PADDING, Kind, Pt, bounds_height, bounds_width, get_bounds, layout_text, pt,
    text_inset, text_origin_of,
};
use sx_editor_core::EditorTool;

/// A box opened by a click is at least this many font sizes wide, also at the right edge of the picture.
const CLICK_WIDTH_EM: f64 = 8.0;

/// What the box will do with its text.
pub(super) enum Target {
    /// A new text at a clicked point.
    Create(Box<Annotation>),
    /// The words of an existing text or balloon.
    Edit(String),
}

/// An open text box.
pub(super) struct InlineEdit {
    pub(super) target: Target,
    pub(super) text: String,
    /// Where the glyphs start, in image pixels.
    pub(super) origin: Pt,
    pub(super) style: TextStyle,
    /// The tool the box was opened with: choosing another one finishes the text.
    tool: EditorTool,
    /// The width the text wraps at, in image pixels.
    wrap: f64,
    /// The finished text keeps the width of `wrap` (a drawn box); otherwise it is as wide as its longest line.
    keeps_width: bool,
    /// The space between the edge of the box and its text, in image pixels.
    inset: f64,
    /// The least height of the text area, in image pixels (the drawn box).
    height: f64,
    /// The box has not taken the keyboard yet.
    pub(super) fresh: bool,
}

/// The font of a text-like annotation; other kinds have none.
fn style_of(annotation: &Annotation) -> Option<(TextStyle, String)> {
    // Only a text or a balloon carries words
    match &annotation.kind {
        Kind::Text {
            text,
            font_family,
            font_size,
            is_bold,
            is_italic,
            ..
        } => Some((
            TextStyle {
                font_family: font_family.clone(),
                font_size: *font_size,
                bold: *is_bold,
                italic: *is_italic,
            },
            text.clone(),
        )),
        Kind::SpeechBalloon {
            text,
            font_family,
            font_size,
            is_bold,
            is_italic,
            ..
        } => Some((
            TextStyle {
                font_family: font_family.clone(),
                font_size: *font_size,
                bold: *is_bold,
                italic: *is_italic,
            },
            text.clone(),
        )),
        // Every other kind has no text to edit
        Kind::Rectangle { .. }
        | Kind::Ellipse { .. }
        | Kind::Line { .. }
        | Kind::Arrow { .. }
        | Kind::Freehand { .. }
        | Kind::Crop { .. }
        | Kind::CutOut { .. }
        | Kind::Image { .. }
        | Kind::Cursor { .. }
        | Kind::Emoji { .. }
        | Kind::SmartEraser { .. }
        | Kind::Number { .. }
        | Kind::Blur(_)
        | Kind::Pixelate(_)
        | Kind::Highlight(_)
        | Kind::Magnify(_)
        | Kind::Spotlight { .. } => None,
    }
}

/// Gives the fresh box the keyboard, until the button of the press that opened it is up: egui counts that release as a click
/// elsewhere and would take the keyboard away again.
fn take_focus(response: &egui::Response, edit: &mut InlineEdit) {
    response.request_focus();
    edit.fresh = response
        .ctx
        .input(|i| i.pointer.any_down() || i.pointer.any_released());
}

/// The width and height a drawn or existing box leaves for its text.
fn inner_size(annotation: &Annotation, inset: f64) -> (f64, f64) {
    let bounds = get_bounds(annotation, None);
    (
        inset.mul_add(-2.0, bounds_width(&bounds)),
        inset.mul_add(-2.0, bounds_height(&bounds)),
    )
}

/// The font the finished text is drawn with; `None` when the system has no face for it.
fn drawn_font(style: &TextStyle) -> Option<sx_raster::Font> {
    let face = sx_raster::Typeface::from_system(&style.font_family, style.bold, style.italic)?;
    sx_raster::Font::new(&face, style.font_size.max(1.0)).ok()
}

/// The size of the drawn text, wrapped at `wrap`, in whole pixels.
fn drawn_size(text: &str, font: &sx_raster::Font, wrap: Option<f64>) -> (f64, f64) {
    let layout = layout_text(text, font, wrap.unwrap_or(0.0));
    (layout.width.ceil(), layout.height.ceil())
}

/// Where the text of a drawn box starts and the room it has there: at least one character wide.
fn drawn_area(draft: &Annotation, style: &TextStyle, inset: f64) -> (Pt, f64, f64) {
    let (width, height) = inner_size(draft, inset);
    (text_origin_of(draft), width.max(style.font_size), height.max(0.0))
}

impl EditorWindow {
    /// The room a text at a clicked point has: up to the right edge of the picture, and never too little to type in.
    fn click_width(&self, point: Pt, style: &TextStyle, inset: f64) -> f64 {
        let to_edge = f64::from(self.state.core.canvas_size().0) - point.x - inset;
        to_edge.max(style.font_size * CLICK_WIDTH_EM)
    }

    /// Opens the box for a new text the Text tool asked for: in the drawn box, or from a clicked point to the picture's right edge.
    pub(super) fn open_text_creation(&mut self, ctx: &Context, mut draft: Annotation, point: Pt) {
        // A draft without a font cannot be typed into
        let Some((style, _)) = style_of(&draft) else {
            return;
        };
        // A text that is still open is kept, not replaced
        self.commit_inline(ctx);
        let inset = text_inset(draft.stroke_width);
        let keeps_width = draft.end_point != draft.start_point;
        // The text of a drawn box starts inside its padding, that of a click at the click
        let (origin, width, height) = if keeps_width {
            drawn_area(&draft, &style, inset)
        } else {
            (point, self.click_width(point, &style, inset), 0.0)
        };
        // The core puts the finished box around the point where the glyphs start
        draft.start_point = pt(origin.x, origin.y);
        self.inline = Some(InlineEdit {
            target: Target::Create(Box::new(draft)),
            text: String::new(),
            origin,
            tool: self.state.core.active_tool(),
            wrap: width,
            keeps_width,
            inset,
            height,
            style,
            fresh: true,
        });
    }

    /// Opens the box on the words of an existing annotation.
    pub(super) fn open_text_edit(&mut self, ctx: &Context, annotation: &Annotation) {
        // Only text-like annotations are edited this way
        let Some((style, text)) = style_of(annotation) else {
            return;
        };
        // A text that is still open is kept, not replaced
        self.commit_inline(ctx);
        let balloon = matches!(annotation.kind, Kind::SpeechBalloon { .. });
        // A balloon has its own padding
        let inset = if balloon {
            BALLOON_TEXT_PADDING
        } else {
            text_inset(annotation.stroke_width)
        };
        let origin = text_origin_of(annotation);
        let inner = inner_size(annotation, inset).0;
        // A box that is not exactly as wide as its longest line was given its width by the user, so it keeps it
        let natural = Self::measure(ctx, &text, &style, None).0;
        let keeps_width = balloon || (inner - natural).abs() > 1.0;
        let to_edge = f64::from(self.state.core.canvas_size().0) - origin.x - inset;
        // A text without a width of its own may grow to the edge of the picture
        let width = if keeps_width {
            inner
        } else {
            to_edge.max(natural).max(style.font_size * CLICK_WIDTH_EM)
        };
        self.inline = Some(InlineEdit {
            target: Target::Edit(annotation.id.clone()),
            text,
            origin,
            tool: self.state.core.active_tool(),
            wrap: width.max(style.font_size),
            keeps_width,
            inset,
            height: 0.0,
            style,
            fresh: true,
        });
    }

    /// Finishes the open text when the user chose another tool; the text is not left selected, so the next press belongs to that tool.
    pub(super) fn finish_text_of_other_tool(&mut self, ctx: &Context) {
        let tool = self.state.core.active_tool();
        // Nothing is open, or it belongs to the tool in use
        if self.inline.as_ref().is_none_or(|edit| edit.tool == tool) {
            return;
        }
        self.commit_inline(ctx);
        self.state.core.deselect();
    }

    /// Measures the text, wrapped at `wrap`, in the font the finished text is drawn with.
    fn measure(ctx: &Context, text: &str, style: &TextStyle, wrap: Option<f64>) -> (f64, f64) {
        // The renderer breaks the lines the same way, so the box holds exactly what is drawn
        if let Some(font) = drawn_font(style) {
            return drawn_size(text, &font, wrap);
        }
        // egui lays out each line in the box's own face so the commit size matches what was shown
        let measure = |line: &str, _font: &str| {
            let font = egui::FontId::proportional(style.font_size as f32);
            f64::from(ctx.fonts_mut(|f| {
                f.layout_no_wrap(line.to_owned(), font, egui::Color32::WHITE)
                    .size()
                    .x
            }))
        };
        measure_text_box(text, style, &measure, wrap)
    }

    /// Writes the typed text into the core and closes the box.
    fn commit_inline(&mut self, ctx: &Context) {
        // Nothing is open: nothing to commit
        let Some(edit) = self.inline.take() else {
            return;
        };
        let (natural, height) = Self::measure(
            ctx,
            sx_annotations::finished_text(&edit.text),
            &edit.style,
            Some(edit.wrap),
        );
        // A drawn box keeps its width, any other text is as wide as its longest line; both are as tall as their lines
        let size = (if edit.keeps_width { edit.wrap } else { natural }, height);
        // One commit per target
        match &edit.target {
            Target::Create(draft) => {
                self.state.core.commit_text_creation(draft, &edit.text, size);
            }
            Target::Edit(id) => self.state.core.commit_text_edit(id, &edit.text, size),
        }
        // The commit raised history events the session must see
        self.state.drain_core_events(0.0);
    }

    /// Draws the open box over the canvas and commits it when the user finishes.
    pub(super) fn show_inline_text(&mut self, ctx: &Context, canvas: Option<egui::Rect>) {
        // No box or no canvas to anchor it to
        let (Some(canvas), Some(edit)) = (canvas, self.inline.as_mut()) else {
            return;
        };
        let view = self.state.viewport();
        let zoom = view.zoom as f32;
        // The input covers the whole box: the padding of the finished text is its margin
        let (inset, origin) = (edit.inset as f32 * zoom, edit.origin);
        let text_at = Vec2::new(
            (origin.x as f32).mul_add(zoom, view.offset_x as f32),
            (origin.y as f32).mul_add(zoom, view.offset_y as f32),
        );
        let pos: Pos2 = canvas.min + text_at - Vec2::splat(inset);
        let id = Id::unique("inline-text");
        let size = edit.style.font_size as f32 * zoom;
        let area = Vec2::new(edit.wrap as f32, edit.height as f32) * zoom;
        let mut finish = false;
        egui::Area::new(Id::unique("inline-text-area"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .constrain(false)
            .show(ctx, |ui| {
                let response = ui.add(
                    egui::TextEdit::multiline(&mut edit.text)
                        .id(id)
                        .font(egui::FontId::proportional(size))
                        .margin(Vec2::splat(inset))
                        .min_size(area + Vec2::splat(2.0 * inset))
                        .desired_width(area.x)
                        .desired_rows(1),
                );
                // The e2e driver finds the box by this id
                sx_ui_kit::a11y::annotate(ui.ctx(), &response, "inline-text");
                // Losing focus (a click elsewhere) finishes the text
                finish |= response.lost_focus() && !edit.fresh;
                // A box that just opened takes the keyboard so typing goes straight in
                if edit.fresh {
                    take_focus(&response, edit);
                }
            });
        // Ctrl+Enter or Escape finishes the text as well
        finish |= ctx.input_mut(|i| {
            i.consume_key(Modifiers::COMMAND, Key::Enter)
                || i.consume_key(Modifiers::CTRL, Key::Enter)
                || i.consume_key(Modifiers::NONE, Key::Escape)
        });
        // Commit once the user is done
        if finish {
            self.commit_inline(ctx);
        }
    }
}
