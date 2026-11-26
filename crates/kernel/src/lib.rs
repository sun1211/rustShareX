//! L2 kernel: command registry, store, dispatcher, jobs, effects, event bus, undo and i18n (filled by cards R1-03..R1-08).
//!
//! Original: none (new architecture, architect §4).
#![forbid(unsafe_code)]

pub mod blobs;
pub mod builder;
pub mod command;
pub mod contributions;
pub mod dispatcher;
pub mod effects;
pub mod error;
pub mod events;
pub mod feature;
pub mod i18n;
pub mod inbox;
pub mod jobs;
pub mod message;
pub mod observe;
pub mod persist;
pub mod redact;
pub mod runtime;
pub mod scheduler;
pub mod store;
#[cfg(feature = "testing")]
pub mod testing;
pub mod undo;

pub use builder::{BuildError, Kernel, KernelBuilder};
pub use command::{
    Command, CommandError, CommandMeta, CommandRequest, Ctx, ErasedCommand, InstallError, ReadView, Registry,
};
pub use dispatcher::{Dispatch, Dispatcher, Request};
pub use feature::{Feature, FeatureKind, Installer};
pub use store::{DocMeta, DocSource, Slice, Store, StoreError, Txn};
