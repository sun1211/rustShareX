//! The toast window asks for a frame only for a reason (plan v6 card C2).
//!
//! Spec: card C2 (1) "a frame is requested only for: input, an animation with a deadline, a task or progress that changed, or a
//! result that arrived", (2) "toast fade 33 ms (30 fps)", (3) "a toast whose lifetime has not changed paints nothing between
//! state changes", (5) "after the last animation ends no frame is requested". Before the card the toast asked for the next
//! frame on every frame for as long as it lived (60 frames a second for seconds). The delay egui reports for a frame
//! (`repaint_delay`: zero is "again now", `Duration::MAX` is "no frame wanted") is what the OS loop obeys.
//! Run: `cargo test -p sx-feature-notifications --features ui --test ui_repaint`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use serde_json::json;
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_feature_notifications::ui::ToastWindow;
use sx_feature_notifications::{NOTIFICATIONS_EN, Notifications};
use sx_kernel::KernelBuilder;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_shell::intents::Intents;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The kernel, the window under test and what it needs to draw.
struct Rig {
    k: TestKernel,
    window: ToastWindow,
    theme: Theme,
    i18n: I18n,
    intents: Intents,
}

impl Rig {
    fn new() -> Self {
        let p = fake_platform();
        let k = TestKernel::with(KernelBuilder::new().add(Notifications::new(&p)))
            .platform(p)
            .start()
            .unwrap();
        let mut i18n = I18n::new();
        // The window's strings
        for (feature, ftl) in [("kernel", KERNEL_EN), ("notifications", NOTIFICATIONS_EN)] {
            i18n.add_resource("en", feature, ftl).unwrap();
        }
        Self {
            k,
            window: ToastWindow::default(),
            theme: Theme::new(Mode::Dark, Accent::default_accent()),
            i18n,
            intents: Intents::default(),
        }
    }

    /// One frame of the window over the kernel's current state.
    fn frame(&mut self, ui: &mut egui::Ui) {
        // The look the real window has, then the window over a fresh view of the state
        sx_ui_kit::icons::install(ui.ctx());
        sx_ui_kit::fonts::install(ui.ctx());
        let view = self.k.view();
        let mut cx = WindowCx {
            theme: &self.theme,
            view: &view,
            i18n: &self.i18n,
            intents: &mut self.intents,
        };
        self.window.show(ui, &mut cx);
    }
}

/// A harness whose every step is `dt` seconds.
fn harness(dt: f32) -> Harness<'static, Rig> {
    Harness::builder()
        .with_size(egui::vec2(400.0, 68.0))
        .with_step_dt(dt)
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), Rig::new())
}

/// Shows a toast that stays `shown` seconds and fades for `fade`.
fn show(h: &mut Harness<'_, Rig>, shown: f64, fade: f64) {
    let params = json!({
        "context": { "title": "ShareX", "text": "Done" },
        "settings": { "toastWindowDuration": shown, "toastWindowFadeDuration": fade },
    });
    h.state_mut()
        .k
        .dispatch_as(Origin::Ui, "notifications.show", params)
        .unwrap();
}

/// The delay the last frame asked for before the next one.
fn delay(h: &Harness<'_, Rig>) -> Duration {
    h.output()
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .map_or(Duration::MAX, |root| root.repaint_delay)
}

/// Covers: [C2-1] a window with no toast asks for no frame.
#[test]
fn a_window_with_no_toast_asks_for_no_frame() {
    let mut h = harness(0.1);
    h.step();
    h.step();
    assert_eq!(delay(&h), Duration::MAX);
}

/// Covers: [C2-3] a toast that is only shown sleeps until its fade starts: no frame in between.
#[test]
fn a_shown_toast_sleeps_until_its_fade_starts() {
    let mut h = harness(0.1);
    show(&mut h, 10.0, 1.0);
    // A few frames to settle (the window places itself on the first)
    for _ in 0..4 {
        h.step();
    }
    let wait = delay(&h);
    // About 10 s minus the 0.4 s that passed; certainly not "now" and not a frame time
    assert!(
        wait > Duration::from_secs(8) && wait < Duration::from_secs(11),
        "the window asked again after {wait:?}"
    );
}

/// Covers: [C2-2] a toast that is fading asks every 33 ms, and nothing once it is closed.
#[test]
fn a_toast_fade_asks_every_33_ms_and_stops() {
    let mut h = harness(0.05);
    show(&mut h, 0.5, 1.0);
    // Past the shown time: the fade has started
    for _ in 0..14 {
        h.step();
    }
    assert_eq!(delay(&h), Duration::from_millis(33), "during the fade");
    // Past the fade: the toast is closed and the window asks for nothing
    for _ in 0..30 {
        h.step();
    }
    assert_eq!(delay(&h), Duration::MAX, "after the toast closed");
}
