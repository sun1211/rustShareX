//! The feature catalog: every feature that exists, in install order (architect §9.1 step 7, A.7 `catalog/`).
//!
//! The composition roots (`apps/cli`, later `apps/desktop`) call [`all`] once, build the kernel, then call
//! [`HandlerTable::fill_from`] with the built registry and dispatch [`pending_requests`] so `jobs.status` can tell a
//! planned gap from a wiring gap (R4-05, invariant I12).
//!
//! Ported from: `$TS` `apps/cli/src/services.ts`, `apps/desktop/src/main/create-services.ts` (the service list).

pub mod capabilities;
mod pending;
mod studio;
mod video;

pub mod editor_tasks;

pub use pending::{PENDING, pending_requests};
pub use studio::studio_hub;
pub use video::RecordingLocator;

use std::path::PathBuf;
use std::sync::Arc;
use sx_contracts::os::Os;
use sx_feature_actions::Actions;
use sx_feature_actions_toolbar::{ActionsToolbarFeature, ToolbarHub};
use sx_feature_appearance::Appearance;
use sx_feature_auto_capture::{AutoCapture, ShotSink};
use sx_feature_capture::{Capture, CaptureAdapters};
use sx_feature_editor::{Editor, EditorHub};
use sx_feature_effects::Effects;
use sx_feature_history::History;
use sx_feature_hotkeys::Hotkeys;
use sx_feature_integration::{Integration, IntegrationService};
use sx_feature_jobs::{HandlerTable, Jobs};
use sx_feature_logs::Logs;
use sx_feature_main_window::MainWindowFeature;
use sx_feature_notifications::Notifications;
use sx_feature_permissions::Permissions;
use sx_feature_pin::{Pin, PinHub};
use sx_feature_print::feature::Print;
use sx_feature_print::service::PrintService;
use sx_feature_recent::Recent;
use sx_feature_recording::Recording;
use sx_feature_recording::ffmpeg::source::Arch;
use sx_feature_recovery::Recovery;
use sx_feature_scrolling::{Scrolling, ScrollingSignal};
use sx_feature_settings::{Settings, SettingsDeps};
use sx_feature_studio::Studio;
use sx_feature_studio::commands::Desktop;
use sx_feature_studio::hub::StudioHub;
use sx_feature_studio::speech::SpeechTools;
use sx_feature_tasks::Tasks;
use sx_feature_tools_data::{DataTools, DataToolsFeature, Ocr, OcrHost};
use sx_feature_tools_image::host::{ImageToolsHost, ToolsImageWindows};
use sx_feature_tools_image::{ToolsImage, ToolsImageDeps};
use sx_feature_tools_screen::host::{ScreenToolsHost, ToolsScreenWindows};
use sx_feature_tools_video::gif::GifTools;
use sx_feature_tools_video::handles::{FfmpegDeps, GifRaster};
use sx_feature_tools_video::player::VideoPlayer;
use sx_feature_tools_video::trimmer::VideoTrimmer;
use sx_feature_tools_video::video_tools::{VideoDeps, VideoTools};
use sx_feature_update::Update;
use sx_feature_upload::Upload;
use sx_feature_viewer::{Viewer, ViewerHub};
use sx_feature_workflows::Workflows;
use sx_hotkeys_model::HotkeyPlatform;
use sx_kernel::KernelBuilder;
use sx_platform::bundle::Platform;
use sx_platform::fs::FileSystem;
use sx_platform::time::Clock;

/// The adapters the video tools need. A root with the real picture adapters (the desktop) passes them; any other
/// root leaves `CatalogConfig::video` empty and gets [`VideoAdapters::headless`].
pub struct VideoAdapters {
    /// Thumbnails and the contact sheet (`VideoTools`).
    pub tools: VideoDeps,
    /// The trimmer's FFmpeg access (`VideoTrimmer`).
    pub trimmer: FfmpegDeps,
    /// Files of the GIF tools.
    pub gif_fs: Arc<dyn FileSystem>,
    /// GIF decode and encode of the GIF tools.
    pub gif_raster: Arc<dyn GifRaster>,
}

/// Everything the feature constructors take besides the platform bundle.
pub struct CatalogConfig {
    /// The running OS.
    pub os: Os,
    /// The running CPU architecture (FFmpeg downloads).
    pub arch: Arch,
    /// The parity ShareX version this build reports.
    pub version: String,
    /// The `PATH` value used to find FFmpeg.
    pub path_env: String,
    /// The folder the app was started from; programs that come with it lie there.
    pub app_folder: Option<PathBuf>,
    /// Folders searched for external programs (actions).
    pub search_path: Vec<PathBuf>,
    /// The recovery folder inside the personal folder.
    pub recovery_folder: PathBuf,
    /// UI languages offered by appearance (`en` first).
    pub languages: Vec<String>,
    /// What the settings feature reads and writes with.
    pub settings: SettingsDeps,
    /// The wall clock the tasks feature stamps with.
    pub clock: Arc<dyn Clock>,
    /// Where auto capture delivers its shots (the capture pipeline once R5-10 lands).
    pub shot_sink: Arc<dyn ShotSink>,
    /// The shell pieces of the capture flow (overlay, main-window hiding, desktop icons); R5-11 supplies real ones.
    pub capture: CaptureAdapters,
    /// The video tools' adapters; `None` composes [`VideoAdapters::headless`], so the four video-tool features and their
    /// jobs exist in every composition.
    pub video: Option<VideoAdapters>,
    /// A tasks feature prepared by the caller (the capture pipeline registered on it); `None` builds a plain one.
    pub tasks: Option<Tasks>,
    /// The pin hub the pin windows read; `None` builds a private one (headless runs).
    pub pin: Option<PinHub>,
    /// The viewer hub the viewer window reads; `None` builds a private one.
    pub viewer: Option<ViewerHub>,
    /// The editor hub the editor window reads; `None` builds a private one.
    pub editor: Option<EditorHub>,
}

/// Features whose adapters only some composition roots have (OS integration needs the OS adapters, the image tools need
/// the ML runtime and the Models folder). A root passes what it has; the rest stay out of the kernel.
#[derive(Default)]
pub struct OptionalFeatures {
    /// OS integration over the adapters of the running OS; `None` leaves `integration.*` out.
    pub integration: Option<IntegrationService>,
    /// The background remover, model download and Analyze image; `None` leaves `tools_image.*` out.
    pub tools_image: Option<ToolsImageDeps>,
    /// The image-tool host the remover and Analyze windows draw (R9-02); `None` builds a private one on the platform
    /// adapters with no pickers. A root that passes one also gets the `tools_image.*` commands over its deps.
    pub image_host: Option<ImageToolsHost>,
    /// The actions toolbar hub its windows draw (R9-07); `None` leaves `actions_toolbar.*` out.
    pub toolbar: Option<Arc<ToolbarHub>>,
    /// The print service its windows draw (R9-07); `None` leaves `print.*` out.
    pub print: Option<Arc<PrintService>>,
    /// The OCR host the OCR windows draw (R9-01); `None` builds a private one.
    pub ocr: Option<OcrHost>,
    /// The QR, hash, metadata and indexer tools; `None` gives the feature a private set over the platform.
    pub data_tools: Option<DataTools>,
    /// The colour pickers, ruler and mouse highlighter host; `None` builds one over the platform adapters.
    pub screen_host: Option<ScreenToolsHost>,
    /// The recorder's host (windows and questions); `None` records headless.
    pub recording_host: Option<Arc<dyn sx_feature_recording::recorder::RecorderHost>>,
    /// The hub the Studio window draws; `None` builds a private one (headless runs).
    pub studio: Option<Arc<StudioHub>>,
    /// The signal the scrolling capture window reads; `None` builds a private one nobody listens to.
    pub scrolling: Option<Arc<ScrollingSignal>>,
    /// The upload feature the root built, when it needs the engine handle (the task pipeline uploads through it).
    pub upload: Option<Upload>,
    /// The watch-folders feature the root built, whose inbox it connects once the kernel runs.
    pub watch_folders: Option<sx_feature_watch_folders::WatchFolders>,
    /// The remote storage browser, built by the root over the engine's connections; `None` leaves it out.
    pub remote_storage: Option<sx_feature_remote_storage::RemoteStorage>,
    /// The history feature the root built (a sandboxed one has no database); `None` builds one on the platform's database.
    pub history: Option<History>,
    /// The update feature the root built (the desktop reads the feed repository through its own environment lookup); `None`
    /// builds one that reads the process environment.
    pub update: Option<Update>,
}

/// Maps the contract OS onto the config crate's rule-target platform.
fn config_platform(os: Os) -> sx_config::platform::Platform {
    use sx_config::platform::Platform as P;
    match os {
        Os::Windows => P::Windows,
        Os::Macos => P::Macos,
        Os::Linux => P::Linux,
    }
}

/// The hotkey key-naming rules of an OS.
fn hotkey_platform(os: Os) -> HotkeyPlatform {
    // One arm per OS; the accelerator rules differ in modifier names.
    match os {
        Os::Windows => HotkeyPlatform::Windows,
        Os::Macos => HotkeyPlatform::Macos,
        Os::Linux => HotkeyPlatform::Linux,
    }
}

/// Adds every headless feature to `builder`, core features first. Returns the builder and the job handler table the
/// jobs feature dispatches with; fill the table from the built registry before the first job runs.
pub fn all(builder: KernelBuilder, platform: &Platform, cfg: CatalogConfig) -> (KernelBuilder, HandlerTable) {
    all_with(builder, platform, cfg, OptionalFeatures::default())
}

/// [`all`] plus the optional features the root has adapters for.
pub fn all_with(
    builder: KernelBuilder,
    platform: &Platform,
    cfg: CatalogConfig,
    mut optional: OptionalFeatures,
) -> (KernelBuilder, HandlerTable) {
    let table = HandlerTable::new();
    // The video tools always join (their jobs are handled everywhere): the root's adapters, or the headless ones
    let video = cfg
        .video
        .unwrap_or_else(|| VideoAdapters::headless(platform, cfg.os, cfg.arch, &cfg.path_env));
    let languages: Vec<&str> = cfg.languages.iter().map(String::as_str).collect();
    // A headless OCR keeps its packs beside the recovery folder, in the personal folder's Tessdata
    let personal = cfg
        .recovery_folder
        .parent()
        .map_or_else(|| cfg.recovery_folder.clone(), PathBuf::from);
    // Core features: nothing may require a domain feature, so they go first (architect §9.1, builder check).
    let builder = builder
        .add(Settings::new(cfg.settings))
        .add(Appearance::new(&languages))
        .add(Logs::new(platform))
        .add(Notifications::new(platform))
        // The Checklist page lists FFmpeg as the recorder finds it
        .add(Permissions::new(platform).with_ffmpeg(video::checklist_ffmpeg(
            platform,
            cfg.os,
            cfg.arch,
            &cfg.path_env,
        )))
        .add(Recent::new(platform))
        .add(Recovery::new(platform, cfg.recovery_folder));
    // Domain features; none of them declares a requirement today, so the order follows the architect's list.
    let builder = builder
        .add(Jobs::new(platform, table.clone()))
        .add(Hotkeys::new(platform, hotkey_platform(cfg.os)))
        .add(Workflows::new(config_platform(cfg.os)))
        .add(
            cfg.tasks
                .unwrap_or_else(|| Tasks::new(platform, Arc::clone(&cfg.clock))),
        )
        .add(optional.history.take().unwrap_or_else(|| History::new(platform)))
        .add(Actions::new(platform, cfg.os, cfg.search_path))
        .add(AutoCapture::new(platform, cfg.shot_sink))
        .add(Pin::new(platform, cfg.pin.unwrap_or_default()))
        .add(Viewer::new(platform, cfg.viewer.unwrap_or_default()))
        .add(Editor::new(platform, cfg.editor.unwrap_or_default()))
        .add(Capture::new(platform, cfg.capture))
        // The Studio opens what the recorder's Studio job leaves
        .add(
            Studio::new(
                optional
                    .studio
                    .take()
                    .unwrap_or_else(|| studio_hub(platform, cfg.os, cfg.arch, &cfg.path_env)),
            )
            .with_personal_folder(&personal)
            .with_speech(
                SpeechTools::new(
                    Arc::clone(&platform.http),
                    (cfg.os, studio::arch_name(cfg.arch)),
                    personal.join("Tools").join("Whisper"),
                    &cfg.path_env,
                )
                .with_bundled(cfg.app_folder.as_deref()),
            )
            // Where the recorder writes to, as the recovery reads it
            .with_recordings(platform.paths.documents().join("ShareX").join("Screenshots"))
            .with_desktop(Desktop {
                wallpaper: Arc::clone(&platform.wallpaper),
                dialogs: Arc::clone(&platform.dialogs),
                launcher: Arc::clone(&platform.launcher),
            }),
        )
        // The recorder is built with the host's windows when a host was given
        .add(match optional.recording_host.clone() {
            // A host with windows answers the recorder's questions
            Some(host) => {
                let recording =
                    Recording::with_host(platform, cfg.os, cfg.arch, cfg.path_env, Arc::clone(&host));
                // The window host follows the recorder it serves
                host.attach(&recording.recorder());
                recording
            }
            None => Recording::new(platform, cfg.os, cfg.arch, cfg.path_env),
        })
        .add(Scrolling::new(optional.scrolling.clone().unwrap_or_default()))
        // The update feature is the root's own or one over the process environment
        .add(
            optional
                .update
                .take()
                .unwrap_or_else(|| Update::new(platform, &cfg.version)),
        )
        // The upload feature is the root's own or a fresh one
        .add(match optional.upload.take() {
            // A root that built its own upload feature keeps the engine handle it gave the task pipeline
            Some(upload) => upload,
            None => Upload::new(Arc::clone(&cfg.clock), &cfg.version).with_platform(platform),
        })
        // Watch folders are the root's own (it connects the inbox) or a fresh one
        .add(match optional.watch_folders.take() {
            Some(watch) => watch,
            None => sx_feature_watch_folders::WatchFolders::new(
                platform,
                Arc::new(sx_kernel::scheduler::SystemClock::new()),
            ),
        })
        .add(MainWindowFeature)
        .add(Effects);
    // The remote storage browser needs the root's backend, so it joins only when given
    let builder = match optional.remote_storage.take() {
        Some(remote) => builder.add(remote),
        None => builder,
    };
    // The video tools: converter and thumbnailer, trimmer, player and GIF tools.
    let builder = builder
        .add(VideoTools::new(video.tools))
        .add(VideoTrimmer::new(video.trimmer))
        .add(VideoPlayer)
        .add(GifTools::new(video.gif_fs, video.gif_raster));
    // OS integration and the image tools join only when the root built their adapters.
    let builder = match optional.integration {
        Some(service) => builder.add(Integration::new(service)),
        None => builder,
    };
    // The image windows always join; their host is the root's or a private one over the platform adapters
    let root_host = optional.image_host.is_some();
    let image_host = optional.image_host.unwrap_or_else(|| {
        let deps = sx_feature_tools_image::real::platform_deps(
            Arc::clone(&platform.fs),
            Arc::clone(&platform.http),
            Arc::clone(&platform.secure_store),
            Arc::clone(&platform.ml),
            &personal,
        );
        ImageToolsHost::new(Arc::new(deps), Arc::new(sx_feature_tools_image::real::NoIo))
    });
    // The `tools_image.*` commands join with passed deps, or over the root host's deps
    let builder = match optional.tools_image {
        Some(deps) => builder.add(ToolsImage::new(deps)),
        None if root_host => builder.add(ToolsImage::shared(Arc::clone(image_host.deps()))),
        None => builder,
    };
    let builder = builder.add(ToolsImageWindows::new(image_host));
    // The toolbar and print features join when the root built their hub and service
    let builder = match optional.toolbar {
        Some(hub) => builder.add(ActionsToolbarFeature::new(hub)),
        None => builder,
    };
    // Print joins with the service the root built; without one the print commands are not registered
    let builder = match optional.print {
        Some(service) => builder.add(Print::new(service)),
        None => builder,
    };
    // OCR always joins: the root passes the host its windows draw, a headless run gets a private one
    let ocr = optional.ocr.unwrap_or_else(|| {
        let io = sx_feature_tools_data::ocr::real::PlatformOcrIo::new(
            platform,
            &personal.join("Tessdata").to_string_lossy(),
            Arc::new(sx_feature_tools_data::ocr::real::NoRegion),
            Box::new(|_message| {}),
        );
        OcrHost::new(sx_feature_tools_data::OcrHub::new(), Arc::new(io))
    });
    let builder = builder.add(Ocr::new(ocr));
    // The data tools always join: the root passes the set its windows draw, a headless run gets a private one
    let data_tools = optional.data_tools.unwrap_or_else(|| {
        sx_feature_tools_data::data_tools::real::platform_tools(
            platform,
            personal.join("Tools"),
            Arc::new(sx_feature_tools_data::ocr::real::NoRegion),
            Box::new(|_message| {}),
        )
    });
    let builder = builder.add(DataToolsFeature::new(data_tools));
    // The screen tools always join: the root passes the host its windows draw, a headless run gets a private one
    let screen_host = optional
        .screen_host
        .unwrap_or_else(|| sx_feature_tools_screen::real::platform_host(platform, Box::new(|_text| {})));
    let builder = builder.add(ToolsScreenWindows::new(screen_host));
    (builder, table)
}
