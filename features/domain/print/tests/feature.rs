//! The print feature through the kernel: the commands open and end the settings session.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use std::sync::{Arc, Mutex};
use sx_contracts::origin::Origin;
use sx_feature_print::PrintHub;
use sx_feature_print::feature::Print;
use sx_feature_print::service::{
    PagePrinter, PrintDeps, PrintJob, PrintOptions, PrintOutcome, PrintService, PrintSettingsStore,
};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};

struct Store(Mutex<PrintOptions>);
impl PrintSettingsStore for Store {
    fn get(&self) -> PrintOptions {
        self.0.lock().unwrap().clone()
    }
    fn set(&self, s: PrintOptions) {
        *self.0.lock().unwrap() = s;
    }
}

struct Printer;
impl PagePrinter for Printer {
    fn print(&self, _job: &PrintJob) -> PrintOutcome {
        PrintOutcome::Printed
    }
}

/// Covers: [F-PIPE-04] [S-COM-07] `print.edit_settings` opens the settings-only window and `print.end` ends it
#[test]
fn the_commands_open_and_end_the_settings_session() {
    // The commands drive the settings session
    let hub = PrintHub::new();
    let service = Arc::new(PrintService::new(PrintDeps {
        settings: Arc::new(Store(Mutex::new(PrintOptions::default()))),
        dont_show_settings_dialog: Box::new(|| false),
        printer: Arc::new(Printer),
        windows: hub.clone(),
    }));
    let mut k = TestKernel::with(KernelBuilder::new().add(Print::new(Arc::clone(&service))))
        .platform(fake_platform())
        .start()
        .unwrap();
    k.dispatch_as(Origin::Ui, "print.edit_settings", json!({}))
        .unwrap();
    assert!(hub.options_open());
    assert!(service.session().unwrap().settings_only);
    k.dispatch_as(Origin::Ui, "print.end", json!({})).unwrap();
    assert!(service.session().is_none());
}
