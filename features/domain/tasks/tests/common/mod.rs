//! Shared rig of the pipeline tests: the tasks feature with the real step executors on the test kernel, plus
//! stand-ins that record what history, recovery, recent and notifications receive.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde::Serialize;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sx_contracts::ids::TaskId;
use sx_contracts::origin::Origin;
use sx_feature_tasks::pipeline::{HookError, Pipeline, PipelineHooks, PipelineSettings};
use sx_feature_tasks::{TaskFinished, TaskRecord, Tasks, TasksState};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
};
use sx_platform::clipboard::Clipboard;
use sx_platform::fake::{FakeClock, MemoryFileSystem, RecordingClipboard, RecordingLauncher};
use sx_platform::fs::FileSystem;
use sx_raster::RgbaImage;

/// 2023-11-14T22:13:20Z.
pub const T0: u64 = 1_700_000_000_000;

/// What the stand-in commands received, by command id.
#[derive(Clone, Default, Serialize)]
pub struct Recorded {
    pub calls: Vec<(String, Value)>,
}

impl Recorded {
    /// The params of every call to `id`.
    pub fn of(&self, id: &str) -> Vec<Value> {
        self.calls
            .iter()
            .filter(|(i, _)| i == id)
            .map(|(_, p)| p.clone())
            .collect()
    }
}

/// A command that only records its params.
macro_rules! recorder {
    ($ty:ident, $id:literal) => {
        struct $ty;
        impl Command for $ty {
            const ID: &'static str = $id;
            type Params = Value;
            type Output = ();
            fn metadata() -> CommandMeta {
                CommandMeta {
                    origins: &Origin::ALL,
                    reaction_safe: true,
                    ..CommandMeta::new(concat!("cmd.", $id))
                }
            }
            fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
                ctx.write::<Recorded, _>(|r| r.calls.push(($id.to_owned(), p)))
            }
        }
    };
}

recorder!(RecordHistory, "history.record");
recorder!(RecordCleanup, "recovery.cleanup");
recorder!(RecordRecent, "recent.add");
recorder!(RecordToast, "notifications.show");
recorder!(RecordSound, "notifications.play_sound");

/// The frame the next `test.capture_frame` hands to the blob table (a command's params are JSON, so the buffer waits here).
static FRAME: Mutex<Option<WaitingFrame>> = Mutex::new(None);

/// Width, height and the shared pixels of a frame waiting for `test.capture_frame`.
type WaitingFrame = (u32, u32, Arc<[u8]>);

/// Puts the waiting frame in a blob and announces the capture, as the capture feature does.
struct CaptureFrame;

impl Command for CaptureFrame {
    const ID: &'static str = "test.capture_frame";
    type Params = Value;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &Origin::ALL,
            reaction_safe: true,
            ..CommandMeta::new("cmd.test.capture_frame")
        }
    }
    fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
        let (width, height, bytes) = FRAME.lock().unwrap().take().expect("a frame is waiting");
        // The blob shares the frame's buffer
        let blob = ctx
            .txn()
            .blob_insert(sx_kernel::blobs::BlobData::Rgba { width, height, bytes });
        ctx.emit(sx_contracts::events::capture::ImageCaptured {
            task: TaskId(p["task"].as_u64().unwrap()),
            blob,
            after_capture: None,
            window_title: None,
            process_name: None,
            task_settings: None,
        });
        Ok(())
    }
}

/// Installs the recorders.
struct Probe;

impl Feature for Probe {
    fn id(&self) -> &'static str {
        "probe"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The recording slice and one recorder per command.
        ins.slice(true, Recorded::default())?;
        ins.command::<RecordHistory>()?;
        ins.command::<RecordCleanup>()?;
        ins.command::<RecordRecent>()?;
        ins.command::<RecordToast>()?;
        ins.command::<RecordSound>()?;
        ins.command::<CaptureFrame>()
    }
}

/// Hooks that record their calls; each can be told to fail.
#[derive(Default)]
pub struct TestHooks {
    pub calls: Mutex<Vec<String>>,
    pub fail_actions: Mutex<bool>,
    pub empty_effects: Mutex<bool>,
    /// The preset (`{Name, Effects}`) each effects call was given, `None` when it was given none.
    pub presets_seen: Mutex<Vec<Option<serde_json::Value>>>,
    /// The preset indexes the effects window left selected, in order.
    pub selected_seen: Mutex<Vec<usize>>,
}

impl TestHooks {
    fn log(&self, what: &str) {
        self.calls.lock().unwrap().push(what.to_owned());
    }
}

impl PipelineHooks for TestHooks {
    fn effects(
        &self,
        image: &RgbaImage,
        preset: Option<&serde_json::Value>,
    ) -> Result<Option<RgbaImage>, HookError> {
        self.log("effects");
        self.presets_seen.lock().unwrap().push(preset.cloned());
        // The test can ask for "nothing left".
        if *self.empty_effects.lock().unwrap() {
            // Answer with no picture.
            return Ok(None);
        }
        // A real effect makes a new picture with a buffer of its own: so does the double (a clone now shares the buffer)
        Ok(Some(
            RgbaImage::new(image.width(), image.height(), image.data().to_vec()).unwrap(),
        ))
    }
    fn effect_preset_selected(&self, index: usize) {
        self.selected_seen.lock().unwrap().push(index);
    }
    fn pin(&self, _image: &RgbaImage) -> Result<(), HookError> {
        self.log("pin");
        Ok(())
    }
    fn run_actions(&self, path: &str) -> Result<Option<String>, HookError> {
        self.log("run-actions");
        // The test can ask for a failing program.
        if *self.fail_actions.lock().unwrap() {
            // Report the failure.
            return Err(HookError::Failed("program failed".to_owned()));
        }
        Ok(Some(path.to_owned()))
    }
}

/// The kernel and the handles the tests observe.
pub struct Rig {
    pub k: TestKernel,
    pub pipe: Arc<Pipeline>,
    pub hooks: Arc<TestHooks>,
    pub fs: MemoryFileSystem,
    pub clipboard: RecordingClipboard,
    pub launcher: RecordingLauncher,
}

/// A rig with the pipeline registered and these settings.
pub fn rig(settings: PipelineSettings) -> Rig {
    rig_with(settings, |_| {})
}

/// A rig whose feature is handed to `extra` before the kernel starts (to register more steps on it).
pub fn rig_with(settings: PipelineSettings, extra: impl FnOnce(&Tasks)) -> Rig {
    rig_adding(settings, extra, |builder| builder)
}

/// Like `rig_with`, with `add` given the kernel builder before it starts (to add a feature that emits events).
pub fn rig_adding(
    settings: PipelineSettings,
    extra: impl FnOnce(&Tasks),
    add: impl FnOnce(KernelBuilder) -> KernelBuilder,
) -> Rig {
    rig_on_clipboard(settings, extra, add, |recording| Arc::new(recording))
}

/// Like `rig_adding`, with `clipboard` choosing what the pipeline writes to; it gets the recording clipboard of the rig.
pub fn rig_on_clipboard(
    settings: PipelineSettings,
    extra: impl FnOnce(&Tasks),
    add: impl FnOnce(KernelBuilder) -> KernelBuilder,
    system_clipboard: impl FnOnce(RecordingClipboard) -> Arc<dyn Clipboard>,
) -> Rig {
    // Fake platform with in-memory file system, clipboard and launcher.
    let mut p = fake_platform();
    let fs = MemoryFileSystem::new();
    let clipboard = RecordingClipboard::new();
    let launcher = RecordingLauncher::new();
    p.fs = Arc::new(fs.clone());
    p.clipboard = system_clipboard(clipboard.clone());
    p.launcher = Arc::new(launcher.clone());
    // The feature under test with the test hooks.
    let tasks = Tasks::new(&p, Arc::new(FakeClock::new(T0, 0)));
    let hooks = Arc::new(TestHooks::default());
    tasks.register_pipeline(hooks.clone()).unwrap();
    // The caller's own registrations.
    extra(&tasks);
    let pipe = tasks.pipeline();
    pipe.configure(settings);
    let k = TestKernel::with(add(KernelBuilder::new().add(tasks).add(Probe)))
        .platform(p)
        .start()
        .unwrap();
    Rig {
        k,
        pipe,
        hooks,
        fs,
        clipboard,
        launcher,
    }
}

/// Settings that save into `/shots` and keep the recovery copy in `/recovery`, named `shot`.
pub fn settings(flags: sx_contracts::flags::AfterCaptureTasks) -> PipelineSettings {
    PipelineSettings {
        after_capture: flags.bits(),
        save_dir: "/shots".to_owned(),
        recovery_dir: "/recovery".to_owned(),
        name_pattern: "shot".to_owned(),
        ..PipelineSettings::default()
    }
}

/// A flat picture.
pub fn solid(width: u32, height: u32) -> RgbaImage {
    RgbaImage::new(width, height, vec![200; (width * height * 4) as usize]).unwrap()
}

/// Pseudo-random pixels: a PNG of them is far over a 1 KB limit.
pub fn noisy(width: u32, height: u32) -> RgbaImage {
    let mut seed = 7u32;
    let mut data = vec![0u8; (width * height * 4) as usize];
    // Every channel random, alpha opaque
    for (i, b) in data.iter_mut().enumerate() {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff;
        // Alpha stays opaque, the rest comes from the generator.
        *b = if i % 4 == 3 { 255 } else { (seed >> 16) as u8 };
    }
    RgbaImage::new(width, height, data).unwrap()
}

impl Rig {
    /// Starts an image task as the capturer would, with its pixels in the store.
    pub fn capture(&mut self, task: u64, image: RgbaImage) {
        self.pipe.put_image(TaskId(task), image);
        self.k
            .dispatch_as(
                Origin::Control,
                "tasks.start_image",
                json!({ "task": task, "blob": 0 }),
            )
            .unwrap();
        self.pump();
    }

    /// Starts an image task the way the capture feature does: the frame goes into a blob that shares its buffer, and the
    /// capture is announced (`take_blob` then moves the pixels into the pipeline).
    pub fn capture_frame(&mut self, task: u64, width: u32, height: u32, frame: Arc<[u8]>) {
        *FRAME.lock().unwrap() = Some((width, height, frame));
        self.k
            .dispatch_as(Origin::Control, "test.capture_frame", json!({ "task": task }))
            .unwrap();
        self.pump();
    }

    /// Runs until nothing is in flight.
    pub fn pump(&mut self) {
        self.k.settle().unwrap();
    }

    /// The tasks slice.
    pub fn state(&self) -> TasksState {
        self.k.view().get::<TasksState>().unwrap().clone()
    }

    /// One task.
    pub fn task(&self, id: u64) -> TaskRecord {
        self.state().queue.get(TaskId(id)).unwrap().clone()
    }

    /// What the stand-ins received.
    pub fn recorded(&self) -> Recorded {
        self.k.view().get::<Recorded>().unwrap().clone()
    }

    /// Answers a paused task.
    pub fn answer(&mut self, task: u64, decision: Value) {
        self.k
            .dispatch_as(
                Origin::Control,
                "tasks.answer",
                json!({ "task": task, "decision": decision }),
            )
            .unwrap();
        self.pump();
    }

    /// The bytes of a file in the fake file system.
    pub fn file(&self, path: &str) -> Vec<u8> {
        self.fs.read(Path::new(path)).unwrap()
    }

    /// True when the file exists.
    pub fn exists(&self, path: &str) -> bool {
        self.fs.exists(Path::new(path))
    }

    /// The text on the clipboard.
    pub fn clip_text(&self) -> Option<String> {
        self.clipboard.read_text().unwrap()
    }

    /// Waits for `cond` (10 s at most) while pumping.
    pub fn wait(&mut self, what: &str, cond: impl Fn(&Rig) -> bool) {
        // The deadline for the condition.
        let end = Instant::now() + Duration::from_secs(10);
        // Pump until the condition holds or time runs out.
        while !cond(self) {
            assert!(Instant::now() < end, "timed out waiting for {what}");
            self.k.dispatcher().pump(256);
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

/// A `TaskFinished` for completion tests.
pub fn finished(status: &'static str) -> TaskFinished {
    TaskFinished {
        task: TaskId(1),
        status,
        data_type: "image".to_owned(),
        file_name: "shot.png".to_owned(),
        file_path: None,
        url: None,
        thumbnail_url: None,
        deletion_url: None,
        shortened_url: None,
        host: None,
        date_time: String::new(),
    }
}
