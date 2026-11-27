//! After a capture: save first, then clipboard and history (I16, the persist-before-risk path).

use crate::common::{app_on, platform, shots, solid};
use serde_json::json;
use std::path::Path;
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::origin::Origin;
use sx_platform::fs::FileSystem;
use sx_platform::history_db::HistoryFilter;

/// Covers: [FS-06-06]
#[test]
fn image_task_saves_first_and_appends_history() {
    let (p, fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    // History keeps finished tasks only when asked to (the setting `HistorySaveTasks`)
    app.k
        .dispatch_as(Origin::Ui, "tasks.configure", json!({ "historySaveTasks": true }))
        .unwrap();
    app.capture(1, solid(8, 8));
    // Persist-before-risk: the PNG is on the fake disk
    let png = fakes.fs.read(Path::new("/shots/shot.png")).unwrap();
    assert_eq!(png[..8], [137, 80, 78, 71, 13, 10, 26, 10]);
    // Cross-feature: tasks dispatched history.record and the history database has the row
    let rows = app.k.platform().history.query(&HistoryFilter::default()).unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].item.file_name, "shot.png");
    assert_eq!(rows[0].item.file_path, "/shots/shot.png");
}

/// Covers: [FS-06-09]
#[test]
fn the_flags_decide_what_happens_after_the_save() {
    let (p, fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE | F::COPY_IMAGE_TO_CLIPBOARD));
    app.capture(1, solid(8, 8));
    // The file is saved and the clipboard holds the same picture
    assert!(fakes.fs.exists(Path::new("/shots/shot.png")));
    let image = app.k.platform().clipboard.read_image().unwrap();
    assert!(image.is_some(), "the clipboard has no image");
    // A task that did not ask for history leaves the history empty
    let rows = app.k.platform().history.query(&HistoryFilter::default()).unwrap();
    assert!(rows.is_empty(), "{rows:?}");
}
