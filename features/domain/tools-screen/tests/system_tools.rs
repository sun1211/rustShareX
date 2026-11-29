//! The window tools, the clipboard viewer and the network monitor services, ported from the `$TS`
//! `window-tools-service`, `clipboard-viewer-service` and `network-monitor-service`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex, PoisonError};
use sx_feature_tools_screen::system::clipboard::{ClipboardViewerService, Preview};
use sx_feature_tools_screen::system::network::{NetworkMonitorService, Probe, ProbeResult};
use sx_feature_tools_screen::system::windows::{
    BorderlessOptions, MemoryOptions, OptionsStore, WindowToolsService,
};
use sx_geometry::Rect;
use sx_platform::clipboard::Clipboard;
use sx_platform::fake::{RecordingClipboard, ScriptedWindowInspector};
use sx_platform::windows::{WindowDetail, WindowInfo};
use sx_tools_data::network_monitor::MonitorStatus;

/// One top-level window.
fn win(id: &str, title: &str, process: &str, parent: Option<&str>) -> WindowInfo {
    WindowInfo {
        id: id.to_owned(),
        title: title.to_owned(),
        process_name: process.to_owned(),
        bounds: Rect::new(10.0, 20.0, 300.0, 200.0),
        is_minimized: false,
        is_maximized: false,
        parent_id: parent.map(str::to_owned),
    }
}

/// A service over a scripted desktop of Notepad, a titleless ghost and a minimised window.
fn tools() -> (WindowToolsService, ScriptedWindowInspector, Arc<MemoryOptions>) {
    let desktop = ScriptedWindowInspector::new();
    // Window 3 is minimised, so the borderless list must leave it out
    let mut minimized = win("3", "Hidden", "hidden", None);
    minimized.is_minimized = true;
    desktop.set_windows(
        vec![
            win("1", "Notepad", "notepad", None),
            win("2", "", "ghost", None),
            minimized,
            win("4", "Edit", "notepad", Some("1")),
        ],
        Some("1"),
    );
    // The options store is shared with the caller so a test can read what the service saved
    let options = Arc::new(MemoryOptions::default());
    let service = WindowToolsService::new(
        Arc::new(desktop.clone()),
        Arc::new(desktop.clone()),
        Arc::clone(&options) as Arc<dyn OptionsStore>,
    );
    (service, desktop, options)
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-22] the window list holds the titled, visible windows only
#[test]
fn the_borderless_list_skips_untitled_and_minimised_windows() {
    // Scenario: Notepad, a ghost without title and a minimised window; only Notepad is offered
    let (service, _desktop, _options) = tools();
    let state = service.borderless_state();
    let titles: Vec<&str> = state.windows.iter().map(|w| w.title.as_str()).collect();
    assert_eq!(titles, ["Notepad"]);
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-22] the remembered title shows only while Remember window title is on
#[test]
fn the_remembered_title_follows_the_remember_option() {
    // Scenario: a stored title is hidden when remembering is off and shown when it is on
    let (service, _desktop, options) = tools();
    options.set(BorderlessOptions {
        remember_window_title: false,
        window_title: "Calc".to_owned(),
        ..BorderlessOptions::default()
    });
    assert_eq!(service.borderless_state().options.window_title, "");
    options.set(BorderlessOptions {
        remember_window_title: true,
        window_title: "Calc".to_owned(),
        ..BorderlessOptions::default()
    });
    assert_eq!(service.borderless_state().options.window_title, "Calc");
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-22] a title matches exactly first, then by containing text, ignoring case
#[test]
fn toggling_finds_the_window_by_title_and_flips_it_back() {
    // Scenario: "notepad" matches Notepad; the second toggle restores the border; an unknown title is refused
    let (service, desktop, _options) = tools();
    assert_eq!(service.toggle_borderless("notepad"), Ok(()));
    assert_eq!(service.toggle_borderless("  NOTE "), Ok(()));
    assert_eq!(desktop.calls(), ["borderless:1:true", "borderless:1:false"]);
    assert_eq!(
        service.toggle_borderless("nothing like it"),
        Err("Unable to find a window with the specified title.".to_owned())
    );
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-22] an empty title selects nothing
#[test]
fn an_empty_title_is_refused() {
    // Scenario: blank text finds no window and calls nothing
    let (service, desktop, _options) = tools();
    assert_eq!(
        service.toggle_borderless("   "),
        Err("Unable to find a window with the specified title.".to_owned())
    );
    assert!(desktop.calls().is_empty());
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-22] a platform refusal is shown with the toggle prefix
#[test]
fn a_platform_refusal_carries_its_reason() {
    // Scenario: the window vanishes between the list and the toggle (the fake reports it as not found)
    let desktop = ScriptedWindowInspector::new();
    desktop.set_windows(vec![win("1", "Notepad", "notepad", None)], None);
    let controller = ScriptedWindowInspector::new();
    let service = WindowToolsService::new(
        Arc::new(desktop),
        Arc::new(controller),
        Arc::new(MemoryOptions::default()),
    );
    // The controller refuses, so the toggle must come back as an error with the reason
    let Err(message) = service.toggle_borderless("Notepad") else {
        panic!("the toggle must be refused");
    };
    assert!(
        message.starts_with("Unable to toggle the selected window. "),
        "{message}"
    );
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-22] a successful toggle remembers the title only when asked
#[test]
fn a_toggle_remembers_the_title_when_asked() {
    // Scenario: remember on keeps the typed title, remember off clears it
    let (service, _desktop, options) = tools();
    options.set(BorderlessOptions {
        remember_window_title: true,
        ..BorderlessOptions::default()
    });
    service.toggle_borderless(" Notepad ").unwrap();
    assert_eq!(options.get().window_title, "Notepad");
    options.set(BorderlessOptions::default());
    service.toggle_borderless("Notepad").unwrap();
    assert_eq!(options.get().window_title, "");
}

/// Covers: [F-T-24][FS-15-11] the active window is flipped and a missing one is refused
#[test]
fn the_active_window_is_flipped() {
    // Scenario: borderless and top-most of the active window, then no active window at all
    let (service, desktop, _options) = tools();
    assert_eq!(service.toggle_active_borderless(), Ok(()));
    assert_eq!(service.toggle_active_top_most(), Ok(()));
    assert_eq!(desktop.calls(), ["borderless:1:true", "top-most:1:true"]);
    desktop.set_windows(Vec::new(), None);
    assert_eq!(
        service.toggle_active_top_most(),
        Err("There is no active window.".to_owned())
    );
}

/// Covers: [F-T-25][FS-15-12][S-TOOL-23] the inspection lists the platform rows and the type
#[test]
fn an_inspection_lists_the_rows_and_copies_as_text() {
    // Scenario: Notepad with an extra platform row; the child reports Control
    let (service, desktop, _options) = tools();
    desktop.set_details(
        "1",
        vec![WindowDetail {
            name: "Class name".to_owned(),
            value: "Notepad".to_owned(),
        }],
    );
    let inspection = service.inspect("1").expect("Notepad exists");
    let names: Vec<&str> = inspection.rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Window handle",
            "Window title",
            "Process name",
            "Window rectangle",
            "Class name"
        ]
    );
    assert_eq!(inspection.rows[3].value, "X: 10 Y: 20 / Width: 300 Height: 200");
    assert!(
        inspection
            .text
            .starts_with("Window handle: 1\nWindow title: Notepad")
    );
    assert!(!inspection.is_control);
    assert!(service.inspect("4").expect("the child exists").is_control);
    assert!(service.inspect("99").is_none());
}

/// Covers: [F-T-25][FS-15-12][S-TOOL-23] Always on top follows the platform and a refusal leaves it off
#[test]
fn top_most_changes_only_when_the_platform_accepts() {
    // Scenario: on then off is remembered; an unknown window is refused and stays off
    let (service, _desktop, _options) = tools();
    assert_eq!(service.set_top_most("1", true), Ok(()));
    assert!(service.inspect("1").unwrap().top_most);
    assert_eq!(service.set_top_most("1", false), Ok(()));
    assert!(!service.inspect("1").unwrap().top_most);
    assert!(service.set_top_most("99", true).is_err());
}

/// Covers: [F-T-25][FS-15-12][S-TOOL-23] the opacity is clamped into 10..100 and remembered
#[test]
fn opacity_is_clamped_and_remembered() {
    // Scenario: 3 becomes 10, 250 becomes 100
    let (service, desktop, _options) = tools();
    assert_eq!(service.set_opacity("1", 3), Ok(()));
    assert_eq!(service.inspect("1").unwrap().opacity, 10);
    assert_eq!(service.set_opacity("1", 250), Ok(()));
    assert_eq!(service.inspect("1").unwrap().opacity, 100);
    assert_eq!(desktop.calls(), ["opacity:1:10", "opacity:1:100"]);
}

/// A clipboard with the given content.
fn viewer() -> (ClipboardViewerService, Arc<RecordingClipboard>) {
    let clipboard = Arc::new(RecordingClipboard::new());
    (
        ClipboardViewerService::new(Arc::clone(&clipboard) as Arc<dyn Clipboard>),
        clipboard,
    )
}

/// A PNG of the given size.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    // 8-bit RGBA, all white: the content does not matter, only the header size the service reads
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer
        .write_image_data(&vec![255u8; (width * height * 4) as usize])
        .unwrap();
    drop(writer);
    out
}

/// Covers: [F-T-28][FS-15-12][S-TOOL-26] text is listed with its character count
#[test]
fn text_is_a_format_with_its_length() {
    // Scenario: five characters on the clipboard
    let (service, clipboard) = viewer();
    clipboard.write_text("hello").unwrap();
    let snapshot = service.snapshot();
    assert_eq!(snapshot.error, None);
    assert_eq!(snapshot.formats.len(), 1);
    assert_eq!(snapshot.formats[0].id, "text");
    assert_eq!(snapshot.formats[0].detail, "Text / 5 characters");
    assert_eq!(service.preview("text"), Preview::Text("hello".to_owned()));
}

/// Covers: [F-T-28][FS-15-12][S-TOOL-26] an image is listed with its size and previews as a picture
#[test]
fn an_image_is_a_format_with_its_size() {
    // Scenario: a 2 x 3 PNG
    let (service, clipboard) = viewer();
    clipboard.write_image(&png(2, 3)).unwrap();
    let snapshot = service.snapshot();
    assert_eq!(snapshot.formats[0].id, "image");
    assert_eq!(snapshot.formats[0].detail, "Image / 2 × 3 px");
    // The preview of an image format carries the picture's size
    let Preview::Image { width, height, .. } = service.preview("image") else {
        panic!("an image preview");
    };
    assert_eq!((width, height), (Some(2), Some(3)));
}

/// Covers: [F-T-28][FS-15-12][S-TOOL-26] files are counted and previewed as their paths
#[test]
fn files_are_counted_in_singular_and_plural() {
    // Scenario: one file, then two
    let (service, clipboard) = viewer();
    clipboard.write_files(&["/a/one.txt".into()]).unwrap();
    assert_eq!(service.snapshot().formats[0].detail, "Files / 1 file");
    clipboard
        .write_files(&["/a/one.txt".into(), "/a/two.txt".into()])
        .unwrap();
    assert_eq!(service.snapshot().formats[0].detail, "Files / 2 files");
    assert_eq!(
        service.preview("files"),
        Preview::Text("/a/one.txt\n/a/two.txt".to_owned())
    );
}

/// Covers: [F-T-28][FS-15-12][S-TOOL-26] an empty clipboard has no formats and Clear empties it
#[test]
fn an_empty_clipboard_has_no_formats_and_clear_empties() {
    // Scenario: nothing, then text, then Clear
    let (service, clipboard) = viewer();
    assert!(service.snapshot().formats.is_empty());
    assert_eq!(
        service.preview("text"),
        Preview::Empty("The clipboard is empty".to_owned())
    );
    clipboard.write_text("x").unwrap();
    service.clear();
    assert!(service.snapshot().formats.is_empty());
}

/// A probe that answers from a script and counts its calls.
struct Scripted {
    answers: Mutex<Vec<ProbeResult>>,
    calls: Mutex<u32>,
}

impl Scripted {
    /// A probe answering `answers` in order; the last answer repeats.
    fn new(answers: Vec<ProbeResult>) -> Arc<Self> {
        Arc::new(Self {
            answers: Mutex::new(answers),
            calls: Mutex::new(0),
        })
    }
}

impl Probe for Scripted {
    fn check(&self, _target: &str, _timeout_ms: u64) -> ProbeResult {
        *self.calls.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        // The last answer repeats
        if answers.len() > 1 {
            answers.remove(0)
        } else {
            answers[0]
        }
    }
}

/// A monitor over the probe with a clock that moves one second per read.
fn monitor(probe: Arc<Scripted>) -> NetworkMonitorService {
    let ticks = Arc::new(Mutex::new(1_000_000_i64));
    NetworkMonitorService::new(
        probe,
        Arc::new(move || {
            let mut t = ticks.lock().unwrap_or_else(PoisonError::into_inner);
            // Each read of the clock is one second later than the last, so samples have distinct times
            *t += 1000;
            *t
        }),
        0,
    )
}

/// An answer.
fn ok(ms: f64) -> ProbeResult {
    ProbeResult {
        ok: true,
        latency_ms: Some(ms),
    }
}

/// No answer.
fn down() -> ProbeResult {
    ProbeResult {
        ok: false,
        latency_ms: None,
    }
}

/// Covers: [F-T-30][FS-15-11][S-TOOL-28] a new monitor says checking and has empty tiles
#[test]
fn a_new_monitor_is_checking_with_empty_tiles() {
    // Scenario: the initial view
    let view = monitor(Scripted::new(vec![ok(1.0)])).view();
    assert_eq!(view.status, "checking");
    assert!(!view.monitoring);
    assert_eq!(view.summary.current_text, "—");
    assert_eq!(view.disconnects, 0);
    assert_eq!(view.target_id, "auto");
    assert_eq!(view.interval_id, "2");
    assert_eq!(view.range_id, "5m");
}

/// Covers: [F-T-30][FS-15-11][S-TOOL-28] a good check connects once and fills the tiles
#[test]
fn a_good_check_connects_once() {
    // Scenario: two good checks give one Connected event and the latency tiles
    let service = monitor(Scripted::new(vec![ok(10.0), ok(20.0)]));
    service.round();
    service.round();
    let view = service.view();
    assert_eq!(view.status, "connected");
    assert_eq!(view.events.len(), 1);
    assert_eq!(view.events[0].status, MonitorStatus::Connected);
    assert_eq!(view.summary.current_text, "20 ms");
    assert_eq!(view.summary.average_text, "15 ms");
    assert_eq!(view.chart.len(), 2);
}

/// Covers: [F-T-30][FS-15-11][S-TOOL-28] a failure is confirmed once before it counts as a disconnect
#[test]
fn a_failure_is_confirmed_once_before_it_disconnects() {
    // Scenario: connected, then a blip that recovers (no event), then two failures (one Disconnected)
    let probe = Scripted::new(vec![ok(5.0), down(), ok(6.0), down(), down()]);
    let service = monitor(Arc::clone(&probe));
    service.round();
    // The blip: the failed check is repeated and answers
    service.round();
    assert_eq!(service.view().status, "connected");
    assert_eq!(service.view().events.len(), 1);
    // A real outage: the repeat fails as well
    service.round();
    let view = service.view();
    assert_eq!(view.status, "disconnected");
    assert_eq!(view.disconnects, 1);
    assert_eq!(view.events.len(), 2);
}

/// Covers: [F-T-30][FS-15-11][S-TOOL-28] choices are stored and Pause before an answer says paused
#[test]
fn choices_are_stored_and_pause_before_an_answer_says_paused() {
    // Scenario: set the three choices, start nothing, stop
    let service = monitor(Scripted::new(vec![ok(1.0)]));
    service.set_target("google");
    service.set_interval("10");
    service.set_range("session");
    let view = service.view();
    assert_eq!(
        (
            view.target_id.as_str(),
            view.interval_id.as_str(),
            view.range_id.as_str()
        ),
        ("google", "10", "session")
    );
    // Begin marks the monitor running without starting the worker, so the answer cannot race
    assert!(service.begin());
    service.stop();
    assert_eq!(service.view().status, "paused");
    assert!(!service.view().monitoring);
}

/// Covers: [F-T-30][FS-15-11][S-TOOL-28] Copy all needs events; Clear log empties them
#[test]
fn the_log_buttons_work_on_the_events() {
    // Scenario: nothing to copy, then one event is copied as text and cleared
    let service = monitor(Scripted::new(vec![ok(1.0)]));
    assert_eq!(service.copy_text(), None);
    service.round();
    let text = service.copy_text().expect("one event");
    assert!(text.ends_with("- Connected."), "{text}");
    service.clear_events();
    assert!(service.view().events.is_empty());
}
