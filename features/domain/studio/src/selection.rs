//! What the keys do with the selected blocks: remove, copy, paste, merge and step through the annotations.
//!
//! Original: none (deviation X19, plan v8 U-33 and U-35).

use crate::commands::{NoParams, StudioState};
use crate::edit::{EditOp, apply, change};
use serde::{Deserialize, Serialize};
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, InstallError, Installer};
use sx_studio_model::{Editor, PlaceError, Selection, timeline_duration};

/// Whether a key belongs to the editor: not while a text field has the keyboard, nor while an input method puts a character together.
pub fn accepts_keys(typing: bool, composing: bool) -> bool {
    !typing && !composing
}

/// The changes that remove what is selected.
pub fn delete_ops(selection: &Selection) -> Vec<EditOp> {
    let block = |id: &Option<String>, op: fn(String) -> EditOp| id.clone().map(op);
    let one = [
        block(&selection.annotation, |id| EditOp::DeleteAnnotation { id }),
        block(&selection.zoom, |id| EditOp::DeleteZoom { id }),
        block(&selection.speed, |id| EditOp::DeleteSpeed { id }),
        block(&selection.caption, |id| EditOp::DeleteCaption { id }),
        block(&selection.audio, |id| EditOp::DeleteAudio { id }),
        block(&selection.clip, |id| EditOp::DeleteClip { id }),
    ];
    let more = selection.more_clips.iter().cloned();
    one.into_iter()
        .flatten()
        .chain(more.map(|id| EditOp::DeleteClip { id }))
        .collect()
}

/// The annotation after `selected` among those shown at `at`, from the back to the front; the first one after the last.
pub fn next_annotation(editor: &Editor, selected: Option<&str>, at: i64, back: bool) -> Option<String> {
    let shown = editor.annotations.iter();
    let mut shown: Vec<_> = shown
        .filter(|one| one.start_ms <= at && at < one.end_ms)
        .collect();
    shown.sort_by_key(|one| one.z_index);
    // Backwards is forwards through the reversed list
    if back {
        shown.reverse();
    }
    let place = shown.iter().position(|one| Some(one.id.as_str()) == selected);
    let next = place.map_or(0, |place| place + 1);
    shown
        .get(next)
        .or_else(|| shown.first())
        .map(|one| one.id.clone())
}

/// Removes what is selected.
pub struct DeleteSelected;

impl Command for DeleteSelected {
    const ID: &'static str = "studio.delete_selected";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.delete_selected")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let ops = delete_ops(&ctx.read::<StudioState>()?.selection);
        // Nothing is selected
        if ops.is_empty() {
            return Ok(());
        }
        change(ctx, false, |editor, recording, _| {
            // One step of the history for all of them
            for op in ops {
                apply(editor, op, recording)?;
            }
            Ok(Some(Selection::default()))
        })
        .map(|_| ())
    }
}

/// Keeps a copy of the selected block.
pub struct Copy;

impl Command for Copy {
    const ID: &'static str = "studio.copy";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.copy")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let state = ctx.read::<StudioState>()?;
        let project = state.project.as_ref();
        let copied = project.and_then(|project| project.editor.copy_of(&state.selection));
        // A selection that cannot be copied leaves the older copy
        if let Some(copied) = copied {
            ctx.write::<StudioState, _>(|s| s.copied = Some(copied))?;
        }
        Ok(())
    }
}

/// Parameters of the commands that need a place.
#[derive(Deserialize, Serialize)]
pub struct PlaceParams {
    /// The time on the timeline.
    pub at: i64,
}

/// Puts the copy at a place of the timeline.
pub struct Paste;

impl Command for Paste {
    const ID: &'static str = "studio.paste";
    type Params = PlaceParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.paste")
    }

    fn run(ctx: &mut Ctx, p: PlaceParams) -> Result<(), CommandError> {
        // Nothing was copied
        let Some(copied) = ctx.read::<StudioState>()?.copied.clone() else {
            return Ok(());
        };
        change(ctx, false, |editor, recording, _| {
            let total = timeline_duration(&editor.clips, recording.duration_ms);
            editor.insert_copy(&copied, p.at, total).map(Some)
        })
        .map(|_| ())
    }
}

/// Puts a copy of the selected block behind it.
pub struct Duplicate;

impl Command for Duplicate {
    const ID: &'static str = "studio.duplicate";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.duplicate")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        change(ctx, false, |editor, recording, selection| {
            // Nothing that can be copied
            let Some(copied) = editor.copy_of(selection) else {
                return Ok(None);
            };
            let total = timeline_duration(&editor.clips, recording.duration_ms);
            editor.insert_copy(&copied, copied.end_ms(), total).map(Some)
        })
        .map(|_| ())
    }
}

/// Makes one clip of the selected ones.
pub struct MergeSelected;

impl Command for MergeSelected {
    const ID: &'static str = "studio.merge_selected";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.merge_selected")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        change(ctx, false, |editor, _, selection| {
            let ids: Vec<&str> = selection
                .clip
                .iter()
                .chain(&selection.more_clips)
                .map(String::as_str)
                .collect();
            let merged = editor.merge_clips(&ids);
            // The first one of them stays and is selected
            let clips = editor.clips.iter();
            let left = clips.map(|clip| &clip.id).find(|id| ids.contains(&id.as_str()));
            let clip = left.cloned();
            merged
                .then_some(Some(Selection {
                    clip,
                    ..Selection::default()
                }))
                .ok_or(PlaceError::NotAlike)
        })
        .map(|_| ())
    }
}

/// Parameters of `studio.cycle`.
#[derive(Deserialize, Serialize)]
pub struct CycleParams {
    /// The time on the timeline.
    pub at: i64,
    /// Backwards.
    #[serde(default)]
    pub back: bool,
}

/// Selects the next annotation that is shown at a time.
pub struct Cycle;

impl Command for Cycle {
    const ID: &'static str = "studio.cycle";
    type Params = CycleParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.cycle")
    }

    fn run(ctx: &mut Ctx, p: CycleParams) -> Result<(), CommandError> {
        let state = ctx.read::<StudioState>()?;
        // Nothing is open
        let Some(project) = &state.project else {
            return Ok(());
        };
        let selected = state.selection.annotation.as_deref();
        let next = next_annotation(&project.editor, selected, p.at, p.back);
        // No annotation is shown here: the selection stays
        let Some(next) = next else {
            return Ok(());
        };
        ctx.write::<StudioState, _>(|s| {
            s.selection = Selection {
                annotation: Some(next),
                ..Selection::default()
            };
        })
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // One command per key
    ins.command::<DeleteSelected>()?;
    ins.command::<Copy>()?;
    ins.command::<Paste>()?;
    ins.command::<Duplicate>()?;
    ins.command::<MergeSelected>()?;
    ins.command::<Cycle>()
}
