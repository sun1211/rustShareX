//! OCR (plan R9-01, F-T-01, S-TOOL-10, S-NEW-09): the host, its shared state, the kernel feature, the real platform
//! edge and the optional `ui` windows.

pub mod feature;
pub mod host;
pub mod hub;
pub mod io;
pub mod real;
#[cfg(feature = "ui")]
pub mod ui;

pub use feature::Ocr;
pub use host::OcrHost;
pub use hub::OcrHub;
pub use io::{OcrIo, PackOutcome};
