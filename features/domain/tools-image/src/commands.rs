//! Commands of the image tools: the background remover, the model download and "Analyze image".
//!
//! Original: `BackgroundRemoverViewModel`, `AnalyzeImageViewModel`. Ported from:
//! `$TS packages/core/src/services/{background-remover,image-analysis}-service.ts`. Pixels never cross the command
//! boundary: the removed picture stays in the feature until `save` writes it, and the analysis reads its picture from a
//! path.

use crate::ToolsImageEnv;
use crate::models::DownloadError;
use crate::{DownloadState, DownloadStatus};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::cancel::{Cancel, CancelSource, CancelToken};
use sx_contracts::ids::JobKey;
use sx_contracts::origin::Origin;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_tools_data::analyze_image::{
    AiOptions, AiProvider, AnalysisOptionsView, AnalysisResult, KeyUpdates, api_key_page,
};

use crate::ToolsImageDeps;
use crate::remover::{RemoveOutcome, RemoverOptions, RemoverService};

/// The shared pieces and the kept result.
fn env(ctx: &Ctx) -> Result<ToolsImageEnv, CommandError> {
    Ok(ctx.read::<ToolsImageEnv>()?.clone())
}

/// The shared pieces.
fn deps(ctx: &Ctx) -> Result<Arc<ToolsImageDeps>, CommandError> {
    Ok(Arc::clone(&env(ctx)?.deps))
}

/// The remover over the shared pieces.
fn remover(d: &ToolsImageDeps) -> RemoverService<'_> {
    RemoverService::new(&*d.files, &*d.process, &*d.store, &*d.clock)
}

/// A failed command with a redacted detail.
fn failed(key: &str, detail: &str) -> CommandError {
    CommandError::Failed {
        key: key.to_owned(),
        detail: sx_kernel::redact::redact(detail),
    }
}

/// One model of the Models folder.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelView {
    /// Full path.
    pub file_path: String,
    /// File name.
    pub file_name: String,
    /// Size in bytes.
    pub file_size: u64,
    /// The name the list shows.
    pub display_name: String,
}

/// The remover window's state.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoverView {
    /// The models found.
    pub models: Vec<ModelView>,
    /// The resolved model.
    pub selected_model_file_name: String,
    /// `Auto`, `GPU` or `CPU`.
    pub selected_device: String,
    /// The Models folder, `None` in sandbox mode.
    pub models_folder: Option<String>,
    /// The "put models here" guide is highlighted.
    pub guide_highlighted: bool,
}

/// `tools_image.remover.state`: the models and the resolved options.
pub struct RemoverState;

impl Command for RemoverState {
    const ID: &'static str = "tools_image.remover.state";
    type Params = serde_json::Value;
    type Output = RemoverView;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.remover.state")
    }

    fn run(ctx: &mut Ctx, _p: serde_json::Value) -> Result<RemoverView, CommandError> {
        let d = deps(ctx)?;
        let state = remover(&d).state();
        Ok(RemoverView {
            models: state
                .models
                .into_iter()
                .map(|m| ModelView {
                    file_path: m.file_path,
                    file_name: m.file_name,
                    file_size: m.file_size,
                    display_name: m.display_name,
                })
                .collect(),
            selected_model_file_name: state.options.selected_model_file_name,
            selected_device: state.options.selected_device,
            models_folder: state.models_folder,
            guide_highlighted: state.guide_highlighted,
        })
    }
}

/// Params of `tools_image.remover.set_options`.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetOptionsParams {
    /// The model file name.
    pub selected_model_file_name: String,
    /// `Auto`, `GPU` or `CPU`.
    pub selected_device: String,
}

/// `tools_image.remover.set_options`: remembers the model and the device.
pub struct SetOptions;

impl Command for SetOptions {
    const ID: &'static str = "tools_image.remover.set_options";
    type Params = SetOptionsParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.remover.set_options")
    }

    fn run(ctx: &mut Ctx, p: SetOptionsParams) -> Result<(), CommandError> {
        // Only the three device names exist.
        if !["Auto", "GPU", "CPU"].contains(&p.selected_device.as_str()) {
            return Err(failed("tools-image-device", "unknown device"));
        }
        remover(&*deps(ctx)?).set_options(RemoverOptions {
            selected_model_file_name: p.selected_model_file_name,
            selected_device: p.selected_device,
        });
        Ok(())
    }
}

/// Params of `tools_image.remover.remove`.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoveParams {
    /// The picture.
    pub image_path: String,
    /// The model file name in the Models folder.
    pub model_file_name: String,
    /// `Auto`, `GPU` or `CPU`.
    pub device: String,
}

/// How a removal ended.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoveView {
    /// The result is ready to save.
    pub ok: bool,
    /// The message when it failed.
    pub message: Option<String>,
    /// Time spent.
    pub milliseconds: i64,
    /// Where the model ran.
    pub execution_device: String,
}

/// `tools_image.remover.remove`: removes the background and keeps the PNG for `save`.
pub struct Remove;

impl Command for Remove {
    const ID: &'static str = "tools_image.remover.remove";
    type Params = RemoveParams;
    type Output = RemoveView;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.remover.remove")
    }

    fn run(ctx: &mut Ctx, p: RemoveParams) -> Result<RemoveView, CommandError> {
        let e = env(ctx)?;
        let d = &e.deps;
        // A removal is a result for the window either way; only a finished one replaces the kept picture.
        match remover(d).remove(&p.image_path, &p.model_file_name, &p.device) {
            RemoveOutcome::Done {
                png,
                milliseconds,
                execution_device,
            } => {
                *e.last_png.lock().unwrap_or_else(|e| e.into_inner()) = Some(png);
                Ok(RemoveView {
                    ok: true,
                    message: None,
                    milliseconds,
                    execution_device,
                })
            }
            RemoveOutcome::Failed { message } => Ok(RemoveView {
                ok: false,
                message: Some(sx_kernel::redact::redact(&message)),
                milliseconds: 0,
                execution_device: String::new(),
            }),
        }
    }
}

/// Params of `tools_image.remover.save`.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveParams {
    /// Where to write; when absent the source PNG is overwritten.
    pub path: Option<String>,
    /// The source picture, to find the overwrite target.
    pub source_path: Option<String>,
}

/// `tools_image.remover.save`: writes the last result; answers the path written.
pub struct Save;

impl Command for Save {
    const ID: &'static str = "tools_image.remover.save";
    type Params = SaveParams;
    type Output = String;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.remover.save")
    }

    fn run(ctx: &mut Ctx, p: SaveParams) -> Result<String, CommandError> {
        let e = env(ctx)?;
        let service = remover(&e.deps);
        // Nothing to save before a removal finished.
        let Some(png) = e.last_png.lock().unwrap_or_else(|e| e.into_inner()).clone() else {
            return Err(failed("tools-image-nothing", "no result"));
        };
        // An explicit path wins; otherwise only a PNG source can be overwritten.
        let Some(path) = p
            .path
            .or_else(|| service.save_target(p.source_path.as_deref()).path)
        else {
            // Neither an explicit path nor a PNG source: the window must ask for a path.
            return Err(failed("tools-image-save-target", "needs a path"));
        };
        service
            .save(&png, &path)
            .map_err(|detail| failed("tools-image-save", &detail))?;
        Ok(path)
    }
}

/// `tools_image.models.manifest`: the models that can be downloaded.
pub struct Manifest;

impl Command for Manifest {
    const ID: &'static str = "tools_image.models.manifest";
    type Params = serde_json::Value;
    type Output = Vec<crate::models::ModelManifestEntry>;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.models.manifest")
    }

    fn run(ctx: &mut Ctx, _p: serde_json::Value) -> Result<Self::Output, CommandError> {
        Ok(deps(ctx)?.manifest.clone())
    }
}

/// Params of `tools_image.models.download`.
#[derive(Serialize, Deserialize)]
pub struct DownloadParams {
    /// The manifest id.
    pub id: String,
}

/// `tools_image.models.download`: starts the fetch of a manifest model as a job; it is verified before it is stored.
pub struct Download;

/// What starting a download answers.
#[derive(Serialize)]
pub struct DownloadStarted {
    /// The manifest id that runs.
    pub id: String,
}

/// Either of two cancel tokens: the kernel's (quit) and the window's stop.
struct Either<'a>(&'a CancelToken, &'a CancelToken);

impl Cancel for Either<'_> {
    fn is_cancelled(&self) -> bool {
        self.0.is_cancelled() || self.1.is_cancelled()
    }
}

/// The translation key of a failed download.
fn download_key(e: &DownloadError) -> &'static str {
    // A checksum or size mismatch is a verification failure; a stop is its own key; the rest is a plain failure.
    match e {
        DownloadError::Checksum | DownloadError::Size => "tools-image-download-verify",
        DownloadError::Cancelled => "tools-image-download-cancelled",
        DownloadError::Http(_) | DownloadError::Network(_) | DownloadError::Write(_) => {
            "tools-image-download"
        }
    }
}

/// The completion request of a download job.
fn downloaded(result: Result<String, &'static str>) -> CommandRequest {
    CommandRequest {
        id: "tools_image.models.downloaded".into(),
        params: match result {
            Ok(path) => json!({ "path": path }),
            Err(key) => json!({ "key": key }),
        },
    }
}

impl Command for Download {
    const ID: &'static str = "tools_image.models.download";
    type Params = DownloadParams;
    type Output = DownloadStarted;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.models.download")
    }

    fn run(ctx: &mut Ctx, p: DownloadParams) -> Result<DownloadStarted, CommandError> {
        let e = env(ctx)?;
        let d = Arc::clone(&e.deps);
        // Only manifest entries can be fetched; the id never becomes a URL.
        let Some(entry) = d.manifest.iter().find(|m| m.id == p.id).cloned() else {
            return Err(failed("tools-image-unknown-model", "unknown model"));
        };
        // Sandbox mode has no Models folder.
        let Some(folder) = d.files.models_folder() else {
            return Err(failed("tools-image-no-folder", "no folder"));
        };
        let stop = {
            let mut status = e.download.lock().unwrap_or_else(|x| x.into_inner());
            // One download at a time.
            if status.state == DownloadState::Running {
                return Err(failed("tools-image-download-busy", "busy"));
            }
            *status = DownloadStatus {
                id: p.id.clone(),
                state: DownloadState::Running,
                received: 0,
                total: 0,
                stop: CancelToken::default(),
            };
            status.stop.clone()
        };
        let shared = Arc::clone(&e.download);
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: Some(JobKey("tools_image.models.download".to_owned())),
            group: None,
            name: "tools_image.models.download",
            run: Box::new(move |env| {
                let cancel = Either(env.cancel, &stop);
                // Progress goes to the status and to the kernel's cell.
                let progress = |received: u64, total: Option<u64>| {
                    env.progress.set(received, total.unwrap_or(0));
                    let mut status = shared.lock().unwrap_or_else(|x| x.into_inner());
                    status.received = received;
                    status.total = total.unwrap_or(0);
                };
                downloaded(
                    d.downloader
                        .download(&entry, Path::new(&folder), &progress, Some(&cancel))
                        .map(|path| path.to_string_lossy().into_owned())
                        .map_err(|e| download_key(&e)),
                )
            }),
            // A crashed job still ends the download.
            failure: downloaded(Err("tools-image-download")),
        });
        Ok(DownloadStarted { id: p.id })
    }
}

/// Params of the completion of a download job.
#[derive(Serialize, Deserialize)]
pub struct DownloadedParams {
    /// The stored model file, when it worked.
    pub path: Option<String>,
    /// The error key, when it did not.
    pub key: Option<String>,
}

/// `tools_image.models.downloaded`: records how the download job ended (jobs only).
pub struct Downloaded;

impl Command for Downloaded {
    const ID: &'static str = "tools_image.models.downloaded";
    type Params = DownloadedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Job],
            ..CommandMeta::new("cmd.tools_image.models.downloaded")
        }
    }

    fn run(ctx: &mut Ctx, p: DownloadedParams) -> Result<(), CommandError> {
        let e = env(ctx)?;
        let mut status = e.download.lock().unwrap_or_else(|x| x.into_inner());
        // A path means done; anything else is the failure key.
        status.state = match p.path {
            Some(path) => DownloadState::Done { path },
            None => DownloadState::Failed {
                key: p.key.unwrap_or_else(|| "tools-image-download".to_owned()),
            },
        };
        Ok(())
    }
}

/// The download's progress as the window shows it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadStatusView {
    /// The manifest id of the latest download.
    pub id: String,
    /// Bytes received.
    pub received: u64,
    /// Bytes promised (0 when unknown).
    pub total: u64,
    /// The state, flattened (`state` plus `path` or `key`).
    #[serde(flatten)]
    pub state: DownloadState,
}

/// `tools_image.models.download_status`: the state and progress of the latest download.
pub struct DownloadStatusCommand;

impl Command for DownloadStatusCommand {
    const ID: &'static str = "tools_image.models.download_status";
    type Params = serde_json::Value;
    type Output = DownloadStatusView;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.models.download_status")
    }

    fn run(ctx: &mut Ctx, _p: serde_json::Value) -> Result<DownloadStatusView, CommandError> {
        let e = env(ctx)?;
        let status = e.download.lock().unwrap_or_else(|x| x.into_inner());
        Ok(DownloadStatusView {
            id: status.id.clone(),
            received: status.received,
            total: status.total,
            state: status.state.clone(),
        })
    }
}

/// `tools_image.models.cancel_download`: stops the running download (nothing happens when none runs).
pub struct CancelDownload;

impl Command for CancelDownload {
    const ID: &'static str = "tools_image.models.cancel_download";
    type Params = serde_json::Value;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.models.cancel_download")
    }

    fn run(ctx: &mut Ctx, _p: serde_json::Value) -> Result<(), CommandError> {
        let e = env(ctx)?;
        e.download.lock().unwrap_or_else(|x| x.into_inner()).stop.cancel();
        Ok(())
    }
}

/// Which provider keys exist.
#[derive(Serialize)]
pub struct KeysView {
    /// OpenAI.
    pub openai: bool,
    /// Gemini.
    pub gemini: bool,
    /// OpenRouter.
    pub openrouter: bool,
}

/// `tools_image.analyze.keys`: which keys are stored, never their text.
pub struct Keys;

impl Command for Keys {
    const ID: &'static str = "tools_image.analyze.keys";
    type Params = serde_json::Value;
    type Output = KeysView;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.analyze.keys")
    }

    fn run(ctx: &mut Ctx, _p: serde_json::Value) -> Result<KeysView, CommandError> {
        let keys = deps(ctx)?.analysis.view().keys;
        Ok(KeysView {
            openai: keys.openai,
            gemini: keys.gemini,
            openrouter: keys.openrouter,
        })
    }
}

/// Params of `tools_image.analyze.run`.
#[derive(Serialize, Deserialize)]
pub struct AnalyzeParams {
    /// The picture to send.
    pub path: String,
    /// The prompt.
    pub prompt: String,
}

/// How an analysis ended.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzeView {
    /// The provider answered.
    pub ok: bool,
    /// The answer text.
    pub text: String,
    /// The key-free message when it failed.
    pub message: Option<String>,
    /// Time spent.
    pub milliseconds: i64,
}

/// `tools_image.analyze.run`: sends the picture to the chosen provider (the user triggers it).
pub struct Analyze;

impl Command for Analyze {
    const ID: &'static str = "tools_image.analyze.run";
    type Params = AnalyzeParams;
    type Output = AnalyzeView;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.analyze.run")
    }

    fn run(ctx: &mut Ctx, p: AnalyzeParams) -> Result<AnalyzeView, CommandError> {
        let d = deps(ctx)?;
        // An unreadable picture is a message, and nothing is sent.
        let Ok(image) = d.files.read(&p.path) else {
            return Ok(AnalyzeView {
                ok: false,
                text: String::new(),
                message: Some("The picture could not be read.".to_owned()),
                milliseconds: 0,
            });
        };
        d.analysis.set_prompt(&p.prompt);
        // Done or the provider's key-free failure text.
        Ok(match d.analysis.analyze(&image, &p.prompt) {
            AnalysisResult::Done { text, milliseconds } => AnalyzeView {
                ok: true,
                text,
                message: None,
                milliseconds,
            },
            AnalysisResult::Failed { message } => AnalyzeView {
                ok: false,
                text: String::new(),
                message: Some(sx_kernel::redact::redact(&message)),
                milliseconds: 0,
            },
        })
    }
}

/// The provider names the window uses.
fn provider_name(p: AiProvider) -> &'static str {
    // One name per provider
    match p {
        AiProvider::OpenAi => "OpenAI",
        AiProvider::Gemini => "Gemini",
        AiProvider::OpenRouter => "OpenRouter",
        AiProvider::OpenAiLegacy => "OpenAILegacy",
    }
}

/// The provider of a window name; `None` for an unknown one.
fn provider_of(name: &str) -> Option<AiProvider> {
    // The names of `provider_name`
    match name {
        "OpenAI" => Some(AiProvider::OpenAi),
        "Gemini" => Some(AiProvider::Gemini),
        "OpenRouter" => Some(AiProvider::OpenRouter),
        "OpenAILegacy" => Some(AiProvider::OpenAiLegacy),
        _ => None,
    }
}

/// The AI options as the window edits them (the plaintext keys of old settings stay inside).
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionsDto {
    /// `OpenAI`, `Gemini`, `OpenRouter` or `OpenAILegacy`.
    pub provider: String,
    /// OpenAI model id.
    pub openai_model: String,
    /// OpenAI reasoning effort.
    pub openai_reasoning_effort: Option<String>,
    /// OpenAI verbosity.
    pub openai_verbosity: String,
    /// Gemini model id.
    pub gemini_model: String,
    /// OpenRouter model id.
    pub openrouter_model: String,
    /// OpenAI-compatible base URL.
    pub openai_custom_url: Option<String>,
    /// The remembered prompt.
    pub input: String,
}

/// The options view the window shows: options and key presence.
#[derive(Serialize)]
pub struct OptionsView {
    /// The options.
    pub options: OptionsDto,
    /// Which keys exist.
    pub keys: KeysView,
}

/// The view of a service answer.
fn options_view(view: AnalysisOptionsView) -> OptionsView {
    let o = view.options;
    OptionsView {
        options: OptionsDto {
            provider: provider_name(o.provider).to_owned(),
            openai_model: o.openai_model,
            openai_reasoning_effort: o.openai_reasoning_effort,
            openai_verbosity: o.openai_verbosity,
            gemini_model: o.gemini_model,
            openrouter_model: o.openrouter_model,
            openai_custom_url: o.openai_custom_url,
            input: o.input,
        },
        keys: KeysView {
            openai: view.keys.openai,
            gemini: view.keys.gemini,
            openrouter: view.keys.openrouter,
        },
    }
}

/// `tools_image.analyze.options`: the options and which keys exist.
pub struct AnalyzeOptions;

impl Command for AnalyzeOptions {
    const ID: &'static str = "tools_image.analyze.options";
    type Params = serde_json::Value;
    type Output = OptionsView;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.analyze.options")
    }

    fn run(ctx: &mut Ctx, _p: serde_json::Value) -> Result<OptionsView, CommandError> {
        Ok(options_view(deps(ctx)?.analysis.view()))
    }
}

/// New key values: absent leaves the key, empty text deletes it.
#[derive(Serialize, Deserialize, Default)]
pub struct KeyUpdatesDto {
    /// OpenAI key.
    pub openai: Option<String>,
    /// Gemini key.
    pub gemini: Option<String>,
    /// OpenRouter key.
    pub openrouter: Option<String>,
}

/// Params of `tools_image.analyze.save_options`.
#[derive(Serialize, Deserialize)]
pub struct SaveAnalyzeParams {
    /// The options.
    pub options: OptionsDto,
    /// The key changes.
    #[serde(default)]
    pub keys: KeyUpdatesDto,
}

/// `tools_image.analyze.save_options`: stores the options and key changes (keys go to the secret store).
pub struct SaveAnalyzeOptions;

impl Command for SaveAnalyzeOptions {
    const ID: &'static str = "tools_image.analyze.save_options";
    type Params = SaveAnalyzeParams;
    type Output = OptionsView;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.analyze.save_options")
    }

    fn run(ctx: &mut Ctx, p: SaveAnalyzeParams) -> Result<OptionsView, CommandError> {
        // Only the four provider names exist.
        let Some(provider) = provider_of(&p.options.provider) else {
            return Err(failed("tools-image-provider", "unknown provider"));
        };
        let o = p.options;
        let options = AiOptions {
            provider,
            openai_model: o.openai_model,
            openai_reasoning_effort: o.openai_reasoning_effort,
            openai_verbosity: o.openai_verbosity,
            gemini_model: o.gemini_model,
            openrouter_model: o.openrouter_model,
            openai_custom_url: o.openai_custom_url,
            input: o.input,
            // Old plaintext keys are never written back.
            openai_api_key: None,
            gemini_api_key: None,
            openrouter_api_key: None,
        };
        let keys = KeyUpdates {
            openai: p.keys.openai,
            gemini: p.keys.gemini,
            openrouter: p.keys.openrouter,
        };
        Ok(options_view(deps(ctx)?.analysis.save(options, &keys)))
    }
}

/// Params of `tools_image.analyze.key_page`.
#[derive(Serialize, Deserialize)]
pub struct KeyPageParams {
    /// The provider name.
    pub provider: String,
}

/// `tools_image.analyze.key_page`: the page where the provider hands out keys; the shell opens it.
pub struct KeyPage;

impl Command for KeyPage {
    const ID: &'static str = "tools_image.analyze.key_page";
    type Params = KeyPageParams;
    type Output = String;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.analyze.key_page")
    }

    fn run(_ctx: &mut Ctx, p: KeyPageParams) -> Result<String, CommandError> {
        // An unknown provider gets the OpenAI page, like the original window.
        let provider = provider_of(&p.provider).unwrap_or(AiProvider::OpenAi);
        Ok(api_key_page(provider).to_owned())
    }
}

/// Registers every command.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // The `ins.command` list grows with the feature; one comment per group
    // The remover, then the models, then the analysis.
    ins.command::<RemoverState>()?;
    ins.command::<SetOptions>()?;
    ins.command::<Remove>()?;
    ins.command::<Save>()?;
    ins.command::<Manifest>()?;
    ins.command::<Download>()?;
    ins.command::<Downloaded>()?;
    ins.command::<DownloadStatusCommand>()?;
    ins.command::<CancelDownload>()?;
    ins.command::<Keys>()?;
    ins.command::<AnalyzeOptions>()?;
    ins.command::<SaveAnalyzeOptions>()?;
    ins.command::<KeyPage>()?;
    ins.command::<Analyze>()
}
