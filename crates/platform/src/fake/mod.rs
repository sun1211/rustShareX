//! Fakes: in-memory implementations that record what they were asked and can be told to fail (architect §7.11).
//!
//! Every fake is cheap to clone; clones share their state, so a test keeps one handle and gives another to the
//! code under test. Each fake passes the generic contract suite of its trait (`crate::contract`).

mod fs;
mod system;

pub use fs::{FakePaths, ManualWatcher, MemoryFileSystem};
pub use system::{
    FakeClock, FakeIntegration, FakePermissions, FakePolicySource, FakeProcessRunner, FakeSingleInstance,
    FakeUpdater, LaunchCall, ProcessRule, RecordingLauncher, RecordingPrinter, RecordingSoundPlayer,
    RecordingTray, ScriptedDialogs, SeededRandom, fake_digest,
};

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Locks a mutex; a panic in another test thread must not hide the state.
pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
