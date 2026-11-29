//! The pipeline handle: settings, hooks, the pixels of running tasks and the platform pieces the steps use.

use crate::pipeline::settings::PipelineSettings;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::ids::TaskId;
use sx_platform::clipboard::Clipboard;
use sx_platform::fs::FileSystem;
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
    /// Applies the image effects; `None` means the effects left nothing.
    fn effects(&self, _image: &RgbaImage) -> Result<Option<RgbaImage>, HookError> {
        Err(HookError::Unavailable)
    }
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
    /// Analyses the image file.
    fn analyze(&self, _path: &str) -> Result<(), HookError> {
        Err(HookError::Unavailable)
    }
    /// Scans the image file for a QR code.
    fn scan_qr(&self, _path: &str) -> Result<(), HookError> {
        Err(HookError::Unavailable)
    }
    /// Recognises the text of the image.
    fn ocr(&self, _image: &RgbaImage) -> Result<(), HookError> {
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
    /// The current pixels.
    pub image: Arc<RgbaImage>,
    /// The editor's result, taken by the annotate step.
    pub edited: Option<Arc<RgbaImage>>,
    /// The encoded picture, once the encode step ran.
    pub encoded: Option<Encoded>,
    /// Title and process of the captured window, when the capture was a window.
    pub window: Option<(String, String)>,
}

/// The shared pipeline handle.
pub struct Pipeline {
    settings: RwLock<PipelineSettings>,
    hooks: RwLock<Arc<dyn PipelineHooks>>,
    slots: Mutex<HashMap<u64, Slot>>,
    run_flags: Mutex<HashMap<u64, u32>>,
    enabled: AtomicBool,
    upload: AtomicBool,
    counter: AtomicI64,
    pub(crate) fs: Arc<dyn FileSystem>,
    pub(crate) clipboard: Arc<dyn Clipboard>,
    pub(crate) launcher: Arc<dyn Launcher>,
    pub(crate) clock: Arc<dyn Clock>,
}

impl Pipeline {
    /// A pipeline without hooks, on these platform pieces.
    pub(crate) fn new(
        fs: Arc<dyn FileSystem>,
        clipboard: Arc<dyn Clipboard>,
        launcher: Arc<dyn Launcher>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            settings: RwLock::new(PipelineSettings::default()),
            hooks: RwLock::new(Arc::new(NoHooks)),
            slots: Mutex::new(HashMap::new()),
            run_flags: Mutex::new(HashMap::new()),
            enabled: AtomicBool::new(false),
            upload: AtomicBool::new(false),
            counter: AtomicI64::new(0),
            fs,
            clipboard,
            launcher,
            clock,
        }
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
                image: Arc::new(image),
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

    /// The picture the task currently holds (the capture, or what the steps made of it).
    pub fn task_image(&self, task: TaskId) -> Option<Arc<RgbaImage>> {
        self.slot(task).map(|s| s.image)
    }

    /// Frees what a finished or removed task held.
    pub fn release(&self, task: TaskId) {
        self.slots().remove(&task.0);
        self.run_flags
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&task.0);
    }

    /// Remembers the after-capture flags (bit mask) chosen for one task's run.
    pub fn put_flags(&self, task: TaskId, bits: u32) {
        self.run_flags
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(task.0, bits);
    }

    /// The after-capture flags of `task`: its own run's, else the global settings'.
    pub fn flags_for(&self, task: TaskId) -> AfterCaptureTasks {
        let own = self
            .run_flags
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&task.0)
            .copied();
        // A task without flags of its own follows the global settings.
        own.map_or_else(|| self.settings().flags(), AfterCaptureTasks::from_bits_truncate)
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

    /// The next `%i` value.
    pub(crate) fn next_counter(&self) -> i64 {
        self.counter.fetch_add(1, Ordering::AcqRel) + 1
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
        // Raw pixels are copied.
        BlobData::Rgba { width, height, bytes } => RgbaImage::new(*width, *height, bytes.to_vec()).ok(),
        // An encoded file is decoded, honouring its orientation.
        BlobData::Encoded { bytes, .. } => sx_codecs::decode_image(bytes, true).ok(),
    };
    // Only a picture that could be read is stored.
    if let Some(image) = image {
        pipe.put_image(task, image);
    }
}
