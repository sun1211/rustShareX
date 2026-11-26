//! Cooperative cancellation, shared by jobs, libraries and platform calls (architect §7.0).
//!
//! Original: `CancellationToken`. Cancellation is not an error: callers stop quietly (convention §10).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Read side: libraries take `&dyn Cancel` and poll it between units of work.
pub trait Cancel {
    /// True once cancellation was requested.
    fn is_cancelled(&self) -> bool;
}

/// Write side: requests cancellation.
pub trait CancelSource {
    /// Requests cancellation; every clone of the token sees it.
    fn cancel(&self);
}

/// A shared flag; clones observe the same state.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(pub Arc<AtomicBool>);

impl Cancel for CancelToken {
    fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

impl CancelSource for CancelToken {
    fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clones_share_the_flag() {
        let token = CancelToken::default();
        let clone = token.clone();
        assert!(!clone.is_cancelled());
        // Cancelling one handle must be visible through the other.
        token.cancel();
        assert!(clone.is_cancelled());
    }

    #[test]
    fn works_through_a_trait_object_across_threads() {
        let token = CancelToken::default();
        let worker = token.clone();
        let handle = std::thread::spawn(move || {
            let dyn_cancel: &dyn Cancel = &worker;
            // Spin until the main thread cancels.
            while !dyn_cancel.is_cancelled() {
                std::thread::yield_now();
            }
            true
        });
        token.cancel();
        assert!(handle.join().unwrap());
    }
}
