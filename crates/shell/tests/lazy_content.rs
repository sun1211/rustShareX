//! A window content that is built when its window first needs it and dropped when the window is released (plan v7 card U7-01).
//!
//! Spec: card U7-01 ("Main and history windows built per Up, released at Down"; test
//! `a_window_content_is_built_once_per_up_and_dropped_at_down`; break-it "build eagerly → red"): registering a content by its
//! factory builds nothing; the first draw (or the first OS window made for it) builds it once; the release a minute after the
//! window closed, and the release of the UI stack going Down, drop it; the next opening builds a new one.
//! Run: `cargo test -p sx-shell --test lazy_content`.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use eframe::egui;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use support::{harness, shell};
use sx_kernel::scheduler::FakeClock;
use sx_shell::ViewportKind;
use sx_shell::intents::Intent;
use sx_shell::viewports::IDLE_RELEASE;
use sx_shell::windows::{WindowContent, WindowCx};

/// A content that tells when it is dropped.
struct Tracked {
    dropped: Rc<Cell<usize>>,
}

impl WindowContent for Tracked {
    fn show(&mut self, ui: &mut egui::Ui, _cx: &mut WindowCx<'_>) {
        ui.label("content");
    }
}

impl Drop for Tracked {
    fn drop(&mut self) {
        self.dropped.set(self.dropped.get() + 1);
    }
}

/// Covers: [U7-01] a lazy content is not built at registration, is built once while its window is open, is dropped a minute after
/// the window closed, and is built again by the next opening.
#[test]
fn a_window_content_is_built_once_per_up_and_dropped_at_down() {
    let clock = FakeClock::new();
    let mut h = harness(&clock);
    let (built, dropped) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    h.run();
    let (b, d) = (built.clone(), dropped.clone());
    shell(&mut h)
        .windows_mut()
        .register_lazy(ViewportKind::Viewer, move || {
            b.set(b.get() + 1);
            Box::new(Tracked { dropped: d.clone() })
        })
        .expect("register");
    // 1. Registered, shown by nobody: nothing is built, and the window kind still has content
    h.run();
    assert_eq!(built.get(), 0, "built at registration");
    assert!(shell(&mut h).windows_mut().has(ViewportKind::Viewer));
    // 2. Opened and drawn for many frames: built once
    shell(&mut h).push_intent(Intent::OpenViewport(ViewportKind::Viewer));
    h.run();
    h.run();
    h.run();
    assert_eq!(
        built.get(),
        1,
        "built {} times while one window was open",
        built.get()
    );
    assert_eq!(dropped.get(), 0);
    // 3. Closed, and the minute is not over: still there
    shell(&mut h).push_intent(Intent::CloseViewport(ViewportKind::Viewer));
    h.run();
    clock.advance(IDLE_RELEASE - Duration::from_millis(1));
    h.run();
    assert_eq!(dropped.get(), 0, "dropped before the minute was over");
    // 4. The minute is over: dropped, once
    clock.advance(Duration::from_millis(1));
    h.run();
    assert_eq!(dropped.get(), 1, "not dropped a minute after the close");
    clock.advance(Duration::from_secs(120));
    h.run();
    assert_eq!(dropped.get(), 1, "dropped twice");
    // 5. Opened again: a new content is built
    shell(&mut h).push_intent(Intent::OpenViewport(ViewportKind::Viewer));
    h.run();
    assert_eq!(built.get(), 2, "the next opening did not build a new content");
}

/// Covers: [U7-01] a content registered by its factory twice for one kind is refused like any other duplicate.
#[test]
fn a_second_lazy_content_for_a_kind_is_refused() {
    let clock = FakeClock::new();
    let mut h = harness(&clock);
    h.run();
    let dropped = Rc::new(Cell::new(0));
    let d = dropped.clone();
    // The first registration is accepted
    let shell = shell(&mut h);
    shell
        .windows_mut()
        .register_lazy(ViewportKind::Viewer, move || {
            Box::new(Tracked { dropped: d.clone() })
        })
        .expect("first");
    // The second one for the same kind is the wiring mistake
    let d = dropped.clone();
    let second = shell.windows_mut().register_lazy(ViewportKind::Viewer, move || {
        Box::new(Tracked { dropped: d.clone() })
    });
    assert_eq!(second.unwrap_err().kind, ViewportKind::Viewer);
}
