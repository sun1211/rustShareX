//! Undo and redo of the timeline (`Recordly-analysis.md` §5; the fields and the limit are cited from `$RL` `editorHistory.ts`).
//!
//! Original: none (deviation X19, plan v8 U-19).

use crate::captions::CaptionCue;
use crate::project::{Editor, TrackSounds};
use crate::regions::{Annotation, AudioRegion, Clip, SpeedRegion};
use crate::zoom::ZoomRegion;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Most steps back.
pub const MAX_HISTORY: usize = 3000;
/// Version of the stored form.
const VERSION: u64 = 1;
/// The lists of a step, by their name in the project file.
const LISTS: [&str; 8] = [
    "zoomRegions",
    CLIPS,
    "speedRegions",
    "annotationRegions",
    "audioRegions",
    "autoCaptions",
    "sourceAudioTrackSettingsByClip",
    "defaultSourceAudioTrackSettings",
];

/// The list of the clips in [`LISTS`].
const CLIPS: &str = "clipRegions";

/// What is selected on the timeline.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Selection {
    /// The zoom.
    pub zoom: Option<String>,
    /// The clip.
    pub clip: Option<String>,
    /// The annotation.
    pub annotation: Option<String>,
    /// The sound.
    pub audio: Option<String>,
    /// The caption.
    pub caption: Option<String>,
    /// The speed region.
    pub speed: Option<String>,
    /// Clips picked besides `clip`, to merge them.
    pub more_clips: Vec<String>,
}

/// The timeline at one step. Lists that did not change are shared between the steps.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    zooms: Arc<Vec<ZoomRegion>>,
    clips: Arc<Vec<Clip>>,
    speeds: Arc<Vec<SpeedRegion>>,
    annotations: Arc<Vec<Annotation>>,
    audio: Arc<Vec<AudioRegion>>,
    captions: Arc<Vec<CaptionCue>>,
    sounds: Arc<BTreeMap<String, TrackSounds>>,
    default_sounds: Arc<TrackSounds>,
    selection: Selection,
}

/// The value of `last` when it is the same, so that it is stored once.
fn share<T: Clone + PartialEq>(now: &T, last: Option<&Arc<T>>) -> Arc<T> {
    last.filter(|last| ***last == *now)
        .map_or_else(|| Arc::new(now.clone()), Arc::clone)
}

impl Snapshot {
    /// The timeline of `editor`; `last` is the step before.
    fn of(editor: &Editor, selection: Selection, last: Option<&Self>) -> Self {
        Self {
            zooms: share(&editor.zooms, last.map(|last| &last.zooms)),
            clips: share(&editor.clips, last.map(|last| &last.clips)),
            speeds: share(&editor.speeds, last.map(|last| &last.speeds)),
            annotations: share(&editor.annotations, last.map(|last| &last.annotations)),
            audio: share(&editor.audio, last.map(|last| &last.audio)),
            captions: share(&editor.captions, last.map(|last| &last.captions)),
            sounds: share(
                &editor.source_audio_track_settings_by_clip,
                last.map(|last| &last.sounds),
            ),
            default_sounds: share(
                &editor.default_source_audio_track_settings,
                last.map(|last| &last.default_sounds),
            ),
            selection,
        }
    }

    /// Takes the lists over from `last` whose number in [`LISTS`] `is_same`.
    fn keep(&mut self, last: &Self, is_same: impl Fn(usize) -> bool) {
        /// The same step for every list.
        macro_rules! keep {
            ($($index:literal $list:ident),+) => {$(
                if is_same($index) {
                    self.$list = Arc::clone(&last.$list);
                }
            )+};
        }
        keep!(0 zooms, 1 clips, 2 speeds, 3 annotations, 4 audio, 5 captions, 6 sounds, 7 default_sounds);
    }

    /// Puts the timeline back into `editor`.
    fn restore(&self, editor: &mut Editor) {
        // The lists that belong to the history; the look is not among them
        editor.zooms.clone_from(&self.zooms);
        editor.clips.clone_from(&self.clips);
        editor.speeds.clone_from(&self.speeds);
        editor.annotations.clone_from(&self.annotations);
        editor.audio.clone_from(&self.audio);
        editor.captions.clone_from(&self.captions);
        editor
            .source_audio_track_settings_by_clip
            .clone_from(&self.sounds);
        editor
            .default_source_audio_track_settings
            .clone_from(&self.default_sounds);
    }

    /// The same timeline, whatever is selected.
    fn is_same_timeline(&self, other: &Self) -> bool {
        let same = Self {
            selection: other.selection.clone(),
            ..self.clone()
        };
        same == *other
    }

    /// The address and the content of each list, in the order of [`LISTS`].
    fn lists(&self) -> [(usize, serde_json::Result<Value>); 8] {
        /// One list; the address tells shared ones apart.
        fn list<T: Serialize>(value: &Arc<T>) -> (usize, serde_json::Result<Value>) {
            (Arc::as_ptr(value).addr(), serde_json::to_value(&**value))
        }
        [
            list(&self.zooms),
            list(&self.clips),
            list(&self.speeds),
            list(&self.annotations),
            list(&self.audio),
            list(&self.captions),
            list(&self.sounds),
            list(&self.default_sounds),
        ]
    }
}

/// The steps before and after the current one.
#[derive(Debug, Clone, PartialEq)]
pub struct History {
    past: Vec<Snapshot>,
    current: Snapshot,
    future: Vec<Snapshot>,
}

impl History {
    /// Starts at `editor`: nothing before it can be undone. An old project was packed when it was read, so its gaps never come back.
    pub fn new(editor: &Editor) -> Self {
        Self {
            past: Vec::new(),
            current: Snapshot::of(editor, Selection::default(), None),
            future: Vec::new(),
        }
    }

    /// Notes a change; `false` when the timeline is the same. `joined` makes it part of the step before, as for the many small moves
    /// of one drag.
    pub fn record(&mut self, editor: &Editor, selection: Selection, joined: bool) -> bool {
        let next = Snapshot::of(editor, selection, Some(&self.current));
        // Only the selection changed: no step, but undo returns to it
        if next.is_same_timeline(&self.current) {
            self.current = next;
            return false;
        }
        let last = std::mem::replace(&mut self.current, next);
        // A drag keeps the step it began with
        if !joined {
            self.past.push(last);
        }
        // The oldest step goes
        if self.past.len() > MAX_HISTORY {
            self.past.remove(0);
        }
        self.future.clear();
        true
    }

    /// There is a step back.
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    /// There is a step forward.
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// One step back; answers what was selected then.
    pub fn undo(&mut self, editor: &mut Editor) -> Option<Selection> {
        let last = self.past.pop()?;
        self.future.push(std::mem::replace(&mut self.current, last));
        self.current.restore(editor);
        Some(self.current.selection.clone())
    }

    /// One step forward; answers what was selected then.
    pub fn redo(&mut self, editor: &mut Editor) -> Option<Selection> {
        let next = self.future.pop()?;
        self.past.push(std::mem::replace(&mut self.current, next));
        self.current.restore(editor);
        Some(self.current.selection.clone())
    }

    /// The form for the project file, with every list stored once; `None` when there is nothing to undo or redo.
    pub fn to_value(&self) -> Option<Value> {
        // An empty history needs no place in the file
        if !self.can_undo() && !self.can_redo() {
            return None;
        }
        let mut places: BTreeMap<usize, usize> = BTreeMap::new();
        let mut values: Vec<Value> = Vec::new();
        let mut store = |step: &Snapshot| -> Option<Value> {
            let mut stored = Map::new();
            // The place of each list in `values`
            for (name, (address, value)) in LISTS.iter().zip(step.lists()) {
                // The same list again needs no second copy
                let place = match places.get(&address) {
                    Some(place) => *place,
                    None => {
                        values.push(value.ok()?);
                        places.insert(address, values.len() - 1);
                        values.len() - 1
                    }
                };
                stored.insert((*name).into(), place.into());
            }
            stored.insert("selection".into(), serde_json::to_value(&step.selection).ok()?);
            Some(Value::Object(stored))
        };
        let past: Vec<Value> = self.past.iter().map(&mut store).collect::<Option<_>>()?;
        let current = store(&self.current)?;
        let future: Vec<Value> = self.future.iter().map(&mut store).collect::<Option<_>>()?;
        Some(
            json!({ "version": VERSION, "past": past, "current": current, "future": future, "values": values }),
        )
    }

    /// Reads the stored form. `None` when it is damaged or belongs to another state than `editor`: the project opens all the same.
    pub fn from_value(stored: &Value, editor: &Editor) -> Option<Self> {
        // A newer app may store it differently
        if stored.get("version")?.as_u64()? != VERSION {
            return None;
        }
        let values = stored.get("values")?.as_array()?;
        let mut last: Option<(Vec<usize>, Snapshot)> = None;
        let mut read = |step: &Value| -> Option<Snapshot> {
            let places: Vec<usize> = LISTS
                .iter()
                .map(|name| usize::try_from(step.get(*name)?.as_u64()?).ok())
                .collect::<Option<_>>()?;
            let before = last.take().unwrap_or_default();
            let mut lists = Map::new();
            // Each new list goes through the same checks as the project itself; the sounds are checked against the clips
            for (index, (name, place)) in LISTS.iter().zip(&places).enumerate() {
                let value = values.get(*place)?;
                // The others are known from the step before
                if before.0.get(index) != Some(place) || *name == CLIPS {
                    lists.insert((*name).into(), value.clone());
                }
            }
            let selection = serde_json::from_value(step.get("selection")?.clone()).ok()?;
            let mut snapshot = Snapshot::of(&Editor::from_value(&Value::Object(lists)), selection, None);
            snapshot.keep(&before.1, |index| before.0.get(index) == places.get(index));
            last = Some((places, snapshot.clone()));
            Some(snapshot)
        };
        let mut steps = |name: &str| -> Option<Vec<Snapshot>> {
            let list = stored.get(name)?.as_array()?;
            list.iter()
                .skip(list.len().saturating_sub(MAX_HISTORY))
                .map(&mut read)
                .collect()
        };
        let (past, future) = (steps("past")?, steps("future")?);
        let current = read(stored.get("current")?)?;
        // The project was changed by something that knows no history
        if !current.is_same_timeline(&Snapshot::of(editor, Selection::default(), None)) {
            return None;
        }
        Some(Self {
            past,
            current,
            future,
        })
    }
}
