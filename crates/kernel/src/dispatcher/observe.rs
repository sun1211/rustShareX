//! Observe (pipeline step 14): one span per command with id, origin, duration and outcome.

use crate::command::CommandError;
use std::time::Duration;
use sx_contracts::origin::Origin;

/// What one dispatched command looked like from outside. Never carries params or user content (architect §15).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    /// Command id as requested.
    pub command: String,
    /// Where it came from.
    pub origin: Origin,
    /// Wall time of the whole pipeline.
    pub duration: Duration,
    /// `ok` or the error kind.
    pub outcome: &'static str,
    /// 0 for the request itself, n for the n-th follow-up generation.
    pub depth: usize,
}

/// Receives one [`Observation`] per command.
pub trait Observer: Send {
    /// Called after the command finished, successfully or not.
    fn observe(&mut self, observation: &Observation);
}

/// The default observer: a `tracing` event per command, redacted by construction (no params).
pub struct TracingObserver;

impl Observer for TracingObserver {
    fn observe(&mut self, o: &Observation) {
        tracing::info!(
            target: "sx::command",
            command = %o.command,
            origin = ?o.origin,
            duration_ms = u64::try_from(o.duration.as_millis()).unwrap_or(u64::MAX),
            outcome = o.outcome,
            depth = o.depth,
            "command"
        );
    }
}

/// A short stable name for an error, used as the outcome label.
pub fn outcome_of(result: &Result<impl Sized, CommandError>) -> &'static str {
    // Each variant gets its own label so dashboards and tests can tell them apart.
    match result {
        Ok(_) => "ok",
        Err(CommandError::Unknown(_)) => "unknown",
        Err(CommandError::InvalidParams(_)) => "invalidParams",
        Err(CommandError::Forbidden(_)) => "forbidden",
        Err(CommandError::NeedsForce) => "needsForce",
        Err(CommandError::NoDocument) => "noDocument",
        Err(CommandError::Disabled(_)) => "disabled",
        Err(CommandError::Failed { .. }) => "failed",
        Err(CommandError::Internal) => "internal",
    }
}
