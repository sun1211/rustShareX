//! The image effects step: which preset a capture gets (FR-22, v4/03 A-5 and M-3; `$TS` `image-pipeline-service.ts`
//! `registerImageStepExecutors`, `packages/canvaskit/test/image-pipeline.test.ts`).
//!
//! Spec (`$TS`, original `TaskHelpers.ApplyImageEffects` and `ImageEffectsIntegration`): with
//! `ShowImageEffectsWindowAfterCapture` the step first asks the user to pick the preset; the window answers an index and
//! closing it keeps the selection. Then `UseRandomImageEffect` picks `presets[min(len - 1, floor(random * len))]` (none for an
//! empty list, whatever the selection), else the selected preset when its index is valid; no preset leaves the picture as
//! captured. The presets are the task's own: a workflow's list replaces the defaults'. The index the window left selected is
//! remembered (`SelectedImageEffectPreset`).
//! Covers: [F-PIPE-15] [F-FX-03]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Rig, rig, settings, solid};
use serde_json::{Value, json};
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::ids::TaskId;
use sx_feature_tasks::{AwaitKind, TaskState};

/// Three presets, `a`, `b` and `c`, as the document stores them.
fn three() -> Vec<Value> {
    ["a", "b", "c"]
        .iter()
        .map(|name| json!({ "Name": name, "Effects": [] }))
        .collect()
}

/// A rig whose pipeline holds the three presets with `selected` chosen, the chooser and the random pick as given.
fn rig_with_presets(selected: i64, random: bool, window: bool) -> Rig {
    // The effects step is the only one planned, so the calls the hooks see are the effects'
    let mut s = settings(F::ADD_IMAGE_EFFECTS);
    s.image_effect_presets = three();
    s.selected_image_effect_preset = selected;
    s.use_random_image_effect = random;
    s.show_image_effects_window_after_capture = window;
    rig(s)
}

/// The names of the presets the effects calls got, `-` for a call with none.
fn seen(r: &Rig) -> Vec<String> {
    r.hooks
        .presets_seen
        .lock()
        .unwrap()
        .iter()
        .map(|p| {
            p.as_ref()
                .map_or("-".to_owned(), |p| p["Name"].as_str().unwrap().to_owned())
        })
        .collect()
}

/// Covers: [F-PIPE-15] the selected preset is applied; an index that names no preset applies none, the picture goes on.
#[test]
fn the_selected_preset_is_applied_and_an_index_that_names_none_applies_none() {
    // Valid indexes, the first, a middle one and the last
    for (selected, expected) in [(0, "a"), (1, "b"), (2, "c")] {
        let mut r = rig_with_presets(selected, false, false);
        r.capture(1, solid(4, 4));
        assert_eq!(seen(&r), [expected], "selected {selected}");
        assert_eq!(r.task(1).state, TaskState::Completed);
    }
    // Invalid: one past the end, a negative index
    for selected in [3, -1, i64::MAX] {
        let mut r = rig_with_presets(selected, false, false);
        r.capture(1, solid(4, 4));
        assert_eq!(seen(&r), ["-"], "selected {selected}");
        assert_eq!(r.task(1).state, TaskState::Completed, "the capture is not lost");
    }
}

/// Covers: [F-PIPE-15] `UseRandomImageEffect` picks by the random source (`floor(random * len)`, capped at the last preset),
/// ignores the selection, and gives none for an empty list.
#[test]
fn the_random_effect_is_picked_by_the_random_source_whatever_is_selected() {
    // The first, a middle and the last preset, and the boundary where the source reaches 1.0
    for (random, expected) in [(0.0, "a"), (0.34, "b"), (0.99, "c"), (1.0, "c")] {
        // The selection is invalid on purpose: random does not look at it
        let mut r = rig_with_presets(9, true, false);
        r.pipe.set_random(Box::new(move || random));
        r.capture(1, solid(4, 4));
        assert_eq!(seen(&r), [expected], "random {random}");
    }
    // No presets: nothing to pick
    let mut s = settings(F::ADD_IMAGE_EFFECTS);
    s.use_random_image_effect = true;
    let mut r = rig(s);
    r.capture(1, solid(4, 4));
    assert_eq!(seen(&r), ["-"]);
}

/// Covers: [F-PIPE-15] [F-FX-03] the chooser asks first; its answer decides the preset and is remembered; closing it, or an answer
/// that names no preset, behaves as the original: Cancel keeps the selection, a wrong index applies none.
#[test]
fn the_chooser_asks_first_and_its_answer_decides_the_preset() {
    // 1. The task waits for the window, with the preset names and the selection in its dialog
    let mut r = rig_with_presets(1, false, true);
    r.capture(1, solid(4, 4));
    assert_eq!(r.task(1).state, TaskState::AwaitingUser(AwaitKind::EffectsChoice));
    assert!(seen(&r).is_empty(), "nothing is applied before the answer");
    let dialog = r.task(1).payload["dialog"].clone();
    assert_eq!(dialog, json!({ "presets": ["a", "b", "c"], "selected": 1 }));
    // 2. The answer picks another preset: it is applied and remembered
    r.answer(1, json!({ "choice": "effects:2" }));
    assert_eq!(seen(&r), ["c"]);
    assert_eq!(*r.hooks.selected_seen.lock().unwrap(), [2]);
    assert_eq!(r.task(1).state, TaskState::Completed);
    // 3. An answer that is no index keeps the selection (closing the window does the same)
    r.capture(2, solid(4, 4));
    r.answer(2, json!({ "choice": "effects:x" }));
    assert_eq!(seen(&r), ["c", "b"]);
    // 4. An index past the end applies none
    r.capture(3, solid(4, 4));
    r.answer(3, json!({ "choice": "effects:9" }));
    assert_eq!(seen(&r), ["c", "b", "-"]);
}

/// Covers: [F-PIPE-15] with the chooser and the random pick both on, the answer is remembered and the random pick applies.
#[test]
fn with_the_chooser_and_the_random_pick_on_the_random_pick_applies() {
    let mut r = rig_with_presets(0, true, true);
    r.pipe.set_random(Box::new(|| 0.99));
    r.capture(1, solid(4, 4));
    r.answer(1, json!({ "choice": "effects:1" }));
    // `$TS`: the dialog's choice is passed on, then the random pick replaces it
    assert_eq!(seen(&r), ["c"]);
    assert_eq!(*r.hooks.selected_seen.lock().unwrap(), [1]);
}

/// Covers: [F-PIPE-15] [A-5] a task whose run brought its own presets applies those; another task keeps the global list.
#[test]
fn a_tasks_own_presets_replace_the_global_list_for_that_task_only() {
    let mut r = rig_with_presets(1, false, false);
    // Task 1: a workflow with its own one-preset list; task 2: none
    r.pipe.put_task_settings(
        TaskId(1),
        &json!({ "ImageSettings": { "ImageEffectPresets": [{ "Name": "own", "Effects": [] }], "SelectedImageEffectPreset": 0 } }),
    );
    r.capture(1, solid(4, 4));
    r.capture(2, solid(4, 4));
    assert_eq!(seen(&r), ["own", "b"]);
}
