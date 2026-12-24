//! The preview (S-STU-12): the newest picture of the hub, as large as its place lets it be.

use super::Look;
use crate::hub::Preview;
use egui::{Color32, ColorImage, Rect, Sense, TextureHandle, TextureOptions, Ui, WidgetInfo, pos2};
use std::sync::Arc;
use sx_raster::RgbaImage;

/// The picture on the graphics card.
#[derive(Default)]
pub struct PreviewTexture {
    shown: Option<(Arc<RgbaImage>, TextureHandle)>,
}

impl PreviewTexture {
    /// Uploads the picture of `preview` when it is not the one that is shown.
    pub fn update(&mut self, ctx: &egui::Context, preview: Option<Preview>) {
        // Without a recording there is no picture
        let Some(preview) = preview else {
            self.shown = None;
            return;
        };
        // The same picture is on the card already
        if self
            .shown
            .as_ref()
            .is_some_and(|(shown, _)| Arc::ptr_eq(shown, &preview.picture))
        {
            // Nothing to upload
            return;
        }
        let size = [preview.picture.width(), preview.picture.height()].map(|side| side as usize);
        let image = ColorImage::from_rgba_unmultiplied(size, preview.picture.data());
        let texture = ctx.load_texture("studio-preview", image, TextureOptions::LINEAR);
        self.shown = Some((preview.picture, texture));
    }

    /// Gives the picture back.
    pub fn release(&mut self) {
        self.shown = None;
    }

    /// The handle of the picture.
    fn texture(&self) -> Option<&TextureHandle> {
        self.shown.as_ref().map(|(_, texture)| texture)
    }
}

/// Draws the preview in the middle of `area`; answers where it is.
pub fn render_preview(ui: &mut Ui, look: &Look<'_>, preview: &PreviewTexture, area: Rect) -> Rect {
    let picture = preview.texture().map(|texture| {
        // The largest size of the same shape that fits: scale = min(width share, height share)
        let full = texture.size_vec2();
        let share = (area.width() / full.x).min(area.height() / full.y);
        (texture.id(), Rect::from_center_size(area.center(), full * share))
    });
    let place = picture.map_or(area, |(_, place)| place);
    // The first picture takes a moment
    if let Some((texture, place)) = picture {
        render_picture(ui, texture, place);
    }
    let response = ui.allocate_rect(place, Sense::hover());
    let name = look.i18n.tr("studio-preview");
    response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Image, true, &name));
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "s-stu-12");
    place
}

/// Paints the whole picture into `place`.
fn render_picture(ui: &Ui, texture: egui::TextureId, place: Rect) {
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(texture, place, whole, Color32::WHITE);
}
