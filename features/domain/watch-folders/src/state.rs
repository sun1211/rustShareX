//! Slices of the watch-folders feature. Folder paths and task settings are user content, so `state.inspect` shows
//! counters only (convention §13).

use crate::model::Owner;
use serde::{Serialize, Serializer};
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use sx_kernel::inbox::InboxSender;
use sx_kernel::scheduler::Clock;
use sx_platform::fs::{FileSystem, FileWatcher, WatchHandle};

/// Waits between readiness checks; tests move a fake clock instead of sleeping.
pub trait Sleeper: Send + Sync {
    /// Waits `ms` milliseconds.
    fn sleep(&self, ms: u64);
}

/// Sleeps the calling thread.
#[derive(Clone, Copy, Debug, Default)]
pub struct ThreadSleeper;

impl Sleeper for ThreadSleeper {
    fn sleep(&self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

/// Where the platform's watch sinks post their events; set once the kernel runtime exists.
#[derive(Default)]
pub struct WatchInbox(Mutex<Option<InboxSender>>);

impl WatchInbox {
    /// Connects the sinks to the runtime's inbox.
    pub fn connect(&self, sender: InboxSender) {
        *self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(sender);
    }

    /// The sender, once connected.
    pub fn sender(&self) -> Option<InboxSender> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// What registering and handling a watch needs from outside the kernel.
pub struct WatchDeps {
    /// Folder checks, sizes and moves.
    pub fs: Arc<dyn FileSystem>,
    /// The OS watcher.
    pub watcher: Arc<dyn FileWatcher>,
    /// The documents folder, for `%MyDocuments%` in folder paths.
    pub documents: PathBuf,
    /// Time for the duplicate window and the readiness check.
    pub clock: Arc<dyn Clock>,
    /// The wait between readiness checks.
    pub sleeper: Arc<dyn Sleeper>,
    /// Where sinks post.
    pub inbox: Arc<WatchInbox>,
    /// The live OS watches; dropping a handle stops its watch.
    pub handles: Mutex<Vec<Box<dyn WatchHandle>>>,
    /// The current generation, visible to running readiness checks so a replaced watch ends them early.
    pub generation: AtomicU64,
}

/// Holds [`WatchDeps`] in a slice so commands reach them (`Command::run` has no `self`). Never written.
#[derive(Clone)]
pub struct WatchEnv(pub Arc<WatchDeps>);

impl Serialize for WatchEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // There is nothing worth showing about the handles.
        serializer.serialize_unit()
    }
}

/// The owners as last told by the workflows feature, and what is registered from them.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchState {
    /// Counts every registration; an older event or readiness answer is dropped.
    pub generation: u64,
    /// Folders being watched.
    pub watching: usize,
    /// Enabled folders that did not exist at the last registration.
    pub missing: usize,
    /// Files uploaded (handed to the jobs feature).
    pub uploaded: u64,
    /// Files that never settled or could not be moved.
    pub dropped: u64,
    /// The latest owners; their settings are read when a file arrives.
    #[serde(skip)]
    pub owners: Vec<Owner>,
    /// The watched roots (user content).
    #[serde(skip)]
    pub active: Vec<String>,
    /// Enabled roots that did not exist at the last registration (user content).
    #[serde(skip)]
    pub missing_roots: Vec<String>,
    /// What the last registration was built from.
    #[serde(skip)]
    pub signature: Option<String>,
}
