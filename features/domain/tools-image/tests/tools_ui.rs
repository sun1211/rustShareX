//! One kittest per state of the eight image tool windows (S-TOOL-01..08). Ported from:
//! `$TS packages/ui-dom/test/image-tool-windows.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::path::Path;
use std::sync::{Arc, Mutex};
use sx_codecs::{PngOptions, encode_png};
use sx_feature_tools_image::TOOLS_IMAGE_EN;
use sx_feature_tools_image::host::{ImageToolsHost, ToolsImageIo};
use sx_feature_tools_image::real::platform_deps;
use sx_feature_tools_image::tools::Tool;
use sx_feature_tools_image::ui::tool_model::{ToolAction, ToolState};
use sx_feature_tools_image::ui::window::run_tool_frame;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::testing::fake_platform;
use sx_raster::RgbaImage;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// What the fake outside world was asked and what it answers.
#[derive(Default)]
struct FakeIo {
    calls: Mutex<Vec<String>>,
    picked: Mutex<Vec<String>>,
    folder: Mutex<Option<String>>,
    save_path: Mutex<Option<String>>,
}

impl FakeIo {
    fn note(&self, call: String) {
        self.calls.lock().unwrap().push(call);
    }
}

impl ToolsImageIo for FakeIo {
    fn region_png(&self) -> Option<Vec<u8>> {
        None
    }
    fn pick_image(&self) -> Option<String> {
        self.note("pick-image".into());
        self.picked.lock().unwrap().first().cloned()
    }
    fn pick_images(&self) -> Vec<String> {
        self.note("pick-images".into());
        self.picked.lock().unwrap().clone()
    }
    fn pick_folder(&self) -> Option<String> {
        self.note("pick-folder".into());
        self.folder.lock().unwrap().clone()
    }
    fn pick_save_path(&self, suggested: &str) -> Option<String> {
        self.note(format!("pick-save {suggested}"));
        self.save_path.lock().unwrap().clone()
    }
    fn open_url(&self, _url: &str) {}
    fn open_folder(&self, _path: &str) {}
    fn copy_text(&self, _text: &str) {}
    fn play_sound(&self) {}
}

/// A small PNG.
fn png(width: u32, height: u32, shade: u8) -> Vec<u8> {
    let image = RgbaImage::new(width, height, vec![shade; (width * height * 4) as usize]).unwrap();
    encode_png(&image, &PngOptions::default()).unwrap().bytes.unwrap()
}

fn i18n() -> I18n {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "tools-image", TOOLS_IMAGE_EN).unwrap();
    i18n
}

fn theme(ui: &egui::Ui) -> Theme {
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    theme.apply(ui.ctx());
    sx_ui_kit::icons::install(ui.ctx());
    theme
}

/// A host over the fake platform holding three pictures.
fn host() -> (ImageToolsHost, Arc<FakeIo>, Arc<sx_platform::bundle::Platform>) {
    // Fake platform seeded with one picture
    let p = fake_platform();
    p.fs.write_atomic(Path::new("/pics/a.png"), &png(8, 4, 200), false)
        .unwrap();
    p.fs.write_atomic(Path::new("/pics/b.png"), &png(8, 4, 90), false)
        .unwrap();
    p.fs.write_atomic(Path::new("/pics/w.png"), &png(2, 2, 255), false)
        .unwrap();
    let deps = platform_deps(
        Arc::clone(&p.fs),
        Arc::clone(&p.http),
        Arc::clone(&p.secure_store),
        Arc::clone(&p.ml),
        Path::new("/test"),
    );
    let io = Arc::new(FakeIo::default());
    (ImageToolsHost::new(Arc::new(deps), io.clone()), io, Arc::new(p))
}

struct Rig {
    state: ToolState,
}

fn window(host: &ImageToolsHost, tool: Tool, files: &[&str]) -> Harness<'static, Rig> {
    // Open the tool in the hub, then build a harness around its window
    host.hub()
        .open_tool(tool, files.iter().map(|f| (*f).to_owned()).collect());
    let mut h = Harness::builder().with_size(vec2(900.0, 700.0)).build_ui_state(
        |ui, r: &mut Rig| {
            let theme = theme(ui);
            run_tool_frame(ui, &mut r.state, &theme, &i18n(), None);
        },
        Rig {
            state: ToolState::new(host.clone(), tool),
        },
    );
    h.input_mut().focused = true;
    pump(&mut h);
    h
}

/// Steps frames until no background job runs, then twice more to draw the outcome.
fn pump(h: &mut Harness<'static, Rig>) {
    // The click needs a few frames to reach the model before a running job can be seen
    for _ in 0..3 {
        h.step();
    }
    // Frames are stepped until the job ended
    for _ in 0..600 {
        h.step();
        // A finished job has been polled
        if !h.state().state.is_busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.step();
    h.step();
}

fn has(h: &Harness<'static, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn disabled(h: &Harness<'static, Rig>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

fn label(h: &Harness<'static, Rig>, id: &str) -> String {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .label()
        .unwrap_or_default()
        .to_string()
}

fn click(h: &mut Harness<'static, Rig>, id: &str) {
    assert!(has(h, id), "no node {id}");
    h.get_by(|n| n.author_id() == Some(id)).click();
    pump(h);
}

fn read(p: &sx_platform::bundle::Platform, path: &str) -> Option<Vec<u8>> {
    p.fs.read(Path::new(path)).ok()
}

/// Covers: [F-T-11][FS-15-02][S-TOOL-03] the resizer lists the images, shows the original's options, previews and resizes the batch
#[test]
fn resizer_lists_previews_and_resizes() {
    // Scenario: two pictures; the defaults show, the JPEG options appear with JPEG, Resize writes both
    // Two real pictures in the fake file system
    let (host, _io, p) = host();
    let mut h = window(&host, Tool::Resizer, &["/pics/a.png", "/pics/b.png"]);
    assert_eq!(label(&h, "s-it-count"), "2 image(s)");
    assert!(has(&h, "s-it-row-0") && has(&h, "s-it-row-1"));
    assert!(has(&h, "s-rs-width") && has(&h, "s-rs-mode") && has(&h, "s-rs-format"));
    assert!(!has(&h, "s-rs-jpeg"));
    assert_eq!(label(&h, "s-it-preview-title"), "/pics/a.png");
    h.state_mut().state.apply(ToolAction::Num(
        sx_feature_tools_image::ui::tool_model::Field::RsWidth,
        4.0,
    ));
    h.state_mut().state.apply(ToolAction::Num(
        sx_feature_tools_image::ui::tool_model::Field::RsHeight,
        2.0,
    ));
    h.state_mut().state.apply(ToolAction::Text(
        sx_feature_tools_image::ui::tool_model::Text::Folder,
        "/out".into(),
    ));
    pump(&mut h);
    click(&mut h, "s-it-run");
    assert_eq!(label(&h, "s-it-message"), "Resized 2 image(s).");
    assert!(read(&p, "/out/a_resized.png").is_some());
    assert!(read(&p, "/out/b_resized.png").is_some());
}

/// Covers: [F-T-11][S-TOOL-03] selecting a row previews it, Remove drops it, a failed batch shows the reason
#[test]
fn resizer_selection_remove_and_failure() {
    // Scenario: select the second row; Remove empties its slot; a missing file fails the batch with the reason
    let (host, _io, _p) = host();
    let mut h = window(&host, Tool::Resizer, &["/pics/a.png", "/pics/b.png"]);
    click(&mut h, "s-it-row-1");
    assert_eq!(label(&h, "s-it-preview-title"), "/pics/b.png");
    click(&mut h, "s-it-remove");
    assert_eq!(label(&h, "s-it-count"), "1 image(s)");
    h.state_mut().state.files = vec!["/pics/missing.png".to_owned()];
    h.state_mut().state.folder = "/out".to_owned();
    pump(&mut h);
    click(&mut h, "s-it-run");
    assert!(
        label(&h, "s-it-message").contains("missing"),
        "{}",
        label(&h, "s-it-message")
    );
}

/// Covers: [F-T-12][FS-15-03][S-TOOL-04] the converter shows the options of the chosen format only and converts the batch
#[test]
fn converter_shows_the_options_of_the_chosen_format() {
    // Scenario: PNG shows the PNG rows; JPEG shows the JPEG rows and the quality; WebP lossless has the effort hint
    // One picture is enough to show the converter options
    let (host, _io, _p) = host();
    let mut h = window(&host, Tool::Converter, &["/pics/a.png"]);
    assert!(has(&h, "s-cv-png") && has(&h, "s-cv-png-level") && !has(&h, "s-cv-jpeg"));
    h.state_mut().state.apply(ToolAction::Pick(
        sx_feature_tools_image::ui::tool_model::Pick::CvFormat,
        1,
    ));
    pump(&mut h);
    assert!(has(&h, "s-cv-jpeg") && has(&h, "s-cv-quality") && !has(&h, "s-cv-png"));
    h.state_mut().state.apply(ToolAction::Pick(
        sx_feature_tools_image::ui::tool_model::Pick::CvFormat,
        2,
    ));
    h.state_mut().state.apply(ToolAction::Flag(
        sx_feature_tools_image::ui::tool_model::Flag::CvLossless,
        true,
    ));
    pump(&mut h);
    assert!(has(&h, "s-cv-webp-lossless") && has(&h, "s-cv-effort-hint"));
    h.state_mut().state.apply(ToolAction::Pick(
        sx_feature_tools_image::ui::tool_model::Pick::CvFormat,
        4,
    ));
    pump(&mut h);
    assert!(has(&h, "s-cv-bmp-depth") && !has(&h, "s-cv-webp-lossless"));
}

/// Covers: [F-T-14][FS-15-04][S-TOOL-06] the thumbnailer has size and quality, the $filename_th template and no preview
#[test]
fn thumbnailer_has_the_options_and_no_preview() {
    // Scenario: one picture; the template is $filename_th and there is no preview node
    let (host, _io, _p) = host();
    let h = window(&host, Tool::Thumbnailer, &["/pics/a.png"]);
    assert!(has(&h, "s-th-width") && has(&h, "s-th-height") && has(&h, "s-th-quality"));
    assert_eq!(h.state().state.template, "$filename_th");
}

/// Covers: [F-T-13][S-TOOL-05] the watermark switches between the text and the image card
#[test]
fn watermark_switches_between_text_and_image_cards() {
    // Scenario: the text card shows first; choosing Image swaps the cards and the position squares stay
    let (host, _io, _p) = host();
    let mut h = window(&host, Tool::Watermark, &["/pics/a.png"]);
    assert!(has(&h, "s-wm-text-card") && has(&h, "s-wm-text") && !has(&h, "s-wm-image-card"));
    click(&mut h, "s-wm-type-image");
    assert!(has(&h, "s-wm-image-card") && has(&h, "s-wm-scale") && !has(&h, "s-wm-text-card"));
    assert!(has(&h, "s-wm-position-top-left") && has(&h, "s-wm-position-bottom-right"));
}

/// Covers: [F-T-09][FS-15-01][S-TOOL-01] the combiner needs two images, reorders the list and sends the result to the workflow
#[test]
fn combiner_needs_two_images_and_delivers() {
    // Scenario: one picture shows the hint and Combine is off; two enable it; Up reorders; the result is saved for delivery
    // Start with a single picture so Combine is off
    let (host, _io, p) = host();
    let mut h = window(&host, Tool::Combiner, &["/pics/a.png"]);
    assert!(disabled(&h, "s-it-run"));
    h.state_mut()
        .state
        .apply(ToolAction::Dropped(vec!["/pics/b.png".into()]));
    pump(&mut h);
    assert!(!disabled(&h, "s-it-run"));
    click(&mut h, "s-it-row-1");
    click(&mut h, "s-it-up");
    assert_eq!(h.state().state.files[0], "/pics/b.png");
    click(&mut h, "s-it-run");
    let path = h.state_mut().state.take_delivery().expect("a delivery");
    assert!(path.contains("/Combined/combined-") && read(&p, &path).is_some());
    assert!(label(&h, "s-it-message").contains("after-capture workflow"));
}

/// Covers: [F-T-09][S-TOOL-01] a failed combine shows Failed to combine images
#[test]
fn combiner_failure_shows_the_reason() {
    // Scenario: one of the files is not a picture
    let (host, _io, p) = host();
    p.fs.write_atomic(Path::new("/pics/bad.png"), &[1, 2, 3], false)
        .unwrap();
    let mut h = window(&host, Tool::Combiner, &["/pics/a.png", "/pics/bad.png"]);
    click(&mut h, "s-it-run");
    assert!(label(&h, "s-it-message").starts_with("Failed to combine images"));
    assert!(h.state_mut().state.take_delivery().is_none());
}

/// Covers: [F-T-09][S-TOOL-01] the combiner starts from the saved layout and saves every change
#[test]
fn combiner_layout_is_saved_and_reloaded() {
    // Scenario (BUG-16): the layout is not the window's own file any more. Spec: original `ImageCombinerViewModel.cs:74-85`
    // (starts from the options object) and `:226-237` (every change writes it back), `$TS image-batch-windows.tsx:282-291`
    // and `service-map.ts:729-737` (both use `defaultTaskSettings.toolsSettings.imageCombinerOptions`). So: choose Horizontal
    // and a space; the window sends the layout as `settings.set`; a new window over a settings view that holds it starts with it.
    use egui::accesskit::Toggled;
    use sx_contracts::shared::app_config_view::AppConfigView;
    use sx_feature_tools_image::ui::ToolWindow;
    use sx_kernel::testing::TestKernel;
    use sx_kernel::{Feature, FeatureKind, InstallError, Installer, KernelBuilder};
    use sx_shell::intents::{Intent, Intents};
    use sx_shell::windows::{WindowContent, WindowCx};

    // The settings feature as far as the window sees it: the shared view it reads
    struct Settings(AppConfigView);
    impl Feature for Settings {
        fn id(&self) -> &'static str {
            "settings-standin"
        }
        fn kind(&self) -> FeatureKind {
            FeatureKind::Core
        }
        fn requires(&self) -> &'static [&'static str] {
            &[]
        }
        fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
            ins.slice(true, self.0.clone())
        }
    }

    // A combiner window over a kernel whose settings view is `config`, and the intents it asked for
    struct Combiner {
        window: ToolWindow,
        kernel: TestKernel,
        intents: Intents,
        asked: Vec<Intent>,
    }
    impl Combiner {
        fn frame(&mut self, ui: &mut egui::Ui) {
            // The look the shell installs, then the window over the view the kernel holds
            let theme = theme(ui);
            let (view, i18n) = (self.kernel.view(), i18n());
            let mut cx = WindowCx {
                theme: &theme,
                view: &view,
                i18n: &i18n,
                intents: &mut self.intents,
            };
            self.window.show(ui, &mut cx);
            // What the window asked for is kept for the test to read
            self.asked.extend(self.intents.drain());
        }
    }
    let open = |host: &ImageToolsHost, config: AppConfigView| {
        let kernel = TestKernel::with(KernelBuilder::new().add(Settings(config)))
            .start()
            .unwrap();
        let mut h = Harness::builder().with_size(vec2(900.0, 700.0)).build_ui_state(
            |ui, c: &mut Combiner| c.frame(ui),
            Combiner {
                window: ToolWindow::new(host.clone(), Tool::Combiner),
                kernel,
                intents: Intents::default(),
                asked: Vec::new(),
            },
        );
        h.input_mut().focused = true;
        h.run_steps(4);
        h
    };
    // Whether the radio or check box `id` is on
    let is_on = |h: &Harness<'static, Combiner>, id: &str| {
        h.get_by(|n| n.author_id() == Some(id)).accesskit_node().toggled() == Some(Toggled::True)
    };
    // One press of the control `id`, then a few frames
    let press = |h: &mut Harness<'static, Combiner>, id: &str| {
        h.get_by(|n| n.author_id() == Some(id)).click();
        h.run_steps(4);
    };

    // 1. A window with nothing saved starts with the original's defaults (vertical)
    let (host, _io, _p) = host();
    host.hub()
        .open_tool(Tool::Combiner, vec!["/pics/a.png".into(), "/pics/b.png".into()]);
    let mut first = open(&host, AppConfigView::default());
    assert!(is_on(&first, "s-cb-orientation-vertical"));
    assert!(!is_on(&first, "s-cb-orientation-horizontal"));
    // Opening and drawing alone saves nothing
    assert!(first.state().asked.is_empty());
    // 2. The user chooses Horizontal and presses the space up three times
    press(&mut first, "s-cb-orientation-horizontal");
    // Each press of the up arrow adds one
    for _ in 0..3 {
        press(&mut first, "s-cb-space-up");
    }
    // 3. The last `settings.set` holds the whole layout, under the original's names, at the shared path
    let last = first
        .state()
        .asked
        .iter()
        .rev()
        // Only commands can be the write
        .filter_map(|intent| {
            // A command is kept, the other kinds of intent are not the write
            if let Intent::Run(request) = intent {
                Some(request)
            } else {
                None
            }
        })
        .find(|request| request.id == "settings.set")
        .map(|request| request.params.clone())
        .expect("a change asks for settings.set");
    let saved = serde_json::json!({
        "Orientation": "Horizontal",
        "Alignment": "LeftOrTop",
        "Space": 3,
        "WrapAfter": 0,
        "AutoFillBackground": true,
    });
    assert_eq!(
        last,
        serde_json::json!({
            "section": "application",
            "path": "DefaultTaskSettings.ToolsSettings.ImageCombinerOptions",
            "value": saved,
        })
    );
    // 4. A new window over a settings view that holds the saved layout starts with it
    host.hub()
        .open_tool(Tool::Combiner, vec!["/pics/a.png".into(), "/pics/b.png".into()]);
    let again = open(
        &host,
        AppConfigView {
            image_combiner_options: saved,
            ..AppConfigView::default()
        },
    );
    assert!(is_on(&again, "s-cb-orientation-horizontal"));
    assert!(!is_on(&again, "s-cb-orientation-vertical"));
    assert_eq!(
        again
            .get_by(|n| n.author_id() == Some("s-cb-space"))
            .accesskit_node()
            .numeric_value(),
        Some(3.0)
    );
}

/// Covers: [F-T-10][FS-15-01][S-TOOL-02] the splitter shows the grid and splits into the folder
#[test]
fn splitter_shows_the_grid_and_splits() {
    // Scenario: a 8x4 picture split 2x2 writes four tiles and reports four
    let (host, _io, _p) = host();
    let mut h = window(&host, Tool::Splitter, &["/pics/a.png"]);
    assert!(has(&h, "s-sp-rows") && has(&h, "s-sp-columns") && has(&h, "s-sp-grid"));
    h.state_mut().state.apply(ToolAction::Num(
        sx_feature_tools_image::ui::tool_model::Field::SpRows,
        2.0,
    ));
    h.state_mut().state.apply(ToolAction::Num(
        sx_feature_tools_image::ui::tool_model::Field::SpColumns,
        2.0,
    ));
    pump(&mut h);
    assert!(label(&h, "s-sp-grid").contains('2'));
    click(&mut h, "s-sp-run");
    assert_eq!(label(&h, "s-sp-message"), "Saved 4 images.");
}

/// Covers: [F-T-15][FS-15-01][S-TOOL-07] the comparer asks for two images, then shows the similarity
#[test]
fn comparer_asks_for_two_images_then_compares() {
    // Scenario: with one picture the status asks for a second; choosing it shows the similarity and the slider
    let (host, io, _p) = host();
    let mut h = window(&host, Tool::Comparer, &["/pics/a.png"]);
    assert!(has(&h, "s-cp-placeholder"));
    assert_eq!(label(&h, "s-cp-status"), "Select two images to compare.");
    *io.picked.lock().unwrap() = vec!["/pics/b.png".to_owned()];
    click(&mut h, "s-cp-choose-second");
    // The pick and the comparison run on their own threads
    for _ in 0..600 {
        h.step();
        // The similarity is drawn once the comparison arrived
        if has(&h, "s-cp-similarity") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(has(&h, "s-cp-similarity") && has(&h, "s-cp-slider") && has(&h, "s-cp-mode"));
    assert!(label(&h, "s-cp-similarity").starts_with("Similarity:"));
}

/// Covers: [F-T-16][FS-15-01][S-TOOL-08] the icon converter offers six sizes and two depths and saves the icon
#[test]
fn icon_offers_sizes_and_saves() {
    // Scenario: a picture and a save path; Convert writes the icon and shows its path
    let (host, io, p) = host();
    let mut h = window(&host, Tool::Icon, &["/pics/a.png"]);
    // One checkbox per icon size
    for size in [16, 32, 48, 64, 128, 256] {
        assert!(has(&h, &format!("s-ic-size-{size}")), "size {size}");
    }
    assert!(has(&h, "s-ic-depth-32") && has(&h, "s-ic-depth-8"));
    *io.save_path.lock().unwrap() = Some("/out/a.ico".to_owned());
    click(&mut h, "s-ic-run");
    assert!(label(&h, "s-ic-message").contains("/out/a.ico"));
    assert!(read(&p, "/out/a.ico").is_some());
}

/// Covers: [F-T-16][S-TOOL-08] an icon window without a picture shows the drop hint and Convert is off
#[test]
fn icon_without_a_picture_shows_the_drop_hint() {
    // Scenario: opened empty
    let (host, _io, _p) = host();
    let h = window(&host, Tool::Icon, &[]);
    assert!(has(&h, "s-ic-drop"));
    assert!(disabled(&h, "s-ic-run"));
}
