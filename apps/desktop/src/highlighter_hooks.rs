//! Connects the recorder and the settings to the mouse highlighter (FR-42, v4/03 A-3).
//!
//! Original: `MouseHighlighterService.ActivateOnStartup` (flow 01 §7) and `BeginRecordingAsync` (flow 11 §3). The recording
//! feature and the screen tools do not know each other; this is the one place that does. It reads the recorder's state and
//! the settings document from the shared view and asks the screen tools through their commands.

use crate::app::FrameHook;
use serde_json::json;
use sx_contracts::origin::Origin;
use sx_feature_recording::commands::RecordingState;
use sx_feature_settings::SettingsDocs;

/// Whether the recorder wants the highlighter held on now: the run asked for it and the recorder is past its start. While
/// the run only waits for the region (`idle`) or has ended there is nothing to highlight.
fn wants_highlighter(state: &RecordingState) -> bool {
    state.running && state.highlighter && !matches!(state.phase, "idle" | "done" | "aborted" | "failed")
}

/// The frame hook: asks for the start-up highlighting once the settings are loaded, and holds or releases the highlighter when
/// the recorder's wish changes.
pub fn frame_hook() -> FrameHook {
    // Whether the start-up command went out, and whether a recording holds the highlighter now
    let mut started = false;
    let mut holding = false;
    Box::new(move |dispatcher| {
        let view = dispatcher.view();
        // 1. Once the settings are loaded the options say whether the highlighter starts with the app
        if !started
            && view
                .get::<SettingsDocs>()
                .is_some_and(|docs| docs.application.as_object().is_some())
        {
            started = true;
            // A refused start is told to the window's error line by the highlighter itself
            let _ = dispatcher.dispatch(
                sx_kernel::Request::new("tools_screen.highlighter.startup", Origin::Ui).params(json!({})),
            );
        }
        // 2. A recording that asked for the highlighter holds it; the end of the recording lets go
        let wanted = view.get::<RecordingState>().is_some_and(wants_highlighter);
        // Only a change is sent
        if wanted != holding {
            holding = wanted;
            let _ = dispatcher.dispatch(
                sx_kernel::Request::new("tools_screen.highlighter.recording", Origin::Ui)
                    .params(json!({ "on": wanted })),
            );
        }
    })
}
