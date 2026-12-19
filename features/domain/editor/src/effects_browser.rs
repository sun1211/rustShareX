//! The effect browser of the editor: groups, search, the parameter dialog with a debounced latest-wins preview and the
//! context menu (Original: `EffectBrowserPanel` / `EffectParametersDialog`).
//!
//! Ported from: `$TS packages/ui-dom/src/editor/effects/{effects-browser.tsx,effect-parameters.tsx}`.
//!
//! The preview runs on a small keyed worker of this crate (one thread, newest request per key wins, a superseded
//! request is cancelled through its `EffectContext`), not on the kernel `JobManager`: a window has no engine access.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sx_color::Rgba;
use sx_editor_core::{
    BrowserGroup, BrowserGroupId, EditorCore, EditorTool, OPERATION_EFFECTS, build_effect_browser,
    push_recent, remove_recent, searchable_effect_count, toggle_favorite,
};
use sx_effects::{
    EffectContext, EffectParam, ExecutionMode, ParamKind, apply_effect, color_to_value, default_of,
    default_values, effect_catalog, has_parameters,
};
use sx_raster::RgbaImage;
use sx_sharex_json::{Object, Value};

use crate::operations::OperationId;

/// The pause after the last parameter change before the preview is computed.
pub const PREVIEW_DELAY_MS: u64 = 250;

/// The notice of an applied effect.
const APPLIED_NOTICE: &str = "Image effect applied.";

/// What choosing an item of the browser did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// It is one of the editor's own operations: the host starts it.
    Operation(OperationId),
    /// The Crop tool was selected.
    CropTool,
    /// The parameter dialog opened.
    Dialog,
    /// The effect was applied at once; the notice to show.
    Applied(String),
    /// Nothing happened (no picture, unknown effect or failed run).
    Ignored,
}

/// The open parameter dialog.
#[derive(Debug, Clone)]
pub struct EffectDialog {
    /// The effect being edited.
    pub effect_id: String,
    /// Its shown name.
    pub name: String,
    /// The current values by parameter key.
    pub values: Object,
    /// When the last change happened and no preview has been requested for it yet.
    changed_at: Option<Instant>,
}

/// A result of the preview worker.
struct Done {
    key: String,
    generation: u64,
    image: RgbaImage,
}

/// A request to the preview worker.
struct Job {
    key: String,
    generation: u64,
    image: RgbaImage,
    effect_id: String,
    values: Object,
    context: EffectContext,
}

/// The newest generation per key and the context that cancels it.
type Slots = Arc<Mutex<HashMap<String, (u64, EffectContext)>>>;

/// What the thread takes when it starts: the way requests come in and results go out.
struct Pending {
    job_rx: Receiver<Job>,
    done_tx: Sender<Done>,
}

/// A keyed worker where only the newest request of a key delivers a result. Its thread starts with the first request, so an editor
/// nobody has used holds no thread (plan v6 card C4).
pub struct PreviewWorker {
    jobs: Sender<Job>,
    done: Receiver<Done>,
    slots: Slots,
    /// The ends the thread will own; `None` once it started.
    pending: Mutex<Option<Pending>>,
}

impl Default for PreviewWorker {
    fn default() -> Self {
        let (jobs, job_rx) = channel::<Job>();
        let (done_tx, done) = channel::<Done>();
        Self {
            jobs,
            done,
            slots: Arc::default(),
            pending: Mutex::new(Some(Pending { job_rx, done_tx })),
        }
    }
}

impl PreviewWorker {
    /// Starts the thread when it has not started yet.
    fn ensure_thread(&self) {
        // Only the first request starts it; a poisoned lock leaves the worker without a thread, as a failed spawn does
        let Some(Pending { job_rx, done_tx }) =
            self.pending.lock().ok().and_then(|mut pending| pending.take())
        else {
            // It is running already
            return;
        };
        let worker_slots = Arc::clone(&self.slots);
        // The thread ends when the sender is dropped; a failed spawn leaves a worker that never answers
        let _ = std::thread::Builder::new()
            .name("editor-effect-preview".to_owned())
            .spawn(move || {
                // One request after the other
                while let Ok(job) = job_rx.recv() {
                    // A superseded request is skipped without running
                    if !is_current(&worker_slots, &job.key, job.generation) {
                        continue;
                    }
                    let result = apply_effect(
                        effect_catalog(),
                        &job.effect_id,
                        &job.image,
                        Some(&job.values),
                        &job.context,
                    );
                    // Only a finished, not cancelled run answers
                    if let Ok(Some(image)) = result {
                        let _ = done_tx.send(Done {
                            key: job.key,
                            generation: job.generation,
                            image,
                        });
                    }
                }
            });
    }
}

/// Whether `generation` is still the newest of `key`.
fn is_current(slots: &Slots, key: &str, generation: u64) -> bool {
    // A poisoned lock counts as superseded
    slots
        .lock()
        .ok()
        .is_some_and(|map| map.get(key).is_some_and(|(newest, _)| *newest == generation))
}

impl PreviewWorker {
    /// Requests the effect on a copy of `image`; the previous request of the key is cancelled.
    pub fn submit(&self, key: &str, image: &RgbaImage, effect_id: &str, values: &Object) {
        let context = EffectContext::new(true);
        let generation = {
            // Without the lock nothing can be tracked
            let Ok(mut map) = self.slots.lock() else {
                return;
            };
            let next = map.get(key).map_or(1, |(old, previous)| {
                previous.cancel();
                old + 1
            });
            map.insert(key.to_owned(), (next, context.clone()));
            next
        };
        // The first request starts the thread that will read it
        self.ensure_thread();
        let _ = self.jobs.send(Job {
            key: key.to_owned(),
            generation,
            image: image.clone(),
            effect_id: effect_id.to_owned(),
            values: values.clone(),
            context,
        });
    }

    /// Drops the pending request of a key: its result will not arrive.
    pub fn cancel(&self, key: &str) {
        // Bumping the generation makes every earlier result stale
        let Ok(mut map) = self.slots.lock() else {
            return;
        };
        // Only a key that was submitted has a request to drop
        if let Some((generation, context)) = map.get_mut(key) {
            context.cancel();
            *generation += 1;
        }
    }

    /// The newest result that arrived, if any (non-blocking).
    pub fn poll(&self) -> Option<(String, RgbaImage)> {
        let mut newest = None;
        // Everything queued; stale results are dropped
        while let Ok(done) = self.done.try_recv() {
            // Only the newest generation of its key counts
            if is_current(&self.slots, &done.key, done.generation) {
                newest = Some((done.key, done.image));
            }
        }
        newest
    }

    /// Waits for a current result up to `timeout`.
    pub fn wait(&self, timeout: Duration) -> Option<RgbaImage> {
        let deadline = Instant::now() + timeout;
        // Until a current result arrives or the time is up
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let done = self.done.recv_timeout(left).ok()?;
            // A superseded result is dropped and the wait goes on
            if is_current(&self.slots, &done.key, done.generation) {
                return Some(done.image);
            }
        }
    }
}

/// The browser's state: search text, parameter dialog, context menu and the preview.
#[derive(Default)]
pub struct EffectsBrowser {
    /// The search text.
    pub query: String,
    dialog: Option<EffectDialog>,
    menu: Option<(String, BrowserGroupId)>,
    preview: Option<RgbaImage>,
    version: u64,
    worker: PreviewWorker,
}

impl EffectsBrowser {
    /// The hint under the Recent header.
    pub const RECENT_HINT: &'static str = "Right-click an effect item to remove it from Recent.";
    /// The hint under the Favorites header.
    pub const FAVORITES_HINT: &'static str = "Right-click an effect item to add or remove it from Favorites.";

    /// The search box placeholder with the number of searchable effects.
    #[must_use]
    pub fn placeholder(&self) -> String {
        format!(
            "Search image effects... ({})",
            searchable_effect_count(effect_catalog())
        )
    }

    /// The groups for the current search.
    #[must_use]
    pub fn groups(&self, core: &EditorCore) -> Vec<BrowserGroup> {
        let options = core.tool_options();
        build_effect_browser(
            effect_catalog(),
            &options.recent_effects,
            &options.favorite_effects,
            &self.query,
        )
    }

    /// Items need a picture.
    #[must_use]
    pub fn items_enabled(&self, core: &EditorCore) -> bool {
        core.source_image().is_some()
    }

    /// The open parameter dialog.
    #[must_use]
    pub const fn dialog(&self) -> Option<&EffectDialog> {
        self.dialog.as_ref()
    }

    /// Counts the previews taken in, so a host knows when to upload a new texture.
    #[must_use]
    pub const fn preview_version(&self) -> u64 {
        self.version
    }

    /// The latest preview picture of the open dialog.
    #[must_use]
    pub const fn preview(&self) -> Option<&RgbaImage> {
        self.preview.as_ref()
    }

    /// An item was chosen.
    pub fn choose(&mut self, core: &mut EditorCore, id: &str) -> Choice {
        self.menu = None;
        // Without a picture there is nothing to do
        if core.source_image().is_none() {
            return Choice::Ignored;
        }
        // The editor's own operations are handed to the host
        if let Some((_, key)) = OPERATION_EFFECTS
            .iter()
            .find(|(effect, _)| effect.eq_ignore_ascii_case(id))
        {
            // Crop is a tool, the others are operations
            if *key == "crop-tool" {
                core.set_active_tool(EditorTool::Crop);
                return Choice::CropTool;
            }
            return OperationId::from_key(key).map_or(Choice::Ignored, Choice::Operation);
        }
        // An unknown effect cannot run
        let Some(effect) = effect_catalog().get(id) else {
            return Choice::Ignored;
        };
        let values = default_values(effect.parameters());
        // Effects with a panel open it, the others run with their defaults
        if effect.execution_mode() == ExecutionMode::Previewable && has_parameters(effect.parameters()) {
            self.dialog = Some(EffectDialog {
                effect_id: effect.id().to_owned(),
                name: effect.name().to_owned(),
                values,
                changed_at: None,
            });
            self.preview = None;
            // Crop is a tool: nothing else to do
            return Choice::Dialog;
        }
        Self::commit(core, effect.id(), &values).map_or(Choice::Ignored, Choice::Applied)
    }

    /// Runs the effect on the editor; the notice and the Recent entry only follow a success.
    fn commit(core: &mut EditorCore, id: &str, values: &Object) -> Option<String> {
        // A failed run changes nothing
        if !core.apply_effect_by_id(id, values) {
            return None;
        }
        let recent = push_recent(&core.tool_options().recent_effects, id);
        core.change_effect_lists(Some(recent), None);
        Some(APPLIED_NOTICE.to_owned())
    }

    /// A parameter of the dialog changed at `now`; the preview follows after the pause.
    pub fn set_param(&mut self, key: &str, value: Value, now: Instant) {
        // Only an open dialog has parameters
        if let Some(dialog) = self.dialog.as_mut() {
            dialog.values.insert(key, value);
            dialog.changed_at = Some(now);
        }
    }

    /// Requests the preview once the pause has passed and takes in a finished one.
    pub fn tick(&mut self, core: &EditorCore, now: Instant) {
        // Collect a finished preview first
        if let Some((_, image)) = self.worker.poll() {
            self.preview = Some(image);
            self.version += 1;
        }
        // No open dialog: nothing to preview
        let Some(dialog) = self.dialog.as_mut() else {
            // Leave the preview as it is
            return;
        };
        // Wait for the pause after the last change
        let due = dialog
            .changed_at
            .is_some_and(|at| now.saturating_duration_since(at) >= Duration::from_millis(PREVIEW_DELAY_MS));
        // Not due yet: wait for the pause
        if !due {
            // Try again on a later frame
            return;
        }
        dialog.changed_at = None;
        // The preview works on a copy of the picture; the editor is not touched
        if let Some(image) = core.source_image() {
            self.worker
                .submit("preview", image, &dialog.effect_id, &dialog.values);
        }
    }

    /// Waits for the preview (tests and hosts without a frame loop).
    pub fn wait_preview(&mut self, timeout: Duration) -> Option<RgbaImage> {
        let image = self.worker.wait(timeout)?;
        self.preview = Some(image.clone());
        self.version += 1;
        Some(image)
    }

    /// Whether a change is waiting for its pause or a request is still running (the UI keeps repainting).
    #[must_use]
    pub fn is_busy(&self) -> bool {
        self.dialog.is_some()
    }

    /// Apply: runs the effect with the dialog's values and closes it; answers the notice on success.
    pub fn apply(&mut self, core: &mut EditorCore) -> Option<String> {
        let dialog = self.dialog.take()?;
        self.worker.cancel("preview");
        self.clear_preview();
        Self::commit(core, &dialog.effect_id, &dialog.values)
    }

    /// Cancel: closes the dialog and clears the preview.
    pub fn cancel(&mut self) {
        self.worker.cancel("preview");
        self.dialog = None;
        self.clear_preview();
    }

    /// Drops the preview picture (the host shows the editor's own again).
    fn clear_preview(&mut self) {
        // Only a shown preview needs the host to react
        if self.preview.take().is_some() {
            self.version += 1;
        }
    }

    /// Opens the context menu of an item.
    pub fn open_menu(&mut self, id: &str, group: BrowserGroupId) {
        self.menu = Some((id.to_owned(), group));
    }

    /// The open context menu's item.
    #[must_use]
    pub fn menu(&self) -> Option<&(String, BrowserGroupId)> {
        self.menu.as_ref()
    }

    /// Closes the context menu.
    pub fn close_menu(&mut self) {
        self.menu = None;
    }

    /// The entries of the open menu: the favourite toggle, and in Recent also its removal.
    #[must_use]
    pub fn menu_labels(&self, core: &EditorCore) -> Vec<String> {
        // No menu, no entries
        let Some((id, group)) = self.menu.as_ref() else {
            return Vec::new();
        };
        context_entries(&core.tool_options().favorite_effects, id, *group)
            .into_iter()
            .map(|(_, label)| label)
            .collect()
    }

    /// The favourite entry of the menu.
    pub fn menu_favorite(&mut self, core: &mut EditorCore) {
        // Take the menu so it closes either way
        if let Some((id, _)) = self.menu.take() {
            let favorites = toggle_favorite(&core.tool_options().favorite_effects, &id);
            core.change_effect_lists(None, Some(favorites));
        }
    }

    /// The remove-from-Recent entry of the menu.
    pub fn menu_remove_recent(&mut self, core: &mut EditorCore) {
        // Take the menu so it closes either way
        if let Some((id, _)) = self.menu.take() {
            let recent = remove_recent(&core.tool_options().recent_effects, &id);
            core.change_effect_lists(Some(recent), None);
        }
    }
}

/// The context menu of an item as `(entry id, label)`: the favourite toggle, and in Recent also its removal.
#[must_use]
pub fn context_entries(favorites: &[String], id: &str, group: BrowserGroupId) -> Vec<(&'static str, String)> {
    let is_favorite = favorites.iter().any(|f| f.eq_ignore_ascii_case(id));
    let mut entries = vec![("fx-menu-favorite", favorite_label(is_favorite).to_owned())];
    // Only the Recent group can drop an entry
    if group == BrowserGroupId::Recent {
        entries.push(("fx-menu-remove-recent", "Remove from Recent".to_owned()));
    }
    entries
}

/// The text of the favourite entry.
#[must_use]
pub const fn favorite_label(is_favorite: bool) -> &'static str {
    // The entry names what it will do
    if is_favorite {
        "Remove from Favorites"
    } else {
        "Add to Favorites"
    }
}

/// One row of the parameter dialog.
#[derive(Debug, Clone, PartialEq)]
pub enum ParamRow {
    /// A slider (integer or float).
    Slider {
        /// Value key.
        key: String,
        /// Label.
        label: String,
        /// Lowest value.
        min: f64,
        /// Highest value.
        max: f64,
        /// Step.
        step: f64,
        /// Current value.
        value: f64,
    },
    /// A switch.
    Switch {
        /// Value key.
        key: String,
        /// Label.
        label: String,
        /// Current value.
        value: bool,
    },
    /// A choice among members.
    Select {
        /// Value key.
        key: String,
        /// Label.
        label: String,
        /// `(label, stored value)` pairs.
        options: Vec<(String, String)>,
        /// Selected index.
        selected: Option<usize>,
    },
    /// A colour as hex text.
    Color {
        /// Value key.
        key: String,
        /// Label.
        label: String,
        /// `#rrggbbaa`.
        hex: String,
    },
    /// A number field.
    Number {
        /// Value key.
        key: String,
        /// Label.
        label: String,
        /// Lowest value.
        min: f64,
        /// Highest value.
        max: f64,
        /// Step.
        step: f64,
        /// Current value.
        value: f64,
    },
    /// A text field (text and file path).
    Text {
        /// Value key.
        key: String,
        /// Label.
        label: String,
        /// Current text.
        value: String,
    },
    /// A legacy kind the editor does not edit.
    Hidden,
}

impl ParamRow {
    /// A name of the row kind (tests and ids).
    #[must_use]
    pub const fn kind_name(&self) -> &'static str {
        // One name per row kind
        match self {
            Self::Slider { .. } => "slider",
            Self::Switch { .. } => "switch",
            Self::Select { .. } => "select",
            Self::Color { .. } => "color",
            Self::Number { .. } => "number",
            Self::Text { .. } => "text",
            Self::Hidden => "hidden",
        }
    }
}

/// The rows of a parameter schema with the current values.
#[must_use]
pub fn parameter_rows(params: &[EffectParam], values: &Object) -> Vec<ParamRow> {
    params.iter().map(|p| row_of(p, values)).collect()
}

/// The current value of a parameter (its default when unset).
fn current(param: &EffectParam, values: &Object) -> Value {
    values
        .get(&param.key)
        .cloned()
        .unwrap_or_else(|| default_of(param))
}

/// The hex text of a `{r,g,b,a}` colour value.
fn color_hex(value: &Value) -> String {
    let channel = |name: &str| -> u8 {
        value
            .as_object()
            .and_then(|o| o.get(name))
            .and_then(Value::as_f64)
            .map_or(0, |n| n.clamp(0.0, 255.0) as u8)
    };
    crate::colors::format_hex(crate::colors::Rgba {
        r: channel("r"),
        g: channel("g"),
        b: channel("b"),
        a: channel("a"),
    })
}

/// The colour value of hex text (`None` when it does not parse).
#[must_use]
pub fn color_value(hex: &str) -> Option<Value> {
    crate::colors::parse_hex(hex).map(|c| {
        color_to_value(Rgba {
            r: c.r,
            g: c.g,
            b: c.b,
            a: c.a,
        })
    })
}

/// The row of one parameter.
fn row_of(param: &EffectParam, values: &Object) -> ParamRow {
    let value = current(param, values);
    let key = param.key.clone();
    let label = param.label.clone();
    // One control per parameter kind
    match &param.kind {
        ParamKind::IntSlider(s) => ParamRow::Slider {
            key,
            label,
            min: s.minimum,
            max: s.maximum,
            step: 1.0,
            value: value.as_f64().unwrap_or(s.default_value),
        },
        ParamKind::FloatSlider(s) => ParamRow::Slider {
            key,
            label,
            min: s.minimum,
            max: s.maximum,
            // Fine steps, but never below 0.01
            step: s.tick_frequency.max(0.01),
            value: value.as_f64().unwrap_or(s.default_value),
        },
        ParamKind::Bool { default_value } => ParamRow::Switch {
            key,
            label,
            value: value.as_bool().unwrap_or(*default_value),
        },
        ParamKind::Enum {
            options,
            default_index,
        } => ParamRow::Select {
            key,
            label,
            options: options
                .iter()
                .map(|o| (o.label.clone(), o.value.clone()))
                .collect(),
            selected: options
                .iter()
                .position(|o| Some(o.value.as_str()) == value.as_str())
                .or(Some(*default_index)),
        },
        ParamKind::Color { .. } => ParamRow::Color {
            key,
            label,
            hex: color_hex(&value),
        },
        ParamKind::IntNumeric(n) | ParamKind::DoubleNumeric(n) => ParamRow::Number {
            key,
            label,
            min: n.minimum,
            max: n.maximum,
            step: n.increment,
            value: value.as_f64().unwrap_or(n.default_value),
        },
        ParamKind::Text { default_value } | ParamKind::FilePath { default_value, .. } => ParamRow::Text {
            key,
            label,
            value: value.as_str().unwrap_or(default_value).to_owned(),
        },
        ParamKind::Legacy { .. } => ParamRow::Hidden,
    }
}
