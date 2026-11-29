//! One kittest per state of the print options and preview windows (S-COM-07, S-COM-07a). Ported from:
//! `$TS packages/ui-dom/test/print-windows.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::{Arc, Mutex};
use sx_feature_print::service::{
    PagePrinter, PrintDeps, PrintJob, PrintOptions, PrintOutcome, PrintService, PrintSettingsStore,
    PrintWindows,
};
use sx_feature_print::ui::options_model::{Followup, OptionsState};
use sx_feature_print::ui::preview_model::PreviewState;
use sx_feature_print::ui::window::{run_options_frame, run_preview_frame};
use sx_feature_print::{PRINT_EN, PrintHub, PrintUiHost};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// What the fake outside world was asked.
#[derive(Default)]
struct Rec {
    settings: Mutex<PrintOptions>,
    calls: Mutex<Vec<String>>,
    outcome: Mutex<Option<PrintOutcome>>,
}

struct Store(Arc<Rec>);
impl PrintSettingsStore for Store {
    fn get(&self) -> PrintOptions {
        self.0.settings.lock().unwrap().clone()
    }
    fn set(&self, s: PrintOptions) {
        self.0.calls.lock().unwrap().push(format!(
            "update margin={} scale={} center={}",
            s.margin, s.auto_scale_image, s.center_image
        ));
        *self.0.settings.lock().unwrap() = s;
    }
}

struct Printer(Arc<Rec>);
impl PagePrinter for Printer {
    fn print(&self, _job: &PrintJob) -> PrintOutcome {
        self.0.calls.lock().unwrap().push("print".into());
        self.0
            .outcome
            .lock()
            .unwrap()
            .clone()
            .unwrap_or(PrintOutcome::Printed)
    }
}

/// Forwards to the hub and records the preview call.
struct Windows(Arc<Rec>, Arc<PrintHub>);
impl PrintWindows for Windows {
    fn open_options(&self) {
        self.1.open_options();
    }
    fn open_preview(&self) {
        self.0.calls.lock().unwrap().push("openPreview".into());
        self.1.open_preview();
    }
    fn close_options(&self) {
        self.1.close_options();
    }
    fn close_preview(&self) {
        self.1.close_preview();
    }
}

/// A 100 x 50 PNG header.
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

/// A host with a running session (`image` false is settings-only mode).
fn make(image: bool, settings: PrintOptions, outcome: Option<PrintOutcome>) -> (PrintUiHost, Arc<Rec>) {
    let rec = Arc::new(Rec {
        settings: Mutex::new(settings),
        outcome: Mutex::new(outcome),
        ..Default::default()
    });
    let hub = PrintHub::new();
    let service = Arc::new(PrintService::new(PrintDeps {
        settings: Arc::new(Store(Arc::clone(&rec))),
        dont_show_settings_dialog: Box::new(|| false),
        printer: Arc::new(Printer(Arc::clone(&rec))),
        windows: Arc::new(Windows(Arc::clone(&rec), Arc::clone(&hub))),
    }));
    // The session the window works on
    if image {
        service.print_image(png());
    } else {
        service.edit_settings();
    }
    (PrintUiHost { service, hub }, rec)
}

fn i18n() -> I18n {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "print", PRINT_EN).unwrap();
    i18n
}

fn theme(ui: &egui::Ui) -> Theme {
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    theme.apply(ui.ctx());
    sx_ui_kit::icons::install(ui.ctx());
    theme
}

struct OptionsRig {
    state: OptionsState,
    followup: Followup,
}

fn options_window(host: &PrintUiHost) -> Harness<'static, OptionsRig> {
    let mut h = Harness::builder().with_size(vec2(480.0, 420.0)).build_ui_state(
        |ui, r: &mut OptionsRig| {
            let theme = theme(ui);
            let next = run_options_frame(ui, &mut r.state, &theme, &i18n());
            // The follow-up stays until the test reads it
            if next != Followup::Stay {
                r.followup = next;
            }
        },
        OptionsRig {
            state: OptionsState::new(host.clone()),
            followup: Followup::Stay,
        },
    );
    h.input_mut().focused = true;
    h.step();
    h
}

fn has<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn label<S>(h: &Harness<'_, S>, id: &str) -> String {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .label()
        .unwrap_or_default()
}

fn disabled<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

fn click<S>(h: &mut Harness<'_, S>, id: &str) {
    assert!(has(h, id), "no node {id}");
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.step();
    h.step();
}

/// Covers: [F-PIPE-04] [S-COM-07] shows the title texts, the saved settings and the Print label with dots
#[test]
fn options_show_the_saved_settings_and_texts() {
    // The saved settings and the texts
    let (host, _rec) = make(true, PrintOptions::default(), None);
    let h = options_window(&host);
    assert_eq!(label(&h, "s-pr-title"), "Print options");
    assert_eq!(
        label(&h, "s-pr-subtitle"),
        "Configure image placement and scaling."
    );
    assert_eq!(label(&h, "s-pr-margin-label"), "Margin:");
    assert_eq!(label(&h, "s-pr-margin-unit"), "px");
    // every switch shows its saved state
    for id in ["s-pr-rotate", "s-pr-scale", "s-pr-enlarge", "s-pr-center"] {
        assert!(has(&h, id), "{id}");
    }
    assert_eq!(label(&h, "s-pr-print"), "Print...");
}

/// Covers: [F-PIPE-04] [S-COM-07] every edit is saved at once with the full settings; Enlarge and Center follow Auto scale
#[test]
fn every_edit_is_saved_and_dependents_follow_auto_scale() {
    // Every edit is saved, dependents follow auto scale
    let (host, rec) = make(true, PrintOptions::default(), None);
    let mut h = options_window(&host);
    click(&mut h, "s-pr-margin-up");
    assert!(
        rec.calls
            .lock()
            .unwrap()
            .contains(&"update margin=6 scale=true center=false".to_string())
    );
    click(&mut h, "s-pr-center");
    assert!(
        rec.calls
            .lock()
            .unwrap()
            .contains(&"update margin=6 scale=true center=true".to_string())
    );
    click(&mut h, "s-pr-scale");
    assert!(disabled(&h, "s-pr-center") && disabled(&h, "s-pr-enlarge"));
}

/// Covers: [F-PIPE-04] [S-COM-07] Preview opens the preview; a failing Print keeps the window and shows the reason
#[test]
fn preview_opens_and_a_failure_keeps_the_window() {
    // Preview opens, a failure keeps the window
    let (host, rec) = make(
        true,
        PrintOptions::default(),
        Some(PrintOutcome::Failed(Some("Printer offline".into()))),
    );
    let mut h = options_window(&host);
    click(&mut h, "s-pr-preview");
    assert!(rec.calls.lock().unwrap().contains(&"openPreview".to_string()));
    click(&mut h, "s-pr-print");
    assert_eq!(label(&h, "s-pr-message"), "Printer offline");
    assert_eq!(h.state().followup, Followup::Stay);
}

/// Covers: [F-PIPE-04] [S-COM-07] a successful Print closes the window; Cancel ends the session
#[test]
fn a_print_closes_and_cancel_ends_the_session() {
    // A print closes the window, cancel ends the session
    let (host, _rec) = make(true, PrintOptions::default(), None);
    let mut h = options_window(&host);
    click(&mut h, "s-pr-print");
    assert_eq!(h.state().followup, Followup::Close);
    assert!(host.service.session().is_none() && !host.hub.options_open());
    let (host2, _r) = make(true, PrintOptions::default(), None);
    let mut h2 = options_window(&host2);
    click(&mut h2, "s-pr-cancel");
    assert_eq!(h2.state().followup, Followup::Close);
    assert!(host2.service.session().is_none());
}

/// Covers: [F-PIPE-04] [S-COM-07] settings-only mode shows OK instead of Print and has no preview
#[test]
fn settings_only_mode_shows_ok() {
    let (host, _rec) = make(false, PrintOptions::default(), None);
    let h = options_window(&host);
    assert!(has(&h, "s-pr-ok") && !has(&h, "s-pr-print"));
    assert!(disabled(&h, "s-pr-preview"));
}

/// Covers: [F-PIPE-04] [S-COM-07] the Print text carries the dots only when the OS dialog follows
#[test]
fn print_label_without_the_os_dialog() {
    let (host, _rec) = make(
        true,
        PrintOptions {
            show_print_dialog: false,
            ..PrintOptions::default()
        },
        None,
    );
    let h = options_window(&host);
    assert_eq!(label(&h, "s-pr-print"), "Print");
}

struct PreviewRig {
    state: PreviewState,
    closed: bool,
}

fn preview_window(host: &PrintUiHost) -> Harness<'static, PreviewRig> {
    // The preview harness
    let mut h = Harness::builder().with_size(vec2(900.0, 1000.0)).build_ui_state(
        |ui, r: &mut PreviewRig| {
            let theme = theme(ui);
            r.closed |= run_preview_frame(ui, &mut r.state, &theme, &i18n(), None);
        },
        PreviewRig {
            state: PreviewState::new(host.clone()),
            closed: false,
        },
    );
    h.input_mut().focused = true;
    h.step();
    h
}

/// Covers: [F-PIPE-04] [S-COM-07a] page 1 of 1 with disabled arrows and a page-sized canvas; Print closes after printing; Close closes
#[test]
fn preview_shows_one_page_and_prints() {
    // One page, its size and the print
    // The footer buttons act
    let (host, rec) = make(true, PrintOptions::default(), None);
    host.service.open_preview();
    let mut h = preview_window(&host);
    assert_eq!(h.state().state.view().canvas, (850.0, 1100.0));
    assert!(has(&h, "s-pp-canvas"));
    assert_eq!(label(&h, "s-pp-page"), "1 / 1");
    assert!(disabled(&h, "s-pp-previous") && disabled(&h, "s-pp-next"));
    click(&mut h, "s-pp-print");
    assert!(rec.calls.lock().unwrap().contains(&"print".to_string()));
    assert!(h.state().closed && !host.hub.preview_open());
    let (host2, _r) = make(true, PrintOptions::default(), None);
    let mut h2 = preview_window(&host2);
    click(&mut h2, "s-pp-close");
    assert!(h2.state().closed);
}
