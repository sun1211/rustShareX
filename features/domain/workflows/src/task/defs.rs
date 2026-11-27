//! The page tables of the task settings window, generated from `$TS task-pages.ts` (S-SET-02). Do not edit by hand.

use sx_settings_model::build::*;
use sx_settings_model::{Condition, Lit, Page};

/// One page as the default settings show it, with the section a workflow can override.
pub struct Def {
    /// The page (default mode).
    pub page: Page,
    /// The section the page belongs to (`general`, `image`, ...), when a workflow can override it.
    pub owner: Option<&'static str>,
    /// Whether this page opens its section (the override card goes first).
    pub head: bool,
}

const MEMBERS_BMPBITDEPTH: [&str; 3] = ["Automatic", "Bit32", "Bit24"];
const MEMBERS_CAMERACAPTURERESOLUTION: [&str; 3] = ["Size640x480", "Size1280x720", "Size1920x1080"];
const MEMBERS_CAMERAOVERLAYPOSITION: [&str; 4] = ["TopLeft", "TopRight", "BottomLeft", "BottomRight"];
const MEMBERS_CAMERAOVERLAYSHAPE: [&str; 2] = ["Rectangle", "Circle"];
const MEMBERS_EIMAGEFORMAT: [&str; 4] = ["PNG", "JPEG", "GIF", "BMP"];
const MEMBERS_FILEEXISTACTION: [&str; 4] = ["Ask", "Overwrite", "UniqueName", "Cancel"];
const MEMBERS_GIFQUALITY: [&str; 5] = ["Default", "Bit8", "Bit4", "Grayscale", "Adaptive"];
const MEMBERS_IMAGECONTENTALIGNMENT: [&str; 9] = [
    "TopLeft",
    "TopCenter",
    "TopRight",
    "MiddleLeft",
    "MiddleCenter",
    "MiddleRight",
    "BottomLeft",
    "BottomCenter",
    "BottomRight",
];
const MEMBERS_MOUSEHIGHLIGHTMODE: [&str; 2] = ["Circle", "Ripple"];
const MEMBERS_PNGBITDEPTH: [&str; 4] = ["Default", "Automatic", "Bit32", "Bit24"];
const MEMBERS_REGIONCAPTUREACTION: [&str; 8] = [
    "None",
    "CancelCapture",
    "RemoveShapeCancelCapture",
    "RemoveShape",
    "SwapToolType",
    "CaptureFullscreen",
    "CaptureActiveMonitor",
    "CaptureLastRegion",
];
const MEMBERS_TOASTCLICKACTION: [&str; 12] = [
    "CloseNotification",
    "AnnotateImage",
    "CopyImageToClipboard",
    "CopyFile",
    "CopyFilePath",
    "CopyUrl",
    "OpenFile",
    "OpenFolder",
    "OpenUrl",
    "Upload",
    "PinToScreen",
    "DeleteFile",
];

/// The task page first (workflows only), then the other pages in navigation order.
pub fn defs() -> Vec<Def> {
    vec![
        Def {
            page: page(
                "t-task",
                vec![
                    card(
                        "t-task",
                        vec![job("t-job", "Job"), text("t-description", "Description")],
                    ),
                    card(
                        "t-task-after-capture",
                        vec![
                            check("t-useDefaultAfterCaptureJob", "UseDefaultAfterCaptureJob").inverted(),
                            custom(
                                "t-afterCaptureJob",
                                "after-capture-flags",
                                Some("AfterCaptureJob"),
                            )
                            .enabled(Condition::Is("UseDefaultAfterCaptureJob", Lit::Bool(false))),
                        ],
                    ),
                    card(
                        "t-task-after-upload",
                        vec![
                            check("t-useDefaultAfterUploadJob", "UseDefaultAfterUploadJob").inverted(),
                            custom("t-afterUploadJob", "after-upload-flags", Some("AfterUploadJob"))
                                .enabled(Condition::Is("UseDefaultAfterUploadJob", Lit::Bool(false))),
                        ],
                    ),
                    card(
                        "t-task-destinations",
                        vec![
                            check("t-useDefaultDestinations", "UseDefaultDestinations").inverted(),
                            action("t-destinations", "destinations"),
                        ],
                    ),
                    card(
                        "t-task-accounts",
                        vec![
                            check("t-overrideFTP", "OverrideFTP"),
                            number("t-ftpIndex", "FTPIndex", 0.0, 9999.0)
                                .enabled(Condition::Key("OverrideFTP")),
                            check("t-overrideCustomUploader", "OverrideCustomUploader"),
                            number("t-customUploaderIndex", "CustomUploaderIndex", 0.0, 9999.0)
                                .enabled(Condition::Key("OverrideCustomUploader")),
                        ],
                    ),
                    card(
                        "t-task-folder",
                        vec![
                            check("t-overrideScreenshotsFolder", "OverrideScreenshotsFolder"),
                            text("t-screenshotsFolder", "ScreenshotsFolder")
                                .enabled(Condition::Key("OverrideScreenshotsFolder")),
                        ],
                    ),
                ],
            ),
            owner: None,
            head: false,
        },
        Def {
            page: page(
                "t-general",
                vec![card(
                    "t-general-upload-result",
                    vec![action("t-generalDestinations", "destinations")],
                )],
            ),
            owner: Some("general"),
            head: true,
        },
        Def {
            page: page(
                "t-general-notifications",
                vec![
                    card(
                        "t-sounds",
                        vec![
                            check("t-playSoundAfterCapture", "GeneralSettings.PlaySoundAfterCapture"),
                            check("t-playSoundAfterUpload", "GeneralSettings.PlaySoundAfterUpload"),
                            check("t-playSoundAfterAction", "GeneralSettings.PlaySoundAfterAction"),
                        ],
                    ),
                    card(
                        "t-toast",
                        vec![
                            check(
                                "t-showToast",
                                "GeneralSettings.ShowToastNotificationAfterTaskCompleted",
                            ),
                            number(
                                "t-toastDuration",
                                "GeneralSettings.ToastWindowDuration",
                                0.0,
                                60.0,
                            )
                            .step(0.10)
                            .enabled(Condition::Key(
                                "GeneralSettings.ShowToastNotificationAfterTaskCompleted",
                            )),
                            number(
                                "t-toastFade",
                                "GeneralSettings.ToastWindowFadeDuration",
                                0.0,
                                10.0,
                            )
                            .step(0.10)
                            .enabled(Condition::Key(
                                "GeneralSettings.ShowToastNotificationAfterTaskCompleted",
                            )),
                            select_of(
                                "t-toastPlacement",
                                "GeneralSettings.ToastWindowPlacement",
                                &MEMBERS_IMAGECONTENTALIGNMENT,
                            )
                            .enabled(Condition::Key(
                                "GeneralSettings.ShowToastNotificationAfterTaskCompleted",
                            )),
                            custom("t-toastSize", "size", Some("GeneralSettings.ToastWindowSize")).enabled(
                                Condition::Key("GeneralSettings.ShowToastNotificationAfterTaskCompleted"),
                            ),
                            select_of(
                                "t-toastLeft",
                                "GeneralSettings.ToastWindowLeftClickAction",
                                &MEMBERS_TOASTCLICKACTION,
                            )
                            .enabled(Condition::Key(
                                "GeneralSettings.ShowToastNotificationAfterTaskCompleted",
                            )),
                            select_of(
                                "t-toastRight",
                                "GeneralSettings.ToastWindowRightClickAction",
                                &MEMBERS_TOASTCLICKACTION,
                            )
                            .enabled(Condition::Key(
                                "GeneralSettings.ShowToastNotificationAfterTaskCompleted",
                            )),
                            select_of(
                                "t-toastMiddle",
                                "GeneralSettings.ToastWindowMiddleClickAction",
                                &MEMBERS_TOASTCLICKACTION,
                            )
                            .enabled(Condition::Key(
                                "GeneralSettings.ShowToastNotificationAfterTaskCompleted",
                            )),
                            number(
                                "t-toastButtonSize",
                                "GeneralSettings.ToastWindowButtonSize",
                                16.0,
                                128.0,
                            )
                            .enabled(Condition::Key(
                                "GeneralSettings.ShowToastNotificationAfterTaskCompleted",
                            )),
                            custom(
                                "t-toastButtons",
                                "notification-buttons",
                                Some("GeneralSettings.ToastWindowButtons"),
                            )
                            .enabled(Condition::Key(
                                "GeneralSettings.ShowToastNotificationAfterTaskCompleted",
                            )),
                            check("t-toastAutoHide", "GeneralSettings.ToastWindowAutoHide").enabled(
                                Condition::Key("GeneralSettings.ShowToastNotificationAfterTaskCompleted"),
                            ),
                            check(
                                "t-disableNotificationsOnFullscreen",
                                "GeneralSettings.DisableNotificationsOnFullscreen",
                            )
                            .enabled(Condition::Key(
                                "GeneralSettings.ShowToastNotificationAfterTaskCompleted",
                            )),
                        ],
                    ),
                    card(
                        "t-custom-sounds",
                        vec![
                            check("t-useCustomCaptureSound", "GeneralSettings.UseCustomCaptureSound"),
                            custom(
                                "t-customCaptureSoundPath",
                                "path:sound",
                                Some("GeneralSettings.CustomCaptureSoundPath"),
                            )
                            .enabled(Condition::Key("GeneralSettings.UseCustomCaptureSound")),
                            check(
                                "t-useCustomTaskCompletedSound",
                                "GeneralSettings.UseCustomTaskCompletedSound",
                            ),
                            custom(
                                "t-customTaskCompletedSoundPath",
                                "path:sound",
                                Some("GeneralSettings.CustomTaskCompletedSoundPath"),
                            )
                            .enabled(Condition::Key("GeneralSettings.UseCustomTaskCompletedSound")),
                            check(
                                "t-useCustomActionCompletedSound",
                                "GeneralSettings.UseCustomActionCompletedSound",
                            ),
                            custom(
                                "t-customActionCompletedSoundPath",
                                "path:sound",
                                Some("GeneralSettings.CustomActionCompletedSoundPath"),
                            )
                            .enabled(Condition::Key("GeneralSettings.UseCustomActionCompletedSound")),
                            check("t-useCustomErrorSound", "GeneralSettings.UseCustomErrorSound"),
                            custom(
                                "t-customErrorSoundPath",
                                "path:sound",
                                Some("GeneralSettings.CustomErrorSoundPath"),
                            )
                            .enabled(Condition::Key("GeneralSettings.UseCustomErrorSound")),
                        ],
                    ),
                ],
            )
            .child_of("t-general"),
            owner: Some("general"),
            head: false,
        },
        Def {
            page: page(
                "t-image",
                vec![
                    card(
                        "t-quality",
                        vec![
                            select_of(
                                "t-imageFormat",
                                "ImageSettings.ImageFormat",
                                &MEMBERS_EIMAGEFORMAT,
                            ),
                            select_of(
                                "t-imagePNGBitDepth",
                                "ImageSettings.ImagePNGBitDepth",
                                &MEMBERS_PNGBITDEPTH,
                            )
                            .visible(Condition::Is("ImageSettings.ImageFormat", Lit::Str("PNG"))),
                            number(
                                "t-imagePNGCompressionLevel",
                                "ImageSettings.ImagePNGCompressionLevel",
                                0.0,
                                9.0,
                            )
                            .hinted()
                            .visible(Condition::Is("ImageSettings.ImageFormat", Lit::Str("PNG"))),
                            select_labelled(
                                "t-imagePNGFilter",
                                "ImageSettings.ImagePNGFilter",
                                &[
                                    ("AllFilters", "Automatic"),
                                    ("None", "None"),
                                    ("Sub", "Sub"),
                                    ("Up", "Up"),
                                    ("Avg", "Average"),
                                    ("Paeth", "Paeth"),
                                ],
                            )
                            .visible(Condition::Is("ImageSettings.ImageFormat", Lit::Str("PNG"))),
                            number("t-imageJPEGQuality", "ImageSettings.ImageJPEGQuality", 0.0, 100.0)
                                .visible(Condition::Is("ImageSettings.ImageFormat", Lit::Str("JPEG"))),
                            select_labelled(
                                "t-imageJPEGSubsampling",
                                "ImageSettings.ImageJPEGSubsampling",
                                &[
                                    ("Downsample420", "4:2:0 (smaller files)"),
                                    ("Downsample422", "4:2:2"),
                                    ("Downsample444", "4:4:4 (best color)"),
                                ],
                            )
                            .hinted()
                            .visible(Condition::Is("ImageSettings.ImageFormat", Lit::Str("JPEG"))),
                            select_of(
                                "t-imageGIFQuality",
                                "ImageSettings.ImageGIFQuality",
                                &MEMBERS_GIFQUALITY,
                            )
                            .visible(Condition::Is("ImageSettings.ImageFormat", Lit::Str("GIF"))),
                            select_of(
                                "t-imageBMPBitDepth",
                                "ImageSettings.ImageBMPBitDepth",
                                &MEMBERS_BMPBITDEPTH,
                            )
                            .visible(Condition::Is("ImageSettings.ImageFormat", Lit::Str("BMP"))),
                            select_of(
                                "t-fileExistAction",
                                "ImageSettings.FileExistAction",
                                &MEMBERS_FILEEXISTACTION,
                            ),
                        ],
                    ),
                    card(
                        "t-auto-jpeg",
                        vec![
                            check("t-imageAutoUseJPEG", "ImageSettings.ImageAutoUseJPEG").visible(
                                Condition::Not(Box::new(Condition::Is(
                                    "ImageSettings.ImageFormat",
                                    Lit::Str("JPEG"),
                                ))),
                            ),
                            number(
                                "t-imageAutoUseJPEGSize",
                                "ImageSettings.ImageAutoUseJPEGSize",
                                0.0,
                                2147483647.0,
                            )
                            .visible(Condition::Not(Box::new(Condition::Is(
                                "ImageSettings.ImageFormat",
                                Lit::Str("JPEG"),
                            ))))
                            .enabled(Condition::Key("ImageSettings.ImageAutoUseJPEG")),
                            check("t-imageAutoJPEGQuality", "ImageSettings.ImageAutoJPEGQuality")
                                .visible(Condition::Not(Box::new(Condition::Is(
                                    "ImageSettings.ImageFormat",
                                    Lit::Str("JPEG"),
                                ))))
                                .enabled(Condition::Key("ImageSettings.ImageAutoUseJPEG")),
                        ],
                    ),
                ],
            ),
            owner: Some("image"),
            head: true,
        },
        Def {
            page: page(
                "t-image-effects",
                vec![card(
                    "t-effects",
                    vec![
                        check(
                            "t-showImageEffectsWindowAfterCapture",
                            "ImageSettings.ShowImageEffectsWindowAfterCapture",
                        ),
                        check(
                            "t-imageEffectOnlyRegionCapture",
                            "ImageSettings.ImageEffectOnlyRegionCapture",
                        ),
                        check("t-useRandomImageEffect", "ImageSettings.UseRandomImageEffect"),
                        action("t-imageEffectsConfig", "image-effects-config"),
                        note("t-effectsHint"),
                    ],
                )],
            )
            .child_of("t-image"),
            owner: Some("image"),
            head: false,
        },
        Def {
            page: page(
                "t-image-thumbnail",
                vec![card(
                    "t-thumbnail",
                    vec![
                        number("t-thumbnailWidth", "ImageSettings.ThumbnailWidth", 0.0, 10000.0),
                        number("t-thumbnailHeight", "ImageSettings.ThumbnailHeight", 0.0, 10000.0),
                        text("t-thumbnailName", "ImageSettings.ThumbnailName"),
                        note("t-thumbnailPreview"),
                        check("t-thumbnailCheckSize", "ImageSettings.ThumbnailCheckSize"),
                    ],
                )],
            )
            .child_of("t-image"),
            owner: Some("image"),
            head: false,
        },
        Def {
            page: page(
                "t-capture",
                vec![
                    card(
                        "t-screenshots",
                        vec![
                            check("t-showCursor", "CaptureSettings.ShowCursor").needs("capture.cursor"),
                            number("t-screenshotDelay", "CaptureSettings.ScreenshotDelay", 0.0, 60.0)
                                .step(0.10),
                            check("t-captureTransparent", "CaptureSettings.CaptureTransparent")
                                .needs("capture.transparent-window"),
                            check("t-captureShadow", "CaptureSettings.CaptureShadow")
                                .on(&["windows"])
                                .enabled(Condition::Key("CaptureSettings.CaptureTransparent")),
                            number(
                                "t-captureShadowOffset",
                                "CaptureSettings.CaptureShadowOffset",
                                0.0,
                                1000.0,
                            )
                            .on(&["windows"])
                            .enabled(Condition::Key("CaptureSettings.CaptureTransparent")),
                            check("t-captureClientArea", "CaptureSettings.CaptureClientArea")
                                .on(&["windows"]),
                            check(
                                "t-captureAutoHideTaskbar",
                                "CaptureSettings.CaptureAutoHideTaskbar",
                            )
                            .on(&["windows"]),
                            check(
                                "t-captureAutoHideDesktopIcons",
                                "CaptureSettings.CaptureAutoHideDesktopIcons",
                            )
                            .needs("desktop.icons"),
                        ],
                    ),
                    card(
                        "t-preconfigured-region",
                        vec![custom(
                            "t-captureCustomRegion",
                            "region",
                            Some("CaptureSettings.CaptureCustomRegion"),
                        )],
                    ),
                    card(
                        "t-preconfigured",
                        vec![text(
                            "t-captureCustomWindow",
                            "CaptureSettings.CaptureCustomWindow",
                        )],
                    ),
                ],
            ),
            owner: Some("capture"),
            head: true,
        },
        Def {
            page: page(
                "t-capture-region",
                vec![
                    card(
                        "t-selection",
                        vec![
                            check(
                                "t-quickCapture",
                                "CaptureSettings.RegionCaptureOptions.QuickCapture",
                            ),
                            check(
                                "t-detectWindows",
                                "CaptureSettings.RegionCaptureOptions.DetectWindows",
                            )
                            .needs("windows.detect"),
                            check(
                                "t-detectControls",
                                "CaptureSettings.RegionCaptureOptions.DetectControls",
                            )
                            .needs("windows.detect")
                            .enabled(Condition::Key(
                                "CaptureSettings.RegionCaptureOptions.DetectWindows",
                            )),
                            check(
                                "t-activeMonitorMode",
                                "CaptureSettings.RegionCaptureOptions.ActiveMonitorMode",
                            ),
                            number(
                                "t-backgroundDimStrength",
                                "CaptureSettings.RegionCaptureOptions.BackgroundDimStrength",
                                0.0,
                                100.0,
                            ),
                        ],
                    ),
                    card(
                        "t-mouse",
                        vec![
                            select_of(
                                "t-regionRight",
                                "CaptureSettings.RegionCaptureOptions.RegionCaptureActionRightClick",
                                &MEMBERS_REGIONCAPTUREACTION,
                            ),
                            select_of(
                                "t-regionMiddle",
                                "CaptureSettings.RegionCaptureOptions.RegionCaptureActionMiddleClick",
                                &MEMBERS_REGIONCAPTUREACTION,
                            ),
                            select_of(
                                "t-regionX1",
                                "CaptureSettings.RegionCaptureOptions.RegionCaptureActionX1Click",
                                &MEMBERS_REGIONCAPTUREACTION,
                            ),
                            select_of(
                                "t-regionX2",
                                "CaptureSettings.RegionCaptureOptions.RegionCaptureActionX2Click",
                                &MEMBERS_REGIONCAPTUREACTION,
                            ),
                        ],
                    ),
                    card(
                        "t-info",
                        vec![
                            check("t-showInfo", "CaptureSettings.RegionCaptureOptions.ShowInfo"),
                            check(
                                "t-useCustomInfoText",
                                "CaptureSettings.RegionCaptureOptions.UseCustomInfoText",
                            ),
                            text(
                                "t-customInfoText",
                                "CaptureSettings.RegionCaptureOptions.CustomInfoText",
                            )
                            .enabled(Condition::Key(
                                "CaptureSettings.RegionCaptureOptions.UseCustomInfoText",
                            )),
                            check(
                                "t-showMagnifier",
                                "CaptureSettings.RegionCaptureOptions.ShowMagnifier",
                            ),
                            check(
                                "t-useSquareMagnifier",
                                "CaptureSettings.RegionCaptureOptions.UseSquareMagnifier",
                            )
                            .enabled(Condition::Key(
                                "CaptureSettings.RegionCaptureOptions.ShowMagnifier",
                            )),
                            number(
                                "t-magnifierSize",
                                "CaptureSettings.RegionCaptureOptions.MagnifierSize",
                                20.0,
                                1000.0,
                            )
                            .enabled(Condition::Key(
                                "CaptureSettings.RegionCaptureOptions.ShowMagnifier",
                            )),
                            number(
                                "t-magnifierPixelCount",
                                "CaptureSettings.RegionCaptureOptions.MagnifierPixelCount",
                                3.0,
                                301.0,
                            )
                            .enabled(Condition::Key(
                                "CaptureSettings.RegionCaptureOptions.ShowMagnifier",
                            )),
                            check(
                                "t-showCenterCrosshair",
                                "CaptureSettings.RegionCaptureOptions.ShowCenterCrosshair",
                            ),
                            check(
                                "t-showScreenCrosshair",
                                "CaptureSettings.RegionCaptureOptions.ShowScreenCrosshair",
                            ),
                        ],
                    ),
                ],
            )
            .child_of("t-capture"),
            owner: Some("capture"),
            head: false,
        },
        Def {
            page: page(
                "t-capture-screen-recorder",
                vec![
                    card(
                        "t-recording",
                        vec![
                            number("t-screenRecordFPS", "CaptureSettings.ScreenRecordFPS", 1.0, 120.0),
                            number("t-giffps", "CaptureSettings.GIFFPS", 1.0, 30.0),
                            check(
                                "t-screenRecordShowCursor",
                                "CaptureSettings.ScreenRecordShowCursor",
                            ),
                            check(
                                "t-screenRecordMouseHighlighter",
                                "CaptureSettings.ScreenRecordMouseHighlighter",
                            ),
                            action("t-mouseHighlighterOptions", "navigate:tools-mouse-highlighter"),
                            check("t-screenRecordShowTimer", "CaptureSettings.ScreenRecordShowTimer"),
                            check(
                                "t-screenRecordShowButtonLabels",
                                "CaptureSettings.ScreenRecordShowButtonLabels",
                            ),
                            check(
                                "t-screenRecordStartDelayEnabled",
                                "CaptureSettings.ScreenRecordStartDelayEnabled",
                            ),
                            number(
                                "t-screenRecordStartDelay",
                                "CaptureSettings.ScreenRecordStartDelay",
                                0.0,
                                3600.0,
                            )
                            .step(0.10)
                            .enabled(Condition::Key("CaptureSettings.ScreenRecordStartDelayEnabled")),
                            check(
                                "t-screenRecordFixedDuration",
                                "CaptureSettings.ScreenRecordFixedDuration",
                            ),
                            number(
                                "t-screenRecordDuration",
                                "CaptureSettings.ScreenRecordDuration",
                                0.0,
                                86400.0,
                            )
                            .step(0.10)
                            .enabled(Condition::Key("CaptureSettings.ScreenRecordFixedDuration")),
                        ],
                    ),
                    card(
                        "t-encoding",
                        vec![
                            check("t-screenRecordShowBar", "CaptureSettings.ScreenRecordShowBar"),
                            check(
                                "t-screenRecordRequireHardwareEncoder",
                                "CaptureSettings.ScreenRecordRequireHardwareEncoder",
                            ),
                            number(
                                "t-screenRecordVideoBitrate",
                                "CaptureSettings.ScreenRecordVideoBitrate",
                                100.0,
                                200000.0,
                            )
                            .step(100.0),
                            check(
                                "t-screenRecordSystemAudio",
                                "CaptureSettings.ScreenRecordSystemAudio",
                            )
                            .needs("record.system-audio"),
                            custom(
                                "t-screenRecordSystemAudioDeviceId",
                                "list:system-audio",
                                Some("CaptureSettings.ScreenRecordSystemAudioDeviceId"),
                            )
                            .needs("record.system-audio")
                            .enabled(Condition::Key("CaptureSettings.ScreenRecordSystemAudio")),
                            check(
                                "t-screenRecordMicrophone",
                                "CaptureSettings.ScreenRecordMicrophone",
                            )
                            .needs("record.microphone"),
                            custom(
                                "t-screenRecordMicrophoneDeviceId",
                                "list:microphones",
                                Some("CaptureSettings.ScreenRecordMicrophoneDeviceId"),
                            )
                            .needs("record.microphone")
                            .enabled(Condition::Key("CaptureSettings.ScreenRecordMicrophone")),
                            check(
                                "t-screenRecordTwoPassEncoding",
                                "CaptureSettings.ScreenRecordTwoPassEncoding",
                            ),
                            check(
                                "t-screenRecordAskConfirmationOnAbort",
                                "CaptureSettings.ScreenRecordAskConfirmationOnAbort",
                            ),
                            action("t-ffmpegOptions", "ffmpeg-options"),
                        ],
                    ),
                    card(
                        "t-camera",
                        vec![
                            check("t-screenRecordCamera", "CaptureSettings.ScreenRecordCamera"),
                            custom(
                                "t-screenRecordCameraDeviceId",
                                "list:cameras",
                                Some("CaptureSettings.ScreenRecordCameraDeviceId"),
                            )
                            .enabled(Condition::Key("CaptureSettings.ScreenRecordCamera")),
                            select_of(
                                "t-screenRecordCameraResolution",
                                "CaptureSettings.ScreenRecordCameraResolution",
                                &MEMBERS_CAMERACAPTURERESOLUTION,
                            )
                            .enabled(Condition::Key("CaptureSettings.ScreenRecordCamera")),
                            number(
                                "t-screenRecordCameraFPS",
                                "CaptureSettings.ScreenRecordCameraFPS",
                                1.0,
                                60.0,
                            )
                            .enabled(Condition::Key("CaptureSettings.ScreenRecordCamera")),
                            select_of(
                                "t-screenRecordCameraPosition",
                                "CaptureSettings.ScreenRecordCameraPosition",
                                &MEMBERS_CAMERAOVERLAYPOSITION,
                            )
                            .enabled(Condition::Key("CaptureSettings.ScreenRecordCamera")),
                            number(
                                "t-screenRecordCameraWidthPercent",
                                "CaptureSettings.ScreenRecordCameraWidthPercent",
                                5.0,
                                50.0,
                            )
                            .enabled(Condition::Key("CaptureSettings.ScreenRecordCamera")),
                            select_of(
                                "t-screenRecordCameraShape",
                                "CaptureSettings.ScreenRecordCameraShape",
                                &MEMBERS_CAMERAOVERLAYSHAPE,
                            )
                            .enabled(Condition::Key("CaptureSettings.ScreenRecordCamera")),
                            number(
                                "t-screenRecordCameraMargin",
                                "CaptureSettings.ScreenRecordCameraMargin",
                                0.0,
                                1000.0,
                            )
                            .enabled(Condition::Key("CaptureSettings.ScreenRecordCamera")),
                        ],
                    ),
                ],
            )
            .child_of("t-capture"),
            owner: Some("capture"),
            head: false,
        },
        Def {
            page: page(
                "t-capture-ocr",
                vec![card(
                    "t-ocr",
                    vec![
                        custom(
                            "t-ocrLanguage",
                            "list:ocr-languages",
                            Some("CaptureSettings.OCROptions.Language"),
                        ),
                        check("t-ocrSilent", "CaptureSettings.OCROptions.Silent"),
                        check("t-ocrAutoCopy", "CaptureSettings.OCROptions.AutoCopy")
                            .enabled(Condition::Key("CaptureSettings.OCROptions.Silent")),
                        check(
                            "t-ocrCloseWindow",
                            "CaptureSettings.OCROptions.CloseWindowAfterOpeningServiceLink",
                        ),
                        action("t-ocrHelp", "ocr-help"),
                    ],
                )],
            )
            .child_of("t-capture"),
            owner: Some("capture"),
            head: false,
        },
        Def {
            page: page(
                "t-upload",
                vec![card("t-upload-note", vec![note("t-uploadHint")])],
            ),
            owner: Some("upload"),
            head: true,
        },
        Def {
            page: page(
                "t-upload-file-naming",
                vec![
                    card(
                        "t-name-patterns",
                        vec![
                            custom(
                                "t-nameFormatPattern",
                                "name-pattern",
                                Some("UploadSettings.NameFormatPattern"),
                            ),
                            custom(
                                "t-nameFormatPatternActiveWindow",
                                "name-pattern",
                                Some("UploadSettings.NameFormatPatternActiveWindow"),
                            ),
                            check(
                                "t-fileUploadUseNamePattern",
                                "UploadSettings.FileUploadUseNamePattern",
                            ),
                            check(
                                "t-fileUploadReplaceProblematicCharacters",
                                "UploadSettings.FileUploadReplaceProblematicCharacters",
                            ),
                        ],
                    ),
                    card(
                        "t-time-zone",
                        vec![
                            check("t-useCustomTimeZone", "UploadSettings.UseCustomTimeZone"),
                            custom(
                                "t-customTimeZone",
                                "list:time-zones",
                                Some("UploadSettings.CustomTimeZone"),
                            )
                            .enabled(Condition::Key("UploadSettings.UseCustomTimeZone")),
                        ],
                    ),
                    card(
                        "t-url-replacement",
                        vec![
                            check("t-urlRegexReplace", "UploadSettings.URLRegexReplace"),
                            text(
                                "t-urlRegexReplacePattern",
                                "UploadSettings.URLRegexReplacePattern",
                            )
                            .enabled(Condition::Key("UploadSettings.URLRegexReplace")),
                            text(
                                "t-urlRegexReplaceReplacement",
                                "UploadSettings.URLRegexReplaceReplacement",
                            )
                            .enabled(Condition::Key("UploadSettings.URLRegexReplace")),
                        ],
                    ),
                ],
            )
            .child_of("t-upload"),
            owner: Some("upload"),
            head: false,
        },
        Def {
            page: page(
                "t-upload-clipboard",
                vec![card(
                    "t-clipboard-content",
                    vec![
                        check(
                            "t-clipboardUploadURLContents",
                            "UploadSettings.ClipboardUploadURLContents",
                        ),
                        check(
                            "t-clipboardUploadShortenURL",
                            "UploadSettings.ClipboardUploadShortenURL",
                        ),
                        check(
                            "t-clipboardUploadShareURL",
                            "UploadSettings.ClipboardUploadShareURL",
                        ),
                        check(
                            "t-clipboardUploadAutoIndexFolder",
                            "UploadSettings.ClipboardUploadAutoIndexFolder",
                        ),
                    ],
                )],
            )
            .child_of("t-upload"),
            owner: Some("upload"),
            head: false,
        },
        Def {
            page: page(
                "t-upload-filters",
                vec![card(
                    "t-filters",
                    vec![custom(
                        "t-uploaderFilters",
                        "uploader-filters",
                        Some("UploadSettings.UploaderFilters"),
                    )],
                )],
            )
            .child_of("t-upload"),
            owner: Some("upload"),
            head: false,
        },
        Def {
            page: page(
                "t-tools",
                vec![card(
                    "t-color-picker",
                    vec![
                        text("t-colorFormat", "ToolsSettings.ScreenColorPickerOptions.Format"),
                        text(
                            "t-colorFormatCtrl",
                            "ToolsSettings.ScreenColorPickerOptions.FormatCtrl",
                        ),
                        text(
                            "t-colorInfoText",
                            "ToolsSettings.ScreenColorPickerOptions.InfoText",
                        ),
                        check(
                            "t-colorShowMagnifier",
                            "ToolsSettings.ScreenColorPickerOptions.ShowMagnifier",
                        ),
                    ],
                )],
            ),
            owner: Some("tools"),
            head: true,
        },
        Def {
            page: page(
                "t-tools-image-editor",
                vec![card(
                    "t-editor",
                    vec![
                        check(
                            "t-rememberWindowState",
                            "ToolsSettings.ImageEditorOptions.RememberWindowState",
                        ),
                        check(
                            "t-showExitConfirmation",
                            "ToolsSettings.ImageEditorOptions.ShowExitConfirmation",
                        ),
                        check(
                            "t-zoomToFitOnOpen",
                            "ToolsSettings.ImageEditorOptions.ZoomToFitOnOpen",
                        ),
                        check("t-quickCrop", "ToolsSettings.ImageEditorOptions.QuickCrop"),
                        check(
                            "t-autoCloseEditorOnTask",
                            "ToolsSettings.ImageEditorOptions.AutoCloseEditorOnTask",
                        ),
                        check(
                            "t-autoCopyImageToClipboard",
                            "ToolsSettings.ImageEditorOptions.AutoCopyImageToClipboard",
                        ),
                        check(
                            "t-showInsertImageDialog",
                            "ToolsSettings.ImageEditorOptions.ShowInsertImageDialog",
                        ),
                        check(
                            "t-showNotifications",
                            "ToolsSettings.ImageEditorOptions.ShowNotifications",
                        ),
                        custom(
                            "t-toolbarItems",
                            "toolbar-customization",
                            Some("ToolsSettings.ImageEditorOptions.ToolbarItems"),
                        ),
                    ],
                )],
            )
            .child_of("t-tools"),
            owner: Some("tools"),
            head: false,
        },
        Def {
            page: page(
                "t-tools-mouse-highlighter",
                vec![card(
                    "t-highlighter",
                    vec![
                        select_of(
                            "t-highlightMode",
                            "ToolsSettings.MouseHighlighterOptions.Mode",
                            &MEMBERS_MOUSEHIGHLIGHTMODE,
                        ),
                        check(
                            "t-highlightPrimaryClicks",
                            "ToolsSettings.MouseHighlighterOptions.HighlightPrimaryClicks",
                        ),
                        custom(
                            "t-primaryColor",
                            "color:#A636A9E1",
                            Some("ToolsSettings.MouseHighlighterOptions.PrimaryColor"),
                        )
                        .enabled(Condition::Key(
                            "ToolsSettings.MouseHighlighterOptions.HighlightPrimaryClicks",
                        )),
                        check(
                            "t-showPrimaryReleaseCrosshairs",
                            "ToolsSettings.MouseHighlighterOptions.ShowPrimaryReleaseCrosshairs",
                        )
                        .visible(Condition::Is(
                            "ToolsSettings.MouseHighlighterOptions.Mode",
                            Lit::Str("Ripple"),
                        ))
                        .enabled(Condition::Key(
                            "ToolsSettings.MouseHighlighterOptions.HighlightPrimaryClicks",
                        )),
                        check(
                            "t-highlightSecondaryClicks",
                            "ToolsSettings.MouseHighlighterOptions.HighlightSecondaryClicks",
                        ),
                        custom(
                            "t-secondaryColor",
                            "color:#A659B86A",
                            Some("ToolsSettings.MouseHighlighterOptions.SecondaryColor"),
                        )
                        .enabled(Condition::Key(
                            "ToolsSettings.MouseHighlighterOptions.HighlightSecondaryClicks",
                        )),
                        check(
                            "t-showSecondaryReleaseCrosshairs",
                            "ToolsSettings.MouseHighlighterOptions.ShowSecondaryReleaseCrosshairs",
                        )
                        .visible(Condition::Is(
                            "ToolsSettings.MouseHighlighterOptions.Mode",
                            Lit::Str("Ripple"),
                        ))
                        .enabled(Condition::Key(
                            "ToolsSettings.MouseHighlighterOptions.HighlightSecondaryClicks",
                        )),
                        check(
                            "t-highlightMiddleClicks",
                            "ToolsSettings.MouseHighlighterOptions.HighlightMiddleClicks",
                        ),
                        custom(
                            "t-middleColor",
                            "color:#A6F2C14E",
                            Some("ToolsSettings.MouseHighlighterOptions.MiddleColor"),
                        )
                        .enabled(Condition::Key(
                            "ToolsSettings.MouseHighlighterOptions.HighlightMiddleClicks",
                        )),
                        check(
                            "t-showMiddleReleaseCrosshairs",
                            "ToolsSettings.MouseHighlighterOptions.ShowMiddleReleaseCrosshairs",
                        )
                        .visible(Condition::Is(
                            "ToolsSettings.MouseHighlighterOptions.Mode",
                            Lit::Str("Ripple"),
                        ))
                        .enabled(Condition::Key(
                            "ToolsSettings.MouseHighlighterOptions.HighlightMiddleClicks",
                        )),
                        custom(
                            "t-alwaysColor",
                            "color:#00000000",
                            Some("ToolsSettings.MouseHighlighterOptions.AlwaysColor"),
                        )
                        .hinted()
                        .visible(Condition::Is(
                            "ToolsSettings.MouseHighlighterOptions.Mode",
                            Lit::Str("Circle"),
                        )),
                        number(
                            "t-highlightRadius",
                            "ToolsSettings.MouseHighlighterOptions.Radius",
                            5.0,
                            500.0,
                        )
                        .visible(Condition::Is(
                            "ToolsSettings.MouseHighlighterOptions.Mode",
                            Lit::Str("Circle"),
                        )),
                        number(
                            "t-highlightFadeDelay",
                            "ToolsSettings.MouseHighlighterOptions.FadeDelay",
                            0.0,
                            10000.0,
                        )
                        .step(10.0)
                        .visible(Condition::Is(
                            "ToolsSettings.MouseHighlighterOptions.Mode",
                            Lit::Str("Circle"),
                        )),
                        number(
                            "t-highlightFadeDuration",
                            "ToolsSettings.MouseHighlighterOptions.FadeDuration",
                            0.0,
                            10000.0,
                        )
                        .step(10.0)
                        .visible(Condition::Is(
                            "ToolsSettings.MouseHighlighterOptions.Mode",
                            Lit::Str("Circle"),
                        )),
                        number(
                            "t-rippleSize",
                            "ToolsSettings.MouseHighlighterOptions.RippleSize",
                            10.0,
                            300.0,
                        )
                        .visible(Condition::Is(
                            "ToolsSettings.MouseHighlighterOptions.Mode",
                            Lit::Str("Ripple"),
                        )),
                        number(
                            "t-rippleIntensity",
                            "ToolsSettings.MouseHighlighterOptions.RippleIntensity",
                            0.15,
                            1.35,
                        )
                        .step(0.05)
                        .visible(Condition::Is(
                            "ToolsSettings.MouseHighlighterOptions.Mode",
                            Lit::Str("Ripple"),
                        )),
                        number(
                            "t-rippleDuration",
                            "ToolsSettings.MouseHighlighterOptions.RippleDuration",
                            60.0,
                            2000.0,
                        )
                        .step(10.0)
                        .visible(Condition::Is(
                            "ToolsSettings.MouseHighlighterOptions.Mode",
                            Lit::Str("Ripple"),
                        )),
                        check(
                            "t-followCursorWhileHeld",
                            "ToolsSettings.MouseHighlighterOptions.FollowCursorWhileHeld",
                        )
                        .visible(Condition::Is(
                            "ToolsSettings.MouseHighlighterOptions.Mode",
                            Lit::Str("Ripple"),
                        )),
                        check(
                            "t-highlighterAutoActivate",
                            "ToolsSettings.MouseHighlighterOptions.AutoActivate",
                        ),
                    ],
                )],
            )
            .child_of("t-tools"),
            owner: Some("tools"),
            head: false,
        },
        Def {
            page: page(
                "t-actions",
                vec![card(
                    "t-actions",
                    vec![
                        custom("t-externalPrograms", "actions", Some("ExternalPrograms")),
                        note("t-actionsHint"),
                    ],
                )],
            ),
            owner: Some("actions"),
            head: true,
        },
        Def {
            page: page(
                "t-watch-folders",
                vec![card(
                    "t-watch",
                    vec![
                        check("t-watchFolderEnabled", "WatchFolderEnabled").needs("watch-folders"),
                        custom("t-watchFolderList", "watch-folders", Some("WatchFolderList"))
                            .needs("watch-folders"),
                    ],
                )],
            ),
            owner: None,
            head: false,
        },
        Def {
            page: page(
                "t-advanced",
                vec![
                    card(
                        "t-adv-general",
                        vec![
                            check(
                                "t-processImagesDuringFileUpload",
                                "AdvancedSettings.ProcessImagesDuringFileUpload",
                            ),
                            check(
                                "t-processImagesDuringClipboardUpload",
                                "AdvancedSettings.ProcessImagesDuringClipboardUpload",
                            ),
                            check(
                                "t-processImagesDuringExtensionUpload",
                                "AdvancedSettings.ProcessImagesDuringExtensionUpload",
                            ),
                            check(
                                "t-useAfterCaptureTasksDuringFileUpload",
                                "AdvancedSettings.UseAfterCaptureTasksDuringFileUpload",
                            ),
                            check("t-textTaskSaveAsFile", "AdvancedSettings.TextTaskSaveAsFile"),
                            check("t-autoClearClipboard", "AdvancedSettings.AutoClearClipboard"),
                        ],
                    ),
                    card(
                        "t-adv-capture",
                        vec![check(
                            "t-regionCaptureDisableAnnotation",
                            "AdvancedSettings.RegionCaptureDisableAnnotation",
                        )],
                    ),
                    card(
                        "t-adv-upload",
                        vec![
                            custom(
                                "t-imageExtensions",
                                "string-list",
                                Some("AdvancedSettings.ImageExtensions"),
                            ),
                            custom(
                                "t-textExtensions",
                                "string-list",
                                Some("AdvancedSettings.TextExtensions"),
                            ),
                            check("t-earlyCopyURL", "AdvancedSettings.EarlyCopyURL"),
                        ],
                    ),
                    card(
                        "t-adv-upload-text",
                        vec![
                            text("t-textFileExtension", "AdvancedSettings.TextFileExtension"),
                            text("t-textFormat", "AdvancedSettings.TextFormat"),
                            text("t-textCustom", "AdvancedSettings.TextCustom"),
                            check(
                                "t-textCustomEncodeInput",
                                "AdvancedSettings.TextCustomEncodeInput",
                            ),
                        ],
                    ),
                    card(
                        "t-adv-after-upload",
                        vec![
                            check("t-resultForceHTTPS", "AdvancedSettings.ResultForceHTTPS"),
                            text(
                                "t-clipboardContentFormat",
                                "AdvancedSettings.ClipboardContentFormat",
                            ),
                            text(
                                "t-balloonTipContentFormat",
                                "AdvancedSettings.BalloonTipContentFormat",
                            ),
                            text("t-openURLFormat", "AdvancedSettings.OpenURLFormat"),
                            number(
                                "t-autoShortenURLLength",
                                "AdvancedSettings.AutoShortenURLLength",
                                0.0,
                                100000.0,
                            ),
                            check(
                                "t-autoCloseAfterUploadForm",
                                "AdvancedSettings.AutoCloseAfterUploadForm",
                            ),
                        ],
                    ),
                    card(
                        "t-adv-name",
                        vec![
                            number(
                                "t-namePatternMaxLength",
                                "AdvancedSettings.NamePatternMaxLength",
                                0.0,
                                1000.0,
                            ),
                            number(
                                "t-namePatternMaxTitleLength",
                                "AdvancedSettings.NamePatternMaxTitleLength",
                                0.0,
                                1000.0,
                            ),
                        ],
                    ),
                ],
            ),
            owner: Some("advanced"),
            head: true,
        },
    ]
}
