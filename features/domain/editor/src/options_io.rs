//! The saved editor options as settings JSON: the keys of `DefaultTaskSettings.ToolsSettings.ImageEditorOptions`.
//!
//! Original: `ImageEditorOptions` of the settings model. The editor core owns the values; the host copies them to the settings
//! file after the user changed one and seeds the core from the file when the window opens. Only the plain values (text,
//! numbers, switches) travel; lists, enums and the toolbar have their own owners.

use serde_json::{Value, json};
use sx_editor_core::ImageEditorOptions;

/// One saved option: its settings key, how to read it from the options and how to write it back.
struct Entry {
    key: &'static str,
    get: fn(&ImageEditorOptions) -> Value,
    set: fn(&mut ImageEditorOptions, &Value),
}

/// Builds the entry of a text option.
macro_rules! text {
    ($key:literal, $field:ident) => {
        Entry {
            key: $key,
            get: |o| json!(o.$field),
            // A value of the wrong type leaves the default in place
            set: |o, v| {
                if let Some(t) = v.as_str() {
                    o.$field = t.to_owned();
                }
            },
        }
    };
}

/// Builds the entry of a numeric option.
macro_rules! number {
    ($key:literal, $field:ident) => {
        Entry {
            key: $key,
            get: |o| json!(o.$field),
            // A value of the wrong type leaves the default in place
            set: |o, v| {
                if let Some(n) = v.as_f64() {
                    o.$field = n;
                }
            },
        }
    };
}

/// Builds the entry of a switch option.
macro_rules! flag {
    ($key:literal, $field:ident) => {
        Entry {
            key: $key,
            get: |o| json!(o.$field),
            // A value of the wrong type leaves the default in place
            set: |o, v| {
                if let Some(b) = v.as_bool() {
                    o.$field = b;
                }
            },
        }
    };
}

/// Every plain option, in the order of the settings model.
fn entries() -> Vec<Entry> {
    vec![
        flag!("QuickCrop", quick_crop),
        text!("BorderColorHex", border_color_hex),
        text!("FillColorHex", fill_color_hex),
        number!("Thickness", thickness),
        number!("CornerRadius", corner_radius),
        flag!("Shadow", shadow),
        text!("ShadowColorHex", shadow_color_hex),
        number!("ShadowBlurRadius", shadow_blur_radius),
        number!("ShadowOpacity", shadow_opacity),
        number!("ShadowOffsetX", shadow_offset_x),
        number!("ShadowOffsetY", shadow_offset_y),
        text!("TextBorderColorHex", text_border_color_hex),
        text!("TextTextColorHex", text_text_color_hex),
        text!("TextFillColorHex", text_fill_color_hex),
        number!("TextThickness", text_thickness),
        number!("TextFontSize", text_font_size),
        text!("TextFontFamily", text_font_family),
        flag!("TextBold", text_bold),
        flag!("TextItalic", text_italic),
        flag!("TextUnderline", text_underline),
        text!("SpeechBalloonBorderColorHex", speech_balloon_border_color_hex),
        text!("SpeechBalloonFillColorHex", speech_balloon_fill_color_hex),
        text!("SpeechBalloonTextColorHex", speech_balloon_text_color_hex),
        number!("SpeechBalloonThickness", speech_balloon_thickness),
        number!("SpeechBalloonFontSize", speech_balloon_font_size),
        text!("SpeechBalloonFontFamily", speech_balloon_font_family),
        flag!("SpeechBalloonTextBold", speech_balloon_text_bold),
        flag!("SpeechBalloonTextItalic", speech_balloon_text_italic),
        flag!("SpeechBalloonTextUnderline", speech_balloon_text_underline),
        flag!("SpeechBalloonTail", speech_balloon_tail),
        text!("StepBorderColorHex", step_border_color_hex),
        text!("StepFillColorHex", step_fill_color_hex),
        text!("StepTextColorHex", step_text_color_hex),
        number!("StepThickness", step_thickness),
        number!("StepFontSize", step_font_size),
        flag!("StepTextBold", step_text_bold),
        flag!("StepTail", step_tail),
        text!("HighlightFillColorHex", highlight_fill_color_hex),
        number!("BlurStrength", blur_strength),
        number!("PixelateStrength", pixelate_strength),
        number!("MagnifierStrength", magnifier_strength),
        flag!("MagnifierEllipse", magnifier_ellipse),
        number!("SpotlightStrength", spotlight_strength),
        number!("SpotlightBlur", spotlight_blur),
        flag!("SpotlightEllipse", spotlight_ellipse),
        number!("BackgroundMargin", background_margin),
        number!("BackgroundPadding", background_padding),
        flag!("BackgroundSmartPadding", background_smart_padding),
        number!("BackgroundRoundedCorner", background_rounded_corner),
        number!("BackgroundShadowRadius", background_shadow_radius),
        text!("BackgroundType", background_type),
        text!("BackgroundGradientColor1Hex", background_gradient_color1_hex),
        text!("BackgroundGradientColor2Hex", background_gradient_color2_hex),
        text!("BackgroundColorHex", background_color_hex),
        text!("BackgroundImagePath", background_image_path),
    ]
}

/// The settings key and new value of each option that differs between `before` and `after`.
#[must_use]
pub fn changes(before: &ImageEditorOptions, after: &ImageEditorOptions) -> Vec<(&'static str, Value)> {
    entries()
        .into_iter()
        .filter_map(|e| {
            let new = (e.get)(after);
            // Only a value that moved is written
            (new != (e.get)(before)).then_some((e.key, new))
        })
        .collect()
}

/// The options with every key found in the settings object `saved` copied over `base`.
#[must_use]
pub fn from_settings(base: &ImageEditorOptions, saved: &Value) -> ImageEditorOptions {
    let mut options = base.clone();
    // A key the file does not have keeps the base value
    for e in entries() {
        // Only a key the file holds is copied
        if let Some(v) = saved.get(e.key) {
            (e.set)(&mut options, v);
        }
    }
    options
}

/// The host's side of the saved options: seeds the window once and turns each announced change into settings writes.
#[derive(Default)]
pub struct OptionsSync {
    /// The options as last seeded or saved; `None` until the settings were read.
    saved: Option<ImageEditorOptions>,
}

impl OptionsSync {
    /// One frame: `object` is the `ImageEditorOptions` of the loaded settings. Returns the (key, value) writes to make.
    pub fn frame(&mut self, hub: &crate::EditorHub, object: &Value) -> Vec<(&'static str, Value)> {
        // The first frame with settings seeds the window from the file
        let Some(saved) = self.saved.as_ref() else {
            let seed = from_settings(&ImageEditorOptions::default(), object);
            hub.seed_options(seed.clone());
            self.saved = Some(seed);
            // The first frame only seeds; nothing is written back yet
            return Vec::new();
        };
        // Nothing announced: nothing to write
        let Some(new) = hub.take_options() else {
            return Vec::new();
        };
        let writes = changes(saved, &new);
        self.saved = Some(new);
        writes
    }
}
