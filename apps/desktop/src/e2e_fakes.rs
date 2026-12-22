//! The `SHAREX_E2E_*` switches of the e2e build (App. D §2 "Fakes switched by environment").
//!
//! Original: none. Ported from: `$TS` `apps/desktop/src/main/e2e-env.ts`. Compiled only with the cargo feature `e2e`,
//! so a release build ignores every one of these variables (invariant I14). Each switch keeps its `$TS` name so the
//! E2E ports keep their set-up lines. A switch is read here into a typed value; the card that builds the fake it names
//! consumes it (display capture R5-13, shell stub R5-15, update feed R10, …). Folders apply from now on.

use std::path::PathBuf;

/// Every `SHAREX_E2E_*` switch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct E2eFakes {
    /// `SHAREX_E2E_FAKE_CAPTURE`: a display-layout fixture folder.
    pub fake_capture: Option<PathBuf>,
    /// `SHAREX_E2E_FAKE_WINDOWS`: the window list as JSON.
    pub fake_windows: Option<String>,
    /// `SHAREX_E2E_FAKE_CLOCK`: the scheduler clock is driven by `clock.advance`.
    pub fake_clock: bool,
    /// `SHAREX_E2E_SHELL_STUB`: launcher, explorer and browser record instead of opening.
    pub shell_stub: bool,
    /// `SHAREX_E2E_PERMISSIONS`: permission answers as JSON.
    pub permissions: Option<String>,
    /// `SHAREX_E2E_POLICIES`: policy source as JSON.
    pub policies: Option<String>,
    /// `SHAREX_E2E_UPLOAD_SERVER`: mock server URL; provider hosts are rewritten to it.
    pub upload_server: Option<String>,
    /// `SHAREX_E2E_FAKE_UPDATE`: the update feed as JSON.
    pub fake_update: Option<String>,
    /// `SHAREX_E2E_FAKE_INTEGRATION`: the OS integration registry is a fake.
    pub fake_integration: bool,
    /// `SHAREX_E2E_HOTKEY_PLATFORM`: which OS's hotkey defaults to use.
    pub hotkey_platform: Option<String>,
    /// `SHAREX_E2E_FAKE_SCROLL`: scrolling frames as JSON.
    pub fake_scroll: Option<String>,
    /// `SHAREX_E2E_LOGIN_LAUNCH`: the app was launched at login.
    pub login_launch: bool,
    /// `SHAREX_E2E_START_SCREEN`: the screen to open first.
    pub start_screen: Option<String>,
    /// `SHAREX_E2E_NO_OS_THUMBNAILS`: skip the OS thumbnail service.
    pub no_os_thumbnails: bool,
    /// `SHAREX_E2E_DOCUMENTS`: replaces the documents folder.
    pub documents: Option<PathBuf>,
    /// `SHAREX_E2E_TEMP`: replaces the temp folder.
    pub temp: Option<PathBuf>,
    /// `SHAREX_E2E_EXE_DIR`: replaces the folder of the executable.
    pub exe_dir: Option<PathBuf>,
    /// `SHAREX_E2E_RESOLVE_FOLDER`: a folder-resolution override.
    pub resolve_folder: Option<String>,
    /// `SHAREX_E2E_TOAST_REFRESH_MS`: toast refresh interval.
    pub toast_refresh_ms: Option<u64>,
    /// `SHAREX_E2E_OVERLAY_REFRESH_MS`: overlay refresh interval.
    pub overlay_refresh_ms: Option<u64>,
    /// `SHAREX_E2E_IMAGING_RECYCLE_MS`: imaging worker recycle interval.
    pub imaging_recycle_ms: Option<u64>,
    /// `SHAREX_E2E_FILE_TYPES_DELAY_MS`: file-types lookup delay.
    pub file_types_delay_ms: Option<u64>,
    /// `SHAREX_E2E_GRAB_DELAY_MS`: how long a full-size display grab of the fake screen takes (F7-02: a real grab takes
    /// tens of milliseconds, the fixture none).
    pub grab_delay_ms: Option<u64>,
}

/// A switch is on for `1` or `true`.
fn flag(value: Option<String>) -> bool {
    matches!(value.as_deref(), Some("1" | "true"))
}

/// A non-empty value.
fn text(value: Option<String>) -> Option<String> {
    value.filter(|v| !v.is_empty())
}

/// A non-empty path.
fn path(value: Option<String>) -> Option<PathBuf> {
    text(value).map(PathBuf::from)
}

/// A number of milliseconds; anything unparsable is ignored.
fn millis(value: Option<String>) -> Option<u64> {
    text(value)?.trim().parse().ok()
}

impl E2eFakes {
    /// Reads every switch through `get`.
    pub fn from_env(get: &dyn Fn(&str) -> Option<String>) -> Self {
        Self {
            fake_capture: path(get("SHAREX_E2E_FAKE_CAPTURE")),
            fake_windows: text(get("SHAREX_E2E_FAKE_WINDOWS")),
            fake_clock: flag(get("SHAREX_E2E_FAKE_CLOCK")),
            shell_stub: flag(get("SHAREX_E2E_SHELL_STUB")),
            permissions: text(get("SHAREX_E2E_PERMISSIONS")),
            policies: text(get("SHAREX_E2E_POLICIES")),
            upload_server: text(get("SHAREX_E2E_UPLOAD_SERVER")),
            fake_update: text(get("SHAREX_E2E_FAKE_UPDATE")),
            fake_integration: flag(get("SHAREX_E2E_FAKE_INTEGRATION")),
            hotkey_platform: text(get("SHAREX_E2E_HOTKEY_PLATFORM")),
            fake_scroll: text(get("SHAREX_E2E_FAKE_SCROLL")),
            login_launch: flag(get("SHAREX_E2E_LOGIN_LAUNCH")),
            start_screen: text(get("SHAREX_E2E_START_SCREEN")),
            no_os_thumbnails: flag(get("SHAREX_E2E_NO_OS_THUMBNAILS")),
            documents: path(get("SHAREX_E2E_DOCUMENTS")),
            temp: path(get("SHAREX_E2E_TEMP")),
            exe_dir: path(get("SHAREX_E2E_EXE_DIR")),
            resolve_folder: text(get("SHAREX_E2E_RESOLVE_FOLDER")),
            toast_refresh_ms: millis(get("SHAREX_E2E_TOAST_REFRESH_MS")),
            overlay_refresh_ms: millis(get("SHAREX_E2E_OVERLAY_REFRESH_MS")),
            imaging_recycle_ms: millis(get("SHAREX_E2E_IMAGING_RECYCLE_MS")),
            file_types_delay_ms: millis(get("SHAREX_E2E_FILE_TYPES_DELAY_MS")),
            grab_delay_ms: millis(get("SHAREX_E2E_GRAB_DELAY_MS")),
        }
    }
}

/// A screen that takes `delay` to grab, like a real one: it waits, then answers as the capturer it wraps does.
#[cfg(feature = "e2e")]
pub struct SlowCapturer {
    inner: std::sync::Arc<dyn sx_platform::capture::ScreenCapturer>,
    delay: std::time::Duration,
}

#[cfg(feature = "e2e")]
impl SlowCapturer {
    /// `inner` with every full-size display grab taking `delay` more.
    pub fn new(
        inner: std::sync::Arc<dyn sx_platform::capture::ScreenCapturer>,
        delay: std::time::Duration,
    ) -> Self {
        Self { inner, delay }
    }
}

#[cfg(feature = "e2e")]
impl sx_platform::capture::ScreenCapturer for SlowCapturer {
    fn supports(&self) -> Vec<sx_platform::capture::CaptureSupport> {
        self.inner.supports()
    }

    fn capture_displays(
        &self,
        request: &sx_platform::capture::DisplayCaptureRequest,
        cancel: &dyn sx_contracts::cancel::Cancel,
    ) -> sx_platform::error::PlatformResult<Vec<sx_platform::capture::CapturedFrame>> {
        // A warm-up grab is a corner of the screen and costs nothing here; only the grab a capture waits for is slow
        if request.max_pixels.is_none() {
            std::thread::sleep(self.delay);
        }
        self.inner.capture_displays(request, cancel)
    }

    fn capture_window(
        &self,
        request: &sx_platform::capture::WindowCaptureRequest,
        cancel: &dyn sx_contracts::cancel::Cancel,
    ) -> sx_platform::error::PlatformResult<sx_platform::capture::CapturedFrame> {
        self.inner.capture_window(request, cancel)
    }
}

/// The scripted update feed of `SHAREX_E2E_FAKE_UPDATE` (`$TS` `fake-update-port.ts`): what a release check answers.
#[cfg(feature = "e2e")]
pub struct ScriptedUpdate {
    /// `available`, `up-to-date` or `failed`.
    check: String,
    /// The offered version.
    latest: String,
    /// The offer is a pre-release.
    pre_release: bool,
    /// The running version, reported as the current one.
    current: String,
}

#[cfg(feature = "e2e")]
impl sx_feature_update::UpdateSource for ScriptedUpdate {
    fn check(&self, _channel: &str) -> sx_feature_update::UpdateCheck {
        // The feed's three possible answers
        match self.check.as_str() {
            "failed" => {
                sx_feature_update::UpdateCheck::Failed("The release feed could not be reached.".to_owned())
            }
            "up-to-date" => sx_feature_update::UpdateCheck::UpToDate,
            _ => sx_feature_update::UpdateCheck::UpdateAvailable(sx_feature_update::UpdateInfo {
                current_version: self.current.clone(),
                latest_version: self.latest.clone(),
                is_pre_release: self.pre_release,
                release_url: format!("https://example.invalid/releases/tag/v{}", self.latest),
                download_url: None,
                sha256: None,
            }),
        }
    }
}

/// Reads the feed of `SHAREX_E2E_FAKE_UPDATE` (`{"check":"available"|"up-to-date"|"failed","latestVersion":"99.0.0","isPreRelease":false}`, every key
/// optional; text that is not a JSON object keeps the defaults, as `parseFakeUpdate` does).
#[cfg(feature = "e2e")]
pub fn scripted_update(json: &str, current: &str) -> ScriptedUpdate {
    let value: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    ScriptedUpdate {
        check: value
            .get("check")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("available")
            .to_owned(),
        latest: value
            .get("latestVersion")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("99.0.0")
            .to_owned(),
        pre_release: value
            .get("isPreRelease")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        current: current.to_owned(),
    }
}

/// The height of the whole page the scripted viewport scrolls over (`$TS` `FAKE_PAGE_HEIGHT`).
#[cfg(feature = "e2e")]
const SCROLL_PAGE_HEIGHT: u32 = 240;
/// Rows at the bottom of the viewport that never move, a sticky footer (`$TS` `FAKE_FOOTER_ROWS`).
#[cfg(feature = "e2e")]
const SCROLL_FOOTER_ROWS: u32 = 6;
/// Pixels one unit of the scroll amount moves the page, whatever the method (`$TS` `PIXELS_PER_UNIT`).
#[cfg(feature = "e2e")]
const SCROLL_PIXELS_PER_UNIT: u32 = 15;

/// The stand-in for a scrollable window of `SHAREX_E2E_FAKE_SCROLL=1` (`$TS` `fake-scroll.ts`): a tall picture with a sticky footer that the
/// fake input scrolls, so the scrolling capture can stitch a page without the OS permission or a real window.
#[cfg(feature = "e2e")]
#[derive(Debug, Default)]
pub struct ScrollPage {
    /// How far the page is scrolled, in rows.
    offset: std::sync::atomic::AtomicU32,
}

#[cfg(feature = "e2e")]
impl ScrollPage {
    /// A page at its top.
    pub fn new() -> Self {
        Self::default()
    }

    /// Scrolls the page down by `amount` units.
    pub fn scroll(&self, amount: u32) {
        self.offset.fetch_add(
            amount.saturating_mul(SCROLL_PIXELS_PER_UNIT),
            std::sync::atomic::Ordering::SeqCst,
        );
    }

    /// Scrolls back to the top.
    pub fn to_top(&self) {
        self.offset.store(0, std::sync::atomic::Ordering::SeqCst);
    }

    /// The viewport of `width` x `height` at the current scroll position.
    pub fn grab(&self, width: u32, height: u32) -> Result<sx_raster::RgbaImage, String> {
        // The page ends where the last viewport fits: scrolling further shows the same picture again
        let last = SCROLL_PAGE_HEIGHT.saturating_sub(height);
        let offset = self.offset.load(std::sync::atomic::Ordering::SeqCst).min(last);
        self.offset.store(offset, std::sync::atomic::Ordering::SeqCst);
        let mut data = Vec::with_capacity(width as usize * height as usize * 4);
        // One row at a time, top to bottom
        for y in 0..height {
            // The footer rows are painted in the viewport itself, the rest comes from the page
            let is_footer = y + SCROLL_FOOTER_ROWS >= height;
            // Every pixel of the row
            for x in 0..width {
                // Every page row differs, so the stitcher can find the overlap
                let row = offset + y;
                // The footer is one flat colour, a page row has its own
                let [r, g, b] = if is_footer {
                    [200, 30, 30]
                } else {
                    [
                        (row.wrapping_mul(37).wrapping_add(x) & 255) as u8,
                        (row.wrapping_mul(91).wrapping_add(13) & 255) as u8,
                        (row.wrapping_mul(row).wrapping_shr(2) & 255) as u8,
                    ]
                };
                data.extend_from_slice(&[r, g, b, 255]);
            }
        }
        sx_raster::RgbaImage::new(width, height, data).map_err(|e| e.to_string())
    }
}

/// The fake window list of `SHAREX_E2E_FAKE_WINDOWS` (`{"windows":[{id,title,processName,bounds,parentId?}],"active":id,"refuseWindowSettings":bool?}`) as an
/// inspector, so a test knows which rectangles the region overlay snaps to.
#[cfg(feature = "e2e")]
pub fn scripted_windows(json: &str) -> Result<sx_platform::fake::ScriptedWindowInspector, String> {
    // Readers for numbers and text keep missing keys at their defaults
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let number =
        |v: &serde_json::Value, key: &str| v.get(key).and_then(serde_json::Value::as_f64).unwrap_or(0.0);
    let text = |v: &serde_json::Value, key: &str| {
        v.get(key)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let windows = value
        .get("windows")
        .and_then(serde_json::Value::as_array)
        .map(|list| {
            list.iter()
                .map(|w| {
                    let b = w.get("bounds").cloned().unwrap_or_default();
                    sx_platform::windows::WindowInfo {
                        id: text(w, "id"),
                        title: text(w, "title"),
                        process_name: text(w, "processName"),
                        bounds: sx_geometry::Rect::new(
                            number(&b, "x"),
                            number(&b, "y"),
                            number(&b, "width"),
                            number(&b, "height"),
                        ),
                        is_minimized: w
                            .get("isMinimized")
                            .and_then(serde_json::Value::as_bool)
                            .unwrap_or(false),
                        is_maximized: w
                            .get("isMaximized")
                            .and_then(serde_json::Value::as_bool)
                            .unwrap_or(false),
                        parent_id: w
                            .get("parentId")
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_owned),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let inspector = sx_platform::fake::ScriptedWindowInspector::new();
    inspector.set_windows(windows, value.get("active").and_then(serde_json::Value::as_str));
    // `"refuseWindowSettings": true` makes the controller answer like macOS: no Always on top, no opacity
    if value
        .get("refuseWindowSettings")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
    {
        inspector.refuse_window_settings();
    }
    Ok(inspector)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lookup over fixed pairs.
    fn lookup(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| {
            pairs
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| (*v).to_owned())
        }
    }

    #[test]
    fn nothing_set_means_every_real_service() {
        // No variable: the default value of every switch
        assert_eq!(E2eFakes::from_env(&lookup(&[])), E2eFakes::default());
    }

    #[test]
    fn switches_parse_into_typed_values() {
        let fakes = E2eFakes::from_env(&lookup(&[
            ("SHAREX_E2E_FAKE_CLOCK", "1"),
            ("SHAREX_E2E_SHELL_STUB", "true"),
            ("SHAREX_E2E_LOGIN_LAUNCH", "0"),
            ("SHAREX_E2E_DOCUMENTS", "/tmp/docs"),
            ("SHAREX_E2E_TOAST_REFRESH_MS", "50"),
            ("SHAREX_E2E_OVERLAY_REFRESH_MS", "soon"),
            ("SHAREX_E2E_START_SCREEN", ""),
        ]));
        // `1` and `true` switch on; `0` stays off
        assert!(fakes.fake_clock && fakes.shell_stub && !fakes.login_launch);
        assert_eq!(fakes.documents, Some(PathBuf::from("/tmp/docs")));
        // A number parses; a bad number and an empty text are ignored
        assert_eq!(fakes.toast_refresh_ms, Some(50));
        assert_eq!(fakes.overlay_refresh_ms, None);
        assert_eq!(fakes.start_screen, None);
    }

    /// Covers: [F7-02] the grab delay of the fake screen is a number of milliseconds like the other delays
    #[test]
    fn the_grab_delay_parses_as_milliseconds() {
        let fakes = E2eFakes::from_env(&lookup(&[("SHAREX_E2E_GRAB_DELAY_MS", "400")]));
        assert_eq!(fakes.grab_delay_ms, Some(400));
        let bad = E2eFakes::from_env(&lookup(&[("SHAREX_E2E_GRAB_DELAY_MS", "slow")]));
        assert_eq!(bad.grab_delay_ms, None);
    }

    #[cfg(feature = "e2e")]
    /// Covers: [F-RGN-10] the fake window list keeps children, bounds and the active window
    #[test]
    fn fake_windows_parse_into_an_inspector() {
        use sx_platform::windows::WindowInspector;
        let json = r#"{"windows":[{"id":"101","title":"Notes","processName":"notes","bounds":{"x":20,"y":30,"width":120,"height":80}},{"id":"201","title":"Save","processName":"notes","bounds":{"x":30,"y":40,"width":40,"height":20},"parentId":"101"}],"active":"101"}"#;
        // Parse the sample list, then check hierarchy and the active window
        let inspector = scripted_windows(json).unwrap();
        assert_eq!(inspector.list_windows(false).unwrap().len(), 1);
        let all = inspector.list_windows(true).unwrap();
        assert_eq!(
            (all[1].parent_id.as_deref(), all[1].bounds.width),
            (Some("101"), 40.0)
        );
        assert_eq!(
            inspector.active_window().unwrap().map(|w| w.id),
            Some("101".to_owned())
        );
        assert!(scripted_windows("not json").is_err());
    }

    /// Covers: [UI-F-3-05] the scripted page shows the next rows after a scroll, keeps its footer in place and stops at its end (`$TS`
    /// `fake-scroll.ts`: 240 rows, 6 footer rows, 15 px per unit)
    #[cfg(feature = "e2e")]
    #[test]
    fn the_scripted_page_scrolls_keeps_its_footer_and_stops_at_its_end() {
        let page = ScrollPage::new();
        let row =
            |image: &sx_raster::RgbaImage, y: usize| image.data()[y * 4 * 20..(y * 4 * 20) + 4 * 20].to_vec();
        let top = page.grab(20, 60).unwrap();
        // Two units move the page 30 rows: row 30 of the top view is now row 0
        page.scroll(2);
        let moved = page.grab(20, 60).unwrap();
        assert_eq!(row(&top, 30), row(&moved, 0));
        assert_ne!(row(&top, 0), row(&moved, 0));
        // The six footer rows are the same colour in both views
        assert_eq!(row(&top, 59), row(&moved, 59));
        assert_eq!(&row(&top, 59)[..4], &[200, 30, 30, 255]);
        // Scrolling past the end shows the last view again, and `to_top` goes back
        page.scroll(100);
        let end = page.grab(20, 60).unwrap();
        page.scroll(100);
        assert_eq!(end.data(), page.grab(20, 60).unwrap().data());
        page.to_top();
        assert_eq!(top.data(), page.grab(20, 60).unwrap().data());
    }

    /// Covers: [UI-F-3-04] the scripted update feed reads the three answers and the defaults (`$TS` `parseFakeUpdate`)
    #[cfg(feature = "e2e")]
    #[test]
    fn the_scripted_update_feed_reads_its_answers_and_keeps_the_defaults() {
        use sx_feature_update::{UpdateCheck, UpdateSource};
        // An object overrides the keys it names
        let custom = scripted_update(r#"{"latestVersion":"7.2.1","isPreRelease":true}"#, "1.0.0");
        // Anything but an offer fails the test
        let UpdateCheck::UpdateAvailable(info) = custom.check("Release") else {
            panic!("the scripted feed offers a release");
        };
        assert_eq!(
            (
                info.latest_version.as_str(),
                info.is_pre_release,
                info.current_version.as_str()
            ),
            ("7.2.1", true, "1.0.0")
        );
        // The other two answers
        assert_eq!(
            scripted_update(r#"{"check":"up-to-date"}"#, "1.0.0").check("Release"),
            UpdateCheck::UpToDate
        );
        assert!(matches!(
            scripted_update(r#"{"check":"failed"}"#, "1.0.0").check("Release"),
            UpdateCheck::Failed(_)
        ));
        // The bare flag `1` is not an object: the defaults (an update to 99.0.0)
        // Anything but an offer fails the test
        let UpdateCheck::UpdateAvailable(default) = scripted_update("1", "1.0.0").check("Release") else {
            panic!("the default scenario offers a release");
        };
        assert_eq!(default.latest_version, "99.0.0");
    }
}
