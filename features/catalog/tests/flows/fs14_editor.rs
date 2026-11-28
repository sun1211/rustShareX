//! Capture → edit → continue: the annotate step waits for the editor, the session answers, the task goes on with the
//! edited picture (R6-04, F-ED-01). Everything runs through the real kernel, the tasks pipeline and the editor hub.

use crate::common::{PassThrough, app_editing, platform, shots, solid};
use std::path::Path;
use std::sync::Arc;
use sx_catalog::editor_tasks::EditorTasks;
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::origin::Origin;
use sx_feature_editor::EditorHub;
use sx_feature_editor::hub::SessionOutcome;
use sx_feature_tasks::{AwaitKind, TaskState, TasksState};
use sx_platform::fs::FileSystem;

/// The kernel with the editor hub and the bridge on it.
fn rig() -> (crate::common::App, EditorHub, EditorTasks, crate::common::Fakes) {
    // Set up, act, then check the result
    let (p, fakes) = platform();
    let hub = EditorHub::default();
    let app = app_editing(
        p,
        shots(F::ANNOTATE_IMAGE | F::SAVE_IMAGE_TO_FILE),
        Arc::new(PassThrough),
        Some(hub.clone()),
    );
    let bridge = EditorTasks::new(hub.clone(), Arc::clone(&app.pipe));
    (app, hub, bridge, fakes)
}

/// The state of task 1.
fn state_of(app: &crate::common::App, task: u64) -> TaskState {
    let view = app.k.view();
    let tasks = view.get::<TasksState>().unwrap();
    tasks
        .queue
        .records
        .iter()
        .find(|r| r.id.0 == task)
        .map(|r| r.state)
        .unwrap()
}

/// Delivers the bridge's answers as the desktop does.
fn answer_all(app: &mut crate::common::App, bridge: &EditorTasks) {
    // Deliver each answer as the desktop does
    for params in bridge.answers() {
        app.k.dispatch_as(Origin::Ui, "tasks.answer", params).unwrap();
    }
    app.k.settle().unwrap();
}

/// Covers: [F-ED-01][FS-14-02] a capture with Annotate waits for the editor, then saves what the editor returns
#[test]
fn capture_edit_continue_saves_the_edited_picture() {
    let (mut app, hub, bridge, fakes) = rig();
    app.capture(1, solid(8, 8));
    // The task waits for the editor and nothing is saved yet
    assert_eq!(state_of(&app, 1), TaskState::AwaitingUser(AwaitKind::Editor));
    assert!(!fakes.fs.exists(Path::new("/shots/shot.png")));
    // The bridge opens exactly one session, holding the captured pixels, and does not open another on a second poll
    assert_eq!(bridge.open_waiting(&app.k.view()), 1);
    assert_eq!(bridge.open_waiting(&app.k.view()), 0);
    let session = hub.active().unwrap();
    assert_eq!(session.task, Some(1));
    assert_eq!(session.image.as_ref().map(|i| i.width()), Some(8));
    // The user finishes with a different picture
    let edited = sx_raster::RgbaImage::new(3, 2, vec![17; 3 * 2 * 4]).unwrap();
    hub.finish(session.id, SessionOutcome::Finished(edited));
    answer_all(&mut app, &bridge);
    // The task completed and the file on disk is the edited 3x2 picture
    assert_eq!(state_of(&app, 1), TaskState::Completed);
    let png = fakes.fs.read(Path::new("/shots/shot.png")).unwrap();
    // A PNG states its size big-endian in the IHDR chunk
    assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 3);
    assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 2);
}

/// Covers: [F-ED-01][FS-14-02] closing the editor stops the task and nothing is saved
#[test]
fn cancelling_the_editor_stops_the_task_without_a_file() {
    let (mut app, hub, bridge, fakes) = rig();
    app.capture(1, solid(8, 8));
    bridge.open_waiting(&app.k.view());
    let id = hub.active().unwrap().id;
    hub.finish(id, SessionOutcome::Cancelled);
    answer_all(&mut app, &bridge);
    // The task ended by a stop and the file system holds no picture
    assert_eq!(state_of(&app, 1), TaskState::Stopped);
    assert!(!fakes.fs.exists(Path::new("/shots/shot.png")));
}
