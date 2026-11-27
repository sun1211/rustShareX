//! Start-up options and the personal folder (architect §9.1 steps 2 and 4).
//!
//! Original: `Program` + `CLIManager` + `Helpers.GetPersonalFolder`. Ported from: `$TS apps/desktop/src/main/startup.ts`.

use std::path::{Path, PathBuf};
use sx_cli_args::{CliCommand, StartupOptions, parse_command_line, read_startup_options};

/// What the command line asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Startup {
    /// The raw arguments (forwarded to the first instance when this one is a second one).
    pub args: Vec<String>,
    /// Parsed commands.
    pub commands: Vec<CliCommand>,
    /// `-silent`, `-multi`, `-portable`, `-sandbox`, `-NoHotkeys`, `-AutoClose`.
    pub options: StartupOptions,
}

/// Reads the command line (without the program name).
pub fn parse(args: &[String]) -> Startup {
    let parsed = parse_command_line(args);
    Startup {
        args: args.to_vec(),
        options: read_startup_options(&parsed.commands),
        commands: parsed.commands,
    }
}

/// The personal folder: `SHAREX_PERSONAL_FOLDER`, else `<exe dir>/ShareX` for `-portable`, else `<documents>/ShareX`.
///
/// `-sandbox` returns a folder inside `scratch`, so nothing reaches the real one.
pub fn personal_folder(
    options: &StartupOptions,
    env_override: Option<&str>,
    documents: &Path,
    exe_dir: &Path,
    scratch: &Path,
) -> PathBuf {
    // The sandbox never touches a real folder, whatever else is set
    if options.sandbox {
        return scratch.to_path_buf();
    }
    // A non-empty override wins over the defaults
    if let Some(folder) = env_override.filter(|v| !v.is_empty()) {
        return PathBuf::from(folder);
    }
    // Portable mode keeps everything next to the program
    if options.portable {
        return exe_dir.join("ShareX");
    }
    documents.join("ShareX")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder per mode from fixed inputs.
    fn folder(args: &[&str], env: Option<&str>) -> PathBuf {
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        personal_folder(
            &parse(&args).options,
            env,
            Path::new("/docs"),
            Path::new("/app"),
            Path::new("/tmp/sandbox"),
        )
    }

    #[test]
    fn flags_are_read_in_both_spellings() {
        // Short and long names are the same flag
        let s = parse(&["-s".to_owned(), "-multi".to_owned()]);
        assert!(s.options.silent && s.options.multi);
        assert!(!s.options.sandbox && !s.options.portable);
    }

    #[test]
    fn default_folder_is_documents() {
        assert_eq!(folder(&[], None), PathBuf::from("/docs/ShareX"));
    }

    #[test]
    fn portable_uses_the_program_folder() {
        assert_eq!(folder(&["-portable"], None), PathBuf::from("/app/ShareX"));
    }

    #[test]
    fn override_beats_portable_but_not_sandbox() {
        assert_eq!(folder(&["-p"], Some("/x")), PathBuf::from("/x"));
        assert_eq!(folder(&["-sandbox"], Some("/x")), PathBuf::from("/tmp/sandbox"));
    }

    #[test]
    fn empty_override_is_ignored() {
        assert_eq!(folder(&[], Some("")), PathBuf::from("/docs/ShareX"));
    }
}
