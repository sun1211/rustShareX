//! `cargo xtask parity`: compares every Rust screen the capture suite photographed with its Electron baseline.
//!
//! ```text
//! cargo xtask parity                 measure every state, write target/parity/report.json and sheet.html
//! cargo xtask parity --ids s-set-01,s-tool-01     only these states
//! cargo xtask parity inventory       rewrite docs/plan/v3/07-layout-audit.md from the state list and the last report
//! ```
//!
//! Original: none. The Electron pictures are read from the pinned `$TS` commit with `git show`; the Rust pictures are the
//! ones `apps/desktop/tests/e2e/layout_parity.rs` wrote to `target/parity/rust/`. The method is in `parity_image.rs`.

use crate::parity_image::{Params, Pic, Verdict, bands, measure, overlay, regions};
use crate::parity_report;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use sx_e2e_client::png::{decode_png, encode_png};

/// The pinned `$TS` commit the Electron baselines come from.
pub const TS_COMMIT: &str = "6f1119d1";
/// Where the Electron baselines live in `$TS`.
const TS_FOLDER: &str = "apps/desktop/e2e/visual/mac";
/// The state list: one row per Electron screen state.
pub const STATES: &str = "apps/desktop/tests/e2e/layout_parity/states.json";
/// Output folder.
pub const OUT: &str = "target/parity";
/// The themes every state has a baseline for.
pub const THEMES: [&str; 2] = ["dark", "light"];

/// One row of the state list.
#[derive(Clone, Debug)]
pub struct State {
    /// The Electron baseline name, `s-shell-01`.
    pub id: String,
    /// The Rust window kind (`kinds.rs` id) the state is drawn in, or `""` when it is drawn inside another window.
    pub kind: String,
    /// How `$TS` opens the state.
    pub ts_open: String,
    /// How Rust opens it, or why it cannot be opened yet.
    pub rust_open: String,
    /// The capture suite has an opener for it.
    pub capture: bool,
    /// Extra remark (a forced window size, a different element).
    pub note: String,
}

/// Reads the state list.
pub fn read_states(root: &Path) -> Result<Vec<State>, String> {
    let text = std::fs::read_to_string(root.join(STATES)).map_err(|e| format!("{STATES}: {e}"))?;
    let doc: Value = serde_json::from_str(&text).map_err(|e| format!("{STATES}: {e}"))?;
    let text_of = |row: &Value, key: &str| row[key].as_str().unwrap_or_default().to_owned();
    // Each row becomes a state; a row without an id is a mistake in the file
    doc.as_array()
        .ok_or_else(|| format!("{STATES} is not an array"))?
        .iter()
        .map(|row| {
            Ok(State {
                id: row["id"].as_str().ok_or("a state has no id")?.to_owned(),
                kind: text_of(row, "kind"),
                ts_open: text_of(row, "ts_open"),
                rust_open: text_of(row, "rust_open"),
                capture: row["capture"].as_bool().unwrap_or(false),
                note: text_of(row, "note"),
            })
        })
        .collect()
}

/// A window kind of `crates/shell/src/kinds.rs`.
#[derive(Clone, Debug)]
pub struct Kind {
    /// The default content size.
    pub size: (u32, u32),
}

/// Reads the window kinds table (`Name => ("id", "root", Class, w, h),`).
pub fn read_kinds(root: &Path) -> Result<BTreeMap<String, Kind>, String> {
    let text = std::fs::read_to_string(root.join("crates/shell/src/kinds.rs")).map_err(|e| e.to_string())?;
    let mut kinds = BTreeMap::new();
    // A table row has `=> ("` and ends with `),`; every other line is skipped
    for line in text.lines() {
        // Rows of the macro invocation only
        let Some((_, row)) = line.trim().split_once("=> (\"") else {
            continue;
        };
        let fields: Vec<&str> = row
            .trim_end_matches(&[')', ','][..])
            .split(',')
            .map(str::trim)
            .collect();
        // id, root, class, width, height
        if let [id, _root, _, w, h] = fields[..] {
            kinds.insert(
                id.trim_matches('"').to_owned(),
                Kind {
                    size: (w.parse().unwrap_or(0), h.parse().unwrap_or(0)),
                },
            );
        }
    }
    Ok(kinds)
}

/// The design sections: every `id="s-…"` of the design file.
pub fn design_sections(root: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(root.join("docs/design/v2/sharex-design.html")).unwrap_or_default();
    let mut found = Vec::new();
    // Every `id="s-` starts a section id; it ends at the next quote
    for part in text.split("id=\"s-").skip(1) {
        // The id up to the closing quote
        if let Some((tail, _)) = part.split_once('"') {
            found.push(format!("s-{tail}"));
        }
    }
    found.sort();
    found.dedup();
    found
}

/// The design section of a state: its own id, else its parent (`s-set-01-paths` -> `s-set-01`, `s-ed-07a` -> `s-ed-07`).
pub fn design_of(id: &str, sections: &[String]) -> Option<String> {
    let mut candidate = id.to_owned();
    // Strip a page suffix, then a letter suffix, until a section matches
    loop {
        // A section with this id exists
        if sections.contains(&candidate) {
            return Some(candidate);
        }
        let parts: Vec<&str> = candidate.split('-').collect();
        // `s-set-01-paths`: more than three parts, drop the last one
        if parts.len() > 3 {
            candidate = parts[..parts.len() - 1].join("-");
        } else if candidate.ends_with(|c: char| c.is_ascii_alphabetic())
            && candidate.len() > 4
            && parts.len() == 3
            && parts[2].len() > 2
        {
            // `s-ed-07a`: drop the letter
            candidate.pop();
        } else {
            // Nothing left to strip
            return None;
        }
    }
}

/// The picture size of a PNG, from its header (the first 24 bytes), without decoding it.
pub fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    // A PNG starts with the signature, then the IHDR chunk with width and height as big-endian numbers
    if bytes.len() < 24 || &bytes[1..4] != b"PNG" {
        return None;
    }
    let word = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    Some((word(16), word(20)))
}

/// Writes the Electron baseline `<id>.<theme>.png` of the pinned commit into `target/parity/electron/`, unless it is there.
fn extract_electron(root: &Path, id: &str, theme: &str) -> Result<PathBuf, String> {
    let target = root.join(OUT).join("electron").join(format!("{id}.{theme}.png"));
    // Already extracted by an earlier run
    if target.exists() {
        return Ok(target);
    }
    std::fs::create_dir_all(target.parent().ok_or("no parent folder")?).map_err(|e| e.to_string())?;
    // `git show <commit>:<path>` prints the file; no shell is involved
    let out = Command::new("git")
        .current_dir(root)
        .args(["show", &format!("{TS_COMMIT}:{TS_FOLDER}/{id}.{theme}.png")])
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    // A missing baseline is reported, not guessed
    if !out.status.success() {
        return Err(format!("no Electron baseline {id}.{theme}.png in {TS_COMMIT}"));
    }
    std::fs::write(&target, &out.stdout).map_err(|e| e.to_string())?;
    Ok(target)
}

/// The sidecar of a Rust picture, when the capture suite wrote one.
fn read_sidecar(root: &Path, id: &str, theme: &str) -> Option<Value> {
    let path = root.join(OUT).join("rust").join(format!("{id}.{theme}.json"));
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// What the method says about one state in one theme.
pub struct Entry {
    /// The state id.
    pub id: String,
    /// The theme.
    pub theme: String,
    /// The Electron picture size.
    pub electron: (u32, u32),
    /// The Rust picture: its size in logical pixels, the sidecar, and the verdict.
    pub rust: Option<(Value, Option<Verdict>)>,
}

/// Measures one state in one theme.
fn measure_one(root: &Path, state: &State, theme: &str, p: &Params) -> Result<Entry, String> {
    let electron_path = extract_electron(root, &state.id, theme)?;
    let electron_bytes = std::fs::read(&electron_path).map_err(|e| e.to_string())?;
    let electron = png_size(&electron_bytes).ok_or("the Electron picture is not a PNG")?;
    let rust_path = root
        .join(OUT)
        .join("rust")
        .join(format!("{}.{theme}.png", state.id));
    // No Rust picture: the state was not captured
    let Some(sidecar) = read_sidecar(root, &state.id, theme).filter(|_| rust_path.exists()) else {
        return Ok(Entry {
            id: state.id.clone(),
            theme: theme.to_owned(),
            electron,
            rust: None,
        });
    };
    let scale = sidecar["scale"].as_f64().unwrap_or(1.0).round().max(1.0) as usize;
    let (e_img, r_img) = (
        decode_png(&electron_bytes)?,
        decode_png(&std::fs::read(&rust_path).map_err(|e| e.to_string())?)?,
    );
    let (e_pic, r_pic) = (Pic::from_rgba(&e_img, 1), Pic::from_rgba(&r_img, scale));
    // A picture of the whole parent window cannot be compared with an element of it: size and layout stay unmeasured
    if sidecar["element_not_cropped"].as_bool() == Some(true) {
        return Ok(Entry {
            id: state.id.clone(),
            theme: theme.to_owned(),
            electron,
            rust: Some((sidecar, None)),
        });
    }
    let (verdict, eb, rb) = measure(&e_pic, &r_pic, p);
    // The method's reading of both pictures, for the sheet
    let overlay_dir = root.join(OUT).join("overlay");
    std::fs::create_dir_all(&overlay_dir).map_err(|e| e.to_string())?;
    // Both pictures, one overlay each
    for (who, pic, b) in [("electron", &e_pic, &eb), ("rust", &r_pic, &rb)] {
        // Every band of the region whose boundaries these are, drawn as a tick
        let rows: Vec<_> = regions(b, pic.w, pic.h, p)
            .iter()
            .flat_map(|r| bands(pic, b, *r, p))
            .collect();
        let marked = encode_png(&overlay(pic, b, &rows)?)?;
        std::fs::write(
            overlay_dir.join(format!("{}.{theme}.{who}.png", state.id)),
            marked,
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(Entry {
        id: state.id.clone(),
        theme: theme.to_owned(),
        electron,
        rust: Some((sidecar, Some(verdict))),
    })
}

/// The workspace root: the folder holding `Cargo.lock`.
fn workspace_root() -> PathBuf {
    PathBuf::from(".")
}

/// Reads `--ids a,b` and `--tol n` of the command line.
fn parse_args(args: &[String]) -> Result<(Option<Vec<String>>, Params, bool), String> {
    let mut ids = None;
    let mut params = Params::default();
    let mut inventory = false;
    let mut it = args.iter();
    // One argument at a time; a flag takes the next argument as its value
    while let Some(arg) = it.next() {
        // Each known flag
        match arg.as_str() {
            "inventory" => inventory = true,
            "--ids" => {
                ids = Some(
                    it.next()
                        .ok_or("--ids needs a list")?
                        .split(',')
                        .map(str::to_owned)
                        .collect(),
                )
            }
            "--tol" => {
                let n: usize = it
                    .next()
                    .ok_or("--tol needs a number")?
                    .parse()
                    .map_err(|_| "--tol is not a number")?;
                params.tol = n;
                params.band_tol = n.max(params.band_tol);
            }
            other => {
                // An unknown flag is a mistake in the command line: say what is allowed
                return Err(format!(
                    "unknown argument {other}\nusage: cargo xtask parity [inventory] [--ids a,b] [--tol N]"
                ));
            }
        }
    }
    Ok((ids, params, inventory))
}

/// `cargo xtask parity`.
pub fn run(args: &[String]) -> Result<(), String> {
    let root = workspace_root();
    let (ids, params, inventory) = parse_args(args)?;
    let states = read_states(&root)?;
    // `inventory` only rewrites the document from the state list and the last report; nothing is measured again
    if inventory {
        let text = std::fs::read_to_string(root.join(OUT).join("report.json"))
            .map_err(|e| format!("{OUT}/report.json: {e} (run `cargo xtask parity` first)"))?;
        let report: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        parity_report::write_inventory(&root, &states, &report)?;
        println!(
            "inventory: docs/plan/v3/07-layout-audit.md ({} states)",
            states.len()
        );
        // Nothing else to do in this mode
        return Ok(());
    }
    let selected: Vec<&State> = states
        .iter()
        .filter(|s| ids.as_ref().is_none_or(|l| l.contains(&s.id)))
        .collect();
    // Which states the user asked for must exist
    if selected.is_empty() {
        return Err("no state matches --ids".to_owned());
    }
    let mut entries = Vec::new();
    // Every state in both themes
    for state in &selected {
        for theme in THEMES {
            entries.push(measure_one(&root, state, theme, &params)?);
        }
    }
    // Control: the same state in its two themes has the same layout, so the method must call each pair a match
    let controls: Vec<Value> = selected
        .iter()
        .filter_map(|s| control_of(&root, s, &params))
        .collect();
    parity_report::write_report(&root, &selected, &entries, &controls, &params)?;
    parity_report::write_sheet(&root, &states, &entries)?;
    parity_report::print_summary(&entries);
    Ok(())
}

/// The control measurement of one state: dark against light, Electron against itself and Rust against itself. Colours differ,
/// the layout is the same, so a method that ignores colour and font noise must report a match. `None` when a picture is missing.
fn control_of(root: &Path, state: &State, p: &Params) -> Option<Value> {
    // One pair of pictures, as the measurement reads them (`scale` from the sidecar for Rust)
    let pair = |dir: &str, scale: usize| -> Option<(Pic, Pic)> {
        let read = |theme: &str| {
            let bytes =
                std::fs::read(root.join(OUT).join(dir).join(format!("{}.{theme}.png", state.id))).ok()?;
            decode_png(&bytes).ok().map(|img| Pic::from_rgba(&img, scale))
        };
        Some((read("dark")?, read("light")?))
    };
    let scale = read_sidecar(root, &state.id, "dark")?["scale"]
        .as_f64()
        .unwrap_or(1.0)
        .round()
        .max(1.0) as usize;
    let (electron, rust) = (pair("electron", 1)?, pair("rust", scale)?);
    // The verdicts of both controls in one object
    let summary = |(dark, light): &(Pic, Pic)| {
        let (v, _, _) = measure(dark, light, p);
        json!({
            "layout_ok": v.layout_ok,
            "recall": v.boundaries.recall,
            "precision": v.boundaries.precision,
            "missing_boundaries": v.boundaries.missing.len(),
            "extra_boundaries": v.boundaries.extra.len(),
            "rows": [v.bands.counts.0, v.bands.counts.1],
            "rows_moved": v.bands.moved.len(),
            "rows_missing": v.bands.missing.len(),
            "rows_extra": v.bands.extra.len(),
            "worst_offset": v.bands.worst_offset,
            "same_columns": v.bands.same_columns,
            "differences": v.differences.len(),
            "first": v.differences.iter().take(3).collect::<Vec<_>>(),
        })
    };
    Some(
        json!({ "id": state.id, "electron_dark_vs_light": summary(&electron), "rust_dark_vs_light": summary(&rust) }),
    )
}

/// A JSON view of a verdict for the report.
pub fn verdict_json(v: &Verdict) -> Value {
    json!({
        "electron_size": [v.sizes.0.0, v.sizes.0.1],
        "rust_size": [v.sizes.1.0, v.sizes.1.1],
        "size_ok": v.size_ok,
        "layout_ok": v.layout_ok,
        "boundary_recall": (v.boundaries.recall * 1000.0).round() / 1000.0,
        "boundary_precision": (v.boundaries.precision * 1000.0).round() / 1000.0,
        "boundaries": [v.boundaries.counts.0, v.boundaries.counts.1],
        "rows": [v.bands.counts.0, v.bands.counts.1],
        "rows_matched": v.bands.matched,
        "rows_worst_offset": v.bands.worst_offset,
        "rows_mean_offset": (v.bands.mean_offset * 10.0).round() / 10.0,
        "differences": v.differences,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sx_e2e_client::png::Rgba;

    /// A page suffix or a letter suffix falls back to the parent section; an id with no parent has none.
    #[test]
    fn a_state_maps_to_its_design_section() {
        let sections: Vec<String> = ["s-set-01", "s-ed-07", "s-shell-01", "s-cu-01"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        // Exact id, page suffix (also a two-word page), letter suffix, and no section at all
        assert_eq!(design_of("s-shell-01", &sections).as_deref(), Some("s-shell-01"));
        assert_eq!(
            design_of("s-set-01-paths", &sections).as_deref(),
            Some("s-set-01")
        );
        assert_eq!(
            design_of("s-set-01-clipboard-formats", &sections).as_deref(),
            Some("s-set-01")
        );
        assert_eq!(design_of("s-ed-07a", &sections).as_deref(), Some("s-ed-07"));
        assert_eq!(design_of("s-cu-01a", &sections).as_deref(), Some("s-cu-01"));
        assert_eq!(design_of("s-new-01", &sections), None);
    }

    /// The size comes from the header of a PNG, and bytes that are not a PNG give none.
    #[test]
    fn a_png_size_is_read_from_its_header() {
        // Signature, a 13-byte IHDR chunk header, then width 900 and height 720 as big-endian numbers
        let mut bytes = vec![
            0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, b'I', b'H', b'D', b'R',
        ];
        bytes.extend_from_slice(&900u32.to_be_bytes());
        bytes.extend_from_slice(&720u32.to_be_bytes());
        assert_eq!(png_size(&bytes), Some((900, 720)));
        assert_eq!(png_size(b"not a picture, but long enough to try"), None);
    }

    /// A row of the window kinds table gives its id and content size; other lines are ignored.
    #[test]
    fn the_kinds_table_is_read_from_its_rows() {
        // A temp folder with a two-row kinds file, as the workspace root of the reader
        let dir = std::env::temp_dir().join(format!("parity-kinds-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("crates/shell/src")).expect("a temp folder");
        std::fs::write(
            dir.join("crates/shell/src/kinds.rs"),
            "window_kinds! {\n    Main => (\"main\", \"s-main-root\", Normal, 1000, 700),\n    // a comment\n    About => (\"about\", \"s-shell-06\", Tool, 520, 420),\n}\n",
        )
        .expect("a kinds file");
        let kinds = read_kinds(&dir).expect("the kinds");
        assert_eq!(kinds["main"].size, (1000, 700));
        assert_eq!(kinds["about"].size, (520, 420));
        assert_eq!(kinds.len(), 2);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A PNG of `w` x `h` with a panel colour left of `divider` and a page colour right of it: one full-height boundary at
    /// x = `divider` (a step of 14 to 20 levels per channel, over the edge threshold 10).
    fn divided_png(w: u32, h: u32, divider: u32) -> Vec<u8> {
        let mut data = Vec::new();
        // Row by row, every pixel as RGBA
        for _y in 0..h {
            for x in 0..w {
                // Panel left of the divider, page right of it
                let [r, g, b] = if x < divider { [34, 38, 48] } else { [20, 22, 28] };
                data.extend_from_slice(&[r, g, b, 255]);
            }
        }
        encode_png(&Rgba::new(w, h, data).expect("a pixel buffer")).expect("a PNG")
    }

    /// R4 (Stage F: the tool compares Rust against Electron): `measure_one` reads the Electron baseline and the Rust picture
    /// of a state from their own folders and measures the one against the other. Two different pictures must show their
    /// differences, in the right order (Electron first); a picture compared with itself (or the pair swapped) would not.
    #[test]
    fn r4_measure_one_compares_the_rust_picture_with_the_electron_picture() {
        // A temp workspace holding an already extracted Electron baseline (so git is not asked) and a Rust picture with its sidecar
        let root = std::env::temp_dir().join(format!("parity-measure-one-{}", std::process::id()));
        let (electron_dir, rust_dir) = (root.join(OUT).join("electron"), root.join(OUT).join("rust"));
        std::fs::create_dir_all(&electron_dir).expect("an electron folder");
        std::fs::create_dir_all(&rust_dir).expect("a rust folder");
        // Electron: 900x690 with its divider at x=236; Rust: 1000x690 with its divider at x=300
        std::fs::write(
            electron_dir.join("s-test-01.dark.png"),
            divided_png(900, 690, 236),
        )
        .expect("the baseline");
        std::fs::write(rust_dir.join("s-test-01.dark.png"), divided_png(1000, 690, 300))
            .expect("the Rust picture");
        std::fs::write(rust_dir.join("s-test-01.dark.json"), r#"{"scale": 1}"#).expect("the sidecar");
        let state = State {
            id: "s-test-01".to_owned(),
            kind: String::new(),
            ts_open: String::new(),
            rust_open: String::new(),
            capture: true,
            note: String::new(),
        };
        let entry = measure_one(&root, &state, "dark", &Params::default()).expect("a measured entry");
        std::fs::remove_dir_all(&root).ok();
        // The Electron size is the baseline's own
        assert_eq!(entry.electron, (900, 690));
        let (_, verdict) = entry.rust.expect("a Rust picture was found");
        let v = verdict.expect("the picture is measured");
        // Electron first, Rust second, and the two sizes are the two pictures' own
        assert_eq!(v.sizes, ((900, 690), (1000, 690)));
        assert!(!v.size_ok);
        assert!(!v.layout_ok, "differences: {:?}", v.differences);
        // The sentences name each picture's own divider under its own name
        assert!(
            v.differences
                .iter()
                .any(|d| d == "size: Electron 900x690, Rust 1000x690"),
            "{:?}",
            v.differences
        );
        assert!(
            v.differences
                .iter()
                .any(|d| d.starts_with("vertical boundary x=236 (y 0-690) in Electron")),
            "{:?}",
            v.differences
        );
        assert!(
            v.differences
                .iter()
                .any(|d| d.starts_with("vertical boundary x=300 (y 0-690) in Rust")),
            "{:?}",
            v.differences
        );
    }
}
