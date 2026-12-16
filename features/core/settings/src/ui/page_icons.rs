//! The icon of each page of the application settings window, in the navigation and in the page title.
//!
//! Original: none (the `$TS` page literals). Ported from: `$TS packages/core/src/features/settings-ui/application-pages.ts`
//! (the `icon` of each page).

use sx_ui_kit::icons::Icon;

/// The icon in front of the label of the action button `id`: the one `$TS control-view.tsx` `ACTION_ICONS` names, none for a button it
/// does not list.
pub fn get_action_icon(id: &str) -> Option<Icon> {
    // One arm per button of the application pages that has an icon
    match id {
        "editQuickTaskMenu" => Some(Icon::Zap),
        "installDevBuild" => Some(Icon::Download),
        "export" => Some(Icon::Upload),
        "import" => Some(Icon::Download),
        "reset" => Some(Icon::RotateCcw),
        "printSettings" => Some(Icon::SlidersHorizontal),
        _ => None,
    }
}

/// The icon of the page `id`: the one the `$TS` page table names, a dot for a page it does not list.
pub fn get_page_icon(id: &str) -> Icon {
    // One arm per page, in navigation order
    match id {
        "general" => Icon::Settings,
        "theme" => Icon::Palette,
        "integration" => Icon::Plug,
        "paths" => Icon::Folder,
        "settings" => Icon::DatabaseBackup,
        "main-window" => Icon::Monitor,
        "clipboard-formats" => Icon::ClipboardList,
        "upload" => Icon::Upload,
        "history" => Icon::History,
        "print" => Icon::Printer,
        "proxy" => Icon::Network,
        "advanced" => Icon::SlidersHorizontal,
        "checklist" => Icon::ListChecks,
        _ => Icon::Dot,
    }
}
