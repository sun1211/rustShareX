//! UI-F-10: the cards of one Task settings page drawn inside another window (the mouse highlighter window of the old
//! app holds the same form as the Task settings page "Mouse highlighter": `$TS`
//! `packages/ui-dom/src/tools/mouse-highlighter/mouse-highlighter-windows.tsx:40` draws
//! `<TaskPageControls pageId="tools-mouse-highlighter">`).
//!
//! Spec: the form is the page's own cards (one definition, not a copy): every control of the old picture `s-tool-25` is
//! there, the page's own title and navigation are not, and an edit is the same `settings.set` of the default task
//! settings that the Task settings page sends.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use sx_config::platform::Platform;
use sx_feature_workflows::ui::TaskSettingsWindow;
use sx_feature_workflows::{WORKFLOWS_EN, Workflows};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{KernelBuilder, ReadView};
use sx_settings_model::Support;
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::WindowCx;
use sx_ui_kit::a11y::make_id;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The page of the form.
const PAGE: &str = "t-tools-mouse-highlighter";
/// The path of the setting every edit of the form writes below.
const OPTIONS: &str = "DefaultTaskSettings.ToolsSettings.MouseHighlighterOptions";

/// The form, what it reads and the intents it pushed.
struct Win {
    form: TaskSettingsWindow,
    view: ReadView,
    intents: Intents,
    seen: Vec<Intent>,
    i18n: I18n,
    theme: Theme,
}

/// The form of the mouse highlighter page, drawn once over a real kernel with the workflows feature.
fn open() -> (TestKernel, Harness<'static, Win>) {
    // A kernel with the workflows feature holds the default task settings the form shows
    let kernel = TestKernel::with(KernelBuilder::new().add(Workflows::new(Platform::Macos)))
        .platform(fake_platform())
        .start()
        .unwrap();
    let mut i18n = I18n::new();
    // The kernel and the workflows catalogs
    for (feature, ftl) in [("kernel", KERNEL_EN), ("workflows", WORKFLOWS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    let win = Win {
        form: TaskSettingsWindow::new("macos", Box::new(|_| Support::Yes), Box::new(|_| Vec::new())),
        view: kernel.view(),
        intents: Intents::default(),
        seen: Vec::new(),
        i18n,
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
    };
    // Draw the form as a host window does, then keep the intents it pushed
    let mut h = Harness::builder()
        .with_size(egui::vec2(620.0, 1400.0))
        .build_ui_state(
            |ui, win: &mut Win| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let mut cx = WindowCx {
                    theme: &win.theme,
                    view: &win.view,
                    i18n: &win.i18n,
                    intents: &mut win.intents,
                };
                win.form.show_page(ui, &mut cx, PAGE);
                win.seen.extend(win.intents.drain());
            },
            win,
        );
    h.run();
    (kernel, h)
}

/// The id of a control of the page.
fn control(id: &str) -> String {
    make_id(&["control", id])
}

/// Covers: [UI-F-10-01][S-TOOL-25][S-SET-02] every control of the old form is drawn, the page's title and navigation are not.
/// Spec: the old window (`s-tool-25`, Ripple mode) lists Highlight mode, three click switches each with its colour and its
/// crosshairs, Ripple size / intensity / duration, Follow cursor and Automatically activate.
#[test]
fn the_form_draws_every_control_of_the_old_window_and_no_navigation() {
    let (_kernel, h) = open();
    // The fifteen controls of the Ripple mode, in the order of the old picture
    let want = [
        "t-highlightMode",
        "t-highlightPrimaryClicks",
        "t-primaryColor",
        "t-showPrimaryReleaseCrosshairs",
        "t-highlightSecondaryClicks",
        "t-secondaryColor",
        "t-showSecondaryReleaseCrosshairs",
        "t-highlightMiddleClicks",
        "t-middleColor",
        "t-showMiddleReleaseCrosshairs",
        "t-rippleSize",
        "t-rippleIntensity",
        "t-rippleDuration",
        "t-followCursorWhileHeld",
        "t-highlighterAutoActivate",
    ];
    // Each one is a node of the form
    for id in want {
        let wanted = control(id);
        assert!(
            h.query_all_by(|n| n.author_id() == Some(wanted.as_str())).count() > 0,
            "no node {wanted}"
        );
    }
    // The page's own navigation row of the Task settings window is not part of the form
    assert_eq!(
        h.query_all_by(|n| n.author_id() == Some("t-tools")).count(),
        0,
        "the form draws the page tree"
    );
}

/// Covers: [UI-F-10-02][S-TOOL-25] an edit of the form is the `settings.set` of the same path the Task page writes.
/// Spec: the highlighter reads `DefaultTaskSettings.ToolsSettings.MouseHighlighterOptions` (`highlighter_spec`); a press on
/// "Automatically activate when ShareX starts" asks the settings to save `AutoActivate` below that path.
#[test]
fn an_edit_of_the_form_saves_below_the_path_the_highlighter_reads() {
    let (_kernel, mut h) = open();
    let id = control("t-highlighterAutoActivate");
    h.get_by(|n| n.author_id() == Some(id.as_str())).click();
    h.run_steps(3);
    let mut sets = Vec::new();
    // One `settings.set` for the flag, nothing else: another command or another kind of intent does not count
    for intent in &h.state().seen {
        // Only a run of the settings command is an edit
        if let Intent::Run(request) = intent
            && request.id == "settings.set"
        {
            sets.push(request.params.clone());
        }
    }
    assert_eq!(sets.len(), 1, "settings.set intents: {sets:?}");
    assert_eq!(sets[0]["section"], "application");
    assert_eq!(sets[0]["path"], format!("{OPTIONS}.AutoActivate"));
    // The switch was off in the defaults: the press turns it on
    assert_eq!(sets[0]["value"], true);
}
