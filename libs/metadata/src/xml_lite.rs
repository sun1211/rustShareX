//! A small non-validating XML reader with namespace resolution, enough for XMP packets.
//!
//! Original: `XDocument` with `DtdProcessing.Prohibit`, no resolver and a 16M character cap.
//! Ported from: `$TS packages/core/src/formats/metadata/xml-lite.ts`.
//! Elements live in an arena in document order (parents always precede their children), so there is no recursion.

/// Malformed input, like `XmlException`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct XmlLiteError;

/// The namespace of the reserved `xml:` prefix.
pub(crate) const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";
/// The namespace given to `xmlns` declarations.
const XMLNS_NAMESPACE: &str = "http://www.w3.org/2000/xmlns/";
/// Document cap in characters (original: `MaxCharactersInDocument`).
const MAX_XML_CHARACTERS: usize = 16 * 1024 * 1024;
/// Element nesting cap; deeper documents are rejected so hostile input cannot exhaust memory.
const MAX_DEPTH: usize = 256;

/// A namespace-qualified name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct XmlName {
    /// Resolved namespace URI ("" for none).
    pub namespace: String,
    /// Local part.
    pub local: String,
}

/// One attribute.
#[derive(Debug, Clone)]
pub(crate) struct XmlAttribute {
    /// Qualified name.
    pub name: XmlName,
    /// Decoded value.
    pub value: String,
    /// True for `xmlns` / `xmlns:p` declarations.
    pub is_namespace_declaration: bool,
}

/// One element.
#[derive(Debug, Clone)]
pub(crate) struct XmlElement {
    /// Qualified name.
    pub name: XmlName,
    /// Attributes in source order.
    pub attributes: Vec<XmlAttribute>,
    /// Arena indices of the child elements.
    pub children: Vec<usize>,
    /// Text and CDATA directly inside the element (leaf elements' `XElement.Value`).
    pub text: String,
    /// Arena index of the parent.
    pub parent: Option<usize>,
    /// Namespace declarations made on this element: (prefix, uri).
    declarations: Vec<(String, String)>,
}

/// A parsed document; element 0 is the root and the order is document order.
#[derive(Debug, Clone, Default)]
pub(crate) struct XmlDocument {
    /// All elements, parents before children.
    pub elements: Vec<XmlElement>,
}

impl XmlDocument {
    /// The element at `index`.
    pub fn get(&self, index: usize) -> Option<&XmlElement> {
        self.elements.get(index)
    }

    /// The namespace bound to `prefix` as seen from element `from`, walking up the ancestors.
    fn lookup(&self, from: Option<usize>, prefix: &str) -> Option<&str> {
        let mut at = from;
        // Walk from the element to the root; the nearest declaration wins
        while let Some(index) = at {
            let element = self.elements.get(index)?;
            // This element's own declarations
            if let Some((_, uri)) = element.declarations.iter().find(|(p, _)| p == prefix) {
                return Some(uri.as_str());
            }
            at = element.parent;
        }
        None
    }

    /// Resolve a prefix to a namespace; unprefixed attributes have none, unprefixed elements use the default.
    fn resolve(&self, from: Option<usize>, prefix: &str, is_attribute: bool) -> Result<String, XmlLiteError> {
        // Unprefixed attributes never take the default namespace
        if prefix.is_empty() && is_attribute {
            return Ok(String::new());
        }
        // The xml prefix is predefined
        if prefix == "xml" {
            return Ok(XML_NAMESPACE.to_owned());
        }
        // A declared prefix resolves; an undeclared default prefix means no namespace; anything else is an error
        match self.lookup(from, prefix) {
            Some(uri) => Ok(uri.to_owned()),
            None if prefix.is_empty() => Ok(String::new()),
            None => Err(XmlLiteError),
        }
    }
}

/// `(prefix, local)` of a qualified name.
fn split_name(qualified: &str) -> (&str, &str) {
    // Everything before the first colon is the prefix
    match qualified.split_once(':') {
        Some((prefix, local)) => (prefix, local),
        None => ("", qualified),
    }
}

/// Replace the five predefined entities and numeric character references; unknown entities are an error.
fn decode_entities(text: &str) -> Result<String, XmlLiteError> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    // Copy plain text and expand each `&body;`
    while let Some(amp) = rest.find('&') {
        out.push_str(rest.get(..amp).unwrap_or(""));
        let after = rest.get(amp + 1..).unwrap_or("");
        // An ampersand without a closing semicolon is plain text
        let Some(semi) = after.find(';') else {
            out.push('&');
            rest = after;
            continue;
        };
        let body = after.get(..semi).unwrap_or("");
        let next = after.get(semi + 1..).unwrap_or("");
        // Numeric references: hexadecimal, then decimal
        if let Some(hex) = body.strip_prefix("#x") {
            // Only hex digits form a reference; otherwise the text stays as written
            if !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()) {
                out.push(
                    u32::from_str_radix(hex, 16)
                        .ok()
                        .and_then(char::from_u32)
                        .ok_or(XmlLiteError)?,
                );
                rest = next;
                continue;
            }
        } else if let Some(dec) = body.strip_prefix('#') {
            // Only decimal digits form a reference
            if !dec.is_empty() && dec.chars().all(|c| c.is_ascii_digit()) {
                out.push(
                    dec.parse::<u32>()
                        .ok()
                        .and_then(char::from_u32)
                        .ok_or(XmlLiteError)?,
                );
                rest = next;
                continue;
            }
        } else if !body.is_empty() && body.chars().all(|c| c.is_ascii_alphabetic()) {
            // Named entities: only the five predefined ones exist without a DTD
            out.push(match body {
                "lt" => '<',
                "gt" => '>',
                "amp" => '&',
                "quot" => '"',
                "apos" => '\'',
                // Only the five predefined entities exist
                _ => return Err(XmlLiteError),
            });
            rest = next;
            continue;
        }
        // Not an entity: keep the ampersand and go on after it
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    Ok(out)
}

/// The text from byte `i` on (empty when `i` is out of range or inside a character).
fn rest_of(text: &str, i: usize) -> &str {
    text.get(i..).unwrap_or("")
}

/// The raw attributes of a start tag and the position after the tag.
struct StartTag {
    /// Qualified element name.
    name: String,
    /// (qualified name, decoded value) pairs.
    attributes: Vec<(String, String)>,
    /// True for `<a/>`.
    self_closing: bool,
    /// Byte position after `>`.
    end: usize,
}

/// Parse the start tag that begins at `i` (`text[i] == '<'`).
fn parse_start_tag(text: &str, i: usize) -> Result<StartTag, XmlLiteError> {
    let body = rest_of(text, i + 1);
    // The name runs to white space, "/" or ">"
    let name_len = body
        .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
        .unwrap_or(body.len());
    // An empty name is not a start tag
    if name_len == 0 {
        return Err(XmlLiteError);
    }
    let name = body.get(..name_len).unwrap_or("").to_owned();
    let mut p = i + 1 + name_len;
    let mut attributes = Vec::new();
    // Read attributes until the tag ends
    loop {
        let here = rest_of(text, p);
        let trimmed = here.trim_start();
        p += here.len() - trimmed.len();
        // The tag never ends
        if trimmed.is_empty() {
            return Err(XmlLiteError);
        }
        // ">" or "/>" ends the start tag
        if trimmed.starts_with("/>") {
            return Ok(StartTag {
                name,
                attributes,
                self_closing: true,
                end: p + 2,
            });
        }
        // A plain ">" closes the start tag
        if trimmed.starts_with('>') {
            // The element stays open
            return Ok(StartTag {
                name,
                attributes,
                self_closing: false,
                end: p + 1,
            });
        }
        // name = "value" or name = 'value'
        let attr_len = trimmed
            .find(|c: char| c.is_whitespace() || c == '=' || c == '/' || c == '>')
            .unwrap_or(trimmed.len());
        // An attribute needs a name
        if attr_len == 0 {
            return Err(XmlLiteError);
        }
        let attr_name = trimmed.get(..attr_len).unwrap_or("").to_owned();
        let after_name = trimmed.get(attr_len..).unwrap_or("").trim_start();
        // Then "=" and an optional run of white space
        let Some(after_eq) = after_name.strip_prefix('=') else {
            return Err(XmlLiteError);
        };
        let quoted = after_eq.trim_start();
        // The value must be quoted with " or '
        let quote = quoted
            .chars()
            .next()
            .filter(|c| *c == '"' || *c == '\'')
            .ok_or(XmlLiteError)?;
        let inner = quoted.get(1..).unwrap_or("");
        let close = inner.find(quote).ok_or(XmlLiteError)?;
        attributes.push((attr_name, decode_entities(inner.get(..close).unwrap_or(""))?));
        // Advance past the whole attribute (everything consumed up to the closing quote)
        p = text.len() - inner.len() + close + 1;
    }
}

/// Parse one XML document into an arena of elements.
pub(crate) fn parse_xml(text: &str) -> Result<XmlDocument, XmlLiteError> {
    // 1. Size cap (original: MaxCharactersInDocument)
    if text.chars().count() > MAX_XML_CHARACTERS {
        return Err(XmlLiteError);
    }
    let mut doc = XmlDocument::default();
    let mut current: Option<usize> = None;
    let mut have_root = false;
    let mut depth = 0usize;
    let mut i = 0usize;
    // 2. Walk the text token by token: tags, comments, CDATA, processing instructions, character data
    while i < text.len() {
        let here = rest_of(text, i);
        let lt = here.find('<');
        // Character data before the next tag belongs to the open element
        if lt != Some(0) {
            let chunk = here.get(..lt.unwrap_or(here.len())).unwrap_or("");
            // Text inside an element is decoded and kept; outside the root only white space is allowed
            match current.and_then(|c| doc.elements.get_mut(c)) {
                Some(element) => element.text.push_str(&decode_entities(chunk)?),
                None if !chunk.trim().is_empty() => return Err(XmlLiteError),
                None => {}
            }
            // No more tags
            let Some(offset) = lt else { break };
            i += offset;
        }
        let at = rest_of(text, i);
        // Comments are skipped
        if let Some(body) = at.strip_prefix("<!--") {
            // A comment must end
            let end = body.find("-->").ok_or(XmlLiteError)?;
            i += 4 + end + 3;
        } else if let Some(body) = at.strip_prefix("<![CDATA[") {
            // CDATA must end and sit inside an element
            let end = body.find("]]>").ok_or(XmlLiteError)?;
            let element = current
                .and_then(|c| doc.elements.get_mut(c))
                .ok_or(XmlLiteError)?;
            element.text.push_str(body.get(..end).unwrap_or(""));
            i += 9 + end + 3;
        } else if let Some(body) = at.strip_prefix("<?") {
            // A processing instruction must end
            let end = body.find("?>").ok_or(XmlLiteError)?;
            i += 2 + end + 2;
        } else if at.starts_with("<!") {
            // DOCTYPE and other declarations: DTD processing is prohibited (entity expansion attacks)
            return Err(XmlLiteError);
        } else if let Some(body) = at.strip_prefix("</") {
            // An end tag needs an open element and a closing ">"
            let end = body.find('>').ok_or(XmlLiteError)?;
            let open = current.ok_or(XmlLiteError)?;
            let (prefix, local) = split_name(body.get(..end).unwrap_or("").trim());
            let resolved = doc.resolve(Some(open), prefix, false)?;
            let element = doc.get(open).ok_or(XmlLiteError)?;
            // It must close the element that is open
            if element.name.local != local || element.name.namespace != resolved {
                return Err(XmlLiteError);
            }
            current = element.parent;
            depth = depth.saturating_sub(1);
            i += 2 + end + 1;
        } else {
            // 3. Start tag: name, attributes, optional "/" before ">"
            let tag = parse_start_tag(text, i)?;
            i = tag.end;
            // Namespace declarations first: they apply to the element's own name and attributes
            let declarations: Vec<(String, String)> = tag
                .attributes
                .iter()
                // Default namespace or a prefixed declaration
                .filter_map(|(q, v)| match (q.as_str(), q.strip_prefix("xmlns:")) {
                    ("xmlns", _) => Some((String::new(), v.clone())),
                    (_, Some(prefix)) => Some((prefix.to_owned(), v.clone())),
                    _ => None,
                })
                .collect();
            let index = doc.elements.len();
            // The element is added before resolving so its own declarations are in scope
            doc.elements.push(XmlElement {
                name: XmlName {
                    namespace: String::new(),
                    local: String::new(),
                },
                attributes: Vec::new(),
                children: Vec::new(),
                text: String::new(),
                parent: current,
                declarations,
            });
            let (prefix, local) = split_name(&tag.name);
            let namespace = doc.resolve(Some(index), prefix, false)?;
            let mut attributes = Vec::with_capacity(tag.attributes.len());
            // Resolve every attribute name in the element's scope
            for (qualified, value) in &tag.attributes {
                let is_decl = qualified == "xmlns" || qualified.starts_with("xmlns:");
                let (attr_prefix, attr_local) = split_name(qualified);
                // Declarations live in the xmlns namespace; other attributes are resolved by prefix
                let attr_ns = if is_decl {
                    XMLNS_NAMESPACE.to_owned()
                } else {
                    doc.resolve(Some(index), attr_prefix, true)?
                };
                attributes.push(XmlAttribute {
                    name: XmlName {
                        namespace: attr_ns,
                        local: attr_local.to_owned(),
                    },
                    value: value.clone(),
                    is_namespace_declaration: is_decl,
                });
            }
            // Fill in the resolved names
            if let Some(element) = doc.elements.get_mut(index) {
                element.name = XmlName {
                    namespace,
                    local: local.to_owned(),
                };
                element.attributes = attributes;
            }
            // The first element is the root; a second root is an error; others attach to the open element
            match current.and_then(|c| doc.elements.get_mut(c)) {
                Some(parent) => parent.children.push(index),
                None if have_root => return Err(XmlLiteError),
                None => have_root = true,
            }
            // Self-closing elements do not become the current element
            if !tag.self_closing {
                depth += 1;
                // Hostile nesting is rejected
                if depth > MAX_DEPTH {
                    return Err(XmlLiteError);
                }
                current = Some(index);
            }
        }
    }
    // A root element must exist and every element must be closed
    if !have_root || current.is_some() {
        return Err(XmlLiteError);
    }
    Ok(doc)
}
