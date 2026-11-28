//! Pin to screen (B-27 / R6-06): the pin hub, its kernel commands and job handlers, and the optional `ui` windows
//! (S-PIN-01 start-up, S-PIN-02 pinned picture, S-PIN-03 options). The geometry is `sx_capture_math::pin`.

pub mod feature;
pub mod hub;
#[cfg(feature = "ui")]
pub mod ui;

pub use feature::{Pin, PinDeps, PinEnv, PinState as PinKernelState};
pub use hub::{PinEntry, PinHub, PinMessage, PinPicture, StartupState};

/// The English strings of the pin windows (Fluent).
pub const PIN_EN: &str = include_str!("../i18n/en.ftl");
