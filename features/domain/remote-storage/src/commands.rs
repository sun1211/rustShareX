//! The commands of the browser (S-DEST-07). Each call to a server runs as a job on the IO pool and ends in a completion
//! command that only the job may send.
//!
//! Original: `RemoteStorageBrowserViewModel`. Ported from: `$TS remote-storage-browser` (load, navigate, create, rename,
//! delete, address, upload, download).

use crate::model::RemoteItem;
use crate::service::{FAILED, ProviderInfo};
use crate::state::{RemoteDeps, RemoteEnv, RemoteState};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};

/// Every origin that may act for the user; the job completions are job-only.
const USER: &[Origin] = &[Origin::Ui, Origin::Control, Origin::Cli, Origin::Shortcut];
/// Only the job that ends sends a completion.
const JOB_ONLY: &[Origin] = &[Origin::Job];

/// Metadata of a command the user may run.
fn meta(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: USER,
        ..CommandMeta::new(label)
    }
}

/// Metadata of a completion command.
fn meta_job(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: JOB_ONLY,
        ..CommandMeta::new(label)
    }
}

/// Params of `remote_storage.open_window`.
#[derive(Deserialize, Serialize)]
pub struct OpenWindowParams {
    /// Open (true) or close (false).
    pub open: bool,
}

/// Asks for the window to open or close; the window content follows the wish.
pub struct OpenWindow;

impl Command for OpenWindow {
    const ID: &'static str = "remote_storage.open_window";
    type Params = OpenWindowParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.remote_storage.open_window")
    }

    fn run(ctx: &mut Ctx, p: OpenWindowParams) -> Result<(), CommandError> {
        ctx.write::<RemoteState, _>(|s| {
            s.open = p.open;
            s.seq += 1;
            s.revision += 1;
        })
    }
}

/// Params of `remote_storage.load`.
#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LoadParams {
    /// The provider; the one on screen, else the first, when absent.
    pub provider: Option<String>,
    /// The folder; the one on screen when the provider is the same, else the provider's root.
    pub path: Option<String>,
}

/// Lists a folder of a provider.
pub struct Load;

/// What a finished listing brings back.
#[derive(Deserialize, Serialize)]
pub struct LoadedParams {
    /// The providers on offer now.
    pub providers: Vec<ProviderInfo>,
    /// The provider listed.
    pub provider: String,
    /// The folder listed.
    pub path: String,
    /// The entries.
    pub items: Vec<RemoteItem>,
    /// The server's text when the listing failed.
    pub error: Option<String>,
}

/// The completion request of a listing.
fn loaded(p: &LoadedParams) -> CommandRequest {
    CommandRequest {
        id: Loaded::ID.into(),
        params: json!(p),
    }
}

impl Command for Load {
    const ID: &'static str = "remote_storage.load";
    type Params = LoadParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            // The listing after a change is asked for by the completion job
            origins: &[
                Origin::Ui,
                Origin::Control,
                Origin::Cli,
                Origin::Shortcut,
                Origin::Job,
            ],
            ..CommandMeta::new("cmd.remote_storage.load")
        }
    }

    fn run(ctx: &mut Ctx, p: LoadParams) -> Result<(), CommandError> {
        let deps = Arc::clone(&ctx.read::<RemoteEnv>()?.0);
        let state = ctx.read::<RemoteState>()?.clone();
        ctx.write::<RemoteState, _>(|s| {
            s.busy = true;
            s.revision += 1;
        })?;
        // The window's own place is kept unless the caller names another
        let provider = p
            .provider
            .or_else(|| Some(state.provider.clone()).filter(|v| !v.is_empty()));
        let same = provider.as_deref() == Some(state.provider.as_str());
        let folder = p
            .path
            .or_else(|| Some(state.path.clone()).filter(|v| same && !v.is_empty()));
        let failure = loaded(&LoadedParams {
            providers: Vec::new(),
            provider: provider.clone().unwrap_or_default(),
            path: folder.clone().unwrap_or_default(),
            items: Vec::new(),
            error: Some(FAILED.to_owned()),
        });
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "remote_storage.load",
            run: Box::new(move |_env| {
                let providers = deps.service.providers();
                // The chosen provider, else the first on offer
                let provider = provider
                    .or_else(|| providers.first().map(|v| v.id.clone()))
                    .unwrap_or_default();
                // The given folder, else the provider's root
                let path = folder
                    .or_else(|| {
                        providers
                            .iter()
                            .find(|v| v.id == provider)
                            .map(|v| v.root.clone())
                    })
                    .unwrap_or_default();
                // A failed listing keeps the server's text and shows an empty folder
                let (items, error) = match deps.service.list(&provider, &path) {
                    Ok(items) => (items, None),
                    Err(text) => (Vec::new(), Some(text)),
                };
                loaded(&LoadedParams {
                    providers,
                    provider,
                    path,
                    items,
                    error,
                })
            }),
            failure,
        });
        Ok(())
    }
}

/// Stores a finished listing.
pub struct Loaded;

impl Command for Loaded {
    const ID: &'static str = "remote_storage.loaded";
    type Params = LoadedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.remote_storage.loaded")
    }

    fn run(ctx: &mut Ctx, p: LoadedParams) -> Result<(), CommandError> {
        ctx.write::<RemoteState, _>(|s| {
            // A failed listing keeps the place and shows the text; a good one replaces the entries
            s.busy = false;
            s.error = p.error;
            s.items = p.items;
            // The provider list is empty only when the failure job had nothing to report
            if !p.providers.is_empty() {
                s.providers = p.providers;
            }
            s.provider = p.provider;
            s.path = p.path;
            s.revision += 1;
        })
    }
}

/// Params of `remote_storage.act`.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActParams {
    /// `mkdir`, `rename`, `delete`, `url`, `open_url`, `probe`, `upload` or `download`.
    pub op: String,
    /// The provider.
    pub provider: String,
    /// The path the operation is about (the target for `upload`).
    pub path: String,
    /// The new path of a `rename`.
    #[serde(default)]
    pub to: Option<String>,
    /// A `delete` of a folder.
    #[serde(default)]
    pub is_directory: bool,
    /// The local file of an `upload` or `download`.
    #[serde(default)]
    pub local: Option<String>,
}

/// Runs one change on the server.
pub struct Act;

/// What a finished operation brings back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActedParams {
    /// The operation.
    pub op: String,
    /// The path it was about.
    pub path: String,
    /// The server's text when it failed.
    pub error: Option<String>,
    /// The address, for `url`.
    pub url: Option<String>,
    /// Whether the folder holds anything, for `probe`.
    pub not_empty: Option<bool>,
}

/// The operations that change the server, after which the folder is listed again.
const CHANGES: &[&str] = &["mkdir", "rename", "delete", "upload"];

/// Runs the operation of `p` and says what came of it.
fn perform(deps: &RemoteDeps, p: &ActParams) -> ActedParams {
    let svc = &deps.service;
    let local = Path::new(p.local.as_deref().unwrap_or_default());
    let mut out = ActedParams {
        op: p.op.clone(),
        path: p.path.clone(),
        error: None,
        url: None,
        not_empty: None,
    };
    // One arm per operation; each fills what it answers
    let result: Result<(), String> = match p.op.as_str() {
        "mkdir" => svc.create_folder(&p.provider, &p.path),
        "rename" => svc.rename(&p.provider, &p.path, p.to.as_deref().unwrap_or_default()),
        "delete" => svc.remove(&p.provider, &p.path, p.is_directory),
        "url" => svc.url(&p.provider, &p.path).map(|u| out.url = Some(u)),
        // The address opens in the browser
        "open_url" => svc
            .url(&p.provider, &p.path)
            .and_then(|u| deps.launcher.open_url(&u).map_err(|e| e.to_string())),
        "probe" => {
            out.not_empty = Some(svc.is_not_empty(&p.provider, &p.path));
            Ok(())
        }
        // The local file is read whole and written to the server path
        "upload" => deps
            .fs
            .read(local)
            .map_err(|e| e.to_string())
            .and_then(|bytes| svc.upload(&p.provider, &p.path, &bytes)),
        // The server file is written whole to the local path
        "download" => svc.download(&p.provider, &p.path).and_then(|bytes| {
            deps.fs
                .write_atomic(local, &bytes, false)
                .map_err(|e| e.to_string())
        }),
        other => Err(format!("Unknown operation: {other}")),
    };
    out.error = result.err();
    out
}

/// The completion request of an operation.
fn acted(p: &ActedParams) -> CommandRequest {
    CommandRequest {
        id: Acted::ID.into(),
        params: json!(p),
    }
}

impl Command for Act {
    const ID: &'static str = "remote_storage.act";
    type Params = ActParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.remote_storage.act")
    }

    fn run(ctx: &mut Ctx, p: ActParams) -> Result<(), CommandError> {
        // Every operation takes the platform pieces first, then records the outcome
        let deps = Arc::clone(&ctx.read::<RemoteEnv>()?.0);
        ctx.write::<RemoteState, _>(|s| {
            s.busy = true;
            s.revision += 1;
        })?;
        let failure = acted(&ActedParams {
            op: p.op.clone(),
            path: p.path.clone(),
            error: Some(FAILED.to_owned()),
            url: None,
            not_empty: None,
        });
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "remote_storage.act",
            run: Box::new(move |_env| acted(&perform(&deps, &p))),
            failure,
        });
        Ok(())
    }
}

/// Stores the outcome of an operation, and lists the folder again after a change.
pub struct Acted;

impl Command for Acted {
    const ID: &'static str = "remote_storage.acted";
    type Params = ActedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.remote_storage.acted")
    }

    fn run(ctx: &mut Ctx, p: ActedParams) -> Result<(), CommandError> {
        let changed = p.error.is_none() && CHANGES.contains(&p.op.as_str());
        ctx.write::<RemoteState, _>(|s| {
            s.busy = false;
            s.revision += 1;
            // A failure shows the server's text; the answers of `url` and `probe` are kept for the window
            if let Some(text) = &p.error {
                s.error = Some(text.clone());
            }
            // A new address bumps the counter so the window copies it once
            if let Some(url) = &p.url {
                s.url = Some((s.url.as_ref().map_or(1, |u| u.0 + 1), url.clone()));
            }
            // The probe answer is kept with the folder it is about
            if let Some(not_empty) = p.not_empty {
                s.probe = Some((p.path.clone(), not_empty));
            }
        })?;
        // The folder on screen is listed again after a change
        if changed {
            ctx.enqueue(CommandRequest {
                id: Load::ID.into(),
                params: json!({}),
            });
        }
        Ok(())
    }
}

/// Registers every command.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // One registration per command, the window wishes first
    ins.command::<OpenWindow>()?;
    ins.command::<Load>()?;
    ins.command::<Loaded>()?;
    ins.command::<Act>()?;
    ins.command::<Acted>()
}
