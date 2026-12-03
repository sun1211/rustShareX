//! Commands of the `history` feature on the test kernel with the fake platform.
//! Ported from: `$TS packages/core/test/services/{history-service,history-notification-clipboard}.test.ts` and
//! `packages/core/src/testing/contracts/history-store.contract.ts` (service level), plus failure paths.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, Mutex};
use sx_contracts::events::history::HistoryItemAdded;
use sx_contracts::origin::Origin;
use sx_feature_history::{History, HistoryState};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
};
use sx_platform::bundle::Platform;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::history_db::{HistoryDb, HistoryFilter, HistoryItem, HistoryRecord};
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest, HttpResponse};

/// Counts `HistoryItemAdded` events through a reaction, to prove the event is published.
#[derive(Clone, Default, serde::Serialize)]
struct Seen {
    rows: Vec<u64>,
}

struct Note;
impl Command for Note {
    const ID: &'static str = "probe.note";
    type Params = u64;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta {
            reaction_safe: true,
            ..CommandMeta::new("cmd.probe.note")
        }
    }
    fn run(ctx: &mut Ctx, row: u64) -> Result<(), CommandError> {
        ctx.write::<Seen, _>(|s| s.rows.push(row))
    }
}

struct Probe;
impl Feature for Probe {
    fn id(&self) -> &'static str {
        "probe"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(false, Seen::default())?;
        ins.command::<Note>()?;
        // A reaction may only enqueue a command; the command writes the slice.
        ins.subscribe::<HistoryItemAdded>(|e, _view, reactions| {
            reactions.enqueue(sx_kernel::CommandRequest {
                id: "probe.note".into(),
                params: json!(e.row),
            });
        });
        Ok(())
    }
}

/// Records every URL requested and answers 200.
#[derive(Default)]
struct RecordingHttp {
    urls: Mutex<Vec<String>>,
    fail: bool,
}

impl HttpClient for RecordingHttp {
    fn request(&self, request: &HttpRequest, _options: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        // Every request is recorded, then answered or refused.
        self.urls
            .lock()
            .unwrap()
            .push(format!("{} {}", request.method, request.url));
        // An offline client fails every call.
        if self.fail {
            // The caller sees an I/O error.
            return Err(PlatformError::Io("offline".into()));
        }
        Ok(HttpResponse {
            status: 200,
            ..HttpResponse::default()
        })
    }
}

/// A database that refuses every call.
struct BrokenDb;
impl HistoryDb for BrokenDb {
    fn add(&self, _item: &HistoryItem) -> PlatformResult<i64> {
        Err(PlatformError::Io("disk full".into()))
    }
    fn query(&self, _filter: &HistoryFilter) -> PlatformResult<Vec<HistoryRecord>> {
        Err(PlatformError::Io("locked".into()))
    }
    fn by_ids(&self, _ids: &[i64]) -> PlatformResult<Vec<HistoryRecord>> {
        Err(PlatformError::Io("locked".into()))
    }
    fn update(&self, _record: &HistoryRecord) -> PlatformResult<()> {
        Err(PlatformError::Io("locked".into()))
    }
    fn delete(&self, _ids: &[i64]) -> PlatformResult<()> {
        Err(PlatformError::Io("locked".into()))
    }
    fn import_legacy(&self, _items: &[HistoryItem]) -> PlatformResult<()> {
        Err(PlatformError::Io("locked".into()))
    }
}

/// A kernel with the real history feature, the probe and the in-memory platform.
struct Rig {
    k: TestKernel,
    p: Platform,
    http: Arc<RecordingHttp>,
}

fn rig_with(prepare: impl FnOnce(&mut Platform), sandbox: bool, http_fails: bool) -> Rig {
    // The in-memory platform with a recording HTTP client.
    let mut p = fake_platform();
    let http = Arc::new(RecordingHttp {
        fail: http_fails,
        ..RecordingHttp::default()
    });
    p.http = http.clone();
    prepare(&mut p);
    // Sandbox mode has no database.
    let history = if sandbox {
        History::sandboxed(&p)
    } else {
        History::new(&p)
    };
    let k = TestKernel::with(KernelBuilder::new().add(history).add(Probe))
        .platform(p.clone())
        .start()
        .unwrap();
    Rig { k, p, http }
}

fn rig() -> Rig {
    rig_with(|_| {}, false, false)
}

impl Rig {
    /// Dispatches as the UI and waits for the jobs.
    fn ui(&mut self, id: &str, params: Value) -> Result<Value, CommandError> {
        let out = self.k.dispatch_as(Origin::Ui, id, params)?.output;
        self.k.settle().unwrap();
        Ok(out)
    }

    fn state(&self) -> HistoryState {
        self.k.view().get::<HistoryState>().unwrap().clone()
    }

    /// Every row of the database, newest first.
    fn db(&self) -> Vec<HistoryRecord> {
        self.p.history.query(&HistoryFilter::default()).unwrap()
    }

    fn file(&self, path: &str, bytes: &[u8]) {
        self.p.fs.write_atomic(Path::new(path), bytes, false).unwrap();
    }

    fn exists(&self, path: &str) -> bool {
        self.p.fs.stat(Path::new(path)).is_ok()
    }

    /// Adds a row straight to the database.
    fn row(&self, name: &str, path: &str, kind: &str) -> i64 {
        self.p
            .history
            .add(&HistoryItem {
                file_name: name.into(),
                file_path: path.into(),
                date_time: "2024-01-01T00:00:00".into(),
                item_type: kind.into(),
                ..HistoryItem::default()
            })
            .unwrap()
    }
}

/// The params the tasks feature sends for a finished upload.
fn task(over: Value) -> Value {
    // A finished screenshot upload.
    let mut base = json!({
        "fileName": "shot.png",
        "filePath": "/pics/shot.png",
        "dataType": "image",
        "dateTime": "2024-03-09T12:00:00",
        "host": "example.com",
        "url": "https://i.example/shot.png",
        "windowTitle": "Chrome",
        "processName": "chrome",
        "completion": { "hasResult": true, "historySaveTasks": true, "historyCheckUrl": false, "hasUrl": true }
    });
    // Each key of `over` replaces the one in the base.
    if let (Some(b), Some(o)) = (base.as_object_mut(), over.as_object()) {
        // Copy the overrides over the defaults.
        for (k, v) in o {
            b.insert(k.clone(), v.clone());
        }
    }
    base
}

fn record(r: &mut Rig, params: Value) -> Value {
    let out =
        r.k.dispatch_as(Origin::Event, "history.record", params)
            .unwrap()
            .output;
    r.k.settle().unwrap();
    out
}

/// Covers: [F-TASK-04][FS-17-01][F-HIST-01][F-HIST-02]
#[test]
fn a_completed_task_adds_one_row_with_tags_and_publishes_the_event() {
    let mut r = rig();
    assert_eq!(record(&mut r, task(json!({}))), json!({ "recorded": true }));
    // The row is in the database (the system), not only in a slice.
    let rows = r.db();
    assert_eq!(rows.len(), 1);
    let row = rows.first().unwrap();
    assert_eq!(
        (row.item.file_name.as_str(), row.item.item_type.as_str()),
        ("shot.png", "Image")
    );
    assert_eq!(
        (row.item.host.as_str(), row.item.url.as_str()),
        ("example.com", "https://i.example/shot.png")
    );
    assert_eq!(row.item.tags.get("WindowTitle"), Some(&Some("Chrome".to_owned())));
    assert_eq!(row.item.tags.get("ProcessName"), Some(&Some("chrome".to_owned())));
    // The completion command counted it and emitted HistoryItemAdded, which the probe heard.
    let s = r.state();
    assert_eq!((s.added, s.last_added_row), (1, Some(1)));
    assert_eq!(r.k.view().get::<Seen>().unwrap().rows, [1]);
}

/// Covers: [F-TASK-04][FS-17-01]
#[test]
fn a_task_without_result_or_setting_or_required_url_adds_nothing() {
    let mut r = rig();
    assert_eq!(
        record(
            &mut r,
            task(json!({ "completion": { "hasResult": true, "historySaveTasks": false, "hasUrl": true } }))
        ),
        json!({ "recorded": false })
    );
    assert_eq!(
        record(
            &mut r,
            task(
                json!({ "completion": { "hasResult": true, "historySaveTasks": true, "historyCheckUrl": true, "hasUrl": false } })
            )
        ),
        json!({ "recorded": false })
    );
    assert_eq!(
        record(
            &mut r,
            task(json!({ "completion": { "hasResult": false, "historySaveTasks": true } }))
        ),
        json!({ "recorded": false })
    );
    assert!(r.db().is_empty());
    assert_eq!(r.state().added, 0);
    // One that passes still works afterwards.
    record(&mut r, task(json!({})));
    assert_eq!(r.db().len(), 1);
}

/// Covers: [F-TASK-04][F-HIST-01]
#[test]
fn text_and_file_results_keep_their_type_and_empty_urls_stay_empty() {
    let mut r = rig();
    // A text and a file result.
    record(&mut r, task(json!({ "dataType": "text", "fileName": "n.txt" })));
    record(
        &mut r,
        task(json!({ "dataType": "file", "fileName": "z.zip", "deletionUrl": "" })),
    );
    let rows = r.db();
    assert_eq!(
        rows.iter().map(|x| x.item.item_type.as_str()).collect::<Vec<_>>(),
        ["File", "Text"]
    );
    assert!(rows.iter().all(|x| x.item.deletion_url.is_empty()));
}

/// Covers: [FS-17-01]
#[test]
fn only_events_and_the_control_channel_may_record() {
    let mut r = rig();
    // The UI is refused, the control channel is let in.
    let denied = r.k.dispatch_as(Origin::Ui, "history.record", task(json!({})));
    assert!(matches!(denied, Err(CommandError::Forbidden(_))));
    assert!(
        r.k.dispatch_as(Origin::Control, "history.record", task(json!({})))
            .is_ok()
    );
    r.k.settle().unwrap();
    assert_eq!(r.db().len(), 1);
}

/// Covers: [FS-17-01]
#[test]
fn in_sandbox_mode_history_is_off() {
    let mut r = rig_with(|_| {}, true, false);
    // Recording quietly does nothing, every other command says it is disabled.
    assert_eq!(record(&mut r, task(json!({}))), json!({ "recorded": false }));
    assert!(r.db().is_empty());
    let out =
        r.k.dispatch_as(Origin::Ui, "history.query", json!({ "filter": {} }));
    assert!(matches!(out, Err(CommandError::Disabled(_))));
    let out =
        r.k.dispatch_as(Origin::Ui, "history.delete", json!({ "ids": [1] }));
    assert!(matches!(out, Err(CommandError::Disabled(_))));
}

/// Covers: [F-TASK-04]
#[test]
fn a_database_that_refuses_the_row_is_reported_and_nothing_is_counted() {
    let mut r = rig_with(|p| p.history = Arc::new(BrokenDb), false, false);
    // The command still succeeds (the capture is safe on disk); the failure is shown as a key.
    assert_eq!(record(&mut r, task(json!({}))), json!({ "recorded": true }));
    let s = r.state();
    assert_eq!(s.added, 0);
    assert_eq!(s.last_error.as_deref(), Some("error.storage"));
    assert!(r.k.view().get::<Seen>().unwrap().rows.is_empty());
}

/// Covers: [FS-17-02][F-HIST-04][F-HIST-06][F-HIST-02]
#[test]
fn favourites_and_tags_are_stored_and_searchable() {
    let mut r = rig();
    let id = r.row("a.png", "/s/a.png", "Image");
    r.ui("history.toggle_favorite", json!({ "ids": [id] })).unwrap();
    // The favourite filter finds it, through the query command and the slice.
    r.ui("history.query", json!({ "filter": { "filter_favorites": true } }))
        .unwrap();
    assert_eq!(r.state().rows.len(), 1);
    r.ui("history.toggle_favorite", json!({ "ids": [id] })).unwrap();
    r.ui("history.query", json!({ "filter": { "filter_favorites": true } }))
        .unwrap();
    assert!(r.state().rows.is_empty());
    // Tag it, find it by a wildcard over the tag value, clear it.
    r.ui("history.set_tag", json!({ "id": id, "tag": "holiday" }))
        .unwrap();
    r.ui(
        "history.query",
        json!({ "filter": { "filename": "holi*", "search_in_tags": true } }),
    )
    .unwrap();
    assert_eq!(r.state().rows.len(), 1);
    r.ui("history.set_tag", json!({ "id": id, "tag": null })).unwrap();
    assert!(!r.db().first().unwrap().item.tags.contains_key("Tag"));
}

/// Covers: [FS-17-08][F-HIST-04]
#[test]
fn the_favourites_filter_ignores_every_other_filter() {
    let mut r = rig();
    let a = r.row("a.png", "", "Image");
    r.row("b.txt", "", "Text");
    r.ui("history.toggle_favorite", json!({ "ids": [a] })).unwrap();
    // A type filter that excludes the favourite is overridden.
    r.ui("history.query", json!({ "filter": { "filter_favorites": true, "filter_type": true, "item_type": "Text", "filename": "zzz" } })).unwrap();
    assert_eq!(r.state().rows.iter().map(|x| x.id).collect::<Vec<_>>(), [a]);
}

/// Covers: [FS-17-02][F-HIST-04]
#[test]
fn the_maximum_count_applies_last_and_ids_are_newest_first() {
    let mut r = rig();
    // Three rows, newest has the highest id.
    for n in 1..=3 {
        r.row(&format!("f{n}.png"), "", "Image");
    }
    r.ui(
        "history.query",
        json!({ "filter": { "filename": "f?.png", "max_item_count": 2 } }),
    )
    .unwrap();
    let s = r.state();
    assert_eq!(
        s.rows
            .iter()
            .map(|x| x.item.file_name.as_str())
            .collect::<Vec<_>>(),
        ["f3.png", "f2.png"]
    );
    assert_eq!(s.row_count, 2);
}

/// Covers: [F-HIST-07][FS-17-03]
#[test]
fn deleting_items_keeps_files_and_deleting_with_files_removes_both() {
    let mut r = rig();
    r.file("/s/a.png", b"A");
    r.file("/s/b.png", b"B");
    let a = r.row("a.png", "/s/a.png", "Image");
    let b = r.row("b.png", "/s/b.png", "Image");
    // Row only.
    r.ui("history.delete", json!({ "ids": [a] })).unwrap();
    assert!(r.exists("/s/a.png"));
    assert_eq!(r.db().len(), 1);
    // Row and file; a file that is already gone does not stop the rest.
    let c = r.row("c.png", "/s/gone.png", "Image");
    r.ui("history.delete_with_files", json!({ "ids": [b, c] }))
        .unwrap();
    assert!(!r.exists("/s/b.png"));
    assert!(r.db().is_empty());
    assert_eq!(r.state().last_count, 2);
}

/// Covers: [F-HIST-07]
#[test]
fn deleting_with_the_deletion_url_requests_it_before_the_row_goes() {
    let mut r = rig();
    let id =
        r.p.history
            .add(&HistoryItem {
                file_name: "a.png".into(),
                deletion_url: "https://img.example/delete/1".into(),
                ..HistoryItem::default()
            })
            .unwrap();
    let plain = r.row("b.png", "", "Image");
    // Without the option no request is made.
    r.ui("history.delete", json!({ "ids": [plain] })).unwrap();
    assert!(r.http.urls.lock().unwrap().is_empty());
    r.ui(
        "history.delete_with_files",
        json!({ "ids": [id], "request_deletion_urls": true }),
    )
    .unwrap();
    assert_eq!(
        r.http.urls.lock().unwrap().as_slice(),
        ["GET https://img.example/delete/1"]
    );
    assert!(r.db().is_empty());
}

/// Covers: [F-HIST-07]
#[test]
fn only_web_deletion_urls_are_requested_and_a_failed_request_does_not_keep_the_row() {
    let mut r = rig_with(|_| {}, false, true);
    let bad =
        r.p.history
            .add(&HistoryItem {
                deletion_url: "file:///etc/passwd".into(),
                ..HistoryItem::default()
            })
            .unwrap();
    let down =
        r.p.history
            .add(&HistoryItem {
                deletion_url: "http://host/del".into(),
                ..HistoryItem::default()
            })
            .unwrap();
    r.ui(
        "history.delete_with_files",
        json!({ "ids": [bad, down], "request_deletion_urls": true }),
    )
    .unwrap();
    // The file: URL was never sent; the unreachable host was tried once; both rows are gone.
    assert_eq!(r.http.urls.lock().unwrap().as_slice(), ["GET http://host/del"]);
    assert!(r.db().is_empty());
}

/// Covers: [F-HIST-07]
#[test]
fn a_failing_database_delete_is_reported_and_the_files_stay_if_it_cannot_list_them() {
    let mut r = rig_with(|p| p.history = Arc::new(BrokenDb), false, false);
    r.file("/s/a.png", b"A");
    r.ui("history.delete_with_files", json!({ "ids": [1] })).unwrap();
    // No row could be read, so no file was touched; the failure is a key.
    assert!(r.exists("/s/a.png"));
    assert_eq!(r.state().last_error.as_deref(), Some("error.storage"));
}

/// Covers: [F-HIST-06]
#[test]
fn renaming_moves_the_file_beside_the_old_name_and_updates_the_row() {
    let mut r = rig();
    r.file("/s/a.png", b"A");
    r.file("/s/b.png", b"B");
    let a = r.row("a.png", "/s/a.png", "Image");
    let b = r.row("b.png", "/s/b.png", "Image");
    r.ui("history.rename_file", json!({ "id": a, "new_name": "c.png" }))
        .unwrap();
    assert!(!r.exists("/s/a.png") && r.exists("/s/c.png"));
    let row = r.p.history.by_ids(&[a]).unwrap().remove(0);
    assert_eq!(
        (row.item.file_name.as_str(), row.item.file_path.as_str()),
        ("c.png", "/s/c.png")
    );
    assert_eq!(r.state().last_count, 1);
    // A taken name changes nothing.
    r.ui("history.rename_file", json!({ "id": b, "new_name": "c.png" }))
        .unwrap();
    assert!(r.exists("/s/b.png"));
    assert_eq!(r.state().last_count, 0);
    // A missing file changes nothing.
    r.p.fs.delete(Path::new("/s/b.png")).unwrap();
    r.ui("history.rename_file", json!({ "id": b, "new_name": "z.png" }))
        .unwrap();
    assert!(!r.exists("/s/z.png"));
    assert_eq!(
        r.p.history.by_ids(&[b]).unwrap().first().unwrap().item.file_name,
        "b.png"
    );
}

/// Covers: [F-HIST-06]
#[test]
fn a_new_name_that_is_a_path_is_refused_before_anything_runs() {
    let mut r = rig();
    r.file("/s/a.png", b"A");
    let a = r.row("a.png", "/s/a.png", "Image");
    // Each of these would leave the folder or name nothing.
    for bad in ["../evil.png", "sub/x.png", "", ".."] {
        let out = r.k.dispatch_as(
            Origin::Ui,
            "history.rename_file",
            json!({ "id": a, "new_name": bad }),
        );
        assert!(matches!(out, Err(CommandError::InvalidParams(_))), "{bad:?}");
    }
    assert!(r.exists("/s/a.png"));
}

/// Covers: [F-HIST-06][F-HIST-08][FS-17-04]
#[test]
fn an_item_can_be_edited_and_statistics_are_reported() {
    let mut r = rig();
    let a = r.row("a.png", "/s/a.png", "Image");
    r.row("b.png", "/s/b.png", "Image");
    // Edit the host of the first row.
    r.ui("history.update", json!({ "id": a, "item": { "file_name": "a.png", "file_path": "/s/a.png", "date_time": "2024-01-01T00:00:00", "item_type": "Image", "host": "Imgur" } })).unwrap();
    assert_eq!(
        r.p.history.by_ids(&[a]).unwrap().first().unwrap().item.host,
        "Imgur"
    );
    r.ui("history.statistics", json!({})).unwrap();
    let text = r.state().statistics.unwrap();
    assert!(text.contains("Total: 2"), "{text}");
    assert!(text.contains("[1] Imgur"), "{text}");
}

/// Covers: [F-HIST-06]
#[test]
fn editing_a_row_that_is_gone_reports_a_failure_and_creates_nothing() {
    let mut r = rig();
    r.ui(
        "history.update",
        json!({ "id": 99, "item": { "file_name": "x" } }),
    )
    .unwrap();
    assert!(r.db().is_empty());
    assert_eq!(r.state().last_error.as_deref(), Some("error.storage"));
}

/// Covers: [F-HIST-09][FS-17-05]
#[test]
fn importing_a_folder_adds_new_files_once() {
    let mut r = rig();
    r.file("/s/a.png", b"A");
    r.row("a.png", "/s/a.png", "Image");
    r.file("/in/x.png", b"x");
    r.file("/in/deep/y.txt", b"y");
    r.ui(
        "history.import_folder",
        json!({ "folder": "/in", "only_images": false }),
    )
    .unwrap();
    assert_eq!(r.state().last_count, 2);
    // A second run skips the known paths.
    r.ui(
        "history.import_folder",
        json!({ "folder": "/in", "only_images": false }),
    )
    .unwrap();
    assert_eq!(r.state().last_count, 0);
    // A folder whose files are already in history adds nothing.
    r.ui(
        "history.import_folder",
        json!({ "folder": "/s", "only_images": true }),
    )
    .unwrap();
    assert_eq!(r.state().last_count, 0);
    let types: Vec<String> = r.db().into_iter().map(|x| x.item.item_type).collect();
    assert_eq!(types.len(), 3);
    assert!(types.contains(&"Text".to_owned()));
}

/// Covers: [F-HIST-09][FS-17-05]
#[test]
fn importing_again_with_skip_duplicates_off_adds_the_same_files_again() {
    let mut r = rig();
    r.file("/again/x.png", b"x");
    // First import adds it, the default skips it the second time, skipping off adds it again.
    r.ui(
        "history.import_folder",
        json!({ "folder": "/again", "only_images": false }),
    )
    .unwrap();
    assert_eq!(r.state().last_count, 1);
    r.ui(
        "history.import_folder",
        json!({ "folder": "/again", "only_images": false, "skip_duplicates": true }),
    )
    .unwrap();
    assert_eq!(r.state().last_count, 0);
    r.ui(
        "history.import_folder",
        json!({ "folder": "/again", "only_images": false, "skip_duplicates": false }),
    )
    .unwrap();
    assert_eq!(r.state().last_count, 1);
    assert_eq!(r.db().len(), 2);
}

/// Covers: [F-HIST-09][FS-17-05] Browse asks the folder picker with the `{}` the window sends and keeps the answer; a cancel changes nothing
#[test]
fn browse_folder_keeps_the_picked_folder_and_a_cancel_changes_nothing() {
    // Two scripted answers: a folder, then a cancel
    let dialogs = sx_platform::fake::ScriptedDialogs::new();
    dialogs.answer_folder(Some("/picked".into()));
    dialogs.answer_folder(None);
    let mut r = rig_with(|p| p.dialogs = Arc::new(dialogs.clone()), false, false);
    // 1. The picked folder is kept and counted
    r.ui("history.browse_folder", json!({})).unwrap();
    let s = r.state();
    assert_eq!((s.browsed_folder.as_deref(), s.browse_seq), (Some("/picked"), 1));
    // 2. A cancelled picker leaves both as they were
    r.ui("history.browse_folder", json!({})).unwrap();
    let s = r.state();
    assert_eq!((s.browsed_folder.as_deref(), s.browse_seq), (Some("/picked"), 1));
}

/// Covers: [F-HIST-09][FS-17-05] a failed import still reads as failed after the list refreshes, until the next success
#[test]
fn a_failed_import_stays_failed_when_the_list_refreshes() {
    let mut r = rig();
    // 1. A missing folder fails: the key and the flag are both set
    r.ui(
        "history.import_folder",
        json!({ "folder": "/nope", "only_images": false }),
    )
    .unwrap();
    assert!(r.state().last_failed);
    // 2. A refreshed list clears the key, as before, but not the flag the import status line reads
    r.ui("history.query", json!({ "filter": {} })).unwrap();
    let s = r.state();
    assert_eq!((s.last_error, s.last_failed), (None, true));
    // 3. The next mutation that works clears the flag
    r.file("/ok/a.png", b"1");
    r.ui(
        "history.import_folder",
        json!({ "folder": "/ok", "only_images": false }),
    )
    .unwrap();
    assert!(!r.state().last_failed);
}

/// Covers: [F-HIST-09][FS-17-05]
#[test]
fn import_edge_cases_an_empty_or_missing_folder_and_images_only() {
    let mut r = rig();
    // A missing folder is a reported failure, never a panic.
    r.ui(
        "history.import_folder",
        json!({ "folder": "/nope", "only_images": false }),
    )
    .unwrap();
    assert_eq!(r.state().last_error.as_deref(), Some("error.storage"));
    r.file("/mix/a.png", b"1");
    r.file("/mix/b.bin", b"2");
    r.ui(
        "history.import_folder",
        json!({ "folder": "/mix", "only_images": true }),
    )
    .unwrap();
    assert_eq!((r.state().last_count, r.state().last_error), (1, None));
    assert_eq!(r.db().first().unwrap().item.file_name, "a.png");
    // An empty folder name is refused up front.
    assert!(matches!(
        r.k.dispatch_as(
            Origin::Ui,
            "history.import_folder",
            json!({ "folder": "", "only_images": false })
        ),
        Err(CommandError::InvalidParams(_))
    ));
}

/// Covers: [FS-17-06][F-HIST-11]
#[test]
fn image_history_hides_missing_files_and_loads_in_batches() {
    let mut r = rig();
    // Five rows with existing picture files.
    for n in 1..=5 {
        r.file(&format!("/img/{n}.png"), b"p");
        r.row(&format!("{n}.png"), &format!("/img/{n}.png"), "Image");
    }
    // A row whose file is gone, one that is not an image, one without a file.
    r.row("gone.png", "/img/gone.png", "Image");
    r.row("doc.pdf", "/img/doc.pdf", "File");
    r.row("link", "", "URL");
    r.file("/img/doc.pdf", b"d");
    let query = |pages: usize| json!({ "filter": {}, "image": { "image_only": true, "hide_missing": true, "batch_size": 2, "pages": pages } });
    r.ui("history.query", query(1)).unwrap();
    let s = r.state();
    // Only existing pictures count; the first batch shows two of the five.
    assert_eq!((s.total, s.rows.len()), (5, 2));
    // Auto-load: the next batches reveal the rest and stop at the total.
    r.ui("history.query", query(2)).unwrap();
    assert_eq!(r.state().rows.len(), 4);
    r.ui("history.query", query(9)).unwrap();
    assert_eq!(r.state().rows.len(), 5);
    // Without the missing-file filter the vanished picture is listed too.
    r.ui(
        "history.query",
        json!({ "filter": {}, "image": { "image_only": true, "hide_missing": false } }),
    )
    .unwrap();
    assert_eq!(r.state().total, 6);
}

/// Covers: [FS-17-02]
#[test]
fn a_newer_query_wins_over_an_older_one() {
    let mut r = rig();
    // Three rows to page through.
    for n in 1..=3 {
        r.row(&format!("f{n}.png"), "", "Image");
    }
    // Both are requested before anything settles; only the second generation may land.
    r.k.dispatch_as(
        Origin::Ui,
        "history.query",
        json!({ "filter": { "max_item_count": 1 } }),
    )
    .unwrap();
    r.k.dispatch_as(
        Origin::Ui,
        "history.query",
        json!({ "filter": { "max_item_count": 3 } }),
    )
    .unwrap();
    r.k.settle().unwrap();
    let s = r.state();
    assert_eq!(s.query_generation, 2);
    assert_eq!(s.rows.len(), 3);
    assert!(!s.loading);
}

/// Covers: [FS-17-02]
#[test]
fn an_answer_of_an_older_generation_is_ignored() {
    let mut r = rig();
    r.row("a.png", "", "Image");
    r.ui("history.query", json!({ "filter": {} })).unwrap();
    assert_eq!(r.state().rows.len(), 1);
    // A late answer and a late failure of generation 0 change nothing.
    r.k.dispatch_as(
        Origin::Job,
        "history.queried",
        json!({ "generation": 0, "rows": [], "total": 0 }),
    )
    .unwrap();
    r.k.dispatch_as(Origin::Job, "history.query_failed", json!({ "generation": 0 }))
        .unwrap();
    let s = r.state();
    assert_eq!((s.rows.len(), s.last_error), (1, None));
    // Only jobs may send them.
    let denied = r.k.dispatch_as(
        Origin::Ui,
        "history.queried",
        json!({ "generation": 1, "rows": [], "total": 0 }),
    );
    assert!(matches!(denied, Err(CommandError::Forbidden(_))));
}

/// Covers: [FS-17-02]
#[test]
fn a_failing_query_clears_loading_and_reports() {
    let mut r = rig_with(|p| p.history = Arc::new(BrokenDb), false, false);
    // The query fails inside the job; the state must not stay loading.
    r.ui("history.query", json!({ "filter": {} })).unwrap();
    let s = r.state();
    assert!(!s.loading);
    assert_eq!(s.last_error.as_deref(), Some("error.storage"));
}

/// Covers: [F-SET-18][F-HIST-12]
#[test]
fn legacy_json_is_imported_into_a_new_database_and_set_aside() {
    let mut r = rig();
    let json_text = r#"[{"FileName":"old.png","FilePath":"C:\\old.png","DateTime":"2020-01-01T00:00:00.0000000Z","Type":"Image","URL":"https://h/old.png","Tags":{}}]"#;
    r.file("/p/History.json", json_text.as_bytes());
    let args = json!({ "folder": "/p", "backup_folder": "/p/Backup", "database_existed": false });
    r.ui("history.import_legacy", args.clone()).unwrap();
    assert_eq!(
        r.db()
            .iter()
            .map(|x| x.item.file_name.as_str())
            .collect::<Vec<_>>(),
        ["old.png"]
    );
    assert!(!r.exists("/p/History.json") && r.exists("/p/Backup/History.json"));
    assert_eq!(r.state().last_count, 1);
    // The next start finds nothing to do.
    r.ui("history.import_legacy", args).unwrap();
    assert_eq!(r.state().last_count, 0);
    assert_eq!(r.db().len(), 1);
}

/// Covers: [F-SET-18][F-HIST-12]
#[test]
fn legacy_files_of_an_existing_database_are_only_set_aside_and_a_broken_one_stays() {
    let mut r = rig();
    let good = r#"[{"FileName":"old.png","DateTime":"2020-01-01T00:00:00Z","Type":"Image"}]"#;
    r.file("/p/History.json", good.as_bytes());
    // Existing database: nothing imported, the file moves.
    r.ui(
        "history.import_legacy",
        json!({ "folder": "/p", "backup_folder": "/p/Backup", "database_existed": true }),
    )
    .unwrap();
    assert!(r.db().is_empty());
    assert!(r.exists("/p/Backup/History.json"));
    // A broken file stays where it is.
    r.file("/p/History.json", b"{ not json");
    r.ui(
        "history.import_legacy",
        json!({ "folder": "/p", "backup_folder": "/p/Backup", "database_existed": false }),
    )
    .unwrap();
    assert!(r.exists("/p/History.json"));
    assert!(r.db().is_empty());
    // With no JSON, History.xml is read.
    r.p.fs.delete(Path::new("/p/History.json")).unwrap();
    let xml = r#"<?xml version="1.0" encoding="utf-8"?><ArrayOfHistoryItem><HistoryItem><Filename>x.png</Filename><Filepath>C:\x.png</Filepath><DateTimeUtc>2020-01-01T00:00:00Z</DateTimeUtc><Type>Image</Type><Host></Host><URL>https://h/x.png</URL></HistoryItem></ArrayOfHistoryItem>"#;
    r.file("/p/History.xml", xml.as_bytes());
    r.ui(
        "history.import_legacy",
        json!({ "folder": "/p", "backup_folder": "/p/Backup", "database_existed": false }),
    )
    .unwrap();
    assert_eq!(
        r.db()
            .iter()
            .map(|x| x.item.file_name.as_str())
            .collect::<Vec<_>>(),
        ["x.png"]
    );
    assert!(r.exists("/p/Backup/History.xml"));
}

/// Covers: [F-HIST-03]
#[test]
fn thumbnail_sources_are_checked_by_key_and_missing_files_are_marked() {
    let mut r = rig();
    r.file("/t/a.png", b"12345");
    // One existing file and one that is not there.
    r.ui("history.thumbnail", json!({ "path": "/t/a.png" })).unwrap();
    r.ui("history.thumbnail", json!({ "path": "/t/none.png" }))
        .unwrap();
    let s = r.state();
    assert_eq!(
        s.thumbnails.get("/t/a.png"),
        Some(&sx_feature_history::state::ThumbStatus::Ready(5))
    );
    assert_eq!(
        s.thumbnails.get("/t/none.png"),
        Some(&sx_feature_history::state::ThumbStatus::Missing)
    );
}

/// Covers: [F-HIST-01]
#[test]
fn state_inspect_shows_counters_and_never_user_content() {
    let mut r = rig();
    record(
        &mut r,
        task(json!({ "fileName": "secret-report.png", "url": "https://private.example/token" })),
    );
    r.ui("history.query", json!({ "filter": {} })).unwrap();
    r.ui("history.statistics", json!({})).unwrap();
    // The row is in the slice for the UI, yet the inspect view has only counters.
    assert_eq!(r.state().rows.len(), 1);
    let text = r.k.view().inspect().to_string();
    assert!(text.contains("rowCount"), "{text}");
    // None of the row's content may show up.
    for secret in ["secret-report", "private.example", "Chrome", "example.com"] {
        assert!(!text.contains(secret), "{secret} leaked: {text}");
    }
}

/// Covers: [F-HIST-06]
#[test]
fn commands_with_no_ids_or_too_many_ids_are_refused() {
    let mut r = rig();
    // Every id command refuses an empty list.
    for id in ["history.toggle_favorite", "history.delete_with_files"] {
        let out = r.k.dispatch_as(Origin::Ui, id, json!({ "ids": [] }));
        assert!(matches!(out, Err(CommandError::InvalidParams(_))), "{id}");
    }
    let many: Vec<i64> = (0..100_001).collect();
    let out =
        r.k.dispatch_as(Origin::Ui, "history.delete", json!({ "ids": many }));
    assert!(matches!(out, Err(CommandError::InvalidParams(_))));
}

/// Covers: [F-HIST-01] each open or close request moves the window wish and counts once
#[test]
fn open_window_sets_the_wish_and_counts_requests() {
    // Each request moves only its own window wish and its own counter
    let mut r = rig();
    r.ui("history.open_window", json!({ "image": false, "open": true }))
        .unwrap();
    let s = r.state();
    assert!(s.history_open && !s.image_open);
    assert_eq!((s.history_seq, s.image_seq), (1, 0));
    r.ui("history.open_window", json!({ "image": true, "open": true }))
        .unwrap();
    r.ui("history.open_window", json!({ "image": false, "open": false }))
        .unwrap();
    let s = r.state();
    assert!(!s.history_open && s.image_open);
    assert_eq!((s.history_seq, s.image_seq), (2, 1));
}

/// Covers: [F-HIST-05] launch opens a URL, a file or a folder through the launcher and refuses an unknown kind
#[test]
fn launch_opens_urls_files_and_folders() {
    let launcher = sx_platform::fake::RecordingLauncher::new();
    let mut r = rig_with(|p| p.launcher = Arc::new(launcher.clone()), false, false);
    r.ui(
        "history.launch",
        json!({ "kind": "url", "target": "https://x.example/a" }),
    )
    .unwrap();
    r.ui(
        "history.launch",
        json!({ "kind": "path", "target": "/pics/a.png" }),
    )
    .unwrap();
    r.ui(
        "history.launch",
        json!({ "kind": "reveal", "target": "/pics/a.png" }),
    )
    .unwrap();
    assert_eq!(launcher.calls().len(), 3);
    // An unknown kind or an empty target changes nothing
    assert!(
        r.ui("history.launch", json!({ "kind": "run", "target": "x" }))
            .is_err()
    );
    assert!(
        r.ui("history.launch", json!({ "kind": "url", "target": "" }))
            .is_err()
    );
    assert_eq!(launcher.calls().len(), 3);
}

/// Covers: [F-HIST-01] the OpenHistory and OpenImageHistory shell jobs open their windows
#[test]
fn the_history_shell_jobs_open_the_windows() {
    use sx_feature_jobs::{HandlerTable, Jobs};
    let p = fake_platform();
    let table = HandlerTable::new();
    let mut k = TestKernel::with(
        KernelBuilder::new()
            .add(Jobs::new(&p, table.clone()))
            .add(History::new(&p)),
    )
    .platform(p)
    .start()
    .unwrap();
    // Two history jobs and one that is not theirs
    for job in ["OpenHistory", "OpenImageHistory", "ExitShareX"] {
        k.dispatch_as(Origin::Ui, "jobs.shell", json!({ "job": job }))
            .unwrap();
        k.settle().unwrap();
    }
    let s = k.view().get::<HistoryState>().unwrap().clone();
    assert!(s.history_open && s.image_open);
    assert_eq!((s.history_seq, s.image_seq), (1, 1));
}
