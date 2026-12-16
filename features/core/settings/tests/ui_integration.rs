//! The Integration page of the application settings (S-SET-01, F-INT-05): the rows of the old page with the store buttons of the
//! browser rows. Ported from `$TS packages/ui-dom/test/integrations-editor.test.tsx`; the labels, ids and URLs below are written
//! from `$TS packages/core/src/features/integration/model.ts` and `integrations-editor.tsx`, not from the Rust catalog.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::cell::RefCell;
use sx_config::codec::default_value;
use sx_feature_settings::SETTINGS_EN;
use sx_feature_settings::ui::editors::{FormatsEditor, IntegrationRow, IntegrationState};
use sx_feature_settings::ui::events::Action;
use sx_feature_settings::ui::model::Support;
use sx_feature_settings::ui::pages::application_pages;
use sx_feature_settings::ui::render::{Draw, show_settings};
use sx_feature_settings::ui::render_editors::EditorsView;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_sharex_json::Value;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// Every feature supported.
fn all_supported(_: &str) -> Support {
    Support::Yes
}

/// What a window test draws and reports.
struct Rig {
    config: Value,
    rows: Vec<IntegrationRow>,
    i18n: I18n,
    theme: Theme,
    actions: RefCell<Vec<Action>>,
}

/// One row of the page.
fn row(id: &str, on: bool) -> IntegrationRow {
    IntegrationRow {
        id: id.to_owned(),
        // An integration that is on reads Enabled
        state: if on {
            IntegrationState::Enabled
        } else {
            IntegrationState::Disabled
        },
        on,
        toggleable: true,
    }
}

/// The Integration page over `rows`.
fn harness(rows: Vec<IntegrationRow>) -> Harness<'static, Rig> {
    let mut i18n = I18n::new();
    // The kernel and the settings catalogs
    for (feature, ftl) in [("kernel", KERNEL_EN), ("settings", SETTINGS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    let rig = Rig {
        config: default_value("ApplicationConfig").unwrap(),
        rows,
        i18n,
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        actions: RefCell::new(Vec::new()),
    };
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
                    platform: "macos",
                    selected: "integration",
                    restart_required: false,
                    editors: &EditorsView {
                        checklist: None,
                        personal: "",
                        integrations: &rig.rows,
                        integration_error: "",
                        formats: &FormatsEditor::default(),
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

/// Whether the page draws a widget with this id.
fn has(h: &Harness<'static, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

/// The rows of the old Integration page on macOS: Start ShareX, Chrome, Firefox (`model.ts` `platforms`).
fn mac_rows(chrome: bool, firefox: bool) -> Vec<IntegrationRow> {
    vec![
        row("startup", true),
        row("chrome", chrome),
        row("firefox", firefox),
    ]
}

/// Covers: [UI-F-9-01][S-SET-01][F-INT-05] the rows of the old page: the three labels, and a store button on the two browser rows only
#[test]
fn the_page_lists_the_old_rows_and_the_browser_rows_have_a_store_button() {
    let h = harness(mac_rows(false, false));
    // The labels of `$TS model.ts` and the two store buttons of `integrations-editor.tsx`
    for text in [
        "Start ShareX when the computer starts",
        "Enable Chrome extension support",
        "Enable Firefox addon support",
        "Install ShareX Chrome extension…",
        "Install ShareX Firefox addon…",
    ] {
        assert!(h.query_all_by_label(text).count() > 0, "{text}");
    }
    // The browser rows have the button, the start-up row does not
    assert!(has(&h, "s-integration-chrome-store"));
    assert!(has(&h, "s-integration-firefox-store"));
    assert!(!has(&h, "s-integration-startup-store"));
}

/// Covers: [UI-F-9-02][S-SET-01] a store button is off until its integration is on and then opens the store page of `$TS`
/// (`integrations-editor.tsx` `BROWSER_STORES`)
#[test]
fn a_store_button_opens_its_page_once_the_integration_is_on() {
    // Off: both buttons are disabled and a press reports nothing
    let mut off = harness(mac_rows(false, false));
    let chrome = off.get_by(|n| n.author_id() == Some("s-integration-chrome-store"));
    assert!(chrome.accesskit_node().is_disabled());
    chrome.click();
    off.run();
    assert!(off.state().actions.borrow().is_empty());
    // On: a press asks the window to open the store page
    let mut on = harness(mac_rows(true, true));
    // Each store button with its page
    for (id, url) in [
        (
            "s-integration-chrome-store",
            "https://chrome.google.com/webstore/detail/sharex/nlkoigbdolhchiicbonbihbphgamnaoc",
        ),
        (
            "s-integration-firefox-store",
            "https://addons.mozilla.org/en-US/firefox/addon/sharex/",
        ),
    ] {
        let button = on.get_by(|n| n.author_id() == Some(id));
        assert!(!button.accesskit_node().is_disabled(), "{id}");
        button.click();
        on.run();
        let actions = on.state().actions.borrow().clone();
        assert_eq!(actions.last(), Some(&Action::OpenUrl(url)), "{id}");
    }
}

/// Covers: [UI-F-9-03][S-SET-01] every row of the `$TS` table has its label (Windows rows included), in the words of `model.ts`
#[test]
fn every_integration_of_the_table_has_the_old_label() {
    let ids = [
        ("startup", "Start ShareX when the computer starts"),
        (
            "shell-upload",
            "Show \u{201c}Upload with ShareX\u{201d} in the file manager context menu",
        ),
        (
            "shell-edit",
            "Show \u{201c}Edit with ShareX\u{201d} in the file manager context menu",
        ),
        ("send-to", "Show ShareX in the \u{201c}Send to\u{201d} menu"),
        ("file-type-sxcu", "Open .sxcu custom uploader files with ShareX"),
        ("file-type-sxie", "Open .sxie image effect files with ShareX"),
        ("chrome", "Enable Chrome extension support"),
        ("firefox", "Enable Firefox addon support"),
    ];
    let h = harness(ids.iter().map(|(id, _)| row(id, false)).collect());
    // Each label is drawn next to its switch
    for (id, label) in ids {
        assert!(h.query_all_by_label(label).count() > 0, "{id}: {label}");
    }
}

/// Covers: [UI-S-04-14][S-SET-01] the rows of the old page are 8 px apart and the lines inside a row (switch, store button) 4 px apart
/// (`$TS integrations-editor.tsx`: the page is `.v`, a row is `.v.g4`; measured in the old picture `s-set-01-integration`: switch rows 26 px apart,
/// switch to its button 5 px, button to the next switch 9 px, each 1 px more than the gap because the switch's line is 18 px high around a 16 px box)
#[test]
fn the_rows_are_8_px_apart_and_the_lines_inside_a_row_4_px() {
    let h = harness(mac_rows(true, true));
    let rect = |id: &'static str| h.get_by(move |n| n.author_id() == Some(id)).rect();
    let (startup, chrome, chrome_button, firefox, firefox_button) = (
        rect("s-integration-startup-toggle"),
        rect("s-integration-chrome-toggle"),
        rect("s-integration-chrome-store"),
        rect("s-integration-firefox-toggle"),
        rect("s-integration-firefox-store"),
    );
    // Between two rows: 8 px; inside a row: 4 px
    assert_eq!(
        chrome.top() - startup.bottom(),
        8.0,
        "{startup:?} then {chrome:?}"
    );
    assert_eq!(
        chrome_button.top() - chrome.bottom(),
        4.0,
        "{chrome:?} then {chrome_button:?}"
    );
    assert_eq!(
        firefox.top() - chrome_button.bottom(),
        8.0,
        "{chrome_button:?} then {firefox:?}"
    );
    assert_eq!(
        firefox_button.top() - firefox.bottom(),
        4.0,
        "{firefox:?} then {firefox_button:?}"
    );
}
