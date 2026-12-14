//! The toast window moves itself to the place its placement setting names, once per toast (FR-51, v4/03 A-6).
//!
//! Spec (`$TS` = commit `6f1119d1`): `toast-notifier.ts` shows the window at `toastPosition(placement, workArea, size)`
//! with the work area of the display nearest the cursor (`notifications.ts`), the margin 10 and `Math.round` centring;
//! the original `NotificationForm` does the same for `ToastWindowPlacement`. The fake screen of these tests is the
//! `single` layout (320x200 at 1x, primary), the toast window 320x96 points (`ViewportKind::Toast`).
//! Covers: [FS-16-01] [S-SHELL-08]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use serde_json::{Value, json};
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

fn harness() -> Harness<'static, Rig> {
    Harness::builder()
        .with_size(egui::vec2(320.0, 96.0))
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), Rig::new())
}

/// Shows a toast with `placement` ("TopLeft", …) and runs one frame; the positions the window asked the OS for.
fn positions_after_show(h: &mut Harness<'_, Rig>, placement: &str) -> Vec<egui::Pos2> {
    let params: Value = json!({
        "context": { "title": "ShareX", "text": "Done" },
        "settings": { "toastWindowPlacement": placement },
    });
    h.state_mut()
        .k
        .dispatch_as(Origin::Ui, "notifications.show", params)
        .unwrap();
    h.step();
    positions(h)
}

/// The `OuterPosition` commands of the last frame.
fn positions(h: &Harness<'_, Rig>) -> Vec<egui::Pos2> {
    // A frame with no output for the window has no moves
    let Some(root) = h.output().viewport_output.get(&egui::ViewportId::ROOT) else {
        // Nothing was sent
        return Vec::new();
    };
    // Only the moves of the window matter here
    root.commands
        .iter()
        .filter_map(|command| {
            // A move carries its position, every other command is skipped
            if let egui::ViewportCommand::OuterPosition(p) = command {
                Some(*p)
            } else {
                None
            }
        })
        .collect()
}

/// The nine placements put the 320x96 window in the 320x200 work area with a 10 point margin.
#[test]
fn each_placement_sends_the_window_to_its_corner_edge_or_centre() {
    // One row per placement: the top-left corner of the window
    let rows = [
        ("TopLeft", (10.0, 10.0)),
        ("TopCenter", (0.0, 10.0)),
        ("TopRight", (-10.0, 10.0)),
        ("MiddleLeft", (10.0, 52.0)),
        ("MiddleCenter", (0.0, 52.0)),
        ("MiddleRight", (-10.0, 52.0)),
        ("BottomLeft", (10.0, 94.0)),
        ("BottomCenter", (0.0, 94.0)),
        ("BottomRight", (-10.0, 94.0)),
    ];
    // Each placement is checked on its own window
    for (placement, (x, y)) in rows {
        let mut h = harness();
        assert_eq!(
            positions_after_show(&mut h, placement),
            vec![egui::pos2(x, y)],
            "{placement}"
        );
    }
}

/// The window is placed once per toast: later frames of the same toast leave it where the user may have dragged it, and
/// the next toast is placed again.
#[test]
fn the_window_is_placed_once_per_toast() {
    let mut h = harness();
    assert_eq!(
        positions_after_show(&mut h, "TopLeft"),
        vec![egui::pos2(10.0, 10.0)]
    );
    // Same toast, next frames: nothing is sent
    h.step();
    assert!(positions(&h).is_empty(), "{:?}", positions(&h));
    h.step();
    assert!(positions(&h).is_empty(), "{:?}", positions(&h));
    // A new toast with another placement moves the window again
    assert_eq!(
        positions_after_show(&mut h, "BottomRight"),
        vec![egui::pos2(-10.0, 94.0)]
    );
}
