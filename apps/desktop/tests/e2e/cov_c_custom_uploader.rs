//! The coverage cases C of the custom uploader settings window of `$TS` `cov-c-custom-uploader.test.ts` (screen S-CU-01, F-CU-06):
//! every tab's section panel, the endpoint summary, the active-uploader selects of the Test tab, the guide link and the credentials
//! warning before an export.
//!
//! The file has the four `it` blocks of the `$TS` file, one test each. The `$TS` select is a native `<select>` with `option`
//! elements; the Rust select draws its rows as `<select id>-opt-<n>` after it is opened, so the cases open it first.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::custom_uploaders::{
    click, id, open_window, seed_library, text, tree, uploaders_file, wait_no_node, wait_node, wait_text,
};
use sx_e2e_client::destinations::{ids_with, node, opened_link, text_of};
use sx_e2e_client::editor::answer_dialog;
use sx_e2e_client::harness::wait_for;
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

/// A custom uploader posting to the mock host (`$TS` `uploader`).
fn uploader(server_url: &str, name: &str) -> Value {
    json!({
        "Version": "21.0.0", "Name": name, "DestinationType": "ImageUploader, TextUploader", "RequestMethod": "POST",
        "RequestURL": format!("{server_url}/upload"), "Body": "MultipartFormData", "FileFormName": "file",
        "URL": "{json:link}",
    })
}

/// Seeds the library, opens the window from the main navigation and shows the first uploader in the editor (`$TS` `openWith`).
fn open_with(s: &mut Session, items: &[Value]) -> Result<Value, String> {
    seed_library(&mut s.client, items)?;
    open_window(&mut s.client)?;
    // The row exists once the list is drawn; the editor shows the uploader that is picked
    wait_node(&mut s.client, &id("item-0"))?;
    click(&mut s.client, &id("item-0"))?;
    click(&mut s.client, &id("tab-overview"))?;
    tree(&mut s.client)
}

/// Covers: [S-CU-01][F-CU-06] each tab shows its own section panel and the Overview summarizes the endpoint
/// Ported: $TS cov-c-custom-uploader.test.ts:45
#[test]
fn each_tab_shows_its_own_section_panel_and_the_overview_summarizes_the_endpoint() {
    run_test(&APP, &options(), "cov_c_custom_uploader", "sections", |s| {
        let url = s.server.url();
        let page = open_with(s, &[uploader(&url, "Mock host")])?;
        // 1. Overview is first and its endpoint line shows the method and URL
        assert!(
            node(&page, &id("section-overview")).is_some(),
            "the Overview panel is not drawn"
        );
        let summary = text_of(&page, &id("endpoint-summary")).unwrap_or_default();
        assert!(
            summary.contains(&format!("POST {url}/upload")),
            "the endpoint summary is {summary:?}"
        );
        // 2. Each other tab replaces the panel with its own
        for tab in ["request", "body", "response", "test"] {
            click(&mut s.client, &id(&format!("tab-{tab}")))?;
            wait_node(&mut s.client, &id(&format!("section-{tab}")))?;
            // Only one section is in the page at a time
            wait_no_node(&mut s.client, &id("section-overview"))?;
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-CU-01][F-CU-06] the Test tab lists a select per destination type holding the library's uploaders
/// Ported: $TS cov-c-custom-uploader.test.ts:62
#[test]
fn the_test_tab_lists_a_select_per_destination_type_holding_the_librarys_uploaders() {
    run_test(&APP, &options(), "cov_c_custom_uploader", "test-selects", |s| {
        let url = s.server.url();
        open_with(s, &[uploader(&url, "First host"), uploader(&url, "Second host")])?;
        click(&mut s.client, &id("tab-test"))?;
        // 1. The image select offers both uploaders and shows the first
        let select = id("test-select-imageuploader");
        wait_node(&mut s.client, &select)?;
        assert_eq!(text(&mut s.client, &select)?, "First host");
        click(&mut s.client, &select)?;
        wait_node(&mut s.client, &format!("{select}-opt-1"))?;
        let rows = ids_with(&tree(&mut s.client)?, &format!("{select}-opt-"));
        assert_eq!(rows.len(), 2, "the select offers {rows:?}");
        let labels: Vec<String> = ["0", "1"]
            .iter()
            .map(|n| {
                text_of(
                    &tree(&mut s.client).unwrap_or_default(),
                    &format!("{select}-opt-{n}"),
                )
                .unwrap_or_default()
            })
            .collect();
        assert_eq!(labels, vec!["First host", "Second host"]);
        // 2. Choosing the second makes it the active image uploader and the choice stays
        click(&mut s.client, &format!("{select}-opt-1"))?;
        wait_text(&mut s.client, &select, "Second host")?;
        wait_for(Duration::from_secs(15), "the choice is saved", || {
            let saved: Value = serde_json::from_str(&uploaders_file(&s.personal_folder)).ok()?;
            (saved["CustomImageUploaderSelected"] == json!(1)).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-CU-01][F-CU-06] the guide button opens the custom uploader documentation in the browser
/// Ported: $TS cov-c-custom-uploader.test.ts:77
#[test]
fn the_guide_button_opens_the_custom_uploader_documentation_in_the_browser() {
    run_test(&APP, &options(), "cov_c_custom_uploader", "guide", |s| {
        let url = s.server.url();
        open_with(s, &[uploader(&url, "Mock host")])?;
        // 1. The guide button next to the library title asks the launcher (the fake records it instead of starting a browser)
        click(&mut s.client, &id("guide"))?;
        // 2. The documentation URL was requested
        let opened = opened_link(&mut s.client, "custom-uploader")?;
        assert!(opened.contains("custom-uploader"), "the link is {opened}");
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-CU-01][F-CU-06] exporting a uploader that holds a credential opens the confirmation dialog; Cancel closes it
/// Ported: $TS cov-c-custom-uploader.test.ts:95
#[test]
fn exporting_a_uploader_that_holds_a_credential_opens_the_confirmation_dialog_cancel_closes_it() {
    run_test(&APP, &options(), "cov_c_custom_uploader", "credentials", |s| {
        // 1. Import a .sxcu with an Authorization header so the library holds a credential
        seed_library(&mut s.client, &[])?;
        open_window(&mut s.client)?;
        let folder: PathBuf = s.personal_folder.join("cu-scratch").join("cov");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("out")).expect("the scratch folder");
        let sxcu = folder.join("Secret.sxcu");
        std::fs::write(
            &sxcu,
            json!({ "Version": "21.0.0", "Name": "Secret", "DestinationType": "ImageUploader",
                "RequestURL": "https://s.example.com/up", "Body": "MultipartFormData", "FileFormName": "f",
                "Headers": { "Authorization": "******" } })
            .to_string(),
        )
        .expect("the .sxcu file");
        answer_dialog(&mut s.client, "open", Some(&sxcu))?;
        click(&mut s.client, &id("import"))?;
        wait_node(&mut s.client, &id("item-0"))?;
        // 2. Export all asks first, in a titled dialog with the warning text
        click(&mut s.client, &id("export-all"))?;
        wait_node(&mut s.client, &id("secrets-dialog"))?;
        assert!(
            text(&mut s.client, &id("secrets-message"))?.contains("will contain credentials"),
            "the warning names the credentials"
        );
        // 3. Cancel closes the dialog
        click(&mut s.client, &id("secrets-cancel"))?;
        wait_no_node(&mut s.client, &id("secrets-dialog"))?;
        Ok(())
    })
    .unwrap();
}
