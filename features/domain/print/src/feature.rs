//! The print feature: commands that open and end the print session (the windows are shell contents).

use crate::service::PrintService;
use serde::{Serialize, Serializer};
use std::sync::Arc;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer};

/// The service behind a slice nothing writes.
#[derive(Clone)]
pub struct PrintEnv {
    /// The print session.
    pub service: Arc<PrintService>,
}

impl Serialize for PrintEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // The session holds the image to print, which is user content: nothing to inspect
        serializer.serialize_unit()
    }
}

/// `print.edit_settings`: opens the options window only to edit the settings (application settings, "Image print
/// settings...").
pub struct EditSettings;

impl Command for EditSettings {
    const ID: &'static str = "print.edit_settings";
    type Params = serde_json::Value;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.print.edit_settings")
    }

    fn run(ctx: &mut Ctx, _p: serde_json::Value) -> Result<(), CommandError> {
        ctx.read::<PrintEnv>()?.service.edit_settings();
        Ok(())
    }
}

/// `print.end`: the options window closed.
pub struct End;

impl Command for End {
    const ID: &'static str = "print.end";
    type Params = serde_json::Value;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.print.end")
    }

    fn run(ctx: &mut Ctx, _p: serde_json::Value) -> Result<(), CommandError> {
        ctx.read::<PrintEnv>()?.service.end();
        Ok(())
    }
}

/// The feature.
pub struct Print {
    env: PrintEnv,
}

impl Print {
    /// The feature over the service the windows share.
    pub fn new(service: Arc<PrintService>) -> Self {
        Self {
            env: PrintEnv { service },
        }
    }
}

impl Feature for Print {
    fn id(&self) -> &'static str {
        "print"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The service first: commands read it from this slice
        ins.slice(false, self.env.clone())?;
        ins.command::<EditSettings>()?;
        ins.command::<End>()
    }
}
