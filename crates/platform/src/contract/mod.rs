//! Generic contract suites: one function per trait, run against every implementation (fake or native) so they
//! agree (architect §7.11). A suite takes the implementation (and a second handle where the trait needs two
//! processes) and panics with a clear message on the first violation.
//!
//! Original: none. Ported from: `$TS packages/core/src/testing/contracts/` (file-system, clipboard) and
//! `packages/core/test/interfaces/`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod capture;
mod data;
mod engines;
mod files;
mod input;
mod media;
mod net;
mod process;
mod system;

pub use capture::{
    center_of, cursor_source, displays, input_synthesizer_rejects_bad_input, is_not_blank,
    max_pixels_limits_the_frame, screen_capturer, wallpaper_reader, window_controller, window_inspector,
};
pub use data::{clipboard, history_db, http_client, secure_store};
pub use engines::{ml_runtime, ocr_engine};
pub use files::{a_mapped_file_equals_a_read_file, file_system, file_watcher, file_watcher_recursive};
pub use input::{global_hotkeys, input_hooks};
pub use media::{media_devices, system_audio};
pub use net::{Connect, remote_connect, remote_session, smtp_client};
pub use process::process_streaming;
pub use system::{
    UpdaterCase, clock, dialogs_cancel, integration, launcher, permissions, policy_source, printer,
    process_runner, random, single_instance, sound_player, tray, updater,
};
