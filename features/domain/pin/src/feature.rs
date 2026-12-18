//! The `pin` kernel feature: the five `PinToScreen*` jobs, the region subscriber and the commands the windows send.
//! Original: `PinToScreen*` hotkey tasks; `$TS packages/core/src/services/pin-service.ts` `registerJobs`.

use crate::hub::{PinHub, PinMessage, PinPicture};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::events::capture::{RegionPickCancelled, RegionPicked};
use sx_contracts::jobs::JobKind;
use sx_kernel::blobs::BlobData;
use sx_kernel::{
    Command, CommandError, CommandMeta, CommandRequest, Ctx, Feature, FeatureKind, InstallError, Installer,
};
use sx_platform::bundle::Platform;
use sx_platform::clipboard::Clipboard;
use sx_platform::fs::FileSystem;

/// The pieces the commands need (`Command::run` has no `self`, so they live in a slice).
pub struct PinDeps {
    /// The pins.
    pub hub: PinHub,
    /// Reads picture files.
    pub fs: Arc<dyn FileSystem>,
    /// The clipboard.
    pub clipboard: Arc<dyn Clipboard>,
}

/// Holds [`PinDeps`] in a slice; never written.
#[derive(Clone)]
pub struct PinEnv(pub Arc<PinDeps>);

impl Serialize for PinEnv {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Handles hold nothing worth showing
        serializer.serialize_unit()
    }
}

/// What `state.inspect` shows: counts only, never a picture.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinState {
    /// Jobs handled.
    pub jobs: u64,
    /// Pictures pinned through the kernel.
    pub pinned: u64,
    /// Failures reported to the user (message ids only).
    pub last_error: Option<String>,
}

/// The feature.
pub struct Pin {
    deps: Arc<PinDeps>,
}

impl Pin {
    /// Pin to screen over `hub`, reading files and the clipboard from the platform.
    pub fn new(platform: &Platform, hub: PinHub) -> Self {
        Self {
            deps: Arc::new(PinDeps {
                hub,
                fs: Arc::clone(&platform.fs),
                clipboard: Arc::clone(&platform.clipboard),
            }),
        }
    }
}

/// Params every job handler gets.
#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct JobParams {
    /// The effective task settings.
    pub task_settings: Value,
    /// The file the job was started with.
    pub file: Option<String>,
}

/// Params of the commands that take a pin id.
#[derive(Deserialize, Serialize)]
pub struct IdParams {
    /// The pin.
    pub id: u64,
}

/// Params of commands without any.
#[derive(Deserialize, Serialize)]
pub struct NoParams {}

/// The deps of a command.
fn deps(ctx: &Ctx) -> Result<Arc<PinDeps>, CommandError> {
    Ok(Arc::clone(&ctx.read::<PinEnv>()?.0))
}

/// Takes the stored options out of the job's task settings.
fn seed_options(hub: &PinHub, settings: &Value) {
    // Only a stored options object replaces the hub's options
    if let Some(options) = settings.pointer("/ToolsSettings/PinToScreenOptions") {
        hub.set_options(options);
    }
}

/// Counts a job and records a failure id.
fn note(ctx: &mut Ctx, result: &Result<u64, PinMessage>) -> Result<(), CommandError> {
    ctx.write::<PinState, _>(|s| {
        s.jobs += 1;
        // A success counts as a pin, a failure keeps its message id
        match result {
            Ok(_) => s.pinned += 1,
            Err(message) => s.last_error = Some(message.key().to_owned()),
        }
    })
}

/// The failure shown to the user.
fn failure(message: PinMessage) -> CommandError {
    CommandError::Failed {
        key: message.key().to_owned(),
        detail: String::new(),
    }
}

/// Metadata of a command with the standard label.
fn meta(label: &'static str) -> CommandMeta {
    CommandMeta::new(label)
}

/// `PinToScreen`: a file is pinned, otherwise the start-up window opens.
pub struct RunJob;

impl Command for RunJob {
    const ID: &'static str = "pin.run";
    type Params = JobParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.pin.run")
    }

    fn run(ctx: &mut Ctx, p: JobParams) -> Result<(), CommandError> {
        let d = deps(ctx)?;
        seed_options(&d.hub, &p.task_settings);
        // With a file the picture is pinned at once; without one the user chooses
        let Some(file) = p.file.filter(|f| !f.is_empty()) else {
            d.hub.open_startup();
            return ctx.write::<PinState, _>(|s| s.jobs += 1);
        };
        let result = d.hub.pin_file(d.fs.as_ref(), std::path::Path::new(&file));
        note(ctx, &result)?;
        result.map(|_| ()).map_err(failure)
    }
}

/// `PinToScreenFromScreen`: pick a region, then pin it where it was.
pub struct FromScreen;

impl Command for FromScreen {
    const ID: &'static str = "pin.from_screen";
    type Params = JobParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.pin.from_screen")
    }

    fn run(ctx: &mut Ctx, p: JobParams) -> Result<(), CommandError> {
        let d = deps(ctx)?;
        seed_options(&d.hub, &p.task_settings);
        d.hub.begin_region_pick();
        ctx.write::<PinState, _>(|s| s.jobs += 1)?;
        // The capture feature picks the pixels; the subscriber pins them
        ctx.enqueue(CommandRequest {
            id: "capture.region_shot".into(),
            params: json!({ "taskSettings": p.task_settings }),
        });
        Ok(())
    }
}

/// `PinToScreenFromClipboard`.
pub struct FromClipboard;

impl Command for FromClipboard {
    const ID: &'static str = "pin.from_clipboard";
    type Params = JobParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.pin.from_clipboard")
    }

    fn run(ctx: &mut Ctx, p: JobParams) -> Result<(), CommandError> {
        // Reads the file from the job params, then asks the hub to pin its decoded picture
        let d = deps(ctx)?;
        seed_options(&d.hub, &p.task_settings);
        let result = d.hub.pin_clipboard(d.clipboard.as_ref());
        note(ctx, &result)?;
        result.map(|_| ()).map_err(failure)
    }
}

/// `PinToScreenFromFile`: a file is pinned, otherwise a dialog asks (the start-up window runs it).
pub struct FromFile;

impl Command for FromFile {
    const ID: &'static str = "pin.from_file";
    type Params = JobParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.pin.from_file")
    }

    fn run(ctx: &mut Ctx, p: JobParams) -> Result<(), CommandError> {
        let d = deps(ctx)?;
        seed_options(&d.hub, &p.task_settings);
        // Without a file the window asks for one
        let Some(file) = p.file.filter(|f| !f.is_empty()) else {
            d.hub.request_file_pick();
            return ctx.write::<PinState, _>(|s| s.jobs += 1);
        };
        let result = d.hub.pin_file(d.fs.as_ref(), std::path::Path::new(&file));
        note(ctx, &result)?;
        result.map(|_| ()).map_err(failure)
    }
}

/// `PinToScreenCloseAll`.
pub struct CloseAll;

impl Command for CloseAll {
    const ID: &'static str = "pin.close_all";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.pin.close_all")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        deps(ctx)?.hub.close_all();
        ctx.write::<PinState, _>(|s| s.jobs += 1)
    }
}

/// The picture of a pin goes to the clipboard as PNG (Ctrl+C, the toolbar's copy button).
pub struct Copy;

impl Command for Copy {
    const ID: &'static str = "pin.copy";
    type Params = IdParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.pin.copy")
    }

    fn run(ctx: &mut Ctx, p: IdParams) -> Result<(), CommandError> {
        let d = deps(ctx)?;
        // An unknown pin or a failed encode is a failure the user can see
        let png = d
            .hub
            .copy_png(p.id)
            .ok_or_else(|| failure(PinMessage::UnableToLoad))?;
        d.clipboard
            .write_image(&png)
            .map_err(|_| failure(PinMessage::UnableToLoad))
    }
}

/// Closes one pin (right click, the toolbar's close button).
pub struct Close;

impl Command for Close {
    const ID: &'static str = "pin.close";
    type Params = IdParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.pin.close")
    }

    fn run(ctx: &mut Ctx, p: IdParams) -> Result<(), CommandError> {
        deps(ctx)?.hub.close(p.id);
        Ok(())
    }
}

impl Feature for Pin {
    fn id(&self) -> &'static str {
        "pin"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(false, PinEnv(Arc::clone(&self.deps)))?;
        ins.slice(true, PinState::default())?;
        ins.command::<RunJob>()?;
        ins.command::<FromScreen>()?;
        ins.command::<FromClipboard>()?;
        ins.command::<FromFile>()?;
        ins.command::<CloseAll>()?;
        ins.command::<Copy>()?;
        ins.command::<Close>()?;
        // The five jobs of the original
        for (job, command) in [
            (JobKind::PinToScreen, "pin.run"),
            (JobKind::PinToScreenFromScreen, "pin.from_screen"),
            (JobKind::PinToScreenFromClipboard, "pin.from_clipboard"),
            (JobKind::PinToScreenFromFile, "pin.from_file"),
            (JobKind::PinToScreenCloseAll, "pin.close_all"),
        ] {
            ins.job_handler(JobHandler { job, command })?;
        }
        // A region picked while a pin waits for one becomes the pin
        let hub = self.deps.hub.clone();
        ins.subscribe::<RegionPicked>(move |e, view, _rx| {
            // Only a picture blob carries pixels
            if let Some(blob) = view.blob(e.blob)
                && let BlobData::Rgba { width, height, bytes } = &*blob
                && let Some(picture) = PinPicture::new(*width, *height, Arc::new(bytes.to_vec()))
            {
                hub.pin_region(e.x, e.y, picture);
            }
        });
        // A cancelled pick brings the start-up window back
        let hub = self.deps.hub.clone();
        ins.subscribe::<RegionPickCancelled>(move |_e, _view, _rx| {
            // Another feature's cancelled pick is not ours to report
            if hub.is_awaiting_region() {
                hub.region_pick_cancelled();
            }
        });
        Ok(())
    }
}
