# Architecture: ShareX (native Rust desktop)

This document describes how the Rust rebuild of ShareX is built and why. It applies the native-Rust application
architecture (single process, command kernel, feature modules, egui UI) to ShareX, and it records every place
where ShareX needs something the template does not have.

**"The template"** in this repo means that generic native-Rust application architecture (decisions D1–D16 of §19.1).
It is **not** a separate file: every part of it that ShareX uses is restated here (§7.0 API skeleton, Appendix A.6
kernel layout, A.8–A.11 layouts). If a card or another doc says "as in the template", this document is the source.

| Document | Answers |
|---|---|
| `architect.md` (this) | How the system fits together and why |
| [`convention.md`](convention.md) | Code rules: crate boundaries, OS access, Rust style, UI rule, comments, errors, logging, tests, commits |
| [`testing.md`](testing.md) | Test levels, fakes, control channel, E2E, traceability |
| [`plan/`](plan/README.md) | Migration from the TypeScript/Electron app: phases, cards, status, protocol, review report |
| [`adr/`](adr/README.md) | Architecture decision records |
| [`flow/`](flow/README.md), [`design/`](design/README.md), [`review/sharex-functionality-inventory.md`](review/sharex-functionality-inventory.md), [`review/sharex-settings-reference.md`](review/sharex-settings-reference.md) | What the original ShareX does (behaviour, screens, functions, settings). Kept from the TS project unchanged; they are the acceptance reference |

**Status:** design. No Rust code exists yet. The plan starts with phase R0 (see [`plan/README.md`](plan/README.md)).

**Reference sources (read-only):**

| Name | What | Where |
|---|---|---|
| **`$ORIG`** | The original ShareX 21 (Avalonia/.NET), upstream HEAD `f9607b8f8f` | `6f1119d1:docs/reseach/shareX_old/` (not in this branch: `git show 6f1119d1:docs/reseach/shareX_old/<path>`, `git grep <name> 6f1119d1 -- docs/reseach/shareX_old`, or the `$TS` worktree) |
| **`$TS`** | The TypeScript/Electron rebuild, release v1.1.0, the code this plan ports | branch `main` at commit `6f1119d1` (read with `git show main:<path>` or a worktree: `git worktree add ../sharex-ts main`) |

Cite both by type or member name (`WorkerTask.DoAfterUploadJobs`, `$TS packages/core/src/features/pipeline/`), never by
line number.

**Markers:** **Contract** = fixed by the original ShareX (file formats, settings keys, job names, tokens, CLI flags);
change only through an ADR. **Proposed** = the intended design; a spike or an ADR confirms it.

---

## Contents

1. Goals and quality attributes
2. Architectural principles
3. System context
4. Building blocks
5. Dependency rules
6. State model
7. Interfaces (component contracts)
8. Communication rules
9. Runtime flows
10. Concurrency model
11. Error model
12. Policy and security
13. Persistence and compatibility contracts
14. Shared features and contribution points
15. Observability
16. Performance architecture
17. Testability seams
18. Build variants
19. Architecture decisions
20. Invariants
21. Glossary

Appendix A. Project structure
Appendix B. Mapping from the TypeScript architecture

---

## 1. Goals and quality attributes

| Priority | Attribute | Meaning for ShareX | Achieved by |
|---|---|---|---|
| 1 | **Never lose a capture** | A capture or recording survives any later failure: upload, action, editor, crash, quit | Persist-before-risk rule in the `tasks` feature (§9.4); recovery folder; history keeps the local path |
| 2 | **Correctness** | State is never half-changed; a failed command leaves no trace | Transactional command pipeline (§9.3); effects after commit (§7.6) |
| 3 | **Privacy** | Nothing leaves the device unless a workflow says so; secrets never in plain files or logs | Upload policies in `tasks`/`upload`; `SecureStore`; redacting log layer (§12, §15) |
| 4 | **Functional parity** | Every feature of the original (and of `$TS` v1.1.0) exists | Migration map (Appendix B); F/FS/S-ID traceability (§17) |
| 5 | **Responsiveness** | UI never freezes; hotkey → overlay < 150 ms; editor stroke < 8 ms per move at 4K | No I/O on the UI thread; jobs; cached render layers (§10, §16) |
| 6 | **Low resource use** | Near-zero idle CPU; small, stable memory over long runs | Single process; repaint only on change; images released after use (§16) |
| 7 | **Compatibility** | Users keep settings, workflows, uploaders, history, `.sxcu`, `.sxie`, `.sxb` of the original **and** of `$TS` | Contract codecs with fixtures (§13) |
| 8 | **Modularity and testability** | Each feature built, tested and removed alone; every behaviour testable without a window | Feature crates, contribution points, fake platform, control channel (§4, §14, §17) |
| 9 | **Portability** | Same behaviour on Windows, macOS, Linux (X11; Wayland best-effort) | OS access only behind platform traits (§7.11); capability data (§7.12) |

When attributes conflict, the lower number wins (never lose a capture beats speed; correctness beats parity when the
original loses data, as in deviations X1 and X2 of `docs/flow/README.md`).

**Why Rust (the problem being solved).** `$TS` reached parity but measured, on the same machines: ~1 s to the first
main-window paint on Windows (issue 002), ~240 MB idle footprint before any capture and up to ~1 GB after a heavy
session until fixed (issue 005), one renderer process of ~100 MB per extra window (plan 02 DP-5/DP-6), a 1.1 s
PowerShell/C# compile on every Windows start for the native helper (DP-3), 12.5 s full editor renders at 4K before
the issue-001 fixes, and ad-hoc-signed builds losing macOS permissions (issue 004). One native process with no
embedded browser removes the renderer cost, the IPC layer (`@sharex/protocol`), the helper processes and the
Node/WASM start-up cost.

---

## 2. Architectural principles

| # | Principle | Consequence for ShareX |
|---|---|---|
| P1 | **Everything is a command** | Each of the 81 jobs (`HotkeyType`), every menu item, tray item, toolbar button, toast action, CLI verb and test step runs a command id |
| P2 | **One write path** | Only commands change state. Hotkeys, tray clicks, file-watcher events, job results, OAuth callbacks and second-instance arguments are all turned into commands |
| P3 | **Central rules, local behaviour** | The dispatcher enforces origin policy, force/unsaved checks, undo, logging and error display; features implement only their behaviour |
| P4 | **Features are independent** | `capture` does not call `tasks`; it emits `ImageCaptured`. `tasks` does not call `upload`; it runs the upload job through a library and the `upload` feature's shared slice |
| P5 | **Shared code owns mechanisms, features contribute** | Settings pages, menus, tray items, the job table, toasts, help topics and strings are contributions |
| P6 | **Side effects after commit** | Writing a file, copying to the clipboard, opening a URL, playing a sound happen only after the command committed |
| P7 | **No blocking on the UI thread** | Capture, encode, effects, upload, FFmpeg, OCR, history queries are jobs |
| P8 | **Draw from state, never change state while drawing** | Every egui viewport draws from one read view and pushes intents |
| P9 | **The core has no UI dependency** | Everything below the UI layer runs headless: the CLI, the test kernel, the control channel |
| P10 | **Input is hostile** | `.sxcu`, `.sxie`, `.sxb`, settings files, history DBs, upload responses, metadata blocks, FFmpeg output and control messages are validated and bounded |
| P11 | **Parity first** (plan D18) | Build what the original does; additions are labelled "Rebuild addition" with an X-row; omissions need a D-entry |

---

## 3. System context

```
                       ┌──────────────────────────────────┐
  User ───────────────►│                                  │◄─── OS: displays, windows, input, GPU, global hotkeys,
  (mouse, keyboard,    │        sharex (desktop)          │     tray, clipboard, keychain, file associations,
   global hotkeys)     │   one process, one binary         │     login items, permissions (macOS TCC)
                       │                                  │
  CLI user ───────────►│  sharex-cli (headless binary)    │◄─── File system: personal folder (settings, history,
                       │                                  │     screenshots, logs, backups), FFmpeg, models
  Browser extension ──►│  sharex-native-host (binary)     │
                       │                                  │───► FFmpeg CLI (child process, argv only)
  Test runner ────────►│  control channel (test builds)   │───► Upload destinations, shorteners, sharing services,
  (local TCP)          └──────────────────────────────────┘     AI vision APIs, update feed (GitHub Releases)
```

| External actor | Talks to | Channel |
|---|---|---|
| User | Shell / feature UIs; global hotkeys and tray through the platform | OS input events, platform event sources (§7.11) |
| OS | Platform layer | Native APIs (Win32/WinRT, AppKit/CoreGraphics/ScreenCaptureKit, X11/portals) |
| File system | Platform layer only | `FileSystem` trait |
| Second launch of `sharex` | Running instance | Single-instance socket; arguments become commands with origin `Launch` |
| CLI user | `sharex-cli` → kernel (no UI) | argv, stdout/stderr, exit code |
| Browser extension | `sharex-native-host` → running app | Native messaging (stdin/stdout, length-prefixed JSON) → single-instance socket |
| FFmpeg | Platform `ProcessRunner` | argv array, stdout/stderr pipes, process-tree kill |
| Network services | Platform network clients, from jobs only | HTTP(S), FTP(S), SFTP, SMTP |
| Test runner | Control channel (test builds only) | localhost TCP, one JSON object per line |

**No ShareX backend, no accounts, no telemetry.** Uploads go straight from the device to the destinations the user
configured.

---

**The UI stack is on demand (ADR 0024).** The desktop process is the tray, the kernel and the job workers; the
UI stack (OS windows, GPU surface and device, the egui context) exists only while a window is wanted. `ui.state` reports its
state (`down`, `warming`, `up`, `linger`); work never waits for it: a capture that ends while it is Down is saved and recorded,
and its toast brings it Up.

## 4. Building blocks

```
┌──────────────────────────────── ENTRY POINTS (L5) ───────────────────────────────────────────────┐
│ apps/desktop (sharex)      apps/cli (sharex-cli)      apps/native-host (sharex-native-host)       │
│ composition root           composition root, no UI    forwards browser messages to the app        │
└──────┬───────────────────────────┬─────────────────────────────────────────┬───────────────────────┘
       │ intents                   │ command requests                        │ control (test builds)
┌──────▼───────────────────────┐   │                       ┌─────────────────▼──────────────┐
│ UI LAYER (L4)                │   │                       │ crates/control (e2e feature)   │
│ shell · ui-kit · feature UIs │   │                       └─────────────────┬──────────────┘
│ (egui viewports)             │   │                                         │
└──────┬───────────────────────┘   │                                         │
       │ intents / read view       │                                         │
┌──────▼───────────────────────────▼─────────────────────────────────────────▼──────────────────────┐
│ KERNEL (L2)  dispatcher · registry · store · undo · jobs · scheduler · inbox · event bus ·          │
│              effect runner · policy · contributions · i18n · persist · observe                     │
└──────┬─────────────────────────────────────────┬──────────────────────────┬─────────────────────────┘
       │ install / run commands                  │ effects                  │ jobs
┌──────▼──────────────────────────────────┐ ┌────▼──────────────────┐ ┌─────▼──────────────────────┐
│ FEATURES (L3; UI part L4)               │ │ PLATFORM (L1)         │ │ Worker pools               │
│ core: settings, notifications, recent,  │ │ traits + native impls │ │ CPU · I/O worker pools     │
│   recovery, i18n-lang, theme, logs      │ │ per OS + fakes        │ └────────────────────────────┘
│ domain: jobs, hotkeys, workflows,       │ └───────────────────────┘
│   capture, tasks, upload, history,      │
│   editor, effects, recording, tools …   │
└──────┬──────────────────────────────────┘
       │ pure calls
┌──────▼───────────────────────────────────────────────────────────────┐   CONTRACTS (L0): ids, Origin,
│ CAPABILITY LIBRARIES (L1): sharex-json, config, name-pattern, sxcu,   │   events, shared slice types,
│ uploaders, http-codec, ffmpeg, history-format, metadata, raster,      │   job ids (81), flags,
│ codecs, effects, annotations, editor-core, pipeline-plan, …           │   PlatformFeature, contributions
└──────────────────────────────────────────────────────────────────────┘
```

| Block | Responsibility | Owns | Must never |
|---|---|---|---|
| **apps/desktop** | Composition root: logging, personal folder, policies, single instance, platform, kernel, features, shell, control channel (test build), first frame | Start-up order (§9.1) | Contain behaviour |
| **apps/cli** | Composition root without UI: run commands headless, print results | Exit codes, output format | Contain behaviour |
| **apps/native-host** | Started by the browser; validates a native message and forwards it to the running app (or starts it) | Message framing | Upload anything itself |
| **Control channel** | Test-only: run commands, inspect state and UI, inject input, take screenshots | Connections, auth | Exist in release builds |
| **Shell** | Viewport registry (one per window), frame loop, menus/palette/shortcuts (generated), toast area, progress, prompts, tray menu model | Frame loop, intent queue, viewport ids | Mutate state while drawing |
| **UI Kit** | Theme tokens (from `docs/design/v2/sharex-design.html`), widgets with AccessKit roles/labels, icons, fonts | Visual consistency | Know any feature |
| **Feature UI** | A feature's windows, panels, overlays, settings pages, tray/menu contributions | Its view state | Change domain state directly; run I/O |
| **Dispatcher** | Runs every command through one pipeline (§9.3) | Ordering | Contain feature logic |
| **Registry** | Command id → handler + metadata | Command table | Allow duplicate ids |
| **Store** | All domain state: app slices + documents (editor sessions) | State, version | Expose mutable access outside a command |
| **Undo** | Per-document (editor session) history | Undo/redo stacks | Grow without limit (original: 50 steps, 5 canvas snapshots) |
| **Job runner** | CPU pool and I/O pool; cancellation, generations, progress cells | Workers | Touch the store |
| **Scheduler** | Timers that dispatch a command at a deadline (auto capture, update check, toast hide, debounced saves, idle release) | Timer wheel | Run feature code itself |
| **Inbox** | One channel through which platform event sources (hotkeys, tray, file watcher, OAuth callback, second instance, native messages) and job/effect completions reach the dispatcher | Channel, wake-up | Drop a message silently |
| **Event bus** | Deliver committed events to subscribers in install order | Subscriptions | Deliver events of failed commands |
| **Effect runner** | Execute side effects after commit through the platform | Effect queue | Run effects of failed commands |
| **Policy** | Decide whether an origin may run a command now (incl. system policies such as `DisableUpload`) | Rules | Be bypassed by any entry point |
| **Contributions** | Collect what features register | Tables keyed by contribution type | Name a feature |
| **Core features** | Shared behaviour with state | Their slices | Reference domain features |
| **Domain features** | ShareX behaviour | Their slices, commands, reactions, UI | Reference other features |
| **Capability libraries** | Pure engines: formats, rules, planners, imaging | Algorithms | Depend on kernel, features, UI or platform |
| **Platform** | OS services behind traits, native implementations per OS, recording fakes | OS calls, `unsafe` FFI | Make product decisions |
| **Contracts** | Shared ids, event types, shared slice types, contribution types | Type definitions | Contain logic |

Where each block lives on disk: **Appendix A**.

---

## 5. Dependency rules

### 5.1 Layers

| Level | Blocks | May depend on |
|---|---|---|
| L0 | `crates/contracts` | `serde`, std |
| L1 | `crates/platform` (traits + native + fakes), `libs/*` | L0 (libs: L0 and the libs of their §5.4 row; platform: L0 and `libs/geometry`) |
| L2 | `crates/kernel` | L0, L1 platform traits |
| L3 | `features/*` (behaviour part), `crates/shell-core` (the shell without a UI toolkit: job pump, intents, toast/dialog/progress models, window state, quit; no `egui`, `eframe`, `winit`, `wgpu`) | L0, L1, L2 |
| L4 | `crates/ui-kit`, `crates/shell`, `crates/ui-host` (the frame loop, ADR 0024), feature `ui` modules, `crates/control` | L0–L3, `egui`, `winit`, `wgpu` |
| L5 | `apps/desktop`, `apps/cli`, `apps/native-host` | anything allowed by Appendix A.12 |

### 5.2 Rules (checked by `cargo xtask layers` / `boundaries` in CI)

| Rule | Purpose |
|---|---|
| L0–L3 never depend on `egui`, `eframe`, `winit`, `wgpu` or any windowing crate | Headless core (CLI, tests) |
| A feature never depends on another feature crate | Independence |
| Core features never reference domain features | Shared stays generic |
| Libraries never depend on kernel, features, platform or UI | Reusable, pure engines |
| Contracts contain types and constants only (no `fn` bodies except derives, `bitflags!` expansions, trivial `const fn` constructors and the one-line `CancelToken` methods) | Small, stable contracts |
| Native OS crates (`windows`, `objc2-*`, `x11rb`, `ashpd`, `keyring`, …) appear only in `crates/platform` | Fakes in tests, portability |
| `unsafe` only in `crates/platform/src/native/**` | One audited place for FFI |

### 5.3 Allowed ways for features to interact

| Need | Allowed mechanism | Forbidden |
|---|---|---|
| Make another feature do something | Enqueue its **command by id** (`ctx.enqueue("editor.openForTask", params)`) | Calling its functions |
| Know that something happened | Subscribe to an **event** from contracts (`ImageCaptured`, `TaskCompleted`, `SettingsChanged`) | Polling its state |
| Read shared app information | Read a **shared slice** declared in contracts (`AppConfigView`, `TaskList`, `UploadersConfigView`, `Capabilities`) | Reading a private slice |
| Reuse an algorithm | Call a **capability library** | Importing another feature |

### 5.4 Library layering

Libraries form their own one-way graph, checked by `cargo xtask boundaries` (R0-03 encodes this table in
`xtask/layers.toml`). Every library may also use `sx-contracts`. **A library may depend only on the libraries in
its row** (directly or through them); anything else needs this table changed in the same change. A cycle is a
design error, not an exception.

| Library | May depend on (libs) | Card |
|---|---|---|
| `geometry`, `sharex-json`, `http-codec`, `metadata`, `cli-args`, `native-message` | — | R1-02, R2-01, R2-08, R2-12, R2-13 |
| `zip-safe` | — | R2-07 |
| `l10n` (language table, translation validation) | — | R9-08 |
| `config` | `sharex-json` | R2-02..R2-04 |
| `name-pattern` | `geometry` | R2-05 |
| `tokens`, `color` | `sharex-json` | R2-06 |
| `history-format` | `sharex-json` | R2-09 |
| `ffmpeg` | `geometry` | R2-10, R2-11 |
| `hotkeys-model` | — | R2-15 |
| `settings-model` | `sharex-json` | R5-14 |
| `pipeline-plan` | `config`, `tokens` | R2-14 |
| `menu-model` | `config` | R2-18 |
| `capture-math` | `geometry` | R2-16 |
| `recording-model` | `geometry`, `ffmpeg` | R2-16 |
| `cursor-telemetry` | none | v8 K-01 |
| `studio-model` | `cursor-telemetry` | v8 K-03, U-14 |
| `studio-motion` | `cursor-telemetry`, `studio-model` | v8 U-21 |
| `studio-scene` | `annotations`, `beautify`, `color`, `geometry`, `raster`, `studio-model`, `studio-motion` | v8 K-07, U-16, U-21 |
| `tools-data` | `tokens`, `color`, `http-codec`, `ffmpeg` | R2-17 |
| `raster` | `geometry`, `color` | R3-01 |
| `codecs` | `raster`, `metadata` | R3-03 |
| `effects` | `raster`, `codecs`, `sharex-json`, `zip-safe`, `color` | R3-04..R3-13 |
| `annotations` | `raster`, `codecs`, `color` | R3-15 |
| `editor-core` | `annotations`, `effects`, `raster`, `sharex-json`, `color`, `hotkeys-model` | R3-16 |
| `beautify` | `raster`, `codecs`, `color` | R3-14 |
| `stitching`, `tools-image` | `raster`, `codecs` | R3-17 |
| `uploaders` | `http-codec`, `config`, `tokens` | R7-02, R7-06..R7-11 |
| `sxcu` | `http-codec`, `sharex-json`, `tokens` | R7-03 |

`.sxb` and `.sxie` are formats handled by `zip-safe` (+ `config` / `effects`), and OAuth flows live in `http-codec`;
there are no `sxb`, `sxie` or `oauth` crates. The table lists **allowed** edges, not required ones: a card that uses an
allowed library whose card is not in its **Depends on** adds that card to its dependencies (and its STATUS row).

---

## 6. State model

```
Store
├─ version                         (increments on every commit)
├─ app slices                      (one per registering feature)
│   ├─ settings: AppConfig, HotkeysConfig, UploadersConfig (shared views declared in contracts)
│   ├─ tasks: TaskList (shared), per-task pipeline state (private)
│   ├─ capture: overlay session state, last region
│   ├─ hotkeys: registration status (shared)
│   ├─ notifications: visible toasts, queue
│   ├─ recording: recorder state machine
│   ├─ history: page cache, filters
│   └─ …                           (each feature declares its own)
├─ documents                       (zero or more editor sessions)
│   └─ Document {id}
│       ├─ meta: source (task | file | clipboard), title, dirty
│       ├─ feature slices          (editor: EditorState — annotations, canvas, selection, tool)
│       └─ undo history            (per document)
├─ active document id
└─ blobs                           (Arc<RgbaImage> / Arc<EncodedImage> referenced by id from slices; §6.2)
```

| Concept | Definition | Rule |
|---|---|---|
| **Slice** | A typed block of state owned by one feature | Only the owner's commands write it |
| **App slice** | One instance for the whole app | Persisted only through its owner's persistence rule (§13) |
| **Document** | An **editor session** (annotate-in-task, standalone editor, image effects preview session) | Created when the editor opens, dropped when it closes; undo lives here |
| **Shared slice** | A slice whose type is declared in contracts as readable by others | Read by anyone, written only by the owner |
| **View state** | Purely visual (scroll, hover, panel open, zoom, window bounds) | Lives in the UI layer; window bounds are persisted by the shell (original `WindowState` settings) |
| **Blob** | Large immutable pixel or byte data | Never stored inline in a slice; slices hold a `BlobId` |

### 6.1 Why tasks are not documents

ShareX's unit of work is the **task** (original `WorkerTask`): a capture or file going through after-capture,
upload and after-upload steps. Tasks have no undo and run concurrently (`UploadLimit`), so they are rows of the
`tasks` app slice. Only the image editor has undo and "unsaved changes", so only editor sessions are documents. This
is template deviation **T2** (§19.2).

### 6.2 Blobs

Captured frames, encoded files and editor canvases are large. They live in the kernel's blob table as
`Arc<…>` values with a reference count; slices, jobs and effects pass `BlobId`s. A blob is released when no slice,
job or effect references it (the counterpart of `$TS` issue 005's "give memory back after work"). Blobs are never
serialized into `state.inspect`; inspect shows id, kind, dimensions and byte size.

---

## 7. Interfaces (component contracts)

The tables below state the contracts. §7.0 gives the Rust shape every card codes against.

### 7.0 Rust API skeleton (Proposed; R1-01, R1-03..R1-07 make it real)

Cards R1-01 and R1-03..R1-07 may refine names and add methods. If they change a signature, they update this section
in the same change, so cards running in parallel (platform traits, libraries, features) always code against this
text.

```rust
// ── crates/contracts (L0) ────────────────────────────────────────────────────────────────
/// Cooperative cancellation, shared by jobs, libraries and platform calls. It lives in contracts so libraries
/// can take it without depending on the kernel.
#[derive(Clone, Default)] pub struct CancelToken(std::sync::Arc<std::sync::atomic::AtomicBool>);
pub trait Cancel { fn is_cancelled(&self) -> bool; }        // libs take `&dyn Cancel`; CancelToken implements it
pub struct Message { pub key: String, pub args: Vec<(String, MessageArg)> }   // user text, translated by the UI (R1-12)
pub enum Origin { Ui, Shortcut, Hotkey, Launch, NativeMessage, Watch, Timer, Cli, Control, Job, Event }
/// Pixels and bytes shared by platform, libraries, kernel blobs and test-support (convention §7).
pub struct RgbaImage { pub width: u32, pub height: u32, pub data: std::sync::Arc<[u8]> }   // straight alpha
pub struct EncodedImage { pub bytes: std::sync::Arc<[u8]>, pub format: ImageFormat }

// ── crates/platform (L1): traits only at the top level; native/ and fake/ implement them ──
pub struct Platform {                      // one Arc<dyn Trait> field per trait of §7.11, appended by its card
    pub fs: std::sync::Arc<dyn FileSystem>,
    pub capturer: std::sync::Arc<dyn ScreenCapturer>,
    // …                                    every trait is `Send + Sync`; methods are blocking and take &CancelToken
}                                           // where they can run long

// ── crates/kernel (L2) ───────────────────────────────────────────────────────────────────
pub trait Feature: Send + Sync + 'static {
    fn id(&self) -> &'static str;                         // "capture"
    fn kind(&self) -> FeatureKind;                        // Core | Domain (core installs first, §14.3)
    fn requires(&self) -> &'static [&'static str];        // core features only
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError>;
}
// Installer: slice::<S>(init) · shared_slice::<S>(init) · command::<C>() · subscribe::<E>(fn) ·
//            contribute::<T>(value) · persist rule for its slices. Duplicates fail the build (I12).
pub trait Slice: Clone + Send + Sync + serde::Serialize + 'static {}   // Serialize = state.inspect (redacted)
pub trait Command: Send + Sync + 'static {
    const ID: &'static str;                               // "capture.region"
    type Params: serde::de::DeserializeOwned + serde::Serialize;
    type Output: serde::Serialize;
    fn metadata() -> CommandMeta;                         // label key, origins, destructive, undoable, reaction_safe…
    fn enabled(_view: &ReadView, _p: &Self::Params) -> Result<(), Message> { Ok(()) }
    fn run(ctx: &mut Ctx, p: Self::Params) -> Result<Self::Output, CommandError>;
}
impl Ctx {                                  // everything below takes effect only at commit (§7.3)
    pub fn read<S: Slice>(&self) -> Result<&S, CommandError>;          // own or shared slice
    pub fn write<S: Slice>(&mut self) -> Result<&mut S, CommandError>; // own slice only, else Forbidden
    pub fn emit<E: Event>(&mut self, event: E);
    pub fn effect(&mut self, effect: Effect);
    pub fn request_job(&mut self, job: JobSpec);
    pub fn schedule(&mut self, key: TimerKey, after: Millis, then: CommandRequest);
    pub fn enqueue(&mut self, next: CommandRequest);
    pub fn create_blob(&mut self, blob: Blob) -> BlobId;
    pub fn origin(&self) -> Origin;
    pub fn target(&self) -> Option<DocumentId>;
}
/// A command to run later. Inside one feature it is typed; across features it is id + JSON (§5.3).
pub struct CommandRequest { pub id: std::borrow::Cow<'static, str>, pub params: serde_json::Value }
pub struct JobSpec {
    pub pool: Pool,                                       // Cpu | Io
    pub key: Option<JobKey>,                              // same key cancels the previous job (latest wins)
    pub name: &'static str,                               // for logs; never user content
    pub run: Box<dyn FnOnce(&JobEnv) -> CommandRequest + Send>,  // returns its completion command
}
pub struct JobEnv<'a> { pub platform: &'a Platform, pub cancel: &'a CancelToken, pub progress: &'a ProgressCell }
pub struct Effect {
    pub name: &'static str,                               // "CopyText", "PersistSettings" (effect log)
    pub run: Box<dyn FnOnce(&Platform) -> Option<CommandRequest> + Send>,  // Some(..) = completing effect
}
```

Consequences: features depend on `sx-platform` **for the traits and the `Platform` bundle only** (job and effect
closures call them; A.12); libraries depend on `sx-contracts` for `CancelToken`/`Cancel`; nothing above L1 names a
native or fake type except the composition roots and tests.

### 7.1 Command

| Element | Contract |
|---|---|
| `id` | Unique, stable, namespaced by feature: `capture.region`, `tasks.answer`, `upload.authorize`. **Jobs keep their original names** as the `job` parameter of `jobs.run` (`RectangleRegion`, `ScreenRecorderGIF`) |
| `params` | Typed (`serde`); serializable for CLI, control channel, hotkey bindings, tray items and logs |
| `output` | Typed, serializable |
| `metadata` | Label key, help topic, menu/tray location, default shortcut, params description, `undoable`, `destructive`, allowed origins, undo coalescing key, `reaction_safe` |
| `enabled(view)` | Read-only, fast; OK or a reason key (disabled tooltip) |
| `run(ctx, params)` | Writes the owner's slices, emits events, records effects, requests jobs, schedules timers, enqueues follow-ups. ≈1 ms budget. Never blocks, never opens a window, never performs I/O |

**Guarantee:** if `run` returns an error or panics, nothing it did is kept.

### 7.2 Dispatcher

| Operation | Input | Output | Guarantees |
|---|---|---|---|
| `dispatch(command, origin, target?)` | Typed command or (id + JSON params) | Result or error | Full pipeline (§9.3); serialized; same behaviour for every origin |
| `enqueue(command, origin)` | Command | — | Runs after the current command and its events, FIFO |
| `commands(filter?)` | Search text | id, label, metadata, enabled | Read-only (command palette, CLI `commands`, control `engine.commands`) |

### 7.3 Command context

| Capability | Contract |
|---|---|
| Read own slices / shared slices | Current values / read-only |
| Write own slices | Copy-on-write; original kept for rollback and undo |
| Emit event, record effect, request job, schedule timer, enqueue command | All take effect only after commit |
| Create blob / reference blob | Blob table updated at commit; released on rollback |
| Know origin and target | `origin`, `target document` |

Anything else (I/O, windows, threads, other features' private slices) is not available.

### 7.4 Read view

Immutable, consistent snapshot for a whole frame or handler call: any readable slice, store version, command enabled
state, job list and progress cells, blob metadata (pixels through a cheap `Arc` clone for drawing).

### 7.5 Intent sink (UI → kernel)

| Operation | Contract |
|---|---|
| `push(command)` | Queued while drawing; runs at the start of the next frame with origin `Ui` |
| `push_ui(ui_command)` | View-state change handled by the shell itself (zoom, toggle panel, move window); never touches the store |

### 7.6 Effects

| Kind | ShareX examples | Completion |
|---|---|---|
| Fire-and-forget | Copy text/image/files to clipboard, open URL/folder, reveal file, play sound, set tray tooltip, set taskbar progress | None |
| Completing | Write file (atomic), delete file, move file, persist settings, write history row, show OS file dialog (UI only, see §7.11) | Follow-up command named in the effect (`tasks.persisted`, `settings.saveFailed`) |

Effects run after commit in recorded order; slow ones on the I/O pool. Failure is reported as a command, never thrown.

### 7.7 Jobs

| Element | Contract |
|---|---|
| Kind | `Cpu` (CPU pool: encode, effects, stitching, crop, quantize) or `Io` (blocking pool: capture grab, HTTP/FTP/SFTP/SMTP, FFmpeg, SQLite, OCR, file scan) |
| Key | Same key cancels the previous job (latest wins: thumbnails, previews, history search) |
| Generation | Stamped at start; outdated completions are discarded |
| Cancellation | `CancelToken` checked cooperatively; network bodies and FFmpeg check it in their read loops; stop-task cancels every job of the task |
| Progress | Atomic latest-value cell (upload bytes, FFmpeg time, scrolling frames); never through the completion channel |
| Completion | A command (id + params) dispatched with origin `Job` |
| Failure | Errors and panics become a failure completion; a job never disappears silently |
| Inputs | Immutable copies or `Arc`s (blobs, config snapshots, secrets fetched at job start and dropped after use) |

### 7.8 Event bus

Events are immutable values defined in contracts (past tense: `ImageCaptured`, `FileCaptured`, `TaskCompleted`,
`TaskFailed`, `UploadCompleted`, `SettingsChanged{section}`, `WorkflowsChanged`, `HotkeyPressed`, `EditorClosed`,
`RecordingStopped`, `HistoryItemAdded`, `AppStarted`, `AppQuitting`). Published only by commands after commit;
handlers receive the event and a read view and may only enqueue commands; delivery in feature install order; chain
depth limit (default 16) stops runaway loops and logs an error.

### 7.9 Feature registration

| A feature declares | ShareX example (`capture`) |
|---|---|
| Identity and core dependencies | `capture`, requires `settings`, `notifications` |
| Slices | app slice `CaptureState` (overlay session, last region) |
| Commands | `capture.fullscreen`, `capture.region`, `capture.regionSelected`, `capture.cancelled`, … |
| Job handlers | `jobs.run` entries for `PrintScreen`, `RectangleRegion`, `ActiveWindow`, … (job-table contribution, §14.2) |
| Event subscriptions | `SettingsChanged{capture}` → refresh overlay options |
| Contributions | settings page "Capture", strings, help topics, tray/menu items, capabilities it needs |
| UI (desktop only) | region overlay viewports, screen colour picker overlay, capture menu |

The catalog (`features/catalog`) lists features in install order; missing dependencies, cycles and duplicate ids fail
at start-up.

### 7.10 Feature UI

| Operation | Contract |
|---|---|
| `viewports()` | Declares the windows the feature can show (stable id, kind: normal / tool / overlay / toast, default size, AccessKit root id = lowercase S-ID, e.g. `s-cap-01`) |
| `show(viewport, read view, intents, ui)` | Draws from the read view; pushes intents; keeps view state only |
| `tray_items()`, `menu_items()`, `status_items()` | Contributions to shell areas (generated from command metadata where possible) |
| `settings_pages()` | Pages hosted by the `settings` feature UI |

A window is **open** because a slice says so (`ToolsState.open: [ToolWindow]`, `TaskInteraction` pending), not
because a command opened it. Closing a window is an intent.

### 7.11 Platform traits

Every trait has a native implementation per OS (or a documented `Unsupported` answer) and a fake that records calls.

| Group | Trait | Operations (conceptual) | Called from |
|---|---|---|---|
| Files | `FileSystem` | read, write (atomic temp + rename), list, stat, move, delete, mkdir, free space | Effects, jobs |
| | `FileWatcher` | watch(folder, filter) → events into the inbox | `watch-folders` (via effect) |
| | `Paths` | documents, config, data, cache, temp, executable dir | Composition root, settings |
| Display & capture | `Displays` | list displays (bounds in physical px, scale, primary), change events | Capture, overlays |
| | `ScreenCapturer` | capture displays / rect / window, with or without cursor → `RgbaImage` + bounds + scale | Capture jobs |
| | `WindowInspector` | active window, window list in z-order (title, process, bounds, client rect), element at point | Capture, tokens `%t %pn`, scrolling, window tools |
| | `WindowController` | top-most, borderless, activate, set cursor position | Window tools, region overlay arrows |
| | `CursorSource` | cursor image + hotspot + position | Capture with cursor |
| | `WallpaperReader` | current desktop wallpaper | Editor background panel |
| Input | `GlobalHotkeys` | register / unregister / status; presses → inbox | `hotkeys` |
| | `InputSynthesizer` | scroll, key | Scrolling capture |
| | `InputHooks` | global mouse events (mouse highlighter, auto-capture triggers) → inbox | Tools |
| Shell & system | `Clipboard` | text, image, files, HTML; read and write | Effects, clipboard upload, clipboard viewer |
| | `Launcher` | open URL, open path, reveal in folder | Effects |
| | `ProcessRunner` | spawn with argv (never a shell), pipes, exit, kill process tree | FFmpeg, actions |
| | `Tray` | icon, tooltip, menu model, clicks → inbox | Shell |
| | `Dialogs` | open/save file, pick folder, pick colour (native) | **UI layer only** |
| | `SoundPlayer` | play built-in or custom sound | Effects |
| | `Printer` | print image with settings | Print tool |
| | `Integration` | file associations, shell verbs ("Upload with ShareX"), Send To, run at login, native-messaging manifest | `integration` |
| | `PolicySource` | system policies (X5: registry / managed preferences / `/etc/sharex/policy.json`) | Start-up |
| | `PermissionInspector` | status/request: screen recording, accessibility, input monitoring, microphone, camera | `permissions` |
| | `SingleInstance` | acquire lock; forward argv to the running instance; receive forwarded argv → inbox | Composition root |
| | `Updater` | download and stage an installer/archive; apply on quit | `update` |
| | `NetworkStats` | interface counters | Network monitor |
| Secrets & data | `SecureStore` | get / set / delete secret by key | Upload jobs, settings import |
| | `HistoryDb` | add, query (paged), update, delete, import legacy (original SQLite schema) | History jobs |
| Network | `HttpClient` | request with streaming body, upload progress, cancellation, timeouts, proxy | Upload, OAuth, update, AI, FFmpeg download |
| | `FtpClient`, `SftpClient`, `SmtpClient` | connect, upload, list, delete; trust on first use (X9) | Upload, remote storage |
| | `OAuthRedirectReceiver` | loopback listener on 127.0.0.1, random port, state check | Upload accounts |
| Media & ML | `MediaDevices` | audio inputs, loopback devices, cameras | Recording |
| | `SystemAudio` | system audio source per OS (P6-06a equivalents) | Recording |
| | `OcrEngine` | languages, recognize(image) | OCR |
| | `MlRuntime` | load ONNX model, run | Background removal |
| Time & randomness | `Clock`, `Random` | now, time zone; bytes | Name patterns, scheduler |

### 7.12 Capabilities

`Capabilities` (shared slice, contracts type) maps every `PlatformFeature` (the list of `$TS`
`interfaces/capabilities.ts`: `capture.region-overlay`, `capture.scrolling`, `hotkeys.global`, `record.system-audio`,
`clipboard.files`, `ocr`, `upload.sftp`, …) to `Full | Partial | None`, filled at start-up by the platform. **UI rule:**
unsupported on this OS → hidden; supported but unavailable now (permission missing, FFmpeg absent) → disabled with a
hint and a way to fix it. Shared code never branches on the OS; per-OS data (hotkey defaults, FFmpeg input formats,
file-manager names) lives in libraries as tables keyed by `Os`, passed in as data.

### 7.13 Control channel (test builds only)

| Method group | Purpose | Reply |
|---|---|---|
| `auth` | Per-run token | `authenticated` |
| `engine.commands`, `engine.execute` | List and run commands (origin `Control`) | Command result |
| `state.inspect` | Read the store (filter by feature, `since` version); blobs as metadata | State or `unchanged` |
| `ui.inspect` | AccessKit tree of every open viewport (role, label, id, bounds, enabled, value), frame number, settled flag, perf counters | Next frame |
| `ui.clickId`, `ui.clickText`, `ui.click`, `ui.drag`, `ui.key`, `ui.text`, `ui.wheel` | Inject input into a viewport | `queued` |
| `ui.screenshot`, `ui.resize` | Capture / size a viewport | Deferred result |
| `platform.fake.*` | Drive test-build fakes: press a global hotkey, click the tray, drop a file in a watch folder, set the clock, read the fake clipboard/launcher/sound log | Result |
| `app.quit` | Quit (refused with running tasks or unsaved editor sessions unless forced) | `{}` |

Transport: localhost TCP, one JSON object per line, one reply per request. Enabled only in the `e2e` build and only
when `SHAREX_CONTROL_PORT` and `SHAREX_CONTROL_TOKEN` are set. Protocol reference: `docs/control-protocol.md`
(written by card R5-07).

### 7.14 CLI

`sharex-cli` keeps every `$TS` CLI command (`upload`, `shorten`, `share`, `sxcu test`, `action run|list`,
`effects apply`, `hash`, `name`, `qr`, `image …`, `index`, `metadata`, `history list|search`, `ocr`, `config path`)
with the same flags, `--json` output and exit codes, plus the template's `commands` and `inspect`. The desktop
binary separately accepts the **original ShareX command-line flags** (Contract: `-RectangleRegion`, `-workflow`,
`-silent`, `-portable`, `-sandbox`, `-multi`, file paths, …) and forwards them to the running instance.

---

## 8. Communication rules

### 8.1 Who may talk to whom

| From \ To | Dispatcher | Store (write) | Store (read) | Event bus | Platform | Another feature |
|---|---|---|---|---|---|---|
| UI layer | via intents | ✗ | read view | ✗ | `Dialogs` only | ✗ |
| Command | enqueue | own slices | own + shared | emit | via effects/jobs | ✗ (id only) |
| Event handler | enqueue | ✗ | read view | ✗ | ✗ | ✗ |
| Job | completion command | ✗ | ✗ (inputs copied at start) | ✗ | through traits | ✗ |
| Platform event source | inbox → command | ✗ | ✗ | ✗ | — | ✗ |
| Control channel / CLI | dispatch | ✗ | inspect | ✗ | ✗ | ✗ |
| Library | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ (pure) |

### 8.2 Origins

| Origin | Source | Typical policy |
|---|---|---|
| `Ui` | Clicks, menus, tray items, toast buttons | All user commands |
| `Shortcut` | In-app keyboard shortcuts | Same as `Ui` |
| `Hotkey` | OS global hotkey (template deviation T1) | Only `jobs.run`; refused while hotkeys are disabled or a full-screen app is active (original `DisableHotkeysOnFullscreen`) |
| `Launch` | Second instance arguments, file associations, shell verbs (T1) | `jobs.run`, `tasks.uploadFiles`, imports; never destructive |
| `NativeMessage` | Browser extension through `sharex-native-host` (T1) | Only upload/shorten intents (original `NativeMessageInput`) |
| `Watch` | Watch-folder file events (T1) | Only `watchFolders.fileReady` |
| `Timer` | Scheduler deadlines (T1) | Only commands that scheduled themselves |
| `Cli` | `sharex-cli` | No UI-only commands |
| `Control` | Test channel | Everything except release-only restrictions |
| `Job` | Job and effect completions | Only completion commands |
| `Event` | Event handlers | Only `reaction_safe` commands |

System policies (`DisableUpload`, `DisableUpdateCheck`, …) are policy rules too: `tasks` asks the policy before it
requests an upload job, and no origin can bypass it.

---

## 9. Runtime flows

### 9.1 Start-up (desktop)

```
apps/desktop main
  1. init logging (redacting layer; file sink opens after step 4)
  2. parse original command-line flags (libs/cli-args) ────────── invalid → message, exit 1
  3. SingleInstance: another instance? and not -multi → forward argv → exit 0
  4. resolve personal folder (default < PersonalPath.cfg < policy < Portable file < -portable; -sandbox = memory only)
  5. read system policies (PolicySource)
  6. build platform (native; e2e build: fakes chosen by SHAREX_E2E_* variables)
  7. build kernel; install features from the catalog ──────────── missing dep / cycle / duplicate id → fail
  8. settings loads ApplicationConfig / HotkeysConfig / UploadersConfig with fallbacks (backup, then defaults) and
     migrations; first run offers import of an original ShareX or $TS install
  9. recovery checks the recovery folder → "recovery available"
 10. hotkeys registers the workflows' bindings; watch-folders starts watchers; history opens the DB (job)
 11. shell: tray, pre-created hidden overlay viewports (one per display), main window unless -silent; theme
 12. (e2e build + env) start the control channel
 13. enqueue launch intents (-RectangleRegion, -workflow, files to upload) with origin Launch
 14. schedule deferred work: update check at +60 s (X15), file-type registration at +10 s (X16), log/backup cleanup
 15. first frame
```

Budget: process start → tray ready < 400 ms on the R0 reference machines (Proposed; measured by RS8 and R9-16).

### 9.2 User action

Frame N draws from version v; the click pushes an intent. Frame N+1: logic phase dispatches it (pipeline §9.3),
commit → v+1, events/effects/jobs start; draw phase shows v+1; nothing pending → sleep.

### 9.3 Command pipeline

```
 request (command, origin, target?)
   ├─ 1. resolve          id → registry entry                 unknown → Unknown
   ├─ 2. decode params    JSON → typed                          bad → InvalidParams
   ├─ 3. policy           origin allowed? system policy?        refused → Forbidden / NeedsForce
   │                      destructive with running tasks / unsaved editor sessions?
   ├─ 4. target           explicit document or active one       missing → NoDocument
   ├─ 5. enabled          feature check                         no → Disabled(reason)
   ├─ 6. begin txn
   ├─ 7. run              guarded against panics                error/panic → rollback → error
   ├─ 8. commit           swap slices, blobs, version+1
   ├─ 9. undo             editor documents only
   ├─10. effects  ├─11. jobs  ├─12. timers  ├─13. events
   ├─14. observe          id, origin, duration, outcome
   └─15. drain queue      enqueued commands through this same pipeline
```

Rollback discards slice changes, blobs, effects, jobs, timers, events and enqueued commands of the failed command.

### 9.4 Hotkey → region capture → task (the critical path)

```
OS hotkey ─► platform GlobalHotkeys thread ─► inbox: jobs.run{job: RectangleRegion, workflow} (origin Hotkey)
jobs.run          resolves the workflow's effective task settings (libs/config), looks up the job table
                  → enqueue capture.region{workflow, settings snapshot}
capture.region    capture delay? → schedule; else request Io job "grab" (key "capture")
grab job          ScreenCapturer.capture_displays(all, cursor) → blobs; WindowInspector.list (for detection)
capture.framesReady  slice: overlay session = Showing{frames, windows, options}
shell (next frame)   the pre-created overlay viewports show their display's frame (texture upload only)
user selects      intent capture.regionSelected{rect, annotations?}   (Esc → capture.cancelled)
capture.regionSelected  request Cpu job "crop" (+ flatten capture-time annotations)
crop done         emit ImageCaptured{blob, metadata (window title, process, bounds), workflow}
tasks (reaction)  enqueue tasks.startImage{…}
```

Budget: hotkey press → overlay visible < 150 ms with 2 displays at 4K (spike RS1 proves it).

### 9.5 Task pipeline (counterpart of `WorkerTask`)

The task is a state machine in the `tasks` slice. **Planning is pure** (`libs/pipeline-plan`: `plan_after_capture`,
`plan_file_jobs`, `plan_after_upload`, early-URL and delete-file rules, ported from `$TS features/pipeline`).
**Execution** is one job per step; each completion command advances the machine.

```
Queued ── slot free (UploadLimit, 0 = unlimited) ──► Preparing
Preparing ─► AfterCapture steps in the original order:
   quick task menu / after-capture window ──► AwaitingUser{QuickTask | AfterCapture}   (UI shows the dialog)
   beautify → effects → annotate ──► AwaitingUser{Editor}  (enqueue editor.openForTask; EditorClosed → tasks.answer)
   copy image → pin → print → ENCODE → SAVE (pattern, FileExistAction → AwaitingUser{FileExists} under Ask)
   → thumbnail
PERSIST-BEFORE-RISK: if nothing was saved and an upload, action or editor step follows → write to the recovery
   folder first (X2); the task records Persisted(path) before any risky step job is requested
File jobs: actions → copy file/path/folder → show in folder → QR scan → analyze image
Upload: policy (DisableUpload, large file, multi-upload → AwaitingUser{Confirm}) → before-upload window →
   uploader filters → destination → Uploading{progress cell} → retry up to MaxUploadFailRetry
After upload: URL regex → force HTTPS → shorten → share → copy (ClipboardContentFormat) → open → QR
Complete: history row (effect), recent task, toast, sound, delete-file rule (X1: only after every upload succeeded)
   → Completed | Failed{error kind} | Stopped
```

`tasks.answer{task, decision}` is the only way an `AwaitingUser` state continues. The UI draws the dialog because the
slice says so; the CLI answers from flags; the test channel answers through the UI (E2E) or directly (`engine.execute`).

### 9.6 Upload with OAuth (first use)

`upload.authorize{destination}` → build authorize URL with PKCE (`libs/http-codec`) → effect: start
`OAuthRedirectReceiver` and open the browser → callback arrives in the inbox → `upload.oauthCallback{state, code}` →
Io job: token exchange → `upload.tokenReceived` → effect: `SecureStore.set` → account info shown. Refresh happens in
the upload job before the request; `AuthError` surfaces a "Reconnect" toast action.

### 9.7 Screen recording

`recording.start{kind}` → region (overlay session in record mode) → optional countdown (scheduler) → Io job: build
argv (`libs/ffmpeg` `ArgumentBuilder`, sources per OS as data) → `ProcessRunner.spawn` → progress cell parsed from
`-progress pipe:1` → recorder bar shows timer / pause / stop / abort → stop → GIF two-pass if needed → emit
`FileCaptured{path}` → `tasks.startFile`. Abort deletes the partial output only on abort, after confirmation when
`ScreenRecordAskConfirmationOnAbort`.

### 9.8 Scrolling capture

Select window → capture first frame → loop in one Io job: `InputSynthesizer.scroll` → wait → capture → compare
(`libs/stitching`) → progress cell → stop on no change, max count or user stop → Cpu job stitch → `ImageCaptured`.

### 9.9 Editor

`editor.open{source}` creates a document with `EditorState` (`libs/editor-core` state machine). Pointer intents
(`editor.pointer{kind, pos}`) are fast commands; rendering is **not** a command: the editor UI asks
`libs/annotations` + `libs/raster` to render dirty layers into cached textures on the CPU pool (keyed by layer
version), and egui only draws textures. "Done" flattens on the CPU pool and emits `EditorClosed{result}`.

### 9.10 Settings change

Settings page → `settings.set{path, value}` → validate against the schema (`libs/config`) → write the slice →
effect `PersistSettings` (debounced, atomic, per-save backup + weekly backup) → `SettingsChanged{section}` →
subscribers react (hotkeys re-register, capture refreshes options).

### 9.11 Error reaches the user

`Ui`/`Shortcut`/`Hotkey`/`Launch` failures → dispatcher returns a message key → shell toast/notification area (one
place) → full detail in the log (redacted). Job failures → the completion command records a notify effect or sets
`Failed` on the task. `Cli`/`Control` → error returned to the caller.

### 9.12 Quit and OS session end

`app.quit` → policy: running tasks or unsaved editor sessions → `NeedsForce` → shell prompt → stop accepting intents
→ cancel jobs → flush effects (bounded wait) → persist settings → unregister hotkeys → remove the single-instance
lock → exit. OS session end runs the same with `force: true` and a shorter bound (flow 01).

### 9.13 Import of an existing install

`settings.importInstall{folder, kind: Original | Ts}` → Io job reads the three Contract files, `History.db` /
`.json` / `.xml`, `ImageEffects/`, backups; DPAPI fields on Windows; `$TS` secrets (`Secrets.json`, Electron
`safeStorage`) through the `SecureStore` import path decided in plan decision RD11 → validated → secrets moved to
`SecureStore` → report window lists skipped keys and secrets needing re-entry.

### 9.14 Real-app test via the control channel

The test runner starts the e2e build with `SHAREX_CONTROL_PORT`, `SHAREX_CONTROL_TOKEN`, a temp personal folder and
the `SHAREX_E2E_*` fakes; it drives input (`ui.clickId "s-set-01.save"`), presses fake global hotkeys
(`platform.fake.hotkey`), polls `state.inspect` / `ui.inspect` until settled, then verifies the **system**: files in
the temp folder, the fake clipboard, the mock upload server's received requests, the history DB.

### 9.15 Frame loop and idle

```
wake (OS input | inbox message | timer | repaint request | control request)
  → logic: inbox → commands; intents → commands; control requests
  → draw: shell + feature UIs for each visible viewport from one read view
  → anything animating (countdown, progress, recorder timer)? schedule the next frame (throttled)
  → else sleep (≈0 % CPU); hidden overlay viewports never repaint
```

---

## 10. Concurrency model

| Thread | Runs | Owns | Never |
|---|---|---|---|
| **UI thread** (winit event loop) | Frame loop, dispatcher, commands, event handlers, drawing, tray/hotkey callbacks that must live on the main thread (macOS, Windows) | Store, undo, intent queue, blob table | Block on I/O or long CPU |
| **CPU pool** | Encode, effects, crop, stitching, quantize, layer rendering | Inputs (`Arc`) | Touch the store |
| **I/O pool** (fixed threads, blocking calls) | Capture grabs, network, FFmpeg supervision, SQLite, file scans, OCR | Sockets, handles, child processes | Touch the store |
| **Platform event threads** | File watcher, single-instance listener, OAuth listener, X11/portal listeners | OS handles | Touch the store; they post to the inbox |
| **Control server thread** (e2e) | Accept and forward | Sockets | Touch the store or UI |

| Rule | Reason |
|---|---|
| One writer: the dispatcher on the UI thread | No locks on state, deterministic order |
| Jobs receive immutable inputs (`Arc`, cloned config snapshots) | No data races |
| Every cross-thread result returns as a command through the inbox | One write path |
| Progress uses atomic latest-value cells | No queue flooding |
| Background wake-ups are throttled (≤ 60 Hz, coalesced) | No repaint storms |
| No async runtime in L0–L3 (Proposed, RD4): jobs are blocking functions with a `CancelToken`; network clients that need async keep their runtime inside `crates/platform` | Simple, testable job code |

---

## 11. Error model

| Kind | Meaning | Who handles |
|---|---|---|
| `Unknown` | No such command id | Caller |
| `InvalidParams` | Params don't match | Caller |
| `Forbidden` | Origin or system policy refuses | Caller; UI shows the reason |
| `NeedsForce` | Destructive with running tasks / unsaved sessions | UI asks; CLI/control pass `force` |
| `NoDocument` | Target editor session missing | Caller |
| `Disabled(reason)` | Precondition not met | UI greys out |
| `Failed(key, detail)` | Behaviour failed (capture, upload, FFmpeg, permission) | Central notification for UI origins; logs |
| `Internal` | Panic caught | Logged with context; generic message; state rolled back |

Libraries use their own `thiserror` enums (`UploadError { destination, http_status, excerpt }`, `FfmpegError
{ exit_code, stderr_tail }`, `CaptureError`, `PermissionError { kind }`, `ValidationError`, `StorageError`,
`AuthError`, `QuotaError`, `RateLimitError`, `CancelledError`, `UnsupportedOnPlatform { feature }`, `ImportError`).
Features map them to `Failed(key, detail)` through one `describe_error` per feature. Cancellation is not an error
(Esc in the overlay, stopping a task). Upload errors are collected per task (original `UploaderErrorManager`) and
shown in the task's error window, never with secrets.

---

## 12. Policy and security

| Area | Rule |
|---|---|
| Central policy | Origin rules, force, target validation and system policies live in the dispatcher's policy step only |
| Never lose a capture (convention §11.4) | Persist-before-risk, delete-file-last, no silent overwrite (`FileExistAction`), uploads never delete the only copy — enforced in `tasks` and covered by invariant I16 |
| Untrusted input | Files, params, upload responses, control messages: validated, size-limited (named limits), depth-limited; checked arithmetic on sizes and offsets |
| `.sxcu` / `.sxie` / `.sxb` from the internet | Validated; zip path-traversal guard; `.sxcu` can never run programs; import shows the destination host and request URL before enabling |
| External programs (actions) | argv arrays only (`std::process::Command::args`), never `sh -c` / `cmd /C`; tokens expand into whole arguments; option-looking values rejected where a path is expected |
| OAuth loopback | 127.0.0.1 only, random port, `state` check, PKCE, single use |
| Native messaging | Manifest restricts allowed origins; message schema; only upload/shorten intents |
| FTPS / SFTP | Trust on first use, pinned per account; a change asks the user (X9) |
| Control channel | e2e build only; localhost; per-run token; first message must authenticate; idle and line limits |
| Secrets | Only in `SecureStore`; fetched by the job that needs them and dropped after use; never in slices, `state.inspect`, logs, settings JSON or `.sxb` (unless the user opts in and sets a password, X3) |
| Logging | Command ids, origins, timings at info; no image/clipboard/OCR/AI content, no full paths, no window titles, no tokens (§15) |
| File writes | Atomic (temp + rename) for settings, history exports, captures |
| Privileges | User privileges only; macOS permissions through `PermissionInspector` onboarding; signed builds so TCC grants survive updates (issue 004) |

---

## 13. Persistence and compatibility contracts

ShareX's persisted files are **Contracts** of the original, so `settings` does not use per-feature versioned
sections (template deviation **T3**). The rules of the template still hold: every file has a version marker, readers
accept every known version, writers emit the current one, unknown fields are preserved, writes are atomic.

| Contract | Version marker | Owner | Library | Fixtures |
|---|---|---|---|---|
| `ApplicationConfig.json` | `ApplicationVersion` (+ `RebuildVersion`, D17) | `settings` | `libs/config` | `fixtures/settings/` |
| `HotkeysConfig.json` | `ApplicationVersion` | `settings` (`workflows` reads the shared view) | `libs/config` | `fixtures/workflows/` |
| `UploadersConfig.json` (+ machine-specific name) | `ApplicationVersion` | `settings` (`upload` reads the shared view) | `libs/config` | `fixtures/uploaders-config/` |
| ShareX JSON conventions (enum strings with raw fallback, `$type`, DPAPI fields, `null`s) | — | — | `libs/sharex-json` | `fixtures/json/` |
| `.sxb` backup | zip entries | `settings` | `libs/zip-safe` + `libs/config` | `fixtures/backup/` |
| `.sxcu` | `Version` | `upload` | `libs/sxcu` | `fixtures/sxcu/` (+ public corpus) |
| `.sxie` / legacy presets | — | `effects` | `libs/effects` | `fixtures/effects/`, `fixtures/golden/` |
| History (`History.db`, `.json`, `.xml`) | schema | `history` | `libs/history-format` + `HistoryDb` | `fixtures/history/` |
| Job names, flags, name-pattern / upload-info / action / colour tokens | — | — | `crates/contracts`, `libs/name-pattern`, `libs/tokens` | unit tests |
| Original command-line flags, native messaging message | flag set | `jobs`, `integration` | `libs/cli-args`, `libs/native-message` | unit tests |
| `$TS` additions: `Secrets.json` (Electron `safeStorage`), recent-tasks file, window bounds | — | `settings`, `recent`, shell | decided by RD11 / R4 cards | `fixtures/ts-install/` |
| Translations | `.resx` → `.ftl` | `i18n` contribution | `xtask i18n-import` | import tests |

**Rust codec rule (Proposed, ADR 0005):** every Contract object is a typed `serde` struct with
`#[serde(flatten)] extra: serde_json::Map` so unknown keys survive; enums are `KnownOrRaw<T>` (known variant or the
raw string written back unchanged); `null` is read as `None` and written back as `null` only where the original
writes it. Round-trip tests (read → write → read, byte-compare where the original is stable) run on every fixture.

| Data | Location |
|---|---|
| Personal folder | `Documents/ShareX` (Contract default), portable `<exe>/ShareX`, custom (`PersonalPath.cfg`, policy) |
| Screenshots | `<personal>/Screenshots/<%y-%mo>` (Contract pattern) or custom |
| Backups | `<personal>/Backup` (per-save + weekly) |
| Logs | `<personal>/Logs` (rotating, size-capped) |
| Effects presets, models, OCR packs | `<personal>/ImageEffects`, `Models`, `Tesseract` (or as `$TS` placed them; R4 card decides with an ADR) |
| FFmpeg | app data dir (downloaded on demand with checksum, D14) or custom path |
| Recovery | `<personal>/Recovery` (persist-before-risk files, listed at start-up) |

---

## 14. Shared features and contribution points

### 14.1 Classification

| Kind | Has state/UI? | Lives in | ShareX examples |
|---|---|---|---|
| Kernel mechanism | No | Kernel | Dispatch, undo, jobs, scheduler, inbox, events, effects, policy, i18n, persistence helpers |
| Platform service | No | Platform | Capture, hotkeys, clipboard, keychain, network clients |
| Core feature | Yes | `features/core` | `settings`, `notifications`, `recent`, `recovery`, `logs` (debug log window), `appearance` (theme, language), `permissions` |
| UI kit | Visual only | UI layer | Tokens, widgets, icons, fonts |
| Contract type | No | Contracts | Event types, job ids, shared slice types, contribution types |

There is no general "common" crate. Code used by one feature stays in it.

### 14.2 Contribution points

| Point | Mechanism owner | Feature contributes | Result |
|---|---|---|---|
| Commands | Kernel registry | Commands + metadata | Menus, tray, palette, shortcuts, CLI, control channel |
| **Job table** | `jobs` feature (contracts type `JobHandler`) | "Job `X` is run by command `y`" for each of the 81 jobs | Hotkeys, tray, main menu, actions toolbar, CLI flags all resolve jobs in one place |
| Menus / tray / actions toolbar | Shell | Metadata only (category, icon key) | Menus generated from the job catalog and capabilities (`$TS features/app-menu`) |
| Settings pages | `settings` UI | Page + the config paths it edits | One settings window per kind (application, task, hotkeys, destinations) with search |
| Strings | Kernel i18n | `i18n/<lang>.ftl` per feature | Missing keys fail CI |
| File types | `integration` | Extension + import handler command | `.sxcu`, `.sxie`, `.sxb`, images for "Upload with ShareX" |
| Toast actions | `notifications` | Action id → command (the 12 `ToastClickAction`s) | Consistent toasts |
| Progress | Shell | Progress cells | One progress UI (task list, recorder bar, taskbar) |
| Capabilities needed | Shell / `jobs` | `PlatformFeature`s per command | Hidden / disabled rules applied centrally |
| Viewports | Shell | Window declarations (§7.10) | One window registry (bounds remembered per id) |

### 14.3 Rules

Mechanism owners store contributions by contribution type, never by feature name; contributions register at install
time only; duplicate ids, shortcuts, job handlers or keys fail at start-up; core features install before domain
features.

---

## 15. Observability

| Signal | Source | Content |
|---|---|---|
| Command log | Dispatcher | id, origin, target, duration, outcome |
| Job / effect log | Runner | key, kind, duration, outcome, cancelled |
| Task timeline | `tasks` | step names, durations, error kinds (no paths, no URLs with secrets) |
| Frame metrics | Shell | frame time, repaint reason, idle state, open viewports |
| Slow-command warning | Dispatcher | commands over budget (debug builds) |
| Perf marks | `SHAREX_PERF=1` (all builds, off by default) | start-up phases, capture timings (the `$TS perf-trace` equivalent) |
| Debug log window | `logs` core feature | ring buffer of redacted log lines (original `DebugLogWindow`) |
| Crash log | Panic hook | command/job id, version, OS; no content; "Report issue" link (D13) |

Logging uses `tracing`; one redacting layer runs before every sink and keeps only allow-listed fields
(convention §13).

---

## 16. Performance architecture

| Concern | Answer |
|---|---|
| Idle cost | egui reactive repaint; hidden viewports never draw; no timers when nothing is scheduled |
| Hotkey → overlay | Overlay viewports created at start, hidden; frames uploaded as textures; window detection data fetched in the same grab job |
| Capture → clipboard | Crop and PNG encode on the CPU pool (Linux and Windows: the pixels go to the clipboard library, no PNG before it); clipboard write as an effect; no copy of full frames (blobs are `Arc`) |
| Editor | Layered render cache: base image, finished annotations, active annotation; only the dirty rectangle re-renders; shadows/blur cached per annotation version (lessons of `$TS` issue 001) |
| Large lists | Task list, history and image history draw only visible rows/tiles; thumbnails decoded by key, latest wins |
| Memory over long runs | Blobs released when unreferenced; thumbnail cache bounded (named limit); overlay textures dropped after `OVERLAY_RELEASE_MS` idle (lesson of issue 005) |
| Studio seeking | Decoded pictures are kept up to 64 MiB per video (`CACHE_BYTES`), the one not used for the longest time leaves first |
| Start-up | Only core features work at start; history DB, update check, file types and cleanup are jobs or timers |

**Budgets (plan v6 §1.2, confirmed by decision D2 of that plan; enforced by `cargo xtask resource --check` against `xtask/budgets/resource.toml`).**
The old single line "idle memory after start < 80 MB" is replaced by one row per state and metric. S0 is the tray with no window,
S0′ the tray after a session, S1 the main window open. "Down" is the UI stack of ADR 0024. The `eframe` numbers are from before it was removed. Windows and Linux are
**not measured**: a gate that needs them says NOT VERIFIED (owner) in the card that owns it; the numbers below are macOS (Apple M1).

| ID | Metric | State | Hard gate | Goal | macOS, final release binary (C7-01, `loaded`) |
|---|---|---|---|---|---|
| T1a | physical footprint | S0, +30 s to +5 min | ≤ 40 MB | < 30 MB | not measured by C7-01; `own` 25.9 to 26.2 MB (K7-09, one reading), `eframe` 36 to 41 MB (K7-06) |
| T1b | footprint at +5 s | S0 | ≤ 60 MB | ≤ 40 MB | not measured by C7-01 |
| T1c | footprint after the session | S0′ | ≤ S0 + 3 MB | ≤ S0 + 1 MB | not measured by C7-01; `own` +15 MB after the first window (K7-09) |
| T1d | footprint, main window open | S1, 1× / Retina | ≤ 55 / 70 MB | ≤ 45 / 60 MB | not measured by C7-01 |
| T1e | growth over 50 window cycles | Down ↔ Up | ≤ +2 MB | 0 | e2e build: ≤ +2 MiB (I7-01); release not measured |
| T2a | CPU time over 5 min | S0 | ≤ 0.05 % | ≤ 0.01 % | not measured by C7-01 |
| T2b | interrupt wake-ups per second | S0, real launch | ≤ 1 | ≤ 0.2 | not measured by C7-01 |
| T2c | egui frames in 5 s | S1, no input | 0 | 0 | e2e `idle_frames` (U7-05) |
| T2d | threads | S0 | ≤ 12 | ≤ 9 | not measured by C7-01 |
| T3a | start → tray ready | `-silent` | ≤ 200 ms | ≤ 120 ms | 221 to 231 ms (**fails**, loaded) |
| T3b | start → main window first frame | windowed start | ≤ 300 ms | ≤ 200 ms | 251 to 261 ms |
| T3c | idle → active, UI Down | second launch | ≤ 200 ms | ≤ 150 ms | 29 to 53 ms |
| T3d | idle → active, UI Up (linger) | second launch | ≤ 100 ms | ≤ 50 ms | not measured by C7-01 |
| T3e | hotkey → overlay first frame | 2 displays | ≤ 150 ms | ≤ 100 ms | 89 to 103 ms |
| T3f | start CPU, to +5 s | `-silent` | ≤ 0.30 s | ≤ 0.15 s | 0.18 to 0.29 s |
| T4a | stripped binary | – | ≤ 38 MB | ≤ 30 MB | 42.55 MB (**fails**) |
| T4b | compressed binary | – | ≤ 17 MB gzip / ≤ 11 MB xz | ≤ 14 / ≤ 9 MB | 21.55 / 14.86 MB (**fails**) |
| T4c | `.app` on disk | – | ≤ binary + 2 MB | – | needs the packaging card (R9-11) |
| T4d | no size regression | CI | ratchet | – | ok |

The source of the macOS column is `docs/review/2026-12-23_2152_app-resource-final-release-macos.md`; the gates that are not measured there are
listed with their commands. Budgets that are not resource gates keep their rows:

| Metric | `$TS` v1.1.0 measured | Rust target |
|---|---|---|
| Start → tray ready (Windows) | ~1 s to main window (issue 002) | < 400 ms (NOT VERIFIED: no Windows run yet; T3a is the macOS gate) |
| Memory 5 min after a 4K heavy session | ~1 GB before fix, ~440 MB after | < idle + 30 MB |
| 4K region → clipboard | < 500 ms target | < 300 ms |
| Editor pointer move, 4K, 50 annotations | 7–332 ms before fix | < 8 ms |
| Peak memory of a 100 MiB upload | not measured; Rust before PLAN-001: 519 MiB (Linux), 505 MiB (macOS) | ≤ 260 MiB (`scripts/measure/upload-peak.py`) |
| Installer size | Electron + Chromium | < 40 MB (FFmpeg downloaded separately) |

**Resource budgets in CI (plan v6 card X1).** `xtask/budgets/resource.toml` has one row per gate of plan v6 §1.2, and each row carries a `scope`. The `resource` job of `.github/workflows/bench.yml` runs on a pull request that touches `crates/**` or `apps/**`, builds the release binary, runs the `size` and `idle-real` scenarios and then `cargo xtask resource --check --scope ci`. Only the rows of scope `ci` (footprints, wake-ups, frames, threads and the size ratchet `T4d`: numbers that do not depend on the speed of the machine) can fail the job; the three absolute size rows (`T4a`, `T4b-gzip`, `T4b-xz`) are `local` by the owner's decision of 2026-12-19, so that a binary that is still above its target does not turn every pull request red, and the size guard of the job is the ratchet, which is inactive until a person sets it; the rows of scope `local` (latency, CPU share, CPU time) only warn there and are judged by `cargo xtask resource --check` on the owner's machine, which enforces every row. A budget changes only in a commit that says why; the size ratchet moves down only (`--update-ratchet`, run by a person after accepting a build). **Quiet environment only (row N-27, owner answer S5 of 2026-12-19).** Every `cargo xtask resource` scenario except `size` (which reads a file) first reads `top` for 3 s and counts only when no other process uses more than 5 % of a CPU; otherwise it measures nothing, writes no results file, prints `NOT VERIFIED` with the busy processes and the command to run in a quiet environment, and exits with code 3 (a pass is 0, a broken gate is 1). The check runs once, before the first run of the scenario. A row without a measurement prints `skip … not measured` in `--check`.

---

## 17. Testability seams

| Seam | Enables |
|---|---|
| Dispatcher is the only entry point | Behaviour tests run commands directly, no window |
| Platform traits with recording fakes | Assertions on files written, clipboard, launches, sounds, hotkey registrations |
| Feature isolation | A test kernel installs one feature plus required core features |
| Deterministic install order and FIFO queue; fake clock and scheduler | Reproducible event chains and timers |
| Read view and `state.inspect` | State assertions without internals |
| AccessKit UI tree | E2E finds widgets by role/label/id; ids = lowercase S-IDs + control names |
| Control channel + `platform.fake.*` | Real binary, real rendering, scripted OS events |
| Settled signal | Wait for "no intents, no jobs, no timers due, no repaint" instead of sleeping |
| Test-mode determinism | Animations off, fixed scale, bundled fonts, fake clock |
| **Traceability** | Every test carries `Covers:` tags (`[F-…]`, `[FS-…]`, `[S-…]`); `cargo xtask trace` enforces the coverage contract of [`testing.md`](testing.md) |

---

## 18. Build variants

| Variant | Contains | Excludes |
|---|---|---|
| Desktop release (`sharex`) | Kernel, features, UI, native platform | Control channel, fakes, test hooks |
| Desktop e2e (`sharex` with `--features e2e`) | Release + control channel + fakes selectable by `SHAREX_E2E_*` + test determinism | — |
| CLI (`sharex-cli`) | Kernel, features without `ui`, native platform without UI traits | egui, shell, control channel |
| Native host (`sharex-native-host`) | Framing + single-instance client | Kernel, UI |
| Test kernel | Kernel, selected features, fake platform | UI, native platform |

The behaviour code is identical in all variants; only composition differs.

Perf marks (decision D1 of plan v6, §15) are compiled into every variant and stay off unless `SHAREX_PERF=1`: there is no separate `perf` variant.

---

## 19. Architecture decisions

### 19.1 Inherited from the template (accepted)

D1 single process, native UI · D2 command for every action · D3 one dispatcher pipeline · D4 feature modules with
owned slices · D5 contribution points · D6 effects after commit · D7 job results as commands · D8 events only after
commit · D9 intents between frames · D10 single writer on the UI thread · D11 structurally shared data (blobs) · D12
multi-document store (used for editor sessions) · D13 dialogs only in the UI · D14 feature-gated control channel ·
D15 env vars only in test builds · D16 single instance **required** for ShareX (argument forwarding).

### 19.2 Template deviations for ShareX (ADR 0002 records them)

| # | Deviation | Why |
|---|---|---|
| T1 | Extra origins `Hotkey`, `Launch`, `NativeMessage`, `Watch`, `Timer` | ShareX is driven by OS events, not only by the user in a window; policy differs per source |
| T2 | Documents are editor sessions; tasks are rows of an app slice | Tasks have no undo and run concurrently |
| T3 | Settings persist as the original Contract files, not per-feature sections | Lossless import/export with the original (D10) |
| T4 | Interactive pipeline steps are task states (`AwaitingUser`), answered by `tasks.answer` | Commands may not open dialogs; the pipeline must still ask |
| T5 | Kernel **inbox** for platform event sources; kernel **scheduler** for timers | Hotkeys, watchers, OAuth callbacks, second instance, auto capture, update check |
| T6 | Kernel **blob** table | Large images must not be copied into slices or snapshots |
| T7 | Extra binaries `sharex-cli` and `sharex-native-host`; FFmpeg as a child process | Browser-launched host; CLI parity with `$TS`; FFmpeg is the recorder (ADR 0009 of `$TS`) |
| T8 | Overlay viewports pre-created and hidden | Hotkey → overlay budget |

### 19.3 Stack decisions (Proposed; the plan's RD-entries, spikes and ADRs confirm them)

`SD` ids are local to this table. The plan's decision ids (`RD1`–`RD17`, [`plan/README.md`](plan/README.md) §1) are a
different list; the second column maps them.

| # | Plan id / ADR | Decision | Rationale | Rejected alternative |
|---|---|---|---|---|
| SD1 | RD2 / ADR 0004, 0024 | UI: `egui` (wgpu renderer), own frame loop, multi-viewport | Template stack; immediate mode fits "draw from state"; AccessKit built in | Tauri/webview (keeps a browser), Slint, iced |
| SD2 | RD3 / ADR 0006 | Raster: **`skia-safe`** for effects, annotations and text (spike RS2 decides vs `tiny-skia`) | Same Skia engine as the original (SkiaSharp) and `$TS` (CanvasKit), so `$TS` goldens stay valid | Re-deriving 283 effects on a different rasterizer |
| SD3 | RD4 / ADR 0007 | No async runtime in L0–L3; blocking I/O pool | Simple job code; cancellation by token | tokio across the kernel |
| SD4 | — / ADR 0008 | Capture per OS: Windows DXGI/WGC + GDI fallback, macOS ScreenCaptureKit/CoreGraphics, X11 XShm, Wayland portal (spike RS1; `xcap` evaluated) | Latency and mixed-DPI correctness | One generic crate without per-OS control |
| SD5 | — / R0-02 `docs/dependencies.md` | OS glue: `global-hotkey`, `tray-icon`/`muda`, `arboard` (+ native file lists), `keyring`, `rfd`, `notify`, `rusqlite` (bundled), `zip`, `quick-xml`, `image`/`png`/`jpeg-encoder`/`webp` codecs, `fluent` | Mature, cross-platform, licence-compatible with GPL-3.0 | Writing every binding by hand |
| SD6 | RD5 / ADR 0002 | `objc2` / `windows` crates replace the Swift and PowerShell/C# helpers | No helper processes, no start-up compile (lesson DP-3) | Keeping helper executables |

---

## 20. Invariants

| # | Invariant |
|---|---|
| I1 | Every store change happens inside a command executed by the dispatcher |
| I2 | A failed or panicking command leaves state, blobs, effects, events, jobs, timers and queue unchanged |
| I3 | Every entry point (UI, hotkey, tray, launch, native message, watcher, timer, CLI, control, jobs, events) goes through the same pipeline and policy |
| I4 | No feature references another feature; core features reference no domain feature |
| I5 | L0–L3 build and run without any UI or windowing crate |
| I6 | No command performs I/O, blocks, or opens a window |
| I7 | No state changes during the draw phase |
| I8 | Events are delivered only for committed commands, in deterministic order |
| I9 | Every job ends with exactly one completion or a cancellation; outdated completions are discarded |
| I10 | Every persisted structure has a version marker and keeps unknown fields |
| I11 | Every user-facing action has a command id, metadata and an accessible UI element |
| I12 | Duplicate command ids, job handlers, shortcuts or contribution keys fail at start-up |
| I13 | An idle application performs no repaint and uses ≈ 0 % CPU |
| I14 | Release builds contain no control channel, fakes or test hooks |
| I15 | No user content (images, clipboard, OCR/AI text, window titles, full paths) and no secret appears in logs |
| I16 | **No upload, action or editor step of a task is requested before the task's image or file is persisted** |
| I17 | A file is deleted by the delete-file rule only after every requested upload succeeded |
| I18 | Secrets exist only in `SecureStore` and in the memory of the job using them |

---

## 21. Glossary

| Term | Meaning |
|---|---|
| Original | ShareX 21 at `$ORIG` (`6f1119d1:docs/reseach/shareX_old/`, upstream HEAD `f9607b8f8f`) |
| `$TS` | The TypeScript/Electron rebuild on `main` at `6f1119d1` (v1.1.0) |
| Job | One of the 81 `HotkeyType` actions |
| Workflow | A job + hotkey + its own task settings (original `HotkeySettings`) |
| Task | One run of the pipeline (original `WorkerTask`), a row in the `tasks` slice |
| Editor session | A document: one open image editor with its undo history |
| Command / Dispatcher / Pipeline / Origin / Slice / Store / Version / Intent / Effect / Job / Event | As defined in §7 (Rust shape in §7.0) |
| Inbox | Channel through which platform events and completions become commands |
| Blob | Large immutable data referenced by id |
| Capability | `PlatformFeature` → `Full / Partial / None` |
| Contract | A format or behaviour fixed by the original that must be read and written identically |
| F-ID / FS-ID / S-ID | Function (inventory), flow scenario (`docs/flow`), screen (`docs/design`) ids |
| Settled | No queued intents, no running jobs, no due timers, no pending repaint |

---

## Appendix A. Project structure

### A.1 Top level

```
shareX/  (branch rust_migrate)
├─ Cargo.toml  rust-toolchain.toml  clippy.toml  rustfmt.toml  deny.toml  .cargo/config.toml
├─ CLAUDE.md  AGENTS.md  LICENSE (GPL-3.0)  NOTICE
├─ crates/      contracts · platform · kernel · ui-kit · shell-core · shell · ui-host · control · e2e-client · test-support
├─ libs/        pure capability libraries (A.5)
├─ features/    catalog · core/* · domain/* (A.7)
├─ apps/        desktop · cli · native-host
├─ assets/      fonts · icons (from docs/design/v2/icons) · sounds · app-icon · emoji · cursors
├─ fixtures/    settings · workflows · uploaders-config · json · backup · sxcu · effects · golden · history ·
│               http · ffmpeg · display-layouts · ts-install · documents (malformed inputs)
├─ packaging/   windows · macos · linux
├─ xtask/       layers · boundaries · contracts · duplicates · i18n · i18n-import · comments · ui-rule · trace ·
│               status · port-count · gen-config · gen-theme · fixtures · orig-check · e2e · budget · deny · ci
├─ fuzz/        cargo-fuzz targets for hostile-input parsers
├─ spikes/      throwaway R0 spike crates, outside the workspace (A.11)
├─ docs/        (this documentation)
└─ .github/workflows/  ci.yml · e2e.yml · release.yml
```

### A.2 Building block → location

| Block | Layer | Location |
|---|---|---|
| Contracts | L0 | `crates/contracts/` (`sx-contracts`) |
| Platform traits + native + fakes | L1 | `crates/platform/` (`sx-platform`) |
| Capability libraries | L1 | `libs/<name>/` (`sx-<name>`) |
| Kernel | L2 | `crates/kernel/` (`sx-kernel`) |
| Core / domain features | L3 (+ `ui` module L4) | `features/core/<name>/`, `features/domain/<name>/` (`sx-feature-<name>`) |
| Feature list | L3/L4 | `features/catalog/` |
| UI kit / Shell | L4 | `crates/ui-kit/`, `crates/shell/` |
| Shell core (no UI toolkit) | L3 | `crates/shell-core/` (`sx-shell-core`) |
| Control channel / e2e client | L4 / test | `crates/control/`, `crates/e2e-client/` |
| Test support (fixtures, image compare, mock servers) | dev-only | `crates/test-support/` |
| Apps | L5 | `apps/desktop/` (`sharex`), `apps/cli/` (`sharex-cli`), `apps/native-host/` (`sharex-native-host`) |

### A.3 `crates/contracts/`

```
src/ lib.rs · ids.rs (TaskId, BlobId, DocumentId, WorkflowId, DestinationId, JobKey)
     origin.rs · os.rs (Os, OsVersion) · capabilities.rs (PlatformFeature, Capability)
     jobs.rs (JobKind: the 81 HotkeyType names, category, icon key — Contract)
     flags.rs (AfterCaptureTasks 22, AfterUploadTasks 6, ToastClickAction, FileExistAction, …)
     events/ (capture.rs, tasks.rs, settings.rs, editor.rs, recording.rs, history.rs, app.rs)
     shared/ (app_config_view.rs, uploaders_config_view.rs, task_list.rs, hotkey_status.rs, capabilities.rs)
     contrib/ (job_handler.rs, settings_page.rs, file_type.rs, toast_action.rs, viewport.rs, help.rs)
```

### A.4 `crates/platform/`

```
src/ lib.rs (Platform bundle) · one file per trait group (§7.11): fs.rs, displays.rs, capture.rs, windows.rs,
     input.rs, clipboard.rs, launcher.rs, process.rs, tray.rs, dialogs.rs, sound.rs, print.rs, integration.rs,
     policy.rs, permissions.rs, single_instance.rs, updater.rs, net.rs, secure_store.rs, history_db.rs, media.rs,
     ocr.rs, ml.rs, time.rs
     native/ common/ · windows/ · macos/ · linux/ (x11/, wayland/)
     fake/   memory_fs.rs · fixture_capturer.rs (display-layout PNG + JSON) · scripted_windows.rs ·
             recorder.rs (clipboard, launcher, sounds, tray, hotkeys) · replay_http.rs (recorded exchanges) ·
             fake_process.rs (scripted FFmpeg) · memory_secure_store.rs · memory_history_db.rs · fake_clock.rs
tests/contract/  one contract suite per trait, run against the fake and the native implementation
```

### A.5 `libs/`

| Library | Ports (`$TS` path under `packages/core/src/`) | Pure? |
|---|---|---|
| `geometry` | `domain/models` geometry, coordinate spaces | yes |
| `sharex-json` | `formats/sharex-json` | yes |
| `config` | `features/settings`, `features/workflows`, uploaders `config`, `domain/models` settings types | yes |
| `name-pattern` | `formats/name-pattern`, `features/naming` | yes |
| `tokens` | `formats/tokens` (upload-info, action, colour) | yes |
| `zip-safe` | `formats/zip`, `formats/sxie`, `.sxb` parts | yes |
| `http-codec` | `formats/http`, `formats/crypto`, `formats/encoding`, `features/oauth` | yes |
| `sxcu` | `features/custom-uploader` | yes |
| `uploaders` | `features/uploaders` (registry, destinations, filters, validation) | yes (requests/responses as data) |
| `history-format` | `formats/history`, `features/history` | yes |
| `ffmpeg` | `formats/ffmpeg`, `features/recording` argv parts | yes |
| `metadata` | `formats/metadata` | yes |
| `raster` | `interfaces/raster.ts` + `@sharex/canvaskit` | yes (CPU) |
| `codecs` | `formats/image` (GIF, quantizers, BMP/ICO/TIFF, prepare/encode) | yes |
| `effects` | `features/image-effects` (232 + 51 legacy, presets, `.sxie`) | yes |
| `annotations` | `features/editor/annotations`, `features/editor/render` | yes |
| `editor-core` | `features/editor` (core, tools, handles, history, image operations) | yes |
| `beautify` | `features/beautifier`, `features/watermark`, `features/thumbnails`, `features/studio` (backgrounds) | yes |
| `capture-math` | `features/capture`, `features/pin`, `features/imaging` | yes |
| `stitching` | `features/scrolling-capture` | yes |
| `pipeline-plan` | `features/pipeline`, `features/task-actions`, `features/jobs` | yes |
| `recording-model` | `features/recording` (state machine, option model) | yes |
| `cursor-telemetry` | `features/recording` (telemetry of Studio recordings), `features/studio`, `libs/studio-model` | yes |
| `studio-model` | `features/studio` (project, timeline, session), `features/recording` (session manifest) | yes |
| `studio-motion` | `libs/studio-scene`, `features/studio` | yes |
| `studio-scene` | `features/studio` (preview and export) | yes |
| `tools-image` | `features/tools/{image,image-comparer,icon-converter,background-removal}` | yes |
| `tools-data` | `features/tools/{hash,indexer,qr,color-picker,analyze-image,gif-*,video-*,network-monitor,monitor-test,ruler,mouse-highlighter}` | yes |
| `cli-args`, `native-message` | `features/cli`, `features/native-messaging` | yes |
| `hotkeys-model` | `features/hotkeys` (key model, per-OS defaults, conflicts) | yes |
| `settings-model` | `features/settings`, `features/workflows` (the page model of the settings windows) | yes |
| `menu-model` | `features/app-menu`, `features/tools/actions-toolbar` | yes |
| `color` | `features/color` | yes |

### A.6 `crates/kernel/`

```
src/ lib.rs          public API re-exports (Feature, Installer, Command, Ctx, CommandRequest, JobSpec, Effect, …)
     builder.rs      KernelBuilder: features in catalog order, dependency/cycle/duplicate checks (R1-03)
     feature.rs      Feature trait, FeatureKind, Installer (R1-03)
     command/        Command trait, CommandMeta, erased entry for JSON dispatch, registry, CommandError (R1-03)
     store/          slice registry, copy-on-write transaction, documents, ReadView (R1-04)
     blobs.rs        blob table with ref counts (R1-04, T6)
     dispatcher/     the 15 steps of §9.3, policy, follow-up queue, panic guard (R1-05)
     effects.rs      effect queue run after commit (R1-06)
     jobs/           CPU pool, I/O pool (one `WorkerPool`: starts empty, a thread per waiting task up to `max`, idle ones end after 30 s), keys, generations, progress cells (R1-06)
     inbox.rs        MPSC inbox + waker (R1-06, T5)
     scheduler.rs    keyed timers, fake-clock aware (R1-06, T5)
     events.rs       event bus, install-order delivery, chain-depth limit (R1-07)
     undo.rs         per-document undo with coalescing and caps (R1-07)
     contributions.rs  contribution tables keyed by type (R1-07)
     i18n.rs · persist.rs · observe.rs   Fluent bundles, versioned/atomic persistence helpers, tracing + redaction (R1-08)
     testing/        TestKernel, settle(), dispatch_as(), robustness harness — cargo feature `testing` (R1-09)
```

### A.7 `features/`

```
features/
├─ catalog/                 all() / all_ui() in install order
├─ core/  settings · notifications · recent · recovery · logs · appearance · permissions
└─ domain/
   jobs · hotkeys · workflows · capture · tasks · upload · history · editor · effects · pin · viewer ·
   recording · scrolling · auto-capture · watch-folders · actions · tools-image · tools-video · tools-data ·
   tools-screen · remote-storage · integration · update · main-window · tray · actions-toolbar · print · studio
```

Every feature crate has this shape: `lib.rs` (the `Feature` impl), `state.rs` (slices), `commands/` (one file per
command group), `reactions.rs` (event handlers), `jobs.rs` (`JobSpec` builders), `contributions.rs`, `ui/` (cargo
feature `ui`), `i18n/*.ftl`, `tests/{commands,reactions,robustness,ui}.rs`. A feature with no state of its own may omit
`state.rs`; a file with nothing in it is not created.

### A.8 `crates/ui-kit/`, `crates/shell-core/` and `crates/shell/`

```
ui-kit/src/  lib.rs · theme/ (generated by xtask gen-theme: tokens.rs, light.rs, dark.rs — `// @generated`)
             widgets/ (button, text_field, number_field, select, checkbox, radio, switch, slider, progress, capsule,
                       color_input, dialog, tabs, list (virtualized), hint) · icons.rs · fonts.rs · a11y.rs (ids, roles)
shell-core/src/ lib.rs (ShellCore: frame logic with no UI toolkit; UiSide, UiRequest, UiEvent) · viewports.rs (window
             registry, kinds, bounds per id, lazy creation, idle release) · kinds.rs · intents.rs · menus.rs (rows generated
             from command metadata) · toasts.rs · progress.rs · prompts.rs (quit/unsaved, §9.12) · host.rs
shell/src/   lib.rs (Shell: the core plus egui drawing; app.rs role: ui_host::App, logic phase → draw phase → sleep) ·
             side.rs (what the core asks of egui) · menus.rs (shortcut keys) · windows.rs · prompts_view.rs ·
             areas_view.rs · tray_model.rs · determinism.rs (e2e)
```

### A.9 `crates/control/` and `crates/e2e-client/`

```
control/src/     lib.rs · server.rs (TCP thread, auth, line/idle limits) · bridge.rs (to the UI thread) ·
                 methods/ (engine, state, ui, platform_fake, app) — compiled only with cargo feature `e2e`
e2e-client/src/  lib.rs (App::launch, wait_until, click_id, press_hotkey, overlay, screenshot, assert_visual) ·
                 protocol.rs · fake_displays.rs · failure.rs; re-exports the test servers of crates/test-support
test-support/src/ fixtures.rs · settle.rs · images.rs · golden.rs ·
                 servers/ (mock_upload_server.rs, ftp_server.rs, sftp_server.rs) — usable by platform native
                 contract tests (R7-01) without depending on an L4 crate
```

### A.10 `apps/`

```
apps/desktop/src/  main.rs · compose.rs (§9.1 order) · config.rs (flags → AppIntent) · logging.rs · launch.rs ·
                   e2e_fakes.rs (cargo feature `e2e`: SHAREX_E2E_* → fakes)
apps/desktop/tests/e2e/  main.rs · support/ · <suite>/*.rs (lifecycle, hotkeys, capture, pipeline, shell, settings,
                   editor, upload, history, recording, scrolling, video_tools, tools, integration) · visual/<os>/ ·
                   E2E-REPORT.md
apps/desktop/benches/      start-up, idle, soak (R9-16)
apps/cli/src/      main.rs · compose.rs · output.rs (the only place allowed to print) · commands/<verb>.rs
apps/native-host/src/  main.rs (framing via libs/native-message, forward through SingleInstance client)
```

### A.11 `assets/`, `packaging/`, `xtask/`, `spikes/`

```
assets/     fonts/ (bundled subsets, ADR 0013) · icons/ (from docs/design/v2/icons) · sounds/ · app-icon/ · emoji/ ·
            cursors/ · stickers/ — each with a LICENSE/NOTICE row
packaging/  windows/ (installer config) · macos/ (Info.plist, entitlements, DMG) · linux/ (.desktop, metainfo,
            AppImage/deb) — ADR 0019
xtask/src/  main.rs (sub-command dispatch) · one file per check or tool of Appendix A.1; tests/fixtures/<check>/;
            layers.toml (crate → layer and the §5.4 table) · trace-exemptions.toml · comment-baseline.toml
spikes/     rs1-overlays … rs8-baseline: throwaway crates of R0-10..R0-17, outside the workspace `members`
            (own `[workspace]` table), exempt from xtask checks; deleted or frozen after the R0 gate
```

### A.12 Allowed dependencies per crate

| Crate | May depend on | Must not depend on |
|---|---|---|
| `contracts` | `serde`, `bitflags` | everything else |
| `platform` | contracts, `libs/geometry`, OS crates (`native/` only), network/DB crates | kernel, features, other libs, UI |
| `libs/*` | contracts, the libs of their §5.4 row, pure crates listed in `docs/dependencies.md` | kernel, features, platform, UI |
| `kernel` | contracts, platform (traits + `Platform` bundle), `fluent`, `tracing`, `serde_json` | features, libs, UI |
| `features/core/*` | contracts, kernel, libs, platform (traits only); with `ui`: shell, ui-kit, egui; dev: platform `fake`, test-support | domain features, other core features, platform `native` |
| `features/domain/*` | contracts, kernel, libs, platform (traits only); with `ui`: shell, ui-kit, egui; dev: platform `fake`, test-support | any other feature, platform `native` |
| `features/catalog` | every feature | — (wiring only) |
| `ui-kit` | contracts, egui | kernel, features |
| `shell` | contracts, kernel, ui-kit, platform (`Dialogs`, `Tray`), egui | features |
| `control` | contracts, kernel, shell | features |
| `test-support` | contracts, pure crates (`png`/`image` decode, `insta`, `proptest`, server crates) | kernel, features, libs, UI (libs dev-depend on it, so it must not depend back on them) |
| `e2e-client` | contracts, test-support, `serde_json` | everything in the app (it talks over TCP only) |
| `apps/desktop` | catalog (ui), kernel, shell, ui-kit, platform (native; fakes in `e2e`), control (`e2e`) | — |
| `apps/cli` | catalog (no ui), kernel, platform (native without UI traits) | shell, ui-kit, control, egui |
| `apps/native-host` | contracts, `libs/native-message`, platform (`SingleInstance` client) | kernel, features, UI |

"Platform (traits only)" means the crate uses `sx-platform` with its default features (traits, `Platform` bundle,
error types); the `native` and `fake` cargo features of `sx-platform` are enabled only by apps and by dev-dependencies.
`cargo xtask layers` checks the cargo features, not only the crate names.

### A.13 Naming

| Item | Convention | Example |
|---|---|---|
| Crate | `sx-<block>`, `sx-feature-<name>`, apps by binary name | `sx-kernel`, `sx-feature-capture`, `sharex-cli` |
| Command id | `<feature>.<verb>[Object]` (camelCase verb) | `capture.region`, `tasks.answer`, `upload.authorize` |
| Job name | original `HotkeyType`, unchanged | `RectangleRegion` |
| Completion command | `<feature>.<verb>ed` / `<feature>.<verb>Failed` | `tasks.persisted`, `settings.saveFailed` |
| Event type | past tense in contracts | `ImageCaptured` |
| UI element id | `<s-id>.<control>[.<index>]` | `s-set-01.save`, `s-shell-01.task-row.3` |
| String key | `<feature>-<name>` | `capture-region-hint` |

---

## Appendix B. Mapping from the TypeScript architecture

| `$TS` concept | Rust counterpart |
|---|---|
| `@sharex/core` `domain/`, `formats/`, `features/` (pure) | `crates/contracts` (types) + `libs/*` (logic) |
| `@sharex/core` `services/` + `stores/` + `wiring/` | `features/*` (commands, slices, jobs, reactions) |
| `@sharex/core` `interfaces/` | `crates/platform` traits |
| `@sharex/core/testing` fakes and contract suites | `crates/platform/src/fake` + `tests/contract`, `crates/test-support` |
| Event bus of services (`services/event-bus.ts`) | Kernel event bus (committed events only) |
| `TaskInteraction` interface | `AwaitingUser` task states + `tasks.answer` (T4) |
| `RegionSelector` interface | `capture` feature UI (overlay viewports) |
| `@sharex/protocol` + preload bridge + IPC | removed (single process) |
| `@sharex/react` hooks | read view + intents |
| `@sharex/ui-dom` screens | feature `ui` modules + `crates/shell` + `crates/ui-kit` |
| `@sharex/canvaskit` | `libs/raster` (Skia CPU) |
| `@sharex/node` adapters, `apps/desktop/src/main/adapters`, Swift helper, PowerShell helper | `crates/platform/src/native/*` |
| Electron imaging `utilityProcess` | CPU pool |
| Overlay `BrowserWindow`s | pre-created egui viewports (T8) |
| `@sharex/tokens` + design v2 sync | `crates/ui-kit/theme` generated by `xtask gen-theme` from `docs/design/v2/sharex-design.html` |
| `@sharex/i18n` (English source, catalogs from `.resx`) | per-feature `.ftl` + kernel i18n; `xtask i18n-import` |
| Playwright-Electron E2E + `test-api.ts` | control channel + `crates/e2e-client` |
| `tools/check-comments.mjs`, `check-trace.mjs`, dependency-cruiser, ESLint render rule | `cargo xtask comments`, `trace`, `layers`/`boundaries`, `ui-rule` |
| `apps/cli` (Node bundle) | `apps/cli` (`sharex-cli`) |
| `native-messaging-host` | `apps/native-host` |

The per-module table (every `$TS` folder → its Rust home and port kind) is
[`plan/migrations_rust/module-map.md`](plan/migrations_rust/module-map.md).
