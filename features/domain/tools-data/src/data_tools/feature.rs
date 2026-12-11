//! The `data-tools` kernel feature: the commands that open and close the QR, hash, metadata and indexer windows, and
//! the `StripMetadata` and `IndexFolder` jobs. Ported from: `$TS apps/desktop/src/main/tool-jobs.ts`.

use super::host::DataTools;
use super::hub::Tool;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;
use sx_kernel::{
    Command, CommandError, CommandMeta, CommandRequest, Ctx, Feature, FeatureKind, InstallError, Installer,
};

/// Holds the tools in a slice; never written.
#[derive(Clone)]
pub struct DataToolsEnv(pub Arc<DataTools>);

impl Serialize for DataToolsEnv {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Handles hold nothing worth showing
        serializer.serialize_unit()
    }
}

/// What `state.inspect` shows: counts only, never a path or a text.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataToolsState {
    /// Windows opened.
    pub opened: u64,
    /// Strip and index jobs run.
    pub jobs: u64,
}

/// Params of the commands that take the job's file.
#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FileParams {
    /// The file (or folder, or text) of the job.
    pub file: Option<String>,
}

/// Params of the commands without any.
#[derive(Deserialize, Serialize, Default)]
pub struct NoParams {}

/// Starts every queued upload file as a task (never lost: the file exists before the task, convention §11.4).
fn start_uploads(ctx: &mut Ctx, tools: &DataTools) {
    // One file task per queued file
    for path in tools.hub().take_uploads() {
        // The index is text the user asked to upload: it uploads whatever the after-capture flags say, and as text
        // whatever the extension lists say (`$TS` `uploadText(index.text)`)
        ctx.enqueue(CommandRequest {
            id: "tasks.start_file".into(),
            params: serde_json::json!({ "path": path, "upload": true, "dataType": "text" }),
        });
    }
}

/// Declares a command that opens a window with the job's file (or a fixed argument).
macro_rules! open_command {
    ($name:ident, $id:literal, $meta:literal, $tool:expr, $arg:expr) => {
        #[doc = concat!("`", $id, "`: opens a data tool window.")]
        pub struct $name;

        impl Command for $name {
            const ID: &'static str = $id;
            type Params = FileParams;
            type Output = ();

            fn metadata() -> CommandMeta {
                CommandMeta::new($meta)
            }

            fn run(ctx: &mut Ctx, p: FileParams) -> Result<(), CommandError> {
                let fixed: Option<&str> = $arg;
                let arg = fixed
                    .map(str::to_owned)
                    .or(p.file.filter(|f| !f.is_empty()));
                ctx.read::<DataToolsEnv>()?.0.hub().open($tool, arg);
                ctx.write::<DataToolsState, _>(|s| s.opened += 1)
            }
        }
    };
}

/// Declares a command that closes a window.
macro_rules! close_command {
    ($name:ident, $id:literal, $meta:literal, $tool:expr) => {
        #[doc = concat!("`", $id, "`: closes a data tool window.")]
        pub struct $name;

        impl Command for $name {
            const ID: &'static str = $id;
            type Params = NoParams;
            type Output = ();

            fn metadata() -> CommandMeta {
                CommandMeta::new($meta)
            }

            fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
                ctx.read::<DataToolsEnv>()?.0.hub().close($tool);
                Ok(())
            }
        }
    };
}

open_command!(OpenQr, "tools.qr.open", "cmd.tools.qr.open", Tool::Qr, None);
open_command!(
    ScanScreen,
    "tools.qr.scan_screen",
    "cmd.tools.qr.scan_screen",
    Tool::Qr,
    Some("scan:screen")
);
open_command!(
    ScanRegion,
    "tools.qr.scan_region",
    "cmd.tools.qr.scan_region",
    Tool::Qr,
    Some("scan:region")
);
open_command!(
    OpenHash,
    "tools.hash.open",
    "cmd.tools.hash.open",
    Tool::Hash,
    None
);
open_command!(
    OpenMetadata,
    "tools.metadata.open",
    "cmd.tools.metadata.open",
    Tool::Metadata,
    None
);
open_command!(
    OpenIndexer,
    "tools.indexer.open",
    "cmd.tools.indexer.open",
    Tool::Indexer,
    None
);
close_command!(CloseQr, "tools.qr.close", "cmd.tools.qr.close", Tool::Qr);
close_command!(CloseHash, "tools.hash.close", "cmd.tools.hash.close", Tool::Hash);
close_command!(
    CloseMetadata,
    "tools.metadata.close",
    "cmd.tools.metadata.close",
    Tool::Metadata
);
close_command!(
    CloseIndexer,
    "tools.indexer.close",
    "cmd.tools.indexer.close",
    Tool::Indexer
);

/// `StripMetadata`: removes the metadata of the job's file (or a picked one) and tells the outcome.
pub struct StripMetadata;

impl Command for StripMetadata {
    const ID: &'static str = "tools.metadata.strip";
    type Params = FileParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools.metadata.strip")
    }

    fn run(ctx: &mut Ctx, p: FileParams) -> Result<(), CommandError> {
        let tools = Arc::clone(&ctx.read::<DataToolsEnv>()?.0);
        tools.strip_metadata(p.file.as_deref().filter(|f| !f.is_empty()));
        ctx.write::<DataToolsState, _>(|s| s.jobs += 1)
    }
}

/// `IndexFolder`: indexes the job's folder (or a picked one) and uploads the text.
pub struct IndexFolder;

impl Command for IndexFolder {
    const ID: &'static str = "tools.indexer.index";
    type Params = FileParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools.indexer.index")
    }

    fn run(ctx: &mut Ctx, p: FileParams) -> Result<(), CommandError> {
        let tools = Arc::clone(&ctx.read::<DataToolsEnv>()?.0);
        tools.index_folder(p.file.as_deref().filter(|f| !f.is_empty()));
        start_uploads(ctx, &tools);
        ctx.write::<DataToolsState, _>(|s| s.jobs += 1)
    }
}

/// The feature.
pub struct DataToolsFeature {
    tools: Arc<DataTools>,
}

impl DataToolsFeature {
    /// The feature over `tools`.
    pub fn new(tools: DataTools) -> Self {
        Self {
            tools: Arc::new(tools),
        }
    }
}

impl Feature for DataToolsFeature {
    fn id(&self) -> &'static str {
        "data-tools"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // Registers the slices, the commands and the job handlers
        ins.slice(false, DataToolsEnv(Arc::clone(&self.tools)))?;
        ins.slice(true, DataToolsState::default())?;
        ins.command::<OpenQr>()?;
        ins.command::<ScanScreen>()?;
        ins.command::<ScanRegion>()?;
        ins.command::<OpenHash>()?;
        ins.command::<OpenMetadata>()?;
        ins.command::<OpenIndexer>()?;
        ins.command::<CloseQr>()?;
        ins.command::<CloseHash>()?;
        ins.command::<CloseMetadata>()?;
        ins.command::<CloseIndexer>()?;
        ins.command::<StripMetadata>()?;
        ins.command::<IndexFolder>()?;
        // One handler per job kind of the card
        for (job, command) in [
            (JobKind::QRCode, OpenQr::ID),
            (JobKind::QRCodeDecodeFromScreen, ScanScreen::ID),
            (JobKind::QRCodeScanRegion, ScanRegion::ID),
            (JobKind::HashCheck, OpenHash::ID),
            (JobKind::Metadata, OpenMetadata::ID),
            (JobKind::StripMetadata, StripMetadata::ID),
            (JobKind::IndexFolder, IndexFolder::ID),
        ] {
            ins.job_handler(JobHandler { job, command })?;
        }
        Ok(())
    }
}
