//! The UI side of the channel: the accessibility tree out, input events in (App. D §2).
//!
//! Original: none. Ported from: `spikes/rs5-control` and the Playwright calls of `$TS` `apps/desktop/e2e/support`.
//! An egui plugin sees every pass: its input hook adds the events a control thread queued, its output hook keeps the
//! newest AccessKit tree and the repaint delays. Targets are the stable `s-…` author ids of the widgets
//! (`sx_ui_kit::a11y`), never pixel positions, unless the call is a position call.

use eframe::egui::{self, accesskit};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Name of the root viewport in the protocol.
pub const MAIN: &str = "main";

/// What a request to a window that is not open is answered with.
const NOT_OPEN: &str = "the window is not open";

/// The longest a lookup waits for a window to draw the pass its last input asked for (a few frames at 60 Hz).
const STABLE_WAIT: Duration = Duration::from_millis(250);

/// Events queued for one viewport, consumed by that viewport's next pass.
struct Inject {
    viewport: egui::ViewportId,
    events: Vec<egui::Event>,
    // Files the OS drops on the window: egui reports them in the raw input, not as events
    dropped: Vec<std::path::PathBuf>,
}

/// A file the OS drops on a window, known by its path only.
#[derive(Debug)]
struct DroppedPath(std::path::PathBuf);

impl egui::DroppedFile for DroppedPath {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        // The consumers read the path; the bytes are never asked for
        Ok(Vec::new())
    }
}

/// One viewport's AccessKit nodes: the node id and the node.
type Nodes = Vec<(accesskit::NodeId, accesskit::Node)>;

/// State shared between control threads and the UI thread.
#[derive(Default)]
struct Shared {
    ctx: Mutex<Option<egui::Context>>,
    inject: Mutex<Vec<Inject>>,
    tree: Mutex<HashMap<egui::ViewportId, Nodes>>,
    // The node each viewport's latest pass gave the keyboard focus
    focus: Mutex<HashMap<egui::ViewportId, accesskit::NodeId>>,
    // Repaint delay each viewport asked for in its latest pass; zero means busy
    delays: Mutex<HashMap<egui::ViewportId, Duration>>,
    names: Mutex<HashMap<String, egui::ViewportId>>,
    // What the app told the native main window (visible, always on top, title), read back by `window.state`
    native: Mutex<NativeWindow>,
    // The OS title and inner size every window had at its latest pass, read back by `window.state` with a `viewport`
    windows: Mutex<HashMap<egui::ViewportId, WindowInfo>>,
    // Title-bar close requests `window.close` queued for the main window's next pass
    close_requests: AtomicU64,
    passes: AtomicU64,
    // Passes of the root window only: the pass that ends is where a closed window leaves the trees
    root_passes: AtomicU64,
    pending_screenshots: AtomicU64,
}

/// The native main window as the app last commanded it: a new window is visible, not on top, and has no title yet.
#[derive(Clone, Debug)]
struct NativeWindow {
    visible: bool,
    topmost: bool,
    title: Option<String>,
}

/// A window as the OS reports it to egui at the start of a pass.
#[derive(Clone, Debug)]
struct WindowInfo {
    title: Option<String>,
    /// The inner (content) size in points, when the OS gave one.
    size: Option<egui::Vec2>,
    /// The top-left corner of the whole window in points, when the OS gave one.
    position: Option<egui::Pos2>,
    /// Whether the OS says another app's window hides it completely (`ViewportInfo::occluded`; `None` before it says anything).
    occluded: Option<bool>,
}

impl Default for NativeWindow {
    fn default() -> Self {
        Self {
            visible: true,
            topmost: false,
            title: None,
        }
    }
}

/// The handle control threads use.
#[derive(Clone)]
pub struct UiBridge {
    shared: Arc<Shared>,
}

/// The plugin on the UI thread.
struct Plugin {
    shared: Arc<Shared>,
    // The viewports whose passes are running, innermost last: an immediate viewport runs inside its parent's pass
    running: Vec<egui::ViewportId>,
}

impl egui::Plugin for Plugin {
    fn debug_name(&self) -> &'static str {
        "sx-control-bridge"
    }

    fn input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        self.running.push(input.viewport_id);
        // The window counts as focused unless a test blurred it (`ui.blur`): the real OS focus belongs to whichever app
        // the machine gave it to, and a window without it closes its popups at once, so the runs would not repeat
        input.focused = true;
        // The focus events of the OS are dropped: no window has the OS focus, so they are only noise (AppKit reports a
        // blur to the windows of an inactive app, a few passes after each one is created), and a blur the app sees must
        // be one a test queued with `ui.blur`. The events queued below and the one for a new window are added after this
        input
            .events
            .retain(|event| !matches!(event, egui::Event::WindowFocused(_)));
        // What the OS reports about this window now: its title and the size of its content area
        if let (Some(info), Ok(mut windows)) = (
            input.viewports.get(&input.viewport_id),
            self.shared.windows.lock(),
        ) {
            let seen_before = windows
                .insert(
                    input.viewport_id,
                    WindowInfo {
                        title: info.title.clone(),
                        size: info.inner_rect.map(|rect| rect.size()),
                        position: info.outer_rect.map(|rect| rect.min),
                        occluded: info.occluded,
                    },
                )
                .is_some();
            // A window the bridge has not seen yet (new, or opened again after its entry left with the closed window)
            // gets the focus event a real OS delivers to a window it shows. The bridge reports every window focused
            // but no e2e window ever gets the OS focus, so without this event a window that reacts to a blur only after
            // it was focused (the viewer) would never close. A queued `ui.blur` is added below, so it comes after it
            if !seen_before {
                input.events.push(egui::Event::WindowFocused(true));
            }
        }
        // A queued title-bar close reaches the main window as the OS would send it
        if input.viewport_id == egui::ViewportId::ROOT
            && self
                .shared
                .close_requests
                .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
                .is_ok()
        {
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .events
                .push(egui::ViewportEvent::Close);
        }
        // Take only the events addressed to the viewport that is about to run
        if let Ok(mut queue) = self.shared.inject.lock() {
            let mut keep = Vec::new();
            // Each queued job is kept or consumed
            for job in queue.drain(..) {
                // Events for another viewport wait for its pass
                if job.viewport == input.viewport_id {
                    // egui takes the focus from `focused`, not from the event, so mirror a focus event there
                    for event in &job.events {
                        // Only a focus event changes the focus
                        if let egui::Event::WindowFocused(focused) = event {
                            input.focused = *focused;
                        }
                    }
                    input.events.extend(job.events);
                    // The non-Send file handles are made here, on the UI thread
                    input.dropped_files.extend(
                        job.dropped
                            .into_iter()
                            .map(|path| Arc::new(DroppedPath(path)) as _),
                    );
                } else {
                    keep.push(job);
                }
            }
            *queue = keep;
        }
    }

    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        // The window system must never see a request for the OS focus: this hook runs before eframe applies the
        // commands, so a dropped `Focus` never reaches `NSApplication.activate…` and the developer's app keeps the keys
        drop_focus_commands(output);
        // The pass that ends is the innermost one that began, so a parent never overwrites its child's tree
        let current = self.running.pop().unwrap_or(egui::ViewportId::ROOT);
        // A window other than the root that is shown as hidden (a parked toast window) is not on screen, so it publishes
        // no tree and a test sees it as absent
        let hides_itself = current != egui::ViewportId::ROOT
            && output
                .viewport_output
                .get(&current)
                .is_some_and(|out| out.builder.visible == Some(false));
        // The tree the window had while it was shown goes with it
        if let (true, Ok(mut tree)) = (hides_itself, self.shared.tree.lock()) {
            tree.remove(&current);
        }
        // Keep the newest tree of the viewport that just ran
        if let (false, Some(update), Ok(mut tree)) = (
            hides_itself,
            &output.platform_output.accesskit_update,
            self.shared.tree.lock(),
        ) {
            tree.insert(current, update.nodes.clone());
            // The focused node of the same pass, so a test can ask which control a key reaches
            if let Ok(mut focus) = self.shared.focus.lock() {
                focus.insert(current, update.focus);
            }
        }
        // A closed window's tree goes with it, so a wait for a dialog cannot read the previous one's
        if let (true, Ok(mut tree)) = (current == egui::ViewportId::ROOT, self.shared.tree.lock()) {
            tree.retain(|id, _| output.viewport_output.contains_key(id));
        }
        // The commands the app gave the main window show in `window.state`
        if let (true, Some(out), Ok(mut native)) = (
            current == egui::ViewportId::ROOT,
            output.viewport_output.get(&egui::ViewportId::ROOT),
            self.shared.native.lock(),
        ) {
            // Each command that changes a state `window.state` reports
            for command in &out.commands {
                // Only these three commands change what a test reads; every other command is skipped
                if let egui::ViewportCommand::Visible(visible) = command {
                    native.visible = *visible;
                } else if let egui::ViewportCommand::WindowLevel(level) = command {
                    native.topmost = *level == egui::WindowLevel::AlwaysOnTop;
                } else if let egui::ViewportCommand::Title(title) = command {
                    native.title = Some(title.clone());
                }
            }
        }
        // Remember what every viewport asked for, to detect "settled"
        if let Ok(mut delays) = self.shared.delays.lock() {
            // The root pass lists every viewport still alive: a closed window must not keep the app "busy" with its
            // last delay
            if current == egui::ViewportId::ROOT {
                delays.retain(|id, _| output.viewport_output.contains_key(id));
                // A closed window's title and size go with it
                if let Ok(mut windows) = self.shared.windows.lock() {
                    windows.retain(|id, _| output.viewport_output.contains_key(id));
                }
            }
            // One delay per viewport
            for (id, out) in &output.viewport_output {
                delays.insert(*id, out.repaint_delay);
            }
        }
        self.shared.passes.fetch_add(1, Ordering::SeqCst);
        // The root pass is over: the windows it did not list are gone from the trees
        if current == egui::ViewportId::ROOT {
            self.shared.root_passes.fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// Removes every `ViewportCommand::Focus` the pass queued, for every viewport.
///
/// On macOS winit answers `Focus` with `activateIgnoringOtherApps(true)` (winit `window_delegate.rs`), which makes the
/// test app the active app and takes the keyboard from the machine's owner. The e2e build does not need the OS focus:
/// `input_hook` reports every window as focused and `ui.blur` simulates a blur. The outermost pass lists the commands
/// of all viewports (`Context::end_pass` hands the children's commands to the last pass), so one filter here covers
/// every call site of `Focus`.
fn drop_focus_commands(output: &mut egui::FullOutput) {
    // Each viewport carries the commands the app queued for its own window
    for viewport in output.viewport_output.values_mut() {
        // Only `Focus` is dropped; show, hide, title, level and the other commands are applied as before
        viewport
            .commands
            .retain(|command| !matches!(command, egui::ViewportCommand::Focus));
    }
}

/// The egui id of a protocol viewport name.
fn viewport_id(name: &str) -> egui::ViewportId {
    // `main` is the root window
    if name == MAIN {
        return egui::ViewportId::ROOT;
    }
    egui::ViewportId::from_hash_of(name)
}

/// One node as JSON: stable id, role, label, value, bounds, state and children.
fn node_json(id: &accesskit::NodeId, node: &accesskit::Node) -> Value {
    json!({
        "nodeId": id.0,
        "id": node.author_id(),
        "role": format!("{:?}", node.role()),
        "label": node.label(),
        "value": node.value(),
        // A switch or checkbox reports its state (`True`, `False`, `Mixed`); other widgets have none
        "toggled": node.toggled().map(|t| format!("{t:?}")),
        "bounds": node.bounds().map(|r| json!([r.x0, r.y0, r.x1, r.y1])),
        "enabled": !node.is_disabled(),
        // A chooser button of a list reports whether its row is the selected one
        "selected": node.is_selected(),
        // A command's shortcut hint (menus publish it as the keyboard shortcut)
        "shortcut": node.keyboard_shortcut(),
        // A slider or spin button's numeric value
        "numeric": node.numeric_value(),
        "children": node.children().iter().map(|c| c.0).collect::<Vec<_>>(),
    })
}

/// A number from a JSON value, or an error naming the field.
fn number(params: &Value, field: &str) -> Result<f32, String> {
    params[field]
        .as_f64()
        .map(|n| n as f32)
        .ok_or_else(|| format!("`{field}` must be a number"))
}

/// A point from `{x, y}`.
fn point(params: &Value) -> Result<egui::Pos2, String> {
    Ok(egui::pos2(number(params, "x")?, number(params, "y")?))
}

/// The pointer events of a primary-button click at `pos`.
fn click_events(pos: egui::Pos2) -> Vec<egui::Event> {
    click_events_with(pos, egui::PointerButton::Primary, egui::Modifiers::NONE)
}

/// The pointer events of a click of `button` at `pos` with `modifiers` held.
fn click_events_with(
    pos: egui::Pos2,
    button: egui::PointerButton,
    modifiers: egui::Modifiers,
) -> Vec<egui::Event> {
    let event = |pressed| egui::Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers,
    };
    vec![egui::Event::PointerMoved(pos), event(true), event(false)]
}

/// The pointer button a request names (`left` by default).
fn button_of(params: &Value) -> egui::PointerButton {
    // Only the right and middle buttons differ from the default
    match params["button"].as_str() {
        Some("right") => egui::PointerButton::Secondary,
        Some("middle") => egui::PointerButton::Middle,
        // The back and forward buttons of a mouse
        Some("x1") => egui::PointerButton::Extra1,
        Some("x2") => egui::PointerButton::Extra2,
        _ => egui::PointerButton::Primary,
    }
}

impl UiBridge {
    /// A bridge plus the plugin to install: call [`UiBridge::install`] once on the egui context.
    pub fn new() -> Self {
        let bridge = Self {
            shared: Arc::new(Shared::default()),
        };
        // The root window always has the protocol name `main`
        if let Ok(mut names) = bridge.shared.names.lock() {
            names.insert(MAIN.to_owned(), egui::ViewportId::ROOT);
        }
        bridge
    }

    /// Turns AccessKit output on (without a screen reader) and adds the plugin.
    pub fn install(&self, ctx: &egui::Context) {
        ctx.enable_accesskit();
        ctx.add_plugin(Plugin {
            shared: Arc::clone(&self.shared),
            running: Vec::new(),
        });
        // The newest context is the one the control calls reach: a UI stack built again has a new one (plan v7 card K7-09)
        if let Ok(mut slot) = self.shared.ctx.lock() {
            *slot = Some(ctx.clone());
        }
    }

    /// The UI stack goes Down: the bridge lets go of its context so the context can be dropped, and forgets the trees and
    /// window facts of the windows that are gone.
    pub fn release(&self) {
        // The context goes first: a control call that arrives now answers "ui not ready"
        if let Ok(mut slot) = self.shared.ctx.lock() {
            *slot = None;
        }
        // Then the trees of the windows that are gone
        if let Ok(mut tree) = self.shared.tree.lock() {
            tree.clear();
        }
        // The focus of a window that is gone points at nothing
        if let Ok(mut focus) = self.shared.focus.lock() {
            focus.clear();
        }
        // The OS titles and sizes were read from windows that no longer exist
        if let Ok(mut windows) = self.shared.windows.lock() {
            windows.clear();
        }
    }

    /// Gives a window its protocol name (the `ViewportKind::id` of the shell).
    pub fn name_viewport(&self, name: &str) {
        if let Ok(mut names) = self.shared.names.lock() {
            names.insert(name.to_owned(), viewport_id(name));
        }
    }

    /// Records that the app showed or hid the native main window.
    ///
    /// The app calls it where it sends the command: while the window is hidden eframe runs only the app's logic and
    /// hands its viewport commands to the OS window without the plugin seeing them, so `window.state` would keep the
    /// state from before the window was shown again.
    pub fn note_main_window_visible(&self, visible: bool) {
        // A poisoned lock keeps the older state
        if let Ok(mut native) = self.shared.native.lock() {
            native.visible = visible;
        }
    }

    /// Passes run so far.
    pub fn passes(&self) -> u64 {
        self.shared.passes.load(Ordering::SeqCst)
    }

    /// The context, or an error when the UI has not started.
    fn ctx(&self) -> Result<egui::Context, String> {
        self.shared
            .ctx
            .lock()
            .ok()
            .and_then(|slot| slot.clone())
            .ok_or_else(|| "ui not ready".to_owned())
    }

    /// The viewport a call addresses; `main` when not given.
    fn viewport(&self, params: &Value) -> Result<(String, egui::ViewportId), String> {
        let name = params["viewport"].as_str().unwrap_or(MAIN);
        let names = self
            .shared
            .names
            .lock()
            .map_err(|_| "bridge poisoned".to_owned())?;
        // Only windows the shell named are addressable
        let id = names
            .get(name)
            .copied()
            .ok_or_else(|| format!("unknown viewport `{name}`"))?;
        Ok((name.to_owned(), id))
    }

    /// Whether every viewport is idle right now.
    pub fn is_idle(&self) -> bool {
        let queue_empty = self.shared.inject.lock().is_ok_and(|q| q.is_empty());
        let delays_idle = self
            .shared
            .delays
            .lock()
            .is_ok_and(|d| d.values().all(|delay| *delay > Duration::from_millis(100)));
        queue_empty && self.shared.pending_screenshots.load(Ordering::SeqCst) == 0 && delays_idle
    }

    /// Every window the bridge has seen with its name, title and what the OS says about its occlusion; sorted by name.
    fn window_list(&self) -> Vec<Value> {
        let names = self.shared.names.lock().map(|n| n.clone()).unwrap_or_default();
        let windows = self.shared.windows.lock().map(|w| w.clone()).unwrap_or_default();
        let delays = self.shared.delays.lock().map(|d| d.clone()).unwrap_or_default();
        let mut listed: Vec<Value> = windows
            .iter()
            .map(|(id, info)| {
                // The name a test uses, or the id when the window has none
                let name = names
                    .iter()
                    .find(|(_, named)| *named == id)
                    .map_or_else(|| format!("{id:?}"), |(name, _)| name.clone());
                // When the window asked to be drawn again, in milliseconds (null when it did not ask)
                let repaint_ms = delays
                    .get(id)
                    .filter(|delay| **delay < Duration::from_secs(3600))
                    .map(|delay| u64::try_from(delay.as_millis()).unwrap_or(u64::MAX));
                json!({ "name": name, "title": info.title, "occluded": info.occluded, "repaint_ms": repaint_ms })
            })
            .collect();
        // A stable order, so two readings compare
        listed.sort_by_key(|window| window["name"].as_str().unwrap_or_default().to_owned());
        listed
    }

    /// The viewports that still ask for a quick repaint, by protocol name (the id for an unnamed one).
    pub fn busy_viewports(&self) -> Vec<String> {
        let names = self.shared.names.lock().map(|n| n.clone()).unwrap_or_default();
        let delays = self.shared.delays.lock().map(|d| d.clone()).unwrap_or_default();
        // A viewport is busy while its delay is short
        delays
            .iter()
            .filter(|(_, delay)| **delay <= Duration::from_millis(100))
            .map(|(id, _)| {
                names
                    .iter()
                    .find(|(_, named)| *named == id)
                    .map_or_else(|| format!("{id:?}"), |(name, _)| name.clone())
            })
            .collect()
    }

    /// Blocks until the UI is idle and the pass counter was still for two polls; `false` on timeout.
    ///
    /// A window that has not ended its first pass is not idle, only silent: the window system can take seconds to bring
    /// the first frame up, and until then there is no tree to read, no repaint delay and no pass to count.
    pub fn settle(&self, timeout: Duration) -> bool {
        let start = Instant::now();
        let mut last = self.passes();
        let mut calm = 0;
        // Poll until settled or out of time
        while start.elapsed() < timeout {
            std::thread::sleep(Duration::from_millis(5));
            let now = self.passes();
            // The root window has drawn at least once, so its tree exists
            let drawn = self.shared.root_passes.load(Ordering::SeqCst) > 0;
            // Two consecutive still polls with idle repaint delays count as settled
            if drawn && now == last && self.is_idle() {
                calm += 1;
                // A still pass counter with idle delays is calm
                if calm >= 2 {
                    // Two calm polls in a row are settled
                    return true;
                }
            } else {
                calm = 0;
            }
            last = now;
        }
        false
    }

    /// Waits until the root window has ended the pass that follows a command's reply.
    ///
    /// The app answers `engine.execute` from the start of a frame and draws the windows later in that frame, so a window
    /// the command closed is still in the trees until the root pass ends. A lookup right after the reply would find the
    /// closing window's widgets, and a click on them would be lost. Nothing is waited for while the root window is hidden
    /// (no pass comes) and the wait is bounded.
    pub fn wait_command_effects(&self) {
        // A hidden root window draws nothing, so no pass would end
        if !self.shared.native.lock().is_ok_and(|n| n.visible) {
            return;
        }
        let from = self.shared.root_passes.load(Ordering::SeqCst);
        // Make sure a pass comes even when the app is otherwise idle
        if let Ok(ctx) = self.ctx() {
            ctx.request_repaint();
        }
        let start = Instant::now();
        // Poll until the root window ended a pass or the bound passes
        while self.shared.root_passes.load(Ordering::SeqCst) <= from && start.elapsed() < STABLE_WAIT {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Waits for the pass counter to move past `from`, so a following read sees an injection's effect.
    fn wait_pass(&self, from: u64) {
        let start = Instant::now();
        // Poll until the counter moves or two seconds pass
        while self.passes() <= from && start.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Queues events for a viewport, wakes it and waits until that viewport's own pass has consumed them.
    fn inject(&self, viewport: egui::ViewportId, events: Vec<egui::Event>) -> Result<(), String> {
        self.queue_and_wait(viewport, events, Vec::new())
    }

    /// Queues one job and waits until the viewport's pass took it and finished.
    fn queue_and_wait(
        &self,
        viewport: egui::ViewportId,
        events: Vec<egui::Event>,
        dropped: Vec<std::path::PathBuf>,
    ) -> Result<(), String> {
        let ctx = self.ctx()?;
        // A job for a window that is closed would stay queued for ever and keep the UI "busy"
        let alive = viewport == egui::ViewportId::ROOT
            || self.shared.delays.lock().is_ok_and(|d| d.contains_key(&viewport));
        // Nothing to wake: fail instead of queueing
        if !alive {
            return Err(NOT_OPEN.to_owned());
        }
        self.shared
            .inject
            .lock()
            .map_err(|_| "bridge poisoned".to_owned())?
            .push(Inject {
                viewport,
                events,
                dropped,
            });
        ctx.request_repaint_of(viewport);
        let start = Instant::now();
        // Another viewport's pass does not count: wait until no job of this viewport is left in the queue
        while start.elapsed() < Duration::from_secs(2)
            && self
                .shared
                .inject
                .lock()
                .is_ok_and(|q| q.iter().any(|job| job.viewport == viewport))
        {
            std::thread::sleep(Duration::from_millis(1));
        }
        // A job nobody took (the window closed meanwhile) is dropped so the queue can empty
        if let Ok(mut queue) = self.shared.inject.lock() {
            queue.retain(|job| job.viewport != viewport);
        }
        // The consuming pass is running now: wait for it to end
        self.wait_pass(self.passes());
        Ok(())
    }

    /// Waits until the viewport has drawn the pass its last input asked for.
    ///
    /// egui asks for one more pass (a repaint delay of zero) after every pass that had input, and what the app did in
    /// reaction (a confirmation opening, a menu closing) shows in that pass only. Playwright waits for an element to be
    /// stable before it acts on it; a lookup that read the tree of the input's own pass would act on the layout from
    /// before the reaction. The wait is bounded, so a window that animates for ever is still found by its newest tree.
    fn wait_stable(&self, viewport: egui::ViewportId) {
        let start = Instant::now();
        // Poll while the viewport still has a pass queued
        while start.elapsed() < STABLE_WAIT
            && self
                .shared
                .delays
                .lock()
                .is_ok_and(|d| d.get(&viewport).is_some_and(Duration::is_zero))
        {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The id and the bounds of the node that `matches` selects in the newest tree, or an error naming what was asked for.
    fn locate(
        &self,
        viewport: egui::ViewportId,
        what: &str,
        matches: &impl Fn(&accesskit::NodeId, &accesskit::Node) -> bool,
    ) -> Result<(accesskit::NodeId, egui::Rect), String> {
        let tree = self
            .shared
            .tree
            .lock()
            .map_err(|_| "bridge poisoned".to_owned())?;
        // The newest tree of the viewport, then the first node the selector accepts
        let nodes = tree.get(&viewport).ok_or_else(|| "no tree yet".to_owned())?;
        let (id, node) = nodes
            .iter()
            .find(|(id, n)| matches(id, n))
            .ok_or_else(|| format!("no node {what}"))?;
        let r = node
            .bounds()
            .ok_or_else(|| format!("node {what} has no bounds"))?;
        Ok((
            *id,
            egui::Rect::from_min_max(
                egui::pos2(r.x0 as f32, r.y0 as f32),
                egui::pos2(r.x1 as f32, r.y1 as f32),
            ),
        ))
    }

    /// Whether a click at `centre` reaches the widget `id` of the viewport: inside the window, and inside what the
    /// clip rectangles of its parents (a scroll area, a capped menu) leave of the widget in the last completed pass.
    fn is_reachable(&self, viewport: egui::ViewportId, id: accesskit::NodeId, centre: egui::Pos2) -> bool {
        // Without a context there is nothing to scroll
        let Ok(ctx) = self.ctx() else {
            return true;
        };
        // A point outside the window is reached by no click
        if !ctx.input_for(viewport, |i| i.content_rect()).contains(centre) {
            return false;
        }
        // The widget is found by the id egui gave its node; a node that is no widget (a label, a group) is clipped by
        // nothing we can see, so it counts as reachable
        ctx.viewport_for(viewport, |state| {
            state
                .prev_pass
                .widgets
                .layers()
                .flat_map(|(_, rects)| rects.iter())
                .find(|w| w.id.value() == id.0)
                .is_none_or(|w| w.interact_rect.contains(centre))
        })
    }

    /// The point to click on for the node that `matches` selects, or an error naming what was asked for.
    ///
    /// Like Playwright's click: the window is given the time to draw the reaction to the last input, and a node that
    /// lies below the fold of a scroll area or a capped menu is scrolled into view first.
    fn find(
        &self,
        viewport: egui::ViewportId,
        what: &str,
        matches: impl Fn(&accesskit::NodeId, &accesskit::Node) -> bool,
    ) -> Result<egui::Pos2, String> {
        self.wait_stable(viewport);
        let (id, rect) = self.locate(viewport, what, &matches)?;
        // A node the click can reach is acted on where it is
        if self.is_reachable(viewport, id, rect.center()) {
            return Ok(rect.center());
        }
        // Otherwise egui scrolls every scroll area around the widget until it shows (the AccessKit action every screen
        // reader uses), then the lookup runs again on the layout that results
        self.inject(
            viewport,
            vec![egui::Event::AccessKitActionRequest(accesskit::ActionRequest {
                action: accesskit::Action::ScrollIntoView,
                target_tree: accesskit::TreeId::ROOT,
                target_node: id,
                data: None,
            })],
        )?;
        // The scroll shows in a pass after the one that took the request, and that first pass can already say that no
        // repaint is pending: the tree read right after `wait_stable` is then the one from before the scroll, and a click
        // on its point lands outside the window. So the tree is read again until the widget is where a click reaches it
        let start = Instant::now();
        // Read until the widget is reachable; the bound ends the wait for a widget no scroll can bring into view
        loop {
            self.wait_stable(viewport);
            let centre = self.locate(viewport, what, &matches)?.1.center();
            // Reachable, or out of time: act on the newest layout, as before
            if self.is_reachable(viewport, id, centre) || start.elapsed() >= STABLE_WAIT {
                return Ok(centre);
            }
            // The next pass is a moment away
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Runs a `ui.*` method; `None` when the method is not one of them.
    pub fn call(&self, method: &str, params: &Value) -> Option<Result<Value, String>> {
        // Only `ui.*` and `window.*` methods belong here
        if !method.starts_with("ui.") && !method.starts_with("window.") {
            return None;
        }
        Some(self.dispatch(method, params))
    }

    fn dispatch(&self, method: &str, params: &Value) -> Result<Value, String> {
        let (name, viewport) = self.viewport(params)?;
        // One arm per ui method
        match method {
            // A window other than the main one: its title and the size of its content, as the OS reports them
            "window.state" if viewport != egui::ViewportId::ROOT => {
                let windows = self
                    .shared
                    .windows
                    .lock()
                    .map_err(|_| "bridge poisoned".to_owned())?;
                let info = windows.get(&viewport).ok_or_else(|| NOT_OPEN.to_owned())?;
                Ok(json!({
                    "title": info.title,
                    "width": info.size.map(|size| size.x),
                    "height": info.size.map(|size| size.y),
                    "x": info.position.map(|at| at.x),
                    "y": info.position.map(|at| at.y),
                    "occluded": info.occluded,
                }))
            }
            "window.state" => {
                let native = self
                    .shared
                    .native
                    .lock()
                    .map_err(|_| "bridge poisoned".to_owned())?
                    .clone();
                // Where the main window is and how large its content is, as the OS reported at its latest pass (null before the
                // first one): a test puts another app's window exactly over it with these
                let place = self
                    .shared
                    .windows
                    .lock()
                    .map_err(|_| "bridge poisoned".to_owned())?
                    .get(&egui::ViewportId::ROOT)
                    .cloned();
                Ok(json!({
                    "visible": native.visible,
                    "topmost": native.topmost,
                    "title": native.title,
                    "x": place.as_ref().and_then(|info| info.position).map(|at| at.x),
                    "y": place.as_ref().and_then(|info| info.position).map(|at| at.y),
                    "width": place.as_ref().and_then(|info| info.size).map(|size| size.x),
                    "height": place.as_ref().and_then(|info| info.size).map(|size| size.y),
                    // What the OS told egui about another app's window hiding this one (null until it says)
                    "occluded": place.as_ref().and_then(|info| info.occluded),
                    // The passes the main window itself has run: the counter of `ui.inspect` adds those of every window, so only
                    // this one says whether a hidden main window stopped drawing
                    "passes": self.shared.root_passes.load(Ordering::SeqCst),
                    // Every window the bridge has seen, by the name a test knows it by (the id for an unnamed one)
                    "windows": self.window_list(),
                }))
            }
            "window.close" => {
                self.shared.close_requests.fetch_add(1, Ordering::SeqCst);
                self.ctx()?.request_repaint();
                Ok(json!("queued"))
            }
            "ui.inspect" => self.inspect(&name, viewport),
            // A stream of wake-ups from another thread, as a worker that keeps reporting would make: the viewport is asked for a
            // frame every `periodMs` for `seconds`. A test uses it as a legitimate reason to draw (plan v6 card U-05: a covered
            // window must not draw even then); it is not a product feature and the release build has no control channel
            "ui.animate" => {
                let period = Duration::from_millis(number(params, "periodMs")?.max(1.0) as u64);
                let seconds = number(params, "seconds")?.max(0.0);
                let ctx = self.ctx()?;
                std::thread::spawn(move || {
                    let end = Instant::now() + Duration::from_secs_f32(seconds);
                    // One wake-up per period until the time is over
                    while Instant::now() < end {
                        ctx.request_repaint_of(viewport);
                        std::thread::sleep(period);
                    }
                });
                Ok(json!("started"))
            }
            "ui.clickId" => {
                let id = params["id"].as_str().ok_or("`id` must be a string")?;
                let pos = self.find(viewport, &format!("with id `{id}`"), |_, n| {
                    n.author_id() == Some(id)
                })?;
                self.inject(viewport, click_events(pos)).map(|()| json!("queued"))
            }
            "ui.clickText" => {
                let text = params["text"].as_str().ok_or("`text` must be a string")?;
                let pos = self.find(viewport, &format!("with text `{text}`"), |_, n| {
                    n.label() == Some(text)
                })?;
                self.inject(viewport, click_events(pos)).map(|()| json!("queued"))
            }
            "ui.click" => {
                let (pos, button, modifiers) = (point(params)?, button_of(params), modifiers_of(params));
                // `double` clicks twice inside one pass, so the two presses are within any double click time
                let clicks = if params["double"].as_bool().unwrap_or(false) {
                    2
                } else {
                    1
                };
                let events = (0..clicks)
                    .flat_map(|_| click_events_with(pos, button, modifiers))
                    .collect();
                self.inject(viewport, events).map(|()| json!("queued"))
            }
            "ui.hoverId" => {
                let id = params["id"].as_str().ok_or("`id` must be a string")?;
                let pos = self.find(viewport, &format!("with id `{id}`"), |_, n| {
                    n.author_id() == Some(id)
                })?;
                // Moving the pointer onto the widget is all a hover is
                self.inject(viewport, vec![egui::Event::PointerMoved(pos)])
                    .map(|()| json!("queued"))
            }
            "ui.hover" => self
                .inject(viewport, vec![egui::Event::PointerMoved(point(params)?)])
                .map(|()| json!("queued")),
            "ui.blur" => {
                // The window loses the focus for one pass, then gets it back so later steps see a focused window
                self.inject(viewport, vec![egui::Event::WindowFocused(false)])?;
                // Giving the focus back can find the window gone
                match self.inject(viewport, vec![egui::Event::WindowFocused(true)]) {
                    // A window that closed on the blur (the viewer does) has nothing to give the focus back to
                    Err(error) if error == NOT_OPEN => Ok(json!("queued")),
                    other => other.map(|()| json!("queued")),
                }
            }
            "ui.drag" => {
                let from = egui::pos2(number(&params["from"], "x")?, number(&params["from"], "y")?);
                let to = egui::pos2(number(&params["to"], "x")?, number(&params["to"], "y")?);
                let modifiers = modifiers_of(params);
                let button = |pos, pressed| egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers,
                };
                // Press at the start, move to the end in a later pass, then release
                self.inject(
                    viewport,
                    vec![egui::Event::PointerMoved(from), button(from, true)],
                )?;
                self.inject(viewport, vec![egui::Event::PointerMoved(to)])?;
                self.inject(viewport, vec![button(to, false)])
                    .map(|()| json!("queued"))
            }
            // One raw pointer step (`action`: down, move or up) so a test can interleave keys and moves
            "ui.pointer" => {
                let (pos, button, modifiers) = (point(params)?, button_of(params), modifiers_of(params));
                let press = |pressed| egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                };
                // Each action maps to its events; moving always reports the position first
                let mut events = vec![egui::Event::ModifiersChanged(modifiers)];
                // The modifier state egui keeps stays until a later step changes it
                match params["action"].as_str() {
                    Some("down") => events.extend([egui::Event::PointerMoved(pos), press(true)]),
                    Some("up") => events.push(press(false)),
                    Some("move") => events.push(egui::Event::PointerMoved(pos)),
                    // A missing or unknown action is the caller's mistake; nothing is injected
                    other => return Err(format!("unknown pointer action {other:?}")),
                }
                self.inject(viewport, events).map(|()| json!("queued"))
            }
            "ui.key" => {
                let key_name = params["key"].as_str().ok_or("`key` must be a string")?;
                let key =
                    egui::Key::from_name(key_name).ok_or_else(|| format!("unknown key `{key_name}`"))?;
                let modifiers = modifiers_of(params);
                let event = |pressed| egui::Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers,
                };
                self.inject(viewport, vec![event(true), event(false)])
                    .map(|()| json!("queued"))
            }
            "ui.text" => {
                let text = params["text"]
                    .as_str()
                    .ok_or("`text` must be a string")?
                    .to_owned();
                // Focus the target first: focus only takes effect on the pass after the click
                if let Some(id) = params["id"].as_str() {
                    let pos = self.find(viewport, &format!("with id `{id}`"), |_, n| {
                        n.author_id() == Some(id)
                    })?;
                    self.inject(viewport, click_events(pos))?;
                    self.settle(Duration::from_secs(2));
                }
                self.inject(viewport, vec![egui::Event::Text(text)])
                    .map(|()| json!("queued"))
            }
            "ui.wheel" => {
                let pos = point(params)?;
                let delta = egui::vec2(number(params, "dx").unwrap_or(0.0), number(params, "dy")?);
                self.inject(
                    viewport,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta,
                            phase: egui::TouchPhase::Move,
                            source: egui::MouseWheelSource::Unknown,
                            modifiers: modifiers_of(params),
                        },
                    ],
                )
                .map(|()| json!("queued"))
            }
            "ui.resize" => {
                let size = egui::vec2(number(params, "width")?, number(params, "height")?);
                self.ctx()?
                    .send_viewport_cmd_to(viewport, egui::ViewportCommand::InnerSize(size));
                self.ctx()?.request_repaint_of(viewport);
                Ok(json!("ok"))
            }
            // Files dropped on the window, as the OS reports them
            "ui.dropFiles" => {
                let files = params["paths"]
                    .as_array()
                    .ok_or("`paths` must be an array")?
                    .iter()
                    .filter_map(Value::as_str)
                    .map(std::path::PathBuf::from)
                    .collect();
                self.queue_and_wait(viewport, Vec::new(), files)
                    .map(|()| json!("queued"))
            }
            "ui.screenshot" => self.screenshot(viewport, params),
            other => Err(format!("unknown method {other}")),
        }
    }

    /// `ui.inspect`: the tree of the addressed viewport, or of every named one when none is given.
    fn inspect(&self, name: &str, viewport: egui::ViewportId) -> Result<Value, String> {
        // A window that is still drawing the passes its last input asked for (a menu that has just opened is placed on
        // its second pass) would give coordinates that move before a click on them lands
        self.wait_stable(viewport);
        // The newest trees of all viewports
        let tree = self
            .shared
            .tree
            .lock()
            .map_err(|_| "bridge poisoned".to_owned())?;
        let one = |id: &egui::ViewportId| {
            tree.get(id)
                .map(|nodes| Value::Array(nodes.iter().map(|(i, n)| node_json(i, n)).collect()))
        };
        let nodes = one(&viewport).ok_or_else(|| format!("no tree yet for `{name}`"))?;
        // The author id of the node that holds the keyboard focus, when it has one
        let focused = self
            .shared
            .focus
            .lock()
            .ok()
            .and_then(|focus| focus.get(&viewport).copied())
            .and_then(|id| {
                tree.get(&viewport)?
                    .iter()
                    .find(|(node_id, _)| *node_id == id)
                    .and_then(|(_, node)| node.author_id().map(str::to_owned))
            });
        Ok(json!({
            "viewport": name,
            "frame": self.passes(),
            "settled": self.is_idle(),
            "focus": focused,
            "nodes": nodes,
        }))
    }

    /// `ui.screenshot`: the viewport's pixels as a PNG, base64 in the reply (and written to `path` when given).
    fn screenshot(&self, viewport: egui::ViewportId, params: &Value) -> Result<Value, String> {
        let ctx = self.ctx()?;
        let (tx, rx) = mpsc::channel();
        self.shared.pending_screenshots.fetch_add(1, Ordering::SeqCst);
        ctx.send_viewport_cmd_to(
            viewport,
            egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image| {
                let _ = tx.send(image);
            })),
        );
        // The read-back completes during a later frame, so keep the viewport repainting until it arrives
        let deadline = Instant::now() + Duration::from_secs(5);
        // Wait for the read-back, repainting meanwhile
        let image = loop {
            // Got it, still waiting, or out of time
            match rx.recv_timeout(Duration::from_millis(5)) {
                Ok(image) => break Ok(image),
                // Not there yet: ask for another frame while time remains
                Err(_) if Instant::now() < deadline => ctx.request_repaint_of(viewport),
                Err(error) => break Err(format!("screenshot timed out: {error}")),
            }
        };
        self.shared.pending_screenshots.fetch_sub(1, Ordering::SeqCst);
        let image = image?;
        let [width, height] = image.size;
        // The picture is in physical pixels: the viewport's own points-to-pixels factor tells the reader how to get points
        let scale = ctx.input_for(viewport, |i| i.pixels_per_point());
        // Flat RGBA for the PNG encoder
        let rgba: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
        let bytes = crate::png_rgba(width as u32, height as u32, &rgba)?;
        // An optional path keeps a copy on disk for the failure bundle
        if let Some(path) = params["path"].as_str() {
            std::fs::write(path, &bytes).map_err(|e| e.to_string())?;
        }
        Ok(json!({"width": width, "height": height, "scale": scale, "png": crate::base64(&bytes)}))
    }
}

impl Default for UiBridge {
    fn default() -> Self {
        Self::new()
    }
}

/// The modifier keys named in `params.modifiers` (`ctrl`, `shift`, `alt`, `command`).
fn modifiers_of(params: &Value) -> egui::Modifiers {
    let mut modifiers = egui::Modifiers::NONE;
    // Each listed name switches one modifier on
    for name in params["modifiers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        // Each name switches one modifier
        match name {
            "ctrl" => modifiers.ctrl = true,
            "shift" => modifiers.shift = true,
            "alt" => modifiers.alt = true,
            "command" | "meta" => modifiers.command = true,
            // The Cmd key of a Mac: both the physical key and the logical command modifier
            "mac_cmd" => {
                modifiers.mac_cmd = true;
                modifiers.command = true;
            }
            _ => {}
        }
    }
    modifiers
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Plugin as _;

    /// Covers: [G4] row U-05: `window.state` of the main window says where it is and how large its content is, as the reply of
    /// every other window does, so a test can put another app's window exactly over it; before any pass the place is null.
    #[test]
    fn window_state_of_the_main_window_says_where_it_is() {
        // 1. A bridge that has not seen a pass yet: the flags are there, the place is not known
        let bridge = UiBridge::new();
        let before = bridge.call("window.state", &json!({})).unwrap().unwrap();
        assert!(before["x"].is_null() && before["width"].is_null(), "{before}");
        assert_eq!(before["visible"], json!(true));
        // 2. The root pass told the bridge the window sits at (100, 80) with a content area of 800 x 600
        bridge.shared.windows.lock().unwrap().insert(
            egui::ViewportId::ROOT,
            WindowInfo {
                title: Some("ShareX".to_owned()),
                size: Some(egui::vec2(800.0, 600.0)),
                position: Some(egui::pos2(100.0, 80.0)),
                occluded: Some(true),
            },
        );
        // 3. The reply carries the place and the size next to the flags it always had
        let after = bridge.call("window.state", &json!({})).unwrap().unwrap();
        assert_eq!(
            (
                after["x"].as_f64(),
                after["y"].as_f64(),
                after["width"].as_f64(),
                after["height"].as_f64()
            ),
            (Some(100.0), Some(80.0), Some(800.0), Some(600.0)),
            "{after}"
        );
        assert_eq!(after["visible"], json!(true));
        // 4. The passes the main window itself has run (the counter of `ui.inspect` adds those of every window)
        bridge.shared.root_passes.store(7, Ordering::SeqCst);
        let counted = bridge.call("window.state", &json!({})).unwrap().unwrap();
        assert_eq!(counted["passes"], json!(7), "{counted}");
        // 5. The reply lists every window the bridge has seen, by the name a test uses and with the title and occlusion of each
        let dialog = egui::ViewportId::from_hash_of("dialog");
        bridge
            .shared
            .names
            .lock()
            .unwrap()
            .insert("dialog".to_owned(), dialog);
        bridge.shared.windows.lock().unwrap().insert(
            dialog,
            WindowInfo {
                title: Some("Dialog".to_owned()),
                size: None,
                position: None,
                occluded: Some(false),
            },
        );
        // The window asked to be drawn again in a second: the reply says so in milliseconds
        bridge
            .shared
            .delays
            .lock()
            .unwrap()
            .insert(dialog, Duration::from_millis(1000));
        let listed = bridge.call("window.state", &json!({})).unwrap().unwrap();
        assert!(
            listed["windows"].as_array().is_some_and(|all| all.contains(
                &json!({ "name": "dialog", "title": "Dialog", "occluded": false, "repaint_ms": 1000 })
            )),
            "{listed}"
        );
        // 6. And what the OS says about the window being hidden by another app (null before it says anything)
        assert_eq!(after["occluded"], json!(true), "{after}");
        assert!(before["occluded"].is_null(), "{before}");
    }

    /// A closed window's last tree must not stay answerable: a test that waits for a dialog would read the old one.
    #[test]
    fn the_tree_of_a_closed_viewport_is_forgotten() {
        // 1. Two viewports have recorded a tree
        let shared = Arc::new(Shared::default());
        let dialog = egui::ViewportId::from_hash_of("dialog");
        {
            let mut tree = shared.tree.lock().unwrap();
            tree.insert(egui::ViewportId::ROOT, Vec::new());
            tree.insert(dialog, Vec::new());
        }
        // 2. A root pass that lists only the root: the dialog is gone
        let mut plugin = Plugin {
            shared: Arc::clone(&shared),
            running: Vec::new(),
        };
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        assert_eq!(output.viewport_output.len(), 1);
        plugin.output_hook(&ctx, &mut output);
        output.textures_delta.clear();
        // 3. Only the root keeps its tree
        let tree = shared.tree.lock().unwrap();
        assert!(tree.contains_key(&egui::ViewportId::ROOT));
        assert!(!tree.contains_key(&dialog));
    }

    /// Covers: [R5-07a] `app.settle` answers `ok` only when the UI is idle (docs/control-protocol.md): a window that has not
    /// ended its first pass has no tree, so a client that reads right after `ok` would get `no tree yet for main`.
    #[test]
    fn the_ui_is_not_settled_before_the_root_window_ended_its_first_pass() {
        // 1. A bridge whose window has drawn nothing: no input queued, no repaint asked, the pass counter still
        let bridge = UiBridge::new();
        // 2. Calm, but nothing was drawn: not settled
        assert!(
            !bridge.settle(Duration::from_millis(100)),
            "settled before the first pass"
        );
        // 3. The root window ends one pass and is still afterwards: its repaint delay is long (a fresh egui context asks
        //    for an immediate repaint after its first frame, which is not idle)
        let mut plugin = Plugin {
            shared: Arc::clone(&bridge.shared),
            running: vec![egui::ViewportId::ROOT],
        };
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        output
            .viewport_output
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .repaint_delay = Duration::MAX;
        plugin.output_hook(&ctx, &mut output);
        output.textures_delta.clear();
        // 4. Now it has drawn and is calm: settled
        assert!(
            bridge.settle(Duration::from_millis(500)),
            "not settled after the first pass"
        );
    }

    /// The e2e app must never ask the OS for the keyboard focus (on macOS that activates the app and takes the keys
    /// from the developer's own app), while the other window commands still reach the window.
    #[test]
    fn a_focus_command_never_leaves_the_pass_but_the_other_commands_do() {
        // 1. A root pass whose root and a second window both queued `Focus` between other commands
        let shared = Arc::new(Shared::default());
        let mut plugin = Plugin {
            shared: Arc::clone(&shared),
            running: Vec::new(),
        };
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        let dialog = egui::ViewportId::from_hash_of("dialog");
        let mut dialog_output = output.viewport_output[&egui::ViewportId::ROOT].clone();
        output
            .viewport_output
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .commands = vec![
            egui::ViewportCommand::Visible(false),
            egui::ViewportCommand::Focus,
            egui::ViewportCommand::Title("ShareX".to_owned()),
        ];
        dialog_output.commands = vec![
            egui::ViewportCommand::Focus,
            egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop),
        ];
        output.viewport_output.insert(dialog, dialog_output);
        plugin.running.push(egui::ViewportId::ROOT);
        // 2. The hook runs before eframe would apply the commands
        plugin.output_hook(&ctx, &mut output);
        output.textures_delta.clear();
        // 3. No `Focus` is left in any window; every other command is, in order
        assert_eq!(
            output.viewport_output[&egui::ViewportId::ROOT].commands,
            vec![
                egui::ViewportCommand::Visible(false),
                egui::ViewportCommand::Title("ShareX".to_owned())
            ]
        );
        assert_eq!(
            output.viewport_output[&dialog].commands,
            vec![egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop)]
        );
        // 4. `window.state` still sees the commands that stayed
        assert!(!shared.native.lock().unwrap().visible);
    }

    /// The bridge reports every window as focused, so a window must also get the focus event a real OS delivers when it
    /// is shown, and the OS's own focus events (an inactive app's windows report a blur) must not reach the app: the
    /// viewer closes on a blur once it has seen the focus, and no e2e window gets the OS focus.
    #[test]
    fn a_window_gets_one_focus_event_when_it_is_first_shown_and_again_when_it_is_reopened() {
        // 1. A plugin and a helper that runs the input hook of one viewport's pass (with the focus events the OS gave
        // that pass), then ends the pass
        let shared = Arc::new(Shared::default());
        let mut plugin = Plugin {
            shared: Arc::clone(&shared),
            running: Vec::new(),
        };
        let ctx = egui::Context::default();
        let dialog = egui::ViewportId::from_hash_of("dialog");
        let pass = |plugin: &mut Plugin, id: egui::ViewportId, os_events: Vec<egui::Event>| {
            // egui-winit always lists the viewport that is about to run in `viewports`
            let mut input = egui::RawInput {
                viewport_id: id,
                events: os_events,
                ..Default::default()
            };
            input.viewports.insert(id, egui::ViewportInfo::default());
            plugin.input_hook(&ctx, &mut input);
            // The pass ends with an output that lists only the root window
            let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
            plugin.output_hook(&ctx, &mut output);
            output.textures_delta.clear();
            input
        };
        let os_blur = || vec![egui::Event::WindowFocused(false)];
        // 2. The first pass of the window carries exactly one focus event, even when the OS reports a blur in it
        let first = pass(&mut plugin, dialog, os_blur());
        assert_eq!(first.events, vec![egui::Event::WindowFocused(true)]);
        assert!(first.focused);
        // 3. Its later passes carry none, and a blur the OS reports later (AppKit does so a few passes after a window of
        // an inactive app is created) does not reach the app
        assert!(pass(&mut plugin, dialog, os_blur()).events.is_empty());
        // 4. The root pass that does not list the window ends: the window is closed
        pass(&mut plugin, egui::ViewportId::ROOT, Vec::new());
        // 5. The window opened again is a new OS window: it gets the focus event again
        assert_eq!(
            pass(&mut plugin, dialog, Vec::new()).events,
            vec![egui::Event::WindowFocused(true)]
        );
        // 6. A blur a test queued for a window that is not shown yet comes after the focus and wins
        pass(&mut plugin, egui::ViewportId::ROOT, Vec::new());
        shared.inject.lock().unwrap().push(Inject {
            viewport: dialog,
            events: os_blur(),
            dropped: Vec::new(),
        });
        let blurred = pass(&mut plugin, dialog, Vec::new());
        assert_eq!(
            blurred.events,
            vec![
                egui::Event::WindowFocused(true),
                egui::Event::WindowFocused(false)
            ]
        );
        assert!(!blurred.focused);
    }
}
