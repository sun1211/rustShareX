//! The context a command runs in. R1-03 holds the part that needs no store; R1-04 adds slice access, R1-05/06 add
//! events, effects, jobs and timers (architect §7.3, additive).

use std::borrow::Cow;
use sx_contracts::ids::DocumentId;
use sx_contracts::origin::Origin;

/// A command to run later: typed inside one feature, id plus JSON across features (architect §5.3).
#[derive(Clone, Debug, PartialEq)]
pub struct CommandRequest {
    /// Command id.
    pub id: Cow<'static, str>,
    /// JSON params.
    pub params: serde_json::Value,
}

/// A consistent, read-only view of the state (filled by R1-04).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReadView {
    /// Store version the view was taken at.
    pub version: u64,
}

/// What a running command may do; side effects take effect only at commit.
#[derive(Debug)]
pub struct Ctx {
    origin: Origin,
    target: Option<DocumentId>,
    queued: Vec<CommandRequest>,
}

impl Ctx {
    /// A context for a command from `origin` aimed at `target`.
    pub fn new(origin: Origin, target: Option<DocumentId>) -> Self {
        Self {
            origin,
            target,
            queued: Vec::new(),
        }
    }

    /// Where the command came from.
    pub fn origin(&self) -> Origin {
        self.origin
    }

    /// The editor document the command targets.
    pub fn target(&self) -> Option<DocumentId> {
        self.target
    }

    /// Queues a follow-up command that runs after this one commits (FIFO).
    pub fn enqueue(&mut self, next: CommandRequest) {
        self.queued.push(next);
    }

    /// Follow-ups queued so far, in order.
    pub fn queued(&self) -> &[CommandRequest] {
        &self.queued
    }

    /// Takes the queued follow-ups (the dispatcher does this at commit).
    pub fn take_queued(&mut self) -> Vec<CommandRequest> {
        std::mem::take(&mut self.queued)
    }
}
