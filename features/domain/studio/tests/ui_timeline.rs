//! Kittests of the timeline (S-STU-11; plan v8 U-32).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use egui::{Event, Modifiers, MouseWheelUnit, Pos2, Rect, TouchPhase, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use sx_feature_studio::STUDIO_EN;
use sx_feature_studio::ui::timeline::{TimelineData, TimelineState, render_timeline};
use sx_feature_studio::ui::{Look, StudioCmd};
use sx_feature_studio::waveform::Waveforms;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_studio_model::{Clip, Editor, Selection, ZoomRegion};
use sx_ui_kit::theme::{Accent, Mode, Theme};

struct Rig {
    editor: Editor,
    selection: Selection,
    state: TimelineState,
    cmds: Vec<StudioCmd>,
    marks: Vec<i64>,
    waves: Waveforms,
}

/// Clips from 0 to 8 s and 8 to 16 s with a zoom from 4 to 5 s, 1015 px wide: 1000 px of rows and the scroll bar.
fn timeline() -> Harness<'static, Rig> {
    // Two clips with a cut between them and a zoom before the cut
    let clip = |id: &str, start_ms: i64, source: i64| Clip {
        id: id.into(),
        start_ms,
        end_ms: start_ms + 8000,
        source_start_ms: Some(source),
        ..Clip::default()
    };
    let editor = Editor {
        clips: vec![clip("a", 0, 0), clip("b", 8000, 20_000)],
        zooms: vec![ZoomRegion {
            id: "z".into(),
            start_ms: 4000,
            end_ms: 5000,
            ..ZoomRegion::default()
        }],
        ..Editor::default()
    };
    let mut h = Harness::builder()
        .with_size(vec2(1015.0, 220.0))
        // Fills the window with the timeline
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
                let data = TimelineData {
                    editor: &s.editor,
                    source_ms: 60_000,
                    selection: &s.selection,
                    position_ms: 0,
                    marks: &s.marks,
                    waves: &s.waves,
                };
                let place = Rect::from_min_size(Pos2::ZERO, vec2(1015.0, 220.0));
                s.cmds
                    .extend(render_timeline(ui, &look, &data, &mut s.state, place));
            },
            Rig {
                editor,
                selection: Selection::default(),
                state: TimelineState::default(),
                cmds: Vec::new(),
                marks: Vec::new(),
                waves: Waveforms::default(),
            },
        );
    h.step();
    h.step();
    h
}

fn rect(h: &Harness<'_, Rig>, id: &str) -> Rect {
    h.get_by(|n| n.author_id() == Some(id)).rect()
}

/// The commands since the last call.
fn asked(h: &mut Harness<'_, Rig>) -> Vec<(&'static str, Value)> {
    let cmds = std::mem::take(&mut h.state_mut().cmds);
    cmds.into_iter().map(|cmd| (cmd.id, cmd.params)).collect()
}

/// E-U32-4 in the widget: a zoom that is dropped 5 px before the cut lies against it, and only the release changes the project.
/// Covers: [F-RL-TL-09]
#[test]
fn a_zoom_dragged_near_a_cut_snaps_to_it() {
    let mut h = timeline();
    let (zoom, clip) = (rect(&h, "s-stu-block-zoom-z"), rect(&h, "s-stu-block-clip-a"));
    // Five points short of the cut
    let by = clip.right() - zoom.right() - 5.0;
    h.drag_at(zoom.center());
    h.step();
    h.hover_at(zoom.center() + vec2(by / 2.0, 0.0));
    h.step();
    h.hover_at(zoom.center() + vec2(by, 0.0));
    h.step();
    h.step();
    // The block is drawn where it will be
    assert_eq!(asked(&mut h), []);
    let held = rect(&h, "s-stu-block-zoom-z");
    assert!((held.right() - clip.right()).abs() < 0.5, "{held:?} {clip:?}");
    h.drop_at(zoom.center() + vec2(by, 0.0));
    h.step();
    let edit = json!({ "op": "moveZoom", "id": "z", "start": 7000 });
    assert_eq!(asked(&mut h), [("studio.edit", edit)]);
}

/// Presses and releases the button; answers what was asked for.
fn click(h: &mut Harness<'_, Rig>, at: Pos2, modifiers: Modifiers) -> Vec<(&'static str, Value)> {
    h.hover_at(at);
    h.step();
    // Down and up
    for pressed in [true, false] {
        h.event_modifiers(
            Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers,
            },
            modifiers,
        );
        h.step();
    }
    asked(h)
}

/// A click selects a block, adds one in an empty place, and moves the position on the axis; Shift adds a clip to the selection.
/// Covers: [F-RL-TL-09]
#[test]
fn a_click_selects_adds_or_seeks() {
    let mut h = timeline();
    let zoom = rect(&h, "s-stu-block-zoom-z");
    let pick =
        |kind: &str, id: &str, add: bool| ("studio.pick", json!({ "kind": kind, "id": id, "add": add }));
    assert_eq!(
        click(&mut h, zoom.center(), Modifiers::NONE),
        [pick("zoom", "z", false)]
    );
    let clip = rect(&h, "s-stu-block-clip-b").center();
    assert_eq!(click(&mut h, clip, Modifiers::SHIFT), [pick("clip", "b", true)]);
    // In the row of the zooms next to the zoom
    let empty = click(&mut h, pos2(750.0, zoom.center().y), Modifiers::NONE);
    assert_eq!((empty.len(), empty[0].0), (1, "studio.edit"));
    assert_eq!(empty[0].1["op"], "addZoom");
    // The gap between the clips is the moment of the cut
    let axis = rect(&h, "s-stu-axis");
    let cut = click(&mut h, pos2(500.0, axis.center().y), Modifiers::NONE);
    assert_eq!(cut, [("studio.seek", json!({ "ms": 8000 }))]);
}

/// E-U32-5 in the widget: Ctrl and the wheel change the scale, Shift and the wheel move. Covers: [F-RL-TL-09]
#[test]
fn the_wheel_zooms_with_ctrl_and_moves_with_shift() {
    let mut h = timeline();
    let wheel = |h: &mut Harness<'_, Rig>, y: f32, modifiers: Modifiers| {
        h.hover_at(pos2(500.0, 100.0));
        h.step();
        h.event_modifiers(
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0.0, y),
                phase: TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers,
            },
            modifiers,
        );
        // The movement is spread over some frames
        for _ in 0..30 {
            h.step();
        }
        h.state().state.view
    };
    let zoomed = wheel(&mut h, 200.0, Modifiers::COMMAND);
    assert!(zoomed.zoom > 1.5, "{zoomed:?}");
    // The middle stays in the middle
    let middle = zoomed.start_ms + 8000.0 / zoomed.zoom;
    assert!((middle - 8000.0).abs() < 200.0, "{zoomed:?}");
    let moved = wheel(&mut h, -100.0, Modifiers::SHIFT);
    assert_eq!(moved.zoom, zoomed.zoom);
    assert!(moved.start_ms > zoomed.start_ms, "{moved:?} {zoomed:?}");
}

/// A block shows its whole label while there is room, then its number, then nothing; the name stays readable for a screen reader.
/// Covers: [F-RL-TL-09]
#[test]
fn a_narrow_block_shows_only_its_number() {
    let mut h = timeline();
    h.state_mut().editor.zooms[0].end_ms = 4500;
    h.step();
    // Half a second is about 30 px
    let node = h.get_by(|n| n.author_id() == Some("s-stu-block-zoom-z"));
    assert_eq!(node.accesskit_node().label().unwrap(), "Zoom 1.8\u{d7}");
    let texts = |h: &Harness<'_, Rig>| {
        let shapes = h.output().shapes.iter();
        let texts = shapes.filter_map(|shape| {
            // Only the texts
            let egui::Shape::Text(text) = &shape.shape else {
                return None;
            };
            Some(text.galley.text().to_owned())
        });
        texts.collect::<Vec<_>>()
    };
    assert!(texts(&h).contains(&"1.8\u{d7}".to_owned()));
    h.state_mut().editor.zooms[0].end_ms = 7000;
    h.step();
    assert!(texts(&h).contains(&"Zoom 1.8\u{d7}".to_owned()));
    h.state_mut().editor.zooms[0].end_ms = 4200;
    h.step();
    assert!(!texts(&h).iter().any(|text| text.contains("1.8")));
}

/// A click on the axis close to a mark goes to the mark, one further away does not. Covers: [F-RL-AP-06]
#[test]
fn the_axis_snaps_to_marks() {
    let mut h = timeline();
    let at = pos2(200.0, rect(&h, "s-stu-axis").center().y);
    let free = click(&mut h, at, Modifiers::NONE)[0].1["ms"].as_i64().unwrap();
    // About 16 ms are one point here: four points away, then twenty-five
    for (mark, wanted) in [(free + 65, free + 65), (free + 400, free)] {
        h.state_mut().marks = vec![mark];
        h.step();
        let asked = click(&mut h, at, Modifiers::NONE);
        assert_eq!(asked, [("studio.seek", json!({ "ms": wanted }))]);
    }
}
