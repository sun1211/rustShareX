//! The command contract: typed commands, an erased entry for JSON dispatch, metadata, errors and the registry
//! (architect §7.1, §11).
//!
//! Original: none (new architecture). Dispatch lives in R1-05; this module is the data and the lookup.

mod ctx;
mod erased;
mod error;
mod meta;
mod registry;

pub use ctx::{CommandRequest, Ctx, Outbox, ReadView};
pub use erased::ErasedCommand;
pub use error::CommandError;
pub use meta::{ALL_BUT_EVENT, CommandMeta};
pub use registry::{CommandInfo, InstallError, Registry};

use serde::Serialize;
use serde::de::DeserializeOwned;
use sx_contracts::message::Message;

/// A typed command. Params and output are serialisable so the CLI, control channel, hotkeys, tray items and logs
/// can all name it (architect §7.1).
pub trait Command: Send + Sync + 'static {
    /// Unique, stable, namespaced id such as `capture.region`.
    const ID: &'static str;
    /// Parameters, decoded from JSON for erased dispatch.
    type Params: DeserializeOwned + Serialize;
    /// Result value.
    type Output: Serialize;

    /// Label key, shortcut, allowed origins and flags.
    fn metadata() -> CommandMeta;

    /// Read-only precondition check: `Ok` or the reason key shown as the disabled tooltip.
    fn enabled(_view: &ReadView, _params: &Self::Params) -> Result<(), Message> {
        Ok(())
    }

    /// Runs the command. If it errors or panics nothing it did is kept.
    fn run(ctx: &mut Ctx, params: Self::Params) -> Result<Self::Output, CommandError>;
}
