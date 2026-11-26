//! `History.xml`: a sequence of `<HistoryItem>` elements, no required root.
//!
//! Original: `HistoryManagerXML` (an `XmlReader` with `ConformanceLevel.Auto`; element names Filename, Filepath,
//! DateTimeUtc, Type, Host, URL, ThumbnailURL, DeletionURL, ShortenedURL). Ported from:
//! `$TS packages/core/src/formats/history/xml.ts` (a regex reader, replaced here by `quick-xml`).

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::error::HistoryError;
use crate::item::{HistoryItem, non_empty};

/// The element that holds one item.
const ITEM: &str = "HistoryItem";

/// A character reference outside Unicode (or a surrogate) becomes U+FFFD instead of aborting the import (review RF-18).
fn from_code_point(code: Option<u32>) -> char {
    code.and_then(char::from_u32).unwrap_or('\u{fffd}')
}

/// The text of one entity or character reference (`amp`, `#65`, `#x41`); `None` for an unknown entity name.
fn resolve_reference(name: &str) -> Option<char> {
    // Numeric references: hexadecimal `#x41` or decimal `#65`; anything unparsable or out of range is U+FFFD
    if let Some(number) = name.strip_prefix('#') {
        // An `x` prefix selects base 16
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok(),
            None => number.parse::<u32>().ok(),
        };
        // A numeric reference always yields a character
        return Some(from_code_point(code));
    }
    // The five predefined entities
    match name {
        "lt" => Some('<'),
        "gt" => Some('>'),
        "amp" => Some('&'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => None,
    }
}

/// Text nodes only need `&`, `<` and `>` escaped.
fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    // One pass; `&` is handled like the others because nothing is escaped twice
    for c in value.chars() {
        // Escape the three markup characters, copy the rest
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            other => out.push(other),
        }
    }
    out
}

/// The item under construction: the field being read and the items' fields so far.
#[derive(Default)]
struct Builder {
    item: HistoryItem,
    /// Name of the child element being read (depth 1 below the item), if any.
    field: Option<String>,
    /// Nesting depth below the child element (text of nested elements is part of the value).
    nested: usize,
    /// The decoded text of the current field.
    value: String,
}

impl Builder {
    /// Stores the finished field under its element name; unknown names are ignored like the original's `switch`.
    fn finish_field(&mut self) {
        // No field open: nothing to store
        let Some(name) = self.field.take() else { return };
        let value = non_empty(Some(self.value.as_str()));
        self.value.clear();
        // The element names of the original's ParseHistoryItem (DateTimeUtc keeps the `"o"` text verbatim)
        match name.as_str() {
            "Filename" => self.item.file_name = value,
            "Filepath" => self.item.file_path = value,
            "DateTimeUtc" => self.item.date_time = value,
            "Type" => self.item.item_type = value,
            "Host" => self.item.host = value,
            "URL" => self.item.url = value,
            "ThumbnailURL" => self.item.thumbnail_url = value,
            "DeletionURL" => self.item.deletion_url = value,
            "ShortenedURL" => self.item.shortened_url = value,
            _ => {}
        }
    }
}

/// The local part of a possibly prefixed element name (`XName.LocalName`).
fn local_name(raw: &[u8]) -> String {
    let name = String::from_utf8_lossy(raw);
    name.rsplit(':').next().unwrap_or("").to_owned()
}

/// Parses a `History.xml` text. Items may sit under any root or none; an item cut off mid-append is dropped;
/// mismatched tags, stray end tags and text outside items are errors.
pub fn parse_history_xml(text: &str) -> Result<Vec<HistoryItem>, HistoryError> {
    let mut reader = Reader::from_str(text);
    let mut items = Vec::new();
    // Some while inside a <HistoryItem>
    let mut current: Option<Builder> = None;
    // One reader event per turn until the input ends
    loop {
        // Read the next event, tolerating a truncated tail
        let event = match reader.read_event() {
            Ok(event) => event,
            // Syntax errors are all "input ended inside markup": a crash mid-append, so keep what is complete
            Err(quick_xml::Error::Syntax(_)) => break,
            // Any other reader error is reported
            Err(error) => return Err(HistoryError::Xml(error.to_string())),
        };
        // Dispatch on the event kind
        match event {
            // The end of the input: an unfinished item is dropped
            Event::Eof => break,
            Event::Start(start) => {
                let name = local_name(start.name().as_ref());
                // Where the start tag sits decides what it means
                match current.as_mut() {
                    // A child element of an item starts a field; deeper elements only add to its text
                    Some(builder) if builder.field.is_none() => builder.field = Some(name),
                    Some(builder) => builder.nested = builder.nested.saturating_add(1),
                    // Outside an item: a HistoryItem begins one, anything else is a root and is looked through
                    None if start.name().as_ref() == ITEM.as_bytes() => current = Some(Builder::default()),
                    None => {}
                }
            }
            Event::Empty(empty) => {
                // An empty element is an empty field (nothing to store) or an empty item
                if current.is_none() && empty.name().as_ref() == ITEM.as_bytes() {
                    items.push(HistoryItem::default());
                }
            }
            // An end tag closes a nested element, a field, the item or a root
            Event::End(_) => match current.as_mut() {
                // Closing a nested element only
                Some(builder) if builder.nested > 0 => builder.nested = builder.nested.saturating_sub(1),
                // Closing the field element stores its value
                Some(builder) if builder.field.is_some() => builder.finish_field(),
                // Closing the item itself completes it
                Some(_) => {
                    // Hand the finished item over
                    if let Some(done) = current.take() {
                        items.push(done.item);
                    }
                }
                // Closing a root; quick-xml has already matched the name
                None => {}
            },
            Event::Text(raw) => {
                let decoded = raw.decode().map_err(|e| HistoryError::Xml(e.to_string()))?;
                // Text is a value, formatting or an error depending on position
                match current.as_mut() {
                    // Text inside a field is its value
                    Some(builder) if builder.field.is_some() => builder.value.push_str(&decoded),
                    // Whitespace between elements of an item is formatting
                    Some(_) => {}
                    // Text outside items must be whitespace
                    None if decoded.trim().is_empty() => {}
                    // Anything else outside an item is malformed
                    None => return Err(HistoryError::Xml("text outside a HistoryItem element".to_owned())),
                }
            }
            Event::CData(raw) => {
                // CDATA is literal text of the field
                if let Some(builder) = current.as_mut().filter(|b| b.field.is_some()) {
                    let decoded = raw.decode().map_err(|e| HistoryError::Xml(e.to_string()))?;
                    builder.value.push_str(&decoded);
                }
            }
            Event::GeneralRef(reference) => {
                let name = reference.decode().map_err(|e| HistoryError::Xml(e.to_string()))?;
                // References only matter inside a field; an unknown entity name is kept literally
                if let Some(builder) = current.as_mut().filter(|b| b.field.is_some()) {
                    // Known references become their character
                    match resolve_reference(&name) {
                        Some(c) => builder.value.push(c),
                        None => {
                            builder.value.push('&');
                            builder.value.push_str(&name);
                            builder.value.push(';');
                        }
                    }
                }
            }
            // Declarations, comments, processing instructions and doctypes carry no data
            Event::Decl(_) | Event::Comment(_) | Event::PI(_) | Event::DocType(_) => {}
        }
    }
    // Elements left open at the end are a truncated tail, never reported as items
    Ok(items)
}

/// The text to append for `items` (`WriteElementIfNotEmpty`, 4-space indentation, CRLF).
pub fn format_history_xml_append(items: &[HistoryItem]) -> String {
    // One `<Name>value</Name>` line per non-empty field
    let element = |name: &str, value: &Option<String>| -> String {
        // Empty and missing values write nothing
        match value.as_deref().filter(|v| !v.is_empty()) {
            Some(v) => format!("    <{name}>{}</{name}>\r\n", encode(v)),
            None => String::new(),
        }
    };
    let blocks: Vec<String> = items
        .iter()
        .map(|i| {
            format!(
                "<HistoryItem>\r\n{}{}{}{}{}{}{}{}{}</HistoryItem>",
                element("Filename", &i.file_name),
                element("Filepath", &i.file_path),
                element("DateTimeUtc", &i.date_time),
                element("Type", &i.item_type),
                element("Host", &i.host),
                element("URL", &i.url),
                element("ThumbnailURL", &i.thumbnail_url),
                element("DeletionURL", &i.deletion_url),
                element("ShortenedURL", &i.shortened_url),
            )
        })
        .collect();
    blocks.join("\r\n")
}
