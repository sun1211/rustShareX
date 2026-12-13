//! Rules and the run functions of the `actions` feature, over the fake file system and process runner.
//! Ported from: `$TS packages/core/src/services/actions-service.test.ts`, `apps/desktop/src/main/default-actions.test.ts`
//! and `program-confirm.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use sx_contracts::os::Os;
use sx_feature_actions::model::ExternalProgram;
use sx_feature_actions::rules::{add_default_actions, clean_input, confirm_text, resolve_program};
use sx_feature_actions::run::{RunEnv, RunOutcome, SkipReason, run_all, run_program};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::{FakeProcessRunner, MemoryFileSystem, ProcessRule};
use sx_platform::fs::{DirEntry, FileStat, FileSystem};

/// A file system whose deletes are refused.
struct NoDelete(MemoryFileSystem);

impl FileSystem for NoDelete {
    fn read(&self, path: &Path) -> PlatformResult<Vec<u8>> {
        self.0.read(path)
    }
    fn write_atomic(&self, path: &Path, bytes: &[u8], keep_backup: bool) -> PlatformResult<()> {
        self.0.write_atomic(path, bytes, keep_backup)
    }
    fn write_if_absent(&self, path: &Path, bytes: &[u8]) -> PlatformResult<bool> {
        self.0.write_if_absent(path, bytes)
    }
    fn append(&self, path: &Path, bytes: &[u8]) -> PlatformResult<()> {
        self.0.append(path, bytes)
    }
    fn copy(&self, from: &Path, to: &Path) -> PlatformResult<()> {
        self.0.copy(from, to)
    }
    fn list(&self, path: &Path) -> PlatformResult<Vec<DirEntry>> {
        self.0.list(path)
    }
    fn stat(&self, path: &Path) -> PlatformResult<FileStat> {
        self.0.stat(path)
    }
    fn rename(&self, from: &Path, to: &Path) -> PlatformResult<()> {
        self.0.rename(from, to)
    }
    fn delete(&self, _path: &Path) -> PlatformResult<()> {
        // A locked file.
        Err(PlatformError::Io("locked".into()))
    }
    fn trash(&self, path: &Path) -> PlatformResult<()> {
        self.0.trash(path)
    }
    fn create_dir_all(&self, path: &Path) -> PlatformResult<()> {
        self.0.create_dir_all(path)
    }
    fn free_space(&self, path: &Path) -> PlatformResult<u64> {
        self.0.free_space(path)
    }
}

/// Files and a runner that writes its output through the same files.
struct Rig {
    mem: MemoryFileSystem,
    runner: FakeProcessRunner,
}

fn rig() -> Rig {
    let mem = MemoryFileSystem::default();
    let runner = FakeProcessRunner::with_fs(mem.clone());
    // The program exists and, as a converter, writes its output file.
    mem.write_atomic(Path::new("/bin/tool"), b"x", false).unwrap();
    runner.rule(ProcessRule {
        program: Some("tool".into()),
        writes_last_arg: Some(b"OUT".to_vec()),
        ..ProcessRule::default()
    });
    Rig { mem, runner }
}

impl Rig {
    fn env<'a>(&'a self, fs: &'a dyn FileSystem, expand: &'a dyn Fn(&str) -> String) -> RunEnv<'a> {
        RunEnv {
            fs,
            process: &self.runner,
            expand,
        }
    }
    fn file(&self, path: &str) {
        self.mem.write_atomic(Path::new(path), b"IN", false).unwrap();
    }
    fn exists(&self, path: &str) -> bool {
        self.mem.stat(Path::new(path)).is_ok()
    }
    fn run(&self, program: &ExternalProgram, input: &str) -> RunOutcome {
        let expand = |s: &str| s.replace("%tools%", "/bin");
        run_program(&self.env(&self.mem, &expand), program, input)
    }
}

fn tool(args: &str) -> ExternalProgram {
    ExternalProgram {
        is_active: true,
        name: "Tool".into(),
        path: Some("/bin/tool".into()),
        args: args.into(),
        ..ExternalProgram::default()
    }
}

fn argv(r: &Rig) -> Vec<String> {
    r.runner.spawned().last().unwrap().args.clone()
}

/// Covers: [F-PIPE-04]
#[test]
fn spaces_stay_in_one_argument_and_quotes_are_stripped() {
    let r = rig();
    // A quoted input path with a space.
    r.file("/s/a b.png");
    let out = r.run(&tool("\"$input\""), "\"/s/a b.png\"");
    // One argument, no quotes.
    assert!(matches!(out, RunOutcome::Ran(_)));
    assert_eq!(argv(&r), ["/s/a b.png"]);
}

/// Covers: [F-PIPE-04]
#[test]
fn empty_args_pass_just_the_input() {
    let r = rig();
    r.file("/s/a.png");
    r.run(&tool(""), "/s/a.png");
    assert_eq!(argv(&r), ["/s/a.png"]);
}

/// Covers: [F-PIPE-04, F-PIPE-05]
#[test]
fn input_and_output_placeholders_follow_the_template() {
    let r = rig();
    r.file("/s/a b.png");
    let mut p = tool("-i %input -o %output");
    p.output_extension = Some("webp".into());
    let out = r.run(&p, "/s/a b.png");
    assert_eq!(argv(&r), ["-i", "/s/a b.png", "-o", "/s/a b.webp"]);
    // The output file replaces the input in the pipeline.
    let RunOutcome::Ran(run) = out else {
        panic!("{out:?}")
    };
    assert_eq!(run.path, "/s/a b.webp");
    assert_eq!(run.delete_input, None);
}

/// Covers: [F-PIPE-05]
#[test]
fn delete_input_file_deletes_only_for_a_different_output() {
    let r = rig();
    // An output with another extension, and the delete option on.
    r.file("/s/a.png");
    let mut p = tool("$input $output");
    p.output_extension = Some("webp".into());
    p.delete_input_file = true;
    // The input is named for deletion.
    let RunOutcome::Ran(run) = r.run(&p, "/s/a.png") else {
        panic!()
    };
    assert_eq!(run.delete_input.as_deref(), Some("/s/a.png"));
}

/// Covers: [F-PIPE-05]
#[test]
fn an_in_place_conversion_that_only_changes_case_is_not_deleted() {
    let r = rig();
    // The output differs from the input only in case.
    r.file("/s/a.PNG");
    let mut p = tool("$input $output");
    p.output_extension = Some("png".into());
    p.delete_input_file = true;
    // Deleting would remove the result as well, so nothing is named.
    let RunOutcome::Ran(run) = r.run(&p, "/s/a.PNG") else {
        panic!()
    };
    assert_eq!(run.delete_input, None);
}

/// Covers: [F-PIPE-04]
#[test]
fn a_program_without_an_output_extension_gets_no_output_value() {
    let r = rig();
    r.file("/s/a.png");
    let mut p = tool("$input $output");
    p.delete_input_file = true;
    // The run must end normally.
    let RunOutcome::Ran(run) = r.run(&p, "/s/a.png") else {
        panic!()
    };
    // The pipeline keeps the input and nothing is deleted.
    assert_eq!((run.path.as_str(), run.delete_input), ("/s/a.png", None));
}

/// Covers: [F-PIPE-04]
#[test]
fn programs_that_cannot_run_are_skipped() {
    let r = rig();
    r.file("/s/a.png");
    // No path, a missing program and a blank input.
    let mut none = tool("");
    none.path = None;
    assert_eq!(
        r.run(&none, "/s/a.png"),
        RunOutcome::Skipped(SkipReason::NoProgram)
    );
    let mut gone = tool("");
    gone.path = Some("/bin/missing".into());
    assert_eq!(
        r.run(&gone, "/s/a.png"),
        RunOutcome::Skipped(SkipReason::ProgramMissing)
    );
    assert_eq!(r.run(&tool(""), "  "), RunOutcome::Skipped(SkipReason::BadInput));
    // Nothing was started.
    assert!(r.runner.spawned().is_empty());
}

/// Covers: [FS-15-01]
#[test]
fn the_extension_filter_decides_who_runs() {
    let r = rig();
    // A filter without the file's extension skips; a matching one (any case) runs.
    r.file("/s/a.png");
    let mut p = tool("");
    p.extensions = Some("jpg, bmp".into());
    assert_eq!(r.run(&p, "/s/a.png"), RunOutcome::Skipped(SkipReason::Filtered));
    p.extensions = Some("PNG".into());
    assert!(matches!(r.run(&p, "/s/a.png"), RunOutcome::Ran(_)));
}

/// Covers: [F-PIPE-04]
#[test]
fn option_looking_input_is_refused() {
    let r = rig();
    // None of these reach the program as an argument.
    for bad in ["-rf", "--version", "\"-x\"", "a\0b", "a\nb"] {
        assert_eq!(
            r.run(&tool(""), bad),
            RunOutcome::Skipped(SkipReason::BadInput),
            "{bad:?}"
        );
    }
    assert!(r.runner.spawned().is_empty());
    assert_eq!(clean_input("\"/s/a.png\" "), Some("/s/a.png".into()));
}

/// Covers: [F-PIPE-04]
#[test]
fn a_program_that_cannot_start_is_a_start_failure() {
    let r = rig();
    r.file("/s/a.png");
    // The file exists but the runner has no rule for it.
    r.mem.write_atomic(Path::new("/bin/other"), b"x", false).unwrap();
    let mut p = tool("");
    p.path = Some("/bin/other".into());
    assert_eq!(r.run(&p, "/s/a.png"), RunOutcome::StartFailed);
}

/// Covers: [F-PIPE-04]
#[test]
fn folder_variables_of_the_program_path_are_expanded() {
    let r = rig();
    // The path starts with a folder variable.
    r.file("/s/a.png");
    let mut p = tool("");
    p.path = Some("%tools%/tool".into());
    // The expanded path is what the runner receives.
    assert!(matches!(r.run(&p, "/s/a.png"), RunOutcome::Ran(_)));
    assert_eq!(r.runner.spawned().last().unwrap().program, "/bin/tool");
}

/// Covers: [F-PIPE-05]
#[test]
fn run_all_chains_active_programs_and_deletes_the_old_input_after_the_switch() {
    let r = rig();
    // A converter that deletes its input, an inactive program and a second converter.
    r.file("/s/a.png");
    let mut first = tool("$input $output");
    first.output_extension = Some("webp".into());
    first.delete_input_file = true;
    let mut off = tool("$input");
    off.is_active = false;
    let mut second = tool("$input $output");
    second.output_extension = Some("avif".into());
    let expand = |s: &str| s.to_owned();
    let all = run_all(&r.env(&r.mem, &expand), &[first, off, second], "/s/a.png");
    // The inactive program did not run; the second saw the first one's output.
    assert_eq!(
        (all.file_path.as_str(), all.changed, all.ran),
        ("/s/a.avif", true, 2)
    );
    // The first input went after the switch; both outputs stay.
    assert!(!r.exists("/s/a.png"));
    assert!(r.exists("/s/a.webp") && r.exists("/s/a.avif"));
    assert_eq!(r.runner.spawned().len(), 2);
}

/// Covers: [F-PIPE-05]
#[test]
fn run_all_continues_after_a_skipped_program() {
    let r = rig();
    // The first program has no path.
    r.file("/s/a.png");
    let mut skipped = tool("");
    skipped.path = None;
    // The second still runs.
    let all = run_all(
        &r.env(&r.mem, &|s: &str| s.to_owned()),
        &[skipped, tool("")],
        "/s/a.png",
    );
    assert_eq!((all.ran, all.changed), (1, false));
}

/// Covers: [F-PIPE-05]
#[test]
fn a_failed_delete_keeps_the_new_file_and_is_counted() {
    let r = rig();
    // The delete option is on, but the disk refuses it.
    r.file("/s/a.png");
    let mut p = tool("$input $output");
    p.output_extension = Some("webp".into());
    p.delete_input_file = true;
    let locked = NoDelete(r.mem.clone());
    let all = run_all(&r.env(&locked, &|s: &str| s.to_owned()), &[p], "/s/a.png");
    // The new file is still the result; the old one stays and is counted.
    assert_eq!((all.file_path.as_str(), all.delete_failures), ("/s/a.webp", 1));
    assert!(r.exists("/s/a.png"));
}

/// Covers: [F-PIPE-05]
#[test]
fn run_all_with_a_bad_start_file_runs_nothing_useful() {
    let r = rig();
    let all = run_all(&r.env(&r.mem, &|s: &str| s.to_owned()), &[tool("")], "-rf");
    assert_eq!((all.ran, all.changed), (0, false));
    assert!(r.runner.spawned().is_empty());
}

/// Covers: [F-T-32]
#[test]
fn defaults_add_only_found_programs_inactive_and_never_touch_existing_names() {
    let mut existing = tool("-x");
    existing.name = "GIMP".into();
    let found = |c: &str| (c == "gimp" || c == "krita").then(|| format!("/usr/bin/{c}"));
    let list = add_default_actions(&[existing], Os::Linux, found);
    // GIMP kept as the user left it; Krita added; Pinta not found.
    let names: Vec<_> = list.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["GIMP", "Krita"]);
    assert_eq!(list[0].args, "-x");
    assert!(!list[1].is_active);
    assert_eq!(list[1].path.as_deref(), Some("/usr/bin/krita"));
    assert_eq!(list[1].args, "\"$input\"");
}

/// Covers: [F-T-32]
/// Ports: R4-13 default-actions#2
#[test]
fn defaults_resolve_absolute_paths_and_search_the_path_in_order() {
    let mem = MemoryFileSystem::default();
    mem.write_atomic(Path::new("/b/gimp"), b"x", false).unwrap();
    mem.write_atomic(Path::new("/c/gimp"), b"x", false).unwrap();
    mem.write_atomic(Path::new("/Apps/G"), b"x", false).unwrap();
    let exists = |p: &Path| mem.stat(p).is_ok();
    let path = [PathBuf::from("/a"), PathBuf::from("/b"), PathBuf::from("/c")];
    // First folder that has it; an absolute candidate is not searched; a missing one is None.
    assert_eq!(resolve_program("gimp", exists, &path).as_deref(), Some("/b/gimp"));
    assert_eq!(
        resolve_program("/Apps/G", exists, &[]).as_deref(),
        Some("/Apps/G")
    );
    assert_eq!(resolve_program("/Apps/H", exists, &path), None);
    assert_eq!(resolve_program("krita", exists, &path), None);
    assert_eq!(resolve_program("C:\\x.exe", exists, &path), None);
}

/// Covers: [F-UI-19]
#[test]
fn the_confirmation_lists_exactly_what_would_run() {
    // Nothing to approve needs no question; a program without a path is shown as such.
    assert_eq!(confirm_text(&[]), None);
    let mut none = tool("");
    none.path = None;
    none.args = String::new();
    // One line per program, in order.
    let text = confirm_text(&[tool("-f $input"), none]).unwrap();
    assert_eq!(
        text,
        "ShareX is about to save an action that runs:\n\n/bin/tool -f $input\n(no program)\n\nAllow it?"
    );
}
