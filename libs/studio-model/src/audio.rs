//! Changes to the imported sounds.
//!
//! Original: none (deviation X19, plan v8 U-17).

use crate::placing::{Edge, PlaceError, move_block, new_id, remove_block, resize_block, room_on_any_track};
use crate::project::Editor;
use crate::regions::AudioRegion;

impl Editor {
    /// Adds the sound `path` of `length_ms` at `at` on the first row with room, at most to the end of the timeline; answers its name.
    ///
    /// # Errors
    /// [`PlaceError::NoSpace`] behind the end of the timeline.
    pub fn add_audio(
        &mut self,
        path: &str,
        length_ms: i64,
        at: i64,
        total_ms: i64,
    ) -> Result<String, PlaceError> {
        let (track_index, (start_ms, end_ms)) = room_on_any_track(&self.audio, at, length_ms, total_ms)?;
        let id = new_id("audio", self.audio.iter().map(|one| one.id.as_str()));
        self.audio.push(AudioRegion {
            id: id.clone(),
            start_ms,
            end_ms,
            audio_path: path.into(),
            track_index,
            ..AudioRegion::default()
        });
        Ok(id)
    }

    /// Moves a sound up to its neighbours, or to another row that has room. Its length stays.
    ///
    /// # Errors
    /// [`PlaceError::NoSpace`], [`PlaceError::Missing`].
    pub fn move_audio(
        &mut self,
        id: &str,
        start: i64,
        track: Option<u32>,
        total_ms: i64,
    ) -> Result<(), PlaceError> {
        move_block(&mut self.audio, id, start, track, total_ms)
    }

    /// Moves one end of a sound up to its neighbour.
    ///
    /// # Errors
    /// [`PlaceError::Missing`].
    pub fn resize_audio(&mut self, id: &str, edge: Edge, at: i64, total_ms: i64) -> Result<(), PlaceError> {
        resize_block(&mut self.audio, id, edge, at, total_ms)
    }

    /// Sets how loud a sound is, 0 to 1, and whether it is brought to a common loudness.
    pub fn set_audio_level(&mut self, id: &str, volume: f64, normalize: bool) -> bool {
        let found = self.audio.iter_mut().find(|one| one.id == id);
        found
            .map(|one| {
                one.volume = volume.clamp(0.0, 1.0);
                one.normalize = normalize;
            })
            .is_some()
    }

    /// Takes a sound away.
    pub fn delete_audio(&mut self, id: &str) -> bool {
        remove_block(&mut self.audio, id)
    }
}
