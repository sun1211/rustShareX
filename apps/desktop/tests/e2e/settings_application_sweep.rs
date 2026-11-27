//! The application settings sweep of `$TS` `settings-application-sweep.test.ts` (B-21, card R5-21): every page of the
//! application settings window is opened, each control's state is compared with the page model, every editable control
//! is changed, saved and put back (`settings_sweep.rs`).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{read_application_config, wait_for, when_idle};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

#[path = "settings_sweep.rs"]
mod settings_sweep;
use settings_sweep::{
    APPLICATION, goto_page, materialise_config, open_window, reveal, sweep_page, type_text,
};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// One sweep test per page of the application settings window.
macro_rules! page_sweep {
    ($name:ident, $page:literal) => {
        /// Covers: [P3-32][S-SET-01][F-UI-18] every control's state, and every change saves to ApplicationConfig.json and reverts
        #[test]
        fn $name() {
            run_test(&APP, &options(), "settings_application_sweep", $page, |s| {
                // 1. The saved file holds every default, then the window opens on the page
                materialise_config(s)?;
                open_window(s, &APPLICATION)?;
                let page = sx_feature_settings::ui::application_pages()
                    .into_iter()
                    .find(|p| p.id == $page)
                    .ok_or("page not in the model")?;
                // 2. The sweep finds no difference from the model and every change saves and reverts
                let report = sweep_page(s, &APPLICATION, &page)?;
                assert!(report.problems.is_empty(), "{:#?}", report);
                Ok(())
            })
            .unwrap();
        }
    };
}

page_sweep!(page_general, "general");
page_sweep!(page_theme, "theme");
page_sweep!(page_integration, "integration");
page_sweep!(page_paths, "paths");
page_sweep!(page_settings, "settings");
page_sweep!(page_main_window, "main-window");
page_sweep!(page_clipboard_formats, "clipboard-formats");
page_sweep!(page_upload, "upload");
page_sweep!(page_history, "history");
page_sweep!(page_print, "print");
page_sweep!(page_proxy, "proxy");
page_sweep!(page_advanced, "advanced");
page_sweep!(page_checklist, "checklist");

/// Covers: [S-SET-01][F-SET-13] the proxy password is a secret: typing it never writes it to ApplicationConfig.json
#[test]
fn the_proxy_password_is_a_secret_typing_it_never_writes_it_to_application_config_json() {
    run_test(
        &APP,
        &options(),
        "settings_application_sweep",
        "proxy-secret",
        |s| {
            materialise_config(s)?;
            open_window(s, &APPLICATION)?;
            goto_page(s, &APPLICATION, "proxy")?;
            // 1. Manual proxy: pick the method, then type a password and a host
            s.client.call(
                "ui.clickId",
                json!({ "id": "s-control-proxymethod", "viewport": "settings" }),
            )?;
            s.client.settle(Duration::from_secs(5))?;
            s.client.call(
                "ui.clickId",
                json!({ "id": "s-control-proxymethod-opt-1", "viewport": "settings" }),
            )?;
            s.client.settle(Duration::from_secs(5))?;
            reveal(s, &APPLICATION, "s-control-proxypassword")?;
            type_text(s, &APPLICATION, "s-control-proxypassword", "e2e-secret-pw")?;
            reveal(s, &APPLICATION, "s-control-proxyhost")?;
            type_text(s, &APPLICATION, "s-control-proxyhost", "proxy.e2e")?;
            // 2. The host is saved; the password never reaches the file
            let folder = s.personal_folder.clone();
            wait_for(Duration::from_secs(15), "the host saved", || {
                let config = read_application_config(&folder).ok().flatten()?;
                (config["ProxySettings"]["Host"] == json!("proxy.e2e")).then_some(())
            })?;
            let text =
                std::fs::read_to_string(folder.join("ApplicationConfig.json")).map_err(|e| e.to_string())?;
            assert!(
                !text.contains("e2e-secret-pw"),
                "the password leaked into the file"
            );
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [S-SET-01][F-APP-06] Paths: the personal folder previews the folder in use; Browse… cancelled keeps it; Open… opens both folders
#[test]
#[ignore = "needs a native folder dialog answer hook and a shell-open log (R5-13 gap): B-19 follow-up"]
fn paths_the_personal_folder_previews_the_folder_in_use_browse_cancelled_keeps_it_open_opens_both_folders() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SET-01][F-SET-14] Settings ▸ Export…: Settings and History choices; Export is disabled with neither
#[test]
fn settings_export_settings_and_history_choices_export_is_disabled_with_neither() {
    run_test(&APP, &options(), "settings_application_sweep", "export", |s| {
        open_window(s, &APPLICATION)?;
        goto_page(s, &APPLICATION, "settings")?;
        // 1. Export… opens the dialog in its own window
        reveal(s, &APPLICATION, "s-control-export")?;
        s.client.call(
            "ui.clickId",
            json!({ "id": "s-control-export", "viewport": "settings" }),
        )?;
        let dialog = wait_for(Duration::from_secs(10), "the backup dialog", || {
            s.client
                .inspect("backup-dialog")
                .ok()
                .filter(|t| settings_sweep::node(t, "s-backup-run").is_some())
        })?;
        when_idle(&mut s.client)?;
        // 2. Settings is on and History off at the start; Export is enabled
        assert_eq!(
            settings_sweep::node(&dialog, "s-backup-settings").map(|n| n["toggled"].clone()),
            Some(json!("True"))
        );
        assert_eq!(
            settings_sweep::node(&dialog, "s-backup-history").map(|n| n["toggled"].clone()),
            Some(json!("False"))
        );
        // 3. Neither chosen: Export is disabled
        s.client.call(
            "ui.clickId",
            json!({ "id": "s-backup-settings", "viewport": "backup-dialog" }),
        )?;
        s.client.settle(Duration::from_secs(5))?;
        let none = s.client.inspect("backup-dialog")?;
        assert_eq!(
            settings_sweep::node(&none, "s-backup-run").map(|n| n["enabled"].clone()),
            Some(json!(false))
        );
        // 4. History alone enables it again
        s.client.call(
            "ui.clickId",
            json!({ "id": "s-backup-history", "viewport": "backup-dialog" }),
        )?;
        s.client.settle(Duration::from_secs(5))?;
        let history = s.client.inspect("backup-dialog")?;
        assert_eq!(
            settings_sweep::node(&history, "s-backup-run").map(|n| n["enabled"].clone()),
            Some(json!(true))
        );
        s.client.call(
            "ui.clickId",
            json!({ "id": "s-backup-close", "viewport": "backup-dialog" }),
        )?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-01][F-UPD-04] General ▸ Install dev build… is shown and enabled (it checks the Dev channel; not clicked: network)
#[test]
fn general_install_dev_build_is_shown_and_enabled() {
    run_test(
        &APP,
        &options(),
        "settings_application_sweep",
        "install-dev",
        |s| {
            open_window(s, &APPLICATION)?;
            goto_page(s, &APPLICATION, "general")?;
            reveal(s, &APPLICATION, "s-control-installdevbuild")?;
            // The button is drawn and enabled
            let tree = s.client.inspect("settings")?;
            let button = settings_sweep::node(&tree, "s-control-installdevbuild")
                .ok_or("no Install dev build button")?;
            assert_eq!(button["enabled"], json!(true), "{button}");
            Ok(())
        },
    )
    .unwrap();
}
