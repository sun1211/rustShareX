//! Commands of the `jobs` feature on the test kernel with the fake platform.
//! Ported from: `$TS packages/core/test/services/job-service.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use sx_contracts::capabilities::{Capability, PlatformFeature, SupportLevel};
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_feature_jobs::{HandlerTable, JobRejected, Jobs, SHELL_JOBS, ShellJob};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
};

/// What the stand-in handler received.
#[derive(Clone, Default, serde::Serialize)]
struct Got(Vec<Value>);

/// Stands in for the feature that owns most jobs.
struct Handle;

impl Command for Handle {
    const ID: &'static str = "stub.handle";
    type Params = Value;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.stub.handle")
    }

    fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
        // Remember the params the jobs feature built.
        ctx.write::<Got, _>(|g| g.0.push(p))?;
        Ok(())
    }
}

/// Handles every non-shell job through one command and records events.
struct Stub {
    shell: Arc<Mutex<Vec<JobKind>>>,
    rejected: Arc<Mutex<Vec<JobRejected>>>,
}

impl Feature for Stub {
    fn id(&self) -> &'static str {
        "stub-owner"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // One handler for every job the jobs feature does not own.
        for job in JobKind::ALL {
            // None and the shell jobs belong to the jobs feature; Stop is left unhandled on purpose.
            if job == JobKind::None || SHELL_JOBS.contains(&job) || job == JobKind::StopScreenRecording {
                continue;
            }
            ins.job_handler(JobHandler {
                job,
                command: "stub.handle",
            })?;
        }
        let shell = Arc::clone(&self.shell);
        ins.subscribe::<ShellJob>(move |e, _v, _r| shell.lock().unwrap().push(e.job));
        let rejected = Arc::clone(&self.rejected);
        ins.subscribe::<JobRejected>(move |e, _v, _r| rejected.lock().unwrap().push(e.clone()));
        ins.slice(true, Got::default())?;
        ins.command::<Handle>()
    }
}

struct Rig {
    k: TestKernel,
    shell: Arc<Mutex<Vec<JobKind>>>,
    rejected: Arc<Mutex<Vec<JobRejected>>>,
}

fn rig() -> Rig {
    let table = HandlerTable::new();
    let p = fake_platform();
    let shell = Arc::new(Mutex::new(Vec::new()));
    let rejected = Arc::new(Mutex::new(Vec::new()));
    let stub = Stub {
        shell: Arc::clone(&shell),
        rejected: Arc::clone(&rejected),
    };
    let mut k = TestKernel::with(KernelBuilder::new().add(Jobs::new(&p, table.clone())).add(stub))
        .platform(p)
        .start()
        .unwrap();
    // The composition root copies the handlers once everything is installed.
    table.fill_from(k.dispatcher().registry());
    Rig { k, shell, rejected }
}

impl Rig {
    fn run(&mut self, id: &str, params: Value) -> Result<Value, CommandError> {
        let out = self.k.dispatch_as(Origin::Ui, id, params)?.output;
        self.k.settle().unwrap();
        Ok(out)
    }

    fn run_as(&mut self, origin: Origin, id: &str, params: Value) -> Result<Value, CommandError> {
        let out = self.k.dispatch_as(origin, id, params)?.output;
        self.k.settle().unwrap();
        Ok(out)
    }

    fn state(&self) -> Value {
        serde_json::to_value(self.k.view().get::<sx_feature_jobs::JobsState>().unwrap()).unwrap()
    }
}

/// Covers: [FS-04-01]
#[test]
fn every_handled_job_dispatches_to_its_handler() {
    let mut r = rig();
    let mut count = 0;
    // Each job with a handler reaches it.
    for job in JobKind::ALL {
        // Skip those this rig leaves out on purpose.
        if job == JobKind::None || job == JobKind::StopScreenRecording || SHELL_JOBS.contains(&job) {
            continue;
        }
        let out = r.run("jobs.run", json!({ "job": job.row().name })).unwrap();
        assert_eq!(out["status"], "dispatched", "{job:?}");
        assert_eq!(out["handler"], "stub.handle");
        count += 1;
    }
    // 82 original members and the Studio job, without the ones skipped above
    assert_eq!(count, 82 + 1 - 1 - 1 - 7);
    assert_eq!(r.state()["dispatched"], count);
}

/// Covers: [FS-04-01]
#[test]
fn none_does_nothing_and_unknown_is_invalid() {
    let mut r = rig();
    let out = r.run("jobs.run", json!({ "job": "None" })).unwrap();
    assert_eq!(out["status"], "none");
    assert_eq!(r.state()["dispatched"], 0);
    // An unknown name is refused, not guessed.
    for junk in ["Nope", "", "ocr"] {
        let err = r.run("jobs.run", json!({ "job": junk })).unwrap_err();
        assert!(matches!(err, CommandError::InvalidParams(_)), "{junk}");
    }
}

/// Covers: [FS-04-02]
/// Ports: R4-13 shell-jobs#1
#[test]
fn shell_jobs_raise_an_event() {
    let mut r = rig();
    // Each shell job reaches the host as an event.
    for job in SHELL_JOBS {
        r.run("jobs.run", json!({ "job": job.row().name })).unwrap();
    }
    assert_eq!(*r.shell.lock().unwrap(), SHELL_JOBS.to_vec());
}

/// Covers: [FS-04-03]
#[test]
fn platform_gate_rejects_missing_features() {
    let mut r = rig();
    // Without a table nothing is gated.
    assert_eq!(
        r.run("jobs.run", json!({ "job": "PrintScreen" })).unwrap()["status"],
        "dispatched"
    );
    r.run(
        "jobs.configure",
        json!({ "capabilities": [Capability { feature: PlatformFeature::CaptureDisplays, level: SupportLevel::None }] }),
    )
    .unwrap();
    let out = r.run("jobs.run", json!({ "job": "PrintScreen" })).unwrap();
    assert_eq!(out["status"], "rejected");
    assert_eq!(out["missing"], "capture.displays");
    assert_eq!(r.rejected.lock().unwrap().len(), 1);
    // The user is told which function it is (owner review 2026-12-28 #14)
    let told =
        r.k.dispatch_as(Origin::Ui, "jobs.run", json!({ "job": "PrintScreen" }))
            .unwrap()
            .follow_ups;
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].id, "notifications.show_tip");
    // A job with no requirement still runs.
    assert_eq!(
        r.run("jobs.run", json!({ "job": "MonitorTest" })).unwrap()["status"],
        "dispatched"
    );
    // A supported feature passes.
    r.run(
        "jobs.configure",
        json!({ "capabilities": [Capability { feature: PlatformFeature::CaptureDisplays, level: SupportLevel::Full }] }),
    )
    .unwrap();
    assert_eq!(
        r.run("jobs.run", json!({ "job": "PrintScreen" })).unwrap()["status"],
        "dispatched"
    );
}

/// Covers: [FS-04-01]
#[test]
fn unhandled_job_fails_and_markers_explain_it() {
    let mut r = rig();
    let err = r
        .run("jobs.run", json!({ "job": "StopScreenRecording" }))
        .unwrap_err();
    assert!(matches!(err, CommandError::Failed { ref detail, .. } if detail == "job.StopScreenRecording"));
    // A marker names the card that brings the handler.
    r.run(
        "jobs.mark_pending",
        json!({ "jobs": ["StopScreenRecording"], "card": "R5-09" }),
    )
    .unwrap();
    let err = r
        .run("jobs.run", json!({ "job": "StopScreenRecording" }))
        .unwrap_err();
    assert!(
        matches!(err, CommandError::Failed { ref detail, .. } if detail == "job.StopScreenRecording@R5-09")
    );
    let status = r.run("jobs.status", json!(null)).unwrap();
    assert_eq!(status["unhandled"].as_array().unwrap().len(), 0);
    assert_eq!(status["notYetPorted"].as_array().unwrap().len(), 1);
    // A marker on a handled job is ignored.
    r.run("jobs.mark_pending", json!({ "jobs": ["OCR"], "card": "R9" }))
        .unwrap();
    assert_eq!(
        r.run("jobs.status", json!(null)).unwrap()["notYetPorted"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

/// Covers: [FS-04-01]
#[test]
fn handler_gets_settings_with_job_forced_and_origin_pass_through() {
    let mut r = rig();
    r.run(
        "jobs.configure",
        json!({ "defaultTaskSettings": sx_config::task::create_task_settings().unwrap() }),
    )
    .unwrap();
    let out = r
        .run(
            "jobs.run",
            json!({ "job": "OCR", "file": "/a.png", "workflow": { "index": 2, "description": "w" } }),
        )
        .unwrap();
    assert_eq!(out["status"], "dispatched");
    // The handler got the job forced into the settings, the file and the workflow.
    let got = r.k.view().get::<Got>().unwrap().0.clone();
    assert_eq!(got[0]["job"], "OCR");
    assert_eq!(got[0]["taskSettings"]["Job"], "OCR");
    assert_eq!(got[0]["file"], "/a.png");
    assert_eq!(got[0]["workflow"]["index"], 2);
    // A default that is not an object is refused.
    assert!(
        r.run("jobs.configure", json!({ "defaultTaskSettings": 5 }))
            .is_err()
    );
}

/// Covers: [FS-04-01]
#[test]
fn launch_turns_arguments_into_runs() {
    let mut r = rig();
    let out = r
        .run_as(
            Origin::Launch,
            "jobs.launch",
            json!({ "args": ["-OCR", "-workflow", "My flow"], "cwd": "/" }),
        )
        .unwrap();
    // The job and the workflow each start; the workflow target lives in another feature.
    assert_eq!(out["started"], 2);
    assert_eq!(r.state()["dispatched"], 1);
    // An empty command line does nothing.
    assert_eq!(
        r.run_as(Origin::Cli, "jobs.launch", json!({ "args": [] }))
            .unwrap()["started"],
        0
    );
    // The UI is not a launch origin.
    assert!(r.run("jobs.launch", json!({ "args": [] })).is_err());
}

/// Covers: [FS-04-03]
/// Rust-only: the `$TS` test API `unsupportedJobs` (`apps/desktop/src/main/index.ts`) as a read-only command, so a
/// test reads what the running jobs feature refuses instead of recomputing it from the catalog.
#[test]
fn unsupported_lists_what_the_table_refuses_and_says_when_there_is_no_table() {
    let mut r = rig();
    // 1. Without a table the gate is off: the answer says so and lists nothing.
    let off = r.run("jobs.unsupported", json!(null)).unwrap();
    assert_eq!(off["configured"], false);
    assert_eq!(off["unsupported"], json!([]));
    // 2. A table that lacks capture.displays refuses every job that needs it, each with its first missing feature.
    let none = |feature| Capability {
        feature,
        level: SupportLevel::None,
    };
    r.run(
        "jobs.configure",
        json!({ "capabilities": [none(PlatformFeature::CaptureDisplays)] }),
    )
    .unwrap();
    let on = r.run("jobs.unsupported", json!(null)).unwrap();
    assert_eq!(on["configured"], true);
    let refused: Vec<(&str, &str)> = on["unsupported"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["job"].as_str().unwrap(), e["feature"].as_str().unwrap()))
        .collect();
    // PrintScreen needs only capture.displays; a job with no requirement is never listed.
    assert!(
        refused.contains(&("PrintScreen", "capture.displays")),
        "{refused:?}"
    );
    assert!(
        !refused.iter().any(|(job, _)| *job == "MonitorTest"),
        "{refused:?}"
    );
    // 3. The list is exactly the jobs `jobs.run` refuses: the same gate answers both.
    for job in JobKind::ALL {
        // None is not a job that runs.
        if job == JobKind::None {
            continue;
        }
        let name = job.row().name;
        let listed = refused.iter().any(|(j, _)| *j == name);
        // A job the stand-in handles reaches `rejected` exactly when it is listed.
        if job != JobKind::StopScreenRecording && !SHELL_JOBS.contains(&job) {
            let status = r.run("jobs.run", json!({ "job": name })).unwrap()["status"].clone();
            assert_eq!(status == "rejected", listed, "{name}");
        }
    }
    // 4. A table that supports everything refuses nothing.
    let full: Vec<Capability> = PlatformFeature::ALL
        .iter()
        .map(|feature| Capability {
            feature: *feature,
            level: SupportLevel::Full,
        })
        .collect();
    r.run("jobs.configure", json!({ "capabilities": full })).unwrap();
    assert_eq!(
        r.run("jobs.unsupported", json!(null)).unwrap()["unsupported"],
        json!([])
    );
}
