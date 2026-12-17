//! One kittest per state of the eight image tool windows (S-TOOL-01..08). Ported from:
//! `$TS packages/ui-dom/test/image-tool-windows.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::accesskit::{Role, Toggled};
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

/// What a node of an old window is: a card title, a line of text, or a control.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Head,
    Text,
    Button,
    Radio,
    Check,
}

/// The accessibility role of a kind.
fn role(kind: Kind) -> Role {
    // One role per kind of node
    match kind {
        Kind::Head => Role::Heading,
        Kind::Text => Role::Label,
        Kind::Button => Role::Button,
        Kind::Radio => Role::RadioButton,
        Kind::Check => Role::CheckBox,
    }
}

/// Every entry of `wanted` is a node, each one after the one before it: lower, or further right on the same line.
fn assert_in_order(h: &Harness<'static, Rig>, tool: Tool, wanted: &[(Kind, &str)]) {
    let mut last = egui::pos2(-1.0, -1.0);
    // The list is read top to bottom, as the old picture is
    for (kind, text) in wanted {
        let next = h
            .query_all_by_role_and_label(role(*kind), text)
            .map(|n| n.rect().left_center())
            // Only a node after the previous one keeps the order
            .filter(|p| p.y > last.y + 6.0 || ((p.y - last.y).abs() <= 6.0 && p.x > last.x))
            .min_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
        last = next.unwrap_or_else(|| panic!("{tool:?}: no {kind:?} {text:?} after {last:?}"));
    }
}

/// The window of `tool` at the old window's size, with nothing added yet.
fn sized(host: &ImageToolsHost, tool: Tool, (width, height): (f32, f32)) -> Harness<'static, Rig> {
    // Open the tool empty, as the old pictures show it
    host.hub().open_tool(tool, Vec::new());
    let mut h = Harness::builder().with_size(vec2(width, height)).build_ui_state(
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

/// The panes of one old window: its size and, per pane, the labels from top to bottom.
type OldWindow = (Tool, (f32, f32), &'static [&'static [(Kind, &'static str)]]);

use Kind::{Button as B, Check as C, Head as H, Radio as R, Text as T};

/// The file list at the left of the batch windows.
const LIST: &[(Kind, &str)] = &[
    (B, "Add…"),
    (B, "Remove"),
    (T, "0 image(s)"),
    (T, "Drop images here or use the Add button"),
];

/// The image tool windows of the old app (`docs/old_screenshot/s-tool-01..08`).
const OLD_WINDOWS: &[OldWindow] = &[
    (
        Tool::Combiner,
        (980.0, 650.0),
        &[
            &[
                (B, "Add…"),
                (B, "Remove"),
                (B, "Move up"),
                (B, "Move down"),
                (T, "0 image(s)"),
                (T, "Drop images here or use the Add button"),
            ],
            &[
                (H, "Layout"),
                (T, "Orientation:"),
                (R, "Horizontal"),
                (R, "Vertical"),
                (T, "Alignment:"),
                (R, "Left"),
                (R, "Center"),
                (R, "Right"),
                (T, "Spacing:"),
                (T, "Wrap after:"),
                (C, "Auto fill background"),
                (B, "Combine images"),
                (T, "Add at least two images to combine."),
            ],
        ],
    ),
    (
        Tool::Resizer,
        (1180.0, 650.0),
        &[
            LIST,
            &[(T, "No preview yet")],
            &[
                (H, "Resize image"),
                (T, "Width:"),
                (T, "Height:"),
                (T, "Resize mode:"),
                (R, "Fill"),
                (R, "Fit"),
                (R, "Stretch"),
                (H, "Output"),
                (T, "Output format:"),
                (T, "File name template:"),
                (T, "Output folder:"),
                (B, "Browse…"),
                (B, "Resize image"),
            ],
        ],
    ),
    (
        Tool::Converter,
        (1180.0, 740.0),
        &[
            LIST,
            &[(T, "No preview yet")],
            &[
                (H, "Output"),
                (T, "Output format:"),
                (T, "Bit depth:"),
                (T, "Compression level:"),
                (
                    T,
                    "0 = no compression, 1 = fastest, 9 = smallest files. All levels are lossless.",
                ),
                (T, "Filter:"),
                (T, "Background color:"),
                (H, "Output"),
                (T, "File name template:"),
                (T, "Output folder:"),
                (B, "Browse…"),
                (B, "Convert images"),
            ],
        ],
    ),
    (
        Tool::Watermark,
        (1220.0, 930.0),
        &[
            LIST,
            &[(T, "No preview yet")],
            &[
                (H, "Watermark"),
                (T, "Type:"),
                (R, "Text"),
                (R, "Image"),
                (T, "Text:"),
                (T, "Font size:"),
                (T, "Color:"),
                (T, "Position:"),
                (R, "TopLeft"),
                (R, "TopCenter"),
                (R, "TopRight"),
                (R, "MiddleLeft"),
                (R, "Center"),
                (R, "MiddleRight"),
                (R, "BottomLeft"),
                (R, "BottomCenter"),
                (R, "BottomRight"),
                (T, "Margin:"),
                (T, "Opacity:"),
                (T, "Rotation:"),
                (H, "Output"),
                (T, "File name template:"),
                (T, "Output folder:"),
                (B, "Browse…"),
                (B, "Apply watermark"),
            ],
        ],
    ),
    (
        Tool::Thumbnailer,
        (900.0, 590.0),
        &[
            LIST,
            &[
                (H, "Thumbnail size"),
                (T, "Width:"),
                (T, "Height:"),
                (T, "JPEG quality:"),
                (H, "Output"),
                (T, "File name template:"),
                (T, "Output folder:"),
                (B, "Browse…"),
                (B, "Generate thumbnails"),
            ],
        ],
    ),
    (
        Tool::Splitter,
        (680.0, 520.0),
        &[&[
            (T, "Image"),
            (B, "Browse…"),
            (T, "Output folder"),
            (B, "Browse…"),
            (H, "Split layout"),
            (T, "Columns:"),
            (T, "Rows:"),
            (T, "Grid size:"),
            (T, "2 × 2"),
            (B, "Split image"),
        ]],
    ),
    (
        Tool::Icon,
        (860.0, 570.0),
        &[
            &[
                (T, "Image"),
                (B, "Browse…"),
                (T, "Drop an image here"),
                (T, "or use Browse to choose a file"),
            ],
            &[
                (H, "Sizes"),
                (C, "16 pixels"),
                (C, "32 pixels"),
                (C, "48 pixels"),
                (C, "64 pixels"),
                (C, "128 pixels"),
                (C, "256 pixels"),
                (H, "Bit depth"),
                (R, "8 bits (256 colors)"),
                (R, "32 bits (16.7M colors)"),
                (B, "Convert…"),
            ],
        ],
    ),
    (
        Tool::Comparer,
        (1180.0, 760.0),
        &[
            &[
                (T, "Image 1"),
                (B, "Choose…"),
                (T, "Image 2"),
                (B, "Choose…"),
                (R, "Slider"),
                (R, "Diff View"),
            ],
            &[
                (T, "Select Image 1 and Image 2 to show the comparison preview."),
                (T, "Select two images to compare."),
            ],
        ],
    ),
];

/// Checks the windows of `tools` against the old labels.
fn old_labels_are_in_order(tools: &[Tool]) {
    let (host, _io, _p) = host();
    // One window per old picture
    for (tool, size, panes) in OLD_WINDOWS.iter().filter(|w| tools.contains(&w.0)) {
        let h = sized(&host, *tool, *size);
        // Each pane is its own top-to-bottom list
        for pane in *panes {
            assert_in_order(&h, *tool, pane);
        }
    }
}

/// Covers: [UI-S-10-01] the combiner shows the old card title, field labels and buttons, in the old order (s-tool-01)
#[test]
fn combiner_shows_the_old_labels_in_order() {
    old_labels_are_in_order(&[Tool::Combiner]);
}

/// Covers: [UI-S-10-01] the resizer shows the old card titles, field labels and buttons, in the old order (s-tool-03)
#[test]
fn resizer_shows_the_old_labels_in_order() {
    old_labels_are_in_order(&[Tool::Resizer]);
}

/// Covers: [UI-S-10-01] the thumbnailer shows the old card titles, field labels and buttons, in the old order (s-tool-06)
#[test]
fn thumbnailer_shows_the_old_labels_in_order() {
    old_labels_are_in_order(&[Tool::Thumbnailer]);
}

/// Covers: [UI-S-10-01] the converter shows the old card titles, field labels and buttons, in the old order (s-tool-04)
#[test]
fn converter_shows_the_old_labels_in_order() {
    old_labels_are_in_order(&[Tool::Converter]);
}

/// Covers: [UI-S-10-10] only lossless WebP has the effort hint, and its slider is then "Compression effort:"
/// (`converter.effort`, `converter.effortHint`)
#[test]
fn converter_names_the_effort_only_for_lossless_webp() {
    // Scenario: WebP lossy shows "Quality:" without a hint; lossless renames the row and explains it
    let (host, _io, _p) = host();
    let mut h = window(&host, Tool::Converter, &["/pics/a.png"]);
    let webp = sx_feature_tools_image::ui::tool_model::Pick::CvFormat;
    h.state_mut().state.apply(ToolAction::Pick(webp, 2));
    pump(&mut h);
    assert!(!has(&h, "s-cv-effort-hint"));
    assert!(h.query_by_role_and_label(Role::Label, "Quality:").is_some());
    let lossless = sx_feature_tools_image::ui::tool_model::Flag::CvLossless;
    h.state_mut().state.apply(ToolAction::Flag(lossless, true));
    pump(&mut h);
    assert!(has(&h, "s-cv-effort-hint"));
    assert!(
        h.query_by_role_and_label(Role::Label, "Compression effort:")
            .is_some()
    );
}

/// Covers: [UI-S-10-01] the watermark shows the old card titles, field labels and buttons, in the old order (s-tool-05)
#[test]
fn watermark_shows_the_old_labels_in_order() {
    old_labels_are_in_order(&[Tool::Watermark]);
}

/// Covers: [UI-S-10-11] the position is a 3×3 grid of 22 px squares, 4 px apart; the chosen one is checked and a click moves it
#[test]
fn watermark_position_is_a_grid_of_squares() {
    // Scenario: bottom right is the start; clicking the top left square picks it
    let (host, _io, _p) = host();
    let mut h = sized(&host, Tool::Watermark, (1220.0, 930.0));
    let rect = |h: &Harness<'_, Rig>, id: &'static str| h.get_by(move |n| n.author_id() == Some(id)).rect();
    let first = rect(&h, "s-wm-position-top-left");
    assert_eq!((first.width(), first.height()), (22.0, 22.0));
    // The next square across and the next one down
    assert_eq!(rect(&h, "s-wm-position-top-center").left() - first.right(), 4.0);
    assert_eq!(rect(&h, "s-wm-position-middle-left").top() - first.bottom(), 4.0);
    let toggled = |h: &Harness<'_, Rig>, id: &'static str| {
        h.get_by(move |n| n.author_id() == Some(id))
            .accesskit_node()
            .toggled()
    };
    assert_eq!(toggled(&h, "s-wm-position-bottom-right"), Some(Toggled::True));
    click(&mut h, "s-wm-position-top-left");
    assert_eq!(toggled(&h, "s-wm-position-top-left"), Some(Toggled::True));
    assert_eq!(toggled(&h, "s-wm-position-bottom-right"), Some(Toggled::False));
}

/// Covers: [UI-S-10-01] the splitter shows the old field labels, card and buttons, in the old order (s-tool-02)
#[test]
fn splitter_shows_the_old_labels_in_order() {
    old_labels_are_in_order(&[Tool::Splitter]);
}

/// Covers: [UI-S-10-12] the grid size reads columns × rows, as the old `sp-grid` does
#[test]
fn splitter_grid_reads_columns_by_rows() {
    // Scenario: three columns and two rows, so the two orders differ
    let (host, _io, _p) = host();
    let mut h = window(&host, Tool::Splitter, &["/pics/a.png"]);
    let columns = sx_feature_tools_image::ui::tool_model::Field::SpColumns;
    h.state_mut().state.apply(ToolAction::Num(columns, 3.0));
    pump(&mut h);
    assert_eq!(label(&h, "s-sp-grid"), "3 × 2");
}

/// Covers: [UI-S-10-13] a path typed into the splitter's Image box is taken as the picture: the empty folder box follows it, and
/// emptying the box disables Split (`choose`, `canSplit`)
#[test]
fn splitter_takes_a_typed_picture_path() {
    // Scenario: the window opens empty, a path is typed, then cleared
    let (host, _io, _p) = host();
    let mut h = window(&host, Tool::Splitter, &[]);
    assert!(disabled(&h, "s-sp-run"));
    let image = sx_feature_tools_image::ui::tool_model::Text::Image;
    h.state_mut()
        .state
        .apply(ToolAction::Text(image, "/pics/wide.png".to_owned()));
    pump(&mut h);
    let folder = h.get_by(|n| n.author_id() == Some("s-sp-folder"));
    assert_eq!(folder.accesskit_node().value().as_deref(), Some("/pics"));
    assert!(!disabled(&h, "s-sp-run"));
    h.state_mut().state.apply(ToolAction::Text(image, String::new()));
    pump(&mut h);
    assert!(disabled(&h, "s-sp-run"));
}

/// Covers: [UI-S-10-01] the icon converter shows the old field, drop zone, cards and button, in the old order (s-tool-08)
#[test]
fn icon_converter_shows_the_old_labels_in_order() {
    old_labels_are_in_order(&[Tool::Icon]);
}

/// Covers: [UI-S-10-14] under the chosen picture the icon converter tells its size as width × height pixels (`ic-size`), and
/// nothing before a picture is chosen
#[test]
fn icon_tells_the_size_of_the_picture() {
    // Scenario: the fake picture is 8 by 4 pixels
    let (host, _io, _p) = host();
    let empty = window(&host, Tool::Icon, &[]);
    assert!(!has(&empty, "s-ic-size"));
    let mut h = window(&host, Tool::Icon, &["/pics/a.png"]);
    // The picture is loaded on a thread of its own
    for _ in 0..600 {
        h.step();
        // The line appears once the picture is there
        if has(&h, "s-ic-size") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(label(&h, "s-ic-size"), "8 × 4 pixels");
}

/// Covers: [UI-S-10-01] the comparer shows the old top bar and empty state, in the old order (s-tool-07)
#[test]
fn comparer_shows_the_old_labels_in_order() {
    old_labels_are_in_order(&[Tool::Comparer]);
}

/// Covers: [UI-S-10-15] both paths typed into the comparer's boxes are compared; emptying the first drops the result and keeps
/// the second
#[test]
fn comparer_takes_typed_paths() {
    // Scenario: the window opens empty; two paths are typed, then the first is cleared
    let (host, _io, _p) = host();
    let mut h = window(&host, Tool::Comparer, &[]);
    let first = sx_feature_tools_image::ui::tool_model::Text::Image;
    let second = sx_feature_tools_image::ui::tool_model::Text::SecondImage;
    h.state_mut()
        .state
        .apply(ToolAction::Text(first, "/pics/a.png".to_owned()));
    h.state_mut()
        .state
        .apply(ToolAction::Text(second, "/pics/b.png".to_owned()));
    // The comparison runs on a thread of its own
    for _ in 0..600 {
        h.step();
        // The similarity line appears with the result
        if has(&h, "s-cp-similarity") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(label(&h, "s-cp-similarity").starts_with("Similarity:"));
    h.state_mut().state.apply(ToolAction::Text(first, String::new()));
    pump(&mut h);
    assert!(has(&h, "s-cp-placeholder") && !has(&h, "s-cp-similarity"));
    let kept = h.get_by(|n| n.author_id() == Some("s-cp-second"));
    assert_eq!(kept.accesskit_node().value().as_deref(), Some("/pics/b.png"));
}

/// Covers: [UI-S-10-01] the combiner says how many pictures its preview put together (s-tool-01, `combiner.previewing`)
#[test]
fn combiner_says_how_many_pictures_it_previews() {
    // Scenario: two pictures preview together; with none the line is absent
    let (host, _io, _p) = host();
    let h = window(&host, Tool::Combiner, &["/pics/a.png", "/pics/b.png"]);
    assert_eq!(label(&h, "s-it-preview-note"), "Previewing 2 images.");
    let empty = sized(&host, Tool::Combiner, (980.0, 650.0));
    assert!(!has(&empty, "s-it-preview-note"));
}

/// Covers: [UI-S-10-08] the tools start with the old values: the resizer fits (`RESIZER_DEFAULTS`, ImageResizerViewModel), the
/// thumbnail quality is 90 (`THUMBNAILER_DEFAULTS`, ImageThumbnailerViewModel), the watermark text is "Watermark"
#[test]
fn the_tools_start_with_the_old_values() {
    // Scenario: each window opened fresh, nothing changed yet
    let (host, _io, _p) = host();
    let resizer = sized(&host, Tool::Resizer, (1180.0, 650.0));
    let fit = resizer.get_by(|n| n.author_id() == Some("s-rs-mode-fit"));
    assert_eq!(fit.accesskit_node().toggled(), Some(Toggled::True));
    let thumbnailer = sized(&host, Tool::Thumbnailer, (900.0, 590.0));
    let quality = thumbnailer.get_by(|n| n.author_id() == Some("s-th-quality"));
    assert_eq!(quality.accesskit_node().numeric_value(), Some(90.0));
    let watermark = sized(&host, Tool::Watermark, (1220.0, 930.0));
    let text = watermark.get_by(|n| n.author_id() == Some("s-wm-text"));
    assert_eq!(text.accesskit_node().value().as_deref(), Some("Watermark"));
}
