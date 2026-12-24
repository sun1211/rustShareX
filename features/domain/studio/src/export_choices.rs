//! The choices of the export dialog: kept in one file of the personal folder and offered again for the next export.
//!
//! Original: none (deviation X19, plan v8 U-41).

use crate::commands::{ShowParams, StudioEnv, StudioState};
use crate::kept::{Kept, Stored};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sx_contracts::origin::Origin;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_studio_model::ExportPrefs;

/// The name of the file in the personal folder.
pub const EXPORT_FILE: &str = "StudioExport.json";

/// The choices and their file.
pub type ChoiceStore = Kept<ExportPrefs>;

impl Stored for ExportPrefs {
    fn read(text: &str) -> Self {
        Self::from_json(text)
    }

    fn text(&self) -> String {
        self.to_json()
    }
}

/// Shows or hides the dialog.
pub struct ExportDialog;

impl Command for ExportDialog {
    const ID: &'static str = "studio.export_dialog";
    type Params = ShowParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.export_dialog")
    }

    fn run(ctx: &mut Ctx, p: ShowParams) -> Result<(), CommandError> {
        ctx.write::<StudioState, _>(|s| s.exporting = p.open)
    }
}

/// Parameters of `studio.export_choose`.
#[derive(Deserialize, Serialize)]
pub struct ChooseParams {
    /// All choices.
    pub prefs: ExportPrefs,
}

/// Keeps the choices of the dialog.
pub struct Choose;

impl Command for Choose {
    const ID: &'static str = "studio.export_choose";
    type Params = ChooseParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.export_choose")
    }

    fn run(ctx: &mut Ctx, p: ChooseParams) -> Result<(), CommandError> {
        ctx.write::<StudioState, _>(|s| s.export_prefs = p.prefs)?;
        let env = ctx.read::<StudioEnv>()?.clone();
        // The dialog shows a wrong size and says so, but nobody wants it back later
        if !p.prefs.is_valid()
            || !env
                .choices
                .change(|kept| std::mem::replace(kept, p.prefs) != p.prefs)
        {
            // Nothing new to write
            return Ok(());
        }
        let answer = |written: bool| CommandRequest {
            id: ChoicesWritten::ID.into(),
            params: json!({ "written": written }),
        };
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "studio.export_choose",
            run: Box::new(move |_env| answer(env.choices.write(&*env.hub.fs))),
            failure: answer(false),
        });
        Ok(())
    }
}

/// Parameters of `studio.export_choices_written`.
#[derive(Deserialize, Serialize)]
pub struct ChoicesParams {
    /// The file has the choices.
    pub written: bool,
}

/// The file was written, or not.
pub struct ChoicesWritten;

impl Command for ChoicesWritten {
    const ID: &'static str = "studio.export_choices_written";
    type Params = ChoicesParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Job],
            ..CommandMeta::new("cmd.studio.export_choices_written")
        }
    }

    fn run(ctx: &mut Ctx, p: ChoicesParams) -> Result<(), CommandError> {
        // The export itself is not touched by this
        if !p.written {
            ctx.write::<StudioState, _>(|s| s.say("studio-export-not-kept"))?;
        }
        Ok(())
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    ins.command::<ExportDialog>()?;
    ins.command::<Choose>()?;
    ins.command::<ChoicesWritten>()
}
