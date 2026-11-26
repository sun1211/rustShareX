//! XMP packet reader: attributes of every element first, then the text of leaf elements, both in document order.
//!
//! Original: `ImageMetadataReader.cs` `XmpMetadataReader`.
//! Ported from: `$TS packages/core/src/formats/metadata/xmp.ts`.

use crate::bytes::{sub, utf8_string};
use crate::collector::MetadataCollector;
use crate::xml_lite::{XML_NAMESPACE, XmlName, parse_xml};

/// RDF plumbing attribute/element names that are not metadata.
const STRUCTURAL: [&str; 8] = [
    "about",
    "parseType",
    "Description",
    "RDF",
    "Alt",
    "Bag",
    "Seq",
    "li",
];
/// Elements that never carry a value of their own (`li` is not here: its text belongs to the owning property).
const STRUCTURAL_LEAF: [&str; 5] = ["Description", "RDF", "Alt", "Bag", "Seq"];
/// The RDF collection elements.
const CONTAINERS: [&str; 3] = ["Alt", "Bag", "Seq"];
/// Row cap.
const MAX_ROWS: usize = 256;

/// Original: `FriendlyXmlName`: well-known namespaces become a readable prefix.
fn friendly_name(name: &XmlName) -> String {
    // Map the namespace URI to its display prefix
    let prefix = match name.namespace.as_str() {
        "http://purl.org/dc/elements/1.1/" => "Dublin Core",
        "http://ns.adobe.com/xap/1.0/" => "XMP",
        "http://ns.adobe.com/photoshop/1.0/" => "Photoshop",
        "http://ns.adobe.com/exif/1.0/" => "EXIF",
        "http://ns.adobe.com/tiff/1.0/" => "TIFF",
        _ => "",
    };
    // Unknown namespaces show the bare local name
    if prefix.is_empty() {
        name.local.clone()
    } else {
        format!("{prefix} {}", name.local)
    }
}

/// Read an XMP packet into `metadata`; malformed XML adds nothing.
pub fn read_xmp(data: &[u8], metadata: &mut MetadataCollector) {
    // Nothing to read
    if data.is_empty() {
        return;
    }
    // 1. The packet is wrapped in <?xpacket …?> and padding: keep only "<" … ">" (first to last)
    let (Some(start), Some(end)) = (
        data.iter().position(|&b| b == b'<'),
        data.iter().rposition(|&b| b == b'>'),
    ) else {
        // No "<" or ">" at all
        return;
    };
    // No "<" … ">" pair: not XML
    if end <= start {
        return;
    }
    // Malformed XML is ignored (original: XmlException)
    let Ok(doc) = parse_xml(&utf8_string(sub(data, start, end - start + 1))) else {
        return;
    };
    let mut count = 0usize;
    // 2. Attributes of all elements (xmlns declarations and RDF plumbing are skipped)
    for element in &doc.elements {
        for attribute in &element.attributes {
            // Namespace declarations and RDF plumbing are not metadata
            if attribute.is_namespace_declaration || STRUCTURAL.contains(&attribute.name.local.as_str()) {
                continue;
            }
            metadata.add("XMP", &friendly_name(&attribute.name), attribute.value.as_str());
            count += 1;
            // Row cap reached: stop everything
            if count >= MAX_ROWS {
                return;
            }
        }
    }
    // 3. Text of leaf elements; a list item (rdf:Alt/Bag/Seq > rdf:li, e.g. dc:title) is named after the property that owns the Alt
    for element in doc.elements.iter().filter(|e| e.children.is_empty()) {
        // Structural RDF elements carry no value
        if STRUCTURAL_LEAF.contains(&element.name.local.as_str()) {
            continue;
        }
        let value = element.text.trim();
        // Empty values are skipped
        if value.is_empty() {
            continue;
        }
        let language = element
            .attributes
            .iter()
            .find(|a| a.name.namespace == XML_NAMESPACE && a.name.local == "lang");
        let parent = element.parent.and_then(|p| doc.get(p));
        // Inside a collection the owner is the property that holds the collection
        let owner = match parent {
            Some(p) if CONTAINERS.contains(&p.name.local.as_str()) => p
                .parent
                .and_then(|g| doc.get(g))
                .map_or(&element.name, |g| &g.name),
            Some(_) | None => &element.name,
        };
        let mut name = friendly_name(owner);
        // xml:lang becomes part of the name
        if let Some(lang) = language {
            name.push_str(&format!(" ({})", lang.value));
        }
        metadata.add("XMP", &name, value);
        count += 1;
        // Row cap reached: stop everything
        if count >= MAX_ROWS {
            return;
        }
    }
}
