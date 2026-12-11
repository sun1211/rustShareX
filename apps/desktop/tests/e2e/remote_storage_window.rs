//! E2E: the remote storage browser opens on request and, with no account configured, says so instead of listing; and its
//! controls work against a real SFTP server (the machine's OpenSSH `sshd`, `sx_e2e_client::sftp_host`).
//! Ported from `$TS apps/desktop/e2e/remote-storage.test.ts` (open case) and `cov-b-remote-storage.test.ts` (controls case).

use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::destinations::{enabled, node, open_page, patch_uploaders, text_of};
use sx_e2e_client::editor::{click as click_in, fill};
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::pipeline::wait_for_dialog;
use sx_e2e_client::screens::{test_ids_in, texts_in};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};
use sx_e2e_client::sftp_host::SftpHost;
use sx_e2e_client::upload_suites::Checks;

static APP: FileSession = OnceLock::new();

/// The app of the SFTP cases: a browser that was opened without an account keeps showing that after an account is added (see
/// the reopen case), so the cases that browse a real server start their own app.
static SFTP_APP: FileSession = OnceLock::new();

/// The app with default settings: no FTP or S3 account.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Waits until the node `id` is drawn in the browser window.
fn find(s: &mut sx_e2e_client::session::Session, id: &str) -> Result<(), String> {
    // Poll the window's tree until the node shows up
    wait_for(Duration::from_secs(20), id, || {
        let tree = s.client.inspect("remote-storage").ok()?;
        tree["nodes"]
            .as_array()?
            .iter()
            .find(|n| n["id"].as_str() == Some(id))
            .map(|_| ())
    })
}

/// Covers: [F-T-31] the browser opens with its toolbar and, without an account, the empty text
#[test]
fn the_browser_opens_and_says_that_no_account_is_configured() {
    run_test(&APP, &options(), "remote_storage_window", "open", |s| {
        when_idle(&mut s.client)?;
        // The window command is what the Tools menu entry runs
        trigger_job(
            &mut s.client,
            "remote_storage.open_window",
            json!({ "open": true }),
        )?;
        find(s, "s-rs-upload")?;
        find(s, "s-rs-empty")
    })
    .unwrap();
}

/// The viewport of the browser window.
const BROWSER: &str = "remote-storage";

/// The browser's tree now.
fn browser_tree(s: &mut Session) -> Result<Value, String> {
    s.client.inspect(BROWSER)
}

/// Polls the browser until `ready` accepts its tree; the tree is returned.
fn wait_browser(s: &mut Session, what: &str, ready: impl Fn(&Value) -> bool) -> Result<Value, String> {
    wait_for(Duration::from_secs(20), what, || {
        let tree = s.client.inspect(BROWSER).ok()?;
        ready(&tree).then_some(tree)
    })
}

/// Whether the tree shows a node with exactly this text.
fn has_text(tree: &Value, text: &str) -> bool {
    texts_in(tree).iter().any(|t| t == text)
}

/// The number of the tree's nodes whose id is `id`.
fn count_of(tree: &Value, id: &str) -> usize {
    test_ids_in(tree).iter().filter(|i| *i == id).count()
}

/// The centre of the node `id` of the tree.
fn centre(tree: &Value, id: &str) -> Result<(f64, f64), String> {
    let n = node(tree, id).ok_or_else(|| format!("no node `{id}`"))?;
    let b = |i: usize| n["bounds"][i].as_f64().unwrap_or(0.0);
    Ok(((b(0) + b(2)) / 2.0, (b(1) + b(3)) / 2.0))
}

/// Covers: [S-DEST-07][F-T-31] provider, location, refresh, upload, drop and the row context menu of the browser work on the SFTP account
/// Ported: $TS cov-b-remote-storage.test.ts:35
/// Was red until the gap of the app was fixed: the row menu offered View for a file that is not an image, enabled (`actions_for`
/// listed View for every file and `menu_entries` marked every entry enabled). Passes on macOS (2026-12-11).
/// NOT VERIFIED: the drop overlay (the control channel drops files but cannot hover them over the window, so the overlay that
/// shows while files hover cannot be drawn or left)
#[test]
#[cfg_attr(
    not(unix),
    ignore = "needs the OpenSSH sshd and sftp-server of the machine (sx_e2e_client::sftp_host), which Windows does not have"
)]
fn the_browser_controls_provider_location_refresh_upload_drop_and_the_row_context_menu_work_on_the_sftp_account()
 {
    run_test(&SFTP_APP, &options(), "remote_storage_window", "controls", |s| {
        let mut checks = Checks::default();
        // The steps record every check, so one wrong control does not hide the ones after it
        browser_controls(s, &mut checks)?;
        // The recorded failures are reported together
        checks.finish();
        Ok(())
    })
    .unwrap();
}

/// The steps of the controls case; every check is recorded in `checks`, a step that cannot go on ends it with an error.
fn browser_controls(s: &mut Session, checks: &mut Checks) -> Result<(), String> {
    // Scenario: the account's folder `up` holds `keep.txt`; the account knows the server's key
    let up = s.personal_folder.join("rs-cov").join("up");
    std::fs::create_dir_all(&up).map_err(|e| e.to_string())?;
    std::fs::write(up.join("keep.txt"), "keep").map_err(|e| e.to_string())?;
    let server = SftpHost::start(&s.personal_folder.join("sshd"))?;
    patch_uploaders(
        &mut s.client,
        &json!({ "FTPAccountList": [server.account(&up, Some(&server.fingerprint))], "FTPSelectedImage": 0 }),
    )?;
    // The browser opens from the FTP page of the destination settings
    open_page(&mut s.client, "ftp")?;
    click_in(
        &mut s.client,
        "destination-settings",
        "s-dest-control-ftp-browser",
    )?;
    wait_for_dialog(&mut s.client, BROWSER, "s-rs-upload")?;
    let listed = wait_browser(s, "keep.txt listed", |t| has_text(t, "keep.txt")).map_err(|e| {
        format!(
            "{e}; the browser shows {:?}",
            browser_tree(s).map(|t| texts_in(&t))
        )
    })?;
    // 1. Provider: one account, selected, enabled; Location shows the account's folder
    checks.eq(
        "provider shown",
        text_of(&listed, "s-rs-provider"),
        Some("SFTP: Mock SFTP".to_owned()),
    );
    checks.eq("provider enabled", enabled(&listed, "s-rs-provider"), Some(true));
    click_in(&mut s.client, BROWSER, "s-rs-provider")?;
    let options = browser_tree(s)?;
    checks.eq(
        "one provider option",
        test_ids_in(&options)
            .iter()
            .filter(|i| i.starts_with("s-rs-provider-opt-"))
            .count(),
        1,
    );
    checks.is(
        "location shows the folder",
        has_text(&options, &up.display().to_string()),
        || format!("texts: {:?}", texts_in(&options)),
    );
    // Re-choosing the provider lists its root again
    click_in(&mut s.client, BROWSER, "s-rs-provider-opt-0")?;
    wait_browser(s, "keep.txt listed again", |t| has_text(t, "keep.txt"))?;
    // 2. The list holds the one file row
    let tree = browser_tree(s)?;
    checks.eq(
        "rows",
        test_ids_in(&tree)
            .iter()
            .filter(|i| i.starts_with("s-rs-row-"))
            .count(),
        1,
    );
    // 3. Refresh picks up a file added on the server
    std::fs::write(up.join("late.txt"), "late").map_err(|e| e.to_string())?;
    click_in(&mut s.client, BROWSER, "s-rs-refresh")?;
    wait_browser(s, "late.txt listed", |t| has_text(t, "late.txt"))?;
    // 4. Upload asks for the local path of a file; OK sends it into the folder
    for (name, text) in [("from-chooser.txt", "chooser"), ("via-input.txt", "input")] {
        let source = s.personal_folder.join(name);
        std::fs::write(&source, text).map_err(|e| e.to_string())?;
        click_in(&mut s.client, BROWSER, "s-rs-upload")?;
        wait_for_dialog(&mut s.client, BROWSER, "s-rs-prompt-upload-input")?;
        fill(
            &mut s.client,
            BROWSER,
            "s-rs-prompt-upload-input",
            &source.display().to_string(),
        )?;
        click_in(&mut s.client, BROWSER, "s-rs-prompt-upload-ok")?;
        let sent = wait_for(Duration::from_secs(15), "the upload lands on the server", || {
            (std::fs::read_to_string(up.join(name)).ok()? == text).then_some(())
        });
        checks.is(
            &format!("{name} reaches the server with its content"),
            sent.is_ok(),
            || format!("folder: {:?}", std::fs::read_dir(&up).map(|d| d.count())),
        );
        let shown = wait_browser(s, "the file is listed", |t| has_text(t, name));
        checks.is(&format!("{name} is listed"), shown.is_ok(), || {
            format!("texts: {:?}", browser_tree(s).map(|t| texts_in(&t)))
        });
    }
    // 5. Dropping a file on the window uploads it, and no overlay stays
    let dropped = s.personal_folder.join("dropped.txt");
    std::fs::write(&dropped, "dropped").map_err(|e| e.to_string())?;
    s.client.call(
        "ui.dropFiles",
        json!({ "paths": [dropped.display().to_string()], "viewport": BROWSER }),
    )?;
    let landed = wait_for(
        Duration::from_secs(15),
        "the dropped file lands on the server",
        || (std::fs::read_to_string(up.join("dropped.txt")).ok()? == "dropped").then_some(()),
    );
    checks.is(
        "the dropped file reaches the server with its content",
        landed.is_ok(),
        || format!("texts: {:?}", browser_tree(s).map(|t| texts_in(&t))),
    );
    let after_drop = wait_browser(s, "the dropped file is listed", |t| has_text(t, "dropped.txt"))?;
    checks.is(
        "no drop overlay after the drop",
        !has_text(&after_drop, "Drop files to upload"),
        || format!("texts: {:?}", texts_in(&after_drop)),
    );
    // 6. The row context menu lists every command; a file enables the file commands
    let (x, y) = centre(&after_drop, "s-rs-row-0")?;
    s.client.call(
        "ui.click",
        json!({ "x": x + 100.0, "y": y, "button": "right", "viewport": BROWSER }),
    )?;
    let menu = wait_browser(s, "the row menu", |t| count_of(t, "s-rs-act-download") > 0)?;
    // Every context-menu entry exists exactly once
    for entry in [
        "download", "upload", "create", "rename", "delete", "view", "openurl", "copyurl",
    ] {
        checks.eq(
            &format!("menu entry {entry}"),
            count_of(&menu, &format!("s-rs-act-{entry}")),
            1,
        );
    }
    checks.eq(
        "Download is enabled for a file",
        enabled(&menu, "s-rs-act-download"),
        Some(true),
    );
    // The first row is `dropped.txt` (not an image), so View stays disabled
    checks.eq(
        "View is disabled for a file that is not an image",
        enabled(&menu, "s-rs-act-view"),
        Some(false),
    );
    // 7. A click elsewhere closes the menu
    let (sx, sy) = centre(&menu, "s-rs-col-name")?;
    s.client.call(
        "ui.click",
        json!({ "x": sx, "y": sy + 200.0, "button": "left", "viewport": BROWSER }),
    )?;
    let closed = wait_browser(s, "the menu closes", |t| count_of(t, "s-rs-act-download") == 0);
    checks.is("a click elsewhere closes the menu", closed.is_ok(), || {
        "the menu is still drawn".to_owned()
    });
    Ok(())
}

/// Covers: [S-DEST-07][F-T-31] the browser opened again after an account was added lists that account (the provider combo offers the valid FTP and SFTP accounts)
/// Beyond the `$TS` cases (stated here, not silent): found while porting `cov-b-remote-storage.test.ts`, whose browser is opened
/// once in a fresh app; a user who opened the browser first, then added an account, opens it a second time
#[test]
#[cfg_attr(
    not(unix),
    ignore = "needs the OpenSSH sshd and sftp-server of the machine (sx_e2e_client::sftp_host), which Windows does not have"
)]
fn the_browser_opened_again_after_an_account_is_added_lists_the_account() {
    run_test(&APP, &options(), "remote_storage_window", "reopen", |s| {
        let up = s.personal_folder.join("rs-reopen").join("up");
        std::fs::create_dir_all(&up).map_err(|e| e.to_string())?;
        std::fs::write(up.join("keep.txt"), "keep").map_err(|e| e.to_string())?;
        let server = SftpHost::start(&s.personal_folder.join("sshd"))?;
        // 1. Opened with no account it says so
        trigger_job(&mut s.client, "remote_storage.open_window", json!({ "open": true }))?;
        find(s, "s-rs-empty")?;
        // 2. The window is closed, an account is added, the window is opened again
        trigger_job(&mut s.client, "remote_storage.open_window", json!({ "open": false }))?;
        wait_for(Duration::from_secs(10), "the browser closes", || s.client.inspect(BROWSER).is_err().then_some(()))?;
        patch_uploaders(
            &mut s.client,
            &json!({ "FTPAccountList": [server.account(&up, Some(&server.fingerprint))], "FTPSelectedImage": 0 }),
        )?;
        trigger_job(&mut s.client, "remote_storage.open_window", json!({ "open": true }))?;
        // 3. The new account's folder is listed
        wait_browser(s, "keep.txt listed", |t| has_text(t, "keep.txt")).map_err(|e| {
            format!("{e}; the browser shows {:?}", browser_tree(s).map(|t| texts_in(&t)))
        })?;
        Ok(())
    })
    .unwrap();
}
