//! The destination settings window in the E2E suites (`$TS` `support/harness.ts`: `settingsPage(app, "destination-settings",
//! "s-dest-01")` and `patchSettings(app, "uploaders", …)`): open the window from the main navigation, select a page, read
//! its controls by accessibility id and set the uploaders settings the scenario needs.
//!
//! The window is the viewport `destination-settings`; its widgets carry `s-dest-…` ids (screen S-DEST-01). A page id such as
//! `paste_ee` appears in the widget ids without its underscore (`s-dest-nav-pasteee`), see [`word`].

use crate::client::Client;
use crate::harness::{trigger_job, wait_for};
use serde_json::{Value, json};
use std::time::Duration;

/// The viewport name of the destination settings window.
pub const VIEWPORT: &str = "destination-settings";

/// The main navigation entry that opens the window (`$TS` `nav-button-window:destination-settings`).
pub const MAIN_NAV: &str = "s-main-nav-window-destination-settings";

/// The id part of a page or category id: letters and digits only, lower case (`paste_ee` gives `pasteee`).
pub fn word(id: &str) -> String {
    id.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Sets members of the uploaders settings (`$TS` `patchSettings(app, "uploaders", …)`): one `settings.set` per top-level
/// key of `patch`, in the document's own key spelling (`MegaEmail`, `AmazonS3Settings`, …), then waits for a frame so the
/// window reads the new values.
pub fn patch_uploaders(client: &mut Client, patch: &Value) -> Result<(), String> {
    // Each key is its own edit; a nested object is one value
    for (path, value) in patch.as_object().into_iter().flatten() {
        trigger_job(
            client,
            "settings.set",
            json!({ "section": "uploaders", "path": path, "value": value }),
        )?;
    }
    client.settle(Duration::from_secs(5))
}

/// The window's accessibility tree.
pub fn tree(client: &mut Client) -> Result<Value, String> {
    client.inspect(VIEWPORT)
}

/// The node with this accessibility id in a tree of the window.
pub fn node<'a>(tree: &'a Value, id: &str) -> Option<&'a Value> {
    crate::main_window::node_in(tree, id)
}

/// Polls the window until the node `id` exists (Playwright `locator.waitFor`), and returns the tree that holds it.
pub fn wait_node(client: &mut Client, id: &str) -> Result<Value, String> {
    wait_for(Duration::from_secs(15), &format!("node {id}"), || {
        let tree = client.inspect(VIEWPORT).ok()?;
        // The node is there: hand the tree back for the caller to read
        node(&tree, id).is_some().then_some(tree)
    })
}

/// Polls the window until the node `id` is gone (`locator.waitFor({ state: "detached" })`).
pub fn wait_no_node(client: &mut Client, id: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(15), &format!("no node {id}"), || {
        let tree = client.inspect(VIEWPORT).ok()?;
        node(&tree, id).is_none().then_some(())
    })
}

/// Clicks the widget `id` of the window (scrolled into view first) and waits for the app to settle.
pub fn click(client: &mut Client, id: &str) -> Result<(), String> {
    client.call("ui.clickId", json!({ "id": id, "viewport": VIEWPORT }))?;
    client.settle(Duration::from_secs(5))
}

/// Double-clicks the middle of the widget `id` of the window with the left button, then waits for the app to settle
/// (Playwright `locator.dblclick()`). egui counts presses that follow each other within 0.3 s as a double and then a triple
/// click, and a triple click is no double click, so the pointer first stays quiet for twice that time.
pub fn double_click(client: &mut Client, id: &str) -> Result<(), String> {
    std::thread::sleep(Duration::from_millis(700));
    let (x, y) = crate::main_window::center_of(&tree(client)?, id)?;
    client.call(
        "ui.click",
        json!({ "x": x, "y": y, "button": "left", "double": true, "viewport": VIEWPORT }),
    )?;
    client.settle(Duration::from_secs(5))
}

/// Clicks the widget `id` and types `text` into it (the click focuses the box), then waits for the app to settle.
pub fn type_into(client: &mut Client, id: &str, text: &str) -> Result<(), String> {
    client.call("ui.text", json!({ "text": text, "id": id, "viewport": VIEWPORT }))?;
    client.settle(Duration::from_secs(5))
}

/// The text a node shows: its value, else its label (`$TS` `textContent` / `inputValue`).
pub fn text_of(tree: &Value, id: &str) -> Option<String> {
    let found = node(tree, id)?;
    found["value"]
        .as_str()
        .or_else(|| found["label"].as_str())
        .map(str::to_owned)
}

/// Whether the node `id` is enabled, `None` when it is not drawn.
pub fn enabled(tree: &Value, id: &str) -> Option<bool> {
    node(tree, id)?["enabled"].as_bool()
}

/// Every id in the tree that starts with `prefix`, in tree order.
pub fn ids_with(tree: &Value, prefix: &str) -> Vec<String> {
    crate::screens::test_ids_in(tree)
        .into_iter()
        .filter(|id| id.starts_with(prefix))
        .collect()
}

/// The masked uploaders settings the window reads (`upload.config.view`): secrets show as the mask, accounts as their state.
pub fn config_view(client: &mut Client) -> Result<Value, String> {
    trigger_job(client, "upload.config.view", json!({}))
}

/// Waits until the launcher fake recorded a link whose address contains `part` and returns that address (`$TS` `waitFor`
/// over `shellLog`).
pub fn opened_link(client: &mut Client, part: &str) -> Result<String, String> {
    wait_for(Duration::from_secs(15), &format!("link with {part}"), || {
        let calls = crate::pipeline::shell_log(client).ok()?;
        // The first recorded call whose target holds the text
        calls
            .into_iter()
            .find(|c| c.kind == "url" && c.target.contains(part))
            .map(|c| c.target)
    })
}

/// The percent-decoded value of the query parameter `key` of `url` (`+` is a space), `None` when the URL has no such parameter.
pub fn query_value(url: &str, key: &str) -> Option<String> {
    // The query is what follows the first `?`, up to a fragment
    let query = url.split_once('?')?.1.split('#').next()?;
    // Each `name=value` pair is looked at in turn; a pair without `=` has an empty value
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        // Only the wanted name counts
        (decode_component(name) == key).then(|| decode_component(value))
    })
}

/// Decodes `%XX` escapes and `+` of one query component; a malformed escape stays as typed.
fn decode_component(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    // One step per input byte (an escape consumes three)
    while let Some(&b) = bytes.get(i) {
        // The two hex digits after a `%`, when they are there
        let escaped = (b == b'%')
            .then(|| bytes.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        // A valid escape is its byte, `+` is a space, anything else stays
        match (escaped, b) {
            (Some(byte), _) => {
                out.push(byte);
                i += 3;
            }
            (None, b'+') => {
                out.push(b' ');
                i += 1;
            }
            (None, other) => {
                out.push(other);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A plain `GET` of an `http://host:port/path` URL (the browser's return to a loopback redirect); returns the status code
/// and the body text. Waits at most 10 s for the answer.
pub fn http_get(url: &str) -> Result<(u16, String), String> {
    use std::io::{Read, Write};
    // Split `http://host:port` from the path and query
    let rest = url.strip_prefix("http://").ok_or("only http:// URLs")?;
    let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
    let mut stream = std::net::TcpStream::connect(host).map_err(|e| format!("connect {host}: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|e| e.to_string())?;
    write!(
        stream,
        "GET /{path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
    )
    .map_err(|e| format!("send: {e}"))?;
    let mut answer = String::new();
    stream
        .read_to_string(&mut answer)
        .map_err(|e| format!("read: {e}"))?;
    // The status line, then the head and the body split at the blank line
    let status = answer
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| format!("no status line in `{answer}`"))?;
    let body = answer.split_once("\r\n\r\n").map_or("", |(_, body)| body);
    Ok((status, body.to_owned()))
}

/// Polls the window until the node `id` shows exactly `text` (`$TS` `statusIs` / `waitFor` on a text).
pub fn wait_text(client: &mut Client, id: &str, text: &str) -> Result<Value, String> {
    wait_for(Duration::from_secs(15), &format!("{id} = {text}"), || {
        let tree = client.inspect(VIEWPORT).ok()?;
        // The text is there: hand the tree back for the caller to read
        (text_of(&tree, id).as_deref() == Some(text)).then_some(tree)
    })
}

/// Opens the window from the main navigation and waits until its page tree is drawn (`$TS` `openDestinations`).
pub fn open_window(client: &mut Client) -> Result<Value, String> {
    client.settle(Duration::from_secs(15))?;
    client.click_id(MAIN_NAV)?;
    wait_node(client, "s-dest-nav")
}

/// Opens the window and selects a page by its id (`$TS` `openPage`): the page's status card is drawn when this returns.
pub fn open_page(client: &mut Client, page: &str) -> Result<Value, String> {
    open_window(client)?;
    let key = word(page);
    click(client, &format!("s-dest-nav-{key}"))?;
    wait_node(client, &format!("s-dest-status-{key}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The underscore of a page id is not part of its widget ids.
    #[test]
    fn word_drops_the_underscore_and_lowercases() {
        assert_eq!(word("paste_ee"), "pasteee");
        assert_eq!(word("AmazonS3"), "amazons3");
    }

    /// A query value is found by name and percent-decoded.
    #[test]
    fn query_value_decodes_escapes_and_finds_by_name() {
        let url = "https://accounts.example/auth?client_id=abc&redirect_uri=http%3A%2F%2F127.0.0.1%3A5%2F&scope=a+b";
        assert_eq!(
            query_value(url, "redirect_uri").as_deref(),
            Some("http://127.0.0.1:5/")
        );
        assert_eq!(query_value(url, "scope").as_deref(), Some("a b"));
        assert_eq!(query_value(url, "client_id").as_deref(), Some("abc"));
        // A missing name, and a URL without a query, have no value
        assert_eq!(query_value(url, "state"), None);
        assert_eq!(query_value("https://x.example/", "state"), None);
    }

    /// A node shows its value, or its label when it has no value.
    #[test]
    fn text_of_prefers_the_value() {
        let tree = json!({"nodes": [
            {"id": "a", "value": "v", "label": "l"},
            {"id": "b", "value": null, "label": "l"},
        ]});
        assert_eq!(text_of(&tree, "a").as_deref(), Some("v"));
        assert_eq!(text_of(&tree, "b").as_deref(), Some("l"));
        assert_eq!(text_of(&tree, "c"), None);
    }
}
