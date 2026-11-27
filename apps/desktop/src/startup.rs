//! Start-up commands after the kernel exists (architect §9.1 steps 8–10).
//!
//! Original: `Program.Main` after `SettingsManager.LoadAllSettings`. Ported from: `$TS apps/desktop/src/main/startup.ts`.
//! Order: pending-job marks, settings load, hotkey options and registration, recovery scan. The tray and hotkeys exist
//! before the main window opens, so a silent start still has both (`startup-order.test.ts`, F-APP-10).

use crate::logging::Logger;
use serde_json::json;
use sx_catalog::pending_requests;
use sx_cli_args::StartupOptions;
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
pub fn run(dispatcher: &mut Dispatcher, options: &StartupOptions, log: &Logger) -> Vec<StepResult> {
    // Jobs whose features are not built yet are marked pending first, so the job list is complete from the start
    let mut requests = pending_requests(Origin::Launch);
    requests.push(Request::new("settings.load", Origin::Launch).params(json!({})));
    // `-NoHotkeys` only silences the failed-hotkeys message
    requests.push(
        Request::new("hotkeys.settings", Origin::Launch)
            .params(json!({ "ignoreWarning": options.no_hotkeys })),
    );
    // No workflow owns a hotkey until the workflow screens exist (B-18); the manager still starts
    requests.push(
        Request::new("hotkeys.update", Origin::Launch)
            .params(json!({ "entries": [], "showFailed": !options.no_hotkeys })),
    );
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
