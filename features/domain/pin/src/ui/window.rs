//! The shell's window contents of pin to screen: they read the hub, draw, and send what the user did as intents.

use super::events::{PinInput, close_intent, copy_intent, pin_inputs, reset_state, run, save_options_intent};
use super::model::{OptionsDraft, build_pinned_view, build_startup_view};
use super::render::{
    Look, OptionsAction, PinAction, StartupAction, render_options, render_pinned, render_startup,
};
use crate::hub::{PinEntry, PinHub, PinMessage};
use egui::{ColorImage, Context, TextureHandle, TextureOptions, Ui, ViewportBuilder, ViewportCommand};
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use sx_capture_math::pin::{PinCommand, PinRect, PinState, toggle_pin_minimized};
use sx_kernel::ReadView;
use sx_platform::dialogs::{Dialogs, FileDialogOptions};
use sx_shell::windows::{WindowContent, WindowCx};

/// Work area assumed when the window system does not report the monitor.
const FALLBACK_WORK_AREA: (f64, f64) = (1920.0, 1080.0);

/// The start-up window (S-PIN-01).
pub struct PinStartupWindow {
    hub: PinHub,
    dialogs: Arc<dyn Dialogs>,
}

impl PinStartupWindow {
    /// A start-up window over `hub`; `dialogs` opens the image picker.
    pub fn new(hub: PinHub, dialogs: Arc<dyn Dialogs>) -> Self {
        Self { hub, dialogs }
    }

    /// The file the user picks, or `None` when cancelled.
    fn pick_file(&self) -> Option<PathBuf> {
        let options = FileDialogOptions {
            title: "Select image".to_owned(),
            directory: None,
            extensions: sx_pipeline_plan::TASK_IMAGE_EXTENSIONS
                .iter()
                .map(|e| (*e).to_owned())
                .collect(),
            file_name: None,
        };
        self.dialogs.open_files(&options).ok()?.into_iter().next()
    }

    /// Runs the file picker; the chosen file is pinned, a cancel is the "no image" error.
    fn choose_file(&self, cx: &mut WindowCx<'_>) {
        // A cancelled dialog shows the error line
        let Some(path) = self.pick_file() else {
            self.hub.set_startup_error(PinMessage::NoImageSelected);
            return;
        };
        cx.intents
            .push(run("pin.from_file", json!({ "file": path.to_string_lossy() })));
    }

    /// One action of the window.
    fn apply(&self, action: StartupAction, cx: &mut WindowCx<'_>) {
        match action {
            StartupAction::Region => cx.intents.push(run("pin.from_screen", json!({}))),
            StartupAction::Clipboard => cx.intents.push(run("pin.from_clipboard", json!({}))),
            StartupAction::File => self.choose_file(cx),
        }
    }
}

impl WindowContent for PinStartupWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("pin-startup-title"));
        // The `FromFile` job without a file asks for the dialog
        if self.hub.take_file_pick() {
            self.choose_file(cx);
        }
        // The window's own close button ends the start-up
        if ctx.input(|i| i.viewport().close_requested()) {
            self.hub.close_startup();
        }
        let view = build_startup_view(&self.hub.startup());
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // The window lays out its own paddings on the app background, so the panel adds none
        let page = egui::Frame::new().fill(look.theme.palette().bg_app);
        let actions = egui::CentralPanel::default()
            .frame(page)
            .show(ui, |ui| render_startup(ui, &look, &view))
            .inner;
        // Each button of the frame
        for action in actions {
            self.apply(action, cx);
        }
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        let s = self.hub.startup();
        Some(s.open && !s.hidden)
    }
}

/// The pinned picture (S-PIN-02): shows the newest pin; closing it reveals the one below.
pub struct PinWindow {
    hub: PinHub,
    textures: HashMap<u64, TextureHandle>,
    sent: Option<(u64, PinRect)>,
}

impl PinWindow {
    /// A pin window over `hub`.
    pub fn new(hub: PinHub) -> Self {
        Self {
            hub,
            textures: HashMap::new(),
            sent: None,
        }
    }

    /// The texture of an entry, uploaded once.
    fn texture(&mut self, ctx: &Context, entry: &PinEntry) -> TextureHandle {
        // Uploads the picture once and reuses the texture while the quality setting is unchanged
        self.textures
            .entry(entry.id)
            .or_insert_with(|| {
                let size = [entry.picture.width() as usize, entry.picture.height() as usize];
                let image = ColorImage::from_rgba_unmultiplied(size, entry.picture.rgba());
                // High quality scaling filters linearly, otherwise pixels stay sharp
                let options = if entry.settings.high_quality_scale {
                    TextureOptions::LINEAR
                } else {
                    TextureOptions::NEAREST
                };
                ctx.load_texture(format!("pin-{}", entry.id), image, options)
            })
            .clone()
    }

    /// Places a new pin and tells the OS window where it goes and how big it is.
    fn sync_bounds(&mut self, ctx: &Context, entry: &PinEntry) {
        // Work area in points from the monitor, else the fallback
        let work = ctx
            .input(|i| i.viewport().monitor_size)
            .map_or(FALLBACK_WORK_AREA, |m| (f64::from(m.x), f64::from(m.y)));
        let ppp = f64::from(ctx.pixels_per_point());
        // A pin without bounds is placed first
        if entry.bounds.is_none() {
            self.hub.place(
                entry.id,
                PinRect {
                    x: 0,
                    y: 0,
                    width: work.0 as i64,
                    height: work.1 as i64,
                },
                ppp,
            );
        }
        // Without bounds the pin is not placed yet
        let Some(bounds) = self.hub.bounds(entry.id) else {
            // Wait for the hub to place it
            return;
        };
        // Only a change of the bounds is sent
        if self.sent == Some((entry.id, bounds)) {
            return;
        }
        self.sent = Some((entry.id, bounds));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(
            bounds.x as f32,
            bounds.y as f32,
        )));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(
            bounds.width as f32,
            bounds.height as f32,
        )));
    }

    /// A state the hub keeps and the window follows.
    fn apply_state(&self, id: u64, state: PinState) {
        self.hub.update(id, state);
    }

    /// One input from the keyboard or wheel.
    fn apply_input(&self, entry: &PinEntry, input: PinInput, cx: &mut WindowCx<'_>) {
        match input {
            PinInput::Command(PinCommand::State(state)) => self.apply_state(entry.id, state),
            PinInput::Command(PinCommand::Move { dx, dy }) => self.hub.move_by(entry.id, dx, dy),
            PinInput::Command(PinCommand::Copy) => cx.intents.push(copy_intent(entry.id)),
            PinInput::Command(PinCommand::Close) => cx.intents.push(close_intent(entry.id)),
            PinInput::Reset => self.apply_state(entry.id, reset_state(&entry.state)),
            PinInput::Options => self.hub.set_options_open(true),
        }
    }

    /// One toolbar button or gesture.
    fn apply_action(&self, ctx: &Context, entry: &PinEntry, action: PinAction, cx: &mut WindowCx<'_>) {
        match action {
            PinAction::Copy => cx.intents.push(copy_intent(entry.id)),
            PinAction::Close => cx.intents.push(close_intent(entry.id)),
            PinAction::Options => self.hub.set_options_open(true),
            PinAction::ResetScale => self.apply_state(entry.id, reset_state(&entry.state)),
            PinAction::ToggleMinimized => self.apply_state(entry.id, toggle_pin_minimized(&entry.state)),
            PinAction::Drag => ctx.send_viewport_cmd(ViewportCommand::StartDrag),
        }
    }
}

impl WindowContent for PinWindow {
    /// Every pin's texture goes; `texture` uploads the one on screen again from the hub's picture.
    fn on_release(&mut self, _ctx: &Context) {
        self.textures.clear();
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        // The newest pin is the one on screen
        let Some(entry) = self.hub.entries().pop() else {
            return;
        };
        send_title(&ctx, cx.i18n.tr("pin-title"));
        // The OS close request closes the pin
        if ctx.input(|i| i.viewport().close_requested()) {
            return self.hub.close(entry.id);
        }
        self.sync_bounds(&ctx, &entry);
        // The entry again: placing changed its bounds, the settings may differ
        let entry = self.hub.entry(entry.id).unwrap_or(entry);
        let texture = self.texture(&ctx, &entry);
        let inside = ctx.input(|i| i.pointer.hover_pos().is_some());
        let view = build_pinned_view(&entry, inside);
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let frame = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| render_pinned(ui, &look, &view, Some(&texture)))
            .inner;
        // The wheel and keys of the frame
        let events = ctx.input(|i| i.events.clone());
        // Each input becomes a hub update
        for input in pin_inputs(&events, &entry.state, &entry.settings) {
            self.apply_input(&entry, input, cx);
        }
        // The toolbar and gestures of the frame
        for action in frame.actions {
            self.apply_action(&ctx, &entry, action, cx);
        }
        // Right click closes
        if frame.close_requested {
            cx.intents.push(close_intent(entry.id));
        }
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.hub.count() > 0)
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        let top = self.hub.options().top_most;
        let builder = builder
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_taskbar(false);
        // Always on top unless the option is off
        if top {
            builder.with_always_on_top()
        } else {
            builder
        }
    }
}

/// The options window (S-PIN-03).
pub struct PinOptionsWindow {
    hub: PinHub,
    draft: Option<OptionsDraft>,
}

impl PinOptionsWindow {
    /// An options window over `hub`.
    pub fn new(hub: PinHub) -> Self {
        Self { hub, draft: None }
    }

    /// Ends the edit: the draft is dropped and the window closes.
    fn finish(&mut self) {
        self.draft = None;
        self.hub.set_options_open(false);
    }

    /// The answer of Save / Cancel.
    fn apply(&mut self, action: OptionsAction, cx: &mut WindowCx<'_>) {
        match action {
            OptionsAction::Save => self.save(cx),
            OptionsAction::Cancel => self.finish(),
        }
    }

    /// Stores the draft in the hub and the settings file, then closes.
    fn save(&mut self, cx: &mut WindowCx<'_>) {
        // Stores the draft options through the hub and closes the dialog
        let base = self.hub.options();
        let id = self.hub.entries().last().map(|e| e.id);
        // There is a draft only while the dialog is open
        if let Some(draft) = &self.draft {
            let value = self.hub.save_options(draft.to_settings(&base), id);
            cx.intents.push(save_options_intent(value));
        }
        self.finish();
    }
}

impl WindowContent for PinOptionsWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("pin-options-title"));
        // The OS close button is Cancel
        if ctx.input(|i| i.viewport().close_requested()) {
            return self.finish();
        }
        let hub = self.hub.clone();
        let draft = self
            .draft
            .get_or_insert_with(|| OptionsDraft::from_settings(&hub.options()));
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // The window lays out its own paddings on the app background, so the panel adds none
        let page = egui::Frame::new().fill(look.theme.palette().bg_app);
        let action = egui::CentralPanel::default()
            .frame(page)
            .show(ui, |ui| render_options(ui, &look, draft))
            .inner;
        // A pressed button
        if let Some(action) = action {
            self.apply(action, cx);
        }
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.hub.options_open())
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
