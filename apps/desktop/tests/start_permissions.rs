//! The start-up permission read does not look FFmpeg up, because that runs `ffmpeg -version` (a child process): the Checklist page
//! asks for the lookup itself when it is first drawn (plan v6 card S1, decision D15; the page's own test is
//! `features/core/permissions/tests/ui_panel_open.rs`).
//!
//! Spec: card S1 "0 child processes on the start path"; `FFmpeg never decides` about the onboarding window
//! (`should_show_onboarding`), so the row may come with the page. Covers: [S1-4]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sharex_desktop::logging::Logger;
use sharex_desktop::startup::read_permissions;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use sx_feature_permissions::rules::FfmpegInfo;
use sx_feature_permissions::{Permissions, PermissionsState};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};

/// Covers: [S1-4] the start-up read asks no FFmpeg lookup and the checklist has no FFmpeg row until a page asks.
#[test]
fn the_start_read_does_not_look_ffmpeg_up() {
    let asked = Arc::new(AtomicU32::new(0));
    let counter = Arc::clone(&asked);
    let platform = fake_platform();
    let mut kernel = TestKernel::with(KernelBuilder::new().add(Permissions::new(&platform).with_ffmpeg(
        Arc::new(move || {
            // One more question: in the app this is `ffmpeg -version`
            counter.fetch_add(1, Ordering::SeqCst);
            FfmpegInfo::default()
        }),
    )))
    .platform(platform)
    .start()
    .unwrap();
    let folder = std::env::temp_dir().join(format!("sx-start-permissions-{}", std::process::id()));
    read_permissions(kernel.dispatcher(), &folder, &Logger::new(None));
    kernel.settle().unwrap();
    assert_eq!(
        asked.load(Ordering::SeqCst),
        0,
        "the start-up read ran the FFmpeg lookup"
    );
    let has_row = kernel
        .view()
        .get::<PermissionsState>()
        .is_some_and(|state| state.items.iter().any(|item| item.id == "ffmpeg"));
    assert!(!has_row);
}
