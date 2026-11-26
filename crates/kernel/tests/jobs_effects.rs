//! R1-06 acceptance: inbox, jobs, effects and scheduler (invariant I9, architect §7.6, §7.7, §10).

// Helpers (not #[test] fns) unwrap and panic on purpose.
#![allow(clippy::unwrap_used, clippy::panic)]

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;
use std::time::{Duration, Instant};
use sx_contracts::cancel::Cancel;
use sx_contracts::ids::JobKey;
use sx_contracts::origin::Origin;
use sx_kernel::dispatcher::{Dispatcher, Pumped};
use sx_kernel::effects::Effect;
use sx_kernel::inbox::{Inbox, InboxItem, JobId, JobStamp};
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::{Clock, FakeClock, Scheduler, TimerKey};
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
struct Slot {
    slot: usize,
}

fn add_req(by: i64) -> CommandRequest {
    CommandRequest {
        id: "counter.add".into(),
        params: serde_json::json!({ "by": by }),
    }
}

// Effects write here, keyed by a per-test slot so parallel tests do not mix.
static LOGS: Mutex<Vec<(usize, String)>> = Mutex::new(Vec::new());

fn log(slot: usize, text: &str) {
    LOGS.lock().unwrap().push((slot, text.to_owned()));
}

fn logged(slot: usize) -> Vec<String> {
    LOGS.lock()
        .unwrap()
        .iter()
        .filter(|(s, _)| *s == slot)
        .map(|(_, t)| t.clone())
        .collect()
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
        ctx.write::<Counter, _>(|c| {
            c.n += p.by;
            c.n
        })
    }
}

struct FxRun;
impl Command for FxRun {
    const ID: &'static str = "fx.run";
    type Params = Slot;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.fx.run")
    }
    fn run(ctx: &mut Ctx, p: Slot) -> Result<(), CommandError> {
        let slot = p.slot;
        // Three effects: the middle one completes with a follow-up command.
        ctx.effect(Effect {
            name: "a",
            run: Box::new(move |_| {
                log(slot, "a");
                None
            }),
            failure: None,
        });
        ctx.effect(Effect {
            name: "b",
            run: Box::new(move |_| {
                log(slot, "b");
                Some(add_req(3))
            }),
            failure: None,
        });
        ctx.effect(Effect {
            name: "c",
            run: Box::new(move |_| {
                log(slot, "c");
                None
            }),
            failure: None,
        });
        Ok(())
    }
}

struct FxFail;
impl Command for FxFail {
    const ID: &'static str = "fx.fail";
    type Params = Slot;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.fx.fail")
    }
    fn run(ctx: &mut Ctx, p: Slot) -> Result<(), CommandError> {
        let slot = p.slot;
        ctx.effect(Effect {
            name: "never",
            run: Box::new(move |_| {
                log(slot, "never");
                None
            }),
            failure: None,
        });
        // The command fails after recording: its effect must be dropped with it.
        Err(CommandError::Failed {
            key: "error.unknown".into(),
            detail: "x".into(),
        })
    }
}

struct FxPanic;
impl Command for FxPanic {
    const ID: &'static str = "fx.panic";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.fx.panic")
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        ctx.effect(Effect {
            name: "boom",
            run: Box::new(|_| panic!("effect bug")),
            failure: Some(add_req(9)),
        });
        Ok(())
    }
}

#[derive(Deserialize, Serialize)]
struct Delay {
    ms: u64,
}

struct TimerSet;
impl Command for TimerSet {
    const ID: &'static str = "timer.set";
    type Params = Delay;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.timer.set")
    }
    fn run(ctx: &mut Ctx, p: Delay) -> Result<(), CommandError> {
        ctx.schedule(TimerKey("t".into()), Duration::from_millis(p.ms), add_req(1));
        Ok(())
    }
}

struct TimerCancel;
impl Command for TimerCancel {
    const ID: &'static str = "timer.cancel";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.timer.cancel")
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        ctx.cancel_timer(TimerKey("t".into()));
        Ok(())
    }
}

struct JobStart;
impl Command for JobStart {
    const ID: &'static str = "job.start";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.job.start")
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        ctx.request_job(JobSpec {
            pool: Pool::Cpu,
            key: None,
            group: None,
            name: "viaCtx",
            run: Box::new(|_| add_req(11)),
            failure: add_req(0),
        });
        Ok(())
    }
}

struct Feat;
impl Feature for Feat {
    fn id(&self) -> &'static str {
        "rt"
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
        ins.command::<FxRun>()?;
        ins.command::<FxFail>()?;
        ins.command::<FxPanic>()?;
        ins.command::<TimerSet>()?;
        ins.command::<TimerCancel>()?;
        ins.command::<JobStart>()
    }
}

struct Rig {
    d: Dispatcher,
    clock: FakeClock,
}

fn rig() -> Rig {
    let kernel = KernelBuilder::new().add(Feat).build().unwrap();
    let mut d = Dispatcher::new(kernel.registry, kernel.store);
    let clock = FakeClock::new();
    // Small pools keep the tests light; the fake clock drives timers.
    let runtime = Runtime::new(
        RuntimeConfig {
            cpu_threads: 2,
            io_threads: 4,
        },
        Arc::new(clock.clone()),
        None,
    )
    .unwrap();
    d.attach_runtime(runtime);
    Rig { d, clock }
}

fn n(r: &Rig) -> i64 {
    r.d.view().get::<Counter>().unwrap().n
}

/// Pumps until `want` messages ran or five seconds passed.
fn pump_until(r: &mut Rig, want: usize) -> Vec<Pumped> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut got = Vec::new();
    // Poll in small steps; the workers answer within milliseconds.
    while got.len() < want && Instant::now() < deadline {
        got.extend(r.d.pump(64));
        std::thread::sleep(Duration::from_millis(2));
    }
    got
}

/// Waits for a flag set by a worker.
fn wait_for(flag: &AtomicBool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    // Spin with a short sleep; give up after the deadline so a bug fails the test instead of hanging.
    while !flag.load(Ordering::SeqCst) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(flag.load(Ordering::SeqCst), "worker never reached the flag");
}

fn blocking_job(
    key: Option<&str>,
    group: Option<&str>,
    started: Arc<AtomicBool>,
    saw_cancel: Arc<AtomicBool>,
    result: i64,
) -> JobSpec {
    JobSpec {
        pool: Pool::Io,
        key: key.map(|k| JobKey(k.to_owned())),
        group: group.map(str::to_owned),
        name: "blocking",
        run: Box::new(move |env| {
            started.store(true, Ordering::SeqCst);
            let deadline = Instant::now() + Duration::from_secs(5);
            // Loop until cancelled (the test cancels) or the safety deadline passes.
            while !env.cancel.is_cancelled() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(1));
            }
            saw_cancel.store(env.cancel.is_cancelled(), Ordering::SeqCst);
            add_req(result)
        }),
        failure: add_req(-1),
    }
}

fn flag() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}

#[test]
fn inbox_waker_is_coalesced_until_drained_and_rewakes_on_a_full_batch() {
    let wakes = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&wakes);
    let (inbox, sender) = Inbox::channel(Some(Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    })));
    let item = |by| InboxItem {
        request: add_req(by),
        origin: Origin::Job,
        stamp: None,
    };
    // Three posts in a burst wake the shell once.
    for by in 1..=3 {
        sender.post(item(by));
    }
    assert_eq!(wakes.load(Ordering::SeqCst), 1);
    // A batch of two leaves one behind and wakes again so it is not forgotten.
    let first = inbox.drain(2);
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].request, add_req(1));
    assert_eq!(wakes.load(Ordering::SeqCst), 2);
    // Draining the rest returns it in order; a later post wakes again.
    assert_eq!(inbox.drain(10)[0].request, add_req(3));
    sender.post(item(4));
    assert_eq!(wakes.load(Ordering::SeqCst), 3);
}

#[test]
fn jobs_completion_is_dispatched_with_origin_job_from_a_pool_thread() {
    let mut r = rig();
    let seen: Arc<Mutex<Vec<(&'static str, ThreadId)>>> = Arc::default();
    // One job per pool; each records the thread it ran on.
    for (pool, name) in [(Pool::Cpu, "cpu"), (Pool::Io, "io")] {
        let seen = Arc::clone(&seen);
        r.d.runtime().unwrap().jobs.start(JobSpec {
            pool,
            key: None,
            group: None,
            name,
            run: Box::new(move |_| {
                seen.lock().unwrap().push((name, std::thread::current().id()));
                add_req(5)
            }),
            failure: add_req(0),
        });
    }
    let done = pump_until(&mut r, 2);
    assert_eq!(done.len(), 2);
    assert!(done.iter().all(|p| p.origin == Origin::Job && p.result.is_ok()));
    assert_eq!(n(&r), 10);
    // Neither job ran on the thread that owns the dispatcher.
    assert!(
        seen.lock()
            .unwrap()
            .iter()
            .all(|(_, t)| *t != std::thread::current().id())
    );
}

#[test]
fn jobs_a_command_can_request_a_job_that_starts_only_after_commit() {
    let mut r = rig();
    r.d.dispatch(sx_kernel::Request::new("job.start", Origin::Ui))
        .unwrap();
    // The job was started by the hook after the commit and completes through the inbox.
    assert_eq!(pump_until(&mut r, 1).len(), 1);
    assert_eq!(n(&r), 11);
}

#[test]
fn jobs_keyed_job_cancels_the_previous_and_discards_its_completion() {
    let mut r = rig();
    let (a_started, a_cancel) = (flag(), flag());
    r.d.runtime().unwrap().jobs.start(blocking_job(
        Some("thumb"),
        None,
        Arc::clone(&a_started),
        Arc::clone(&a_cancel),
        100,
    ));
    wait_for(&a_started);
    // The second job with the same key replaces the first.
    let (b_started, b_cancel) = (flag(), flag());
    let b = r.d.runtime().unwrap().jobs.start(blocking_job(
        Some("thumb"),
        None,
        b_started,
        Arc::clone(&b_cancel),
        1,
    ));
    // The first job sees its cancellation and finishes; its completion must not run.
    wait_for(&a_cancel);
    let jobs = r.d.runtime().unwrap().jobs.jobs();
    assert_eq!(jobs.len(), 1);
    assert_eq!((jobs[0].id, jobs[0].generation), (b, 2));
    // Let the second finish normally.
    r.d.runtime().unwrap().jobs.cancel_group("none");
    r.d.runtime().unwrap().jobs.cancel_all();
    std::thread::sleep(Duration::from_millis(100));
    assert!(r.d.pump(64).is_empty());
    assert_eq!(n(&r), 0);
}

#[test]
fn jobs_only_the_latest_of_a_key_completes() {
    let mut r = rig();
    let jobs = r.d.runtime().unwrap().jobs.clone();
    let (a_started, a_cancel) = (flag(), flag());
    jobs.start(blocking_job(
        Some("k"),
        None,
        Arc::clone(&a_started),
        a_cancel,
        100,
    ));
    wait_for(&a_started);
    // The replacement returns immediately.
    let quick = JobSpec {
        pool: Pool::Cpu,
        key: Some(JobKey("k".into())),
        group: None,
        name: "quick",
        run: Box::new(|_| add_req(1)),
        failure: add_req(0),
    };
    jobs.start(quick);
    // Exactly one completion is dispatched, and it is the latest job's.
    assert_eq!(pump_until(&mut r, 1).len(), 1);
    std::thread::sleep(Duration::from_millis(100));
    assert!(r.d.pump(64).is_empty());
    assert_eq!(n(&r), 1);
}

#[test]
fn jobs_accept_rejects_an_outdated_generation_and_a_second_acceptance() {
    let r = rig();
    let jobs = r.d.runtime().unwrap().jobs.clone();
    let quick = |key: &str| JobSpec {
        pool: Pool::Cpu,
        key: Some(JobKey(key.to_owned())),
        group: None,
        name: "q",
        run: Box::new(|_| add_req(1)),
        failure: add_req(0),
    };
    let first = jobs.start(quick("g"));
    let second = jobs.start(quick("g"));
    // The first run was replaced: its stamp is outdated.
    assert!(!jobs.accept(&JobStamp {
        job: first,
        generation: 1
    }));
    // The right job with the wrong generation is outdated too.
    assert!(!jobs.accept(&JobStamp {
        job: second,
        generation: 1
    }));
    // The current stamp is accepted exactly once.
    assert!(jobs.accept(&JobStamp {
        job: second,
        generation: 2
    }));
    assert!(!jobs.accept(&JobStamp {
        job: second,
        generation: 2
    }));
    assert!(!jobs.accept(&JobStamp {
        job: JobId(999),
        generation: 1
    }));
}

#[test]
fn jobs_panicking_job_yields_exactly_one_failure_completion() {
    let mut r = rig();
    r.d.runtime().unwrap().jobs.start(JobSpec {
        pool: Pool::Cpu,
        key: None,
        group: None,
        name: "boom",
        run: Box::new(|_| panic!("job bug")),
        failure: add_req(7),
    });
    let done = pump_until(&mut r, 1);
    assert_eq!(done.len(), 1);
    // The failure command ran once and the job is gone.
    std::thread::sleep(Duration::from_millis(100));
    assert!(r.d.pump(64).is_empty());
    assert_eq!(n(&r), 7);
    assert_eq!(r.d.runtime().unwrap().jobs.running_count(), 0);
}

#[test]
fn jobs_cancelling_a_group_stops_every_job_of_that_task_only() {
    let mut r = rig();
    let jobs = r.d.runtime().unwrap().jobs.clone();
    let mut flags = Vec::new();
    // Two jobs in task-1, one in task-2.
    for group in ["task-1", "task-1", "task-2"] {
        let (started, cancelled) = (flag(), flag());
        jobs.start(blocking_job(
            None,
            Some(group),
            Arc::clone(&started),
            Arc::clone(&cancelled),
            50,
        ));
        wait_for(&started);
        flags.push(cancelled);
    }
    assert_eq!(jobs.cancel_group("task-1"), 2);
    wait_for(&flags[0]);
    wait_for(&flags[1]);
    // The other task keeps running and its token is untouched.
    assert_eq!(jobs.running_count(), 1);
    assert!(!flags[2].load(Ordering::SeqCst));
    // Cancelled jobs never complete into the app.
    std::thread::sleep(Duration::from_millis(100));
    assert!(r.d.pump(64).is_empty());
    jobs.cancel_all();
    wait_for(&flags[2]);
}

#[test]
fn jobs_progress_cell_shows_the_latest_value() {
    let r = rig();
    let jobs = r.d.runtime().unwrap().jobs.clone();
    let reached = flag();
    let release = flag();
    let (reached_w, release_w) = (Arc::clone(&reached), Arc::clone(&release));
    jobs.start(JobSpec {
        pool: Pool::Io,
        key: None,
        group: None,
        name: "progress",
        run: Box::new(move |env| {
            // Many updates; only the last one matters to a reader.
            // Publish 100 updates in a row.
            for done in 1..=100 {
                env.progress.set(done, 100);
            }
            reached_w.store(true, Ordering::SeqCst);
            // Hold the job open until the test has read the progress.
            while !release_w.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(1));
            }
            add_req(0)
        }),
        failure: add_req(0),
    });
    wait_for(&reached);
    assert_eq!(jobs.jobs()[0].progress, (100, 100));
    release.store(true, Ordering::SeqCst);
}

#[test]
fn effects_run_after_commit_in_recorded_order_and_post_their_completion() {
    let mut r = rig();
    let slot = 1;
    r.d.dispatch(sx_kernel::Request::new("fx.run", Origin::Ui).params(serde_json::json!({ "slot": slot })))
        .unwrap();
    r.d.runtime().unwrap().effects.flush();
    // Recorded order a, b, c; the effect log agrees.
    assert_eq!(logged(slot), ["a", "b", "c"]);
    assert_eq!(r.d.runtime().unwrap().effects.log(), ["a", "b", "c"]);
    // Only effect b completes, with a command that runs as origin Job.
    let done = pump_until(&mut r, 1);
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].origin, Origin::Job);
    assert_eq!(n(&r), 3);
}

#[test]
fn effects_of_a_failed_command_never_run() {
    let mut r = rig();
    let slot = 2;
    let err = r
        .d
        .dispatch(sx_kernel::Request::new("fx.fail", Origin::Ui).params(serde_json::json!({ "slot": slot })))
        .unwrap_err();
    assert!(matches!(err, CommandError::Failed { .. }));
    // Flush so a wrongly started effect would have run by now.
    r.d.runtime().unwrap().effects.flush();
    assert!(logged(slot).is_empty());
}

#[test]
fn effects_a_panicking_effect_posts_its_failure_command() {
    let mut r = rig();
    r.d.dispatch(sx_kernel::Request::new("fx.panic", Origin::Ui))
        .unwrap();
    // The panic is contained; the failure command arrives through the inbox.
    let done = pump_until(&mut r, 1);
    assert_eq!(done.len(), 1);
    assert_eq!(n(&r), 9);
    // The worker survived the panic and still runs effects.
    r.d.dispatch(sx_kernel::Request::new("fx.run", Origin::Ui).params(serde_json::json!({ "slot": 3 })))
        .unwrap();
    r.d.runtime().unwrap().effects.flush();
    assert_eq!(logged(3), ["a", "b", "c"]);
}

#[test]
fn scheduler_timers_fire_in_deadline_order_under_the_fake_clock() {
    let clock = FakeClock::new();
    let scheduler = Scheduler::new(Arc::new(clock.clone()));
    let at = |ms| Duration::from_millis(ms);
    scheduler.schedule(TimerKey("late".into()), at(200), add_req(3));
    scheduler.schedule(TimerKey("first".into()), at(100), add_req(1));
    scheduler.schedule(TimerKey("tie".into()), at(100), add_req(2));
    assert_eq!(scheduler.next_deadline(), Some(at(100)));
    // Nothing is due before the first deadline.
    clock.advance(at(99));
    assert!(scheduler.poll_due().is_empty());
    // Equal deadlines fire in scheduling order.
    clock.advance(at(1));
    let keys: Vec<String> = scheduler.poll_due().into_iter().map(|(k, _)| k.0).collect();
    assert_eq!(keys, ["first", "tie"]);
    // The late one fires once, then the scheduler is empty.
    clock.advance(at(100));
    assert_eq!(scheduler.poll_due().len(), 1);
    assert_eq!(scheduler.pending(), 0);
    assert!(scheduler.poll_due().is_empty());
    assert_eq!(clock.now(), at(200));
}

#[test]
fn scheduler_same_key_replaces_and_cancel_removes() {
    let clock = FakeClock::new();
    let scheduler = Scheduler::new(Arc::new(clock.clone()));
    let key = TimerKey("k".into());
    scheduler.schedule(key.clone(), Duration::from_millis(10), add_req(1));
    // Rescheduling replaces the first timer, so only the second request can fire.
    scheduler.schedule(key.clone(), Duration::from_millis(50), add_req(2));
    assert_eq!(scheduler.pending(), 1);
    clock.advance(Duration::from_millis(10));
    assert!(scheduler.poll_due().is_empty());
    clock.advance(Duration::from_millis(40));
    assert_eq!(scheduler.poll_due()[0].1, add_req(2));
    // Cancelling a timer that is gone reports false.
    scheduler.schedule(key.clone(), Duration::from_millis(5), add_req(3));
    assert!(scheduler.cancel(&key));
    assert!(!scheduler.cancel(&key));
}

#[test]
fn scheduler_timers_requested_by_commands_run_with_origin_timer() {
    let mut r = rig();
    r.d.dispatch(sx_kernel::Request::new("timer.set", Origin::Ui).params(serde_json::json!({ "ms": 100 })))
        .unwrap();
    // One millisecond early: nothing runs.
    r.clock.advance(Duration::from_millis(99));
    assert!(r.d.pump(64).is_empty());
    // At the deadline the command runs once with origin Timer.
    r.clock.advance(Duration::from_millis(1));
    let done = pump_until(&mut r, 1);
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].origin, Origin::Timer);
    assert_eq!(n(&r), 1);
    // A cancelled timer never fires.
    r.d.dispatch(sx_kernel::Request::new("timer.set", Origin::Ui).params(serde_json::json!({ "ms": 10 })))
        .unwrap();
    r.d.dispatch(sx_kernel::Request::new("timer.cancel", Origin::Ui))
        .unwrap();
    r.clock.advance(Duration::from_millis(500));
    assert!(r.d.pump(64).is_empty());
    assert_eq!(n(&r), 1);
}
