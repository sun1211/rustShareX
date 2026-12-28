//! The toast window moves itself to the place its placement setting names, once per toast (FR-51, v4/03 A-6).
//!
//! Spec (`$TS` = commit `6f1119d1`): `toast-notifier.ts` shows the window at `toastPosition(placement, workArea, size)`
//! with the work area of the display nearest the cursor (`notifications.ts`), the margin 10 and `Math.round` centring;
//! the original `NotificationForm` does the same for `ToastWindowPlacement`. The fake screen of these tests is the
//! `single` layout (320x200 at 1x, primary), the toast window 400x68 points, the size of the card in the old picture
//! `s-shell-08` (`ViewportKind::Toast`); while the pointer is over a toast with buttons the window is 35 points higher
//! for the button row (`toast_height`).
//! Covers: [FS-16-01] [S-SHELL-08] [UI-S-03-03]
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
        .with_size(egui::vec2(400.0, 68.0))
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), Rig::new())
}

/// Shows a toast with `placement` ("TopLeft", …) and runs one frame; the positions the window asked the OS for.
fn positions_after_show(h: &mut Harness<'_, Rig>, placement: &str) -> Vec<egui::Pos2> {
    positions_after_show_context(h, placement, json!({ "title": "ShareX", "text": "Done" }))
}

/// Shows a toast of `context` with `placement` and runs one frame; the positions the window asked the OS for.
fn positions_after_show_context(
    h: &mut Harness<'_, Rig>,
    placement: &str,
    context: Value,
) -> Vec<egui::Pos2> {
    let params: Value = json!({
        "context": context,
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

/// The nine placements put the 400x68 window in the 320x200 work area with a 10 point margin (the window is wider than this
/// small screen, so the right and centre columns have negative x).
#[test]
fn each_placement_sends_the_window_to_its_corner_edge_or_centre() {
    // One row per placement: the top-left corner of the window
    let rows = [
        ("TopLeft", (10.0, 10.0)),
        ("TopCenter", (-40.0, 10.0)),
        ("TopRight", (-90.0, 10.0)),
        ("MiddleLeft", (10.0, 66.0)),
        ("MiddleCenter", (-40.0, 66.0)),
        ("MiddleRight", (-90.0, 66.0)),
        ("BottomLeft", (10.0, 122.0)),
        ("BottomCenter", (-40.0, 122.0)),
        ("BottomRight", (-90.0, 122.0)),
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
        vec![egui::pos2(-90.0, 122.0)]
    );
}

/// The `InnerSize` commands of the last frame.
fn sizes(h: &Harness<'_, Rig>) -> Vec<egui::Vec2> {
    // A frame with no output for the window has no resizes
    let Some(root) = h.output().viewport_output.get(&egui::ViewportId::ROOT) else {
        // Nothing was sent
        return Vec::new();
    };
    // Only the resizes of the window matter here
    root.commands
        .iter()
        .filter_map(|command| {
            // A resize carries its size, every other command is skipped
            if let egui::ViewportCommand::InnerSize(v) = command {
                Some(*v)
            } else {
                None
            }
        })
        .collect()
}

/// The window is the card's size, 400 x 68, and while the pointer is over a toast with buttons it is 35 points higher (the
/// 1 px line and the 34 px button row); a bottom placement keeps its 10 point margin, so the window moves up by the same
/// 35 points, and back when the pointer leaves.
#[test]
fn the_window_is_the_card_and_grows_by_the_button_row_while_hovered() {
    let mut h = harness();
    // 1. A toast of an image file has the default buttons: the card alone, 400 x 68, at the bottom margin
    let context =
        json!({ "title": "ShareX", "text": "Done", "filePath": "/tmp/shot.png", "isImageFile": true });
    assert_eq!(
        positions_after_show_context(&mut h, "BottomRight", context),
        vec![egui::pos2(-90.0, 122.0)]
    );
    assert_eq!(sizes(&h), vec![egui::vec2(400.0, 68.0)]);
    // 2. The pointer comes over it: 103 high, its top edge 35 points higher
    h.hover_at(egui::pos2(200.0, 30.0));
    h.step();
    assert_eq!(sizes(&h), vec![egui::vec2(400.0, 103.0)]);
    assert_eq!(positions(&h), vec![egui::pos2(-90.0, 87.0)]);
    // 3. The pointer stays: nothing more is sent
    h.step();
    assert!(
        sizes(&h).is_empty() && positions(&h).is_empty(),
        "{:?} {:?}",
        sizes(&h),
        positions(&h)
    );
    // 4. The pointer leaves: back to the card alone
    h.hover_at(egui::pos2(900.0, 900.0));
    h.step();
    assert_eq!(sizes(&h), vec![egui::vec2(400.0, 68.0)]);
    assert_eq!(positions(&h), vec![egui::pos2(-90.0, 122.0)]);
}

/// Covers: [S-SHELL-08][FS-16-01] owner review 2026-12-28 #12: the window is as high as its message needs and a bottom placement keeps its
/// margin; it stops at the 300 points of the original's `ToastWindowSize`, and a longer message scrolls inside
#[test]
fn the_window_is_as_high_as_its_message_and_at_most_300() {
    let mut h = harness();
    let mut shown = |text: String| {
        let at =
            positions_after_show_context(&mut h, "BottomRight", json!({ "title": "ShareX", "text": text }));
        (at[0], sizes(&h)[0])
    };
    // 1. Three lines: two rows of 18 points more than the one-line card, and the bottom edge stays at 190
    let (at, size) = shown("one\ntwo\nthree".to_owned());
    assert_eq!(size, egui::vec2(400.0, 104.0));
    assert_eq!(at.y + size.y, 190.0);
    // 2. A message longer than any notice
    let (_, size) = shown("word ".repeat(2000));
    assert_eq!(size, egui::vec2(400.0, 300.0));
    // 3. A short one is back at the size of the old picture
    let (_, size) = shown("Done".to_owned());
    assert_eq!(size, egui::vec2(400.0, 68.0));
}

/// A toast without a file has no executable button (`can_execute`), so hovering it adds no row: the window stays 400 x 68.
#[test]
fn a_toast_without_buttons_keeps_the_card_size_when_hovered() {
    let mut h = harness();
    // 1. The old picture's toast: a title and a text, nothing to act on
    assert_eq!(
        positions_after_show(&mut h, "BottomRight"),
        vec![egui::pos2(-90.0, 122.0)]
    );
    assert_eq!(sizes(&h), vec![egui::vec2(400.0, 68.0)]);
    // 2. The pointer over it changes nothing
    h.hover_at(egui::pos2(200.0, 30.0));
    h.step();
    assert!(
        sizes(&h).is_empty() && positions(&h).is_empty(),
        "{:?} {:?}",
        sizes(&h),
        positions(&h)
    );
}

/// Covers: [S-SHELL-08] owner review 2026-12-28 #1: the toast window is see-through, so only the bordered card with its round
/// corners shows; an opaque window is a plain rectangle in the theme's background around the card, and stays while the card fades.
#[test]
fn the_toast_window_is_see_through_around_its_card() {
    let builder = ToastWindow::default().configure(egui::ViewportBuilder::default());
    // The shell paints no background, and the renderer clears to nothing, only for a window that asks for this
    assert_eq!(builder.transparent, Some(true));
}
