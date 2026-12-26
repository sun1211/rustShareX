//! Port of `$TS` `apps/desktop/e2e/cov-c-backup.test.ts` (S-SET-01, F-SET-14, F-SET-15, F-APP-06): the backup dialogs and the
//! personal folder status. The three `$TS` cases answer a native file or folder dialog, which the app cannot be scripted for yet
//! (R5-13 gap: no dialog fake in the e2e build), so they have no test yet.
//!
//! Rust-only, R-17 (`docs/plan/v3/08-task-cards.md`, ADR 0021): the backup password cipher, through the engine commands the
//! Export and Import forms run (`settings.export`, `settings.import`). A secret is put in the app with `settings.set` (the
//! path the settings window uses), exported with a password, and imported into an app with an empty personal folder. The
//! secure store of the e2e build lives in memory, so "the token is back in the SecureStore" is read the only way a user can:
//! the second app exports again with a new password and the bundle it writes holds the token.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use sx_config::backup::secrets_cipher::{CipherError, open};
use sx_e2e_client::harness::{trigger_job, when_idle};
use sx_e2e_client::session::{Session, SessionOptions};

/// A destination token (the Imgur access token of the uploaders settings), as a user would have it after signing in.
const TOKEN: &str = "E2E-TOKEN-ACCESS-12345";
/// The proxy password, the other secret of the application settings.
const PROXY_PASSWORD: &str = "E2E-PROXY-PW";
/// The password of the export.
const PASSWORD: &str = "correct horse";

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// A scratch folder for the archives, removed when it goes out of scope.
struct Scratch(PathBuf);

impl Scratch {
    /// A folder no other test of this process or another one uses.
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let folder = std::env::temp_dir().join(format!(
            "sharex-backup-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    /// A file of the folder.
    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Starts an app that is idle and has both secrets set the way the settings windows set them.
fn app_with_secrets() -> Session {
    let mut app = Session::start(&options()).unwrap();
    when_idle(&mut app.client).unwrap();
    // The destination token of the uploaders settings and the proxy password of the application settings
    for (section, path, value) in [
        ("uploaders", "ImgurOAuth2Info.Token.access_token", TOKEN),
        ("application", "ProxySettings.Password", PROXY_PASSWORD),
    ] {
        trigger_job(
            &mut app.client,
            "settings.set",
            json!({ "section": section, "path": path, "value": value }),
        )
        .unwrap();
    }
    app
}

/// Runs the Export form's command.
fn export(app: &mut Session, path: &Path, password: Option<&str>) -> Result<Value, String> {
    trigger_job(
        &mut app.client,
        "settings.export",
        json!({ "path": path.to_string_lossy(), "settings": true, "history": false, "password": password }),
    )
}

/// Runs the Import form's command.
fn import(app: &mut Session, path: &Path, password: Option<&str>) -> Result<Value, String> {
    trigger_job(
        &mut app.client,
        "settings.import",
        json!({ "path": path.to_string_lossy(), "password": password }),
    )
}

/// The entries of a `.sxb` (a zip) by name.
fn entries_of(archive: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive).unwrap()).unwrap();
    let mut out = BTreeMap::new();
    // Read every entry once
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        // The entry name is text for every archive this app writes
        out.insert(entry.name().unwrap().into_owned(), bytes);
    }
    out
}

/// Whether `haystack` holds `needle` as bytes.
fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle.as_bytes())
}

/// The plain text of the archive's `Secrets.enc` for `password` (the cipher is the library's own, which the integration tests
/// check against blobs the `$TS` code made).
fn secrets_text(archive: &Path, password: &str) -> Result<String, CipherError> {
    let entries = entries_of(archive);
    let blob = entries.get("Secrets.enc").expect("the archive has Secrets.enc");
    open(password, blob).map(|plain| String::from_utf8(plain).unwrap())
}

/// Every file of a personal folder (recursively) with its bytes, except what the running app changes on its own: the harness's
/// `app.log`, the `Logs` folder and the history database.
fn folder_snapshot(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut pending = vec![folder.to_path_buf()];
    // Walk the folder tree
    while let Some(dir) = pending.pop() {
        // Each entry is a folder to walk or a file to read
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            let relative = path.strip_prefix(folder).unwrap().to_string_lossy().into_owned();
            // The files the app writes on its own are not part of the comparison
            if relative == "app.log" || relative.starts_with("Logs") || relative.starts_with("History.db") {
                continue;
            }
            // A folder is walked, a file is read
            if path.is_dir() {
                pending.push(path);
            } else {
                out.insert(relative, std::fs::read(&path).unwrap());
            }
        }
    }
    out
}

/// Covers: [F-SET-14][FS-02-06][R-17] an export with a password keeps every secret out of the `.sxb` in plain text, and the secrets
/// bundle opens with that password only; an export without a password carries no secrets at all (deviation X3)
#[test]
fn an_export_with_a_password_keeps_the_secrets_out_of_the_sxb_in_plain_text() {
    let scratch = Scratch::new();
    let mut app = app_with_secrets();
    // 1. Export with a password: the answer says the archive carries secrets
    let archive = scratch.file("with-password.sxb");
    let out = export(&mut app, &archive, Some(PASSWORD)).unwrap();
    assert_eq!(out["hasSecrets"], true, "{out}");
    // 2. Neither secret appears in the file as stored (the zip entries are compressed, so the entries are checked as well)
    let raw = std::fs::read(&archive).unwrap();
    assert!(!contains(&raw, TOKEN), "the token is in the .sxb");
    assert!(
        !contains(&raw, PROXY_PASSWORD),
        "the proxy password is in the .sxb"
    );
    let entries = entries_of(&archive);
    let names: Vec<&str> = entries.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "ApplicationConfig.json",
            "HotkeysConfig.json",
            "Secrets.enc",
            "UploadersConfig.json"
        ]
    );
    // Each entry, unpacked, is free of both secrets
    for (name, bytes) in &entries {
        assert!(!contains(bytes, TOKEN), "the token is in {name}");
        assert!(
            !contains(bytes, PROXY_PASSWORD),
            "the proxy password is in {name}"
        );
    }
    // 3. The bundle is longer than the 44 byte header and opens with the password to a text that holds both secrets
    assert!(entries["Secrets.enc"].len() > 44);
    let plain = secrets_text(&archive, PASSWORD).unwrap();
    assert!(plain.contains(TOKEN), "the token is not in the opened bundle");
    assert!(
        plain.contains(PROXY_PASSWORD),
        "the proxy password is not in the opened bundle"
    );
    // 4. Any other password is refused
    assert_eq!(secrets_text(&archive, "other"), Err(CipherError::WrongPassword));
    // 5. Without a password the export carries no bundle and no secret
    let plain_archive = scratch.file("without-password.sxb");
    let out = export(&mut app, &plain_archive, None).unwrap();
    assert_eq!(out["hasSecrets"], false, "{out}");
    let plain_entries = entries_of(&plain_archive);
    assert!(!plain_entries.contains_key("Secrets.enc"));
    assert!(!contains(&std::fs::read(&plain_archive).unwrap(), TOKEN));
    app.close();
}

/// Covers: [F-SET-14][F-SET-15][FS-02-06][R-17] export with a password, import into an empty personal folder: the token and the
/// proxy password are back in the secure store, and neither is written to a settings file
#[test]
fn an_export_with_a_password_imports_into_an_empty_folder_and_the_token_is_back_in_the_secure_store() {
    let scratch = Scratch::new();
    // 1. The first app exports its settings with a password
    let mut first = app_with_secrets();
    let archive = scratch.file("backup.sxb");
    export(&mut first, &archive, Some(PASSWORD)).unwrap();
    first.close();
    // 2. A second app starts with an empty personal folder (the harness writes only its log there)
    let mut second = Session::start(&options()).unwrap();
    when_idle(&mut second.client).unwrap();
    assert_eq!(
        folder_snapshot(&second.personal_folder)
            .keys()
            .collect::<Vec<_>>(),
        Vec::<&String>::new(),
        "the second personal folder was not empty"
    );
    // 3. The archive asks for its password; the import with it restores the secrets and asks for a restart
    let asked = import(&mut second, &archive, None).unwrap();
    assert_eq!(asked["needsPassword"], true, "{asked}");
    let done = import(&mut second, &archive, Some(PASSWORD)).unwrap();
    assert_eq!(done["secretsRestored"], true, "{done}");
    assert_eq!(done["restartRequired"], true, "{done}");
    assert_eq!(done["needsPassword"], false, "{done}");
    // 4. The secure store of the second app now holds both secrets: its own export, under a new password, carries them
    let again = scratch.file("again.sxb");
    export(&mut second, &again, Some("second password")).unwrap();
    let plain = secrets_text(&again, "second password").unwrap();
    assert!(plain.contains(TOKEN), "the token did not come back");
    assert!(
        plain.contains(PROXY_PASSWORD),
        "the proxy password did not come back"
    );
    // 5. No settings file of the second app holds a secret in plain text
    for (name, bytes) in folder_snapshot(&second.personal_folder) {
        assert!(!contains(&bytes, TOKEN), "the token is in {name}");
        assert!(
            !contains(&bytes, PROXY_PASSWORD),
            "the proxy password is in {name}"
        );
    }
    second.close();
}

/// Covers: [F-SET-15][FS-02-06][R-17] an import with a wrong password, without one, or with a damaged bundle is refused and
/// changes nothing on disk; the right password then does change it (the comparison can fail)
#[test]
fn an_import_with_a_wrong_password_is_refused_with_import_wrong_password_and_changes_nothing_on_disk() {
    let scratch = Scratch::new();
    // 1. An archive with a password, from a first app
    let mut first = app_with_secrets();
    let archive = scratch.file("backup.sxb");
    export(&mut first, &archive, Some(PASSWORD)).unwrap();
    first.close();
    // 2. A damaged copy: the same entries, the secrets bundle cut to 20 bytes (shorter than its 44 byte header)
    let damaged = scratch.file("damaged.sxb");
    let mut writer = zip::ZipWriter::new(std::fs::File::create(&damaged).unwrap());
    // Each entry is copied, the bundle shortened
    for (name, bytes) in entries_of(&archive) {
        writer
            .start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .unwrap();
        // Only the secrets bundle is cut
        let kept = if name == "Secrets.enc" {
            &bytes[..20]
        } else {
            &bytes[..]
        };
        writer.write_all(kept).unwrap();
    }
    writer.finish().unwrap();
    // 3. A second app with settings of its own on disk, so a wrong import would have something to overwrite and to copy aside
    let mut second = Session::start(&options()).unwrap();
    when_idle(&mut second.client).unwrap();
    trigger_job(
        &mut second.client,
        "settings.set",
        json!({ "section": "application", "path": "ShowTray", "value": false }),
    )
    .unwrap();
    trigger_job(&mut second.client, "settings.save", json!({ "kind": "all" })).unwrap();
    when_idle(&mut second.client).unwrap();
    // A change is saved once more by itself 500 ms after it was made (F-SET-13); that save belongs to the state before the import
    std::thread::sleep(Duration::from_millis(1500));
    when_idle(&mut second.client).unwrap();
    let before = folder_snapshot(&second.personal_folder);
    assert!(
        before.contains_key("ApplicationConfig.json"),
        "{:?}",
        before.keys()
    );
    // 4. A wrong password: the error names the wrong password, and the folder is exactly as before
    let wrong = import(&mut second, &archive, Some("wrong password")).unwrap_err();
    assert!(wrong.contains("import_wrong_password"), "{wrong}");
    when_idle(&mut second.client).unwrap();
    assert_eq!(
        folder_snapshot(&second.personal_folder),
        before,
        "a wrong password changed the disk"
    );
    // 5. No password at all: the form is asked for one, and the folder is exactly as before
    let asked = import(&mut second, &archive, None).unwrap();
    assert_eq!(asked["needsPassword"], true, "{asked}");
    assert_eq!(asked["restartRequired"], false, "{asked}");
    assert_eq!(
        folder_snapshot(&second.personal_folder),
        before,
        "a missing password changed the disk"
    );
    // 6. A damaged bundle is refused the same way, and nothing changes
    let broken = import(&mut second, &damaged, Some(PASSWORD)).unwrap_err();
    assert!(broken.contains("import_wrong_password"), "{broken}");
    assert_eq!(
        folder_snapshot(&second.personal_folder),
        before,
        "a damaged bundle changed the disk"
    );
    // 7. The refused imports restored no secret either: the second app's own export holds neither of the first app's
    let probe = scratch.file("probe.sxb");
    export(&mut second, &probe, Some("probe password")).unwrap();
    let plain = secrets_text(&probe, "probe password").unwrap();
    assert!(!plain.contains(TOKEN), "a refused import restored the token");
    // 8. The right password does import: the same comparison now sees the change
    let before_good = folder_snapshot(&second.personal_folder);
    import(&mut second, &archive, Some(PASSWORD)).unwrap();
    when_idle(&mut second.client).unwrap();
    assert_ne!(
        folder_snapshot(&second.personal_folder),
        before_good,
        "the right password changed nothing"
    );
    second.close();
}
