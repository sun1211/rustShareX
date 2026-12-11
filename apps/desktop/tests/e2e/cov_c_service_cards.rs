//! The coverage cases C of the destination cards of `$TS` `cov-c-service-cards.test.ts` (B-21, card R5-21; screen S-DEST-01):
//! the cards of ImageShack, Pastebin, Paste.ee, puush, the Imgur and Pushbullet pickers, MEGA and Amazon S3 are opened from the
//! destination settings window and every button, field and status is used against the mock provider host.
//!
//! Differences from `$TS`, all of the window and not of the behaviour: a status line is read from its text ("Logged in",
//! "Not logged in", "API key retrieved") because the Rust window draws the state as a glyph and a label, not as a `data-ok`
//! attribute; a combo is read from the value of its closed box and the `-opt-<n>` rows of its popup.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::destinations::{
    click, config_view, enabled, ids_with, node, open_page, opened_link, patch_uploaders, text_of, tree,
    type_into, wait_node, wait_text,
};
use sx_e2e_client::harness::wait_for;
use sx_e2e_client::mock_http::MockReply;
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

/// The text of a node of the window right now.
fn shown(s: &mut Session, id: &str) -> Result<Option<String>, String> {
    Ok(text_of(&tree(&mut s.client)?, id))
}

/// The labels of the rows of a combo's popup, top to bottom; the popup is closed again.
fn combo_options(s: &mut Session, combo: &str) -> Result<Vec<String>, String> {
    click(&mut s.client, combo)?;
    let tree = tree(&mut s.client)?;
    // The rows are the nodes `<combo>-opt-<n>`, sorted by their position in the popup
    let mut rows: Vec<(f64, String)> = ids_with(&tree, &format!("{combo}-opt-"))
        .iter()
        .filter_map(|id| {
            let found = node(&tree, id)?;
            Some((found["bounds"][1].as_f64()?, found["label"].as_str()?.to_owned()))
        })
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Escape closes the popup without picking
    s.client.call(
        "ui.key",
        json!({ "key": "Escape", "viewport": "destination-settings" }),
    )?;
    s.client.settle(Duration::from_secs(5))?;
    Ok(rows.into_iter().map(|r| r.1).collect())
}

/// Covers: [S-DEST-01][F-DST-009][F-DST-002] ImageShack: Log in needs both credentials, a refused login shows the message, the profile link opens
/// Ported: $TS cov-c-service-cards.test.ts:35
#[test]
fn image_shack_log_in_needs_both_credentials_a_refused_login_shows_the_message_the_profile_link_opens() {
    run_test(&APP, &options(), "cov_c_service_cards", "imageshack", |s| {
        // Scenario: credentials saved, the host answers without a token
        patch_uploaders(
            &mut s.client,
            &json!({ "ImageShackSettings": { "Username": "me", "Password": "pw", "Auth_token": "" } }),
        )?;
        s.server.reply(
            "POST /__host/api.imageshack.com/v2/user/login",
            reply(401, r#"{"success":false,"error":{"error_message":"Bad login"}}"#),
        );
        let page = open_page(&mut s.client, "imageshack")?;
        // 1. The card and its buttons exist; both credentials are saved, so Log in and the profile link are enabled
        assert!(
            node(&page, "s-dest-card-imageshack-service").is_some(),
            "no ImageShack card"
        );
        assert_eq!(enabled(&page, "s-dest-service-login-imageshack"), Some(true));
        assert_eq!(enabled(&page, "s-dest-service-profile-imageshack"), Some(true));
        // 2. A refused login keeps the status logged out and shows a message
        click(&mut s.client, "s-dest-service-login-imageshack")?;
        let page = wait_node(&mut s.client, "s-dest-service-message-imageshack")?;
        let message = text_of(&page, "s-dest-service-message-imageshack").unwrap_or_default();
        assert!(!message.is_empty(), "the refused login shows no message");
        assert_eq!(
            text_of(&page, "s-dest-service-status-imageshack").as_deref(),
            Some("Not logged in")
        );
        // 3. The profile link carries the user name
        click(&mut s.client, "s-dest-service-profile-imageshack")?;
        let target = opened_link(&mut s.client, "imageshack.com/user/me")?;
        assert!(target.contains("/user/me"), "{target}");
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-DEST-01][F-DST-009][F-DST-002] Pastebin card is the page card and Paste.ee shows Get user key that opens the authorization page
/// Ported: $TS cov-c-service-cards.test.ts:55
#[test]
fn pastebin_card_is_the_page_card_and_paste_ee_shows_get_user_key_that_opens_the_authorization_page() {
    run_test(&APP, &options(), "cov_c_service_cards", "pastebin", |s| {
        patch_uploaders(
            &mut s.client,
            &json!({ "PastebinSettings": { "Username": "", "Password": "" } }),
        )?;
        let page = open_page(&mut s.client, "pastebin")?;
        // 1. Pastebin without credentials: the card is there and Log in is disabled
        assert!(
            node(&page, "s-dest-card-pastebin-service").is_some(),
            "no Pastebin card"
        );
        assert_eq!(enabled(&page, "s-dest-service-login-pastebin"), Some(false));
        // 2. Paste.ee: the single button opens the authorization link
        let page = open_page(&mut s.client, "paste_ee")?;
        assert!(
            node(&page, "s-dest-card-pasteee-service").is_some(),
            "no Paste.ee card"
        );
        assert_eq!(enabled(&page, "s-dest-service-key-pasteee"), Some(true));
        click(&mut s.client, "s-dest-service-key-pasteee")?;
        let target = opened_link(&mut s.client, "paste.ee/account/api/authorize")?;
        assert!(target.contains("paste.ee"), "{target}");
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-DEST-01][F-DST-009] email and password fields enable Log in; a login without a key shows the failure text
/// Ported: $TS cov-c-service-cards.test.ts:73
#[test]
fn email_and_password_fields_enable_log_in_a_login_without_a_key_shows_the_failure_text() {
    run_test(&APP, &options(), "cov_c_service_cards", "puush-failure", |s| {
        // Scenario: puush answers without a key
        s.server.reply("POST /__host/puush.me/api/auth", reply(200, "-1"));
        let page = open_page(&mut s.client, "puush")?;
        assert!(
            node(&page, "s-dest-card-puush-service").is_some(),
            "no puush card"
        );
        // 1. Log in stays disabled until both fields are filled
        assert_eq!(enabled(&page, "s-dest-service-login-puush"), Some(false));
        type_into(&mut s.client, "s-dest-service-email-puush", "me@example.org")?;
        assert_eq!(
            enabled(&tree(&mut s.client)?, "s-dest-service-login-puush"),
            Some(false)
        );
        type_into(&mut s.client, "s-dest-service-password-puush", "secret")?;
        let page = tree(&mut s.client)?;
        // The password box is a masked box, like a `type="password"` input
        assert_eq!(
            node(&page, "s-dest-service-password-puush").map(|n| n["role"].clone()),
            Some(json!("PasswordInput"))
        );
        assert_eq!(enabled(&page, "s-dest-service-login-puush"), Some(true));
        // 2. The refused login says so on the status line
        click(&mut s.client, "s-dest-service-login-puush")?;
        wait_for(Duration::from_secs(15), "the login failed text", || {
            let text = shown(s, "s-dest-service-status-puush").ok()??;
            text.contains("failed").then_some(text)
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-DEST-01][F-DST-009] a successful login stores the key, reports it and clears the password field
/// Ported: $TS cov-c-service-cards.test.ts:91
#[test]
fn a_successful_login_stores_the_key_reports_it_and_clears_the_password_field() {
    run_test(&APP, &options(), "cov_c_service_cards", "puush-success", |s| {
        // Scenario: puush answers with an API key
        s.server
            .reply("POST /__host/puush.me/api/auth", reply(200, "0,apikey123,,0"));
        open_page(&mut s.client, "puush")?;
        type_into(&mut s.client, "s-dest-service-email-puush", "me@example.org")?;
        type_into(&mut s.client, "s-dest-service-password-puush", "secret")?;
        click(&mut s.client, "s-dest-service-login-puush")?;
        // 1. The key was retrieved and the status says so
        let page = wait_text(&mut s.client, "s-dest-service-status-puush", "API key retrieved")?;
        // 2. The key is stored in the settings (shown masked), the password never stays in the window
        assert_eq!(config_view(&mut s.client)?["PuushAPIKey"], json!("••••••••"));
        let password = node(&page, "s-dest-service-password-puush").and_then(|n| n["value"].as_str());
        assert_eq!(password.unwrap_or(""), "");
        assert_eq!(enabled(&page, "s-dest-service-login-puush"), Some(false));
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-DEST-01][F-DST-028] Pushbullet: the device picker lists the saved devices, picking saves the position, Refresh loads the list
/// Ported: $TS cov-c-service-cards.test.ts:104
#[test]
fn pushbullet_the_device_picker_lists_the_saved_devices_picking_saves_the_position_refresh_loads_the_list() {
    run_test(&APP, &options(), "cov_c_service_cards", "pushbullet", |s| {
        patch_uploaders(
            &mut s.client,
            &json!({ "PushbulletSettings": {
                "UserAPIKey": "pbk",
                "DeviceList": [{ "Key": "d1", "Name": "Phone" }, { "Key": "d2", "Name": "Tablet" }],
                "SelectedDevice": 0 } }),
        )?;
        s.server.reply(
            "GET /__host/api.pushbullet.com/v2/devices",
            reply(
                200,
                r#"{"devices":[{"iden":"d1","nickname":"Phone"},{"iden":"d2","nickname":"Tablet"},{"iden":"d3","nickname":"Watch"}]}"#,
            ),
        );
        let page = open_page(&mut s.client, "pushbullet")?;
        assert!(node(&page, "s-dest-card-pushbullet-service").is_some(), "no Pushbullet card");
        // 1. The picker lists both devices with the first selected
        let pick = "s-dest-service-pick-pushbullet";
        assert_eq!(combo_options(s, pick)?, vec!["Phone".to_owned(), "Tablet".to_owned()]);
        assert_eq!(text_of(&page, pick).as_deref(), Some("Phone"));
        // 2. Picking another device is stored: the position is saved and the box shows it
        click(&mut s.client, pick)?;
        click(&mut s.client, &format!("{pick}-opt-1"))?;
        wait_text(&mut s.client, pick, "Tablet")?;
        assert_eq!(
            config_view(&mut s.client)?["PushbulletSettings"]["SelectedDevice"],
            json!(1)
        );
        // 3. Refresh asks the service and the third device appears
        assert_eq!(enabled(&tree(&mut s.client)?, "s-dest-service-refresh-pushbullet"), Some(true));
        click(&mut s.client, "s-dest-service-refresh-pushbullet")?;
        wait_for(Duration::from_secs(15), "the refreshed devices", || {
            let view = config_view(&mut s.client).ok()?;
            (view["PushbulletSettings"]["DeviceList"].as_array().map(Vec::len) == Some(3)).then_some(())
        })?;
        assert_eq!(
            combo_options(s, pick)?,
            vec!["Phone".to_owned(), "Tablet".to_owned(), "Watch".to_owned()]
        );
        wait_text(&mut s.client, "s-dest-service-status-pushbullet", "3 device(s)")?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-DEST-01][F-DST-028] Imgur: without a connected account Refresh albums is disabled and the picker is empty
/// Ported: $TS cov-c-service-cards.test.ts:123
#[test]
fn imgur_without_a_connected_account_refresh_albums_is_disabled_and_the_picker_is_empty() {
    run_test(&APP, &options(), "cov_c_service_cards", "imgur", |s| {
        let page = open_page(&mut s.client, "imgur")?;
        assert!(
            node(&page, "s-dest-card-imgur-service").is_some(),
            "no Imgur albums card"
        );
        // The status line names the missing account; the picker has nothing to pick
        assert_eq!(enabled(&page, "s-dest-service-refresh-imgur"), Some(false));
        assert_eq!(enabled(&page, "s-dest-service-pick-imgur"), Some(false));
        assert!(
            text_of(&page, "s-dest-service-status-imgur")
                .unwrap_or_default()
                .contains("Connect Imgur account first")
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-DEST-01][F-DST-027] MEGA: Log in is disabled without credentials; Disconnect clears a saved session
/// Ported: $TS cov-c-service-cards.test.ts:134
#[test]
fn log_in_is_disabled_without_credentials_disconnect_clears_a_saved_session() {
    run_test(&APP, &options(), "cov_c_service_cards", "mega-logout", |s| {
        patch_uploaders(
            &mut s.client,
            &json!({ "MegaEmail": "", "MegaPassword": "", "MegaSessionID": "sid", "MegaMasterKey": "AAAAAAAAAAAAAAAAAAAAAA" }),
        )?;
        let page = open_page(&mut s.client, "mega")?;
        assert!(node(&page, "s-dest-card-mega-service").is_some(), "no MEGA card");
        // 1. Logged in by the saved session: Log in is disabled (no credentials), Disconnect is enabled
        wait_text(&mut s.client, "s-dest-service-status-mega", "Logged in")?;
        let page = tree(&mut s.client)?;
        assert_eq!(enabled(&page, "s-dest-service-login-mega"), Some(false));
        assert_eq!(enabled(&page, "s-dest-service-logout-mega"), Some(true));
        // 2. Disconnect logs out and disables itself
        click(&mut s.client, "s-dest-service-logout-mega")?;
        let page = wait_text(&mut s.client, "s-dest-service-status-mega", "Not logged in")?;
        assert_eq!(enabled(&page, "s-dest-service-logout-mega"), Some(false));
        // The session is gone from the settings too (a secret that is set shows as the mask)
        let view = config_view(&mut s.client)?;
        assert_eq!((&view["MegaSessionID"], &view["MegaMasterKey"]), (&json!(""), &json!("")));
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-DEST-01][F-DST-027] a refused login shows MEGA's message under the card
/// Ported: $TS cov-c-service-cards.test.ts:148
#[test]
fn a_refused_login_shows_mega_s_message_under_the_card() {
    run_test(&APP, &options(), "cov_c_service_cards", "mega-refused", |s| {
        patch_uploaders(
            &mut s.client,
            &json!({ "MegaEmail": "me@example.com", "MegaPassword": "pw", "MegaSessionID": "", "MegaMasterKey": "" }),
        )?;
        // The account version, then error -9 (not found)
        s.server.reply_sequence(
            "POST /__host/g.api.mega.co.nz/cs*",
            vec![reply(200, r#"[{"v":1}]"#), reply(200, "[-9]")],
        );
        open_page(&mut s.client, "mega")?;
        click(&mut s.client, "s-dest-service-login-mega")?;
        let page = wait_node(&mut s.client, "s-dest-service-message-mega")?;
        let message = text_of(&page, "s-dest-service-message-mega").unwrap_or_default();
        assert!(!message.is_empty(), "no message under the MEGA card");
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-DEST-01][F-DST-002] Amazon S3: shows the endpoint presets, the console links and the preview; a preset fills the endpoint
/// Ported: $TS cov-c-service-cards.test.ts:160
#[test]
fn shows_the_endpoint_presets_the_console_links_and_the_preview_a_preset_fills_the_endpoint() {
    run_test(&APP, &options(), "cov_c_service_cards", "amazons3", |s| {
        patch_uploaders(
            &mut s.client,
            &json!({ "AmazonS3Settings": { "Bucket": "shots", "ObjectPrefix": "ShareX", "Endpoint": "s3.amazonaws.com", "Region": "us-east-1" } }),
        )?;
        let page = open_page(&mut s.client, "amazons3")?;
        // 1. The card with its preset combo preselecting the current endpoint
        assert!(node(&page, "s-dest-card-amazons3-service").is_some(), "no Amazon S3 card");
        let presets = "s-dest-service-endpoint-amazons3";
        assert_eq!(text_of(&page, presets).as_deref(), Some("US East (N. Virginia)"));
        // The original lists "Custom" first and its 26 presets after it, in alphabetical order of region
        let labels = combo_options(s, presets)?;
        assert_eq!(labels.len(), 27);
        assert_eq!(labels.first().map(String::as_str), Some("Custom"));
        assert_eq!(labels.get(1).map(String::as_str), Some("Asia Pacific (Hong Kong)"));
        // 2. Another preset fills the endpoint and the region and changes the preview address
        click(&mut s.client, presets)?;
        click(&mut s.client, &format!("{presets}-opt-1"))?;
        wait_text(
            &mut s.client,
            "s-dest-control-amazons3-amazons3settings-endpoint",
            "s3.ap-east-1.amazonaws.com",
        )?;
        let page = tree(&mut s.client)?;
        assert_eq!(
            text_of(&page, "s-dest-control-amazons3-amazons3settings-region").as_deref(),
            Some("ap-east-1")
        );
        wait_for(Duration::from_secs(15), "the preview of the preset", || {
            let text = shown(s, "s-dest-service-preview-amazons3").ok()??;
            text.contains("s3.ap-east-1.amazonaws.com").then_some(())
        })?;
        // 3. Buckets and Storage classes open their pages
        click(&mut s.client, "s-dest-service-buckets-amazons3")?;
        opened_link(&mut s.client, "console.aws.amazon.com/s3")?;
        click(&mut s.client, "s-dest-service-classes-amazons3")?;
        opened_link(&mut s.client, "aws.amazon.com/s3/storage-classes")?;
        Ok(())
    })
    .unwrap();
}
