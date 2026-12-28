//! The question in front of Escape (owner review 2026-12-28 #6).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use sx_kernel::i18n::I18n;
use sx_shell::escape::{confirm_escape, is_escape_asked, is_escape_pressed};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// A screen that only reacts to Escape; the state counts how often it was left.
fn screen() -> Harness<'static, u32> {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "shell", sx_shell::SHELL_EN).unwrap();
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    // The screen shows nothing of its own: only the question
    let mut h = Harness::builder().build_ui_state(
        move |ui, left: &mut u32| {
            sx_ui_kit::icons::install(ui.ctx());
            sx_ui_kit::fonts::install(ui.ctx());
            let escape = is_escape_pressed(ui.ctx());
            *left += u32::from(confirm_escape(ui.ctx(), &theme, &i18n, escape));
        },
        0,
    );
    h.run();
    h
}

fn has(h: &Harness<'_, u32>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn escape(h: &mut Harness<'_, u32>) {
    h.key_press(Key::Escape);
    h.run();
}

/// Covers: [F-CAP-01] Escape asks and leaves nothing yet; No and a second Escape keep the screen, and the question can come again
#[test]
fn escape_asks_and_no_or_escape_stays() {
    let mut h = screen();
    assert!(!has(&h, "s-escape"));
    // The two ways to stay
    for by_key in [false, true] {
        escape(&mut h);
        assert!(has(&h, "s-escape") && is_escape_asked(&h.ctx));
        assert!(h.query_all_by_label("Exit and cancel?").next().is_some());
        assert_eq!(*h.state(), 0);
        // Escape again, or the No button
        if by_key {
            escape(&mut h);
        } else {
            h.get_by(|n| n.author_id() == Some("s-escape-no")).click();
            h.run();
        }
        assert!(!has(&h, "s-escape") && !is_escape_asked(&h.ctx));
        assert_eq!(*h.state(), 0);
    }
}

/// Covers: [F-CAP-01] Yes, by mouse or by Enter, leaves once
#[test]
fn yes_or_enter_leaves_once() {
    let mut h = screen();
    escape(&mut h);
    h.get_by(|n| n.author_id() == Some("s-escape-yes")).click();
    h.run();
    assert_eq!((*h.state(), has(&h, "s-escape")), (1, false));
    // The second time by keyboard: Yes has the focus
    escape(&mut h);
    h.key_press(Key::Enter);
    h.run();
    assert_eq!((*h.state(), has(&h, "s-escape")), (2, false));
}

/// Covers: [F-CAP-01] a held Escape opens the question once; its key repeats do not answer it
#[test]
fn a_held_escape_does_not_answer_the_question() {
    let mut h = screen();
    // The key goes down and stays down
    h.key_down(Key::Escape);
    h.run();
    assert!(has(&h, "s-escape"));
    h.event(egui::Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.run();
    assert!(has(&h, "s-escape"));
}
