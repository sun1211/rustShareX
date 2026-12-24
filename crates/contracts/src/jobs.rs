//! The job catalog: the original `HotkeyType` members, same names and order (research §6, D10) with a data row each.
//!
//! Original: `ShareX/Enums.cs` `HotkeyType`. Ported from: `$TS domain/jobs/{job-type,catalog}.ts`.
//! `StudioRecording` is an addition (deviation X19) and comes last, so the original members keep their numbers.
//! Contract: the serde names are the strings stored in `HotkeyConfig` / workflow files; never rename them.

use crate::capabilities::PlatformFeature;
use serde::{Deserialize, Serialize};

/// Where a job is listed in the UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobCategory {
    /// The `None` job.
    #[serde(rename = "none")]
    Unassigned,
    /// Upload jobs.
    Upload,
    /// Screenshot jobs.
    Capture,
    /// Recording jobs.
    Record,
    /// Tool windows and helpers.
    Tools,
    /// App-level jobs.
    Other,
}

/// One data row per [`JobKind`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobRow {
    /// Original member name (also the serde name).
    pub name: &'static str,
    /// UI category.
    pub category: JobCategory,
    /// Takes a screenshot (feeds the image pipeline).
    pub is_capture_job: bool,
    /// Starts, stops or controls a recording.
    pub is_recording_job: bool,
    /// Opens a tool window instead of running a task.
    pub opens_tool: bool,
    /// Translation key of the label.
    pub i18n_key: &'static str,
    /// Icon key (kebab-case name; the UI maps it to a glyph).
    pub icon_key: &'static str,
    /// Platform features the job needs; the UI disables it when one is missing.
    pub requires: &'static [PlatformFeature],
    /// Part of the default workflow set a fresh install gets.
    pub default_workflow: bool,
}

/// A job: the original `HotkeyType` members in original order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JobKind {
    /// `None`.
    None,
    /// `FileUpload`.
    FileUpload,
    /// `FolderUpload`.
    FolderUpload,
    /// `ClipboardUpload`.
    ClipboardUpload,
    /// `ClipboardUploadWithContentViewer`.
    ClipboardUploadWithContentViewer,
    /// `UploadText`.
    UploadText,
    /// `UploadURL`.
    UploadURL,
    /// `DragDropUpload`.
    DragDropUpload,
    /// `ShortenURL`.
    ShortenURL,
    /// `StopUploads`.
    StopUploads,
    /// `PrintScreen`.
    PrintScreen,
    /// `ActiveWindow`.
    ActiveWindow,
    /// `CustomWindow`.
    CustomWindow,
    /// `ActiveMonitor`.
    ActiveMonitor,
    /// `RectangleRegion`.
    RectangleRegion,
    /// `CustomRegion`.
    CustomRegion,
    /// `LastRegion`.
    LastRegion,
    /// `ScrollingCapture`.
    ScrollingCapture,
    /// `AutoCapture`.
    AutoCapture,
    /// `StartAutoCapture`.
    StartAutoCapture,
    /// `StopAutoCapture`.
    StopAutoCapture,
    /// `ScreenRecorder`.
    ScreenRecorder,
    /// `ScreenRecorderActiveWindow`.
    ScreenRecorderActiveWindow,
    /// `ScreenRecorderCustomRegion`.
    ScreenRecorderCustomRegion,
    /// `StartScreenRecorder`.
    StartScreenRecorder,
    /// `ScreenRecorderGIF`.
    ScreenRecorderGIF,
    /// `ScreenRecorderGIFActiveWindow`.
    ScreenRecorderGIFActiveWindow,
    /// `ScreenRecorderGIFCustomRegion`.
    ScreenRecorderGIFCustomRegion,
    /// `StartScreenRecorderGIF`.
    StartScreenRecorderGIF,
    /// `StopScreenRecording`.
    StopScreenRecording,
    /// `PauseScreenRecording`.
    PauseScreenRecording,
    /// `AbortScreenRecording`.
    AbortScreenRecording,
    /// `ColorPicker`.
    ColorPicker,
    /// `ScreenColorPicker`.
    ScreenColorPicker,
    /// `Ruler`.
    Ruler,
    /// `MouseHighlighter`.
    MouseHighlighter,
    /// `PinToScreen`.
    PinToScreen,
    /// `PinToScreenFromScreen`.
    PinToScreenFromScreen,
    /// `PinToScreenFromClipboard`.
    PinToScreenFromClipboard,
    /// `PinToScreenFromFile`.
    PinToScreenFromFile,
    /// `PinToScreenCloseAll`.
    PinToScreenCloseAll,
    /// `ImageEditor`.
    ImageEditor,
    /// `ImageBeautifier`.
    ImageBeautifier,
    /// `ImageEffects`.
    ImageEffects,
    /// `ImageViewer`.
    ImageViewer,
    /// `BackgroundRemover`.
    BackgroundRemover,
    /// `ImageComparer`.
    ImageComparer,
    /// `IconConverter`.
    IconConverter,
    /// `ImageCombiner`.
    ImageCombiner,
    /// `ImageSplitter`.
    ImageSplitter,
    /// `ImageResizer`.
    ImageResizer,
    /// `ImageConverter`.
    ImageConverter,
    /// `ImageWatermark`.
    ImageWatermark,
    /// `ImageThumbnailer`.
    ImageThumbnailer,
    /// `VideoConverter`.
    VideoConverter,
    /// `VideoTrimmer`.
    VideoTrimmer,
    /// `VideoThumbnailer`.
    VideoThumbnailer,
    /// `AnalyzeImage`.
    AnalyzeImage,
    /// `OCR`.
    OCR,
    /// `QRCode`.
    QRCode,
    /// `QRCodeDecodeFromScreen`.
    QRCodeDecodeFromScreen,
    /// `QRCodeScanRegion`.
    QRCodeScanRegion,
    /// `HashCheck`.
    HashCheck,
    /// `Metadata`.
    Metadata,
    /// `StripMetadata`.
    StripMetadata,
    /// `IndexFolder`.
    IndexFolder,
    /// `ClipboardViewer`.
    ClipboardViewer,
    /// `BorderlessWindow`.
    BorderlessWindow,
    /// `ActiveWindowBorderless`.
    ActiveWindowBorderless,
    /// `ActiveWindowTopMost`.
    ActiveWindowTopMost,
    /// `InspectWindow`.
    InspectWindow,
    /// `NetworkMonitor`.
    NetworkMonitor,
    /// `MonitorTest`.
    MonitorTest,
    /// `DisableHotkeys`.
    DisableHotkeys,
    /// `OpenMainWindow`.
    OpenMainWindow,
    /// `OpenScreenshotsFolder`.
    OpenScreenshotsFolder,
    /// `OpenHistory`.
    OpenHistory,
    /// `OpenImageHistory`.
    OpenImageHistory,
    /// `ToggleActionsToolbar`.
    ToggleActionsToolbar,
    /// `ToggleTrayMenu`.
    ToggleTrayMenu,
    /// `ExitShareX`.
    ExitShareX,
    /// `AnimatedGifTrimmer`.
    AnimatedGifTrimmer,
    /// `StudioRecording`: records raw tracks and opens the Studio editor (X19).
    StudioRecording,
}

impl JobKind {
    /// Every job in original order (`None` first).
    pub const ALL: [JobKind; 83] = [
        JobKind::None,
        JobKind::FileUpload,
        JobKind::FolderUpload,
        JobKind::ClipboardUpload,
        JobKind::ClipboardUploadWithContentViewer,
        JobKind::UploadText,
        JobKind::UploadURL,
        JobKind::DragDropUpload,
        JobKind::ShortenURL,
        JobKind::StopUploads,
        JobKind::PrintScreen,
        JobKind::ActiveWindow,
        JobKind::CustomWindow,
        JobKind::ActiveMonitor,
        JobKind::RectangleRegion,
        JobKind::CustomRegion,
        JobKind::LastRegion,
        JobKind::ScrollingCapture,
        JobKind::AutoCapture,
        JobKind::StartAutoCapture,
        JobKind::StopAutoCapture,
        JobKind::ScreenRecorder,
        JobKind::ScreenRecorderActiveWindow,
        JobKind::ScreenRecorderCustomRegion,
        JobKind::StartScreenRecorder,
        JobKind::ScreenRecorderGIF,
        JobKind::ScreenRecorderGIFActiveWindow,
        JobKind::ScreenRecorderGIFCustomRegion,
        JobKind::StartScreenRecorderGIF,
        JobKind::StopScreenRecording,
        JobKind::PauseScreenRecording,
        JobKind::AbortScreenRecording,
        JobKind::ColorPicker,
        JobKind::ScreenColorPicker,
        JobKind::Ruler,
        JobKind::MouseHighlighter,
        JobKind::PinToScreen,
        JobKind::PinToScreenFromScreen,
        JobKind::PinToScreenFromClipboard,
        JobKind::PinToScreenFromFile,
        JobKind::PinToScreenCloseAll,
        JobKind::ImageEditor,
        JobKind::ImageBeautifier,
        JobKind::ImageEffects,
        JobKind::ImageViewer,
        JobKind::BackgroundRemover,
        JobKind::ImageComparer,
        JobKind::IconConverter,
        JobKind::ImageCombiner,
        JobKind::ImageSplitter,
        JobKind::ImageResizer,
        JobKind::ImageConverter,
        JobKind::ImageWatermark,
        JobKind::ImageThumbnailer,
        JobKind::VideoConverter,
        JobKind::VideoTrimmer,
        JobKind::VideoThumbnailer,
        JobKind::AnalyzeImage,
        JobKind::OCR,
        JobKind::QRCode,
        JobKind::QRCodeDecodeFromScreen,
        JobKind::QRCodeScanRegion,
        JobKind::HashCheck,
        JobKind::Metadata,
        JobKind::StripMetadata,
        JobKind::IndexFolder,
        JobKind::ClipboardViewer,
        JobKind::BorderlessWindow,
        JobKind::ActiveWindowBorderless,
        JobKind::ActiveWindowTopMost,
        JobKind::InspectWindow,
        JobKind::NetworkMonitor,
        JobKind::MonitorTest,
        JobKind::DisableHotkeys,
        JobKind::OpenMainWindow,
        JobKind::OpenScreenshotsFolder,
        JobKind::OpenHistory,
        JobKind::OpenImageHistory,
        JobKind::ToggleActionsToolbar,
        JobKind::ToggleTrayMenu,
        JobKind::ExitShareX,
        JobKind::AnimatedGifTrimmer,
        JobKind::StudioRecording,
    ];

    /// The data row of this job.
    pub const fn row(self) -> &'static JobRow {
        &JOB_TABLE[self as usize]
    }
}

/// Jobs other than `None`: the 81 original hotkey types and the Studio job.
pub const REAL_JOB_COUNT: usize = 82;

/// One row per job, indexed by the enum discriminant (a unit test checks the order).
pub const JOB_TABLE: [JobRow; 83] = [
    JobRow {
        name: "None",
        category: JobCategory::Unassigned,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.None",
        icon_key: "none",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "FileUpload",
        category: JobCategory::Upload,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.FileUpload",
        icon_key: "file-upload",
        requires: &[PlatformFeature::UploadHttp],
        default_workflow: false,
    },
    JobRow {
        name: "FolderUpload",
        category: JobCategory::Upload,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.FolderUpload",
        icon_key: "folder-upload",
        requires: &[PlatformFeature::UploadHttp],
        default_workflow: false,
    },
    JobRow {
        name: "ClipboardUpload",
        category: JobCategory::Upload,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.ClipboardUpload",
        icon_key: "clipboard-upload",
        requires: &[PlatformFeature::ClipboardImage, PlatformFeature::UploadHttp],
        default_workflow: false,
    },
    JobRow {
        name: "ClipboardUploadWithContentViewer",
        category: JobCategory::Upload,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.ClipboardUploadWithContentViewer",
        icon_key: "clipboard-upload-with-content-viewer",
        requires: &[PlatformFeature::ClipboardImage, PlatformFeature::UploadHttp],
        default_workflow: false,
    },
    JobRow {
        name: "UploadText",
        category: JobCategory::Upload,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.UploadText",
        icon_key: "upload-text",
        requires: &[PlatformFeature::UploadHttp],
        default_workflow: false,
    },
    JobRow {
        name: "UploadURL",
        category: JobCategory::Upload,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.UploadURL",
        icon_key: "upload-url",
        requires: &[PlatformFeature::UploadHttp],
        default_workflow: false,
    },
    JobRow {
        name: "DragDropUpload",
        category: JobCategory::Upload,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.DragDropUpload",
        icon_key: "drag-drop-upload",
        requires: &[PlatformFeature::UploadHttp],
        default_workflow: false,
    },
    JobRow {
        name: "ShortenURL",
        category: JobCategory::Upload,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.ShortenURL",
        icon_key: "shorten-url",
        requires: &[PlatformFeature::UploadHttp],
        default_workflow: false,
    },
    JobRow {
        name: "StopUploads",
        category: JobCategory::Upload,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.StopUploads",
        icon_key: "stop-uploads",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "PrintScreen",
        category: JobCategory::Capture,
        is_capture_job: true,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.PrintScreen",
        icon_key: "print-screen",
        requires: &[PlatformFeature::CaptureDisplays],
        default_workflow: true,
    },
    JobRow {
        name: "ActiveWindow",
        category: JobCategory::Capture,
        is_capture_job: true,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.ActiveWindow",
        icon_key: "active-window",
        requires: &[PlatformFeature::CaptureWindow],
        default_workflow: true,
    },
    JobRow {
        name: "CustomWindow",
        category: JobCategory::Capture,
        is_capture_job: true,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.CustomWindow",
        icon_key: "custom-window",
        requires: &[PlatformFeature::CaptureWindow],
        default_workflow: false,
    },
    JobRow {
        name: "ActiveMonitor",
        category: JobCategory::Capture,
        is_capture_job: true,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.ActiveMonitor",
        icon_key: "active-monitor",
        requires: &[PlatformFeature::CaptureDisplays],
        default_workflow: false,
    },
    JobRow {
        name: "RectangleRegion",
        category: JobCategory::Capture,
        is_capture_job: true,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.RectangleRegion",
        icon_key: "rectangle-region",
        requires: &[PlatformFeature::CaptureRegionOverlay],
        default_workflow: true,
    },
    JobRow {
        name: "CustomRegion",
        category: JobCategory::Capture,
        is_capture_job: true,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.CustomRegion",
        icon_key: "custom-region",
        requires: &[PlatformFeature::CaptureRegionOverlay],
        default_workflow: false,
    },
    JobRow {
        name: "LastRegion",
        category: JobCategory::Capture,
        is_capture_job: true,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.LastRegion",
        icon_key: "last-region",
        requires: &[PlatformFeature::CaptureRegionOverlay],
        default_workflow: false,
    },
    JobRow {
        name: "ScrollingCapture",
        category: JobCategory::Capture,
        is_capture_job: true,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.ScrollingCapture",
        icon_key: "scrolling-capture",
        requires: &[PlatformFeature::CaptureScrolling],
        default_workflow: false,
    },
    JobRow {
        name: "AutoCapture",
        category: JobCategory::Capture,
        is_capture_job: true,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.AutoCapture",
        icon_key: "auto-capture",
        requires: &[PlatformFeature::CaptureAuto],
        default_workflow: false,
    },
    JobRow {
        name: "StartAutoCapture",
        category: JobCategory::Capture,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.StartAutoCapture",
        icon_key: "start-auto-capture",
        requires: &[PlatformFeature::CaptureAuto],
        default_workflow: false,
    },
    JobRow {
        name: "StopAutoCapture",
        category: JobCategory::Capture,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.StopAutoCapture",
        icon_key: "stop-auto-capture",
        requires: &[PlatformFeature::CaptureAuto],
        default_workflow: false,
    },
    JobRow {
        name: "ScreenRecorder",
        category: JobCategory::Record,
        is_capture_job: false,
        is_recording_job: true,
        opens_tool: false,
        i18n_key: "job.ScreenRecorder",
        icon_key: "screen-recorder",
        requires: &[PlatformFeature::RecordVideo, PlatformFeature::Ffmpeg],
        default_workflow: true,
    },
    JobRow {
        name: "ScreenRecorderActiveWindow",
        category: JobCategory::Record,
        is_capture_job: false,
        is_recording_job: true,
        opens_tool: false,
        i18n_key: "job.ScreenRecorderActiveWindow",
        icon_key: "screen-recorder-active-window",
        requires: &[
            PlatformFeature::RecordVideo,
            PlatformFeature::Ffmpeg,
            PlatformFeature::WindowsDetect,
        ],
        default_workflow: false,
    },
    JobRow {
        name: "ScreenRecorderCustomRegion",
        category: JobCategory::Record,
        is_capture_job: false,
        is_recording_job: true,
        opens_tool: false,
        i18n_key: "job.ScreenRecorderCustomRegion",
        icon_key: "screen-recorder-custom-region",
        requires: &[PlatformFeature::RecordVideo, PlatformFeature::Ffmpeg],
        default_workflow: false,
    },
    JobRow {
        name: "StartScreenRecorder",
        category: JobCategory::Record,
        is_capture_job: false,
        is_recording_job: true,
        opens_tool: false,
        i18n_key: "job.StartScreenRecorder",
        icon_key: "start-screen-recorder",
        requires: &[PlatformFeature::RecordVideo, PlatformFeature::Ffmpeg],
        default_workflow: false,
    },
    JobRow {
        name: "ScreenRecorderGIF",
        category: JobCategory::Record,
        is_capture_job: false,
        is_recording_job: true,
        opens_tool: false,
        i18n_key: "job.ScreenRecorderGIF",
        icon_key: "screen-recorder-gif",
        requires: &[PlatformFeature::RecordGif, PlatformFeature::Ffmpeg],
        default_workflow: true,
    },
    JobRow {
        name: "ScreenRecorderGIFActiveWindow",
        category: JobCategory::Record,
        is_capture_job: false,
        is_recording_job: true,
        opens_tool: false,
        i18n_key: "job.ScreenRecorderGIFActiveWindow",
        icon_key: "screen-recorder-gif-active-window",
        requires: &[
            PlatformFeature::RecordGif,
            PlatformFeature::Ffmpeg,
            PlatformFeature::WindowsDetect,
        ],
        default_workflow: false,
    },
    JobRow {
        name: "ScreenRecorderGIFCustomRegion",
        category: JobCategory::Record,
        is_capture_job: false,
        is_recording_job: true,
        opens_tool: false,
        i18n_key: "job.ScreenRecorderGIFCustomRegion",
        icon_key: "screen-recorder-gif-custom-region",
        requires: &[PlatformFeature::RecordGif, PlatformFeature::Ffmpeg],
        default_workflow: false,
    },
    JobRow {
        name: "StartScreenRecorderGIF",
        category: JobCategory::Record,
        is_capture_job: false,
        is_recording_job: true,
        opens_tool: false,
        i18n_key: "job.StartScreenRecorderGIF",
        icon_key: "start-screen-recorder-gif",
        requires: &[PlatformFeature::RecordGif, PlatformFeature::Ffmpeg],
        default_workflow: false,
    },
    JobRow {
        name: "StopScreenRecording",
        category: JobCategory::Record,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.StopScreenRecording",
        icon_key: "stop-screen-recording",
        requires: &[PlatformFeature::RecordVideo],
        default_workflow: false,
    },
    JobRow {
        name: "PauseScreenRecording",
        category: JobCategory::Record,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.PauseScreenRecording",
        icon_key: "pause-screen-recording",
        requires: &[PlatformFeature::RecordVideo],
        default_workflow: false,
    },
    JobRow {
        name: "AbortScreenRecording",
        category: JobCategory::Record,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.AbortScreenRecording",
        icon_key: "abort-screen-recording",
        requires: &[PlatformFeature::RecordVideo],
        default_workflow: false,
    },
    JobRow {
        name: "ColorPicker",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.ColorPicker",
        icon_key: "color-picker",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "ScreenColorPicker",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.ScreenColorPicker",
        icon_key: "screen-color-picker",
        requires: &[PlatformFeature::OverlayScreenColorPicker],
        default_workflow: false,
    },
    JobRow {
        name: "Ruler",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.Ruler",
        icon_key: "ruler",
        requires: &[PlatformFeature::OverlayRuler],
        default_workflow: false,
    },
    JobRow {
        name: "MouseHighlighter",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.MouseHighlighter",
        icon_key: "mouse-highlighter",
        requires: &[PlatformFeature::OverlayMouseHighlighter],
        default_workflow: false,
    },
    JobRow {
        name: "PinToScreen",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.PinToScreen",
        icon_key: "pin-to-screen",
        requires: &[PlatformFeature::OverlayPin],
        default_workflow: false,
    },
    JobRow {
        name: "PinToScreenFromScreen",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.PinToScreenFromScreen",
        icon_key: "pin-to-screen-from-screen",
        requires: &[PlatformFeature::OverlayPin],
        default_workflow: false,
    },
    JobRow {
        name: "PinToScreenFromClipboard",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.PinToScreenFromClipboard",
        icon_key: "pin-to-screen-from-clipboard",
        requires: &[PlatformFeature::OverlayPin, PlatformFeature::ClipboardImage],
        default_workflow: false,
    },
    JobRow {
        name: "PinToScreenFromFile",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.PinToScreenFromFile",
        icon_key: "pin-to-screen-from-file",
        requires: &[PlatformFeature::OverlayPin],
        default_workflow: false,
    },
    JobRow {
        name: "PinToScreenCloseAll",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.PinToScreenCloseAll",
        icon_key: "pin-to-screen-close-all",
        requires: &[PlatformFeature::OverlayPin],
        default_workflow: false,
    },
    JobRow {
        name: "ImageEditor",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.ImageEditor",
        icon_key: "image-editor",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "ImageBeautifier",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.ImageBeautifier",
        icon_key: "image-beautifier",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "ImageEffects",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.ImageEffects",
        icon_key: "image-effects",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "ImageViewer",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.ImageViewer",
        icon_key: "image-viewer",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "BackgroundRemover",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.BackgroundRemover",
        icon_key: "background-remover",
        requires: &[PlatformFeature::BackgroundRemoval],
        default_workflow: false,
    },
    JobRow {
        name: "ImageComparer",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.ImageComparer",
        icon_key: "image-comparer",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "IconConverter",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.IconConverter",
        icon_key: "icon-converter",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "ImageCombiner",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.ImageCombiner",
        icon_key: "image-combiner",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "ImageSplitter",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.ImageSplitter",
        icon_key: "image-splitter",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "ImageResizer",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.ImageResizer",
        icon_key: "image-resizer",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "ImageConverter",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.ImageConverter",
        icon_key: "image-converter",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "ImageWatermark",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.ImageWatermark",
        icon_key: "image-watermark",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "ImageThumbnailer",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.ImageThumbnailer",
        icon_key: "image-thumbnailer",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "VideoConverter",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.VideoConverter",
        icon_key: "video-converter",
        requires: &[PlatformFeature::Ffmpeg],
        default_workflow: false,
    },
    JobRow {
        name: "VideoTrimmer",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.VideoTrimmer",
        icon_key: "video-trimmer",
        requires: &[PlatformFeature::Ffmpeg],
        default_workflow: false,
    },
    JobRow {
        name: "VideoThumbnailer",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.VideoThumbnailer",
        icon_key: "video-thumbnailer",
        requires: &[PlatformFeature::Ffmpeg],
        default_workflow: false,
    },
    JobRow {
        name: "AnalyzeImage",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.AnalyzeImage",
        icon_key: "analyze-image",
        requires: &[PlatformFeature::AiAnalysis],
        default_workflow: false,
    },
    JobRow {
        name: "OCR",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.OCR",
        icon_key: "ocr",
        requires: &[PlatformFeature::Ocr],
        default_workflow: false,
    },
    JobRow {
        name: "QRCode",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.QRCode",
        icon_key: "qr-code",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "QRCodeDecodeFromScreen",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.QRCodeDecodeFromScreen",
        icon_key: "qr-code-decode-from-screen",
        requires: &[PlatformFeature::CaptureDisplays],
        default_workflow: false,
    },
    JobRow {
        name: "QRCodeScanRegion",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.QRCodeScanRegion",
        icon_key: "qr-code-scan-region",
        requires: &[PlatformFeature::CaptureRegionOverlay],
        default_workflow: false,
    },
    JobRow {
        name: "HashCheck",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.HashCheck",
        icon_key: "hash-check",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "Metadata",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.Metadata",
        icon_key: "metadata",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "StripMetadata",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.StripMetadata",
        icon_key: "strip-metadata",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "IndexFolder",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.IndexFolder",
        icon_key: "index-folder",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "ClipboardViewer",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.ClipboardViewer",
        icon_key: "clipboard-viewer",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "BorderlessWindow",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.BorderlessWindow",
        icon_key: "borderless-window",
        requires: &[PlatformFeature::WindowBorderless],
        default_workflow: false,
    },
    JobRow {
        name: "ActiveWindowBorderless",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.ActiveWindowBorderless",
        icon_key: "active-window-borderless",
        requires: &[PlatformFeature::WindowBorderless],
        default_workflow: false,
    },
    JobRow {
        name: "ActiveWindowTopMost",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.ActiveWindowTopMost",
        icon_key: "active-window-top-most",
        requires: &[PlatformFeature::WindowTopmost],
        default_workflow: false,
    },
    JobRow {
        name: "InspectWindow",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.InspectWindow",
        icon_key: "inspect-window",
        requires: &[PlatformFeature::WindowInspect],
        default_workflow: false,
    },
    JobRow {
        name: "NetworkMonitor",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.NetworkMonitor",
        icon_key: "network-monitor",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "MonitorTest",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.MonitorTest",
        icon_key: "monitor-test",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "DisableHotkeys",
        category: JobCategory::Other,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.DisableHotkeys",
        icon_key: "disable-hotkeys",
        requires: &[PlatformFeature::HotkeysGlobal],
        default_workflow: false,
    },
    JobRow {
        name: "OpenMainWindow",
        category: JobCategory::Other,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.OpenMainWindow",
        icon_key: "open-main-window",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "OpenScreenshotsFolder",
        category: JobCategory::Other,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.OpenScreenshotsFolder",
        icon_key: "open-screenshots-folder",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "OpenHistory",
        category: JobCategory::Other,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.OpenHistory",
        icon_key: "open-history",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "OpenImageHistory",
        category: JobCategory::Other,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.OpenImageHistory",
        icon_key: "open-image-history",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "ToggleActionsToolbar",
        category: JobCategory::Other,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.ToggleActionsToolbar",
        icon_key: "toggle-actions-toolbar",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "ToggleTrayMenu",
        category: JobCategory::Other,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.ToggleTrayMenu",
        icon_key: "toggle-tray-menu",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "ExitShareX",
        category: JobCategory::Other,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: false,
        i18n_key: "job.ExitShareX",
        icon_key: "exit-share-x",
        requires: &[],
        default_workflow: false,
    },
    JobRow {
        name: "AnimatedGifTrimmer",
        category: JobCategory::Tools,
        is_capture_job: false,
        is_recording_job: false,
        opens_tool: true,
        i18n_key: "job.AnimatedGifTrimmer",
        icon_key: "animated-gif-trimmer",
        requires: &[PlatformFeature::Ffmpeg],
        default_workflow: false,
    },
    JobRow {
        name: "StudioRecording",
        category: JobCategory::Record,
        is_capture_job: false,
        is_recording_job: true,
        opens_tool: false,
        i18n_key: "job.StudioRecording",
        icon_key: "studio-recording",
        requires: &[PlatformFeature::RecordVideo, PlatformFeature::Ffmpeg],
        default_workflow: false,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Original order: `None`, `FileUpload` … `AnimatedGifTrimmer`; the Studio job (deviation X19) follows them.
    #[test]
    fn has_82_job_kinds_in_original_order() {
        // 82 members = None + the 81 original hotkey types, in the original order.
        assert_eq!(JobKind::ALL.len(), 82 + 1);
        assert_eq!(JobKind::ALL.len() - 1, REAL_JOB_COUNT);
        assert_eq!(JobKind::ALL[82], JobKind::StudioRecording);
        assert_eq!(JobKind::ALL[0], JobKind::None);
        assert_eq!(JobKind::ALL[1], JobKind::FileUpload);
        assert_eq!(JobKind::ALL[81], JobKind::AnimatedGifTrimmer);
    }

    /// Exactly one row per kind, in discriminant order, named like the serde string.
    #[test]
    fn table_rows_match_their_kind_and_serde_name() {
        // Walk every kind and compare the row name with the serialised name.
        for kind in JobKind::ALL {
            let json = serde_json::to_string(&kind).unwrap();
            assert_eq!(json, format!("\"{}\"", kind.row().name));
            assert_eq!(serde_json::from_str::<JobKind>(&json).unwrap(), kind);
        }
    }

    #[test]
    fn categorises_jobs() {
        // Flags and per-category counts from the TS catalog test.
        assert!(JobKind::PrintScreen.row().is_capture_job);
        assert!(JobKind::ScreenRecorderGIF.row().is_recording_job);
        assert!(JobKind::ColorPicker.row().opens_tool);
        let count = |c: JobCategory| JobKind::ALL.iter().filter(|k| k.row().category == c).count();
        assert_eq!(count(JobCategory::Upload), 9);
        assert_eq!(count(JobCategory::Record), 12);
    }

    #[test]
    fn unknown_names_do_not_deserialize() {
        assert!(serde_json::from_str::<JobKind>("\"Nope\"").is_err());
    }
}
