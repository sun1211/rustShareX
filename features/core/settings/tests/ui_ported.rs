//! The application settings window (S-SET-01), ported from `$TS packages/core/test/settings-ui/settings-ui.test.ts` and
//! `packages/ui-dom/test/settings.test.tsx`. Every test names the `$TS` case it ports.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::cell::RefCell;
use sx_config::codec::default_value;
use sx_feature_settings::SETTINGS_EN;
use sx_feature_settings::ui::events::Action;
use sx_feature_settings::ui::model::{
    Condition, ControlKind, ControlState, Ctx, Lit, Support, check_shown, clamp_number, control_state,
    evaluate, read_path, search_controls, visible_controls,
};
use sx_feature_settings::ui::pages::{application_pages, settings_pages};
use sx_feature_settings::ui::render::{Draw, show_settings};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_sharex_json::Value;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// A default `ApplicationConfig`, what every case reads.
fn config() -> Value {
    default_value("ApplicationConfig").unwrap()
}

/// Everything supported, on Windows.
fn all_supported(_: &str) -> Support {
    Support::Yes
}

fn ctx<'a>(config: &'a Value, features: &'a dyn Fn(&str) -> Support) -> Ctx<'a> {
    Ctx {
        config,
        features,
        platform: "windows",
    }
}

/// Ported: "lists the thirteen pages of the design in order, with unique ids"
/// Covers: [F-UI-18]
/// Covers: [S-SET-01]
#[test]
fn lists_the_thirteen_pages_of_the_design_in_order_with_unique_ids() {
    let ids: Vec<&str> = application_pages().iter().map(|p| p.id).collect();
    assert_eq!(
        ids,
        [
            "general",
            "theme",
            "integration",
            "paths",
            "settings",
            "main-window",
            "clipboard-formats",
            "upload",
            "history",
            "print",
            "proxy",
            "advanced",
            "checklist"
        ]
    );
    // Every control id is unique inside its page
    for page in application_pages() {
        let mut seen: Vec<&str> = page
            .cards
            .iter()
            .flat_map(|c| &c.controls)
            .map(|c| c.id)
            .collect();
        let total = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), total, "{}", page.id);
    }
}

/// Ported: "every bound path exists in a default ApplicationConfig"
/// Covers: [F-UI-18]
#[test]
fn every_bound_path_exists_in_a_default_application_config() {
    let config = config();
    // Optional keys the original leaves unset
    let optional = [
        "customScreenshotsPath",
        "browserPath",
        "customUploadersConfigPath",
        "customHotkeysConfigPath",
        "thumbnailSize",
        "proxySettings.username",
        "proxySettings.password",
        "printSettings.defaultPrinterOverride",
        "customScreenshotsPath2",
    ];
    // Every page, every control
    for page in application_pages() {
        // Controls without a path are notes, buttons and custom rows
        for control in page.cards.iter().flat_map(|c| &c.controls) {
            // Nothing to look up without a path
            let Some(path) = control.path else { continue };
            // A missing key is only allowed for the optional ones
            assert!(
                read_path(&config, path).is_some() || optional.contains(&path),
                "{}: {path}",
                page.id
            );
        }
    }
}

/// Ported: "select defaults are among their options"
/// Covers: [F-UI-18]
#[test]
fn select_defaults_are_among_their_options() {
    let config = config();
    // Every page, every control
    for page in application_pages() {
        // Only combos have options to check
        for control in page.cards.iter().flat_map(|c| &c.controls) {
            // Other kinds are skipped
            let (ControlKind::Select { options, .. }, Some(path)) = (&control.kind, control.path) else {
                continue;
            };
            // An unset key has no default to check
            let Some(stored) = read_path(&config, path) else {
                continue;
            };
            // The stored value is text or a number; both are compared as text
            let shown = match (stored.as_str(), stored.as_f64()) {
                (Some(text), _) => text.to_owned(),
                (_, Some(number)) => format!("{number}"),
                _ => continue,
            };
            assert!(options.iter().any(|o| o.value == shown), "{path} = {shown}");
        }
    }
}

/// Ported: "conditions read dotted paths; not/all/any combine"
/// Covers: [F-UI-18]
#[test]
fn conditions_read_dotted_paths_and_not_all_any_combine() {
    let config = config();
    let tray = Condition::Key("showTray");
    // The default config shows the tray icon
    assert!(evaluate(&tray, &config));
    assert!(!evaluate(&Condition::Not(Box::new(tray.clone())), &config));
    let manual = Condition::Is("proxySettings.proxyMethod", Lit::Str("Manual"));
    assert!(evaluate(&manual, &config));
    assert!(evaluate(
        &Condition::All(vec![tray.clone(), manual.clone()]),
        &config
    ));
    assert!(!evaluate(
        &Condition::Any(vec![
            Condition::Not(Box::new(tray)),
            Condition::Is("proxySettings.proxyMethod", Lit::Str("None"))
        ]),
        &config
    ));
}

/// Ported: "unsupported → hidden, partial → disabled with a reason, setting-dependent → disabled"
/// Covers: [F-UI-18]
#[test]
fn unsupported_is_hidden_partial_is_disabled_and_a_setting_can_disable() {
    let config = config();
    let pages = application_pages();
    let find = |id: &str| {
        pages
            .iter()
            .flat_map(|p| p.cards.iter())
            .flat_map(|c| c.controls.iter())
            .find(|c| c.id == id)
            .unwrap()
            .clone()
    };
    let tray = find("showTray");
    // Unsupported: the control is not drawn at all
    let none = |_: &str| Support::No;
    assert_eq!(control_state(&tray, &ctx(&config, &none)), ControlState::Hidden);
    // Partial: drawn but disabled, with the reason
    let partial = |_: &str| Support::Partial;
    assert!(matches!(
        control_state(&tray, &ctx(&config, &partial)),
        ControlState::Disabled(Some(_))
    ));
    // Supported: enabled
    assert_eq!(
        control_state(&tray, &ctx(&config, &all_supported)),
        ControlState::Enabled
    );
    // A switch turned off disables its dependent (Minimize to tray needs the tray icon)
    let mut off = config.clone();
    set(&mut off, "ShowTray", Value::Bool(false));
    let silent = find("silentRun");
    assert_eq!(
        control_state(&silent, &ctx(&off, &all_supported)),
        ControlState::Disabled(None)
    );
}

/// Sets a top-level key of a config object.
fn set(doc: &mut Value, key: &str, value: Value) {
    doc.as_object_mut().unwrap().insert(key, value);
}

/// Ported: "theme and proxy controls follow their switches" / "visibleControls drops hidden ones"
/// Covers: [F-UI-18]
#[test]
fn the_theme_combo_is_hidden_while_following_the_system() {
    let mut config = config();
    let pages = application_pages();
    let theme = pages.iter().find(|p| p.id == "theme").unwrap();
    let card = &theme.cards[0];
    let ids = |config: &Value| -> Vec<&'static str> {
        visible_controls(card, &ctx(config, &all_supported))
            .iter()
            .map(|c| c.id)
            .collect()
    };
    // Following the system: only the switch is shown
    set(
        &mut config,
        "ThemeOptions",
        sx_sharex_json::read_json(r#"{"UseSystemTheme":true}"#).unwrap(),
    );
    assert_eq!(ids(&config), ["useSystemTheme"]);
    // Not following: the combo appears
    set(
        &mut config,
        "ThemeOptions",
        sx_sharex_json::read_json(r#"{"UseSystemTheme":false}"#).unwrap(),
    );
    assert_eq!(ids(&config), ["useSystemTheme", "theme"]);
}

/// Ported: "numbers clamp into the range; NaN reads as the minimum"
/// Covers: [F-UI-18]
#[test]
fn numbers_clamp_into_the_range_and_nan_reads_as_the_minimum() {
    assert_eq!(clamp_number(0.0, 25.0, 99.0), 25.0);
    assert_eq!(clamp_number(0.0, 25.0, -3.0), 0.0);
    assert_eq!(clamp_number(1.0, 10.0, f64::NAN), 1.0);
}

/// Ported: "inverted checks show the opposite of the stored flag"
/// Covers: [F-UI-18]
#[test]
fn inverted_checks_show_the_opposite_of_the_stored_flag() {
    assert!(check_shown(true, &Value::Bool(false)));
    assert!(!check_shown(true, &Value::Bool(true)));
    assert!(check_shown(false, &Value::Bool(true)));
}

/// Ported: "finds controls by label across pages, case-insensitively, and ignores hidden ones"
/// Covers: [F-UI-18]
#[test]
fn search_finds_controls_by_label_across_pages_ignoring_case() {
    let config = config();
    let i18n = i18n();
    let pages = application_pages();
    let hits = search_controls(&pages, "PROXY", &ctx(&config, &all_supported), &|key| {
        i18n.tr(key)
    });
    // The proxy page's controls match, and nothing from the theme page
    assert!(hits.iter().any(|h| h.page == "proxy"));
    assert!(hits.iter().all(|h| h.page != "theme"));
    // A query nothing matches finds nothing
    assert!(search_controls(&pages, "zzzz", &ctx(&config, &all_supported), &|key| i18n.tr(key)).is_empty());
}

/// Ported: "lists the pages of the design and shows General first" (the registry the window reads)
/// Covers: [F-UI-18]
#[test]
fn the_settings_pages_contribution_lists_every_application_page_in_order() {
    let pages = settings_pages();
    assert_eq!(pages.len(), 13);
    // The order field increases with the position, so the list sorts the same way
    assert!(pages.windows(2).all(|w| w[0].order < w[1].order));
    assert_eq!(pages[0].id, "general");
}

fn i18n() -> I18n {
    let mut i18n = I18n::new();
    // The kernel and the settings catalogs
    for (feature, ftl) in [("kernel", KERNEL_EN), ("settings", SETTINGS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    i18n
}

/// What a window test draws and what the window reported.
struct Rig {
    config: Value,
    selected: String,
    restart: bool,
    i18n: I18n,
    theme: Theme,
    actions: RefCell<Vec<Action>>,
}

fn rig(selected: &str) -> Rig {
    Rig {
        config: config(),
        selected: selected.to_owned(),
        restart: false,
        i18n: i18n(),
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        actions: RefCell::new(Vec::new()),
    }
}

fn harness(rig: Rig) -> Harness<'static, Rig> {
    // Steps: install the kit, draw the window over the rig, keep what it reports
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 640.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let pages = application_pages();
                let draw = Draw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    pages: &pages,
                    config: &rig.config,
                    features: &all_supported,
                    platform: "windows",
                    selected: &rig.selected,
                    restart_required: rig.restart,
                    editors: &sx_feature_settings::ui::render_editors::EditorsView {
                        checklist: None,
                        personal: "/Users/me/Documents/ShareX",
                        integrations: &[],
                        integration_error: "",
                        formats: &sx_feature_settings::ui::editors::FormatsEditor::default(),
                    },
                };
                let actions = show_settings(ui, &draw);
                rig.actions.borrow_mut().extend(actions);
            },
            rig,
        );
    h.run();
    h
}

/// Ported: "a checkbox change reaches the host with the config path and the control shows the new value"
/// Covers: [S-SET-01]
/// Covers: [F-UI-18]
#[test]
fn a_checkbox_change_reports_the_config_path_and_the_value() {
    // Click the tray check box on the General page
    let mut h = harness(rig("general"));
    h.get_by(|n| n.author_id() == Some("s-control-showtray")).click();
    h.run();
    let actions = h.state().actions.borrow().clone();
    assert_eq!(
        actions,
        [Action::Set {
            path: "ShowTray".to_owned(),
            value: serde_json::json!(false)
        }]
    );
}

/// Ported: "a dependent control is disabled until its switch is on (Minimize to tray needs the tray icon)"
/// Covers: [S-SET-01]
#[test]
fn a_dependent_control_is_disabled_until_its_switch_is_on() {
    // The tray icon is off in the stored config
    let mut off = rig("general");
    set(&mut off.config, "ShowTray", Value::Bool(false));
    let h = harness(off);
    let silent = h.get_by(|n| n.author_id() == Some("s-control-silentrun"));
    assert!(silent.accesskit_node().is_disabled());
}

/// Ported: "language is restart-only: changing it raises the banner and Restart now asks the host to restart"
/// Covers: [S-SET-01]
#[test]
fn the_restart_banner_offers_restart_now() {
    // The banner is up
    let mut raised = rig("general");
    raised.restart = true;
    let mut h = harness(raised);
    h.get_by(|n| n.author_id() == Some("s-restart-now")).click();
    h.run();
    assert_eq!(h.state().actions.borrow().clone(), [Action::RestartNow]);
}

/// Ported: "numbers clamp in the box and are sent in range" (the number box shows the stored value)
/// Covers: [S-SET-01]
#[test]
fn the_upload_page_shows_its_number_boxes() {
    let h = harness(rig("upload"));
    let limit = h.get_by(|n| n.author_id() == Some("s-control-uploadlimit"));
    assert!(limit.value().is_some());
}

/// Ported: "thumbnail size edits both sides and Reset restores 200 × 150" (the drawn buttons)
/// Covers: [S-SET-01]
#[test]
fn the_thumbnail_size_reset_button_reports_the_default_size() {
    let mut h = harness(rig("main-window"));
    h.get_by(|n| n.author_id() == Some("s-control-thumbnailsize-reset"))
        .click();
    h.run();
    assert_eq!(
        h.state().actions.borrow().clone(),
        [Action::Set {
            path: "ThumbnailSize".to_owned(),
            value: serde_json::json!({ "Width": 200, "Height": 150 })
        }]
    );
}

/// Ported: "clipboard formats: Edit and Remove need a selection; Add opens the form"
/// Covers: [S-SET-01]
#[test]
fn the_clipboard_formats_page_disables_edit_and_remove_without_a_selection() {
    let h = harness(rig("clipboard-formats"));
    // Edit and Remove are disabled, Add is not
    for id in ["s-format-edit", "s-format-remove"] {
        assert!(
            h.get_by(|n| n.author_id() == Some(id))
                .accesskit_node()
                .is_disabled(),
            "{id}"
        );
    }
    assert!(
        !h.get_by(|n| n.author_id() == Some("s-format-add"))
            .accesskit_node()
            .is_disabled()
    );
}

/// Ported: "Paths: the empty personal folder previews the folder in use"
/// Covers: [S-SET-01]
#[test]
fn the_paths_page_previews_the_personal_and_the_screenshots_folder() {
    let h = harness(rig("paths"));
    assert!(
        h.query_by(|n| n.author_id() == Some("s-personal-folder-preview"))
            .is_some()
    );
    assert!(
        h.query_by(|n| n.author_id() == Some("s-screenshots-folder-preview"))
            .is_some()
    );
}

/// A page panel that draws one button and reports it.
struct FakePanel;

impl sx_shell::panels::PagePanel for FakePanel {
    fn show(
        &self,
        ui: &mut egui::Ui,
        _: &Theme,
        _: &I18n,
        _: &sx_kernel::ReadView,
    ) -> Vec<sx_shell::panels::PanelEvent> {
        let response = ui.button("panel button");
        sx_ui_kit::a11y::annotate(ui.ctx(), &response, "s-fake-panel");
        // A press is a command of the panel's feature
        response
            .clicked()
            .then(|| sx_shell::panels::PanelEvent::Run {
                id: "permissions.refresh".to_owned(),
                params: serde_json::json!({}),
            })
            .into_iter()
            .collect()
    }

    fn action(
        &self,
        ui: &mut egui::Ui,
        _: &Theme,
        _: &I18n,
        _: &sx_kernel::ReadView,
    ) -> Vec<sx_shell::panels::PanelEvent> {
        // The panel's heading button: a press is a command too
        let response = ui.button("panel action");
        sx_ui_kit::a11y::annotate(ui.ctx(), &response, "s-fake-panel-action");
        response
            .clicked()
            .then(|| sx_shell::panels::PanelEvent::Run {
                id: "permissions.refresh".to_owned(),
                params: serde_json::json!({}),
            })
            .into_iter()
            .collect()
    }
}

/// Draws one page with or without the checklist panel.
fn panel_harness(selected: &str, with_panel: bool) -> Harness<'static, Rig> {
    // The harness draws the settings page for `selected`, passing the fake panel only when asked
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 640.0))
        .build_ui_state(
            move |ui, rig: &mut Rig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let pages = application_pages();
                let view = sx_kernel::ReadView::default();
                let draw = Draw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    pages: &pages,
                    config: &rig.config,
                    features: &all_supported,
                    platform: "macos",
                    selected: &rig.selected,
                    restart_required: false,
                    editors: &sx_feature_settings::ui::render_editors::EditorsView {
                        checklist: with_panel.then_some(
                            sx_feature_settings::ui::render_editors::ChecklistHook {
                                panel: &FakePanel,
                                view: &view,
                            },
                        ),
                        personal: "",
                        integrations: &[],
                        integration_error: "",
                        formats: &sx_feature_settings::ui::editors::FormatsEditor::default(),
                    },
                };
                let actions = show_settings(ui, &draw);
                rig.actions.borrow_mut().extend(actions);
            },
            rig(selected),
        );
    h.run();
    h
}

/// Covers: [UI-S-04-40] every card is a named group of the window (`$TS` `card-<id>`): the Checklist card holds the panel's body
/// inside its 1 px border and 16 px padding, which is what the old picture `s-new-02` is cut to
#[test]
fn a_card_of_a_page_is_a_node_around_its_content() {
    // The checklist page with the panel drawn inside its card
    let h = panel_harness("checklist", true);
    let card = h.get_by(|n| n.author_id() == Some("s-card-checklist")).rect();
    let body = h.get_by(|n| n.author_id() == Some("s-fake-panel")).rect();
    assert!(card.contains_rect(body), "{card:?} does not hold {body:?}");
    let inset = body.left() - card.left();
    assert!(
        (16.0..=18.0).contains(&inset),
        "the body sits {inset} inside the card"
    );
}

/// Covers: [S-NEW-02]
#[test]
fn the_checklist_page_draws_the_hosts_panel_and_passes_its_events_on() {
    // The checklist page shows the panel; a press becomes an action the window turns into a command
    let mut h = panel_harness("checklist", true);
    h.get_by(|n| n.author_id() == Some("s-fake-panel")).click();
    h.run();
    let actions = h.state().actions.borrow().clone();
    assert!(matches!(actions.as_slice(), [Action::Panel(_)]));
    // Without a panel the page keeps its note
    let none = panel_harness("checklist", false);
    assert!(none.query_by(|n| n.author_id() == Some("s-fake-panel")).is_none());
    // Other pages never draw it
    let other = panel_harness("general", true);
    assert!(
        other
            .query_by(|n| n.author_id() == Some("s-fake-panel"))
            .is_none()
    );
}

/// Covers: [UI-S-04-22][UI-F-8-03][S-NEW-02] the panel's action is drawn in the Checklist card's heading, at the right end of the title's row
/// and level with it (old picture `s-set-01-checklist`: one "Checklist" title with the refresh icon at its right end, the intro below);
/// the body the panel draws comes under the heading, and a press of the action reaches the window as the panel's event
#[test]
fn the_panel_action_sits_in_the_checklist_cards_heading() {
    let mut h = panel_harness("checklist", true);
    let action = h.get_by(|n| n.author_id() == Some("s-fake-panel-action")).rect();
    let body = h.get_by(|n| n.author_id() == Some("s-fake-panel")).rect();
    // The headings of the page: the page title, then the card's (the last one above the body)
    let mut heads: Vec<egui::Rect> = h
        .query_all_by_role(egui::accesskit::Role::Heading)
        .map(|n| n.rect())
        .filter(|r| r.bottom() <= body.top())
        .collect();
    heads.sort_by(|a, b| a.top().total_cmp(&b.top()));
    assert_eq!(heads.len(), 2, "the page title and the card's heading: {heads:?}");
    let card = heads[1];
    // The action is level with the title, right of it, and the body is under both
    assert!(
        (card.center().y - action.center().y).abs() < 1.0,
        "heading {card:?}, action {action:?}"
    );
    assert!(
        action.left() > card.right(),
        "heading {card:?}, action {action:?}"
    );
    assert!(body.top() >= action.bottom(), "action {action:?}, body {body:?}");
    // The action is at the card's right end: the window is 900 px wide, the page ends 24 px before it and the card pads 14 px
    assert!(
        action.right() > 900.0 - 8.0 - 24.0 - 14.0 - 6.0,
        "action {action:?}"
    );
    // A press of the action is the panel's event, passed on as an action of the window
    h.get_by(|n| n.author_id() == Some("s-fake-panel-action")).click();
    h.run();
    let actions = h.state().actions.borrow().clone();
    assert!(matches!(actions.as_slice(), [Action::Panel(_)]), "{actions:?}");
}
