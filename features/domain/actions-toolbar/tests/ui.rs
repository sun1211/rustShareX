//! One kittest per state of the actions toolbar strip, its editor and the quick task editor (S-SHELL-09, S-SHELL-10,
//! S-SHELL-13). Ported from: `$TS packages/ui-dom/test/actions-toolbar-windows.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::{Arc, Mutex};
use sx_contracts::flags::{AfterCaptureTasks, AfterUploadTasks};
use sx_feature_actions_toolbar::controller::ToolbarState;
use sx_feature_actions_toolbar::ui::editor_model::EditorState;
use sx_feature_actions_toolbar::ui::quick_model::QuickState;
use sx_feature_actions_toolbar::ui::strip_model::StripState;
use sx_feature_actions_toolbar::ui::window::{run_editor_frame, run_quick_frame, run_strip_frame};
use sx_feature_actions_toolbar::{
    HubHost, OptionsPatch, QuickTaskServices, TOOLBAR_EN, ToolbarHub, ToolbarServices,
};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_menu_model::{QuickTask, build_quick_task};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// What the fake outside world holds and was asked.
struct Fake {
    state: Mutex<ToolbarState>,
    calls: Mutex<Vec<String>>,
    tasks: Mutex<Vec<QuickTask>>,
}

impl Fake {
    fn note(&self, call: String) {
        self.calls.lock().unwrap().push(call);
    }
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl ToolbarServices for Fake {
    fn state(&self) -> ToolbarState {
        self.state.lock().unwrap().clone()
    }
    fn set_options(&self, patch: OptionsPatch) {
        self.note(format!("options {patch:?}"));
        let mut s = self.state.lock().unwrap();
        // The saved flag follows the patch
        match patch {
            OptionsPatch::LockPosition(on) => s.lock_position = on,
            OptionsPatch::StayTopMost(on) => s.stay_top_most = on,
            OptionsPatch::RunAtStartup(on) => s.run_at_startup = on,
        }
    }
    fn set_list(&self, list: Vec<String>) {
        self.note(format!("list {}", list.join(",")));
        self.state.lock().unwrap().list = list;
    }
    fn run_job(&self, job: &str) {
        self.note(format!("run {job}"));
    }
    fn drop_files(&self, files: Vec<String>) {
        self.note(format!("drop {}", files.join(",")));
    }
    fn saved_position(&self) -> Option<(f64, f64)> {
        None
    }
    fn save_position(&self, _x: f64, _y: f64) {}
    fn is_on_screen(&self, _x: f64, _y: f64) -> bool {
        true
    }
}

impl QuickTaskServices for Fake {
    fn list(&self) -> Vec<QuickTask> {
        self.tasks.lock().unwrap().clone()
    }
    fn save(&self, list: Vec<QuickTask>) {
        self.note(format!("save {}", list.len()));
        *self.tasks.lock().unwrap() = list;
    }
    fn reset(&self) -> Vec<QuickTask> {
        // The nine defaults come back after a reset
        self.note("reset".into());
        let defaults: Vec<QuickTask> = (0..9)
            .map(|_| {
                build_quick_task(
                    "",
                    AfterCaptureTasks::SAVE_IMAGE_TO_FILE,
                    AfterUploadTasks::empty(),
                )
            })
            .collect();
        *self.tasks.lock().unwrap() = defaults.clone();
        defaults
    }
}

/// A hub over a fake with the list of two jobs around a separator and three preset quick tasks.
fn make() -> (Arc<ToolbarHub>, Arc<Fake>) {
    let fake = Arc::new(Fake {
        state: Mutex::new(ToolbarState {
            list: vec!["RectangleRegion".into(), "None".into(), "FileUpload".into()],
            lock_position: false,
            stay_top_most: true,
            run_at_startup: false,
        }),
        calls: Mutex::new(Vec::new()),
        tasks: Mutex::new(vec![
            build_quick_task(
                "Mine",
                AfterCaptureTasks::SAVE_IMAGE_TO_FILE,
                AfterUploadTasks::COPY_URL_TO_CLIPBOARD,
            ),
            build_quick_task("", AfterCaptureTasks::empty(), AfterUploadTasks::empty()),
            build_quick_task(
                "",
                AfterCaptureTasks::COPY_IMAGE_TO_CLIPBOARD,
                AfterUploadTasks::empty(),
            ),
        ]),
    });
    (ToolbarHub::new(fake.clone(), fake.clone()), fake)
}

fn i18n() -> I18n {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "toolbar", TOOLBAR_EN).unwrap();
    i18n
}

fn theme(ui: &egui::Ui) -> Theme {
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    theme.apply(ui.ctx());
    sx_ui_kit::icons::install(ui.ctx());
    theme
}

fn has<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn label<S>(h: &Harness<'_, S>, id: &str) -> String {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .label()
        .unwrap_or_default()
}

fn disabled<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

fn click<S>(h: &mut Harness<'_, S>, id: &str) {
    let node = h.query_by(|n| n.author_id() == Some(id));
    assert!(node.is_some(), "no node {id}");
    node.unwrap().click();
    h.run();
}

/// Scrolls the node `id` into view the way a screen reader does (the AccessKit scroll-into-view action: every scroll area
/// around the node moves until it shows), then checks that its centre lies inside the window, where a click can reach it.
fn scroll_into_view<S>(h: &mut Harness<'_, S>, id: &str) {
    let node = h.query_by(|n| n.author_id() == Some(id));
    assert!(node.is_some(), "no node {id}");
    node.unwrap().scroll_to_me();
    h.run();
    // A row that is still outside the window would swallow the click: fail here with the position instead
    let centre = h.get_by(|n| n.author_id() == Some(id)).rect().center();
    assert!(
        h.ctx.content_rect().contains(centre),
        "{id} is still outside the window, centre at {centre:?}"
    );
}

fn strip(hub: &Arc<ToolbarHub>) -> Harness<'static, StripState> {
    // The strip in a viewport tall enough for its menu
    let mut h = Harness::builder().with_size(vec2(480.0, 300.0)).build_ui_state(
        |ui, s: &mut StripState| {
            let theme = theme(ui);
            run_strip_frame(ui, s, &theme, &i18n());
        },
        StripState::new(Arc::clone(hub)),
    );
    h.input_mut().focused = true;
    h.step();
    h
}

fn editor(hub: &Arc<ToolbarHub>) -> Harness<'static, EditorState> {
    // The editor harness
    let mut h = Harness::builder().with_size(vec2(520.0, 420.0)).build_ui_state(
        |ui, s: &mut EditorState| {
            let theme = theme(ui);
            run_editor_frame(ui, s, &theme, &i18n());
        },
        EditorState::new(Arc::clone(hub)),
    );
    h.input_mut().focused = true;
    h.step();
    h
}

fn quick(hub: &Arc<ToolbarHub>) -> Harness<'static, (QuickState, bool)> {
    let mut h = Harness::builder().with_size(vec2(700.0, 800.0)).build_ui_state(
        |ui, s: &mut (QuickState, bool)| {
            let theme = theme(ui);
            // A close is remembered for the test
            s.1 |= run_quick_frame(ui, &mut s.0, &theme, &i18n());
        },
        (QuickState::new(Arc::clone(hub)), false),
    );
    h.input_mut().focused = true;
    h.step();
    h
}

/// Covers: [FS-19-05] shows the handle, one button per job and a separator for None; a click runs the job
#[test]
fn the_strip_shows_the_handle_the_jobs_and_a_separator_and_a_click_runs_the_job() {
    let (hub, fake) = make();
    let mut h = strip(&hub);
    // The handle's tooltip, a titled button per job and one separator
    assert_eq!(label(&h, "s-at-handle"), "Drag to move; right-click for menu");
    assert_eq!(label(&h, "s-at-job-RectangleRegion"), "Rectangle region");
    assert!(has(&h, "s-at-separator-1"));
    click(&mut h, "s-at-job-FileUpload");
    assert_eq!(fake.calls(), vec!["run FileUpload".to_owned()]);
}

/// The rectangle of the node with author id `id`, measured from the corner of the window (the harness insets the ui by 8).
fn rect_of<S>(h: &Harness<'_, S>, id: &str) -> egui::Rect {
    h.get_by(|n| n.author_id() == Some(id))
        .rect()
        .translate(vec2(-8.0, -8.0))
}

/// Covers: [UI-S-03-07][S-SHELL-09] the strip of the old picture `s-shell-09` (205 x 54 for a region, a screen and a separator): the pill is
/// 4 px inside the window with 1 px of border and 4 px of padding, so the handle (91 x 36) starts at (9, 9); then its divider cell (9 wide),
/// and 36 px buttons, each 2 px after the part before; the window the controller asks for is 205 wide, 2 px less than the pill needs (the old
/// window cuts the pill's right border the same way).
#[test]
fn the_strip_is_a_pill_inside_the_window_and_the_window_is_as_wide_as_the_pill() {
    let (hub, _fake) = make();
    let mut h = Harness::builder()
        .with_size(vec2(205.0 + 16.0, 54.0 + 16.0))
        .build_ui_state(
            |ui, s: &mut StripState| {
                let theme = theme(ui);
                run_strip_frame(ui, s, &theme, &i18n());
            },
            StripState::new(Arc::clone(&hub)),
        );
    h.run();
    // 1. The handle: 91 x 36 at (9, 9); its divider cell follows 2 px later
    let handle = rect_of(&h, "s-at-handle");
    let rule = rect_of(&h, "s-at-handle-rule");
    assert_eq!(
        (handle.min.x, handle.min.y, handle.width(), handle.height()),
        (9.0, 9.0, 91.0, 36.0),
        "{handle:?}"
    );
    assert_eq!((rule.min.x, rule.width()), (handle.max.x + 2.0, 9.0), "{rule:?}");
    // 2. The first job: a 36 px square 2 px after the divider cell; the separator is a 9 px cell, the next job 36 px
    let first = rect_of(&h, "s-at-job-RectangleRegion");
    let separator = rect_of(&h, "s-at-separator-1");
    let last = rect_of(&h, "s-at-job-FileUpload");
    assert_eq!(
        (first.min.x, first.width(), first.height()),
        (rule.max.x + 2.0, 36.0, 36.0),
        "{first:?}"
    );
    assert_eq!(
        (separator.min.x, separator.width()),
        (first.max.x + 2.0, 9.0),
        "{separator:?}"
    );
    assert_eq!(
        (last.min.x, last.width()),
        (separator.max.x + 2.0, 36.0),
        "{last:?}"
    );
    // 3. The pill ends 4 px of padding, 1 px of border and 4 px of window after the last button: 207; the window is 205
    assert_eq!(f64::from(last.max.x) + 9.0, 207.0);
    assert_eq!(
        sx_feature_actions_toolbar::controller::toolbar_width(&hub.strip_state().list),
        205.0
    );
}

/// Covers: [FS-19-05] the handle's menu has Close, the three flags and Edit; a change event redraws the strip
#[test]
fn the_handle_menu_reaches_the_host_and_a_pushed_state_redraws_the_strip() {
    let (hub, fake) = make();
    let mut controller = HubHost::controller(Arc::clone(&hub));
    controller.open();
    let mut h = strip(&hub);
    h.get_by(|n| n.author_id() == Some("s-at-handle"))
        .click_secondary();
    h.run();
    // Stay on top is on, the other flags off
    assert_eq!(
        h.get_by(|n| n.author_id() == Some("s-at-topmost"))
            .accesskit_node()
            .toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    click(&mut h, "s-at-lock");
    h.get_by(|n| n.author_id() == Some("s-at-handle"))
        .click_secondary();
    h.run();
    click(&mut h, "s-at-startup");
    h.get_by(|n| n.author_id() == Some("s-at-handle"))
        .click_secondary();
    h.run();
    click(&mut h, "s-at-edit");
    // Each entry reached the host as a single-field patch, and Edit opened the editor
    assert_eq!(
        fake.calls(),
        vec![
            "options LockPosition(true)".to_owned(),
            "options RunAtStartup(true)".to_owned()
        ]
    );
    assert!(hub.editor_open());
    h.get_by(|n| n.author_id() == Some("s-at-handle"))
        .click_secondary();
    h.run();
    click(&mut h, "s-at-close");
    assert!(!hub.strip_open());
    // A pushed list replaces the strip
    controller.open();
    fake.state.lock().unwrap().list = vec!["ScreenRecorder".into()];
    controller.refresh();
    h.run();
    assert!(!has(&h, "s-at-job-RectangleRegion"));
    assert!(has(&h, "s-at-job-ScreenRecorder"));
}

/// Covers: [FS-19-05] dropping files shows 'Drop to upload' and uploads them
#[test]
fn dropping_files_shows_the_hint_and_uploads_them() {
    let (hub, fake) = make();
    let mut h = strip(&hub);
    h.state_mut().hover(true);
    h.run();
    // The hint shows while dragging over
    assert_eq!(label(&h, "s-at-drop"), "Drop to upload");
    h.state_mut().drop_files(vec!["/a.png".into(), "/b.png".into()]);
    h.run();
    assert_eq!(fake.calls(), vec!["drop /a.png,/b.png".to_owned()]);
    assert!(!has(&h, "s-at-drop"));
}

/// Covers: [UI-S-03-07][S-SHELL-10] the editor of the old picture `s-shell-10` (620 x 570): a 49 px toolbar band (the 28 px Add and Remove buttons
/// 10 px from the left edge and 4 px apart, then two 36 px arrow buttons), 16 px of padding, and a list card (588 wide, from y = 65 to the bottom
/// padding) whose 34 px rows touch its border; a separator is a row of its own.
#[test]
fn the_editor_is_a_toolbar_band_over_a_list_card_with_flush_rows() {
    let (hub, _fake) = make();
    let mut h = Harness::builder()
        .with_size(vec2(620.0 + 16.0, 570.0 + 16.0))
        .build_ui_state(
            |ui, s: &mut EditorState| {
                let theme = theme(ui);
                run_editor_frame(ui, s, &theme, &i18n());
            },
            EditorState::new(Arc::clone(&hub)),
        );
    h.run();
    // 1. The buttons: Add and Remove are 28 px high at y = 10, 10 px from the left and 4 px apart; the arrows are 36 px squares after them
    let add = rect_of(&h, "s-te-add");
    let remove = rect_of(&h, "s-te-remove");
    let up = rect_of(&h, "s-te-up");
    let down = rect_of(&h, "s-te-down");
    assert_eq!(
        (add.min.x, add.min.y, add.height()),
        (10.0, 10.0, 28.0),
        "{add:?}"
    );
    assert_eq!(
        (remove.min.x, remove.min.y, remove.height()),
        (add.max.x + 4.0, 10.0, 28.0),
        "{remove:?}"
    );
    assert_eq!(
        (up.min.x, up.min.y, up.width(), up.height()),
        (remove.max.x + 4.0, 6.0, 36.0, 36.0),
        "{up:?}"
    );
    assert_eq!((down.min.x, down.width()), (up.max.x + 4.0, 36.0), "{down:?}");
    // 2. The rows: 34 px high, as wide as the card inside its border, one under the other from y = 66, the card 16 px from the window's sides
    let rows: Vec<egui::Rect> = (0..3).map(|i| rect_of(&h, &format!("s-te-row-{i}"))).collect();
    // Every row has the same x, width and height, and is a row lower than the one before
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(
            (row.min.x, row.width(), row.height()),
            (17.0, 586.0, 34.0),
            "row {i}: {row:?}"
        );
        assert_eq!(row.min.y, 66.0 + 34.0 * i as f32, "row {i}: {row:?}");
    }
    // 3. The card: its border at x = 16 and y = 65 and its bottom 16 px above the window's edge, so it reaches y = 554
    let card = rect_of(&h, "s-te-list");
    assert_eq!(
        (card.min.x, card.min.y, card.max.x, card.max.y),
        (16.0, 65.0, 604.0, 554.0),
        "{card:?}"
    );
}

/// Covers: [FS-19-05] adds from the menu after the selection, moves, removes, and Delete removes; every edit is saved
#[test]
fn the_editor_adds_moves_and_removes_and_saves_every_edit() {
    // Edits go through the harness one click at a time
    // Each edit reaches the services
    let (hub, fake) = make();
    let mut h = editor(&hub);
    // The separator row says so, and Remove needs a selection
    assert!(label(&h, "s-te-row-1").contains("Separator"));
    assert!(disabled(&h, "s-te-remove"));
    click(&mut h, "s-te-row-0");
    click(&mut h, "s-te-add");
    assert_eq!(label(&h, "s-te-choice-None"), "Separator");
    // The Add menu is capped to the room below the buttons and scrolls: Print screen lies further down, so scroll to it first
    scroll_into_view(&mut h, "s-te-choice-PrintScreen");
    click(&mut h, "s-te-choice-PrintScreen");
    assert_eq!(
        fake.calls().last().unwrap(),
        "list RectangleRegion,PrintScreen,None,FileUpload"
    );
    assert!(label(&h, "s-te-row-1").contains("Print screen"));
    click(&mut h, "s-te-down");
    assert_eq!(
        fake.calls().last().unwrap(),
        "list RectangleRegion,None,PrintScreen,FileUpload"
    );
    click(&mut h, "s-te-up");
    click(&mut h, "s-te-remove");
    assert_eq!(
        fake.calls().last().unwrap(),
        "list RectangleRegion,None,FileUpload"
    );
    click(&mut h, "s-te-row-1");
    h.key_press(egui::Key::Delete);
    h.run();
    assert_eq!(fake.calls().last().unwrap(), "list RectangleRegion,FileUpload");
}

/// Covers: [FS-19-05] Up is disabled on the first row and Down on the last
#[test]
fn the_editor_locks_moves_at_the_ends() {
    let (hub, _fake) = make();
    let mut h = editor(&hub);
    click(&mut h, "s-te-row-0");
    // The first row cannot go up
    assert!(disabled(&h, "s-te-up"));
    assert!(!disabled(&h, "s-te-down"));
    click(&mut h, "s-te-row-2");
    // The last row cannot go down
    assert!(!disabled(&h, "s-te-up"));
    assert!(disabled(&h, "s-te-down"));
}

/// Covers: [F-PIPE-01] lists the tasks with their summaries and the separator hint
#[test]
fn the_quick_editor_lists_the_tasks_with_their_summaries() {
    let (hub, _fake) = make();
    let h = quick(&hub);
    // Title line and summary line of each row
    assert_eq!(
        label(&h, "s-qt-row-0"),
        "Mine\nSave image to file • After upload: Copy URL to clipboard"
    );
    assert_eq!(label(&h, "s-qt-row-1"), "Separator\nSeparator");
    assert_eq!(
        label(&h, "s-qt-hint"),
        "A task with no after-capture actions appears as a separator in the Quick Task menu."
    );
    assert!(disabled(&h, "s-qt-edit"));
}

/// Covers: [UI-S-03-09][S-SHELL-13] the quick task editor of the old picture `s-shell-13` (1000 x 700): a 49 px toolbar band (28 px Add, Edit and Remove
/// 10 px from the left edge and 4 px apart, 36 px arrows after them, Reset 10 px from the right edge), a list card from (16, 65) whose 49 px
/// two-line rows touch its border and follow each other without a gap, a hint 8 px under the card, and a 59 px footer band with Close 16 px
/// from the right edge.
#[test]
fn the_quick_editor_is_a_toolbar_band_over_a_card_of_two_line_rows_a_hint_and_a_footer() {
    let (hub, _fake) = make();
    let mut h = Harness::builder()
        .with_size(vec2(1000.0 + 16.0, 700.0 + 16.0))
        .build_ui_state(
            |ui, s: &mut QuickState| {
                let theme = theme(ui);
                run_quick_frame(ui, s, &theme, &i18n());
            },
            QuickState::new(Arc::clone(&hub)),
        );
    h.run();
    // 1. The band's buttons: three 28 px buttons at y = 10 from x = 10, 4 px apart; two 36 px arrows; Reset at the right end
    let (add, edit, remove) = (
        rect_of(&h, "s-qt-add"),
        rect_of(&h, "s-qt-edit"),
        rect_of(&h, "s-qt-remove"),
    );
    let (up, down, reset) = (
        rect_of(&h, "s-qt-up"),
        rect_of(&h, "s-qt-down"),
        rect_of(&h, "s-qt-reset"),
    );
    assert_eq!(
        (add.min.x, add.min.y, add.height()),
        (10.0, 10.0, 28.0),
        "{add:?}"
    );
    assert_eq!((edit.min.x, edit.min.y), (add.max.x + 4.0, 10.0), "{edit:?}");
    assert_eq!(
        (remove.min.x, remove.min.y),
        (edit.max.x + 4.0, 10.0),
        "{remove:?}"
    );
    assert_eq!(
        (up.min.x, up.min.y, up.width(), up.height()),
        (remove.max.x + 4.0, 6.0, 36.0, 36.0),
        "{up:?}"
    );
    assert_eq!((down.min.x, down.width()), (up.max.x + 4.0, 36.0), "{down:?}");
    assert_eq!(
        (reset.max.x, reset.min.y, reset.height()),
        (990.0, 10.0, 28.0),
        "{reset:?}"
    );
    // 2. The rows: 49 px high, as wide as the card inside its border, one under the other from y = 66 (the old rows are 49 px apart)
    let rows: Vec<egui::Rect> = (0..3).map(|i| rect_of(&h, &format!("s-qt-row-{i}"))).collect();
    // Every row has the same x, width and height, and is a row lower than the one before
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(
            (row.min.x, row.width(), row.height()),
            (17.0, 966.0, 49.0),
            "row {i}: {row:?}"
        );
        assert_eq!(row.min.y, 66.0 + 49.0 * i as f32, "row {i}: {row:?}");
    }
    // 3. The card: its border at x = 16 and y = 65, 16 px from the window's side, ending 24 px above the footer's line (hint 16 px + gap 8 px)
    let card = rect_of(&h, "s-qt-list");
    assert_eq!(
        (card.min.x, card.min.y, card.max.x, card.max.y),
        (16.0, 65.0, 984.0, 601.0),
        "{card:?}"
    );
    // 4. The hint: 8 px under the card, 16 px high, at the card's left edge
    let hint = rect_of(&h, "s-qt-hint");
    assert_eq!(
        (hint.min.x, hint.min.y, hint.height()),
        (16.0, 609.0, 16.0),
        "{hint:?}"
    );
    // 5. The footer: Close is a 34 px button 16 px from the right edge and 12 px under the footer's line (y = 641)
    let close = rect_of(&h, "s-qt-close");
    assert_eq!(
        (close.max.x, close.min.y, close.height()),
        (984.0, 654.0, 34.0),
        "{close:?}"
    );
}

/// Covers: [F-PIPE-01] Add opens the editor overlay, Save appends the new task; Edit changes one; Cancel drops the draft
#[test]
fn the_quick_editor_adds_edits_and_cancels() {
    let (hub, fake) = make();
    let mut h = quick(&hub);
    click(&mut h, "s-qt-add");
    // The overlay's texts and choices
    assert_eq!(label(&h, "s-qt-dialog"), "Add quick task");
    // The subtitle is part of the card's head (`HeadContent`), so it is found by its text, not by an id
    assert!(
        h.query_by_label("Choose the actions that this Quick Task menu item should run.")
            .is_some()
    );
    assert_eq!(
        label(&h, "s-qt-name-hint"),
        "Leave empty to generate the menu text from the selected actions."
    );
    assert!(!has(&h, "s-qt-capture-ShowQuickTaskMenu"));
    assert!(!has(&h, "s-qt-capture-ShowAfterCaptureWindow"));
    h.get_by(|n| n.author_id() == Some("s-qt-name")).focus();
    h.run_steps(3);
    h.get_by(|n| n.author_id() == Some("s-qt-name")).type_text("New");
    h.run_steps(3);
    click(&mut h, "s-qt-capture-SaveImageToFile");
    click(&mut h, "s-qt-upload-OpenURL");
    click(&mut h, "s-qt-save");
    assert_eq!(fake.calls().last().unwrap(), "save 4");
    assert_eq!(
        label(&h, "s-qt-row-3"),
        "New\nSave image to file • After upload: Open URL"
    );
    click(&mut h, "s-qt-row-0");
    click(&mut h, "s-qt-edit");
    // The edit prefills the task and Cancel drops the draft
    assert_eq!(label(&h, "s-qt-dialog"), "Edit quick task");
    click(&mut h, "s-qt-cancel");
    assert!(!has(&h, "s-qt-dialog"));
    assert_eq!(fake.calls().len(), 1);
}

/// Covers: [F-PIPE-01] Move, Remove and Reset (after a confirmation) are saved
#[test]
fn the_quick_editor_moves_removes_and_resets_after_a_confirmation() {
    let (hub, fake) = make();
    let mut h = quick(&hub);
    click(&mut h, "s-qt-row-2");
    click(&mut h, "s-qt-up");
    assert!(label(&h, "s-qt-row-1").contains("Copy image to clipboard"));
    click(&mut h, "s-qt-remove");
    assert_eq!(fake.calls().last().unwrap(), "save 2");
    click(&mut h, "s-qt-reset");
    assert!(has(&h, "s-qt-confirm"));
    click(&mut h, "s-qt-confirm-cancel");
    // Declining keeps the tasks
    assert!(!has(&h, "s-qt-confirm"));
    assert!(!fake.calls().contains(&"reset".to_owned()));
    click(&mut h, "s-qt-reset");
    click(&mut h, "s-qt-confirm-reset");
    // Confirming restores the nine defaults
    assert!(fake.calls().contains(&"reset".to_owned()));
    assert!(has(&h, "s-qt-row-8"));
}

/// Covers: [F-PIPE-01] Close reports the close
#[test]
fn the_quick_editor_close_button_closes() {
    let (hub, _fake) = make();
    let mut h = quick(&hub);
    click(&mut h, "s-qt-close");
    assert!(h.state().1);
}
