//! ICC profile header and text tags.
//!
//! Original: `TiffMetadataReader.cs` `IccMetadataReader`.
//! Ported from: `$TS packages/core/src/formats/metadata/icc.ts`.

use crate::bytes::{
    ascii_string, byte, four_cc, latin1_string, sub, tail, to_usize, u16be, u32be, utf16be_string,
};
use crate::collector::{MetadataCollector, utc_date};
use crate::number_format::format_count;

/// Display names of the profile classes.
fn profile_class(code: &str) -> &str {
    match code {
        "scnr" => "Input device",
        "mntr" => "Display device",
        "prtr" => "Output device",
        "link" => "Device link",
        "spac" => "Color space conversion",
        "abst" => "Abstract",
        "nmcl" => "Named color",
        other => other,
    }
}

/// Display name of a rendering intent.
fn intent_name(intent: u64) -> String {
    // The four ICC intents, else the number
    match intent {
        0 => "Perceptual".to_owned(),
        1 => "Media-relative colorimetric".to_owned(),
        2 => "Saturation".to_owned(),
        3 => "ICC-absolute colorimetric".to_owned(),
        other => other.to_string(),
    }
}

/// Display name of a text tag signature.
fn tag_name(signature: &str) -> &str {
    match signature {
        "desc" => "Profile Description",
        "cprt" => "Copyright",
        "dmnd" => "Device Manufacturer Description",
        "dmdd" => "Device Model Description",
        "vued" => "Viewing Conditions Description",
        other => other,
    }
}

/// Text of a `desc`, `text` or `mluc` tag; `None` for other tag types.
fn read_icc_text(tag: &[u8]) -> Option<String> {
    let kind = four_cc(tag, 0);
    // textDescriptionType: ASCII count at 8, ASCII bytes from 12
    if kind == "desc" && tag.len() >= 12 {
        let length = to_usize(u32be(tag, 8));
        // The declared text must fit the tag
        if length > 0 && length <= tag.len() - 12 {
            return Some(
                latin1_string(sub(tag, 12, length))
                    .trim_end_matches('\0')
                    .to_owned(),
            );
        }
    }
    // Plain text type: ASCII after the 8-byte header
    if kind == "text" && tag.len() > 8 {
        return Some(ascii_string(tail(tag, 8)).trim_end_matches('\0').to_owned());
    }
    // multiLocalizedUnicodeType: first record's length at 20 and offset at 24, UTF-16BE
    if kind == "mluc" && tag.len() >= 28 {
        // No localized strings
        if u32be(tag, 8) == 0 {
            return None;
        }
        let length = to_usize(u32be(tag, 20));
        let offset = to_usize(u32be(tag, 24));
        // The first record must lie inside the tag
        if offset.saturating_add(length) <= tag.len() {
            return Some(utf16be_string(sub(tag, offset, length)));
        }
    }
    None
}

/// Read an ICC profile (header fields and text tags) into `metadata`.
pub fn read_icc(profile: &[u8], metadata: &mut MetadataCollector) {
    // 1. A profile has a 128-byte header
    if profile.len() < 128 {
        return;
    }
    let g = "ICC Profile";
    // 2. Header fields (fixed offsets, big-endian)
    metadata.add(
        g,
        "Profile Size",
        format!("{} bytes", format_count(i128::from(u32be(profile, 0)))),
    );
    metadata.add(g, "CMM Type", four_cc(profile, 4));
    // Version bytes: major, then minor and bug-fix nibbles (the original shifted the wrong bytes: v2.1 printed "0.2.1")
    let minor = byte(profile, 9);
    metadata.add(
        g,
        "Profile Version",
        format!("{}.{}.{}", byte(profile, 8), minor >> 4, minor & 15),
    );
    let class = four_cc(profile, 12);
    metadata.add(g, "Profile Class", profile_class(&class));
    metadata.add(g, "Color Space", four_cc(profile, 16));
    metadata.add(g, "Connection Space", four_cc(profile, 20));
    let created = date_fields(profile, 24);
    // Skip impossible dates
    if let Some(date) = utc_date(
        created[0], created[1], created[2], created[3], created[4], created[5],
    ) {
        metadata.add(g, "Profile Date/Time", date);
    }
    metadata.add(g, "Primary Platform", four_cc(profile, 40));
    metadata.add(g, "Device Manufacturer", four_cc(profile, 48));
    metadata.add(g, "Device Model", four_cc(profile, 52));
    metadata.add(g, "Rendering Intent", intent_name(u32be(profile, 64)));
    metadata.add(g, "Profile Creator", four_cc(profile, 80));
    // Without a tag table there is nothing more
    if profile.len() < 132 {
        return;
    }
    // 3. Tag table: count at 128, then 12-byte entries (signature, offset, size); at most 1024 tags
    let count = to_usize(u32be(profile, 128).min(1024));
    // One entry per tag; the table was bounded above
    for index in 0..count {
        let position = 132 + index * 12;
        // A truncated table ends the walk
        if position + 12 > profile.len() {
            break;
        }
        let signature = four_cc(profile, position);
        let offset = to_usize(u32be(profile, position + 4));
        let size = to_usize(u32be(profile, position + 8));
        // Entries pointing outside the profile (or too small to hold a type) are skipped
        if offset.saturating_add(size) > profile.len() || size < 8 {
            continue;
        }
        // Only text tags produce a row
        if let Some(value) = read_icc_text(sub(profile, offset, size)) {
            metadata.add(g, tag_name(&signature), value);
        }
    }
}

/// Six consecutive big-endian `u16` values starting at `start`.
fn date_fields(profile: &[u8], start: usize) -> [i64; 6] {
    let mut out = [0i64; 6];
    // One field per slot: year, month, day, hour, minute, second
    for (slot, value) in out.iter_mut().enumerate() {
        *value = i64::try_from(u16be(profile, start + slot * 2)).unwrap_or(0);
    }
    out
}
