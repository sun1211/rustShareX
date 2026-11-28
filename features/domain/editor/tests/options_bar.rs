//! The tool options bar and the colour panels. Ported from `$TS packages/ui-dom/test/editor-toolbars.test.tsx`
//! ("colours" and "tool options bar").
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]

use sx_annotations::{BorderStyle, StepType, TextHorizontalAlignment};
use sx_editor_core::{EditorCore, EditorTool, ImageEditorOptions};
use sx_feature_editor::option_bar::{
    Chrome, Control, OptionValue, apply_option, apply_shadow, border_line_style, humanize, option_controls,
    parse_strength_input,
};
use sx_raster::RgbaImage;

/// A core with a white picture.
fn core() -> EditorCore {
    let mut core = EditorCore::new(ImageEditorOptions::default());
    core.load_image(RgbaImage::new(200, 100, vec![255; 200 * 100 * 4]).unwrap());
    core
}

/// The control ids the bar shows for the active tool.
fn ids(core: &EditorCore) -> Vec<&'static str> {
    option_controls(core, &["Segoe UI".to_owned(), "Arial".to_owned()])
        .iter()
        .map(Control::id)
        .collect()
}

fn text(v: &str) -> OptionValue {
    OptionValue::Text(v.to_owned())
}

/// Covers: [F-ED-05][F-ED-06][S-ED-01] only the options of the active tool show, and a change reaches the style and the saved options
#[test]
fn bar_shows_the_options_of_the_active_tool_and_changes_the_style() {
    let mut core = core();
    // The rectangle shows colours, thickness, line style, corner radius and shadow
    core.set_active_tool(EditorTool::Rectangle);
    assert_eq!(
        ids(&core),
        [
            "opt-border-color",
            "opt-fill-color",
            "opt-thickness",
            "opt-border-style",
            "opt-corner-radius",
            "opt-shadow"
        ]
    );
    // Thickness and line style reach the style; thickness is also remembered in the options
    assert!(apply_option(&mut core, "opt-thickness", &text("10")));
    assert!(apply_option(&mut core, "opt-border-style", &text("Dash")));
    assert_eq!(core.style().stroke_width, 10.0);
    assert_eq!(core.style().border_style, BorderStyle::Dash);
    assert_eq!(core.tool_options().thickness, 10.0);
    // Blur shows only its strength
    core.set_active_tool(EditorTool::Blur);
    assert_eq!(ids(&core), ["opt-strength"]);
    assert!(apply_option(
        &mut core,
        "opt-strength",
        &OptionValue::Number(120.0)
    ));
    assert_eq!(core.tool_options().blur_strength, 120.0);
    // An unknown id changes nothing
    assert!(!apply_option(&mut core, "opt-nope", &OptionValue::Flag(true)));
}

/// Covers: [F-ED-05][S-ED-01] the amount can be typed and is clamped to the slider range; text that is not a number is ignored
#[test]
fn typed_strength_is_clamped_and_junk_is_ignored() {
    // In range stays, above clamps down, below clamps up
    assert_eq!(parse_strength_input("7", 1.0, 100.0), Some(7.0));
    assert_eq!(parse_strength_input("9999", 1.0, 100.0), Some(100.0));
    assert_eq!(parse_strength_input("-4", 1.0, 100.0), Some(1.0));
    // Words and blanks are no number
    assert_eq!(parse_strength_input("abc", 1.0, 100.0), None);
    assert_eq!(parse_strength_input("  ", 1.0, 100.0), None);
}

/// Covers: [F-ED-10][S-ED-01] Freehand has an arrow head switch that changes the style
#[test]
fn freehand_arrow_switch() {
    let mut core = core();
    core.set_active_tool(EditorTool::Freehand);
    // The switch is listed, and clicking it sets the style
    assert!(ids(&core).contains(&"opt-freehand-arrow"));
    assert!(apply_option(
        &mut core,
        "opt-freehand-arrow",
        &OptionValue::Flag(true)
    ));
    assert!(core.style().freehand_arrow);
}

/// Covers: [F-ED-18][F-ED-19][S-ED-01] the ellipse switch exists for magnify and spotlight only; spotlight adds the blur amount
#[test]
fn ellipse_switch_and_blur_amount() {
    let mut core = core();
    let has = |core: &EditorCore, id: &str| ids(core).contains(&id_static(id));
    // Magnify: the switch only
    core.set_active_tool(EditorTool::Magnify);
    assert_eq!(
        (has(&core, "opt-ellipse"), has(&core, "opt-blur-amount")),
        (true, false)
    );
    // Spotlight: the switch and the blur amount
    core.set_active_tool(EditorTool::Spotlight);
    assert_eq!(
        (has(&core, "opt-ellipse"), has(&core, "opt-blur-amount")),
        (true, true)
    );
    // Other tools have neither
    core.set_active_tool(EditorTool::Blur);
    assert!(!has(&core, "opt-ellipse"));
}

/// The static form of a known id (the bar's ids are static strings).
fn id_static(id: &str) -> &'static str {
    ["opt-ellipse", "opt-blur-amount"]
        .into_iter()
        .find(|s| *s == id)
        .unwrap()
}

/// Covers: [F-ED-08][F-ED-23][S-ED-01] text options and step options reach the style
#[test]
fn text_and_step_options_reach_the_style() {
    let mut core = core();
    // Text options
    core.set_active_tool(EditorTool::Text);
    assert!(apply_option(&mut core, "opt-font-family", &text("Arial")));
    assert!(apply_option(&mut core, "opt-font-size", &text("72")));
    assert!(apply_option(&mut core, "opt-alignment", &text("Left")));
    // Bold starts on in the defaults: the click turns it off; italic turns on
    assert!(apply_option(&mut core, "opt-bold", &OptionValue::Flag(false)));
    assert!(apply_option(&mut core, "opt-italic", &OptionValue::Flag(true)));
    // All five fields reached the style
    let s = core.style();
    assert_eq!(
        (
            s.font_family.as_str(),
            s.font_size,
            s.text_horizontal_alignment,
            s.text_bold,
            s.text_italic
        ),
        ("Arial", 72.0, TextHorizontalAlignment::Left, false, true)
    );
    // Step options: numbering type and start number
    core.set_active_tool(EditorTool::Step);
    assert!(apply_option(&mut core, "opt-step-type", &text("UppercaseLetter")));
    assert!(apply_option(&mut core, "opt-start-number", &text("5")));
    assert_eq!(core.style().step_type, StepType::UppercaseLetter);
    assert_eq!(core.number_counter(), 5);
}

/// Covers: [F-ED-05][S-ED-01] the shadow toggle switches the shadow; the popup edits colour, blur, opacity and offsets
#[test]
fn shadow_toggle_and_popup() {
    let mut core = core();
    core.set_active_tool(EditorTool::Rectangle);
    assert!(apply_option(&mut core, "opt-shadow", &OptionValue::Flag(true)));
    assert!(core.style().shadow_enabled);
    // Each shadow field is set through its own control
    for (id, v) in [
        ("shadow-blur", 30.0),
        ("shadow-opacity", 0.5),
        ("shadow-offset-x", -10.0),
        ("shadow-offset-y", 12.0),
    ] {
        assert!(apply_shadow(&mut core, id, &OptionValue::Number(v)), "{id}");
    }
    assert!(apply_shadow(&mut core, "shadow-color", &text("#FF0000")));
    let o = core.tool_options();
    assert_eq!(
        (
            o.shadow_blur_radius,
            o.shadow_opacity,
            o.shadow_offset_x,
            o.shadow_offset_y
        ),
        (30.0, 0.5, -10.0, 12.0)
    );
    assert_eq!(o.shadow_color_hex, "#FF0000");
    // The popup ranges bound the values
    assert!(apply_shadow(
        &mut core,
        "shadow-blur",
        &OptionValue::Number(900.0)
    ));
    assert_eq!(core.tool_options().shadow_blur_radius, 200.0);
}

/// Covers: [F-ED-05][S-ED-01] choice text is humanized and a border style previews as a solid, dashed or dotted line
#[test]
fn choice_text_and_line_preview() {
    assert_eq!(humanize("DashDot"), "Dash Dot");
    assert_eq!(humanize("UppercaseLetter"), "Uppercase Letter");
    assert_eq!(humanize("Solid"), "Solid");
    assert_eq!(
        ["Solid", "Dash", "DashDotDot", "Dot"].map(border_line_style),
        ["solid", "dashed", "dashed", "dotted"]
    );
}

/// Covers: [F-ED-05][S-ED-01] a chosen colour is reported as used, one colour panel is open at a time
#[test]
fn recent_colours_and_a_single_open_panel() {
    let mut chrome = Chrome::default();
    // Using colours puts the newest first and drops a repeat
    chrome.use_color("#ABCDEF");
    chrome.use_color("#123456");
    chrome.use_color("#ABCDEF");
    assert_eq!(chrome.recent_colors, ["#ABCDEF", "#123456"]);
    // Opening the text colour closes the border colour
    chrome.toggle_panel("opt-border-color");
    assert_eq!(chrome.open_panel.as_deref(), Some("opt-border-color"));
    chrome.toggle_panel("opt-text-color");
    assert_eq!(chrome.open_panel.as_deref(), Some("opt-text-color"));
    // The same toggle again closes it
    chrome.toggle_panel("opt-text-color");
    assert_eq!(chrome.open_panel, None);
}
