//! What a finished task tells the other features: the local end time and the `history.record` request.
//!
//! Original: `TaskHelpers`/`HistoryItem` creation in `TaskManager.TaskCompleted`. Ported from: `$TS` task-completion
//! hooks (history, recovery cleanup).

use crate::state::TaskFinished;
use serde_json::{Value, json};

/// Formats `ms` since the epoch plus a UTC offset as `YYYY-MM-DDTHH:MM:SS` local time.
pub fn iso_local(ms: u64, offset_minutes: i32) -> String {
    // Shift to local time; seconds, never negative before 1970.
    let secs = (ms / 1000) as i64 + i64::from(offset_minutes) * 60;
    let secs = secs.max(0);
    let days = secs / 86_400;
    let rem = secs % 86_400;
    // Civil date from a day count (days since 1970-01-01), Howard Hinnant's algorithm.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    // March-based months map back to January-based ones.
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// The params of `history.record` for a finished task; `window` is the title and process of the captured window.
pub fn history_params(
    e: &TaskFinished,
    save_tasks: bool,
    check_url: bool,
    window: Option<(String, String)>,
) -> Value {
    // A window capture stores its title and process as tags; any other capture has none
    let (window_title, process_name) = window.unzip();
    json!({
        "windowTitle": window_title,
        "processName": process_name,
        "fileName": e.file_name,
        "filePath": e.file_path,
        "dataType": e.data_type,
        "dateTime": e.date_time,
        "host": e.host,
        "url": e.url,
        "thumbnailUrl": e.thumbnail_url,
        "deletionUrl": e.deletion_url,
        "shortenedUrl": e.shortened_url,
        "completion": {
            "hasResult": e.url.is_some() || e.file_path.is_some(),
            "historySaveTasks": save_tasks,
            "historyCheckUrl": check_url,
            "hasUrl": e.url.as_deref().is_some_and(|u| !u.is_empty()),
        },
    })
}
