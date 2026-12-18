//! What every variant draws: the app's real font set, a heading, a few lines of text and one 1920×1080 texture.

/// Width of the texture the card names.
const PICTURE_WIDTH: usize = 1920;
/// Height of the texture the card names.
const PICTURE_HEIGHT: usize = 1080;

/// The content of the one spike window.
pub struct Content {
    /// The picture, uploaded to the GPU by the first frame that shows it; created on first use so a variant that is Down
    /// holds none (a variant that keeps its `egui::Context` keeps the handle, as the app would).
    texture: Option<egui::TextureHandle>,
}

impl Content {
    /// Installs the app's font set on `ctx`: the embedded faces and the system font read onto the heap (as when B0 was
    /// measured, before card L6 mapped it).
    pub fn new(ctx: &egui::Context) -> Self {
        ctx.set_fonts(sx_ui_kit::fonts::definitions_for_app(&sx_platform::fs::ReadingFileMapper));
        Content { texture: None }
    }

    /// The gradient picture as a texture of `ctx`.
    fn make_texture(ctx: &egui::Context) -> egui::TextureHandle {
        let mut rgba = Vec::with_capacity(PICTURE_WIDTH * PICTURE_HEIGHT * 4);
        // Row by row, so the colours change with both x and y and the picture does not compress to nothing
        for y in 0..PICTURE_HEIGHT {
            // One pixel per column
            for x in 0..PICTURE_WIDTH {
                rgba.extend_from_slice(&[
                    (x * 255 / PICTURE_WIDTH) as u8,
                    (y * 255 / PICTURE_HEIGHT) as u8,
                    ((x + y) * 255 / (PICTURE_WIDTH + PICTURE_HEIGHT)) as u8,
                    255,
                ]);
            }
        }
        let image = egui::ColorImage::from_rgba_unmultiplied([PICTURE_WIDTH, PICTURE_HEIGHT], &rgba);
        ctx.load_texture("g0-picture", image, egui::TextureOptions::LINEAR)
    }

    /// Draws the window content into `ui`.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        // The texture is made at the first frame, like a picture the first window shows
        let texture = self.texture.get_or_insert_with(|| Self::make_texture(ui.ctx()));
        ui.heading("G0 spike window");
        ui.label("Tray icon, hotkey and this window belong to one process; closing the window must give the memory back.");
        ui.label("Fonts: the app's embedded set. Latin, Tiếng Việt, العربية, עברית, ไทย, हिन्दी.");
        ui.add(egui::Image::new((texture.id(), texture.size_vec2())).max_width(760.0));
    }
}
