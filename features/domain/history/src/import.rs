//! Folder import planning. Original: `HistoryForm` "Import folder" (`ImportFolder`). Ported from: `$TS packages/core/
//! src/features/history/history-service.ts` (`planFolderImport`).

use std::collections::HashSet;
use sx_platform::history_db::HistoryItem;

/// Picture extensions (`FileHelpers.ImageFileExtensions`).
const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "gif", "bmp", "ico"];
/// Text extensions (`FileHelpers.TextFileExtensions`).
const TEXT_EXTENSIONS: &[&str] = &[
    "txt", "log", "nfo", "c", "cpp", "cc", "cxx", "h", "hpp", "hxx", "cs", "vb", "html", "htm", "xhtml",
    "xht", "xml", "css", "js", "php", "bat", "java", "lua", "py", "pl", "cfg", "ini", "dart", "go", "gohtml",
];

/// A file found in the folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportFile {
    /// Full path.
    pub path: String,
    /// File name.
    pub name: String,
    /// Last write time, milliseconds since the epoch.
    pub modified_ms: u64,
}

/// Lowercase extension of a file name.
fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default()
}

/// The rows to add: images only when asked, known paths skipped (any case), oldest write time first.
pub fn plan_folder_import(
    files: &[ImportFile],
    known: &HashSet<String>,
    only_images: bool,
) -> Vec<HistoryItem> {
    // Paths compare case-insensitively, as on the original's platform.
    let known: HashSet<String> = known.iter().map(|p| p.to_lowercase()).collect();
    let mut chosen: Vec<&ImportFile> = files
        .iter()
        .filter(|f| {
            let ext = extension(&f.name);
            // Images only drops everything else.
            if only_images && !IMAGE_EXTENSIONS.contains(&ext.as_str()) {
                return false;
            }
            // A file already in history is not added again.
            !known.contains(&f.path.to_lowercase())
        })
        .collect();
    // Stable sort: equal write times keep the listing order.
    chosen.sort_by_key(|f| f.modified_ms);
    chosen
        .into_iter()
        .map(|f| {
            let ext = extension(&f.name);
            HistoryItem {
                file_name: f.name.clone(),
                file_path: f.path.clone(),
                date_time: iso_from_ms(f.modified_ms),
                // The extension decides the stored kind.
                item_type: if IMAGE_EXTENSIONS.contains(&ext.as_str()) {
                    "Image"
                } else if TEXT_EXTENSIONS.contains(&ext.as_str()) {
                    "Text"
                } else {
                    "File"
                }
                .to_owned(),
                ..HistoryItem::default()
            }
        })
        .collect()
}

/// `YYYY-MM-DDTHH:MM:SS.mmmZ` of epoch milliseconds (UTC).
pub fn iso_from_ms(ms: u64) -> String {
    // Whole days since the epoch and the milliseconds left in the day.
    let days = i64::try_from(ms / 86_400_000).unwrap_or(0);
    let rest = ms % 86_400_000;
    // Civil date from the day number (proleptic Gregorian), counting years from March.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    // Shifted months 10 and 11 are January and February, which belong to the next civil year.
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000
    )
}
