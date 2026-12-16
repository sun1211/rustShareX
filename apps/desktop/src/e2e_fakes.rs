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
        }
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
