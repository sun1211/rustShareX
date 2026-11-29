//! The video trimmer window (S-TOOL-15).
//!
//! Original: `VideoTrimmerForm`. Ported from: `$TS packages/ui-dom/src/tools/video-trimmer/video-trimmer-window.tsx`.
//! The preview and the timeline need decoded frames and come with the player's frame source (see handoff B-39).

use super::host::{PickKind, VideoHost};
use super::{Look, VideoCmd};
use crate::trimmer::{TrimmerState, TrimmerStatus};
use egui::Ui;
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use sx_contracts::message::MessageArg;
use sx_kernel::ReadView;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_tools_data::video::format_trim_time;
use sx_ui_kit::widgets::{
    ButtonVariant, RadioOption, TextFieldSpec, TextKind, button, progress_bar, radio_group, text_field,
};

/// The two time boxes while they are edited.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrimmerUi {
    /// The start box.
    pub start_text: String,
    /// The end box.
    pub end_text: String,
    /// The state texts the boxes were last set from.
    shown: (String, String),
}

impl TrimmerUi {
    /// Takes the kernel's texts into the boxes when they changed there.
    pub fn sync(&mut self, state: &TrimmerState) {
        let now = (state.start_text.clone(), state.end_text.clone());
        // Only a change in the kernel overwrites what the user is typing
        if self.shown != now {
            self.start_text = now.0.clone();
            self.end_text = now.1.clone();
            self.shown = now;
        }
    }
}

/// The status line for a state.
fn status_text(look: &Look<'_>, state: &TrimmerState) -> String {
    // One message per state, as in the original
    match &state.status {
        TrimmerStatus::Idle => String::new(),
        TrimmerStatus::Saving => look.i18n.tr("vt-status-saving"),
        TrimmerStatus::Saved => look.i18n.tr_args(
            "vt-status-saved",
            &[("path", MessageArg::Text(state.output.clone()))],
            None,
        ),
        TrimmerStatus::Cancelled => look.i18n.tr("vt-status-cancelled"),
        TrimmerStatus::NoFfmpeg => look.i18n.tr("vt-status-noffmpeg"),
        TrimmerStatus::Failed { message } => message.clone(),
    }
}

/// The video row: the file and Open.
fn render_open(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &TrimmerState,
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    ui.horizontal(|ui| {
        ui.label(look.i18n.tr("vt-video"));
        let file = ui.label(state.input.clone().unwrap_or_default());
        sx_ui_kit::a11y::annotate(ui.ctx(), &file, "vt-file");
        let open = button(
            ui,
            look.theme,
            "vt-open",
            &look.i18n.tr("vt-open"),
            ButtonVariant::Default,
            false,
            !state.running,
        );
        // A cancelled picker keeps the current video
        if open.clicked()
            && let Some(path) = host.pick(PickKind::Video)
        {
            out.push(VideoCmd::new("video_trimmer.open", json!({ "path": path })));
        }
    });
}

/// The hint before a video is open.
fn render_empty(ui: &mut Ui, look: &Look<'_>) {
    let hint = ui.label(look.i18n.tr("vt-empty"));
    sx_ui_kit::a11y::annotate(ui.ctx(), &hint, "vt-empty");
}

/// One time box; leaving it commits the text.
#[allow(clippy::too_many_arguments)] // one box needs its id, spec bounds and sinks
fn render_time(
    ui: &mut Ui,
    look: &Look<'_>,
    id: &str,
    field: &str,
    buffer: &mut String,
    committed: &str,
    enabled: bool,
    out: &mut Vec<VideoCmd>,
) {
    let spec = TextFieldSpec {
        id,
        label: &look.i18n.tr(id),
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled,
        width: 110.0,
    };
    let response = text_field(ui, look.theme, &spec, buffer);
    // Enter or leaving the box commits a changed text
    if response.lost_focus() && buffer.as_str() != committed {
        out.push(take_time(field, buffer, committed));
    }
}

/// The command of a typed time; the box goes back to the last good value until the kernel answers.
fn take_time(field: &str, buffer: &mut String, committed: &str) -> VideoCmd {
    let command = VideoCmd::new(
        "video_trimmer.set_time",
        json!({ "field": field, "text": buffer.clone() }),
    );
    // Until the kernel answers the box shows the last good value
    *buffer = committed.to_owned();
    command
}

/// The start and end boxes, the length and Reset.
fn render_times(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut TrimmerUi,
    state: &TrimmerState,
    out: &mut Vec<VideoCmd>,
) {
    // Set up the pieces used below
    let locked = !state.opened || state.running;
    ui.horizontal(|ui| {
        ui.label(look.i18n.tr("vt-start-label"));
        render_time(
            ui,
            look,
            "vt-start",
            "start",
            &mut form.start_text,
            &state.start_text,
            !locked,
            out,
        );
        ui.label(look.i18n.tr("vt-end-label"));
        render_time(
            ui,
            look,
            "vt-end",
            "end",
            &mut form.end_text,
            &state.end_text,
            !locked,
            out,
        );
        let length = format_trim_time((state.end - state.start).max(0.0));
        let text = look
            .i18n
            .tr_args("vt-duration", &[("value", MessageArg::Text(length))], None);
        let label = ui.label(text);
        sx_ui_kit::a11y::annotate(ui.ctx(), &label, "vt-duration");
        let reset = button(
            ui,
            look.theme,
            "vt-reset",
            &look.i18n.tr("vt-reset"),
            ButtonVariant::Default,
            false,
            !locked,
        );
        // Reset selects the whole clip again
        if reset.clicked() {
            out.push(VideoCmd::new(
                "video_trimmer.select",
                json!({ "start": 0.0, "end": state.duration }),
            ));
        }
    });
}

/// The progress bar of a running cut and the status line.
fn render_status(ui: &mut Ui, look: &Look<'_>, state: &TrimmerState) {
    // The bar shows only while a cut runs
    if state.running {
        progress_bar(
            ui,
            look.theme,
            "vt-progress",
            Some((state.percent / 100.0) as f32),
            300.0,
        );
    }
    let label = ui.label(status_text(look, state));
    sx_ui_kit::a11y::annotate(ui.ctx(), &label, "vt-status");
}

/// The Lossless / Re-encode choice and its hint.
fn render_mode(ui: &mut Ui, look: &Look<'_>, state: &TrimmerState, out: &mut Vec<VideoCmd>) {
    let enabled = !state.running;
    let options = [
        RadioOption {
            id: "vt-lossless",
            label: &look.i18n.tr("vt-lossless"),
            enabled,
        },
        RadioOption {
            id: "vt-reencode",
            label: &look.i18n.tr("vt-reencode"),
            enabled,
        },
    ];
    let mut selected = usize::from(state.precise);
    let changed = radio_group(
        ui,
        look.theme,
        "vt-mode",
        &look.i18n.tr("vt-mode"),
        &options,
        &mut selected,
    );
    // A new choice goes to the kernel
    if changed {
        out.push(VideoCmd::new(
            "video_trimmer.set_precise",
            json!({ "precise": selected == 1 }),
        ));
    }
}

/// The hint under the mode choice.
fn render_hint(ui: &mut Ui, look: &Look<'_>, state: &TrimmerState) {
    // Branch on the current state
    // Set up the pieces used below
    let key = if state.precise {
        "vt-hint-reencode"
    } else {
        "vt-hint-lossless"
    };
    let hint = ui.label(look.i18n.tr(key));
    sx_ui_kit::a11y::annotate(ui.ctx(), &hint, "vt-mode-hint");
}

/// Save (asks for the file first) or Cancel while a cut runs.
fn render_save(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &TrimmerState,
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    // While cutting the button stops the cut
    if state.running {
        render_cancel(ui, look, out);
    } else {
        render_start(ui, look, state, host, out);
    }
}

/// Stop, which ends the running cut.
fn render_cancel(ui: &mut Ui, look: &Look<'_>, out: &mut Vec<VideoCmd>) {
    let stop = button(
        ui,
        look.theme,
        "vt-cancel",
        &look.i18n.tr("vt-cancel"),
        ButtonVariant::Default,
        false,
        true,
    );
    // Stop asks the kernel to end the run
    if stop.clicked() {
        out.push(VideoCmd::new("video_trimmer.cancel", json!({})));
    }
}

/// Save: asks for the file, then starts the cut.
fn render_start(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &TrimmerState,
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    let save = button(
        ui,
        look.theme,
        "vt-save",
        &look.i18n.tr("vt-save"),
        ButtonVariant::Default,
        false,
        state.opened,
    );
    // A cancelled picker cancels the export
    if save.clicked()
        && let Some(path) = host.pick(PickKind::SaveVideo)
    {
        out.extend(get_start_commands(&path));
    }
}

/// The commands that set the output and start the cut.
fn get_start_commands(path: &str) -> Vec<VideoCmd> {
    vec![
        VideoCmd::new("video_trimmer.set_output", json!({ "path": path })),
        VideoCmd::new("video_trimmer.start", json!({})),
    ]
}

/// Show output folder; on only after a saved cut.
fn render_folder(ui: &mut Ui, look: &Look<'_>, state: &TrimmerState, host: &dyn VideoHost) {
    let saved = state.status == TrimmerStatus::Saved;
    let show = button(
        ui,
        look.theme,
        "vt-show-folder",
        &look.i18n.tr("vt-show-folder"),
        ButtonVariant::Default,
        false,
        saved,
    );
    // The saved file's folder opens
    if show.clicked() {
        host.reveal(&state.output);
    }
}

/// The whole window; returns the commands the user asked for.
pub fn render_window(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut TrimmerUi,
    state: &TrimmerState,
    host: &dyn VideoHost,
) -> Vec<VideoCmd> {
    // Set up the pieces used below
    let mut out = Vec::new();
    form.sync(state);
    ui.vertical(|ui| {
        render_open(ui, look, state, host, &mut out);
        // Without a video the window invites opening one
        if !state.opened {
            render_empty(ui, look);
        }
        render_times(ui, look, form, state, &mut out);
        render_status(ui, look, state);
        ui.horizontal(|ui| {
            render_mode(ui, look, state, &mut out);
            render_save(ui, look, state, host, &mut out);
            render_folder(ui, look, state, host);
        });
        render_hint(ui, look, state);
    });
    out
}

/// The shell content of the trimmer window.
pub struct VideoTrimmerWindow {
    host: Arc<dyn VideoHost>,
    form: TrimmerUi,
    seen_opens: AtomicU64,
}

impl VideoTrimmerWindow {
    /// A window over the host.
    pub fn new(host: Arc<dyn VideoHost>) -> Self {
        Self {
            host,
            form: TrimmerUi::default(),
            seen_opens: AtomicU64::new(0),
        }
    }
}

impl WindowContent for VideoTrimmerWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let state = cx.view.get::<TrimmerState>().cloned().unwrap_or_default();
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let host = Arc::clone(&self.host);
        let commands = egui::CentralPanel::default()
            .show(ui, |ui| render_window(ui, &look, &mut self.form, &state, &*host))
            .inner;
        // Progress arrives from the kernel while a cut runs
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(200));
        // Handle each item in turn
        for command in commands {
            cx.intents.push(Intent::Run(
                sx_kernel::Request::new(command.id, sx_contracts::origin::Origin::Ui).params(command.params),
            ));
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let opens = view.get::<TrimmerState>().map_or(0, |s| s.window_opens);
        // The job's request opens the window once; otherwise the user decides
        if opens > self.seen_opens.swap(opens, Ordering::SeqCst) {
            Some(true)
        } else {
            None
        }
    }
}
