//! Style presets: the whole look of a project under a name, without anything that belongs to its recording.
//!
//! Original: none (deviation X19, plan v8 U-30).

use crate::project::Editor;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// What belongs to one recording: its regions, its part of the picture and its sound.
const OF_THE_RECORDING: [&str; 10] = [
    "clipRegions",
    "zoomRegions",
    "speedRegions",
    "annotationRegions",
    "audioRegions",
    "autoCaptions",
    "trimRegions",
    "cropRegion",
    "sourceAudioTrackSettingsByClip",
    "defaultSourceAudioTrackSettings",
];
/// The same in the group of the webcam: its file and when it is shown.
const OF_THE_CAMERA: [&str; 3] = ["sourcePath", "timeOffsetMs", "visibleRanges"];
/// The group of the webcam.
const WEBCAM: &str = "webcam";

/// A look with a name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StylePreset {
    /// What the user calls it; unique in the list.
    pub name: String,
    /// The keys of the editor object that make the look.
    pub look: Map<String, Value>,
}

/// Takes everything out of `look` that belongs to a recording.
fn strip(look: &mut Map<String, Value>) {
    look.retain(|key, _| !OF_THE_RECORDING.contains(&key.as_str()));
    // The webcam keeps its shape, place and edge
    if let Some(Value::Object(webcam)) = look.get_mut(WEBCAM) {
        webcam.retain(|key, _| !OF_THE_CAMERA.contains(&key.as_str()));
    }
}

/// The saved looks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StylePresets(Vec<StylePreset>);

impl StylePresets {
    /// Reads the file; an entry that is damaged is left out.
    pub fn from_json(text: &str) -> Self {
        let entries: Vec<Value> = serde_json::from_str(text).unwrap_or_default();
        let presets = entries
            .into_iter()
            .filter_map(|entry| serde_json::from_value(entry).ok());
        Self(presets.collect())
    }

    /// The text of the file.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&self.0).unwrap_or_default()
    }

    /// The names in the order they were saved.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|preset| preset.name.as_str())
    }

    /// The look with that name.
    pub fn get(&self, name: &str) -> Option<&StylePreset> {
        self.0.iter().find(|preset| preset.name == name)
    }

    /// Saves the look of `editor`; the same name is replaced in its place. `false` without a name.
    pub fn save(&mut self, name: &str, editor: &Editor) -> bool {
        let name = name.trim();
        // It could not be found again
        if name.is_empty() {
            return false;
        }
        let preset = StylePreset {
            name: name.to_owned(),
            look: editor.look(),
        };
        // Replaced or new
        match self.0.iter_mut().find(|preset| preset.name == name) {
            Some(old) => *old = preset,
            None => self.0.push(preset),
        }
        true
    }

    /// Forgets a look.
    pub fn delete(&mut self, name: &str) -> bool {
        let before = self.0.len();
        self.0.retain(|preset| preset.name != name);
        self.0.len() < before
    }
}

impl Editor {
    /// The look: every key that does not belong to the recording.
    pub fn look(&self) -> Map<String, Value> {
        // An editor is always an object
        let Ok(Value::Object(mut look)) = serde_json::to_value(self) else {
            return Map::new();
        };
        strip(&mut look);
        look
    }

    /// Puts a saved look on; whatever belongs to the recording stays as it is.
    pub fn apply_look(&mut self, look: &Map<String, Value>) {
        let mut look = look.clone();
        // A file from elsewhere may hold more than it should
        strip(&mut look);
        // An editor always becomes an object
        let Ok(Value::Object(mut all)) = serde_json::to_value(&*self) else {
            // Nothing to put the look into
            return;
        };
        // The webcam is joined, because its file and times stay; every other group is replaced
        if let (Some(Value::Object(mut style)), Some(Value::Object(webcam))) =
            (look.remove(WEBCAM), all.get_mut(WEBCAM))
        {
            webcam.append(&mut style);
        }
        all.append(&mut look);
        *self = Self::from_value(&Value::Object(all));
    }
}
