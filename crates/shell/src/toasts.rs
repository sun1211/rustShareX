//! The toast queue: short messages that end by themselves (plan R5-06, screen S-SHELL-08).
//!
//! Original: `NotificationForm` balloon. Ported from: `$TS` toast store. A toast holds a [`Message`] (key and
//! arguments), never final text, so it is translated when drawn and carries no user content. Time comes from the
//! shell's clock, so tests move it by hand.

use std::time::Duration;
use sx_contracts::message::Message;
use sx_kernel::CommandError;

/// How long a toast stays when nobody dismisses it.
pub const TOAST_TTL: Duration = Duration::from_secs(5);

/// The most toasts shown at once; the oldest is dropped for a new one.
pub const MAX_TOASTS: usize = 5;

/// Names one toast.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ToastId(pub u64);

/// How serious a toast is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    /// Something to know.
    Info,
    /// Something refused or unavailable.
    Warning,
    /// Something failed.
    Error,
}

impl ToastKind {
    /// The word used in accessible names.
    pub fn slug(self) -> &'static str {
        // One word per kind
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

/// One toast.
#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    /// Its name.
    pub id: ToastId,
    /// How serious.
    pub kind: ToastKind,
    /// The text, as key and arguments.
    pub message: Message,
    /// When it ends, on the shell's clock.
    pub expires: Duration,
}

/// The toasts showing now.
#[derive(Debug, Default)]
pub struct ToastQueue {
    next: u64,
    items: Vec<Toast>,
}

impl ToastQueue {
    /// Shows `message` from `now` for [`TOAST_TTL`]. The same message again only renews the one showing.
    pub fn push(&mut self, message: Message, kind: ToastKind, now: Duration) -> ToastId {
        let expires = now + TOAST_TTL;
        // A repeated failure must not stack up copies
        if let Some(existing) = self
            .items
            .iter_mut()
            .find(|t| t.kind == kind && t.message == message)
        {
            existing.expires = expires;
            // Same message and kind: keep the one on screen
            return existing.id;
        }
        let id = ToastId(self.next);
        self.next += 1;
        self.items.push(Toast {
            id,
            kind,
            message,
            expires,
        });
        // Over the limit: the oldest goes
        if self.items.len() > MAX_TOASTS {
            self.items.remove(0);
        }
        id
    }

    /// Removes the toasts that ended by `now`; true when any did.
    pub fn expire(&mut self, now: Duration) -> bool {
        let before = self.items.len();
        self.items.retain(|t| t.expires > now);
        self.items.len() != before
    }

    /// Removes one toast by hand; true when it was showing.
    pub fn dismiss(&mut self, id: ToastId) -> bool {
        let before = self.items.len();
        self.items.retain(|t| t.id != id);
        self.items.len() != before
    }

    /// The toasts showing, oldest first.
    pub fn items(&self) -> &[Toast] {
        &self.items
    }

    /// How many are showing.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether none is showing.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// When the next toast ends, if any.
    pub fn next_expiry(&self) -> Option<Duration> {
        self.items.iter().map(|t| t.expires).min()
    }
}

/// The toast a failed command deserves (convention §9.11), or `None` when the failure is handled another way
/// (`NeedsForce` asks the user instead).
pub fn toast_for_error(error: &CommandError) -> Option<(Message, ToastKind)> {
    let plain = |key: &str| Message {
        key: key.to_owned(),
        args: Vec::new(),
    };
    // The user text comes from the error's key; the redacted detail stays in the log
    match error {
        CommandError::NeedsForce => None,
        CommandError::Forbidden(message) | CommandError::Disabled(message) => {
            Some((message.clone(), ToastKind::Warning))
        }
        CommandError::Failed { key, .. } => Some((plain(key), ToastKind::Error)),
        CommandError::Unknown(_)
        | CommandError::InvalidParams(_)
        | CommandError::NoDocument
        | CommandError::Internal => Some((plain("error.unknown"), ToastKind::Error)),
    }
}
