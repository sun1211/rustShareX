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
    /// The way to the worker; `None` until the first effect (plan v6 card C4: no thread for an app that has run no effect).
    tx: Mutex<Option<Sender<Message>>>,
    /// Where the completions go.
    inbox: InboxSender,
    log: Arc<Mutex<Vec<&'static str>>>,
}

/// Runs effects one at a time, in the order they were recorded. Clones share the same worker.
#[derive(Clone)]
pub struct EffectRunner {
    inner: Arc<Inner>,
}

impl EffectRunner {
    /// A runner with no thread yet; the worker starts with the first effect and posts completions to `inbox`.
    pub fn new(inbox: InboxSender) -> Self {
        Self {
            inner: Arc::new(Inner {
                tx: Mutex::new(None),
                inbox,
                log: Arc::default(),
            }),
        }
    }

    /// Starts the worker thread and returns the way to it.
    fn start(&self) -> Sender<Message> {
        let (tx, rx) = channel::<Message>();
        let inbox = self.inner.inbox.clone();
        let worker_log = Arc::clone(&self.inner.log);
        // One worker keeps the recorded order; it ends when every runner clone is gone.
        let started = std::thread::Builder::new()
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
            });
        // A worker that did not start leaves a channel nobody reads, as before
        if started.is_err() {
            tracing::error!("cannot start the effect worker");
        }
        tx
    }

    /// Queues an effect behind the ones already waiting.
    pub fn submit(&self, effect: Effect) {
        let mut slot = self.inner.tx.lock().unwrap_or_else(PoisonError::into_inner);
        // The first effect starts the worker
        let tx = slot.get_or_insert_with(|| self.start());
        let _ = tx.send(Message::Run(effect));
    }

    /// Blocks until everything submitted so far has run (shutdown and tests).
    pub fn flush(&self) {
        let (done_tx, done_rx) = channel();
        let sent = {
            let slot = self.inner.tx.lock().unwrap_or_else(PoisonError::into_inner);
            // No worker means nothing was submitted, so nothing is left to wait for
            slot.as_ref()
                .is_some_and(|tx| tx.send(Message::Flush(done_tx)).is_ok())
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
