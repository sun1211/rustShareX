//! Captions from the output of the speech engine: its words with their times, cut into sentences and phrases.
//!
//! Original: none (deviation X19, plan v8 U-37). The rules and limits are cited from `$RL` `electron/ipc/captions/{parser,segment}.ts`.

use crate::captions::{CaptionCue, CaptionWord, text_of};
use serde::Deserialize;

/// A gap between two words that begins a new caption.
const PAUSE_MS: i64 = 700;
/// The part of a silence that is kept at each end of it, so that no word is cut off.
const EDGE_MS: i64 = 100;
/// The longest caption without an end of a sentence or a pause.
const LONGEST_MS: i64 = 12_000;
/// Captions shorter than this are joined when they follow each other quickly.
const QUICK_MS: i64 = 800;
/// The widest gap between quick captions.
const QUICK_GAP_MS: i64 = 400;
/// The longest time and text of joined quick captions.
const JOINED: (i64, usize) = (2500, 80);
/// Time a caption is there before and after its words.
const PAD_MS: i64 = 80;
/// Words with a point that end no sentence.
const TITLES: [&str; 10] = ["mr", "mrs", "ms", "dr", "prof", "sr", "jr", "st", "vs", "etc"];

/// The output of `whisper-cli -ojf`.
#[derive(Deserialize)]
struct Output {
    transcription: Vec<Segment>,
}

/// One stretch of speech.
#[derive(Deserialize)]
struct Segment {
    offsets: Offsets,
    #[serde(default)]
    text: String,
    #[serde(default)]
    tokens: Vec<Token>,
}

/// One piece of a word.
#[derive(Deserialize)]
struct Token {
    #[serde(default)]
    text: String,
    offsets: Offsets,
}

/// Start and end in milliseconds.
#[derive(Deserialize)]
struct Offsets {
    from: i64,
    to: i64,
}

/// Whether the letter belongs to a script that puts no spaces between words: Thai, Lao, Myanmar, Khmer, Japanese and Chinese.
fn is_unspaced(letter: char) -> bool {
    matches!(letter,
        '\u{0e00}'..='\u{0eff}' | '\u{1000}'..='\u{109f}' | '\u{1780}'..='\u{17ff}' | '\u{3040}'..='\u{30ff}'
        | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{20000}'..='\u{2ffff}')
}

/// Whether the text has neither letters nor digits.
fn is_punctuation(text: &str) -> bool {
    !text.chars().any(char::is_alphanumeric)
}

/// The words of a stretch that ends at `until`. Empty when their times are not known.
fn read_words(tokens: &[Token], until: i64) -> Vec<CaptionWord> {
    // `[_BEG_]` and the like are marks of the engine
    let spoken = || tokens.iter().filter(|token| !token.text.starts_with("[_"));
    let unspaced = spoken().any(|token| token.text.contains(is_unspaced));
    let mut words: Vec<CaptionWord> = Vec::new();
    let mut space = false;
    // Pieces join until a space comes
    for token in spoken() {
        let text = token.text.trim();
        space |= token.text.starts_with(char::is_whitespace);
        // Only a space
        if text.is_empty() {
            continue;
        }
        let (start_ms, end_ms) = (token.offsets.from, token.offsets.to);
        let last = words.last_mut().filter(|_| !space);
        // A point or comma needs no time of its own
        if let Some(last) = last.filter(|_| is_punctuation(text)) {
            last.text.push_str(text);
            continue;
        }
        // Half a letter: the pieces cannot be trusted
        if text.contains(char::REPLACEMENT_CHARACTER) {
            return Vec::new();
        }
        // Without spaces every piece counts as a word
        match words.last_mut().filter(|_| !space && !unspaced) {
            Some(last) => {
                last.text.push_str(text);
                last.end_ms = last.end_ms.max(end_ms);
            }
            None => words.push(CaptionWord {
                text: text.to_owned(),
                start_ms,
                end_ms,
                leading_space: space && !words.is_empty(),
            }),
        }
        space = token.text.ends_with(char::is_whitespace);
    }
    give_lengths(words, until)
}

/// A word without a length lasts until the next one, the last one until the end of the stretch. Several at the same time are a guess
/// of the engine: then none of the times is right, and the answer is empty.
fn give_lengths(mut words: Vec<CaptionWord>, until: i64) -> Vec<CaptionWord> {
    let nexts = words.iter().skip(1).map(|word| word.start_ms).chain([until]);
    let nexts: Vec<i64> = nexts.collect();
    // Each word with the start of the next one
    for (word, next) in words.iter_mut().zip(nexts) {
        // Most have a length
        if word.end_ms <= word.start_ms {
            word.end_ms = next;
        }
    }
    // One that got none spoils the others
    if words.iter().any(|word| word.end_ms <= word.start_ms) {
        return Vec::new();
    }
    words
}

/// Reads the output of the engine; `None` when it is none. A caption without words got no reliable times for them.
pub fn parse_speech(output: &str) -> Option<Vec<CaptionCue>> {
    let output: Output = serde_json::from_str(output).ok()?;
    let cues = output.transcription.into_iter().map(|segment| {
        let words = read_words(&segment.tokens, segment.offsets.to);
        CaptionCue {
            id: String::new(),
            start_ms: segment.offsets.from,
            end_ms: segment.offsets.to,
            // The words are the text without the marks
            text: if words.is_empty() {
                segment.text.trim().to_owned()
            } else {
                text_of(&words)
            },
            words,
        }
    });
    // An empty stretch says nothing
    Some(
        cues.filter(|cue| cue.end_ms > cue.start_ms && !cue.text.is_empty())
            .collect(),
    )
}

/// Whether the word ends a sentence. Closing quotation marks and brackets do not hide the end; `Dr.` and `e.g.` are none.
fn ends_sentence(word: &str) -> bool {
    let word = word.trim_end_matches(['"', '\'', '>', ')', ']', '}', '»', '”', '’', '」', '』', '）']);
    // Only a point can be part of an abbreviation
    let Some(stem) = word.strip_suffix('.') else {
        return word.ends_with(['?', '!', '…', '。', '！', '？']);
    };
    let stem = stem.to_lowercase();
    // Single letters with points between them: `J.`, `U.S.`
    let letters = stem.split('.').all(|part| {
        let mut letters = part.chars();
        letters.next().is_some_and(char::is_alphabetic) && letters.next().is_none()
    });
    !letters && !TITLES.contains(&stem.as_str())
}

/// A word and whether its time comes from the engine.
type Heard = (CaptionWord, bool);

/// The words of a caption; without times they share its time by their length.
fn hear(cue: CaptionCue) -> Vec<Heard> {
    // The engine timed them
    if !cue.words.is_empty() {
        return cue.words.into_iter().map(|word| (word, true)).collect();
    }
    let length = |word: &str| i64::try_from(word.chars().count()).unwrap_or(0) + 1;
    let total = cue.text.split_whitespace().map(length).sum::<i64>().max(1);
    let mut done = 0;
    let words = cue.text.split_whitespace().map(|word| {
        let start = done;
        done += length(word);
        let at = |part: i64| cue.start_ms + (cue.end_ms - cue.start_ms) * part / total;
        let word = CaptionWord {
            text: word.to_owned(),
            start_ms: at(start),
            end_ms: at(done),
            leading_space: true,
        };
        (word, false)
    });
    words.collect()
}

/// A caption of these words.
fn phrase(words: &[Heard]) -> Option<CaptionCue> {
    let ((first, timed), (last, _)) = (words.first()?, words.last()?);
    let (start_ms, end_ms) = (first.start_ms, last.end_ms);
    let mut words: Vec<CaptionWord> = words.iter().map(|(word, _)| word.clone()).collect();
    // A caption begins without a space
    if let Some(first) = words.first_mut() {
        first.leading_space = false;
    }
    Some(CaptionCue {
        id: String::new(),
        start_ms,
        end_ms,
        text: text_of(&words),
        // Guessed times are not kept
        words: if *timed { words } else { Vec::new() },
    })
}

/// Whether two quick captions become one.
fn is_quick(left: &CaptionCue, right: &CaptionCue) -> bool {
    let quick = |cue: &CaptionCue| cue.end_ms - cue.start_ms < QUICK_MS;
    quick(left)
        && quick(right)
        && left.words.is_empty() == right.words.is_empty()
        && right.start_ms - left.end_ms <= QUICK_GAP_MS
        && right.end_ms - left.start_ms <= JOINED.0
        && left.text.chars().count() + right.text.chars().count() < JOINED.1
}

/// Gives every caption some time before and after its words, at most half of a gap, and a name.
fn finish(mut cues: Vec<CaptionCue>) -> Vec<CaptionCue> {
    let spans: Vec<(i64, i64)> = cues.iter().map(|cue| (cue.start_ms, cue.end_ms)).collect();
    // The neighbours decide how much room there is
    for (index, cue) in cues.iter_mut().enumerate() {
        let before = index.checked_sub(1).and_then(|index| spans.get(index));
        let room = before.map_or(cue.start_ms, |(_, end)| (cue.start_ms - end) / 2);
        cue.start_ms -= room.clamp(0, PAD_MS);
        let room = spans
            .get(index + 1)
            .map_or(PAD_MS, |(start, _)| (start - cue.end_ms) / 2);
        cue.end_ms += room.clamp(0, PAD_MS);
        cue.id = format!("caption-{}", index + 1);
    }
    cues
}

/// The parts of a sound of `total_ms` that are not silent. In a long silence the engine loses its place and gives times that are
/// seconds off, or makes words up; so it hears these parts only.
pub fn spoken_spans(silences: &[(i64, i64)], total_ms: i64) -> Vec<(i64, i64)> {
    let mut spans = Vec::new();
    let mut from = 0;
    // The sound between two silences
    for (start, end) in silences {
        // At the ends of the sound there is no word to protect
        let cut = if *start <= 0 { 0 } else { start + EDGE_MS };
        let next = if *end >= total_ms { total_ms } else { end - EDGE_MS };
        // Nothing is left to cut
        if next <= cut {
            continue;
        }
        // Not before the first word
        if cut > from {
            spans.push((from, cut));
        }
        from = next;
    }
    // What comes after the last one
    if total_ms > from {
        spans.push((from, total_ms));
    }
    spans
}

/// The time in the recording of a start and an end in the spoken parts. What lies over a cut goes where most of it is.
fn restore(start: i64, end: i64, spans: &[(i64, i64)]) -> Option<(i64, i64)> {
    let mut heard = 0;
    let mut best: Option<(i64, i64)> = None;
    // The parts as the engine heard them, one right behind the other
    for (from, to) in spans {
        let shift = from - heard;
        let part = ((start + shift).max(*from), (end + shift).min(*to));
        heard += to - from;
        // Longer than what was found before
        if part.1 - part.0 > best.map_or(0, |(from, to)| to - from) {
            best = Some(part);
        }
    }
    best
}

/// Gives cues of the spoken parts ([`spoken_spans`]) their times in the recording.
pub fn restore_times(cues: &mut Vec<CaptionCue>, spans: &[(i64, i64)]) {
    // The words first, their caption follows them
    for cue in cues.iter_mut() {
        let own = restore(cue.start_ms, cue.end_ms, spans);
        cue.words.retain_mut(|word| {
            let place = restore(word.start_ms, word.end_ms, spans);
            // A word outside the sound is none
            (word.start_ms, word.end_ms) = place.unwrap_or_default();
            place.is_some()
        });
        let first = cue.words.iter().map(|word| word.start_ms).min();
        let last = cue.words.iter().map(|word| word.end_ms).max();
        (cue.start_ms, cue.end_ms) = first.zip(last).or(own).unwrap_or_default();
    }
    cues.retain(|cue| cue.end_ms > cue.start_ms);
}

/// One caption per sentence or phrase, in order.
pub fn split_phrases(cues: Vec<CaptionCue>) -> Vec<CaptionCue> {
    let mut words: Vec<Heard> = Vec::new();
    // All speech in one row
    for cue in cues {
        let mut heard = hear(cue);
        // The end of a stretch was a space
        if let Some((first, _)) = heard.first_mut() {
            first.leading_space = true;
        }
        words.extend(heard);
    }
    words.sort_by_key(|(word, _)| (word.start_ms, word.end_ms));
    let mut begin = words.first().map_or(0, |(word, _)| word.start_ms);
    let phrases = words.chunk_by(|(word, timed), (next, next_timed)| {
        let together = timed == next_timed
            && !ends_sentence(&word.text)
            && next.start_ms - word.end_ms < PAUSE_MS
            && next.end_ms - begin <= LONGEST_MS;
        // The next caption begins with the next word
        if !together {
            begin = next.start_ms;
        }
        together
    });
    let mut made: Vec<CaptionCue> = Vec::new();
    // Quick ones join the one before
    for cue in phrases.filter_map(phrase) {
        // Nothing before the first one
        match made.last_mut().filter(|last| is_quick(last, &cue)) {
            Some(last) => {
                let from = last.words.len();
                last.words.extend(cue.words);
                // It gets the space that the end of the caption was
                if let Some(word) = last.words.get_mut(from) {
                    word.leading_space = true;
                }
                last.text = format!("{} {}", last.text, cue.text);
                last.end_ms = cue.end_ms;
            }
            None => made.push(cue),
        }
    }
    finish(made)
}
