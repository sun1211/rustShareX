//! R1-09 acceptance: a dummy feature tested end to end with the kit, and the robustness harness run on it.

// Helpers (not #[test] fns) unwrap and panic on purpose.
#![cfg(feature = "testing")]
#![allow(clippy::unwrap_used, clippy::panic)]

use serde::{Deserialize, Serialize};
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_kernel::effects::Effect;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::scheduler::TimerKey;
use sx_kernel::testing::{TestKernel, fake_platform, robustness};
use sx_kernel::{
    Command, CommandError, CommandMeta, CommandRequest, Ctx, Feature, FeatureKind, InstallError, Installer,
    KernelBuilder,
};

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Counter {
    n: i64,
}

#[derive(Deserialize, Serialize)]
struct By {
    by: i64,
}

#[derive(Deserialize, Serialize)]
struct Delay {
    ms: u64,
}

fn add_req(by: i64) -> CommandRequest {
    CommandRequest {
        id: "dummy.add".into(),
        params: serde_json::json!({ "by": by }),
    }
}

struct Add;
impl Command for Add {
    const ID: &'static str = "dummy.add";
    type Params = By;
    type Output = i64;
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.dummy.add")
    }
    fn run(ctx: &mut Ctx, p: By) -> Result<i64, CommandError> {
        ctx.write::<Counter, _>(|c| {
            c.n += p.by;
            c.n
        })
    }
}

struct StartJob;
impl Command for StartJob {
    const ID: &'static str = "dummy.job";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.dummy.job")
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        ctx.request_job(JobSpec {
            pool: Pool::Cpu,
            key: None,
            group: None,
            name: "dummyJob",
            // The pause makes sure settle really waits for a job that is still on its pool.
            run: Box::new(|_| {
                std::thread::sleep(Duration::from_millis(40));
                add_req(10)
            }),
            failure: add_req(0),
        });
        Ok(())
    }
}

struct StartEffect;
impl Command for StartEffect {
    const ID: &'static str = "dummy.effect";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.dummy.effect")
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        ctx.effect(Effect {
            name: "dummyEffect",
            run: Box::new(|_| Some(add_req(100))),
            failure: None,
        });
        Ok(())
    }
}

struct Later;
impl Command for Later {
    const ID: &'static str = "dummy.later";
    type Params = Delay;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.dummy.later")
    }
    fn run(ctx: &mut Ctx, p: Delay) -> Result<(), CommandError> {
        ctx.schedule(TimerKey("later".into()), Duration::from_millis(p.ms), add_req(1));
        Ok(())
    }
}

struct UiOnly;
impl Command for UiOnly {
    const ID: &'static str = "dummy.ui-only";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Ui],
            ..CommandMeta::new("cmd.dummy.ui-only")
        }
    }
    fn run(_ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        Ok(())
    }
}

struct WriteThenFail;
impl Command for WriteThenFail {
    const ID: &'static str = "dummy.write-then-fail";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.dummy.write-then-fail")
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        ctx.write::<Counter, _>(|c| c.n = -1)?;
        Err(CommandError::Failed {
            key: "error.unknown".into(),
            detail: "x".into(),
        })
    }
}

struct Explode;
impl Command for Explode {
    const ID: &'static str = "dummy.explode";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.dummy.explode")
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        ctx.write::<Counter, _>(|c| c.n = 777)?;
        panic!("command bug");
    }
}

struct Dummy;
impl Feature for Dummy {
    fn id(&self) -> &'static str {
        "dummy"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The counter slice, then every command the tests dispatch.
        ins.slice(false, Counter { n: 0 })?;
        ins.command::<Add>()?;
        ins.command::<StartJob>()?;
        ins.command::<StartEffect>()?;
        ins.command::<Later>()?;
        ins.command::<UiOnly>()?;
        ins.command::<WriteThenFail>()?;
        ins.command::<Explode>()
    }
}

fn kit() -> TestKernel {
    TestKernel::with(KernelBuilder::new().add(Dummy))
        .platform(fake_platform())
        .start()
        .unwrap()
}

fn counter(k: &TestKernel) -> i64 {
    k.view().get::<Counter>().unwrap().n
}

#[test]
fn dispatch_as_runs_a_command_with_the_given_origin() {
    let mut k = kit();
    let out = k
        .dispatch_as(Origin::Cli, "dummy.add", serde_json::json!({"by": 4}))
        .unwrap();
    assert_eq!(out.output, serde_json::json!(4));
    assert_eq!(counter(&k), 4);
}

#[test]
fn dispatch_as_enforces_the_origin_allow_list() {
    let mut k = kit();
    assert!(
        k.dispatch_as(Origin::Ui, "dummy.ui-only", serde_json::Value::Null)
            .is_ok()
    );
    let denied = k.dispatch_as(Origin::Cli, "dummy.ui-only", serde_json::Value::Null);
    assert!(matches!(denied, Err(CommandError::Forbidden(_))));
}

#[test]
fn settle_applies_job_and_effect_completions() {
    let mut k = kit();
    k.dispatch_as(Origin::Ui, "dummy.job", serde_json::Value::Null)
        .unwrap();
    k.dispatch_as(Origin::Ui, "dummy.effect", serde_json::Value::Null)
        .unwrap();
    let done = k.settle().unwrap();
    // Both completions arrived as follow-up commands with origin Job.
    assert_eq!(done.len(), 2);
    assert!(done.iter().all(|p| p.origin == Origin::Job));
    assert_eq!(counter(&k), 110);
}

#[test]
fn settle_with_nothing_pending_returns_at_once() {
    let mut k = kit();
    assert!(k.settle().unwrap().is_empty());
}

#[test]
fn timers_fire_only_when_the_fake_clock_advances() {
    let mut k = kit();
    k.dispatch_as(Origin::Ui, "dummy.later", serde_json::json!({"ms": 500}))
        .unwrap();
    // Not due yet: settling does not move time.
    k.settle().unwrap();
    assert_eq!(counter(&k), 0);
    k.advance(Duration::from_millis(499)).unwrap();
    assert_eq!(counter(&k), 0);
    let fired = k.advance(Duration::from_millis(1)).unwrap();
    assert_eq!(fired.len(), 1);
    assert_eq!(fired[0].origin, Origin::Timer);
    assert_eq!(counter(&k), 1);
}

#[test]
fn the_platform_bundle_is_the_fake_one() {
    let k = kit();
    // The fake file system accepts writes; `Unsupported` would refuse.
    let path = std::path::Path::new("/r/a.txt");
    assert!(k.platform().fs.write_atomic(path, b"x", false).is_ok());
}

#[test]
fn robustness_harness_finds_no_violation_in_the_dummy_feature() {
    let mut k = kit();
    let report = robustness::run(&mut k);
    assert!(report.violations.is_empty(), "{:?}", report.violations);
    // Every command x every origin x every junk shape was dispatched.
    let commands = k.registry_len();
    assert_eq!(
        report.dispatched,
        commands * Origin::ALL.len() * robustness::junk_params().len()
    );
    // The exploding command was caught by the dispatcher, never escaped.
    assert!(report.internal_errors > 0);
}

#[test]
fn robustness_junk_shapes_cover_the_basic_json_kinds() {
    // One assertion per JSON kind the harness promises.
    let junk = robustness::junk_params();
    assert!(junk.iter().any(serde_json::Value::is_null));
    assert!(junk.iter().any(serde_json::Value::is_boolean));
    assert!(junk.iter().any(serde_json::Value::is_number));
    assert!(junk.iter().any(serde_json::Value::is_string));
    assert!(junk.iter().any(serde_json::Value::is_array));
    assert!(junk.iter().any(serde_json::Value::is_object));
}

#[test]
fn failed_dispatch_leaves_the_state_as_it_was() {
    let mut k = kit();
    let before = k.view().inspect();
    assert!(
        k.dispatch_as(Origin::Ui, "dummy.write-then-fail", serde_json::Value::Null)
            .is_err()
    );
    assert_eq!(k.view().inspect(), before);
}
