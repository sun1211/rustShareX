//! Changes to the clips. They always follow each other without gaps, and whatever lies over them follows the footage it covered
//! (`$RL` `docs/timeline-sequence.md`).
//!
//! Original: none (deviation X19, plan v8 U-12).

use crate::mapping::{clip_at, pack, sorted, trims_to_clips};
use crate::placing::{Edge, MIN_BLOCK_MS, new_id};
use crate::project::{Editor, SourceAudio, TrackSounds};
use crate::read::Span;
use crate::regions::Clip;

/// Largest difference in the footage of two clips that still counts as continuous: rounding to milliseconds.
const SAME_FOOTAGE_MS: i64 = 1;

/// Where the footage that `before` shows at `time` is in `after`, at most at its edges.
fn map_within(time: i64, before: &Clip, after: &Clip) -> i64 {
    // To the recording and back
    let source = before.source_start() as f64 + (time - before.start_ms) as f64 * before.safe_speed();
    let mapped = after.start_ms as f64 + (source - after.source_start() as f64) / after.safe_speed();
    (mapped.round() as i64).min(after.end_ms).max(after.start_ms)
}

/// Where a single moment goes. One after the clips keeps its distance from the end; one in a clip that is gone goes to the next clip.
fn map_time(time: i64, before: &[Clip], after: &[Clip]) -> i64 {
    let find = |id: &str| after.iter().find(|clip| clip.id == id);
    let end = |clips: &[Clip]| clips.iter().map(|clip| clip.end_ms).max().unwrap_or(0);
    // The usual case: the clip under it is still there
    if let Some(owner) = clip_at(time, before)
        && let Some(next) = find(&owner.id)
    {
        // It moves inside its clip
        return map_within(time, owner, next);
    }
    // Behind the footage
    if time >= end(before) {
        return end(after) + time - end(before);
    }
    sorted(before)
        .into_iter()
        .filter(|clip| clip.start_ms >= time)
        .find_map(|clip| find(&clip.id))
        .map_or(end(after), |clip| clip.start_ms)
}

/// The blocks over the footage they covered. Footage that is no longer connected gives a block per piece, footage that is gone none.
fn ripple<T: Span + Clone>(blocks: &[T], before: &[Clip], after: &[Clip]) -> Vec<T> {
    let mut result: Vec<T> = Vec::with_capacity(blocks.len());
    // Each block on its own
    for block in blocks {
        let (start, end) = block.span();
        let mut pieces: Vec<(i64, i64)> = before
            .iter()
            .filter_map(|clip| {
                let next = after.iter().find(|next| next.id == clip.id)?;
                let (from, to) = (start.max(clip.start_ms), end.min(clip.end_ms));
                // The clip lies elsewhere
                if to <= from {
                    return None;
                }
                let piece = (map_within(from, clip, next), map_within(to, clip, next));
                (piece.1 > piece.0).then_some(piece)
            })
            .collect();
        pieces.sort_unstable();
        let mut joined: Vec<(i64, i64)> = Vec::new();
        // Pieces that touch are one again
        for piece in pieces {
            // Overlapping pieces become one
            match joined.last_mut() {
                Some(last) if piece.0 <= last.1 => last.1 = last.1.max(piece.1),
                _ => joined.push(piece),
            }
        }
        // The first piece keeps the name
        for (index, piece) in joined.into_iter().enumerate() {
            let mut next = block.clone();
            // Names stay unique
            if index > 0 {
                let used = blocks.iter().chain(&result).map(Span::id);
                *next.id_mut() = new_id(&format!("{}-part", block.id()), used);
            }
            let (first, last) = next.span_mut();
            (*first, *last) = piece;
            result.push(next);
        }
    }
    result
}

/// A stretch of the recording that becomes a clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Footage {
    /// The first moment the clip can ever show.
    pub min_ms: i64,
    /// The last one.
    pub max_ms: i64,
    /// The first moment it shows now.
    pub start_ms: i64,
    /// The last one.
    pub end_ms: i64,
}

impl Editor {
    /// Puts a clip of `footage` at the cut nearest to `at`; the clips behind it follow. Answers its name.
    pub fn insert_clip(&mut self, at: i64, footage: &Footage) -> String {
        let id = new_id("clip", self.clips.iter().map(|clip| clip.id.as_str()));
        // It stands before every clip whose middle is behind `at`
        let index = self
            .clips
            .iter()
            .filter(|clip| (clip.start_ms + clip.end_ms) / 2 <= at)
            .count();
        let mut after = self.clips.clone();
        after.insert(
            index,
            Clip {
                id: id.clone(),
                start_ms: 0,
                end_ms: (footage.end_ms - footage.start_ms).max(1),
                source_start_ms: Some(footage.start_ms),
                source_min_ms: Some(footage.min_ms),
                source_max_ms: Some(footage.max_ms),
                ..Clip::default()
            },
        );
        self.replace_clips(after);
        id
    }

    /// Ties the timeline to a recording of `total_ms`: a project without clips gets one with all of it, and each clip knows the ends
    /// of its footage, so that a longer recording behind it (U-20) never shows up in it.
    pub fn bind_footage(&mut self, total_ms: i64) {
        // Nothing was cut yet
        if self.clips.is_empty() {
            self.clips = pack(trims_to_clips(&self.legacy_trims, total_ms));
        }
        self.legacy_trims.clear();
        // Bounds that are there already are tighter
        for clip in &mut self.clips {
            clip.source_min_ms.get_or_insert(0);
            clip.source_max_ms.get_or_insert(total_ms);
        }
    }

    /// The place of clip `id` in the order of the timeline.
    fn index_of(&self, id: &str) -> Option<usize> {
        self.clips.iter().position(|clip| clip.id == id)
    }

    /// Puts `after`, in its order, in place of the clips; everything that lies over them follows. `false` when nothing changes.
    fn replace_clips(&mut self, after: Vec<Clip>) -> bool {
        let after = pack(after);
        // The user moved something back to where it was
        if after == self.clips {
            return false;
        }
        let before = std::mem::replace(&mut self.clips, after);
        let after = &self.clips;
        self.zooms = ripple(&self.zooms, &before, after);
        self.speeds = ripple(&self.speeds, &before, after);
        self.annotations = ripple(&self.annotations, &before, after);
        // A sound has its own length; only its start follows
        for sound in &mut self.audio {
            let start = map_time(sound.start_ms, &before, after);
            sound.end_ms += start - sound.start_ms;
            sound.start_ms = start;
        }
        self.source_audio_track_settings_by_clip
            .retain(|id, _| after.iter().any(|clip| clip.id == *id));
        true
    }

    /// The sounds of a clip: its own or the usual ones.
    fn sounds_of(&self, id: &str) -> &TrackSounds {
        self.source_audio_track_settings_by_clip
            .get(id)
            .unwrap_or(&self.default_source_audio_track_settings)
    }

    /// Cuts the clip under `at` in two; answers the name of the right one. `None` at a cut or outside the clips.
    pub fn split_clip(&mut self, at: i64) -> Option<String> {
        let index = self
            .clips
            .iter()
            .position(|clip| clip.start_ms < at && at < clip.end_ms)?;
        // The right half begins where the left one stops
        let id = new_id("clip", self.clips.iter().map(|clip| clip.id.as_str()));
        let left = self.clips.get_mut(index)?;
        let mut right = left.clone();
        left.end_ms = at;
        right.id.clone_from(&id);
        right.start_ms = at;
        right.source_start_ms = Some(left.source_end());
        let sounds = self.source_audio_track_settings_by_clip.get(&left.id).cloned();
        // Both halves sound as before
        if let Some(sounds) = sounds {
            self.source_audio_track_settings_by_clip
                .insert(id.clone(), sounds);
        }
        self.clips.insert(index + 1, right);
        Some(id)
    }

    /// Lets the clip under `at` start or end there. `false` when it would be too short.
    pub fn trim_clip(&mut self, at: i64, edge: Edge) -> bool {
        // No clip is here
        let Some(clip) = clip_at(at, &self.clips).cloned() else {
            // Nothing to trim
            return false;
        };
        // What would be left of the clip
        let left = match edge {
            Edge::Start => clip.end_ms - at,
            Edge::End => at - clip.start_ms,
        };
        // Refused, not shortened to something else
        if left < MIN_BLOCK_MS {
            return false;
        }
        // How far the end moves
        let delta = match edge {
            Edge::Start => at - clip.start_ms,
            Edge::End => at - clip.end_ms,
        };
        // Making it shorter needs no more footage than there is
        self.resize_clip(&clip.id, edge, delta, clip.source_end())
    }

    /// Moves a clip to place `index` of the order.
    pub fn move_clip(&mut self, id: &str, index: usize) -> bool {
        // No such clip
        let Some(from) = self.index_of(id) else {
            // Nothing moved
            return false;
        };
        // Taken out and put in again; the others close up
        let mut after = self.clips.clone();
        let clip = after.remove(from);
        after.insert(index.min(after.len()), clip);
        self.replace_clips(after)
    }

    /// Moves one end of a clip by `delta_ms`, up to the end of its footage and the shortest length. The clips behind it follow.
    pub fn resize_clip(&mut self, id: &str, edge: Edge, delta_ms: i64, source_duration_ms: i64) -> bool {
        // A copy, because the clips behind it follow
        let mut after = self.clips.clone();
        // No such clip
        let Some(clip) = after.iter_mut().find(|clip| clip.id == id) else {
            // Nothing changed
            return false;
        };
        let (speed, source) = (clip.safe_speed(), clip.source_start());
        // Footage that is not there cannot be shown
        match edge {
            Edge::Start => {
                let hidden = (source - clip.source_min_ms.unwrap_or(0)).max(0) as f64 / speed;
                let first = clip.start_ms - hidden.floor() as i64;
                let start = (clip.start_ms + delta_ms)
                    .min(clip.end_ms - MIN_BLOCK_MS)
                    .max(first);
                let moved = (start - clip.start_ms) as f64 * speed;
                clip.source_start_ms = Some((source as f64 + moved).round() as i64);
                clip.start_ms = start;
            }
            Edge::End => {
                let bound = clip
                    .source_max_ms
                    .unwrap_or(source_duration_ms)
                    .min(source_duration_ms);
                let last = clip.start_ms + ((bound - source).max(0) as f64 / speed).floor() as i64;
                clip.end_ms = (clip.end_ms + delta_ms)
                    .max(clip.start_ms + MIN_BLOCK_MS)
                    .min(last.max(clip.start_ms + 1));
            }
        }
        self.replace_clips(after)
    }

    /// Makes one clip of clips that follow each other, show one stretch of the recording and play alike. Otherwise `false`.
    pub fn merge_clips(&mut self, ids: &[&str]) -> bool {
        let chosen: Vec<usize> = (0..self.clips.len())
            .filter(|index| {
                self.clips
                    .get(*index)
                    .is_some_and(|clip| ids.contains(&clip.id.as_str()))
            })
            .collect();
        // One clip alone, or a name that does not exist
        let (Some(first), Some(last)) = (chosen.first(), chosen.last()) else {
            return false;
        };
        let count = last - first + 1;
        // All of them, and nothing between them
        if chosen.len() < 2 || chosen.len() != ids.len() || chosen.len() != count {
            return false;
        }
        let mut parts = self.clips.iter().skip(*first).take(count);
        // Nothing was selected
        let Some(mut merged) = parts.next().cloned() else {
            // Nothing to merge
            return false;
        };
        // Each one must go on where the one before it stops
        for part in parts {
            let alike = part.safe_speed() == merged.safe_speed()
                && part.muted == merged.muted
                && part.show_source_audio == merged.show_source_audio
                && part.source_min_ms == merged.source_min_ms
                && part.source_max_ms == merged.source_max_ms
                && sound_alike(self.sounds_of(&part.id), self.sounds_of(&merged.id));
            // The footage jumps, or it would play differently
            if !alike || (part.source_start() - merged.source_end()).abs() > SAME_FOOTAGE_MS {
                return false;
            }
            merged.end_ms = part.end_ms;
        }
        // The place on the timeline stays, so nothing over it moves
        self.source_audio_track_settings_by_clip
            .retain(|id, _| *id == merged.id || !ids.contains(&id.as_str()));
        self.clips.splice(first..=last, [merged]);
        true
    }

    /// Takes a clip out; the ones behind it follow. The last clip stays: a timeline without clips would be the whole recording again.
    pub fn delete_clip(&mut self, id: &str) -> bool {
        let mut after = self.clips.clone();
        after.retain(|clip| clip.id != id);
        !after.is_empty() && self.replace_clips(after)
    }

    /// Plays a clip at `speed`: it shows the same footage in less or more time.
    pub fn set_clip_speed(&mut self, id: &str, speed: f64) -> bool {
        // Nothing else can be played
        if !speed.is_finite() || speed <= 0.0 {
            return false;
        }
        let mut after = self.clips.clone();
        // No such clip
        let Some(clip) = after.iter_mut().find(|clip| clip.id == id) else {
            // Nothing changed
            return false;
        };
        let footage = (clip.end_ms - clip.start_ms) as f64 * clip.safe_speed();
        clip.source_start_ms = Some(clip.source_start());
        clip.end_ms = clip.start_ms + ((footage / speed).round() as i64).max(1);
        clip.speed = speed;
        self.replace_clips(after)
    }
}

/// Every track sounds the same; one that is not named is at its usual sound.
fn sound_alike(one: &TrackSounds, other: &TrackSounds) -> bool {
    let of =
        |sounds: &TrackSounds, track: &str| -> SourceAudio { sounds.get(track).copied().unwrap_or_default() };
    one.keys()
        .chain(other.keys())
        .all(|track| of(one, track) == of(other, track))
}
