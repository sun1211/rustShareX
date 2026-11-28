//! The feature catalog: every feature that exists, in install order (architect §9.1 step 7, A.7 `catalog/`).
//!
//! The composition roots (`apps/cli`, later `apps/desktop`) call [`all`] once, build the kernel, then call
//! [`HandlerTable::fill_from`] with the built registry and dispatch [`pending_requests`] so `jobs.status` can tell a
//! planned gap from a wiring gap (R4-05, invariant I12).
//!
//! Ported from: `$TS` `apps/cli/src/services.ts`, `apps/desktop/src/main/create-services.ts` (the service list).

pub mod capabilities;
mod pending;

pub mod editor_tasks;

pub use pending::{PENDING, pending_requests};

use std::path::PathBuf;
use std::sync::Arc;
use sx_contracts::os::Os;
use sx_feature_actions::Actions;
use sx_feature_appearance::Appearance;
use sx_feature_auto_capture::{AutoCapture, ShotSink};
use sx_feature_capture::{Capture, CaptureAdapters};
use sx_feature_editor::{Editor, EditorHub};
use sx_feature_effects::Effects;
use sx_feature_history::History;
use sx_feature_hotkeys::Hotkeys;
use sx_feature_jobs::{HandlerTable, Jobs};
use sx_feature_logs::Logs;
use sx_feature_main_window::MainWindowFeature;
use sx_feature_notifications::Notifications;
use sx_feature_permissions::Permissions;
use sx_feature_pin::{Pin, PinHub};
use sx_feature_recent::Recent;
use sx_feature_recording::Recording;
use sx_feature_recording::ffmpeg::source::Arch;
use sx_feature_recovery::Recovery;
use sx_feature_settings::{Settings, SettingsDeps};
use sx_feature_tasks::Tasks;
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

/// The adapters the video tools need. They have no production implementation yet (FFmpeg locator R8-01, sheet
/// composer R8-07, GIF raster R3-03 wiring), so a composition root passes them only when it has them.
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
    /// The video tools' adapters; `None` leaves the four video-tool features out.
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
    let table = HandlerTable::new();
    let languages: Vec<&str> = cfg.languages.iter().map(String::as_str).collect();
    // Core features: nothing may require a domain feature, so they go first (architect §9.1, builder check).
    let builder = builder
        .add(Settings::new(cfg.settings))
        .add(Appearance::new(&languages))
        .add(Logs::new(platform))
        .add(Notifications::new(platform))
        .add(Permissions::new(platform))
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
        .add(History::new(platform))
        .add(Actions::new(platform, cfg.os, cfg.search_path))
        .add(AutoCapture::new(platform, cfg.shot_sink))
        .add(Pin::new(platform, cfg.pin.unwrap_or_default()))
        .add(Viewer::new(platform, cfg.viewer.unwrap_or_default()))
        .add(Editor::new(platform, cfg.editor.unwrap_or_default()))
        .add(Capture::new(platform, cfg.capture))
        .add(Recording::new(platform, cfg.os, cfg.arch, cfg.path_env))
        .add(Update::new(platform, &cfg.version))
        .add(Upload::new(Arc::clone(&cfg.clock), &cfg.version).with_platform(platform))
        .add(MainWindowFeature)
        .add(Effects);
    // The video tools join only when their adapters exist.
    let builder = match cfg.video {
        Some(video) => builder
            .add(VideoTools::new(video.tools))
            .add(VideoTrimmer::new(video.trimmer))
            .add(VideoPlayer)
            .add(GifTools::new(video.gif_fs, video.gif_raster)),
        None => builder,
    };
    (builder, table)
}
