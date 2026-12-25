//! The full catalog on the platform fakes, shared by the catalog's integration tests.
#![allow(dead_code, clippy::expect_used)]

use std::path::PathBuf;
use std::sync::Arc;
use sx_catalog::{CatalogConfig, all, pending_requests};
use sx_contracts::origin::Origin;
use sx_feature_auto_capture::{Shot, ShotError, ShotSink};
use sx_feature_recording::ffmpeg::source::Arch;
use sx_feature_settings::SettingsDeps;
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::bundle::Platform;
use sx_platform::fake::FakeClock;

/// Test personal folder.
pub const PERSONAL: &str = "/test/ShareX";

/// A sink that refuses every shot (no capture pipeline in a headless test).
pub struct Refuse;

impl ShotSink for Refuse {
    fn deliver(&self, _shot: Shot) -> Result<(), ShotError> {
        Err(ShotError::Deliver)
    }
}

/// 2026-01-01 00:00:00 UTC.
pub const T0: u64 = 1_767_225_600_000;

/// The catalog configuration for `p`.
pub fn config(p: &Platform) -> CatalogConfig {
    CatalogConfig {
        os: sx_contracts::os::Os::Macos,
        arch: Arch::Arm64,
        version: "17.0.0".to_owned(),
        path_env: String::new(),
        app_folder: None,
        search_path: vec![PathBuf::from("/usr/bin")],
        recovery_folder: PathBuf::from(format!("{PERSONAL}/Recovery")),
        languages: vec!["en".to_owned()],
        settings: SettingsDeps {
            fs: Arc::clone(&p.fs),
            secrets: Arc::clone(&p.secure_store),
            policy: Arc::clone(&p.policy),
            clock: Arc::new(FakeClock::new(T0, 0)),
            personal: Some(PERSONAL.to_owned()),
            os: sx_config::platform::Platform::Macos,
            application_version: "17.0.0".to_owned(),
            machine_name: "TEST".to_owned(),
            is_64_bit: true,
            cipher: None,
            legacy_decryptor: None,
            install_candidates: Vec::new(),
            personal_config: None,
        },
        clock: Arc::new(FakeClock::new(T0, 0)),
        shot_sink: Arc::new(Refuse),
        capture: sx_feature_capture::CaptureAdapters::headless(),
        video: None,
        tasks: None,
        pin: None,
        viewer: None,
        editor: None,
    }
}

/// The full catalog started on the fakes, with the handler table filled and the pending markers dispatched.
pub fn start() -> TestKernel {
    start_on(fake_platform())
}

/// The full catalog started on the given platform (a restart reuses the fs, secrets and history of the old one).
pub fn start_on(p: Platform) -> TestKernel {
    let (builder, table) = all(KernelBuilder::new(), &p, config(&p));
    let mut k = TestKernel::with(builder)
        .platform(p)
        .start()
        .expect("the catalog builds");
    table.fill_from(k.dispatcher().registry());
    // Every marker request must be accepted, or a card name / job name is wrong.
    for request in pending_requests(Origin::Launch) {
        k.dispatch(request).expect("jobs.mark_pending accepts the row");
    }
    k.settle().expect("start-up work settles");
    k
}

/// Pipeline hooks that pass everything through (the effects, pin and actions features are not part of this flow).
pub struct PassThrough;

impl sx_feature_tasks::pipeline::PipelineHooks for PassThrough {
    fn effects(
        &self,
        image: &sx_raster::RgbaImage,
        _preset: Option<&serde_json::Value>,
    ) -> Result<Option<sx_raster::RgbaImage>, sx_feature_tasks::pipeline::HookError> {
        Ok(Some(image.clone()))
    }
    fn pin(&self, _image: &sx_raster::RgbaImage) -> Result<(), sx_feature_tasks::pipeline::HookError> {
        Ok(())
    }
    fn run_actions(&self, path: &str) -> Result<Option<String>, sx_feature_tasks::pipeline::HookError> {
        Ok(Some(path.to_owned()))
    }
}

/// The catalog with the capture pipeline registered on its tasks feature.
pub struct App {
    pub k: TestKernel,
    pub pipe: Arc<sx_feature_tasks::pipeline::Pipeline>,
}

/// Starts the catalog on `p` with the pipeline set to `settings`; a restart passes the platform of the old run.
pub fn app_on(p: Platform, settings: sx_feature_tasks::pipeline::PipelineSettings) -> App {
    app_with(p, settings, Arc::new(PassThrough))
}

/// Like `app_on`, with the given hooks standing in for the editor, effects, pin, print, OCR and actions.
pub fn app_with(
    p: Platform,
    settings: sx_feature_tasks::pipeline::PipelineSettings,
    hooks: Arc<dyn sx_feature_tasks::pipeline::PipelineHooks>,
) -> App {
    app_editing(p, settings, hooks, None)
}

/// Like `app_with`, with the editor hub the test watches (`None` builds a private one).
pub fn app_editing(
    p: Platform,
    settings: sx_feature_tasks::pipeline::PipelineSettings,
    hooks: Arc<dyn sx_feature_tasks::pipeline::PipelineHooks>,
    editor: Option<sx_feature_editor::EditorHub>,
) -> App {
    // The Tasks feature is built here so the test keeps the pipeline handle
    let mut cfg = config(&p);
    cfg.editor = editor;
    let tasks = sx_feature_tasks::Tasks::new(&p, Arc::clone(&cfg.clock));
    tasks.register_pipeline(hooks).expect("pipeline registers");
    // The hooks stand in for the editor, effects and actions
    let pipe = tasks.pipeline();
    // The name the test gave the pipeline is also the document's, which the jobs feature takes its defaults from
    let name_pattern = settings.name_pattern.clone();
    pipe.configure(settings);
    cfg.tasks = Some(tasks);
    let (builder, table) = all(KernelBuilder::new(), &p, cfg);
    let mut k = TestKernel::with(builder)
        .platform(p)
        .start()
        .expect("the catalog builds");
    table.fill_from(k.dispatcher().registry());
    // The markers of jobs that have no handler yet, as the app registers them at launch
    for request in pending_requests(Origin::Launch) {
        k.dispatch(request).expect("jobs.mark_pending accepts the row");
    }
    k.settle().expect("start-up work settles");
    // The settings feature tells the jobs feature the document's defaults (`publish_job_defaults`), and a run carries them to its
    // task (ADR 0023). Without a loaded document these are the schema defaults with the name the test chose.
    let mut defaults =
        serde_json::to_value(sx_config::task::create_task_settings().expect("the defaults build"))
            .expect("the defaults are JSON");
    defaults["UploadSettings"]["NameFormatPattern"] = serde_json::Value::String(name_pattern);
    k.dispatch(
        sx_kernel::Request::new("jobs.configure", Origin::Launch)
            .params(serde_json::json!({ "defaultTaskSettings": defaults })),
    )
    .expect("jobs.configure takes the defaults");
    k.settle().expect("the defaults settle");
    App { k, pipe }
}

/// A fresh fake platform that shares the disk, the secret store and the history of `old` (what survives a restart).
pub fn restarted(old: &Platform) -> Platform {
    // Only the durable parts carry over; clipboard, sound and the rest start fresh
    let mut p = fake_platform();
    p.fs = Arc::clone(&old.fs);
    p.secure_store = Arc::clone(&old.secure_store);
    p.history = Arc::clone(&old.history);
    p
}

/// Pipeline settings that save into `/shots`, named `shot`, with the recovery copy in `/recovery`.
pub fn shots(flags: sx_contracts::flags::AfterCaptureTasks) -> sx_feature_tasks::pipeline::PipelineSettings {
    sx_feature_tasks::pipeline::PipelineSettings {
        after_capture: flags.bits(),
        save_dir: "/shots".to_owned(),
        recovery_dir: "/recovery".to_owned(),
        name_pattern: "shot".to_owned(),
        ..Default::default()
    }
}

/// A flat picture.
pub fn solid(width: u32, height: u32) -> sx_raster::RgbaImage {
    sx_raster::RgbaImage::new(width, height, vec![200; (width * height * 4) as usize]).expect("image")
}

impl App {
    /// Hands `image` to the pipeline as the capturer would and runs until nothing is in flight.
    pub fn capture(&mut self, task: u64, image: sx_raster::RgbaImage) {
        self.pipe.put_image(sx_contracts::ids::TaskId(task), image);
        self.k
            .dispatch_as(
                Origin::Control,
                "tasks.start_image",
                serde_json::json!({ "task": task, "blob": 0 }),
            )
            .expect("tasks.start_image runs");
        self.k.settle().expect("the task settles");
    }
}

/// The fakes a flow looks at, next to the platform that holds them.
pub struct Fakes {
    pub fs: sx_platform::fake::MemoryFileSystem,
    pub clipboard: sx_platform::fake::RecordingClipboard,
    pub sound: sx_platform::fake::RecordingSoundPlayer,
}

/// A fake platform whose disk, clipboard and sound player the test can look into.
pub fn platform() -> (Platform, Fakes) {
    // The concrete fakes are kept so a test can read what they recorded
    let mut p = fake_platform();
    let fakes = Fakes {
        fs: sx_platform::fake::MemoryFileSystem::new(),
        clipboard: sx_platform::fake::RecordingClipboard::new(),
        sound: sx_platform::fake::RecordingSoundPlayer::new(),
    };
    p.fs = Arc::new(fakes.fs.clone());
    p.clipboard = Arc::new(fakes.clipboard.clone());
    // The clones share their state with the originals
    p.sound = Arc::new(fakes.sound.clone());
    (p, fakes)
}
