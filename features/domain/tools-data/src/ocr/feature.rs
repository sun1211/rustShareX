//! The `ocr` kernel feature: the `OCR` job and the commands of the OCR windows.
//! Original: `TaskHelpers.OCRImage`. Ported from: `$TS apps/desktop/src/main/{tool-jobs,ocr-host}.ts`.

use super::host::OcrHost;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer};

/// Holds the host in a slice; never written.
#[derive(Clone)]
pub struct OcrEnv(pub Arc<OcrHost>);

impl Serialize for OcrEnv {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Handles hold nothing worth showing
        serializer.serialize_unit()
    }
}

/// What `state.inspect` shows: counts only, never a path or a text.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrState {
    /// OCR jobs started.
    pub started: u64,
    /// Jobs that found no picture to read.
    pub refused: u64,
}

/// The feature.
pub struct Ocr {
    host: Arc<OcrHost>,
}

impl Ocr {
    /// The OCR feature over `host`.
    pub fn new(host: OcrHost) -> Self {
        Self { host: Arc::new(host) }
    }
}

/// Params of the `OCR` job handler.
#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct StartParams {
    /// The effective task settings (`captureSettings.ocrOptions` holds the options).
    pub task_settings: Value,
    /// The file the job was started with; none means "select a region".
    pub file: Option<String>,
}

/// Params of `ocr.close`.
#[derive(Deserialize, Serialize, Default)]
#[serde(default)]
pub struct CloseParams {
    /// The text of the result box; saved beside the picture when it came from a file.
    pub text: String,
}

/// Params of the pack manager commands.
#[derive(Deserialize, Serialize, Default)]
pub struct NoParams {}

/// `OCR`: a file is converted to PNG and read, no file selects a region first.
pub struct Start;

impl Command for Start {
    const ID: &'static str = "ocr.start";
    type Params = StartParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.ocr.start")
    }

    fn run(ctx: &mut Ctx, p: StartParams) -> Result<(), CommandError> {
        let host = Arc::clone(&ctx.read::<OcrEnv>()?.0);
        host.io().apply_task_settings(&p.task_settings);
        // A file is read as is; no file asks for a region, which the user picks while the app keeps drawing
        let started = match p.file.filter(|f| !f.is_empty()) {
            Some(file) => host.start_from_file(&file),
            None => {
                host.begin_region();
                true
            }
        };
        // A picture that cannot be read is counted and reported (a region pick answers later and never fails here)
        if !started {
            ctx.write::<OcrState, _>(|s| s.refused += 1)?;
            return Err(CommandError::Failed {
                key: "ocr-error-start".to_owned(),
                detail: String::new(),
            });
        }
        ctx.write::<OcrState, _>(|s| s.started += 1)
    }
}

/// Closes the OCR window with its text.
pub struct Close;

impl Command for Close {
    const ID: &'static str = "ocr.close";
    type Params = CloseParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.ocr.close")
    }

    fn run(ctx: &mut Ctx, p: CloseParams) -> Result<(), CommandError> {
        ctx.read::<OcrEnv>()?.0.finish(&p.text);
        Ok(())
    }
}

/// Opens the language pack manager (S-NEW-09).
pub struct OpenPacks;

impl Command for OpenPacks {
    const ID: &'static str = "ocr.packs.open";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.ocr.packs.open")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.read::<OcrEnv>()?.0.hub().set_packs_open(true);
        Ok(())
    }
}

/// Closes the language pack manager.
pub struct ClosePacks;

impl Command for ClosePacks {
    const ID: &'static str = "ocr.packs.close";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.ocr.packs.close")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.read::<OcrEnv>()?.0.hub().set_packs_open(false);
        Ok(())
    }
}

impl Feature for Ocr {
    fn id(&self) -> &'static str {
        "ocr"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // Registers the commands and the job handler
        ins.slice(false, OcrEnv(Arc::clone(&self.host)))?;
        ins.slice(true, OcrState::default())?;
        ins.command::<Start>()?;
        ins.command::<Close>()?;
        ins.command::<OpenPacks>()?;
        ins.command::<ClosePacks>()?;
        ins.job_handler(JobHandler {
            job: JobKind::OCR,
            command: "ocr.start",
        })
    }
}
