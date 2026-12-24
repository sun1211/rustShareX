//! Zoom regions and the motion settings of the camera (`Recordly-analysis.md` §5.3 and §6, limits cited from `$RL`
//! `projectEffectsNormalization.ts`).

use crate::placing::{
    Edge, PlaceError, move_block, new_id, remove_block, resize_block, room_for, usual_length,
};
use crate::project::Editor;
use crate::read::{overlay, round_ms};
use crate::suggest::Suggested;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Scale of the zoom depths 1 to 6.
pub const ZOOM_SCALES: [f64; 6] = [1.25, 1.5, 1.8, 2.2, 3.5, 5.0];
/// Depth of a new zoom.
const DEFAULT_DEPTH: u8 = 3;
/// Limits of a zoom transition in milliseconds.
const TRANSITION_MS: (f64, f64) = (60.0, 4000.0);

/// Where a zoom looks, 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ZoomFocus {
    /// Horizontal.
    pub cx: f64,
    /// Vertical.
    pub cy: f64,
}

impl Default for ZoomFocus {
    fn default() -> Self {
        Self { cx: 0.5, cy: 0.5 }
    }
}

/// Whether the camera follows the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ZoomMode {
    /// Follows the cursor.
    Auto,
    /// Stays on the focus.
    Manual,
}

/// What the focus is measured in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FocusSpace {
    /// The whole recording (telemetry).
    Source,
    /// The cropped view (picked by hand).
    Viewport,
}

/// One zoom on the timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoomRegion {
    /// Unique name.
    pub id: String,
    /// Start on the timeline.
    #[serde(deserialize_with = "round_ms")]
    pub start_ms: i64,
    /// End on the timeline.
    #[serde(deserialize_with = "round_ms")]
    pub end_ms: i64,
    /// 1 to 6, an index into [`ZOOM_SCALES`].
    pub depth: u8,
    /// Where it looks.
    pub focus: ZoomFocus,
    /// Following or fixed; `None` in old files.
    pub mode: Option<ZoomMode>,
    /// Unit of the focus; `None` in old files.
    pub focus_space: Option<FocusSpace>,
}

impl Default for ZoomRegion {
    fn default() -> Self {
        Self {
            id: String::new(),
            start_ms: 0,
            end_ms: 0,
            depth: DEFAULT_DEPTH,
            focus: ZoomFocus::default(),
            mode: None,
            focus_space: None,
        }
    }
}

crate::read::span!(ZoomRegion);

impl ZoomRegion {
    /// Reads the zooms from the editor object.
    pub(crate) fn read_all(editor: &Value) -> Vec<Self> {
        let mut zooms: Vec<Self> = crate::read::items(editor, "zoomRegions");
        // Depth and focus have limits of their own
        for zoom in &mut zooms {
            // Only the six depths exist
            if !(1..=6).contains(&zoom.depth) {
                zoom.depth = DEFAULT_DEPTH;
            }
            zoom.focus.cx = zoom.focus.cx.clamp(0.0, 1.0);
            zoom.focus.cy = zoom.focus.cy.clamp(0.0, 1.0);
        }
        zooms
    }

    /// How much the view is enlarged.
    pub fn scale(&self) -> f64 {
        let index = usize::from(self.depth).saturating_sub(1);
        ZOOM_SCALES.get(index).copied().unwrap_or(1.0)
    }
}

impl Editor {
    /// The zoom `id`.
    fn zoom_mut(&mut self, id: &str) -> Result<&mut ZoomRegion, PlaceError> {
        self.zooms
            .iter_mut()
            .find(|zoom| zoom.id == id)
            .ok_or(PlaceError::Missing)
    }

    /// Adds a zoom that follows the cursor at `at`; answers its name.
    ///
    /// # Errors
    /// [`PlaceError::NoSpace`]: "Cannot place zoom here".
    pub fn add_zoom(&mut self, at: i64, total_ms: i64) -> Result<String, PlaceError> {
        let (start_ms, end_ms) = room_for(&self.zooms, 0, at, usual_length(total_ms), total_ms)?;
        let id = new_id("zoom", self.zooms.iter().map(|zoom| zoom.id.as_str()));
        self.zooms.push(ZoomRegion {
            id: id.clone(),
            start_ms,
            end_ms,
            mode: Some(ZoomMode::Auto),
            ..ZoomRegion::default()
        });
        Ok(id)
    }

    /// Adds suggested zooms; their focus is a place in the recording.
    pub fn add_suggested_zooms(&mut self, suggested: &[Suggested]) {
        // One zoom per suggestion
        for one in suggested {
            let id = new_id("zoom", self.zooms.iter().map(|zoom| zoom.id.as_str()));
            self.zooms.push(ZoomRegion {
                id,
                start_ms: one.start_ms,
                end_ms: one.end_ms,
                focus: one.focus,
                mode: Some(ZoomMode::Auto),
                focus_space: Some(FocusSpace::Source),
                ..ZoomRegion::default()
            });
        }
    }

    /// Moves a zoom up to its neighbours.
    ///
    /// # Errors
    /// [`PlaceError::Missing`].
    pub fn move_zoom(&mut self, id: &str, start: i64, total_ms: i64) -> Result<(), PlaceError> {
        move_block(&mut self.zooms, id, start, None, total_ms)
    }

    /// Moves one end of a zoom up to its neighbour.
    ///
    /// # Errors
    /// [`PlaceError::Missing`].
    pub fn resize_zoom(&mut self, id: &str, edge: Edge, at: i64, total_ms: i64) -> Result<(), PlaceError> {
        resize_block(&mut self.zooms, id, edge, at, total_ms)
    }

    /// Sets the depth, 1 to 6.
    ///
    /// # Errors
    /// [`PlaceError::BadValue`], [`PlaceError::Missing`].
    pub fn set_zoom_depth(&mut self, id: &str, depth: u8) -> Result<(), PlaceError> {
        // Only the six depths exist
        if !(1..=6).contains(&depth) {
            return Err(PlaceError::BadValue);
        }
        self.zoom_mut(id)?.depth = depth;
        Ok(())
    }

    /// Lets a zoom follow the cursor or stay where it is.
    ///
    /// # Errors
    /// [`PlaceError::Missing`].
    pub fn set_zoom_mode(&mut self, id: &str, mode: ZoomMode) -> Result<(), PlaceError> {
        self.zoom_mut(id)?.mode = Some(mode);
        Ok(())
    }

    /// Sets the place a zoom shows, picked in the preview.
    ///
    /// # Errors
    /// [`PlaceError::Missing`].
    pub fn set_zoom_focus(&mut self, id: &str, focus: ZoomFocus) -> Result<(), PlaceError> {
        let zoom = self.zoom_mut(id)?;
        // Chosen in the picture as it is shown
        zoom.focus.cx = focus.cx.clamp(0.0, 1.0);
        zoom.focus.cy = focus.cy.clamp(0.0, 1.0);
        zoom.focus_space = Some(FocusSpace::Viewport);
        Ok(())
    }

    /// Takes a zoom away.
    pub fn delete_zoom(&mut self, id: &str) -> bool {
        remove_block(&mut self.zooms, id)
    }

    /// Takes all zooms away.
    pub fn clear_zooms(&mut self) {
        self.zooms.clear();
    }
}

/// Curve of a zoom transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Easing {
    /// The default spring-like curve; the name is the one of the project files.
    Recordly,
    /// Slow start and end.
    Glide,
    /// Even start and end.
    Smooth,
    /// Fast start.
    Snappy,
    /// No curve.
    Linear,
}

/// Tuning of the blur while the camera moves.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlurTuning {
    /// Pan speed below which nothing blurs.
    pub pan_velocity_threshold: f64,
    /// Zoom speed below which nothing blurs.
    pub zoom_velocity_threshold: f64,
    /// Longest pan blur in pixels.
    pub max_directional_blur_px: f64,
    /// Strongest zoom blur.
    pub max_radial_blur_strength: f64,
    /// How fast the pan blur follows, per second.
    pub pan_response_per_second: f64,
    /// How fast the zoom blur follows, per second.
    pub zoom_response_per_second: f64,
    /// Radius around the focus that stays sharp.
    pub zoom_safe_zone_radius_px: f64,
}

impl Default for BlurTuning {
    fn default() -> Self {
        Self {
            pan_velocity_threshold: 0.0,
            zoom_velocity_threshold: 0.0,
            max_directional_blur_px: 41.8,
            max_radial_blur_strength: 1.0,
            pan_response_per_second: 11.0,
            zoom_response_per_second: 9.0,
            zoom_safe_zone_radius_px: 6.0,
        }
    }
}

impl BlurTuning {
    /// Every value inside its limits.
    fn normalized(self) -> Self {
        Self {
            pan_velocity_threshold: self.pan_velocity_threshold.clamp(0.0, 240.0),
            zoom_velocity_threshold: self.zoom_velocity_threshold.clamp(0.0, 0.4),
            max_directional_blur_px: self.max_directional_blur_px.clamp(0.0, 96.0),
            max_radial_blur_strength: self.max_radial_blur_strength.clamp(0.0, 1.5),
            pan_response_per_second: self.pan_response_per_second.clamp(1.0, 30.0),
            zoom_response_per_second: self.zoom_response_per_second.clamp(1.0, 30.0),
            zoom_safe_zone_radius_px: self.zoom_safe_zone_radius_px.clamp(0.0, 80.0),
        }
    }
}

/// How the camera moves into, out of and between zooms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoomMotion {
    /// Time to zoom in.
    pub zoom_in_duration_ms: f64,
    /// How much of the zoom-in runs before the region starts.
    pub zoom_in_overlap_ms: f64,
    /// Time to zoom out.
    pub zoom_out_duration_ms: f64,
    /// Glide between close zooms instead of leaving and entering.
    pub connect_zooms: bool,
    /// Longest gap between two connected zooms.
    pub connected_zoom_gap_ms: f64,
    /// Time of the glide.
    pub connected_zoom_duration_ms: f64,
    /// Curve in.
    pub zoom_in_easing: Easing,
    /// Curve out.
    pub zoom_out_easing: Easing,
    /// Curve of the glide.
    pub connected_zoom_easing: Easing,
    /// Blur while the camera moves, 0 (off) to 2.
    pub zoom_motion_blur: f64,
    /// Tuning of that blur.
    pub zoom_motion_blur_tuning: BlurTuning,
}

impl Default for ZoomMotion {
    fn default() -> Self {
        Self {
            zoom_in_duration_ms: 1522.575,
            zoom_in_overlap_ms: 500.0,
            zoom_out_duration_ms: 1015.05,
            connect_zooms: true,
            connected_zoom_gap_ms: 1500.0,
            connected_zoom_duration_ms: 1000.0,
            zoom_in_easing: Easing::Recordly,
            zoom_out_easing: Easing::Recordly,
            connected_zoom_easing: Easing::Glide,
            zoom_motion_blur: 0.35,
            zoom_motion_blur_tuning: BlurTuning::default(),
        }
    }
}

impl ZoomMotion {
    /// Reads the group from the editor object.
    pub(crate) fn read(editor: &Value) -> Self {
        let raw: Self = overlay(editor);
        let (shortest, longest) = TRANSITION_MS;
        let zoom_in_duration_ms = raw.zoom_in_duration_ms.clamp(shortest, longest);
        let tuning: BlurTuning = overlay(editor.get("zoomMotionBlurTuning").unwrap_or(&Value::Null));
        Self {
            zoom_in_duration_ms,
            // The overlap is part of the zoom-in
            zoom_in_overlap_ms: raw.zoom_in_overlap_ms.clamp(0.0, zoom_in_duration_ms),
            zoom_out_duration_ms: raw.zoom_out_duration_ms.clamp(shortest, longest),
            connected_zoom_gap_ms: raw.connected_zoom_gap_ms.clamp(0.0, 5000.0),
            connected_zoom_duration_ms: raw.connected_zoom_duration_ms.clamp(shortest, longest),
            zoom_motion_blur: raw.zoom_motion_blur.clamp(0.0, 2.0),
            zoom_motion_blur_tuning: tuning.normalized(),
            ..raw
        }
    }
}
