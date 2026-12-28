//! The watch-folders commands on the test kernel with a hand-driven watcher (`$TS watch-folder-service.test.ts`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_feature_watch_folders::{Sleeper, WatchFolders, WatchState};
use sx_kernel::scheduler::{Clock, FakeClock};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
};
use sx_platform::fake::ManualWatcher;
use sx_platform::fs::{FileSystem, WatchKind};

/// Waiting moves the fake clock, so a readiness check takes no real time.
struct Advance(FakeClock);

impl Sleeper for Advance {
    fn sleep(&self, ms: u64) {
        self.0.advance(Duration::from_millis(ms));
    }
}

/// What the stand-in `jobs.run` saw.
#[derive(Clone, Default, serde::Serialize)]
struct RunLog(Vec<Value>);

/// Stands in for the jobs feature and the settings feature: records every run, holds the screenshots folder.
struct Stub;

struct JobsRun;

impl Command for JobsRun {
    const ID: &'static str = "jobs.run";
    type Params = Value;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.jobs.run")
    }

    fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
        ctx.write::<RunLog, _>(|log| log.0.push(p))
    }
}

impl Feature for Stub {
    fn id(&self) -> &'static str {
        "stub_jobs"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(true, RunLog::default())?;
        ins.slice(
            true,
            AppConfigView {
                screenshots_folder: "/shots".into(),
                ..AppConfigView::default()
            },
        )?;
        ins.command::<JobsRun>()
    }
}

struct Rig {
    k: TestKernel,
    watcher: ManualWatcher,
    fs: Arc<dyn FileSystem>,
}

impl Rig {
    fn new() -> Self {
        let mut platform = fake_platform();
        let watcher = ManualWatcher::new();
        platform.watcher = Arc::new(watcher.clone());
        let fs = Arc::clone(&platform.fs);
        fs.create_dir_all(Path::new("/watch")).unwrap();
        let clock = FakeClock::new();
        let feature = WatchFolders::with_sleeper(
            &platform,
            Arc::new(clock.clone()) as Arc<dyn Clock>,
            Arc::new(Advance(clock)),
        );
        let inbox = feature.inbox();
        let mut k = TestKernel::with(KernelBuilder::new().add(Stub).add(feature))
            .platform(platform)
            .start()
            .unwrap();
        // The composition root does this once the runtime exists
        inbox.connect(k.dispatcher().runtime().unwrap().sender());
        Self { k, watcher, fs }
    }

    fn call(&mut self, origin: Origin, id: &str, params: Value) -> Value {
        let out = self.k.dispatch_as(origin, id, params).unwrap().output;
        self.k.settle().unwrap();
        out
    }

    fn sync(&mut self, owners: Value) -> usize {
        let out = self.call(Origin::Ui, "watch_folders.sync", json!({ "owners": owners }));
        usize::try_from(out["watching"].as_u64().unwrap()).unwrap()
    }

    fn state(&self) -> WatchState {
        self.k.view().get::<WatchState>().unwrap().clone()
    }

    fn write(&self, path: &str, body: &str) {
        self.fs
            .write_atomic(Path::new(path), body.as_bytes(), false)
            .unwrap();
    }

    fn uploads(&self) -> Vec<Value> {
        self.k.view().get::<RunLog>().unwrap().0.clone()
    }

    fn emit(&self, path: &str, kind: WatchKind) {
        self.watcher.emit(Path::new(path), kind);
    }
}

/// One workflow owner with a single folder.
fn owner(index: usize, enabled: bool, folder: Value, settings: Value) -> Value {
    json!({ "owner": { "kind": "workflow", "index": index }, "enabled": enabled, "folders": [folder], "settings": settings })
}

fn folder(path: &str, filter: &str) -> Value {
    json!({ "path": path, "filter": filter, "includeSubdirectories": false, "moveFilesToScreenshotsFolder": false })
}

/// Covers: [F-WF-01] [F-WF-02] [F-HK-14]
#[test]
fn a_created_ready_file_uploads_with_the_workflows_settings_and_other_files_and_events_are_ignored() {
    // Scenario: png created and stable; txt created; png changed; png created twice
    let mut r = Rig::new();
    let mut f = folder("/watch", "*.png");
    f["includeSubdirectories"] = json!(true);
    assert_eq!(
        r.sync(json!([owner(0, true, f, json!({ "description": "Mine" }))])),
        1
    );
    assert_eq!(r.state().active, vec!["/watch".to_owned()]);
    // Files exist before the events: the readiness wait reads their size
    r.write("/watch/a.png", "PIXELS");
    r.write("/watch/b.txt", "x");
    // The filter drops the txt, Changed is not a creation, the second Created is a duplicate
    r.emit("/watch/b.txt", WatchKind::Created);
    r.emit("/watch/a.png", WatchKind::Changed);
    r.emit("/watch/a.png", WatchKind::Created);
    r.emit("/watch/a.png", WatchKind::Created);
    r.k.settle().unwrap();
    let uploads = r.uploads();
    // One upload, with the owner's settings
    assert_eq!(uploads.len(), 1, "{uploads:?}");
    assert_eq!(uploads[0]["file"], "/watch/a.png");
    assert_eq!(uploads[0]["job"], "FileUpload");
    assert_eq!(uploads[0]["taskSettings"]["description"], "Mine");
}

/// Covers: [F-WF-01]
#[test]
fn a_subfolder_file_uploads_only_when_the_folder_is_recursive() {
    let mut r = Rig::new();
    // Recursive folder first
    let mut deep = folder("/watch", "*.png");
    deep["includeSubdirectories"] = json!(true);
    r.sync(json!([owner(0, true, deep, json!({}))]));
    r.fs.create_dir_all(Path::new("/watch/sub")).unwrap();
    r.write("/watch/sub/a.png", "PIXELS");
    r.emit("/watch/sub/a.png", WatchKind::Created);
    r.k.settle().unwrap();
    // The nested file was seen
    assert_eq!(r.uploads().len(), 1);
    // Flat: the same file is not seen
    r.sync(json!([owner(0, true, folder("/watch", "*.png"), json!({}))]));
    r.write("/watch/sub/b.png", "PIXELS");
    r.emit("/watch/sub/b.png", WatchKind::Created);
    r.k.settle().unwrap();
    assert_eq!(r.uploads().len(), 1);
}

/// Covers: [F-WF-01] [FS-13-04]
#[test]
fn moving_to_the_screenshots_folder_uploads_the_moved_path() {
    let mut r = Rig::new();
    let mut f = folder("/watch", "*.png");
    // The folder moves new files into the screenshots folder (/shots in the rig)
    f["moveFilesToScreenshotsFolder"] = json!(true);
    r.sync(json!([owner(0, true, f, json!({}))]));
    r.write("/watch/a.png", "PIXELS");
    r.emit("/watch/a.png", WatchKind::Created);
    r.k.settle().unwrap();
    // The upload takes the moved path; the source is gone and the content intact
    assert_eq!(r.uploads()[0]["file"], "/shots/a.png");
    assert!(r.fs.stat(Path::new("/watch/a.png")).is_err());
    assert_eq!(r.fs.read(Path::new("/shots/a.png")).unwrap(), b"PIXELS");
}

/// Covers: [F-WF-01] [FS-13-04]
#[test]
fn an_existing_target_leaves_the_file_where_it_is_and_uploads_nothing() {
    let mut r = Rig::new();
    let mut f = folder("/watch", "*.png");
    f["moveFilesToScreenshotsFolder"] = json!(true);
    r.sync(json!([owner(0, true, f, json!({}))]));
    // The target is taken already
    r.write("/shots/a.png", "OLD");
    r.write("/watch/a.png", "PIXELS");
    r.emit("/watch/a.png", WatchKind::Created);
    r.k.settle().unwrap();
    // Nothing is uploaded and the source is untouched, counted as dropped
    assert!(r.uploads().is_empty());
    assert_eq!(r.fs.read(Path::new("/watch/a.png")).unwrap(), b"PIXELS");
    assert_eq!(r.state().dropped, 1);
}

/// Covers: [F-WF-01] [F-WF-05]
#[test]
fn disabled_missing_and_repeated_registrations_are_handled() {
    // A workflow without WatchFolderEnabled watches nothing
    let mut r = Rig::new();
    assert_eq!(
        r.sync(json!([owner(0, false, folder("/watch", "*.png"), json!({}))])),
        0
    );
    // A missing folder is not watched but remembered
    assert_eq!(
        r.sync(json!([owner(0, true, folder("/nowhere", "*.png"), json!({}))])),
        0
    );
    assert_eq!(r.state().missing, 1);
    // update() starts over: the old watch stops, so one event still makes one upload
    r.sync(json!([owner(0, true, folder("/watch", "*.png"), json!({}))]));
    let before = r.state().generation;
    r.call(Origin::Ui, "watch_folders.update", json!({}));
    assert_eq!(r.state().generation, before + 1);
    r.write("/watch/a.png", "PIXELS");
    r.emit("/watch/a.png", WatchKind::Created);
    r.k.settle().unwrap();
    assert_eq!(r.uploads().len(), 1);
    // dispose stops everything
    r.call(Origin::Ui, "watch_folders.dispose", json!({}));
    assert!(r.state().active.is_empty());
    r.write("/watch/b.png", "PIXELS");
    r.emit("/watch/b.png", WatchKind::Created);
    r.k.settle().unwrap();
    assert_eq!(r.uploads().len(), 1);
}

/// Covers: [F-WF-01] [PS-03]
#[test]
fn an_unrelated_change_keeps_the_watches_and_update_still_starts_over() {
    let mut r = Rig::new();
    let owners = json!([owner(0, true, folder("/watch", "*.png"), json!({}))]);
    r.sync(owners.clone());
    let first = r.state().generation;
    // The same folders again (what every finished task causes): nothing is registered again
    r.sync(owners);
    assert_eq!(r.state().generation, first);
    // The forced update registers again even with the same settings
    r.call(
        Origin::Ui,
        "watch_folders.sync",
        json!({ "owners": [owner(0, true, folder("/watch", "*.png"), json!({}))], "force": true }),
    );
    assert_eq!(r.state().generation, first + 1);
}

/// Covers: [F-WF-01] [PS-03]
#[test]
fn a_changed_path_filter_flag_or_enabled_state_registers_again_and_a_second_workflow_adds_a_watch() {
    let mut r = Rig::new();
    let base = folder("/watch", "*.png");
    r.sync(json!([owner(0, true, base.clone(), json!({}))]));
    let g = r.state().generation;
    // 1. The filter
    let mut f = base.clone();
    f["filter"] = json!("*.jpg");
    r.sync(json!([owner(0, true, f.clone(), json!({}))]));
    assert_eq!(r.state().generation, g + 1);
    // 2. The sub-folder flag
    f["includeSubdirectories"] = json!(true);
    r.sync(json!([owner(0, true, f.clone(), json!({}))]));
    assert_eq!(r.state().generation, g + 2);
    // 3. The move flag
    f["moveFilesToScreenshotsFolder"] = json!(true);
    r.sync(json!([owner(0, true, f.clone(), json!({}))]));
    assert_eq!(r.state().generation, g + 3);
    // 4. Switching the workflow off stops everything
    assert_eq!(r.sync(json!([owner(0, false, f.clone(), json!({}))])), 0);
    assert!(r.state().active.is_empty());
    // 5. A second workflow with its own watch folder is registered next to the first
    let two = r.sync(json!([
        owner(0, true, f, json!({})),
        owner(1, true, folder("/watch", "*.gif"), json!({}))
    ]));
    assert_eq!(two, 2);
    assert_eq!(r.state().active, vec!["/watch".to_owned(), "/watch".to_owned()]);
}

/// Covers: [F-WF-01] [F-HK-14] [PS-03]
#[test]
fn a_file_after_an_unrelated_edit_uploads_with_the_edited_settings() {
    let mut r = Rig::new();
    r.sync(json!([owner(
        0,
        true,
        folder("/watch", "*.png"),
        json!({ "description": "Old" })
    )]));
    let g = r.state().generation;
    // The description changes; the watch is kept
    r.sync(json!([owner(
        0,
        true,
        folder("/watch", "*.png"),
        json!({ "description": "Edited" })
    )]));
    assert_eq!(r.state().generation, g);
    r.write("/watch/a.png", "PIXELS");
    r.emit("/watch/a.png", WatchKind::Created);
    r.k.settle().unwrap();
    assert_eq!(r.uploads()[0]["taskSettings"]["description"], "Edited");
}

/// Covers: [F-WF-01] [PS-03]
#[test]
fn a_folder_created_later_is_picked_up_by_the_next_unchanged_sync() {
    let mut r = Rig::new();
    let owners = json!([owner(0, true, folder("/later", "*.png"), json!({}))]);
    assert_eq!(r.sync(owners.clone()), 0);
    // Still missing: nothing to do
    assert_eq!(r.sync(owners.clone()), 0);
    // Created: the same settings now register it
    r.fs.create_dir_all(Path::new("/later")).unwrap();
    assert_eq!(r.sync(owners), 1);
    assert_eq!(r.state().active, vec!["/later".to_owned()]);
}

/// Covers: [F-WF-05]
#[test]
fn an_event_whose_watch_was_replaced_meanwhile_is_dropped() {
    let mut r = Rig::new();
    r.sync(json!([owner(0, true, folder("/watch", "*.png"), json!({}))]));
    r.write("/watch/a.png", "PIXELS");
    // The event is posted, then the watches are disposed before anything is handled
    r.emit("/watch/a.png", WatchKind::Created);
    r.call(Origin::Ui, "watch_folders.dispose", json!({}));
    assert!(r.uploads().is_empty());
}

/// Covers: [F-WF-03]
#[test]
fn a_file_that_keeps_growing_is_given_up() {
    let mut r = Rig::new();
    r.sync(json!([owner(0, true, folder("/watch", "*.png"), json!({}))]));
    // An empty file never becomes ready
    r.write("/watch/a.png", "");
    r.emit("/watch/a.png", WatchKind::Created);
    r.k.settle().unwrap();
    assert!(r.uploads().is_empty());
    assert_eq!(r.state().dropped, 1);
}

/// Covers: [F-WF-05] owner review 2026-12-28 #14: a new file that could not be read or moved is told; one that already exists in the
/// screenshots folder stays silent, as the option means it
#[test]
fn a_watched_file_that_is_not_uploaded_tells_the_user() {
    let mut r = Rig::new();
    // (how the wait ended, a tip)
    for (outcome, told) in [("gaveUp", true), ("failed", true), ("skipped", false)] {
        let done =
            r.k.dispatch_as(
                Origin::Job,
                "watch_folders.ready",
                json!({ "generation": r.state().generation, "owner": { "kind": "default" }, "path": "/watch/a.png", "outcome": outcome }),
            )
            .unwrap();
        let tip = done.follow_ups.iter().any(|f| f.id == "notifications.show_tip");
        assert_eq!(tip, told, "{outcome}");
    }
}
