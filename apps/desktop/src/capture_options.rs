//! Keeps the options of the auto capture window, the scrolling capture window and the FFmpeg path in step with the settings.
//!
//! Original: `Program.Settings.AutoCapture*` and `TaskSettingsCapture.ScrollingCaptureOptions` (kept in
//! `DefaultTaskSettings.CaptureSettings`), saved with the application settings.
//! Each hook loads the stored values once, at the first frame whose settings are loaded, and writes a change back as soon as
//! the window changed the options (F-AUTO-01, F-SCR-06).

use crate::app::FrameHook;
use serde_json::{Value, json};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_feature_auto_capture::model::AutoCaptureOptions;
use sx_feature_auto_capture::{OptionsSlice, Region};
use sx_feature_scrolling::hub::ScrollingHub;
use sx_feature_settings::SettingsDocs;
use sx_kernel::{Dispatcher, ReadView, Request};
use sx_stitching::{ScrollMethod, ScrollingOptions};

/// The application settings as plain JSON, once they are loaded.
fn application_settings(view: &ReadView) -> Option<Value> {
    let docs = view.get::<SettingsDocs>()?;
    // A document that is not an object has not been read yet
    docs.application.as_object()?;
    serde_json::to_value(&docs.application).ok()
}

/// Writes one member of the application settings; a refused write is left for the next change to repeat.
fn store(dispatcher: &mut Dispatcher, path: &str, value: Value) {
    let _ = dispatcher.dispatch(
        Request::new("settings.set", Origin::Ui)
            .params(json!({ "section": "application", "path": path, "value": value })),
    );
}

/// The stored region: the original keeps a `Rectangle`, and an empty one means the full screen.
fn region_value(region: Option<Region>) -> Value {
    let r = region.unwrap_or(Region {
        x: 0,
        y: 0,
        width: 0,
        height: 0,
    });
    json!({ "X": r.x, "Y": r.y, "Width": r.width, "Height": r.height })
}

/// The region a stored `Rectangle` names; `None` when it is empty.
fn region_of(value: &Value) -> Option<Region> {
    let part = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
    };
    let region = Region {
        x: part("X")?,
        y: part("Y")?,
        width: part("Width")?,
        height: part("Height")?,
    };
    region.is_usable().then_some(region)
}

/// The frame hook of the auto capture options.
pub fn auto_capture_hook() -> FrameHook {
    let mut loaded = false;
    let mut last: Option<AutoCaptureOptions> = None;
    Box::new(move |dispatcher| {
        let view = dispatcher.view();
        // The first frame with loaded settings applies the stored options
        if !loaded {
            // Settings that are not loaded yet are waited for
            let Some(app) = application_settings(&view) else {
                return;
            };
            loaded = true;
            // The window's own command takes each value, so its limits apply to stored values too
            let _ = dispatcher.dispatch(Request::new("auto_capture.configure", Origin::Ui).params(json!({
                "repeatTime": app.get("AutoCaptureRepeatTime"),
                "minimizeToTray": app.get("AutoCaptureMinimizeToTray"),
                "waitUpload": app.get("AutoCaptureWaitUpload"),
            })));
            // A stored rectangle with an area is the region of the runs
            if let Some(region) = app.get("AutoCaptureRegion").and_then(region_of) {
                let _ = dispatcher.dispatch(
                    Request::new("auto_capture.set_region", Origin::Ui).params(json!({ "region": region })),
                );
            }
            // The load is the whole frame's work
            return;
        }
        // Before the options exist there is nothing to compare
        let Some(current) = view.get::<OptionsSlice>().map(|o| o.0.clone()) else {
            return;
        };
        // The first frame after the load only takes note of the options as they are
        let Some(before) = last.replace(current.clone()) else {
            return;
        };
        // Each changed option is written under its own setting
        // The seconds between shots
        if current.repeat_time != before.repeat_time {
            store(dispatcher, "AutoCaptureRepeatTime", json!(current.repeat_time));
        }
        // Hiding the main window while running
        if current.minimize_to_tray != before.minimize_to_tray {
            store(
                dispatcher,
                "AutoCaptureMinimizeToTray",
                json!(current.minimize_to_tray),
            );
        }
        // Waiting for the uploads
        if current.wait_upload != before.wait_upload {
            store(dispatcher, "AutoCaptureWaitUpload", json!(current.wait_upload));
        }
        // The stored region, or none for the full screen
        if current.region != before.region {
            store(dispatcher, "AutoCaptureRegion", region_value(current.region));
        }
    })
}

/// The scroll method a stored name stands for; an unknown name keeps the default.
fn method_of(name: &str) -> ScrollMethod {
    // One stored name per method
    match name {
        "DownArrow" => ScrollMethod::DownArrow,
        "PageDown" => ScrollMethod::PageDown,
        "ScrollMessage" => ScrollMethod::ScrollMessage,
        _ => ScrollMethod::MouseWheel,
    }
}

/// The scrolling options of the stored `ScrollingCaptureOptions` object; members that are missing keep their default.
fn scrolling_options_of(stored: &Value) -> ScrollingOptions {
    let d = ScrollingOptions::default();
    let number = |key: &str, fallback: u64| stored.get(key).and_then(Value::as_u64).unwrap_or(fallback);
    let flag = |key: &str, fallback: bool| stored.get(key).and_then(Value::as_bool).unwrap_or(fallback);
    ScrollingOptions {
        start_delay: number("StartDelay", d.start_delay),
        auto_scroll_top: flag("AutoScrollTop", d.auto_scroll_top),
        scroll_delay: number("ScrollDelay", d.scroll_delay),
        scroll_method: stored
            .get("ScrollMethod")
            .and_then(Value::as_str)
            .map_or(d.scroll_method, method_of),
        scroll_amount: u32::try_from(number("ScrollAmount", u64::from(d.scroll_amount)))
            .unwrap_or(d.scroll_amount),
        auto_ignore_bottom_edge: flag("AutoIgnoreBottomEdge", d.auto_ignore_bottom_edge),
        auto_upload: flag("AutoUpload", d.auto_upload),
        show_region: flag("ShowRegion", d.show_region),
    }
}

/// Where the original and `$TS` keep the scrolling options: `TaskSettingsCapture.ScrollingCaptureOptions` of the default task
/// (`settings.set` path, and the same place as a JSON pointer into the stored document).
const SCROLLING_OPTIONS_PATH: &str = "DefaultTaskSettings.CaptureSettings.ScrollingCaptureOptions";
/// The same place as a JSON pointer.
const SCROLLING_OPTIONS_POINTER: &str = "/DefaultTaskSettings/CaptureSettings/ScrollingCaptureOptions";

/// The frame hook of the scrolling capture options.
pub fn scrolling_hook(hub: Arc<ScrollingHub>) -> FrameHook {
    let mut last: Option<ScrollingOptions> = None;
    Box::new(move |dispatcher| {
        // Settings that are not loaded yet are waited for
        let Some(app) = application_settings(&dispatcher.view()) else {
            return;
        };
        // The first frame with loaded settings applies the stored options
        let Some(before) = last else {
            // The options are a member of the capture settings of the default task, not of the application document itself
            let stored = app
                .pointer(SCROLLING_OPTIONS_POINTER)
                .map_or_else(ScrollingOptions::default, scrolling_options_of);
            hub.set_options(stored);
            last = Some(stored);
            // The load is the whole frame's work
            return;
        };
        let current = hub.snapshot().options;
        // Nothing changed since the last frame
        if current == before {
            return;
        }
        last = Some(current);
        // The whole object is written, member by member
        for (member, value) in [
            ("StartDelay", json!(current.start_delay)),
            ("AutoScrollTop", json!(current.auto_scroll_top)),
            ("ScrollDelay", json!(current.scroll_delay)),
            ("ScrollMethod", json!(current.scroll_method.as_str())),
            ("ScrollAmount", json!(current.scroll_amount)),
            ("AutoIgnoreBottomEdge", json!(current.auto_ignore_bottom_edge)),
            ("AutoUpload", json!(current.auto_upload)),
            ("ShowRegion", json!(current.show_region)),
        ] {
            // The settings schema refuses a path that is not a member of the document, so the nested path is exact
            store(dispatcher, &format!("{SCROLLING_OPTIONS_PATH}.{member}"), value);
        }
    })
}

/// Hands the FFmpeg path of the settings (`FFmpegOptions.OverrideCLIPath`, `CLIPath`) to the recording feature, so the device
/// lists and the checks use the program the user chose (F-REC-14). Applied at the first frame with loaded settings and again
/// after each change.
pub fn ffmpeg_path_hook() -> FrameHook {
    let mut last: Option<(bool, String)> = None;
    Box::new(move |dispatcher| {
        // The options the settings feature published; nothing before the settings load
        let Some(options) = dispatcher
            .view()
            .get::<AppConfigView>()
            .map(|config| config.ffmpeg_options.clone())
            .filter(|options| options.is_object())
        else {
            // Settings that are not loaded yet are waited for
            return;
        };
        // The two members, with the defaults of the document for a missing one
        let next = (
            options
                .get("OverrideCLIPath")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            options
                .get("CLIPath")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        );
        // Nothing changed since the last frame
        if last.as_ref() == Some(&next) {
            return;
        }
        // A refused path (too long, a NUL) is not retried every frame: the next change tries again
        let _ = dispatcher.dispatch(
            Request::new("ffmpeg.configure", Origin::Ui)
                .params(json!({ "overridePath": next.0, "cliPath": next.1 })),
        );
        last = Some(next);
    })
}
