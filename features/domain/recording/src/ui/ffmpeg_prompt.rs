//! The FFmpeg missing prompt (S-NEW-06) and the file downloader (S-COM-09).
//!
//! Original: `FFmpegDownloader` form and `DownloaderForm`. Ported from: `$TS packages/ui-dom/src/tools/ffmpeg/ffmpeg-windows.tsx`.

use super::render::Look;
use egui::{Align, Layout, RichText, Ui, vec2};
use sx_contracts::message::MessageArg;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::H_MD;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, DialogHead, DialogWindowSpec, HeadTile, TileTone, button_ex, dialog_window,
    progress_bar,
};

/// What the prompt answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptAnswer {
    /// Download the managed build.
    Download,
    /// Pick an existing FFmpeg.
    Choose,
    /// Give up.
    Cancel,
}

/// What the prompt shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptView {
    /// Why the last attempt failed; empty the first time.
    pub problem: String,
    /// Download size in MB; `None` when no build exists for this system.
    pub size_mb: Option<u32>,
    /// The licence of the build.
    pub licence: String,
}

/// The size and the line height of the explanation (`.dlg-body` text: 13 px on an 18 px line).
const TEXT_SIZE: f32 = 13.0;
/// The line height of the explanation.
const TEXT_LINE: f32 = 18.0;

/// The prompt as the old window: the dialog window with its film tile and the title, the explanation (and the reason of a failure) in the body and the
/// footer buttons. Returns the answer in the frame the user gave it; Escape cancels.
pub fn render_prompt(ui: &mut Ui, look: &Look<'_>, view: &PromptView) -> Option<PromptAnswer> {
    // Steps: the dialog window around the head, the body and the footer, then the answer of the footer or of Escape
    let title = look.i18n.tr("ffmpeg-title");
    let spec = DialogWindowSpec {
        id: "s-new-06",
        title: &title,
        head: Some(DialogHead {
            text: &title,
            text_id: Some("ffmpeg-title"),
            subtitle: None,
            tile: Some(HeadTile {
                icon: Icon::Film,
                tone: TileTone::Accent,
                id: Some("ffmpeg-icon"),
                label: "film",
            }),
        }),
        dismissable: true,
        footer: true,
    };
    let outcome = dialog_window(
        ui,
        look.theme,
        &spec,
        |ui, _| {
            render_prompt_text(ui, look, view);
            render_prompt_problem(ui, look, view);
        },
        |ui, _| render_prompt_buttons(ui, look, view),
    );
    // A button of the footer answers first, then Escape
    outcome
        .foot
        .flatten()
        .or(outcome.cancelled.then_some(PromptAnswer::Cancel))
}

/// The explanation with the size and the licence: 13 px on 18 px lines in the text colour, wrapped at the body's width.
fn render_prompt_text(ui: &mut Ui, look: &Look<'_>, view: &PromptView) {
    // The text with its size and licence filled in, then drawn as one wrapped label
    let size = format!("{} MB", view.size_mb.unwrap_or(0));
    let text = look.i18n.tr_args(
        "ffmpeg-text",
        &[
            ("size", MessageArg::Text(size)),
            ("licence", MessageArg::Text(view.licence.clone())),
        ],
        None,
    );
    let rich = RichText::new(text)
        .size(TEXT_SIZE)
        .line_height(Some(TEXT_LINE))
        .color(look.theme.palette().text);
    let response = ui.add(egui::Label::new(rich).wrap());
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "ffmpeg-text");
}

/// The reason of a failed attempt; nothing the first time.
fn render_prompt_problem(ui: &mut Ui, look: &Look<'_>, view: &PromptView) {
    // Only a failed attempt has a reason
    if view.problem.is_empty() {
        return;
    }
    let response = ui.label(RichText::new(&view.problem).color(look.theme.palette().error));
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "ffmpeg-problem");
}

/// The footer buttons, drawn right to left (the first one added is the right-most): Download (Retry after a failure; off without a build, the accent
/// button), Choose ffmpeg... and Cancel. Returns the answer of the one pressed.
fn render_prompt_buttons(ui: &mut Ui, look: &Look<'_>, view: &PromptView) -> Option<PromptAnswer> {
    // Download says Retry after a failure
    let key = if view.problem.is_empty() {
        "ffmpeg-download"
    } else {
        "ffmpeg-retry"
    };
    // The three buttons, right to left, as `(id, text, accent, enabled)`
    let buttons = [
        ("ffmpeg-download", look.i18n.tr(key), true, view.size_mb.is_some()),
        ("ffmpeg-choose", look.i18n.tr("ffmpeg-choose"), false, true),
        ("ffmpeg-cancel", look.i18n.tr("ffmpeg-cancel"), false, true),
    ];
    let answers = [PromptAnswer::Download, PromptAnswer::Choose, PromptAnswer::Cancel];
    let mut answer = None;
    // One button after the other; the first pressed answer wins
    for ((id, label, accent, enabled), choice) in buttons.iter().zip(answers) {
        let spec = ButtonSpec {
            id,
            label,
            icon: None,
            hint: None,
            variant: ButtonVariant::Default,
            active: *accent,
            enabled: *enabled,
            height: H_MD,
        };
        answer = answer.or(button_ex(ui, look.theme, &spec).clicked().then_some(choice));
    }
    answer
}

/// How far a download is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadPhase {
    /// Not started.
    Waiting,
    /// Bytes arrive.
    Downloading,
    /// All bytes arrived.
    Completed,
    /// The user cancelled.
    Cancelled,
    /// It failed.
    Failed,
}

/// What the downloader shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadView {
    /// The phase.
    pub phase: DownloadPhase,
    /// Bytes received.
    pub received: u64,
    /// Bytes expected, when known.
    pub total: Option<u64>,
    /// The file being downloaded.
    pub file_name: String,
}

/// `5.0 MB`: one decimal, units of 1024.
pub fn format_size(bytes: u64) -> String {
    // Bytes stay whole; larger sizes take the biggest unit that keeps the number at or above one
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = "KB";
    // Visit each `next in ["MB", "GB", "TB"]`
    for next in ["MB", "GB", "TB"] {
        // Step up while the number would be 1024 or more
        if value < 1024.0 {
            break;
        }
        value /= 1024.0;
        unit = next;
    }
    format!("{value:.1} {unit}")
}

/// The four numbers of the progress line: percent, speed, received and total.
pub fn build_progress_text(view: &DownloadView, bytes_per_second: f64) -> (String, String, String, String) {
    // Without a known total the percent is zero
    let percent = match view.total {
        Some(total) if total > 0 => (view.received as f64 / total as f64 * 100.0).min(100.0),
        Some(_) | None => 0.0,
    };
    let speed = format!("{}/s", format_size(bytes_per_second.max(0.0).round() as u64));
    let total = view.total.map_or_else(|| "?".to_owned(), format_size);
    (format!("{percent:.1}"), speed, format_size(view.received), total)
}

/// The status key of a phase.
fn status_key(phase: DownloadPhase) -> &'static str {
    match phase {
        DownloadPhase::Waiting => "downloader-waiting",
        DownloadPhase::Downloading => "downloader-downloading",
        DownloadPhase::Completed => "downloader-completed",
        DownloadPhase::Cancelled => "downloader-cancelled",
        DownloadPhase::Failed => "downloader-failed",
    }
}

/// The width of the label column of the file and status rows and the gap after it (`.kv { grid-template-columns: 180px 1fr; gap: 6px 14px }`).
const KV_LABEL: f32 = 180.0;
const KV_GAP: (f32, f32) = (14.0, 6.0);
/// The margin of the list above and below it (`dl { margin: 1em 0 }`).
const KV_MARGIN: f32 = 13.0;
/// The line of the rows and of the progress line (13 px on the body line; 12 px on a 16 px line).
const ROW_LINE: f32 = 18.0;
const NOTE_LINE: f32 = 16.0;

/// A text of the downloader: 13 px on the body line, in the secondary colour when `muted`; `id` names the node when there is one.
fn render_row_text(ui: &mut Ui, look: &Look<'_>, (id, text): (Option<&str>, &str), muted: bool) {
    let p = look.theme.palette();
    // A muted text is in the secondary colour
    let ink = match muted {
        true => p.text_secondary,
        false => p.text,
    };
    let label = ui.label(
        RichText::new(text)
            .size(13.0)
            .line_height(Some(ROW_LINE))
            .color(ink),
    );
    // Only the texts that tests and readers look for have an id
    id.iter().for_each(|id| {
        sx_ui_kit::a11y::annotate(ui.ctx(), &label, id);
        sx_ui_kit::a11y::set_label(ui.ctx(), &label, text);
    });
}

/// One row of the list: its name in the column, then its value.
fn render_downloader_row(ui: &mut Ui, look: &Look<'_>, key: &str, (id, value): (&str, &str)) {
    ui.horizontal(|ui| {
        // The name keeps its column whatever it is
        ui.allocate_ui_with_layout(
            vec2(KV_LABEL, ROW_LINE),
            Layout::left_to_right(Align::Min),
            |ui| {
                ui.set_min_width(KV_LABEL);
                render_row_text(ui, look, (None, &look.i18n.tr(key)), true);
            },
        );
        render_row_text(ui, look, (Some(id), value), false);
    });
}

/// The file name and the status, 6 px apart.
fn render_downloader_rows(ui: &mut Ui, look: &Look<'_>, view: &DownloadView) {
    ui.scope(|ui| {
        // The cells of a row are 14 px apart, the rows 6 px, and a row is as high as its text
        ui.spacing_mut().item_spacing = vec2(KV_GAP.0, KV_GAP.1);
        ui.spacing_mut().interact_size.y = ROW_LINE;
        render_downloader_row(ui, look, "downloader-file", ("downloader-file", &view.file_name));
        render_downloader_row(
            ui,
            look,
            "downloader-status",
            ("downloader-status", &look.i18n.tr(status_key(view.phase))),
        );
    });
}

/// The bar and the progress line.
fn render_downloader_progress(ui: &mut Ui, look: &Look<'_>, view: &DownloadView, bytes_per_second: f64) {
    // The steps of render downloader progress, in order
    let (percent, speed, received, total) = build_progress_text(view, bytes_per_second);
    let fraction = percent.parse::<f32>().unwrap_or(0.0) / 100.0;
    let width = ui.available_width();
    progress_bar(ui, look.theme, "downloader-bar", Some(fraction), width);
    let line = look.i18n.tr_args(
        "downloader-progress",
        &[
            ("percent", MessageArg::Text(percent)),
            ("speed", MessageArg::Text(speed)),
            ("received", MessageArg::Text(received)),
            ("total", MessageArg::Text(total)),
        ],
        None,
    );
    let words = RichText::new(&line)
        .size(12.0)
        .line_height(Some(NOTE_LINE))
        .color(look.theme.palette().text_secondary);
    let response = ui.label(words);
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "downloader-progress");
}

/// The body: the list between its margins, the bar and the progress line.
fn render_downloader_body(ui: &mut Ui, look: &Look<'_>, view: &DownloadView, bytes_per_second: f64) {
    // The list has 13 px of margin above and below it, besides the body's 14 px between blocks
    ui.add_space(KV_MARGIN);
    render_downloader_rows(ui, look, view);
    ui.add_space(KV_MARGIN);
    render_downloader_progress(ui, look, view, bytes_per_second);
}

/// The footer: Cancel at the right end; reports a press.
fn render_downloader_footer(ui: &mut Ui, look: &Look<'_>) -> bool {
    let spec = ButtonSpec {
        id: "downloader-cancel",
        label: &look.i18n.tr("downloader-cancel"),
        icon: None,
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: true,
        height: H_MD,
    };
    button_ex(ui, look.theme, &spec).clicked()
}

/// The downloader as the old window: the dialog window with the download tile, the title over its subtitle, the file and status list, the
/// bar with the progress line and a footer with Cancel. Returns true in the frame Cancel was pressed.
pub fn render_downloader(ui: &mut Ui, look: &Look<'_>, view: &DownloadView, bytes_per_second: f64) -> bool {
    // The head holds the tile, the title and the subtitle; the body the list and the bar; the footer Cancel
    let title = look.i18n.tr("downloader-title");
    let subtitle = look.i18n.tr("downloader-subtitle");
    let spec = DialogWindowSpec {
        id: "s-com-09",
        title: &title,
        head: Some(DialogHead {
            text: &title,
            text_id: Some("s-com-09-title"),
            subtitle: Some(&subtitle),
            tile: Some(HeadTile {
                icon: Icon::Download,
                tone: TileTone::Accent,
                id: Some("s-com-09-icon"),
                label: "download",
            }),
        }),
        dismissable: false,
        footer: true,
    };
    let shown = dialog_window(
        ui,
        look.theme,
        &spec,
        |ui, _| render_downloader_body(ui, look, view, bytes_per_second),
        |ui, _| render_downloader_footer(ui, look),
    );
    shown.foot.unwrap_or(false)
}
