//! The recent-tasks commands on the kernel's test harness with the fake platform.
//! Ported from: `$TS history-notification-clipboard.test.ts` (RecentTasksService [FS-16-07]).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_recent::{Recent, RecentState, clamp_recent_count};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::clipboard::Clipboard;
use sx_platform::fake::{LaunchCall, RecordingClipboard, RecordingLauncher};

/// A started kernel and the recorders behind its platform.
struct Rig {
    k: TestKernel,
    launcher: RecordingLauncher,
    clipboard: Arc<RecordingClipboard>,
}

/// A kernel with the feature installed.
fn rig() -> Rig {
    // Recorders the assertions read back.
    let launcher = RecordingLauncher::new();
    let clipboard = Arc::new(RecordingClipboard::new());
    let mut p = fake_platform();
    p.launcher = Arc::new(launcher.clone());
    p.clipboard = clipboard.clone();
    let k = TestKernel::with(KernelBuilder::new().add(Recent::new(&p)))
        .platform(p)
        .start()
        .unwrap();
    Rig {
        k,
        launcher,
        clipboard,
    }
}

impl Rig {
    /// Dispatches as the UI and returns the output.
    fn ui(&mut self, id: &str, params: Value) -> Value {
        self.k.dispatch_as(Origin::Ui, id, params).unwrap().output
    }

    /// The state.
    fn state(&self) -> RecentState {
        self.k.view().get::<RecentState>().unwrap().clone()
    }

    /// The URLs of the list, oldest first.
    fn urls(&self) -> Vec<String> {
        self.state()
            .tasks
            .iter()
            .map(|t| t.url.clone().unwrap_or_default())
            .collect()
    }

    /// Adds a task with a URL.
    fn add_url(&mut self, n: u32) {
        self.ui(
            "recent.add",
            json!({ "url": format!("https://x/{n}"), "time": format!("t{n}") }),
        );
    }
}

/// Covers: [FS-16-07]
#[test]
fn caps_the_queue_at_the_max_count_and_clamps_it() {
    let mut r = rig();
    r.ui("recent.configure", json!({ "maxCount": 3 }));
    // Five adds into a queue of three.
    for n in 1..=5 {
        r.add_url(n);
    }
    assert_eq!(r.urls(), ["https://x/3", "https://x/4", "https://x/5"]);
    assert_eq!(
        [
            clamp_recent_count(0),
            clamp_recent_count(500),
            clamp_recent_count(7)
        ],
        [1, 100, 7]
    );
    // The stored setting is clamped too.
    r.ui("recent.configure", json!({ "maxCount": 0 }));
    assert_eq!((r.state().max_count, r.state().count), (1, 1));
}

/// Covers: [F-APP-14]
#[test]
fn a_lowered_max_count_trims_the_oldest_at_once() {
    // Five entries first.
    let mut r = rig();
    r.ui("recent.configure", json!({ "maxCount": 5 }));
    // One add per entry.
    for n in 1..=5 {
        r.add_url(n);
    }
    r.ui("recent.configure", json!({ "maxCount": 2 }));
    assert_eq!(r.urls(), ["https://x/4", "https://x/5"]);
}

/// Covers: [FS-16-07]
#[test]
fn ignores_tasks_without_a_result_and_orders_the_tray_menu() {
    let mut r = rig();
    r.ui("recent.configure", json!({ "maxCount": 5 }));
    assert_eq!(r.ui("recent.add", json!({ "time": "t0" }))["recorded"], false);
    // Nullish order: an empty first value hides the later ones, as in the source.
    assert_eq!(
        r.ui(
            "recent.add",
            json!({ "shortenedURL": "", "url": "https://x", "time": "t" })
        )["recorded"],
        false
    );
    assert_eq!(r.state().count, 0);
    r.add_url(1);
    r.add_url(2);
    let tray: Vec<_> = r
        .state()
        .tray_items()
        .into_iter()
        .map(|t| t.url.unwrap())
        .collect();
    assert_eq!(tray, ["https://x/1", "https://x/2"]);
    r.ui(
        "recent.configure",
        json!({ "maxCount": 5, "mostRecentFirst": true }),
    );
    let tray: Vec<_> = r
        .state()
        .tray_items()
        .into_iter()
        .map(|t| t.url.unwrap())
        .collect();
    assert_eq!(tray, ["https://x/2", "https://x/1"]);
}

/// Covers: [FS-16-07]
#[test]
fn persists_only_with_save_and_restores_on_load() {
    let mut r = rig();
    r.add_url(1);
    r.ui("recent.persist", json!(null));
    // Saving off: nothing is stored.
    assert!(r.state().persisted.is_none());
    r.ui("recent.configure", json!({ "maxCount": 10, "save": true }));
    r.ui("recent.persist", json!(null));
    let stored = r.state().persisted.unwrap();
    assert_eq!(stored.len(), 1);
    // A fresh kernel restores it only when saving is on.
    let mut again = rig();
    again.ui("recent.load", json!({ "stored": stored }));
    assert_eq!(again.state().count, 0);
    again.ui("recent.configure", json!({ "maxCount": 10, "save": true }));
    again.ui("recent.load", json!({ "stored": stored }));
    assert_eq!(again.state().count, 1);
    // The current maximum is enforced on load.
    again.ui("recent.configure", json!({ "maxCount": 1, "save": true }));
    again.ui(
        "recent.load",
        json!({ "stored": [{"url": "a", "time": "t"}, {"url": "b", "time": "t"}] }),
    );
    assert_eq!(again.urls(), ["b"]);
    again.ui("recent.clear", json!(null));
    assert_eq!(again.state().count, 0);
}

/// Covers: [FS-16-07]
#[test]
fn open_uses_the_short_url_then_the_url_then_the_file() {
    // Room for three entries.
    let mut r = rig();
    r.ui("recent.configure", json!({ "maxCount": 10 }));
    r.ui(
        "recent.add",
        json!({ "shortenedURL": "https://s/1", "url": "https://x/1", "time": "t" }),
    );
    r.ui("recent.add", json!({ "url": "https://x/2", "time": "t" }));
    r.ui("recent.add", json!({ "filePath": "/a/b.png", "time": "t" }));
    // Every entry opens once.
    for i in 0..3 {
        r.ui("recent.open", json!({ "index": i }));
    }
    r.k.settle().unwrap();
    let calls = r.launcher.calls();
    assert_eq!(calls[0], LaunchCall::Url("https://s/1".into()));
    assert_eq!(calls[1], LaunchCall::Url("https://x/2".into()));
    assert_eq!(calls[2], LaunchCall::Path(PathBuf::from("/a/b.png")));
    // Copy goes to the clipboard.
    r.ui("recent.copy", json!({ "index": 0 }));
    r.k.settle().unwrap();
    assert_eq!(r.clipboard.read_text().unwrap(), Some("https://s/1".to_owned()));
}

/// Covers: [FS-16-07]
#[test]
fn a_stale_index_is_refused_and_launches_nothing() {
    // One entry only.
    let mut r = rig();
    r.add_url(1);
    // Both index commands refuse index 5.
    for id in ["recent.open", "recent.copy"] {
        assert!(r.k.dispatch_as(Origin::Ui, id, json!({ "index": 5 })).is_err());
    }
    r.k.settle().unwrap();
    assert!(r.launcher.calls().is_empty());
}

/// Covers: [S-SHELL-04][FS-16-07] the tray names a recent item by its file name, a link by the link (`$TS recentLabel`)
#[test]
fn a_recent_item_is_labelled_by_its_file_name_or_by_its_link() {
    use sx_feature_recent::RecentTask;
    let task = |file: Option<&str>, url: Option<&str>, short: Option<&str>| RecentTask {
        file_path: file.map(str::to_owned),
        url: url.map(str::to_owned),
        shortened_url: short.map(str::to_owned),
        ..RecentTask::default()
    };
    // A file alone shows its name, with either kind of separator
    assert_eq!(task(Some("/s/a.png"), None, None).label(), "a.png");
    assert_eq!(task(Some("C:\\s\\b.png"), None, None).label(), "b.png");
    // A link shows whole, the shortened one first, even when a file exists
    assert_eq!(
        task(Some("/s/a.png"), Some("https://x/a"), None).label(),
        "https://x/a"
    );
    assert_eq!(
        task(Some("/s/a.png"), Some("https://x/a"), Some("https://s/1")).label(),
        "https://s/1"
    );
    // Nothing to show is the empty text
    assert_eq!(task(None, None, None).label(), "");
}
