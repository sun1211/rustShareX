//! Small XML readers for the destinations that answer XML (Photobucket, Flickr, SendSpace, MediaFire …).
//!
//! Original: `System.Xml.XPath` use in the uploaders. Ported from: `$TS destinations/xml.ts`.

use sxd_document::parser;
use sxd_xpath::nodeset::Node;
use sxd_xpath::{Context, Factory, Value};

/// The text of the first node an XPath selects over XML text; `None` for XML that is not well-formed or no match.
pub fn xml_text(xml: &str, expression: &str) -> Option<String> {
    // sxd-xpath panics on a name test with an unbound prefix; an answer from a server must never crash the upload
    std::panic::catch_unwind(|| select_first(xml, expression)).ok()?
}

/// The evaluation itself, split out so the caller can contain the dependency's panic.
fn select_first(xml: &str, expression: &str) -> Option<String> {
    let package = parser::parse(xml).ok()?;
    let document = package.as_document();
    let xpath = Factory::new().build(expression).ok().flatten()?;
    let value = xpath.evaluate(&Context::new(), document.root()).ok()?;
    // Only a node set can be empty; other results are their own string value
    match value {
        // The first node in document order: an attribute gives its value, others their text content
        Value::Nodeset(set) => set.document_order_first().map(|node| match node {
            Node::Attribute(attribute) => attribute.value().to_owned(),
            Node::Root(_)
            | Node::Element(_)
            | Node::Text(_)
            | Node::Comment(_)
            | Node::Namespace(_)
            | Node::ProcessingInstruction(_) => node.string_value(),
        }),
        Value::Boolean(_) | Value::Number(_) | Value::String(_) => Some(value.string()),
    }
}
