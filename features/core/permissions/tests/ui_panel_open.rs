//! The Checklist page asks for a read when it is first drawn (plan v6 card S1, decision D15): the start-up read leaves the FFmpeg
//! lookup out (`ffmpeg -version` is a child process), so the page that shows the FFmpeg row asks for it itself, once, and does
//! not wait for its window to gain the focus (a window opened behind another may never gain it).
//!
//! Covers: [S1-4]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui::{Context, RawInput, ViewportId, ViewportInfo};
use sx_feature_permissions::PERMISSIONS_EN;
use sx_feature_permissions::ui::panel::ChecklistPanel;
use sx_kernel::KernelBuilder;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::testing::TestKernel;
use sx_shell::panels::{PagePanel, PanelEvent};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// One frame of the panel in a window that reports it has no focus; the events it asks for.
fn frame(
    ctx: &Context,
    panel: &ChecklistPanel,
    theme: &Theme,
    i18n: &I18n,
    kernel: &TestKernel,
    time: f64,
) -> Vec<PanelEvent> {
    let mut input = RawInput {
        time: Some(time),
        ..RawInput::default()
    };
    // The window is not the focused one
    input.viewports.insert(
        ViewportId::ROOT,
        ViewportInfo {
            focused: Some(false),
            ..ViewportInfo::default()
        },
    );
    let view = kernel.view();
    let mut events = Vec::new();
    let output = ctx.run_ui(input, |ui| events = panel.show(ui, theme, i18n, &view));
    // Nothing paints here
    output.drop_without_applying_deltas();
    events
}

/// Whether `events` hold a `permissions.refresh` that leaves the FFmpeg lookup on (the default).
fn asks_for_a_full_refresh(events: &[PanelEvent]) -> bool {
    events.iter().any(|event| {
        matches!(event, PanelEvent::Run { id, params }
            if id == "permissions.refresh" && params.get("lookupFfmpeg").is_none_or(|v| v == true))
    })
}

/// Covers: [S1-4] the first frame of the page asks for a read although its window has no focus; later frames do not.
#[test]
fn the_page_asks_for_a_read_when_it_is_first_drawn() {
    let kernel = TestKernel::with(KernelBuilder::new()).start().unwrap();
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "permissions", PERMISSIONS_EN).unwrap();
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    let ctx = Context::default();
    let panel = ChecklistPanel::default();
    // The first frame: the read is asked for, with the FFmpeg lookup on
    let first = frame(&ctx, &panel, &theme, &i18n, &kernel, 0.0);
    assert!(
        asks_for_a_full_refresh(&first),
        "the first frame asked for nothing: {first:?}"
    );
    // The frames after it ask for nothing more
    for step in 1..6 {
        let later = frame(&ctx, &panel, &theme, &i18n, &kernel, f64::from(step) / 60.0);
        assert!(
            !asks_for_a_full_refresh(&later),
            "frame {step} asked again: {later:?}"
        );
    }
}
