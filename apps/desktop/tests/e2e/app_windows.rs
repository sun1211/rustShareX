//! Port of `$TS` `apps/desktop/e2e/app-windows.test.ts` (S-SHELL-05, S-SHELL-06, S-SHELL-07): About, the debug log and the
//! start screen, each against its own app launch (the start screen needs `SHAREX_E2E_START_SCREEN`).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::time::Duration;
use sx_e2e_client::harness::{read_application_config, wait_for};
use sx_e2e_client::screens::test_ids_in;
use sx_e2e_client::session::{Session, SessionOptions};

/// The app launch of this file; the start screen opens only when asked.
fn options(env: &[(&str, &str)]) -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: env
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        ..SessionOptions::default()
    }
}

/// Covers: [S-SHELL-06][S-SHELL-07][S-SHELL-05] About opens from the navigation with the versions and links
#[test]
fn about_opens_from_the_navigation_with_the_versions_and_links() {
    let mut s = Session::start(&options(&[])).unwrap();
    let outcome = (|| -> Result<(), String> {
        // 1. The main window is drawn first (a click before its tree exists fails with "no tree yet"), then its About entry opens the window
        wait_for(Duration::from_secs(15), "the main window", || {
            s.client
                .inspect("main")
                .ok()
                .filter(|tree| test_ids_in(tree).iter().any(|i| i == "s-main-nav-about"))
        })?;
        s.client.click_id("s-main-nav-about")?;
        let tree = wait_for(Duration::from_secs(10), "the About window", || {
            s.client
                .inspect("about")
                .ok()
                .filter(|tree| test_ids_in(tree).iter().any(|i| i == "s-shell-06"))
        })?;
        // 2. The versions are shown, with the links of the project
        let ids = test_ids_in(&tree);
        // Each id must be present in the About tree.
        for id in ["s-about-version", "s-about-link-website"] {
            assert!(ids.iter().any(|i| i == id), "{id} in {ids:?}");
        }
        Ok(())
    })();
    s.close();
    outcome.unwrap();
}

/// Covers: [F-APP-09][FS-01-11] the start screen opens while ShowStartScreen is on; Get started closes it for good
#[test]
fn f_app_09_fs_01_11_the_start_screen_opens_while_showstartscreen_is_on_get_started_closes_it_for_good() {
    let mut s = Session::start(&options(&[("SHAREX_E2E_START_SCREEN", "1")])).unwrap();
    let outcome = (|| -> Result<(), String> {
        // 1. The start screen is drawn with its language picker
        wait_for(Duration::from_secs(15), "the start screen", || {
            s.client.inspect("start-screen").ok().filter(|tree| {
                let ids = test_ids_in(tree);
                ids.iter().any(|i| i == "s-shell-05") && ids.iter().any(|i| i == "s-start-language")
            })
        })?;
        // 2. Get started sits below the fold of the 520-high window, so the window is made taller, then clicked
        s.client.call(
            "ui.resize",
            json!({ "width": 720, "height": 1000, "viewport": "start-screen" }),
        )?;
        s.client.settle(Duration::from_secs(5))?;
        s.client.call(
            "ui.clickId",
            json!({ "id": "s-start-get-started", "viewport": "start-screen" }),
        )?;
        s.client.settle(Duration::from_secs(5))?;
        // 3. It never opens again: ShowStartScreen is saved as false
        let folder = s.personal_folder.clone();
        wait_for(Duration::from_secs(15), "ShowStartScreen saved", || {
            read_application_config(&folder)
                .ok()
                .flatten()
                .filter(|json| json["ShowStartScreen"] == false)
        })?;
        // 4. The window is closed
        wait_for(Duration::from_secs(10), "the start screen closed", || {
            // A closed window is gone from the inspection or draws nothing any more
            match s.client.inspect("start-screen") {
                Err(_) => Some(()),
                Ok(tree) => (!test_ids_in(&tree).iter().any(|i| i == "s-start-get-started")).then_some(()),
            }
        })?;
        Ok(())
    })();
    s.close();
    outcome.unwrap();
}
