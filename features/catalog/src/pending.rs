//! Jobs whose handler arrives with a later card. `jobs.status` reports them as "not yet ported" instead of
//! "unhandled"; the list must be empty at the R9 gate (R4-05). Remove a row in the card that adds its handler.
//! It is empty since the five last jobs got theirs (plan G4: the video converter, trimmer and thumbnailer, the
//! animated GIF trimmer and `DisableHotkeys`).

use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_kernel::Request;

/// Each card with the jobs it will handle. Empty: every job has a handler in every composition (the video tools
/// join the catalog with [`crate::VideoAdapters::headless`] when a root passes none, `DisableHotkeys` is handled by the
/// hotkeys feature), so `jobs.status` reports nothing pending. A later card that adds a job before its handler lists
/// it here.
pub const PENDING: &[(&str, &[JobKind])] = &[];

/// One `jobs.mark_pending` request per card of [`PENDING`], dispatched by the composition root after start-up.
pub fn pending_requests(origin: Origin) -> Vec<Request> {
    PENDING
        .iter()
        .map(|(card, jobs)| {
            Request::new("jobs.mark_pending", origin)
                .params(serde_json::json!({ "jobs": jobs, "card": card }))
        })
        .collect()
}
