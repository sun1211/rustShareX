//! Which recorder backend a session uses: FFmpeg when it can capture the screen, the in-app display-stream fallback
//! when it cannot (Wayland has no x11grab), otherwise none.
//!
//! Ported from: `$TS features/recording/backend.ts`.

use sx_contracts::os::Os;

/// The backend a session records with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecorderBackendKind {
    /// FFmpeg grabbers.
    Ffmpeg,
    /// The display stream recorded in a hidden renderer.
    MediaRecorder,
    /// Nothing can record.
    None,
}

/// What the choice depends on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackendInputs {
    /// The OS.
    pub platform: Os,
    /// Linux session type (`XDG_SESSION_TYPE`): "x11", "wayland" or none.
    pub session_type: Option<String>,
    /// FFmpeg is located and runnable.
    pub ffmpeg_ready: bool,
    /// The app can open a display or window stream.
    pub can_get_display_media: bool,
}

/// FFmpeg screen capture works on Windows, macOS and Linux X11; Wayland sessions cannot be grabbed.
pub fn ffmpeg_can_capture_screen(platform: Os, session_type: Option<&str>) -> bool {
    // Only a Linux Wayland session (any letter case) blocks the grabbers
    platform != Os::Linux || !session_type.is_some_and(|s| s.eq_ignore_ascii_case("wayland"))
}

/// FFmpeg first when it can both run and capture; the fallback when only the display stream is possible; else none.
pub fn select_recorder_backend(inputs: &BackendInputs) -> RecorderBackendKind {
    // The normal case: FFmpeg is there and the session can be grabbed
    if inputs.ffmpeg_ready && ffmpeg_can_capture_screen(inputs.platform, inputs.session_type.as_deref()) {
        return RecorderBackendKind::Ffmpeg;
    }
    // Wayland (or no FFmpeg): record the display stream
    if inputs.can_get_display_media {
        return RecorderBackendKind::MediaRecorder;
    }
    RecorderBackendKind::None
}

#[cfg(test)]
mod tests {
    use super::*;
    use RecorderBackendKind as K;

    fn base() -> BackendInputs {
        BackendInputs {
            platform: Os::Linux,
            session_type: Some("x11".into()),
            ffmpeg_ready: true,
            can_get_display_media: true,
        }
    }

    /// Covers: [F-REC-01]
    // Ported: backend.test.ts "uses FFmpeg whenever it can run and capture"
    #[test]
    fn uses_ffmpeg_whenever_it_can_run_and_capture() {
        // Scenario: each platform with FFmpeg ready
        let on = |platform, session_type| BackendInputs {
            platform,
            session_type,
            ..base()
        };
        assert_eq!(select_recorder_backend(&base()), K::Ffmpeg);
        assert_eq!(select_recorder_backend(&on(Os::Windows, None)), K::Ffmpeg);
        assert_eq!(select_recorder_backend(&on(Os::Macos, None)), K::Ffmpeg);
    }

    /// Covers: [F-REC-01]
    // Ported: backend.test.ts "a Wayland session falls back to the MediaRecorder even with FFmpeg"
    #[test]
    fn a_wayland_session_falls_back_even_with_ffmpeg() {
        // Scenario: Wayland, any letter case
        let wayland = BackendInputs {
            session_type: Some("wayland".into()),
            ..base()
        };
        assert_eq!(select_recorder_backend(&wayland), K::MediaRecorder);
        assert!(!ffmpeg_can_capture_screen(Os::Linux, Some("Wayland")));
        assert!(ffmpeg_can_capture_screen(Os::Macos, Some("wayland")));
    }

    /// Covers: [F-REC-01]
    // Ported: backend.test.ts "without FFmpeg the browser stream is used, and without either there is no backend"
    #[test]
    fn without_ffmpeg_the_stream_is_used_and_without_either_there_is_none() {
        // Scenario: missing FFmpeg; nothing
        let no_ffmpeg = BackendInputs {
            ffmpeg_ready: false,
            ..base()
        };
        assert_eq!(select_recorder_backend(&no_ffmpeg), K::MediaRecorder);
        let nothing = BackendInputs {
            can_get_display_media: false,
            ..no_ffmpeg
        };
        assert_eq!(select_recorder_backend(&nothing), K::None);
    }
}
