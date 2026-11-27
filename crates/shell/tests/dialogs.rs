//! Shell prompts (plan B-8b, S-COM-01..05 and S-DEST-06): the port of the `$TS` `dialogs.test.tsx` cases plus the
//! shell behaviour around them (queue, dialog viewport, the "needs force" confirmation).
//!
//! Covers: [F-UI-20] [S-COM-01] [S-COM-02] [S-COM-03] [S-COM-04] [S-COM-05] [S-DEST-06]

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use eframe::egui::{Key, Modifiers, accesskit::Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use support::{State, by_id, harness, has_id, shell};
use sx_contracts::origin::Origin;
use sx_kernel::dispatcher::Request;
use sx_kernel::scheduler::FakeClock;
use sx_shell::intents::Intent;
use sx_shell::prompts::{
    ErrorAction, ErrorWindowRequest, InputBoxRequest, MessageBoxButtons, MessageBoxIcon, MessageBoxRequest,
    MessageBoxResult, OutputBoxRequest, ParserSelectRequest, PromptAnswer, PromptId, PromptKind,
    SelectBoxOption, SelectBoxRequest, get_error_actions, get_parser_select_rows,
};

/// All seven button sets, in the order of the `$TS` `BUTTON_SETS`.
const ALL_SETS: [MessageBoxButtons; 7] = [
    MessageBoxButtons::Ok,
    MessageBoxButtons::OkCancel,
    MessageBoxButtons::AbortRetryIgnore,
    MessageBoxButtons::YesNoCancel,
    MessageBoxButtons::YesNo,
    MessageBoxButtons::RetryCancel,
    MessageBoxButtons::CancelTryContinue,
];

/// Queues `kind`, runs the frames that open the dialog window and returns the prompt's id.
fn ask(h: &mut Harness<'static, State>, kind: PromptKind) -> PromptId {
    // The first frame builds the shell, so run once before queueing
    h.run();
    let id = shell(h).prompt(kind);
    h.run();
    id
}

/// A message box request with the common defaults.
fn message(text: &str, buttons: MessageBoxButtons) -> MessageBoxRequest {
    MessageBoxRequest {
        message: text.to_owned(),
        buttons,
        ..MessageBoxRequest::default()
    }
}

/// The accessible name of the node `id`.
fn label_of(h: &Harness<'static, State>, id: &str) -> String {
    by_id(h, id).accesskit_node().label().unwrap_or_default()
}

/// The text value of the node `id`.
fn value_of(h: &Harness<'static, State>, id: &str) -> String {
    by_id(h, id).accesskit_node().value().unwrap_or_default()
}

/// The names of every button on screen, left to right and top to bottom.
fn button_labels(h: &Harness<'static, State>) -> Vec<String> {
    h.query_all_by_role(Role::Button)
        .map(|n| n.accesskit_node().label().unwrap_or_default())
        .collect()
}

/// A fresh harness with a fake clock.
fn fresh() -> Harness<'static, State> {
    harness(&FakeClock::new())
}

/// Covers: [F-UI-20] [S-COM-01] every button set shows its buttons in order with the right labels.
/// Ports: R5-06 dialogs#1
#[test]
fn message_box_shows_every_button_set_in_order() {
    // Each set: its labels, left to right
    let expected: [&[&str]; 7] = [
        &["OK"],
        &["OK", "Cancel"],
        &["Abort", "Retry", "Ignore"],
        &["Yes", "No", "Cancel"],
        &["Yes", "No"],
        &["Retry", "Cancel"],
        &["Cancel", "Try again", "Continue"],
    ];
    // Every button set shows its buttons in the original order
    for (set, labels) in ALL_SETS.into_iter().zip(expected) {
        let mut h = fresh();
        ask(&mut h, PromptKind::Message(message("m", set)));
        assert_eq!(button_labels(&h), labels, "set {set:?}");
    }
}

/// Covers: [F-UI-20] [S-COM-01] a press returns its result; the title defaults to ShareX; the default button is
/// the focused (primary) one.
/// Ports: R5-06 dialogs#2
#[test]
fn message_box_returns_pressed_button_and_focuses_default() {
    let mut h = fresh();
    let request = MessageBoxRequest {
        message: "Delete?".into(),
        buttons: MessageBoxButtons::YesNoCancel,
        default_button: 1,
        icon: MessageBoxIcon::Question,
        ..MessageBoxRequest::default()
    };
    // The primary button is the clamped default index
    assert_eq!(request.default_index(), 1);
    let id = ask(&mut h, PromptKind::Message(request));
    // Title, message and the focused default (second) button
    assert_eq!(label_of(&h, "s-com-01"), "ShareX");
    assert_eq!(label_of(&h, "s-com-01-message"), "Delete?");
    assert!(by_id(&h, "s-com-01-no").accesskit_node().is_focused());
    // A press returns that result
    by_id(&h, "s-com-01-yes").click();
    h.run();
    assert_eq!(
        shell(&mut h).take_answer(id),
        Some(PromptAnswer::Message(MessageBoxResult::Yes))
    );
}

/// Covers: [F-UI-20] [S-COM-01] Esc answers Cancel, else No, else OK, and nothing for Abort/Retry/Ignore.
/// Ports: R5-06 dialogs#3
#[test]
fn message_box_escape_answers_cancel_else_no_else_ok() {
    // The table over every set
    let answers: Vec<_> = ALL_SETS.iter().map(|s| s.escape_result()).collect();
    assert_eq!(
        answers,
        [
            Some(MessageBoxResult::Ok),
            Some(MessageBoxResult::Cancel),
            None,
            Some(MessageBoxResult::Cancel),
            Some(MessageBoxResult::No),
            Some(MessageBoxResult::Cancel),
            Some(MessageBoxResult::Cancel),
        ]
    );
    // And live: Esc on a Yes/No box answers No
    let mut h = fresh();
    let id = ask(
        &mut h,
        PromptKind::Message(message("m", MessageBoxButtons::YesNo)),
    );
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(
        shell(&mut h).take_answer(id),
        Some(PromptAnswer::Message(MessageBoxResult::No))
    );
}

/// Covers: [F-UI-20] [S-COM-01] an Abort/Retry/Ignore box ignores Esc.
/// Ports: R5-06 dialogs#4
#[test]
fn abort_retry_ignore_ignores_escape() {
    let mut h = fresh();
    let id = ask(
        &mut h,
        PromptKind::Message(message("m", MessageBoxButtons::AbortRetryIgnore)),
    );
    h.key_press(Key::Escape);
    h.run();
    // Nothing answered, and the box is still on screen
    assert_eq!(shell(&mut h).take_answer(id), None);
    assert!(has_id(&h, "s-com-01"));
}

/// Covers: [F-UI-20] [S-COM-01] icon tiles for the four kinds, none for plain messages; a caption is the title.
/// Ports: R5-06 dialogs#5
#[test]
fn message_box_icons_and_caption() {
    // Every icon kind publishes its tile
    for icon in [
        MessageBoxIcon::Error,
        MessageBoxIcon::Warning,
        MessageBoxIcon::Question,
        MessageBoxIcon::Information,
    ] {
        let mut h = fresh();
        let request = MessageBoxRequest {
            message: "m".into(),
            icon,
            caption: Some("Custom".into()),
            ..MessageBoxRequest::default()
        };
        ask(&mut h, PromptKind::Message(request));
        // The tile names its kind; the caption is the dialog's name
        assert_eq!(label_of(&h, "s-com-01-icon"), icon.slug());
        assert_eq!(label_of(&h, "s-com-01"), "Custom");
    }
    // A plain message has no tile
    let mut h = fresh();
    ask(&mut h, PromptKind::Message(message("m", MessageBoxButtons::Ok)));
    assert!(!has_id(&h, "s-com-01-icon"));
}

/// Covers: [F-UI-20] [S-COM-01] the message keeps its line breaks (it is drawn as selectable text).
/// Ports: R5-06 dialogs#6
#[test]
fn message_box_keeps_line_breaks() {
    let mut h = fresh();
    ask(
        &mut h,
        PromptKind::Message(message("a\nb", MessageBoxButtons::Ok)),
    );
    assert_eq!(label_of(&h, "s-com-01-message"), "a\nb");
}

/// Runs one input box: select all, type `edited`, then `finish` the box; returns the answer.
fn input_round(finish: impl FnOnce(&mut Harness<'static, State>)) -> Option<PromptAnswer> {
    let mut h = fresh();
    let request = InputBoxRequest {
        initial: "start".into(),
        ..InputBoxRequest::default()
    };
    let id = ask(&mut h, PromptKind::Input(request));
    // The box starts with the initial text and its title
    assert_eq!(label_of(&h, "s-com-02"), "ShareX - Input");
    assert_eq!(value_of(&h, "s-com-02-text"), "start");
    // Replace the text: focus, select all, type
    by_id(&h, "s-com-02-text").click();
    h.key_combination_modifiers(Modifiers::COMMAND, &[Key::A]);
    h.run();
    by_id(&h, "s-com-02-text").type_text("edited");
    h.run();
    assert_eq!(value_of(&h, "s-com-02-text"), "edited");
    finish(&mut h);
    h.run();
    shell(&mut h).take_answer(id)
}

/// Covers: [F-UI-20] [S-COM-02] OK and Enter return the edited text; Cancel and Esc return nothing.
/// Ports: R5-06 dialogs#7
#[test]
fn input_box_ok_enter_cancel_escape() {
    let edited = Some(PromptAnswer::Input(Some("edited".into())));
    let none = Some(PromptAnswer::Input(None));
    // OK
    assert_eq!(input_round(|h| by_id(h, "s-com-02-ok").click()), edited);
    // Enter in the field
    assert_eq!(input_round(|h| h.key_press(Key::Enter)), edited);
    // Cancel
    assert_eq!(input_round(|h| by_id(h, "s-com-02-cancel").click()), none);
    // Esc
    assert_eq!(input_round(|h| h.key_press(Key::Escape)), none);
}

/// Covers: [F-UI-20] [S-COM-02] a custom title, message and button labels.
/// Ports: R5-06 dialogs#8
#[test]
fn input_box_custom_title_message_labels() {
    // The custom title, message and labels replace the defaults
    let mut h = fresh();
    let request = InputBoxRequest {
        title: Some("Name".into()),
        message: Some("Enter a name".into()),
        ok_label: Some("Save".into()),
        cancel_label: Some("Skip".into()),
        ..InputBoxRequest::default()
    };
    ask(&mut h, PromptKind::Input(request));
    assert_eq!(label_of(&h, "s-com-02"), "ShareX - Name");
    assert_eq!(label_of(&h, "s-com-02-message"), "Enter a name");
    assert_eq!(label_of(&h, "s-com-02-ok"), "Save");
    assert_eq!(label_of(&h, "s-com-02-cancel"), "Skip");
}

/// Covers: [F-UI-20] [S-COM-03] read-only text; Copy all passes the text and keeps the box open; Close and Esc close.
/// Ports: R5-06 dialogs#9
#[test]
fn output_box_copy_close_escape() {
    let request = OutputBoxRequest {
        title: Some("Result".into()),
        text: "line 1\nline 2".into(),
    };
    let mut h = fresh();
    let id = ask(&mut h, PromptKind::Output(request.clone()));
    // Title, read-only flag and the text
    assert_eq!(label_of(&h, "s-com-03"), "ShareX - Result");
    assert!(by_id(&h, "s-com-03-text").accesskit_node().is_read_only());
    assert_eq!(value_of(&h, "s-com-03-text"), "line 1\nline 2");
    // Copy all hands the text to the clipboard and does not close
    by_id(&h, "s-com-03-copy").click();
    h.run();
    assert_eq!(shell(&mut h).last_copied(), Some("line 1\nline 2"));
    assert_eq!(shell(&mut h).take_answer(id), None);
    // Close answers
    by_id(&h, "s-com-03-close").click();
    h.run();
    assert_eq!(shell(&mut h).take_answer(id), Some(PromptAnswer::Output));
    // Esc answers too
    let id = shell(&mut h).prompt(PromptKind::Output(request));
    h.run();
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(shell(&mut h).take_answer(id), Some(PromptAnswer::Output));
}

/// Covers: [F-UI-20] [S-COM-03] the default title is "ShareX - Output".
/// Ports: R5-06 dialogs#10
#[test]
fn output_box_default_title() {
    let mut h = fresh();
    ask(&mut h, PromptKind::Output(OutputBoxRequest::default()));
    assert_eq!(label_of(&h, "s-com-03"), "ShareX - Output");
}

/// The handled error of the `$TS` tests.
fn handled_error() -> ErrorWindowRequest {
    ErrorWindowRequest {
        message: "Upload failed".into(),
        details: "Error: boom\n at x".into(),
        ..ErrorWindowRequest::default()
    }
}

/// Covers: [F-UI-20] [S-COM-04] the buttons the request allows, in order.
/// Ports: R5-06 dialogs#11
#[test]
fn error_actions_in_order() {
    // Actions depend on the log file and the handled flag
    let base = handled_error();
    let with_log = ErrorWindowRequest {
        has_log_file: true,
        ..base.clone()
    };
    let unhandled = ErrorWindowRequest {
        unhandled: true,
        can_send_bug_report: true,
        has_log_file: true,
        ..base.clone()
    };
    assert_eq!(get_error_actions(&base), [ErrorAction::Ok]);
    assert_eq!(
        get_error_actions(&with_log),
        [ErrorAction::OpenLog, ErrorAction::Ok]
    );
    assert_eq!(
        get_error_actions(&unhandled),
        [
            ErrorAction::SendBugReport,
            ErrorAction::OpenLog,
            ErrorAction::Continue,
            ErrorAction::Quit
        ]
    );
}

/// Covers: [F-UI-20] [S-COM-04] a handled error: heading, message, details, OK; Esc is OK.
/// Ports: R5-06 dialogs#12
#[test]
fn handled_error_window() {
    let mut h = fresh();
    let id = ask(&mut h, PromptKind::Error(handled_error()));
    assert_eq!(label_of(&h, "s-com-04"), "ShareX - Error");
    assert_eq!(label_of(&h, "s-com-04-heading"), "An error occurred");
    assert_eq!(label_of(&h, "s-com-04-message"), "Upload failed");
    assert_eq!(value_of(&h, "s-com-04-details"), "Error: boom\n at x");
    // OK answers OK
    by_id(&h, "s-com-04-ok").click();
    h.run();
    assert_eq!(
        shell(&mut h).take_answer(id),
        Some(PromptAnswer::Error(ErrorAction::Ok))
    );
    // Esc answers OK too
    let id = shell(&mut h).prompt(PromptKind::Error(handled_error()));
    h.run();
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(
        shell(&mut h).take_answer(id),
        Some(PromptAnswer::Error(ErrorAction::Ok))
    );
}

/// Covers: [F-UI-20] [S-COM-04] an unhandled error offers Continue and Quit, support buttons, and ignores Esc.
/// Ports: R5-06 dialogs#13
#[test]
fn unhandled_error_window() {
    // An unhandled error offers quit and bug report
    let request = ErrorWindowRequest {
        unhandled: true,
        can_send_bug_report: true,
        has_log_file: true,
        ..handled_error()
    };
    let mut answers = Vec::new();
    // Both extra buttons are present for an unhandled error
    for button in ["s-com-04-quit", "s-com-04-send-bug-report"] {
        let mut h = fresh();
        let id = ask(&mut h, PromptKind::Error(request.clone()));
        assert_eq!(
            button_labels(&h),
            ["Send bug report", "Open log file", "Continue", "Quit"]
        );
        // Esc does nothing
        h.key_press(Key::Escape);
        h.run();
        assert_eq!(shell(&mut h).take_answer(id), None);
        by_id(&h, button).click();
        h.run();
        answers.push(shell(&mut h).take_answer(id));
    }
    assert_eq!(
        answers,
        [
            Some(PromptAnswer::Error(ErrorAction::Quit)),
            Some(PromptAnswer::Error(ErrorAction::SendBugReport))
        ]
    );
}

/// Covers: [F-UI-20] [S-COM-05] the chosen option id; the first option has focus; Esc returns nothing.
/// Ports: R5-06 dialogs#14
#[test]
fn select_box_choice_focus_escape() {
    // Options in order, the first one focused, Esc cancels
    let request = SelectBoxRequest {
        title: "Pick".into(),
        message: Some("Choose one".into()),
        options: vec![
            SelectBoxOption {
                id: "a".into(),
                label: "Alpha".into(),
            },
            SelectBoxOption {
                id: "b".into(),
                label: "Beta".into(),
            },
        ],
    };
    let mut h = fresh();
    let id = ask(&mut h, PromptKind::Select(request.clone()));
    assert_eq!(label_of(&h, "s-com-05"), "Pick");
    assert!(by_id(&h, "s-com-05-opt-0").accesskit_node().is_focused());
    h.get_by_label("Beta").click();
    h.run();
    assert_eq!(
        shell(&mut h).take_answer(id),
        Some(PromptAnswer::Select(Some("b".into())))
    );
    // Esc on a fresh box returns nothing
    let id = shell(&mut h).prompt(PromptKind::Select(request));
    h.run();
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(shell(&mut h).take_answer(id), Some(PromptAnswer::Select(None)));
}

/// Covers: [F-CU-06] [S-DEST-06] non-empty options in columns of ten equal-width buttons; the click returns the text.
/// Ports: R5-06 dialogs#15
#[test]
fn parser_select_columns_and_choice() {
    // Twelve options and one blank one
    let mut options: Vec<String> = (0..12).map(|i| format!("opt{i}")).collect();
    options.push(" ".into());
    let mut h = fresh();
    let id = ask(&mut h, PromptKind::ParserSelect(ParserSelectRequest { options }));
    // The blank option is skipped; the first button has focus
    assert_eq!(button_labels(&h).len(), 12);
    assert!(by_id(&h, "s-dest-06-0").accesskit_node().is_focused());
    // Ten rows, then a new column to the right; the row count follows the option count
    assert_eq!(get_parser_select_rows(12), 10);
    assert_eq!(get_parser_select_rows(3), 3);
    let first = by_id(&h, "s-dest-06-0").accesskit_node().raw_bounds().unwrap();
    let tenth = by_id(&h, "s-dest-06-9").accesskit_node().raw_bounds().unwrap();
    let eleventh = by_id(&h, "s-dest-06-10").accesskit_node().raw_bounds().unwrap();
    assert!(
        tenth.y0 > first.y0 && (tenth.x0 - first.x0).abs() < 1.0,
        "tenth stays in column one"
    );
    assert!(
        eleventh.x0 > first.x0 && (eleventh.y0 - first.y0).abs() < 1.0,
        "eleventh starts column two"
    );
    // All buttons are as wide as the widest
    let widths: Vec<f64> = (0..12)
        .map(|i| {
            let b = by_id(&h, &format!("s-dest-06-{i}"))
                .accesskit_node()
                .raw_bounds()
                .unwrap();
            b.x1 - b.x0
        })
        .collect();
    assert!(widths.iter().all(|w| (w - widths[0]).abs() < 1.0), "{widths:?}");
    // The click returns the option text
    by_id(&h, "s-dest-06-11").click();
    h.run();
    assert_eq!(
        shell(&mut h).take_answer(id),
        Some(PromptAnswer::ParserSelect(Some("opt11".into())))
    );
    // Esc returns nothing
    let id = shell(&mut h).prompt(PromptKind::ParserSelect(ParserSelectRequest {
        options: vec!["x".into()],
    }));
    h.run();
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(
        shell(&mut h).take_answer(id),
        Some(PromptAnswer::ParserSelect(None))
    );
}

/// Covers: [F-UI-20] a prompt intent opens the dialog window while `main` stays open; answering closes it.
#[test]
fn prompt_intent_opens_dialog_viewport() {
    let mut h = fresh();
    h.run();
    shell(&mut h).push_intent(Intent::ShowPrompt {
        kind: PromptKind::Message(message("hi", MessageBoxButtons::Ok)),
        force_on_yes: None,
    });
    h.run();
    // Main is still there, the prompt is on screen in the dialog window
    assert!(has_id(&h, "s-main-root"));
    assert!(has_id(&h, "s-com-01"));
    assert!(shell(&mut h).viewports().is_open(sx_shell::ViewportKind::Dialog));
    // OK answers and the window closes
    by_id(&h, "s-com-01-ok").click();
    h.run();
    h.run();
    assert!(!has_id(&h, "s-com-01"));
    assert!(!shell(&mut h).viewports().is_open(sx_shell::ViewportKind::Dialog));
}

/// Covers: [F-UI-20] prompts are shown one at a time, in the order they were asked.
#[test]
fn prompts_queue_in_order() {
    let mut h = fresh();
    h.run();
    shell(&mut h).prompt(PromptKind::Message(message("first", MessageBoxButtons::Ok)));
    shell(&mut h).prompt(PromptKind::Output(OutputBoxRequest::default()));
    h.run();
    // Only the first is on screen
    assert!(has_id(&h, "s-com-01"));
    assert!(!has_id(&h, "s-com-03"));
    by_id(&h, "s-com-01-ok").click();
    h.run();
    h.run();
    // Answering the first shows the second
    assert!(!has_id(&h, "s-com-01"));
    assert!(has_id(&h, "s-com-03"));
}

/// Covers: [F-UI-20] [§9.12] a destructive command that needs `force` asks first; Yes re-runs it forced, No does not.
#[test]
fn needs_force_prompts_then_runs_forced() {
    // Yes runs the command forced; No drops it
    for (button, wipes) in [("s-com-01-yes", 1), ("s-com-01-no", 0)] {
        let mut h = fresh();
        h.run();
        shell(&mut h).push_intent(Intent::Run(Request::new("test.wipe", Origin::Ui)));
        h.run();
        // Not run yet; a Yes/No box asks
        assert_eq!(
            shell(&mut h)
                .dispatcher()
                .view()
                .get::<support::Counters>()
                .unwrap()
                .wipes,
            0
        );
        assert!(has_id(&h, "s-com-01"), "confirmation is on screen");
        by_id(&h, button).click();
        h.run();
        h.run();
        assert_eq!(
            shell(&mut h)
                .dispatcher()
                .view()
                .get::<support::Counters>()
                .unwrap()
                .wipes,
            wipes,
            "{button}"
        );
    }
}
