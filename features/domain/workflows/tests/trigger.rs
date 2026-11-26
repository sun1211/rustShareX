//! `workflows.trigger` and `workflows.trigger_by_description` on the test kernel with a stand-in `jobs.run`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde::Serialize;
use serde_json::{Value, json};
use sx_config::platform::Platform;
use sx_contracts::origin::Origin;
use sx_feature_workflows::Workflows;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
};

/// The runs the stand-in saw.
#[derive(Clone, Default, Serialize)]
struct Runs(Vec<Value>);

/// Stands in for `jobs.run`, which lives in another feature.
struct RunJob;

impl Command for RunJob {
    const ID: &'static str = "jobs.run";
    type Params = Value;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.jobs.run")
    }

    fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
        ctx.write::<Runs, _>(|r| r.0.push(p))?;
        Ok(())
    }
}

struct Stub;

impl Feature for Stub {
    fn id(&self) -> &'static str {
        "stub-jobs"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(true, Runs::default())?;
        ins.command::<RunJob>()
    }
}

fn rig() -> TestKernel {
    let mut k = TestKernel::with(
        KernelBuilder::new()
            .add(Workflows::new(Platform::Windows))
            .add(Stub),
    )
    .platform(fake_platform())
    .start()
    .unwrap();
    k.dispatch_as(Origin::Ui, "workflows.reset_defaults", json!(null))
        .unwrap();
    // The hotkeys follow-up has no owner in this rig.
    let _ = k.settle();
    k
}

fn runs(k: &TestKernel) -> Vec<Value> {
    k.view().get::<Runs>().unwrap().0.clone()
}

/// Covers: [F-HK-09]
#[test]
fn trigger_by_description_runs_the_first_exact_match() {
    let mut k = rig();
    // Two workflows share a description; the first wins.
    for index in [1, 3] {
        let mut task = serde_json::to_value(sx_config::task::create_task_settings().unwrap()).unwrap();
        task["Job"] = json!("OCR");
        task["Description"] = json!("My OCR");
        k.dispatch_as(
            Origin::Ui,
            "workflows.set_task_settings",
            json!({ "index": index, "taskSettings": task }),
        )
        .unwrap();
    }
    let _ = k.settle();
    let description = "My OCR";
    k.dispatch_as(
        Origin::Cli,
        "workflows.trigger_by_description",
        json!({ "description": description }),
    )
    .unwrap();
    let _ = k.settle();
    let got = runs(&k);
    // One run, for the workflow at that position.
    assert_eq!(got.len(), 1);
    assert_eq!(got[0]["workflow"]["index"], 1);
}

/// Covers: [F-HK-09]
#[test]
fn trigger_by_description_without_a_match_fails_and_runs_nothing() {
    let mut k = rig();
    let err = k
        .dispatch_as(
            Origin::Cli,
            "workflows.trigger_by_description",
            json!({ "description": "nope" }),
        )
        .unwrap_err();
    assert!(matches!(err, CommandError::Failed { .. }));
    // Another text with no match.
    let err = k
        .dispatch_as(
            Origin::Cli,
            "workflows.trigger_by_description",
            json!({ "description": "My" }),
        )
        .unwrap_err();
    assert!(matches!(err, CommandError::Failed { .. }));
    assert!(runs(&k).is_empty());
}
