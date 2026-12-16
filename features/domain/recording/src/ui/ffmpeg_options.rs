//! The screen recording options window (S-REC-03, F-REC-13..15): sources, video, audio and advanced tabs for the
//! recorder's FFmpeg options. Every list, range, hint and the command preview come from the options model; every change
//! is reported as a settings write so the host stores it under `captureSettings.ffmpegOptions`.
//!
//! Original: `FFmpegOptionsForm`. Ported from: `$TS packages/ui-dom/src/settings/ffmpeg/ffmpeg-options-window.tsx`.

use super::render::Look;
use super::setup::{mark_body, render_check, render_choice_when};
use egui::{Align, Layout, Margin, RichText, Ui, Vec2};
use serde_json::Value;
use std::collections::HashSet;
use sx_contracts::os::Os;
use sx_ffmpeg::FfmpegOptions;
use sx_recording_model::devices::DeviceCatalog;
use sx_recording_model::options_model::{
    AMF_QUALITIES, AMF_USAGES, AUDIO_CODECS, AudioPanel, Choice, CodecPanel, DeviceStatus, GIF_DITHERS,
    GIF_STATS_MODES, NVENC_PRESETS, NVENC_TUNES, OptionRange, QSV_PRESETS, X264_PRESETS, aac_bitrates,
    audio_panel, audio_source_choices, available_video_codecs, catalog_device_count, clamp_option,
    device_status_text, ffmpeg_command_preview, is_audio_unavailable, is_slow_x264_preset, mp3_qualities,
    number_or_default, opus_bitrates, uses_bayer_scale, video_codec_info, video_source_choices,
    vorbis_qualities, with_stored_choice,
};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_MD, H_SM, ICON_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, CardActionSpec, DialogHead, HeadTile, NumberFieldSpec, SelectOption,
    SelectSpec, TabSpec, TextAreaSpec, TextFieldSpec, TextKind, TileTone, button, button_ex, card_action,
    dialog_head, form_row, number_field, select, tabs, text_area, text_field, text_field_mono,
};

/// The settings section the options live in.
pub const OPTIONS_PATH: &str = "captureSettings.ffmpegOptions";

/// The wire names of the options with the keys the settings file uses (`CaptureSettings.FFmpegOptions`).
pub const SETTINGS_KEYS: [(&str, &str); 30] = [
    ("overrideCLIPath", "OverrideCLIPath"),
    ("cliPath", "CLIPath"),
    ("videoSource", "VideoSource"),
    ("audioSource", "AudioSource"),
    ("videoCodec", "VideoCodec"),
    ("audioCodec", "AudioCodec"),
    ("userArgs", "UserArgs"),
    ("useCustomCommands", "UseCustomCommands"),
    ("customCommands", "CustomCommands"),
    ("x264_Preset", "x264_Preset"),
    ("x264_CRF", "x264_CRF"),
    ("x264_Use_Bitrate", "x264_Use_Bitrate"),
    ("x264_Bitrate", "x264_Bitrate"),
    ("vPx_Bitrate", "VPx_Bitrate"),
    ("xviD_QScale", "XviD_QScale"),
    ("nvenc_Preset", "NVENC_Preset"),
    ("nvenc_Tune", "NVENC_Tune"),
    ("nvenc_Bitrate", "NVENC_Bitrate"),
    ("gifStatsMode", "GIFStatsMode"),
    ("gifDither", "GIFDither"),
    ("gifBayerScale", "GIFBayerScale"),
    ("amf_Usage", "AMF_Usage"),
    ("amf_Quality", "AMF_Quality"),
    ("amf_Bitrate", "AMF_Bitrate"),
    ("qsv_Preset", "QSV_Preset"),
    ("qsv_Bitrate", "QSV_Bitrate"),
    ("aac_Bitrate", "AAC_Bitrate"),
    ("opus_Bitrate", "Opus_Bitrate"),
    ("vorbis_QScale", "Vorbis_QScale"),
    ("mp3_QScale", "MP3_QScale"),
];

/// The settings-file key of an option's wire name.
pub fn settings_key(name: &str) -> Option<&'static str> {
    SETTINGS_KEYS
        .iter()
        .find(|(wire, _)| *wire == name)
        .map(|(_, key)| *key)
}

/// What the window asks of the host.
#[derive(Clone, Debug, PartialEq)]
pub enum OptionsEvent {
    /// Write one option (`captureSettings.ffmpegOptions.<name>`).
    Set {
        /// The wire name of the option.
        name: String,
        /// The new value.
        value: Value,
    },
    /// Write all options at once (Reset).
    Replace(Value),
    /// List the capture devices again.
    Refresh,
    /// Ask the user for the FFmpeg executable; answer with [`OptionsState::picked_path`].
    Browse,
}

/// The window's state: the options being edited and what the host reported about this FFmpeg.
pub struct OptionsState {
    /// The options as stored.
    pub options: FfmpegOptions,
    os: Os,
    catalog: Option<DeviceCatalog>,
    status: DeviceStatus,
    encoders: Option<HashSet<String>>,
    tab: usize,
    confirming_reset: bool,
    pending: Vec<OptionsEvent>,
}

impl OptionsState {
    /// A window over `options` on `os`; devices are being looked up.
    pub fn new(options: FfmpegOptions, os: Os) -> Self {
        Self {
            options,
            os,
            catalog: None,
            status: DeviceStatus::Looking,
            encoders: None,
            tab: 0,
            confirming_reset: false,
            pending: Vec::new(),
        }
    }

    /// The host listed the devices.
    pub fn set_catalog(&mut self, catalog: DeviceCatalog) {
        self.status = DeviceStatus::Found(catalog_device_count(&catalog));
        self.catalog = Some(catalog);
    }

    /// The host's search status (looking, failed).
    pub fn set_status(&mut self, status: DeviceStatus) {
        self.status = status;
    }

    /// The encoders this FFmpeg lists.
    pub fn set_encoders(&mut self, encoders: HashSet<String>) {
        self.encoders = Some(encoders);
    }

    /// Stored values of the video source combo.
    pub fn video_source_values(&self) -> Vec<String> {
        self.video_sources().into_iter().map(|(value, _)| value).collect()
    }

    /// Stored values of the video encoder combo.
    pub fn video_codec_values(&self) -> Vec<String> {
        self.video_codecs().into_iter().map(|(value, _)| value).collect()
    }

    /// Position of a preset in the x264 combo.
    pub fn x264_preset_index(&self, value: &str) -> usize {
        position_of(&X264_PRESETS, value)
    }

    /// Position of a dither in the GIF dither combo.
    pub fn gif_dither_index(&self, value: &str) -> usize {
        position_of(&GIF_DITHERS, value)
    }

    /// The user picked the executable: store it as the custom path.
    pub fn picked_path(&mut self, path: &str) -> Vec<OptionsEvent> {
        self.set("cliPath", Value::from(path));
        std::mem::take(&mut self.pending)
    }

    /// A number typed into a box: clamped to the box's range, then stored.
    pub fn type_number(&mut self, name: &str, value: f64) {
        self.set(name, Value::from(clamp_option(range_of(name), value)));
    }

    /// A text typed into a text box.
    pub fn type_text(&mut self, name: &str, value: &str) {
        self.set(name, Value::from(value));
    }

    /// Stores one option and queues the write; an option the model rejects is left alone.
    fn set(&mut self, name: &str, value: Value) {
        // A missing value ends the step here
        let Ok(Value::Object(mut map)) = serde_json::to_value(&self.options) else {
            // Nothing more to do on this path
            return;
        };
        map.insert(name.to_owned(), value.clone());
        // A value of the wrong type keeps the old options and writes nothing
        let Ok(next) = serde_json::from_value::<FfmpegOptions>(Value::Object(map)) else {
            return;
        };
        self.options = next;
        self.pending.push(OptionsEvent::Set {
            name: name.to_owned(),
            value,
        });
    }

    /// Stores the command the options generate as the custom template.
    fn seed_custom_commands(&mut self) {
        let preview = ffmpeg_command_preview(&self.options, self.os);
        self.set("customCommands", Value::from(preview));
    }

    /// Restores the encoding options and keeps the FFmpeg path and the chosen sources (the original's "Reset encoding options").
    fn reset(&mut self) {
        let keep = &self.options;
        let fresh = FfmpegOptions {
            override_cli_path: keep.override_cli_path,
            cli_path: keep.cli_path.clone(),
            video_source: keep.video_source.clone(),
            audio_source: keep.audio_source.clone(),
            ..FfmpegOptions::default()
        };
        self.options = fresh;
        self.confirming_reset = false;
        // Branch taken only when `Ok(value) = serde_json::to_value(&self.options)`
        if let Ok(value) = serde_json::to_value(&self.options) {
            self.pending.push(OptionsEvent::Replace(value));
        }
    }

    /// The video source combo: model list plus a stored value the list lacks.
    fn video_sources(&self) -> Vec<(String, String)> {
        let list = video_source_choices(self.os, self.catalog.as_ref());
        with_stored_choice(list, &self.options.video_source)
            .into_iter()
            .map(|c| (c.value, c.label))
            .collect()
    }

    /// The audio source combo.
    fn audio_sources(&self) -> Vec<(String, String)> {
        let list = audio_source_choices(self.catalog.as_ref());
        with_stored_choice(list, &self.options.audio_source)
            .into_iter()
            .map(|c| (c.value, c.label))
            .collect()
    }

    /// The video encoder combo: hardware rows only when this FFmpeg lists them.
    fn video_codecs(&self) -> Vec<(String, String)> {
        available_video_codecs(self.encoders.as_ref(), &self.options.video_codec)
            .into_iter()
            .map(|c| (c.value.to_owned(), c.title.to_owned()))
            .collect()
    }
}

/// Where a value sits in a fixed list; the first entry when it is missing.
fn position_of(list: &[Choice], value: &str) -> usize {
    list.iter().position(|c| c.value == value).unwrap_or(0)
}

/// The range of a number box by its option name.
fn range_of(name: &str) -> OptionRange {
    match name {
        "x264_CRF" => OptionRange::Crf,
        "xviD_QScale" => OptionRange::Xvid,
        "gifBayerScale" => OptionRange::Bayer,
        _ => OptionRange::Bitrate,
    }
}

/// A fixed list as `(value, label)` pairs.
fn pairs(list: &[Choice]) -> Vec<(String, String)> {
    list.iter()
        .map(|c| (c.value.to_owned(), c.label.to_owned()))
        .collect()
}

/// A list of numbers as `(value, label)` pairs.
fn number_pairs(list: &[u32]) -> Vec<(String, String)> {
    list.iter().map(|n| (n.to_string(), n.to_string())).collect()
}

/// Room around the page under the tabs (`.p20`) and between its cards (`.g16`).
const PAGE: (i8, f32) = (20, 16.0);
/// Room left and right of the tab strip (`.px16`).
const TABS_SIDE: i8 = 16;
/// Room between a button and the box or line beside it.
const BESIDE: f32 = 8.0;
/// The height of the line that says what the device listing found.
const INFO_LINE: f32 = 16.0;

/// The window. Returns the writes and requests of this frame.
pub fn render_options(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState) -> Vec<OptionsEvent> {
    // The options as JSON, so one helper can show any field by its wire name
    let json = serde_json::to_value(&state.options).unwrap_or(Value::Null);
    // The footer band goes in first, so the page takes what is left above it
    let band = egui::Frame::new()
        .fill(look.theme.palette().bg_panel)
        .inner_margin(Margin::symmetric(16, 12));
    egui::Panel::bottom("fo-footer")
        .frame(band)
        .show(ui, |ui| render_footer(ui, look, state));
    let spacing = ui.spacing().item_spacing;
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    render_head(ui, look);
    egui::Frame::new()
        .inner_margin(Margin::symmetric(TABS_SIDE, 0))
        .show(ui, |ui| render_tabs(ui, look, state));
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(Margin::same(PAGE.0))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = spacing;
                    render_tab_body(ui, look, state, &json);
                });
        });
    std::mem::take(&mut state.pending)
}

/// The head: the video tile, the title and what the window is for.
fn render_head(ui: &mut Ui, look: &Look<'_>) {
    let (title, subtitle) = (look.i18n.tr("fo-title"), look.i18n.tr("fo-subtitle"));
    let head = DialogHead {
        text: &title,
        text_id: None,
        subtitle: Some(&subtitle),
        tile: Some(HeadTile {
            icon: Icon::Video,
            tone: TileTone::Accent,
            id: None,
            label: &title,
        }),
    };
    dialog_head(ui, look.theme, &head);
}

/// The four tabs.
fn render_tabs(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState) {
    let t = |key: &str| look.i18n.tr(key);
    let (sources, video, audio, advanced) = (
        t("fo-tab-sources"),
        t("fo-tab-video"),
        t("fo-tab-audio"),
        t("fo-tab-advanced"),
    );
    let specs = [
        TabSpec {
            id: "fo-tab-sources",
            label: &sources,
            enabled: true,
        },
        TabSpec {
            id: "fo-tab-video",
            label: &video,
            enabled: true,
        },
        TabSpec {
            id: "fo-tab-audio",
            label: &audio,
            enabled: true,
        },
        TabSpec {
            id: "fo-tab-advanced",
            label: &advanced,
            enabled: true,
        },
    ];
    tabs(ui, look.theme, "fo-tabs", &t("fo-tabs"), &specs, &mut state.tab);
}

/// One panel per tab.
fn render_tab_body(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    match state.tab {
        0 => render_sources(ui, look, state, json),
        1 => render_video(ui, look, state, json),
        2 => render_audio(ui, look, state, json),
        _ => render_advanced(ui, look, state, json),
    }
}

/// A string option of the JSON.
fn text_of<'a>(json: &'a Value, name: &str) -> &'a str {
    json.get(name).and_then(Value::as_str).unwrap_or("")
}

/// A number option of the JSON.
fn number_of(json: &Value, name: &str) -> f64 {
    json.get(name).and_then(Value::as_f64).unwrap_or(0.0)
}

/// A bool option of the JSON.
fn bool_of(json: &Value, name: &str) -> bool {
    json.get(name).and_then(Value::as_bool).unwrap_or(false)
}

/// A select bound to a string option; writes when the user picks another entry.
fn render_option_choice(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &mut OptionsState,
    json: &Value,
    spec: (&str, &str, &str),
    list: &[(String, String)],
) {
    let (id, label_key, name) = spec;
    let label = look.i18n.tr(label_key);
    // Branch taken only when `Some(value) = render_choice_when(ui, look, id, &label, list,`
    if let Some(value) = render_choice_when(ui, look, id, &label, list, text_of(json, name), true) {
        state.set(name, Value::from(value));
    }
}

/// A select bound to a numeric option over a list of numbers; locked for animated image formats.
fn render_option_numbers(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &mut OptionsState,
    json: &Value,
    spec: (&str, &str, &str),
    list: &[u32],
) {
    let (id, label_key, name) = spec;
    let entries = number_pairs(list);
    // A stored value outside the list shows the first entry
    let fallback = list.first().copied().unwrap_or(0);
    let shown = number_or_default(list, number_of(json, name) as u32, fallback);
    let locked = is_audio_unavailable(&state.options.video_codec);
    let label = look.i18n.tr(label_key);
    // Branch taken only when `Some(value) = render_choice_when(ui, look, id, &label, &entr`
    if let Some(value) = render_choice_when(ui, look, id, &label, &entries, &shown.to_string(), !locked) {
        state.set(name, Value::from(value.parse::<f64>().unwrap_or(0.0)));
    }
}

/// A number box bound to a numeric option.
fn render_option_number(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &mut OptionsState,
    json: &Value,
    spec: (&str, &str, &str),
) {
    let (id, label_key, name) = spec;
    let range = range_of(name).bounds();
    let label = look.i18n.tr(label_key);
    let field = NumberFieldSpec {
        id,
        label: &label,
        min: range.0,
        max: range.1,
        step: 1.0,
        enabled: true,
        width: 120.0,
        suffix: None,
    };
    let mut value = number_of(json, name);
    ui.label(&label);
    // Only an edit is stored, clamped to the box's range
    if number_field(ui, look.theme, &field, &mut value).changed() {
        state.type_number(name, value);
    }
}

/// A checkbox bound to a bool option.
fn render_option_check(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &mut OptionsState,
    json: &Value,
    spec: (&str, &str, &str),
) {
    let (id, label_key, name) = spec;
    let mut value = bool_of(json, name);
    render_check(ui, look, id, label_key, &mut value);
    // A flip is stored
    if value != bool_of(json, name) {
        state.set(name, Value::from(value));
    }
}

/// A hint line with its own id.
fn render_hint(ui: &mut Ui, look: &Look<'_>, id: &str, key: &str) {
    let text = RichText::new(look.i18n.tr(key)).color(look.theme.palette().text_tertiary);
    let response = ui.label(text);
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, id);
}

/// A warning line with its own id.
fn render_warning(ui: &mut Ui, look: &Look<'_>, id: &str, key: &str) {
    let text = RichText::new(look.i18n.tr(key)).color(look.theme.palette().warning);
    let response = ui.label(text);
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, id);
}

/// The sources tab: the executable card and the capture sources card.
fn render_sources(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    mark_body(ui, "fo-sources");
    ui.spacing_mut().item_spacing.y = PAGE.1;
    render_executable_card(ui, look, state, json);
    render_sources_card(ui, look, state, json);
}

/// The custom path switch, the path box and Browse.
fn render_executable_card(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    // A card with the terminal glyph, as the old window
    let title = look.i18n.tr("fo-executable");
    let spec = CardActionSpec {
        id: "fo-card-executable",
        title: &title,
        icon: Some(Icon::Terminal),
    };
    card_action(
        ui,
        look.theme,
        &spec,
        |_| {},
        |ui| {
            render_option_check(
                ui,
                look,
                state,
                json,
                ("fo-custom-path", "fo-custom-path", "overrideCLIPath"),
            );
            render_executable_row(ui, look, state, json);
        },
    );
}

/// Refresh, the two source rows and what the listing found.
fn render_sources_card(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    // A card with the cable glyph: refresh, the two rows and the status line
    let title = look.i18n.tr("fo-sources-card");
    let spec = CardActionSpec {
        id: "fo-card-sources",
        title: &title,
        icon: Some(Icon::Cable),
    };
    card_action(
        ui,
        look.theme,
        &spec,
        |_| {},
        |ui| {
            render_refresh(ui, look, state);
            let video = state.video_sources();
            let spec = ("fo-video-source", "fo-video-source", "videoSource");
            render_source_row(ui, look, state, json, spec, &video);
            let audio = state.audio_sources();
            let spec = ("fo-audio-source", "fo-audio-source", "audioSource");
            render_source_row(ui, look, state, json, spec, &audio);
            render_device_status(ui, look, state);
        },
    );
}

/// The small Refresh devices button.
fn render_refresh(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState) {
    let label = look.i18n.tr("fo-refresh");
    let spec = ButtonSpec {
        id: "fo-refresh",
        label: &label,
        icon: Some(Icon::RefreshCw),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: true,
        height: H_SM,
    };
    // A click lists the devices again
    if button_ex(ui, look.theme, &spec).clicked() {
        state.pending.push(OptionsEvent::Refresh);
    }
}

/// One source as a row: its name in the label column and a select as wide as the rest.
fn render_source_row(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &mut OptionsState,
    json: &Value,
    (id, label_key, name): (&str, &str, &str),
    list: &[(String, String)],
) {
    let label = look.i18n.tr(label_key);
    let entries: Vec<SelectOption<'_>> = list
        .iter()
        .map(|(_, text)| SelectOption {
            label: text,
            enabled: true,
        })
        .collect();
    let mut selected = list.iter().position(|(value, _)| value == text_of(json, name));
    let before = selected;
    form_row(ui, look.theme, &label, |ui| {
        let spec = SelectSpec {
            id,
            label: &label,
            options: &entries,
            placeholder: "",
            enabled: true,
            width: ui.available_width(),
        };
        select(ui, look.theme, &spec, &mut selected);
    });
    // Only a changed selection is stored
    if selected != before
        && let Some((value, _)) = selected.and_then(|i| list.get(i))
    {
        state.set(name, Value::from(value.clone()));
    }
}

/// What the device listing found, after an info glyph.
fn render_device_status(ui: &mut Ui, look: &Look<'_>, state: &OptionsState) {
    let muted = look.theme.palette().text_tertiary;
    ui.scope(|ui| {
        // A line of small text, not as high as a control
        ui.spacing_mut().interact_size.y = INFO_LINE;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.add(Icon::Info.image(ICON_SM).tint(muted));
            let text = RichText::new(device_status_text(state.status))
                .size(12.0)
                .color(muted);
            let status = ui.label(text);
            sx_ui_kit::a11y::annotate(ui.ctx(), &status, "fo-device-status");
        });
    });
}

/// The path box and Browse; both off until the custom path is on.
fn render_executable_row(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    let custom = bool_of(json, "overrideCLIPath");
    // The placeholder names the program of this OS
    let hint_key = if state.os == Os::Windows {
        "fo-path-windows"
    } else {
        "fo-path-other"
    };
    let (label, hint) = (look.i18n.tr("fo-path"), look.i18n.tr(hint_key));
    let row = Vec2::new(ui.available_width(), H_MD);
    // Browse is placed first, at the right, and the box fills what it leaves
    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = BESIDE;
        let browse = look.i18n.tr("fo-browse");
        // A click opens the file picker
        if button(
            ui,
            look.theme,
            "fo-browse",
            &browse,
            ButtonVariant::Default,
            false,
            custom,
        )
        .clicked()
        {
            state.pending.push(OptionsEvent::Browse);
        }
        let spec = TextFieldSpec {
            id: "fo-path",
            label: &label,
            hint: &hint,
            kind: TextKind::Single,
            invalid: false,
            enabled: custom,
            width: ui.available_width(),
        };
        let mut path = text_of(json, "cliPath").to_owned();
        // Only an edit is stored
        if text_field_mono(ui, look.theme, &spec, &mut path).changed() {
            state.type_text("cliPath", &path);
        }
    });
}

/// The video tab: the encoder combo, its title and hint, and the panel of the chosen encoder.
fn render_video(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    mark_body(ui, "fo-video");
    let info = video_codec_info(&state.options.video_codec);
    ui.strong(look.i18n.tr("fo-video-card"));
    let codecs = state.video_codecs();
    render_option_choice(
        ui,
        look,
        state,
        json,
        ("fo-video-codec", "fo-video-encoder", "videoCodec"),
        &codecs,
    );
    let title = ui.label(info.title);
    sx_ui_kit::a11y::annotate(ui.ctx(), &title, "fo-codec-title");
    let hint = ui.label(info.hint);
    sx_ui_kit::a11y::annotate(ui.ctx(), &hint, "fo-codec-hint");
    ui.strong(look.i18n.tr("fo-encoder-settings"));
    // One arm per case of `info.panel`
    match info.panel {
        CodecPanel::X264 => render_x264(ui, look, state, json),
        CodecPanel::Vpx => render_option_number(
            ui,
            look,
            state,
            json,
            ("fo-vpx-bitrate", "fo-bitrate", "vPx_Bitrate"),
        ),
        CodecPanel::Xvid => render_xvid(ui, look, state, json),
        CodecPanel::Nvenc => render_nvenc(ui, look, state, json),
        CodecPanel::Amf => render_amf(ui, look, state, json),
        CodecPanel::Qsv => render_qsv(ui, look, state, json),
        CodecPanel::Gif => render_gif(ui, look, state, json),
        CodecPanel::None => render_hint(ui, look, "fo-no-settings", "fo-no-settings"),
    }
}

/// The x264 panel: preset, slow warning, bitrate switch and the CRF or bitrate box.
fn render_x264(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    // The steps of render x264, in order
    mark_body(ui, "fo-x264");
    render_option_choice(
        ui,
        look,
        state,
        json,
        ("fo-x264-preset", "fo-preset", "x264_Preset"),
        &pairs(&X264_PRESETS),
    );
    render_slow_warning(ui, look, json);
    render_option_check(
        ui,
        look,
        state,
        json,
        ("fo-x264-use-bitrate", "fo-use-bitrate", "x264_Use_Bitrate"),
    );
    render_x264_quality(ui, look, state, json);
}

/// The warning under a slow preset; nothing for the others.
fn render_slow_warning(ui: &mut Ui, look: &Look<'_>, json: &Value) {
    // Only slow presets risk dropped frames
    if is_slow_x264_preset(text_of(json, "x264_Preset")) {
        render_warning(ui, look, "fo-x264-warning", "fo-slow-warning");
    }
}

/// Bitrate mode swaps the CRF box for the bitrate box.
fn render_x264_quality(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    match bool_of(json, "x264_Use_Bitrate") {
        true => render_option_number(
            ui,
            look,
            state,
            json,
            ("fo-x264-bitrate", "fo-bitrate", "x264_Bitrate"),
        ),
        false => render_crf(ui, look, state, json),
    }
}

/// The CRF box with its hint.
fn render_crf(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    render_option_number(ui, look, state, json, ("fo-x264-crf", "fo-crf", "x264_CRF"));
    render_hint(ui, look, "fo-crf-hint", "fo-crf-hint");
}

/// The Xvid panel.
fn render_xvid(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    mark_body(ui, "fo-xvid");
    render_option_number(
        ui,
        look,
        state,
        json,
        ("fo-xvid-quality", "fo-xvid-quality", "xviD_QScale"),
    );
    render_hint(ui, look, "fo-xvid-hint", "fo-xvid-hint");
}

/// The NVENC panel.
fn render_nvenc(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    mark_body(ui, "fo-nvenc");
    render_option_choice(
        ui,
        look,
        state,
        json,
        ("fo-nvenc-preset", "fo-preset", "nvenc_Preset"),
        &pairs(&NVENC_PRESETS),
    );
    render_option_choice(
        ui,
        look,
        state,
        json,
        ("fo-nvenc-tune", "fo-tune", "nvenc_Tune"),
        &pairs(&NVENC_TUNES),
    );
    render_option_number(
        ui,
        look,
        state,
        json,
        ("fo-nvenc-bitrate", "fo-bitrate", "nvenc_Bitrate"),
    );
}

/// The AMF panel.
fn render_amf(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    mark_body(ui, "fo-amf");
    render_option_choice(
        ui,
        look,
        state,
        json,
        ("fo-amf-usage", "fo-usage", "amf_Usage"),
        &pairs(&AMF_USAGES),
    );
    render_option_choice(
        ui,
        look,
        state,
        json,
        ("fo-amf-quality", "fo-quality", "amf_Quality"),
        &pairs(&AMF_QUALITIES),
    );
    render_option_number(
        ui,
        look,
        state,
        json,
        ("fo-amf-bitrate", "fo-bitrate", "amf_Bitrate"),
    );
}

/// The Quick Sync panel.
fn render_qsv(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    mark_body(ui, "fo-qsv");
    render_option_choice(
        ui,
        look,
        state,
        json,
        ("fo-qsv-preset", "fo-preset", "qsv_Preset"),
        &pairs(&QSV_PRESETS),
    );
    render_option_number(
        ui,
        look,
        state,
        json,
        ("fo-qsv-bitrate", "fo-bitrate", "qsv_Bitrate"),
    );
}

/// The GIF panel: palette mode, dither and (for bayer) the scale.
fn render_gif(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    mark_body(ui, "fo-gif");
    render_option_choice(
        ui,
        look,
        state,
        json,
        ("fo-gif-stats", "fo-palette", "gifStatsMode"),
        &pairs(&GIF_STATS_MODES),
    );
    render_option_choice(
        ui,
        look,
        state,
        json,
        ("fo-gif-dither", "fo-dither", "gifDither"),
        &pairs(&GIF_DITHERS),
    );
    render_bayer(ui, look, state, json);
}

/// The Bayer scale, only for the bayer dither.
fn render_bayer(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    // Other dithers have no scale
    if uses_bayer_scale(text_of(json, "gifDither")) {
        render_bayer_scale(ui, look, state, json);
    }
}

/// The scale box with its hint.
fn render_bayer_scale(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    render_option_number(
        ui,
        look,
        state,
        json,
        ("fo-gif-bayer-scale", "fo-bayer", "gifBayerScale"),
    );
    render_hint(ui, look, "fo-bayer-hint", "fo-bayer-hint");
}

/// The audio tab: the encoder, the animated-image warning and the panel of the chosen encoder.
fn render_audio(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    mark_body(ui, "fo-audio");
    ui.strong(look.i18n.tr("fo-audio-card"));
    render_option_choice(
        ui,
        look,
        state,
        json,
        ("fo-audio-codec", "fo-audio-encoder", "audioCodec"),
        &pairs(&AUDIO_CODECS),
    );
    render_audio_warning(ui, look, state);
    ui.strong(look.i18n.tr("fo-encoder-settings"));
    // One arm per case of `audio_panel(text_of(json, "audioCodec"))`
    match audio_panel(text_of(json, "audioCodec")) {
        AudioPanel::Aac => render_option_numbers(
            ui,
            look,
            state,
            json,
            ("fo-aac-bitrate", "fo-audio-bitrate", "aac_Bitrate"),
            &aac_bitrates(),
        ),
        AudioPanel::Opus => render_option_numbers(
            ui,
            look,
            state,
            json,
            ("fo-opus-bitrate", "fo-audio-bitrate", "opus_Bitrate"),
            &opus_bitrates(),
        ),
        AudioPanel::Vorbis => render_option_numbers(
            ui,
            look,
            state,
            json,
            ("fo-vorbis-quality", "fo-audio-quality", "vorbis_QScale"),
            &vorbis_qualities(),
        ),
        AudioPanel::Mp3 => render_mp3(ui, look, state, json),
    }
}

/// The warning for animated image formats.
fn render_audio_warning(ui: &mut Ui, look: &Look<'_>, state: &OptionsState) {
    // Animated images carry no audio
    if is_audio_unavailable(&state.options.video_codec) {
        render_warning(ui, look, "fo-audio-warning", "fo-audio-unavailable");
    }
}

/// The MP3 quality and its hint.
fn render_mp3(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    render_option_numbers(
        ui,
        look,
        state,
        json,
        ("fo-mp3-quality", "fo-audio-quality", "mp3_QScale"),
        &mp3_qualities(),
    );
    render_hint(ui, look, "fo-lower-better", "fo-lower-better");
}

/// The advanced tab: extra arguments, custom commands and the command box.
fn render_advanced(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    mark_body(ui, "fo-advanced");
    ui.strong(look.i18n.tr("fo-advanced-card"));
    let (label, hint) = (look.i18n.tr("fo-user-args"), look.i18n.tr("fo-user-args-hint"));
    let spec = TextFieldSpec {
        id: "fo-user-args",
        label: &label,
        hint: &hint,
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: 420.0,
    };
    let mut args = text_of(json, "userArgs").to_owned();
    ui.label(&label);
    // Only an edit is stored
    if text_field(ui, look.theme, &spec, &mut args).changed() {
        state.type_text("userArgs", &args);
    }
    render_use_custom(ui, look, state, json);
    render_hint(ui, look, "fo-placeholders", "fo-placeholders");
    render_command_box(ui, look, state, json);
}

/// The custom-commands switch; turning it on seeds an empty template with the generated command.
fn render_use_custom(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    let before = bool_of(json, "useCustomCommands");
    let mut on = before;
    render_check(ui, look, "fo-use-custom", "fo-use-custom", &mut on);
    // Only a flip is stored
    if on == before {
        return;
    }
    state.set("useCustomCommands", Value::from(on));
    // An empty template is seeded so there is something to edit
    if on && state.options.custom_commands.is_empty() {
        state.seed_custom_commands();
    }
}

/// The command box: the stored template when custom commands are on, else the generated command (read-only).
fn render_command_box(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState, json: &Value) {
    let custom = bool_of(json, "useCustomCommands");
    let label = look.i18n.tr("fo-command");
    let spec = TextAreaSpec {
        id: "fo-command",
        label: &label,
        hint: "",
        rows: 6,
        read_only: !custom,
        mono: true,
        enabled: custom,
        width: 640.0,
    };
    // One arm per case of `let mut text = match custom`
    let mut text = match custom {
        true => text_of(json, "customCommands").to_owned(),
        false => ffmpeg_command_preview(&state.options, state.os),
    };
    ui.label(&label);
    // Only the editable template can change
    if text_area(ui, look.theme, &spec, &mut text).changed() && custom {
        state.type_text("customCommands", &text);
    }
}

/// Reset options, or its inline confirmation.
fn render_footer(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState) {
    match state.confirming_reset {
        true => render_reset_confirm(ui, look, state),
        false => render_reset_button(ui, look, state),
    }
}

/// The Reset button.
fn render_reset_button(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState) {
    let label = look.i18n.tr("fo-reset-options");
    let spec = ButtonSpec {
        id: "fo-reset",
        label: &label,
        icon: Some(Icon::RotateCcw),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: true,
        height: H_MD,
    };
    // A click asks before anything is reset
    if button_ex(ui, look.theme, &spec).clicked() {
        state.confirming_reset = true;
    }
}

/// "Reset all options?" with Cancel and Reset.
fn render_reset_confirm(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState) {
    let row = Vec2::new(ui.available_width(), H_MD);
    ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Center), |ui| {
        let ask = ui.label(look.i18n.tr("fo-reset-ask"));
        sx_ui_kit::a11y::annotate(ui.ctx(), &ask, "fo-reset-confirm");
        // The answers stand at the right end of the band
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = BESIDE;
            render_reset_answers(ui, look, state);
        });
    });
}

/// Reset, then Cancel, placed right to left.
fn render_reset_answers(ui: &mut Ui, look: &Look<'_>, state: &mut OptionsState) {
    let reset = look.i18n.tr("fo-reset");
    // Reset restores the encoding options
    if button(
        ui,
        look.theme,
        "fo-reset-confirm-button",
        &reset,
        ButtonVariant::Default,
        true,
        true,
    )
    .clicked()
    {
        state.reset();
    }
    let cancel = look.i18n.tr("fo-reset-cancel");
    // Cancel keeps everything
    if button(
        ui,
        look.theme,
        "fo-reset-cancel",
        &cancel,
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked()
    {
        state.confirming_reset = false;
    }
}
