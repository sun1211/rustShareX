//! The 86 window kinds of the shell and their static data (architect §7.10, App. B §3).
//!
//! Original: none (WinForms forms). Ported from: `$TS packages/ui-dom/src/windows/registry.ts` (`WINDOW_KINDS`,
//! `windowKindFromSearch`). The ids are the `$TS` kinds, so an E2E `openWindow("<kind>")` maps one to one. The
//! accessibility root id of each kind is the lower-case id of its screen (`s-com-01`); `main` keeps the id the
//! walking skeleton and its E2E suites already anchor on.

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
}

/// Declares the enum, the table and the lookups from one list, so a kind cannot be added to one and not the other.
macro_rules! window_kinds {
    ($($variant:ident => ($id:literal, $root:literal, $class:ident, $w:literal, $h:literal)),+ $(,)?) => {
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
                    }),+
                ];
                &SPECS[self as usize]
            }
        }
    };
}

window_kinds! {
    Main => ("main", "s-main-root", Normal, 1000, 700),
    Settings => ("settings", "s-set-01", Normal, 1000, 700),
    TaskSettings => ("task-settings", "s-set-02", Normal, 950, 720),
    HotkeySettings => ("hotkey-settings", "s-set-03", Normal, 950, 600),
    Onboarding => ("onboarding", "s-new-01", Normal, 720, 560),
    About => ("about", "s-shell-06", Tool, 520, 420),
    DebugLog => ("debug-log", "s-shell-07", Tool, 800, 500),
    StartScreen => ("start-screen", "s-shell-05", Normal, 720, 520),
    Editor => ("editor", "s-ed-01", Normal, 1200, 800),
    Tools => ("tools", "s-shell-03", Tool, 520, 420),
    History => ("history", "s-hist-01", Normal, 1000, 700),
    ImageHistory => ("image-history", "s-hist-02", Normal, 1000, 700),
    // S-PIPE-03: 940 x 580; the design's minimum size 760 x 460 has no field in `ViewportSpec` yet (plan Stage F, F1)
    AfterUpload => ("after-upload", "s-pipe-03", Tool, 940, 580),
    // S-DEST-05: 820 x 600; the design's minimum size 620 x 440 has no field in `ViewportSpec` yet (plan Stage F, F1)
    Response => ("response", "s-dest-05", Tool, 820, 600),
    Drop => ("drop", "s-shell-11", Tool, 256, 256),
    ClipboardUpload => ("clipboard-upload", "s-upl-01", Tool, 620, 500),
    UrlUpload => ("url-upload", "s-upl-02", Tool, 620, 260),
    TextUpload => ("text-upload", "s-upl-04", Tool, 680, 560),
    // S-DEST-07: 1000 x 650; the design's minimum size 760 x 480 has no field in `ViewportSpec` yet (plan Stage F, F1)
    RemoteStorage => ("remote-storage", "s-dest-07", Normal, 1000, 650),
    DestinationSettings => ("destination-settings", "s-dest-01", Normal, 1100, 760),
    // C2: the design's minimum size 900 x 620 has no field in `ViewportSpec`; it follows with plan Stage F (F1)
    CustomUploaderSettings => ("custom-uploader-settings", "s-cu-01", Normal, 1120, 760),
    OauthListener => ("oauth-listener", "s-dest-02", Tool, 500, 120),
    VideoConverter => ("video-converter", "s-tool-14", Tool, 760, 640),
    VideoTrimmer => ("video-trimmer", "s-tool-15", Tool, 900, 640),
    VideoPlayer => ("video-player", "s-tool-17", Tool, 900, 600),
    VideoThumbnailer => ("video-thumbnailer", "s-tool-16", Tool, 760, 640),
    ImageCombiner => ("image-combiner", "s-tool-01", Tool, 760, 640),
    ImageSplitter => ("image-splitter", "s-tool-02", Tool, 760, 640),
    ImageResizer => ("image-resizer", "s-tool-03", Tool, 760, 640),
    ImageConverter => ("image-converter", "s-tool-04", Tool, 760, 640),
    ImageWatermark => ("image-watermark", "s-tool-05", Tool, 760, 640),
    ImageThumbnailer => ("image-thumbnailer", "s-tool-06", Tool, 760, 640),
    ImageComparer => ("image-comparer", "s-tool-07", Tool, 900, 640),
    IconConverter => ("icon-converter", "s-tool-08", Tool, 640, 480),
    ActionsToolbar => ("actions-toolbar", "s-shell-09", Tool, 480, 64),
    ActionsToolbarEditor => ("actions-toolbar-editor", "s-shell-10", Tool, 640, 480),
    QuickTaskEditor => ("quick-task-editor", "s-shell-13", Tool, 760, 640),
    ClipboardViewer => ("clipboard-viewer", "s-tool-26", Tool, 760, 560),
    MonitorTest => ("monitor-test", "s-tool-27", Tool, 640, 480),
    Ruler => ("ruler", "s-tool-24", Tool, 600, 100),
    MouseHighlighter => ("mouse-highlighter", "s-tool-25", Tool, 480, 320),
    MouseOverlay => ("mouse-overlay", "s-tool-25a", Overlay, 800, 600),
    UpdateMessage => ("update-message", "s-com-08", Tool, 400, 240),
    AnalyzeImage => ("analyze-image", "s-tool-13", Tool, 900, 640),
    AnalyzeOptions => ("analyze-options", "s-tool-13a", Tool, 480, 360),
    BackgroundRemover => ("background-remover", "s-tool-09", Tool, 900, 640),
    Ocr => ("ocr", "s-tool-10", Tool, 900, 640),
    OcrPacks => ("ocr-packs", "s-new-09", Tool, 640, 480),
    BorderlessWindow => ("borderless-window", "s-tool-22", Tool, 640, 480),
    InspectWindow => ("inspect-window", "s-tool-23", Tool, 760, 560),
    PrintOptions => ("print-options", "s-com-07", Tool, 470, 360),
    PrintPreview => ("print-preview", "s-com-07a", Tool, 850, 900),
    ScreenColorPicker => ("screen-color-picker", "s-cap-02", Overlay, 800, 600),
    ColorPicker => ("color-picker", "s-com-06", Tool, 790, 520),
    NetworkMonitor => ("network-monitor", "s-tool-28", Tool, 1080, 760),
    QrCode => ("qr-code", "s-tool-11", Tool, 760, 560),
    DirectoryIndexer => ("directory-indexer", "s-tool-21", Tool, 760, 560),
    MetadataTool => ("metadata-tool", "s-tool-12", Tool, 760, 560),
    HashChecker => ("hash-checker", "s-tool-20", Tool, 760, 560),
    ScrollingCapture => ("scrolling-capture", "s-cap-03", Tool, 520, 620),
    ScrollBorder => ("scroll-border", "s-cap-04", Overlay, 800, 600),
    FfmpegOptions => ("ffmpeg-options", "s-rec-03", Tool, 940, 720),
    GifMaker => ("gif-maker", "s-tool-18", Tool, 760, 640),
    GifTrimmer => ("gif-trimmer", "s-tool-19", Tool, 900, 640),
    RecorderBorder => ("recorder-border", "s-rec-01a", Overlay, 800, 600),
    RecorderBar => ("recorder-bar", "s-rec-01", Tool, 420, 64),
    RecorderSetup => ("recorder-setup", "s-rec-02", Tool, 800, 140),
    InspectPicker => ("inspect-picker", "s-tool-23a", Overlay, 800, 600),
    AutoCapture => ("auto-capture", "s-cap-05", Tool, 520, 420),
    Downloader => ("downloader", "s-com-09", Tool, 560, 310),
    Toast => ("toast", "s-shell-08", Toast, 320, 96),
    Dialog => ("dialog", "s-com-01", Tool, 480, 180),
    AfterCapture => ("after-capture", "s-pipe-01", Tool, 1040, 680),
    BeforeUpload => ("before-upload", "s-pipe-02", Tool, 900, 560),
    FileExists => ("file-exists", "s-pipe-04", Tool, 580, 320),
    // S-PIPE-05/06: 440 wide and fixed; 260 high is the `$TS` size (`DIALOG_SIZES["upload-confirm"]`)
    UploadConfirm => ("upload-confirm", "s-pipe-05", Tool, 440, 260),
    ImageEffectsChoice => ("image-effects-choice", "s-pipe-effects", Tool, 420, 360),
    QuickTaskMenu => ("quick-task-menu", "s-shell-12", Tool, 320, 460),
    Pin => ("pin", "s-pin-02", Tool, 400, 300),
    PinStartup => ("pin-startup", "s-pin-01", Tool, 480, 320),
    PinOptions => ("pin-options", "s-pin-03", Tool, 480, 960),
    Viewer => ("viewer", "s-view-01", Normal, 900, 700),
    ImageEffects => ("image-effects", "s-fx-01", Normal, 1000, 700),
    BackupDialog => ("backup-dialog", "s-new-02", Tool, 520, 360),
    ImportWizard => ("import-wizard", "s-new-03", Tool, 640, 520),
    ImportReport => ("import-report", "s-new-04", Tool, 640, 700),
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
