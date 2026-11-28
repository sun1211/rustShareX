//! Cross-feature flows on the full catalog (R4-13b, App. C §I3): each file is one flow group.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "../common/mod.rs"]
mod common;

mod fs01_settings_lifecycle;
mod fs05_capture;
mod fs06_after_capture;
mod fs14_editor;
mod fs16_notifications;
mod fs17_history;
mod hotkeys_workflows_jobs;
mod recovery_tasks;
mod upload_settings_bridge;
mod workflows_settings_bridge;
