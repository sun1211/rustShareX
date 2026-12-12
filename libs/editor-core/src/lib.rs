//! Editor core: the editor state machine (tools, pointer, selection, crop, image operations), undo history, tool options,
//! toolbar, effect browser and session helpers.
//!
//! Ported from `$TS packages/core/src/features/editor/*.ts`. `EditorCore` is driven by plain method calls and reports through
//! `EditorEvent`s; the host (UI) draws, measures text and supplies pictures.
#![forbid(unsafe_code)]
// The annotation, tool and handle enums have 15-20 variants and most rules concern only a few; each wildcard arm is commented
// with what the remaining variants mean, and this crate owns those enums (a new variant is a deliberate default, not a leak).
#![allow(clippy::wildcard_enum_match_arm)]

mod customization;
mod editor_core;
mod effects_browser;
mod events;
mod handles;
mod history;
mod image_ops;
mod keys;
mod lists;
mod options;
mod session;
mod style;
mod tool_options;
mod tools;

pub use customization::{Draft, DraftRow, hotkey_from_key_down, item_icon, tool_icon};
pub use editor_core::{
    BackgroundPatch, CursorImageProvider, CutOutOverlay, EditorCore, EditorSnapshot, HotkeyMatcher,
    IdGenerator, MIN_SHAPE_SIZE, ShadowPatch, TextBoxMeasurer, TextFont,
};
pub use events::{EditorEvent, KeyModifiers, PointerButton, PointerInput};
pub use keys::{KeyEvent, editor_key_name, editor_modifiers};
pub use options::ImageEditorOptions;
pub use style::{EditorStyle, clamp_effect_strength, load_style_for_tool, max_effect_strength};
pub use tool_options::{
    CORNER_RADIUS_CHOICES, FONT_SIZE_CHOICES, START_NUMBER_CHOICES, StylePatch, ToolOption, WIDTH_CHOICES,
    annotation_type_of, apply_style_to_annotation, option_tool_for, options_for_tool, save_style_for_tool,
    strength_range,
};

pub use effects_browser::{
    BrowserEffect, BrowserGroup, BrowserGroupId, OPERATION_EFFECTS, build_effect_browser,
    searchable_effect_count,
};
pub use tools::{
    ALL_TOOLS, BACKGROUND_ITEM_ID, EditorTool, FILE_ITEM_ID, IMAGE_EFFECTS_ITEM_ID, TOOLBAR_ITEM_DEFINITIONS,
    ToolbarItem, ToolbarItemDefinition, ToolbarItemOptions, create_default_toolbar,
    create_toolbar_from_options, find_toolbar_item_for_hotkey, is_rememberable_annotation_tool,
    is_size_based_tool, tool_of_annotation, toolbar_to_options,
};

pub use handles::{
    CropHandle, HANDLE_SIZE, Handle, HandleKind, MIN_CROP_SIZE, ROTATION_HANDLE_OFFSET, RectXywh,
    balloon_tail_from_pointer, balloon_tail_handle, crop_resize_bounds, get_handles, handle_direction,
    hit_handle, is_rotatable, resize_rect, resize_rotated, resize_square, rotation_from_pointer,
    snap_to_45_degrees, with_resized_bounds,
};
pub use image_ops::{
    IntBox, auto_crop_region, crop_image, crop_to_content_bounds, cut_out_image, find_content_bounds,
    flip_annotations, rotate_annotations_arbitrary, rotate_annotations_orthogonal, scale_annotations,
    translate_annotations,
};

pub use history::{EditorHistory, HistoryHost, MAX_CANVAS_MEMENTOS, MAX_MEMENTOS, Memento};
pub use lists::{MAX_RECENT_EFFECTS, QUICK_EFFECT_IDS, push_recent, remove_recent, toggle_favorite};
pub use session::{
    DefaultSavePath, HttpGet, HttpReply, HttpRequest, IMAGE_DOWNLOAD_TIMEOUT_MS, ImageDownloadResult,
    RecentFiles, SavePathSource, TaskActionOutcome, add_recent_image_file, can_submit_start_screen_url,
    download_editor_image, editor_default_save_path, is_http_url, remove_recent_image_file, should_auto_copy,
    start_screen_url_from_clipboard, task_action_outcome,
};
