//! Legacy history readers (`History.json`, `History.xml`), SQLite row mapping, filters and the history window model.
//!
//! Original: `HistoryLib/Managers/*`, `HistoryLib/Models/*`. Ported from: `$TS packages/core/src/formats/history/` and
//! `features/history/`. No database access lives here (platform `HistoryDb`).
#![forbid(unsafe_code)]

mod error;
mod filter;
mod item;
mod json;
mod row;
mod view;
mod xml;

pub use error::HistoryError;
pub use filter::{HistoryFilter, filter_history};
pub use item::{FAVORITE_TAG, HistoryItem, HistoryRecord, Tags};
pub use json::{format_history_json_append, parse_history_json};
pub use row::{HISTORY_TABLE_SQL, HistoryRow, item_from_row, parse_round_trip_date, row_from_item};
pub use view::{
    DeleteSubject, HistoryFilterState, ImageHistoryOptions, OpenKind, PREVIEW_NEIGHBOURS, delete_subject,
    distinct_values, filter_from_state, history_type_icon, image_history_is_video,
    image_history_load_distance, image_history_open_kind, image_history_rows, image_history_visible_count,
    preview_neighbours, search_suggestions, tags_from_text, tags_to_text,
};
pub use xml::{format_history_xml_append, parse_history_xml};
