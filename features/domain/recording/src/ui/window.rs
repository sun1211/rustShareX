//! The shell's window contents of the recorder: the bar (S-REC-01) and the border with the start-delay digit
//! (S-REC-01a). They read the hub, draw, and hand the user's actions to the recorder.
//!
//! Original: `ScreenRecordForm`, `ScreenRecordingBorderForm`. Ported from: `$TS` recorder bar and border windows.

use super::ffmpeg_options::{OptionsEvent, OptionsState, render_options, settings_key};
use super::ffmpeg_prompt::{
    DownloadPhase, DownloadView, PromptAnswer, PromptView, render_downloader, render_prompt,
};
use super::model::{BarClock, BarInput, BarSettings, build_bar_view, build_border_view};
use super::render::{BarAction, Look, render_bar, render_border};
use super::setup::{SetupState, render_setup};
use crate::commands::RecordingState;
use crate::ffmpeg::state::{FfmpegState, Phase};
use crate::hub::RecorderHub;
use egui::{Context, Pos2, Ui, Vec2, ViewportBuilder, ViewportCommand};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use sx_contracts::origin::Origin;
use sx_contracts::os::Os;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_ffmpeg::FfmpegOptions;
use sx_kernel::{ReadView, Request};
use sx_platform::dialogs::{Dialogs, FileDialogOptions};
use sx_recording_model::options_model::DeviceStatus;
use sx_recording_model::state_machine::RecorderState;
use sx_recording_model::windows::BORDER_WIDTH;
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx, is_close_requested};

/// The recorder bar window.
pub struct RecorderBarWindow {
    hub: Arc<RecorderHub>,
    clock: BarClock,
    settings: BarSettings,
    confirming: bool,
    /// A microphone change the next frame writes into the task settings.
    mic_change: Option<bool>,
}

impl RecorderBarWindow {
    /// A bar over the hub; `settings` follow the default task settings.
    pub fn new(hub: Arc<RecorderHub>, settings: BarSettings) -> Self {
        Self {
            hub,
            clock: BarClock::default(),
            settings,
            confirming: false,
            mic_change: None,
        }
    }

    /// Hands one action to the recorder on its own thread (a stop waits for FFmpeg to finish the file).
    fn apply(&mut self, action: BarAction) {
        // A missing value ends the step here
        let Some(recorder) = self.hub.recorder() else {
            // Nothing more to do on this path
            return;
        };
        let hub = Arc::clone(&self.hub);
        // One arm per case of `action`
        match action {
            BarAction::Stop => {
                std::thread::spawn(move || recorder.stop());
            }
            BarAction::Pause => {
                std::thread::spawn(move || recorder.pause());
            }
            BarAction::Resume => {
                std::thread::spawn(move || recorder.resume());
            }
            BarAction::Restart => {
                std::thread::spawn(move || recorder.restart());
            }
            // The setting of the running recording decides whether the bar asks first
            BarAction::Abort if recorder.asks_before_abort() => self.confirming = true,
            // The user already decided, so the recorder does not ask again
            BarAction::Abort | BarAction::AbortConfirmed => {
                self.confirming = false;
                // A question the recorder thread waits on gets its answer instead
                if hub.snapshot().asking_abort {
                    hub.answer_abort(true);
                } else {
                    std::thread::spawn(move || {
                        recorder.abort(true);
                    });
                }
            }
            BarAction::AskAbort => self.confirming = true,
            BarAction::CancelAbort => {
                self.confirming = false;
                hub.answer_abort(false);
            }
            // The microphone toggle only changes what the next recording captures
            BarAction::SetMicrophone(on) => {
                self.settings.microphone = on;
                self.mic_change = Some(on);
            }
        }
    }
}

impl WindowContent for RecorderBarWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        let snapshot = self.hub.snapshot();
        let now = ctx.input(|i| i.time) * 1000.0;
        self.clock.observe(snapshot.state, now);
        let input = BarInput {
            state: snapshot.state,
            seconds: snapshot.countdown,
            percent: snapshot.percent,
            elapsed_ms: self.clock.elapsed(now),
            confirming: self.confirming || snapshot.asking_abort,
            settings: self.settings,
        };
        let view = build_bar_view(&input);
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // The window has no title bar and no fill of its own: only the pill is drawn
        let actions = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| render_bar(ui, &look, &view))
            .inner;
        // Each button of the frame
        for action in actions {
            self.apply(action);
        }
        // A microphone change is stored so the next recording keeps it
        if let Some(on) = self.mic_change.take() {
            cx.intents
                .push(setting_intent("ScreenRecordMicrophone", json!(on)));
        }
        // The timer needs a frame four times a second while recording
        if let Some(after) = self.clock.repaint_after() {
            ctx.request_repaint_after(after);
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        // The Studio has its own pill
        let studio = view.get::<RecordingState>().is_some_and(|s| s.studio);
        Some(
            !studio
                && !matches!(
                    self.hub.snapshot().state,
                    // The terminal states close the bar like Idle does
                    RecorderState::Idle
                        | RecorderState::Done
                        | RecorderState::Aborted
                        | RecorderState::Failed
                ),
        )
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        // As the old bar: frameless and see-through around the pill
        builder
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(false)
            .with_maximize_button(false)
            .with_minimize_button(false)
    }
}

/// The frame around the recorded region.
pub struct RecorderBorderWindow {
    hub: Arc<RecorderHub>,
    placed: Option<(i64, i64, i64, i64)>,
}

impl RecorderBorderWindow {
    /// A border over the hub.
    pub fn new(hub: Arc<RecorderHub>) -> Self {
        Self { hub, placed: None }
    }

    /// Moves the window around the region (once per change).
    fn place(&mut self, ctx: &Context, rect: (f64, f64, f64, f64)) {
        let scale = ctx.pixels_per_point();
        let key = (rect.0 as i64, rect.1 as i64, rect.2 as i64, rect.3 as i64);
        // Only a moved or resized region needs a command
        if self.placed == Some(key) {
            return;
        }
        self.placed = Some(key);
        let (x, y, width, height) = get_border_bounds(rect, scale);
        // The size first: macOS keeps the lower edge of a window that changes its size, so the place would be lost
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(width, height)));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(x, y)));
    }
}

/// The window just outside `rect`, in points, so that the frame is not in the picture; `rect` is in physical pixels.
fn get_border_bounds(rect: (f64, f64, f64, f64), scale: f32) -> (f32, f32, f32, f32) {
    let points = |pixels: f64| (pixels / f64::from(scale)) as f32;
    let line = BORDER_WIDTH as f32;
    // The line on both sides: size + 2 x line
    (
        points(rect.0) - line,
        points(rect.1) - line,
        points(rect.2) + 2.0 * line,
        points(rect.3) + 2.0 * line,
    )
}

/// Whether a window at `outer` lies just outside `rect`. macOS moves a window that begins under the menu bar down, which would put its
/// frame into the picture. A system that does not tell the place (Wayland) puts the window where it was asked to.
fn is_in_place(outer: Option<egui::Rect>, rect: (f64, f64, f64, f64), scale: f32) -> bool {
    let (x, y, ..) = get_border_bounds(rect, scale);
    outer.is_none_or(|outer| (outer.min - Pos2::new(x, y)).length() < 1.0)
}

/// The dashed frame, unless it would be in the picture.
fn render_frame(ui: &Ui, is_shown: bool) {
    // Nothing is better than a line in the recording
    if is_shown {
        sx_ui_kit::widgets::region_frame(ui.painter(), ui.max_rect());
    }
}

impl WindowContent for RecorderBorderWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        let snapshot = self.hub.snapshot();
        // Where the window really is
        let outer = ctx.input(|input| input.viewport().outer_rect);
        let is_shown = snapshot.region.as_ref().is_some_and(|r| {
            let rect = (r.x, r.y, r.width, r.height);
            is_in_place(outer, rect, ctx.pixels_per_point())
        });
        // The frame follows the region of the recording
        if let Some(r) = snapshot.region {
            self.place(&ctx, (r.x, r.y, r.width, r.height));
        }
        let view = build_border_view(snapshot.state, snapshot.countdown);
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                render_frame(ui, is_shown);
                render_border(ui, &look, &view);
            });
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(!matches!(
            self.hub.snapshot().state,
            // The terminal states close the bar like Idle does
            RecorderState::Idle | RecorderState::Done | RecorderState::Aborted | RecorderState::Failed
        ))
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

/// The intent that writes one capture setting of the default task settings.
fn setting_intent(key: &str, value: Value) -> Intent {
    Intent::Run(Request::new("settings.set", Origin::Ui).params(json!({
        "section": "application",
        "path": format!("DefaultTaskSettings.CaptureSettings.{key}"),
        "value": value,
    })))
}

/// The request for the device catalog every window shares; `fresh` lists again (the Refresh buttons).
fn devices_intent(fresh: bool) -> Intent {
    Intent::Run(Request::new("recording.devices", Origin::Ui).params(json!({ "fresh": fresh })))
}

/// The OS the options window shows hints for.
fn contracts_os() -> Os {
    // One branch per supported system
    if cfg!(target_os = "windows") {
        Os::Windows
    } else if cfg!(target_os = "macos") {
        Os::Macos
    } else {
        Os::Linux
    }
}

/// The setup bar window (S-REC-02): edits a draft, stores it and starts the recording on Record.
pub struct RecorderSetupWindow {
    state: SetupState,
    /// Opens already answered, so one request opens the window once.
    seen_opens: AtomicU32,
    /// The bar was answered; the shell closes the window at its next frame.
    answered: AtomicBool,
    /// The open the draft was loaded for.
    loaded_opens: u32,
    /// The bar asked for the catalog since it opened; a listing that fails is not asked for again every frame.
    asked_devices: bool,
}

impl RecorderSetupWindow {
    /// A bar over the default draft.
    pub fn new() -> Self {
        Self {
            state: SetupState::new(Default::default(), None, false),
            seen_opens: AtomicU32::new(0),
            answered: AtomicBool::new(false),
            loaded_opens: 0,
            asked_devices: false,
        }
    }

    /// Follows the catalog every window shares: shows it, asks for it while nothing was listed, and lists again on Refresh.
    fn follow_devices(&mut self, rec: &RecordingState, intents: &mut Intents) {
        // The catalog of the state replaces what the bar shows (a new open starts without one)
        if self.state.catalog != rec.devices {
            self.state.catalog = rec.devices.clone();
        }
        // Nothing listed and nobody listing: ask once for this open (the command ignores a second ask anyway)
        if rec.devices.is_none() && !rec.listing && !self.asked_devices {
            self.asked_devices = true;
            intents.push(devices_intent(false));
        }
        // The Refresh button of a source panel asks for a fresh listing
        if std::mem::take(&mut self.state.refresh_requested) {
            intents.push(devices_intent(true));
        }
    }

    /// Follows the recording's state: a new open starts from its task settings, and the shared device catalog is shown.
    fn follow_recording(&mut self, view: &ReadView, intents: &mut Intents) {
        // Without the recording state there is nothing to follow
        if let Some(rec) = view.get::<RecordingState>() {
            self.reload_if_reopened(rec);
            self.follow_devices(rec, intents);
        }
    }

    /// Starts the draft over from the recording's task settings when the bar was opened again.
    fn reload_if_reopened(&mut self, rec: &RecordingState) {
        // Only a changed open count reloads the draft; the user's edits survive every other frame
        if rec.setup_opens == self.loaded_opens {
            return;
        }
        self.loaded_opens = rec.setup_opens;
        self.state = SetupState::new(crate::settings::setup_capture(&rec.setup_settings), None, false);
        // The new open asks for the catalog again if there is none
        self.asked_devices = false;
    }
}

impl Default for RecorderSetupWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowContent for RecorderSetupWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // A new open starts from the task settings the recording was asked with
        self.follow_recording(cx.view, cx.intents);
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // The window has no title bar and no fill of its own: the pill and its panels are drawn
        let answer = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| render_setup(ui, &look, &mut self.state))
            .inner;
        // Nothing answered yet
        let Some(answer) = answer else {
            return;
        };
        let c = &answer.capture;
        // The draft is committed either way
        let drafts = [
            ("ScreenRecordMicrophone", json!(c.microphone)),
            ("ScreenRecordSystemAudio", json!(c.system_audio)),
            ("ScreenRecordShowCursor", json!(c.show_cursor)),
            ("ScreenRecordFPS", json!(c.fps)),
            ("ScreenRecordShowTimer", json!(c.show_timer)),
            ("ScreenRecordStartDelayEnabled", json!(c.start_delay_enabled)),
            ("ScreenRecordStartDelay", json!(c.start_delay)),
            ("ScreenRecordFixedDuration", json!(c.fixed_duration)),
            ("ScreenRecordDuration", json!(c.duration)),
        ];
        // Visit each `(key, value) in drafts`
        for (key, value) in drafts {
            cx.intents.push(setting_intent(key, value));
        }
        // Record continues the waiting start, Cancel drops it; both answers close the bar
        let next = if answer.record {
            "recording.setup_record"
        } else {
            "recording.setup_cancel"
        };
        // Both commands take the empty `NoParams` struct, which does not accept a missing (null) params value
        cx.intents
            .push(Intent::Run(Request::new(next, Origin::Ui).params(json!({}))));
        self.answered.store(true, Ordering::SeqCst);
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let opens = view.get::<RecordingState>().map_or(0, |s| s.setup_opens);
        // A new request opens the window once
        if opens > self.seen_opens.swap(opens, Ordering::SeqCst) {
            self.answered.store(false, Ordering::SeqCst);
            // The window opens
            return Some(true);
        }
        // An answered bar closes; otherwise the user decides
        self.answered.swap(false, Ordering::SeqCst).then_some(false)
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        // As the old setup window: frameless, see-through and above the recorded region
        builder
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(false)
    }
}

/// The FFmpeg options window (S-REC-03): every edit is written into the default task settings.
pub struct FfmpegOptionsWindow {
    state: OptionsState,
    /// Opens already answered, so one request opens the window once.
    seen_opens: AtomicU32,
    /// The listing of the catalog the window shows (`RecordingState::device_lists`).
    shown_lists: Option<u32>,
    /// The window asked for the catalog since it started; a listing that fails is not asked for again every frame.
    asked_devices: bool,
    /// The open the options were loaded for; an edit keeps them until the next open.
    loaded_opens: Option<u32>,
    /// The file dialog of Browse…; without one the button does nothing.
    dialogs: Option<Arc<dyn Dialogs>>,
}

impl FfmpegOptionsWindow {
    /// A window over the default options.
    pub fn new() -> Self {
        Self {
            state: OptionsState::new(Default::default(), contracts_os()),
            seen_opens: AtomicU32::new(0),
            shown_lists: None,
            asked_devices: false,
            loaded_opens: None,
            dialogs: None,
        }
    }

    /// A window whose Browse… button asks `dialogs` for the FFmpeg program.
    #[must_use]
    pub fn with_dialogs(mut self, dialogs: Arc<dyn Dialogs>) -> Self {
        self.dialogs = Some(dialogs);
        self
    }

    /// Opens on the saved options (`DefaultTaskSettings.CaptureSettings.FFmpegOptions`) each time the window is opened again.
    fn load_if_reopened(&mut self, view: &ReadView) {
        let opens = view.get::<RecordingState>().map_or(0, |s| s.options_opens);
        // The same open keeps the options the user is editing
        if self.loaded_opens == Some(opens) {
            return;
        }
        self.loaded_opens = Some(opens);
        // Options the settings do not hold (or cannot read) are the defaults
        let saved = view
            .get::<AppConfigView>()
            .and_then(|c| serde_json::from_value::<FfmpegOptions>(c.ffmpeg_options.clone()).ok())
            .unwrap_or_default();
        self.state = OptionsState::new(saved, contracts_os());
        // The new state shows the catalog and the encoders again
        self.shown_lists = None;
    }

    /// Turns one event of the window into what the host does for it: a settings write, a listing, or the file dialog.
    fn answer(&mut self, event: OptionsEvent, intents: &mut Intents) {
        // One arm per case of `event`
        match event {
            OptionsEvent::Set { name, value } => {
                // Only known option names reach the settings
                if let Some(key) = settings_key(&name) {
                    intents.push(setting_intent(&format!("FFmpegOptions.{key}"), value));
                }
            }
            // Reset writes every option, under the keys the settings file uses
            OptionsEvent::Replace(all) => intents.push(setting_intent("FFmpegOptions", file_keys(all))),
            // Refresh lists the devices again
            OptionsEvent::Refresh => {
                self.state.set_status(DeviceStatus::Looking);
                intents.push(devices_intent(true));
            }
            OptionsEvent::Browse => {
                // The picked program becomes the custom path; a cancelled dialog changes nothing
                let picked = self.dialogs.as_deref().and_then(pick_ffmpeg);
                // Branch taken only when the user picked a file
                if let Some(path) = picked {
                    // The path is stored like a typed one
                    for event in self.state.picked_path(&path) {
                        self.answer(event, intents);
                    }
                }
            }
        }
    }

    /// Follows the catalog every window shares: shows the devices and the encoders, asks for them while nothing was listed.
    fn follow_devices(&mut self, rec: &RecordingState, intents: &mut Intents) {
        // A listing the window has not shown yet replaces what it shows
        if self.shown_lists != Some(rec.device_lists) {
            self.shown_lists = Some(rec.device_lists);
            // A catalog may be missing (the listing failed): the status line says so
            match &rec.devices {
                Some(catalog) => self.state.set_catalog(catalog.clone()),
                None if rec.listing => self.state.set_status(DeviceStatus::Looking),
                None => {}
            }
            // The encoders of the FFmpeg that listed
            if let Some(encoders) = &rec.encoders {
                self.state.set_encoders(encoders.clone());
            }
        }
        // Nothing listed and nobody listing: ask once; a failure says so on the status line
        if rec.devices.is_none() && !rec.listing {
            // The first frame asks; a later frame without a catalog means the listing failed
            match self.asked_devices {
                false => {
                    self.asked_devices = true;
                    intents.push(devices_intent(false));
                }
                true => self.state.set_status(DeviceStatus::Failed),
            }
        }
    }
}

impl Default for FfmpegOptionsWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowContent for FfmpegOptionsWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // The window opens on the saved options
        self.load_if_reopened(cx.view);
        // The catalog every window shares: shown here, asked for when nothing was listed
        if let Some(rec) = cx.view.get::<RecordingState>() {
            self.follow_devices(rec, cx.intents);
        }
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // The window lays out its own paddings and footer band, so the panel adds none
        let page = egui::Frame::new().fill(look.theme.palette().bg_app);
        let events = egui::CentralPanel::default()
            .frame(page)
            .show(ui, |ui| render_options(ui, &look, &mut self.state))
            .inner;
        // Each event of the frame becomes a settings write, a listing or the file dialog
        for event in events {
            self.answer(event, cx.intents);
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let opens = view.get::<RecordingState>().map_or(0, |s| s.options_opens);
        // A new request opens the window once; otherwise the user decides
        (opens > self.seen_opens.swap(opens, Ordering::SeqCst)).then_some(true)
    }
}

/// The FFmpeg prompt (S-NEW-06): open while the FFmpeg flow asks.
pub struct FfmpegPromptWindow {
    dialogs: Arc<dyn Dialogs>,
}

impl FfmpegPromptWindow {
    /// A window whose file picker is `dialogs`.
    pub fn new(dialogs: Arc<dyn Dialogs>) -> Self {
        Self { dialogs }
    }

    /// Asks for the FFmpeg file; a cancelled dialog sends nothing, so the prompt asks again.
    fn render_choose(&self, cx: &mut WindowCx<'_>) {
        // A missing value ends the step here
        let Some(path) = self.pick() else {
            // Nothing more to do on this path
            return;
        };
        cx.intents.push(answer_intent("choose", Some(path)));
    }

    /// The FFmpeg file the user picks, or `None` when the dialog was cancelled.
    fn pick(&self) -> Option<String> {
        pick_ffmpeg(self.dialogs.as_ref())
    }
}

/// The FFmpeg downloader (S-COM-09): open while the bytes arrive.
#[derive(Default)]
pub struct FfmpegDownloaderWindow;

impl FfmpegDownloaderWindow {
    /// The downloader window.
    pub fn new() -> Self {
        Self
    }
}

/// The options object with the settings file's own key for each option (`cliPath` becomes `CLIPath`); a name the table does not
/// know stays as it is.
fn file_keys(options: Value) -> Value {
    // Only an object has keys to rename
    let Value::Object(map) = options else {
        // Nothing to rename
        return options;
    };
    Value::Object(
        map.into_iter()
            .map(|(name, value)| (settings_key(&name).map_or(name, str::to_owned), value))
            .collect(),
    )
}

/// Asks `dialogs` for the FFmpeg program; `None` when the dialog was cancelled or failed.
fn pick_ffmpeg(dialogs: &dyn Dialogs) -> Option<String> {
    let options = FileDialogOptions {
        title: "Select FFmpeg".to_owned(),
        directory: None,
        extensions: Vec::new(),
        file_name: None,
    };
    let file = dialogs.open_files(&options).ok()?.into_iter().next()?;
    Some(file.to_string_lossy().into_owned())
}

/// The intent that answers the prompt.
fn answer_intent(choice: &str, path: Option<String>) -> Intent {
    Intent::Run(Request::new("ffmpeg.answer", Origin::Ui).params(json!({ "choice": choice, "path": path })))
}

impl WindowContent for FfmpegDownloaderWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // The indeterminate download panel; its cancel button stops the download job
        let view = DownloadView {
            phase: DownloadPhase::Downloading,
            received: 0,
            total: None,
            file_name: "ffmpeg".to_owned(),
        };
        // The downloader is a dialog window: it fills the viewport itself
        let cancel = render_downloader(ui, &look, &view, 0.0)
            // The OS close button is the cancel button
            || is_close_requested(ui);
        // The cancel button stops the download job; the command takes the empty `NoParams` struct, which does not
        // accept a missing (null) params value
        if cancel {
            cx.intents.push(Intent::Run(
                Request::new("ffmpeg.cancel_download", Origin::Ui).params(json!({})),
            ));
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let phase = view.get::<FfmpegState>().map(|s| s.phase);
        Some(matches!(phase, Some(Phase::Downloading)))
    }
}

impl WindowContent for FfmpegPromptWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let state = cx.view.get::<FfmpegState>().cloned().unwrap_or_default();
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let view = PromptView {
            problem: state.problem_detail.clone().unwrap_or_default(),
            size_mb: state.offer.as_ref().map(|o| o.size_mb),
            licence: state
                .offer
                .as_ref()
                .map(|o| o.license.to_owned())
                .unwrap_or_default(),
        };
        // The prompt is a dialog window: it fills the viewport itself
        let answer = render_prompt(ui, &look, &view)
            // The OS close button is Cancel
            .or_else(|| is_close_requested(ui).then_some(PromptAnswer::Cancel));
        // Each answer is one command; a cancelled file dialog asks again
        match answer {
            Some(PromptAnswer::Download) => cx.intents.push(answer_intent("download", None)),
            Some(PromptAnswer::Choose) => self.render_choose(cx),
            Some(PromptAnswer::Cancel) => cx.intents.push(answer_intent("cancel", None)),
            None => {}
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let phase = view.get::<FfmpegState>().map(|s| s.phase);
        Some(matches!(phase, Some(Phase::Prompting)))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    /// The frame lies 3 points outside the region ($TS `recorderWindows`), so that it is not in the picture.
    /// Covers: [F-RL-REC-01][S-REC-01]
    #[test]
    fn the_frame_lies_outside_the_recorded_region() {
        let (x, y, width, height) = get_border_bounds((100.0, 940.0, 500.0, 300.0), 1.0);
        assert_eq!((x, y, width, height), (97.0, 937.0, 506.0, 306.0));
        // On a screen with two pixels per point the region is half as large in points, the frame is not
        assert_eq!(
            get_border_bounds((100.0, 940.0, 500.0, 300.0), 2.0),
            (47.0, 467.0, 256.0, 156.0)
        );
    }

    /// The frame is drawn only just outside the area: not while the window still has its first place, and not where macOS moved it below the
    /// menu bar. Covers: [F-RL-REC-07]
    #[test]
    fn a_frame_in_the_picture_is_not_drawn() {
        let area = (100.0, 940.0, 500.0, 300.0);
        let at = |x: f32, y: f32| {
            Some(egui::Rect::from_min_size(
                Pos2::new(x, y),
                Vec2::new(506.0, 306.0),
            ))
        };
        assert!(is_in_place(at(97.0, 937.0), area, 1.0));
        assert!(!is_in_place(at(97.0, 1231.0), area, 1.0));
        // An area at the top: asked for -3, moved to 30
        assert!(!is_in_place(at(97.0, 30.0), (100.0, 0.0, 500.0, 300.0), 1.0));
        // The place is not known
        assert!(is_in_place(None, area, 1.0));
    }
}
