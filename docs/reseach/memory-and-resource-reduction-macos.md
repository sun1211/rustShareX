# Memory and resource reduction on macOS: study and three designs

Research report. **No product code was changed.** Date 2026-12-15 · branch `rust_migrate` @ `243ab11e` · binary
`target/e2e/sharex-desktop` (profile `e2e`, built 2026-12-15 07:19) · machine Apple M1, 8 cores, 16 GB, macOS 27.2.1 ·
displays 2560×1440 and 1080×1920, **both at scale 1 (not Retina)**.

> **Correction, 2026-12-15 (after the first version of this report).** All memory numbers below were measured on the **e2e
> build** (the bench's binary). A later run of a **plain release build** (`target/release`, 43.7 MB stripped) shows that the
> e2e build keeps freed allocator blocks much longer: tray idle settles at **47–48 MB** (after 30 s, `-multi -silent`) and
> **61 MB at 100 s and still falling** in a real launch, against 98 MB here. The release build also showed that a real
> launch (no `-multi`) idles at about 11 wake-ups/s from the single-instance accept loop's 20 ms poll
> (`crates/platform/src/native/shell/single_instance.rs:29,202`), which the bench could not see because it ran with `-multi`.
> Read "98 MB" in this file as "the e2e build". The gap to 30 MB for tray idle is therefore about 17–31 MB on a release
> build, not 68 MB, and design A's estimate (34–40 MB) starts from a lower base than §6 assumes. Raw numbers, the code-size
> breakdown and the plan that uses them: [`../plan/v6/PLAN_v6_improve_resource_consume.md`](../plan/v6/PLAN_v6_improve_resource_consume.md) §2.

> **Second correction, 2026-12-18 (plan v6, rows E-02, E-03 and E-08).** "About 11 wake-ups/s" above came from reading the
> `IDLEW` column of `top` as a rate; it is a counter since the start of the process. Read as the growth between two samples, a real
> launch idles at **0.65 to 2.2 wake-ups per second** (`docs/plan/v6/handoffs/E-02.md`; 1.95 per second in
> `docs/plan/v6/handoffs/E-03/idle-real-1run.txt`). The 20 ms poll of the accept loop is real but small: its thread used 1.5 to
> 2.4 ms of CPU in 2 s, about 0.1 % of a core, before the change of row E-08 (`docs/plan/v6/handoffs/E-08.md` §2). Release tray idle
> varies from run to run on the same build: 51 MB (`idle-real`, +30 s) and 68 MB (`idle-matrix`, `-silent`, +100 s) on the P0 build, 75 MB in
> one run of the build of row E-03, so "47 to 61 MB" is a lower bound of the spread, not its range.

The owner's goal: macOS physical footprint **below 30 MB**, and **other resource consumption −50 %**, measured against
[`../review/2026-12-14_2210_app-resource-bench-macos.md`](../review/2026-12-14_2210_app-resource-bench-macos.md) (called "the bench" below).

This file reports every study done for that goal, then compares three designs (A, B, C) with their flows, resource
profiles, pros and cons. The raw data and the probe sources are in the appendices, so each number can be re-checked.

**Evidence labels** (every number in a table carries one):

| Label | Meaning |
|---|---|
| **[M]** | Measured by me on 2026-12-15 with the tools in Appendix B |
| **[B]** | Taken from the bench (2026-12-14, built at `fb16511a`, same machine; the app has had commits since, so [M] and [B] are not from the same binary) |
| **[C]** | Read in the source (file and line given) |
| **[D]** | Derived by arithmetic from [M], [B] or [C] (the sum is shown) |
| **[E]** | Estimate: reasoning, not measurement. Treat as a hypothesis to test |
| **[NV]** | Not verified |

---

## 0. Summary

### 0.1 Answers

1. **Under 30 MB with a window open is impossible on a Retina display, for any design.** A bare Metal window of
   900×720 costs 21 MB at scale 1 and **37 MB with a Retina-size drawable**, before any egui, wgpu or Rust code runs
   [M, §3.4]. The 30 MB budget can only apply to **tray idle** and **after a session**.
2. **Tray idle on the e2e build is 98 MB** (on a plain release build 47–61 MB, see the correction above), not the 70 MB the bench suggested. 50 MB of it is freed memory the allocator keeps
   ("Malloc Large (empty)"), 7.7 MB is a system font read onto the heap, and about 8 MB is Rust heap [M, §3.2–3.3].
3. **Tuning the current single process (A) cannot reach 30 MB.** It stops at about 34–40 MB, because the GPU, egui and
   font stack and three hidden windows stay resident for the whole process life [D/E, §6.1].
4. **Dropping the GPU/UI stack while no window is open (B) probably reaches 23–31 MB**, and a separate core process
   plus an on-demand UI process (C) 20–28 MB [E, §6.2–6.3]. Both numbers are estimates built from measured floors.
   B can still miss 30 MB. A Rust spike is the gate before any real work.
5. **The big avoidable costs are known and measured:** 50 MB of cached freed blocks, a 7.7 MB font copy, a capture
   leak of 33–97 MB per capture (1.8 GB after 35 captures), a toast that repaints every frame for 4 s, and 13 worker
   threads that start eagerly [§4].
6. **A correction to what I said earlier in chat:** `malloc_zone_pressure_relief` is **not** a reliable fix. It freed
   nothing in 10 of 12 probe runs. Allocating large buffers with `mmap`/`munmap` released them immediately in 3 of 3
   runs. Step M1 is therefore "route large allocations around malloc", not "call relief" [§3.5, §9].
7. **Halving start-up time is not proven reachable for any design.** The `-silent` path spends 0.14 CPU-s in 277 ms, so
   about half of the wall time is waiting, and I could not find on what [§3.6, §7].

### 0.2 The three designs at a glance

| | **A. Tune the current process** | **B. UI stack on demand (own frame loop)** | **C. Core process + on-demand UI process** |
|---|---|---|---|
| Idea | Keep eframe and one process; apply the shared fixes | One process; the GPU/UI stack exists only while a window is wanted | A small resident process (tray, hotkeys, kernel); the UI is a separate process started on demand |
| Tray idle [E] | **34–40 MB** | **23–31 MB** (mid 27) | **20–28 MB** (mid 24) |
| Window open, scale 1 / Retina [E] | ≈ 40 / 56 MB | ≈ 40 / 56 MB (same stack) | core 24 + UI 40–55 / 55–70 MB (two processes) |
| After a heavy session | back to tray idle if M1/M3/M7 hold | back to tray idle after teardown | exact: the UI process exits |
| Re-open after teardown [E] | no teardown, instant | 100–180 ms | 200–300 ms |
| Meets 30 MB at tray idle | No | Probably | Yes on paper |
| Size of change | Small | Medium (≈3 k lines of eframe runtime replaced) | Very large (state sync, IPC, 13 hubs, 79 slices) |
| Crash isolation | No | No | Yes |
| Main risk | Cannot reach the target | Teardown not clean; cold re-open latency | Scope; cold UI start for every toast |

### 0.3 Recommendation

1. Do the **shared steps M1–M7** first (§5). They are needed by all three designs and fix the measured leaks. Re-measure.
2. In parallel, run the **gate G0**: a small Rust spike (winit + egui-winit + egui-wgpu, open window, close it, drop
   the stack) that must show **≤ 28 MB** at tray idle with M1 in place. Pass → build B. Fail → either accept a
   34–40 MB tray budget (A) or build C.
3. Choose **C only if** the spike fails and 30 MB is a hard requirement, or if crash isolation becomes a goal of its own.

### 0.4 What the owner has to decide

- Which **states** the 30 MB budget applies to. Recommended: tray idle, and after-session within 90 s. Window-open is
  stated separately.
- Whether a **40 MB tray budget** is acceptable if the spike fails (then A is enough).
- Whether the **toast and region overlay** may become native code in a core process (only relevant for C).

---

## 1. Goal, scope and definitions

**Metric.** macOS *physical footprint* (`footprint -p <pid>`, the number the §16 budget of `architect.md` names), not
RSS. Clean file-backed pages (`__TEXT`, mapped files) are not in it. RSS is shown where it helps.

**States.**

| State | Meaning |
|---|---|
| S0 tray idle | No window open, no job running, at least 90 s after the last activity |
| S1 window idle | Main window open, nothing running |
| S2 after session | 5 min after 35 captures or a 4K editor session |
| S3 active | A capture, a toast, the editor or an upload is running |

**"Other resources"** are the columns of the bench: CPU %, interrupt wakeups per second, billed energy (mW), threads,
file descriptors, start-up time and CPU, peak footprint during a burst, and GPU-owned memory.

**Targets as given:** footprint < 30 MB; every other resource −50 % against the bench.

**Not in scope:** Windows and Linux numbers. Where a step is cross-platform, the note says so.

---

## 2. Baseline: what the bench said

Digest of [`2026-12-14_2210_app-resource-bench-macos.md`](../review/2026-12-14_2210_app-resource-bench-macos.md) (E2E build, fake capture, one run per
session). All values [B].

| Item | Value |
|---|---|
| Start → control port / ready (median of 5) | 293 ms / 395 ms (347–427) |
| CPU seconds to ready | 0.24–0.27 |
| Footprint at ready / +3 s / RSS +3 s | 97.0–97.5 / 97.6–104.9 / 177.5–179.6 MB |
| Threads / file descriptors | 21–27 / 45 |
| Idle CPU, steady | 0.01–0.05 % (PASS), wakeups 2.3–3.2/s |
| Idle footprint after the first UI use | 69.6–74.1 MB ("70 MB once the idle release ran") |
| UI navigation (6.9 s) | 23.05 % CPU, 107.5 wakeups/s, 5.8 mW |
| Editor on a 4K picture (5.1 s) | 65.63 % CPU, 567.7 wakeups/s, 9.4 mW; footprint 143.6 → 395.0 MB (peak 471.8) |
| After closing the editor | 379 → 293 (+66 s) → 202.7 MB (+146 s); plateau 203–210 MB, which is +133 MB over the 70 MB before |
| Hide to tray | 34 % CPU for 0.8 s; toast on screen 17.05 % (session A) / 22.40 % (session B) for 15 s |
| 35 captures (155 s) | CPU avg 103.44 % (peak 111.1), 203.9 wakeups/s, footprint 172.5 → 1996.6 MB (peak 2002.0), RSS end 904.9 MB |
| One 4K capture | 0.8 s at about 93 % of a core, then about 4 s at 22–41 %; footprint +78 MB |
| Footprint per 4K capture (8 captures) | +85.5, +34.4, +97.3, +33.9, +66.0, +67.4, +97.3, +65.8 MB |
| Toast CPU after a 4K capture, main window visible | 16, 102, 24, 103, 100, 101 % |
| Same with the main window hidden | 26, 24, 27, 28, 25, 25 % |
| `footprint -p` after 6 × 4K captures | 573 MB: Malloc Large 318, graphics-owned 197, Malloc Small 41 |
| Capture trigger → file | 134–171 ms (1080p), 454–505 ms (4K), 641–665 ms (5760×2160) |
| `tasks.clear`, then 90 s idle | footprint unchanged (784.4 MB); `state.inspect`: `blobs: []`, `documents: []` |

Bench verdict against the §16 budgets: idle CPU PASS; start-up borderline; idle memory FAIL at start (96–98 MB vs
80 MB); memory after a heavy session FAIL (+133 MB editor, +1838 MB captures). Its three findings: (1) every capture
keeps its memory, (2) the capture toast burns CPU for about 4 s, (3) the editor gives memory back slowly. It left
two questions open: who still holds the full frame after the task ends (its next-step column says "find who still
holds the full frame") and what forces the toast's continuous frames ("not traced"). Both are answered in §3.1.

---

## 3. Studies

### 3.1 Study 1: reading the code for the causes

**Question.** Which code holds the memory and burns the CPU the bench measured?
**Method.** Read the code path of each finding; read the pinned egui, egui_extras, eframe sources
(`~/.cargo/registry/src/*/…-0.37.0`) for the library behaviour. No running.

| # | Finding | Evidence |
|---|---|---|
| C1 | The toast draws its picture with `egui::Image::new("file://<capture path>").max_size(96×96)`. `max_size` only scales the *drawing*; the loader still decodes the whole file. | `features/core/notifications/src/ui/render.rs:110`, URI built at `…/ui/logic.rs:55–58`, whose doc comment says "no bytes are kept by the window, so nothing leaks per capture": true of the window, not of the egui loaders (C3) [C] |
| C2 | The task preview does the same with the full-size file. | `features/domain/tasks/src/ui/render.rs:209`, `file_uri` at `…/ui/logic.rs:197–199` [C] |
| C3 | egui_extras keeps, **per URI and forever**: the file bytes (`FileLoader` cache), the decoded `Arc<ColorImage>` (`ImageCrateLoader` → `DecodeCache`), and the GPU texture (`DefaultTextureLoader` cache of `TextureHandle`). `end_pass` prunes only buckets with two or more entries (SVG sizes). | `egui_extras-0.37.0/src/loaders/{file_loader,image_loader,background_decode}.rs`, `egui-0.37.0/src/load/texture_loader.rs` [C] |
| C4 | The only `forget_image` calls are for the clipboard picture. The egui option `reduce_texture_memory` exists but the app never sets it. | `features/domain/tasks/src/ui/upload_shell.rs:111,136`; no match for `reduce_texture_memory` in `apps crates features libs` [C] |
| C5 | A capture is copied in full twice before the pipeline sees it: `shot.image.data.to_vec()` into the blob, then `bytes.to_vec()` into the pipeline store. | `features/domain/capture/src/commands/mod.rs:344–349` (also `:255–260` for region shots); `features/domain/tasks/src/pipeline/store.rs:586` [C] |
| C6 | The pipeline slot (full pixels) is released when a task **completes** (a failed task keeps it for a retry) or when the task is removed. | `…/pipeline/complete.rs:252–254`; `features/domain/tasks/src/lib.rs:221` [C] |
| C7 | `ToastWindow::show` calls `ui.ctx().request_repaint()` on every frame until the toast is closed. Default toast: 3.0 s shown, 1.0 s fade. | `features/core/notifications/src/ui/window.rs:96–99`; `…/settings.rs:117–118` [C] |
| C8 | Every window is an **immediate viewport** drawn inside the root's UI pass. eframe says an immediate viewport "cannot be rendered by itself and needs his parent to be rendered". So one window's repaint request re-runs the whole root UI and every other open window. | `eframe-0.37.0/src/native/wgpu_integration.rs:649–662`, app side `crates/shell/src/lib.rs` `draw_windows` [C] |
| C9 | While any task shows progress the shell asks for a frame every 16 ms. | `crates/shell/src/lib.rs:56,399` [C] |
| C10 | `release_idle` returns the windows it released after 60 s, but `Shell::logic` throws the list away. `WindowContent` has no close or release hook. | `crates/shell/src/viewports.rs:14,119–140`; `crates/shell/src/lib.rs:442`; `crates/shell/src/windows.rs:29–48` [C] |
| C11 | The editor resets its state and main texture when a session ends, but `preview_texture` has no reset in the code I read (not exhaustively checked). | `features/domain/editor/src/ui/window_host.rs:150,220`; `…/ui/window.rs:32–33,125` [C] |
| C12 | On macOS the UI font is `/System/Library/Fonts/SFNS.ttf` read with `std::fs::read` into a `Vec` held in a `OnceLock` for the life of the process. The file is 7,872,432 bytes. | `crates/ui-kit/src/fonts.rs:146–160` [C]; file size [M] |
| C13 | The egui font atlas is as wide as the GPU's maximum texture side (up to 16384) and starts 32 rows high, doubling as needed. 16384 × 128 × 4 B = 8 MiB, which matches one of the freed blocks in §3.2. | `epaint-0.37.0/src/text/glyph_atlas.rs:221–224` [C]; match is [D] |
| C14 | Toast and dialog windows are created **hidden at start-up** ("parked") because eframe cannot create a window while the root is hidden. They exist even with `-silent`. | `crates/shell/src/lib.rs` `parked_kinds`, `render_parked_window` [C] |
| C15 | Thread pools start eagerly: rayon `sx-cpu-N` with `cores − 1` threads (7 here), `sx-io-N` with 4, plus the `sx-effects` and `editor-effect-preview` threads. | `crates/kernel/src/runtime.rs:19–28`; `…/jobs/pool.rs:43,77`; `…/kernel/src/effects.rs:54`; `features/domain/editor/src/effects_browser.rs:97` [C] |
| C16 | The release profile is `codegen-units=1, lto="thin", strip=true`; `[profile.e2e]` inherits it and keeps debug assertions. No `panic = "abort"`. | `Cargo.toml:83–91` [C] |

**Conclusion.** The bench's finding 1 comes from C1–C4 (the picture is loaded at full size and cached forever: one
decoded copy on the CPU, one texture on the GPU, and the file bytes, per capture). Finding 2 comes from C7 + C8.
Finding 3 is mostly allocator behaviour (§3.3) plus C10/C11.
**Limit.** C1–C4 are consistent with the bench numbers (§3.2 shows the arithmetic) but I did not run the app with
the loaders patched, so the causal link is [D], not proven.

Consistency check for C3 against the bench [D]: a 1080p frame is 1920×1080×4 = 8.3 MB; one decoded copy plus one
GPU texture is 16.6 MB, and the bench saw about 17 MB per 1080p capture. A 4K frame is 33.2 MB; the bench saw one
33 MB texture per capture (197 MB ÷ 6 = 32.8 MB) and 34–97 MB of footprint per capture (one frame plus file bytes).

### 3.2 Study 2: where the 105 MB of the running app sit

**Question.** What is in the footprint of the app at idle, by category and by owner?
**Method.** Started the e2e binary in a throwaway profile folder, waited 25 s, then ran `footprint -p`, `vmmap -v`,
`heap -s`; separately a run with `MallocStackLogging=1` and `malloc_history -allEvents` (Appendix B.1–B.2).

**Footprint by category** (windowed, 25 s after start; two runs gave 105 MB, a third run gave 98–99 MB, so expect ±7 MB):

| Category | Dirty | Note |
|---|---|---|
| Malloc Large | 58 MB (5 regions) | **7.7 MB live + 50.3 MB "empty"** (freed, still resident), see below [M] |
| Malloc Small | 26 MB (18 regions) | 30.6 MB allocated across all zones, 4.8 MB fragmentation (14 %) [M] |
| IOSurface | 5.2 MB | two `CAMetalLayer Display Drawable` of 900×720, 2.6 MB each [M] |
| Graphics-owned + IOAccelerator | 2.3 + 1.2 MB | Metal device state [M] |
| `__DATA_DIRTY`, `__DATA`, `__DATA_CONST`, `__AUTH` | 1.9 + 1.7 + 1.6 + 0.5 MB | pages dirtied by relocation of a 49 MB binary [M] |
| Untagged, CG Image, Malloc Metadata, page table, Stack | 1.9 + 1.1 + 1.0 + 0.75 + 0.56 MB | [M] |
| Clean (not in the footprint) | `__TEXT` 21 MB, mapped files 12 MB | [M] |

`vmmap` shows the large blocks exactly:

| Region | Size | Resident | State |
|---|---|---|---|
| Malloc Large | 7712 KB | 7696 KB | live: the system font (§C12) |
| Malloc Large (empty) | 14.1 MB | 14.1 MB | freed, kept by libmalloc |
| Malloc Large (empty) | 14.1 MB | 14.1 MB | freed, kept |
| Malloc Large (empty) | 14.1 MB | 14.1 MB | freed, kept |
| Malloc Large (empty) | 8192 KB | 8112 KB | freed, kept (matches a 16384×128×4 B atlas, §C13) |

**Live heap by owner** (stack-logged run: 29.7 MB live in 97,488 allocations; the log holds only live allocations,
no frees, so freed blocks cannot be traced):

| Owner (innermost frame) | MB | Allocations | Note |
|---|---|---|---|
| Rust (our binary) | 15.6 | 36,887 | includes the 7,880,704 B font read (7.5 MB) and two allocations of 1,064,960 B each |
| Foundation / CF / objc / xpc | 5.8 | 36,783 | |
| ColorSync | 4.4 | 192 | `CMMParaCurveTag::MakeInvertedTRC` 15 × 272 KB (colour-profile tables); the trigger is unknown |
| Swift runtime (`libswiftCore`) | 1.1 | 4,862 | loaded by the system frameworks |
| libc++abi | 1.1 | 11,308 | |
| Metal / GPU driver | 0.5 | 197 | |
| Others (CoreFSCache 0.4 MB in 2,765 allocations, CoreGraphics 0.2 MB, the rest 0.1 MB or less each) | 1.2 | | |

Only **one** live allocation is 2 MiB or more (the font). Only 20 live allocations are ≥ 120 KB (7,880,704 B; 2 × 1,064,960 B; 15 × 278,528 B; 2 × 212,992 B).
So the 50 MB of "empty" blocks were freed before the snapshot and their origin is **not identified** [NV].

**Conclusion.** About 50 MB of the 98–105 MB is memory the app no longer uses. About 7.7 MB is a font copy. Rust
live heap without the font is about 8 MB. The system frameworks hold about 14 MB of live heap.
**Limits.** e2e build (control-channel thread, fake back-ends); one machine; the origin of the three 14.1 MB blocks
and of the 4.4 MB ColorSync tables is unknown.

### 3.3 Study 3: the allocator over time, and the tray-only state

**Question.** Does the freed memory come back by itself, and when? How big is the tray-only state?
**Method.** Windowed run sampled with `footprint` from 5 s to 125 s (Appendix B.3); a `-silent` run sampled at 100 s
(Appendix B.4).

| Time since start | Footprint | Malloc Large | Malloc Small |
|---|---|---|---|
| 5 s | 99 MB | 58 MB | 26 MB |
| 15–45 s | 98 MB | 58 MB | 26 MB |
| 60 s | 84 MB | 44 MB | 25 MB |
| 80–125 s | **69 MB** | 30 MB | 25 MB |
| **`-silent` at 100 s** | **98 MB** | **58 MB** | **26 MB** |

All [M]. In the windowed run the allocator released two 14 MB blocks (at about 60 s and 80 s) while the app kept
drawing, and settled at 69 MB, which matches the bench's "70 MB once the idle release ran". In the **tray-only run
nothing was released** within 100 s: libmalloc frees its cached large blocks when it sees allocation activity, and
an idle tray app has none. The tray-only state, which is the state the app rests in, is therefore the **worst**
case: 98 MB. The `-silent` run had about 21 threads (`ps -M`). Part of the freed memory sits in the compressor (in
`vmmap -summary` of that run: 37.0 MB resident plus 13.1 MB swapped); it still counts in the footprint.

**Conclusion.** The bench's "70 MB idle" was reached only because the window kept allocating. The honest tray
number is 98 MB [M].
**Limit.** The 60 s and 80 s steps may be a timer or an activity count inside libmalloc. I did not find which.

### 3.4 Study 4: the floor of each building block

**Question.** What do AppKit, a status item, a Metal window and a Retina drawable cost with no app code at all?
**Method.** Four small Swift programs (Appendix B.5): a tray agent; a 900×720 window with a `CAMetalLayer`, Metal
device, queue, 60 presented frames and a 16384×128 texture; the same window hidden after 8 s; the same with a
1800×1440 drawable (Retina size). Each ran 30 s; `footprint -p`.

| Probe | Footprint | Main parts |
|---|---|---|
| A. Tray agent: `NSApplication` accessory, one `NSStatusItem` with a 4-item menu | **12 MB** | Malloc Small 6.9 MB, `__DATA_DIRTY` 1.1 MB, `__DATA` 0.6 MB; 3 threads |
| B. + Metal window 900×720, scale 1, up to 3 drawables | **21 MB** | + IOSurface 5.2 MB, Malloc Small 8.8 MB |
| B2. Same, window hidden (`orderOut`) after 8 s | 21 MB | hiding releases nothing |
| B3. Same, drawable 1800×1440 (Retina of 900×720) | **37 MB** | IOSurface 20 MB |

All [M]. The 16384×128 texture was created but never written, so it cost nothing; do not read it as the atlas cost.

**Conclusion.** The platform floor is 12 MB for a tray process and 21 MB (scale 1) or 37 MB (Retina) for a process
with a Metal window. Any design with a window open on a Retina screen is above 30 MB before it runs a line of
ShareX code. A hidden window still keeps its drawables.
**Limit.** Stand-in programs, not wgpu. The probe's drawable count may differ from wgpu's.

### 3.5 Study 5: can a process give its window stack back? And does a trim call work?

**Question.** If the UI stack is dropped inside a running process, does the memory return? What returns the freed
heap blocks: a trim call, or something else?
**Method.** Probe C (Appendix B.5): a tray agent that, after 5 s, opens a Retina-size Metal window with a 4K
texture (33,177,600 B uploaded from a heap array), renders 60 frames, and at 20 s drops window, layer, device, queue
and textures. A heap array of 8.5 MB-worth of small objects stands in for the kernel. Footprint sampled before, during
and after.

| Moment | Footprint | Parts |
|---|---|---|
| Agent only (3 s) | 20–21 MB | includes the 8.5 MB stand-in kernel heap |
| Window open + 4K texture (15–19 s) | **112 MB** | graphics-owned 33 MB, Malloc Large 32 MB, IOSurface 20 MB, Small 19 MB |
| After teardown (28 s and later, no trim) | **58 MB** | **Malloc Large 32 MB**, Small 19 MB; graphics 0.3 MB, IOSurface 0 |

So **the OS gave back the GPU and window memory (IOSurface 20 → 0 MB, graphics 33 → 0.3 MB) inside the running
process.** What stayed is the 32 MB heap block (the 33 MB pixel array, freed at 5 s).

**The trim experiment.** The same probe with variants, 21 runs in total (6 + 12 + 3):

| Variant | Runs | Block released (58 → 26–27 MB)? |
|---|---|---|
| No trim call | 6 | **0 of 6** (58 MB) |
| `malloc_zone_pressure_relief(NULL, 0)` at 23 s | 9 | **2 of 9** |
| …with the default zone passed explicitly | 1 | 0 of 1 |
| …called three times (23, 26, 29 s) | 1 | 0 of 1 |
| …called from a background thread | 1 | 0 of 1 |
| 33 MB buffer from `mmap`, released with `munmap` | **3** | **3 of 3** (26–27 MB) |

All [M]. The relief function returned 0 every time it printed, including the two runs where the footprint dropped,
so its return value says nothing. I never found what made the two successful runs drop; the block was freed 18 s
earlier in every run. Totals: relief called in 12 runs, effective in 2.

**Conclusion.**
1. Dropping the window/GPU stack inside a live process returns that memory. This is the premise of design B. [M]
2. A trim **call** is not a dependable way to return freed heap blocks. [M]
3. A **large buffer outside malloc** (mmap/munmap) returns at once and deterministically. [M] This is the basis of
   step M1.

**Limits.** Swift's array allocator stands in for Rust's `Vec`; both end in libmalloc, but I did not run the real
Rust `GlobalAlloc` wrapper. The three unidentified 14.1 MB blocks in the app may or may not be Rust allocations
above the routing threshold (§3.2).

### 3.6 Study 6: start-up and first-frame cost

**Question.** How long does the full app take to start, how much of it is the first-ever cost, and what would a UI
process pay?
**Method.** A launcher (Appendix B.6) starts the e2e binary in a fresh profile folder and times, from spawn: the
control port accepting a connection, and `ui.inspect` returning a UI tree for `main`. CPU time from `ps`. A copy of
the binary under a new name (`sxcold`) gives a launch with Metal's per-binary shader cache empty. A fifth probe
(Appendix B.5, probe D) times spawn → first frame for a window with a freshly compiled Metal shader versus a cached one.

**Full app** (all [M]):

| Case | Port up | Window drawn | CPU to that point |
|---|---|---|---|
| First launch of the new binary name ("cold") | 331 ms | 457 ms | 0.28 s |
| Same binary, relaunch ×3 | 277 / 285 / 277 ms | 377 / 386 / 375 ms | 0.26–0.27 s |
| Original binary ×3 | 340 / 277 / 275 ms | 455 / 384 / 374 ms | 0.29 / 0.27 / 0.26 s |
| `-silent` (tray only) ×3 | 278 / 277 / 299 ms | – | **0.14 s** |
| Second set, `SHAREX_PERF=1` | 250 ms windowed, 262 ms silent | 351 ms | 0.24 / 0.13 s |

- The first launch after a quiet spell, or of a new binary name, costs about **+80 ms** (457 vs 377 ms).
- `-silent` reaches the port at the same time as the windowed run (277 ms) but uses **half the CPU** (0.14 s vs 0.26 s).
  The window and first frame add about 100 ms of wall time and 0.13 CPU-s. The other 277 ms is spent in 0.14 CPU-s,
  so **about half of the wall time before the port is waiting**, on something I did not identify.
- `SHAREX_PERF=1` printed no start-up marks in this build, so the app's own trace gives no breakdown.
- A `sample` of the launch was **unusable**: attaching it made dyld block for about 380 ms on the profiler (382 of 671
  main-thread samples in `RemoteNotificationResponder::blockOnSynchronousEvent`). The same sample shows macOS
  permission queries (TCC preflight for Microphone, ScreenCapture, Camera, Accessibility, ListenEvent) running on the
  `sx-effects` thread, not on the main thread. The sample counts are perturbed.

**Probe D, spawn → first frame of a Metal window** (all [M]):

| Case | Spawn → frame | Parts (from `main()`) |
|---|---|---|
| New shader, first ever | **378 ms** | AppKit 66, shader + pipeline 229, window 33 (device 5) |
| Cached shader, typical | 122–127 ms | AppKit 48–109, device 5, window ≈ 30 |
| Cached shader, later runs | 137–165 ms | same parts |
| Cached shader, the run right after the cold one | 285 ms | not decomposed in my notes |
| New shader, second time | total not noted | shader compile only 36 ms (Metal's compiler service was already warm) |

**Conclusion.**
- A first-ever UI start is dominated by shader compilation and the Metal compiler service start-up (up to +250 ms in
  the probe, +80 ms in the full app). Later starts pay none of it.
- A process that has to start from nothing still pays about **120–165 ms** before any application code: AppKit
  initialisation (48–109 ms), device (5 ms), window (≈32 ms) and first frame.
- A process that is **already running** does not pay the AppKit initialisation again.
**Limits.** The disk cache was warm (no `purge` without `sudo`), so a post-reboot first launch is likely slower.
One machine, few runs, and the full-app breakdown is incomplete (the 277 ms before the port is not explained).

### 3.7 Study 7: threads, wakeups and the repaint chain

**Method.** `sample`-based thread list of the `-silent` run, `ps -M`, and reading C7–C9, C15.

- Threads [M]: main, `com.apple.NSEventThread`, `sx-cpu-0…6` (7), `sx-io-0…3` (4), `sx-effects`,
  `editor-effect-preview`, and about 7 unnamed system threads (Metal, XPC, dispatch). 21 rows in `ps -M`. The bench saw
  21–27.
- All 13 named worker threads are idle at rest. Stacks are mostly virtual (Stack category: 0.5 MB dirty over 20
  regions in `vmmap -summary` [M]), so the cost of threads is **count and start-up work, not memory**.
- Repaint chain [C]: toast `request_repaint()` → eframe sees an immediate viewport → repaints the parent (root) →
  the root re-runs `Shell::logic` and every open window. The per-frame cost therefore **scales with the number of open
  windows**, which the bench shows (toast CPU 24–28 % with the main window hidden, 100–103 % with it visible).
- Idle wakeups are already 2.3–3.2/s [B]; there is nothing to halve there.

### 3.8 Study 8: how tightly the UI is tied to the kernel and to eframe

**Question.** How big would a process split (C) be, and how big would replacing eframe (B) be?
**Method.** Counts from the source (all [C]).

| Item | Count / fact |
|---|---|
| State slices registered | 79 `ins.slice(` calls outside tests: 41 with `shared = true`, 36 with `false`, 2 multi-line calls |
| Slice trait | `Clone + Send + Sync + Serialize + 'static`, **no `Deserialize`** (`crates/kernel/src/store/slice.rs:8–9`) |
| What the UI may read | everything, unrestricted (`crates/kernel/src/store/view.rs:42`) |
| `WindowContent` implementations | 43 files outside tests |
| Direct state reads in UI code | 61 (`view.get::<…>` in `/ui/` paths; 87 in all non-test code) |
| Hubs handed to windows | 13 `…Hub` types; 14 `apps/desktop/src/*_host.rs` files |
| Slice output used by `state.inspect` | by design excludes user content and secrets (convention §13); the UI needs both |
| eframe API used by the app | `eframe::run_native`, `NativeOptions`, two `impl eframe::App` (`ShellApp`, `DesktopApp`) whose `Frame` argument is unused, plus one winit builder call in `e2e.rs:22` |
| Files importing `eframe::egui` (a re-export), outside tests | 17 |
| eframe internals relied on | the immediate-viewport renderer hook and event-loop access in `crates/ui-kit/src/viewport.rs` (documented there) |
| eframe runtime that would be replaced | `wgpu_integration.rs` 1,461 + `epi_integration.rs` 536 + `run.rs` 636 + `winit_integration.rs` 217 + `macos.rs` 184 ≈ **3,000 lines** (excluding glow, storage, web) |
| Libraries that stay | `egui-winit` 2,678 lines and `egui_wgpu::winit::Painter` (`winit.rs`, 811 lines) are public libraries |
| Holders of an `egui::Context` that would outlive a teardown (production code, found by `grep -rn "ctx.clone()\|egui_ctx.clone()\|ctx: Context\|Option<Context>"`) | **about 24**: 14 in `apps/desktop/src/lib.rs` (`:445`, ten `waker_ctx` closures at `:553–646`, `wake_ctx` `:622`, `:716`, `:718`), `CaptureBridge.ctx` (`capture_bridge.rs:36`), the overlay and the tray picker in `app.rs` (`:1278`, `:1843`), `Shell.ctx` and the kernel waker (`crates/shell/src/lib.rs:93,110`), the main-window thumbnail loader (`features/domain/main-window/src/ui/pictures.rs:134`), the video player (`tools-video/src/ui/player.rs:161,169,194,403`). Also 91 non-test `request_repaint` call sites |
| Architecture already allows a headless core | principle P9 (`architect.md:105`); `sharex-cli` links the catalog, the feature crates and `sx-platform` (`native-shell`, `native-desktop`) with no UI crate (`apps/cli/Cargo.toml`); single-instance socket already forwards arguments (`crates/platform/src/native/shell/single_instance.rs:192–229`) |
| What the design says about processes | `architect.md:1324` maps the TS preload/IPC bridge to "removed (single process)"; P8 and P9 describe a UI that draws from one read view over a headless core. No rule forbids a second process, but the design assumes one |

**Conclusion.** B's coupling to eframe is narrow (a small API surface), but eframe's runtime is large. C's coupling
is wide: every window, state read and hub crosses the new process boundary.

---

## 4. Findings

| ID | Finding | Evidence | Consequence |
|---|---|---|---|
| F1 | Tray idle is 98 MB. 50 MB is freed memory held by the allocator, and an idle process never gets it back. | §3.2, §3.3 [M] | The resting state is the worst; no design that leaves it alone can reach 30 MB |
| F2 | A trim call does not reliably release it (2 of 12 runs); `mmap`/`munmap` does (3 of 3). | §3.5 [M] | Large buffers must be allocated outside malloc (M1) |
| F3 | A system font is read into a 7.5 MB heap `Vec` for the process life. | C12, §3.2 [C][M] | Map it instead (M2): −7.7 MB |
| F4 | Toast and task preview load the full-size capture through egui loaders that cache forever: 33–97 MB per 4K capture. | C1–C4, bench [C][B] | Thumbnails and a bounded cache (M3) |
| F5 | The toast repaints every frame for 4 s, and an immediate viewport repaints the whole app, so cost scales with open windows. | C7, C8, bench [C][B] | Repaint contract (M4) |
| F6 | A 4K capture is copied twice in full before the pipeline runs (+66 MB peak). | C5 [C][D] | Move the buffer (M5) |
| F7 | 13 worker threads start eagerly; the pools are idle at rest. | C15, §3.7 [C][M] | Start lazily (M6): fewer threads, less start-up work |
| F8 | `release_idle` is bookkeeping only; windows have no release hook; the editor preview texture has no reset. | C10, C11 [C] | Real release on close (M7) |
| F9 | The GPU/UI stack (device, egui context, fonts, atlas, three hidden windows) lives for the whole process, even with `-silent`. | C14, §3.4 [C][M] | Costs about 9–12 MB at tray idle (probe B − probe A = 9 MB); only B or C removes it |
| F10 | A window open on a Retina display costs 37 MB in the OS alone. | §3.4 [M] | The 30 MB budget cannot cover window-open |
| F11 | Half the wall time before the `-silent` control port is waiting, not computing. | §3.6 [M] | Start-up −50 % is unproven; needs a symbolised profile |
| F12 | The three 14.1 MB and one 8 MiB freed blocks at start-up are not identified; ColorSync holds 4.4 MB for unknown reasons. | §3.2 [M] | Open items for the spike (counting allocator) |

---

## 5. Work shared by every approach (M1–M8)

These steps are needed by A, B and C alike, so none of the work is lost if the design changes. (In earlier chat
answers they were called S1–S8; M1 replaces the "trim call" step.)

| Step | Change | Where | Expected effect | Basis |
|---|---|---|---|---|
| **M1** | Allocate large blocks outside malloc. A `#[global_allocator]` wrapper sends allocations of about 1 MiB and more to `mmap`/`munmap` (macOS and Linux; `VirtualAlloc` on Windows if needed) and everything else to the system allocator. | binary crate and a small module in `crates/platform` (OS access goes through platform, convention §0) | Tray idle −50 MB if the freed 14.1 MB ×3 and 8 MiB blocks are Rust allocations above the threshold; peaks after captures and the editor are returned at once | [M] probe: 58 → 27 MB, 3 of 3; [NV] for the app's own blocks |
| **M2** | Map `SFNS.ttf` with `mmap` instead of `fs::read`. | `crates/ui-kit/src/fonts.rs:146–160`; needs a mapping type (a `memmap2` row in `docs/dependencies.md`, or a raw `mmap` in platform) | −7.7 MB (clean file pages are not in the footprint) | [D] |
| **M3** | Never hand a full-size file to egui. Make a 192 px thumbnail once, from the pixels the pipeline already holds, and attach it to the task and toast. Keep thumbnails in a byte-budgeted LRU (about 24 MB) and `forget_image` evicted entries. An `xtask` check rejects `Image::new("file://…")` outside that wrapper. | `notifications/…/render.rs:110`, `tasks/…/render.rs:209`, `tasks/…/complete.rs` toast context | 35 captures: +1.8 GB → under +20 MB; no 4K decode per toast. The toast shows 96×96 max, so a 192 px picture looks the same | [D] from C1–C4 |
| **M4** | Repaint contract. Window code may not call `request_repaint()` per frame; it calls a capped helper (`wake_at(t)`, `animate(max_fps)`). The toast asks for a frame at 3.0 s, animates the 1 s fade at 30 fps, and closes. An `xtask` check enforces the rule. | `notifications/…/window.rs:96–99`, `ui-kit` helper, `crates/shell/src/lib.rs:399` | Frames per toast about 240 → about 30 (−85 %). Toast CPU 0.6–4 CPU-s → 0.1–0.5 CPU-s | [D], see §7 |
| **M5** | Move the capture buffer instead of copying it twice (blob holds the buffer; the pipeline takes it). | `capture/…/commands/mod.rs:344–349`, `tasks/…/store.rs:586`, `sx_raster::RgbaImage` ownership | −66 MB peak per 4K capture | [D] 2 × 33.2 MB |
| **M6** | Start thread pools on first use; let idle workers exit after about 30 s. | `crates/kernel/src/jobs/pool.rs`, `effects.rs`, `effects_browser.rs` | Idle threads 21 → about 9–10 | [D] 21 − 13 + 1–2 |
| **M7** | A real release on close: `WindowContent::on_release()` called with the list `release_idle` already returns; the editor drops `preview_texture`. | `crates/shell/src/windows.rs`, `lib.rs:442`, `editor/…/window.rs` | Textures and session data of closed windows are freed after 60 s instead of never | [C] |
| **M8** | Measure-first diet: Rust heap (36,887 small allocations), ColorSync 4.4 MB, binary data pages (5.7 MB dirty vs 1.7 MB in the bare probe). | | −3 to −6 MB | [E] |

**Why a trim call was dropped from M1.** §3.5. A trim *call* may still be added as a harmless extra after a session,
but nothing in the plan may depend on it.

**Threshold note for M1.** A syscall pair costs tens of microseconds; copying 1 MiB costs about as much. Allocations
below the threshold keep using the fast system allocator. `mmap` returns zeroed pages, so `alloc_zeroed` gets cheaper.
`realloc` growth of a large buffer becomes allocate-copy-free (macOS has no `mremap`). Linux and Windows were not
measured, so whether they need the wrapper is [NV]; it can be switched on per OS.

---

## 6. The three designs

### 6.1 Approach A: tune the current single process

#### What it is

Keep exactly the current structure: one process, `eframe::run_native` owning the event loop, kernel and UI in the same
process. Apply M1–M8. Nothing else changes.

#### How it is built

No new crate and no new process. Changes are the M-steps in the crates named in §5. ADR 0004 (eframe) and the
architecture are untouched. `architect.md` §16 only gets new numbers.

#### Flow

```
process start
   │
   ▼
eframe::run_native ───────────────────────────────────────────────► (lives until quit)
   │ creates at start: root window (shown, or hidden for -silent), wgpu device, egui Context,
   │                   fonts + atlas, hidden "parked" toast and dialog windows
   ▼
every frame:  Shell::logic  (kernel pump · timers · intents · tray/hotkey events)
              Shell::ui     (every open window = an immediate viewport inside the root's pass)

open a window  = show an OS window + draw its content          (instant)
close a window = hide it; content object stays in the registry (M7 frees its textures after 60 s)
```

#### Resource profile

| Resource | Today | After A | Label |
|---|---|---|---|
| S0 tray idle | **98 MB** | **≈ 40 MB** after M1 + M2 (98 − 50.1 − 7.7); **34–37 MB** with M8 | [D] / [E] |
| S1 window idle, scale 1 | 69 MB (steady) | ≈ 39–41 MB (69 − 30 Large, plus live 1 MiB buffers) | [D] |
| S1 window idle, Retina | ≈ 85 MB (69 + 16 for Retina drawables, probe B3 − B) | ≈ 55–57 MB | [D] |
| S2 after 35 captures | 2005 MB | tray idle + bounded thumbnail cache (≤ 24 MB) | [D] |
| S2 after 4K editor | +133 MB over idle | back to idle after M1 and M7 | [E] |
| Re-open a window | 116 ms restore from tray [B] | unchanged | [B] |
| Toast CPU per capture | about 0.6–4 CPU-s | about 0.1–0.5 CPU-s | [D] |
| Idle threads | 21 | about 9–10 | [D] |

#### Pros

- **Smallest change; every step ships and tests on its own.** Each M-step has a clear red check (a soak test, a CPU
  test, a threads test).
- **No architecture change.** ADR 0004, the single-process rule, the e2e harness (accessibility tree, `ui.inspect`),
  and the visual baselines stay valid.
- **Fixes the largest measured problems** (50 MB of cached blocks, 1.8 GB capture growth, toast CPU, font copy).
- **No latency regression.** Windows exist hidden and open instantly.
- **Trivially reversible.**
- All M-steps are prerequisites of B and C, so A's work is never wasted.

#### Cons

- **Cannot reach 30 MB at tray idle.** The GPU device, egui context, fonts, atlas and three hidden windows stay
  resident; they cost about 9–12 MB at rest (probe B − probe A = 9 MB [M]). Floor ≈ 34–40 MB.
- **Memory stays tied to capability, not activity.** If any later change brings back a leak, it comes back for good.
- **The eframe workarounds stay**: parked windows, reliance on eframe internals in `crates/ui-kit/src/viewport.rs`,
  immediate-viewport coupling (one window's repaint redraws all).
- **Window-open on Retina stays high** (≈ 56 MB).
- **Depends on M1 working inside the real app.** The probe shows the principle, not the app's own blocks [NV].

#### Risks and unknowns

M1 may not catch all of the 50 MB if some freed blocks come from system frameworks (the 14.1 MB ×3 are unidentified).
M2 needs a new dependency or platform code. M3 changes where the toast gets its picture, so visual parity must be
re-checked against the design baselines.

#### Effort and gates

Small to medium; roughly eight independent changes. Gates (each written first, shown failing, per convention §17.2):
G-A1 tray idle ≤ 40 MB after 90 s; G-A2 35 captures grow the footprint by ≤ 20 MB; G-A3 toast ≤ 0.5 CPU-s and ≤ 40
frames; G-A4 idle threads ≤ 10; G-A5 no `file://` full-size loads (xtask).

---

### 6.2 Approach B: the UI stack on demand, in the same process

#### What it is

One process, but the **GPU/UI stack has a lifetime**. The kernel, tray, hotkeys, jobs, capture and pipeline stay
resident. The wgpu device, the egui context, fonts, atlas, textures and all windows exist only while a window, toast,
prompt or overlay is wanted, plus a linger. To make that possible the app **owns its winit event loop** with
`egui-winit` and `egui_wgpu::winit::Painter` (both public crates, both already dependencies of eframe) instead of
`eframe::run_native`.

#### How it is built

| Piece | Change |
|---|---|
| New crate `crates/ui-host` | winit `ApplicationHandler`; owns `Option<UiStack>`; implements the viewport commands eframe handled (`Visible`, `Focus`, `Close`, `RequestPaintWhileHidden`, window level, size, position, icon); sets egui's immediate-viewport renderer hook; wires accesskit through `egui-winit`; macOS activation and Dock icon; window-state persistence stays in `apps/desktop/src/window_state.rs` |
| `UiStack` | `egui::Context`, `egui_wgpu::winit::Painter` (device, queue, surfaces, renderer), `egui_winit::State` per window, fonts, loaders |
| `UiLifecycle` (in `crates/shell`) | state machine Down → Warming → Up → Linger → Down, driven by wishes (`WindowRegistry::wishes`, `Viewports::open`, toast, prompts, overlay) |
| `Shell` split | `ShellCore` (no egui: dispatcher pump, timers, prompts, toasts, viewport registry, intents) and `ShellUi` (egui: shortcuts, drawing). Today `Shell::logic(ctx)` mixes both |
| Wake handles | about 24 production sites hold an `egui::Context` clone today (list in §3.8); they all become one `UiWaker` (`Arc<dyn Fn() + Send + Sync>`) that posts a winit user event, and the 91 `request_repaint` call sites go through it or through the repaint contract of M4 |
| Adapters | the two `impl eframe::App` blocks disappear; `Shell::logic/ui` keep their shape |
| `MemoryTrim` | optional extra; not relied on (§3.5) |
| Docs | a new ADR that supersedes the eframe and parked-overlay parts of ADR 0004; `architect.md` §16 numbers per state |

eframe's own runtime that this replaces is about 3,000 lines (§3.8); `egui-winit` (2,678 lines) and the egui-wgpu
painter (811 lines) are reused as libraries. The window and kernel code (43 `WindowContent` impls, all slices, all
hubs) is untouched.

#### Flow

State machine of the UI stack:

```
        wish (window / toast / prompt / overlay)
Down ───────────────────────────────────────────► Warming ──► Up
 ▲                                                  │ device + shaders compile on a worker thread,
 │                                                  │ fonts map, windows created                 │
 │ drop: windows → textures → egui Context →        │                                            │ no wish left
 │ Painter (surfaces, device, queue) → trim         ▼                                            ▼
 └──────────────────────── Linger (≈ 60 s, a wish returns to Up with no cost) ◄──────────────────┘
```

Event loop (always running, on the main thread):

```
winit EventLoop ──┬─ user event / timer ──► ShellCore.pump()  (kernel inbox, timers, jobs, tray, hotkeys)
                  │                          └─ wishes? ──► UiLifecycle ──► create or keep UiStack
                  └─ window event / redraw ─► (only if UiStack is Up) egui pass → Painter → present
```

A capture with a toast, step by step:

```
hotkey ─► kernel (ShellCore) ─► capture job on sx-io  ─────────────────────────┐
   │                                                                           │ 134–171 ms (1080p) … 454–505 ms (4K) [B]
   └─ UiLifecycle.pre_warm()  (start device + shader work now, overlapped)     │
                                                                               ▼
                                               pipeline saves, builds the 192 px thumbnail (M3)
                                                                               │
                                              toast wish ─► UiStack Up ─► toast (3 s shown, 1 s fade)
                                                                               │
                                              last window closes ─► Linger 60 s ─► Down ─► tray idle
```

#### Resource profile

| Resource | After B | Label |
|---|---|---|
| S0 tray idle | **23–31 MB, mid 27** | [E] |
| S1 window idle (scale 1 / Retina) | ≈ 40 / 56 MB (same stack as A) | [D] |
| UI "Up" cost over tray idle | +13 MB (scale 1) to +29 MB (Retina) | [D] |
| S2 after a session | tray idle after Linger + teardown | [E] |
| Re-open after teardown | **100–180 ms** | [E] |
| Re-open during Linger | ≈ 0 ms | [E] |
| First-ever open (shaders not cached) | + up to 230 ms | [M] probe |
| `-silent` / login start | no wgpu, fonts or window at start: less CPU than 0.14 CPU-s today | [E] |
| Idle threads | about 7–8 (no GPU threads while Down) | [E] |

Derivation of the tray estimate [E]: bare tray process 12 [M] + kernel/feature/platform Rust heap 4–8 (the Rust live
heap is 15.6 MB, minus the 7.5 MB font, minus UI structures) + frameworks beyond the probe 2–6 (ColorSync 4.4 MB if
unavoidable) + extra data pages of a 49 MB binary 4 (5.7 vs 1.7 MB [M]) + allocator overhead 1 = **23–31 MB**.
Cross-check: probe C returned to **27 MB** after a full teardown with an 8.5 MB stand-in heap [M].

Re-open latency [E] (components that are measured in brackets): window creation (≈ 32 ms [M]) + device (5 ms [M]) +
shader load from the Metal cache (1–40 ms [M]) + egui pipelines, font map and parse, first glyph rasterisation and
first frame (about 60–120 ms, estimated). The process is already running, so the AppKit initialisation (48–109 ms [M])
and the exec are not paid.

Re-open can be hidden for **captures**: start the device and shaders when the hotkey is pressed, overlapped with the
capture (134–505 ms [B]), so the toast appears with no added delay. The **region overlay** needs the frame first
(about 100–150 ms) and then the UI; it would arrive about 50–150 ms later than today unless the stack is kept warm.

#### Pros

- **Reaches about 23–31 MB at tray idle** (estimate), supported by a measured teardown that returned to 27 MB.
- **Memory follows activity by design**, not by allocator luck. A leak inside the UI stack disappears at teardown.
- **No state sync and no IPC.** The 43 windows, 61 state reads, 13 hubs and 79 slices stay as they are. The kernel
  and the UI share memory as today.
- **Removes the eframe workarounds**: parked toast/dialog windows, hidden-root restrictions, reliance on eframe
  internals. The loop owner can create a window at any time.
- **Cheaper start for the login/`-silent` path**: no GPU, fonts or window until a wish.
- **One binary, one process, same single-instance and "never lose a capture" path.**
- **Re-open is faster than C** (no exec, no AppKit init, no IPC).
- The M-steps stay valid.

#### Cons

- **A new frame loop has to be written and kept correct.** About 1.5–2 k lines of glue over libraries: window and
  viewport management, redraw scheduling, IME, drag and drop, accessibility adapters, close handling, macOS
  activation and Dock quirks. Bugs here are visible to every user.
- **Supersedes ADR 0004 in part.** That ADR chose eframe and overlays "created at start-up and parked" because
  hide/show took about 1 s to redraw, and it proved the 150 ms hotkey → overlay budget only for parked windows (RS1:
  52 ms warm, 146 ms cold, `docs/reseach/spikes-rust/RS1-overlays.md`). A torn-down stack has no parked overlay, so
  the region overlay after teardown must create a window and a device first: expect it above 150 ms [E] unless the
  stack is pre-warmed on the hotkey or kept during a linger. `architect.md` §16 changes too.
- **The e2e harness depends on the accessibility tree, focus reporting and the control channel.** All suites have to
  be re-run and `apps/desktop/tests/e2e/E2E-REPORT.md` updated; `ui.inspect` and `ui.screenshot` must wake the stack
  when it is Down.
- **`Shell` has to be split** into a core part without egui (the kernel must keep pumping while the UI is Down) and a
  UI part. About 24 holders of an `egui::Context` must become wake handles, otherwise the context, fonts and textures
  stay alive after teardown.
- **Cold re-open after teardown costs 100–180 ms** [E], and the first-ever open up to +230 ms [M].
  The §16 budget "hotkey → overlay < 150 ms" (not yet measured) is at risk for the cold region overlay.
- **Teardown completeness is unproven for wgpu, winit and egui.** The probe proves the OS side only. A reference left
  behind (an `Arc<RenderState>`, a loader) means growth with every open/close cycle, so a soak test is mandatory.
- **Does not fix the window-open floor** (37 MB in the OS alone on Retina).
- **No crash isolation.** A UI crash still takes the kernel and the capture in flight with it.

#### Risks and unknowns

Real tray idle may land at 30–32 MB if ColorSync and the data pages stay. The overlay budget above is not measured for a torn-down stack [NV]. Metal's driver may keep some state after the
device is dropped [NV]. Start-up of the loop on macOS must keep the e2e-only "do not steal focus" behaviour
(`apps/desktop/src/e2e.rs:22`).

#### Effort and gates

Medium. **Gate G0 (spike, before any real work):** a Rust program with winit + egui-winit + egui-wgpu that opens a
Retina-size window, draws egui text and a 4K texture, closes it, drops everything, with M1 in place; it must report
**≤ 28 MB** at tray idle after 90 s, and an open/close ×50 soak must stay within +2 MB. Then: G-B1 re-open ≤ 180 ms
warm; G-B2 every e2e suite passes; G-B3 `-silent` start uses no wgpu (checked by a counter).

---

### 6.3 Approach C: a resident core process and an on-demand UI process

#### What it is

Two processes. **`sharex-core`** is a small headless resident process, the login item: tray, global hotkeys, the
kernel with all feature logic, capture, the task pipeline (save, clipboard, upload, history), the scheduler and the
IPC server. **`sharex-ui`** is the current egui shell, started by the core when a window, toast or overlay is
needed, and exited after a linger. The core owns the only kernel; the UI is a client.

#### How it is built

| Piece | Change |
|---|---|
| `apps/core` (new binary) | composition root like `apps/cli` (kernel + features without `ui` + platform); links no eframe, egui, wgpu, accesskit, ui-kit or fonts |
| `apps/desktop` becomes `sharex-ui` | the current shell; connects to the core at start; exits after its last window closes + linger |
| IPC | Unix domain socket (named pipe on Windows) in the personal folder, length-prefixed frames, token handshake; the single-instance socket already shows the pattern |
| State replication | the core publishes **slice snapshots and versioned diffs** the UI materialises in a **mirror store** (a real `Store` with the same slice types registered, written by a replica API). This keeps `ReadView` and the 61 state reads working. It needs `Deserialize` on every slice the UI reads (79 slices; how many cannot derive it is [NV]), a codec registry, and a new channel with its own schema, because `state.inspect` excludes user content and secrets by rule |
| Commands | `Intent::Run(CommandRequest { id, params })` is already serialisable; it goes to the core with origin `Ui` |
| Blobs | never through the pipe: a file or shared memory (mmap) handle |
| Hubs | the 13 hubs and 14 `*_host.rs` files are in-process calls today. Each becomes a request/response over IPC, or moves entirely into the core, or stays UI-side (file dialogs) |
| Toast, prompts, progress | shell-side state today; the core must emit them as events |
| Lifecycle | spawn, handshake, version check, pre-spawn on hotkey press, linger, crash restart, update while running |
| Packaging | two executables to sign and notarise; the core runs as an accessory app (no Dock icon), the UI as a regular app (Dock icon appears while it runs) |
| e2e | the control channel today lives in the app process; it must be re-plumbed to both |
| Docs | an ADR for a second process (the design assumes one, `architect.md:1324`); §16 per process |

#### Flow

Processes and channels:

```
login ─► sharex-core (resident, accessory app)
           ├─ tray · hotkeys · scheduler · watch folders
           ├─ kernel store (79 slices) · commands · jobs · capture · pipeline · history DB
           └─ IPC server (UDS)  ◄──────── state snapshots/diffs ───────►  sharex-ui (on demand)
                                ◄──────── CommandRequest (UI intents) ──      egui + wgpu + fonts
                                ◄──────── blobs by file/shared memory ──      mirror store, 43 windows
```

A region capture, step by step:

```
hotkey ─► core grabs the frame (≈ 100–150 ms) ──────────────────────────────┐
   └─ core spawns sharex-ui NOW (pre-spawn, 200–300 ms warm) ───────────────┤
                                                                            ▼
                    frame handed over as a file/shared-memory handle ─► UI shows the overlay
                    user picks the region ─► UI sends capture.region_pick ─► core crops, runs the pipeline
                    task done ─► core sends toast event ─► UI (alive or respawned) shows the toast
                    last window closes ─► linger L s ─► UI exits ─► core alone (≈ 20–28 MB)
```

#### Resource profile

| Resource | After C | Label |
|---|---|---|
| S0 tray idle (core only) | **20–28 MB, mid 24** | [E] |
| S1 window idle, scale 1 / Retina | core 24 + UI 40–55 / 55–70 = **64–79 / 79–94 MB total** | [E] |
| UI-process cost while up | +40–55 MB (scale 1), +55–70 MB (Retina): a whole second process (AppKit, Rust runtime, i18n, egui, wgpu, fonts) | [E] |
| S2 after a session | **exact**: the UI process exits and the OS returns everything | [D] |
| Spawn of the UI process, warm | **200–300 ms** | [E] |
| Spawn, first ever | 350–500 ms (+230 ms shader compile) | [E] / [M] |
| Re-open during linger | ≈ 0 ms | [E] |
| Idle threads | core 5–7 + UI process about 9–10 while up | [E] |
| Extra costs | IPC serialisation of diffs while windows are open; a second AppKit baseline (12 MB, [M]); two Rust runtimes | [E] |

Derivation of the core estimate [E]: 12 [M] + Rust kernel heap 4–8 + frameworks 2–6 + a small binary's data pages ≈ 1 +
overhead 1 = **20–28 MB**. Derivation of the spawn time [E]: process exec and dyld 10–25 + AppKit 48–109 [M] + device 5
[M] + shader cache 1–40 [M] + window ≈ 32 [M] + egui, wgpu, fonts, first frame 60–120 + IPC sync 10–20.

**Duty-cycle cost of lingering** [D, illustrative]. Average extra RAM = U × (L + 5 s) ÷ T for one capture every T seconds, where
5 s is the time the toast is on screen, L the linger and U the UI's "up" cost over tray idle:

| Linger L | B, scale 1 (U = 15 MB) | B, Retina (U = 30 MB) | C (U = 55 MB) |
|---|---|---|---|
| 0 s, capture every 5 min | 0.25 MB | 0.5 MB | 0.9 MB |
| 15 s, every 5 min | 1.0 MB | 2.0 MB | 3.7 MB |
| 60 s, every 5 min | 3.3 MB | 6.5 MB | 11.9 MB |
| 60 s, every 30 min | 0.5 MB | 1.1 MB | 2.0 MB |

With the whole app as the UI cost (U = 100 MB, about what the app holds today) the same formula gives +7 MB for a 15 s
linger and +22 MB for 60 s at one capture per 5 min, the figures I gave in chat. The average is small for the leaner UI
stacks in the table; what the user sees in Activity Monitor at a given moment is the *state*.
The cost that matters for C is **latency**: every isolated capture needs a toast, so every isolated capture pays a
UI spawn unless the UI is lingering.

#### Pros

- **Lowest tray idle** (20–28 MB, estimate), about 3–4 MB below B, because the core binary carries no UI crates and
  fewer dirty data pages.
- **Memory return is guaranteed by the OS**: when the UI process exits, nothing is left. No allocator luck, no driver
  caches, no leak accumulation. The editor's +325 MB and the capture leak (F4) cannot outlive the UI process.
- **Crash isolation.** A UI crash cannot lose a capture; the "never lose a capture" policy lives in the core. The
  core can restart the UI, and survive UI updates.
- **Matches principle P9** (core without UI dependency) and what the CLI and native host already do.
- **Opens the way** to other front ends, and to running the core without any GUI (servers, tests).
- A small, always-running process is easy to reason about for power and login-item behaviour.

#### Cons

- **By far the largest change.** 79 slices need `Deserialize`, plus a versioned diff protocol; 43 windows, 61 direct
  state reads and 13 hubs must cross the boundary; toast, prompt and progress state must be moved or mirrored.
- **Departs from the single-process design** (`architect.md:1324` maps the TS IPC bridge to "removed (single
  process)"), and the `state.inspect` privacy rule needs a second, richer channel.
- **Cold UI start (200–300 ms warm, 350–500 ms first ever) on every isolated use.** Either the UI lingers (RAM stays
  up for L seconds) or toasts and the region overlay pay a spawn. The §16 budget "hotkey → overlay < 150 ms" is
  likely missed by 100–200 ms unless the overlay and toast are **native code in the core** (a visual-parity risk). RS1 proved the budget only for
  parked windows of a running UI process (52 ms warm, 146 ms cold), which this design does not have.
- **Total memory while a window is open is higher than A or B** (64–94 MB vs 40–56 MB [E]): two AppKit baselines,
  two Rust runtimes, duplicated catalogues and statics.
- **Process-lifecycle problems:** version skew after an update, orphaned UI processes, handshake and authentication
  on the socket, cross-platform pipes, restart on crash, a UI that attaches to a core that restarted.
- **UX changes to decide:** the Dock icon appears and disappears with the UI process; the core is an accessory app.
- **The e2e harness assumes one process**; the control channel and the accessibility-tree tests need re-plumbing.
- **Two executables to build, sign, notarise and update.**
- **Harder to debug** (state replicated, timing across processes).

#### Risks and unknowns

How many slices cannot derive `Deserialize` [NV]. Hub semantics that rely on synchronous results and shared `Arc`s
[NV]. Real UI spawn time [NV]. The core's real heap without UI types [NV].

#### Effort and gates

Very large (several times B). **Gate G0-C (spike):** a headless core binary built like `apps/cli` with tray and
hotkeys must measure **≤ 26 MB** idle, and a UI spawn must reach its first frame in **≤ 300 ms** warm, before the
state-sync work starts. Further gates: G-C1 state sync correct for the main window; G-C2 all hubs mapped; G-C3 UI
crash loses no capture; G-C4 e2e suites on two processes.

---

### 6.4 Considered and not recommended

| Option | Why not |
|---|---|
| Replace egui/wgpu with CPU rendering or native AppKit controls | The OS window floor stays (21–37 MB, §3.4), and 115 screens would have to be redrawn to match the baselines |
| Swap the global allocator for mimalloc with immediate purge | Plausible alternative to M1, **untested here**. It adds a dependency (`docs/dependencies.md`, `cargo deny`) and changes every Rust allocation. M1 is narrower |
| Keep a hidden warm UI process and accept ~100 MB resident | Defeats the goal |
| Rely on `malloc_zone_pressure_relief` | 2 of 12 runs, §3.5 |

---

## 7. Other resources, one by one

"−50 % target" means half of the bench value. Labels as in §0.

| Resource | Bench baseline [B] | −50 % target | A | B | C | Remarks |
|---|---|---|---|---|---|---|
| **Footprint, S0 tray** | 98 MB [M] (bench: 70 MB) | < 30 MB | 34–40 [E] | 23–31 [E] | 20–28 [E] | §6 |
| **Footprint, S1 window** | 69–98 MB | – | ≈ 40 / 56 (1× / Retina) [E] | ≈ 40 / 56 [E] | 64–79 / 79–94 total [E] | OS floor 21 / 37 MB [M] |
| **Footprint, S2 after captures** | 2005 MB | within +3 MB of S0 | thumbnail cache ≤ 24 MB [D] | same, then teardown | exact [D] | needs M1, M3, M5 |
| **Footprint, S2 after 4K editor** | +133 MB | within +3 MB of S0 | after M1 + M7 [E] | after teardown [E] | exact [D] | editor peak itself not addressed |
| **Peak per 4K capture** | +78 MB | ≤ +39 MB | M5 (−66), M3 | same | same | [D] |
| **Toast CPU per capture** | 16–103 % for ≈ 4 s ≈ 0.6–4 CPU-s [D] | ≤ 0.5–2 CPU-s | 0.1–0.5 CPU-s [D] | same | same | frames 240 → ≈ 30 |
| **CPU, 35-capture phase** | 103.44 % avg = 160 CPU-s [D] | ≤ 52 % | ≈ 15–25 % [E] | same | same | toast share not measured: 21–140 CPU-s [E] |
| **CPU, UI navigation** | 23.05 % avg | ≤ 11.5 % | follows M4 only [NV] | same | same | scales with open windows (C8) |
| **CPU, idle** | 0.01–0.05 % | – | already ≈ 0 | ≈ 0 | ≈ 0 | nothing to halve |
| **Wakeups, idle** | 2.3–3.2/s | – | unchanged | unchanged | unchanged | already low |
| **Wakeups, captures** | 203.9/s | ≤ 102/s | ÷ 5–8 [E] | same | same | follows frames |
| **Energy** | idle 0.0–0.2 mW; UI 5.8; editor 9.4 | ≤ half | follows CPU | follows CPU | follows CPU; +second process baseline | |
| **Threads** | 21–27 | ≤ 12 | 9–10 [D] | 7–8 [E] | core 5–7 + UI 9–10 [E] | M6 |
| **File descriptors** | 45 | ≤ 22 | no lever found | no lever found | + sockets [NV] | mostly OS and loader fds |
| **Start → ready** | 395 ms (port 293) | ≤ 200 ms | no: [NV] | silent path lighter [E] | core faster; UI spawn separate | §3.6 |
| **Start CPU** | 0.26 s (silent 0.14 s) [M] | ≤ 0.13 s | [NV] | silent < 0.14 s [E] | core < 0.14 s [E] | half of wall time is waiting |
| **Re-open a window** | 116 ms (restore from tray) [B] | – | unchanged | 100–180 ms cold [E] | 200–300 ms cold [E] | linger → ≈ 0 |
| **Capture latency** | 134–171 / 454–505 ms | – | unchanged | unchanged | unchanged | pre-warm hides UI start |
| **GPU memory** | 197 MB after 6 × 4K | – | removed by M3 | removed | removed | |
| **Disk, network** | not measured | – | no change expected | no change | no change | [NV] |

**Reading the table.**

- **Toast CPU [D].** Bench: 16–103 % of a core for about 4 s (3 s shown + 1 s fade) = roughly 0.6–4 CPU-s per
  capture. Now each frame costs 4–7 ms with the main window hidden (25–40 % ÷ 60 fps) and about 17 ms with it
  visible (100 % ÷ 60 fps). With M4 only the 1 s fade animates, at 30 fps = 30 frames, so 30 × 4–17 ms = 0.12–0.5
  CPU-s: **−80 to −90 %**. Hovering still wakes the window on pointer events.
- **35-capture phase [E].** 35 captures × (0.6–4 CPU-s) is 21–140 CPU-s of the 160 CPU-s in the phase; that split is an
  assumption, because I did not measure the toast alone in the 35-capture run. At the upper end the rest is capture and
  encode work (about 20 CPU-s). After M3 + M4 the phase is about 24–38 CPU-s, i.e. 15–25 % average.
- **Start-up −50 % is unproven for every design.** The M-steps remove 11 thread starts (cheap). The big unknown
  is the 277 ms before the port with only 0.14 CPU-s of work. The first action is a symbolised profile of the
  `-silent` path; B and C can only skip the window, GPU and font work (about 0.13 CPU-s, about 100 ms).

---

## 8. Comparison and decision

### 8.1 Weighted by the goal

| Criterion | A | B | C |
|---|---|---|---|
| Tray idle < 30 MB | ✗ (34–40) | ◐ (23–31) | ✓ on paper (20–28) |
| After-session return | ◐ depends on M1 holding | ✓ after teardown | ✓ exact |
| Window-open (Retina) | 56 MB | 56 MB | 79–94 MB (two processes) |
| Repeat open latency | ✓ instant | ◐ 100–180 ms cold | ✗ 200–300 ms cold |
| Crash isolation | ✗ | ✗ | ✓ |
| Change size | ✓ small | ◐ medium | ✗ very large |
| Architecture impact | none | ADR 0004 superseded in part; overlay budget at risk | single-process design dropped, new IPC |
| Parity / e2e risk | low | medium (all suites) | high (all suites, new state paths) |
| Reversibility | ✓ | ◐ | ✗ |
| Shared M-steps reusable | ✓ | ✓ | ✓ |

✓ good · ◐ partial · ✗ weak.

### 8.2 Recommendation

1. **Now:** M1–M7 (shared), with their gates. Re-measure S0–S2 and the CPU rows.
2. **In parallel:** the spike G0 for B (and, if wanted, G0-C for C). It costs days, and it turns the 23–31 MB estimate
   into a measurement.
3. **Decide after the spike:**
   - ≤ 28 MB measured → build **B**.
   - Spike misses and 30 MB is hard → build **C**.
   - Spike misses and ≈ 34–40 MB is acceptable → stay with **A**, and change the §16 budget to the measured value.

### 8.3 What changes in the docs whichever design is chosen

`docs/architect.md` §16 budgets per state (S0, S1 per scale, S2); a note that "idle memory after start < 80 MB" is
replaced; `docs/review/2026-12-14_2210_app-resource-bench-macos.md` finding 1 and 2 get their causes (C1–C4, C7–C8); for B an ADR
replacing ADR 0004; for C an ADR for the second process. `E2E-REPORT.md` is updated with every re-run.

---

## 9. Corrections: what this study overturned

Statements I made earlier in the chat about this goal that turned out wrong or too strong, and two open questions of
the bench that this study answers:

| Earlier statement | What the measurements say |
|---|---|
| "One `malloc_zone_pressure_relief` call took it from 58 MB to 27 MB … this confirms step S1." | Wrong as a general claim. It worked in 2 of 12 runs and freed nothing in 10. `mmap`/`munmap` worked 3 of 3. M1 is now "route large allocations around malloc" (§3.5) |
| "Its return value says 0 bytes but the footprint drops; trust `footprint`." (also in my project memory note) | The return value was 0 in all 12 relief runs, so it says nothing either way; the footprint dropped in only 2 of them, for a reason I did not find |
| "Window-open or tray idle under 30 MB needs an agent process plus a UI process." | Refined by probe C: dropping the window and GPU stack inside a running process also returns that memory (112 → 58 MB, and 27 MB once the heap block is released). C is not the only route; B is one |
| My chat estimates for B and C tray idle (25–30 MB and 20–23 MB) | Re-derived with all terms: B 23–31 MB, C 20–28 MB (§6.2, §6.3). B can miss 30 MB |
| Bench: "something else seems to force continuous frames (not traced)" | Traced: `ToastWindow::show` + immediate-viewport parent repaint (C7, C8) |
| Bench next step: "find who still holds the full frame or a full-size texture once the task ends" | The egui image loaders (C1–C4) and the two copies (C5); consistent with the numbers, not yet proven by patching |
| Project memory note (`ram-30mb-and-minus-50pct-goal`) said the freed block came back through the relief call | Rewritten on 2026-12-15 to the mmap result |
| "Tray idle today is 98 MB" (headline, §0.1 point 2, §3.3, §6 baselines) | True for the **e2e build** only. A plain release build (`target/release`, built from `e77f4460`) settles at **47–48 MB** after 30 s (`-multi -silent`) and was at **61 MB at 100 s, still falling** in a real launch; the allocator returns the start-up blocks late (15–100 s, run-dependent). Design estimates A 34–40 / B 23–31 / C 20–28 MB were built from the e2e floors and need a re-derivation on the release baseline (done in the v6 plan, P4) |
| Idle CPU "≈ 0" (bench, §3 and §6) | True with `-multi`. A real launch runs the single-instance accept loop with a 20 ms sleep: `top` showed 110+ idle wake-ups in a 10 s window and 0.1 % CPU against 1–2 and 0.0 % with `-multi` |

---

## 10. Not verified, with the command for the owner

| What | Command or action |
|---|---|
| M1 clears the app's own 50 MB of freed blocks | Build with the allocator wrapper; run `target/e2e/sharex-desktop -silent`, wait 100 s, `footprint -p <pid>`; expect Malloc Large (empty) ≈ 0 |
| Which allocations the freed 14.1 MB ×3 and 8 MiB blocks are | Counting allocator that logs `size ≥ 1 MiB` with a backtrace at start-up, on a non-stripped build |
| The cause of the two successful relief runs | Not found; irrelevant if M1 is used |
| B's real tray idle and teardown cleanliness | Spike G0 (§6.2) |
| C's core heap and UI spawn time | Spike G0-C (§6.3) |
| Real first-ever launch (cold disk cache) | Reboot, then run the launcher of Appendix B.6 once |
| Where the 277 ms before the control port goes (half of it waiting) | Symbolised release build with a profiler that does not attach to dyld, or timestamps inside `main` |
| Source of ColorSync's 4.4 MB | Remove the tray/Dock icon drawing and the colour-space settings one by one; compare `footprint` |
| Retina numbers for the real app | Run on a Retina display; compare IOSurface |
| Release build instead of the e2e build | `cargo build --release -p sharex-desktop`, then the same measurements |
| Whether other windows (history, image tools) also load full-size files through egui loaders | `grep -rn 'file://' features crates apps --include='*.rs' --exclude-dir=tests`; not done |
| Hotkey → overlay with a torn-down stack (B) or a spawned UI (C) | RS1 harness (`docs/reseach/spikes-rust/RS1-overlays.md`) with the stack dropped first |
| How many of the 79 slices can derive `Deserialize` | Add the bound on a branch and compile |

---

---

## Appendix A: raw data

The excerpts are copied from the raw files the tools wrote during the session (the scratchpad is temporary), with long
lines cut at 200 characters. Values that were only printed to the terminal are taken from my notes and say so.

### A.1 `footprint -p`, windowed, 25 s after start (run 1)

```text
sharex-desktop [70968]: 64-bit    Footprint: 105 MB (16384 bytes per page)
======================================================================

  Dirty      Clean  Reclaimable    Regions    Category
    ---        ---          ---        ---    ---
  58 MB        0 B          0 B          5    Malloc Large
  26 MB        0 B      1152 KB         18    Malloc Small
5216 KB        0 B          0 B          5    IOSurface
2272 KB        0 B          0 B         15    Owned physical footprint (unmapped) (graphics)
1870 KB        0 B          0 B        998    __DATA_DIRTY
1856 KB        0 B          0 B         62    Untagged
1684 KB        0 B          0 B       1015    __DATA
1632 KB        0 B          0 B       1060    __DATA_CONST
1200 KB        0 B      3024 KB         65    IOAccelerator (graphics)
1104 KB        0 B          0 B          5    CG Image
1024 KB        0 B          0 B         12    Malloc Metadata
 753 KB        0 B          0 B          1    page table
 560 KB        0 B        32 KB         44    Stack
 540 KB        0 B          0 B        534    __AUTH
 384 KB        0 B          0 B          3    Accelerate Framework
 288 KB        0 B          0 B          1    Malloc Tiny
 272 KB        0 B          0 B         19    CoreAnimation
 256 KB        0 B          0 B          1    Dispatch Continuations
 207 KB        0 B          0 B       2721    unused dyld shared cache area
 160 KB        0 B          0 B          3    CoreUI Image Data
 112 KB        0 B          0 B          4    __TPRO_CONST
  64 KB        0 B          0 B          2    IOAccelerator
  64 KB        0 B          0 B          4    CoreGraphics
  64 KB        0 B          0 B          4    IOKit
  36 KB        0 B          0 B          1    __OBJC_RW
  32 KB        0 B          0 B          1    Activity Tracing
  16 KB        0 B          0 B          1    Deferred Reclaim
  16 KB        0 B          0 B          1    OS Alloc Once
  16 KB        0 B          0 B          1    Foundation
  16 KB        0 B          0 B          1    ColorSync
    0 B        0 B        16 KB          2    Image IO
    0 B      21 MB          0 B       1147    __TEXT
    0 B      12 MB          0 B         32    mapped file
    0 B     112 KB          0 B          4    __LINKEDIT
```

`ps` RSS of that run: 184,272 KB. A second run gave 105 MB too; a third (timeline run) 98–99 MB.

### A.2 `vmmap` of the same state (summary rows, the large regions, the two drawables, the zone table)

```text
IOSurface                   11cce0000-11cf6c000    [ 2608K  2608K  2608K     0K] rw-/rw- SM=SHM PURGE=N  SurfaceID: 0x21  900x720 (&BGA) 2597K  'CAMetalLayer Display Drawable', shared with WindowServe
IOSurface                   11d278000-11d504000    [ 2608K  2608K  2608K     0K] rw-/rw- SM=SHM PURGE=N  SurfaceID: 0x27  900x720 (&BGA) 2597K  'CAMetalLayer Display Drawable', shared with WindowServe
Malloc Large               7d18800000-7d18f88000   [ 7712K  7696K  7696K     0K] rw-/rwx SM=PRV          DefaultMallocZone_0x104340000
Malloc Large (empty)       7d19000000-7d19e18000   [ 14.1M  14.1M  14.1M     0K] rw-/rwx SM=PRV  
Malloc Large (empty)       7d1a000000-7d1ae1c000   [ 14.1M  14.1M  14.1M     0K] rw-/rwx SM=PRV  
Malloc Large (empty)       7d1b000000-7d1be24000   [ 14.1M  14.1M  14.1M     0K] rw-/rwx SM=PRV  
Malloc Large (empty)       7d1c400000-7d1cc00000   [ 8192K  8112K  8112K     0K] rw-/rwx SM=PRV  
Malloc                            1024K     352K     352K       0K       0K       0K       0K        1         see MALLOC ZONE table below
Malloc Guard Page                 4096K       0K       0K       0K       0K       0K       0K        4         see MALLOC ZONE table below
Malloc Large                      7712K    7696K    7696K       0K       0K       0K       0K        1         see MALLOC ZONE table below
Malloc Large (empty)              50.3M    50.1M    50.1M       0K       0K       0K       0K        4         see MALLOC ZONE table below
Malloc Metadata                    544K     544K     544K       0K       0K       0K       0K        6         see MALLOC ZONE table below
Malloc Metadata metadata          1168K     496K     496K       0K       0K       0K       0K        2         see MALLOC ZONE table below
Malloc Small                      47.9M    26.0M    26.0M       0K       0K       0K       0K       89         see MALLOC ZONE table below
Malloc Small (empty)              12.1M     624K     624K       0K       0K       0K       0K        6         see MALLOC ZONE table below
Malloc Tiny                       4096K     304K     304K       0K       0K       0K       0K        1         see MALLOC ZONE table below
DefaultMallocZone_0x104340000               70.4M      34.0M      34.0M         0K      97498      28.9M      5170K     15%      57
TOTAL                                       73.7M      35.3M      35.3M         0K     109914      30.6M      4806K     14%     100
```

### A.3 `heap -s` of the same state

```text
All zones: 109914 nodes malloced - Sizes: 7696KB[1] 1040KB[1] 1024KB[2] 272KB[18] 208KB[2] 144KB[1] 96KB[1] 80KB[1] 48KB[25] 32KB[1] 28KB[1] 24KB[5] 20KB[13] 16KB[39] 14KB[5] 12KB[12] 10KB[41] …
   61279   24522766     400.2   non-object                                                
       1    1048576  1048576.0   NSCustomReleaseData (Bytes Storage)               C       AppKit
     681     130752     192.0   muda::platform_impl::platform::ns_menu_item::MudaNSMenuItem0.22.0  ObjC    sharex-desktop
```

"All zones: 109914 nodes (32057552 bytes)". The 681 menu-item objects are about 130 KB in total.

### A.4 Live allocations by owner (stack-logged run; output of the script in B.2 on the saved `events.txt`)

```text
live total 29.7 MB in 97488 allocations
  15.6 MB   36887 allocs  Rust (our binary)
   5.8 MB   36783 allocs  Foundation/CF/objc/xpc
   4.4 MB     192 allocs  ColorSync
   1.1 MB    4862 allocs  other: libswiftCore.dylib
   1.1 MB   11308 allocs  other: libc++abi.dylib
   0.5 MB     197 allocs  Metal/GPU driver
   0.4 MB    2765 allocs  other: libCoreFSCache.dylib
   0.2 MB     635 allocs  other: com.apple.CoreGraphics
```

Footprint of that process under stack logging was 124 MB (the logging itself costs memory).

### A.5 Timeline of the windowed run (from my notes; the script printed it to the terminal)

| Time since start | Footprint | Malloc Large | Malloc Small |
|---|---|---|---|
| 5 s | 99 MB | – | – |
| 15, 30, 45 s | 98 MB | 58 MB at 25 s (A.1) | 26 MB at 25 s (A.1) |
| 60 s | 84 MB | 44 MB | – |
| 80, 100, 125 s | 69 MB | 30 MB | 25 MB |

### A.6 `-silent` run at 100 s (`vmmap -summary`; `footprint -p` of the same run said 98 MB, Malloc Large 58 MB, Malloc Small 26 MB)

```text
                                VIRTUAL RESIDENT    DIRTY  SWAPPED VOLATILE   NONVOL    EMPTY   REGION 
REGION TYPE                        SIZE     SIZE     SIZE     SIZE     SIZE     SIZE     SIZE    COUNT (non-coalesced) 
IOAccelerator                       64K      64K      64K       0K       0K       0K       0K        2 
IOAccelerator (graphics)          2032K     736K     736K       0K       0K     736K       0K       49 
IOSurface                           48K       0K       0K       0K       0K       0K       0K        3 
Malloc Large                      7712K    3184K    3184K    4512K       0K       0K       0K        1         see MALLOC ZONE table below
Malloc Large (empty)              50.3M    37.0M    37.0M    13.1M       0K       0K       0K        4         see MALLOC ZONE table below
Malloc Small                      49.6M    22.0M    22.0M    3152K       0K       0K    1184K       84         see MALLOC ZONE table below
Malloc Small (empty)              14.4M     560K     560K       0K       0K       0K       0K        7         see MALLOC ZONE table below
owned unmapped (graphics)         1696K    1024K    1024K     672K       0K       0K       0K        5 
```

SWAPPED is memory in the compressor: 13.1 MB of the 50.3 MB of freed large blocks (and 4.5 MB of the font block) sit there, and it still counts in the footprint.

### A.7 Probe footprints

```text
A  tray agent                          12 MB   Malloc Small 6928 KB, __DATA_DIRTY 1078 KB, __DATA 640 KB, 3 threads
B  Metal window, scale 1               21 MB   IOSurface 5216 KB, Malloc Small 8816 KB
B2 same, window hidden after 8 s       21 MB
B3 Retina-size drawable (1800×1440)    37 MB   IOSurface 20 MB
C  agent (before the window)           20–21 MB
C  window + 4K texture (15–19 s)       112 MB  graphics-owned 33 MB, Malloc Large 32 MB, IOSurface 20 MB, Small 19 MB
C  after teardown, no trim (28 s on)   58 MB   Malloc Large 32 MB, Small 19 MB, graphics 0.3 MB, IOSurface 0
C  after teardown, mmap buffer         26–27 MB (3 runs)
```

### A.8 Trim experiment: tally and what was kept

| Variant | Runs | Dropped to 26–27 MB |
|---|---|---|
| no trim call | 6 | 0 |
| `malloc_zone_pressure_relief(NULL, 0)` at 23 s | 9 | 2 |
| same with the default zone | 1 | 0 |
| same, called at 23, 26 and 29 s | 1 | 0 |
| same, from a background thread | 1 | 0 |
| `mmap`/`munmap` buffer | 3 | 3 |

Per-run footprints were read from the terminal and are not kept. What is kept: the probe stderr logs, each a line like `relief(nil) -> 0` (variants `default`, `nil, background thread`, three lines for the three-call run), and the sources in C.


## Appendix B: how each study was run

Every command ran against the e2e binary `$REPO/target/e2e/sharex-desktop` (49,144,560 B). The app needs the variables
that `crates/e2e-client/src/session.rs:140–146` sets: `SHAREX_PERSONAL_FOLDER` (a fresh folder), `SHAREX_CONTROL_PORT`,
`SHAREX_CONTROL_TOKEN`, `SHAREX_E2E_SHELL_STUB=1`, `SHAREX_DOCUMENTS_FOLDER`, `SHAREX_E2E_PARENT_PID`; arguments `-multi
-NSAppSleepDisabled YES` (add `-silent` for tray only). `$OUT` is a scratch folder.

| Ref | Study | Tool |
|---|---|---|
| B.1 | §3.2 categories | `footprint -p <pid>`, `vmmap -v <pid>`, `heap <pid> -s` after 25 s (`run.sh`, `run2.sh`) |
| B.2 | §3.2 owners | start with `MallocStackLogging=1`, then `malloc_history <pid> -allEvents > events.txt`, then the script below |
| B.3 | §3.3 timeline | `timeline.sh`: `footprint -p` at 5, 15, 30, 45, 60, 80, 100, 125 s |
| B.4 | §3.3 tray only | `silent.sh`: the same with `-silent`, at 100 s |
| B.5 | §3.4–3.6 probes | the Swift programs in Appendix C, built with `swiftc -O` |
| B.6 | §3.6 launches | `launch.py` and `perf_run.py` in Appendix C (run with `python3 -I`; `perf_run.py` loads `launch.py` with `runpy`) |

The aggregation script of B.2 (groups live allocations by the innermost frame that is not malloc):

```python
import re, collections
cat = collections.Counter(); cnt = collections.Counter(); tot = 0; n = 0
for line in open('events.txt', errors='replace'):
    m = re.match(r'\s*ALLOC\s+0x[0-9a-f]+-0x[0-9a-f]+\s+\[size=(\d+)\]:\s+(.*)', line)
    if not m: continue
    size = int(m.group(1)); frames = [f.strip() for f in m.group(2).split(' | ')]
    tot += size; n += 1
    inner = [f for f in reversed(frames) if 'libsystem_malloc' not in f and 'libsystem_pthread' not in f]
    lib = re.search(r'\(([^)]+)\)', inner[0] if inner else '')
    lib = lib.group(1) if lib else '?'
    if lib == 'sharex-desktop': b = 'Rust (our binary)'
    elif any(k in lib for k in ('Metal', 'AGX', 'IOGPU', 'MTL')): b = 'Metal/GPU driver'
    elif 'ColorSync' in lib: b = 'ColorSync'
    elif any(k in lib for k in ('CoreFoundation', 'Foundation', 'libobjc', 'libdispatch', 'libxpc')): b = 'Foundation/CF/objc/xpc'
    else: b = 'other: ' + lib
    cat[b] += size; cnt[b] += 1
print('live total %.1f MB in %d allocations' % (tot / 1048576, n))
for k, v in cat.most_common(12): print('%6.1f MB %7d allocs  %s' % (v / 1048576, cnt[k], k))
```


## Appendix C: sources of the probes and launchers

Copied from the session scratchpad; the repository and scratch paths are replaced by `$REPO` and `$OUT`. The Swift
programs are throw-away stand-ins (AppKit + Metal), not ShareX code, and are not built in the workspace.

<details><summary>launch.py: spawn, time to control port and to first drawn window, CPU</summary>

```python
# Launch the e2e binary in a throwaway profile; time (from spawn) to: control port up, main window has a UI tree.
# Also reads the process CPU time at that point. Stops only the process it started.
import json, os, socket, subprocess, sys, tempfile, time

def free_port():
    s = socket.socket(); s.bind(("127.0.0.1", 0)); p = s.getsockname()[1]; s.close(); return p

def rpc(f, i, method, params=None):
    f.write((json.dumps({"id": i, "method": method, "params": params or {}}) + "\n").encode()); f.flush()
    return json.loads(f.readline())

def cputime(pid):
    out = subprocess.run(["ps", "-o", "cputime=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    # format m:ss.hh
    m, s = out.split(":"); return int(m) * 60 + float(s)

def launch(binary, silent=False, perf=False):
    prof = tempfile.mkdtemp(prefix="prof", dir=os.getcwd())
    port, token = free_port(), "t"
    env = dict(os.environ, SHAREX_PERSONAL_FOLDER=prof, SHAREX_CONTROL_PORT=str(port), SHAREX_CONTROL_TOKEN=token,
               SHAREX_E2E_SHELL_STUB="1", SHAREX_DOCUMENTS_FOLDER=prof + "/Documents", SHAREX_E2E_PARENT_PID=str(os.getpid()))
    if perf: env["SHAREX_PERF"] = "1"
    args = [binary, "-multi", "-NSAppSleepDisabled", "YES"] + (["-silent"] if silent else [])
    t0 = time.monotonic()
    p = subprocess.Popen(args, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE if perf else subprocess.DEVNULL)
    res = {}
    try:
        sock = None
        while time.monotonic() - t0 < 20:
            try:
                sock = socket.create_connection(("127.0.0.1", port), timeout=0.2); break
            except OSError:
                time.sleep(0.002)
        res["port_ms"] = round((time.monotonic() - t0) * 1000)
        f = sock.makefile("rwb"); rpc(f, 1, "auth", {"token": token})
        if not silent:
            i = 2
            while time.monotonic() - t0 < 20:
                r = rpc(f, i, "ui.inspect", {"viewport": "main"}); i += 1
                if r.get("result", {}).get("nodes"): break
                time.sleep(0.005)
            res["ready_ms"] = round((time.monotonic() - t0) * 1000)
        res["cpu_s"] = round(cputime(p.pid), 2)
        time.sleep(0.5)
        if perf:
            p.terminate(); res["perf"] = p.communicate(timeout=5)[1].decode(errors="replace")
    finally:
        if p.poll() is None: p.kill()
        p.wait()
    return res

if __name__ == "__main__":
    orig = "$REPO/target/e2e/sharex-desktop"
    cold = os.path.abspath("sxcold")
    plan = [("cold: first ever launch of a new binary name (empty Metal shader cache)", cold, False)] \
         + [(f"warm: relaunch of that binary #{n}", cold, False) for n in (1, 2, 3)] \
         + [(f"warm: original binary #{n}", orig, False) for n in (1, 2, 3)] \
         + [(f"warm, -silent (tray only) #{n}", orig, True) for n in (1, 2, 3)]
    for label, b, silent in plan:
        r = launch(b, silent=silent)
        print(f"{label:75s} port={r['port_ms']:4d} ms  ready={r.get('ready_ms','-'):>4} ms  cpu={r['cpu_s']} s", flush=True)
        time.sleep(1.5)
```

</details>

<details><summary>perf_run.py: windowed and `-silent` run with SHAREX_PERF=1</summary>

```python
import runpy
ns = runpy.run_path("launch.py", run_name="not_main")
launch = ns["launch"]
for label, silent in (("windowed", False), ("silent", True)):
    r = launch("$REPO/target/e2e/sharex-desktop", silent=silent, perf=True)
    print("==", label, {k: v for k, v in r.items() if k != "perf"})
    print("\n".join(l for l in r["perf"].splitlines() if "[perf]" in l)[:3000])
```

</details>

<details><summary>agent.swift: probe A, tray agent</summary>

```swift
// Probe A: the smallest useful tray process: NSApplication (accessory), one status item with a menu, idle run loop.
import AppKit
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
item.button?.image = NSImage(size: NSSize(width: 18, height: 18), flipped: false) { r in
    NSColor.black.setFill(); NSBezierPath(ovalIn: r.insetBy(dx: 2, dy: 2)).fill(); return true }
let menu = NSMenu()
for t in ["Capture region", "Capture screen", "Open ShareX", "Quit"] { menu.addItem(withTitle: t, action: nil, keyEquivalent: "") }
item.menu = menu
app.run()
```

</details>

<details><summary>metalwin.swift: probe B and B2, Metal window at scale 1</summary>

```swift
// Probe B: a UI process shaped like ours: AppKit window 900x720 with a CAMetalLayer, Metal device + queue,
// a 16384x128 RGBA font-atlas-sized texture, a few presented frames, then idle. Arg "hide" hides the window after 8 s.
import AppKit
import Metal
import QuartzCore
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let win = NSWindow(contentRect: NSRect(x: 100, y: 100, width: 900, height: 720), styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
let view = NSView(frame: win.contentView!.bounds)
view.wantsLayer = true
let dev = MTLCreateSystemDefaultDevice()!
let q = dev.makeCommandQueue()!
let layer = CAMetalLayer()
layer.device = dev; layer.pixelFormat = .bgra8Unorm; layer.framebufferOnly = true
layer.maximumDrawableCount = 3
layer.drawableSize = CGSize(width: 900 * (win.backingScaleFactor), height: 720 * (win.backingScaleFactor))
view.layer = layer
win.contentView = view
win.makeKeyAndOrderFront(nil)
let td = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: 16384, height: 128, mipmapped: false)
let atlas = dev.makeTexture(descriptor: td)!
var n = 0
Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { t in
    n += 1
    if n > 60 { t.invalidate(); return }
    guard let d = layer.nextDrawable() else { return }
    let p = MTLRenderPassDescriptor(); p.colorAttachments[0].texture = d.texture
    p.colorAttachments[0].loadAction = .clear; p.colorAttachments[0].storeAction = .store
    p.colorAttachments[0].clearColor = MTLClearColor(red: 0.1, green: 0.1, blue: 0.1, alpha: 1)
    let cb = q.makeCommandBuffer()!; cb.makeRenderCommandEncoder(descriptor: p)!.endEncoding(); cb.present(d); cb.commit()
}
if CommandLine.arguments.contains("hide") { DispatchQueue.main.asyncAfter(deadline: .now() + 8) { win.orderOut(nil) } }
_ = atlas
app.run()
```

</details>

<details><summary>metalwin2x.swift: probe B3, Retina-size drawable</summary>

```swift
// Probe B: a UI process shaped like ours: AppKit window 900x720 with a CAMetalLayer, Metal device + queue,
// a 16384x128 RGBA font-atlas-sized texture, a few presented frames, then idle. Arg "hide" hides the window after 8 s.
import AppKit
import Metal
import QuartzCore
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let win = NSWindow(contentRect: NSRect(x: 100, y: 100, width: 900, height: 720), styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
let view = NSView(frame: win.contentView!.bounds)
view.wantsLayer = true
let dev = MTLCreateSystemDefaultDevice()!
let q = dev.makeCommandQueue()!
let layer = CAMetalLayer()
layer.device = dev; layer.pixelFormat = .bgra8Unorm; layer.framebufferOnly = true
layer.maximumDrawableCount = 3
layer.drawableSize = CGSize(width: 1800, height: 1440)
view.layer = layer
win.contentView = view
win.makeKeyAndOrderFront(nil)
let td = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: 16384, height: 128, mipmapped: false)
let atlas = dev.makeTexture(descriptor: td)!
var n = 0
Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { t in
    n += 1
    if n > 60 { t.invalidate(); return }
    guard let d = layer.nextDrawable() else { return }
    let p = MTLRenderPassDescriptor(); p.colorAttachments[0].texture = d.texture
    p.colorAttachments[0].loadAction = .clear; p.colorAttachments[0].storeAction = .store
    p.colorAttachments[0].clearColor = MTLClearColor(red: 0.1, green: 0.1, blue: 0.1, alpha: 1)
    let cb = q.makeCommandBuffer()!; cb.makeRenderCommandEncoder(descriptor: p)!.endEncoding(); cb.present(d); cb.commit()
}
if CommandLine.arguments.contains("hide") { DispatchQueue.main.asyncAfter(deadline: .now() + 8) { win.orderOut(nil) } }
_ = atlas
app.run()
```

</details>

<details><summary>teardown.swift: probe C, first version</summary>

```swift
// Probe C: one process that is a tray agent, opens a Metal window on demand (Retina-size drawable, 4K texture, atlas),
import Darwin
// then tears the whole GPU/window stack down while the process keeps running as a tray agent.
import AppKit
import Metal
import QuartzCore
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
item.button?.image = NSImage(size: NSSize(width: 18, height: 18), flipped: false) { r in
    NSColor.black.setFill(); NSBezierPath(ovalIn: r.insetBy(dx: 2, dy: 2)).fill(); return true }
// A stand-in for the kernel heap: 8 MB of small allocations that must survive the teardown.
var kernel: [[UInt8]] = (0..<20000).map { _ in [UInt8](repeating: 7, count: 400) }

var win: NSWindow? = nil
var dev: MTLDevice? = nil
var q: MTLCommandQueue? = nil
var layer: CAMetalLayer? = nil
var texs: [MTLTexture] = []
var timer: Timer? = nil

func openUI() {
    let w = NSWindow(contentRect: NSRect(x: 100, y: 100, width: 900, height: 720), styleMask: [.titled, .closable], backing: .buffered, defer: false)
    w.isReleasedWhenClosed = false
    let v = NSView(frame: w.contentView!.bounds); v.wantsLayer = true
    let d = MTLCreateSystemDefaultDevice()!; let queue = d.makeCommandQueue()!
    let l = CAMetalLayer(); l.device = d; l.pixelFormat = .bgra8Unorm; l.framebufferOnly = true
    l.maximumDrawableCount = 3; l.drawableSize = CGSize(width: 1800, height: 1440)
    v.layer = l; w.contentView = v; w.makeKeyAndOrderFront(nil)
    let a = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: 16384, height: 128, mipmapped: false)
    let b = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: 3840, height: 2160, mipmapped: false)
    texs = [d.makeTexture(descriptor: a)!, d.makeTexture(descriptor: b)!]
    // touch the 4K texture so its pages are really resident
    let px = [UInt8](repeating: 9, count: 3840 * 2160 * 4)
    texs[1].replace(region: MTLRegionMake2D(0, 0, 3840, 2160), mipmapLevel: 0, withBytes: px, bytesPerRow: 3840 * 4)
    win = w; dev = d; q = queue; layer = l
    var n = 0
    timer = Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { t in
        n += 1; if n > 60 { t.invalidate(); return }
        guard let dr = layer?.nextDrawable(), let cq = q else { return }
        let p = MTLRenderPassDescriptor(); p.colorAttachments[0].texture = dr.texture
        p.colorAttachments[0].loadAction = .clear; p.colorAttachments[0].storeAction = .store
        let cb = cq.makeCommandBuffer()!; cb.makeRenderCommandEncoder(descriptor: p)!.endEncoding(); cb.present(dr); cb.commit()
    }
}
func closeUI() {
    autoreleasepool {
        timer?.invalidate(); timer = nil
        texs.removeAll(); layer?.device = nil; layer = nil; q = nil; dev = nil
        win?.contentView = nil; win?.close(); win = nil
    }
}
DispatchQueue.main.asyncAfter(deadline: .now() + 5) { openUI() }
DispatchQueue.main.asyncAfter(deadline: .now() + 20) { closeUI() }
if CommandLine.arguments.contains("relief") {
    // malloc_zone_pressure_relief after the teardown
    DispatchQueue.main.asyncAfter(deadline: .now() + 23) { _ = malloc_zone_pressure_relief(nil, 0) }
}
_ = kernel.count
app.run()
```

</details>

<details><summary>teardown2.swift: probe C, second version</summary>

```swift
// Probe C: one process that is a tray agent, opens a Metal window on demand (Retina-size drawable, 4K texture, atlas),
import Darwin
// then tears the whole GPU/window stack down while the process keeps running as a tray agent.
import AppKit
import Metal
import QuartzCore
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
item.button?.image = NSImage(size: NSSize(width: 18, height: 18), flipped: false) { r in
    NSColor.black.setFill(); NSBezierPath(ovalIn: r.insetBy(dx: 2, dy: 2)).fill(); return true }
// A stand-in for the kernel heap: 8 MB of small allocations that must survive the teardown.
var kernel: [[UInt8]] = (0..<20000).map { _ in [UInt8](repeating: 7, count: 400) }

var win: NSWindow? = nil
var dev: MTLDevice? = nil
var q: MTLCommandQueue? = nil
var layer: CAMetalLayer? = nil
var texs: [MTLTexture] = []
var timer: Timer? = nil

func openUI() {
    let w = NSWindow(contentRect: NSRect(x: 100, y: 100, width: 900, height: 720), styleMask: [.titled, .closable], backing: .buffered, defer: false)
    w.isReleasedWhenClosed = false
    let v = NSView(frame: w.contentView!.bounds); v.wantsLayer = true
    let d = MTLCreateSystemDefaultDevice()!; let queue = d.makeCommandQueue()!
    let l = CAMetalLayer(); l.device = d; l.pixelFormat = .bgra8Unorm; l.framebufferOnly = true
    l.maximumDrawableCount = 3; l.drawableSize = CGSize(width: 1800, height: 1440)
    v.layer = l; w.contentView = v; w.makeKeyAndOrderFront(nil)
    let a = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: 16384, height: 128, mipmapped: false)
    let b = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: 3840, height: 2160, mipmapped: false)
    texs = [d.makeTexture(descriptor: a)!, d.makeTexture(descriptor: b)!]
    // touch the 4K texture so its pages are really resident
    let px = [UInt8](repeating: 9, count: 3840 * 2160 * 4)
    texs[1].replace(region: MTLRegionMake2D(0, 0, 3840, 2160), mipmapLevel: 0, withBytes: px, bytesPerRow: 3840 * 4)
    win = w; dev = d; q = queue; layer = l
    var n = 0
    timer = Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { t in
        n += 1; if n > 60 { t.invalidate(); return }
        guard let dr = layer?.nextDrawable(), let cq = q else { return }
        let p = MTLRenderPassDescriptor(); p.colorAttachments[0].texture = dr.texture
        p.colorAttachments[0].loadAction = .clear; p.colorAttachments[0].storeAction = .store
        let cb = cq.makeCommandBuffer()!; cb.makeRenderCommandEncoder(descriptor: p)!.endEncoding(); cb.present(dr); cb.commit()
    }
}
func closeUI() {
    autoreleasepool {
        timer?.invalidate(); timer = nil
        texs.removeAll(); layer?.device = nil; layer = nil; q = nil; dev = nil
        win?.contentView = nil; win?.close(); win = nil
    }
}
DispatchQueue.main.asyncAfter(deadline: .now() + 5) { openUI() }
DispatchQueue.main.asyncAfter(deadline: .now() + 20) { closeUI() }
if CommandLine.arguments.contains("relief") {
    // malloc_zone_pressure_relief after the teardown
    DispatchQueue.main.asyncAfter(deadline: .now() + 23) { let r = malloc_zone_pressure_relief(nil, 0); FileHandle.standardError.write("relief freed \(r) bytes\n".data(using: .utf8)!) }
}
_ = kernel.count
app.run()
```

</details>

<details><summary>teardown3.swift: probe C with the relief variants and the mmap buffer</summary>

```swift
// Probe C: one process that is a tray agent, opens a Metal window on demand (Retina-size drawable, 4K texture, atlas),
import Darwin
// then tears the whole GPU/window stack down while the process keeps running as a tray agent.
import AppKit
import Metal
import QuartzCore
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
item.button?.image = NSImage(size: NSSize(width: 18, height: 18), flipped: false) { r in
    NSColor.black.setFill(); NSBezierPath(ovalIn: r.insetBy(dx: 2, dy: 2)).fill(); return true }
// A stand-in for the kernel heap: 8 MB of small allocations that must survive the teardown.
var kernel: [[UInt8]] = (0..<20000).map { _ in [UInt8](repeating: 7, count: 400) }

var win: NSWindow? = nil
var dev: MTLDevice? = nil
var q: MTLCommandQueue? = nil
var layer: CAMetalLayer? = nil
var texs: [MTLTexture] = []
var timer: Timer? = nil

func openUI() {
    let w = NSWindow(contentRect: NSRect(x: 100, y: 100, width: 900, height: 720), styleMask: [.titled, .closable], backing: .buffered, defer: false)
    w.isReleasedWhenClosed = false
    let v = NSView(frame: w.contentView!.bounds); v.wantsLayer = true
    let d = MTLCreateSystemDefaultDevice()!; let queue = d.makeCommandQueue()!
    let l = CAMetalLayer(); l.device = d; l.pixelFormat = .bgra8Unorm; l.framebufferOnly = true
    l.maximumDrawableCount = 3; l.drawableSize = CGSize(width: 1800, height: 1440)
    v.layer = l; w.contentView = v; w.makeKeyAndOrderFront(nil)
    let a = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: 16384, height: 128, mipmapped: false)
    let b = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: 3840, height: 2160, mipmapped: false)
    texs = [d.makeTexture(descriptor: a)!, d.makeTexture(descriptor: b)!]
    // touch the 4K texture so its pages are really resident
    let n4k = 3840 * 2160 * 4
    if CommandLine.arguments.contains("mmap") {
        let m = mmap(nil, n4k, PROT_READ | PROT_WRITE, MAP_ANON | MAP_PRIVATE, -1, 0)!
        memset(m, 9, n4k)
        texs[1].replace(region: MTLRegionMake2D(0, 0, 3840, 2160), mipmapLevel: 0, withBytes: m, bytesPerRow: 3840 * 4)
        munmap(m, n4k)
    } else {
        let px = [UInt8](repeating: 9, count: n4k)
        texs[1].replace(region: MTLRegionMake2D(0, 0, 3840, 2160), mipmapLevel: 0, withBytes: px, bytesPerRow: 3840 * 4)
    }
    win = w; dev = d; q = queue; layer = l
    var n = 0
    timer = Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { t in
        n += 1; if n > 60 { t.invalidate(); return }
        guard let dr = layer?.nextDrawable(), let cq = q else { return }
        let p = MTLRenderPassDescriptor(); p.colorAttachments[0].texture = dr.texture
        p.colorAttachments[0].loadAction = .clear; p.colorAttachments[0].storeAction = .store
        let cb = cq.makeCommandBuffer()!; cb.makeRenderCommandEncoder(descriptor: p)!.endEncoding(); cb.present(dr); cb.commit()
    }
}
func closeUI() {
    autoreleasepool {
        timer?.invalidate(); timer = nil
        texs.removeAll(); layer?.device = nil; layer = nil; q = nil; dev = nil
        win?.contentView = nil; win?.close(); win = nil
    }
}
DispatchQueue.main.asyncAfter(deadline: .now() + 5) { openUI() }
DispatchQueue.main.asyncAfter(deadline: .now() + 20) { closeUI() }
func relief(_ zone: UnsafeMutablePointer<malloc_zone_t>?, _ tag: String) {
    let r = malloc_zone_pressure_relief(zone, 0)
    FileHandle.standardError.write("relief(\(tag)) -> \(r)\n".data(using: .utf8)!)
}
if CommandLine.arguments.contains("relief") { DispatchQueue.main.asyncAfter(deadline: .now() + 23) { relief(nil, "nil") } }
if CommandLine.arguments.contains("reliefdef") { DispatchQueue.main.asyncAfter(deadline: .now() + 23) { relief(malloc_default_zone(), "default") } }
if CommandLine.arguments.contains("reliefx3") {
    for d in [23.0, 26.0, 29.0] { DispatchQueue.main.asyncAfter(deadline: .now() + d) { relief(nil, "nil") } }
}
if CommandLine.arguments.contains("reliefbg") { DispatchQueue.global().asyncAfter(deadline: .now() + 23) { relief(nil, "nil, background thread") } }
_ = kernel.count
app.run()
```

</details>

<details><summary>firstframe.swift: probe D, spawn to first frame</summary>

```swift
// Probe D: what a UI process pays before its first frame. Phases are timed from main() entry; the parent times the whole spawn.
// Arg "unique" appends a random comment to the shader source so Metal's shader cache cannot hit (first ever run).
import AppKit
import Metal
import QuartzCore
func ms(_ a: UInt64) -> Int { Int(Double(DispatchTime.now().uptimeNanoseconds - a) / 1e6) }
let t0 = DispatchTime.now().uptimeNanoseconds
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let tApp = ms(t0)
let dev = MTLCreateSystemDefaultDevice()!
let q = dev.makeCommandQueue()!
let tDev = ms(t0)
var src = """
#include <metal_stdlib>
using namespace metal;
struct V { float4 p [[position]]; float4 c; };
vertex V vs(uint i [[vertex_id]], constant float4* pos [[buffer(0)]]) { V v; v.p = pos[i]; v.c = float4(0.2,0.4,0.9,1); return v; }
fragment float4 fs(V v [[stage_in]]) { return v.c; }
"""
if CommandLine.arguments.contains("unique") { src += "\n// \(UUID().uuidString)\n" }
let lib = try! dev.makeLibrary(source: src, options: nil)
let d = MTLRenderPipelineDescriptor()
d.vertexFunction = lib.makeFunction(name: "vs"); d.fragmentFunction = lib.makeFunction(name: "fs")
d.colorAttachments[0].pixelFormat = .bgra8Unorm
let pso = try! dev.makeRenderPipelineState(descriptor: d)
let tPso = ms(t0)
let win = NSWindow(contentRect: NSRect(x: 100, y: 100, width: 900, height: 720), styleMask: [.titled, .closable], backing: .buffered, defer: false)
let v = NSView(frame: win.contentView!.bounds); v.wantsLayer = true
let l = CAMetalLayer(); l.device = dev; l.pixelFormat = .bgra8Unorm; l.drawableSize = CGSize(width: 1800, height: 1440)
v.layer = l; win.contentView = v; win.makeKeyAndOrderFront(nil)
let tWin = ms(t0)
DispatchQueue.main.async {
    let dr = l.nextDrawable()!
    let p = MTLRenderPassDescriptor(); p.colorAttachments[0].texture = dr.texture
    p.colorAttachments[0].loadAction = .clear; p.colorAttachments[0].storeAction = .store
    let cb = q.makeCommandBuffer()!; let e = cb.makeRenderCommandEncoder(descriptor: p)!
    e.setRenderPipelineState(pso); e.endEncoding(); cb.present(dr)
    cb.addCompletedHandler { _ in
        print("main-entry→frame \(ms(t0)) ms  (appkit \(tApp), device \(tDev - tApp), shader+pipeline \(tPso - tDev), window \(tWin - tPso))"); fflush(stdout)
        exit(0)
    }
    cb.commit()
}
app.run()
```

</details>

<details><summary>ff.py: drives probe D</summary>

```python
import subprocess, time, sys
def run(args):
    t0 = time.monotonic()
    out = subprocess.run(["./firstframe"] + args, capture_output=True, text=True, timeout=30).stdout.strip()
    total = round((time.monotonic() - t0) * 1000)
    return total, out
for label, args, n in (("new shader (first ever)", ["unique"], 1), ("same shader (cached)", [], 4), ("new shader again", ["unique"], 1), ("same shader again", [], 2)):
    for k in range(n):
        total, out = run(args)
        print(f"{label:26s} spawn→frame {total:4d} ms | {out}")
```

</details>

<details><summary>probe/run.sh</summary>

```bash
#!/bin/zsh
# $1 = binary, $2 = label, rest = args. Run 30 s, report footprint and its big categories, stop only that pid.
B=$1; L=$2; shift 2
./$B "$@" >/dev/null 2>&1 &
PID=$!
sleep 30
echo "== $L"
footprint -p $PID 2>&1 | awk '/Footprint:/{print "footprint:", $5, $6} /Malloc Large|Malloc Small|IOSurface|IOAccelerator \(graphics\)|Owned physical|__DATA|CG Image/{print "  ", $0}' | head -12
ps -M $PID | wc -l | xargs echo "  thread rows(incl header):"
kill $PID; sleep 1; kill -0 $PID 2>/dev/null && kill -9 $PID
```

</details>

<details><summary>probe/runc.sh</summary>

```bash
#!/bin/zsh
# Sample footprint of the teardown probe at fixed times: agent only, window open, after teardown, after relief.
./teardown "$@" >/dev/null 2>&1 &
PID=$!
START=$SECONDS
for t in 3 15 19 28 45; do
  while (( SECONDS - START < t )); do sleep 0.5; done
  echo -n "t=${t}s  "; footprint -p $PID 2>/dev/null | awk '/Footprint:/{printf "footprint=%s %s", $5, $6} /IOSurface|Malloc Large|Malloc Small|graphics\)/{printf "  [%s %s %s]", $1,$2,$NF} END{print ""}'
done
kill $PID; sleep 1; kill -0 $PID 2>/dev/null && kill -9 $PID; true
```

</details>

<details><summary>probe/runc2.sh</summary>

```bash
#!/bin/zsh
# $1 = label; rest = args. Sample footprint + Malloc Large densely after the teardown (teardown at 20 s, relief at 23 s if asked).
L=$1; shift
./teardown2 "$@" 2>err-$L.log >/dev/null &
PID=$!
START=$SECONDS
echo "== $L"
for t in 18 22 26 30 36 44 55 70; do
  while (( SECONDS - START < t )); do sleep 0.5; done
  echo -n "t=${t}s "; footprint -p $PID 2>/dev/null | awk '/Footprint:/{printf "footprint=%s %s", $5, $6} /Malloc Large/{printf "  LargeDirty=%s %s", $1,$2} END{print ""}'
done
cat err-$L.log
kill $PID; sleep 1; kill -0 $PID 2>/dev/null && kill -9 $PID; true
```

</details>

<details><summary>probe/many.sh: parallel runs</summary>

```bash
#!/bin/zsh
# $1 = label; rest = args. One run: teardown at 20 s, optional relief at 23 s, report footprint at ~36 s. Stops only its own pid.
L=$1; shift
./teardown2 "$@" 2>/dev/null >/dev/null &
PID=$!
sleep 36
R=$(footprint -p $PID 2>/dev/null | awk '/Footprint:/{fp=$5" "$6} /Malloc Large/{ml=$1" "$2} END{print "footprint=" fp "  LargeDirty=" (ml==""?"0":ml)}')
echo "$L  $R"
kill $PID; sleep 1; kill -0 $PID 2>/dev/null && kill -9 $PID; true
```

</details>

<details><summary>probe/seq.sh: sequential runs</summary>

```bash
#!/bin/zsh
# One run (sequential): footprint at 34 s after start. $1 = label, rest = args.
L=$1; shift
./teardown3 "$@" 2>err.$L.log >/dev/null &
PID=$!
sleep 34
R=$(footprint -p $PID 2>/dev/null | awk '/Footprint:/{fp=$5" "$6} /Malloc Large/{ml=$1" "$2} END{print "footprint=" fp "  LargeDirty=" (ml==""?"0":ml)}')
echo "$L [$*]  $R  | $(tr '\n' ' ' < err.$L.log)"
kill $PID; sleep 1; kill -0 $PID 2>/dev/null && kill -9 $PID; true
```

</details>

<details><summary>timeline.sh: footprint over time</summary>

```bash
#!/bin/zsh
# Sample footprint + the big categories over 2 minutes of pure idle, then stop only that pid.
OUT=$OUT
P=$(mktemp -d $OUT/profile.XXXX)
BIN=$REPO/target/e2e/sharex-desktop
SHAREX_PERSONAL_FOLDER=$P SHAREX_CONTROL_PORT=47914 SHAREX_CONTROL_TOKEN=bench SHAREX_E2E_SHELL_STUB=1 \
SHAREX_DOCUMENTS_FOLDER=$P/Documents SHAREX_E2E_PARENT_PID=$$ \
$BIN -multi -NSAppSleepDisabled YES >$OUT/app-tl.log 2>&1 &
PID=$!
START=$SECONDS
for t in 5 15 30 45 60 80 100 125; do
  while (( SECONDS - START < t )); do sleep 1; done
  footprint -p $PID 2>/dev/null | awk -v t=$t '/Footprint:/{fp=$5" "$6} /Malloc Large/{ml=$1" "$2} /Malloc Small/{ms=$1" "$2} /IOSurface/{io=$1" "$2} END{printf "t=%3ss footprint=%s  MallocLarge=%s  MallocSmall=%s  IOSurface=%s\n", t, fp, ml, ms, io}'
done
kill $PID; sleep 1; kill -0 $PID 2>/dev/null && kill -9 $PID
```

</details>

<details><summary>silent.sh: tray-only run</summary>

```bash
#!/bin/zsh
OUT=$OUT
P=$(mktemp -d $OUT/profile.XXXX)
BIN=$REPO/target/e2e/sharex-desktop
SHAREX_PERSONAL_FOLDER=$P SHAREX_CONTROL_PORT=47915 SHAREX_CONTROL_TOKEN=bench SHAREX_E2E_SHELL_STUB=1 \
SHAREX_DOCUMENTS_FOLDER=$P/Documents SHAREX_E2E_PARENT_PID=$$ \
$BIN -multi -silent -NSAppSleepDisabled YES >$OUT/app-silent.log 2>&1 &
PID=$!
sleep 100
footprint -p $PID 2>&1 | sed -n 1,28p
sample $PID 1 -file $OUT/sample-silent.txt >/dev/null 2>&1
vmmap -summary $PID > $OUT/vmmap-silent.txt 2>&1
ps -M $PID | wc -l | xargs echo "thread rows (incl header):"
kill $PID; sleep 1; kill -0 $PID 2>/dev/null && kill -9 $PID
```

</details>

<details><summary>run.sh: windowed run with footprint, vmmap, heap</summary>

```bash
#!/bin/zsh
# Launch the e2e binary in a throwaway profile, let it idle, dump memory breakdowns, then stop only that pid.
OUT=$OUT
P=$(mktemp -d $OUT/profile.XXXX)
BIN=$REPO/target/e2e/sharex-desktop
SHAREX_PERSONAL_FOLDER=$P SHAREX_CONTROL_PORT=47911 SHAREX_CONTROL_TOKEN=bench SHAREX_E2E_SHELL_STUB=1 \
SHAREX_DOCUMENTS_FOLDER=$P/Documents SHAREX_E2E_PARENT_PID=$$ \
$BIN -multi -NSAppSleepDisabled YES >$OUT/app.log 2>&1 &
PID=$!
echo "pid $PID" > $OUT/pid.txt
sleep 25
echo "== ps" ; ps -o pid,rss,%cpu,nlwp,command -p $PID 2>/dev/null | cut -c1-120
echo "== footprint summary" ; footprint -p $PID 2>&1 | head -40 > $OUT/footprint.txt; cat $OUT/footprint.txt
vmmap -summary $PID > $OUT/vmmap.txt 2>&1
kill $PID; sleep 1; kill -0 $PID 2>/dev/null && kill -9 $PID
echo done
```

</details>
