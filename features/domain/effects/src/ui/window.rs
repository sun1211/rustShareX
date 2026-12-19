//! The image effects screen as the shell's window content: loads the presets, renders the preview after a short
//! pause, draws, and turns what the session asks for into intents.

use super::model::build_view;
use super::render::{Draw, get_window_title, show_effects};
use crate::feature::EffectsWindowState;
use crate::host::EffectsHost;
use crate::session::{Action, EffectsSession, Outgoing};
use crate::store::{presets_from_settings, presets_to_settings};
use egui::{ColorImage, TextureHandle, TextureOptions, Ui};
use serde_json::json;
use std::cell::Cell;
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_kernel::{ReadView, Request};
use sx_shell::ViewportKind;
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx};

/// Reads the stored presets and the selected index from the settings.
pub type PresetLoader = Arc<dyn Fn(&ReadView) -> (Option<serde_json::Value>, Option<i64>)>;

/// Seconds the preview waits after the last change before it renders again.
const DEBOUNCE_SECS: f64 = 0.1;

/// What the preview does this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// A change arrived: start the pause again.
    Restart,
    /// The pause is over (or nothing was rendered yet): render.
    Render,
    /// A pause is running: come back when it ends.
    Wait,
    /// Nothing to do.
    Idle,
}

/// What `get_step` decides from.
struct StepInput {
    dirty: bool,
    changed_at: Option<f64>,
    now: f64,
    rendered: bool,
}

/// The step of this frame.
fn get_step(input: &StepInput) -> Step {
    // A change restarts the pause
    if input.dirty {
        return Step::Restart;
    }
    // The pause is over once the changes were quiet for the debounce time
    let settled = input.changed_at.is_some_and(|at| input.now - at >= DEBOUNCE_SECS);
    // The first frame renders at once, a later one only after the pause
    if settled || !input.rendered {
        return Step::Render;
    }
    // A running pause is waited out, otherwise there is nothing to do
    if input.changed_at.is_some() {
        return Step::Wait;
    }
    Step::Idle
}

/// The window content registered for `ViewportKind::ImageEffects`.
pub struct EffectsWindow {
    host: Arc<dyn EffectsHost>,
    loader: PresetLoader,
    session: Option<EffectsSession>,
    texture: Option<TextureHandle>,
    texture_version: u64,
    seen_opens: Cell<u64>,
    changed_at: Option<f64>,
}

impl EffectsWindow {
    /// A window whose presets come from `loader` and whose side effects go through `host`.
    #[must_use]
    pub fn new(host: Arc<dyn EffectsHost>, loader: PresetLoader) -> Self {
        Self {
            host,
            loader,
            session: None,
            texture: None,
            texture_version: 0,
            seen_opens: Cell::new(0),
            changed_at: None,
        }
    }

    /// The session (tests).
    pub fn session_mut(&mut self) -> Option<&mut EffectsSession> {
        self.session.as_mut()
    }

    /// Builds the session on the first frame and again after each open request.
    fn ensure_session(&mut self, view: &ReadView) {
        let opens = view.get::<EffectsWindowState>().map_or(0, |s| s.window_opens);
        // Nothing new was requested and a session exists: keep it
        if self.session.is_some() && opens == self.seen_opens.get() {
            return;
        }
        self.seen_opens.set(opens);
        let (list, selected) = (self.loader)(view);
        let presets = presets_from_settings(list.as_ref(), selected);
        // A file makes this a tool on that picture, otherwise the window manages presets
        let file = view.get::<EffectsWindowState>().and_then(|s| s.file.clone());
        let source = file.as_deref().and_then(|path| self.host.load_image(path));
        let tool_mode = source.is_some();
        self.session = Some(EffectsSession::new(&presets, source, tool_mode));
        self.texture = None;
        self.texture_version = 0;
    }

    /// Renders once the changes have settled and uploads the new picture.
    fn update_preview(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        // Without a value there is nothing to do
        let Some(session) = self.session.as_ref() else {
            // No session yet: nothing to preview
            return;
        };
        let step = get_step(&StepInput {
            dirty: session.dirty,
            changed_at: self.changed_at,
            now,
            rendered: session.preview.version > 0 || session.preview.error.is_some(),
        });
        // One reaction per step
        match step {
            Step::Restart => self.restart(ctx, now),
            Step::Render => self.render_now(),
            Step::Wait => ctx.request_repaint_after(Duration::from_secs_f64(DEBOUNCE_SECS)),
            Step::Idle => {}
        }
        self.upload(ctx);
    }

    /// Starts the pause after a change.
    fn restart(&mut self, ctx: &egui::Context, now: f64) {
        self.changed_at = Some(now);
        // The change is now waiting for its render
        if let Some(session) = self.session.as_mut() {
            session.dirty = false;
        }
        ctx.request_repaint_after(Duration::from_secs_f64(DEBOUNCE_SECS));
    }

    /// Renders the preview now.
    fn render_now(&mut self) {
        self.changed_at = None;
        // Without a session there is nothing to render
        if let Some(session) = self.session.as_mut() {
            session.refresh();
        }
    }

    /// Uploads the preview picture when a new render finished.
    fn upload(&mut self, ctx: &egui::Context) {
        // Without a value there is nothing to do
        let Some(session) = self.session.as_ref() else {
            // Leave early: nothing more to do here
            return;
        };
        // Same render as the texture: nothing to do
        if self.texture.is_some() && session.preview.version == self.texture_version {
            return;
        }
        // Without a value there is nothing to do
        let Some(image) = &session.preview.image else {
            // Leave early: nothing more to do here
            return;
        };
        let size = [image.width() as usize, image.height() as usize];
        let color = ColorImage::from_rgba_unmultiplied(size, image.data());
        self.texture = Some(ctx.load_texture("image-effects-preview", color, TextureOptions::LINEAR));
        self.texture_version = session.preview.version;
    }

    /// Turns what the session queued into intents.
    fn send(session: &mut EffectsSession, view: &ReadView, intents: &mut Intents) {
        for out in session.take_outgoing() {
            // One intent per request
            match out {
                Outgoing::SavePresets(state) => push_presets(&state, intents),
                Outgoing::StartFile(path) => intents.push(Intent::Run(image_task_request(&path, view))),
                Outgoing::Close => intents.push(Intent::CloseViewport(ViewportKind::ImageEffects)),
            }
        }
    }

    /// The window shortcuts pressed this frame: (F5, Delete); Delete is left to a focused text field.
    fn shortcuts(ctx: &egui::Context) -> (bool, bool) {
        let typing = ctx.egui_wants_keyboard_input();
        ctx.input(|i| {
            (
                i.key_pressed(egui::Key::F5),
                !typing && i.key_pressed(egui::Key::Delete),
            )
        })
    }

    /// Files dropped on the window are `.sxie` packages to import.
    fn dropped(ctx: &egui::Context) -> Vec<String> {
        ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_string_lossy().into_owned())
                .collect()
        })
    }
}

/// The request that runs the staged picture as an image task with the default task settings, so the whole after-capture job
/// of `DefaultTaskSettings` (save, copy, upload...) runs on it like on a capture.
///
/// Original: `TaskHelpers.UploadImage` calls `UploadManager.RunImageTask(image, taskSettings)`. Ported from: `$TS`
/// `apps/desktop/src/main/index.ts` (`runTask: runImageTask({ image, taskSettings: <DefaultTaskSettings> })`).
fn image_task_request(path: &str, view: &ReadView) -> Request {
    // The after-capture job as the document spells it (flag names or a mask); `Null` before the settings load, which
    // leaves the pipeline's own flags in charge
    let after_capture = view
        .get::<AppConfigView>()
        .and_then(|config| {
            config
                .menu_settings
                .pointer("/DefaultTaskSettings/AfterCaptureJob")
                .cloned()
        })
        .unwrap_or(serde_json::Value::Null);
    // `tasks.job_file` runs a picture file through the image pipeline (not as a plain file upload) when its task settings
    // switch `ProcessImagesDuringFileUpload` on, with the `AfterCaptureJob` of those settings as the run's flags
    Request::new("tasks.job_file", Origin::Ui).params(json!({
        "file": path,
        "taskSettings": {
            "AfterCaptureJob": after_capture,
            "AdvancedSettings": { "ProcessImagesDuringFileUpload": true },
        },
    }))
}

/// Stores the presets and the selection in the settings.
fn push_presets(state: &sx_effects::PresetsState, intents: &mut Intents) {
    let (list, selected) = presets_to_settings(state);
    // Visit each item in turn
    for (path, value) in [
        // The presets belong to the default task settings' image group
        ("DefaultTaskSettings.ImageSettings.ImageEffectPresets", list),
        (
            "DefaultTaskSettings.ImageSettings.SelectedImageEffectPreset",
            json!(selected),
        ),
    ] {
        intents
            .push(Intent::Run(Request::new("settings.set", Origin::Ui).params(
                json!({ "section": "application", "path": path, "value": value }),
            )));
    }
}

impl WindowContent for EffectsWindow {
    /// The preview texture goes; the next frame uploads the session's preview again (the version check sees no texture).
    fn on_release(&mut self, _ctx: &egui::Context) {
        self.texture = None;
        self.texture_version = 0;
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // Steps of `show`, in order:
        self.ensure_session(cx.view);
        let paths = Self::dropped(ui.ctx());
        // Without a value there is nothing to do
        let Some(session) = self.session.as_mut() else {
            // Leave early: nothing more to do here
            return;
        };
        // Each dropped package becomes a preset
        for path in paths {
            session.apply(Action::Import(path), self.host.as_ref());
        }
        // F5 renders the preview again at once; Delete removes the selected effect unless a text field is being edited
        let (refresh, delete) = Self::shortcuts(ui.ctx());
        // F5: a fresh render of the preview
        if refresh {
            session.refresh();
        }
        // Delete outside a text field: the selected effect goes
        if delete {
            session.apply(Action::EffectRemove, self.host.as_ref());
        }
        self.update_preview(ui.ctx());
        // Without a value there is nothing to do
        let Some(session) = self.session.as_mut() else {
            // Leave early: nothing more to do here
            return;
        };
        let view = build_view(session);
        send_title(ui.ctx(), get_window_title(cx.i18n, &view));
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
            view: &view,
            texture: self.texture.as_ref(),
        };
        let frame = show_effects(ui, &draw);
        // Visit each item in turn
        for action in frame.actions {
            session.apply(action, self.host.as_ref());
        }
        Self::send(session, cx.view, cx.intents);
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let opens = view.get::<EffectsWindowState>().map_or(0, |s| s.window_opens);
        // A new open request that this window has not shown yet
        (opens > self.seen_opens.get()).then_some(true)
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
    ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
}
