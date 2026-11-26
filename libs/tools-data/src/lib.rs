//! Pure data and rules of the ShareX tools: text translator, hash checker, network monitor, monitor test,
//! ruler, mouse highlighter, directory indexer, QR code, video thumbnailer / trimmer / converter model,
//! GIF maker / trimmer, analyze image and OCR. No UI and no OS access (files, network and clocks are injected).
//!
//! Ported from: `$TS packages/core/src/features/tools/*`.

pub mod analyze_image;
pub mod gif;
pub mod hash;
pub mod indexer;
pub mod monitor_test;
pub mod mouse_highlighter;
pub mod network_monitor;
pub mod ocr;
pub mod qr;
pub mod ruler;
pub mod translator;
pub mod video;
