//! Keeps the recent-tasks list and the application settings document in step (flow 16 §4): the three `RecentTasks*`
//! settings configure the list, the stored list is loaded at start-up when `RecentTasksSave` is on, and a changed list is
//! written to `RecentTasks` (and dropped from it when saving is off).
//!
//! Original: `RecentTasksManager` and the `RecentTasks` member of `ApplicationConfig`. Ported from: `$TS`
//! `services/recent-tasks-service.ts` and its wiring in `apps/desktop/src/main/index.ts`.

use serde_json::{Value, json};
use sx_contracts::origin::Origin;
use sx_feature_recent::{RecentState, RecentTask};
use sx_feature_settings::SettingsDocs;
use sx_kernel::{Dispatcher, Request};

/// `RecentTasksMaxCount` of a fresh install.
const DEFAULT_MAX_COUNT: u64 = 10;

/// The members of a task in the document, in the casing of the schema (`RecentTask` class).
const MEMBERS: [&str; 6] = [
    "FilePath",
    "URL",
    "ThumbnailURL",
    "DeletionURL",
    "ShortenedURL",
    "Time",
];

/// The document form of one task: only the members it has.
fn to_document(task: &RecentTask) -> Value {
    let values = [
        task.file_path.as_deref(),
        task.url.as_deref(),
        task.thumbnail_url.as_deref(),
        task.deletion_url.as_deref(),
        task.shortened_url.as_deref(),
        Some(task.time.as_str()),
    ];
    let mut object = serde_json::Map::new();
    // A member the task does not have stays out of the document (the schema has no nulls here)
    for (key, value) in MEMBERS.iter().zip(values) {
        // Present members are copied as they are
        if let Some(value) = value {
            object.insert((*key).to_owned(), json!(value));
        }
    }
    Value::Object(object)
}

/// The task of one document entry; a member that is missing or not text is left empty.
fn from_document(entry: &Value) -> RecentTask {
    let text = |key: &str| entry.get(key).and_then(Value::as_str).map(str::to_owned);
    RecentTask {
        file_path: text("FilePath"),
        url: text("URL"),
        thumbnail_url: text("ThumbnailURL"),
        deletion_url: text("DeletionURL"),
        shortened_url: text("ShortenedURL"),
        time: text("Time").unwrap_or_default(),
    }
}

/// The stored list of the document, oldest first; none when the member is missing or not a list.
fn stored(application: &Value) -> Vec<RecentTask> {
    application
        .get("RecentTasks")
        .and_then(Value::as_array)
        .map(|entries| entries.iter().map(from_document).collect())
        .unwrap_or_default()
}

/// The frame hook: configures the list from the settings, loads the stored list once, and keeps `RecentTasks` equal to
/// what the settings want stored.
pub fn frame_hook() -> crate::app::FrameHook {
    // The values the list was last configured with; none until the document has loaded
    let mut configured: Option<(u64, bool, bool)> = None;
    // The revision of the list that `recent.persist` last published; none before the first publish
    let mut published: Option<u64> = None;
    Box::new(move |dispatcher| {
        let view = dispatcher.view();
        // The documents are absent until the catalog loads, and empty until the first read
        let Some(application) = view
            .get::<SettingsDocs>()
            .and_then(|docs| sx_sharex_json::from_value::<Value>(&docs.application).ok())
            .filter(Value::is_object)
        else {
            // Try again on the next frame
            return;
        };
        let max_count = application
            .get("RecentTasksMaxCount")
            .and_then(Value::as_u64)
            .unwrap_or(DEFAULT_MAX_COUNT);
        let flag = |key: &str| application.get(key).and_then(Value::as_bool).unwrap_or(false);
        let (most_recent_first, save) = (
            flag("RecentTasksTrayMenuMostRecentFirst"),
            flag("RecentTasksSave"),
        );
        let now = (max_count, most_recent_first, save);
        // 1. A change of the three settings (and the first document) configures the list
        if configured != Some(now) {
            let first = configured.is_none();
            configured = Some(now);
            run(
                dispatcher,
                "recent.configure",
                json!({ "maxCount": max_count, "mostRecentFirst": most_recent_first, "save": save }),
            );
            // 2. At start-up the stored list comes back, when saving is on (the list is empty until then)
            if first && save {
                let list: Vec<Value> = stored(&application).iter().map(|task| json!(task)).collect();
                run(dispatcher, "recent.load", json!({ "stored": list }));
            }
        }
        // 3. A changed list is published by `recent.persist`: the list when saving is on, nothing when it is off
        let revision = dispatcher.view().get::<RecentState>().map(|state| state.revision);
        // The revision moves on every change of the list; the same revision was published already
        if published != revision {
            run(dispatcher, "recent.persist", Value::Null);
            // The command raised the revision itself, and that raise is not a change of the list
            published = dispatcher.view().get::<RecentState>().map(|state| state.revision);
        }
        let want: Vec<Value> = dispatcher
            .view()
            .get::<RecentState>()
            .and_then(|state| state.persisted.clone())
            .unwrap_or_default()
            .iter()
            .map(to_document)
            .collect();
        let have = application
            .get("RecentTasks")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        // Equal documents need no write (a missing member and an empty list are the same)
        if want != have {
            run(
                dispatcher,
                "settings.set",
                json!({ "section": "application", "path": "RecentTasks", "value": want }),
            );
        }
    })
}

/// Runs one command for the hook; a refusal is logged by the dispatcher and the next frame tries again.
fn run(dispatcher: &mut Dispatcher, id: &str, params: Value) {
    let _ = dispatcher.dispatch(Request::new(id, Origin::Ui).params(params));
}
