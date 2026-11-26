//! The video player's command logic on the test kernel (keys, seek, volume, fullscreen, title).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sx_contracts::origin::Origin;
use sx_feature_tools_video::player::{
    PlayerState, VideoPlayer, seek_max, seek_target, volume_after, window_title,
};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, robustness};

fn kernel() -> TestKernel {
    TestKernel::with(KernelBuilder::new().add(VideoPlayer))
        .start()
        .unwrap()
}

fn ui(k: &mut TestKernel, id: &str, params: Value) {
    k.dispatch_as(Origin::Ui, id, params).unwrap();
    k.settle().unwrap();
}

fn state(k: &TestKernel) -> PlayerState {
    k.view().get::<PlayerState>().unwrap().clone()
}

/// Opens a 60 s video.
fn opened() -> TestKernel {
    let mut k = kernel();
    ui(&mut k, "video_player.open", json!({ "path": "C:\\v\\clip.mp4" }));
    // The decoder reports the length like the real one would.
    k.dispatch_as(Origin::Job, "video_player.loaded", json!({ "length": 60.0 }))
        .unwrap();
    k.settle().unwrap();
    k
}

/// Covers: [F-T-21]
#[test]
fn opening_shows_loading_until_the_length_is_known() {
    // The hint stays until `loaded`; the title carries the file name.
    let mut k = kernel();
    ui(&mut k, "video_player.open", json!({ "path": "/v/clip.mp4" }));
    assert!(state(&k).loading && state(&k).opened);
    k.dispatch_as(Origin::Job, "video_player.loaded", json!({ "length": 12.5 }))
        .unwrap();
    assert!(!state(&k).loading);
    assert_eq!(state(&k).length, 12.5);
    assert_eq!(
        window_title(Some("C:\\v\\clip.mp4")),
        "clip.mp4 - ShareX - Video player"
    );
    assert_eq!(window_title(None), "ShareX - Video player");
}

/// Covers: [F-T-21]
#[test]
fn seek_keys_move_five_seconds_and_stay_inside_the_video() {
    // Right adds 5 s, left at 0 stays at 0, right at the end stays at the end.
    let mut k = opened();
    ui(&mut k, "video_player.seek_by", json!({ "seconds": 5.0 }));
    assert_eq!(state(&k).time, 5.0);
    ui(&mut k, "video_player.seek_by", json!({ "seconds": -50.0 }));
    assert_eq!(state(&k).time, 0.0);
    ui(&mut k, "video_player.seek_to", json!({ "seconds": 999.0 }));
    assert_eq!(state(&k).time, 60.0);
    assert_eq!(seek_target(1.0, 5.0, 0.0), 0.0);
    assert_eq!(seek_max(0.0), 1.0);
    assert_eq!(seek_max(60.0), 60.0);
}

/// Covers: [F-T-21]
#[test]
fn volume_steps_clamp_and_mute_toggles() {
    // Up from 1.0 stays 1.0; down steps 0.05; below 0 clamps; mute flips without touching the volume.
    let mut k = opened();
    ui(&mut k, "video_player.volume_by", json!({ "delta": 0.05 }));
    assert_eq!(state(&k).volume, 1.0);
    ui(&mut k, "video_player.volume_by", json!({ "delta": -0.05 }));
    assert!((state(&k).volume - 0.95).abs() < 1e-9);
    ui(&mut k, "video_player.set_volume", json!({ "volume": -3.0 }));
    assert_eq!(state(&k).volume, 0.0);
    ui(&mut k, "video_player.toggle_mute", json!({}));
    assert!(state(&k).muted);
    ui(&mut k, "video_player.toggle_mute", json!({}));
    assert!(!state(&k).muted);
    assert_eq!(volume_after(0.5, 2.0), 1.0);
}

/// Covers: [F-T-21]
#[test]
fn space_toggles_play_and_frames_step_by_one_thirtieth() {
    // Toggle flips playing; a step moves 1/30 s and never below 0.
    let mut k = opened();
    ui(&mut k, "video_player.toggle", json!({}));
    assert!(state(&k).playing);
    ui(&mut k, "video_player.toggle", json!({}));
    assert!(!state(&k).playing);
    ui(&mut k, "video_player.step", json!({ "direction": 1 }));
    assert!((state(&k).time - 1.0 / 30.0).abs() < 1e-9);
    ui(&mut k, "video_player.step", json!({ "direction": -1 }));
    ui(&mut k, "video_player.step", json!({ "direction": -1 }));
    assert_eq!(state(&k).time, 0.0);
}

/// Covers: [F-T-21]
#[test]
fn fullscreen_toggles_and_escape_only_leaves_it() {
    // F11 enters, Esc leaves, Esc outside fullscreen does nothing.
    let mut k = opened();
    ui(&mut k, "video_player.exit_fullscreen", json!({}));
    assert!(!state(&k).fullscreen);
    ui(&mut k, "video_player.toggle_fullscreen", json!({}));
    assert!(state(&k).fullscreen);
    ui(&mut k, "video_player.exit_fullscreen", json!({}));
    assert!(!state(&k).fullscreen);
}

/// Covers: [F-T-21]
#[test]
fn invalid_input_is_refused_and_changes_nothing() {
    // Empty path, a NaN-like number and a wrong direction leave the state alone.
    let mut k = opened();
    let before = serde_json::to_string(&state(&k)).unwrap();
    assert!(
        k.dispatch_as(Origin::Ui, "video_player.open", json!({ "path": "" }))
            .is_err()
    );
    assert!(
        k.dispatch_as(Origin::Ui, "video_player.seek_by", json!({ "seconds": "x" }))
            .is_err()
    );
    assert!(
        k.dispatch_as(Origin::Ui, "video_player.step", json!({ "direction": 2 }))
            .is_err()
    );
    assert_eq!(serde_json::to_string(&state(&k)).unwrap(), before);
}

/// Covers: [F-T-21]
#[test]
fn junk_params_never_panic_or_change_state_on_error() {
    // Every command, every origin, junk shapes.
    let mut k = kernel();
    let report = robustness::run(&mut k);
    assert!(report.violations.is_empty(), "{:?}", report.violations);
    assert_eq!(
        report.dispatched,
        k.registry_len() * Origin::ALL.len() * robustness::junk_params().len()
    );
}
