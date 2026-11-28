//! `$TS` `destinations/ftp.test.ts` ported: the FTP/FTPS/SFTP destination over an in-memory server.
//!
//! Original: `FTP.cs`, `FTPAccount.cs`. Ported from: `$TS packages/core/test/uploaders/destinations/ftp.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use common::{FakePrompts, Harness};
use serde_json::{Value, json};
use sx_uploaders::destinations::api_keys::ApiKeys;
use sx_uploaders::destinations::entries;
use sx_uploaders::destinations::ports::{PortError, Ports, RemoteAccount, RemoteConnector, RemoteSession};
use sx_uploaders::destinations::services::ftp::{self, FtpAccount};
use sx_uploaders::types::MapConfig;

/// An account of `ftp.example.com` with the defaults of `new FTPAccount()`.
fn account() -> FtpAccount {
    FtpAccount::new("ftp.example.com")
}

/// An account changed by `f`.
fn with(f: impl FnOnce(&mut FtpAccount)) -> FtpAccount {
    let mut a = account();
    f(&mut a);
    a
}

/// The preview path/URI of an account for `name` at the fixed clock.
fn uri(a: &FtpAccount, name: &str) -> String {
    let h = Harness::new(vec![], &[]);
    h.run(|env| ftp::ftp_uri_path(a, env, name))
}

mod account_rules {
    use super::*;

    /// Covers: [F-DST-022]
    #[test]
    fn the_ftp_address_and_preview_path_follow_the_protocol() {
        // Scenario: each protocol; no host
        assert_eq!(ftp::ftp_address(&account()), "ftp://ftp.example.com:21");
        assert_eq!(
            ftp::ftp_address(&with(|a| {
                a.protocol = "FTPS".into();
                a.port = 990;
            })),
            "ftps://ftp.example.com:990"
        );
        assert_eq!(
            ftp::ftp_address(&with(|a| {
                a.protocol = "SFTP".into();
                a.port = 22;
            })),
            "sftp://ftp.example.com:22"
        );
        assert_eq!(ftp::ftp_address(&with(|a| a.host.clear())), "");
        let h = Harness::new(vec![], &[]);
        let path =
            h.run(|env| ftp::ftp_path(&with(|a| a.sub_folder_path = "Shots/%host".into()), env, "a.png"));
        assert_eq!(path, "ftp://ftp.example.com:21/Shots/ftp.example.com/a.png");
    }

    /// Covers: [F-DST-022]
    #[test]
    fn without_a_web_home_the_address_is_the_host_minus_a_leading_ftp_the_folder_and_the_encoded_file() {
        // Scenario: defaults add the folder; the option off drops it; https as the browser protocol
        let shots = with(|a| a.sub_folder_path = "Shots".into());
        assert_eq!(
            uri(&shots, "my shot.png"),
            "http://example.com/Shots/my%20shot.png"
        );
        let flat = with(|a| {
            a.sub_folder_path = "Shots".into();
            a.auto_add_sub_folder = false;
        });
        assert_eq!(uri(&flat, "a.png"), "http://example.com/a.png");
        let https = with(|a| {
            a.host = "files.example.com".into();
            a.browser_protocol = "https".into();
        });
        assert_eq!(uri(&https, "a.png"), "https://files.example.com/a.png");
        assert_eq!(uri(&with(|a| a.host.clear()), "a.png"), "");
    }

    /// Covers: [F-DST-022]
    #[test]
    fn a_web_home_gives_host_port_and_path_the_folder_and_file_are_appended_a_query_ending_in_equals_takes_the_file_name()
     {
        // Scenario: accounts with and without a web home
        // Assert each published address form
        // Scenario: home with port and path; no extension; query form; folder not appended
        let home = |f: fn(&mut FtpAccount)| {
            with(|a| {
                a.sub_folder_path = "2023".into();
                a.http_home_path = "cdn.example.com:8080/img".into();
                f(a);
            })
        };
        assert_eq!(
            uri(&home(|_| {}), "a.png"),
            "http://cdn.example.com:8080/img/2023/a.png"
        );
        assert_eq!(
            uri(&home(|a| a.no_extension = true), "a.png"),
            "http://cdn.example.com:8080/img/2023/a"
        );
        assert_eq!(
            uri(&home(|a| a.auto_add_sub_folder = false), "a.png"),
            "http://cdn.example.com:8080/img/a.png"
        );
        let query = with(|a| {
            a.sub_folder_path = "2023".into();
            a.http_home_path = "cdn.example.com/get.php?file=".into();
        });
        assert_eq!(
            uri(&query, "a.png"),
            "http://cdn.example.com/get.php?file=/2023/a.png"
        );
        let query_flat = with(|a| {
            a.sub_folder_path = "2023".into();
            a.http_home_path = "cdn.example.com/get.php?file=".into();
            a.auto_add_sub_folder = false;
        });
        assert_eq!(
            uri(&query_flat, "a.png"),
            "http://cdn.example.com/get.php?file=a.png"
        );
        let host_token = with(|a| a.http_home_path = "%host/files".into());
        assert_eq!(uri(&host_token, "a.png"), "http://ftp.example.com/files/a.png");
    }

    /// Covers: [F-DST-022]
    #[test]
    fn the_sub_folder_is_a_name_pattern_parent_paths_and_the_directory_part_follow_the_originals_helpers() {
        // Scenario: %y from the fixed clock; GetPaths and GetDirectoryPath cases
        let year = with(|a| a.sub_folder_path = "Shots/%y".into());
        assert_eq!(uri(&year, "a.png"), "http://example.com/Shots/2023/a.png");
        assert_eq!(ftp::ftp_parent_paths("a/b/c"), ["a", "a/b", "a/b/c"]);
        assert_eq!(ftp::ftp_parent_paths("/a/b"), ["/a", "/a/b"]);
        assert_eq!(
            [ftp::ftp_directory_of("a/b/c.png"), ftp::ftp_directory_of("c.png")],
            ["a/b", "c.png"]
        );
    }
}

/// An in-memory server: folders must exist before a file goes into them.
struct MemoryServer {
    folders: Mutex<BTreeSet<String>>,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
    calls: Mutex<Vec<String>>,
    pins: Mutex<Vec<Option<String>>>,
    fail_with: Option<PortError>,
}

impl MemoryServer {
    fn new(fail_with: Option<PortError>) -> Self {
        Self {
            folders: Mutex::new(BTreeSet::from([String::new()])),
            files: Mutex::new(BTreeMap::new()),
            calls: Mutex::new(Vec::new()),
            pins: Mutex::new(Vec::new()),
            fail_with,
        }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

struct Session<'a>(&'a MemoryServer);

impl RemoteSession for Session<'_> {
    fn upload(&mut self, path: &str, data: &[u8], progress: &dyn Fn(u64)) -> Result<(), PortError> {
        self.0.calls.lock().unwrap().push(format!("upload {path}"));
        // A scripted failure stands in for a refused login
        if let Some(error) = &self.0.fail_with {
            return Err(error.clone());
        }
        let directory = path.rsplit_once('/').map_or("", |(d, _)| d);
        // A missing folder is the 550 of a real server
        if !self.0.folders.lock().unwrap().contains(directory) {
            return Err(PortError::path_missing("550 No such directory"));
        }
        progress(data.len() as u64);
        self.0
            .files
            .lock()
            .unwrap()
            .insert(path.to_owned(), data.to_vec());
        Ok(())
    }

    fn make_directory(&mut self, path: &str) -> Result<(), PortError> {
        self.0.calls.lock().unwrap().push(format!("mkdir {path}"));
        self.0.folders.lock().unwrap().insert(path.to_owned());
        Ok(())
    }

    fn close(&mut self) {
        self.0.calls.lock().unwrap().push("close".to_owned());
    }
}

impl RemoteConnector for MemoryServer {
    fn connect(
        &self,
        account: &RemoteAccount,
        _trust: &dyn Fn(&str, &str) -> bool,
    ) -> Result<Box<dyn RemoteSession + '_>, PortError> {
        self.pins.lock().unwrap().push(account.pinned.clone());
        Ok(Box::new(Session(self)))
    }
}

/// The settings of one configured FTP account at index 0 (a JSON list, as the settings store it).
fn accounts_json(list: &[Value]) -> String {
    Value::Array(list.to_vec()).to_string()
}

/// The JSON of an account as the original serializes it.
fn raw(name: &str, extra: Value) -> Value {
    let mut value = json!({
        "Name": name, "Protocol": "FTP", "Host": "ftp.example.com", "Port": 21,
        "Username": "u", "Password": "p", "SubFolderPath": "", "BrowserProtocol": "http",
        "HttpHomePathAutoAddSubFolderPath": true
    });
    // Extra members (also unknown ones) are merged in
    if let (Some(base), Some(more)) = (value.as_object_mut(), extra.as_object()) {
        base.extend(more.clone());
    }
    value
}

mod uploader {
    use super::*;

    /// A harness whose account 0 uploads into `folder`.
    fn harness(folder: &str) -> Harness {
        let list = accounts_json(&[raw("A", json!({ "SubFolderPath": folder }))]);
        Harness::new(
            vec![],
            &[("FTPAccountList", list.as_str()), ("FTPSelectedFile", "0")],
        )
    }

    /// Covers: [F-DST-022]
    #[test]
    fn creates_the_missing_folders_parent_by_parent_uploads_again_closes_the_connection_and_returns_the_address()
     {
        // Scenario: Shots/2023 does not exist yet
        let server = MemoryServer::new(None);
        let h = harness("Shots/2023");
        let result = h
            .run_with(
                Ports {
                    remote: Some(&server),
                    ..Ports::default()
                },
                |env| ftp::upload_to(env, 0, "a.png", b"PIXELS"),
            )
            .unwrap();
        assert_eq!(
            server.calls(),
            [
                "upload Shots/2023/a.png",
                "mkdir Shots",
                "mkdir Shots/2023",
                "upload Shots/2023/a.png",
                "close"
            ]
        );
        assert_eq!(server.files.lock().unwrap()["Shots/2023/a.png"], b"PIXELS");
        assert_eq!(result.url.as_deref(), Some("http://example.com/Shots/2023/a.png"));
        assert_eq!(*h.early.lock().unwrap(), ["http://example.com/Shots/2023/a.png"]);
    }

    /// Covers: [F-DST-022]
    #[test]
    fn other_failures_are_reported_with_the_file_kept_out_of_the_result_a_platform_without_ftp_says_so() {
        // Scenario: auth failure; no connector
        let server = MemoryServer::new(Some(PortError::new("530 Login incorrect")));
        let h = harness("");
        let failed = h
            .run_with(
                Ports {
                    remote: Some(&server),
                    ..Ports::default()
                },
                |env| ftp::upload_to(env, 0, "a.png", b"X"),
            )
            .unwrap();
        assert_eq!(
            (failed.url, failed.errors.to_text()),
            (None, "530 Login incorrect".to_owned())
        );
        assert_eq!(server.calls().last().map(String::as_str), Some("close"));
        let none = h.run(|env| ftp::upload_to(env, 0, "a.png", b"X")).unwrap();
        assert_eq!(none.errors.to_text(), "FTP is not available on this platform.");
    }

    /// Covers: [F-DST-022]
    #[test]
    fn the_saved_pin_is_handed_to_the_connector() {
        // Scenario: an account with a pinned fingerprint
        let server = MemoryServer::new(None);
        let list = accounts_json(&[raw("A", json!({ "TrustedFingerprint": "SHA256:abc" }))]);
        let h = Harness::new(vec![], &[("FTPAccountList", list.as_str())]);
        h.run_with(
            Ports {
                remote: Some(&server),
                ..Ports::default()
            },
            |env| ftp::upload_to(env, 0, "a.png", b"X"),
        )
        .unwrap();
        assert_eq!(*server.pins.lock().unwrap(), [Some("SHA256:abc".to_owned())]);
    }
}

mod trust_on_first_use {
    use super::*;

    /// A harness with one account (an unknown `Other` member), pinned when `pin` is given.
    fn harness(pin: Option<&str>) -> Harness {
        let extra = pin.map_or(
            json!({ "Other": 1 }),
            |p| json!({ "Other": 1, "TrustedFingerprint": p }),
        );
        let list = accounts_json(&[raw("A", extra)]);
        Harness::new(vec![], &[("FTPAccountList", list.as_str())])
    }

    /// The decision for `fingerprint` under `prompts`.
    fn decide(h: &Harness, prompts: Option<&FakePrompts>, fingerprint: &str) -> bool {
        h.run_with(
            Ports {
                prompts: prompts.map(|p| p as &dyn sx_uploaders::destinations::ports::Prompts),
                ..Ports::default()
            },
            |env| {
                let accounts = FtpAccount::parse_list(env.config.text("FTPAccountList").unwrap_or(""));
                ftp::account_trust(env, 0, &accounts[0])("ftps-certificate", fingerprint)
            },
        )
    }

    /// Covers: [S-NEW-10]
    #[test]
    fn a_first_sight_is_pinned_without_asking_keeping_the_accounts_other_unknown_keys() {
        // Scenario: no pin yet
        let h = harness(None);
        assert!(decide(&h, None, "SHA256:one"));
        let saved: Value = serde_json::from_str(&h.saved("FTPAccountList").unwrap()).unwrap();
        assert_eq!(saved[0]["TrustedFingerprint"], "SHA256:one");
        assert_eq!(saved[0]["Other"], 1);
    }

    /// Covers: [S-NEW-10]
    #[test]
    fn the_pinned_fingerprint_passes_a_different_one_is_refused_without_a_way_to_ask_and_decided_by_the_user_otherwise()
     {
        // Scenario: a first sight, a match and a mismatch
        // Assert who decides in each case
        // Scenario: same; changed with no prompts; changed + no; changed + yes (the pin is replaced)
        let same = harness(Some("SHA256:one"));
        assert!(decide(&same, None, "SHA256:one"));
        assert_eq!(same.saved("FTPAccountList"), None);
        let silent = harness(Some("SHA256:one"));
        assert!(!decide(&silent, None, "SHA256:two"));
        let no = harness(Some("SHA256:one"));
        let refuse = FakePrompts {
            confirm: Some(false),
            ..FakePrompts::default()
        };
        assert!(!decide(&no, Some(&refuse), "SHA256:two"));
        assert_eq!(no.saved("FTPAccountList"), None);
        let yes = harness(Some("SHA256:one"));
        let accept = FakePrompts {
            confirm: Some(true),
            ..FakePrompts::default()
        };
        assert!(decide(&yes, Some(&accept), "SHA256:two"));
        let saved: Value = serde_json::from_str(&yes.saved("FTPAccountList").unwrap()).unwrap();
        assert_eq!(saved[0]["TrustedFingerprint"], "SHA256:two");
    }

    /// Covers: [S-NEW-10]
    #[test]
    fn a_change_goes_to_the_server_trust_prompt_with_host_port_and_both_fingerprints() {
        // Scenario: a pinned FTPS account whose certificate changed; the trust prompt refuses, confirm must not be used
        let list = accounts_json(&[raw(
            "A",
            json!({ "Port": 990, "TrustedFingerprint": "SHA256:one" }),
        )]);
        let h = Harness::new(vec![], &[("FTPAccountList", list.as_str())]);
        let prompts = FakePrompts {
            trust: Some(false),
            confirm: Some(true),
            ..FakePrompts::default()
        };
        assert!(!decide(&h, Some(&prompts), "SHA256:two"));
        assert_eq!(
            *prompts.asked.lock().unwrap(),
            ["trust ftps-certificate ftp.example.com ftp.example.com:990 SHA256:two SHA256:one"]
        );
        assert_eq!(h.saved("FTPAccountList"), None);
    }
}

mod account_choice {
    use super::*;

    /// Three accounts, image 2, text 1, file 0.
    fn config() -> Vec<(&'static str, String)> {
        vec![
            (
                "FTPAccountList",
                accounts_json(&[raw("A", json!({})), raw("B", json!({})), raw("C", json!({}))]),
            ),
            ("FTPSelectedImage", "2".into()),
            ("FTPSelectedText", "1".into()),
            ("FTPSelectedFile", "0".into()),
        ]
    }

    /// The map config of `config()`.
    fn map(pairs: &[(&'static str, String)]) -> MapConfig {
        let borrowed: Vec<(&str, &str)> = pairs.iter().map(|(k, v)| (*k, v.as_str())).collect();
        MapConfig::from_pairs(&borrowed)
    }

    /// Covers: [F-DST-022], [FS-10-04]
    #[test]
    fn the_account_depends_on_the_kind_of_data_or_the_workflows_override_clamped_into_the_list() {
        // Scenario: image/text/file; override in range and out of range
        let c = map(&config());
        assert_eq!(
            [
                ftp::account_index(&c, Some("image"), None),
                ftp::account_index(&c, Some("text"), None),
                ftp::account_index(&c, Some("file"), None),
                ftp::account_index(&c, None, None),
            ],
            [2, 1, 0, 0]
        );
        assert_eq!(
            [
                ftp::account_index(&c, Some("image"), Some(1)),
                ftp::account_index(&c, None, Some(9)),
            ],
            [1, 0]
        );
    }

    /// Covers: [F-DST-022]
    #[test]
    fn is_configured_when_the_selected_file_account_exists() {
        // Scenario: default config has no accounts; with accounts the destination is registered
        let entry = entries().into_iter().find(|e| e.id == "file:FTP").unwrap();
        assert!(!(entry.check)(&MapConfig::from_pairs(&[]), &ApiKeys::default()));
        assert!((entry.check)(&map(&config()), &ApiKeys::default()));
        let mut out_of_range = config();
        out_of_range[3].1 = "7".into();
        assert!(!(entry.check)(&map(&out_of_range), &ApiKeys::default()));
    }
}
