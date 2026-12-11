//! The `%i` file-name counter of the capture save path (open bug BUG-01: the first name was `2`, not `1`).
//!
//! Spec, from the original and `$TS` (never from the Rust code):
//! - original `TaskHelpers.GetFileName` hands `NameParser` the stored `NameParserAutoIncrementNumber` (default 0),
//!   and `NameParser.Parse` runs `AutoIncrementNumber++` ONCE per parse, before it substitutes `%i`, then
//!   `GetFileName` stores the parser's number back. So a fresh counter names the first capture `1`, the next `2`.
//! - `$TS packages/core/test/formats/name-pattern.test.ts`: `"%i_%i"` at counter 4 gives `"5_5"` and counter 5 (one
//!   increment per parse); `"%i{4}"` at counter 7 gives `"0007"`.
//! - `$TS packages/core/src/services/image-task-service.ts`: a typed file name does not run the parser, so the stored
//!   counter stays where it was.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Rig, rig, settings, solid};
use serde_json::{Value, json};
use sx_contracts::flags::AfterCaptureTasks as F;

/// Settings that save into `/shots` under `pattern`, with a fresh counter.
fn saving(pattern: &str) -> sx_feature_tasks::pipeline::PipelineSettings {
    let mut s = settings(F::SAVE_IMAGE_TO_FILE);
    s.name_pattern = pattern.to_owned();
    s
}

/// A rig that stops every capture at the after-capture window, with the pattern `shot_%i`.
fn rig_with_window() -> Rig {
    let mut s = settings(F::SHOW_AFTER_CAPTURE_WINDOW | F::SAVE_IMAGE_TO_FILE);
    s.name_pattern = "shot_%i".to_owned();
    rig(s)
}

/// The file name the after-capture window of `task` shows.
fn shown_name(r: &Rig, task: u64) -> String {
    r.task(task).payload["dialog"]["fileName"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Presses Continue in the window of `task` with `file_name`.
fn continue_with(r: &mut Rig, task: u64, file_name: &str) {
    // The window answers with its three fields and no destination.
    let choice: Value = json!({
        "fileName": file_name,
        "afterCapture": "SaveImageToFile",
        "afterUpload": "None",
        "destination": null,
    });
    r.answer(task, json!({ "choice": choice.to_string() }));
}

/// Covers: [F-PIPE-31] [F-PIPE-03] a fresh counter names the first capture 1 and the next one 2
#[test]
fn consecutive_captures_are_numbered_from_1() {
    let mut r = rig(saving("shot_%i"));
    // 1. The first capture with a fresh counter
    r.capture(1, solid(4, 4));
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/shot_1.png"));
    // 2. The second capture takes the next number
    r.capture(2, solid(4, 4));
    assert_eq!(r.task(2).file_path.as_deref(), Some("/shots/shot_2.png"));
    // 3. Exactly those two files exist, no gap and no number skipped
    assert!(r.exists("/shots/shot_1.png"));
    assert!(r.exists("/shots/shot_2.png"));
    assert!(!r.exists("/shots/shot_3.png"));
}

/// Covers: [F-PIPE-31] the stored counter is the number the last file used, and looking at a name does not use it up
#[test]
fn the_stored_counter_is_the_last_number_used() {
    let mut r = rig_with_window();
    // 1. Fresh counter: the first window shows 1, and showing it twice does not move the counter
    r.capture(1, solid(4, 4));
    assert_eq!(shown_name(&r, 1), "shot_1.png");
    assert_eq!(shown_name(&r, 1), "shot_1.png");
    // 2. Continue with the shown name: the file takes the number the window showed
    continue_with(&mut r, 1, "shot_1.png");
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/shot_1.png"));
    // 3. One file used one number: the stored counter is 1, so the next window shows 2
    r.capture(2, solid(4, 4));
    assert_eq!(shown_name(&r, 2), "shot_2.png");
    continue_with(&mut r, 2, "shot_2.png");
    assert_eq!(r.task(2).file_path.as_deref(), Some("/shots/shot_2.png"));
    // 4. Two files used two numbers: the stored counter is 2, so the third window shows 3
    r.capture(3, solid(4, 4));
    assert_eq!(shown_name(&r, 3), "shot_3.png");
}

/// Covers: [F-PIPE-31] a typed file name skips the parser, so the stored counter stays and the pattern still starts at 1
#[test]
fn a_typed_name_leaves_the_counter_alone() {
    let mut r = rig_with_window();
    // 1. The first capture is saved under a typed name
    r.capture(1, solid(4, 4));
    continue_with(&mut r, 1, "renamed.png");
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/renamed.png"));
    // 2. The counter did not move: the next window still shows number 1
    r.capture(2, solid(4, 4));
    assert_eq!(shown_name(&r, 2), "shot_1.png");
}

/// Covers: [F-PIPE-31] one parse moves the counter once, however many `%i` the pattern holds
#[test]
fn two_tokens_in_one_pattern_share_one_number() {
    let mut r = rig(saving("a%i_b%i"));
    // 1. Both tokens of the first capture show 1
    r.capture(1, solid(4, 4));
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/a1_b1.png"));
    // 2. The counter moved once: both tokens of the second capture show 2
    r.capture(2, solid(4, 4));
    assert_eq!(r.task(2).file_path.as_deref(), Some("/shots/a2_b2.png"));
}

/// Covers: [F-PIPE-31] `%i{4}` pads the number with zeros to four digits, starting from 0001
#[test]
fn a_padded_token_starts_at_0001() {
    let mut r = rig(saving("shot_%i{4}"));
    // 1. The first capture
    r.capture(1, solid(4, 4));
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/shot_0001.png"));
    // 2. The second capture
    r.capture(2, solid(4, 4));
    assert_eq!(r.task(2).file_path.as_deref(), Some("/shots/shot_0002.png"));
}
