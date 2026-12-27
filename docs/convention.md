# ShareX (Rust): Repository Convention

The rulebook for the Rust rebuild. It keeps the numbering and the intent of the TypeScript repo's convention (and of
the shared blueprint `reusable-rules.md`: GitExt → ShareX → ViewDocs) so people moving between the repos meet the same
rules, and translates each rule to Rust. Where a rule had a TS-only form (JSX, `null`, `enum`, `.js` imports) it is
replaced by its Rust equivalent, never dropped silently.

**Precedence:** this file → code. [`architect.md`](architect.md) wins on design, [`plan/`](plan/README.md) on scope
and sequencing, the original source (`$ORIG`) and https://getsharex.com/docs on what the app does, and `$TS` (branch
`main` @ `6f1119d1`) on how the rebuild already solved a problem. Deviations need an ADR in [`adr/`](adr/README.md).

**Reference sources:** `$ORIG` = `6f1119d1:docs/reseach/shareX_old/` (upstream HEAD `f9607b8f8f`; not in this branch, read with
`git show 6f1119d1:docs/reseach/shareX_old/<path>`); `$TS` = branch `main` at
`6f1119d1`. Both are read-only and cited by type, member or path, never by line number. `reseach/` is misspelled on
purpose; do not rename it.

---

## 0. Non-negotiable rules

1. **All non-UI logic lives below the UI layer** (L0–L3: contracts, libs, kernel, features without `ui`). Task
   pipeline, settings, workflows, name patterns, uploaders, custom uploaders, OAuth, history, effects, annotations,
   encoders, FFmpeg argv and tool logic are never written in a `ui` module, the shell or an app.
2. **The OS is reached only through `crates/platform` traits.** Native crates (`windows`, `objc2-*`, `x11rb`,
   `ashpd`, `keyring`, …) appear only in `crates/platform/src/native`. External programs are started only by
   `ProcessRunner` with an argv array built by an `ArgumentBuilder` in a library; **never a shell** (`sh -c`,
   `cmd /C`, `powershell -Command`).
3. **Never lose a capture.** A captured or recorded file is persisted before any upload, action or editor step that can
   fail; uploads never delete the only copy; overwrite needs `FileExistAction`. These policies live in the `tasks`
   feature and cannot be bypassed by UI (§11.4, architect I16–I17).
4. **Dependencies point one way** (architect §5): contracts ← platform/libs ← kernel ← features ← UI ← apps. Features
   never depend on each other. `cargo xtask layers` and `cargo xtask boundaries` enforce it.
5. **No decisions inline in UI drawing code.** A UI function never decides *what* to draw with an inline `if`/`match`
   over domain state; the decision moves into a named `render_*` / `is_*` / `get_*` helper (§8).
6. **Secrets and user content never appear in logs, crash reports, settings JSON or `state.inspect`.** Tokens,
   passwords and API keys live in `SecureStore` (§13).
7. **Explain the logic inline, not only in the doc comment.** Every non-trivial step, guard, argv choice, parser rule,
   pixel formula and workaround gets a comment where it happens (§7.1). Machine-checked.
8. **Parity first** (plan D18): build what the original (and `$TS`) does; no unlabelled additions, no silent omissions.
9. **Every function, flow and screen has a test tagged with its id** (`[F-…]`, `[FS-…]`, `[S-…]`); a card is done
   only when `cargo xtask trace --card <id>` is green (§15).
10. **Verify with evidence, never by assumption** (§17.2). Every task of a card is proven by running something and
    showing the real output; reading the code or "should work" is not verification. What could not be run is reported
    as NOT VERIFIED with the exact command for the owner, never guessed.

---

## 1. Platforms & status

| Target | Binary | Status |
|---|---|---|
| Desktop: Windows 10 1903+ (x64, arm64), macOS 12+ (arm64, x64), Ubuntu 22.04+ X11; Wayland best-effort | `sharex` | **First**: full parity with `$TS` v1.1.0 |
| CLI | `sharex-cli` | With the desktop (same commands as `$TS apps/cli`) |
| Browser native-messaging host | `sharex-native-host` | With the desktop |
| Web, mobile | — | **Out of scope** of this plan (plan decision RD1). Libraries stay free of OS/UI code so a later WASM or mobile target can reuse them |

---

## 2. Tooling

| Concern | Choice | Why |
|---|---|---|
| Toolchain | Rust **stable**, pinned in `rust-toolchain.toml` (edition 2024); MSRV = the pinned version | Reproducible builds |
| Workspace | One Cargo workspace; shared versions in `[workspace.dependencies]`; lints in `[workspace.lints]` | One lockfile, one lint policy |
| Task runner | `cargo xtask <check>` (Rust program in `xtask/`) | No Node/Python needed |
| Format | `rustfmt` (config in `rustfmt.toml`, `max_width = 110`) | |
| Lint | `clippy` with `-D warnings` and the deny list in §7 | |
| Licences / advisories | `cargo deny` (`deny.toml`): GPL-3.0-compatible licences only, RustSec advisories, no duplicate majors without an entry | Project is GPL-3.0 |
| Unit / integration tests | `cargo test` (+ `cargo nextest` in CI) | |
| Snapshots | `insta` for text/JSON/argv outputs | Readable diffs |
| Property tests / fuzzing | `proptest` for parsers and planners; `cargo fuzz` targets for hostile-input parsers | Input is hostile (P10) |
| Image tests | `crates/test-support::compare_images` (pixel diff with per-effect tolerance) + golden PNGs in `fixtures/golden/` | Effects are verified by pixels |
| E2E | Rust tests in `apps/desktop/tests/e2e` over `crates/e2e-client` and the control channel | Real binary |
| Line endings | LF (`.gitattributes`) | Cross-platform repo |

---

## 3. Repository layout

The layout is architect Appendix A. **Each file has one home.** A new top-level folder, crate kind or library needs
an ADR. A feature or library crate is created by the card that first needs it, never "for later".

---

## 4. Documentation layout rules

- Repo-wide documents sit in `docs/`; plans in `docs/plan/`; decisions in `docs/adr/NNNN-kebab-title.md` from
  `docs/adr/0000-template.md`.
- `docs/flow/`, `docs/design/`, `docs/review/sharex-*.md` and `docs/reseach/` describe **the original** and are
  acceptance references. Their "Build card"/"owner" columns name `$TS` cards (`P3-12`); the Rust plan maps them to
  Rust cards (plan README §5). Do not rewrite those columns; add Rust mappings in the plan.
- Every feature and library names the original type it implements in its crate doc (`//! Original: WorkerTask`) and,
  when it ports `$TS` code, the `$TS` path (`//! Ported from: $TS packages/core/src/features/pipeline/`).
- `$ORIG` is read only from the pinned commit `6f1119d1` (never from moving `main`, never re-added to this branch).
  Moving to another original revision is its own change with an ADR.

---

## 5. Crates

### 5.1 Crate kinds

| Kind | Rules |
|---|---|
| `crates/contracts` | Types and constants only. `#![forbid(unsafe_code)]`. No dependency except `serde` and `bitflags` |
| `libs/*` | Pure: no I/O, no threads, no clock or randomness except values passed in, no global state. `#![forbid(unsafe_code)]`. Long loops take `&dyn Cancel` (from `sx-contracts`, architect §7.0) |
| `crates/platform` | Traits at the top level (no `unsafe`); native implementations in `native/<os>/` (the only place with `unsafe`, each block with `// SAFETY:`); fakes in `fake/` behind the `fake` cargo feature |
| `crates/kernel` | No OS calls; uses platform traits only through jobs/effects; `#![forbid(unsafe_code)]` |
| `features/*` | `#![forbid(unsafe_code)]`. The `ui` module compiles only with the `ui` cargo feature. May use `sx-platform` traits inside job and effect closures (architect §7.0, A.12), never its `native`/`fake` cargo features except as a dev-dependency |
| `crates/ui-kit`, `crates/shell`, `crates/control` | `#![forbid(unsafe_code)]` |
| `apps/*` | Composition only; no behaviour |

### 5.2 Manifests

- `publish = false`, `version = "0.0.0"` for internal crates (apps carry the product version).
- Every dependency is declared in `[workspace.dependencies]` and listed in `docs/dependencies.md` with: purpose,
  licence, the crates allowed to use it, and its build story (pure Rust / C library / prebuilt binary).
- Default features off for heavy crates (`default-features = false`); enable only what is used.
- Cross-crate use only through each crate's public API (`pub use` in `lib.rs`); no `#[path]` tricks, no `include!` of
  another crate's files.

---

## 6. Dependency direction & enforcement

architect §5 and Appendix A.12 are the rules. Enforcement:

| Check | What it fails on |
|---|---|
| `cargo xtask layers` | A crate depending on a crate of a higher layer; a UI/windowing crate reachable from L0–L3 (`cargo metadata` graph) |
| `cargo xtask boundaries` | Feature → feature; core feature → domain feature; library → kernel/platform/feature; library cycle (§5.4 of architect) |
| `cargo xtask contracts` | A `fn` with a body in `crates/contracts` beyond derives and trivial `const fn`s |
| `cargo xtask duplicates` | Duplicate command ids, job handlers, shortcuts, contribution keys, viewport ids (also checked at start-up) |
| `cargo deny check` | Licences, advisories, banned crates |

**Where does new code go?** Ask in this order:

1. Does it call the OS, a native API or a network/database client? → `crates/platform` (trait + native + fake).
2. Is it a widget, theme value or window-level mechanism? → `crates/ui-kit` / `crates/shell`.
3. Is it how one feature looks? → that feature's `ui` module.
4. Is it state, orchestration or policy of one feature? → that feature (`commands/`, `reactions.rs`, `jobs.rs`).
5. Is it a pure rule, format, parser, planner, effect or model? → a library (`libs/*`).
6. Is it a type or id two features share? → `crates/contracts`.

---

## 7. Rust code rules

- **Errors are values.** No `unwrap()`, `expect()`, `panic!`, `unreachable!`, `todo!` outside tests and `xtask`
  (clippy `unwrap_used`, `expect_used`, `panic`, `todo` = deny). A true invariant uses `expect("INVARIANT: …")` with
  an `// INVARIANT:` comment and an ADR-free allow on that line only.
- **No indexing with values from outside a library.** Indices from UI, files, the network or the control channel are
  checked with `.get()`; `clippy::indexing_slicing` is denied in `libs/*` and `crates/kernel`. Out of range is `None`
  or a typed `ValidationError`.
- **Checked arithmetic on sizes and offsets** from files and the network (`checked_add`, `try_from`);
  `clippy::arithmetic_side_effects` is denied in `libs/{metadata,codecs,history-format,sxcu,sharex-json,zip-safe}`.
- **Absent values are `Option`.** No sentinel values (`-1`, empty string meaning "none"). JSON `null` is converted at
  the codec boundary (`libs/sharex-json`).
- **Finite states are enums**, not combinations of booleans (`TaskState`, `RecordingState`, `OverlayState`).
  `match` on a domain enum lists every variant: `clippy::wildcard_enum_match_arm` = deny outside tests.
- **Flag sets** (`AfterCaptureTasks`) are `bitflags` types in contracts; numeric masks appear only in the Contract
  codec.
- **Newtypes for units and coordinate spaces.** `PhysicalPx`, `Dip`, `ImagePx`; `Millis`, `Bytes`; `Rect<Space>`.
  Conversions live in one named function each (`libs/geometry`), never inline.
- **Bounded data.** Lists, histories, recordings and responses are paged or streamed with a named limit
  (`const MAX_RESPONSE_BYTES: usize = …;` with a doc comment and a test). A size read from a file or the network is
  checked against its limit **before** allocating.
- **No global mutable state.** No `static mut`, no mutable `lazy_static`/`OnceLock` state. `OnceLock` is allowed for
  immutable caches (compiled regexes, tables) with a comment.
- **Long operations take a `CancelToken`** (contracts type; libraries take it as `&dyn Cancel`) and check it in loops.
- **Pixels and bytes stay typed:** `RgbaImage { width, height, data: Arc<[u8]> }` (straight alpha unless the type says
  `Premultiplied`), `EncodedImage { bytes, format }`. Never base64 inside the process.
- **Public items are documented** (`missing_docs` = deny for `pub` items): one-line `///` summary. Crate roots have
  `//!` with the original type and the `$TS` path.
- **Visibility:** `pub(crate)` by default; `pub` only for the crate's API.
- **No `println!`/`eprintln!`/`dbg!`** outside `apps/cli/src/output.rs` and `xtask` (clippy `print_stdout`,
  `print_stderr`, `dbg_macro` = deny). Use `tracing` (§13).
- **`unsafe`** only in `crates/platform/src/native/**`, each block with `// SAFETY:` (clippy
  `undocumented_unsafe_blocks` = deny); every other crate has `#![forbid(unsafe_code)]`.
- **Global allocator** (plan v6 card L4): on macOS and Linux `apps/desktop` installs `sx_platform::native::memory::large::LargeAllocator`, which
  serves requests of 1 MiB or more (alignment up to 4 KiB) from `mmap` and returns them with `munmap` at the free, so the
  footprint after a capture or an editor session does not depend on how long `malloc` keeps a freed block. On Linux a mapped
  block grows with `mremap`, without a copy. Everything else is `System`; there is no switch in a release build. On Linux `main` also calls
  `memory::relief::set_up_the_c_library` first (big blocks of the C++ libraries, two thread heaps) and the app returns freed
  pages a second after the UI stack went Down (`malloc` keeps them otherwise; plan v7 K7-02). The diagnostic build (`--features alloc-trace`) installs the
  tracer instead. A change to the threshold needs the imaging benches of `cargo xtask budget` before and after.
- **No `async`** in L0–L3 (plan RD4, architect SD3). Platform implementations may use an async runtime internally behind a
  blocking trait method.
- **Capabilities, not OS checks.** Shared code has no `cfg!(target_os = …)` / `std::env::consts::OS` branches. OS
  differences are data passed in (`Os`, capability tables). `#[cfg(target_os)]` appears only in `crates/platform` and
  `apps/*` composition.

### 7.0 Resource rules of the UI (plan v6 X2 and v7 C7-02; checked by `cargo xtask resource-rules`)

1. **No stored `egui::Context`.** A context is cloneable and keeps the whole UI stack alive; code that has to wake the UI from
   another thread holds a `UiWaker` (`crates/ui-kit/src/waker.rs`), which the host can aim at a new loop or detach when the
   stack goes Down. A stored context is a leak by construction (`no-stored-context`).
2. **Repaint only for a reason.** `request_repaint()` without a reason or a delay keeps an idle app drawing; use the reasoned
   helpers of `sx_ui_kit::repaint` (`no-bare-repaint`).
3. **Pictures reach egui only as thumbnails.** No `file://` URI is handed to egui (it decodes the picture at full size); a
   picture goes through `ThumbCache` at the size it is drawn (`no-file-uri`), and pixel buffers are shared, not copied with
   `.to_vec()` (`no-large-vec-clone`).
4. **No polling loops.** Code that runs while the app is idle blocks on its event; a constant wait under one second needs an
   allow-list entry with a reason (`idle-audit`).
5. **A request body is shared.** It is one `Arc<Vec<u8>>` from the uploader to the socket; do not copy it with `.to_vec()` or by
   cloning the bytes (PLAN-001; measured by `scripts/measure/upload-peak.py`, not by `resource-rules`).

### 7.1 Inline comments: explain the code where it happens

A doc comment says what an item is for. Inside functions, short comments say what each logical step does and, when
it is not obvious, why. **Enforcement (not optional)**, by `cargo xtask comments` (a `syn`-based checker, the single
source of truth for the threshold; this text mirrors it):

- Inside a function of 3+ statements, every control-flow construct (`if`, `if let`, `match`, `for`, `while`, `loop`,
  `?`-free early `return`, `let … else`) has a comment on the line above or at the end of its line. A run of one-line
  statements of the same kind directly after a commented one counts as one step.
- Every `Regex::new` / `regex!` / `fancy_regex` construction has a comment within the four lines above it.
- Every `unsafe` block has `// SAFETY:`.
- **Density:** a function of 5+ statements has at least `ceil(statements / 12)` `//` comment lines in its body. Doc
  comments do not count.
- Tests are checked like other code. Generated files (`// @generated`), fixtures and `build.rs` output are exempt.

Checked at four points: the Claude Code PostToolUse hook (`.claude/settings.json` → `cargo xtask comments --hook`),
`.githooks/pre-commit`, `cargo xtask ci`, and CI. A baseline file of legacy exceptions may only shrink; new code has
no allowance.

**Comment these, every time:**

| What | Example |
|---|---|
| Each step of a multi-step flow | `// 3. Encode before saving so the file and the upload use the same bytes` |
| Every guard / early return | `// Upload disabled by policy → keep the file, the task completes without a URL` |
| Non-obvious conditions | `// ImageEffectOnlyRegionCapture: effects apply only to region and last-region captures` |
| FFmpeg / action argv choices | `// -draw_mouse 0: the cursor is composited later so it can be toggled per frame` |
| Parser fields, delimiters, token grammar | `// %ra{10}: random alphanumeric, length from the braces, default 10` |
| Pixel math and colour formulas | `// Luma (Rec. 601), matches the original Grayscale effect` |
| Regexes | `// Matches "frame=  123 fps= 30 … time=00:00:04.10" → elapsed seconds` |
| Coordinate conversions | `// Physical → image px: subtract the display origin (frames are 1:1)` |
| Safety policies (§11.4) | `// Persist before upload so a failed upload never loses the capture` |
| State transitions, events | `// Encoding → Done: emit TaskCompleted only after the history row is written` |
| Concurrency: cancellation, keys, generations, debounce | `// Same job key: a newer thumbnail request cancels this one` |
| Workarounds, platform quirks | `// WORKAROUND: ScreenCaptureKit returns an empty frame without the TCC grant` |
| Ported behaviour | `// Original: WorkerTask.DoAfterUploadJobs: shorten before share, share before copy` |
| `$TS` behaviour kept | `// Ported: $TS features/pipeline/plan-after-upload.ts (review IR-03 fix kept)` |
| UI helpers (§8) | `// Show the retry button only for failed upload tasks` |

**How:** one line (~100 characters) above the step; what it achieves and why; number orchestration steps; tags
`// Why:`, `// Original: Type.Member`, `// Ported: $TS path`, `// Doc: url`, `// Spec: FS-…`, `// WORKAROUND:`,
`// SAFETY:`, `// INVARIANT:`, `// TODO(#issue):` (a TODO needs an issue number). English only. **Never secrets, real
user paths, emails or user content.** A stale comment is a bug. Tests comment the scenario and any non-obvious
expectation; a regression test starts with a comment naming the bug.

**Example (feature command):**

```rust
/// Advances a task after its after-upload step finished; counterpart of `WorkerTask.DoAfterUploadJobs`.
fn on_upload_done(ctx: &mut Ctx, task: TaskId, result: UploadResult) -> CmdResult {
    // Original: WorkerTask.DoAfterUploadJobs
    let plan = plan_after_upload(&ctx.task(task)?.settings, &result);

    // 1. Optional regex rewrite of the URL (e.g. force a CDN host), before anything copies it
    let url = plan.rewrite.map_or(result.url.clone(), |r| r.apply(&result.url));

    // 2. Shorten when the workflow asks, the job is ShortenURL, or the URL exceeds AutoShortenURLLength
    if plan.shorten {
        ctx.request_job(Job::shorten(task, url), JobKey::task(task));
        return Ok(());
    }

    // 3. Copy with ClipboardContentFormat ($url, $shorturl, …) after commit
    ctx.effect(Effect::CopyText(format_upload_info(&plan.clipboard_format, &url)));
    Ok(())
}
```

---

## 8. UI rule: no inline decisions in drawing code (all egui code)

This replaces the TS "no inline conditions in JSX" rule. It applies to every function in a `ui` module, in
`crates/shell` and in `crates/ui-kit` that takes `&mut egui::Ui` or `&egui::Context`.

### 8.1 The rule

**A drawing function never holds the decision about what to draw or which value to pass.** Inside a drawing function:

- an `if` / `if let` / `match` whose condition reads domain state (slices, view models, capabilities) is allowed only
  when **every arm is a single call** to a named helper (`render_*`, or an early `return`);
- conditional widget arguments (`ui.add_enabled(task.is_failed() && !busy, …)`, `RichText::new(if a {…} else {…})`)
  are not allowed: compute them with a named `is_*` / `get_*` helper;
- closures passed to egui containers (`ui.horizontal(|ui| …)`) follow the same rule inside.

**Named helpers instead:** `render_<thing>(ui, …)` draws a part; `get_<thing>(…) -> T` returns a value; `is_/has_/can_`
return `bool`. Helpers that draw sit below the main drawing function in order of use and take state as parameters.
A helper over ~30 lines or reused becomes its own function in a `*_view.rs` module or a ui-kit widget.

**Domain decisions are not UI helpers.** "Is this job available here?", "can this task be retried?", "does this
destination need OAuth?" come from libraries and capability data. The UI helper maps the answer to widgets.

### 8.2 Example

❌ Not allowed

```rust
fn show_task_row(ui: &mut Ui, task: &TaskRow, intents: &mut Intents) {
    ui.horizontal(|ui| {
        if let Some(thumb) = &task.thumbnail { ui.image(thumb); }
        ui.label(if task.status == TaskStatus::Failed { "Failed" } else { &task.file_name });
        if task.status == TaskStatus::Failed && task.can_retry { if ui.button("Retry").clicked() { intents.push(retry(task.id)); } }
    });
}
```

✅ Required

```rust
fn show_task_row(ui: &mut Ui, task: &TaskRow, intents: &mut Intents) {
    ui.horizontal(|ui| {
        render_thumbnail(ui, task.thumbnail.as_ref());
        ui.label(get_row_title(task));
        render_retry(ui, task, intents);
    });
}

fn render_thumbnail(ui: &mut Ui, thumb: Option<&TextureHandle>) {
    // Tasks without a picture (text and URL uploads) show no thumbnail column
    let Some(thumb) = thumb else { return };
    ui.image(thumb);
}

fn get_row_title(task: &TaskRow) -> String {
    // Failed tasks show their state instead of the file name so the row stands out
    match task.status {
        TaskStatus::Failed => tr("tasks-status-failed"),
        TaskStatus::Queued | TaskStatus::Working | TaskStatus::Completed | TaskStatus::Stopped => task.file_name.clone(),
    }
}

fn render_retry(ui: &mut Ui, task: &TaskRow, intents: &mut Intents) {
    // The retry decision comes from the pipeline library, not from the row
    if !task.can_retry {
        return;
    }
    if ui.button(tr("tasks-retry")).clicked() {
        intents.push(TasksCmd::Retry { task: task.id });
    }
}
```

### 8.3 Details

- Whole-function early returns are allowed. Painters (`egui::Painter` code drawing overlays, rulers, magnifier) and
  pure layout math are exempt; they are not widget trees.
- Every interactive widget gets a stable AccessKit id/label through `ui-kit::a11y` (`s-set-01.save`); ids are never
  derived from translated text.
- Every user-visible string comes from `tr("key")` / `tr_args("key", args)` (Fluent). Never concatenate translated
  fragments.
- Colours, spacing, radii and fonts come only from `ui-kit` tokens. User-chosen annotation colours are data.
- **Enforcement:** `cargo xtask ui-rule` (a `syn` visitor over `ui` modules, shell and ui-kit) fails on an `if`/`match`
  arm with more than one statement inside a drawing function and on conditional expressions in widget arguments.
  Disabling it for a function needs an ADR and `#[allow_ui_decision = "ADR-NNNN"]` marker comment.

---

## 9. Naming

| Thing | Convention | Example |
|---|---|---|
| Files, modules | `snake_case.rs` | `name_pattern.rs`, `region_overlay.rs` |
| Crates | `sx-<block>`, `sx-feature-<name>`, `sx-<lib>` | `sx-kernel`, `sx-feature-tasks`, `sx-sxcu` |
| Traits | noun, no `I` prefix | `ScreenCapturer`, `SecureStore` |
| Native implementations | `<Tech><Trait>` | `WgcScreenCapturer`, `SckScreenCapturer`, `KeyringSecureStore` |
| Fakes | `Fake<Trait>` / `Memory<Trait>` / `Scripted<Trait>` | `FixtureScreenCapturer`, `MemoryFileSystem`, `ReplayHttpClient` |
| Parsers / codecs | `parse_*`, `encode_*`, `decode_*`, `validate_*` | `decode_application_config`, `parse_ffmpeg_progress` |
| Argv builders | `build_<tool>_args` | `build_recording_args`, `build_gif_palette_args` |
| Planners | `plan_*` | `plan_after_capture` |
| Commands | `<feature>.<verb>[Object]` | `capture.region`, `tasks.answer` |
| Job names | original `HotkeyType` names | `RectangleRegion` |
| Image effects | `<name>.rs`, `id` = original `Id` | `pixelate.rs`, `id: "pixelate"` |
| Uploaders | `libs/uploaders/src/destinations/<destination>.rs` | `imgur.rs` |
| Error types | `<Kind>Error` (`thiserror`) | `UploadError`, `PermissionError` |
| Constants | `SCREAMING_SNAKE_CASE`, with unit suffix | `REGION_MINIMUM_SIZE_PX`, `UPDATE_FIRST_DELAY_MS` |
| Booleans | `is_/has_/should_/can_` | `is_upload_job`, `can_pause` |
| Settings keys | original names via `#[serde(rename = "…")]`; snake_case fields in Rust | `show_toast_notification_after_task_completed` ↔ `ShowToastNotificationAfterTaskCompleted` |
| UI element ids | `<s-id>.<control>[.<index>]` | `s-shell-01.task-row.3` |
| String keys | `<feature>-<name>` | `capture-region-hint` |
| Tests | behaviour sentence as fn name + `Covers:` doc tag | see §15 |

---

## 10. Errors

- Each library and feature defines `thiserror` error enums; `anyhow` only in `apps/*` and `xtask`.
- Always keep the source: `#[source]` / `#[from]`; never stringify an error to rewrap it.
- **Not found → `Option::None`; failure → `Err`.**
- No silent swallow. A deliberate `let _ =` / `.ok()` has a comment explaining why.
- User text comes from one `describe_error(&Error) -> Message { key, args }` per feature, translated by the UI.
- Cancellation is `Cancelled`, not an error: the UI treats it as "nothing happened" (Esc in the overlay).
- Upload errors are collected per task (original `UploaderErrorManager`) and never contain secrets.

---

## 11. OS-access rules

### 11.1 Building external commands

- FFmpeg argv is built only in `libs/ffmpeg` with `ArgumentBuilder` (conditional items, one-of groups). No string
  concatenation, no `split(' ')`. The user's custom FFmpeg command template (Contract) is tokenized by
  `libs/ffmpeg` with the documented quoting rule into argv, never passed to a shell.
- Actions (external programs) take the user's argument template; `libs/tokens` expands `%input`/`%output` into
  **whole argv elements**.
- Values from users or files (paths, device names, codec names) are validated; values that look like options (`-…`)
  are rejected where a path or device is expected.

### 11.2 Parsing output

- FFmpeg progress and device lists are parsed by pure functions in `libs/ffmpeg` (`-progress pipe:1` key=value where
  available; stderr only for device listing, with fixtures per OS).
- Upload responses are parsed by each destination in `libs/uploaders` with typed `serde` structs; custom uploader
  responses by `libs/sxcu`.
- **Features never regex raw output.** Parsers live in libraries.

### 11.3 Execution

- Only `crates/platform` spawns processes, opens sockets or calls native APIs. Child processes get argv arrays and are
  killed as a tree on cancel (Windows Job Object, Unix process group).
- Capture implementations return frames with bounds in physical virtual-screen pixels and the scale factor; they do
  no cropping or effects.
- Every long operation takes a `CancelToken`. Region selection, recording, uploads and tools are cancellable.
- Heavy pixel work never runs on the UI thread (CPU pool).

### 11.4 Safety policies (in `tasks`, never bypassed by UI)

| Situation | Policy |
|---|---|
| A capture/recording exists and a later step can fail (upload, action, editor) | Persist the encoded file first (screenshots folder, or the recovery folder when saving is off) — X2 |
| Upload fails | Keep the file; retry per `MaxUploadFailRetry`; offer retry / another destination |
| `DeleteFile` after-capture flag | Runs last, and only if every requested upload succeeded — X1 |
| File exists at the target path | `FileExistAction`: Ask / Overwrite / UniqueName / Cancel; never silent overwrite under `Ask` |
| Uploads disabled, large file, multiple files | `DisableUpload`, `ShowLargeFileSizeWarning`, `ShowMultiUploadWarning` enforced before the upload job |
| Early URL copy then failure | Remove the early-copied URL from the clipboard |
| Abort recording | Confirm when `ScreenRecordAskConfirmationOnAbort`; delete the partial output only on abort |
| Settings write | Atomic (temp + rename) + per-save backup + weekly backup |
| Importing `.sxcu` from a file or link | Show destination host and request URL; never auto-select as default without the user's choice |
| Secrets | Read from `SecureStore` at job start; never copied into slices, logs, events or the control channel |

### 11.5 Capabilities

Features call traits. They never check which OS they run on. A native implementation that cannot do something returns
`Unsupported` and the platform reports it in `Capabilities`; the UI reads capabilities to hide or disable (§8 helpers).
Per-OS data (hotkey defaults, FFmpeg sources, file-manager names, permission kinds) lives in library tables keyed by
`Os`.

---

## 12. Platform traits, fakes & contract suites

- Every platform trait has a fake in `crates/platform/src/fake` and a **contract suite** in
  `crates/platform/tests/contract/<trait>.rs`, written once and run against the fake and every native
  implementation (native runs are integration tests, ignored without the OS/feature).
- Native implementations translate an OS API into the trait. Validation and decisions are library functions they
  call.
- Only true OS boundaries get a trait. Pure crates (codecs, zip, XML) are used directly by libraries.
- Adding a trait needs an ADR, a fake, a contract suite, a capability entry and an implementation (or `Unsupported`)
  per OS in the same card.

---

## 13. Logging & privacy

- Use `tracing` (`info!`, `warn!`, `debug!`, spans for commands/jobs). Sinks: stderr in dev, rotating file in
  `<personal>/Logs`, the debug-log ring buffer.
- One **redacting layer** runs before every sink: it keeps only allow-listed fields (task id, job name, step name,
  destination id, HTTP status, durations, byte counts, image dimensions, error kinds, OS, app version) and drops
  everything else.
- **Never log:** tokens, passwords, API keys, cookies, `Authorization` headers, URLs with credentials or signed query
  strings (S3 presigned), image or video content, clipboard text, OCR text, AI responses, full file paths (log the
  extension and size only), window titles, process names, custom uploader `{inputbox}` values.
- **Secrets live only in `SecureStore`.** A secret is every field marked **Secret (rebuild)** in
  `docs/review/sharex-settings-reference.md` (all `[JsonEncrypt]` fields of the original, `ProxyInfo.Password`,
  `OAuth2Info.Client_Secret`, `OAuthInfo.ConsumerSecret`, `ImageShackOptions.Auth_token`, `ZeroWidthShortenerToken`, AI
  API keys) and `.sxcu` header/argument/parameter values whose name matches `Authorization`, `*token*`, `*key*`,
  `*secret*`, `*password*`. `libs/config` marks them; the JSON holds a reference only.
- Telemetry: none.

---

## 14. Data formats & compatibility

architect §13 lists the Contracts. Rules:

- **Fixtures come from the original and from `$TS`.** Configs, history, encoded outputs and golden images exported
  from a real run of the original (Windows) or produced by `$TS` v1.1.0 (marked as such), plus public `.sxcu` files.
  Each has a row in `fixtures/MANIFEST.md` (source, version, what it covers).
- Readers accept every known version; writers emit the current one.
- Unknown keys and fields are **preserved** on round-trip (`#[serde(flatten)] extra`). Unknown enum strings are kept
  raw (`KnownOrRaw<T>`) and written back unless the user changes the field. Windows-only keys are kept but inert.
- Changing a Contract needs an ADR plus fixtures for old and new.
- Golden images: one PNG per effect × parameter set; tolerance per effect in `fixtures/golden/MANIFEST.md`.

---

## 15. Testing

| Target | Runner | Location | Required |
|---|---|---|---|
| Libraries | `cargo test` (+ `proptest`) | `libs/<name>/tests/` or `#[cfg(test)]` | Every public function: happy path + edge/error cases; ported `$TS` cases |
| Contracts & formats | `cargo test` + fixtures | `libs/{sharex-json,config,sxcu,history-format,…}/tests/` | Round-trip on every fixture; unknown keys kept |
| Effects & renderers | `cargo test` + golden PNGs | `libs/{effects,annotations,beautify}/tests/` | Every effect: default + one edge parameter set |
| Kernel | `cargo test` | `crates/kernel/tests/` | Every pipeline step, rollback, invariants I1–I12 |
| Features | test kernel + fake platform | `features/*/tests/` | Every command, reaction, state transition and §11.4 policy |
| Platform | contract suites | `crates/platform/tests/contract/` | Every trait on the fake; native implementations on each OS (integration job) |
| UI in-process | egui offscreen (`egui_kittest`) | `features/*/tests/ui.rs`, `crates/ui-kit/tests/` | Every state of every widget/window section |
| Desktop E2E | control channel + `e2e-client` on the **built** e2e binary | `apps/desktop/tests/e2e/` | Every F-ID with a user-visible effect, every FS-ID, every S-ID with its control checklist |
| Visual | screenshots via control channel | `apps/desktop/tests/e2e/visual/<os>/` | Every S-ID light + dark |
| Robustness | all commands with junk params; malformed files; fuzz targets | `features/*/tests/robustness.rs`, `fuzz/` | Never panics, state unchanged |

- **Tags.** Rust test names are identifiers, so ids go in a doc comment directly above the test:

  ```rust
  /// Covers: [F-RGN-07][FS-05-03][S-CAP-01]
  #[test]
  fn space_captures_the_whole_frozen_frame() { … }
  ```

  `cargo xtask trace` reads the ids from the inventory, flow tables, design index and settings reference, scans
  every `Covers:` tag, and fails when a required cell is empty (unit and E2E counted separately; testing.md §6).
- Test names are behaviour sentences (`keeps_the_capture_when_the_upload_fails`).
- Unit tests do no I/O, no network, no real screen. Real I/O only in integration and E2E tests, each in its own temp
  personal folder.
- Bug fixes add a regression test in the lowest layer where the bug lives, starting with a comment naming the bug.
- Test hooks are env vars read only in the composition root of the **e2e build**; release builds do not contain them.
- **E2E runs must not take the developer's keyboard.** The e2e app launches without activating itself (macOS: winit's
  `activate_ignoring_other_apps(false)`, set in `e2e::launch_without_activation`), and the control bridge drops every
  `ViewportCommand::Focus` before eframe applies it, because winit turns `Focus` into an app activation. The tests never
  need the OS focus: the bridge reports every window as focused and `ui.blur` simulates a blur. Windows may still appear
  on screen. A visual crop that needs a window above the other apps' windows raises it with the always-on-top level, not
  with `Focus`. The normal build is unchanged: it activates and focuses as before.
- Keep `apps/desktop/tests/e2e/E2E-REPORT.md` in sync: when an E2E or visual case is added, changed, removed or re-run,
  update its entry and the latest result (pass/fail, date).

---

## 16. Design tokens & i18n

- Colours, spacing, radii, type scale and icons come from `crates/ui-kit/theme`, generated from
  `docs/design/v2/sharex-design.html` by `cargo xtask gen-theme` (never edit generated files; `cargo xtask ci` fails
  when they are stale).
- Strings live in each feature's `i18n/<lang>.ftl`; English is the source; new strings go into `en.ftl` first.
  `cargo xtask i18n` fails on missing keys, placeholder mismatches and unapproved English copies (the `$TS`
  `validate-translations` rules).
- Job, effect and destination names have stable keys from their ids (`job-RectangleRegion`, `effect-pixelate`,
  `destination-imgur`).
- Upload responses, FFmpeg output and OCR text are never translated.

---

## 17. Workflow

- **Commits:** Conventional Commits (§17.1).
- **Branches:** `task/<CARD-ID>-<kebab-title>` off `rust_migrate` for plan cards; `fix/<scope>-<topic>`,
  `docs/<topic>` otherwise.
- **ADR required for:** a new top-level folder, a new workspace dependency, a Contract change, a boundary exception, a
  disabled lint or checker rule, a new platform trait, a template deviation, any deviation from this convention.
- **Pull requests** state: what changed and where; which `$TS` module and original feature it ports; Contracts
  touched with fixture updates; capability impact per OS; how it was verified (commands + output).
- **Definition of done:** every task of the card verified per §17.2 with verdict PASS (evidence in the handoff);
  `cargo xtask ci` green (fmt, clippy, layers, boundaries, contracts, duplicates, comments, ui-rule, i18n, deny,
  tests, trace for the card); docs updated when structure or decisions changed; the card's row in
  `docs/plan/STATUS.md` updated; the handoff note written. A card with any FAIL is not done; a card with a NOT VERIFIED
  task is `partial` (the STATUS Notes name the task) until the owner runs it or accepts it.

### 17.1 Commit messages

```text
<type>(<scope>): <description>

[body: why]

[footer: Refs: R2-05 · BREAKING CHANGE: …]
```

- **Types:** `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `style`, `build`, `ci`, `chore`, `revert`.
- **Scopes:** `contracts`, `platform`, `kernel`, `ui-kit`, `shell`, `control`, `e2e`, `xtask`, a library name
  (`sharex-json`, `config`, `name-pattern`, `sxcu`, `uploaders`, `ffmpeg`, `raster`, `effects`, `editor-core`, …), a
  feature name (`capture`, `tasks`, `upload`, `history`, `editor`, `recording`, `tools`, …), `desktop`, `cli`,
  `native-host`, `packaging`, `ci`, `docs`, `plan`.
- **Description:** imperative, lower-case first word, no period, subject ≤ 72 characters.
- **Body:** why the change was made; wrap at 100.
- **Breaking:** `!` or `BREAKING CHANGE:` footer when a Contract, a public crate API used by another crate, or the
  control protocol changes.
- **Footers:** `Refs: <card id>`.
- **No co-author or AI trailers.** No `Co-Authored-By:`, no "Generated with …", nothing that attributes the commit to
  an AI tool. The agent id belongs in `STATUS.md`, handoff notes and PR descriptions.

### 17.2 Verification: evidence required, no assumptions

Applies to **every card and every task in it** (a task = one Step or one Acceptance item of the card), for humans
and agents alike. Reading the code, "should work" or "the logic looks correct" is **not** verification.

**Per task:**

1. **Acceptance criteria.** Restate in 1–3 testable lines what "done" means (from the card's **Acceptance**, made
   concrete: input, expected output, where it is observed).
2. **Verify method.** Pick the strongest one available for this task:

   | Rank | Method | In this repo |
   |---|---|---|
   | 1 | E2E (real UI / API flow) | `cargo xtask e2e --filter <suite>` on the built e2e binary; `assert_cmd` on `sharex-cli` / `sharex-native-host` |
   | 2 | Integration test | test kernel + fake platform (`features/*/tests`), native contract suites (`--features native-tests -- --ignored`), golden-image tests, fixture/oracle round-trips |
   | 3 | Unit test | `cargo test -p <crate> -- <name>` |
   | 4 | Manual run with real input | `cargo run -p sharex …` / `cargo run -p sharex-cli -- …` with a real file, a screenshot or log excerpt as evidence |

   If the test is missing, **write it first and show that it FAILS** without the change (on the old code, or against a
   stub that returns a wrong value), **then PASSES** with it. A compile error counts as "fails" only for a brand-new
   public API; otherwise show the assertion failure. For ported behaviour the expected value comes from `$TS`, the
   oracle corpus, `$ORIG` or a flow spec (§19), never from running the new code.
3. **Run it.** Show the exact command and its real output (trimmed with `…`, never paraphrased).
4. **Edge cases.** Run at least: one invalid or empty input, one boundary value, and one failure path (network, I/O,
   permission, cancellation, malformed file) where the task has one. Tag them like any test (`/// Covers:`).
5. **Verdict.** `PASS` / `FAIL` / `NOT VERIFIED` (+ reason).

**Rules:**

- **Never change a test or its expected value just to make it pass.** If you think the test (or the `$TS` case it was
  ported from) is wrong, stop: set the card `blocked`, explain in the handoff with evidence (RD6: a `$TS` value that
  contradicts the original without an X-row follows the original, recorded there), and wait for the owner.
- **No mocking the exact thing under test.** Fakes stand in for the OS *around* the code under test; a native
  implementation is verified by its native contract suite, a fake by its own contract suite, a feature with the real
  libraries it calls, a library with no fake of itself. A replayed HTTP exchange verifies request/response mapping,
  not the network client.
- **Cannot run it?** (wrong OS for a `local-*` card, no display, no device, no credentials, no `$TS` worktree) → mark
  `NOT VERIFIED` and write the exact command or steps for the owner to run. Never guess the result.
- **After all tasks of the card:** run the full suite and checks to catch regressions, and report the pass/fail
  counts: `cargo build --workspace --all-targets`, `cargo xtask ci` (fmt, clippy, every checker, `cargo test
  --workspace`), `cargo xtask trace --card <id>`, and `cargo xtask e2e --filter <suite>` when the card touches UI,
  the shell, the composition root or an E2E suite.
- E2E or visual cases added, changed or re-run also update `apps/desktop/tests/e2e/E2E-REPORT.md` (CLAUDE.md rule 9).

**Final report** (in the handoff note, AGENT_PROTOCOL §5; and in the PR in card mode):

```md
| Task | Criteria | Method | Command | Result (evidence) | Verdict |
|---|---|---|---|---|---|
| Step 2: parse %ra{10} | `%ra{10}` → 10 alphanumerics; `%ra{0}` → ""; `%ra{x}` → literal | unit (fails first: stub returned "") | `cargo test -p sx-name-pattern -- random` | `test result: ok. 6 passed; 0 failed` | PASS |
| Native capture on Linux | 2 mixed-DPI displays crop pixel-exact | native contract suite | `cargo test -p sx-platform --features native-tests -- --ignored capture` | not run: no Linux box in this session | NOT VERIFIED |
```

Then list: **failures found and the fixes made** (re-run after each fix, with the new output), **full-suite counts**
(build, clippy, tests passed/failed/ignored, trace, E2E), and **everything still NOT VERIFIED** with the command for
the owner.

---

## 18. What NOT to do

- **Do not** decide what to draw inline in egui code (§8).
- **Do not** call OS APIs, spawn processes or open sockets outside `crates/platform`, and never through a shell.
- **Do not** build FFmpeg or action argv outside `libs/ffmpeg` / `libs/tokens`.
- **Do not** put pipeline logic, upload policies or safety rules in UI, shell, apps or platform code.
- **Do not** store secrets in settings JSON, slices, events, logs or control-channel replies.
- **Do not** let a feature depend on another feature, or a library on the kernel/platform.
- **Do not** branch shared code on the OS. Use capability data.
- **Do not** `unwrap`, index with external values, or use unchecked arithmetic on file/network sizes.
- **Do not** keep global mutable state; do not use `async` below the platform.
- **Do not** add a dependency without `[workspace.dependencies]`, `docs/dependencies.md` and `cargo deny`.
- **Do not** change a Contract without an ADR and fixtures.
- **Do not** leave non-trivial logic explained only by a doc comment.
- **Do not** create web or mobile targets in this plan.

---

## 19. Recipes

**Port a module from `$TS`**
1. Find the card in `docs/plan/` and its row in `docs/plan/module-map.md`. Read the `$TS` source and its tests
   (`git show main:<path>`), then the `$ORIG` type it cites.
2. Port the pure parts into the target library with the `$TS` test cases translated one-for-one (same names as
   behaviour sentences, same `Covers:` ids), plus any original fixture.
3. Port the orchestration into the owning feature (commands, slices, jobs, reactions) with `// Original:` and
   `// Ported:` tags and the §11.4 policies.
4. Draw the UI in the feature's `ui` module (§8), ids = lowercase S-ID + control.
5. Port the E2E cases listed for the card in `docs/plan/test-migration.md` to `apps/desktop/tests/e2e/`.
6. Verify every task with evidence and write the final report table (§17.2).

**Add an image effect**
1. `libs/effects/src/<category>/<name>.rs` with `id`, parameter schema and `apply(&RgbaImage, &Params, &Raster)`;
   port the `$TS` code line by line, commenting the math.
2. Reuse the `$TS` golden PNGs (or the original's); record the tolerance.
3. Register it in the batch's catalog block; the effects window picks it up.

**Add an uploader**
1. `libs/uploaders/src/destinations/<destination>.rs`: request builder and response mapper over the
   `HttpExchange` data types; register in the registry (id = original enum name, secret fields, `needs`).
2. Port the `$TS` recorded exchanges (`fixtures/http/<destination>/`); test request shape, response mapping, error
   mapping.
3. The settings page is generated from the schema unless the original has custom UI.

**Add a platform trait**
1. ADR. Trait in `crates/platform/src/<group>.rs`; fake; contract suite.
2. Capability entries in contracts; native implementation or `Unsupported` per OS; contract suite run per OS.

**Add a screen**
1. In the owning feature's `ui` module, root AccessKit id = lowercase S-ID; header comment cites the original window
   and the design section.
2. Data from the read view only; decisions in helpers (§8); strings through `tr`; tokens only.
3. In-process UI test for every state; E2E with its control checklist; light/dark baselines.
