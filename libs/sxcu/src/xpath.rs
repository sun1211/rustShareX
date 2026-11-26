//! XPath 1.0 over the response text (`{xml:…}`).
//!
//! Original: `System.Xml.XPath` use in `XmlFunction`. Ported from: `$TS functions.ts` (`xpath` + `@xmldom/xmldom`).

use sxd_document::parser;
use sxd_xpath::nodeset::Node;
use sxd_xpath::{Context, Factory, Value};

/// The string value of the first match of `expression` in `xml`; `None` when nothing matches or the XML or the
/// expression is not valid (the original's tolerant DOM parser yields no node either).
pub fn select_first(xml: &str, expression: &str) -> Option<String> {
    // sxd-xpath panics on a name test with an unbound prefix (`a:b`); hostile templates must not crash, so a
    // panic is treated as "no match"
    std::panic::catch_unwind(|| select_first_inner(xml, expression)).ok()?
}

/// The evaluation itself, split out so the caller can contain the dependency's panic.
fn select_first_inner(xml: &str, expression: &str) -> Option<String> {
    let package = parser::parse(xml).ok()?;
    let document = package.as_document();
    let xpath = Factory::new().build(expression).ok().flatten()?;
    let context = Context::new();
    let value = xpath.evaluate(&context, document.root()).ok()?;
    // The result kind decides how it becomes text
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
        // A non-node result (`count()`, `string()`) is its own string value
        Value::Boolean(_) | Value::Number(_) | Value::String(_) => Some(value.string()),
    }
}
