//! The pipeline dialogs (S-SHELL-12, S-PIPE-01/02/04/05/06, image effects choice), ported from `$TS
//! packages/ui-dom/test/pipeline-dialogs.test.tsx`. Every test names the `$TS` case it ports.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_feature_tasks::TASKS_EN;
use sx_feature_tasks::ui::Answer;
use sx_feature_tasks::ui::logic::{
    COPY_ONLY, Destination, QuickPreset, can_use_new_name, destination_label, is_separator_preset,
    quick_task_label, window_after_capture_flags,
};
use sx_feature_tasks::ui::model::{
    AfterCaptureAnswer, AfterCaptureView, BeforeUploadView, EffectsView, FileExistsChoice, FileExistsView,
    PreviewImage, UploadConfirmKind, UploadConfirmView,
};
use sx_feature_tasks::ui::render::{
    Draw, show_after_capture, show_before_upload, show_effects_choice, show_file_exists, show_preview,
    show_quick_task, show_upload_confirm,
};
use sx_feature_tasks::ui::state::{
    AfterCaptureState, BeforeUploadState, ConfirmState, EffectsState, FileExistsState,
};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// What a test draws.
enum Scene {
    Quick(Vec<QuickPreset>),
    After(AfterCaptureView, AfterCaptureState),
    Exists(FileExistsView, FileExistsState),
    Effects(EffectsView, EffectsState),
    Preview(Option<PreviewImage>),
    Before(BeforeUploadView, BeforeUploadState),
    Confirm(UploadConfirmView, ConfirmState),
}

/// The scene, the translator and every answer the dialog gave.
struct Rig {
    scene: Scene,
    i18n: I18n,
    theme: Theme,
    answers: Vec<Answer>,
}

fn rig(scene: Scene) -> Rig {
    let mut i18n = I18n::new();
    // Each case is checked in turn
    for (feature, ftl) in [
        ("kernel", KERNEL_EN),
        ("shell", sx_shell::SHELL_EN),
        ("tasks", TASKS_EN),
    ] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    Rig {
        scene,
        i18n,
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        answers: Vec::new(),
    }
}

fn harness(rig: Rig) -> Harness<'static, Rig> {
    // Steps: set up, act, then check the result as the ported case does
    let mut h = Harness::builder()
        .with_size(egui::vec2(1040.0, 680.0))
        .with_step_dt(0.01)
        .build_ui_state(
            |ui, rig: &mut Rig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let draw = Draw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                };
                // Each case is checked in turn
                let answer = match &mut rig.scene {
                    Scene::Quick(p) => show_quick_task(ui, &draw, p),
                    Scene::After(v, s) => show_after_capture(ui, &draw, v, s),
                    Scene::Exists(v, s) => show_file_exists(ui, &draw, v, s),
                    Scene::Effects(v, s) => show_effects_choice(ui, &draw, v, s),
                    Scene::Preview(i) => show_preview(ui, &draw, i.as_ref(), "nothing"),
                    Scene::Before(v, s) => show_before_upload(ui, &draw, v, s),
                    Scene::Confirm(v, s) => show_upload_confirm(ui, &draw, v, s),
                };
                rig.answers.extend(answer);
            },
            rig,
        );
    h.input_mut().focused = true;
    h.run();
    h
}

/// Finds a node by its stable id.
macro_rules! by_id {
    ($h:expr, $id:expr) => {
        $h.get_by(|n| n.author_id() == Some($id))
    };
}

/// Whether a node with the stable id exists.
fn has(h: &Harness<'_, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

/// Presses Escape, then answers Yes; the press alone answers nothing (owner review 2026-12-28 #6).
fn confirm_escape(h: &mut Harness<'_, Rig>) {
    let before = h.state().answers.len();
    h.key_press(egui::Key::Escape);
    h.run();
    // The press alone answers nothing
    assert_eq!(h.state().answers.len(), before);
    by_id!(h, "s-escape-yes").click();
    h.run();
}

fn presets() -> Vec<QuickPreset> {
    vec![
        QuickPreset::new("Save", "SaveImageToFile", "None"),
        QuickPreset::new("", "CopyImageToClipboard, SaveImageToFile", "CopyURLToClipboard"),
        QuickPreset::new("", "None", "None"),
    ]
}

/// A 1×1 PNG, written once under the build's scratch folder so the image loader has a real file to decode.
const PNG_1X1: [u8; 70] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00,
    0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0x00, 0x05,
    0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42,
    0x60, 0x82,
];

/// The path of the scratch picture.
fn image_path() -> String {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("shot.png");
    std::fs::write(&path, PNG_1X1).unwrap();
    path.to_string_lossy().into_owned()
}

fn image() -> PreviewImage {
    PreviewImage {
        path: image_path(),
        width: Some(1920),
        height: Some(1080),
    }
}

fn after_view() -> AfterCaptureView {
    AfterCaptureView {
        image: Some(image()),
        file_name: "shot.png".into(),
        after_capture: "SaveImageToFile".into(),
        after_upload: "CopyURLToClipboard".into(),
        destinations: Vec::new(),
        current_destination: None,
    }
}

fn after_rig(view: AfterCaptureView) -> Rig {
    let state = AfterCaptureState::new(&view);
    rig(Scene::After(view, state))
}

/// Replaces the text of the field `id` with `text`.
fn replace_text(h: &mut Harness<'_, Rig>, id: &str, text: &str) {
    by_id!(h, id).focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    // An empty replacement is a delete
    if text.is_empty() {
        h.key_press(egui::Key::Backspace);
    } else {
        by_id!(h, id).type_text(text);
    }
    h.run();
}

/// Ported: "labels: the name, else the spelled-out tasks with the after-upload part; a preset without capture tasks
/// is a separator".
/// Covers: [F-PIPE-01][S-SHELL-12] quick task labels and the separator rule.
#[test]
fn quick_task_labels_and_separators() {
    // Steps: set up, act, then check the result as the ported case does
    let p = presets();
    let humanize = |f: &str| f.to_lowercase();
    assert_eq!(quick_task_label(&p[0], &humanize), "Save");
    assert_eq!(
        quick_task_label(&p[1], &humanize),
        "copyimagetoclipboard, saveimagetofile • copyurltoclipboard"
    );
    assert_eq!(
        quick_task_label(&QuickPreset::new("", "SaveImageToFile", "None"), &humanize),
        "saveimagetofile"
    );
    assert!(is_separator_preset(&p[2]));
    assert!(!is_separator_preset(&p[0]));
}

/// Ported: "Continue is first and focused; presets answer with their index; a separator is a rule; Cancel and Esc
/// answer undefined".
/// Covers: [F-PIPE-01][S-SHELL-12][FS-06-09] Continue, presets by index, separators, Cancel and Esc.
#[test]
fn quick_task_menu_answers() {
    let mut h = harness(rig(Scene::Quick(presets())));
    // The separator preset has no button; the two real presets do
    assert!(has(&h, "s-pipe-quick-preset-0") && has(&h, "s-pipe-quick-preset-1"));
    assert!(!has(&h, "s-pipe-quick-preset-2"));
    // Continue holds the focus at the start
    assert!(by_id!(h, "s-pipe-quick-continue").is_focused());
    by_id!(h, "s-pipe-quick-continue").click();
    h.run();
    by_id!(h, "s-pipe-quick-preset-1").click();
    h.run();
    by_id!(h, "s-pipe-quick-cancel").click();
    h.run();
    confirm_escape(&mut h);
    assert_eq!(
        h.state().answers,
        vec![
            Answer::QuickContinue,
            Answer::QuickPreset(1),
            Answer::Cancel,
            Answer::Cancel
        ]
    );
}

/// Enter continues: Continue holds the focus without showing it, so Enter alone answers `QuickContinue`.
/// Covers: [UI-S-03-04][F-PIPE-01] Enter on the menu answers Continue.
#[test]
fn enter_on_the_quick_task_menu_continues() {
    let mut h = harness(rig(Scene::Quick(presets())));
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(h.state().answers, vec![Answer::QuickContinue]);
}

/// The quick task menu is the old menu card: rows 30 px high one pixel apart, a 9 px divider (a 1 px line between 4 px
/// margins) after Continue, in place of a separator preset and before Cancel, in a card 260 px wide.
/// Covers: [UI-S-03-04][S-SHELL-12] the menu's rows, dividers and width.
#[test]
fn the_quick_task_menu_is_a_menu_card_of_rows_and_dividers() {
    // Two named presets and a separator: the labels are short, so the card keeps its 260 px
    let short = vec![
        QuickPreset::new("Save", "SaveImageToFile", "None"),
        QuickPreset::new("Copy", "CopyImageToClipboard", "None"),
        QuickPreset::new("", "None", "None"),
    ];
    let h = harness(rig(Scene::Quick(short)));
    // The top and left of each row, and its size
    let rect = |id: &str| by_id!(h, id).rect();
    let (continue_row, first, second, cancel) = (
        rect("s-pipe-quick-continue"),
        rect("s-pipe-quick-preset-0"),
        rect("s-pipe-quick-preset-1"),
        rect("s-pipe-quick-cancel"),
    );
    // Every row is 30 px high and fills the card inside its 1 px border and 4 px padding (260 - 2 - 8)
    for row in [continue_row, first, second, cancel] {
        assert_eq!(row.height(), 30.0, "row {row:?}");
        assert_eq!(row.width(), 250.0, "row {row:?}");
        assert_eq!(row.min.x, continue_row.min.x, "row {row:?}");
    }
    // Continue, a divider (1 + 9 + 1 px of gaps and box), then the first preset
    assert_eq!(first.min.y - continue_row.min.y, 41.0);
    // Two rows of the list are one gap apart
    assert_eq!(second.min.y - first.min.y, 31.0);
    // After the second preset come the separator preset's divider and the divider before Cancel
    assert_eq!(cancel.min.y - second.min.y, 51.0);
    // A label longer than the card widens it (`min-width: 260px`, not a fixed width)
    let wide = harness(rig(Scene::Quick(presets())));
    assert!(
        by_id!(wide, "s-pipe-quick-preset-1").rect().width() > 250.0,
        "the long label did not widen the card"
    );
}

/// Ported: "lists a check per after-capture flag (without the two menu flags), keeps the extension out of the name
/// field and shows the size badge".
/// Covers: [F-PIPE-02][S-PIPE-01][FS-06-09] a check per flag, the name without extension, the size badge.
#[test]
fn after_capture_lists_flags_name_and_badge() {
    let h = harness(after_rig(after_view()));
    let flags = window_after_capture_flags();
    assert!(!flags.contains(&"ShowQuickTaskMenu") && !flags.contains(&"ShowAfterCaptureWindow"));
    // One checkbox per flag, and the saved one is checked
    for flag in &flags {
        assert!(
            has(&h, &format!("s-pipe-after-flag-{}", flag.to_lowercase())),
            "{flag}"
        );
    }
    assert_eq!(
        by_id!(h, "s-pipe-after-flag-saveimagetofile")
            .accesskit_node()
            .toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    // The name field holds the name without the extension
    assert_eq!(by_id!(h, "s-pipe-after-name").value().as_deref(), Some("shot"));
    // The preview badge
    assert!(h.query_by_label("1920 × 1080").is_some());
}

/// Ported: "Continue returns the edited name (with extension) and the toggled flags for this run".
/// Covers: [F-PIPE-02][S-PIPE-01][FS-06-09] Continue returns the name with extension and the toggled flags.
#[test]
fn after_capture_continue_returns_name_and_flags() {
    // Steps: set up, act, then check the result as the ported case does
    let mut h = harness(after_rig(after_view()));
    by_id!(h, "s-pipe-after-flag-copyimagetoclipboard").click();
    h.run();
    by_id!(h, "s-pipe-after-flag-saveimagetofile").click();
    h.run();
    replace_text(&mut h, "s-pipe-after-name", "renamed");
    // The upload tab has its own toggles
    by_id!(h, "s-pipe-after-tab-upload").click();
    h.run();
    by_id!(h, "s-pipe-after-upload-openurl").click();
    h.run();
    by_id!(h, "s-pipe-after-continue").click();
    h.run();
    assert_eq!(
        h.state().answers,
        vec![Answer::AfterCapture(AfterCaptureAnswer {
            file_name: "renamed.png".into(),
            after_capture: "CopyImageToClipboard".into(),
            after_upload: "CopyURLToClipboard, OpenURL".into(),
            destination: None,
        })]
    );
}

/// Ported: "Copy narrows the run to a clipboard copy; Cancel and Esc answer undefined; Enter in the name continues".
/// Covers: [F-PIPE-02][S-PIPE-01][FS-06-09] Copy, Cancel, Esc and Enter in the name field.
#[test]
fn after_capture_copy_cancel_escape_enter() {
    // Steps: set up, act, then check the result as the ported case does
    let mut h = harness(after_rig(after_view()));
    by_id!(h, "s-pipe-after-copy").click();
    h.run();
    by_id!(h, "s-pipe-after-cancel").click();
    h.run();
    // Escape cancels after its question; Enter in the name field continues
    confirm_escape(&mut h);
    by_id!(h, "s-pipe-after-name").focus();
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    let kept = |capture: &str| AfterCaptureAnswer {
        file_name: "shot.png".into(),
        after_capture: capture.into(),
        after_upload: "CopyURLToClipboard".into(),
        destination: None,
    };
    assert_eq!(
        h.state().answers,
        vec![
            Answer::AfterCapture(kept(COPY_ONLY)),
            Answer::Cancel,
            Answer::Cancel,
            Answer::AfterCapture(kept("SaveImageToFile")),
        ]
    );
}

/// Ported: "the destinations tab explains that uploads are not set up; without an image the preview shows the empty
/// state and Copy is disabled".
/// Covers: [F-PIPE-02][S-PIPE-01] empty destinations note, empty preview and a disabled Copy.
#[test]
fn after_capture_without_image_or_destinations() {
    let mut view = after_view();
    view.image = None;
    let mut h = harness(after_rig(view));
    by_id!(h, "s-pipe-after-tab-destinations").click();
    h.run();
    assert!(h.query_by_label("No upload destinations are set up.").is_some());
    assert!(h.query_by_label("No image preview available").is_some());
    // The original enables Copy only with an image
    assert!(by_id!(h, "s-pipe-after-copy").accesskit_node().is_disabled());
}

/// Ported: "the destinations tab has a radio per host with the current one checked; a pick is answered, no pick is not".
/// Covers: [F-PIPE-02][S-PIPE-01][FS-06-02] radios per host, "Custom [name]" labels, only a changed destination travels.
#[test]
fn after_capture_destinations_answer_only_a_change() {
    let mut view = after_view();
    view.destinations = vec![
        Destination::new("image:Imgur", "Imgur", None),
        Destination::new(
            "image:CustomImageUploader",
            "CustomImageUploader",
            Some("Mock host"),
        ),
    ];
    view.current_destination = Some("image:Imgur".into());
    let mut h = harness(after_rig(view));
    by_id!(h, "s-pipe-after-tab-destinations").click();
    h.run();
    // Labels: plain host, then "Custom [name]" (bidi marks around the argument are not text)
    let clean = |s: &str| s.replace(['\u{2068}', '\u{2069}'], "");
    let i18n = &h.state().i18n;
    assert_eq!(
        destination_label(i18n, &Destination::new("a", "Imgur", None)),
        "Imgur"
    );
    assert_eq!(
        clean(&destination_label(
            i18n,
            &Destination::new("b", "X", Some("Mock host"))
        )),
        "Custom [Mock host]"
    );
    assert_eq!(
        by_id!(h, "s-pipe-after-dest-imageimgur")
            .accesskit_node()
            .toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    // Continue untouched, then after picking the custom host
    by_id!(h, "s-pipe-after-continue").click();
    h.run();
    by_id!(h, "s-pipe-after-dest-imagecustomimageuploader").click();
    h.run();
    by_id!(h, "s-pipe-after-continue").click();
    h.run();
    let destinations: Vec<_> = h
        .state()
        .answers
        .iter()
        // Each case is checked in turn
        .filter_map(|a| match a {
            Answer::AfterCapture(r) => Some(r.destination.clone()),
            Answer::QuickContinue
            | Answer::QuickPreset(_)
            | Answer::FileExists(_)
            | Answer::Effects(_)
            | Answer::BeforeUpload(_)
            | Answer::Confirm { .. }
            | Answer::Cancel
            | Answer::CopyPreview(_) => None,
        })
        .collect();
    assert_eq!(
        destinations,
        vec![None, Some("image:CustomImageUploader".to_owned())]
    );
}

fn exists_view() -> FileExistsView {
    FileExistsView {
        path: "/shots/a.png".into(),
        stem: "a".into(),
        extension: ".png".into(),
        unique_name: "a (2).png".into(),
    }
}

fn exists_rig() -> Rig {
    let view = exists_view();
    let state = FileExistsState::new(&view);
    rig(Scene::Exists(view, state))
}

/// Ported: "shows the path; the rename option is disabled until the name is new; options return their choice".
/// Covers: [F-PIPE-29][S-PIPE-04] path shown, rename disabled until the name is new, each option answers.
#[test]
fn file_exists_options_answer() {
    // Steps: set up, act, then check the result as the ported case does
    let mut h = harness(exists_rig());
    assert!(h.query_by_label("/shots/a.png").is_some());
    assert!(by_id!(h, "s-pipe-exists-rename").accesskit_node().is_disabled());
    replace_text(&mut h, "s-pipe-exists-name", "b");
    assert!(!by_id!(h, "s-pipe-exists-rename").accesskit_node().is_disabled());
    by_id!(h, "s-pipe-exists-rename").click();
    h.run();
    // The other buttons answer with their own choice
    by_id!(h, "s-pipe-exists-overwrite").click();
    h.run();
    by_id!(h, "s-pipe-exists-unique").click();
    h.run();
    by_id!(h, "s-pipe-exists-cancel").click();
    h.run();
    assert_eq!(
        h.state().answers,
        vec![
            Answer::FileExists(FileExistsChoice::Rename("b.png".into())),
            Answer::FileExists(FileExistsChoice::Overwrite),
            Answer::FileExists(FileExistsChoice::Unique),
            Answer::Cancel,
        ]
    );
}

/// Ported: "Enter: the same name (any case) overwrites, an empty name does nothing, a new name renames; Esc cancels".
/// Covers: [F-PIPE-29][S-PIPE-04] the Enter rules of the original's `OnWindowKeyDown`.
#[test]
fn file_exists_enter_rules() {
    let mut h = harness(exists_rig());
    by_id!(h, "s-pipe-exists-name").focus();
    h.run();
    // The untouched name is the original: Enter overwrites
    h.key_press(egui::Key::Enter);
    h.run();
    // Another case of the same name overwrites as well
    replace_text(&mut h, "s-pipe-exists-name", "A");
    h.key_press(egui::Key::Enter);
    h.run();
    // An empty name does nothing
    replace_text(&mut h, "s-pipe-exists-name", "");
    h.key_press(egui::Key::Enter);
    h.run();
    // A new name renames
    replace_text(&mut h, "s-pipe-exists-name", "c");
    h.key_press(egui::Key::Enter);
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(
        h.state().answers,
        vec![
            Answer::FileExists(FileExistsChoice::Overwrite),
            Answer::FileExists(FileExistsChoice::Overwrite),
            Answer::FileExists(FileExistsChoice::Rename("c.png".into())),
            Answer::Cancel,
        ]
    );
}

/// Ported: "the rename card is disabled for an empty name or the same name in another case, and every card shows its
/// resulting file".
/// Covers: [F-PIPE-29][S-PIPE-04] `canUseNewName` and the file each card produces.
#[test]
fn file_exists_new_name_rule_and_resulting_files() {
    // Steps: set up, act, then check the result as the ported case does
    assert_eq!(
        [
            can_use_new_name("", "a"),
            can_use_new_name("A", "a"),
            can_use_new_name(" ", "a"),
            can_use_new_name("b", "a")
        ],
        [false, false, true, true]
    );
    let mut h = harness(exists_rig());
    replace_text(&mut h, "s-pipe-exists-name", "new");
    // Each case is checked in turn
    for file in ["new.png", "a.png", "a (2).png"] {
        assert!(h.query_by_label(file).is_some(), "{file}");
    }
}

fn effects_rig(presets: Vec<String>) -> Rig {
    let view = EffectsView { presets, selected: 0 };
    let state = EffectsState::new(&view);
    rig(Scene::Effects(view, state))
}

/// Ported: "lists the presets, answers the selected index, keeps nothing on cancel".
/// Covers: [F-PIPE-06] the preset list with `#n` for empty names, the answer is the index, Cancel answers nothing.
#[test]
fn effects_choice_answers_the_index() {
    let mut h = harness(effects_rig(vec!["One".into(), String::new(), "Three".into()]));
    // An empty name is shown as its number
    h.get_by_label("#2").click();
    h.run();
    by_id!(h, "s-pipe-effects-continue").click();
    h.run();
    by_id!(h, "s-pipe-effects-cancel").click();
    h.run();
    assert_eq!(h.state().answers, vec![Answer::Effects(1), Answer::Cancel]);
}

/// Ported: "no presets: the empty text shows and Continue keeps the current index".
/// Covers: [F-PIPE-06] an empty list says so and Continue keeps the index.
#[test]
fn effects_choice_without_presets() {
    // Steps: set up, act, then check the result as the ported case does
    let mut h = harness(effects_rig(Vec::new()));
    assert!(h.query_by_label("No presets are defined").is_some());
    by_id!(h, "s-pipe-effects-continue").click();
    h.run();
    assert_eq!(h.state().answers, vec![Answer::Effects(0)]);
}

/// Ported: "shows the image with its size or the empty text".
/// Covers: [F-UI-20] the preview shows the picture with its size or the empty text.
#[test]
fn preview_shows_image_size_or_empty_text() {
    // Steps: set up, act, then check the result as the ported case does
    let mut with = image();
    with.width = Some(4);
    with.height = Some(3);
    let h = harness(rig(Scene::Preview(Some(with))));
    assert!(h.query_by_label("4 × 3").is_some());
    assert!(has(&h, "s-pipe-preview-image"));
    let h = harness(rig(Scene::Preview(None)));
    assert!(h.query_by_label("nothing").is_some());
}

/// Ported: "the context menu copies the preview image; without an image there is no menu".
/// Covers: [F-UI-20][F-PIPE-02] the context menu copies the preview picture, none without a picture.
#[test]
fn preview_context_menu_copies_the_image() {
    // Steps: set up, act, then check the result as the ported case does
    let mut h = harness(rig(Scene::Preview(Some(image()))));
    by_id!(h, "s-pipe-preview").click_secondary();
    h.run();
    h.get_by_label("Copy preview image").click();
    h.run();
    assert_eq!(h.state().answers, vec![Answer::CopyPreview(image_path())]);
    let mut h = harness(rig(Scene::Preview(None)));
    h.get_by_label("nothing").click_secondary();
    h.run();
    assert!(h.query_by_label("Copy preview image").is_none());
}

/// Ported from `before-upload.tsx` (S-PIPE-02): the current destination is preselected and Upload answers it.
/// Covers: [F-PIPE-02][S-PIPE-02] Before upload preselects the current destination and answers it.
#[test]
fn before_upload_answers_the_destination() {
    // Steps: set up, act, then check the result as the ported case does
    let view = BeforeUploadView {
        file_name: "a.png".into(),
        destinations: vec![
            Destination::new("image:Imgur", "Imgur", None),
            Destination::new("image:Other", "Other", None),
        ],
        current: Some("image:Other".into()),
        image: None,
    };
    let state = BeforeUploadState::new(&view);
    let mut h = harness(rig(Scene::Before(view, state)));
    by_id!(h, "s-pipe-before-upload").click();
    h.run();
    by_id!(h, "s-pipe-before-cancel").click();
    h.run();
    assert_eq!(
        h.state().answers,
        vec![Answer::BeforeUpload("image:Other".into()), Answer::Cancel]
    );
}

/// Ported from `upload-confirm.tsx` (S-PIPE-05/06): one question and "don't show again".
/// Covers: [F-PIPE-02][S-PIPE-05][S-PIPE-06] the confirm answers proceed or not with the don't-show-again box.
#[test]
fn upload_confirm_answers_with_dont_show_again() {
    // Steps: set up, act, then check the result as the ported case does
    let view = UploadConfirmView {
        kind: UploadConfirmKind::MultiUpload,
        size_bytes: None,
        limit_mb: None,
        count: Some(3),
    };
    let mut h = harness(rig(Scene::Confirm(view, ConfirmState::default())));
    by_id!(h, "s-pipe-confirm-dontshow").click();
    h.run();
    by_id!(h, "s-pipe-confirm-ok").click();
    h.run();
    by_id!(h, "s-pipe-confirm-cancel").click();
    h.run();
    assert_eq!(
        h.state().answers,
        vec![
            Answer::Confirm {
                proceed: true,
                dont_show_again: true
            },
            Answer::Confirm {
                proceed: false,
                dont_show_again: true
            }
        ]
    );
}

/// A rename answer of the file-exists window is a path, and the queue must take it (the original's "use a new name").
/// Covers: [F-PIPE-29][S-PIPE-04] the queue accepts a path as the answer to a file-exists question.
#[test]
fn the_queue_accepts_a_rename_path_for_file_exists() {
    use sx_feature_tasks::interaction::accepts;
    use sx_feature_tasks::model::{AwaitKind, Decision};
    let path = Decision::Path("/shots/b.png".into());
    assert!(accepts(AwaitKind::FileExists, &path));
    assert!(accepts(AwaitKind::SavePath, &path));
    // A path still answers no menu or confirmation
    assert!(!accepts(AwaitKind::Confirm, &path));
    assert!(!accepts(AwaitKind::QuickTask, &path));
}
