//! The video converter window (S-TOOL-14).
//!
//! Original: `VideoConverterWindow`. Ported from: `$TS packages/ui-dom/src/tools/video-converter/video-converter-window.tsx`.

use super::host::{PickKind, VideoHost, join_path};
use super::parts::{
    Browse, Columns, How, render_browse, render_icon_push, render_note, render_note_mono, render_progress,
    render_push, render_row, render_section,
};
use super::{Look, VideoCmd};
use crate::video_tools::state::{JobView, VideoState};
use egui::{Align, Layout, Ui};
use serde_json::json;
use std::sync::Arc;
use sx_contracts::message::MessageArg;
use sx_ffmpeg::{CONVERTER_VIDEO_CODECS, ConverterVideoCodec};
use sx_kernel::ReadView;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_tools_data::video::{
    BITRATE_MAX, BITRATE_MIN, can_start_conversion, converter_codec_label, default_quality,
    has_quality_control, offers_bitrate_choice, quality_range, uses_bitrate, video_converter_output_path,
};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::H_MD;
use sx_ui_kit::widgets::{
    NumberFieldSpec, Pane, SelectOption, SelectSpec, SliderSpec, TextFieldSpec, TextKind, ToggleKind,
    ToolPart, ToolSpec, hint_label, number_field, select, slider_row, text_field, text_field_mono, toggle,
    tool_frame, tool_row,
};

/// The one column of the window (`.p20.v.g12`).
const MAIN: Pane = Pane {
    width: 0.0,
    pad: 20,
    gap: 12.0,
};
/// The gap between the two cards of a row (`.grid { gap: 8px }`).
const GRID_GAP: f32 = 8.0;
/// The width of the output folder's box: an `input` keeps its own width inside a flex row (measured on `s-tool-14`).
const FOLDER_WIDTH: f32 = 164.0;
/// The width of the quality control: the slider's own width, which the two words over it follow.
const QUALITY_WIDTH: f32 = 150.0;
/// The width of the bitrate box.
const BITRATE_WIDTH: f32 = 160.0;
/// The height of the line of the two words over the quality slider (`.small` on a 16 px line).
const WORDS_LINE: f32 = 16.0;
/// The space between the words over the slider and the slider (`.v.g2`).
const QUALITY_GAP: f32 = 2.0;
/// The space between the bar and the status line (`.v.g6`).
const STATUS_GAP: f32 = 6.0;
/// The box of the input file and its Browse button.
const INPUT: Browse = Browse {
    id: "vc-input",
    button: "vc-browse",
    button_key: "vc-browse",
    hint_key: None,
};

/// The form the user fills in.
#[derive(Clone, Debug, PartialEq)]
pub struct ConverterUi {
    /// The input file.
    pub input: String,
    /// The output folder.
    pub folder: String,
    /// The output file name without extension.
    pub name: String,
    /// Index into the codec list.
    pub codec: usize,
    /// Constant-quality value.
    pub quality: f64,
    /// The "Use a target bitrate" choice.
    pub use_bitrate: bool,
    /// Bitrate in kbit/s.
    pub bitrate: f64,
    /// Open the output folder when finished.
    pub open_folder: bool,
    /// The newest run whose folder was already shown.
    pub revealed: u64,
}

impl Default for ConverterUi {
    fn default() -> Self {
        Self {
            input: String::new(),
            folder: String::new(),
            name: String::new(),
            codec: 0,
            quality: f64::from(default_quality(ConverterVideoCodec::X264)),
            use_bitrate: false,
            bitrate: 3000.0,
            open_folder: true,
            revealed: 0,
        }
    }
}

impl ConverterUi {
    /// The codec the index names.
    pub fn codec_of(&self) -> ConverterVideoCodec {
        CONVERTER_VIDEO_CODECS
            .get(self.codec)
            .copied()
            .unwrap_or(ConverterVideoCodec::X264)
    }

    /// The full output path (empty until folder and name are filled in).
    pub fn output(&self) -> String {
        video_converter_output_path(&join_path, &self.folder, &self.name, self.codec_of())
    }

    /// A job is going (the form is locked).
    pub fn is_running(job: &JobView) -> bool {
        job.is_running()
    }

    /// Takes a chosen video: it becomes the input and suggests the output folder and name.
    pub fn choose(&mut self, host: &dyn VideoHost, path: String) {
        let (folder, name) = host.output_for(&path);
        self.input = path;
        self.folder = folder;
        self.name = name;
    }

    /// The status line for the job (an untouched form asks for a video).
    pub fn status_key(&self, job: &JobView) -> (&'static str, Vec<(&'static str, String)>) {
        // One message per job state
        match job.status {
            "running" => ("vc-status-running", vec![]),
            "stopping" => ("vc-status-stopping", vec![]),
            "stopped" | "cancelled" => ("vc-status-stopped", vec![]),
            "noffmpeg" => ("vc-status-noffmpeg", vec![]),
            "done" => (
                "vc-status-done",
                vec![("path", job.files.first().cloned().unwrap_or_default())],
            ),
            "failed" => (
                "vc-status-failed",
                vec![("message", job.message.clone().unwrap_or_default())],
            ),
            // Idle: nothing chosen asks for a video, a chosen one needs no message
            _ => (
                // The key follows whether a video is chosen
                if self.input.is_empty() {
                    "vc-status-idle"
                } else {
                    "vc-status-ready"
                },
                vec![],
            ),
        }
    }
}

/// A picked codec: the quality returns to that codec's default (the range differs per codec).
fn render_change_codec(form: &mut ConverterUi, index: usize) {
    form.codec = index;
    form.quality = f64::from(default_quality(form.codec_of()));
}

/// The input row: the path and Browse. The old box takes no typing (its `onChange` does nothing), so what is typed is dropped.
fn render_input(ui: &mut Ui, look: &Look<'_>, form: &mut ConverterUi, host: &dyn VideoHost, locked: bool) {
    let mut shown = form.input.clone();
    // A cancelled picker keeps the old input
    if render_browse(ui, look, &INPUT, (&mut shown, !locked))
        && let Some(path) = host.pick(PickKind::Video)
    {
        form.choose(host, path);
    }
}

/// The encoder combo, in a row that stacks in a narrow card.
fn render_codec(ui: &mut Ui, look: &Look<'_>, form: &mut ConverterUi, locked: bool) {
    let labels: Vec<&str> = CONVERTER_VIDEO_CODECS
        .iter()
        .map(|c| converter_codec_label(*c))
        .collect();
    let options: Vec<SelectOption<'_>> = labels
        .iter()
        .map(|l| SelectOption {
            label: l,
            enabled: true,
        })
        .collect();
    let label = look.i18n.tr("vc-encoder");
    let mut selected = Some(form.codec);
    tool_row(ui, look.theme, &label, |ui| {
        let spec = SelectSpec {
            id: "vc-codec",
            label: &label,
            options: &options,
            placeholder: "",
            enabled: !locked,
            width: ui.available_width(),
        };
        select(ui, look.theme, &spec, &mut selected);
    });
    // A changed selection resets the quality for the new codec
    if let Some(index) = selected.filter(|i| *i != form.codec) {
        render_change_codec(form, index);
    }
}

/// The two words over the slider: the best quality at the left end, the smallest file at the right.
fn render_ends(ui: &mut Ui, look: &Look<'_>) {
    let ink = look.theme.palette().text_secondary;
    render_row(ui, (WORDS_LINE, 0.0), |ui| {
        ui.label(
            egui::RichText::new(look.i18n.tr("vc-higher"))
                .size(12.0)
                .color(ink),
        );
        // The second word sits at the right end of the row
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                egui::RichText::new(look.i18n.tr("vc-smaller"))
                    .size(12.0)
                    .color(ink),
            );
        });
    });
}

/// The quality slider with its two end words over it, as wide as the slider itself.
fn render_slider(ui: &mut Ui, look: &Look<'_>, form: &mut ConverterUi, locked: bool) {
    let (min, max) = quality_range(form.codec_of());
    let label = look.i18n.tr("vc-constant-quality-label");
    tool_row(ui, look.theme, &label, |ui| {
        // The control is as wide as the slider; the words and the slider are 2 px apart
        ui.vertical(|ui| {
            ui.set_width(QUALITY_WIDTH);
            ui.spacing_mut().item_spacing.y = QUALITY_GAP;
            render_ends(ui, look);
            let spec = SliderSpec {
                id: "vc-quality",
                label: &look.i18n.tr("vc-constant-quality"),
                min: f64::from(min),
                max: f64::from(max),
                step: 1.0,
                suffix: "",
                show_value: true,
                enabled: !locked,
                width: QUALITY_WIDTH,
            };
            slider_row(ui, look.theme, &spec, &mut form.quality);
        });
    });
}

/// The bitrate box, in a row that stacks in a narrow card.
fn render_bitrate(ui: &mut Ui, look: &Look<'_>, form: &mut ConverterUi, locked: bool) {
    let label = look.i18n.tr("vc-bitrate-label");
    let spec = NumberFieldSpec {
        id: "vc-bitrate",
        label: &label,
        min: f64::from(BITRATE_MIN),
        max: f64::from(BITRATE_MAX),
        step: 100.0,
        enabled: !locked,
        width: BITRATE_WIDTH,
        suffix: None,
    };
    tool_row(ui, look.theme, &label, |ui| {
        number_field(ui, look.theme, &spec, &mut form.bitrate)
    });
}

/// The note of encoders without a quality setting (`.hint`).
fn render_no_quality(ui: &mut Ui, look: &Look<'_>) {
    let text = look.i18n.tr("vc-no-quality");
    let note = hint_label(ui, look.theme, &text);
    sx_ui_kit::a11y::annotate(ui.ctx(), &note, "vc-no-quality");
    sx_ui_kit::a11y::set_label(ui.ctx(), &note, &text);
}

/// The quality control the codec and the bitrate choice call for.
fn render_quality(ui: &mut Ui, look: &Look<'_>, form: &mut ConverterUi, locked: bool) {
    let codec = form.codec_of();
    // The bitrate checkbox exists only for encoders that have both modes
    if offers_bitrate_choice(codec) {
        toggle(
            ui,
            look.theme,
            "vc-use-bitrate",
            &look.i18n.tr("vc-use-bitrate"),
            &mut form.use_bitrate,
            ToggleKind::Checkbox,
            !locked,
        );
    }
    let bitrate_mode = uses_bitrate(codec, form.use_bitrate);
    // No control, the bitrate box or the slider
    match (has_quality_control(codec), bitrate_mode) {
        (false, _) => render_no_quality(ui, look),
        (true, true) => render_bitrate(ui, look, form, locked),
        (true, false) => render_slider(ui, look, form, locked),
    }
}

/// The Input file card.
fn render_input_card(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut ConverterUi,
    host: &dyn VideoHost,
    locked: bool,
) {
    let card = ("vc-card-input", "vc-input-title", Icon::Film);
    render_section(ui, look, card, |ui| render_input(ui, look, form, host, locked));
}

/// A card of the row: its body, then it grows to the height the higher contents of the row had, and says how high its own
/// contents are.
fn render_cell(
    ui: &mut Ui,
    (columns, card): (&Columns, (&str, &str, Icon)),
    look: &Look<'_>,
    add_body: impl FnOnce(&mut Ui),
) -> f32 {
    render_section(ui, look, card, |ui| {
        add_body(ui);
        let natural = ui.min_rect().height();
        // Down to the height the row's higher contents had, counted from the top of this card's contents
        let top = ui.min_rect().top();
        ui.expand_to_include_y(top + columns.known(ui));
        natural
    })
}

/// The Encoding and Quality cards side by side, as high as the higher one.
fn render_cards(ui: &mut Ui, look: &Look<'_>, form: &mut ConverterUi, locked: bool) {
    let columns = Columns::remembering(ui, GRID_GAP, "vc-cards");
    let encoding = ("vc-card-encoding", "vc-encoding", Icon::Cpu);
    let (first, first_high) = columns.cell(ui, 0, |ui| {
        render_cell(ui, (&columns, encoding), look, |ui| {
            render_codec(ui, look, form, locked)
        })
    });
    let quality = ("vc-card-quality", "vc-quality-title", Icon::SlidersHorizontal);
    let (second, second_high) = columns.cell(ui, 1, |ui| {
        render_cell(ui, (&columns, quality), look, |ui| {
            render_quality(ui, look, form, locked)
        })
    });
    // The contents' heights are kept for the next frame; the row is as high as its higher card
    columns.remember(ui, first.max(second));
    columns.finish(ui, first_high.max(second_high));
}

/// The output folder: its mono box, which keeps the width of an `input`, and the small folder button.
fn render_folder(ui: &mut Ui, look: &Look<'_>, form: &mut ConverterUi, host: &dyn VideoHost, locked: bool) {
    let label = look.i18n.tr("vc-folder-label");
    tool_row(ui, look.theme, &label, |ui| {
        ui.horizontal(|ui| {
            let spec = TextFieldSpec {
                id: "vc-folder",
                label: &label,
                hint: &look.i18n.tr("vc-folder-hint"),
                kind: TextKind::Single,
                invalid: false,
                enabled: !locked,
                width: FOLDER_WIDTH,
            };
            text_field_mono(ui, look.theme, &spec, &mut form.folder);
            let pick = ("vc-folder-browse", "vc-folder-browse");
            // A cancelled picker keeps the old folder
            if render_icon_push(ui, look, pick, Icon::FolderOpen, How::small(!locked))
                && let Some(path) = host.pick(PickKind::Folder)
            {
                form.folder = path;
            }
        });
    });
}

/// The file name box, as wide as the control column.
fn render_name(ui: &mut Ui, look: &Look<'_>, form: &mut ConverterUi, locked: bool) {
    let label = look.i18n.tr("vc-name-label");
    tool_row(ui, look.theme, &label, |ui| {
        let spec = TextFieldSpec {
            id: "vc-name",
            label: &label,
            hint: "video-output",
            kind: TextKind::Single,
            invalid: false,
            enabled: !locked,
            width: ui.available_width(),
        };
        text_field(ui, look.theme, &spec, &mut form.name)
    });
}

/// The output folder, file name, resulting path and the open-folder box.
fn render_output(ui: &mut Ui, look: &Look<'_>, form: &mut ConverterUi, host: &dyn VideoHost, locked: bool) {
    render_folder(ui, look, form, host, locked);
    render_name(ui, look, form, locked);
    render_note_mono(ui, look.theme, "vc-output-path", &form.output());
    toggle(
        ui,
        look.theme,
        "vc-open-folder",
        &look.i18n.tr("vc-open-folder"),
        &mut form.open_folder,
        ToggleKind::Checkbox,
        true,
    );
}

/// The status line and, while running, the progress bar over it.
fn render_status(ui: &mut Ui, look: &Look<'_>, form: &ConverterUi, job: &JobView) {
    // The bar and the line are one block, 6 px apart
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = STATUS_GAP;
        // The bar shows only while a job runs
        if job.is_running() {
            render_progress(ui, look.theme, "vc-progress", job.progress as f32 / 100.0);
        }
        let (key, args) = form.status_key(job);
        let args: Vec<(&str, MessageArg)> = args.into_iter().map(|(k, v)| (k, MessageArg::Text(v))).collect();
        let text = look.i18n.tr_args(key, &args, None);
        render_note(ui, "vc-status", &text, look.theme.palette().text_secondary);
    });
}

/// The glyph and the id and key of the words of the button: Stop while a job runs, else Start.
fn get_action(running: bool) -> (Icon, &'static str) {
    // The same id and key name the button
    match running {
        true => (Icon::Square, "vc-stop"),
        false => (Icon::Play, "vc-start"),
    }
}

/// Stop is always on; Start needs a video and a path.
fn is_enabled(running: bool, can_start: bool) -> bool {
    running || can_start
}

/// Start or Stop, at the right end of its row.
fn render_action(ui: &mut Ui, look: &Look<'_>, form: &ConverterUi, job: &JobView, out: &mut Vec<VideoCmd>) {
    let running = job.is_running();
    let output = form.output();
    let can_start = can_start_conversion(&form.input, &output, running);
    let (icon, id) = get_action(running);
    let how = How::accent(is_enabled(running, can_start));
    render_row(ui, (H_MD, 0.0), |ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // The click starts or stops through the kernel
            if render_push(ui, look, (id, id), Some(icon), how) {
                out.push(action_command(form, running, output));
            }
        });
    });
}

/// The command of the Start/Stop click.
fn action_command(form: &ConverterUi, running: bool, output: String) -> VideoCmd {
    // A running job is stopped, otherwise the form is sent
    if running {
        return VideoCmd::new("video_tools.stop_convert", json!({}));
    }
    VideoCmd::new(
        "video_tools.convert",
        json!({
            "input": form.input,
            "output": output,
            "codec": form.codec,
            "quality": form.quality,
            "useBitrate": form.use_bitrate,
            "bitrate": form.bitrate,
        }),
    )
}

/// Shows the folder once a run of this window ended well.
fn render_reveal(form: &mut ConverterUi, job: &JobView, host: &dyn VideoHost) {
    // Only a newer finished run is revealed, once
    if job.status == "done" && job.generation > form.revealed {
        form.revealed = job.generation;
        // The box decides whether the folder opens
        if form.open_folder {
            host.reveal(&form.output());
        }
    }
}

/// The column: the cards, the status line and the button.
fn render_column(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut ConverterUi,
    (job, host): (&JobView, &dyn VideoHost),
    (locked, out): (bool, &mut Vec<VideoCmd>),
) {
    // Top to bottom as the old window
    render_input_card(ui, look, form, host, locked);
    render_cards(ui, look, form, locked);
    let output = ("vc-card-output", "vc-output-title", Icon::Download);
    render_section(ui, look, output, |ui| render_output(ui, look, form, host, locked));
    render_status(ui, look, form, job);
    render_action(ui, look, form, job, out);
}

/// The whole window; returns the commands the user asked for.
pub fn render_window(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut ConverterUi,
    job: &JobView,
    host: &dyn VideoHost,
) -> Vec<VideoCmd> {
    // The form is locked while a job runs
    let locked = ConverterUi::is_running(job);
    let mut out = Vec::new();
    render_reveal(form, job, host);
    // One column under the shell's frame
    let spec = ToolSpec {
        id: "vc",
        toolbar: None,
        left: None,
        right: None,
        footer: false,
        main: MAIN,
    };
    tool_frame(ui, look.theme, &spec, |ui, part| {
        // Only the middle part is used
        if part == ToolPart::Centre {
            render_column(ui, look, form, (job, host), (locked, &mut out));
        }
    });
    out
}

/// The shell content of the converter window.
pub struct VideoConverterWindow {
    seen_opens: std::sync::atomic::AtomicU64,
    /// The newest open request whose video the form already took.
    applied_opens: u64,
    host: Arc<dyn VideoHost>,
    form: ConverterUi,
}

impl VideoConverterWindow {
    /// A window over the host.
    pub fn new(host: Arc<dyn VideoHost>) -> Self {
        Self {
            seen_opens: std::sync::atomic::AtomicU64::new(0),
            applied_opens: 0,
            host,
            form: ConverterUi::default(),
        }
    }

    /// Takes the video of a `VideoConverter` job into the form, once per open request: it becomes the input and suggests
    /// the output folder and name (Original: `VideoConverterForm` started with an input file).
    fn follow_open_request(&mut self, view: &ReadView) {
        // The video tools are not installed: nothing was asked
        let Some(state) = view.get::<VideoState>() else {
            return;
        };
        // A request already followed leaves the form to the user
        if state.converter_opens == self.applied_opens {
            return;
        }
        self.applied_opens = state.converter_opens;
        // A running conversion keeps its form: a new file is not loaded over it
        if ConverterUi::is_running(&state.converter) {
            return;
        }
        // A job without a file (a hotkey) opens the form as it is
        let Some(file) = state.converter_file.clone() else {
            return;
        };
        // The video becomes the input and the output folder and name are suggested from it
        self.form.choose(&*self.host, file);
    }
}

impl WindowContent for VideoConverterWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        self.follow_open_request(cx.view);
        let job = cx
            .view
            .get::<VideoState>()
            .map(|s| s.converter.clone())
            .unwrap_or_default();
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let host = Arc::clone(&self.host);
        // The tool frame draws its own margins and panels, straight on the window's area
        let commands = render_window(ui, &look, &mut self.form, &job, &*host);
        // Progress arrives from the kernel while a job runs; an idle window asks for nothing (plan v6 card R-01, RC3)
        if job.is_running() {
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
        let opens = view.get::<VideoState>().map_or(0, |s| s.converter_opens);
        // The job's request opens the window once; otherwise the user decides
        if opens > self.seen_opens.swap(opens, std::sync::atomic::Ordering::SeqCst) {
            Some(true)
        } else {
            None
        }
    }
}
