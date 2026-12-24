//! Ported from: `$TS packages/core/test/app-menu/{app-menu,main-window,upload-menu}.test.ts` (menu trees).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_contracts::capabilities::{PlatformFeature as P, SupportLevel};
use sx_contracts::flags::{AfterCaptureTasks, AfterUploadTasks};
use sx_contracts::jobs::JobKind;
use sx_menu_model::{
    CAPTURE_JOBS, Capabilities, CaptureWindow, DestinationItem, DestinationList, DisabledReason, ExtraTool,
    LabelArgs, MenuAction, MenuContext, MenuItem, MenuNode, Monitor, Platform, SettingsWindow,
    TOOL_CATEGORIES, ToolId, WorkflowEntry, build_main_menu, build_tools_menu, build_tray_menu,
    flatten_items, is_tool_hidden, tool_of_item_id, truncate_title, with_tool_visibility,
};

/// Every feature the TS test context lists as full.
fn caps() -> Capabilities {
    Capabilities::from_pairs(&[
        (P::CaptureDisplays, SupportLevel::Full),
        (P::CaptureRegionOverlay, SupportLevel::Full),
        (P::CaptureWindow, SupportLevel::Full),
        (P::WindowsDetect, SupportLevel::Full),
        (P::UploadHttp, SupportLevel::Full),
        (P::RecordVideo, SupportLevel::Full),
        (P::RecordGif, SupportLevel::Full),
        (P::CaptureScrolling, SupportLevel::Full),
        (P::CaptureAuto, SupportLevel::Full),
        (P::Ffmpeg, SupportLevel::Full),
    ])
}

/// The TS `context()` helper.
fn context() -> MenuContext {
    // Start from the defaults, then add the fixtures
    let mut ctx = MenuContext::new(Platform::Windows, caps());
    ctx.workflows = vec![WorkflowEntry {
        index: 0,
        label: "Region to Imgur".into(),
        edited: false,
        hotkey: None,
    }];
    ctx.after_capture = AfterCaptureTasks::SAVE_IMAGE_TO_FILE;
    ctx.after_upload = AfterUploadTasks::COPY_URL_TO_CLIPBOARD;
    ctx.destinations = vec![DestinationList {
        category: "image".into(),
        label: "menu.destinations.image".into(),
        items: vec![
            DestinationItem {
                id: "imgur".into(),
                label: "Imgur".into(),
                selected: true,
            },
            DestinationItem {
                id: "ftp".into(),
                label: "FTP".into(),
                selected: false,
            },
        ],
    }];
    ctx.recent = vec!["a.png".into(), "b.png".into()];
    ctx.show_recent = true;
    ctx
}

fn ids(nodes: &[MenuNode]) -> Vec<String> {
    nodes.iter().map(|n| n.id().to_owned()).collect()
}

fn find<'a>(nodes: &'a [MenuNode], id: &str) -> &'a MenuNode {
    nodes
        .iter()
        .find(|n| n.id() == id)
        .unwrap_or_else(|| panic!("no node {id}"))
}

fn items_of<'a>(nodes: &'a [MenuNode], id: &str) -> &'a [MenuNode] {
    &find(nodes, id).as_submenu().unwrap().items
}

fn item<'a>(nodes: &'a [MenuNode], id: &str) -> &'a MenuItem {
    flatten_items(nodes)
        .into_iter()
        .find(|i| i.id == id)
        .unwrap_or_else(|| panic!("no item {id}"))
}

/// Covers: [F-UI-12][FS-19-01]
#[test]
fn tray_menu_lists_the_entries_of_s_shell_04_in_order() {
    // Ported: "lists the entries of S-SHELL-04 in order" (Windows, not elevated: Restart as administrator present)
    assert_eq!(
        ids(&build_tray_menu(&context())),
        [
            "capture",
            "upload",
            "workflows",
            "tools",
            "sep-1",
            "after-capture",
            "after-upload",
            "destinations",
            "sep-2",
            "window:application-settings",
            "window:task-settings",
            "window:hotkey-settings",
            "toggle-hotkeys",
            "sep-3",
            "window:destination-settings",
            "window:custom-uploader-settings",
            "sep-4",
            "job:OpenScreenshotsFolder",
            "job:OpenHistory",
            "job:OpenImageHistory",
            "sep-5",
            "restart-admin",
            "recent",
            "actions-toolbar",
            "show-main",
            "sep-6",
            "exit",
        ]
    );
}

/// Covers: [F-APP-19]
#[test]
fn restart_as_administrator_is_windows_only_and_recent_items_follow_the_setting() {
    // Ported: "Restart as administrator is Windows only and hidden when already elevated; Recent items only when enabled"
    let mut mac = context();
    mac.platform = Platform::Macos;
    let mut elevated = context();
    elevated.elevated = true;
    let mut no_recent = context();
    no_recent.show_recent = false;
    let has = |ctx: &MenuContext, id: &str| ids(&build_tray_menu(ctx)).iter().any(|i| i == id);
    assert_eq!(
        [
            has(&mac, "restart-admin"),
            has(&elevated, "restart-admin"),
            has(&no_recent, "recent")
        ],
        [false, false, false]
    );
}

/// Covers: [F-UI-12]
#[test]
fn the_hotkeys_entry_flips_between_disable_and_enable() {
    // Ported: "the hotkeys entry flips between Disable and Enable"
    let label = |disabled: bool| {
        let mut ctx = context();
        ctx.hotkeys_disabled = disabled;
        item(&build_tray_menu(&ctx), "toggle-hotkeys").label.clone()
    };
    assert_eq!(
        [label(false), label(true)],
        ["menu.disableHotkeys", "menu.enableHotkeys"]
    );
}

/// Covers: [F-UI-02]
#[test]
fn capture_menu_disables_platform_gaps_with_the_missing_feature() {
    // Ported: "capture menu: every job, auto-expand follows the setting, platform gaps are disabled with the missing feature"
    let mut ctx = context();
    ctx.auto_expand_capture = true;
    ctx.capabilities = Capabilities::from_pairs(&[
        (P::CaptureDisplays, SupportLevel::Full),
        (P::CaptureRegionOverlay, SupportLevel::Full),
    ]);
    let tray = build_tray_menu(&ctx);
    let menu = find(&tray, "capture").as_submenu().unwrap();
    assert!(menu.expanded);
    let reason = |id: &str| item(&menu.items, id).disabled_reason;
    // Fullscreen works; recording, scrolling and auto capture lack their features but stay listed
    assert_eq!(
        [
            reason("job:PrintScreen"),
            reason("job:ScreenRecorder"),
            reason("job:ScrollingCapture"),
            reason("job:AutoCapture")
        ],
        [
            None,
            Some(DisabledReason::Missing(P::RecordVideo)),
            Some(DisabledReason::Missing(P::CaptureScrolling)),
            Some(DisabledReason::Missing(P::CaptureAuto)),
        ]
    );
    // Window ▸ is disabled without window capture
    assert!(find(&menu.items, "capture:window").as_submenu().unwrap().disabled);
}

/// Covers: [F-UI-02][FS-19-01]
#[test]
fn capture_menu_is_the_same_for_main_window_and_tray() {
    // Ported: "capture menu is the original's for main window and tray: Window ▸, Monitor ▸, jobs, Show cursor, Screenshot delay ▸"
    let long = "x".repeat(60);
    let mut ctx = context();
    ctx.capture_windows = vec![
        CaptureWindow {
            id: "a".into(),
            title: "Notes".into(),
        },
        CaptureWindow {
            id: "b".into(),
            title: long,
        },
    ];
    ctx.monitors = vec![
        Monitor {
            width: 1920,
            height: 1080,
        },
        Monitor {
            width: 1280,
            height: 1024,
        },
    ];
    ctx.screenshot_delay = Some(2.0);
    ctx.show_cursor = Some(true);
    let tray_menu = build_tray_menu(&ctx);
    let main_menu = build_main_menu(&ctx);
    let tray = items_of(&tray_menu, "capture");
    let main = items_of(&main_menu, "capture");
    assert_eq!(
        ids(tray),
        [
            "job:PrintScreen",
            "capture:window",
            "capture:monitor",
            "job:RectangleRegion",
            "job:LastRegion",
            "job:ScreenRecorder",
            "job:ScreenRecorderGIF",
            "job:StudioRecording",
            "job:ScrollingCapture",
            "job:AutoCapture",
            "capture-options",
            "capture:show-cursor",
            "capture:delay",
        ]
    );
    assert_eq!(ids(main), ids(tray));
    // Titles longer than 50 characters end with "..." within the limit; monitors read "n. WxH"
    let long_window = item(tray, "capture:window:1");
    assert_eq!(long_window.label, format!("{}...", "x".repeat(47)));
    assert_eq!(
        long_window.action,
        MenuAction::CaptureWindow {
            window_id: "b".into()
        }
    );
    let second = item(tray, "capture:monitor:1");
    assert_eq!(second.label, "2. 1280x1024");
    assert_eq!(second.action, MenuAction::CaptureMonitor { index: 1 });
    // The delay header carries the current value; the 2 s radio and Show cursor are checked
    let delay = find(tray, "capture:delay").as_submenu().unwrap();
    assert_eq!(delay.args, Some(LabelArgs::Seconds(2.0)));
    assert_eq!(item(tray, "capture:delay:2").checked, Some(true));
    assert_eq!(item(tray, "capture:delay:0").checked, Some(false));
    assert_eq!(item(tray, "capture:show-cursor").checked, Some(true));
    assert_eq!(item(tray, "job:PrintScreen").label, "menu.capture.PrintScreen");
}

/// Covers: [F-UI-02][FS-19-01]
#[test]
fn no_visible_window_leaves_a_disabled_placeholder() {
    // Ported: "no visible window: Window ▸ holds a disabled \"No windows found\"; truncateTitle keeps short titles"
    let tray = build_tray_menu(&context());
    let window = find(items_of(&tray, "capture"), "capture:window")
        .as_submenu()
        .unwrap();
    assert_eq!(window.items.len(), 1);
    let placeholder = window.items[0].as_item().unwrap();
    assert_eq!(placeholder.id, "capture:window:none");
    assert_eq!(placeholder.label, "menu.capture.noWindows");
    assert!(placeholder.disabled);
    assert_eq!(truncate_title("short", 50), "short");
}

/// Covers: [FS-19-01]
#[test]
fn workflows_mark_edited_ones_and_only_the_main_menu_adds_the_hotkey_entry() {
    // Ported: "workflows: \"*\" for edited ones, the hotkey after four spaces; the main menu adds the hotkey settings entry"
    let mut ctx = context();
    ctx.workflows = vec![
        WorkflowEntry {
            index: 0,
            label: "Region".into(),
            edited: true,
            hotkey: Some("Ctrl+PrintScreen".into()),
        },
        WorkflowEntry {
            index: 2,
            label: "Fullscreen".into(),
            edited: false,
            hotkey: None,
        },
    ];
    let tray_menu = build_tray_menu(&ctx);
    let main_menu = build_main_menu(&ctx);
    let tray = items_of(&tray_menu, "workflows");
    let main = items_of(&main_menu, "workflows");
    let labels: Vec<String> = flatten_items(tray).iter().map(|i| i.label.clone()).collect();
    assert_eq!(labels, ["Region*    Ctrl+PrintScreen", "Fullscreen"]);
    assert_eq!(
        ids(main),
        ["workflow:0", "workflow:2", "workflows-sep", "workflows:add"]
    );
    // With no workflows the separator disappears
    let mut empty = context();
    empty.workflows.clear();
    let empty_menu = build_main_menu(&empty);
    let entry = items_of(&empty_menu, "workflows");
    assert_eq!(ids(entry), ["workflows:add"]);
    assert_eq!(
        entry[0].as_item().unwrap().action,
        MenuAction::OpenWindow {
            window: SettingsWindow::HotkeySettings,
            workflow: None
        }
    );
}

/// Covers: [FS-19-01]
#[test]
fn a_hotkey_of_none_or_empty_is_not_appended() {
    // Edge: the literal "None" and "" both mean no hotkey
    let mut ctx = context();
    ctx.workflows = vec![
        WorkflowEntry {
            index: 0,
            label: "A".into(),
            edited: false,
            hotkey: Some("None".into()),
        },
        WorkflowEntry {
            index: 1,
            label: "B".into(),
            edited: false,
            hotkey: Some(String::new()),
        },
    ];
    let tray = build_tray_menu(&ctx);
    let labels: Vec<String> = flatten_items(items_of(&tray, "workflows"))
        .iter()
        .map(|i| i.label.clone())
        .collect();
    assert_eq!(labels, ["A", "B"]);
}

/// Covers: [F-UI-05][FS-19-01]
#[test]
fn add_image_effects_is_followed_by_the_preset_radio_list() {
    // Ported: "Add image effects is followed by the preset radio list, or a disabled placeholder without presets"
    let presets = |ctx: &MenuContext| {
        let tray = build_tray_menu(ctx);
        find(items_of(&tray, "after-capture"), "after-capture:presets")
            .as_submenu()
            .unwrap()
            .items
            .clone()
    };
    let mut listed_ctx = context();
    listed_ctx.image_effect_presets = vec!["Shadow".into(), "Border".into()];
    listed_ctx.selected_image_effect_preset = Some(1);
    let listed = presets(&listed_ctx);
    let checked: Vec<Option<bool>> = listed.iter().map(|n| n.as_item().unwrap().checked).collect();
    assert_eq!(checked, [Some(false), Some(true)]);
    assert_eq!(
        listed[1].as_item().unwrap().action,
        MenuAction::SetImageEffectPreset { index: 1 }
    );
    // Without presets: one disabled placeholder
    let none = presets(&context());
    let placeholder = none[0].as_item().unwrap();
    assert!(placeholder.disabled);
    assert_eq!(placeholder.label, "menu.noImageEffectPresets");
}

/// Covers: [F-UI-07][FS-10-12][FS-19-01]
#[test]
fn debug_test_uploads_are_disabled_while_uploads_are_disabled() {
    // Ported: "Debug test uploads are disabled while uploads are disabled; Show debug log stays"
    let mut ctx = context();
    ctx.upload_disabled = true;
    let main = build_main_menu(&ctx);
    let disabled: Vec<bool> = flatten_items(items_of(&main, "debug"))
        .iter()
        .map(|i| i.disabled)
        .collect();
    assert_eq!(disabled, [false, true, true, true, true, true]);
}

/// Covers: [F-UI-03][FS-19-09]
#[test]
fn upload_disabled_greys_the_upload_entries_and_hides_upload_flags() {
    // Ported: "upload disabled: Upload, After upload tasks, Destinations, ... are disabled; upload-related after-capture flags are hidden"
    let mut ctx = context();
    ctx.upload_disabled = true;
    let menu = build_tray_menu(&ctx);
    // The disabled flag of an item or submenu
    let state = |id: &str| match find(&menu, id) {
        MenuNode::Item(i) => i.disabled,
        MenuNode::Submenu(s) => s.disabled,
        MenuNode::Separator { .. } => false,
    };
    assert_eq!(
        [
            state("upload"),
            state("after-upload"),
            state("destinations"),
            state("window:destination-settings"),
            state("window:custom-uploader-settings"),
            state("capture"),
        ],
        [true, true, true, true, true, false]
    );
    let flags: Vec<String> = flatten_items(items_of(&menu, "after-capture"))
        .iter()
        .map(|i| i.id.clone())
        .collect();
    assert!(!flags.contains(&"after-capture:UploadImageToHost".to_owned()));
    assert!(!flags.contains(&"after-capture:ShowBeforeUploadWindow".to_owned()));
    assert!(flags.contains(&"after-capture:SaveImageToFile".to_owned()));
    // The upload jobs inside the Upload submenu carry the policy as their reason
    assert!(
        flatten_items(items_of(&menu, "upload"))
            .iter()
            .all(|i| i.disabled_reason == Some(DisabledReason::UploadDisabled))
    );
}

/// Covers: [F-UI-05][F-UI-06]
#[test]
fn flags_destinations_workflows_and_recent_items_carry_state_and_actions() {
    // Ported: "after capture / upload flags show their checked state; destinations are radio lists; ..."
    let menu = build_tray_menu(&context());
    let get = |id: &str| item(&menu, id);
    assert_eq!(get("after-capture:SaveImageToFile").checked, Some(true));
    assert_eq!(get("after-capture:CopyImageToClipboard").checked, Some(false));
    assert_eq!(get("after-upload:CopyURLToClipboard").checked, Some(true));
    assert_eq!(
        (
            get("destination:image:imgur").checked,
            get("destination:image:imgur").radio
        ),
        (Some(true), true)
    );
    assert_eq!(get("destination:image:ftp").checked, Some(false));
    assert_eq!(get("workflow:0").action, MenuAction::Workflow { index: 0 });
    assert_eq!(
        get("recent:1:copy").action,
        MenuAction::Recent {
            index: 1,
            open: false
        }
    );
    assert_eq!(
        get("recent:1:open").action,
        MenuAction::Recent { index: 1, open: true }
    );
}

/// Covers: [F-UI-06]
#[test]
fn recent_items_are_disabled_when_empty() {
    // Ported: "recent items are disabled when empty"
    let mut ctx = context();
    ctx.recent.clear();
    let menu = build_tray_menu(&ctx);
    assert!(find(&menu, "recent").as_submenu().unwrap().disabled);
}

/// Covers: [F-UI-12][FS-19-02][F-UI-04]
#[test]
fn tools_menu_has_five_categories_and_the_window_only_tools() {
    // Ported: "has the five categories with the original tools, including the window-only tools"
    let tools = build_tools_menu(&context(), false);
    let categories = tools.as_submenu().unwrap();
    assert_eq!(
        ids(&categories.items),
        [
            "tools:screen",
            "tools:images",
            "tools:video",
            "tools:data",
            "tools:system"
        ]
    );
    assert_eq!(TOOL_CATEGORIES.iter().map(|c| c.tools.len()).sum::<usize>(), 36);
    let all = flatten_items(&categories.items);
    let remote = all.iter().find(|i| i.id == "tool:RemoteStorageBrowser").unwrap();
    assert_eq!(
        remote.action,
        MenuAction::OpenTool {
            tool: ExtraTool::RemoteStorageBrowser
        }
    );
}

/// Covers: [F-UI-04]
#[test]
fn original_hidden_tool_ids_hide_tools_and_the_main_window_keeps_them_marked() {
    // Ported: "original HiddenTools ids hide tools too; the main window keeps them marked for edit mode"
    let mut ctx = context();
    ctx.hidden_tools = vec![
        "MainMenuBuilder_PinToScreenDialog".into(),
        "MainMenuBuilder_VideoPlayer".into(),
    ];
    let tray = build_tools_menu(&ctx, false);
    let tray_ids: Vec<String> = flatten_items(&tray.as_submenu().unwrap().items)
        .iter()
        .map(|i| i.id.clone())
        .collect();
    assert!(!tray_ids.contains(&"job:PinToScreen".to_owned()));
    assert!(!tray_ids.contains(&"tool:VideoPlayer".to_owned()));
    let main = build_tools_menu(&ctx, true);
    let marked: Vec<String> = flatten_items(&main.as_submenu().unwrap().items)
        .iter()
        .filter(|i| i.hidden)
        .map(|i| i.id.clone())
        .collect();
    assert_eq!(marked, ["job:PinToScreen", "tool:VideoPlayer"]);
}

/// Covers: [F-UI-04]
#[test]
fn tool_visibility_writes_the_original_id_and_removes_every_alias_on_show() {
    // Ported: "withToolVisibility writes the original id and removes every alias on show; toolOfItemId reads item ids"
    let hash = ToolId::Job(JobKind::HashCheck);
    let ruler = ToolId::Job(JobKind::Ruler);
    let hidden = with_tool_visibility(&["Ruler".to_owned()], hash, false);
    assert_eq!(hidden, ["Ruler", "MainMenuBuilder_HashChecker"]);
    let mut with_alias = hidden.clone();
    with_alias.push("hashcheck".into());
    assert_eq!(with_tool_visibility(&with_alias, hash, true), ["Ruler"]);
    assert_eq!(
        with_tool_visibility(&hidden, ruler, true),
        ["MainMenuBuilder_HashChecker"]
    );
    assert_eq!(tool_of_item_id("job:HashCheck"), Some(hash));
    assert_eq!(
        tool_of_item_id("tool:VideoPlayer"),
        Some(ToolId::Extra(ExtraTool::VideoPlayer))
    );
    assert_eq!(tool_of_item_id("job:Nope"), None);
    assert!(is_tool_hidden(&hidden, hash));
}

/// Covers: [F-UI-04]
#[test]
fn hidden_tools_disappear_case_insensitively_and_an_emptied_category_goes_away() {
    // Ported: "hidden tools disappear (case-insensitive) and an emptied category goes away"
    let mut ctx = context();
    ctx.hidden_tools = [
        "imageresizer",
        "ColorPicker",
        "MouseHighlighter",
        "PinToScreen",
        "Ruler",
        "ScreenColorPicker",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    let tools = build_tools_menu(&ctx, false);
    let menu = tools.as_submenu().unwrap();
    let all: Vec<String> = flatten_items(&menu.items).iter().map(|i| i.id.clone()).collect();
    assert!(!all.contains(&"job:ImageResizer".to_owned()));
    assert!(all.contains(&"job:ImageEditor".to_owned()));
    assert!(!ids(&menu.items).contains(&"tools:screen".to_owned()));
}

/// Covers: [F-UI-01][S-SHELL-02]
#[test]
fn main_menu_lists_the_entries_in_the_order_of_the_design() {
    // Ported: "lists the entries in the order of the design, with the debug submenu and links last"
    assert_eq!(
        ids(&build_main_menu(&context())),
        [
            "capture",
            "upload",
            "workflows",
            "tools",
            "main-sep-1",
            "after-capture",
            "after-upload",
            "destinations",
            "main-sep-2",
            "window:application-settings",
            "window:task-settings",
            "window:hotkey-settings",
            "window:destination-settings",
            "window:custom-uploader-settings",
            "main-sep-3",
            "job:OpenScreenshotsFolder",
            "job:OpenHistory",
            "job:OpenImageHistory",
            "debug",
            "about",
        ]
    );
}

/// Covers: [F-UI-02]
#[test]
fn capture_menu_ends_with_show_cursor_and_the_delay_radios() {
    // Ported: "the Capture menu ends with Show cursor and a radio list of delays marking the current one"
    let mut ctx = context();
    ctx.show_cursor = Some(true);
    ctx.screenshot_delay = Some(2.0);
    let main = build_main_menu(&ctx);
    let capture = items_of(&main, "capture");
    assert_eq!(item(capture, "capture:show-cursor").checked, Some(true));
    let radios = &find(capture, "capture:delay").as_submenu().unwrap().items;
    let marks: Vec<(String, Option<bool>)> = radios
        .iter()
        .map(|n| (n.id().to_owned(), n.as_item().unwrap().checked))
        .collect();
    let expected: Vec<(String, Option<bool>)> = (0..=5)
        .map(|s| (format!("capture:delay:{s}"), Some(s == 2)))
        .collect();
    assert_eq!(marks, expected);
    assert_eq!(
        item(radios, "capture:delay:4").action,
        MenuAction::SetScreenshotDelay { seconds: 4.0 }
    );
}

/// Covers: [FS-19-09]
#[test]
fn upload_disabled_greys_the_upload_entries_in_the_main_menu_as_in_the_tray() {
    // Ported: "upload-disabled greys the upload entries as in the tray"
    let mut ctx = context();
    ctx.upload_disabled = true;
    let nodes = build_main_menu(&ctx);
    assert!(find(&nodes, "upload").as_submenu().unwrap().disabled);
    assert!(item(&nodes, "window:destination-settings").disabled);
}

/// Covers: [F-UI-02]
#[test]
fn without_the_optional_capture_options_cursor_is_off_and_delay_is_zero() {
    // Ported: "without the optional capture options the checkbox is off and the 0 s delay is selected"
    let main = build_main_menu(&context());
    let capture = items_of(&main, "capture");
    assert_eq!(item(capture, "capture:show-cursor").checked, Some(false));
    let checked: Vec<String> = flatten_items(capture)
        .iter()
        .filter(|i| i.checked == Some(true) && i.id.starts_with("capture:delay:"))
        .map(|i| i.id.clone())
        .collect();
    assert_eq!(checked, ["capture:delay:0"]);
}

/// Covers: [F-UP-07][F-UP-11]
#[test]
fn the_clipboard_upload_entry_runs_as_the_main_window_variant() {
    // Ported: "main window and tray run ClipboardUpload as the main window variant; other uploads are plain jobs"
    for nodes in [build_main_menu(&context()), build_tray_menu(&context())] {
        let upload = items_of(&nodes, "upload");
        assert_eq!(
            item(upload, "job:ClipboardUpload").action,
            MenuAction::Job {
                job: JobKind::ClipboardUpload,
                main_window: true
            }
        );
        // The file upload entry has no variant
        assert_eq!(
            item(upload, "job:FileUpload").action,
            MenuAction::Job {
                job: JobKind::FileUpload,
                main_window: false
            }
        );
    }
}

/// Covers: [F-UI-03]
#[test]
fn truncate_title_cuts_at_the_limit_and_counts_characters() {
    // Edge: exactly 50 stays, 51 is cut to 47 + "...", multi-byte characters are not split
    assert_eq!(truncate_title(&"a".repeat(50), 50), "a".repeat(50));
    assert_eq!(
        truncate_title(&"a".repeat(51), 50),
        format!("{}...", "a".repeat(47))
    );
    assert_eq!(
        truncate_title(&"é".repeat(60), 50),
        format!("{}...", "é".repeat(47))
    );
    assert_eq!(truncate_title("", 50), "");
}

/// Covers: [F-UI-03]
#[test]
fn a_job_the_platform_cannot_do_stays_listed_and_policy_wins_as_the_reason() {
    // Edge: upload policy beats a missing feature as the disabled reason
    let mut ctx = context();
    ctx.upload_disabled = true;
    ctx.capabilities = Capabilities::from_pairs(&[]);
    let nodes = build_tray_menu(&ctx);
    let upload = items_of(&nodes, "upload");
    assert_eq!(
        item(upload, "job:FileUpload").disabled_reason,
        Some(DisabledReason::UploadDisabled)
    );
    // A non-upload job reports the missing feature
    let capture = items_of(&nodes, "capture");
    assert_eq!(
        item(capture, "job:PrintScreen").disabled_reason,
        Some(DisabledReason::Missing(P::CaptureDisplays))
    );
}

/// U-U01-1: the Studio entry follows the two recordings, and without it the menu is the one of the original.
/// Covers: [F-RL-REC-01]
#[test]
fn the_studio_recording_follows_the_classic_recordings() {
    let jobs: Vec<JobKind> = CAPTURE_JOBS.to_vec();
    let at = jobs.iter().position(|job| *job == JobKind::StudioRecording);
    assert_eq!(at, Some(4));
    // The others keep their order
    let classic: Vec<JobKind> = jobs
        .into_iter()
        .filter(|job| *job != JobKind::StudioRecording)
        .collect();
    assert_eq!(
        classic,
        [
            JobKind::RectangleRegion,
            JobKind::LastRegion,
            JobKind::ScreenRecorder,
            JobKind::ScreenRecorderGIF,
            JobKind::ScrollingCapture,
            JobKind::AutoCapture,
        ]
    );
}
