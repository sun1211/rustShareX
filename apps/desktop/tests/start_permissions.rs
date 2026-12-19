//! The start-up permission read does not look FFmpeg up, because that runs `ffmpeg -version` (a child process before the tray is
//! ready); the first frame after the tray asks for the lookup once, so the checklist has its FFmpeg row soon after the start as
//! before (plan v6 card S1).
//!
//! Spec: card S1 "0 child processes before `tray_ready`"; `FFmpeg never decides` about the onboarding window
//! (`should_show_onboarding`), so the row may come a moment later. Covers: [S1-4]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sharex_desktop::logging::Logger;
use sharex_desktop::startup::{ffmpeg_lookup_hook, read_permissions};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use sx_feature_permissions::rules::FfmpegInfo;
use sx_feature_permissions::{Permissions, PermissionsState};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};

/// Whether the checklist of the kernel has an FFmpeg row.
fn has_ffmpeg_row(kernel: &TestKernel) -> bool {
    kernel
        .view()
        .get::<PermissionsState>()
        .is_some_and(|state| state.items.iter().any(|item| item.id == "ffmpeg"))
}

/// Covers: [S1-4] the start-up read asks no FFmpeg lookup; the hook asks it once, on the first frame, and the row appears.
#[test]
fn the_start_read_leaves_the_ffmpeg_lookup_to_the_first_frame_hook() {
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
    // 1. The start-up read: permissions are read, FFmpeg is not asked
    read_permissions(kernel.dispatcher(), &folder, &Logger::new(None));
    kernel.settle().unwrap();
    assert_eq!(
        asked.load(Ordering::SeqCst),
        0,
        "the start-up read ran the FFmpeg lookup"
    );
    assert!(!has_ffmpeg_row(&kernel));
    // 2. The first frame after the tray: the lookup runs and the row is there
    let mut hook = ffmpeg_lookup_hook();
    hook(kernel.dispatcher());
    kernel.settle().unwrap();
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    assert!(has_ffmpeg_row(&kernel));
    // 3. The later frames ask nothing more
    hook(kernel.dispatcher());
    kernel.settle().unwrap();
    assert_eq!(asked.load(Ordering::SeqCst), 1, "the hook asked again");
}
