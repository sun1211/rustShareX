//! The coverage cases C of the destination page editors of `$TS` `cov-c-destination-editors.test.ts` (B-21, card R7-16; screen
//! S-DEST-01): the folder browser of the Box page, the picked-folder reset, the account Refresh token button and the details of
//! a list item (FTP accounts) are used against the mock provider host.
//!
//! The file has four tests: the `$TS` file has four `it` blocks (the task note says three).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::destinations::{
    click, config_view, double_click, enabled, ids_with, node, open_page, patch_uploaders, text_of, tree,
    wait_no_node, wait_node,
};
use sx_e2e_client::harness::wait_for;
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::screens::texts_in;
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file: provider hosts answer from the mock host.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        mock_providers: true,
        ..SessionOptions::default()
    }
}

/// A scripted answer with a status and a text body.
fn reply(status: u16, body: &str) -> MockReply {
    MockReply {
        status,
        body: body.as_bytes().to_vec(),
        ..MockReply::default()
    }
}

/// The id base of the Box page's picked-folder control (`<page>-<member path>`).
const BOX: &str = "box-boxselectedfolder";

/// A connected Box account whose token is valid for an hour.
fn box_account() -> Value {
    json!({
        "Client_ID": "cid", "Client_Secret": "csec",
        "Token": { "access_token": "box-token", "refresh_token": "r", "expires_in": 3600, "token_type": "Bearer",
                   "ExpireDate": "2099-01-01T00:00:00Z" }
    })
}

/// A Box account without a token (earlier tests of the file leave theirs in the live settings).
fn disconnect_box(s: &mut Session) -> Result<(), String> {
    patch_uploaders(
        &mut s.client,
        &json!({ "BoxOAuth2Info": { "Client_ID": "", "Client_Secret": "",
                                    "Token": { "access_token": "", "refresh_token": "", "expires_in": 0 } } }),
    )
}

/// The ids of the folder rows of the Box browser and their labels, top to bottom.
fn folder_rows(s: &mut Session) -> Result<Vec<(String, String)>, String> {
    let tree = tree(&mut s.client)?;
    // A row is the node `s-dest-browser-item-<control>-<folder id>`; the rows are ordered by their top edge
    let mut rows: Vec<(f64, String, String)> = ids_with(&tree, &format!("s-dest-browser-item-{BOX}-"))
        .into_iter()
        .filter_map(|id| {
            let found = node(&tree, &id)?;
            let label = found["label"].as_str()?.to_owned();
            Some((found["bounds"][1].as_f64()?, id, label))
        })
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(rows.into_iter().map(|r| (r.1, r.2)).collect())
}

/// The labels of the folder rows.
fn folder_names(s: &mut Session) -> Result<Vec<String>, String> {
    Ok(folder_rows(s)?.into_iter().map(|r| r.1).collect())
}

/// Polls until the folder rows read `names`.
fn wait_folders(s: &mut Session, what: &str, names: &[&str]) -> Result<(), String> {
    wait_for(Duration::from_secs(15), what, || {
        let found = folder_names(s).ok()?;
        (found == names).then_some(())
    })
}

/// Whether the window shows exactly this text somewhere (the browser's status line is a plain label without an id).
fn shows_text(s: &mut Session, text: &str) -> Result<bool, String> {
    Ok(texts_in(&tree(&mut s.client)?).iter().any(|t| t == text))
}

/// Polls until the window shows exactly this text.
fn wait_shows(s: &mut Session, text: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(15), text, || {
        shows_text(s, text).ok().filter(|shown| *shown).map(|_| ())
    })
}

/// Covers: [S-DEST-01][F-DST-026] Box folder browser: Refresh lists the folders; a click picks one, Open folder goes in, Back and Root go up; Use root folder resets the pick
/// Ported: $TS cov-c-destination-editors.test.ts:39
#[test]
fn box_browser_refresh_lists_the_folders_a_click_picks_one_open_folder_goes_in_back_and_root_go_up_use_root_folder_resets_the_pick()
 {
    run_test(&APP, &options(), "cov_c_destination_editors", "box-browser", |s| {
        patch_uploaders(
            &mut s.client,
            &json!({ "BoxOAuth2Info": box_account(), "BoxSelectedFolder": { "type": "folder", "id": "0", "name": "Root" } }),
        )?;
        // Scenario: the root holds two folders and a file, folder f1 holds one folder
        s.server.reply(
            "GET /__host/api.box.com/2.0/folders/0/items*",
            reply(
                200,
                r#"{"entries":[{"type":"folder","id":"f1","name":"Shots"},{"type":"folder","id":"f2","name":"Docs"},{"type":"file","id":"x","name":"a.txt"}]}"#,
            ),
        );
        s.server.reply(
            "GET /__host/api.box.com/2.0/folders/f1/items*",
            reply(200, r#"{"entries":[{"type":"folder","id":"f3","name":"Deep"}]}"#),
        );
        let page = open_page(&mut s.client, "box")?;
        assert!(node(&page, &format!("s-dest-browser-{BOX}")).is_some(), "no folder browser");
        let (open, back, root) = (
            format!("s-dest-browser-open-{BOX}"),
            format!("s-dest-browser-back-{BOX}"),
            format!("s-dest-browser-root-{BOX}"),
        );
        // 1. Before a Refresh: the hint, Open/Back/Root disabled
        assert!(shows_text(s, "Select Refresh to load folders")?, "no Select Refresh hint");
        let page = tree(&mut s.client)?;
        assert_eq!(
            [enabled(&page, &open), enabled(&page, &back), enabled(&page, &root)],
            [Some(false), Some(false), Some(false)]
        );
        // 2. Refresh loads only the folders (the file is not offered)
        click(&mut s.client, &format!("s-dest-browser-refresh-{BOX}"))?;
        wait_shows(s, "2 folder(s)")?;
        assert_eq!(folder_names(s)?, vec!["Shots".to_owned(), "Docs".to_owned()]);
        // 3. Picking a folder highlights it and enables Open folder
        click(&mut s.client, &format!("s-dest-browser-item-{BOX}-f1"))?;
        assert_eq!(enabled(&tree(&mut s.client)?, &open), Some(true));
        // 4. Open folder goes into Shots: Back and Root enable and the child shows
        click(&mut s.client, &open)?;
        wait_folders(s, "the child folder", &["Deep"])?;
        let page = tree(&mut s.client)?;
        assert_eq!([enabled(&page, &back), enabled(&page, &root)], [Some(true), Some(true)]);
        // 5. Back returns to the root listing, and Root also disables Back again
        click(&mut s.client, &back)?;
        wait_shows(s, "2 folder(s)")?;
        assert_eq!(enabled(&tree(&mut s.client)?, &back), Some(false));
        // Root: open Shots again, then Root goes straight to the top and disables itself
        click(&mut s.client, &format!("s-dest-browser-item-{BOX}-f1"))?;
        click(&mut s.client, &open)?;
        wait_folders(s, "the child folder again", &["Deep"])?;
        click(&mut s.client, &root)?;
        wait_shows(s, "2 folder(s)")?;
        assert_eq!(enabled(&tree(&mut s.client)?, &root), Some(false));
        // 6. The picked folder shows by name; Use root folder resets it and disables itself
        let reset = format!("s-dest-folder-reset-{BOX}");
        assert_eq!(enabled(&tree(&mut s.client)?, &reset), Some(true));
        click(&mut s.client, &reset)?;
        wait_for(Duration::from_secs(15), "reset done", || {
            (enabled(&tree(&mut s.client).ok()?, &reset) == Some(false)).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-DEST-01][F-DST-026] a double click on a folder of the Box browser opens it (the dblclick step of the `$TS` browser case)
/// Ported: $TS cov-c-destination-editors.test.ts:39
///
/// Split from the browser test so that this gap (the Rust folder list has no double click) does not hide the other steps;
/// its name sorts after the browser test, which needs the untouched "Select Refresh" hint.
#[test]
fn box_browser_refresh_then_a_double_click_on_a_folder_opens_it() {
    run_test(&APP, &options(), "cov_c_destination_editors", "box-dblclick", |s| {
        patch_uploaders(&mut s.client, &json!({ "BoxOAuth2Info": box_account() }))?;
        // Scenario: the root holds two folders, folder f1 (the first row) holds one folder
        s.server.reply(
            "GET /__host/api.box.com/2.0/folders/0/items*",
            reply(
                200,
                r#"{"entries":[{"type":"folder","id":"f1","name":"Shots"},{"type":"folder","id":"f2","name":"Docs"}]}"#,
            ),
        );
        s.server.reply(
            "GET /__host/api.box.com/2.0/folders/f1/items*",
            reply(200, r#"{"entries":[{"type":"folder","id":"f3","name":"Deep"}]}"#),
        );
        open_page(&mut s.client, "box")?;
        click(&mut s.client, &format!("s-dest-browser-refresh-{BOX}"))?;
        wait_shows(s, "2 folder(s)")?;
        // A double click on the first folder opens it, with no Open folder press
        double_click(&mut s.client, &format!("s-dest-browser-item-{BOX}-f1"))?;
        wait_folders(s, "double click opens", &["Deep"])?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-DEST-01][F-DST-026] choosing another page and then Box again shows the folder browser in its initial state, not the listing of the earlier visit
/// Ported: new case ($TS mounts the editors of a page anew whenever the page is chosen: `go` of the Rust window clears the browsers)
///
/// Order: the name sorts after the two browser tests above and before the failed-listing test, and the test ends in the initial
/// state, so the "Select Refresh" hint the first browser test starts from is not hidden.
#[test]
fn box_browser_with_a_listing_choosing_another_page_and_coming_back_shows_the_initial_state() {
    run_test(&APP, &options(), "cov_c_destination_editors", "box-revisit", |s| {
        patch_uploaders(&mut s.client, &json!({ "BoxOAuth2Info": box_account() }))?;
        // Scenario: the root holds two folders
        s.server.reply(
            "GET /__host/api.box.com/2.0/folders/0/items*",
            reply(
                200,
                r#"{"entries":[{"type":"folder","id":"f1","name":"Shots"},{"type":"folder","id":"f2","name":"Docs"}]}"#,
            ),
        );
        open_page(&mut s.client, "box")?;
        // 1. Refresh lists the two folders
        click(&mut s.client, &format!("s-dest-browser-refresh-{BOX}"))?;
        wait_shows(s, "2 folder(s)")?;
        assert_eq!(folder_names(s)?, vec!["Shots".to_owned(), "Docs".to_owned()]);
        // 2. Another page, then Box again (each switch is awaited through the status card of the page)
        click(&mut s.client, "s-dest-nav-imgur")?;
        wait_node(&mut s.client, "s-dest-status-imgur")?;
        click(&mut s.client, "s-dest-nav-box")?;
        wait_node(&mut s.client, "s-dest-status-box")?;
        // 3. The initial state of the first browser test: the hint, no folder rows, Open/Back/Root disabled
        assert!(shows_text(s, "Select Refresh to load folders")?, "no Select Refresh hint");
        assert!(!shows_text(s, "2 folder(s)")?, "the earlier listing is still counted");
        assert_eq!(folder_names(s)?, Vec::<String>::new());
        let page = tree(&mut s.client)?;
        assert_eq!(
            [
                enabled(&page, &format!("s-dest-browser-open-{BOX}")),
                enabled(&page, &format!("s-dest-browser-back-{BOX}")),
                enabled(&page, &format!("s-dest-browser-root-{BOX}"))
            ],
            [Some(false), Some(false), Some(false)]
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-DEST-01][F-DST-026] a failed listing shows the message in the status line
/// Ported: $TS cov-c-destination-editors.test.ts:81
///
/// Order: this test must sort AFTER the browser test above. The window keeps the browser state of a page (the failure message
/// and the empty list) while the app runs and `app.reset` does not close it, so a failed listing left here would hide the
/// "Select Refresh" hint the browser test starts from. Cargo runs one file's tests in name order with one thread.
#[test]
fn box_browser_with_no_account_a_failed_listing_shows_the_message_in_the_status_line() {
    run_test(&APP, &options(), "cov_c_destination_editors", "box-failed", |s| {
        // Scenario: no connected account → the service answers that the account is needed
        disconnect_box(s)?;
        open_page(&mut s.client, "box")?;
        click(&mut s.client, &format!("s-dest-browser-refresh-{BOX}"))?;
        let status = format!("s-dest-browser-status-{BOX}");
        // The failure replaces the hint: a message with the reason is shown
        let page = wait_node(&mut s.client, &status)?;
        assert_eq!(
            text_of(&page, &status).as_deref(),
            Some("Connect the account first.")
        );
        assert!(
            !shows_text(s, "Select Refresh to load folders")?,
            "the hint is still shown"
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-DEST-02][F-DST-026] account Refresh token: is disabled while disconnected and asks the provider for a new token when connected
/// Ported: $TS cov-c-destination-editors.test.ts:92
#[test]
fn is_disabled_while_disconnected_and_asks_the_provider_for_a_new_token_when_connected() {
    run_test(
        &APP,
        &options(),
        "cov_c_destination_editors",
        "box-refresh",
        |s| {
            // Scenario: the provider hands out a new token
            s.server.reply(
            "POST /__host/www.box.com/api/oauth2/token",
            reply(
                200,
                r#"{"access_token":"box-new","refresh_token":"r2","expires_in":3600,"token_type":"Bearer"}"#,
            ),
        );
            disconnect_box(s)?;
            let refresh = "s-dest-account-refresh-box-boxoauth2info";
            let page = open_page(&mut s.client, "box")?;
            // 1. Disconnected: the button exists and is disabled
            assert_eq!(enabled(&page, refresh), Some(false));
            // 2. Connected (a saved token): enabled, and the click reaches the token endpoint
            patch_uploaders(&mut s.client, &json!({ "BoxOAuth2Info": box_account() }))?;
            wait_for(Duration::from_secs(15), "refresh enabled", || {
                (enabled(&tree(&mut s.client).ok()?, refresh) == Some(true)).then_some(())
            })?;
            click(&mut s.client, refresh)?;
            wait_for(Duration::from_secs(15), "token request", || {
                s.server
                    .received()
                    .iter()
                    .any(|r| r.url.starts_with("/__host/www.box.com/api/oauth2/token"))
                    .then_some(())
            })?;
            // The new token reached the settings: the account still reads as connected
            assert_eq!(
                config_view(&mut s.client)?["BoxOAuth2Info"]["connected"],
                json!(true)
            );
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [S-DEST-01][F-UP-24] list item details: selecting an FTP account shows its details; removing the last account hides them
/// Ported: $TS cov-c-destination-editors.test.ts:111
#[test]
fn selecting_an_ftp_account_shows_its_details_removing_the_last_account_hides_them() {
    run_test(
        &APP,
        &options(),
        "cov_c_destination_editors",
        "ftp-details",
        |s| {
            patch_uploaders(&mut s.client, &json!({ "FTPAccountList": [] }))?;
            open_page(&mut s.client, "ftp")?;
            click(&mut s.client, "s-dest-list-add-ftp-ftpaccountlist")?;
            click(&mut s.client, "s-dest-list-item-ftp-ftpaccountlist-0")?;
            // 1. The details of the selected account are rendered: one box per member of the account
            let details = "s-dest-control-ftp-ftpaccountlist-";
            let page = wait_node(&mut s.client, "s-dest-control-ftp-ftpaccountlist-name")?;
            assert!(
                ids_with(&page, details).len() > 1,
                "{:?}",
                ids_with(&page, details)
            );
            // 2. Without an account there are no details
            click(&mut s.client, "s-dest-list-remove-ftp-ftpaccountlist")?;
            wait_no_node(&mut s.client, "s-dest-control-ftp-ftpaccountlist-name")?;
            assert!(ids_with(&tree(&mut s.client)?, details).is_empty());
            Ok(())
        },
    )
    .unwrap();
}
