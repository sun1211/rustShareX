//! The video trimmer window (S-TOOL-15).
//!
//! Original: `VideoTrimmerForm`. Ported from: `$TS packages/ui-dom/src/tools/video-trimmer/video-trimmer-window.tsx`.
//! The stage shows the frame at the playhead when the host has a decoder (see handoff B-39); the playhead, the frame steps and
//! the jump buttons belong to the window, the cut to the kernel.

use super::feed::FrameFeed;
use super::host::{FrameSource, PickKind, VideoHost};
use super::parts::{
    How, Spans, Stage, measure_push, render_icon_push, render_mono, render_push, render_row, render_small,
    render_stage, render_timeline, render_word,
};
use super::{Look, VideoCmd};
use crate::player::FRAME;
use crate::trimmer::{TrimmerState, TrimmerStatus};
use egui::{Align, Layout, RichText, Ui, vec2};
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use sx_contracts::message::MessageArg;
use sx_kernel::ReadView;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_tools_data::video::format_trim_time;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_MD, H_SM};
use sx_ui_kit::widgets::{
    Pane, RadioOption, TextFieldSpec, TextKind, ToolPart, ToolSpec, caption_label, progress_bar, radio_group,
    text_field_mono, tool_frame,
};

/// The one column of the window (`.v.p16.g8`).
const MAIN: Pane = Pane {
    width: 0.0,
    pad: 16,
    gap: 8.0,
};
/// The height of the stage (`.tool-trim-preview`).
const STAGE_HEIGHT: f32 = 270.0;
/// The gap in the transport, the time row and the mode row (`.h.g12`).
const ROW_GAP: f32 = 12.0;
/// The gap in the caption row (`.h.g8`).
const CAPTION_GAP: f32 = 8.0;
/// The width of a time box (`.w-sm`).
const TIME_WIDTH: f32 = 110.0;
/// The size of the file name (`.mono.small`).
const FILE_SIZE: f32 = 11.0;

/// The window's own data: the two time boxes while they are edited, the playhead and the frame on the stage.
#[derive(Default)]
pub struct TrimmerUi {
    /// The start box.
    pub start_text: String,
    /// The end box.
    pub end_text: String,
    /// The state texts the boxes were last set from.
    shown: (String, String),
    /// The playhead in seconds.
    pub position: f64,
    /// The playhead moves.
    pub playing: bool,
    /// The video the playhead belongs to.
    opened: Option<String>,
    /// The decoded frame of the playhead.
    feed: FrameFeed,
}

impl TrimmerUi {
    /// Takes the kernel's texts into the boxes when they changed there, and keeps the playhead on the clip.
    pub fn sync(&mut self, state: &TrimmerState) {
        let now = (state.start_text.clone(), state.end_text.clone());
        // Only a change in the kernel overwrites what the user is typing
        if self.shown != now {
            self.start_text = now.0.clone();
            self.end_text = now.1.clone();
            self.shown = now;
        }
        // Another video starts from its beginning
        if self.opened != state.input {
            self.opened.clone_from(&state.input);
            self.position = 0.0;
            self.playing = false;
            self.feed.forget();
        }
        self.position = self.position.clamp(0.0, state.duration.max(0.0));
    }

    /// Moves the playhead by `seconds`, never off the clip.
    fn step(&mut self, seconds: f64, state: &TrimmerState) {
        self.position = (self.position + seconds).clamp(0.0, state.duration.max(0.0));
    }

    /// Moves a playing playhead by the time that passed; the end stops it.
    fn tick(&mut self, dt: f64, state: &TrimmerState) {
        // Nothing moves while paused
        if !self.playing {
            return;
        }
        self.step(dt, state);
        // The end stops the playback
        if self.position >= state.duration {
            self.playing = false;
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

/// The caption row: VIDEO, the file's path and Open video…
fn render_open(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &TrimmerState,
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    let how = How::small(!state.running);
    let open = ("vt-open", "vt-open");
    // The path takes what the button leaves
    let room = ui.available_width() - measure_push(ui, look, open, Some(Icon::FolderOpen), how);
    render_row(ui, (H_SM, CAPTION_GAP), |ui| {
        caption_label(ui, look.theme, &look.i18n.tr("vt-video"));
        // The caption, the path and the button are two gaps apart
        render_file(ui, look, state, room - ui.min_rect().width() - 2.0 * CAPTION_GAP);
        // A cancelled picker keeps the current video
        if render_push(ui, look, open, Some(Icon::FolderOpen), how)
            && let Some(path) = host.pick(PickKind::Video)
        {
            out.push(VideoCmd::new("video_trimmer.open", json!({ "path": path })));
        }
    });
}

/// The opened file's path, as much of it as fits (`.mono.small.ellipsis.grow`).
fn render_file(ui: &mut Ui, look: &Look<'_>, state: &TrimmerState, width: f32) {
    // The path is cut with an ellipsis where it does not fit, on the middle line of the row
    let path = state.input.clone().unwrap_or_default();
    let ink = look.theme.palette().text;
    let size = vec2(width.max(0.0), H_SM);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        // The box keeps its width whatever the path is, so that Open video… stays at the right edge
        ui.set_min_width(size.x);
        let words = RichText::new(&path).monospace().size(FILE_SIZE).color(ink);
        let label = ui.add(egui::Label::new(words).truncate());
        sx_ui_kit::a11y::annotate(ui.ctx(), &label, "vt-file");
        sx_ui_kit::a11y::set_label(ui.ctx(), &label, &path);
    });
}

/// The stage: the frame at the playhead, or the invitation to open a video.
fn render_preview(ui: &mut Ui, look: &Look<'_>, form: &TrimmerUi, state: &TrimmerState) {
    let name = look.i18n.tr("vt-video");
    let invitation = look.i18n.tr("vt-empty");
    let stage = Stage {
        id: "vt-stage",
        name: &name,
        picture: form.feed.texture(),
        opened: state.opened,
        invitation: ("vt-empty", &invitation),
    };
    render_stage(ui, look.theme, &stage, STAGE_HEIGHT);
}

/// Previous frame, Play, Next frame and the position.
fn render_transport(ui: &mut Ui, look: &Look<'_>, form: &mut TrimmerUi, state: &TrimmerState) {
    let loaded = state.opened;
    render_row(ui, (H_MD, ROW_GAP), |ui| {
        // One frame back
        if render_icon_push(
            ui,
            look,
            ("vt-prev", "vt-prev"),
            Icon::SkipBack,
            How::plain(loaded),
        ) {
            form.step(-FRAME, state);
        }
        // Play and pause share the accent button
        if render_icon_push(ui, look, ("vt-play", "vt-play"), Icon::Play, How::accent(loaded)) {
            form.playing = !form.playing;
        }
        // One frame forward
        if render_icon_push(
            ui,
            look,
            ("vt-next", "vt-next"),
            Icon::SkipForward,
            How::plain(loaded),
        ) {
            form.step(FRAME, state);
        }
        let text = format!(
            "{} / {}",
            format_trim_time(form.position),
            format_trim_time(state.duration)
        );
        render_mono(ui, look.theme, "vt-position", &text);
    });
}

/// The timeline strip.
fn render_strip(ui: &mut Ui, look: &Look<'_>, form: &TrimmerUi, state: &TrimmerState) {
    let spans = Spans {
        start: state.start,
        end: state.end,
        position: form.position,
        length: state.duration,
    };
    render_timeline(
        ui,
        look.theme,
        ("vt-timeline", &look.i18n.tr("vt-timeline")),
        spans,
    );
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
        width: TIME_WIDTH,
    };
    let response = text_field_mono(ui, look.theme, &spec, buffer);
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

/// The command that selects `start` to `end`.
fn get_select(start: f64, end: f64) -> VideoCmd {
    VideoCmd::new("video_trimmer.select", json!({ "start": start, "end": end }))
}

/// A word, its time box and the button that takes the playhead into it.
fn render_bound(
    ui: &mut Ui,
    look: &Look<'_>,
    form_box: (&mut String, &str),
    (word, id, field, jump): (&str, &str, &str, (&'static str, Icon, &'static str)),
    (enabled, out): (bool, &mut Vec<VideoCmd>),
) -> bool {
    render_word(ui, look.theme, &look.i18n.tr(word));
    render_time(ui, look, id, field, form_box.0, form_box.1, enabled, out);
    render_icon_push(ui, look, (jump.0, jump.2), jump.1, How::small(enabled))
}

/// The start and end boxes with their jump buttons, the length and Reset.
fn render_times(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut TrimmerUi,
    state: &TrimmerState,
    out: &mut Vec<VideoCmd>,
) {
    let enabled = state.opened && !state.running;
    let position = form.position;
    render_row(ui, (H_MD, ROW_GAP), |ui| {
        let start = (
            "vt-start-label",
            "vt-start",
            "start",
            ("vt-set-start", Icon::ChevronFirst, "vt-set-start"),
        );
        // Set start here keeps the end
        if render_bound(
            ui,
            look,
            (&mut form.start_text, &state.start_text),
            start,
            (enabled, out),
        ) {
            out.push(get_select(position, state.end));
        }
        let end = (
            "vt-end-label",
            "vt-end",
            "end",
            ("vt-set-end", Icon::ChevronLast, "vt-set-end"),
        );
        // Set end here keeps the start
        if render_bound(
            ui,
            look,
            (&mut form.end_text, &state.end_text),
            end,
            (enabled, out),
        ) {
            out.push(get_select(state.start, position));
        }
        render_length(ui, look, state);
        // Reset selects the whole clip again
        if render_icon_push(
            ui,
            look,
            ("vt-reset", "vt-reset"),
            Icon::RotateCcw,
            How::small(enabled),
        ) {
            out.push(get_select(0.0, state.duration));
        }
    });
}

/// The length of the selection (`.muted`).
fn render_length(ui: &mut Ui, look: &Look<'_>, state: &TrimmerState) {
    // The selection's length in the muted ink
    let length = format_trim_time((state.end - state.start).max(0.0));
    let text = look
        .i18n
        .tr_args("vt-duration", &[("value", MessageArg::Text(length))], None);
    let ink = look.theme.palette().text_secondary;
    let label = ui.label(RichText::new(&text).color(ink));
    sx_ui_kit::a11y::annotate(ui.ctx(), &label, "vt-duration");
    sx_ui_kit::a11y::set_label(ui.ctx(), &label, &text);
}

/// The progress bar of a running cut, as wide as the column.
fn render_progress(ui: &mut Ui, look: &Look<'_>, state: &TrimmerState) {
    let width = ui.available_width();
    progress_bar(
        ui,
        look.theme,
        "vt-progress",
        Some((state.percent / 100.0) as f32),
        width,
    );
}

/// The progress bar of a running cut and the status line.
fn render_status(ui: &mut Ui, look: &Look<'_>, state: &TrimmerState) {
    // The bar shows only while a cut runs
    if state.running {
        render_progress(ui, look, state);
    }
    let ink = look.theme.palette().text_secondary;
    render_small(ui, "vt-status", &status_text(look, state), ink);
}

/// The Lossless / Re-encode choice.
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

/// The hint under the mode choice (`.small.faint`).
fn render_hint(ui: &mut Ui, look: &Look<'_>, state: &TrimmerState) {
    // The hint follows the chosen mode
    let key = if state.precise {
        "vt-hint-reencode"
    } else {
        "vt-hint-lossless"
    };
    let ink = look.theme.palette().text_tertiary;
    render_small(ui, "vt-mode-hint", &look.i18n.tr(key), ink);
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
    // Stop asks the kernel to end the run
    if render_push(ui, look, ("vt-cancel", "vt-cancel"), None, How::accent(true)) {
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
    let save = render_push(
        ui,
        look,
        ("vt-save", "vt-save"),
        Some(Icon::Scissors),
        How::accent(state.opened),
    );
    // A cancelled picker cancels the export
    if save && let Some(path) = host.pick(PickKind::SaveVideo) {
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
    // The saved file's folder opens
    if render_icon_push(
        ui,
        look,
        ("vt-show-folder", "vt-show-folder"),
        Icon::FolderOpen,
        How::plain(saved),
    ) {
        host.reveal(&state.output);
    }
}

/// The mode row: its word and choices at the left, Save and the folder button at the right.
fn render_mode_row(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &TrimmerState,
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    render_row(ui, (H_MD, ROW_GAP), |ui| {
        render_word(ui, look.theme, &look.i18n.tr("vt-mode-label"));
        render_mode(ui, look, state, out);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // From the right edge: the folder button, then Save
            render_folder(ui, look, state, host);
            render_save(ui, look, state, host, out);
        });
    });
}

/// The column: caption row, stage, transport, timeline, times, status, mode and hint.
fn render_column(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut TrimmerUi,
    state: &TrimmerState,
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    // Top to bottom as the old window
    render_open(ui, look, state, host, out);
    render_preview(ui, look, form, state);
    render_transport(ui, look, form, state);
    render_strip(ui, look, form, state);
    render_times(ui, look, form, state, out);
    render_status(ui, look, state);
    render_mode_row(ui, look, state, host, out);
    render_hint(ui, look, state);
}

/// Decodes the frame of the playhead when the host has a decoder.
fn update_frame(ui: &Ui, form: &mut TrimmerUi, state: &TrimmerState, host: &dyn VideoHost) {
    // The decoder exists only in builds that have one
    if let Some(source) = host.frames() {
        request_frame(ui, form, state, &source);
    }
}

/// Asks the decoder for the opened file's frame at the playhead.
fn request_frame(ui: &Ui, form: &mut TrimmerUi, state: &TrimmerState, source: &Arc<dyn FrameSource>) {
    // Only an open video has frames
    let wanted = state
        .input
        .as_deref()
        .filter(|_| state.opened)
        .map(|file| (file, form.position));
    form.feed.update(wanted, source, ui.ctx());
}

/// The whole window; returns the commands the user asked for.
pub fn render_window(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut TrimmerUi,
    state: &TrimmerState,
    host: &dyn VideoHost,
) -> Vec<VideoCmd> {
    let mut out = Vec::new();
    form.sync(state);
    form.tick(f64::from(ui.input(|i| i.unstable_dt)), state);
    update_frame(ui, form, state, host);
    // One column under the shell's frame
    let spec = ToolSpec {
        id: "vt",
        toolbar: None,
        left: None,
        right: None,
        footer: false,
        main: MAIN,
    };
    tool_frame(ui, look.theme, &spec, |ui, part| {
        // Only the middle part is used
        if part == ToolPart::Centre {
            render_column(ui, look, form, state, host, &mut out);
        }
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
        // The tool frame draws its own margins and panels, straight on the window's area
        let commands = render_window(ui, &look, &mut self.form, &state, &*host);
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
