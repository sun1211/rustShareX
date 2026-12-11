//! The runtime settings of `$TS` `runtime-settings.test.ts` (B-21, card R5-21): a settings edit is applied by the
//! running app at once, without a restart.
//!
//! The proxy case (FS-01-10, F-APP-14) uploads to the mock host (`SHAREX_E2E_UPLOAD_SERVER`, C5) through a recording forward proxy
//! the test starts on a loopback port, as `$TS` does with `node:http`; the other three cases of the file need the tray icon or the
//! hotkey re-registration and stay ignored in `E2E-REPORT.md` with their reasons.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::Duration;
use sx_e2e_client::harness::{wait_for, when_idle};
use sx_e2e_client::pipeline::configure_pipeline;
use sx_e2e_client::service_hosts::set_application;
use sx_e2e_client::session::{FileSession, Session};
use sx_e2e_client::upload_suites::{run_upload_case, trigger_hotkey_job, uploads_of, use_mock_uploader};

#[path = "settings_sweep.rs"]
mod settings_sweep;
use settings_sweep::{APPLICATION, goto_page, open_window, reveal, type_text};

static APP: FileSession = OnceLock::new();

/// A forward proxy on a loopback port that records the target (`host:port`) of each request it carries: a plain HTTP request is
/// forwarded to its target, a `CONNECT` is tunnelled (`$TS` `createServer` plus the `connect` listener).
struct Proxy {
    port: u16,
    targets: Arc<Mutex<Vec<String>>>,
    /// The value of each `Proxy-Authorization` header the proxy was sent, in arrival order.
    authorizations: Arc<Mutex<Vec<String>>>,
}

impl Proxy {
    /// Starts the proxy; its threads end with the test process.
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("the proxy port");
        let port = listener.local_addr().expect("the proxy address").port();
        let targets = Arc::new(Mutex::new(Vec::new()));
        let authorizations = Arc::new(Mutex::new(Vec::new()));
        let (seen, auths) = (Arc::clone(&targets), Arc::clone(&authorizations));
        thread::spawn(move || {
            // One thread per connection, so a kept-alive connection does not hold the next one
            for client in listener.incoming().flatten() {
                let (seen, auths) = (Arc::clone(&seen), Arc::clone(&auths));
                thread::spawn(move || carry(client, &seen, &auths));
            }
        });
        Self {
            port,
            targets,
            authorizations,
        }
    }

    /// The `Proxy-Authorization` values recorded so far.
    fn authorized_with(&self) -> Vec<String> {
        self.authorizations
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The targets recorded so far.
    fn seen(&self) -> Vec<String> {
        self.targets
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Forgets the recorded targets.
    fn forget(&self) {
        self.targets
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.authorizations
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

/// Reads one request head (up to the blank line) from `client`; the bytes after the blank line stay in the returned tail.
fn read_head(client: &mut TcpStream) -> Option<(String, Vec<u8>)> {
    let mut data = Vec::new();
    let mut chunk = [0u8; 4096];
    // Read until the head is complete; a closed or failed connection ends the attempt
    loop {
        let read = client.read(&mut chunk).ok().filter(|n| *n > 0)?;
        data.extend_from_slice(&chunk[..read]);
        // The head ends at the first blank line
        if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            let tail = data.split_off(end + 4);
            return Some((String::from_utf8_lossy(&data).into_owned(), tail));
        }
    }
}

/// Serves one proxied connection: records the target, connects to it and relays both directions until either side closes.
fn carry(mut client: TcpStream, seen: &Mutex<Vec<String>>, authorizations: &Mutex<Vec<String>>) {
    // A connection that sends no complete head is not served
    let Some((head, tail)) = read_head(&mut client) else {
        return;
    };
    // The credentials the client sent to the proxy: header names are case-insensitive, the value is kept as it came
    for line in head.lines().skip(1) {
        // Only a header named `Proxy-Authorization` carries them
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("proxy-authorization")
        {
            authorizations
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(value.trim().to_owned());
        }
    }
    let mut line = head.lines().next().unwrap_or_default().split(' ');
    let (method, target) = (line.next().unwrap_or_default(), line.next().unwrap_or_default());
    // A CONNECT names `host:port`; a plain request carries the absolute URL `http://host:port/path`
    let (host, forwarded) = if method == "CONNECT" {
        (target.to_owned(), None)
    } else {
        let rest = target.strip_prefix("http://").unwrap_or(target);
        let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
        // The request line goes upstream in its origin form
        let rewritten = head.replacen(target, &format!("/{path}"), 1);
        (host.to_owned(), Some(rewritten))
    };
    seen.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(host.clone());
    // A target that cannot be reached ends the connection (the proxy has recorded it already)
    let Ok(mut upstream) = TcpStream::connect(&host) else {
        return;
    };
    // The way the answer is started depends on the kind of request
    match forwarded {
        // A tunnel is told it is open
        None => {
            let _ = client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n");
        }
        // A plain request is sent on with the part of its body that came with the head
        Some(head) => {
            let _ = upstream.write_all(head.as_bytes());
            let _ = upstream.write_all(&tail);
        }
    }
    // Two more handles of each socket are needed for the two directions; without them nothing can be relayed
    let (Ok(mut from_client), Ok(mut to_client)) = (client.try_clone(), client.try_clone()) else {
        return;
    };
    // The same for the upstream socket
    let Ok(mut to_upstream) = upstream.try_clone() else {
        return;
    };
    // Bytes of the client go up in a thread, the answer comes down here
    thread::spawn(move || {
        let _ = std::io::copy(&mut from_client, &mut to_upstream);
    });
    let _ = std::io::copy(&mut upstream, &mut to_client);
}

/// Picks the n-th option of the select `id` of the application settings window.
fn pick(s: &mut Session, id: &str, option: usize) -> Result<(), String> {
    // The select is opened first, then its n-th option is clicked
    for target in [id.to_owned(), format!("{id}-opt-{option}")] {
        s.client
            .call("ui.clickId", json!({ "id": target, "viewport": "settings" }))?;
        s.client.settle(Duration::from_secs(5))?;
    }
    Ok(())
}

/// Covers: [FS-01-10][F-APP-14] a manual proxy entered in the settings is used by the next upload; None goes direct again
/// Ported: $TS runtime-settings.test.ts:111
#[test]
fn a_manual_proxy_entered_in_the_settings_is_used_by_the_next_upload_none_goes_direct_again() {
    run_upload_case(
        &APP,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        true,
        "runtime_settings",
        "proxy",
        |s| {
            // 1. Setup: captures upload to the custom uploader on the mock host, which answers with a link
            let proxy = Proxy::start();
            when_idle(&mut s.client)?;
            use_mock_uploader(&mut s.client, &s.server)?;
            configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
            set_application(
                &mut s.client,
                &[(
                    "DefaultTaskSettings.AfterCaptureJob",
                    json!("SaveImageToFile, UploadImageToHost"),
                )],
            )?;
            // 2. Proxy page: Manual (the second option), host and port of the recording proxy
            open_window(s, &APPLICATION)?;
            goto_page(s, &APPLICATION, "proxy")?;
            pick(s, "s-control-proxymethod", 1)?;
            reveal(s, &APPLICATION, "s-control-proxyhost")?;
            type_text(s, &APPLICATION, "s-control-proxyhost", "127.0.0.1")?;
            reveal(s, &APPLICATION, "s-control-proxyport")?;
            type_text(s, &APPLICATION, "s-control-proxyport", &proxy.port.to_string())?;
            // The entry reached the saved settings (so a missing proxy hop is not a missing entry)
            let folder = s.personal_folder.clone();
            wait_for(Duration::from_secs(15), "the proxy saved", || {
                let config = sx_e2e_client::harness::read_application_config(&folder)
                    .ok()
                    .flatten()?;
                let proxy_settings = &config["ProxySettings"];
                (proxy_settings["Host"] == json!("127.0.0.1")
                    && proxy_settings["Port"] == json!(proxy.port)
                    && proxy_settings["ProxyMethod"] == json!("Manual"))
                .then_some(())
            })?;
            // 3. The next upload tunnels through the proxy to the mock host
            proxy.forget();
            trigger_hotkey_job(&mut s.client, "PrintScreen")?;
            when_idle(&mut s.client)?;
            let mock = format!("127.0.0.1:{}", s.server.port());
            assert!(
                proxy.seen().contains(&mock),
                "the proxy saw {:?}, wanted {mock}",
                proxy.seen()
            );
            assert_eq!(uploads_of(&s.server).len(), 1);
            // 4. None: the following upload goes direct, the proxy sees nothing
            goto_page(s, &APPLICATION, "proxy")?;
            pick(s, "s-control-proxymethod", 0)?;
            proxy.forget();
            s.server.forget_requests();
            trigger_hotkey_job(&mut s.client, "PrintScreen")?;
            wait_for(Duration::from_secs(20), "the direct upload", || {
                (uploads_of(&s.server).len() == 1).then_some(())
            })?;
            when_idle(&mut s.client)?;
            assert_eq!(proxy.seen(), Vec::<String>::new());
            Ok(())
        },
    )
    .unwrap();
}

/// The proxy account of the credentials case: the user name and a password with the two characters a URL treats as separators
/// (`:` splits user from password, `@` ends the user info) and a `%41`, which a client that decodes the user info of
/// `user:password@host` reads as `A`; a client that builds that URL without escaping sends other credentials than the ones typed.
const PROXY_USER: &str = "proxy-user";
const PROXY_PASSWORD: &str = "pa:ss@wo%41:rd";

/// `Basic ` and the base64 of `proxy-user:pa:ss@wo%41:rd`, written out here (not computed from the constants above): the value
/// `$TS` `proxyFor` sends (`Basic ${base64(`${username}:${password}`)}`, `apps/desktop/src/main/pipeline.ts:81-95`).
const PROXY_BASIC: &str = "Basic cHJveHktdXNlcjpwYTpzc0B3byU0MTpyZA==";

/// Every `.json` file of the personal folder as `(name, text)`: the saved settings the password must not be in.
fn saved_json_files(folder: &std::path::Path) -> Vec<(String, String)> {
    let mut files = Vec::new();
    // The settings documents sit directly in the personal folder
    for entry in std::fs::read_dir(folder)
        .expect("the personal folder is readable")
        .flatten()
    {
        let path = entry.path();
        // Only JSON documents are settings
        if path.extension().and_then(|e| e.to_str()) == Some("json")
            && let Ok(text) = std::fs::read_to_string(&path)
        {
            files.push((entry.file_name().to_string_lossy().into_owned(), text));
        }
    }
    files
}

/// Covers: [FS-01-10][F-APP-14] a manual proxy with a user name and a password sends Basic Proxy-Authorization with them; without a user name nothing is sent; the password is in neither `state.inspect` nor a saved settings file
/// Gap test of the proxy review (the `$TS` case at `runtime-settings.test.ts:111` has no credentials): `$TS` `proxyFor`
/// (`apps/desktop/src/main/pipeline.ts:81-95`) sends `Proxy-Authorization: Basic base64(username:password)` and only when the user
/// name is not empty.
#[test]
fn a_manual_proxy_with_credentials_sends_basic_proxy_authorization_and_keeps_the_password_out_of_state_and_files()
 {
    run_upload_case(
        &APP,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        true,
        "runtime_settings",
        "proxy_credentials",
        |s| {
            // 1. Setup: captures upload to the custom uploader on the mock host
            let proxy = Proxy::start();
            when_idle(&mut s.client)?;
            use_mock_uploader(&mut s.client, &s.server)?;
            configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
            set_application(
                &mut s.client,
                &[(
                    "DefaultTaskSettings.AfterCaptureJob",
                    json!("SaveImageToFile, UploadImageToHost"),
                )],
            )?;
            // 2. Proxy page: Manual, the recording proxy, the user name and the password
            open_window(s, &APPLICATION)?;
            goto_page(s, &APPLICATION, "proxy")?;
            pick(s, "s-control-proxymethod", 1)?;
            // The four fields of the Manual proxy, one after the other
            for (id, text) in [
                ("s-control-proxyhost", "127.0.0.1".to_owned()),
                ("s-control-proxyport", proxy.port.to_string()),
                ("s-control-proxyusername", PROXY_USER.to_owned()),
                ("s-control-proxypassword", PROXY_PASSWORD.to_owned()),
            ] {
                reveal(s, &APPLICATION, id)?;
                type_text(s, &APPLICATION, id, &text)?;
            }
            // The entries reached the saved settings (the password is a secret and does not)
            let folder = s.personal_folder.clone();
            wait_for(Duration::from_secs(15), "the proxy saved", || {
                let config = sx_e2e_client::harness::read_application_config(&folder)
                    .ok()
                    .flatten()?;
                let proxy_settings = &config["ProxySettings"];
                (proxy_settings["Host"] == json!("127.0.0.1")
                    && proxy_settings["Port"] == json!(proxy.port)
                    && proxy_settings["Username"] == json!(PROXY_USER))
                .then_some(())
            })?;
            // 3. The next upload goes through the proxy and carries the Basic credentials exactly as typed
            proxy.forget();
            trigger_hotkey_job(&mut s.client, "PrintScreen")?;
            when_idle(&mut s.client)?;
            let mock = format!("127.0.0.1:{}", s.server.port());
            assert!(
                proxy.seen().contains(&mock),
                "the proxy saw {:?}, wanted {mock}",
                proxy.seen()
            );
            assert_eq!(uploads_of(&s.server).len(), 1);
            let sent = proxy.authorized_with();
            assert!(!sent.is_empty(), "no Proxy-Authorization reached the proxy");
            assert!(
                sent.iter().all(|value| value == PROXY_BASIC),
                "the proxy was sent {sent:?}, wanted {PROXY_BASIC:?}"
            );
            // 4. The password is in neither the state document nor a saved settings file (it lives in the secure store)
            let state = s.client.call("state.inspect", json!({}))?.to_string();
            assert!(
                !state.contains(PROXY_PASSWORD),
                "the password is in state.inspect"
            );
            // The same password as it would read in a URL (percent-escaped) or as the Basic value
            for form in ["pa%3Ass%40wo%2541%3Ard", "cHJveHktdXNlcjpwYTpzc0B3byU0MTpyZA"] {
                assert!(!state.contains(form), "{form} is in state.inspect");
            }
            let files = saved_json_files(&s.personal_folder);
            assert!(!files.is_empty(), "no settings file was saved");
            // No saved settings document may hold the password in any of its spellings
            for (name, text) in &files {
                assert!(!text.contains(PROXY_PASSWORD), "the password is in {name}");
                assert!(
                    !text.contains("pa%3Ass%40wo%2541%3Ard"),
                    "the escaped password is in {name}"
                );
            }
            // 5. No user name: the proxy is still used but is sent no credentials, whatever password is stored
            goto_page(s, &APPLICATION, "proxy")?;
            reveal(s, &APPLICATION, "s-control-proxyusername")?;
            type_text(s, &APPLICATION, "s-control-proxyusername", "")?;
            let folder = s.personal_folder.clone();
            wait_for(Duration::from_secs(15), "the user name cleared", || {
                let config = sx_e2e_client::harness::read_application_config(&folder)
                    .ok()
                    .flatten()?;
                (config["ProxySettings"]["Username"] == json!("")).then_some(())
            })?;
            proxy.forget();
            s.server.forget_requests();
            trigger_hotkey_job(&mut s.client, "PrintScreen")?;
            wait_for(Duration::from_secs(20), "the upload without a user name", || {
                (uploads_of(&s.server).len() == 1).then_some(())
            })?;
            when_idle(&mut s.client)?;
            assert!(
                proxy.seen().contains(&mock),
                "the proxy saw {:?}, wanted {mock}",
                proxy.seen()
            );
            assert_eq!(proxy.authorized_with(), Vec::<String>::new());
            // 6. Put the app back to no proxy for the cases that follow
            goto_page(s, &APPLICATION, "proxy")?;
            pick(s, "s-control-proxymethod", 0)?;
            Ok(())
        },
    )
    .unwrap();
}
