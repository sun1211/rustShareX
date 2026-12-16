//! The desktop app opens the update window: a release the feed reports as newer shows the "update-message" window, its
//! answers reach the updater, and a build with no feed repository checks nothing (plan E4, S-COM-08, deviation X12).
//!
//! Bug (E4 gap): `sx-feature-update` has the window (`UpdateWindow`, `UPDATE_EN`) but the desktop app never registers its
//! content or its strings, so the shell has nothing to open for the `update-message` kind and a found update is never asked.
//!
//! Spec (source of truth; `$TS` = commit `6f1119d1`, read with `git show 6f1119d1:<path>`):
//! - The window kind is `update-message` (`crates/shell/src/kinds.rs:127`, 400x240); the `$TS` E2E opens it with
//!   `windowPage(app, "update-message", "update-yes")` (`apps/desktop/e2e/update-flow.test.ts:78`).
//! - `packages/ui-dom/src/update/update-message-window.tsx:37` the title "ShareX update is available"; `:44` and `:46` the rows
//!   "Current version" and "Latest version" with `info.currentVersion` and `info.latestVersion`; `:73` the question "Would you
//!   like to download and install it?"; `:41` the buttons "Yes" and "No"; `:50` the link "View changelog".
//! - `apps/desktop/src/main/update-host.ts:39-43` `ask` publishes the question and opens the window; `update-service.ts:80-110`
//!   the window stays for the whole question and the install, and goes away when the flow ends (`finally`).
//! - `update-flow.test.ts:75-85` "answering No stops further checks for the session": No closes the question window;
//!   `:123-130` "a verified artifact installs silently": Yes on an installer build downloads once (`downloads` is 1).
//! - `docs/flow/01-app-lifecycle.md` section 8 item 1 (deviation X12) and `apps/desktop/test/updater.test.ts:129-132`: with no
//!   feed repository the check "fails without asking the updater" with the message "No update feed is configured for this
//!   build."; `update-service.ts:121-122` only a manual check reports it, `:116-118` only an available update asks.
//!
//! The rig is the real app: `compose` on the fake platform, the real shell with every window `install_main_window` registers,
//! drawn in a kittest harness with embedded viewports. Only the OS and the network are fakes: the updater (it records its
//! `stage` calls) and the HTTP client (it records the URLs asked and always fails).
//!
//! Interface limit: `Update::new` reads `SHAREX_UPDATE_REPOSITORY` from the process environment, not from the `env` closure
//! `compose` takes, so a test cannot give one `compose` a feed repository without changing the process environment (which
//! races with the other tests of this file). The feed's answer is therefore delivered as the command the feed's job sends,
//! `update.checked` (origin `Job`); what the feed itself reads and decides is covered by `features/domain/update/tests`.
//! The no-repository test runs on the unset variable and fails with a clear message when the environment sets it.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use sharex_desktop::app::{SettingsExtras, install_main_window};
use sharex_desktop::app_host::DesktopHost;
use sharex_desktop::capture_bridge::MenuTargets;
use sharex_desktop::compose::compose;
use sharex_desktop::logging::Logger;
use sharex_desktop::settings_host::PlatformIntegrations;
use sharex_desktop::task_lists::TaskLists;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sx_contracts::origin::Origin;
use sx_feature_main_window::ui::Files;
use sx_feature_update::state::Notice;
use sx_feature_update::{UpdateCheck, UpdateInfo, UpdateState};
use sx_kernel::scheduler::SystemClock;
use sx_kernel::testing::fake_platform;
use sx_kernel::{Dispatcher, Request};
use sx_menu_model::Capabilities;
use sx_platform::bundle::Platform;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::{FakeUpdater, fake_digest};
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest, HttpResponse};
use sx_platform::updater::{StagedUpdate, Updater};
use sx_shell::{Shell, ViewportKind};

/// The personal folder of the app under test; the platform file system is in memory, so nothing is written there.
const PERSONAL: &str = "/update-window/personal";
/// What the fake updater serves at [`PACKAGE_URL`].
const PACKAGE: &[u8] = b"installer bytes";
/// Where the offered installer is.
const PACKAGE_URL: &str = "https://example.com/releases/download/v99.0.0/ShareX-macos-arm64.pkg";
/// `updater.test.ts:132` and `updater.ts:65`: the failure of a check on a build with no feed repository.
const NO_FEED: &str = "No update feed is configured for this build.";
/// `update-message-window.tsx:37`.
const TITLE: &str = "ShareX update is available";

/// An updater that records every `stage` call (the start of a download) and serves the files of a [`FakeUpdater`].
#[derive(Clone, Default)]
struct RecordingUpdater {
    inner: FakeUpdater,
    stages: Arc<Mutex<Vec<(String, String, String)>>>,
}

impl RecordingUpdater {
    /// The downloads started so far as (version, url, digest), oldest first.
    fn stages(&self) -> Vec<(String, String, String)> {
        self.stages.lock().unwrap().clone()
    }
}

impl Updater for RecordingUpdater {
    fn stage(&self, version: &str, url: &str, sha256: &str) -> PlatformResult<StagedUpdate> {
        // The call is recorded first, so a download that fails afterwards still counts as started
        self.stages
            .lock()
            .unwrap()
            .push((version.to_owned(), url.to_owned(), sha256.to_owned()));
        self.inner.stage(version, url, sha256)
    }

    fn pending(&self) -> PlatformResult<Option<StagedUpdate>> {
        self.inner.pending()
    }

    fn apply_on_quit(&self) -> PlatformResult<()> {
        self.inner.apply_on_quit()
    }
}

/// An HTTP client that never reaches a network: it records the URL of each request and fails it.
#[derive(Clone, Default)]
struct RecordingHttp {
    urls: Arc<Mutex<Vec<String>>>,
}

impl RecordingHttp {
    /// The URLs asked so far, oldest first.
    fn urls(&self) -> Vec<String> {
        self.urls.lock().unwrap().clone()
    }
}

impl HttpClient for RecordingHttp {
    fn request(&self, request: &HttpRequest, _options: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        self.urls.lock().unwrap().push(request.url.clone());
        Err(PlatformError::Io("no network in tests".to_owned()))
    }
}

/// What the app is made of before the shell exists: the shell needs the egui context of the first frame.
struct Parts {
    dispatcher: Dispatcher,
    platform: Platform,
    capabilities: Capabilities,
}

impl Parts {
    /// The shell with every window the app registers (`install_main_window`), as `show` builds it.
    fn into_shell(self, ctx: &egui::Context) -> Shell {
        let mut shell = Shell::new(ctx, self.dispatcher, Arc::new(SystemClock::new())).expect("shell");
        let targets = MenuTargets::new(
            Arc::clone(&self.platform.windows),
            Arc::clone(&self.platform.displays),
        );
        // The host posts to the kernel's inbox; taken before the shell is lent to the install
        let host_inbox = shell.sender();
        install_main_window(
            &mut shell,
            &Logger::new(None),
            &self.capabilities,
            &targets,
            SettingsExtras {
                integrations: Arc::new(PlatformIntegrations::new(Arc::clone(&self.platform.integration))),
                launcher: Arc::clone(&self.platform.launcher),
                personal_folder: PERSONAL.to_owned(),
                host: Arc::new(DesktopHost::new(
                    Arc::clone(&self.platform.launcher),
                    Arc::clone(&self.platform.integration),
                    PathBuf::from(PERSONAL),
                    host_inbox,
                )),
                // These tests open no task settings window, so its lists are empty
                task_lists: TaskLists::new(Box::new(Vec::new)),
            },
            // No pictures on the main window's grid
            Files {
                read: Arc::new(|_| None),
                exists: Arc::new(|_| false),
            },
        );
        shell
    }
}

/// The harness state: the shell is built in the first frame, on the harness' own egui context.
struct Rig {
    parts: Option<Parts>,
    shell: Option<Shell>,
}

/// One run of the app: the harness around the shell and the two recorders behind the platform.
struct Run {
    h: Harness<'static, Rig>,
    updater: RecordingUpdater,
    http: RecordingHttp,
}

/// Starts the app as `main` composes it on the fake platform, and draws its first frames.
fn boot() -> Run {
    let updater = RecordingUpdater::default();
    // The installer the offered release names, so a Yes has something to download
    updater.inner.serve(PACKAGE_URL, PACKAGE);
    let http = RecordingHttp::default();
    // The OS and the network are the only fakes
    let mut platform = fake_platform();
    platform.updater = Arc::new(updater.clone());
    platform.http = Arc::new(http.clone());
    let composed = compose(platform, Path::new(PERSONAL), &|_| None).expect("compose");
    let parts = Parts {
        capabilities: composed.capabilities.clone(),
        platform: composed.platform.clone(),
        dispatcher: composed.dispatcher,
    };
    let h = Harness::builder()
        .with_size(egui::vec2(900.0, 700.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                // Embedded viewports keep every window in the one tree the test queries
                ui.ctx().set_embed_viewports(true);
                // The first frame builds the shell on this context
                if let Some(parts) = rig.parts.take() {
                    rig.shell = Some(parts.into_shell(ui.ctx()));
                }
                rig.shell.as_mut().expect("the shell exists").ui_frame(ui);
            },
            Rig {
                parts: Some(parts),
                shell: None,
            },
        );
    let mut run = Run { h, updater, http };
    run.frames(2);
    run
}

impl Run {
    /// The shell inside the harness.
    fn shell(&mut self) -> &mut Shell {
        self.h
            .state_mut()
            .shell
            .as_mut()
            .expect("the first frame built the shell")
    }

    /// Draws `count` frames (each one pumps the inbox, applies the intents and opens or closes the windows).
    fn frames(&mut self, count: usize) {
        // One step is one whole shell frame
        for _ in 0..count {
            self.h.step();
        }
    }

    /// Frames until no job runs and nothing arrived in the last frame, as the app's event loop would reach; gives up after 10 s.
    fn settle(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        // Each pass handles what has arrived; handled commands may start more work
        loop {
            let runtime = self
                .shell()
                .dispatcher()
                .runtime()
                .expect("the shell attached a runtime");
            // The effect worker answers first, then the completions are in the inbox
            runtime.effects.flush();
            let handled = !self.shell().dispatcher().pump(256).is_empty();
            // A frame applies the intents and opens or closes the windows the new state asks for
            self.frames(1);
            let running = self
                .shell()
                .dispatcher()
                .runtime()
                .expect("the shell attached a runtime")
                .jobs
                .running_count();
            // Nothing arrived and nothing runs: settled
            if !handled && running == 0 {
                // A window that just opened is laid out in its first frame and drawn in the second (egui sizes a window first)
                self.frames(2);
                // Settled
                return;
            }
            assert!(
                Instant::now() < deadline,
                "{running} job(s) still running after 10 s"
            );
            std::thread::yield_now();
        }
    }

    /// Runs a command as `origin` and returns its output.
    fn run(&mut self, origin: Origin, id: &str, params: Value) -> Value {
        let out = self
            .shell()
            .dispatcher()
            .dispatch(Request::new(id, origin).params(params))
            .unwrap_or_else(|e| panic!("{id} failed: {e:?}"))
            .output;
        self.settle();
        out
    }

    /// The feed's job ends with `result` (what `update.check` and the hourly tick wait for).
    fn feed_answers(&mut self, manual: bool, result: UpdateCheck) {
        self.run(
            Origin::Job,
            "update.checked",
            json!({ "manual": manual, "result": result }),
        );
    }

    /// Whether the shell has the update-message window open.
    fn update_window_open(&mut self) -> bool {
        self.shell().viewports().is_open(ViewportKind::UpdateMessage)
    }

    /// The state of the update manager.
    fn state(&mut self) -> UpdateState {
        self.shell()
            .dispatcher()
            .view()
            .get::<UpdateState>()
            .expect("the update feature publishes its state")
            .clone()
    }

    /// Every text on the screen (labels and values), in tree order.
    fn texts(&self) -> Vec<String> {
        let mut texts: Vec<String> = self
            .h
            .root()
            .children_recursive()
            .filter_map(|n| {
                let node = n.accesskit_node();
                node.label().or_else(|| node.value())
            })
            .collect();
        // A label is published as a node and again as its text run
        texts.dedup();
        texts
    }

    /// Presses the control whose text is exactly `label`, and lets the app apply the answer.
    fn click(&mut self, label: &str) {
        // A window that shows no such control gives a short failure instead of the whole tree
        assert!(
            self.texts().iter().any(|text| text == label),
            "the screen has no {label:?} control: {:?}",
            self.texts()
        );
        self.h.get_by(|n| n.label().as_deref() == Some(label)).click();
        // One frame draws the press and queues the intent; the next applies it
        self.frames(2);
        self.settle();
    }
}

/// An installer release: `1.0.0` runs, `99.0.0` is offered, and its installer and digest are the fake updater's.
fn offered() -> UpdateInfo {
    UpdateInfo {
        current_version: "1.0.0".to_owned(),
        latest_version: "99.0.0".to_owned(),
        is_pre_release: false,
        release_url: "https://example.com/releases/tag/v99.0.0".to_owned(),
        download_url: Some(PACKAGE_URL.to_owned()),
        sha256: Some(fake_digest(PACKAGE)),
    }
}

/// Covers: [F-UPD-03][FS-01-12][S-COM-08]
///
/// Scenario: the check finds `99.0.0` while `1.0.0` runs. Spec `update-host.ts:39-43` the question opens the window;
/// `update-message-window.tsx:37,44,46`: the window says "ShareX update is available", "Current version 1.0.0" and "Latest
/// version 99.0.0" (`update-flow.test.ts:79` "99.0.0"), and asks "Would you like to download and install it?" with Yes and No.
#[test]
fn a_newer_release_opens_the_update_message_window_with_its_title_and_both_versions() {
    let mut run = boot();
    // 0. The kind is the spec's, and nothing is asked before the feed finds an update
    assert_eq!(ViewportKind::UpdateMessage.id(), "update-message");
    assert!(!run.update_window_open(), "no update window before a check");
    // 1. The feed finds a newer release: the app opens the window
    run.feed_answers(false, UpdateCheck::UpdateAvailable(offered()));
    assert!(
        run.update_window_open(),
        "the shell has the update-message window closed although an update is waiting: {:?}",
        run.state()
    );
    // 2. It draws the real content, not a blank window and not the keys of the strings
    let texts = run.texts();
    // Each text of the spec must be on the screen
    for expected in [
        TITLE,
        "Current version",
        "1.0.0",
        "Latest version",
        "99.0.0",
        "Would you like to download and install it?",
        "View changelog",
        "Yes",
        "No",
    ] {
        assert!(
            texts.iter().any(|text| text == expected),
            "the window does not show {expected:?}: {texts:?}"
        );
    }
    // A string key that is not translated shows as itself: the catalog of the update window must be loaded. The window frame
    // is titled with the kind's id, `update-message`, which is no string key
    let raw: Vec<&String> = texts
        .iter()
        .filter(|text| text.as_str() != "update-message")
        .filter(|text| text.starts_with("update-") || text.starts_with("update."))
        .collect();
    assert!(raw.is_empty(), "the window shows untranslated keys: {raw:?}");
}

/// Covers: [F-UPD-03][FS-01-12][S-COM-08]
///
/// Scenario: the question is open and the user presses No. Spec `update-flow.test.ts:75-85`: "No closes the question" (the
/// `update-message` window is gone) and nothing is downloaded; `update-service.ts:88-91` No ends the offer.
#[test]
fn answering_no_closes_the_update_window_and_downloads_nothing() {
    let mut run = boot();
    run.feed_answers(false, UpdateCheck::UpdateAvailable(offered()));
    // The precondition: the question is on screen, otherwise there is nothing to answer
    assert!(run.update_window_open(), "the update-message window did not open");
    // 1. No
    run.click("No");
    // 2. The window is gone and no installer was fetched
    assert!(!run.update_window_open(), "the window stays open after No");
    assert_eq!(run.updater.stages(), Vec::<(String, String, String)>::new());
}

/// Covers: [F-UPD-03][F-UPD-08][FS-01-13][S-COM-08]
///
/// Scenario: the question is open on an installer build and the user presses Yes. Spec `update-flow.test.ts:123-130`: the
/// download of the offered release starts once (`downloads` is 1) and, when the install is staged, `update-service.ts:105-108`
/// the window goes away; nothing fails (`:100-103` a failure is reported).
#[test]
fn answering_yes_starts_the_download_once_through_the_updater() {
    let mut run = boot();
    run.feed_answers(false, UpdateCheck::UpdateAvailable(offered()));
    assert!(run.update_window_open(), "the update-message window did not open");
    // 1. Yes
    run.click("Yes");
    // More frames: a window that answers again on every frame would start a second download
    run.frames(5);
    run.settle();
    // 2. Exactly one download, of the offered version, its installer and its digest
    assert_eq!(
        run.updater.stages(),
        vec![("99.0.0".to_owned(), PACKAGE_URL.to_owned(), fake_digest(PACKAGE))]
    );
    // 3. The flow ended well: no failure is reported and the window went away with it
    assert_eq!(run.state().notice, None);
    assert!(
        !run.update_window_open(),
        "the window stays open after the install"
    );
}

/// Covers: [F-UPD-01][FS-01-06][S-COM-08]
///
/// Scenario: a build with no feed repository, a manual check ("Check for updates"). Spec deviation X12 and
/// `updater.test.ts:129-132`: the check fails with exactly "No update feed is configured for this build." without asking
/// anything; `update-service.ts:121-122` a manual check reports it, `:116-118` no question follows. This is also the control
/// of the file: it runs the whole rig (compose, shell, job pool, state) and passes without the window.
#[test]
fn a_manual_check_without_a_feed_repository_reports_it_requests_nothing_and_opens_no_window() {
    // The feed repository is read from the process environment at compose; it must be unset here (this test never changes it)
    assert!(
        std::env::var_os("SHAREX_UPDATE_REPOSITORY").is_none(),
        "unset SHAREX_UPDATE_REPOSITORY to run this test: it is about a build with no feed"
    );
    let mut run = boot();
    // 1. The user checks by hand (About window, tray); the check runs on the job pool and answers by itself
    let started = run.run(Origin::Ui, "update.check", json!({ "manual": true }));
    assert_eq!(started, json!(true), "the check did not start");
    // 2. The failure is reported with the exact text
    assert_eq!(run.state().notice, Some(Notice::Failed(NO_FEED.to_owned())));
    // 3. Nothing went out on the network and no question was asked
    assert_eq!(run.http.urls(), Vec::<String>::new());
    assert!(
        !run.update_window_open(),
        "a build with no feed opened the update window"
    );
    assert_eq!(run.updater.stages(), Vec::<(String, String, String)>::new());
}
