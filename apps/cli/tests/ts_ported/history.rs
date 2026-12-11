//! `sharex history list` and `sharex history search`: the rows of the desktop's `History.db`, newest first.
//!
//! Ported from: `$TS` `apps/cli/test/history.test.ts` (4 cases). The database is written with the platform's own
//! SQLite history store, in the original's `History` table.

use crate::support::{Cli, EXIT_NOT_FOUND, EXIT_OK};
use serde_json::{Value, json};
use sx_platform::history_db::{HistoryDb, HistoryItem};
use sx_platform::native::shell::history_db::NativeHistoryDb;

/// Writes a `History.db` with three rows into the personal folder (`$TS` `seed`); the newest row has the highest id.
fn seed(cli: &Cli) {
    let personal = cli.personal();
    std::fs::create_dir_all(&personal).expect("the personal folder");
    let db = NativeHistoryDb::open(&personal.join("History.db")).expect("the database opens");
    // Three rows, oldest first, so the ids rise with the dates
    let rows = [
        (
            "holiday.png",
            "/p/holiday.png",
            "2026-01-01 10:00:00",
            "Image",
            "Imgur",
            "https://i.example/holiday.png",
            None,
        ),
        (
            "notes.txt",
            "/p/notes.txt",
            "2026-01-02 10:00:00",
            "Text",
            "Pastebin",
            "https://paste.example/abc",
            None,
        ),
        (
            "report.pdf",
            "/p/report.pdf",
            "2026-01-03 10:00:00",
            "File",
            "FTP",
            "https://files.example/holiday-report.pdf",
            Some(("project", "Alpha")),
        ),
    ];
    // Each row as the history window would add it
    for (file_name, file_path, date_time, item_type, host, url, tag) in rows {
        let mut item = HistoryItem {
            file_name: file_name.to_owned(),
            file_path: file_path.to_owned(),
            date_time: date_time.to_owned(),
            item_type: item_type.to_owned(),
            host: host.to_owned(),
            url: url.to_owned(),
            ..HistoryItem::default()
        };
        // The one tagged row carries its tag value
        if let Some((name, value)) = tag {
            item.tags.insert(name.to_owned(), Some(value.to_owned()));
        }
        db.add(&item).expect("a row is added");
    }
}

/// The `fileName` of every row of a JSON list, in order.
fn file_names(rows: &Value) -> Vec<String> {
    rows.as_array()
        .map(|list| {
            list.iter()
                .map(|row| row["fileName"].as_str().unwrap_or_default().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// Covers: [F-HIST-01][FS-17-01]
/// Ported: $TS apps/cli/test/history.test.ts:21
/// "lists the rows newest first as tab-separated text and as JSON with every field"
#[test]
fn lists_the_rows_newest_first_as_tab_separated_text_and_as_json_with_every_field() {
    // Scenario: three rows
    let cli = Cli::new();
    seed(&cli);
    // Text: one tab-separated line per row, the file name is the third column
    let text = cli.run(&["history", "list"]);
    text.exits(EXIT_OK);
    let third: Vec<&str> = text
        .stdout
        .trim()
        .split('\n')
        .map(|line| line.split('\t').nth(2).unwrap_or_default())
        .collect();
    assert_eq!(
        third,
        ["report.pdf", "notes.txt", "holiday.png"],
        "{}",
        text.describe()
    );
    // JSON: the same rows with every field
    let json = cli.run(&["history", "list", "--json"]);
    json.ok();
    let rows = json.json();
    assert_eq!(
        file_names(&rows),
        ["report.pdf", "notes.txt", "holiday.png"],
        "{}",
        json.describe()
    );
    assert!(
        crate::support::subset(
            &rows[0],
            &json!({ "host": "FTP", "url": "https://files.example/holiday-report.pdf", "filePath": "/p/report.pdf", "type": "File" })
        ),
        "{}",
        json.describe()
    );
}

/// Covers: [F-HIST-01][FS-17-01]
/// Ported: $TS apps/cli/test/history.test.ts:35
/// "--limit and --type narrow the list"
#[test]
fn limit_and_type_narrow_the_list() {
    // Scenario: limit 1, type Text
    let cli = Cli::new();
    seed(&cli);
    // --limit 1 keeps the newest row only
    let limited = cli.run(&["history", "list", "--limit", "1", "--json"]);
    limited.ok();
    assert_eq!(
        file_names(&limited.json()),
        ["report.pdf"],
        "{}",
        limited.describe()
    );
    // --type Text keeps the text rows
    let typed = cli.run(&["history", "list", "--type", "Text", "--json"]);
    typed.ok();
    assert_eq!(file_names(&typed.json()), ["notes.txt"], "{}", typed.describe());
}

/// Covers: [F-HIST-01][FS-17-01]
/// Ported: $TS apps/cli/test/history.test.ts:45
/// "search matches file names, tag values and URLs once each, newest first"
#[test]
fn search_matches_file_names_tag_values_and_urls_once_each_newest_first() {
    // Scenario: 'holiday' is in a name and in a URL, 'alpha' only in a tag
    let cli = Cli::new();
    seed(&cli);
    // 'holiday' is the name of one row and in the URL of another: each appears once, newest first
    let holiday = cli.run(&["history", "search", "holiday", "--json"]);
    holiday.ok();
    assert_eq!(
        file_names(&holiday.json()),
        ["report.pdf", "holiday.png"],
        "{}",
        holiday.describe()
    );
    // 'alpha' is only the value of a tag
    let tag = cli.run(&["history", "search", "alpha", "--json"]);
    tag.ok();
    assert_eq!(file_names(&tag.json()), ["report.pdf"], "{}", tag.describe());
    // No match prints nothing and still succeeds
    cli.run(&["history", "search", "zzz"]).ok().stdout_is("");
}

/// Covers: [F-HIST-01][FS-17-01]
/// Ported: $TS apps/cli/test/history.test.ts:58
/// "no database is exit 3, a bad limit or action is a usage error"
#[test]
fn no_database_is_exit_3_and_a_bad_limit_or_action_is_a_usage_error() {
    // Scenario: empty personal folder and wrong arguments
    let cli = Cli::new();
    // Arrange nothing (no database): a read-only command must not create one
    cli.run(&["history", "list"])
        .exits(EXIT_NOT_FOUND)
        .stderr_has("no history yet");
    assert!(!cli.personal().join("History.db").exists());
    // Wrong arguments, with a database
    seed(&cli);
    cli.run(&["history", "list", "--limit", "0"])
        .usage_error("history");
    cli.run(&["history", "list", "--limit", "x"])
        .usage_error("history");
    cli.run(&["history", "search"]).usage_error("history");
    cli.run(&["history", "remove"]).usage_error("history");
}
