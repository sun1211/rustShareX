//! Kittests of the Studio window (S-STU-10, S-STU-12; plan v8 K-08).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use std::sync::Arc;
use sx_feature_studio::ui::preview::PreviewTexture;
use sx_feature_studio::ui::shell::{FocusOnce, Parts, Shown, render_window};
use sx_feature_studio::ui::transport::{Playhead, format_time};
use sx_feature_studio::ui::{Look, StudioCmd};
use sx_feature_studio::{STUDIO_EN, StudioState, StudioStatus, Tool};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_studio_model::Project;
use sx_ui_kit::theme::{Accent, Mode, Theme};

struct Rig {
    state: StudioState,
    head: Playhead,
    parts: Parts,
    cmds: Vec<StudioCmd>,
}

fn window(status: StudioStatus) -> Harness<'static, Rig> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        // Draws the window with the real strings and theme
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
                let shown = Shown {
                    texture: &PreviewTexture::default(),
                    head: s.head,
                    source_ms: 10_000,
                    size: (1280, 720),
                    sounds: &[],
                };
                let asked = render_window(ui, &look, &s.state, &shown, &mut s.parts);
                s.cmds.extend(asked);
            },
            Rig {
                state: StudioState {
                    status,
                    name: "ScreenRecording-1".into(),
                    duration_ms: 10_000,
                    // An open recording always has a project
                    project: Some(Arc::new(Project::default())),
                    ..StudioState::default()
                },
                head: Playhead {
                    playing: false,
                    position_ms: 2000,
                    duration_ms: 10_000,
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

fn label(h: &Harness<'_, Rig>, id: &str) -> String {
    let node = h.get_by(|n| n.author_id() == Some(id));
    let node = node.accesskit_node();
    node.label().or_else(|| node.value()).unwrap_or_default()
}

fn click(h: &mut Harness<'_, Rig>, id: &str) -> StudioCmd {
    h.state_mut().cmds.clear();
    h.get_by(|n| n.author_id() == Some(id)).click();
    // One frame for the press, one for the answer
    h.step();
    h.step();
    h.state().cmds.last().expect("a command").clone()
}

/// The parts of the layout in `Recordly-analysis.md` §4.3 and what each control asks for.
/// Covers: [F-RL-AP-07]
#[test]
fn the_editor_has_header_rail_inspector_preview_and_transport() {
    let mut h = window(StudioStatus::Ready);
    assert_eq!(label(&h, "s-stu-name"), "ScreenRecording-1");
    assert_eq!(label(&h, "s-stu-inspector"), "Scene");
    assert!(has(&h, "s-stu-12"));
    assert_eq!(label(&h, "s-stu-time"), "0:02.0 / 0:10.0");
    // The five tools, each with its inspector
    for (id, tool, title) in [
        ("s-stu-tool-cursor", Tool::Cursor, "Cursor"),
        ("s-stu-tool-webcam", Tool::Webcam, "Webcam"),
        ("s-stu-tool-captions", Tool::Captions, "Captions"),
        ("s-stu-tool-settings", Tool::Settings, "Settings"),
        ("s-stu-tool-scene", Tool::Scene, "Scene"),
    ] {
        let asked = click(&mut h, id);
        assert_eq!(asked, StudioCmd::new("studio.tool", json!({ "tool": tool })));
        h.state_mut().state.tool = tool;
        h.step();
        // The transport and the Home button
        assert_eq!(label(&h, "s-stu-inspector"), title);
    }
    assert_eq!(
        click(&mut h, "s-stu-play"),
        StudioCmd::new("studio.play", json!({}))
    );
    assert_eq!(
        click(&mut h, "s-stu-home"),
        StudioCmd::new("studio.open", json!({}))
    );
}

/// Space plays, once per press, also after a click on Play. Covers: [F-RL-AP-07]
#[test]
fn space_toggles_playback_once() {
    let mut h = window(StudioStatus::Ready);
    // The click must not leave the keyboard focus on the button
    click(&mut h, "s-stu-play");
    h.state_mut().cmds.clear();
    h.key_press(egui::Key::Space);
    h.step();
    h.step();
    assert_eq!(h.state().cmds, [StudioCmd::new("studio.play", json!({}))]);
}

/// Without a recording there are no tools and no transport. Covers: [F-RL-AP-08]
#[test]
fn home_and_failures_show_a_message_only() {
    let home = window(StudioStatus::Home);
    assert!(label(&home, "s-stu-message").starts_with("Record with the Studio"));
    let failed = window(StudioStatus::Failed("studio-failed-video"));
    assert_eq!(
        label(&failed, "s-stu-message"),
        "The recording could not be opened."
    );
    // Both cases
    for h in [&home, &failed] {
        assert!(!has(h, "s-stu-play") && !has(h, "s-stu-tool-scene"));
    }
}

/// Covers: [F-RL-AP-07]
#[test]
fn times_are_minutes_seconds_and_tenths() {
    assert_eq!(format_time(0), "0:00.0");
    assert_eq!(format_time(61_999), "1:01.9");
    assert_eq!(format_time(3_600_000), "60:00.0");
}

/// The editor asks for the front once per opening, and not in the frame that is drawn while the window is hidden.
/// Covers: [F-RL-REC-01]
#[test]
fn the_window_comes_to_the_front_once_per_opening() {
    let mut focus = FocusOnce::default();
    let first: Vec<bool> = (0..4).map(|_| focus.is_due(1)).collect();
    assert_eq!(first, [false, true, false, false]);
    // The next recording opens it again
    assert!(!focus.is_due(2) && focus.is_waiting());
    assert!(focus.is_due(2) && !focus.is_waiting());
}
