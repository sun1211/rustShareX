//! Generic contract suites: one function per trait, run against every implementation (fake or native) so they
//! agree (architect §7.11). A suite takes the implementation (and a second handle where the trait needs two
//! processes) and panics with a clear message on the first violation.
//!
//! Original: none. Ported from: `$TS packages/core/src/testing/contracts/` (file-system, clipboard) and
//! `packages/core/test/interfaces/`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod capture;
mod data;
mod files;
mod media;
mod system;

pub use capture::{
    center_of, cursor_source, displays, input_synthesizer_rejects_bad_input, is_not_blank, screen_capturer,
    wallpaper_reader, window_controller, window_inspector,
};
pub use data::{clipboard, history_db, http_client, secure_store};
pub use files::{file_system, file_watcher};
pub use media::{media_devices, system_audio};
pub use system::{
    UpdaterCase, clock, dialogs_cancel, integration, launcher, permissions, policy_source, printer,
    process_runner, random, single_instance, sound_player, tray, updater,
};
