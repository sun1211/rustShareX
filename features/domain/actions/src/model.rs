//! Data that crosses the command boundary: the external program of the Actions list.
//!
//! Original: `ExternalProgram` of `ShareX.HelpersLib` (settings JSON, so member names are PascalCase). Ported from:
//! `$TS packages/core/src/domain/models` (`ExternalProgram`).

use serde::{Deserialize, Serialize};

/// The default `Args` of a program: the quoted input file.
pub const DEFAULT_ARGS: &str = "\"$input\"";

/// One program of the Actions list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct ExternalProgram {
    /// Runs after a capture only when on.
    pub is_active: bool,
    /// Display name.
    pub name: String,
    /// The executable (may use folder variables); `None` until the user picks one.
    pub path: Option<String>,
    /// Argument template; `$input` / `%input` and `$output` / `%output` stand for the files.
    pub args: String,
    /// Extension of the file the program writes next to its input; blank means it works in place.
    pub output_extension: Option<String>,
    /// Only files with one of these extensions are handed over; blank means every file.
    pub extensions: Option<String>,
    /// Run without a window.
    pub hidden_window: bool,
    /// Delete the input once the program produced a different output file.
    pub delete_input_file: bool,
}

impl Default for ExternalProgram {
    fn default() -> Self {
        Self {
            is_active: false,
            name: String::new(),
            path: None,
            args: DEFAULT_ARGS.to_owned(),
            output_extension: None,
            extensions: None,
            hidden_window: false,
            delete_input_file: false,
        }
    }
}
