//! The inbox: every cross-thread result returns as a command through one channel (architect §10).
//!
//! Original: none (new architecture). Ported from: `$TS` main-to-renderer event forwarding.

use crate::command::CommandRequest;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use sx_contracts::origin::Origin;

/// Asks the shell to wake up and drain the inbox (a repaint request). Called at most once per drain.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// Identifies a started job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JobId(pub u64);

/// Which job run a completion belongs to, so outdated ones can be discarded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobStamp {
    /// The job.
    pub job: JobId,
    /// Its generation when it started.
    pub generation: u64,
}

/// One message waiting for the dispatcher.
#[derive(Clone, Debug, PartialEq)]
pub struct InboxItem {
    /// The command to run.
    pub request: CommandRequest,
    /// Job, Timer or another origin.
    pub origin: Origin,
    /// Set for job completions; the dispatcher checks it is still current.
    pub stamp: Option<JobStamp>,
}

/// The write side; clone it into every thread that reports back.
#[derive(Clone)]
pub struct InboxSender {
    tx: Sender<InboxItem>,
    waker: Option<Waker>,
    wake_pending: Arc<AtomicBool>,
}

impl InboxSender {
    /// Posts an item. The waker fires only for the first post since the last drain, so a burst is one wake-up.
    pub fn post(&self, item: InboxItem) {
        // A closed inbox means the app is shutting down; the result has nobody to go to.
        if self.tx.send(item).is_err() {
            return;
        }
        // Coalesce: only the post that flips the flag wakes the shell.
        if !self.wake_pending.swap(true, Ordering::AcqRel)
            && let Some(wake) = &self.waker
        {
            wake();
        }
    }
}

/// The read side, owned by the dispatcher's thread.
pub struct Inbox {
    rx: Receiver<InboxItem>,
    waker: Option<Waker>,
    wake_pending: Arc<AtomicBool>,
}

impl Inbox {
    /// A new channel; `waker` is called when work arrives.
    pub fn channel(waker: Option<Waker>) -> (Inbox, InboxSender) {
        let (tx, rx) = channel();
        let wake_pending = Arc::new(AtomicBool::new(false));
        let inbox = Inbox {
            rx,
            waker: waker.clone(),
            wake_pending: Arc::clone(&wake_pending),
        };
        (
            inbox,
            InboxSender {
                tx,
                waker,
                wake_pending,
            },
        )
    }

    /// Takes up to `max` items, oldest first. When the batch is full the waker fires again, so the rest is not
    /// forgotten until the next unrelated post.
    pub fn drain(&self, max: usize) -> Vec<InboxItem> {
        // Reset before reading so a post that lands during the drain wakes the shell again.
        self.wake_pending.store(false, Ordering::Release);
        let mut out = Vec::new();
        // Stop at the batch size; an empty or disconnected channel ends the loop too.
        while out.len() < max {
            // Take one item; an empty or closed channel ends the batch.
            match self.rx.try_recv() {
                Ok(item) => out.push(item),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        // A full batch probably left more behind.
        if out.len() == max
            && max > 0
            && !self.wake_pending.swap(true, Ordering::AcqRel)
            && let Some(wake) = &self.waker
        {
            wake();
        }
        out
    }
}
