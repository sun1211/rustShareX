//! Kittests of the inspectors, the Add and Help menus and the crop editor (S-STU-13 to S-STU-17, S-STU-23 to S-STU-25; plan v8 U-34).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use std::sync::Arc;
use sx_feature_studio::edit::{EditOp, Recording, apply};
use sx_feature_studio::hub::CropOf;
use sx_feature_studio::ui::menus::ADDED;
use sx_feature_studio::ui::preview::PreviewTexture;
use sx_feature_studio::ui::shell::{Parts, Shown, render_window};
use sx_feature_studio::ui::transport::Playhead;
use sx_feature_studio::ui::{Look, StudioCmd};
use sx_feature_studio::{STUDIO_EN, StudioState, StudioStatus, Tool};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_studio_model::{AnnotationKind, CaptionAnimation, CaptionStyle, Editor, Project, Selection};
use sx_ui_kit::theme::{Accent, Mode, Theme};

struct Rig {
    state: StudioState,
    parts: Parts,
    cmds: Vec<StudioCmd>,
}

fn window(editor: Editor, state: StudioState) -> Harness<'static, Rig> {
    let project = Project {
        editor,
        ..Project::default()
    };
    let mut h = Harness::builder()
        // High enough that no control has to be scrolled to
        .with_size(egui::vec2(1280.0, 2400.0))
        .build_ui_state(
            |ui, s: &mut Rig| {
                let mut i18n = I18n::new();
                i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
                i18n.add_resource("en", "studio", STUDIO_EN).unwrap();
                let theme = Theme::new(Mode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                // A recording with both sounds
                let sounds = ["system".to_owned(), "mic".to_owned()];
                let shown = Shown {
                    texture: &PreviewTexture::default(),
                    head: Playhead {
                        playing: false,
                        position_ms: 2000,
                        duration_ms: 10_000,
                    },
                    source_ms: 10_000,
                    size: (1280, 720),
                    webcam: (320, 240),
                    sounds: &sounds,
                    waves: &sx_feature_studio::waveform::Waveforms::default(),
                    export: &sx_feature_studio::jobs::ExportShared::default(),
                    library: &sx_feature_studio::library::LibraryShared::default(),
                    now_ms: 0,
                };
                let asked = render_window(ui, &look, &s.state, &shown, &mut s.parts);
                s.cmds.extend(asked);
            },
            Rig {
                state: StudioState {
                    status: StudioStatus::Ready,
                    duration_ms: 10_000,
                    project: Some(Arc::new(project)),
                    ..state
                },
                parts: Parts::default(),
                cmds: Vec::new(),
            },
        );
    h.step();
    h
}

fn has(h: &Harness<'_, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn title(h: &Harness<'_, Rig>) -> String {
    let node = h.get_by(|n| n.author_id() == Some("s-stu-inspector"));
    let node = node.accesskit_node();
    node.label().or_else(|| node.value()).unwrap_or_default()
}

/// Clicks and gives the answer time to be drawn.
fn click(h: &mut Harness<'_, Rig>, id: &str) -> Vec<StudioCmd> {
    h.state_mut().cmds.clear();
    h.get_by(|n| n.author_id() == Some(id)).click();
    // Press, answer, and a menu that opens
    for _ in 0..3 {
        h.step();
    }
    std::mem::take(&mut h.state_mut().cmds)
}

fn run(editor: &mut Editor, op: EditOp) -> String {
    let recording = Recording {
        duration_ms: 10_000,
        samples: &[],
    };
    apply(editor, op, &recording).unwrap().unwrap_or_default()
}

/// E-U34-2: the tuning controls come with Advanced and go with it. Covers: [F-RL-AP-07]
#[test]
fn advanced_shows_and_hides_the_tuning() {
    // A basic and an advanced control of each tool that has both
    for (tool, basic, tuning) in [
        (Tool::Scene, "s-stu-13-radius", "s-stu-13-blur"),
        (Tool::Cursor, "s-stu-14-size", "s-stu-14-stiffness"),
        (Tool::Webcam, "s-stu-15-show", "s-stu-15-margin"),
        (Tool::Settings, "s-stu-17-in", "s-stu-17-curve-in"),
    ] {
        let mut editor = Editor::default();
        editor.webcam.enabled = true;
        let state = StudioState {
            tool,
            ..StudioState::default()
        };
        let mut h = window(editor, state);
        assert!(has(&h, basic) && !has(&h, tuning), "{tool:?}");
        click(&mut h, "s-stu-advanced");
        assert!(has(&h, basic) && has(&h, tuning), "{tool:?}");
        click(&mut h, "s-stu-advanced");
        assert!(!has(&h, tuning), "{tool:?}");
    }
}

/// A click on a control asks for the change of its own value. Covers: [F-RL-LK-01][F-RL-LK-10]
#[test]
fn a_control_asks_for_its_own_change() {
    let state = StudioState {
        tool: Tool::Cursor,
        ..StudioState::default()
    };
    let mut h = window(Editor::default(), state);
    let shown = Editor::default().cursor.show_cursor;
    let wanted = json!({ "op": "setLook", "values": { "showCursor": !shown }, "joined": false });
    assert_eq!(
        click(&mut h, "s-stu-14-show"),
        [StudioCmd::new("studio.edit", wanted)]
    );
    // The same in another tool
    h.state_mut().state.tool = Tool::Scene;
    h.step();
    let asked = click(&mut h, "s-stu-13-background-9");
    assert_eq!(asked[0].params["values"], json!({ "wallpaper": "#FFFFFF" }));
}

/// E-U34-3: the one Add menu has every insertion, each with its command at the playhead. Covers: [F-RL-AP-07]
#[test]
fn the_add_menu_lists_every_insertion() {
    let asked: Vec<StudioCmd> = ADDED
        .iter()
        .map(|(id, ..)| {
            let mut h = window(Editor::default(), StudioState::default());
            click(&mut h, "s-stu-24");
            // All of them are there, whichever is taken
            assert!(ADDED.iter().all(|(id, ..)| has(&h, id)));
            click(&mut h, id).remove(0)
        })
        .collect();
    let names: Vec<String> = asked
        .iter()
        .map(|cmd| {
            let of = |key: &str| cmd.params[key].as_str().unwrap_or_default().to_owned();
            // An edit by its operation, a file by its use
            format!("{}{}{}", of("op"), of("for"), of("kind"))
        })
        .collect();
    let wanted = [
        "addZoom",
        "suggestZooms",
        "addSpeed",
        "addAnnotationtext",
        "image",
        "addAnnotationfigure",
        "addAnnotationblur",
        "addCaption",
        "audio",
    ];
    assert_eq!(names, wanted);
    let times = asked.iter().filter(|cmd| cmd.params["at"] == 2000).count();
    // Suggestions have no time, a caption has a start
    assert_eq!(times, 7);
    assert_eq!(asked[7].params["start"], 2000);
}

/// The one Help menu leads to the keys and to the documentation. Covers: [F-RL-AP-07]
#[test]
fn the_help_menu_leads_to_keys_and_documentation() {
    let mut h = window(Editor::default(), StudioState::default());
    click(&mut h, "s-stu-25");
    let keys = StudioCmd::new("studio.keys_dialog", json!({ "open": true }));
    assert_eq!(click(&mut h, "s-stu-25-keys"), [keys]);
    // The menu closed with the first choice
    click(&mut h, "s-stu-25");
    assert_eq!(
        click(&mut h, "s-stu-25-docs"),
        [StudioCmd::new("studio.docs", json!({}))]
    );
}

/// E-U34-6: a selected block shows its own controls with Delete at the end; without it the tool is back. Covers: [F-RL-AP-07]
#[test]
fn a_selected_block_shows_its_inspector() {
    let mut editor = Editor::default();
    let kind = AnnotationKind::Text;
    let content = "Hello".to_owned();
    let text = run(&mut editor, EditOp::AddAnnotation { kind, content, at: 0 });
    let zoom = run(&mut editor, EditOp::AddZoom { at: 0 });
    let mut h = window(editor, StudioState::default());
    assert_eq!(title(&h), "Scene");
    assert!(!has(&h, "s-stu-delete"));
    // The text first, then the zoom
    h.state_mut().state.selection = Selection {
        annotation: Some(text),
        ..Selection::default()
    };
    h.step();
    assert_eq!(title(&h), "Text");
    assert!(has(&h, "s-stu-text") && has(&h, "s-stu-text-size") && !has(&h, "s-stu-13-radius"));
    let bottom = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect().top();
    assert!(bottom("s-stu-delete") > bottom("s-stu-back"));
    let delete = StudioCmd::new("studio.delete_selected", json!({}));
    assert_eq!(click(&mut h, "s-stu-delete"), [delete]);
    h.state_mut().state.selection = Selection {
        zoom: Some(zoom),
        ..Selection::default()
    };
    h.step();
    // The camera's movement in all zooms is here too
    assert_eq!(title(&h), "Zoom");
    assert!(has(&h, "s-stu-zoom-depth") && has(&h, "s-stu-17-in"));
    h.state_mut().state.selection = Selection::default();
    h.step();
    assert_eq!(title(&h), "Scene");
}

/// E-U34-5: the crop is changed in its editor only, and the numbers there are pixels. Covers: [F-RL-LK-04]
#[test]
fn the_crop_has_one_editor() {
    let mut editor = Editor::default();
    editor.frame.crop_region.x = 0.25;
    editor.frame.crop_region.width = 0.5;
    let mut h = window(editor, StudioState::default());
    click(&mut h, "s-stu-advanced");
    // Every tool with everything shown: one button that opens the editor, no field of it
    for tool in [
        Tool::Scene,
        Tool::Cursor,
        Tool::Webcam,
        Tool::Captions,
        Tool::Settings,
    ] {
        // The advanced controls are there as well
        h.state_mut().state.tool = tool;
        h.step();
        let found = h
            .query_all_by(|n| {
                n.author_id()
                    .is_some_and(|id| id.contains("crop") || id.starts_with("s-stu-23"))
            })
            .count();
        assert_eq!(found, usize::from(tool == Tool::Scene), "{tool:?}");
        // The editor itself
    }
    h.state_mut().state.tool = Tool::Scene;
    h.step();
    let open = StudioCmd::new("studio.crop", json!({ "open": true }));
    assert_eq!(click(&mut h, "s-stu-13-crop"), [open]);
    h.state_mut().state.cropping = Some(CropOf::Recording);
    h.step();
    assert!(!has(&h, "s-stu-13-radius") && has(&h, "s-stu-23-handle-1-1"));
    let field = h.get_by(|n| n.author_id() == Some("s-stu-23-x"));
    let node = field.accesskit_node();
    let value = node
        .value()
        .unwrap_or_else(|| node.numeric_value().unwrap_or_default().to_string());
    assert!(value.starts_with("320"), "{value}");
    let reset = click(&mut h, "s-stu-23-reset");
    let all = json!({ "x": 0.0, "y": 0.0, "width": 1.0, "height": 1.0 });
    assert_eq!(reset[0].params["values"]["cropRegion"], all);
}

/// The webcam is cut in the same editor: its button is there with a webcam only, and the numbers are pixels of the webcam.
/// Covers: [F-RL-LK-11]
#[test]
fn the_webcam_is_cut_in_the_same_editor() {
    let mut editor = Editor::default();
    let state = StudioState {
        tool: Tool::Webcam,
        ..StudioState::default()
    };
    // Without a file there is nothing to cut
    assert!(!has(&window(editor.clone(), state.clone()), "s-stu-15-crop"));
    editor.webcam.source_path = Some("/face.mkv".into());
    // The right half of 320 pixels
    editor.webcam.crop_region.x = 0.5;
    editor.webcam.crop_region.width = 0.5;
    let mut h = window(editor, state);
    let open = StudioCmd::new("studio.crop", json!({ "open": true, "of": "webcam" }));
    assert_eq!(click(&mut h, "s-stu-15-crop"), [open]);
    h.state_mut().state.cropping = Some(CropOf::Webcam);
    h.step();
    let field = h.get_by(|n| n.author_id() == Some("s-stu-23-x"));
    let node = field.accesskit_node();
    let value = node
        .value()
        .unwrap_or_else(|| node.numeric_value().unwrap_or_default().to_string());
    assert!(value.starts_with("160"), "{value}");
    let reset = click(&mut h, "s-stu-23-reset");
    let all = json!({ "x": 0.0, "y": 0.0, "width": 1.0, "height": 1.0 });
    assert_eq!(reset[0].params["values"]["webcam"]["cropRegion"], all);
    assert!(reset[0].params["values"].get("cropRegion").is_none());
}

/// An own gradient: colours are added up to five and taken away down to a plain colour, and its direction can be set.
/// Covers: [F-RL-LK-01]
#[test]
fn a_gradient_is_built_from_colors() {
    let mut editor = Editor::default();
    editor.frame.wallpaper = "#102030".into();
    // Applies what a click asks for and answers the new background
    let press = |editor: &mut Editor, id: &str| {
        let mut h = window(editor.clone(), StudioState::default());
        let asked = click(&mut h, id).remove(0);
        run(editor, serde_json::from_value(asked.params).unwrap());
        editor.frame.wallpaper.clone()
    };
    let h = window(editor.clone(), StudioState::default());
    assert!(!has(&h, "s-stu-13-angle") && !has(&h, "s-stu-13-color-remove"));
    let two = press(&mut editor, "s-stu-13-color-add");
    assert_eq!(two, "linear-gradient(135deg, #102030, #22D3EE)");
    // Three more
    for _ in 0..3 {
        press(&mut editor, "s-stu-13-color-add");
    }
    let mut h = window(editor.clone(), StudioState::default());
    assert!(has(&h, "s-stu-13-color-4") && !has(&h, "s-stu-13-color-add"));
    // One step of the slider with the arrow key
    h.get_by(|n| n.author_id() == Some("s-stu-13-angle")).focus();
    h.step();
    h.key_press(egui::Key::ArrowRight);
    h.step();
    h.step();
    let asked = h.state_mut().cmds.pop().unwrap();
    let text = asked.params["values"]["wallpaper"].as_str().unwrap().to_owned();
    assert!(text.starts_with("linear-gradient(136deg, #102030, "), "{text}");
    // Down to the first colour
    for _ in 0..4 {
        press(&mut editor, "s-stu-13-color-remove");
    }
    assert_eq!(editor.frame.wallpaper, "#102030");
    // A picture has no colours
    editor.frame.wallpaper = "/sea.png".into();
    let h = window(editor, StudioState::default());
    assert!(!has(&h, "s-stu-13-color-0") && !has(&h, "s-stu-13-color-add") && has(&h, "s-stu-13-desktop"));
}

/// A new style of the captions brings its colours, box and animation, and the counted lines stay whole numbers. Covers: [F-RL-LK-13]
#[test]
fn a_caption_style_brings_its_look() {
    let mut editor = Editor::default();
    editor.caption_settings.enabled = true;
    let state = StudioState {
        tool: Tool::Captions,
        ..StudioState::default()
    };
    let mut h = window(editor.clone(), state);
    click(&mut h, "s-stu-16-style");
    h.state_mut().cmds.clear();
    h.get_by_label("Paper").click();
    h.step();
    h.step();
    // What the window asked for is applied as the app does
    let asked = h.state_mut().cmds.remove(0);
    let op: EditOp = serde_json::from_value(asked.params).unwrap();
    run(&mut editor, op);
    let look = &editor.caption_settings;
    assert_eq!(look.style, CaptionStyle::Paper);
    assert_eq!(
        (look.text_color.as_str(), look.background_opacity),
        ("#1F2937", 0.94)
    );
    assert_eq!(look.animation_style, CaptionAnimation::Fade);
    // What the style does not name stays
    assert!(look.enabled && look.font_size == 30.0);
    // One step of the slider with the arrow key
    let rows = h.get_by(|n| n.author_id() == Some("s-stu-16-rows"));
    rows.focus();
    h.step();
    h.key_press(egui::Key::ArrowRight);
    h.step();
    h.step();
    let asked = h.state_mut().cmds.pop().unwrap();
    let op: EditOp = serde_json::from_value(asked.params).unwrap();
    run(&mut editor, op);
    assert_eq!(editor.caption_settings.max_rows, 2);
}

/// S-STU-16 and S-STU-26: the button says what it will do, a download is asked about with its size, and while it runs it can be
/// stopped. Covers: [F-RL-LK-13]
#[test]
fn captions_from_speech_have_their_controls() {
    let with = |speech: sx_feature_studio::speech_job::SpeechState| {
        let state = StudioState {
            tool: Tool::Captions,
            speech,
            ..StudioState::default()
        };
        window(Editor::default(), state)
    };
    let label = |h: &Harness<'_, Rig>, id: &str| {
        let node = h.get_by(|n| n.author_id() == Some(id));
        let node = node.accesskit_node();
        node.label().or_else(|| node.value()).unwrap_or_default()
    };
    let mut speech = sx_feature_studio::speech_job::SpeechState::default();
    let mut h = with(speech.clone());
    assert_eq!(label(&h, "s-stu-16-make"), "Download 148 MB and start");
    assert_eq!(label(&h, "s-stu-16-count"), "No captions yet");
    let asked = click(&mut h, "s-stu-16-make");
    assert_eq!(asked, [StudioCmd::new("studio.speech_make", json!({}))]);
    // The question
    speech.asked = Some(sx_feature_studio::speech_job::Wanted {
        bytes: 147_951_465,
        program: false,
    });
    let mut h = with(speech.clone());
    let yes = click(&mut h, "s-stu-26-yes");
    assert_eq!(
        yes,
        [StudioCmd::new("studio.speech_make", json!({ "download": true }))]
    );
    let no = click(&mut h, "s-stu-26-no");
    assert_eq!(no, [StudioCmd::new("studio.speech_cancel", json!({}))]);
    // The model is there; deleting it is a rare wish
    speech.asked = None;
    speech.models = [true, false];
    let mut h = with(speech.clone());
    assert_eq!(label(&h, "s-stu-16-make"), "Make captions");
    assert!(!has(&h, "s-stu-16-delete-model"));
    click(&mut h, "s-stu-advanced");
    let delete = click(&mut h, "s-stu-16-delete-model");
    assert_eq!(delete, [StudioCmd::new("studio.speech_delete", json!({}))]);
    // On its way
    speech.running = true;
    speech.shared.set_percent(Some(42));
    let mut h = with(speech.clone());
    assert_eq!(label(&h, "s-stu-16-progress-text"), "Downloading: 42 %");
    assert!(!has(&h, "s-stu-16-make"));
    let stop = click(&mut h, "s-stu-16-stop");
    assert_eq!(stop, [StudioCmd::new("studio.speech_cancel", json!({}))]);
    speech.shared.set_percent(None);
    assert_eq!(
        label(&with(speech), "s-stu-16-progress-text"),
        "Listening to the recording…"
    );
}
