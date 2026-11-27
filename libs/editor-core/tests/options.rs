//! Ported from `$TS packages/core/test/editor/tool-options.test.ts` (style, saved options and tool options bar content).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp,
    missing_docs,
    clippy::missing_docs_in_private_items
)]

use sx_annotations::{
    AnnotationType, ArrowStyle, BorderStyle, CursorType, Kind, StepType, TextHorizontalAlignment,
    create_annotation, create_number, create_speech_balloon,
};
use sx_editor_core::{
    EditorStyle, EditorTool, ImageEditorOptions, StylePatch, ToolOption, apply_style_to_annotation,
    load_style_for_tool, option_tool_for, options_for_tool, save_style_for_tool, strength_range,
};

/// One row per persisted key: the tool, a change of the style, the saved value as text.
type Row = (
    EditorTool,
    fn(&mut EditorStyle),
    fn(&ImageEditorOptions) -> String,
    &'static str,
);

/// The rows of the table (one per persisted tool-style key).
fn rows() -> Vec<Row> {
    use EditorTool::{
        Arrow, Blur, Cursor, Highlight, Magnify, Pixelate, Rectangle, SpeechBalloon, Spotlight, Step, Text,
    };
    vec![
        (
            Rectangle,
            |s| s.selected_color = "#112233".into(),
            |o| o.border_color_hex.clone(),
            "#112233",
        ),
        (
            Rectangle,
            |s| s.fill_color = "#80445566".into(),
            |o| o.fill_color_hex.clone(),
            "#80445566",
        ),
        (
            Rectangle,
            |s| s.stroke_width = 9.0,
            |o| o.thickness.to_string(),
            "9",
        ),
        (
            Rectangle,
            |s| s.corner_radius = 12.0,
            |o| o.corner_radius.to_string(),
            "12",
        ),
        (
            Rectangle,
            |s| s.shadow_enabled = true,
            |o| o.shadow.to_string(),
            "true",
        ),
        (
            Rectangle,
            |s| s.border_style = BorderStyle::Dash,
            |o| format!("{:?}", o.border_style),
            "Dash",
        ),
        (
            Arrow,
            |s| s.arrow_style = ArrowStyle::Modern,
            |o| format!("{:?}", o.arrow_style),
            "Modern",
        ),
        (
            Cursor,
            |s| s.cursor_type = CursorType::Hand,
            |o| format!("{:?}", o.cursor_type),
            "Hand",
        ),
        (
            Text,
            |s| s.selected_color = "#010203".into(),
            |o| o.text_border_color_hex.clone(),
            "#010203",
        ),
        (
            Text,
            |s| s.text_color = "#FF0A0B0C".into(),
            |o| o.text_text_color_hex.clone(),
            "#FF0A0B0C",
        ),
        (
            Text,
            |s| s.stroke_width = 3.0,
            |o| o.text_thickness.to_string(),
            "3",
        ),
        (
            Text,
            |s| s.font_size = 72.0,
            |o| o.text_font_size.to_string(),
            "72",
        ),
        (
            Text,
            |s| s.font_family = "Arial".into(),
            |o| o.text_font_family.clone(),
            "Arial",
        ),
        (
            Text,
            |s| s.text_horizontal_alignment = TextHorizontalAlignment::Left,
            |o| format!("{:?}", o.text_horizontal_alignment),
            "Left",
        ),
        (
            Text,
            |s| s.text_bold = false,
            |o| o.text_bold.to_string(),
            "false",
        ),
        (
            Text,
            |s| s.text_italic = true,
            |o| o.text_italic.to_string(),
            "true",
        ),
        (
            Text,
            |s| s.text_underline = true,
            |o| o.text_underline.to_string(),
            "true",
        ),
        (
            Text,
            |s| s.fill_color = "#FF112233".into(),
            |o| o.text_fill_color_hex.clone(),
            "#FF112233",
        ),
        (
            SpeechBalloon,
            |s| s.selected_color = "#0A0A0A".into(),
            |o| o.speech_balloon_border_color_hex.clone(),
            "#0A0A0A",
        ),
        (
            SpeechBalloon,
            |s| s.fill_color = "#FFEEDD".into(),
            |o| o.speech_balloon_fill_color_hex.clone(),
            "#FFEEDD",
        ),
        (
            SpeechBalloon,
            |s| s.text_color = "#FF111111".into(),
            |o| o.speech_balloon_text_color_hex.clone(),
            "#FF111111",
        ),
        (
            SpeechBalloon,
            |s| s.stroke_width = 6.0,
            |o| o.speech_balloon_thickness.to_string(),
            "6",
        ),
        (
            SpeechBalloon,
            |s| s.font_size = 24.0,
            |o| o.speech_balloon_font_size.to_string(),
            "24",
        ),
        (
            SpeechBalloon,
            |s| s.font_family = "Verdana".into(),
            |o| o.speech_balloon_font_family.clone(),
            "Verdana",
        ),
        (
            SpeechBalloon,
            |s| s.text_horizontal_alignment = TextHorizontalAlignment::Right,
            |o| format!("{:?}", o.speech_balloon_text_horizontal_alignment),
            "Right",
        ),
        (
            SpeechBalloon,
            |s| s.text_bold = false,
            |o| o.speech_balloon_text_bold.to_string(),
            "false",
        ),
        (
            SpeechBalloon,
            |s| s.text_italic = true,
            |o| o.speech_balloon_text_italic.to_string(),
            "true",
        ),
        (
            SpeechBalloon,
            |s| s.text_underline = true,
            |o| o.speech_balloon_text_underline.to_string(),
            "true",
        ),
        (
            SpeechBalloon,
            |s| s.tail = false,
            |o| o.speech_balloon_tail.to_string(),
            "false",
        ),
        (
            Step,
            |s| s.selected_color = "#222222".into(),
            |o| o.step_border_color_hex.clone(),
            "#222222",
        ),
        (
            Step,
            |s| s.fill_color = "#333333".into(),
            |o| o.step_fill_color_hex.clone(),
            "#333333",
        ),
        (
            Step,
            |s| s.text_color = "#FF444444".into(),
            |o| o.step_text_color_hex.clone(),
            "#FF444444",
        ),
        (
            Step,
            |s| s.stroke_width = 5.0,
            |o| o.step_thickness.to_string(),
            "5",
        ),
        (
            Step,
            |s| s.font_size = 20.0,
            |o| o.step_font_size.to_string(),
            "20",
        ),
        (
            Step,
            |s| s.text_bold = false,
            |o| o.step_text_bold.to_string(),
            "false",
        ),
        (
            Step,
            |s| s.step_type = StepType::UppercaseRoman,
            |o| format!("{:?}", o.step_type),
            "UppercaseRoman",
        ),
        (Step, |s| s.tail = false, |o| o.step_tail.to_string(), "false"),
        (
            Highlight,
            |s| s.fill_color = "#AAFFFF00".into(),
            |o| o.highlight_fill_color_hex.clone(),
            "#AAFFFF00",
        ),
        (
            Blur,
            |s| s.effect_strength = 77.0,
            |o| o.blur_strength.to_string(),
            "77",
        ),
        (
            Pixelate,
            |s| s.effect_strength = 44.0,
            |o| o.pixelate_strength.to_string(),
            "44",
        ),
        (
            Magnify,
            |s| s.effect_strength = 5.0,
            |o| o.magnifier_strength.to_string(),
            "5",
        ),
        (
            Magnify,
            |s| s.effect_ellipse = true,
            |o| o.magnifier_ellipse.to_string(),
            "true",
        ),
        (
            Spotlight,
            |s| s.effect_strength = 66.0,
            |o| o.spotlight_strength.to_string(),
            "66",
        ),
        (
            Spotlight,
            |s| s.spotlight_blur = 9.0,
            |o| o.spotlight_blur.to_string(),
            "9",
        ),
        (
            Spotlight,
            |s| s.effect_ellipse = true,
            |o| o.spotlight_ellipse.to_string(),
            "true",
        ),
    ]
}

/// Covers: [F-ED-29]
/// Ports: R3-16 tool-options#4 tool-options#5
#[test]
fn every_style_change_is_saved_into_its_key_and_loads_back() {
    let initial = EditorStyle::default();
    // One row per persisted key: save the patched style, read the key, load it into a fresh style
    for (tool, patch, read, expected) in rows() {
        let mut style = load_style_for_tool(&initial, tool, &ImageEditorOptions::default());
        patch(&mut style);
        let saved = save_style_for_tool(&ImageEditorOptions::default(), tool, &style);
        assert_eq!(read(&saved), expected, "{tool:?} key");
        // Loading the saved options restores the patched value
        let loaded = load_style_for_tool(&initial, tool, &saved);
        let again = save_style_for_tool(&ImageEditorOptions::default(), tool, &loaded);
        assert_eq!(read(&again), expected, "{tool:?} round trip");
    }
    // The table covers all the distinct keys of the design
    assert!(rows().len() >= 34);
}

/// Covers: [F-ED-29]
/// Ports: R3-16 tool-options#13
#[test]
fn text_background_defaults_to_transparent_and_round_trips() {
    let options = ImageEditorOptions::default();
    let style = load_style_for_tool(&EditorStyle::default(), EditorTool::Text, &options);
    assert_eq!(
        (options.text_fill_color_hex.as_str(), style.fill_color.as_str()),
        ("#00000000", "#00000000")
    );
    let mut tinted = style;
    tinted.fill_color = "#FF112233".into();
    let saved = save_style_for_tool(&options, EditorTool::Text, &tinted);
    // The shape fill key is untouched
    assert_eq!(
        (saved.text_fill_color_hex.as_str(), saved.fill_color_hex.as_str()),
        ("#FF112233", options.fill_color_hex.as_str())
    );
}

/// Covers: [F-ED-29]
/// Ports: R3-16 tool-options#1
#[test]
fn each_tool_shows_exactly_the_options_of_the_design() {
    use ToolOption::{
        ArrowStyleOption, BorderColor, BorderStyleOption, CornerRadius, CursorTypeOption, FillColor, Shadow,
        TextColor, Thickness,
    };
    assert_eq!(
        options_for_tool(EditorTool::Rectangle),
        [
            BorderColor,
            FillColor,
            Thickness,
            BorderStyleOption,
            CornerRadius,
            Shadow
        ]
    );
    assert!(options_for_tool(EditorTool::Arrow).contains(&ArrowStyleOption));
    assert_eq!(options_for_tool(EditorTool::Cursor), [CursorTypeOption]);
    // Text: text colour, outline, then background
    assert_eq!(
        options_for_tool(EditorTool::Text)[..3],
        [TextColor, BorderColor, FillColor]
    );
    assert!(options_for_tool(EditorTool::Step).contains(&ToolOption::StartNumber));
    // Tools without options
    for tool in [
        EditorTool::Select,
        EditorTool::Crop,
        EditorTool::CutOut,
        EditorTool::Image,
        EditorTool::Emoji,
        EditorTool::SmartEraser,
    ] {
        assert!(options_for_tool(tool).is_empty(), "{tool:?}");
    }
}

/// Covers: [F-ED-29]
/// Ports: R3-16 tool-options#2
#[test]
fn the_strength_slider_and_ellipse_switch_belong_to_the_effect_tools() {
    // Effect tools and the plain rectangle are the ones that show these options
    let tools = [
        EditorTool::Blur,
        EditorTool::Pixelate,
        EditorTool::Magnify,
        EditorTool::Spotlight,
        EditorTool::Highlight,
        EditorTool::Rectangle,
    ];
    let with = |option: ToolOption| {
        tools
            .iter()
            .copied()
            .filter(|t| options_for_tool(*t).contains(&option))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        with(ToolOption::Strength),
        vec![
            EditorTool::Blur,
            EditorTool::Pixelate,
            EditorTool::Magnify,
            EditorTool::Spotlight
        ]
    );
    assert_eq!(
        with(ToolOption::Ellipse),
        vec![EditorTool::Magnify, EditorTool::Spotlight]
    );
    assert_eq!(with(ToolOption::BlurAmount), vec![EditorTool::Spotlight]);
    assert_eq!(strength_range(EditorTool::Blur), (1.0, 200.0));
    assert_eq!(strength_range(EditorTool::Magnify), (1.0, 10.0));
    assert_eq!(strength_range(EditorTool::Spotlight), (1.0, 100.0));
}

/// Covers: [F-ED-29]
/// Ports: R3-16 tool-options#3
#[test]
fn with_the_select_tool_the_selected_annotation_decides() {
    let ellipse = create_annotation(AnnotationType::Ellipse, "e");
    // With Select, the selected annotation's type picks the option set
    assert_eq!(
        option_tool_for(EditorTool::Select, Some(&ellipse)),
        EditorTool::Ellipse
    );
    assert_eq!(option_tool_for(EditorTool::Select, None), EditorTool::Select);
    assert_eq!(
        option_tool_for(EditorTool::Rectangle, Some(&ellipse)),
        EditorTool::Rectangle
    );
    assert_eq!(
        option_tool_for(EditorTool::Select, Some(&create_number("n"))),
        EditorTool::Step
    );
}

/// Covers: [F-ED-29]
/// Ports: R3-16 tool-options#8
#[test]
fn a_style_applies_only_to_the_annotation_types_it_fits() {
    // Text-like annotations take font values
    let text = create_annotation(AnnotationType::Text, "t");
    let patch = StylePatch {
        font_size: Some(48.0),
        text_bold: Some(false),
        text_color: Some("#FFFF0000".into()),
        ..StylePatch::default()
    };
    // The patched annotation must still be a text annotation
    let Kind::Text {
        font_size,
        is_bold,
        text_color,
        ..
    } = apply_style_to_annotation(&text, &patch).kind
    else {
        panic!("kind")
    };
    assert_eq!(
        (font_size, is_bold, text_color.as_str()),
        (48.0, false, "#FFFF0000")
    );
    // Highlights take the colour as fill, not as stroke
    let highlight = create_annotation(AnnotationType::Highlight, "h");
    let patch = StylePatch {
        selected_color: Some("#123456".into()),
        fill_color: Some("#80FFFF00".into()),
        ..StylePatch::default()
    };
    let out = apply_style_to_annotation(&highlight, &patch);
    assert_eq!(
        (out.stroke_color.as_str(), out.fill_color.as_str()),
        (highlight.stroke_color.as_str(), "#80FFFF00")
    );
    // Spotlights take strength as darkness (50/100 of 255 = 127) and the blur
    let spot = create_annotation(AnnotationType::Spotlight, "s");
    let patch = StylePatch {
        effect_strength: Some(50.0),
        spotlight_blur: Some(4.0),
        effect_ellipse: Some(true),
        ..StylePatch::default()
    };
    // The patched annotation must still be a spotlight
    let Kind::Spotlight {
        darken_opacity,
        blur_amount,
        is_ellipse,
        ..
    } = apply_style_to_annotation(&spot, &patch).kind
    else {
        panic!("kind")
    };
    assert_eq!((darken_opacity, blur_amount, is_ellipse), (127.0, 4.0, true));
    // Values that do not apply are ignored: an arrow takes the arrow style only
    let arrow = create_annotation(AnnotationType::Arrow, "a");
    let patch = StylePatch {
        corner_radius: Some(9.0),
        font_size: Some(99.0),
        arrow_style: Some(ArrowStyle::Double),
        ..StylePatch::default()
    };
    // The kind must survive the patch
    let Kind::Arrow { style, .. } = apply_style_to_annotation(&arrow, &patch).kind else {
        panic!("kind")
    };
    assert_eq!(style, ArrowStyle::Double);
}

/// Covers: [F-ED-29]
/// Ports: R3-16 tool-options#9
#[test]
fn underline_goes_to_text_and_speech_balloon_only() {
    let patch = StylePatch {
        text_underline: Some(true),
        ..StylePatch::default()
    };
    // Underline must keep the text kind
    let Kind::Text { is_underline, .. } =
        apply_style_to_annotation(&create_annotation(AnnotationType::Text, "t"), &patch).kind
    else {
        panic!("kind")
    };
    assert!(is_underline);
    // Underline must keep the speech balloon kind
    let Kind::SpeechBalloon { is_underline, .. } =
        apply_style_to_annotation(&create_speech_balloon("b"), &patch).kind
    else {
        panic!("kind")
    };
    assert!(is_underline);
    // A step number has no underline: it stays a Number
    assert!(matches!(
        apply_style_to_annotation(&create_number("n"), &patch).kind,
        Kind::Number { .. }
    ));
}
