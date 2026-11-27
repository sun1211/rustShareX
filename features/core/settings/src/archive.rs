//! `.sxb` settings archives: export and import (flow 02 §6, deviation X3 secrets opt-in and encrypted).
//!
//! Original: `SettingManager.Export/Import`. Ported from: `$TS packages/core/src/services/backup-service.ts`.

use crate::commands::{ExportParams, ImportOutput, ImportParams, failed};
use crate::state::{SettingsDeps, SettingsDocs};
use crate::store::{self, Kind};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use sx_kernel::CommandError;
use sx_sharex_json::{Value, read_json};
use sx_zip_safe::{SxbContents, read_sxb, write_sxb};

/// The file name of the history database inside the personal folder.
pub const HISTORY_FILE: &str = "History.db";

/// The prefixes a secrets bundle may carry; anything else is refused so an archive cannot write arbitrary keys.
const ALLOWED_PREFIXES: [&str; 4] = ["app.", "uploaders.", "workflow.", "__secret-index__."];

/// Every secret of the store as `key → value`, indexes included.
fn collect_secrets(deps: &SettingsDeps, docs: &SettingsDocs) -> BTreeMap<String, String> {
    let mut scopes = vec!["app".to_owned(), "uploaders".to_owned()];
    scopes.extend((0..docs.workflow_scopes).map(store::workflow_scope));
    let mut all = BTreeMap::new();
    // Each scope contributes its values and its index.
    for scope in scopes {
        let values = store::read_scope(deps, &scope);
        // A scope with no secrets has no index either.
        if values.is_empty() {
            continue;
        }
        let keys: Vec<&String> = values.keys().collect();
        // The index lets a restore find every key it has to write back.
        if let Ok(index) = serde_json::to_string(&keys) {
            all.insert(store::index_key(&scope), index);
        }
        all.extend(values);
    }
    all
}

/// Builds the archive bytes and whether it carries secrets.
pub fn build(
    deps: &Arc<SettingsDeps>,
    docs: &SettingsDocs,
    p: &ExportParams,
) -> Result<(Vec<u8>, bool), CommandError> {
    let mut contents = SxbContents::default();
    let mut has_secrets = false;
    // 1. The three files, `{}` when one is missing.
    if p.settings {
        let read_text = |kind: Kind| -> String {
            store::locate(deps, kind, &docs.application)
                .map(|(folder, file)| store::api(deps).join(&[&folder, &file]))
                .and_then(|path| deps.fs.read(Path::new(&path)).ok())
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .unwrap_or_else(|| "{}".to_owned())
        };
        contents.application_config = Some(read_text(Kind::Application));
        contents.uploaders_config = Some(read_text(Kind::Uploaders));
        contents.hotkeys_config = Some(read_text(Kind::Hotkeys));
    }
    // 2. The history database when asked and present.
    if p.history {
        let personal = deps.personal.clone().unwrap_or_default();
        let path = store::api(deps).join(&[&personal, HISTORY_FILE]);
        contents.history = deps.fs.read(Path::new(&path)).ok();
    }
    // 3. Secrets only with settings and a password, and only encrypted (a history-only archive has none).
    let password = p.password.as_deref().filter(|s| !s.is_empty());
    // Secrets travel only when settings are exported and a password protects them.
    if let (true, Some(password)) = (p.settings, password) {
        // Without a cipher a plain-text secret could be the only option, so the export is refused.
        let cipher = deps
            .cipher
            .as_ref()
            .ok_or_else(|| failed("settings.export_no_cipher", "no cipher configured"))?;
        let plain = serde_json::to_vec(&collect_secrets(deps, docs))
            .map_err(|e| failed("settings.export_failed", &e.to_string()))?;
        contents.secrets_blob = Some(
            cipher
                .encrypt(password, &plain)
                .map_err(|e| failed("settings.export_failed", &e))?,
        );
        has_secrets = true;
    }
    let bytes = write_sxb(&contents).map_err(|e| failed("settings.export_failed", &e.to_string()))?;
    Ok((bytes, has_secrets))
}

/// A config text that parses as an object.
fn valid_config(text: &str) -> bool {
    read_json(text).is_ok_and(|v: Value| v.as_object().is_some())
}

/// Restores an archive. Everything is validated and decrypted before the first write.
pub fn restore(
    deps: &Arc<SettingsDeps>,
    docs: &SettingsDocs,
    p: &ImportParams,
) -> Result<ImportOutput, CommandError> {
    let invalid = || failed("settings.import_invalid", "not a settings backup");
    // 1. Read and sort the archive.
    let bytes = deps
        .fs
        .read(Path::new(&p.path))
        .map_err(|e| failed("settings.import_unreadable", &e.to_string()))?;
    let contents = read_sxb(&bytes).map_err(|_| invalid())?;
    // 2. A backup with nothing to restore is not one.
    let configs = [
        (Kind::Application, &contents.application_config),
        (Kind::Uploaders, &contents.uploaders_config),
        (Kind::Hotkeys, &contents.hotkeys_config),
    ];
    let wants_history = p.restore_history && contents.history.is_some();
    // An archive with nothing to restore is not a settings archive.
    if configs.iter().all(|(_, text)| text.is_none()) && !wants_history {
        // Refused before anything is written.
        return Err(invalid());
    }
    // 3. Every config must parse before anything is replaced.
    if configs
        .iter()
        .any(|(_, text)| text.as_deref().is_some_and(|t| !valid_config(t)))
    {
        // A broken config stops the import before the first write.
        return Err(invalid());
    }
    // 4. The secrets: a password is needed, and a wrong one stops the import untouched.
    let mut restored: Option<BTreeMap<String, String>> = None;
    // Only an archive that carries secrets needs the password.
    if let Some(blob) = &contents.secrets_blob {
        let password = p.password.as_deref().filter(|s| !s.is_empty());
        // No password yet: ask for it, change nothing.
        let Some(password) = password else {
            // The answer tells the caller to ask again.
            return Ok(ImportOutput {
                needs_password: true,
                restart_required: false,
                history_restored: false,
                secrets_restored: false,
            });
        };
        let cipher = deps
            .cipher
            .as_ref()
            .ok_or_else(|| failed("settings.import_no_cipher", "no cipher configured"))?;
        let plain = cipher
            .decrypt(password, blob)
            .map_err(|_| failed("settings.import_wrong_password", "decryption failed"))?;
        let map: BTreeMap<String, String> = serde_json::from_slice(&plain)
            .map_err(|_| failed("settings.import_wrong_password", "bundle unreadable"))?;
        // Keys outside the known scopes are refused.
        if map
            .keys()
            .any(|k| !ALLOWED_PREFIXES.iter().any(|prefix| k.starts_with(prefix)))
        {
            // A key outside the known scopes could overwrite foreign secrets.
            return Err(invalid());
        }
        restored = Some(map);
    }
    let personal = deps.personal.clone().unwrap_or_default();
    let path_api = store::api(deps);
    let backups = store::backup_folder(deps, &personal);
    let now = deps.clock.now_ms();
    // 5. Each replaced file is copied to Backup/<name>-before-import-<now>.json first.
    for (kind, text) in configs {
        // A kind the archive does not hold is left as it is.
        let Some(text) = text else { continue };
        // Without a target location (sandbox) there is nothing to write.
        let Some((folder, file)) = store::locate(deps, kind, &docs.application) else {
            continue;
        };
        let target = path_api.join(&[&folder, &file]);
        // The file being replaced is kept aside first.
        if store::exists(deps, &target) {
            let stem = file.strip_suffix(".json").unwrap_or(&file);
            let copy = path_api.join(&[&backups, &format!("{stem}-before-import-{now}.json")]);
            deps.fs
                .create_dir_all(Path::new(&backups))
                .and_then(|()| deps.fs.copy(Path::new(&target), Path::new(&copy)))
                .map_err(|e| failed("settings.import_failed", &e.to_string()))?;
        }
        store::write_file(deps, &folder, &file, text)
            .map_err(|e| failed("settings.import_failed", &e.to_string()))?;
    }
    // 6. The secrets, in one batch, indexes included.
    if let Some(map) = &restored {
        let entries: Vec<(String, String)> = map.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        deps.secrets
            .set_many(&entries, &[])
            .map_err(|e| failed("settings.import_failed", &e.to_string()))?;
    }
    // 7. History only when asked and present.
    let mut history_restored = false;
    // The history database is replaced only on request.
    if let (true, Some(history)) = (p.restore_history, &contents.history) {
        let target = path_api.join(&[&personal, HISTORY_FILE]);
        deps.fs
            .write_atomic(Path::new(&target), history, true)
            .map_err(|e| failed("settings.import_failed", &e.to_string()))?;
        history_restored = true;
    }
    Ok(ImportOutput {
        needs_password: false,
        restart_required: true,
        history_restored,
        secrets_restored: restored.is_some(),
    })
}

/// What a chosen archive needs from the user before it is imported.
#[derive(Default)]
pub struct Inspected {
    /// The archive carries an encrypted secrets bundle.
    pub needs_password: bool,
    /// The archive carries `History.db`.
    pub has_history: bool,
}

/// Reads an archive far enough to know which questions the import dialog has to ask; nothing is written.
pub fn inspect(deps: &Arc<SettingsDeps>, path: &str) -> Result<Inspected, CommandError> {
    // 1. The file must be readable.
    let bytes = deps
        .fs
        .read(Path::new(path))
        .map_err(|e| failed("settings.import_unreadable", &e.to_string()))?;
    // 2. It must be an archive; the same refusal as the import itself.
    let contents =
        read_sxb(&bytes).map_err(|_| failed("settings.import_invalid", "not a settings backup"))?;
    Ok(Inspected {
        needs_password: contents.secrets_blob.is_some(),
        has_history: contents.history.is_some(),
    })
}
