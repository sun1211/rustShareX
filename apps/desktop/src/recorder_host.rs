//! The desktop's recorder host: the screen services the recorder hub needs (region pick over the overlay, the
//! displays) and the registration of the recorder windows (S-REC-01, S-REC-01a).
//!
//! Original: `ScreenRecordForm` (region pick through `RegionCaptureForm`). Ported from: `$TS` recorder windows. The
//! active window's rectangle comes from the platform's window inspector (R-08); the hand-off of a finished file to the
//! file task is the `recording.done` command's, not this host's (R-09).

use crate::logging::Logger;
use std::sync::Arc;
use sx_contracts::cancel::CancelToken;
use sx_feature_capture::overlay::hub::OverlayHub;
use sx_feature_capture::overlay::options::RegionCaptureOptions;
use sx_feature_capture::ports::{RegionSelector, SelectMode, SelectRequest, Selection};
use sx_feature_recording::RECORDING_EN;
use sx_feature_recording::hub::{PickedSource, RecorderHub, ScreenServices, SourceName};
use sx_feature_recording::ui::model::BarSettings;
use sx_feature_recording::ui::window::{
    FfmpegDownloaderWindow, FfmpegOptionsWindow, FfmpegPromptWindow, RecorderBarWindow, RecorderBorderWindow,
    RecorderSetupWindow,
};
use sx_geometry::{Physical, Rect};
use sx_platform::bundle::Platform;
use sx_platform::capture::{DisplayCaptureRequest, ScreenCapturer};
use sx_platform::displays::Displays;
use sx_platform::windows::{WindowInfo, WindowInspector};
use sx_recording_model::mac_screen::RecordingDisplay;
use sx_shell::{Shell, ViewportKind};

/// The screen services over the native platform and the region overlay.
pub struct DesktopScreens {
    capturer: Arc<dyn ScreenCapturer>,
    displays: Arc<dyn Displays>,
    windows: Arc<dyn WindowInspector>,
    overlay: Arc<OverlayHub>,
}

impl DesktopScreens {
    /// Services over the platform's capturer and displays and the shared overlay.
    pub fn new(platform: &Platform, overlay: Arc<OverlayHub>) -> Self {
        Self {
            capturer: Arc::clone(&platform.capturer),
            displays: Arc::clone(&platform.displays),
            windows: Arc::clone(&platform.windows),
            overlay,
        }
    }
}

impl DesktopScreens {
    /// Asks the overlay over the frozen screens.
    fn select(&self, mode: SelectMode) -> Option<Selection> {
        let request = DisplayCaptureRequest {
            display_ids: None,
            include_cursor: false,
            max_pixels: None,
        };
        // No permission or a failed grab leaves nothing to pick on
        let frames = self
            .capturer
            .capture_displays(&request, &CancelToken::default())
            .ok()?;
        let options = RegionCaptureOptions {
            // The Studio records whole windows, not the controls in them
            detect_controls: mode == SelectMode::Rectangle,
            ..RegionCaptureOptions::default()
        };
        // A recording region is a plain rectangle, no annotation
        self.overlay.select(&SelectRequest {
            frames: &frames,
            mode,
            allow_annotation: false,
            live: false,
            options: &options,
            last_region: None,
        })
    }
}

/// What a window is called: its title, or its program when it has none.
fn get_window_name(window: &WindowInfo) -> String {
    // Some windows have no title
    if window.title.trim().is_empty() {
        window.process_name.clone()
    } else {
        window.title.clone()
    }
}

impl DesktopScreens {
    /// The window `id` as it is now.
    fn window(&self, id: &str) -> Option<WindowInfo> {
        self.windows
            .list_windows(false)
            .ok()?
            .into_iter()
            .find(|window| window.id == id)
    }

    /// The number of the display that `rect` covers; `None` for a smaller part.
    fn display_name(&self, rect: Rect<Physical>) -> Option<SourceName> {
        let list = self.displays.list().ok()?;
        let index = list.iter().position(|display| display.bounds == rect)?;
        Some(SourceName::Display(u32::try_from(index).ok()?.saturating_add(1)))
    }
}

impl ScreenServices for DesktopScreens {
    fn pick_region(&self) -> Option<Rect<Physical>> {
        self.select(SelectMode::Rectangle).map(|selection| selection.rect)
    }

    fn pick_source(&self) -> Option<PickedSource> {
        let selection = self.select(SelectMode::StudioSource)?;
        // A window has its title, a display its number, and anything else is an area
        let name = match &selection.window_id {
            Some(id) => self
                .window(id)
                .map(|window| SourceName::Window(get_window_name(&window))),
            None => self.display_name(selection.rect),
        };
        let area = PickedSource::area(selection.rect);
        Some(PickedSource {
            name: name.unwrap_or(area.name),
            window_id: selection.window_id,
            ..area
        })
    }

    fn current_source(&self, picked: &PickedSource) -> Option<PickedSource> {
        // A part of the screen stays where it is; a window may have moved, or may be gone
        match &picked.window_id {
            Some(id) => self
                .window(id)
                .filter(|window| !window.is_minimized)
                .map(|window| PickedSource {
                    rect: window.bounds,
                    name: SourceName::Window(get_window_name(&window)),
                    window_id: Some(window.id),
                }),
            None => Some(picked.clone()),
        }
    }

    fn active_window_rect(&self, _client_area: bool) -> Option<Rect<Physical>> {
        // No foreground window, or an inspector that cannot tell (no permission), has nothing to record: not started
        let window = self.windows.active_window().ok().flatten()?;
        // A minimised window has no pixels on screen to record
        if window.is_minimized {
            return None;
        }
        // The window's rectangle as it is; the recorder cuts it to the screens and to an even size (flow 11 §2)
        // Q5: `_client_area` is ignored. macOS has no client-area query, and `$TS` records the whole window too
        Some(window.bounds)
    }

    fn virtual_screen(&self) -> Rect<Physical> {
        let list = self.displays.list().unwrap_or_default();
        // The union of every monitor, or an empty rectangle when none is known
        list.iter()
            .map(|d| d.bounds)
            .reduce(|a, b| a.union(&b))
            .unwrap_or_else(|| Rect::new(0.0, 0.0, 0.0, 0.0))
    }

    fn displays(&self) -> Vec<RecordingDisplay> {
        self.displays
            .list()
            .unwrap_or_default()
            .into_iter()
            .map(|d| RecordingDisplay {
                bounds: d.bounds,
                is_primary: d.is_primary,
            })
            .collect()
    }

    fn run_file_job(&self, _path: &str) {
        // The finished file stays where the recorder wrote it; `recording.done` starts its file task (R-09)
    }
}

/// Registers the recorder windows and their strings.
pub fn install_recorder_windows(
    shell: &mut Shell,
    log: &Logger,
    hub: Arc<RecorderHub>,
    dialogs: Arc<dyn sx_platform::dialogs::Dialogs>,
) {
    // Kept as text until a key is missing from the parsed catalogs (row K7-03)
    shell
        .i18n_mut()
        .add_lazy_resource("en", "recording", RECORDING_EN);
    let contents: Vec<(ViewportKind, Box<dyn sx_shell::windows::WindowContent>)> = vec![
        (
            ViewportKind::RecorderBar,
            Box::new(RecorderBarWindow::new(
                Arc::clone(&hub),
                BarSettings {
                    show_timer: true,
                    ..BarSettings::default()
                },
            )),
        ),
        // The question comes in its own window, the download in another (as the old app opens them)
        (
            ViewportKind::FfmpegMissing,
            Box::new(FfmpegPromptWindow::new(Arc::clone(&dialogs))),
        ),
        (ViewportKind::Downloader, Box::new(FfmpegDownloaderWindow::new())),
        (ViewportKind::RecorderSetup, Box::new(RecorderSetupWindow::new())),
        // Browse… in the options window picks the FFmpeg through the same native dialog
        (
            ViewportKind::FfmpegOptions,
            Box::new(FfmpegOptionsWindow::new().with_dialogs(dialogs)),
        ),
        (
            ViewportKind::RecorderBorder,
            Box::new(RecorderBorderWindow::new(hub)),
        ),
    ];
    // One content per viewport
    for (kind, content) in contents {
        // A window that cannot register is logged and the rest still install
        if let Err(error) = shell.windows_mut().register(kind, content) {
            log.info(&format!("recorder window content: {error}"));
        }
    }
}
