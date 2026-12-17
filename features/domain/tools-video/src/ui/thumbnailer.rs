//! The video thumbnailer window (S-TOOL-16).
//!
//! Original: `VideoThumbnailerWindow`. Ported from: `$TS packages/ui-dom/src/tools/video-thumbnailer/video-thumbnailer-window.tsx`.

use super::host::{PickKind, VideoHost};
use super::parts::{How, measure_push, render_absent, render_failure, render_push, render_small};
use super::{Look, VideoCmd};
use crate::video_tools::state::{JobView, VideoState};
use egui::{Align, Layout, Pos2, Rect, Sense, Ui, UiBuilder, vec2};
use serde_json::json;
use std::sync::Arc;
use sx_contracts::message::MessageArg;
use sx_kernel::ReadView;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_tools_data::video::{
    LimitKey, ThumbnailLocation, VideoThumbnailOptions, can_create_thumbnails, clamp_thumbnail_value,
};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::{
    CardActionSpec, NumberFieldSpec, Pane, SelectOption, SelectSpec, TextFieldSpec, TextKind, ToggleKind,
    ToolPart, ToolSpec, card_action, hint_label, number_field, progress_bar, select, switch_row, text_field,
    toggle, tool_frame, tool_row,
};

/// The one column of the window (`.p20.v.g12`).
const MAIN: Pane = Pane {
    width: 0.0,
    pad: 20,
    gap: 12.0,
};
/// The gap between the cells of a grid of cards or checkboxes (`.grid { gap: 8px }`).
const GRID_GAP: f32 = 8.0;
/// The gaps between the number boxes of the sheet (`.tool-sheet-grid { gap: 10px 24px }`).
const SHEET_GAP: (f32, f32) = (10.0, 24.0);
/// The width of a number box (`.w-sm`).
const SM_WIDTH: f32 = 110.0;
/// The width of the format box (`.w-md`).
const MD_WIDTH: f32 = 170.0;
/// The width of the location box (`.w-lg`).
const LG_WIDTH: f32 = 260.0;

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

/// One number box of the window: its id (also the key of its label), the limits and the unit.
struct Count {
    /// The id of the box and the key of its label.
    id: &'static str,
    /// The limit the kernel clamps the value to.
    limit: LimitKey,
    /// The smallest and the largest value the box takes.
    range: (f64, f64),
    /// The unit written inside the box.
    suffix: Option<&'static str>,
}

/// The number of thumbnails.
const COUNT: Count = Count {
    id: "vth-count",
    limit: LimitKey::ThumbnailCount,
    range: (1.0, 100.0),
    suffix: None,
};
/// The width the thumbnails are scaled to.
const MAX_WIDTH: Count = Count {
    id: "vth-max-width",
    limit: LimitKey::MaxThumbnailWidth,
    range: (0.0, 10000.0),
    suffix: Some("px"),
};
/// The columns of the sheet.
const COLUMNS: Count = Count {
    id: "vth-columns",
    limit: LimitKey::ColumnCount,
    range: (1.0, 20.0),
    suffix: None,
};
/// The outer padding of the sheet.
const PADDING: Count = Count {
    id: "vth-padding",
    limit: LimitKey::Padding,
    range: (0.0, 500.0),
    suffix: None,
};
/// The space between the thumbnails of the sheet.
const SPACING: Count = Count {
    id: "vth-spacing",
    limit: LimitKey::Spacing,
    range: (0.0, 500.0),
    suffix: None,
};

/// A number option as a clamped whole number, in a row with its label.
fn render_count(ui: &mut Ui, look: &Look<'_>, count: &Count, value: &mut u32) {
    // The box and its label are named by the same words
    let label = look.i18n.tr(count.id);
    let spec = NumberFieldSpec {
        id: count.id,
        label: &label,
        min: count.range.0,
        max: count.range.1,
        step: 1.0,
        enabled: true,
        width: SM_WIDTH,
        suffix: count.suffix,
    };
    let mut v = f64::from(*value);
    tool_row(ui, look.theme, &label, |ui| {
        number_field(ui, look.theme, &spec, &mut v)
    });
    *value = clamp_thumbnail_value(count.limit, v);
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

/// A box with its Browse button: the ids, the label's key and the hint of the empty box.
struct Browse {
    /// The id of the box.
    id: &'static str,
    /// The id of the button.
    button: &'static str,
    /// The key of the button's words.
    button_key: &'static str,
    /// The key of the hint of the empty box, if it has one.
    hint_key: Option<&'static str>,
}

/// The video's box and button.
const VIDEO: Browse = Browse {
    id: "vth-video",
    button: "vth-browse",
    button_key: "vth-browse",
    hint_key: None,
};
/// The custom folder's box and button.
const FOLDER: Browse = Browse {
    id: "vth-folder",
    button: "vth-folder-browse",
    button_key: "vth-folder-browse",
    hint_key: Some("vth-folder-hint"),
};

/// A row of a label, a box that takes the room and a small Browse button; true when the button was clicked.
fn render_browse(ui: &mut Ui, look: &Look<'_>, browse: &Browse, text: &mut String) -> bool {
    let label = look.i18n.tr(browse.id);
    let hint = browse.hint_key.map(|key| look.i18n.tr(key)).unwrap_or_default();
    tool_row(ui, look.theme, &label, |ui| {
        ui.horizontal(|ui| {
            // The button keeps its own width; the box takes what is left of the row
            let button = (browse.button, browse.button_key);
            let room = ui.available_width() - measure_push(ui, look, button, None, How::small(true));
            let spec = TextFieldSpec {
                id: browse.id,
                label: &label,
                hint: &hint,
                kind: TextKind::Single,
                invalid: false,
                enabled: true,
                width: (room - ui.spacing().item_spacing.x).max(0.0),
            };
            text_field(ui, look.theme, &spec, text);
            render_push(ui, look, button, None, How::small(true))
        })
        .inner
    })
}

/// The video row.
fn render_video(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi, host: &dyn VideoHost) {
    let browse = render_browse(ui, look, &VIDEO, &mut form.video);
    // A cancelled picker keeps the old video
    if browse && let Some(path) = host.pick(PickKind::Video) {
        form.video = path;
    }
}

/// The format row: the combo of the image formats.
fn render_format(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi) {
    let label = look.i18n.tr("vth-format");
    let options: Vec<SelectOption<'_>> = FORMATS
        .iter()
        .map(|l| SelectOption {
            label: l,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id: "vth-format",
        label: &label,
        options: &options,
        placeholder: "",
        enabled: true,
        width: MD_WIDTH,
    };
    let mut selected = Some(form.format_index());
    tool_row(ui, look.theme, &label, |ui| {
        select(ui, look.theme, &spec, &mut selected)
    });
    // A picked format is stored by name
    if let Some(i) = selected {
        form.options.image_format = FORMATS[i.min(FORMATS.len() - 1)].to_owned();
    }
}

/// The suffix row: a box as wide as the card.
fn render_suffix(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi) {
    let label = look.i18n.tr("vth-suffix");
    tool_row(ui, look.theme, &label, |ui| {
        let spec = TextFieldSpec {
            id: "vth-suffix",
            label: &label,
            hint: "",
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: ui.available_width(),
        };
        text_field(ui, look.theme, &spec, &mut form.options.filename_suffix)
    });
}

/// The rows of the Thumbnails card.
fn render_thumbnails(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi) {
    // The rows follow the old card: count, format, width with its hint, suffix and the random frame box
    render_count(ui, look, &COUNT, &mut form.options.thumbnail_count);
    render_format(ui, look, form);
    render_count(ui, look, &MAX_WIDTH, &mut form.options.max_thumbnail_width);
    hint_label(ui, look.theme, &look.i18n.tr("vth-max-width-hint"));
    render_suffix(ui, look, form);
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
    let browse = render_browse(ui, look, &FOLDER, &mut form.options.custom_output_directory);
    // A cancelled picker keeps the old folder
    if browse && let Some(path) = host.pick(PickKind::Folder) {
        form.options.custom_output_directory = path;
    }
}

/// The location row: the combo of the places the thumbnails go to.
fn render_location(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi) {
    let label = look.i18n.tr("vth-location");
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
        label: &label,
        options: &options,
        placeholder: "",
        enabled: true,
        width: LG_WIDTH,
    };
    let mut selected = Some(form.location_index());
    tool_row(ui, look.theme, &label, |ui| {
        select(ui, look.theme, &spec, &mut selected)
    });
    // A picked location is stored
    if let Some(i) = selected {
        form.options.output_location = LOCATIONS[i.min(LOCATIONS.len() - 1)];
    }
}

/// The rows of the Output card: the location, the custom folder and the two checkboxes.
fn render_output(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi, host: &dyn VideoHost) {
    render_location(ui, look, form);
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

/// Two cells side by side, each half of the row less the gap between them (`.grid.cols2`).
struct Columns {
    /// Where the row starts.
    origin: Pos2,
    /// The width of one cell.
    width: f32,
    /// The space between the cells.
    gap: f32,
}

impl Columns {
    /// The two cells of the row that starts at the cursor.
    fn new(ui: &Ui, gap: f32) -> Self {
        Self {
            origin: ui.cursor().min,
            width: ((ui.available_width() - gap) / 2.0).max(0.0),
            gap,
        }
    }

    /// Draws `add` in the cell `index` (0 or 1); returns what it returned and how high it is.
    fn cell<R>(&self, ui: &mut Ui, index: usize, add: impl FnOnce(&mut Ui) -> R) -> (R, f32) {
        // The cell starts after the cells before it and their gaps
        let left = self.origin.x + index as f32 * (self.width + self.gap);
        let area = Rect::from_min_size(Pos2::new(left, self.origin.y), vec2(self.width, 0.0));
        let builder = UiBuilder::new()
            .id_salt(("vth-cell", index))
            .max_rect(area)
            .layout(Layout::top_down(Align::Min));
        let mut cell = ui.new_child(builder);
        let result = add(&mut cell);
        (result, cell.min_rect().height())
    }

    /// Takes the room of the row, as high as its higher cell.
    fn finish(&self, ui: &mut Ui, high: f32) {
        let size = vec2(2.0 * self.width + self.gap, high);
        ui.allocate_rect(Rect::from_min_size(self.origin, size), Sense::hover());
    }
}

/// Draws two cells side by side; the row is as high as the higher one.
fn render_pair(ui: &mut Ui, gap: f32, (left, right): (impl FnOnce(&mut Ui), impl FnOnce(&mut Ui))) {
    let columns = Columns::new(ui, gap);
    let ((), first) = columns.cell(ui, 0, left);
    let ((), second) = columns.cell(ui, 1, right);
    columns.finish(ui, first.max(second));
}

/// One card of the window, its glyph beside its title; returns what the body returned.
fn render_section<R>(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, key, icon): (&str, &str, Icon),
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    let title = look.i18n.tr(key);
    let head = CardActionSpec {
        id,
        title: &title,
        icon: Some(icon),
    };
    card_action(ui, look.theme, &head, |_| {}, body).inner.1
}

/// The Thumbnails and Output cards side by side, the Output card as high as the other (a grid row stretches its cells).
fn render_cards(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi, host: &dyn VideoHost) {
    let columns = Columns::new(ui, GRID_GAP);
    // The Thumbnails card is the higher one: it says how high its content is
    let thumbnails = ("vth-card-thumbnails", "vth-thumbnails", Icon::Images);
    let (content, first) = columns.cell(ui, 0, |ui| {
        render_section(ui, look, thumbnails, |ui| {
            render_thumbnails(ui, look, form);
            ui.min_rect().height()
        })
    });
    // The Output card takes that height
    let output = ("vth-card-output", "vth-output", Icon::Download);
    let ((), second) = columns.cell(ui, 1, |ui| {
        render_section(ui, look, output, |ui| {
            // Down to the height of the first card's content, counted from the top of this one
            let top = ui.min_rect().top();
            ui.expand_to_include_y(top + content);
            render_output(ui, look, form, host);
        });
    });
    columns.finish(ui, first.max(second));
}

/// The number boxes of the sheet: Columns and Outer padding side by side, Thumbnail spacing under them.
fn render_sheet_counts(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi) {
    let o = &mut form.options;
    // The rows are 10 px apart and the columns 24 px
    ui.spacing_mut().item_spacing.y = SHEET_GAP.0;
    render_pair(
        ui,
        SHEET_GAP.1,
        (
            |ui: &mut Ui| render_count(ui, look, &COLUMNS, &mut o.column_count),
            |ui: &mut Ui| render_count(ui, look, &PADDING, &mut o.padding),
        ),
    );
    render_pair(
        ui,
        SHEET_GAP.1,
        (
            |ui: &mut Ui| render_count(ui, look, &SPACING, &mut o.spacing),
            |_: &mut Ui| {},
        ),
    );
}

/// The checkboxes of the sheet, two to a row.
fn render_sheet_checks(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi) {
    let o = &mut form.options;
    // The rows are 8 px apart
    ui.spacing_mut().item_spacing.y = GRID_GAP;
    render_pair(
        ui,
        GRID_GAP,
        (
            |ui: &mut Ui| render_check(ui, look, "vth-info", "vth-info", &mut o.add_video_info),
            |ui: &mut Ui| render_check(ui, look, "vth-timestamp", "vth-timestamp", &mut o.add_timestamp),
        ),
    );
    render_pair(
        ui,
        GRID_GAP,
        (
            |ui: &mut Ui| render_check(ui, look, "vth-shadow", "vth-shadow", &mut o.draw_shadow),
            |ui: &mut Ui| render_check(ui, look, "vth-border", "vth-border", &mut o.draw_border),
        ),
    );
    render_pair(
        ui,
        GRID_GAP,
        (
            |ui: &mut Ui| render_check(ui, look, "vth-keep", "vth-keep", &mut o.keep_screenshots),
            |_: &mut Ui| {},
        ),
    );
}

/// The sheet options.
fn render_sheet(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi) {
    // Each part sets its own row gap, which ends with it
    let group = ui.vertical(|ui| {
        ui.scope(|ui| render_sheet_counts(ui, look, form));
        ui.scope(|ui| render_sheet_checks(ui, look, form));
    });
    sx_ui_kit::a11y::annotate(ui.ctx(), &group.response, "vth-sheet-options");
}

/// The contact sheet card: the switch row and, while it is on, the sheet options.
fn render_combine(ui: &mut Ui, look: &Look<'_>, form: &mut ThumbnailerUi) {
    let sheet = ("vth-card-sheet", "vth-sheet", Icon::LayoutGrid);
    render_section(ui, look, sheet, |ui| {
        let label = look.i18n.tr("vth-combine");
        switch_row(
            ui,
            look.theme,
            "vth-combine",
            &label,
            &mut form.options.combine_screenshots,
            true,
        );
        // The sheet options appear only while combining
        if form.options.combine_screenshots {
            render_sheet(ui, look, form);
        }
    });
}

/// The bar of a running job, as wide as the column.
fn render_progress(ui: &mut Ui, look: &Look<'_>, job: &JobView) {
    let width = ui.available_width();
    progress_bar(
        ui,
        look.theme,
        "vth-progress",
        Some(job.progress as f32 / 100.0),
        width,
    );
}

/// The bar of a running job and the status line: a failure reads as an error, anything else as quiet text.
fn render_status(ui: &mut Ui, look: &Look<'_>, job: &JobView) {
    // The bar shows only while thumbnails are being made
    if job.is_running() {
        render_progress(ui, look, job);
    }
    let (key, args) = ThumbnailerUi::status_key(job);
    let args: Vec<(&str, MessageArg)> = args.into_iter().map(|(k, v)| (k, MessageArg::Text(v))).collect();
    let text = look.i18n.tr_args(key, &args, None);
    // A failed job draws the kit's error line; a job with nothing to say leaves no line at all
    match (matches!(job.status, "failed" | "noffmpeg"), text.is_empty()) {
        (true, _) => render_failure(ui, look.theme, "vth-status", &text),
        (false, true) => render_absent(ui, "vth-status"),
        (false, false) => render_small(ui, "vth-status", &text, look.theme.palette().text_secondary),
    }
}

/// Create, at the right end of the window.
fn render_create(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut ThumbnailerUi,
    (job, host): (&JobView, &dyn VideoHost),
    out: &mut Vec<VideoCmd>,
) {
    let enabled = form.can_create(job.is_running());
    let create = ("vth-create", "vth-create");
    let clicked = ui
        .with_layout(Layout::right_to_left(Align::Min), |ui| {
            render_push(ui, look, create, Some(Icon::Images), How::accent(enabled))
        })
        .inner;
    // The click sends the form
    if clicked {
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

/// The column: the video, the two cards, the contact sheet, the status and Create.
fn render_column(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut ThumbnailerUi,
    (job, host): (&JobView, &dyn VideoHost),
    out: &mut Vec<VideoCmd>,
) {
    // Top to bottom as the old window
    render_video(ui, look, form, host);
    render_cards(ui, look, form, host);
    render_combine(ui, look, form);
    render_status(ui, look, job);
    render_create(ui, look, form, (job, host), out);
}

/// The whole window.
pub fn render_window(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut ThumbnailerUi,
    job: &JobView,
    host: &dyn VideoHost,
) -> Vec<VideoCmd> {
    let mut out = Vec::new();
    // One column under the shell's frame, scrolled when it is taller than the window
    let spec = ToolSpec {
        id: "vth",
        toolbar: None,
        left: None,
        right: None,
        footer: false,
        main: MAIN,
    };
    tool_frame(ui, look.theme, &spec, |ui, part| {
        // Only the middle part is used
        if part == ToolPart::Centre {
            render_column(ui, look, form, (job, host), &mut out);
        }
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
        // The tool frame draws its own margins, panels and scroll, straight on the window's area
        let commands = render_window(ui, &look, &mut self.form, &job, &*host);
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
