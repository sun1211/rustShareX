//! Registers the windows of the Studio (S-STU-01, S-STU-10) and their strings (X19, plan v8 K-08, U-05). The pill shows what the
//! recorder does; the features do not know each other, so this host stands between them.

use crate::logging::Logger;
use egui::{Pos2, Rect, pos2, vec2};
use serde_json::Value;
use std::sync::Arc;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_feature_permissions::rules::{PermissionName, Reading, studio_misses_clicks};
use sx_feature_recording::commands::RecordingState;
use sx_feature_recording::hub::RecorderHub;
use sx_feature_settings::SettingsDocs;
use sx_feature_studio::STUDIO_EN;
use sx_feature_studio::commands::chosen_ffmpeg;
use sx_feature_studio::hub::{StudioHub, Waker};
use sx_feature_studio::hud_model::{HudInput, PreviewLook};
use sx_feature_studio::ui::hud::{HudHost, HudWindow};
use sx_feature_studio::ui::shell::StudioWindow;
use sx_feature_studio::ui::webcam_preview::{WebcamPreview, WebcamWindow};
use sx_kernel::ReadView;
use sx_platform::bundle::Platform;
use sx_platform::displays::Displays;
use sx_platform::permissions::PermissionInspector;
use sx_recording_model::setup_bar::SetupCapture;
use sx_shell::windows::WindowContent;
use sx_shell::{Shell, ViewportKind};

/// The pill over the recorder, the settings and the displays.
struct DesktopHud {
    recorder: Arc<RecorderHub>,
    displays: Arc<dyn Displays>,
    permissions: Arc<dyn PermissionInspector>,
}

impl HudHost for DesktopHud {
    fn input(&self, view: &ReadView) -> HudInput {
        let recorder = self.recorder.snapshot();
        let input = HudInput {
            state: recorder.state,
            countdown: recorder.countdown,
            asking: recorder.asking_abort,
            ..HudInput::default()
        };
        // Without the feature's state nothing was chosen and nothing listed
        let Some(state) = view.get::<RecordingState>() else {
            return input;
        };
        HudInput {
            studio: state.studio,
            running: state.running,
            picking: state.picking_source,
            source: state.studio_source.clone(),
            devices: state.devices.clone(),
            listing: state.listing,
            preview: preview_look(view),
            // Two programs can read one camera at a time on macOS (measured, U-09); the others were not measured
            shares_camera: cfg!(target_os = "macos"),
            hides_pill: view
                .get::<AppConfigView>()
                .and_then(|config| config.menu_settings.get("StudioHideHud")?.as_bool())
                .unwrap_or(input.hides_pill),
            ..input
        }
    }

    fn draft(&self, settings: &Value) -> SetupCapture {
        sx_feature_recording::settings::setup_capture(settings)
    }

    fn saved(&self, view: &ReadView) -> Option<Pos2> {
        stored_point(view, "StudioHudPosition").map(|(x, y)| pos2(x, y))
    }

    fn is_on_display(&self, point: Pos2) -> bool {
        // Displays the OS will not list hold no point
        let listed = self.displays.list().unwrap_or_default();
        crate::main_bounds::point_on_display(&listed, f64::from(point.x), f64::from(point.y))
    }

    fn work_area(&self) -> Option<Rect> {
        let list = self.displays.list().ok()?;
        // The main display, else the first one listed
        let display = list.iter().find(|d| d.is_primary).or_else(|| list.first())?;
        let area = display.work_area_points();
        Some(Rect::from_min_size(
            pos2(area.x as f32, area.y as f32),
            vec2(area.width as f32, area.height as f32),
        ))
    }

    fn answer_cancel(&self, yes: bool) {
        self.recorder.answer_abort(yes);
    }

    fn misses_clicks(&self) -> bool {
        let read = |name: PermissionName| {
            let status = self.permissions.status(name.kind());
            status.map_or(Reading::Unknown, Reading::of)
        };
        studio_misses_clicks(
            crate::compose::current_os(),
            read(PermissionName::Accessibility),
            read(PermissionName::InputMonitoring),
        )
    }

    fn ffmpeg(&self, view: &ReadView) -> Option<String> {
        view.get::<AppConfigView>().and_then(chosen_ffmpeg)
    }
}

/// A point of the application settings; the default `0, 0` means that nothing was stored.
fn stored_point(view: &ReadView, key: &str) -> Option<(f32, f32)> {
    let docs = view.get::<SettingsDocs>()?;
    let point = docs.application.as_object()?.get(key)?.as_object()?;
    let place = (point.get("X")?.as_f64()? as f32, point.get("Y")?.as_f64()? as f32);
    (place != (0.0, 0.0)).then_some(place)
}

/// How the picture of the camera is shown; what is missing or unknown gets its default.
fn preview_look(view: &ReadView) -> PreviewLook {
    let usual = PreviewLook::default();
    // Without the settings the defaults hold
    let Some(docs) = view.get::<SettingsDocs>() else {
        return usual;
    };
    let read = |key: &str| docs.application.as_object().and_then(|app| app.get(key));
    let flag = |key: &str, usual: bool| read(key).and_then(|value| value.as_bool()).unwrap_or(usual);
    let shape = read("StudioWebcamPreviewShape").and_then(|value| value.as_str());
    PreviewLook {
        shown: flag("StudioWebcamPreview", usual.shown),
        shape: shape
            .and_then(|name| serde_json::from_value(Value::from(name)).ok())
            .unwrap_or(usual.shape),
        docked: flag("StudioWebcamPreviewDocked", usual.docked),
        place: stored_point(view, "StudioWebcamPreviewPosition"),
    }
}

/// The windows over the hubs of the features; `waker` asks the UI for a frame when a picture is ready.
pub fn install_studio_windows(
    shell: &mut Shell,
    log: &Logger,
    (hub, waker): (Arc<StudioHub>, Waker),
    recorder: Arc<RecorderHub>,
    platform: &Platform,
) {
    // Kept as text until a key is missing from the parsed catalogs (row K7-03)
    shell.i18n_mut().add_lazy_resource("en", "studio", STUDIO_EN);
    let preview = WebcamPreview::new(hub.camera_preview());
    preview.camera.set_waker(Arc::clone(&waker));
    hub.set_waker(waker);
    let hud = Arc::new(DesktopHud {
        recorder,
        displays: Arc::clone(&platform.displays),
        permissions: Arc::clone(&platform.permissions),
    });
    let contents: [(ViewportKind, Box<dyn WindowContent>); 3] = [
        (ViewportKind::Studio, Box::new(StudioWindow::new(hub))),
        (
            ViewportKind::StudioHud,
            Box::new(HudWindow::new(hud, Arc::clone(&preview))),
        ),
        (ViewportKind::StudioWebcam, Box::new(WebcamWindow::new(preview))),
    ];
    // One content per window
    for (kind, content) in contents {
        // A window that cannot register is logged and the rest still install
        if let Err(error) = shell.windows_mut().register(kind, content) {
            log.info(&format!("studio window content: {error}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The recording leaves windows out by their title, and the shell gives every window the id of its kind. Covers: [F-RL-REC-09]
    #[test]
    fn the_recording_knows_the_windows_of_the_studio() {
        let kinds = [ViewportKind::StudioHud, ViewportKind::StudioWebcam];
        assert_eq!(
            sx_feature_recording::studio::OWN_WINDOWS,
            kinds.map(|kind| kind.id())
        );
    }
}
