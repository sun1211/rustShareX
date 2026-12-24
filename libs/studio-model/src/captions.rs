//! Caption cues and how captions look (`Recordly-analysis.md` §5.3, defaults and limits cited from `$RL` `types.ts` and
//! `projectCaptionNormalization.ts`).

use crate::read::{Span, items, overlay, round_ms, sound_span};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One spoken word.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CaptionWord {
    /// The word.
    pub text: String,
    /// Start in the recording.
    #[serde(deserialize_with = "round_ms")]
    pub start_ms: i64,
    /// End in the recording.
    #[serde(deserialize_with = "round_ms")]
    pub end_ms: i64,
    /// A space goes before it.
    pub leading_space: bool,
}

/// One caption.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptionCue {
    /// Unique name.
    pub id: String,
    /// Start in the recording.
    #[serde(deserialize_with = "round_ms")]
    pub start_ms: i64,
    /// End in the recording.
    #[serde(deserialize_with = "round_ms")]
    pub end_ms: i64,
    /// The text.
    pub text: String,
    /// The words with their times; empty when unknown.
    pub words: Vec<CaptionWord>,
}

impl Span for CaptionCue {
    fn span_mut(&mut self) -> (&mut i64, &mut i64) {
        (&mut self.start_ms, &mut self.end_ms)
    }
}

impl CaptionCue {
    /// Reads the cues from the editor object.
    pub(crate) fn read_all(editor: &Value) -> Vec<Self> {
        let mut cues: Vec<Self> = items(editor, "autoCaptions");
        // Texts lose their outer spaces, words stay inside their cue
        for cue in &mut cues {
            cue.text = cue.text.trim().into();
            let (first, last) = (cue.start_ms, cue.end_ms);
            // Each word gets a sound time inside the cue
            for word in &mut cue.words {
                word.text = word.text.trim().into();
                let (start, end) = sound_span(word.start_ms, Some(word.end_ms));
                word.start_ms = start.clamp(first, last - 1);
                word.end_ms = end.clamp(word.start_ms + 1, last);
            }
            cue.words.retain(|word| !word.text.is_empty());
        }
        cues.retain(|cue| !cue.text.is_empty());
        cues
    }
}

/// The looks of the style list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaptionStyle {
    /// White on a dark rounded box, the spoken word marked.
    Classic,
    /// Large and outlined.
    Tiktok,
    /// Words light up as they are spoken.
    Karaoke,
    /// Text only.
    Minimal,
    /// Glowing text.
    Neon,
    /// Dark on paper.
    Paper,
    /// Words appear as they are spoken.
    Reveal,
    /// Dark serif on white.
    Serif,
}

/// How a caption appears.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaptionAnimation {
    /// At once.
    None,
    /// Fades in.
    Fade,
    /// Moves up.
    Rise,
    /// Grows.
    Pop,
}

/// How captions look.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptionSettings {
    /// The look.
    pub style: CaptionStyle,
    /// Show them.
    pub enabled: bool,
    /// Offer a new caption where the pointer is on the timeline.
    pub timeline_quick_add: bool,
    /// Language of the speech or `auto`.
    pub language: String,
    /// Text size, 16 to 72.
    pub font_size: f64,
    /// Space below, in percent.
    pub bottom_offset: f64,
    /// Middle of the caption, in percent.
    pub horizontal_position: f64,
    /// Widest line, 40 to 95 percent.
    pub max_width: f64,
    /// Most lines, 1 to 4.
    pub max_rows: u32,
    /// How it appears.
    pub animation_style: CaptionAnimation,
    /// Corner radius of the box, 0 to 40.
    pub box_radius: f64,
    /// Colour of the spoken text.
    pub text_color: String,
    /// Colour of the text not spoken yet.
    pub inactive_text_color: String,
    /// Opacity of the box, 0 to 1.
    pub background_opacity: f64,
}

impl Default for CaptionSettings {
    fn default() -> Self {
        Self {
            style: CaptionStyle::Reveal,
            enabled: false,
            timeline_quick_add: true,
            language: "auto".into(),
            font_size: 30.0,
            bottom_offset: 3.0,
            horizontal_position: 50.0,
            max_width: 62.0,
            max_rows: 1,
            animation_style: CaptionAnimation::None,
            box_radius: 8.0,
            text_color: "#FFFFFF".into(),
            inactive_text_color: "#FFFFFF".into(),
            background_opacity: 1.0,
        }
    }
}

impl CaptionSettings {
    /// Reads the group from the editor object.
    pub(crate) fn read(editor: &Value) -> Self {
        let raw: Self = overlay(editor.get("autoCaptionSettings").unwrap_or(&Value::Null));
        Self {
            font_size: raw.font_size.clamp(16.0, 72.0),
            bottom_offset: raw.bottom_offset.clamp(0.0, 100.0),
            horizontal_position: raw.horizontal_position.clamp(0.0, 100.0),
            max_width: raw.max_width.clamp(40.0, 95.0),
            max_rows: raw.max_rows.clamp(1, 4),
            box_radius: raw.box_radius.clamp(0.0, 40.0),
            background_opacity: raw.background_opacity.clamp(0.0, 1.0),
            ..raw
        }
    }
}
