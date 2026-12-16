//! The authorization window (S-DEST-02), shown while a browser sign-in runs, laid out as the old dialog: the old picture
//! `s-dest-02` is 500 x 196. Ported from: `$TS editors.tsx` `renderWaiting`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_feature_upload::UPLOAD_EN;
use sx_feature_upload::ui::oauth::show_authorization;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_shell::ViewportKind;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// What the window draws with and how often it asked to cancel.
struct Rig {
    cancels: u32,
    theme: Theme,
    i18n: I18n,
}

/// The window at its own size, drawn over the whole of it as the shell does.
fn harness() -> Harness<'static, Rig> {
    let mut i18n = I18n::new();
    // The catalogs the window draws its texts from
    for (feature, ftl) in [
        ("kernel", KERNEL_EN),
        ("shell", sx_shell::SHELL_EN),
        ("upload", UPLOAD_EN),
    ] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    let rig = Rig {
        cancels: 0,
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        i18n,
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(500.0, 196.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                // Each frame installs the look and draws the window
                sx_ui_kit::fonts::install(ui.ctx());
                rig.theme.apply(ui.ctx());
                sx_ui_kit::icons::install(ui.ctx());
                let room = ui.ctx().content_rect();
                let mut window = ui.new_child(egui::UiBuilder::new().max_rect(room));
                rig.cancels += u32::from(show_authorization(&mut window, &rig.theme, &rig.i18n));
            },
            rig,
        );
    h.input_mut().focused = true;
    // The bar never stops moving, so the window is stepped, not run until quiet
    h.run_steps(8);
    h
}

/// The rectangle of a node, as whole points.
fn rect_of(h: &Harness<'_, Rig>, id: &str) -> [f32; 4] {
    let r = h.get_by(|n| n.author_id() == Some(id)).rect();
    [r.left(), r.top(), r.right(), r.bottom()]
}

/// The painted track of the bar: the one 6 point high rectangle in the pressed-control colour.
fn track_of(h: &Harness<'_, Rig>) -> [f32; 4] {
    let colour = h.state().theme.palette().control_pressed;
    let track = h.output().shapes.iter().find_map(|s| {
        // Only a rectangle of that colour and height is the track
        let egui::Shape::Rect(r) = &s.shape else {
            return None; // texts and meshes
        };
        let is_track = r.fill == colour && (r.rect.height() - 6.0).abs() < 0.5;
        is_track.then_some(r.rect)
    });
    let r = track.expect("the track of the bar");
    [r.left(), r.top(), r.right(), r.bottom()]
}

/// Every side within 2 points: the old picture is of the dialog card, whose 1 px border a window of its own does not have.
fn assert_near(got: [f32; 4], want: [f32; 4], what: &str) {
    // Side by side, so a failure names the whole rectangle
    let near = got.iter().zip(want).all(|(g, w)| (g - w).abs() <= 2.0);
    assert!(near, "{what}: {got:?}, the old picture has {want:?}");
}

/// Covers: [UI-S-06-02] the window is the old dialog: a tile and "Authorization", the text, a bar with no value and Cancel at
/// the right of the footer, at the size the old picture has
#[test]
fn the_sign_in_window_is_laid_out_as_the_old_dialog() {
    let h = harness();
    assert_eq!(ViewportKind::OauthListener.default_size(), (500, 196));
    h.get_by_label("Authorization");
    h.get_by_label("Waiting for authorization in your browser to complete...");
    // The parts where the old picture has them
    assert_near(rect_of(&h, "s-dest-02-tile"), [21.0, 20.0, 65.0, 64.0], "tile");
    assert_near(track_of(&h), [21.0, 114.0, 479.0, 120.0], "bar");
    assert_near(
        rect_of(&h, "s-dest-02-cancel"),
        [407.0, 149.0, 479.0, 183.0],
        "Cancel",
    );
    // The window has the colour of the old card
    let card = h.state().theme.palette().bg_elevated;
    let filled = h.output().shapes.iter().any(|s| {
        // Only a rectangle as large as the window is its background
        matches!(&s.shape, egui::Shape::Rect(r) if r.fill == card && r.rect.width() >= 500.0 && r.rect.height() >= 196.0)
    });
    assert!(filled, "the card colour");
    // An unknown wait has no value
    let bar = h.get_by(|n| n.author_id() == Some("s-dest-02-progress"));
    assert_eq!(bar.accesskit_node().numeric_value(), None);
}

/// Covers: [UI-S-06-02] Cancel asks to stop the wait, once per press; nothing asks before it
#[test]
fn cancel_of_the_sign_in_window_asks_to_stop() {
    let mut h = harness();
    // Nothing is asked before the press
    assert_eq!(h.state().cancels, 0);
    h.get_by(|n| n.author_id() == Some("s-dest-02-cancel")).click();
    h.run_steps(4);
    assert_eq!(h.state().cancels, 1);
}
