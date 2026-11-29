//! The animated GIF trimmer window (S-TOOL-19).
//!
//! Original: `AnimatedGifTrimmerForm`. Ported from: `$TS packages/ui-dom/src/tools/gif-trimmer/gif-trimmer-window.tsx`.
//! The current frame's picture is not drawn (see handoff B-39); the frame counter, times and cut work.

use super::host::{PickKind, VideoHost};
use super::{Look, VideoCmd};
use crate::gif::{GifState, TrimStatusView};
use egui::Ui;
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use sx_contracts::message::MessageArg;
use sx_kernel::ReadView;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_tools_data::video::{format_trim_time, parse_trim_time};
use sx_ui_kit::widgets::{
    ButtonVariant, RadioOption, SliderSpec, TextFieldSpec, TextKind, button, progress_bar, radio_group,
    slider, text_field,
};

/// The window's own data: the shown frame, the playback clock and the time boxes while they are edited.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GifTrimUi {
    /// The shown frame (0-based).
    pub frame: usize,
    /// The frames play.
    pub playing: bool,
    /// Seconds since the last frame change.
    clock: f64,
    /// The start box.
    pub start_text: String,
    /// The end box.
    pub end_text: String,
    /// The selection the boxes were last set from.
    shown: (usize, usize, usize),
}

/// The start and end of a selection in seconds.
fn selection_times(state: &GifState) -> (f64, f64) {
    let at = |i: usize| state.starts.get(i).map_or(0.0, |cs| f64::from(*cs) / 100.0);
    (at(state.first), at(state.end_exclusive))
}

impl GifTrimUi {
    /// Takes the kernel's selection into the boxes when it changed there, and keeps the frame in range.
    pub fn sync(&mut self, state: &GifState) {
        let now = (state.first, state.end_exclusive, state.frame_count);
        // Only a change in the kernel overwrites what the user is typing
        if self.shown != now {
            let (start, end) = selection_times(state);
            self.start_text = format_trim_time(start);
            self.end_text = format_trim_time(end);
            self.shown = now;
        }
        self.frame = self.frame.min(state.frame_count.saturating_sub(1));
    }
}

/// The status line for a state.
fn status_text(look: &Look<'_>, state: &GifState) -> String {
    // One message per state
    match &state.trim_status {
        TrimStatusView::Idle => String::new(),
        TrimStatusView::Saving => look.i18n.tr("gt-status-saving"),
        TrimStatusView::Saved => look.i18n.tr_args(
            "gt-status-saved",
            &[("path", MessageArg::Text(state.trim_output.clone()))],
            None,
        ),
        TrimStatusView::Cancelled => look.i18n.tr("gt-status-cancelled"),
        TrimStatusView::Failed { message } => message.clone(),
    }
}

/// A button.
fn render_tool(ui: &mut Ui, look: &Look<'_>, id: &str, label_key: &str, enabled: bool) -> bool {
    button(
        ui,
        look.theme,
        id,
        &look.i18n.tr(label_key),
        ButtonVariant::Toolbar,
        false,
        enabled,
    )
    .clicked()
}

/// The GIF row: the file and Open.
fn render_open(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &GifState,
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    ui.horizontal(|ui| {
        ui.label(look.i18n.tr("gt-gif"));
        let file = ui.label(state.source.clone().unwrap_or_default());
        sx_ui_kit::a11y::annotate(ui.ctx(), &file, "gt-file");
        // A cancelled picker keeps the current GIF
        if render_tool(ui, look, "gt-open", "gt-open", !state.trimming)
            && let Some(path) = host.pick(PickKind::Gif)
        {
            out.push(VideoCmd::new("gif_tools.open", json!({ "path": path })));
        }
    });
}

/// The picture area: the invitation, an error, or the frame's box.
fn render_picture(ui: &mut Ui, look: &Look<'_>, state: &GifState) {
    // An open GIF has a picture box
    if state.opened {
        render_frame_box(ui);
    } else {
        render_unopened(ui, look, state);
    }
}

/// The box of the shown frame.
fn render_frame_box(ui: &mut Ui) {
    let picture = ui.label("");
    sx_ui_kit::a11y::annotate(ui.ctx(), &picture, "gt-picture");
}

/// The why of a refused file.
fn render_refusal(ui: &mut Ui, message: &str) {
    let error = ui.label(message.to_owned());
    sx_ui_kit::a11y::annotate(ui.ctx(), &error, "gt-error");
}

/// The invitation, with the reason when a file was refused.
fn render_unopened(ui: &mut Ui, look: &Look<'_>, state: &GifState) {
    // A refused file shows why
    if let TrimStatusView::Failed { message } = &state.trim_status {
        render_refusal(ui, message);
    }
    let hint = ui.label(look.i18n.tr("gt-empty"));
    sx_ui_kit::a11y::annotate(ui.ctx(), &hint, "gt-empty");
}

/// Previous, Play, Next, the counter and the frame bar.
fn render_transport(ui: &mut Ui, look: &Look<'_>, form: &mut GifTrimUi, state: &GifState) {
    let locked = !state.opened || state.trimming;
    let can_prev = !locked && form.frame > 0;
    let can_next = !locked && form.frame + 1 < state.frame_count;
    ui.horizontal(|ui| {
        // One frame back, kept inside the GIF
        if render_tool(ui, look, "gt-prev", "gt-prev", can_prev) {
            form.frame -= 1;
        }
        // Branch on the current state
        let play_key = if form.playing { "gt-pause" } else { "gt-play-label" };
        // Play or pause the preview
        if render_tool(ui, look, "gt-play", play_key, !locked) {
            form.playing = !form.playing;
        }
        // One frame forward, kept inside the GIF
        if render_tool(ui, look, "gt-next", "gt-next", can_next) {
            form.frame += 1;
        }
        let text = look.i18n.tr_args(
            "gt-frame",
            &[
                ("n", MessageArg::Text((form.frame + 1).to_string())),
                ("total", MessageArg::Text(state.frame_count.to_string())),
            ],
            None,
        );
        let label = ui.label(text);
        sx_ui_kit::a11y::annotate(ui.ctx(), &label, "gt-frame");
        let spec = SliderSpec {
            id: "gt-seek",
            label: &look.i18n.tr("gt-seek"),
            min: 0.0,
            max: state.frame_count.saturating_sub(1) as f64,
            step: 1.0,
            suffix: "",
            show_value: false,
            enabled: !locked,
            width: 220.0,
        };
        let mut value = form.frame as f64;
        slider(ui, look.theme, &spec, &mut value);
        form.frame = value.round() as usize;
    });
}

/// One time box.
fn render_time(ui: &mut Ui, look: &Look<'_>, id: &str, buffer: &mut String, enabled: bool) -> bool {
    let spec = TextFieldSpec {
        id,
        label: &look.i18n.tr(id),
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled,
        width: 110.0,
    };
    text_field(ui, look.theme, &spec, buffer).lost_focus()
}

/// The start and end boxes, the marks, the length and Reset.
fn render_times(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut GifTrimUi,
    state: &GifState,
    out: &mut Vec<VideoCmd>,
) {
    let enabled = state.opened && !state.trimming;
    ui.horizontal(|ui| {
        ui.label(look.i18n.tr("gt-start-label"));
        let start_done = render_time(ui, look, "gt-start", &mut form.start_text, enabled);
        // Mark the start at the shown frame
        if render_tool(ui, look, "gt-set-start", "gt-set-start", enabled) {
            out.push(VideoCmd::new(
                "gif_tools.select_frames",
                json!({ "first": form.frame }),
            ));
        }
        ui.label(look.i18n.tr("gt-end-label"));
        let end_done = render_time(ui, look, "gt-end", &mut form.end_text, enabled);
        // Mark the end at the shown frame (inclusive)
        if render_tool(ui, look, "gt-set-end", "gt-set-end", enabled) {
            out.push(VideoCmd::new(
                "gif_tools.select_frames",
                json!({ "last": form.frame }),
            ));
        }
        // Leaving a box commits both times; unreadable text returns to the last good selection
        if start_done || end_done {
            commit_times(form, state, out);
        }
        let (start, end) = selection_times(state);
        let length = format_trim_time((end - start).max(0.0));
        let text = look
            .i18n
            .tr_args("gt-duration", &[("value", MessageArg::Text(length))], None);
        let label = ui.label(text);
        sx_ui_kit::a11y::annotate(ui.ctx(), &label, "gt-duration");
        // Reset selects every frame again
        if render_tool(ui, look, "gt-reset", "gt-reset", enabled) {
            out.push(reset_command(state));
        }
    });
}

/// The command that selects every frame again.
fn reset_command(state: &GifState) -> VideoCmd {
    let last = state.frame_count.saturating_sub(1);
    VideoCmd::new("gif_tools.select_frames", json!({ "first": 0, "last": last }))
}

/// Sends typed times when both boxes read as times, else puts the last good ones back.
fn commit_times(form: &mut GifTrimUi, state: &GifState, out: &mut Vec<VideoCmd>) {
    let (start, end) = selection_times(state);
    // Both boxes must hold a time
    match (parse_trim_time(&form.start_text), parse_trim_time(&form.end_text)) {
        (Some(s), Some(e)) => out.push(VideoCmd::new(
            "gif_tools.select_times",
            json!({ "start": s, "end": e }),
        )),
        _ => {
            form.start_text = format_trim_time(start);
            form.end_text = format_trim_time(end);
        }
    }
}

/// The progress bar and the status line.
fn render_status(ui: &mut Ui, look: &Look<'_>, state: &GifState) {
    // The bar shows only while a cut runs
    if state.trimming {
        progress_bar(
            ui,
            look.theme,
            "gt-progress",
            Some((state.percent / 100.0) as f32),
            300.0,
        );
    }
    let label = ui.label(status_text(look, state));
    sx_ui_kit::a11y::annotate(ui.ctx(), &label, "gt-status");
}

/// The Lossless / Re-encode choice.
fn render_mode(ui: &mut Ui, look: &Look<'_>, state: &GifState, out: &mut Vec<VideoCmd>) {
    let enabled = !state.trimming;
    let options = [
        RadioOption {
            id: "gt-lossless",
            label: &look.i18n.tr("gt-lossless"),
            enabled,
        },
        RadioOption {
            id: "gt-reencode",
            label: &look.i18n.tr("gt-reencode"),
            enabled,
        },
    ];
    let mut selected = usize::from(state.reencode);
    // A new choice goes to the kernel
    if radio_group(
        ui,
        look.theme,
        "gt-mode",
        &look.i18n.tr("gt-mode"),
        &options,
        &mut selected,
    ) {
        out.push(VideoCmd::new(
            "gif_tools.set_reencode",
            json!({ "reencode": selected == 1 }),
        ));
    }
}

/// Save (asks for the file first) or Cancel, and Show output folder.
fn render_save(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &GifState,
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    // While cutting the button stops the cut
    if state.trimming {
        render_stop(ui, look, out);
    } else {
        render_export(ui, look, state, host, out);
    }
    let saved = state.trim_status == TrimStatusView::Saved;
    // The saved file's folder opens
    if render_tool(ui, look, "gt-show-folder", "gt-show-folder", saved) {
        host.reveal(&state.trim_output);
    }
}

/// Stop, which ends the running cut.
fn render_stop(ui: &mut Ui, look: &Look<'_>, out: &mut Vec<VideoCmd>) {
    // Stop asks the kernel to end the run
    if render_tool(ui, look, "gt-cancel", "gt-cancel", true) {
        out.push(VideoCmd::new("gif_tools.cancel_trim", json!({})));
    }
}

/// Save: asks for the file, then starts the export; a cancelled picker cancels it.
fn render_export(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &GifState,
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    // A cancelled picker cancels the export
    if render_tool(ui, look, "gt-save", "gt-save", state.opened)
        && let Some(path) = host.pick(PickKind::SaveGif)
    {
        out.extend(get_export_commands(&path));
    }
}

/// The commands that set the output and start the export.
fn get_export_commands(path: &str) -> Vec<VideoCmd> {
    vec![
        VideoCmd::new("gif_tools.set_trim_output", json!({ "path": path })),
        VideoCmd::new("gif_tools.trim", json!({})),
    ]
}

/// Keeps repainting while the preview plays.
fn request_repaint_while(ui: &Ui, form: &GifTrimUi) {
    // Only a playing preview needs the next frame
    if form.playing {
        ui.ctx().request_repaint();
    }
}

/// Moves the shown frame on while playing, by each frame's own delay.
fn get_tick(dt: f64, form: &mut GifTrimUi, state: &GifState) {
    // Nothing runs while paused or without frames
    if !form.playing || state.frame_count == 0 {
        form.clock = 0.0;
        return;
    }
    form.clock += dt;
    let at = |i: usize| state.starts.get(i).map_or(0.0, |cs| f64::from(*cs) / 100.0);
    let delay = (at(form.frame + 1) - at(form.frame)).max(0.02);
    // The frame's delay has passed: show the next one, wrapping at the end
    if form.clock >= delay {
        form.clock = 0.0;
        form.frame = (form.frame + 1) % state.frame_count;
    }
}

/// The whole window; returns the commands the user asked for.
pub fn render_window(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut GifTrimUi,
    state: &GifState,
    host: &dyn VideoHost,
) -> Vec<VideoCmd> {
    // Set up the pieces used below
    let mut out = Vec::new();
    form.sync(state);
    // Playback advances by the frame time and keeps the repaints coming
    get_tick(f64::from(ui.input(|i| i.unstable_dt)), form, state);
    request_repaint_while(ui, form);
    ui.vertical(|ui| {
        render_open(ui, look, state, host, &mut out);
        render_picture(ui, look, state);
        render_transport(ui, look, form, state);
        render_times(ui, look, form, state, &mut out);
        render_status(ui, look, state);
        ui.horizontal(|ui| {
            render_mode(ui, look, state, &mut out);
            render_save(ui, look, state, host, &mut out);
        });
    });
    out
}

/// The shell content of the GIF trimmer window.
pub struct GifTrimmerWindow {
    host: Arc<dyn VideoHost>,
    form: GifTrimUi,
    seen_opens: AtomicU64,
}

impl GifTrimmerWindow {
    /// A window over the host.
    pub fn new(host: Arc<dyn VideoHost>) -> Self {
        Self {
            host,
            form: GifTrimUi::default(),
            seen_opens: AtomicU64::new(0),
        }
    }
}

impl WindowContent for GifTrimmerWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let state = cx.view.get::<GifState>().cloned().unwrap_or_default();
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
        let opens = view.get::<GifState>().map_or(0, |s| s.window_opens);
        // The job's request opens the window once; otherwise the user decides
        if opens > self.seen_opens.swap(opens, Ordering::SeqCst) {
            Some(true)
        } else {
            None
        }
    }
}
