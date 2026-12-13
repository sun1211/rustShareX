//! Fakes: in-memory implementations that record what they were asked and can be told to fail (architect §7.11).
//!
//! Every fake is cheap to clone; clones share their state, so a test keeps one handle and gives another to the
//! code under test. Each fake passes the generic contract suite of its trait (`crate::contract`).

// Edition 2021 has no let-chains and the fakes keep shared-callback types inline for readability.
#![allow(clippy::collapsible_if, clippy::type_complexity)]

mod app_menus;
mod capture;
mod data;
mod fs;
mod input;
mod net;
mod system;

pub use app_menus::FakeAppMenus;
pub use capture::{FakeCursorAndWallpaper, FixtureScreenCapturer, ScriptedWindowInspector};
pub use data::{FakeMl, FakeOcr, MemoryHistoryDb, MemorySecureStore, ModelFn, StoreCalls};
pub use fs::{FakePaths, ManualWatcher, MemoryFileSystem};
pub use input::{
    FakeGlobalHotkeys, FakeInputHooks, FakeInputSynthesizer, FakeMediaDevices, InputCall, RecordingClipboard,
};
pub use net::{
    Exchange, FakeNetworkStats, FakeRedirectReceiver, FakeRemoteServers, FakeSmtp, ReplayHttpClient,
};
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
