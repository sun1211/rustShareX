//! The print session (port of `$TS` `services/print-service.ts`): the options window edits the settings, the preview
//! shows the page and the print goes to the OS through a [`PagePrinter`]. One session exists at a time.

use crate::layout::{
    DEFAULT_PAGE_H, DEFAULT_PAGE_W, LayoutSettings, PageLayout, layout_image_page, png_size,
};
use std::sync::{Arc, Condvar, Mutex};

/// The message of an image that is not a PNG.
pub const UNREADABLE: &str = "The image could not be read.";

/// The print settings the options window edits (`PrintSettings` of the settings file).
#[derive(Debug, Clone, PartialEq)]
pub struct PrintOptions {
    /// Page margin in px.
    pub margin: f64,
    /// Rotate to match the page orientation.
    pub auto_rotate_image: bool,
    /// Scale the image to the page.
    pub auto_scale_image: bool,
    /// Let the scaling enlarge.
    pub allow_enlarge_image: bool,
    /// Center the image.
    pub center_image: bool,
    /// Show the OS print dialog.
    pub show_print_dialog: bool,
    /// A printer name instead of the default ("" = default).
    pub default_printer_override: String,
}

impl Default for PrintOptions {
    fn default() -> Self {
        Self {
            margin: 5.0,
            auto_rotate_image: true,
            auto_scale_image: true,
            allow_enlarge_image: false,
            center_image: false,
            show_print_dialog: true,
            default_printer_override: String::new(),
        }
    }
}

impl PrintOptions {
    /// The part of the settings the layout reads.
    pub fn layout_settings(&self) -> LayoutSettings {
        LayoutSettings {
            margin: self.margin,
            auto_rotate: self.auto_rotate_image,
            auto_scale: self.auto_scale_image,
            allow_enlarge: self.allow_enlarge_image,
            center: self.center_image,
        }
    }
}

/// One print job handed to the OS printer adapter.
#[derive(Debug, Clone, PartialEq)]
pub struct PrintJob {
    /// The PNG to print.
    pub png: Vec<u8>,
    /// Where it lands on the page.
    pub layout: PageLayout,
    /// Show the OS print dialog.
    pub show_dialog: bool,
    /// The printer to use instead of the default ("" = default).
    pub printer: String,
}

/// How a print ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrintOutcome {
    /// The page went to the printer.
    Printed,
    /// Failed or cancelled; the message is `None` when the user cancelled the OS dialog.
    Failed(Option<String>),
}

/// Prints one page.
pub trait PagePrinter: Send + Sync {
    /// Sends the job to the printer.
    fn print(&self, job: &PrintJob) -> PrintOutcome;
}

/// Where the print settings are kept.
pub trait PrintSettingsStore: Send + Sync {
    /// The saved settings.
    fn get(&self) -> PrintOptions;
    /// Saves the settings.
    fn set(&self, settings: PrintOptions);
}

/// The print windows.
pub trait PrintWindows: Send + Sync {
    /// Opens the options window.
    fn open_options(&self);
    /// Opens the preview window.
    fn open_preview(&self);
    /// Closes the options window.
    fn close_options(&self);
    /// Closes the preview window.
    fn close_preview(&self);
}

/// The pieces of the service.
pub struct PrintDeps {
    /// The saved settings.
    pub settings: Arc<dyn PrintSettingsStore>,
    /// `DontShowPrintSettingsDialog` of the advanced settings.
    pub dont_show_settings_dialog: Box<dyn Fn() -> bool + Send + Sync>,
    /// The OS printer.
    pub printer: Arc<dyn PagePrinter>,
    /// The windows.
    pub windows: Arc<dyn PrintWindows>,
}

/// What the options window shows.
#[derive(Debug, Clone, PartialEq)]
pub struct PrintSession {
    /// The image to print; `None` in settings-only mode.
    pub png: Option<Vec<u8>>,
    /// The settings.
    pub settings: PrintOptions,
    /// The window only edits the settings.
    pub settings_only: bool,
}

/// What the preview window draws.
#[derive(Debug, Clone, PartialEq)]
pub struct PrintPreview {
    /// The image.
    pub png: Vec<u8>,
    /// Its place on the page.
    pub layout: PageLayout,
}

/// A handle that is done when the session ends.
#[derive(Debug, Default)]
pub struct Wait {
    done: Mutex<bool>,
    cv: Condvar,
}

impl Wait {
    fn finished() -> Arc<Self> {
        Arc::new(Self {
            done: Mutex::new(true),
            cv: Condvar::new(),
        })
    }

    fn release(&self) {
        // A poisoned lock still holds a plain bool
        let mut done = self.done.lock().unwrap_or_else(|e| e.into_inner());
        *done = true;
        self.cv.notify_all();
    }

    /// Whether the session ended.
    pub fn is_done(&self) -> bool {
        *self.done.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Blocks until the session ends.
    pub fn wait(&self) {
        let mut done = self.done.lock().unwrap_or_else(|e| e.into_inner());
        // The condition variable wakes spuriously: loop until released
        while !*done {
            done = self.cv.wait(done).unwrap_or_else(|e| e.into_inner());
        }
    }
}

#[derive(Default)]
struct State {
    image: Option<Vec<u8>>,
    settings_only: bool,
    active: bool,
    waiter: Option<Arc<Wait>>,
}

/// The print service.
pub struct PrintService {
    deps: PrintDeps,
    state: Mutex<State>,
}

impl PrintService {
    /// A service over its pieces.
    pub fn new(deps: PrintDeps) -> Self {
        Self {
            deps,
            state: Mutex::new(State::default()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Ends the session: forgets the image, closes the preview and releases the waiter.
    fn finish_session(&self) {
        let waiter = {
            let mut s = self.lock();
            s.active = false;
            s.image = None;
            s.waiter.take()
        };
        self.deps.windows.close_preview();
        // Whoever waits for the session is released
        if let Some(w) = waiter {
            w.release();
        }
    }

    /// The layout of `png` on the default page, `None` for bytes that are not a PNG.
    fn layout_of(&self, png: &[u8]) -> Option<PageLayout> {
        let (w, h) = png_size(png)?;
        Some(layout_image_page(
            (f64::from(w), f64::from(h)),
            (DEFAULT_PAGE_W, DEFAULT_PAGE_H),
            &self.deps.settings.get().layout_settings(),
        ))
    }

    fn send(&self, png: &[u8]) -> PrintOutcome {
        // Nothing printable
        let Some(layout) = self.layout_of(png) else {
            return PrintOutcome::Failed(Some(UNREADABLE.to_owned()));
        };
        let s = self.deps.settings.get();
        self.deps.printer.print(&PrintJob {
            png: png.to_vec(),
            layout,
            show_dialog: s.show_print_dialog,
            printer: s.default_printer_override,
        })
    }

    /// Prints an image: at once when the settings dialog is switched off, otherwise through the options window.
    pub fn print_image(&self, png: Vec<u8>) -> Arc<Wait> {
        // 1. The settings dialog is switched off: print at once with the saved settings
        if (self.deps.dont_show_settings_dialog)() {
            self.send(&png);
            return Wait::finished();
        }
        // 2. Otherwise the options window decides; the handle is done when the session ends
        let wait = Arc::new(Wait::default());
        {
            let mut s = self.lock();
            s.image = Some(png);
            s.settings_only = false;
            s.active = true;
            s.waiter = Some(Arc::clone(&wait));
        }
        self.deps.windows.open_options();
        wait
    }

    /// Opens the options window only to edit the settings.
    pub fn edit_settings(&self) {
        // Settings-only sessions have no image
        {
            let mut s = self.lock();
            s.image = None;
            s.settings_only = true;
            s.active = true;
        }
        self.deps.windows.open_options();
    }

    /// The running session, `None` when there is none.
    pub fn session(&self) -> Option<PrintSession> {
        let s = self.lock();
        // No session, nothing to show
        if !s.active {
            return None;
        }
        Some(PrintSession {
            png: s.image.clone(),
            settings: self.deps.settings.get(),
            settings_only: s.settings_only,
        })
    }

    /// Saves edited settings.
    pub fn update(&self, settings: PrintOptions) {
        self.deps.settings.set(settings);
    }

    /// The page to preview; `None` in settings-only mode or for an unreadable image.
    pub fn preview(&self) -> Option<PrintPreview> {
        let png = self.lock().image.clone()?;
        let layout = self.layout_of(&png)?;
        Some(PrintPreview { png, layout })
    }

    /// Opens the preview window.
    pub fn open_preview(&self) {
        self.deps.windows.open_preview();
    }

    /// Prints with the current settings; a printed job ends the session.
    pub fn print(&self) -> PrintOutcome {
        // Settings-only mode has nothing to print
        let Some(png) = self.lock().image.clone() else {
            return PrintOutcome::Failed(None);
        };
        let outcome = self.send(&png);
        // A printed job ends the session; a cancelled or failed one keeps the window open
        if outcome == PrintOutcome::Printed {
            self.finish_session();
        }
        outcome
    }

    /// The options window closed.
    pub fn end(&self) {
        let active = self.lock().active;
        // Closing the window ends the session even when nothing was printed
        if active {
            self.finish_session();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 100 x 50 PNG header; the service reads only the size.
    fn png() -> Vec<u8> {
        // A PNG header of 100x50
        let mut b = vec![
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R',
        ];
        b.extend_from_slice(&100u32.to_be_bytes());
        b.extend_from_slice(&50u32.to_be_bytes());
        b.resize(33, 0);
        b
    }

    #[derive(Default)]
    struct Rec {
        calls: Mutex<Vec<String>>,
        jobs: Mutex<Vec<PrintJob>>,
        settings: Mutex<PrintOptions>,
        dont_show: bool,
        result: Mutex<Option<PrintOutcome>>,
    }

    impl Rec {
        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    struct Store(Arc<Rec>);
    impl PrintSettingsStore for Store {
        fn get(&self) -> PrintOptions {
            self.0.settings.lock().unwrap().clone()
        }
        fn set(&self, s: PrintOptions) {
            *self.0.settings.lock().unwrap() = s;
            self.0.calls.lock().unwrap().push("set".into());
        }
    }
    struct Printer(Arc<Rec>);
    impl PagePrinter for Printer {
        fn print(&self, job: &PrintJob) -> PrintOutcome {
            self.0.jobs.lock().unwrap().push(job.clone());
            self.0
                .result
                .lock()
                .unwrap()
                .clone()
                .unwrap_or(PrintOutcome::Printed)
        }
    }
    struct Windows(Arc<Rec>);
    impl PrintWindows for Windows {
        fn open_options(&self) {
            self.0.calls.lock().unwrap().push("openOptions".into());
        }
        fn open_preview(&self) {
            self.0.calls.lock().unwrap().push("openPreview".into());
        }
        fn close_options(&self) {
            self.0.calls.lock().unwrap().push("closeOptions".into());
        }
        fn close_preview(&self) {
            self.0.calls.lock().unwrap().push("closePreview".into());
        }
    }

    fn setup(dont_show: bool, result: Option<PrintOutcome>) -> (PrintService, Arc<Rec>) {
        let rec = Arc::new(Rec {
            dont_show,
            result: Mutex::new(result),
            ..Default::default()
        });
        let r = Arc::clone(&rec);
        let service = PrintService::new(PrintDeps {
            settings: Arc::new(Store(Arc::clone(&rec))),
            dont_show_settings_dialog: Box::new(move || r.dont_show),
            printer: Arc::new(Printer(Arc::clone(&rec))),
            windows: Arc::new(Windows(Arc::clone(&rec))),
        });
        (service, rec)
    }

    /// Covers: [F-PIPE-04] [FS-06-01] [S-COM-07]
    #[test]
    fn dialog_off_prints_at_once_with_the_saved_settings() {
        // Dialog off prints at once
        let (s, rec) = setup(true, None);
        assert!(s.print_image(png()).is_done());
        assert!(rec.calls().is_empty());
        let jobs = rec.jobs.lock().unwrap();
        assert_eq!(jobs.len(), 1);
        let j = &jobs[0];
        assert_eq!(
            (
                j.show_dialog,
                j.printer.as_str(),
                j.layout.page_w,
                j.layout.page_h
            ),
            (true, "", 850.0, 1100.0)
        );
    }

    /// Covers: [F-PIPE-05] [S-COM-07]
    #[test]
    fn options_window_session_ends_with_the_print() {
        // The options session lasts until the print
        // The result reaches the waiter
        let (s, rec) = setup(false, None);
        let wait = s.print_image(png());
        assert_eq!(rec.calls(), ["openOptions"]);
        let session = s.session().unwrap();
        assert!(!session.settings_only);
        assert_eq!(session.settings.margin, 5.0);
        s.update(PrintOptions {
            margin: 20.0,
            default_printer_override: "PDF".into(),
            ..PrintOptions::default()
        });
        assert_eq!(rec.settings.lock().unwrap().margin, 20.0);
        assert_eq!(s.preview().unwrap().layout.clip.x, 20.0);
        s.open_preview();
        assert!(rec.calls().contains(&"openPreview".to_string()));
        assert!(!wait.is_done());
        assert_eq!(s.print(), PrintOutcome::Printed);
        assert!(wait.is_done());
        assert_eq!(rec.jobs.lock().unwrap()[0].printer, "PDF");
        assert!(s.session().is_none());
        assert!(rec.calls().contains(&"closePreview".to_string()));
    }

    /// Covers: [F-PIPE-06] [S-COM-07]
    #[test]
    fn a_failed_print_keeps_the_session_and_end_is_idempotent() {
        let (s, _rec) = setup(false, Some(PrintOutcome::Failed(None)));
        let wait = s.print_image(png());
        assert_eq!(s.print(), PrintOutcome::Failed(None));
        assert!(s.session().is_some());
        s.end();
        assert!(wait.is_done());
        assert!(s.session().is_none());
        // Ending twice is harmless
        s.end();
        let (bad, _r) = setup(
            false,
            Some(PrintOutcome::Failed(Some("Invalid printer name".into()))),
        );
        bad.print_image(png());
        assert_eq!(
            bad.print(),
            PrintOutcome::Failed(Some("Invalid printer name".into()))
        );
    }

    /// Covers: [F-PIPE-07] [S-COM-07]
    #[test]
    fn settings_only_mode_has_no_image() {
        // Settings only: no image, no preview
        let (s, rec) = setup(false, None);
        s.edit_settings();
        assert_eq!(rec.calls(), ["openOptions"]);
        let session = s.session().unwrap();
        assert!(session.png.is_none() && session.settings_only);
        assert!(s.preview().is_none());
        assert_eq!(s.print(), PrintOutcome::Failed(None));
        s.end();
    }

    /// Covers: [F-PIPE-08] [S-COM-07]
    #[test]
    fn bytes_that_are_not_a_png_cannot_be_printed() {
        // Garbage bytes are refused in both modes
        let (s, rec) = setup(true, None);
        s.print_image(vec![1, 2, 3]);
        assert!(rec.jobs.lock().unwrap().is_empty());
        let (p, _r) = setup(false, None);
        p.print_image(vec![1, 2, 3]);
        assert!(p.preview().is_none());
        assert_eq!(p.print(), PrintOutcome::Failed(Some(UNREADABLE.into())));
    }
}
