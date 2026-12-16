//! Kittests of the screen recording options window (S-REC-03), ported from
//! `$TS packages/ui-dom/test/ffmpeg-options-window.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use sx_contracts::os::Os;
use sx_feature_recording::RECORDING_EN;
use sx_feature_recording::ui::ffmpeg_options::{OptionsEvent, OptionsState, render_options};
use sx_feature_recording::ui::render::Look;
use sx_ffmpeg::FfmpegOptions;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_recording_model::devices::{CatalogDevice, DeviceCatalog, MediaDeviceKind};
use sx_ui_kit::theme::{Accent, Mode, Theme};

struct App {
    state: OptionsState,
    events: Vec<OptionsEvent>,
}

fn device(name: &str, kind: MediaDeviceKind) -> CatalogDevice {
    CatalogDevice {
        id: name.to_owned(),
        name: name.to_owned(),
        kind,
        index: None,
    }
}

fn catalog(os: Os) -> DeviceCatalog {
    let windows = os == Os::Windows;
    DeviceCatalog {
        platform: os,
        // Branch taken only when `microphones: if windows`
        microphones: if windows {
            vec![device("Mic One", MediaDeviceKind::Microphone)]
        } else {
            vec![]
        },
        system_audio: vec![],
        // Branch taken only when `cameras: if windows`
        cameras: if windows {
            vec![device("Cam One", MediaDeviceKind::Camera)]
        } else {
            vec![]
        },
        screens: vec![],
    }
}

fn open(os: Os, options: FfmpegOptions) -> Harness<'static, App> {
    // The steps of open, in order
    // Continues open
    let mut state = OptionsState::new(options, os);
    state.set_catalog(catalog(os));
    state.set_encoders(
        ["libx264", "h264_nvenc"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
    );
    let mut h = Harness::builder()
        .with_size(egui::vec2(940.0, 720.0))
        .build_ui_state(
            |ui, app: &mut App| {
                let mut i18n = I18n::new();
                i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
                i18n.add_resource("en", "recording", RECORDING_EN).unwrap();
                let theme = Theme::new(Mode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                app.events.extend(render_options(ui, &look, &mut app.state));
            },
            App {
                state,
                events: Vec::new(),
            },
        );
    h.run();
    h
}

fn click<S>(h: &mut Harness<'_, S>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run();
}

fn has<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn text<S>(h: &Harness<'_, S>, id: &str) -> String {
    let node = h.get_by(|n| n.author_id() == Some(id));
    let node = node.accesskit_node();
    node.label().or_else(|| node.value()).unwrap_or_default()
}

fn field<S>(h: &Harness<'_, S>, id: &str) -> String {
    let node = h.get_by(|n| n.author_id() == Some(id));
    let node = node.accesskit_node();
    node.value().or_else(|| node.label()).unwrap_or_default()
}

fn disabled<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

/// Opens a select and picks its n-th option.
fn pick<S>(h: &mut Harness<'_, S>, id: &str, n: usize) {
    click(h, id);
    click(h, &format!("{id}-opt-{n}"));
}

fn sets(h: &Harness<'_, App>) -> Vec<String> {
    h.state()
        .events
        .iter()
        .filter_map(|e| match e {
            OptionsEvent::Set { name, value } => Some(format!("{name}={value}")),
            OptionsEvent::Replace(_) | OptionsEvent::Refresh | OptionsEvent::Browse => None,
        })
        .collect()
}

/// Covers: [F-REC-13]
#[test]
fn shows_the_four_tabs_and_the_sources_tab_with_the_device_status_and_the_platforms_grabbers() {
    let h = open(Os::Windows, FfmpegOptions::default());
    // Visit each `id in ["sources", "video", "audio", "advanced"]`
    for id in ["sources", "video", "audio", "advanced"] {
        assert!(has(&h, &format!("fo-tab-{id}")), "{id}");
    }
    assert!(text(&h, "fo-device-status").contains("2 capture devices found."));
    assert_eq!(
        h.state().state.video_source_values(),
        ["", "gdigrab", "ddagrab", "Cam One"]
    );
    assert!(disabled(&h, "fo-path"));
}

/// Covers: [F-REC-14]
#[test]
fn changing_sources_and_the_custom_path_writes_settings_refresh_lists_again_and_browse_picks_a_program() {
    let mut h = open(Os::Windows, FfmpegOptions::default());
    // The audio source list is None + Mic One
    pick(&mut h, "fo-audio-source", 1);
    assert!(
        sets(&h).contains(&"audioSource=\"Mic One\"".to_owned()),
        "{:?}",
        sets(&h)
    );
    click(&mut h, "fo-custom-path");
    assert!(!disabled(&h, "fo-path"));
    click(&mut h, "fo-browse");
    assert!(h.state().events.contains(&OptionsEvent::Browse));
    // The host answers the picker with a path
    let picked = h.state_mut().state.picked_path("/opt/ffmpeg");
    h.state_mut().events.extend(picked);
    h.run();
    assert!(sets(&h).contains(&"cliPath=\"/opt/ffmpeg\"".to_owned()));
    click(&mut h, "fo-refresh");
    assert!(h.state().events.contains(&OptionsEvent::Refresh));
}

/// Covers: [F-REC-13]
#[test]
fn the_video_tab_offers_hardware_encoders_this_ffmpeg_has_and_shows_the_panel_and_hint_of_the_codec() {
    let mut h = open(Os::Windows, FfmpegOptions::default());
    click(&mut h, "fo-tab-video");
    let values = h.state().state.video_codec_values();
    assert!(values.contains(&"h264_nvenc".to_owned()));
    assert!(!values.contains(&"h264_amf".to_owned()));
    assert_eq!(
        text(&h, "fo-codec-hint"),
        "The best default for broad playback compatibility."
    );
    assert!(has(&h, "fo-x264-crf"));
    assert!(!has(&h, "fo-x264-warning"));
    // "slow" is the 7th preset
    let slow = h.state().state.x264_preset_index("slow");
    pick(&mut h, "fo-x264-preset", slow);
    assert!(text(&h, "fo-x264-warning").contains("Slow presets can cause dropped frames"));
    click(&mut h, "fo-x264-use-bitrate");
    assert!(has(&h, "fo-x264-bitrate"));
    assert!(!has(&h, "fo-x264-crf"));
    // Visit each `(codec, marker) in [("h264_nvenc", "fo-nvenc-tune"`
    for (codec, marker) in [("h264_nvenc", "fo-nvenc-tune"), ("gif", "fo-gif-stats")] {
        let at = h
            .state()
            .state
            .video_codec_values()
            .iter()
            .position(|v| v == codec)
            .unwrap();
        pick(&mut h, "fo-video-codec", at);
        assert!(has(&h, marker), "{codec}");
    }
    assert!(!has(&h, "fo-gif-bayer-scale"));
    let at = h
        .state()
        .state
        .video_codec_values()
        .iter()
        .position(|v| v == "libwebp")
        .unwrap();
    pick(&mut h, "fo-video-codec", at);
    assert!(text(&h, "fo-no-settings").contains("does not require additional settings"));
}

/// Covers: [F-REC-13]
#[test]
fn number_boxes_clamp_to_their_ranges_before_they_are_saved() {
    // The steps of number boxes clamp to their ranges before they are saved, in order
    let mut h = open(Os::Windows, FfmpegOptions::default());
    click(&mut h, "fo-tab-video");
    h.state_mut().state.type_number("x264_CRF", 99.0);
    h.run();
    assert!(sets(&h).contains(&"x264_CRF=51.0".to_owned()), "{:?}", sets(&h));
}

/// Covers: [F-REC-13]
#[test]
fn the_dither_choice_shows_the_bayer_scale_only_for_bayer() {
    // The steps of the dither choice shows the bayer scale only for bayer, in order
    let options = FfmpegOptions {
        video_codec: "gif".into(),
        gif_dither: "bayer".into(),
        ..FfmpegOptions::default()
    };
    let mut h = open(Os::Windows, options);
    click(&mut h, "fo-tab-video");
    assert!(has(&h, "fo-gif-bayer-scale"));
    let at = h.state().state.gif_dither_index("sierra2");
    pick(&mut h, "fo-gif-dither", at);
    assert!(!has(&h, "fo-gif-bayer-scale"));
}

/// Covers: [F-REC-15]
#[test]
fn the_audio_tab_warns_for_animated_image_formats() {
    // The steps of the audio tab warns for animated image formats, in order
    let options = FfmpegOptions {
        video_codec: "gif".into(),
        ..FfmpegOptions::default()
    };
    let mut h = open(Os::Windows, options);
    click(&mut h, "fo-tab-audio");
    assert!(text(&h, "fo-audio-warning").contains("Animated image formats do not include audio"));
    assert!(disabled(&h, "fo-aac-bitrate"));
}

/// Covers: [F-REC-15]
#[test]
fn each_audio_encoder_has_its_own_control() {
    let mut h = open(Os::Windows, FfmpegOptions::default());
    click(&mut h, "fo-tab-audio");
    assert!(!has(&h, "fo-audio-warning"));
    assert_eq!(field(&h, "fo-aac-bitrate"), "128");
    // The audio codecs are AAC, Opus, Vorbis, MP3
    for (n, marker) in [
        (1, "fo-opus-bitrate"),
        (2, "fo-vorbis-quality"),
        (3, "fo-mp3-quality"),
    ] {
        pick(&mut h, "fo-audio-codec", n);
        assert!(has(&h, marker), "{marker}");
    }
}

/// Covers: [F-REC-13]
#[test]
fn the_advanced_tab_previews_the_command_and_lets_custom_commands_take_over() {
    // The steps of the advanced tab previews the command and lets custom commands take over, in order
    let mut h = open(Os::Windows, FfmpegOptions::default());
    click(&mut h, "fo-tab-advanced");
    assert!(field(&h, "fo-command").starts_with("ffmpeg "));
    assert!(field(&h, "fo-command").contains("libx264"));
    assert!(disabled(&h, "fo-command"));
    click(&mut h, "fo-use-custom");
    assert!(
        sets(&h).iter().any(|c| c.starts_with("customCommands=\"ffmpeg ")),
        "{:?}",
        sets(&h)
    );
    assert!(!disabled(&h, "fo-command"));
    h.state_mut().state.type_text("customCommands", "-i x $output$");
    h.run();
    assert!(sets(&h).contains(&"customCommands=\"-i x $output$\"".to_owned()));
    assert!(text(&h, "fo-placeholders").contains("$fps$"));
}

/// Covers: [F-REC-13]
#[test]
fn reset_asks_first_keeps_the_path_and_sources_and_restores_the_encoding_options() {
    let options = FfmpegOptions {
        x264_crf: 10.0,
        audio_source: "Mic One".into(),
        ..FfmpegOptions::default()
    };
    let mut h = open(Os::Windows, options);
    click(&mut h, "fo-reset");
    assert!(text(&h, "fo-reset-confirm").contains("Reset all options?"));
    click(&mut h, "fo-reset-cancel");
    assert!(!has(&h, "fo-reset-confirm"));
    click(&mut h, "fo-reset");
    click(&mut h, "fo-reset-confirm-button");
    let written = h
        .state()
        .events
        .iter()
        // One arm per case of `.find_map(|e| match e`
        .find_map(|e| match e {
            OptionsEvent::Replace(v) => Some(v.clone()),
            OptionsEvent::Set { .. } | OptionsEvent::Refresh | OptionsEvent::Browse => None,
        })
        .expect("a replace event");
    assert_eq!(
        [
            &written["x264_CRF"],
            &written["audioSource"],
            &written["videoSource"]
        ],
        [&json!(28.0), &json!("Mic One"), &json!("gdigrab")]
    );
}

/// Covers: [F-REC-13]
#[test]
fn macos_lists_its_own_screen_grabber() {
    let options = FfmpegOptions {
        video_source: "avfoundation".into(),
        ..FfmpegOptions::default()
    };
    let h = open(Os::Macos, options);
    assert!(
        h.state()
            .state
            .video_source_values()
            .contains(&"avfoundation".to_owned())
    );
}

/// Covers: [UI-S-07-07] the window at the old size: a head with its tile, two cards, the sources as label-and-select rows that
/// fill the card, and Reset options in the band at the bottom (`$TS ffmpeg-options-window.tsx`, the s-rec-03 picture)
#[test]
fn the_sources_tab_is_laid_out_as_the_old_window() {
    let options = FfmpegOptions {
        override_cli_path: true,
        cli_path: "/opt/ffmpeg".to_owned(),
        ..FfmpegOptions::default()
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(940.0, 688.0))
        .build_ui_state(
            |ui, app: &mut App| {
                let mut i18n = I18n::new();
                i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
                i18n.add_resource("en", "recording", RECORDING_EN).unwrap();
                let theme = Theme::new(Mode::Dark, Accent::default_accent());
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                theme.apply(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                // The real window has no margin of its own around the page
                let whole = egui::UiBuilder::new().max_rect(ui.ctx().content_rect());
                app.events
                    .extend(render_options(&mut ui.new_child(whole), &look, &mut app.state));
            },
            App {
                state: OptionsState::new(options, Os::Macos),
                events: Vec::new(),
            },
        );
    h.run_steps(4);
    let rect = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    let near = |got: f32, want: f32, what: &str| {
        assert!((got - want).abs() <= 3.0, "{what}: {got} instead of {want}")
    };
    // The two cards of the sources tab, each with its own heading
    near(rect("fo-card-executable").center().y, 152.0, "executable heading");
    near(rect("fo-card-sources").center().y, 299.0, "sources heading");
    // The path box and Browse share one row that ends at the card's inner edge
    // The box itself is painted around the edit: find the rectangle that starts at the card's inner edge
    let mut queue: Vec<egui::Shape> = h.output().shapes.iter().map(|c| c.shape.clone()).collect();
    let mut boxes = Vec::new();
    // Groups are opened until only single shapes are left
    while let Some(shape) = queue.pop() {
        // A painted rectangle is kept
        if let egui::Shape::Rect(r) = &shape {
            boxes.push(r.rect);
        }
        // A group of shapes is opened
        if let egui::Shape::Vec(group) = shape {
            queue.extend(group);
        }
    }
    assert!(
        boxes.iter().any(|b| (b.left() - 37.0).abs() <= 2.0
            && (b.right() - 808.0).abs() <= 2.0
            && (b.top() - 205.0).abs() <= 3.0),
        "no path box from 37 to 808 at 205: {boxes:?}"
    );
    near(rect("fo-browse").right(), 903.0, "browse right");
    // The sources are rows: a label column, then a select as wide as what is left
    near(rect("fo-video-source").left(), 283.0, "video source left");
    near(rect("fo-video-source").right(), 903.0, "video source right");
    near(rect("fo-video-source").top(), 363.0, "video source top");
    near(rect("fo-audio-source").top(), 409.0, "audio source top");
    // The line under the sources is small text, so the second card ends right under it
    near(rect("fo-device-status").center().y, 462.0, "device status");
    // The footer band holds Reset options at its left
    near(rect("fo-reset").left(), 16.0, "reset left");
    near(rect("fo-reset").top(), 642.0, "reset top");
    // The question takes the band: the text at the left, Cancel then Reset at the right (`.footer` with a spacer)
    click(&mut h, "fo-reset");
    let right = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect().right();
    assert!(
        (right("fo-reset-confirm-button") - 924.0).abs() <= 3.0,
        "{}",
        right("fo-reset-confirm-button")
    );
    assert!(right("fo-reset-cancel") < right("fo-reset-confirm-button"));
}
