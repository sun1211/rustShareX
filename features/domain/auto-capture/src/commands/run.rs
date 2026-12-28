//! The capture loop. Original: `AutoCaptureWindow` start/stop and its timer. Ported from: `$TS auto-capture-service.ts`
//! (`start`, `stop`, `loop`).

use super::{NoParams, meta, meta_job, meta_timer};
use crate::rules::{FIRST_DELAY_MS, RETRY_DELAY_MS, STEP_MS, countdown, is_busy, next_delay_ms, run_flags};
use crate::shot::{ShotError, take_shot};
use crate::state::{AutoCaptureEnv, AutoCaptureState, OptionsSlice};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;
use sx_contracts::ids::JobKey;
use sx_contracts::shared::task_list::TaskList;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::scheduler::TimerKey;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx};

/// Translation key shown when a run ended because a shot failed.
pub const CAPTURE_ERROR: &str = "error.capture";
/// What the user is told when a failed shot ended the run.
const RUN_ENDED: &str = "Auto capture stopped because the screen could not be captured.";

/// The timer of the next shot.
fn tick_key() -> TimerKey {
    TimerKey("auto_capture.tick".to_owned())
}

/// The timer of the countdown display.
fn beat_key() -> TimerKey {
    TimerKey("auto_capture.beat".to_owned())
}

/// Arms the shot timer `after_ms` from now and records the wait for the countdown.
fn arm_tick(ctx: &mut Ctx, generation: u64, after_ms: u64) -> Result<(), CommandError> {
    // The countdown restarts with every wait.
    ctx.write::<AutoCaptureState, _>(|s| {
        s.interval_ms = after_ms;
        s.elapsed_ms = 0;
        let c = countdown(after_ms, 0);
        s.seconds_left = c.seconds_left;
        s.percent = c.percent;
    })?;
    ctx.schedule(
        tick_key(),
        Duration::from_millis(after_ms),
        CommandRequest {
            id: "auto_capture.tick".into(),
            params: json!({ "generation": generation }),
        },
    );
    Ok(())
}

/// Ends the run: timers off, window restored.
fn end_run(ctx: &mut Ctx, error: Option<&str>) -> Result<(), CommandError> {
    // The run stops and the generation moves on, so late timers and answers are ignored.
    ctx.write::<AutoCaptureState, _>(|s| {
        s.running = false;
        s.capturing = false;
        s.minimized = false;
        s.generation = s.generation.saturating_add(1);
        s.last_error = error.map(str::to_owned);
    })?;
    ctx.cancel_timer(tick_key());
    ctx.cancel_timer(beat_key());
    Ok(())
}

/// The answer of `auto_capture.start`.
#[derive(Serialize)]
pub struct Started {
    /// False when a run was already under way.
    pub started: bool,
}

/// Parameters of `auto_capture.start`.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartParams {
    /// After-capture tasks for this run; the default task settings when absent.
    #[serde(default)]
    pub after_capture: Option<u32>,
}

/// Starts capturing: the first shot comes one second later.
pub struct Start;

impl Command for Start {
    const ID: &'static str = "auto_capture.start";
    type Params = StartParams;
    type Output = Started;

    fn metadata() -> CommandMeta {
        meta("cmd.auto_capture.start")
    }

    fn run(ctx: &mut Ctx, p: StartParams) -> Result<Started, CommandError> {
        let opts = ctx.read::<OptionsSlice>()?.0.clone();
        // A second start while running is refused.
        if ctx.read::<AutoCaptureState>()?.running {
            return Ok(Started { started: false });
        }
        // The region and tasks are fixed now; later option changes apply to the next run. Nobody can annotate.
        // The run's own tasks win, then the window's; with none the default task settings decide (the host reads them)
        let flags = p.after_capture.or(opts.after_capture).map(run_flags);
        let generation = ctx.read::<AutoCaptureState>()?.generation.saturating_add(1);
        ctx.write::<AutoCaptureState, _>(|s| {
            s.running = true;
            s.count = 0;
            s.generation = generation;
            s.capturing = false;
            s.minimized = opts.minimize_to_tray;
            s.last_error = None;
            s.run_region = opts.region;
            s.run_flags = flags;
        })?;
        arm_tick(ctx, generation, FIRST_DELAY_MS)?;
        // The countdown display starts beating.
        ctx.schedule(
            beat_key(),
            Duration::from_millis(STEP_MS),
            CommandRequest {
                id: "auto_capture.beat".into(),
                params: json!({ "generation": generation }),
            },
        );
        Ok(Started { started: true })
    }
}

/// The answer of `auto_capture.stop`.
#[derive(Serialize)]
pub struct Stopped {
    /// False when nothing was running.
    pub stopped: bool,
}

/// Stops capturing and restores the window.
pub struct Stop;

impl Command for Stop {
    const ID: &'static str = "auto_capture.stop";
    type Params = NoParams;
    type Output = Stopped;

    fn metadata() -> CommandMeta {
        meta("cmd.auto_capture.stop")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<Stopped, CommandError> {
        // Stopping an idle feature is harmless.
        if !ctx.read::<AutoCaptureState>()?.running {
            return Ok(Stopped { stopped: false });
        }
        end_run(ctx, None)?;
        Ok(Stopped { stopped: true })
    }
}

/// Parameters of the timer commands.
#[derive(Deserialize, Serialize)]
pub struct GenerationParams {
    /// The run the timer belongs to.
    pub generation: u64,
}

/// Time for the next shot, or a one-second postponement while tasks are busy.
pub struct Tick;

impl Command for Tick {
    const ID: &'static str = "auto_capture.tick";
    type Params = GenerationParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_timer("cmd.auto_capture.tick")
    }

    fn run(ctx: &mut Ctx, p: GenerationParams) -> Result<(), CommandError> {
        let state = ctx.read::<AutoCaptureState>()?;
        // A timer of a stopped or older run does nothing.
        if !state.running || state.generation != p.generation {
            return Ok(());
        }
        let (region, flags) = (state.run_region, state.run_flags);
        let wait_upload = ctx.read::<OptionsSlice>()?.0.wait_upload;
        // Uploads pending: look again in a second instead of piling up pictures.
        if wait_upload && ctx.read::<TaskList>().is_ok_and(is_busy) {
            return arm_tick(ctx, p.generation, RETRY_DELAY_MS);
        }
        let deps = std::sync::Arc::clone(&ctx.read::<AutoCaptureEnv>()?.0);
        ctx.write::<AutoCaptureState, _>(|s| s.capturing = true)?;
        let generation = p.generation;
        // The answer for a failure of the job itself, same shape as a failed shot.
        let answer = move |error: Option<&str>| CommandRequest {
            id: "auto_capture.shot_done".into(),
            params: json!({ "generation": generation, "ok": error.is_none(), "error": error }),
        };
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: Some(JobKey("auto_capture.shot".to_owned())),
            group: None,
            name: "auto_capture.shot",
            run: Box::new(move |env| {
                // Capture, then hand the picture to the task pipeline.
                let shot = take_shot(&deps.capturer, region, flags, env.cancel);
                // The outcome becomes the answer command.
                match shot.and_then(|s| deps.sink.deliver(s)) {
                    // Done: the count and the next wait follow in `shot_done`.
                    Ok(()) => answer(None),
                    // The run was stopped meanwhile.
                    Err(ShotError::Cancelled) => answer(Some("cancelled")),
                    // Capture or pipeline failure.
                    Err(_) => answer(Some(CAPTURE_ERROR)),
                }
            }),
            failure: CommandRequest {
                id: "auto_capture.shot_done".into(),
                params: json!({ "generation": generation, "ok": false, "error": CAPTURE_ERROR }),
            },
        });
        Ok(())
    }
}

/// One step of the countdown display.
pub struct Beat;

impl Command for Beat {
    const ID: &'static str = "auto_capture.beat";
    type Params = GenerationParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_timer("cmd.auto_capture.beat")
    }

    fn run(ctx: &mut Ctx, p: GenerationParams) -> Result<(), CommandError> {
        let state = ctx.read::<AutoCaptureState>()?;
        // A timer of a stopped or older run does nothing and does not re-arm.
        if !state.running || state.generation != p.generation {
            return Ok(());
        }
        // The wait advances one step; a shot being taken holds it at the end.
        ctx.write::<AutoCaptureState, _>(|s| {
            s.elapsed_ms = s.elapsed_ms.saturating_add(STEP_MS).min(s.interval_ms);
            let c = countdown(s.interval_ms, s.elapsed_ms);
            s.seconds_left = c.seconds_left;
            s.percent = c.percent;
        })?;
        ctx.schedule(
            beat_key(),
            Duration::from_millis(STEP_MS),
            CommandRequest {
                id: "auto_capture.beat".into(),
                params: json!({ "generation": p.generation }),
            },
        );
        Ok(())
    }
}

/// The answer of a shot job.
#[derive(Deserialize, Serialize)]
pub struct ShotDoneParams {
    /// The run the shot belongs to.
    pub generation: u64,
    /// The picture was taken and handed over.
    pub ok: bool,
    /// Why not.
    #[serde(default)]
    pub error: Option<String>,
}

/// Counts a finished shot and arms the next one, or ends the run when the shot failed.
pub struct ShotDone;

impl Command for ShotDone {
    const ID: &'static str = "auto_capture.shot_done";
    type Params = ShotDoneParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.auto_capture.shot_done")
    }

    fn run(ctx: &mut Ctx, p: ShotDoneParams) -> Result<(), CommandError> {
        let state = ctx.read::<AutoCaptureState>()?;
        // The answer of a run that was stopped meanwhile is dropped.
        if !state.running || state.generation != p.generation {
            return Ok(());
        }
        // A failed shot ends the run and says why (the original's loop ends on an exception).
        if !p.ok {
            let error = p.error.unwrap_or_else(|| CAPTURE_ERROR.to_owned());
            // The user expects more pictures, so the end of the run is told
            ctx.enqueue(CommandRequest {
                id: "notifications.show_tip".into(),
                params: json!({ "text": RUN_ENDED }),
            });
            // The timers stop and the window comes back
            return end_run(ctx, Some(&error));
        }
        // The repeat time is read again so a change while running applies from the next shot.
        let delay = next_delay_ms(ctx.read::<OptionsSlice>()?.0.repeat_time);
        ctx.write::<AutoCaptureState, _>(|s| {
            s.count = s.count.saturating_add(1);
            s.capturing = false;
        })?;
        arm_tick(ctx, p.generation, delay)
    }
}
