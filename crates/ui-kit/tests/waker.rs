//! The `UiWaker` of plan v6 card B1: how anything off the UI thread nudges the UI without holding an `egui::Context`.
//!
//! Original: none. Spec: card B1 ("`UiWaker` = `Arc<dyn Fn() + Send + Sync>` with `wake()` and `wake_after(Duration)`; it is inert
//! when the UI is Down: it records \"UI wanted\" for the lifecycle if the caller asked for `wake_and_want()`, otherwise it does
//! nothing").

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use sx_ui_kit::waker::UiWaker;

/// A waker that counts its wakes, with no egui context behind it.
fn counting() -> (UiWaker, Arc<AtomicUsize>, Arc<AtomicUsize>) {
    let now = Arc::new(AtomicUsize::new(0));
    let later = Arc::new(AtomicUsize::new(0));
    let (n, l) = (Arc::clone(&now), Arc::clone(&later));
    let waker = UiWaker::from_fn(move |delay| {
        // A wake with no delay and a wake after one are counted apart
        match delay {
            None => n.fetch_add(1, Ordering::SeqCst),
            Some(_) => l.fetch_add(1, Ordering::SeqCst),
        };
    });
    (waker, now, later)
}

#[test]
fn a_wake_reaches_the_ui_and_a_delayed_wake_carries_its_delay() {
    let (waker, now, later) = counting();
    waker.wake();
    waker.wake_after(Duration::from_millis(50));
    assert_eq!((now.load(Ordering::SeqCst), later.load(Ordering::SeqCst)), (1, 1));
}

#[test]
fn a_wake_raises_a_repaint_request_on_a_real_context() {
    let ctx = egui::Context::default();
    // A fresh context has asked for nothing since its first pass ended
    ctx.run_ui(egui::RawInput::default(), |_| {})
        .drop_without_applying_deltas();
    let waker = UiWaker::from_context(&ctx);
    waker.wake();
    assert!(
        ctx.has_requested_repaint(),
        "wake() must ask the context for a frame"
    );
}

#[test]
fn wake_after_the_context_is_gone_does_nothing_and_does_not_panic() {
    let (waker, now, later) = counting();
    // The UI went Down: the host cuts the waker off; clones held by other threads are cut off with it
    let other_thread_copy = waker.clone();
    waker.detach();
    other_thread_copy.wake();
    other_thread_copy.wake_after(Duration::from_secs(1));
    waker.wake();
    assert_eq!(
        (now.load(Ordering::SeqCst), later.load(Ordering::SeqCst)),
        (0, 0),
        "a detached waker must reach nothing"
    );
    // A context dropped without a detach is the same: nothing is left to wake
    let ctx = egui::Context::default();
    let on_dropped = UiWaker::from_context(&ctx);
    drop(ctx);
    on_dropped.wake_after(Duration::from_millis(10));
}

#[test]
fn wake_and_want_raises_one_ui_request() {
    let (waker, now, _later) = counting();
    // While the UI is up a wanted wake is an ordinary wake and leaves nothing pending
    waker.wake_and_want();
    assert_eq!(now.load(Ordering::SeqCst), 1);
    assert_eq!(
        waker.take_wanted(),
        0,
        "the UI is up: nothing is waiting for a UI"
    );
    // While it is Down the want is recorded once, however many callers ask
    waker.detach();
    waker.wake_and_want();
    waker.wake_and_want();
    assert_eq!(waker.take_wanted(), 1, "two wants while Down are one request");
    assert_eq!(waker.take_wanted(), 0, "a request is read once");
    // An ordinary wake never records a want
    waker.wake();
    assert_eq!(waker.take_wanted(), 0);
}

#[test]
fn the_waker_works_as_the_set_waker_closure_of_the_features() {
    let (waker, now, _later) = counting();
    let closure: Arc<dyn Fn() + Send + Sync> = waker.as_fn();
    // The features call their waker from another thread: the closure must be usable there
    let handle = std::thread::spawn(move || closure());
    handle.join().expect("the waking thread must not panic");
    assert_eq!(now.load(Ordering::SeqCst), 1);
}

/// Covers: [K7-09] a clone of the waker made before the UI stack went Down reaches the new target after `retarget`, and the old
/// target is not called any more: a thread keeps its waker for the life of the process.
#[test]
fn a_retargeted_waker_reaches_only_its_new_target() {
    let (waker, first, _later) = counting();
    // The clone that a worker thread holds
    let held_by_a_thread = waker.clone();
    held_by_a_thread.wake();
    assert_eq!(first.load(Ordering::SeqCst), 1);
    // The stack goes Down and comes up again: every clone is aimed at the new target
    let second = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&second);
    waker.retarget(Arc::new(move |_| {
        seen.fetch_add(1, Ordering::SeqCst);
    }));
    held_by_a_thread.wake();
    assert_eq!(second.load(Ordering::SeqCst), 1);
    assert_eq!(
        first.load(Ordering::SeqCst),
        1,
        "the old target was called after retarget"
    );
}
