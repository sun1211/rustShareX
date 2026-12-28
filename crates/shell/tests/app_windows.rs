//! The About window and the start screen (S-SHELL-06, S-SHELL-05), ported from `$TS
//! packages/ui-dom/test/app-windows.test.tsx`. Every test names the `$TS` case it ports.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_shell::SHELL_EN;
use sx_shell::app_windows::about::{AboutAction, AboutDraw, show_about};
use sx_shell::app_windows::model::{
    AboutUpdateState, copyright_text, get_hero_note, get_startup_row, to_about_update_state,
};
use sx_shell::app_windows::start_screen::{StartAction, StartDraw, path, show_start_screen};
use sx_shell::host::{AppInfo, HostOs, StartupState};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// Translations of the shell and the kernel.
fn i18n() -> I18n {
    let mut i18n = I18n::new();
    // The catalogs the windows read
    for (feature, ftl) in [("kernel", KERNEL_EN), ("shell", SHELL_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    i18n
}

/// The facts of the fake build: the `$TS` fake host's.
fn info() -> AppInfo {
    AppInfo {
        version: "21.0.0".to_owned(),
        commit: "abc1234".to_owned(),
        os: HostOs::MacOs,
        arch: "arm64".to_owned(),
    }
}

/// Everything the About window reads and reports.
struct AboutRig {
    i18n: I18n,
    theme: Theme,
    update: AboutUpdateState,
    actions: Vec<AboutAction>,
}

/// The About window at its default size 480 x 360 (`ViewportKind::About`).
fn about(update: AboutUpdateState) -> Harness<'static, AboutRig> {
    about_sized(update, 480.0, 360.0)
}

/// The About window in a window of this size, in points (the harness insets the ui by 8 on every side).
fn about_sized(update: AboutUpdateState, width: f32, height: f32) -> Harness<'static, AboutRig> {
    let rig = AboutRig {
        i18n: i18n(),
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        update,
        actions: Vec::new(),
    };
    // Steps: install the kit and the theme, draw the window over the rig, collect what it reports
    let mut h = Harness::builder()
        .with_size(egui::vec2(width + 16.0, height + 16.0))
        .build_ui_state(
            |ui, rig: &mut AboutRig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                rig.theme.apply(ui.ctx());
                let info = info();
                let draw = AboutDraw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    info: &info,
                    update: rig.update,
                    year: 2026,
                };
                let actions = show_about(ui, &draw);
                rig.actions.extend(actions);
            },
            rig,
        );
    h.run();
    h
}

/// The text of the node with this id.
fn text_of<S>(h: &Harness<'static, S>, id: &str) -> String {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .label()
        .unwrap()
        .to_owned()
}

fn has<S>(h: &Harness<'static, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn click<S>(h: &mut Harness<'static, S>, id: &str) {
    // The windows scroll: bring the widget into view first
    h.get_by(|n| n.author_id() == Some(id)).scroll_to_me();
    h.run();
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run();
}

/// Ported: "shows the versions, the copyright range"; the team and the links are gone (owner review 2026-12-28 #9)
/// Covers: [S-SHELL-06]
/// Covers: [F-UI-17]
#[test]
fn about_shows_only_general_information() {
    let h = about(AboutUpdateState::UpToDate);
    assert_eq!(text_of(&h, "s-about-version"), "21.0.0");
    // [RL-09] The build's commit is shown beside the version
    assert_eq!(text_of(&h, "s-about-commit"), "abc1234");
    assert!(has(&h, "s-about-platform"));
    assert_eq!(
        [text_of(&h, "s-about-copyright"), copyright_text(&i18n(), 2030)],
        [
            "Copyright © 2007–2026 ShareX Team",
            "Copyright © 2007–2030 ShareX Team"
        ]
    );
    // The quiet update check says the app is up to date
    assert_eq!(text_of(&h, "s-about-update-status"), "ShareX is up to date.");
    // No section, no person and no link is left
    let old = h.query_all_by(|n| {
        n.author_id()
            .is_some_and(|id| id.starts_with("s-about-link-") || id.starts_with("s-about-heading-"))
    });
    assert_eq!(old.count(), 0);
}

/// Ported: "maps the probe to Checking / failed / up to date / newer version; the link offers the update"
/// Covers: [S-SHELL-06]
#[test]
fn update_probe_maps_to_panel_states_and_the_link_offers_the_update() {
    // The pure mapping: unknown answers count as a failed check, no answer yet is the running check
    let mapped: Vec<_> = ["up-to-date", "update-available", "disabled", "failed", "weird"]
        .into_iter()
        .map(|s| to_about_update_state(Some(s)))
        .collect();
    assert_eq!(
        mapped,
        [
            AboutUpdateState::UpToDate,
            AboutUpdateState::UpdateAvailable,
            AboutUpdateState::Disabled,
            AboutUpdateState::Failed,
            AboutUpdateState::Failed
        ]
    );
    assert_eq!(to_about_update_state(None), AboutUpdateState::Checking);
    // An update shows the link, which asks the host to offer it
    let mut h = about(AboutUpdateState::UpdateAvailable);
    assert!(!has(&h, "s-about-update-status"));
    click(&mut h, "s-about-update-link");
    assert_eq!(h.state().actions, [AboutAction::OfferUpdate]);
}

/// Ported: "shows Checking with a progress bar first, then the failure; DisableUpdateCheck hides the panel"
/// Covers: [S-SHELL-06]
#[test]
fn checking_shows_a_progress_bar_failure_a_message_and_the_policy_hides_the_panel() {
    // Checking: the text and the indeterminate bar
    let checking = about(AboutUpdateState::Checking);
    assert_eq!(
        text_of(&checking, "s-about-update-status"),
        "Checking for updates..."
    );
    assert!(has(&checking, "s-about-update-progress"));
    // A failed check: the message, no bar
    let failed = about(AboutUpdateState::Failed);
    assert_eq!(text_of(&failed, "s-about-update-status"), "Update check failed.");
    assert!(!has(&failed, "s-about-update-progress"));
    // The policy: no panel at all, but the versions stay
    let disabled = about(AboutUpdateState::Disabled);
    assert!(!has(&disabled, "s-about-update"));
    assert!(has(&disabled, "s-about-version"));
}

/// Everything the start screen reads and reports.
struct StartRig {
    i18n: I18n,
    theme: Theme,
    startup: StartupState,
    language: String,
    theme_name: String,
    follow_theme: bool,
    follow_accent: bool,
    accent: String,
    actions: Vec<StartAction>,
}

fn start(startup: StartupState) -> Harness<'static, StartRig> {
    let rig = StartRig {
        i18n: i18n(),
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        startup,
        language: "Automatic".to_owned(),
        theme_name: "Dark".to_owned(),
        follow_theme: false,
        follow_accent: false,
        accent: "#1074C1".to_owned(),
        actions: Vec::new(),
    };
    // Steps: draw over the rig and apply each action to it as the host's settings would
    // The window's default size (`ViewportKind::StartScreen`, the old picture `s-shell-05`) plus the 8 px the harness insets its ui by
    // on every side
    let mut h = Harness::builder()
        .with_size(egui::vec2(1016.0, 736.0))
        .build_ui_state(
            |ui, rig: &mut StartRig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                rig.theme.apply(ui.ctx());
                let draw = StartDraw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    os: HostOs::MacOs,
                    startup: get_startup_row(&rig.i18n, rig.startup, HostOs::MacOs),
                    language: rig.language.clone(),
                    theme_name: rig.theme_name.clone(),
                    follow_theme: rig.follow_theme,
                    follow_accent: rig.follow_accent,
                    accent: rig.accent.clone(),
                };
                let actions = show_start_screen(ui, &draw);
                // The host writes what was asked
                for action in &actions {
                    apply(rig, action);
                }
                rig.actions.extend(actions);
            },
            rig,
        );
    h.run();
    h
}

/// What the settings and the startup integration do with an action.
fn apply(rig: &mut StartRig, action: &StartAction) {
    // One round per kind of change
    match action {
        StartAction::Set(p, v) if *p == path::THEME => rig.theme_name = v.as_str().unwrap().to_owned(),
        StartAction::Set(p, v) if *p == path::FOLLOW_THEME => rig.follow_theme = v.as_bool().unwrap(),
        StartAction::Set(p, v) if *p == path::LANGUAGE => rig.language = v.as_str().unwrap().to_owned(),
        StartAction::Startup(on) => {
            // The startup switch maps to the two states
            rig.startup = if *on {
                StartupState::Enabled
            } else {
                StartupState::Disabled
            };
        }
        StartAction::Set(..) | StartAction::GetStarted => {}
    }
}

/// Ported: "language and theme changes are saved; theme and accent follow their system switches; Get started closes"
/// Covers: [S-SHELL-05]
/// Covers: [F-APP-09]
/// Covers: [FS-01-11]
#[test]
fn start_screen_saves_choices_follows_system_switches_and_closes() {
    // Scenario: pick German, Light, follow the system theme, turn startup on, get started
    let mut h = start(StartupState::Disabled);
    click(&mut h, "s-start-language");
    click(&mut h, "s-start-language-opt-7");
    assert_eq!(
        h.state().actions,
        [StartAction::Set(path::LANGUAGE, json!("German"))]
    );
    click(&mut h, "s-start-theme-light");
    assert_eq!(h.state().theme_name, "Light");
    click(&mut h, "s-start-follow-theme");
    assert!(h.state().follow_theme);
    // The theme options are greyed out while the system theme is followed: a click picks nothing
    let before = h.state().actions.len();
    click(&mut h, "s-start-theme-dark");
    assert_eq!(h.state().actions.len(), before);
    assert_eq!(h.state().theme_name, "Light");
    // The startup switch drives the startup integration
    click(&mut h, "s-start-startup");
    assert_eq!(h.state().startup, StartupState::Enabled);
    assert_eq!(text_of(&h, "s-start-hero-note"), "Open source • Built for macOS");
    // A preset accent is saved; Get started closes
    click(&mut h, "s-start-accent-7C5CFF");
    click(&mut h, "s-start-get-started");
    let actions = &h.state().actions;
    assert!(actions.contains(&StartAction::Set(path::ACCENT, json!("#7C5CFF"))));
    assert_eq!(actions.last(), Some(&StartAction::GetStarted));
}

/// Ported: "locked startup states show the original reason and disable the toggle; the texts are per-OS"
/// Covers: [S-SHELL-05]
/// Covers: [F-APP-09]
#[test]
fn locked_startup_states_show_the_original_reason_and_the_texts_are_per_os() {
    let i18n = i18n();
    let row = |state, os| get_startup_row(&i18n, state, os);
    // Each StartupState of the original
    let enabled = row(StartupState::Enabled, HostOs::Windows);
    assert_eq!(
        (enabled.label.as_str(), enabled.checked, enabled.enabled),
        ("Run ShareX when Windows starts", true, true)
    );
    let disabled = row(StartupState::Disabled, HostOs::MacOs);
    assert_eq!(
        (disabled.label.as_str(), disabled.checked, disabled.enabled),
        ("Run ShareX when macOS starts", false, true)
    );
    let by_user = row(StartupState::DisabledByUser, HostOs::Windows);
    assert_eq!(
        (by_user.label.as_str(), by_user.checked, by_user.enabled),
        ("Startup has been disabled in Task Manager", false, false)
    );
    assert_eq!(
        row(StartupState::DisabledByUser, HostOs::Linux).label,
        "Startup has been disabled in the system settings"
    );
    assert_eq!(
        row(StartupState::DisabledByPolicy, HostOs::Linux).label,
        "Startup has been disabled by your organization"
    );
    let forced = row(StartupState::EnabledByPolicy, HostOs::Windows);
    assert_eq!(
        (forced.label.as_str(), forced.checked, forced.enabled),
        ("Startup has been enabled by your organization", true, false)
    );
    // Still loading or unsupported: disabled
    assert!(!row(StartupState::Unknown, HostOs::Linux).enabled);
    assert_eq!(
        [
            get_hero_note(&i18n, HostOs::Windows),
            get_hero_note(&i18n, HostOs::Linux)
        ],
        ["Open source • Built for Windows", "Open source • Built for Linux"]
    );
}

/// Ported: "a locked state from the host is shown with its reason"
/// Covers: [S-SHELL-05]
/// Covers: [F-APP-09]
#[test]
fn a_locked_state_from_the_host_is_shown_with_its_reason_and_cannot_be_toggled() {
    // Scenario: startup disabled by a policy
    let mut h = start(StartupState::DisabledByPolicy);
    assert!(has(&h, "s-start-startup"));
    h.get_by_label("Startup has been disabled by your organization");
    click(&mut h, "s-start-startup");
    assert_eq!(h.state().startup, StartupState::DisabledByPolicy);
    assert!(h.state().actions.is_empty());
}

/// The rectangle of the node with author id `id`, measured from the corner of the 1000 x 720 window (the harness insets the ui by 8).
fn rect_of<S>(h: &Harness<'static, S>, id: &str) -> egui::Rect {
    h.get_by(|n| n.author_id() == Some(id))
        .rect()
        .translate(egui::vec2(-8.0, -8.0))
}

/// Covers: [UI-S-03-01][S-SHELL-05] the hero panel of the old picture `s-shell-05` (1000 x 720): the 56 px mark 40 px from the left
/// and 44 px from the top, three 56 px cards 8 px apart under the text block (the first at y = 222), as wide as the panel's content
/// (380 px).
#[test]
fn the_hero_panel_has_the_mark_and_three_cards_where_the_old_picture_has_them() {
    let h = start(StartupState::Disabled);
    // 1. The mark
    let mark = rect_of(&h, "s-start-mark");
    assert_eq!(
        (mark.min.x, mark.min.y, mark.width(), mark.height()),
        (40.0, 44.0, 56.0, 56.0),
        "mark {mark:?}"
    );
    // 2. The cards: 380 x 56 at x = 40, pitch 64 from y = 222
    for (i, key) in ["capture", "workflows", "tools"].iter().enumerate() {
        let card = rect_of(&h, &format!("s-start-feature-{key}"));
        let want = (40.0, 222.0 + 64.0 * i as f32, 380.0, 56.0);
        assert_eq!(
            (card.min.x, card.min.y, card.width(), card.height()),
            want,
            "card {key} {card:?}"
        );
    }
}

/// Covers: [UI-S-03-01][S-SHELL-05] the settings panel of the old picture: the rows start at x = 512 and end at x = 956 (444 wide, border pixels at 512 and 955),
/// the startup row is at y = 180, 38 high, and "Get started" is pinned to the bottom right, 28 px from the bottom and 44 px from the
/// right edge.
#[test]
fn the_settings_rows_and_the_button_sit_where_the_old_picture_has_them() {
    let h = start(StartupState::Disabled);
    // 1. A bordered switch row: 444 x 38 at (512, 180)
    let row = rect_of(&h, "s-start-startup");
    assert_eq!(
        (row.min.x, row.min.y, row.width(), row.height()),
        (512.0, 180.0, 444.0, 38.0),
        "row {row:?}"
    );
    // 2. The next one is 16 px under it
    let follow = rect_of(&h, "s-start-follow-theme");
    assert_eq!(follow.min.y, row.max.y + 16.0, "follow theme {follow:?}");
    // 3. The button: 40 high, its right edge 44 px from the window's, its bottom 28 px from the window's
    let button = rect_of(&h, "s-start-get-started");
    assert_eq!(
        (button.max.x, button.max.y, button.height()),
        (956.0, 692.0, 40.0),
        "button {button:?}"
    );
}

/// Covers: [UI-S-03-01][S-SHELL-05] the six accent swatches are 26 px squares 8 px apart on one row starting at x = 758 (the label
/// column is 230 px), and the colour input wraps to the row under them when the control column is too narrow for both.
#[test]
fn the_swatches_share_a_row_and_the_colour_input_wraps_under_them() {
    let h = start(StartupState::Disabled);
    // 1. Each swatch: 26 x 26, 8 px after the one before, all at one height
    let first = rect_of(&h, "s-start-accent-09AAFF");
    // One round per preset, in the order of the row
    for (i, hex) in ["09AAFF", "3E83F2", "7C5CFF", "10B981", "F59E0B", "EF4444"]
        .iter()
        .enumerate()
    {
        let swatch = rect_of(&h, &format!("s-start-accent-{hex}"));
        let want = (758.0 + 34.0 * i as f32, first.min.y, 26.0, 26.0);
        assert_eq!(
            (swatch.min.x, swatch.min.y, swatch.width(), swatch.height()),
            want,
            "{hex} {swatch:?}"
        );
    }
    // 2. The colour input is under the swatches, at the same left edge
    let input = rect_of(&h, "s-start-accent");
    assert!(
        input.min.y >= first.max.y + 8.0 - 0.5 && (input.min.x - 758.0) < 60.0,
        "input {input:?}, swatch {first:?}"
    );
}

/// Covers: [UI-S-03-02][S-SHELL-06] the brand column of the old picture `s-shell-06` as the whole window (480 x 360): the 64 px mark at (28, 36), the
/// versions list 16 px a line from y = 135 (36 + 64 + 14 + the 17 px name + 4), the 424 x 52 update card 14 px under it with the
/// column's padding on both sides, and the copyright line pinned to the bottom (its bottom 36 px above the window's).
#[test]
fn the_brand_column_has_the_mark_the_versions_the_update_card_and_the_pinned_copyright() {
    let h = about(AboutUpdateState::UpToDate);
    // 1. The mark
    let mark = rect_of(&h, "s-about-mark");
    assert_eq!(
        (mark.min.x, mark.min.y, mark.width(), mark.height()),
        (28.0, 36.0, 64.0, 64.0),
        "mark {mark:?}"
    );
    // 2. The versions: one 16 px line each, the first at y = 135
    let ids = ["s-about-version", "s-about-commit", "s-about-platform"];
    // One round per line
    for (i, id) in ids.iter().enumerate() {
        let line = rect_of(&h, id);
        assert_eq!(
            (line.min.y, line.height()),
            (135.0 + 16.0 * i as f32, 16.0),
            "{id} {line:?}"
        );
    }
    // 3. The card: 264 x 52 (16 padding, an 18 px line, the border), 14 px under the last version
    let card = rect_of(&h, "s-about-update");
    let last = rect_of(&h, "s-about-platform");
    assert_eq!(
        (card.min.x, card.width(), card.height()),
        (28.0, 424.0, 52.0),
        "card {card:?}"
    );
    assert_eq!(
        card.min.y,
        last.max.y + 14.0,
        "card {card:?}, last version {last:?}"
    );
    // 4. The copyright: its left edge at the padding, its bottom 36 px above the window's
    let copy = rect_of(&h, "s-about-copyright");
    assert_eq!((copy.min.x, copy.max.y), (28.0, 324.0), "copyright {copy:?}");
}

/// Covers: [S-SHELL-06] the smallest window still holds everything: the update card ends above the copyright, both inside
#[test]
fn the_smallest_window_holds_everything() {
    let (width, height) = sx_shell::ViewportKind::About.spec().min_size.unwrap();
    let h = about_sized(AboutUpdateState::UpToDate, width as f32, height as f32);
    // The two blocks that meet when the window shrinks
    let (card, copy) = (rect_of(&h, "s-about-update"), rect_of(&h, "s-about-copyright"));
    assert!(card.max.y < copy.min.y, "card {card:?}, copyright {copy:?}");
    assert!(card.max.x <= width as f32 && copy.max.y <= height as f32);
}
