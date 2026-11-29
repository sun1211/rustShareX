//! Print feature: page layout, print session and the device printer (R9-07, S-COM-07/07a).

pub mod device;
pub mod feature;
pub mod hub;
pub mod layout;
pub mod service;
#[cfg(feature = "ui")]
pub mod ui;

pub use hub::{PrintHub, PrintUiHost};

/// English strings of the print windows.
pub const PRINT_EN: &str = include_str!("../i18n/en.ftl");
