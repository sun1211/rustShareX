//! Effects: work that must happen after commit, in recorded order (architect §7.6).
//!
//! Original: none (new architecture). Ported from: `$TS services/task-service/` (stop/cancel lessons).

use crate::command::CommandRequest;
use crate::dispatcher::{Committed, PostCommit};
use crate::inbox::{InboxItem, InboxSender};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::origin::Origin;

/// The body of an effect; returns the completion command, if any.
pub type EffectFn = Box<dyn FnOnce(&EffectEnv) -> Option<CommandRequest> + Send>;

/// What an effect may use while it runs. R1-10/R1-11 add the platform bundle here (architect §7.0).
#[derive(Debug, Default)]
pub struct EffectEnv {}

/// A recorded side effect.
pub struct Effect {
    /// Stable name for the effect log; never user content.
    pub name: &'static str,
    /// The work. `Some(command)` is the completion, posted to the inbox.
    pub run: EffectFn,
    /// Posted if the effect panics, so a failure is a command and never lost.
    pub failure: Option<CommandRequest>,
}

enum Message {
    Run(Effect),
    Flush(Sender<()>),
}

struct Inner {
    tx: Mutex<Sender<Message>>,
    log: Arc<Mutex<Vec<&'static str>>>,
}

/// Runs effects one at a time, in the order they were recorded. Clones share the same worker.
#[derive(Clone)]
pub struct EffectRunner {
    inner: Arc<Inner>,
}

impl EffectRunner {
    /// Starts the worker thread; completions are posted to `inbox`.
    pub fn new(inbox: InboxSender) -> Self {
        let (tx, rx) = channel::<Message>();
        let log: Arc<Mutex<Vec<&'static str>>> = Arc::default();
        let worker_log = Arc::clone(&log);
        // One worker keeps the recorded order; it ends when every runner clone is gone.
        std::thread::Builder::new()
            .name("sx-effects".to_owned())
            .spawn(move || {
                // Run messages in arrival order until the channel closes.
                for message in rx {
                    // Either run an effect or answer a flush marker.
                    match message {
                        Message::Run(effect) => run_effect(effect, &inbox, &worker_log),
                        Message::Flush(done) => {
                            let _ = done.send(());
                        }
                    }
                }
            })
            .ok();
        Self {
            inner: Arc::new(Inner {
                tx: Mutex::new(tx),
                log,
            }),
        }
    }

    /// Queues an effect behind the ones already waiting.
    pub fn submit(&self, effect: Effect) {
        let tx = self.inner.tx.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = tx.send(Message::Run(effect));
    }

    /// Blocks until everything submitted so far has run (shutdown and tests).
    pub fn flush(&self) {
        let (done_tx, done_rx) = channel();
        let sent = {
            let tx = self.inner.tx.lock().unwrap_or_else(PoisonError::into_inner);
            tx.send(Message::Flush(done_tx)).is_ok()
        };
        // A dead worker has nothing left to wait for.
        if sent {
            let _ = done_rx.recv();
        }
    }

    /// Names of the effects that ran, in order (the effect log).
    pub fn log(&self) -> Vec<&'static str> {
        self.inner
            .log
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

fn run_effect(effect: Effect, inbox: &InboxSender, log: &Mutex<Vec<&'static str>>) {
    let name = effect.name;
    let failure = effect.failure;
    let run = effect.run;
    let outcome = catch_unwind(AssertUnwindSafe(|| run(&EffectEnv::default())));
    log.lock().unwrap_or_else(PoisonError::into_inner).push(name);
    // A completion, the failure command after a panic, or nothing for fire-and-forget effects.
    let next = match outcome {
        Ok(completion) => completion,
        Err(_) => failure,
    };
    // Only an effect with a result or failure command reports back.
    if let Some(request) = next {
        inbox.post(InboxItem {
            request,
            origin: Origin::Job,
            stamp: None,
        });
    }
}

/// Post-commit step 10: hands the command's effects to the runner, in recorded order.
pub struct EffectHook(pub EffectRunner);

impl PostCommit for EffectHook {
    fn after_commit(&mut self, committed: &mut Committed<'_>) {
        // `take` keeps the order in which the command recorded them.
        for effect in committed.outbox.take::<Effect>() {
            self.0.submit(effect);
        }
    }
}
