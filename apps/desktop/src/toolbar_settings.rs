//! The actions toolbar, quick task and print settings, kept in the application settings document (R9-07).
//!
//! Original: `Program.Settings.{ActionsToolbarList, ActionsToolbarRunAtStartup, ActionsToolbarPosition,
//! ActionsToolbarLockPosition, ActionsToolbarStayTopMost, QuickTaskPresets, PrintSettings, DontShowPrintSettingsDialog}`.
//! The windows read a cached copy (their services are synchronous); a frame hook reads the settings document into it and
//! sends every edit back as `settings.set`, so the settings feature debounces and saves it like any other edit.

use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_contracts::flags::{AFTER_CAPTURE_NAMES, AFTER_UPLOAD_NAMES, AfterCaptureTasks, AfterUploadTasks};
use sx_contracts::origin::Origin;
use sx_feature_actions_toolbar::controller::ToolbarState;
use sx_feature_print::service::PrintOptions;
use sx_menu_model::{QuickTask, build_quick_task};
use sx_sharex_json::Value;

/// The job names of a fresh install (the original's default list).
const DEFAULT_LIST: [&str; 6] = [
    "RectangleRegion",
    "PrintScreen",
    "ScreenRecorder",
    "None",
    "FileUpload",
    "ClipboardUploadWithContentViewer",
];

/// A stored preset as a quick task.
pub(crate) fn task_of(preset: &Value) -> QuickTask {
    let tasks = sx_config::workflows::quick_tasks::quick_task_tasks(preset);
    let name = preset
        .as_object()
        .and_then(|object| object.get("Name"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    // A flag name is its position in the bit order
    let capture = tasks
        .after_capture
        .iter()
        .fold(AfterCaptureTasks::empty(), |all, n| {
            all | AFTER_CAPTURE_NAMES
                .iter()
                .position(|known| known == n)
                .map_or(AfterCaptureTasks::empty(), |bit| {
                    AfterCaptureTasks::from_bits_truncate(1 << bit)
                })
        });
    let upload = tasks
        .after_upload
        .iter()
        .fold(AfterUploadTasks::empty(), |all, n| {
            all | AFTER_UPLOAD_NAMES
                .iter()
                .position(|known| known == n)
                .map_or(AfterUploadTasks::empty(), |bit| {
                    AfterUploadTasks::from_bits_truncate(1 << bit)
                })
        });
    build_quick_task(name, capture, upload)
}

/// The nine default quick tasks of the original, read from the generated defaults.
pub(crate) fn default_tasks() -> Vec<QuickTask> {
    // A default document that cannot be read leaves an empty list
    let presets = sx_config::workflows::quick_tasks::default_quick_task_presets().unwrap_or_default();
    presets.iter().map(task_of).collect()
}

/// The flag names of the set bits, joined the way the settings file stores a flags enum.
fn flag_text(bits: u32, names: &[&str]) -> String {
    let set: Vec<&str> = names
        .iter()
        .enumerate()
        .filter(|(bit, _)| bits & (1 << bit) != 0)
        .map(|(_, name)| *name)
        .collect();
    // No flag at all is the enum's `None`
    if set.is_empty() {
        return "None".to_owned();
    }
    set.join(", ")
}

/// A quick task as the `QuickTaskInfo` object the settings file holds.
fn preset_json(task: &QuickTask) -> Json {
    json!({
        "Name": task.name.clone().unwrap_or_default(),
        "AfterCaptureTasks": flag_text(task.after_capture.bits(), &AFTER_CAPTURE_NAMES),
        "AfterUploadTasks": flag_text(task.after_upload.bits(), &AFTER_UPLOAD_NAMES),
    })
}

/// What the windows read, and the edits not yet sent to the settings.
struct Inner {
    state: ToolbarState,
    position: Option<(f64, f64)>,
    quick: Vec<QuickTask>,
    print: PrintOptions,
    dont_show_print_dialog: bool,
    writes: Vec<(String, Json)>,
}

/// The toolbar, quick task and print settings; clones share one copy.
#[derive(Clone)]
pub struct ToolbarSettings(Arc<Mutex<Inner>>);

impl Default for ToolbarSettings {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Inner {
            state: ToolbarState {
                list: DEFAULT_LIST.map(str::to_owned).to_vec(),
                ..ToolbarState::default()
            },
            position: None,
            quick: default_tasks(),
            print: PrintOptions::default(),
            dont_show_print_dialog: false,
            writes: Vec::new(),
        })))
    }
}

impl ToolbarSettings {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The strip's flags and list.
    pub fn state(&self) -> ToolbarState {
        self.lock().state.clone()
    }

    /// Changes the strip's state and saves the three flags and the list.
    pub fn set_state(&self, state: ToolbarState) {
        let mut inner = self.lock();
        // One queued write per setting: the list first, then the three flags
        inner
            .writes
            .push(("ActionsToolbarList".into(), json!(state.list)));
        inner
            .writes
            .push(("ActionsToolbarLockPosition".into(), json!(state.lock_position)));
        inner
            .writes
            .push(("ActionsToolbarStayTopMost".into(), json!(state.stay_top_most)));
        inner
            .writes
            .push(("ActionsToolbarRunAtStartup".into(), json!(state.run_at_startup)));
        inner.state = state;
    }

    /// The saved strip position.
    pub fn position(&self) -> Option<(f64, f64)> {
        self.lock().position
    }

    /// Saves a dragged position (the original stores a whole-pixel `Point`).
    pub fn set_position(&self, x: f64, y: f64) {
        let mut inner = self.lock();
        inner.writes.push((
            "ActionsToolbarPosition".into(),
            json!({ "X": x.round() as i64, "Y": y.round() as i64 }),
        ));
        inner.position = Some((x, y));
    }

    /// The saved quick tasks.
    pub fn quick(&self) -> Vec<QuickTask> {
        self.lock().quick.clone()
    }

    /// Saves the quick tasks.
    pub fn set_quick(&self, list: Vec<QuickTask>) {
        let mut inner = self.lock();
        inner.writes.push((
            "QuickTaskPresets".into(),
            Json::Array(list.iter().map(preset_json).collect()),
        ));
        inner.quick = list;
    }

    /// The saved print options.
    pub fn print(&self) -> PrintOptions {
        self.lock().print.clone()
    }

    /// Saves the print options.
    pub fn set_print(&self, options: PrintOptions) {
        let mut inner = self.lock();
        let writes = [
            ("PrintSettings.Margin", json!(options.margin.round() as i64)),
            ("PrintSettings.AutoRotateImage", json!(options.auto_rotate_image)),
            ("PrintSettings.AutoScaleImage", json!(options.auto_scale_image)),
            (
                "PrintSettings.AllowEnlargeImage",
                json!(options.allow_enlarge_image),
            ),
            ("PrintSettings.CenterImage", json!(options.center_image)),
            ("PrintSettings.ShowPrintDialog", json!(options.show_print_dialog)),
            (
                "PrintSettings.DefaultPrinterOverride",
                json!(options.default_printer_override),
            ),
        ];
        inner
            .writes
            .extend(writes.into_iter().map(|(path, value)| (path.to_owned(), value)));
        inner.print = options;
    }

    /// Whether the print options window is skipped.
    pub fn dont_show_print_dialog(&self) -> bool {
        self.lock().dont_show_print_dialog
    }

    /// Takes the edits waiting to be sent.
    fn take_writes(&self) -> Vec<(String, Json)> {
        std::mem::take(&mut self.lock().writes)
    }

    /// Reads the settings document into the copy; a missing member keeps what the copy has.
    pub fn load(&self, root: &Value) {
        let mut inner = self.lock();
        // A document that is not an object has no settings to read
        let Some(object) = root.as_object() else {
            return;
        };
        // The job list is names; anything else in it is dropped
        if let Some(list) = object.get("ActionsToolbarList").and_then(Value::as_array) {
            inner.state.list = list.iter().filter_map(Value::as_str).map(str::to_owned).collect();
        }
        // The three flags are plain booleans
        if let Some(on) = object.get("ActionsToolbarLockPosition").and_then(Value::as_bool) {
            inner.state.lock_position = on;
        }
        // Stay on top: absent or non-boolean keeps the copy's value
        if let Some(on) = object.get("ActionsToolbarStayTopMost").and_then(Value::as_bool) {
            inner.state.stay_top_most = on;
        }
        // Run at startup: absent or non-boolean keeps the copy's value
        if let Some(on) = object.get("ActionsToolbarRunAtStartup").and_then(Value::as_bool) {
            inner.state.run_at_startup = on;
        }
        // The position is a `{X, Y}` point; an absent or odd one means "never moved"
        let point = object.get("ActionsToolbarPosition").and_then(Value::as_object);
        inner.position = point.and_then(|p| Some((p.get("X")?.as_f64()?, p.get("Y")?.as_f64()?)));
        // The quick tasks are the stored presets, separators included
        if let Some(presets) = object.get("QuickTaskPresets").and_then(Value::as_array) {
            inner.quick = presets.iter().map(task_of).collect();
        }
        // The print options sit in their own object
        if let Some(print) = object.get("PrintSettings").and_then(Value::as_object) {
            let defaults = PrintOptions::default();
            let flag = |key: &str, default: bool| print.get(key).and_then(Value::as_bool).unwrap_or(default);
            inner.print = PrintOptions {
                margin: print
                    .get("Margin")
                    .and_then(Value::as_f64)
                    .unwrap_or(defaults.margin),
                auto_rotate_image: flag("AutoRotateImage", defaults.auto_rotate_image),
                auto_scale_image: flag("AutoScaleImage", defaults.auto_scale_image),
                allow_enlarge_image: flag("AllowEnlargeImage", defaults.allow_enlarge_image),
                center_image: flag("CenterImage", defaults.center_image),
                show_print_dialog: flag("ShowPrintDialog", defaults.show_print_dialog),
                default_printer_override: print
                    .get("DefaultPrinterOverride")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            };
        }
        // The skip flag is a plain application setting
        if let Some(on) = object.get("DontShowPrintSettingsDialog").and_then(Value::as_bool) {
            inner.dont_show_print_dialog = on;
        }
    }

    /// The frame hook: sends the waiting edits as `settings.set`, then reads the document back into the copy.
    pub fn frame_hook(&self) -> crate::app::FrameHook {
        let kept = self.clone();
        Box::new(move |dispatcher| {
            let view = dispatcher.view();
            // Before the first load the document is still empty: there is nothing to write to or read from
            if !view
                .get::<sx_feature_settings::SettingsDocs>()
                .is_some_and(|docs| docs.application.as_object().is_some())
            {
                // Leave the queued edits in place; the next frame tries again
                return;
            }
            // Each edit is its own command; the settings feature debounces the save
            for (path, value) in kept.take_writes() {
                // A refused edit is logged by the dispatcher and the document keeps its old value
                let _ = dispatcher.dispatch(
                    sx_kernel::Request::new("settings.set", Origin::Ui)
                        .params(json!({ "section": "application", "path": path, "value": value })),
                );
            }
            // The document now holds every edit, so reading it back cannot undo one
            let view = dispatcher.view();
            // The document can vanish between frames (settings reload); then the copy simply stays as it is
            if let Some(docs) = view.get::<sx_feature_settings::SettingsDocs>() {
                kept.load(&docs.application);
            }
        })
    }
}
