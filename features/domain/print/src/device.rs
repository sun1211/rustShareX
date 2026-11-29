//! The page script and the device printer (port of `$TS` `main/adapters/printer.ts`).
//!
//! The page is a list of drawing operations shared by the preview and the printer; the OS device hides behind
//! [`PrintDevice`] so the flow is testable without a printer.

use crate::layout::PageLayout;
use crate::service::{PagePrinter, PrintJob, PrintOutcome};

/// The print is drawn at this multiple of the page size to keep it sharp (Original: `RenderImagePage`).
pub const PRINT_SCALE: f64 = 3.0;

/// One drawing operation of a page.
#[derive(Debug, Clone, PartialEq)]
pub enum PageOp {
    /// White paper.
    FillRect(f64, f64, f64, f64),
    /// Push the drawing state.
    Save,
    /// Pop the drawing state.
    Restore,
    /// Start a clip path.
    BeginPath,
    /// A rectangle of the path.
    Rect(f64, f64, f64, f64),
    /// Clip to the path.
    Clip,
    /// Scale the following operations.
    Scale(f64),
    /// Move the origin.
    Translate(f64, f64),
    /// Turn clockwise by radians.
    Rotate(f64),
    /// Draw the image into x, y, w, h.
    DrawImage(f64, f64, f64, f64),
}

/// The operations that draw `layout`: white paper, the image clipped to the margins, turned a quarter clockwise when the
/// layout says so (Original: `RenderImagePage`).
pub fn page_ops(layout: &PageLayout) -> Vec<PageOp> {
    // 1. White paper
    let mut ops = vec![PageOp::FillRect(0.0, 0.0, layout.page_w, layout.page_h)];
    // A page whose margins leave no room stays blank
    let Some(d) = layout.dest else {
        return ops;
    };
    // 2. Only the area inside the margins is drawn on
    let c = layout.clip;
    ops.extend([
        PageOp::Save,
        PageOp::BeginPath,
        PageOp::Rect(c.x, c.y, c.w, c.h),
        PageOp::Clip,
    ]);
    // 3. A rotated image is drawn from the destination's top-right corner, turned 90 degrees clockwise
    if layout.rotate {
        ops.extend([
            PageOp::Translate(d.x + d.w, d.y),
            PageOp::Rotate(std::f64::consts::FRAC_PI_2),
            PageOp::DrawImage(0.0, 0.0, d.h, d.w),
        ]);
    } else {
        ops.push(PageOp::DrawImage(d.x, d.y, d.w, d.h));
    }
    ops.push(PageOp::Restore);
    ops
}

/// The operations of a print: the page at [`PRINT_SCALE`] times its size.
pub fn print_ops(layout: &PageLayout) -> Vec<PageOp> {
    let page = page_ops(layout);
    // The paper is filled at the scaled size, then the rest is drawn scaled
    let mut ops = vec![
        PageOp::FillRect(0.0, 0.0, layout.page_w * PRINT_SCALE, layout.page_h * PRINT_SCALE),
        PageOp::Scale(PRINT_SCALE),
    ];
    ops.extend(page.into_iter().skip(1));
    ops
}

/// The print and cancel text for a button: the original adds "..." when the OS dialog follows.
pub fn print_button_label(show_dialog: bool, label: &str) -> String {
    // The dots announce the OS dialog
    if show_dialog {
        format!("{label}...")
    } else {
        label.to_owned()
    }
}

/// What a device print answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceResult {
    /// The device printed.
    pub success: bool,
    /// Why not.
    pub failure_reason: String,
}

/// The hidden page window of the OS.
pub trait PrintDevice {
    /// Draws the page; fails with a message.
    fn load(&mut self, ops: &[PageOp], png: &[u8]) -> Result<(), String>;
    /// Prints it: silent without the OS dialog, to `device_name` ("" = default).
    fn print(&mut self, silent: bool, device_name: &str) -> DeviceResult;
    /// Releases the window.
    fn destroy(&mut self);
}

/// The printer over a device factory.
pub struct DevicePrinter {
    create: Box<dyn Fn() -> Box<dyn PrintDevice> + Send + Sync>,
    warn: Box<dyn Fn(&str) + Send + Sync>,
}

impl DevicePrinter {
    /// A printer that makes a device per job; `warn` tells the user about a fallback.
    pub fn new(
        create: impl Fn() -> Box<dyn PrintDevice> + Send + Sync + 'static,
        warn: impl Fn(&str) + Send + Sync + 'static,
    ) -> Self {
        Self {
            create: Box::new(create),
            warn: Box::new(warn),
        }
    }

    fn run(&self, device: &mut dyn PrintDevice, job: &PrintJob) -> PrintOutcome {
        // 1. Draw the page
        if let Err(message) = device.load(&print_ops(&job.layout), &job.png) {
            return PrintOutcome::Failed(Some(message));
        }
        // 2. Print: silent when the OS dialog is off, to the override printer when one is named
        let mut result = device.print(!job.show_dialog, &job.printer);
        // 3. An unknown printer name falls back to the default printer and says so (Original: TryDefaultPrinterOverride)
        if !result.success
            && !job.printer.is_empty()
            && result.failure_reason.to_lowercase().contains("device")
        {
            (self.warn)(&format!(
                "The printer \"{}\" was not found. The default printer is used instead.",
                job.printer
            ));
            result = device.print(!job.show_dialog, "");
        }
        // The user cancelling the OS dialog is not an error
        if result.success {
            PrintOutcome::Printed
        } else if result.failure_reason.to_lowercase().contains("cancel") {
            PrintOutcome::Failed(None)
        } else {
            PrintOutcome::Failed(Some(result.failure_reason))
        }
    }
}

impl PagePrinter for DevicePrinter {
    fn print(&self, job: &PrintJob) -> PrintOutcome {
        let mut device = (self.create)();
        let outcome = self.run(device.as_mut(), job);
        // The hidden window is always destroyed, whatever the print did
        device.destroy();
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{LayoutSettings, Rect, layout_image_page};
    use std::sync::{Arc, Mutex};

    type Calls = Arc<Mutex<Vec<String>>>;

    struct Fake {
        calls: Calls,
        results: Arc<Mutex<Vec<DeviceResult>>>,
        load_fails: bool,
    }

    impl PrintDevice for Fake {
        fn load(&mut self, ops: &[PageOp], _png: &[u8]) -> Result<(), String> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("load {}", !ops.is_empty()));
            // a failing load reports an error
            if self.load_fails {
                Err("load failed".into())
            } else {
                Ok(())
            }
        }
        fn print(&mut self, silent: bool, device_name: &str) -> DeviceResult {
            // Record the call, then pop the next scripted result
            let name = if device_name.is_empty() { "-" } else { device_name }; // an empty printer name means the default device
            self.calls
                .lock()
                .unwrap()
                .push(format!("print silent={silent} device={name}"));
            let mut q = self.results.lock().unwrap();
            // no scripted result means success
            if q.is_empty() {
                DeviceResult {
                    success: true,
                    failure_reason: String::new(),
                }
            } else {
                q.remove(0)
            }
        }
        fn destroy(&mut self) {
            self.calls.lock().unwrap().push("destroy".into());
        }
    }

    fn fail(reason: &str) -> DeviceResult {
        DeviceResult {
            success: false,
            failure_reason: reason.into(),
        }
    }

    fn job(show_dialog: bool, printer: &str) -> PrintJob {
        let s = LayoutSettings {
            margin: 5.0,
            auto_rotate: true,
            auto_scale: true,
            allow_enlarge: false,
            center: false,
        };
        PrintJob {
            png: vec![1, 2, 3],
            layout: layout_image_page((100.0, 50.0), (850.0, 1100.0), &s),
            show_dialog,
            printer: printer.into(),
        }
    }

    fn setup(
        results: Vec<DeviceResult>,
        load_fails: bool,
    ) -> (DevicePrinter, Calls, Arc<Mutex<Vec<String>>>) {
        // Build the printer over a scripted device
        let calls: Calls = Arc::default();
        let warnings: Arc<Mutex<Vec<String>>> = Arc::default();
        let (c, w, q) = (
            Arc::clone(&calls),
            Arc::clone(&warnings),
            Arc::new(Mutex::new(results)),
        );
        let printer = DevicePrinter::new(
            move || {
                Box::new(Fake {
                    calls: Arc::clone(&c),
                    results: Arc::clone(&q),
                    load_fails,
                })
            },
            move |t| w.lock().unwrap().push(t.to_owned()),
        );
        (printer, calls, warnings)
    }

    /// Covers: [F-PIPE-04] [S-COM-07]
    #[test]
    fn the_page_script_carries_the_layout() {
        let ops = print_ops(&job(true, "").layout);
        assert_eq!(ops[0], PageOp::FillRect(0.0, 0.0, 2550.0, 3300.0));
        assert_eq!(ops[1], PageOp::Scale(3.0));
        assert!(ops.contains(&PageOp::Rotate(std::f64::consts::FRAC_PI_2)));
    }

    /// Covers: [F-PIPE-04] [S-COM-07]
    #[test]
    fn dialog_on_and_off_with_a_named_printer() {
        // Dialog on and off, with and without a name
        let (dialog, calls, _) = setup(vec![], false);
        assert_eq!(dialog.print(&job(true, "")), PrintOutcome::Printed);
        assert_eq!(
            *calls.lock().unwrap(),
            ["load true", "print silent=false device=-", "destroy"]
        );
        let (silent, calls, _) = setup(vec![], false);
        silent.print(&job(false, "PDF"));
        assert_eq!(calls.lock().unwrap()[1], "print silent=true device=PDF");
    }

    /// Covers: [F-PIPE-04] [S-COM-07]
    #[test]
    fn an_unknown_printer_falls_back_to_the_default_and_warns() {
        // An unknown printer retries on the default and warns
        let (p, calls, warnings) = setup(vec![fail("Invalid deviceName provided")], false);
        assert_eq!(p.print(&job(false, "Nope")), PrintOutcome::Printed);
        let prints: Vec<String> = calls
            .lock()
            .unwrap()
            .iter()
            .filter(|c| c.starts_with("print"))
            .cloned()
            .collect();
        assert_eq!(
            prints,
            ["print silent=true device=Nope", "print silent=true device=-"]
        );
        assert_eq!(
            *warnings.lock().unwrap(),
            ["The printer \"Nope\" was not found. The default printer is used instead."]
        );
    }

    /// Covers: [F-PIPE-04] [S-COM-07]
    #[test]
    fn cancel_is_quiet_failures_report_and_the_window_is_destroyed() {
        // Cancel is quiet, a failure reports, the window is destroyed
        let (c, calls_c, _) = setup(vec![fail("cancelled")], false);
        assert_eq!(c.print(&job(true, "")), PrintOutcome::Failed(None));
        let (f, _, _) = setup(vec![fail("Printer offline")], false);
        assert_eq!(
            f.print(&job(true, "")),
            PrintOutcome::Failed(Some("Printer offline".into()))
        );
        let (b, calls_b, _) = setup(vec![], true);
        assert_eq!(
            b.print(&job(true, "")),
            PrintOutcome::Failed(Some("load failed".into()))
        );
        assert_eq!(
            calls_b.lock().unwrap().last().map(String::as_str),
            Some("destroy")
        );
        assert_eq!(
            calls_c.lock().unwrap().last().map(String::as_str),
            Some("destroy")
        );
    }

    /// Covers: [F-PIPE-04] [S-COM-07a]
    #[test]
    fn the_preview_script_per_layout() {
        // The script differs per layout
        let base = job(true, "").layout;
        let normal = PageLayout {
            rotate: false,
            clip: Rect {
                x: 5.0,
                y: 5.0,
                w: 840.0,
                h: 1090.0,
            },
            dest: Some(Rect {
                x: 5.0,
                y: 5.0,
                w: 100.0,
                h: 50.0,
            }),
            ..base
        };
        assert_eq!(
            page_ops(&normal),
            [
                PageOp::FillRect(0.0, 0.0, 850.0, 1100.0),
                PageOp::Save,
                PageOp::BeginPath,
                PageOp::Rect(5.0, 5.0, 840.0, 1090.0),
                PageOp::Clip,
                PageOp::DrawImage(5.0, 5.0, 100.0, 50.0),
                PageOp::Restore
            ]
        );
        let turned = PageLayout {
            rotate: true,
            dest: Some(Rect {
                x: 10.0,
                y: 20.0,
                w: 50.0,
                h: 100.0,
            }),
            ..normal
        };
        let ops = page_ops(&turned);
        assert!(ops.contains(&PageOp::Translate(60.0, 20.0)));
        assert!(ops.contains(&PageOp::DrawImage(0.0, 0.0, 100.0, 50.0)));
        assert_eq!(
            page_ops(&PageLayout { dest: None, ..normal }),
            [PageOp::FillRect(0.0, 0.0, 850.0, 1100.0)]
        );
        assert_eq!(
            [
                print_button_label(true, "Print"),
                print_button_label(false, "Print")
            ],
            ["Print...", "Print"]
        );
    }
}
