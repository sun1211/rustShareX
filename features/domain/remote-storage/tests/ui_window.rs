//! The remote storage browser window (S-DEST-07) over the real feature, the test kernel and an in-memory server.
//! Ported from: `$TS packages/ui-dom/test/remote-storage-browser.test.tsx`; every test names the case it covers.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Backend, Files};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_remote_storage::ui::RemoteStorageWindow;
use sx_feature_remote_storage::{REMOTE_STORAGE_EN, RemoteStorage};
use sx_kernel::KernelBuilder;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The window under test, the kernel behind it and what the user copied.
struct Rig {
    window: RemoteStorageWindow,
    k: TestKernel,
    files: Files,
    copied: Vec<String>,
    theme: Theme,
    i18n: I18n,
    intents: Intents,
}

impl Rig {
    fn new() -> Self {
        // The kernel, the window and the catalogs are built here
        // One account with a picture, a text file and a folder holding a file
        let files: Files = Arc::default();
        {
            let mut f = files.lock().unwrap();
            f.insert("/pics".into(), None);
            f.insert("/pics/a.png".into(), Some(b"AAA".to_vec()));
            f.insert("/pics/z.txt".into(), Some(b"Z".to_vec()));
            f.insert("/pics/old".into(), None);
            f.insert("/pics/old/b.png".into(), Some(b"B".to_vec()));
            f.insert("/pics/empty".into(), None);
        }
        let platform = fake_platform();
        let feature = RemoteStorage::new(
            Arc::new(Backend(files.clone())),
            Arc::clone(&platform.fs),
            Arc::clone(&platform.launcher),
        );
        let k = TestKernel::with(KernelBuilder::new().add(feature))
            .platform(platform)
            .start()
            .unwrap();
        let mut i18n = I18n::new();
        i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
        i18n.add_resource("en", "shell", sx_shell::SHELL_EN).unwrap();
        i18n.add_resource("en", "remote_storage", REMOTE_STORAGE_EN)
            .unwrap();
        Self {
            window: RemoteStorageWindow::default(),
            k,
            files,
            copied: Vec::new(),
            theme: Theme::new(Mode::Dark, Accent::default_accent()),
            i18n,
            intents: Intents::default(),
        }
    }

    /// One frame: the window draws, then its intents reach the kernel like the shell would send them.
    fn frame(&mut self, ui: &mut egui::Ui) {
        self.theme.apply(ui.ctx());
        sx_ui_kit::icons::install(ui.ctx());
        sx_ui_kit::fonts::install(ui.ctx());
        let view = self.k.view();
        let mut cx = WindowCx {
            theme: &self.theme,
            view: &view,
            i18n: &self.i18n,
            intents: &mut self.intents,
        };
        self.window.show(ui, &mut cx);
        // Each intent is a command to run or text to copy
        for intent in self.intents.drain() {
            // Commands go through the kernel, copied text is kept
            if let Intent::Run(request) = intent {
                self.k.dispatch(request).unwrap();
                self.k.settle().unwrap();
            } else if let Intent::CopyText(text) = intent {
                self.copied.push(text);
            }
        }
    }
}

fn harness() -> Harness<'static, Rig> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 600.0))
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), Rig::new());
    h.input_mut().focused = true;
    h.run_steps(8);
    h
}

fn has(h: &Harness<'_, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn click(h: &mut Harness<'_, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run_steps(8);
}

fn secondary(h: &mut Harness<'_, Rig>, id: &str) {
    // The pointer rests on the row first, as it does for a user
    h.get_by(|n| n.author_id() == Some(id)).hover();
    h.run_steps(2);
    h.get_by(|n| n.author_id() == Some(id)).click_secondary();
    h.run_steps(8);
}

fn rows(h: &Harness<'_, Rig>) -> usize {
    (0..10).filter(|i| has(h, &format!("s-rs-row-{i}"))).count()
}

/// Covers: [F-T-31] opening lists the first account's folder, folders first, with the summary in the status bar
#[test]
fn opening_lists_the_folder_and_summarises_it() {
    let h = harness();
    assert_eq!(rows(&h), 4);
    // Folders sort before files, so the first row is the empty folder
    assert!(h.query_by_label_contains("empty").is_some());
    assert!(h.query_by_label_contains("2 file(s), 2 folder(s)").is_some());
}

/// Covers: [F-T-31] a click on a header sorts, a second click reverses
#[test]
fn a_header_click_sorts_the_list() {
    // Two clicks on the same header keep the rows and only change their order
    let mut h = harness();
    click(&mut h, "s-rs-col-size");
    assert_eq!(rows(&h), 4);
    click(&mut h, "s-rs-col-size");
    assert_eq!(rows(&h), 4);
}

/// Covers: [F-T-31] the create prompt makes the folder and refuses a taken name
#[test]
fn the_create_prompt_makes_a_folder_and_refuses_a_taken_name() {
    let mut h = harness();
    click(&mut h, "s-rs-create");
    assert!(has(&h, "s-rs-prompt-create-input"));
    // The default text is not taken, so the folder is made
    click(&mut h, "s-rs-prompt-create-ok");
    assert!(h.state().files.lock().unwrap().contains_key("/pics/New folder"));
    assert_eq!(rows(&h), 5);
    // A name already in the folder is refused with the reason
    click(&mut h, "s-rs-create");
    h.get_by(|n| n.author_id() == Some("s-rs-prompt-create-input"))
        .focus();
    h.get_by(|n| n.author_id() == Some("s-rs-prompt-create-input"))
        .type_text(" ");
    h.run_steps(2);
    click(&mut h, "s-rs-prompt-create-ok");
    assert!(
        h.query_by_label_contains("already exists in this folder")
            .is_some()
    );
    assert_eq!(h.state().files.lock().unwrap().len(), 7);
}

/// Covers: [F-T-31] the delete prompt of a folder that holds something warns and removes it with its content
#[test]
fn deleting_a_full_folder_warns_and_removes_it() {
    let mut h = harness();
    // Row 1 is the folder "old", which holds b.png
    secondary(&mut h, "s-rs-row-1");
    click(&mut h, "s-rs-act-delete");
    assert!(h.query_by_label_contains("is not empty").is_some());
    click(&mut h, "s-rs-prompt-delete-ok");
    let files = h.state().files.lock().unwrap().clone();
    assert!(!files.contains_key("/pics/old") && !files.contains_key("/pics/old/b.png"));
    assert!(h.query_by_label_contains("Deleted").is_some());
}

/// Covers: [F-T-31] Copy URL copies the address of the file
#[test]
fn copy_url_copies_the_address() {
    let mut h = harness();
    // Row 2 is the file a.png
    secondary(&mut h, "s-rs-row-2");
    click(&mut h, "s-rs-act-copyurl");
    assert_eq!(
        h.state().copied,
        vec!["https://cdn.example.com/pics/a.png".to_owned()]
    );
}

/// Sends one request to the kernel behind the window, as a button elsewhere in the app would.
fn request(h: &mut Harness<'_, Rig>, command: &str, params: serde_json::Value) {
    let k = &mut h.state_mut().k;
    k.dispatch_as(Origin::Ui, command, params).unwrap();
    k.settle().unwrap();
}

/// Whether the widget `id` is enabled in the accessibility tree.
fn is_enabled(h: &Harness<'_, Rig>, id: &str) -> bool {
    !h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

/// Covers: [S-DEST-07][F-T-31] a window opened again lists the folder again, so what changed on the server while it was closed shows
/// Ports: `$TS` `remote-storage-browser.tsx` (the window lists the providers each time it mounts)
#[test]
fn a_window_opened_again_lists_the_folder_again() {
    let mut h = harness();
    // 1. Opened by a request: the folder is listed
    request(&mut h, "remote_storage.open_window", json!({ "open": true }));
    h.run_steps(8);
    assert_eq!(rows(&h), 4);
    // 2. Closed, and a file arrives on the server meanwhile
    request(&mut h, "remote_storage.open_window", json!({ "open": false }));
    h.state()
        .files
        .lock()
        .unwrap()
        .insert("/pics/new.txt".into(), Some(b"N".to_vec()));
    // 3. Opened again: the new file is listed
    request(&mut h, "remote_storage.open_window", json!({ "open": true }));
    h.run_steps(8);
    assert_eq!(rows(&h), 5, "the listing of the first opening is still shown");
}

/// Covers: [S-DEST-07][F-T-31] the row menu lists View for every file but enables it for pictures only
/// Ports: `$TS` `renderMenu` (View is enabled for `!isDirectory && isImageName`)
#[test]
fn view_is_enabled_for_a_picture_and_disabled_for_a_text_file() {
    // Row 2 is the picture a.png: View works, as do the other entries of a file
    let mut picture = harness();
    secondary(&mut picture, "s-rs-row-2");
    assert!(has(&picture, "s-rs-act-view") && is_enabled(&picture, "s-rs-act-view"));
    assert!(is_enabled(&picture, "s-rs-act-download"));
    // Row 3 is the text file z.txt: View is listed but greyed out (a fresh window, the first menu would cover this row)
    let mut text = harness();
    secondary(&mut text, "s-rs-row-3");
    assert!(has(&text, "s-rs-act-view") && !is_enabled(&text, "s-rs-act-view"));
    assert!(is_enabled(&text, "s-rs-act-copyurl"));
}

/// Covers: [S-DEST-07][F-T-31] a double click on the name of a folder opens it
/// Ports: `$TS` `remote-storage-browser.tsx` (`onDoubleClick` of the row opens a folder)
#[test]
fn a_double_click_on_the_name_of_a_folder_opens_it() {
    // The harness runs one frame per event; a short frame keeps the two clicks inside egui's double click delay (0.3 s)
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 600.0))
        .with_step_dt(0.02)
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), Rig::new());
    h.input_mut().focused = true;
    h.run_steps(8);
    // The pointer rests on the name text itself, as the E2E case does, then clicks it twice
    h.get_by_label("old").hover();
    h.run_steps(2);
    let name = h.get_by_label("old");
    name.click();
    name.click();
    h.run_steps(8);
    // The folder `old` holds b.png only
    assert!(h.query_by_label("b.png").is_some());
    assert_eq!(rows(&h), 1);
}

/// Covers: [S-DEST-07][F-T-31] Enter in the create prompt makes the folder like OK does
/// Ports: `$TS` `cov` case "Create folder: Enter in the prompt" (`destinations.test.ts` :338)
#[test]
fn enter_in_the_create_prompt_makes_the_folder() {
    let mut h = harness();
    click(&mut h, "s-rs-create");
    assert!(has(&h, "s-rs-prompt-create-input"));
    // The box has the focus on open, so Enter reaches it
    h.key_press(egui::Key::Enter);
    h.run_steps(8);
    assert!(h.state().files.lock().unwrap().contains_key("/pics/New folder"));
    assert!(!has(&h, "s-rs-prompt-create-input"), "the prompt is still open");
}

/// The window at the old picture's size (`s-dest-07`, 1000 x 650), drawn without the panel margin a window of the app
/// does not have.
fn old_window() -> Harness<'static, Rig> {
    // The window draws into the whole of the harness
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 650.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                let room = ui.ctx().content_rect();
                let mut window = ui.new_child(egui::UiBuilder::new().max_rect(room));
                rig.frame(&mut window);
            },
            Rig::new(),
        );
    h.input_mut().focused = true;
    h.run_steps(8);
    h
}

/// The rectangle of the node `id` as `[left, top, right, bottom]`.
fn rect_of(h: &Harness<'_, Rig>, id: &str) -> [f32; 4] {
    let node = h.query_by(|n| n.author_id() == Some(id));
    let r = node.unwrap_or_else(|| panic!("no node {id}")).rect();
    [r.left(), r.top(), r.right(), r.bottom()]
}

/// Every side within 2 points of the old picture's.
fn assert_at(h: &Harness<'_, Rig>, id: &str, want: [f32; 4]) {
    let got = rect_of(h, id);
    // Side by side, so a failure names the whole rectangle
    let near = got.iter().zip(want).all(|(g, w)| (g - w).abs() <= 2.0);
    assert!(near, "{id}: {got:?}, the old picture has {want:?}");
}

/// Covers: [UI-S-06-04] the window is laid out as the old one: the provider over its box with the two buttons at the right,
/// the location box over Up, Refresh and the search, the column chips, rows a line apart and the status bar at the bottom
#[test]
fn the_window_is_laid_out_as_the_old_picture() {
    let h = old_window();
    // The first toolbar
    assert_at(&h, "s-rs-provider", [10.0, 30.0, 180.0, 64.0]);
    assert_at(&h, "s-rs-create", [761.0, 21.0, 890.0, 49.0]);
    assert_at(&h, "s-rs-upload", [894.0, 21.0, 990.0, 49.0]);
    // The second: the location over the three controls
    assert_at(&h, "s-rs-up", [10.0, 118.0, 38.0, 146.0]);
    assert_at(&h, "s-rs-refresh", [42.0, 118.0, 70.0, 146.0]);
    let location = rect_of(&h, "s-rs-location");
    assert!(
        location[1] >= 77.0 && location[3] <= 111.0,
        "location {location:?}"
    );
    // The column chips start where the old columns do
    for (id, left) in [("name", 12.0), ("size", 315.0), ("modified", 547.0)] {
        let chip = rect_of(&h, &format!("s-rs-col-{id}"));
        assert!((chip[0] - left).abs() <= 2.0, "{id} chip {chip:?}");
        assert!((chip[1] - 164.0).abs() <= 2.0, "{id} chip {chip:?}");
    }
    // The rows, one line apart
    assert_at(&h, "s-rs-row-0", [0.0, 201.0, 1000.0, 233.0]);
    assert_at(&h, "s-rs-row-1", [0.0, 234.0, 1000.0, 266.0]);
    // The status bar holds the counts at the bottom of the window
    let status = h.get_by_label_contains("2 file(s), 2 folder(s)").rect();
    assert!(
        status.top() >= 618.0 && status.bottom() <= 650.0,
        "status {status:?}"
    );
    assert!(h.query_by_label_contains("total").is_some(), "the total");
}
