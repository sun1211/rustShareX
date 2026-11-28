//! The `effects` feature: the `ImageEffects` job opens the window (S-FX-01), optionally on a file.
//!
//! Original: the "Image effects" tool and the `ImageEffects` hotkey job. Ported from:
//! `$TS apps/desktop/src/main/effects-windows.ts` (the window opens from the job). The window reads
//! [`EffectsWindowState`]; this crate's `ui` module opens it when `window_opens` grows.

use serde::{Deserialize, Serialize};
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer};

/// What the window asks the store for.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectsWindowState {
    /// How many times the window was asked to open (`ImageEffects` job).
    pub window_opens: u64,
    /// The picture the last open came with; a path is user content, so it stays out of `state.inspect`.
    #[serde(skip)]
    pub file: Option<String>,
}

/// Parameters of `effects.open` (the jobs feature adds more; they are not needed here).
#[derive(Deserialize, Serialize)]
pub struct OpenParams {
    /// The picture to open the window on.
    #[serde(default)]
    pub file: Option<String>,
}

/// Asks for the window.
pub struct Open;

impl Command for Open {
    const ID: &'static str = "effects.open";
    type Params = OpenParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.effects.open")
    }

    fn run(ctx: &mut Ctx, p: OpenParams) -> Result<(), CommandError> {
        ctx.write::<EffectsWindowState, _>(|s| {
            s.window_opens = s.window_opens.saturating_add(1);
            s.file = p.file.filter(|f| !f.is_empty());
        })
    }
}

/// The feature.
#[derive(Default)]
pub struct Effects;

impl Feature for Effects {
    fn id(&self) -> &'static str {
        "effects"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(true, EffectsWindowState::default())?;
        ins.command::<Open>()?;
        // The `ImageEffects` job opens the window
        ins.job_handler(JobHandler {
            job: JobKind::ImageEffects,
            command: "effects.open",
        })
    }
}
