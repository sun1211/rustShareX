//! F3: the application settings window has the layout of the Electron one (S-SET-01): every field shows its label, the page
//! starts 24 px right of the 240 px navigation and 20 px below the top with its title, the navigation rows have icons.
//!
//! The same cause as the task settings window (`features/domain/workflows/tests/f3_task_layout.rs`): both draw the pages of
//! `$TS packages/ui-dom/src/settings/kit/settings-shell.tsx` with the kit. The expected numbers are the `$TS` kit CSS
//! (`.shell` nav 240 px, `.page` padding 20 / 24 px, gap 16 px, `.page-title` 20 px icon + 10 px gap) written out by hand. What
//! the window painted is read from the shapes of an offscreen frame (the harness has no renderer).
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui::{Color32, Rect, Shape, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::collections::BTreeSet;
use sx_config::codec::default_value;
use sx_feature_settings::SETTINGS_EN;
use sx_feature_settings::ui::model::{ControlKind, Ctx, Support, visible_controls};
use sx_feature_settings::ui::pages::application_pages;
use sx_feature_settings::ui::render::{Draw, show_settings};
use sx_feature_settings::ui::render_editors::EditorsView;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_sharex_json::Value;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// `--sx-color-bg-card`, dark theme.
const CARD_BG: Color32 = Color32::from_rgb(0x1F, 0x20, 0x25);

/// What a test draws and what the frame painted.
struct Rig {
    config: Value,
    selected: String,
    i18n: I18n,
    theme: Theme,
    /// The shapes of the root layer in the last frame.
    shapes: Vec<Shape>,
    /// Where the window's content starts. The real window's root ui starts at (0, 0); the test harness insets it by 8 points.
    origin: egui::Pos2,
    /// The state of the clipboard formats editor (the selected row).
    formats: sx_feature_settings::ui::editors::FormatsEditor,
    /// What the window reported in the last frame.
    actions: Vec<sx_feature_settings::ui::events::Action>,
}

/// Adds `shape` to `out`, unpacking nested lists.
fn flatten(shape: &Shape, out: &mut Vec<Shape>) {
    // A list holds more shapes: unpack it, everything else is kept as it is
    if let Shape::Vec(inner) = shape {
        inner.iter().for_each(|s| flatten(s, out));
    } else {
        out.push(shape.clone());
    }
}

/// The translations the window needs.
fn catalogs() -> I18n {
    let mut i18n = I18n::new();
    // The kernel and the settings catalogs, as the window's own tests load them
    for (feature, ftl) in [("kernel", KERNEL_EN), ("settings", SETTINGS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    i18n
}

/// Everything supported.
fn all_supported(_: &str) -> Support {
    Support::Yes
}

/// The settings window on `page`, `size` points big, drawn twice.
fn window(page: &str, size: Vec2) -> Harness<'static, Rig> {
    let rig = Rig {
        config: default_value("ApplicationConfig").unwrap(),
        selected: page.to_owned(),
        i18n: catalogs(),
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        shapes: Vec::new(),
        origin: egui::Pos2::ZERO,
        formats: sx_feature_settings::ui::editors::FormatsEditor::default(),
        actions: Vec::new(),
    };
    let mut harness = Harness::builder().with_size(size).build_ui_state(
        |ui, rig: &mut Rig| {
            // The theme, the icons and the fonts, as the shell installs them once
            rig.theme.apply(ui.ctx());
            sx_ui_kit::icons::install(ui.ctx());
            sx_ui_kit::fonts::install(ui.ctx());
            let pages = application_pages();
            let draw = Draw {
                theme: &rig.theme,
                i18n: &rig.i18n,
                pages: &pages,
                config: &rig.config,
                features: &all_supported,
                platform: "macos",
                selected: &rig.selected,
                restart_required: false,
                editors: &EditorsView {
                    checklist: None,
                    personal: "/Users/me/Documents/ShareX",
                    integrations: &[],
                    integration_error: "",
                    formats: &rig.formats,
                },
            };
            let reported = show_settings(ui, &draw);
            rig.actions.extend(reported);
            // The top left of the area the window draws in
            rig.origin = ui.max_rect().min;
            // The shapes are handed over at the end of the pass, so read them before the frame ends
            let layer = ui.layer_id();
            let mut shapes = Vec::new();
            ui.ctx().graphics(|g| {
                // The window's widgets are all in the root layer
                if let Some(list) = g.get(layer) {
                    list.all_entries().for_each(|e| flatten(&e.shape, &mut shapes));
                }
            });
            rig.shapes = shapes;
        },
        rig,
    );
    // Two runs so the icon images are loaded and painted
    harness.run();
    harness.run();
    harness
}

/// The real window: 950 x 720 (`crates/shell/src/kinds.rs`, S-SET-01) on the General page.
fn general() -> Harness<'static, Rig> {
    window("general", Vec2::new(950.0, 720.0))
}

/// Covers: [F3][S-SET-01][F-UI-18] `ControlView`: a number, text or select row is `.row`: the label, then the control.
///
/// Today these controls publish their label to AccessKit only and paint none. The check lists every control of every page whose
/// label is not painted, in one failure.
#[test]
fn every_field_of_every_settings_page_shows_its_label() {
    let mut missing = Vec::new();
    let mut checked = 0;
    let config = default_value("ApplicationConfig").unwrap();
    let ctx = Ctx {
        config: &config,
        features: &all_supported,
        platform: "macos",
    };
    let i18n = catalogs();
    // Every page of the window
    for page in &application_pages() {
        // A window tall enough for the longest page, so no label is left off screen (off-screen labels are not painted)
        let harness = window(page.id, Vec2::new(950.0, 6000.0));
        let painted: BTreeSet<String> = harness
            .state()
            .shapes
            .iter()
            .filter_map(|s| {
                // The texts of the frame
                if let Shape::Text(t) = s {
                    return Some(t.galley.text().to_owned());
                }
                None
            })
            .collect();
        // Every card of the page, then the controls the rules leave visible
        for card in &page.cards {
            // One check per visible control
            for control in visible_controls(card, &ctx) {
                // The kinds that are a labelled box or a labelled check in Electron
                let labelled = match &control.kind {
                    ControlKind::Check { .. }
                    | ControlKind::Number { .. }
                    | ControlKind::Text { .. }
                    | ControlKind::Folder
                    | ControlKind::Color
                    | ControlKind::Select { .. }
                    | ControlKind::Note
                    | ControlKind::Action { .. } => true,
                    // Sizes, jobs and custom editors are drawn by their own code, with their own labels
                    ControlKind::Size | ControlKind::Job | ControlKind::Custom { .. } => false,
                };
                // Controls whose editor draws its own labels are not part of this check
                if !labelled {
                    continue;
                }
                checked += 1;
                let label = i18n.tr(&control.label_key());
                // The label is on screen when some painted text is exactly the label
                if !painted.contains(&label) {
                    missing.push(format!("{}: {} shows no {label:?}", page.id, control.id));
                }
            }
        }
    }
    assert!(checked > 30, "the check looked at only {checked} controls");
    assert!(
        missing.is_empty(),
        "{} of {checked} controls show no label:\n{}",
        missing.len(),
        missing.join("\n")
    );
}

/// Covers: [F3][S-SET-01][F-UI-18] `.page` padding `20px 24px 28px`, `.shell` nav 240 px, `.page gap 16px`: the first card starts at
/// x 264 (240 + 24) and y 56 (20 padding + the 20 px title + 16 gap).
#[test]
fn the_first_card_starts_at_x_264_and_y_56() {
    let harness = general();
    let origin = harness.state().origin.to_vec2();
    // The topmost card, from the window origin
    let card = harness
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // Rectangles with the card colour and a frame
            if let Shape::Rect(r) = s {
                return (r.fill == CARD_BG && r.stroke.width > 0.0).then_some(r.rect.translate(-origin));
            }
            None
        })
        .min_by(|a, b| a.top().total_cmp(&b.top()))
        .expect("the page has a card");
    assert_eq!(
        [card.left(), card.top()],
        [264.0, 56.0],
        "the first card of the General page {card:?}"
    );
}

/// Covers: [F3][S-SET-01][F-UI-18] `.page-title h2`: the page name ("General") is shown above the first card, right of the 240 px
/// navigation: the text 30 px (20 icon + 10 gap) right of the page's left edge (x 294), its middle 30 px from the top.
#[test]
fn the_page_shows_its_title_above_the_first_card() {
    let harness = general();
    let origin = harness.state().origin;
    // The title is the "General" text in the page area, right of the 240 px navigation (the navigation row has the same text)
    let title = harness.state().shapes.iter().find_map(|s| {
        // The text shape with the page name, from the window origin
        if let Shape::Text(t) = s {
            let at = (t.pos - origin).to_pos2();
            // Found: the text is "General" and it is in the page area
            return (t.galley.text() == "General" && at.x >= 240.0)
                .then_some((at, at.y + t.galley.rect.center().y));
        }
        None
    });
    let (pos, middle) = title.expect("no \"General\" title in the page area (x >= 240)");
    assert!(
        (pos.x - 294.0).abs() <= 1.0,
        "the title starts at x {}, want 294",
        pos.x
    );
    assert!(
        (middle - 30.0).abs() <= 2.0,
        "the title's middle is at y {middle}, want 30"
    );
}

/// Covers: [F3][S-SET-01][F-UI-18] `renderNavItem`: every row of the page list has its 16 px icon.
///
/// Today the list is built from `TreeNode::leaf`, which carries no icon. The kit paints one when a node has it (control:
/// `a_navigation_row_with_an_icon_paints_it_inside_the_row` in the ui-kit tests).
#[test]
fn every_navigation_row_has_a_16_px_icon() {
    // Tall enough for every row of the list
    let harness = window("general", Vec2::new(950.0, 1500.0));
    let mut wrong = Vec::new();
    // Every page of the window has a row
    for page in &application_pages() {
        let row: Rect = harness.get_by(|n| n.author_id() == Some(page.id)).rect();
        // A 16 px textured rectangle inside the row, left of its middle
        let has_icon = harness.state().shapes.iter().any(|s| {
            // Only rectangles can be icons
            if let Shape::Rect(r) = s {
                let size_ok = (r.rect.width() - 16.0).abs() < 0.5 && (r.rect.height() - 16.0).abs() < 0.5;
                // Textured, 16 px, inside the row and left of its middle
                return r.brush.is_some()
                    && size_ok
                    && row.contains_rect(r.rect)
                    && r.rect.center().x < row.center().x;
            }
            false
        });
        // A row without an icon
        if !has_icon {
            wrong.push(format!("row {} {row:?} has no 16 px icon", page.id));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} navigation rows without an icon:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Covers: [UI-S-04-06] The frame of the settings window is the old one: the search box has a 16 px magnifier in front of its text,
/// and a page taller than the window shows Chromium's classic bar at its right edge (a 15 px track in grey 45 with an 8 px handle in
/// grey 107, measured on `s-set-01`: x 935..950 of the 950 px picture), which takes its 15 px from the cards.
#[test]
fn the_frame_has_a_search_magnifier_and_the_classic_page_bar() {
    let harness = general();
    let search: Rect = harness
        .get_by(|n| n.author_id().is_some_and(|id| id.ends_with("-search")))
        .rect();
    // The node is the edit; the magnifier is a textured 16 px rectangle on its middle line, right before it (within the 6 px gap)
    let magnifier = harness.state().shapes.iter().any(|s| {
        // Only rectangles can be icons
        if let Shape::Rect(r) = s {
            return r.brush.is_some()
                && (r.rect.width() - 16.0).abs() < 0.5
                && (r.rect.center().y - search.center().y).abs() <= 1.0
                && (search.left() - r.rect.right()).abs() <= 8.0;
        }
        false
    });
    assert!(magnifier, "no 16 px icon right before the search edit {search:?}");
    // The harness insets the ui 8 px from its 950 px window: the page's right edge is at 942
    let right = 950.0 - 8.0;
    let greys: Vec<(Rect, u8)> = harness
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // Opaque grey rectangles: the track and the handle
            if let Shape::Rect(r) = s {
                return (r.fill.a() == 255 && r.fill.r() == r.fill.g() && r.fill.g() == r.fill.b())
                    .then_some((r.rect, r.fill.r()));
            }
            None
        })
        .collect();
    assert!(
        greys
            .iter()
            .any(|(rect, grey)| *grey == 45 && rect.width() == 15.0 && rect.right() == right),
        "no 15 px track at the page's right edge {right}: {greys:?}"
    );
    assert!(
        greys
            .iter()
            .any(|(rect, grey)| *grey == 107 && rect.width() == 8.0 && rect.right() == right - 3.0),
        "no 8 px handle 3 px inside the track: {greys:?}"
    );
}

/// Covers: [UI-S-04-08] The tray-action selects of `s-set-01` (old picture) show the job's name as the app's catalog has it ("Open main window",
/// "Capture region", "Clipboard upload with content viewer") in a 260 px select (`.w-lg`; measured 527..786 in the old picture), and *Edit quick
/// task menu…* has a 16 px icon before its text.
#[test]
fn the_tray_actions_show_job_names_in_260_px_selects_and_the_quick_menu_button_has_an_icon() {
    let mut harness = general();
    // The catalog of the whole app holds the job names (`job-<Name>`, the main window's); the test loads the three the picture shows
    harness.state_mut().i18n.add_resource(
        "en",
        "jobs",
        "job-OpenMainWindow = Open main window\njob-RectangleRegion = Capture region\njob-ClipboardUploadWithContentViewer = Clipboard upload with content viewer\n",
    ).unwrap();
    harness.run();
    harness.run();
    let texts: Vec<String> = harness
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // The texts painted in the frame
            if let Shape::Text(t) = s {
                return Some(t.galley.text().to_owned());
            }
            None
        })
        .collect();
    // The three names, and none of the Title Case ids the page showed before
    for name in [
        "Open main window",
        "Capture region",
        "Clipboard upload with content viewer",
    ] {
        assert!(
            texts.iter().any(|t| t == name),
            "no select shows {name:?}: {texts:?}"
        );
    }
    // Every tray select is 260 px wide
    // (the stable ids are lower case)
    for id in [
        "trayleftdoubleclickaction",
        "trayleftclickaction",
        "traymiddleclickaction",
    ] {
        let select: Rect = harness
            .get_by(|n| n.author_id().is_some_and(|a| a.ends_with(id)))
            .rect();
        assert_eq!(select.width(), 260.0, "the select {id} is {select:?}");
    }
    // The button's 16 px icon sits inside it, left of the text
    let button: Rect = harness
        .get_by(|n| n.author_id().is_some_and(|a| a.ends_with("editquicktaskmenu")))
        .rect();
    let icon = harness.state().shapes.iter().any(|s| {
        // A textured 16 px rectangle inside the button
        if let Shape::Rect(r) = s {
            return r.brush.is_some() && (r.rect.width() - 16.0).abs() < 0.5 && button.contains_rect(r.rect);
        }
        false
    });
    assert!(icon, "no 16 px icon inside the button {button:?}");
}

/// The texts painted in the last frame.
fn painted_texts(harness: &Harness<'static, Rig>) -> Vec<String> {
    harness
        .state()
        .shapes
        .iter()
        .filter_map(|s| {
            // The texts painted in the frame
            if let Shape::Text(t) = s {
                return Some(t.galley.text().to_owned());
            }
            None
        })
        .collect()
}

/// Whether a 16 px textured rectangle (an icon) is painted inside `area`.
fn has_icon_in(harness: &Harness<'static, Rig>, area: Rect) -> bool {
    harness.state().shapes.iter().any(|s| {
        // A textured 16 px rectangle inside the area
        if let Shape::Rect(r) = s {
            return r.brush.is_some() && (r.rect.width() - 16.0).abs() < 0.5 && area.contains_rect(r.rect);
        }
        false
    })
}

/// Covers: [UI-S-04-04] Clipboard formats page (old picture `s-set-01-clipboard-formats`, `$TS clipboard-formats-editor.tsx`): the editor is its own hint (the card has
/// the same note: the old page shows it twice), an inset list box (`.list`) with a row per format — the description and the format under it — and the buttons
/// *+ Add…*, *Edit…* and *Remove* with a 16 px icon each; *Edit…* and *Remove* are off until a row is selected, and a click on a row selects it.
#[test]
fn the_clipboard_formats_page_has_a_list_box_and_buttons_with_icons() {
    let mut h = window("clipboard-formats", Vec2::new(950.0, 720.0));
    // The two formats of the page
    let list = sx_sharex_json::read_json(
        r#"[{"Description":"URL","Format":"$url"},{"Description":"Short URL","Format":"$shorturl"}]"#,
    )
    .unwrap();
    h.state_mut()
        .config
        .as_object_mut()
        .unwrap()
        .insert("ClipboardContentFormats", list);
    h.run();
    h.run();
    // 1. The list box and its two rows
    assert!(
        h.query_by(|n| n.author_id() == Some("s-format-list")).is_some(),
        "no list box"
    );
    // Both rows are in the list
    for id in ["s-format-row-0", "s-format-row-1"] {
        assert!(h.query_by(|n| n.author_id() == Some(id)).is_some(), "no row {id}");
    }
    // 2. Each row paints its description and its format; the hint is painted twice (the card's note and the editor's own)
    let texts = painted_texts(&h);
    // Each description and each format is painted
    for text in ["URL", "$url", "Short URL", "$shorturl"] {
        assert!(
            texts.iter().any(|t| t == text),
            "{text:?} is not painted: {texts:?}"
        );
    }
    let hint = "These formats appear under the Copy submenu in the main window context menu.";
    assert_eq!(
        texts.iter().filter(|t| *t == hint).count(),
        2,
        "the hint is painted by the card and by the editor: {texts:?}"
    );
    // Both hints are `.hint` lines: 12 px, the tertiary colour (`#7A7D88` in the dark theme), a 16 px line
    let tertiary = Theme::new(Mode::Dark, Accent::default_accent())
        .palette()
        .text_tertiary;
    // The hint texts among the painted ones
    for shape in &h.state().shapes {
        // Only a text shape that reads as the hint
        if let Shape::Text(t) = shape
            && t.galley.text() == hint
        {
            let section = &t.galley.job.sections[0].format;
            assert_eq!(section.font_id.size, 12.0, "hint font size");
            assert_eq!(section.color, tertiary, "hint colour");
            assert_eq!(section.line_height, Some(16.0), "hint line height");
        }
    }
    // 3. Each button has a 16 px icon inside it
    // The three buttons
    for id in ["s-format-add", "s-format-edit", "s-format-remove"] {
        let button: Rect = h.get_by(|n| n.author_id() == Some(id)).rect();
        assert!(has_icon_in(&h, button), "no 16 px icon inside {id} {button:?}");
    }
    // 4. Nothing is selected: Add is on, Edit and Remove are off
    let on = |h: &Harness<'static, Rig>, id: &'static str| {
        !h.get_by(move |n| n.author_id() == Some(id))
            .accesskit_node()
            .is_disabled()
    };
    assert!(on(&h, "s-format-add"));
    assert!(!on(&h, "s-format-edit") && !on(&h, "s-format-remove"));
    // 5. A click on a row reports its selection; with a row selected the two buttons are on
    h.get_by(|n| n.author_id() == Some("s-format-row-1")).click();
    h.run();
    assert_eq!(
        h.state().actions,
        [sx_feature_settings::ui::events::Action::Format(
            sx_feature_settings::ui::events::FormatAction::Select(1)
        )]
    );
    h.state_mut().formats.select(1);
    h.run();
    assert!(on(&h, "s-format-edit") && on(&h, "s-format-remove"));
}

/// Covers: [UI-S-04-38] the *Add clipboard format* form is a card over the page (old picture `s-set-01a`, 520 x 414, `$TS clipboard-formats-editor.tsx`
/// `FormatOverlay`): the head names it and says what it is for, *Description* and *Format* have their label above the box, the format box is 4 lines,
/// *Right-click to insert a variable.* is under it and *Supported variables:* closes the body; the variable buttons are gone, a right click on the
/// format box lists the variables and a pick reports the insert.
#[test]
fn the_add_clipboard_format_form_is_a_card_with_a_variable_menu() {
    use sx_feature_settings::ui::events::{Action, FormatAction};
    let mut h = window("clipboard-formats", Vec2::new(950.0, 900.0));
    // 1. Add opens the form
    h.state_mut().formats.begin_add();
    h.run();
    h.run();
    let at =
        |h: &Harness<'static, Rig>, id: &'static str| h.get_by(move |n| n.author_id() == Some(id)).rect();
    let card = at(&h, "s-set-01a");
    // 2. The card is 520 x 414 and says what it is
    assert!(
        (card.width() - 520.0).abs() <= 1.0 && (card.height() - 414.0).abs() <= 2.0,
        "card {card:?}"
    );
    // Every text of the card is shown
    for text in [
        "Add clipboard format",
        "Customize the text copied from completed uploads.",
        "Description",
        "Format",
        "Right-click to insert a variable.",
    ] {
        assert!(h.query_all_by_label(text).count() >= 1, "{text:?} is not shown");
    }
    // 3. The labels are above their boxes, all 21 px inside the card
    // The field's own label node (the box carries the same accessible name)
    let label = |h: &Harness<'static, Rig>, text: &str| {
        h.get_by_role_and_label(egui::accesskit::Role::Label, text).rect()
    };
    let (description, format) = (label(&h, "Description"), label(&h, "Format"));
    assert!(
        (description.left() - (card.left() + 21.0)).abs() <= 1.5,
        "label {description:?} in {card:?}"
    );
    assert!(
        description.bottom() <= at(&h, "s-format-description").top()
            && format.bottom() <= at(&h, "s-format-text").top(),
        "a label is not above its box"
    );
    // 4. The format box is 4 lines of 18 px (the old frame is 90 px with its padding)
    let area = at(&h, "s-format-text");
    assert!((area.height() - 72.0).abs() <= 2.0, "format box {area:?}");
    // 5. The hint is under the box and the supported variables under the hint
    let hint = label(&h, "Right-click to insert a variable.");
    let supported = h
        .query_by_label_contains("Supported variables:")
        .expect("no supported variables line")
        .rect();
    assert!(
        hint.top() >= area.bottom() && supported.top() >= hint.bottom(),
        "{area:?} {hint:?} {supported:?}"
    );
    // 6. No variable button is drawn; the footer has Cancel and Save
    assert!(
        h.query_by(|n| n.author_id() == Some("s-variable-url")).is_none(),
        "a variable button is drawn"
    );
    // The footer's two answers and the head's close button exist
    for id in ["s-format-cancel", "s-format-save", "s-format-close"] {
        assert!(h.query_by(|n| n.author_id() == Some(id)).is_some(), "no {id}");
    }
    // 7. A right click on the format box lists the variables; picking one reports the insert
    h.get_by(|n| n.author_id() == Some("s-format-text"))
        .click_secondary();
    h.run();
    h.run();
    h.get_by(|n| n.author_id() == Some("s-variable-url")).click();
    h.run();
    assert!(
        h.state()
            .actions
            .contains(&Action::Format(FormatAction::Insert("$url"))),
        "{:?}",
        h.state().actions
    );
}
