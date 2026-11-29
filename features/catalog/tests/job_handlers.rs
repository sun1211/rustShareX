//! The five jobs that had no handler (flow 04; plan gap G4): the video converter, trimmer and thumbnailer, the animated
//! GIF trimmer and `DisableHotkeys`. A composition of the catalog without video adapters (this test's, the command
//! line's) handles them too, so no job is pending and `jobs.status` has nothing to explain.
//! Ported from: `$TS apps/desktop/src/main/index.ts` (`DisableHotkeys`) and `tool-jobs.ts` (`WINDOW_JOBS`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{platform, start, start_on};
use serde_json::json;
use sx_catalog::{PENDING, pending_requests};
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_feature_hotkeys::HotkeysState;
use sx_feature_notifications::NotificationsState;
use sx_feature_tools_video::gif::GifState;
use sx_feature_tools_video::trimmer::TrimmerState;
use sx_feature_tools_video::video_tools::state::VideoState;
use sx_kernel::testing::TestKernel;

/// The jobs of this card with the command that handles each (the video windows open on a counter, the hotkeys toggle).
const FIVE: [(JobKind, &str); 5] = [
    (JobKind::VideoConverter, "video_tools.open_converter"),
    (JobKind::VideoTrimmer, "video_trimmer.open_window"),
    (JobKind::VideoThumbnailer, "video_tools.open_thumbnailer"),
    (JobKind::AnimatedGifTrimmer, "gif_tools.open_window"),
    (JobKind::DisableHotkeys, "hotkeys.disable_job"),
];

/// `jobs.run` for `job`, settled; the answer of the jobs feature.
fn run_job(k: &mut TestKernel, job: JobKind) -> serde_json::Value {
    let out = k
        .dispatch_as(Origin::Control, "jobs.run", json!({ "job": job.row().name }))
        .unwrap_or_else(|e| panic!("{job:?}: {e:?}"))
        .output;
    k.settle().expect("the job settles");
    out
}

/// Covers: [FS-04-01]
#[test]
fn no_job_is_pending_and_jobs_status_reports_every_job_handled() {
    // 1. Nothing waits for a later card, so the start-up marks nothing.
    assert!(PENDING.is_empty(), "pending rows: {PENDING:?}");
    assert!(pending_requests(Origin::Launch).is_empty());
    // 2. The composition of the catalog tests passes no video adapters, and still every job is handled.
    let mut k = start();
    let status = serde_json::to_value(
        k.dispatch(sx_kernel::Request::new("jobs.status", Origin::Cli))
            .expect("jobs.status runs")
            .output,
    )
    .unwrap();
    assert_eq!(status["notYetPorted"], json!([]), "{status}");
    assert_eq!(status["unhandled"], json!([]), "{status}");
    // 81 jobs: the 82 members of the enum without `None`.
    assert_eq!(status["handled"], json!(JobKind::ALL.len() - 1), "{status}");
}

/// Covers: [FS-04-01]
#[test]
fn each_of_the_five_jobs_reaches_its_own_handler() {
    let mut k = start();
    // The registry names the handler of each job.
    for (job, command) in FIVE {
        assert_eq!(
            k.dispatcher().registry().handler_for(job),
            Some(command),
            "{job:?}"
        );
    }
    // A run dispatches to that handler, whatever the composition.
    for (job, command) in FIVE {
        let out = run_job(&mut k, job);
        assert_eq!(out["status"], "dispatched", "{job:?}: {out}");
        assert_eq!(out["handler"], command, "{job:?}");
    }
}

/// Covers: [FS-15-01][FS-04-01]
/// Ports: `$TS apps/desktop/src/main/tool-jobs.ts` `WINDOW_JOBS` (VideoConverter, VideoTrimmer, VideoThumbnailer, AnimatedGifTrimmer)
#[test]
fn the_four_video_jobs_ask_their_window_to_open_once_per_run() {
    let mut k = start();
    // Each run is one request to open; the windows draw when their counter moves.
    for _ in 0..2 {
        for job in [
            JobKind::VideoConverter,
            JobKind::VideoTrimmer,
            JobKind::VideoThumbnailer,
            JobKind::AnimatedGifTrimmer,
        ] {
            run_job(&mut k, job);
        }
    }
    let video = k.view().get::<VideoState>().unwrap().clone();
    // The converter and the thumbnailer share the video tools feature and count apart.
    assert_eq!((video.converter_opens, video.thumbnailer_opens), (2, 2));
    assert_eq!(k.view().get::<TrimmerState>().unwrap().window_opens, 2);
    assert_eq!(k.view().get::<GifState>().unwrap().window_opens, 2);
}

/// Covers: [FS-03-07][FS-04-01]
/// Ports: `$TS apps/desktop/src/main/index.ts` `services.jobs.register("DisableHotkeys", …)` and `announceHotkeysToggled`
#[test]
fn the_disable_hotkeys_job_toggles_the_hotkeys_with_the_sound_and_the_tip() {
    let (p, fakes) = platform();
    let mut k = start_on(p);
    assert!(!k.view().get::<HotkeysState>().unwrap().disabled);
    // 1. First press: off. The workflow's settings are the default task settings, so the sound plays and the tip shows.
    run_job(&mut k, JobKind::DisableHotkeys);
    assert!(k.view().get::<HotkeysState>().unwrap().disabled);
    assert_eq!(fakes.sound.played().len(), 1);
    let shown = k.view().get::<NotificationsState>().unwrap().clone();
    assert_eq!(shown.shown, 1);
    assert_eq!(
        shown.current.expect("the tip is on screen").text,
        "Hotkeys disabled."
    );
    // 2. Second press: on again, announced again.
    run_job(&mut k, JobKind::DisableHotkeys);
    assert!(!k.view().get::<HotkeysState>().unwrap().disabled);
    assert_eq!(fakes.sound.played().len(), 2);
    assert_eq!(
        k.view()
            .get::<NotificationsState>()
            .unwrap()
            .current
            .clone()
            .unwrap()
            .text,
        "Hotkeys enabled."
    );
}

/// Covers: [FS-03-07]
/// Edge case: a workflow whose own settings turn the sound and the tip off gets neither, and the toggle still happens.
#[test]
fn the_disable_hotkeys_job_obeys_the_notification_settings_of_its_workflow() {
    let (p, fakes) = platform();
    let mut k = start_on(p);
    let mut settings =
        serde_json::to_value(sx_config::task::create_task_settings().expect("defaults")).unwrap();
    // The workflow keeps its own General section (otherwise the defaults' one wins): no action sound, no toast after a task.
    settings["UseDefaultGeneralSettings"] = json!(false);
    settings["GeneralSettings"]["PlaySoundAfterAction"] = json!(false);
    settings["GeneralSettings"]["ShowToastNotificationAfterTaskCompleted"] = json!(false);
    k.dispatch_as(
        Origin::Control,
        "jobs.run",
        json!({ "job": "DisableHotkeys", "taskSettings": settings }),
    )
    .expect("jobs.run runs");
    k.settle().expect("settles");
    assert!(k.view().get::<HotkeysState>().unwrap().disabled);
    assert!(fakes.sound.played().is_empty());
    assert_eq!(k.view().get::<NotificationsState>().unwrap().shown, 0);
}
