//! The telemetry recorder over scripted OS fakes (plan v8 card K-02, spec `Recordly-analysis.md` §5.2).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::image::RgbaImage;
use sx_cursor_telemetry::{CursorShape, Interaction, Sample, from_json, from_lines};
use sx_feature_recording::telemetry::{CaptureArea, TelemetryDeps, TelemetryRecorder};
use sx_geometry::{Physical, Point, Rect};
use sx_kernel::observe::{MemorySink, RedactingLayer};
use sx_kernel::scheduler::{FakeClock, SystemClock};
use sx_platform::capture::CursorSnapshot;
use sx_platform::fake::{
    FakeCursorAndWallpaper, FakeGlobalHotkeys, FakeInputHooks, MemoryFileSystem, ScriptedWindowInspector,
};
use sx_platform::fs::FileSystem;
use sx_platform::input::MouseEvent;
use sx_platform::windows::WindowInfo;
use tracing_subscriber::layer::SubscriberExt;

const VIDEO: &str = "/rec/a.mkv";
const JSON: &str = "/rec/a.mkv.cursor.json";
const PART: &str = "/rec/a.mkv.cursor.json.part";

/// The fakes behind one recorder.
#[derive(Default)]
struct Rig {
    hooks: FakeInputHooks,
    hotkeys: FakeGlobalHotkeys,
    cursor: FakeCursorAndWallpaper,
    windows: ScriptedWindowInspector,
    fs: MemoryFileSystem,
    clock: FakeClock,
}

impl Rig {
    fn deps(&self) -> TelemetryDeps {
        TelemetryDeps {
            hooks: Arc::new(self.hooks.clone()),
            hotkeys: Arc::new(self.hotkeys.clone()),
            cursor: Arc::new(self.cursor.clone()),
            windows: Arc::new(self.windows.clone()),
            fs: Arc::new(self.fs.clone()),
            clock: Arc::new(self.clock.clone()),
        }
    }

    /// Puts the pointer somewhere on the virtual screen.
    fn point(&self, x: f64, y: f64) {
        self.cursor.set_cursor(Some(CursorSnapshot {
            image: RgbaImage {
                width: 1,
                height: 1,
                data: [0; 4].into(),
            },
            hotspot: Point::new(0.0, 0.0),
            position: Point::new(x, y),
            scale_factor: 1.0,
        }));
    }

    fn pass(&self, ms: u64) {
        self.clock.advance(Duration::from_millis(ms));
    }

    fn window_at(&self, x: f64) {
        self.windows.set_windows(
            vec![WindowInfo {
                id: "w1".into(),
                title: String::new(),
                process_name: String::new(),
                bounds: Rect::new(x, 0.0, 200.0, 100.0),
                is_minimized: false,
                is_maximized: false,
                parent_id: None,
            }],
            None,
        );
    }

    /// The samples of the finished file.
    fn file(&self) -> Vec<Sample> {
        let bytes = self.fs.read(Path::new(JSON)).unwrap();
        from_json(&String::from_utf8(bytes).unwrap()).unwrap()
    }
}

/// A 200x100 area that does not start at the origin of the screen.
fn area() -> CaptureArea {
    CaptureArea::Rect(Rect::<Physical>::new(500.0, 300.0, 200.0, 100.0))
}

/// Covers: [F-RL-REC-03]
#[test]
fn it_k02_1_positions_are_relative_to_the_area() {
    let rig = Rig::default();
    let recorder = TelemetryRecorder::without_worker(rig.deps(), area(), VIDEO);
    // The pointer goes from the area's corner to (100, 100) inside it
    for (x, y) in [(500.0, 300.0), (550.0, 350.0), (600.0, 400.0)] {
        rig.point(x, y);
        recorder.tick();
        rig.pass(33);
    }
    recorder.finish().unwrap();
    let got: Vec<_> = rig.file().iter().map(|s| (s.time_ms, s.cx, s.cy)).collect();
    assert_eq!(got, [(0.0, 0.0, 0.0), (33.0, 0.25, 0.5), (66.0, 0.5, 1.0)]);
}

/// Covers: [F-RL-REC-03]
#[test]
fn it_k02_1b_the_worker_samples_every_33_ms() {
    let rig = Rig::default();
    rig.point(600.0, 350.0);
    let deps = TelemetryDeps {
        clock: Arc::new(SystemClock::default()),
        ..rig.deps()
    };
    let recorder = TelemetryRecorder::start(deps, area(), VIDEO);
    std::thread::sleep(Duration::from_millis(1000));
    recorder.finish().unwrap();
    let samples = rig.file();
    // 1000 ms / 33 ms = 30 samples; the mean distance must not drift, single ticks may be late on a busy machine
    let (first, last) = (samples.first().unwrap().time_ms, samples.last().unwrap().time_ms);
    let mean = (last - first) / (samples.len() - 1) as f64;
    assert!(
        (28.0..=38.0).contains(&mean),
        "{mean} ms between {} samples",
        samples.len()
    );
    // The part file is gone once the final file is there
    assert!(!rig.fs.exists(Path::new(PART)));
}

/// Covers: [F-RL-REC-03]
#[test]
fn it_k02_2_a_press_and_its_release_are_samples_at_once() {
    let rig = Rig::default();
    let recorder = TelemetryRecorder::without_worker(rig.deps(), area(), VIDEO);
    assert!(recorder.hears_buttons());
    rig.pass(100);
    rig.hooks.inject(MouseEvent::Down(2, Point::new(550.0, 325.0)));
    rig.pass(80);
    rig.hooks.inject(MouseEvent::Up(2, Point::new(550.0, 325.0)));
    // A button the format does not know, and a move, leave nothing
    rig.hooks.inject(MouseEvent::Down(4, Point::new(550.0, 325.0)));
    rig.hooks.inject(MouseEvent::Move(Point::new(560.0, 325.0)));
    recorder.finish().unwrap();
    let got: Vec<_> = rig
        .file()
        .iter()
        .map(|s| (s.time_ms, s.interaction, s.mouse_button, s.cx, s.cy))
        .collect();
    assert_eq!(
        got,
        [
            (100.0, Some(Interaction::RightClick), Some(2), 0.25, 0.25),
            (180.0, Some(Interaction::MouseUp), Some(2), 0.25, 0.25),
        ]
    );
    // After the end the hook is stopped; stopping again is fine
    assert!(!rig.hooks.inject(MouseEvent::Down(1, Point::new(0.0, 0.0))));
    recorder.stop();
}

/// Covers: [F-RL-REC-04]
#[test]
fn it_k02_3_a_pause_leaves_no_samples_and_no_time() {
    let rig = Rig::default();
    rig.point(600.0, 350.0);
    let recorder = TelemetryRecorder::without_worker(rig.deps(), area(), VIDEO);
    rig.pass(33);
    recorder.tick();
    recorder.pause();
    // 500 ms of pause with a tick and a press inside it
    rig.pass(250);
    recorder.tick();
    rig.hooks.inject(MouseEvent::Down(1, Point::new(600.0, 350.0)));
    rig.pass(250);
    // The next tick continues where the time stopped
    recorder.resume();
    rig.pass(33);
    recorder.tick();
    recorder.finish().unwrap();
    let times: Vec<f64> = rig.file().iter().map(|s| s.time_ms).collect();
    assert_eq!(times, [33.0, 66.0]);
}

/// Covers: [F-RL-REC-14]
#[test]
fn it_k02_4_a_window_is_followed_while_it_moves() {
    let rig = Rig::default();
    rig.window_at(0.0);
    rig.point(50.0, 50.0);
    let start = Rect::new(0.0, 0.0, 200.0, 100.0);
    let recorder =
        TelemetryRecorder::without_worker(rig.deps(), CaptureArea::Window("w1".into(), start), VIDEO);
    recorder.tick();
    // The window and the pointer move together by 50 px
    rig.window_at(50.0);
    rig.point(100.0, 50.0);
    rig.pass(33);
    recorder.tick();
    // The window closes: its last place counts
    rig.windows.set_windows(Vec::new(), None);
    rig.pass(33);
    recorder.tick();
    recorder.finish().unwrap();
    let cx: Vec<f64> = rig.file().iter().map(|s| s.cx).collect();
    assert_eq!(cx, [0.25, 0.25, 0.25]);
}

/// Covers: [F-RL-REC-03]
#[test]
fn it_k02_5_a_crash_leaves_the_samples_up_to_the_last_write() {
    let rig = Rig::default();
    rig.point(600.0, 350.0);
    rig.fs.seed(Path::new(PART), b"left over from an older video\n");
    let recorder = TelemetryRecorder::without_worker(rig.deps(), area(), VIDEO);
    // 2.5 s of ticks, then nobody calls finish
    for _ in 0..25 {
        rig.pass(100);
        recorder.tick();
    }
    let part = String::from_utf8(rig.fs.read(Path::new(PART)).unwrap()).unwrap();
    let times: Vec<f64> = from_lines(&part).iter().map(|s| s.time_ms).collect();
    // The writes came at 1000 and 2000 ms and hold every sample once
    assert_eq!(times, (1..=20).map(|i| f64::from(i) * 100.0).collect::<Vec<_>>());
    assert!(!rig.fs.exists(Path::new(JSON)));
    // A final write that fails keeps the part, now with every sample that could be written
    rig.fs.set_failing(true);
    assert!(recorder.finish().is_err());
    rig.fs.set_failing(false);
    assert!(rig.fs.exists(Path::new(PART)));
    // Trying again completes it
    recorder.finish().unwrap();
    assert_eq!(rig.file().len(), 25);
}

/// Covers: [F-RL-REC-03]
#[test]
fn a_hidden_cursor_is_one_sample_until_it_is_back() {
    let rig = Rig::default();
    let recorder = TelemetryRecorder::without_worker(rig.deps(), area(), VIDEO);
    // The pointer is hidden for two of five ticks
    for shown in [true, false, false, true, true] {
        // Hidden means the OS gives no snapshot
        if shown {
            rig.point(550.0, 350.0);
        } else {
            rig.cursor.set_cursor(None);
        }
        recorder.tick();
        rig.pass(33);
    }
    recorder.finish().unwrap();
    let got: Vec<_> = rig
        .file()
        .iter()
        .map(|s| (s.time_ms, s.cx, s.cursor_visible))
        .collect();
    assert_eq!(
        got,
        [
            (0.0, 0.25, None),
            (33.0, 0.25, Some(false)),
            (99.0, 0.25, Some(true)),
            (132.0, 0.25, None)
        ]
    );
}

/// IT-U02-2: a change of the shape is written once; a shape the OS cannot name leaves no field.
/// Covers: [F-RL-REC-03]
#[test]
fn a_new_cursor_shape_is_written_once() {
    let rig = Rig::default();
    let recorder = TelemetryRecorder::without_worker(rig.deps(), area(), VIDEO);
    rig.point(550.0, 350.0);
    let seen = [
        Some(CursorShape::Arrow),
        Some(CursorShape::Arrow),
        Some(CursorShape::Text),
        Some(CursorShape::Text),
        None,
        Some(CursorShape::Arrow),
    ];
    // One tick each
    for shape in seen {
        rig.cursor.set_shape(shape);
        recorder.tick();
        rig.pass(33);
    }
    recorder.finish().unwrap();
    let got: Vec<_> = rig.file().iter().map(|s| s.cursor_shape).collect();
    let (arrow, text) = (Some(CursorShape::Arrow), Some(CursorShape::Text));
    assert_eq!(got, [arrow, None, text, None, None, arrow]);
}

/// The mark-zoom key as the OS knows it.
const MARK_KEY: &str = "CmdOrCtrl+Alt+Z";

/// IT-U03-1: a held key is one mark; the 500 ms count from the last accepted press. A pause accepts none.
/// Covers: [F-RL-REC-06]
#[test]
fn zoom_marks_keep_500_ms_between_them() {
    let rig = Rig::default();
    let recorder = TelemetryRecorder::without_worker(rig.deps(), area(), VIDEO);
    // One sample first, so that the marks have a place
    rig.point(550.0, 350.0);
    recorder.tick();
    // Presses at 0, 300 and 600 ms
    for _ in 0..3 {
        recorder.mark_zoom();
        rig.pass(300);
    }
    recorder.pause();
    rig.pass(1000);
    recorder.mark_zoom();
    recorder.finish().unwrap();
    let marks: Vec<_> = rig
        .file()
        .iter()
        .filter(|s| s.interaction == Some(Interaction::ManualZoom))
        .map(|s| (s.time_ms, s.cx, s.cy))
        .collect();
    assert_eq!(marks, [(0.0, 0.25, 0.5), (600.0, 0.25, 0.5)]);
}

/// IT-U03-2: the key is taken only while the recording runs, whichever way it ends. Covers: [F-RL-REC-06]
#[test]
fn the_mark_key_is_free_after_the_recording() {
    // A finished, a discarded and a kept recording
    for end in [
        |r: &TelemetryRecorder| r.finish().map(|_| ()).unwrap(),
        TelemetryRecorder::discard,
        TelemetryRecorder::stop,
    ] {
        let rig = Rig::default();
        let recorder = TelemetryRecorder::without_worker(rig.deps(), area(), VIDEO);
        assert_eq!(rig.hotkeys.accelerators(), [MARK_KEY]);
        end(&recorder);
        assert!(rig.hotkeys.accelerators().is_empty());
    }
}

/// IT-U03-3: another program owns the key: a warning in the log, and the recording goes on. Covers: [F-RL-REC-06]
#[test]
fn a_taken_mark_key_does_not_stop_the_recording() {
    // Another app has the key
    let rig = Rig::default();
    rig.hotkeys.occupy(MARK_KEY);
    rig.point(550.0, 350.0);
    let sink = Arc::new(MemorySink::new());
    let subscriber =
        tracing_subscriber::registry().with(RedactingLayer::new(vec![sink.clone()], Arc::new(|| 0)));
    tracing::subscriber::with_default(subscriber, || {
        let recorder = TelemetryRecorder::without_worker(rig.deps(), area(), VIDEO);
        recorder.tick();
        recorder.finish().unwrap();
    });
    // The recording goes on; the log says why there are no marks
    assert_eq!(rig.file().len(), 1);
    let warnings: Vec<_> = sink.entries().iter().map(|e| format!("{e:?}")).collect();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("mark-zoom key"), "{warnings:?}");
}
