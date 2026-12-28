//! The commands of the capture feature (architect §7.1): one per capture kind, plus the two job completions.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use sx_contracts::ids::TaskId;
use sx_contracts::origin::Origin;
use sx_contracts::shared::task_list::TaskList;
use sx_kernel::blobs::BlobData;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};

use crate::flow::ERROR_CAPTURE;
use crate::model::{CaptureKind, CaptureOptions};
use crate::ports::Message;
use crate::settings::CaptureSettings;
use crate::state::{CaptureEnv, CaptureState};

/// Origins of a completion command: only the job that ends.
pub const JOB_ONLY: &[Origin] = &[Origin::Job];

/// Parameters of every capture command.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunParams {
    /// The effective task settings (`AfterCaptureJob`, `CaptureSettings`, ...); a job request names them `taskSettings`.
    #[serde(default, alias = "taskSettings")]
    pub settings: Value,
    /// `Monitor`: zero-based display index.
    #[serde(default)]
    pub monitor_index: Option<usize>,
    /// `Window`: the id of the window picked from the menu.
    #[serde(default)]
    pub window_id: Option<String>,
    /// Hide the main window during the capture (menu items pass true, the tray false).
    #[serde(default)]
    pub auto_hide_form: bool,
}

/// The answer of a capture command: the capture runs on a job and ends with `capture.done`.
#[derive(Serialize)]
pub struct Started {
    /// Key of the pending capture.
    pub capture: u64,
}

/// Whether a run brought no settings: absent, null or an empty object (a menu item, a control call).
fn brought_none(given: &Value) -> bool {
    given.is_null() || given.as_object().is_some_and(serde_json::Map::is_empty)
}

/// The settings a run uses: its own, or the defaults when it brought none (a menu item, a control call).
fn effective(given: &Value) -> Value {
    // An absent or empty object means "no settings": the defaults carry the after-capture tasks.
    // The defaults stand in for the missing settings
    if brought_none(given) {
        // The defaults are a model value; the flow reads them as plain JSON.
        return sx_config::task::create_task_settings()
            .ok()
            .and_then(|v| serde_json::to_value(&v).ok())
            .unwrap_or(Value::Null);
    }
    given.clone()
}

/// Starts the job of one capture kind.
fn start(ctx: &mut Ctx, kind: CaptureKind, p: RunParams) -> Result<Started, CommandError> {
    let deps = Arc::clone(&ctx.read::<CaptureEnv>()?.0);
    let settings = CaptureSettings::from_json(&effective(&p.settings));
    // The run's own settings go with its picture; a run that brought none follows the settings document
    let task_settings = (!brought_none(&p.settings)).then(|| p.settings.clone());
    let key = deps.next_pending.fetch_add(1, Ordering::Relaxed);
    ctx.write::<CaptureState, _>(|s| s.in_flight = s.in_flight.saturating_add(1))?;
    let (window_id, monitor_index, auto_hide_form) = (p.window_id, p.monitor_index, p.auto_hide_form);
    ctx.request_job(JobSpec {
        pool: Pool::Io,
        key: None,
        group: None,
        name: "capture.run",
        run: Box::new(move |env| {
            // The picked window is looked up on the job, where a slow window list does not block the kernel.
            let window = window_id.as_deref().and_then(|id| deps.flow.find_window(id));
            let options = CaptureOptions {
                auto_hide_form,
                monitor_index,
                window,
            };
            let mut outcome = deps.flow.capture(kind, &settings, &options, env.cancel);
            // Whatever the flow produced is made by these settings
            outcome.task_settings = task_settings;
            deps.pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(key, outcome);
            CommandRequest {
                id: "capture.done".into(),
                params: json!({ "capture": key }),
            }
        }),
        failure: CommandRequest {
            id: "capture.failed".into(),
            params: json!({ "capture": key }),
        },
    });
    Ok(Started { capture: key })
}

/// Declares the command of one capture kind.
macro_rules! kind_command {
    ($name:ident, $id:literal, $label:literal, $kind:expr) => {
        #[doc = concat!("Captures `", $id, "`.")]
        pub struct $name;

        impl Command for $name {
            const ID: &'static str = $id;
            type Params = RunParams;
            type Output = Started;

            fn metadata() -> CommandMeta {
                CommandMeta::new($label)
            }

            fn run(ctx: &mut Ctx, p: RunParams) -> Result<Started, CommandError> {
                start(ctx, $kind, p)
            }
        }
    };
}

kind_command!(
    Fullscreen,
    "capture.fullscreen",
    "cmd.capture.fullscreen",
    CaptureKind::Fullscreen
);
kind_command!(
    Monitor,
    "capture.monitor",
    "cmd.capture.monitor",
    CaptureKind::Monitor
);
kind_command!(
    ActiveMonitor,
    "capture.active_monitor",
    "cmd.capture.active_monitor",
    CaptureKind::ActiveMonitor
);
kind_command!(
    Window,
    "capture.window",
    "cmd.capture.window",
    CaptureKind::Window
);
kind_command!(
    ActiveWindow,
    "capture.active_window",
    "cmd.capture.active_window",
    CaptureKind::ActiveWindow
);
kind_command!(
    CustomWindow,
    "capture.custom_window",
    "cmd.capture.custom_window",
    CaptureKind::CustomWindow
);
kind_command!(
    CustomRegion,
    "capture.custom_region",
    "cmd.capture.custom_region",
    CaptureKind::CustomRegion
);
kind_command!(
    Region,
    "capture.region",
    "cmd.capture.region",
    CaptureKind::Region
);
kind_command!(
    LastRegion,
    "capture.last_region",
    "cmd.capture.last_region",
    CaptureKind::LastRegion
);

/// Starts the pick of a region as pixels only (pin to screen, ruler): no image task follows.
pub struct RegionShot;

impl Command for RegionShot {
    const ID: &'static str = "capture.region_shot";
    type Params = RunParams;
    type Output = Started;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.capture.region_shot")
    }

    fn run(ctx: &mut Ctx, p: RunParams) -> Result<Started, CommandError> {
        let deps = Arc::clone(&ctx.read::<CaptureEnv>()?.0);
        let settings = CaptureSettings::from_json(&effective(&p.settings));
        let key = deps.next_pending.fetch_add(1, Ordering::Relaxed);
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "capture.region_shot",
            run: Box::new(move |env| {
                // A cancel or an error leaves nothing behind; the completion then announces nothing.
                if let Some(shot) = deps.flow.region_shot(&settings, env.cancel) {
                    deps.region_shots
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .insert(key, shot);
                }
                CommandRequest {
                    id: "capture.region_shot_done".into(),
                    params: json!({ "capture": key }),
                }
            }),
            // A crashed job has nothing parked: the same completion finds no key and does nothing.
            failure: CommandRequest {
                id: "capture.region_shot_done".into(),
                params: json!({ "capture": key }),
            },
        });
        Ok(Started { capture: key })
    }
}

/// The region pick ended: its pixels become a `RegionPicked` event.
pub struct RegionShotDone;

impl Command for RegionShotDone {
    const ID: &'static str = "capture.region_shot_done";
    type Params = PendingParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: JOB_ONLY,
            ..CommandMeta::new("cmd.capture.region_shot_done")
        }
    }

    fn run(ctx: &mut Ctx, p: PendingParams) -> Result<(), CommandError> {
        let deps = Arc::clone(&ctx.read::<CaptureEnv>()?.0);
        let parked = deps
            .region_shots
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&p.capture);
        // A cancel, an error or an unknown key: no picture, but a waiting feature is told to stop waiting.
        let Some((image, bounds)) = parked else {
            ctx.emit(sx_contracts::events::capture::RegionPickCancelled);
            return Ok(());
        };
        let blob = ctx.txn().blob_insert(BlobData::Rgba {
            width: image.width,
            height: image.height,
            // The frame's own buffer: the blob shares it, nothing is copied
            bytes: Arc::clone(&image.data),
        });
        ctx.emit(sx_contracts::events::capture::RegionPicked {
            blob,
            x: bounds.x,
            y: bounds.y,
            width: bounds.width,
            height: bounds.height,
        });
        Ok(())
    }
}

/// Parameters of the completion commands.
#[derive(Deserialize, Serialize)]
pub struct PendingParams {
    /// Key of the pending capture.
    pub capture: u64,
}

/// The answer of `capture.done`.
#[derive(Serialize)]
pub struct Done {
    /// The task the shot became; `None` when nothing was captured.
    pub task: Option<u64>,
}

/// Takes the outcome a finished job left behind.
fn take(ctx: &Ctx, key: u64) -> Result<Option<crate::model::Outcome>, CommandError> {
    let deps = &ctx.read::<CaptureEnv>()?.0;
    Ok(deps
        .pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&key))
}

/// The job ended: the shot becomes an `ImageCaptured` event (the tasks feature starts the image task from it).
pub struct CaptureDone;

impl Command for CaptureDone {
    const ID: &'static str = "capture.done";
    type Params = PendingParams;
    type Output = Done;

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: JOB_ONLY,
            ..CommandMeta::new("cmd.capture.done")
        }
    }

    fn run(ctx: &mut Ctx, p: PendingParams) -> Result<Done, CommandError> {
        // An unknown key (already taken) does nothing.
        let Some(outcome) = take(ctx, p.capture)? else {
            return Ok(Done { task: None });
        };
        let has_last = ctx.read::<CaptureEnv>()?.0.flow.last_region().is_some();
        // No shot: the capture was cancelled, found nothing or failed.
        let Some(shot) = outcome.shot else {
            // A cancel or a failure: no task, the state says which.
            ctx.write::<CaptureState, _>(|s| {
                s.in_flight = s.in_flight.saturating_sub(1);
                s.has_last_region = has_last;
                // A failure carries its translation key; an empty capture has none.
                match outcome.error {
                    Some(key) => {
                        s.failed = s.failed.saturating_add(1);
                        s.last_error = Some(key.to_owned());
                    }
                    None => s.empty = s.empty.saturating_add(1),
                }
            })?;
            // Nothing to hand over: no task.
            return Ok(Done { task: None });
        };
        // The task id: above everything the task list shows and everything given before (the capturer chooses it).
        let listed = ctx
            .read::<TaskList>()
            .ok()
            .and_then(|l| l.rows.iter().map(|r| r.id.0).max());
        let id = ctx
            .read::<CaptureState>()?
            .next_task
            .max(listed.map_or(1, |m| m.saturating_add(1)))
            .max(1);
        // The pixels go into a blob; the event carries only its id.
        let blob = ctx.txn().blob_insert(BlobData::Rgba {
            width: shot.image.width,
            height: shot.image.height,
            // The frame's own buffer: the blob shares it, nothing is copied
            bytes: Arc::clone(&shot.image.data),
        });
        ctx.emit(sx_contracts::events::capture::ImageCaptured {
            task: TaskId(id),
            blob,
            // The flags of this run, adjusted by the flow, travel with the picture.
            after_capture: Some(shot.after_capture.bits()),
            // The window of a window capture names the file (`%t`, `%pn`)
            window_title: shot.metadata.window_title.clone(),
            process_name: shot.metadata.process_name.clone(),
            // The settings of this run, for the pipeline that saves and uploads the picture
            task_settings: outcome.task_settings.clone(),
        });
        ctx.write::<CaptureState, _>(|s| {
            s.in_flight = s.in_flight.saturating_sub(1);
            s.captured = s.captured.saturating_add(1);
            s.last_kind = Some(shot.kind.name().to_owned());
            s.last_error = None;
            s.has_last_region = has_last;
            s.last_task = Some(id);
            s.next_task = id.saturating_add(1);
            s.last_after_capture = shot.after_capture.bits();
            s.last_allow_annotation = shot.allow_annotation;
        })?;
        Ok(Done { task: Some(id) })
    }
}

/// The job panicked: the capture is over and the state says so.
pub struct CaptureFailed;

impl Command for CaptureFailed {
    const ID: &'static str = "capture.failed";
    type Params = PendingParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: JOB_ONLY,
            ..CommandMeta::new("cmd.capture.failed")
        }
    }

    fn run(ctx: &mut Ctx, p: PendingParams) -> Result<(), CommandError> {
        // Whatever the job left behind is dropped.
        take(ctx, p.capture)?;
        ctx.read::<CaptureEnv>()?.0.flow.tell(Message::CaptureFailed);
        ctx.write::<CaptureState, _>(|s| {
            s.in_flight = s.in_flight.saturating_sub(1);
            s.failed = s.failed.saturating_add(1);
            s.last_error = Some(ERROR_CAPTURE.to_owned());
        })
    }
}

/// Registers every command of the feature.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // One command per capture kind.
    ins.command::<Fullscreen>()?;
    ins.command::<Monitor>()?;
    ins.command::<ActiveMonitor>()?;
    ins.command::<Window>()?;
    ins.command::<ActiveWindow>()?;
    ins.command::<CustomWindow>()?;
    ins.command::<CustomRegion>()?;
    ins.command::<Region>()?;
    ins.command::<LastRegion>()?;
    ins.command::<RegionShot>()?;
    ins.command::<RegionShotDone>()?;
    // The two ways a capture job ends.
    ins.command::<CaptureDone>()?;
    ins.command::<CaptureFailed>()?;
    Ok(())
}
