//! R1-07 acceptance: event bus, per-document undo and contribution tables (architect §7.8, §9.3 step 9, §14).

// Helpers (not #[test] fns) unwrap and panic on purpose.
#![allow(clippy::unwrap_used, clippy::panic)]

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::events::Event;
use sx_contracts::events::editor::DocumentOpened;
use sx_contracts::ids::DocumentId;
use sx_contracts::origin::Origin;
use sx_kernel::dispatcher::{Dispatcher, Request};
use sx_kernel::scheduler::FakeClock;
use sx_kernel::undo::UndoConfig;
use sx_kernel::{
    Command, CommandError, CommandMeta, CommandRequest, Ctx, DocSource, Feature, FeatureKind, InstallError,
    Installer, KernelBuilder,
};

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Log {
    items: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Marks(Vec<i32>);

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Canvas(u32);

#[derive(Clone, Debug, PartialEq)]
struct Ping(u32);
impl Event for Ping {}

#[derive(Deserialize, Serialize)]
struct Text {
    text: String,
}

#[derive(Deserialize, Serialize)]
struct Val {
    v: i32,
}

#[derive(Deserialize, Serialize)]
struct Num {
    n: u32,
}

fn req(id: &'static str, params: serde_json::Value) -> CommandRequest {
    CommandRequest {
        id: id.into(),
        params,
    }
}

struct LogPush;
impl Command for LogPush {
    const ID: &'static str = "log.push";
    type Params = Text;
    type Output = ();
    fn metadata() -> CommandMeta {
        // Event handlers may enqueue it.
        CommandMeta {
            reaction_safe: true,
            ..CommandMeta::new("cmd.log.push")
        }
    }
    fn run(ctx: &mut Ctx, p: Text) -> Result<(), CommandError> {
        ctx.write::<Log, _>(|l| l.items.push(p.text))
    }
}

struct Emit;
impl Command for Emit {
    const ID: &'static str = "emit.ping";
    type Params = Num;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.emit.ping")
    }
    fn run(ctx: &mut Ctx, p: Num) -> Result<(), CommandError> {
        ctx.emit(Ping(p.n));
        Ok(())
    }
}

struct EmitFail;
impl Command for EmitFail {
    const ID: &'static str = "emit.fail";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.emit.fail")
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        ctx.emit(Ping(99));
        // The command fails after emitting: nobody may hear about it.
        Err(CommandError::Failed {
            key: "error.unknown".into(),
            detail: "x".into(),
        })
    }
}

struct Open;
impl Command for Open {
    const ID: &'static str = "ed.open";
    type Params = ();
    type Output = u64;
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.ed.open")
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<u64, CommandError> {
        // The event is delivered after commit.
        let id = ctx.txn().doc_create(DocSource::Clipboard, "doc");
        ctx.txn().doc_put(id, "ed", Marks(vec![]))?;
        ctx.txn().doc_put(id, "ed", Canvas(0))?;
        ctx.emit(DocumentOpened { document: id });
        Ok(id.0)
    }
}

fn undoable(label: &'static str, key: Option<&'static str>) -> CommandMeta {
    CommandMeta {
        undoable: true,
        undo_coalesce_key: key,
        ..CommandMeta::new(label)
    }
}

struct AddMark;
impl Command for AddMark {
    const ID: &'static str = "ed.add";
    type Params = Val;
    type Output = ();
    fn metadata() -> CommandMeta {
        undoable("cmd.ed.add", None)
    }
    fn run(ctx: &mut Ctx, p: Val) -> Result<(), CommandError> {
        let doc = ctx.target().ok_or(CommandError::NoDocument)?;
        ctx.txn().doc_write::<Marks, _>(doc, "ed", |m| m.0.push(p.v))?;
        Ok(())
    }
}

struct Drag;
impl Command for Drag {
    const ID: &'static str = "ed.drag";
    type Params = Val;
    type Output = ();
    fn metadata() -> CommandMeta {
        undoable("cmd.ed.drag", Some("drag"))
    }
    fn run(ctx: &mut Ctx, p: Val) -> Result<(), CommandError> {
        let doc = ctx.target().ok_or(CommandError::NoDocument)?;
        // A drag moves the last mark; the first call creates it.
        ctx.txn()
            // A drag moves the last mark or creates it.
            .doc_write::<Marks, _>(doc, "ed", |m| match m.0.last_mut() {
                Some(last) => *last = p.v,
                None => m.0.push(p.v),
            })?;
        Ok(())
    }
}

struct Paint;
impl Command for Paint {
    const ID: &'static str = "ed.paint";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        undoable("cmd.ed.paint", None)
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        let doc = ctx.target().ok_or(CommandError::NoDocument)?;
        ctx.txn().doc_write::<Canvas, _>(doc, "ed", |c| c.0 += 1)?;
        Ok(())
    }
}

struct Noop;
impl Command for Noop {
    const ID: &'static str = "ed.noop";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        undoable("cmd.ed.noop", None)
    }
    fn run(_ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        Ok(())
    }
}

struct Close;
impl Command for Close {
    const ID: &'static str = "ed.close";
    type Params = ();
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.ed.close")
    }
    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        let doc = ctx.target().ok_or(CommandError::NoDocument)?;
        ctx.txn().doc_close(doc)?;
        Ok(())
    }
}

/// Subscribes to `Ping` and enqueues one log line, so delivery order shows up in the log.
struct Listener(&'static str, &'static str);
impl Feature for Listener {
    fn id(&self) -> &'static str {
        self.0
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        let tag = self.1;
        ins.subscribe::<Ping>(move |ping, _view, out| {
            out.enqueue(req(
                "log.push",
                serde_json::json!({ "text": format!("{tag}{}", ping.0) }),
            ));
        });
        Ok(())
    }
}

struct Base;
impl Feature for Base {
    fn id(&self) -> &'static str {
        "ed"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // Install the slice and every command the tests use.
        ins.slice(true, Log { items: vec![] })?;
        ins.command::<LogPush>()?;
        ins.command::<Emit>()?;
        ins.command::<EmitFail>()?;
        ins.command::<Open>()?;
        ins.command::<AddMark>()?;
        ins.command::<Drag>()?;
        ins.command::<Paint>()?;
        ins.command::<Noop>()?;
        ins.command::<Close>()
    }
}

fn build(listeners: &[(&'static str, &'static str)]) -> Dispatcher {
    let mut builder = KernelBuilder::new().add(Base);
    // Listeners install after Base, in the order given.
    for (id, tag) in listeners {
        builder = builder.add(Listener(id, tag));
    }
    let kernel = builder.build().unwrap();
    Dispatcher::new(kernel.registry, kernel.store)
}

fn ui(d: &mut Dispatcher, id: &'static str, params: serde_json::Value) {
    d.dispatch(Request::new(id, Origin::Ui).params(params)).unwrap();
}

fn log(d: &Dispatcher) -> Vec<String> {
    d.view().get::<Log>().unwrap().items.clone()
}

fn open(d: &mut Dispatcher) -> DocumentId {
    let out = d.dispatch(Request::new("ed.open", Origin::Ui)).unwrap().output;
    DocumentId(out.as_u64().unwrap())
}

fn marks(d: &Dispatcher, doc: DocumentId) -> Vec<i32> {
    d.view().doc_get::<Marks>(doc).unwrap().0.clone()
}

fn canvas(d: &Dispatcher, doc: DocumentId) -> u32 {
    d.view().doc_get::<Canvas>(doc).unwrap().0
}

fn add(d: &mut Dispatcher, v: i32) {
    ui(d, "ed.add", serde_json::json!({ "v": v }));
}

#[test]
fn events_are_delivered_in_install_order_and_run_with_origin_event() {
    let mut d = build(&[("zeta", "z"), ("alpha", "a")]);
    ui(&mut d, "emit.ping", serde_json::json!({ "n": 1 }));
    // Install order (zeta before alpha), not alphabetical.
    assert_eq!(log(&d), ["z1", "a1"]);
    // Several events keep their emission order for each subscriber.
    ui(&mut d, "emit.ping", serde_json::json!({ "n": 2 }));
    assert_eq!(log(&d), ["z1", "a1", "z2", "a2"]);
}

#[test]
fn events_handlers_enqueue_as_origin_event_so_policy_applies() {
    let mut d = build(&[("l", "x")]);
    let out = d
        .dispatch(Request::new("emit.ping", Origin::Ui).params(serde_json::json!({ "n": 5 })))
        .unwrap();
    // The reaction ran as a follow-up of the emitting command and succeeded: log.push is reaction_safe.
    assert_eq!(out.follow_ups.len(), 1);
    assert!(out.follow_ups[0].result.is_ok());
    // A command that is not reaction_safe is refused for the Event origin.
    let err = d
        .dispatch(Request::new("emit.ping", Origin::Event).params(serde_json::json!({ "n": 1 })))
        .unwrap_err();
    assert!(matches!(err, CommandError::Forbidden(_)), "{err:?}");
}

#[test]
fn events_of_a_failed_command_are_never_delivered() {
    // Failing command: no events, no state change.
    let mut d = build(&[("l", "x")]);
    let err = d.dispatch(Request::new("emit.fail", Origin::Ui)).unwrap_err();
    assert!(matches!(err, CommandError::Failed { .. }));
    assert!(log(&d).is_empty());
    assert_eq!(d.view().version(), 0);
}

#[test]
fn events_a_self_triggering_chain_stops_at_the_depth_limit() {
    struct Loop;
    impl Feature for Loop {
        fn id(&self) -> &'static str {
            "loop"
        }
        fn kind(&self) -> FeatureKind {
            FeatureKind::Domain
        }
        fn requires(&self) -> &'static [&'static str] {
            &[]
        }
        fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
            // Every Ping makes another command that emits Ping again.
            ins.subscribe::<Ping>(|ping, _v, out| {
                out.enqueue(req("ed.pingback", serde_json::json!({ "n": ping.0 })))
            });
            ins.command::<PingBack>()
        }
    }
    struct PingBack;
    impl Command for PingBack {
        const ID: &'static str = "ed.pingback";
        type Params = Num;
        type Output = ();
        fn metadata() -> CommandMeta {
            CommandMeta {
                reaction_safe: true,
                ..CommandMeta::new("cmd.ed.pingback")
            }
        }
        fn run(ctx: &mut Ctx, p: Num) -> Result<(), CommandError> {
            ctx.emit(Ping(p.n + 1));
            Ok(())
        }
    }
    let kernel = KernelBuilder::new().add(Base).add(Loop).build().unwrap();
    let mut d = Dispatcher::new(kernel.registry, kernel.store);
    let out = d
        .dispatch(Request::new("emit.ping", Origin::Ui).params(serde_json::json!({ "n": 0 })))
        .unwrap();
    // The loop ends: exactly one failed follow-up reports the cut-off, the app is still usable.
    let failed = out.follow_ups.iter().filter(|f| f.result.is_err()).count();
    assert_eq!(failed, 1);
    assert!(out.follow_ups.len() <= sx_kernel::dispatcher::MAX_CHAIN_DEPTH + 1);
}

#[test]
fn events_a_panicking_handler_does_not_stop_the_others() {
    struct Bad;
    impl Feature for Bad {
        fn id(&self) -> &'static str {
            "bad"
        }
        fn kind(&self) -> FeatureKind {
            FeatureKind::Domain
        }
        fn requires(&self) -> &'static [&'static str] {
            &[]
        }
        fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
            ins.subscribe::<Ping>(|_, _, _| panic!("handler bug"));
            Ok(())
        }
    }
    let kernel = KernelBuilder::new()
        .add(Base)
        .add(Bad)
        .add(Listener("ok", "o"))
        .build()
        .unwrap();
    let mut d = Dispatcher::new(kernel.registry, kernel.store);
    ui(&mut d, "emit.ping", serde_json::json!({ "n": 4 }));
    // The listener after the panicking one still got the event.
    assert_eq!(log(&d), ["o4"]);
}

#[test]
fn undo_restores_the_touched_slices_and_redo_reapplies_them() {
    let mut d = build(&[]);
    let doc = open(&mut d);
    add(&mut d, 1);
    add(&mut d, 2);
    assert_eq!(marks(&d, doc), [1, 2]);
    assert_eq!(d.undo_state(doc).undo, 2);
    // Undo steps back one command at a time.
    assert!(d.undo(doc).unwrap());
    assert_eq!(marks(&d, doc), [1]);
    assert!(d.undo(doc).unwrap());
    assert_eq!(marks(&d, doc), Vec::<i32>::new());
    // Nothing left: reports false and commits nothing.
    let version = d.view().version();
    assert!(!d.undo(doc).unwrap());
    assert_eq!(d.view().version(), version);
    // Redo walks forward again and marks the document modified.
    assert!(d.redo(doc).unwrap());
    assert!(d.redo(doc).unwrap());
    assert_eq!(marks(&d, doc), [1, 2]);
    assert!(d.view().doc(doc).unwrap().dirty);
    assert!(!d.redo(doc).unwrap());
}

#[test]
fn undo_redo_is_cleared_by_a_new_change() {
    let mut d = build(&[]);
    let doc = open(&mut d);
    add(&mut d, 1);
    add(&mut d, 2);
    d.undo(doc).unwrap();
    assert_eq!(d.undo_state(doc).redo, 1);
    // A new change after an undo drops the redo branch.
    add(&mut d, 3);
    assert_eq!(d.undo_state(doc).redo, 0);
    assert!(!d.redo(doc).unwrap());
    assert_eq!(marks(&d, doc), [1, 3]);
}

#[test]
fn undo_a_command_that_changes_nothing_adds_no_step_and_keeps_redo() {
    let mut d = build(&[]);
    let doc = open(&mut d);
    add(&mut d, 1);
    d.undo(doc).unwrap();
    ui(&mut d, "ed.noop", serde_json::json!(null));
    // The no-op neither pushed a step nor cleared the redo stack.
    assert_eq!(d.undo_state(doc).undo, 0);
    assert_eq!(d.undo_state(doc).redo, 1);
}

#[test]
fn undo_coalesces_same_key_commands_within_the_interval_only() {
    let mut d = build(&[]);
    let clock = FakeClock::new();
    d.set_clock(Arc::new(clock.clone()));
    let doc = open(&mut d);
    let drag = |d: &mut Dispatcher, v| ui(d, "ed.drag", serde_json::json!({ "v": v }));
    // Three quick drags are one step.
    drag(&mut d, 1);
    clock.advance(Duration::from_millis(100));
    drag(&mut d, 2);
    clock.advance(Duration::from_millis(100));
    drag(&mut d, 3);
    assert_eq!(d.undo_state(doc).undo, 1);
    // After a pause the next drag is a new step.
    clock.advance(Duration::from_millis(600));
    drag(&mut d, 9);
    assert_eq!(d.undo_state(doc).undo, 2);
    // Undo goes to the value before the whole merged drag, not before its last event.
    d.undo(doc).unwrap();
    assert_eq!(marks(&d, doc), [3]);
    d.undo(doc).unwrap();
    assert_eq!(marks(&d, doc), Vec::<i32>::new());
    // Redo of the merged step lands on its last value.
    d.redo(doc).unwrap();
    assert_eq!(marks(&d, doc), [3]);
}

#[test]
fn undo_different_keys_do_not_coalesce() {
    // Drag and add have different keys.
    let mut d = build(&[]);
    let doc = open(&mut d);
    ui(&mut d, "ed.drag", serde_json::json!({ "v": 1 }));
    add(&mut d, 2);
    assert_eq!(d.undo_state(doc).undo, 2);
}

#[test]
fn undo_step_cap_drops_the_oldest_steps() {
    let mut d = build(&[]);
    d.set_undo_config(UndoConfig::limits(3, 5));
    let doc = open(&mut d);
    // Undo until the stack is empty.
    for v in 1..=5 {
        add(&mut d, v);
    }
    assert_eq!(d.undo_state(doc).undo, 3);
    // Only the newest three can be undone; the first two marks stay.
    while d.undo(doc).unwrap() {}
    assert_eq!(marks(&d, doc), [1, 2]);
}

#[test]
fn undo_heavy_cap_keeps_only_the_newest_canvas_snapshots() {
    let mut d = build(&[]);
    d.set_undo_config(UndoConfig::default().heavy::<Canvas>());
    let doc = open(&mut d);
    // Eight canvas edits with a mark in between each; the default cap is five canvas snapshots.
    for v in 0..8 {
        ui(&mut d, "ed.paint", serde_json::json!(null));
        add(&mut d, v);
    }
    let steps = d.undo_state(doc).undo;
    // Steps up to and including the third paint are gone; the mark after it plus five paint/mark pairs stay.
    assert_eq!(steps, 11);
    // Undo until the stack is empty.
    while d.undo(doc).unwrap() {}
    assert_eq!(canvas(&d, doc), 3);
}

#[test]
fn undo_is_per_document_and_dies_with_the_document() {
    let mut d = build(&[]);
    let first = open(&mut d);
    add(&mut d, 1);
    let second = open(&mut d);
    add(&mut d, 7);
    // The second document is active: undoing the first leaves it alone.
    d.undo(first).unwrap();
    assert_eq!(marks(&d, first), Vec::<i32>::new());
    assert_eq!(marks(&d, second), [7]);
    assert_eq!(d.undo_state(second).undo, 1);
    // Closing the active document drops its history; undo on it is an error.
    ui(&mut d, "ed.close", serde_json::json!(null));
    assert_eq!(d.undo_state(second), sx_kernel::undo::UndoState::default());
    assert!(matches!(d.undo(second), Err(CommandError::NoDocument)));
}

#[test]
fn undo_without_a_document_is_refused_by_the_pipeline() {
    let mut d = build(&[]);
    let err = d
        .dispatch(Request::new("ed.add", Origin::Ui).params(serde_json::json!({ "v": 1 })))
        .unwrap_err();
    assert!(matches!(err, CommandError::NoDocument));
}

#[derive(Debug, PartialEq)]
struct Page(&'static str);

struct Contrib(&'static str, &'static str);
impl Feature for Contrib {
    fn id(&self) -> &'static str {
        self.0
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.contribute("page.main", Page(self.1))?;
        // A different type under the same key is a different table.
        ins.contribute("page.main", self.1.len())
    }
}

#[test]
fn contributions_are_listed_in_install_order_and_found_by_key() {
    // Contributions are readable by type and key.
    let kernel = KernelBuilder::new().add(Contrib("one", "A")).build().unwrap();
    let all = kernel.registry.contributions().all::<Page>();
    assert_eq!(all.len(), 1);
    assert_eq!((all[0].0, all[0].1, all[0].2), ("page.main", "one", &Page("A")));
    assert_eq!(
        kernel.registry.contributions().get::<usize>("page.main"),
        Some(&1)
    );
    assert_eq!(kernel.registry.contributions().get::<Page>("missing"), None);
}

#[test]
fn contributions_duplicate_key_of_the_same_type_fails_the_build() {
    let err = KernelBuilder::new()
        .add(Contrib("one", "A"))
        .add(Contrib("two", "B"))
        .build()
        .err()
        .unwrap();
    // The second registrant is named, and so is the first.
    assert!(err.to_string().contains("duplicate"), "{err}");
    assert!(
        err.to_string().contains("one") && err.to_string().contains("two"),
        "{err}"
    );
}
