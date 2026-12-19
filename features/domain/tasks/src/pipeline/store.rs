//! The pipeline handle: settings, hooks, the pixels of running tasks and the platform pieces the steps use.

use crate::pipeline::settings::PipelineSettings;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use sx_contracts::flags::{AfterCaptureTasks, AfterUploadTasks};
use sx_contracts::ids::TaskId;
use sx_name_pattern::FileNameResult;
use sx_pipeline_plan::QuickTaskInfo;
use sx_platform::clipboard::Clipboard;
use sx_platform::fs::{FileSystem, Paths};
use sx_platform::launcher::Launcher;
use sx_platform::time::Clock;
use sx_raster::RgbaImage;

/// Why a hook did not do its work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HookError {
    /// Nobody provides this work yet: the step is skipped and the task goes on.
    Unavailable,
    /// The work failed with this text.
    Failed(String),
}

/// The work other features own (effects, pin, print, OCR, external programs, analysis). Every method defaults to
/// "unavailable", so a missing feature skips its step instead of failing the task.
pub trait PipelineHooks: Send + Sync {
    /// Beautifies the image.
    fn beautify(&self, _image: &RgbaImage) -> Result<RgbaImage, HookError> {
        Err(HookError::Unavailable)
    }
    /// Applies the image effects of `preset` (a stored `{Name, Effects}` object; `None` leaves the picture as it is); `None`
    /// back means the effects left nothing.
    fn effects(
        &self,
        _image: &RgbaImage,
        _preset: Option<&serde_json::Value>,
    ) -> Result<Option<RgbaImage>, HookError> {
        Err(HookError::Unavailable)
    }
    /// The effects window left preset `index` selected: the caller keeps it as `SelectedImageEffectPreset`.
    fn effect_preset_selected(&self, _index: usize) {}
    /// Pins the image to the screen.
    fn pin(&self, _image: &RgbaImage) -> Result<(), HookError> {
        Err(HookError::Unavailable)
    }
    /// Sends the image to the printer.
    fn print(&self, _image: &RgbaImage) -> Result<(), HookError> {
        Err(HookError::Unavailable)
    }
    /// Runs the active external programs on the file; the file's new path, `None` when it vanished.
    fn run_actions(&self, _path: &str) -> Result<Option<String>, HookError> {
        Err(HookError::Unavailable)
    }
    /// Opens Analyze image on the picture (flow 06 §7.4: the PNG image, not the saved file); `file_path` is the saved file
    /// when there is one.
    fn analyze(&self, _image: &RgbaImage, _file_path: Option<&str>) -> Result<(), HookError> {
        Err(HookError::Unavailable)
    }
    /// Scans the saved image file for a QR code.
    fn scan_qr(&self, _path: &str) -> Result<(), HookError> {
        Err(HookError::Unavailable)
    }
    /// Recognises the text of the image; `file_path` is the saved file, so the text can be written beside it.
    fn ocr(&self, _image: &RgbaImage, _file_path: Option<&str>) -> Result<(), HookError> {
        Err(HookError::Unavailable)
    }
}

/// Hooks that provide nothing.
struct NoHooks;

impl PipelineHooks for NoHooks {}

/// The encoded picture a task keeps between the encode step and the save steps.
#[derive(Clone)]
pub(crate) struct Encoded {
    /// The file bytes.
    pub bytes: Arc<Vec<u8>>,
    /// The file name with the extension of the final format.
    pub name: String,
}

/// What the pipeline holds for one running task.
#[derive(Clone)]
pub(crate) struct Slot {
    /// The current pixels; `None` once a failed task let them go (its saved file and its encoded picture are what is left, and
    /// `pixels` rebuilds them from the encoded picture when a step asks, plan v6 card L3).
    pub image: Option<Arc<RgbaImage>>,
    /// The editor's result, taken by the annotate step.
    pub edited: Option<Arc<RgbaImage>>,
    /// The encoded picture, once the encode step ran.
    pub encoded: Option<Encoded>,
    /// Title and process of the captured window, when the capture was a window.
    pub window: Option<(String, String)>,
}

/// What one run changed of the settings: only this task sees it (`$TS` `runImageTask` writes it into the task's own
/// settings copy, never into the defaults).
#[derive(Clone, Debug, Default)]
struct RunChanges {
    /// The after-upload flags chosen in the quick task menu or the after-capture window.
    after_upload: Option<u32>,
    /// The file name the user typed in the after-capture window (only when it differs from the generated one).
    file_name: Option<String>,
    /// The image destination (`kind:Name`) the after-capture window's Destinations tab picked, only when it changed.
    destination: Option<String>,
    /// The link the upload copied to the clipboard before it ended (`EarlyCopyURL`), so a failed task can take it off again.
    early_url: Option<String>,
}

/// The `%i` counter of the file names: the number the last name used, and the number the application settings were last
/// told (or gave).
#[derive(Clone, Copy, Debug, Default)]
struct NameCounter {
    /// The number the last generated name used; the next name is numbered from it.
    used: i64,
    /// The number the settings document holds as far as the pipeline knows (sent to it, or read from it).
    saved: i64,
}

/// Turns the text of a folder setting into the folder (original `FileHelpers.GetAbsolutePath`).
pub type FolderResolver = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// The shared pipeline handle.
pub struct Pipeline {
    settings: RwLock<PipelineSettings>,
    hooks: RwLock<Arc<dyn PipelineHooks>>,
    slots: Mutex<HashMap<u64, Slot>>,
    run_flags: Mutex<HashMap<u64, u32>>,
    // The effective task settings of each task's own run, as the capture handed them over
    run_settings: Mutex<HashMap<u64, serde_json::Value>>,
    run_changes: Mutex<HashMap<u64, RunChanges>>,
    // The uniform [0, 1) numbers of the random effect pick
    random: Mutex<Box<dyn FnMut() -> f64 + Send>>,
    presets: RwLock<Vec<QuickTaskInfo>>,
    // Expands the `%Variables%` of a folder setting and anchors a relative one (the host knows the folders and the environment)
    folder_resolver: RwLock<FolderResolver>,
    upload_settings: RwLock<Option<Arc<crate::pipeline::upload::UploadPipeline>>>,
    enabled: AtomicBool,
    upload: AtomicBool,
    counter: Mutex<NameCounter>,
    pub(crate) fs: Arc<dyn FileSystem>,
    pub(crate) clipboard: Arc<dyn Clipboard>,
    pub(crate) launcher: Arc<dyn Launcher>,
    pub(crate) clock: Arc<dyn Clock>,
    paths: Arc<dyn Paths>,
}

/// The default random source: xorshift64 seeded from the clock (a pick of an effect needs spread, not secrecy).
fn clock_random(seed: u64) -> Box<dyn FnMut() -> f64 + Send> {
    // The state must never be 0
    let mut state = seed | 1;
    Box::new(move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        // The top 53 bits fill the mantissa of a double: a number in [0, 1)
        (state >> 11) as f64 / (1_u64 << 53) as f64
    })
}

impl Pipeline {
    /// A pipeline without hooks, on these platform pieces.
    pub(crate) fn new(
        fs: Arc<dyn FileSystem>,
        clipboard: Arc<dyn Clipboard>,
        launcher: Arc<dyn Launcher>,
        clock: Arc<dyn Clock>,
        paths: Arc<dyn Paths>,
    ) -> Self {
        Self {
            settings: RwLock::new(PipelineSettings::default()),
            hooks: RwLock::new(Arc::new(NoHooks)),
            slots: Mutex::new(HashMap::new()),
            run_flags: Mutex::new(HashMap::new()),
            run_settings: Mutex::new(HashMap::new()),
            run_changes: Mutex::new(HashMap::new()),
            random: Mutex::new(clock_random(clock.now_ms())),
            presets: RwLock::new(Vec::new()),
            // Without a host the folder is used as written
            folder_resolver: RwLock::new(Arc::new(str::to_owned)),
            upload_settings: RwLock::new(None),
            enabled: AtomicBool::new(false),
            upload: AtomicBool::new(false),
            counter: Mutex::new(NameCounter::default()),
            fs,
            clipboard,
            launcher,
            clock,
            paths,
        }
    }

    /// Replaces how a folder setting becomes a folder: `%MyDocuments%` and the like are expanded and a relative path starts at
    /// the application's folder.
    pub fn set_folder_resolver(&self, resolver: FolderResolver) {
        *self
            .folder_resolver
            .write()
            .unwrap_or_else(PoisonError::into_inner) = resolver;
    }

    /// The folder a folder setting names.
    pub fn resolve_folder(&self, text: &str) -> String {
        // The resolver is cloned out so it runs without the lock
        let resolver = Arc::clone(
            &self
                .folder_resolver
                .read()
                .unwrap_or_else(PoisonError::into_inner),
        );
        resolver(text)
    }

    /// Replaces the source of the numbers the random effect pick draws (a test fixes them).
    pub fn set_random(&self, source: Box<dyn FnMut() -> f64 + Send>) {
        *self.random.lock().unwrap_or_else(PoisonError::into_inner) = source;
    }

    /// The next number of the random source, in [0, 1).
    pub(crate) fn next_random(&self) -> f64 {
        (self.random.lock().unwrap_or_else(PoisonError::into_inner))()
    }

    /// Replaces the settings; tasks planned later see them.
    pub fn configure(&self, settings: PipelineSettings) {
        *self.settings.write().unwrap_or_else(PoisonError::into_inner) = settings;
    }

    /// A copy of the settings.
    pub fn settings(&self) -> PipelineSettings {
        self.settings
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Installs the hooks and turns the pipeline on.
    pub(crate) fn enable(&self, hooks: Arc<dyn PipelineHooks>) {
        *self.hooks.write().unwrap_or_else(PoisonError::into_inner) = hooks;
        self.enabled.store(true, Ordering::Release);
    }

    /// True once the executors are registered.
    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Acquire)
    }

    /// Turns the upload step on: planners append it to the plans of tasks that upload.
    pub(crate) fn enable_upload(&self) {
        self.upload.store(true, Ordering::Release);
    }

    /// True once the upload step is registered.
    pub(crate) fn upload_enabled(&self) -> bool {
        self.upload.load(Ordering::Acquire)
    }

    /// The hooks.
    pub(crate) fn hooks(&self) -> Arc<dyn PipelineHooks> {
        Arc::clone(&self.hooks.read().unwrap_or_else(PoisonError::into_inner))
    }

    fn slots(&self) -> MutexGuard<'_, HashMap<u64, Slot>> {
        self.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Holds the pixels of a captured task.
    pub fn put_image(&self, task: TaskId, image: RgbaImage) {
        self.slots().insert(
            task.0,
            Slot {
                image: Some(Arc::new(image)),
                edited: None,
                encoded: None,
                window: None,
            },
        );
    }

    /// The window a capture shows: it names the file.
    pub fn put_window(&self, task: TaskId, title: Option<String>, process: Option<String>) {
        // Only a capture of a window has a title or a process
        if title.is_none() && process.is_none() {
            return;
        }
        // Without pixels there is no task to name
        if let Some(slot) = self.slots().get_mut(&task.0) {
            slot.window = Some((title.unwrap_or_default(), process.unwrap_or_default()));
        }
    }

    /// The editor's result for the annotate step of `task`.
    pub fn put_edited(&self, task: TaskId, image: RgbaImage) {
        // Without pixels there is no task to edit.
        if let Some(slot) = self.slots().get_mut(&task.0) {
            slot.edited = Some(Arc::new(image));
        }
    }

    /// The picture the task currently holds (the capture, or what the steps made of it); rebuilt from the encoded picture when
    /// the task let its pixels go.
    pub fn task_image(&self, task: TaskId) -> Option<Arc<RgbaImage>> {
        self.pixels(task)
    }

    /// How many bytes of raw pixels the tasks hold (the picture and the editor's result of each).
    pub fn held_bytes(&self) -> usize {
        self.slots()
            .values()
            .map(|slot| {
                // Each slot may hold two pictures; a slot that let go holds none
                [slot.image.as_ref(), slot.edited.as_ref()]
                    .into_iter()
                    .flatten()
                    .map(|image| image.data().len())
                    .sum::<usize>()
            })
            .sum()
    }

    /// Lets the raw pixels of `task` go once its picture is saved and encoded: what is left (the encoded picture, the file) is
    /// enough for a retry, which rebuilds the pixels on demand. A task without an encoded picture keeps its pixels, because
    /// they are all there is. Returns whether the pixels were let go.
    pub fn drop_pixels(&self, task: TaskId) -> bool {
        let mut slots = self.slots();
        // Only a task that holds pixels has any to drop
        let Some(slot) = slots.get_mut(&task.0) else {
            return false;
        };
        // Without the encoded picture nothing could rebuild them
        if slot.encoded.is_none() {
            return false;
        }
        slot.image = None;
        slot.edited = None;
        true
    }

    /// Frees what a finished or removed task held.
    pub fn release(&self, task: TaskId) {
        self.slots().remove(&task.0);
        self.run_flags
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&task.0);
        self.run_settings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&task.0);
        self.run_changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&task.0);
        // A task removed while its window was open leaves no preview picture behind (a missing file is no error)
        self.remove_preview(task);
    }

    /// Remembers the effective task settings of one task's own run (a workflow's sections, the defaults for the rest).
    pub fn put_task_settings(&self, task: TaskId, own: &serde_json::Value) {
        self.run_settings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(task.0, own.clone());
    }

    /// The effective settings the run of `task` brought (a workflow's sections), none for a task that brought none.
    pub(crate) fn task_settings_of(&self, task: TaskId) -> Option<serde_json::Value> {
        self.run_settings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&task.0)
            .cloned()
    }

    /// The settings `task` runs with: the global ones with the members its own run named on top (ADR 0023); the global ones
    /// for a task that brought none. Read when a step needs them, so what the task did not name stays current.
    pub fn settings_for(&self, task: TaskId) -> PipelineSettings {
        let own = self
            .run_settings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&task.0)
            .cloned();
        match own {
            Some(own) => crate::pipeline::upload::overlay_task_settings(&self.settings(), &own),
            // A task that follows the settings document
            None => self.settings(),
        }
    }

    /// Remembers the after-capture flags (bit mask) chosen for one task's run.
    pub fn put_flags(&self, task: TaskId, bits: u32) {
        self.run_flags
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(task.0, bits);
    }

    /// The after-capture flags `task`'s own run chose (a capture, or a task whose questions changed them); `None` for a
    /// task that follows the settings, like a file the user asked to upload.
    pub(crate) fn run_flags_for(&self, task: TaskId) -> Option<AfterCaptureTasks> {
        self.run_flags
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&task.0)
            .copied()
            .map(AfterCaptureTasks::from_bits_truncate)
    }

    /// The after-capture flags of `task`: its own run's, else the global settings'.
    pub fn flags_for(&self, task: TaskId) -> AfterCaptureTasks {
        // A task without flags of its own follows the global settings.
        self.run_flags_for(task)
            .unwrap_or_else(|| self.settings().flags())
    }

    /// The quick task presets of the application settings, in their stored order (separators included).
    pub fn quick_task_presets(&self) -> Vec<QuickTaskInfo> {
        self.presets
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Replaces the quick task presets; the menu of the next capture lists them.
    pub fn set_quick_task_presets(&self, presets: Vec<QuickTaskInfo>) {
        *self.presets.write().unwrap_or_else(PoisonError::into_inner) = presets;
    }

    /// Remembers what the questions of one run changed: the after-upload flags (when it changed them), the file
    /// name the user typed (when it differs from the generated one) and the destination the user picked (when it
    /// differs from the one in use). Nothing of it reaches the settings.
    pub(crate) fn put_run_changes(
        &self,
        task: TaskId,
        after_upload: Option<AfterUploadTasks>,
        file_name: Option<String>,
        destination: Option<String>,
    ) {
        let mut changes = self.run_changes.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = changes.entry(task.0).or_default();
        // Only what the answer changed is replaced; an earlier answer's change stays
        if let Some(flags) = after_upload {
            entry.after_upload = Some(flags.bits());
        }
        // A name the user did not change leaves the pattern in charge
        if file_name.is_some() {
            entry.file_name = file_name;
        }
        // A destination the user did not change leaves the settings in charge
        if destination.is_some() {
            entry.destination = destination;
        }
    }

    /// The image destination (`kind:Name`) the user picked for this run, `None` when the settings decide.
    pub(crate) fn destination_for(&self, task: TaskId) -> Option<String> {
        self.run_changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&task.0)
            .and_then(|c| c.destination.clone())
    }

    /// The after-upload flags this run chose, `None` when it follows the settings.
    pub fn after_upload_for(&self, task: TaskId) -> Option<AfterUploadTasks> {
        self.run_changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&task.0)
            .and_then(|c| c.after_upload)
            .map(AfterUploadTasks::from_bits_truncate)
    }

    /// Remembers the link the upload copied early, so the completion can take it off the clipboard when the task fails.
    pub(crate) fn put_early_url(&self, task: TaskId, url: &str) {
        self.run_changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(task.0)
            .or_default()
            .early_url = Some(url.to_owned());
    }

    /// Takes the link this run copied early, `None` when it copied none (the completion asks once per finish).
    pub(crate) fn take_early_url(&self, task: TaskId) -> Option<String> {
        self.run_changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_mut(&task.0)
            .and_then(|c| c.early_url.take())
    }

    /// The file name the user typed for this run, `None` when the name pattern decides.
    pub(crate) fn typed_name_for(&self, task: TaskId) -> Option<String> {
        self.run_changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&task.0)
            .and_then(|c| c.file_name.clone())
    }

    /// Keeps the upload step's settings, so the after-upload flags of the settings can be shown and followed.
    pub(crate) fn attach_upload(&self, upload: Arc<crate::pipeline::upload::UploadPipeline>) {
        *self
            .upload_settings
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Some(upload);
    }

    /// The upload step's settings handle (none while the upload step is not registered).
    pub(crate) fn upload_pipeline(&self) -> Option<Arc<crate::pipeline::upload::UploadPipeline>> {
        self.upload_settings
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The after-upload flags of the settings (none while the upload step is not registered).
    pub(crate) fn default_after_upload(&self, task: TaskId) -> AfterUploadTasks {
        self.upload_settings
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map_or_else(AfterUploadTasks::empty, |up| {
                let settings = up.settings();
                // The task's own run may name its after-upload tasks (a workflow's `AfterUploadJob`)
                let settings = self.task_settings_of(task).map_or(settings.clone(), |own| {
                    crate::pipeline::upload::overlay_upload_settings(&settings, &own)
                });
                AfterUploadTasks::from_bits_truncate(settings.after_upload)
            })
    }

    /// The folder of the pictures made for the windows: previews and toast thumbnails.
    pub(crate) fn preview_dir(&self) -> std::path::PathBuf {
        self.paths.temp().join("sharex-preview")
    }

    /// Where the after-capture window's preview picture of `task` is kept while the window is open (the whole picture:
    /// the preview menu copies this file; egui loads the downscaled copy of `preview_view_path`).
    pub(crate) fn preview_path(&self, task: TaskId) -> std::path::PathBuf {
        self.preview_dir().join(format!("capture-{}.png", task.0))
    }

    /// A copy of the task's slot.
    pub(crate) fn slot(&self, task: TaskId) -> Option<Slot> {
        self.slots().get(&task.0).cloned()
    }

    /// Changes the task's slot; false when the task holds nothing.
    pub(crate) fn update(&self, task: TaskId, f: impl FnOnce(&mut Slot)) -> bool {
        // Only a task that holds pixels has a slot to change.
        match self.slots().get_mut(&task.0) {
            Some(slot) => {
                f(slot);
                true
            }
            None => false,
        }
    }

    /// Builds one name from the stored `%i` counter (the last number used) and stores the number the name parser returns:
    /// the parser moves it on by one only when the pattern holds an increment token, so a pattern without one leaves the
    /// counter alone and a failed name does not use a number. The lock is held while the name is built, so two tasks never
    /// get the same number.
    /// Original: `TaskHelpers.GetFileName` (`AutoIncrementNumber` in, `NameParser.AutoIncrementNumber` back).
    pub(crate) fn name_with_counter(
        &self,
        build: impl FnOnce(i64) -> Result<FileNameResult, String>,
    ) -> Result<String, String> {
        let mut counter = self.counter.lock().unwrap_or_else(PoisonError::into_inner);
        let named = build(counter.used)?;
        // The parser's number is the new counter
        counter.used = named.auto_increment_number;
        Ok(named.file_name)
    }

    /// The stored `%i` counter (the last number used), without using the next number up.
    pub(crate) fn peek_counter(&self) -> i64 {
        self.counter.lock().unwrap_or_else(PoisonError::into_inner).used
    }

    /// The counter to write into the application settings, `None` while the settings already hold it. The caller sends it,
    /// so it is handed out once per change.
    pub(crate) fn counter_to_save(&self) -> Option<i64> {
        let mut counter = self.counter.lock().unwrap_or_else(PoisonError::into_inner);
        // Nothing moved since the settings last got or gave the number
        if counter.used == counter.saved {
            return None;
        }
        counter.saved = counter.used;
        Some(counter.used)
    }

    /// Takes the counter `number` the application settings hold, unless it is the one the pipeline itself just saved
    /// there (a name made since then is further on and must not be set back).
    pub(crate) fn follow_counter(&self, number: i64) {
        let mut counter = self.counter.lock().unwrap_or_else(PoisonError::into_inner);
        // Only a number that is not the saved one is a change made elsewhere (a load, a reset, an import, an edit)
        if counter.saved != number {
            *counter = NameCounter {
                used: number,
                saved: number,
            };
        }
    }
}

/// Moves the pixels of a captured blob into the store; a missing or undecodable blob leaves the task without pixels
/// (its steps then report the missing picture).
pub(crate) fn take_blob(pipe: &Pipeline, task: TaskId, blob: Option<Arc<sx_kernel::blobs::BlobData>>) {
    use sx_kernel::blobs::BlobData;
    // A capture without a blob keeps whatever pixels the store has.
    let Some(blob) = blob else {
        return;
    };
    // The pixels of the blob, by kind.
    let image = match blob.as_ref() {
        // Raw pixels are shared with the blob and the capture frame, not copied (plan v6 card L2): the picture is read-only
        // everywhere, and a step that changes it makes a new one.
        BlobData::Rgba { width, height, bytes } => {
            RgbaImage::from_shared(*width, *height, Arc::clone(bytes)).ok()
        }
        // An encoded file is decoded, honouring its orientation.
        BlobData::Encoded { bytes, .. } => sx_codecs::decode_image(bytes, true).ok(),
    };
    // Only a picture that could be read is stored.
    if let Some(image) = image {
        pipe.put_image(task, image);
    }
}
