//! The window tools: the borderless window tool, the active-window shortcuts and the inspect window's data.
//!
//! Original: `BorderlessWindowViewModel`, `BorderlessWindowManager`, `InspectWindowViewModel`,
//! `TaskHelpers.MakeActiveWindowBorderless / MakeActiveWindowTopMost`.
//! Ported from: `$TS packages/core/src/services/window-tools-service.ts`.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_platform::windows::{WindowController, WindowInfo, WindowInspector};

/// The text of a title that matches no window.
const NOT_FOUND: &str = "Unable to find a window with the specified title.";

/// One window of a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolWindow {
    /// Id valid for this run.
    pub id: String,
    /// Title bar text.
    pub title: String,
    /// Owning process name.
    pub process_name: String,
}

/// What the borderless window tool remembers (`BorderlessWindowSettings`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BorderlessOptions {
    /// Keep the typed title for the next start.
    pub remember_window_title: bool,
    /// The remembered title.
    pub window_title: String,
    /// Close the tool after a successful toggle.
    pub auto_close_window: bool,
    /// Keep the taskbar visible.
    pub exclude_taskbar_area: bool,
}

/// Where the options live.
pub trait OptionsStore: Send + Sync {
    /// The saved options.
    fn get(&self) -> BorderlessOptions;
    /// Saves the options.
    fn set(&self, options: BorderlessOptions);
}

/// Options held in memory only.
#[derive(Default)]
pub struct MemoryOptions {
    inner: Mutex<BorderlessOptions>,
}

impl OptionsStore for MemoryOptions {
    fn get(&self) -> BorderlessOptions {
        lock(&self.inner).clone()
    }

    fn set(&self, options: BorderlessOptions) {
        *lock(&self.inner) = options;
    }
}

/// The tool's first state: the options and the windows to choose from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BorderlessState {
    /// The options; the title is empty unless remembering is on.
    pub options: BorderlessOptions,
    /// The titled, visible windows.
    pub windows: Vec<ToolWindow>,
}

/// One row of the inspect window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InspectRow {
    /// Row name.
    pub name: String,
    /// Row value.
    pub value: String,
}

/// What the inspect window shows about one window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inspection {
    /// The window.
    pub window: ToolWindow,
    /// The property rows.
    pub rows: Vec<InspectRow>,
    /// The text of Copy all.
    pub text: String,
    /// Whether Always on top is on.
    pub top_most: bool,
    /// A child window (the badge says Control).
    pub is_control: bool,
    /// Opacity in percent.
    pub opacity: u8,
    /// The platform can keep a window on top (macOS cannot).
    pub top_most_supported: bool,
    /// The platform can change a window's opacity.
    pub opacity_supported: bool,
}

#[derive(Default)]
struct Flips {
    borderless: HashSet<String>,
    top_most: HashSet<String>,
    opacity: HashMap<String, u8>,
}

/// Locks, treating a poisoned lock as still usable (the data is plain state).
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The window tools over the platform's window list and controller.
#[derive(Clone)]
pub struct WindowToolsService {
    inspector: Arc<dyn WindowInspector>,
    controller: Arc<dyn WindowController>,
    options: Arc<dyn OptionsStore>,
    flips: Arc<Mutex<Flips>>,
}

/// A window as a list entry.
fn entry(w: &WindowInfo) -> ToolWindow {
    ToolWindow {
        id: w.id.clone(),
        title: w.title.clone(),
        process_name: w.process_name.clone(),
    }
}

/// "X: … Y: … / Width: … Height: …" (the rectangle rows).
fn rect_text(w: &WindowInfo) -> String {
    format!(
        "X: {} Y: {} / Width: {} Height: {}",
        w.bounds.x, w.bounds.y, w.bounds.width, w.bounds.height
    )
}

impl WindowToolsService {
    /// A service over the platform.
    pub fn new(
        inspector: Arc<dyn WindowInspector>,
        controller: Arc<dyn WindowController>,
        options: Arc<dyn OptionsStore>,
    ) -> Self {
        Self {
            inspector,
            controller,
            options,
            flips: Arc::default(),
        }
    }

    /// The options and the windows of the borderless tool.
    pub fn borderless_state(&self) -> BorderlessState {
        let mut options = self.options.get();
        // The title comes back only while remembering is on
        if !options.remember_window_title {
            options.window_title.clear();
        }
        BorderlessState {
            options,
            windows: self.list_windows(),
        }
    }

    /// Saves the options.
    pub fn set_options(&self, options: BorderlessOptions) {
        self.options.set(options);
    }

    /// The saved options as they are.
    pub fn options(&self) -> BorderlessOptions {
        self.options.get()
    }

    /// The titled windows that are not minimised.
    pub fn list_windows(&self) -> Vec<ToolWindow> {
        // A failed listing shows an empty list
        let all = self.inspector.list_windows(false).unwrap_or_default();
        all.iter()
            .filter(|w| !w.title.trim().is_empty() && !w.is_minimized)
            .map(entry)
            .collect()
    }

    /// Flips one flag of a window through the platform; the new state is kept only after the platform accepted it.
    fn flip(
        &self,
        id: &str,
        pick: fn(&mut Flips) -> &mut HashSet<String>,
        apply: impl Fn(&str, bool) -> Result<(), String>,
    ) -> Result<(), String> {
        let on = !pick(&mut lock(&self.flips)).contains(id);
        // The platform may refuse; its text goes to the user
        apply(id, on)?;
        let mut flips = lock(&self.flips);
        // Remember the new state
        if on {
            pick(&mut flips).insert(id.to_owned());
        } else {
            pick(&mut flips).remove(id);
        }
        Ok(())
    }

    /// Flips the border of a window.
    fn flip_borderless(&self, id: &str) -> Result<(), String> {
        self.flip(
            id,
            |f| &mut f.borderless,
            |i, on| self.controller.set_borderless(i, on).map_err(|e| e.to_string()),
        )
    }

    /// Toggles the border of the window with this title (exact match first, then containing, ignoring case).
    pub fn toggle_borderless(&self, title: &str) -> Result<(), String> {
        let wanted = title.trim().to_lowercase();
        // An empty title selects nothing
        if wanted.is_empty() {
            return Err(NOT_FOUND.to_owned());
        }
        let all = self.inspector.list_windows(false).unwrap_or_default();
        let target = all
            .iter()
            .find(|w| w.title.to_lowercase() == wanted)
            .or_else(|| all.iter().find(|w| w.title.to_lowercase().contains(&wanted)));
        // No window with that title
        let Some(target) = target else {
            return Err(NOT_FOUND.to_owned());
        };
        self.flip_borderless(&target.id)
            .map_err(|m| format!("Unable to toggle the selected window. {m}"))?;
        let mut options = self.options.get();
        // A successful toggle remembers the title when asked
        options.window_title = if options.remember_window_title {
            title.trim().to_owned()
        } else {
            String::new()
        };
        self.options.set(options);
        Ok(())
    }

    /// The foreground window's id.
    fn active_id(&self) -> Result<String, String> {
        // No foreground window means nothing to change
        match self.inspector.active_window() {
            Ok(Some(w)) => Ok(w.id),
            Ok(None) | Err(_) => Err("There is no active window.".to_owned()),
        }
    }

    /// `ActiveWindowBorderless`: flips the active window's border.
    pub fn toggle_active_borderless(&self) -> Result<(), String> {
        self.flip_borderless(&self.active_id()?)
    }

    /// `ActiveWindowTopMost`: flips the active window's always-on-top.
    pub fn toggle_active_top_most(&self) -> Result<(), String> {
        let id = self.active_id()?;
        self.flip(
            &id,
            |f| &mut f.top_most,
            |i, on| self.controller.set_top_most(i, on).map_err(|e| e.to_string()),
        )
    }

    /// What the inspect window shows for a window; `None` when it has closed.
    pub fn inspect(&self, id: &str) -> Option<Inspection> {
        let all = self.inspector.list_windows(true).ok()?;
        let info = all.iter().find(|w| w.id == id)?;
        let mut rows = vec![
            InspectRow {
                name: "Window handle".to_owned(),
                value: info.id.clone(),
            },
            InspectRow {
                name: "Window title".to_owned(),
                value: info.title.clone(),
            },
            InspectRow {
                name: "Process name".to_owned(),
                value: info.process_name.clone(),
            },
            InspectRow {
                name: "Window rectangle".to_owned(),
                value: rect_text(info),
            },
        ];
        // The platform's own rows are a bonus: a failed read keeps the basic ones
        if info.parent_id.is_none() {
            rows.extend(
                self.inspector
                    .describe(id)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|d| InspectRow {
                        name: d.name,
                        value: d.value,
                    }),
            );
        }
        let flips = lock(&self.flips);
        let text = rows
            .iter()
            .map(|r| format!("{}: {}", r.name, r.value))
            .collect::<Vec<_>>()
            .join("\n");
        Some(Inspection {
            window: entry(info),
            rows,
            text,
            top_most: flips.top_most.contains(id),
            is_control: info.parent_id.is_some(),
            opacity: flips.opacity.get(id).copied().unwrap_or(100),
            top_most_supported: self.controller.can_set_top_most(),
            opacity_supported: self.controller.can_set_opacity(),
        })
    }

    /// Sets Always on top of one window; a refusal leaves the state as it was.
    pub fn set_top_most(&self, id: &str, on: bool) -> Result<(), String> {
        self.controller.set_top_most(id, on).map_err(|e| e.to_string())?;
        let mut flips = lock(&self.flips);
        // Remember the state the inspect window shows
        if on {
            flips.top_most.insert(id.to_owned());
        } else {
            flips.top_most.remove(id);
        }
        Ok(())
    }

    /// Sets the opacity in percent, clamped into 10..100 so a window never becomes invisible.
    pub fn set_opacity(&self, id: &str, percent: i32) -> Result<(), String> {
        let clamped = percent.clamp(10, 100) as u8;
        self.controller
            .set_opacity(id, clamped)
            .map_err(|e| e.to_string())?;
        lock(&self.flips).opacity.insert(id.to_owned(), clamped);
        Ok(())
    }
}
