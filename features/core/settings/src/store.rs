//! Reading and writing the three settings files and their secrets (flow 02 §1-§5). Pure functions over
//! [`SettingsDeps`]; the commands call them and own all state changes.
//!
//! Original: `SettingManager.cs`. Ported from: `$TS packages/core/src/services/settings-service.ts`.

use crate::state::{SettingsDeps, SettingsDocs};
use std::collections::BTreeMap;
use std::path::Path;
use sx_config::application::{self, CLASS as APPLICATION_CLASS};
use sx_config::backup::naming::{load_candidates, weekly_backup_name};
use sx_config::deviations::{apply_application_deviations, apply_hotkeys_deviations};
use sx_config::migrations::{MigrationContext, migrate_application_config, migrate_hotkeys_config};
use sx_config::paths::PathApi;
use sx_config::platform::Platform as ConfigOs;
use sx_config::uploaders::file_name::{UploadersFileRequest, resolve_uploaders_config_file};
use sx_config::uploaders::secrets::{join_secrets, split_secrets};
use sx_config::versions::is_first_run;
use sx_config::workflows::hotkey::create_default_hotkeys_config;
use sx_config::workflows::list::cleanup_workflows;
use sx_config::{ConfigError, decode_class, default_value};
use sx_platform::error::PlatformError;
use sx_sharex_json::{Value, WriteOptions, read_json, write_json};

/// File name of the main settings.
pub const APPLICATION_FILE: &str = "ApplicationConfig.json";
/// File name of the workflows.
pub const HOTKEYS_FILE: &str = "HotkeysConfig.json";
/// File name of the shared uploaders settings.
pub const UPLOADERS_FILE: &str = "UploadersConfig.json";
/// Class of the uploaders file.
pub const UPLOADERS_CLASS: &str = "UploadersConfig";
/// Class of the workflows file.
pub const HOTKEYS_CLASS: &str = "HotkeysConfig";
/// The hint key for a save refused by the OS (antivirus, Controlled Folder Access, read-only folder).
pub const HINT_FOLDER_ACCESS: &str = "antivirus-or-folder-access";

/// One of the three settings files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `ApplicationConfig.json`.
    Application,
    /// `UploadersConfig.json` (or the machine-specific copy).
    Uploaders,
    /// `HotkeysConfig.json`.
    Hotkeys,
}

impl Kind {
    /// Every kind, in save order.
    pub const ALL: [Kind; 3] = [Kind::Application, Kind::Uploaders, Kind::Hotkeys];

    /// The section name carried by `SettingsChanged`.
    pub fn section(self) -> &'static str {
        match self {
            Kind::Application => "application",
            Kind::Uploaders => "uploaders",
            Kind::Hotkeys => "hotkeys",
        }
    }

    /// Parses a section name.
    pub fn parse(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.section() == name)
    }

    /// The schema class.
    pub fn class(self) -> &'static str {
        match self {
            Kind::Application => APPLICATION_CLASS,
            Kind::Uploaders => UPLOADERS_CLASS,
            Kind::Hotkeys => HOTKEYS_CLASS,
        }
    }
}

/// The OS-flavoured path helper.
pub fn api(deps: &SettingsDeps) -> PathApi {
    PathApi::new(deps.os)
}

/// The backup folder: `<personal>/Backup`.
pub fn backup_folder(deps: &SettingsDeps, personal: &str) -> String {
    api(deps).join(&[personal, "Backup"])
}

/// A file exists (any kind).
pub fn exists(deps: &SettingsDeps, path: &str) -> bool {
    deps.fs.stat(Path::new(path)).is_ok()
}

/// A folder setting; blank means "use the personal folder".
fn custom_folder(app: &Value, key: &str) -> Option<String> {
    app.as_object()
        .and_then(|o| o.get(key))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Folder and file name of a kind; `None` in sandbox mode. The uploaders file is machine-specific when asked.
pub fn locate(deps: &SettingsDeps, kind: Kind, app: &Value) -> Option<(String, String)> {
    let personal = deps.personal.as_deref()?;
    // Each kind has its own file and folder.
    match kind {
        // The main settings never move.
        Kind::Application => Some((personal.to_owned(), APPLICATION_FILE.to_owned())),
        Kind::Hotkeys => {
            let folder = custom_folder(app, "CustomHotkeysConfigPath").unwrap_or_else(|| personal.to_owned());
            Some((folder, HOTKEYS_FILE.to_owned()))
        }
        Kind::Uploaders => {
            let folder =
                custom_folder(app, "CustomUploadersConfigPath").unwrap_or_else(|| personal.to_owned());
            let machine = app
                .as_object()
                .and_then(|o| o.get("UseMachineSpecificUploadersConfig"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let path_api = api(deps);
            // Existence is asked of the folder the file lives in.
            let probe = |name: &str| exists(deps, &path_api.join(&[&folder, name]));
            let choice = resolve_uploaders_config_file(&UploadersFileRequest {
                use_machine_specific: machine,
                machine_name: &deps.machine_name,
                platform: deps.os,
                exists: &probe,
            });
            // A first use of the machine file starts as a copy of the shared one (best effort).
            if choice.copy_from_shared {
                let from = path_api.join(&[&folder, UPLOADERS_FILE]);
                let to = path_api.join(&[&folder, &choice.file_name]);
                let _ = deps.fs.copy(Path::new(&from), Path::new(&to));
            }
            Some((folder, choice.file_name))
        }
    }
}

/// The text of a file when it is a usable settings object; `Err(true)` = the file exists but is unusable.
fn read_usable(deps: &SettingsDeps, path: &str) -> Result<Value, bool> {
    // The file may be missing (normal) or unreadable (a fallback event).
    let bytes = match deps.fs.read(Path::new(path)) {
        Ok(bytes) => bytes,
        // A missing file is normal, not a fallback event.
        Err(PlatformError::NotFound(_)) => return Err(false),
        // Anything else means the file is there but cannot be read.
        Err(_) => return Err(true),
    };
    // An empty file is the typical crash leftover.
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Err(true);
    }
    // Bytes that are not text cannot be a JSON document.
    let Ok(text) = String::from_utf8(bytes) else {
        // The file exists but is unusable.
        return Err(true);
    };
    // The text must parse to an object.
    match read_json(&text) {
        // Only an object is a settings document.
        Ok(value) if value.as_object().is_some() => Ok(value),
        Ok(_) | Err(_) => Err(true),
    }
}

/// What the candidate chain produced.
pub struct Candidate {
    /// The parsed file; `None` = every candidate failed (defaults).
    pub value: Option<Value>,
    /// File names of candidates that existed but were unusable.
    pub fallbacks: Vec<String>,
}

/// The load chain: file → `.temp` → per-save backup → newest weekly backup (F-SET-06).
pub fn read_chain(deps: &SettingsDeps, folder: &str, file: &str, backups: Option<&str>) -> Candidate {
    let path_api = api(deps);
    let file_path = path_api.join(&[folder, file]);
    // The names present in the backup folder pick the newest weekly one.
    let names: Vec<String> = backups
        .and_then(|b| deps.fs.list(Path::new(b)).ok())
        .map(|entries| {
            entries
                .into_iter()
                .filter(|e| !e.is_dir)
                .map(|e| e.name)
                .collect()
        })
        .unwrap_or_default();
    let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let sep = path_api.sep().to_string();
    let candidates = load_candidates(&file_path, backups, &name_refs, &sep);
    let mut fallbacks = Vec::new();
    // The first usable candidate wins; an unusable one is remembered by name.
    for candidate in candidates {
        // A usable file ends the search, a broken one is noted, a missing one is passed.
        match read_usable(deps, &candidate) {
            Ok(value) => {
                // The usable file is the answer, with the broken ones seen on the way.
                return Candidate {
                    value: Some(value),
                    fallbacks,
                };
            }
            Err(true) => fallbacks.push(path_api.basename(&candidate)),
            Err(false) => {}
        }
    }
    Candidate {
        value: None,
        fallbacks,
    }
}

/// The key under which the names of one scope's secrets are listed.
pub fn index_key(scope: &str) -> String {
    format!("__secret-index__.{scope}")
}

/// The secrets of one scope, found through its index (an unreadable store yields none).
pub fn read_scope(deps: &SettingsDeps, scope: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    // No index (or an unreadable store) means no secrets.
    let Ok(Some(index)) = deps.secrets.get(&index_key(scope)) else {
        // An empty map.
        return map;
    };
    let keys: Vec<String> = serde_json::from_str(&index).unwrap_or_default();
    // Each listed key that still has a value is returned.
    for key in keys {
        // A key without a value is skipped.
        if let Ok(Some(value)) = deps.secrets.get(&key) {
            map.insert(key, value);
        }
    }
    map
}

/// The store keys a scope lists in its index.
pub fn indexed_keys(deps: &SettingsDeps, scope: &str) -> Vec<String> {
    match deps.secrets.get(&index_key(scope)) {
        Ok(Some(index)) => serde_json::from_str(&index).unwrap_or_default(),
        Ok(None) | Err(_) => Vec::new(),
    }
}

/// The scope of workflow `i`.
pub fn workflow_scope(i: usize) -> String {
    format!("workflow.{i}")
}

/// How many workflows a hotkeys document holds.
pub fn workflow_count(doc: &Value) -> usize {
    doc.as_object()
        .and_then(|o| o.get("Hotkeys"))
        .and_then(Value::as_array)
        .map_or(0, <[Value]>::len)
}

/// The documents of a fresh install: schema defaults, and the OS default workflows.
pub fn defaults(deps: &SettingsDeps) -> Result<SettingsDocs, ConfigError> {
    Ok(SettingsDocs {
        application: default_value(APPLICATION_CLASS)?,
        uploaders: default_value(UPLOADERS_CLASS)?,
        hotkeys: create_default_hotkeys_config(deps.os)?,
        workflow_scopes: 0,
        revision: 0,
    })
}

/// The migration inputs.
fn migration_context(deps: &SettingsDeps) -> MigrationContext {
    MigrationContext {
        current_version: deps.application_version.clone(),
        disable_upload: policy_flag(deps, "DisableUpload"),
        is_64_bit: deps.is_64_bit,
    }
}

/// An administrator policy switched on.
pub fn policy_flag(deps: &SettingsDeps, name: &str) -> bool {
    // An unreadable policy source means no policy.
    deps.policy
        .read()
        .ok()
        .and_then(|map| map.get(name).and_then(serde_json::Value::as_bool))
        .unwrap_or(false)
}

/// One loaded document with what the load learned.
pub struct Loaded {
    /// The migrated document with secrets joined back in.
    pub value: Value,
    /// No stored `ApplicationVersion` (only meaningful for the application document).
    pub first_run: bool,
    /// The stored version was older than this build.
    pub upgraded: bool,
    /// Unusable candidate file names.
    pub fallbacks: Vec<String>,
    /// Workflows that had secret scopes (hotkeys only).
    pub scopes: usize,
}

/// The stored `ApplicationVersion` of a raw document.
fn stored_version(raw: Option<&Value>) -> Option<String> {
    raw.and_then(Value::as_object)
        .and_then(|o| o.get("ApplicationVersion"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// Loads one kind: chain, tolerant decode, secrets, migrations.
pub fn load(deps: &SettingsDeps, kind: Kind, app: &Value) -> Result<Loaded, ConfigError> {
    // Sandbox mode reads nothing and starts from defaults.
    let chain = match locate(deps, kind, app) {
        Some((folder, file)) => {
            // The backups of the personal folder serve every file.
            let backups = deps.personal.as_deref().map(|p| backup_folder(deps, p));
            read_chain(deps, &folder, &file, backups.as_deref())
        }
        None => Candidate {
            value: None,
            fallbacks: Vec::new(),
        },
    };
    let stored = stored_version(chain.value.as_ref());
    let first_run = is_first_run(stored.as_deref());
    let upgraded = sx_config::versions::is_upgrade(stored.as_deref(), &deps.application_version);
    let mut scopes = 0;
    // What was read decides the starting document.
    let mut value = match (&chain.value, kind) {
        // No usable file: workflows start from the OS defaults, the others from schema defaults.
        (None, Kind::Hotkeys) => create_default_hotkeys_config(deps.os)?,
        (None, Kind::Application | Kind::Uploaders) => default_value(kind.class())?,
        (Some(raw), _) => decode_class(kind.class(), raw)?.value,
    };
    // Each kind joins its secrets and runs its own migrations.
    match kind {
        Kind::Application => {
            value = join_scope(deps, APPLICATION_CLASS, value, "app")?;
            migrate_application_config(&mut value, &migration_context(deps));
            // X17: date-time screenshot names instead of the original's factory patterns
            apply_application_deviations(&mut value);
        }
        Kind::Uploaders => {
            value = join_scope(deps, UPLOADERS_CLASS, value, "uploaders")?;
        }
        Kind::Hotkeys => {
            scopes = join_workflows(deps, &mut value)?;
            migrate_hotkeys_config(&mut value, &migration_context(deps));
            // X17: the same date-time names for the task settings of every workflow
            apply_hotkeys_deviations(&mut value);
        }
    }
    Ok(Loaded {
        value,
        first_run,
        upgraded,
        fallbacks: chain.fallbacks,
        scopes,
    })
}

/// Runs the upgrade migrations of a kind over a document (used by the loader and by install import).
pub fn migrate(deps: &SettingsDeps, kind: Kind, value: &mut Value) {
    // Each kind has its own migrations, then the deviations of this build
    match kind {
        Kind::Application => {
            migrate_application_config(value, &migration_context(deps));
            // X17 applies to an imported document too
            apply_application_deviations(value);
        }
        Kind::Hotkeys => {
            migrate_hotkeys_config(value, &migration_context(deps));
            // X17 applies to an imported document too
            apply_hotkeys_deviations(value);
        }
        // The uploaders file has no version migrations.
        Kind::Uploaders => {}
    }
}

/// Puts the stored secrets of a scope back into a document (stored values win over plain text left in the file).
fn join_scope(deps: &SettingsDeps, class: &str, value: Value, scope: &str) -> Result<Value, ConfigError> {
    let secrets = read_scope(deps, scope);
    // Nothing stored: a plaintext file keeps its values until the next save moves them.
    if secrets.is_empty() {
        return Ok(value);
    }
    join_secrets(class, &value, scope, &secrets)
}

/// Joins the secrets of every workflow; returns how many workflows there are.
fn join_workflows(deps: &SettingsDeps, config: &mut Value) -> Result<usize, ConfigError> {
    // A config without a workflow list has no workflow secrets.
    let Some(Value::Array(items)) = config.as_object_mut().and_then(|o| o.get_mut("Hotkeys")) else {
        // Zero workflows.
        return Ok(0);
    };
    let count = items.len();
    // Each workflow's task settings have their own scope.
    for (i, item) in items.iter_mut().enumerate() {
        // A workflow without task settings has no secrets.
        let Some(task) = item.as_object_mut().and_then(|o| o.get_mut("TaskSettings")) else {
            continue;
        };
        // A null section has nothing to join.
        if task.is_null() {
            continue;
        }
        *task = join_scope(deps, "TaskSettings", task.clone(), &workflow_scope(i))?;
    }
    Ok(count)
}

/// A document ready to write plus the secrets to move to the store.
pub struct Prepared {
    /// The JSON text for the file.
    pub text: String,
    /// Scope → (secrets, previous keys of that scope).
    pub batches: Vec<(String, BTreeMap<String, String>)>,
}

/// Splits secrets out of a document, stamps versions and cleans workflows (everything before any write).
pub fn prepare(
    deps: &SettingsDeps,
    kind: Kind,
    doc: &Value,
    old_workflows: usize,
) -> Result<Prepared, ConfigError> {
    let mut batches = Vec::new();
    // The public document is the input without its secrets; every scope lists what was split off.
    let mut public = match kind {
        Kind::Application | Kind::Uploaders => {
            // The scope names the store keys of this file.
            let scope = if kind == Kind::Application {
                "app"
            } else {
                "uploaders"
            };
            let split = split_secrets(kind.class(), doc, scope)?;
            batches.push((scope.to_owned(), split.secrets));
            split.public
        }
        Kind::Hotkeys => {
            let mut config = doc.clone();
            let mut list: Vec<Value> = config
                .as_object()
                .and_then(|o| o.get("Hotkeys"))
                .and_then(Value::as_array)
                .map(<[Value]>::to_vec)
                .unwrap_or_default();
            let count = list.len();
            // Each workflow's secrets go to its own scope.
            for (i, item) in list.iter_mut().enumerate() {
                let scope = workflow_scope(i);
                let mut secrets = BTreeMap::new();
                // A workflow without task settings has no secrets.
                if let Some(task) = item
                    .as_object_mut()
                    .and_then(|o| o.get_mut("TaskSettings"))
                    .filter(|t| !t.is_null())
                {
                    let split = split_secrets("TaskSettings", task, &scope)?;
                    *task = split.public;
                    secrets = split.secrets;
                }
                batches.push((scope, secrets));
            }
            // Scopes of workflows that no longer exist are emptied too.
            for i in count..old_workflows {
                batches.push((workflow_scope(i), BTreeMap::new()));
            }
            // F-SET-12: only overridden sections are stored.
            let cleaned = cleanup_workflows(&list);
            // The cleaned list goes back into the document.
            if let Some(object) = config.as_object_mut() {
                object.insert("Hotkeys", Value::Array(cleaned));
            }
            config
        }
    };
    application::stamp_versions(&mut public, &deps.application_version);
    // The rebuild stamp is only meaningful next to the application version; the other files carry both too.
    let text = write_json(&public, WriteOptions::default()).map_err(ConfigError::from)?;
    Ok(Prepared { text, batches })
}

/// Writes the secrets of the batches as one store call; removed keys are the old index minus the new set.
pub fn store_secrets(
    deps: &SettingsDeps,
    batches: &[(String, BTreeMap<String, String>)],
) -> Result<(), PlatformError> {
    let mut entries = Vec::new();
    let mut removed = Vec::new();
    // One index entry per scope lists the keys so the next load (and the next save's diff) finds them.
    for (scope, secrets) in batches {
        let old = indexed_keys(deps, scope);
        removed.extend(old.into_iter().filter(|k| !secrets.contains_key(k)));
        entries.extend(secrets.iter().map(|(k, v)| (k.clone(), v.clone())));
        // A scope without secrets leaves nothing in the store.
        if secrets.is_empty() {
            // No secrets: the index itself goes away.
            removed.push(index_key(scope));
        } else {
            let keys: Vec<&String> = secrets.keys().collect();
            let json =
                serde_json::to_string(&keys).map_err(|_| PlatformError::Invalid("secret index".into()))?;
            entries.push((index_key(scope), json));
        }
    }
    deps.secrets.set_many(&entries, &removed)
}

/// Writes a settings file: temp, verify, back up the old file, replace, weekly backup (F-SET-10/11).
pub fn write_file(deps: &SettingsDeps, folder: &str, file: &str, text: &str) -> Result<(), PlatformError> {
    let path_api = api(deps);
    let target = path_api.join(&[folder, file]);
    let temp = format!("{target}.temp");
    // 1. The folder must exist.
    deps.fs.create_dir_all(Path::new(folder))?;
    // 2. The new text goes to the temp file first; the old file is untouched until the rename.
    deps.fs.write_atomic(Path::new(&temp), text.as_bytes(), false)?;
    // 3. The temp file must read back as JSON before it replaces anything.
    let back = deps.fs.read(Path::new(&temp))?;
    let valid = String::from_utf8(back)
        .ok()
        .and_then(|t| read_json(&t).ok())
        .is_some();
    // A temp file that does not read back is never moved over the good file.
    if !valid {
        // The old file stays intact.
        return Err(PlatformError::Invalid(
            "verification of the temp file failed".into(),
        ));
    }
    // 4. The backups live in the personal folder (sandbox mode never saves).
    let backups = deps.personal.as_deref().map(|p| backup_folder(deps, p));
    // 5. The file being replaced becomes the per-save backup.
    if let Some(backups) = backups.as_ref().filter(|_| exists(deps, &target)) {
        deps.fs.create_dir_all(Path::new(backups))?;
        deps.fs
            .copy(Path::new(&target), Path::new(&path_api.join(&[backups, file])))?;
    }
    // 6. The replacement.
    deps.fs.rename(Path::new(&temp), Path::new(&target))?;
    // 7. One weekly backup per ISO week; it is a convenience, so a failure does not fail the save.
    if let Some(backups) = &backups {
        let name = weekly_backup_name(
            file,
            i64::try_from(deps.clock.now_ms()).unwrap_or(0),
            deps.clock.utc_offset_minutes(),
        );
        // The folder is made first; a failure skips the weekly copy only.
        if deps.fs.create_dir_all(Path::new(backups)).is_ok() {
            let _ = deps
                .fs
                .write_if_absent(Path::new(&path_api.join(&[backups, &name])), text.as_bytes());
        }
    }
    Ok(())
}

/// The hint key for a failure the user can act on (EACCES/EPERM/denied/not found).
pub fn hint_for(error: &PlatformError) -> Option<&'static str> {
    // Typed errors first, then the OS message text.
    match error {
        PlatformError::Permission(_) | PlatformError::NotFound(_) => Some(HINT_FOLDER_ACCESS),
        PlatformError::Io(_)
        | PlatformError::Invalid(_)
        | PlatformError::Unsupported(_)
        | PlatformError::AlreadyExists(_)
        | PlatformError::Cancelled
        | PlatformError::TimedOut => {
            let text = error.to_string().to_lowercase();
            ["eacces", "eperm", "access", "denied", "not found"]
                .iter()
                .any(|needle| text.contains(needle))
                .then_some(HINT_FOLDER_ACCESS)
        }
    }
}

/// The OS of this build's path rules, for callers building deps.
pub fn host_os() -> ConfigOs {
    // The compile-time target OS names the path rules.
    if cfg!(windows) {
        ConfigOs::Windows
    } else if cfg!(target_os = "macos") {
        ConfigOs::Macos
    } else {
        ConfigOs::Linux
    }
}
