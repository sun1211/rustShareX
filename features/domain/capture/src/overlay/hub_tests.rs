use super::*;
use crate::ports::SelectMode;
use std::thread;
use std::time::{Duration, Instant};
use sx_geometry::{Physical, Rect};
use sx_platform::capture::CapturedFrame;
use sx_platform::fake::ScriptedWindowInspector;
use sx_platform::windows::WindowInfo;

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect<Physical> {
    Rect::new(x, y, w, h)
}

fn frame(x: f64, y: f64, w: u32, h: u32, scale: f64) -> CapturedFrame {
    CapturedFrame {
        image: RgbaImage {
            width: w,
            height: h,
            data: vec![7; (w * h * 4) as usize].into(),
        },
        bounds: rect(x, y, f64::from(w), f64::from(h)),
        scale_factor: scale,
    }
}

fn window(id: &str, parent: Option<&str>, bounds: Rect<Physical>, minimized: bool) -> WindowInfo {
    WindowInfo {
        id: id.into(),
        title: id.into(),
        process_name: "p".into(),
        bounds,
        is_minimized: minimized,
        is_maximized: false,
        parent_id: parent.map(str::to_owned),
    }
}

fn inspector() -> Arc<ScriptedWindowInspector> {
    let i = ScriptedWindowInspector::new();
    i.set_windows(
        vec![
            window("101", None, rect(20.0, 30.0, 120.0, 80.0), false),
            window("201", Some("101"), rect(30.0, 40.0, 40.0, 20.0), false),
            window("min", None, rect(0.0, 0.0, 50.0, 50.0), true),
            window("empty", None, rect(0.0, 0.0, 0.0, 0.0), false),
        ],
        None,
    );
    Arc::new(i)
}

/// Starts a `select` on a thread and returns its handle with the hub (the answer arrives through `finish`).
fn start(
    hub: &Arc<OverlayHub>,
    frames: Vec<CapturedFrame>,
    annotate: bool,
    options: RegionCaptureOptions,
) -> thread::JoinHandle<Option<Selection>> {
    let hub = hub.clone();
    thread::spawn(move || {
        hub.select(&SelectRequest {
            frames: &frames,
            mode: SelectMode::Rectangle,
            allow_annotation: annotate,
            live: false,
            options: &options,
            last_region: None,
        })
    })
}

/// Waits until the hub shows a request (the flow thread has published it).
fn wait_session(hub: &OverlayHub) -> Arc<Session> {
    // Wait up to 5 s: the selector runs on its own thread
    let end = Instant::now() + Duration::from_secs(5);
    // Poll until the UI-side session appears
    while Instant::now() < end {
        // The session is ready once the UI side has it
        if let Some(s) = hub.session() {
            return s;
        }
        thread::sleep(Duration::from_millis(2));
    }
    panic!("no session within 5 s");
}

fn hub() -> Arc<OverlayHub> {
    Arc::new(OverlayHub::new(Some(inspector())))
}

fn pick(x: f64) -> Selection {
    Selection {
        rect: rect(x, 10.0, 300.0, 200.0),
        window_id: None,
        annotated: None,
    }
}

/// Covers: [F-RGN-01] [F-RGN-22] each display gets its own frame, bounds and scale, with the union of all displays; the first answer resolves and clears
#[test]
fn shows_every_display_and_resolves_with_the_first_result() {
    let hub = hub();
    let job = start(
        &hub,
        vec![frame(0.0, 0.0, 4, 2, 1.0), frame(4.0, 0.0, 6, 2, 2.0)],
        false,
        RegionCaptureOptions::default(),
    );
    let s = wait_session(&hub);
    // 1. Both displays with their own frames, and the union spans them
    let seen: Vec<_> = s
        .displays
        .iter()
        .map(|d| {
            (
                d.spec.display_id.clone(),
                d.spec.bounds.x,
                d.frame.width,
                d.spec.scale_factor,
            )
        })
        .collect();
    assert_eq!(
        seen,
        [("1".to_owned(), 0.0, 4, 1.0), ("2".to_owned(), 4.0, 6, 2.0)]
    );
    assert_eq!(s.virtual_bounds, rect(0.0, 0.0, 10.0, 2.0));
    // 2. The answer resolves the flow and nothing stays on screen
    hub.finish(s.id, Some(pick(5.0)));
    assert_eq!(job.join().unwrap(), Some(pick(5.0)));
    assert!(hub.session().is_none());
}

/// Covers: [F-RGN-22] a cancel resolves as cancelled; late, duplicate and foreign answers are ignored
#[test]
fn cancel_wins_and_late_or_foreign_answers_are_ignored() {
    let hub = hub();
    let job = start(
        &hub,
        vec![frame(0.0, 0.0, 2, 2, 1.0)],
        false,
        RegionCaptureOptions::default(),
    );
    let s = wait_session(&hub);
    // A foreign id does nothing, the cancel ends it, a later pick finds nobody
    hub.finish(s.id + 99, Some(pick(1.0)));
    assert!(hub.session().is_some());
    hub.finish(s.id, None);
    hub.finish(s.id, Some(pick(2.0)));
    assert_eq!(job.join().unwrap(), None);
}

/// Covers: [F-RGN-01] a second request replaces the first, which resolves cancelled
#[test]
fn a_second_request_replaces_the_first() {
    let hub = hub();
    let first = start(
        &hub,
        vec![frame(0.0, 0.0, 2, 2, 1.0)],
        false,
        RegionCaptureOptions::default(),
    );
    let one = wait_session(&hub);
    let second = start(
        &hub,
        vec![frame(0.0, 0.0, 2, 2, 1.0)],
        false,
        RegionCaptureOptions::default(),
    );
    // The first resolves cancelled as soon as the second is on screen
    assert_eq!(first.join().unwrap(), None);
    let two = wait_session(&hub);
    assert_ne!(one.id, two.id);
    hub.finish(two.id, Some(pick(3.0)));
    assert_eq!(second.join().unwrap(), Some(pick(3.0)));
}

/// Covers: [F-RGN-01] empty frames mean nothing to select; recover (cancel) ends a waiting request
#[test]
fn empty_frames_cancel_and_cancel_ends_a_waiting_request() {
    let hub = hub();
    let options = RegionCaptureOptions::default();
    let sel = hub.select(&SelectRequest {
        frames: &[],
        mode: SelectMode::Rectangle,
        allow_annotation: false,
        live: false,
        options: &options,
        last_region: None,
    });
    assert_eq!(sel, None);
    let job = start(&hub, vec![frame(0.0, 0.0, 2, 2, 1.0)], false, options);
    wait_session(&hub);
    hub.cancel();
    assert_eq!(job.join().unwrap(), None);
    // Nothing waiting: a cancel changes nothing
    hub.cancel();
}

/// Covers: [F-RGN-19] [FS-05-04] the annotated pixels travel back with the selection and window ids too
#[test]
fn annotated_pixels_and_window_id_travel_back() {
    // A selection with annotated pixels must come back from the hub unchanged
    let hub = hub();
    let job = start(
        &hub,
        vec![frame(0.0, 0.0, 2, 2, 1.0)],
        true,
        RegionCaptureOptions::default(),
    );
    let s = wait_session(&hub);
    assert!(s.allow_annotation);
    let annotated = RgbaImage {
        width: 3,
        height: 1,
        data: vec![1; 12].into(),
    };
    let answer = Selection {
        rect: rect(10.0, 10.0, 3.0, 1.0),
        window_id: Some("101".into()),
        annotated: Some(annotated),
    };
    hub.finish(s.id, Some(answer.clone()));
    assert_eq!(job.join().unwrap(), Some(answer));
}

/// Covers: [F-RGN-10] [F-RGN-11] windows: minimised and empty are dropped, controls come first, controls only when detected, none when off
#[test]
fn window_rectangles_follow_the_detection_options() {
    // Three requests with different detection options give different window lists
    let hub = hub();
    let ids = |options: RegionCaptureOptions| {
        let job = start(&hub, vec![frame(0.0, 0.0, 2, 2, 1.0)], false, options);
        let s = wait_session(&hub);
        hub.finish(s.id, None);
        job.join().unwrap();
        s.windows.iter().map(|w| w.id.clone()).collect::<Vec<_>>()
    };
    let base = RegionCaptureOptions {
        detect_windows: true,
        detect_controls: true,
        ..RegionCaptureOptions::default()
    };
    assert_eq!(ids(base.clone()), ["201", "101"]);
    assert_eq!(
        ids(RegionCaptureOptions {
            detect_controls: false,
            ..base.clone()
        }),
        ["101"]
    );
    assert!(
        ids(RegionCaptureOptions {
            detect_windows: false,
            ..base
        })
        .is_empty()
    );
}

/// Covers: [PF-11] prepare fetches the list once, early; select uses it and a missing one is fetched again
#[test]
fn prepare_fetches_early_and_select_uses_it_once() {
    let scripted = Arc::new(ScriptedWindowInspector::new());
    scripted.set_windows(
        vec![window("w0", None, rect(10.0, 10.0, 100.0, 100.0), false)],
        None,
    );
    let hub = Arc::new(OverlayHub::new(Some(scripted.clone())));
    hub.prepare();
    // The screen changed after prepare: the prepared list still wins
    scripted.set_windows(
        vec![window("w1", None, rect(10.0, 10.0, 100.0, 100.0), false)],
        None,
    );
    let options = RegionCaptureOptions {
        detect_windows: true,
        ..RegionCaptureOptions::default()
    };
    let once = |hub: &Arc<OverlayHub>| {
        let job = start(hub, vec![frame(0.0, 0.0, 2, 2, 1.0)], false, options.clone());
        let s = wait_session(hub);
        hub.finish(s.id, None);
        job.join().unwrap();
        s.windows[0].id.clone()
    };
    assert_eq!(once(&hub), "w0");
    // Without prepare it asks by itself
    assert_eq!(once(&hub), "w1");
}

/// Covers: [F-RGN-17] the last region and the cursor-warp hook reach the overlay session; a warp calls the host hook
#[test]
fn the_session_carries_the_last_region_and_the_warp_hook_runs() {
    let hub = hub();
    let moved = Arc::new(Mutex::new(Vec::new()));
    let sink = moved.clone();
    // Without a hook the session is not warp capable
    hub.warp_cursor(Pt { x: 1.0, y: 1.0 });
    hub.set_warp(Arc::new(move |p| {
        // The hook stores the point it was asked to warp to
        if let Ok(mut all) = sink.lock() {
            all.push((p.x, p.y));
        }
    }));
    let job = {
        let hub = hub.clone();
        thread::spawn(move || {
            hub.select(&SelectRequest {
                frames: &[frame(0.0, 0.0, 2, 2, 1.0)],
                mode: SelectMode::Rectangle,
                allow_annotation: false,
                live: false,
                options: &RegionCaptureOptions::default(),
                last_region: Some(rect(1.0, 1.0, 5.0, 6.0)),
            })
        })
    };
    let session = wait_session(&hub);
    assert_eq!(session.last_region, Some(rect(1.0, 1.0, 5.0, 6.0)));
    assert!(session.cursor_warp);
    // The hook receives the physical point
    hub.warp_cursor(Pt { x: 4.0, y: 5.0 });
    assert_eq!(*moved.lock().unwrap(), vec![(4.0, 5.0)]);
    hub.cancel();
    assert_eq!(job.join().unwrap(), None);
}

/// The specs of `n` displays side by side, ids from 1.
fn specs(n: usize) -> Vec<OverlaySpec> {
    (0..n)
        .map(|i| OverlaySpec {
            display_id: (i + 1).to_string(),
            bounds: rect(i as f64 * 100.0, 0.0, 100.0, 50.0),
            scale_factor: 1.0,
        })
        .collect()
}

/// A hub whose wake-ups are counted.
fn counted_hub() -> (Arc<OverlayHub>, Arc<std::sync::atomic::AtomicUsize>) {
    let hub = hub();
    let wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = wakes.clone();
    // Every wake-up of the UI adds one
    hub.set_wake(Arc::new(move || {
        counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }));
    (hub, wakes)
}

/// Covers: [F7-02] `open` shows the windows to ask for before there is any picture: a pending request with the specs and no
/// session, and the UI is woken to create the windows; the frames that arrive replace it with the real session
#[test]
fn open_shows_a_pending_request_that_the_frames_replace() {
    let (hub, wakes) = counted_hub();
    hub.open(&specs(2));
    // 1. Windows to create, nothing to draw yet, and the UI was told
    assert_eq!(hub.pending(), Some(specs(2)));
    assert!(hub.session().is_none());
    assert_eq!(wakes.load(std::sync::atomic::Ordering::SeqCst), 1);
    // 2. The frames arrive: the session takes over and nothing is pending any more
    let job = start(
        &hub,
        vec![frame(0.0, 0.0, 4, 2, 1.0), frame(4.0, 0.0, 6, 2, 2.0)],
        false,
        RegionCaptureOptions::default(),
    );
    let session = wait_session(&hub);
    assert_eq!(session.displays.len(), 2);
    assert!(hub.pending().is_none());
    hub.finish(session.id, None);
    assert_eq!(job.join().unwrap(), None);
}

/// Covers: [F7-02] `close` (the grab failed) drops the pending windows and wakes the UI so they go away; closing twice or
/// with nothing pending is harmless
#[test]
fn close_drops_the_pending_request_and_wakes_the_ui() {
    let (hub, wakes) = counted_hub();
    hub.open(&specs(1));
    hub.close();
    assert!(hub.pending().is_none());
    // One wake for the open, one for the close
    assert_eq!(wakes.load(std::sync::atomic::Ordering::SeqCst), 2);
    // Nothing pending: no change, no panic
    hub.close();
    assert!(hub.pending().is_none());
}

/// Covers: [F7-02] a grab that gave no frames ends `select` at once as a cancel and leaves nothing pending, and `open` with
/// no display asks for no window
#[test]
fn no_frames_leave_nothing_pending() {
    let (hub, wakes) = counted_hub();
    // No display: nothing pending and nobody woken
    hub.open(&[]);
    assert!(hub.pending().is_none());
    assert_eq!(wakes.load(std::sync::atomic::Ordering::SeqCst), 0);
    // One window is pending, then the grab gives no frame: the select answers at once and the window is not pending
    hub.open(&specs(1));
    let answer = hub.select(&SelectRequest {
        frames: &[],
        mode: SelectMode::Rectangle,
        allow_annotation: false,
        live: false,
        options: &RegionCaptureOptions::default(),
        last_region: None,
    });
    assert_eq!(answer, None);
    assert!(hub.pending().is_none());
}
