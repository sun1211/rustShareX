//! Editor sessions: a task-mode session resolves with the finished picture, cancel is final, sessions are independent.
//! Ported from `$TS apps/desktop/test/editor-sessions.test.ts`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use sx_feature_editor::hub::{EditorHub, SessionOutcome, SessionRequest};
use sx_raster::RgbaImage;

/// A flat picture of one grey level.
fn picture(level: u8) -> RgbaImage {
    RgbaImage::new(3, 2, vec![level; 3 * 2 * 4]).unwrap()
}

/// A task session over a picture.
fn task_request(task: u64, level: u8) -> SessionRequest {
    SessionRequest {
        task: Some(task),
        image: Some(picture(level)),
        ..SessionRequest::default()
    }
}

/// Covers: [F-ED-01][FS-14-01]
#[test]
fn a_task_session_resolves_with_the_finished_picture_and_closes_the_window() {
    let hub = EditorHub::default();
    assert!(!hub.wants_open());
    let id = hub.open(task_request(7, 10));
    // The window opens for the session and starts from the task's picture
    assert!(hub.wants_open());
    let active = hub.active().unwrap();
    assert_eq!((active.id, active.task), (id, Some(7)));
    assert_eq!(active.image.unwrap(), picture(10));
    // The finished picture is the answer, pixel for pixel, and the window closes
    assert!(hub.finish(id, SessionOutcome::Finished(picture(99))));
    assert!(!hub.wants_open());
    assert_eq!(hub.take_result(id), Some(SessionOutcome::Finished(picture(99))));
    // The answer is taken once
    assert_eq!(hub.take_result(id), None);
}

/// Covers: [F-ED-01]
#[test]
fn cancel_or_closing_the_window_cancels_and_a_second_signal_is_ignored() {
    let hub = EditorHub::default();
    let id = hub.open(task_request(1, 5));
    assert!(hub.finish(id, SessionOutcome::Cancelled));
    // Finishing after the cancel changes nothing
    assert!(!hub.finish(id, SessionOutcome::Finished(picture(1))));
    assert_eq!(hub.take_result(id), Some(SessionOutcome::Cancelled));
    // An unknown session is ignored too
    assert!(!hub.finish(999, SessionOutcome::Cancelled));
}

/// Covers: [F-ED-01][FS-14-01]
#[test]
fn two_sessions_are_independent_and_the_second_waits_its_turn() {
    let hub = EditorHub::default();
    let (a, b) = (hub.open(task_request(1, 1)), hub.open(task_request(2, 2)));
    assert_ne!(a, b);
    // The window shows the first; the second is queued
    assert_eq!(hub.active().unwrap().id, a);
    assert!(hub.finish(b, SessionOutcome::Finished(picture(22))));
    // The window still serves the first session
    assert_eq!(hub.active().unwrap().id, a);
    assert!(hub.finish(a, SessionOutcome::Cancelled));
    assert_eq!(hub.take_result(b), Some(SessionOutcome::Finished(picture(22))));
    assert_eq!(hub.take_result(a), Some(SessionOutcome::Cancelled));
    assert!(!hub.wants_open());
}

/// Covers: [F-ED-01]
#[test]
fn a_standalone_session_keeps_no_answer_and_the_window_is_woken_on_every_change() {
    let hub = EditorHub::default();
    let wakes = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&wakes);
    hub.set_waker(Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    }));
    let id = hub.open(SessionRequest::default());
    // An empty standalone session is the start screen
    let active = hub.active().unwrap();
    assert!(active.task.is_none() && active.image.is_none() && !active.beautify);
    assert!(hub.finish(id, SessionOutcome::Cancelled));
    assert_eq!(hub.take_result(id), None);
    assert_eq!(wakes.load(Ordering::SeqCst), 2);
    assert_eq!(hub.counts(), (1, 1));
}

/// Covers: [F-ED-01]
#[test]
fn finished_task_answers_are_drained_in_the_order_they_finished() {
    let hub = EditorHub::default();
    let (a, b) = (hub.open(task_request(10, 1)), hub.open(task_request(20, 2)));
    hub.finish(b, SessionOutcome::Cancelled);
    hub.finish(a, SessionOutcome::Finished(picture(3)));
    let drained = hub.drain_results();
    let tasks: Vec<u64> = drained.iter().map(|r| r.task).collect();
    assert_eq!(tasks, [20, 10]);
    // Drained answers are gone
    assert!(hub.drain_results().is_empty());
}
