//! Editor tools and toolbar items.
//!
//! Original: `EditorTool`, the item definitions of `ToolbarCustomizationItemViewModel` and `CreateFromOptions`. Ported from:
//! `$TS packages/core/src/features/editor/tools.ts`. Hotkey text parsing and validation live in `sx-hotkeys-model`; this model only
//! stores the text and takes the matcher from the host.

use sx_annotations::AnnotationType;

/// Original: `EditorTool` (declaration order).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum EditorTool {
    Select,
    Rectangle,
    Ellipse,
    Line,
    Arrow,
    Freehand,
    Text,
    SpeechBalloon,
    Step,
    Image,
    Emoji,
    Cursor,
    Highlight,
    SmartEraser,
    Blur,
    Pixelate,
    Magnify,
    Spotlight,
    Crop,
    CutOut,
}

impl EditorTool {
    /// The name stored in settings and used as the toolbar item id.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Select => "Select",
            Self::Rectangle => "Rectangle",
            Self::Ellipse => "Ellipse",
            Self::Line => "Line",
            Self::Arrow => "Arrow",
            Self::Freehand => "Freehand",
            Self::Text => "Text",
            Self::SpeechBalloon => "SpeechBalloon",
            Self::Step => "Step",
            Self::Image => "Image",
            Self::Emoji => "Emoji",
            Self::Cursor => "Cursor",
            Self::Highlight => "Highlight",
            Self::SmartEraser => "SmartEraser",
            Self::Blur => "Blur",
            Self::Pixelate => "Pixelate",
            Self::Magnify => "Magnify",
            Self::Spotlight => "Spotlight",
            Self::Crop => "Crop",
            Self::CutOut => "CutOut",
        }
    }

    /// The tool of a stored name (compared ignoring case).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        ALL_TOOLS
            .iter()
            .copied()
            .find(|t| t.name().eq_ignore_ascii_case(name))
    }
}

/// Every tool in declaration order.
pub const ALL_TOOLS: [EditorTool; 20] = [
    EditorTool::Select,
    EditorTool::Rectangle,
    EditorTool::Ellipse,
    EditorTool::Line,
    EditorTool::Arrow,
    EditorTool::Freehand,
    EditorTool::Text,
    EditorTool::SpeechBalloon,
    EditorTool::Step,
    EditorTool::Image,
    EditorTool::Emoji,
    EditorTool::Cursor,
    EditorTool::Highlight,
    EditorTool::SmartEraser,
    EditorTool::Blur,
    EditorTool::Pixelate,
    EditorTool::Magnify,
    EditorTool::Spotlight,
    EditorTool::Crop,
    EditorTool::CutOut,
];

/// Original: `Annotation.ToolType` of each annotation type (the step number is made by the Step tool).
#[must_use]
pub const fn tool_of_annotation(kind: AnnotationType) -> EditorTool {
    match kind {
        AnnotationType::Rectangle => EditorTool::Rectangle,
        AnnotationType::Ellipse => EditorTool::Ellipse,
        AnnotationType::Line => EditorTool::Line,
        AnnotationType::Arrow => EditorTool::Arrow,
        AnnotationType::Freehand => EditorTool::Freehand,
        AnnotationType::Crop => EditorTool::Crop,
        AnnotationType::CutOut => EditorTool::CutOut,
        AnnotationType::Image => EditorTool::Image,
        AnnotationType::Cursor => EditorTool::Cursor,
        AnnotationType::Emoji => EditorTool::Emoji,
        AnnotationType::SmartEraser => EditorTool::SmartEraser,
        AnnotationType::Text => EditorTool::Text,
        AnnotationType::Number => EditorTool::Step,
        AnnotationType::SpeechBalloon => EditorTool::SpeechBalloon,
        AnnotationType::Blur => EditorTool::Blur,
        AnnotationType::Pixelate => EditorTool::Pixelate,
        AnnotationType::Highlight => EditorTool::Highlight,
        AnnotationType::Magnify => EditorTool::Magnify,
        AnnotationType::Spotlight => EditorTool::Spotlight,
    }
}

/// Tools that create a box by dragging (a drag below 5 px in both directions creates nothing).
#[must_use]
pub const fn is_size_based_tool(tool: EditorTool) -> bool {
    !matches!(
        tool,
        EditorTool::Step | EditorTool::Freehand | EditorTool::Text | EditorTool::Cursor
    )
}

/// Original: `IsRememberableAnnotationTool`: the tools the "last used annotation tool" option may store.
#[must_use]
pub const fn is_rememberable_annotation_tool(tool: EditorTool) -> bool {
    !matches!(
        tool,
        EditorTool::Select | EditorTool::Crop | EditorTool::CutOut | EditorTool::Image | EditorTool::Emoji
    )
}

/// Id of the File menu item.
pub const FILE_ITEM_ID: &str = "File";
/// Id of the Background panel item.
pub const BACKGROUND_ITEM_ID: &str = "Background";
/// Id of the Image effects item.
pub const IMAGE_EFFECTS_ITEM_ID: &str = "ImageEffects";

/// What the original defines for one toolbar entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolbarItemDefinition {
    /// Item id (the tool name for tools).
    pub id: &'static str,
    /// The tool the item selects, if any.
    pub tool: Option<EditorTool>,
    /// Default hotkey text.
    pub default_hotkey: &'static str,
    /// False for items that never have a hotkey.
    pub is_hotkey_editable: bool,
    /// False for items that cannot be hidden.
    pub is_visibility_editable: bool,
    /// Whether a separator precedes the item by default.
    pub begin_group_by_default: bool,
}

/// A tool entry with its default hotkey.
const fn tool_item(tool: EditorTool, hotkey: &'static str, begin_group: bool) -> ToolbarItemDefinition {
    ToolbarItemDefinition {
        id: tool.name(),
        tool: Some(tool),
        default_hotkey: hotkey,
        is_hotkey_editable: true,
        is_visibility_editable: true,
        begin_group_by_default: begin_group,
    }
}

/// Original: `ItemDefinitions` in toolbar order, with the default hotkeys.
pub const TOOLBAR_ITEM_DEFINITIONS: [ToolbarItemDefinition; 23] = [
    ToolbarItemDefinition {
        id: FILE_ITEM_ID,
        tool: None,
        default_hotkey: "",
        is_hotkey_editable: true,
        is_visibility_editable: false,
        begin_group_by_default: false,
    },
    tool_item(EditorTool::Select, "V", true),
    tool_item(EditorTool::Rectangle, "R", false),
    tool_item(EditorTool::Ellipse, "E", false),
    tool_item(EditorTool::Line, "L", false),
    tool_item(EditorTool::Arrow, "A", false),
    tool_item(EditorTool::Freehand, "F", false),
    tool_item(EditorTool::Text, "T", false),
    tool_item(EditorTool::SpeechBalloon, "O", false),
    tool_item(EditorTool::Step, "N", false),
    tool_item(EditorTool::Image, "I", false),
    tool_item(EditorTool::Emoji, "J", false),
    tool_item(EditorTool::Cursor, "K", false),
    tool_item(EditorTool::Highlight, "H", false),
    tool_item(EditorTool::SmartEraser, "W", false),
    tool_item(EditorTool::Blur, "B", false),
    tool_item(EditorTool::Pixelate, "P", false),
    tool_item(EditorTool::Magnify, "M", false),
    tool_item(EditorTool::Spotlight, "S", false),
    tool_item(EditorTool::Crop, "C", true),
    tool_item(EditorTool::CutOut, "U", false),
    ToolbarItemDefinition {
        id: BACKGROUND_ITEM_ID,
        tool: None,
        default_hotkey: "",
        is_hotkey_editable: true,
        is_visibility_editable: true,
        begin_group_by_default: false,
    },
    ToolbarItemDefinition {
        id: IMAGE_EFFECTS_ITEM_ID,
        tool: None,
        default_hotkey: "",
        is_hotkey_editable: true,
        is_visibility_editable: true,
        begin_group_by_default: false,
    },
];

/// One toolbar entry as the customisation dialog shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolbarItem {
    /// Item id.
    pub id: String,
    /// The tool it selects.
    pub tool: Option<EditorTool>,
    /// False for items that never have a hotkey.
    pub is_hotkey_editable: bool,
    /// False for items that cannot be hidden.
    pub is_visibility_editable: bool,
    /// Shown on the toolbar.
    pub is_visible: bool,
    /// A separator precedes the item.
    pub begin_group: bool,
    /// Hotkey text; empty when none.
    pub hotkey: String,
}

/// The stored form of a toolbar item (`ImageEditorToolbarItemOptions`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolbarItemOptions {
    /// Item id.
    pub id: String,
    /// Separator before the item; `None` keeps the default.
    pub begin_group: Option<bool>,
    /// Shown on the toolbar.
    pub is_visible: bool,
    /// Hotkey text.
    pub hotkey: String,
}

/// Builds an item from its definition and optional stored values.
fn create_item(
    def: &ToolbarItemDefinition,
    is_visible: bool,
    hotkey: Option<&str>,
    begin_group: Option<bool>,
) -> ToolbarItem {
    ToolbarItem {
        id: def.id.to_string(),
        tool: def.tool,
        is_hotkey_editable: def.is_hotkey_editable,
        is_visibility_editable: def.is_visibility_editable,
        // Items whose visibility cannot be edited are always visible
        is_visible: if def.is_visibility_editable {
            is_visible
        } else {
            true
        },
        begin_group: begin_group.unwrap_or(def.begin_group_by_default),
        // Items without editable hotkeys have none
        hotkey: if def.is_hotkey_editable {
            hotkey.unwrap_or(def.default_hotkey).to_string()
        } else {
            String::new()
        },
    }
}

/// Original: `CreateDefaultItems`.
#[must_use]
pub fn create_default_toolbar() -> Vec<ToolbarItem> {
    TOOLBAR_ITEM_DEFINITIONS
        .iter()
        .map(|d| create_item(d, true, None, None))
        .collect()
}

/// Original: `CreateFromOptions`: stored items first (known ids only, in stored order), then every missing definition with its
/// defaults; nothing stored means the defaults.
#[must_use]
pub fn create_toolbar_from_options(options: Option<&[ToolbarItemOptions]>) -> Vec<ToolbarItem> {
    // Nothing stored: the default toolbar
    let Some(options) = options.filter(|o| !o.is_empty()) else {
        return create_default_toolbar();
    };
    let mut items = Vec::new();
    let mut used: Vec<&str> = Vec::new();
    // Stored items with a known id keep their order and settings; unknown ids are dropped
    for option in options {
        // An unknown id is skipped rather than failing the whole list
        let Some(def) = TOOLBAR_ITEM_DEFINITIONS
            .iter()
            .find(|d| d.id.eq_ignore_ascii_case(&option.id))
        else {
            continue;
        };
        items.push(create_item(
            def,
            option.is_visible,
            Some(&option.hotkey),
            option.begin_group,
        ));
        used.push(def.id);
    }
    // Definitions the stored list did not mention come last with their defaults
    for def in &TOOLBAR_ITEM_DEFINITIONS {
        // Only definitions never seen in the stored list are appended
        if !used.contains(&def.id) {
            items.push(create_item(def, true, None, None));
        }
    }
    items
}

/// Original: `ToOptions`: items that cannot be hidden store as visible, items without editable hotkeys store no hotkey.
#[must_use]
pub fn toolbar_to_options(items: &[ToolbarItem]) -> Vec<ToolbarItemOptions> {
    items
        .iter()
        .map(|i| ToolbarItemOptions {
            id: i.id.clone(),
            begin_group: Some(i.begin_group),
            is_visible: !i.is_visibility_editable || i.is_visible,
            // Only editable hotkeys are stored, trimmed
            hotkey: if i.is_hotkey_editable {
                i.hotkey.trim().to_string()
            } else {
                String::new()
            },
        })
        .collect()
}

/// Original: `TrySelectToolForToolbarHotkey`: the first visible item with an editable hotkey that the matcher accepts.
/// `matches(hotkey_text, key, modifiers)` is `sx_hotkeys_model::hotkey_matches` in the host.
pub fn find_toolbar_item_for_hotkey<'a, M: Copy>(
    items: &'a [ToolbarItem],
    key: &str,
    modifiers: M,
    matches: impl Fn(&str, &str, M) -> bool,
) -> Option<&'a ToolbarItem> {
    items
        .iter()
        .find(|i| i.is_visible && i.is_hotkey_editable && matches(&i.hotkey, key, modifiers))
}
