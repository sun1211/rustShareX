//! The decisions of the custom uploader settings window that the E2E cases do not reach (S-CU-01): the name rules of the key-value
//! rows (design: "name box shows a validation tooltip (duplicate/empty)") and the request data reformat of XML and of a text that
//! is no JSON. The JSON Beautify and Minify buttons are driven by the E2E case "every editor tab edits its fields".
#![cfg(feature = "ui")]

use sx_feature_upload::ui::custom_logic::{Problem, name_problem, reformat, rows_to_values};
use sx_feature_upload::ui::custom_model::{Reformat, Row};

/// A row of the editor.
fn row(name: &str, value: &str) -> Row {
    Row {
        name: name.to_owned(),
        value: value.to_owned(),
    }
}

/// Covers: [S-CU-01][F-CU-03] an empty name and a name an earlier row has are refused, the first keeps it; a bad row keeps the old dictionary
#[test]
fn key_value_names_must_be_filled_and_unique_and_a_bad_row_keeps_the_old_dictionary() {
    let rows = [
        row("album", "a"),
        row("", "b"),
        row("album", "c"),
        row("other", "d"),
    ];
    // 1. The empty name is wrong; so is the later of two equal names, the first stays fine
    assert_eq!(name_problem(&rows, 0), None);
    assert_eq!(name_problem(&rows, 1), Some(Problem::Empty));
    assert_eq!(name_problem(&rows, 2), Some(Problem::Duplicate));
    assert_eq!(name_problem(&rows, 3), None);
    // 2. A name of only spaces is empty too
    assert_eq!(name_problem(&[row("  ", "x")], 0), Some(Problem::Empty));
    // 3. While any name is bad no dictionary is made, so the saved one stays in force
    assert_eq!(rows_to_values(&rows), None);
    // 4. Good rows make the dictionary in their order
    assert_eq!(
        rows_to_values(&[row("album", "a"), row("other", "d")]),
        Some(vec![
            ("album".to_owned(), "a".to_owned()),
            ("other".to_owned(), "d".to_owned())
        ])
    );
}

/// Covers: [S-CU-01][F-CU-04] XML beautifies with two-space indents, JSON minifies without touching spaces inside strings, and text that does not parse stays as it is
#[test]
fn request_data_reformats_xml_and_json_and_leaves_text_that_does_not_parse() {
    // 1. XML: one tag per line, indented by depth
    assert_eq!(
        reformat("XML", "<r><t>x</t></r>", Reformat::Beautify).as_deref(),
        Some("<r>\n  <t>\n    x\n  </t>\n</r>")
    );
    // 2. JSON minify keeps the spaces of a string value
    assert_eq!(
        reformat("JSON", "{ \"a\": \"x y\", \"b\": [ 2 ] }", Reformat::Minify).as_deref(),
        Some("{\"a\":\"x y\",\"b\":[2]}")
    );
    // 3. Not JSON, unbalanced XML and a body type without a reformat give nothing
    assert_eq!(reformat("JSON", "not json", Reformat::Beautify), None);
    assert_eq!(reformat("XML", "<r><t></r>", Reformat::Beautify), None);
    assert_eq!(reformat("XML", "<r></r>", Reformat::Minify), None);
}
