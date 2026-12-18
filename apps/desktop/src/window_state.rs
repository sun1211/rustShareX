//! The remembered size and place of the history windows (S-HIST-01, S-HIST-02).
//!
//! Original: `HistoryForm` / `ImageHistoryForm` `ApplySavedWindowState` and `SaveWindowState` over
//! `HistorySettings.WindowState`. Ported from: `$TS apps/desktop/src/main/history-host.ts` (`openHistoryWindow`: the saved
//! size, the saved place only while it is on a display, maximised when it was; the state is saved only while
//! `RememberWindowState` is on) and `packages/core/src/features/history/window-model.ts` (`savedWindowPlacement`,
//! `readDrawingSize`, `readDrawingPoint`, `drawingPairText`). The document spells the state like the original does:
//! `Location` "x, y", `Size` "w, h" (the object forms are read too) and `IsMaximized`, under `HistorySettings` or
//! `ImageHistorySettings`. `$TS` stores when the window closes; here the rectangle is stored once it holds still (as the
//! main window's is, see [`crate::main_bounds`]) and at once when the window is asked to close.

use crate::main_bounds::BoundsWatcher;
use eframe::egui::{self, Context, ViewportBuilder};
use serde_json::{Value as Json, json};
use std::cell::RefCell;
use std::sync::Arc;
use sx_kernel::ReadView;
use sx_menu_model::Bounds;
use sx_sharex_json::Value;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};

/// What a history window opens with.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedWindow {
    /// The size of the content in points, when one is stored.
    pub size: Option<(f64, f64)>,
    /// The place of the window in points, when one is stored.
    pub location: Option<(f64, f64)>,
    /// The window opens maximised.
    pub maximized: bool,
}

/// Two whole numbers from the original's text form "a, b"; `signed` allows a minus sign (a window left of the primary display).
fn text_pair(text: &str, signed: bool) -> Option<(f64, f64)> {
    let (first, second) = text.split_once(',')?;
    // One number: digits only, after an optional minus sign
    let number = |part: &str| {
        let part = part.trim();
        // The minus sign is not a digit
        let digits = if signed {
            part.strip_prefix('-').unwrap_or(part)
        } else {
            part
        };
        // `parse` would also take a plus sign or a dot, which the original's text never holds
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        part.parse::<f64>().ok()
    };
    Some((number(first)?, number(second)?))
}

/// Two numbers from the object form with the original's capitals (`X`/`Y`, `Width`/`Height`).
fn object_pair(value: &Value, first: &str, second: &str) -> Option<(f64, f64)> {
    let object = value.as_object()?;
    Some((
        object.get(first).and_then(Value::as_f64)?,
        object.get(second).and_then(Value::as_f64)?,
    ))
}

/// A stored size (`readDrawingSize`): two positive numbers, as text or as an object; anything else is no size.
fn read_size(stored: Option<&Value>) -> Option<(f64, f64)> {
    let stored = stored?;
    // The text form first, else the object form
    let (width, height) = match stored.as_str() {
        Some(text) => text_pair(text, false)?,
        None => object_pair(stored, "Width", "Height")?,
    };
    // The original's empty size is no size
    (width > 0.0 && height > 0.0).then_some((width, height))
}

/// A stored place (`readDrawingPoint`): two numbers, as text or as an object; anything else is no place.
fn read_point(stored: Option<&Value>) -> Option<(f64, f64)> {
    let stored = stored?;
    match stored.as_str() {
        Some(text) => text_pair(text, true),
        None => object_pair(stored, "X", "Y"),
    }
}

/// The state `section` (`HistorySettings` / `ImageHistorySettings`) of the application document asks a window to open with
/// (`savedWindowPlacement`); `None` while `RememberWindowState` is off. A member that is missing or of another kind keeps the
/// schema's default: remembering on, nothing stored, not maximised.
pub fn saved_window(application: &Value, section: &str) -> Option<SavedWindow> {
    let section = application
        .as_object()
        .and_then(|o| o.get(section))
        .and_then(Value::as_object);
    // The switch is on unless the document says it is off
    let remembering = section
        .and_then(|s| s.get("RememberWindowState"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    // The switch off: the default size and place
    if !remembering {
        return None;
    }
    let state = section
        .and_then(|s| s.get("WindowState"))
        .and_then(Value::as_object);
    let member = |name: &str| state.and_then(|s| s.get(name));
    Some(SavedWindow {
        size: read_size(member("Size")),
        // The original's empty point (0, 0) is no place
        location: read_point(member("Location")).filter(|&(x, y)| x != 0.0 || y != 0.0),
        maximized: member("IsMaximized").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// What the window opens with: the saved size always, the saved place only while it is on a display (`on_display` takes a point
/// in points).
pub fn start_window(saved: &SavedWindow, on_display: &dyn Fn(f64, f64) -> bool) -> SavedWindow {
    SavedWindow {
        // A display that is gone leaves the saved place pointing at nothing
        location: saved.location.filter(|&(x, y)| on_display(x, y)),
        ..saved.clone()
    }
}

/// `Math.round` of JavaScript: a half goes towards plus infinity, so the stored text matches `$TS`.
fn js_round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}

/// Two numbers as the original's text (`drawingPairText`): whole numbers, "a, b".
pub fn window_state_text(first: f64, second: f64) -> String {
    format!("{}, {}", js_round(first), js_round(second))
}

/// The `settings.set` edits that store `bounds` for `section`: the path and the value.
pub fn window_writes(section: &str, bounds: &Bounds) -> Vec<(String, Json)> {
    vec![
        (
            format!("{section}.WindowState.Location"),
            json!(window_state_text(bounds.x, bounds.y)),
        ),
        (
            format!("{section}.WindowState.Size"),
            json!(window_state_text(bounds.width, bounds.height)),
        ),
    ]
}

/// The edit that stores the maximised flag of `section`.
fn maximized_write(section: &str, maximized: bool) -> (String, Json) {
    (format!("{section}.WindowState.IsMaximized"), json!(maximized))
}

/// The application document of the store, once the settings are loaded.
fn application_of(view: &ReadView) -> Option<Value> {
    view.get::<sx_feature_settings::SettingsDocs>()
        .map(|docs| docs.application.clone())
}

/// A window content that opens at the size and place its section of the settings remembers and stores them again.
pub struct RememberedWindow {
    inner: Box<dyn WindowContent>,
    section: &'static str,
    on_display: Arc<dyn Fn(f64, f64) -> bool + Send + Sync>,
    watcher: BoundsWatcher,
    /// The maximised flag seen last; `None` before the first frame of an OS window.
    maximized: Option<bool>,
    /// The pass the window last drew in; passes of one OS window only count up, so a smaller one is a new OS window.
    last_pass: Option<u64>,
    /// What the OS window of this opening is created with. It is read once per opening: a builder that changed later would
    /// make eframe move the window to the place it has just stored.
    created_with: RefCell<Option<SavedWindow>>,
}

impl RememberedWindow {
    /// `inner` remembered under `section`; `on_display` says whether a point (in points) is on a display.
    pub fn new(
        inner: Box<dyn WindowContent>,
        section: &'static str,
        on_display: Arc<dyn Fn(f64, f64) -> bool + Send + Sync>,
    ) -> Self {
        Self {
            inner,
            section,
            on_display,
            watcher: BoundsWatcher::default(),
            maximized: None,
            last_pass: None,
            created_with: RefCell::new(None),
        }
    }

    /// Whether the document asks for the state to be remembered (the schema's default is yes); nothing is stored before the
    /// settings are loaded.
    fn remembering(view: &ReadView, section: &str) -> bool {
        application_of(view).is_some_and(|application| saved_window(&application, section).is_some())
    }

    /// Stores what changed: the maximised flag when it flipped, the rectangle once it holds still or at once on a close request.
    fn remember(&mut self, ctx: &Context, cx: &mut WindowCx<'_>) {
        // A pass number that did not grow means the shell created the OS window again: everything starts over
        let pass = ctx.cumulative_pass_nr();
        // The first frame, or a frame whose pass did not grow
        if self.last_pass.is_none_or(|last| pass <= last) {
            self.watcher.reset();
            self.maximized = None;
        }
        self.last_pass = Some(pass);
        // With the switch off nothing is stored
        if !Self::remembering(cx.view, self.section) {
            return;
        }
        let (current, maximized, closing) = ctx.input(|input| {
            let info = input.viewport();
            let maximized = info.maximized == Some(true);
            // A parked window's rectangle is not where the user put it
            let parked = info.minimized == Some(true) || maximized || info.fullscreen == Some(true);
            // Only a window that is not parked and reports both rectangles has bounds
            let current = match (parked, info.outer_rect, info.inner_rect) {
                (false, Some(outer), Some(inner)) => Some(Bounds {
                    x: f64::from(outer.min.x),
                    y: f64::from(outer.min.y),
                    width: f64::from(inner.width()),
                    height: f64::from(inner.height()),
                }),
                _ => None,
            };
            (current, maximized, info.close_requested())
        });
        let mut edits = Vec::new();
        // The first flag seen is where the window opened; a later, different one is the user's
        if self.maximized.is_some_and(|before| before != maximized) {
            edits.push(maximized_write(self.section, maximized));
        }
        self.maximized = Some(maximized);
        // A close request stores at once; otherwise the rectangle must have held still
        let store = if closing {
            self.watcher.close(current)
        } else {
            // One arm per answer of the watcher
            match self.watcher.observe(std::time::Instant::now(), current) {
                crate::main_bounds::Watch::Store(bounds) => Some(bounds),
                // A frame is wanted when the quiet period would be over
                crate::main_bounds::Watch::Wait(delay) => {
                    ctx.request_repaint_after(delay);
                    None
                }
                crate::main_bounds::Watch::Idle => None,
            }
        };
        // Each part is its own edit; the settings feature debounces the save
        if let Some(bounds) = store {
            edits.extend(window_writes(self.section, &bounds));
        }
        // The shell applies a window's intents at the start of its next frame, and an idle app has none coming
        if !edits.is_empty() {
            sx_ui_kit::repaint::for_intent(ctx);
        }
        // Each edit is one `settings.set`
        for (path, value) in edits {
            cx.intents.push(Intent::Run(
                sx_kernel::Request::new("settings.set", sx_contracts::origin::Origin::Ui)
                    .params(json!({ "section": "application", "path": path, "value": value })),
            ));
        }
    }
}

impl WindowContent for RememberedWindow {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>) {
        self.inner.show(ui, cx);
        self.remember(ui.ctx(), cx);
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let wish = self.inner.wants_open(view);
        // A new request to open: the next OS window reads the state again
        if wish == Some(true) {
            *self.created_with.borrow_mut() = None;
        }
        wish
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        self.inner.configure(builder)
    }

    fn configure_with(&self, builder: ViewportBuilder, view: &ReadView) -> ViewportBuilder {
        let mut builder = self.inner.configure_with(builder, view);
        // The state is read once per opening and then kept, whatever the document says later
        let mut created_with = self.created_with.borrow_mut();
        // The first window of this opening reads the document
        if created_with.is_none() {
            // Without settings, or with the switch off, the window is made as the shell makes it
            let saved = application_of(view)
                .and_then(|application| saved_window(&application, self.section))
                .map(|saved| start_window(&saved, self.on_display.as_ref()));
            *created_with = Some(saved.unwrap_or(SavedWindow {
                size: None,
                location: None,
                maximized: false,
            }));
        }
        let saved = created_with.as_ref();
        // The saved size, place and maximised flag, each only when there is one
        if let Some((width, height)) = saved.and_then(|s| s.size) {
            builder = builder.with_inner_size([width as f32, height as f32]);
        }
        // The place only when it is on a display
        if let Some((x, y)) = saved.and_then(|s| s.location) {
            builder = builder.with_position([x as f32, y as f32]);
        }
        // A window that was maximised opens maximised
        if saved.is_some_and(|s| s.maximized) {
            builder = builder.with_maximized(true);
        }
        builder
    }
}
