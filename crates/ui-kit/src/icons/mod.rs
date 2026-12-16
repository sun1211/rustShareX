//! Lucide icons (224 SVGs from `docs/design/v2/icons`), drawn through egui's SVG loader and tinted per use.

mod generated;
#[cfg(test)]
mod generator;
mod lucide;
#[cfg(test)]
mod tests;

pub use generated::Icon;
pub use lucide::named_icon;

use egui::{Color32, Response, Ui, Vec2};

impl Icon {
    /// Cache key of the rasterised icon.
    pub fn uri(self) -> String {
        format!("bytes://sx-icon-{}.svg", self.name())
    }

    /// The SVG source with `currentColor` replaced by white, so the image tint is the final colour.
    pub fn tintable_svg(self) -> String {
        self.svg().replace("currentColor", "#FFFFFF")
    }

    /// The icon as an egui image of `size` points; tint it with `.tint(colour)`.
    pub fn image(self, size: f32) -> egui::Image<'static> {
        egui::Image::from_bytes(self.uri(), self.tintable_svg().into_bytes())
            .fit_to_exact_size(Vec2::splat(size))
    }

    /// Like [`Icon::image`], drawn with a `stroke` of its own on the 24 point icon grid (`.check .box .ic` is stroke 3).
    pub fn image_stroked(self, size: f32, stroke: f32) -> egui::Image<'static> {
        // The bundled icons are all stroked 1.75; the stroke is part of the cache key so each weight is rasterised once
        let svg = self
            .tintable_svg()
            .replace("stroke-width=\"1.75\"", &format!("stroke-width=\"{stroke}\""));
        let uri = format!("bytes://sx-icon-{}-stroke-{stroke}.svg", self.name());
        egui::Image::from_bytes(uri, svg.into_bytes()).fit_to_exact_size(Vec2::splat(size))
    }
}

/// Installs the image loaders the icons need (call once at startup).
pub fn install(ctx: &egui::Context) {
    egui_extras::install_image_loaders(ctx);
}

/// Draws an icon of `size` points in `color` and returns its response.
pub fn show(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    ui.add(icon.image(size).tint(color))
}
