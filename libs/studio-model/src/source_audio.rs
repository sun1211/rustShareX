//! The sound of the recording per clip and track.
//!
//! Original: none (deviation X19, plan v8 U-31; track names cited from `$RL` `audioTypes.ts`).

use crate::placing::PlaceError;
use crate::project::{Editor, SourceAudio};

impl Editor {
    /// How `track` of the recording sounds in the clip `id`: as set there, or as set for all clips, or as recorded. The clip's own
    /// mute is not looked at.
    pub fn source_audio(&self, id: &str, track: &str) -> SourceAudio {
        self.source_audio_track_settings_by_clip
            .get(id)
            .and_then(|sounds| sounds.get(track))
            .or_else(|| self.default_source_audio_track_settings.get(track))
            .copied()
            .unwrap_or_default()
    }

    /// Sets how `track` sounds, in one clip or, without one, in every clip that has no setting of its own. `false` when there is no
    /// such clip.
    pub fn set_source_audio(&mut self, id: Option<&str>, track: &str, sound: SourceAudio) -> bool {
        let sound = SourceAudio {
            volume: sound.volume.clamp(0.0, 1.0),
            normalize: sound.normalize,
        };
        // One clip or all of them
        let sounds = match id {
            Some(id) if self.clips.iter().any(|clip| clip.id == id) => self
                .source_audio_track_settings_by_clip
                .entry(id.to_owned())
                .or_default(),
            // A clip that is gone
            Some(_) => return false,
            None => &mut self.default_source_audio_track_settings,
        };
        sounds.insert(track.to_owned(), sound);
        true
    }

    /// Turns the sound of a clip off or on again. `false` when there is no such clip.
    pub fn mute_clip(&mut self, id: &str, muted: bool) -> bool {
        let clip = self.clips.iter_mut().find(|clip| clip.id == id);
        clip.map(|clip| clip.muted = muted).is_some()
    }

    /// Separates a clip from its sound: the clip becomes silent and `path`, which holds that sound, lies under it as a sound of its
    /// own. Answers the name of the sound.
    ///
    /// # Errors
    /// [`PlaceError::Missing`] without such a clip, [`PlaceError::NoSpace`].
    pub fn separate_audio(&mut self, id: &str, path: &str, total_ms: i64) -> Result<String, PlaceError> {
        let clip = self.clips.iter().find(|clip| clip.id == id);
        let (start, end) = clip
            .map(|clip| (clip.start_ms, clip.end_ms))
            .ok_or(PlaceError::Missing)?;
        // The sound first: a clip never gets silent for nothing
        let sound = self.add_audio(path, end - start, start, total_ms)?;
        self.mute_clip(id, true);
        Ok(sound)
    }
}
