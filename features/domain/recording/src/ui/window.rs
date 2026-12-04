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
use egui::{Color32, Context, Pos2, Stroke, StrokeKind, Ui, Vec2, ViewportBuilder, ViewportCommand};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use sx_contracts::origin::Origin;
use sx_contracts::os::Os;
use sx_kernel::{ReadView, Request};
use sx_platform::dialogs::{Dialogs, FileDialogOptions};
use sx_recording_model::state_machine::RecorderState;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};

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
        let actions = egui::CentralPanel::default()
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

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(!matches!(
            self.hub.snapshot().state,
            // The terminal states close the bar like Idle does
            RecorderState::Idle | RecorderState::Done | RecorderState::Aborted | RecorderState::Failed
        ))
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        builder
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
        // The region is in physical pixels, the window in points
        let pos = Pos2::new(
            (rect.0 / f64::from(scale)) as f32,
            (rect.1 / f64::from(scale)) as f32,
        );
        let size = Vec2::new(
            (rect.2 / f64::from(scale)) as f32,
            (rect.3 / f64::from(scale)) as f32,
        );
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
    }
}

impl WindowContent for RecorderBorderWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        let snapshot = self.hub.snapshot();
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
                ui.painter().rect_stroke(
                    ui.max_rect().shrink(1.0),
                    0.0,
                    Stroke::new(2.0, Color32::from_rgb(0xff, 0x4d, 0x4d)),
                    StrokeKind::Inside,
                );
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
}

impl RecorderSetupWindow {
    /// A bar over the default draft.
    pub fn new() -> Self {
        Self {
            state: SetupState::new(Default::default(), None, false),
            seen_opens: AtomicU32::new(0),
            answered: AtomicBool::new(false),
            loaded_opens: 0,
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
        if let Some(rec) = cx.view.get::<RecordingState>() {
            self.reload_if_reopened(rec);
        }
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let answer = egui::CentralPanel::default()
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
}

/// The FFmpeg options window (S-REC-03): every edit is written into the default task settings.
pub struct FfmpegOptionsWindow {
    state: OptionsState,
    /// Opens already answered, so one request opens the window once.
    seen_opens: AtomicU32,
}

impl FfmpegOptionsWindow {
    /// A window over the default options.
    pub fn new() -> Self {
        Self {
            state: OptionsState::new(Default::default(), contracts_os()),
            seen_opens: AtomicU32::new(0),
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
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let events = egui::CentralPanel::default()
            .show(ui, |ui| render_options(ui, &look, &mut self.state))
            .inner;
        // Each event of the frame becomes one settings write
        for event in events {
            // One arm per case of `event`
            match event {
                OptionsEvent::Set { name, value } => {
                    // Only known option names reach the settings
                    if let Some(key) = settings_key(&name) {
                        cx.intents
                            .push(setting_intent(&format!("FFmpegOptions.{key}"), value));
                    }
                }
                OptionsEvent::Replace(all) => cx.intents.push(setting_intent("FFmpegOptions", all)),
                // The device list and the file picker are answered by the host that owns them
                OptionsEvent::Refresh | OptionsEvent::Browse => {}
            }
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let opens = view.get::<RecordingState>().map_or(0, |s| s.options_opens);
        // A new request opens the window once; otherwise the user decides
        (opens > self.seen_opens.swap(opens, Ordering::SeqCst)).then_some(true)
    }
}

/// The FFmpeg prompt and downloader (S-COM-09): open while the FFmpeg flow asks or downloads.
pub struct FfmpegDownloaderWindow {
    dialogs: Arc<dyn Dialogs>,
}

impl FfmpegDownloaderWindow {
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
        let options = FileDialogOptions {
            title: "Select FFmpeg".to_owned(),
            directory: None,
            extensions: Vec::new(),
            file_name: None,
        };
        let file = self.dialogs.open_files(&options).ok()?.into_iter().next()?;
        Some(file.to_string_lossy().into_owned())
    }
}

/// The intent that answers the prompt.
fn answer_intent(choice: &str, path: Option<String>) -> Intent {
    Intent::Run(Request::new("ffmpeg.answer", Origin::Ui).params(json!({ "choice": choice, "path": path })))
}

impl FfmpegDownloaderWindow {
    /// The indeterminate download panel; its cancel button stops the download job.
    fn render_download(&self, ui: &mut Ui, cx: &mut WindowCx<'_>, look: &Look<'_>) {
        let view = DownloadView {
            phase: DownloadPhase::Downloading,
            received: 0,
            total: None,
            file_name: "ffmpeg".to_owned(),
        };
        let cancel = egui::CentralPanel::default()
            .show(ui, |ui| render_downloader(ui, look, &view, 0.0))
            .inner;
        // The cancel button stops the download job; the command takes the empty `NoParams` struct, which does not
        // accept a missing (null) params value
        if cancel {
            cx.intents.push(Intent::Run(
                Request::new("ffmpeg.cancel_download", Origin::Ui).params(json!({})),
            ));
        }
    }
}

impl WindowContent for FfmpegDownloaderWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let state = cx.view.get::<FfmpegState>().cloned().unwrap_or_default();
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // The prompt while the user decides, the downloader while bytes arrive
        if state.phase == Phase::Downloading {
            return self.render_download(ui, cx, &look);
        }
        let view = PromptView {
            problem: state.problem_detail.clone().unwrap_or_default(),
            size_mb: state.offer.as_ref().map(|o| o.size_mb),
            licence: state
                .offer
                .as_ref()
                .map(|o| o.license.to_owned())
                .unwrap_or_default(),
        };
        let answer = egui::CentralPanel::default()
            .show(ui, |ui| render_prompt(ui, &look, &view))
            .inner;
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
        Some(matches!(phase, Some(Phase::Prompting | Phase::Downloading)))
    }
}
