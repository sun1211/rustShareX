//! The shell's window content of the viewer: it reads the hub, draws, and closes through intents.

use super::events::{ViewerInput, viewer_inputs};
use super::model::{build_viewer_view, stage_local};
use super::render::{Draw, show_viewer};
use crate::rules::{IDENTITY_VIEWER_TRANSFORM, ViewerTransform, navigate_index, zoom_viewer_at};
use crate::session::{ViewerHub, ViewerProbe};
use egui::{ColorImage, Context, TextureHandle, TextureOptions, Ui, ViewportBuilder, ViewportCommand};
use serde_json::json;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_kernel::ReadView;
use sx_kernel::Request;
use sx_platform::dialogs::Dialogs;
use sx_platform::fs::FileSystem;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};

/// The picture on screen.
struct Shown {
    id: u64,
    index: usize,
    texture: TextureHandle,
    name: Option<String>,
}

/// The viewer window (S-VIEW-01).
pub struct ViewerWindow {
    hub: ViewerHub,
    fs: Arc<dyn FileSystem>,
    dialogs: Arc<dyn Dialogs>,
    shown: Option<Shown>,
    transform: ViewerTransform,
    focused_once: bool,
    asked: Option<u64>,
    placed: bool,
}

impl ViewerWindow {
    /// A viewer window over `hub`; `fs` reads the pictures and `dialogs` asks for one when empty.
    pub fn new(hub: ViewerHub, fs: Arc<dyn FileSystem>, dialogs: Arc<dyn Dialogs>) -> Self {
        Self {
            hub,
            fs,
            dialogs,
            shown: None,
            transform: IDENTITY_VIEWER_TRANSFORM,
            focused_once: false,
            asked: None,
            placed: false,
        }
    }

    /// The close intent of the session.
    fn close(id: u64, cx: &mut WindowCx<'_>) {
        cx.intents.push(Intent::Run(
            Request::new("viewer.close", Origin::Ui).params(json!({ "id": id })),
        ));
    }

    /// Decodes and uploads the picture at `index`; `None` when it cannot be read.
    fn load(&self, ctx: &Context, id: u64, index: usize) -> Option<Shown> {
        // Reads and decodes the picture, then uploads it as a texture
        let session = self.hub.session(id)?;
        let bytes = self.hub.read(self.fs.as_ref(), id, index)?;
        let image = sx_codecs::decode_image(&bytes, true).ok()?;
        let size = [image.width() as usize, image.height() as usize];
        let color = ColorImage::from_rgba_unmultiplied(size, image.data());
        let texture = ctx.load_texture(format!("viewer-{id}-{index}"), color, TextureOptions::LINEAR);
        let name = session
            .files
            .get(index)
            .map(|p| p.rsplit(['/', '\\']).next().unwrap_or(p).to_owned())
            .or_else(|| self.hub.data_name(id));
        Some(Shown {
            id,
            index,
            texture,
            name,
        })
    }

    /// Makes the shown picture the session's selected one.
    fn sync_picture(&mut self, ctx: &Context, id: u64) {
        // A closed session has no picture to sync
        let Some(session) = self.hub.session(id) else {
            // Nothing to sync
            return;
        };
        // Already showing this picture
        if self
            .shown
            .as_ref()
            .is_some_and(|s| s.id == id && s.index == session.index)
        {
            // The picture on screen is already the selected one
            return;
        }
        self.transform = IDENTITY_VIEWER_TRANSFORM;
        self.shown = self.load(ctx, id, session.index);
    }

    /// The empty viewer asks for a file once; a cancel closes it.
    fn ask_for_file(&mut self, id: u64, cx: &mut WindowCx<'_>) {
        // Asked already for this session
        if self.asked == Some(id) {
            return;
        }
        self.asked = Some(id);
        // A cancelled or refused pick ends the viewer
        if self
            .hub
            .pick(self.fs.as_ref(), self.dialogs.as_ref(), id)
            .is_none()
        {
            Self::close(id, cx);
        }
    }

    /// Moves the selection by `delta`.
    fn step(&self, id: u64, delta: i64) {
        // A closed session cannot step
        let Some(session) = self.hub.session(id) else {
            // Nothing to step
            return;
        };
        self.hub.select(
            id,
            navigate_index(session.index, session.files.len(), delta, false),
        );
    }

    /// One input of the frame.
    fn apply(
        &mut self,
        id: u64,
        input: ViewerInput,
        ctx: &Context,
        stage: Option<egui::Rect>,
        cx: &mut WindowCx<'_>,
    ) {
        match input {
            ViewerInput::Previous => self.step(id, -1),
            ViewerInput::Next => self.step(id, 1),
            ViewerInput::Close => Self::close(id, cx),
            ViewerInput::Zoom(notches) => self.zoom(ctx, stage, notches),
        }
    }

    /// Covers the monitor once it is known: the viewer is an overlay over the screen, as in the original.
    fn cover_monitor(&mut self, ctx: &Context) {
        // Placed already, or the window system has not told the monitor yet
        let Some(monitor) = ctx.input(|i| i.viewport().monitor_size).filter(|_| !self.placed) else {
            return;
        };
        self.placed = true;
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(0.0, 0.0)));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(monitor));
    }

    /// Records the frame for the e2e probe.
    fn publish(&self, ctx: &Context) {
        let (outer, monitor) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().monitor_size));
        self.hub.publish(ViewerProbe {
            zoom: self.transform.scale,
            window: outer.map(|r| [r.min.x, r.min.y, r.width(), r.height()]),
            monitor: monitor.map(|m| [m.x, m.y]),
        });
    }

    /// Zooms around the pointer.
    fn zoom(&mut self, ctx: &Context, stage: Option<egui::Rect>, notches: f64) {
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        // Without a stage or pointer the centre is the anchor
        let local = stage.zip(pointer).map_or((0.0, 0.0), |(s, p)| stage_local(s, p));
        self.transform = zoom_viewer_at(self.transform, notches, local);
    }
}

impl WindowContent for ViewerWindow {
    /// The picture on the graphics card goes; the next frame loads the selected file again (`sync_picture` finds none shown).
    fn on_release(&mut self, _ctx: &Context) {
        self.shown = None;
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        // No session: nothing to draw
        let Some(id) = self.hub.current() else {
            return;
        };
        send_title(&ctx, cx.i18n.tr("viewer-title"));
        // The OS close button closes the session
        if ctx.input(|i| i.viewport().close_requested()) {
            return Self::close(id, cx);
        }
        let empty =
            self.hub.session(id).is_some_and(|s| s.files.is_empty()) && self.hub.data_name(id).is_none();
        // An empty session asks for a file first
        if empty {
            self.ask_for_file(id, cx);
        }
        self.sync_picture(&ctx, id);
        let session = self.hub.session(id);
        let (index, count) = session.map_or((0, 0), |s| (s.index, s.files.len()));
        let size = self
            .shown
            .as_ref()
            .map(|s| (s.texture.size()[0] as u32, s.texture.size()[1] as u32));
        let name = self.shown.as_ref().and_then(|s| s.name.clone());
        let view = build_viewer_view(index, count, name.as_deref(), size);
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
            view: &view,
            texture: self.shown.as_ref().map(|s| &s.texture),
            transform: self.transform,
        };
        let frame = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| show_viewer(ui, &draw))
            .inner;
        self.apply_frame(id, &ctx, &frame, cx);
        self.cover_monitor(&ctx);
        self.publish(&ctx);
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.hub.current().is_some())
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        builder.with_always_on_top().with_decorations(false)
    }
}

impl ViewerWindow {
    /// The chevrons, clicks and keys of the frame.
    fn apply_frame(
        &mut self,
        id: u64,
        ctx: &Context,
        frame: &super::render::ViewerFrame,
        cx: &mut WindowCx<'_>,
    ) {
        // Chevron buttons step
        if frame.previous {
            self.step(id, -1);
        }
        // The next chevron goes forward, the previous one back
        if frame.next {
            self.step(id, 1);
        }
        // Middle click: back to fit
        if frame.reset {
            self.transform = IDENTITY_VIEWER_TRANSFORM;
        }
        // A click on the picture closes
        if frame.close {
            Self::close(id, cx);
        }
        let events = ctx.input(|i| i.events.clone());
        // Keys and the wheel
        for input in viewer_inputs(&events) {
            self.apply(id, input, ctx, frame.stage, cx);
        }
        // The state, not the event: "got the focus" can come in a frame of the new window that this content does not draw
        self.focused_once |= ctx.input(|i| i.focused);
        self.close_on_focus_loss(id, &events, cx);
    }

    /// Losing focus closes the viewer once a picture shows (it was focused before).
    fn close_on_focus_loss(&mut self, id: u64, events: &[egui::Event], cx: &mut WindowCx<'_>) {
        // Focus changes of the frame
        for event in events {
            // Only a focus change matters here
            if let egui::Event::WindowFocused(on) = event {
                self.focused_once |= *on;
                // Only a viewer that showed a picture closes on blur
                if !*on && self.focused_once && self.shown.is_some() {
                    Self::close(id, cx);
                }
            }
        }
    }
}

/// Sends the window title only when the OS window does not show it yet: every viewport command asks egui for another
/// frame, so a title sent on every frame would keep the window from ever going idle.
fn send_title(ctx: &egui::Context, title: String) {
    // The title the OS window had when this pass began (also right after a window was reopened)
    let shown = ctx.input(|i| i.viewport().title.clone());
    // A window that already shows the title needs no command
    if shown.as_deref() == Some(title.as_str()) {
        return;
    }
    ctx.send_viewport_cmd(ViewportCommand::Title(title));
}
