//! The categories of the job picker menu in the hotkey window.
//!
//! Original: the job menu of `HotkeySelectionControl`. Ported from: `$TS packages/ui-dom/src/settings/hotkeys/
//! job-picker.ts`.
use sx_config::enum_def;
use sx_kernel::i18n::I18n;
use sx_ui_kit::icons::Icon;

/// The old app's name of a job (`$TS en.ts` `job.*`); a job without one reads as its member name in words.
pub fn get_job_name(i18n: &I18n, job: &str) -> String {
    i18n.tr_or(
        &format!("set-c-t-job-{job}"),
        &sx_settings_model::build::words(job),
    )
}

/// The glyph of a workflow row follows its job (`$TS menu-icons.ts` `WORKFLOW_JOB_ICONS`); the others use the capture crop.
pub fn get_job_icon(job: &str) -> Icon {
    // The jobs the old app gives a glyph of their own
    match job {
        "ActiveWindow" => Icon::AppWindow,
        "ScreenRecorder" => Icon::Video,
        "ScreenRecorderGIF" => Icon::Film,
        "PrintScreen" => Icon::Monitor,
        "ScrollingCapture" => Icon::ScanLine,
        "AutoCapture" => Icon::Timer,
        _ => Icon::Crop,
    }
}

/// One category of jobs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobCategory {
    /// Stable id (`upload`, `capture`, `recording`, `tools`, `other`).
    pub id: &'static str,
    /// The jobs in menu order.
    pub jobs: Vec<String>,
}

const UPLOAD: &[&str] = &[
    "FileUpload",
    "FolderUpload",
    "ClipboardUpload",
    "ClipboardUploadWithContentViewer",
    "UploadText",
    "UploadURL",
    "DragDropUpload",
    "ShortenURL",
    "StopUploads",
];

const CAPTURE: &[&str] = &[
    "PrintScreen",
    "ActiveWindow",
    "CustomWindow",
    "ActiveMonitor",
    "RectangleRegion",
    "CustomRegion",
    "LastRegion",
    "ScrollingCapture",
    "AutoCapture",
    "StartAutoCapture",
    "StopAutoCapture",
];

const RECORDING: &[&str] = &[
    "ScreenRecorder",
    "ScreenRecorderActiveWindow",
    "ScreenRecorderCustomRegion",
    "StartScreenRecorder",
    "ScreenRecorderGIF",
    "ScreenRecorderGIFActiveWindow",
    "ScreenRecorderGIFCustomRegion",
    "StartScreenRecorderGIF",
    "StopScreenRecording",
    "PauseScreenRecording",
    "AbortScreenRecording",
    "StudioRecording",
];

const OTHER: &[&str] = &[
    "None",
    "DisableHotkeys",
    "OpenMainWindow",
    "OpenScreenshotsFolder",
    "OpenHistory",
    "OpenImageHistory",
    "ToggleActionsToolbar",
    "ToggleTrayMenu",
    "ExitShareX",
];

/// The five categories; Tools holds every `HotkeyType` member the other four do not list.
pub fn job_categories() -> Vec<JobCategory> {
    // The fixed lists as owned names
    let owned = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    // Tools: the rest of the enum, in its order
    let tools = enum_def("HotkeyType")
        .map(|def| def.members)
        .unwrap_or_default()
        .iter()
        .filter(|m| {
            ![UPLOAD, CAPTURE, RECORDING, OTHER]
                .iter()
                .any(|list| list.contains(m))
        })
        .map(|m| (*m).to_owned())
        .collect();
    vec![
        JobCategory {
            id: "upload",
            jobs: owned(UPLOAD),
        },
        JobCategory {
            id: "capture",
            jobs: owned(CAPTURE),
        },
        JobCategory {
            id: "recording",
            jobs: owned(RECORDING),
        },
        JobCategory {
            id: "tools",
            jobs: tools,
        },
        JobCategory {
            id: "other",
            jobs: owned(OTHER),
        },
    ]
}
