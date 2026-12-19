//! Binary size (plan v6 card Z1): the code size of each crate in a symbol build, and the ratchet on T4a.
//!
//! Original: none. The per-crate table is the method of plan §2.1: the address distance between the symbols of `nm -n`,
//! counted for the crate named in the symbol. `cargo bloat` is not installed and not to be installed. A generic function
//! counts for the crate that defines it (the first crate in its path), the way §2.1 reads them.

use std::collections::BTreeMap;

/// The name given to symbols that are not Rust: C, Objective-C and system objects (Skia, libc).
pub(crate) const OTHER: &str = "(C, ObjC, system)";

/// The id of the budget row that holds the ratchet on the binary's size.
const RATCHET_ROW: &str = "T4d";

/// Whether the text after `_ZN` is a legacy Rust path: it ends in the hash `17h<16 hex digits>E`.
fn is_legacy_rust(path: &str) -> bool {
    // The hash is the last 20 bytes
    let Some(tail) = path.get(path.len().saturating_sub(20)..) else {
        return false;
    };
    tail.len() == 20
        && tail.starts_with("17h")
        && tail.ends_with('E')
        && tail[3..19].bytes().all(|b| b.is_ascii_hexdigit())
}

/// The first crate of a v0 path (`Nv Nt Cs<hash>_10sx_effects …`): the first `C`, an optional `s<base62>_`, a decimal length
/// and a name of that length.
fn v0_crate(path: &str) -> String {
    let bytes = path.as_bytes();
    // Try each `C` in turn: a crate root is the first one that parses
    for (at, byte) in bytes.iter().enumerate() {
        // Only a `C` can start a crate root
        if *byte != b'C' {
            continue;
        }
        let mut next = at + 1;
        // The optional disambiguator `s<base-62 digits>_`
        if bytes.get(next) == Some(&b's') {
            // Digits up to the underscore; anything else means this `C` is not a crate root
            let Some(end) = path[next + 1..].find('_') else {
                continue;
            };
            // Base-62 digits are letters and numbers: anything else means this `C` is not a crate root
            if !path[next + 1..next + 1 + end]
                .bytes()
                .all(|b| b.is_ascii_alphanumeric())
            {
                continue;
            }
            next += end + 2;
        }
        // The decimal length, then that many characters of name
        let digits = path[next..].bytes().take_while(u8::is_ascii_digit).count();
        // No length, no crate here
        if digits == 0 {
            continue;
        }
        // A length too large to read is not a length
        let Ok(length) = path[next..next + digits].parse::<usize>() else {
            continue;
        };
        // A name that runs past the end of the symbol is not a name
        if let Some(name) = path.get(next + digits..next + digits + length)
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            // The first crate root that parses names the symbol
            return name.to_owned();
        }
    }
    OTHER.to_owned()
}

/// The first crate of a legacy path (`4core3ptr…`): the first segment, or the crate inside an `_$LT$crate..path$GT$` impl.
fn legacy_crate(path: &str) -> String {
    let digits = path.bytes().take_while(u8::is_ascii_digit).count();
    // A path has to start with the length of its first segment
    let Ok(length) = path[..digits].parse::<usize>() else {
        return OTHER.to_owned();
    };
    // A first segment that runs past the end of the symbol is not a segment
    let Some(segment) = path.get(digits..digits + length) else {
        // Not a Rust name we can read
        return OTHER.to_owned();
    };
    // An impl block is written `_$LT$crate..path..Type$GT$`: the crate is the text up to the first `..` or `$`
    let inner = segment.strip_prefix("_$LT$").unwrap_or(segment);
    inner.split(['.', '$']).next().unwrap_or(inner).to_owned()
}

/// The crate that defines `symbol` (an entry of `nm`): its first crate when the name is Rust, `OTHER` otherwise.
pub(crate) fn crate_of(symbol: &str) -> String {
    // Mach-O puts one more underscore in front of every symbol
    let name = symbol.strip_prefix('_').unwrap_or(symbol);
    // Rust v0: `_R…`
    if let Some(path) = name.strip_prefix("_R") {
        return v0_crate(path);
    }
    // Legacy Rust: `_ZN…17h<hash>E` (a C++ name has no such hash)
    if let Some(path) = name.strip_prefix("_ZN")
        && is_legacy_rust(path)
    {
        // The first crate of the path
        return legacy_crate(path);
    }
    OTHER.to_owned()
}

/// The address range of `__text` from `size -m -l`: `Section __text: <bytes> (addr 0x<hex> offset <n>)`.
pub(crate) fn text_range(size_output: &str) -> Option<(u64, u64)> {
    // The first line that names the code section
    let line = size_output
        .lines()
        .find(|line| line.trim_start().starts_with("Section __text:"))?;
    let words: Vec<&str> = line.split_whitespace().collect();
    let length: u64 = words.get(2)?.parse().ok()?;
    let start = u64::from_str_radix(words.iter().find_map(|w| w.strip_prefix("0x"))?, 16).ok()?;
    Some((start, start + length))
}

/// The bytes of code per crate from `nm -n` output: the distance from each text symbol to the next one, inside `range`.
pub(crate) fn attribute(nm_output: &str, range: (u64, u64)) -> BTreeMap<String, u64> {
    // One entry per distinct address inside the code section: the first real symbol there names it
    let mut symbols: Vec<(u64, String)> = Vec::new();
    // Each line is `<16 hex digits> <type> <name>`; undefined symbols have no address
    for line in nm_output.lines() {
        let mut words = line.split_whitespace();
        // A line without three words is not a symbol (an undefined one has no address)
        let (Some(address), Some(kind), Some(name)) = (words.next(), words.next(), words.next()) else {
            continue;
        };
        // A word that is not an address is not a symbol line
        let Ok(address) = u64::from_str_radix(address, 16) else {
            continue;
        };
        // Only code symbols inside `__text`, and not the assembler's local labels (they sit inside functions)
        let is_label = ["ltmp", "l_", "lCPI", "lJTI"].iter().any(|p| name.starts_with(p));
        // Only code symbols inside `__text`, and not the assembler's local labels
        if (kind == "t" || kind == "T") && address >= range.0 && address < range.1 && !is_label {
            symbols.push((address, name.to_owned()));
        }
    }
    symbols.sort_by_key(|(address, _)| *address);
    symbols.dedup_by_key(|(address, _)| *address);
    let mut per_crate: BTreeMap<String, u64> = BTreeMap::new();
    // A symbol runs to the next one; the last runs to the end of `__text`
    for (index, (address, name)) in symbols.iter().enumerate() {
        let end = symbols.get(index + 1).map_or(range.1, |(next, _)| *next);
        *per_crate.entry(crate_of(name)).or_default() += end - address;
    }
    per_crate
}

/// The budget text with the ratchet of the size row set to `value_mb`. It lowers a ratchet or sets a missing one; it refuses
/// to raise one (only a human accepts a larger binary, by editing the file).
pub(crate) fn update_ratchet(budget: &str, value_mb: f64) -> Result<String, String> {
    let mut lines: Vec<String> = budget.lines().map(str::to_owned).collect();
    let marker = format!("id = \"{RATCHET_ROW}\"");
    let row = lines
        .iter()
        .position(|line| line.trim() == marker)
        .ok_or(format!("the budget has no `{RATCHET_ROW}` row"))?;
    // The row ends at the next blank line or the next table
    let end = lines[row..]
        .iter()
        .position(|line| line.trim().is_empty() || line.trim_start().starts_with('['))
        .map_or(lines.len(), |n| row + n);
    let existing = (row..end).find(|&i| lines[i].trim_start().starts_with("ratchet"));
    // A stored ratchet can go down only
    if let Some(at) = existing {
        let old: f64 = lines[at]
            .split('=')
            .nth(1)
            .and_then(|v| v.split('#').next())
            .and_then(|v| v.trim().parse().ok())
            .ok_or(format!("cannot read the ratchet in `{}`", lines[at]))?;
        // Raising the ratchet is a human's decision
        if value_mb > old {
            // The refusal names both values
            return Err(format!(
                "the ratchet stays at {old} MB: {value_mb} MB is larger (a human accepts growth by editing the budget)"
            ));
        }
        lines[at] = format!("ratchet = {value_mb}");
    } else {
        lines.insert(end, format!("ratchet = {value_mb}"));
    }
    let mut text = lines.join("\n");
    text.push('\n');
    Ok(text)
}
