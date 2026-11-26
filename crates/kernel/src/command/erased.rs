//! Type erasure so the dispatcher can run any command from an id and JSON params.

use super::{Command, CommandError, CommandMeta, Ctx, ReadView};
use crate::message::message;
use crate::redact::redact;
use std::marker::PhantomData;
use sx_contracts::message::Message;

/// A command seen without its types.
pub trait ErasedCommand: Send + Sync {
    /// The command id.
    fn id(&self) -> &'static str;
    /// Its metadata.
    fn meta(&self) -> CommandMeta;
    /// Checks that `params` decode into the command's type (pipeline step 2).
    fn validate_params(&self, params: &serde_json::Value) -> Result<(), CommandError>;
    /// Decodes `params` and checks the precondition; a decode failure reports as `error.validation`.
    fn enabled(&self, view: &ReadView, params: &serde_json::Value) -> Result<(), Message>;
    /// Decodes `params`, runs, and encodes the output.
    fn run(&self, ctx: &mut Ctx, params: serde_json::Value) -> Result<serde_json::Value, CommandError>;
}

/// Adapter from a typed command to [`ErasedCommand`].
pub(super) struct Typed<C: Command>(pub PhantomData<fn() -> C>);

impl<C: Command> ErasedCommand for Typed<C> {
    fn id(&self) -> &'static str {
        C::ID
    }

    fn meta(&self) -> CommandMeta {
        C::metadata()
    }

    fn validate_params(&self, params: &serde_json::Value) -> Result<(), CommandError> {
        // Same redacted text as a failed `run` decode, so callers see one error shape.
        serde_json::from_value::<C::Params>(params.clone())
            .map(|_| ())
            .map_err(|e| CommandError::InvalidParams(redact(&e.to_string())))
    }

    fn enabled(&self, view: &ReadView, params: &serde_json::Value) -> Result<(), Message> {
        // Params that do not decode cannot be checked; say so rather than guessing.
        match serde_json::from_value::<C::Params>(params.clone()) {
            Ok(p) => C::enabled(view, &p),
            Err(_) => Err(message("error.validation")),
        }
    }

    fn run(&self, ctx: &mut Ctx, params: serde_json::Value) -> Result<serde_json::Value, CommandError> {
        // A decode failure is the caller's fault: InvalidParams, with the serde text redacted.
        let typed = serde_json::from_value::<C::Params>(params)
            .map_err(|e| CommandError::InvalidParams(redact(&e.to_string())))?;
        let output = C::run(ctx, typed)?;
        // An output that cannot be encoded is a bug in the command, not in the caller.
        serde_json::to_value(output).map_err(|e| CommandError::Failed {
            key: message("error.unknown").key,
            detail: redact(&e.to_string()),
        })
    }
}

impl<C: Command> Typed<C> {
    /// Marker constructor used by the registry.
    pub(super) fn new() -> Self {
        Self(PhantomData)
    }
}
