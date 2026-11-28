//! `cargo xtask fixtures …`: manifest check, display-layout generator, public `.sxcu` corpus fetch, fake FFmpeg build.
//!
//! Original: none. Ported from: `$TS tools/gen-display-fixtures.mjs`, `tools/fetch-sxcu-corpus.mjs`.

#[cfg(test)]
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Folders of `fixtures/` that are not covered by the main manifest: generated, fetched or owned by another manifest.
const UNMANIFESTED: &[&str] = &["sxcu-public", "oracle", "MANIFEST.md", "golden/MANIFEST.md"];

/// Markers of real secrets that must never appear in a fixture.
const SECRET_MARKERS: &[&str] = &["-----BEGIN", "ghp_", "xoxb-", "xoxp-", "AIza", "sk_live_"];

/// Root of the fixtures from `--root` (default: the current directory).
fn root_of(args: &[String]) -> PathBuf {
    match args
        .iter()
        .position(|a| a == "--root")
        .and_then(|i| args.get(i + 1))
    {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from("."),
    }
}

/// Every file below `dir`, relative to `base`, with `/` separators.
fn files_below(base: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // Recurse into folders, collect files.
    for entry in entries.flatten() {
        let path = entry.path();
        // Branch on the condition below.
        if path.is_dir() {
            files_below(base, &path, out)?;
        } else if let Ok(rel) = path.strip_prefix(base) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

/// Paths listed in the first column of a manifest table (backticked, relative to the manifest folder).
fn manifest_paths(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| l.starts_with("| `"))
        .filter_map(|l| l.split('|').nth(1))
        .map(|cell| cell.trim().trim_matches('`').to_owned())
        .collect()
}

/// True when `file` equals a manifest path or lies below a manifest folder row (`dir/`).
fn is_covered(file: &str, rows: &[String]) -> bool {
    rows.iter()
        .any(|row| file == row || (row.ends_with('/') && file.starts_with(row.as_str())))
}

/// True when the file text carries a secret marker or an AWS access key shape.
fn has_secret(text: &str) -> Option<&'static str> {
    // Plain markers first.
    if let Some(marker) = SECRET_MARKERS.iter().find(|m| text.contains(**m)) {
        return Some(marker);
    }
    // AWS access key ids: `AKIA` followed by 16 upper-case letters or digits.
    let bytes = text.as_bytes();
    // Visit every item in turn.
    for at in text.match_indices("AKIA").map(|(i, _)| i) {
        let tail = bytes.get(at + 4..at + 20).unwrap_or(&[]);
        // Branch on the condition below.
        if tail.len() == 16 && tail.iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()) {
            // Stop here with the result decided above.
            return Some("AKIA…");
        }
    }
    None
}

/// `fixtures --check`: every file has a manifest row, every row exists, no secrets.
pub fn check(root: &Path) -> Result<(), String> {
    let base = root.join("fixtures");
    let manifest = std::fs::read_to_string(base.join("MANIFEST.md"))
        .map_err(|e| format!("fixtures/MANIFEST.md: {e}"))?;
    let rows = manifest_paths(&manifest);
    let mut files = Vec::new();
    files_below(&base, &base, &mut files)?;
    let mut errors = Vec::new();
    // Every file needs a row, except the generated or separately manifested folders.
    for file in files.iter().filter(|f| !f.ends_with(".DS_Store")) {
        let skip = UNMANIFESTED
            .iter()
            .any(|u| file == u || file.starts_with(&format!("{u}/")));
        // Branch on the condition below.
        if !skip && !is_covered(file, &rows) {
            errors.push(format!("fixtures/{file}: no MANIFEST row"));
        }
        // Text fixtures are scanned for secrets; binary ones are skipped.
        if let Ok(text) = std::fs::read_to_string(base.join(file))
            && let Some(marker) = has_secret(&text)
        {
            errors.push(format!("fixtures/{file}: contains a secret marker `{marker}`"));
        }
    }
    // Every row must point at something that exists.
    for row in &rows {
        let exists = files
            .iter()
            .any(|f| f == row || (row.ends_with('/') && f.starts_with(row.as_str())));
        // Branch on the condition below.
        if !exists {
            errors.push(format!("MANIFEST row `{row}` has no file"));
        }
    }
    // Branch on the condition below.
    if errors.is_empty() {
        println!("xtask fixtures: ok ({} files, {} rows)", files.len(), rows.len());
        // Stop here with the result decided above.
        return Ok(());
    }
    Err(errors.join("\n  "))
}

/// `fixtures --check-oracle`: the oracle manifest lists every file and its counts (R0-09).
pub fn check_oracle(root: &Path) -> Result<(), String> {
    let base = root.join("fixtures/oracle");
    let manifest = std::fs::read_to_string(base.join("MANIFEST.md"))
        .map_err(|e| format!("fixtures/oracle/MANIFEST.md: {e}"))?;
    let rows = manifest_paths(&manifest);
    let mut files = Vec::new();
    files_below(&base, &base, &mut files)?;
    let mut errors = Vec::new();
    // Every corpus file must be covered by a row of the oracle manifest.
    for file in files.iter().filter(|f| *f != "MANIFEST.md") {
        // Branch on the condition below.
        if !is_covered(file, &rows) {
            errors.push(format!("fixtures/oracle/{file}: no MANIFEST row"));
        }
    }
    // Rows may carry a checksum cell: `sha256:<hex>`; it must match the file bytes.
    for line in manifest.lines().filter(|l| l.starts_with("| `")) {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        // Skip the row when the pattern does not match.
        let (Some(path), Some(sum)) = (cells.get(1), cells.iter().find_map(|c| c.strip_prefix("sha256:")))
        else {
            continue;
        };
        let path = path.trim_matches('`');
        let bytes = std::fs::read(base.join(path)).map_err(|e| format!("{path}: {e}"))?;
        // A checksum only applies to a single file row.
        if sha256_hex(&bytes) != sum {
            errors.push(format!("{path}: checksum differs from the manifest"));
        }
    }
    // Branch on the condition below.
    if errors.is_empty() {
        println!(
            "xtask fixtures --check-oracle: ok ({} files, {} rows)",
            files.len(),
            rows.len()
        );
        // Stop here with the result decided above.
        return Ok(());
    }
    Err(errors.join("\n  "))
}

/// SHA-256 of `data` as lower-case hex (FIPS 180-4).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    // Pad: 0x80, zeros to 56 mod 64, then the bit length as 64-bit big endian.
    let mut msg = data.to_vec();
    msg.push(0x80);
    // Repeat until the condition holds.
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    // Process each 64-byte block.
    for block in msg.chunks(64) {
        let mut w = [0u32; 64];
        // Visit every item in turn.
        for (i, word) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        // Message schedule expansion.
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        // 64 compression rounds.
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [
                t1.wrapping_add(t2),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        // Visit every item in turn.
        for (slot, add) in h.iter_mut().zip(v) {
            *slot = slot.wrapping_add(add);
        }
    }
    h.iter().map(|word| format!("{word:08x}")).collect()
}

/// CRC-32 (IEEE) of `bytes`, as PNG chunks need.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    // Fold each byte through eight shift steps of the polynomial 0xEDB88320.
    for byte in bytes {
        crc ^= u32::from(*byte);
        // Visit every item in turn.
        for _ in 0..8 {
            // Branch on the condition below.
            crc = if crc & 1 == 1 {
                0xedb8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// One PNG chunk: length, type + data, CRC of type + data.
fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    // Body is the type, the data, then the CRC over both.
    let mut body = kind.to_vec();
    body.extend_from_slice(data);
    let mut out = (data.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc32(&body).to_be_bytes());
    out
}

/// An 8-bit RGB PNG whose pixel (x, y) comes from `pixel`.
pub fn png(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
    // Raw scanlines: filter byte 0, then RGB per pixel.
    let mut raw = Vec::with_capacity(((width * 3 + 1) * height) as usize);
    // Visit every item in turn.
    for y in 0..height {
        raw.push(0);
        // Visit every item in turn.
        for x in 0..width {
            raw.extend_from_slice(&pixel(x, y));
        }
    }
    // IHDR: size, bit depth 8, colour type 2 (RGB), default compression/filter/interlace.
    let mut header = width.to_be_bytes().to_vec();
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut out = vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
    out.extend(chunk(b"IHDR", &header));
    out.extend(chunk(
        b"IDAT",
        &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6),
    ));
    out.extend(chunk(b"IEND", &[]));
    out
}

#[cfg_attr(not(test), allow(dead_code))]
/// Decodes an 8-bit RGB PNG made by [`png`] or by the `$TS` generator (filter 0 only) into `(w, h, rgb)`.
pub fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut at = 8;
    let (mut width, mut height) = (0u32, 0u32);
    let mut idat = Vec::new();
    // Walk the chunks, keeping the size and the concatenated image data.
    while at + 8 <= bytes.len() {
        let len = u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize;
        let kind = &bytes[at + 4..at + 8];
        let data = bytes.get(at + 8..at + 8 + len).ok_or("truncated chunk")?;
        // Branch on the condition below.
        if kind == b"IHDR" {
            width = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
            height = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
        } else if kind == b"IDAT" {
            idat.extend_from_slice(data);
        }
        at += 12 + len;
    }
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&idat).map_err(|e| format!("inflate: {e:?}"))?;
    let stride = (width * 3 + 1) as usize;
    let mut rgb = Vec::new();
    // Drop the filter byte of each scanline; only filter 0 is supported.
    for line in raw.chunks(stride) {
        // Branch on the condition below.
        if line.first() != Some(&0) {
            return Err("unsupported PNG filter".into());
        }
        rgb.extend_from_slice(&line[1..]);
    }
    Ok((width, height, rgb))
}

/// One fake display: id, bounds `(x, y, w, h)`, scale factor, primary flag.
type Display = (&'static str, (i32, i32, u32, u32), u32, bool);

/// The layouts of the desktop E2E suites (testing README §4).
fn layouts() -> Vec<(&'static str, Vec<Display>)> {
    vec![
        ("single", vec![("1", (0, 0, 320, 200), 1, true)]),
        // One 1280 x 720 screen for the editor's effects and picture-size E2E cases
        ("720p", vec![("1", (0, 0, 1280, 720), 1, true)]),
        (
            "two-mixed-dpi",
            vec![
                ("1", (0, 0, 400, 300), 1, true),
                ("2", (400, 0, 600, 400), 2, false),
            ],
        ),
        (
            "negative-origin",
            vec![
                ("1", (-300, 0, 300, 200), 1, false),
                ("2", (0, 0, 400, 300), 1, true),
            ],
        ),
    ]
}

/// Pixel of the virtual screen: `[(x*3)%256, (y*5)%256, 100*index+50]` so any crop is verifiable by arithmetic.
pub fn display_pixel(x: i32, y: i32, index: u32) -> [u8; 3] {
    [
        (x.wrapping_mul(3) & 255) as u8,
        (y.wrapping_mul(5) & 255) as u8,
        (100 * index + 50) as u8,
    ]
}

/// `fixtures gen-display-layouts`: one folder per layout with `layout.json` and one PNG per display.
pub fn gen_display_layouts(root: &Path) -> Result<(), String> {
    let base = root.join("fixtures/display-layouts");
    // One folder per layout.
    for (name, displays) in layouts() {
        let dir = base.join(name);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut entries = Vec::new();
        // Visit every item in turn.
        for (index, (id, (bx, by, w, h), scale, primary)) in displays.iter().enumerate() {
            let file = format!("display-{id}.png");
            let image = png(*w, *h, |x, y| {
                display_pixel(bx + x as i32, by + y as i32, index as u32)
            });
            std::fs::write(dir.join(&file), image).map_err(|e| e.to_string())?;
            entries.push(format!(
                "    {{\n      \"id\": \"{id}\",\n      \"name\": \"Fake {id}\",\n      \"bounds\": {{\n        \"x\": {bx},\n        \"y\": {by},\n        \"width\": {w},\n        \"height\": {h}\n      }},\n      \"workArea\": {{\n        \"x\": {bx},\n        \"y\": {by},\n        \"width\": {w},\n        \"height\": {h}\n      }},\n      \"scaleFactor\": {scale},\n      \"isPrimary\": {primary},\n      \"image\": \"{file}\"\n    }}"
            ));
        }
        let json = format!("{{\n  \"displays\": [\n{}\n  ]\n}}\n", entries.join(",\n"));
        std::fs::write(dir.join("layout.json"), json).map_err(|e| e.to_string())?;
    }
    println!(
        "xtask fixtures: wrote {} layouts to {}",
        layouts().len(),
        base.display()
    );
    Ok(())
}

/// `fixtures fetch-sxcu-corpus`: shallow clone of the public corpus into the git-ignored `fixtures/sxcu-public/`.
pub fn fetch_sxcu_corpus(root: &Path) -> Result<(), String> {
    let target = root.join("fixtures/sxcu-public");
    // Already fetched: nothing to do.
    if target.exists()
        && std::fs::read_dir(&target).is_ok_and(|d| {
            d.flatten()
                .any(|e| e.path().extension().is_some_and(|x| x == "sxcu"))
        })
    {
        println!("xtask fixtures: sxcu corpus present: {}", target.display());
        // Stop here with the result decided above.
        return Ok(());
    }
    let work = std::env::temp_dir().join(format!("sxcu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    // Argv array, no shell (convention §0).
    let status = Command::new("git")
        .args([
            "clone",
            "--depth",
            "1",
            "--quiet",
            "https://github.com/ShareX/CustomUploaders.git",
        ])
        .arg(&work)
        .status()
        .map_err(|e| format!("cannot start git: {e}"))?;
    // Branch on the condition below.
    if !status.success() {
        // Stop here with the result decided above.
        return Err("git clone of the sxcu corpus failed".into());
    }
    std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
    let mut count = 0;
    // Keep only the `.sxcu` files; the other files of the repository are not fixtures.
    for entry in std::fs::read_dir(&work).map_err(|e| e.to_string())?.flatten() {
        let path = entry.path();
        // Branch on the condition below.
        if path.extension().is_some_and(|x| x == "sxcu") {
            std::fs::copy(&path, target.join(entry.file_name())).map_err(|e| e.to_string())?;
            count += 1;
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    println!(
        "xtask fixtures: fetched {count} .sxcu files into {}",
        target.display()
    );
    Ok(())
}

/// `fixtures build-fake-ffmpeg`: compiles the std-only fake FFmpeg into `target/fake-ffmpeg/ffmpeg`.
pub fn build_fake_ffmpeg(root: &Path) -> Result<(), String> {
    let out_dir = root.join("target/fake-ffmpeg");
    std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    // Skip the row when the pattern does not match.
    let exe = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    let status = Command::new("rustc")
        .args(["--edition", "2024", "-O"])
        .arg(root.join("fixtures/fake-ffmpeg/fake_ffmpeg.rs"))
        .arg("-o")
        .arg(out_dir.join(exe))
        .status()
        .map_err(|e| format!("cannot start rustc: {e}"))?;
    // Branch on the condition below.
    if !status.success() {
        // Stop here with the result decided above.
        return Err("rustc failed on fake_ffmpeg.rs".into());
    }
    println!("xtask fixtures: built {}", out_dir.join(exe).display());
    Ok(())
}

/// Entry point of `cargo xtask fixtures [...]`.
pub fn run(args: &[String]) -> Result<(), String> {
    let root = root_of(args);
    let has = |flag: &str| args.iter().any(|a| a == flag);
    // The first positional argument names a tool; flags select the checks.
    let sub = args.iter().find(|a| {
        !a.starts_with("--")
            && Path::new(a.as_str())
                .file_name()
                .is_some_and(|_| !a.contains('/'))
    });
    // Pick the action named by the arguments.
    match (sub.map(String::as_str), has("--check"), has("--check-oracle")) {
        (Some("gen-display-layouts"), _, _) => gen_display_layouts(&root),
        (Some("fetch-sxcu-corpus"), _, _) => fetch_sxcu_corpus(&root),
        (Some("build-fake-ffmpeg"), _, _) => build_fake_ffmpeg(&root),
        (_, _, true) => check_oracle(&root),
        (_, true, _) => check(&root),
        _ => Err("usage: cargo xtask fixtures --check | --check-oracle | gen-display-layouts | fetch-sxcu-corpus | build-fake-ffmpeg".into()),
    }
}

/// Names of the files below `dir` (used by tests).
#[cfg(test)]
fn names(dir: &Path) -> BTreeSet<String> {
    let mut out = Vec::new();
    files_below(dir, dir, &mut out).unwrap();
    out.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("xtask-fixtures-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("fixtures")).unwrap();
        root
    }

    #[test]
    fn sha256_matches_known_vectors() {
        // Criterion: FIPS 180-4 test vectors for "" and "abc".
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn generated_layouts_equal_the_ts_fixtures_pixel_for_pixel() {
        // Criterion: the Rust generator reproduces every `$TS` PNG pixel and the layout.json text.
        let root = temp("gen");
        gen_display_layouts(&root).unwrap();
        let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/display-layouts");
        let generated = root.join("fixtures/display-layouts");
        assert_eq!(names(&generated), names(&committed));
        // Visit every item in turn.
        for file in names(&committed) {
            let (a, b) = (
                std::fs::read(committed.join(&file)).unwrap(),
                std::fs::read(generated.join(&file)).unwrap(),
            );
            // Branch on the condition below.
            if file.ends_with(".png") {
                assert_eq!(decode_png(&a).unwrap(), decode_png(&b).unwrap(), "{file}");
            } else {
                assert_eq!(a, b, "{file}");
            }
        }
    }

    #[test]
    fn check_flags_missing_rows_missing_files_and_secrets() {
        // Criterion: an unlisted file, a dangling row and a secret each fail; a clean manifest passes.
        let root = temp("check");
        std::fs::write(root.join("fixtures/a.txt"), "plain").unwrap();
        std::fs::write(root.join("fixtures/MANIFEST.md"), "| `a.txt` | x | y |\n").unwrap();
        assert!(check(&root).is_ok());
        std::fs::write(root.join("fixtures/b.txt"), "-----BEGIN PRIVATE KEY-----").unwrap();
        let err = check(&root).unwrap_err();
        assert!(
            err.contains("b.txt: no MANIFEST row") && err.contains("secret marker"),
            "{err}"
        );
        std::fs::remove_file(root.join("fixtures/b.txt")).unwrap();
        std::fs::write(
            root.join("fixtures/MANIFEST.md"),
            "| `a.txt` | x | y |\n| `gone/` | x | y |\n",
        )
        .unwrap();
        assert!(check(&root).unwrap_err().contains("has no file"));
    }

    #[test]
    fn oracle_check_fails_on_unlisted_file_and_wrong_checksum() {
        // Criterion: a clean oracle passes; an unlisted file and a wrong sha256 each fail.
        let root = temp("oracle");
        let dir = root.join("fixtures/oracle");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.json"), "abc").unwrap();
        let good = sha256_hex(b"abc");
        std::fs::write(
            dir.join("MANIFEST.md"),
            format!("| `a.json` | x | 1 | sha256:{good} |\n"),
        )
        .unwrap();
        assert!(check_oracle(&root).is_ok());
        std::fs::write(dir.join("b.json"), "x").unwrap();
        assert!(
            check_oracle(&root)
                .unwrap_err()
                .contains("b.json: no MANIFEST row")
        );
        std::fs::remove_file(dir.join("b.json")).unwrap();
        std::fs::write(dir.join("a.json"), "changed").unwrap();
        assert!(check_oracle(&root).unwrap_err().contains("checksum differs"));
    }

    #[test]
    fn aws_key_shape_is_a_secret() {
        // Criterion: `AKIA` + 16 upper-case alphanumerics is flagged; shorter text is not.
        assert!(has_secret("key=AKIAABCDEFGHIJKLMNOP").is_some());
        assert!(has_secret("AKIA123").is_none());
    }
}
