//! The changes to the open project: one command for every operation of the model, with undo and redo.
//!
//! Original: none (deviation X19, plan v8 U-12 to U-20).

use crate::commands::{NoParams, StudioEnv, StudioState};
use crate::project::plan_save;
use crate::timeline_model::BlockKind;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::sync::Arc;
use sx_cursor_telemetry::Sample;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, InstallError, Installer};
use sx_studio_model::{
    AnnotationKind, Edge, Editor, History, MotionPreset, PlaceError, Project, Selection, SourceAudio,
    SuggestStatus, ZoomFocus, ZoomMode, suggest_zooms, timeline_duration,
};

/// The groups of the editor that have operations of their own.
const REGIONS: [&str; 7] = [
    "clipRegions",
    "zoomRegions",
    "speedRegions",
    "annotationRegions",
    "audioRegions",
    "autoCaptions",
    "trimRegions",
];

/// One change. Times are milliseconds on the timeline.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[expect(
    missing_docs,
    reason = "each field is the parameter of the same name of the model's operation"
)]
pub enum EditOp {
    /// Cut the clip under `at` in two.
    SplitClip { at: i64 },
    /// Let the clip under `at` start or end there.
    TrimClip { at: i64, edge: Edge },
    /// Put a clip at a place of the order.
    MoveClip { id: String, index: usize },
    /// Move an end of a clip.
    ResizeClip { id: String, edge: Edge, delta: i64 },
    /// Make one clip of several.
    MergeClips { ids: Vec<String> },
    /// Take a clip out.
    DeleteClip { id: String },
    /// Play a clip faster or slower.
    SetClipSpeed { id: String, speed: f64 },
    /// Turn the sound of a clip off or on.
    MuteClip { id: String, muted: bool },
    /// Set how a track of the recording sounds in one clip, or in all without a setting of their own.
    SetSourceAudio {
        id: Option<String>,
        track: String,
        volume: f64,
        #[serde(default)]
        normalize: bool,
    },
    /// Set the values of a motion preset.
    SetMotion { preset: MotionPreset },
    /// Add a zoom.
    AddZoom { at: i64 },
    /// Add the zooms that the clicks suggest.
    SuggestZooms,
    /// Move a zoom.
    MoveZoom { id: String, start: i64 },
    /// Move an end of a zoom.
    ResizeZoom { id: String, edge: Edge, at: i64 },
    /// Set how close a zoom goes.
    SetZoomDepth { id: String, depth: u8 },
    /// Let a zoom follow the cursor or stay.
    SetZoomMode { id: String, mode: ZoomMode },
    /// Set what a zoom shows.
    SetZoomFocus { id: String, focus: ZoomFocus },
    /// Remove a zoom.
    DeleteZoom { id: String },
    /// Remove all zooms.
    ClearZooms,
    /// Add a speed region.
    AddSpeed { at: i64 },
    /// Move a speed region.
    MoveSpeed { id: String, start: i64 },
    /// Move an end of a speed region.
    ResizeSpeed { id: String, edge: Edge, at: i64 },
    /// Set the speed of a region.
    SetSpeed { id: String, speed: f64 },
    /// Remove a speed region.
    DeleteSpeed { id: String },
    /// Add a text, picture, arrow or blurred area.
    AddAnnotation {
        kind: AnnotationKind,
        #[serde(default)]
        content: String,
        at: i64,
    },
    /// Move an annotation, also to another row.
    MoveAnnotation {
        id: String,
        start: i64,
        track: Option<u32>,
    },
    /// Move an end of an annotation.
    ResizeAnnotation { id: String, edge: Edge, at: i64 },
    /// Change the look of an annotation: the keys of the project file.
    SetAnnotation { id: String, values: Map<String, Value> },
    /// Bring an annotation to the front or the back.
    OrderAnnotation { id: String, front: bool },
    /// Remove an annotation.
    DeleteAnnotation { id: String },
    /// Add a sound file of a known length.
    AddAudio { path: String, length: i64, at: i64 },
    /// Move a sound, also to another row.
    MoveAudio {
        id: String,
        start: i64,
        track: Option<u32>,
    },
    /// Move an end of a sound.
    ResizeAudio { id: String, edge: Edge, at: i64 },
    /// Set how loud a sound is.
    SetAudioLevel {
        id: String,
        volume: f64,
        normalize: bool,
    },
    /// Remove a sound.
    DeleteAudio { id: String },
    /// Add a caption.
    AddCaption { start: i64, end: i64, text: String },
    /// Change the words of a caption.
    SetCaptionText { id: String, text: String },
    /// Change when a caption shows.
    RetimeCaption { id: String, start: i64, end: i64 },
    /// Make two captions of one.
    SplitCaption { id: String, at: i64 },
    /// Join a caption with the next one.
    MergeCaption { id: String },
    /// Remove a caption.
    DeleteCaption { id: String },
    /// Change the look: any keys of the editor object that are no regions.
    SetLook { values: Map<String, Value> },
}

/// Puts `patch` over `base`; objects are joined, everything else is replaced.
fn overlay(base: &mut Value, patch: Value) {
    // Only two objects can be joined
    match (base, patch) {
        (Value::Object(base), Value::Object(patch)) => {
            // Key by key
            for (key, value) in patch {
                overlay(base.entry(key).or_insert(Value::Null), value);
            }
        }
        (base, patch) => *base = patch,
    }
}

/// The value with some of its keys replaced, as it would be read from a file.
fn patched<T: Serialize>(value: &T, patch: Map<String, Value>) -> Result<Value, PlaceError> {
    let mut whole = serde_json::to_value(value).map_err(|_| PlaceError::BadValue)?;
    overlay(&mut whole, Value::Object(patch));
    Ok(whole)
}

/// Changes the look.
fn set_look(editor: &mut Editor, values: Map<String, Value>) -> Result<(), PlaceError> {
    // Regions have rules that a plain value would break
    if values.keys().any(|key| REGIONS.contains(&key.as_str())) {
        return Err(PlaceError::BadValue);
    }
    *editor = Editor::from_value(&patched(editor, values)?);
    Ok(())
}

/// Changes an annotation; its name, time and row have operations of their own.
fn set_annotation(editor: &mut Editor, id: &str, mut values: Map<String, Value>) -> Result<(), PlaceError> {
    let item = editor.annotation_mut(id).ok_or(PlaceError::Missing)?;
    values.retain(|key, _| !["id", "startMs", "endMs", "trackIndex", "zIndex"].contains(&key.as_str()));
    *item = serde_json::from_value(patched(item, values)?).map_err(|_| PlaceError::BadValue)?;
    Ok(())
}

/// The recording that the operations need to know.
pub struct Recording<'a> {
    /// Its length.
    pub duration_ms: i64,
    /// The cursor in it.
    pub samples: &'a [Sample],
}

/// Runs one change; answers the name of a new block.
///
/// # Errors
/// [`PlaceError`] when there is no space, no such block or no such value.
pub fn apply(
    editor: &mut Editor,
    op: EditOp,
    recording: &Recording<'_>,
) -> Result<Option<String>, PlaceError> {
    let source = recording.duration_ms;
    let total = timeline_duration(&editor.clips, source);
    // A block that is not there any more
    let found = |found: bool| found.then_some(None).ok_or(PlaceError::Missing);
    // An operation of the clips that changes nothing is no failure
    let settled = |_changed: bool| Ok(None);
    // The model has one operation for each
    match op {
        EditOp::SplitClip { at } => Ok(editor.split_clip(at)),
        EditOp::TrimClip { at, edge } => settled(editor.trim_clip(at, edge)),
        EditOp::MoveClip { id, index } => settled(editor.move_clip(&id, index)),
        EditOp::ResizeClip { id, edge, delta } => settled(editor.resize_clip(&id, edge, delta, source)),
        EditOp::MergeClips { ids } => {
            let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
            let merged = editor.merge_clips(&ids);
            merged.then_some(None).ok_or(PlaceError::NotAlike)
        }
        EditOp::DeleteClip { id } => settled(editor.delete_clip(&id)),
        EditOp::SetClipSpeed { id, speed } => settled(editor.set_clip_speed(&id, speed)),
        EditOp::MuteClip { id, muted } => found(editor.mute_clip(&id, muted)),
        EditOp::SetSourceAudio {
            id,
            track,
            volume,
            normalize,
        } => {
            let sound = SourceAudio { volume, normalize };
            found(editor.set_source_audio(id.as_deref(), &track, sound))
        }
        EditOp::SetMotion { preset } => {
            editor.apply_motion(preset);
            Ok(None)
        }
        EditOp::AddZoom { at } => editor.add_zoom(at, total).map(Some),
        EditOp::SuggestZooms => {
            let (_, zooms) = suggest_zooms(
                recording.samples,
                &editor.clips,
                &editor.zooms,
                &editor.zoom_motion,
                source,
            );
            editor.add_suggested_zooms(&zooms);
            Ok(None)
        }
        EditOp::MoveZoom { id, start } => editor.move_zoom(&id, start, total).map(|()| None),
        EditOp::ResizeZoom { id, edge, at } => editor.resize_zoom(&id, edge, at, total).map(|()| None),
        EditOp::SetZoomDepth { id, depth } => editor.set_zoom_depth(&id, depth).map(|()| None),
        EditOp::SetZoomMode { id, mode } => editor.set_zoom_mode(&id, mode).map(|()| None),
        EditOp::SetZoomFocus { id, focus } => editor.set_zoom_focus(&id, focus).map(|()| None),
        EditOp::DeleteZoom { id } => found(editor.delete_zoom(&id)),
        EditOp::ClearZooms => {
            editor.clear_zooms();
            Ok(None)
        }
        EditOp::AddSpeed { at } => editor.add_speed(at, total).map(Some),
        EditOp::MoveSpeed { id, start } => editor.move_speed(&id, start, total).map(|()| None),
        EditOp::ResizeSpeed { id, edge, at } => editor.resize_speed(&id, edge, at, total).map(|()| None),
        EditOp::SetSpeed { id, speed } => editor.set_speed(&id, speed).map(|()| None),
        EditOp::DeleteSpeed { id } => found(editor.delete_speed(&id)),
        EditOp::AddAnnotation { kind, content, at } => {
            editor.add_annotation(kind, &content, at, total).map(Some)
        }
        EditOp::MoveAnnotation { id, start, track } => {
            editor.move_annotation(&id, start, track, total).map(|()| None)
        }
        EditOp::ResizeAnnotation { id, edge, at } => {
            editor.resize_annotation(&id, edge, at, total).map(|()| None)
        }
        EditOp::SetAnnotation { id, values } => set_annotation(editor, &id, values).map(|()| None),
        EditOp::OrderAnnotation { id, front } => found(editor.order_annotation(&id, front)),
        EditOp::DeleteAnnotation { id } => found(editor.delete_annotation(&id)),
        EditOp::AddAudio { path, length, at } => editor.add_audio(&path, length, at, total).map(Some),
        EditOp::MoveAudio { id, start, track } => editor.move_audio(&id, start, track, total).map(|()| None),
        EditOp::ResizeAudio { id, edge, at } => editor.resize_audio(&id, edge, at, total).map(|()| None),
        EditOp::SetAudioLevel {
            id,
            volume,
            normalize,
        } => found(editor.set_audio_level(&id, volume, normalize)),
        EditOp::DeleteAudio { id } => found(editor.delete_audio(&id)),
        EditOp::AddCaption { start, end, text } => Ok(Some(editor.add_caption(start, end, &text))),
        EditOp::SetCaptionText { id, text } => found(editor.set_caption_text(&id, &text)),
        EditOp::RetimeCaption { id, start, end } => found(editor.retime_caption(&id, start, end)),
        EditOp::SplitCaption { id, at } => Ok(editor.split_caption(&id, at)),
        EditOp::MergeCaption { id } => settled(editor.merge_caption_with_next(&id)),
        EditOp::DeleteCaption { id } => found(editor.delete_caption(&id)),
        EditOp::SetLook { values } => set_look(editor, values).map(|()| None),
    }
}

/// The text that says why no zoom was suggested.
fn suggest_notice(status: SuggestStatus) -> Option<&'static str> {
    // One text per reason
    match status {
        SuggestStatus::Ok => None,
        SuggestStatus::NoTelemetry => Some("studio-zoom-no-telemetry"),
        SuggestStatus::NoInteractions => Some("studio-zoom-no-interactions"),
        SuggestStatus::NoSlots => Some("studio-zoom-no-slots"),
    }
}

/// The text that says why a change was refused.
fn refusal(error: PlaceError) -> &'static str {
    // One text per reason
    match error {
        PlaceError::NoSpace => "studio-edit-no-space",
        PlaceError::BadValue => "studio-edit-bad-value",
        PlaceError::Missing => "studio-edit-missing",
        PlaceError::NotAlike => "studio-merge-refused",
    }
}

/// Puts a changed project into the state. The step before it can be brought back; `joined` steps count as one.
pub(crate) fn commit(ctx: &mut Ctx, project: Project, joined: bool) -> Result<(), CommandError> {
    let env = ctx.read::<StudioEnv>()?.clone();
    let selection = ctx.read::<StudioState>()?.selection.clone();
    let mut history = env.history();
    // A project that was opened without steps begins with this one
    let steps = history.get_or_insert_with(|| History::new(&project.editor));
    steps.record(&project.editor, selection, joined);
    let steps = (steps.can_undo(), steps.can_redo());
    drop(history);
    put(ctx, &env, project, steps)
}

/// Shows the project as it is now.
fn put(
    ctx: &mut Ctx,
    env: &StudioEnv,
    project: Project,
    (can_undo, can_redo): (bool, bool),
) -> Result<(), CommandError> {
    let duration = env.hub.update(&project.editor);
    // The window reads the length and the buttons from here
    ctx.write::<StudioState, _>(|s| {
        s.duration_ms = duration.unwrap_or(s.duration_ms);
        s.project = Some(Arc::new(project));
        (s.can_undo, s.can_redo) = (can_undo, can_redo);
    })?;
    // A named project is saved by itself
    plan_save(ctx)
}

/// Parameters of `studio.edit`.
#[derive(Deserialize, Serialize)]
pub struct EditParams {
    /// The change.
    #[serde(flatten)]
    pub op: EditOp,
    /// It goes on with the change before, as every step of a drag does; one undo takes both back.
    #[serde(default)]
    pub joined: bool,
}

/// What `studio.edit` answers.
#[derive(Serialize)]
pub struct EditAnswer {
    /// The name of the new block.
    pub id: Option<String>,
    /// The key of the text that says why nothing changed.
    pub refused: Option<&'static str>,
}

/// Changes the open project.
pub struct Edit;

impl Command for Edit {
    const ID: &'static str = "studio.edit";
    type Params = EditParams;
    type Output = EditAnswer;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.edit")
    }

    fn run(ctx: &mut Ctx, p: EditParams) -> Result<EditAnswer, CommandError> {
        let mut new = None;
        let mut found = None;
        let added = added_kind(&p.op);
        let changed = change(ctx, p.joined, |editor, recording, _| {
            // Suggestions that found nothing say why
            if matches!(p.op, EditOp::SuggestZooms) {
                let (samples, source) = (recording.samples, recording.duration_ms);
                found =
                    Some(suggest_zooms(samples, &editor.clips, &editor.zooms, &editor.zoom_motion, source).0);
            }
            new = apply(editor, p.op, recording)?;
            // A new block is selected, so that its inspector shows
            Ok(added.zip(new.clone()).map(|(kind, id)| select_one(kind, id)))
        })?;
        let empty = found.and_then(suggest_notice);
        // Nothing was refused, but nothing was found either
        if let Some(empty) = empty {
            ctx.write::<StudioState, _>(|s| s.say(empty))?;
        }
        Ok(EditAnswer {
            id: new,
            refused: changed.or(empty),
        })
    }
}

/// Changes the open project as one step of the history and answers why it was refused. `run` gets the project, the recording and what
/// is selected; it answers what is selected from now on, or `None` to leave that. A refused change leaves the project as it is.
pub(crate) fn change(
    ctx: &mut Ctx,
    joined: bool,
    run: impl FnOnce(&mut Editor, &Recording<'_>, &Selection) -> Result<Option<Selection>, PlaceError>,
) -> Result<Option<&'static str>, CommandError> {
    // The change is made on a copy
    let env = ctx.read::<StudioEnv>()?.clone();
    let state = ctx.read::<StudioState>()?;
    // Nothing to change
    let (Some(project), Some((duration, samples))) = (state.project.clone(), env.hub.recording()) else {
        // The window cannot ask for this
        return Err(CommandError::InvalidParams("no recording is open".to_owned()));
    };
    let mut project = project.as_ref().clone();
    let recording = Recording {
        duration_ms: duration,
        samples: &samples,
    };
    // A refusal leaves everything as it was
    let selection = match run(&mut project.editor, &recording, &state.selection) {
        Ok(selection) => selection,
        // The window says why
        Err(error) => {
            let why = refusal(error);
            ctx.write::<StudioState, _>(|s| s.say(why))?;
            // Not an error: the user can go on
            return Ok(Some(why));
        }
    };
    ctx.write::<StudioState, _>(|s| {
        s.notice = None;
        s.selection = selection.unwrap_or_else(|| s.selection.clone());
    })?;
    commit(ctx, project, joined)?;
    Ok(None)
}

/// Goes one step through the history.
fn travel(ctx: &mut Ctx, back: bool) -> Result<(), CommandError> {
    let env = ctx.read::<StudioEnv>()?.clone();
    // Nothing is open
    let Some(project) = ctx.read::<StudioState>()?.project.clone() else {
        return Ok(());
    };
    let mut project = project.as_ref().clone();
    let mut history = env.history();
    // No history before the first opening
    let Some(steps) = history.as_mut() else {
        // Nothing to go back to
        return Ok(());
    };
    // Undo or redo
    let selection = if back {
        steps.undo(&mut project.editor)
    } else {
        steps.redo(&mut project.editor)
    };
    let can = (steps.can_undo(), steps.can_redo());
    drop(history);
    // The first or the last step
    let Some(selection) = selection else {
        return Ok(());
    };
    ctx.write::<StudioState, _>(|s| s.selection = selection)?;
    put(ctx, &env, project, can)
}

/// Takes the last change of the timeline back.
pub struct Undo;

impl Command for Undo {
    const ID: &'static str = "studio.undo";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.undo")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        travel(ctx, true)
    }
}

/// Does again what was taken back.
pub struct Redo;

impl Command for Redo {
    const ID: &'static str = "studio.redo";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.redo")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        travel(ctx, false)
    }
}

/// Parameters of `studio.select`.
#[derive(Deserialize, Serialize)]
pub struct SelectParams {
    /// What is selected from now on.
    pub selection: Selection,
}

/// Selects blocks of the timeline.
pub struct Select;

impl Command for Select {
    const ID: &'static str = "studio.select";
    type Params = SelectParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.select")
    }

    fn run(ctx: &mut Ctx, p: SelectParams) -> Result<(), CommandError> {
        ctx.write::<StudioState, _>(|s| s.selection = p.selection)
    }
}

/// Parameters of `studio.pick`.
#[derive(Deserialize, Serialize)]
pub struct PickParams {
    /// The kind of block.
    pub kind: BlockKind,
    /// Its name.
    pub id: String,
    /// Keep the clips that are selected already.
    #[serde(default)]
    pub add: bool,
}

/// Selects one block of the timeline, or one more clip.
pub struct Pick;

impl Command for Pick {
    const ID: &'static str = "studio.pick";
    type Params = PickParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.pick")
    }

    fn run(ctx: &mut Ctx, p: PickParams) -> Result<(), CommandError> {
        ctx.write::<StudioState, _>(|s| s.selection = picked(&s.selection, p.kind, p.id, p.add))
    }
}

/// The selection after a click on a block.
fn picked(before: &Selection, kind: BlockKind, id: String, add: bool) -> Selection {
    // Only clips are selected together, because only they can be merged
    if let (true, BlockKind::Clip, Some(first)) = (add, kind, &before.clip) {
        let mut selection = before.clone();
        // A second click takes it out again
        if selection.more_clips.contains(&id) {
            selection.more_clips.retain(|one| *one != id);
        } else if *first != id {
            selection.more_clips.push(id);
        }
        // The clip is one of several now
        return selection;
    }
    select_one(kind, id)
}

/// Exactly one block.
pub fn select_one(kind: BlockKind, id: String) -> Selection {
    let mut selection = Selection::default();
    // Each kind has a place of its own
    let place = match kind {
        BlockKind::Clip => &mut selection.clip,
        BlockKind::Zoom => &mut selection.zoom,
        BlockKind::Speed => &mut selection.speed,
        BlockKind::Annotation => &mut selection.annotation,
        BlockKind::Caption => &mut selection.caption,
        BlockKind::Audio => &mut selection.audio,
    };
    *place = Some(id);
    selection
}

/// The kind of the block that `op` adds.
pub(crate) fn added_kind(op: &EditOp) -> Option<BlockKind> {
    // Everything else changes blocks that are there
    if matches!(op, EditOp::AddZoom { .. }) {
        Some(BlockKind::Zoom)
    } else if matches!(op, EditOp::AddSpeed { .. }) {
        Some(BlockKind::Speed)
    } else if matches!(op, EditOp::AddAnnotation { .. }) {
        Some(BlockKind::Annotation)
    } else if matches!(op, EditOp::AddCaption { .. }) {
        Some(BlockKind::Caption)
    } else if matches!(op, EditOp::AddAudio { .. }) {
        Some(BlockKind::Audio)
    } else {
        None
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // Changes, history and selection
    ins.command::<Edit>()?;
    ins.command::<Undo>()?;
    ins.command::<Redo>()?;
    ins.command::<Select>()?;
    ins.command::<Pick>()
}
