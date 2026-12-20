//! The animated GIF trimmer window (S-TOOL-19).
//!
//! Original: `AnimatedGifTrimmerForm`. Ported from: `$TS packages/ui-dom/src/tools/gif-trimmer/gif-trimmer-window.tsx`.
//! The current frame's picture is not drawn (see handoff B-39); the frame counter, times and cut work.

use super::host::{PickKind, VideoHost};
use super::parts::{
    How, Spans, Stage, render_caption_row, render_icon_push, render_mono, render_progress, render_push,
    render_row, render_small, render_stage, render_timeline, render_word,
};
use super::{Look, VideoCmd};
use crate::gif::{GifState, TrimStatusView};
use egui::{Align, Layout, RichText, Ui};
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use sx_contracts::message::MessageArg;
use sx_kernel::ReadView;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_tools_data::video::{format_trim_time, parse_trim_time};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::H_MD;
use sx_ui_kit::widgets::{
    Pane, RadioOption, SliderSpec, StatusKind, TextFieldSpec, TextKind, ToolPart, ToolSpec, banner,
    radio_group, slider, text_field_mono, tool_frame,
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
/// The width of a time box (`.w-sm`).
const TIME_WIDTH: f32 = 110.0;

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
    /// The selection the boxes were last set from; none before the first sync, so that the boxes start from the kernel's times.
    shown: Option<(usize, usize, usize)>,
}

/// The start and end of a selection in seconds.
fn selection_times(state: &GifState) -> (f64, f64) {
    let at = |i: usize| state.starts.get(i).map_or(0.0, |cs| f64::from(*cs) / 100.0);
    (at(state.first), at(state.end_exclusive))
}

impl GifTrimUi {
    /// Takes the kernel's selection into the boxes when it changed there, and keeps the frame in range.
    pub fn sync(&mut self, state: &GifState) {
        let now = Some((state.first, state.end_exclusive, state.frame_count));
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

/// The GIF row: the caption, the file and Open.
fn render_open(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &GifState,
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    let path = state.source.clone().unwrap_or_default();
    let caption = look.i18n.tr("gt-gif");
    let open = ("gt-open", How::small(!state.trimming));
    // A cancelled picker keeps the current GIF
    if render_caption_row(ui, look, &caption, ("gt-file", &path), open)
        && let Some(path) = host.pick(PickKind::Gif)
    {
        out.push(VideoCmd::new("gif_tools.open", json!({ "path": path })));
    }
}

/// The why of a refused file, in a box above the picture (`.banner.error`); nothing while no file was refused.
fn render_refusal(ui: &mut Ui, look: &Look<'_>, state: &GifState) {
    // Only a refused file has a reason to show
    if let TrimStatusView::Failed { message } = &state.trim_status
        && !state.opened
    {
        banner(ui, look.theme, "gt-error", StatusKind::Error, message);
    }
}

/// The id of the picture's box: the frame's while a GIF is open, else the box that invites opening one.
fn get_picture_id(opened: bool) -> &'static str {
    // Only an open GIF has a frame to show
    match opened {
        true => "gt-picture",
        false => "gt-stage",
    }
}

/// The picture area: the board of the open GIF's frame, or the invitation to open one.
fn render_picture(ui: &mut Ui, look: &Look<'_>, state: &GifState) {
    let name = look.i18n.tr("gt-picture");
    let invitation = look.i18n.tr("gt-empty");
    let stage = Stage {
        id: get_picture_id(state.opened),
        name: &name,
        picture: None,
        opened: state.opened,
        invitation: ("gt-empty", &invitation),
    };
    render_stage(ui, look.theme, &stage, STAGE_HEIGHT);
}

/// The glyph and the words of the play button: Pause while the frames play.
fn get_play(playing: bool) -> (Icon, &'static str) {
    // The button shows what a click does next
    match playing {
        true => (Icon::Pause, "gt-pause"),
        false => (Icon::Play, "gt-play-label"),
    }
}

/// Previous frame, Play and Next frame.
fn render_steps(ui: &mut Ui, look: &Look<'_>, form: &mut GifTrimUi, state: &GifState) {
    let locked = !state.opened || state.trimming;
    let can_prev = !locked && form.frame > 0;
    let can_next = !locked && form.frame + 1 < state.frame_count;
    // One frame back, kept inside the GIF
    if render_icon_push(
        ui,
        look,
        ("gt-prev", "gt-prev"),
        Icon::SkipBack,
        How::plain(can_prev),
    ) {
        form.frame -= 1;
    }
    let (icon, key) = get_play(form.playing);
    // Play or pause the preview
    if render_icon_push(ui, look, ("gt-play", key), icon, How::accent(!locked)) {
        form.playing = !form.playing;
    }
    // One frame forward, kept inside the GIF
    if render_icon_push(
        ui,
        look,
        ("gt-next", "gt-next"),
        Icon::SkipForward,
        How::plain(can_next),
    ) {
        form.frame += 1;
    }
}

/// The frame bar, as wide as the row leaves.
fn render_seek(ui: &mut Ui, look: &Look<'_>, form: &mut GifTrimUi, state: &GifState) {
    let spec = SliderSpec {
        id: "gt-seek",
        label: &look.i18n.tr("gt-seek"),
        min: 0.0,
        max: state.frame_count.saturating_sub(1) as f64,
        step: 1.0,
        suffix: "",
        show_value: false,
        enabled: state.opened && !state.trimming,
        width: ui.available_width(),
    };
    let mut value = form.frame as f64;
    slider(ui, look.theme, &spec, &mut value);
    form.frame = value.round() as usize;
}

/// Previous, Play, Next, the counter and the frame bar.
fn render_transport(ui: &mut Ui, look: &Look<'_>, form: &mut GifTrimUi, state: &GifState) {
    // The row holds the three round buttons, the counter and the bar, in that order
    // The row holds the three round buttons, the counter and the bar, in that order
    render_row(ui, (H_MD, ROW_GAP), |ui| {
        render_steps(ui, look, form, state);
        let args = [
            ("n", MessageArg::Text((form.frame + 1).to_string())),
            ("total", MessageArg::Text(state.frame_count.to_string())),
        ];
        render_mono(
            ui,
            look.theme,
            "gt-frame",
            &look.i18n.tr_args("gt-frame", &args, None),
        );
        render_seek(ui, look, form, state);
    });
}

/// The timeline strip: the selected frames framed, the shown frame marked, all in shares of the frame count.
fn render_strip(ui: &mut Ui, look: &Look<'_>, form: &GifTrimUi, state: &GifState) {
    let spans = Spans {
        start: state.first as f64,
        end: state.end_exclusive as f64,
        position: form.frame as f64,
        length: state.frame_count as f64,
    };
    let name = look.i18n.tr("gt-timeline");
    render_timeline(ui, look.theme, ("gt-timeline", &name), spans);
}

/// One time box; true when the user left it.
fn render_time(ui: &mut Ui, look: &Look<'_>, id: &str, buffer: &mut String, enabled: bool) -> bool {
    let spec = TextFieldSpec {
        id,
        label: &look.i18n.tr(id),
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled,
        width: TIME_WIDTH,
    };
    text_field_mono(ui, look.theme, &spec, buffer).lost_focus()
}

/// A word, its time box and the button that takes the shown frame into it; true when the box was left, and the button.
fn render_bound(
    ui: &mut Ui,
    look: &Look<'_>,
    buffer: &mut String,
    (word, id, jump): (&str, &str, (&str, Icon)),
    enabled: bool,
) -> (bool, bool) {
    render_word(ui, look.theme, &look.i18n.tr(word));
    let left = render_time(ui, look, id, buffer, enabled);
    let pressed = render_icon_push(ui, look, (jump.0, jump.0), jump.1, How::small(enabled));
    (left, pressed)
}

/// The length of the selection (`.muted`).
fn render_length(ui: &mut Ui, look: &Look<'_>, state: &GifState) {
    // The length is the selection's end less its start, in the muted ink
    // The length is the selection's end less its start, in the muted ink
    let (start, end) = selection_times(state);
    let length = format_trim_time((end - start).max(0.0));
    let text = look
        .i18n
        .tr_args("gt-duration", &[("value", MessageArg::Text(length))], None);
    let ink = look.theme.palette().text_secondary;
    let label = ui.label(RichText::new(&text).color(ink));
    sx_ui_kit::a11y::annotate(ui.ctx(), &label, "gt-duration");
    sx_ui_kit::a11y::set_label(ui.ctx(), &label, &text);
}

/// The start and end boxes with their jump buttons, the length and Reset.
fn render_times(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut GifTrimUi,
    state: &GifState,
    out: &mut Vec<VideoCmd>,
) {
    let enabled = state.opened && !state.trimming;
    render_row(ui, (H_MD, ROW_GAP), |ui| {
        let start = ("gt-start-label", "gt-start", ("gt-set-start", Icon::ChevronFirst));
        let (start_done, set_start) = render_bound(ui, look, &mut form.start_text, start, enabled);
        // Mark the start at the shown frame
        if set_start {
            out.push(get_mark("first", form.frame));
        }
        let end = ("gt-end-label", "gt-end", ("gt-set-end", Icon::ChevronLast));
        let (end_done, set_end) = render_bound(ui, look, &mut form.end_text, end, enabled);
        // Mark the end at the shown frame (inclusive)
        if set_end {
            out.push(get_mark("last", form.frame));
        }
        // Leaving a box commits both times; unreadable text returns to the last good selection
        if start_done || end_done {
            commit_times(form, state, out);
        }
        render_length(ui, look, state);
        // Reset selects every frame again
        if render_icon_push(
            ui,
            look,
            ("gt-reset", "gt-reset"),
            Icon::RotateCcw,
            How::small(enabled),
        ) {
            out.push(reset_command(state));
        }
    });
}

/// The command that marks the frame `index` as the `edge` ("first" or "last") of the selection.
fn get_mark(edge: &str, index: usize) -> VideoCmd {
    let mut params = serde_json::Map::new();
    params.insert(edge.to_owned(), json!(index));
    VideoCmd::new("gif_tools.select_frames", params.into())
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
        render_progress(ui, look.theme, "gt-progress", (state.percent / 100.0) as f32);
    }
    let ink = look.theme.palette().text_secondary;
    render_small(ui, "gt-status", &status_text(look, state), ink);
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
    let changed = radio_group(
        ui,
        look.theme,
        "gt-mode",
        &look.i18n.tr("gt-mode"),
        &options,
        &mut selected,
    );
    // A new choice goes to the kernel
    if changed {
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
}

/// Show output folder; on only after a saved cut.
fn render_folder(ui: &mut Ui, look: &Look<'_>, state: &GifState, host: &dyn VideoHost) {
    let saved = state.trim_status == TrimStatusView::Saved;
    let show = ("gt-show-folder", "gt-show-folder");
    // The saved file's folder opens
    if render_push(ui, look, show, Some(Icon::FolderOpen), How::plain(saved)) {
        host.reveal(&state.trim_output);
    }
}

/// The mode row: its word and choices at the left, Save and the folder button at the right.
fn render_mode_row(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &GifState,
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    render_row(ui, (H_MD, ROW_GAP), |ui| {
        render_word(ui, look.theme, &look.i18n.tr("gt-mode-label"));
        render_mode(ui, look, state, out);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // From the right edge: the folder button, then Save
            render_folder(ui, look, state, host);
            render_save(ui, look, state, host, out);
        });
    });
}

/// Stop, which ends the running cut.
fn render_stop(ui: &mut Ui, look: &Look<'_>, out: &mut Vec<VideoCmd>) {
    // Stop asks the kernel to end the run
    if render_push(ui, look, ("gt-cancel", "gt-cancel"), None, How::accent(true)) {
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
    let save = ("gt-save", "gt-save");
    // A cancelled picker cancels the export
    if render_push(ui, look, save, Some(Icon::Scissors), How::accent(state.opened))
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
        sx_ui_kit::repaint::animate(ui.ctx(), sx_ui_kit::repaint::FADE_PERIOD);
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

/// The column: caption row, picture, transport, timeline, times, status and mode.
fn render_column(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut GifTrimUi,
    state: &GifState,
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    // Top to bottom as the old window
    render_open(ui, look, state, host, out);
    render_refusal(ui, look, state);
    render_picture(ui, look, state);
    render_transport(ui, look, form, state);
    render_strip(ui, look, form, state);
    render_times(ui, look, form, state, out);
    render_status(ui, look, state);
    render_mode_row(ui, look, state, host, out);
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
    // One column under the shell's frame
    let spec = ToolSpec {
        id: "gt",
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
        // The tool frame draws its own margins and panels, straight on the window's area
        let commands = render_window(ui, &look, &mut self.form, &state, &*host);
        // Progress arrives from the kernel while a cut runs; an idle window asks for nothing (plan v6 card R-01, RC3)
        if state.trimming {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }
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
