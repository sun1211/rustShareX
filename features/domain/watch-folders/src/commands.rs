//! The commands of the watch-folders feature (architect §7.1): `sync` and `update` register the watches, `created`
//! and `ready` handle one file, `dispose` stops everything.

use crate::model::{Owner, OwnerRef, signature};
use crate::rules::{DuplicateFilter, Readiness, wait_until_ready};
use crate::state::{WatchDeps, WatchEnv, WatchState};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use sx_config::paths::{VariableContext, expand_folder_variables};
use sx_contracts::cancel::{Cancel, CancelToken};
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_kernel::inbox::InboxItem;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_platform::fs::{FileSystem, WatchKind, WatchSink, WatchSpec};

/// Origins of a file event: only the platform watcher.
const WATCH_ONLY: &[Origin] = &[Origin::Watch];
/// Origins of a completion: only the job that ends.
const JOB_ONLY: &[Origin] = &[Origin::Job];

/// Registers every command of the feature.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // Registration of the folders, their teardown, and the two steps of one file event
    ins.command::<Sync>()?;
    ins.command::<Update>()?;
    ins.command::<Dispose>()?;
    ins.command::<Created>()?;
    ins.command::<Ready>()?;
    Ok(())
}

/// The folder text with `%Variables%` expanded (`ExpandFolderVariables`).
fn expand(deps: &WatchDeps, text: &str) -> String {
    let mut context = VariableContext::default();
    // The special folders come first, then the process environment
    context
        .special_folders
        .insert("MyDocuments".to_owned(), deps.documents.display().to_string());
    context.env.extend(std::env::vars());
    // `%UserProfile%` is the home folder on every OS
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        context
            .env
            .insert("UserProfile".to_owned(), home.to_string_lossy().into_owned());
    }
    expand_folder_variables(text, &context)
}

/// Whether `root` is an existing folder.
fn is_folder(fs: &dyn FileSystem, root: &str) -> bool {
    fs.stat(Path::new(root)).is_ok_and(|s| s.is_dir)
}

/// The sink of one watch: only created files, the same path once per second, then a `created` command.
fn sink(deps: Arc<WatchDeps>, generation: u64, owner: OwnerRef, move_files: bool) -> WatchSink {
    let duplicates = Mutex::new(DuplicateFilter::default());
    Box::new(move |event| {
        // Only creations count; the platform already applied the file name filter
        if event.kind != WatchKind::Created {
            return;
        }
        let now = u64::try_from(deps.clock.now().as_millis()).unwrap_or(u64::MAX);
        // The same path within a second is one event
        if duplicates
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_duplicate(&event.path, now)
        {
            // The same file reported again within the window is one event
            return;
        }
        // Before the runtime is connected nobody can handle the file
        let Some(sender) = deps.inbox.sender() else { return };
        sender.post(InboxItem {
            request: CommandRequest {
                id: "watch_folders.created".into(),
                params: json!({
                    "generation": generation,
                    "owner": owner,
                    "path": event.path.display().to_string(),
                    "moveFiles": move_files,
                }),
            },
            origin: Origin::Watch,
            stamp: None,
        });
    })
}

/// Drops every watch, then registers what the stored owners ask for. Returns how many folders are watched.
fn register(ctx: &mut Ctx, sig: String) -> Result<usize, CommandError> {
    let deps = Arc::clone(&ctx.read::<WatchEnv>()?.0);
    let owners = ctx.read::<WatchState>()?.owners.clone();
    // 1. Drop every watch; a pending readiness check of the old generation gives up
    let generation = ctx.read::<WatchState>()?.generation + 1;
    deps.handles
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    deps.generation.store(generation, Ordering::SeqCst);
    let (mut active, mut missing) = (Vec::new(), Vec::new());
    // 2. Register again; only enabled owners are watched
    for owner in owners.iter().filter(|o| o.enabled) {
        for folder in &owner.folders {
            let root = expand(&deps, &folder.path);
            // An empty path is never watchable
            if root.is_empty() {
                continue;
            }
            // A missing folder is remembered so a later check can pick it up once it exists
            if !is_folder(deps.fs.as_ref(), &root) {
                missing.push(root);
                continue;
            }
            let spec = WatchSpec::new(&folder.filter).recursive(folder.include_subdirectories);
            let on_event = sink(
                Arc::clone(&deps),
                generation,
                owner.owner,
                folder.move_files_to_screenshots_folder,
            );
            // A folder that could not be watched is simply not listed
            if let Ok(handle) = deps.watcher.watch(Path::new(&root), &spec, on_event) {
                deps.handles
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(handle);
                active.push(root);
            }
        }
    }
    let watching = active.len();
    ctx.write::<WatchState, _>(|s| {
        s.generation = generation;
        s.watching = watching;
        s.missing = missing.len();
        s.active = active;
        s.missing_roots = missing;
        s.signature = Some(sig);
    })?;
    Ok(watching)
}

/// The signature of the stored owners.
fn current_signature(ctx: &Ctx) -> Result<String, CommandError> {
    let deps = Arc::clone(&ctx.read::<WatchEnv>()?.0);
    Ok(signature(&ctx.read::<WatchState>()?.owners, &|p| {
        expand(&deps, p)
    }))
}

/// For commands without parameters; an empty object keeps the JSON shape `{}` callers send.
#[derive(Deserialize, Serialize)]
pub struct NoParams {}

/// What the registration answers.
#[derive(Serialize)]
pub struct Watching {
    /// Folders watched now.
    pub watching: usize,
}

/// Params of `watch_folders.sync`.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncParams {
    /// Every owner of watch folders: the defaults and each workflow.
    pub owners: Vec<Owner>,
    /// Register again even when nothing relevant changed (start-up, reset).
    #[serde(default)]
    pub force: bool,
}

/// The workflows changed: remember the owners (their settings are read when a file arrives) and register again only
/// when what the watches depend on changed, or when a folder that was missing exists now.
pub struct Sync;

impl Command for Sync {
    const ID: &'static str = "watch_folders.sync";
    type Params = SyncParams;
    type Output = Watching;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.watch_folders.sync")
    }

    fn run(ctx: &mut Ctx, p: SyncParams) -> Result<Watching, CommandError> {
        let deps = Arc::clone(&ctx.read::<WatchEnv>()?.0);
        // The newest owners always replace the old ones, so a file uses the edited settings
        ctx.write::<WatchState, _>(|s| s.owners = p.owners)?;
        let sig = current_signature(ctx)?;
        let state = ctx.read::<WatchState>()?;
        // A different set of folders or options registers again
        let changed = state.signature.as_deref() != Some(sig.as_str());
        // A folder that was missing may exist now (the original re-ran `UpdateWatchFolders` on every apply)
        let appeared = state.missing_roots.iter().any(|r| is_folder(deps.fs.as_ref(), r));
        let unchanged = state.watching;
        // Otherwise the watches stay exactly as they are
        if p.force || changed || appeared {
            return Ok(Watching {
                watching: register(ctx, sig)?,
            });
        }
        Ok(Watching { watching: unchanged })
    }
}

/// `UpdateWatchFolders`: drops every watch and registers again from the stored owners.
pub struct Update;

impl Command for Update {
    const ID: &'static str = "watch_folders.update";
    type Params = NoParams;
    type Output = Watching;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.watch_folders.update")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<Watching, CommandError> {
        let sig = current_signature(ctx)?;
        Ok(Watching {
            watching: register(ctx, sig)?,
        })
    }
}

/// Stops every watch (shutdown); events and answers of the old generation are dropped.
pub struct Dispose;

impl Command for Dispose {
    const ID: &'static str = "watch_folders.dispose";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.watch_folders.dispose")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let deps = Arc::clone(&ctx.read::<WatchEnv>()?.0);
        // Dropping the handles stops the OS watches; the new generation retires the jobs still waiting
        deps.handles
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        let generation = ctx.read::<WatchState>()?.generation + 1;
        deps.generation.store(generation, Ordering::SeqCst);
        ctx.write::<WatchState, _>(|s| {
            s.generation = generation;
            s.watching = 0;
            s.missing = 0;
            s.active.clear();
            s.missing_roots.clear();
            s.signature = None;
        })
    }
}

/// Params of `watch_folders.created`.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedParams {
    /// The generation of the watch that saw the file.
    pub generation: u64,
    /// Whose watch.
    pub owner: OwnerRef,
    /// The new file.
    pub path: String,
    /// Move it into the screenshots folder first.
    #[serde(default)]
    pub move_files: bool,
}

/// What the readiness job sees: the file system and the clock, ending early when the watches were replaced.
struct Ports<'a> {
    deps: &'a WatchDeps,
    generation: u64,
    cancel: &'a CancelToken,
}

impl Readiness for Ports<'_> {
    fn now_ms(&self) -> u64 {
        u64::try_from(self.deps.clock.now().as_millis()).unwrap_or(u64::MAX)
    }
    fn delay(&self, ms: u64) {
        self.deps.sleeper.sleep(ms);
    }
    fn is_locked(&self, _path: &Path) -> bool {
        // Only Windows reports sharing violations; no platform call exposes them yet
        false
    }
    fn size_of(&self, path: &Path) -> u64 {
        self.deps.fs.stat(path).map_or(0, |s| s.size)
    }
    fn cancelled(&self) -> bool {
        self.cancel.is_cancelled() || self.deps.generation.load(Ordering::SeqCst) != self.generation
    }
}

/// Moves `path` into `folder` (rename, falling back to copy and delete). `Ok(None)`: the target exists, so the file
/// stays where it is and nothing uploads.
fn move_into(fs: &dyn FileSystem, path: &Path, folder: &Path) -> Result<Option<PathBuf>, ()> {
    let target = folder.join(path.file_name().ok_or(())?);
    // The file-exists rule: an existing target is never overwritten
    if fs.stat(&target).is_ok() {
        return Ok(None);
    }
    fs.create_dir_all(folder).map_err(|_| ())?;
    // Rename is atomic on one volume; across volumes the file is copied and removed
    if fs.rename(path, &target).is_err() {
        fs.copy(path, &target).map_err(|_| ())?;
        fs.delete(path).map_err(|_| ())?;
    }
    Ok(Some(target))
}

/// The completion request of the readiness job.
fn ready_request(generation: u64, owner: OwnerRef, path: &str, outcome: &str) -> CommandRequest {
    CommandRequest {
        id: "watch_folders.ready".into(),
        params: json!({ "generation": generation, "owner": owner, "path": path, "outcome": outcome }),
    }
}

/// A new file arrived: wait on a job until it stops growing, move it if asked, then report.
pub struct Created;

impl Command for Created {
    const ID: &'static str = "watch_folders.created";
    type Params = CreatedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: WATCH_ONLY,
            ..CommandMeta::new("cmd.watch_folders.created")
        }
    }

    fn run(ctx: &mut Ctx, p: CreatedParams) -> Result<(), CommandError> {
        // An event of a replaced watch is stale
        if ctx.read::<WatchState>()?.generation != p.generation {
            return Ok(());
        }
        let deps = Arc::clone(&ctx.read::<WatchEnv>()?.0);
        // Moving needs a screenshots folder; without one the file is uploaded where it is
        let screenshots = if p.move_files {
            ctx.read::<AppConfigView>()
                .ok()
                .map(|c| c.screenshots_folder.clone())
                .filter(|f| !f.is_empty())
        } else {
            None
        };
        let (generation, owner, path) = (p.generation, p.owner, p.path);
        let failed = ready_request(generation, owner, &path, "failed");
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: Some("watch_folders".to_owned()),
            name: "watch_folders.ready",
            run: Box::new(move |env| {
                let ports = Ports {
                    deps: &deps,
                    generation,
                    cancel: env.cancel,
                };
                // A file that never settled ends here
                if !wait_until_ready(Path::new(&path), &ports) {
                    return ready_request(generation, owner, &path, "gaveUp");
                }
                // Without the move option the file uploads where it is
                let Some(folder) = screenshots else {
                    return ready_request(generation, owner, &path, "ready");
                };
                // The option moves the file into the screenshots folder first
                match move_into(deps.fs.as_ref(), Path::new(&path), Path::new(&folder)) {
                    Ok(Some(moved)) => {
                        ready_request(generation, owner, &moved.display().to_string(), "ready")
                    }
                    // The target exists: the file stays, nothing uploads
                    Ok(None) => ready_request(generation, owner, &path, "skipped"),
                    Err(()) => ready_request(generation, owner, &path, "failed"),
                }
            }),
            failure: failed,
        });
        Ok(())
    }
}

/// What the user is told when a new file of a watched folder was given up.
const NOT_UPLOADED: &str = "A new file in a watched folder was not uploaded. It could not be read or moved.";

/// Params of `watch_folders.ready`.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadyParams {
    /// The generation of the watch that saw the file.
    pub generation: u64,
    /// Whose watch.
    pub owner: OwnerRef,
    /// The file to upload (the moved one when it was moved).
    pub path: String,
    /// `ready`, `gaveUp`, `skipped` or `failed`.
    pub outcome: String,
}

/// The file is settled (or not): upload it with its owner's current settings.
pub struct Ready;

impl Command for Ready {
    const ID: &'static str = "watch_folders.ready";
    type Params = ReadyParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: JOB_ONLY,
            ..CommandMeta::new("cmd.watch_folders.ready")
        }
    }

    fn run(ctx: &mut Ctx, p: ReadyParams) -> Result<(), CommandError> {
        let state = ctx.read::<WatchState>()?;
        // Settings that were replaced meanwhile drop the event
        if state.generation != p.generation {
            return Ok(());
        }
        // The owner is read now, not when the watch was registered: later edits apply
        let settings = state
            .owners
            .iter()
            .find(|o| o.owner == p.owner)
            .map(|o| o.settings.clone());
        // A file that could not be read or moved is told; a skipped one is what the option asks for
        if matches!(p.outcome.as_str(), "gaveUp" | "failed") {
            ctx.enqueue(CommandRequest {
                id: "notifications.show_tip".into(),
                params: json!({ "text": NOT_UPLOADED }),
            });
        }
        // A file that did not settle, or whose owner is gone, is not uploaded
        let (true, Some(settings)) = (p.outcome == "ready", settings) else {
            ctx.write::<WatchState, _>(|s| s.dropped += 1)?;
            return Ok(());
        };
        ctx.write::<WatchState, _>(|s| s.uploaded += 1)?;
        // The jobs feature runs the upload with the workflow's settings
        ctx.enqueue(CommandRequest {
            id: "jobs.run".into(),
            params: json!({ "job": "FileUpload", "file": p.path, "taskSettings": settings }),
        });
        Ok(())
    }
}
