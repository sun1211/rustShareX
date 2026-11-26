//! Event bus: committed events are delivered to subscribers in feature install order (architect §7.8).
//!
//! Original: none (new architecture). Ported from: `$TS services/event-bus.ts` (delivery order, error isolation).

use crate::command::CommandRequest;
use crate::store::ReadView;
use std::any::{Any, TypeId};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use sx_contracts::events::Event;

/// An event a command emitted, waiting for its command to commit.
#[derive(Clone)]
pub struct Emitted {
    type_id: TypeId,
    name: &'static str,
    value: Arc<dyn Any + Send + Sync>,
}

impl Emitted {
    /// Wraps `event` for the outbox.
    pub fn new<E: Event>(event: E) -> Self {
        Self {
            type_id: TypeId::of::<E>(),
            name: std::any::type_name::<E>(),
            value: Arc::new(event),
        }
    }

    /// The event type's name, for logs.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The event if it is an `E`.
    pub fn downcast<E: Event>(&self) -> Option<&E> {
        self.value.downcast_ref::<E>()
    }
}

/// What a handler may do: enqueue commands. It gets no way to write state.
#[derive(Default)]
pub struct Reactions {
    queued: Vec<CommandRequest>,
}

impl Reactions {
    /// Queues a command; it runs after the emitting command and its events, FIFO, with origin `Event`.
    pub fn enqueue(&mut self, request: CommandRequest) {
        self.queued.push(request);
    }

    pub(crate) fn into_queued(self) -> Vec<CommandRequest> {
        self.queued
    }
}

type Handler = Box<dyn Fn(&(dyn Any + Send + Sync), &ReadView, &mut Reactions) + Send + Sync>;

struct Subscription {
    feature: &'static str,
    type_id: TypeId,
    handler: Handler,
}

/// All subscriptions, in the order features installed.
#[derive(Default)]
pub struct EventBus {
    subscriptions: Vec<Subscription>,
}

impl EventBus {
    /// Subscribes `feature` to `E`.
    pub fn subscribe<E: Event>(
        &mut self,
        feature: &'static str,
        handler: impl Fn(&E, &ReadView, &mut Reactions) + Send + Sync + 'static,
    ) {
        self.subscriptions.push(Subscription {
            feature,
            type_id: TypeId::of::<E>(),
            handler: Box::new(move |any, view, reactions| {
                // The bus filters by type id, so the downcast only fails if the event type is wrong.
                if let Some(event) = any.downcast_ref::<E>() {
                    handler(event, view, reactions);
                }
            }),
        });
    }

    /// Number of subscriptions.
    pub fn len(&self) -> usize {
        self.subscriptions.len()
    }

    /// True when nobody subscribed.
    pub fn is_empty(&self) -> bool {
        self.subscriptions.is_empty()
    }

    /// Delivers `events` (emission order) to every matching subscription (install order). A panicking handler
    /// is logged and skipped; the others still run. Returns the commands the handlers enqueued, in order.
    pub fn deliver(&self, events: &[Emitted], view: &ReadView) -> Vec<CommandRequest> {
        let mut out = Vec::new();
        // One event at a time, each to all of its subscribers before the next event.
        for event in events {
            for sub in self.subscriptions.iter().filter(|s| s.type_id == event.type_id) {
                let mut reactions = Reactions::default();
                let ran = catch_unwind(AssertUnwindSafe(|| {
                    (sub.handler)(&*event.value, view, &mut reactions)
                }));
                // A handler bug must not stop delivery; its half-made queue is dropped with it.
                match ran {
                    Ok(()) => out.extend(reactions.into_queued()),
                    Err(_) => tracing::error!(
                        target: "sx::events",
                        feature = sub.feature,
                        event = event.name,
                        "event handler panicked"
                    ),
                }
            }
        }
        out
    }
}
