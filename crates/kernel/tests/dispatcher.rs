//! R1-05 acceptance: the 15-step pipeline, policy, FIFO queue, panic guard and observation (I1, I2, I3, I8).

// Helpers (not #[test] fns) unwrap and panic on purpose.
#![allow(clippy::unwrap_used, clippy::panic)]

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use sx_contracts::message::Message;
use sx_contracts::origin::Origin;
use sx_kernel::command::ALL_BUT_EVENT;
use sx_kernel::dispatcher::{
    Committed, Dispatcher, MAX_CHAIN_DEPTH, Observation, Observer, PostCommit, Request, SystemPolicy,
};
use sx_kernel::message::message;
use sx_kernel::{
    Command, CommandError, CommandMeta, CommandRequest, Ctx, DocSource, Feature, FeatureKind, InstallError,
    Installer, KernelBuilder, ReadView,
};

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Counter {
    n: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Other {
    v: i64,
}

#[derive(Debug, PartialEq)]
struct Ping(String);

#[derive(Deserialize, Serialize)]
struct By {
    by: i64,
}

#[derive(Deserialize, Serialize)]
struct Left {
    left: u32,
}

fn follow(id: &'static str, params: serde_json::Value) -> CommandRequest {
    CommandRequest {
        id: id.into(),
        params,
    }
}

struct Add;
impl Command for Add {
    const ID: &'static str = "counter.add";
    type Params = By;
    type Output = i64;
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.counter.add")
    }
    fn run(ctx: &mut Ctx, p: By) -> Result<i64, CommandError> {
        // Write the counter, then queue a ping for the hook to collect.
        let n = ctx.write::<Counter, _>(|c| {
            c.n += p.by;
            c.n
        })?;
        ctx.outbox().push(Ping(format!("add{}", p.by)));
        Ok(n)
    }
}

struct Fail;
impl Command for Fail {
    const ID: &'static str = "counter.fail";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.counter.fail")
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        // Change everything a command can change, then fail: all of it must vanish.
        ctx.write::<Counter, _>(|c| c.n = 555)?;
        ctx.outbox().push(Ping("fail".into()));
        ctx.enqueue(follow("counter.add", serde_json::json!({"by": 1})));
        Err(CommandError::Failed {
            key: "error.unknown".into(),
            detail: "boom".into(),
        })
    }
}

struct Boom;
impl Command for Boom {
    const ID: &'static str = "counter.panic";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.counter.panic")
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        // State, outbox, follow-up and a blob are all touched before the panic.
        ctx.write::<Counter, _>(|c| c.n = 999)?;
        ctx.outbox().push(Ping("panic".into()));
        ctx.enqueue(follow("counter.add", serde_json::json!({"by": 1})));
        ctx.txn().blob_insert(sx_kernel::blobs::BlobData::Encoded {
            format: "png".into(),
            bytes: Arc::new(vec![1]),
        });
        panic!("command bug");
    }
}

struct Chain;
impl Command for Chain {
    const ID: &'static str = "counter.chain";
    type Params = Left;
    type Output = u32;
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.counter.chain")
    }
    fn run(ctx: &mut Ctx, p: Left) -> Result<u32, CommandError> {
        ctx.write::<Counter, _>(|c| c.n += 1)?;
        // Keep chaining until the counter reaches zero.
        if p.left > 0 {
            ctx.enqueue(follow("counter.chain", serde_json::json!({"left": p.left - 1})));
        }
        Ok(p.left)
    }
}

struct Parent;
impl Command for Parent {
    const ID: &'static str = "counter.parent";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.counter.parent")
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        ctx.write::<Counter, _>(|c| c.n = 100)?;
        // Three follow-ups: success, failure, success. The failure must not undo the parent or its neighbours.
        ctx.enqueue(follow("counter.add", serde_json::json!({"by": 1})));
        ctx.enqueue(follow("counter.fail", serde_json::Value::Null));
        ctx.enqueue(follow("counter.add", serde_json::json!({"by": 10})));
        Ok(())
    }
}

struct Destroy;
impl Command for Destroy {
    const ID: &'static str = "counter.reset";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta {
            destructive: true,
            ..CommandMeta::new("cmd.counter.reset")
        }
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        ctx.write::<Counter, _>(|c| c.n = 0)
    }
}

struct UiOnly;
impl Command for UiOnly {
    const ID: &'static str = "counter.uiOnly";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Ui],
            ..CommandMeta::new("cmd.counter.uiOnly")
        }
    }
    fn run(_ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        Ok(())
    }
}

struct Reactive;
impl Command for Reactive {
    const ID: &'static str = "counter.reactive";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta {
            reaction_safe: true,
            ..CommandMeta::new("cmd.counter.reactive")
        }
    }
    fn run(_ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        Ok(())
    }
}

struct Guarded;
impl Command for Guarded {
    const ID: &'static str = "counter.guarded";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.counter.guarded")
    }
    fn enabled(view: &ReadView, _p: &()) -> Result<(), Message> {
        // Disabled once the counter reached 5.
        match view.get::<Counter>() {
            Some(c) if c.n >= 5 => Err(message("reason.counterFull")),
            _ => Ok(()),
        }
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        ctx.write::<Counter, _>(|c| c.n += 1)
    }
}

struct Undoable;
impl Command for Undoable {
    const ID: &'static str = "doc.edit";
    type Params = ();
    type Output = Option<u64>;
    fn metadata() -> CommandMeta {
        CommandMeta {
            undoable: true,
            ..CommandMeta::new("cmd.doc.edit")
        }
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<Option<u64>, CommandError> {
        Ok(ctx.target().map(|d| d.0))
    }
}

struct OpenDoc;
impl Command for OpenDoc {
    const ID: &'static str = "doc.open";
    type Params = ();
    type Output = u64;
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.doc.open")
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<u64, CommandError> {
        let id = ctx.txn().doc_create(DocSource::Clipboard, "doc");
        // A dirty document is unsaved work for the destructive guard.
        ctx.txn().doc_set_dirty(id, true)?;
        Ok(id.0)
    }
}

struct Steal;
impl Command for Steal {
    const ID: &'static str = "counter.steal";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.counter.steal")
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        // `Other` belongs to another feature.
        ctx.write::<Other, _>(|o| o.v = 1)
    }
}

struct CounterFeature;
impl Feature for CounterFeature {
    fn id(&self) -> &'static str {
        "counter"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // Own slice first, then every command this feature provides.
        ins.slice(false, Counter { n: 0 })?;
        ins.command::<Add>()?;
        ins.command::<Fail>()?;
        ins.command::<Boom>()?;
        ins.command::<Chain>()?;
        ins.command::<Parent>()?;
        ins.command::<Destroy>()?;
        ins.command::<UiOnly>()?;
        ins.command::<Reactive>()?;
        ins.command::<Guarded>()?;
        ins.command::<Undoable>()?;
        ins.command::<OpenDoc>()?;
        // The last registration is the return value.
        ins.command::<Steal>()
    }
}

struct OtherFeature;
impl Feature for OtherFeature {
    fn id(&self) -> &'static str {
        "other"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(true, Other { v: 0 })
    }
}

#[derive(Default)]
struct Controls {
    deny: Mutex<Vec<&'static str>>,
    running: AtomicUsize,
}

struct TestPolicy(Arc<Controls>);
impl SystemPolicy for TestPolicy {
    fn check(&self, command: &str, _origin: Origin, _view: &ReadView) -> Result<(), Message> {
        // Commands on the deny list are refused for every origin.
        if self.0.deny.lock().unwrap().contains(&command) {
            return Err(message("reason.disabledByPolicy"));
        }
        Ok(())
    }
    fn running_tasks(&self, _view: &ReadView) -> usize {
        self.0.running.load(Ordering::SeqCst)
    }
}

struct Recorder(Arc<Mutex<Vec<Observation>>>);
impl Observer for Recorder {
    fn observe(&mut self, o: &Observation) {
        self.0.lock().unwrap().push(o.clone());
    }
}

/// (command, version, counter at hook time, pings)
type HookRow = (String, u64, i64, Vec<String>);

struct Hook(Arc<Mutex<Vec<HookRow>>>);
impl PostCommit for Hook {
    fn after_commit(&mut self, c: &mut Committed<'_>) {
        // Record what the hook can see: the committed version, the state after it and its own outbox items.
        let n = c.view.get::<Counter>().unwrap().n;
        let pings = c.outbox.take::<Ping>().into_iter().map(|p| p.0).collect();
        self.0
            .lock()
            .unwrap()
            .push((c.command.to_owned(), c.version, n, pings));
    }
}

struct PanickyHook;
impl PostCommit for PanickyHook {
    fn after_commit(&mut self, _c: &mut Committed<'_>) {
        panic!("hook bug");
    }
}

struct Rig {
    d: Dispatcher,
    controls: Arc<Controls>,
    obs: Arc<Mutex<Vec<Observation>>>,
    hooks: Arc<Mutex<Vec<HookRow>>>,
}

fn rig() -> Rig {
    // Build the kernel from two features, then attach the test policy, observer and hook.
    let kernel = KernelBuilder::new()
        .add(CounterFeature)
        .add(OtherFeature)
        .build()
        .unwrap();
    let mut d = Dispatcher::new(kernel.registry, kernel.store);
    let controls = Arc::new(Controls::default());
    let obs = Arc::new(Mutex::new(Vec::new()));
    let hooks = Arc::new(Mutex::new(Vec::new()));
    d.set_policy(Box::new(TestPolicy(Arc::clone(&controls))));
    d.set_observer(Box::new(Recorder(Arc::clone(&obs))));
    d.add_hook(Box::new(Hook(Arc::clone(&hooks))));
    Rig {
        d,
        controls,
        obs,
        hooks,
    }
}

fn n(r: &Rig) -> i64 {
    r.d.view().get::<Counter>().unwrap().n
}

fn add(by: i64) -> Request {
    Request::new("counter.add", Origin::Ui).params(serde_json::json!({ "by": by }))
}

#[test]
fn dispatcher_step1_unknown_command_is_reported_and_observed() {
    let mut r = rig();
    // Nothing is registered under this id.
    let err =
        r.d.dispatch(Request::new("nope.nothing", Origin::Ui))
            .unwrap_err();
    assert_eq!(err, CommandError::Unknown("nope.nothing".into()));
    // The failure is still observed, with the failing outcome.
    let seen = r.obs.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].outcome, "unknown");
}

#[test]
fn dispatcher_step2_invalid_params_leave_everything_unchanged() {
    let mut r = rig();
    // Wrong type, then missing field: both are the caller's mistake.
    let bad = Request::new("counter.add", Origin::Ui).params(serde_json::json!({"by": "x"}));
    assert!(matches!(r.d.dispatch(bad), Err(CommandError::InvalidParams(_))));
    assert!(matches!(
        r.d.dispatch(Request::new("counter.add", Origin::Ui)),
        Err(CommandError::InvalidParams(_))
    ));
    assert_eq!(n(&r), 0);
    assert_eq!(r.d.view().version(), 0);
    assert!(r.hooks.lock().unwrap().is_empty());
}

#[test]
fn dispatcher_step3_origin_rules_and_same_result_for_every_allowed_origin() {
    let mut r = rig();
    // I3: the same command gives the same output and state change from every origin it allows.
    for (i, origin) in ALL_BUT_EVENT.iter().enumerate() {
        let out =
            r.d.dispatch(Request::new("counter.add", *origin).params(serde_json::json!({"by": 2})))
                .unwrap();
        // Each call adds 2 on top of the previous result.
        assert_eq!(out.output, serde_json::json!(2 * (i as i64 + 1)));
    }
    // A UI-only command is refused for any other origin.
    assert!(matches!(
        r.d.dispatch(Request::new("counter.uiOnly", Origin::Hotkey)),
        Err(CommandError::Forbidden(_))
    ));
    assert!(r.d.dispatch(Request::new("counter.uiOnly", Origin::Ui)).is_ok());
    // Event handlers may only run reaction-safe commands, even if the default list is used.
    assert!(matches!(
        r.d.dispatch(add_from(Origin::Event)),
        Err(CommandError::Forbidden(_))
    ));
    assert!(
        r.d.dispatch(Request::new("counter.reactive", Origin::Event))
            .is_ok()
    );
}

fn add_from(origin: Origin) -> Request {
    Request::new("counter.add", origin).params(serde_json::json!({"by": 1}))
}

#[test]
fn dispatcher_step3_system_policy_cannot_be_bypassed_by_any_origin() {
    let mut r = rig();
    r.controls.deny.lock().unwrap().push("counter.add");
    // Even the control channel is refused.
    for origin in [Origin::Ui, Origin::Control, Origin::Cli] {
        assert!(matches!(
            r.d.dispatch(add_from(origin)),
            Err(CommandError::Forbidden(m)) if m.key == "reason.disabledByPolicy"
        ));
    }
    assert_eq!(n(&r), 0);
    // Lifting the policy lets the command through.
    r.controls.deny.lock().unwrap().clear();
    assert!(r.d.dispatch(add_from(Origin::Ui)).is_ok());
}

#[test]
fn dispatcher_step3_destructive_needs_force_with_running_tasks_or_unsaved_documents() {
    let mut r = rig();
    r.d.dispatch(add(7)).unwrap();
    // Nothing to lose: runs without force.
    assert!(r.d.dispatch(Request::new("counter.reset", Origin::Ui)).is_ok());
    assert_eq!(n(&r), 0);
    r.d.dispatch(add(7)).unwrap();
    // A running task blocks it until forced.
    r.controls.running.store(2, Ordering::SeqCst);
    assert_eq!(
        r.d.dispatch(Request::new("counter.reset", Origin::Ui))
            .unwrap_err(),
        CommandError::NeedsForce
    );
    assert_eq!(n(&r), 7);
    assert!(
        r.d.dispatch(Request::new("counter.reset", Origin::Ui).force())
            .is_ok()
    );
    // An unsaved editor document blocks it too, with no task running.
    r.controls.running.store(0, Ordering::SeqCst);
    r.d.dispatch(Request::new("doc.open", Origin::Ui)).unwrap();
    assert_eq!(
        r.d.dispatch(Request::new("counter.reset", Origin::Ui))
            .unwrap_err(),
        CommandError::NeedsForce
    );
}

#[test]
fn dispatcher_step4_target_must_exist_and_undoable_commands_need_one() {
    let mut r = rig();
    // No document at all: an undoable command has nothing to act on.
    assert_eq!(
        r.d.dispatch(Request::new("doc.edit", Origin::Ui)).unwrap_err(),
        CommandError::NoDocument
    );
    let id = r.d.dispatch(Request::new("doc.open", Origin::Ui)).unwrap().output;
    // The new document is active, so the command now targets it.
    let ok = r.d.dispatch(Request::new("doc.edit", Origin::Ui)).unwrap();
    assert_eq!(ok.output, serde_json::json!(id));
    // An explicit target that does not exist is refused even for commands that do not need one.
    let missing = Request::new("counter.add", Origin::Ui)
        .params(serde_json::json!({"by": 1}))
        .target(sx_contracts::ids::DocumentId(99));
    assert_eq!(r.d.dispatch(missing).unwrap_err(), CommandError::NoDocument);
}

#[test]
fn dispatcher_step5_disabled_reports_the_reason_and_changes_nothing() {
    let mut r = rig();
    // Five calls fill the counter up to the guard limit.
    for _ in 0..5 {
        r.d.dispatch(Request::new("counter.guarded", Origin::Ui)).unwrap();
    }
    // The sixth call finds the precondition false.
    let err =
        r.d.dispatch(Request::new("counter.guarded", Origin::Ui))
            .unwrap_err();
    assert!(matches!(err, CommandError::Disabled(m) if m.key == "reason.counterFull"));
    assert_eq!(n(&r), 5);
}

#[test]
fn dispatcher_step7_error_rolls_back_state_outbox_and_queue() {
    let mut r = rig();
    r.d.dispatch(add(3)).unwrap();
    let version = r.d.view().version();
    let err =
        r.d.dispatch(Request::new("counter.fail", Origin::Ui))
            .unwrap_err();
    assert!(matches!(err, CommandError::Failed { .. }));
    // I2: the slice, the version, the hooks and the queued follow-up are all untouched.
    assert_eq!(n(&r), 3);
    assert_eq!(r.d.view().version(), version);
    assert_eq!(r.hooks.lock().unwrap().len(), 1);
    // The follow-up was never run: only one command was committed.
    assert_eq!(r.obs.lock().unwrap().len(), 2);
}

#[test]
fn dispatcher_panic_leaves_state_effects_queue_and_blobs_unchanged() {
    let mut r = rig();
    r.d.dispatch(add(4)).unwrap();
    let before = r.d.view();
    let err =
        r.d.dispatch(Request::new("counter.panic", Origin::Ui))
            .unwrap_err();
    assert_eq!(err, CommandError::Internal);
    let after = r.d.view();
    // State, version, blobs: exactly as before the panic.
    assert_eq!(after.get::<Counter>().unwrap().n, 4);
    assert_eq!(after.version(), before.version());
    assert_eq!(after.blob_count(), 0);
    // No hook saw the panicking command and its outbox item never left the context.
    let rows = r.hooks.lock().unwrap().clone();
    assert_eq!(rows.len(), 1);
    assert!(rows.iter().all(|row| row.0 != "counter.panic"));
    // The dispatcher keeps working afterwards.
    assert_eq!(r.d.dispatch(add(1)).unwrap().output, serde_json::json!(5));
    // And the failure was observed as an internal error.
    assert!(r.obs.lock().unwrap().iter().any(|o| o.outcome == "internal"));
}

#[test]
fn dispatcher_step9_hooks_run_after_commit_in_order_with_the_new_state() {
    let mut r = rig();
    r.d.dispatch(add(2)).unwrap();
    r.d.dispatch(add(3)).unwrap();
    // I8: each hook call sees the version and counter value that were just committed, plus its own pings.
    let rows = r.hooks.lock().unwrap().clone();
    assert_eq!(
        rows,
        vec![
            ("counter.add".to_owned(), 1, 2, vec!["add2".to_owned()]),
            ("counter.add".to_owned(), 2, 5, vec!["add3".to_owned()]),
        ]
    );
    // I1: the version equals the number of committed commands, so nothing else changed state.
    assert_eq!(r.d.view().version(), 2);
}

#[test]
fn dispatcher_a_panicking_hook_does_not_undo_the_commit_or_stop_other_hooks() {
    let mut r = rig();
    r.d.add_hook(Box::new(PanickyHook));
    // A hook added after the panicking one still runs, because the panic is contained.
    let late = Arc::new(Mutex::new(Vec::new()));
    r.d.add_hook(Box::new(Hook(Arc::clone(&late))));
    let out = r.d.dispatch(add(1)).unwrap();
    assert_eq!(out.output, serde_json::json!(1));
    assert_eq!(n(&r), 1);
    assert_eq!(late.lock().unwrap().len(), 1);
}

#[test]
fn dispatcher_step15_follow_ups_run_fifo_and_a_failure_does_not_undo_the_parent() {
    let mut r = rig();
    let out = r.d.dispatch(Request::new("counter.parent", Origin::Ui)).unwrap();
    let results: Vec<_> = out
        .follow_ups
        .iter()
        .map(|f| (f.id.as_str(), f.result.is_ok()))
        .collect();
    // Queue order is preserved and the failing middle one is reported, not fatal.
    assert_eq!(
        results,
        vec![
            ("counter.add", true),
            ("counter.fail", false),
            ("counter.add", true)
        ]
    );
    // 100 from the parent, +1, the failed one rolled back, +10.
    assert_eq!(n(&r), 111);
    assert_eq!(out.version, 3);
}

#[test]
fn dispatcher_follow_up_chains_stop_at_the_depth_limit() {
    let mut r = rig();
    // A chain longer than the limit: it is cut off and the cut is reported.
    let want = u32::try_from(MAX_CHAIN_DEPTH).unwrap() + 5;
    let out =
        r.d.dispatch(Request::new("counter.chain", Origin::Ui).params(serde_json::json!({"left": want})))
            .unwrap();
    assert_eq!(out.follow_ups.len(), MAX_CHAIN_DEPTH + 1);
    let last = out.follow_ups.last().unwrap();
    assert!(matches!(&last.result, Err(CommandError::Failed { detail, .. }) if detail.contains("limit")));
    // The request and 16 follow-ups ran; the 17th was refused.
    assert_eq!(n(&r), i64::try_from(MAX_CHAIN_DEPTH).unwrap() + 1);
}

#[test]
fn dispatcher_writing_another_features_slice_fails_and_rolls_back() {
    let mut r = rig();
    let err =
        r.d.dispatch(Request::new("counter.steal", Origin::Ui))
            .unwrap_err();
    // The store's ownership error surfaces as a failed command naming the slice.
    assert!(matches!(&err, CommandError::Failed { detail, .. } if detail.contains("Other")));
    assert_eq!(r.d.view().get::<Other>().unwrap().v, 0);
}

#[test]
fn dispatcher_step14_observes_every_command_with_origin_and_depth() {
    let mut r = rig();
    r.d.dispatch(Request::new("counter.parent", Origin::Cli)).unwrap();
    let seen = r.obs.lock().unwrap().clone();
    // Parent, then its three follow-ups at depth 1; all keep the origin.
    let rows: Vec<_> = seen
        .iter()
        .map(|o| (o.command.as_str(), o.depth, o.outcome))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("counter.parent", 0, "ok"),
            ("counter.add", 1, "ok"),
            ("counter.fail", 1, "failed"),
            ("counter.add", 1, "ok"),
        ]
    );
    assert!(seen.iter().all(|o| o.origin == Origin::Cli));
}
