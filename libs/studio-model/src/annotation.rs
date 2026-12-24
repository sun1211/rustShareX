//! Changes to the annotations: texts, pictures, arrows and blurred areas.
//!
//! Original: none (deviation X19, plan v8 U-16).

use crate::placing::{
    Edge, PlaceError, move_block, new_id, remove_block, resize_block, room_on_any_track, usual_length,
};
use crate::project::Editor;
use crate::regions::{Annotation, AnnotationKind, Figure};

impl Editor {
    /// Adds an annotation at `at` in front of the others, on the first row with room; answers its name.
    ///
    /// # Errors
    /// [`PlaceError::NoSpace`] behind the end of the timeline.
    pub fn add_annotation(
        &mut self,
        kind: AnnotationKind,
        content: &str,
        at: i64,
        total_ms: i64,
    ) -> Result<String, PlaceError> {
        let length = usual_length(total_ms);
        // In front of all others, in the first row with room
        let (track_index, (start_ms, end_ms)) = room_on_any_track(&self.annotations, at, length, total_ms)?;
        let id = new_id("annotation", self.annotations.iter().map(|one| one.id.as_str()));
        let front = self.annotations.iter().map(|one| one.z_index).max().unwrap_or(0);
        self.annotations.push(Annotation {
            id: id.clone(),
            start_ms,
            end_ms,
            kind,
            content: content.into(),
            z_index: front.saturating_add(1),
            track_index,
            figure_data: (kind == AnnotationKind::Figure).then(Figure::default),
            ..Annotation::default()
        });
        Ok(id)
    }

    /// The annotation `id`, to change what it shows.
    pub fn annotation_mut(&mut self, id: &str) -> Option<&mut Annotation> {
        self.annotations.iter_mut().find(|one| one.id == id)
    }

    /// Moves an annotation in time, up to its neighbours, or to another row that has room.
    ///
    /// # Errors
    /// [`PlaceError::NoSpace`], [`PlaceError::Missing`].
    pub fn move_annotation(
        &mut self,
        id: &str,
        start: i64,
        track: Option<u32>,
        total_ms: i64,
    ) -> Result<(), PlaceError> {
        move_block(&mut self.annotations, id, start, track, total_ms)
    }

    /// Moves one end of an annotation up to its neighbour.
    ///
    /// # Errors
    /// [`PlaceError::Missing`].
    pub fn resize_annotation(
        &mut self,
        id: &str,
        edge: Edge,
        at: i64,
        total_ms: i64,
    ) -> Result<(), PlaceError> {
        resize_block(&mut self.annotations, id, edge, at, total_ms)
    }

    /// Puts an annotation in front of all others, or behind them.
    pub fn order_annotation(&mut self, id: &str, front: bool) -> bool {
        let others = self.annotations.iter().filter(|one| one.id != id);
        let levels = others.map(|one| one.z_index);
        // One step past the last one
        let level = if front {
            levels.max().map(|level| level.saturating_add(1))
        } else {
            levels.min().map(|level| level.saturating_sub(1))
        };
        // Alone it has no order
        let (Some(level), Some(one)) = (level, self.annotation_mut(id)) else {
            return false;
        };
        one.z_index = level;
        true
    }

    /// Takes an annotation away.
    pub fn delete_annotation(&mut self, id: &str) -> bool {
        remove_block(&mut self.annotations, id)
    }
}
