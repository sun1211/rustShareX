//! The commands of the settings feature (architect §7.1). `install` registers them all.
//!
//! Every file and store access happens here through [`SettingsDeps`]; the commands run one at a time, so two saves can
//! never overlap and a crash between the temp write and the rename leaves the old file in place (F-SET-10).

use crate::archive;
use crate::cleanup;
use crate::install_import;
use crate::state::{SettingsDeps, SettingsDocs, SettingsEnv, SettingsState};
use crate::store::{self, Kind};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::events::settings::{SettingsChanged, UploadersEdited};
use sx_contracts::events::tasks::TaskCompleted;
use sx_contracts::ids::DestinationId;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_contracts::shared::uploaders_config_view::UploadersConfigView;
use sx_contracts::shared::uploaders_document::{UploadersDocument, UploadersDraft};
use sx_kernel::message::message;
use sx_kernel::persist::debounce;
use sx_kernel::redact::redact;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_sharex_json::{Value, WriteOptions, read_json, write_json};

/// How long a burst of changes waits before one save (flow 02 §5).
pub const SAVE_DEBOUNCE: Duration = Duration::from_millis(500);

/// The deps of the feature; the same `Arc` for every command.
pub(crate) fn env(ctx: &Ctx) -> Result<Arc<SettingsDeps>, CommandError> {
    Ok(Arc::clone(&ctx.read::<SettingsEnv>()?.0))
}

/// A failure with a translation key; the detail is redacted before it can reach a log.
pub(crate) fn failed(key: &str, detail: &str) -> CommandError {
    CommandError::Failed {
        key: key.to_owned(),
        detail: redact(detail),
    }
}

/// The deps and the personal folder; sandbox mode disables the file commands.
pub(crate) fn enabled(ctx: &Ctx) -> Result<(Arc<SettingsDeps>, String), CommandError> {
    let deps = env(ctx)?;
    // No personal folder means sandbox mode: nothing is persisted.
    match deps.personal.clone() {
        Some(personal) => Ok((deps, personal)),
        None => Err(CommandError::Disabled(message("settings.sandbox"))),
    }
}

/// A string member of a document.
fn text_of(doc: &Value, key: &str) -> String {
    doc.as_object()
        .and_then(|o| o.get(key))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// A boolean member of a document.
pub(crate) fn flag_of(doc: &Value, key: &str) -> bool {
    doc.as_object()
        .and_then(|o| o.get(key))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// The menu settings of the application document as plain JSON: the document goes through its text form, then only the
/// members the menus read are copied; an unloaded or unreadable document gives `Null`.
fn menu_settings_of(application: &Value) -> serde_json::Value {
    // The sharex JSON value keeps the original's key order; the view needs the plain kind
    let text = write_json(application, WriteOptions::default()).unwrap_or_default();
    match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(plain) => sx_menu_model::pick_menu_settings(&plain),
        Err(_) => serde_json::Value::Null,
    }
}

/// A document member as the plain JSON kind (the view's own type), `Null` when it cannot be written.
fn plain_of(value: &Value) -> serde_json::Value {
    // The sharex JSON value keeps the original's key order; the view needs the plain kind
    let text = write_json(value, WriteOptions::default()).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or(serde_json::Value::Null)
}

/// Recomputes the shared views other features read.
fn refresh_views(ctx: &mut Ctx, deps: &SettingsDeps) -> Result<(), CommandError> {
    let docs = ctx.read::<SettingsDocs>()?.clone();
    let language = text_of(&docs.application, "Language");
    // Automatic is shown as the empty tag (the view's "automatic").
    let language = if language == "Automatic" {
        String::new()
    } else {
        language
    };
    // A custom screenshots folder wins over the default one under the personal folder.
    let screenshots = if flag_of(&docs.application, "UseCustomScreenshotsPath") {
        text_of(&docs.application, "CustomScreenshotsPath")
    } else {
        deps.personal
            .as_deref()
            .map(|p| store::api(deps).join(&[p, "Screenshots"]))
            .unwrap_or_default()
    };
    let show_tray = docs
        .application
        .as_object()
        .and_then(|o| o.get("ShowTray"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    // The two history windows keep their own search text and switches
    let group = |key: &str| {
        docs.application
            .as_object()
            .and_then(|o| o.get(key))
            .cloned()
            .unwrap_or(Value::Null)
    };
    let (history, image_history) = (group("HistorySettings"), group("ImageHistorySettings"));
    // The default destinations are part of the default task settings.
    let defaults = docs
        .application
        .as_object()
        .and_then(|o| o.get("DefaultTaskSettings"))
        .cloned()
        .unwrap_or(Value::Null);
    let destination = |key: &str| {
        let name = text_of(&defaults, key);
        (!name.is_empty()).then_some(DestinationId(name))
    };
    let uploaders = UploadersConfigView {
        image_destination: destination("ImageDestination"),
        text_destination: destination("TextDestination"),
        file_destination: destination("FileDestination"),
    };
    // The image combiner's saved layout (the window and the task menu's combine share it); `Null` when the document has none
    let combiner_options = defaults
        .as_object()
        .and_then(|o| o.get("ToolsSettings"))
        .and_then(Value::as_object)
        .and_then(|o| o.get("ImageCombinerOptions"))
        .map_or(serde_json::Value::Null, plain_of);
    // The saved FFmpeg options (the screen recording options window opens on them); `Null` when the document has none
    let ffmpeg_options = defaults
        .as_object()
        .and_then(|o| o.get("CaptureSettings"))
        .and_then(Value::as_object)
        .and_then(|o| o.get("FFmpegOptions"))
        .map_or(serde_json::Value::Null, plain_of);
    ctx.write::<AppConfigView, _>(|v| {
        *v = AppConfigView {
            language,
            screenshots_folder: screenshots,
            show_tray,
            history_remember_search: flag_of(&history, "RememberSearchText"),
            history_search_text: text_of(&history, "SearchText"),
            history_favorites: flag_of(&history, "Favorites"),
            image_history_remember_search: flag_of(&image_history, "RememberSearchText"),
            image_history_search_text: text_of(&image_history, "SearchText"),
            image_history_settings: plain_of(&image_history),
            // The menus and the main window read their switches from this copy, so an edit reaches them next frame
            menu_settings: menu_settings_of(&docs.application),
            image_combiner_options: combiner_options,
            ffmpeg_options,
        };
    })?;
    ctx.write::<UploadersConfigView, _>(|v| *v = uploaders)?;
    // The upload feature reads the document as text; an unloaded (null) document is published as empty.
    let text = if docs.uploaders.is_null() {
        String::new()
    } else {
        write_json(&docs.uploaders, WriteOptions::default()).unwrap_or_default()
    };
    ctx.write::<UploadersDocument, _>(|d| {
        // Only a changed text moves the revision, so the upload feature reloads only when it must.
        if d.text != text {
            d.text = text;
            d.revision += 1;
        }
    })?;
    Ok(())
}

/// Loads the three documents and publishes them (also used after an import or reset).
pub(crate) fn reload(ctx: &mut Ctx, deps: &SettingsDeps) -> Result<LoadOutput, CommandError> {
    let app = store::load(deps, Kind::Application, &Value::Null)
        .map_err(|e| failed("settings.load_failed", &e.to_string()))?;
    let uploaders = store::load(deps, Kind::Uploaders, &app.value)
        .map_err(|e| failed("settings.load_failed", &e.to_string()))?;
    let hotkeys = store::load(deps, Kind::Hotkeys, &app.value)
        .map_err(|e| failed("settings.load_failed", &e.to_string()))?;
    // Every unusable candidate of the three chains is reported by file name.
    let mut fallbacks = app.fallbacks.clone();
    fallbacks.extend(uploaders.fallbacks.iter().cloned());
    fallbacks.extend(hotkeys.fallbacks.iter().cloned());
    let out = LoadOutput {
        first_run: app.first_run,
        upgraded: app.upgraded,
        fallbacks: fallbacks.clone(),
    };
    ctx.write::<SettingsDocs, _>(|d| {
        d.application = app.value;
        d.uploaders = uploaders.value;
        d.hotkeys = hotkeys.value;
        d.workflow_scopes = hotkeys.scopes;
        // A new application document: readers look again
        d.revision += 1;
    })?;
    ctx.write::<SettingsState, _>(|s| {
        s.loaded = true;
        s.first_run = out.first_run;
        s.upgraded = out.upgraded;
        s.fallbacks = fallbacks;
        // The policy is read with every load, as `DisableUpload` is for the migrations
        s.update_check_disabled = store::policy_flag(deps, "DisableUpdateCheck");
    })?;
    refresh_views(ctx, deps)?;
    // Subscribers learn that everything changed.
    for kind in Kind::ALL {
        ctx.emit(SettingsChanged {
            section: kind.section().to_owned(),
        });
    }
    publish_workflows(ctx)?;
    Ok(out)
}

/// Asks the workflows feature (by command id) to take the workflow list and the default task settings from the
/// documents, so the hotkey and task windows edit what was loaded; the jobs feature takes the same defaults.
fn publish_workflows(ctx: &mut Ctx) -> Result<(), CommandError> {
    let docs = ctx.read::<SettingsDocs>()?.clone();
    let member = |doc: &Value, key: &str| doc.as_object().and_then(|o| o.get(key)).cloned();
    // The list as the document stores it (sections that use the defaults are null)
    let workflows = member(&docs.hotkeys, "Hotkeys").unwrap_or_else(|| Value::Array(Vec::new()));
    ctx.enqueue(CommandRequest {
        id: "workflows.load".into(),
        params: json!({
            "workflows": workflows,
            "defaultTaskSettings": member(&docs.application, "DefaultTaskSettings"),
            "onlyEdited": member(&docs.application, "WorkflowsOnlyShowEdited"),
        }),
    });
    publish_job_defaults(ctx)
}

/// Asks the jobs feature (by command id) to run every job with the application's default task settings from the
/// document, so a job started without a workflow of its own (menu, tray, toolbar, `-<Job>`) follows what the user set.
///
/// Original: `TaskHelpers.ExecuteJob` reads `Program.DefaultTaskSettings` at each run. Ported from: `$TS
/// packages/core/src/services/job-service.ts` `execute` (`resolveEffectiveTaskSettings(options.taskSettings ??
/// app.defaultTaskSettings, app.defaultTaskSettings)` with `app = settings.getApplication()` read per job).
pub(crate) fn publish_job_defaults(ctx: &mut Ctx) -> Result<(), CommandError> {
    let defaults = ctx
        .read::<SettingsDocs>()?
        .application
        .as_object()
        .and_then(|o| o.get("DefaultTaskSettings"))
        .cloned();
    // Only an object can carry task settings; a missing or null member keeps what the jobs feature holds
    if let Some(defaults) = defaults.filter(|d| d.as_object().is_some()) {
        ctx.enqueue(CommandRequest {
            id: "jobs.configure".into(),
            params: json!({ "defaultTaskSettings": defaults }),
        });
    }
    Ok(())
}

/// Params of `settings.load`: none.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct LoadParams {}

/// Answer of `settings.load`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadOutput {
    /// No stored version: the first start.
    pub first_run: bool,
    /// The stored version was older.
    pub upgraded: bool,
    /// Unusable files met on the way (names only).
    pub fallbacks: Vec<String>,
}

/// Loads the settings: chain, tolerant decode, secrets, migrations.
pub struct Load;

impl Command for Load {
    const ID: &'static str = "settings.load";
    type Params = LoadParams;
    type Output = LoadOutput;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.settings.load")
    }

    fn run(ctx: &mut Ctx, _p: LoadParams) -> Result<LoadOutput, CommandError> {
        let deps = env(ctx)?;
        reload(ctx, &deps)
    }
}

/// The kinds a `kind` param names (`all` or one section).
fn kinds_of(name: &str) -> Result<Vec<Kind>, CommandError> {
    // `all` saves everything; anything else must be a section name.
    if name == "all" {
        return Ok(Kind::ALL.to_vec());
    }
    // A section name selects one kind, anything else is refused.
    match Kind::parse(name) {
        Some(kind) => Ok(vec![kind]),
        None => Err(CommandError::InvalidParams("unknown section".to_owned())),
    }
}

/// Saves `kinds`; a failure keeps the memory state and the old files (F-APP-22).
pub(crate) fn save_kinds(
    ctx: &mut Ctx,
    deps: &SettingsDeps,
    kinds: &[Kind],
) -> Result<SaveOutput, CommandError> {
    // Sandbox mode persists nothing and is not an error.
    if deps.personal.is_none() {
        return Ok(SaveOutput {
            ok: true,
            saved: Vec::new(),
            hint: None,
        });
    }
    let docs = ctx.read::<SettingsDocs>()?.clone();
    let mut saved = Vec::new();
    let mut failure: Option<(String, Option<&'static str>)> = None;
    // Each file is saved in order; the first failure stops the run.
    for kind in kinds {
        // The document of the kind being saved.
        let doc = match kind {
            Kind::Application => &docs.application,
            Kind::Uploaders => &docs.uploaders,
            Kind::Hotkeys => &docs.hotkeys,
        };
        // A document that was never loaded has nothing to save.
        if doc.is_null() {
            continue;
        }
        // Splitting the secrets off can fail on a malformed document.
        let prepared = match store::prepare(deps, *kind, doc, docs.workflow_scopes) {
            Ok(p) => p,
            Err(e) => {
                failure = Some((e.to_string(), None));
                break;
            }
        };
        // Secrets first, in one batch; the file never holds them.
        if let Err(e) = store::store_secrets(deps, &prepared.batches) {
            failure = Some((e.to_string(), store::hint_for(&e)));
            break;
        }
        // Sandbox mode has no location, so nothing is written.
        let Some((folder, file)) = store::locate(deps, *kind, &docs.application) else {
            continue;
        };
        // A failed write is reported with its hint and stops the run.
        if let Err(e) = store::write_file(deps, &folder, &file, &prepared.text) {
            failure = Some((e.to_string(), store::hint_for(&e)));
            break;
        }
        saved.push(kind.section().to_owned());
        // The store now holds one scope per saved workflow.
        if *kind == Kind::Hotkeys {
            let count = store::workflow_count(doc);
            ctx.write::<SettingsDocs, _>(|d| d.workflow_scopes = count)?;
        }
    }
    let ok = failure.is_none();
    let hint = failure.as_ref().and_then(|(_, h)| *h);
    // The failure detail is logged redacted; the state keeps keys only.
    if let Some((detail, _)) = &failure {
        tracing::warn!(detail = %redact(detail), "settings save failed");
    }
    // The first failure is told; the saves after it stay quiet until one works again
    if !ok && ctx.read::<SettingsState>()?.last_error.is_none() {
        ctx.enqueue(CommandRequest {
            id: "notifications.show_tip".into(),
            params: json!({ "text": SAVE_FAILED }),
        });
    }
    let count = saved.len() as u64;
    ctx.write::<SettingsState, _>(|s| {
        s.saves += count;
        s.last_error = (!ok).then(|| "settings.save_failed".to_owned());
        s.last_hint = hint.map(str::to_owned);
    })?;
    Ok(SaveOutput { ok, saved, hint })
}

/// What the user is told when the settings could not be written.
const SAVE_FAILED: &str = "The settings could not be saved. Check that the ShareX folder can be written and that the disk is not full.";

/// Params of `settings.save`.
#[derive(Deserialize, Serialize)]
#[serde(default)]
pub struct SaveParams {
    /// `application`, `uploaders`, `hotkeys` or `all`.
    pub kind: String,
}

impl Default for SaveParams {
    fn default() -> Self {
        Self {
            kind: "all".to_owned(),
        }
    }
}

/// Answer of `settings.save`.
#[derive(Serialize)]
pub struct SaveOutput {
    /// Every requested file was written.
    pub ok: bool,
    /// Sections written.
    pub saved: Vec<String>,
    /// Hint key when the OS refused (`antivirus-or-folder-access`).
    pub hint: Option<&'static str>,
}

/// Saves one section or all of them.
pub struct Save;

impl Command for Save {
    const ID: &'static str = "settings.save";
    type Params = SaveParams;
    type Output = SaveOutput;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.settings.save")
    }

    fn run(ctx: &mut Ctx, p: SaveParams) -> Result<SaveOutput, CommandError> {
        let deps = env(ctx)?;
        let kinds = kinds_of(&p.kind)?;
        save_kinds(ctx, &deps, &kinds)
    }
}

/// Params of `settings.set`.
#[derive(Deserialize, Serialize)]
pub struct SetParams {
    /// `application`, `uploaders` or `hotkeys`.
    pub section: String,
    /// Dotted path of the key (`A.B`).
    pub path: String,
    /// The new value.
    pub value: serde_json::Value,
}

/// Sets one value of a document after the schema accepted it, then saves after a pause.
pub struct Set;

/// Whether `path` names a key of the schema: every segment is a field and every inner one holds a class.
fn known_path(class: &str, path: &str) -> bool {
    let mut current = sx_config::class(class);
    let mut parts = path.split('.').peekable();
    // Each segment must be a field of the class reached so far.
    while let Some(part) = parts.next() {
        // An unknown member (or a non-object parent) means the path is not a setting.
        let Some(field) = current.and_then(|c| c.fields.iter().find(|f| f.key == part)) else {
            return false;
        };
        // The last segment ends the walk; an inner one must hold a class to go on.
        if parts.peek().is_none() {
            return true;
        }
        // Only a class can be walked into; a scalar has no members.
        current = match field.ty {
            sx_config::Ty::Object(name) => sx_config::class(name),
            sx_config::Ty::Bool
            | sx_config::Ty::Int
            | sx_config::Ty::Float
            | sx_config::Ty::Str
            | sx_config::Ty::Opaque
            | sx_config::Ty::Enum(_)
            | sx_config::Ty::Flags(_)
            | sx_config::Ty::List(_)
            // The path goes on below a non-class, so it is no setting.
            | sx_config::Ty::Dict(_) => return false,
        };
    }
    false
}

/// Walks `path` through nested objects (creating absent ones) and replaces the leaf.
fn set_path(doc: &mut Value, path: &str, value: Value) -> Option<()> {
    let mut node = doc;
    let mut parts = path.split('.').peekable();
    // One segment per round.
    while let Some(part) = parts.next() {
        let object = node.as_object_mut()?;
        // The last segment is replaced, the others are walked.
        if parts.peek().is_none() {
            object.insert(part, value);
            return Some(());
        }
        // An absent (or null) inner object is created so a default-valued class can be edited.
        if object.get(part).is_none_or(Value::is_null) {
            object.insert(part, Value::Object(sx_sharex_json::Object::new()));
        }
        node = object.get_mut(part)?;
    }
    None
}

impl Command for Set {
    const ID: &'static str = "settings.set";
    type Params = SetParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.settings.set")
    }

    fn run(ctx: &mut Ctx, p: SetParams) -> Result<(), CommandError> {
        let deps = env(ctx)?;
        let kind = Kind::parse(&p.section)
            .ok_or_else(|| CommandError::InvalidParams("unknown section".to_owned()))?;
        let new =
            read_json(&p.value.to_string()).map_err(|_| CommandError::InvalidParams("value".to_owned()))?;
        // The kind being edited selects the document to change.
        let mut doc = match kind {
            Kind::Application => ctx.read::<SettingsDocs>()?.application.clone(),
            Kind::Uploaders => ctx.read::<SettingsDocs>()?.uploaders.clone(),
            Kind::Hotkeys => ctx.read::<SettingsDocs>()?.hotkeys.clone(),
        };
        // Nothing can be set before the first load.
        if doc.is_null() {
            return Err(CommandError::Disabled(message("settings.not_loaded")));
        }
        // An unknown key is refused rather than invented.
        if !known_path(kind.class(), &p.path) {
            return Err(CommandError::InvalidParams("path".to_owned()));
        }
        set_path(&mut doc, &p.path, new).ok_or_else(|| CommandError::InvalidParams("path".to_owned()))?;
        // The schema must accept the value: a wrong type or an unknown enum name is refused, never stored.
        let decoded = sx_config::decode_class(kind.class(), &doc)
            .map_err(|_| CommandError::InvalidParams("value".to_owned()))?;
        let prefix = format!("{}.", p.path);
        let bad = decoded.issues.iter().any(|i| {
            i.path == p.path || i.path.starts_with(&prefix) || p.path.starts_with(&format!("{}.", i.path))
        });
        // A value the schema flagged is refused.
        if bad {
            return Err(CommandError::InvalidParams("value".to_owned()));
        }
        // The accepted document replaces the loaded one of its kind.
        ctx.write::<SettingsDocs, _>(|d| match kind {
            // Readers of the application document look again
            Kind::Application => {
                d.application = doc;
                d.revision += 1;
            }
            Kind::Uploaders => d.uploaders = doc,
            Kind::Hotkeys => d.hotkeys = doc,
        })?;
        refresh_views(ctx, &deps)?;
        ctx.emit(SettingsChanged {
            section: kind.section().to_owned(),
        });
        // The workflows resolve their sections against the defaults, so a changed default reaches them
        if kind == Kind::Application
            && (p.path.starts_with("DefaultTaskSettings") || p.path == "WorkflowsOnlyShowEdited")
        {
            publish_workflows(ctx)?;
        }
        // A burst of edits saves once, 500 ms after the last (F-SET-13).
        debounce(
            ctx,
            &format!("settings.save.{}", kind.section()),
            SAVE_DEBOUNCE,
            CommandRequest {
                id: "settings.save".into(),
                params: json!({ "kind": kind.section() }),
            },
        );
        Ok(())
    }
}

/// Params of `settings.reset`: none.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ResetParams {}

/// Answer of `settings.reset`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestartOutput {
    /// The app has to restart for the change to take effect.
    pub restart_required: bool,
}

/// Deletes the settings files and their `.temp` copies (backups stay), clears their secrets and restores defaults.
pub struct Reset;

impl Command for Reset {
    const ID: &'static str = "settings.reset";
    type Params = ResetParams;
    type Output = RestartOutput;

    fn metadata() -> CommandMeta {
        CommandMeta {
            destructive: true,
            ..CommandMeta::new("cmd.settings.reset")
        }
    }

    fn run(ctx: &mut Ctx, _p: ResetParams) -> Result<RestartOutput, CommandError> {
        let (deps, _personal) = enabled(ctx)?;
        let docs = ctx.read::<SettingsDocs>()?.clone();
        let path_api = store::api(&deps);
        // 1. The files and their temp copies; a missing file is fine, backups are kept.
        for kind in Kind::ALL {
            // Sandbox mode has no files to delete.
            if let Some((folder, file)) = store::locate(&deps, kind, &docs.application) {
                let target = path_api.join(&[&folder, &file]);
                let temp = format!("{target}.temp");
                // The file and its temp copy go; backups stay.
                for path in [target, temp] {
                    deps.fs
                        .delete(Path::new(&path))
                        .map_err(|e| failed("settings.reset_failed", &e.to_string()))?;
                }
            }
        }
        // 2. The secrets of every scope go with them (labelled addition: a reset must not keep old tokens).
        let mut scopes = vec!["app".to_owned(), "uploaders".to_owned()];
        scopes.extend((0..docs.workflow_scopes).map(store::workflow_scope));
        let empty: Vec<_> = scopes.into_iter().map(|s| (s, Default::default())).collect();
        store::store_secrets(&deps, &empty).map_err(|e| failed("settings.reset_failed", &e.to_string()))?;
        // 3. Defaults again (workflows get the OS defaults). Not a reload: the kept backups would bring the old values back.
        let fresh = store::defaults(&deps).map_err(|e| failed("settings.reset_failed", &e.to_string()))?;
        ctx.write::<SettingsDocs, _>(|d| *d = fresh)?;
        refresh_views(ctx, &deps)?;
        // Every section tells the others that it changed.
        for kind in Kind::ALL {
            ctx.emit(SettingsChanged {
                section: kind.section().to_owned(),
            });
        }
        // The jobs run with the restored defaults from now on, not only after the restart
        publish_job_defaults(ctx)?;
        ctx.write::<SettingsState, _>(|s| s.restart_required = true)?;
        Ok(RestartOutput {
            restart_required: true,
        })
    }
}

/// Params of `settings.export`.
#[derive(Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ExportParams {
    /// Where to write the `.sxb`.
    pub path: String,
    /// Include the three settings files.
    pub settings: bool,
    /// Include `History.db`.
    pub history: bool,
    /// Encrypts and includes the secrets; without it no secret is exported.
    pub password: Option<String>,
}

impl Default for ExportParams {
    fn default() -> Self {
        Self {
            path: String::new(),
            settings: true,
            history: false,
            password: None,
        }
    }
}

/// Answer of `settings.export`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOutput {
    /// The archive size.
    pub bytes: usize,
    /// The archive carries an encrypted secrets bundle.
    pub has_secrets: bool,
}

/// Exports a `.sxb` backup (F-SET-14, deviation X3).
pub struct Export;

impl Command for Export {
    const ID: &'static str = "settings.export";
    type Params = ExportParams;
    type Output = ExportOutput;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.settings.export")
    }

    fn run(ctx: &mut Ctx, p: ExportParams) -> Result<ExportOutput, CommandError> {
        let (deps, _personal) = enabled(ctx)?;
        // Exporting nothing is a mistake, not an empty archive.
        if !p.settings && !p.history {
            return Err(CommandError::InvalidParams("nothing selected".to_owned()));
        }
        // Without a destination there is nothing to write.
        if p.path.trim().is_empty() {
            return Err(CommandError::InvalidParams("path".to_owned()));
        }
        // The files are saved first so the archive holds what the app holds.
        if p.settings {
            let out = save_kinds(ctx, &deps, &Kind::ALL)?;
            // A failed save must not produce an archive of stale files.
            if !out.ok {
                return Err(failed("settings.save_failed", "save before export failed"));
            }
        }
        let docs = ctx.read::<SettingsDocs>()?.clone();
        let (bytes, has_secrets) = archive::build(&deps, &docs, &p)?;
        deps.fs
            .write_atomic(Path::new(&p.path), &bytes, false)
            .map_err(|e| failed("settings.export_failed", &e.to_string()))?;
        Ok(ExportOutput {
            bytes: bytes.len(),
            has_secrets,
        })
    }
}

/// Params of `settings.import`.
#[derive(Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ImportParams {
    /// The `.sxb` to import.
    pub path: String,
    /// The password of the secrets bundle.
    pub password: Option<String>,
    /// Restore `History.db` too (decision Q3: only on request).
    pub restore_history: bool,
}

/// Answer of `settings.import`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportOutput {
    /// The archive has secrets and no password was given; nothing was changed.
    pub needs_password: bool,
    /// The app has to restart for the import to take effect.
    pub restart_required: bool,
    /// `History.db` was restored.
    pub history_restored: bool,
    /// Secrets were restored to the store.
    pub secrets_restored: bool,
}

/// Imports a `.sxb` backup (F-SET-15).
pub struct Import;

impl Command for Import {
    const ID: &'static str = "settings.import";
    type Params = ImportParams;
    type Output = ImportOutput;

    fn metadata() -> CommandMeta {
        CommandMeta {
            destructive: true,
            ..CommandMeta::new("cmd.settings.import")
        }
    }

    fn run(ctx: &mut Ctx, p: ImportParams) -> Result<ImportOutput, CommandError> {
        let (deps, _personal) = enabled(ctx)?;
        let docs = ctx.read::<SettingsDocs>()?.clone();
        let out = archive::restore(&deps, &docs, &p)?;
        // A password is still needed: nothing was touched.
        if out.needs_password {
            return Ok(out);
        }
        // The new files are loaded like a start-up (secrets joined, migrations run).
        reload(ctx, &deps)?;
        ctx.write::<SettingsState, _>(|s| s.restart_required = true)?;
        Ok(out)
    }
}

/// Params of `settings.cleanup`: none.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct CleanupParams {}

/// Answer of `settings.cleanup`.
#[derive(Serialize)]
pub struct CleanupOutput {
    /// Files and folders removed.
    pub removed: usize,
}

/// Start-up cleanup: temp folder, backups and logs keep-count (F-SET-17).
pub struct Cleanup;

impl Command for Cleanup {
    const ID: &'static str = "settings.cleanup";
    type Params = CleanupParams;
    type Output = CleanupOutput;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.settings.cleanup")
    }

    fn run(ctx: &mut Ctx, _p: CleanupParams) -> Result<CleanupOutput, CommandError> {
        let (deps, personal) = enabled(ctx)?;
        let docs = ctx.read::<SettingsDocs>()?.clone();
        Ok(CleanupOutput {
            removed: cleanup::run(&deps, &personal, &docs.application),
        })
    }
}

/// Registers every command and the reaction to a finished task.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    ins.command::<Load>()?;
    ins.command::<Save>()?;
    ins.command::<Set>()?;
    ins.command::<Reset>()?;
    ins.command::<Export>()?;
    ins.command::<Import>()?;
    ins.command::<Cleanup>()?;
    install_import::install(ins)?;
    ins.command::<TaskFinished>()?;
    ins.command::<ApplyUploaders>()?;
    // An edit made on the upload pages becomes the settings document and is saved like any other change.
    ins.subscribe::<UploadersEdited>(|_event, _view, reactions| {
        reactions.enqueue(CommandRequest {
            id: ApplyUploaders::ID.into(),
            params: json!({}),
        });
    });
    // F-TASK-08: a finished task asks for the save; the command decides by the setting.
    ins.subscribe::<TaskCompleted>(|_event, _view, reactions| {
        reactions.enqueue(CommandRequest {
            id: TaskFinished::ID.into(),
            params: json!({}),
        });
    });
    Ok(())
}

/// Params of `settings.task_finished`: none.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct TaskFinishedParams {}

/// Saves everything after a task when `SaveSettingsAfterTaskCompleted` is on. Only the event reaction sends it.
pub struct TaskFinished;

impl Command for TaskFinished {
    const ID: &'static str = "settings.task_finished";
    type Params = TaskFinishedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[],
            reaction_safe: true,
            ..CommandMeta::new("cmd.settings.task_finished")
        }
    }

    fn run(ctx: &mut Ctx, _p: TaskFinishedParams) -> Result<(), CommandError> {
        let deps = env(ctx)?;
        let wanted = flag_of(
            &ctx.read::<SettingsDocs>()?.application,
            "SaveSettingsAfterTaskCompleted",
        );
        // The setting decides; the "queue is idle" check belongs to the tasks feature (R4-07).
        if wanted {
            save_kinds(ctx, &deps, &Kind::ALL)?;
        }
        Ok(())
    }
}

/// Params of `settings.uploaders.apply`: none (the draft is a shared slice).
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ApplyUploadersParams {}

/// Takes the upload feature's draft over as the uploaders document. Only the `UploadersEdited` reaction sends it.
pub struct ApplyUploaders;

impl Command for ApplyUploaders {
    const ID: &'static str = "settings.uploaders.apply";
    type Params = ApplyUploadersParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[],
            reaction_safe: true,
            ..CommandMeta::new("cmd.settings.uploaders.apply")
        }
    }

    fn run(ctx: &mut Ctx, _p: ApplyUploadersParams) -> Result<(), CommandError> {
        let deps = env(ctx)?;
        // Nothing can be applied before the first load.
        if ctx.read::<SettingsDocs>()?.uploaders.is_null() {
            return Err(CommandError::Disabled(message("settings.not_loaded")));
        }
        let text = ctx.read::<UploadersDraft>()?.text.clone();
        let doc = read_json(&text).map_err(|_| CommandError::InvalidParams("draft".to_owned()))?;
        // The schema must accept the whole document, as it does for `settings.set`.
        sx_config::decode_class(Kind::Uploaders.class(), &doc)
            .map_err(|_| CommandError::InvalidParams("draft".to_owned()))?;
        ctx.write::<SettingsDocs, _>(|d| d.uploaders = doc)?;
        refresh_views(ctx, &deps)?;
        ctx.emit(SettingsChanged {
            section: Kind::Uploaders.section().to_owned(),
        });
        // The same debounced save as a `settings.set` (F-SET-13).
        debounce(
            ctx,
            "settings.save.uploaders",
            SAVE_DEBOUNCE,
            CommandRequest {
                id: "settings.save".into(),
                params: json!({ "kind": Kind::Uploaders.section() }),
            },
        );
        Ok(())
    }
}
