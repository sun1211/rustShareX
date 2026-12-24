//! The permissions commands on the kernel's test harness with the fake platform.
//! Ported from: `$TS packages/core/src/services/permission-service.ts` cases (macOS checklist, request then open,
//! start-up requests, onboarding decision).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, Mutex};
use sx_contracts::origin::Origin;
use sx_feature_permissions::rules::{ChecklistStatus, FfmpegInfo, should_show_onboarding};
use sx_feature_permissions::{Permissions, PermissionsState};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::FakePermissions;
use sx_platform::launcher::Launcher;
use sx_platform::permissions::{PermissionInspector, PermissionKind, PermissionStatus};

/// One shared log of every OS call, in order.
type Log = Arc<Mutex<Vec<String>>>;

/// An inspector that logs requests and can fail reads.
struct LoggingInspector {
    inner: FakePermissions,
    log: Log,
    fail_reads: bool,
}

impl PermissionInspector for LoggingInspector {
    fn status(&self, kind: PermissionKind) -> PlatformResult<PermissionStatus> {
        // The scripted failure.
        if self.fail_reads {
            // An unreadable permission.
            return Err(PlatformError::Invalid("unreadable".to_owned()));
        }
        self.inner.status(kind)
    }

    fn request(&self, kind: PermissionKind) -> PlatformResult<PermissionStatus> {
        self.log.lock().unwrap().push(format!("request {kind:?}"));
        self.inner.request(kind)
    }
}

/// A launcher that logs the opened pane and can fail.
struct LoggingLauncher {
    log: Log,
    fail: bool,
}

impl Launcher for LoggingLauncher {
    fn open_url(&self, url: &str) -> PlatformResult<()> {
        // The call is logged before it can fail, like a real attempt.
        self.log.lock().unwrap().push(format!("open {url}"));
        // The scripted failure.
        if self.fail {
            // No pane to open.
            return Err(PlatformError::Invalid("no pane".to_owned()));
        }
        Ok(())
    }

    fn open_path(&self, _path: &Path) -> PlatformResult<()> {
        Ok(())
    }

    fn reveal(&self, _path: &Path) -> PlatformResult<()> {
        Ok(())
    }
}

/// A started kernel and the fakes behind it.
struct Rig {
    k: TestKernel,
    perms: FakePermissions,
    log: Log,
}

/// A kernel with the feature installed; the options say how the OS misbehaves.
fn rig(fail_reads: bool, fail_open: bool) -> Rig {
    // The fake OS and the log both fakes write to.
    let perms = FakePermissions::new();
    let log: Log = Arc::default();
    let mut p = fake_platform();
    p.permissions = Arc::new(LoggingInspector {
        inner: perms.clone(),
        log: log.clone(),
        fail_reads,
    });
    p.launcher = Arc::new(LoggingLauncher {
        log: log.clone(),
        fail: fail_open,
    });
    let k = TestKernel::with(KernelBuilder::new().add(Permissions::new(&p)))
        .platform(p)
        .start()
        .unwrap();
    Rig { k, perms, log }
}

impl Rig {
    /// Dispatches as the UI, lets the effects finish and returns the output.
    fn ui(&mut self, id: &str, params: Value) -> Value {
        let out = self.k.dispatch_as(Origin::Ui, id, params).unwrap().output;
        self.k.settle().unwrap();
        out
    }

    /// The state.
    fn state(&self) -> PermissionsState {
        self.k.view().get::<PermissionsState>().unwrap().clone()
    }

    /// The status of a row.
    fn status(&self, id: &str) -> Option<ChecklistStatus> {
        self.state().items.iter().find(|i| i.id == id).map(|i| i.status)
    }

    /// The calls so far.
    fn calls(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
}

const SCREEN_PANE: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture";

/// Covers: [S-NEW-01]
#[test]
fn macos_checklist_has_five_rows_in_order_with_mapped_statuses() {
    let mut r = rig(false, false);
    r.perms
        .set(PermissionKind::ScreenRecording, PermissionStatus::Granted);
    r.perms
        .set(PermissionKind::Accessibility, PermissionStatus::Denied);
    r.ui("permissions.refresh", json!({ "os": "macos" }));
    let ids: Vec<String> = r.state().items.iter().map(|i| i.id.clone()).collect();
    assert_eq!(
        ids,
        [
            "permission:screen-recording",
            "permission:accessibility",
            "permission:input-monitoring",
            "permission:microphone",
            "permission:camera",
            "hotkeys"
        ]
    );
    assert_eq!(
        r.status("permission:screen-recording"),
        Some(ChecklistStatus::Granted)
    );
    assert_eq!(
        r.status("permission:accessibility"),
        Some(ChecklistStatus::Missing)
    );
    // Never asked counts as missing too.
    assert_eq!(
        r.status("permission:input-monitoring"),
        Some(ChecklistStatus::Missing)
    );
    // Not used by the recorder: not needed.
    assert_eq!(
        r.status("permission:microphone"),
        Some(ChecklistStatus::NotNeeded)
    );
}

/// Covers: [S-NEW-01]
#[test]
fn microphone_and_camera_count_when_the_recorder_needs_them() {
    let mut r = rig(false, false);
    // Microphone granted; camera left undecided.
    r.perms.set(PermissionKind::Microphone, PermissionStatus::Granted);
    r.ui(
        "permissions.refresh",
        json!({ "os": "macos", "inputs": { "needsMicrophone": true, "needsCamera": true } }),
    );
    assert_eq!(r.status("permission:microphone"), Some(ChecklistStatus::Granted));
    assert_eq!(r.status("permission:camera"), Some(ChecklistStatus::Missing));
}

/// Covers: [S-NEW-01]
#[test]
fn windows_and_linux_have_no_permission_rows() {
    // Both OSes without permission pages.
    for os in ["windows", "linux"] {
        let mut r = rig(false, false);
        r.ui("permissions.refresh", json!({ "os": os }));
        let ids: Vec<String> = r.state().items.iter().map(|i| i.id.clone()).collect();
        assert_eq!(ids, ["hotkeys"], "{os}");
    }
}

/// Covers: [S-NEW-01]
#[test]
fn unreadable_permissions_are_warnings_never_granted() {
    let mut r = rig(true, false);
    r.ui("permissions.refresh", json!({ "os": "macos" }));
    assert_eq!(
        r.status("permission:screen-recording"),
        Some(ChecklistStatus::Warning)
    );
    // A warning alone does not make the window come back once it is done.
    r.ui("permissions.mark_onboarding_done", json!({}));
    assert!(!r.state().show_onboarding);
}

/// Covers: [S-NEW-01]
#[test]
fn ffmpeg_and_hotkey_rows() {
    // Two failed hotkeys and a found FFmpeg.
    let mut r = rig(false, false);
    r.ui(
        "permissions.refresh",
        json!({ "os": "windows", "inputs": {
            "failedHotkeys": 2,
            "ffmpeg": { "found": true, "path": "/bin/ffmpeg", "version": "7.1" } } }),
    );
    let state = r.state();
    let ffmpeg = state.items.iter().find(|i| i.id == "ffmpeg").unwrap();
    // Found: granted, with path and version.
    assert_eq!(ffmpeg.status, ChecklistStatus::Granted);
    assert_eq!(ffmpeg.detail.as_deref(), Some("/bin/ffmpeg 7.1"));
    let hotkeys = state.items.iter().find(|i| i.id == "hotkeys").unwrap();
    assert_eq!(hotkeys.status, ChecklistStatus::Warning);
    assert_eq!(hotkeys.detail.as_deref(), Some("2"));
    assert!(!hotkeys.can_open_settings);
    // A missing FFmpeg is a missing row without a settings page.
    r.ui(
        "permissions.refresh",
        json!({ "os": "windows", "inputs": { "ffmpeg": { "found": false } } }),
    );
    let state = r.state();
    let ffmpeg = state.items.iter().find(|i| i.id == "ffmpeg").unwrap();
    assert_eq!(
        (ffmpeg.status, ffmpeg.can_open_settings),
        (ChecklistStatus::Missing, false)
    );
}

/// Covers: [UI-F-8-03][S-NEW-02] the app gives the checklist a lookup of FFmpeg; every refresh asks it again (`$TS`
/// `permission-service.ts` calls its `ffmpeg()` hook on each `checklist()`), so an FFmpeg installed later shows on the next refresh
#[test]
fn every_refresh_asks_the_ffmpeg_lookup_again() {
    // The answer the lookup gives, changed between two refreshes
    let answer = Arc::new(Mutex::new(FfmpegInfo::default()));
    let asked = Arc::new(Mutex::new(0_u32));
    let (lookup_answer, lookup_asked) = (answer.clone(), asked.clone());
    let p = fake_platform();
    let mut k = TestKernel::with(
        KernelBuilder::new().add(Permissions::new(&p).with_ffmpeg(Arc::new(move || {
            // One more question; the current answer
            *lookup_asked.lock().unwrap() += 1;
            lookup_answer.lock().unwrap().clone()
        }))),
    )
    .platform(p)
    .start()
    .unwrap();
    let row = |k: &TestKernel| {
        k.view()
            .get::<PermissionsState>()
            .unwrap()
            .items
            .iter()
            .find(|i| i.id == "ffmpeg")
            .map(|i| (i.status, i.detail.clone()))
    };
    // 1. Nothing found: the row is there and missing (the request names no FFmpeg input)
    k.dispatch_as(Origin::Ui, "permissions.refresh", json!({ "os": "macos" }))
        .unwrap();
    k.settle().unwrap();
    assert_eq!(row(&k), Some((ChecklistStatus::Missing, None)));
    // 2. FFmpeg appears; the next refresh shows it with its path and version
    *answer.lock().unwrap() = FfmpegInfo {
        found: true,
        path: Some("/opt/homebrew/bin/ffmpeg".to_owned()),
        version: Some("7.1".to_owned()),
    };
    k.dispatch_as(Origin::Ui, "permissions.refresh", json!({ "os": "macos" }))
        .unwrap();
    k.settle().unwrap();
    assert_eq!(
        row(&k),
        Some((
            ChecklistStatus::Granted,
            Some("/opt/homebrew/bin/ffmpeg 7.1".to_owned())
        ))
    );
    // 3. One question per refresh
    assert_eq!(*asked.lock().unwrap(), 2);
}

/// Covers: [S1-4] a refresh that says it needs no FFmpeg lookup does not run it (the start-up refresh: looking FFmpeg up runs
/// `ffmpeg -version`, a child process before the tray is ready); the next ordinary refresh asks it and the row appears.
#[test]
fn a_refresh_without_the_ffmpeg_lookup_does_not_ask_it() {
    let asked = Arc::new(Mutex::new(0_u32));
    let lookup_asked = asked.clone();
    let p = fake_platform();
    let mut k = TestKernel::with(
        KernelBuilder::new().add(Permissions::new(&p).with_ffmpeg(Arc::new(move || {
            // One more question
            *lookup_asked.lock().unwrap() += 1;
            FfmpegInfo::default()
        }))),
    )
    .platform(p)
    .start()
    .unwrap();
    let has_row = |k: &TestKernel| {
        k.view()
            .get::<PermissionsState>()
            .unwrap()
            .items
            .iter()
            .any(|i| i.id == "ffmpeg")
    };
    // 1. The start-up refresh: the permissions are read, FFmpeg is not asked, and the checklist has no FFmpeg row yet
    k.dispatch_as(
        Origin::Launch,
        "permissions.refresh",
        json!({ "os": "macos", "lookupFfmpeg": false }),
    )
    .unwrap();
    k.settle().unwrap();
    assert_eq!(
        *asked.lock().unwrap(),
        0,
        "the start-up refresh ran the FFmpeg lookup"
    );
    assert!(!has_row(&k));
    // 2. An ordinary refresh (a window that gained the focus) asks once and shows the row
    k.dispatch_as(Origin::Ui, "permissions.refresh", json!({ "os": "macos" }))
        .unwrap();
    k.settle().unwrap();
    assert_eq!(*asked.lock().unwrap(), 1);
    assert!(has_row(&k));
}

/// Covers: [S-NEW-02]
#[test]
fn open_settings_requests_first_then_opens_the_pane() {
    let mut r = rig(false, false);
    r.ui("permissions.refresh", json!({ "os": "macos" }));
    r.ui(
        "permissions.open_settings",
        json!({ "permission": "screen-recording" }),
    );
    assert_eq!(
        r.calls(),
        [
            "request ScreenRecording".to_owned(),
            format!("open {SCREEN_PANE}")
        ]
    );
    // The fake grants on request, and the checklist was re-read.
    assert_eq!(
        r.status("permission:screen-recording"),
        Some(ChecklistStatus::Granted)
    );
}

/// Covers: [S-NEW-02]
#[test]
fn open_settings_does_nothing_off_macos() {
    let mut r = rig(false, false);
    r.ui("permissions.refresh", json!({ "os": "windows" }));
    r.ui(
        "permissions.open_settings",
        json!({ "permission": "screen-recording" }),
    );
    assert!(r.calls().is_empty());
}

/// Covers: [S-NEW-02]
#[test]
fn a_failing_pane_never_fails_the_command() {
    // The pane cannot open.
    let mut r = rig(false, true);
    r.ui("permissions.refresh", json!({ "os": "macos" }));
    let done =
        r.k.dispatch_as(
            Origin::Ui,
            "permissions.open_settings",
            json!({ "permission": "camera" }),
        )
        .unwrap();
    r.k.settle().unwrap();
    assert_eq!(done.output, Value::Null);
    assert_eq!(r.calls().len(), 2);
}

/// Covers: [S-NEW-02]
#[test]
fn start_requests_only_undecided_capture_permissions_on_macos() {
    let mut r = rig(false, false);
    r.perms
        .set(PermissionKind::Accessibility, PermissionStatus::Granted);
    r.perms
        .set(PermissionKind::Microphone, PermissionStatus::NotDetermined);
    r.ui("permissions.request_missing", json!({ "os": "macos" }));
    // Screen recording was undecided; accessibility was granted and microphone is not a start-up permission.
    assert_eq!(r.calls(), ["request ScreenRecording".to_owned()]);
    r.ui("permissions.request_missing", json!({ "os": "windows" }));
    assert_eq!(r.calls().len(), 1);
}

/// Covers: [S-NEW-02]
#[test]
fn start_opens_the_pane_only_when_asked_and_missing() {
    let mut r = rig(false, false);
    // The setting is off by default.
    r.ui("permissions.open_missing_settings", json!({ "os": "macos" }));
    assert!(r.calls().is_empty());
    // Off macOS nothing opens.
    r.ui(
        "permissions.open_missing_settings",
        json!({ "os": "linux", "openSettingsAtStart": true }),
    );
    assert!(r.calls().is_empty());
    // Granted: nothing to open.
    r.perms
        .set(PermissionKind::ScreenRecording, PermissionStatus::Granted);
    r.ui(
        "permissions.open_missing_settings",
        json!({ "os": "macos", "openSettingsAtStart": true }),
    );
    assert!(r.calls().is_empty());
    // Denied: request, then open.
    r.perms
        .set(PermissionKind::ScreenRecording, PermissionStatus::Denied);
    r.ui(
        "permissions.open_missing_settings",
        json!({ "os": "macos", "openSettingsAtStart": true }),
    );
    assert_eq!(
        r.calls(),
        [
            "request ScreenRecording".to_owned(),
            format!("open {SCREEN_PANE}")
        ]
    );
}

/// Covers: [S-NEW-02]
#[test]
fn onboarding_decision() {
    let mut r = rig(false, false);
    // A missing permission shows the window, and the done marker does not hide it.
    r.ui(
        "permissions.refresh",
        json!({ "os": "macos", "onboardingDone": true }),
    );
    assert!(r.state().show_onboarding);
    // All granted and nothing failed: no window.
    for kind in [
        PermissionKind::ScreenRecording,
        PermissionKind::Accessibility,
        PermissionKind::InputMonitoring,
    ] {
        r.perms.set(kind, PermissionStatus::Granted);
    }
    r.perms.set(PermissionKind::Microphone, PermissionStatus::Granted);
    r.ui(
        "permissions.refresh",
        json!({ "os": "macos", "onboardingDone": false }),
    );
    assert!(!r.state().show_onboarding);
    // Windows: only a failed hotkey shows it, and once done it stays away.
    r.ui(
        "permissions.refresh",
        json!({ "os": "windows", "onboardingDone": false, "inputs": { "failedHotkeys": 1 } }),
    );
    assert!(r.state().show_onboarding);
    r.ui("permissions.mark_onboarding_done", json!({}));
    assert!(!r.state().show_onboarding);
    assert!(r.state().onboarding_done);
}

/// Covers: [S-NEW-02]
#[test]
fn empty_checklist_needs_no_onboarding() {
    assert!(!should_show_onboarding(&[], false));
    assert!(!should_show_onboarding(&[], true));
}

/// U-U11-1: only macOS without both permissions records no clicks. Covers: [F-RL-REC-15]
#[test]
fn the_studio_misses_clicks_only_on_macos_without_a_permission() {
    use sx_contracts::os::Os;
    use sx_feature_permissions::rules::{Reading as R, studio_misses_clicks};
    // The system, Accessibility, Input Monitoring, and whether clicks are missing
    for (os, accessibility, monitoring, missing) in [
        (Os::Macos, R::Denied, R::NotDetermined, true),
        (Os::Macos, R::NotDetermined, R::Denied, true),
        (Os::Macos, R::Granted, R::Denied, false),
        (Os::Macos, R::Denied, R::Granted, false),
        (Os::Macos, R::Unknown, R::Denied, false),
        (Os::Windows, R::Denied, R::Denied, false),
        (Os::Linux, R::NotApplicable, R::NotApplicable, false),
    ] {
        let answer = studio_misses_clicks(os, accessibility, monitoring);
        assert_eq!(answer, missing, "{os:?} {accessibility:?} {monitoring:?}");
    }
}
