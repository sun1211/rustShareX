//! The text box the Text tool and a double click open on the canvas (original: the text box of `ImageEditorForm`).
//!
//! The core only asks for it (`TextCreationRequested`, `EditAnnotation`); this host types into it and commits.

use super::window::EditorWindow;
use crate::text_measure::{TextStyle, measure_text_box};
use egui::{Context, Id, Key, Modifiers, Pos2};
use sx_annotations::{Annotation, Kind, Pt, text_origin_of};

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

/// Gives the fresh box the keyboard once.
fn take_focus(response: &egui::Response, edit: &mut InlineEdit) {
    response.request_focus();
    edit.fresh = false;
}

impl EditorWindow {
    /// Opens the box for a new text the Text tool asked for.
    pub(super) fn open_text_creation(&mut self, draft: Annotation, point: Pt) {
        // A draft without a font cannot be typed into
        let Some((style, _)) = style_of(&draft) else {
            return;
        };
        self.inline = Some(InlineEdit {
            target: Target::Create(Box::new(draft)),
            text: String::new(),
            origin: point,
            style,
            fresh: true,
        });
    }

    /// Opens the box on the words of an existing annotation.
    pub(super) fn open_text_edit(&mut self, annotation: &Annotation) {
        // Only text-like annotations are edited this way
        let Some((style, text)) = style_of(annotation) else {
            return;
        };
        self.inline = Some(InlineEdit {
            target: Target::Edit(annotation.id.clone()),
            text,
            origin: text_origin_of(annotation),
            style,
            fresh: true,
        });
    }

    /// Measures the text in the face the box shows it in.
    fn measure(ctx: &Context, text: &str, style: &TextStyle) -> (f64, f64) {
        // egui lays out each line in the box's own face so the commit size matches what was shown
        let measure = |line: &str, _font: &str| {
            let font = egui::FontId::proportional(style.font_size as f32);
            f64::from(ctx.fonts_mut(|f| {
                f.layout_no_wrap(line.to_owned(), font, egui::Color32::WHITE)
                    .size()
                    .x
            }))
        };
        measure_text_box(text, style, &measure, None)
    }

    /// Writes the typed text into the core and closes the box.
    fn commit_inline(&mut self, ctx: &Context) {
        // Nothing is open: nothing to commit
        let Some(edit) = self.inline.take() else {
            return;
        };
        let size = Self::measure(ctx, &edit.text, &edit.style);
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
        let pos = Pos2::new(
            canvas.min.x + (edit.origin.x as f32).mul_add(zoom, view.offset_x as f32),
            canvas.min.y + (edit.origin.y as f32).mul_add(zoom, view.offset_y as f32),
        );
        let id = Id::unique("inline-text");
        let size = edit.style.font_size as f32 * zoom;
        let mut finish = false;
        egui::Area::new(Id::unique("inline-text-area"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let response = ui.add(
                    egui::TextEdit::multiline(&mut edit.text)
                        .id(id)
                        .font(egui::FontId::proportional(size))
                        .desired_width(120.0)
                        .desired_rows(1),
                );
                // The e2e driver finds the box by this id
                sx_ui_kit::a11y::annotate(ui.ctx(), &response, "inline-text");
                // The first frame takes the keyboard so typing goes straight in
                if edit.fresh {
                    take_focus(&response, edit);
                }
                // Losing focus (a click elsewhere) finishes the text
                finish |= response.lost_focus();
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
