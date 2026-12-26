//! The pure task queue: state machine, limit, stop, retry, interaction, persist policy and a proptest.
//! Ported from: `$TS packages/core/test/services/task-service.test.ts` (FS-07-01..04, FS-07-10, F-APP-17).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use proptest::prelude::*;
use serde_json::Value;
use sx_contracts::ids::TaskId;
use sx_feature_tasks::interaction::accepts;
use sx_feature_tasks::model::{
    AwaitKind, Decision, FailKind, NewTask, Outcome, Plan, StepReport, StepSpec, TaskState,
};
use sx_feature_tasks::policy;
use sx_feature_tasks::queue::{Out, PlanFn, Queue, QueueError};

/// Plan evaluation of the tests: fixed lists only; a named plan has no planner.
fn plan_fn(plan: &Plan) -> Result<Vec<StepSpec>, FailKind> {
    match plan {
        Plan::Fixed(steps) => Ok(steps.clone()),
        Plan::Named { .. } => Err(FailKind::MissingPlanner),
    }
}

/// A new task of `kinds` steps.
fn task(kinds: &[&str]) -> NewTask {
    NewTask {
        id: None,
        job: "Job".to_owned(),
        data_type: "image".to_owned(),
        file_name: "a.png".to_owned(),
        plan: Plan::Fixed(kinds.iter().map(|k| StepSpec::new(k)).collect()),
        file_path: None,
        volatile: false,
        recovery_name: None,
        payload: serde_json::json!({ "blob": 1 }),
    }
}

/// The id of the added task.
fn added(outs: &[Out]) -> TaskId {
    outs.iter()
        // Pick the Added output.
        .find_map(|o| if let Out::Added(id) = o { Some(*id) } else { None })
        .expect("an Added output")
}

/// The steps requested by `outs`, as (task, epoch, kind).
fn runs(outs: &[Out]) -> Vec<(TaskId, u64, String)> {
    outs.iter()
        .filter_map(|o| match o {
            Out::Run {
                task, epoch, step, ..
            } => Some((*task, *epoch, step.kind.clone())),
            // Only run requests matter to the callers.
            Out::Added(_)
            | Out::Changed(..)
            | Out::Progress(..)
            | Out::Removed(_)
            | Out::Finished(_)
            | Out::Idle
            | Out::Cancel(_) => None,
        })
        .collect()
}

/// A queue with a limit, plus the add helper.
fn add(q: &mut Queue, kinds: &[&str], now: u64) -> (TaskId, Vec<Out>) {
    let mut p: Box<PlanFn> = Box::new(plan_fn);
    let outs = q.add(task(kinds), &mut *p, now).unwrap();
    (added(&outs), outs)
}

/// Completes a step.
fn done(q: &mut Queue, id: TaskId, epoch: u64, report: StepReport, now: u64) -> Vec<Out> {
    let mut p: Box<PlanFn> = Box::new(plan_fn);
    q.step_done(id, epoch, report, &mut *p, now)
}

/// The state of a task.
fn state(q: &Queue, id: TaskId) -> TaskState {
    q.get(id).unwrap().state
}

/// Covers: [F-TASK-01] [FS-07-01]
#[test]
fn queue_runs_steps_in_order_and_records_times() {
    let mut q = Queue::new(0);
    let (id, outs) = add(&mut q, &["a", "b"], 10);
    // Preparing then Working were announced, and the first step runs.
    let changed = outs.iter().filter(|o| matches!(o, Out::Changed(..))).count();
    assert_eq!(changed, 2);
    let r = runs(&outs);
    assert_eq!(r.iter().map(|x| x.2.as_str()).collect::<Vec<_>>(), ["a"]);
    // The next step runs only after the first reports done.
    let outs = done(&mut q, id, r[0].1, StepReport::done(), 15);
    let r = runs(&outs);
    assert_eq!(r.iter().map(|x| x.2.as_str()).collect::<Vec<_>>(), ["b"]);
    let outs = done(&mut q, id, r[0].1, StepReport::done(), 20);
    assert_eq!(state(&q, id), TaskState::Completed);
    // Completed ends the queue: Finished then Idle.
    assert!(outs.contains(&Out::Finished(id)) && outs.contains(&Out::Idle));
    let rec = q.get(id).unwrap();
    assert_eq!((rec.start_ms, rec.end_ms), (Some(10), Some(20)));
    q.check_invariants().unwrap();
}

/// Covers: [F-TASK-01] [FS-07-01]
#[test]
fn queue_step_error_fails_the_task_with_the_text() {
    let mut q = Queue::new(0);
    let (id, outs) = add(&mut q, &["a", "b"], 0);
    let epoch = runs(&outs)[0].1;
    let outs = done(&mut q, id, epoch, StepReport::fail("boom"), 1);
    assert_eq!(state(&q, id), TaskState::Failed(FailKind::Step));
    assert_eq!(q.get(id).unwrap().errors, ["boom"]);
    // The later step never ran.
    assert!(runs(&outs).is_empty());
}

/// Covers: [F-TASK-01] [FS-07-01]
#[test]
fn queue_missing_planner_fails_the_task() {
    let mut q = Queue::new(0);
    let mut p: Box<PlanFn> = Box::new(plan_fn);
    // A plan nobody registered.
    let mut t = task(&[]);
    t.plan = Plan::Named {
        name: "nope".to_owned(),
        input: Value::Null,
    };
    // The task is added and fails at once.
    let outs = q.add(t, &mut *p, 0).unwrap();
    let id = added(&outs);
    // Failed with the planner kind.
    assert_eq!(state(&q, id), TaskState::Failed(FailKind::MissingPlanner));
}

/// Covers: [F-TASK-01] [FS-07-01]
#[test]
fn queue_quiet_stop_outcome_ends_stopped_without_errors() {
    let mut q = Queue::new(0);
    let (id, outs) = add(&mut q, &["a", "b"], 0);
    // The first step asks to stop quietly.
    let epoch = runs(&outs)[0].1;
    done(&mut q, id, epoch, StepReport::new(Outcome::Stop), 1);
    // Stopped, with no error text.
    assert_eq!(state(&q, id), TaskState::Stopped);
    assert!(q.get(id).unwrap().errors.is_empty());
}

/// Covers: [F-TASK-01] [FS-07-01]
#[test]
fn queue_steps_are_evaluated_when_the_task_starts() {
    let mut q = Queue::new(1);
    let calls = std::cell::Cell::new(0);
    let mut counting = |p: &Plan| {
        calls.set(calls.get() + 1);
        plan_fn(p)
    };
    let first = q.add(task(&["a"]), &mut counting, 0).unwrap();
    q.add(task(&["a"]), &mut counting, 0).unwrap();
    // Only the running task was planned; the queued one waits.
    assert_eq!(calls.get(), 1);
    let id = added(&first);
    let epoch = runs(&first)[0].1;
    q.step_done(id, epoch, StepReport::done(), &mut counting, 1);
    assert_eq!(calls.get(), 2);
}

/// Covers: [F-TASK-01] [PF-09]
#[test]
fn queue_progress_is_announced_once_per_value() {
    let mut q = Queue::new(0);
    let (id, _) = add(&mut q, &["a"], 0);
    let mut seen = Vec::new();
    // 10,10,10,20,20 announces 10 and 20 only.
    for v in [10u8, 10, 10, 20, 20] {
        for o in q.progress(id, v).unwrap() {
            // Collect the announced percentages.
            if let Out::Progress(_, p) = o {
                seen.push(p);
            }
        }
    }
    assert_eq!(seen, [10, 20]);
    // Above 100 clamps.
    let o = q.progress(id, 250).unwrap();
    assert_eq!(o, [Out::Progress(id, 100)]);
    // An unknown task is refused.
    assert_eq!(q.progress(TaskId(999), 1), Err(QueueError::Unknown));
}

/// Covers: [F-TASK-02] [FS-07-02]
#[test]
fn queue_limit_caps_the_running_tasks() {
    // Limit 1, 2 and 0 (unlimited) with four tasks give peaks of 1, 2 and 4.
    for (limit, peak) in [(1usize, 1usize), (2, 2), (0, 4)] {
        let mut q = Queue::new(limit);
        let mut seen = 0;
        // Four tasks arrive; track the most that ran at once.
        for _ in 0..4 {
            add(&mut q, &["a"], 0);
            seen = seen.max(q.active_count());
        }
        assert_eq!(seen, peak, "limit {limit}");
        q.check_invariants().unwrap();
    }
}

/// Covers: [F-TASK-02] [FS-07-02]
#[test]
fn queue_next_task_starts_when_one_finishes_and_failure_is_isolated() {
    let mut q = Queue::new(1);
    let (a, outs_a) = add(&mut q, &["a"], 0);
    let (b, _) = add(&mut q, &["a"], 0);
    assert_eq!(state(&q, b), TaskState::Queued);
    // Task a fails; b starts, and a's failure does not touch b.
    let outs = done(&mut q, a, runs(&outs_a)[0].1, StepReport::fail("x"), 1);
    assert_eq!(state(&q, a), TaskState::Failed(FailKind::Step));
    assert_eq!(state(&q, b), TaskState::Working);
    assert_eq!(runs(&outs).len(), 1);
    assert!(q.get(b).unwrap().errors.is_empty());
}

/// Covers: [F-TASK-03] [FS-07-04]
#[test]
fn queue_stop_queued_task_is_immediate() {
    let mut q = Queue::new(1);
    add(&mut q, &["a"], 0);
    let (b, _) = add(&mut q, &["a"], 0);
    let mut p: Box<PlanFn> = Box::new(plan_fn);
    let outs = q.stop(b, &mut *p, 1).unwrap();
    assert_eq!(state(&q, b), TaskState::Stopped);
    // No job was in flight, so nothing is cancelled.
    assert!(!outs.iter().any(|o| matches!(o, Out::Cancel(_))));
}

/// Covers: [F-TASK-03] [FS-07-04]
#[test]
fn queue_stop_working_task_goes_through_stopping_and_skips_later_steps() {
    let mut q = Queue::new(0);
    let (id, outs) = add(&mut q, &["a", "b"], 0);
    let epoch = runs(&outs)[0].1;
    let mut p: Box<PlanFn> = Box::new(plan_fn);
    let outs = q.stop(id, &mut *p, 1).unwrap();
    assert_eq!(state(&q, id), TaskState::Stopping);
    assert!(outs.contains(&Out::Cancel(id)));
    // A second stop does nothing.
    assert!(q.stop(id, &mut *p, 1).unwrap().is_empty());
    // The step finishes (even "successfully"): the task ends Stopped and step b never runs.
    let outs = done(&mut q, id, epoch, StepReport::done(), 2);
    assert_eq!(state(&q, id), TaskState::Stopped);
    assert!(runs(&outs).is_empty());
    q.check_invariants().unwrap();
}

/// Covers: [F-TASK-03] [FS-07-04]
#[test]
fn queue_stop_during_every_state_and_after_the_end() {
    let mut p: Box<PlanFn> = Box::new(plan_fn);
    // Awaiting: stops at once.
    let mut q = Queue::new(0);
    let (id, outs) = add(&mut q, &["a"], 0);
    done(
        &mut q,
        id,
        runs(&outs)[0].1,
        StepReport::new(Outcome::Await(AwaitKind::Confirm)),
        1,
    );
    assert_eq!(state(&q, id), TaskState::AwaitingUser(AwaitKind::Confirm));
    q.stop(id, &mut *p, 2).unwrap();
    assert_eq!(state(&q, id), TaskState::Stopped);
    // Terminal states: a stop is a no-op.
    assert!(q.stop(id, &mut *p, 3).unwrap().is_empty());
    let (ok, outs) = add(&mut q, &["a"], 0);
    done(&mut q, ok, runs(&outs)[0].1, StepReport::done(), 1);
    assert!(q.stop(ok, &mut *p, 3).unwrap().is_empty());
    assert_eq!(state(&q, ok), TaskState::Completed);
    // Unknown task.
    assert_eq!(q.stop(TaskId(777), &mut *p, 3), Err(QueueError::Unknown));
}

/// Covers: [F-TASK-03] [FS-07-04]
#[test]
fn queue_stop_all_stops_everything() {
    let mut q = Queue::new(1);
    let (a, _) = add(&mut q, &["a"], 0);
    let (b, _) = add(&mut q, &["a"], 0);
    let mut p: Box<PlanFn> = Box::new(plan_fn);
    // Stop everything: the runner stops, the queued one ends at once.
    q.stop_all(&mut *p, 1);
    assert_eq!(state(&q, a), TaskState::Stopping);
    assert_eq!(state(&q, b), TaskState::Stopped);
    q.check_invariants().unwrap();
}

/// Covers: [F-TASK-03] [FS-07-10]
#[test]
fn queue_remove_stops_and_forgets_and_ignores_the_late_completion() {
    let mut q = Queue::new(0);
    let (id, outs) = add(&mut q, &["a"], 0);
    let epoch = runs(&outs)[0].1;
    let mut p: Box<PlanFn> = Box::new(plan_fn);
    let outs = q.remove(id, &mut *p, 1).unwrap();
    assert!(outs.contains(&Out::Cancel(id)) && outs.contains(&Out::Removed(id)));
    assert!(q.get(id).is_none());
    // The running step ends later: nothing happens.
    assert!(done(&mut q, id, epoch, StepReport::done(), 2).is_empty());
    assert_eq!(q.remove(id, &mut *p, 3), Err(QueueError::Unknown));
}

/// Covers: [F-TASK-03]
#[test]
fn queue_clear_keeps_working_and_queued_tasks() {
    let mut q = Queue::new(1);
    let (a, outs) = add(&mut q, &["a"], 0);
    let (b, _) = add(&mut q, &["a"], 0);
    let (c, _) = add(&mut q, &["a"], 0);
    let mut p: Box<PlanFn> = Box::new(plan_fn);
    // The third task ends; the runner and the waiting one stay.
    q.stop(c, &mut *p, 1).unwrap();
    let outs = q.clear(&mut *p, 2).into_iter().chain(outs).collect::<Vec<_>>();
    // Only the ended task is gone.
    assert!(q.get(c).is_none() && q.get(a).is_some() && q.get(b).is_some());
    assert!(outs.contains(&Out::Removed(c)));
}

/// Covers: [F-TASK-03]
#[test]
fn queue_retry_resumes_the_failed_step_and_resets_errors() {
    let mut q = Queue::new(0);
    let (id, outs) = add(&mut q, &["a", "b"], 0);
    let o = done(&mut q, id, runs(&outs)[0].1, StepReport::done(), 1);
    let stale = runs(&o)[0].1;
    done(&mut q, id, stale, StepReport::fail("net"), 2);
    assert_eq!(state(&q, id), TaskState::Failed(FailKind::Step));
    let mut p: Box<PlanFn> = Box::new(plan_fn);
    let outs = q.retry(id, &mut *p, 3).unwrap();
    // The failed step b runs again, with a fresh epoch, and the error is gone.
    let r = runs(&outs);
    assert_eq!(r[0].2, "b");
    assert!(r[0].1 > stale);
    assert!(q.get(id).unwrap().errors.is_empty());
    assert_eq!(q.get(id).unwrap().retries, 1);
    // The completion of the old run is ignored.
    assert!(done(&mut q, id, stale, StepReport::done(), 4).is_empty());
    done(&mut q, id, r[0].1, StepReport::done(), 5);
    assert_eq!(state(&q, id), TaskState::Completed);
    // Completed tasks do not retry; neither do running ones.
    assert_eq!(q.retry(id, &mut *p, 6), Err(QueueError::NotRetryable));
}

/// Covers: [F-TASK-03]
#[test]
fn queue_retry_after_a_stop_runs_again() {
    let mut q = Queue::new(0);
    let (id, outs) = add(&mut q, &["a"], 0);
    done(&mut q, id, runs(&outs)[0].1, StepReport::new(Outcome::Stop), 1);
    let mut p: Box<PlanFn> = Box::new(plan_fn);
    // Retrying a stopped task runs its step again.
    let outs = q.retry(id, &mut *p, 2).unwrap();
    assert_eq!(runs(&outs).len(), 1);
    // The stop flag is cleared for the new run.
    assert!(!q.get(id).unwrap().stop_requested);
    q.check_invariants().unwrap();
}

/// Covers: [F-TASK-01] [F-APP-17]
#[test]
fn queue_empty_operations_announce_nothing_and_idle_fires_on_drain() {
    let mut q = Queue::new(0);
    let mut p: Box<PlanFn> = Box::new(plan_fn);
    // An empty queue: stop-all, clear and a limit change are silent.
    assert!(q.stop_all(&mut *p, 0).is_empty());
    assert!(q.clear(&mut *p, 0).is_empty());
    assert!(q.set_limit(3, &mut *p, 0).is_empty());
    // Adding does not report idle; draining does, once.
    let (a, outs) = add(&mut q, &["a"], 0);
    assert!(!outs.contains(&Out::Idle));
    let (b, outs_b) = add(&mut q, &["a"], 0);
    let o = done(&mut q, a, runs(&outs)[0].1, StepReport::done(), 1);
    assert!(!o.contains(&Out::Idle));
    let o = done(&mut q, b, runs(&outs_b)[0].1, StepReport::done(), 2);
    assert_eq!(o.iter().filter(|x| **x == Out::Idle).count(), 1);
}

/// Covers: [F-TASK-05] [RF-16]
#[test]
fn queue_payload_is_released_after_completion_and_kept_for_retry() {
    let mut q = Queue::new(0);
    let (ok, outs) = add(&mut q, &["a"], 0);
    // A completed task lets go of its payload.
    done(&mut q, ok, runs(&outs)[0].1, StepReport::done(), 1);
    assert_eq!(q.get(ok).unwrap().payload, Value::Null);
    let (bad, outs) = add(&mut q, &["a"], 0);
    // A failed one keeps it for the retry.
    done(&mut q, bad, runs(&outs)[0].1, StepReport::fail("x"), 1);
    assert_ne!(q.get(bad).unwrap().payload, Value::Null);
}

/// Covers: [F-TASK-01] [FS-07-01]
#[test]
fn queue_a_promised_url_forgives_soft_errors() {
    let mut q = Queue::new(0);
    let (id, outs) = add(&mut q, &["a"], 0);
    let mut report = StepReport::done();
    // A soft error plus a promised, delivered URL.
    report.errors.push("thumb failed".to_owned());
    report.patch.url = Some("https://x/a".to_owned());
    report.patch.url_expected = Some(true);
    done(&mut q, id, runs(&outs)[0].1, report, 1);
    // The error is forgiven.
    assert_eq!(state(&q, id), TaskState::Completed);
    // Without a URL the same error fails the task.
    let (id, outs) = add(&mut q, &["a"], 0);
    let mut report = StepReport::done();
    report.errors.push("e".to_owned());
    done(&mut q, id, runs(&outs)[0].1, report, 1);
    assert_eq!(state(&q, id), TaskState::Failed(FailKind::Step));
}

/// Covers: [F-TASK-01] [FS-07-01]
#[test]
fn queue_duplicate_supplied_id_is_refused_and_ids_stay_above() {
    let mut q = Queue::new(0);
    let mut p: Box<PlanFn> = Box::new(plan_fn);
    let mut t = task(&["a"]);
    t.id = Some(40);
    q.add(t.clone(), &mut *p, 0).unwrap();
    assert_eq!(q.add(t, &mut *p, 0), Err(QueueError::Duplicate));
    // An allocated id follows the highest supplied one.
    let (id, _) = add(&mut q, &["a"], 0);
    assert_eq!(id, TaskId(41));
}

/// Covers: [F-TASK-01] [FS-07-01]
#[test]
fn interaction_answers_validate_by_question_and_cancel_stops() {
    let mut q = Queue::new(0);
    let (id, outs) = add(&mut q, &["a"], 0);
    let epoch = runs(&outs)[0].1;
    let mut p: Box<PlanFn> = Box::new(plan_fn);
    // Not paused yet.
    assert_eq!(
        q.answer(id, Decision::Accept, &mut *p, 1),
        Err(QueueError::NotAwaiting)
    );
    done(
        &mut q,
        id,
        epoch,
        StepReport::new(Outcome::Await(AwaitKind::SavePath)),
        1,
    );
    // A pick does not answer a save dialog; a path does.
    assert_eq!(
        q.answer(id, Decision::Choice("x".into()), &mut *p, 2),
        Err(QueueError::BadAnswer)
    );
    let outs = q
        .answer(id, Decision::Path("/s/a.png".into()), &mut *p, 2)
        .unwrap();
    // The paused step runs again and receives the answer.
    let answered = outs.iter().any(|o| {
        matches!(
            o,
            Out::Run {
                answer: Some(Decision::Path(_)),
                ..
            }
        )
    });
    assert!(answered);
    // A second paused question closed with Cancel stops the task.
    let epoch = runs(&outs)[0].1;
    done(
        &mut q,
        id,
        epoch,
        StepReport::new(Outcome::Await(AwaitKind::Confirm)),
        3,
    );
    q.answer(id, Decision::Cancel, &mut *p, 4).unwrap();
    assert_eq!(state(&q, id), TaskState::Stopped);
    assert!(q.get(id).unwrap().errors.is_empty());
}

/// Covers: [F-TASK-01]
#[test]
fn interaction_accepts_table() {
    assert!(accepts(AwaitKind::QuickTask, &Decision::Choice("x".into())));
    assert!(accepts(AwaitKind::FileExists, &Decision::Choice("x".into())));
    assert!(!accepts(AwaitKind::Confirm, &Decision::Choice("x".into())));
    assert!(accepts(AwaitKind::SavePath, &Decision::Path("p".into())));
    assert!(!accepts(AwaitKind::Editor, &Decision::Path("p".into())));
    // Cancel closes every kind of question.
    assert!(accepts(AwaitKind::Editor, &Decision::Cancel));
}

/// Covers: [F-TASK-01]
#[test]
fn queue_persist_policy_inserts_the_recovery_step_and_guards_risky_steps() {
    // A volatile image about to upload gets the persist step first.
    let steps = vec![StepSpec::new("upload")];
    let out = policy::ensure_persisted(steps.clone(), true);
    assert_eq!(
        out.iter().map(|s| s.kind.as_str()).collect::<Vec<_>>(),
        ["persist-recovery", "upload"]
    );
    // Not volatile, or already saved: unchanged.
    assert_eq!(policy::ensure_persisted(steps, false).len(), 1);
    let saved = vec![StepSpec::new("save-file"), StepSpec::new("upload")];
    assert_eq!(policy::ensure_persisted(saved, true).len(), 2);
    // The beautify window waits for the user like the editor does, so the capture is safe before it opens.
    let out = policy::ensure_persisted(vec![StepSpec::new("beautify")], true);
    assert_eq!(out[0].kind, "persist-recovery");
    assert!(!policy::may_run("beautify", true, false, false));
    // The user may cancel the save dialog, so it does not count as a save: the upload still gets its safety copy.
    let asked = vec![StepSpec::new("save-with-dialog"), StepSpec::new("upload")];
    let out = policy::ensure_persisted(asked, true);
    assert_eq!(
        out.iter().map(|s| s.kind.as_str()).collect::<Vec<_>>(),
        ["save-with-dialog", "persist-recovery", "upload"]
    );
    // The runtime guard refuses a risky step on memory-only data.
    assert!(!policy::may_run("upload", true, false, false));
    assert!(policy::may_run("upload", true, true, false));
    assert!(policy::may_run("save-file", true, false, false));
    // A queue task that skips the planner's insertion (persist already marked) runs.
    let mut q = Queue::new(0);
    let mut t = task(&["upload"]);
    t.volatile = true;
    let mut p: Box<PlanFn> = Box::new(plan_fn);
    let outs = q.add(t, &mut *p, 0).unwrap();
    // The first step requested is the persist step, never the upload.
    assert_eq!(runs(&outs)[0].2, "persist-recovery");
}

/// Covers: [F-TASK-01]
#[test]
fn queue_guard_refuses_a_risky_step_when_the_persist_step_did_not_persist() {
    let mut p: Box<PlanFn> = Box::new(plan_fn);
    let volatile_upload = || {
        let mut t = task(&["upload"]);
        t.volatile = true;
        t
    };
    // A persist step that reports Done without saving anything must not unlock the upload.
    let mut q = Queue::new(0);
    let id = added(&q.add(volatile_upload(), &mut *p, 0).unwrap());
    let epoch = q.get(id).unwrap().epoch;
    let outs = done(&mut q, id, epoch, StepReport::done(), 1);
    assert_eq!(state(&q, id), TaskState::Failed(FailKind::Policy));
    assert!(runs(&outs).is_empty());
    assert!(
        q.get(id)
            .unwrap()
            .errors
            .iter()
            .any(|e| e == "tasks.persist_first")
    );
    // The same step that reports the capture persisted lets the upload run.
    let id = added(&q.add(volatile_upload(), &mut *p, 0).unwrap());
    let epoch = q.get(id).unwrap().epoch;
    let mut report = StepReport::done();
    report.patch.persisted = Some(true);
    let outs = done(&mut q, id, epoch, report, 2);
    assert_eq!(runs(&outs)[0].2, "upload");
}

/// One random operation on the queue.
#[derive(Clone, Debug)]
enum Op {
    Add(u8),
    Done(usize, u8),
    Stop(usize),
    StopAll,
    Retry(usize),
    Remove(usize),
    Clear,
    Answer(usize, u8),
    Progress(usize, u8),
    StaleDone(usize),
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        (0u8..4).prop_map(Op::Add),
        (any::<usize>(), 0u8..6).prop_map(|(i, k)| Op::Done(i, k)),
        any::<usize>().prop_map(Op::Stop),
        Just(Op::StopAll),
        any::<usize>().prop_map(Op::Retry),
        any::<usize>().prop_map(Op::Remove),
        Just(Op::Clear),
        (any::<usize>(), 0u8..4).prop_map(|(i, k)| Op::Answer(i, k)),
        (any::<usize>(), any::<u8>()).prop_map(|(i, p)| Op::Progress(i, p)),
        any::<usize>().prop_map(Op::StaleDone),
    ]
}

/// The report a random outcome kind stands for.
fn report(kind: u8) -> StepReport {
    match kind {
        0 | 1 => StepReport::done(),
        2 => StepReport::fail("e"),
        3 => StepReport::new(Outcome::Stop),
        4 => StepReport::new(Outcome::Await(AwaitKind::Confirm)),
        _ => StepReport::new(Outcome::Await(AwaitKind::SavePath)),
    }
}

proptest! {
    /// Covers: [F-TASK-01] [F-TASK-02] [F-TASK-03]
    #[test]
    fn queue_invariants_hold_under_random_operations(
        limit in 0usize..4,
        ops in proptest::collection::vec(op(), 1..80),
    ) {
        let mut q = Queue::new(limit);
        let mut p: Box<PlanFn> = Box::new(plan_fn);
        // Steps currently requested and not yet reported: (task, epoch).
        let mut pending: Vec<(TaskId, u64)> = Vec::new();
        let mut now = 0u64;
        for op in ops {
            now += 1;
            let ids: Vec<TaskId> = q.records.iter().map(|r| r.id).collect();
            let pick = |i: usize| ids.get(i % ids.len().max(1)).copied();
            let outs = match op {
                Op::Add(n) => {
                    let kinds: Vec<&str> = ["a", "b", "c"][..n.min(3) as usize].to_vec();
                    q.add(task(&kinds), &mut *p, now).unwrap_or_default()
                }
                Op::Done(i, k) => match pending.get(i % pending.len().max(1)).copied() {
                    Some((id, epoch)) => q.step_done(id, epoch, report(k), &mut *p, now),
                    None => Vec::new(),
                },
                Op::StaleDone(i) => match pick(i) {
                    // Epoch 0 is never current, so this must change nothing.
                    Some(id) => {
                        let before = q.records.len();
                        let o = q.step_done(id, 0, StepReport::done(), &mut *p, now);
                        prop_assert!(o.is_empty() && q.records.len() == before);
                        o
                    }
                    None => Vec::new(),
                },
                Op::Stop(i) => pick(i).and_then(|id| q.stop(id, &mut *p, now).ok()).unwrap_or_default(),
                Op::StopAll => q.stop_all(&mut *p, now),
                Op::Retry(i) => pick(i).and_then(|id| q.retry(id, &mut *p, now).ok()).unwrap_or_default(),
                Op::Remove(i) => pick(i).and_then(|id| q.remove(id, &mut *p, now).ok()).unwrap_or_default(),
                Op::Clear => q.clear(&mut *p, now),
                Op::Answer(i, k) => {
                    let d = match k { 0 => Decision::Accept, 1 => Decision::Cancel, 2 => Decision::Path("p".into()), _ => Decision::Choice("c".into()) };
                    pick(i).and_then(|id| q.answer(id, d, &mut *p, now).ok()).unwrap_or_default()
                }
                Op::Progress(i, v) => pick(i).and_then(|id| q.progress(id, v).ok()).unwrap_or_default(),
            };
            // Track the steps this call requested; drop those of tasks that no longer exist.
            pending.extend(runs(&outs).into_iter().map(|(id, e, _)| (id, e)));
            pending.retain(|(id, e)| q.get(*id).is_some_and(|r| r.in_flight && r.epoch == *e));
            prop_assert_eq!(q.check_invariants(), Ok(()));
        }
    }
}
