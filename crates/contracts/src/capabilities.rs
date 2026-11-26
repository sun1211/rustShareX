//! Platform differences as data (ADR 0004, architect §4.5): the UI hides unsupported features and disables
//! unavailable ones; shared code never branches on the platform.
//!
//! Original: none. Ported from: `$TS interfaces/capabilities.ts`.
//! The dynamic `ffmpeg.encoder.<name>` features are added by R2-10 (one per encoder the installed FFmpeg reports).

use serde::{Deserialize, Serialize};

/// A fixed platform feature; the serde name is the `$TS` string.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PlatformFeature {
    /// `capture.displays`.
    #[serde(rename = "capture.displays")]
    CaptureDisplays,
    /// `capture.window`.
    #[serde(rename = "capture.window")]
    CaptureWindow,
    /// `capture.region-overlay`.
    #[serde(rename = "capture.region-overlay")]
    CaptureRegionOverlay,
    /// `capture.region-in-frame`.
    #[serde(rename = "capture.region-in-frame")]
    CaptureRegionInFrame,
    /// `capture.scrolling`.
    #[serde(rename = "capture.scrolling")]
    CaptureScrolling,
    /// `capture.auto`.
    #[serde(rename = "capture.auto")]
    CaptureAuto,
    /// `capture.transparent-window`.
    #[serde(rename = "capture.transparent-window")]
    CaptureTransparentWindow,
    /// `capture.cursor`.
    #[serde(rename = "capture.cursor")]
    CaptureCursor,
    /// `capture.hdr`.
    #[serde(rename = "capture.hdr")]
    CaptureHdr,
    /// `windows.detect`.
    #[serde(rename = "windows.detect")]
    WindowsDetect,
    /// `cursor.warp`.
    #[serde(rename = "cursor.warp")]
    CursorWarp,
    /// `hotkeys.global`.
    #[serde(rename = "hotkeys.global")]
    HotkeysGlobal,
    /// `tray`.
    #[serde(rename = "tray")]
    Tray,
    /// `taskbar.progress`.
    #[serde(rename = "taskbar.progress")]
    TaskbarProgress,
    /// `desktop.icons`.
    #[serde(rename = "desktop.icons")]
    DesktopIcons,
    /// `fullscreen-detect`.
    #[serde(rename = "fullscreen-detect")]
    FullscreenDetect,
    /// `record.video`.
    #[serde(rename = "record.video")]
    RecordVideo,
    /// `record.gif`.
    #[serde(rename = "record.gif")]
    RecordGif,
    /// `record.audio-only`.
    #[serde(rename = "record.audio-only")]
    RecordAudioOnly,
    /// `record.system-audio`.
    #[serde(rename = "record.system-audio")]
    RecordSystemAudio,
    /// `record.microphone`.
    #[serde(rename = "record.microphone")]
    RecordMicrophone,
    /// `record.camera`.
    #[serde(rename = "record.camera")]
    RecordCamera,
    /// `overlay.perDisplay`.
    #[serde(rename = "overlay.perDisplay")]
    OverlayPerDisplay,
    /// `overlay.pin`.
    #[serde(rename = "overlay.pin")]
    OverlayPin,
    /// `overlay.ruler`.
    #[serde(rename = "overlay.ruler")]
    OverlayRuler,
    /// `overlay.mouse-highlighter`.
    #[serde(rename = "overlay.mouse-highlighter")]
    OverlayMouseHighlighter,
    /// `overlay.screen-color-picker`.
    #[serde(rename = "overlay.screen-color-picker")]
    OverlayScreenColorPicker,
    /// `window.inspect`.
    #[serde(rename = "window.inspect")]
    WindowInspect,
    /// `window.borderless`.
    #[serde(rename = "window.borderless")]
    WindowBorderless,
    /// `window.topmost`.
    #[serde(rename = "window.topmost")]
    WindowTopmost,
    /// `wallpaper.read`.
    #[serde(rename = "wallpaper.read")]
    WallpaperRead,
    /// `clipboard.image`.
    #[serde(rename = "clipboard.image")]
    ClipboardImage,
    /// `clipboard.files`.
    #[serde(rename = "clipboard.files")]
    ClipboardFiles,
    /// `clipboard.alt-format`.
    #[serde(rename = "clipboard.alt-format")]
    ClipboardAltFormat,
    /// `upload.http`.
    #[serde(rename = "upload.http")]
    UploadHttp,
    /// `upload.ftp`.
    #[serde(rename = "upload.ftp")]
    UploadFtp,
    /// `upload.sftp`.
    #[serde(rename = "upload.sftp")]
    UploadSftp,
    /// `upload.smtp`.
    #[serde(rename = "upload.smtp")]
    UploadSmtp,
    /// `fs.write-path`.
    #[serde(rename = "fs.write-path")]
    FsWritePath,
    /// `ocr`.
    #[serde(rename = "ocr")]
    Ocr,
    /// `background-removal`.
    #[serde(rename = "background-removal")]
    BackgroundRemoval,
    /// `ai-analysis`.
    #[serde(rename = "ai-analysis")]
    AiAnalysis,
    /// `ffmpeg`.
    #[serde(rename = "ffmpeg")]
    Ffmpeg,
    /// `print`.
    #[serde(rename = "print")]
    Print,
    /// `print.printer-select`.
    #[serde(rename = "print.printer-select")]
    PrintPrinterSelect,
    /// `actions.external-programs`.
    #[serde(rename = "actions.external-programs")]
    ActionsExternalPrograms,
    /// `watch-folders`.
    #[serde(rename = "watch-folders")]
    WatchFolders,
    /// `share-target`.
    #[serde(rename = "share-target")]
    ShareTarget,
    /// `explorer-integration`.
    #[serde(rename = "explorer-integration")]
    ExplorerIntegration,
    /// `native-messaging`.
    #[serde(rename = "native-messaging")]
    NativeMessaging,
    /// `update.self`.
    #[serde(rename = "update.self")]
    UpdateSelf,
    /// `policies`.
    #[serde(rename = "policies")]
    Policies,
}

impl PlatformFeature {
    /// Every fixed feature in `$TS` order.
    pub const ALL: [PlatformFeature; 52] = [
        PlatformFeature::CaptureDisplays,
        PlatformFeature::CaptureWindow,
        PlatformFeature::CaptureRegionOverlay,
        PlatformFeature::CaptureRegionInFrame,
        PlatformFeature::CaptureScrolling,
        PlatformFeature::CaptureAuto,
        PlatformFeature::CaptureTransparentWindow,
        PlatformFeature::CaptureCursor,
        PlatformFeature::CaptureHdr,
        PlatformFeature::WindowsDetect,
        PlatformFeature::CursorWarp,
        PlatformFeature::HotkeysGlobal,
        PlatformFeature::Tray,
        PlatformFeature::TaskbarProgress,
        PlatformFeature::DesktopIcons,
        PlatformFeature::FullscreenDetect,
        PlatformFeature::RecordVideo,
        PlatformFeature::RecordGif,
        PlatformFeature::RecordAudioOnly,
        PlatformFeature::RecordSystemAudio,
        PlatformFeature::RecordMicrophone,
        PlatformFeature::RecordCamera,
        PlatformFeature::OverlayPerDisplay,
        PlatformFeature::OverlayPin,
        PlatformFeature::OverlayRuler,
        PlatformFeature::OverlayMouseHighlighter,
        PlatformFeature::OverlayScreenColorPicker,
        PlatformFeature::WindowInspect,
        PlatformFeature::WindowBorderless,
        PlatformFeature::WindowTopmost,
        PlatformFeature::WallpaperRead,
        PlatformFeature::ClipboardImage,
        PlatformFeature::ClipboardFiles,
        PlatformFeature::ClipboardAltFormat,
        PlatformFeature::UploadHttp,
        PlatformFeature::UploadFtp,
        PlatformFeature::UploadSftp,
        PlatformFeature::UploadSmtp,
        PlatformFeature::FsWritePath,
        PlatformFeature::Ocr,
        PlatformFeature::BackgroundRemoval,
        PlatformFeature::AiAnalysis,
        PlatformFeature::Ffmpeg,
        PlatformFeature::Print,
        PlatformFeature::PrintPrinterSelect,
        PlatformFeature::ActionsExternalPrograms,
        PlatformFeature::WatchFolders,
        PlatformFeature::ShareTarget,
        PlatformFeature::ExplorerIntegration,
        PlatformFeature::NativeMessaging,
        PlatformFeature::UpdateSelf,
        PlatformFeature::Policies,
    ];
}

/// How well the platform supports a feature.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SupportLevel {
    /// Works as in the original.
    Full,
    /// Works with documented limits.
    Partial,
    /// Not available (the default for every feature a platform does not list).
    #[default]
    None,
}

/// One row of a platform capability table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capability {
    /// The feature.
    pub feature: PlatformFeature,
    /// Its support level.
    pub level: SupportLevel,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn features_serialize_as_the_ts_strings() {
        assert_eq!(
            serde_json::to_string(&PlatformFeature::CaptureRegionOverlay).unwrap(),
            "\"capture.region-overlay\""
        );
        assert_eq!(
            serde_json::to_string(&PlatformFeature::OverlayPerDisplay).unwrap(),
            "\"overlay.perDisplay\""
        );
        assert_eq!(
            serde_json::from_str::<PlatformFeature>("\"ffmpeg\"").unwrap(),
            PlatformFeature::Ffmpeg
        );
    }

    #[test]
    fn all_52_features_round_trip_and_are_unique() {
        let mut seen = std::collections::BTreeSet::new();
        // Each feature must survive a JSON round trip and appear once.
        for f in PlatformFeature::ALL {
            let json = serde_json::to_string(&f).unwrap();
            assert_eq!(serde_json::from_str::<PlatformFeature>(&json).unwrap(), f);
            assert!(seen.insert(json));
        }
        assert_eq!(seen.len(), 52);
    }

    #[test]
    fn unlisted_support_defaults_to_none() {
        assert_eq!(SupportLevel::default(), SupportLevel::None);
    }
}
