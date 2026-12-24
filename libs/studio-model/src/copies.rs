//! Copies of blocks (what can be copied and where a copy goes: `$RL` `timelineDuplicateUtils.ts`, `useTimelineEditingController.ts`).
//!
//! Original: none (deviation X19, plan v8 U-35).

use crate::history::Selection;
use crate::placing::{PlaceError, new_id};
use crate::project::Editor;
use crate::read::Span;
use crate::regions::{Annotation, AudioRegion};
use crate::zoom::ZoomRegion;

/// A copied block.
#[derive(Debug, Clone, PartialEq)]
pub enum CopiedBlock {
    /// A zoom.
    Zoom(ZoomRegion),
    /// An annotation.
    Annotation(Box<Annotation>),
    /// A sound.
    Audio(AudioRegion),
}

/// The first place at or behind `at` where all of a block of `length` fits between the blocks of `track`.
fn first_gap<T: Span>(
    list: &[T],
    track: u32,
    at: i64,
    length: i64,
    total_ms: i64,
) -> Result<i64, PlaceError> {
    let of_track = list.iter().filter(|block| block.track() == track);
    let mut spans: Vec<(i64, i64)> = of_track.map(Span::span).collect();
    spans.sort_unstable();
    let mut start = at.max(0);
    // Behind every block that is in the way
    for (from, to) in spans {
        // It overlaps this block
        if to > start && from < start + length {
            start = to;
        }
    }
    (start + length <= total_ms)
        .then_some(start)
        .ok_or(PlaceError::NoSpace)
}

/// Puts a copy of `block` into its own row at or behind `at`.
fn insert<T: Span + Clone>(
    list: &mut Vec<T>,
    block: &T,
    prefix: &str,
    (at, total_ms): (i64, i64),
) -> Result<String, PlaceError> {
    // The same length at the new place, under a new name
    let (start, end) = block.span();
    let place = first_gap(list, block.track(), at, end - start, total_ms)?;
    let id = new_id(prefix, list.iter().map(Span::id));
    let mut copy = block.clone();
    copy.id_mut().clone_from(&id);
    let (first, last) = copy.span_mut();
    (*first, *last) = (place, place + end - start);
    list.push(copy);
    Ok(id)
}

impl CopiedBlock {
    /// Where the block ends, which is where a duplicate goes.
    pub fn end_ms(&self) -> i64 {
        // Each kind keeps its times itself
        match self {
            Self::Zoom(zoom) => zoom.end_ms,
            Self::Annotation(annotation) => annotation.end_ms,
            Self::Audio(sound) => sound.end_ms,
        }
    }
}

impl Editor {
    /// The selected zoom, annotation or sound. Clips, captions and speed regions belong to their footage and are not copied.
    pub fn copy_of(&self, selection: &Selection) -> Option<CopiedBlock> {
        // Only one kind is selected at a time
        let zoom = self
            .zooms
            .iter()
            .find(|one| Some(&one.id) == selection.zoom.as_ref());
        let annotations = &mut self.annotations.iter();
        let annotation = annotations.find(|one| Some(&one.id) == selection.annotation.as_ref());
        let sound = self
            .audio
            .iter()
            .find(|one| Some(&one.id) == selection.audio.as_ref());
        zoom.cloned()
            .map(CopiedBlock::Zoom)
            .or_else(|| {
                annotation
                    .cloned()
                    .map(|one| CopiedBlock::Annotation(Box::new(one)))
            })
            .or_else(|| sound.cloned().map(CopiedBlock::Audio))
    }

    /// Puts a copy at `at` or behind the blocks that are there; answers what is selected then.
    ///
    /// # Errors
    /// [`PlaceError::NoSpace`]: it does not fit before the end.
    pub fn insert_copy(
        &mut self,
        block: &CopiedBlock,
        at: i64,
        total_ms: i64,
    ) -> Result<Selection, PlaceError> {
        let place = (at, total_ms);
        let mut selection = Selection::default();
        // Into the list of its kind
        match block {
            CopiedBlock::Zoom(zoom) => {
                selection.zoom = Some(insert(&mut self.zooms, zoom, "zoom", place)?);
            }
            CopiedBlock::Annotation(annotation) => {
                let id = insert(&mut self.annotations, annotation.as_ref(), "annotation", place)?;
                self.order_annotation(&id, true);
                selection.annotation = Some(id);
            }
            CopiedBlock::Audio(sound) => {
                selection.audio = Some(insert(&mut self.audio, sound, "audio", place)?);
            }
        }
        Ok(selection)
    }
}
