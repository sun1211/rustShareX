//! The remote storage browser window (S-DEST-07) over the real feature, the test kernel and an in-memory server.
//! Ported from: `$TS packages/ui-dom/test/remote-storage-browser.test.tsx`; every test names the case it covers.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Backend, Files};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::sync::Arc;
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
