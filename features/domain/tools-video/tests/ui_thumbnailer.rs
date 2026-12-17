//! Kittests of the video thumbnailer window (S-TOOL-16), ported from `$TS packages/ui-dom/test/video-thumbnailer-window.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::Mutex;
use sx_feature_tools_video::VIDEO_TOOLS_EN;
use sx_feature_tools_video::ui::host::{PickKind, VideoHost};
use sx_feature_tools_video::ui::thumbnailer::{ThumbnailerUi, render_window};
use sx_feature_tools_video::ui::{Look, VideoCmd};
use sx_feature_tools_video::video_tools::state::JobView;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_tools_data::video::VideoThumbnailOptions;
use sx_ui_kit::theme::{Accent, Mode as ThemeMode, Theme};

/// A host that answers like the `$TS` test's `videoTools` service and records what it was asked.
#[derive(Default)]
struct FakeHost {
    calls: Mutex<Vec<String>>,
    /// The screenshots folder the app reports now (`$ORIG` `TaskHelpers.GetScreenshotsFolder`); `None` until a test sets it.
    default_folder: Mutex<Option<String>>,
    /// The options the app keeps now (changed by the settings after the window was built); the defaults until a test sets them.
    kept: Mutex<Option<VideoThumbnailOptions>>,
}

impl VideoHost for FakeHost {
    fn pick(&self, kind: PickKind) -> Option<String> {
        self.calls.lock().unwrap().push(format!("pick {kind:?}"));
        // The video picker and the folder picker answer with fixed paths
        match kind {
            PickKind::Video => Some("/v/a.mp4".into()),
            PickKind::Folder | PickKind::Gif | PickKind::SaveVideo | PickKind::SaveGif => Some("/out".into()),
        }
    }
    fn output_for(&self, _input: &str) -> (String, String) {
        (String::new(), String::new())
    }
    fn reveal(&self, path: &str) {
        self.calls.lock().unwrap().push(format!("reveal {path}"));
    }
    fn save_thumbnail_options(&self, options: &VideoThumbnailOptions, last_video: &str) {
        self.calls.lock().unwrap().push(format!(
            "save count={} video={last_video}",
            options.thumbnail_count
        ));
    }
    fn thumbnail_options(&self) -> VideoThumbnailOptions {
        // The kept options with the folder the app reports at this moment
        VideoThumbnailOptions {
            default_output_directory: self.default_folder.lock().unwrap().clone(),
            ..self.kept.lock().unwrap().clone().unwrap_or_default()
        }
    }
}

/// The form, the job and what the window asked for.
struct Rig {
    form: ThumbnailerUi,
    job: JobView,
    host: FakeHost,
    cmds: Vec<VideoCmd>,
}

fn text<S>(h: &Harness<'_, S>, id: &str) -> String {
    let node = h.get_by(|n| n.author_id() == Some(id));
    let node = node.accesskit_node();
    node.value().or_else(|| node.label()).unwrap_or_default()
}

fn has<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn disabled<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

fn window(video: Option<&str>) -> Harness<'static, Rig> {
    // The window over default options and an optional starting video
    let form = ThumbnailerUi::new(VideoThumbnailOptions::default(), video.map(str::to_owned));
    let mut h = Harness::builder()
        .with_size(egui::vec2(760.0, 900.0))
        .build_ui_state(
            |ui, s: &mut Rig| {
                let mut i18n = I18n::new();
                i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
                i18n.add_resource("en", "video", VIDEO_TOOLS_EN).unwrap();
                // The dark theme the app starts with
                let theme = Theme::new(ThemeMode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                let cmds = render_window(ui, &look, &mut s.form, &s.job, &s.host);
                s.cmds.extend(cmds);
            },
            Rig {
                form,
                job: JobView::default(),
                host: FakeHost::default(),
                cmds: Vec::new(),
            },
        );
    h.step();
    h.step();
    h
}

fn click<S>(h: &mut Harness<'_, S>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.step();
    h.step();
}

/// Covers: [F-T-20][S-TOOL-16] shows the saved options; Create needs a video and Browse fills it and remembers it
#[test]
fn shows_the_saved_options_create_needs_a_video_and_browse_remembers_it() {
    // Defaults, then browse
    let mut h = window(None);
    assert_eq!(text(&h, "vth-count"), "9");
    assert!(disabled(&h, "vth-create"));
    click(&mut h, "vth-browse");
    assert_eq!(text(&h, "vth-video"), "/v/a.mp4");
    assert!(!disabled(&h, "vth-create"));
    assert!(
        h.state()
            .host
            .calls
            .lock()
            .unwrap()
            .contains(&"save count=9 video=/v/a.mp4".to_string())
    );
}

/// Covers: [F-T-20][S-TOOL-16] number boxes are clamped and saved; the sheet options appear only while combining
#[test]
fn number_boxes_are_clamped_and_the_sheet_options_follow_the_combine_box() {
    // Set up the pieces used below
    // An out-of-range count is typed and committed by leaving the box
    let mut h = window(None);
    h.get_by(|n| n.author_id() == Some("vth-count")).focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by(|n| n.author_id() == Some("vth-count")).type_text("500");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert!(
        h.state()
            .host
            .calls
            .lock()
            .unwrap()
            .iter()
            .any(|c| c.starts_with("save count=100"))
    );
    assert!(has(&h, "vth-sheet-options"));
    click(&mut h, "vth-combine");
    assert!(!has(&h, "vth-sheet-options"));
    click(&mut h, "vth-combine");
    assert!(has(&h, "vth-columns"));
}

/// Covers: [F-T-20][S-TOOL-16] the custom location shows a folder box that gates Create; Browse picks the folder
#[test]
fn the_custom_location_shows_a_folder_box_that_gates_create() {
    // Choose Custom folder with a video
    let mut h = window(Some("/v/a.mp4"));
    assert!(!disabled(&h, "vth-create"));
    assert!(!has(&h, "vth-folder"));
    click(&mut h, "vth-location");
    click(&mut h, "vth-location-opt-2");
    assert!(has(&h, "vth-folder"));
    assert!(disabled(&h, "vth-create"));
    click(&mut h, "vth-folder-browse");
    assert_eq!(text(&h, "vth-folder"), "/out");
    assert!(!disabled(&h, "vth-create"));
    assert!(
        h.state()
            .host
            .calls
            .lock()
            .unwrap()
            .contains(&"pick Folder".to_string())
    );
}

/// Covers: [F-T-20][S-TOOL-16] Create runs and reports the created files
#[test]
fn create_runs_and_reports_the_created_files() {
    // A successful result
    let mut h = window(Some("/v/a.mp4"));
    click(&mut h, "vth-create");
    let cmd = h.state().cmds.last().cloned().unwrap();
    assert_eq!(cmd.id, "video_tools.thumbnails");
    assert_eq!(cmd.params["path"], "/v/a.mp4");
    h.state_mut().job = JobView {
        status: "done",
        generation: 1,
        files: vec!["/v/a_Thumbnail.png".into()],
        ..JobView::default()
    };
    h.step();
    h.step();
    assert_eq!(text(&h, "vth-status"), "Created 1 file(s).");
}

/// Covers: [F-T-20][S-TOOL-16] a failed run shows FFmpeg's message
#[test]
fn a_failed_run_shows_ffmpegs_message() {
    // A failure result
    let mut h = window(Some("/v/a.mp4"));
    click(&mut h, "vth-create");
    h.state_mut().job = JobView {
        status: "failed",
        generation: 1,
        message: Some("No thumbnails were created.".into()),
        ..JobView::default()
    };
    h.step();
    h.step();
    assert_eq!(text(&h, "vth-status"), "No thumbnails were created.");
}

/// Covers: [F-T-20][S-TOOL-16] Create sends the screenshots folder the app has NOW as `defaultFolder`, not the one the window
/// was built with: `$ORIG` `TaskHelpers.OpenVideoThumbnailer` sets `DefaultOutputDirectory = GetScreenshotsFolder(taskSettings)`
/// every time the tool opens, and the window is built at app start, before the settings document is applied.
#[test]
fn create_sends_the_screenshots_folder_the_host_reports_when_create_is_pressed() {
    // The window is built while the host knows no folder yet (app start)
    let mut h = window(Some("/v/a.mp4"));
    // The settings were applied afterwards: the host now reports the screenshots folder
    *h.state().host.default_folder.lock().unwrap() = Some("/shots/2026-12".to_owned());
    click(&mut h, "vth-create");
    let cmd = h.state().cmds.last().cloned().unwrap();
    // The default location writes into this folder, so the command must carry it
    assert_eq!(cmd.params["defaultFolder"], "/shots/2026-12");
    assert_eq!(cmd.params["location"], "default");
}

/// Covers: [F-T-20][S-TOOL-16] a host without a screenshots folder leaves `defaultFolder` empty and Create still sends
#[test]
fn create_without_a_reported_folder_sends_no_default_folder() {
    // The fake host reports nothing
    let mut h = window(Some("/v/a.mp4"));
    click(&mut h, "vth-create");
    let cmd = h.state().cmds.last().cloned().unwrap();
    // Nothing to refresh from: the field stays null and the command is still sent
    assert!(cmd.params["defaultFolder"].is_null());
    assert_eq!(cmd.id, "video_tools.thumbnails");
}

/// Covers: [F-TOOL-12][S-TOOL-17] a window built before the settings were read shows the options the app keeps when it is opened,
/// and those options are not saved back as if the user had changed them
#[test]
fn reopening_shows_the_options_the_app_keeps_now_without_saving_them_back() {
    // The window was built with the defaults; the settings then said 5 thumbnails
    let mut h = window(None);
    assert_eq!(text(&h, "vth-count"), "9");
    *h.state().host.kept.lock().unwrap() = Some(VideoThumbnailOptions {
        thumbnail_count: 5,
        ..VideoThumbnailOptions::default()
    });
    // The window is opened again
    let kept = h.state().host.thumbnail_options();
    h.state_mut().form.reload(kept);
    h.step();
    h.step();
    // The kept options are shown
    assert_eq!(text(&h, "vth-count"), "5");
    // Showing them is not an edit: nothing was handed back to the host
    assert!(
        h.state().host.calls.lock().unwrap().is_empty(),
        "{:?}",
        h.state().host.calls.lock().unwrap()
    );
    // A real edit afterwards is saved as before
    click(&mut h, "vth-browse");
    assert!(
        h.state()
            .host
            .calls
            .lock()
            .unwrap()
            .contains(&"save count=5 video=/v/a.mp4".to_string())
    );
}

/// The window as the old one opens: 900 x 820 (the harness keeps 8 px at every side).
fn at_old_size(video: Option<&str>) -> Harness<'static, Rig> {
    // The window opens at the standard size
    let mut h = window(video);
    h.set_size(egui::vec2(916.0, 836.0));
    h.step();
    h.step();
    h
}

/// Where the row label or text `wanted` is: of the nodes with those words the one first from the top, then from the left (a
/// control named like its label comes after it).
fn at<S>(h: &Harness<'_, S>, wanted: &str) -> egui::Pos2 {
    h.get_all_by_label(wanted)
        .map(|n| n.rect().left_top())
        .min_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).expect("numbers"))
        .unwrap_or_else(|| panic!("no `{wanted}`"))
}

/// Where `wanted` was painted, and in what colour.
fn painted<S>(h: &Harness<'_, S>, wanted: &str) -> Option<(egui::Pos2, egui::Color32)> {
    h.output().shapes.iter().find_map(|s| {
        // Only text shapes carry words
        if let egui::Shape::Text(t) = &s.shape {
            // The ink is the galley's own, or the shape's when the galley leaves it to the painter
            let ink = match t.galley.job.sections[0].format.color {
                egui::Color32::PLACEHOLDER => t.fallback_color,
                own => own,
            };
            // The one with the wanted words
            return (t.galley.text() == wanted).then_some((t.pos, ink));
        }
        None
    })
}

/// Covers: [UI-S-10-01] the thumbnailer reads as the old window: the Video row, the Thumbnails and Output cards side by side,
/// the Combined contact sheet card with its switch, the sheet options in two columns, and Create thumbnails at the right (s-tool-16)
#[test]
fn thumbnailer_shows_the_old_labels_in_order() {
    // Scenario: the window as it opens, with the sheet on (the default)
    let h = at_old_size(None);
    // The first column of the Thumbnails card, top to bottom
    let left = [
        "Thumbnails",
        "Count:",
        "Image format:",
        "Maximum width:",
        "0 keeps original size",
        "Filename suffix:",
        "Choose a random frame for each thumbnail",
    ];
    let ys: Vec<f32> = left.iter().map(|w| at(&h, w).y).collect();
    assert!(
        at(&h, "Video:").y < ys[0] && ys.windows(2).all(|w| w[0] < w[1]),
        "{ys:?}"
    );
    // The Output card is beside it, its rows in order
    let right = [
        "Output",
        "Save to:",
        "Upload created thumbnails",
        "Open output folder when finished",
    ];
    let xs: Vec<f32> = right.iter().map(|w| at(&h, w).x).collect();
    let ry: Vec<f32> = right.iter().map(|w| at(&h, w).y).collect();
    assert!(
        xs[0] > at(&h, "Thumbnails").x + 300.0 && ry.windows(2).all(|w| w[0] < w[1]),
        "{xs:?} {ry:?}"
    );
    // The contact sheet card is under both, with its switch row first
    let sheet = at(&h, "Combined contact sheet");
    let switch = at(&h, "Create contact sheet");
    assert!(
        sheet.y > at(&h, "Choose a random frame for each thumbnail").y && switch.y > sheet.y,
        "{sheet:?} {switch:?}"
    );
    // Columns and Outer padding share a row; Thumbnail spacing is under Columns
    let (columns, padding, spacing) = (
        at(&h, "Columns:"),
        at(&h, "Outer padding:"),
        at(&h, "Thumbnail spacing:"),
    );
    assert!(
        (columns.y - padding.y).abs() < 2.0
            && padding.x > columns.x + 300.0
            && spacing.y > columns.y
            && (spacing.x - columns.x).abs() < 2.0,
        "{columns:?} {padding:?} {spacing:?}"
    );
    // The five checkboxes fill two columns row by row
    let first = at(&h, "Add video information");
    let second = at(&h, "Show timestamps");
    let third = at(&h, "Draw thumbnail shadows");
    let fourth = at(&h, "Draw thumbnail borders");
    let fifth = at(&h, "Keep individual screenshots");
    assert!(
        (first.y - second.y).abs() < 2.0
            && second.x > first.x + 300.0
            && (third.y - fourth.y).abs() < 2.0
            && third.y > first.y
            && fifth.y > third.y
            && (fifth.x - first.x).abs() < 2.0,
        "{first:?} {second:?} {third:?} {fourth:?} {fifth:?}"
    );
    // Create thumbnails is last, at the right end of the window
    let create = h.get_by(|n| n.author_id() == Some("vth-create")).rect();
    assert!(
        create.top() > fifth.y && create.right() > 880.0 && create.right() < 892.0,
        "{create:?}"
    );
}

/// Covers: [UI-S-10-31] the Output card is as high as the Thumbnails card beside it (a grid row stretches its cells)
#[test]
fn the_two_cards_of_a_row_are_equally_high() {
    // Scenario: the window as it opens; the cards are the rects filled with the card colour
    let h = at_old_size(None);
    let card = Theme::new(ThemeMode::Dark, Accent::default_accent())
        .palette()
        .bg_card;
    // Only rectangles filled with the card colour and wider than a control are cards
    let mut cards: Vec<egui::Rect> = h
        .output()
        .shapes
        .iter()
        .filter_map(|s| {
            // Only rectangles can be cards
            if let egui::Shape::Rect(r) = &s.shape {
                // A card is the wide one in the card colour
                return (r.fill == card && r.rect.width() > 300.0).then_some(r.rect);
            }
            None
        })
        .collect();
    cards.sort_by(|a, b| {
        (a.top(), a.left())
            .partial_cmp(&(b.top(), b.left()))
            .expect("numbers")
    });
    // Thumbnails and Output first (same top, same bottom), the contact sheet under them
    assert!(cards.len() >= 3, "{cards:?}");
    assert!(
        (cards[0].top() - cards[1].top()).abs() < 1.0 && (cards[0].bottom() - cards[1].bottom()).abs() < 1.0,
        "{cards:?}"
    );
    assert!(cards[2].top() > cards[0].bottom(), "{cards:?}");
}

/// Covers: [UI-S-10-02] Create thumbnails is the accent button: its words are painted in the accent's ink (`.btn.primary`)
#[test]
fn create_thumbnails_is_the_accent_button() {
    // Scenario: a video chosen, so that Create works
    let h = at_old_size(Some("/v/a.mp4"));
    let ink = Theme::new(ThemeMode::Dark, Accent::default_accent())
        .accent
        .foreground;
    assert_eq!(painted(&h, "Create thumbnails").expect("Create").1, ink);
}
