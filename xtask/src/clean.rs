//! `cargo xtask clean [--dry-run] [--yes] [--keep-assets]`: removes every generated file of the checkout, of each agent
//! worktree in `.claude/worktrees`, and the test leftovers in the system temp folder.
//!
//! Original: none. Ported from: nothing; a thin wrapper over `scripts/clean.sh`, which owns the safety rules (it only
//! deletes paths `.gitignore` matches, never a tracked file, keeps the worktrees' own work, removes only this project's
//! temp folders that nothing changed for an hour, and asks before deleting). `cargo clean` itself cannot be overridden
//! by an alias, and it only removes `target/`.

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

    /// Runs the script in `root` with one option and `tmp` as the system temp folder. A test must never let the script
    /// scan the real temp folder: it would list (and with `--yes` delete) the machine's own leftovers.
    fn run_clean(root: &Path, tmp: &Path, option: &str) -> std::process::Output {
        fs::create_dir_all(tmp).unwrap();
        Command::new("bash")
            .arg(script_path())
            .arg(option)
            .env("TMPDIR", tmp)
            .current_dir(root)
            .output()
            .unwrap()
    }

    /// Sets the modification time of `path` (a file or a folder) to the year 2000: "left behind long ago".
    fn age(path: &Path) {
        let status = Command::new("touch")
            .args(["-t", "200001010000"])
            .arg(path)
            .status()
            .unwrap();
        assert!(status.success(), "touch {}", path.display());
    }

    #[test]
    fn cleaning_removes_generated_files_and_keeps_the_parity_pictures_worktrees_and_own_work() {
        // Scenario: a checkout with build output, parity pictures, an agent worktree with unfinished work and a new file
        let root = std::env::temp_dir().join(format!("sx-clean-{}", std::process::id()));
        // The script's own temp folder is a sibling, so the real one is never scanned
        let tmp = std::env::temp_dir().join(format!("sx-clean-{}-tmp", std::process::id()));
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
            // The build output and Finder files inside a real worktree are generated too
            ".claude/worktrees/agent-1/target/debug/app",
            ".claude/worktrees/agent-1/.DS_Store",
        ];
        let kept = [
            "target/parity/rust/s-set-01.dark.png",
            ".claude/worktrees/agent-1/unfinished.rs",
            // A worktree keeps its own layout pictures, like the main checkout
            ".claude/worktrees/agent-1/target/parity/rust/p.png",
            // A folder whose git link is gone is still somebody's work: git would resolve it to this checkout, so even
            // its `target/` must stay untouched
            ".claude/worktrees/agent-2/unfinished.rs",
            ".claude/worktrees/agent-2/target/debug/x",
            "docs/new.md",
        ];
        // Every file exists before the run
        for path in removed.iter().chain(&kept) {
            write(&root, path);
        }
        let clean = |option: &str| run_clean(&root, &tmp, option);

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
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn a_worktrees_folder_that_lost_its_git_link_is_left_alone_and_is_not_an_error() {
        // Scenario: the only folder in .claude/worktrees is no git worktree (its link is gone). git run inside it
        // resolves to this checkout and names the folder above it ("../"): that must never reach `rm`.
        let base = std::env::temp_dir().join(format!("sx-clean-unlinked-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (root, tmp) = (base.join("repo"), base.join("tmp"));
        fs::create_dir_all(&root).unwrap();
        git(&root, &["init", "-q"]);
        fs::write(root.join(".gitignore"), "target/\n.claude/worktrees/\n").unwrap();
        let work = [
            ".claude/worktrees/agent-2/unfinished.rs",
            ".claude/worktrees/agent-2/target/debug/x",
        ];
        // Every file exists before the run
        for path in &work {
            write(&root, path);
        }

        // The run ends well, says there is nothing to do, and every file is still there
        let out = run_clean(&root, &tmp, "--yes");
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        let lost: Vec<_> = work.iter().filter(|p| !root.join(p).exists()).collect();
        assert!(out.status.success(), "exit {:?}: {said}", out.status.code());
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "Nothing to clean.");
        assert_eq!(lost, Vec::<&&str>::new(), "wrongly deleted");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn old_test_leftovers_in_the_temp_folder_are_removed_and_fresh_or_foreign_ones_stay() {
        // Scenario: the tests of this project leave `sharex-*`, `xtask-*` and `sx-*` folders in the system temp folder
        let base = std::env::temp_dir().join(format!("sx-clean-temp-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (root, tmp) = (base.join("repo"), base.join("tmp"));
        fs::create_dir_all(&root).unwrap();
        git(&root, &["init", "-q"]);
        fs::create_dir_all(&tmp).unwrap();
        // Old leftovers of this project: folders of every prefix, and a loose file
        let old = [
            "sharex-e2e-1-0/state.json",
            "xtask-ids-9/a/b.txt",
            "sx-lp-ok-3/file",
            "sxcu-1/file",
            "parity-kinds-1/file",
            "sharex-loose.json",
        ];
        // Something that must stay: a fresh folder (a running test), a folder with one fresh file inside (a test that
        // is still writing), and folders of other programs, old as they are
        let kept = [
            "sharex-e2e-2-0/fresh.json",
            "sharex-e2e-3-0/live.log",
            "com.apple.foo/file",
            "dbg-idle-1/file",
        ];
        // Every file exists before the run
        for path in old.iter().chain(&kept) {
            write(&tmp, path);
        }
        // Age the files that are "left behind long ago"; the fresh files keep today's time
        for path in old.iter().chain(&["com.apple.foo/file", "dbg-idle-1/file"]) {
            age(&tmp.join(path));
        }
        // Age the folders too, deepest first (writing a file moved their time); `sharex-e2e-3-0` is old itself but holds
        // a fresh file, so only the newest time inside it decides
        for folder in [
            "xtask-ids-9/a",
            "xtask-ids-9",
            "sharex-e2e-1-0",
            "sx-lp-ok-3",
            "sxcu-1",
            "parity-kinds-1",
            "sharex-e2e-3-0",
            "com.apple.foo",
            "dbg-idle-1",
        ] {
            age(&tmp.join(folder));
        }
        let exists = |path: &&str| tmp.join(path.split('/').next().unwrap()).exists();

        // 1. The dry run reports the old leftovers per prefix (two `sharex-` ones: the folder and the loose file), counts
        // the two fresh `sharex-` ones it keeps, and deletes nothing
        let dry = run_clean(&root, &tmp, "--dry-run");
        let listed = String::from_utf8_lossy(&dry.stdout).into_owned();
        assert!(dry.status.success(), "dry run failed: {listed}");
        assert!(listed.contains("sharex-* (2 old folders or files)"), "{listed}");
        assert!(listed.contains("6 paths"), "{listed}");
        assert!(listed.contains("kept 2 temp folder(s)"), "{listed}");
        assert!(old.iter().all(&exists), "dry run deleted something");

        // 2. The real run deletes the old leftovers and nothing else
        let real = run_clean(&root, &tmp, "--yes");
        assert!(real.status.success(), "{}", String::from_utf8_lossy(&real.stderr));
        let left: Vec<_> = old.iter().filter(|p| exists(p)).collect();
        let lost: Vec<_> = kept.iter().filter(|p| !tmp.join(p).exists()).collect();
        assert_eq!((left, lost), (vec![], vec![]), "(left behind, wrongly deleted)");

        // 3. A second run finds nothing old left: the kept ones are fresh or foreign
        let again = run_clean(&root, &tmp, "--yes");
        assert_eq!(String::from_utf8_lossy(&again.stdout).trim(), "Nothing to clean.");
        let _ = fs::remove_dir_all(&base);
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
        // The temp folder is a sibling of the checkout, so the real one is never scanned
        let tmp = root.with_file_name(format!("sx-clean-stuck-{}-tmp", std::process::id()));
        let out = run_clean(&root, &tmp, "--yes");
        let _ = fs::remove_dir_all(&tmp);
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
