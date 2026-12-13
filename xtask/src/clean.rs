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
    use std::fs;
    use std::path::Path;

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

    /// Runs git in `folder`; the test needs it to work, so a failure ends the test with git's own message.
    fn git(folder: &Path, list: &[&str]) {
        let out = Command::new("git")
            // A fixed identity and no signing or hooks: the test must not depend on the machine's git settings
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(["-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
            .args(list)
            .current_dir(folder)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {list:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// Writes a file and the folders above it.
    fn write(root: &Path, path: &str) {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "x").unwrap();
    }

    #[test]
    fn cleaning_removes_generated_files_and_keeps_the_parity_pictures_worktrees_and_own_work() {
        // Scenario: a checkout with build output, parity pictures, an agent worktree with unfinished work and a new file
        let root = std::env::temp_dir().join(format!("sx-clean-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        git(&root, &["init", "-q"]);
        fs::write(
            root.join(".gitignore"),
            "target/\n.DS_Store\n*.actual.png\n.claude/worktrees/\n",
        )
        .unwrap();
        git(&root, &["add", ".gitignore"]);
        git(&root, &["commit", "-q", "-m", "start"]);
        git(
            &root,
            &[
                "worktree",
                "add",
                "-q",
                ".claude/worktrees/agent-1",
                "-b",
                "agent-1",
            ],
        );
        let removed = [
            "target/debug/app",
            "target/e2e/results.json",
            "sub/target/out.o",
            "sub/s.actual.png",
            ".DS_Store",
            ".claude/worktrees/.DS_Store",
        ];
        let kept = [
            "target/parity/rust/s-set-01.dark.png",
            ".claude/worktrees/agent-1/unfinished.rs",
            // A folder whose git link is gone is still somebody's work
            ".claude/worktrees/agent-2/unfinished.rs",
            "docs/new.md",
        ];
        // Every file exists before the run
        for path in removed.iter().chain(&kept) {
            write(&root, path);
        }
        let clean = |option: &str| {
            Command::new("bash")
                .arg(script_path())
                .arg(option)
                .current_dir(&root)
                .output()
                .unwrap()
        };

        // 1. The dry run succeeds, names the build output and deletes nothing
        let dry = clean("--dry-run");
        let listed = String::from_utf8_lossy(&dry.stdout).into_owned();
        assert!(dry.status.success(), "dry run failed: {listed}");
        assert!(listed.contains("target/debug"), "{listed}");
        assert!(removed.iter().all(|p| root.join(p).exists()));

        // 2. The real run deletes the generated files and nothing else
        let real = clean("--yes");
        assert!(real.status.success(), "{}", String::from_utf8_lossy(&real.stderr));
        let left: Vec<_> = removed.iter().filter(|p| root.join(p).exists()).collect();
        let lost: Vec<_> = kept.iter().filter(|p| !root.join(p).exists()).collect();
        assert_eq!((left, lost), (vec![], vec![]), "(left behind, wrongly deleted)");

        // 3. A second run has nothing left to do and says so
        let again = clean("--yes");
        assert_eq!(String::from_utf8_lossy(&again.stdout).trim(), "Nothing to clean.");
        let _ = fs::remove_dir_all(&root);
    }

    /// A folder that refuses to be emptied stands in for one another program keeps writing to.
    #[cfg(unix)]
    #[test]
    fn a_path_that_cannot_be_deleted_is_reported_and_the_others_still_go() {
        use std::os::unix::fs::PermissionsExt;
        // Scenario: a/target holds a read-only folder, z/target is normal and bigger paths come in any order
        let root = std::env::temp_dir().join(format!("sx-clean-stuck-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        git(&root, &["init", "-q"]);
        fs::write(root.join(".gitignore"), "target/\n").unwrap();
        write(&root, "a/target/locked/file");
        write(&root, "z/target/file");
        let locked = root.join("a/target/locked");
        let mode = |bits| fs::set_permissions(&locked, fs::Permissions::from_mode(bits)).unwrap();
        mode(0o555);
        let out = Command::new("bash")
            .arg(script_path())
            .arg("--yes")
            .current_dir(&root)
            .output()
            .unwrap();
        // The stuck folder is an error the caller sees, and the second folder is gone
        let left = (
            root.join("a/target/locked/file").exists(),
            root.join("z/target").exists(),
        );
        mode(0o755);
        let _ = fs::remove_dir_all(&root);
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!((out.status.code(), left), (Some(1), (true, false)), "{said}");
        assert!(said.contains("1 path(s) could not be removed"), "{said}");
    }

    #[test]
    fn the_script_exists_next_to_the_xtask_crate() {
        // Criterion: the path is resolved from the crate, not from the caller's working directory.
        assert!(script_path().is_file(), "missing {}", script_path().display());
    }
}
