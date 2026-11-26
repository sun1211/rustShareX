//! Command-line grammar of the original: `CLIManager.ParseCommands`, `ShareXCLIManager.UseCommandLineArgs` and the
//! startup flag readers, turned into [`AppIntent`]s.
//!
//! Ported from `$TS packages/core/src/features/cli/`. Pure: file existence, path resolution and URL validation come
//! in through [`IntentEnv`].
#![forbid(unsafe_code)]

mod intents;
mod parse;

pub use intents::{
    AppIntent, IntentEnv, IntentResult, SecondInstance, SkipReason, SkippedCommand, StartupOptions,
    build_intents, describe_second_instance, read_startup_options,
};
pub use parse::{
    CliCommand, ParsedCommandLine, has_command, is_command_named, parse_command_line, split_command_line,
};
