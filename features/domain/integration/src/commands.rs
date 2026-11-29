//! Commands of the integration feature: list, toggle and the start-up file type registration.
//!
//! Original: `IntegrationHelpers` (flow 18). Ported from: `$TS integration-service.ts`.

use crate::model::IntegrationId;
use crate::service::{IntegrationService, IntegrationStatus};
use crate::{IntegrationEnv, redact_detail};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, InstallError, Installer};

/// The service behind the commands.
fn service(ctx: &Ctx) -> Result<Arc<IntegrationService>, CommandError> {
    Ok(Arc::clone(&ctx.read::<IntegrationEnv>()?.0))
}

/// `integration.list`: every integration of this OS with its state.
pub struct List;

impl Command for List {
    const ID: &'static str = "integration.list";
    type Params = serde_json::Value;
    type Output = Vec<IntegrationStatus>;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.integration.list")
    }

    fn run(ctx: &mut Ctx, _p: serde_json::Value) -> Result<Vec<IntegrationStatus>, CommandError> {
        Ok(service(ctx)?.list())
    }
}

/// Params of `integration.set`.
#[derive(Serialize, Deserialize)]
pub struct SetParams {
    /// The integration.
    pub id: IntegrationId,
    /// On or off.
    pub on: bool,
}

/// `integration.set`: turns one integration on or off.
pub struct Set;

impl Command for Set {
    const ID: &'static str = "integration.set";
    type Params = SetParams;
    type Output = IntegrationStatus;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.integration.set")
    }

    fn run(ctx: &mut Ctx, p: SetParams) -> Result<IntegrationStatus, CommandError> {
        // A refusal (policy, unsupported, OS error) is a failed command with a redacted detail.
        service(ctx)?
            .set(p.id, p.on)
            .map_err(|detail| CommandError::Failed {
                key: "integration-failed".to_owned(),
                detail: redact_detail(&detail),
            })
    }
}

/// `integration.register_missing`: start-up registration of the file types.
pub struct RegisterMissing;

impl Command for RegisterMissing {
    const ID: &'static str = "integration.register_missing";
    type Params = serde_json::Value;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.integration.register_missing")
    }

    fn run(ctx: &mut Ctx, _p: serde_json::Value) -> Result<(), CommandError> {
        service(ctx)?.register_missing_file_types();
        Ok(())
    }
}

/// Registers every command.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    ins.command::<List>()?;
    ins.command::<Set>()?;
    ins.command::<RegisterMissing>()
}
