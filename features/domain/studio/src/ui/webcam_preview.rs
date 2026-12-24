//! The floating picture of the camera (S-STU-04, plan v8 U-09): cut to the chosen shape, moved with the pointer, or docked to the
//! pill.

use super::Look;
use super::hud::{Settle, set, store_place};
use crate::camera::CameraPreview;
use crate::hud_model::PreviewLook;
use egui::{
    Color32, ColorImage, Context, Pos2, Rect, RichText, Sense, TextureHandle, TextureOptions, Ui,
    ViewportBuilder, ViewportCommand, WidgetInfo, pos2, vec2,
};
use serde_json::json;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use sx_kernel::ReadView;
use sx_raster::RgbaImage;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_studio_model::WebcamShape;
use sx_ui_kit::widgets::card;

/// Side of the window (Recordly `LaunchWindow.module.css`, `.recordingWebcamPreview`).
pub const SIDE: f32 = 230.0;
/// Space between the picture and the pill (`.webcamHudDock`).
pub const GAP: f32 = 10.0;
/// How long the window holds still before its place is stored.
const STILL: Duration = Duration::from_millis(300);

/// What the pill tells the preview.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Berth {
    /// The settings.
    pub look: PreviewLook,
    /// The upper left corner above the pill.
    pub dock: Pos2,
}

/// The preview as the pill and its own window share it.
pub struct WebcamPreview {
    /// The camera.
    pub camera: Arc<CameraPreview>,
    berth: Mutex<Berth>,
}

impl WebcamPreview {
    /// The preview over a camera.
    pub fn new(camera: Arc<CameraPreview>) -> Arc<Self> {
        Arc::new(Self {
            camera,
            berth: Mutex::default(),
        })
    }

    /// Where and how it is shown.
    pub fn berth(&self) -> Berth {
        *self.berth.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The pill moved, or the settings changed.
    pub fn set_berth(&self, berth: Berth) {
        *self.berth.lock().unwrap_or_else(PoisonError::into_inner) = berth;
    }
}

/// How much of a pixel lies inside `shape`; `x` and `y` go from -1 to 1, `pixel` is the size of a pixel on that scale.
fn coverage(shape: WebcamShape, x: f64, y: f64, pixel: f64) -> f64 {
    // The power of |x|^n + |y|^n = 1: a circle, a superellipse, or no curve at all
    let power = match shape {
        WebcamShape::Circle => 2.0,
        WebcamShape::Squircle => 4.0,
        // Nothing is cut off
        WebcamShape::Rectangle => return 1.0,
    };
    let distance = (x.abs().powf(power) + y.abs().powf(power)).powf(1.0 / power);
    ((1.0 - distance) / pixel + 0.5).clamp(0.0, 1.0)
}

/// The part of `picture` inside `shape`: its square middle for the round shapes, all of it for the rectangle.
pub fn cut(picture: &RgbaImage, shape: WebcamShape) -> ColorImage {
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    let side = width.min(height);
    // Only the rectangle keeps the shape of the camera
    let (w, h) = if shape == WebcamShape::Rectangle {
        (width, height)
    } else {
        (side, side)
    };
    let (left, top) = ((width - w) / 2, (height - h) / 2);
    let place = |at: usize, of: usize| (at as f64 + 0.5) / of as f64 * 2.0 - 1.0;
    let pixels = (0..w * h)
        .map(|index| {
            let (x, y) = (index % w, index / w);
            let at = ((top + y) * width + left + x) * 4;
            let inside = coverage(shape, place(x, w), place(y, h), 2.0 / side as f64);
            // The picture has as many bytes as its size says
            match picture.data().get(at..at + 3) {
                Some(&[r, g, b]) => Color32::from_rgba_unmultiplied(r, g, b, (inside * 255.0).round() as u8),
                Some(_) | None => Color32::TRANSPARENT,
            }
        })
        .collect();
    ColorImage::new([w, h], pixels)
}

/// The name of a shape.
pub fn get_shape_key(shape: WebcamShape) -> &'static str {
    // One word per shape
    match shape {
        WebcamShape::Circle => "studio-webcam-circle",
        WebcamShape::Squircle => "studio-webcam-squircle",
        WebcamShape::Rectangle => "studio-webcam-rectangle",
    }
}

/// The picture in the middle of the window.
fn render_picture(ui: &Ui, texture: &TextureHandle) {
    let size = texture.size_vec2();
    let place = Rect::from_center_size(ui.max_rect().center(), size * (SIDE / size.max_elem()));
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(texture.id(), place, whole, Color32::WHITE);
}

/// Says that the camera gives no picture.
fn render_unavailable(ui: &mut Ui, look: &Look<'_>) {
    card(ui, look.theme, |ui| {
        let text = RichText::new(look.i18n.tr("studio-webcam-unavailable"));
        let label = ui.label(text.color(look.theme.palette().text_secondary));
        sx_ui_kit::a11y::annotate(ui.ctx(), &label, "s-stu-04-unavailable");
    });
}

/// The preview; true when the user starts to drag it.
pub fn render_webcam(
    ui: &mut Ui,
    look: &Look<'_>,
    shape: WebcamShape,
    texture: Option<&TextureHandle>,
    failed: bool,
) -> bool {
    // The first picture takes a moment
    if let Some(texture) = texture {
        render_picture(ui, texture);
    }
    // A camera that is in use or was refused
    if failed {
        render_unavailable(ui, look);
    }
    let grip = ui.interact(ui.max_rect(), ui.scope_id().with("grip"), Sense::drag());
    let name = format!(
        "{}: {}",
        look.i18n.tr("studio-webcam-preview"),
        look.i18n.tr(get_shape_key(shape))
    );
    // Not named as a picture before there is one
    if texture.is_some() {
        render_name(ui, &grip, &name);
    }
    grip.drag_started()
}

/// Names the picture for screen readers.
fn render_name(ui: &Ui, grip: &egui::Response, name: &str) {
    grip.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Image, true, name));
    sx_ui_kit::a11y::annotate(ui.ctx(), grip, "s-stu-04-picture");
}

/// A picture on the graphics card and the shape it was cut to.
type Shown = (Arc<RgbaImage>, WebcamShape, TextureHandle);

/// The window content.
pub struct WebcamWindow {
    preview: Arc<WebcamPreview>,
    shown: Option<Shown>,
    /// Where the window was put.
    placed: Option<Pos2>,
    settle: Settle,
    /// The last pass drawn; one that did not grow belongs to a new window.
    pass: u64,
}

impl WebcamWindow {
    /// The window over the shared preview.
    pub fn new(preview: Arc<WebcamPreview>) -> Self {
        Self {
            preview,
            shown: None,
            placed: None,
            settle: Settle::default(),
            pass: 0,
        }
    }

    /// Uploads the newest picture.
    fn follow_picture(&mut self, ctx: &Context, shape: WebcamShape) {
        // The camera has not answered yet
        let Some(picture) = self.preview.camera.picture() else {
            // The old picture belongs to another camera
            self.shown = None;
            // Nothing to show
            return;
        };
        let same = |(shown, cut, _): &Shown| Arc::ptr_eq(shown, &picture) && *cut == shape;
        // The same picture is on the card already
        if self.shown.as_ref().is_some_and(same) {
            return;
        }
        let texture = ctx.load_texture("studio-webcam", cut(&picture, shape), TextureOptions::LINEAR);
        self.shown = Some((picture, shape, texture));
    }

    /// Puts the window where the pill or the settings want it.
    fn place(&mut self, ctx: &Context, berth: &Berth) {
        let pass = ctx.cumulative_pass_nr();
        // A new window starts where the system made it
        if pass <= self.pass {
            self.placed = None;
        }
        self.pass = pass;
        let free = berth.look.place.map_or(berth.dock, |(x, y)| pos2(x, y));
        // Beside the pill or where the user left it
        let wanted = if berth.look.docked { berth.dock } else { free };
        // The user moves a preview that is not docked; it is placed once
        let known = self
            .placed
            .is_some_and(|at| !berth.look.docked || at.distance(wanted) < 1.0);
        // It is there already
        if known {
            // No command for the window
            return;
        }
        self.placed = Some(wanted);
        self.settle.set(wanted);
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(wanted));
    }

    /// The drag takes the preview away from the pill.
    fn undock(&self, ctx: &Context, berth: &mut Berth, cx: &mut WindowCx<'_>) {
        // The window stays under the pointer, so it needs no new place
        berth.look.docked = false;
        berth.look.place = self.placed.map(|at| (at.x, at.y));
        self.preview.set_berth(*berth);
        cx.intents.push(set("StudioWebcamPreviewDocked", json!(false)));
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }

    /// Stores the place of a preview that is not docked once it holds still.
    fn follow_move(&mut self, ctx: &Context, docked: bool, cx: &mut WindowCx<'_>) {
        // A docked preview follows the pill
        let Some(outer) = ctx.input(|i| i.viewport().outer_rect).filter(|_| !docked) else {
            return;
        };
        let now = ctx.input(|i| i.time) * 1000.0;
        // Once per move
        if let Some(at) = self.settle.observe(outer.min, now) {
            store_place("StudioWebcamPreviewPosition", at, cx.intents, ctx);
        }
        // The frame that finds it still
        if self.settle.is_waiting() {
            ctx.request_repaint_after(STILL);
        }
    }
}

impl WindowContent for WebcamWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        let mut berth = self.preview.berth();
        self.follow_picture(&ctx, berth.look.shape);
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let texture = self.shown.as_ref().map(|(_, _, texture)| texture);
        let failed = self.preview.camera.failed();
        let dragged = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                render_webcam(ui, &look, berth.look.shape, texture, failed)
            })
            .inner;
        // Whoever moves it away from the pill wants it free
        if dragged {
            self.undock(&ctx, &mut berth, cx);
        }
        self.place(&ctx, &berth);
        self.follow_move(&ctx, berth.look.docked, cx);
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.preview.camera.is_wanted())
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        // As the pill: frameless and see-through around the picture
        builder
            .with_inner_size(vec2(SIDE, SIDE))
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(false)
            .with_maximize_button(false)
            .with_minimize_button(false)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    /// E-U09-2 without the window: the corner of the picture is cut off by the round shapes, its middle never; the squircle
    /// keeps more than the circle. Covers: [F-RL-REC-10][S-STU-04]
    #[test]
    fn the_picture_is_cut_to_the_shape() {
        let picture = RgbaImage::new(64, 36, [200, 100, 50, 255].repeat(64 * 36)).unwrap();
        let alpha = |shape, x: f32, y: f32| {
            let image = cut(&picture, shape);
            let at = |share: f32, side: usize| (share * side as f32) as usize;
            let pixel = image.pixels[at(y, image.size[1]) * image.size[0] + at(x, image.size[0])];
            (image.size, pixel.a())
        };
        // The corner, and a point 12 % from both sides, which lies between the circle and the squircle
        for (shape, size, corner, near) in [
            (WebcamShape::Circle, [36, 36], 0, 0),
            (WebcamShape::Squircle, [36, 36], 0, 255),
            (WebcamShape::Rectangle, [64, 36], 255, 255),
        ] {
            assert_eq!(alpha(shape, 0.0, 0.0), (size, corner), "{shape:?}");
            assert_eq!(alpha(shape, 0.12, 0.12), (size, near), "{shape:?}");
            assert_eq!(alpha(shape, 0.5, 0.5), (size, 255), "{shape:?}");
        }
    }
}
