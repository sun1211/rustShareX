//! Stretches of the timeline that play faster or slower, on top of the speed of the clip under them.
//!
//! Original: none (deviation X19, plan v8 U-15).

use crate::mapping::clip_at;
use crate::placing::{
    Edge, PlaceError, move_block, new_id, remove_block, resize_block, room_for, usual_length,
};
use crate::project::Editor;
use crate::regions::{Clip, SPEEDS, SpeedRegion};

/// The speed region over timeline time `t`, or 1.
fn region_speed(t: i64, speeds: &[SpeedRegion]) -> f64 {
    speeds
        .iter()
        .find(|region| region.start_ms <= t && t < region.end_ms)
        .map_or(1.0, |region| region.speed)
}

/// How fast the recording runs at timeline time `t`: the speed of the clip times that of the region (decision D17).
pub fn effective_speed(t: i64, clips: &[Clip], speeds: &[SpeedRegion]) -> f64 {
    clip_at(t, clips).map_or(1.0, Clip::safe_speed) * region_speed(t, speeds)
}

/// The timeline cut where its speed changes: start, end and speed of every part, up to `duration_ms`.
fn parts(speeds: &[SpeedRegion], duration_ms: i64) -> Vec<(i64, i64, f64)> {
    let mut edges: Vec<i64> = speeds
        .iter()
        .flat_map(|region| [region.start_ms, region.end_ms])
        .chain([0, duration_ms])
        .map(|edge| edge.clamp(0, duration_ms.max(0)))
        .collect();
    edges.sort_unstable();
    edges.dedup();
    edges
        .iter()
        .zip(edges.iter().skip(1))
        .map(|(start, end)| (*start, *end, region_speed(*start, speeds)))
        .collect()
}

/// How long the timeline takes to play.
pub fn output_duration(speeds: &[SpeedRegion], duration_ms: i64) -> f64 {
    timeline_to_output(duration_ms as f64, speeds, duration_ms)
}

/// The moment of playback at which timeline time `t` is shown.
pub fn timeline_to_output(t: f64, speeds: &[SpeedRegion], duration_ms: i64) -> f64 {
    parts(speeds, duration_ms)
        .into_iter()
        .map(|(start, end, speed)| (t.min(end as f64) - start as f64).max(0.0) / speed)
        .sum()
}

/// The timeline time shown at moment `out` of the playback.
pub fn output_to_timeline(out: f64, speeds: &[SpeedRegion], duration_ms: i64) -> f64 {
    let mut left = out;
    // Walk through the parts until the time is used up
    for (start, end, speed) in parts(speeds, duration_ms) {
        let length = (end - start) as f64 / speed;
        // It is in this part
        if left < length {
            return start as f64 + left * speed;
        }
        left -= length;
    }
    duration_ms as f64 + left
}

impl Editor {
    /// Adds a speed change at `at` with the usual speed; answers its name.
    ///
    /// # Errors
    /// [`PlaceError::NoSpace`].
    pub fn add_speed(&mut self, at: i64, total_ms: i64) -> Result<String, PlaceError> {
        let (start_ms, end_ms) = room_for(&self.speeds, 0, at, usual_length(total_ms), total_ms)?;
        let id = new_id("speed", self.speeds.iter().map(|region| region.id.as_str()));
        self.speeds.push(SpeedRegion {
            id: id.clone(),
            start_ms,
            end_ms,
            ..SpeedRegion::default()
        });
        Ok(id)
    }

    /// Moves a speed change up to its neighbours.
    ///
    /// # Errors
    /// [`PlaceError::Missing`].
    pub fn move_speed(&mut self, id: &str, start: i64, total_ms: i64) -> Result<(), PlaceError> {
        move_block(&mut self.speeds, id, start, None, total_ms)
    }

    /// Moves one end of a speed change up to its neighbour.
    ///
    /// # Errors
    /// [`PlaceError::Missing`].
    pub fn resize_speed(&mut self, id: &str, edge: Edge, at: i64, total_ms: i64) -> Result<(), PlaceError> {
        resize_block(&mut self.speeds, id, edge, at, total_ms)
    }

    /// Sets the speed, one of [`SPEEDS`].
    ///
    /// # Errors
    /// [`PlaceError::BadValue`], [`PlaceError::Missing`].
    pub fn set_speed(&mut self, id: &str, speed: f64) -> Result<(), PlaceError> {
        // Only the listed speeds exist
        if !SPEEDS.contains(&speed) {
            return Err(PlaceError::BadValue);
        }
        let region = self.speeds.iter_mut().find(|region| region.id == id);
        region.ok_or(PlaceError::Missing)?.speed = speed;
        Ok(())
    }

    /// Takes a speed change away.
    pub fn delete_speed(&mut self, id: &str) -> bool {
        remove_block(&mut self.speeds, id)
    }
}
