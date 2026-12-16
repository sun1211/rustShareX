//! The decisions of the custom uploader window, kept out of the drawing code: which uploaders the search lets through, which one the
//! editor shows, what the status bar and the count say, when a key-value name is wrong, what a variable inserts and how request data
//! is reformatted.
//!
//! Original: `CustomUploaderSettingsViewModel` / `CustomUploaderKeyValueEditor`. Ported from: `$TS custom-uploader-settings.tsx`,
//! `key-value-editor.tsx` and `variables.ts`.

use super::custom_model::{KvEditor, Reformat, Row, Status};
use crate::custom::{EXPORT_NO_SELECTION, EXPORT_NO_TYPE, EXPORT_NO_URL, Library, Summary, member_text};
use serde_json::{Value, json};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_sharex_json::{Eol, Value as Item, WriteOptions, read_json, write_json};
use sx_sxcu::DestinationFlag;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;

/// The page the guide button opens (Original: `Links.DocsCustomUploader`, the website plus `/docs/custom-uploader`).
pub const GUIDE_URL: &str = "https://getsharex.com/docs/custom-uploader";

/// The response the URL syntax overlay starts with (the one of the original's design).
pub const SAMPLE_RESPONSE: &str = "{\r\n    \"status\": 200,\r\n    \"data\": {\r\n        \"link\": \"https:\\/\\/example.com\\/image.png\"\r\n    }\r\n}";

/// The expression the URL syntax overlay starts with while the Result URL is empty.
pub const SAMPLE_EXPRESSION: &str = "{json:data.link}";

/// The text the text test starts with (Original: the Text upload window's "ShareX text upload test").
pub const SAMPLE_TEXT: &str = "ShareX text upload test";

/// The HTTP methods of the Method select.
pub const METHODS: [&str; 5] = ["GET", "POST", "PUT", "PATCH", "DELETE"];

/// The bodies of the Body type select: the schema name and the translation key of its label.
pub const BODIES: [(&str, &str); 6] = [
    ("None", "cu-body-none"),
    ("MultipartFormData", "cu-body-multipart"),
    ("FormURLEncoded", "cu-body-urlencoded"),
    ("JSON", "cu-body-json"),
    ("XML", "cu-body-xml"),
    ("Binary", "cu-body-binary"),
];

/// One entry of a variable menu: the id part, the text inserted at the caret and the translation key of its label.
#[derive(Clone, Copy, Debug)]
pub struct Var {
    /// Ends the item id (`<field>-var-<key>`).
    pub key: &'static str,
    /// The text placed at the caret.
    pub insert: &'static str,
    /// The translation key of the label.
    pub label: &'static str,
}

/// The variables of the request side: URL, parameters, headers, arguments and data.
pub const INPUT_VARIABLES: [Var; 6] = [
    Var {
        key: "input",
        insert: "{input}",
        label: "cu-variable-input",
    },
    Var {
        key: "filename",
        insert: "{filename}",
        label: "cu-variable-filename",
    },
    Var {
        key: "random",
        insert: "{random:input1|input2}",
        label: "cu-variable-random",
    },
    Var {
        key: "select",
        insert: "{select:input1|input2}",
        label: "cu-variable-select",
    },
    Var {
        key: "inputbox",
        insert: "{inputbox:title|default_value}",
        label: "cu-variable-inputbox",
    },
    Var {
        key: "base64",
        insert: "{base64:input}",
        label: "cu-variable-base64",
    },
];

/// The variables of the response side: result URL, thumbnail, deletion URL and error message.
pub const RESPONSE_VARIABLES: [Var; 12] = [
    Var {
        key: "response",
        insert: "{response}",
        label: "cu-variable-response",
    },
    Var {
        key: "responseurl",
        insert: "{responseurl}",
        label: "cu-variable-responseurl",
    },
    Var {
        key: "header",
        insert: "{header:header_name}",
        label: "cu-variable-header",
    },
    Var {
        key: "json",
        insert: "{json:path}",
        label: "cu-variable-json",
    },
    Var {
        key: "xml",
        insert: "{xml:path}",
        label: "cu-variable-xml",
    },
    Var {
        key: "regex",
        insert: "{regex:pattern|group}",
        label: "cu-variable-regex",
    },
    Var {
        key: "filename",
        insert: "{filename}",
        label: "cu-variable-filename",
    },
    Var {
        key: "random",
        insert: "{random:input1|input2}",
        label: "cu-variable-random",
    },
    Var {
        key: "select",
        insert: "{select:input1|input2}",
        label: "cu-variable-select",
    },
    Var {
        key: "inputbox",
        insert: "{inputbox:title|default_value}",
        label: "cu-variable-inputbox",
    },
    Var {
        key: "outputbox",
        insert: "{outputbox:title|text}",
        label: "cu-variable-outputbox",
    },
    Var {
        key: "base64",
        insert: "{base64:input}",
        label: "cu-variable-base64",
    },
];

/// The widget id of a part of the window: `s-cu-01-<words…>` (the dashes of a part separate its words; the id grammar drops other
/// characters).
pub fn wid(parts: &[&str]) -> String {
    ids_of("01", parts)
}

/// The widget id of a part of the URL syntax overlay: `s-cu-01a-<words…>`.
pub fn oid(parts: &[&str]) -> String {
    ids_of("01a", parts)
}

/// `s-cu-<screen>-<words…>`.
fn ids_of(screen: &str, parts: &[&str]) -> String {
    let mut all = vec!["cu", screen];
    // A part such as `export-all` is two words
    all.extend(parts.iter().flat_map(|part| part.split('-')));
    a11y::make_id(&all)
}

/// The search text as it is compared: trimmed and lower case.
pub fn needle_of(search: &str) -> String {
    search.trim().to_lowercase()
}

/// Whether an uploader passes the search (title, host or request URL contain it, case ignored; an empty search lets all through).
fn is_match(item: &Summary, needle: &str) -> bool {
    needle.is_empty()
        || [&item.title, &item.host, &item.request_url]
            .iter()
            .any(|field| field.to_lowercase().contains(needle))
}

/// The uploaders the search lets through, in list order.
pub fn shown_items<'a>(library: &'a Library, needle: &str) -> Vec<&'a Summary> {
    library.items.iter().filter(|i| is_match(i, needle)).collect()
}

/// The uploader the editor shows: the one picked while it exists, else the active image uploader (or the last one).
pub fn effective_of(selected: Option<usize>, library: &Library) -> Option<usize> {
    let count = library.items.len();
    // A pick that still exists stands
    if let Some(picked) = selected.filter(|i| *i < count) {
        return Some(picked);
    }
    // Otherwise the active image uploader stands in; an index beyond the list falls back to the last uploader
    let active = library.selected(DestinationFlag::ImageUploader);
    library
        .items
        .get(active.min(count.saturating_sub(1)))
        .map(|s| s.index)
}

/// The text of a list row: the title, then the host when there is one. Deviation from `$TS` and the original: their rows have two
/// lines (title over host); a ui-kit list row has one label, so both texts share it.
pub fn row_label(item: &Summary) -> String {
    // A row without a host is just its title
    if item.host.is_empty() {
        item.title.clone()
    } else {
        format!("{} · {}", item.title, item.host)
    }
}

/// The library count line ("12 uploaders", "3 of 12" while filtered).
pub fn count_text(i18n: &I18n, total: usize, shown: usize, filtered: bool) -> String {
    let number = |n: usize| MessageArg::Int(i64::try_from(n).unwrap_or(0));
    // A filtered list says how many of all pass
    if filtered {
        i18n.tr_args(
            "cu-count-filtered",
            &[("shown", number(shown)), ("total", number(total))],
            None,
        )
    } else {
        i18n.tr_args("cu-count-total", &[("count", number(total))], None)
    }
}

/// The text of the empty list: why there is nothing to list.
pub fn empty_text(i18n: &I18n, has_any: bool) -> String {
    // A library with uploaders but no match says so; an empty library says how to fill it
    if has_any {
        i18n.tr("cu-empty-no-match")
    } else {
        i18n.tr("cu-empty-create")
    }
}

/// The translation key of an export refusal of the library, when it is one of the original's three.
fn refusal_key(reason: &str) -> Option<&'static str> {
    // The library's own texts are the originals' English messages
    match reason {
        EXPORT_NO_SELECTION => Some("cu-export-no-selection"),
        EXPORT_NO_URL => Some("cu-export-no-url"),
        EXPORT_NO_TYPE => Some("cu-export-no-type"),
        _ => None,
    }
}

/// The text of the status bar.
pub fn status_text(i18n: &I18n, status: &Status) -> String {
    let number = |n: usize| MessageArg::Int(i64::try_from(n).unwrap_or(0));
    let named = |name: &str| MessageArg::Text(name.to_owned());
    // One text per status
    match status {
        Status::Applied => i18n.tr("cu-status-applied"),
        Status::Created => i18n.tr("cu-status-created"),
        Status::Duplicated => i18n.tr("cu-status-duplicated"),
        Status::Removed => i18n.tr("cu-status-removed"),
        Status::Cleared => i18n.tr("cu-status-cleared"),
        Status::Imported(count) => i18n.tr_args("cu-status-imported", &[("count", number(*count))], None),
        // The reason a file was refused is the library's text, as in the original
        Status::Refused(reason) => reason.clone(),
        // The three known refusals are translated; any other reason shows as it is
        Status::ExportRefused(reason) => {
            refusal_key(reason).map_or_else(|| reason.clone(), |key| i18n.tr(key))
        }
        Status::ExportedOne(name) => i18n.tr_args("cu-status-exported-one", &[("name", named(name))], None),
        Status::ExportedAll(count) => {
            i18n.tr_args("cu-status-exported-count", &[("count", number(*count))], None)
        }
        Status::ExportFailed => i18n.tr("cu-status-export-failed"),
        Status::Testing(name) => i18n.tr_args("cu-status-testing", &[("name", named(name))], None),
        Status::TestCompleted => i18n.tr("cu-status-test-completed"),
        Status::TestFailed => i18n.tr("cu-status-test-failed"),
        Status::TestCancelled => i18n.tr("cu-status-test-cancelled"),
    }
}

/// The translation key of a destination type's label.
pub fn flag_key(flag: DestinationFlag) -> &'static str {
    // One label per destination type
    match flag {
        DestinationFlag::ImageUploader => "cu-flag-image",
        DestinationFlag::TextUploader => "cu-flag-text",
        DestinationFlag::FileUploader => "cu-flag-file",
        DestinationFlag::UrlShortener => "cu-flag-shortener",
        DestinationFlag::UrlSharingService => "cu-flag-sharing",
    }
}

/// The glyph of a destination type in the Test tab.
pub fn flag_icon(flag: DestinationFlag) -> Icon {
    // One glyph per destination type
    match flag {
        DestinationFlag::ImageUploader => Icon::Image,
        DestinationFlag::TextUploader => Icon::FileText,
        DestinationFlag::FileUploader => Icon::FileUp,
        DestinationFlag::UrlShortener => Icon::Link2,
        DestinationFlag::UrlSharingService => Icon::Share2,
    }
}

/// The destination types in the order of the check boxes and the Test rows.
pub fn flags() -> [DestinationFlag; 5] {
    DestinationFlag::ALL
}

/// The text of a member of the uploader, empty when it is missing.
pub fn text_of(item: Option<&Item>, key: &str) -> String {
    item.map(|i| member_text(i, key)).unwrap_or_default()
}

/// The text of a member, or `fallback` while it is empty.
pub fn text_or(item: Option<&Item>, key: &str, fallback: &str) -> String {
    let text = text_of(item, key);
    // An empty member shows the default
    if text.is_empty() {
        fallback.to_owned()
    } else {
        text
    }
}

/// The entries of a dictionary member (parameters, headers, arguments), in the stored order.
pub fn dict_of(item: Option<&Item>, key: &str) -> Vec<(String, String)> {
    item.and_then(Item::as_object)
        .and_then(|o| o.get(key))
        .and_then(Item::as_object)
        .map(|dict| {
            dict.iter()
                .map(|(k, v)| (k.to_owned(), v.as_str().unwrap_or_default().to_owned()))
                .collect()
        })
        .unwrap_or_default()
}

/// The position of `value` in `known`, for a select over a fixed list.
pub fn position_of(known: &[&str], value: &str) -> Option<usize> {
    known.iter().position(|k| *k == value)
}

/// The patch that writes one text member.
pub fn text_patch(key: &str, value: &str) -> Value {
    json!({ key: value })
}

/// The patch that writes a dictionary member.
pub fn dict_patch(key: &str, entries: &[(String, String)]) -> Value {
    let map: serde_json::Map<String, Value> = entries
        .iter()
        .map(|(k, v)| (k.clone(), Value::String(v.clone())))
        .collect();
    json!({ key: Value::Object(map) })
}

/// The destination types the check boxes show as ticked once `flag` is ticked or cleared.
pub fn flags_patch(current: &[DestinationFlag], flag: DestinationFlag, on: bool) -> Value {
    // The names in the original's order: the ticked ones, with the changed one added or left out
    let names: Vec<&str> = DestinationFlag::ALL
        .iter()
        .filter(|f| (current.contains(f) && **f != flag) || (on && **f == flag))
        .map(|f| f.name())
        .collect();
    text_patch("DestinationType", &names.join(", "))
}

/// Why a row's name is not acceptable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The name is empty.
    Empty,
    /// An earlier row has the same name.
    Duplicate,
}

/// The reason the name of row `index` is not acceptable, `None` when it is fine.
pub fn name_problem(rows: &[Row], index: usize) -> Option<Problem> {
    let name = rows.get(index).map_or("", |r| r.name.as_str());
    // An empty name cannot be a key
    if name.trim().is_empty() {
        return Some(Problem::Empty);
    }
    // A name used by an earlier row is a duplicate (the first keeps it)
    let first = rows.iter().position(|r| r.name == name);
    first.filter(|at| *at < index).map(|_| Problem::Duplicate)
}

/// The dictionary of the rows when every name is acceptable.
pub fn rows_to_values(rows: &[Row]) -> Option<Vec<(String, String)>> {
    // Any bad name keeps the previous dictionary in force
    if (0..rows.len()).any(|i| name_problem(rows, i).is_some()) {
        return None;
    }
    Some(rows.iter().map(|r| (r.name.clone(), r.value.clone())).collect())
}

/// The rows of a dictionary.
pub fn rows_of(values: &[(String, String)]) -> Vec<Row> {
    values
        .iter()
        .map(|(name, value)| Row {
            name: name.clone(),
            value: value.clone(),
        })
        .collect()
}

/// Whether two dictionaries hold the same entries (the stored order is the library's, the typed order is the user's).
fn same_entries(a: &[(String, String)], b: &[(String, String)]) -> bool {
    // Both sides in the same order, so only the entries count
    let sorted = |entries: &[(String, String)]| {
        let mut copy = entries.to_vec();
        copy.sort();
        copy
    };
    sorted(a) == sorted(b)
}

/// Matches an editor's rows to the dictionary the library holds. The rows are replaced only when the dictionary (or the uploader)
/// changed since the last match, it differs from what the rows describe, and the rows are not an unfinished edit with more rows
/// than the dictionary has entries.
pub fn sync_rows(editor: &mut KvEditor, index: usize, values: Vec<(String, String)>) {
    let current = (index, values);
    // Nothing changed on the library's side since the last match: the rows are the user's
    if editor.seen.as_ref() == Some(&current) {
        return;
    }
    let (_, values) = &current;
    let own = rows_to_values(&editor.rows);
    // The rows already describe these values (our own edit coming back)
    let is_same = own.as_ref().is_some_and(|o| same_entries(o, values));
    // The rows hold an unfinished edit that has grown beyond the dictionary
    let is_pending = own.is_none() && editor.rows.len() > values.len();
    // Otherwise the library's dictionary wins
    if !is_same && !is_pending {
        editor.rows = rows_of(values);
    }
    editor.seen = Some(current);
}

/// The selected characters of a text box, or its end while it never had a caret (the variable is then appended).
pub fn caret_of(range: Option<egui::text::CCursorRange>, length: usize) -> (usize, usize) {
    // A box that was never clicked has no caret
    range.map_or((length, length), |r| {
        let [first, last] = r.sorted_cursors();
        (first.index.0.min(length), last.index.0.min(length))
    })
}

/// What a variable field reports: what a menu pick inserted, else the typed text when it changed.
pub fn edit_of(changed: bool, inserted: Option<String>, value: String) -> Option<String> {
    inserted.or_else(|| changed.then_some(value))
}

/// The width of the value box of a key-value row: what is left of the row less the 28 px Remove button and its 8 px gap.
pub fn value_width(available: f32) -> f32 {
    (available - 36.0).max(120.0)
}

/// The width of a field next to its label column and `extra` points of buttons.
pub fn field_width(available: f32, label: f32, extra: f32) -> f32 {
    (available - label - extra).max(200.0)
}

/// The text a name problem shows.
pub fn problem_text(i18n: &I18n, problem: Problem) -> String {
    // One text per problem
    match problem {
        Problem::Duplicate => i18n.tr("cu-kv-duplicate"),
        Problem::Empty => i18n.tr("cu-kv-empty"),
    }
}

/// The patch a key-value editor sends: the rows as a dictionary, when they are all acceptable and something was edited.
pub fn kv_patch(key: &str, rows: &[Row], edited: bool) -> Option<Value> {
    // Nothing edited: nothing to send
    if !edited {
        return None;
    }
    // Only a valid set reaches the library
    rows_to_values(rows).map(|entries| dict_patch(key, &entries))
}

/// The text with `insert` placed over the characters `[start, end)` (indexes count characters, as the text box's caret does).
pub fn insert_at(text: &str, start: usize, end: usize, insert: &str) -> String {
    // The selection may have been made backwards
    let (low, high) = (start.min(end), start.max(end));
    let mut out: String = text.chars().take(low).collect();
    out.push_str(insert);
    out.extend(text.chars().skip(high));
    out
}

/// The request data reformatted, `None` when it cannot be (it then stays as it is).
pub fn reformat(body: &str, data: &str, mode: Reformat) -> Option<String> {
    // JSON beautifies and minifies; XML only beautifies
    match (body, mode) {
        ("JSON", Reformat::Beautify) => beautify_json(data),
        ("JSON", Reformat::Minify) => beautify_json(data).map(|pretty| strip_spaces(&pretty)),
        ("XML", Reformat::Beautify) => beautify_xml(data),
        _ => None,
    }
}

/// JSON text with two-space indents, members in their order; `None` when it is not JSON.
fn beautify_json(text: &str) -> Option<String> {
    let value = read_json(text).ok()?;
    write_json(&value, WriteOptions { eol: Eol::Lf }).ok()
}

/// The indented JSON without the whitespace between its tokens (the text of strings is kept).
fn strip_spaces(pretty: &str) -> String {
    let mut out = String::with_capacity(pretty.len());
    let (mut in_string, mut escaped) = (false, false);
    // One character at a time, keeping track of whether it is inside a string
    for c in pretty.chars() {
        // Inside a string everything stays, and a backslash protects the next character
        if in_string {
            out.push(c);
            in_string = !(c == '"' && !escaped);
            escaped = c == '\\' && !escaped;
        } else if !c.is_whitespace() {
            // Outside strings only the whitespace goes
            out.push(c);
            in_string = c == '"';
        }
    }
    out
}

/// XML text with two-space indents; `None` when it cannot be split into balanced tags.
fn beautify_xml(text: &str) -> Option<String> {
    let trimmed = text.trim();
    // Text that does not start with a tag is no markup
    if !trimmed.starts_with('<') {
        return None;
    }
    let mut lines: Vec<String> = Vec::new();
    let mut depth: usize = 0;
    let mut rest = trimmed;
    // One token per step: a tag up to its `>`, or the text up to the next `<`
    while !rest.is_empty() {
        let is_tag = rest.starts_with('<');
        // A tag runs to its closing bracket, text to the next tag
        let end = if is_tag {
            rest.find('>').map(|i| i + 1)?
        } else {
            rest.find('<').unwrap_or(rest.len())
        };
        let (token, after) = rest.split_at(end);
        rest = after;
        let closing = token.starts_with("</");
        let self_contained = token.ends_with("/>") || token.starts_with("<?") || token.starts_with("<!");
        // A closing tag with nothing open is not well-formed
        if closing && depth == 0 {
            return None;
        }
        // Closing tags outdent before they print
        if closing {
            depth -= 1;
        }
        let piece = token.trim();
        // Whitespace between tags carries nothing
        if !piece.is_empty() {
            lines.push(format!("{}{piece}", "  ".repeat(depth)));
        }
        // Opening tags indent what follows
        if is_tag && !closing && !self_contained {
            depth += 1;
        }
    }
    // Tags left open are not well-formed
    (depth == 0).then(|| lines.join("\n"))
}

/// Whether the Test buttons work: not while a test runs, and not when there is nothing to test.
pub fn can_test(testing: bool, library: &Library) -> bool {
    !testing && !library.items.is_empty()
}

/// The titles a Test row's select lists, in list order.
pub fn titles_of(library: &Library) -> Vec<&str> {
    library.items.iter().map(|i| i.title.as_str()).collect()
}

/// The tests of the select: the position of the active uploader of a type, `None` when the list is empty.
pub fn active_of(library: &Library, flag: DestinationFlag) -> Option<usize> {
    // An empty library has no active uploader
    if library.items.is_empty() {
        return None;
    }
    Some(library.selected(flag).min(library.items.len() - 1))
}
