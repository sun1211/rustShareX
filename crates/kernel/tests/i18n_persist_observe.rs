//! R1-08 acceptance: i18n, persist, observe (architect §13, §15, convention §13, §16).

// Helpers (not #[test] fns) unwrap and panic on purpose.
#![allow(clippy::unwrap_used, clippy::panic)]

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sx_contracts::message::MessageArg;
use sx_contracts::origin::Origin;
use sx_kernel::dispatcher::Dispatcher;
use sx_kernel::effects::EffectEnv;
use sx_kernel::i18n::{I18n, I18nError, KERNEL_EN, fallback_text, humanize};
use sx_kernel::message::{MessageExt, message};
use sx_kernel::observe::{LogBuffer, LogEntry, LogSink, MemorySink, Perf, RedactingLayer, format_line};
use sx_kernel::persist::FsWriter;
use sx_kernel::persist::{
    AtomicWriter, MemWriter, Migration, PersistError, debounce, read_versioned, write_effect,
};
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::FakeClock;
use sx_kernel::{
    Command, CommandError, CommandMeta, CommandRequest, Ctx, Feature, FeatureKind, InstallError, Installer,
    KernelBuilder, Request,
};
use tracing_subscriber::layer::SubscriberExt;

// ---------- i18n ----------

fn en() -> I18n {
    let mut i = I18n::new();
    i.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i
}

#[test]
fn i18n_formats_arguments_and_keeps_numbers_numeric() {
    let i = en();
    let m = message("error.upload")
        .with("destination", "Imgur")
        .with("status", 503u32);
    assert_eq!(i.message(&m), "Upload to Imgur failed (status 503).");
    // Every English kernel string is non-empty (the `$TS` "no empty strings" case).
    for key in ["error.cancelled", "error.quota", "error.unknown", "error.offline"] {
        assert!(!i.tr(key).is_empty(), "{key}");
        assert_ne!(i.tr(key), key, "{key} must be translated");
    }
}

#[test]
fn i18n_falls_back_to_english_then_the_key() {
    let mut i = en();
    i.add_resource(
        "de",
        "kernel",
        "error-cancelled = Der Vorgang wurde abgebrochen.\n",
    )
    .unwrap();
    assert!(i.set_language("de"));
    assert_eq!(i.tr("error.cancelled"), "Der Vorgang wurde abgebrochen.");
    // Missing in German: English shows.
    assert_eq!(
        i.tr("error.quota"),
        "The storage quota of the destination is used up."
    );
    // Missing everywhere: the key itself, and the report lists it once.
    assert_eq!(i.tr("totally.unknown"), "totally.unknown");
    assert_eq!(i.take_missing(), ["totally.unknown"]);
    assert!(i.take_missing().is_empty());
}

#[test]
fn i18n_language_switch_is_live_and_unknown_language_reports_false() {
    let mut i = en();
    i.add_resource("de", "kernel", "error-offline = Du bist offline.\n")
        .unwrap();
    assert_eq!(i.tr("error.offline"), "You are offline.");
    i.set_language("de");
    assert_eq!(i.tr("error.offline"), "Du bist offline.");
    assert_eq!(i.language(), "de");
    // No catalog for French: reported, and English still shows.
    assert!(!i.set_language("fr"));
    assert_eq!(i.tr("error.offline"), "You are offline.");
}

#[test]
fn i18n_humanizes_code_names_and_honours_defaults() {
    // The `$TS` humanized cases.
    assert_eq!(
        humanize("ClipboardUploadWithContentViewer"),
        "Clipboard upload with content viewer"
    );
    assert_eq!(humanize("OCR"), "Ocr");
    assert_eq!(humanize("snake_case_name"), "Snake case name");
    assert_eq!(fallback_text("job.captureRegion", None), "Capture region");
    assert_eq!(fallback_text("editor.fx.item.blurEdge", None), "Blur edge");
    // Other families echo the key; a caller default wins over both.
    assert_eq!(fallback_text("dialog.title", None), "dialog.title");
    assert_eq!(fallback_text("job.captureRegion", Some("Grab")), "Grab");
    assert_eq!(en().tr_or("nope.key", "Fallback text"), "Fallback text");
}

#[test]
fn i18n_rejects_bad_catalogs_and_duplicate_ids() {
    let mut i = en();
    assert!(matches!(
        i.add_resource("en", "x", "bad = { $a\n"),
        Err(I18nError::Parse { .. })
    ));
    assert!(matches!(
        i.add_resource("not a lang!", "x", "a = b\n"),
        Err(I18nError::Language(_))
    ));
    // A second feature may not redefine an id.
    match i.add_resource("en", "other", "error-quota = Mine\n") {
        Err(I18nError::Duplicate { id, .. }) => assert_eq!(id, "error-quota"),
        other => panic!("expected a duplicate, got {other:?}"),
    }
    // The first definition stays.
    assert_eq!(
        i.tr("error.quota"),
        "The storage quota of the destination is used up."
    );
}

#[test]
fn i18n_arg_types_match_message_args() {
    let mut i = I18n::new();
    i.add_resource("en", "t", "n = { $count } of { $name }\n")
        .unwrap();
    let text = i.tr_args(
        "n",
        &[
            ("count", MessageArg::Int(3)),
            ("name", MessageArg::Text("x".into())),
        ],
        None,
    );
    assert_eq!(text, "3 of x");
}

// ---------- persist ----------

fn m0(mut v: Value) -> Result<Value, String> {
    // v0 → v1: rename `name` to `title`.
    let o = v.as_object_mut().ok_or("not an object")?;
    // Only files that still use the old field are renamed.
    if let Some(n) = o.remove("name") {
        o.insert("title".into(), n);
    }
    Ok(v)
}

fn m1(mut v: Value) -> Result<Value, String> {
    // v1 → v2: add a default `size`.
    v.as_object_mut()
        .ok_or("not an object")?
        .insert("size".into(), json!(10));
    Ok(v)
}

fn m1_fail(_: Value) -> Result<Value, String> {
    Err("boom".into())
}

const CHAIN: &[Migration] = &[m0, m1];

#[test]
fn persist_migrates_a_chain_and_keeps_unknown_fields() {
    let raw = br#"{"name":"a","extra":{"k":1}}"#;
    let loaded = read_versioned(raw, 2, CHAIN).unwrap();
    assert_eq!(loaded.from, 0);
    assert!(loaded.migrated);
    assert_eq!(
        loaded.value,
        json!({"title":"a","extra":{"k":1},"size":10,"version":2})
    );
    // A current file passes untouched and needs no write-back.
    let again = read_versioned(loaded.value.to_string().as_bytes(), 2, CHAIN).unwrap();
    assert!(!again.migrated);
    assert_eq!(again.value, loaded.value);
}

#[test]
fn persist_runs_only_the_missing_steps() {
    let loaded = read_versioned(br#"{"version":1,"title":"t"}"#, 2, CHAIN).unwrap();
    assert_eq!(loaded.from, 1);
    assert_eq!(loaded.value["size"], 10);
}

#[test]
fn persist_refuses_newer_broken_and_unmigratable_files() {
    assert_eq!(
        read_versioned(br#"{"version":9}"#, 2, CHAIN),
        Err(PersistError::TooNew { found: 9, current: 2 })
    );
    assert!(matches!(
        read_versioned(b"{nope", 2, CHAIN),
        Err(PersistError::Json(_))
    ));
    assert_eq!(read_versioned(b"[1]", 2, CHAIN), Err(PersistError::NotObject));
    assert_eq!(
        read_versioned(br#"{"version":"x"}"#, 2, CHAIN),
        Err(PersistError::BadVersion)
    );
    assert_eq!(
        read_versioned(br#"{"version":-1}"#, 2, CHAIN),
        Err(PersistError::BadVersion)
    );
    // Version 3 wanted but only two steps exist.
    assert_eq!(
        read_versioned(br#"{"version":2}"#, 3, CHAIN),
        Err(PersistError::MissingMigration(2))
    );
    let failing: &[Migration] = &[m0, m1_fail];
    assert!(matches!(
        read_versioned(br#"{"version":1}"#, 2, failing),
        Err(PersistError::Migration { from: 1, .. })
    ));
}

#[test]
fn persist_atomic_write_keeps_a_backup_and_failure_leaves_the_old_file() {
    let w = MemWriter::new();
    let p = Path::new("/cfg/settings.json");
    w.write_atomic(p, b"one", true).unwrap();
    w.write_atomic(p, b"two", true).unwrap();
    assert_eq!(w.read(p).unwrap(), b"two");
    assert_eq!(w.read(Path::new("/cfg/settings.json.bak")).unwrap(), b"one");
    // A failing write reports an error and changes nothing.
    w.set_failing(true);
    assert!(w.write_atomic(p, b"three", true).is_err());
    assert_eq!(w.read(p).unwrap(), b"two");
}

fn follow(id: &'static str) -> CommandRequest {
    CommandRequest {
        id: id.into(),
        params: json!({}),
    }
}

#[test]
fn persist_write_effect_posts_done_or_failed() {
    let w = MemWriter::new();
    let effect = write_effect(
        Arc::new(w.clone()),
        "/a.json".into(),
        b"{}".to_vec(),
        false,
        Some(follow("saved")),
        Some(follow("save.failed")),
    );
    assert_eq!(effect.name, "PersistWrite");
    let done = (effect.run)(&EffectEnv {});
    assert_eq!(done.unwrap().id, "saved");
    assert_eq!(w.read(Path::new("/a.json")).unwrap(), b"{}");
    // The same effect on a failing disk posts the failure command.
    w.set_failing(true);
    let bad = write_effect(
        Arc::new(w.clone()),
        "/a.json".into(),
        b"x".to_vec(),
        false,
        Some(follow("saved")),
        Some(follow("save.failed")),
    );
    assert_eq!((bad.run)(&EffectEnv {}).unwrap().id, "save.failed");
    assert_eq!(w.read(Path::new("/a.json")).unwrap(), b"{}");
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Saves {
    n: i64,
}

#[derive(Deserialize, Serialize)]
struct Nothing {}

struct Touch;
impl Command for Touch {
    const ID: &'static str = "doc.touch";
    type Params = Nothing;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.doc.touch")
    }
    fn run(ctx: &mut Ctx, _p: Nothing) -> Result<(), CommandError> {
        // Every touch asks for a save 100 ms later under one key.
        debounce(ctx, "doc", Duration::from_millis(100), follow("doc.save"));
        Ok(())
    }
}

struct Save;
impl Command for Save {
    const ID: &'static str = "doc.save";
    type Params = Nothing;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.doc.save")
    }
    fn run(ctx: &mut Ctx, _p: Nothing) -> Result<(), CommandError> {
        ctx.write::<Saves, _>(|s| s.n += 1)
    }
}

struct Feat;
impl Feature for Feat {
    fn id(&self) -> &'static str {
        "p"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The save counter slice and the two commands.
        ins.slice(false, Saves { n: 0 })?;
        ins.command::<Touch>()?;
        ins.command::<Save>()
    }
}

#[test]
fn persist_debounce_saves_once_after_the_last_change() {
    let kernel = KernelBuilder::new().add(Feat).build().unwrap();
    let mut d = Dispatcher::new(kernel.registry, kernel.store);
    let clock = FakeClock::new();
    let rt = Runtime::new(
        RuntimeConfig {
            cpu_threads: 1,
            io_threads: 1,
        },
        Arc::new(clock.clone()),
        None,
    )
    .unwrap();
    d.attach_runtime(rt);
    // Three touches 60 ms apart: each restarts the 100 ms wait.
    for _ in 0..3 {
        d.dispatch(Request::new("doc.touch", Origin::Ui).params(json!({})))
            .unwrap();
        clock.advance(Duration::from_millis(60));
        assert!(d.pump(8).is_empty(), "no save while changes keep coming");
    }
    // 100 ms after the last touch the single save runs.
    clock.advance(Duration::from_millis(40));
    let done = d.pump(8);
    assert_eq!(done.len(), 1);
    assert_eq!(d.view().get::<Saves>().unwrap().n, 1);
    clock.advance(Duration::from_secs(5));
    assert!(d.pump(8).is_empty());
}

// ---------- observe ----------

fn layer(sink: Arc<dyn LogSink>) -> RedactingLayer {
    RedactingLayer::new(vec![sink], Arc::new(|| 0))
}

#[test]
fn observe_redacts_messages_and_drops_unlisted_fields() {
    let sink = Arc::new(MemorySink::new());
    let subscriber = tracing_subscriber::registry().with(layer(sink.clone()));
    tracing::subscriber::with_default(subscriber, || {
        tracing::warn!(
            path = "/Users/me/secret.png",
            url = "https://x.test/?token=abc",
            title = "Private doc",
            clipboard_text = "hunter2",
            count = 2,
            feature = "upload",
            "Upload failed for C:\\Users\\me\\a.png"
        );
    });
    let entries = sink.entries();
    assert_eq!(entries.len(), 1);
    let e = &entries[0];
    let text = format_line(e);
    // Only allow-listed fields survive; no user content in message or fields.
    assert!(text.ends_with("count=2 feature=upload"), "{text}");
    // None of the private values may appear anywhere in the line.
    for leak in ["secret.png", "token=abc", "Private doc", "hunter2", "me\\"] {
        assert!(!text.contains(leak), "leaked {leak}: {text}");
    }
}

#[test]
fn observe_redacts_secrets_inside_allowed_fields() {
    let sink = Arc::new(MemorySink::new());
    let subscriber = tracing_subscriber::registry().with(layer(sink.clone()));
    tracing::subscriber::with_default(subscriber, || {
        tracing::error!(
            error_kind = "Bearer abcdefghijklmnop12345",
            step = "x".repeat(500),
            "failed"
        );
    });
    let e = &sink.entries()[0];
    let line = format_line(e);
    assert!(!line.contains("abcdefghijklmnop12345"), "{line}");
    // Long values are cut.
    assert!(line.len() < 400, "{}", line.len());
}

#[test]
fn observe_format_line_matches_the_debug_window_layout() {
    let warn = LogEntry {
        level: tracing::Level::WARN,
        message: "Upload failed".into(),
        fields: vec![("count", "2".into()), ("feature", "upload".into())],
        time_ms: 1_704_164_645_000,
    };
    assert_eq!(
        format_line(&warn),
        "2024-01-02T03:04:05.000Z WARN  Upload failed count=2 feature=upload"
    );
    let info = LogEntry {
        level: tracing::Level::INFO,
        message: "Ready".into(),
        fields: vec![],
        time_ms: 0,
    };
    assert_eq!(format_line(&info), "1970-01-01T00:00:00.000Z INFO  Ready");
}

#[test]
fn observe_buffer_keeps_the_last_lines_and_notifies_until_unsubscribed() {
    let buf = Arc::new(LogBuffer::new(3));
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let sink = seen.clone();
    let sub = buf.subscribe(move |l| sink.lock().unwrap().push(l.to_owned()));
    let subscriber = tracing_subscriber::registry().with(layer(buf.clone()));
    tracing::subscriber::with_default(subscriber, || {
        // Five entries into a buffer of three.
        for i in 0..5 {
            tracing::info!(count = i, "line");
        }
    });
    // Ring: only the newest three remain.
    let lines = buf.lines();
    assert_eq!(lines.len(), 3);
    assert!(
        lines[0].ends_with("count=2") && lines[2].ends_with("count=4"),
        "{lines:?}"
    );
    assert_eq!(seen.lock().unwrap().len(), 5);
    // After unsubscribe the listener hears nothing more.
    buf.unsubscribe(sub);
    let subscriber = tracing_subscriber::registry().with(layer(buf.clone()));
    tracing::subscriber::with_default(subscriber, || tracing::info!("more"));
    assert_eq!(seen.lock().unwrap().len(), 5);
}

#[derive(Clone, Default)]
struct Out(Arc<Mutex<Vec<u8>>>);
impl std::io::Write for Out {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn observe_perf_is_silent_when_disabled_and_timestamps_when_enabled() {
    // Disabled first: nothing may be measured or written.
    let off = Out::default();
    let p = Perf::new(false, Box::new(off.clone()), None);
    p.mark("a");
    p.since("b", "a");
    assert_eq!(p.time("c", || 7), 7);
    assert!(off.0.lock().unwrap().is_empty());
    assert!(!p.enabled());

    let on = Out::default();
    let p = Perf::new(true, Box::new(on.clone()), None);
    p.mark("start");
    p.since("ready", "start");
    // `time` returns the step's value and logs one line.
    assert_eq!(p.time("work", || 5), 5);
    let text = String::from_utf8(on.0.lock().unwrap().clone()).unwrap();
    assert!(text.lines().all(|l| l.starts_with("[perf] +")), "{text}");
    assert!(
        text.contains(" start") && text.contains(" ready") && text.contains(" work"),
        "{text}"
    );
}

#[test]
fn observe_perf_logs_on_panic_and_survives_an_unwritable_file() {
    let on = Out::default();
    let p = Perf::new(
        true,
        Box::new(on.clone()),
        Some("/definitely/not/a/dir/perf.log".into()),
    );
    // The panic propagates, but the timing line is still written and the bad file never panics.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        p.time("boom", || -> () { panic!("x") })
    }));
    assert!(result.is_err());
    assert!(
        String::from_utf8(on.0.lock().unwrap().clone())
            .unwrap()
            .contains(" boom")
    );
}

#[test]
fn persist_fs_writer_saves_through_the_platform_file_system() {
    use sx_platform::fake::MemoryFileSystem;
    use sx_platform::fs::FileSystem;
    let fs = MemoryFileSystem::new();
    let w = FsWriter(Arc::new(fs.clone()));
    let p = Path::new("/cfg/deep/settings.json");
    // Missing folders are created, the backup keeps the previous save.
    w.write_atomic(p, b"one", true).unwrap();
    w.write_atomic(p, b"two", true).unwrap();
    assert_eq!(fs.read(p).unwrap(), b"two");
    assert_eq!(fs.read(Path::new("/cfg/deep/settings.json.bak")).unwrap(), b"one");
    // A failing disk surfaces as an error string and keeps the old file.
    fs.set_failing(true);
    assert!(
        w.write_atomic(p, b"three", true)
            .unwrap_err()
            .contains("disk full")
    );
    assert_eq!(fs.read(p).unwrap(), b"two");
}
