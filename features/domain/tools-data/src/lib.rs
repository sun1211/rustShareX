//! The data tools (plan R9-01, R9-04): OCR with its language packs, and later QR, hash checker, metadata viewer and
//! directory indexer. The rules live in `sx_tools_data`; this crate adds the host (sessions, jobs) and the optional
//! `ui` windows.

pub mod data_tools;
pub mod hash;
pub mod indexer;
pub mod metadata;
pub mod ocr;
pub mod qr;

pub use data_tools::{DataTools, DataToolsFeature, DataToolsHub};
pub use ocr::{Ocr, OcrHost, OcrHub, OcrIo};

/// The English strings of the data tool windows (Fluent).
pub const TOOLS_DATA_EN: &str = include_str!("../i18n/en.ftl");
