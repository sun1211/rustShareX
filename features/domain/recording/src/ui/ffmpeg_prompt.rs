//! The FFmpeg missing prompt (S-NEW-06) and the file downloader (S-COM-09).
//!
//! Original: `FFmpegDownloader` form and `DownloaderForm`. Ported from: `$TS packages/ui-dom/src/tools/ffmpeg/ffmpeg-windows.tsx`.

use super::render::Look;
use egui::{Key, RichText, Ui};
use sx_contracts::message::MessageArg;
use sx_ui_kit::widgets::{ButtonVariant, button, progress_bar};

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

/// The prompt. Returns the answer in the frame the user gave it; Escape cancels.
pub fn render_prompt(ui: &mut Ui, look: &Look<'_>, view: &PromptView) -> Option<PromptAnswer> {
    // The steps of render prompt, in order
    let escape = ui
        .input(|i| i.key_pressed(Key::Escape))
        .then_some(PromptAnswer::Cancel);
    let mut answer = None;
    ui.vertical(|ui| {
        ui.heading(look.i18n.tr("ffmpeg-title"));
        render_prompt_text(ui, look, view);
        render_prompt_problem(ui, look, view);
        answer = render_prompt_buttons(ui, look, view);
    });
    answer.or(escape)
}

/// The explanation with the size and the licence.
fn render_prompt_text(ui: &mut Ui, look: &Look<'_>, view: &PromptView) {
    let size = format!("{} MB", view.size_mb.unwrap_or(0));
    let text = look.i18n.tr_args(
        "ffmpeg-text",
        &[
            ("size", MessageArg::Text(size)),
            ("licence", MessageArg::Text(view.licence.clone())),
        ],
        None,
    );
    let response = ui.label(text);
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

/// Cancel, Choose and Download (Retry after a failure; off without a build).
fn render_prompt_buttons(ui: &mut Ui, look: &Look<'_>, view: &PromptView) -> Option<PromptAnswer> {
    // The steps of render prompt buttons, in order
    let mut answer = None;
    let retry = !view.problem.is_empty();
    ui.horizontal(|ui| {
        let t = |key: &str| look.i18n.tr(key);
        let theme = look.theme;
        let cancel = button(
            ui,
            theme,
            "ffmpeg-cancel",
            &t("ffmpeg-cancel"),
            ButtonVariant::Default,
            false,
            true,
        );
        let choose = button(
            ui,
            theme,
            "ffmpeg-choose",
            &t("ffmpeg-choose"),
            ButtonVariant::Default,
            false,
            true,
        );
        // Branch taken only when `let key = if retry { "ffmpeg-retry" } else { "ffmpeg-downloa`
        let key = if retry { "ffmpeg-retry" } else { "ffmpeg-download" };
        let download = button(
            ui,
            theme,
            "ffmpeg-download",
            &t(key),
            ButtonVariant::Default,
            true,
            view.size_mb.is_some(),
        );
        answer = answer
            .or(cancel.clicked().then_some(PromptAnswer::Cancel))
            .or(choose.clicked().then_some(PromptAnswer::Choose))
            .or(download.clicked().then_some(PromptAnswer::Download));
    });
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
