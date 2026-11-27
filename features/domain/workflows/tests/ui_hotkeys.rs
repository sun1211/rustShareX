//! The hotkey settings window (S-SET-03), ported from `$TS packages/ui-dom/test/hotkey-settings.test.tsx`. Every test
//! names the `$TS` case it ports.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_config::workflows::hotkey::{Binding, create_workflow};
use sx_contracts::shared::hotkey_status::HotkeyOutcome;
use sx_feature_workflows::WORKFLOWS_EN;
use sx_feature_workflows::ui::hotkey_render::{HotkeyDraw, show_hotkeys};
use sx_feature_workflows::ui::hotkey_rows::{HotkeyRow, RowStatus, build_hotkey_rows, hotkey_label};
use sx_feature_workflows::ui::hotkey_state::{HotkeyCommand, HotkeyState};
use sx_feature_workflows::ui::job_picker::{JobCategory, job_categories};
use sx_hotkeys_model::{HotkeyBinding, HotkeyModifiers, HotkeyPlatform};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_sharex_json::Value;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// A workflow with a job and a hotkey.
fn workflow(job: &str, key: &str, ctrl: bool) -> Value {
    let binding = Binding {
        key: key.to_owned(),
        ctrl,
        shift: false,
        alt: false,
        meta: false,
    };
    create_workflow(job, Some(&binding)).unwrap()
}

/// Three workflows: PrintScreen, RectangleRegion on Ctrl+PrintScreen's twin, and a clashing one.
fn list() -> Vec<Value> {
    vec![
        workflow("PrintScreen", "PrintScreen", true),
        workflow("RectangleRegion", "PrintScreen", true),
        workflow("ScreenRecorder", "F5", false),
    ]
}

/// Ported: "hotkeyLabel gives the platform text, Win/⌘ for a modifier alone, None for empty"
/// Covers: [F-HK-09]
/// Covers: [S-SET-03]
#[test]
fn hotkey_label_reads_per_platform() {
    let ctrl_print = HotkeyBinding::new(
        "PrintScreen",
        HotkeyModifiers {
            ctrl: true,
            ..HotkeyModifiers::default()
        },
    );
    // The platform decides the text
    assert_eq!(hotkey_label(&ctrl_print, HotkeyPlatform::Windows), "Ctrl + PrtSc");
    assert_eq!(hotkey_label(&ctrl_print, HotkeyPlatform::Macos), "⌃PrintScreen");
    // The Windows/Command key alone has its own name
    let meta = HotkeyBinding::new(
        "",
        HotkeyModifiers {
            meta: true,
            ..HotkeyModifiers::default()
        },
    );
    assert_eq!(hotkey_label(&meta, HotkeyPlatform::Windows), "Win");
    assert_eq!(hotkey_label(&meta, HotkeyPlatform::Macos), "⌘");
    // No hotkey reads None
    assert_eq!(
        hotkey_label(&HotkeyBinding::default(), HotkeyPlatform::Windows),
        "None"
    );
}

/// Ported: "buildHotkeyRows gives job, status, custom marker and conflict"
/// Covers: [F-HK-09]
/// Covers: [S-SET-03]
#[test]
fn build_hotkey_rows_gives_job_status_custom_and_conflict() {
    let outcomes = [
        HotkeyOutcome::Registered,
        HotkeyOutcome::Failed,
        HotkeyOutcome::NotConfigured,
    ];
    let rows = build_hotkey_rows(&list(), &outcomes, HotkeyPlatform::Windows);
    // One row per workflow, in order, with the job of each
    assert_eq!(
        rows.iter().map(|r| r.job.as_str()).collect::<Vec<_>>(),
        ["PrintScreen", "RectangleRegion", "ScreenRecorder"]
    );
    // The host's answer is the status; a workflow the host never saw is not configured
    assert_eq!(
        rows.iter().map(|r| r.status).collect::<Vec<_>>(),
        [RowStatus::Registered, RowStatus::Failed, RowStatus::NotConfigured]
    );
    // Rows 0 and 1 share Ctrl+PrintScreen
    assert_eq!(
        rows.iter().map(|r| r.conflict).collect::<Vec<_>>(),
        [true, true, false]
    );
    // Without a usable key the status is not configured whatever the host said
    let mut empty = list();
    empty.push(create_workflow("OCR", None).unwrap());
    let rows = build_hotkey_rows(&empty, &[HotkeyOutcome::Registered; 4], HotkeyPlatform::Windows);
    assert_eq!(rows[3].status, RowStatus::NotConfigured);
    assert_eq!(rows[3].label, "None");
}

/// What a window test draws and what it reported.
struct Rig {
    rows: Vec<HotkeyRow>,
    state: HotkeyState,
    categories: Vec<JobCategory>,
    enabled: bool,
    ocr: bool,
    i18n: I18n,
    theme: Theme,
    commands: Vec<HotkeyCommand>,
}

fn rig() -> Rig {
    let mut i18n = I18n::new();
    // The kernel and the workflows catalogs
    for (feature, ftl) in [("kernel", KERNEL_EN), ("workflows", WORKFLOWS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    let outcomes = [
        HotkeyOutcome::Registered,
        HotkeyOutcome::Failed,
        HotkeyOutcome::Registered,
    ];
    Rig {
        rows: build_hotkey_rows(&list(), &outcomes, HotkeyPlatform::Windows),
        state: HotkeyState::default(),
        categories: job_categories(),
        enabled: true,
        ocr: false,
        i18n,
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        commands: Vec::new(),
    }
}

fn harness(rig: Rig) -> Harness<'static, Rig> {
    // Steps: install the kit, draw the window over the rig, apply what it reports
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 640.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                // Step 2: the window draws the rig; the OCR job needs the capability
                let ocr = rig.ocr;
                let allowed = move |job: &str| ocr || job != "OCR";
                let draw = HotkeyDraw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    rows: &rig.rows,
                    state: &rig.state,
                    categories: &rig.categories,
                    job_enabled: &allowed,
                    hotkeys_enabled: rig.enabled,
                };
                let actions = show_hotkeys(ui, &draw);
                let len = rig.rows.len();
                // Step 3: apply what the window reported to the state
                for action in actions {
                    let produced = rig.state.apply(action, len);
                    rig.commands.extend(produced);
                }
            },
            rig,
        );
    h.run();
    h
}

fn click(h: &mut Harness<'static, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run();
}

fn disabled(h: &Harness<'static, Rig>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

/// Ported: "lists one row per workflow with its status and conflict flag; the key button shows PrtSc"
/// Covers: [F-HK-09]
/// Covers: [S-SET-03]
#[test]
fn the_list_has_one_row_per_workflow_with_key_buttons() {
    let h = harness(rig());
    // One chooser per workflow
    for i in 0..3 {
        h.get_by(|n| n.author_id() == Some(&format!("s-hotkeys-row-{i}")));
    }
    // The first key button reads the platform label
    assert_eq!(h.query_all_by_label("Ctrl + PrtSc").count(), 2);
    // The failed and conflicting rows say so
    h.get_by_label("Failed");
    assert_eq!(h.query_all_by_label("Conflict").count(), 2);
}

/// Ported: "the toolbar disables Remove/Edit/Duplicate/Up/Down without a selection; Add always works; Up, Duplicate
/// and Remove act on the chosen row"
/// Covers: [F-HK-09]
/// Covers: [S-SET-03]
#[test]
fn the_toolbar_acts_on_the_chosen_row() {
    let mut h = harness(rig());
    // Nothing chosen: only Add and Reset react
    for id in ["remove", "edit", "duplicate", "up", "down"] {
        assert!(disabled(&h, &format!("s-hotkeys-{id}")), "{id}");
    }
    assert!(!disabled(&h, "s-hotkeys-add"));
    // Row 1 chosen: Up moves it to the top and the choice follows it
    click(&mut h, "s-hotkeys-row-1");
    click(&mut h, "s-hotkeys-up");
    click(&mut h, "s-hotkeys-duplicate");
    click(&mut h, "s-hotkeys-edit");
    click(&mut h, "s-hotkeys-remove");
    assert_eq!(
        h.state().commands,
        [
            HotkeyCommand::Move { from: 1, to: 0 },
            HotkeyCommand::Duplicate(0),
            HotkeyCommand::EditTask(0),
            HotkeyCommand::Remove(0),
        ]
    );
}

/// Ported: "the job button opens a categorised menu; OCR is disabled without the capability; another category closes
/// the first; choosing a job changes it and closes the menu"
/// Covers: [F-HK-09]
/// Covers: [S-SET-03]
#[test]
fn the_job_menu_is_categorised_and_picks_a_job() {
    let mut h = harness(rig());
    click(&mut h, "s-hotkeys-job-2");
    // Tools lists OCR, which this platform cannot run
    click(&mut h, "s-hotkeys-category-tools");
    assert!(disabled(&h, "s-hotkeys-pick-ocr"));
    // Another category closes the first
    click(&mut h, "s-hotkeys-category-other");
    assert!(
        h.query_by(|n| n.author_id() == Some("s-hotkeys-pick-ocr"))
            .is_none()
    );
    click(&mut h, "s-hotkeys-pick-exitsharex");
    assert_eq!(
        h.state().commands,
        [HotkeyCommand::SetJob {
            index: 2,
            job: "ExitShareX".to_owned()
        }]
    );
    // The menu closed with the choice
    assert!(
        h.query_by(|n| n.author_id() == Some("s-hotkeys-category-other"))
            .is_none()
    );
}

/// Ported: "recording: the key button asks for a key, a modifier alone keeps waiting, Ctrl+Shift+K binds"
/// Covers: [F-HK-09]
/// Covers: [S-SET-03]
#[test]
fn recording_binds_the_pressed_hotkey() {
    let mut h = harness(rig());
    click(&mut h, "s-hotkeys-key-2");
    // The service stops running jobs and the button asks for a key
    assert_eq!(h.state().commands, [HotkeyCommand::Ignore(true)]);
    h.get_by_label("Press a key…");
    // A modifier alone changes nothing
    h.key_down(Key::ControlLeft);
    h.run();
    assert_eq!(h.state().commands.len(), 1);
    // The whole hotkey binds, then the service runs jobs again
    h.key_press_modifiers(
        Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::NONE
        },
        Key::K,
    );
    h.run();
    assert_eq!(
        h.state().commands[1..],
        [
            HotkeyCommand::Bind {
                index: 2,
                binding: HotkeyBinding::new(
                    "K",
                    HotkeyModifiers {
                        ctrl: true,
                        shift: true,
                        ..HotkeyModifiers::default()
                    }
                )
            },
            HotkeyCommand::Ignore(false),
        ]
    );
}

/// Ported: "Esc while recording clears the hotkey; losing the focus stops without a change"
/// Covers: [F-HK-09]
/// Covers: [S-SET-03]
#[test]
fn escape_clears_and_blur_stops_recording() {
    let mut h = harness(rig());
    click(&mut h, "s-hotkeys-key-0");
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(
        h.state().commands,
        [
            HotkeyCommand::Ignore(true),
            HotkeyCommand::Clear(0),
            HotkeyCommand::Ignore(false)
        ]
    );
    // A second recording ends when another control takes the focus
    h.state_mut().commands.clear();
    click(&mut h, "s-hotkeys-key-1");
    click(&mut h, "s-hotkeys-add");
    let commands = &h.state().commands;
    assert!(commands.contains(&HotkeyCommand::Ignore(false)));
    assert!(
        !commands
            .iter()
            .any(|c| matches!(c, HotkeyCommand::Bind { .. } | HotkeyCommand::Clear(_)))
    );
}

/// Ported: "Reset asks first: Cancel keeps the list, confirming resets"
/// Covers: [F-HK-09]
/// Covers: [S-SET-03]
#[test]
fn reset_asks_before_it_resets() {
    // Step 1: the first click on Reset opens the question, Cancel closes it with no command
    let mut h = harness(rig());
    click(&mut h, "s-hotkeys-reset");
    click(&mut h, "s-hotkeys-reset-cancel");
    assert!(h.state().commands.is_empty());
    // Step 2: confirming resets
    click(&mut h, "s-hotkeys-reset");
    click(&mut h, "s-hotkeys-reset-confirm");
    assert_eq!(h.state().commands, [HotkeyCommand::Reset]);
}

/// Ported: "the disabled banner offers Enable hotkeys only while hotkeys are off"
/// Covers: [F-HK-09]
/// Covers: [S-SET-03]
#[test]
fn the_banner_shows_only_while_hotkeys_are_off() {
    // Step 1: with hotkeys on there is no Enable button
    let on = harness(rig());
    assert!(
        on.query_by(|n| n.author_id() == Some("s-hotkeys-enable"))
            .is_none()
    );
    // Step 2: with hotkeys off the button shows and reports the command
    let mut off = rig();
    off.enabled = false;
    let mut h = harness(off);
    click(&mut h, "s-hotkeys-enable");
    assert_eq!(h.state().commands, [HotkeyCommand::EnableHotkeys]);
}

/// Covers: [S-SET-03][F-HK-09] Reset sends `null` params: the command takes none, and `{}` is refused as a map
#[test]
fn reset_is_sent_without_params() {
    let (id, params) = sx_feature_workflows::ui::hotkey_window::request_of(&HotkeyCommand::Reset);
    assert_eq!(id, "workflows.reset_defaults");
    assert!(params.is_null(), "{params}");
}
