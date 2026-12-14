//! Kittests of the video player window (S-TOOL-17), ported from `$TS packages/ui-dom/test/video-trim-player-windows.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::{Arc, Mutex};
use sx_feature_tools_video::VIDEO_TOOLS_EN;
use sx_feature_tools_video::player::{PlayerState, window_title};
use sx_feature_tools_video::ui::host::{Frame, FrameSource, PickKind, VideoHost};
use sx_feature_tools_video::ui::player::{PlayerUi, render_window};
use sx_feature_tools_video::ui::{Look, VideoCmd};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode as ThemeMode, Theme};

/// A decoder with a 10 s clip whose frames are 2x2 grey.
struct FakeFrames;

impl FrameSource for FakeFrames {
    fn length(&self, _path: &str) -> Option<f64> {
        Some(10.0)
    }
    fn frame(&self, _path: &str, _seconds: f64) -> Option<Frame> {
        Some(Frame {
            width: 2,
            height: 2,
            rgba: vec![128; 16],
        })
    }
}

/// A host that records the picker questions and offers the fake decoder.
#[derive(Default)]
struct FakeHost {
    calls: Mutex<Vec<String>>,
}

impl VideoHost for FakeHost {
    fn pick(&self, kind: PickKind) -> Option<String> {
        self.calls.lock().unwrap().push(format!("pick {kind:?}"));
        Some("/v/clip.mp4".into())
    }
    fn output_for(&self, _input: &str) -> (String, String) {
        (String::new(), String::new())
    }
    fn reveal(&self, _path: &str) {}
    fn frames(&self) -> Option<Arc<dyn FrameSource>> {
        Some(Arc::new(FakeFrames))
    }
}

struct Rig {
    form: PlayerUi,
    state: PlayerState,
    host: FakeHost,
    cmds: Vec<VideoCmd>,
}

fn has<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn label<S>(h: &Harness<'_, S>, id: &str) -> String {
    let node = h.get_by(|n| n.author_id() == Some(id));
    let node = node.accesskit_node();
    node.value().or_else(|| node.label()).unwrap_or_default()
}

fn disabled<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

fn window(state: PlayerState) -> Harness<'static, Rig> {
    // Set up the pieces used below
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 500.0))
        .build_ui_state(
            |ui, s: &mut Rig| {
                let mut i18n = I18n::new();
                i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
                i18n.add_resource("en", "video", VIDEO_TOOLS_EN).unwrap();
                let theme = Theme::new(ThemeMode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                let cmds = render_window(ui, &look, &mut s.form, &s.state, &s.host);
                s.cmds.extend(cmds);
            },
            Rig {
                form: PlayerUi::default(),
                state,
                host: FakeHost::default(),
                cmds: Vec::new(),
            },
        );
    h.step();
    h.step();
    h
}

fn opened() -> PlayerState {
    PlayerState {
        file: Some("/v/clip.mp4".into()),
        opened: true,
        loading: true,
        ..PlayerState::default()
    }
}

/// Covers: [F-T-21][S-TOOL-17] starts with the invitation and a disabled transport; Open asks the picker and the video shows
#[test]
fn starts_with_the_invitation_and_open_asks_the_picker_and_shows_the_video() {
    // Empty window first
    let mut h = window(PlayerState::default());
    assert!(label(&h, "vp-empty").contains("Open or drop a video to begin"));
    assert!(disabled(&h, "vp-play"));
    h.get_by(|n| n.author_id() == Some("vp-open")).click();
    h.step();
    assert!(
        h.state()
            .host
            .calls
            .lock()
            .unwrap()
            .contains(&"pick Video".to_string())
    );
    assert_eq!(h.state().cmds.last().unwrap().id, "video_player.open");
    // The kernel opened it: the video box and the loading hint show, the decoder reports the length
    h.state_mut().state = opened();
    // The probe runs on its own thread: step until its answer is sent
    for _ in 0..200 {
        h.step();
        // The loaded command is the probe's answer; stop waiting as soon as it is in
        if h.state().cmds.iter().any(|c| c.id == "video_player.loaded") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(has(&h, "vp-video"));
    assert_eq!(label(&h, "vp-loading"), "Loading video...");
    assert!(
        h.state()
            .cmds
            .iter()
            .any(|c| c.id == "video_player.loaded" && c.params["length"] == 10.0)
    );
    assert_eq!(
        window_title(Some("/v/clip.mp4")),
        "clip.mp4 - ShareX - Video player"
    );
}

/// Covers: [F-T-21][S-TOOL-17] keys: Ctrl+O opens, M mutes, arrows change the volume, F11 toggles fullscreen, Esc leaves it
#[test]
fn keys_open_mute_change_the_volume_and_toggle_fullscreen() {
    // Each key asks for its command and the control bar follows the state
    let mut h = window(opened());
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::O);
    h.step();
    assert!(
        h.state()
            .host
            .calls
            .lock()
            .unwrap()
            .contains(&"pick Video".to_string())
    );
    assert_eq!(label(&h, "vp-mute"), "Mute");
    // Handle each item in turn
    for (key, id) in [
        (egui::Key::M, "video_player.toggle_mute"),
        (egui::Key::ArrowDown, "video_player.volume_by"),
        (egui::Key::F11, "video_player.toggle_fullscreen"),
        (egui::Key::Escape, "video_player.exit_fullscreen"),
    ] {
        h.key_press(key);
        h.step();
        assert_eq!(h.state().cmds.last().unwrap().id, id);
    }
    assert_eq!(
        h.state()
            .cmds
            .iter()
            .find(|c| c.id == "video_player.volume_by")
            .unwrap()
            .params["delta"],
        -0.05
    );
    // The state after those commands
    h.state_mut().state.muted = true;
    h.state_mut().state.fullscreen = true;
    h.step();
    h.step();
    assert_eq!(label(&h, "vp-mute"), "Unmute");
    assert_eq!(label(&h, "vp-fullscreen"), "Exit fullscreen");
}

/// A file the OS drops on the window, known by its path only.
#[derive(Debug)]
struct Dropped(std::path::PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        // The player reads the path, never the bytes the OS offers
        Ok(Vec::new())
    }
}

/// The paths of the `video_player.open` commands asked so far.
fn opened_paths(h: &Harness<'_, Rig>) -> Vec<String> {
    h.state()
        .cmds
        .iter()
        .filter(|c| c.id == "video_player.open")
        .filter_map(|c| c.params["path"].as_str().map(str::to_owned))
        .collect()
}

/// Covers: [F-T-21][S-TOOL-17] FR-60 / v4/03 M-2: a file dropped on the player opens like Open file, without asking the picker;
/// of several files the first one plays, also while another video is open
/// Spec: `$TS video-player-window.tsx:103-108` (`onDrop` opens the first dropped path).
#[test]
fn a_dropped_file_opens_like_open_file_and_the_first_of_several_plays() {
    let mut h = window(PlayerState::default());
    // Nothing dropped yet: nothing opened
    assert!(opened_paths(&h).is_empty());
    // Two files land on the empty window
    for path in ["/v/dropped.mkv", "/v/second.mp4"] {
        h.input_mut().dropped_files.push(Arc::new(Dropped(path.into())));
    }
    h.step();
    h.step();
    // The first one opens once (the drop is one event, not repeated every frame), and the picker was not asked
    assert_eq!(opened_paths(&h), vec!["/v/dropped.mkv".to_owned()]);
    assert!(h.state().host.calls.lock().unwrap().is_empty());
    // With a video open, another drop replaces it
    h.state_mut().state = opened();
    h.input_mut()
        .dropped_files
        .push(Arc::new(Dropped("/v/other.mp4".into())));
    h.step();
    assert_eq!(
        opened_paths(&h),
        vec!["/v/dropped.mkv".to_owned(), "/v/other.mp4".to_owned()]
    );
}
