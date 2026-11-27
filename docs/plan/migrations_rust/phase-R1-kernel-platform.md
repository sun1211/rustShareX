# Phase R1 · Contracts, kernel, platform traits

**Goal:** the framework every feature stands on: shared contract types, the command kernel (architect §7–§10), and
every platform trait with a recording fake and a contract suite, so features can be written and tested headless.

**Gate:** kernel tests prove invariants I1–I12 (architect §20); every platform trait has a fake passing its contract
suite; a test kernel installs a dummy feature and runs a command from every origin (`Ui`, `Shortcut`, `Hotkey`,
`Launch`, `NativeMessage`, `Watch`, `Timer`, `Cli`, `Control`, `Job`, `Event`).

**Verification (every card, every task):** convention §17.2 — criteria → strongest method → real command and output →
edge cases → PASS / FAIL / NOT VERIFIED, then full build + `cargo xtask ci` + trace with counts; the table goes in the
handoff. A card with a FAIL is not done; NOT VERIFIED makes it `partial`.

**Waves:** 1 → R1-01, R1-02, R1-12 · 2 → R1-03, R1-10, R1-11 · 3 → R1-04 · 4 → R1-05 · 5 → R1-06, R1-07, R1-08 ·
6 → R1-09.

---

### R1-01 · Contracts: ids, origins, OS, capabilities, job catalog, flags, events, shared slices
- **Lane:** KERN · **Size:** L · **Fit:** any
- **Depends on:** R0-01, R0-02 · **Unblocks:** everything above L0 · **Parallel-safe with:** R1-02
- **Ports:** P1-03, P1-02
- **Port from:** `$TS packages/core/src/domain/jobs/`, `domain/flags/`, `interfaces/capabilities.ts`, `domain/models/` (id types), `features/jobs/`; `$ORIG Enums.cs` (`HotkeyType`, `AfterCaptureTasks`, `AfterUploadTasks`, `ToastClickAction`, `FileExistAction`, …)
- **Creates / modifies:** `crates/contracts/src/**` (architect A.3)
- **Covers:** — (job names and flag sets are verified through FS-04 in R4-05 and FS-06/08 in R2-14)
- **Steps:**
  1. Port the `$TS` tests first: `domain/jobs`, `domain/flags`, capabilities.
  2. `JobKind`: the 81 original names (serde as the original strings), category, icon key, required
     `PlatformFeature`s, default-workflow flag; `JobKind::ALL` in original order.
  3. Flag sets as `bitflags` with the original bit values (Contract) and string names; the other enums as plain enums
     + `KnownOrRaw`-ready string mapping.
  4. `Origin` (11 values), `Os`, `PlatformFeature` (the `$TS` union), `Capability`, and the shared value types of
     architect §7.0: `CancelToken` + `Cancel`, `RgbaImage`, `EncodedImage`, `ImageFormat`.
  5. Event types and shared slice types named in architect §6/§7.8 (fields as needed by R4; additive later).
  6. Contribution types (`JobHandler`, `SettingsPage`, `FileType`, `ToastAction`, `ViewportDecl`, `HelpTopic`).
- **Acceptance:**
  - [ ] Every `$TS` job/flag test ported and passing; `JobKind::ALL.len() == 81`; bit values match `$ORIG`
  - [ ] `cargo xtask contracts` green
- **Verify:** `cargo test -p sx-contracts`
- **Out of scope:** behaviour

### R1-02 · `libs/geometry`: coordinate spaces and conversions
- **Lane:** LIB · **Size:** S · **Fit:** any
- **Depends on:** R0-01 · **Unblocks:** R2-*, R3-* · **Parallel-safe with:** R1-01
- **Ports:** P1-01
- **Port from:** `$TS packages/core/src/domain/models/` (geometry), `$TS packages/core/test/domain/`
- **Creates / modifies:** `libs/geometry/**`
- **Covers:** unit side of geometry F-IDs owned by P1-01
- **Steps:**
  1. Port tests; `Rect<S>`, `Point<S>`, `Size<S>` with space markers `Physical`, `Dip`, `Image`; checked conversions.
  2. Union/intersection/clamp/contains with the original rounding rules; `assert_never` is replaced by exhaustive
     matches (no port needed).
- **Acceptance:** [ ] All ported cases pass; proptests for conversions round-trip
- **Verify:** `cargo test -p sx-geometry`
- **Out of scope:** —

### R1-03 · Kernel A: command contract, registry, errors, builder
- **Lane:** KERN · **Size:** M · **Fit:** any
- **Depends on:** R1-01 · **Unblocks:** R1-04..R1-09 · **Parallel-safe with:** R1-12
- **Ports:** —
- **Port from:** architect §7.0 (API skeleton: code against it, update it if a signature changes), §7.1, §7.9, §11,
  Appendix A.6 (`command/`, `builder.rs`, `feature.rs`)
- **Creates / modifies:** `crates/kernel/src/{lib,builder,feature}.rs`, `crates/kernel/src/command/**`
- **Covers:** —
- **Steps:**
  1. `Command` trait (id, params type, output type, metadata, `enabled`, `run`); erased entry for JSON dispatch.
  2. Registry with duplicate id / shortcut / job-handler detection (I12); metadata listing with search.
  3. Error kinds of architect §11 with message keys.
  4. Builder: features in declared order, dependency validation (missing, cycle), core-before-domain check.
- **Acceptance:** [ ] Tests: duplicate id fails at build; missing dependency fails; cycle fails; JSON params decode errors are `InvalidParams`
- **Verify:** `cargo test -p sx-kernel -- registry builder`
- **Out of scope:** dispatch

### R1-04 · Kernel B: store, slices, transactions, read view, documents, blobs
- **Lane:** KERN · **Size:** L · **Fit:** any
- **Depends on:** R1-03 · **Unblocks:** R1-05 · **Parallel-safe with:** —
- **Ports:** P1-29
- **Port from:** architect §6; `$TS packages/core/src/stores/` (what UI needs to read)
- **Creates / modifies:** `crates/kernel/src/store/**`, `crates/kernel/src/blobs.rs`
- **Covers:** —
- **Steps:**
  1. Typed slice registry (`TypeId` keyed), ownership check on write, shared-slice read access.
  2. Copy-on-write transaction: begin / write / commit / rollback; version counter.
  3. Documents (editor sessions) with meta and per-document slices; active document.
  4. Blob table: `Arc` storage, ref counts from slices/jobs/effects, release on zero; metadata view.
  5. Read view: consistent snapshot (cheap clones), `since(version)`.
- **Acceptance:** [ ] Tests: rollback restores every slice and blob count; non-owner write is a compile or runtime error; blobs freed when unreferenced
- **Verify:** `cargo test -p sx-kernel -- store blobs`
- **Out of scope:** undo

### R1-05 · Kernel C: dispatcher pipeline, policy, queue, panic guard
- **Lane:** KERN · **Size:** L · **Fit:** any
- **Depends on:** R1-04 · **Unblocks:** R1-06..R1-09 · **Parallel-safe with:** —
- **Ports:** —
- **Port from:** architect §9.3, §8.2, §12
- **Creates / modifies:** `crates/kernel/src/dispatcher/**`
- **Covers:** —
- **Steps:**
  1. The 15 steps of architect §9.3; each step a function with its own tests.
  2. Policy: per-origin allow lists from metadata, system-policy hook (a trait the `settings` feature implements),
     destructive/force with running tasks or dirty documents.
  3. FIFO follow-up queue; event chain depth limit; `catch_unwind` around `run` with rollback (I2).
  4. Observe step: tracing span per command (id, origin, duration, outcome).
- **Acceptance:**
  - [ ] Tests for I1, I2, I3 (same result for every origin where allowed), I8 (events only after commit)
  - [ ] A panicking command leaves state, effects, jobs, timers and queue unchanged
- **Verify:** `cargo test -p sx-kernel -- dispatcher`
- **Out of scope:** —

### R1-06 · Kernel D: effects, jobs, inbox, scheduler
- **Lane:** KERN · **Size:** L · **Fit:** any
- **Depends on:** R1-05 · **Unblocks:** R1-09, R4-* · **Parallel-safe with:** R1-07
- **Ports:** P3-04
- **Port from:** architect §7.6, §7.7, §10; `$TS apps/desktop/src/imaging/` (back-pressure lessons), `$TS services/task-service/` (stop/cancel)
- **Creates / modifies:** `crates/kernel/src/{effects,inbox,scheduler}.rs`, `crates/kernel/src/jobs/**`
- **Covers:** —
- **Steps:**
  1. Effect queue executed after commit in order; completing effects post their completion command to the inbox.
  2. CPU pool (rayon) and I/O pool (bounded threads); job keys (latest wins), generations, `CancelToken` (from
     contracts), progress
     cells (atomic latest value), panic → failure completion (I9).
  3. Inbox: one MPSC channel + waker callback (the shell installs a repaint request); batch drain per frame.
  4. Scheduler: timers keyed (re-schedule replaces), fake clock support, `Timer` origin.
- **Acceptance:** [ ] Tests: outdated generation discarded; keyed job cancels the previous; panicking job yields one failure completion; timers fire in order under the fake clock
- **Verify:** `cargo test -p sx-kernel -- jobs effects scheduler inbox`
- **Out of scope:** —

### R1-07 · Kernel E: event bus, undo, contributions
- **Lane:** KERN · **Size:** M · **Fit:** any
- **Depends on:** R1-05 · **Unblocks:** R4-*, R3-16 consumers · **Parallel-safe with:** R1-06
- **Ports:** —
- **Port from:** architect §7.8, §9 (undo), §14; `$TS services/event-bus.ts`
- **Creates / modifies:** `crates/kernel/src/{events,undo,contributions}.rs`
- **Covers:** —
- **Steps:**
  1. Subscriptions by event type in install order; handlers get event + read view, may only enqueue.
  2. Per-document undo: snapshot of touched slices, coalescing key + interval, depth/size caps (configurable; editor
     uses 50 / 5 canvas snapshots).
  3. Contribution tables keyed by contribution type, registered at install only, duplicates fail.
- **Acceptance:** [ ] Tests: deterministic delivery order; redo cleared on new change; caps enforced; duplicate contribution fails
- **Verify:** `cargo test -p sx-kernel -- events undo contributions`
- **Out of scope:** —

### R1-08 · Kernel F: i18n, persistence helpers, observability and redaction
- **Lane:** KERN · **Size:** M · **Fit:** any
- **Depends on:** R1-05, R1-12 · **Unblocks:** R4-01, R4-03 · **Parallel-safe with:** R1-09
- **Ports:** P1-04
- **Port from:** `$TS packages/core/src/log/` (facade, redact), `$TS packages/i18n/src/{index,validate}.ts`, `$TS apps/desktop/src/main/perf-trace.ts`
- **Creates / modifies:** `crates/kernel/src/{i18n,persist,observe}.rs`, `xtask/src/i18n.rs` (English checks)
- **Covers:** unit side of F-APP logging ids owned by P1-04
- **Steps:**
  1. Fluent bundles per feature, English fallback, missing-key report, live language switch. `cargo xtask i18n`
     (English only): every `tr("key")` in a crate has a key in its `i18n/en.ftl`, no unused keys, placeholders
     match; R9-08 extends it to the 29 languages.
  2. Persist helpers: versioned read with migration chain, atomic write request (as an effect), debounce helper.
  3. `tracing` setup helpers; the **redacting layer** with the allow-listed fields and never-log list (port `$TS`
     redact tests); perf marks behind `SHAREX_PERF`.
- **Acceptance:** [ ] Every `$TS` log/redact test ported; a field not on the allow list never reaches a sink
- **Verify:** `cargo test -p sx-kernel -- i18n persist observe`
- **Out of scope:** file sinks (R5-08)

### R1-09 · Kernel G: test kit and robustness harness
- **Lane:** KERN · **Size:** M · **Fit:** any
- **Depends on:** R1-06, R1-07, R1-10, R1-11 · **Unblocks:** every feature card · **Parallel-safe with:** R1-08
- **Ports:** — · **Also uses:** P1-05
- **Port from:** `$TS packages/core/src/testing/` (fixture loader, scripted interactions)
- **Creates / modifies:** `crates/kernel/src/testing/**` (feature `testing`), `crates/test-support/src/{fixtures,settle}.rs`
- **Covers:** —
- **Steps:**
  1. `TestKernel::with(features).platform(fake bundle)`; `settle()` (drain inbox, run due jobs inline or on pools,
     advance fake clock); `dispatch_as(origin, cmd)`.
  2. Fixture loader (`fixtures/` path resolution, cached bytes).
  3. Robustness harness: for every registered command, dispatch junk JSON params of several shapes; assert no panic
     escapes and state is unchanged on error.
- **Acceptance:** [ ] A dummy feature tested end to end with the kit; robustness harness runs on it
- **Verify:** `cargo test -p sx-kernel --features testing`
- **Out of scope:** —

### R1-10 · Platform traits A + fakes + contract suites: files, system, shell
- **Lane:** PLAT · **Size:** L · **Fit:** any
- **Depends on:** R1-01 · **Unblocks:** R1-09, R4-*, R5-01 · **Parallel-safe with:** R1-11
- **Ports:** P1-05
- **Port from:** `$TS packages/core/src/interfaces/{system,common,permissions,pin-windows,cipher}.ts`, `$TS packages/core/src/testing/{fakes,contracts}/`, `$TS packages/core/test/interfaces/`
- **Creates / modifies:** `crates/platform/src/{fs,launcher,process,tray,dialogs,sound,print,integration,policy,permissions,single_instance,updater,time}.rs`, `fake/*`, `tests/contract/*`
- **Covers:** —
- **Steps:**
  1. Port the `$TS` contract suites for these interfaces to Rust contract-suite functions generic over the trait.
  2. Traits per architect §7.11 with typed errors and `Unsupported`; `ProcessRunner` with argv-only spawn requests.
  3. Fakes: `MemoryFileSystem` (atomic rename semantics), `RecordingLauncher`, `FakeProcessRunner` (behaviour table of
     R0-08), `RecordingTray`, `ScriptedDialogs`, `RecordingSoundPlayer`, `FakePolicySource`, `FakePermissions`,
     `FakeIntegration`, `FakeUpdater`, `FakeSingleInstance`, `FakeClock`, `SeededRandom`.
  4. `native/unsupported.rs`: an implementation of each of these traits that returns `Unsupported`, so composition
     roots build before the native cards land (R4-12, R5-08); each native card replaces its stubs.
- **Acceptance:** [ ] Each fake passes its contract suite; the `$TS` contract cases are ported 1:1
- **Verify:** `cargo test -p sx-platform --features fake`
- **Out of scope:** native implementations (R5)

### R1-11 · Platform traits B + fakes + contract suites: capture, input, media, network, data
- **Lane:** PLAT · **Size:** L · **Fit:** any
- **Depends on:** R1-01, R1-02 · **Unblocks:** R1-09, R4-*, R5-02..R5-04, R7-01, R8-* · **Parallel-safe with:** R1-10
- **Ports:** — · **Also uses:** P1-05
- **Port from:** `$TS packages/core/src/interfaces/{capture,recording,network,history-store,hasher,ml,remote-storage,interaction}.ts`, `$TS apps/desktop/src/main/adapters/{fixture-screen-capturer,fake-windows,fake-scroll}.ts`
- **Creates / modifies:** `crates/platform/src/{displays,capture,windows,input,clipboard,media,net,secure_store,history_db,ocr,ml}.rs`, `fake/*`, `tests/contract/*`
- **Covers:** —
- **Steps:**
  1. Traits per architect §7.11 (capture frames as `RgbaImage` + physical bounds + scale).
  2. `FixtureScreenCapturer` from `fixtures/display-layouts` (the `$TS` `SHAREX_E2E_FAKE_CAPTURE` behaviour),
     `ScriptedWindowInspector`, `FakeGlobalHotkeys` (press injection), `FakeInputSynthesizer` (scripted scroll frames),
     `RecordingClipboard`, `ReplayHttpClient` (recorded exchanges, diff on mismatch, progress and error simulation),
     fake FTP/SFTP/SMTP sessions, `MemorySecureStore`, `MemoryHistoryDb` (original schema semantics), `FakeOcr`,
     `FakeMl`, `FakeMediaDevices`.
  3. Port the `$TS` contract suites.
  4. `Unsupported` stubs for these traits in `native/unsupported.rs` (as R1-10 step 4).
- **Acceptance:** [ ] Each fake passes its contract suite; `FixtureScreenCapturer` crops pixel-exact on the mixed-DPI layout
- **Verify:** `cargo test -p sx-platform --features fake`
- **Out of scope:** native implementations

### R1-12 · Error and message conventions
- **Lane:** KERN · **Size:** S · **Fit:** any
- **Depends on:** R0-01 · **Unblocks:** R1-08, every library · **Parallel-safe with:** R1-01, R1-02
- **Ports:** — · **Also uses:** P1-04
- **Port from:** `$TS packages/core/src/errors/`, `$TS packages/core/test/errors/`
- **Creates / modifies:** `crates/contracts/src/message.rs` (`Message { key, args }`), `docs/convention.md` §10 examples if needed
- **Covers:** —
- **Steps:**
  1. `Message` type; the error-kind list of architect §11 as the shared vocabulary; `describe_error` pattern doc +
     example in `crates/kernel`.
  2. Port the `$TS` error tests that are about mapping (HTTP status → kind, redacted excerpts).
- **Acceptance:** [ ] Ported cases pass
- **Verify:** `cargo test -p sx-contracts -- message`
- **Out of scope:** —
