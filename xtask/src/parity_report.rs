//! The outputs of `cargo xtask parity`: `target/parity/report.json`, the side-by-side sheet `target/parity/sheet.html` and the
//! inventory `docs/plan/v3/07-layout-audit.md`.

use crate::parity::{Entry, OUT, State, THEMES, design_of, design_sections, read_kinds, verdict_json};
use crate::parity_image::Params;
use serde_json::{Value, json};
use std::path::Path;

/// The status of one entry, in words the inventory and the sheet share.
pub fn status_of(entry: &Entry) -> &'static str {
    // No Rust picture: the capture suite has no opener, or it failed
    let Some((_, verdict)) = &entry.rust else {
        return "not captured";
    };
    // A picture of the whole parent window: nothing to measure
    let Some(v) = verdict else {
        return "element not cropped (not measured)";
    };
    // "Close": the layout is not ok but at least 90 % of the boundary length agrees both ways (a few controls differ)
    let close = v.boundaries.recall.min(v.boundaries.precision) >= 0.9;
    // The combinations of the two measured checks
    match (v.size_ok, v.layout_ok, close) {
        (true, true, _) => "size ok, layout ok",
        (true, false, true) => "size ok, layout close",
        (true, false, false) => "size ok, layout differs",
        (false, true, _) => "size differs, layout ok",
        (false, false, true) => "size differs, layout close",
        (false, false, false) => "size differs, layout differs",
    }
}

/// The report entry of one state and theme.
fn entry_json(entry: &Entry, design: Option<&String>) -> Value {
    let rust = entry.rust.as_ref().map(|(sidecar, verdict)| {
        json!({
            "viewport": sidecar["viewport"],
            "crop_to": sidecar["crop_to"],
            "element_not_cropped": sidecar["element_not_cropped"],
            "png": sidecar["png"],
            "scale": sidecar["scale"],
            "logical": sidecar["logical"],
            "verdict": verdict.as_ref().map(verdict_json),
        })
    });
    json!({
        "id": entry.id,
        "theme": entry.theme,
        "design": design,
        "electron_size": [entry.electron.0, entry.electron.1],
        "rust": rust,
        "status": status_of(entry),
    })
}

/// Writes `target/parity/report.json` and returns it.
pub fn write_report(
    root: &Path,
    states: &[&State],
    entries: &[Entry],
    controls: &[Value],
    p: &Params,
) -> Result<Value, String> {
    // The design sections tell each state's design link
    let sections = design_sections(root);
    // One report row per picture
    let rows: Vec<Value> = entries
        .iter()
        .map(|e| entry_json(e, design_of(&e.id, &sections).as_ref()))
        .collect();
    let count = |status: &str| entries.iter().filter(|e| status_of(e) == status).count();
    let report = json!({
        "ts_commit": crate::parity::TS_COMMIT,
        "params": {
            "edge_t": p.edge_t, "min_run": p.min_run, "gap": p.gap, "merge": p.merge, "tol": p.tol, "major": p.major,
            "detail_t": p.detail_t, "band_gap": p.band_gap, "band_tol": p.band_tol, "size_tol": p.size_tol,
        },
        "states": states.len(),
        "pictures": entries.len(),
        "summary": {
            "not_captured": count("not captured"),
            "not_measured": count("element not cropped (not measured)"),
            "size_ok_layout_ok": count("size ok, layout ok"),
            "size_ok_layout_close": count("size ok, layout close"),
            "size_ok_layout_differs": count("size ok, layout differs"),
            "size_differs_layout_ok": count("size differs, layout ok"),
            "size_differs_layout_close": count("size differs, layout close"),
            "size_differs_layout_differs": count("size differs, layout differs"),
        },
        "controls": controls,
        "entries": rows,
    });
    let path = root.join(OUT).join("report.json");
    std::fs::create_dir_all(path.parent().ok_or("no parent")?).map_err(|e| e.to_string())?;
    std::fs::write(
        &path,
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(report)
}

/// Prints one line per status and the files written.
pub fn print_summary(entries: &[Entry]) {
    let mut counts: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    // Count the pictures per status
    for entry in entries {
        *counts.entry(status_of(entry)).or_default() += 1;
    }
    println!("parity: {} pictures measured", entries.len());
    // One line per status, in alphabetical order
    for (status, n) in counts {
        println!("  {n:4}  {status}");
    }
    println!("report: {OUT}/report.json   sheet: {OUT}/sheet.html");
}

/// HTML-escapes text.
fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The list of measured differences of an entry as HTML.
fn differences_html(entry: &Entry) -> String {
    // No Rust picture: say so
    let Some((sidecar, verdict)) = &entry.rust else {
        return "<p class=muted>Rust screen not captured (see the inventory column \"How Rust opens it\").</p>".to_owned();
    };
    // A picture of the parent window: the owner compares by eye
    let Some(v) = verdict else {
        return format!(
            "<p class=muted>Rust draws this inside the window <code>{}</code> and has no element bounds, so the whole window is shown and nothing is measured.</p>",
            esc(sidecar["viewport"].as_str().unwrap_or(""))
        );
    };
    let mut html = format!(
        "<p>Size: Electron <b>{}x{}</b>, Rust <b>{}x{}</b> (logical px) &middot; boundaries {}/{} &middot; recall {:.0}% precision {:.0}% &middot; rows {}/{} ({} matched)</p>",
        v.sizes.0.0,
        v.sizes.0.1,
        v.sizes.1.0,
        v.sizes.1.1,
        v.boundaries.counts.0,
        v.boundaries.counts.1,
        v.boundaries.recall * 100.0,
        v.boundaries.precision * 100.0,
        v.bands.counts.0,
        v.bands.counts.1,
        v.bands.matched,
    );
    // The differences, or the statement that there are none
    if v.differences.is_empty() {
        html.push_str("<p class=ok>No difference found.</p>");
    } else {
        html.push_str("<ul>");
        // At most 12 lines per picture keep the sheet readable; the report has them all
        for line in v.differences.iter().take(12) {
            html.push_str(&format!("<li>{}</li>", esc(line)));
        }
        // The rest is counted
        if v.differences.len() > 12 {
            html.push_str(&format!(
                "<li class=muted>… and {} more in report.json</li>",
                v.differences.len() - 12
            ));
        }
        html.push_str("</ul>");
    }
    html
}

/// One picture cell: the picture, or a note that there is none.
fn picture(path: &str, exists: bool) -> String {
    // No file: an empty cell with a note
    if !exists {
        return "<div class=none>no picture</div>".to_owned();
    }
    format!("<a href=\"{path}\"><img loading=lazy src=\"{path}\"></a>")
}

/// Writes `target/parity/sheet.html`: per state Rust | Electron in both themes, the design link, the measured differences,
/// the method's reading of both pictures, and a sign-off column.
pub fn write_sheet(root: &Path, states: &[State], entries: &[Entry]) -> Result<(), String> {
    let sections = design_sections(root);
    let mut body = String::new();
    // Every state that was measured, in the order of the state list
    for state in states {
        let mine: Vec<&Entry> = entries.iter().filter(|e| e.id == state.id).collect();
        // A state outside this run (--ids) is not in the sheet
        if mine.is_empty() {
            continue;
        }
        let design = design_of(&state.id, &sections);
        let link = design.map_or_else(
            || "<span class=muted>no design section</span>".to_owned(),
            |d| format!("<a href=\"../../docs/design/v2/sharex-design.html#{d}\">design {d}</a>"),
        );
        body.push_str(&format!(
            "<section id=\"{0}\"><h2>{0}</h2><p class=meta>{1} &middot; {2}</p>",
            state.id,
            link,
            esc(&state.note)
        ));
        // Rust left, Electron right, one row per theme
        body.push_str("<table class=pair>");
        // Each theme is one row
        for theme in THEMES {
            let rust = format!("rust/{}.{theme}.png", state.id);
            let electron = format!("electron/{}.{theme}.png", state.id);
            let has_rust = root.join(OUT).join(&rust).exists();
            body.push_str(&format!(
                "<tr><th>{theme}</th><td><div class=cap>Rust</div>{}</td><td><div class=cap>Electron</div>{}</td></tr>",
                picture(&rust, has_rust),
                picture(&electron, true),
            ));
        }
        body.push_str("</table>");
        // The measured differences of each theme, then the method's reading
        for entry in mine {
            body.push_str(&format!(
                "<div class=diff><b>{}</b> &middot; {}{}</div>",
                entry.theme,
                status_of(entry),
                differences_html(entry)
            ));
        }
        let (r, e) = (
            format!("overlay/{}.dark.rust.png", state.id),
            format!("overlay/{}.dark.electron.png", state.id),
        );
        // The method's reading is only there for measured pictures
        if root.join(OUT).join(&r).exists() {
            body.push_str(&format!("<details><summary>how the tool read the dark pictures (magenta = vertical boundary, cyan = horizontal, green = content rows)</summary><div class=read><img loading=lazy src=\"{r}\"><img loading=lazy src=\"{e}\"></div></details>"));
        }
        body.push_str(&format!(
            "<div class=sign><label><input type=checkbox data-id=\"{0}\" data-k=ok> signed off: matches</label> <label><input type=checkbox data-id=\"{0}\" data-k=fix> needs a fix</label> <input type=text data-id=\"{0}\" data-k=note placeholder=\"note\"></div></section>",
            state.id
        ));
    }
    let page = format!(
        "<!doctype html><meta charset=utf-8><title>ShareX layout audit</title><style>{CSS}</style><h1>Layout audit: Rust vs Electron</h1>\
<p class=muted>Left Rust, right Electron (main @ {commit}). Sizes are logical px. The sign-off boxes are kept in this browser; <button id=export>export sign-off JSON</button> saves them as a file.</p>{body}<script>{JS}</script>",
        commit = crate::parity::TS_COMMIT,
    );
    std::fs::write(root.join(OUT).join("sheet.html"), page).map_err(|e| e.to_string())
}

/// Styles of the sheet.
const CSS: &str = "body{font:14px system-ui;margin:20px;background:#fafafa;color:#222}section{background:#fff;border:1px solid #ddd;border-radius:6px;padding:10px 14px;margin:14px 0}h2{margin:0 0 4px}.meta,.muted{color:#777}.pair{border-collapse:collapse}.pair td,.pair th{vertical-align:top;padding:4px 8px;border-top:1px solid #eee}.pair img{max-width:46vw;max-height:520px;border:1px solid #ccc}.cap{font-size:12px;color:#555}.none{width:200px;height:60px;border:1px dashed #bbb;color:#999;display:flex;align-items:center;justify-content:center}.diff{margin:6px 0;padding:4px 8px;background:#f6f6f6}.diff ul{margin:4px 0 4px 18px;padding:0}.ok{color:#080}.sign{margin-top:8px;padding-top:6px;border-top:1px dashed #ccc}.read img{max-width:46vw;margin-right:8px}code{background:#eee;padding:0 3px}";

/// Sign-off persistence: checkboxes and notes in localStorage, and an export of all of them.
const JS: &str = "const K='parity-signoff';const s=JSON.parse(localStorage.getItem(K)||'{}');document.querySelectorAll('[data-id]').forEach(e=>{const id=e.dataset.id,k=e.dataset.k;s[id]=s[id]||{};if(e.type==='checkbox')e.checked=!!s[id][k];else e.value=s[id][k]||'';e.addEventListener('change',()=>{s[id][k]=e.type==='checkbox'?e.checked:e.value;localStorage.setItem(K,JSON.stringify(s))})});document.getElementById('export').onclick=()=>{const a=document.createElement('a');a.href=URL.createObjectURL(new Blob([JSON.stringify(s,null,2)],{type:'application/json'}));a.download='signoff.json';a.click()};";

/// A state's cell of the inventory: the status of both themes in one phrase.
fn status_cell(id: &str, report: &Value) -> String {
    let mut seen: Vec<String> = Vec::new();
    // The status of each theme, once each
    for entry in report["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["id"] == id)
    {
        let status = entry["status"].as_str().unwrap_or("").to_owned();
        // Equal statuses of the two themes are one phrase
        if !seen.contains(&status) {
            seen.push(status);
        }
    }
    // Not in the report at all: no run has measured it
    if seen.is_empty() {
        return "not measured yet".to_owned();
    }
    // Sign-off is the owner's and is only recorded in the sheet
    format!("{}; sign-off: open", seen.join(" / "))
}

/// Rewrites `docs/plan/v3/07-layout-audit.md`.
pub fn write_inventory(root: &Path, states: &[State], report: &Value) -> Result<(), String> {
    let (kinds, sections) = (read_kinds(root)?, design_sections(root));
    let mut rows = String::new();
    let (mut capturable, mut with_design) = (0, 0);
    // One row per state, in the order of the state list
    for state in states {
        let electron = crate::parity::png_size(
            &std::fs::read(
                root.join(OUT)
                    .join("electron")
                    .join(format!("{}.dark.png", state.id)),
            )
            .unwrap_or_default(),
        );
        let design = design_of(&state.id, &sections);
        // Counted for the header
        if state.capture {
            capturable += 1;
        }
        // Counted for the header
        if design.is_some() {
            with_design += 1;
        }
        let kind = kinds.get(&state.kind).map_or_else(
            || {
                // A state drawn inside another window has no kind of its own
                if state.kind.is_empty() {
                    "inside another window".to_owned()
                } else {
                    format!("`{}` (unknown kind)", state.kind)
                }
            },
            |k| format!("`{}` {}x{}", state.kind, k.size.0, k.size.1),
        );
        rows.push_str(&format!(
            "| `{}` | dark, light | {} | {} | {} | {} | {} | {} |\n",
            state.id,
            design.map_or_else(|| "none".to_owned(), |d| format!("`{d}`")),
            electron.map_or_else(|| "?".to_owned(), |(w, h)| format!("{w}x{h}")),
            kind,
            cell(&state.ts_open),
            cell(&format!(
                "{}{}",
                if state.capture {
                    "**captured**: "
                } else {
                    "**no**: "
                },
                state.rust_open
            )),
            status_cell(&state.id, report),
        ));
    }
    let text = format!(
        "{HEAD}\n- States: **{total}** ({pictures} Electron pictures, each in dark and light).\n- With a design section in `docs/design/v2/sharex-design.html`: **{with_design}**; without: **{no_design}**.\n- Rust states the capture suite opens now: **{capturable}**; not openable yet: **{missing}**.\n\n| State | Themes | Design section | Electron size (px) | Rust window kind and `kinds.rs` size | How `$TS` opens it | How Rust opens it | Status |\n|---|---|---|---|---|---|---|---|\n{rows}\n{TAIL}",
        total = states.len(),
        pictures = states.len() * 2,
        no_design = states.len() - with_design,
        missing = states.len() - capturable,
    );
    std::fs::write(root.join("docs/plan/v3/07-layout-audit.md"), text).map_err(|e| e.to_string())
}

/// A table cell: pipes escaped, line breaks removed.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

/// The part of the inventory above the table.
const HEAD: &str = "# 07 · Layout audit: every Electron screen state against its Rust screen

Back to [README](README.md). Stage F of [06](06-parity-map-and-next-steps.md). Generated by `cargo xtask parity inventory` from
`apps/desktop/tests/e2e/layout_parity/states.json`, `crates/shell/src/kinds.rs`, the design file and the last
`target/parity/report.json`; edit the state list, not this table.

**Pass rule (owner, decided):** a screen matches when (1) its window size is the same as Electron's (logical px) and (2) its main
regions and controls are in the same place and order within a small tolerance, measured from both screenshots, and (3) the owner
signs off its side-by-side sheet. It is *not* the 0.2 % pixel rule of the old Stage F text.

**How to run:** `cargo xtask e2e --suite layout_parity` captures the Rust screens into `target/parity/rust/` (about 6 minutes; it
asserts only that each screen opened); `cargo xtask parity` extracts the 286 Electron pictures from the pinned `$TS` commit into
`target/parity/electron/`, measures every pair and writes `target/parity/report.json` and `target/parity/sheet.html`;
`cargo xtask parity inventory` rewrites this file from the last report (it measures nothing).

**Electron pictures** are element screenshots of the screen root (`data-testid=\"s-…\"`) at device scale 1, so the picture size is the
element's CSS size: the window content without the OS title bar. Digits are masked to `0` and run-dependent text is replaced, so
text content is never compared. Some `$TS` specs force a window size (`setContentSize`, `setSize`); the size column is the picture
size, and the remark says when it is not the designed size.

**Method** (`xtask/src/parity_image.rs`, tolerances printed in `report.json`):

1. *Size*: both sizes in logical px (a 2x Rust picture is averaged down; the capture records the scale). Equal within 2 px.
2. *Boundaries*: long straight colour edges (a channel step of at least 10 across a run of at least 24 px, gaps up to 2 px, the two
   edges of a thin line merged). Text strokes are shorter than that and are ignored, so font rendering and anti-aliasing do not
   move the result. Two boundaries match when their positions agree within **4 px** measured from the left/top edge or from the
   right/bottom edge, and their spans overlap by 60 %. Recall (Electron boundaries Rust has) and precision (Rust boundaries
   Electron has) are by length; every unmatched boundary of 100 px or more is listed with its nearest counterpart.
3. *Content rows*: pixels off any boundary with a contrast of at least 32 form detail; detail rows inside one column region
   (regions are cut by full-height boundaries; full-height boundaries within **4 px** of each other are one cut) form bands (one
   line of text or one row of controls). Bands pair in order when their vertical centres are within **6 px**; unpaired bands
   are listed, and the offset of paired ones is reported.
4. *Verdict*: layout ok when recall and precision are at least 90 %, no major boundary (100 px or longer) is unmatched, **no row
   is unpaired** (a control row that only Electron or only Rust has, or that is more than 6 px off, fails the screen), the column
   count agrees and no paired row is more than 6 px off; \"close\" when recall and precision are at least 90 % but one of the
   other rules fails. Every verdict other than layout ok lists at least one sentence saying why (when only the boundary-length
   shares are under 90 %, the sentence gives both shares). Bands touching the picture's top or bottom edge are ignored (window
   corners, content cut by the picture). A control (the same screen in its two themes, same layout) is measured for every captured
   state and listed in `report.json` under `controls`; a method that is right must call each control a match.

A state whose Electron picture is an element of a larger window and whose Rust element has no accessibility bounds is captured as
the whole window and marked `element not cropped (not measured)`; its sheet entry is for the eye only.

## States
";

/// The part of the inventory below the table.
const TAIL: &str = "## What is needed to cover the rest

See the \"No\" rows: each names why the Rust screen cannot be opened by the suite yet (window not built, no control-channel entry, or
an opener not written). Add an opener to `layout_parity.rs`, set `capture` to true in `states.json`, rerun the three commands above.
";
