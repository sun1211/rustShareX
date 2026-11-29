//! Oracle replay: metadata readers, strippers and format helpers against `$TS` results (`fixtures/oracle/metadata`).
//! The input files are the `$TS` builders' bytes, so the Rust fixture builders are not involved. Damaged copies (cut, one byte
//! changed, zeroed range) must give the same rows or the same failure.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::Value;
use sx_metadata::{
    MetadataFileInfo, MetadataFormat, Patch, StripOutcome, bytes_source, can_strip_metadata,
    detect_metadata_format, dot_net_double, format_custom, format_metadata_file_size, metadata_format_name,
    metadata_mime_type, plan_strip_metadata, read_metadata,
};

const READ: &str = include_str!("../../../fixtures/oracle/metadata/read.json");
const STRIP: &str = include_str!("../../../fixtures/oracle/metadata/strip.json");
const FORMATS: &str = include_str!("../../../fixtures/oracle/metadata/formats.json");

/// Decodes a lowercase hex string.
fn unhex(text: &str) -> Vec<u8> {
    // Two digits per byte
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).unwrap())
        .collect()
}

/// The extension of a file name, with its dot.
fn ext(name: &str) -> String {
    name.rfind('.').map(|i| name[i..].to_owned()).unwrap_or_default()
}

/// Reads rows the way the exporter prints them; `None` when the reader fails.
fn rows(data: &[u8], name: &str) -> Option<Vec<String>> {
    let info = MetadataFileInfo {
        name: name.to_owned(),
        extension: ext(name),
        created_ms: None,
        modified_ms: None,
        offset_minutes: 0,
    };
    // A failure is a `None`, like the exporter's catch
    read_metadata(&bytes_source(data), &info, None)
        .ok()
        .map(|values| {
            values
                .iter()
                .map(|v| format!("{} | {} | {}", v.group, v.tag, v.value))
                .collect()
        })
}

/// Compares one read with the `$TS` cell: the rows, or the failure text of `$TS`.
fn check_rows(got: Option<Vec<String>>, cell: &Value, label: &str) {
    // A string cell is a `$TS` failure
    if let Some(message) = cell.as_str() {
        // `$TS` throws when it prints a zero-denominator GPS value (`formatCustom(NaN)`); the original prints "NaN", and so does Rust
        if message.contains("BigInt") {
            assert!(
                got.is_some_and(|r| r.iter().any(|l| l.contains("NaN"))),
                "{label}"
            );
        } else {
            assert!(got.is_none(), "{label}: $TS failed with {message}");
        }
        // The `$TS` throw is accounted for; this row is done
        return;
    }
    assert_eq!(got, want_rows(cell), "{label}");
}

/// The expected rows of a JSON cell.
fn want_rows(v: &Value) -> Option<Vec<String>> {
    v.as_array()
        .map(|a| a.iter().map(|s| s.as_str().unwrap().to_owned()).collect())
}

/// Covers: [F-T-06]
#[test]
fn whole_and_damaged_files_read_like_ts() {
    let doc: Value = serde_json::from_str(READ).unwrap();
    let files: Vec<(String, Vec<u8>)> = doc["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["name"].as_str().unwrap().to_owned(),
                unhex(f["data"].as_str().unwrap()),
            )
        })
        .collect();
    // Whole files
    for row in doc["whole"].as_array().unwrap() {
        let (name, data) = &files[row[0].as_u64().unwrap() as usize];
        check_rows(rows(data, name), &row[1], &format!("whole {name}"));
    }
    let damaged = doc["damaged"].as_array().unwrap();
    // Damaged copies: cut to a length, one byte set, or a zeroed range
    for row in damaged {
        let (name, data) = &files[row[0].as_u64().unwrap() as usize];
        let pos = row[2].as_u64().unwrap() as usize;
        let mut copy = data.clone();
        // Rebuild the copy from the recorded operation
        match row[1].as_str().unwrap() {
            "cut" => copy.truncate(pos),
            "set" => copy[pos] = row[3].as_u64().unwrap() as u8,
            // A zeroed range of the recorded length (cut at the end of the file)
            _ => {
                let end = (pos + row[3].as_u64().unwrap() as usize).min(copy.len());
                copy[pos..end].fill(0);
            }
        }
        check_rows(rows(&copy, name), &row[4], &format!("{name} {} at {pos}", row[1]));
    }
    assert_eq!(files.len(), 8);
    assert_eq!(damaged.len(), expected_damaged(&doc));
}

/// The number of damaged copies the exporter wrote: the distinct cut lengths per file plus 60 byte sets and 10 zeroed ranges.
fn expected_damaged(doc: &Value) -> usize {
    let mut expected = 0;
    // Count the distinct lengths exactly like the exporter built them
    for f in doc["files"].as_array().unwrap() {
        let len = f["data"].as_str().unwrap().len() / 2;
        let mut lengths: std::collections::BTreeSet<usize> = (0..=48.min(len)).collect();
        // The spread of 24 more cuts over the file
        lengths.extend((1..=24).map(|k| len * k / 25));
        expected += lengths.len() + 70;
    }
    expected
}

/// Covers: [F-T-06]
#[test]
fn strip_plans_match_the_ts_plans() {
    let read: Value = serde_json::from_str(READ).unwrap();
    let files: Vec<(String, Vec<u8>)> = read["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["name"].as_str().unwrap().to_owned(),
                unhex(f["data"].as_str().unwrap()),
            )
        })
        .collect();
    let doc: Value = serde_json::from_str(STRIP).unwrap();
    let all = doc["rows"].as_array().unwrap();
    // Each recorded plan: rewrite, patch list, or the failure message
    for row in all {
        let (name, data) = &files[row[0].as_u64().unwrap() as usize];
        let copy = &data[..row[1].as_u64().unwrap() as usize];
        let got = plan_strip_metadata(&bytes_source(copy), &ext(name), None);
        // Each expected outcome pairs with the planner's answer
        match (row[2].as_str().unwrap(), got) {
            ("rewrite", Ok(StripOutcome::Rewrite { output })) => {
                assert_eq!(
                    output.map(|o| o.iter().map(|b| format!("{b:02x}")).collect::<String>()),
                    row[3].as_str().map(str::to_owned),
                    "row {row}"
                );
            }
            ("patch", Ok(StripOutcome::Patch { patches })) => {
                let want = row[3].as_array().unwrap();
                assert_eq!(patches.len(), want.len(), "row {row}");
                // Patches in order
                for (p, w) in patches.iter().zip(want) {
                    // Each patch kind compares its own fields
                    match p {
                        Patch::Bytes { offset, bytes } => {
                            assert_eq!(*offset, w[0].as_u64().unwrap(), "row {row}");
                            assert_eq!(
                                bytes.iter().map(|b| format!("{b:02x}")).collect::<String>(),
                                w[1].as_str().unwrap(),
                                "row {row}"
                            );
                        }
                        Patch::Zeros { offset, count } => assert_eq!(
                            (*offset, *count),
                            (w[0].as_u64().unwrap(), w[1].as_u64().unwrap()),
                            "row {row}"
                        ),
                    }
                }
            }
            ("error", Err(e)) => assert_eq!(e.to_string(), row[3].as_str().unwrap(), "row {row}"),
            (kind, other) => panic!("row {row}: {kind} expected, got {other:?}"),
        }
    }
    assert_eq!(all.len(), 8 * 5);
}

/// Covers: [F-T-06]
#[test]
fn number_and_format_helpers_match_ts() {
    let doc: Value = serde_json::from_str(FORMATS).unwrap();
    // Custom numeric formatting
    for row in doc["custom"].as_array().unwrap() {
        let value: f64 = row[0].as_str().unwrap().parse().unwrap();
        let got = format_custom(
            value,
            row[1].as_u64().unwrap() as usize,
            row[2].as_u64().unwrap() as usize,
            row[3].as_u64().unwrap() as usize,
        );
        assert_eq!(got, row[4].as_str().unwrap(), "custom {row}");
    }
    // Shortest round-trip doubles (NaN and the infinities included)
    for row in doc["dots"].as_array().unwrap() {
        let text = row[0].as_str().unwrap();
        // The cell names the special values
        let value: f64 = match text {
            "NaN" => f64::NAN,
            "Infinity" => f64::INFINITY,
            other => other.parse().unwrap(),
        };
        assert_eq!(dot_net_double(value), row[1].as_str().unwrap(), "dot {row}");
    }
    // File sizes
    for row in doc["sizes"].as_array().unwrap() {
        assert_eq!(
            format_metadata_file_size(row[0].as_f64().unwrap() as u64),
            row[1].as_str().unwrap(),
            "size {row}"
        );
    }
    let formats = doc["formats"].as_array().unwrap();
    // Detection, names, mime types and strip support per header and extension
    for row in formats {
        // Each header name stands for its magic bytes
        let header: &[u8] = match row[0].as_str().unwrap() {
            "jpeg" => &[0xff, 0xd8, 0xff],
            "png" => &[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a],
            "gif" => &[0x47, 0x49, 0x46, 0x38, 0x39, 0x61],
            "bmp" => &[0x42, 0x4d],
            "tiff" => &[0x49, 0x49, 0x2a, 0x00],
            "webp" => &[0x52, 0x49, 0x46, 0x46, 0, 0, 0, 0, 0x57, 0x45, 0x42, 0x50],
            "avi" => &[0x52, 0x49, 0x46, 0x46, 0, 0, 0, 0, 0x41, 0x56, 0x49, 0x20],
            "ico" => &[0, 0, 1, 0],
            "mp4" => &[0, 0, 0, 0x18, 0x66, 0x74, 0x79, 0x70, 0x69, 0x73, 0x6f, 0x6d],
            "mkv" => &[0x1a, 0x45, 0xdf, 0xa3],
            "asf" => &[0x30, 0x26, 0xb2, 0x75, 0x8e, 0x66, 0xcf, 0x11],
            "none" => &[1, 2, 3],
            _ => &[],
        };
        let extension = row[1].as_str().unwrap();
        let format: MetadataFormat = detect_metadata_format(header, extension);
        assert_eq!(format!("{format:?}"), row[2].as_str().unwrap(), "format {row}");
        assert_eq!(
            metadata_format_name(format, extension),
            row[3].as_str().unwrap(),
            "name {row}"
        );
        assert_eq!(
            metadata_mime_type(format, extension),
            row[4].as_str().unwrap(),
            "mime {row}"
        );
        assert_eq!(
            u32::from(can_strip_metadata(format, extension)),
            row[5].as_u64().unwrap() as u32,
            "strip {row}"
        );
    }
    assert_eq!(formats.len(), 13 * 7);
}
