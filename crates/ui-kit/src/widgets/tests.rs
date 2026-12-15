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

/// Covers: [F-BTN-PRIMARY] design `.btn.primary, .btn.active` (sharex-design.html:275-277): the accent gradient with the readable
/// ink and no border; `:hover` is the flat `accent-hover`, `:active` the flat `accent-end` (`accent-pressed`).
#[test]
fn active_button_is_the_accent_gradient() {
    let t = dark();
    let look = |i| get_button_look(&t, ButtonVariant::Default, true, i);
    // At rest: gradient from the accent to its end colour, ink on it, no border
    let rest = look(idle());
    assert_eq!(rest.gradient, Some((t.accent.start, t.accent.end)));
    assert_eq!(rest.text, t.accent.foreground);
    assert_eq!(rest.border, egui::Color32::TRANSPARENT);
    // Hover: flat accent-hover, no gradient
    let hot = look(Interaction {
        hovered: true,
        ..idle()
    });
    assert_eq!((hot.gradient, hot.fill), (None, t.accent.hover));
    // Press: flat accent-end
    let down = look(Interaction {
        hovered: true,
        pressed: true,
        ..idle()
    });
    assert_eq!((down.gradient, down.fill), (None, t.accent.end));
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
    // `.btn[disabled] { opacity: .4 }` (sharex-design.html:293); the older design-system note said .35
    assert_eq!(off.fill, p.control_bg.gamma_multiply(0.4));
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

/// Covers: [F-BTN-GHOST] design `.btn.ghost` (:278-279): no fill and no border at rest, `control-hover` while hovered; the
/// `Picker` and `Transparent` variants are Electron's `ghost` (`VARIANT_CLASS`), and the accent fill of `active` does not
/// apply to them.
#[test]
fn ghost_buttons_fill_only_on_hover() {
    // Three variants share the ghost look
    // Each is checked at rest and while hovered
    let t = dark();
    // One pass per variant
    for variant in [
        ButtonVariant::Ghost,
        ButtonVariant::Picker,
        ButtonVariant::Transparent,
    ] {
        let rest = get_button_look(&t, variant, false, idle());
        assert_eq!(
            (rest.fill, rest.border),
            (egui::Color32::TRANSPARENT, egui::Color32::TRANSPARENT),
            "{variant:?}"
        );
        let hot = get_button_look(
            &t,
            variant,
            false,
            Interaction {
                hovered: true,
                ..idle()
            },
        );
        assert_eq!(hot.fill, t.palette().control_hover, "{variant:?}");
        assert_eq!(hot.border, egui::Color32::TRANSPARENT, "{variant:?}");
    }
}

/// Covers: [LAY-HIST] the danger button is the cancel red with white text (`.btn.danger.solid`), lighter while hovered, and the
/// accent fill of an active button never replaces it.
#[test]
fn danger_button_is_red_with_white_text() {
    let t = dark();
    // At rest, with and without the active flag
    for active in [false, true] {
        let look = get_button_look(&t, ButtonVariant::DangerSolid, active, idle());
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
        get_button_look(&t, ButtonVariant::DangerSolid, false, hot).fill,
        egui::Color32::from_rgb(0xEF, 0x44, 0x44)
    );
}

/// Covers: [F-WIDGETS] toggles are accent when on, control colours when off, in both modes.
#[test]
fn toggle_look_follows_state_and_mode() {
    // Both modes use the accent for "on"
    for mode in [Mode::Dark, Mode::Light] {
        let t = Theme::new(mode, Accent::default_accent());
        // On is the gradient from the accent; its flat fill is the accent start
        assert_eq!(
            get_toggle_look(&t, ToggleKind::Checkbox, true, idle()).fill,
            t.accent.start
        );
        assert_eq!(
            get_toggle_look(&t, ToggleKind::Checkbox, false, idle()).fill,
            t.palette().control_bg
        );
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
        // The app applies the theme (which installs the fonts) before any widget is drawn
        t.apply(ui.ctx());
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
        t.apply(ui.ctx());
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
        // The app applies the theme (which installs the fonts) before any widget is drawn
        dark().apply(ui.ctx());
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
        // The label alone, laid out with the 12 px / weight 500 text of `.btn.sm` (`.btn { font: 500 13px }`, `.sm` 12 px)
        label_width = ui
            .painter()
            .layout_no_wrap(
                "Stats".to_owned(),
                crate::fonts::font(12.0, 500),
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
                    subtitle: None,
                    head: true,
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

/// Covers: [F-BTN-DANGER] design `.btn.danger` (:282-283): error 14 % fill, error 45 % border, error text; hover 24 %. This is
/// Electron's `variant="danger"` (the metadata strip and hotkey reset buttons); the solid red is `DangerSolid`.
#[test]
fn tinted_danger_button() {
    // The error colour from the palette
    let t = dark();
    let e = t.palette().error;
    let rest = get_button_look(&t, ButtonVariant::Danger, false, idle());
    assert_eq!(
        (rest.fill, rest.border, rest.text),
        (e.gamma_multiply(0.14), e.gamma_multiply(0.45), e)
    );
    let hot = get_button_look(
        &t,
        ButtonVariant::Danger,
        false,
        Interaction {
            hovered: true,
            ..idle()
        },
    );
    assert_eq!(hot.fill, e.gamma_multiply(0.24));
}

/// Covers: [F-BTN-SUBTLE] design `.btn.subtle` (:280-281): accent-subtle fill, no border, accent text; hover accent-subtle-hover.
#[test]
fn subtle_button() {
    // At rest the subtle button is the accent tint
    let t = dark();
    let rest = get_button_look(&t, ButtonVariant::Subtle, false, idle());
    assert_eq!(
        (rest.fill, rest.border, rest.text),
        (t.accent.subtle, egui::Color32::TRANSPARENT, t.accent.start)
    );
    let hot = get_button_look(
        &t,
        ButtonVariant::Subtle,
        false,
        Interaction {
            hovered: true,
            ..idle()
        },
    );
    assert_eq!(hot.fill, t.accent.subtle_hover);
}

/// Covers: [F-BTN-TASK] design `.btn.task-cancel` / `.task-continue` (:284-289): `#DC2626` → `#EF4444` and `#10B981` → `#13DD9A`,
/// white text, no border.
#[test]
fn task_buttons() {
    // The pointer over the button
    let t = dark();
    let hot = Interaction {
        hovered: true,
        ..idle()
    };
    // Cancel is red and Continue is green
    for (variant, rest, hover) in [
        (ButtonVariant::TaskCancel, (220, 38, 38), (0xEF, 0x44, 0x44)),
        (
            ButtonVariant::TaskContinue,
            (0x10, 0xB9, 0x81),
            (0x13, 0xDD, 0x9A),
        ),
    ] {
        let at_rest = get_button_look(&t, variant, false, idle());
        assert_eq!(
            at_rest.fill,
            egui::Color32::from_rgb(rest.0, rest.1, rest.2),
            "{variant:?}"
        );
        assert_eq!(
            (at_rest.text, at_rest.border),
            (egui::Color32::WHITE, egui::Color32::TRANSPARENT)
        );
        assert_eq!(
            get_button_look(&t, variant, false, hot).fill,
            egui::Color32::from_rgb(hover.0, hover.1, hover.2)
        );
    }
}

/// Covers: [F-BTN-TOOL] design `.btn.tool` (:295-299): transparent with the secondary text, `control-hover` with the main text
/// on hover; **active is `accent-subtle` with accent text** (not the accent gradient), `accent-subtle-hover` on hover.
#[test]
fn toolbar_tool_button() {
    // The palette gives the secondary and main text colours
    let t = dark();
    let p = t.palette();
    let hot = Interaction {
        hovered: true,
        ..idle()
    };
    let rest = get_button_look(&t, ButtonVariant::Toolbar, false, idle());
    assert_eq!(
        (rest.fill, rest.border, rest.text),
        (
            egui::Color32::TRANSPARENT,
            egui::Color32::TRANSPARENT,
            p.text_secondary
        )
    );
    let hover = get_button_look(&t, ButtonVariant::Toolbar, false, hot);
    assert_eq!((hover.fill, hover.text), (p.control_hover, p.text));
    let active = get_button_look(&t, ButtonVariant::Toolbar, true, idle());
    assert_eq!(
        (active.fill, active.text, active.gradient),
        (t.accent.subtle, t.accent.start, None)
    );
    assert_eq!(
        get_button_look(&t, ButtonVariant::Toolbar, true, hot).fill,
        t.accent.subtle_hover
    );
}

/// Covers: [F-DISABLED] design `.btn[disabled] { opacity: .4 }` (:293): every colour of a disabled button is at 40 %.
#[test]
fn disabled_is_forty_percent() {
    // A disabled, idle button
    let t = dark();
    let off = Interaction {
        enabled: false,
        ..idle()
    };
    let look = get_button_look(&t, ButtonVariant::Default, false, off);
    assert_eq!(look.text, t.palette().text.gamma_multiply(0.4));
    assert_eq!(look.fill, t.palette().control_bg.gamma_multiply(0.4));
}

/// Covers: [F-BTN-PAD] `.btn { padding: 0 14px; border: 1px solid }` (sharex-design.html:268): a plain button is its label plus
/// 14 px padding and a 1 px border on each side, and the measured width is the drawn width.
#[test]
fn plain_button_has_fourteen_pixel_padding() {
    let mut label_width = 0.0;
    let mut measured = 0.0;
    let mut drawn = 0.0;
    let mut harness = Harness::new_ui(|ui| {
        let t = dark();
        t.apply(ui.ctx());
        // The label alone at the `.btn` font (500 13px)
        label_width = ui
            .painter()
            .layout_no_wrap(
                "Save".to_owned(),
                crate::fonts::font(13.0, 500),
                egui::Color32::PLACEHOLDER,
            )
            .size()
            .x;
        measured = super::measure_button_width(ui, "Save");
        drawn = button(ui, &t, "s-save", "Save", ButtonVariant::Default, false, true)
            .rect
            .width();
    });
    harness.run();
    drop(harness);
    // 2 x (14 padding + 1 border) around the label
    assert!(
        (measured - (30.0 + label_width)).abs() < 0.01,
        "{measured} vs label {label_width}"
    );
    assert!(
        (drawn - measured).abs() < 0.01,
        "drawn {drawn} vs measured {measured}"
    );
}

/// Covers: [F-BTN-SIZES] `.btn.sm` 28 high with 10 px padding and a 12 px label, `.btn.lg` 40 high with 18 px padding and a
/// 14 px label, `.btn` 34 high with 14 px padding and a 13 px label (sharex-design.html:268, :290).
#[test]
fn button_sizes_follow_the_kit() {
    use crate::theme::generated::{H_LG, H_MD, H_SM};
    assert_eq!(super::buttons::get_metrics(H_SM), (12.0, 10.0, 6.0));
    assert_eq!(super::buttons::get_metrics(H_MD), (13.0, 14.0, 8.0));
    assert_eq!(super::buttons::get_metrics(H_LG), (14.0, 18.0, 8.0));
}

/// Covers: [F-CHECK] design `.check .box` / `.check.on .box` (sharex-design.html:326-328): 1.5 px `control-border-hover` on
/// `control-bg`, no change on hover (Electron has none); checked is the accent gradient with a transparent border and the
/// accent ink for the tick.
#[test]
fn checkbox_box_look() {
    let t = dark();
    let p = t.palette();
    let hot = Interaction {
        hovered: true,
        ..idle()
    };
    let off = get_toggle_look(&t, ToggleKind::Checkbox, false, idle());
    assert_eq!(
        (off.fill, off.border, off.border_width),
        (p.control_bg, p.control_border_hover, 1.5)
    );
    // Hovering the box changes nothing
    let off_hot = get_toggle_look(&t, ToggleKind::Checkbox, false, hot);
    assert_eq!((off_hot.fill, off_hot.border), (off.fill, off.border));
    let on = get_toggle_look(&t, ToggleKind::Checkbox, true, idle());
    assert_eq!(on.gradient, Some((t.accent.start, t.accent.end)));
    assert_eq!(
        (on.border, on.mark),
        (egui::Color32::TRANSPARENT, t.accent.foreground)
    );
}

/// Covers: [F-SWITCH] design `.switch` / `.switch.on` (:334-336): off is `control-pressed` with a 1 px `control-border` and a
/// `text-secondary` knob; on is the accent gradient with a transparent border and the accent ink for the knob.
#[test]
fn switch_track_look() {
    // Off: the pressed colour with a border and a secondary knob
    let t = dark();
    let p = t.palette();
    let off = get_toggle_look(&t, ToggleKind::Switch, false, idle());
    assert_eq!(
        (off.fill, off.border, off.border_width, off.mark),
        (p.control_pressed, p.control_border, 1.0, p.text_secondary)
    );
    assert_eq!(off.gradient, None);
    let on = get_toggle_look(&t, ToggleKind::Switch, true, idle());
    assert_eq!(on.gradient, Some((t.accent.start, t.accent.end)));
    assert_eq!(
        (on.border, on.mark),
        (egui::Color32::TRANSPARENT, t.accent.foreground)
    );
}

/// Covers: [F-SWITCH] `.switch { width: 34px; height: 20px }`, the knob 14 px at `left: 2px` (16 px when on) inside the 1 px
/// border; a checkbox box is 16 px (:326, :334-335).
#[test]
fn toggle_geometry_follows_the_kit() {
    use super::{get_knob, get_toggle_size};
    assert_eq!(get_toggle_size(ToggleKind::Switch), egui::Vec2::new(34.0, 20.0));
    assert_eq!(get_toggle_size(ToggleKind::Checkbox), egui::Vec2::splat(16.0));
    let track = egui::Rect::from_min_size(egui::Pos2::new(100.0, 50.0), egui::Vec2::new(34.0, 20.0));
    // Knob centre: border 1 + inset 2 (or 16) + radius 7, on the track's middle line
    assert_eq!(get_knob(track, false), (egui::Pos2::new(110.0, 60.0), 7.0));
    assert_eq!(get_knob(track, true), (egui::Pos2::new(124.0, 60.0), 7.0));
}

/// Covers: [F-RADIO] design `.radio .box` / `.radio.on .box` (:331): a 1.5 px `control-border-hover` ring, no hover change;
/// selected turns the ring accent and draws an 8 px accent dot (not the accent ink).
#[test]
fn radio_ring_and_dot() {
    // The pointer over an unselected radio changes nothing
    let t = dark();
    let p = t.palette();
    let hot = Interaction {
        hovered: true,
        ..idle()
    };
    assert_eq!(
        super::look::get_radio_look(&t, false, idle()),
        (p.control_border_hover, egui::Color32::TRANSPARENT)
    );
    assert_eq!(
        super::look::get_radio_look(&t, false, hot),
        (p.control_border_hover, egui::Color32::TRANSPARENT)
    );
    assert_eq!(
        super::look::get_radio_look(&t, true, idle()),
        (t.accent.start, t.accent.start)
    );
}

/// Covers: [F-CHECK] `.check { gap: 10px }` (:325): the label starts 10 px after the 16 px box.
#[test]
fn checkbox_label_gap_is_ten() {
    let mut row_width = 0.0;
    let mut label_width = 0.0;
    let mut harness = Harness::new_ui(|ui| {
        let t = dark();
        t.apply(ui.ctx());
        label_width = ui
            .painter()
            .layout_no_wrap(
                "Notify".to_owned(),
                crate::fonts::font(13.0, 400),
                egui::Color32::PLACEHOLDER,
            )
            .size()
            .x;
        let mut on = false;
        row_width = toggle(ui, &t, "s-n", "Notify", &mut on, ToggleKind::Checkbox, true)
            .rect
            .width();
    });
    harness.run();
    drop(harness);
    // box 16 + gap 10 + label
    assert!(
        (row_width - (26.0 + label_width)).abs() < 0.01,
        "{row_width} vs label {label_width}"
    );
}

/// Covers: [D-4 row 7] the two tiles of the design: `.tile` is 44 px with a radius of 8 and a 22 px glyph, `.tile.sm` is 32 px
/// with a radius of 6 and a 16 px glyph.
#[test]
fn tiles_have_the_design_radius_and_glyph() {
    // The default tile
    assert_eq!(super::surfaces::get_tile_metrics(44.0), (8.0, 22.0));
    // The small one
    assert_eq!(super::surfaces::get_tile_metrics(32.0), (6.0, 16.0));
}

/// Covers: [UI-K-2-02] `.btn.danger` is red text on a 14 % red fill (24 % while hovered) with a 45 % red border; opacities are
/// written as 8-bit alpha (`0.14 * 255 = 36`, `0.45 * 255 = 115`, `0.24 * 255 = 61`).
#[test]
fn the_danger_button_has_the_red_tints_of_the_css() {
    let t = dark();
    let rest = get_button_look(&t, ButtonVariant::Danger, false, idle());
    let hover = get_button_look(
        &t,
        ButtonVariant::Danger,
        false,
        Interaction {
            hovered: true,
            ..idle()
        },
    );
    // The text is the error colour itself
    assert_eq!(rest.text, t.palette().error);
    // The tints are the error colour's own channels at the CSS opacity (premultiplied, so compare the alpha)
    assert!(
        (i32::from(rest.fill.a()) - 36).abs() <= 1,
        "rest fill alpha {}",
        rest.fill.a()
    );
    assert!(
        (i32::from(rest.border.a()) - 115).abs() <= 1,
        "border alpha {}",
        rest.border.a()
    );
    assert!(
        (i32::from(hover.fill.a()) - 61).abs() <= 1,
        "hover fill alpha {}",
        hover.fill.a()
    );
}
