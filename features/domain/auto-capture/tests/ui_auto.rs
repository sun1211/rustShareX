//! Kittests of the auto capture window (S-CAP-05), ported from `$TS packages/ui-dom/test/auto-capture-window.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_feature_auto_capture::ui::model::{Mode, build_view};
use sx_feature_auto_capture::ui::render::{AutoAction, Look, WindowState, render_window};
use sx_feature_auto_capture::{AUTO_CAPTURE_EN, AutoCaptureOptions, AutoCaptureState, Region};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode as ThemeMode, Theme};

/// What the window is fed with and what it answered.
struct Rig {
    options: AutoCaptureOptions,
    state: AutoCaptureState,
    window: WindowState,
    actions: Vec<AutoAction>,
}

fn text<S>(h: &Harness<'_, S>, id: &str) -> String {
    let node = h.get_by(|n| n.author_id() == Some(id));
    let node = node.accesskit_node();
    node.label().or_else(|| node.value()).unwrap_or_default()
}

fn disabled<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

fn window(options: AutoCaptureOptions) -> Harness<'static, Rig> {
    // The window over a rig, stepped twice so the accessibility tree exists
    let mut h = Harness::builder()
        .with_size(egui::vec2(520.0, 420.0))
        .build_ui_state(
            |ui, s: &mut Rig| {
                let mut i18n = I18n::new();
                i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
                i18n.add_resource("en", "auto", AUTO_CAPTURE_EN).unwrap();
                // The dark theme the app starts with
                let theme = Theme::new(ThemeMode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                // The view comes from the rig, and the actions flow back into it
                let view = build_view(&s.options, &s.state, s.window.picked);
                let actions = render_window(ui, &look, &view, &mut s.window);
                s.actions.extend(actions);
            },
            Rig {
                options,
                state: AutoCaptureState::default(),
                window: WindowState::default(),
                actions: Vec::new(),
            },
        );
    h.step();
    h.step();
    h
}

fn click<S>(h: &mut Harness<'_, S>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.step();
    h.step();
}

/// Covers: [F-AUTO-01] without a region it starts in fullscreen mode, shows 'No region selected', and Start works
#[test]
fn without_a_region_it_starts_fullscreen_and_start_works() {
    // Defaults: no region
    let mut h = window(AutoCaptureOptions::default());
    assert_eq!(text(&h, "auto-region-text"), "No region selected");
    assert!(text(&h, "auto-status").contains("Ready"));
    assert!(disabled(&h, "auto-select-region"));
    click(&mut h, "auto-start-stop");
    assert_eq!(h.state().actions, vec![AutoAction::Start]);
}

/// Covers: [F-AUTO-01] custom region mode shows the stored region; Select region asks the host; Fullscreen forgets the region
#[test]
fn custom_region_mode_shows_the_region_and_fullscreen_forgets_it() {
    // A stored region puts the window in region mode
    let options = AutoCaptureOptions {
        region: Some(Region {
            x: 1,
            y: 2,
            width: 30,
            height: 40,
        }),
        ..AutoCaptureOptions::default()
    };
    let mut h = window(options);
    assert_eq!(text(&h, "auto-region-text"), "X: 1, Y: 2, Width: 30, Height: 40");
    click(&mut h, "auto-select-region");
    click(&mut h, "auto-mode-fullscreen");
    assert_eq!(
        h.state().actions,
        vec![AutoAction::SelectRegion, AutoAction::Fullscreen]
    );
    // Back to the custom mode: the stored region still starts
    click(&mut h, "auto-mode-region");
    assert!(!disabled(&h, "auto-start-stop"));
}

/// Covers: [F-AUTO-01] custom mode without a region cannot start
#[test]
fn custom_mode_without_a_region_cannot_start() {
    // Choose custom with nothing stored
    let mut h = window(AutoCaptureOptions::default());
    click(&mut h, "auto-mode-region");
    assert_eq!(h.state().window.picked, Some(Mode::Region));
    assert!(disabled(&h, "auto-start-stop"));
}

/// Covers: [F-AUTO-01] the options write through to the host; while running the status shows the time left and the options lock
#[test]
fn options_write_through_and_a_running_status_locks_them() {
    // Edit the repeat time and the boxes
    let mut h = window(AutoCaptureOptions::default());
    click(&mut h, "auto-repeat-up");
    click(&mut h, "auto-minimize");
    click(&mut h, "auto-wait");
    assert_eq!(
        h.state().actions,
        vec![
            AutoAction::Repeat(61.0),
            AutoAction::Minimize(false),
            AutoAction::Wait(false)
        ]
    );
    // A running status shows the countdown and Stop
    h.state_mut().state = AutoCaptureState {
        running: true,
        count: 3,
        seconds_left: 12,
        percent: 60.0,
        ..AutoCaptureState::default()
    };
    h.step();
    h.step();
    assert!(text(&h, "auto-status").contains("Time left: 12 s (60%) — Total: 3"));
    assert!(disabled(&h, "auto-minimize"));
    h.state_mut().actions.clear();
    click(&mut h, "auto-start-stop");
    assert_eq!(h.state().actions, vec![AutoAction::Stop]);
}
