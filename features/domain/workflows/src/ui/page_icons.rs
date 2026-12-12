//! The icon of each page of the task settings window, in the navigation and in the page title.
//!
//! Original: none (the `$TS` page literals). Ported from: `$TS packages/core/src/features/settings-ui/task-pages.ts`
//! (the `icon` of each page).

use sx_ui_kit::icons::Icon;

/// The icon of the page `id`: the one the `$TS` page table names, a dot for a page it does not list.
pub fn get_page_icon(id: &str) -> Icon {
    // One arm per page, in navigation order; the ids carry the `t-` prefix of the task page tables
    match id {
        "t-task" => Icon::Keyboard,
        "t-general" => Icon::Settings,
        "t-general-notifications" => Icon::Bell,
        "t-image" => Icon::Image,
        "t-image-effects" => Icon::WandSparkles,
        "t-image-thumbnail" => Icon::Images,
        "t-capture" => Icon::Camera,
        "t-capture-region" => Icon::Crop,
        "t-capture-screen-recorder" => Icon::Video,
        "t-capture-ocr" => Icon::ScanText,
        "t-upload" => Icon::Upload,
        "t-upload-file-naming" => Icon::FilePen,
        "t-upload-clipboard" => Icon::Clipboard,
        "t-upload-filters" => Icon::Filter,
        "t-tools" => Icon::Wrench,
        "t-tools-image-editor" => Icon::Image,
        "t-tools-mouse-highlighter" => Icon::MousePointerClick,
        "t-actions" => Icon::Zap,
        "t-watch-folders" => Icon::FolderSearch,
        "t-advanced" => Icon::SlidersHorizontal,
        _ => Icon::Dot,
    }
}
