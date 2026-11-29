//! Kittests of the FFmpeg missing prompt (S-NEW-06) and the file downloader (S-COM-09), ported from
//! `$TS packages/ui-dom/test/ffmpeg-windows.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_feature_recording::RECORDING_EN;
use sx_feature_recording::ui::ffmpeg_prompt::{
    DownloadPhase, DownloadView, PromptAnswer, PromptView, build_progress_text, render_downloader,
    render_prompt,
};
use sx_feature_recording::ui::render::Look;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode, Theme};

fn rig() -> (I18n, Theme) {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "recording", RECORDING_EN).unwrap();
    // The texts are compared whole: no bidi isolation marks around the arguments
    (i18n, Theme::new(Mode::Dark, Accent::default_accent()))
}

fn text<S>(h: &Harness<'_, S>, id: &str) -> String {
    let node = h.get_by(|n| n.author_id() == Some(id));
    let node = node.accesskit_node();
    node.label().or_else(|| node.value()).unwrap_or_default()
}

fn has<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

struct Prompt {
    view: PromptView,
    answers: Vec<PromptAnswer>,
}

fn prompt(view: PromptView) -> Harness<'static, Prompt> {
    // The steps of prompt, in order
    let mut h = Harness::builder()
        .with_size(egui::vec2(560.0, 240.0))
        .build_ui_state(
            |ui, s: &mut Prompt| {
                let (i18n, theme) = rig();
                theme.apply(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                s.answers.extend(render_prompt(ui, &look, &s.view));
            },
            Prompt {
                view,
                answers: Vec::new(),
            },
        );
    h.run();
    h
}

/// Covers: [F-REC-24]
#[test]
fn the_prompt_explains_what_ffmpeg_is_for_and_answers_download_choose_and_cancel() {
    // First prompt: nothing failed yet
    let mut h = prompt(PromptView {
        problem: String::new(),
        size_mb: Some(40),
        licence: "GPL v3".to_owned(),
    });
    assert_eq!(
        text(&h, "ffmpeg-text").replace(['\u{2068}', '\u{2069}'], ""),
        "Screen recording and video tools use FFmpeg. ShareX can download it for you (40 MB, GPL v3) or use an existing copy."
    );
    assert_eq!(text(&h, "ffmpeg-download"), "Download");
    assert!(!has(&h, "ffmpeg-problem"));
    // Each button answers; Escape cancels
    for id in ["ffmpeg-download", "ffmpeg-choose", "ffmpeg-cancel"] {
        h.get_by(|n| n.author_id() == Some(id)).click();
        h.run();
    }
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(
        h.state().answers,
        [
            PromptAnswer::Download,
            PromptAnswer::Choose,
            PromptAnswer::Cancel,
            PromptAnswer::Cancel
        ]
    );
}

/// Covers: [F-REC-24]
#[test]
fn after_a_failure_it_shows_the_reason_and_retry_and_without_a_download_download_is_off() {
    // A damaged download: the reason and Retry
    let h = prompt(PromptView {
        problem: "The download is damaged.".to_owned(),
        size_mb: Some(40),
        licence: "GPL v3".to_owned(),
    });
    assert_eq!(text(&h, "ffmpeg-problem"), "The download is damaged.");
    assert_eq!(text(&h, "ffmpeg-download"), "Retry");
    // An unsupported system: Download is disabled
    let h = prompt(PromptView {
        problem: "No FFmpeg download is available for this system.".to_owned(),
        size_mb: None,
        licence: String::new(),
    });
    assert!(
        h.get_by(|n| n.author_id() == Some("ffmpeg-download"))
            .accesskit_node()
            .is_disabled()
    );
}

struct Downloader {
    view: DownloadView,
    speed: f64,
    cancels: u32,
}

fn downloader(view: DownloadView, speed: f64) -> Harness<'static, Downloader> {
    // The steps of downloader, in order
    let mut h = Harness::builder()
        .with_size(egui::vec2(560.0, 310.0))
        .build_ui_state(
            |ui, s: &mut Downloader| {
                let (i18n, theme) = rig();
                theme.apply(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                s.cancels += u32::from(render_downloader(ui, &look, &s.view, s.speed));
            },
            Downloader {
                view,
                speed,
                cancels: 0,
            },
        );
    h.run();
    h
}

fn view(phase: DownloadPhase, received: u64, total: Option<u64>) -> DownloadView {
    DownloadView {
        phase,
        received,
        total,
        file_name: "ffmpeg.zip".to_owned(),
    }
}

/// Covers: [F-UPD-05]
#[test]
fn the_downloader_shows_the_file_the_status_the_progress_line_and_cancel() {
    const MB: u64 = 1024 * 1024;
    let mut h = downloader(view(DownloadPhase::Downloading, 5 * MB, Some(10 * MB)), MB as f64);
    assert_eq!(text(&h, "downloader-file"), "ffmpeg.zip");
    assert_eq!(text(&h, "downloader-status"), "Downloading...");
    assert_eq!(
        text(&h, "downloader-progress").replace(['\u{2068}', '\u{2069}'], ""),
        "Progress: 50.0% · Download speed: 1.0 MB/s · File size: 5.0 MB / 10.0 MB"
    );
    h.get_by(|n| n.author_id() == Some("downloader-cancel")).click();
    h.run();
    assert_eq!(h.state().cancels, 1);
    // A waiting download has no size yet
    let waiting = build_progress_text(&view(DownloadPhase::Waiting, 0, None), 0.0);
    assert_eq!(
        waiting,
        (
            "0.0".to_owned(),
            "0 B/s".to_owned(),
            "0 B".to_owned(),
            "?".to_owned()
        )
    );
}

/// Covers: [F-UPD-05]
#[test]
fn the_downloader_follows_the_hosts_events_and_each_state_has_its_own_status() {
    // Visit each `(phase, status) in [`
    for (phase, status) in [
        (DownloadPhase::Waiting, "Waiting..."),
        (DownloadPhase::Completed, "Download completed."),
        (DownloadPhase::Cancelled, "Download cancelled."),
        (DownloadPhase::Failed, "Download failed."),
    ] {
        let h = downloader(view(phase, 0, None), 0.0);
        assert_eq!(text(&h, "downloader-status"), status);
    }
}
