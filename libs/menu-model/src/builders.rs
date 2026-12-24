//! The menu builders: main window navigation, tray menu and their shared submenus.
//!
//! Original: `MainMenuBuilder` (`BuildTrayMenu`, `BuildMainMenu`, `BuildCaptureMenu`, ...).
//! Ported from: `$TS features/app-menu/model.ts`.

use crate::capabilities::{Platform, missing_feature};
use crate::model::{
    DebugCommand, DisabledReason, LabelArgs, MenuAction, MenuContext, MenuItem, MenuNode, SettingsWindow,
    Submenu, WorkflowEntry,
};
use crate::tools::{TOOL_CATEGORIES, ToolId, is_tool_hidden};
use sx_contracts::flags::{AFTER_CAPTURE_NAMES, AFTER_UPLOAD_NAMES, AfterCaptureTasks, AfterUploadTasks};
use sx_contracts::jobs::JobKind;

/// The job entries of the Capture submenu after Window ▸ and Monitor ▸, in order.
pub const CAPTURE_JOBS: [JobKind; 7] = [
    JobKind::RectangleRegion,
    JobKind::LastRegion,
    JobKind::ScreenRecorder,
    JobKind::ScreenRecorderGIF,
    // An addition after the recordings of the original (deviation X19)
    JobKind::StudioRecording,
    JobKind::ScrollingCapture,
    JobKind::AutoCapture,
];

/// Menu window titles are cut to 50 characters with "...".
pub const WINDOW_TITLE_MAX: usize = 50;

/// The Upload submenu.
pub const UPLOAD_JOBS: [JobKind; 7] = [
    JobKind::FileUpload,
    JobKind::FolderUpload,
    JobKind::ClipboardUpload,
    JobKind::UploadText,
    JobKind::UploadURL,
    JobKind::DragDropUpload,
    JobKind::ShortenURL,
];

/// Seconds offered by the Screenshot delay radio list.
pub const SCREENSHOT_DELAYS: [u32; 6] = [0, 1, 2, 3, 4, 5];

/// After-capture flags that only make sense when uploads are enabled.
const UPLOAD_RELATED_AFTER_CAPTURE: AfterCaptureTasks =
    AfterCaptureTasks::SHOW_BEFORE_UPLOAD_WINDOW.union(AfterCaptureTasks::UPLOAD_IMAGE_TO_HOST);

fn separator(id: &str) -> MenuNode {
    MenuNode::Separator { id: id.to_owned() }
}

/// Whether a job uploads (and so follows the upload policy).
fn is_upload_job(job: JobKind) -> bool {
    UPLOAD_JOBS.contains(&job) || job == JobKind::ClipboardUploadWithContentViewer
}

/// A job entry; a job the platform cannot do stays in the menu but is disabled with the missing feature as the reason.
pub fn job_item(job: JobKind, ctx: &MenuContext) -> MenuItem {
    let name = job.row().name;
    let mut item = MenuItem::new(
        format!("job:{name}"),
        format!("job.{name}"),
        MenuAction::Job {
            job,
            main_window: false,
        },
    );
    // Upload-disabled wins as the reason because it is the user's policy, not a platform limit
    let reason = if ctx.upload_disabled && is_upload_job(job) {
        Some(DisabledReason::UploadDisabled)
    } else {
        missing_feature(job, &ctx.capabilities).map(DisabledReason::Missing)
    };
    // Any reason disables the entry
    if reason.is_some() {
        item.disabled = true;
        item.disabled_reason = reason;
    }
    item
}

/// An entry that opens a settings window; the two uploader windows follow the upload policy.
fn settings_item(window: SettingsWindow, uploads_only: bool, ctx: &MenuContext) -> MenuNode {
    let mut item = MenuItem::new(
        format!("window:{}", window.name()),
        format!("menu.{}", window.name()),
        MenuAction::OpenWindow {
            window,
            workflow: None,
        },
    );
    // Destination and custom uploader settings are useless without uploads
    if uploads_only && ctx.upload_disabled {
        item.disabled = true;
        item.disabled_reason = Some(DisabledReason::UploadDisabled);
    }
    MenuNode::Item(item)
}

/// Cut a title to `max` characters, ending with "..." when it was longer (the cut text plus "..." stays within `max`).
pub fn truncate_title(title: &str, max: usize) -> String {
    // Count characters, not bytes, so multi-byte text is never split
    if title.chars().count() <= max {
        return title.to_owned();
    }
    let kept: String = title.chars().take(max.saturating_sub(3)).collect();
    format!("{kept}...")
}

/// Capture ▸ Window ▸: one entry per visible window, or a disabled "No windows found".
fn build_window_menu(ctx: &MenuContext) -> MenuNode {
    let mut items: Vec<MenuNode> = ctx
        .capture_windows
        .iter()
        .enumerate()
        .map(|(index, window)| {
            let mut item = MenuItem::new(
                format!("capture:window:{index}"),
                truncate_title(&window.title, WINDOW_TITLE_MAX),
                MenuAction::CaptureWindow {
                    window_id: window.id.clone(),
                },
            );
            item.literal = true;
            MenuNode::Item(item)
        })
        .collect();
    // No window to offer: a single disabled placeholder
    if items.is_empty() {
        let mut none = MenuItem::new(
            "capture:window:none",
            "menu.capture.noWindows",
            MenuAction::CaptureWindow {
                window_id: String::new(),
            },
        );
        none.disabled = true;
        items.push(MenuNode::Item(none));
    }
    let mut menu = Submenu::new("capture:window", "menu.capture.window", items);
    // Window capture needs the platform to detect windows
    menu.disabled = missing_feature(JobKind::ActiveWindow, &ctx.capabilities).is_some();
    MenuNode::Submenu(menu)
}

/// Capture ▸ Monitor ▸: "1. 1920x1080" per display.
fn build_monitor_menu(ctx: &MenuContext) -> MenuNode {
    // One entry per monitor
    let items = ctx
        .monitors
        .iter()
        .enumerate()
        .map(|(index, monitor)| {
            let mut item = MenuItem::new(
                format!("capture:monitor:{index}"),
                format!("{}. {}x{}", index + 1, monitor.width, monitor.height),
                MenuAction::CaptureMonitor { index },
            );
            item.literal = true;
            MenuNode::Item(item)
        })
        .collect();
    MenuNode::Submenu(Submenu::new("capture:monitor", "menu.capture.monitor", items))
}

/// A capture job entry with the Capture menu wording (Fullscreen, Region...) instead of the job description.
fn capture_job_item(job: JobKind, ctx: &MenuContext) -> MenuNode {
    let mut item = job_item(job, ctx);
    item.label = format!("menu.capture.{}", job.row().name);
    MenuNode::Item(item)
}

/// The Screenshot delay ▸ radio list; the radio within 0.01 s of the current delay is checked.
fn build_delay_menu(delay: f64) -> MenuNode {
    let items = SCREENSHOT_DELAYS
        .iter()
        .map(|seconds| {
            let value = f64::from(*seconds);
            let mut item = MenuItem::new(
                format!("capture:delay:{seconds}"),
                "menu.screenshotDelay",
                MenuAction::SetScreenshotDelay { seconds: value },
            );
            item.args = Some(LabelArgs::Seconds(value));
            item.radio = true;
            item.checked = Some((delay - value).abs() < 0.01);
            MenuNode::Item(item)
        })
        .collect();
    let mut menu = Submenu::new("capture:delay", "menu.screenshotDelay", items);
    // The header shows the current delay with one decimal at most ("0.#")
    menu.args = Some(LabelArgs::Seconds((delay * 10.0).round() / 10.0));
    MenuNode::Submenu(menu)
}

/// The Capture submenu, the same in the main window and the tray, ending with Show cursor and Screenshot delay ▸.
pub fn build_capture_menu(ctx: &MenuContext) -> MenuNode {
    let mut items = vec![
        capture_job_item(JobKind::PrintScreen, ctx),
        build_window_menu(ctx),
        build_monitor_menu(ctx),
    ];
    // The remaining capture jobs follow Window ▸ and Monitor ▸
    items.extend(CAPTURE_JOBS.iter().map(|job| capture_job_item(*job, ctx)));
    items.push(separator("capture-options"));
    let mut cursor = MenuItem::new(
        "capture:show-cursor",
        "menu.showCursor",
        MenuAction::ToggleShowCursor,
    );
    cursor.checked = Some(ctx.show_cursor == Some(true));
    items.push(MenuNode::Item(cursor));
    items.push(build_delay_menu(ctx.screenshot_delay.unwrap_or(0.0)));
    let mut menu = Submenu::new("capture", "menu.capture", items);
    menu.expanded = ctx.auto_expand_capture;
    MenuNode::Submenu(menu)
}

/// The Upload submenu.
pub fn build_upload_menu(ctx: &MenuContext) -> MenuNode {
    let items = UPLOAD_JOBS
        .iter()
        .map(|job| {
            let mut item = job_item(*job, ctx);
            // Only the clipboard entry has a main-window variant
            if *job == JobKind::ClipboardUpload {
                item.action = MenuAction::Job {
                    job: *job,
                    main_window: true,
                };
            }
            MenuNode::Item(item)
        })
        .collect();
    let mut menu = Submenu::new("upload", "menu.upload", items);
    menu.disabled = ctx.upload_disabled;
    MenuNode::Submenu(menu)
}

/// The workflow title: its description, `*` when it does not use the default settings, then four spaces and the hotkey.
fn workflow_title(workflow: &WorkflowEntry) -> String {
    let title = format!("{}{}", workflow.label, if workflow.edited { "*" } else { "" });
    // Only a real hotkey is appended
    match workflow.hotkey.as_deref() {
        Some(hotkey) if !hotkey.is_empty() && hotkey != "None" => format!("{title}    {hotkey}"),
        Some(_) | None => title,
    }
}

/// The Workflows submenu; the main window adds "Add workflows from Hotkey settings..." (after a separator when the list is not empty).
pub fn build_workflows_menu(ctx: &MenuContext, main: bool) -> MenuNode {
    let mut items: Vec<MenuNode> = ctx
        .workflows
        .iter()
        .map(|workflow| {
            let mut item = MenuItem::new(
                format!("workflow:{}", workflow.index),
                workflow_title(workflow),
                MenuAction::Workflow {
                    index: workflow.index,
                },
            );
            item.literal = true;
            MenuNode::Item(item)
        })
        .collect();
    // The main window always ends with the shortcut to the hotkey settings
    if main {
        // A separator only divides it from existing workflows
        if !items.is_empty() {
            items.push(separator("workflows-sep"));
        }
        items.push(MenuNode::Item(MenuItem::new(
            "workflows:add",
            "menu.addWorkflows",
            MenuAction::OpenWindow {
                window: SettingsWindow::HotkeySettings,
                workflow: None,
            },
        )));
    }
    MenuNode::Submenu(Submenu::new("workflows", "menu.workflows", items))
}

/// One tool entry: jobs keep their job item, window-only tools open their window.
fn tool_item(tool: ToolId, ctx: &MenuContext) -> MenuItem {
    // Window-only tools are not jobs and have no platform requirement of their own
    match tool {
        ToolId::Extra(extra) => MenuItem::new(
            format!("tool:{}", extra.name()),
            format!("menu.tool.{}", extra.name()),
            MenuAction::OpenTool { tool: extra },
        ),
        ToolId::Job(job) => job_item(job, ctx),
    }
}

/// Tools ▸ categories; tools named in `HiddenTools` are removed, and a category left empty disappears.
///
/// With `keep_hidden` (the main window flyout) hidden tools stay in the tree marked `hidden`, so its edit mode can switch them back on.
pub fn build_tools_menu(ctx: &MenuContext, keep_hidden: bool) -> MenuNode {
    let mut categories = Vec::new();
    // Each category keeps only the tools that are not hidden (or marks them)
    for category in &TOOL_CATEGORIES {
        let mut items = Vec::new();
        // Walk the tools of the category in order
        for tool in category.tools {
            let mut item = tool_item(*tool, ctx);
            // Hidden tools are dropped, unless the flyout needs them for edit mode
            if is_tool_hidden(&ctx.hidden_tools, *tool) {
                // The tray never shows them
                if !keep_hidden {
                    continue;
                }
                item.hidden = true;
            }
            items.push(MenuNode::Item(item));
        }
        // An empty category has nothing to show
        if !items.is_empty() {
            categories.push(MenuNode::Submenu(Submenu::new(
                format!("tools:{}", category.id),
                category.label,
                items,
            )));
        }
    }
    MenuNode::Submenu(Submenu::new("tools", "menu.tools", categories))
}

/// After capture ▸ Add image effects ▸: the default presets as a radio list.
fn build_preset_menu(ctx: &MenuContext) -> Vec<MenuNode> {
    // No presets: one disabled placeholder
    if ctx.image_effect_presets.is_empty() {
        let mut none = MenuItem::new(
            "after-capture:preset:none",
            "menu.noImageEffectPresets",
            MenuAction::SetImageEffectPreset { index: -1 },
        );
        none.disabled = true;
        // Only the disabled placeholder is shown
        return vec![MenuNode::Item(none)];
    }
    ctx.image_effect_presets
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let mut item = MenuItem::new(
                format!("after-capture:preset:{index}"),
                name.clone(),
                MenuAction::SetImageEffectPreset {
                    index: i64::try_from(index).unwrap_or(i64::MAX),
                },
            );
            item.literal = true;
            item.radio = true;
            item.checked = Some(ctx.selected_image_effect_preset == Some(index));
            MenuNode::Item(item)
        })
        .collect()
}

/// The After capture submenu: every task as a checkable flag; upload-related ones are hidden when uploads are disabled.
pub fn build_after_capture_menu(ctx: &MenuContext) -> MenuNode {
    let mut items = Vec::new();
    // One entry per flag in bit order
    for (bit, name) in AFTER_CAPTURE_NAMES.iter().enumerate() {
        let task = AfterCaptureTasks::from_bits_truncate(1 << bit);
        // Upload-related flags are hidden entirely while uploads are disabled
        if ctx.upload_disabled && UPLOAD_RELATED_AFTER_CAPTURE.contains(task) {
            continue;
        }
        let mut item = MenuItem::new(
            format!("after-capture:{name}"),
            format!("afterCapture.{name}"),
            MenuAction::ToggleAfterCapture { task },
        );
        item.checked = Some(ctx.after_capture.contains(task));
        items.push(MenuNode::Item(item));
        // Add image effects is followed by its preset list (a native menu entry cannot be a checkbox and a submenu)
        if task == AfterCaptureTasks::ADD_IMAGE_EFFECTS {
            items.push(MenuNode::Submenu(Submenu::new(
                "after-capture:presets",
                "menu.imageEffectPresets",
                build_preset_menu(ctx),
            )));
        }
    }
    MenuNode::Submenu(Submenu::new("after-capture", "menu.afterCapture", items))
}

/// The After upload submenu.
pub fn build_after_upload_menu(ctx: &MenuContext) -> MenuNode {
    // One checkable entry per after-upload task
    let items = AFTER_UPLOAD_NAMES
        .iter()
        .enumerate()
        .map(|(bit, name)| {
            let task = AfterUploadTasks::from_bits_truncate(1 << bit);
            let mut item = MenuItem::new(
                format!("after-upload:{name}"),
                format!("afterUpload.{name}"),
                MenuAction::ToggleAfterUpload { task },
            );
            item.checked = Some(ctx.after_upload.contains(task));
            MenuNode::Item(item)
        })
        .collect();
    let mut menu = Submenu::new("after-upload", "menu.afterUpload", items);
    menu.disabled = ctx.upload_disabled;
    MenuNode::Submenu(menu)
}

/// The Destinations submenu: one radio list per uploader kind.
pub fn build_destinations_menu(ctx: &MenuContext) -> MenuNode {
    // One submenu per destination list
    let lists = ctx
        .destinations
        .iter()
        .map(|list| {
            let items = list
                .items
                .iter()
                .map(|destination| {
                    let mut item = MenuItem::new(
                        format!("destination:{}:{}", list.category, destination.id),
                        destination.label.clone(),
                        MenuAction::Destination {
                            category: list.category.clone(),
                            id: destination.id.clone(),
                        },
                    );
                    item.literal = true;
                    item.radio = true;
                    item.checked = Some(destination.selected);
                    MenuNode::Item(item)
                })
                .collect();
            MenuNode::Submenu(Submenu::new(
                format!("destinations:{}", list.category),
                list.label.clone(),
                items,
            ))
        })
        .collect();
    let mut menu = Submenu::new("destinations", "menu.destinations", lists);
    menu.disabled = ctx.upload_disabled;
    MenuNode::Submenu(menu)
}

/// Recent items ▸: each entry has Copy and Open.
pub fn build_recent_menu(ctx: &MenuContext) -> MenuNode {
    let entries = ctx
        .recent
        .iter()
        .enumerate()
        .map(|(index, label)| {
            let copy = MenuItem::new(
                format!("recent:{index}:copy"),
                "menu.copy",
                MenuAction::Recent { index, open: false },
            );
            let open = MenuItem::new(
                format!("recent:{index}:open"),
                "menu.open",
                MenuAction::Recent { index, open: true },
            );
            let mut entry = Submenu::new(
                format!("recent:{index}"),
                label.clone(),
                vec![MenuNode::Item(copy), MenuNode::Item(open)],
            );
            entry.literal = true;
            MenuNode::Submenu(entry)
        })
        .collect();
    let mut menu = Submenu::new("recent", "menu.recentItems", entries);
    // Nothing recent: the entry stays but cannot be opened
    menu.disabled = ctx.recent.is_empty();
    MenuNode::Submenu(menu)
}

/// Debug ▸: the test uploads are disabled while uploads are disabled.
fn build_debug_menu(ctx: &MenuContext) -> MenuNode {
    let items = DebugCommand::ALL
        .iter()
        .map(|command| {
            let mut item = MenuItem::new(
                format!("debug:{}", command.name()),
                format!("menu.debug.{}", command.name()),
                MenuAction::Debug { command: *command },
            );
            // Only Show debug log works without uploads
            if ctx.upload_disabled && *command != DebugCommand::ShowLog {
                item.disabled = true;
                item.disabled_reason = Some(DisabledReason::UploadDisabled);
            }
            MenuNode::Item(item)
        })
        .collect();
    MenuNode::Submenu(Submenu::new("debug", "menu.debug", items))
}

/// The main window navigation in the order of S-SHELL-02 (the tray shares the builders above).
pub fn build_main_menu(ctx: &MenuContext) -> Vec<MenuNode> {
    vec![
        build_capture_menu(ctx),
        build_upload_menu(ctx),
        build_workflows_menu(ctx, true),
        build_tools_menu(ctx, true),
        separator("main-sep-1"),
        build_after_capture_menu(ctx),
        build_after_upload_menu(ctx),
        build_destinations_menu(ctx),
        separator("main-sep-2"),
        settings_item(SettingsWindow::ApplicationSettings, false, ctx),
        settings_item(SettingsWindow::TaskSettings, false, ctx),
        settings_item(SettingsWindow::HotkeySettings, false, ctx),
        settings_item(SettingsWindow::DestinationSettings, true, ctx),
        settings_item(SettingsWindow::CustomUploaderSettings, true, ctx),
        separator("main-sep-3"),
        MenuNode::Item(job_item(JobKind::OpenScreenshotsFolder, ctx)),
        MenuNode::Item(job_item(JobKind::OpenHistory, ctx)),
        MenuNode::Item(job_item(JobKind::OpenImageHistory, ctx)),
        build_debug_menu(ctx),
        // The donate, follow and Discord links stay hidden (they point at the old project)
        MenuNode::Item(MenuItem::new("about", "menu.about", MenuAction::ShowAbout)),
    ]
}

/// The tray menu in the order of S-SHELL-04.
pub fn build_tray_menu(ctx: &MenuContext) -> Vec<MenuNode> {
    // The hotkeys entry toggles, so its label follows the state
    let hotkeys_label = if ctx.hotkeys_disabled {
        "menu.enableHotkeys"
    } else {
        "menu.disableHotkeys"
    };
    let mut nodes = vec![
        build_capture_menu(ctx),
        build_upload_menu(ctx),
        build_workflows_menu(ctx, false),
        build_tools_menu(ctx, false),
        separator("sep-1"),
        build_after_capture_menu(ctx),
        build_after_upload_menu(ctx),
        build_destinations_menu(ctx),
        separator("sep-2"),
        settings_item(SettingsWindow::ApplicationSettings, false, ctx),
        settings_item(SettingsWindow::TaskSettings, false, ctx),
        settings_item(SettingsWindow::HotkeySettings, false, ctx),
        MenuNode::Item(MenuItem::new(
            "toggle-hotkeys",
            hotkeys_label,
            MenuAction::ToggleHotkeys,
        )),
        separator("sep-3"),
        settings_item(SettingsWindow::DestinationSettings, true, ctx),
        settings_item(SettingsWindow::CustomUploaderSettings, true, ctx),
        separator("sep-4"),
        MenuNode::Item(job_item(JobKind::OpenScreenshotsFolder, ctx)),
        MenuNode::Item(job_item(JobKind::OpenHistory, ctx)),
        MenuNode::Item(job_item(JobKind::OpenImageHistory, ctx)),
        separator("sep-5"),
    ];
    // Restart as administrator exists on Windows only and only when not already elevated
    if ctx.platform == Platform::Windows && !ctx.elevated {
        nodes.push(MenuNode::Item(MenuItem::new(
            "restart-admin",
            "menu.restartAsAdmin",
            MenuAction::Restart { as_admin: true },
        )));
    }
    // Recent items only when the setting shows them
    if ctx.show_recent {
        nodes.push(build_recent_menu(ctx));
    }
    nodes.push(MenuNode::Item(MenuItem::new(
        "actions-toolbar",
        "menu.actionsToolbar",
        MenuAction::ToggleActionsToolbar,
    )));
    nodes.push(MenuNode::Item(MenuItem::new(
        "show-main",
        "menu.showShareX",
        MenuAction::ShowMainWindow,
    )));
    nodes.push(separator("sep-6"));
    nodes.push(MenuNode::Item(MenuItem::new(
        "exit",
        "menu.exit",
        MenuAction::Exit,
    )));
    nodes
}

/// Every actionable item of a menu, depth first (for table-driven tests and E2E).
pub fn flatten_items(nodes: &[MenuNode]) -> Vec<&MenuItem> {
    let mut out = Vec::new();
    // Items are leaves, submenus recurse, separators carry nothing
    for node in nodes {
        // One arm per node kind
        match node {
            MenuNode::Item(item) => out.push(item),
            MenuNode::Submenu(submenu) => out.extend(flatten_items(&submenu.items)),
            MenuNode::Separator { .. } => {}
        }
    }
    out
}
