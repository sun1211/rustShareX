//! `SingleInstance`: one running app; later launches forward their arguments (architect §7.11).
//!
//! Original: `SingleInstanceManager` and `ApplicationInstanceManager` in `ShareX`.

use crate::error::PlatformResult;

/// Which launch this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceRole {
    /// The first instance; it owns the lock and receives forwarded arguments.
    Primary,
    /// A later instance; it should forward its arguments and exit.
    Secondary,
}

/// Receives the argv of a later launch; it must only post to the inbox.
pub type ArgsSink = Box<dyn Fn(Vec<String>) + Send + Sync>;

/// The instance lock and its argv channel.
pub trait SingleInstance: Send + Sync {
    /// Tries to take the lock.
    fn acquire(&self) -> PlatformResult<InstanceRole>;
    /// Sends `args` to the primary instance; `NotFound` when there is none.
    fn forward(&self, args: Vec<String>) -> PlatformResult<()>;
    /// Sets where forwarded arguments go (primary only).
    fn set_receiver(&self, sink: ArgsSink) -> PlatformResult<()>;
    /// Gives the lock up.
    fn release(&self) -> PlatformResult<()>;
}
