//! The drag-and-drop upload window sizes and places itself by the `Drop*` settings (FR-52, v4/03 A-7).
//!
//! Spec (`$TS` = commit `6f1119d1`): `drop-window.ts` opens the window with `dropWindowBounds(workArea, settings)` (a square
//! of `DropSize`, `DropOffset` from the edge the alignment names, inside the work area of the primary display) and
//! `drop-window.tsx` takes its opacity from `DropOpacity` / `DropHoverOpacity`. The bounds numbers come from
//! `drop-window.test.ts`. The work area of these tests is 1000x775 points starting 25 points down (a menu bar).
//! Covers: [F-UI-16] [S-SHELL-11] [FS-19-06]
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use serde_json::json;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_tasks::drop_window::{DropRect, DropWindowSettings, drop_opacity_bytes};
use sx_feature_tasks::ui::upload_shell::DropWindow;
use sx_feature_tasks::{TASKS_EN, Tasks};
use sx_kernel::KernelBuilder;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::fake::FakeClock;
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The kernel, the window under test and what it needs to draw.
struct Rig {
    k: TestKernel,
    window: DropWindow,
    theme: Theme,
    i18n: I18n,
    intents: Intents,
    /// The shell has opened the OS window: before that the harness's own start-up frames draw nothing.
    open: bool,
    /// What the window asked the app to do, in order.
    asked: Vec<Intent>,
}

/// The work area of the primary display.
fn area() -> Option<DropRect> {
    Some(DropRect {
        x: 0.0,
        y: 25.0,
        width: 1000.0,
        height: 775.0,
    })
}

impl Rig {
    fn new(window: DropWindow) -> Self {
        let p = fake_platform();
        let tasks = Tasks::new(&p, Arc::new(FakeClock::new(0, 0)));
        let k = TestKernel::with(KernelBuilder::new().add(tasks))
            .platform(p)
            .start()
            .unwrap();
        Self::over(k, window)
    }

    /// A window over an existing kernel.
    fn over(k: TestKernel, window: DropWindow) -> Self {
        let mut i18n = I18n::new();
        // The window's strings
        for (feature, ftl) in [("kernel", KERNEL_EN), ("tasks", TASKS_EN)] {
            i18n.add_resource("en", feature, ftl).unwrap();
        }
        Self {
            k,
            window,
            theme: Theme::new(Mode::Dark, Accent::default_accent()),
            i18n,
            intents: Intents::default(),
            open: false,
            asked: Vec::new(),
        }
    }

    /// One frame of the window over the kernel's current state.
    fn frame(&mut self, ui: &mut egui::Ui) {
        // The harness runs a few frames when it is built, before the test looks; the window is not open yet then
        if !self.open {
            return;
        }
        // The window over a fresh view of the state
        let view = self.k.view();
        let mut cx = WindowCx {
            theme: &self.theme,
            view: &view,
            i18n: &self.i18n,
            intents: &mut self.intents,
        };
        self.window.show(ui, &mut cx);
        // What the window asked for is kept for the test to read
        let asked = self.intents.drain();
        self.asked.extend(asked);
    }
}

fn harness_of(rig: Rig) -> Harness<'static, Rig> {
    Harness::builder()
        .with_size(egui::vec2(256.0, 256.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                // The card draws a kit glyph and a kit weight, which the shell installs before any window draws
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                rig.frame(ui);
            },
            rig,
        )
}

/// The settings the Drag and drop upload page would have saved.
fn configure(h: &mut Harness<'_, Rig>, size: f64, offset: f64, alignment: &str) {
    let settings = DropWindowSettings {
        size,
        offset,
        alignment: alignment.into(),
        ..DropWindowSettings::default()
    };
    h.state_mut()
        .k
        .dispatch_as(Origin::Ui, "tasks.configure", json!({ "dropWindow": settings }))
        .unwrap();
}

/// The shell opens the OS window; its first frame is the next step.
fn open(h: &mut Harness<'_, Rig>) {
    h.state_mut().open = true;
    h.step();
}

/// What the last frame asked the OS for: (size, position).
fn asked(h: &Harness<'_, Rig>) -> (Vec<egui::Vec2>, Vec<egui::Pos2>) {
    let (mut sizes, mut moves) = (Vec::new(), Vec::new());
    // A frame with no output for the window asked for nothing
    if let Some(root) = h.output().viewport_output.get(&egui::ViewportId::ROOT) {
        // Only the size and the position matter here
        for command in &root.commands {
            // Each command is one of the two or skipped
            if let egui::ViewportCommand::InnerSize(size) = command {
                sizes.push(*size);
            } else if let egui::ViewportCommand::OuterPosition(at) = command {
                moves.push(*at);
            }
        }
    }
    (sizes, moves)
}

/// Spec: a 400 square, 12 away from the top-left corner of the work area, is asked for as that size and place.
#[test]
fn the_window_asks_for_the_size_and_place_its_settings_name() {
    let mut h = harness_of(Rig::new(DropWindow::with_work_area(Arc::new(area))));
    configure(&mut h, 400.0, 12.0, "TopLeft");
    open(&mut h);
    // 25 (menu bar) + 12 (offset) = 37
    assert_eq!(
        asked(&h),
        (vec![egui::vec2(400.0, 400.0)], vec![egui::pos2(12.0, 37.0)])
    );
}

/// Spec: the default alignment (bottom right, 150, 5 away) is the corner of the work area.
#[test]
fn the_default_settings_put_a_150_square_in_the_bottom_right_corner() {
    let mut h = harness_of(Rig::new(DropWindow::with_work_area(Arc::new(area))));
    open(&mut h);
    // 1000 - 150 - 5 = 845 and 25 + 775 - 150 - 5 = 645 (the numbers of the `$TS` case)
    assert_eq!(
        asked(&h),
        (vec![egui::vec2(150.0, 150.0)], vec![egui::pos2(845.0, 645.0)])
    );
}

/// Spec: the window is placed once, so a window the user dragged stays; a changed setting places it again.
#[test]
fn the_window_is_placed_once_and_again_when_a_setting_changes() {
    let mut h = harness_of(Rig::new(DropWindow::with_work_area(Arc::new(area))));
    open(&mut h);
    // The same settings on the next frames: nothing is sent
    h.step();
    assert_eq!(asked(&h), (vec![], vec![]));
    h.step();
    assert_eq!(asked(&h), (vec![], vec![]));
    // An edit of the alignment moves the window
    configure(&mut h, 150.0, 5.0, "TopCenter");
    h.step();
    assert_eq!(
        asked(&h),
        (vec![egui::vec2(150.0, 150.0)], vec![egui::pos2(425.0, 30.0)])
    );
}

/// Spec: a window that was closed and opened again is a new OS window at the OS position, so it is placed again.
#[test]
fn a_window_opened_again_is_placed_again() {
    let mut h = harness_of(Rig::new(DropWindow::with_work_area(Arc::new(area))));
    open(&mut h);
    h.step();
    // The same content in a new OS window: the shell keeps the content and creates the window again
    let Rig { k, window, .. } = std::mem::replace(h.state_mut(), Rig::new(DropWindow::default()));
    let mut again = harness_of(Rig::over(k, window));
    open(&mut again);
    assert_eq!(
        asked(&again),
        (vec![egui::vec2(150.0, 150.0)], vec![egui::pos2(845.0, 645.0)])
    );
}

/// Failure path: no known display leaves the window where the shell opened it.
#[test]
fn without_a_work_area_the_window_stays_where_the_shell_put_it() {
    let mut h = harness_of(Rig::new(DropWindow::with_work_area(Arc::new(|| None))));
    open(&mut h);
    assert_eq!(asked(&h), (vec![], vec![]));
    // A window built without a source behaves the same
    let mut plain = harness_of(Rig::new(DropWindow::default()));
    open(&mut plain);
    assert_eq!(asked(&plain), (vec![], vec![]));
}

/// Spec: opacity maps 0-255 to bytes the window draws with; values beyond the ends are clamped.
#[test]
fn the_opacity_bytes_follow_the_settings_and_are_clamped() {
    let settings = |opacity, hover_opacity| DropWindowSettings {
        opacity,
        hover_opacity,
        ..DropWindowSettings::default()
    };
    assert_eq!(drop_opacity_bytes(&DropWindowSettings::default()), (100, 255));
    assert_eq!(drop_opacity_bytes(&settings(30.0, 200.0)), (30, 200));
    // Boundary: beyond the ends
    assert_eq!(drop_opacity_bytes(&settings(-5.0, 300.0)), (0, 255));
}

/// A file the OS drops on the window, known by its path only (the window reads the path).
#[derive(Debug)]
struct Dropped(std::path::PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        // The window never asks for the bytes
        Ok(Vec::new())
    }
}

/// The commands the window asked for (`Intent::Run`), as (id, params).
fn runs(h: &Harness<'_, Rig>) -> Vec<(String, serde_json::Value)> {
    h.state()
        .asked
        .iter()
        .filter_map(|intent| {
            // Only commands matter here
            if let Intent::Run(request) = intent {
                Some((request.id.clone(), request.params.clone()))
            } else {
                None
            }
        })
        .collect()
}

/// Spec: the window is open exactly while the tasks state asks for it (the job sets it, Esc clears it).
#[test]
fn the_window_is_open_while_the_state_asks_for_it() {
    let mut h = harness_of(Rig::new(DropWindow::default()));
    let wants = |h: &Harness<'_, Rig>| h.state().window.wants_open(&h.state().k.view());
    // Nothing asked for it yet
    assert_eq!(wants(&h), Some(false));
    // The job asks for it, then Esc takes the ask back
    h.state_mut()
        .k
        .dispatch_as(Origin::Ui, "tasks.show_drop_window", json!({}))
        .unwrap();
    assert_eq!(wants(&h), Some(true));
    h.state_mut()
        .k
        .dispatch_as(Origin::Ui, "tasks.show_drop_window", json!({ "open": false }))
        .unwrap();
    assert_eq!(wants(&h), Some(false));
}

/// Spec (`drop-window.tsx` `closeOnEscape`): Esc takes the ask for the window back, so the shell closes it and does not
/// open it again.
#[test]
fn escape_asks_for_the_window_to_close() {
    let mut h = harness_of(Rig::new(DropWindow::default()));
    open(&mut h);
    // Esc on the open window, then one frame to let it answer
    h.key_press(egui::Key::Escape);
    h.step();
    assert_eq!(
        runs(&h),
        vec![("tasks.show_drop_window".to_owned(), json!({ "open": false }))]
    );
}

/// Spec (`upload-tasks-service.ts` `drop`): a dropped file starts a file upload, not another run of the drop job (which
/// would only open the window again). Boundary: two files are two uploads.
#[test]
fn a_dropped_file_uploads_through_the_file_job() {
    let mut h = harness_of(Rig::new(DropWindow::default()));
    open(&mut h);
    // Two files land on the window
    for path in ["/in/a.png", "/in/b.txt"] {
        h.input_mut().dropped_files.push(Arc::new(Dropped(path.into())));
    }
    h.step();
    assert_eq!(
        runs(&h),
        vec![
            (
                "jobs.run".to_owned(),
                json!({ "job": "FileUpload", "file": "/in/a.png" })
            ),
            (
                "jobs.run".to_owned(),
                json!({ "job": "FileUpload", "file": "/in/b.txt" })
            ),
        ]
    );
}
