//! Policy (pipeline step 3): origin rules, system policies and the destructive guard (architect §8.2, §12).

use crate::command::{CommandError, CommandMeta, ReadView};
use crate::message::{MessageExt, message};
use sx_contracts::origin::Origin;

/// System-level restrictions (`DisableUpload`, hotkeys disabled, full-screen apps, ...). The `settings` feature
/// provides the real one; the dispatcher only asks.
pub trait SystemPolicy: Send {
    /// `Err(reason)` refuses `command` for `origin`; the reason is a translation key message.
    fn check(
        &self,
        command: &str,
        origin: Origin,
        view: &ReadView,
    ) -> Result<(), sx_contracts::message::Message>;

    /// Tasks that are running now, for the destructive-command guard.
    fn running_tasks(&self, _view: &ReadView) -> usize {
        0
    }
}

/// The policy that refuses nothing.
pub struct AllowAll;

impl SystemPolicy for AllowAll {
    fn check(
        &self,
        _command: &str,
        _origin: Origin,
        _view: &ReadView,
    ) -> Result<(), sx_contracts::message::Message> {
        Ok(())
    }
}

/// Whether `meta` accepts `origin`: event handlers only run `reaction_safe` commands, every other origin needs
/// to be in the command's list.
pub fn origin_allowed(meta: &CommandMeta, origin: Origin) -> bool {
    // Events are decided by the flag alone, so a command cannot opt in by listing `Event`.
    if origin == Origin::Event {
        return meta.reaction_safe;
    }
    meta.origins.contains(&origin)
}

/// Pipeline step 3 as one function: origin list, system policy, then the destructive guard.
pub fn check(
    id: &str,
    meta: &CommandMeta,
    origin: Origin,
    force: bool,
    policy: &dyn SystemPolicy,
    view: &ReadView,
) -> Result<(), CommandError> {
    // The origin rule comes first: it needs no state.
    if !origin_allowed(meta, origin) {
        return Err(CommandError::Forbidden(
            message("reason.originNotAllowed")
                .with("command", id)
                .with("origin", format!("{origin:?}")),
        ));
    }
    // System policies can refuse any origin; none can bypass them.
    policy.check(id, origin, view).map_err(CommandError::Forbidden)?;
    // A destructive command needs `force` while work would be lost.
    if meta.destructive && !force {
        let unsaved = view.documents().iter().any(|d| d.dirty);
        // Running tasks and unsaved editor sessions both count as work that would be lost.
        if policy.running_tasks(view) > 0 || unsaved {
            return Err(CommandError::NeedsForce);
        }
    }
    Ok(())
}
