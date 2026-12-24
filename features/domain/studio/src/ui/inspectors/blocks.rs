//! The inspectors of the blocks on the timeline.

use super::{
    InspectorState, edit, is_dragging, render_action, render_controls, render_names, render_slider,
    render_switch,
};
use crate::controls::{ANNOTATION, Control, ControlKind, MOTION, Need, get_patch};
use crate::edit::EditOp;
use crate::ui::{Look, StudioCmd};
use egui::{RichText, Ui};
use serde_json::{Value, json};
use sx_studio_model::{
    Annotation, AnnotationKind, AudioRegion, CaptionCue, Clip, Editor, Project, SPEEDS, Selection,
    SpeedRegion, ZOOM_SCALES, ZoomMode, ZoomRegion,
};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::{ButtonVariant, TextAreaSpec, field, text_area_short};

/// Height of a text that is written here.
const TEXT: f32 = 72.0;

/// The block whose controls are shown.
pub(super) enum Chosen {
    Clip(Clip),
    /// Several clips.
    Clips,
    Zoom(ZoomRegion),
    Speed(SpeedRegion),
    Annotation(Box<Annotation>),
    Caption(CaptionCue),
    Audio(AudioRegion),
}

impl Chosen {
    /// The key of its name.
    pub(super) fn title(&self) -> &'static str {
        // As on the timeline
        match self {
            Self::Clip(_) => "studio-block-clip",
            Self::Clips => "studio-timeline-clips",
            Self::Zoom(_) => "studio-block-zoom",
            Self::Speed(_) => "studio-block-speed",
            Self::Annotation(item) => get_kind(item.kind),
            Self::Caption(_) => "studio-block-caption",
            Self::Audio(_) => "studio-block-audio",
        }
    }
}

/// The key of the name of an annotation.
fn get_kind(kind: AnnotationKind) -> &'static str {
    // One name per kind
    match kind {
        AnnotationKind::Text => "studio-block-text",
        AnnotationKind::Image => "studio-block-image",
        AnnotationKind::Figure => "studio-block-arrow",
        AnnotationKind::Blur => "studio-block-blur",
    }
}

/// What is selected; nothing when the selected block is gone.
pub(super) fn get_block(editor: &Editor, selection: &Selection) -> Option<Chosen> {
    let is = |id: &str, chosen: &Option<String>| chosen.as_deref() == Some(id);
    // Two clips have something else to offer than one
    if !selection.more_clips.is_empty() {
        return Some(Chosen::Clips);
    }
    let annotation = editor
        .annotations
        .iter()
        .find(|one| is(&one.id, &selection.annotation));
    let zoom = editor.zooms.iter().find(|one| is(&one.id, &selection.zoom));
    let speed = editor.speeds.iter().find(|one| is(&one.id, &selection.speed));
    let caption = editor.captions.iter().find(|one| is(&one.id, &selection.caption));
    let sound = editor.audio.iter().find(|one| is(&one.id, &selection.audio));
    let clip = editor.clips.iter().find(|one| is(&one.id, &selection.clip));
    annotation
        .map(|one| Chosen::Annotation(Box::new(one.clone())))
        .or_else(|| zoom.cloned().map(Chosen::Zoom))
        .or_else(|| speed.cloned().map(Chosen::Speed))
        .or_else(|| caption.cloned().map(Chosen::Caption))
        .or_else(|| sound.cloned().map(Chosen::Audio))
        .or_else(|| clip.cloned().map(Chosen::Clip))
}

/// A control that is always there and has no place in the stored look.
const fn own(id: &'static str, text: &'static str, kind: ControlKind) -> Control {
    Control {
        id,
        text,
        path: "",
        kind,
        advanced: false,
        need: Need::Always,
    }
}

const SPEED: Control = own(
    "s-stu-clip-speed",
    "studio-block-speed",
    ControlKind::Slider(0.25, 4.0, 0.25, "×"),
);
const MUTE: Control = own("s-stu-clip-mute", "studio-clip-mute", ControlKind::Switch);
const VOLUME: ControlKind = ControlKind::Slider(0.0, 1.0, 0.01, "");
const AUDIO_VOLUME: Control = own("s-stu-audio-volume", "studio-volume", VOLUME);
const AUDIO_NORMALIZE: Control = own("s-stu-audio-normalize", "studio-normalize", ControlKind::Switch);
const FOCUS_X: Control = own("s-stu-zoom-x", "studio-place-x", VOLUME);
const FOCUS_Y: Control = own("s-stu-zoom-y", "studio-place-y", VOLUME);

/// The ids and names of the two tracks that a recording has.
const TRACKS: [(&str, Control, Control); 3] = [
    (
        "system",
        own("s-stu-clip-system", "studio-track-system", VOLUME),
        own(
            "s-stu-clip-system-normalize",
            "studio-normalize",
            ControlKind::Switch,
        ),
    ),
    (
        "mic",
        own("s-stu-clip-mic", "studio-track-mic", VOLUME),
        own(
            "s-stu-clip-mic-normalize",
            "studio-normalize",
            ControlKind::Switch,
        ),
    ),
    (
        "mixed",
        own("s-stu-clip-mixed", "studio-track-mixed", VOLUME),
        own(
            "s-stu-clip-mixed-normalize",
            "studio-normalize",
            ControlKind::Switch,
        ),
    ),
];

/// Removing the block is the last control of every inspector.
fn render_delete(ui: &mut Ui, look: &Look<'_>, out: &mut Vec<StudioCmd>) {
    // The same command as the Delete key
    if render_action(
        ui,
        look,
        "s-stu-delete",
        "studio-delete",
        Icon::Trash2,
        ButtonVariant::Danger,
    ) {
        out.push(StudioCmd::new("studio.delete_selected", json!({})));
    }
}

/// How the tracks of the recording sound in one clip.
fn render_tracks(
    ui: &mut Ui,
    look: &Look<'_>,
    (editor, id): (&Editor, &str),
    tracks: &[String],
    out: &mut Vec<StudioCmd>,
) {
    let joined = is_dragging(ui);
    // The tracks this recording has
    for (track, volume, normalize) in TRACKS
        .iter()
        .filter(|(track, ..)| tracks.iter().any(|one| one == track))
    {
        let now = editor.source_audio(id, track);
        let loud = render_slider(ui, look, volume, &json!(now.volume)).and_then(|value| value.as_f64());
        let even =
            render_switch(ui, look, normalize, &json!(now.normalize)).and_then(|value| value.as_bool());
        let op = (loud.is_some() || even.is_some()).then(|| EditOp::SetSourceAudio {
            id: Some(id.to_owned()),
            track: (*track).to_owned(),
            volume: loud.unwrap_or(now.volume),
            normalize: even.unwrap_or(now.normalize),
        });
        out.extend(op.map(|op| edit(&op, joined)));
    }
}

/// One clip.
fn render_clip(
    ui: &mut Ui,
    look: &Look<'_>,
    clip: &Clip,
    project: (&Editor, &[String]),
    out: &mut Vec<StudioCmd>,
) {
    let id = clip.id.clone();
    let joined = is_dragging(ui);
    let speed = render_slider(ui, look, &SPEED, &json!(clip.speed)).and_then(|value| value.as_f64());
    let set = |speed| {
        edit(
            &EditOp::SetClipSpeed {
                id: id.clone(),
                speed,
            },
            joined,
        )
    };
    out.extend(speed.map(set));
    // Silence is one step of the history
    let muted = render_switch(ui, look, &MUTE, &json!(clip.muted)).and_then(|value| value.as_bool());
    out.extend(muted.map(|muted| {
        edit(
            &EditOp::MuteClip {
                id: id.clone(),
                muted,
            },
            false,
        )
    }));
    let (editor, tracks) = project;
    render_tracks(ui, look, (editor, &clip.id), tracks, out);
    // A silent clip has nothing to separate
    if !tracks.is_empty() && !clip.muted {
        render_separate(ui, look, &clip.id, out);
    }
}

/// Takes the sound out of a clip into a block of its own.
fn render_separate(ui: &mut Ui, look: &Look<'_>, id: &str, out: &mut Vec<StudioCmd>) {
    // A job writes the sound
    if render_action(
        ui,
        look,
        "s-stu-clip-separate",
        "studio-clip-separate",
        Icon::Volume2,
        ButtonVariant::Default,
    ) {
        out.push(StudioCmd::new("studio.separate_audio", json!({ "id": id })));
    }
}

/// Several clips can be made one.
fn render_clips(ui: &mut Ui, look: &Look<'_>, out: &mut Vec<StudioCmd>) {
    // The command says why when they cannot
    if render_action(
        ui,
        look,
        "s-stu-merge",
        "studio-merge",
        Icon::Combine,
        ButtonVariant::Default,
    ) {
        out.push(StudioCmd::new("studio.merge_selected", json!({})));
    }
}

/// How near the camera goes and where it looks; below, how it moves in every zoom of the project.
fn render_zoom(
    ui: &mut Ui,
    look: &Look<'_>,
    zoom: &ZoomRegion,
    inspector: &InspectorState,
    out: &mut Vec<StudioCmd>,
) {
    let id = zoom.id.clone();
    let scales: Vec<String> = ZOOM_SCALES.iter().map(|scale| format!("{scale}×")).collect();
    let now = usize::from(zoom.depth).checked_sub(1);
    let depth = render_names(
        ui,
        look,
        "s-stu-zoom-depth",
        &look.i18n.tr("studio-zoom-depth"),
        &scales,
        now,
    );
    let depth = depth.and_then(|index| u8::try_from(index + 1).ok());
    out.extend(depth.map(|depth| {
        edit(
            &EditOp::SetZoomDepth {
                id: id.clone(),
                depth,
            },
            false,
        )
    }));
    let modes = [ZoomMode::Auto, ZoomMode::Manual];
    let names = ["studio-zoom-auto", "studio-zoom-manual"].map(|key| look.i18n.tr(key));
    let now = modes
        .iter()
        .position(|mode| *mode == zoom.mode.unwrap_or(ZoomMode::Auto));
    let mode = render_names(
        ui,
        look,
        "s-stu-zoom-mode",
        &look.i18n.tr("studio-zoom-mode"),
        &names,
        now,
    );
    let mode = mode.and_then(|index| modes.get(index).copied());
    out.extend(mode.map(|mode| edit(&EditOp::SetZoomMode { id: id.clone(), mode }, false)));
    // An automatic zoom follows the cursor
    if zoom.mode == Some(ZoomMode::Manual) {
        render_focus(ui, look, zoom, out);
    }
    // Everything below is not about this one block
    if render_action(
        ui,
        look,
        "s-stu-zoom-clear",
        "studio-zoom-clear",
        Icon::Eraser,
        ButtonVariant::Default,
    ) {
        out.push(edit(&EditOp::ClearZooms, false));
    }
    ui.label(RichText::new(look.i18n.tr("studio-zoom-all")).strong());
    let joined = is_dragging(ui);
    let changed = render_controls(ui, look, MOTION, &inspector.values, inspector.advanced);
    out.extend(changed.map(|values| super::set_look(values, joined)));
}

/// Where a zoom looks.
fn render_focus(ui: &mut Ui, look: &Look<'_>, zoom: &ZoomRegion, out: &mut Vec<StudioCmd>) {
    let joined = is_dragging(ui);
    let mut focus = zoom.focus;
    let x = render_slider(ui, look, &FOCUS_X, &json!(focus.cx)).and_then(|value| value.as_f64());
    let y = render_slider(ui, look, &FOCUS_Y, &json!(focus.cy)).and_then(|value| value.as_f64());
    // Both numbers go into one change
    let changed = x.is_some() || y.is_some();
    focus.cx = x.unwrap_or(focus.cx);
    focus.cy = y.unwrap_or(focus.cy);
    let op = EditOp::SetZoomFocus {
        id: zoom.id.clone(),
        focus,
    };
    out.extend(changed.then(|| edit(&op, joined)));
}

/// The speed of a region.
fn render_speed(ui: &mut Ui, look: &Look<'_>, region: &SpeedRegion, out: &mut Vec<StudioCmd>) {
    let names: Vec<String> = SPEEDS.iter().map(|speed| format!("{speed}×")).collect();
    let now = SPEEDS.iter().position(|speed| *speed == region.speed);
    let picked = render_names(
        ui,
        look,
        "s-stu-speed",
        &look.i18n.tr("studio-block-speed"),
        &names,
        now,
    );
    // The numbers of the list are the only ones allowed
    let speed = picked.and_then(|index| SPEEDS.get(index).copied());
    let id = region.id.clone();
    out.extend(speed.map(|speed| edit(&EditOp::SetSpeed { id, speed }, false)));
}

/// A text that is changed while it is written; all of it is one step of the history.
fn render_text(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, key): (&str, &str),
    text: &str,
    inspector: &mut InspectorState,
) -> Option<(String, bool)> {
    let mut written = inspector.text_of(id, text);
    let label = look.i18n.tr(key);
    let hint = look.i18n.tr("studio-text-hint");
    let response = field(ui, look.theme, &label, None, |ui| {
        let spec = TextAreaSpec {
            id,
            label: &label,
            hint: &hint,
            rows: 3,
            read_only: false,
            mono: false,
            enabled: true,
            width: ui.available_width(),
        };
        text_area_short(ui, look.theme, &spec, TEXT, &mut written)
    });
    // Writing on is the same step
    let joined = inspector.keep_text(id, &response, &written);
    response.changed().then_some((written, joined))
}

/// The words of a text.
fn render_words(
    ui: &mut Ui,
    look: &Look<'_>,
    item: &Annotation,
    inspector: &mut InspectorState,
    out: &mut Vec<StudioCmd>,
) {
    let ids = ("s-stu-text", "studio-block-text");
    let text = render_text(ui, look, ids, &item.content, inspector);
    // One change of the annotation, joined while it is written
    out.extend(text.map(|(text, joined)| {
        let (id, values) = (item.id.clone(), get_patch("content", json!(text)));
        edit(&EditOp::SetAnnotation { id, values }, joined)
    }));
}

/// The text, the picture or the arrow, its look and its place.
fn render_annotation(
    ui: &mut Ui,
    look: &Look<'_>,
    item: &Annotation,
    inspector: &mut InspectorState,
    out: &mut Vec<StudioCmd>,
) {
    let set = |values, joined| {
        let id = item.id.clone();
        edit(&EditOp::SetAnnotation { id, values }, joined)
    };
    // The words of a text go with its other values
    if item.kind == AnnotationKind::Text {
        render_words(ui, look, item, inspector, out);
    }
    let values = serde_json::to_value(item).unwrap_or(Value::Null);
    let joined = is_dragging(ui);
    let changed = render_controls(ui, look, ANNOTATION, &values, true);
    out.extend(changed.map(|values| set(values, joined)));
    // In front of or behind the others
    for (id, key, icon, front) in [
        ("s-stu-front", "studio-front", Icon::BringToFront, true),
        ("s-stu-back", "studio-back", Icon::SendToBack, false),
    ] {
        let asked = render_action(ui, look, id, key, icon, ButtonVariant::Default);
        let op = EditOp::OrderAnnotation {
            id: item.id.clone(),
            front,
        };
        out.extend(asked.then(|| edit(&op, false)));
    }
}

/// The command that makes two captions of one, in the middle of its time.
fn get_caption_split(cue: &CaptionCue) -> StudioCmd {
    let (id, at) = (cue.id.clone(), i64::midpoint(cue.start_ms, cue.end_ms));
    edit(&EditOp::SplitCaption { id, at }, false)
}

/// The words of a caption, and one caption made of two or two of one.
fn render_caption(
    ui: &mut Ui,
    look: &Look<'_>,
    cue: &CaptionCue,
    inspector: &mut InspectorState,
    out: &mut Vec<StudioCmd>,
) {
    let id = cue.id.clone();
    let text = render_text(
        ui,
        look,
        ("s-stu-caption", "studio-block-caption"),
        &cue.text,
        inspector,
    );
    let set = |(text, joined)| edit(&EditOp::SetCaptionText { id: id.clone(), text }, joined);
    out.extend(text.map(set));
    // In the middle of its time; the model picks the nearest gap between two words
    if render_action(
        ui,
        look,
        "s-stu-caption-split",
        "studio-split",
        Icon::Scissors,
        ButtonVariant::Default,
    ) {
        out.push(get_caption_split(cue));
    }
    // The next one goes on with this one
    if render_action(
        ui,
        look,
        "s-stu-caption-merge",
        "studio-caption-merge",
        Icon::Combine,
        ButtonVariant::Default,
    ) {
        out.push(edit(&EditOp::MergeCaption { id }, false));
    }
}

/// How loud a sound is.
fn render_audio(ui: &mut Ui, look: &Look<'_>, sound: &AudioRegion, out: &mut Vec<StudioCmd>) {
    // Moving the slider is one step
    let joined = is_dragging(ui);
    let volume =
        render_slider(ui, look, &AUDIO_VOLUME, &json!(sound.volume)).and_then(|value| value.as_f64());
    let normalize =
        render_switch(ui, look, &AUDIO_NORMALIZE, &json!(sound.normalize)).and_then(|value| value.as_bool());
    let op = EditOp::SetAudioLevel {
        id: sound.id.clone(),
        volume: volume.unwrap_or(sound.volume),
        normalize: normalize.unwrap_or(sound.normalize),
    };
    out.extend((volume.is_some() || normalize.is_some()).then(|| edit(&op, joined)));
}

/// The controls of the selected block.
pub(super) fn render_block(
    ui: &mut Ui,
    look: &Look<'_>,
    block: &Chosen,
    (project, tracks): (&Project, &[String]),
    inspector: &mut InspectorState,
    out: &mut Vec<StudioCmd>,
) {
    // One helper per kind
    match block {
        Chosen::Clip(clip) => render_clip(ui, look, clip, (&project.editor, tracks), out),
        Chosen::Clips => render_clips(ui, look, out),
        Chosen::Zoom(zoom) => render_zoom(ui, look, zoom, inspector, out),
        Chosen::Speed(region) => render_speed(ui, look, region, out),
        Chosen::Annotation(item) => render_annotation(ui, look, item, inspector, out),
        Chosen::Caption(cue) => render_caption(ui, look, cue, inspector, out),
        Chosen::Audio(sound) => render_audio(ui, look, sound, out),
    }
    render_delete(ui, look, out);
}
