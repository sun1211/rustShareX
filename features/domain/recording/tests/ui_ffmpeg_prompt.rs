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

// ------------------------------------------------------------------------------------------------------ S-NEW-06 anatomy

/// The prompt in a window of the old size (520 x 320) that starts at (0, 0): the harness insets its own ui by 8 points, so the window is
/// drawn in a child that has the whole area, as the real window's root ui does.
fn prompt_window(view: PromptView) -> Harness<'static, Prompt> {
    // The window of the old picture
    let mut h = Harness::builder()
        .with_size(egui::vec2(520.0, 320.0))
        .build_ui_state(
            |ui, s: &mut Prompt| {
                let (i18n, theme) = rig();
                theme.apply(ui.ctx());
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                // The window fills the whole area
                let area = egui::Rect::from_min_size(egui::Pos2::ZERO, ui.ctx().content_rect().size());
                let mut window = ui.new_child(egui::UiBuilder::new().max_rect(area));
                s.answers.extend(render_prompt(&mut window, &look, &s.view));
            },
            Prompt {
                view,
                answers: Vec::new(),
            },
        );
    h.run();
    h.run();
    h
}

/// The rectangle of the node with this id.
fn bounds<S>(h: &Harness<'_, S>, id: &str) -> egui::Rect {
    let node = h.get_by(|n| n.author_id() == Some(id));
    let b = node.accesskit_node().bounding_box().expect("the node has bounds");
    egui::Rect::from_min_max(
        egui::pos2(b.x0 as f32, b.y0 as f32),
        egui::pos2(b.x1 as f32, b.y1 as f32),
    )
}

/// Covers: [UI-S-01-16] S-NEW-06 (`ffmpeg-windows.tsx`, old picture 520 x 320, pixel scan of `s-new-06.dark.png`): the tile is 44 px at (20, 18), the title "FFmpeg is required" is 78 px
/// from the left and centred on the tile (no subtitle); the explanation starts at (20, 80) and wraps into two 18 px lines; the footer band is 59 px from y 261 and its buttons (34 px high from
/// y 274) are Cancel, Choose ffmpeg... and Download, the last one ending at x 500, 8 px apart.
#[test]
fn the_prompt_has_the_head_the_wrapped_text_and_the_footer_of_the_old_window() {
    let h = prompt_window(PromptView {
        problem: String::new(),
        size_mb: Some(0),
        licence: "GPL".to_owned(),
    });
    let mut diffs: Vec<String> = Vec::new();
    // One comparison: the value found against the old picture's, within 4 px
    let mut check = |what: &str, got: f32, want: f32| {
        // A difference beyond the tolerance is listed
        if (got - want).abs() > 4.0 {
            diffs.push(format!("{what}: {got:.1}, old picture {want}"));
        }
    };
    // The head: the tile and the title
    let tile = bounds(&h, "ffmpeg-icon");
    check("tile left", tile.left(), 20.0);
    check("tile top", tile.top(), 18.0);
    check("tile width", tile.width(), 44.0);
    let title = bounds(&h, "ffmpeg-title");
    check("title left", title.left(), 78.0);
    check("title middle y", title.center().y, 40.0);
    // The explanation: two lines of 18 px from y 80
    let text = bounds(&h, "ffmpeg-text");
    check("text left", text.left(), 20.0);
    check("text top", text.top(), 80.0);
    check("text height (two lines)", text.height(), 36.0);
    // The footer: 34 px buttons from y 274, the last one ends at 500, 8 px apart
    let (cancel, choose, download) = (
        bounds(&h, "ffmpeg-cancel"),
        bounds(&h, "ffmpeg-choose"),
        bounds(&h, "ffmpeg-download"),
    );
    check("download right edge", download.right(), 500.0);
    check("download top", download.top(), 274.0);
    check("download height", download.height(), 34.0);
    check("gap choose - download", download.left() - choose.right(), 8.0);
    check("gap cancel - choose", choose.left() - cancel.right(), 8.0);
    check("cancel top", cancel.top(), 274.0);
    assert!(
        diffs.is_empty(),
        "S-NEW-06 differs from the old window in {} places:\n{}",
        diffs.len(),
        diffs.join("\n")
    );
}

/// Where the words `wanted` were painted: the galley's own rectangle.
fn painted(h: &Harness<'static, Downloader>, wanted: &str) -> egui::Rect {
    h.output()
        .shapes
        .iter()
        .find_map(|s| {
            // Only text shapes carry words
            if let egui::Shape::Text(t) = &s.shape {
                // The one with the wanted words
                return (t.galley.text() == wanted).then(|| t.galley.rect.translate(t.pos.to_vec2()));
            }
            None
        })
        .unwrap_or_else(|| panic!("{wanted:?} is not painted"))
}

/// Covers: [UI-S-11-05][S-COM-09] the downloader is the old dialog: a 44 px tile with the title over its subtitle, the file and status
/// rows in two columns (the values 214 px in, 24 px apart), the bar as wide as the body, the progress line under it, and a footer band with
/// *Cancel* at the right end on the window's bottom edge (s-com-09, old picture 560 x 310)
#[test]
fn the_downloader_is_the_old_dialog() {
    // Scenario: a download that has not started, in the window as the old one opens (the harness keeps 8 px at every side)
    let mut h = downloader(view(DownloadPhase::Waiting, 0, None), 0.0);
    h.set_size(egui::vec2(576.0, 326.0));
    h.run();
    let at = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    // The tile and the title
    let tile = at("s-com-09-icon");
    assert!(
        (tile.left() - 28.0).abs() <= 2.0 && (tile.top() - 26.0).abs() <= 2.0,
        "{tile:?}"
    );
    assert!((tile.width() - 44.0).abs() <= 1.0, "{tile:?}");
    let (title, subtitle) = (
        painted(&h, "File downloader"),
        painted(&h, "Download ShareX updates and other required files."),
    );
    assert!((title.left() - (8.0 + 78.0)).abs() <= 3.0, "{title:?}");
    assert!(
        (subtitle.left() - title.left()).abs() <= 2.0 && subtitle.top() > title.bottom() - 4.0,
        "{title:?} {subtitle:?}"
    );
    // The file and status rows: the labels 20 px in, the values 214 px in, one row 24 px under the other
    let (file, status) = (painted(&h, "Filename"), painted(&h, "Status"));
    assert!((file.left() - (8.0 + 20.0)).abs() <= 3.0, "{file:?}");
    assert!(
        (status.top() - file.top() - 24.0).abs() <= 1.5,
        "{file:?} {status:?}"
    );
    let waiting = painted(&h, "Waiting...");
    assert!((waiting.left() - (8.0 + 214.0)).abs() <= 3.0, "{waiting:?}");
    // The bar is as wide as the body (the window less 20 px at each side) and 6 high, 14 px under the list's margin
    // The bar's track is the one painted rectangle that is 6 high and wider than 100
    let bar = h
        .output()
        .shapes
        .iter()
        .find_map(|s| {
            // Only rectangles can be the track
            if let egui::Shape::Rect(r) = &s.shape {
                return ((r.rect.height() - 6.0).abs() < 0.01 && r.rect.width() > 100.0).then_some(r.rect);
            }
            None
        })
        .expect("the bar's track is painted");
    assert!(
        (bar.width() - 520.0).abs() <= 2.0 && (bar.height() - 6.0).abs() <= 1.0,
        "{bar:?}"
    );
    assert!((bar.top() - (8.0 + 162.0)).abs() <= 4.0, "{bar:?}");
    // Cancel ends 20 px before the window's edge, 34 high, 12 px under the band's line
    let cancel = at("downloader-cancel");
    assert!((cancel.right() - (8.0 + 540.0)).abs() <= 2.0, "{cancel:?}");
    assert!(
        (cancel.height() - 34.0).abs() <= 1.0 && (cancel.top() - (8.0 + 264.0)).abs() <= 3.0,
        "{cancel:?}"
    );
}
