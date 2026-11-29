//! The metadata viewer (plan R9-04, F-T-06, S-TOOL-12): the service, its window and the kernel wiring.

pub mod rows;
pub mod service;
#[cfg(feature = "ui")]
pub mod ui;
