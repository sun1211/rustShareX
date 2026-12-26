//! The pure task queue: a state machine with no kernel, clock or OS in it, so tests and proptest can drive it
//! directly. The commands translate its [`Out`] values into jobs, events and effects.
//!
//! Original: `TaskManager` (`StartTask`, `StopAll`, queue pump, `UploadLimit`). Ported from: `$TS packages/core/src/
//! services/task-service/task-service.ts`.

use crate::interaction;
use crate::model::{
    AwaitKind, Decision, FailKind, NewTask, Outcome, Patch, Plan, ResultInfo, StepReport, StepSpec,
    TaskRecord, TaskState,
};
use crate::pipeline::plan_job;
use crate::policy;
use serde_json::Value;
use sx_contracts::ids::TaskId;
use sx_pipeline_plan::TaskJob;

/// Translation key of the error added when the persist-before-risk guard refuses a step.
pub const PERSIST_FIRST_KEY: &str = "tasks.persist_first";
/// Translation key of the error added when no executor exists for a step.
pub const MISSING_EXECUTOR_KEY: &str = "tasks.missing_executor";
/// Translation key of the error added when no planner exists for a plan.
pub const MISSING_PLANNER_KEY: &str = "tasks.missing_planner";

/// The status text of a task that is preparing (a capture or a text task).
const STATUS_PREPARING: &str = "Preparing";
/// The status text of a task that is starting (a file, URL or download upload).
const STATUS_STARTING: &str = "Starting";

/// What the queue asks its driver to do or announce.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    /// A task was added.
    Added(TaskId),
    /// A task changed state (the state it changed to, since later steps of the same call may change it again).
    Changed(TaskId, TaskState),
    /// A task's progress changed (only emitted when the value differs).
    Progress(TaskId, u8),
    /// A task was removed.
    Removed(TaskId),
    /// A task reached Completed, Failed or Stopped.
    Finished(TaskId),
    /// The queue drained: nothing queued, nothing active.
    Idle,
    /// Run a step as a job.
    Run {
        /// The task.
        task: TaskId,
        /// Guards against a stale completion.
        epoch: u64,
        /// The step.
        step: StepSpec,
        /// Answer for a step that paused.
        answer: Option<Decision>,
        /// Executor payload.
        payload: Value,
        /// Local file of the task.
        file_path: Option<String>,
        /// True once the capture is on the disk.
        persisted: bool,
    },
    /// Cancel the running step's token.
    Cancel(TaskId),
}

/// Why a queue call was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueError {
    /// No such task.
    Unknown,
    /// The id is already used.
    Duplicate,
    /// The task is not waiting for an answer.
    NotAwaiting,
    /// The answer does not fit the question.
    BadAnswer,
    /// Only Failed and Stopped tasks retry.
    NotRetryable,
}

/// Evaluates a plan when a task starts; `Err` fails the task.
pub type PlanFn<'a> = dyn FnMut(&Plan) -> Result<Vec<StepSpec>, FailKind> + 'a;

/// The queue.
#[derive(Clone, Debug, Default)]
pub struct Queue {
    /// Tasks in creation order.
    pub records: Vec<TaskRecord>,
    /// Next id to allocate.
    pub next_id: u64,
    /// Most tasks active at once; 0 means no limit (original: `UploadLimit`).
    pub limit: usize,
}

impl Queue {
    /// An empty queue with the given limit.
    pub fn new(limit: usize) -> Self {
        Self {
            records: Vec::new(),
            next_id: 1,
            limit,
        }
    }

    /// The record of `id`.
    pub fn get(&self, id: TaskId) -> Option<&TaskRecord> {
        self.records.iter().find(|r| r.id == id)
    }

    /// Index of `id`.
    fn index(&self, id: TaskId) -> Option<usize> {
        self.records.iter().position(|r| r.id == id)
    }

    /// Tasks holding a slot.
    pub fn active_count(&self) -> usize {
        self.records.iter().filter(|r| r.state.is_active()).count()
    }

    /// Nothing queued and nothing active.
    pub fn is_idle(&self) -> bool {
        self.records.iter().all(|r| r.state.is_terminal())
    }

    /// Changes the state and announces it.
    fn set_state(&mut self, i: usize, state: TaskState, out: &mut Vec<Out>) {
        // An unchanged state announces nothing.
        if self.records[i].state != state {
            self.records[i].state = state;
            out.push(Out::Changed(self.records[i].id, state));
        }
    }

    /// Adds a task and starts what the limit allows.
    pub fn add(&mut self, new: NewTask, plan: &mut PlanFn, now: u64) -> Result<Vec<Out>, QueueError> {
        let mut out = Vec::new();
        // A supplied id must be free; an allocated one never collides.
        let id = match new.id {
            Some(raw) if self.get(TaskId(raw)).is_some() => return Err(QueueError::Duplicate),
            Some(raw) => raw,
            None => self.next_id,
        };
        // Later ids stay above every id seen.
        self.next_id = self.next_id.max(id.saturating_add(1));
        let has_file = new.file_path.is_some();
        self.records.push(TaskRecord {
            id: TaskId(id),
            job: new.job,
            data_type: new.data_type,
            file_name: new.file_name,
            plan: new.plan,
            steps: None,
            cursor: 0,
            state: TaskState::Queued,
            epoch: 0,
            in_flight: false,
            retries: 0,
            stop_requested: false,
            errors: Vec::new(),
            progress: 0,
            status_text: String::new(),
            start_path: new.file_path.clone(),
            file_path: new.file_path,
            // A task with a file is never only in memory.
            volatile: new.volatile && !has_file,
            persisted: false,
            recovery_name: new.recovery_name,
            url_expected: false,
            result: ResultInfo::default(),
            answer: None,
            question: None,
            payload: new.payload,
            start_ms: None,
            end_ms: None,
        });
        out.push(Out::Added(TaskId(id)));
        self.settle(plan, now, &mut out);
        Ok(out)
    }

    /// Starts queued tasks while slots are free, then announces a drained queue when something just finished.
    fn settle(&mut self, plan: &mut PlanFn, now: u64, out: &mut Vec<Out>) {
        // Start in creation order while the limit allows.
        while let Some(i) = self.next_startable() {
            self.start(i, plan, now, out);
        }
        // Report idle once, when this call finished or removed something and nothing is left.
        let freed = out
            .iter()
            .any(|o| matches!(o, Out::Finished(_) | Out::Removed(_)));
        // Announce idle only once per call.
        if freed && self.is_idle() && !out.contains(&Out::Idle) {
            out.push(Out::Idle);
        }
    }

    /// The first queued task if a slot is free.
    fn next_startable(&self) -> Option<usize> {
        // A limit of 0 is unlimited.
        if self.limit != 0 && self.active_count() >= self.limit {
            return None;
        }
        self.records.iter().position(|r| r.state == TaskState::Queued)
    }

    /// Evaluates the plan and runs the first step.
    fn start(&mut self, i: usize, plan: &mut PlanFn, now: u64, out: &mut Vec<Out>) {
        self.set_state(i, TaskState::Preparing, out);
        self.records[i].start_ms.get_or_insert(now);
        // The first status text is the original's (`$TS` task-service `run`): "Preparing" for jobs and text uploads,
        // "Starting" for every other upload; a step that reports its own text replaces it
        self.records[i].status_text = match plan_job(&self.records[i]) {
            TaskJob::Job | TaskJob::TextUpload => STATUS_PREPARING,
            TaskJob::DataUpload
            | TaskJob::FileUpload
            | TaskJob::ShortenUrl
            | TaskJob::ShareUrl
            | TaskJob::Download
            | TaskJob::DownloadUpload => STATUS_STARTING,
        }
        .to_owned();
        // Steps are evaluated now, not when the task was added.
        // A retried task keeps its steps; a fresh one asks the planner.
        let evaluated = match self.records[i].steps.clone() {
            Some(steps) => Ok(steps),
            None => plan(&self.records[i].plan),
        };
        // Either run the first step or fail the task.
        match evaluated {
            Ok(steps) => {
                let volatile = self.records[i].volatile && !self.records[i].persisted;
                // Volatile data gets its persist step before the first risky one.
                self.records[i].steps = Some(policy::ensure_persisted(steps, volatile));
                self.advance(i, now, out);
            }
            Err(kind) => {
                // A plan nobody can evaluate fails the task.
                self.records[i].errors.push(MISSING_PLANNER_KEY.to_owned());
                self.finalize(i, Some(kind), now, out);
            }
        }
    }

    /// Runs the next step, or finishes the task.
    fn advance(&mut self, i: usize, now: u64, out: &mut Vec<Out>) {
        // A stop wins over any further step.
        if self.records[i].stop_requested {
            self.finalize(i, None, now, out);
            return;
        }
        let rec = &self.records[i];
        let steps = rec.steps.clone().unwrap_or_default();
        // No step left: the task is done.
        let Some(step) = steps.get(rec.cursor).cloned() else {
            self.finalize(i, None, now, out);
            return;
        };
        // The persist-before-risk guard: refuse instead of risking the capture.
        if !policy::may_run(&step.kind, rec.volatile, rec.persisted, rec.file_path.is_some()) {
            // A planned save that was skipped wrote nothing: write the recovery copy first, then come back to this step.
            // Only once, so a persist step that saved nothing still ends in the refusal below.
            if !steps[..rec.cursor].iter().any(|s| s.kind == policy::PERSIST_STEP) {
                let mut steps = steps;
                steps.insert(rec.cursor, StepSpec::new(policy::PERSIST_STEP));
                let persist = steps[rec.cursor].clone();
                self.records[i].steps = Some(steps);
                self.request_step(i, persist, out);
                // The risky step runs once the copy is written.
                return;
            }
            self.records[i].errors.push(PERSIST_FIRST_KEY.to_owned());
            self.finalize(i, Some(FailKind::Policy), now, out);
            // The step never runs.
            return;
        }
        self.request_step(i, step, out);
    }

    /// Marks the step as running and asks the driver to run it.
    fn request_step(&mut self, i: usize, step: StepSpec, out: &mut Vec<Out>) {
        self.set_state(i, TaskState::Working, out);
        let rec = &mut self.records[i];
        // A new epoch makes the completions of older runs stale.
        rec.epoch += 1;
        rec.in_flight = true;
        // The answer is handed to this run once.
        out.push(Out::Run {
            task: rec.id,
            epoch: rec.epoch,
            step,
            answer: rec.answer.take(),
            payload: rec.payload.clone(),
            file_path: rec.file_path.clone(),
            persisted: rec.persisted,
        });
    }

    /// Ends the task: Stopped after a stop, Failed after an error, else Completed.
    fn finalize(&mut self, i: usize, fail: Option<FailKind>, now: u64, out: &mut Vec<Out>) {
        let rec = &mut self.records[i];
        rec.in_flight = false;
        rec.end_ms = Some(now);
        // The start text says nothing about a task that ended: the row then shows its state (a text a step reported stays)
        if rec.status_text == STATUS_PREPARING || rec.status_text == STATUS_STARTING {
            rec.status_text.clear();
        }
        // A promised URL forgives the other errors, as in the original.
        let has_url = rec.result.url.as_deref().is_some_and(|u| !u.is_empty());
        let soft_error = !rec.errors.is_empty() && !(rec.url_expected && has_url);
        // The final state: a stop wins, then a failure, then soft errors.
        let state = if rec.stop_requested {
            TaskState::Stopped
        } else if let Some(kind) = fail {
            TaskState::Failed(kind)
        } else if soft_error {
            // A retry reruns the task, since no single step failed.
            rec.cursor = 0;
            TaskState::Failed(FailKind::Step)
        } else {
            TaskState::Completed
        };
        // The payload is released after completion; failures keep it for a retry.
        if state == TaskState::Completed {
            rec.payload = Value::Null;
        }
        // Announce the end after the state change.
        let id = rec.id;
        self.set_state(i, state, out);
        out.push(Out::Finished(id));
    }

    /// Applies a step's patch to its record.
    fn apply(rec: &mut TaskRecord, report: &StepReport) {
        let p: &Patch = &report.patch;
        // Each field overwrites only when the step set it.
        // The file the task now works on.
        if let Some(v) = &p.file_path {
            rec.file_path = Some(v.clone());
        }
        // Whether the capture is now safe on disk.
        if let Some(v) = p.persisted {
            rec.persisted = v;
        }
        // The recovery file's name.
        if let Some(v) = &p.recovery_name {
            rec.recovery_name = Some(v.clone());
        }
        // The display name.
        if let Some(v) = &p.file_name {
            rec.file_name = v.clone();
        }
        // The upload result URLs follow.
        if let Some(v) = &p.url {
            rec.result.url = Some(v.clone());
        }
        // The file a paused step asks about.
        if let Some(v) = &p.question {
            rec.question = Some(v.clone());
        }
        // What the window of a paused step shows travels in the payload, where the windows read it.
        if let Some(v) = &p.dialog {
            // A payload that is not an object (a task made by hand) becomes one so the dialog has a place.
            if !rec.payload.is_object() {
                rec.payload = Value::Object(serde_json::Map::new());
            }
            rec.payload["dialog"] = v.clone();
        }
        // The steps behind this one, decided by the step itself (the cursor still points at this step).
        if let Some(rest) = &p.rest
            && let Some(steps) = rec.steps.as_mut()
        {
            steps.truncate(rec.cursor + 1);
            steps.extend(rest.iter().cloned());
        }
        // The shortened link.
        if let Some(v) = &p.shortened_url {
            rec.result.shortened_url = Some(v.clone());
        }
        // The thumbnail link.
        if let Some(v) = &p.thumbnail_url {
            rec.result.thumbnail_url = Some(v.clone());
        }
        // The deletion link.
        if let Some(v) = &p.deletion_url {
            rec.result.deletion_url = Some(v.clone());
        }
        // The local thumbnail.
        if let Some(v) = &p.thumbnail_path {
            rec.result.thumbnail_path = Some(v.clone());
        }
        // The destination host.
        if let Some(v) = &p.host {
            rec.result.host = Some(v.clone());
        }
        // The destination's response text.
        if let Some(v) = &p.response {
            rec.result.response = Some(v.clone());
        }
        // The status, the address and the headers of that response (a patch without them leaves the earlier ones).
        if p.response_status.is_some() {
            rec.result.response_status = p.response_status;
        }
        // The address the response came from.
        if let Some(v) = &p.response_url {
            rec.result.response_url = Some(v.clone());
        }
        // The headers of the response.
        if !p.response_headers.is_empty() {
            rec.result.response_headers.clone_from(&p.response_headers);
        }
        // Whether the after-upload window opens.
        if let Some(v) = p.show_window {
            rec.result.show_window = v;
        }
        // Whether that window closes by itself.
        if let Some(v) = p.auto_close_window {
            rec.result.auto_close_window = v;
        }
        // What the after-upload window draws beside the URL: the picture's size and the user's clipboard formats.
        if let Some(v) = p.image_size {
            rec.result.image_size = Some(v);
        }
        // The Custom rows' formats.
        if let Some(v) = &p.custom_formats {
            rec.result.custom_formats = v.clone();
        }
        // Whether a URL is promised.
        if let Some(v) = p.url_expected {
            rec.url_expected = v;
        }
        // The status line.
        if let Some(t) = &report.status_text {
            rec.status_text = t.clone();
        }
        // Errors accumulate across steps.
        rec.errors.extend(report.errors.iter().cloned());
    }

    /// A step job finished. A completion with an unknown task or an old epoch is ignored.
    pub fn step_done(
        &mut self,
        task: TaskId,
        epoch: u64,
        report: StepReport,
        plan: &mut PlanFn,
        now: u64,
    ) -> Vec<Out> {
        let mut out = Vec::new();
        // Removed tasks and stale completions change nothing.
        let Some(i) = self.index(task) else {
            return out;
        };
        // A completion of an old run is ignored.
        if !self.records[i].in_flight || self.records[i].epoch != epoch {
            // Nothing changes.
            return out;
        }
        self.records[i].in_flight = false;
        Self::apply(&mut self.records[i], &report);
        // Progress shows when the step reported a new value.
        if let Some(p) = report.progress {
            self.set_progress(i, p, &mut out);
        }
        // What happens next depends on the step's outcome.
        match report.outcome {
            // Next step (the advance itself honours a pending stop).
            Outcome::Done => {
                self.records[i].cursor += 1;
                self.advance(i, now, &mut out);
            }
            // A quiet stop.
            Outcome::Stop => {
                self.records[i].stop_requested = true;
                self.finalize(i, None, now, &mut out);
            }
            // A stop that arrived meanwhile wins; otherwise wait for the user.
            Outcome::Await(kind) => {
                // A stop that arrived meanwhile wins.
                if self.records[i].stop_requested {
                    self.finalize(i, None, now, &mut out);
                } else {
                    self.set_state(i, TaskState::AwaitingUser(kind), &mut out);
                }
            }
            // The step failed: keep the cursor so a retry resumes here.
            Outcome::Fail(kind, text) => {
                self.records[i].errors.push(text);
                self.finalize(i, Some(kind), now, &mut out);
            }
        }
        self.settle(plan, now, &mut out);
        out
    }

    /// Sets the progress, announcing only a changed value (PF-09).
    fn set_progress(&mut self, i: usize, value: u8, out: &mut Vec<Out>) {
        let value = value.min(100);
        // The same value twice is announced once.
        if self.records[i].progress != value {
            self.records[i].progress = value;
            out.push(Out::Progress(self.records[i].id, value));
        }
    }

    /// A live progress report from a step.
    pub fn progress(&mut self, task: TaskId, value: u8) -> Result<Vec<Out>, QueueError> {
        let i = self.index(task).ok_or(QueueError::Unknown)?;
        let mut out = Vec::new();
        // Only a task that still runs shows progress.
        if self.records[i].state.is_active() {
            self.set_progress(i, value, &mut out);
        }
        Ok(out)
    }

    /// The user answers a paused task.
    pub fn answer(
        &mut self,
        task: TaskId,
        decision: Decision,
        plan: &mut PlanFn,
        now: u64,
    ) -> Result<Vec<Out>, QueueError> {
        let i = self.index(task).ok_or(QueueError::Unknown)?;
        // Only a paused task takes an answer, and only one that fits the question.
        let TaskState::AwaitingUser(kind) = self.records[i].state else {
            // Any other state has no question.
            return Err(QueueError::NotAwaiting);
        };
        // The answer must fit the question.
        if !interaction::accepts(kind, &decision) {
            // The task keeps waiting.
            return Err(QueueError::BadAnswer);
        }
        let mut out = Vec::new();
        // Cancel ends the task; anything else resumes it.
        if decision == Decision::Cancel && self.asks_before_start(i) {
            // The capture was never accepted ($TS `runImageTask` returns before it adds a task): nothing is kept, the
            // task list never shows it and nothing is announced as finished.
            let id = self.records[i].id;
            self.records.remove(i);
            out.push(Out::Removed(id));
        } else if decision == Decision::Cancel {
            // Closing the dialog stops the task.
            self.records[i].stop_requested = true;
            self.finalize(i, None, now, &mut out);
        } else {
            // The paused step runs again with the answer.
            let steps = self.records[i].steps.clone().unwrap_or_default();
            self.records[i].answer = Some(decision);
            // The paused step is still at the cursor.
            match steps.get(self.records[i].cursor).cloned() {
                Some(step) => self.request_step(i, step, &mut out),
                None => self.finalize(i, None, now, &mut out),
            }
        }
        self.settle(plan, now, &mut out);
        Ok(out)
    }

    /// True when the step the task waits at is one of the questions in front of the task's work.
    fn asks_before_start(&self, i: usize) -> bool {
        let rec = &self.records[i];
        // The paused step is the one at the cursor
        rec.steps
            .as_ref()
            .and_then(|steps| steps.get(rec.cursor))
            .is_some_and(|step| policy::drops_on_cancel(&step.kind))
    }

    /// Stops one task.
    pub fn stop(&mut self, task: TaskId, plan: &mut PlanFn, now: u64) -> Result<Vec<Out>, QueueError> {
        let i = self.index(task).ok_or(QueueError::Unknown)?;
        let mut out = Vec::new();
        // The stop rules depend on the state.
        self.stop_at(i, now, &mut out);
        // A freed slot starts the next task.
        self.settle(plan, now, &mut out);
        Ok(out)
    }

    /// Stop rules by state.
    fn stop_at(&mut self, i: usize, now: u64, out: &mut Vec<Out>) {
        // One arm per state.
        match self.records[i].state {
            // No job in flight: stop at once.
            TaskState::Queued | TaskState::AwaitingUser(_) => {
                self.records[i].stop_requested = true;
                self.finalize(i, None, now, out);
            }
            // A job runs: ask it to stop; its completion finishes the task.
            TaskState::Preparing | TaskState::Working => {
                self.records[i].stop_requested = true;
                self.set_state(i, TaskState::Stopping, out);
                out.push(Out::Cancel(self.records[i].id));
            }
            // Already stopping or ended: nothing to do.
            TaskState::Stopping | TaskState::Stopped | TaskState::Failed(_) | TaskState::Completed => {}
        }
    }

    /// Stops every task.
    pub fn stop_all(&mut self, plan: &mut PlanFn, now: u64) -> Vec<Out> {
        let mut out = Vec::new();
        // Stop by index; stopping never removes records.
        for i in 0..self.records.len() {
            self.stop_at(i, now, &mut out);
        }
        self.settle(plan, now, &mut out);
        out
    }

    /// Runs a Failed or Stopped task again.
    pub fn retry(&mut self, task: TaskId, plan: &mut PlanFn, now: u64) -> Result<Vec<Out>, QueueError> {
        let i = self.index(task).ok_or(QueueError::Unknown)?;
        // Only an ended-badly task retries.
        if !matches!(self.records[i].state, TaskState::Failed(_) | TaskState::Stopped) {
            return Err(QueueError::NotRetryable);
        }
        let mut out = Vec::new();
        let rec = &mut self.records[i];
        rec.errors.clear();
        rec.stop_requested = false;
        rec.in_flight = false;
        rec.answer = None;
        rec.end_ms = None;
        rec.retries += 1;
        // A stale completion of the earlier run must not touch the retried one.
        rec.epoch += 1;
        self.set_state(i, TaskState::Queued, &mut out);
        self.settle(plan, now, &mut out);
        Ok(out)
    }

    /// Stops a task and forgets it.
    pub fn remove(&mut self, task: TaskId, plan: &mut PlanFn, now: u64) -> Result<Vec<Out>, QueueError> {
        let i = self.index(task).ok_or(QueueError::Unknown)?;
        let mut out = Vec::new();
        // A running step is told to stop; its late completion finds no task and is ignored.
        if self.records[i].in_flight {
            out.push(Out::Cancel(task));
        }
        self.records.remove(i);
        out.push(Out::Removed(task));
        self.settle(plan, now, &mut out);
        Ok(out)
    }

    /// Removes every ended task.
    pub fn clear(&mut self, plan: &mut PlanFn, now: u64) -> Vec<Out> {
        let mut out = Vec::new();
        // Keep working and queued tasks.
        self.records.retain(|r| {
            // Only ended tasks go.
            let ended = r.state.is_terminal();
            // Announce each removal.
            if ended {
                out.push(Out::Removed(r.id));
            }
            !ended
        });
        self.settle(plan, now, &mut out);
        out
    }

    /// Changes the limit and starts what now fits.
    pub fn set_limit(&mut self, limit: usize, plan: &mut PlanFn, now: u64) -> Vec<Out> {
        self.limit = limit;
        let mut out = Vec::new();
        self.settle(plan, now, &mut out);
        out
    }

    /// Checks the rules that must hold after every call.
    pub fn check_invariants(&self) -> Result<(), String> {
        // Ids are unique and below the allocator.
        for (n, r) in self.records.iter().enumerate() {
            // The id allocator is ahead of every id.
            if r.id.0 >= self.next_id {
                // Violation.
                return Err(format!("id {} not below next_id", r.id.0));
            }
            // No earlier record shares the id.
            if self.records[..n].iter().any(|o| o.id == r.id) {
                // Violation.
                return Err(format!("duplicate id {}", r.id.0));
            }
            // A job is only in flight in the states that wait for it.
            let running = matches!(
                r.state,
                TaskState::Preparing | TaskState::Working | TaskState::Stopping
            );
            // A job in a waiting state is a leak.
            if r.in_flight && !running {
                // Violation.
                return Err(format!("task {} in flight in {:?}", r.id.0, r.state));
            }
            // Stopping means a stop was asked and a job runs.
            if r.state == TaskState::Stopping && !(r.in_flight && r.stop_requested) {
                // Violation.
                return Err(format!("task {} Stopping without a job", r.id.0));
            }
            // Stopped only follows a stop request.
            if matches!(r.state, TaskState::Stopped) && !r.stop_requested {
                // Violation.
                return Err(format!("task {} Stopped without a stop", r.id.0));
            }
            // A completed task released its payload.
            if r.state == TaskState::Completed && r.payload != Value::Null {
                // Violation.
                return Err(format!("task {} kept its payload", r.id.0));
            }
            // The cursor never runs past the steps.
            if let Some(steps) = &r.steps
                && r.cursor > steps.len()
            {
                // Violation.
                return Err(format!("task {} cursor past the steps", r.id.0));
            }
            // A queued task has no job.
            if r.state == TaskState::Queued && r.in_flight {
                // Violation.
                return Err(format!("queued task {} in flight", r.id.0));
            }
        }
        // The limit holds (it is only ever set before tasks start in the invariant tests).
        if self.limit != 0 && self.active_count() > self.limit {
            return Err("more active tasks than the limit".to_owned());
        }
        Ok(())
    }
}

/// An awaiting question's kind, for callers that show it.
pub fn awaiting(record: &TaskRecord) -> Option<AwaitKind> {
    match record.state {
        TaskState::AwaitingUser(kind) => Some(kind),
        // Every other state asks nothing.
        TaskState::Queued
        | TaskState::Preparing
        | TaskState::Working
        | TaskState::Stopping
        | TaskState::Stopped
        | TaskState::Failed(_)
        | TaskState::Completed => None,
    }
}
