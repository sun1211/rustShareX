//! Pure rules of the recovery feature.
//! Ported from: `$TS apps/desktop/test/crash-recovery.test.ts` (RL-08) plus the recovery-folder name rule.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_feature_recovery::rules::{RendererAction, rejection_line, renderer_gone, valid_name, window_of_url};

/// Covers: [F-RGN-01]
#[test]
fn reads_the_window_kind_from_a_page_url() {
    // Ported: dev server, packaged file and a page without the parameter
    assert_eq!(
        window_of_url("file:///app/renderer/index.html?window=overlay%3A1").as_deref(),
        Some("overlay:1")
    );
    assert_eq!(
        window_of_url("http://localhost:5173/renderer/index.html?window=main&x=1").as_deref(),
        Some("main")
    );
    assert_eq!(window_of_url("about:blank"), None);
}

/// Covers: [F-RGN-01]
#[test]
fn the_window_parameter_needs_a_value_and_ends_at_a_fragment() {
    // Edge: an empty value is no window, a fragment ends the value, a similar name is not the parameter
    assert_eq!(window_of_url("x://a?window="), None);
    assert_eq!(window_of_url("x://a?window=main#top").as_deref(), Some("main"));
    assert_eq!(window_of_url("x://a?xwindow=main"), None);
    // Edge: a broken percent escape stays as written instead of failing
    assert_eq!(window_of_url("x://a?window=ma%zzin").as_deref(), Some("ma%zzin"));
}

/// Covers: [F-RGN-01]
#[test]
fn a_crashed_overlay_is_recovered_any_other_window_is_reloaded_and_a_clean_exit_is_left_alone() {
    // Ported: overlay of display 2 crashed, the main window was killed by the OS, a window closed on purpose
    assert_eq!(
        renderer_gone("file:///x/index.html?window=overlay%3A2", "crashed"),
        RendererAction::RecoverOverlay("2".to_owned())
    );
    assert_eq!(
        renderer_gone("file:///x/index.html?window=main", "oom"),
        RendererAction::Reload
    );
    assert_eq!(
        renderer_gone("file:///x/index.html?window=main", "clean-exit"),
        RendererAction::None
    );
    // Edge: a clean exit of an overlay is not recovered either, and an unknown page is reloaded
    assert_eq!(
        renderer_gone("file:///x/index.html?window=overlay%3A2", "clean-exit"),
        RendererAction::None
    );
    assert_eq!(renderer_gone("about:blank", "crashed"), RendererAction::Reload);
}

/// Covers: [F-RGN-01]
#[test]
fn an_overlay_without_a_display_id_is_reloaded_not_recovered() {
    // Edge: `overlay:` with nothing after it cannot name a display
    assert_eq!(
        renderer_gone("x://a?window=overlay:", "crashed"),
        RendererAction::Reload
    );
}

/// Covers: [F-RGN-01]
#[test]
fn an_unhandled_failure_is_logged_with_secrets_redacted() {
    // Ported: a failure whose message carries a bearer token
    let line = rejection_line("upload failed: Authorization: Bearer abc123secret");
    assert!(line.contains("Unhandled promise rejection"));
    assert!(!line.contains("abc123secret"));
}

/// Covers: [FS-06-07]
#[test]
fn only_a_single_file_name_is_a_recovery_file() {
    // Valid: ordinary names, dots inside, spaces, non-ASCII
    for name in ["shot.png", "a b.png", ".hidden", "ảnh.png", "a..b"] {
        assert!(valid_name(name), "{name}");
    }
    // Invalid: empty, the folder itself and its parent, separators of both kinds, NUL, control characters
    for name in [
        "", ".", "..", "a/b", "a\\b", "/abs", "C:\\x", "a\0b", "a\nb", "../x",
    ] {
        assert!(!valid_name(name), "{name:?}");
    }
}
