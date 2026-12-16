//! Widget tests through `egui_kittest`: AccessKit roles, names, stable ids, disabled state, keyboard and edge cases.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::look::ButtonVariant;
use super::{
    AutoCompleteSpec, ColorInputSpec, ConfirmButton, ConfirmSpec, IconButtonSpec, MenuEntry, MenuItem,
    MenuKind, NumberFieldSpec, RadioOption, SelectOption, SelectSpec, SliderSpec, TabSpec, TextFieldSpec,
    TextKind, TileTone, autocomplete, capsule, color_input, confirm_dialog, context_menu, icon_button,
    labeled_switch_row, menu_list, number_field, radio, radio_group, select, separator, slider, tabs,
    text_field, virtual_list,
};
use crate::icons::{self, Icon};
use crate::theme::{Accent, Mode, Theme};
use egui::accesskit::{Role, Toggled};
use egui::{Color32, Key, Sense, Vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};

/// The theme every test uses.
fn dark() -> Theme {
    Theme::new(Mode::Dark, Accent::default_accent())
}

/// Applies the theme and the icon loaders (what the shell does once at startup).
fn setup(ui: &egui::Ui) -> Theme {
    let theme = dark();
    theme.apply(ui.ctx());
    icons::install(ui.ctx());
    theme
}

/// The node with a stable id.
fn by_id<'h>(harness: &'h Harness<'_, impl Sized>, id: &'static str) -> Node<'h> {
    harness.get_by(move |n| n.author_id() == Some(id))
}

/// Whether a node with the stable id exists.
fn has_id(harness: &Harness<'_, impl Sized>, id: &'static str) -> bool {
    harness.query_by(move |n| n.author_id() == Some(id)).is_some()
}

/// The role of the node with a stable id.
fn role_of(harness: &Harness<'_, impl Sized>, id: &'static str) -> Role {
    by_id(harness, id).accesskit_node().role()
}

// ---------------------------------------------------------------- IconButton

/// A default icon button spec.
fn icon_spec(enabled: bool) -> IconButtonSpec<'static> {
    IconButtonSpec {
        id: "s-save",
        icon: Icon::Copy,
        label: "Save",
        shortcut: Some("Ctrl+S"),
        variant: ButtonVariant::Toolbar,
        active: false,
        enabled,
    }
}

/// Covers: [F-WIDGETS-ICONBUTTON] role, accessible name, stable id; a click and the Enter key both reach the caller.
#[test]
fn icon_button_role_name_id_click_and_keyboard() {
    // The state counts how many times the button reported a click
    let mut harness = Harness::new_ui_state(
        |ui, clicks: &mut u32| {
            let t = setup(ui);
            *clicks += u32::from(icon_button(ui, &t, &icon_spec(true)).clicked());
        },
        0,
    );
    harness.run();
    assert_eq!(role_of(&harness, "s-save"), Role::Button);
    assert_eq!(
        by_id(&harness, "s-save").accesskit_node().label().as_deref(),
        Some("Save")
    );
    harness.get_by_label("Save").click();
    harness.run();
    assert_eq!(*harness.state(), 1);
    // Keyboard: focus then Enter activates
    by_id(&harness, "s-save").focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(*harness.state(), 2);
}

/// Covers: [F-WIDGETS-ICONBUTTON] a disabled icon button is disabled in the tree and ignores clicks and Enter.
#[test]
fn icon_button_disabled() {
    // A disabled button must leave the click counter at zero
    let mut harness = Harness::new_ui_state(
        |ui, clicks: &mut u32| {
            let t = setup(ui);
            *clicks += u32::from(icon_button(ui, &t, &icon_spec(false)).clicked());
        },
        0,
    );
    harness.run();
    assert!(by_id(&harness, "s-save").accesskit_node().is_disabled());
    harness.get_by_label("Save").click();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(*harness.state(), 0);
}

/// Covers: [F-WIDGETS-TOOLTIP] hovering an icon button shows its label with the shortcut.
#[test]
fn icon_button_tooltip_has_shortcut() {
    // The tooltip delay is zeroed so one hover shows it at once
    let mut harness = Harness::new_ui(|ui| {
        let t = setup(ui);
        ui.style_mut().interaction.tooltip_delay = 0.0;
        icon_button(ui, &t, &icon_spec(true));
    });
    harness.run();
    harness.get_by_label("Save").hover();
    harness.run();
    harness.run();
    assert!(harness.query_by_label("Save (Ctrl+S)").is_some());
}

// --------------------------------------------------------------------- Radio

/// The three options of the radio tests (the middle one disabled).
fn radio_options() -> [RadioOption<'static>; 3] {
    [
        RadioOption {
            id: "s-r-a",
            label: "Alpha",
            enabled: true,
        },
        RadioOption {
            id: "s-r-b",
            label: "Beta",
            enabled: false,
        },
        RadioOption {
            id: "s-r-c",
            label: "Gamma",
            enabled: true,
        },
    ]
}

/// Covers: [F-WIDGETS-RADIO] roles, names, group role, selected state; click selects; disabled option ignores clicks.
/// Ports: R5-05 primitives#9
#[test]
fn radio_group_roles_and_click() {
    // The state holds the selected index, so a click's effect is read back from it
    let mut harness = Harness::new_ui_state(
        |ui, selected: &mut usize| {
            let t = setup(ui);
            radio_group(ui, &t, "s-radios", "Letters", &radio_options(), selected);
        },
        0,
    );
    harness.run();
    assert_eq!(role_of(&harness, "s-radios"), Role::RadioGroup);
    assert_eq!(
        by_id(&harness, "s-radios").accesskit_node().label().as_deref(),
        Some("Letters")
    );
    assert_eq!(role_of(&harness, "s-r-a"), Role::RadioButton);
    assert_eq!(
        by_id(&harness, "s-r-a").accesskit_node().toggled(),
        Some(Toggled::True)
    );
    assert_eq!(
        by_id(&harness, "s-r-c").accesskit_node().toggled(),
        Some(Toggled::False)
    );
    assert!(by_id(&harness, "s-r-b").accesskit_node().is_disabled());
    // A click on Gamma selects it, a click on the disabled Beta does nothing
    harness.get_by_label("Gamma").click();
    harness.run();
    assert_eq!(*harness.state(), 2);
    harness.get_by_label("Beta").click();
    harness.run();
    assert_eq!(*harness.state(), 2);
}

/// Covers: [F-WIDGETS-RADIO] arrow keys move the selection, skipping disabled options and wrapping.
#[test]
fn radio_group_arrow_keys() {
    let mut harness = Harness::new_ui_state(
        |ui, selected: &mut usize| {
            let t = setup(ui);
            radio_group(ui, &t, "s-radios", "Letters", &radio_options(), selected);
        },
        0,
    );
    harness.run();
    by_id(&harness, "s-r-a").focus();
    harness.run();
    // Down skips the disabled Beta
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(*harness.state(), 2);
    // Down again wraps to Alpha
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(*harness.state(), 0);
    // Up wraps back to Gamma
    harness.key_press(Key::ArrowUp);
    harness.run();
    assert_eq!(*harness.state(), 2);
}

/// Covers: [F-WIDGETS-RADIO] a single radio reports its state.
#[test]
fn single_radio() {
    // One radio outside a group reports only its own selected state
    let mut harness = Harness::new_ui(|ui| {
        let t = setup(ui);
        radio(ui, &t, "s-solo", "Solo", true, true);
    });
    harness.run();
    assert_eq!(
        by_id(&harness, "s-solo").accesskit_node().toggled(),
        Some(Toggled::True)
    );
}

// ----------------------------------------------------------------- TextField

/// A text field spec.
fn text_spec(kind: TextKind, enabled: bool) -> TextFieldSpec<'static> {
    TextFieldSpec {
        id: "s-name",
        label: "Name",
        hint: "Type a name",
        kind,
        invalid: false,
        enabled,
        width: 200.0,
    }
}

/// Covers: [F-WIDGETS-TEXTFIELD] role, name, id; typing edits the string.
/// Ports: R5-05 primitives#4
#[test]
fn text_field_types() {
    // The state is the edited string, so typing is verified by reading it back
    let mut harness = Harness::new_ui_state(
        |ui, text: &mut String| {
            let t = setup(ui);
            text_field(ui, &t, &text_spec(TextKind::Single, true), text);
        },
        String::new(),
    );
    harness.run();
    assert_eq!(role_of(&harness, "s-name"), Role::TextInput);
    assert_eq!(
        by_id(&harness, "s-name").accesskit_node().label().as_deref(),
        Some("Name")
    );
    by_id(&harness, "s-name").focus();
    harness.run();
    by_id(&harness, "s-name").type_text("héllo");
    harness.run();
    assert_eq!(harness.state(), "héllo");
}

/// Covers: [F-WIDGETS-TEXTFIELD] a disabled field is disabled in the tree and keeps its text.
#[test]
fn text_field_disabled() {
    // A disabled field exposes its text but refuses edits
    let mut harness = Harness::new_ui_state(
        |ui, text: &mut String| {
            let t = setup(ui);
            text_field(ui, &t, &text_spec(TextKind::Single, false), text);
        },
        String::from("keep"),
    );
    harness.run();
    assert!(by_id(&harness, "s-name").accesskit_node().is_disabled());
    by_id(&harness, "s-name").type_text("x");
    harness.run();
    assert_eq!(harness.state(), "keep");
}

/// Covers: [F-WIDGETS-TEXTFIELD] a password field has the password role and never exposes its text in the tree.
/// Ports: R5-05 primitives#5
#[test]
fn password_field_hides_value() {
    // The secret must not appear anywhere in the accessibility tree
    let mut harness = Harness::new_ui_state(
        |ui, text: &mut String| {
            let t = setup(ui);
            text_field(ui, &t, &text_spec(TextKind::Password, true), text);
        },
        String::from("hunter2"),
    );
    harness.run();
    assert_eq!(role_of(&harness, "s-name"), Role::PasswordInput);
    let value = by_id(&harness, "s-name").accesskit_node().value();
    assert!(
        value.as_deref().is_none_or(|v| !v.contains("hunter2")),
        "{value:?}"
    );
}

/// Covers: [F-WIDGETS-TEXTFIELD] multiline role; very long text and RTL strings render without panicking.
#[test]
fn text_field_edge_texts() {
    // Multiline role first, then extreme texts that must only render, not panic
    let mut harness = Harness::new_ui_state(
        |ui, texts: &mut Vec<String>| {
            let t = setup(ui);
            let spec = TextFieldSpec {
                id: "s-multi",
                ..text_spec(TextKind::Multiline, true)
            };
            text_field(ui, &t, &spec, &mut texts[0]);
            let spec = TextFieldSpec {
                id: "s-rtl",
                label: "RTL",
                ..text_spec(TextKind::Single, true)
            };
            text_field(ui, &t, &spec, &mut texts[1]);
            let spec = TextFieldSpec {
                id: "s-long",
                label: "Long",
                ..text_spec(TextKind::Single, true)
            };
            text_field(ui, &t, &spec, &mut texts[2]);
        },
        vec![
            String::new(),
            String::from("مرحبا بالعالم שלום"),
            "x".repeat(20_000),
        ],
    );
    harness.run();
    assert_eq!(role_of(&harness, "s-multi"), Role::MultilineTextInput);
    assert!(has_id(&harness, "s-rtl") && has_id(&harness, "s-long"));
}

// --------------------------------------------------------------- NumberField

/// A number field spec 0..=10 step 1.
fn number_spec(enabled: bool) -> NumberFieldSpec<'static> {
    NumberFieldSpec {
        id: "s-count",
        label: "Count",
        min: 0.0,
        max: 10.0,
        step: 1.0,
        enabled,
        width: 120.0,
        suffix: None,
    }
}

/// Covers: [F-WIDGETS-NUMBER] role SpinButton with value, range and step in the tree.
#[test]
fn number_field_publishes_range() {
    // Value, bounds and step are published to the tree for assistive technology
    let mut harness = Harness::new_ui_state(
        |ui, v: &mut f64| {
            let t = setup(ui);
            number_field(ui, &t, &number_spec(true), v);
        },
        4.0,
    );
    harness.run();
    let node = by_id(&harness, "s-count");
    let n = node.accesskit_node();
    assert_eq!(n.role(), Role::SpinButton);
    assert_eq!(n.label().as_deref(), Some("Count"));
    assert_eq!(n.numeric_value(), Some(4.0));
    assert_eq!(n.min_numeric_value(), Some(0.0));
    assert_eq!(n.max_numeric_value(), Some(10.0));
    assert_eq!(n.numeric_value_step(), Some(1.0));
}

/// Covers: [F-WIDGETS-NUMBER] arrow keys step and clamp at the bounds.
#[test]
fn number_field_arrow_keys() {
    // The field is focused first, because arrows only act on a focused field
    // Stepping past either bound must clamp instead of overshooting
    let mut harness = Harness::new_ui_state(
        |ui, v: &mut f64| {
            let t = setup(ui);
            number_field(ui, &t, &number_spec(true), v);
        },
        9.0,
    );
    harness.run();
    by_id(&harness, "s-count").focus();
    harness.run();
    harness.key_press(Key::ArrowUp);
    harness.run();
    assert_eq!(*harness.state(), 10.0);
    harness.key_press(Key::ArrowUp);
    harness.run();
    assert_eq!(*harness.state(), 10.0);
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(*harness.state(), 9.0);
}

/// Covers: [F-WIDGETS-NUMBER] the spinner buttons step the value and are named.
#[test]
fn number_field_spinner_buttons() {
    // The buttons are found by their accessible names, so they must be labelled
    let mut harness = Harness::new_ui_state(
        |ui, v: &mut f64| {
            let t = setup(ui);
            number_field(ui, &t, &number_spec(true), v);
        },
        4.0,
    );
    harness.run();
    assert_eq!(role_of(&harness, "s-count-up"), Role::Button);
    by_id(&harness, "s-count-up").click();
    harness.run();
    assert_eq!(*harness.state(), 5.0);
    by_id(&harness, "s-count-down").click();
    by_id(&harness, "s-count-down").click();
    harness.run();
    assert_eq!(*harness.state(), 3.0);
}

/// Covers: [F-WIDGETS-NUMBER] typed text is parsed, clamped on Enter, and junk reverts to the old value.
#[test]
fn number_field_commit_clamps_and_reverts() {
    // Out-of-range text is clamped on Enter; junk text restores the previous value
    let mut harness = Harness::new_ui_state(
        |ui, v: &mut f64| {
            let t = setup(ui);
            number_field(ui, &t, &number_spec(true), v);
        },
        4.0,
    );
    harness.run();
    by_id(&harness, "s-count").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    by_id(&harness, "s-count").type_text("99");
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(*harness.state(), 10.0);
    // Junk reverts
    by_id(&harness, "s-count").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    by_id(&harness, "s-count").type_text("abc");
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(*harness.state(), 10.0);
}

/// Covers: [F-WIDGETS-NUMBER] typed text survives the frames before Enter while the OS window is unfocused.
#[test]
fn number_field_keeps_typed_text_while_the_window_is_unfocused() {
    // An editor window that the OS has not focused still receives the keys of a driver
    let mut harness = Harness::new_ui_state(
        |ui, v: &mut f64| {
            let t = setup(ui);
            number_field(ui, &t, &number_spec(true), v);
        },
        4.0,
    );
    harness.run();
    by_id(&harness, "s-count").focus();
    harness.run();
    harness.input_mut().focused = false;
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    by_id(&harness, "s-count").type_text("7");
    harness.run();
    // A frame without input sits between typing and Enter: the text must still be there
    harness.input_mut().focused = false;
    harness.run();
    harness.input_mut().focused = false;
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(*harness.state(), 7.0);
}

/// Covers: [F-WIDGETS-NUMBER] a NaN value shows an empty field, publishes no value, and steps from the minimum.
#[test]
fn number_field_nan() {
    // NaN is not a number to show: the field stays empty and publishes nothing
    let mut harness = Harness::new_ui_state(
        |ui, v: &mut f64| {
            let t = setup(ui);
            number_field(ui, &t, &number_spec(true), v);
        },
        f64::NAN,
    );
    harness.run();
    assert_eq!(by_id(&harness, "s-count").accesskit_node().numeric_value(), None);
    by_id(&harness, "s-count-up").click();
    harness.run();
    assert_eq!(*harness.state(), 1.0);
}

/// Covers: [F-WIDGETS-NUMBER] a disabled number field ignores its spinner buttons and arrows.
#[test]
fn number_field_disabled() {
    // Neither the buttons nor the arrows may change a disabled field
    let mut harness = Harness::new_ui_state(
        |ui, v: &mut f64| {
            let t = setup(ui);
            number_field(ui, &t, &number_spec(false), v);
        },
        4.0,
    );
    harness.run();
    assert!(by_id(&harness, "s-count").accesskit_node().is_disabled());
    assert!(by_id(&harness, "s-count-up").accesskit_node().is_disabled());
    by_id(&harness, "s-count-up").click();
    harness.run();
    assert_eq!(*harness.state(), 4.0);
}

// -------------------------------------------------------------------- Select

/// A select spec over three options (the middle one disabled).
fn select_spec<'a>(options: &'a [SelectOption<'a>], enabled: bool) -> SelectSpec<'a> {
    SelectSpec {
        id: "s-dest",
        label: "Destination",
        options,
        placeholder: "Choose…",
        enabled,
        width: 180.0,
    }
}

/// The options of the select tests.
const SELECT_OPTIONS: [SelectOption<'static>; 3] = [
    SelectOption {
        label: "Imgur",
        enabled: true,
    },
    SelectOption {
        label: "Dropbox",
        enabled: false,
    },
    SelectOption {
        label: "FTP",
        enabled: true,
    },
];

/// Covers: [F-WIDGETS-SELECT] ComboBox role and name; the placeholder shows when nothing is selected; clicking opens
/// a listbox whose options select on click.
/// Ports: R5-05 primitives#8
#[test]
fn select_opens_and_picks() {
    // The popup is closed until the field is clicked, then options select on click
    let mut harness = Harness::new_ui_state(
        |ui, sel: &mut Option<usize>| {
            let t = setup(ui);
            select(ui, &t, &select_spec(&SELECT_OPTIONS, true), sel);
        },
        None,
    );
    harness.run();
    assert_eq!(role_of(&harness, "s-dest"), Role::ComboBox);
    assert_eq!(
        by_id(&harness, "s-dest").accesskit_node().label().as_deref(),
        Some("Destination")
    );
    assert!(!has_id(&harness, "s-dest-opt-0"));
    by_id(&harness, "s-dest").click();
    harness.run();
    assert_eq!(role_of(&harness, "s-dest-opt-0"), Role::ListBoxOption);
    assert!(by_id(&harness, "s-dest-opt-1").accesskit_node().is_disabled());
    by_id(&harness, "s-dest-opt-2").click();
    harness.run();
    assert_eq!(*harness.state(), Some(2));
    // The popup closed after the pick
    assert!(!has_id(&harness, "s-dest-opt-0"));
}

/// Covers: [F-WIDGETS-SELECT] a disabled option cannot be picked.
#[test]
fn select_disabled_option_is_not_picked() {
    // Clicking a disabled option must leave the selection unchanged
    let mut harness = Harness::new_ui_state(
        |ui, sel: &mut Option<usize>| {
            let t = setup(ui);
            select(ui, &t, &select_spec(&SELECT_OPTIONS, true), sel);
        },
        Some(0),
    );
    harness.run();
    by_id(&harness, "s-dest").click();
    harness.run();
    by_id(&harness, "s-dest-opt-1").click();
    harness.run();
    assert_eq!(*harness.state(), Some(0));
}

/// Covers: [F-WIDGETS-SELECT] ArrowDown on the closed select changes the value, skipping disabled options; Escape
/// closes an open popup without changing it.
#[test]
fn select_keyboard() {
    // Keys act on the focused select: arrows move, Escape closes without changing
    let mut harness = Harness::new_ui_state(
        |ui, sel: &mut Option<usize>| {
            let t = setup(ui);
            select(ui, &t, &select_spec(&SELECT_OPTIONS, true), sel);
        },
        Some(0),
    );
    harness.run();
    by_id(&harness, "s-dest").focus();
    harness.run();
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(*harness.state(), Some(2));
    // Enter opens, Escape closes with the value kept
    harness.key_press(Key::Enter);
    harness.run();
    assert!(has_id(&harness, "s-dest-opt-0"));
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!has_id(&harness, "s-dest-opt-0"));
    assert_eq!(*harness.state(), Some(2));
}

/// Covers: [F-WIDGETS-SELECT] a disabled select is disabled in the tree; an empty option list and a stale index
/// do not panic.
#[test]
fn select_disabled_empty_and_stale() {
    // Degenerate inputs (disabled, no options, out-of-range selection) must not panic
    let mut harness = Harness::new_ui_state(
        |ui, sel: &mut Option<usize>| {
            let t = setup(ui);
            select(ui, &t, &select_spec(&SELECT_OPTIONS, false), sel);
            let empty = SelectSpec {
                id: "s-empty",
                label: "Empty",
                ..select_spec(&[], true)
            };
            select(ui, &t, &empty, &mut Some(7));
        },
        None,
    );
    harness.run();
    assert!(by_id(&harness, "s-dest").accesskit_node().is_disabled());
    by_id(&harness, "s-dest").click();
    harness.run();
    assert!(!has_id(&harness, "s-dest-opt-0"));
    by_id(&harness, "s-empty").click();
    harness.run();
}

// -------------------------------------------------------------------- Slider

/// A slider spec 0..=10 step 1.
fn slider_spec(enabled: bool) -> SliderSpec<'static> {
    SliderSpec {
        id: "s-blur",
        label: "Blur",
        min: 0.0,
        max: 10.0,
        step: 1.0,
        suffix: "px",
        show_value: true,
        enabled,
        width: 200.0,
    }
}

/// Covers: [F-WIDGETS-SLIDER] role Slider with range and value; the value label is visible.
/// Ports: R5-05 primitives#13
#[test]
fn slider_publishes_value() {
    // The slider role carries range and value; the value label is also visible
    let mut harness = Harness::new_ui_state(
        |ui, v: &mut f64| {
            let t = setup(ui);
            slider(ui, &t, &slider_spec(true), v);
        },
        3.0,
    );
    harness.run();
    let node = by_id(&harness, "s-blur");
    let n = node.accesskit_node();
    assert_eq!(n.role(), Role::Slider);
    assert_eq!(n.label().as_deref(), Some("Blur"));
    assert_eq!(n.numeric_value(), Some(3.0));
    assert_eq!(n.min_numeric_value(), Some(0.0));
    assert_eq!(n.max_numeric_value(), Some(10.0));
    assert!(harness.query_by_label("3px").is_some());
}

/// Covers: [F-WIDGETS-SLIDER] arrow, Page and Home/End keys change the value within the bounds.
#[test]
fn slider_keyboard() {
    // The blur widget gives focus somewhere else first, then the slider is focused
    let mut harness = Harness::new_ui_state(
        |ui, v: &mut f64| {
            let t = setup(ui);
            slider(ui, &t, &slider_spec(true), v);
        },
        3.0,
    );
    harness.run();
    by_id(&harness, "s-blur").focus();
    harness.run();
    // One iteration per key: press it and compare the resulting value, which carries over
    for (key, expected) in [
        (Key::ArrowRight, 4.0),
        (Key::ArrowLeft, 3.0),
        (Key::ArrowUp, 4.0),
        (Key::ArrowDown, 3.0),
        (Key::PageUp, 10.0),
        (Key::PageDown, 0.0),
        (Key::End, 10.0),
        (Key::Home, 0.0),
        (Key::ArrowLeft, 0.0),
    ] {
        harness.key_press(key);
        harness.run();
        assert_eq!(*harness.state(), expected, "{key:?}");
    }
}

/// Covers: [F-WIDGETS-SLIDER] dragging the thumb with the pointer sets a snapped value.
#[test]
fn slider_drag() {
    // Dragging maps the pointer position to a value snapped to the step
    let mut harness = Harness::new_ui_state(
        |ui, v: &mut f64| {
            let t = setup(ui);
            slider(ui, &t, &slider_spec(true), v);
        },
        0.0,
    );
    harness.run();
    let rect = by_id(&harness, "s-blur").rect();
    // The track is the left part of the control (the value label takes the right); a point inside it gives 1..=9
    let target = egui::pos2(rect.left() + rect.width() * 0.25, rect.center().y);
    harness.hover_at(target);
    harness.drag_at(target);
    harness.run();
    harness.drop_at(target);
    harness.run();
    let v = *harness.state();
    assert!(v > 0.0 && v < 10.0 && v.fract() == 0.0, "{v}");
}

/// Covers: [F-WIDGETS-SLIDER] disabled sliders ignore keys; NaN and inverted ranges do not panic.
#[test]
fn slider_disabled_and_nan() {
    // Disabled sliders ignore keys; NaN and inverted ranges only need to survive a frame
    let mut harness = Harness::new_ui_state(
        |ui, v: &mut f64| {
            let t = setup(ui);
            slider(ui, &t, &slider_spec(false), v);
            let inverted = SliderSpec {
                id: "s-inv",
                label: "Inverted",
                min: 5.0,
                max: 1.0,
                ..slider_spec(true)
            };
            // A NaN value must render without panicking (a local, as a const cannot be borrowed mutably)
            let mut not_a_number = f64::NAN;
            slider(ui, &t, &inverted, &mut not_a_number);
        },
        3.0,
    );
    harness.run();
    assert!(by_id(&harness, "s-blur").accesskit_node().is_disabled());
    by_id(&harness, "s-blur").focus();
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert_eq!(*harness.state(), 3.0);
    assert!(has_id(&harness, "s-inv"));
}

// ---------------------------------------------------------------------- Tabs

/// Three tabs, the middle one disabled.
fn tab_specs() -> [TabSpec<'static>; 3] {
    [
        TabSpec {
            id: "s-tab-a",
            label: "General",
            enabled: true,
        },
        TabSpec {
            id: "s-tab-b",
            label: "Upload",
            enabled: false,
        },
        TabSpec {
            id: "s-tab-c",
            label: "About",
            enabled: true,
        },
    ]
}

/// Covers: [F-WIDGETS-TABS] TabList and Tab roles, selected state, click selects, disabled tab ignores clicks.
/// Ports: R5-05 primitives#16
#[test]
fn tabs_roles_and_click() {
    // The state is the selected tab index, so a click's effect is read back from it
    // The disabled tab must keep the selection where it was
    let mut harness = Harness::new_ui_state(
        |ui, sel: &mut usize| {
            let t = setup(ui);
            tabs(ui, &t, "s-tabs", "Sections", &tab_specs(), sel);
        },
        0,
    );
    harness.run();
    assert_eq!(role_of(&harness, "s-tabs"), Role::TabList);
    assert_eq!(
        by_id(&harness, "s-tabs").accesskit_node().label().as_deref(),
        Some("Sections")
    );
    assert_eq!(role_of(&harness, "s-tab-a"), Role::Tab);
    assert!(
        by_id(&harness, "s-tab-a")
            .accesskit_node()
            .is_selected()
            .unwrap_or(false)
    );
    assert!(
        !by_id(&harness, "s-tab-c")
            .accesskit_node()
            .is_selected()
            .unwrap_or(false)
    );
    assert!(by_id(&harness, "s-tab-b").accesskit_node().is_disabled());
    by_id(&harness, "s-tab-c").click();
    harness.run();
    assert_eq!(*harness.state(), 2);
    by_id(&harness, "s-tab-b").click();
    harness.run();
    assert_eq!(*harness.state(), 2);
}

/// Covers: [F-WIDGETS-TABS] Left/Right wrap and skip disabled tabs; Home and End jump to the ends.
#[test]
fn tabs_keyboard() {
    // Focus the first tab so the arrow keys act on the tab list
    let mut harness = Harness::new_ui_state(
        |ui, sel: &mut usize| {
            let t = setup(ui);
            tabs(ui, &t, "s-tabs", "Sections", &tab_specs(), sel);
        },
        0,
    );
    harness.run();
    by_id(&harness, "s-tab-a").focus();
    harness.run();
    // One iteration per key: press it and compare the selected tab, which carries over
    for (key, expected) in [
        (Key::ArrowRight, 2),
        (Key::ArrowRight, 0),
        (Key::ArrowLeft, 2),
        (Key::Home, 0),
        (Key::End, 2),
    ] {
        harness.key_press(key);
        harness.run();
        assert_eq!(*harness.state(), expected, "{key:?}");
    }
}

/// Covers: [F-WIDGETS-TABS] an empty tab list and a stale selection do not panic.
#[test]
fn tabs_empty_and_stale() {
    // No tabs and a selection past the end are drawn only to prove they do not panic
    let mut harness = Harness::new_ui_state(
        |ui, sel: &mut usize| {
            let t = setup(ui);
            tabs(ui, &t, "s-none", "None", &[], sel);
            tabs(ui, &t, "s-stale", "Stale", &tab_specs(), sel);
        },
        9,
    );
    harness.run();
    assert!(has_id(&harness, "s-none"));
}

// --------------------------------------------------------------------- Menus

/// A menu of a normal item, a checkable one, a radio one, a separator and a disabled item.
fn menu_entries() -> [MenuEntry<'static>; 5] {
    [
        MenuEntry::Item(MenuItem {
            id: "s-m-copy",
            label: "Copy",
            icon: Some(Icon::Copy),
            shortcut: Some("Ctrl+C"),
            kind: MenuKind::Normal,
            enabled: true,
        }),
        MenuEntry::Item(MenuItem {
            id: "s-m-bold",
            label: "Bold",
            icon: None,
            shortcut: None,
            kind: MenuKind::Check(true),
            enabled: true,
        }),
        MenuEntry::Item(MenuItem {
            id: "s-m-left",
            label: "Left",
            icon: None,
            shortcut: None,
            kind: MenuKind::Radio(false),
            enabled: true,
        }),
        MenuEntry::Separator,
        MenuEntry::Item(MenuItem {
            id: "s-m-gone",
            label: "Gone",
            icon: None,
            shortcut: None,
            kind: MenuKind::Normal,
            enabled: false,
        }),
    ]
}

/// Covers: [F-WIDGETS-MENU] Menu role, item roles (normal, checkbox, radio), checked state, disabled state, shortcuts.
/// Ports: R5-05 primitives#21
#[test]
fn menu_roles_and_state() {
    // Each item kind maps to its own role and carries checked, disabled and shortcut data
    let mut harness = Harness::new_ui(|ui| {
        let t = setup(ui);
        menu_list(ui, &t, "s-menu", &menu_entries());
    });
    harness.run();
    assert_eq!(role_of(&harness, "s-menu"), Role::Menu);
    assert_eq!(role_of(&harness, "s-m-copy"), Role::MenuItem);
    assert_eq!(role_of(&harness, "s-m-bold"), Role::MenuItemCheckBox);
    assert_eq!(
        by_id(&harness, "s-m-bold").accesskit_node().toggled(),
        Some(Toggled::True)
    );
    assert_eq!(role_of(&harness, "s-m-left"), Role::MenuItemRadio);
    assert_eq!(
        by_id(&harness, "s-m-left").accesskit_node().toggled(),
        Some(Toggled::False)
    );
    assert!(by_id(&harness, "s-m-gone").accesskit_node().is_disabled());
    assert_eq!(
        by_id(&harness, "s-m-copy")
            .accesskit_node()
            .data()
            .keyboard_shortcut(),
        Some("Ctrl+C")
    );
}

/// Covers: [UI-S-03-04] the default command of a menu takes the focus while nothing else has it, and a divider is a 9 px box (a
/// 1 px line between 4 px margins) between two rows that are one gap apart.
#[test]
fn menu_default_command_holds_the_focus_and_dividers_are_nine_pixels() {
    // A default command, a divider, then a plain command
    let entries = [
        MenuEntry::Item(MenuItem {
            id: "s-m-first",
            label: "First",
            icon: None,
            shortcut: None,
            kind: MenuKind::Primary,
            enabled: true,
        }),
        MenuEntry::Separator,
        MenuEntry::Item(MenuItem {
            id: "s-m-second",
            label: "Second",
            icon: None,
            shortcut: None,
            kind: MenuKind::Normal,
            enabled: true,
        }),
    ];
    let mut harness = Harness::new_ui(|ui| {
        let t = setup(ui);
        menu_list(ui, &t, "s-menu", &entries);
    });
    harness.run();
    // The default command holds the focus and the plain one does not
    assert!(by_id(&harness, "s-m-first").is_focused());
    assert!(!by_id(&harness, "s-m-second").is_focused());
    // 30 px row, 1 px gap, 9 px divider, 1 px gap: the next row starts 41 px below the first
    let gap = by_id(&harness, "s-m-second").rect().min.y - by_id(&harness, "s-m-first").rect().min.y;
    assert_eq!(gap, 41.0);
}

/// Covers: [UI-S-03-09] a list row with a detail is two lines high (49 px, no gap between rows) and its accessible name reads both lines.
#[test]
fn list_rows_with_a_detail_are_two_lines_high_and_read_both_lines() {
    // Two rows with a summary and a third without one
    let rows = [
        super::ListRow {
            id: "s-r-0",
            label: "Title",
            icon: None,
            rule: false,
            detail: Some("Summary"),
        },
        super::ListRow {
            id: "s-r-1",
            label: "Second",
            icon: None,
            rule: false,
            detail: Some("More"),
        },
        super::ListRow {
            id: "s-r-2",
            label: "Plain",
            icon: None,
            rule: false,
            detail: None,
        },
    ];
    let mut harness = Harness::new_ui(|ui| {
        let t = setup(ui);
        super::flush_list_box(ui, &t, ("s-list", "Rows"), &rows, None);
    });
    harness.run();
    // The name has the title and the summary, one under the other
    assert_eq!(
        by_id(&harness, "s-r-0").accesskit_node().label().as_deref(),
        Some("Title\nSummary")
    );
    // A plain row keeps its label only
    assert_eq!(
        by_id(&harness, "s-r-2").accesskit_node().label().as_deref(),
        Some("Plain")
    );
    // Two-line rows are 49 px high and follow each other directly; the plain row is the usual 34 px
    let (first, second, plain) = (
        by_id(&harness, "s-r-0").rect(),
        by_id(&harness, "s-r-1").rect(),
        by_id(&harness, "s-r-2").rect(),
    );
    assert_eq!((first.height(), second.min.y - first.min.y), (49.0, 49.0));
    assert_eq!((plain.height(), plain.min.y - second.min.y), (34.0, 49.0));
}

/// Covers: [F-WIDGETS-MENU] a click activates an item once; disabled items never activate.
#[test]
fn menu_click() {
    // A click is counted once per activation; disabled items must never be counted
    let mut harness = Harness::new_ui_state(
        |ui, picked: &mut Vec<usize>| {
            let t = setup(ui);
            picked.extend(menu_list(ui, &t, "s-menu", &menu_entries()));
        },
        Vec::new(),
    );
    harness.run();
    by_id(&harness, "s-m-bold").click();
    harness.run();
    by_id(&harness, "s-m-gone").click();
    harness.run();
    assert_eq!(harness.state(), &vec![1]);
}

/// Covers: [F-WIDGETS-MENU] arrow keys move the highlight over enabled items (skipping separator and disabled), Enter
/// activates it.
#[test]
fn menu_keyboard() {
    // Arrow keys move the highlight over enabled items and Enter activates it
    let mut harness = Harness::new_ui_state(
        |ui, picked: &mut Vec<usize>| {
            let t = setup(ui);
            picked.extend(menu_list(ui, &t, "s-menu", &menu_entries()));
        },
        Vec::new(),
    );
    harness.run();
    by_id(&harness, "s-menu").focus();
    harness.run();
    // Down, Down highlights "Left"; Down again wraps to "Copy"
    harness.key_press(Key::ArrowDown);
    harness.run();
    harness.key_press(Key::ArrowDown);
    harness.run();
    harness.key_press(Key::ArrowDown);
    harness.run();
    harness.key_press(Key::ArrowDown);
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state(), &vec![1]);
}

/// Covers: [F-WIDGETS-MENU] a secondary click opens a context menu; picking an entry reports its index and closes it.
#[test]
fn context_menu_opens_and_picks() {
    // The menu only exists after a secondary click on its target
    // The picked index is reported once and the menu closes afterwards
    let mut harness = Harness::new_ui_state(
        |ui, picked: &mut Vec<usize>| {
            let t = setup(ui);
            let (_, target) = ui.allocate_exact_size(Vec2::new(120.0, 40.0), Sense::click());
            target.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Target"));
            picked.extend(context_menu(&target, &t, "s-ctx", &menu_entries()));
        },
        Vec::new(),
    );
    harness.run();
    assert!(!has_id(&harness, "s-m-copy"));
    harness.get_by_label("Target").click_secondary();
    harness.run();
    harness.run();
    by_id(&harness, "s-m-copy").click();
    harness.run();
    assert_eq!(harness.state(), &vec![0]);
    assert!(!has_id(&harness, "s-m-copy"));
}

// ------------------------------------------------------------------- Dialogs

/// A two-button confirmation; the first button has the focus when it opens and the second cancels.
fn dialog_spec() -> ConfirmSpec<'static> {
    const BUTTONS: [ConfirmButton<'static>; 2] = [
        ConfirmButton {
            id: "s-d-ok",
            label: "OK",
            variant: ButtonVariant::Primary,
            icon: None,
        },
        ConfirmButton {
            id: "s-d-cancel",
            label: "Cancel",
            variant: ButtonVariant::Default,
            icon: None,
        },
    ];
    ConfirmSpec {
        id: "s-dialog",
        title: "Delete file",
        message: "Really delete?",
        icon: Icon::TriangleAlert,
        tone: TileTone::Warning,
        width: 440.0,
        size: 13.0,
        muted: false,
        buttons: &BUTTONS,
        cancel: Some(1),
        focus: Some(0),
    }
}

/// Runs the dialog test app and collects the results.
fn dialog_harness<'a>() -> Harness<'a, Vec<usize>> {
    Harness::new_ui_state(
        |ui, picked: &mut Vec<usize>| {
            let theme = setup(ui);
            picked.extend(confirm_dialog(ui.ctx(), &theme, &dialog_spec()));
        },
        Vec::new(),
    )
}

/// Covers: [F-WIDGETS-DIALOG] the dialog has the dialog role, the title as name, the message and named buttons.
#[test]
fn dialog_roles() {
    // Title, message and buttons are looked up by their accessible names
    let mut harness = dialog_harness();
    harness.run();
    assert_eq!(role_of(&harness, "s-dialog"), Role::AlertDialog);
    assert_eq!(
        by_id(&harness, "s-dialog").accesskit_node().label().as_deref(),
        Some("Delete file")
    );
    assert!(harness.query_by_label("Really delete?").is_some());
    assert_eq!(role_of(&harness, "s-d-ok"), Role::Button);
    assert_eq!(role_of(&harness, "s-d-cancel"), Role::Button);
}

/// Covers: [F-WIDGETS-DIALOG] clicking a button reports its index.
#[test]
fn dialog_click() {
    // The state records which button index was reported
    let mut harness = dialog_harness();
    harness.run();
    by_id(&harness, "s-d-cancel").click();
    harness.run();
    assert_eq!(harness.state(), &vec![1]);
}

/// Covers: [F-WIDGETS-DIALOG] Enter presses the focused button and Escape the cancel button.
/// Ports: R5-05 primitives#22 primitives#24
#[test]
fn dialog_keyboard() {
    // Enter maps to the focused button (the first one here) and Escape to the cancel button
    let mut harness = dialog_harness();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state(), &vec![0]);
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(harness.state(), &vec![0, 1]);
}

// -------------------------------------------------------------------- Others

/// Covers: [F-WIDGETS-AUTOCOMPLETE] typing shows matching suggestions with roles; picking one fills the field.
#[test]
fn autocomplete_suggests_and_picks() {
    // Typing opens a suggestion list; picking an entry writes it into the field
    let options: Vec<String> = ["Dropbox", "Box", "Imgur"].map(String::from).to_vec();
    let mut harness = Harness::new_ui_state(
        move |ui, text: &mut String| {
            let t = setup(ui);
            let spec = AutoCompleteSpec {
                id: "s-ac",
                label: "Service",
                hint: "Service",
                options: &options,
                limit: 5,
                enabled: true,
                width: 200.0,
            };
            autocomplete(ui, &t, &spec, text);
        },
        String::new(),
    );
    harness.run();
    assert_eq!(role_of(&harness, "s-ac"), Role::ComboBox);
    by_id(&harness, "s-ac").focus();
    harness.run();
    by_id(&harness, "s-ac").type_text("box");
    harness.run();
    harness.run();
    assert_eq!(role_of(&harness, "s-ac-opt-0"), Role::ListBoxOption);
    // "Box" (prefix) comes first, then "Dropbox"
    assert!(by_id(&harness, "s-ac-opt-0").accesskit_node().label().as_deref() == Some("Box"));
    assert!(!has_id(&harness, "s-ac-opt-2"));
    by_id(&harness, "s-ac-opt-1").click();
    harness.run();
    assert_eq!(harness.state(), "Dropbox");
}

/// Covers: [F-WIDGETS-COLOR] a valid hex updates the colour; an invalid one keeps it.
/// Ports: R5-05 primitives#10
///
/// The old control is a dropdown (`.picker`, S-04): the closed control is a button, the hex edit is in the popup it opens (`<id>-hex`).
#[test]
fn color_input_parses_hex() {
    // The state is the current colour, which only a valid hex string may change
    // An invalid string must leave the colour as it was
    let mut harness = Harness::new_ui_state(
        |ui, c: &mut Color32| {
            let t = setup(ui);
            let spec = ColorInputSpec {
                id: "s-color",
                label: "Colour",
                enabled: true,
            };
            color_input(ui, &t, &spec, c);
        },
        Color32::from_rgb(1, 2, 3),
    );
    harness.run();
    // Closed: a button named by its label; no edit yet
    assert_eq!(role_of(&harness, "s-color"), Role::Button);
    assert!(
        !has_id(&harness, "s-color-hex"),
        "the hex edit is shown while the popup is closed"
    );
    // A click opens the popup with the hex edit
    by_id(&harness, "s-color").click();
    harness.run();
    assert_eq!(role_of(&harness, "s-color-hex"), Role::TextInput);
    by_id(&harness, "s-color-hex").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    by_id(&harness, "s-color-hex").type_text("#ff8800");
    harness.run();
    assert_eq!(*harness.state(), Color32::from_rgb(255, 136, 0));
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    by_id(&harness, "s-color-hex").type_text("#zz");
    harness.run();
    assert_eq!(*harness.state(), Color32::from_rgb(255, 136, 0));
}

/// Covers: [F-WIDGETS-CAPSULE] the capsule publishes its text; the separator and labelled switch row publish ids.
/// Ports: R5-05 primitives#12 primitives#15
#[test]
fn capsule_separator_and_switch_row() {
    let mut harness = Harness::new_ui_state(
        |ui, on: &mut bool| {
            let t = setup(ui);
            capsule(ui, &t, "s-zoom", "125%");
            separator(ui, &t, "s-sep", false);
            labeled_switch_row(ui, &t, "s-row", "Auto upload", "Upload after capture", on, true);
        },
        false,
    );
    harness.run();
    assert_eq!(
        by_id(&harness, "s-zoom").accesskit_node().label().as_deref(),
        Some("125%")
    );
    assert_eq!(role_of(&harness, "s-sep"), Role::Splitter);
    assert_eq!(role_of(&harness, "s-row"), Role::Switch);
    // The whole row toggles, also from the description text position
    by_id(&harness, "s-row").click();
    harness.run();
    assert!(*harness.state());
}

/// Covers: [F-WIDGETS-LIST] a virtual list lays out only the visible rows of a huge list and has the list role.
#[test]
fn virtual_list_draws_only_visible_rows() {
    // Rows are counted as they are drawn, so a huge list proves only the visible ones run
    let mut harness = Harness::new_ui_state(
        |ui, drawn: &mut usize| {
            let t = setup(ui);
            ui.set_max_height(200.0);
            let range = virtual_list(ui, &t, "s-list", "Items", 1_000_000, 24.0, |ui, row| {
                ui.label(format!("Row {row}"));
            });
            *drawn = range.len();
        },
        0,
    );
    harness.run();
    assert_eq!(role_of(&harness, "s-list"), Role::List);
    let drawn = *harness.state();
    assert!(drawn > 0 && drawn < 40, "{drawn}");
    // A zero-row list is fine
    let mut empty = Harness::new_ui(|ui| {
        let t = setup(ui);
        let range = virtual_list(ui, &t, "s-none", "None", 0, 24.0, |_, _| {});
        assert!(range.is_empty());
    });
    empty.run();
}

/// Covers: [F-WIDGETS-SLIDER] a key move of the value reports `changed()`, so a caller that reads it hears of the new value.
#[test]
fn slider_reports_a_key_move_as_changed() {
    // The state holds the value and whether the response ever reported a change
    let mut harness = Harness::new_ui_state(
        |ui, state: &mut (f64, bool)| {
            let t = setup(ui);
            let response = slider(ui, &t, &slider_spec(true), &mut state.0);
            // Remember a reported change across frames
            state.1 |= response.changed();
        },
        (3.0, false),
    );
    harness.run();
    // Nothing moved yet: nothing was reported
    assert!(!harness.state().1);
    by_id(&harness, "s-blur").focus();
    harness.run();
    harness.key_press(Key::ArrowRight);
    harness.run();
    // The value moved by one step and the move was reported
    assert_eq!(*harness.state(), (4.0, true));
}

/// Covers: [F-WIDGETS-NUMBER] a spinner step reports `changed()` with the new value already in place.
#[test]
fn number_field_reports_a_spinner_step_as_changed() {
    // The state holds the value and the value seen by the frame that reported the change
    let mut harness = Harness::new_ui_state(
        |ui, state: &mut (f64, Option<f64>)| {
            let t = setup(ui);
            let response = number_field(ui, &t, &number_spec(true), &mut state.0);
            // A reported change records the value the caller would read
            if response.changed() {
                state.1 = Some(state.0);
            }
        },
        (3.0, None),
    );
    harness.run();
    by_id(&harness, "s-count-up").click();
    harness.run();
    // The step went 3 -> 4 and the caller heard of it with 4
    assert_eq!(*harness.state(), (4.0, Some(4.0)));
}

/// Covers: [F-WIDGETS-SELECT] picking another option reports `changed()`.
#[test]
fn select_reports_a_new_choice_as_changed() {
    // The state holds the selected row and whether a change was reported
    let mut harness = Harness::new_ui_state(
        |ui, state: &mut (Option<usize>, bool)| {
            let t = setup(ui);
            let response = select(ui, &t, &select_spec(&SELECT_OPTIONS, true), &mut state.0);
            // Remember a reported change across frames
            state.1 |= response.changed();
        },
        (Some(0), false),
    );
    harness.run();
    assert!(!harness.state().1);
    by_id(&harness, "s-dest").click();
    harness.run();
    // The second row is disabled, so the third is the next real choice
    by_id(&harness, "s-dest-opt-2").click();
    harness.run();
    // The third option is selected and the change was reported
    assert_eq!(*harness.state(), (Some(2), true));
}
