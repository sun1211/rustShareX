//! Which words of the captions show at a time: the words are put into lines, the lines into pages, and one page shows at a time.
//! The rules and numbers are cited from `$RL` `captionLayout.ts`.
//!
//! Original: none (deviation X19, plan v8 U-38).

use sx_studio_model::{CaptionAnimation, ShownCue};

/// How long a caption takes to come and to go.
const ENTER_MS: f64 = 180.0;
/// The same for the one that grows.
const POP_MS: f64 = 90.0;
/// A shorter silence does not take the caption away.
const BRIDGED_MS: f64 = 500.0;
/// How long a word takes to appear.
const REVEAL_MS: f64 = 140.0;
/// The last line may be short: its free space counts less.
const LAST_LINE: f64 = 0.18;
/// A line that is less full than this is avoided, with this weight.
const LEAST_FULL: (f64, f64) = (0.72, 26_000.0);

/// One word in its line.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Word {
    /// As it is drawn.
    pub text: String,
    /// A space goes before it.
    pub space: bool,
    start: f64,
    end: f64,
    /// Which caption it is from.
    cue: usize,
}

/// Some lines that show at the same time.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Page {
    /// From top to bottom.
    pub lines: Vec<Vec<Word>>,
    start: f64,
    end: f64,
    /// The times of the words were heard, not guessed.
    timed: bool,
    /// Nothing follows at its end.
    leaves: bool,
}

/// Where a word is in its time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum WordState {
    /// Spoken before, or not yet.
    Quiet,
    /// Spoken now.
    Active,
}

/// How the whole page is drawn at a time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Motion {
    pub opacity: f64,
    /// Points on a text of any size.
    pub down: f64,
    pub scale: f64,
}

/// Puts words into lines that are not wider than `room`, so that the lines are filled evenly. `width` measures a text.
fn break_lines(words: &[Word], room: f64, width: &dyn Fn(&str) -> f64) -> Vec<Vec<Word>> {
    let count = words.len();
    let plain: Vec<f64> = words.iter().map(|word| width(&word.text)).collect();
    let space = width(" ");
    // The least cost of the words from `first` on, and where its first line ends; worked out from the back
    let mut best: Vec<(f64, usize)> = vec![(0.0, count); count + 1];
    // From the last word to the first, so that the rest is known
    for first in (0..count).rev() {
        let mut line = 0.0;
        let mut choice = (f64::INFINITY, first + 1);
        // One word more each time, until it does not fit
        for (last, (word, own)) in words.iter().zip(&plain).enumerate().skip(first) {
            line += own;
            // The first word of a line has no space before it
            if last > first && word.space {
                line += space;
            }
            // A single word that is too wide has a line of its own
            if line > room && last > first {
                break;
            }
            let free = (room - line).max(0.0);
            let lack = (LEAST_FULL.0 - line / room.max(1.0)).max(0.0) * LEAST_FULL.1;
            // The last line may stay short
            let cost = if last + 1 == count {
                free * free * LAST_LINE
            } else {
                free * free + lack
            };
            let total = cost + best.get(last + 1).map_or(0.0, |(rest, _)| *rest);
            // The first of two equal ones stays
            if total < choice.0 {
                choice = (total, last + 1);
            }
        }
        // `first` is inside the list
        if let Some(place) = best.get_mut(first) {
            *place = choice;
        }
    }
    let mut lines = Vec::new();
    let mut first = 0;
    // Follow the choices from the front
    while first < count {
        let end = best.get(first).map_or(count, |(_, end)| *end).max(first + 1);
        lines.push(words.get(first..end).unwrap_or_default().to_vec());
        first = end;
    }
    lines
}

/// The words of a caption that are spoken in this piece of it.
fn words_of(cue: &ShownCue, index: usize, upper: bool) -> Vec<Word> {
    cue.words
        .iter()
        .filter(|word| word.end_ms > cue.start_ms && word.start_ms < cue.end_ms)
        .map(|word| Word {
            // Some styles are written in capitals
            text: if upper {
                word.text.to_uppercase()
            } else {
                word.text.clone()
            },
            space: word.leading_space,
            start: word.start_ms as f64,
            end: word.end_ms as f64,
            cue: index,
        })
        .collect()
}

/// Puts the lines of one caption onto pages of `rows` lines at most, as equal as possible.
fn pages_of(cue: &ShownCue, mut lines: Vec<Vec<Word>>, rows: usize) -> Vec<Page> {
    let count = lines.len().div_ceil(rows);
    let mut pages = Vec::new();
    // What is left is shared by the pages that are left
    for left in (1..=count).rev() {
        let size = lines.len().div_ceil(left).clamp(1, rows).min(lines.len());
        let rest = lines.split_off(size);
        let shown = std::mem::replace(&mut lines, rest);
        let start = shown.iter().flatten().next().map_or(0.0, |word| word.start);
        pages.push(Page {
            lines: shown,
            start,
            end: cue.end_ms as f64,
            timed: cue.timed,
            leaves: false,
        });
    }
    // The first one comes with the caption, each one stays until the next one
    if let Some(first) = pages.first_mut() {
        first.start = cue.start_ms as f64;
    }
    close_gaps(&mut pages, f64::INFINITY);
    pages
}

/// Lets each page stay until the next one when the gap is shorter than `least`.
fn close_gaps(pages: &mut [Page], least: f64) {
    let starts: Vec<f64> = pages.iter().skip(1).map(|page| page.start).collect();
    // The last one has nothing after it
    for (page, next) in pages.iter_mut().zip(starts) {
        // It may also be shorter than it was, when the captions overlap
        if next - page.end < least {
            page.end = next;
        }
    }
}

/// All pages of `cues` in the order of the timeline.
pub(crate) fn layout_pages(
    cues: &[ShownCue],
    (room, rows): (f64, usize),
    upper: bool,
    width: &dyn Fn(&str) -> f64,
) -> Vec<Page> {
    let mut sorted: Vec<&ShownCue> = cues.iter().collect();
    sorted.sort_by_key(|cue| cue.start_ms);
    let mut pages: Vec<Page> = Vec::new();
    // Each caption begins on a page of its own
    for (index, cue) in sorted.into_iter().enumerate() {
        let words = words_of(cue, index, upper);
        // Nothing of it is spoken here
        if !words.is_empty() {
            pages.extend(pages_of(cue, break_lines(&words, room, width), rows.max(1)));
        }
    }
    close_gaps(&mut pages, BRIDGED_MS);
    let starts: Vec<f64> = pages.iter().skip(1).map(|page| page.start).collect();
    // Only a caption with silence after it goes away; the others are replaced
    for (index, page) in pages.iter_mut().enumerate() {
        page.leaves = starts.get(index).is_none_or(|next| *next > page.end);
    }
    pages
}

/// The page at a time.
pub(crate) fn page_at(pages: &[Page], time: f64) -> Option<&Page> {
    pages.iter().find(|page| page.start <= time && time < page.end)
}

impl Page {
    /// Whether the times of the words were heard.
    pub fn is_timed(&self) -> bool {
        self.timed
    }

    /// The word that is spoken at `time`, or was last; as its line and its place there.
    pub fn active(&self, time: f64) -> Option<(usize, usize)> {
        // Words of a guessed time are not marked
        if !self.timed {
            return None;
        }
        let words = self
            .lines
            .iter()
            .enumerate()
            .flat_map(|(line, words)| words.iter().enumerate().map(move |(at, word)| ((line, at), word)));
        words
            .filter(|(_, word)| word.start <= time)
            .max_by(|one, two| one.1.start.total_cmp(&two.1.start))
            .map(|(place, _)| place)
    }

    /// The lines with only the words that have begun, and how far each of them has appeared (0 to 1).
    pub fn revealed(&self, time: f64) -> Vec<Vec<(Word, f64)>> {
        self.lines
            .iter()
            .map(|line| {
                line.iter()
                    .filter(|word| word.start <= time)
                    .map(|word| {
                        let left = 1.0 - ((time - word.start) / REVEAL_MS).clamp(0.0, 1.0);
                        (word.clone(), 1.0 - left.powi(3))
                    })
                    .collect::<Vec<_>>()
            })
            .filter(|line| !line.is_empty())
            .collect()
    }

    /// How the page is drawn at `time`.
    pub fn motion(&self, animation: CaptionAnimation, time: f64) -> Motion {
        // The one that grows is quicker
        let length = if animation == CaptionAnimation::Pop {
            POP_MS
        } else {
            ENTER_MS
        };
        let come = ((time - self.start) / length).clamp(0.0, 1.0);
        let spoken = self
            .lines
            .iter()
            .flatten()
            .map(|word| word.end)
            .fold(self.start, f64::max);
        // It never begins to go while somebody speaks
        let quiet = if self.timed {
            (self.end - spoken).clamp(0.0, length)
        } else {
            length
        };
        // Only a caption that nothing follows goes away slowly
        let go = if self.leaves && quiet > 0.0 && animation != CaptionAnimation::None {
            ((self.end - time) / quiet).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let seen = come.min(go);
        // Opacity, way down and size of each kind
        let (opacity, down, scale) = match animation {
            CaptionAnimation::None => (1.0, 0.0, 1.0),
            CaptionAnimation::Fade => (0.3 + seen * 0.7, 0.0, 1.0),
            CaptionAnimation::Rise => (0.25 + seen * 0.75, (1.0 - seen) * 18.0, 0.985 + seen * 0.015),
            CaptionAnimation::Pop => (0.35 + seen * 0.65, (1.0 - seen) * 8.0, 0.94 + seen * 0.06),
        };
        Motion {
            opacity: opacity * go,
            down,
            scale,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sx_studio_model::CaptionWord;

    /// A caption whose words last a second each.
    fn cue(text: &str, start_ms: i64) -> ShownCue {
        let words: Vec<CaptionWord> = text
            .split(' ')
            .zip(0..)
            .map(|(word, at)| CaptionWord {
                text: word.into(),
                start_ms: start_ms + at * 1000,
                end_ms: start_ms + at * 1000 + 1000,
                leading_space: at > 0,
            })
            .collect();
        ShownCue {
            cue: text.into(),
            clip: String::new(),
            start_ms,
            end_ms: start_ms + 1000 * words.len() as i64,
            text: text.into(),
            words,
            timed: true,
        }
    }

    /// Every letter is ten wide.
    fn pages(cues: &[ShownCue], room: f64, rows: usize) -> Vec<Page> {
        layout_pages(cues, (room, rows), false, &|text| {
            text.chars().count() as f64 * 10.0
        })
    }

    fn texts(page: &Page) -> Vec<String> {
        let line = |line: &Vec<Word>| {
            line.iter()
                .map(|word| word.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        };
        page.lines.iter().map(line).collect()
    }

    /// U-U38-2: lines are filled evenly within the width, and no page has more than two. Covers: [F-RL-LK-13]
    #[test]
    fn words_wrap_into_pages_of_two_lines() {
        let all = pages(&[cue("one two three four five six seven", 0)], 100.0, 2);
        let shown: Vec<Vec<String>> = all.iter().map(texts).collect();
        assert_eq!(shown, [vec!["one two", "three four"], vec!["five six", "seven"]]);
        // The second page comes with its first word
        assert!(texts(page_at(&all, 3999.0).unwrap())[0].starts_with("one"));
        assert!(texts(page_at(&all, 4000.0).unwrap())[0].starts_with("five"));
        // A word wider than the box has a line of its own
        let wide = pages(&[cue("a incomprehensibilities b", 0)], 100.0, 4);
        assert_eq!(texts(&wide[0]), ["a", "incomprehensibilities", "b"]);
    }

    /// Two captions never share a page; a short silence keeps the first one, a long one takes it away. Covers: [F-RL-LK-13]
    #[test]
    fn captions_follow_each_other() {
        let all = pages(
            &[cue("later", 5000), cue("first", 0), cue("second", 1400)],
            500.0,
            2,
        );
        // One ends where the next begins
        let at = |time: f64| page_at(&all, time).map(texts);
        assert_eq!(at(1399.0), Some(vec!["first".to_owned()]));
        assert_eq!(at(1400.0), Some(vec!["second".to_owned()]));
        assert_eq!((at(2399.0).is_some(), at(2400.0), at(4999.0)), (true, None, None));
    }

    /// Words appear one by one, and the spoken one is known. Covers: [F-RL-LK-13]
    #[test]
    fn words_are_revealed_as_they_are_spoken() {
        let all = pages(&[cue("one two", 0)], 500.0, 1);
        let shown = all[0].revealed(1070.0);
        assert_eq!((shown.len(), shown[0].len(), shown[0][0].1), (1, 2, 1.0));
        // Half of its time: seven eighths
        assert!((shown[0][1].1 - 0.875).abs() < 1e-9);
        assert_eq!(all[0].active(999.0), Some((0, 0)));
        assert_eq!(all[0].active(1000.0), Some((0, 1)));
    }

    /// The four ways to come: values at the start, in the middle and at the end of the way. Covers: [F-RL-LK-13]
    #[test]
    fn captions_come_in_four_ways() {
        let page = &pages(&[cue("one", 1000)], 500.0, 1)[0];
        // Rounded, so that the numbers can be read
        let at = |animation, time| {
            let motion = page.motion(animation, time);
            [motion.opacity, motion.down, motion.scale].map(|one| (one * 1000.0).round() / 1000.0)
        };
        assert_eq!(at(CaptionAnimation::None, 1000.0), [1.0, 0.0, 1.0]);
        assert_eq!(at(CaptionAnimation::Fade, 1090.0), [0.65, 0.0, 1.0]);
        assert_eq!(at(CaptionAnimation::Rise, 1000.0), [0.25, 18.0, 0.985]);
        assert_eq!(at(CaptionAnimation::Pop, 1045.0), [0.675, 4.0, 0.97]);
        assert_eq!(at(CaptionAnimation::Pop, 1090.0), [1.0, 0.0, 1.0]);
    }
}
