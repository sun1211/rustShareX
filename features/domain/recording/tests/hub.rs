//! The recorder hub: the abort question blocks the recorder thread until a window answers it.

use std::sync::Arc;
use sx_feature_recording::hub::{RecorderHub, ScreenServices};
use sx_feature_recording::recorder::RecorderHost;
use sx_geometry::{Physical, Rect};

struct Screens;

impl ScreenServices for Screens {
    fn pick_region(&self) -> Option<Rect<Physical>> {
        None
    }
    fn active_window_rect(&self, _client_area: bool) -> Option<Rect<Physical>> {
        None
    }
    fn virtual_screen(&self) -> Rect<Physical> {
        Rect::new(0.0, 0.0, 1920.0, 1080.0)
    }
    fn run_file_job(&self, _path: &str) {}
}

/// Waits until the hub shows an open question.
fn wait_for_question(hub: &RecorderHub) {
    // Poll for at most five seconds
    for _ in 0..500 {
        // Branch taken only when `hub.snapshot().asking_abort`
        if hub.snapshot().asking_abort {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn abort_question_returns_the_answer_of_the_window() {
    // Visit each `answer in [true, false]`
    for answer in [true, false] {
        let hub = RecorderHub::new(Arc::new(Screens));
        let asker = Arc::clone(&hub);
        let thread = std::thread::spawn(move || asker.confirm_abort());
        wait_for_question(&hub);
        assert!(hub.snapshot().asking_abort, "the question shows");
        hub.answer_abort(answer);
        assert_eq!(thread.join().ok(), Some(answer));
        assert!(!hub.snapshot().asking_abort, "the question is gone");
    }
}

#[test]
fn an_answer_without_a_question_is_ignored() {
    let hub = RecorderHub::new(Arc::new(Screens));
    hub.answer_abort(true);
    assert!(!hub.snapshot().asking_abort);
}
