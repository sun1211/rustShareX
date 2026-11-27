//! Ported from `$TS packages/core/test/scrolling/scrolling-capture-service.test.ts` (the capture loop; settings storage
//! stays in the settings feature, the options arrive as a plain struct).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::missing_docs_in_private_items
)]

use sx_raster::RgbaImage;
use sx_stitching::{
    FrameBounds, HostError, ScrollMethod, ScrollingCapture, ScrollingEvent, ScrollingHost, ScrollingMessage,
    ScrollingOptions, ScrollingState, ScrollingTarget,
};

const WIDTH: usize = 160;
const PAGE_HEIGHT: usize = 700;
const VIEWPORT: usize = 240;

/// A tall page whose every row is different, so stitching can find the overlap.
fn make_page() -> RgbaImage {
    let mut data = vec![0u8; WIDTH * PAGE_HEIGHT * 4];
    // Fill every pixel from its row and column
    for y in 0..PAGE_HEIGHT {
        for x in 0..WIDTH {
            let at = (y * WIDTH + x) * 4;
            data[at] = ((y * 7 + x * 3) % 251) as u8;
            data[at + 1] = ((y * 13 + x) % 241) as u8;
            data[at + 2] = ((y * 29) % 239) as u8;
            data[at + 3] = 255;
        }
    }
    RgbaImage::new(WIDTH as u32, PAGE_HEIGHT as u32, data).unwrap()
}

/// The scrollable fake page: each scroll moves the viewport by `step` rows until the page ends.
struct Fake {
    page: RgbaImage,
    top: usize,
    step: usize,
    clock: u64,
    calls: Vec<String>,
    images: Vec<RgbaImage>,
    copied: Vec<RgbaImage>,
    borders: Vec<Option<FrameBounds>>,
    cancel_pick: bool,
    window: Option<u32>,
    throw_on_scroll: Option<usize>,
}

impl Fake {
    fn new() -> Self {
        Self {
            page: make_page(),
            top: 0,
            step: 160,
            clock: 0,
            calls: Vec::new(),
            images: Vec::new(),
            copied: Vec::new(),
            borders: Vec::new(),
            cancel_pick: false,
            window: Some(1),
            throw_on_scroll: None,
        }
    }

    fn scroll_calls(&self) -> usize {
        self.calls.iter().filter(|c| c.starts_with("scroll")).count()
    }
}

impl ScrollingHost for Fake {
    type Window = u32;

    fn pick_target(&mut self) -> Result<Option<ScrollingTarget<u32>>, HostError> {
        // The test can cancel the pick
        if self.cancel_pick {
            // Cancelled means no target
            return Ok(None);
        }
        Ok(Some(ScrollingTarget {
            rect: FrameBounds {
                x: 0,
                y: 0,
                width: WIDTH as u32,
                height: VIEWPORT as u32,
            },
            window: self.window,
        }))
    }

    fn grab(&mut self, _rect: FrameBounds) -> Result<RgbaImage, HostError> {
        let start = self.top * WIDTH * 4;
        let data = self.page.data()[start..start + VIEWPORT * WIDTH * 4].to_vec();
        RgbaImage::new(WIDTH as u32, VIEWPORT as u32, data).map_err(|e| HostError::new(e.to_string()))
    }

    fn show_border(&mut self, rect: Option<FrameBounds>) {
        self.borders.push(rect);
    }

    fn to_png(&mut self, image: &RgbaImage) -> Result<Vec<u8>, HostError> {
        Ok(vec![(image.width() % 256) as u8])
    }

    fn run_image_task(&mut self, image: &RgbaImage) {
        self.images.push(image.clone());
    }

    fn copy_image(&mut self, image: &RgbaImage) -> Result<(), HostError> {
        self.copied.push(image.clone());
        Ok(())
    }

    fn action_completed(&mut self) {
        self.calls.push("sound".to_owned());
    }

    fn activate(&mut self, _window: &u32) -> Result<(), HostError> {
        self.calls.push("activate".to_owned());
        Ok(())
    }

    fn scroll_to_top(&mut self, _window: &u32) -> Result<(), HostError> {
        self.calls.push("top".to_owned());
        self.top = 0;
        Ok(())
    }

    fn scroll(&mut self, _window: &u32, method: ScrollMethod, amount: u32) -> Result<(), HostError> {
        // A failing input helper from the Nth scroll on
        if self.throw_on_scroll.is_some_and(|n| self.scroll_calls() >= n) {
            return Err(HostError::new("helper died"));
        }
        self.calls.push(format!("scroll {} x{amount}", method.as_str()));
        self.top = (PAGE_HEIGHT - VIEWPORT).min(self.top + self.step);
        Ok(())
    }

    fn sleep(&mut self, ms: u64) {
        self.calls.push(format!("sleep {ms}"));
        self.clock += ms;
    }

    fn now(&self) -> u64 {
        self.clock
    }
}

fn options() -> ScrollingOptions {
    ScrollingOptions {
        start_delay: 100,
        scroll_delay: 100,
        ..ScrollingOptions::default()
    }
}

/// Runs one capture and collects the events.
fn run(fake: &mut Fake, capture: &mut ScrollingCapture) -> (ScrollingMessage, Vec<ScrollingEvent>) {
    let mut events = Vec::new();
    let outcome = capture.start(fake, &mut |e| events.push(e.clone()));
    (outcome, events)
}

/// Covers: [F-SCR-01][F-SCR-04]
#[test]
fn scrolls_to_the_end_of_the_page_and_stitches_the_frames_into_the_page_itself() {
    // Scenario: 240 px viewport, 160 px steps (80 px overlap) over a 700 px page
    let mut fake = Fake::new();
    let mut capture = ScrollingCapture::new(options());
    let (outcome, events) = run(&mut fake, &mut capture);
    assert_eq!(outcome, ScrollingMessage::Successful);
    // The result is the page itself
    let result = capture.result().unwrap();
    assert_eq!(
        (result.width() as usize, result.height() as usize),
        (WIDTH, PAGE_HEIGHT)
    );
    assert_eq!(result.data(), fake.page.data());
    // The window is ready again and the border was shown, then hidden
    // Keep only the state events
    let states: Vec<_> = events
        .iter()
        // State events carry the state, the rest is not of interest here
        .filter_map(|e| match e {
            ScrollingEvent::State(s) => Some(*s),
            ScrollingEvent::Message(_) | ScrollingEvent::Progress { .. } => None,
        })
        .collect();
    assert_eq!(states, vec![ScrollingState::Capturing, ScrollingState::Ready]);
    assert_eq!(capture.state(), ScrollingState::Ready);
    assert_eq!(capture.message(), ScrollingMessage::Successful);
    assert_eq!(fake.borders.first().unwrap().unwrap().height, VIEWPORT as u32);
    assert_eq!(*fake.borders.last().unwrap(), None);
}

/// Covers: [F-SCR-02][F-SCR-03]
#[test]
fn follows_the_options_start_delay_auto_scroll_to_top_scroll_method_amount_and_delay() {
    // Scenario: a page that starts scrolled; Page down x3 with 150 ms delays
    let mut fake = Fake::new();
    fake.top = 200;
    let mut capture = ScrollingCapture::new(ScrollingOptions {
        auto_scroll_top: true,
        scroll_method: ScrollMethod::PageDown,
        scroll_amount: 3,
        scroll_delay: 150,
        start_delay: 250,
        ..options()
    });
    run(&mut fake, &mut capture);
    // Activate, the start delay, the jump to the top, one delay, then scroll with the method and amount
    assert_eq!(
        fake.calls[..5],
        ["activate", "sleep 250", "top", "sleep 150", "scroll PageDown x3"]
    );
    assert_eq!(capture.result().unwrap().data(), fake.page.data());
}

/// Covers: [F-SCR-03]
#[test]
fn the_remainder_of_the_scroll_delay_is_waited_not_the_whole_delay_again() {
    // Scenario: grabbing takes no time in this fake, so each round waits the full delay
    let mut fake = Fake::new();
    let mut capture = ScrollingCapture::new(ScrollingOptions {
        scroll_delay: 300,
        ..options()
    });
    run(&mut fake, &mut capture);
    let waits: Vec<_> = fake
        .calls
        .iter()
        .filter(|c| c.starts_with("sleep"))
        .skip(1)
        .collect();
    assert!(!waits.is_empty());
    assert!(waits.iter().all(|c| *c == "sleep 300"));
}

/// Covers: [F-SCR-03]
#[test]
fn a_round_that_took_longer_than_the_delay_waits_nothing_more() {
    // Scenario: the scroll itself eats 500 ms of a 300 ms delay (edge: the remainder saturates at zero)
    struct Slow(Fake);
    impl ScrollingHost for Slow {
        type Window = u32;
        fn pick_target(&mut self) -> Result<Option<ScrollingTarget<u32>>, HostError> {
            self.0.pick_target()
        }
        fn grab(&mut self, rect: FrameBounds) -> Result<RgbaImage, HostError> {
            self.0.clock += 500;
            self.0.grab(rect)
        }
        fn show_border(&mut self, rect: Option<FrameBounds>) {
            self.0.show_border(rect);
        }
        fn to_png(&mut self, image: &RgbaImage) -> Result<Vec<u8>, HostError> {
            self.0.to_png(image)
        }
        fn run_image_task(&mut self, image: &RgbaImage) {
            self.0.run_image_task(image);
        }
        fn copy_image(&mut self, image: &RgbaImage) -> Result<(), HostError> {
            self.0.copy_image(image)
        }
        fn activate(&mut self, w: &u32) -> Result<(), HostError> {
            self.0.activate(w)
        }
        fn scroll_to_top(&mut self, w: &u32) -> Result<(), HostError> {
            self.0.scroll_to_top(w)
        }
        fn scroll(&mut self, w: &u32, m: ScrollMethod, a: u32) -> Result<(), HostError> {
            self.0.scroll(w, m, a)
        }
        fn sleep(&mut self, ms: u64) {
            self.0.sleep(ms);
        }
        fn now(&self) -> u64 {
            self.0.now()
        }
    }
    let mut slow = Slow(Fake::new());
    let mut capture = ScrollingCapture::new(ScrollingOptions {
        scroll_delay: 300,
        ..options()
    });
    capture.start(&mut slow, &mut |_| {});
    // Only the start delay is slept; every later round overran its delay
    let sleeps: Vec<_> = slow.0.calls.iter().filter(|c| c.starts_with("sleep")).collect();
    assert!(sleeps.iter().skip(1).all(|c| *c == "sleep 0"));
}

/// Covers: [F-SCR-01]
#[test]
fn a_helper_that_fails_mid_capture_ends_it_with_the_frames_so_far_and_leaves_the_window_ready() {
    // Scenario: the second scroll throws, so two frames were stitched
    let mut fake = Fake::new();
    fake.throw_on_scroll = Some(1);
    let mut capture = ScrollingCapture::new(options());
    let (outcome, _) = run(&mut fake, &mut capture);
    // No panic, a partial result is kept, and the state is back to ready
    assert_eq!(outcome, ScrollingMessage::Partial);
    assert!(capture.result().unwrap().height() as usize > VIEWPORT);
    assert_eq!(capture.state(), ScrollingState::Ready);
}

/// Covers: [F-SCR-01]
#[test]
fn a_failure_before_any_frame_ends_as_failed_with_no_result() {
    // Scenario: no window under the region, so nothing is stitched at all
    let mut fake = Fake::new();
    fake.window = None;
    let mut capture = ScrollingCapture::new(options());
    let (outcome, _) = run(&mut fake, &mut capture);
    assert_eq!(outcome, ScrollingMessage::Failed);
    assert!(capture.result().is_none());
    assert_eq!(capture.state(), ScrollingState::Ready);
}

/// Covers: [F-SCR-01]
#[test]
fn stops_on_request_and_keeps_what_was_stitched_so_far() {
    // Scenario: the second press stops after the second progress event
    let mut fake = Fake::new();
    let mut capture = ScrollingCapture::new(options());
    let stop = capture.stop_handle();
    let mut progress = 0;
    let mut messages = Vec::new();
    // Count progress and note the messages
    let outcome = capture.start(&mut fake, &mut |e| match e {
        ScrollingEvent::Progress { .. } => {
            progress += 1;
            // The second press while capturing asks it to stop
            if progress == 2 {
                stop.request_stop();
            }
        }
        ScrollingEvent::Message(m) => messages.push(*m),
        ScrollingEvent::State(_) => {}
    });
    assert!(matches!(
        outcome,
        ScrollingMessage::Successful | ScrollingMessage::Partial
    ));
    assert!(messages.contains(&ScrollingMessage::Stopping));
    let result = capture.result().unwrap();
    assert!((result.height() as usize) < PAGE_HEIGHT);
    assert!(result.height() as usize > VIEWPORT);
    // A stop request left over from this run must not stop the next capture
    let mut again = Fake::new();
    assert_eq!(
        capture.start(&mut again, &mut |_| {}),
        ScrollingMessage::Successful
    );
}

/// Covers: [F-SCR-01]
#[test]
fn a_cancelled_region_selection_ends_with_cancelled_and_no_result() {
    // Scenario: cancel
    let mut fake = Fake::new();
    fake.cancel_pick = true;
    let mut capture = ScrollingCapture::new(options());
    let (outcome, _) = run(&mut fake, &mut capture);
    assert_eq!(outcome, ScrollingMessage::Cancelled);
    assert!(capture.result().is_none());
    assert_eq!(capture.state(), ScrollingState::Ready);
    // The border is hidden again on every path
    assert_eq!(fake.borders.last().copied().unwrap(), None);
}

/// Covers: [F-SCR-06]
#[test]
fn auto_upload_runs_the_image_task_at_once_otherwise_upload_and_copy_work_on_the_result() {
    // Scenario: auto upload on, then off
    let mut auto = Fake::new();
    let mut capture = ScrollingCapture::new(ScrollingOptions {
        auto_upload: true,
        ..options()
    });
    run(&mut auto, &mut capture);
    assert_eq!(auto.images.len(), 1);
    assert!(auto.calls.contains(&"sound".to_owned()));
    // Manual mode waits for Upload and Copy
    let mut manual = Fake::new();
    let mut capture = ScrollingCapture::new(ScrollingOptions {
        auto_upload: false,
        ..options()
    });
    assert!(!capture.upload(&mut manual));
    assert!(!capture.copy(&mut manual).unwrap());
    run(&mut manual, &mut capture);
    assert!(manual.images.is_empty());
    assert!(capture.upload(&mut manual));
    assert!(capture.copy(&mut manual).unwrap());
    assert_eq!((manual.images.len(), manual.copied.len()), (1, 1));
    assert_eq!(
        capture.preview(&mut manual).unwrap(),
        Some(vec![(WIDTH % 256) as u8])
    );
}

/// Covers: [F-SCR-05]
#[test]
fn show_region_off_draws_no_border() {
    let mut fake = Fake::new();
    let mut capture = ScrollingCapture::new(ScrollingOptions {
        show_region: false,
        ..options()
    });
    run(&mut fake, &mut capture);
    assert!(fake.borders.iter().all(Option::is_none));
}

/// Covers: [F-SCR-06]
#[test]
fn options_can_be_replaced_between_captures() {
    let mut capture = ScrollingCapture::new(options());
    capture.set_options(ScrollingOptions {
        scroll_amount: 5,
        auto_ignore_bottom_edge: false,
        ..capture.options()
    });
    assert_eq!(capture.options().scroll_amount, 5);
    assert!(!capture.options().auto_ignore_bottom_edge);
    // The defaults are the original's
    let d = ScrollingOptions::default();
    assert_eq!((d.start_delay, d.scroll_delay, d.scroll_amount), (300, 300, 2));
    assert_eq!(d.scroll_method, ScrollMethod::MouseWheel);
    assert!(d.auto_ignore_bottom_edge && d.show_region && !d.auto_upload && !d.auto_scroll_top);
}

/// Covers: [F-SCR-04]
#[test]
fn a_page_shorter_than_the_viewport_ends_after_one_frame() {
    // Edge: the viewport shows everything, the second grab equals the first, so the capture ends at once
    let mut fake = Fake::new();
    fake.step = 0;
    let mut capture = ScrollingCapture::new(options());
    let (outcome, _) = run(&mut fake, &mut capture);
    assert_eq!(outcome, ScrollingMessage::Successful);
    assert_eq!(capture.result().unwrap().height() as usize, VIEWPORT);
}

/// Covers: [F-SCR-01]
#[test]
fn a_grab_that_fails_ends_the_capture_as_failed_without_frames() {
    // Failure path: the first grab already fails
    // The host is the normal fake except for its grab
    struct Blind(Fake);
    impl ScrollingHost for Blind {
        type Window = u32;
        fn pick_target(&mut self) -> Result<Option<ScrollingTarget<u32>>, HostError> {
            self.0.pick_target()
        }
        fn grab(&mut self, _rect: FrameBounds) -> Result<RgbaImage, HostError> {
            Err(HostError::new("no pixels"))
        }
        fn show_border(&mut self, rect: Option<FrameBounds>) {
            self.0.show_border(rect);
        }
        fn to_png(&mut self, image: &RgbaImage) -> Result<Vec<u8>, HostError> {
            self.0.to_png(image)
        }
        fn run_image_task(&mut self, image: &RgbaImage) {
            self.0.run_image_task(image);
        }
        fn copy_image(&mut self, image: &RgbaImage) -> Result<(), HostError> {
            self.0.copy_image(image)
        }
        fn activate(&mut self, w: &u32) -> Result<(), HostError> {
            self.0.activate(w)
        }
        fn scroll_to_top(&mut self, w: &u32) -> Result<(), HostError> {
            self.0.scroll_to_top(w)
        }
        fn scroll(&mut self, w: &u32, m: ScrollMethod, a: u32) -> Result<(), HostError> {
            self.0.scroll(w, m, a)
        }
        fn sleep(&mut self, ms: u64) {
            self.0.sleep(ms);
        }
        fn now(&self) -> u64 {
            self.0.now()
        }
    }
    let mut blind = Blind(Fake::new());
    let mut capture = ScrollingCapture::new(options());
    assert_eq!(capture.start(&mut blind, &mut |_| {}), ScrollingMessage::Failed);
    assert!(capture.result().is_none());
    assert_eq!(capture.state(), ScrollingState::Ready);
}
