//! The "Update is available" window (S-COM-08, plan row E4): what it shows for the update question, what its buttons
//! ask for, and when the shell opens it. Original: `UpdateMessageWindow` (`UpdateMessageWindow.axaml.cs`). Ported from:
//! `$TS packages/ui-dom/test/update-message-window.test.tsx` (4 cases) and `apps/desktop/test/update-host.test.ts` (2
//! cases), with `update-message-window.tsx` and `update-host.ts` as the spec of the texts and of the question.
//!
//! These tests need the `ui` feature of the crate and the following items, which do not exist yet (plan E4,
//! `features/domain/update/src/ui/` is new):
//!
//! * `sx_feature_update::UPDATE_EN` (the English strings, `include_str!("../i18n/en.ftl")` like `PRINT_EN`);
//! * `sx_feature_update::ui::model::{UpdateView, view_of}`: `UpdateView { info, first, portable, progress }` is the `$TS`
//!   `UpdateQuestion` (`update-host.ts:5-13`) and `view_of(&UpdateState) -> Option<UpdateView>` builds it from the state;
//! * `sx_feature_update::ui::render::{Look, UpdateAction, render_update}`: `Look { theme, i18n }`, the actions
//!   `Yes`, `No` and `OpenChangelog`, and `render_update(ui, &Look, &UpdateView) -> Option<UpdateAction>`;
//! * `sx_feature_update::ui::window::UpdateWindow` with `UpdateWindow::new()` and `impl WindowContent`;
//! * the commands `update.open_changelog` (see `update_flow.rs`).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_update::state::UpdateState;
use sx_feature_update::ui::model::{UpdateView, view_of};
use sx_feature_update::ui::render::{Look, UpdateAction, render_update};
use sx_feature_update::ui::window::UpdateWindow;
use sx_feature_update::{UPDATE_EN, Update, UpdateCheck, UpdateInfo, UpdateSource};
use sx_kernel::KernelBuilder;
use sx_kernel::dispatcher::Request;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::fake::{FakeUpdater, LaunchCall, RecordingLauncher, fake_digest};
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The size of the window: `ViewportKind::UpdateMessage` (400 x 300), the default of `$TS` (`video-tools-windows.ts:41`, owner decision D1);
/// it was 400 x 240 before the window was drawn as the old dialog (a tile, the list, the question, the link and a footer band need 300).
const WINDOW: egui::Vec2 = vec2(400.0, 300.0);
/// `update-message-window.tsx:71`: the status that replaces the question while the download runs (one ellipsis sign).
const DOWNLOADING: &str = "Downloading the update\u{2026}";

/// Strings of the window and the kernel.
fn i18n() -> I18n {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "update", UPDATE_EN).unwrap();
    i18n
}

/// The dark theme.
fn theme() -> Theme {
    Theme::new(Mode::Dark, Accent::default_accent())
}

/// An installer release `1.0.0` to `1.1.0` (`update-message-window.test.tsx:27`: `releaseUrl: https://example.com/r`).
fn info(pre_release: bool) -> UpdateInfo {
    UpdateInfo {
        current_version: "1.0.0".into(),
        latest_version: "1.1.0".into(),
        is_pre_release: pre_release,
        release_url: "https://example.com/r".into(),
        download_url: Some("https://example.com/pkg".into()),
        sha256: Some(fake_digest(b"installer bytes")),
    }
}

/// A question: `portable` and `pre_release` pick the text, `progress` is the download percent after Yes.
fn view(portable: bool, pre_release: bool, progress: Option<u8>) -> UpdateView {
    UpdateView {
        info: info(pre_release),
        first: true,
        portable,
        progress,
    }
}

/// The screen of `render_update` and the actions it returned.
struct Screen {
    view: UpdateView,
    actions: Vec<UpdateAction>,
}

/// Draws the window contents for `view` once.
fn screen(view: UpdateView) -> Harness<'static, Screen> {
    // The harness keeps 8 px at every side of what it draws, so the window sits at (8, 8) in a screen 16 px larger
    let mut h = Harness::builder()
        .with_size(WINDOW + vec2(16.0, 16.0))
        .build_ui_state(
            |ui, s: &mut Screen| {
                // The theme and the icons are installed the way the shell does before the content
                let (i18n, theme) = (i18n(), theme());
                theme.apply(ui.ctx());
                sx_ui_kit::icons::install(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                // One action per frame at most
                s.actions.extend(render_update(ui, &look, &s.view));
            },
            Screen {
                view,
                actions: Vec::new(),
            },
        );
    h.run();
    h
}

/// Every text on the screen, in tree order (labels and values). egui publishes a label as a node and again as its text
/// run, so a text that repeats directly after itself is one text.
fn shown<S>(h: &Harness<'_, S>) -> Vec<String> {
    let mut texts: Vec<String> = h
        .root()
        .children_recursive()
        .filter_map(|n| {
            let node = n.accesskit_node();
            node.label().or_else(|| node.value())
        })
        .collect();
    // The node and its text run give the same text twice in a row
    texts.dedup();
    texts
}

/// The screen text as one string, the texts joined by one space and the colons of "Label: value" rows removed.
fn flat<S>(h: &Harness<'_, S>) -> String {
    shown(h).join(" ").replace(':', "")
}

/// True when every needle occurs in `text`, each after the one before.
fn in_order(text: &str, needles: &[&str]) -> bool {
    // Search forward from the end of the previous match
    let mut from = 0;
    // Each needle must be found after the one before
    for needle in needles {
        // A needle that is missing after `from` breaks the order
        let Some(at) = text[from..].find(needle) else {
            return false;
        };
        from += at + needle.len();
    }
    true
}

/// The control whose accessible text is exactly `text` (a button or a link).
fn control<'h, S>(h: &'h Harness<'_, S>, text: &'h str) -> egui_kittest::Node<'h> {
    h.get_by(|n| n.label().as_deref() == Some(text))
}

/// Whether a control with exactly this text exists.
fn has<S>(h: &Harness<'_, S>, text: &str) -> bool {
    h.query_by(|n| n.label().as_deref() == Some(text)).is_some()
}

/// The progress bars on the screen: the percentage of each, rounded (the bar keeps it as a fraction in single precision).
fn bars<S>(h: &Harness<'_, S>) -> Vec<Option<f64>> {
    h.root()
        .children_recursive()
        .filter(|n| n.accesskit_node().role() == Role::ProgressIndicator)
        .map(|n| n.accesskit_node().numeric_value().map(f64::round))
        .collect()
}

/// Covers: [F-UPD-03][FS-01-12][S-COM-08]
///
/// Spec `update-message-window.test.tsx:34-37`: the text "ShareX update is available"; the versions "Current
/// version1.0.0Latest version1.1.0" (a stable release has no marker); the question "Would you like to download and
/// install it?"; `update-message-window.tsx:50` the link "View changelog"; `cov-d-update.test.ts:87` no progress bar yet.
#[test]
fn the_question_shows_the_title_the_versions_the_install_question_and_the_changelog_link() {
    let h = screen(view(false, false, None));
    let text = flat(&h);
    // 1. Title, the two version rows, the question and the link, in the order of `update-message-window.tsx`
    assert!(
        in_order(
            &text,
            &[
                "ShareX update is available",
                "Current version",
                "1.0.0",
                "Latest version",
                "1.1.0",
                "Would you like to download and install it?",
                "View changelog",
            ],
        ),
        "{text:?}"
    );
    // 2. A stable release carries no marker and the download has not started
    assert!(!text.contains("Pre-release"), "{text:?}");
    assert_eq!(bars(&h), Vec::<Option<f64>>::new());
    // 3. Both answers are offered
    assert!(has(&h, "Yes") && has(&h, "No"));
}

/// Covers: [F-UPD-03][S-COM-08]
///
/// Spec `update-message-window.test.tsx:38-39` and `:50-52`: Yes answers `true`, No answers `false` and the changelog
/// link asks for the release page, each once per click.
#[test]
fn yes_no_and_the_changelog_link_each_give_their_one_action() {
    let mut h = screen(view(false, false, None));
    // Each control in turn: the click gives one action and the screen keeps working for the next
    for text in ["Yes", "No", "View changelog"] {
        control(&h, text).click();
        h.run();
    }
    assert_eq!(
        h.state().actions,
        [UpdateAction::Yes, UpdateAction::No, UpdateAction::OpenChangelog]
    );
}

/// Covers: [S-COM-08]
///
/// Spec `update-message-window.tsx:86-89` (No, then Yes as the primary button, in the footer) and plan row S-COM-08
/// (400 x 300): the controls of the fullest screen (portable pre-release) fit in the window and No is left of Yes.
#[test]
fn the_buttons_and_the_link_fit_the_400_by_300_window_and_no_stands_left_of_yes() {
    let h = screen(view(true, true, None));
    let window = egui::Rect::from_min_size(egui::pos2(8.0, 8.0), WINDOW);
    // 1. Every control lies inside the window
    for text in ["Yes", "No", "View changelog"] {
        let rect = control(&h, text).rect();
        assert!(
            window.contains_rect(rect),
            "{text} at {rect:?} is outside {window:?}"
        );
    }
    // 2. The footer order of the `$TS` window: No first, Yes after it
    assert!(control(&h, "No").rect().min.x < control(&h, "Yes").rect().min.x);
}

/// Covers: [F-UPD-06][S-COM-08]
///
/// Spec `update-message-window.test.tsx:44-49` and `update-message-window.tsx:73`: a portable build asks "Would you like
/// to download it?" (not "download and install"), and a pre-release is marked: the versions contain "1.1.0
/// (Pre-release)".
#[test]
fn a_portable_build_asks_to_download_and_a_pre_release_is_marked() {
    let h = screen(view(true, true, None));
    let text = flat(&h);
    // 1. The portable question, and not the installer one
    assert!(text.contains("Would you like to download it?"), "{text:?}");
    assert!(!text.contains("download and install"), "{text:?}");
    // 2. The marker follows the latest version
    assert!(text.contains("1.1.0 (Pre-release)"), "{text:?}");
}

/// Covers: [F-UPD-03][F-UPD-08][S-COM-08]
///
/// Spec `update-message-window.test.tsx:55-64` and `update-message-window.tsx:36,49-51`: "after Yes the download
/// progress replaces the question until the flow ends" - the buttons disappear, the status "Downloading the update…"
/// takes the question's place, a progress bar shows the reported percentage (`value = progress ?? 0`); the versions
/// and the changelog link stay.
#[test]
fn after_yes_the_buttons_go_and_the_download_status_and_the_progress_bar_take_the_question_place() {
    // 1. Progress 40 (`h.emit({ ..., progress: 40 })`)
    let h = screen(view(false, false, Some(40)));
    let text = flat(&h);
    assert!(text.contains(DOWNLOADING), "{text:?}");
    assert!(!text.contains("Would you like"), "{text:?}");
    // 2. No buttons any more, the rest of the window is kept
    assert!(!has(&h, "Yes") && !has(&h, "No"));
    assert!(has(&h, "View changelog"));
    assert!(in_order(
        &text,
        &["Current version", "1.0.0", "Latest version", "1.1.0"]
    ));
    // 3. The one bar shows the percentage
    assert_eq!(bars(&h), [Some(40.0)]);
    // 4. The first frame after Yes has progress 0: the bar is there at 0, not hidden
    let started = screen(view(false, false, Some(0)));
    assert_eq!(bars(&started), [Some(0.0)]);
    assert!(flat(&started).contains(DOWNLOADING));
}

/// A kernel with the update feature over a scripted answer.
struct Rig {
    k: TestKernel,
    launcher: RecordingLauncher,
}

/// A source with a fixed answer.
struct Fixed(UpdateCheck);

impl UpdateSource for Fixed {
    fn check(&self, _channel: &str) -> UpdateCheck {
        self.0.clone()
    }
}

/// Starts the feature on an update-available feed; `portable` is the build kind.
fn rig(portable: bool) -> Rig {
    let updater = FakeUpdater::new();
    updater.serve("https://example.com/pkg", b"installer bytes");
    let launcher = RecordingLauncher::new();
    let mut p = fake_platform();
    p.updater = Arc::new(updater);
    p.launcher = Arc::new(launcher.clone());
    let source: Arc<dyn UpdateSource> = Arc::new(Fixed(UpdateCheck::UpdateAvailable(info(false))));
    let mut k = TestKernel::with(KernelBuilder::new().add(Update::with_source(&p, source)))
        .platform(p)
        .start()
        .unwrap();
    // The settings of the build; no automatic check is started, the tests ask for a manual one
    k.dispatch_as(
        Origin::Ui,
        "update.configure",
        json!({"autoCheck": false, "channel": "Release", "policyDisabled": false,
               "portable": portable, "atStartup": false}),
    )
    .unwrap();
    k.settle().unwrap();
    Rig { k, launcher }
}

impl Rig {
    /// Dispatches as the UI and lets the jobs finish.
    fn ui(&mut self, id: &str, params: serde_json::Value) {
        self.k.dispatch_as(Origin::Ui, id, params).unwrap();
        self.k.settle().unwrap();
    }

    /// The state.
    fn state(&self) -> UpdateState {
        self.k.view().get::<UpdateState>().unwrap().clone()
    }
}

/// Covers: [F-UPD-03][FS-01-12][S-COM-08]
///
/// Spec `update-host.test.ts:20-24`: "asking opens the window with the question": `question()` equals `{ info, first:
/// true, portable: false, progress: undefined }`; `update-host.test.ts:34-41`: a portable build has `portable: true`;
/// `update-service.test.ts:81`: the next question is `first=false`; with nothing asked there is no question.
#[test]
fn the_view_is_the_open_question_with_its_first_flag_and_the_build_kind() {
    let mut r = rig(false);
    // 1. Nothing asked yet: no view (`update-message-window.test.tsx:67-72`, "without a pending question the window is empty")
    assert_eq!(view_of(&r.state()), None);
    // 2. The first question of the session
    r.ui("update.check", json!({"manual": true}));
    assert_eq!(view_of(&r.state()), Some(view(false, false, None)));
    // 3. No ends it; the next question is no longer the first
    r.ui("update.answer", json!({"yes": false}));
    assert_eq!(view_of(&r.state()), None);
    r.ui("update.check", json!({"manual": true}));
    let second = view_of(&r.state()).unwrap();
    assert!(!second.first);
    // 4. A portable build says so
    let mut portable = rig(true);
    portable.ui("update.check", json!({"manual": true}));
    assert!(view_of(&portable.state()).unwrap().portable);
}

/// Covers: [F-UPD-03][F-UPD-08][S-COM-08]
///
/// Spec `update-host.test.ts:31-46` and `update-message-window.tsx:36`: "progress updates the open question; ending the
/// flow closes the window and forgets it" - after Yes the same question stays (versions, changelog link) with progress
/// 0 while the download job runs, and the flow ending leaves no question.
#[test]
fn after_yes_the_view_keeps_the_offer_with_progress_until_the_flow_ends() {
    let mut r = rig(false);
    r.ui("update.check", json!({"manual": true}));
    // 1. Yes, and the download job has not reported yet (no settle)
    r.k.dispatch_as(Origin::Ui, "update.answer", json!({"yes": true}))
        .unwrap();
    let during = view_of(&r.state()).expect("the window stays open while the download runs");
    assert_eq!(during.info.latest_version, "1.1.0");
    assert_eq!(during.progress, Some(0));
    // 2. The job ends: the window closes and forgets the question
    r.k.settle().unwrap();
    assert_eq!(view_of(&r.state()), None);
    // 3. A reported percentage is part of the view (`progress(40)`: `{ portable: true, progress: 40 }`)
    let mid = UpdateState {
        question: Some(sx_feature_update::state::Question {
            info: info(false),
            first: true,
        }),
        portable: true,
        progress: Some(40),
        ..UpdateState::default()
    };
    let shown = view_of(&mid).unwrap();
    assert_eq!((shown.portable, shown.progress), (true, Some(40)));
}

/// The commands an intent list asks for, in order.
fn commands(intents: Vec<Intent>) -> Vec<Request> {
    intents
        .into_iter()
        .filter_map(|intent| match intent {
            // Only running a command matters here
            Intent::Run(request) => Some(request),
            // Opening or closing windows, prompts and toasts are not asked by this window
            Intent::OpenViewport(_)
            | Intent::CloseViewport(_)
            | Intent::ShowPrompt { .. }
            | Intent::AnswerPrompt(..)
            | Intent::DismissToast(_)
            | Intent::CopyText(_)
            | Intent::Restart => None,
        })
        .collect()
}

/// What the window is drawn with: the content, the kernel state and the intents it pushed.
struct Shell {
    window: UpdateWindow,
    view: sx_kernel::ReadView,
    intents: Intents,
}

/// Draws the window content over `view`.
fn show_window(view: sx_kernel::ReadView) -> Harness<'static, Shell> {
    // The harness keeps 8 px at every side of what it draws, so the window sits at (8, 8) in a screen 16 px larger
    let mut h = Harness::builder()
        .with_size(WINDOW + vec2(16.0, 16.0))
        .build_ui_state(
            |ui, s: &mut Shell| {
                // The shell hands the content the theme, the state, the strings and the intent list
                let (i18n, theme) = (i18n(), theme());
                theme.apply(ui.ctx());
                sx_ui_kit::icons::install(ui.ctx());
                let mut cx = WindowCx {
                    theme: &theme,
                    view: &s.view,
                    i18n: &i18n,
                    intents: &mut s.intents,
                };
                s.window.show(ui, &mut cx);
            },
            Shell {
                window: UpdateWindow::new(),
                view,
                intents: Intents::default(),
            },
        );
    h.run();
    h
}

/// Covers: [F-UPD-07][S-COM-08]
///
/// Spec `update-service.ts:80-110` and `update-host.ts:41-42,50-54`: the window is open for the whole question and the
/// install that follows, and goes away when the flow ends ("Whatever happened, the update window goes away").
#[test]
fn the_shell_opens_the_window_for_the_whole_question_and_the_install_and_closes_it_after() {
    let mut r = rig(false);
    let window = UpdateWindow::new();
    // 1. Nothing asked: the window is not wanted
    assert_eq!(window.wants_open(&r.k.view()), Some(false));
    // 2. A question: wanted
    r.ui("update.check", json!({"manual": true}));
    assert_eq!(window.wants_open(&r.k.view()), Some(true));
    // 3. Yes with the download still running: still wanted (it shows the progress)
    r.k.dispatch_as(Origin::Ui, "update.answer", json!({"yes": true}))
        .unwrap();
    assert_eq!(window.wants_open(&r.k.view()), Some(true));
    // 4. The flow ended: closed
    r.k.settle().unwrap();
    assert_eq!(window.wants_open(&r.k.view()), Some(false));
}

/// Covers: [F-UPD-03][F-UPD-07][S-COM-08]
///
/// Spec `update-message-window.test.tsx:38-39`: Yes answers `true`; `:51-52`: No answers `false` and the changelog link
/// opens `https://example.com/r`. Here the requests the window pushes are run on the kernel, so the buttons are proven
/// to reach the update manager.
#[test]
fn the_window_buttons_run_update_answer_and_update_open_changelog_on_the_kernel() {
    let mut r = rig(false);
    r.ui("update.check", json!({"manual": true}));
    let mut h = show_window(r.k.view());
    // 1. The changelog link asks for the release page of the question; the question stays
    control(&h, "View changelog").click();
    h.run();
    let asked = commands(h.state_mut().intents.drain());
    assert_eq!(
        asked,
        [Request::new("update.open_changelog", Origin::Ui).params(json!({}))]
    );
    // Run what the window asked on the kernel, as the shell does with its intents
    for request in asked {
        r.k.dispatch(request).unwrap();
    }
    r.k.settle().unwrap();
    assert_eq!(
        r.launcher.calls(),
        [LaunchCall::Url("https://example.com/r".into())]
    );
    assert!(r.state().question.is_some());
    // 2. Yes answers true; the install is staged for the next quit
    control(&h, "Yes").click();
    h.run();
    let asked = commands(h.state_mut().intents.drain());
    assert_eq!(
        asked,
        [Request::new("update.answer", Origin::Ui).params(json!({"yes": true}))]
    );
    // Run the answer on the kernel
    for request in asked {
        r.k.dispatch(request).unwrap();
    }
    r.k.settle().unwrap();
    assert!(r.state().install_pending);
}

/// Covers: [F-UPD-07][S-COM-08]
///
/// Spec `update-message-window.test.tsx:51-52` (No answers `false`) and the original `UpdateMessageWindow.axaml.cs`
/// `Closing`: "if (_result == DialogResult.None) _result = DialogResult.No" - closing the window with the OS button is
/// the answer No (otherwise the question would stay open and block every later check).
#[test]
fn no_and_the_os_close_button_both_answer_no() {
    let mut r = rig(false);
    r.ui("update.check", json!({"manual": true}));
    // 1. The No button
    let mut h = show_window(r.k.view());
    control(&h, "No").click();
    h.run();
    let by_button = commands(h.state_mut().intents.drain());
    assert_eq!(
        by_button,
        [Request::new("update.answer", Origin::Ui).params(json!({"yes": false}))]
    );
    // 2. The OS close button of the window
    let mut closed = show_window(r.k.view());
    closed
        .input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    closed.run();
    let by_close = commands(closed.state_mut().intents.drain());
    assert_eq!(by_close, by_button);
}

/// Covers: [S-COM-08]
///
/// Spec `update-message-window.test.tsx:67-72`: "without a pending question the window is empty" - no buttons, no text
/// of the question, no progress bar; the shell closes such a window.
#[test]
fn a_window_without_a_question_draws_no_controls() {
    let r = rig(false);
    // The state has no question: the content shows nothing of the update flow
    let h = show_window(r.k.view());
    assert!(!has(&h, "Yes") && !has(&h, "No") && !has(&h, "View changelog"));
    assert_eq!(bars(&h), Vec::<Option<f64>>::new());
    let text = flat(&h);
    assert!(!text.contains("Would you like"), "{text:?}");
    // Drawing the empty window pushed no intent
    assert!(h.state().intents.is_empty());
}

/// The window as the old one opens: 400 x 300 (the harness keeps 8 px at every side).
fn at_old_size(view: UpdateView) -> Harness<'static, Screen> {
    // The window opens at the standard size
    let mut h = screen(view);
    h.set_size(vec2(416.0, 316.0));
    h.run();
    h
}

/// Where the words `wanted` were painted: the galley's own rectangle.
fn painted<S>(h: &Harness<'_, S>, wanted: &str) -> egui::Rect {
    h.output()
        .shapes
        .iter()
        .find_map(|s| {
            // Only text shapes carry words
            if let egui::Shape::Text(t) = &s.shape {
                // The one with the wanted words
                return (t.galley.text() == wanted).then(|| t.galley.rect.translate(t.pos.to_vec2()));
            }
            None
        })
        .unwrap_or_else(|| panic!("{wanted:?} is not painted"))
}

/// Covers: [UI-S-11-04][S-COM-08] the update window is the old dialog: a 44 px tile and the title, the two version rows with the
/// versions in a column 214 px in (24 px apart), the question, the changelog link in the middle, and a footer band with *No* and the
/// primary *Yes* on the bottom edge (s-com-08)
#[test]
fn the_update_window_is_the_old_dialog() {
    // Scenario: a stable release asked on an installer build
    let h = at_old_size(view(false, false, None));
    let at = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    // The tile and the title: 20 px in and 18 down, the title 14 px after the tile
    let tile = at("s-com-08-icon");
    assert!(
        (tile.left() - 28.0).abs() <= 2.0 && (tile.top() - 26.0).abs() <= 2.0,
        "{tile:?}"
    );
    assert!((tile.width() - 44.0).abs() <= 1.0, "{tile:?}");
    let title = painted(&h, "ShareX update is available");
    assert!((title.left() - (8.0 + 78.0)).abs() <= 3.0, "{title:?}");
    // The versions start 194 px after the labels (180 + 14), the rows are 24 px apart
    let (current, latest) = (painted(&h, "1.0.0"), painted(&h, "1.1.0"));
    assert!((current.left() - (8.0 + 214.0)).abs() <= 3.0, "{current:?}");
    // The first row starts 93 px down: the head (68), the body's 12 px and the list's 13 px of margin
    assert!((current.top() - (8.0 + 93.0)).abs() <= 3.0, "{current:?}");
    assert!(
        (latest.top() - current.top() - 24.0).abs() <= 1.5,
        "{current:?} {latest:?}"
    );
    // The question is 27 px under the second row's line (13 of the list's margin and the body gap of 14)
    let question = painted(&h, "Would you like to download and install it?");
    assert!(
        (question.top() - latest.top() - 18.0 - 27.0).abs() <= 3.0,
        "{latest:?} {question:?}"
    );
    // The link is in the middle of the window
    let link = painted(&h, "View changelog");
    assert!((link.center().x - (8.0 + 200.0)).abs() <= 4.0, "{link:?}");
    // The footer: Yes ends 20 px before the window's edge, 34 high, 13 px above its bottom; No is 8 px before it
    let (yes, no) = (at("s-com-08-yes"), at("s-com-08-no"));
    assert!((yes.right() - (8.0 + 380.0)).abs() <= 2.0, "{yes:?}");
    assert!(
        (yes.height() - 34.0).abs() <= 1.0 && (yes.top() - (8.0 + 254.0)).abs() <= 3.0,
        "{yes:?}"
    );
    assert!((yes.left() - no.right() - 8.0).abs() <= 2.0, "{no:?} {yes:?}");
}
