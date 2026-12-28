//! Commands of the `actions` feature on the test kernel with the fake platform.
//! Ported from: `$TS packages/core/src/services/actions-service.test.ts` (run, run-all), `default-actions.test.ts`
//! (defaults) and `program-confirm.test.ts` (confirmation).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use sx_contracts::origin::Origin;
use sx_contracts::os::Os;
use sx_feature_actions::{Actions, ActionsState};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{CommandError, KernelBuilder};
use sx_platform::fake::{FakeProcessRunner, MemoryFileSystem, ProcessRule};

struct Rig {
    k: TestKernel,
    mem: MemoryFileSystem,
    runner: FakeProcessRunner,
}

fn rig() -> Rig {
    // One file system shared by the platform and the runner, so an output written by the program is visible.
    let mem = MemoryFileSystem::default();
    let runner = FakeProcessRunner::with_fs(mem.clone());
    let mut p = fake_platform();
    p.fs = std::sync::Arc::new(mem.clone());
    p.process = std::sync::Arc::new(runner.clone());
    mem.write_atomic_for_test("/bin/tool");
    runner.rule(ProcessRule {
        program: Some("tool".into()),
        writes_last_arg: Some(b"OUT".to_vec()),
        ..ProcessRule::default()
    });
    let actions = Actions::new(&p, Os::Linux, vec![PathBuf::from("/usr/bin")]);
    let k = TestKernel::with(KernelBuilder::new().add(TipProbe).add(actions))
        .platform(p)
        .start()
        .unwrap();
    Rig { k, mem, runner }
}

/// The text of the last tip a run asked for; the program's start clears it.
#[derive(Clone, Default, serde::Serialize)]
struct Said(Option<String>);

/// Stands in for the notifications feature.
struct TipProbe;

/// `notifications.show_tip` of the probe.
struct ShowTip;

impl sx_kernel::Command for ShowTip {
    const ID: &'static str = "notifications.show_tip";
    type Params = Value;
    type Output = ();

    fn metadata() -> sx_kernel::CommandMeta {
        sx_kernel::CommandMeta::new("cmd.probe.tip")
    }

    fn run(ctx: &mut sx_kernel::Ctx, p: Value) -> Result<(), CommandError> {
        ctx.write::<Said, _>(|s| s.0 = p["text"].as_str().map(str::to_owned))
    }
}

impl sx_kernel::Feature for TipProbe {
    fn id(&self) -> &'static str {
        "tip-probe"
    }
    fn kind(&self) -> sx_kernel::FeatureKind {
        sx_kernel::FeatureKind::Core
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut sx_kernel::Installer) -> Result<(), sx_kernel::InstallError> {
        ins.slice(true, Said::default())?;
        ins.command::<ShowTip>()
    }
}

/// Test helper to create files through the trait.
trait Seed {
    fn write_atomic_for_test(&self, path: &str);
}

impl Seed for MemoryFileSystem {
    fn write_atomic_for_test(&self, path: &str) {
        use sx_platform::fs::FileSystem;
        self.write_atomic(Path::new(path), b"x", false).unwrap();
    }
}

impl Rig {
    fn ui(&mut self, id: &str, params: Value) -> Result<Value, CommandError> {
        let out = self.k.dispatch_as(Origin::Ui, id, params)?.output;
        self.k.settle().unwrap();
        Ok(out)
    }

    fn state(&self) -> ActionsState {
        self.k.view().get::<ActionsState>().unwrap().clone()
    }

    fn exists(&self, path: &str) -> bool {
        use sx_platform::fs::FileSystem;
        self.mem.stat(Path::new(path)).is_ok()
    }
}

fn program(args: &str, ext: Option<&str>, delete: bool) -> Value {
    json!({ "IsActive": true, "Name": "Tool", "Path": "/bin/tool", "Args": args,
            "OutputExtension": ext, "DeleteInputFile": delete })
}

/// Covers: [F-PIPE-05]
#[test]
fn run_converts_a_file_and_records_the_new_path() {
    let mut r = rig();
    r.mem.write_atomic_for_test("/s/a.png");
    let out = r
        .ui(
            "actions.run",
            json!({ "program": program("$input $output", Some("webp"), true), "input": "/s/a.png" }),
        )
        .unwrap();
    assert_eq!(out["run"], 1);
    let s = r.state();
    // Completed: a different file, the input is gone.
    assert_eq!(s.last_outcome.as_deref(), Some("ran"));
    assert_eq!(
        (s.last_path.as_deref(), s.last_changed),
        (Some("/s/a.webp"), true)
    );
    assert!(!r.exists("/s/a.png") && r.exists("/s/a.webp"));
    assert_eq!(r.runner.spawned().len(), 1);
}

/// Covers: [F-PIPE-04]
#[test]
fn run_of_a_filtered_or_option_looking_input_starts_nothing() {
    let mut r = rig();
    // A filter that excludes the file.
    r.mem.write_atomic_for_test("/s/a.png");
    let mut filtered = program("", None, false);
    filtered["Extensions"] = json!("jpg");
    r.ui("actions.run", json!({ "program": filtered, "input": "/s/a.png" }))
        .unwrap();
    assert_eq!(r.state().last_outcome.as_deref(), Some("skipped_filtered"));
    // An option-looking input.
    r.ui(
        "actions.run",
        json!({ "program": program("", None, false), "input": "--version" }),
    )
    .unwrap();
    let s = r.state();
    assert_eq!(
        (s.last_outcome.as_deref(), s.last_path, s.last_changed),
        (Some("skipped_bad_input"), None, false)
    );
    assert!(r.runner.spawned().is_empty());
}

/// Covers: [F-PIPE-05]
#[test]
fn run_all_runs_the_active_programs_of_the_list() {
    let mut r = rig();
    r.mem.write_atomic_for_test("/s/a.png");
    let mut off = program("", None, false);
    off["IsActive"] = json!(false);
    r.ui(
        "actions.run_all",
        json!({ "programs": [off, program("$input $output", Some("webp"), false)], "path": "/s/a.png" }),
    )
    .unwrap();
    let s = r.state();
    assert_eq!(
        (s.last_ran, s.last_path.as_deref(), s.last_changed),
        (1, Some("/s/a.webp"), true)
    );
    // A list with nothing to run says so.
    r.ui("actions.run_all", json!({ "programs": [], "path": "/s/a.png" }))
        .unwrap();
    assert_eq!(r.state().last_outcome.as_deref(), Some("skipped_none"));
    assert_eq!(r.state().runs, 2);
}

/// Covers: [F-T-32]
/// Ports: R4-13 default-actions#1
#[test]
fn defaults_look_in_the_search_path_and_keep_existing_entries() {
    let mut r = rig();
    // Pinta is installed in the search path; the user already has an entry of their own.
    r.mem.write_atomic_for_test("/usr/bin/pinta");
    let existing = json!([{ "Name": "Mine", "Path": "/x", "Args": "-y" }]);
    r.ui("actions.defaults", json!({ "existing": existing })).unwrap();
    // Their entry stays first and Pinta is appended with its resolved path.
    let s = r.state();
    assert_eq!(s.defaults_added, 1);
    let names: Vec<_> = s.defaults.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Mine", "Pinta"]);
    assert_eq!(s.defaults[1].path.as_deref(), Some("/usr/bin/pinta"));
}

/// Covers: [F-UI-19]
#[test]
fn confirmation_waits_for_the_answer_with_the_right_token() {
    let mut r = rig();
    // Nothing to approve is approved at once.
    let out = r
        .ui("actions.confirm_request", json!({ "programs": [] }))
        .unwrap();
    assert_eq!(out["needed"], false);
    assert_eq!(r.state().last_answer, Some(true));
    // A program needs the user.
    let out = r
        .ui(
            "actions.confirm_request",
            json!({ "programs": [program("$input", None, false)] }),
        )
        .unwrap();
    let token = out["token"].as_u64().unwrap();
    assert!(r.state().confirm_pending);
    // A wrong token is refused and the question stays open.
    let wrong = r.ui(
        "actions.confirm_answer",
        json!({ "token": token + 1, "allow": true }),
    );
    assert!(matches!(wrong, Err(CommandError::InvalidParams(_))));
    assert!(r.state().confirm_pending);
    r.ui(
        "actions.confirm_answer",
        json!({ "token": token, "allow": false }),
    )
    .unwrap();
    let s = r.state();
    assert_eq!((s.confirm_pending, s.last_answer), (false, Some(false)));
    // An answer counts once.
    assert!(
        r.ui("actions.confirm_answer", json!({ "token": token, "allow": true }))
            .is_err()
    );
}

/// Covers: [F-UI-19]
#[test]
fn only_the_ui_and_control_can_answer_and_only_jobs_can_complete() {
    let mut r = rig();
    // Origins that must not answer.
    for origin in [
        Origin::Cli,
        Origin::Launch,
        Origin::NativeMessage,
        Origin::Job,
        Origin::Event,
    ] {
        let answer = r.k.dispatch_as(
            origin,
            "actions.confirm_answer",
            json!({ "token": 1, "allow": true }),
        );
        assert!(matches!(answer, Err(CommandError::Forbidden(_))), "{origin:?}");
    }
    // A completion from the UI would let a caller forge a result.
    let forged = r.k.dispatch_as(
        Origin::Ui,
        "actions.finished",
        json!({
        "run": 1, "outcome": "ran", "path": "/x", "changed": true, "ran": 1, "deleteFailures": 0 }),
    );
    assert!(matches!(forged, Err(CommandError::Forbidden(_))));
    assert_eq!(r.state().last_path, None);
}

/// Covers: [F-TASK-20] owner review 2026-12-28 #14: a program the user runs from the menu of an item says why it did nothing; one that
/// ran does not
#[test]
fn a_program_that_cannot_run_tells_the_user_why() {
    let mut r = rig();
    r.mem.write_atomic_for_test("/s/a.png");
    let mut missing = program("%input", None, false);
    missing["Path"] = json!("/bin/gone");
    let mut filtered = program("%input", None, false);
    filtered["Extensions"] = json!("txt");
    // (the program, what the user reads); the one that works comes first, nothing was said before it
    for (program, told) in [
        (program("%input", None, false), None),
        (
            missing,
            Some("The program of this action was not found. Check it in Task settings."),
        ),
        (
            filtered,
            Some("This action is not set up for files of this type."),
        ),
    ] {
        r.k.dispatch_as(
            Origin::Ui,
            "actions.run",
            json!({ "program": program, "input": "/s/a.png" }),
        )
        .unwrap();
        r.k.settle().unwrap();
        // The text of the toast, when one was asked for
        let said = r.k.view().get::<Said>().unwrap().0.clone();
        assert_eq!(said.as_deref(), told, "{program}");
    }
}
