//! Default and minimum window sizes per window kind (plan Stage F, step F1; `docs/plan/v3/06-parity-map-and-next-steps.md`
//! §4.2 "Spec size").
//!
//! What is tested: the OS window the shell asks egui for when a window of a kind opens. The shell hands egui a
//! `ViewportBuilder`; its `inner_size` is the default size and its `min_inner_size` is the minimum size the user cannot
//! drag the window below. The builder is read from egui's own output of a real shell frame (`Shell::ui_frame`); only the
//! OS (eframe) is stood in for, the way `crates/ui-kit/tests/viewport.rs` does it.
//!
//! Where the numbers come from, in order: (1) §4.2 "Spec size" of the plan, which is the `Window:` line of the screen
//! spec in `docs/design/screens/*.md` (the minimum sizes are only on that line, so the line is cited as `file:line`);
//! (2) the `$TS` window definitions (`git show 6f1119d1:apps/desktop/src/main/...`). Where the two differ, `$TS` wins
//! (orchestrator ruling, project rule 4 "parity first"): video converter, video thumbnailer, image converter, image
//! watermark, OCR and auto capture are taller in `$TS` than in the design doc, and those six tests use the `$TS`
//! numbers and cite the `$TS` line. A kind whose spec only gives a width ("height to content") is tested on the width
//! alone; the height is not asserted because the spec has none.
//!
//! Not tested here: the main window is created by eframe in `apps/desktop/src/lib.rs`, not by the shell's window loop, so
//! only its default size in `kinds.rs` can be read; the toast window (spec: auto-sized *up to* 400 × 300, owner policy:
//! fixed size) and the remembered bounds (no way to give bounds to a running shell, see the report of F1-TEST).
//!
//! Covers: [F-APP-01]

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use egui::{
    Context, OrderedViewportIdMap, RawInput, Ui, Vec2, ViewportId, ViewportIdMap, ViewportInfo,
    ViewportOutput,
};
use support::shell_with;
use sx_kernel::scheduler::FakeClock;
use sx_shell::intents::Intent;
use sx_shell::prompts::{MessageBoxRequest, PromptKind, SelectBoxRequest};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_shell::{Shell, ViewportKind};

/// What the shell asked the OS for when a window opened, in points.
struct Asked {
    /// The default inner size (`ViewportBuilder::inner_size`).
    size: Option<Vec2>,
    /// The minimum inner size (`ViewportBuilder::min_inner_size`).
    min: Option<Vec2>,
}

/// Window content that draws nothing: the shell only needs a window to have content before it opens it.
struct Blank;

impl WindowContent for Blank {
    fn show(&mut self, _ui: &mut Ui, _cx: &mut WindowCx<'_>) {}
}

/// What eframe knows of a window it created: the scale is set when the window is made.
fn created_info() -> ViewportInfo {
    ViewportInfo {
        native_pixels_per_point: Some(1.0),
        ..ViewportInfo::default()
    }
}

/// A desktop context (`embed_viewports` off, as eframe sets it) whose renderer runs the content of an immediate
/// viewport like eframe does, so the parked windows of the shell can be drawn.
fn desktop_context() -> Context {
    let ctx = Context::default();
    ctx.set_embed_viewports(false);
    // The pretend eframe: one pass of the viewport, which runs its content
    Context::set_immediate_viewport_renderer(move |ctx, viewport| {
        let (mut content, id) = (viewport.viewport_ui_cb, viewport.ids.this);
        // The window exists (eframe only gets here with one), and egui looks its state up in the input
        let mut viewports = ViewportIdMap::default();
        viewports.insert(id, created_info());
        let input = RawInput {
            viewport_id: id,
            viewports,
            ..RawInput::default()
        };
        ctx.run_ui(input, |ui| content(ui)).drop_without_applying_deltas();
    });
    ctx
}

/// One frame of `shell` in the root window; returns what egui reports to eframe for every viewport.
fn frame(ctx: &Context, shell: &mut Shell) -> OrderedViewportIdMap<ViewportOutput> {
    // The root window is the only one eframe has made, so every other window is still to be created
    let mut viewports = ViewportIdMap::default();
    viewports.insert(ViewportId::ROOT, ViewportInfo::default());
    let input = RawInput {
        viewport_id: ViewportId::ROOT,
        viewports,
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| shell.ui_frame(ui));
    // The textures are not painted here
    output.textures_delta.clear();
    output.viewport_output
}

/// What the shell asked for the window `id` in `output`.
fn asked_in(output: &OrderedViewportIdMap<ViewportOutput>, id: &str) -> Asked {
    // The window must be in the output at all: a window the shell never asked for has no size to compare
    let window = ViewportId::from_hash_of(id);
    assert!(
        output.contains_key(&window),
        "the shell asked egui for no window `{id}`"
    );
    let builder = &output.get(&window).expect("checked above").builder;
    Asked {
        size: builder.inner_size,
        min: builder.min_inner_size,
    }
}

/// Opens `kind` in a real shell (with blank content) and returns what the shell asked the OS for.
fn asked_for(kind: ViewportKind) -> Asked {
    let ctx = desktop_context();
    let mut shell = shell_with(&ctx, &FakeClock::new());
    // The kind needs content to be drawn at all, then an intent opens it, exactly as a menu command does
    shell
        .windows_mut()
        .register(kind, Box::new(Blank))
        .expect("first registration of the kind");
    shell.push_intent(Intent::OpenViewport(kind));
    asked_in(&frame(&ctx, &mut shell), kind.id())
}

/// A size as the pair of points the tests compare.
fn pair(size: Option<Vec2>) -> Option<(f32, f32)> {
    size.map(|v| (v.x, v.y))
}

/// A whole size from the spec as the pair of points the shell must ask for.
fn points(size: (u32, u32)) -> Option<(f32, f32)> {
    Some((size.0 as f32, size.1 as f32))
}

/// The spec gives a default and a minimum size: both are asserted, and one failure message shows both.
fn assert_window(kind: ViewportKind, size: (u32, u32), min: (u32, u32)) {
    let asked = asked_for(kind);
    assert_eq!(
        (pair(asked.size), pair(asked.min)),
        (points(size), points(min)),
        "{}: (default size, minimum size)",
        kind.id()
    );
}

/// The spec gives a default size and no minimum (a fixed window): the default is asserted.
fn assert_size(kind: ViewportKind, size: (u32, u32)) {
    let asked = asked_for(kind);
    assert_eq!(pair(asked.size), points(size), "{}: default size", kind.id());
}

/// The spec gives a width and a minimum width ("height to content"): both widths are asserted, the height is not.
fn assert_width_min(kind: ViewportKind, width: u32, min_width: u32) {
    let asked = asked_for(kind);
    assert_eq!(
        (asked.size.map(|v| v.x), asked.min.map(|v| v.x)),
        (Some(width as f32), Some(min_width as f32)),
        "{}: (default width, minimum width)",
        kind.id()
    );
}

/// The spec gives only a width ("height to content"): the width is asserted, the height is not.
fn assert_width(kind: ViewportKind, width: u32) {
    let asked = asked_for(kind);
    assert_eq!(
        asked.size.map(|v| v.x),
        Some(width as f32),
        "{}: default width",
        kind.id()
    );
}

// ---- Application windows (01-app-shell.md) ----

/// Covers: [S-SHELL-01][F-APP-01] 01-app-shell.md:18: the main window is 900 × 720 (min width 760). The window is made by
/// eframe in `apps/desktop`, so the shell's own number for the kind is what can be read here.
#[test]
fn the_main_window_default_size_is_900_by_720() {
    assert_eq!(ViewportKind::Main.default_size(), (900, 720));
}

/// Covers: [S-SHELL-05][F-APP-01] 01-app-shell.md:147: start screen 1000 × 720, min 840 × 580.
#[test]
fn the_start_screen_opens_1000_by_720_with_minimum_840_by_580() {
    assert_window(ViewportKind::StartScreen, (1000, 720), (840, 580));
}

/// Covers: [S-SHELL-06][F-APP-01] 01-app-shell.md:158: about 920 × 540, min 650 × 500.
#[test]
fn about_opens_920_by_540_with_minimum_650_by_500() {
    assert_window(ViewportKind::About, (920, 540), (650, 500));
}

/// Covers: [S-SHELL-07][F-APP-01] 01-app-shell.md:169: debug log 850 × 600, min 600 × 420.
#[test]
fn the_debug_log_opens_850_by_600_with_minimum_600_by_420() {
    assert_window(ViewportKind::DebugLog, (850, 600), (600, 420));
}

/// Covers: [S-SHELL-10][F-APP-01] 01-app-shell.md:198: actions toolbar editor 620 × 570, min 520 × 430.
#[test]
fn the_actions_toolbar_editor_opens_620_by_570_with_minimum_520_by_430() {
    assert_window(ViewportKind::ActionsToolbarEditor, (620, 570), (520, 430));
}

/// Covers: [S-SHELL-13][F-APP-01] 01-app-shell.md:222: quick task menu editor 760 × 640, min 620 × 500.
#[test]
fn the_quick_task_editor_opens_760_by_640_with_minimum_620_by_500() {
    assert_window(ViewportKind::QuickTaskEditor, (760, 640), (620, 500));
}

// ---- Settings (03-settings.md, 05-destinations-and-custom-uploaders.md) ----

/// Covers: [S-SET-01][F-APP-01] 03-settings.md:21: application settings 950 × 720, min 950 × 600.
#[test]
fn application_settings_opens_950_by_720_with_minimum_950_by_600() {
    assert_window(ViewportKind::Settings, (950, 720), (950, 600));
}

/// Covers: [S-SET-02][F-APP-01] 03-settings.md:92: task settings 950 × 720, min 950 × 600.
#[test]
fn task_settings_opens_950_by_720_with_minimum_950_by_600() {
    assert_window(ViewportKind::TaskSettings, (950, 720), (950, 600));
}

/// Covers: [S-SET-03][F-APP-01] 03-settings.md:179: hotkey settings 680 × 600, min 620 × 480 (plan F1 settings mode).
#[test]
fn hotkey_settings_opens_680_by_600_with_minimum_620_by_480() {
    assert_window(ViewportKind::HotkeySettings, (680, 600), (620, 480));
}

/// Covers: [S-DEST-01][F-APP-01] 05-destinations-and-custom-uploaders.md:13: destination settings 1100 × 760, min 880 × 620
/// (plan F1 settings mode).
#[test]
fn destination_settings_opens_1100_by_760_with_minimum_880_by_620() {
    assert_window(ViewportKind::DestinationSettings, (1100, 760), (880, 620));
}

/// Covers: [S-CU-01][F-APP-01] 05-destinations-and-custom-uploaders.md:145: custom uploader settings 1120 × 760, min 900 × 620
/// (plan F1 settings mode).
#[test]
fn custom_uploader_settings_opens_1120_by_760_with_minimum_900_by_620() {
    assert_window(ViewportKind::CustomUploaderSettings, (1120, 760), (900, 620));
}

// ---- History (08-history.md) ----

/// Covers: [S-HIST-01][F-APP-01] 08-history.md:13: history 1300 × 700, min 850 × 560.
#[test]
fn history_opens_1300_by_700_with_minimum_850_by_560() {
    assert_window(ViewportKind::History, (1300, 700), (850, 560));
}

/// Covers: [S-HIST-02][F-APP-01] 08-history.md:64: image history 1100 × 720, min 720 × 500.
#[test]
fn image_history_opens_1100_by_720_with_minimum_720_by_500() {
    assert_window(ViewportKind::ImageHistory, (1100, 720), (720, 500));
}

// ---- Capture and recording (02-capture-and-recording.md) ----

/// Covers: [S-CAP-03][F-APP-01] 02-capture-and-recording.md:51: scrolling capture 900 × 650, min 620 × 440.
#[test]
fn scrolling_capture_opens_900_by_650_with_minimum_620_by_440() {
    assert_window(ViewportKind::ScrollingCapture, (900, 650), (620, 440));
}

/// Covers: [S-CAP-05][F-APP-01] design doc says 460 × 430 (02-capture-and-recording.md:69), `$TS` wins: auto capture
/// 460 × 530, fixed size, no minimum (`$TS` `apps/desktop/src/main/pipeline.ts:329`).
#[test]
fn auto_capture_opens_460_by_530() {
    assert_size(ViewportKind::AutoCapture, (460, 530));
}

/// Covers: [S-REC-03][F-APP-01] 02-capture-and-recording.md:99: screen recording options 940 × 720, min 760 × 620.
#[test]
fn recording_options_opens_940_by_720_with_minimum_760_by_620() {
    assert_window(ViewportKind::FfmpegOptions, (940, 720), (760, 620));
}

// ---- Upload and pipeline dialogs (04-upload-and-pipeline-dialogs.md) ----

/// Covers: [S-PIPE-01][F-APP-01] 04-upload-and-pipeline-dialogs.md:21: after capture 1040 × 680, min 820 × 540.
#[test]
fn after_capture_opens_1040_by_680_with_minimum_820_by_540() {
    assert_window(ViewportKind::AfterCapture, (1040, 680), (820, 540));
}

/// Covers: [S-PIPE-02][F-APP-01] 04-upload-and-pipeline-dialogs.md:57: before upload 900 × 560, min 720 × 460.
#[test]
fn before_upload_opens_900_by_560_with_minimum_720_by_460() {
    assert_window(ViewportKind::BeforeUpload, (900, 560), (720, 460));
}

/// Covers: [S-PIPE-03][F-APP-01] 04-upload-and-pipeline-dialogs.md:75: after upload 940 × 580, min 760 × 460.
#[test]
fn after_upload_opens_940_by_580_with_minimum_760_by_460() {
    assert_window(ViewportKind::AfterUpload, (940, 580), (760, 460));
}

/// Covers: [S-PIPE-04][F-APP-01] 04-upload-and-pipeline-dialogs.md:109: file exists 580 wide, height to content, fixed.
#[test]
fn file_exists_opens_580_wide() {
    assert_width(ViewportKind::FileExists, 580);
}

/// Covers: [S-PIPE-05][F-APP-01] 04-upload-and-pipeline-dialogs.md:128: large file warning 440 wide, min 360, height to
/// content, fixed.
#[test]
fn the_large_file_warning_opens_440_wide_with_minimum_width_360() {
    assert_width_min(ViewportKind::UploadConfirm, 440, 360);
}

/// Covers: [S-UPL-01][F-APP-01] 04-upload-and-pipeline-dialogs.md:146: clipboard upload 620 × 500, min 480 × 380.
#[test]
fn clipboard_upload_opens_620_by_500_with_minimum_480_by_380() {
    assert_window(ViewportKind::ClipboardUpload, (620, 500), (480, 380));
}

/// Covers: [S-UPL-02][F-APP-01] 04-upload-and-pipeline-dialogs.md:160: URL upload 620 wide, height to content, fixed.
#[test]
fn url_upload_opens_620_wide() {
    assert_width(ViewportKind::UrlUpload, 620);
}

/// Covers: [S-UPL-04][F-APP-01] 04-upload-and-pipeline-dialogs.md:174: text upload 680 × 560, min 480 × 380.
#[test]
fn text_upload_opens_680_by_560_with_minimum_480_by_380() {
    assert_window(ViewportKind::TextUpload, (680, 560), (480, 380));
}

// ---- Destinations (05-destinations-and-custom-uploaders.md) ----

/// Covers: [S-DEST-02][F-APP-01] 05-destinations-and-custom-uploaders.md:68: authorization 500 wide, height to content, fixed.
#[test]
fn the_authorization_window_opens_500_wide() {
    assert_width(ViewportKind::OauthListener, 500);
}

/// Covers: [S-DEST-05][F-APP-01] 05-destinations-and-custom-uploaders.md:92: response 820 × 600, min 620 × 440.
#[test]
fn response_opens_820_by_600_with_minimum_620_by_440() {
    assert_window(ViewportKind::Response, (820, 600), (620, 440));
}

/// Covers: [S-DEST-07][F-APP-01] 05-destinations-and-custom-uploaders.md:115: remote storage browser 1000 × 650, min 760 × 480.
#[test]
fn remote_storage_opens_1000_by_650_with_minimum_760_by_480() {
    assert_window(ViewportKind::RemoteStorage, (1000, 650), (760, 480));
}

// ---- Image effects (07-image-effects.md) ----

/// Covers: [S-FX-01][F-APP-01] 07-image-effects.md:12: image effects 1180 × 760, min 1040 × 620.
#[test]
fn image_effects_opens_1180_by_760_with_minimum_1040_by_620() {
    assert_window(ViewportKind::ImageEffects, (1180, 760), (1040, 620));
}

// ---- Image tools (09-image-tools.md) ----

/// Covers: [S-TOOL-01][F-APP-01] 09-image-tools.md:36: image combiner 980 × 650, min 820 × 560.
#[test]
fn image_combiner_opens_980_by_650_with_minimum_820_by_560() {
    assert_window(ViewportKind::ImageCombiner, (980, 650), (820, 560));
}

/// Covers: [S-TOOL-02][F-APP-01] 09-image-tools.md:48: image splitter 680 wide, height to content.
#[test]
fn image_splitter_opens_680_wide() {
    assert_width(ViewportKind::ImageSplitter, 680);
}

/// Covers: [S-TOOL-03][F-APP-01] 09-image-tools.md:56: image resizer 1180 × 650, min 960 × 560.
#[test]
fn image_resizer_opens_1180_by_650_with_minimum_960_by_560() {
    assert_window(ViewportKind::ImageResizer, (1180, 650), (960, 560));
}

/// Covers: [S-TOOL-04][F-APP-01] design doc says 1180 × 650, min 960 × 560 (09-image-tools.md:64), `$TS` wins: image
/// converter 1180 × 740, min 960 × 740 (`$TS` `apps/desktop/src/main/video-tools-windows.ts:26`).
#[test]
fn image_converter_opens_1180_by_740_with_minimum_960_by_740() {
    assert_window(ViewportKind::ImageConverter, (1180, 740), (960, 740));
}

/// Covers: [S-TOOL-05][F-APP-01] design doc says 1220 × 700, min 1000 × 600 (09-image-tools.md:77), `$TS` wins: image
/// watermark 1220 × 930, min 1000 × 930 (`$TS` `apps/desktop/src/main/video-tools-windows.ts:27`).
#[test]
fn image_watermark_opens_1220_by_930_with_minimum_1000_by_930() {
    assert_window(ViewportKind::ImageWatermark, (1220, 930), (1000, 930));
}

/// Covers: [S-TOOL-06][F-APP-01] 09-image-tools.md:86: image thumbnailer 900 × 590, min 760 × 520.
#[test]
fn image_thumbnailer_opens_900_by_590_with_minimum_760_by_520() {
    assert_window(ViewportKind::ImageThumbnailer, (900, 590), (760, 520));
}

/// Covers: [S-TOOL-07][F-APP-01] 09-image-tools.md:95: image comparer 1180 × 760, min 900 × 600.
#[test]
fn image_comparer_opens_1180_by_760_with_minimum_900_by_600() {
    assert_window(ViewportKind::ImageComparer, (1180, 760), (900, 600));
}

/// Covers: [S-TOOL-08][F-APP-01] 09-image-tools.md:104: icon converter 860 × 570, min 720 × 500.
#[test]
fn icon_converter_opens_860_by_570_with_minimum_720_by_500() {
    assert_window(ViewportKind::IconConverter, (860, 570), (720, 500));
}

/// Covers: [S-TOOL-09][F-APP-01] 09-image-tools.md:113: background remover 1080 × 720, min 760 × 520.
#[test]
fn background_remover_opens_1080_by_720_with_minimum_760_by_520() {
    assert_window(ViewportKind::BackgroundRemover, (1080, 720), (760, 520));
}

/// Covers: [S-TOOL-10][F-APP-01] design doc says 940 × 600, min 780 × 540 (09-image-tools.md:124), `$TS` wins: OCR
/// 940 × 680, min 780 × 680 (`$TS` `apps/desktop/src/main/video-tools-windows.ts:43`).
#[test]
fn ocr_opens_940_by_680_with_minimum_780_by_680() {
    assert_window(ViewportKind::Ocr, (940, 680), (780, 680));
}

/// Covers: [S-TOOL-11][F-APP-01] 09-image-tools.md:136: QR code 940 × 610, min 760 × 520.
#[test]
fn qr_code_opens_940_by_610_with_minimum_760_by_520() {
    assert_window(ViewportKind::QrCode, (940, 610), (760, 520));
}

/// Covers: [S-TOOL-12][F-APP-01] 09-image-tools.md:147: metadata 900 × 650, min 700 × 500.
#[test]
fn metadata_opens_900_by_650_with_minimum_700_by_500() {
    assert_window(ViewportKind::MetadataTool, (900, 650), (700, 500));
}

/// Covers: [S-TOOL-13][F-APP-01] 09-image-tools.md:159: analyze image 1000 × 650, min 820 × 560.
#[test]
fn analyze_image_opens_1000_by_650_with_minimum_820_by_560() {
    assert_window(ViewportKind::AnalyzeImage, (1000, 650), (820, 560));
}

/// Covers: [S-PIN-01][F-APP-01] 09-image-tools.md:181: pin to screen 560 wide, height to content, fixed.
#[test]
fn pin_startup_opens_560_wide() {
    assert_width(ViewportKind::PinStartup, 560);
}

/// Covers: [S-PIN-03][F-APP-01] 09-image-tools.md:199: pin to screen options 760 × 560, min 700 × 520.
#[test]
fn pin_options_opens_760_by_560_with_minimum_700_by_520() {
    assert_window(ViewportKind::PinOptions, (760, 560), (700, 520));
}

// ---- Video and data tools (10-video-and-data-tools.md) ----

/// Covers: [S-TOOL-14][F-APP-01] design doc says 850 × 475, min 700 × 475 (10-video-and-data-tools.md:30), `$TS` wins:
/// video converter 850 × 600, min 700 × 600 (`$TS` `apps/desktop/src/main/video-tools-windows.ts:16`).
#[test]
fn video_converter_opens_850_by_600_with_minimum_700_by_600() {
    assert_window(ViewportKind::VideoConverter, (850, 600), (700, 600));
}

/// Covers: [S-TOOL-15][F-APP-01] 10-video-and-data-tools.md:44: video trimmer 900 × 720, min 760 × 620.
#[test]
fn video_trimmer_opens_900_by_720_with_minimum_760_by_620() {
    assert_window(ViewportKind::VideoTrimmer, (900, 720), (760, 620));
}

/// Covers: [S-TOOL-16][F-APP-01] design doc says 900 × 650, min 760 × 580 (10-video-and-data-tools.md:57), `$TS` wins:
/// video thumbnailer 900 × 820, min 760 × 820 (`$TS` `apps/desktop/src/main/video-tools-windows.ts:19`).
#[test]
fn video_thumbnailer_opens_900_by_820_with_minimum_760_by_820() {
    assert_window(ViewportKind::VideoThumbnailer, (900, 820), (760, 820));
}

/// Covers: [S-TOOL-17][F-APP-01] 10-video-and-data-tools.md:69: video player 960 × 600, min 540 × 320.
#[test]
fn video_player_opens_960_by_600_with_minimum_540_by_320() {
    assert_window(ViewportKind::VideoPlayer, (960, 600), (540, 320));
}

/// Covers: [S-TOOL-18][F-APP-01] 10-video-and-data-tools.md:80: animated GIF maker 1120 × 650, min 900 × 560.
#[test]
fn gif_maker_opens_1120_by_650_with_minimum_900_by_560() {
    assert_window(ViewportKind::GifMaker, (1120, 650), (900, 560));
}

/// Covers: [S-TOOL-19][F-APP-01] 10-video-and-data-tools.md:90: animated GIF trimmer 900 × 720, min 760 × 620.
#[test]
fn gif_trimmer_opens_900_by_720_with_minimum_760_by_620() {
    assert_window(ViewportKind::GifTrimmer, (900, 720), (760, 620));
}

/// Covers: [S-TOOL-20][F-APP-01] 10-video-and-data-tools.md:102: hash checker 700 wide, height to content.
#[test]
fn hash_checker_opens_700_wide() {
    assert_width(ViewportKind::HashChecker, 700);
}

/// Covers: [S-TOOL-21][F-APP-01] 10-video-and-data-tools.md:114: directory indexer 980 × 680, min 820 × 580.
#[test]
fn directory_indexer_opens_980_by_680_with_minimum_820_by_580() {
    assert_window(ViewportKind::DirectoryIndexer, (980, 680), (820, 580));
}

// ---- System tools (11-system-tools.md) ----

/// Covers: [S-TOOL-22][F-APP-01] 11-system-tools.md:12: borderless window 580 wide, height to content, fixed.
#[test]
fn borderless_window_opens_580_wide() {
    assert_width(ViewportKind::BorderlessWindow, 580);
}

/// Covers: [S-TOOL-23][F-APP-01] 11-system-tools.md:22: inspect window 940 × 650, min 800 × 540.
#[test]
fn inspect_window_opens_940_by_650_with_minimum_800_by_540() {
    assert_window(ViewportKind::InspectWindow, (940, 650), (800, 540));
}

/// Covers: [S-TOOL-26][F-APP-01] 11-system-tools.md:61: clipboard viewer 900 × 580, min 720 × 460.
#[test]
fn clipboard_viewer_opens_900_by_580_with_minimum_720_by_460() {
    assert_window(ViewportKind::ClipboardViewer, (900, 580), (720, 460));
}

/// Covers: [S-TOOL-28][F-APP-01] 11-system-tools.md:82: network monitor 1080 × 760, min 840 × 620.
#[test]
fn network_monitor_opens_1080_by_760_with_minimum_840_by_620() {
    assert_window(ViewportKind::NetworkMonitor, (1080, 760), (840, 620));
}

// ---- Common dialogs (12-common-dialogs.md) ----

/// Covers: [S-COM-01][F-APP-01] 12-common-dialogs.md:12: message box 480 wide, min 360, height to content, fixed. The
/// dialog window is opened by a prompt, not by an intent, so a message box is queued.
#[test]
fn the_message_box_opens_480_wide_with_minimum_width_360() {
    let ctx = desktop_context();
    let mut shell = shell_with(&ctx, &FakeClock::new());
    // A message box with no size of its own gets the shell's dialog window size
    shell.prompt(PromptKind::Message(MessageBoxRequest::default()));
    let asked = asked_in(&frame(&ctx, &mut shell), ViewportKind::Dialog.id());
    assert_eq!(
        (asked.size.map(|v| v.x), asked.min.map(|v| v.x)),
        (Some(480.0), Some(360.0)),
        "dialog: (default width, minimum width)"
    );
}

/// Covers: [UI-F-1-05] The select dialog opens 480 x 360 as in `$TS` (`apps/desktop/src/main/dialogs.ts:95`,
/// `DIALOG_SIZES["select-box"]`), without its caller naming a size; a message box keeps the shell's dialog size.
#[test]
fn ui_f_1_05_the_select_dialog_opens_480_by_360() {
    let ctx = desktop_context();
    let mut shell = shell_with(&ctx, &FakeClock::new());
    // A select box that names no size of its own
    shell.prompt(PromptKind::Select(SelectBoxRequest::default()));
    let asked = asked_in(&frame(&ctx, &mut shell), ViewportKind::Dialog.id());
    assert_eq!(
        pair(asked.size),
        Some((480.0, 360.0)),
        "select dialog: default size"
    );
}

/// Covers: [UI-S-01-00] The common dialogs open at the sizes of the old app (`$TS apps/desktop/src/main/dialogs.ts` `DIALOG_SIZES`): message
/// box 480 x 220, input box 520 x 220, output box 900 x 650, error window 760 x 560.
#[test]
fn ui_s_01_00_the_common_dialogs_open_at_the_old_sizes() {
    use sx_shell::prompts::{ErrorWindowRequest, InputBoxRequest, OutputBoxRequest};
    // One shell per dialog, so the window of the one before cannot answer for it
    let cases: [(&str, PromptKind, (f32, f32)); 4] = [
        (
            "message box",
            PromptKind::Message(MessageBoxRequest::default()),
            (480.0, 220.0),
        ),
        (
            "input box",
            PromptKind::Input(InputBoxRequest::default()),
            (520.0, 220.0),
        ),
        (
            "output box",
            PromptKind::Output(OutputBoxRequest::default()),
            (900.0, 650.0),
        ),
        (
            "error window",
            PromptKind::Error(ErrorWindowRequest::default()),
            (760.0, 560.0),
        ),
    ];
    // Each dialog is opened by the shell with no size named by its caller
    for (name, kind, expected) in cases {
        let ctx = desktop_context();
        let mut shell = shell_with(&ctx, &FakeClock::new());
        shell.prompt(kind);
        let asked = asked_in(&frame(&ctx, &mut shell), ViewportKind::Dialog.id());
        assert_eq!(pair(asked.size), Some(expected), "{name}: default size");
    }
}

/// Covers: [S-COM-06][F-APP-01] 12-common-dialogs.md:57: color picker 790 wide, min 760, height to content, fixed.
#[test]
fn the_color_picker_opens_790_wide_with_minimum_width_760() {
    assert_width_min(ViewportKind::ColorPicker, 790, 760);
}

/// Covers: [S-COM-07][F-APP-01] 12-common-dialogs.md:88: print options 470 wide, height to content, fixed.
#[test]
fn print_options_opens_470_wide() {
    assert_width(ViewportKind::PrintOptions, 470);
}

/// Covers: [S-COM-08][F-APP-01] 12-common-dialogs.md:103: update available 400 wide, height to content, fixed.
#[test]
fn the_update_message_opens_400_wide() {
    assert_width(ViewportKind::UpdateMessage, 400);
}

/// Covers: [S-COM-09][F-APP-01] 12-common-dialogs.md:112: file downloader 560 × 310, fixed (no minimum).
#[test]
fn the_downloader_opens_560_by_310() {
    assert_size(ViewportKind::Downloader, (560, 310));
}

/// Covers: [UI-S-01-17] The FFmpeg missing prompt (S-NEW-06) is a window of its own, 520 × 320 as the old `dialogs.ts` `ffmpeg-missing` dialog; its root is `s-new-06`
/// and the downloader (S-COM-09, 560 × 310) keeps its own window.
#[test]
fn the_ffmpeg_missing_prompt_opens_520_by_320_in_its_own_window() {
    assert_size(ViewportKind::FfmpegMissing, (520, 320));
    // Its id and root, and the downloader's own size
    assert_eq!(ViewportKind::FfmpegMissing.id(), "ffmpeg-missing");
    assert_eq!(ViewportKind::FfmpegMissing.root_a11y_id(), "s-new-06");
    assert_size(ViewportKind::Downloader, (560, 310));
}

/// Covers: [UI-P-4-01] The windows whose Rust size differed from the old picture open at the `$TS` default, width and height
/// (the old pictures are the `$TS` windows at their default; the values are read from the pinned `$TS` sources, not from
/// the Rust table): `index.ts:951` print options 470 × 420, `index.ts:204` onboarding 640 × 560, `pin-windows.ts:73` pin
/// startup 560 × 360, `video-tools-windows.ts` image splitter 680 × 520, color picker 790 × 600, mouse highlighter 620 × 820,
/// borderless window 580 × 520, OCR language packs 620 × 560, and `dialogs.ts` file-exists 580 × 540.
#[test]
fn ui_p_4_01_the_windows_open_at_the_ts_default_size() {
    // Each kind with the size its `$TS` window is created with
    let table = [
        (ViewportKind::PrintOptions, (470, 420)),
        (ViewportKind::Onboarding, (640, 560)),
        (ViewportKind::PinStartup, (560, 360)),
        (ViewportKind::ImageSplitter, (680, 520)),
        (ViewportKind::ColorPicker, (790, 600)),
        (ViewportKind::MouseHighlighter, (620, 820)),
        (ViewportKind::BorderlessWindow, (580, 520)),
        (ViewportKind::OcrPacks, (620, 560)),
        (ViewportKind::FileExists, (580, 540)),
    ];
    // The window the shell asks the OS for, not the table row, is what is compared
    for (kind, size) in table {
        assert_size(kind, size);
    }
}

/// Covers: [F-RL-AP-07] S-STU-10 (plan v8 K-08): the Studio editor 1280 × 800, min 960 × 600.
#[test]
fn studio_opens_1280_by_800_with_minimum_960_by_600() {
    assert_window(ViewportKind::Studio, (1280, 800), (960, 600));
}

/// A window that waits hidden for its use would stand empty on a system that cannot hide it (Wayland).
/// Covers: [FS-05-14]
#[test]
fn no_window_waits_hidden_where_windows_cannot_be_hidden() {
    // The first frame of a shell in which nothing is open
    let waits = |hides: bool| {
        let ctx = desktop_context();
        let mut shell = shell_with(&ctx, &FakeClock::new());
        shell.set_hides_windows(hides);
        frame(&ctx, &mut shell).contains_key(&ViewportId::from_hash_of(ViewportKind::Dialog.id()))
    };
    assert_eq!([waits(true), waits(false)], [true, false]);
}
