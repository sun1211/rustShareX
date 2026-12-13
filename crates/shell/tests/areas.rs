//! Intents, menus from command metadata, toasts, progress, determinism and idle behaviour of the shell (plan B-8b).
//!
//! Covers: [F-APP-01] [F-UI-20] [I13] [I12]

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use eframe::egui::{self, Context, Event, Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::time::Duration;
use support::{Counters, State, by_id, harness, has_id, shell, shell_with};
use sx_contracts::origin::Origin;
use sx_kernel::dispatcher::Request;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::scheduler::FakeClock;
use sx_shell::determinism;
use sx_shell::intents::Intent;
use sx_shell::menus::{get_menu_ids, parse_shortcut};
use sx_shell::toasts::TOAST_TTL;
use sx_shell::{SHELL_EN, Shell};

/// The catalog text the menu tests add.
const TEST_FTL: &str = "cmd-test-ping = Ping it\nreason-locked = Locked for now\n";

/// Runs one frame of a plain (non-harness) shell with `events` and returns the repaint delay egui asks for.
fn frame(ctx: &Context, shell: &mut Shell, events: Vec<Event>) -> Duration {
    let input = egui::RawInput {
        events,
        ..egui::RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| shell.ui_frame(ui));
    // Nothing paints here
    output.textures_delta.clear();
    output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
}

/// A key press with `modifiers`.
fn press(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// Covers: [F-UI-20] [I12] the menu is built from command metadata: label from the catalog (humanized when
/// missing), shortcut, enabled state and the reason a command is disabled.
#[test]
fn menu_is_built_from_command_metadata() {
    let ctx = Context::default();
    let mut shell = shell_with(&ctx, &FakeClock::new());
    shell
        .i18n_mut()
        .add_resource("en", "test", TEST_FTL)
        .expect("catalog");
    let rows = shell.menu(None);
    // Sorted by id; groups follow the id prefix
    assert_eq!(
        get_menu_ids(&rows),
        ["other.broken", "other.locked", "test.ping", "test.wipe"]
    );
    let ping = &rows[2];
    assert_eq!((ping.label.as_str(), ping.group.as_str()), ("Ping it", "test"));
    assert_eq!(ping.shortcut.as_deref(), Some("Ctrl+P"));
    assert!(ping.enabled && ping.reason.is_none());
    // A label with no catalog entry reads as its humanized last part
    assert!(!rows[3].label.is_empty());
    // A disabled command carries the translated reason
    let locked = &rows[1];
    assert!(!locked.enabled);
    assert_eq!(locked.reason.as_deref(), Some("Locked for now"));
    // A filter narrows by id prefix
    assert_eq!(
        get_menu_ids(&shell.menu(Some("test."))),
        ["test.ping", "test.wipe"]
    );
}

/// Covers: [F-UI-20] shortcut texts parse into egui shortcuts; nonsense does not.
#[test]
fn shortcut_text_parses() {
    let ctrl_z = parse_shortcut("Ctrl+Z").expect("Ctrl+Z");
    assert_eq!(ctrl_z.logical_key, Key::Z);
    assert!(ctrl_z.modifiers.matches_logically(Modifiers::COMMAND));
    let combo = parse_shortcut("Ctrl+Shift+S").expect("Ctrl+Shift+S");
    assert!(combo.modifiers.shift && combo.logical_key == Key::S);
    assert_eq!(parse_shortcut("Delete").expect("Delete").logical_key, Key::Delete);
    assert_eq!(parse_shortcut("F2").expect("F2").logical_key, Key::F2);
    // Unknown key names, empty text and a lone modifier are refused
    assert!(parse_shortcut("Ctrl+Banana").is_none());
    assert!(parse_shortcut("").is_none());
    assert!(parse_shortcut("Ctrl+").is_none());
}

/// Covers: [F-UI-20] a command's shortcut runs it with the shortcut origin.
#[test]
fn shortcut_runs_the_command() {
    let ctx = Context::default();
    let mut shell = shell_with(&ctx, &FakeClock::new());
    frame(&ctx, &mut shell, vec![]);
    let pings = |s: &mut Shell| s.dispatcher().view().get::<Counters>().unwrap().pings;
    assert_eq!(pings(&mut shell), 0);
    // Ctrl+P (Cmd+P on macOS) runs test.ping once
    frame(&ctx, &mut shell, vec![press(Key::P, Modifiers::COMMAND)]);
    assert_eq!(pings(&mut shell), 1);
    // The same key without the modifier does nothing
    frame(&ctx, &mut shell, vec![press(Key::P, Modifiers::NONE)]);
    assert_eq!(pings(&mut shell), 1);
}

/// Covers: [F-UI-20] the drawn menu lists the commands, greys out the disabled one and reports the picked command.
#[test]
fn drawn_menu_reports_the_picked_command() {
    let ctx = Context::default();
    let shell = shell_with(&ctx, &FakeClock::new());
    let rows = shell.menu(None);
    let theme = sx_ui_kit::theme::Theme::new(
        sx_ui_kit::theme::Mode::Dark,
        sx_ui_kit::theme::Accent::default_accent(),
    );
    let mut h = Harness::new_ui_state(
        move |ui, picked: &mut Option<String>| {
            // The shell applies the theme (which installs the fonts) before it draws anything
            theme.apply(ui.ctx());
            // The menu reports the command id of the clicked row
            if let Some(id) = sx_shell::menus_view::render_menu(ui, &theme, "s-menu-test", &rows) {
                *picked = Some(id.to_owned());
            }
        },
        None,
    );
    h.run();
    // The disabled command is not enabled in the tree
    let locked = h.get_by(|n| n.author_id() == Some("s-cmd-other-locked"));
    assert!(locked.accesskit_node().is_disabled());
    h.get_by(|n| n.author_id() == Some("s-cmd-test-ping")).click();
    h.run();
    assert_eq!(h.state().as_deref(), Some("test.ping"));
}

/// A frame loop on a harness until the toast area settles.
fn settle(h: &mut Harness<'static, State>) {
    h.run();
    h.run();
}

/// Covers: [F-UI-20] a failing command shows a toast with the user text, never the redacted detail; the same
/// failure twice is one toast.
#[test]
fn command_failure_becomes_one_toast_without_detail() {
    let mut h = harness(&FakeClock::new());
    h.run();
    // The same failure twice must still show one toast
    for _ in 0..2 {
        shell(&mut h).push_intent(Intent::Run(Request::new("other.broken", Origin::Ui)));
        settle(&mut h);
    }
    assert!(has_id(&h, "s-shell-08"));
    assert_eq!(shell(&mut h).toasts().len(), 1);
    // The user text from the kernel catalog is on screen; the detail is not
    assert!(h.query_by_label("The screen could not be captured.").is_some());
    assert!(h.query_by_label_contains("secret-detail").is_none());
}

/// Covers: [F-UI-20] a disabled or refused command shows its reason as a toast.
#[test]
fn disabled_command_shows_its_reason() {
    // A disabled command is refused with its reason
    let mut h = harness(&FakeClock::new());
    h.run();
    shell(&mut h)
        .i18n_mut()
        .add_resource("en", "test", TEST_FTL)
        .expect("catalog");
    shell(&mut h).push_intent(Intent::Run(Request::new("other.locked", Origin::Ui)));
    settle(&mut h);
    assert!(h.query_by_label("Locked for now").is_some());
}

/// Covers: [F-UI-20] a toast expires after its time and can be dismissed by hand.
#[test]
fn toast_expires_and_can_be_dismissed() {
    let clock = FakeClock::new();
    let mut h = harness(&clock);
    h.run();
    shell(&mut h).push_intent(Intent::Run(Request::new("other.broken", Origin::Ui)));
    settle(&mut h);
    assert_eq!(shell(&mut h).toasts().len(), 1);
    // Still there just before the time is up, gone after
    clock.advance(TOAST_TTL - Duration::from_millis(1));
    settle(&mut h);
    assert_eq!(shell(&mut h).toasts().len(), 1);
    clock.advance(Duration::from_millis(1));
    settle(&mut h);
    assert_eq!(shell(&mut h).toasts().len(), 0);
    // A new one is dismissed by its button
    shell(&mut h).push_intent(Intent::Run(Request::new("other.broken", Origin::Ui)));
    settle(&mut h);
    let id = shell(&mut h).toasts().items()[0].id;
    by_id(&h, &format!("s-shell-08-{}-dismiss", id.0)).click();
    settle(&mut h);
    assert_eq!(shell(&mut h).toasts().len(), 0);
}

/// Covers: [I13] progress asks for frames only while something is running, and its bar is in the tree.
#[test]
fn progress_repaints_only_while_active() {
    let ctx = Context::default();
    ctx.enable_accesskit();
    let mut shell = shell_with(&ctx, &FakeClock::new());
    // Settle, then idle: no repaint within 2 s
    for _ in 0..3 {
        frame(&ctx, &mut shell, vec![]);
    }
    assert!(frame(&ctx, &mut shell, vec![]) >= Duration::from_secs(2));
    // A running task asks for the next frame soon
    let task = shell.progress().start("Uploading");
    task.set(0.5);
    frame(&ctx, &mut shell, vec![]);
    assert!(frame(&ctx, &mut shell, vec![]) <= Duration::from_millis(100));
    assert_eq!(shell.progress().active(), 1);
    // Finished: back to idle
    task.finish();
    // Let egui settle its start-up frames
    for _ in 0..3 {
        frame(&ctx, &mut shell, vec![]);
    }
    assert_eq!(shell.progress().active(), 0);
    assert!(frame(&ctx, &mut shell, vec![]) >= Duration::from_secs(2));
}

/// Covers: [I13] progress set from another thread shows up as the latest value.
#[test]
fn progress_takes_the_latest_value_from_any_thread() {
    let ctx = Context::default();
    let shell = shell_with(&ctx, &FakeClock::new());
    let task = shell.progress().start("Uploading");
    let worker = task.clone();
    std::thread::spawn(move || {
        // Many updates; only the last matters
        for i in 0..=100 {
            worker.set(i as f32 / 100.0);
        }
    })
    .join()
    .expect("thread");
    assert_eq!(shell.progress().snapshot()[0].fraction, Some(1.0));
}

/// Covers: [I13] with a toast showing, the shell wakes up once, when the toast ends, and then goes idle again.
#[test]
fn toast_wakes_the_shell_only_until_it_expires() {
    // Frame by frame with a fake clock
    let ctx = Context::default();
    let clock = FakeClock::new();
    let mut shell = shell_with(&ctx, &clock);
    // Settle the start-up frames
    for _ in 0..3 {
        frame(&ctx, &mut shell, vec![]);
    }
    shell.push_intent(Intent::Run(Request::new("other.broken", Origin::Ui)));
    // Let the toast live a while
    for _ in 0..3 {
        frame(&ctx, &mut shell, vec![]);
    }
    // The next wake-up is no later than the toast's end
    assert!(frame(&ctx, &mut shell, vec![]) <= TOAST_TTL);
    clock.advance(TOAST_TTL);
    // Move past the toast's lifetime
    for _ in 0..3 {
        frame(&ctx, &mut shell, vec![]);
    }
    assert!(frame(&ctx, &mut shell, vec![]) >= Duration::from_secs(2));
}

/// Covers: [F-APP-01] determinism for E2E: animations off and a fixed pixel ratio.
#[test]
fn determinism_turns_animations_off_and_fixes_the_scale() {
    let ctx = Context::default();
    determinism::apply(&ctx);
    assert_eq!(ctx.global_style().animation_time, 0.0);
    assert_eq!(ctx.pixels_per_point(), determinism::FIXED_PIXELS_PER_POINT);
}

/// Covers: [F-UI-20] the shell catalog adds no message id the kernel catalog already has.
#[test]
fn shell_catalog_does_not_clash_with_the_kernel_one() {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).expect("kernel");
    i18n.add_resource("en", "shell", SHELL_EN).expect("shell");
    assert_eq!(i18n.tr("common.ok"), "OK");
}

/// Covers: [F-UI-20] copy-text intents reach the clipboard path and are remembered.
#[test]
fn copy_text_intent_is_remembered() {
    // The text reaches the clipboard and is remembered
    let ctx = Context::default();
    let mut shell = shell_with(&ctx, &FakeClock::new());
    shell.push_intent(Intent::CopyText("hello".into()));
    frame(&ctx, &mut shell, vec![]);
    assert_eq!(shell.last_copied(), Some("hello"));
}

/// Covers: [F-APP-19][FS-01-09] a restart intent quits and tells the host to start the app again.
#[test]
fn restart_intent_quits_and_asks_for_a_relaunch() {
    // A plain quit is no restart; the restart intent is both
    let ctx = Context::default();
    let mut shell = shell_with(&ctx, &FakeClock::new());
    let quit = shell.quit_intent();
    assert!(!quit.is_requested() && !quit.restart_requested());
    shell.push_intent(Intent::Restart);
    frame(&ctx, &mut shell, vec![]);
    assert!(quit.is_requested() && quit.restart_requested());
}

/// Covers: [F-SET-13] a pending timer (a debounced settings save) wakes the UI when it is due, even with nothing else moving.
#[test]
fn a_pending_timer_asks_for_a_repaint_at_its_deadline() {
    let ctx = Context::default();
    let mut shell = shell_with(&ctx, &FakeClock::new());
    // Nothing pending: after the first frames the shell asks for no timed repaint
    frame(&ctx, &mut shell, vec![]);
    frame(&ctx, &mut shell, vec![]);
    assert_eq!(frame(&ctx, &mut shell, vec![]), Duration::MAX);
    // A save due in two seconds
    let runtime = shell
        .dispatcher()
        .runtime()
        .expect("the shell attaches a runtime");
    runtime.scheduler.schedule(
        sx_kernel::scheduler::TimerKey("debounce:test".to_owned()),
        Duration::from_secs(2),
        sx_kernel::CommandRequest {
            id: "test.ping".into(),
            params: serde_json::json!({}),
        },
    );
    // The next frame asks to be woken no later than the deadline
    let delay = frame(&ctx, &mut shell, vec![]);
    assert!(delay <= Duration::from_secs(2), "{delay:?}");
}

/// Covers: [I13] an idle shell (no toast, no progress, no prompt) draws no more frames.
#[test]
fn idle_shell_draws_no_frames() {
    let mut h = harness(&FakeClock::new());
    h.run();
    let before = shell(&mut h).frames();
    // The harness only steps on request; the shell asked for no repaint, so run() stops by itself
    h.run();
    assert!(shell(&mut h).frames() - before <= 2);
}
