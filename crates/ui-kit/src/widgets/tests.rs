//! Widget tests: pure looks, then real widgets driven through `egui_kittest` and checked via the AccessKit tree.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::look::{
    ButtonVariant, Interaction, get_button_look, get_indeterminate_span, get_progress_fraction,
    get_toggle_look, get_toggled,
};
use super::{
    ButtonSpec, OverlayCardSpec, TileTone, ToggleKind, button, button_ex, measure_button_ex, overlay_card,
    progress_bar, toggle,
};
use crate::icons::Icon;
use crate::theme::{Accent, Mode, Theme};
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

/// A dark theme with the default accent.
fn dark() -> Theme {
    Theme::new(Mode::Dark, Accent::default_accent())
}

/// A fully enabled, idle interaction.
fn idle() -> Interaction {
    Interaction {
        enabled: true,
        ..Interaction::default()
    }
}

/// Covers: [F-WIDGETS] an active default button is the accent with its readable foreground and ignores hover.
#[test]
fn active_button_uses_accent_and_ignores_hover() {
    let t = dark();
    // Resting and hovered looks of an active button
    let rest = get_button_look(&t, ButtonVariant::Default, true, idle());
    let hover = get_button_look(
        &t,
        ButtonVariant::Default,
        true,
        Interaction {
            hovered: true,
            ..idle()
        },
    );
    assert_eq!(rest.fill, t.accent.start);
    assert_eq!(rest.text, t.accent.foreground);
    assert_eq!(rest.fill, hover.fill);
}

/// Covers: [F-WIDGETS] hover, press and disabled change the default button as design-system §6 says.
#[test]
fn default_button_states() {
    let t = dark();
    let p = t.palette();
    let look = |i| get_button_look(&t, ButtonVariant::Default, false, i);
    assert_eq!(look(idle()).fill, p.control_bg);
    assert_eq!(
        look(Interaction {
            hovered: true,
            ..idle()
        })
        .fill,
        p.control_hover
    );
    assert_eq!(
        look(Interaction {
            hovered: true,
            pressed: true,
            ..idle()
        })
        .fill,
        p.control_pressed
    );
    // Disabled never reacts to the pointer and is dimmed
    let off = look(Interaction {
        hovered: true,
        pressed: true,
        enabled: false,
        ..idle()
    });
    assert_eq!(off.fill, p.control_bg.gamma_multiply(0.35));
    assert_ne!(off.text, p.text);
    // The focus ring only exists while focused
    assert_eq!(look(idle()).focus.width, 0.0);
    assert_eq!(
        look(Interaction {
            focused: true,
            ..idle()
        })
        .focus
        .width,
        2.0
    );
}

/// Covers: [F-WIDGETS] a Transparent button never has a background, even when active, hovered or pressed.
#[test]
fn transparent_button_never_fills() {
    let t = dark();
    // Both active and inactive, with the strongest pointer state
    for active in [false, true] {
        let i = Interaction {
            hovered: true,
            pressed: true,
            ..idle()
        };
        assert_eq!(
            get_button_look(&t, ButtonVariant::Transparent, active, i).fill,
            egui::Color32::TRANSPARENT
        );
    }
}

/// Covers: [LAY-HIST] the danger button is the cancel red with white text (`.btn.danger.solid`), lighter while hovered, and the
/// accent fill of an active button never replaces it.
#[test]
fn danger_button_is_red_with_white_text() {
    let t = dark();
    // At rest, with and without the active flag
    for active in [false, true] {
        let look = get_button_look(&t, ButtonVariant::Danger, active, idle());
        assert_eq!(look.fill, egui::Color32::from_rgb(220, 38, 38));
        assert_eq!(look.text, egui::Color32::WHITE);
        assert_eq!(look.border, egui::Color32::TRANSPARENT);
    }
    // Hovered: the lighter red `#EF4444`
    let hot = Interaction {
        hovered: true,
        ..idle()
    };
    assert_eq!(
        get_button_look(&t, ButtonVariant::Danger, false, hot).fill,
        egui::Color32::from_rgb(0xEF, 0x44, 0x44)
    );
}

/// Covers: [F-WIDGETS] toggles are accent when on, control colours when off, in both modes.
#[test]
fn toggle_look_follows_state_and_mode() {
    // Both modes use the accent for "on"
    for mode in [Mode::Dark, Mode::Light] {
        let t = Theme::new(mode, Accent::default_accent());
        assert_eq!(get_toggle_look(&t, true, idle()).fill, t.accent.start);
        assert_eq!(get_toggle_look(&t, false, idle()).fill, t.palette().control_bg);
    }
}

/// Covers: [F-WIDGETS] progress fractions clamp and NaN is empty; the indeterminate span stays inside the track.
#[test]
fn progress_math_edges() {
    assert_eq!(get_progress_fraction(-1.0), 0.0);
    assert_eq!(get_progress_fraction(2.0), 1.0);
    assert_eq!(get_progress_fraction(f32::NAN), 0.0);
    assert_eq!(get_progress_fraction(0.25), 0.25);
    // Sample a whole sweep: always within 0..=1 and ordered
    for step in 0..120 {
        let (a, b) = get_indeterminate_span(f64::from(step) / 50.0);
        assert!(
            (0.0..=1.0).contains(&a) && (0.0..=1.0).contains(&b) && a <= b,
            "{a} {b}"
        );
    }
    assert!(get_toggled(false, true));
    assert!(!get_toggled(true, true));
    assert!(get_toggled(true, false));
}

/// Covers: [F-WIDGETS] a button publishes its stable id and name, and a click reaches the caller.
/// Ports: R5-05 primitives#1
#[test]
fn button_has_author_id_label_and_clicks() {
    let mut clicks = 0;
    let mut harness = Harness::new_ui(|ui| {
        let t = dark();
        t.apply(ui.ctx());
        // Count only real clicks
        clicks += u32::from(button(ui, &t, "s-save", "Save", ButtonVariant::Default, false, true).clicked());
    });
    harness.run();
    // Stable id, role and accessible name
    let node = harness.get_by(|n| n.author_id() == Some("s-save"));
    assert_eq!(node.accesskit_node().role(), Role::Button);
    assert_eq!(node.accesskit_node().label().as_deref(), Some("Save"));
    // One real click must reach the caller exactly once
    harness.get_by_label("Save").click();
    harness.run();
    drop(harness);
    assert_eq!(clicks, 1);
}

/// Covers: [F-WIDGETS] a disabled button is disabled in the AccessKit tree and ignores clicks.
#[test]
fn disabled_button_ignores_clicks() {
    let mut clicks = 0;
    let mut harness = Harness::new_ui(|ui| {
        let t = dark();
        clicks += u32::from(button(ui, &t, "s-save", "Save", ButtonVariant::Default, false, false).clicked());
    });
    harness.run();
    // Disabled in the tree, and a click changes nothing
    assert!(
        harness
            .get_by(|n| n.author_id() == Some("s-save"))
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_label("Save").click();
    harness.run();
    drop(harness);
    assert_eq!(clicks, 0);
}

/// Covers: [F-WIDGETS] an empty label still renders and keeps its id; kittest's name check flags it for callers.
#[test]
fn empty_label_button() {
    // The accessible-name check is what reports the empty label, so it is off for this render-only case
    let mut harness = Harness::builder().with_accessibility_check(false).build_ui(|ui| {
        button(ui, &dark(), "s-empty", "", ButtonVariant::Toolbar, false, true);
    });
    harness.run();
    assert!(harness.query_by(|n| n.author_id() == Some("s-empty")).is_some());
}

/// Covers: [F-WIDGETS] a checkbox toggles on click and exposes its state; a switch has the Switch role.
/// Ports: R5-05 primitives#11
#[test]
fn toggle_roles_and_state() {
    let mut on = false;
    let mut sw = true;
    let mut harness = Harness::new_ui(|ui| {
        // The checked box paints its tick as an icon, so the harness loads the icons like the app does at startup
        crate::icons::install(ui.ctx());
        let t = dark();
        toggle(ui, &t, "s-check", "Check", &mut on, ToggleKind::Checkbox, true);
        toggle(ui, &t, "s-switch", "Switch", &mut sw, ToggleKind::Switch, true);
    });
    harness.run();
    // Checkbox starts unchecked, switch starts on
    let check = harness.get_by(|n| n.author_id() == Some("s-check"));
    assert_eq!(check.accesskit_node().role(), Role::CheckBox);
    assert_eq!(check.accesskit_node().toggled(), Some(Toggled::False));
    let switch = harness.get_by(|n| n.author_id() == Some("s-switch"));
    assert_eq!(switch.accesskit_node().role(), Role::Switch);
    assert_eq!(switch.accesskit_node().toggled(), Some(Toggled::True));
    // Clicking flips both, in the tree and in the caller's values
    harness.get_by_label("Check").click();
    harness.get_by_label("Switch").click();
    harness.run();
    let after = harness
        .get_by(|n| n.author_id() == Some("s-check"))
        .accesskit_node()
        .toggled();
    assert_eq!(after, Some(Toggled::True));
    drop(harness);
    assert!(on);
    assert!(!sw);
}

/// Covers: [F-WIDGETS] a disabled toggle keeps its value when clicked.
#[test]
fn disabled_toggle_keeps_value() {
    let mut on = false;
    let mut harness = Harness::new_ui(|ui| {
        toggle(
            ui,
            &dark(),
            "s-check",
            "Check",
            &mut on,
            ToggleKind::Checkbox,
            false,
        );
    });
    harness.run();
    // A click on a disabled toggle must not flip it
    harness.get_by_label("Check").click();
    harness.run();
    drop(harness);
    assert!(!on);
}

/// Covers: [F-WIDGETS] a determinate bar publishes a clamped percentage; an indeterminate one publishes none.
#[test]
fn progress_bar_values() {
    let mut harness = Harness::new_ui(|ui| {
        let t = dark();
        progress_bar(ui, &t, "s-p-half", Some(0.5), 200.0);
        progress_bar(ui, &t, "s-p-over", Some(7.0), 200.0);
        progress_bar(ui, &t, "s-p-wait", None, 200.0);
    });
    harness.run();
    // Helper reading the published value by stable id
    let value = |id: &'static str| {
        harness
            .get_by(move |n| n.author_id() == Some(id))
            .accesskit_node()
            .numeric_value()
    };
    // Half, clamped over-range, and indeterminate (no value)
    assert_eq!(value("s-p-half"), Some(50.0));
    assert_eq!(value("s-p-over"), Some(100.0));
    assert_eq!(value("s-p-wait"), None);
    let role = harness
        .get_by(|n| n.author_id() == Some("s-p-half"))
        .accesskit_node()
        .role();
    assert_eq!(role, Role::ProgressIndicator);
}

/// Covers: [LAY-HIST] a `.btn.sm` with an icon is as wide as its two paddings (10 px) and borders (1 px), the 16 px glyph, the 6 px
/// gap and the label, and a `button_ex` draws a rectangle that wide.
#[test]
fn small_button_width_counts_the_border() {
    let mut measured = 0.0;
    let mut label_width = 0.0;
    let mut harness = Harness::new_ui(|ui| {
        let t = dark();
        t.apply(ui.ctx());
        let spec = ButtonSpec {
            id: "s-tool",
            label: "Stats",
            icon: Some(Icon::BarChart3),
            hint: None,
            variant: ButtonVariant::Default,
            active: false,
            enabled: true,
            height: 28.0,
        };
        // The label alone, laid out with the 12 px text of `.btn.sm`
        label_width = ui
            .painter()
            .layout_no_wrap(
                "Stats".to_owned(),
                egui::FontId::proportional(12.0),
                egui::Color32::PLACEHOLDER,
            )
            .size()
            .x;
        measured = measure_button_ex(ui, &spec);
        button_ex(ui, &t, &spec);
    });
    harness.run();
    // The drawn button first, then the numbers the closure left behind
    let node = harness
        .get_by(|n| n.author_id() == Some("s-tool"))
        .accesskit_node()
        .bounding_box()
        .unwrap();
    drop(harness);
    // 2 x (10 padding + 1 border) + 16 glyph + 6 gap + the label
    assert!(
        (measured - (22.0 + 16.0 + 6.0 + label_width)).abs() < 0.01,
        "{measured} vs label {label_width}"
    );
    // The drawn button is the measured one
    assert!(((node.x1 - node.x0) as f32 - measured).abs() < 0.5);
    assert_eq!((node.y1 - node.y0) as f32, 28.0);
}

/// The close request and the answer an overlay card of the tests produced in a frame.
#[derive(Default)]
struct CardRun {
    close: bool,
    cancelled: bool,
}

/// Draws an overlay card with or without the head's X and records what it reports.
fn run_card(close_id: Option<&'static str>) -> Harness<'static, CardRun> {
    Harness::builder()
        .with_size(egui::vec2(700.0, 500.0))
        .build_ui_state(
            move |ui, state: &mut CardRun| {
                let t = dark();
                t.apply(ui.ctx());
                let spec = OverlayCardSpec {
                    id: "s-card",
                    title: "Card",
                    width: 460.0,
                    icon: Icon::Settings,
                    tone: TileTone::Accent,
                    close_id,
                    close_label: "Close",
                    dismissable: true,
                    role: Role::Dialog,
                    child_focus: false,
                };
                let out = overlay_card(
                    ui.ctx(),
                    &t,
                    &spec,
                    |ui, _| ui.label("Body"),
                    |ui, _| ui.label("Foot"),
                );
                // Remember any request seen in any frame
                state.close |= out.close;
                state.cancelled |= out.cancelled;
            },
            CardRun::default(),
        )
}

/// Covers: [LAY-HIST] the head's X is a button with its own id that reports `close`, and a card built without one has no such button.
#[test]
fn overlay_card_close_button_reports_close() {
    // With an X: pressing it reports `close`
    let mut with = run_card(Some("s-card-x"));
    with.run();
    with.get_by(|n| n.author_id() == Some("s-card-x")).click();
    with.run();
    assert!(with.state().close);
    // Without one there is no such node, and nothing is reported
    let mut without = run_card(None);
    without.run();
    assert!(without.query_by(|n| n.author_id() == Some("s-card-x")).is_none());
    assert!(!without.state().close);
}

/// Covers: [LAY-HIST] Escape cancels a dismissable overlay card; a frame with no key does not.
#[test]
fn overlay_card_escape_cancels() {
    let mut harness = run_card(Some("s-card-x"));
    harness.run();
    // Nothing asked yet
    assert!(!harness.state().cancelled);
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.state().cancelled);
}
