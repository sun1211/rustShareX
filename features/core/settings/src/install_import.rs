//! Import of an existing ShareX installation (R4-02, F-SET-20, F-SET-19): detect, inspect and import the original's
//! (or the `$TS` app's) settings folder. Everything is read-only on the source; the target is saved through the normal
//! save path so secrets end up in the store and never in the JSON (FS-02-12).
//!
//! Original: none (rebuild feature). Ported from: `$TS packages/core/src/services/import-service.ts`.

use crate::commands::{enabled, env, failed, publish_job_defaults, reload, save_kinds};
use crate::state::{LegacySecretDecryptor, SettingsDeps, SettingsDocs};
use crate::store::{self, Kind};
use serde::{Deserialize, Serialize};
use std::path::Path;
use sx_config::decode_class;
use sx_config::import_report::{kinded_values, looks_like_windows_path, oauth_accounts};
use sx_config::platform::Platform as ConfigOs;
use sx_config::uploaders::secrets::split_secrets;
use sx_contracts::events::settings::SettingsChanged;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, InstallError, Installer};
use sx_sharex_json::{StoredSecret, Value, classify_secret};

/// Integrations the user has to switch on again; they are machine state, not settings.
pub const INTEGRATIONS_TO_REAPPLY: [&str; 5] = [
    "Run at startup",
    "Explorer shell menu",
    "Send to menu",
    "Browser extension",
    "Steam shortcut",
];

/// The importable items.
const ITEMS: [&str; 6] = [
    "settings",
    "workflows",
    "destinations",
    "customUploaders",
    "history",
    "imageEffects",
];

/// Params of `settings.install.inspect`.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct InspectParams {
    /// The folder to look at; the default candidates are searched when absent.
    pub folder: Option<String>,
}

/// What an inspection found.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectOutput {
    /// `found`, `nothing-found` or `unreadable`.
    pub status: &'static str,
    /// The folder that has an `ApplicationConfig.json` (the first candidate that does).
    pub folder: Option<String>,
}

/// The folders to look in: the given one, or the defaults without duplicates.
fn candidates(deps: &SettingsDeps, given: Option<String>) -> Vec<String> {
    // An explicit folder replaces the search.
    if let Some(folder) = given.filter(|f| !f.trim().is_empty()) {
        return vec![folder];
    }
    let mut seen: Vec<String> = Vec::new();
    // Defaults keep their order, duplicates are dropped.
    for folder in &deps.install_candidates {
        // A folder listed twice is looked at once.
        if !seen.contains(folder) {
            seen.push(folder.clone());
        }
    }
    seen
}

/// Looks for an installation (detect + inspect).
pub struct Inspect;

impl Command for Inspect {
    const ID: &'static str = "settings.install.inspect";
    type Params = InspectParams;
    type Output = InspectOutput;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.settings.install.inspect")
    }

    fn run(ctx: &mut Ctx, p: InspectParams) -> Result<InspectOutput, CommandError> {
        let deps = env(ctx)?;
        let api = store::api(&deps);
        // The first folder that holds an ApplicationConfig.json is the installation.
        for folder in candidates(&deps, p.folder) {
            let file = api.join(&[&folder, store::APPLICATION_FILE]);
            // A candidate without the main file is not an installation.
            if !store::exists(&deps, &file) {
                continue;
            }
            // The file must be usable through the same chain as a normal load.
            let usable = store::read_chain(
                &deps,
                &folder,
                store::APPLICATION_FILE,
                Some(&api.join(&[&folder, "Backup"])),
            )
            .value
            .is_some();
            // The first candidate with the file decides.
            return Ok(InspectOutput {
                // An existing file no fallback can read is reported as such.
                status: if usable { "found" } else { "unreadable" },
                folder: Some(folder),
            });
        }
        Ok(InspectOutput {
            status: "nothing-found",
            folder: None,
        })
    }
}

/// Params of `settings.install.import`.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ImportInstallParams {
    /// The installation's settings folder.
    pub folder: String,
    /// Items to import: `settings`, `workflows`, `destinations`, `customUploaders`, `history`, `imageEffects`.
    pub items: Vec<String>,
}

/// The outcome of one item.
#[derive(Serialize)]
pub struct ItemResult {
    /// The item name.
    pub item: String,
    /// `done` or `skipped`.
    pub status: &'static str,
    /// Why it was skipped.
    pub reason: Option<String>,
    /// What a finished item brought (`ApplicationConfig.json`, `3 workflows`).
    pub detail: Option<String>,
}

/// A value of an imported document that is kept but does nothing on this machine.
#[derive(Serialize)]
pub struct InertEntry {
    /// The document (`ApplicationConfig`, `HotkeysConfig`, `UploadersConfig`).
    pub file: String,
    /// The dotted key.
    pub key: String,
    /// `path`, `device` or `font`.
    pub kind: &'static str,
    /// The value as stored.
    pub value: String,
}

/// What an import did. Secret entries are names (`File:Dotted.Path`), never values.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    /// One entry per item, in order.
    pub items: Vec<ItemResult>,
    /// Secrets that were in plain text and moved to the secret store.
    pub secrets_moved: Vec<String>,
    /// Secrets that could not be decrypted and must be entered again.
    pub secrets_to_reenter: Vec<String>,
    /// Integrations to switch on again.
    pub integrations_to_reapply: Vec<&'static str>,
    /// Values that import but do nothing on this machine.
    pub inert: Vec<InertEntry>,
    /// OAuth2 accounts that hold a sign-in: their tokens were issued to the original app's client, so they connect again.
    pub accounts_to_reconnect: Vec<String>,
}

/// Imports the chosen items.
pub struct ImportInstall;

/// Replaces every DPAPI-protected string by its plain text, or blanks it and lists its name.
fn scrub(
    value: &mut Value,
    path: &str,
    decryptor: Option<&dyn LegacySecretDecryptor>,
    reenter: &mut Vec<String>,
) {
    // Strings are checked, containers are walked, other scalars have no secret.
    match value {
        Value::String(text) => {
            // Only a DPAPI blob needs work.
            if let StoredSecret::Dpapi(blob) = classify_secret(text) {
                // A blob this OS cannot open is blanked; the user types the secret again.
                match decryptor.and_then(|d| d.decrypt(&blob)) {
                    Some(plain) => *text = plain,
                    None => {
                        text.clear();
                        reenter.push(path.to_owned());
                    }
                }
            }
        }
        Value::Array(items) => {
            // List items are addressed as `[i]`.
            for (i, item) in items.iter_mut().enumerate() {
                scrub(item, &format!("{path}[{i}]"), decryptor, reenter);
            }
        }
        Value::Object(object) => {
            let keys: Vec<String> = object.keys().map(str::to_owned).collect();
            // Members are addressed by dotted names.
            for key in keys {
                let child = format!("{path}.{key}");
                // A member that vanished is skipped.
                if let Some(member) = object.get_mut(&key) {
                    scrub(member, &child, decryptor, reenter);
                }
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// One source document of the installation.
struct Source {
    /// Decoded and scrubbed; `None` when the file is missing or unusable.
    value: Option<Value>,
}

/// Reads and prepares one source document; secret names are added to the report lists.
fn read_source(
    deps: &SettingsDeps,
    folder: &str,
    kind: Kind,
    file: &str,
    moved: &mut Vec<String>,
    reenter: &mut Vec<String>,
) -> Source {
    let api = store::api(deps);
    let chain = store::read_chain(deps, folder, file, Some(&api.join(&[folder, "Backup"])));
    // The same fallback chain as a normal load; nothing usable means the item is skipped.
    let Some(raw) = chain.value else {
        return Source { value: None };
    };
    // A document the schema cannot decode is not usable.
    let Ok(decoded) = decode_class(kind.class(), &raw) else {
        // The item is skipped.
        return Source { value: None };
    };
    let mut value = decoded.value;
    scrub(&mut value, file, deps.legacy_decryptor.as_deref(), reenter);
    store::migrate(deps, kind, &mut value);
    list_plain_secrets(kind, file, &value, moved);
    Source { value: Some(value) }
}

/// The names of the plain secrets a document holds (they move to the store on the next save).
fn list_plain_secrets(kind: Kind, file: &str, value: &Value, moved: &mut Vec<String>) {
    // Each scope's keys are `<scope>.<path>`; the report shows `File:path`.
    let mut add = |class: &str, scope: &str, doc: &Value, prefix: &str| {
        // A document that cannot be split has no listable secrets.
        if let Ok(split) = split_secrets(class, doc, scope) {
            // One entry per secret name.
            for key in split.secrets.keys() {
                let path = key.strip_prefix(&format!("{scope}.")).unwrap_or(key);
                moved.push(format!("{file}:{prefix}{path}"));
            }
        }
    };
    // Each kind keeps its secrets in its own scope(s).
    match kind {
        Kind::Application => add(kind.class(), "app", value, ""),
        Kind::Uploaders => add(kind.class(), "uploaders", value, ""),
        Kind::Hotkeys => {
            let list = value
                .as_object()
                .and_then(|o| o.get("Hotkeys"))
                .and_then(Value::as_array)
                .unwrap_or(&[]);
            // Each workflow has its own scope.
            for (i, item) in list.iter().enumerate() {
                // A workflow without task settings has no secrets.
                if let Some(task) = item
                    .as_object()
                    .and_then(|o| o.get("TaskSettings"))
                    .filter(|t| !t.is_null())
                {
                    add(
                        "TaskSettings",
                        &store::workflow_scope(i),
                        task,
                        &format!("Hotkeys[{i}].TaskSettings."),
                    );
                }
            }
        }
    }
}

/// Copies the members of `from` selected by `keep` into `into`.
fn merge_members(into: &mut Value, from: &Value, keep: impl Fn(&str) -> bool) {
    // Both sides must be objects to merge.
    let (Some(target), Some(source)) = (into.as_object_mut(), from.as_object()) else {
        // Nothing to merge.
        return;
    };
    // Only the selected members are taken over.
    for (key, value) in source.iter() {
        // A member outside the selection stays as it is.
        if keep(key) {
            target.insert(key, value.clone());
        }
    }
}

/// The number of entries of the list member `key` (0 when it is absent).
fn count_of(doc: &Value, key: &str) -> usize {
    doc.as_object()
        .and_then(|o| o.get(key))
        .and_then(Value::as_array)
        .map_or(0, <[Value]>::len)
}

/// A skipped item.
fn skipped(item: &str, reason: &str) -> ItemResult {
    ItemResult {
        item: item.to_owned(),
        status: "skipped",
        reason: Some(reason.to_owned()),
        detail: None,
    }
}

/// A finished item with what it brought.
fn done(item: &str, detail: &str) -> ItemResult {
    ItemResult {
        item: item.to_owned(),
        status: "done",
        reason: None,
        detail: Some(detail.to_owned()),
    }
}

/// The values of `value` (an instance of `class`) that import but do nothing on this machine: a path that does not resolve
/// (a Windows path counts as unresolvable off Windows), and a device or font of a foreign machine.
///
/// Ported from: `$TS import-service.ts` `findInert` + `isUsable` (no list of known devices or fonts exists here, so they follow `foreign`).
fn find_inert(deps: &SettingsDeps, class: &str, file: &str, value: &Value) -> Vec<InertEntry> {
    let kinded = kinded_values(class, value);
    let windows_here = deps.os == ConfigOs::Windows;
    // A config is foreign when it holds a Windows path and this machine is not Windows: device and font names do not carry over
    let foreign = !windows_here
        && kinded
            .iter()
            .any(|k| k.kind == "path" && looks_like_windows_path(&k.value));
    // Keep the values that cannot be used here
    kinded
        .into_iter()
        .filter(|k| {
            // A path must resolve here; a Windows path never does off Windows
            if k.kind == "path" {
                (looks_like_windows_path(&k.value) && !windows_here) || !store::exists(deps, &k.value)
            } else {
                // A device or font is unusable when the config came from another OS
                foreign
            }
        })
        .map(|k| InertEntry {
            file: file.to_owned(),
            key: k.key,
            kind: k.kind,
            value: k.value,
        })
        .collect()
}

/// Imports the history database when there is one and the target has none (importing twice changes nothing).
fn import_history(deps: &SettingsDeps, folder: &str, personal: &str) -> ItemResult {
    let api = store::api(deps);
    let source = api.join(&[folder, "History.db"]);
    // The database is preferred; the json/xml formats go through the history feature's legacy import.
    if !store::exists(deps, &source) {
        let legacy = ["History.json", "History.xml"]
            .iter()
            .any(|f| store::exists(deps, &api.join(&[folder, f])));
        // Only a legacy format changes the reason.
        return if legacy {
            skipped("history", "legacy history format: use the history import")
        } else {
            skipped("history", "no history file found")
        };
    }
    let target = api.join(&[personal, "History.db"]);
    // An existing history is never overwritten.
    if store::exists(deps, &target) {
        return skipped("history", "history already present");
    }
    // A failed copy is reported, never fatal for the other items.
    match deps.fs.copy(Path::new(&source), Path::new(&target)) {
        Ok(()) => done("history", "History.db"),
        Err(_) => skipped("history", "history could not be copied"),
    }
}

/// Copies the image-effect presets without overwriting existing ones.
fn import_effects(deps: &SettingsDeps, folder: &str, personal: &str) -> ItemResult {
    let api = store::api(deps);
    let source = api.join(&[folder, "ImageEffects"]);
    // No folder means no presets.
    let Ok(entries) = deps.fs.list(Path::new(&source)) else {
        // Reported as skipped.
        return skipped("imageEffects", "no ImageEffects folder");
    };
    let target = api.join(&[personal, "ImageEffects"]);
    // The target folder must exist before files go in.
    if deps.fs.create_dir_all(Path::new(&target)).is_err() {
        // Reported as skipped.
        return skipped("imageEffects", "ImageEffects could not be created");
    }
    // Files only; a preset that already exists is the user's and stays.
    let mut copied = 0;
    // One round per preset file
    for entry in entries.into_iter().filter(|e| !e.is_dir) {
        let to = api.join(&[&target, &entry.name]);
        // An existing preset is not overwritten.
        if !store::exists(deps, &to) {
            let _ = deps
                .fs
                .copy(Path::new(&api.join(&[&source, &entry.name])), Path::new(&to));
            copied += 1;
        }
    }
    done("imageEffects", &format!("{copied} effect presets"))
}

impl Command for ImportInstall {
    const ID: &'static str = "settings.install.import";
    type Params = ImportInstallParams;
    type Output = ImportReport;

    fn metadata() -> CommandMeta {
        CommandMeta {
            destructive: true,
            ..CommandMeta::new("cmd.settings.install.import")
        }
    }

    fn run(ctx: &mut Ctx, p: ImportInstallParams) -> Result<ImportReport, CommandError> {
        // Unknown item names are refused up front.
        if p.items.iter().any(|i| !ITEMS.contains(&i.as_str())) {
            return Err(CommandError::InvalidParams("items".to_owned()));
        }
        // An import without a folder has nothing to read.
        if p.folder.trim().is_empty() {
            return Err(CommandError::InvalidParams("folder".to_owned()));
        }
        let mut report = ImportReport {
            items: Vec::new(),
            secrets_moved: Vec::new(),
            secrets_to_reenter: Vec::new(),
            integrations_to_reapply: INTEGRATIONS_TO_REAPPLY.to_vec(),
            inert: Vec::new(),
            accounts_to_reconnect: Vec::new(),
        };
        let deps = env(ctx)?;
        // Sandbox mode persists nothing, so every item is skipped.
        if deps.personal.is_none() {
            report.items = ITEMS.iter().map(|i| skipped(i, "sandbox mode")).collect();
            return Ok(report);
        }
        let (deps, personal) = enabled(ctx)?;
        // The target documents must be loaded before pieces of them are replaced.
        if ctx.read::<SettingsDocs>()?.application.is_null() {
            reload(ctx, &deps)?;
        }
        let mut docs = ctx.read::<SettingsDocs>()?.clone();
        let want = |item: &str| p.items.iter().any(|i| i == item);
        let (mut moved, mut reenter) = (Vec::new(), Vec::new());
        // Each source file is read once even when two items share it.
        let mut uploaders_src: Option<Source> = None;
        let mut changed = Vec::new();
        // One round per importable item, in the fixed order.
        for item in ITEMS {
            // 1. Items that were not chosen are reported and skipped.
            if !want(item) {
                report.items.push(skipped(item, "not selected"));
                continue;
            }
            // The item decides which source and which target document are involved.
            match item {
                "settings" | "workflows" => {
                    // Settings come from the application file, workflows from the hotkeys file.
                    let (kind, file) = if item == "settings" {
                        (Kind::Application, store::APPLICATION_FILE)
                    } else {
                        (Kind::Hotkeys, store::HOTKEYS_FILE)
                    };
                    let source = read_source(&deps, &p.folder, kind, file, &mut moved, &mut reenter);
                    // A missing or unusable file skips the item.
                    match source.value {
                        Some(value) => {
                            // The values that do nothing on this machine are reported
                            report
                                .inert
                                .extend(find_inert(&deps, kind.class(), kind.class(), &value));
                            // What the item brought: the file, or the number of workflows
                            let detail = if kind == Kind::Application {
                                file.to_owned()
                            } else {
                                format!("{} workflows", count_of(&value, "Hotkeys"))
                            };
                            // The imported document replaces the one of its kind.
                            if kind == Kind::Application {
                                docs.application = value;
                                // Readers of the application document look again
                                docs.revision += 1;
                            } else {
                                docs.hotkeys = value;
                            }
                            changed.push(kind);
                            report.items.push(done(item, &detail));
                        }
                        None => report.items.push(skipped(item, &format!("{file} not found"))),
                    }
                }
                "destinations" | "customUploaders" => {
                    // One read serves both items, and its inert values are listed once
                    let first_read = uploaders_src.is_none();
                    let source = uploaders_src.get_or_insert_with(|| {
                        read_source(
                            &deps,
                            &p.folder,
                            Kind::Uploaders,
                            store::UPLOADERS_FILE,
                            &mut moved,
                            &mut reenter,
                        )
                    });
                    // A missing or unusable uploaders file skips the item.
                    match &source.value {
                        Some(value) => {
                            // The first read lists the values that do nothing on this machine
                            if first_read {
                                report.inert.extend(find_inert(
                                    &deps,
                                    Kind::Uploaders.class(),
                                    Kind::Uploaders.class(),
                                    value,
                                ));
                            }
                            let custom = item == "customUploaders";
                            // Imported destinations bring their signed-in accounts
                            if !custom {
                                report
                                    .accounts_to_reconnect
                                    .extend(oauth_accounts(Kind::Uploaders.class(), value));
                            }
                            // Custom uploaders are one member; destinations are everything else.
                            merge_members(&mut docs.uploaders, value, |key| {
                                (key == "CustomUploadersList") == custom
                            });
                            // The kind is saved once however many items touched it.
                            if !changed.contains(&Kind::Uploaders) {
                                changed.push(Kind::Uploaders);
                            }
                            // The destinations are the file; the custom uploaders are counted
                            let detail = if custom {
                                format!("{} custom uploaders", count_of(value, "CustomUploadersList"))
                            } else {
                                store::UPLOADERS_FILE.to_owned()
                            };
                            report.items.push(done(item, &detail));
                        }
                        None => report
                            .items
                            .push(skipped(item, &format!("{} not found", store::UPLOADERS_FILE))),
                    }
                }
                "history" => report.items.push(import_history(&deps, &p.folder, &personal)),
                _ => report.items.push(import_effects(&deps, &p.folder, &personal)),
            }
        }
        report.secrets_moved = moved;
        report.secrets_to_reenter = reenter;
        // 2. The imported documents replace the loaded ones and are saved (secrets move to the store).
        if !changed.is_empty() {
            ctx.write::<SettingsDocs, _>(|d| *d = docs)?;
            // Every changed kind tells the others.
            for kind in &changed {
                ctx.emit(SettingsChanged {
                    section: kind.section().to_owned(),
                });
            }
            // Imported application settings carry their own default task settings, which the jobs run with from now on
            if changed.contains(&Kind::Application) {
                publish_job_defaults(ctx)?;
            }
            let out = save_kinds(ctx, &deps, &changed)?;
            // A failed save leaves the old files and is reported.
            if !out.ok {
                return Err(failed("settings.save_failed", "save after install import failed"));
            }
        }
        Ok(report)
    }
}

/// Registers the install import commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    ins.command::<Inspect>()?;
    ins.command::<ImportInstall>()?;
    Ok(())
}
