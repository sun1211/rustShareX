//! The borderless window tool's options, kept in the application settings document (R9-06).
//!
//! Original: `Program.Settings.BorderlessWindowSettings` (`RememberWindowTitle`, `WindowTitle`, `AutoCloseWindow`,
//! `ExcludeTaskbarArea`). The tool reads a cached copy (its service is synchronous); a frame hook reads the settings
//! document into it and sends every edit back as `settings.set`, like [`crate::toolbar_settings::ToolbarSettings`].

use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_contracts::origin::Origin;
use sx_feature_tools_screen::system::windows::{BorderlessOptions, OptionsStore};
use sx_sharex_json::Value;

/// Where the settings document keeps the tools' options (`TaskSettingsTools` of the default task settings); the paths of
/// the edits and the object `load` reads are relative to it.
const TOOLS_PATH: &str = "DefaultTaskSettings.ToolsSettings";

/// What the tool reads and the edits not yet sent.
struct Inner {
    options: BorderlessOptions,
    writes: Vec<(String, Json)>,
}

/// The borderless options; clones share one copy.
#[derive(Clone)]
pub struct WindowToolSettings(Arc<Mutex<Inner>>);

impl Default for WindowToolSettings {
    fn default() -> Self {
        // The original remembers the typed title by default
        Self(Arc::new(Mutex::new(Inner {
            options: BorderlessOptions {
                remember_window_title: true,
                ..BorderlessOptions::default()
            },
            writes: Vec::new(),
        })))
    }
}

impl WindowToolSettings {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes the edits waiting to be sent.
    fn take_writes(&self) -> Vec<(String, Json)> {
        std::mem::take(&mut self.lock().writes)
    }

    /// Reads the tools' settings object (`root`, the object at [`TOOLS_PATH`]) into the copy; a missing member keeps
    /// what the copy has.
    pub fn load(&self, root: &Value) {
        let mut inner = self.lock();
        // Without the options object there is nothing to read
        let Some(object) = root
            .as_object()
            .and_then(|o| o.get("BorderlessWindowSettings"))
            .and_then(Value::as_object)
        else {
            // No saved options yet: the defaults the copy was created with stay
            return;
        };
        // Each member is a plain flag or text; an absent or wrongly typed one keeps the copy's value
        if let Some(on) = object.get("RememberWindowTitle").and_then(Value::as_bool) {
            inner.options.remember_window_title = on;
        }
        // The title text typed into the tool
        if let Some(text) = object.get("WindowTitle").and_then(Value::as_str) {
            inner.options.window_title = text.to_owned();
        }
        // Close the target window after it was made borderless
        if let Some(on) = object.get("AutoCloseWindow").and_then(Value::as_bool) {
            inner.options.auto_close_window = on;
        }
        // Keep the taskbar area free when the window is stretched over the screen
        if let Some(on) = object.get("ExcludeTaskbarArea").and_then(Value::as_bool) {
            inner.options.exclude_taskbar_area = on;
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
                // The settings feature knows the options only below the tools' settings; a path from the root is refused
                let path = format!("{TOOLS_PATH}.{path}");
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
                // The tools' settings object, when the document has one (it is nullable): the copy reads its options from it
                let tools = docs
                    .application
                    .as_object()
                    .and_then(|o| o.get("DefaultTaskSettings"))
                    .and_then(Value::as_object)
                    .and_then(|o| o.get("ToolsSettings"));
                // Without it the copy keeps what it has
                if let Some(tools) = tools {
                    kept.load(tools);
                }
            }
        })
    }
}

impl OptionsStore for WindowToolSettings {
    fn get(&self) -> BorderlessOptions {
        self.lock().options.clone()
    }

    fn set(&self, options: BorderlessOptions) {
        let mut inner = self.lock();
        let writes = [
            (
                "BorderlessWindowSettings.RememberWindowTitle",
                json!(options.remember_window_title),
            ),
            (
                "BorderlessWindowSettings.WindowTitle",
                json!(options.window_title),
            ),
            (
                "BorderlessWindowSettings.AutoCloseWindow",
                json!(options.auto_close_window),
            ),
            (
                "BorderlessWindowSettings.ExcludeTaskbarArea",
                json!(options.exclude_taskbar_area),
            ),
        ];
        inner
            .writes
            .extend(writes.into_iter().map(|(path, value)| (path.to_owned(), value)));
        inner.options = options;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-T-24][FS-15-11] the options survive a round trip through the settings document
    #[test]
    fn options_are_written_and_read_back() {
        // Scenario: set, take the writes, read an object holding them into a fresh copy
        let settings = WindowToolSettings::default();
        settings.set(BorderlessOptions {
            remember_window_title: false,
            window_title: "Calc".to_owned(),
            auto_close_window: true,
            exclude_taskbar_area: true,
        });
        let writes = settings.take_writes();
        assert_eq!(writes.len(), 4);
        assert_eq!(
            writes[1],
            ("BorderlessWindowSettings.WindowTitle".to_owned(), json!("Calc"))
        );
        let document: Value = serde_json::from_value(json!({ "BorderlessWindowSettings": {
            "RememberWindowTitle": false, "WindowTitle": "Calc", "AutoCloseWindow": true, "ExcludeTaskbarArea": true } }))
        .unwrap();
        let fresh = WindowToolSettings::default();
        fresh.load(&document);
        assert_eq!(fresh.get(), settings.get());
    }
}
