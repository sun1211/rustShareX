//! Pure data and rules of the ShareX tools: text translator, hash checker, network monitor, monitor test,
//! ruler and mouse highlighter. No UI and no OS access (files and clocks are injected).
//!
//! Ported from: `$TS packages/core/src/features/tools/*`.

pub mod hash;
pub mod monitor_test;
pub mod mouse_highlighter;
pub mod network_monitor;
pub mod ruler;
pub mod translator;
