//! The update manager's commands on the kernel test harness.
//! Original: `GitHubUpdateManager` (flow 01 §8). Ported from: `$TS update-service.test.ts` (card R4-14).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_feature_update::state::{Notice, Probe};
use sx_feature_update::{Update, UpdateCheck, UpdateInfo, UpdateSource, UpdateState};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::fake::{FakeUpdater, LaunchCall, RecordingLauncher, fake_digest};
use sx_platform::updater::Updater;

/// The bytes the fake updater serves for the release.
const PACKAGE: &[u8] = b"installer bytes";
/// Where they are served.
const PACKAGE_URL: &str = "https://example.com/pkg";

/// A source that answers a scripted check and records the channels asked.
struct Scripted {
    answer: Mutex<UpdateCheck>,
    channels: Mutex<Vec<String>>,
}

impl UpdateSource for Scripted {
    fn check(&self, channel: &str) -> UpdateCheck {
        self.channels.lock().unwrap().push(channel.to_owned());
        self.answer.lock().unwrap().clone()
    }
}

/// An installable release.
fn info() -> UpdateInfo {
    UpdateInfo {
        current_version: "1.0.0".into(),
        latest_version: "1.1.0".into(),
        is_pre_release: false,
        release_url: "https://example.com/release".into(),
        download_url: Some(PACKAGE_URL.into()),
        sha256: Some(fake_digest(PACKAGE)),
    }
}

/// A kernel with the feature and the recorders behind it.
struct Rig {
    k: TestKernel,
    source: Arc<Scripted>,
    updater: FakeUpdater,
    launcher: RecordingLauncher,
}

/// Starts the feature over a scripted source.
fn rig(answer: UpdateCheck) -> Rig {
    // A scripted source records the channels it was asked for.
    let source = Arc::new(Scripted {
        answer: Mutex::new(answer),
        channels: Mutex::new(Vec::new()),
    });
    let updater = FakeUpdater::new();
    updater.serve(PACKAGE_URL, PACKAGE);
    let launcher = RecordingLauncher::new();
    let mut p = fake_platform();
    p.updater = Arc::new(updater.clone());
    p.launcher = Arc::new(launcher.clone());
    let src: Arc<dyn UpdateSource> = source.clone();
    let k = TestKernel::with(KernelBuilder::new().add(Update::with_source(&p, src)))
        .platform(p)
        .start()
        .unwrap();
    Rig {
        k,
        source,
        updater,
        launcher,
    }
}

impl Rig {
    /// Dispatches as the UI, then lets jobs and effects finish.
    fn ui(&mut self, id: &str, params: Value) -> Value {
        let out = self.k.dispatch_as(Origin::Ui, id, params).unwrap().output;
        self.k.settle().unwrap();
        out
    }

    /// `update.configure` with the usual settings.
    fn configure(&mut self, auto: bool, policy: bool, portable: bool, at_startup: bool) {
        self.ui(
            "update.configure",
            json!({"autoCheck": auto, "channel": "Release", "policyDisabled": policy,
                   "portable": portable, "atStartup": at_startup}),
        );
    }

    /// The state.
    fn state(&self) -> UpdateState {
        self.k.view().get::<UpdateState>().unwrap().clone()
    }

    /// How many feed requests were made.
    fn checks(&self) -> usize {
        self.source.channels.lock().unwrap().len()
    }

    /// Answers the open question.
    fn answer(&mut self, yes: bool) {
        self.ui("update.answer", json!({"yes": yes}));
    }
}

/// Covers: [F-UPD-01][F-UPD-02][F-UPD-07]
#[test]
fn allowed_updates_check_at_once_and_every_hour() {
    let mut r = rig(UpdateCheck::UpToDate);
    r.configure(true, false, false, false);
    // Switching the setting on later checks at once (IR-03).
    assert_eq!(r.checks(), 1);
    assert!(r.state().running);
    // Then once per hour.
    r.k.advance(Duration::from_secs(3600)).unwrap();
    assert_eq!(r.checks(), 2);
    r.k.advance(Duration::from_secs(3600)).unwrap();
    assert_eq!(r.checks(), 3);
}

/// Covers: [F-UPD-01][PS-12][IR-03] X15
#[test]
fn the_first_check_at_start_up_waits_a_minute() {
    let mut r = rig(UpdateCheck::UpToDate);
    r.configure(true, false, false, true);
    // Nothing yet: the network is often not up at boot.
    assert_eq!(r.checks(), 0);
    r.k.advance(Duration::from_secs(59)).unwrap();
    assert_eq!(r.checks(), 0);
    r.k.advance(Duration::from_secs(1)).unwrap();
    assert_eq!(r.checks(), 1);
    // Then hourly from there.
    r.k.advance(Duration::from_secs(3600)).unwrap();
    assert_eq!(r.checks(), 2);
}

/// Covers: [F-UPD-02][F-UPD-07]
#[test]
fn policy_or_the_setting_off_never_checks() {
    // DisableUpdateCheck.
    let mut policy = rig(UpdateCheck::UpToDate);
    policy.configure(true, true, false, false);
    policy.k.advance(Duration::from_secs(7200)).unwrap();
    assert_eq!((policy.checks(), policy.state().running), (0, false));
    // AutoCheckUpdate off.
    let mut off = rig(UpdateCheck::UpToDate);
    off.configure(false, false, false, false);
    off.k.advance(Duration::from_secs(7200)).unwrap();
    assert_eq!((off.checks(), off.state().running), (0, false));
}

/// Covers: [F-UPD-02]
#[test]
fn reconfiguring_with_the_same_state_keeps_the_timer_and_turning_off_stops_it() {
    let mut r = rig(UpdateCheck::UpToDate);
    r.configure(true, false, false, false);
    // A settings save with nothing changed must not trigger a new check.
    r.configure(true, false, false, false);
    assert_eq!(r.checks(), 1);
    // The policy switches on: the timer stops.
    r.configure(true, true, false, false);
    assert!(!r.state().running);
    r.k.advance(Duration::from_secs(3600)).unwrap();
    assert_eq!(r.checks(), 1);
}

/// Covers: [F-UPD-03]
#[test]
fn an_available_update_asks_and_yes_stages_it_and_applies_on_quit() {
    let mut r = rig(UpdateCheck::UpdateAvailable(info()));
    r.configure(true, false, false, false);
    // The question is open and flagged as the first of the session.
    let question = r.state().question.unwrap();
    assert_eq!(question.info.latest_version, "1.1.0");
    assert!(question.first);
    assert!(r.state().window_open);
    r.answer(true);
    // Verified, staged and set to apply when the app quits.
    assert!(r.updater.apply_requested());
    let s = r.state();
    assert!(!s.window_open);
    assert_eq!(s.progress, None);
    assert!(s.install_pending);
}

/// Covers: [F-UPD-07]
#[test]
fn answering_no_stops_automatic_checks_for_the_session_but_a_manual_check_still_works() {
    let mut r = rig(UpdateCheck::UpdateAvailable(info()));
    r.configure(true, false, false, false);
    r.answer(false);
    assert!(!r.state().session_enabled);
    // The next hourly tick is silent.
    r.k.advance(Duration::from_secs(3600)).unwrap();
    assert_eq!(r.checks(), 1);
    // A manual check works and asks again, no longer flagged first.
    r.ui("update.check", json!({"manual": true}));
    assert_eq!(r.checks(), 2);
    assert!(!r.state().question.unwrap().first);
}

/// Covers: [F-UPD-06]
#[test]
fn a_portable_build_opens_the_release_page_instead_of_installing() {
    let mut r = rig(UpdateCheck::UpdateAvailable(info()));
    r.configure(true, false, true, false);
    r.answer(true);
    // The page opened and nothing was staged or applied.
    assert!(
        r.launcher
            .calls()
            .contains(&LaunchCall::Url("https://example.com/release".into()))
    );
    assert!(!r.updater.apply_requested());
    assert!(!r.state().install_pending);
}

/// Covers: [F-UPD-08]
#[test]
fn a_tampered_download_is_reported_and_never_installed() {
    let mut tampered = info();
    // The digest does not match the served bytes.
    tampered.sha256 = Some("deadbeef".into());
    let mut r = rig(UpdateCheck::UpdateAvailable(tampered));
    r.configure(true, false, false, false);
    r.answer(true);
    assert!(!r.updater.apply_requested());
    let s = r.state();
    assert!(!s.install_pending);
    assert!(matches!(s.notice, Some(Notice::Failed(_))));
    // The window is closed whatever happened.
    assert!(!s.window_open);
    assert_eq!(s.progress, None);
}

/// Covers: [F-UPD-08]
#[test]
fn a_download_without_digest_or_url_is_refused_without_staging() {
    // Each broken offer is refused on its own.
    for broken in [
        UpdateInfo {
            sha256: None,
            ..info()
        },
        UpdateInfo {
            download_url: None,
            ..info()
        },
    ] {
        let mut r = rig(UpdateCheck::UpdateAvailable(broken));
        r.configure(true, false, false, false);
        r.answer(true);
        // Unverifiable means not installed.
        assert!(!r.updater.apply_requested());
        assert!(matches!(r.state().notice, Some(Notice::Failed(_))));
        assert_eq!(r.updater.pending().unwrap(), None);
    }
}

/// Covers: [F-UPD-01]
#[test]
fn manual_checks_report_up_to_date_or_the_failure_and_automatic_ones_stay_silent() {
    let mut up = rig(UpdateCheck::UpToDate);
    up.ui("update.check", json!({"manual": true}));
    assert_eq!(up.state().notice, Some(Notice::UpToDate));
    let mut failed = rig(UpdateCheck::Failed("offline".into()));
    failed.ui("update.check", json!({"manual": true}));
    assert_eq!(failed.state().notice, Some(Notice::Failed("offline".into())));
    // An automatic check of the same answer leaves no notice.
    let mut silent = rig(UpdateCheck::Failed("offline".into()));
    silent.configure(true, false, false, false);
    assert_eq!(silent.state().notice, None);
}

/// Covers: [S-SHELL-06]
#[test]
fn the_about_probe_reports_without_asking_and_the_link_offers_the_found_update() {
    let mut r = rig(UpdateCheck::UpdateAvailable(info()));
    r.ui("update.probe", json!({}));
    // The probe itself never asks.
    assert_eq!(r.state().probe, Some(Probe::Available));
    assert!(r.state().question.is_none());
    r.ui("update.offer_found", json!({}));
    assert!(r.state().question.is_some());
    // Up to date: the link has nothing to offer.
    let mut up = rig(UpdateCheck::UpToDate);
    up.ui("update.probe", json!({}));
    assert_eq!(up.state().probe, Some(Probe::UpToDate));
    up.ui("update.offer_found", json!({}));
    assert!(up.state().question.is_none());
}

/// Covers: [S-SHELL-06][F-UPD-02]
#[test]
fn the_policy_disables_the_probe_without_a_feed_request() {
    // Policy off, then probe.
    let mut r = rig(UpdateCheck::UpdateAvailable(info()));
    r.configure(false, true, false, false);
    r.ui("update.probe", json!({}));
    assert_eq!(r.state().probe, Some(Probe::Disabled));
    assert_eq!(r.checks(), 0);
}

/// Covers: [F-UPD-07]
#[test]
fn no_tick_or_manual_check_runs_while_the_update_window_is_open() {
    let mut r = rig(UpdateCheck::UpdateAvailable(info()));
    r.configure(true, false, false, false);
    // The question stays unanswered.
    assert!(r.state().window_open);
    r.k.advance(Duration::from_secs(3600)).unwrap();
    assert_eq!(r.checks(), 1);
    r.ui("update.check", json!({"manual": true}));
    assert_eq!(r.checks(), 1);
    // An answer with no question open changes nothing.
    let mut idle = rig(UpdateCheck::UpToDate);
    idle.answer(false);
    assert!(idle.state().session_enabled);
}

/// Covers: [F-UPD-04][S-SET-01]
#[test]
fn install_dev_build_checks_the_dev_channel_whatever_channel_is_chosen() {
    let mut r = rig(UpdateCheck::UpdateAvailable(info()));
    r.ui("update.check", json!({"manual": true, "channel": "Dev"}));
    assert_eq!(*r.source.channels.lock().unwrap(), ["Dev"]);
    // The found build goes through the same question and install.
    r.answer(true);
    assert!(r.updater.apply_requested());
}

/// Covers: [F-UPD-01] owner review 2026-12-28 #14: a check the user asks for says that it runs, before the answer; an automatic one is silent
#[test]
fn a_manual_check_says_that_it_is_checking() {
    let mut r = rig(UpdateCheck::UpToDate);
    // (asked by the user, what is queued at once)
    for (manual, queued) in [(true, 1), (false, 0)] {
        let done =
            r.k.dispatch_as(Origin::Ui, "update.check", json!({ "manual": manual }))
                .unwrap();
        let tips = done
            .follow_ups
            .iter()
            .filter(|f| f.id == "notifications.show_tip")
            .count();
        assert_eq!(tips, queued, "manual: {manual}");
        r.k.settle().unwrap();
    }
}
