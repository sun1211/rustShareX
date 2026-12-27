//! `multipart/form-data` encoding with a computable length.
//!
//! Original: `RequestHelpers.SendRequestMultiPart`. Ported from: `$TS packages/core/src/formats/http/multipart.ts`.
//!
//! The body is a list of segments: small byte chunks the codec built and the file bodies the transport streams itself,
//! so a large file is never copied into memory here.

/// A text field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// Field name.
    pub name: String,
    /// Field value.
    pub value: String,
}

/// Where a file's bytes come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileBody {
    /// All bytes in memory.
    Bytes(Vec<u8>),
    /// Streamed by the transport; `length` is needed for the total to be computable (progress).
    Stream {
        /// Byte count when known.
        length: Option<u64>,
    },
}

/// A file part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    /// Field name.
    pub name: String,
    /// File name sent to the server.
    pub file_name: String,
    /// MIME type.
    pub content_type: String,
    /// The bytes.
    pub body: FileBody,
}

/// One part of the form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// A text field.
    Field(Field),
    /// A file.
    File(File),
}

/// One piece of the encoded body, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    /// Bytes the codec built (boundaries, headers, field values, in-memory files).
    Bytes(Vec<u8>),
    /// The streamed body of part number `part` (an index into the parts list).
    Stream {
        /// Index into the parts list.
        part: usize,
    },
}

/// An encoded multipart body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Multipart {
    /// `multipart/form-data; boundary=…`.
    pub content_type: String,
    /// Total length; `None` when a streamed file has no known length.
    pub content_length: Option<u64>,
    /// The body in order.
    pub segments: Vec<Segment>,
}

/// Quotes in names would end the header value early; escape them the way browsers do, and flatten line breaks.
fn quote(text: &str) -> String {
    text.replace('"', "%22").replace(['\r', '\n'], " ")
}

/// The part header (for a field, the value is inside it).
fn header_of(boundary: &str, part: &Part) -> Vec<u8> {
    match part {
        Part::File(file) => format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n",
            quote(&file.name),
            quote(&file.file_name),
            file.content_type
        ),
        Part::Field(field) => {
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{}\"\r\n\r\n{}", quote(&field.name), field.value)
        }
    }
    .into_bytes()
}

/// The length of a part's body; a field's value is already inside its header chunk.
fn body_length(part: &Part) -> Option<u64> {
    match part {
        Part::Field(_) => Some(0),
        Part::File(file) => match &file.body {
            FileBody::Bytes(bytes) => u64::try_from(bytes.len()).ok(),
            FileBody::Stream { length } => *length,
        },
    }
}

/// Encodes `parts` with `boundary`.
pub fn create_multipart(parts: &[Part], boundary: &str) -> Multipart {
    let closing = format!("--{boundary}--\r\n").into_bytes();
    let crlf = b"\r\n".to_vec();
    // Total = closing boundary + for each part: header + body + CRLF; unknown if any streamed file has no length
    let mut total: Option<u64> = u64::try_from(closing.len()).ok();
    let mut segments = Vec::new();
    // Account for each part's header, body and trailing CRLF
    for (index, part) in parts.iter().enumerate() {
        let header = header_of(boundary, part);
        let fixed = u64::try_from(header.len().saturating_add(crlf.len())).ok();
        // Unknown when any part's length is unknown or the sum overflows
        total = match (total, fixed, body_length(part)) {
            (Some(t), Some(f), Some(b)) => t.checked_add(f).and_then(|t| t.checked_add(b)),
            _ => None,
        };
        segments.push(Segment::Bytes(header));
        // Only files have a body; a field's value is already in its header
        if let Part::File(file) = part {
            // In-memory bytes are copied in, streamed bodies are referenced
            match &file.body {
                FileBody::Bytes(bytes) => segments.push(Segment::Bytes(bytes.clone())),
                FileBody::Stream { .. } => segments.push(Segment::Stream { part: index }),
            }
        }
        segments.push(Segment::Bytes(crlf.clone()));
    }
    segments.push(Segment::Bytes(closing));
    Multipart {
        content_type: format!("multipart/form-data; boundary={boundary}"),
        content_length: total,
        segments,
    }
}

impl Multipart {
    /// All bytes when no segment is streamed (tests, small bodies); `None` otherwise.
    pub fn to_bytes(&self) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        // A streamed segment cannot be resolved here
        for segment in &self.segments {
            // Byte segments are appended, a stream makes the whole body unresolvable
            match segment {
                Segment::Bytes(bytes) => out.extend_from_slice(bytes),
                // Streams cannot be read here
                Segment::Stream { .. } => return None,
            }
        }
        Some(out)
    }

    /// The body of a form with one streamed file, whose bytes are `file`: one buffer of the final size, filled in one pass.
    pub fn fill(&self, file: &[u8]) -> Vec<u8> {
        // The exact size, so that the buffer never grows; an unknown one starts empty
        let length = self
            .content_length
            .and_then(|length| usize::try_from(length).ok());
        let mut out = Vec::with_capacity(length.unwrap_or(0));
        // The segments in order
        for segment in &self.segments {
            // The file goes where its segment stands
            match segment {
                Segment::Bytes(bytes) => out.extend_from_slice(bytes),
                Segment::Stream { .. } => out.extend_from_slice(file),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(body: FileBody) -> Part {
        Part::File(File {
            name: "f".into(),
            file_name: "f".into(),
            content_type: "x".into(),
            body,
        })
    }

    /// Covers: [F-UP-01]
    #[test]
    fn encodes_fields_and_a_file_with_a_computable_length() {
        // Ported: formats-http.test.ts "multipart › encodes fields and a file with a computable length"
        let parts = [
            Part::Field(Field {
                name: "key".into(),
                value: "v".into(),
            }),
            Part::File(File {
                name: "file".into(),
                file_name: "a\"b.png".into(),
                content_type: "image/png".into(),
                body: FileBody::Bytes(vec![1, 2, 3]),
            }),
        ];
        let body = create_multipart(&parts, "BOUND");
        let bytes = body.to_bytes().unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        assert_eq!(body.content_type, "multipart/form-data; boundary=BOUND");
        assert_eq!(body.content_length, u64::try_from(bytes.len()).ok());
        assert!(text.contains("Content-Disposition: form-data; name=\"key\"\r\n\r\nv\r\n"));
        assert!(text.contains("filename=\"a%22b.png\""));
        assert!(text.ends_with("--BOUND--\r\n"));
    }

    /// Covers: [F-UP-01]
    #[test]
    fn streams_files_and_reports_unknown_length_without_a_declared_size() {
        // Ported: formats-http.test.ts "multipart › streams files and reports unknown length…"
        let unknown = create_multipart(&[file(FileBody::Stream { length: None })], "B");
        assert_eq!(unknown.content_length, None);
        assert_eq!(unknown.to_bytes(), None);
        // With a declared length the total equals header + 3 stream bytes + CRLF + closing boundary
        let known = create_multipart(&[file(FileBody::Stream { length: Some(3) })], "B");
        let fixed: usize = known
            .segments
            .iter()
            // Count only the bytes the codec holds
            .map(|s| match s {
                Segment::Bytes(b) => b.len(),
                Segment::Stream { .. } => 0,
            })
            .sum();
        assert_eq!(known.content_length, u64::try_from(fixed + 3).ok());
        assert!(known.segments.contains(&Segment::Stream { part: 0 }));
    }

    /// Covers: [F-UP-01] (PLAN-001 R1, R2)
    #[test]
    fn a_streamed_file_fills_to_the_same_bytes() {
        let field = || {
            Part::Field(Field {
                name: "k".into(),
                value: "v".into(),
            })
        };
        // A file with bytes and an empty one, with the body as it goes over the wire
        for (data, wire) in [
            (
                &b"abc"[..],
                "--B\r\nContent-Disposition: form-data; name=\"k\"\r\n\r\nv\r\n--B\r\nContent-Disposition: form-data; name=\"f\"; filename=\"f\"\r\nContent-Type: x\r\n\r\nabc\r\n--B--\r\n",
            ),
            (
                b"",
                "--B\r\nContent-Disposition: form-data; name=\"k\"\r\n\r\nv\r\n--B\r\nContent-Disposition: form-data; name=\"f\"; filename=\"f\"\r\nContent-Type: x\r\n\r\n\r\n--B--\r\n",
            ),
        ] {
            let copied = create_multipart(&[field(), file(FileBody::Bytes(data.to_vec()))], "B");
            let length = u64::try_from(data.len()).ok();
            let streamed = create_multipart(&[field(), file(FileBody::Stream { length })], "B");
            let filled = streamed.fill(data);
            assert_eq!(String::from_utf8_lossy(&filled), wire);
            assert_eq!(copied.to_bytes().as_ref(), Some(&filled));
            // The buffer was made in its final size, it never grew
            assert_eq!(filled.capacity(), filled.len());
        }
    }

    /// Covers: [F-UP-01]
    #[test]
    fn edge_cases() {
        // Edge: no parts is just the closing boundary; line breaks in names are flattened
        let empty = create_multipart(&[], "B");
        assert_eq!(empty.to_bytes(), Some(b"--B--\r\n".to_vec()));
        assert_eq!(empty.content_length, Some(7));
        let odd = create_multipart(
            &[Part::Field(Field {
                name: "a\r\nb".into(),
                value: String::new(),
            })],
            "B",
        );
        let text = String::from_utf8_lossy(&odd.to_bytes().unwrap_or_default()).into_owned();
        assert!(text.contains("name=\"a  b\""));
    }
}
