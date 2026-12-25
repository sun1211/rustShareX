//! The desktop's platform capability table (architect §4.5): one row per platform feature, built per OS so a test can
//! compose it and prove that no job of the catalog is refused by mistake.
//!
//! Original: none. Ported from: `$TS apps/desktop/src/main/desktop-capabilities.ts`.

use std::collections::BTreeMap;
use sx_contracts::capabilities::{Capability, PlatformFeature, SupportLevel};
use sx_contracts::os::Os;
use sx_feature_recording::ffmpeg::source::Arch;

/// Every platform feature with its support level; a feature the desktop does not list is `None`.
pub type CapabilityTable = BTreeMap<PlatformFeature, SupportLevel>;

/// The first macOS version whose ScreenCaptureKit records system audio.
pub const MACOS_SYSTEM_AUDIO_MIN: u32 = 13;

/// What the table depends on.
#[derive(Clone, Copy, Debug)]
pub struct DesktopCapabilityInput {
    /// The running OS.
    pub os: Os,
    /// The native window backends work in this session: window detection, cursor warp, borderless, topmost.
    pub helper_available: bool,
    /// A Wayland session: no global hotkeys, no region overlay.
    pub wayland: bool,
    /// The clipboard adapter can read and write file lists.
    pub clipboard_files: bool,
    /// The helper answered the `cursor` command (cursor image, hotspot and position).
    pub cursor_image: bool,
    /// macOS major version; system audio needs ScreenCaptureKit audio (macOS 13+). `None` means "assume new".
    pub macos_major: Option<u32>,
    /// CPU architecture; background removal has no Intel macOS runtime.
    pub arch: Option<Arch>,
}

/// The major number of a version text such as "13.4.1"; `None` when it does not start with a number.
pub fn major_version_of(version: &str) -> Option<u32> {
    // Only the leading digits count, as the major part of "13.4.1" is "13".
    let digits: String = version
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// The capability table of the desktop for `input`.
pub fn desktop_capabilities(input: DesktopCapabilityInput) -> CapabilityTable {
    use PlatformFeature as F;
    use SupportLevel::{Full, None as No, Partial};
    let mac = input.os == Os::Macos;
    let linux = input.os == Os::Linux;
    // The level a flag gives.
    let full_if = |on: bool| if on { Full } else { No };
    // Every feature starts unsupported; the rows below raise it.
    let mut table: CapabilityTable = PlatformFeature::ALL.iter().map(|f| (*f, No)).collect();
    let rows = [
        // Linux trays depend on the desktop environment.
        (F::Tray, if linux { Partial } else { Full }),
        (F::HotkeysGlobal, full_if(!input.wayland)),
        (F::CaptureDisplays, Full),
        (F::TaskbarProgress, Full),
        (F::CaptureRegionOverlay, full_if(!input.wayland)),
        (F::OverlayPin, Full),
        // Only a helper that answered the `cursor` command lets the cursor be drawn.
        (F::CaptureCursor, full_if(input.cursor_image)),
        (F::ClipboardImage, Full),
        (F::FsWritePath, Full),
        (F::OverlayRuler, Full),
        (F::OverlayScreenColorPicker, Full),
        // Only the macOS helper draws the highlighter above all windows.
        (F::OverlayMouseHighlighter, if mac { Full } else { Partial }),
        // The onnx runtime ships no Intel macOS binary.
        (
            F::BackgroundRemoval,
            full_if(!(mac && input.arch == Some(Arch::X64))),
        ),
        (F::AiAnalysis, Full),
        (F::Ocr, Full),
        (F::Print, Full),
        (F::PrintPrinterSelect, Full),
        (F::NativeMessaging, Full),
        (F::ExplorerIntegration, Full),
        (F::UpdateSelf, Full),
        (F::UploadHttp, Full),
        (F::UploadFtp, Full),
        (F::UploadSftp, Full),
        (F::UploadSmtp, Full),
        (F::ActionsExternalPrograms, Full),
        (F::WatchFolders, Full),
        // macOS reads the managed preferences; the others stay partial until proven on their OS.
        (F::Policies, if mac { Full } else { Partial }),
        // Recording and auto capture run through FFmpeg; its absence is handled by the download prompt.
        (F::Ffmpeg, Full),
        (F::RecordVideo, Full),
        (F::RecordGif, Full),
        (F::RecordAudioOnly, Full),
        (F::RecordMicrophone, Full),
        (F::RecordCamera, Full),
        (F::CaptureAuto, Full),
        // Linux knows only the gsettings desktops.
        (F::WallpaperRead, if linux { Partial } else { Full }),
        // Scrolling capture needs the window list and the input synthesizer, which come with the native backends.
        (F::CaptureScrolling, full_if(input.helper_available)),
        (F::ClipboardFiles, full_if(input.clipboard_files)),
    ];
    table.extend(rows);
    // System audio: macOS 13+ through the helper (an unknown version is assumed new), PulseAudio on Linux.
    if mac
        && input.helper_available
        && input.macos_major.unwrap_or(MACOS_SYSTEM_AUDIO_MIN) >= MACOS_SYSTEM_AUDIO_MIN
    {
        table.insert(F::RecordSystemAudio, Full);
    }
    // WASAPI loopback comes with the native backends.
    if input.os == Os::Windows && input.helper_available {
        table.insert(F::RecordSystemAudio, Full);
    }
    // PulseAudio monitors give a partial answer.
    if linux {
        table.insert(F::RecordSystemAudio, Partial);
    }
    // Only the helper can enumerate and control other apps' windows.
    if input.helper_available {
        table.extend([
            (F::WindowsDetect, Full),
            (F::CaptureWindow, Full),
            (F::CursorWarp, Partial),
            // The OS offers no public API to restyle another app's window, so the jobs explain the limit.
            (F::WindowInspect, Partial),
            (F::WindowBorderless, Partial),
            (F::WindowTopmost, Partial),
        ]);
    }
    table
}

/// Applies the helper's answer to the `cursor` probe after the table was built: the table assumed a helper that
/// knows the command, so only a "no" changes it, in place, and `announce` tells the windows once.
pub fn settle_cursor_capability(
    answered: bool,
    table: &mut CapabilityTable,
    rebuild: impl Fn(bool) -> CapabilityTable,
    mut announce: impl FnMut(&CapabilityTable),
) {
    // The helper knows `cursor`: the table was right.
    if answered {
        return;
    }
    // An old helper: the cursor is off everywhere from now on.
    table.extend(rebuild(false));
    announce(table);
}

/// The rows the jobs feature takes (`jobs.configure`).
pub fn rows(table: &CapabilityTable) -> Vec<Capability> {
    table
        .iter()
        .map(|(feature, level)| Capability {
            feature: *feature,
            level: *level,
        })
        .collect()
}
