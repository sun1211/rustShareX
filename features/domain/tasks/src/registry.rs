//! The step registry: executors by step kind and planners by name. Other features (pipeline, uploads) register
//! theirs through a [`StepRegistry`] handle, which they get from [`crate::Tasks::registry`].
//!
//! Original: `TaskManager` + `WorkerTask` step delegates. Ported from: `$TS` `registerExecutor` / `steps()`.

use crate::model::{Decision, FailKind, Plan, StepReport, StepSpec};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::cancel::Cancel;
use sx_contracts::ids::TaskId;
use sx_kernel::jobs::{Pool, ProgressCell};

/// What an executor sees while its step runs.
pub struct StepCx<'a> {
    /// The task.
    pub task: TaskId,
    /// Answer to the question this step asked before, when it runs again.
    pub answer: Option<Decision>,
    /// True once the task was stopped.
    pub cancel: &'a dyn Cancel,
    /// Where the step publishes progress.
    pub progress: &'a ProgressCell,
    /// Opaque task payload.
    pub payload: &'a Value,
    /// Local file of the task.
    pub file_path: Option<&'a str>,
    /// True once the capture is on the disk, as a saved file or a recovery copy.
    pub persisted: bool,
}

/// Runs one kind of step.
pub trait StepExecutor: Send + Sync {
    /// The pool the step runs on (network and disk work: IO).
    fn pool(&self) -> Pool {
        Pool::Io
    }

    /// Runs the step. A quiet stop is `Outcome::Stop`, never an error.
    fn run(&self, step: &StepSpec, cx: &StepCx) -> StepReport;
}

/// Builds the steps of a task from its plan input, when the task starts.
pub type Planner = Arc<dyn Fn(&Value) -> Vec<StepSpec> + Send + Sync>;

/// A registration was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistryError {
    /// Another executor already handles this kind.
    ExecutorExists(String),
    /// Another planner already has this name.
    PlannerExists(String),
}

/// The tables.
#[derive(Default)]
struct Inner {
    executors: HashMap<String, Arc<dyn StepExecutor>>,
    planners: HashMap<String, Planner>,
}

/// Shared handle to the executor and planner tables.
#[derive(Clone, Default)]
pub struct StepRegistry(Arc<Mutex<Inner>>);

impl StepRegistry {
    /// Locks the tables; a poisoned lock still holds consistent tables.
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Registers the executor of `kind`; a second one for the same kind is refused.
    pub fn register(&self, kind: &str, executor: Arc<dyn StepExecutor>) -> Result<(), RegistryError> {
        let mut inner = self.lock();
        // One executor per kind (original: already registered).
        if inner.executors.contains_key(kind) {
            return Err(RegistryError::ExecutorExists(kind.to_owned()));
        }
        inner.executors.insert(kind.to_owned(), executor);
        Ok(())
    }

    /// Registers a planner; a second one under the same name is refused.
    pub fn register_planner(&self, name: &str, planner: Planner) -> Result<(), RegistryError> {
        let mut inner = self.lock();
        // A name is claimed once.
        if inner.planners.contains_key(name) {
            // Refuse the second claim.
            return Err(RegistryError::PlannerExists(name.to_owned()));
        }
        inner.planners.insert(name.to_owned(), planner);
        Ok(())
    }

    /// The executor of `kind`.
    pub fn executor(&self, kind: &str) -> Option<Arc<dyn StepExecutor>> {
        self.lock().executors.get(kind).cloned()
    }

    /// Evaluates a plan. A missing planner is a failure the task reports.
    pub fn plan(&self, plan: &Plan) -> Result<Vec<StepSpec>, FailKind> {
        // A fixed plan is its own steps; a named one asks its planner.
        match plan {
            Plan::Fixed(steps) => Ok(steps.clone()),
            Plan::Named { name, input } => {
                // Clone the planner out so it runs without the lock held.
                let planner = self.lock().planners.get(name).cloned();
                planner.map(|p| p(input)).ok_or(FailKind::MissingPlanner)
            }
        }
    }
}
