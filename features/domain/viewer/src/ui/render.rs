//! Drawing of the viewer. Every branch is one `render_*` call; what to show is decided in `model` (convention §8).

use super::model::{ViewerView, picture_rect};
use crate::rules::ViewerTransform;
use egui::{Color32, PointerButton, Rect, Sense, TextureHandle, Ui, Vec2, pos2};
use sx_kernel::i18n::I18n;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{ButtonVariant, IconButtonSpec, icon_button};

/// What a frame of the viewer reports.
#[derive(Debug, Default)]
pub struct ViewerFrame {
    /// The stage (the window's content area).
    pub stage: Option<Rect>,
    /// Go back (chevron).
    pub previous: bool,
    /// Go on (chevron).
    pub next: bool,
    /// A click on the picture area: closes.
    pub close: bool,
    /// Middle click: zoom back to fit.
    pub reset: bool,
}

/// Everything the viewer is drawn with.
pub struct Draw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// What to show.
    pub view: &'a ViewerView,
    /// The picture.
    pub texture: Option<&'a TextureHandle>,
    /// Zoom and pan.
    pub transform: ViewerTransform,
}

/// The whole viewer: backdrop, picture, chevrons and status.
pub fn show_viewer(ui: &mut Ui, draw: &Draw<'_>) -> ViewerFrame {
    // Draws the picture (or the empty state), the chevrons and the status line
    let stage = ui.max_rect();
    let mut frame = ViewerFrame {
        stage: Some(stage),
        ..ViewerFrame::default()
    };
    let response = ui.interact(stage, ui.scope_id().with("viewer-stage"), Sense::click());
    ui.painter()
        .rect_filled(stage, 0.0, Color32::from_rgb(10, 10, 12));
    render_picture(ui, draw, stage);
    frame.close = response.clicked() || response.secondary_clicked();
    frame.reset = response.clicked_by(PointerButton::Middle);
    render_chevrons(ui, draw, stage, &mut frame);
    render_status(ui, draw, stage);
    frame
}

/// The picture, or the empty hint.
fn render_picture(ui: &mut Ui, draw: &Draw<'_>, stage: Rect) {
    // Without a picture the hint shows instead
    let Some(texture) = draw.texture else {
        render_empty(ui, draw, stage);
        return;
    };
    let rect = picture_rect(stage, texture.size_vec2(), &draw.transform);
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter()
        .with_clip_rect(stage)
        .image(texture.id(), rect, uv, Color32::WHITE);
}

/// The hint of an empty viewer.
fn render_empty(ui: &mut Ui, draw: &Draw<'_>, stage: Rect) {
    let text = draw.i18n.tr("viewer-empty");
    let font = egui::FontId::proportional(14.0);
    let color = draw.theme.palette().text_secondary;
    ui.painter()
        .text(stage.center(), egui::Align2::CENTER_CENTER, text, font, color);
}

/// One chevron button at the stage's left or right edge.
fn render_chevron(ui: &mut Ui, draw: &Draw<'_>, at: Rect, id: &str, icon: Icon, key: &str) -> bool {
    let label = draw.i18n.tr(key);
    let spec = IconButtonSpec {
        id,
        icon,
        label: &label,
        shortcut: None,
        variant: ButtonVariant::Toolbar,
        active: false,
        enabled: true,
    };
    ui.scope_builder(egui::UiBuilder::new().max_rect(at), |ui| {
        icon_button(ui, draw.theme, &spec).clicked()
    })
    .inner
}

/// The chevrons the view allows.
fn render_chevrons(ui: &mut Ui, draw: &Draw<'_>, stage: Rect, frame: &mut ViewerFrame) {
    let size = Vec2::splat(36.0);
    let left = Rect::from_min_size(pos2(stage.left() + 8.0, stage.center().y - 18.0), size);
    let right = Rect::from_min_size(pos2(stage.right() - 44.0, stage.center().y - 18.0), size);
    // Only the directions that exist show a chevron
    if draw.view.left {
        frame.previous = render_chevron(
            ui,
            draw,
            left,
            "viewer-prev",
            Icon::ChevronLeft,
            "viewer-previous",
        );
    }
    // The next chevron shows only when there is a picture after this one
    if draw.view.right {
        frame.next = render_chevron(ui, draw, right, "viewer-next", Icon::ChevronRight, "viewer-next");
    }
}

/// The status line at the bottom.
fn render_status(ui: &mut Ui, draw: &Draw<'_>, stage: Rect) {
    // No line without text
    if draw.view.status.is_empty() {
        return;
    }
    let at = pos2(stage.center().x, stage.bottom() - 14.0);
    let font = egui::FontId::proportional(12.0);
    let rect = ui.painter().text(
        at,
        egui::Align2::CENTER_CENTER,
        &draw.view.status,
        font,
        draw.theme.palette().text,
    );
    let response = ui.interact(rect, ui.scope_id().with("viewer-status"), Sense::hover());
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "viewer-status");
    sx_ui_kit::a11y::set_label(ui.ctx(), &response, &draw.view.status);
}
