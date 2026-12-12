//! E1: the buttons of the task settings window that open other things do something (plan E1, gap G10).
//!
//! Spec (the original `TaskSettingsPageBuilder`, and `$TS ui-dom/src/settings/task/task-settings.tsx:19-25`):
//! * Effects page, "Image effects configuration…" opens the image effects window
//!   (`TaskHelpers.OpenImageEffectsSingleton`; `$TS services.imageEffects.openWindow({ mode: "presets" })`);
//! * the two "Destinations…" buttons (General page, and the Task page of a workflow) follow `$TS`, not the original: `$TS`
//!   ships them disabled, `action("destinations", …, { pending: "P5-15" })` (`$TS packages/core/src/features/settings-ui/
//!   task-pages.ts:102` and `:119`), and `controlState` turns a `pending` action into `disabled` with the reason
//!   "not-available-yet" (`settings-ui/model.ts:143`). The original opens a menu of destination lists
//!   (`TaskSettingsPageBuilder.DestinationMenu`); that is not built here. Decision of the plan owner, parity with `$TS` first.
//!
//! The window is the real `TaskSettingsWindow` over a real kernel with the workflows feature; the intents it pushes are
//! what the shell would act on.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use sx_config::platform::Platform;
use sx_contracts::origin::Origin;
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

/// The real task settings window for the default task settings (`workflow` `None`) or for workflow number `workflow`,
/// drawn once.
fn open(workflow: Option<usize>) -> (TestKernel, Harness<'static, Win>) {
    // A kernel with the workflows feature holds the default task settings the window shows
    let mut kernel = TestKernel::with(KernelBuilder::new().add(Workflows::new(Platform::Macos)))
        .platform(fake_platform())
        .start()
        .unwrap();
    // A workflow target needs a list: the default workflows, then the window is pointed at the chosen one
    if let Some(index) = workflow {
        // The reset builds the list, the edit points the window at workflow `index`
        for (id, params) in [
            ("workflows.reset_defaults", json!(null)),
            ("workflows.edit_task", json!({ "index": index })),
        ] {
            kernel.dispatch_as(Origin::Ui, id, params).unwrap();
        }
    }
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
    let (_kernel, mut h) = open(None);
    // Go to the Effects page, then press the button
    click(&mut h, "t-image-effects");
    click(&mut h, &make_id(&["control", "t-imageEffectsConfig"]));
    // Everything the window asked of the shell, in order
    let asked: Vec<String> = h.state().seen.iter().map(|i| format!("{i:?}")).collect();
    assert_eq!(asked, [format!("OpenViewport({:?})", ViewportKind::ImageEffects)]);
}

/// Covers: [S-SET-02][F-UI-19] "Destinations…" on the General page and on the Task page of a workflow.
/// Spec (`$TS`, see the file doc): both buttons are drawn disabled, and pressing one changes nothing: no new widget and
/// nothing asked of the shell.
#[test]
fn the_destinations_buttons_are_disabled_and_do_nothing() {
    // The General page opens first in default mode; the Task page opens first for a workflow
    for (id, workflow) in [("t-generalDestinations", None), ("t-destinations", Some(0))] {
        let (_kernel, mut h) = open(workflow);
        let button = make_id(&["control", id]);
        assert!(
            h.get_by(|n| n.author_id() == Some(button.as_str()))
                .accesskit_node()
                .is_disabled(),
            "{id} is drawn enabled; $TS draws it disabled (not-available-yet)"
        );
        // Pressing it changes nothing
        let before = h.query_all_by(|_| true).count();
        click(&mut h, &button);
        assert_eq!(
            h.query_all_by(|_| true).count(),
            before,
            "{id}: widgets after the press"
        );
        assert!(h.state().seen.is_empty(), "{id}: intents after the press");
    }
}
