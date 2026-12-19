//! Start-up commands after the kernel exists (architect §9.1 steps 8–10).
//!
//! Original: `Program.Main` after `SettingsManager.LoadAllSettings`. Ported from: `$TS apps/desktop/src/main/startup.ts`.
//! Order: capability table for the jobs, pending-job marks, settings load, hotkey options and registration, recovery
//! scan. The tray and hotkeys exist before the main window opens, so a silent start still has both
//! (`startup-order.test.ts`, F-APP-10).

use crate::logging::Logger;
use crate::runtime_settings::update_configure_params;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_catalog::pending_requests;
use sx_cli_args::StartupOptions;
use sx_contracts::capabilities::Capability;
use sx_contracts::origin::Origin;
use sx_kernel::{Dispatcher, Request};

/// Whether the main window opens at start. Ported from: `$TS` `app-service.ts` `shouldShowMainWindow` (used by `startup.ts`
/// `shouldShowMainWindowAtStart`): `-silent` or the SilentRun setting keep it closed only while the tray icon is shown, because
/// without the icon a closed window would leave the app unreachable.
pub fn should_show_main_window(silent_flag: bool, silent_run: bool, tray_shown: bool) -> bool {
    !((silent_flag || silent_run) && tray_shown)
}

/// The result of one start-up command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepResult {
    /// The command id.
    pub id: String,
    /// It ran without an error.
    pub ok: bool,
}

/// Runs the start-up commands in order and logs each result. A failing step never stops the next one.
///
/// `capabilities` is what this machine supports (`compose::Composed::capability_rows`).
pub fn run(
    dispatcher: &mut Dispatcher,
    options: &StartupOptions,
    capabilities: &[Capability],
    log: &Logger,
) -> Vec<StepResult> {
    // The jobs feature learns what the platform can do before anything can run a job, so a hotkey registered later
    // already refuses what the OS cannot do (Original: `createJobService({ settings, capabilities, log })`)
    let mut requests =
        vec![Request::new("jobs.configure", Origin::Launch).params(json!({ "capabilities": capabilities }))];
    // Jobs whose features are not built yet are marked pending next, so the job list is complete from the start
    requests.extend(pending_requests(Origin::Launch));
    requests.push(Request::new("settings.load", Origin::Launch).params(json!({})));
    // `-NoHotkeys` only silences the failed-hotkeys message
    requests.push(
        Request::new("hotkeys.settings", Origin::Launch)
            .params(json!({ "ignoreWarning": options.no_hotkeys })),
    );
    // The registration follows `settings.load`: the settings feature hands the workflows to the workflows feature,
    // which asks the hotkeys feature to register them (an empty update here would wipe them again)
    // Finished captures are kept in the history (the setting's default)
    requests
        .push(Request::new("tasks.configure", Origin::Launch).params(json!({ "historySaveTasks": true })));
    let mut results = Vec::new();
    // One dispatch per request, in order
    for request in requests {
        results.push(step(dispatcher, request, log));
    }
    // The update manager starts with the saved settings and the policy, which are known only once `settings.load` ran; the
    // scan stays the last step. Only this call waits a minute for the first check (`index.ts:1649-1650`)
    let configure = update_configure(dispatcher);
    results.push(step(dispatcher, configure, log));
    results.push(step(
        dispatcher,
        Request::new("recovery.scan", Origin::Launch).params(json!({})),
        log,
    ));
    log.info(&format!("start-up: {} steps ran", results.len()));
    results
}

/// Dispatches one start-up request; a failure is logged by id and error text only (no params: they may hold user content).
fn step(dispatcher: &mut Dispatcher, request: Request, log: &Logger) -> StepResult {
    let id = request.id.clone();
    let outcome = dispatcher.dispatch(request);
    // A failing step never stops the next one
    if let Err(error) = &outcome {
        log.info(&format!("start-up: {id} failed: {error}"));
    }
    StepResult {
        id,
        ok: outcome.is_ok(),
    }
}

/// `update.configure` for the loaded settings (`AutoCheckUpdate`, `UpdateChannel`) and the `DisableUpdateCheck` policy, as
/// the call made when the app starts.
fn update_configure(dispatcher: &Dispatcher) -> Request {
    let view = dispatcher.view();
    // The saved settings as plain JSON; a document that did not load gives `Null`, whose members all take their defaults
    let config = view
        .get::<sx_feature_settings::SettingsDocs>()
        .and_then(|docs| sx_sharex_json::from_value::<Value>(&docs.application).ok())
        .unwrap_or(Value::Null);
    // The policy the settings feature read with the load
    let policy_disabled = view
        .get::<sx_feature_settings::SettingsState>()
        .is_some_and(|s| s.update_check_disabled);
    Request::new("update.configure", Origin::Launch).params(update_configure_params(
        &config,
        policy_disabled,
        true,
    ))
}

/// The file in the personal folder that says the onboarding was finished.
pub const ONBOARDING_MARKER: &str = "Onboarding.done";

/// Reads the permissions once the settings are loaded; the onboarding window opens when one is missing and the
/// marker is absent (S-NEW-01).
pub fn read_permissions(dispatcher: &mut Dispatcher, personal: &Path, log: &Logger) {
    let params = json!({
        "os": crate::compose::current_os(),
        "onboardingDone": personal.join(ONBOARDING_MARKER).exists(),
        // Looking FFmpeg up runs `ffmpeg -version`: not before the tray is ready (plan v6 card S1); a window's own refresh does it
        "lookupFfmpeg": false,
    });
    // A failure is logged by id and error text only
    if let Err(error) =
        dispatcher.dispatch(Request::new("permissions.refresh", Origin::Launch).params(params))
    {
        log.info(&format!("start-up: permissions.refresh failed: {error}"));
    }
}

/// A frame hook that asks for the FFmpeg lookup the start-up read left out (`ffmpeg -version` is a child process, and none may
/// start before the tray is ready). It runs on the first frame, which comes after the tray, and refreshes once with the inputs
/// the state already holds, so nothing the first read learned is reset (plan v6 card S1).
pub fn ffmpeg_lookup_hook() -> crate::app::FrameHook {
    let mut asked = false;
    Box::new(move |dispatcher: &mut Dispatcher| {
        // One lookup per run is enough
        if asked {
            return;
        }
        // The state exists once the kernel is built; its own inputs go back so the refresh keeps the checklist's shape
        let Some((os, inputs)) = dispatcher
            .view()
            .get::<sx_feature_permissions::PermissionsState>()
            .map(|state| (state.os, state.inputs.clone()))
        else {
            // Not there yet: the next frame tries again
            return;
        };
        asked = true;
        // A refused refresh only leaves the FFmpeg row for the first refresh of a window
        let _ = dispatcher.dispatch(
            Request::new("permissions.refresh", Origin::Launch).params(json!({ "os": os, "inputs": inputs })),
        );
    })
}

/// A frame hook that writes the onboarding marker once the store says the onboarding is done.
pub fn onboarding_marker_hook(personal: PathBuf, log: Arc<Logger>) -> crate::app::FrameHook {
    let mut written = false;
    Box::new(move |dispatcher: &mut Dispatcher| {
        // One write per run is enough
        if written {
            return;
        }
        let done = dispatcher
            .view()
            .get::<sx_feature_permissions::PermissionsState>()
            .is_some_and(|s| s.onboarding_done);
        // The store has not heard the user finish yet
        if !done {
            return;
        }
        written = true;
        // A marker that cannot be written only shows the window again at the next start
        if let Err(error) = std::fs::write(personal.join(ONBOARDING_MARKER), b"") {
            log.info(&format!("onboarding marker: {error}"));
        }
    })
}

/// Whether the start screen opens now: the setting is on (the e2e build keeps it closed unless a test asks for it).
pub fn start_screen_wanted(dispatcher: &Dispatcher, e2e_allows: bool) -> bool {
    // E2E runs skip the screen unless a test asks for it
    if !e2e_allows {
        return false;
    }
    dispatcher
        .view()
        .get::<sx_feature_settings::state::SettingsDocs>()
        .and_then(|docs| {
            docs.application
                .as_object()
                .and_then(|o| o.get("ShowStartScreen"))
                .and_then(|v| v.as_bool())
        })
        .unwrap_or(false)
}

/// A frame hook that hands the app's log lines to the logs feature, which the debug log window reads.
pub fn log_feed_hook(log: Arc<Logger>) -> crate::app::FrameHook {
    Box::new(move |dispatcher: &mut Dispatcher| {
        // One `logs.write` per line written since the last frame
        for (seconds, message) in log.take_fresh() {
            let params =
                json!({ "level": "info", "message": message, "timeMs": seconds.saturating_mul(1000) });
            // A refused line is dropped: the file has it already
            let _ = dispatcher.dispatch(Request::new("logs.write", Origin::Launch).params(params));
        }
    })
}
