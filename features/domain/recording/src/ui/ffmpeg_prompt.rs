//! The FFmpeg missing prompt (S-NEW-06) and the file downloader (S-COM-09).
//!
//! Original: `FFmpegDownloader` form and `DownloaderForm`. Ported from: `$TS packages/ui-dom/src/tools/ffmpeg/ffmpeg-windows.tsx`.

use super::render::Look;
use egui::{RichText, Ui};
use sx_contracts::message::MessageArg;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::H_MD;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, DialogHead, DialogWindowSpec, HeadTile, TileTone, button, button_ex,
    dialog_window, progress_bar,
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

/// The downloader. Returns true in the frame Cancel was pressed.
pub fn render_downloader(ui: &mut Ui, look: &Look<'_>, view: &DownloadView, bytes_per_second: f64) -> bool {
    // The steps of render downloader, in order
    let mut cancelled = false;
    ui.vertical(|ui| {
        ui.heading(look.i18n.tr("downloader-title"));
        ui.label(look.i18n.tr("downloader-subtitle"));
        render_downloader_rows(ui, look, view);
        render_downloader_progress(ui, look, view, bytes_per_second);
        let cancel = look.i18n.tr("downloader-cancel");
        cancelled = button(
            ui,
            look.theme,
            "downloader-cancel",
            &cancel,
            ButtonVariant::Default,
            false,
            true,
        )
        .clicked();
    });
    cancelled
}

/// The file name and the status.
fn render_downloader_rows(ui: &mut Ui, look: &Look<'_>, view: &DownloadView) {
    // The steps of render downloader rows, in order
    ui.label(look.i18n.tr("downloader-file"));
    let file = ui.label(&view.file_name);
    sx_ui_kit::a11y::annotate(ui.ctx(), &file, "downloader-file");
    ui.label(look.i18n.tr("downloader-status"));
    let status = ui.label(look.i18n.tr(status_key(view.phase)));
    sx_ui_kit::a11y::annotate(ui.ctx(), &status, "downloader-status");
}

/// The bar and the progress line.
fn render_downloader_progress(ui: &mut Ui, look: &Look<'_>, view: &DownloadView, bytes_per_second: f64) {
    // The steps of render downloader progress, in order
    let (percent, speed, received, total) = build_progress_text(view, bytes_per_second);
    let fraction = percent.parse::<f32>().unwrap_or(0.0) / 100.0;
    progress_bar(ui, look.theme, "downloader-bar", Some(fraction), 320.0);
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
    let response = ui.label(line);
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "downloader-progress");
}
