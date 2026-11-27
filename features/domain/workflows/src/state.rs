//! Slices of the workflows feature. Descriptions and task settings are user content, so the list is skipped when the
//! state is inspected (convention §13); the inspect view shows counters only.

use serde::Serialize;
use sx_config::platform::Platform;
use sx_sharex_json::Value;

/// The workflow list and what resolves it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowsState {
    /// Counts every change so a window or the settings feature knows when to refresh or save.
    pub revision: u64,
    /// Number of workflows.
    pub count: usize,
    /// The menu hides workflows that still use every default (`WorkflowsOnlyShowEdited`).
    pub only_edited: bool,
    /// The `HotkeySettings` objects of the `HotkeysConfig`, in order.
    #[serde(skip)]
    pub workflows: Vec<Value>,
    /// The application's default `TaskSettings`, which a workflow's `UseDefault*` flags fall back to.
    #[serde(skip)]
    pub defaults: Value,
    /// Whose default list `workflows.reset_defaults` builds.
    #[serde(skip)]
    pub platform: Platform,
}

impl WorkflowsState {
    /// An empty list for `platform`; the defaults are the schema's default `TaskSettings`.
    pub fn new(platform: Platform) -> Self {
        Self {
            revision: 0,
            count: 0,
            only_edited: false,
            workflows: Vec::new(),
            defaults: sx_config::task::create_task_settings().unwrap_or(Value::Null),
            platform,
        }
    }
}

/// Which task settings the task window shows: a workflow's own, or the application defaults when `index` is `None`.
#[derive(Clone, Debug, Default, Serialize)]
pub struct TaskTarget {
    /// The workflow being edited.
    pub index: Option<usize>,
}
