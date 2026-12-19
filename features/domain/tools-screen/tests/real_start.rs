//! Building the system tools starts no child process (plan v6 card S1: no process on the start path).
//!
//! Spec: card S1 "no child process before `tray_ready`"; `platform_system` runs at every start, and it asked the system for the
//! local time-zone offset by running `date +%z`. The test builds it over a process runner that records every spawn.
//! Covers: [S1-2]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::Arc;
use sx_feature_tools_screen::system::real::platform_system;
use sx_feature_tools_screen::system::windows::MemoryOptions;
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, FakeProcessRunner, MemoryFileSystem, ProcessRule};

/// Covers: [S1-2] building the system tools spawns no process.
#[test]
fn building_the_system_tools_spawns_no_process() {
    let mut platform =
        Platform::unsupported(Arc::new(MemoryFileSystem::new()), Arc::new(FakePaths::new("/p")));
    let runner = FakeProcessRunner::new();
    // A rule that matches every program, so every spawn is recorded (a runner without a rule refuses and records nothing)
    runner.rule(ProcessRule::default());
    platform.process = Arc::new(runner.clone());
    let _tools = platform_system(
        &platform,
        Arc::new(MemoryOptions::default()),
        None,
        PathBuf::from("/logs"),
    );
    // Anything spawned is listed with its program name
    let programs: Vec<String> = runner.spawned().into_iter().map(|r| r.program).collect();
    assert!(programs.is_empty(), "the build started {programs:?}");
}
