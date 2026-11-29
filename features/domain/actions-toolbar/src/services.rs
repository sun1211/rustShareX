//! What the toolbar windows work through: the settings and actions behind traits, and the hub that tells the shell
//! which window is open.

use crate::controller::{ActionsToolbar, OpenSpec, ToolbarHost, ToolbarState};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use sx_menu_model::QuickTask;

/// One changed flag of the strip's menu (a single-field patch).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsPatch {
    /// Lock the position.
    LockPosition(bool),
    /// Stay on top.
    StayTopMost(bool),
    /// Open at startup.
    RunAtStartup(bool),
}

/// The settings and actions of the strip and its editor.
pub trait ToolbarServices: Send + Sync {
    /// The current settings of the strip.
    fn state(&self) -> ToolbarState;
    /// Saves one changed flag.
    fn set_options(&self, patch: OptionsPatch);
    /// Saves the edited job list.
    fn set_list(&self, list: Vec<String>);
    /// Runs the job of a button.
    fn run_job(&self, job: &str);
    /// Uploads dropped files.
    fn drop_files(&self, files: Vec<String>);
    /// The saved position, if any.
    fn saved_position(&self) -> Option<(f64, f64)>;
    /// Stores a dragged position.
    fn save_position(&self, x: f64, y: f64);
    /// Whether a point lies on a display.
    fn is_on_screen(&self, x: f64, y: f64) -> bool;
}

/// The saved quick tasks.
pub trait QuickTaskServices: Send + Sync {
    /// The saved list.
    fn list(&self) -> Vec<QuickTask>;
    /// Saves the list.
    fn save(&self, list: Vec<QuickTask>);
    /// Restores the defaults and returns them.
    fn reset(&self) -> Vec<QuickTask>;
}

/// The open flags of the windows and what the strip must apply to its OS window.
pub struct ToolbarHub {
    /// The settings and actions.
    pub services: Arc<dyn ToolbarServices>,
    /// The quick tasks.
    pub quick: Arc<dyn QuickTaskServices>,
    strip: AtomicBool,
    editor: AtomicBool,
    quick_editor: AtomicBool,
    top: AtomicBool,
    size: Mutex<Option<(f64, f64)>>,
    shown: Mutex<Option<ToolbarState>>,
    placed: Mutex<Option<OpenSpec>>,
}

impl ToolbarHub {
    /// A hub with every window closed.
    pub fn new(services: Arc<dyn ToolbarServices>, quick: Arc<dyn QuickTaskServices>) -> Arc<Self> {
        Arc::new(Self {
            services,
            quick,
            strip: AtomicBool::new(false),
            editor: AtomicBool::new(false),
            quick_editor: AtomicBool::new(false),
            top: AtomicBool::new(false),
            size: Mutex::new(None),
            shown: Mutex::new(None),
            placed: Mutex::new(None),
        })
    }

    /// Whether the strip is open.
    pub fn strip_open(&self) -> bool {
        self.strip.load(Ordering::SeqCst)
    }

    /// Whether the editor is open.
    pub fn editor_open(&self) -> bool {
        self.editor.load(Ordering::SeqCst)
    }

    /// Opens or closes the editor.
    pub fn set_editor(&self, open: bool) {
        self.editor.store(open, Ordering::SeqCst);
    }

    /// Whether the quick task editor is open.
    pub fn quick_editor_open(&self) -> bool {
        self.quick_editor.load(Ordering::SeqCst)
    }

    /// Opens or closes the quick task editor.
    pub fn set_quick_editor(&self, open: bool) {
        self.quick_editor.store(open, Ordering::SeqCst);
    }

    /// Whether the strip stays on top.
    pub fn always_on_top(&self) -> bool {
        self.top.load(Ordering::SeqCst)
    }

    /// The size the strip must take, once (`None` when nothing changed).
    pub fn take_size(&self) -> Option<(f64, f64)> {
        self.size.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    /// How the strip window was opened, once.
    pub fn take_placement(&self) -> Option<OpenSpec> {
        self.placed.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    /// The state the strip shows: the last one pushed, or the saved settings.
    pub fn strip_state(&self) -> ToolbarState {
        let shown = self.shown.lock().unwrap_or_else(|e| e.into_inner()).clone();
        shown.unwrap_or_else(|| self.services.state())
    }

    /// The user dragged the strip to `(x, y)`; a locked strip keeps its position.
    pub fn moved(&self, x: f64, y: f64) {
        // A locked strip keeps its position
        if !self.services.state().lock_position {
            self.services.save_position(x, y);
        }
    }

    /// Drops the pushed state so the strip reads the saved settings again.
    pub fn forget_pushed(&self) {
        *self.shown.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Closes the strip window.
    pub fn close_strip(&self) {
        self.strip.store(false, Ordering::SeqCst);
    }
}

/// The controller's window system over the hub.
pub struct HubHost {
    hub: Arc<ToolbarHub>,
    next: u64,
}

impl HubHost {
    /// A host over `hub`.
    pub fn new(hub: Arc<ToolbarHub>) -> Self {
        Self { hub, next: 0 }
    }

    /// A controller over a host for `hub`.
    pub fn controller(hub: Arc<ToolbarHub>) -> ActionsToolbar<HubHost> {
        ActionsToolbar::new(Self::new(hub))
    }
}

impl ToolbarHost for HubHost {
    fn state(&self) -> ToolbarState {
        self.hub.services.state()
    }

    fn saved_position(&self) -> Option<(f64, f64)> {
        self.hub.services.saved_position()
    }

    fn is_on_screen(&self, x: f64, y: f64) -> bool {
        self.hub.services.is_on_screen(x, y)
    }

    fn open_window(&mut self, spec: &OpenSpec) -> u64 {
        // A new window replaces any previous state and is flagged open
        *self.hub.shown.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *self.hub.placed.lock().unwrap_or_else(|e| e.into_inner()) = Some(spec.clone());
        self.hub.top.store(spec.always_on_top, Ordering::SeqCst);
        self.hub.strip.store(true, Ordering::SeqCst);
        self.next += 1;
        self.next
    }

    fn open_id(&self) -> Option<u64> {
        // The id of the open strip is the count of opens, which changes with every reopen
        self.hub.strip_open().then_some(self.next)
    }

    fn close_window(&mut self) {
        self.hub.close_strip();
    }

    fn set_always_on_top(&mut self, on: bool) {
        self.hub.top.store(on, Ordering::SeqCst);
    }

    fn set_content_size(&mut self, w: f64, h: f64) {
        *self.hub.size.lock().unwrap_or_else(|e| e.into_inner()) = Some((w, h));
    }

    fn emit_changed(&mut self, state: &ToolbarState) {
        *self.hub.shown.lock().unwrap_or_else(|e| e.into_inner()) = Some(state.clone());
    }

    fn save_position(&mut self, x: f64, y: f64) {
        self.hub.services.save_position(x, y);
    }
}
