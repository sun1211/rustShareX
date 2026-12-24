//! Caption cues and how captions look (`Recordly-analysis.md` §5.3, defaults and limits cited from `$RL` `types.ts` and
//! `projectCaptionNormalization.ts`).

use crate::mapping::sorted;
use crate::placing::{new_id, remove_block};
use crate::project::Editor;
use crate::read::{items, overlay, round_ms, sound_span, span};
use crate::regions::Clip;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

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

span!(CaptionCue);

/// Joins the words of a cue.
pub(crate) fn text_of(words: &[CaptionWord]) -> String {
    let mut text = String::new();
    // The first word needs no space before it
    for word in words {
        // Some scripts write words without spaces
        if word.leading_space && !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
    text
}

/// The words of `text` spread evenly over a time.
fn even_words(text: &str, start_ms: i64, end_ms: i64) -> Vec<CaptionWord> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let count = i64::try_from(words.len()).unwrap_or(1).max(1);
    let edge = |index: i64| start_ms + (end_ms - start_ms) * index / count;
    words
        .into_iter()
        .zip(0..)
        .map(|(word, index)| CaptionWord {
            text: word.into(),
            start_ms: edge(index),
            end_ms: edge(index + 1),
            leading_space: index > 0,
        })
        .collect()
}

impl CaptionCue {
    /// Its words; without times of their own they are spread over the cue.
    pub fn timed_words(&self) -> Vec<CaptionWord> {
        // Nobody listened to the single words
        if self.words.is_empty() {
            return even_words(&self.text, self.start_ms, self.end_ms);
        }
        let mut words = self.words.clone();
        // A file may leave the spaces out although the text has them
        if self.text.split_whitespace().count() == words.len() {
            words.iter_mut().for_each(|word| word.leading_space = true);
        }
        words
    }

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

/// A caption where the timeline shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownCue {
    /// The caption it is a piece of.
    pub cue: String,
    /// The clip that shows it.
    pub clip: String,
    /// Start on the timeline.
    pub start_ms: i64,
    /// End on the timeline.
    pub end_ms: i64,
    /// The whole text.
    pub text: String,
    /// All words with their timeline times; those of footage that is cut away lie outside the piece.
    pub words: Vec<CaptionWord>,
    /// The words have times of their own; otherwise they are spread evenly.
    pub timed: bool,
}

/// The captions through the clips: one in a cut is not there, one over a cut gives a piece per clip.
pub(crate) fn project_cues(cues: &[CaptionCue], clips: &[Clip]) -> Vec<ShownCue> {
    let mut shown = Vec::new();
    // In the order of the timeline
    for clip in sorted(clips) {
        let to_timeline = |source: i64| {
            let since = (source - clip.source_start()) as f64 / clip.safe_speed();
            clip.start_ms + since.round() as i64
        };
        // Every caption this clip has footage of
        for cue in cues {
            let start = cue.start_ms.max(clip.source_start());
            let end = cue.end_ms.min(clip.source_end());
            // It is spoken elsewhere
            if start >= end {
                continue;
            }
            let mut words = cue.timed_words();
            // The words follow the same way
            for word in &mut words {
                word.start_ms = to_timeline(word.start_ms);
                word.end_ms = to_timeline(word.end_ms);
            }
            shown.push(ShownCue {
                cue: cue.id.clone(),
                clip: clip.id.clone(),
                start_ms: to_timeline(start),
                end_ms: to_timeline(end),
                text: cue.text.clone(),
                words,
                timed: !cue.words.is_empty(),
            });
        }
    }
    shown
}

impl Editor {
    /// The captions as the timeline shows them. Without clips the timeline is the recording.
    pub fn shown_captions(&self) -> Vec<ShownCue> {
        // A project without cuts shows all of it
        let whole = [Clip {
            end_ms: i64::MAX,
            ..Clip::default()
        }];
        // The clips decide what is heard
        let clips: &[Clip] = if self.clips.is_empty() {
            &whole
        } else {
            &self.clips
        };
        project_cues(&self.captions, clips)
    }

    /// Changes the caption `id`; `false` when it is gone.
    fn with_caption(&mut self, id: &str, change: impl FnOnce(&mut CaptionCue)) -> bool {
        let cue = self.captions.iter_mut().find(|cue| cue.id == id);
        let found = cue.map(change).is_some();
        self.captions.sort_by_key(|cue| (cue.start_ms, cue.end_ms));
        found
    }

    /// Adds a caption at a time of the recording; answers its name.
    pub fn add_caption(&mut self, start_ms: i64, end_ms: i64, text: &str) -> String {
        let id = new_id("caption", self.captions.iter().map(|cue| cue.id.as_str()));
        self.captions.push(CaptionCue {
            id: id.clone(),
            start_ms: start_ms.max(0),
            end_ms: end_ms.max(start_ms.max(0) + 1),
            text: text.trim().into(),
            words: Vec::new(),
        });
        self.captions.sort_by_key(|cue| (cue.start_ms, cue.end_ms));
        id
    }

    /// Changes the text. As many words as before keep their times, otherwise they are spread evenly.
    pub fn set_caption_text(&mut self, id: &str, text: &str) -> bool {
        self.with_caption(id, |cue| {
            let old = cue.timed_words();
            cue.text = text.trim().into();
            cue.words = even_words(text, cue.start_ms, cue.end_ms);
            // The user corrected words
            if old.len() == cue.words.len() {
                // Only the texts are new
                for (word, before) in cue.words.iter_mut().zip(old) {
                    word.start_ms = before.start_ms;
                    word.end_ms = before.end_ms;
                }
            }
        })
    }

    /// Changes the time in the recording; the words are stretched with it.
    pub fn retime_caption(&mut self, id: &str, start_ms: i64, end_ms: i64) -> bool {
        self.with_caption(id, |cue| {
            let start = start_ms.max(0);
            // Each word has a millisecond at least
            let shortest = i64::try_from(cue.words.len()).unwrap_or(1).max(1);
            let end = end_ms.max(start + shortest);
            let factor = (end - start) as f64 / (cue.end_ms - cue.start_ms).max(1) as f64;
            let map = |ms: i64| start + ((ms - cue.start_ms) as f64 * factor).round() as i64;
            let mut free = start;
            let mut left = shortest;
            // One after the other, none before the end of the last one, with room for the rest
            for word in &mut cue.words {
                left -= 1;
                word.start_ms = map(word.start_ms).max(free).min(end - left - 1);
                word.end_ms = map(word.end_ms).max(word.start_ms + 1).min(end - left);
                free = word.end_ms;
            }
            (cue.start_ms, cue.end_ms) = (start, end);
        })
    }

    /// Cuts a caption at the gap between two words that is nearest to `at`, a time of the recording; answers the name of the second
    /// one. `None` for a single word.
    pub fn split_caption(&mut self, id: &str, at: i64) -> Option<String> {
        // The words of the cue with a time for each
        let index = self.captions.iter().position(|cue| cue.id == id)?;
        let mut left = self.captions.get(index)?.timed_words();
        let gaps = left.iter().zip(left.iter().skip(1)).zip(1..);
        // Twice the middle of the gap, so that it stays a whole number
        let (_, place) = gaps
            .map(|((before, after), place)| ((before.end_ms + after.start_ms - 2 * at).abs(), place))
            .min()?;
        let right = left.split_off(place);
        let new = new_id("caption", self.captions.iter().map(|cue| cue.id.as_str()));
        let cue = self.captions.get_mut(index)?;
        let end_ms = std::mem::replace(&mut cue.end_ms, left.last()?.end_ms);
        cue.text = text_of(&left);
        cue.words = left;
        let next = CaptionCue {
            id: new.clone(),
            start_ms: right.first()?.start_ms,
            end_ms,
            text: text_of(&right),
            words: right,
        };
        self.captions.insert(index + 1, next);
        Some(new)
    }

    /// Joins a caption with the next one, which goes away. `false` when there is none.
    pub fn merge_caption_with_next(&mut self, id: &str) -> bool {
        let index = self.captions.iter().position(|cue| cue.id == id);
        // The last one has no next one
        let Some(index) = index.filter(|index| index + 1 < self.captions.len()) else {
            return false;
        };
        let right = self.captions.remove(index + 1);
        // It is still there
        if let Some(cue) = self.captions.get_mut(index) {
            let mut words = cue.timed_words();
            let mut rest = right.timed_words();
            // It gets the space that the end of the line was
            if let Some(first) = rest.first_mut() {
                first.leading_space = true;
            }
            words.extend(rest);
            cue.text = text_of(&words);
            cue.words = words;
            cue.end_ms = cue.end_ms.max(right.end_ms);
        }
        true
    }

    /// Takes a caption away.
    pub fn delete_caption(&mut self, id: &str) -> bool {
        remove_block(&mut self.captions, id)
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

impl CaptionStyle {
    /// The settings a style begins with (`$RL` `captionPresets.ts`): colours, box and how a caption appears. All of them can be
    /// changed afterwards.
    pub fn settings(self) -> Map<String, Value> {
        // Spoken text, other text, opacity of the box, its radius, animation
        let (text, other, opacity, radius, animation) = match self {
            Self::Classic => ("#FFFFFF", "#E5E7EB", 0.7, 40, "fade"),
            Self::Tiktok => ("#FFFFFF", "#FFFFFF", 0.78, 12, "none"),
            Self::Karaoke => ("#FFFFFF", "#FFFFFF", 0.7, 12, "pop"),
            Self::Minimal => ("#FFFFFF", "#FFFFFF", 0.0, 0, "fade"),
            Self::Neon => ("#65FFFF", "#FFFFFF", 0.7, 12, "rise"),
            Self::Paper => ("#1F2937", "#4B5563", 0.94, 12, "fade"),
            Self::Reveal => ("#FFFFFF", "#FFFFFF", 1.0, 8, "none"),
            Self::Serif => ("#181818", "#181818", 1.0, 8, "none"),
        };
        Map::from_iter([
            ("style".to_owned(), json!(self)),
            ("textColor".to_owned(), json!(text)),
            ("inactiveTextColor".to_owned(), json!(other)),
            ("backgroundOpacity".to_owned(), json!(opacity)),
            ("boxRadius".to_owned(), json!(radius)),
            ("animationStyle".to_owned(), json!(animation)),
        ])
    }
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
    /// The font; without a name the usual one of the system.
    pub font_family: String,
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
            font_family: String::new(),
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
