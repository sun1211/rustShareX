//! Jobs whose handler arrives with a later card. `jobs.status` reports them as "not yet ported" instead of
//! "unhandled"; the list must be empty at the R9 gate (R4-05). Remove a row in the card that adds its handler.

use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_kernel::Request;

/// Each card with the jobs it will handle.
pub const PENDING: &[(&str, &[JobKind])] = &[
    (
        "R7-04",
        &[
            JobKind::FileUpload,
            JobKind::FolderUpload,
            JobKind::ClipboardUpload,
            JobKind::ClipboardUploadWithContentViewer,
            JobKind::UploadText,
            JobKind::UploadURL,
            JobKind::DragDropUpload,
            JobKind::ShortenURL,
        ],
    ),
    (
        "R5-10",
        &[
            JobKind::PrintScreen,
            JobKind::ActiveWindow,
            JobKind::CustomWindow,
            JobKind::ActiveMonitor,
            JobKind::RectangleRegion,
            JobKind::CustomRegion,
            JobKind::LastRegion,
        ],
    ),
    ("R8-05", &[JobKind::ScrollingCapture]),
    (
        "R8-03",
        &[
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
        ],
    ),
    (
        "R9-03",
        &[
            JobKind::ColorPicker,
            JobKind::ScreenColorPicker,
            JobKind::Ruler,
            JobKind::MouseHighlighter,
        ],
    ),
    (
        "R6-06",
        &[
            JobKind::PinToScreen,
            JobKind::PinToScreenFromScreen,
            JobKind::PinToScreenFromClipboard,
            JobKind::PinToScreenFromFile,
            JobKind::PinToScreenCloseAll,
            JobKind::ImageViewer,
        ],
    ),
    ("R6-04", &[JobKind::ImageEditor, JobKind::ImageBeautifier]),
    ("R6-05", &[JobKind::ImageEffects]),
    ("R9-02", &[JobKind::BackgroundRemover, JobKind::AnalyzeImage]),
    (
        "R9-05",
        &[
            JobKind::ImageComparer,
            JobKind::IconConverter,
            JobKind::ImageCombiner,
            JobKind::ImageSplitter,
            JobKind::ImageResizer,
            JobKind::ImageConverter,
            JobKind::ImageWatermark,
            JobKind::ImageThumbnailer,
        ],
    ),
    (
        "R8-07",
        &[
            JobKind::VideoConverter,
            JobKind::VideoTrimmer,
            JobKind::VideoThumbnailer,
        ],
    ),
    ("R8-08", &[JobKind::AnimatedGifTrimmer]),
    ("R9-01", &[JobKind::OCR]),
    (
        "R9-04",
        &[
            JobKind::QRCode,
            JobKind::QRCodeDecodeFromScreen,
            JobKind::QRCodeScanRegion,
            JobKind::HashCheck,
            JobKind::Metadata,
            JobKind::StripMetadata,
            JobKind::IndexFolder,
        ],
    ),
    (
        "R9-06",
        &[
            JobKind::ClipboardViewer,
            JobKind::BorderlessWindow,
            JobKind::ActiveWindowBorderless,
            JobKind::ActiveWindowTopMost,
            JobKind::InspectWindow,
            JobKind::NetworkMonitor,
            JobKind::MonitorTest,
        ],
    ),
    ("R5-09", &[JobKind::DisableHotkeys]),
];

/// One `jobs.mark_pending` request per card of [`PENDING`], dispatched by the composition root after start-up.
pub fn pending_requests(origin: Origin) -> Vec<Request> {
    PENDING
        .iter()
        .map(|(card, jobs)| {
            Request::new("jobs.mark_pending", origin)
                .params(serde_json::json!({ "jobs": jobs, "card": card }))
        })
        .collect()
}
