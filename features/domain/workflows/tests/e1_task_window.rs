//! E1: the buttons of the task settings window that open other things do something (plan E1, gap G10).
//!
//! Spec (the original `TaskSettingsPageBuilder`, and `$TS ui-dom/src/settings/task/task-settings.tsx:19-25`):
//! * Effects page, "Image effects configuration…" opens the image effects window
//!   (`TaskHelpers.OpenImageEffectsSingleton`; `$TS services.imageEffects.openWindow({ mode: "presets" })`);
//! * General page, "Destinations…" opens the destinations menu, a list of uploaders per kind
//!   (`TaskSettingsPageBuilder.DestinationMenu` → `MainMenuBuilder.BuildDestinationsMenu`).
//!
//! The window is the real `TaskSettingsWindow` over a real kernel with the workflows feature; the intents it pushes are
//! what the shell would act on.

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
use sx_shell::kinds::ViewportKind;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::a11y::make_id;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The window, what it reads and the intents it pushed.
struct Win {
    window: TaskSettingsWindow,
    view: ReadView,
    intents: Intents,
    seen: Vec<Intent>,
    i18n: I18n,
    theme: Theme,
}

/// The real task settings window for the default task settings, drawn once.
fn open() -> (TestKernel, Harness<'static, Win>) {
    // A kernel with the workflows feature holds the default task settings the window shows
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
        window: TaskSettingsWindow::new("macos", Box::new(|_| Support::Yes), Box::new(|_| Vec::new())),
        view: kernel.view(),
        intents: Intents::default(),
        seen: Vec::new(),
        i18n,
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
    };
    // Draw the window as the shell does, then keep the intents it pushed
    let mut h = Harness::builder()
        // Tall: a button far down a long page is clipped by the scroll area, and a click outside the clip is not delivered
        .with_size(egui::vec2(1100.0, 3000.0))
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
                win.window.show(ui, &mut cx);
                win.seen.extend(win.intents.drain());
            },
            win,
        );
    h.run();
    (kernel, h)
}

/// Clicks the widget with this id and lets the window answer.
fn click(h: &mut Harness<'static, Win>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run_steps(3);
}

/// Covers: [S-SET-02][F-UI-19] Effects page, "Image effects configuration…".
/// Spec: pressing it opens the image effects window; nothing else is asked of the shell.
#[test]
fn image_effects_configuration_opens_the_image_effects_window() {
    let (_kernel, mut h) = open();
    // Go to the Effects page, then press the button
    click(&mut h, "t-image-effects");
    click(&mut h, &make_id(&["control", "t-imageEffectsConfig"]));
    // Everything the window asked of the shell, in order
    let asked: Vec<String> = h.state().seen.iter().map(|i| format!("{i:?}")).collect();
    assert_eq!(asked, [format!("OpenViewport({:?})", ViewportKind::ImageEffects)]);
}

/// Covers: [S-SET-02][F-UI-19] General page, "Destinations…".
/// Spec: pressing it is never a no-op: the original opens a menu of destination lists. Here the window either draws
/// new widgets (the menu) or asks the shell for something; a button that changes nothing fails.
#[test]
fn the_destinations_button_opens_the_destinations_menu() {
    let (_kernel, mut h) = open();
    let widgets = |h: &Harness<'static, Win>| h.query_all_by(|_| true).count();
    // The General page opens first in default mode
    let before = widgets(&h);
    click(&mut h, &make_id(&["control", "t-generalDestinations"]));
    assert!(
        widgets(&h) > before || !h.state().seen.is_empty(),
        "pressing Destinations… changed nothing: {before} widgets before and after, no intent"
    );
}
