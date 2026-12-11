//! The MEGA two-factor prompt of the destination settings window (S-DEST-01), drawn over its real state.
//! Ported from: `$TS service-cards.tsx` `renderTwoFactor` (`<TextField ... onEnter={submit} autoFocus testId="mega-2fa-code" />`).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use sx_feature_upload::UPLOAD_EN;
use sx_feature_upload::ui::model::{Action, Draw, Local};
use sx_feature_upload::ui::render_service::render_two_factor;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The window state of the prompt and what it answered so far.
struct Rig {
    local: Local,
    answers: Vec<Action>,
    theme: Theme,
    i18n: I18n,
}

/// A harness with the prompt open (MEGA asked for the code) and an empty box.
fn harness() -> Harness<'static, Rig> {
    let mut i18n = I18n::new();
    // The catalogs the prompt draws its texts from
    for (feature, ftl) in [
        ("kernel", KERNEL_EN),
        ("shell", sx_shell::SHELL_EN),
        ("upload", UPLOAD_EN),
    ] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    let rig = Rig {
        // The prompt is open while `two_factor` holds the typed code
        local: Local {
            two_factor: Some(String::new()),
            ..Local::default()
        },
        answers: Vec::new(),
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        i18n,
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(700.0, 400.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                // Each frame installs the look and draws the prompt over the window state
                rig.theme.apply(ui.ctx());
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let config = json!({});
                let draw = Draw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    config: &config,
                    cards: &[],
                    preview: "",
                };
                let answers = render_two_factor(ui, &draw, &mut rig.local);
                rig.answers.extend(answers);
            },
            rig,
        );
    h.input_mut().focused = true;
    h.run_steps(8);
    h
}

/// Focuses the code box and types `code` into it.
fn type_code(h: &mut Harness<'_, Rig>, code: &str) {
    h.get_by(|n| n.author_id() == Some("s-dest-mega-2fa-code"))
        .focus();
    h.get_by(|n| n.author_id() == Some("s-dest-mega-2fa-code"))
        .type_text(code);
    h.run_steps(4);
}

/// Covers: [FS-10-09][F-DST-027][S-DEST-01] OK sends the typed code and the box is trimmed (the control of the Enter test)
#[test]
fn ok_in_the_two_factor_prompt_sends_the_code() {
    let mut h = harness();
    // The code is typed with stray spaces; OK sends it trimmed
    type_code(&mut h, "  123456 ");
    h.get_by(|n| n.author_id() == Some("s-dest-mega-2fa-ok")).click();
    h.run_steps(8);
    let answers = &h.state().answers;
    assert!(
        matches!(answers.as_slice(), [Action::TwoFactor(Some(code))] if code == "123456"),
        "{answers:?}"
    );
}

/// Covers: [FS-10-09][F-DST-027][S-DEST-01] Enter in the code box sends the code like OK does
/// Ports: `$TS` `service-cards.tsx` (`onEnter={submit}` of the `mega-2fa-code` field)
#[test]
fn enter_in_the_two_factor_box_sends_the_code() {
    let mut h = harness();
    // The prompt is open; the code is typed into the box
    type_code(&mut h, "123456");
    // Enter, not the OK button
    h.key_press(Key::Enter);
    h.run_steps(8);
    let answers = &h.state().answers;
    assert!(
        matches!(answers.as_slice(), [Action::TwoFactor(Some(code))] if code == "123456"),
        "{answers:?}"
    );
}
