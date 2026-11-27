//! Tasks complete → history append → filter → delete, through the commands the history window uses.

use crate::common::{app_on, platform, shots, solid};
use serde_json::json;
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::origin::Origin;
use sx_platform::history_db::HistoryFilter;

/// Covers: [FS-17-07]
#[test]
fn finished_tasks_are_listed_newest_first() {
    let (p, _fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    app.k
        .dispatch_as(Origin::Ui, "tasks.configure", json!({ "historySaveTasks": true }))
        .unwrap();
    app.capture(1, solid(8, 8));
    app.capture(2, solid(8, 8));
    let rows = app.k.platform().history.query(&HistoryFilter::default()).unwrap();
    // Two rows, the later task first
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows[0].id > rows[1].id);
}

/// Covers: [FS-17-09][FS-17-10]
#[test]
fn a_deleted_row_leaves_the_database() {
    let (p, _fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    app.k
        .dispatch_as(Origin::Ui, "tasks.configure", json!({ "historySaveTasks": true }))
        .unwrap();
    app.capture(1, solid(8, 8));
    let id = app.k.platform().history.query(&HistoryFilter::default()).unwrap()[0].id;
    app.k
        .dispatch_as(Origin::Ui, "history.delete", json!({ "ids": [id] }))
        .unwrap();
    app.k.settle().unwrap();
    // The row is gone from the database
    assert!(
        app.k
            .platform()
            .history
            .query(&HistoryFilter::default())
            .unwrap()
            .is_empty()
    );
}
