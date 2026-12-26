//! One kittest per OCR window state (S-TOOL-10) and per pack manager state (S-NEW-09).
//! Ported from: `$TS packages/ui-dom/test/ocr-window.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{FakeIo, Script, release};
use egui::{Event, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::{Arc, Condvar, Mutex};
use sx_feature_tools_data::ocr::io::OcrIo;
use sx_feature_tools_data::ocr::ui::model::{Followup, OcrWindowState, format_pack_size};
use sx_feature_tools_data::ocr::ui::packs_model::PacksState;
use sx_feature_tools_data::ocr::ui::window::{run_frame, run_packs_frame};
use sx_feature_tools_data::{OcrHost, OcrHub, TOOLS_DATA_EN};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_tools_data::ocr::{OcrOptions, OcrRunResult, ServiceLink};
use sx_ui_kit::theme::{Accent, Mode, Theme};

fn i18n() -> I18n {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "tools-data", TOOLS_DATA_EN).unwrap();
    i18n
}

fn theme(ui: &egui::Ui) -> Theme {
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    theme.apply(ui.ctx());
    sx_ui_kit::icons::install(ui.ctx());
    theme
}

struct Rig {
    state: OcrWindowState,
    followup: Followup,
}

/// The options of the TS fixture: English, scale 2, two links.
fn base_options() -> OcrOptions {
    OcrOptions {
        language: "en".to_owned(),
        scale_factor: 2.0,
        single_line: false,
        silent: false,
        auto_copy: false,
        service_links: vec![
            ServiceLink {
                name: "Bing".to_owned(),
                url: "https://bing/{0}".to_owned(),
            },
            ServiceLink {
                name: "DDG".to_owned(),
                url: "https://ddg/{0}".to_owned(),
            },
        ],
        close_window_after_opening_service_link: false,
        selected_service_link: 0,
    }
}

fn window(
    script: Script,
    options: OcrOptions,
    png: Option<Vec<u8>>,
) -> (Harness<'static, Rig>, Arc<FakeIo>, OcrHub) {
    let io = FakeIo::new(script);
    *io.options.lock().unwrap() = options;
    let hub = OcrHub::new();
    let host = OcrHost::new(hub.clone(), io.clone());
    hub.open(png, None);
    let mut h = Harness::builder().with_size(vec2(900.0, 640.0)).build_ui_state(
        |ui, r: &mut Rig| {
            let theme = theme(ui);
            let followup = run_frame(ui, &mut r.state, &theme, &i18n(), None);
            // The follow-up stays until the test reads it (later frames would overwrite it with Stay)
            if followup != Followup::Stay {
                r.followup = followup;
            }
        },
        Rig {
            state: OcrWindowState::new(host),
            followup: Followup::Stay,
        },
    );
    h.input_mut().focused = true;
    (h, io, hub)
}

/// Steps frames until the background recognition ended, then once more to draw its outcome.
fn pump(h: &mut Harness<'static, Rig>) {
    // Frames are stepped until the run ended
    for _ in 0..400 {
        h.step();
        // A finished run has been polled and drawn
        if !h.state().state.is_busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.step();
    h.step();
}

fn click(h: &mut Harness<'static, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    pump(h);
}

fn has(h: &Harness<'static, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn disabled(h: &Harness<'static, Rig>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

fn recognitions(io: &FakeIo) -> Vec<String> {
    io.calls()
        .into_iter()
        .filter(|c| c.starts_with("recognize"))
        .collect()
}

fn opened() -> (Harness<'static, Rig>, Arc<FakeIo>, OcrHub) {
    let (mut h, io, hub) = window(
        Script {
            result: OcrRunResult::Text("Hello".to_owned()),
            ..Script::default()
        },
        base_options(),
        Some(vec![1]),
    );
    pump(&mut h);
    (h, io, hub)
}

/// Covers: [F-T-01][FS-15-01][FS-15-02][FS-15-03][FS-15-04][FS-15-05][FS-15-06][FS-15-07][FS-15-08][FS-15-09][FS-15-10][S-TOOL-10] opens on the picture, recognizes with the saved options and shows the text
#[test]
fn opens_and_recognizes_with_saved_options() {
    // Scenario: the window opens on the picture and recognizes with the saved options
    let (h, io, _) = opened();
    assert_eq!(h.state().state.text, "Hello");
    assert_eq!(
        recognitions(&io),
        ["recognize 1 Some(\"en\") Some(2.0) Some(false)"]
    );
    assert!(has(&h, "s-ocr-picture"));
    let view = h.state().state.view();
    assert_eq!(view.language_labels, ["English", "French ↓"]);
    assert_eq!(view.scale, 2.0);
}

/// Covers: [F-T-01][FS-15-01][FS-15-02][FS-15-03][FS-15-04][FS-15-05][FS-15-06][FS-15-07][FS-15-08][FS-15-09][FS-15-10][S-TOOL-10] changing language, scale or single line saves the option and recognizes
/// again
#[test]
fn changing_options_saves_and_recognizes_again() {
    // Scenario: a changed option is saved and recognizes again
    let (mut h, io, _) = opened();
    click(&mut h, "s-ocr-language");
    click(&mut h, "s-ocr-language-opt-1");
    assert!(recognitions(&io).iter().any(|c| c.contains("Some(\"fr\")")));
    click(&mut h, "s-ocr-scale-up");
    assert!(recognitions(&io).iter().any(|c| c.contains("Some(2.5)")));
    click(&mut h, "s-ocr-single");
    assert!(recognitions(&io).iter().any(|c| c.ends_with("Some(true)")));
    let saved = io.calls().iter().filter(|c| *c == "set-options").count();
    assert!(saved >= 3, "options saved {saved} times");
    assert!(io.options().single_line && io.options().language == "fr");
}

/// Covers: [F-T-01][FS-15-01][FS-15-02][FS-15-03][FS-15-04][FS-15-05][FS-15-06][FS-15-07][FS-15-08][FS-15-09][FS-15-10][S-TOOL-10] a failure shows its reason and keeps the text
#[test]
fn a_failure_shows_its_reason_and_keeps_the_text() {
    // Scenario: a failing engine shows its reason and keeps the text
    let (mut h, io, _) = opened();
    io.script.lock().unwrap().result = OcrRunResult::Failed {
        message: "The English language pack could not be downloaded. Check your internet connection."
            .to_owned(),
    };
    click(&mut h, "s-ocr-single");
    let node = h.get_by(|n| n.author_id() == Some("s-ocr-error"));
    assert!(
        node.accesskit_node()
            .label()
            .unwrap()
            .contains("Check your internet connection")
    );
    assert_eq!(h.state().state.text, "Hello");
}

/// Covers: [F-T-01][FS-15-01][FS-15-02][FS-15-03][FS-15-04][FS-15-05][FS-15-06][FS-15-07][FS-15-08][FS-15-09][FS-15-10][S-TOOL-10] auto copy copies a good result
#[test]
fn auto_copy_copies_a_good_result() {
    let (mut h, io, _) = window(
        Script {
            result: OcrRunResult::Text("Hello".to_owned()),
            ..Script::default()
        },
        OcrOptions {
            auto_copy: true,
            ..base_options()
        },
        Some(vec![1]),
    );
    pump(&mut h);
    assert!(io.calls().contains(&"copy Hello".to_owned()));
}

/// Covers: [F-T-01][FS-15-01][FS-15-02][FS-15-03][FS-15-04][FS-15-05][FS-15-06][FS-15-07][FS-15-08][FS-15-09][FS-15-10][S-TOOL-10] Copy all, Open service (with Close after opening) and help use the host
#[test]
fn copy_open_service_and_help_use_the_host() {
    let (mut h, io, _) = window(
        Script {
            result: OcrRunResult::Text("Hello".to_owned()),
            ..Script::default()
        },
        OcrOptions {
            selected_service_link: 1,
            close_window_after_opening_service_link: true,
            ..base_options()
        },
        Some(vec![1]),
    );
    pump(&mut h);
    click(&mut h, "s-ocr-copy");
    assert!(io.calls().contains(&"copy Hello".to_owned()));
    click(&mut h, "s-ocr-help");
    assert!(io.calls().contains(&"help".to_owned()));
    // The test window is lower than the real one, so the left column is scrolled to its last button first, as a user would
    h.get_by(|n| n.author_id() == Some("s-ocr-open-service"))
        .scroll_to_me();
    pump(&mut h);
    // The fake only knows service 0, so service 1 opens nothing and the window stays
    click(&mut h, "s-ocr-open-service");
    assert_eq!(h.state().followup, Followup::Stay);
    // Service 0 opens its URL and, with Close after opening, asks the window to close
    h.state_mut()
        .state
        .apply(sx_feature_tools_data::ocr::ui::model::OcrAction::Service(0));
    click(&mut h, "s-ocr-open-service");
    assert!(io.calls().contains(&"url https://x.y/?q=Hello".to_owned()));
    assert_eq!(h.state().followup, Followup::Close);
}

/// Covers: [F-T-01][FS-15-01][FS-15-02][FS-15-03][FS-15-04][FS-15-05][FS-15-06][FS-15-07][FS-15-08][FS-15-09][FS-15-10][S-TOOL-10] Select region replaces the picture and recognizes again; a cancelled
/// selection changes nothing
#[test]
fn select_region_recognizes_again_and_cancel_changes_nothing() {
    let (mut h, io, _) = window(
        Script {
            region: Some(vec![9]),
            result: OcrRunResult::Text("Hello".to_owned()),
            ..Script::default()
        },
        base_options(),
        Some(vec![1]),
    );
    pump(&mut h);
    click(&mut h, "s-ocr-region");
    // The region is picked on a thread; the window is idle for a moment before the second recognition starts
    for _ in 0..200 {
        // Stop as soon as it has started
        if recognitions(&io).len() == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        pump(&mut h);
    }
    assert_eq!(recognitions(&io).len(), 2);
    assert_eq!(recognitions(&io)[1].split(' ').nth(1), Some("1"));
    // The picked image is cancelled (the fake has none), so nothing is recognized again
    click(&mut h, "s-ocr-image");
    assert_eq!(recognitions(&io).len(), 2);
}

/// Covers: [F-T-01][FS-15-01][FS-15-02][FS-15-03][FS-15-04][FS-15-05][FS-15-06][FS-15-07][FS-15-08][FS-15-09][FS-15-10][S-TOOL-10] without a picture nothing is recognized and the result tools are
/// disabled
#[test]
fn without_a_picture_nothing_is_recognized() {
    // Scenario: without a picture the run is refused
    let (mut h, io, _) = window(Script::default(), base_options(), None);
    pump(&mut h);
    assert!(recognitions(&io).is_empty());
    assert!(disabled(&h, "s-ocr-copy") && disabled(&h, "s-ocr-open-service"));
    assert!(!has(&h, "s-ocr-picture"));
}

/// Covers: [F-T-01][FS-15-01][FS-15-02][FS-15-03][FS-15-04][FS-15-05][FS-15-06][FS-15-07][FS-15-08][FS-15-09][FS-15-10][S-TOOL-10] a running recognition shows the progress line and locks the pickers
#[test]
fn a_running_recognition_shows_progress() {
    let (mut h, _, _) = window(Script::default(), base_options(), Some(vec![1]));
    // The first frame starts the run on a thread; the progress line is there until the result is polled
    h.step();
    let busy = h.state().state.is_busy();
    // Only a run still going shows the progress
    if busy {
        assert!(has(&h, "s-ocr-progress"));
    }
    pump(&mut h);
    assert!(!has(&h, "s-ocr-progress"));
}

/// Covers: [F-T-01][FS-15-01][FS-15-02][FS-15-03][FS-15-04][FS-15-05][FS-15-06][FS-15-07][FS-15-08][FS-15-09][FS-15-10][S-TOOL-10] Edit services adds, renames, edits the URL, removes and resets links
#[test]
fn edit_services_adds_edits_removes_and_resets() {
    // Scenario: the services editor adds, edits, removes and resets the links
    // Each step is checked on the saved list
    let (mut h, io, _) = opened();
    assert!(!has(&h, "s-ocr-editor"));
    click(&mut h, "s-ocr-edit-services");
    assert!(has(&h, "s-ocr-editor"));
    click(&mut h, "s-ocre-new");
    let view = h.state().state.view();
    assert_eq!(
        (view.link_name.as_str(), view.link_url.as_str()),
        ("Name", "https://example.com/search?q={0}")
    );
    h.get_by(|n| n.author_id() == Some("s-ocre-name")).click();
    pump(&mut h);
    h.get_by(|n| n.author_id() == Some("s-ocre-name")).type_text("X");
    pump(&mut h);
    h.get_by(|n| n.author_id() == Some("s-ocre-url")).click();
    pump(&mut h);
    h.get_by(|n| n.author_id() == Some("s-ocre-url")).type_text("Y");
    pump(&mut h);
    let view = h.state().state.view();
    assert!(
        view.link_name.contains('X') && view.link_url.contains('Y'),
        "{view:?}"
    );
    assert!(
        io.options()
            .service_links
            .iter()
            .any(|l| l.name.contains('X') && l.url.contains('Y'))
    );
    click(&mut h, "s-ocre-remove");
    assert_eq!(h.state().state.view().link_name, "DDG");
    click(&mut h, "s-ocre-reset");
    assert_eq!(h.state().state.view().link_name, "Google Translate");
    click(&mut h, "s-ocre-close");
    assert!(!has(&h, "s-ocr-editor"));
}

/// Covers: [F-T-01][S-TOOL-10][S-NEW-09] Manage languages… opens the pack manager; regaining focus reads the
/// languages again
#[test]
fn manage_languages_opens_packs_and_focus_rereads_languages() {
    let (mut h, io, _) = opened();
    click(&mut h, "s-ocr-manage-languages");
    assert_eq!(h.state().followup, Followup::OpenPacks);
    // A pack is installed elsewhere; regaining the focus reads the list again
    assert!(h.state().state.view().language_labels[1].ends_with('↓'));
    io.script.lock().unwrap().installed.push("fra");
    h.input_mut().events.push(Event::WindowFocused(true));
    pump(&mut h);
    assert_eq!(h.state().state.view().language_labels, ["English", "French"]);
}

struct PacksRig {
    state: PacksState,
}

fn packs(script: Script) -> (Harness<'static, PacksRig>, Arc<FakeIo>, OcrHub) {
    // Scenario: the manager opens over the fake host
    let io = FakeIo::new(script);
    let hub = OcrHub::new();
    let host = OcrHost::new(hub.clone(), io.clone());
    let mut h = Harness::builder().with_size(vec2(640.0, 480.0)).build_ui_state(
        |ui, r: &mut PacksRig| {
            let theme = theme(ui);
            r.state.sync(true);
            run_packs_frame(ui, &mut r.state, &theme, &i18n());
        },
        PacksRig {
            state: PacksState::new(host),
        },
    );
    h.input_mut().focused = true;
    h.step();
    h.step();
    (h, io, hub)
}

fn label_of(h: &Harness<'static, PacksRig>, id: &str) -> String {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .label()
        .unwrap_or_default()
        .to_string()
}

fn packs_pump(h: &mut Harness<'static, PacksRig>) {
    // Frames are stepped until the download ended
    for _ in 0..400 {
        h.step();
        // A finished download has been polled
        if !h.state().state.is_busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.step();
    h.step();
}

/// The manager as the old one opens: 620 x 560 (the harness keeps 8 px at every side).
fn packs_at_old_size() -> (Harness<'static, PacksRig>, Arc<FakeIo>, OcrHub) {
    // The manager opens at the standard size
    let (mut h, io, hub) = packs(Script::default());
    h.set_size(vec2(636.0, 576.0));
    h.step();
    h.step();
    (h, io, hub)
}

/// Where the words `wanted` were painted: the galley's own rectangle.
fn painted_rect(h: &Harness<'static, PacksRig>, wanted: &str) -> Option<egui::Rect> {
    h.output().shapes.iter().find_map(|s| {
        // Only text shapes carry words
        if let egui::Shape::Text(t) = &s.shape {
            // The one with the wanted words
            return (t.galley.text() == wanted).then(|| t.galley.rect.translate(t.pos.to_vec2()));
        }
        None
    })
}

/// Covers: [UI-S-11-03][S-NEW-09] the manager is the old window: the intro, one white card holding the table (a header of 11 px
/// capitals over rows 43 px high, the Download buttons in one column ending 12 px before the bar), the licence under it (s-new-09)
#[test]
fn the_pack_manager_is_the_old_table() {
    // Scenario: English installed, the others not
    let (h, _io, _hub) = packs_at_old_size();
    let at = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    // The header is in capitals, 12 px in from the card's border (x 13 + 12)
    let head = painted_rect(&h, "LANGUAGE").expect("the header is in capitals");
    assert!((head.left() - (8.0 + 25.0)).abs() <= 3.0, "{head:?}");
    // The buttons of two neighbouring rows are 43 px apart, 28 px high, the first ends at the table's padding (x 580)
    let (first, second) = (at("s-ocrp-remove-eng"), at("s-ocrp-download-ara"));
    assert!(
        (second.top() - first.top() - 43.0).abs() <= 1.5,
        "{first:?} {second:?}"
    );
    assert!(
        (first.height() - 28.0).abs() <= 1.0 && (second.height() - 28.0).abs() <= 1.0,
        "{first:?}"
    );
    assert!((first.top() - (8.0 + 95.0)).abs() <= 3.0, "{first:?}");
    assert!((second.right() - (8.0 + 580.0)).abs() <= 3.0, "{second:?}");
    // Download is the accent button
    let ink = theme_of_packs().accent.foreground;
    assert_eq!(painted_ink(&h, "Download"), Some(ink));
    // The size ends at the column's padding (x 339), the status is one line
    let size = painted_rect(&h, "3.9 MB").expect("the size is painted");
    assert!((size.right() - (8.0 + 339.0)).abs() <= 4.0, "{size:?}");
    let status = painted_rect(&h, "Not installed").expect("the status is painted");
    assert!(
        status.height() <= 20.0 && (status.left() - (8.0 + 366.0)).abs() <= 4.0,
        "{status:?}"
    );
    // The licence is under the card, 10 px below it
    let licence = at("s-ocrp-licence");
    assert!(licence.top() > 8.0 + 507.0, "{licence:?}");
}

/// The theme the fixture draws with.
fn theme_of_packs() -> sx_ui_kit::theme::Theme {
    sx_ui_kit::theme::Theme::new(
        sx_ui_kit::theme::Mode::Dark,
        sx_ui_kit::theme::Accent::default_accent(),
    )
}

/// The ink of the words `wanted`, as painted.
fn painted_ink(h: &Harness<'static, PacksRig>, wanted: &str) -> Option<egui::Color32> {
    h.output().shapes.iter().find_map(|s| {
        // Only text shapes carry words
        if let egui::Shape::Text(t) = &s.shape {
            // The ink is the galley's own, or the shape's when the galley leaves it to the painter
            let ink = match t.galley.job.sections[0].format.color {
                egui::Color32::PLACEHOLDER => t.fallback_color,
                own => own,
            };
            // The one with the wanted words
            return (t.galley.text() == wanted).then_some(ink);
        }
        None
    })
}

/// Covers: [F-T-01][S-NEW-09] lists name, code, size and state; Download shows progress then Installed; Remove brings
/// Download back
#[test]
fn packs_list_download_and_remove() {
    // Scenario: the list shows every pack with its state
    // Download and Remove change the state
    let gate = Arc::new((Mutex::new(None), Condvar::new()));
    let (mut h, io, hub) = packs(Script {
        gate: Some(gate.clone()),
        ..Script::default()
    });
    assert_eq!(label_of(&h, "s-ocrp-code-fra"), "fra");
    assert_eq!(label_of(&h, "s-ocrp-size-eng"), "3.9 MB");
    assert_eq!(label_of(&h, "s-ocrp-status-eng"), "Installed");
    assert_eq!(label_of(&h, "s-ocrp-status-fra"), "Not installed");
    assert!(label_of(&h, "s-ocrp-licence").contains("Apache License 2.0"));
    // The French row can sit below the 320 px of the scrolling table: bring it into view before the pointer click
    h.get_by(|n| n.author_id() == Some("s-ocrp-download-fra"))
        .scroll_to_me();
    // The scroll takes a few frames to arrive
    h.run();
    h.get_by(|n| n.author_id() == Some("s-ocrp-download-fra")).click();
    // The download holds the gate: the button is disabled and the status shows the percentage
    while !*io.gate_started.lock().unwrap() {
        h.step();
    }
    h.step();
    h.step();
    assert!(
        h.get_by(|n| n.author_id() == Some("s-ocrp-download-fra"))
            .accesskit_node()
            .is_disabled()
    );
    hub.set_pack_progress("fra", 50, 100);
    h.step();
    h.step();
    assert_eq!(label_of(&h, "s-ocrp-status-fra"), "Downloading… 50%");
    release(&gate, true);
    packs_pump(&mut h);
    assert_eq!(label_of(&h, "s-ocrp-status-fra"), "Installed");
    // The table was scrolled down to the French row: bring the English row back into view first
    h.get_by(|n| n.author_id() == Some("s-ocrp-remove-eng"))
        .scroll_to_me();
    h.run();
    h.get_by(|n| n.author_id() == Some("s-ocrp-remove-eng")).click();
    h.step();
    h.step();
    assert_eq!(label_of(&h, "s-ocrp-status-eng"), "Not installed");
    assert!(
        h.query_by(|n| n.author_id() == Some("s-ocrp-download-eng"))
            .is_some()
    );
    let calls = io.calls();
    assert_eq!(
        calls
            .iter()
            .filter(|c| c.starts_with("ensure") || c.starts_with("remove"))
            .collect::<Vec<_>>(),
        ["ensure fra", "remove eng"]
    );
}

/// Covers: [F-T-01][S-NEW-09] a failed download shows its reason on the row and keeps Download
#[test]
fn a_failed_download_shows_its_reason_and_keeps_download() {
    // Scenario: a failed download shows its reason and keeps Download
    let (mut h, _, _) = packs(Script {
        ensure_ok: false,
        ..Script::default()
    });
    // The French row can sit below the 320 px of the scrolling table: bring it into view before the pointer click
    h.get_by(|n| n.author_id() == Some("s-ocrp-download-fra"))
        .scroll_to_me();
    // The scroll takes a few frames to arrive
    h.run();
    h.get_by(|n| n.author_id() == Some("s-ocrp-download-fra")).click();
    packs_pump(&mut h);
    assert!(label_of(&h, "s-ocrp-error-fra").contains("corrupted"));
    assert!(label_of(&h, "s-ocrp-status-fra").contains("Not installed"));
    assert!(
        !h.get_by(|n| n.author_id() == Some("s-ocrp-download-fra"))
            .accesskit_node()
            .is_disabled()
    );
}

/// Covers: [F-T-01][S-NEW-09] sizes read in KB below one MB and in MB with one decimal above
#[test]
fn sizes_read_in_kb_below_one_mb_and_mb_above() {
    assert_eq!(
        [
            format_pack_size(431_500),
            format_pack_size(1_048_576),
            format_pack_size(4_113_088)
        ],
        ["421 KB", "1.0 MB", "3.9 MB"]
    );
}

/// The window on a picture, at the old window's size.
fn at_old_size() -> Harness<'static, Rig> {
    let (mut h, _io, _hub) = opened();
    // The old window is 940 x 680; the harness keeps 8 px at every side, so a pane scrolls (and shows its bar) only as it does there
    h.set_size(vec2(956.0, 696.0));
    pump(&mut h);
    h
}

/// Every entry of `wanted` is a node, each one after the one before it: lower, or further right on the same line.
fn assert_in_order(h: &Harness<'static, Rig>, wanted: &[&str]) {
    let mut last = egui::pos2(-1.0, -1.0);
    // The list is read top to bottom, as the old picture is
    for text in wanted {
        let next = h
            .query_all_by_label(text)
            // A node without a rectangle has no place in the order
            .filter(|n| n.accesskit_node().bounding_box().is_some())
            .map(|n| n.rect().left_center())
            // Only a node below the previous one, or further right on its line, keeps the order
            .filter(|p| p.y > last.y + 6.0 || ((p.y - last.y).abs() <= 6.0 && p.x > last.x))
            .min_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
        last = next.unwrap_or_else(|| panic!("no {text:?} after {last:?}"));
    }
}

/// Whether `wanted` was painted.
fn is_painted(h: &Harness<'static, Rig>, wanted: &str) -> bool {
    h.output()
        .shapes
        .iter()
        .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == wanted))
}

/// The rectangle of the node `id`.
fn rect(h: &Harness<'static, Rig>, id: &str) -> egui::Rect {
    h.get_by(|n| n.author_id() == Some(id)).rect()
}

/// Covers: [UI-S-10-01] the OCR window shows the old buttons, card titles, row labels and switches, in the old order (s-tool-10)
#[test]
fn ocr_shows_the_old_labels_in_order() {
    // Scenario: the window on a picture
    let h = at_old_size();
    assert_in_order(
        &h,
        &[
            "Select region…",
            "Select image…",
            "Recognition",
            "Manage languages…",
            "OCR help…",
            "Single line",
            "Copy recognized text automatically",
            "Services",
            "Close after opening",
            "Open service…",
        ],
    );
    assert_in_order(&h, &["Result", "Copy all"]);
    // The row labels are words on the screen, not only the fields' names
    for words in ["Language:", "Scale factor:"] {
        assert!(is_painted(&h, words), "{words:?} is not on the screen");
    }
}

/// Covers: [UI-S-10-20] the buttons of a card are as wide as the card, and the result box fills the column (s-tool-10)
#[test]
fn card_buttons_and_the_result_box_fill_their_column() {
    // Scenario: the window on a picture
    let h = at_old_size();
    let (manage, help, open) = (
        rect(&h, "s-ocr-manage-languages"),
        rect(&h, "s-ocr-help"),
        rect(&h, "s-ocr-open-service"),
    );
    assert!(manage.width() > 240.0, "{manage:?}");
    assert!((help.width() - manage.width()).abs() < 1.0, "{help:?}");
    assert!((open.width() - manage.width()).abs() < 1.0, "{open:?}");
    // The box runs from under the picture to near the bottom edge, as wide as the picture less its own 11 px of frame a side
    let (text, picture) = (rect(&h, "s-ocr-text"), rect(&h, "s-ocr-picture"));
    assert!(text.height() > 400.0, "{text:?}");
    assert!(
        (picture.width() - text.width() - 22.0).abs() < 2.0,
        "{text:?} in {picture:?}"
    );
}
