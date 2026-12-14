//! Port of `$TS` `tools-data.test.ts` (plan P7-07, P7-08): the QR code (S-TOOL-11), metadata (S-TOOL-12), hash checker
//! (S-TOOL-20) and directory indexer (S-TOOL-21) windows open from their commands and every control's effect is read
//! back from the screen, the clipboard or a file on disk. Real windows: run under the screen lock.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::Duration;
use sx_e2e_client::editor::{click, fill, text_of};
use sx_e2e_client::harness::{trigger_job, wait_for};
use sx_e2e_client::pipeline::read_clipboard;
use sx_e2e_client::screens::test_ids_in;
use sx_e2e_client::session::{Session, SessionOptions};

const QR: &str = "qr-code";
const METADATA: &str = "metadata-tool";
const HASH: &str = "hash-checker";
const INDEXER: &str = "directory-indexer";

/// A folder of this test's own, empty.
fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("tools-data-e2e")
        .join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// Runs `body` on a fresh app with mock providers.
fn run(body: impl FnOnce(&mut Session) -> Result<(), String>) {
    // Provider hosts are answered by the mock host the session starts
    let options = SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        mock_providers: true,
        ..SessionOptions::default()
    };
    let mut s = Session::start(&options).unwrap();
    // The app is closed whether the body passed or failed; the failure is reported after
    let outcome = body(&mut s);
    s.close();
    outcome.unwrap();
}

/// Waits until `viewport` draws the widget `id`.
fn wait_id(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(20), id, || {
        test_ids_in(&s.client.inspect(viewport).unwrap_or_default())
            .iter()
            .any(|i| i == id)
            .then_some(())
    })
}

/// Waits until the label or value of `id` equals `want`.
fn wait_text(s: &mut Session, viewport: &str, id: &str, want: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(15), &format!("{id} = {want}"), || {
        (text_of(&mut s.client, viewport, id) == want).then_some(())
    })
}

/// Waits until the text of `id` satisfies `ok`.
fn wait_where(s: &mut Session, viewport: &str, id: &str, ok: impl Fn(&str) -> bool) -> Result<(), String> {
    wait_for(Duration::from_secs(15), id, || {
        ok(&text_of(&mut s.client, viewport, id)).then_some(())
    })
}

/// Whether the control `id` is disabled in the accessibility tree.
fn is_disabled(s: &mut Session, viewport: &str, id: &str) -> bool {
    let tree = s.client.inspect(viewport).unwrap_or_default();
    let nodes = tree["nodes"].as_array().cloned().unwrap_or_default();
    // A node that is not drawn counts as not disabled so the caller's wait keeps going
    nodes
        .iter()
        .find(|n| n["id"].as_str() == Some(id))
        .is_some_and(|n| !n["enabled"].as_bool().unwrap_or(true))
}

/// Waits until the control `id` is (not) disabled.
fn wait_disabled(s: &mut Session, viewport: &str, id: &str, want: bool) -> Result<(), String> {
    wait_for(Duration::from_secs(15), id, || {
        (is_disabled(s, viewport, id) == want).then_some(())
    })
}

/// Queues the answer of the next native picker (`open`, `save` or `folder`).
fn answer(s: &mut Session, kind: &str, path: &Path) -> Result<(), String> {
    s.client.call(
        "platform.fake.dialogs.answer",
        json!({ "kind": kind, "path": path.to_string_lossy() }),
    )?;
    Ok(())
}

/// Waits until the file at `path` exists and `ok` accepts its bytes.
fn wait_file(path: &Path, ok: impl Fn(&[u8]) -> bool) -> Result<(), String> {
    wait_for(Duration::from_secs(15), &path.to_string_lossy(), || {
        std::fs::read(path).ok().filter(|b| ok(b)).map(|_| ())
    })
}

/// A tiny opaque picture.
fn solid_png() -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 8, 8);
    // 8 × 8 pixels, 8-bit RGBA, one flat grey: only that a tool can decode it matters
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[200u8; 8 * 8 * 4])
        .unwrap();
    out
}

/// Opens a window through its command and waits until its `root` control is drawn.
fn open(
    s: &mut Session,
    command: &str,
    file: Option<&Path>,
    viewport: &str,
    root: &str,
) -> Result<(), String> {
    let params = file.map_or(json!({}), |f| json!({ "file": f.to_string_lossy() }));
    trigger_job(&mut s.client, command, params)?;
    wait_id(s, viewport, root)
}

/// Covers: [F-T-02][S-TOOL-11] empty content shows the hint and locks the outputs; typing makes a code that Copy
/// puts on the clipboard; clearing returns to the hint
#[test]
fn the_qr_window_starts_empty_and_copies_a_typed_code() {
    run(|s| {
        // Scenario: the TS o1/c01/c02 steps 1-4
        open(s, "tools.qr.open", None, QR, "s-qr-content")?;
        wait_id(s, QR, "s-qr-empty")?;
        // Without content the three outputs are locked
        for id in ["s-qr-copy", "s-qr-save", "s-qr-upload"] {
            wait_disabled(s, QR, id, true)?;
        }
        // Typing makes a code, which unlocks Copy
        fill(&mut s.client, QR, "s-qr-content", "https://getsharex.com")?;
        wait_id(s, QR, "s-qr-preview")?;
        wait_disabled(s, QR, "s-qr-copy", false)?;
        click(&mut s.client, QR, "s-qr-copy")?;
        wait_for(Duration::from_secs(10), "QR code on the clipboard", || {
            read_clipboard(&mut s.client).ok()?.has_image.then_some(())
        })?;
        fill(&mut s.client, QR, "s-qr-content", "")?;
        wait_id(s, QR, "s-qr-empty")
    });
}

/// Covers: [F-T-02][S-TOOL-11] Save writes the code as a PNG and reports it; Scan image reads it back into the box
#[test]
fn the_qr_window_saves_a_png_and_scans_it_back() {
    run(|s| {
        // Scenario: the TS c03 and c04
        let dir = folder("qr");
        open(s, "tools.qr.open", None, QR, "s-qr-content")?;
        fill(&mut s.client, QR, "s-qr-content", "round trip 42")?;
        wait_id(s, QR, "s-qr-preview")?;
        let target = dir.join("qr-saved.png");
        answer(s, "save", &target)?;
        click(&mut s.client, QR, "s-qr-save")?;
        wait_file(&target, |b| b.get(1..4) == Some(b"PNG"))?;
        wait_text(s, QR, "s-qr-status", "QR code saved.")?;
        // Clear the box and scan the saved picture
        fill(&mut s.client, QR, "s-qr-content", "")?;
        answer(s, "open", &target)?;
        click(&mut s.client, QR, "s-qr-scan-image")?;
        wait_text(s, QR, "s-qr-content", "round trip 42")?;
        wait_text(s, QR, "s-qr-status", "Decoded 1 value(s).")
    });
}

/// Covers: [F-T-06][S-TOOL-12] starts empty; a file opened from the dialog shows its name, path and tag count
#[test]
fn the_metadata_window_starts_empty_and_opens_a_file() {
    run(|s| {
        // Scenario: the TS o1/c01/c02
        let dir = folder("metadata");
        open(s, "tools.metadata.open", None, METADATA, "s-md-open")?;
        wait_text(s, METADATA, "s-md-name", "No file selected")?;
        wait_text(
            s,
            METADATA,
            "s-md-message",
            "Open or drop a file to inspect its metadata",
        )?;
        wait_disabled(s, METADATA, "s-md-copy", true)?;
        wait_disabled(s, METADATA, "s-md-strip", true)?;
        let picture = dir.join("meta.png");
        std::fs::write(&picture, solid_png()).unwrap();
        answer(s, "open", &picture)?;
        click(&mut s.client, METADATA, "s-md-open")?;
        wait_text(s, METADATA, "s-md-name", "meta.png")?;
        wait_text(s, METADATA, "s-md-path", &picture.to_string_lossy())?;
        // The count names exactly the rows listed
        let count = text_of(&mut s.client, METADATA, "s-md-count");
        let want: usize = count
            .split(' ')
            .next()
            .and_then(|n| n.parse().ok())
            .ok_or(count.clone())?;
        let ids = test_ids_in(&s.client.inspect(METADATA).unwrap_or_default());
        let rows = ids.iter().filter(|i| i.starts_with("s-md-row-")).count();
        assert_eq!(rows, want, "rows drawn vs `{count}`");
        Ok(())
    });
}

/// Covers: [F-T-06][S-TOOL-12] a file handed over by the job opens at start
#[test]
fn the_metadata_window_reads_the_job_file() {
    run(|s| {
        // Scenario: the TS c03
        let picture = folder("metadata-job").join("job-meta.png");
        std::fs::write(&picture, solid_png()).unwrap();
        open(s, "tools.metadata.open", Some(&picture), METADATA, "s-md-open")?;
        wait_text(s, METADATA, "s-md-name", "job-meta.png")
    });
}

/// Covers: [F-T-05][S-TOOL-20] a job file is hashed with SHA-256; a matching target is `match`, another `differ`
#[test]
fn the_hash_window_hashes_the_job_file_and_compares_the_target() {
    run(|s| {
        // Scenario: the TS o1/c01; "abc" has the well-known digest
        let file = folder("hash").join("hash-me.txt");
        std::fs::write(&file, "abc").unwrap();
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        open(s, "tools.hash.open", Some(&file), HASH, "s-hc-check")?;
        wait_text(s, HASH, "s-hc-first", &file.to_string_lossy())?;
        click(&mut s.client, HASH, "s-hc-check")?;
        wait_where(s, HASH, "s-hc-result", |t| t.to_lowercase() == expected)?;
        fill(&mut s.client, HASH, "s-hc-target", expected)?;
        wait_text(s, HASH, "s-hc-target-box", "match")?;
        fill(&mut s.client, HASH, "s-hc-target", "0000")?;
        wait_text(s, HASH, "s-hc-target-box", "differ")
    });
}

/// Covers: [F-T-05][S-TOOL-20] Compare two files shows the second row
#[test]
fn the_hash_window_compare_adds_the_second_file() {
    run(|s| {
        // Scenario: the TS c02
        open(s, "tools.hash.open", None, HASH, "s-hc-check")?;
        let ids = test_ids_in(&s.client.inspect(HASH).unwrap_or_default());
        assert!(
            !ids.iter().any(|i| i == "s-hc-second"),
            "single-file mode has no second row"
        );
        click(&mut s.client, HASH, "s-hc-compare")?;
        wait_id(s, HASH, "s-hc-second")
    });
}

/// Covers: [F-T-08][F-UP-10][S-TOOL-21] Generate is locked until a folder is set; the text format lists the folder,
/// depth 1 drops the nested file
#[test]
fn the_indexer_window_lists_the_folder_and_honours_the_depth() {
    run(|s| {
        // Scenario: the TS o1/c01
        let tree = folder("indexer").join("index-me");
        std::fs::create_dir_all(tree.join("inner")).unwrap();
        std::fs::write(tree.join("alpha.txt"), "a").unwrap();
        std::fs::write(tree.join("inner").join("beta.txt"), "b").unwrap();
        open(s, "tools.indexer.open", None, INDEXER, "s-ix-generate")?;
        wait_disabled(s, INDEXER, "s-ix-generate", true)?;
        wait_disabled(s, INDEXER, "s-ix-save", true)?;
        click(&mut s.client, INDEXER, "s-ix-format-txt")?;
        fill(&mut s.client, INDEXER, "s-ix-folder", &tree.to_string_lossy())?;
        click(&mut s.client, INDEXER, "s-ix-generate")?;
        wait_where(s, INDEXER, "s-ix-source", |t| {
            t.contains("beta.txt") && t.contains("alpha.txt")
        })?;
        wait_disabled(s, INDEXER, "s-ix-save", false)?;
        wait_disabled(s, INDEXER, "s-ix-upload", false)?;
        // Depth 1 leaves out the nested file
        fill(&mut s.client, INDEXER, "s-ix-depth", "1")?;
        s.client
            .call("ui.key", json!({ "key": "Enter", "viewport": INDEXER }))?;
        click(&mut s.client, INDEXER, "s-ix-generate")?;
        wait_where(s, INDEXER, "s-ix-source", |t| {
            t.contains("alpha.txt") && !t.contains("beta.txt")
        })
    });
}

/// Covers: [F-T-08][S-TOOL-21] Save as writes the generated text to the chosen file
#[test]
fn the_indexer_window_saves_the_listing() {
    run(|s| {
        // Scenario: the TS c02
        let dir = folder("indexer-save");
        // A folder holding one known file is what the indexer lists
        let tree = dir.join("index-save");
        std::fs::create_dir_all(&tree).unwrap();
        std::fs::write(tree.join("gamma.txt"), "g").unwrap();
        // Generate the plain-text listing and wait until it shows the file
        open(s, "tools.indexer.open", None, INDEXER, "s-ix-generate")?;
        click(&mut s.client, INDEXER, "s-ix-format-txt")?;
        fill(&mut s.client, INDEXER, "s-ix-folder", &tree.to_string_lossy())?;
        click(&mut s.client, INDEXER, "s-ix-generate")?;
        wait_where(s, INDEXER, "s-ix-source", |t| t.contains("gamma.txt"))?;
        // Save as: the file dialog is answered with the target, then the file must hold the listing
        let target = dir.join("index-out.txt");
        answer(s, "save", &target)?;
        click(&mut s.client, INDEXER, "s-ix-save")?;
        wait_file(&target, |b| String::from_utf8_lossy(b).contains("gamma.txt"))?;
        wait_text(s, INDEXER, "s-ix-notice", "Saved.")
    });
}

/// The options of an app whose personal folder starts with `seed` as `ApplicationConfig.json` (a fresh one when `None`).
fn restart_options(seed: Option<String>) -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        mock_providers: true,
        seed: seed
            .map(|text| vec![("ApplicationConfig.json".to_owned(), text)])
            .unwrap_or_default(),
        ..SessionOptions::default()
    }
}

/// Whether the control `id` of `viewport` is drawn as chosen (a radio button reports `selected` or `toggled`).
fn is_chosen(s: &mut Session, viewport: &str, id: &str) -> bool {
    let tree = s.client.inspect(viewport).unwrap_or_default();
    let nodes = tree["nodes"].as_array().cloned().unwrap_or_default();
    // The first node with this id carries the state
    nodes
        .iter()
        .find(|n| n["id"].as_str() == Some(id))
        .is_some_and(|n| n["selected"] == true || n["toggled"] == "True")
}

/// Covers: [F-T-08][S-TOOL-21][S-SET-01] the format and depth chosen in the indexer window are saved with the settings and shown again after a restart
#[test]
fn the_indexers_format_and_depth_survive_a_restart() {
    // Scenario: first run, HTML is chosen by default, then the user picks text and depth 2
    let mut first = Session::start(&restart_options(None)).unwrap();
    let saved = (|| -> Result<String, String> {
        open(&mut first, "tools.indexer.open", None, INDEXER, "s-ix-generate")?;
        // A fresh install offers the original's default
        assert!(is_chosen(&mut first, INDEXER, "s-ix-format-html"));
        click(&mut first.client, INDEXER, "s-ix-format-txt")?;
        fill(&mut first.client, INDEXER, "s-ix-depth", "2")?;
        first
            .client
            .call("ui.key", json!({ "key": "Enter", "viewport": INDEXER }))?;
        // The choices reach the settings file (the settings feature debounces the save)
        let file = first.personal_folder.join("ApplicationConfig.json");
        wait_for(Duration::from_secs(20), "the saved indexer options", || {
            let text = std::fs::read_to_string(&file).ok()?;
            let doc: serde_json::Value = serde_json::from_str(&text).ok()?;
            let options = &doc["DefaultTaskSettings"]["ToolsSettings"]["IndexerSettings"];
            (options["Output"] == "Txt" && options["MaxDepthLevel"] == 2).then_some(text)
        })
    })();
    first.close();
    let saved = saved.unwrap();
    // Scenario: second run over the saved file shows them again
    let mut second = Session::start(&restart_options(Some(saved))).unwrap();
    let outcome = (|| -> Result<(), String> {
        open(&mut second, "tools.indexer.open", None, INDEXER, "s-ix-generate")?;
        wait_for(Duration::from_secs(10), "the saved format", || {
            is_chosen(&mut second, INDEXER, "s-ix-format-txt").then_some(())
        })?;
        wait_text(&mut second, INDEXER, "s-ix-depth", "2")
    })();
    second.close();
    outcome.unwrap();
}
