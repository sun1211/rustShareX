//! The video converter window (S-TOOL-14).
//!
//! Original: `VideoConverterWindow`. Ported from: `$TS packages/ui-dom/src/tools/video-converter/video-converter-window.tsx`.

use super::host::{PickKind, VideoHost, join_path};
use super::{Look, VideoCmd};
use crate::video_tools::state::{JobView, VideoState};
use egui::Ui;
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
use sx_ui_kit::widgets::{
    ButtonVariant, NumberFieldSpec, SelectOption, SelectSpec, SliderSpec, TextFieldSpec, TextKind,
    ToggleKind, button, number_field, progress_bar, select, slider, text_field, toggle,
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

/// The input row: path (read only) and Browse.
fn render_input(ui: &mut Ui, look: &Look<'_>, form: &mut ConverterUi, host: &dyn VideoHost, locked: bool) {
    ui.horizontal(|ui| {
        ui.label(look.i18n.tr("vc-input"));
        let mut shown = form.input.clone();
        let spec = TextFieldSpec {
            id: "vc-input",
            label: &look.i18n.tr("vc-input"),
            hint: "",
            kind: TextKind::Single,
            invalid: false,
            enabled: false,
            width: 360.0,
        };
        text_field(ui, look.theme, &spec, &mut shown);
        let browse = button(
            ui,
            look.theme,
            "vc-browse",
            &look.i18n.tr("vc-browse"),
            ButtonVariant::Default,
            false,
            !locked,
        );
        // A cancelled picker keeps the old input
        if browse.clicked()
            && let Some(path) = host.pick(PickKind::Video)
        {
            form.choose(host, path);
        }
    });
}

/// The encoder combo.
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
    let spec = SelectSpec {
        id: "vc-codec",
        label: &look.i18n.tr("vc-encoder"),
        options: &options,
        placeholder: "",
        enabled: !locked,
        width: 220.0,
    };
    let mut selected = Some(form.codec);
    ui.horizontal(|ui| {
        ui.label(look.i18n.tr("vc-encoder"));
        select(ui, look.theme, &spec, &mut selected);
    });
    // A changed selection resets the quality for the new codec
    if let Some(index) = selected.filter(|i| *i != form.codec) {
        render_change_codec(form, index);
    }
}

/// The quality slider with its two end labels.
fn render_slider(ui: &mut Ui, look: &Look<'_>, form: &mut ConverterUi, locked: bool) {
    // Set up the pieces used below
    let (min, max) = quality_range(form.codec_of());
    ui.horizontal(|ui| {
        ui.small(look.i18n.tr("vc-higher"));
        ui.small(look.i18n.tr("vc-smaller"));
    });
    let spec = SliderSpec {
        id: "vc-quality",
        label: &look.i18n.tr("vc-constant-quality"),
        min: f64::from(min),
        max: f64::from(max),
        step: 1.0,
        suffix: "",
        show_value: true,
        enabled: !locked,
        width: 260.0,
    };
    slider(ui, look.theme, &spec, &mut form.quality);
}

/// The bitrate box.
fn render_bitrate(ui: &mut Ui, look: &Look<'_>, form: &mut ConverterUi, locked: bool) {
    // Set up the pieces used below
    let label = look.i18n.tr("vc-bitrate-label");
    let spec = NumberFieldSpec {
        id: "vc-bitrate",
        label: &label,
        min: f64::from(BITRATE_MIN),
        max: f64::from(BITRATE_MAX),
        step: 100.0,
        enabled: !locked,
        width: 160.0,
        suffix: None,
    };
    ui.horizontal(|ui| {
        ui.label(&label);
        number_field(ui, look.theme, &spec, &mut form.bitrate);
    });
}

/// The note of encoders without a quality setting.
fn render_no_quality(ui: &mut Ui, look: &Look<'_>) {
    let note = ui.label(look.i18n.tr("vc-no-quality"));
    sx_ui_kit::a11y::annotate(ui.ctx(), &note, "vc-no-quality");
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

/// The output folder, file name, resulting path and the open-folder box.
fn render_output(ui: &mut Ui, look: &Look<'_>, form: &mut ConverterUi, host: &dyn VideoHost, locked: bool) {
    // Set up the pieces used below
    ui.horizontal(|ui| {
        ui.label(look.i18n.tr("vc-folder-label"));
        let spec = TextFieldSpec {
            id: "vc-folder",
            label: &look.i18n.tr("vc-folder-label"),
            hint: &look.i18n.tr("vc-folder-hint"),
            kind: TextKind::Single,
            invalid: false,
            enabled: !locked,
            width: 300.0,
        };
        text_field(ui, look.theme, &spec, &mut form.folder);
        let pick = button(
            ui,
            look.theme,
            "vc-folder-browse",
            &look.i18n.tr("vc-folder-browse"),
            ButtonVariant::Default,
            false,
            !locked,
        );
        // A cancelled picker keeps the old folder
        if pick.clicked()
            && let Some(path) = host.pick(PickKind::Folder)
        {
            form.folder = path;
        }
    });
    ui.horizontal(|ui| {
        ui.label(look.i18n.tr("vc-name-label"));
        let spec = TextFieldSpec {
            id: "vc-name",
            label: &look.i18n.tr("vc-name-label"),
            hint: "video-output",
            kind: TextKind::Single,
            invalid: false,
            enabled: !locked,
            width: 300.0,
        };
        text_field(ui, look.theme, &spec, &mut form.name);
    });
    let path = ui.label(form.output());
    sx_ui_kit::a11y::annotate(ui.ctx(), &path, "vc-output-path");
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

/// The status line and, while running, the progress bar.
fn render_status(ui: &mut Ui, look: &Look<'_>, form: &ConverterUi, job: &JobView) {
    // The bar shows only while a job runs
    if job.is_running() {
        progress_bar(
            ui,
            look.theme,
            "vc-progress",
            Some(job.progress as f32 / 100.0),
            300.0,
        );
    }
    let (key, args) = form.status_key(job);
    let args: Vec<(&str, MessageArg)> = args.into_iter().map(|(k, v)| (k, MessageArg::Text(v))).collect();
    let text = look.i18n.tr_args(key, &args, None);
    let label = ui.label(text);
    sx_ui_kit::a11y::annotate(ui.ctx(), &label, "vc-status");
}

/// Start or Stop.
fn render_action(ui: &mut Ui, look: &Look<'_>, form: &ConverterUi, job: &JobView, out: &mut Vec<VideoCmd>) {
    let running = job.is_running();
    let output = form.output();
    let can_start = can_start_conversion(&form.input, &output, running);
    // Branch on the current state
    let (id, key, enabled) = if running {
        ("vc-stop", "vc-stop", true)
    } else {
        ("vc-start", "vc-start", can_start)
    };
    let response = button(
        ui,
        look.theme,
        id,
        &look.i18n.tr(key),
        ButtonVariant::Default,
        false,
        enabled,
    );
    // The click starts or stops through the kernel
    if response.clicked() {
        out.push(action_command(form, running, output));
    }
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
    ui.vertical(|ui| {
        render_input(ui, look, form, host, locked);
        render_codec(ui, look, form, locked);
        render_quality(ui, look, form, locked);
        render_output(ui, look, form, host, locked);
        render_status(ui, look, form, job);
        render_action(ui, look, form, job, &mut out);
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
        let commands = egui::CentralPanel::default()
            .show(ui, |ui| render_window(ui, &look, &mut self.form, &job, &*host))
            .inner;
        // Progress arrives from the kernel while a job runs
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
        let opens = view.get::<VideoState>().map_or(0, |s| s.converter_opens);
        // The job's request opens the window once; otherwise the user decides
        if opens > self.seen_opens.swap(opens, std::sync::atomic::Ordering::SeqCst) {
            Some(true)
        } else {
            None
        }
    }
}
