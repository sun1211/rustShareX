//! `UiWaker`: how anything off the UI thread nudges the UI without holding an `egui::Context` (plan v6 card B1, finding F10).
//!
//! Original: none. Spec: card B1. The UI host makes one waker from its context; every other part of the app holds clones of
//! the waker, never the context. When the UI stack goes Down (design B) the host calls [`UiWaker::detach`]: every clone
//! becomes inert at once, and [`UiWaker::wake_and_want`] records one "a UI is wanted" request for the lifecycle instead of
//! waking anything.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// What a wake reaches: `None` asks for a frame now, `Some(delay)` for a frame after `delay`.
pub type Target = Arc<dyn Fn(Option<Duration>) + Send + Sync>;

/// State shared by every clone of one waker.
struct Shared {
    /// Where a wake goes; `None` once the UI is gone.
    target: Mutex<Option<Target>>,
    /// A caller asked for a UI while none was up and nobody has read the request yet.
    wanted: AtomicBool,
}

/// The target that repaints `ctx`: an immediate wake asks for the next frame, a delayed one for one frame after the delay.
fn context_target(ctx: &egui::Context) -> Target {
    let ctx = ctx.clone();
    Arc::new(move |delay| {
        // A delayed wake asks for one frame after the delay; an immediate one asks for the next frame
        match delay {
            None => crate::repaint::for_result(&ctx),
            Some(delay) => crate::repaint::at(&ctx, delay),
        }
    })
}

/// A cheap, cloneable, thread-safe handle that asks the UI for a frame.
#[derive(Clone)]
pub struct UiWaker(Arc<Shared>);

impl UiWaker {
    /// A waker that calls `target`; used by tests and by hosts that are not egui.
    pub fn from_fn(target: impl Fn(Option<Duration>) + Send + Sync + 'static) -> Self {
        Self(Arc::new(Shared {
            target: Mutex::new(Some(Arc::new(target))),
            wanted: AtomicBool::new(false),
        }))
    }

    /// The waker of the UI host: a wake becomes `request_repaint` (or `request_repaint_after`) on `ctx`. This is the one place
    /// that keeps the context; the waker is what the rest of the app holds.
    pub fn from_context(ctx: &egui::Context) -> Self {
        Self(Arc::new(Shared {
            target: Mutex::new(Some(context_target(ctx))),
            wanted: AtomicBool::new(false),
        }))
    }

    /// Aims every clone of this waker at `target` (plan v7 card K7-09): the loop while the UI stack is Down, a context again
    /// when it is built anew. A wake recorded by [`UiWaker::wake_and_want`] while nothing was aimed at stays.
    pub fn retarget(&self, target: Target) {
        *self.0.target.lock().unwrap_or_else(PoisonError::into_inner) = Some(target);
    }

    /// [`UiWaker::retarget`] at the repaint of `ctx`.
    pub fn retarget_context(&self, ctx: &egui::Context) {
        self.retarget(context_target(ctx));
    }

    /// The target of this waker, if the UI is still there. The lock is released before the target runs, so a target may
    /// detach or wake again without a deadlock.
    fn target(&self) -> Option<Target> {
        self.0
            .target
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Asks the UI for a frame now; nothing happens when the UI is gone.
    pub fn wake(&self) {
        // A detached waker reaches nothing
        if let Some(target) = self.target() {
            target(None);
        }
    }

    /// Asks the UI for a frame after `delay`; nothing happens when the UI is gone.
    pub fn wake_after(&self, delay: Duration) {
        // A detached waker reaches nothing
        if let Some(target) = self.target() {
            target(Some(delay));
        }
    }

    /// Asks for a frame now, and when the UI is gone records that a UI is wanted (read once with [`UiWaker::take_wanted`]).
    pub fn wake_and_want(&self) {
        // With a UI up this is an ordinary wake; without one the want is kept for the lifecycle
        match self.target() {
            Some(target) => target(None),
            None => self.0.wanted.store(true, Ordering::SeqCst),
        }
    }

    /// Reads and clears the request recorded by [`UiWaker::wake_and_want`]: 1 when a UI was wanted while none was up, else 0.
    pub fn take_wanted(&self) -> u32 {
        u32::from(self.0.wanted.swap(false, Ordering::SeqCst))
    }

    /// Cuts every clone of this waker off from the UI (the UI stack is gone). Wakes become no-ops from here on.
    pub fn detach(&self) {
        *self.0.target.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// The same waker as the `Arc<dyn Fn()>` the features' `set_waker` methods take.
    pub fn as_fn(&self) -> Arc<dyn Fn() + Send + Sync> {
        let waker = self.clone();
        Arc::new(move || waker.wake())
    }
}
