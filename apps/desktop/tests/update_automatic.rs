//! The desktop app checks for updates by itself, reads the configured feed repository, and tells the user what a manual check
//! found (plan E4, flow 01 section 8, deviation X12).
//!
//! Bugs (E4 gaps): `startup::run` never sends `update.configure`, so no start-up or hourly check is ever scheduled, and the
//! runtime settings hook has `updates: Box::new(|| {})`, so a change of `AutoCheckUpdate` does nothing; nothing shows
//! `UpdateState.notice`, so a manual check gives the user no answer; `Update::new` reads `SHAREX_UPDATE_REPOSITORY` from the
//! process environment, so the `env` closure given to `compose` never reaches the feed.
//!
//! Spec (source of truth; `$TS` = commit `6f1119d1`, read with `git show 6f1119d1:<path>`; `$ORIG` = `6f1119d1:docs/reseach/shareX_old/`):
//! - Start and schedule, `apps/desktop/e2e/update-flow.test.ts:56-73` "waits a minute after start, checks once, and then every
//!   hour": nothing at start-up (`:60`), nothing at `FIRST_CHECK_DELAY - 1` (`:60`, `FIRST_CHECK_DELAY = 60_000` at `:18`), one check
//!   at the minute (`:63-65`), none at `HOUR - 1` later (`:67-68`, `HOUR` at `:53`), the next at the hour (`:69-70`) and one more an
//!   hour after (`:71-72`). `apps/desktop/src/main/index.ts:1649-1650` the app calls `updateService.configure({ atStartup: true })` once
//!   start-up is done, and `index.ts:671-672` the settings it follows are `AutoCheckUpdate`, `UpdateChannel` and the
//!   `DisableUpdateCheck` policy.
//! - Where it asks: `$ORIG ShareX.HelpersLib/UpdateChecker/GitHubUpdateChecker.cs:41,43` the releases of the repository are
//!   `https://api.github.com/repos/{Owner}/{Repo}/releases`; `apps/desktop/src/main/updater.ts:33-38` the repository is
//!   `SHAREX_UPDATE_REPOSITORY` (`owner/name`) read from the environment given to `updateRepository(env)`; flow 01 section 8
//!   item 1, deviation X12 (`docs/flow/01-app-lifecycle.md:261`): with none, "No update feed is configured" and nothing asked.
//! - Off means off: `update-flow.test.ts:87-93` "AutoCheckUpdate off means no check at all" (the hourly check is not even running)
//!   and `:95-100` the `DisableUpdateCheck` policy likewise; `update-service.ts:127-135` (`configure`): enabled is "not policy and
//!   `AutoCheckUpdate`", a changed state starts or stops the timer, an unchanged one keeps it. `update-service.ts:134-135` and
//!   `packages/core/test/services/update-service.test.ts:202-213` [IR-03]: only the call made at start-up waits the minute; a user
//!   who switches the setting on later is checked at once. `update-service.ts:141-145` a manual check ignores the setting.
//! - Which release is offered: `update-flow.test.ts:104-109` "the check asks the feed of the configured channel" (`PreRelease`);
//!   `$ORIG GitHubUpdateManager.cs:41,102` pre-releases are included only when asked; flow 01 section 8 item 3 and
//!   `docs/flow/02-settings-lifecycle.md:128` (`CheckPreReleaseUpdates` becomes `UpdateChannel = PreRelease`).
//! - What the user is told: `update-service.ts:120-122` automatic checks "are silent when there is nothing to do" and a manual one
//!   says "ShareX is up to date." or the failure message; `update-service.test.ts:103-115` the same; `index.ts:689` the message
//!   is a tip, `notifications.showTip(text, generalSettings)`, which `notification-service.ts:181-183` makes a toast titled
//!   "ShareX" with that text; `updater.test.ts:129-132` and `updater.ts:65` the failure of a build with no feed is exactly
//!   "No update feed is configured for this build.".
//!
//! The rig is the real app: `compose` on the fake platform with the `env` closure a test chooses, `startup::run`, the runtime
//! settings frame hook `lib.rs` installs, and the real shell with every window `install_main_window` registers, drawn in a
//! kittest harness. Only the OS and the network are fakes: the HTTP client (it records the URLs asked and answers a scripted
//! release list or fails) and the scheduler clock (`FakeClock`, moved only by the test). The process environment is never read
//! or changed. The user's answer is read where the user sees it: the toast the notifications feature keeps as current, which its
//! window draws.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;
use serde_json::{Value, json};
use sharex_desktop::app::{FrameHook, SettingsExtras, install_main_window};
use sharex_desktop::app_host::DesktopHost;
use sharex_desktop::capture_bridge::MenuTargets;
use sharex_desktop::compose::{VERSION, compose};
use sharex_desktop::config::parse;
use sharex_desktop::logging::Logger;
use sharex_desktop::runtime_settings::frame_hook;
use sharex_desktop::settings_host::PlatformIntegrations;
use sharex_desktop::startup;
use sharex_desktop::task_lists::TaskLists;
use sharex_desktop::upload_host::ProxiedHttp;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sx_contracts::capabilities::Capability;
use sx_contracts::origin::Origin;
use sx_feature_main_window::ui::Files;
use sx_feature_notifications::NotificationsState;
use sx_feature_update::UpdateState;
use sx_feature_update::state::Notice;
use sx_kernel::scheduler::FakeClock;
use sx_kernel::testing::fake_platform;
use sx_kernel::{Dispatcher, Request};
use sx_menu_model::Capabilities;
use sx_platform::bundle::Platform;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::FakePolicySource;
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest, HttpResponse};
use sx_shell::{Shell, ViewportKind};

/// The personal folder of the app under test; the platform file system is in memory, so nothing is written there.
const PERSONAL: &str = "/update-automatic/personal";
/// `updater.ts:34`: the variable the feed repository is read from. The test hands it to `compose` through its `env` closure.
const REPOSITORY_VAR: &str = "SHAREX_UPDATE_REPOSITORY";
/// `updater.test.ts:126`: a valid `owner/name` that is not the upstream project.
const REPOSITORY: &str = "own/app";
/// `GitHubUpdateChecker.cs:41,43`: `{APIURL}/repos/{Owner}/{Repo}/releases` for [`REPOSITORY`].
const FEED_URL: &str = "https://api.github.com/repos/own/app/releases";
/// `update-flow.test.ts:18`: `FIRST_CHECK_DELAY = 60_000`.
const FIRST_CHECK_DELAY_MS: u64 = 60_000;
/// `update-flow.test.ts:53`: `HOUR = 60 * 60 * 1000`.
const HOUR_MS: u64 = 60 * 60 * 1000;
/// `update-service.ts:122`: what a manual check that found nothing says.
const UP_TO_DATE: &str = "ShareX is up to date.";
/// `updater.test.ts:132` and `updater.ts:65`: the failure of a check on a build with no feed repository.
const NO_FEED: &str = "No update feed is configured for this build.";
/// The port's fixed text for a feed that cannot be reached (`feed.rs` `GithubFeed::check`); `update-service.ts:122` passes a
/// failure's message to the user as it is, so this is also the toast's text.
const UNREACHABLE: &str = "The release feed could not be reached.";
/// `notification-service.ts:183`: the title of a tip.
const TIP_TITLE: &str = "ShareX";

/// What the release feed answers.
#[derive(Clone)]
enum Feed {
    /// The feed cannot be reached (offline).
    Down,
    /// A release list, as GitHub sends it.
    Releases(Vec<Value>),
}

/// One release of a GitHub release list; no installer asset (the tests here never download).
fn release(tag: &str, prerelease: bool) -> Value {
    json!({
        "tag_name": tag,
        "name": tag,
        "draft": false,
        "prerelease": prerelease,
        "html_url": format!("https://github.com/own/app/releases/tag/{tag}"),
        "assets": [],
    })
}

/// A feed whose newest stable release is the running version, so nothing is newer.
fn up_to_date_feed() -> Feed {
    Feed::Releases(vec![release(&format!("v{VERSION}"), false)])
}

/// A feed that offers `99.0.0-beta.1` (a pre-release) over the running version's stable release.
fn pre_release_feed() -> Feed {
    Feed::Releases(vec![
        release("v99.0.0-beta.1", true),
        release(&format!("v{VERSION}"), false),
    ])
}

/// An HTTP client that never reaches a network: it records the URL of each request and answers the scripted feed.
#[derive(Clone)]
struct FeedHttp {
    urls: Arc<Mutex<Vec<String>>>,
    feed: Feed,
}

impl FeedHttp {
    /// The URLs asked so far, oldest first.
    fn urls(&self) -> Vec<String> {
        self.urls.lock().unwrap().clone()
    }
}

impl HttpClient for FeedHttp {
    fn request(&self, request: &HttpRequest, _options: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        // The request is recorded before it is answered, so a failing one still counts
        self.urls.lock().unwrap().push(request.url.clone());
        match &self.feed {
            Feed::Down => Err(PlatformError::Io("no network in tests".to_owned())),
            Feed::Releases(list) => Ok(HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: serde_json::to_vec(list).unwrap(),
                url: request.url.clone(),
            }),
        }
    }
}

/// How one run of the app starts.
struct Setup {
    /// What the `env` closure of `compose` answers for `SHAREX_UPDATE_REPOSITORY`; `None` is a build with no feed repository.
    repository: Option<&'static str>,
    /// The members of `ApplicationConfig.json` the user had saved before the start.
    settings: Value,
    /// A system policy that forbids the update check (`DisableUpdateCheck`).
    policy_disables: bool,
    /// What the feed answers.
    feed: Feed,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            repository: Some(REPOSITORY),
            settings: json!({}),
            policy_disables: false,
            feed: up_to_date_feed(),
        }
    }
}

/// What the app is made of before the shell exists: the shell needs the egui context of the first frame.
struct Parts {
    dispatcher: Dispatcher,
    platform: Platform,
    capabilities: Capabilities,
    capability_rows: Vec<Capability>,
    clock: FakeClock,
}

impl Parts {
    /// The shell with every window the app registers, started the way `lib.rs` does: the kernel is up, then the start-up commands run.
    fn into_shell(self, ctx: &egui::Context) -> Shell {
        // The scheduler runs on the clock the test moves
        let mut shell = Shell::new(ctx, self.dispatcher, Arc::new(self.clock)).expect("shell");
        // Steps 8-10 of the start-up, before the tray and the windows, as `lib.rs` runs them
        startup::run(
            shell.dispatcher(),
            &parse(&[]).options,
            &self.capability_rows,
            &Logger::new(None),
        );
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
    /// The runtime settings hook the app installs; it follows the settings document once per frame.
    hook: FrameHook,
}

/// One run of the app: the harness around the shell, the clock and the recorder behind the platform.
struct Run {
    h: Harness<'static, Rig>,
    clock: FakeClock,
    http: FeedHttp,
}

/// Starts the app as `main` composes it on the fake platform, with the fake clock at zero, and draws its first frames.
fn boot(setup: Setup) -> Run {
    let http = FeedHttp {
        urls: Arc::default(),
        feed: setup.feed,
    };
    let clock = FakeClock::new();
    // The OS and the network are the only fakes
    let mut platform = fake_platform();
    // Every feature takes `platform.http` when it is built; `lib.rs` hands them the proxy-aware wrapper around the real client
    let proxy_http = Arc::new(ProxiedHttp::new(Arc::new(http.clone())));
    platform.http = proxy_http.clone();
    // The settings the user saved in an earlier run
    platform
        .fs
        .create_dir_all(Path::new(PERSONAL))
        .expect("personal folder");
    platform
        .fs
        .write_atomic(
            &Path::new(PERSONAL).join("ApplicationConfig.json"),
            setup.settings.to_string().as_bytes(),
            false,
        )
        .expect("saved settings");
    // A policy the administrator set
    if setup.policy_disables {
        let policy = FakePolicySource::new();
        policy.set("DisableUpdateCheck", json!(true));
        platform.policy = Arc::new(policy);
    }
    // The environment of the app is this closure, never the process environment
    let repository = setup.repository;
    let env = move |key: &str| {
        // Only the feed repository variable is answered; every other variable is unset
        if key == REPOSITORY_VAR {
            repository.map(str::to_owned)
        } else {
            None
        }
    };
    let composed = compose(platform, Path::new(PERSONAL), &env).expect("compose");
    // The same hook `lib.rs` installs for the settings document
    let hook = frame_hook(
        Arc::clone(&composed.pipeline),
        PathBuf::from(PERSONAL),
        proxy_http,
        Box::new(|_| {}),
    );
    let parts = Parts {
        capabilities: composed.capabilities.clone(),
        capability_rows: composed.capability_rows.clone(),
        platform: composed.platform.clone(),
        dispatcher: composed.dispatcher,
        clock: clock.clone(),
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
                let shell = rig.shell.as_mut().expect("the shell exists");
                shell.ui_frame(ui);
                // The hooks see the state after the frame's pump, as in `DesktopApp::logic`
                (rig.hook)(shell.dispatcher());
            },
            Rig {
                parts: Some(parts),
                shell: None,
                hook,
            },
        );
    let mut run = Run { h, clock, http };
    run.settle();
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

    /// Draws `count` frames (each one pumps the inbox and the due timers, runs the hook and opens or closes the windows).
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
            // A frame fires the due timers, runs the hook and opens or closes the windows the new state asks for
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
                // A window that just opened is laid out in its first frame and drawn in the second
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

    /// Moves the scheduler clock by `ms` milliseconds and lets the app do what became due.
    fn advance_ms(&mut self, ms: u64) {
        self.clock.advance(Duration::from_millis(ms));
        self.settle();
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

    /// The user checks by hand (About window, tray: "Check for updates").
    fn check_by_hand(&mut self) {
        let started = self.run(Origin::Ui, "update.check", json!({ "manual": true }));
        assert_eq!(started, json!(true), "the check did not start");
    }

    /// The user edits one member of the application settings (the Settings window sets it and the app saves it).
    fn set_setting(&mut self, key: &str, value: Value) {
        self.run(
            Origin::Ui,
            "settings.set",
            json!({ "section": "application", "path": key, "value": value }),
        );
    }

    /// The URLs the feed was asked, oldest first.
    fn requests(&self) -> Vec<String> {
        self.http.urls()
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

    /// The toast on screen as (title, text), if any.
    fn toast(&mut self) -> Option<(String, String)> {
        self.shell()
            .dispatcher()
            .view()
            .get::<NotificationsState>()
            .and_then(|s| s.current.as_ref().map(|t| (t.title.clone(), t.text.clone())))
    }

    /// How many toasts were shown since the start.
    fn toasts_shown(&mut self) -> u64 {
        self.shell()
            .dispatcher()
            .view()
            .get::<NotificationsState>()
            .expect("the notifications feature publishes its state")
            .shown
    }

    /// Whether the shell has the toast window open.
    fn toast_window_open(&mut self) -> bool {
        self.shell().viewports().is_open(ViewportKind::Toast)
    }

    /// Every text on the screen (labels and values), in tree order.
    fn texts(&self) -> Vec<String> {
        self.h
            .root()
            .children_recursive()
            .filter_map(|n| {
                let node = n.accesskit_node();
                node.label().or_else(|| node.value())
            })
            .collect()
    }

    /// The user sees the tip: the toast window is open and draws `text`.
    fn assert_user_sees_tip(&mut self, text: &str) {
        assert_eq!(
            self.toast(),
            Some((TIP_TITLE.to_owned(), text.to_owned())),
            "the toast the user is shown"
        );
        assert!(self.toast_window_open(), "the toast window is not open");
        let texts = self.texts();
        assert!(
            texts.iter().any(|t| t == text),
            "the screen does not show {text:?}: {texts:?}"
        );
    }
}

/// Covers: [FS-01-12][F-UPD-07][F-UPD-01][PS-12][X12]
///
/// Scenario: a build with a feed repository given through the app's environment, `AutoCheckUpdate` at its default (on). Spec
/// `update-flow.test.ts:56-73`: nothing at start-up nor a millisecond before the minute, one check at the minute, none an hour
/// less a millisecond later, the next at the hour and one more an hour after; `GitHubUpdateChecker.cs:43` each check asks
/// `https://api.github.com/repos/own/app/releases`; `update-service.ts:120-121` a check that finds nothing says nothing.
#[test]
fn the_app_checks_the_given_repository_a_minute_after_start_and_then_every_hour_and_says_nothing_when_up_to_date()
 {
    let mut run = boot(Setup::default());
    // 1. Nothing is asked at start-up (the network is often not up yet), nor a millisecond before the minute
    assert_eq!(run.requests(), Vec::<String>::new(), "a request at start-up");
    run.advance_ms(FIRST_CHECK_DELAY_MS - 1);
    assert_eq!(
        run.requests(),
        Vec::<String>::new(),
        "a request before the minute is over"
    );
    // 2. At the minute the first check asks the release list of the repository the environment gave
    run.advance_ms(1);
    assert_eq!(run.requests(), [FEED_URL]);
    // 3. Just under an hour later nothing new was asked; at the hour mark the next check runs, and the one after an hour later
    run.advance_ms(HOUR_MS - 1);
    assert_eq!(
        run.requests(),
        [FEED_URL],
        "a second check before the hour is over"
    );
    run.advance_ms(1);
    assert_eq!(run.requests(), [FEED_URL, FEED_URL]);
    run.advance_ms(HOUR_MS);
    assert_eq!(run.requests(), [FEED_URL, FEED_URL, FEED_URL]);
    // 4. Three automatic checks that found nothing newer told the user nothing: no toast, no question
    assert_eq!(run.toasts_shown(), 0, "an automatic check showed a toast");
    assert_eq!(run.toast(), None);
    assert_eq!(run.state().question, None);
}

/// Covers: [FS-01-12][F-UPD-07][F-UPD-01]
///
/// Scenario: the same schedule when the feed cannot be reached. Spec `update-service.ts:120-121` and
/// `update-service.test.ts:103-115`: an automatic check is silent whatever it found, a failure included; the next one still
/// comes an hour later (`update-flow.test.ts:67-72`).
#[test]
fn an_automatic_check_that_fails_says_nothing_and_the_next_one_still_comes() {
    let mut run = boot(Setup {
        feed: Feed::Down,
        ..Setup::default()
    });
    // 1. The first check at the minute fails
    run.advance_ms(FIRST_CHECK_DELAY_MS);
    assert_eq!(run.requests(), [FEED_URL]);
    // 2. It told the user nothing, and the hourly check goes on
    assert_eq!(run.toasts_shown(), 0, "a failed automatic check showed a toast");
    assert!(
        !run.toast_window_open(),
        "a failed automatic check opened the toast window"
    );
    run.advance_ms(HOUR_MS);
    assert_eq!(run.requests(), [FEED_URL, FEED_URL]);
    assert_eq!(run.toasts_shown(), 0, "a failed automatic check showed a toast");
}

/// Covers: [F-UPD-01][FS-01-12]
///
/// Scenario: the same first check with the channel the user chose and a feed that has only a pre-release newer than the running
/// version. Spec `update-flow.test.ts:104-109` the check asks the configured channel (`PreRelease`); `GitHubUpdateManager.cs:41,102`
/// pre-releases are included only when asked; flow 01 section 8 item 3: Release offers stable releases only. With `PreRelease` the
/// first automatic check offers `99.0.0-beta.1`; with the default `Release` the same feed is up to date and nothing is offered.
#[test]
fn the_saved_update_channel_decides_whether_a_pre_release_is_offered() {
    // 1. PreRelease saved: the first check finds the pre-release and asks the user
    let mut pre = boot(Setup {
        settings: json!({ "UpdateChannel": "PreRelease" }),
        feed: pre_release_feed(),
        ..Setup::default()
    });
    pre.advance_ms(FIRST_CHECK_DELAY_MS);
    assert_eq!(pre.requests(), [FEED_URL]);
    let offered = pre
        .state()
        .question
        .map(|q| (q.info.latest_version, q.info.is_pre_release));
    assert_eq!(offered, Some(("99.0.0-beta.1".to_owned(), true)));
    // 2. Release (the default): the same feed offers nothing, although the check was made
    let mut stable = boot(Setup {
        feed: pre_release_feed(),
        ..Setup::default()
    });
    stable.advance_ms(FIRST_CHECK_DELAY_MS);
    assert_eq!(stable.requests(), [FEED_URL]);
    assert_eq!(stable.state().question, None);
}

/// Covers: [F-UPD-02][FS-01-12][FS-01-10][X12]
///
/// Scenario: `AutoCheckUpdate` is off when the app starts, then the user turns it on and off again while it runs. Spec
/// `update-flow.test.ts:87-93`: off means "no check at all" however many hours pass; `update-service.ts:127-139` and
/// `update-service.test.ts:202-213` [IR-03]: switching it on later starts the checks at once (no minute of delay) and then every
/// hour (`update-flow.test.ts:67-72`); flow 01 section 5 and `runtime-settings-host.ts:37`: a settings change reconfigures the
/// updater; switching it off stops them (`update-service.ts:133`); `update-service.ts:141-145` a manual check ignores the setting.
#[test]
fn with_automatic_checks_off_nothing_is_asked_until_the_user_turns_them_on_and_turning_them_off_stops_them() {
    let mut run = boot(Setup {
        settings: json!({ "AutoCheckUpdate": false }),
        ..Setup::default()
    });
    // The precondition: the saved setting is what the app loaded
    let loaded = run
        .shell()
        .dispatcher()
        .view()
        .get::<sx_feature_settings::SettingsDocs>()
        .and_then(|docs| {
            docs.application
                .as_object()
                .and_then(|o| o.get("AutoCheckUpdate"))
                .and_then(|v| v.as_bool())
        });
    assert_eq!(loaded, Some(false), "the saved setting did not load");
    // 1. Off: not the first minute, nor three hours later, ask anything
    run.advance_ms(FIRST_CHECK_DELAY_MS);
    run.advance_ms(3 * HOUR_MS);
    assert_eq!(
        run.requests(),
        Vec::<String>::new(),
        "a check ran with the setting off"
    );
    assert!(!run.state().running, "the hourly check runs with the setting off");
    // 2. A manual check does not look at the setting: it asks the feed once and says so
    run.check_by_hand();
    assert_eq!(run.requests(), [FEED_URL]);
    // 3. The user turns it on: the check runs at once, without the start-up minute
    run.set_setting("AutoCheckUpdate", json!(true));
    assert_eq!(
        run.requests(),
        [FEED_URL, FEED_URL],
        "no check right after switching on"
    );
    // 4. And then every hour
    run.advance_ms(HOUR_MS - 1);
    assert_eq!(run.requests().len(), 2, "a check before the hour is over");
    run.advance_ms(1);
    assert_eq!(run.requests().len(), 3);
    // 5. The user turns it off again: no more checks, however many hours pass
    run.set_setting("AutoCheckUpdate", json!(false));
    run.advance_ms(3 * HOUR_MS);
    assert_eq!(
        run.requests().len(),
        3,
        "a check ran after the setting was turned off"
    );
    assert!(
        !run.state().running,
        "the hourly check runs after the setting was turned off"
    );
}

/// Covers: [F-UPD-02][FS-01-03][FS-01-12]
///
/// Scenario: the setting is on in both runs and only the administrator's `DisableUpdateCheck` policy differs. Spec
/// `update-flow.test.ts:95-100`: "the DisableUpdateCheck policy means no check at all" (the hourly check is not running);
/// `update-service.ts:127` enabled is "not policy and AutoCheckUpdate". Without the policy the first check comes at the minute
/// (`update-flow.test.ts:63-65`); with it nothing is asked in three hours, so the policy is what stopped it.
#[test]
fn the_disable_update_check_policy_stops_the_automatic_checks_even_with_the_setting_on() {
    // 1. The control: no policy, the setting on, the first check comes at the minute
    let mut free = boot(Setup::default());
    free.advance_ms(FIRST_CHECK_DELAY_MS);
    assert_eq!(free.requests(), [FEED_URL], "no check without the policy");
    // 2. The policy forbids it: not even the first check is made, however many hours pass
    let mut forbidden = boot(Setup {
        policy_disables: true,
        ..Setup::default()
    });
    forbidden.advance_ms(FIRST_CHECK_DELAY_MS);
    forbidden.advance_ms(3 * HOUR_MS);
    assert_eq!(
        forbidden.requests(),
        Vec::<String>::new(),
        "a check ran under the policy"
    );
    assert!(
        !forbidden.state().running,
        "the hourly check runs under the policy"
    );
}

/// Covers: [F-UPD-01][FS-01-06][S-SHELL-06][X12]
///
/// Scenario: the user checks by hand and the feed says nothing is newer, twice. Spec `update-service.ts:122` and
/// `update-service.test.ts:103-107`: a manual check says "ShareX is up to date."; `index.ts:689` as a tip, a toast titled
/// "ShareX" (`notification-service.ts:183`). Each manual check answers, so the second check shows the toast again; the feed it
/// asked is the repository the environment gave (`GitHubUpdateChecker.cs:43`) and no question is opened.
#[test]
fn a_manual_check_that_finds_nothing_tells_the_user_the_app_is_up_to_date_every_time() {
    let mut run = boot(Setup::default());
    // 1. The first manual check
    run.check_by_hand();
    assert_eq!(run.requests(), [FEED_URL]);
    run.assert_user_sees_tip(UP_TO_DATE);
    // "Checking for updates…" while it asked, then the answer (deviation X24, owner review 2026-12-28 #14)
    assert_eq!(run.toasts_shown(), 2);
    assert_eq!(run.state().question, None);
    // 2. The same answer a second time is shown again, not swallowed because it equals the last one
    run.check_by_hand();
    assert_eq!(run.requests(), [FEED_URL, FEED_URL]);
    run.assert_user_sees_tip(UP_TO_DATE);
    assert_eq!(run.toasts_shown(), 4, "the second manual check was not answered");
}

/// Covers: [F-UPD-01][FS-01-06][X12]
///
/// Scenario: the user checks by hand on a build whose environment names no feed repository. Spec deviation X12 and
/// `updater.test.ts:129-132`: the check fails with exactly "No update feed is configured for this build." and asks nothing;
/// `update-service.ts:122` a manual check shows the failure's message, as a tip (`index.ts:689`).
#[test]
fn a_manual_check_on_a_build_with_no_feed_repository_tells_the_user_so_and_asks_nothing() {
    let mut run = boot(Setup {
        repository: None,
        ..Setup::default()
    });
    run.check_by_hand();
    // The check itself failed with the spec's text (the state the user cannot see), and nothing went out on the network
    assert_eq!(run.state().notice, Some(Notice::Failed(NO_FEED.to_owned())));
    // The failure is the toast's text
    run.assert_user_sees_tip(NO_FEED);
    assert_eq!(run.requests(), Vec::<String>::new());
}

/// Covers: [F-UPD-01][FS-01-06]
///
/// Scenario: the user checks by hand and the feed of the given repository cannot be reached. Spec `update-service.ts:122` and
/// `update-service.test.ts:108-110`: a manual check says why it failed (the message of the failure, as it is), as a tip
/// (`index.ts:689`); the request went to the repository the environment gave (`GitHubUpdateChecker.cs:43`).
#[test]
fn a_manual_check_that_cannot_reach_the_feed_tells_the_user_why() {
    let mut run = boot(Setup {
        feed: Feed::Down,
        ..Setup::default()
    });
    run.check_by_hand();
    assert_eq!(run.requests(), [FEED_URL]);
    run.assert_user_sees_tip(UNREACHABLE);
}
