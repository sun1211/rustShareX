//! The `logs` core feature: ring buffer of redacted lines for the debug log window and the log file sink
//! (architect §5.5, plan R4-03).
//!
//! Original: `DebugLog` / `ShareX.Logger`. Ported from: `$TS packages/core/src/log/{buffer,log}.ts` and
//! `packages/node/src/file-log-sink.ts`. Messages are redacted here, before any line is kept or written.

pub mod commands;
pub mod format;
pub mod state;
#[cfg(feature = "ui")]
pub mod ui;

pub use format::{LogContext, LogLevel, format_log_line, iso_time};
pub use state::{LogsEnv, LogsState};

/// The English strings of this feature (commands and the debug log window).
pub const LOGS_EN: &str = include_str!("../i18n/en.ftl");

use std::sync::Arc;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;

/// The feature. Holds the file system its sink writes through.
pub struct Logs {
    env: LogsEnv,
}

impl Logs {
    /// Logs on the platform's file system.
    pub fn new(platform: &Platform) -> Self {
        Self {
            env: LogsEnv(Arc::clone(&platform.fs)),
        }
    }
}

impl Feature for Logs {
    fn id(&self) -> &'static str {
        "logs"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Core
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The file system first: the flush effect reads it from this slice.
        ins.slice(false, self.env.clone())?;
        // The buffer the debug window reads.
        ins.slice(true, LogsState::default())?;
        commands::install(ins)
    }
}
