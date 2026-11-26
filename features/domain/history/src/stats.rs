//! The history statistics text. Original: `HistoryForm` statistics. Ported from: `$TS packages/core/src/features/
//! history/statistics.ts`.

use crate::rules::PROCESS_NAME_TAG;
use sx_history_format::parse_round_trip_date;
use sx_platform::history_db::HistoryItem;

/// Shown for a blank host, type or process.
const EMPTY: &str = "(empty)";

/// The extension after the last dot; `tar` before it is kept (`tar.gz`); no dot gives an empty text.
pub fn file_extension(name: &str) -> String {
    // No dot: no extension.
    let Some((stem, last)) = name.rsplit_once('.') else {
        return String::new();
    };
    // A double extension of a tar archive keeps both parts.
    match stem.rsplit_once('.') {
        Some((_, "tar")) => format!("tar.{last}"),
        Some(_) | None => last.to_owned(),
    }
}

/// Counts values, most frequent first; equal counts keep the order of first appearance.
fn count_by(values: impl Iterator<Item = String>) -> Vec<(String, usize)> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    // One pass over the values keeps first-seen order.
    for value in values {
        // Count into an existing entry or start a new one at the end.
        match counts.iter_mut().find(|(k, _)| *k == value) {
            Some((_, n)) => *n += 1,
            None => counts.push((value, 1)),
        }
    }
    // The sort is stable, so ties stay in first-seen order.
    counts.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    counts
}

/// A percentage of the total, rounded half up.
fn percent(count: usize, total: usize) -> usize {
    // (200c + t) / 2t is round-half-up of 100c/t in integers.
    (200 * count + total) / (2 * total)
}

/// Year of the date text in UTC; an invalid or empty date counts as year 1.
fn year_of(text: &str) -> i64 {
    // An invalid date counts as year 1.
    let Some(ms) = parse_round_trip_date(text) else {
        // Year 1, as the original's default date.
        return 1;
    };
    // Civil year from days since the epoch (proleptic Gregorian).
    let days = ms.div_euclid(86_400_000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let year = yoe + era * 400;
    // January and February belong to the next civil year in this shifted calendar.
    if mp >= 10 { year + 1 } else { year }
}

/// A section of `[count] value` lines.
fn list(title: &str, rows: &[(String, usize)]) -> String {
    let mut out = format!("{title}\n");
    // One line per value, in the order given.
    for (value, n) in rows {
        out.push_str(&format!("[{n}] {value}\n"));
    }
    out
}

/// Blank text shown as `(empty)`.
fn or_empty(text: &str) -> String {
    // Whitespace-only text is blank too.
    if text.trim().is_empty() {
        EMPTY.to_owned()
    } else {
        text.to_owned()
    }
}

/// The statistics report: counts by type and year, then extensions, hosts and processes.
pub fn statistics(items: &[HistoryItem]) -> String {
    let total = items.len();
    let mut out = format!("History item counts:\nTotal: {total}\n");
    // By type with percentages.
    for (kind, n) in count_by(items.iter().map(|i| or_empty(&i.item_type))) {
        out.push_str(&format!("{kind}: {n} ({}%)\n", percent(n, total)));
    }
    // By year, newest year first.
    let mut years = count_by(items.iter().map(|i| year_of(&i.date_time).to_string()));
    years.sort_by(|a, b| {
        let (ya, yb) = (a.0.parse::<i64>().unwrap_or(0), b.0.parse::<i64>().unwrap_or(0));
        yb.cmp(&ya)
    });
    out.push_str("\nYearly usages:\n");
    // One line per year with its share.
    for (year, n) in &years {
        out.push_str(&format!("{year}: {n} ({}%)\n", percent(*n, total)));
    }
    // Extensions skip names that end in a bracket (unnamed copies) and names without an extension.
    let extensions = count_by(
        items
            .iter()
            .filter(|i| !i.file_name.ends_with(')'))
            .map(|i| file_extension(&i.file_name))
            .filter(|e| !e.is_empty()),
    );
    out.push('\n');
    out.push_str(&list("File extensions:", &extensions));
    out.push('\n');
    out.push_str(&list(
        "Hosts:",
        &count_by(items.iter().map(|i| or_empty(&i.host))),
    ));
    out.push('\n');
    let processes = items.iter().map(|i| {
        or_empty(
            i.tags
                .get(PROCESS_NAME_TAG)
                .and_then(Option::as_deref)
                .unwrap_or(""),
        )
    });
    out.push_str(list("Process names:", &count_by(processes)).trim_end_matches('\n'));
    out
}
