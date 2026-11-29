//! `cargo xtask clean [--dry-run] [--yes] [--keep-assets]`: removes every generated file of the checkout.
//!
//! Original: none. Ported from: nothing; a thin wrapper over `scripts/clean.sh`, which owns the safety rules (it only
//! deletes paths `.gitignore` matches, never a tracked file, and asks before deleting). `cargo clean` itself cannot be
//! overridden by an alias, and it only removes `target/`.

use std::path::PathBuf;
use std::process::Command;

/// The script that owns the deletion rules, relative to the repository root.
const SCRIPT: &str = "scripts/clean.sh";

/// Where the script lives: resolved from this crate, so the command works from any folder of the checkout.
fn script_path() -> PathBuf {
    // `xtask/` sits directly under the repository root.
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(SCRIPT)
}

/// Runs the clean script with `args`; every option is validated by the script itself.
pub fn run(args: &[String]) -> Result<(), String> {
    // The script is bash: on Windows this needs Git Bash on the PATH, and a missing `bash` is reported as such.
    let status = Command::new("bash")
        .arg(script_path())
        .args(args)
        .status()
        .map_err(|error| format!("cannot start bash for {SCRIPT}: {error}"))?;
    // A refused option, an aborted prompt or a failed delete all end as a non-zero exit code.
    if status.success() {
        Ok(())
    } else {
        Err(format!("{SCRIPT} failed ({status})"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds an argument list from literals.
    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|a| (*a).to_owned()).collect()
    }

    #[test]
    fn help_reaches_the_script_and_succeeds_without_deleting_anything() {
        // Criterion: `--help` is forwarded to scripts/clean.sh, which prints its usage and exits 0.
        assert_eq!(run(&args(&["--help"])), Ok(()));
    }

    #[test]
    fn an_unknown_option_is_refused_by_the_script() {
        // Criterion: a typo never reaches the deletion step; the script's exit code 2 becomes an error.
        let error = run(&args(&["--bogus"])).unwrap_err();
        assert!(
            error.contains("clean.sh"),
            "error should name the script: {error}"
        );
    }

    #[test]
    fn the_script_exists_next_to_the_xtask_crate() {
        // Criterion: the path is resolved from the crate, not from the caller's working directory.
        assert!(script_path().is_file(), "missing {}", script_path().display());
    }
}
