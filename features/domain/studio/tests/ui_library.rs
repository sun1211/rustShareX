//! Kittests of Home (S-STU-19) and the clips panel (S-STU-20; plan v8 U-40, U-43 and U-44).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use std::sync::Arc;
use sx_feature_studio::library::LibraryShared;
use sx_feature_studio::library_model::{Entry, Folder, Shelf, Sort};
use sx_feature_studio::ui::home::get_shown;
use sx_feature_studio::ui::preview::PreviewTexture;
use sx_feature_studio::ui::shell::{Parts, Shown, render_window};
use sx_feature_studio::ui::transport::Playhead;
use sx_feature_studio::ui::{Look, StudioCmd};
use sx_feature_studio::{STUDIO_EN, StudioState, StudioStatus};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_studio_model::Project;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// Now, in the tests: 100 days after the first of January 1970.
const NOW: u64 = 8_640_000_000;
const DAY: u64 = 86_400_000;

struct Rig {
    state: StudioState,
    library: LibraryShared,
    parts: Parts,
    cmds: Vec<StudioCmd>,
}

/// Three projects of different age and two recordings.
fn window(status: StudioStatus) -> Harness<'static, Rig> {
    let entry = |name: &str, days: u64, raw| Entry {
        path: format!("/{name}"),
        video: format!("/{name}.mkv"),
        name: name.to_owned(),
        updated_ms: NOW - days * DAY,
        raw,
        ..Entry::default()
    };
    let mut state = StudioState {
        status,
        duration_ms: 10_000,
        ..StudioState::default()
    };
    // Only the editor has a project
    state.project = (status == StudioStatus::Ready).then(|| Arc::new(Project::default()));
    state.library.entries = Arc::new(vec![
        entry("demo", 1, false),
        entry("Trip", 10, false),
        entry("old demo", 60, false),
        entry("first take", 2, true),
        entry("second take", 3, true),
    ]);
    state.library.shelf = Arc::new(Shelf {
        folders: vec![Folder {
            id: "1".into(),
            name: "Work".into(),
            color: "#70ad8a".into(),
            paths: vec!["/Trip".into()],
        }],
        recent: vec!["/Trip.sxstudio".into(), "/demo.sxstudio".into()],
        descending: true,
        ..Shelf::default()
    });
    // The window with the real strings and theme
    let mut h = Harness::builder()
        .with_step_dt(1.0 / 60.0)
        .with_size(egui::vec2(1280.0, 800.0))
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
                    webcam: (0, 0),
                    waves: &sx_feature_studio::waveform::Waveforms::default(),
                    texture: &PreviewTexture::default(),
                    head: Playhead {
                        playing: false,
                        position_ms: 2000,
                        duration_ms: 10_000,
                    },
                    source_ms: 10_000,
                    size: (1280, 720),
                    sounds: &[],
                    export: &sx_feature_studio::jobs::ExportShared::default(),
                    library: &s.library,
                    now_ms: NOW,
                };
                let asked = render_window(ui, &look, &s.state, &shown, &mut s.parts);
                s.cmds.extend(asked);
            },
            Rig {
                state,
                library: LibraryShared::default(),
                parts: Parts::default(),
                cmds: Vec::new(),
            },
        );
    h.step();
    h
}

/// The names of the widgets whose id is `id` and a number, in order.
fn names(h: &Harness<'_, Rig>, id: &str) -> Vec<String> {
    // They are counted from 0 without a gap
    let one = |index: usize| {
        let wanted = format!("{id}{index}");
        let node = h.query_by(|n| n.author_id() == Some(wanted.as_str()))?;
        node.accesskit_node().label()
    };
    (0..).map_while(one).collect()
}

fn click(h: &mut Harness<'_, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    // The press, the answer and what it opened
    for _ in 0..3 {
        h.step();
    }
}

/// The commands since the last question.
fn asked(h: &mut Harness<'_, Rig>) -> Vec<StudioCmd> {
    std::mem::take(&mut h.state_mut().cmds)
}

fn write(h: &mut Harness<'_, Rig>, id: &str, text: &str) {
    click(h, id);
    h.get_by(|n| n.author_id() == Some(id)).type_text(text);
    h.step();
    h.step();
}

/// Home shows the projects in their order; search, period, folders and the recordings narrow them; a card opens its file.
/// Covers: [F-RL-AP-04]
#[test]
fn home_shows_what_is_wanted() {
    let mut h = window(StudioStatus::Home);
    let cards = "s-stu-19-card-";
    assert_eq!(names(&h, cards), ["demo", "Trip", "old demo"]);
    // A folder, the recordings, a search
    click(&mut h, "s-stu-19-folder-1");
    assert_eq!(names(&h, cards), ["Trip"]);
    click(&mut h, "s-stu-19-recordings");
    assert_eq!(names(&h, cards), ["first take", "second take"]);
    click(&mut h, "s-stu-19-projects");
    write(&mut h, "s-stu-19-search", "DEMO");
    assert_eq!(names(&h, cards), ["demo", "old demo"]);
    asked(&mut h);
    click(&mut h, "s-stu-19-card-1");
    assert!(asked(&mut h).contains(&StudioCmd::new("studio.open", json!({ "path": "/old demo" }))));
    // The buttons ask for their commands
    click(&mut h, "s-stu-19-record");
    assert!(asked(&mut h).contains(&StudioCmd::new("studio.hud_open", json!({}))));
    click(&mut h, "s-stu-19-direction");
    let turned = json!({ "sort": Sort::Recent, "descending": false });
    assert!(asked(&mut h).contains(&StudioCmd::new("studio.library_sort", turned)));
}

/// Only what was changed in the chosen period is shown. Covers: [F-RL-AP-04]
#[test]
fn the_period_leaves_older_projects_out() {
    let mut h = window(StudioStatus::Home);
    click(&mut h, "s-stu-19-period");
    h.get_by_label("Last 30 days").click();
    // The list closes first
    for _ in 0..3 {
        h.step();
    }
    assert_eq!(names(&h, "s-stu-19-card-"), ["demo", "Trip"]);
}

/// The still comes first, then the others in turn without the still. Covers: [F-RL-AP-04]
#[test]
fn the_pictures_under_the_pointer_take_turns() {
    let shown = [0.0, 0.5, 0.7, 1.3, 1.9, 2.5].map(|seconds| get_shown(seconds, 4));
    assert_eq!(shown, [0, 0, 1, 2, 3, 1]);
    // One picture has no turn
    assert_eq!(get_shown(9.0, 1), 0);
}

/// The projects opened last are in the project menu and open from there. Covers: [F-RL-AP-03]
#[test]
fn the_menu_has_the_recent_projects() {
    let mut h = window(StudioStatus::Home);
    click(&mut h, "s-stu-file");
    assert_eq!(names(&h, "s-stu-file-recent-"), ["Trip", "demo"]);
    asked(&mut h);
    click(&mut h, "s-stu-file-recent-1");
    let open = StudioCmd::new("studio.open", json!({ "path": "/demo.sxstudio" }));
    // The card that lies under the closed menu asks for its pictures
    assert!(asked(&mut h).contains(&open));
}

/// The clips panel lists recordings by name; a double click and + insert at the playhead, a drag inserts where it is let go, and the ticked ones
/// are removed. Covers: [F-RL-AP-05]
#[test]
fn the_clips_panel_inserts_and_removes() {
    let mut h = window(StudioStatus::Ready);
    click(&mut h, "s-stu-clips");
    assert_eq!(
        asked(&mut h),
        [StudioCmd::new("studio.clips", json!({ "open": true }))]
    );
    h.state_mut().state.library.clips = true;
    h.step();
    assert_eq!(names(&h, "s-stu-20-clip-"), ["first take", "second take"]);
    write(&mut h, "s-stu-20-search", "SECOND");
    assert_eq!(names(&h, "s-stu-20-clip-"), ["second take"]);
    let insert = |at: i64| StudioCmd::new("studio.insert", json!({ "path": "/second take", "at": at }));
    asked(&mut h);
    click(&mut h, "s-stu-20-add-0");
    assert_eq!(asked(&mut h), [insert(2000)]);
    let from = h
        .get_by(|n| n.author_id() == Some("s-stu-20-clip-0"))
        .rect()
        .center();
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.event(egui::Event::PointerMoved(from));
    // The click before is long ago, or this would be a triple click
    for _ in 0..60 {
        h.step();
    }
    // Two clicks, one event in each frame
    for pressed in [true, false, true, false] {
        h.event(button(from, pressed));
        h.step();
    }
    assert_eq!(asked(&mut h), [insert(2000)]);
    let axis = h.get_by(|n| n.author_id() == Some("s-stu-axis")).rect();
    let to = egui::pos2(axis.left() + axis.width() / 2.0, axis.bottom() + 20.0);
    h.event(button(from, true));
    h.step();
    // On the way it is a drag
    for share in [0.3, 0.7, 1.0] {
        h.event(egui::Event::PointerMoved(from + (to - from) * share));
        h.step();
    }
    h.event(button(to, false));
    h.step();
    let dropped = asked(&mut h);
    let at = dropped
        .iter()
        .find(|cmd| cmd.id == "studio.insert")
        .expect("an insertion")
        .params["at"]
        .as_i64()
        .unwrap();
    assert!((4900..=5100).contains(&at), "dropped at {at}");
    // The ticked recording is removed
    click(&mut h, "s-stu-20-tick-0");
    asked(&mut h);
    click(&mut h, "s-stu-20-remove");
    let remove = StudioCmd::new("studio.library_remove", json!({ "videos": ["/second take.mkv"] }));
    assert_eq!(asked(&mut h), [remove]);
}

/// The place of the widget `id`.
fn place(h: &Harness<'_, Rig>, id: &str) -> egui::Rect {
    h.get_by(|n| n.author_id() == Some(id)).rect()
}

/// The cards of Home stand side by side, as many as there is room for. Covers: [F-RL-AP-04]
#[test]
fn the_cards_stand_in_a_row() {
    let h = window(StudioStatus::Home);
    let [first, second, third] = [0, 1, 2].map(|index| place(&h, &format!("s-stu-19-card-{index}")));
    assert_eq!((first.top(), first.top()), (second.top(), third.top()));
    assert!(first.right() < second.left() && second.right() < third.left());
}

/// A menu is as wide as the design's, not as a window, and names the keys the way they are printed. Covers: [F-RL-AP-02]
#[test]
fn the_project_menu_is_a_small_menu() {
    let mut h = window(StudioStatus::Ready);
    click(&mut h, "s-stu-file");
    // An entry fills the menu
    let width = place(&h, "s-stu-file-save").width();
    assert!((200.0..=280.0).contains(&width), "{width}");
    let node = h.get_by(|n| n.author_id() == Some("s-stu-file-save"));
    let keys = node
        .accesskit_node()
        .data()
        .keyboard_shortcut()
        .map(str::to_owned);
    assert!(!keys.unwrap_or_default().contains("CmdOrCtrl"));
}
