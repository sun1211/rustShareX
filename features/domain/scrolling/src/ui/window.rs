//! The shell content of the scrolling capture window (S-CAP-03).

use super::model::build_view;
use super::render::{Look, ScrollAction, WindowState, render_window};
use crate::HELP_URL;
use crate::ScrollingSignal;
use crate::hub::ScrollingHub;
use egui::{ColorImage, Pos2, TextureHandle, TextureOptions, Ui, Vec2, ViewportBuilder, ViewportCommand};
use std::sync::Arc;
use sx_kernel::ReadView;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_stitching::ScrollingOptions;

/// The window over the hub.
pub struct ScrollingCaptureWindow {
    hub: Arc<ScrollingHub>,
    signal: Option<Arc<ScrollingSignal>>,
    state: WindowState,
    texture: Option<(usize, TextureHandle)>,
}

impl ScrollingCaptureWindow {
    /// The window also opens and starts when the `ScrollingCapture` job raises `signal`.
    pub fn with_signal(mut self, signal: Arc<ScrollingSignal>) -> Self {
        self.signal = Some(signal);
        self
    }

    /// A window over `hub`.
    pub fn new(hub: Arc<ScrollingHub>) -> Self {
        Self {
            hub,
            signal: None,
            state: WindowState::default(),
            texture: None,
        }
    }

    /// The texture of the stitched picture, decoded again only when the picture changed.
    fn texture_of(&mut self, ctx: &egui::Context, png: Option<&Arc<Vec<u8>>>) -> Option<&TextureHandle> {
        let png = png?;
        let key = Arc::as_ptr(png) as usize;
        // A new picture is decoded into a texture
        if self.texture.as_ref().map(|(k, _)| *k) != Some(key) {
            self.render_load_texture(ctx, png, key)?;
        }
        self.texture.as_ref().map(|(_, t)| t)
    }

    /// Decodes the PNG into a texture; `None` when it cannot be decoded.
    fn render_load_texture(&mut self, ctx: &egui::Context, png: &[u8], key: usize) -> Option<()> {
        let image = sx_codecs::decode_image_raw(png).ok()?;
        // The decoded pixels are straight RGBA
        let size = [image.width() as usize, image.height() as usize];
        let color = ColorImage::from_rgba_unmultiplied(size, image.data());
        self.texture = Some((
            key,
            ctx.load_texture("scrolling-preview", color, TextureOptions::LINEAR),
        ));
        Some(())
    }

    /// Stores the options in the host and the hub.
    fn render_save_options(&self, options: ScrollingOptions) {
        self.hub.backend().save_options(options);
        self.hub.set_options(options);
    }
}

impl WindowContent for ScrollingCaptureWindow {
    /// The stitched picture's texture goes; `texture_of` decodes the hub's PNG again.
    fn on_release(&mut self, _ctx: &egui::Context) {
        self.texture = None;
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // A job that opened the window also starts the capture
        if self.signal.as_ref().is_some_and(|s| s.take_start()) {
            self.hub.backend().start_stop();
        }
        let snapshot = self.hub.snapshot();
        let view = build_view(&snapshot);
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let ctx = ui.ctx().clone();
        let texture = self.texture_of(&ctx, snapshot.preview.as_ref()).cloned();
        // The toolbar and the status bar run edge to edge, so the panel has no margin of its own
        let actions = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                render_window(
                    ui,
                    &look,
                    &view,
                    snapshot.options,
                    texture.as_ref(),
                    &mut self.state,
                )
            })
            .inner;
        let backend = self.hub.backend();
        // Each action goes to the host
        for action in actions {
            // One arm per case of `action`
            match action {
                ScrollAction::StartStop => backend.start_stop(),
                ScrollAction::Upload => backend.upload(),
                ScrollAction::Copy => backend.copy(),
                ScrollAction::Help => backend.open_url(HELP_URL),
                ScrollAction::SaveOptions(options) => self.render_save_options(options),
            }
        }
        // The loop runs on its own thread and wakes the UI through the hub when it reports something, so the window does
        // not poll (plan v6 card R-01, RC3)
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        // A raised signal opens the window once; otherwise the user decides
        self.signal.as_ref().filter(|s| s.take_open()).map(|_| true)
    }
}

/// The frame around the region that is being scrolled (S-CAP-04).
pub struct ScrollBorderWindow {
    hub: Arc<ScrollingHub>,
    placed: Option<(i32, i32, u32, u32)>,
}

impl ScrollBorderWindow {
    /// A border over the hub.
    pub fn new(hub: Arc<ScrollingHub>) -> Self {
        Self { hub, placed: None }
    }

    /// Moves the window around the region, once per change.
    fn place(&mut self, ctx: &egui::Context, rect: (i32, i32, u32, u32)) {
        // Only a moved or resized region needs a command
        if self.placed == Some(rect) {
            return;
        }
        self.placed = Some(rect);
        // The region is in physical pixels, the window in points
        let scale = ctx.pixels_per_point();
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(
            rect.0 as f32 / scale,
            rect.1 as f32 / scale,
        )));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
            rect.2 as f32 / scale,
            rect.3 as f32 / scale,
        )));
    }
}

impl WindowContent for ScrollBorderWindow {
    fn show(&mut self, ui: &mut Ui, _cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        // The frame follows the region the loop reported
        if let Some(rect) = self.hub.snapshot().border {
            self.place(&ctx, rect);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                sx_ui_kit::widgets::region_frame(ui.painter(), ui.max_rect());
            });
        // The hub wakes the UI when the region moves, so the border does not poll (plan v6 card R-01, RC3)
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        // The window lives exactly while the loop shows a border
        Some(self.hub.snapshot().border.is_some())
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        builder
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_mouse_passthrough(true)
    }
}
