//! The video thumbnailer window (S-TOOL-16).
//!
//! Original: `VideoThumbnailerWindow`. Ported from: `$TS packages/ui-dom/src/tools/video-thumbnailer/video-thumbnailer-window.tsx`.

use super::host::{PickKind, VideoHost};
use super::{Look, VideoCmd};
use crate::video_tools::state::{JobView, VideoState};
use egui::Ui;
use serde_json::json;
use std::sync::Arc;
use sx_contracts::message::MessageArg;
use sx_kernel::ReadView;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_tools_data::video::{
    LimitKey, ThumbnailLocation, VideoThumbnailOptions, can_create_thumbnails, clamp_thumbnail_value,
};
use sx_ui_kit::widgets::{
    ButtonVariant, NumberFieldSpec, SelectOption, SelectSpec, TextFieldSpec, TextKind, ToggleKind, button,
    number_field, select, text_field, toggle,
};

/// The image formats of the combo.
pub const FORMATS: [&str; 4] = ["PNG", "JPEG", "GIF", "BMP"];
/// The locations of the combo, in the order of [`location_of`].
const LOCATIONS: [ThumbnailLocation; 3] = [
    ThumbnailLocation::DefaultFolder,
    ThumbnailLocation::ParentFolder,
    ThumbnailLocation::CustomFolder,
];

/// The form: the video and every option.
#[derive(Clone, Debug, PartialEq)]
pub struct ThumbnailerUi {
    /// The chosen video.
    pub video: String,
    /// The options (saved when they change).
    pub options: VideoThumbnailOptions,
    /// What was last handed to the host.
    pub saved: Option<(VideoThumbnailOptions, String)>,
    /// The newest run whose folder was already shown.
    pub revealed: u64,
}

impl ThumbnailerUi {
    /// A form over the stored options and an optional starting video.
    pub fn new(options: VideoThumbnailOptions, video: Option<String>) -> Self {
        Self {
            video: video.unwrap_or_default(),
            saved: Some((options.clone(), String::new())),
            options,
            revealed: 0,
        }
    }

    /// Shows the options the app keeps now (the settings may have been read after the window was built). They are not
    /// an edit of the user's, so they are not handed back to the host.
    pub fn reload(&mut self, options: VideoThumbnailOptions) {
        self.saved = Some((options.clone(), self.video.clone()));
        self.options = options;
    }

    /// The index of the current location in the combo.
    pub fn location_index(&self) -> usize {
        LOCATIONS
            .iter()
            .position(|l| *l == self.options.output_location)
            .unwrap_or(0)
    }

    /// The index of the current format in the combo.
    pub fn format_index(&self) -> usize {
        FORMATS
            .iter()
            .position(|f| f.eq_ignore_ascii_case(&self.options.image_format))
            .unwrap_or(0)
    }

    /// Whether Create works now.
    pub fn can_create(&self, running: bool) -> bool {
        can_create_thumbnails(&self.video, &self.options, running)
    }

    /// The command of Create, with the screenshots folder the host reports now. The original sets
    /// `DefaultOutputDirectory` to that folder whenever the tool opens; this window is built once at start-up, before the
    /// settings are applied, so the folder is asked for again at the moment of the click.
    pub fn create_command_for(&mut self, host: &dyn VideoHost) -> VideoCmd {
        self.options.default_output_directory = host.thumbnail_options().default_output_directory;
        self.create_command()
    }

    /// The command of Create.
    pub fn create_command(&self) -> VideoCmd {
        let o = &self.options;
        // Pick the case of the value
        let location = match o.output_location {
            ThumbnailLocation::DefaultFolder => "default",
            ThumbnailLocation::ParentFolder => "parent",
            ThumbnailLocation::CustomFolder => "custom",
        };
        VideoCmd::new(
            "video_tools.thumbnails",
            json!({
                "path": self.video,
                "location": location,
                "customFolder": o.custom_output_directory,
                "defaultFolder": o.default_output_directory,
                "format": o.image_format,
                "count": o.thumbnail_count,
                "combine": o.combine_screenshots,
                "keepFrames": o.keep_screenshots,
                "addInfo": o.add_video_info,
                "addTimestamp": o.add_timestamp,
                "randomFrame": o.random_frame,
            }),
        )
    }

    /// The status key and its arguments.
    pub fn status_key(job: &JobView) -> (&'static str, Vec<(&'static str, String)>) {
        // One message per job state; an untouched form says nothing
        match job.status {
            "running" | "stopping" => ("vth-status-running", vec![]),
            "done" => ("vth-status-created", vec![("count", job.files.len().to_string())]),
            "failed" => (
                "vth-status-failed",
                vec![("message", job.message.clone().unwrap_or_default())],
            ),
            "stopped" | "cancelled" => ("vth-status-cancelled", vec![]),
            "noffmpeg" => ("vth-status-noffmpeg", vec![]),
            _ => ("vth-status-idle", vec![]),
        }
    }
}

/// A number option as a clamped whole number.
#[allow(clippy::too_many_arguments)] // one box needs its id, spec bounds and sinks
fn render_count(
    ui: &mut Ui,
    look: &Look<'_>,
    id: &str,
    label_key: &str,
    key: LimitKey,
    min: f64,
    max: f64,
    value: &mut u32,
) {
    // Set up the pieces used below
    let label = look.i18n.tr(label_key);
    let spec = NumberFieldSpec {
        id,
        label: &label,
        min,
        max,
        step: 1.0,
        enabled: true,
        width: 140.0,
        suffix: None,
    };
    let mut v = f64::from(*value);
    ui.horizontal(|ui| {
        ui.label(&label);
        number_field(ui, look.theme, &spec, &mut v);
    });
    *value = clamp_thumbnail_value(key, v);
}

/// A checkbox of the options.
fn render_check(ui: &mut Ui, look: &Look<'_>, id: &str, key: &str, value: &mut bool) {
    toggle(
        ui,
        look.theme,
        id,
        &look.i18n.tr(key),
        value,
        ToggleKind::Checkbox,
        true,
    );
}

/// The video row.
fn render_video(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi, host: &dyn VideoHost) {
    ui.horizontal(|ui| {
        ui.label(look.i18n.tr("vth-video"));
        let mut shown = form.video.clone();
        let spec = TextFieldSpec {
            id: "vth-video",
            label: &look.i18n.tr("vth-video"),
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
            "vth-browse",
            &look.i18n.tr("vth-browse"),
            ButtonVariant::Default,
            false,
            true,
        );
        // A cancelled picker keeps the old video
        if browse.clicked()
            && let Some(path) = host.pick(PickKind::Video)
        {
            form.video = path;
        }
    });
}

/// The format, count, width and suffix.
fn render_basics(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi) {
    // Set up the pieces used below
    render_count(
        ui,
        look,
        "vth-count",
        "vth-count",
        LimitKey::ThumbnailCount,
        1.0,
        100.0,
        &mut form.options.thumbnail_count,
    );
    let labels = FORMATS;
    let options: Vec<SelectOption<'_>> = labels
        .iter()
        .map(|l| SelectOption {
            label: l,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id: "vth-format",
        label: &look.i18n.tr("vth-format"),
        options: &options,
        placeholder: "",
        enabled: true,
        width: 160.0,
    };
    let mut selected = Some(form.format_index());
    ui.horizontal(|ui| {
        ui.label(look.i18n.tr("vth-format"));
        select(ui, look.theme, &spec, &mut selected);
    });
    // A picked format is stored by name
    if let Some(i) = selected {
        form.options.image_format = FORMATS[i.min(FORMATS.len() - 1)].to_owned();
    }
    render_count(
        ui,
        look,
        "vth-max-width",
        "vth-max-width",
        LimitKey::MaxThumbnailWidth,
        0.0,
        10000.0,
        &mut form.options.max_thumbnail_width,
    );
    ui.horizontal(|ui| {
        ui.label(look.i18n.tr("vth-suffix"));
        let spec = TextFieldSpec {
            id: "vth-suffix",
            label: &look.i18n.tr("vth-suffix"),
            hint: "",
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: 200.0,
        };
        text_field(ui, look.theme, &spec, &mut form.options.filename_suffix);
    });
    render_check(
        ui,
        look,
        "vth-random",
        "vth-random",
        &mut form.options.random_frame,
    );
}

/// The custom folder box and its Browse button.
fn render_folder(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi, host: &dyn VideoHost) {
    ui.horizontal(|ui| {
        let spec = TextFieldSpec {
            id: "vth-folder",
            label: &look.i18n.tr("vth-folder"),
            hint: &look.i18n.tr("vth-folder-hint"),
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: 300.0,
        };
        text_field(ui, look.theme, &spec, &mut form.options.custom_output_directory);
        let pick = button(
            ui,
            look.theme,
            "vth-folder-browse",
            &look.i18n.tr("vth-folder-browse"),
            ButtonVariant::Default,
            false,
            true,
        );
        // A cancelled picker keeps the old folder
        if pick.clicked()
            && let Some(path) = host.pick(PickKind::Folder)
        {
            form.options.custom_output_directory = path;
        }
    });
}

/// The location combo, the custom folder and the two checkboxes.
fn render_output(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi, host: &dyn VideoHost) {
    let labels = [
        look.i18n.tr("vth-loc-default"),
        look.i18n.tr("vth-loc-parent"),
        look.i18n.tr("vth-loc-custom"),
    ];
    let options: Vec<SelectOption<'_>> = labels
        .iter()
        .map(|l| SelectOption {
            label: l,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id: "vth-location",
        label: &look.i18n.tr("vth-location"),
        options: &options,
        placeholder: "",
        enabled: true,
        width: 260.0,
    };
    let mut selected = Some(form.location_index());
    ui.horizontal(|ui| {
        ui.label(look.i18n.tr("vth-location"));
        select(ui, look.theme, &spec, &mut selected);
    });
    // A picked location is stored
    if let Some(i) = selected {
        form.options.output_location = LOCATIONS[i.min(LOCATIONS.len() - 1)];
    }
    // The folder box exists only for the custom location
    if form.options.output_location == ThumbnailLocation::CustomFolder {
        render_folder(ui, look, form, host);
    }
    render_check(
        ui,
        look,
        "vth-upload",
        "vth-upload",
        &mut form.options.upload_thumbnails,
    );
    render_check(
        ui,
        look,
        "vth-open-folder",
        "vth-open-folder",
        &mut form.options.open_directory,
    );
}

/// The sheet options.
fn render_sheet(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi) {
    // Set up the pieces used below
    let group = ui.group(|ui| {
        let o = &mut form.options;
        render_count(
            ui,
            look,
            "vth-columns",
            "vth-columns",
            LimitKey::ColumnCount,
            1.0,
            20.0,
            &mut o.column_count,
        );
        render_count(
            ui,
            look,
            "vth-padding",
            "vth-padding",
            LimitKey::Padding,
            0.0,
            500.0,
            &mut o.padding,
        );
        render_count(
            ui,
            look,
            "vth-spacing",
            "vth-spacing",
            LimitKey::Spacing,
            0.0,
            500.0,
            &mut o.spacing,
        );
        render_check(ui, look, "vth-keep", "vth-keep", &mut o.keep_screenshots);
        render_check(ui, look, "vth-info", "vth-info", &mut o.add_video_info);
        render_check(ui, look, "vth-timestamp", "vth-timestamp", &mut o.add_timestamp);
        render_check(ui, look, "vth-shadow", "vth-shadow", &mut o.draw_shadow);
        render_check(ui, look, "vth-border", "vth-border", &mut o.draw_border);
    });
    sx_ui_kit::a11y::annotate(ui.ctx(), &group.response, "vth-sheet-options");
}

/// The combine checkbox and, while it is on, the sheet options.
fn render_combine(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi) {
    render_check(
        ui,
        look,
        "vth-combine",
        "vth-combine",
        &mut form.options.combine_screenshots,
    );
    // The sheet options appear only while combining
    if form.options.combine_screenshots {
        render_sheet(ui, look, form);
    }
}

/// Status line and Create.
fn render_footer(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut ThumbnailerUi,
    job: &JobView,
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    let (key, args) = ThumbnailerUi::status_key(job);
    let args: Vec<(&str, MessageArg)> = args.into_iter().map(|(k, v)| (k, MessageArg::Text(v))).collect();
    let status = ui.label(look.i18n.tr_args(key, &args, None));
    sx_ui_kit::a11y::annotate(ui.ctx(), &status, "vth-status");
    let enabled = form.can_create(job.is_running());
    let create = button(
        ui,
        look.theme,
        "vth-create",
        &look.i18n.tr("vth-create"),
        ButtonVariant::Default,
        false,
        enabled,
    );
    // The click sends the form
    if create.clicked() {
        out.push(form.create_command_for(host));
    }
}

/// Hands changed options to the host and shows the folder of a finished run.
fn render_sync(form: &mut ThumbnailerUi, job: &JobView, host: &dyn VideoHost) {
    let now = (form.options.clone(), form.video.clone());
    // Only a change is saved
    if form.saved.as_ref() != Some(&now) {
        host.save_thumbnail_options(&now.0, &now.1);
        form.saved = Some(now);
    }
    // A newer finished run opens its folder once, when the box is ticked
    if job.status == "done" && job.generation > form.revealed {
        form.revealed = job.generation;
        // The first file stands for the folder
        if let (true, Some(file)) = (form.options.open_directory, job.files.first()) {
            host.reveal(file);
        }
    }
}

/// The whole window.
pub fn render_window(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut ThumbnailerUi,
    job: &JobView,
    host: &dyn VideoHost,
) -> Vec<VideoCmd> {
    // Set up the pieces used below
    let mut out = Vec::new();
    ui.vertical(|ui| {
        render_video(ui, look, form, host);
        render_basics(ui, look, form);
        render_output(ui, look, form, host);
        render_combine(ui, look, form);
        render_footer(ui, look, form, job, host, &mut out);
    });
    render_sync(form, job, host);
    out
}

/// The shell content of the thumbnailer window.
pub struct VideoThumbnailerWindow {
    seen_opens: std::sync::atomic::AtomicU64,
    /// Set when the window was opened again: the next frame shows the options the host keeps now.
    reload: std::sync::atomic::AtomicBool,
    host: Arc<dyn VideoHost>,
    form: ThumbnailerUi,
}

impl VideoThumbnailerWindow {
    /// A window over the host, starting from its stored options.
    pub fn new(host: Arc<dyn VideoHost>) -> Self {
        let form = ThumbnailerUi::new(host.thumbnail_options(), None);
        Self {
            seen_opens: std::sync::atomic::AtomicU64::new(0),
            reload: std::sync::atomic::AtomicBool::new(false),
            host,
            form,
        }
    }
}

impl WindowContent for VideoThumbnailerWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let job = cx
            .view
            .get::<VideoState>()
            .map(|s| s.thumbnailer.clone())
            .unwrap_or_default();
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let host = Arc::clone(&self.host);
        // An opening since the last frame shows the options the app keeps now, as the original reads them when the tool opens
        if self.reload.swap(false, std::sync::atomic::Ordering::SeqCst) {
            self.form.reload(host.thumbnail_options());
        }
        let commands = egui::CentralPanel::default()
            .show(ui, |ui| {
                // A form taller than the window scrolls
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| render_window(ui, &look, &mut self.form, &job, &*host))
                    .inner
            })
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
        let opens = view.get::<VideoState>().map_or(0, |s| s.thumbnailer_opens);
        // The job's request opens the window once; otherwise the user decides
        if opens > self.seen_opens.swap(opens, std::sync::atomic::Ordering::SeqCst) {
            // The window shows the kept options when it is next drawn
            self.reload.store(true, std::sync::atomic::Ordering::SeqCst);
            Some(true)
        } else {
            None
        }
    }
}
