//! The 90 window kinds of the shell and their static data (architect §7.10, App. B §3).
//!
//! Original: none (WinForms forms). Ported from: `$TS packages/ui-dom/src/windows/registry.ts` (`WINDOW_KINDS`,
//! `windowKindFromSearch`). The ids are the `$TS` kinds, so an E2E `openWindow("<kind>")` maps one to one. The
//! accessibility root id of each kind is the lower-case id of its screen (`s-com-01`); `main` keeps the id the
//! walking skeleton and its E2E suites already anchor on. `studio`, `studio-hud` and `studio-webcam` are not `$TS` kinds (deviation X19).

/// How the shell treats a window (architect §7.10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ViewportClass {
    /// A document or settings window the user keeps open.
    Normal,
    /// A small utility window opened from a menu or a task.
    Tool,
    /// A frameless window that covers a display; pre-created and parked, never released.
    Overlay,
    /// A short-lived notification window.
    Toast,
}

/// The static description of one window kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewportSpec {
    /// The `$TS` kind and the stable window id.
    pub id: &'static str,
    /// The accessibility id of the window's root node.
    pub root: &'static str,
    /// How the shell treats it.
    pub class: ViewportClass,
    /// Default content size in UI units; the screen's card refines it when it registers its window.
    pub size: (u32, u32),
    /// The smallest size the user can drag the window to; `None` when the screen's spec gives no minimum. A width-only
    /// minimum ("min 360, height to content") has height 0, which limits nothing.
    pub min_size: Option<(u32, u32)>,
}

/// Declares the enum, the table and the lookups from one list, so a kind cannot be added to one and not the other.
macro_rules! window_kinds {
    // A row without `min` has no minimum size
    (@min) => {
        None
    };
    // A row with `min W, H` has that minimum size
    (@min $mw:literal, $mh:literal) => {
        Some(($mw, $mh))
    };
    ($($variant:ident => ($id:literal, $root:literal, $class:ident, $w:literal, $h:literal $(, min $mw:literal, $mh:literal)?)),+ $(,)?) => {
        /// A window the shell can show.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum ViewportKind {
            $(
                #[doc = concat!("The `", $id, "` window.")]
                $variant,
            )+
        }

        impl ViewportKind {
            /// Every kind, in the `$TS` registry order.
            pub const ALL: &'static [ViewportKind] = &[$(ViewportKind::$variant),+];

            /// The static data of the kind.
            pub const fn spec(self) -> &'static ViewportSpec {
                // One row per kind; the table is indexed by the discriminant
                const SPECS: &[ViewportSpec] = &[
                    $(ViewportSpec {
                        id: $id,
                        root: $root,
                        class: ViewportClass::$class,
                        size: ($w, $h),
                        min_size: window_kinds!(@min $($mw, $mh)?),
                    }),+
                ];
                &SPECS[self as usize]
            }
        }
    };
}

// Sizes (plan Stage F, F1): the `Window:` line of the screen in `docs/design/screens/*.md` gives the default size and
// the minimum (`min W, H`). The video converter, video thumbnailer, image converter, image watermark, OCR and auto
// capture follow `$TS` instead (`apps/desktop/src/main/video-tools-windows.ts`, `pipeline.ts`), taller than the design.
// A screen that gives only a width ("height to content") keeps the height it had; its minimum, if any, has height 0.
// The main window is created by eframe in `apps/desktop`, so its minimum size (760 x 480) is set there.
// Print options, onboarding, pin startup, image splitter, color picker, mouse highlighter, borderless window, OCR language
// packs and the file-exists prompt open at the `$TS` default (`index.ts`, `pin-windows.ts`, `video-tools-windows.ts`,
// `dialogs.ts`): the old pictures are those windows, and `window_sizes.rs` `ui_p_4_01` asserts the `$TS` values.
window_kinds! {
    Main => ("main", "s-main-root", Normal, 900, 720),
    Settings => ("settings", "s-set-01", Normal, 950, 720, min 950, 600),
    TaskSettings => ("task-settings", "s-set-02", Normal, 950, 720, min 950, 600),
    HotkeySettings => ("hotkey-settings", "s-set-03", Normal, 680, 600, min 620, 480),
    Onboarding => ("onboarding", "s-new-01", Normal, 640, 560),
    About => ("about", "s-shell-06", Tool, 920, 540, min 650, 500),
    DebugLog => ("debug-log", "s-shell-07", Tool, 850, 600, min 600, 420),
    StartScreen => ("start-screen", "s-shell-05", Normal, 1000, 720, min 840, 580),
    Editor => ("editor", "s-ed-01", Normal, 1200, 800),
    Tools => ("tools", "s-shell-03", Tool, 520, 420),
    History => ("history", "s-hist-01", Normal, 1300, 700, min 850, 560),
    ImageHistory => ("image-history", "s-hist-02", Normal, 1100, 720, min 720, 500),
    AfterUpload => ("after-upload", "s-pipe-03", Tool, 940, 580, min 760, 460),
    Response => ("response", "s-dest-05", Tool, 820, 600, min 620, 440),
    Drop => ("drop", "s-shell-11", Tool, 256, 256),
    ClipboardUpload => ("clipboard-upload", "s-upl-01", Tool, 620, 500, min 480, 380),
    UrlUpload => ("url-upload", "s-upl-02", Tool, 620, 260),
    TextUpload => ("text-upload", "s-upl-04", Tool, 680, 560, min 480, 380),
    RemoteStorage => ("remote-storage", "s-dest-07", Normal, 1000, 650, min 760, 480),
    DestinationSettings => ("destination-settings", "s-dest-01", Normal, 1100, 760, min 880, 620),
    CustomUploaderSettings => ("custom-uploader-settings", "s-cu-01", Normal, 1120, 760, min 900, 620),
    OauthListener => ("oauth-listener", "s-dest-02", Tool, 500, 196),
    VideoConverter => ("video-converter", "s-tool-14", Tool, 850, 600, min 700, 600),
    VideoTrimmer => ("video-trimmer", "s-tool-15", Tool, 900, 720, min 760, 620),
    VideoPlayer => ("video-player", "s-tool-17", Tool, 960, 600, min 540, 320),
    VideoThumbnailer => ("video-thumbnailer", "s-tool-16", Tool, 900, 820, min 760, 820),
    ImageCombiner => ("image-combiner", "s-tool-01", Tool, 980, 650, min 820, 560),
    ImageSplitter => ("image-splitter", "s-tool-02", Tool, 680, 520),
    ImageResizer => ("image-resizer", "s-tool-03", Tool, 1180, 650, min 960, 560),
    ImageConverter => ("image-converter", "s-tool-04", Tool, 1180, 740, min 960, 740),
    ImageWatermark => ("image-watermark", "s-tool-05", Tool, 1220, 930, min 1000, 930),
    ImageThumbnailer => ("image-thumbnailer", "s-tool-06", Tool, 900, 590, min 760, 520),
    ImageComparer => ("image-comparer", "s-tool-07", Tool, 1180, 760, min 900, 600),
    IconConverter => ("icon-converter", "s-tool-08", Tool, 860, 570, min 720, 500),
    ActionsToolbar => ("actions-toolbar", "s-shell-09", Tool, 480, 64),
    ActionsToolbarEditor => ("actions-toolbar-editor", "s-shell-10", Tool, 620, 570, min 520, 430),
    QuickTaskEditor => ("quick-task-editor", "s-shell-13", Tool, 760, 640, min 620, 500),
    ClipboardViewer => ("clipboard-viewer", "s-tool-26", Tool, 900, 580, min 720, 460),
    MonitorTest => ("monitor-test", "s-tool-27", Tool, 640, 480),
    Ruler => ("ruler", "s-tool-24", Tool, 600, 100),
    MouseHighlighter => ("mouse-highlighter", "s-tool-25", Tool, 620, 820),
    MouseOverlay => ("mouse-overlay", "s-tool-25a", Overlay, 800, 600),
    UpdateMessage => ("update-message", "s-com-08", Tool, 400, 300),
    AnalyzeImage => ("analyze-image", "s-tool-13", Tool, 1000, 650, min 820, 560),
    AnalyzeOptions => ("analyze-options", "s-tool-13a", Tool, 480, 360),
    BackgroundRemover => ("background-remover", "s-tool-09", Tool, 1080, 720, min 760, 520),
    Ocr => ("ocr", "s-tool-10", Tool, 940, 680, min 780, 680),
    OcrPacks => ("ocr-packs", "s-new-09", Tool, 620, 560),
    BorderlessWindow => ("borderless-window", "s-tool-22", Tool, 580, 520),
    InspectWindow => ("inspect-window", "s-tool-23", Tool, 940, 650, min 800, 540),
    PrintOptions => ("print-options", "s-com-07", Tool, 470, 420),
    PrintPreview => ("print-preview", "s-com-07a", Tool, 850, 900),
    ScreenColorPicker => ("screen-color-picker", "s-cap-02", Overlay, 800, 600),
    ColorPicker => ("color-picker", "s-com-06", Tool, 790, 600, min 760, 0),
    NetworkMonitor => ("network-monitor", "s-tool-28", Tool, 1080, 760, min 840, 620),
    QrCode => ("qr-code", "s-tool-11", Tool, 940, 610, min 760, 520),
    DirectoryIndexer => ("directory-indexer", "s-tool-21", Tool, 980, 680, min 820, 580),
    MetadataTool => ("metadata-tool", "s-tool-12", Tool, 900, 650, min 700, 500),
    HashChecker => ("hash-checker", "s-tool-20", Tool, 700, 560),
    ScrollingCapture => ("scrolling-capture", "s-cap-03", Tool, 900, 650, min 620, 440),
    ScrollBorder => ("scroll-border", "s-cap-04", Overlay, 800, 600),
    FfmpegOptions => ("ffmpeg-options", "s-rec-03", Tool, 940, 720, min 760, 620),
    GifMaker => ("gif-maker", "s-tool-18", Tool, 1120, 650, min 900, 560),
    GifTrimmer => ("gif-trimmer", "s-tool-19", Tool, 900, 720, min 760, 620),
    RecorderBorder => ("recorder-border", "s-rec-01a", Overlay, 800, 600),
    RecorderBar => ("recorder-bar", "s-rec-01", Tool, 420, 52),
    RecorderSetup => ("recorder-setup", "s-rec-02", Tool, 860, 470),
    InspectPicker => ("inspect-picker", "s-tool-23a", Overlay, 800, 600),
    AutoCapture => ("auto-capture", "s-cap-05", Tool, 460, 530),
    Downloader => ("downloader", "s-com-09", Tool, 560, 310),
    FfmpegMissing => ("ffmpeg-missing", "s-new-06", Tool, 520, 320),
    // S-SHELL-08: the card of the old picture is 400 wide and 68 high; the buttons of a hovered toast grow the window (`toast_height`)
    Toast => ("toast", "s-shell-08", Toast, 400, 68),
    Dialog => ("dialog", "s-com-01", Tool, 480, 180, min 360, 0),
    AfterCapture => ("after-capture", "s-pipe-01", Tool, 1040, 680, min 820, 540),
    BeforeUpload => ("before-upload", "s-pipe-02", Tool, 900, 560, min 720, 460),
    FileExists => ("file-exists", "s-pipe-04", Tool, 580, 540),
    // S-PIPE-05/06: 440 wide and fixed; 260 high is the `$TS` size (`DIALOG_SIZES["upload-confirm"]`)
    UploadConfirm => ("upload-confirm", "s-pipe-05", Tool, 440, 260, min 360, 0),
    ImageEffectsChoice => ("image-effects-choice", "s-pipe-effects", Tool, 420, 360),
    QuickTaskMenu => ("quick-task-menu", "s-shell-12", Tool, 320, 460),
    Pin => ("pin", "s-pin-02", Tool, 400, 300),
    PinStartup => ("pin-startup", "s-pin-01", Tool, 560, 360),
    PinOptions => ("pin-options", "s-pin-03", Tool, 760, 560, min 700, 520),
    Viewer => ("viewer", "s-view-01", Normal, 900, 700),
    ImageEffects => ("image-effects", "s-fx-01", Normal, 1180, 760, min 1040, 620),
    BackupDialog => ("backup-dialog", "s-new-02", Tool, 520, 360),
    ImportWizard => ("import-wizard", "s-new-03", Tool, 640, 520),
    ImportReport => ("import-report", "s-new-04", Tool, 640, 700),
    // Home and the editor of the Studio (X19); the minimum leaves the preview half of the window
    Studio => ("studio", "s-stu-10", Normal, 1280, 800, min 960, 600),
    // The pill of the Studio (X19); it grows for its popovers
    StudioHud => ("studio-hud", "s-stu-01", Tool, 760, 56),
    // The floating camera of the Studio (X19)
    StudioWebcam => ("studio-webcam", "s-stu-04", Tool, 230, 230),
}

impl ViewportKind {
    /// The stable id of the window, used by E2E tests and the control channel.
    pub fn id(self) -> &'static str {
        self.spec().id
    }

    /// The stable accessibility id of the window's root node.
    pub fn root_a11y_id(self) -> &'static str {
        self.spec().root
    }

    /// How the shell treats the window.
    pub fn class(self) -> ViewportClass {
        self.spec().class
    }

    /// Default content size in UI units.
    pub fn default_size(self) -> (u32, u32) {
        self.spec().size
    }

    /// The minimum content size in UI units, when the screen's spec gives one.
    pub fn min_size(self) -> Option<(u32, u32)> {
        self.spec().min_size
    }

    /// The kind with window id `id`.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|k| k.id() == id)
    }

    /// The kind named by a `?window=<kind>` search string; anything unknown (or missing) is the main window.
    pub fn from_search(search: &str) -> Self {
        // Look at each `key=value` pair of the query, with or without the leading `?`
        let requested = search
            .trim_start_matches('?')
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find_map(|(key, value)| (key == "window").then_some(value));
        // An unknown or missing name is the main window
        requested.and_then(Self::from_id).unwrap_or(Self::Main)
    }
}
