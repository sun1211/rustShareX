//! Start-up commands after the kernel exists (architect §9.1 steps 8–10).
//!
//! Original: `Program.Main` after `SettingsManager.LoadAllSettings`. Ported from: `$TS apps/desktop/src/main/startup.ts`.
//! Order: capability table for the jobs, pending-job marks, settings load, hotkey options and registration, recovery
//! scan. The tray and hotkeys exist before the main window opens, so a silent start still has both
//! (`startup-order.test.ts`, F-APP-10).

use crate::logging::Logger;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_catalog::pending_requests;
use sx_cli_args::StartupOptions;
use sx_contracts::capabilities::Capability;
use sx_contracts::origin::Origin;
use sx_kernel::{Dispatcher, Request};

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
    requests.push(Request::new("recovery.scan", Origin::Launch).params(json!({})));
    let mut results = Vec::new();
    // One dispatch per request, in order
    for request in requests {
        let id = request.id.clone();
        let outcome = dispatcher.dispatch(request);
        // A failure is logged by id and error text only (no params: they may hold user content)
        if let Err(error) = &outcome {
            log.info(&format!("start-up: {id} failed: {error}"));
        }
        results.push(StepResult {
            id,
            ok: outcome.is_ok(),
        });
    }
    log.info(&format!("start-up: {} steps ran", results.len()));
    results
}

/// The file in the personal folder that says the onboarding was finished.
pub const ONBOARDING_MARKER: &str = "Onboarding.done";

/// Reads the permissions once the settings are loaded; the onboarding window opens when one is missing and the
/// marker is absent (S-NEW-01).
pub fn read_permissions(dispatcher: &mut Dispatcher, personal: &Path, log: &Logger) {
    let params = json!({
        "os": crate::compose::current_os(),
        "onboardingDone": personal.join(ONBOARDING_MARKER).exists(),
    });
    // A failure is logged by id and error text only
    if let Err(error) =
        dispatcher.dispatch(Request::new("permissions.refresh", Origin::Launch).params(params))
    {
        log.info(&format!("start-up: permissions.refresh failed: {error}"));
    }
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
