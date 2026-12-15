//! Port of `$TS` `apps/desktop/e2e/common-dialogs.test.ts` (F-UI-20): the error window for an unhandled exception.
//! The Rust trigger is the panic hook (owner decision D9): a panic on any thread opens the window with the redacted details,
//! Continue keeps the app, Open log file shows the monthly log, Quit closes ShareX. A real panic is raised by the e2e-only
//! `app.panic` call, which panics on a new thread; nothing else of the path is replaced.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::time::Duration;
use sx_e2e_client::harness::{wait_for, when_idle};
use sx_e2e_client::pipeline::shell_log;
use sx_e2e_client::session::{Session, SessionOptions};

/// The shell's question window: the error window opens in it.
const DIALOG: &str = "dialog";

/// A plain launch of the app.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// The node `id` of an inspected tree.
fn node<'a>(tree: &'a Value, id: &str) -> Option<&'a Value> {
    tree["nodes"].as_array()?.iter().find(|n| n["id"] == id)
}

/// The text of the node `id`: its value (a field) or its label (a text).
fn text_of(tree: &Value, id: &str) -> String {
    node(tree, id)
        .and_then(|n| n["value"].as_str().or_else(|| n["label"].as_str()))
        .unwrap_or_default()
        .to_owned()
}

/// Throws in the app outside any handler, the way a bug would (`$TS` `crash`): a panic on a new thread.
fn crash(s: &mut Session, text: &str) -> Result<(), String> {
    s.client.call("app.panic", json!({ "message": text }))?;
    Ok(())
}

/// Waits for the error window that shows `text`, and returns its tree.
fn wait_error_window(s: &mut Session, text: &str) -> Result<Value, String> {
    wait_for(Duration::from_secs(15), "the error window", || {
        let tree = s.client.inspect(DIALOG).ok()?;
        // The window of this exception is the one that shows its text
        (text_of(&tree, "s-com-04-message").contains(text)).then_some(tree)
    })
}

/// Covers: [F-UI-20][UI-F-2-01][UI-F-2-02][UI-F-2-04] An exception nobody caught opens the error window with the message and the
/// details (secrets removed, details read-only); an unhandled one offers Continue and Quit and no OK, and Open log file once the
/// log exists. Open log file hands the monthly log to the OS and the window stays; Continue closes it and the app keeps running.
#[test]
fn an_unhandled_exception_opens_the_error_window_and_continue_keeps_the_app() {
    let mut s = Session::start(&options()).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    // 1. The exception opens the window, filled with the error text
    crash(&mut s, "boom e2e token=secret-value-123").expect("app.panic");
    let tree = wait_error_window(&mut s, "boom e2e").expect("the error window opens");
    // 2. Secrets in the text never reach the screen (convention §13)
    let message = text_of(&tree, "s-com-04-message");
    let details = text_of(&tree, "s-com-04-details");
    assert!(
        !message.contains("secret-value-123"),
        "the message shows the secret: {message}"
    );
    assert!(
        !details.contains("secret-value-123"),
        "the details show the secret: {details}"
    );
    // The details are read-only: typing into them changes nothing
    s.client
        .call(
            "ui.text",
            json!({ "text": "zzz", "id": "s-com-04-details", "viewport": DIALOG }),
        )
        .expect("ui.text");
    let _ = s.client.settle(Duration::from_secs(5));
    let typed = s.client.inspect(DIALOG).expect("the tree after typing");
    assert_eq!(
        text_of(&typed, "s-com-04-details"),
        details,
        "the details were edited"
    );
    // 3. An unhandled exception offers Continue and Quit (no OK), and the log file button once the log exists
    assert!(node(&tree, "s-com-04-continue").is_some(), "no Continue button");
    assert!(node(&tree, "s-com-04-quit").is_some(), "no Quit button");
    assert!(
        node(&tree, "s-com-04-ok").is_none(),
        "an OK button on an unhandled exception"
    );
    assert!(
        node(&tree, "s-com-04-open-log").is_some(),
        "no Open log file button"
    );
    // 4. Open log file hands the monthly log to the OS and the window stays
    s.client
        .call(
            "ui.clickId",
            json!({ "id": "s-com-04-open-log", "viewport": DIALOG }),
        )
        .expect("the Open log file click");
    let opened = wait_for(Duration::from_secs(10), "the log file opened", || {
        let calls = shell_log(&mut s.client).ok()?;
        // The monthly log: `ShareX-Log-yyyy-MM.txt`
        calls
            .iter()
            .find(|c| c.kind == "path" && c.target.rsplit('/').next().is_some_and(is_monthly_log))
            .map(|c| c.target.clone())
    })
    .expect("the log file is handed to the OS");
    let still = s.client.inspect(DIALOG).expect("the tree after Open log file");
    assert!(
        node(&still, "s-com-04").is_some(),
        "the window closed on Open log file ({opened})"
    );
    // 5. Continue closes the window and the app keeps running
    s.client
        .call(
            "ui.clickId",
            json!({ "id": "s-com-04-continue", "viewport": DIALOG }),
        )
        .expect("the Continue click");
    wait_for(Duration::from_secs(10), "the error window closed", || {
        // A closed window has no tree, or one without the error window
        let gone = s
            .client
            .inspect(DIALOG)
            .map_or(true, |tree| node(&tree, "s-com-04").is_none());
        gone.then_some(())
    })
    .expect("the window closes");
    let alive = s.wait_exit(Duration::from_secs(1)).is_none();
    s.close();
    assert!(alive, "the app ended after Continue");
}

/// Whether `name` is a monthly log file name (`ShareX-Log-yyyy-MM.txt`).
fn is_monthly_log(name: &str) -> bool {
    let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    // The fixed parts and two digit groups of four and two digits
    name.strip_prefix("ShareX-Log-")
        .and_then(|rest| rest.strip_suffix(".txt"))
        .and_then(|date| date.split_once('-'))
        .is_some_and(|(year, month)| year.len() == 4 && month.len() == 2 && digits(year) && digits(month))
}

/// Covers: [F-UI-20][UI-F-2-03] Quit closes ShareX: the process ends on its own.
#[test]
fn quit_on_the_error_window_closes_the_app() {
    let mut s = Session::start(&options()).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    crash(&mut s, "fatal e2e").expect("app.panic");
    wait_error_window(&mut s, "fatal e2e").expect("the error window opens");
    // Quitting takes the app down mid-call, so the click's own answer may be an error
    let _ = s
        .client
        .call("ui.clickId", json!({ "id": "s-com-04-quit", "viewport": DIALOG }));
    let code = s.wait_exit(Duration::from_secs(20));
    s.close();
    assert!(code.is_some(), "the app is still running after Quit");
}
