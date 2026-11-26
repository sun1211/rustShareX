//! The commands of the auto capture feature (architect §7.1). `run` holds the loop, `options` the window's settings.

use serde::{Deserialize, Serialize};
use sx_contracts::origin::Origin;
use sx_kernel::{CommandMeta, InstallError, Installer};

pub mod options;
pub mod run;

/// Origins of a timer-driven command: only the scheduler.
pub const TIMER_ONLY: &[Origin] = &[Origin::Timer];
/// Origins of a completion command: only the job that ends.
pub const JOB_ONLY: &[Origin] = &[Origin::Job];

/// Metadata of a command any origin but events may run.
pub fn meta(label: &'static str) -> CommandMeta {
    CommandMeta::new(label)
}

/// Metadata of a command only the scheduler sends.
pub fn meta_timer(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: TIMER_ONLY,
        ..CommandMeta::new(label)
    }
}

/// Metadata of a command only a finished job sends.
pub fn meta_job(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: JOB_ONLY,
        ..CommandMeta::new(label)
    }
}

/// For commands without parameters; an empty object keeps the JSON shape `{}` callers send.
#[derive(Deserialize, Serialize)]
pub struct NoParams {}

/// Registers every command of the feature.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // The loop: start, stop, the two timers and the shot answer.
    ins.command::<run::Start>()?;
    ins.command::<run::Stop>()?;
    ins.command::<run::Tick>()?;
    ins.command::<run::Beat>()?;
    ins.command::<run::ShotDone>()?;
    // The window's settings and the open request.
    ins.command::<options::Configure>()?;
    ins.command::<options::SetRegion>()?;
    ins.command::<options::OpenWindow>()?;
    Ok(())
}
