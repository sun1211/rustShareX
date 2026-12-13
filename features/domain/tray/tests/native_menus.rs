//! R-19 / S-NEW-05: the macOS menu bar and the Dock menu as the platform is asked to show them.
//!
//! Spec: `docs/design/screens/13-rebuild-only.md` S-NEW-05 ("ShareX (About ShareX, Check for Updates…, Settings… ⌘,, Services ▸,
//! Hide ShareX ⌘H, Hide Others, Show All, Quit ShareX ⌘Q) · File (Upload file… ⌘U, Upload from clipboard ⌘⇧V, Close Window ⌘W) ·
//! Edit (standard) · Capture · Tools · Window (standard) · Help"; Dock: "Capture region, Capture screen, Start/Stop recording,
//! Upload from clipboard, Open history, recent items") and `$TS apps/desktop/test/app-menu-mac.test.ts`.
//! The Edit menu is NOT built, a documented deviation: `docs/adr/0022-app-menus-platform-trait.md` ("Deviation from the spec
//! (S-NEW-05 lists an Edit menu): there is none"). The native menu bar and the Dock menu themselves are not tested here.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashMap;

use sx_contracts::jobs::JobKind;
use sx_feature_tray::TRAY_EN;
use sx_feature_tray::native_menus::{NativeMenus, native_menus};
use sx_menu_model::{
    Capabilities, ExternalLink, LabelArgs, MenuAction, MenuContext, MenuItem, MenuNode, Platform,
    SettingsWindow, Submenu, build_tray_menu,
};
use sx_platform::app_menus::{AppMenuEntry, SubmenuRole};

/// The English text of the keys the main window owns (`menu.capture`, `menu.tools`, `menu.recentItems`, the tray's own rows).
const MAIN_EN: &str = include_str!("../../main-window/i18n/en.ftl");
/// The German text of the tray feature (the generated catalog: only the four strings the original has).
const TRAY_DE: &str = include_str!("../i18n/de.ftl");

/// The `key = value` lines of a Fluent file as a map (comments and blank lines skipped).
fn catalog(text: &str) -> HashMap<String, String> {
    text.lines()
        // A comment or a blank line holds no message
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_once(" = "))
        .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
        .collect()
}

/// A translator over the real catalogs: the first catalog that has the key wins; a missing key shows as `<key>`, so a label
/// nobody translated fails an assertion instead of passing as an empty string.
fn translator(catalogs: Vec<HashMap<String, String>>) -> impl Fn(&str, Option<&LabelArgs>) -> String {
    move |key, _args| {
        // Model keys are `appMenu.about`, the catalogs spell them `appMenu-about`
        let id = key.replace('.', "-");
        catalogs
            .iter()
            .find_map(|c| c.get(&id).cloned())
            .unwrap_or_else(|| format!("<{key}>"))
    }
}

/// English, as the app shows it with the default language.
fn english() -> impl Fn(&str, Option<&LabelArgs>) -> String {
    translator(vec![catalog(TRAY_EN), catalog(MAIN_EN)])
}

/// German where the catalogs have it, English for the rest (the fallback every language has).
fn german() -> impl Fn(&str, Option<&LabelArgs>) -> String {
    translator(vec![catalog(TRAY_DE), catalog(TRAY_EN), catalog(MAIN_EN)])
}

/// A leaf of the tray tree with a job action.
fn job(id: &str, label: &str, kind: JobKind) -> MenuNode {
    MenuNode::Item(MenuItem::new(
        id,
        label,
        MenuAction::Job {
            job: kind,
            main_window: false,
        },
    ))
}

/// A tray tree with one capture row, one tools category (Screen, holding one row) and (when given) a Recent submenu.
fn tray(recent: Option<Vec<MenuNode>>) -> Vec<MenuNode> {
    let mut nodes = vec![
        MenuNode::Submenu(Submenu::new(
            "capture",
            "menu.capture",
            vec![job(
                "job:PrintScreen",
                "menu.capture.PrintScreen",
                JobKind::PrintScreen,
            )],
        )),
        MenuNode::Submenu(Submenu::new(
            "tools",
            "menu.tools",
            vec![MenuNode::Submenu(Submenu::new(
                "tools:screen",
                "menu.tools.screen",
                vec![job(
                    "job:ColorPicker",
                    "menu.tools.ColorPicker",
                    JobKind::ColorPicker,
                )],
            ))],
        )),
    ];
    // The Recent submenu only exists when the tray shows it
    if let Some(items) = recent {
        nodes.push(MenuNode::Submenu(Submenu::new(
            "recent",
            "menu.recentItems",
            items,
        )));
    }
    nodes
}

/// One line per entry, so a whole menu compares against a list written from the spec:
/// `Label` or `Label [shortcut]` for a row, `<Standard>` or `<Standard: Label>` for an OS row, `---` for a line,
/// `Label {Role}` for a submenu.
fn describe(entries: &[AppMenuEntry]) -> Vec<String> {
    entries
        .iter()
        // One arm per kind of entry
        .map(|entry| match entry {
            AppMenuEntry::Item { label, shortcut, .. } => match shortcut {
                Some(keys) => format!("{label} [{keys}]"),
                None => label.clone(),
            },
            AppMenuEntry::Standard { entry, label } => match label {
                Some(text) => format!("<{entry:?}: {text}>"),
                None => format!("<{entry:?}>"),
            },
            AppMenuEntry::Separator => "---".to_owned(),
            AppMenuEntry::Submenu { label, role, .. } => format!("{label} {{{role:?}}}"),
        })
        .collect()
}

/// The rows of a menu without its lines.
fn rows(entries: &[AppMenuEntry]) -> Vec<String> {
    describe(entries).into_iter().filter(|r| r != "---").collect()
}

/// The entries of the top-level menu `label`.
fn menu_of<'a>(menus: &'a NativeMenus, label: &str) -> &'a [AppMenuEntry] {
    menus
        .application
        .iter()
        .find_map(|m| match m {
            AppMenuEntry::Submenu { label: l, items, .. } if l == label => Some(items.as_slice()),
            // A menu with another title, or an entry that is no menu, is not the one asked for
            AppMenuEntry::Submenu { .. } => None,
            AppMenuEntry::Item { .. } | AppMenuEntry::Standard { .. } | AppMenuEntry::Separator => None,
        })
        .unwrap_or_else(|| panic!("no top-level menu {label}"))
}

/// A menu has no line first, last or twice in a row (a line there would be a visible blemish).
fn assert_clean_lines(name: &str, entries: &[AppMenuEntry]) {
    let lines = describe(entries);
    assert_ne!(
        lines.first().map(String::as_str),
        Some("---"),
        "{name} starts with a line"
    );
    assert_ne!(
        lines.last().map(String::as_str),
        Some("---"),
        "{name} ends with a line"
    );
    assert!(
        !lines.windows(2).any(|w| w[0] == "---" && w[1] == "---"),
        "{name} has two lines in a row: {lines:?}"
    );
}

/// Covers: [S-NEW-05][FS-19-12] the menu bar has ShareX, File, Capture, Tools, Window and Help in this order
#[test]
fn the_menu_bar_has_the_spec_menus_in_the_spec_order() {
    let menus = native_menus(&tray(None), &english());
    // 1. Six top-level menus; the spec's seventh (Edit) is the documented deviation of ADR 0022
    let titles: Vec<String> = menus
        .application
        .iter()
        // Each top-level entry must be a menu with a title
        .map(|m| match m {
            AppMenuEntry::Submenu { label, .. } => label.clone(),
            // Any other kind of entry at the top level is a fault of the builder; name each kind so a new one is noticed here
            other @ (AppMenuEntry::Item { .. } | AppMenuEntry::Standard { .. } | AppMenuEntry::Separator) => {
                panic!("a top-level entry that is not a menu: {other:?}")
            }
        })
        .collect();
    assert_eq!(titles, ["ShareX", "File", "Capture", "Tools", "Window", "Help"]);
}

/// Covers: [S-NEW-05][FS-19-12] the ShareX menu: About, Check for Updates…, Settings… ⌘,, Services, Hide, Hide Others, Show All, Quit ⌘Q
#[test]
fn the_sharex_menu_lists_the_spec_rows_with_their_shortcuts() {
    let menus = native_menus(&tray(None), &english());
    let app = menu_of(&menus, "ShareX");
    // 1. The rows in the spec's order. ⌘H, ⌘⌥H and the Services submenu belong to the OS, so those rows carry no shortcut of ours
    assert_eq!(
        rows(app),
        [
            "About ShareX",
            "Check for Updates…",
            "Settings… [CmdOrCtrl+,]",
            "<Services>",
            "<Hide: Hide ShareX>",
            "<HideOthers>",
            "<ShowAll>",
            "Quit ShareX [CmdOrCtrl+Q]",
        ]
    );
    // 2. Lines separate the groups but never lead, trail or double up
    assert_clean_lines("the ShareX menu", app);
    // 3. Quit is the last row: nothing follows it
    assert_eq!(
        describe(app).last().map(String::as_str),
        Some("Quit ShareX [CmdOrCtrl+Q]")
    );
}

/// Covers: [S-NEW-05][FS-19-12] the File menu: Upload file… ⌘U, Upload from clipboard ⌘⇧V, Close Window
#[test]
fn the_file_menu_lists_both_uploads_with_shortcuts_and_the_os_close_window() {
    let menus = native_menus(&tray(None), &english());
    let file = menu_of(&menus, "File");
    assert_eq!(
        rows(file),
        [
            "Upload file… [CmdOrCtrl+U]",
            "Upload from clipboard [CmdOrCtrl+Shift+V]",
            "<CloseWindow>",
        ]
    );
    assert_clean_lines("the File menu", file);
}

/// Covers: [S-NEW-05][FS-19-12] Capture and Tools are the tray's own submenus; Window is the OS's; Help lists the docs and the issue tracker
#[test]
fn capture_and_tools_are_the_tray_submenus_window_is_standard_and_help_has_two_links() {
    let tray_tree = tray(None);
    let menus = native_menus(&tray_tree, &english());
    // 1. Capture and Tools hold exactly the rows of the tray's submenus, in order, translated
    assert_eq!(rows(menu_of(&menus, "Capture")), ["Capture entire screen"]);
    assert_eq!(rows(menu_of(&menus, "Tools")), ["Screen {Plain}"]);
    // 2. Window is the OS's window menu: it lists the open windows and has Minimize, Zoom and Bring All to Front
    let window = menus
        .application
        .iter()
        // The menu titled Window, with its role and its rows
        .find_map(|m| match m {
            AppMenuEntry::Submenu {
                label, role, items, ..
            } if label == "Window" => Some((*role, items.clone())),
            // A menu with another title, or an entry that is no menu, is not the Window menu
            AppMenuEntry::Submenu { .. } => None,
            AppMenuEntry::Item { .. } | AppMenuEntry::Standard { .. } | AppMenuEntry::Separator => None,
        })
        .expect("a Window menu");
    assert_eq!(window.0, SubmenuRole::Windows);
    assert_eq!(rows(&window.1), ["<Minimize>", "<Zoom>", "<BringAllToFront>"]);
    // 3. Help carries the OS's search field and two rows
    let help_role = menus
        .application
        .iter()
        // The menu titled Help, with its role
        .find_map(|m| match m {
            AppMenuEntry::Submenu { label, role, .. } if label == "Help" => Some(*role),
            // A menu with another title, or an entry that is no menu, is not the Help menu
            AppMenuEntry::Submenu { .. } => None,
            AppMenuEntry::Item { .. } | AppMenuEntry::Standard { .. } | AppMenuEntry::Separator => None,
        })
        .expect("a Help menu");
    assert_eq!(help_role, SubmenuRole::Help);
    assert_eq!(
        rows(menu_of(&menus, "Help")),
        ["Documentation", "Report an issue"]
    );
}

/// Covers: [S-NEW-05][FS-19-12] there is no Edit menu and no Cut, Copy or Paste row anywhere: ADR 0022 (documented deviation)
/// The spec lists "Edit (standard)"; `docs/adr/0022-app-menus-platform-trait.md` says why it is not built: a row on ⌘C or ⌘V would
/// take the key press before the text fields see it, so copy and paste would stop working in the app.
#[test]
fn there_is_no_edit_menu_and_no_clipboard_row_see_adr_0022() {
    let menus = native_menus(
        &tray(Some(vec![job("recent:0", "a.png", JobKind::PrintScreen)])),
        &english(),
    );
    // 1. No top-level menu named Edit (in English, and in German where it would be "Bearbeiten")
    for entry in &menus.application {
        // Only menus have a title to compare
        if let AppMenuEntry::Submenu { label, .. } = entry {
            assert_ne!(label, "Edit", "an Edit menu exists; ADR 0022 says there is none");
            assert_ne!(label, "Bearbeiten");
        }
    }
    // 2. No OS clipboard or undo row in any menu, at any depth, and none in the Dock menu
    let all = [menus.application.as_slice(), menus.dock.as_slice()].concat();
    let text = format!("{:?}", describe_all(&all));
    // Each OS row that belongs to an Edit menu
    for banned in ["Undo", "Redo", "Cut", "Copy", "Paste", "SelectAll"] {
        assert!(
            !text.contains(&format!("<{banned}")),
            "the {banned} row exists; ADR 0022 says there is no Edit menu"
        );
    }
}

/// Every entry at every depth, described.
fn describe_all(entries: &[AppMenuEntry]) -> Vec<String> {
    let mut out = describe(entries);
    // Descend into each submenu
    for entry in entries {
        // Only a submenu has rows below it
        if let AppMenuEntry::Submenu { items, .. } = entry {
            out.extend(describe_all(items));
        }
    }
    out
}

/// Covers: [S-NEW-05][FS-19-12] a changed language changes the labels (German where the catalog has it, English for the rest)
#[test]
fn a_changed_language_changes_the_labels() {
    let before = native_menus(&tray(None), &english());
    let after = native_menus(&tray(None), &german());
    // 1. The menu titles that the German catalog translates change; the others keep their English text (the fallback)
    let titles = |m: &NativeMenus| -> Vec<String> {
        m.application
            .iter()
            // The title of each menu; a top-level entry that is not a menu has none
            .filter_map(|e| match e {
                AppMenuEntry::Submenu { label, .. } => Some(label.clone()),
                // Rows and lines have no title
                AppMenuEntry::Item { .. } | AppMenuEntry::Standard { .. } | AppMenuEntry::Separator => None,
            })
            .collect()
    };
    assert_eq!(
        titles(&before),
        ["ShareX", "File", "Capture", "Tools", "Window", "Help"]
    );
    assert_eq!(
        titles(&after),
        ["ShareX", "Datei", "Capture", "Tools", "Window", "Hilfe"]
    );
    // 2. A row inside a menu changes too, and its shortcut stays
    assert_eq!(
        rows(menu_of(&after, "Datei"))[1],
        "Aus Zwischenablage hochladen [CmdOrCtrl+Shift+V]"
    );
    // 3. The Dock menu follows the language as well
    assert_eq!(rows(&before.dock)[0], "Capture region");
    assert_eq!(rows(&after.dock)[0], "Bereich aufnehmen");
    // 4. The ids (what a click sends back) do not depend on the language
    let mut ids_before: Vec<&String> = before.actions.keys().collect();
    let mut ids_after: Vec<&String> = after.actions.keys().collect();
    ids_before.sort();
    ids_after.sort();
    assert_eq!(ids_before, ids_after);
}

/// Covers: [S-NEW-05][FS-19-12] the Dock menu has the five commands in the spec's order
#[test]
fn the_dock_menu_lists_the_five_spec_commands() {
    let menus = native_menus(&tray(None), &english());
    // The labels are the spec's: "Capture region, Capture screen, Start/Stop recording, Upload from clipboard, Open history"
    assert_eq!(
        rows(&menus.dock),
        [
            "Capture region",
            "Capture screen",
            "Start/Stop recording",
            "Upload from clipboard",
            "Open history",
        ]
    );
    // None of them carries a shortcut (a Dock menu has none) and no line leads or trails
    assert_clean_lines("the Dock menu", &menus.dock);
}

/// A tray tree as the real builder makes it: `recent` names at the tray's setting `show`.
fn built_tray(show: bool, recent: &[&str]) -> Vec<MenuNode> {
    let mut ctx = MenuContext::new(Platform::Macos, Capabilities::default());
    ctx.show_recent = show;
    ctx.recent = recent.iter().map(|s| (*s).to_owned()).collect();
    build_tray_menu(&ctx)
}

/// Covers: [S-NEW-05][FS-19-12] Recent appears in the Dock menu only when the tray shows it and has at least one item
#[test]
fn recent_items_are_in_the_dock_menu_only_when_the_tray_shows_them_and_there_is_one() {
    // 1. The setting on and one item: five commands (their text is the previous test's business), a line, the Recent items submenu
    let shown = native_menus(&built_tray(true, &["shot.png"]), &english());
    let lines = describe(&shown.dock);
    assert_eq!(lines.len(), 7, "{lines:?}");
    assert_eq!(lines[5..], ["---", "Recent items {Plain}"]);
    // 2. The setting on but nothing recent: no Recent entry
    assert_eq!(
        rows(&native_menus(&built_tray(true, &[]), &english()).dock).len(),
        5
    );
    // 3. The setting off with items: no Recent entry
    assert_eq!(
        rows(&native_menus(&built_tray(false, &["shot.png"]), &english()).dock).len(),
        5
    );
    // 4. The setting off and nothing recent: no Recent entry
    assert_eq!(
        rows(&native_menus(&built_tray(false, &[]), &english()).dock).len(),
        5
    );
}

/// Covers: [S-NEW-05][FS-19-12] a chosen row id resolves to the action the spec gives it
#[test]
fn every_row_id_resolves_to_its_spec_action() {
    let menus = native_menus(&tray(None), &english());
    let job_of = |kind: JobKind| MenuAction::Job {
        job: kind,
        main_window: false,
    };
    // 1. The ShareX menu
    assert_eq!(menus.action_of("app:about"), Some(&MenuAction::ShowAbout));
    assert_eq!(menus.action_of("app:updates"), Some(&MenuAction::CheckForUpdates));
    assert_eq!(
        menus.action_of("app:settings"),
        Some(&MenuAction::OpenWindow {
            window: SettingsWindow::ApplicationSettings,
            workflow: None
        })
    );
    // Quit goes through the exit action, so the close sequence runs (flow 01 §6)
    assert_eq!(menus.action_of("app:quit"), Some(&MenuAction::Exit));
    // 2. The File menu: the two uploads
    assert_eq!(menus.action_of("file:upload"), Some(&job_of(JobKind::FileUpload)));
    assert_eq!(
        menus.action_of("file:clipboard"),
        Some(&job_of(JobKind::ClipboardUpload))
    );
    // 3. Help: the two links
    assert_eq!(
        menus.action_of("help:docs"),
        Some(&MenuAction::OpenLink {
            link: ExternalLink::Docs
        })
    );
    assert_eq!(
        menus.action_of("help:issues"),
        Some(&MenuAction::OpenLink {
            link: ExternalLink::Issues
        })
    );
    // 4. The OS's rows and the submenus have no action of ours
    assert_eq!(menus.action_of("app"), None);
    assert_eq!(menus.action_of("no-such-row"), None);
    // 5. The Dock's five commands run the jobs of the spec, in order: the ids are in the Dock menu in this order
    let dock_ids = sx_platform::app_menus::clickable_ids(&menus.dock);
    let jobs: Vec<MenuAction> = dock_ids
        .iter()
        .map(|id| menus.action_of(id).cloned().expect("a Dock row has an action"))
        .collect();
    assert_eq!(
        jobs,
        [
            job_of(JobKind::RectangleRegion),
            job_of(JobKind::PrintScreen),
            job_of(JobKind::ScreenRecorder),
            job_of(JobKind::ClipboardUpload),
            job_of(JobKind::OpenHistory),
        ]
    );
}

/// Covers: [S-NEW-05][FS-19-12] the ids of one menu are all different and no row has an empty id (the platform refuses such a menu)
#[test]
fn the_menus_are_accepted_by_the_platform_checks() {
    let menus = native_menus(&built_tray(true, &["shot.png"]), &english());
    // 1. The platform refuses an empty or duplicate id; both menus pass
    sx_platform::app_menus::check_entries(&menus.application).expect("the menu bar");
    sx_platform::app_menus::check_entries(&menus.dock).expect("the Dock menu");
}
