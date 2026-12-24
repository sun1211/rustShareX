//! Runs a program to its end and looks at the user's Cancel meanwhile.
//!
//! Original: none (deviation X19, plan v8 U-37 and U-42).

use crate::export::ExportError;
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::cancel::Cancel;
use sx_platform::error::PlatformError;
use sx_platform::process::{ProcessOutput, ProcessRunner, SpawnRequest};

/// How long the program may be silent before the user's Cancel is looked at.
const PATIENCE: Duration = Duration::from_millis(100);

/// Runs `request`; answers what it said.
///
/// # Errors
/// [`ExportError::Cancelled`], and [`ExportError::Encoder`] with its last line when it did not end well.
pub(crate) fn run_tool(
    runner: &Arc<dyn ProcessRunner>,
    request: SpawnRequest,
    cancel: &dyn Cancel,
) -> Result<ProcessOutput, ExportError> {
    let mut process = runner.spawn(request)?;
    // Until it has said everything
    loop {
        // The caller removes what is unfinished
        if cancel.is_cancelled() {
            process.kill_tree()?;
            return Err(ExportError::Cancelled);
        }
        // Its words are read again at the end
        match process.next_line(PATIENCE) {
            Ok(Some(_)) | Err(PlatformError::TimedOut) => {}
            Ok(None) => break,
            // The pipe itself broke
            Err(error) => return Err(error.into()),
        }
    }
    let ended = process.wait()?;
    // Anything but a clean end is a failure
    if ended.code == Some(0) {
        Ok(ended)
    } else {
        let said = String::from_utf8_lossy(&ended.stderr);
        Err(ExportError::Encoder(
            said.lines().last().unwrap_or_default().to_owned(),
        ))
    }
}
