//! TIFF and EXIF IFD reader. Used for `.tif` files and for the EXIF blocks inside JPEG, PNG and WebP.
//! Values are decoded per TIFF type and then formatted per tag, exactly as the original names and prints them.
//!
//! Original: `TiffMetadataReader.cs`.
//! Ported from: `$TS packages/core/src/formats/metadata/tiff.ts`.

use std::collections::{HashMap, HashSet};

use crate::bytes::{
    ascii_string, byte, decode_text, i16be, i16le, i32be, i32le, sub, to_usize, u16be, u16le, u32be, u32le,
    u64be, u64le, utf16be_string, utf16le_string,
};
use crate::collector::MetadataCollector;
use crate::icc::read_icc;
use crate::number_format::{format_count, format_custom, to_decimal_string};
use crate::source::MetadataSource;
use crate::xmp::read_xmp;

/// Files above 256 MB get a notice instead of a read.
pub(crate) const MAXIMUM_TIFF_READ_SIZE: u64 = 256 * 1024 * 1024;

/// Original: `TiffMetadataReader.ReadFile`.
pub(crate) fn read_tiff_file(source: &dyn MetadataSource, metadata: &mut MetadataCollector) {
    // Large files are not read at all
    if source.size() > MAXIMUM_TIFF_READ_SIZE {
        metadata.add(
            "TIFF",
            "Metadata Notice",
            "The TIFF is too large for the built-in metadata reader.",
        );
        // Too large to parse
        return;
    }
    read_tiff(&source.read(0, source.size()), metadata, "TIFF");
}

/// How a TIFF type stored its numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NumberKind {
    /// BYTE/SHORT/LONG.
    Unsigned,
    /// SBYTE/SSHORT/SLONG.
    Signed,
    /// RATIONAL/FLOAT/DOUBLE.
    Float,
}

/// A decoded IFD entry value.
#[derive(Debug, Clone)]
enum TiffValue {
    /// ASCII text.
    Text(String),
    /// Raw bytes.
    Bytes(Vec<u8>),
    /// Numbers tagged with how the type stored them.
    Numbers(NumberKind, Vec<f64>),
}

/// Read an EXIF/TIFF block (`root_group` names the first IFD's group).
pub(crate) fn read_tiff(data: &[u8], metadata: &mut MetadataCollector, root_group: &str) {
    // Too short for a header
    if data.len() < 8 {
        return;
    }
    // 1. Byte order mark: "II" little-endian, "MM" big-endian
    let little = match (byte(data, 0), byte(data, 1)) {
        (0x49, 0x49) => true,
        (0x4d, 0x4d) => false,
        // Anything else is not a TIFF byte-order mark
        _ => return,
    };
    let mut parser = TiffParser {
        data,
        little,
        metadata,
        root_group,
        visited: HashSet::new(),
        gps: HashMap::new(),
    };
    parser.read();
}

/// IFD walker state.
struct TiffParser<'a> {
    /// The whole TIFF block.
    data: &'a [u8],
    /// Byte order.
    little: bool,
    /// Output.
    metadata: &'a mut MetadataCollector,
    /// Group of the first IFD.
    root_group: &'a str,
    /// IFD offsets already read (loop guard).
    visited: HashSet<usize>,
    /// GPS entries, kept for the combined position row.
    gps: HashMap<u64, TiffValue>,
}

/// Size in bytes of one component of a TIFF type (0 = unknown type).
fn component_size(kind: u64) -> usize {
    // Group the types by width
    match kind {
        1 | 2 | 6 | 7 => 1,
        3 | 8 => 2,
        4 | 9 | 11 | 13 => 4,
        5 | 10 | 12 => 8,
        _ => 0,
    }
}

impl TiffParser<'_> {
    /// Unsigned 16-bit at `o` in the file's byte order.
    fn u16(&self, o: usize) -> u64 {
        // Pick the byte order
        if self.little {
            u16le(self.data, o)
        } else {
            u16be(self.data, o)
        }
    }

    /// Unsigned 32-bit at `o` in the file's byte order.
    fn u32(&self, o: usize) -> u64 {
        // Pick the byte order
        if self.little {
            u32le(self.data, o)
        } else {
            u32be(self.data, o)
        }
    }

    /// Signed 16-bit at `o` in the file's byte order.
    fn i16(&self, o: usize) -> i64 {
        // Pick the byte order
        if self.little {
            i16le(self.data, o)
        } else {
            i16be(self.data, o)
        }
    }

    /// Signed 32-bit at `o` in the file's byte order.
    fn i32(&self, o: usize) -> i64 {
        // Pick the byte order
        if self.little {
            i32le(self.data, o)
        } else {
            i32be(self.data, o)
        }
    }

    /// IEEE single at `o`.
    fn f32(&self, o: usize) -> f64 {
        f64::from(f32::from_bits(u32::try_from(self.u32(o)).unwrap_or(0)))
    }

    /// IEEE double at `o`.
    fn f64(&self, o: usize) -> f64 {
        // Pick the byte order
        f64::from_bits(if self.little {
            u64le(self.data, o)
        } else {
            u64be(self.data, o)
        })
    }

    /// Walk the first IFD, the thumbnail IFD, then add the GPS position.
    fn read(&mut self) {
        // 2. Magic number 42, then the first IFD offset
        if self.u16(2) != 42 {
            return;
        }
        let first = to_usize(self.u32(4));
        // The byte-order label shown to the user
        let order = if self.little {
            "Little-endian (Intel)"
        } else {
            "Big-endian (Motorola)"
        };
        self.metadata.add(self.root_group, "Byte Order", order);
        // 3. Main IFD, then the next one (the thumbnail), then the GPS position computed from the GPS tags
        let next = self.read_ifd(first, self.root_group, 0);
        // A following IFD is the thumbnail
        if next > 0 {
            self.read_ifd(next, "Thumbnail", 0);
        }
        self.add_gps_position();
    }

    /// Read one IFD and return the offset of the next one (0 = none).
    fn read_ifd(&mut self, offset: usize, group: &str, depth: usize) -> usize {
        // Guards: depth limit, offsets outside the data, and loops (an IFD pointing back at itself)
        if depth > 8 || offset.saturating_add(2) > self.data.len() || !self.visited.insert(offset) {
            return 0;
        }
        let count = to_usize(self.u16(offset).min(4096));
        let mut position = offset + 2;
        // The entries must fit
        if position + count * 12 > self.data.len() {
            return 0;
        }
        let mut children: Vec<(String, usize)> = Vec::new();
        // 4. One 12-byte entry per tag: tag, type, count, value-or-offset
        for _ in 0..count {
            let entry = position;
            position += 12;
            let tag = self.u16(entry);
            let kind = self.u16(entry + 2);
            let value_count = self.u32(entry + 4);
            // Unknown type or oversized value
            let Some(raw) = self.read_value(entry, kind, value_count) else {
                continue;
            };
            // Pointer tags lead to child IFDs, read after this one
            let pointer = match &raw {
                TiffValue::Numbers(NumberKind::Unsigned, values) => {
                    values.first().map(|v| to_usize(float_to_u64(*v)))
                }
                TiffValue::Numbers(..) | TiffValue::Text(_) | TiffValue::Bytes(_) => None,
            };
            // Sub-IFD pointers are followed after the entry loop
            match (tag, pointer) {
                (0x8769, Some(at)) => {
                    children.push(("EXIF".to_owned(), at));
                    continue;
                }
                (0x8825, Some(at)) => {
                    children.push(("GPS".to_owned(), at));
                    continue;
                }
                (0xa005, Some(at)) => {
                    children.push(("Interoperability".to_owned(), at));
                    continue;
                }
                _ => {}
            }
            // SubIFDs: an array of offsets, at most 16
            if let (0x014a, TiffValue::Numbers(NumberKind::Unsigned, values)) = (tag, &raw) {
                // Each offset becomes "SubIFD n"
                for (index, sub_offset) in values.iter().take(16).enumerate() {
                    children.push((
                        format!("SubIFD {}", index + 1),
                        to_usize(float_to_u64(*sub_offset)),
                    ));
                }
                continue;
            }
            // GPS tags are kept for the combined position row
            if group == "GPS" {
                self.gps.insert(tag, raw.clone());
            }
            // Embedded XMP (700) and ICC profile (34675) have their own readers
            if let (0x02bc, TiffValue::Bytes(bytes)) = (tag, &raw) {
                read_xmp(bytes, self.metadata);
                continue;
            }
            // Tag 0x8773 is an embedded ICC profile
            if let (0x8773, TiffValue::Bytes(bytes)) = (tag, &raw) {
                read_icc(bytes, self.metadata);
                continue;
            }
            // Unnamed tags are not shown
            let Some(name) = tag_name(group, tag) else {
                continue;
            };
            // Values that format to nothing are skipped
            if let Some(value) = format_value(group, tag, &raw) {
                self.metadata.add(group, name, value);
            }
        }
        // 5. Child IFDs after the entries of this one
        for (child_group, child_offset) in children {
            self.read_ifd(child_offset, &child_group, depth + 1);
        }
        // 6. The 4 bytes after the entries point at the next IFD (0 = none)
        let next_position = offset + 2 + count * 12;
        // The pointer must lie inside the file
        if next_position + 4 <= self.data.len() {
            to_usize(self.u32(next_position))
        } else {
            0
        }
    }

    /// Decode an entry's value: inline when it fits 4 bytes, otherwise at the stored offset.
    fn read_value(&self, entry: usize, kind: u64, count: u64) -> Option<TiffValue> {
        let size = component_size(kind);
        // Unknown types, empty values and absurd counts are skipped
        if size == 0 || count == 0 || count > 1_000_000 {
            return None;
        }
        let count = to_usize(count);
        let byte_count = size * count;
        // Values above 32 MB are skipped
        if byte_count > 32 * 1024 * 1024 {
            return None;
        }
        // Values of up to 4 bytes live inside the entry itself
        let o = if byte_count <= 4 {
            entry + 8
        } else {
            to_usize(self.u32(entry + 8))
        };
        // The value must lie inside the data
        if o.saturating_add(byte_count) > self.data.len() {
            return None;
        }
        // Read `count` numbers of `width` bytes with `read`
        let each = |width: usize, read: &dyn Fn(usize) -> f64| -> Vec<f64> {
            (0..count).map(|i| read(o + i * width)).collect()
        };
        // Decode by TIFF type
        Some(match kind {
            1 | 6 | 7 => TiffValue::Bytes(sub(self.data, o, byte_count).to_vec()),
            2 => TiffValue::Text(decode_text(sub(self.data, o, byte_count))),
            3 | 13 => TiffValue::Numbers(NumberKind::Unsigned, each(2, &|at| u_to_f(self.u16(at)))),
            4 => TiffValue::Numbers(NumberKind::Unsigned, each(4, &|at| u_to_f(self.u32(at)))),
            5 => TiffValue::Numbers(
                NumberKind::Float,
                each(8, &|at| {
                    let d = self.u32(at + 4);
                    // A zero denominator is "undefined"
                    if d == 0 {
                        f64::NAN
                    } else {
                        u_to_f(self.u32(at)) / u_to_f(d)
                    }
                }),
            ),
            8 => TiffValue::Numbers(NumberKind::Signed, each(2, &|at| i_to_f(self.i16(at)))),
            9 => TiffValue::Numbers(NumberKind::Signed, each(4, &|at| i_to_f(self.i32(at)))),
            10 => TiffValue::Numbers(
                NumberKind::Float,
                each(8, &|at| {
                    let d = self.i32(at + 4);
                    // A zero denominator is "undefined"
                    if d == 0 {
                        f64::NAN
                    } else {
                        i_to_f(self.i32(at)) / i_to_f(d)
                    }
                }),
            ),
            11 => TiffValue::Numbers(NumberKind::Float, each(4, &|at| self.f32(at))),
            12 => TiffValue::Numbers(NumberKind::Float, each(8, &|at| self.f64(at))),
            // Unknown field types have no value
            _ => return None,
        })
    }

    /// GPS position row and an OpenStreetMap link from the latitude/longitude tags (all four must be present).
    fn add_gps_position(&mut self) {
        let text = |tag: u64| -> String {
            // Only text values count
            match self.gps.get(&tag) {
                Some(TiffValue::Text(t)) => t.clone(),
                Some(TiffValue::Bytes(b)) => decode_text(b),
                Some(TiffValue::Numbers(..)) | None => String::new(),
            }
        };
        let nums = |tag: u64| -> Vec<f64> {
            // Only numeric values count
            match self.gps.get(&tag) {
                Some(TiffValue::Numbers(_, values)) => values.clone(),
                Some(TiffValue::Text(_) | TiffValue::Bytes(_)) | None => Vec::new(),
            }
        };
        let (lat_ref, lat, lon_ref, lon) = (text(1), nums(2), text(3), nums(4));
        // Without all four values there is no position
        if lat_ref.is_empty() || lat.len() < 3 || lon_ref.is_empty() || lon.len() < 3 {
            return;
        }
        let at = |v: &[f64], i: usize| v.get(i).copied().unwrap_or(0.0);
        // Degrees + minutes/60 + seconds/3600, negative for S and W
        let mut latitude = at(&lat, 0) + at(&lat, 1) / 60.0 + at(&lat, 2) / 3600.0;
        let mut longitude = at(&lon, 0) + at(&lon, 1) / 60.0 + at(&lon, 2) / 3600.0;
        // South and west are negative
        if lat_ref.eq_ignore_ascii_case("s") {
            latitude = -latitude;
        }
        // West is negative
        if lon_ref.eq_ignore_ascii_case("w") {
            longitude = -longitude;
        }
        let la = format_custom(latitude, 0, 6, 1);
        let lo = format_custom(longitude, 0, 6, 1);
        self.metadata.add("GPS", "GPS Position", format!("{la}, {lo}"));
        self.metadata.add(
            "GPS",
            "Map",
            format!("https://www.openstreetmap.org/?mlat={la}&mlon={lo}#map=16/{la}/{lo}"),
        );
    }
}

/// Unsigned integer as a double (exact below 2^53).
fn u_to_f(v: u64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let f = v as f64;
    f
}

/// Signed integer as a double.
fn i_to_f(v: i64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let f = v as f64;
    f
}

/// A non-negative whole double as `u64` (saturating; NaN is 0).
fn float_to_u64(v: f64) -> u64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = v as u64;
    n
}

/// `Math.trunc` to an integer (saturating; NaN is 0).
fn trunc_i(v: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    let n = v.trunc() as i64;
    n
}

/// `0.###`.
fn f3(n: f64) -> String {
    format_custom(n, 0, 3, 1)
}

/// Whole number text (half away from zero).
fn whole(n: f64) -> String {
    to_decimal_string(n, 0)
}

/// Original: `FormatNumbers`: `0.#####` each, NaN as "undefined".
fn format_numbers(values: &[f64]) -> String {
    // One item per number
    values
        .iter()
        .map(|x| {
            // NaN has no number format
            if x.is_nan() {
                "undefined".to_owned()
            } else {
                format_custom(*x, 0, 5, 1)
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Degrees, minutes and seconds.
fn format_degrees(v: &[f64]) -> String {
    // Fewer than three parts fall back to the plain list
    if v.len() < 3 {
        return format_numbers(v);
    }
    let at = |i: usize| v.get(i).copied().unwrap_or(0.0);
    format!(
        "{}° {}' {}\"",
        to_decimal_string(at(0), 0),
        to_decimal_string(at(1), 0),
        format_custom(at(2), 0, 3, 1)
    )
}

/// GPS time stamp as `hh:mm:ss.### UTC`.
fn format_gps_time(v: &[f64]) -> String {
    // Fewer than three parts fall back to the plain list
    if v.len() < 3 {
        return format_numbers(v);
    }
    let at = |i: usize| v.get(i).copied().unwrap_or(0.0);
    format!(
        "{}:{}:{} UTC",
        format_custom(at(0), 0, 0, 2),
        format_custom(at(1), 0, 0, 2),
        format_custom(at(2), 0, 3, 2)
    )
}

/// Exposure time: `1/N s` below one second.
fn format_exposure(value: f64) -> String {
    // Fractions of a second show their reciprocal
    if value > 0.0 && value < 1.0 {
        format!("1/{} s", to_decimal_string((1.0 / value).round_ties_even(), 0))
    } else {
        format!("{} s", format_custom(value, 0, 3, 1))
    }
}

/// ExifVersion / FlashpixVersion: four ASCII digits become `d.dd`.
fn decode_version(bytes: &[u8]) -> String {
    let text = ascii_string(bytes);
    let value = text.trim_end_matches('\0');
    // Four characters: first digit, dot, the rest
    if value.len() == 4 {
        format!(
            "{}.{}",
            value.get(..1).unwrap_or(""),
            value.get(1..).unwrap_or("")
        )
    } else {
        value.to_owned()
    }
}

/// UserComment: an 8-byte character code, then the text.
fn decode_user_comment(bytes: &[u8]) -> String {
    // Too short to hold a character code
    if bytes.len() <= 8 {
        return decode_text(bytes);
    }
    let code = ascii_string(sub(bytes, 0, 8));
    let encoding = code.trim_end_matches(['\0', ' ']);
    let value = bytes.get(8..).unwrap_or(&[]);
    // UNICODE is UTF-16BE, ASCII is text, anything else shows all bytes
    match encoding {
        "UNICODE" => utf16be_string(value).trim_end_matches('\0').to_owned(),
        "ASCII" => decode_text(value),
        _ => decode_text(bytes),
    }
}

/// Flash status text.
fn format_flash(value: i64) -> String {
    // Bit 0 is the fired flag
    let fired = if value & 1 != 0 { "Fired" } else { "Did not fire" };
    // Bits 1..2 hold the strobe return status
    let suffix = match (value >> 1) & 3 {
        2 => ", return not detected",
        3 => ", return detected",
        _ => "",
    };
    format!("{fired}{suffix}")
}

/// A table name for `n` or `Unknown (n)`.
fn or_unknown(name: Option<&str>, n: i64) -> String {
    name.map_or_else(|| format!("Unknown ({n})"), str::to_owned)
}

/// A table name for `n` or the plain number.
fn or_number(name: Option<&str>, n: i64) -> String {
    name.map_or_else(|| n.to_string(), str::to_owned)
}

/// Compression names.
fn compression(n: i64) -> Option<&'static str> {
    Some(match n {
        1 => "Uncompressed",
        2 => "CCITT 1D",
        3 => "Group 3 Fax",
        4 => "Group 4 Fax",
        5 => "LZW",
        6 => "Old JPEG",
        7 => "JPEG",
        8 => "Deflate",
        32773 => "PackBits",
        34712 => "JPEG 2000",
        _ => return None,
    })
}

/// Photometric interpretation names.
fn photometric(n: i64) -> Option<&'static str> {
    Some(match n {
        0 => "WhiteIsZero",
        1 => "BlackIsZero",
        2 => "RGB",
        3 => "Palette",
        4 => "Transparency mask",
        5 => "CMYK",
        6 => "YCbCr",
        8 => "CIELab",
        _ => return None,
    })
}

/// Orientation names.
fn orientation(n: i64) -> Option<&'static str> {
    Some(match n {
        1 => "Horizontal (normal)",
        2 => "Mirror horizontal",
        3 => "Rotate 180",
        4 => "Mirror vertical",
        5 => "Mirror horizontal and rotate 270 CW",
        6 => "Rotate 90 CW",
        7 => "Mirror horizontal and rotate 90 CW",
        8 => "Rotate 270 CW",
        _ => return None,
    })
}

/// Exposure program names.
fn exposure_program(n: i64) -> Option<&'static str> {
    Some(match n {
        0 => "Not defined",
        1 => "Manual",
        2 => "Program AE",
        3 => "Aperture-priority AE",
        4 => "Shutter-priority AE",
        5 => "Creative",
        6 => "Action",
        7 => "Portrait",
        8 => "Landscape",
        _ => return None,
    })
}

/// Metering mode names.
fn metering(n: i64) -> Option<&'static str> {
    Some(match n {
        0 => "Unknown",
        1 => "Average",
        2 => "Center-weighted average",
        3 => "Spot",
        4 => "Multi-spot",
        5 => "Multi-segment",
        6 => "Partial",
        255 => "Other",
        _ => return None,
    })
}

/// Light source names.
fn light_source(n: i64) -> Option<&'static str> {
    Some(match n {
        0 => "Unknown",
        1 => "Daylight",
        2 => "Fluorescent",
        3 => "Tungsten",
        4 => "Flash",
        9 => "Fine weather",
        10 => "Cloudy",
        11 => "Shade",
        12 => "Daylight fluorescent",
        13 => "Day white fluorescent",
        14 => "Cool white fluorescent",
        15 => "White fluorescent",
        17 => "Standard light A",
        18 => "Standard light B",
        19 => "Standard light C",
        20 => "D55",
        21 => "D65",
        22 => "D75",
        23 => "D50",
        24 => "ISO studio tungsten",
        255 => "Other",
        _ => return None,
    })
}

/// Look `first` up in an exact-match table; a miss prints the whole number.
fn lookup_whole(first: f64, table: &[(f64, &str)]) -> String {
    table
        .iter()
        .find(|(k, _)| (*k - first).abs() == 0.0)
        .map_or_else(|| whole(first), |(_, v)| (*v).to_owned())
}

/// Format the numbers of one entry per tag.
fn format_numeric(group: &str, tag: u64, numbers: &[f64]) -> String {
    let first = numbers.first().copied().unwrap_or(0.0);
    let t = trunc_i(first);
    // GPS tags have their own formats
    if group == "GPS" {
        // Select the GPS formatter by tag
        return match tag {
            0x0002 | 0x0004 => format_degrees(numbers),
            0x0006 => format!("{} m", f3(first)),
            0x0007 => format_gps_time(numbers),
            0x000d => format!("{} km/h", f3(first)),
            0x000f | 0x0011 | 0x0018 => format!("{}°", f3(first)),
            _ => format_numbers(numbers),
        };
    }
    let at = |i: usize| numbers.get(i).copied().unwrap_or(0.0);
    // Per-tag formats of the main and EXIF IFDs
    match tag {
        0x0103 => or_unknown(compression(t), t),
        0x0106 => or_unknown(photometric(t), t),
        0x0112 => or_unknown(orientation(t), t),
        0x011a | 0x011b => f3(first),
        0x0128 => lookup_whole(first, &[(1.0, "None"), (2.0, "inches"), (3.0, "centimeters")]),
        0x829a => format_exposure(first),
        0x829d => format!("f/{}", format_custom(first, 1, 2, 1)),
        0x8822 => or_number(exposure_program(t), t),
        0x8827 | 0x8833 => format_numbers(numbers),
        0x9201 => format!("{} EV", f3(first)),
        0x9202 | 0x9205 => format!("f/{}", format_custom(2f64.powf(first / 2.0), 1, 2, 1)),
        // Positive "+0.###", negative "-0.###", zero "0"
        0x9204 => {
            // Sign decides the prefix
            if first > 0.0 {
                format!("+{}", f3(first))
            } else if first < 0.0 {
                format!("-{}", f3(-first))
            } else {
                "0".to_owned()
            }
        }
        0x9206 => format!("{} m", f3(first)),
        0x9207 => or_number(metering(t), t),
        0x9208 => or_number(light_source(t), t),
        0x9209 => format_flash(t),
        0x920a => format!("{} mm", f3(first)),
        0xa001 => lookup_whole(
            first,
            &[(1.0, "sRGB"), (2.0, "Adobe RGB"), (65535.0, "Uncalibrated")],
        ),
        0xa402 => lookup_whole(first, &[(0.0, "Auto"), (1.0, "Manual"), (2.0, "Auto bracket")]),
        0xa403 => lookup_whole(first, &[(0.0, "Auto"), (1.0, "Manual")]),
        0xa405 => format!("{} mm", whole(first)),
        0xa406 => lookup_whole(
            first,
            &[
                (0.0, "Standard"),
                (1.0, "Landscape"),
                (2.0, "Portrait"),
                (3.0, "Night"),
            ],
        ),
        // Lens specification: min/max focal length and min/max aperture
        0xa432 if numbers.len() >= 4 => format!(
            "{}-{} mm f/{}-{}",
            f3(at(0)),
            f3(at(1)),
            format_custom(at(2), 1, 2, 1),
            format_custom(at(3), 1, 2, 1)
        ),
        _ => format_numbers(numbers),
    }
}

/// Format an entry's value per tag; `None` when there is nothing to show.
fn format_value(group: &str, tag: u64, value: &TiffValue) -> Option<String> {
    // One arm per value kind
    match value {
        // Text is shown as is
        TiffValue::Text(text) => Some(text.clone()),
        // Byte arrays: tags with known text/version encodings first, else hex (short) or a size
        TiffValue::Bytes(bytes) => Some(match tag {
            // XP* tags are UTF-16LE text
            0x9c9b..=0x9c9f => utf16le_string(bytes).trim_end_matches('\0').to_owned(),
            // UserComment starts with an 8-byte character code
            0x9286 => decode_user_comment(bytes),
            // MakerNote is opaque: show its size
            0x927c => format!(
                "{} bytes",
                format_count(i128::from(u32::try_from(bytes.len()).unwrap_or(u32::MAX)))
            ),
            // ExifVersion / FlashpixVersion are four ASCII digits
            0x9000 | 0xa000 => decode_version(bytes),
            // Components configuration, file source, scene type: one decimal per byte
            0x9101 | 0xa300 | 0xa301 => bytes.iter().map(u8::to_string).collect::<Vec<_>>().join(" "),
            _ if bytes.len() <= 16 => bytes.iter().map(|b| format!("{b:02X}")).collect::<String>(),
            _ => format!(
                "{} bytes",
                format_count(i128::from(u32::try_from(bytes.len()).unwrap_or(u32::MAX)))
            ),
        }),
        TiffValue::Numbers(_, numbers) => {
            // No numbers to show
            if numbers.is_empty() {
                return None;
            }
            Some(format_numeric(group, tag, numbers))
        }
    }
}

/// GPS tag names.
fn gps_name(tag: u64) -> Option<&'static str> {
    Some(match tag {
        0x0000 => "GPS Version",
        0x0001 => "Latitude Reference",
        0x0002 => "Latitude",
        0x0003 => "Longitude Reference",
        0x0004 => "Longitude",
        0x0005 => "Altitude Reference",
        0x0006 => "Altitude",
        0x0007 => "Time Stamp",
        0x0008 => "Satellites",
        0x0009 => "Status",
        0x000a => "Measure Mode",
        0x000b => "DOP",
        0x000c => "Speed Reference",
        0x000d => "Speed",
        0x000e => "Track Reference",
        0x000f => "Track",
        0x0010 => "Image Direction Reference",
        0x0011 => "Image Direction",
        0x0012 => "Map Datum",
        0x001b => "Processing Method",
        0x001d => "Date Stamp",
        0x001f => "Horizontal Positioning Error",
        _ => return None,
    })
}

/// Main/EXIF tag names.
fn exif_name(tag: u64) -> Option<&'static str> {
    Some(match tag {
        0x00fe => "Subfile Type",
        0x0100 => "Image Width",
        0x0101 => "Image Height",
        0x0102 => "Bits Per Sample",
        0x0103 => "Compression",
        0x0106 => "Photometric Interpretation",
        0x010e => "Image Description",
        0x010f => "Make",
        0x0110 => "Camera Model Name",
        0x0112 => "Orientation",
        0x0115 => "Samples Per Pixel",
        0x0116 => "Rows Per Strip",
        0x011a => "X Resolution",
        0x011b => "Y Resolution",
        0x011c => "Planar Configuration",
        0x0128 => "Resolution Unit",
        0x0131 => "Software",
        0x0132 => "Modify Date",
        0x013b => "Artist",
        0x013c => "Host Computer",
        0x0201 => "Thumbnail Offset",
        0x0202 => "Thumbnail Length",
        0x8298 => "Copyright",
        0x829a => "Exposure Time",
        0x829d => "F Number",
        0x8822 => "Exposure Program",
        0x8827 => "ISO",
        0x8830 => "Sensitivity Type",
        0x8832 => "Recommended Exposure Index",
        0x8833 => "ISO Speed",
        0x9000 => "EXIF Version",
        0x9003 => "Date/Time Original",
        0x9004 => "Create Date",
        0x9010 => "Offset Time",
        0x9011 => "Offset Time Original",
        0x9012 => "Offset Time Digitized",
        0x9101 => "Components Configuration",
        0x9201 => "Shutter Speed",
        0x9202 => "Aperture",
        0x9204 => "Exposure Compensation",
        0x9205 => "Max Aperture Value",
        0x9206 => "Subject Distance",
        0x9207 => "Metering Mode",
        0x9208 => "Light Source",
        0x9209 => "Flash",
        0x920a => "Focal Length",
        0x927c => "Maker Note",
        0x9286 => "User Comment",
        0x9290 => "Sub Sec Time",
        0x9291 => "Sub Sec Time Original",
        0x9292 => "Sub Sec Time Digitized",
        0x9c9b => "XP Title",
        0x9c9c => "XP Comment",
        0x9c9d => "XP Author",
        0x9c9e => "XP Keywords",
        0x9c9f => "XP Subject",
        0xa000 => "Flashpix Version",
        0xa001 => "Color Space",
        0xa002 => "EXIF Image Width",
        0xa003 => "EXIF Image Height",
        0xa20e => "Focal Plane X Resolution",
        0xa20f => "Focal Plane Y Resolution",
        0xa210 => "Focal Plane Resolution Unit",
        0xa217 => "Sensing Method",
        0xa300 => "File Source",
        0xa301 => "Scene Type",
        0xa401 => "Custom Rendered",
        0xa402 => "Exposure Mode",
        0xa403 => "White Balance",
        0xa404 => "Digital Zoom Ratio",
        0xa405 => "Focal Length In 35mm Format",
        0xa406 => "Scene Capture Type",
        0xa407 => "Gain Control",
        0xa408 => "Contrast",
        0xa409 => "Saturation",
        0xa40a => "Sharpness",
        0xa40c => "Subject Distance Range",
        0xa420 => "Image Unique ID",
        0xa430 => "Camera Owner Name",
        0xa431 => "Body Serial Number",
        0xa432 => "Lens Specification",
        0xa433 => "Lens Make",
        0xa434 => "Lens Model",
        0xa435 => "Lens Serial Number",
        _ => return None,
    })
}

/// Original: `GetTagName`: GPS tags have their own table; unknown tags are not shown.
fn tag_name(group: &str, tag: u64) -> Option<&'static str> {
    // GPS has its own table
    if group == "GPS" {
        gps_name(tag)
    } else {
        exif_name(tag)
    }
}
