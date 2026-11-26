//! The Tools menu catalog and the `HiddenTools` setting rules.
//!
//! Ported from: `$TS features/app-menu/model.ts` (`TOOL_CATEGORIES`, `hiddenToolId`, `isToolHidden`, `withToolVisibility`, `toolOfItemId`).

use sx_contracts::jobs::JobKind;

/// Tools of the Tools menu that are windows rather than jobs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExtraTool {
    /// `AnimatedGifMaker`.
    AnimatedGifMaker,
    /// `VideoPlayer`.
    VideoPlayer,
    /// `RemoteStorageBrowser`.
    RemoteStorageBrowser,
}

impl ExtraTool {
    /// The original name.
    pub const fn name(self) -> &'static str {
        // One name per tool
        match self {
            ExtraTool::AnimatedGifMaker => "AnimatedGifMaker",
            ExtraTool::VideoPlayer => "VideoPlayer",
            ExtraTool::RemoteStorageBrowser => "RemoteStorageBrowser",
        }
    }
}

/// A tool of the Tools menu: a job, or one of the window-only tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolId {
    /// A job.
    Job(JobKind),
    /// A window-only tool.
    Extra(ExtraTool),
}

impl ToolId {
    /// The name the job catalog or the original uses.
    pub fn name(self) -> &'static str {
        // Jobs name themselves through the catalog row
        match self {
            ToolId::Job(job) => job.row().name,
            ToolId::Extra(tool) => tool.name(),
        }
    }
}

/// One Tools ▸ category.
#[derive(Clone, Copy, Debug)]
pub struct ToolCategory {
    /// Id suffix (`tools:<id>`).
    pub id: &'static str,
    /// i18n key.
    pub label: &'static str,
    /// Tools in menu order.
    pub tools: &'static [ToolId],
}

/// Shorthand for the tables below.
const fn job(job: JobKind) -> ToolId {
    ToolId::Job(job)
}

/// Original: Tools ▸ categories (`BuildToolCategories`), in order.
pub const TOOL_CATEGORIES: [ToolCategory; 5] = [
    ToolCategory {
        id: "screen",
        label: "menu.tools.screen",
        tools: &[
            job(JobKind::ColorPicker),
            job(JobKind::MouseHighlighter),
            job(JobKind::PinToScreen),
            job(JobKind::Ruler),
            job(JobKind::ScreenColorPicker),
        ],
    },
    ToolCategory {
        id: "images",
        label: "menu.tools.images",
        tools: &[
            job(JobKind::BackgroundRemover),
            job(JobKind::IconConverter),
            job(JobKind::ImageBeautifier),
            job(JobKind::ImageCombiner),
            job(JobKind::ImageComparer),
            job(JobKind::ImageConverter),
            job(JobKind::ImageEditor),
            job(JobKind::ImageEffects),
            job(JobKind::ImageResizer),
            job(JobKind::ImageSplitter),
            job(JobKind::ImageThumbnailer),
            job(JobKind::ImageViewer),
            job(JobKind::ImageWatermark),
        ],
    },
    ToolCategory {
        id: "video",
        label: "menu.tools.video",
        tools: &[
            ToolId::Extra(ExtraTool::AnimatedGifMaker),
            job(JobKind::AnimatedGifTrimmer),
            job(JobKind::VideoConverter),
            ToolId::Extra(ExtraTool::VideoPlayer),
            job(JobKind::VideoThumbnailer),
            job(JobKind::VideoTrimmer),
        ],
    },
    ToolCategory {
        id: "data",
        label: "menu.tools.data",
        tools: &[
            job(JobKind::AnalyzeImage),
            job(JobKind::HashCheck),
            job(JobKind::IndexFolder),
            job(JobKind::Metadata),
            job(JobKind::OCR),
            job(JobKind::QRCode),
            ToolId::Extra(ExtraTool::RemoteStorageBrowser),
        ],
    },
    ToolCategory {
        id: "system",
        label: "menu.tools.system",
        tools: &[
            job(JobKind::BorderlessWindow),
            job(JobKind::ClipboardViewer),
            job(JobKind::InspectWindow),
            job(JobKind::MonitorTest),
            job(JobKind::NetworkMonitor),
        ],
    },
];

/// The id stored in `HiddenTools` for a tool, as the original writes it (`MainMenuBuilder_<name>`), so settings files stay interchangeable.
pub fn hidden_tool_id(tool: ToolId) -> String {
    // The original resource name differs from the job name for two tools
    let original = match tool {
        ToolId::Job(JobKind::PinToScreen) => "PinToScreenDialog",
        ToolId::Job(JobKind::HashCheck) => "HashChecker",
        ToolId::Job(_) | ToolId::Extra(_) => tool.name(),
    };
    format!("MainMenuBuilder_{original}")
}

/// The lowercase aliases a stored name may use for a tool: the original id and the bare name.
fn aliases(tool: ToolId) -> [String; 2] {
    [hidden_tool_id(tool).to_lowercase(), tool.name().to_lowercase()]
}

/// Whether `HiddenTools` hides a tool; the original id and the bare tool name both count, case-insensitively.
pub fn is_tool_hidden(hidden_tools: &[String], tool: ToolId) -> bool {
    let names = aliases(tool);
    // Any stored name equal to one alias hides the tool
    hidden_tools
        .iter()
        .any(|stored| names.contains(&stored.to_lowercase()))
}

/// `HiddenTools` after showing or hiding one tool; every stored alias of the tool is removed first.
pub fn with_tool_visibility(hidden_tools: &[String], tool: ToolId, visible: bool) -> Vec<String> {
    let names = aliases(tool);
    let mut others: Vec<String> = hidden_tools
        .iter()
        .filter(|stored| !names.contains(&stored.to_lowercase()))
        .cloned()
        .collect();
    // Showing drops the entry; hiding adds the original id once
    if !visible {
        others.push(hidden_tool_id(tool));
    }
    others
}

/// The tool behind an item id of the Tools menu (`job:X` or `tool:X`), for the flyout edit mode.
pub fn tool_of_item_id(id: &str) -> Option<ToolId> {
    // Only the two prefixes name tools
    let name = id.strip_prefix("job:").or_else(|| id.strip_prefix("tool:"))?;
    // The name must be a non-empty run of word characters
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    // Look the name up in every category
    TOOL_CATEGORIES
        .iter()
        .flat_map(|category| category.tools.iter().copied())
        .find(|tool| tool.name() == name)
}
