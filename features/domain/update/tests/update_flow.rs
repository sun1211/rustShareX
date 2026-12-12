//! The 8 cases of the `$TS` E2E file `update-flow.test.ts` (plan row E4) at service level: the same scripted feed and
//! manual clock, without a screen. Original: `GitHubUpdateManager` (flow 01 §8). Ported from: `$TS
//! apps/desktop/e2e/update-flow.test.ts`, `packages/core/test/services/update-service.test.ts` (the IR-03 cases) and
//! `apps/desktop/test/updater.test.ts` (the texts of a refused or failed download).
//!
//! Spec, quoted where each expectation is made. `$TS` = `git show 6f1119d1:<path>`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_feature_update::state::Notice;
use sx_feature_update::{Update, UpdateCheck, UpdateInfo, UpdateSource, UpdateState};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::fake::{
    Exchange, FakeUpdater, LaunchCall, RecordingLauncher, ReplayHttpClient, fake_digest,
};
use sx_platform::updater::Updater;

/// The bytes the fake updater serves for the release.
const PACKAGE: &[u8] = b"installer bytes";
/// Where they are served.
const PACKAGE_URL: &str = "https://example.com/pkg";
/// `update-flow.test.ts:18`: `FIRST_CHECK_DELAY = 60_000`.
const FIRST_CHECK_DELAY_MS: u64 = 60_000;
/// `update-flow.test.ts:53`: `HOUR = 60 * 60 * 1000`.
const HOUR_MS: u64 = 60 * 60 * 1000;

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

/// An installable release (`1.0.0` to `1.1.0`).
fn info() -> UpdateInfo {
    UpdateInfo {
        current_version: "1.0.0".into(),
        latest_version: "1.1.0".into(),
        is_pre_release: false,
        release_url: "https://example.com/releases/tag/v1.1.0".into(),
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

/// Starts the feature over a scripted source; the updater serves [`PACKAGE`] at [`PACKAGE_URL`].
fn rig(answer: UpdateCheck) -> Rig {
    // The scripted source records which channel each check asked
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

    /// `update.configure` the way the app calls it at start-up (`at_startup`) or after a settings save.
    fn configure(&mut self, auto: bool, channel: &str, at_startup: bool) {
        self.ui(
            "update.configure",
            json!({"autoCheck": auto, "channel": channel, "policyDisabled": false,
                   "portable": false, "atStartup": at_startup}),
        );
    }

    /// The state.
    fn state(&self) -> UpdateState {
        self.k.view().get::<UpdateState>().unwrap().clone()
    }

    /// The channels the feed was asked, in order.
    fn channels(&self) -> Vec<String> {
        self.source.channels.lock().unwrap().clone()
    }

    /// Moves the manual clock by `ms` milliseconds.
    fn advance_ms(&mut self, ms: u64) {
        self.k.advance(Duration::from_millis(ms)).unwrap();
    }
}

/// Covers: [FS-01-12][F-UPD-07][F-UPD-01][PS-12]
///
/// Spec `update-flow.test.ts:56-72`: "[PS-12] waits a minute after start, checks once, and then every hour while nothing
/// is newer" - nothing at start-up, nothing at `FIRST_CHECK_DELAY - 1`, one check on `["Release"]` at the minute, none
/// at `HOUR - 1` later, the next at the hour and one more an hour after.
#[test]
fn the_first_check_waits_exactly_a_minute_then_runs_every_hour_on_the_configured_channel() {
    let mut r = rig(UpdateCheck::UpToDate);
    r.configure(true, "Release", true);
    // 1. Nothing is asked at start-up (the network is often not up yet), nor a millisecond before the minute
    assert_eq!(r.channels().len(), 0);
    r.advance_ms(FIRST_CHECK_DELAY_MS - 1);
    assert_eq!(r.channels().len(), 0);
    // 2. At the minute the first check runs, on the configured channel
    r.advance_ms(1);
    assert_eq!(r.channels(), ["Release"]);
    // 3. Just under an hour later nothing new was asked; at the hour mark the next check runs
    r.advance_ms(HOUR_MS - 1);
    assert_eq!(r.channels().len(), 1);
    r.advance_ms(1);
    assert_eq!(r.channels().len(), 2);
    // 4. The one after an hour later
    r.advance_ms(HOUR_MS);
    assert_eq!(r.channels().len(), 3);
}

/// Covers: [FS-01-12][F-UPD-07]
///
/// Spec `update-flow.test.ts:75-85`: "answering No stops further checks for the session" - the question closes and
/// "nothing else is asked, however many hours pass" (`advance(app, 3 * HOUR)`, `checks` has length 1).
#[test]
fn answering_no_closes_the_question_and_nothing_is_asked_in_the_next_three_hours() {
    let mut r = rig(UpdateCheck::UpdateAvailable(info()));
    r.configure(true, "Release", false);
    // 1. The first check found an update and asked
    assert!(r.state().window_open);
    assert_eq!(r.state().question.unwrap().info.latest_version, "1.1.0");
    // 2. No closes the question
    r.ui("update.answer", json!({"yes": false}));
    let s = r.state();
    assert_eq!(
        (s.question, s.window_open, s.session_enabled),
        (None, false, false)
    );
    // 3. Three hours of hourly ticks ask nothing more
    r.advance_ms(3 * HOUR_MS);
    assert_eq!(r.channels().len(), 1);
}

/// Covers: [F-UPD-01][FS-01-12]
///
/// Spec `update-flow.test.ts:104-109`: "the check asks the feed of the configured channel" - "PreRelease is configured,
/// so the first check goes to that channel instead of Release": `checks` equals `["PreRelease"]`.
#[test]
fn the_first_check_asks_the_feed_of_the_configured_channel() {
    let mut r = rig(UpdateCheck::UpToDate);
    r.configure(true, "PreRelease", false);
    assert_eq!(r.channels(), ["PreRelease"]);
}

/// Covers: [FS-01-13][F-UPD-03][F-UPD-08]
///
/// Spec `update-flow.test.ts:113-121`: "a tampered or unsigned artifact is rejected and never installed" - the failure
/// is reported with a text that includes "could not be verified"; `{ downloads: 1, installs: 0 }`. Nothing stays staged.
#[test]
fn a_tampered_download_is_reported_as_could_not_be_verified_and_never_installed() {
    let mut tampered = info();
    // The digest does not match the bytes the release serves
    tampered.sha256 = Some("deadbeef".into());
    let mut r = rig(UpdateCheck::UpdateAvailable(tampered));
    r.configure(true, "Release", false);
    r.ui("update.answer", json!({"yes": true}));
    let s = r.state();
    // 1. The report names the verification failure
    let Some(Notice::Failed(text)) = s.notice else {
        panic!("expected a failure notice, got {:?}", s.notice);
    };
    assert!(text.contains("could not be verified"), "{text:?}");
    // 2. Nothing was staged or applied, and the window is gone
    assert_eq!(r.updater.pending().unwrap(), None);
    assert!(!r.updater.apply_requested());
    assert!(!s.install_pending);
    assert_eq!((s.window_open, s.progress), (false, None));
}

/// Covers: [FS-01-13][F-UPD-03][F-UPD-08]
///
/// Spec `update-flow.test.ts:123-130`: "a verified artifact installs silently" - the download passes the check and the
/// installer is started once (`installs === 1`, `downloads === 1`); flow 01 §8.5 "Install is `quitAndInstall(true,
/// true)`": the staged update is applied when the app quits.
#[test]
fn a_verified_download_is_staged_once_and_applied_on_quit() {
    let mut r = rig(UpdateCheck::UpdateAvailable(info()));
    r.configure(true, "Release", false);
    r.ui("update.answer", json!({"yes": true}));
    // 1. The version of the offer is the one staged
    assert_eq!(r.updater.pending().unwrap().unwrap().version, "1.1.0");
    // 2. It is applied on quit, and the window is gone
    assert!(r.updater.apply_requested());
    let s = r.state();
    assert!(s.install_pending);
    assert_eq!((s.window_open, s.progress, s.notice), (false, None, None));
}

/// Covers: [F-UPD-03][F-UPD-08]
///
/// Spec `updater.test.ts:68-69`: a network failure keeps its own text, "The update could not be downloaded."; it is not
/// reported as unverifiable, and nothing runs.
#[test]
fn a_download_that_fails_is_reported_as_could_not_be_downloaded_and_nothing_runs() {
    // The release points at a URL the updater cannot serve
    let mut gone = info();
    gone.download_url = Some("https://example.com/gone".into());
    let mut r = rig(UpdateCheck::UpdateAvailable(gone));
    r.configure(true, "Release", false);
    r.ui("update.answer", json!({"yes": true}));
    let s = r.state();
    // The notice must be a failure; anything else fails the test
    let Some(Notice::Failed(text)) = s.notice else {
        panic!("expected a failure notice, got {:?}", s.notice);
    };
    // The failure is a download failure, not a verification failure
    assert!(text.contains("could not be downloaded"), "{text:?}");
    assert!(!text.contains("verified"), "{text:?}");
    assert!(!r.updater.apply_requested());
    assert_eq!(
        (s.install_pending, s.window_open, s.progress),
        (false, false, None)
    );
}

/// Covers: [FS-01-13][F-UPD-06]
///
/// Spec `update-flow.test.ts:132-139`: "a portable build opens the release page and downloads nothing" - the release
/// page `…/releases/tag/v99.0.0` is opened, `{ downloads: 0, installs: 0 }`; the question is answered, so the window ends.
#[test]
fn a_portable_build_opens_the_release_page_downloads_nothing_and_closes_the_window() {
    let mut r = rig(UpdateCheck::UpdateAvailable(info()));
    // A portable build
    r.ui(
        "update.configure",
        json!({"autoCheck": true, "channel": "Release", "policyDisabled": false, "portable": true, "atStartup": false}),
    );
    r.ui("update.answer", json!({"yes": true}));
    // 1. The release page of the offered version was opened through the launcher
    assert_eq!(
        r.launcher.calls(),
        [LaunchCall::Url("https://example.com/releases/tag/v1.1.0".into())]
    );
    // 2. Nothing was downloaded, staged or applied
    assert_eq!(r.updater.pending().unwrap(), None);
    assert!(!r.updater.apply_requested());
    // 3. The question is over
    let s = r.state();
    assert_eq!(
        (s.question, s.window_open, s.install_pending),
        (None, false, false)
    );
}

/// Covers: [F-UPD-02][FS-01-12]
///
/// Spec `update-flow.test.ts:87-100`: with AutoCheckUpdate off "the hourly check is not even running" and "no check at
/// all" happens after two hours, at the minute boundary included.
#[test]
fn auto_check_off_never_starts_the_hourly_check_even_at_the_start_up_delay() {
    let mut r = rig(UpdateCheck::UpdateAvailable(info()));
    r.configure(false, "Release", true);
    // 1. Two hours with the clock stepping over the one-minute mark
    r.advance_ms(FIRST_CHECK_DELAY_MS);
    r.advance_ms(2 * HOUR_MS);
    // 2. Nothing runs and nothing was asked
    assert!(!r.state().running);
    assert_eq!(r.channels().len(), 0);
}

/// Covers: [F-UPD-01][PS-12][IR-03]
///
/// Spec `update-service.test.ts:202-213`: "turning the check on in Settings after a start-up with it off checks at once,
/// not after the start-up delay" (Original: `ConfigureAutoUpdate` starts its timer at `TimeSpan.Zero`).
#[test]
fn turning_the_check_on_in_settings_after_a_start_up_with_it_off_checks_at_once() {
    let mut r = rig(UpdateCheck::UpToDate);
    // 1. Start-up with the check off: no timer is made, no delay is spent
    r.configure(false, "Release", true);
    assert_eq!(r.channels().len(), 0);
    // 2. The user turns it on: the check runs now, not a minute later
    r.configure(true, "Release", false);
    assert_eq!(r.channels(), ["Release"]);
}

/// Covers: [F-UPD-01][PS-12][IR-03]
///
/// Spec `update-service.test.ts:215-221`: "a settings save that changes nothing neither restarts the timer nor adds a
/// delay" - the start-up timer keeps its one-minute delay.
#[test]
fn a_settings_save_that_changes_nothing_keeps_the_start_up_timer_and_its_delay() {
    let mut r = rig(UpdateCheck::UpToDate);
    // 1. Started with the check on (the minute of delay is running)
    r.configure(true, "Release", true);
    // 2. A settings save with the same state neither checks now nor restarts the delay
    r.configure(true, "Release", false);
    assert_eq!(r.channels().len(), 0);
    // 3. The one check comes at the minute of the first timer, exactly once
    r.advance_ms(FIRST_CHECK_DELAY_MS - 1);
    assert_eq!(r.channels().len(), 0);
    r.advance_ms(1);
    assert_eq!(r.channels().len(), 1);
}

/// Covers: [F-UPD-03][F-UPD-08]
///
/// Spec `update-host.test.ts:44-46`: after the answer, "later answers are ignored" (`t.host.answer(true)` a second time
/// is harmless): a second Yes while the download runs (a double click) starts no second download and answers `false`.
#[test]
fn a_second_yes_while_the_download_runs_is_ignored() {
    let mut r = rig(UpdateCheck::UpdateAvailable(info()));
    r.configure(true, "Release", false);
    // 1. The first Yes starts the download; its job has not ended (no settle)
    let first =
        r.k.dispatch_as(Origin::Ui, "update.answer", json!({"yes": true}))
            .unwrap();
    assert_eq!(first.output, json!(true));
    // 2. The second Yes finds nothing to answer
    let second =
        r.k.dispatch_as(Origin::Ui, "update.answer", json!({"yes": true}))
            .unwrap();
    assert_eq!(second.output, json!(false));
    // 3. The one download ends: staged and applied once, window closed
    r.k.settle().unwrap();
    let s = r.state();
    assert!(s.install_pending && r.updater.apply_requested());
    assert_eq!((s.window_open, s.progress), (false, None));
}

/// Covers: [F-UPD-03][S-COM-08]
///
/// Spec `update-message-window.tsx:50`: the changelog link calls `openUrl({ url: question.info.releaseUrl })`; the
/// question stays open. `update-message-window.test.tsx:50-52`: the url `https://example.com/r` is opened and the answer
/// is still given afterwards. The window asks the feature for it with the command `update.open_changelog` (no params:
/// the page is the one of the question on screen, never a URL the UI supplies).
#[test]
fn the_changelog_command_opens_the_release_page_of_the_question_on_screen() {
    let mut r = rig(UpdateCheck::UpdateAvailable(info()));
    r.configure(true, "Release", false);
    // 1. The link opens the release page of the offered version
    r.ui("update.open_changelog", json!({}));
    assert_eq!(
        r.launcher.calls(),
        [LaunchCall::Url("https://example.com/releases/tag/v1.1.0".into())]
    );
    // 2. The question is still open and can be answered
    assert!(r.state().question.is_some());
    r.ui("update.answer", json!({"yes": false}));
    assert!(!r.state().window_open);
}

/// Covers: [F-UPD-03][S-COM-08]
///
/// Spec `update-message-window.tsx:50-51`: the link is drawn for the whole life of the window, also while the download
/// runs; with nothing on screen the command opens nothing.
#[test]
fn the_changelog_command_works_while_the_download_runs_and_opens_nothing_without_a_question() {
    let mut r = rig(UpdateCheck::UpdateAvailable(info()));
    // 1. No question yet: the command answers `false` and nothing opens
    let idle =
        r.k.dispatch_as(Origin::Ui, "update.open_changelog", json!({}))
            .unwrap();
    assert_eq!(idle.output, json!(false));
    r.k.settle().unwrap();
    assert!(r.launcher.calls().is_empty());
    // 2. Yes was answered and the download job has not ended (no settle): the link still asks for the page
    r.configure(true, "Release", false);
    r.k.dispatch_as(Origin::Ui, "update.answer", json!({"yes": true}))
        .unwrap();
    assert_eq!(r.state().progress, Some(0));
    let during =
        r.k.dispatch_as(Origin::Ui, "update.open_changelog", json!({}))
            .unwrap();
    assert_eq!(during.output, json!(true));
    // 3. The effects run and the download ends: the page of the offered version was opened once
    r.k.settle().unwrap();
    assert_eq!(
        r.launcher.calls(),
        [LaunchCall::Url("https://example.com/releases/tag/v1.1.0".into())]
    );
}

/// The release list an upstream-feed request would answer: a newer version than the running one.
const UPSTREAM_FEED: &str = r#"[{"tag_name":"v9.9.9","draft":false,"prerelease":false,
    "html_url":"https://github.com/ShareX/ShareX/releases/tag/v9.9.9","assets":[]}]"#;

/// Covers: [F-UPD-01][RF-06]
///
/// Spec flow 01 §8 step 1, "Deviation (X12): ... checks only when `SHAREX_UPDATE_REPOSITORY` (owner/name) is set; unset
/// or the upstream `ShareX/ShareX` yields a "No update feed is configured" failure, so a build never updates from the
/// original project's releases." `$TS updater.test.ts:129-132`: the check "fails without asking the updater" with the
/// message "No update feed is configured for this build."
#[test]
fn a_build_with_no_feed_repository_fails_the_check_without_asking_any_feed() {
    // The test needs the variable unset; a developer shell that sets it must unset it for this run
    assert!(
        std::env::var_os("SHAREX_UPDATE_REPOSITORY").is_none(),
        "unset SHAREX_UPDATE_REPOSITORY to run this test"
    );
    // The HTTP boundary would answer a newer upstream release if it were asked
    let http = ReplayHttpClient::new(vec![Exchange::ok(
        "GET",
        "https://api.github.com/repos/ShareX/ShareX/releases",
        200,
        UPSTREAM_FEED.as_bytes(),
    )]);
    let mut p = fake_platform();
    p.http = Arc::new(http.clone());
    let mut k = TestKernel::with(KernelBuilder::new().add(Update::new(&p, "1.0.0")))
        .platform(p)
        .start()
        .unwrap();
    // A manual check reports its failure
    k.dispatch_as(Origin::Ui, "update.check", json!({"manual": true}))
        .unwrap();
    k.settle().unwrap();
    let s = k.view().get::<UpdateState>().unwrap().clone();
    // 1. The failure is the one the spec names and no question opened
    assert_eq!(
        s.notice,
        Some(Notice::Failed(
            "No update feed is configured for this build.".into()
        ))
    );
    assert!(s.question.is_none());
    // 2. The upstream feed was never requested
    assert_eq!(http.unused().len(), 1, "the upstream feed must not be asked");
}
