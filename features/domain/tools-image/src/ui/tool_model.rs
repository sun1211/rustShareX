//! What the eight image tool windows show and do, without any drawing: the file list, the options of the tool, the
//! background job and the message line. Ported from `$TS packages/ui-dom/src/tools/image-tools/{batch-tool-window,
//! image-batch-windows,image-single-windows}.tsx`.

use crate::host::ImageToolsHost;
use crate::tools::{Preview, Run, Single, Tool, preview, run_batch, run_combine, run_single};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use sx_beautify::{WatermarkOptions, WatermarkPosition, WatermarkType};
use sx_codecs::IconBitDepth;
use sx_codecs::image_size;
use sx_contracts::message::MessageArg;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_kernel::ReadView;
use sx_kernel::i18n::I18n;
use sx_tools_image::{
    CombinerAlignment, CombinerOptions, CombinerOrientation, ConverterFormat, ConverterOptions,
    ImageToolRequest, ResizeFormat, ResizeMode, add_existing_files, can_combine, can_convert,
    can_generate_thumbnails, can_resize, can_split, default_split_output_folder, directory_of, grid_size,
    has_background_color, has_quality, move_item,
};

/// Where the application settings keep the combiner's layout: the default task settings' tools settings, shared with the task
/// menu's combine (Original: `TaskSettingsTools.ImageCombinerOptions` of `Program.DefaultTaskSettings`).
pub const COMBINER_OPTIONS_PATH: &str = "DefaultTaskSettings.ToolsSettings.ImageCombinerOptions";

/// The standard icon sizes, in the order of the window.
pub const ICON_SIZES: [u32; 6] = [16, 32, 48, 64, 128, 256];

/// Position names in the order of the nine squares.
pub const POSITIONS: [WatermarkPosition; 9] = [
    WatermarkPosition::TopLeft,
    WatermarkPosition::TopCenter,
    WatermarkPosition::TopRight,
    WatermarkPosition::MiddleLeft,
    WatermarkPosition::Center,
    WatermarkPosition::MiddleRight,
    WatermarkPosition::BottomLeft,
    WatermarkPosition::BottomCenter,
    WatermarkPosition::BottomRight,
];

/// A number the user edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// Resizer width.
    RsWidth,
    /// Resizer height.
    RsHeight,
    /// Resizer JPEG quality.
    RsQuality,
    /// Thumbnail width.
    ThWidth,
    /// Thumbnail height.
    ThHeight,
    /// Thumbnail quality.
    ThQuality,
    /// Converter quality.
    CvQuality,
    /// Converter PNG compression level.
    CvPngLevel,
    /// Combiner space.
    CbSpace,
    /// Combiner wrap.
    CbWrap,
    /// Watermark margin.
    WmMargin,
    /// Watermark opacity.
    WmOpacity,
    /// Watermark text size.
    WmSize,
    /// Watermark image scale.
    WmScale,
    /// Watermark rotation.
    WmRotation,
    /// Splitter rows.
    SpRows,
    /// Splitter columns.
    SpColumns,
    /// The comparison slider.
    CpSlider,
}

/// A choice from a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Resizer mode (Fill, Fit, Stretch).
    RsMode,
    /// Resizer format (PNG, JPEG).
    RsFormat,
    /// Converter format.
    CvFormat,
    /// Converter PNG bit depth.
    CvPngDepth,
    /// Converter PNG filter.
    CvPngFilter,
    /// Converter BMP bit depth.
    CvBmpDepth,
    /// Converter GIF quantizer.
    CvGif,
    /// Converter JPEG subsampling.
    CvJpegSub,
    /// Combiner orientation.
    CbOrientation,
    /// Combiner alignment.
    CbAlignment,
    /// Watermark type.
    WmType,
    /// Watermark position.
    WmPosition,
    /// Comparer mode (slider, difference).
    CpMode,
    /// Icon bit depth.
    IcDepth,
}

/// A switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag {
    /// Converter WebP lossless.
    CvLossless,
    /// Combiner auto fill.
    CbFill,
}

/// A text box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Text {
    /// The output file name template.
    Template,
    /// The output folder.
    Folder,
    /// The watermark text.
    WmText,
    /// The watermark picture path.
    WmImage,
    /// The background colour of the resizer (JPEG) or the converter, as `#rrggbb`.
    Background,
    /// The watermark text colour, as `#rrggbb`.
    WmColor,
    /// The picture path typed into a single-picture window, or the comparer's first.
    Image,
    /// The path typed into the comparer's second box.
    SecondImage,
}

/// What the user asked for in a frame.
#[derive(Clone, Debug, PartialEq)]
pub enum ToolAction {
    /// Pick more pictures.
    Add,
    /// Remove the selected one.
    Remove,
    /// Move the selected one up.
    Up,
    /// Move the selected one down.
    Down,
    /// Select a row.
    Select(usize),
    /// Pick the output folder.
    BrowseFolder,
    /// Pick the picture of a single-picture slot (0 first, 1 second).
    BrowseSlot(usize),
    /// Pick the watermark picture.
    BrowseWatermark,
    /// Run the tool.
    Run,
    /// A number was edited.
    Num(Field, f64),
    /// A choice was made.
    Pick(Pick, usize),
    /// A switch was flipped.
    Flag(Flag, bool),
    /// A text was edited.
    Text(Text, String),
    /// An icon size was toggled.
    IconSize(u32, bool),
    /// Pictures were dropped on the window.
    Dropped(Vec<String>),
}

/// The message under the options.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Notice {
    Hint,
    Working,
    Resized(i64),
    Converted(i64),
    Thumbnails(i64),
    Watermarked(i64),
    Combined,
    CombineFailed(String),
    Split(i64),
    Icon(String),
    Failed(String),
}

/// What a finished job hands back.
enum Done {
    Batch(Result<Vec<String>, String>),
    Combined(Result<String, String>),
    Single(Result<Single, String>),
    Preview(String, Result<Preview, String>),
    Cancelled,
    Picked(PickFor, Vec<String>),
}

/// What a finished dialog was for.
#[derive(Clone, Copy)]
enum PickFor {
    List,
    Folder,
    Slot(usize),
    Watermark,
}

/// The default output name template of a tool.
fn default_template(tool: Tool) -> &'static str {
    // One template per tool
    match tool {
        Tool::Resizer => "$filename_resized",
        Tool::Converter => "$filename_converted",
        Tool::Thumbnailer => "$filename_th",
        Tool::Watermark => "$filename_watermark",
        Tool::Combiner | Tool::Splitter | Tool::Comparer | Tool::Icon => "",
    }
}

/// `#rrggbb` of a colour.
fn hex(color: [u8; 4]) -> String {
    format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2])
}

/// The colour of `#rrggbb`; `None` for anything else.
fn parse_hex(text: &str) -> Option<[u8; 4]> {
    let digits = text.trim().strip_prefix('#')?;
    // Exactly six hex digits
    if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let part = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?, 255])
}

/// The combiner layout of the saved `ImageCombinerOptions` object (`saved`; `Null` when none): a member that is missing or of
/// the wrong kind (an enum name that is no member, text where a number belongs) keeps its default, the others stay as saved.
///
/// Twin of `combiner_options` in `features/domain/tasks/src/commands/menu_actions.rs`, which reads the same object for the
/// task menu's combine. A feature may not depend on another feature, so the member parsing is written in both places: change
/// both together. Original: `ImageCombinerOptions` (`Orientation`, `Alignment`, `Space`, `WrapAfter`, `AutoFillBackground`).
fn combiner_options_of(saved: &serde_json::Value) -> CombinerOptions {
    let defaults = CombinerOptions::default();
    // A whole-number member, the default when missing or no number
    let number = |key: &str, fallback: i64| {
        saved
            .get(key)
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(fallback)
    };
    CombinerOptions {
        // The members of `ImageCombinerOrientation` by name
        orientation: match saved.get("Orientation").and_then(serde_json::Value::as_str) {
            Some("Horizontal") => CombinerOrientation::Horizontal,
            Some("Vertical") => CombinerOrientation::Vertical,
            // A name that is no member, or none: the default
            Some(_) | None => defaults.orientation,
        },
        // The members of `ImageCombinerAlignment` by name
        alignment: match saved.get("Alignment").and_then(serde_json::Value::as_str) {
            Some("Center") => CombinerAlignment::Center,
            Some("RightOrBottom") => CombinerAlignment::RightOrBottom,
            Some("LeftOrTop") => CombinerAlignment::LeftOrTop,
            // A name that is no member, or none: the default
            Some(_) | None => defaults.alignment,
        },
        space: number("Space", defaults.space),
        wrap_after: number("WrapAfter", defaults.wrap_after),
        auto_fill_background: saved
            .get("AutoFillBackground")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(defaults.auto_fill_background),
    }
}

/// The combiner layout as the settings document holds it: the five members under the original's names, the enums by member
/// name (Original: `ImageCombinerViewModel.OptionsChanged` writes all five back).
fn combiner_options_json(options: &CombinerOptions) -> serde_json::Value {
    serde_json::json!({
        "Orientation": match options.orientation {
            CombinerOrientation::Horizontal => "Horizontal",
            CombinerOrientation::Vertical => "Vertical",
        },
        "Alignment": match options.alignment {
            CombinerAlignment::LeftOrTop => "LeftOrTop",
            CombinerAlignment::Center => "Center",
            CombinerAlignment::RightOrBottom => "RightOrBottom",
        },
        "Space": options.space,
        "WrapAfter": options.wrap_after,
        "AutoFillBackground": options.auto_fill_background,
    })
}

/// A grid count as a number of cells to draw: at least one.
fn get_cell_count(count: i64) -> usize {
    usize::try_from(count.max(1)).unwrap_or(1)
}

/// The converter's words that depend on its options.
struct ConverterTexts {
    quality_key: &'static str,
    effort_hint: String,
    png_hint: String,
    jpeg_hint: String,
}

/// Everything the drawing needs.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolView {
    /// The tool the window is.
    pub tool: Tool,
    /// The list has Up and Down buttons.
    pub has_move: bool,
    /// The chosen watermark position.
    pub position: usize,
    /// The translation key of the window title.
    pub title_key: &'static str,
    /// The translation key of the run button.
    pub run_key: &'static str,
    /// The count text ("2 image(s)").
    pub count: String,
    /// One text per list row.
    pub rows: Vec<String>,
    /// The selected row.
    pub selected: Option<usize>,
    /// The list is empty.
    pub empty: bool,
    /// The run button works.
    pub can_run: bool,
    /// A job runs.
    pub busy: bool,
    /// The message line.
    pub message: String,
    /// The message is a failure.
    pub message_is_error: bool,
    /// The path of what the preview shows.
    pub preview_title: String,
    /// The preview failed.
    pub preview_error: String,
    /// "Previewing n images." under the combiner's picture, or empty.
    pub preview_note: String,
    /// The output name and folder card is shown.
    pub has_output: bool,
    /// The resizer shows its JPEG options.
    pub show_jpeg: bool,
    /// The converter format is PNG.
    pub cv_png: bool,
    /// The converter format is JPEG.
    pub cv_jpeg: bool,
    /// The converter format is BMP.
    pub cv_bmp: bool,
    /// The converter format is GIF.
    pub cv_gif: bool,
    /// The converter format is WebP.
    pub cv_webp: bool,
    /// The converter format has a quality.
    pub cv_quality: bool,
    /// The converter format has a background.
    pub cv_background: bool,
    /// The message key of the quality row (the effort for lossless WebP).
    pub cv_quality_key: &'static str,
    /// What the effort means, for lossless WebP only.
    pub cv_effort_hint: String,
    /// What the compression level means.
    pub cv_png_hint: String,
    /// What the chroma subsampling changes.
    pub cv_jpeg_hint: String,
    /// The three alignment names for the orientation.
    pub alignments: [String; 3],
    /// The watermark is a text.
    pub wm_text: bool,
    /// The splitter grid as columns × rows ("2 × 2").
    pub grid: String,
    /// The columns and rows of its drawing.
    pub grid_cells: (usize, usize),
    /// The comparer similarity text.
    pub similarity: String,
    /// The comparer status text.
    pub status: String,
    /// A comparison exists.
    pub has_comparison: bool,
    /// The chosen picture's size in words ("8 × 4 pixels"); empty until it is loaded.
    pub picture_size: String,
    /// The background colour (`#rrggbb`).
    pub background: String,
    /// The watermark colour (`#rrggbb`).
    pub wm_color: String,
    /// The second picture of the comparer.
    pub second: String,
    /// The first picture (comparer) or the only one (splitter, icon).
    pub first: String,
}

/// The state of one image tool window.
pub struct ToolState {
    host: ImageToolsHost,
    tool: Tool,
    session_id: u64,
    /// The session whose saved combiner layout was read (0 = none yet), so a layout loads once per session.
    options_session: u64,
    /// The combiner layout changed and waits to be sent to the settings (see [`ToolState::take_options`]).
    options_changed: bool,
    /// The file list (single-picture tools use the first slots).
    pub files: Vec<String>,
    /// The selected row.
    pub selected: Option<usize>,
    /// The output folder.
    pub folder: String,
    /// The output name template.
    pub template: String,
    /// Resizer width.
    pub rs_width: f64,
    /// Resizer height.
    pub rs_height: f64,
    /// Resizer mode index.
    pub rs_mode: usize,
    /// Resizer format index.
    pub rs_format: usize,
    /// Resizer JPEG quality.
    pub rs_quality: f64,
    /// Resizer JPEG background.
    pub rs_background: [u8; 4],
    /// Thumbnail width.
    pub th_width: f64,
    /// Thumbnail height.
    pub th_height: f64,
    /// Thumbnail quality.
    pub th_quality: f64,
    /// Converter options.
    pub cv: ConverterOptions,
    /// Combiner options.
    pub cb: CombinerOptions,
    /// Watermark options.
    pub wm: WatermarkOptions,
    /// Watermark picture path.
    pub wm_image: String,
    /// Splitter rows.
    pub sp_rows: f64,
    /// Splitter columns.
    pub sp_columns: f64,
    /// Comparer slider position.
    pub cp_slider: f64,
    /// Comparer mode index.
    pub cp_mode: usize,
    /// Icon sizes.
    pub ic_sizes: Vec<u32>,
    /// Icon bit depth index (0 = 32 bit, 1 = 8 bit).
    pub ic_depth: usize,
    notice: Notice,
    busy: bool,
    preview: Option<Arc<Vec<u8>>>,
    preview_key: String,
    preview_title: String,
    preview_error: String,
    comparison: Option<f64>,
    delivery: Option<String>,
    tx: Sender<Done>,
    rx: Receiver<Done>,
}

impl ToolState {
    /// A state for `tool` over `host`; the combiner reads its saved layout from the settings when a session opens
    /// ([`ToolState::load_options`]).
    pub fn new(host: ImageToolsHost, tool: Tool) -> Self {
        let (tx, rx) = channel();
        Self {
            host,
            tool,
            session_id: 0,
            options_session: 0,
            options_changed: false,
            files: Vec::new(),
            selected: None,
            folder: String::new(),
            template: default_template(tool).to_owned(),
            rs_width: 1920.0,
            rs_height: 1080.0,
            // Fit, the original's and `$TS`'s default (the list is Fill, Fit, Stretch)
            rs_mode: 1,
            rs_format: 0,
            rs_quality: 90.0,
            rs_background: [255, 255, 255, 255],
            th_width: 150.0,
            th_height: 150.0,
            th_quality: 90.0,
            cv: ConverterOptions::default(),
            cb: CombinerOptions::default(),
            // The window starts with the word "Watermark", not the library's "ShareX"
            wm: WatermarkOptions {
                text: "Watermark".to_owned(),
                ..WatermarkOptions::default()
            },
            wm_image: String::new(),
            sp_rows: 2.0,
            sp_columns: 2.0,
            cp_slider: 50.0,
            cp_mode: 0,
            ic_sizes: vec![16, 32, 48, 256],
            ic_depth: 0,
            notice: Notice::Hint,
            busy: false,
            preview: None,
            preview_key: String::new(),
            preview_title: String::new(),
            preview_error: String::new(),
            comparison: None,
            delivery: None,
            tx,
            rx,
        }
    }

    /// The tool of this window.
    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// A session is open.
    pub fn has_session(&self) -> bool {
        self.host.hub().tool(self.tool).is_some()
    }

    /// The combined picture's file, once, for the window to hand to the after-capture workflow.
    pub fn take_delivery(&mut self) -> Option<String> {
        self.delivery.take()
    }

    /// Whether a job runs.
    pub fn is_busy(&self) -> bool {
        self.busy
    }

    /// The preview picture.
    pub fn preview(&self) -> Option<&Arc<Vec<u8>>> {
        self.preview.as_ref()
    }

    /// Starts the combiner from the layout saved in the settings (Original: `ImageCombinerViewModel` starts from the options
    /// object it is given, `TaskHelpers.OpenImageCombiner`: `ImageCombinerOptions` of the default task settings). The layout
    /// is read once per session: a later frame must not undo a change that is still on its way to the settings.
    pub fn load_options(&mut self, view: &ReadView) {
        // Only the combiner has a saved layout
        if self.tool != Tool::Combiner {
            return;
        }
        // Without a session no window starts
        let Some(session) = self.host.hub().tool(self.tool) else {
            return;
        };
        // This session already read its layout
        if session.id == self.options_session {
            return;
        }
        self.options_session = session.id;
        // The shared view holds the saved object (`Null` when nothing is saved or the settings are not installed)
        let none = serde_json::Value::Null;
        let saved = view
            .get::<AppConfigView>()
            .map_or(&none, |config| &config.image_combiner_options);
        self.cb = combiner_options_of(saved);
    }

    /// The layout to save, once after each change (Original: `ImageCombinerViewModel.OptionsChanged` writes all five members
    /// back into the options object). The window sends it as `settings.set` on [`COMBINER_OPTIONS_PATH`].
    pub fn take_options(&mut self) -> Option<serde_json::Value> {
        // Nothing changed since the last take
        if !std::mem::take(&mut self.options_changed) {
            return None;
        }
        Some(combiner_options_json(&self.cb))
    }

    /// The orientation of an index.
    fn orientation(index: usize) -> CombinerOrientation {
        // Index 1 is the row layout
        if index == 1 {
            CombinerOrientation::Horizontal
        } else {
            CombinerOrientation::Vertical
        }
    }

    /// The alignment of an index.
    fn alignment(index: usize) -> CombinerAlignment {
        // The three alignments in window order
        match index {
            1 => CombinerAlignment::Center,
            2 => CombinerAlignment::RightOrBottom,
            _ => CombinerAlignment::LeftOrTop,
        }
    }

    /// The index of an alignment.
    fn alignment_index(alignment: CombinerAlignment) -> usize {
        // The three alignments in window order
        match alignment {
            CombinerAlignment::LeftOrTop => 0,
            CombinerAlignment::Center => 1,
            CombinerAlignment::RightOrBottom => 2,
        }
    }

    /// The combiner's orientation and alignment as list positions.
    pub fn combiner_indices(&self) -> (usize, usize) {
        // Index 1 is the row layout
        let orientation = usize::from(self.cb.orientation == CombinerOrientation::Horizontal);
        (orientation, Self::alignment_index(self.cb.alignment))
    }

    /// Takes over a new session (the file the job handed over is added at once).
    pub fn sync(&mut self) {
        // Without a session there is nothing to take over
        let Some(session) = self.host.hub().tool(self.tool) else {
            return;
        };
        // The same session was already taken over
        if session.id == self.session_id {
            return;
        }
        self.session_id = session.id;
        self.files.clear();
        self.selected = None;
        self.notice = Notice::Hint;
        self.comparison = None;
        self.preview = None;
        self.preview_key.clear();
        self.add_files(&session.files);
    }

    /// The files that exist join the list; the first one is selected when nothing was.
    fn add_files(&mut self, added: &[String]) {
        let files = Arc::clone(&self.host.deps().files);
        let exists = |path: &str| files.read(path).is_ok();
        self.files = add_existing_files(&self.files, Some(added), &exists);
        // A single-picture tool keeps only the slots it has
        self.files.truncate(self.slots());
        // The first picture is selected and decides the default folder
        if self.selected.is_none() && !self.files.is_empty() {
            self.selected = Some(0);
        }
        self.follow_image();
    }

    /// How many pictures the tool keeps.
    fn slots(&self) -> usize {
        // Lists are unbounded, the others hold their slots
        match self.tool {
            Tool::Combiner | Tool::Resizer | Tool::Converter | Tool::Watermark | Tool::Thumbnailer => {
                usize::MAX
            }
            Tool::Splitter | Tool::Icon => 1,
            Tool::Comparer => 2,
        }
    }

    /// The splitter's folder follows the picture's folder while none was chosen.
    fn follow_image(&mut self) {
        // Only the splitter derives its folder from the picture
        if self.tool != Tool::Splitter {
            return;
        }
        // Without a picture there is no folder to follow
        let Some(first) = self.files.first() else {
            return;
        };
        self.folder = default_split_output_folder(&self.folder, &directory_of(first));
    }

    /// The icon sizes that are chosen, in order.
    fn sizes(&self) -> Vec<u32> {
        ICON_SIZES
            .into_iter()
            .filter(|s| self.ic_sizes.contains(s))
            .collect()
    }

    /// The resize request of the options.
    fn resize_request(&self) -> ImageToolRequest {
        ImageToolRequest::Resize {
            width: self.rs_width as i64,
            height: self.rs_height as i64,
            mode: [ResizeMode::Fill, ResizeMode::Fit, ResizeMode::Stretch][self.rs_mode.min(2)],
            format: [ResizeFormat::Png, ResizeFormat::Jpeg][self.rs_format.min(1)],
            jpeg_quality: self.rs_quality as i64,
            background: self.rs_background,
        }
    }

    /// The thumbnail request of the options.
    fn thumbnail_request(&self) -> ImageToolRequest {
        ImageToolRequest::Thumbnail {
            width: self.th_width as i64,
            height: self.th_height as i64,
            quality: self.th_quality as i64,
        }
    }

    /// The icon request of the options.
    fn icon_request(&self) -> ImageToolRequest {
        ImageToolRequest::Icon {
            sizes: self.sizes(),
            bit_depth: [IconBitDepth::Bit32, IconBitDepth::Indexed8][self.ic_depth.min(1)],
        }
    }

    /// What a batch run does to every picture; `None` for the tools that do not batch.
    fn batch_run(&self) -> Option<Run> {
        // The three converters and the watermark batch over the list
        match self.tool {
            Tool::Resizer => Some(Run::Tool(self.resize_request())),
            Tool::Converter => Some(Run::Tool(ImageToolRequest::Convert(self.cv.clone()))),
            Tool::Thumbnailer => Some(Run::Tool(self.thumbnail_request())),
            Tool::Watermark => Some(Run::Watermark {
                options: self.wm.clone(),
                image: Some(self.wm_image.clone()).filter(|p| !p.is_empty()),
            }),
            Tool::Combiner | Tool::Splitter | Tool::Comparer | Tool::Icon => None,
        }
    }

    /// The folder exists as far as the window can tell (the write reports the rest).
    fn has_folder(&self) -> bool {
        !self.folder.trim().is_empty()
    }

    /// The run button works.
    pub fn can_run(&self) -> bool {
        let count = self.files.len();
        let (idle, folder) = (!self.busy, self.has_folder());
        let (width, height) = (self.rs_width as i64, self.rs_height as i64);
        // The rules of the original per tool
        match self.tool {
            Tool::Combiner => can_combine(count, self.busy),
            Tool::Splitter => {
                let (rows, columns) = grid_size(self.sp_rows, self.sp_columns);
                can_split(self.busy, count > 0, folder, rows, columns)
            }
            Tool::Resizer => can_resize(self.busy, count, width, height, folder, &self.template),
            Tool::Converter => can_convert(self.busy, count, folder, &self.template),
            Tool::Watermark => idle && count > 0 && folder && !self.template.trim().is_empty(),
            Tool::Thumbnailer => can_generate_thumbnails(
                self.busy,
                count,
                self.th_width as i64,
                self.th_height as i64,
                folder,
                &self.template,
            ),
            Tool::Comparer => false,
            Tool::Icon => idle && count > 0 && !self.sizes().is_empty(),
        }
    }

    /// Translates `key` with a count.
    fn counted(i18n: &I18n, key: &str, n: i64) -> String {
        i18n.tr_args(key, &[("n", MessageArg::Int(n))], None)
    }

    /// The message line text.
    fn message_text(&self, i18n: &I18n) -> String {
        // One text per notice
        match &self.notice {
            Notice::Hint => self.hint_text(i18n),
            Notice::Working => i18n.tr("it-working"),
            Notice::Resized(n) => Self::counted(i18n, "it-done-resized", *n),
            Notice::Converted(n) => Self::counted(i18n, "it-done-converted", *n),
            Notice::Thumbnails(n) => Self::counted(i18n, "it-done-thumbnails", *n),
            Notice::Watermarked(n) => Self::counted(i18n, "it-done-watermarked", *n),
            Notice::Combined => i18n.tr("it-done-combined"),
            Notice::CombineFailed(why) => {
                i18n.tr_args("it-combine-failed", &[("why", why.as_str().into())], None)
            }
            Notice::Split(n) => Self::counted(i18n, "it-done-split", *n),
            Notice::Icon(path) => i18n.tr_args("it-done-icon", &[("path", path.as_str().into())], None),
            Notice::Failed(why) => why.clone(),
        }
    }

    /// What to say before anything ran.
    fn hint_text(&self, i18n: &I18n) -> String {
        // The combiner asks for a second picture, the others say nothing
        match (self.tool, self.files.len() < 2) {
            (Tool::Combiner, true) => i18n.tr("it-combine-hint"),
            (Tool::Combiner, false)
            | (Tool::Splitter, _)
            | (Tool::Resizer, _)
            | (Tool::Converter, _)
            | (Tool::Watermark, _)
            | (Tool::Thumbnailer, _)
            | (Tool::Comparer, _)
            | (Tool::Icon, _) => String::new(),
        }
    }

    /// The translation key of the window title.
    fn title_key(&self) -> &'static str {
        // One title per tool
        match self.tool {
            Tool::Combiner => "it-title-combiner",
            Tool::Splitter => "it-title-splitter",
            Tool::Resizer => "it-title-resizer",
            Tool::Converter => "it-title-converter",
            Tool::Watermark => "it-title-watermark",
            Tool::Thumbnailer => "it-title-thumbnailer",
            Tool::Comparer => "it-title-comparer",
            Tool::Icon => "it-title-icon",
        }
    }

    /// The translation key of the run button.
    fn run_key(&self) -> &'static str {
        // One label per tool
        match self.tool {
            Tool::Combiner => "it-run-combine",
            Tool::Splitter => "it-run-split",
            Tool::Resizer => "it-run-resize",
            Tool::Converter => "it-run-convert",
            Tool::Watermark => "it-run-watermark",
            Tool::Thumbnailer => "it-run-thumbnails",
            Tool::Comparer => "it-run-compare",
            Tool::Icon => "it-run-icon",
        }
    }

    /// The window title.
    pub fn title(&self, i18n: &I18n) -> String {
        i18n.tr(self.title_key())
    }

    /// The comparer's status and similarity.
    fn comparer_texts(&self, i18n: &I18n) -> (String, String) {
        // A comparison shows its similarity, otherwise the status asks for two pictures
        match self.comparison {
            Some(similarity) => (
                String::new(),
                i18n.tr_args(
                    "it-similarity",
                    &[("value", format!("{similarity:.1}").into())],
                    None,
                ),
            ),
            None => (i18n.tr("it-compare-status"), String::new()),
        }
    }

    /// The names of the alignments for the orientation.
    fn alignment_names(&self, i18n: &I18n) -> [String; 3] {
        // A column aligns left/right, a row top/bottom
        let keys = match self.cb.orientation {
            CombinerOrientation::Vertical => ["it-align-left", "it-align-center", "it-align-right"],
            CombinerOrientation::Horizontal => ["it-align-top", "it-align-center", "it-align-bottom"],
        };
        keys.map(|key| i18n.tr(key))
    }

    /// The hint under the WebP and JPEG options.
    fn converter_texts(&self, i18n: &I18n) -> ConverterTexts {
        // Lossless WebP keeps every value, so its slider is the effort and says so
        let lossless = self.cv.format == ConverterFormat::Webp && self.cv.webp_lossless;
        // The row's words follow that one switch
        let (quality_key, effort_hint) = match lossless {
            true => ("it-cv-effort", i18n.tr("it-cv-effort-lossless")),
            false => ("it-cv-quality", String::new()),
        };
        ConverterTexts {
            quality_key,
            effort_hint,
            png_hint: i18n.tr("it-cv-level-hint"),
            jpeg_hint: i18n.tr("it-cv-jpeg-hint"),
        }
    }

    /// Everything the drawing needs.
    pub fn view(&self, i18n: &I18n) -> ToolView {
        // Row labels are the file names only, shown without folders
        let rows: Vec<String> = self
            .files
            .iter()
            .map(|f| f.rsplit(['/', '\\']).next().unwrap_or(f).to_owned())
            .collect();
        let (status, similarity) = self.comparer_texts(i18n);
        let cv_texts = self.converter_texts(i18n);
        let (rows_n, columns_n) = grid_size(self.sp_rows, self.sp_columns);
        ToolView {
            tool: self.tool,
            has_move: self.tool == Tool::Combiner,
            position: POSITIONS.iter().position(|p| *p == self.wm.position).unwrap_or(8),
            title_key: self.title_key(),
            run_key: self.run_key(),
            count: Self::counted(i18n, "it-count", self.files.len() as i64),
            empty: self.files.is_empty(),
            rows,
            selected: self.selected,
            can_run: self.can_run(),
            busy: self.busy,
            message: self.message_text(i18n),
            message_is_error: matches!(self.notice, Notice::Failed(_) | Notice::CombineFailed(_)),
            preview_title: self.preview_title.clone(),
            preview_error: self.preview_error.clone(),
            preview_note: self.preview_note(i18n),
            has_output: self.tool != Tool::Combiner,
            show_jpeg: self.rs_format == 1,
            cv_png: self.cv.format == ConverterFormat::Png,
            cv_jpeg: self.cv.format == ConverterFormat::Jpeg,
            cv_bmp: self.cv.format == ConverterFormat::Bmp,
            cv_gif: self.cv.format == ConverterFormat::Gif,
            cv_webp: self.cv.format == ConverterFormat::Webp,
            cv_quality: has_quality(self.cv.format),
            cv_background: has_background_color(&self.cv),
            cv_quality_key: cv_texts.quality_key,
            cv_effort_hint: cv_texts.effort_hint,
            cv_png_hint: cv_texts.png_hint,
            cv_jpeg_hint: cv_texts.jpeg_hint,
            alignments: self.alignment_names(i18n),
            wm_text: self.wm.kind == WatermarkType::Text,
            grid: format!("{columns_n} × {rows_n}"),
            grid_cells: (get_cell_count(columns_n), get_cell_count(rows_n)),
            similarity,
            status,
            has_comparison: self.comparison.is_some(),
            picture_size: self.picture_size(i18n),
            background: self.background_text(),
            wm_color: hex([
                self.wm.text_color.r,
                self.wm.text_color.g,
                self.wm.text_color.b,
                255,
            ]),
            second: self.files.get(1).cloned().unwrap_or_default(),
            first: self.files.first().cloned().unwrap_or_default(),
        }
    }

    /// The size of the icon converter's picture as the old window words it.
    fn picture_size(&self, i18n: &I18n) -> String {
        // Only that window tells it, and only once the picture is there
        let shown = self.preview.as_deref().filter(|_| self.tool == Tool::Icon);
        // The header of the preview states it
        let Some((width, height)) = shown.and_then(|bytes| image_size(bytes)) else {
            // Nothing to say yet
            return String::new();
        };
        let args = [
            ("width", MessageArg::Int(i64::from(width))),
            ("height", MessageArg::Int(i64::from(height))),
        ];
        i18n.tr_args("it-ic-dims", &args, None)
    }

    /// How many pictures the combined preview shows; only the combiner says it, and only once there is a preview.
    fn preview_note(&self, i18n: &I18n) -> String {
        // Nothing to say without a combined picture
        if self.tool != Tool::Combiner || self.preview.is_none() {
            return String::new();
        }
        Self::counted(i18n, "it-previewing", self.files.len() as i64)
    }

    /// Applies one action of the frame.
    pub fn apply(&mut self, action: ToolAction) {
        // One branch per action
        match action {
            ToolAction::Add => self.pick(PickFor::List),
            ToolAction::BrowseFolder => self.pick(PickFor::Folder),
            ToolAction::BrowseSlot(slot) => self.pick(PickFor::Slot(slot)),
            ToolAction::BrowseWatermark => self.pick(PickFor::Watermark),
            ToolAction::Remove => self.remove_selected(),
            ToolAction::Up => self.move_selected(-1),
            ToolAction::Down => self.move_selected(1),
            ToolAction::Select(row) => self.selected = Some(row),
            ToolAction::Run => self.run(),
            ToolAction::Num(field, value) => self.set_number(field, value),
            ToolAction::Pick(pick, index) => self.set_pick(pick, index),
            ToolAction::Flag(flag, on) => self.set_flag(flag, on),
            ToolAction::Text(text, value) => self.set_text(text, value),
            ToolAction::IconSize(size, on) => self.toggle_icon_size(size, on),
            ToolAction::Dropped(paths) => self.add_files(&paths),
        }
    }

    /// Removes the selected row.
    fn remove_selected(&mut self) {
        // Without a selection nothing is removed
        let Some(row) = self.selected else {
            return;
        };
        // A stale row index removes nothing
        if row >= self.files.len() {
            return;
        }
        self.files.remove(row);
        // The selection stays on the row that moved up, or the last one
        self.selected = Some(row)
            .filter(|r| *r < self.files.len())
            .or(self.files.len().checked_sub(1));
    }

    /// Moves the selected row up or down.
    fn move_selected(&mut self, delta: i32) {
        // Without a selection nothing moves
        let Some(row) = self.selected else {
            return;
        };
        let item = self.files.get(row).cloned();
        self.files = move_item(&self.files, item.as_deref(), delta);
        // The selection follows the moved row when it moved
        let target = (row as i64 + i64::from(delta)).clamp(0, self.files.len() as i64 - 1) as usize;
        self.selected = Some(target);
    }

    /// Sets a number.
    fn set_number(&mut self, field: Field, value: f64) {
        // One field per branch
        match field {
            Field::RsWidth => self.rs_width = value,
            Field::RsHeight => self.rs_height = value,
            Field::RsQuality => self.rs_quality = value,
            Field::ThWidth => self.th_width = value,
            Field::ThHeight => self.th_height = value,
            Field::ThQuality => self.th_quality = value,
            Field::CvQuality => self.cv.quality = value as u32,
            Field::CvPngLevel => self.cv.png_compression_level = value as u32,
            Field::CbSpace => self.cb.space = value as i64,
            Field::CbWrap => self.cb.wrap_after = value as i64,
            Field::WmMargin => self.wm.margin = value,
            Field::WmOpacity => self.wm.opacity = value,
            Field::WmSize => self.wm.text_size = value,
            Field::WmScale => self.wm.image_scale = value,
            Field::WmRotation => self.wm.rotation = value,
            Field::SpRows => self.sp_rows = value,
            Field::SpColumns => self.sp_columns = value,
            Field::CpSlider => self.cp_slider = value,
        }
        // The combiner layout is saved as soon as it changes
        if matches!(field, Field::CbSpace | Field::CbWrap) {
            self.options_changed = true;
        }
    }

    /// Sets a choice.
    fn set_pick(&mut self, pick: Pick, index: usize) {
        // One choice per branch
        match pick {
            Pick::RsMode => self.rs_mode = index,
            Pick::RsFormat => self.rs_format = index,
            Pick::CvFormat => {
                self.cv.format = [
                    ConverterFormat::Png,
                    ConverterFormat::Jpeg,
                    ConverterFormat::Webp,
                    ConverterFormat::Gif,
                    ConverterFormat::Bmp,
                ][index.min(4)];
            }
            Pick::CvPngDepth => self.cv.png_bit_depth_index = index,
            Pick::CvPngFilter => self.cv.png_filter_index = index,
            Pick::CvBmpDepth => self.cv.bmp_bit_depth_index = index,
            Pick::CvGif => {
                self.cv.gif_quality = ["Default", "Bit8", "Octree", "Adaptive"][index.min(3)].to_owned()
            }
            Pick::CvJpegSub => self.cv.jpeg_subsampling_index = index,
            Pick::CbOrientation => self.cb.orientation = Self::orientation(index),
            Pick::CbAlignment => self.cb.alignment = Self::alignment(index),
            Pick::WmType => self.wm.kind = [WatermarkType::Text, WatermarkType::Image][index.min(1)],
            Pick::WmPosition => self.wm.position = POSITIONS[index.min(8)],
            Pick::CpMode => self.cp_mode = index,
            Pick::IcDepth => self.ic_depth = index,
        }
        // The combiner layout is saved as soon as it changes
        if matches!(pick, Pick::CbOrientation | Pick::CbAlignment) {
            self.options_changed = true;
        }
    }

    /// Sets a switch.
    fn set_flag(&mut self, flag: Flag, on: bool) {
        // One switch per branch
        match flag {
            Flag::CvLossless => self.cv.webp_lossless = on,
            Flag::CbFill => {
                self.cb.auto_fill_background = on;
                // The layout is saved as soon as it changes
                self.options_changed = true;
            }
        }
    }

    /// Sets a text.
    fn set_text(&mut self, text: Text, value: String) {
        // One text per branch
        match text {
            Text::Template => self.template = value,
            Text::Folder => self.folder = value,
            Text::WmText => self.wm.text = value,
            Text::WmImage => self.wm_image = value,
            Text::Image => self.type_image(0, value),
            Text::SecondImage => self.type_image(1, value),
            Text::Background => self.set_background(&value),
            Text::WmColor => {
                // A text that is not a colour keeps the old one
                if let Some(color) = parse_hex(&value) {
                    self.wm.text_color = sx_color::Rgba {
                        r: color[0],
                        g: color[1],
                        b: color[2],
                        a: 255,
                    };
                }
            }
        }
    }

    /// Sets the background of the resizer or the converter, whichever this window is.
    fn set_background(&mut self, value: &str) {
        // A text that is not a colour keeps the old one
        let Some(color) = parse_hex(value) else {
            return;
        };
        // The resizer and the converter each keep their own
        if self.tool == Tool::Resizer {
            self.rs_background = color;
        } else {
            self.cv.background_color = color;
        }
    }

    /// The background colour as text.
    fn background_text(&self) -> String {
        // The resizer and the converter each keep their own
        match self.tool {
            Tool::Resizer => hex(self.rs_background),
            Tool::Combiner
            | Tool::Splitter
            | Tool::Converter
            | Tool::Watermark
            | Tool::Thumbnailer
            | Tool::Comparer
            | Tool::Icon => hex(self.cv.background_color),
        }
    }

    /// Chooses or drops an icon size.
    fn toggle_icon_size(&mut self, size: u32, on: bool) {
        self.ic_sizes.retain(|s| *s != size);
        // A chosen size joins the set
        if on {
            self.ic_sizes.push(size);
        }
    }

    /// Opens a dialog on a thread and hands the answer back through the channel.
    fn pick(&mut self, target: PickFor) {
        let (io, tx, hub) = (
            Arc::clone(self.host.io()),
            self.tx.clone(),
            self.host.hub().clone(),
        );
        std::thread::spawn(move || {
            // A folder has its own dialog, pictures use the multi-file one
            let picked = match target {
                PickFor::Folder => io.pick_folder().into_iter().collect(),
                PickFor::List => io.pick_images(),
                PickFor::Slot(_) | PickFor::Watermark => io.pick_image().into_iter().collect(),
            };
            let _ = tx.send(Done::Picked(target, picked));
            hub.wake();
        });
    }

    /// The picture paths a run works on.
    fn inputs(&self) -> Vec<String> {
        self.files.clone()
    }

    /// Starts the tool on a thread.
    fn run(&mut self) {
        // A disabled button does nothing
        if !self.can_run() {
            return;
        }
        self.busy = true;
        self.notice = Notice::Working;
        let (host, tx, inputs) = (self.host.clone(), self.tx.clone(), self.inputs());
        let (folder, template) = (self.folder.clone(), self.template.clone());
        let work = self.work();
        std::thread::spawn(move || {
            let files = Arc::clone(&host.deps().files);
            let done = work.execute(&*files, &host, &inputs, &folder, &template);
            let _ = tx.send(done);
            host.hub().wake();
        });
    }

    /// What the run does.
    fn work(&self) -> Work {
        // The splitter and the icon converter have their own requests
        match self.tool {
            Tool::Combiner => Work::Combine(self.cb),
            Tool::Splitter => {
                let (rows, columns) = grid_size(self.sp_rows, self.sp_columns);
                Work::Single(ImageToolRequest::Split { rows, columns })
            }
            Tool::Icon => Work::Icon(self.icon_request()),
            Tool::Comparer => Work::Single(ImageToolRequest::Compare),
            Tool::Resizer | Tool::Converter | Tool::Watermark | Tool::Thumbnailer => {
                Work::Batch(self.batch_run().unwrap_or(Run::Tool(ImageToolRequest::Compare)))
            }
        }
    }

    /// Takes the finished jobs and refreshes the preview.
    pub fn poll(&mut self) {
        // Every finished job is applied in order
        while let Ok(done) = self.rx.try_recv() {
            self.finish(done);
        }
        self.refresh_preview();
    }

    /// Applies one finished job.
    fn finish(&mut self, done: Done) {
        // One branch per kind of job
        match done {
            Done::Batch(result) => self.finish_batch(result),
            Done::Combined(result) => self.finish_combine(result),
            Done::Single(result) => self.finish_single(result),
            Done::Preview(key, result) => self.finish_preview(&key, result),
            Done::Picked(target, picked) => self.finish_pick(target, picked),
            Done::Cancelled => self.finish_cancelled(),
        }
    }

    /// A save dialog was cancelled: nothing ran.
    fn finish_cancelled(&mut self) {
        self.busy = false;
        self.notice = Notice::Hint;
    }

    /// A batch finished.
    fn finish_batch(&mut self, result: Result<Vec<String>, String>) {
        self.busy = false;
        // The count names what was written; a failure says why
        self.notice = match result {
            Ok(written) => self.done_notice(written.len() as i64),
            Err(why) => Notice::Failed(why),
        };
    }

    /// The message of a finished batch.
    fn done_notice(&self, n: i64) -> Notice {
        // One message per batch tool
        match self.tool {
            Tool::Resizer => Notice::Resized(n),
            Tool::Converter => Notice::Converted(n),
            Tool::Thumbnailer => Notice::Thumbnails(n),
            Tool::Watermark => Notice::Watermarked(n),
            Tool::Combiner | Tool::Splitter | Tool::Comparer | Tool::Icon => Notice::Hint,
        }
    }

    /// A combine finished.
    fn finish_combine(&mut self, result: Result<String, String>) {
        self.busy = false;
        // A saved picture is kept for the window; a failure becomes the notice
        self.notice = match result {
            // The saved picture waits for the window to hand it to the workflow
            Ok(path) => {
                self.delivery = Some(path);
                Notice::Combined
            }
            Err(why) => Notice::CombineFailed(why),
        };
    }

    /// A splitter, comparer or icon run finished.
    fn finish_single(&mut self, result: Result<Single, String>) {
        self.busy = false;
        // A failure says why, a success depends on the tool
        match result {
            Err(why) => self.notice = Notice::Failed(why),
            Ok(single) => self.single_done(single),
        }
    }

    /// The message of a successful single run.
    fn single_done(&mut self, single: Single) {
        // One message per tool
        match self.tool {
            Tool::Splitter => self.notice = Notice::Split(single.files.len() as i64),
            Tool::Icon => self.notice = Notice::Icon(single.files.first().cloned().unwrap_or_default()),
            Tool::Comparer => self.comparison = single.comparison.map(|c| c.similarity_percentage),
            Tool::Combiner | Tool::Resizer | Tool::Converter | Tool::Watermark | Tool::Thumbnailer => {}
        }
    }

    /// A dialog was answered.
    fn finish_pick(&mut self, target: PickFor, picked: Vec<String>) {
        // A cancelled dialog changes nothing
        let Some(first) = picked.first().cloned() else {
            return;
        };
        // Each dialog fills what it was for
        match target {
            PickFor::List => self.add_files(&picked),
            PickFor::Folder => self.folder = first,
            PickFor::Slot(slot) => self.set_slot(slot, first),
            PickFor::Watermark => self.wm_image = first,
        }
    }

    /// Puts a picture into a single-picture slot.
    fn type_image(&mut self, slot: usize, path: String) {
        // An emptied box means no picture at all, not a picture with an empty name; the comparer keeps its other picture
        if path.is_empty() && self.tool != Tool::Comparer {
            self.files.clear();
            return;
        }
        self.set_slot(slot, path);
    }

    /// Puts a picture in a slot of a fixed-slot tool.
    fn set_slot(&mut self, slot: usize, path: String) {
        // A slot beyond the list is reached through empty slots
        while self.files.len() <= slot {
            self.files.push(String::new());
        }
        self.files[slot] = path;
        self.selected = Some(0);
        self.comparison = None;
        self.follow_image();
    }

    /// The key of the preview the current options and pictures would show.
    fn wanted_preview(&self) -> Option<(String, Vec<String>, Run)> {
        let first = self.selected.and_then(|i| self.files.get(i)).cloned();
        // Each tool previews its own thing
        match self.tool {
            Tool::Resizer | Tool::Converter | Tool::Watermark => {
                let run = self.batch_run()?;
                Some((format!("{run:?}"), vec![first?], run))
            }
            Tool::Combiner => {
                // The combiner previews the whole list once there are two pictures
                let run = Run::Tool(ImageToolRequest::Combine(self.cb));
                // One picture alone has nothing to combine
                if self.files.len() < 2 {
                    return None;
                }
                Some((format!("{run:?}"), self.files.clone(), run))
            }
            Tool::Icon => {
                // The icon window shows the source picture
                let run = Run::Tool(ImageToolRequest::Convert(ConverterOptions::default()));
                Some(("icon".to_owned(), vec![self.files.first()?.clone()], run))
            }
            Tool::Comparer => {
                // Both pictures chosen: the difference is computed at once
                let run = Run::Tool(ImageToolRequest::Compare);
                // Both slots must hold a picture
                if self.files.len() != 2 || self.files.iter().any(String::is_empty) {
                    return None;
                }
                Some(("compare".to_owned(), self.files.clone(), run))
            }
            Tool::Splitter | Tool::Thumbnailer => None,
        }
    }

    /// Starts a preview job when the wanted preview changed.
    fn refresh_preview(&mut self) {
        // No preview wanted: nothing is shown
        let Some((options, files, run)) = self.wanted_preview() else {
            self.preview = None;
            self.preview_key.clear();
            // Nothing to preview without a picture
            return;
        };
        let key = format!("{options}|{files:?}");
        // The same preview is already shown or on its way
        if key == self.preview_key {
            return;
        }
        self.preview_key = key.clone();
        self.preview_title = files.first().cloned().unwrap_or_default();
        self.preview_error.clear();
        let (host, tx) = (self.host.clone(), self.tx.clone());
        std::thread::spawn(move || {
            let files_io = Arc::clone(&host.deps().files);
            let result = preview(&*files_io, &run, &files);
            let _ = tx.send(Done::Preview(key, result));
            host.hub().wake();
        });
    }

    /// A preview finished; a stale one is dropped.
    fn finish_preview(&mut self, key: &str, result: Result<Preview, String>) {
        // The options changed while it ran
        if key != self.preview_key {
            return;
        }
        // A picture is shown, a failure is told
        match result {
            Ok(shown) => {
                self.preview = shown.bytes.map(Arc::new);
                self.comparison = shown.similarity.or(self.comparison);
            }
            Err(why) => {
                self.preview = None;
                self.preview_error = why;
            }
        }
    }
}

/// What a run does on its thread.
enum Work {
    Batch(Run),
    Combine(CombinerOptions),
    Single(ImageToolRequest),
    Icon(ImageToolRequest),
}

impl Work {
    /// Runs it and says what happened.
    fn execute(
        &self,
        files: &dyn crate::remover::RemoverFiles,
        host: &ImageToolsHost,
        inputs: &[String],
        folder: &str,
        template: &str,
    ) -> Done {
        // One run per kind of work
        match self {
            Work::Batch(run) => Done::Batch(run_batch(files, run, inputs, folder, template)),
            Work::Combine(options) => Done::Combined(run_combine(files, options, inputs).and_then(|png| {
                // The picture is kept in a file the after-capture workflow takes over
                let folder = files
                    .models_folder()
                    .map(|m| sx_tools_image::directory_of(&m))
                    .unwrap_or_default();
                let millis = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis());
                let path = format!("{folder}/Combined/combined-{millis}.png");
                files.write(&path, &png).map(|()| path)
            })),
            Work::Icon(request) => {
                let stem =
                    sx_tools_image::file_name_without_extension(inputs.first().map_or("", String::as_str));
                // A cancelled dialog runs nothing
                match host.io().pick_save_path(&format!("{stem}.ico")) {
                    Some(path) => Done::Single(run_single(files, request, inputs, Some(&path))),
                    None => Done::Cancelled,
                }
            }
            Work::Single(request) => {
                let target = Some(folder).filter(|f| !f.is_empty());
                Done::Single(run_single(files, request, inputs, target))
            }
        }
    }
}
