//! The debug log window (S-SHELL-07), ported from `$TS packages/ui-dom/test/app-windows.test.tsx`. Every test names
//! the `$TS` case it ports.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use sx_feature_logs::LOGS_EN;
use sx_feature_logs::ui::window::DebugLogWindow;
use sx_kernel::ReadView;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_shell::SHELL_EN;
use sx_shell::host::{AboutLink, AppHost, AppInfo, HostOs, StartupState};
use sx_shell::intents::{Intent, Intents};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// A host that records what the window asked of it.
#[derive(Default)]
struct FakeHost {
    calls: Mutex<Vec<String>>,
}

impl AppHost for FakeHost {
    fn info(&self) -> AppInfo {
        AppInfo {
            version: "21.0.0".to_owned(),
            commit: "abc1234".to_owned(),
            os: HostOs::MacOs,
            arch: "arm64".to_owned(),
        }
    }
    fn update_status(&self, _: &ReadView) -> Option<&'static str> {
        None
    }
    fn setting(&self, _: &ReadView, _: &str) -> Option<Value> {
        None
    }
    fn startup(&self) -> StartupState {
        StartupState::Unknown
    }
    fn set_startup(&self, _: bool) {}
    fn open_link(&self, _: AboutLink) {}
    fn open_log_file(&self) {
        self.calls.lock().unwrap().push("open-log".to_owned());
    }
    fn open_app_folder(&self) {
        self.calls.lock().unwrap().push("open-app".to_owned());
    }
    fn upload_log(&self, text: &str) {
        self.calls.lock().unwrap().push(format!("upload-log:{text}"));
    }
}

struct Rig {
    window: DebugLogWindow,
    host: Arc<FakeHost>,
    lines: Vec<String>,
    i18n: I18n,
    theme: Theme,
    intents: Intents,
}

fn harness(lines: &[&str]) -> Harness<'static, Rig> {
    let host = Arc::new(FakeHost::default());
    let mut i18n = I18n::new();
    // The catalogs the window reads
    for (feature, ftl) in [("kernel", KERNEL_EN), ("shell", SHELL_EN), ("logs", LOGS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    let rig = Rig {
        window: DebugLogWindow::new(host.clone()),
        host,
        lines: lines.iter().map(|l| (*l).to_owned()).collect(),
        i18n,
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        intents: Intents::default(),
    };
    // Steps: install the kit, draw the window over the rig's lines
    let mut h = Harness::builder()
        .with_size(egui::vec2(866.0, 616.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                rig.theme.apply(ui.ctx());
                rig.window
                    .frame(ui, &rig.theme, &rig.i18n, &rig.lines, &mut rig.intents);
            },
            rig,
        );
    h.run();
    h
}

fn click(h: &mut Harness<'static, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run();
}

fn has(h: &Harness<'static, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

/// The log text the window shows.
fn text_of(h: &Harness<'static, Rig>) -> String {
    h.get_by(|n| n.author_id() == Some("s-debuglog-text"))
        .value()
        .unwrap_or_default()
}

fn calls(h: &Harness<'static, Rig>) -> Vec<String> {
    h.state().host.calls.lock().unwrap().clone()
}

/// Ported: "shows the history, appends new lines live, and its buttons call the host"
/// Covers: [S-SHELL-07]
/// Covers: [F-APP-21]
#[test]
fn shows_the_history_appends_live_lines_and_its_buttons_call_the_host() {
    // Scenario: history, a live line, components, open file, startup folder
    let mut h = harness(&["first line", "second line"]);
    assert_eq!(text_of(&h), "first line\nsecond line");
    h.state_mut().lines.push("live line".to_owned());
    h.run();
    assert!(text_of(&h).ends_with("live line"));
    click(&mut h, "s-debuglog-versions");
    assert!(text_of(&h).contains("ShareX 21.0.0 (abc1234), macOS arm64"));
    click(&mut h, "s-debuglog-open");
    click(&mut h, "s-debuglog-startup");
    assert_eq!(calls(&h), ["open-log", "open-app"]);
}

/// Ported: "Upload log… asks first; Cancel and Esc keep the log local, Upload sends the whole text"
/// Covers: [S-SHELL-07]
/// Covers: [F-APP-21]
#[test]
fn upload_asks_first_cancel_and_escape_keep_the_log_local_and_upload_sends_the_text() {
    // Scenario: open the confirmation, cancel, open again, Esc, then confirm
    let mut h = harness(&["first line", "second line"]);
    click(&mut h, "s-debuglog-upload");
    assert!(has(&h, "s-debuglog-upload-dialog"));
    h.get_by_label_contains("sensitive information");
    click(&mut h, "s-debuglog-upload-cancel");
    assert!(!has(&h, "s-debuglog-upload-dialog"));
    click(&mut h, "s-debuglog-upload");
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(!has(&h, "s-debuglog-upload-dialog"));
    // Nothing was uploaded by Cancel or Esc
    assert!(calls(&h).is_empty());
    click(&mut h, "s-debuglog-upload");
    click(&mut h, "s-debuglog-upload-confirm");
    assert_eq!(calls(&h), ["upload-log:first line\nsecond line"]);
}

/// Ported: "Copy all puts every line on the clipboard"
/// Covers: [S-SHELL-07]
/// Covers: [F-APP-21]
#[test]
fn copy_all_puts_every_line_on_the_clipboard() {
    // Copy all hands the whole text to the shell as one intent
    let mut h = harness(&["first line", "second line"]);
    click(&mut h, "s-debuglog-copy");
    let copied: Vec<String> = h
        .state_mut()
        .intents
        .drain()
        .into_iter()
        .filter_map(|i| {
            // Only the copy intents matter
            if let Intent::CopyText(t) = i {
                Some(t)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(copied, ["first line\nsecond line"]);
}

/// Covers: [S-SHELL-07]
#[test]
fn an_empty_log_asks_for_no_upload_confirmation() {
    // Original: the confirmation opens only when there is text to upload
    let mut h = harness(&[]);
    click(&mut h, "s-debuglog-upload");
    assert!(!has(&h, "s-debuglog-upload-dialog"));
    assert!(calls(&h).is_empty());
}

/// The rectangle of the node with author id `id`, measured from the corner of the 850 x 600 window (the harness insets the ui by 8).
fn rect_of(h: &Harness<'static, Rig>, id: &str) -> egui::Rect {
    h.get_by(|n| n.author_id() == Some(id))
        .rect()
        .translate(egui::vec2(-8.0, -8.0))
}

/// Covers: [UI-S-03-06][S-SHELL-07] the toolbar of the old picture `s-shell-07` (850 x 600): four bordered 28 px buttons with their glyphs
/// start 10 px from the left and 6 px from the top, 4 px apart, in a band 40 px high with its line at y = 40.
#[test]
fn the_toolbar_has_four_small_bordered_buttons_4_px_apart_in_a_40_px_band() {
    let h = harness(&["a"]);
    let ids = [
        "s-debuglog-versions",
        "s-debuglog-copy",
        "s-debuglog-open",
        "s-debuglog-upload",
    ];
    let rects: Vec<egui::Rect> = ids.iter().map(|id| rect_of(&h, id)).collect();
    // 1. The first button: 10 px from the left, 6 px from the top, 28 px high
    assert_eq!(
        (rects[0].min.x, rects[0].min.y, rects[0].height()),
        (10.0, 6.0, 28.0),
        "{rects:?}"
    );
    // 2. Every button is as high as the first and starts 4 px after the one before
    for pair in rects.windows(2) {
        assert_eq!((pair[1].min.y, pair[1].height()), (6.0, 28.0), "{pair:?}");
        assert!(
            (pair[1].min.x - pair[0].max.x - 4.0).abs() < 0.01,
            "gap of {pair:?}"
        );
    }
}

/// Covers: [UI-S-03-06][S-SHELL-07] the log well fills the window between the toolbar and the footer: its box is 12 px in from the sides and
/// below the band's line, the text inside the border and the 12 px / 10 px padding (x = 25, width 800, bottom 545), and the footer is
/// the 32 px bar at the bottom edge with the link in it.
#[test]
fn the_log_well_fills_the_window_between_the_toolbar_and_the_footer() {
    let h = harness(&["a", "b"]);
    // 1. The text: 800 wide from x = 25; its box ends 12 px above the footer (545 + 10 + 1 + 12 = 568)
    let text = rect_of(&h, "s-debuglog-text");
    assert_eq!(
        (text.min.x, text.width(), text.max.y),
        (25.0, 800.0, 545.0),
        "text {text:?}"
    );
    // 2. The first line starts below the band (41) and the well's 12 px, the border and the 10 px padding
    assert_eq!(text.min.y, 64.0, "text {text:?}");
    // 3. The footer: the bar is 32 px high at the bottom edge; the link sits in it
    let bar = rect_of(&h, "s-debuglog-status");
    let link = rect_of(&h, "s-debuglog-startup");
    assert_eq!((bar.min.y, bar.height()), (568.0, 32.0), "bar {bar:?}");
    assert!(
        link.min.y >= bar.min.y && link.max.y <= bar.max.y,
        "link {link:?} in bar {bar:?}"
    );
}

/// Covers: [UI-S-03-06][S-SHELL-07][F-APP-21] the newest line stays in view: with a hundred lines the end of the text sits at the bottom
/// of the box, and the first lines are scrolled out above it.
#[test]
fn the_newest_line_stays_in_view_in_a_long_log() {
    let lines: Vec<String> = (0..100).map(|i| format!("line {i}")).collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let h = harness(&refs);
    let text = rect_of(&h, "s-debuglog-text");
    // The end of the text is at the box's bottom edge, the start far above the window
    assert_eq!(text.max.y, 545.0, "text {text:?}");
    assert!(text.min.y < 0.0, "text {text:?}");
}
