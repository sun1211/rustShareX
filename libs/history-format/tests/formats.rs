//! Ported from `$TS packages/core/test/history/formats.test.ts` plus edge and failure cases.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_history_format::{
    HISTORY_TABLE_SQL, HistoryError, HistoryItem, HistoryRow, Tags, format_history_json_append,
    format_history_xml_append, item_from_row, parse_history_json, parse_history_xml, parse_round_trip_date,
    row_from_item,
};

/// Shorthand for an owned optional string.
fn s(v: &str) -> Option<String> {
    Some(v.to_owned())
}

/// The `$TS` sample item (with the Favorite null tag).
fn sample() -> HistoryItem {
    let mut tags = Tags::new();
    tags.insert("WindowTitle", s("Chrome"));
    tags.insert("Favorite", None);
    HistoryItem {
        file_name: s("a.png"),
        file_path: s("C:\\p\\a.png"),
        date_time: s("2024-03-09T15:04:05.1234567+01:00"),
        item_type: s("Image"),
        host: s("imgur.com"),
        url: s("https://i.imgur.com/a.png"),
        tags: Some(tags),
        ..HistoryItem::default()
    }
}

/// Names of the parsed items.
fn names(items: &[HistoryItem]) -> Vec<Option<&str>> {
    items.iter().map(|i| i.file_name.as_deref()).collect()
}

// Original: HistoryManagerJSON — comma-separated objects without brackets
/// Covers: [F-HIST-12]
#[test]
fn json_reads_items_appended_without_enclosing_brackets() {
    // Appended objects separated by commas, no array around them
    let text = "{\r\n  \"FileName\": \"a.png\",\r\n  \"URL\": \"https://u/a\",\r\n  \"Tags\": { \"Favorite\": null, \"Tag\": \"x\" }\r\n},\r\n{\r\n  \"FileName\": \"b.png\"\r\n}";
    let items = parse_history_json(text).unwrap();
    assert_eq!(names(&items), vec![Some("a.png"), Some("b.png")]);
    let tags = items[0].tags.as_ref().unwrap();
    assert_eq!(tags.get("Favorite"), Some(None));
    assert_eq!(tags.get("Tag"), Some(Some("x")));
    assert!(items[0].favorite());
}

/// Covers: [F-HIST-12]
#[test]
fn json_reads_a_bracketed_array_and_an_empty_file() {
    let items = parse_history_json("[{\"FileName\":\"a\"}]").unwrap();
    assert_eq!(
        items,
        vec![HistoryItem {
            file_name: s("a"),
            ..HistoryItem::default()
        }]
    );
    assert!(parse_history_json("  ").unwrap().is_empty());
    assert!(parse_history_json("").unwrap().is_empty());
}

/// Covers: [F-HIST-12]
#[test]
fn json_keeps_complete_objects_of_a_truncated_file_and_drops_the_tail() {
    let text =
        "{\"FileName\":\"a.png\",\"URL\":\"u{}\"},\r\n{\"FileName\":\"b.png\"},\r\n{\"FileName\":\"c.p";
    let items = parse_history_json(text).unwrap();
    assert_eq!(names(&items), vec![Some("a.png"), Some("b.png")]);
    assert_eq!(items[0].url.as_deref(), Some("u{}"));
}

/// Covers: [F-HIST-12]
#[test]
fn json_append_format_round_trips_and_omits_empty_values() {
    // The first append starts the file
    let first = format_history_json_append(&[sample()], true);
    assert!(first.starts_with('{'));
    let second_item = HistoryItem {
        file_name: s("b.png"),
        ..HistoryItem::default()
    };
    let second = format_history_json_append(&[second_item], false);
    assert!(second.starts_with(",\r\n{"));
    assert!(!second.contains("URL"));
    let back = parse_history_json(&format!("{first}{second}")).unwrap();
    assert_eq!(back.len(), 2);
    assert_eq!(back[0], sample());
}

/// Covers: [F-HIST-12]
#[test]
fn json_empty_strings_read_as_absent() {
    let items = parse_history_json("{\"FileName\":\"\",\"Host\":\"h\"}").unwrap();
    assert_eq!(items[0].file_name, None);
    assert_eq!(items[0].host.as_deref(), Some("h"));
}

// Failure path: acceptance "malformed files error"
/// Covers: [F-HIST-12]
#[test]
fn json_malformed_files_error() {
    // Not JSON at all
    assert!(matches!(
        parse_history_json("this is not history"),
        Err(HistoryError::Json(_))
    ));
    // Garbage before an otherwise complete object
    assert!(matches!(
        parse_history_json("garbage {\"FileName\":\"a\"}"),
        Err(HistoryError::Json(_))
    ));
    // Syntax error inside a complete object
    assert!(matches!(
        parse_history_json("{\"FileName\" \"a\"}"),
        Err(HistoryError::Json(_))
    ));
    // A scalar entry is not an item
    assert!(matches!(
        parse_history_json("{\"FileName\":\"a\"},\r\n42"),
        Err(HistoryError::Json(_))
    ));
}

/// Covers: [F-HIST-12]
#[test]
fn json_boundary_inputs_do_not_panic() {
    // Each odd input may be Ok or Err but must not panic
    for text in [
        "{",
        "}",
        "{}",
        "[",
        "]",
        ",",
        "{,",
        "\"",
        "{\"a",
        "\u{feff}{\"FileName\":\"a\"}",
    ] {
        let _ = parse_history_json(text);
    }
    // A BOM-prefixed file reads
    assert_eq!(
        parse_history_json("\u{feff}{\"FileName\":\"a\"}").unwrap().len(),
        1
    );
    // An empty object is an empty item
    assert_eq!(parse_history_json("{}").unwrap(), vec![HistoryItem::default()]);
}

// Original: HistoryManagerXML — <HistoryItem> elements, no root, element names Filename/Filepath/DateTimeUtc
const XML: &str = "<HistoryItem>
    <Filename>a &amp; b.png</Filename>
    <Filepath>C:\\p\\a.png</Filepath>
    <DateTimeUtc>2024-03-09T14:04:05.1234567Z</DateTimeUtc>
    <Type>Image</Type>
    <URL>https://u/?a=1&amp;b=2</URL>
</HistoryItem>
<HistoryItem>
    <Filename>c.png</Filename>
</HistoryItem>";

/// Covers: [F-HIST-12]
#[test]
fn xml_reads_items_without_a_root_and_decodes_entities() {
    // The fixture has no root element and entity references
    let items = parse_history_xml(XML).unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].file_name.as_deref(), Some("a & b.png"));
    assert_eq!(items[0].file_path.as_deref(), Some("C:\\p\\a.png"));
    assert_eq!(
        items[0].date_time.as_deref(),
        Some("2024-03-09T14:04:05.1234567Z")
    );
    assert_eq!(items[0].item_type.as_deref(), Some("Image"));
    assert_eq!(items[0].url.as_deref(), Some("https://u/?a=1&b=2"));
    assert_eq!(
        items[1],
        HistoryItem {
            file_name: s("c.png"),
            ..HistoryItem::default()
        }
    );
}

/// Covers: [F-HIST-12]
#[test]
fn xml_round_trips_through_the_append_format() {
    // Markup characters in values must survive the round trip
    let item = HistoryItem {
        file_name: s("a<b>.png"),
        url: s("https://u?x=1&y=2"),
        host: s(""),
        ..HistoryItem::default()
    };
    let text = format_history_xml_append(&[item]);
    assert!(text.contains("<Filename>a&lt;b&gt;.png</Filename>"));
    assert!(!text.contains("<Host>"));
    let back = parse_history_xml(&text).unwrap();
    assert_eq!(
        back,
        vec![HistoryItem {
            file_name: s("a<b>.png"),
            url: s("https://u?x=1&y=2"),
            ..HistoryItem::default()
        }]
    );
}

/// Covers: [F-HIST-12]
#[test]
fn xml_decodes_numeric_entities_and_double_escaped_ampersands() {
    let items =
        parse_history_xml("<HistoryItem><Filename>&#65;&#x42;&amp;lt;</Filename></HistoryItem>").unwrap();
    assert_eq!(items[0].file_name.as_deref(), Some("AB&lt;"));
}

// Review RF-18: invalid character references must not abort the import
/// Covers: [F-HIST-12][F-HI-02]
#[test]
fn xml_invalid_character_references_become_replacement_characters() {
    let xml = "<HistoryItem><Filename>a&#x110000;b&#xD800;c</Filename></HistoryItem><HistoryItem><Filename>ok</Filename></HistoryItem>";
    let items = parse_history_xml(xml).unwrap();
    assert_eq!(names(&items), vec![Some("a\u{fffd}b\u{fffd}c"), Some("ok")]);
}

/// Covers: [F-HIST-12]
#[test]
fn xml_accepts_declaration_root_cdata_and_comments() {
    let xml = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<!-- c --><ArrayOfHistoryItem><HistoryItem><Filename><![CDATA[x <&> y]]></Filename><Unknown>1</Unknown></HistoryItem></ArrayOfHistoryItem>";
    let items = parse_history_xml(xml).unwrap();
    assert_eq!(names(&items), vec![Some("x <&> y")]);
}

/// Covers: [F-HIST-12]
#[test]
fn xml_empty_and_truncated_files() {
    assert!(parse_history_xml("").unwrap().is_empty());
    assert!(parse_history_xml("  \r\n").unwrap().is_empty());
    // A crash mid-append leaves an open item: the complete ones are kept
    let cut = "<HistoryItem><Filename>a</Filename></HistoryItem>\r\n<HistoryItem><Filename>b</File";
    assert_eq!(names(&parse_history_xml(cut).unwrap()), vec![Some("a")]);
}

/// Covers: [F-HIST-12]
#[test]
fn xml_malformed_files_error() {
    // Mismatched end tag inside an item
    assert!(matches!(
        parse_history_xml("<HistoryItem><Filename>a</Host></HistoryItem>"),
        Err(HistoryError::Xml(_))
    ));
    // A stray end tag at the top level
    assert!(matches!(
        parse_history_xml("</HistoryItem>"),
        Err(HistoryError::Xml(_))
    ));
    // Text that is not XML at all
    assert!(matches!(
        parse_history_xml("this is not history"),
        Err(HistoryError::Xml(_))
    ));
}

/// Covers: [F-HIST-12]
#[test]
fn sqlite_table_definition_is_the_original() {
    assert!(HISTORY_TABLE_SQL.contains("Id INTEGER PRIMARY KEY AUTOINCREMENT"));
    assert!(HISTORY_TABLE_SQL.contains("Tags TEXT"));
}

/// Covers: [F-HIST-12]
#[test]
fn sqlite_rows_map_both_ways_keeping_the_date_text_and_the_favorite_null_tag() {
    // Item to row and back must be lossless
    let item = sample();
    let row = row_from_item(&item);
    assert_eq!(
        row.date_time.as_deref(),
        Some("2024-03-09T15:04:05.1234567+01:00")
    );
    assert_eq!(
        row.tags.as_deref(),
        Some("{\"WindowTitle\":\"Chrome\",\"Favorite\":null}")
    );
    let record = item_from_row(&HistoryRow { id: Some(7), ..row });
    assert_eq!(record.id, 7);
    assert_eq!(record.item, item);
}

/// Covers: [F-HIST-12]
#[test]
fn sqlite_null_empty_and_corrupt_cells_read_as_absent() {
    let row = HistoryRow {
        id: Some(1),
        file_name: s("a"),
        date_time: s(""),
        tags: s("{not json"),
        ..HistoryRow::default()
    };
    let record = item_from_row(&row);
    assert_eq!(record.id, 1);
    assert_eq!(
        record.item,
        HistoryItem {
            file_name: s("a"),
            ..HistoryItem::default()
        }
    );
    assert_eq!(
        row_from_item(&HistoryItem {
            file_name: s("x"),
            ..HistoryItem::default()
        })
        .tags,
        None
    );
    // A Tags cell that is JSON but not an object loses the tags only
    let array = HistoryRow {
        tags: s("[1]"),
        ..HistoryRow::default()
    };
    assert_eq!(item_from_row(&array).item.tags, None);
    // A non-string tag value reads as a valueless tag
    let number = HistoryRow {
        tags: s("{\"N\":5}"),
        ..HistoryRow::default()
    };
    assert_eq!(item_from_row(&number).item.tags.unwrap().get("N"), Some(None));
}

/// Covers: [F-HIST-12]
#[test]
fn round_trip_dates_parse_to_epoch_milliseconds() {
    // 2024-03-09T14:04:05Z
    let base = 1_709_993_045_000_i64;
    assert_eq!(
        parse_round_trip_date("2024-03-09T15:04:05.1234567+01:00"),
        Some(base + 123)
    );
    assert_eq!(parse_round_trip_date("2024-03-09T14:04:05Z"), Some(base));
    assert_eq!(parse_round_trip_date("2024-03-09T14:04:05"), Some(base));
    // 14:04:05 at -05:30 is 19:34:05 UTC
    assert_eq!(
        parse_round_trip_date("2024-03-09T14:04:05-05:30"),
        Some(base + (5 * 3600 + 30 * 60) * 1000)
    );
    assert_eq!(parse_round_trip_date("yesterday"), None);
}

/// Covers: [F-HIST-12]
#[test]
fn round_trip_date_edge_cases() {
    // Epoch and a pre-epoch date
    assert_eq!(parse_round_trip_date("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(parse_round_trip_date("1969-12-31T23:59:59.999Z"), Some(-1));
    // Leap day accepted, impossible days refused
    assert!(parse_round_trip_date("2024-02-29T00:00:00Z").is_some());
    assert_eq!(parse_round_trip_date("2023-02-29T00:00:00Z"), None);
    assert_eq!(parse_round_trip_date("2024-13-01T00:00:00Z"), None);
    assert_eq!(parse_round_trip_date("2024-01-01T24:00:00Z"), None);
    // Empty, truncated and non-ASCII input
    assert_eq!(parse_round_trip_date(""), None);
    assert_eq!(parse_round_trip_date("2024-03-09T14:04"), None);
    assert_eq!(parse_round_trip_date("２０２４-03-09T14:04:05Z"), None);
    // A fraction without digits is not a round-trip date
    assert_eq!(parse_round_trip_date("2024-03-09T14:04:05.Z"), None);
}
