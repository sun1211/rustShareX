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
use support::{State, by_id, harness, has_id, shell};
use sx_kernel::scheduler::FakeClock;
use sx_shell::prompts::{
    EmailValues, ErrorWindowRequest, InputBoxRequest, MessageBoxButtons, MessageBoxIcon, MessageBoxRequest,
    OutputBoxRequest, ParserSelectRequest, PromptAnswer, PromptKind, ServerTrustRequest, TrustKind,
    YoutubeValues,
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
    /// The window's size when the upload feature names one (the email and YouTube windows), `None` for the shell's own table.
    size: Option<(u32, u32)>,
    root: &'static str,
    tile: Option<&'static str>,
    footer: &'static [&'static str],
}

/// The dialogs of the old pictures with a head tile or a footer: the server identity window (`s-new-10`: *Cancel upload* *Trust and continue*), the Send email window (`s-dest-03`: *Cancel* *Send*), the YouTube options
/// (`s-dest-04`: *Cancel* *OK*), the message box (`s-com-01`: question tile, *Yes* *No* *Cancel*),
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
                size: None,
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
                size: None,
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
                size: None,
                root: "s-com-03",
                tile: None,
                footer: &["s-com-03-copy", "s-com-03-close"],
            },
        ),
        (
            PromptKind::Error(unhandled_error()),
            Anatomy {
                size: None,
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
        (
            email(),
            Anatomy {
                size: Some((620, 480)),
                root: "s-dest-03",
                tile: Some("s-dest-03-icon"),
                footer: &["s-dest-03-cancel", "s-dest-03-send"],
            },
        ),
        (
            youtube("Unlisted"),
            Anatomy {
                size: Some((600, 460)),
                root: "s-dest-04",
                tile: Some("s-dest-04-icon"),
                footer: &["s-dest-04-cancel", "s-dest-04-ok"],
            },
        ),
        (
            trust(Some("SHA256:previously-saved-key")),
            Anatomy {
                size: Some((620, 440)),
                root: "s-new-10",
                tile: Some("s-new-10-icon"),
                footer: &["s-new-10-cancel", "s-new-10-continue"],
            },
        ),
    ]
}

/// The server identity window of the old picture `s-new-10`: an SSH host key that changed (`pinned` is the key trusted before).
fn trust(pinned: Option<&str>) -> PromptKind {
    PromptKind::ServerTrust(ServerTrustRequest {
        kind: TrustKind::SshHostKey,
        host: "127.0.0.1".to_owned(),
        port: Some(22),
        fingerprint: "SHA256:current-key".to_owned(),
        pinned: pinned.map(str::to_owned),
        subject: None,
        issuer: None,
        valid_from: None,
        valid_to: None,
    })
}

/// The Send email window of the old picture `s-dest-03`: no address yet, subject "Shot", one line of message.
fn email() -> PromptKind {
    PromptKind::Email(EmailValues {
        to: String::new(),
        subject: "Shot".to_owned(),
        body: "Screenshot is attached.".to_owned(),
    })
}

/// The YouTube options window of the old picture `s-dest-04`: title "clip", no description, the visibility given.
fn youtube(visibility: &str) -> PromptKind {
    PromptKind::Youtube(YoutubeValues {
        title: "clip".to_owned(),
        description: String::new(),
        visibility: visibility.to_owned(),
    })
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
        let h = open_sized(kind, anatomy.size);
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

/// The top of the label `text` of a field, from the window's top (labels are painted text nodes of role Label).
fn label_top(h: &Harness<'static, State>, root: Rect, text: &str) -> f64 {
    let node = h
        .get_all_by_role_and_label(egui::accesskit::Role::Label, text)
        .next()
        .expect("the window has the label");
    node.accesskit_node().bounding_box().unwrap().y0 - root[1]
}

/// Covers: [UI-S-01-06] The Send email window's body (old picture `s-dest-03`, 620 x 480): each field has its label above, the labels' tops at
/// 80, 152 and 224 px from the window's top (68 head + 12 padding, then 18 label + 6 + 34 field + 14 gap), the one-line fields 34 px high,
/// the message area 126 px high (6 lines of 18 px and 18 px of frame) and as wide as the body (the window less 40 px).
#[test]
fn the_email_window_stacks_labelled_fields_as_the_old_app_does() {
    // The embedded window has a title bar of its own, so its content is shorter than the 480 asked for; with the body's classic bar (an
    // overflowing body scrolls) 40 px more keep the content whole, as in the real window (picture `s-dest-03`: no bar)
    let h = open_sized(email(), Some((620, 520)));
    let root = bounds(&h, "s-dest-03");
    // Each label's top, from the window's top
    for (text, top) in [("To email", 80.0), ("Subject", 152.0), ("Message", 224.0)] {
        let got = label_top(&h, root, text);
        assert!(
            (got - top).abs() < 1.5,
            "the label {text:?} is {got} px from the top, not {top}"
        );
    }
    // The edit of a one-line field is inside a 34 px frame (1 px border): 104 px from the top for the first, 176 px for the second
    let (to, subject) = (bounds(&h, "s-dest-03-to"), bounds(&h, "s-dest-03-subject"));
    assert!(
        (to[1] - 1.0 - root[1] - 104.0).abs() < 1.5,
        "the first field is {} px from the top",
        to[1] - 1.0 - root[1]
    );
    assert!(
        (subject[1] - 1.0 - root[1] - 176.0).abs() < 1.5,
        "the second field is {} px from the top",
        subject[1] - 1.0 - root[1]
    );
    // The area's edit sits inside 10 px of padding at the sides, 8 px above and below, and a 1 px border: the frame is 126 px high
    let body = bounds(&h, "s-dest-03-body");
    let frame = (body[1] - 9.0 - root[1], body[3] + 9.0 - root[1]);
    assert!(
        (frame.0 - 248.0).abs() < 1.5 && (frame.1 - frame.0 - 126.0).abs() < 1.5,
        "the area is {frame:?} from the top"
    );
    // The area is as wide as the body: the window less 20 px at each side (the embedded test window is 14 px narrower than the real 620)
    let width = body[2] - body[0] + 22.0;
    assert!(
        (width - (root[2] - root[0] - 40.0)).abs() < 1.5,
        "the area is {width} wide in a window {} wide",
        root[2] - root[0]
    );
}

/// Covers: [UI-S-01-07] The YouTube options window's body (old picture `s-dest-04`, 600 x 460): labels' tops at 80, 152 and 298 px, the
/// description area 108 px high (5 lines), the Visibility select 170 px wide; the select shows the value it was given ("Unlisted") and,
/// for a value the list does not know, the first option as the old `<select>` does, leaving the value unchanged.
#[test]
fn the_youtube_window_stacks_labelled_fields_and_shows_the_visibility() {
    let h = open_sized(youtube("Unlisted"), Some((600, 460)));
    let root = bounds(&h, "s-dest-04");
    // Each label's top, from the window's top
    for (text, top) in [("Title", 80.0), ("Description", 152.0), ("Visibility", 298.0)] {
        let got = label_top(&h, root, text);
        assert!(
            (got - top).abs() < 1.5,
            "the label {text:?} is {got} px from the top, not {top}"
        );
    }
    let description = bounds(&h, "s-dest-04-description");
    assert!(
        ((description[3] - description[1]) + 18.0 - 108.0).abs() < 1.5,
        "the area is {} high",
        description[3] - description[1] + 18.0
    );
    let select = bounds(&h, "s-dest-04-visibility");
    assert!(
        (select[2] - select[0] - 170.0).abs() < 1.5,
        "the select is {} wide",
        select[2] - select[0]
    );
    // The value shows in the select
    assert_eq!(
        by_id(&h, "s-dest-04-visibility")
            .accesskit_node()
            .value()
            .unwrap_or_default(),
        "Unlisted"
    );
    // A value the list does not know: the first option shows (old `<select>`)
    let h = open_sized(youtube("public"), Some((600, 460)));
    assert_eq!(
        by_id(&h, "s-dest-04-visibility")
            .accesskit_node()
            .value()
            .unwrap_or_default(),
        "Public"
    );
}

/// Opens the YouTube window with `visibility`, presses *OK* and returns what it answered.
fn answer_youtube(visibility: &str) -> Option<PromptAnswer> {
    let mut h = harness(&FakeClock::new());
    h.set_size(egui::vec2(1100.0, 900.0));
    // The first frame builds the shell, so run once before queueing
    h.run();
    let id = shell(&mut h).prompt_sized(youtube(visibility), (600, 460));
    h.run();
    h.run_steps(12);
    by_id(&h, "s-dest-04-ok").click();
    h.run();
    shell(&mut h).take_answer(id)
}

/// Covers: [UI-S-01-03] The Visibility select shows the first option when it opens with a value the list does not know, and *OK* returns that
/// option (the old `<select>` shows its first option; the value it was given is returned when it is one of the three).
#[test]
fn the_youtube_ok_returns_the_visibility_the_select_shows() {
    let answer = |visibility: &str| {
        let answer = answer_youtube(visibility);
        // The answer carries the values the window had; anything but a YouTube answer is none
        if let Some(PromptAnswer::Youtube(Some(v))) = answer {
            // What the window answered
            return Some(v.visibility);
        }
        None
    };
    // A known value comes back as it was
    assert_eq!(answer("Private").as_deref(), Some("Private"));
    // An unknown one (empty, or the wrong case) comes back as the first option, which is what the select shows
    assert_eq!(answer("").as_deref(), Some("Public"));
    assert_eq!(answer("unlisted").as_deref(), Some("Public"));
}

/// Covers: [UI-S-01-08] The server identity window's body (old picture `s-new-10`, 620 x 440): the risk text is 13 px on 18 px lines from 80 px
/// down; the facts follow in a grid whose label column is 180 px and 14 px from the values (values at x = 214), the first row at 161 px
/// (the `dl`'s 13 px margin under the 14 px gap) and the rows 25.7 px apart (a 13 px label and a 12 px mono value share a baseline, so a
/// row is 19.7 px high plus the 6 px gap).
#[test]
fn the_trust_window_lists_the_facts_in_the_old_grid() {
    let h = open_sized(trust(Some("SHA256:previously-saved-key")), Some((620, 440)));
    let root = bounds(&h, "s-new-10");
    // The first label of each row, from the window's top
    let tops: Vec<f64> = ["Host", "Port", "Fingerprint (SHA-256)", "Previously trusted"]
        .iter()
        .map(|label| label_top(&h, root, label))
        .collect();
    assert!(
        (tops[0] - 161.0).abs() < 2.0,
        "the first row is {} px from the top, not 161",
        tops[0]
    );
    // The rows' pitch
    for pair in tops.windows(2) {
        assert!(
            (pair[1] - pair[0] - 25.7).abs() < 1.5,
            "the rows are {} px apart, not 25.7",
            pair[1] - pair[0]
        );
    }
    // The values start 194 px from the label's left edge: a 180 px column and a 14 px gap
    let (host_label, host) = (bounds(&h, "s-new-10-title"), bounds(&h, "s-new-10-host"));
    assert!(
        (host[0] - root[0] - 214.0).abs() < 1.5,
        "the values start {} px from the left",
        host[0] - root[0]
    );
    // The title sits beside the tile
    assert!(host_label[1] < host[1], "the title is above the facts");
}

/// Covers: [UI-S-01-05] "Previously trusted" is a row only when a pinned key is passed (a first connection has nothing to compare with).
#[test]
fn the_trust_window_shows_previously_trusted_only_with_a_pinned_key() {
    // A pinned key: the row and its value
    let h = open_sized(trust(Some("SHA256:previously-saved-key")), Some((620, 440)));
    assert!(has_id(&h, "s-new-10-pinned"), "a pinned key has its row");
    // A first connection: no row, and the host row is still there
    let h = open_sized(trust(None), Some((620, 440)));
    assert!(
        !has_id(&h, "s-new-10-pinned"),
        "a first connection has no pinned row"
    );
    assert!(has_id(&h, "s-new-10-host"), "the host row stays");
}
