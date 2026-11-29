//! The browser's service over a scripted server. Ported from: `$TS packages/core/test/services/remote-storage-service.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use sx_feature_remote_storage::providers::providers_of;
use sx_feature_remote_storage::{
    FAILED, ProviderInfo, RemoteBackend, RemoteItem, RemoteSession, RemoteStorageService,
};
use sx_uploaders::types::MapConfig;

/// An in-memory server: a flat map of paths, folders marked by a trailing "/".
#[derive(Default)]
struct Server {
    files: BTreeMap<String, Vec<u8>>,
    calls: Vec<String>,
}

struct Session(Rc<RefCell<Server>>);

impl RemoteSession for Session {
    fn list(&mut self, path: &str) -> Result<Vec<RemoteItem>, String> {
        let mut server = self.0.borrow_mut();
        server.calls.push(format!("list {path}"));
        let base = path.trim_end_matches('/').to_owned();
        // The direct children of the folder
        Ok(server
            .files
            .iter()
            .filter(|(p, _)| {
                p.starts_with(&format!("{base}/"))
                    && **p != format!("{base}/")
                    && !p[base.len() + 1..].trim_end_matches('/').contains('/')
            })
            .map(|(p, bytes)| RemoteItem {
                name: p.trim_end_matches('/').rsplit('/').next().unwrap().to_owned(),
                path: p.trim_end_matches('/').to_owned(),
                is_directory: p.ends_with('/'),
                size: Some(bytes.len() as u64),
                modified_ms: Some(1000),
            })
            .collect())
    }
    fn download(&mut self, path: &str) -> Result<Vec<u8>, String> {
        let mut server = self.0.borrow_mut();
        server.calls.push(format!("download {path}"));
        Ok(server.files.get(path).cloned().unwrap_or_default())
    }
    fn upload(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let mut server = self.0.borrow_mut();
        server.files.insert(path.to_owned(), bytes.to_vec());
        server.calls.push(format!("upload {path}"));
        Ok(())
    }
    fn make_directory(&mut self, path: &str) -> Result<(), String> {
        let mut server = self.0.borrow_mut();
        server.files.insert(format!("{path}/"), Vec::new());
        server.calls.push(format!("mkdir {path}"));
        Ok(())
    }
    fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        let mut server = self.0.borrow_mut();
        // The content moves to the new path
        let bytes = server.files.remove(from).unwrap_or_default();
        server.files.insert(to.to_owned(), bytes);
        server.calls.push(format!("rename {from} {to}"));
        Ok(())
    }
    fn remove(&mut self, path: &str, is_directory: bool) -> Result<(), String> {
        let mut server = self.0.borrow_mut();
        // A folder goes with everything below it
        if is_directory {
            server.files.retain(|p, _| !p.starts_with(&format!("{path}/")));
        } else {
            server.files.remove(path);
        }
        server.calls.push(format!("rm {path}"));
        Ok(())
    }
    fn url(&mut self, path: &str) -> Result<String, String> {
        Ok(format!(
            "http://cdn.example.com/img/{}",
            path.rsplit('/').next().unwrap()
        ))
    }
    fn close(&mut self) {
        self.0.borrow_mut().calls.push("close".to_owned());
    }
}

/// A backend with one FTP provider, or one whose connection fails.
struct Backend {
    server: Rc<RefCell<Server>>,
    failure: Option<String>,
}

impl RemoteBackend for Backend {
    fn providers(&self) -> Vec<ProviderInfo> {
        Vec::new()
    }
    fn open(&self, provider: &str) -> Result<Box<dyn RemoteSession>, String> {
        // Only "ftp:0" exists; a failing server refuses the login
        match (provider, &self.failure) {
            (_, Some(message)) => Err(message.clone()),
            ("ftp:0", None) => Ok(Box::new(Session(Rc::clone(&self.server)))),
            _ => Err(String::new()),
        }
    }
}

fn service(initial: &[(&str, &str)]) -> (RemoteStorageService<Backend>, Rc<RefCell<Server>>) {
    let server = Rc::new(RefCell::new(Server::default()));
    // The scripted files exist before the first call
    for (path, text) in initial {
        server
            .borrow_mut()
            .files
            .insert((*path).to_owned(), text.as_bytes().to_vec());
    }
    (
        RemoteStorageService::new(Backend {
            server: Rc::clone(&server),
            failure: None,
        }),
        server,
    )
}

/// Covers: [F-T-31][S-DEST-07]
/// Ports: remote-storage-service#1
#[test]
fn offers_the_valid_ftp_accounts_and_s3_when_configured_as_providers() {
    // One valid account, one without a host, one SFTP without a name; S3 complete
    let list = r#"[{"Name":"Home","Host":"ftp.example.com","Port":21},{"Name":"Bad","Host":""},{"Name":"","Protocol":"SFTP","Host":"ftp.example.com","Port":22,"Username":"me","Password":"pw"}]"#;
    let config = MapConfig::from_pairs(&[
        ("FTPAccountList", list),
        ("AmazonS3Settings.AccessKeyID", "k"),
        ("AmazonS3Settings.SecretAccessKey", "s"),
        ("AmazonS3Settings.Endpoint", "s3.example.com"),
        ("AmazonS3Settings.Bucket", "b"),
    ]);
    let got: Vec<(String, String, String)> = providers_of(&config)
        .into_iter()
        .map(|p| (p.id, p.label, p.root))
        .collect();
    assert_eq!(
        got,
        [
            ("ftp:0".into(), "FTP: Home".into(), "/".into()),
            ("ftp:2".into(), "SFTP: ftp.example.com".into(), "/".into()),
            ("s3".into(), "Amazon S3".into(), String::new()),
        ]
    );
    // Nothing configured, nothing offered
    assert!(providers_of(&MapConfig::default()).is_empty());
}

/// Covers: [F-T-31][S-DEST-07]
/// Ports: remote-storage-service#2
#[test]
fn lists_creates_uploads_renames_and_deletes_closing_the_connection_each_time() {
    // A folder with one file
    let (s, server) = service(&[("/pics/", ""), ("/pics/a.png", "AAA")]);
    let listed = s.list("ftp:0", "/pics").unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(
        (listed[0].name.as_str(), listed[0].path.as_str(), listed[0].size),
        ("a.png", "/pics/a.png", Some(3))
    );
    // Create, upload and rename each succeed
    s.create_folder("ftp:0", "/pics/new").unwrap();
    s.upload("ftp:0", "/pics/b.txt", b"BBB").unwrap();
    s.rename("ftp:0", "/pics/b.txt", "/pics/c.txt").unwrap();
    assert_eq!(s.download("ftp:0", "/pics/c.txt").unwrap(), b"BBB");
    // The folder holds items, so the delete prompt would differ
    assert!(s.is_not_empty("ftp:0", "/pics"));
    s.remove("ftp:0", "/pics/c.txt", false).unwrap();
    s.remove("ftp:0", "/pics/new", true).unwrap();
    assert!(!s.is_not_empty("ftp:0", "/pics/new"));
    // Every one of the nine operations opened and closed its own connection
    assert_eq!(server.borrow().calls.iter().filter(|c| *c == "close").count(), 9);
}

/// Covers: [F-T-31][S-DEST-07]
/// Ports: remote-storage-service#3
#[test]
fn the_public_url_comes_from_the_session() {
    let (s, _) = service(&[]);
    assert_eq!(
        s.url("ftp:0", "/pics/a.png").unwrap(),
        "http://cdn.example.com/img/a.png"
    );
}

/// Covers: [F-T-31][S-DEST-07]
/// Ports: remote-storage-service#4
#[test]
fn unknown_providers_and_server_failures_answer_a_message_instead_of_failing_hard() {
    let (s, _) = service(&[]);
    // An unknown id and an empty message both give the generic text
    assert_eq!(s.list("nope", "/").unwrap_err(), FAILED);
    let failing = RemoteStorageService::new(Backend {
        server: Rc::default(),
        failure: Some("530 Login incorrect".into()),
    });
    assert_eq!(failing.list("ftp:0", "/").unwrap_err(), "530 Login incorrect");
    // A failed probe counts as empty
    assert!(!failing.is_not_empty("ftp:0", "/"));
}
