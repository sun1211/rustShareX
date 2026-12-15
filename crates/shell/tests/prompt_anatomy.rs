//! UI-S-01: every dialog window of the shell has the anatomy of the old app's dialogs (`$TS packages/ui-dom/src/primitives/dialog.tsx`,
//! `sharex-design.html:455-458`): a head whose 44 px tile is 20 px from the left edge and 18 px from the top, and a footer band whose
//! buttons are 34 px high, 12 px above the bottom edge, 8 px apart, in the old left-to-right order, the last one 20 px from the right
//! edge. The expectations are the old app's; the windows are drawn by the real shell in a kittest harness.
//!
//! Covers: [UI-S-01-01]

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use support::{State, by_id, harness, shell};
use sx_kernel::scheduler::FakeClock;
use sx_shell::prompts::{
    ErrorWindowRequest, InputBoxRequest, MessageBoxButtons, MessageBoxIcon, MessageBoxRequest,
    OutputBoxRequest, ParserSelectRequest, PromptKind,
};

/// A rectangle as `[x0, y0, x1, y1]`.
type Rect = [f64; 4];

/// The rectangle of the node `id`.
fn bounds(h: &Harness<'static, State>, id: &str) -> Rect {
    let b = by_id(h, id).accesskit_node().bounding_box().unwrap();
    [b.x0, b.y0, b.x1, b.y1]
}

/// Queues `kind` at the shell's default size, runs the frames that open the dialog window.
fn open(kind: PromptKind) -> Harness<'static, State> {
    open_sized(kind, None)
}

/// Queues `kind` (at `size` when one is named, as an uploader's question is), runs the frames that open the dialog window.
fn open_sized(kind: PromptKind, size: Option<(u32, u32)>) -> Harness<'static, State> {
    let mut h = harness(&FakeClock::new());
    // A screen that holds the biggest window (the output box, 900 x 650) with room around it
    h.set_size(egui::vec2(1100.0, 900.0));
    // The first frame builds the shell, so run once before queueing
    h.run();
    // A named size is the upload feature's; without one the shell's table decides
    match size {
        Some(size) => shell(&mut h).prompt_sized(kind, size),
        None => shell(&mut h).prompt(kind),
    };
    h.run();
    h.run_steps(12);
    h
}

/// What a dialog has: the window's root id, the id of the head's tile (`None` without one), and the footer's buttons from left to right.
struct Anatomy {
    root: &'static str,
    tile: Option<&'static str>,
    footer: &'static [&'static str],
}

/// The dialogs of the old pictures with a head tile or a footer: the message box (`s-com-01`: question tile, *Yes* *No* *Cancel*),
/// the input box (`s-com-02`: no head, *Cancel* *OK*), the output box (`s-com-03`: no head, *Copy all* *Close*) and the error window
/// (`s-com-04`: tile, *Send bug report* *Open log file* *Continue* *Quit*).
fn cases() -> Vec<(PromptKind, Anatomy)> {
    vec![
        (
            PromptKind::Message(MessageBoxRequest {
                message: "Do you want to add this custom uploader?".to_owned(),
                buttons: MessageBoxButtons::YesNoCancel,
                icon: MessageBoxIcon::Question,
                ..MessageBoxRequest::default()
            }),
            Anatomy {
                root: "s-com-01",
                tile: Some("s-com-01-icon"),
                footer: &["s-com-01-yes", "s-com-01-no", "s-com-01-cancel"],
            },
        ),
        (
            PromptKind::Input(InputBoxRequest {
                message: Some("Your name".to_owned()),
                initial: "Bob".to_owned(),
                ..InputBoxRequest::default()
            }),
            Anatomy {
                root: "s-com-02",
                tile: None,
                footer: &["s-com-02-cancel", "s-com-02-ok"],
            },
        ),
        (
            PromptKind::Output(OutputBoxRequest {
                text: "https://example.com/abc000.png\nshown".to_owned(),
                ..OutputBoxRequest::default()
            }),
            Anatomy {
                root: "s-com-03",
                tile: None,
                footer: &["s-com-03-copy", "s-com-03-close"],
            },
        ),
        (
            PromptKind::Error(unhandled_error()),
            Anatomy {
                root: "s-com-04",
                tile: Some("s-com-04-icon"),
                footer: &[
                    "s-com-04-send-bug-report",
                    "s-com-04-open-log",
                    "s-com-04-continue",
                    "s-com-04-quit",
                ],
            },
        ),
    ]
}

/// The error window of the old picture `s-com-04`: an unhandled exception with a log file and a bug report path.
fn unhandled_error() -> ErrorWindowRequest {
    ErrorWindowRequest {
        message: "Something went wrong.".to_owned(),
        details: "Error: boom\n    at run (main.js:00:0)\n    at start (main.js:0:0)".to_owned(),
        unhandled: true,
        can_send_bug_report: true,
        has_log_file: true,
    }
}

/// Covers: [UI-S-01-01] The message, input, output boxes and the error window: the tile (when there is one) is 44 x 44 at (20, 18) from the window's
/// top-left corner; the footer's buttons are in the old order, 34 px high ending 12 px above the bottom edge, 8 px apart, the right-most
/// ending 20 px from the right edge.
#[test]
fn the_dialogs_have_the_head_and_footer_of_the_old_app() {
    // One window per case, each in its own harness so the previous one cannot answer for it
    for (kind, anatomy) in cases() {
        let h = open(kind);
        let root = bounds(&h, anatomy.root);
        // The tile of the head
        if let Some(id) = anatomy.tile {
            let tile = bounds(&h, id);
            let at = (tile[0] - root[0], tile[1] - root[1]);
            assert!(
                (at.0 - 20.0).abs() < 1.0 && (at.1 - 18.0).abs() < 1.0,
                "{}: the tile is at {at:?}, not (20, 18)",
                anatomy.root
            );
            assert!(
                (tile[2] - tile[0] - 44.0).abs() < 1.0 && (tile[3] - tile[1] - 44.0).abs() < 1.0,
                "{}: the tile is {:?}, not 44 x 44",
                anatomy.root,
                (tile[2] - tile[0], tile[3] - tile[1])
            );
        }
        // The footer's buttons, left to right, in the old order
        let buttons: Vec<Rect> = anatomy.footer.iter().map(|id| bounds(&h, id)).collect();
        // Each neighbouring pair: in order and 8 px apart
        for pair in buttons.windows(2) {
            assert!(
                pair[0][2] <= pair[1][0],
                "{}: the buttons are not in order",
                anatomy.root
            );
            assert!(
                (pair[1][0] - pair[0][2] - 8.0).abs() < 1.0,
                "{}: the gap is {}",
                anatomy.root,
                pair[1][0] - pair[0][2]
            );
        }
        let last = buttons.last().expect("a footer has a button");
        assert!(
            (root[2] - last[2] - 20.0).abs() < 1.0,
            "{}: the right-most button ends {} px from the right edge",
            anatomy.root,
            root[2] - last[2]
        );
        assert!(
            (root[3] - last[3] - 12.0).abs() < 1.0 && (last[3] - last[1] - 34.0).abs() < 1.0,
            "{}: the footer button is {:?} high and {} px above the bottom edge",
            anatomy.root,
            last[3] - last[1],
            root[3] - last[3]
        );
    }
}

/// Covers: [UI-S-01-02] The output box's text area has the 16 px margin of `.sx-output-text` inside the dialog body: its frame is 36 px
/// from the left and right edges, 28 px from the top (`.dlg-body` padding 12 + margin 16), and 32 px above the footer's top line
/// (`.dlg-body` padding 16 + margin 16). Old picture `s-com-03`: frame x 36..864, last border row 558, footer line row 591, buttons from
/// row 604.
#[test]
fn the_output_text_is_inset_16_px_inside_the_body() {
    let h = open(PromptKind::Output(OutputBoxRequest {
        text: "https://example.com/abc000.png\nshown".to_owned(),
        ..OutputBoxRequest::default()
    }));
    let root = bounds(&h, "s-com-03");
    // The node is the edit inside the frame of `.mono-box`: 12 px padding and 1 px border on the sides, 10 px padding and 1 px border above
    // and below
    let text = bounds(&h, "s-com-03-text");
    let (left, right) = (text[0] - 13.0 - root[0], root[2] - (text[2] + 13.0));
    let (top, bottom) = (text[1] - 11.0 - root[1], text[3] + 11.0);
    assert!(
        (left - 36.0).abs() < 1.0,
        "the frame is {left} px from the left edge, not 36"
    );
    assert!(
        (right - 36.0).abs() < 1.0,
        "the frame is {right} px from the right edge, not 36"
    );
    assert!(
        (top - 28.0).abs() < 1.0,
        "the frame is {top} px from the top, not 28"
    );
    // The footer's top line is 12 px of padding and a 1 px border above the buttons
    let line = bounds(&h, "s-com-03-close")[1] - 13.0;
    assert!(
        (line - bottom - 32.0).abs() < 1.0,
        "the frame is {} px above the footer line, not 32",
        line - bottom
    );
}

/// Covers: [UI-S-01-04] The error window's body (old picture `s-com-04`, `error-window.tsx`): the head holds the heading and the hint
/// under the red tile; the bold message is the first line of the body (12 px under the head, 16 px icon, 8 px gap); the details' mono
/// box is 20 px from both sides, 14 px under the message and 16 px above the footer line; *Quit* is the red solid button.
#[test]
fn the_error_window_has_the_head_message_row_and_details_box_of_the_old_app() {
    let h = open(PromptKind::Error(unhandled_error()));
    let root = bounds(&h, "s-com-04");
    // The head: heading and hint, both inside the window right of the tile (20 + 44 + 14 = 78 px)
    let heading = bounds(&h, "s-com-04-heading");
    assert!(
        (heading[0] - root[0] - 78.0).abs() < 1.0,
        "the heading starts {} px from the left",
        heading[0] - root[0]
    );
    assert_eq!(
        by_id(&h, "s-com-04-heading")
            .accesskit_node()
            .label()
            .unwrap_or_default(),
        "An error occurred"
    );
    h.get_by_label("Review the details below or use the available support options.");
    // The message row: its text starts 16 + 8 px after the 20 px padding, 80 px under the window's top (68 head + 12 padding)
    let message = bounds(&h, "s-com-04-message");
    assert!(
        (message[0] - root[0] - 44.0).abs() < 1.0,
        "the message starts {} px from the left",
        message[0] - root[0]
    );
    assert!(
        (message[1] - root[1] - 80.0).abs() < 2.0,
        "the message is {} px from the top",
        message[1] - root[1]
    );
    // The details' box: the node is the edit inside the box (13 px at the sides, 11 above and below)
    let details = bounds(&h, "s-com-04-details");
    let (left, right) = (details[0] - 13.0 - root[0], root[2] - (details[2] + 13.0));
    assert!(
        (left - 20.0).abs() < 1.0 && (right - 20.0).abs() < 1.0,
        "the box is {left} px / {right} px from the sides"
    );
    let top = details[1] - 11.0 - root[1];
    assert!(
        (top - 112.0).abs() < 2.0,
        "the box is {top} px from the top, not 112"
    );
    let line = bounds(&h, "s-com-04-quit")[1] - 13.0;
    assert!(
        (line - (details[3] + 11.0) - 16.0).abs() < 1.0,
        "the box is {} px above the footer line",
        line - (details[3] + 11.0)
    );
}

/// The options of a parser select, `n` of them.
fn parser_select(n: usize) -> PromptKind {
    PromptKind::ParserSelect(ParserSelectRequest {
        options: (0..n).map(|i| format!("option {i}")).collect(),
    })
}

/// Covers: [UI-S-01-05] The parser select (`s-dest-06`, `parser-select.tsx`, old picture 300 x 238): the head holds the list tile and "Select",
/// the options are buttons as wide as their column (260 px of the 300), 34 px high, the first 80 px under the top (68 head + 12 padding) and,
/// as in the old grid, one row apart (the rows share the free height of the body); a second column of ten starts 6 px after the first and is
/// as wide.
#[test]
fn the_parser_select_has_the_head_and_the_columns_of_the_old_app() {
    // Three options in a 300 x 280 window (the embedded test window has a title bar of its own, so its content is shorter than that)
    let h = open_sized(parser_select(3), Some((300, 280)));
    let root = bounds(&h, "s-dest-06");
    let tile = bounds(&h, "s-dest-06-icon");
    assert!(
        (tile[0] - root[0] - 20.0).abs() < 1.0 && (tile[1] - root[1] - 18.0).abs() < 1.0,
        "the tile is at {tile:?} in {root:?}"
    );
    h.get_by_label("Select");
    // Each option fills the body's width
    let buttons: Vec<Rect> = (0..3).map(|n| bounds(&h, &format!("s-dest-06-{n}"))).collect();
    // Each option is 20 px from both sides and 34 px high
    for (n, b) in buttons.iter().enumerate() {
        assert!(
            (b[0] - root[0] - 20.0).abs() < 1.0 && (root[2] - b[2] - 20.0).abs() < 1.0,
            "option {n} is {b:?} in {root:?}"
        );
        assert!(
            (b[3] - b[1] - 34.0).abs() < 1.0,
            "option {n} is {} high",
            b[3] - b[1]
        );
    }
    assert!(
        (buttons[0][1] - root[1] - 80.0).abs() < 1.0,
        "the first option is {} px from the top",
        buttons[0][1] - root[1]
    );
    // The grid's `auto` rows share the free height of the body: (window - 68 head - 28 padding - 2 * 6 gaps) / 3 a row, then the 6 px gap
    // (the real window, 238 high: 43.3 + 6 = 49.3 from one top to the next, tops at 80, 129, 179 in the old picture)
    let pitch = (root[3] - root[1] - 68.0 - 28.0 - 12.0) / 3.0 + 6.0;
    // Each neighbouring pair of options is one pitch apart
    for pair in buttons.windows(2) {
        assert!(
            (pair[1][1] - pair[0][1] - pitch).abs() < 1.0,
            "the options are {} px apart (top to top), not {pitch}",
            pair[1][1] - pair[0][1]
        );
    }
    // Twelve options: two columns, the second starts after the first and is as wide, from the top
    let h = open_sized(parser_select(12), Some((560, 460)));
    let (first, eleventh) = (bounds(&h, "s-dest-06-0"), bounds(&h, "s-dest-06-10"));
    assert!(
        (eleventh[0] - first[2] - 6.0).abs() < 1.0,
        "the columns are {} px apart",
        eleventh[0] - first[2]
    );
    assert!(
        ((eleventh[2] - eleventh[0]) - (first[2] - first[0])).abs() < 1.0,
        "the columns differ in width"
    );
    assert!(
        (eleventh[1] - first[1]).abs() < 1.0,
        "the second column starts {} px lower",
        eleventh[1] - first[1]
    );
}
