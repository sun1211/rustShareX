//! The engine side of the channel: commands and state, answered on the UI thread (App. D §2).
//!
//! Original: none. Ported from: `$TS` `__sharexTest` (`triggerJob`, `patchSettings`, `stateOf`). The dispatcher belongs
//! to the UI thread, so a control thread queues a call and the app pumps the queue once per frame with
//! [`EngineQueue::pump`]; the reply goes back over a channel.

use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_kernel::{Dispatcher, Request};

/// What the control channel needs from the dispatcher, on the UI thread.
pub trait EngineHost {
    /// Every command id with its feature and metadata.
    fn commands(&self) -> Value;
    /// Runs a command with origin `Control`.
    fn execute(&mut self, id: &str, params: Value) -> Result<Value, String>;
    /// The `state.inspect` document, narrowed to one slice and/or to "changed since a version".
    fn inspect(&self, feature: Option<&str>, since: Option<u64>) -> Value;
    /// What is still running (jobs, timers, queued effects); empty when idle.
    fn busy(&self) -> Vec<String>;
}

impl EngineHost for Dispatcher {
    fn commands(&self) -> Value {
        // One object per command, ordered by id
        let list: Vec<Value> = self
            .registry()
            .commands(None)
            .into_iter()
            .map(|info| {
                json!({
                    "id": info.id,
                    "feature": info.feature,
                    "labelKey": info.meta.label_key,
                    "shortcut": info.meta.default_shortcut,
                    "undoable": info.meta.undoable,
                    "destructive": info.meta.destructive,
                    "origins": info.meta.origins.iter().map(|o| format!("{o:?}")).collect::<Vec<_>>(),
                })
            })
            .collect();
        Value::Array(list)
    }

    fn execute(&mut self, id: &str, params: Value) -> Result<Value, String> {
        // Control is the origin, so the same permission rules as the UI apply
        let request = Request::new(id, Origin::Control).params(params);
        self.dispatch(request)
            .map(|done| done.output)
            .map_err(|error| error.to_string())
    }

    fn inspect(&self, feature: Option<&str>, since: Option<u64>) -> Value {
        let document = self.view().inspect();
        // Nothing changed since the caller's version
        if let Some(since) = since
            && document["version"].as_u64().is_some_and(|v| v <= since)
        {
            // Nothing changed since the caller's version
            return json!({"unchanged": true, "version": document["version"]});
        }
        // A feature narrows the answer to its slice
        if let Some(name) = feature {
            return json!({"version": document["version"], "slice": document["slices"][name]});
        }
        document
    }

    fn busy(&self) -> Vec<String> {
        let mut busy = Vec::new();
        // Jobs still running on the pools
        if let Some(runtime) = self.runtime()
            && runtime.jobs.running_count() > 0
        {
            busy.push("jobs".to_owned());
        }
        busy
    }
}

/// One call waiting for the UI thread.
enum Call {
    Commands,
    Execute {
        id: String,
        params: Value,
    },
    Inspect {
        feature: Option<String>,
        since: Option<u64>,
    },
    Busy,
}

/// A queued call and where its answer goes.
struct Job {
    call: Call,
    reply: mpsc::Sender<Result<Value, String>>,
}

/// The queue between control threads and the UI thread.
pub struct EngineQueue {
    jobs: Mutex<VecDeque<Job>>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

/// Longest a control thread waits for the UI thread to answer one call.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);

impl EngineQueue {
    /// A queue whose `wake` asks the UI thread for a frame (a repaint request).
    pub fn new(wake: Arc<dyn Fn() + Send + Sync>) -> Arc<Self> {
        Arc::new(Self {
            jobs: Mutex::new(VecDeque::new()),
            wake,
        })
    }

    /// Answers every queued call; the app calls it once per frame. Returns how many it answered.
    pub fn pump(&self, host: &mut dyn EngineHost) -> usize {
        // Take the whole queue first so the lock is not held while commands run
        let batch: Vec<Job> = match self.jobs.lock() {
            Ok(mut jobs) => jobs.drain(..).collect(),
            Err(_) => return 0,
        };
        let count = batch.len();
        // Answer the queued calls in order
        for job in batch {
            // One arm per call kind
            let answer = match job.call {
                Call::Commands => Ok(host.commands()),
                Call::Execute { id, params } => host.execute(&id, params),
                Call::Inspect { feature, since } => Ok(host.inspect(feature.as_deref(), since)),
                Call::Busy => Ok(json!(host.busy())),
            };
            // A caller that gave up has dropped its receiver
            let _ = job.reply.send(answer);
        }
        count
    }

    /// Queues `call`, wakes the UI thread and waits for the answer.
    fn ask(&self, call: Call) -> Result<Value, String> {
        let (reply, answer) = mpsc::channel();
        self.jobs
            .lock()
            .map_err(|_| "engine queue poisoned".to_owned())?
            .push_back(Job { call, reply });
        (self.wake)();
        // The UI thread answers on its next frame
        answer
            .recv_timeout(ANSWER_TIMEOUT)
            .map_err(|_| "the UI thread did not answer".to_owned())?
    }

    /// `engine.commands`.
    pub fn commands(&self) -> Result<Value, String> {
        self.ask(Call::Commands)
    }

    /// `engine.execute`.
    pub fn execute(&self, id: &str, params: Value) -> Result<Value, String> {
        self.ask(Call::Execute {
            id: id.to_owned(),
            params,
        })
    }

    /// `state.inspect`.
    pub fn inspect(&self, feature: Option<&str>, since: Option<u64>) -> Result<Value, String> {
        self.ask(Call::Inspect {
            feature: feature.map(str::to_owned),
            since,
        })
    }

    /// What the host reports as busy.
    pub fn busy(&self) -> Result<Vec<String>, String> {
        let value = self.ask(Call::Busy)?;
        Ok(value
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
            .unwrap_or_default())
    }
}
