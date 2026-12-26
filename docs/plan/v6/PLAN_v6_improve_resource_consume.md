# v6 · Resource plan: RAM, idle CPU, start-up and bundle size (design B)

Plan to **implement, test and verify** four targets on the Rust app, with the UI stack that lives only while a window
is wanted (design B of [`docs/reseach/memory-and-resource-reduction-macos.md`](../../reseach/memory-and-resource-reduction-macos.md))
after the fixes every design needs.

- **Date:** 2026-12-15 · **Branch:** `rust_migrate` @ `e77f4460` · **Platform measured:** macOS 27.2.1, Apple M1, 8 cores,
  16 GB, displays 2560×1440 and 1080×1920 (both scale 1).
- **Inputs:** the research report above (all studies, three designs), the owner's phase study (phases 0–5 and guardrails),
  and **a new release-build baseline taken for this plan** (§2). Evidence labels: **[M]** measured, **[C]** read in code,
  **[D]** derived, **[E]** estimate, **[NV]** not verified. Every estimate is a hypothesis a card must turn into a measurement.
- **Revision:** 2026-12-15, corrected after a code review of this plan. Every correction and its evidence is in
  **Appendix C** (L2 buffer types, C4 replaces rayon, the overlay is not parked, new card P2b, S0 read on a real launch,
  13 panic sites for D3, wave and path fixes).
- **Revision 3:** 2026-12-15, made strictly executable at the owner's request: the **execution contract** (§0.4), the owner's
  answers (§0.5), the new card **P0** (§5.0), the linear **execution script with a real-run proof per step** (§12), the
  **pre-flight and blocker register** and the real-run recipes (§13, Appendix D). The real runs found three baseline errors
  (Appendix C, C-11 … C-13). **Start at §12.**
- **Revision 4:** 2026-12-17, refined after the review of the UI parity plan and of its one full execution
  (`docs/plan/v6/PLAN_REVIEW_ui_parity_readiness.md`). The base commit `e77f4460` is 119 commits old; this revision records what
  drifted (a 9 MB emoji table in the binary, five files whose cited lines moved, the red list, today's displays and disks),
  makes the trace gate honest (`trace --card V6-*` checks 0 ids), corrects the count of `catch_unwind` sites (12, not 13), and
  adds two execution rules (EC11 regression sweep, EC12 a gate must prove it can fail), a flake rule, a resume rule, a
  borderline measuring rule and three owner decisions (D12-D14). **Every change is in Appendix E**, split into facts
  corrected and contract additions the owner confirms (D12). Start at §12 as before.
- **How to work:** `CLAUDE.md`, `docs/convention.md` §0, §7, §7.1, §8, §17.2, `docs/plan/migrations_rust/AGENT_PROTOCOL.md`.
  This file is the spec; a card is done only when its **Accept** lines **and the real-run proof of its row in §12** are shown
  true with command output (§0.4, §4).

---

## 0. Read this first

### 0.1 The four targets

| # | Target (owner, 2026-12-15) | Measure (precise definition in §1) | Hard gate | Goal |
|---|---|---|---|---|
| T1 | RAM as low as possible, **try below 40 MB** | physical footprint, tray idle, plain release build, macOS | **≤ 40 MB** | **< 30 MB** |
| T2 | **No CPU when idle** | CPU time and interrupt wakeups over 5 min of tray idle; egui frames while a window is open and idle | ≤ 0.05 % CPU, ≤ 1 wakeup/s, 0 frames | ≤ 0.01 % CPU, ≤ 0.2 wakeups/s |
| T3 | **Start-up and idle → active below 200 ms** | start → tray ready; tray click or launch → main window first frame; hotkey → overlay | ≤ 200 ms (p50 of 10 runs); overlay ≤ 150 ms | ≤ 120 ms |
| T4 | **Bundle on disk as small as possible** | stripped binary, compressed binary, `.app` | no growth; ≤ 38 MB binary | ≤ 30 MB binary |

**A target is met only when the real app, run on this Mac with the recipes of §13.4, shows its number.** `cargo xtask ci` green
never proves a target (§0.4, EC4). The step order that gets there is **§12**.

### 0.2 What the baseline changed in the plan

The research report started from the e2e build (98 MB tray idle). **A plain release build is much lower: 47–48 MB tray
idle after 30 s** [M, §2]. So the gap to the hard gate is about **8 MB** in that reading and **12 MB** in the seeded tray-only
reading of item 0, not 58 MB; design B is expected not to be needed to meet 40 MB but to reach **< 30 MB** [E]. The rest of
the baseline findings (§3) shape the order:

0. **Correction from real runs (2026-12-15, Appendix C-11): the §2 "tray idle" numbers were taken with the start screen open.**
   A fresh personal folder opens a 1000×752 start screen even with `-silent`. With it off (`{"ShowStartScreen": false}`
   seeded) the same release build holds **52 MB from +5 s to +100 s, with no window and no start-up spike**; with it on, 112 →
   97 MB; without Screen Recording 66 → 72 MB. So the gate state S0 is the seeded one, T1a starts about **12 MB over** its hard
   gate, T1b is already met there, and the F1 spike belongs to the first window of a session. P1 seeds the state and adds
   `idle-first-run` for the old one; P4 re-baselines everything below on `$BASE`. **[Corrected 2026-12-19, Appendix F R5-1: the start-up grab also happens in the seeded tray state.]**

1. **Probable largest cheap fix for the first window of a session: the start-up grab of full-size pictures (hypothesis, P3 confirms; item 0).** At +5 s Malloc Large is
   60 MB; 3 × 14.1 MiB + 1 × 7.9 MiB (exactly 2560×1440×4 and 1080×1920×4 bytes, the two displays) + the 7.5 MiB font
   add up to 57.6 MiB [D]. The code has a candidate: the capture warm-up grabs every display at full size and drops the
   pictures (`apps/desktop/src/capture_bridge.rs:249–260`, started from `apps/desktop/src/lib.rs:601`), but it runs only when
   Screen Recording is granted, which this run did not prove. The blocks are returned late and unevenly (15–30 s in one run,
   60–100 s in another). If P3 names the warm-up (or another full-display grab) as the owner, L7 is the cheapest memory fix.
2. The 7.7 MB system font read onto the heap is still there at idle (L6). Seeded tray idle is 52 MB, so L6 alone gives
   **about 44 MB** [E: 52 − 7.7], still **4 MB over** the hard gate: T1a ≤ 40 MB is not expected until C4, S2, L8 and the other
   cards show their own numbers, and design B is what is left for < 30 MB. L7 now matters for the first window of a session
   (the 45 MB spike of the first-run state). The real launch also carried about 10 MB outside the large blocks that no card
   explains yet (§2.2, reading 3; the open start screen may be the owner).
3. Reaching **< 30 MB** needs the GPU, egui and font stack to leave the process while no window is open (design B,
   track B). It is the biggest change, so it sits behind a spike gate (B0).
4. **Idle CPU is near zero only with `-multi`.** A real launch (no `-multi`) runs the single-instance accept loop, which
   polls every 20 ms (`crates/platform/src/native/shell/single_instance.rs:29,202`) [C]: measured **110+ idle wakeups per
   10 s and 0.1 % CPU** against 1–2 wakeups and 0.0 % with `-multi` [M, §2.2; one run, and that run also dropped `-NSAppSleepDisabled YES`, so the
   size of the effect stays open until P4's `idle-matrix`]. That is the T2 fix (C1), and the old bench
   (which ran `-multi`) could not see it.
5. A real launch spawns `plutil` twice before anything else (`apps/desktop/src/lib.rs:114–121`, `folder_policies`,
   skipped in every e2e run because they name a personal folder) [C]: a start-up cost nobody has measured (S1).
6. **Bundle:** 43.7 MB stripped; unwinding tables alone are 3.8 MB; `core` generics 3.8 MB; fonts 2.0 MB (§2). Levers
   are measured one by one (track Z); nothing is assumed.

### 0.3 Order in one picture

```
 P  measure first ───────────────────────────────────────────────────────────────────────────────┐
 (P1 harness · P2 marks · P2b counters · P3 alloc · P4 baseline · P5 profile)                    │ every later card
                                                                                                  ▼ is judged by P1
 L  memory returns (L7 warm-up · L6 font · L4 big blocks · L1 thumbnails · L2 L3 pixels · L5 release hook)
 C  CPU / idle     (C1 accept loop · C2 repaint contract · C3 deferred windows · C4 lazy pools · C5 QoS)
 S  start-up       (S1 plutil · S2 lazy start-up work · S3 tray-first)          ◄── needs P5
 G  GPU / window   (G1 buffers/atlas · G2 toast/dialog on demand · G3 memory hints · G4 power · G5 Windows spike)
 Z  bundle size    (Z1 size gate · Z2 profile matrix · Z3 dependency diet · Z4 assets)
 X  guardrails     (X1 budgets+CI · X2 xtask checks · X3 soak tests · X4 docs)

 B  design B       B0 spike ──► [GATE G0] ──► B4 loop ► B5 bridge ► B6 lifecycle ► B7 lazy windows ► B8 overlay ► B9 soak ► B10 docs ► Z5 drop eframe
                   B1 UiWaker ─┐ (B1–B3 are refactors that stay green on eframe; do them while B0 runs)
                   B2 ShellCore/ShellUi ─┤
                   B3 AppCore/AppUi ─────┘
```

Expected result (all **[E]** until the cards measure it; `T1` = tray idle after 30 s, release build, macOS):

| After | T1 tray idle | T2 idle | T3 | T4 binary |
|---|---|---|---|---|
| Today (§2) | 47–61 MB first-run, run-dependent (peak 102–113 MB in the first 15 s); **52 MB flat seeded tray-only** (C-11) | ≈ 0 with `-multi`; real launch ≈ 11 wakeups/s, 0.1 % CPU | not measured on release | 43.7 MB |
| P + L + C + S + G + Z (design A done) | **34–40 MB** (hard gate met) | ≤ 0.2 wakeups/s | tray ready ≈ 200 ms | ≈ 33–38 MB |
| + B (UI stack on demand) | **23–31 MB** (goal met if the spike holds) | same | Down → window 100–180 ms; linger ≈ 0 ms | ≈ −2 MB (eframe gone) |

### 0.4 Execution contract (owner rules, 2026-12-15; they override anything looser below)

These rules bind whoever carries out the plan (a person or an agent). The step list they apply to is **§12**.

| # | Rule | What it means in practice |
|---|---|---|
| EC1 | Every listed step, in the order given | The order is the §12 script. A step is never skipped, merged with another, split without being listed, or dropped without the owner's written approval. A step has one state: `todo`, `doing`, `done`, `blocked (STOP-n)`, `awaiting-verdict`, `awaiting-sign-off`, `NOT VERIFIED (owner)`, or `closed by owner decision <id>`. |
| EC2 | No substitution | The approach written in the card is the approach. A different approach or a workaround needs the owner's explicit approval first. A step that looks impossible is reported with the evidence and the owner is asked (a STOP, §12.3). |
| EC3 | No extra work | No refactoring, no new feature, no cleanup beyond the step. The only additions are what the owner ordered (P0, §5.0) and measurement aids that are not product code (Appendix D). |
| EC4 | Done means shown running | `cargo xtask ci` green, a green unit test or a green E2E suite is **necessary and never enough**. Every step names its **real-run proof (RP)**: the real app launched on this Mac (the plain release build for absolute numbers; the e2e build, which is the same app with a control channel and OS fakes, for logic and relative numbers, §6) and driven the way a user drives it (OS keyboard input, second launch, closing a window), with OS tools reading the result. The verbatim tool output is pasted. Where the deliverable is a static check or a document, the real run is that tool on the real repo, plus a deliberate break that makes it fail. |
| EC5 | Red first | A new test is shown failing on the current code for the right reason, then green, then a red check (§4 rule 2). |
| EC6 | Before → after, same command | Every number a step claims has a "before" taken at the start of the step with the same command on the same machine, and an "after". No before, no pass. |
| EC7 | Nothing is changed to pass | No gate, threshold, test, expected value or baseline file is edited to turn a result green. A baseline or an expected value changes only with the owner's answer (D10, D11). |
| EC8 | Stop, never work around | The only places that may stop the script are in §12.3. Any other failure is written to `handoffs/<step>.md` with the failing command and its output and raised as a new STOP; the step is never replaced by something that passes. |
| EC9 | Owner-run is a closed list | Only the items of §13.3 are `NOT VERIFIED (owner)`; everything else the AI runs itself (owner answer 2026-12-15). Owner **sign-offs** (looking at a screen, §12.4) do not stop the script. |
| EC10 | Commits | Local commits on the v6 branch only, one per step (sub-steps as listed), Conventional Commits, `Refs: V6-<id>`, no AI trailer (CLAUDE.md rule 8). Pushing needs a separate instruction from the owner. |
| EC11 | Regression sweep after a product change (Revision 4, D12) | From E-03 on, a row that changes product code is not `done` until its **after** run also covers the other targets: the size of the stripped binary (`ls -l`; `cargo xtask resource --scenario size` once E-16 exists), one `idle-real` run (once E-02 exists) and the suites the row names, each compared with the table of the previous `done` row. A number worse by more than the ±10 % reproducibility band of E-09 (T4a: more than the +100 KB of the Z1 ratchet) is a FAIL of the row: the two outputs go in its handoff and the fix is a new commit. Reason: in the UI parity work one change to a shared widget broke 2 tests and 13 pictures of another stage and was found only by the last sweep |
| EC12 | A gate must prove it can fail (Revision 4, D12) | Every gate command a row names prints how many items it checked; **0 checked is not a pass**. `cargo xtask trace --card V6-<id>` prints `0 ids checked, 0 with gaps` and exits 0 today (the V6 card ids are in no Ports line), so it is **not** a gate: the proof of a card's tests is its exact `cargo test` command with the ids it names and an `N passed` line. A new check or gate is shown failing on a deliberate break before anything relies on it (EC5) |

**Evidence block**, pasted for every RP line: `step · criterion · command · verbatim output · verdict PASS | FAIL | NOT VERIFIED`.
A FAIL is not done: the fix is a new commit and the proof is run again from the start.

### 0.5 What the owner has already answered (2026-12-15)

| Question | Answer | Effect on this plan |
|---|---|---|
| `cargo xtask ci` is red on the unchanged commit (17 E2E failures in the last full run) | **Fix the 17 first** | New card **P0** (§5.0) is step E-01; no other card starts before `ci` and the full E2E run are green. |
| May the AI drive the real app? | **Yes.** It launches the app, injects the hotkey and other keys, wakes it with a second launch, closes windows through the Accessibility API and reads windows and memory with OS tools. Windows appear on the owner's two displays while it runs | The recipes of §13.4. The first draft's "owner runs the real hotkey / the window close / Down after Up" items are now AI-run. |
| Owner decisions D1–D9 | **Confirmed** with the values: D1 marks in release = yes · D2 gates as in §1.2 · D3 `panic = "abort"` = no · D4 linger 60 s + pre-warm = yes · D5 OS notification instead of the toast = no · D6 as written · D7 ask if G0 fails · D8 new crate `sx-shell-core` = yes · D9 close the five `idle-release` cases with the Rust soak tests = yes | D5 = no closes **C6** ("not requested", §10). |
| Which items may stay unproven? | **Pre-approved `NOT VERIFIED (owner)`:** G5 (Windows), Z6 (`.app`, needs R9-11), the Retina column of T1d, the MDM value check of S1, the `sudo fs_usage` cross-check of S1, the CI-on-GitHub proof of X1 and X3 | §13.3 lists the exact commands. They never count as done and never hold up a later step. |
| Which exceptions are pre-approved? | **None** of: design branches (L7 rename, G0 outcomes, C3/S3/G2 not built when B passes), measure-then-close items (C5, G3, Z2–Z4, S2 sub-steps, L8 step 2) | Each is a STOP (§12.3) or a verdict item (§12.4). The AI never decides them. |

### 0.6 Before the first step: two answers that remove the only early stops

D10 (F-HIST-11, A or B) and D11 (visual baselines) in §9 are needed by P0. The script can start without them, but P0.3 and P0.4
stop until they are given. Giving them now removes the stop.

**Revision 4: ask these in one message before E-00.** Each has a recommendation; none is an answer until the owner gives it.

| # | Question | Recommendation | Without the answer |
|---|---|---|---|
| D10 | F-HIST-11, A or B (§9) | A (`docs/plan/v5/03-implementation-status.md` §3 recommends it: the Electron pixels are the evidence) | STOP-1 at P0.3 |
| D11 | Which red visual baselines are approved. The id list is re-derived at P0.1: the UI parity work changed windows on purpose, so more than the four ids of §9 may be red (its last full run listed `visual_editor` 8, `visual_shell` 3, `visual_capture` 1) | decide per id after the side-by-side | STOP-2 at P0.4 |
| D12 | Confirm the Revision 4 contract additions: EC11, EC12, §12.1 rules 5 and 6, the borderline rule of §1.2, the ±1 MB check of E-02 (Appendix E.2) | confirm | they stay in the file, not accepted (EC2) |
| D13 | The 9 MB emoji table (`features/domain/editor/data/emoji-noto.tsv`, `include_str!`) is in the binary, so T4a's "today" is stale (B-25): measure it at E-09 and E-16, then shrink it (new work) or accept the larger binary | measure first, then ask | T4a hard gate at E-58 (STOP-9) |
| D14 | Execution mode: §4 rule 9 (TEST, IMPL and VERIFY agents; the orchestrator edits no file) or one agent doing everything directly (the mode of the UI parity work) | the owner's word per run | rule 9 and a direct run contradict each other |

---

## 1. Targets in detail: states, measures, gates

All numbers are **medians of 3 runs** (10 for latency) on a **plain release build** (`cargo build --release -p
sharex-desktop`, profile `release`: `codegen-units=1, lto="thin", strip=true`), launched with a fresh personal folder,
no other heavy app running. The e2e build is used only for logic and soak tests, never for absolute numbers.

### 1.1 States

| State | Definition |
|---|---|
| **S0 tray idle** | `-silent` **launched the way a user does (no `-multi`; scenario `idle-real`) with the tray seed of §13.4 RR-2** (`ShowStartScreen = false`: a fresh folder opens a 1000×752 start screen, C-11; that state is the scenario `idle-first-run`), tray icon shown, no window ever opened, no job running; measured 30 s … 5 min after start (the allocator needs about 30 s to settle today). `idle-tray` (`-multi -NSAppSleepDisabled YES`, the mode §2 measured) is the diagnostic that takes the single-instance path out |
| **S0′ after session** | S0 reached again 90 s after: 35 captures (15 × 1080p, 15 × 4K, 5 × 5760×2160) + editor open/close on a 4K picture + settings window open/close (e2e build, fake capture, relative); on the release build the same state is **RR-12**: 35 real captures + 5 wake/close cycles |
| **S1 window idle** | main window open, nothing running, 90 s after start |
| **S2 active** | a capture, a toast, the editor or an upload is running |
| **Down / Up** (design B) | UI stack (device, egui context, fonts, windows) absent / present |

### 1.2 Gates

| ID | Metric | State | Tool | Hard gate | Goal | Today [M] |
|---|---|---|---|---|---|---|
| T1a | physical footprint | S0 (`idle-real`), +30 s … +5 min | `footprint -p` | **≤ 40 MB** | **< 30 MB** | 52 MB flat, seeded tray-only (C-11, one run); 47–61 MB in the first-run state of §2 |
| T1b | footprint at +5 s | S0 (`idle-real`) | `footprint -p` | ≤ 60 MB | ≤ 40 MB | 112 MB first-run (§2: 102–113); 52 MB seeded tray-only |
| T1c | footprint after the session | S0′ | `footprint -p` | ≤ S0 + 3 MB | ≤ S0 + 1 MB | not measured on release (e2e: +1.8 GB after 35 captures) |
| T1d | footprint | S1, 1× / Retina | `footprint -p` | ≤ 55 / 70 MB | ≤ 45 / 60 MB | 73 MB at 100 s, still falling |
| T1e | growth over 50 window open/close cycles | B only | `footprint -p` | ≤ +2 MB | 0 | – |
| T2a | CPU time over 5 min | S0 | `ps -o time` delta (10 ms steps) and `top -l 2 -s 300` | ≤ 0.05 % (150 ms) | ≤ 0.01 % | `top` 10 s: 0.0 % |
| T2b | interrupt wakeups | S0, **real launch (no `-multi`)** | `top -stats idlew` | ≤ 1/s | ≤ 0.2/s | 110+ per 10 s (≈ 11/s); `-multi`: 1–2 per 10 s |
| T2c | egui frames in 5 s | S1, window open, no input | e2e `ui.inspect.frame` delta | 0 | 0 | not measured |
| T2d | threads in S0 | S0 | `ps -M` | ≤ 12 | ≤ 9 | 18–19 |
| T3a | start → tray ready | `-silent`, warm cache | `[perf] tray_ready` mark vs spawn time, p50 / p95 of 10 | ≤ 200 / 250 ms | ≤ 120 ms | e2e: control port 277 ms; release not measured |
| T3b | start → main window first frame | windowed start | `[perf] main_window_first_frame` | ≤ 300 ms (first launch ≤ 500) | ≤ 200 ms | e2e: 374–457 ms |
| T3c | idle → active, UI Down | secondary launch (no args) or tray click | marks `launch_received` → `main_window_first_frame` | ≤ 200 ms | ≤ 150 ms | – |
| T3d | idle → active, UI Up (linger) | same | same | ≤ 100 ms | ≤ 50 ms | e2e: 116 ms restore from tray |
| T3e | hotkey → overlay visible | 2 displays | `[perf]` `hotkey_pressed` → `overlay_first_frame` | ≤ 150 ms (architect §16) | ≤ 100 ms | **not measured on the current code**: RS1's 52 / 146 ms are the retired park design (F11); e2e with a fake capture passes the 150 ms case (2026-12-14); P4 adds the real-hotkey run (RR-5, run by the AI) |
| T3f | start CPU | `-silent` to +5 s | `ps -o time` | ≤ 0.30 s | ≤ 0.15 s | 0.45 s |
| T4a | stripped binary | – | `ls -l`, `strip` | **≤ 38 MB** | **≤ 30 MB** | 43.7 MB (43,745,768 B) at `e77f4460`; **stale since the 9 MB emoji table (B-25)** |
| T4b | compressed binary | – | `gzip -9`, `xz -9e` | ≤ 17 MB / ≤ 11 MB | ≤ 14 / ≤ 9 MB | 20.3 / 13.0 MB |
| T4c | `.app` on disk | – | `du -sk` | ≤ binary + 2 MB | – | needs R9-11 [NV] |
| T4d | no size regression | CI | `cargo xtask resource --check` | ratchet (X1) | – | – |

**Reading rule.** T1a, T1b, T2a and T2b are read on `idle-real` (the way users launch the app). A card may take its
before/after from `idle-tray` (the mode of §2, so deltas stay comparable), but the gate verdict is `idle-real`.

**Borderline rule (Revision 4, D12).** If the 3-run median of a hard gate lies within the ±10 % reproducibility band of E-09 around its limit (T1a: 36-44 MB), seven more runs are made (ten in all) before the verdict and the table shows min, median and max. The limit does not move and a median over it is a FAIL; the extra runs only keep a 2 MB noise from deciding. The same rule applies to every hard gate at E-58.

Windows numbers (study phase 4.4: glow backend 26–31 MB hello-world vs 90–142 MB DX12) are **not measured here**; track
G5 gives the owner the commands. Where a gate needs a Windows or Retina machine the card says **NOT VERIFIED (owner)**.

### 1.3 What "no CPU when idle" means in checks

1. S0: CPU delta over 5 min ≤ 150 ms, wakeups ≤ 1/s, with App Nap **off** (`-NSAppSleepDisabled YES`, the worst case) and
   once with it on.
2. S1 idle: the frame counter (`ui.inspect` `frame`) does not move for 5 s: no `request_repaint()` loop, no animation.
3. No production thread loops on `sleep`/`recv_timeout` with a period below 1 s when nothing is happening
   (`cargo xtask idle-audit`, X2; allow-list with a reason per entry).
4. Down (design B): the main thread blocks in the event loop; the only wake sources are tray/hotkey/IPC events and the
   kernel's next timer deadline.

---

## 2. Baseline (plain release build, measured for this plan)

Binary `target/release/sharex-desktop` built from `e77f4460` with `CARGO_PROFILE_RELEASE_STRIP=none` (symbols kept to
attribute size) in 3 m 07 s; the shipping size is the same build after `strip`. Machine and displays as in the header. One run
per mode (this plan's card P1 turns them into 3-run medians). Raw scripts: Appendix A.

### 2.1 Size

| Item | Value [M] |
|---|---|
| Binary with symbols | 52,224,240 B |
| **Binary stripped** (what `strip = true` ships) | **43,745,768 B (41.7 MiB)** |
| e2e binary for comparison (`target/e2e`) | 49,144,560 B (+5.4 MB: control channel, fakes, debug assertions) |
| `__text` / `__const` / `__eh_frame` / `__gcc_except_tab` / `__unwind_info` | 30.4 / 5.7 / 2.65 / 1.18 / 0.47 MB |
| `__DATA_CONST`, `__cstring` | 1.4 MB, 0.4 MB |
| gzip -9 / xz -9e | 20.3 MB / 13.0 MB |
| Dynamic libraries linked | 25, all system frameworks (`otool -L`); `onnxruntime` is loaded at run time (`ort` `load-dynamic`), not bundled |
| Embedded assets | fonts 2.0 MB (`NotoSans` 0.6, Arabic 0.23, Devanagari 0.24, Thai 0.04, Hebrew 0.03, Inter 0.88), 792 `.ftl` files in the repo; only each crate's English file is in the binary (`include_str!` of `i18n/en.ftl`, the `*_EN` constants); how the other locales ship is a packaging question for R9-11/Z6 |

Code size by defining crate (text symbols, 29.0 of 30.4 MB attributed; legacy and v0 names, generics count for the crate that
defines them): `core` 3.81, C/ObjC/system 2.11 (Skia and system objects), `sx_effects` 1.10, `alloc` 1.10, `naga` 0.87,
`sx_kernel` 0.85, `egui` 0.78, `wgpu_core` 0.62, `sx_feature_tasks` 0.59, `std` 0.58, `sx_feature_upload` 0.50, `sx_ui_kit` 0.48,
`sharex_desktop` 0.44, `sx_platform` 0.41, `hashbrown` 0.38, `rustls` 0.37, `russh` 0.37, `harfrust` 0.35, `sx_uploaders` 0.34,
`image_webp` 0.33, `serde_json` 0.31, `zune_jpeg` 0.29, `SkSL` 0.29 (Skia), `rxing` 0.28, `skrifa` 0.27 MB. **No crate dominates**:
the size is a long tail, so the levers are build settings (Z2) and removing duplicated generic code, not one big deletion.

### 2.2 Memory, threads, CPU (tray-only and windowed)

**Read C-11 first.** Every number in this section was taken from a fresh personal folder, which opens a start screen (state
`first-run`), so none of them is the tray-only state. Real runs of 2026-12-15 on the same release build, `-multi
-NSAppSleepDisabled YES -silent`, one run each: **seeded tray-only 52 / 52 / 53 / 52 MB** at +5 / +30 / +60 / +100 s (no window,
no spike); **first-run 112 / 112 / 102 / 97 MB**; first-run **without Screen Recording** (launchd) 66 / 65 / 72 MB at +5 / +30 /
+60 s. P4 repeats them with 3 runs on `$BASE`.

| Mode | +5 s | +15 s | +30 s | +60 s | +100 s | Notes |
|---|---|---|---|---|---|---|
| `-multi -silent` footprint (Malloc Large) | 102 MB (60) | 87 MB (46) | **47 MB** (7.7) | **48 MB** (7.7) | **48 MB** (7.7) | settles to the 7.7 MB font only |
| `-multi -silent` threads | 25 | 20 | 18 | 19 | 19 | |
| `-multi -silent` CPU time | 0.45 s | 0.46 s | 0.46 s | 0.49 s | 0.49 s | 0.03 s over 70 s idle |
| `-multi` (window) footprint (Malloc Large) | 119 MB (60) | 119 MB (60) | 119 MB (60) | 104 MB (46) | **73 MB** (15) | still falling at 100 s |
| `-multi` (window) CPU time / threads | 0.49 s / 25 | 0.49 s / 20 | 0.49 s / 20 | 0.49 s / 20 | 0.50 s / 20 | |

`top -l 2 -s 10` second sample: tray-only **0.0 % CPU, 2 idle wakeups, 0.0 power, 19 threads, 249 Mach ports**; window
**0.0 %, 1 wakeup, 20 threads, 325 ports**. File descriptors 42 (tray) and 43 (window).

Real launch **without `-multi`** (`-silent` only; the single-instance accept loop runs) [M, one run]:

| +5 s | +15 s | +30 s | +60 s | +100 s |
|---|---|---|---|---|
| 113 MB (Malloc Large 60) | 112 MB (60) | 97 MB (46) | 97 MB (46) | **61 MB** (10) |
| CPU 0.47 s, 26 threads | 0.49 s, 21 | 0.51 s, 21 | 0.55 s | 0.62 s, 21 |

`top -l 2 -s 10` second sample: **0.1 % CPU, 110+ idle wakeups in the 10 s window, 0.1 power, 21 threads, 327 ports**;
44 file descriptors. Against the `-multi` runs (0.0 %, 1–2 wakeups) the code differs by the single-instance accept loop
and its 20 ms sleep (F5), **but the launch flags also differ**: the `single` run of Appendix A passes `-silent` only, so it
also lacks `-NSAppSleepDisabled YES`, which the other two modes pass. Two variables changed, one run each: the table does
**not** isolate the accept loop. A 20 ms sleep alone predicts ≈ 50 wake-ups/s and ≈ 11/s were measured, which fits App Nap
coalescing the timer. The cause in code stands (the loop provably wakes every 20 ms), but **the size of the effect, 55–110×
more wakeups and 0.0015–0.0018 CPU-s per second instead of 0.001, is one confounded run and not C1's gain**: P1's
`idle-matrix` repeats the four flag combinations (3 runs each) before C1 claims a number.
`top` prints a `+` after a growing counter; P1 records the exact column meaning in its module doc. Three readings of this
table matter for the gates:

1. The same build is at 47 MB (+30 s) in one run and still at 97 MB (+60 s) and 61 MB (+100 s) in another: the allocator
   returns the start-up grab blocks late and not on a schedule. **The tray-idle baseline is therefore 47–61 MB depending on
   the run, and the gate must be read after the allocator has settled or been made deterministic (L4, L7).**
2. Real launch idle is **not** at 0: ≈ 11 wakeups/s and ≈ 0.15 % CPU, above the T2 gates (≤ 1/s, ≤ 0.05 %).
3. At +100 s the real launch is 13 MB above the `-multi` run (61 vs 48 MB) while Malloc Large differs by only 2.3 MB (10 vs **[Not reproduced 2026-12-19, Appendix F R5-4.]**
   7.7 MB): **about 10 MB sits outside the large blocks and no card names its owner** (L4 and L7 do not touch it; the
   missing `-NSAppSleepDisabled YES` may matter too). P4 records a `vmmap -summary` diff of `idle-real` and `idle-tray` at
   +100 s; L8 step 1 names the owners. This is why S0 and T1a are read on `idle-real` (§1.1).

### 2.3 Gaps to the gates

| Gate | Today | Gap |
|---|---|---|
| T1a tray idle ≤ 40 / < 30 MB | 47–61 MB | −8…−21 / −18…−31 MB |
| T2b wakeups ≤ 1/s (real launch) | ≈ 11/s | −10/s |
| T1b +5 s ≤ 60 MB | 102 MB | −42 MB |
| T1d window idle ≤ 55 MB (1×) | 73 MB at 100 s (falling) | ≥ −18 MB |
| T2d threads ≤ 12 | 18–19 | −7 |
| T3f start CPU ≤ 0.30 s | 0.45 s | −0.15 s |
| T4a binary ≤ 38 / 30 MB | 43.7 MB | −5.7 / −13.7 MB |

Not measured yet (P1 does): start → tray ready on release, idle → active, hotkey → overlay, 35-capture session on release,
Retina footprint, Windows.

---

## 3. Findings behind the cards

| ID | Finding | Evidence | Card |
|---|---|---|---|
| F1 | **Hypothesis:** the capture warm-up grabs every display at full size at start and drops the pictures (runs only if Screen Recording is granted; P3 confirms or names another owner) | `apps/desktop/src/capture_bridge.rs:249–260` (`capture_displays` with `display_ids: None`, "The pictures are dropped"); `apps/desktop/src/lib.rs:601`; Malloc Large 60 MB at +5 s = 3 × 14.1 + 7.9 MiB (the two display sizes to the byte) + the 7.5 MiB font [D]; 102 MB at +5 s then 47 MB [M]. **C-11 [M]:** the spike needs Screen Recording granted **and** a visible window; a seeded tray-only start never has it (52 MB flat) and a launch without Screen Recording peaks at 66 MB | L7 **Confirmed 2026-12-19 by P3: Appendix F R5-2.** |
| F2 | A 7.7 MB system font is read to the heap and stays | `crates/ui-kit/src/fonts.rs:146–160`; Malloc Large 7696 KB live at +60 s [M] | L6 |
| F3 | Toast and task preview load full-size files through egui loaders that cache forever; two full-frame copies per capture; pixels freed only on completion | report §3.1 C1–C6 | L1, L2, L3 |
| F4 | `release_idle` result dropped, no close hook | `crates/shell/src/lib.rs:442`, `viewports.rs:119–140`, `windows.rs:29–48` | L5 |
| F5 | The single-instance accept loop polls every 20 ms | `crates/platform/src/native/shell/single_instance.rs:29,202` | C1 **Size corrected 2026-12-19: Appendix F R5-3.** |
| F6 | The toast asks for a frame every frame; an immediate viewport redraws the whole app; 62 repaint call sites in UI crates (33 are `request_repaint_after`), 24 in `apps/desktop` | report C7–C8; `grep -rn request_repaint` | C2, C3 |
| F7 | 11 pool threads and 2 effect threads start eagerly; the CPU pool is a `rayon::ThreadPool` whose `build()` starts every worker and which has no on-demand start or idle exit, so a lazy pool means **replacing rayon** (it is used nowhere else) | `crates/kernel/src/runtime.rs:25`, `jobs/pool.rs:43,75,77`, `effects.rs:54`, `editor/src/effects_browser.rs:97`; `git grep rayon` | C4 |
| F8 | A real launch spawns **one `date` (+80–90 ms) and six `plutil` (+180–250 ms)** in its first 250 ms, also with a named personal folder [M, `kidwatch`, C-12]; the first draft said two `plutil`, skipped for a named folder (that holds only for `folder_policies`, two reads) | `apps/desktop/src/lib.rs:114–121`, `crates/platform/src/native/shell/policy.rs:181–192`, `features/domain/tools-screen/src/system/real.rs:154` (`date +%z`); the other callers of the policy source are traced by S1 step 0 | S1 |
| F9 | The whole Shell with ~43 window contents, 13 hubs and ~14 waker closures is built at start, even with `-silent` | `apps/desktop/src/lib.rs:445–650` | S2, B7 |
| F10 | About 24 production sites hold an `egui::Context`; `DesktopApp::logic` mixes kernel work with window commands | report §3.8; `apps/desktop/src/app.rs:1765–1830` | B1, B2, B3 |
| F11 | The **toast kinds with content and the dialog** are parked windows, created at the first root pass and only shown and hidden (`parked_kinds`, `render_parked_window`). The **region overlay is not parked**: since 2026-12-11 it is created on demand through `show_immediate` and draws nothing while the hub holds no request. ADR 0004 ("overlays parked") and RS1's 52 / 146 ms describe the retired design | `crates/shell/src/lib.rs:476–486,527–530`, `features/domain/capture/src/ui/overlay.rs:94–98`, `E2E-REPORT.md:70`, ADR 0004, RS1 | B8, G2, B10 |
| F12 | egui-wgpu asks for 2 frames of latency (3 drawables); the glyph atlas is as wide as the GPU limit (up to 16384 px) | `egui-wgpu-0.37.0/src/lib.rs:99`, `epaint-0.37.0/src/text/glyph_atlas.rs:221–224` | G1 |
| F13 | `catch_unwind` guards **12 production sites**: 3 macOS FFI sites, 5 in the kernel (command, after-commit hook, effect, event handler, job), 2 in the capture flow, 2 XPath wrappers. `panic = "abort"` turns a panic at any of them into a process abort | `hooks.rs:188`, `ml.rs:55,151`, `kernel/src/dispatcher/mod.rs:414,445`, `effects.rs:109`, `events.rs:109`, `jobs/mod.rs:175`, `features/domain/capture/src/flow.rs:163,216`, `libs/sxcu/src/xpath.rs:14`, `libs/uploaders/src/destinations/xml.rs:12` | Z2 |
| F14 | The e2e control bridge sits on eframe's hooks (input, accesskit, viewport commands) | `crates/control/src/bridge.rs`, `apps/desktop/src/e2e.rs:780–850` | B5 |
| F15 | The tests of S2, S3, G2, B6, B7, B9 assert app counters (`history_opened`, `window_contents_built`, `window_contents_dropped`, `gpu_surface_created`, `toast_requested`, `parked_windows`) that do not exist; `state.inspect` is the kernel store view, not a counter list. `ui.inspect.frame` does exist (T2c is measurable) | `docs/control-protocol.md:41` (`{version, slices, documents, active, blobs}`), `crates/control/src/bridge.rs:917`; no match for the names in `crates`, `apps` | P2b |
| F16 | The capture pixels change type at every hand-off: `Arc<[u8]>` (capture frame) → `Arc<Vec<u8>>` (blob) → `Vec<u8>` (pipeline store), so each hand-off is a copy and a move is impossible without a type change; `take_blob` runs while the blob table still owns its `Arc` | `crates/contracts/src/image.rs:33`, `crates/kernel/src/blobs.rs:19`, `libs/raster/src/image.rs:12`, `features/domain/tasks/src/pipeline/store.rs:586`, `features/domain/tasks/src/commands.rs:381` | L2 |

---

## 4. Rules for every card

1. **Spec first.** The card's *Spec* and *Accept* are the source of truth; tests come from them, then code. Do not change
   behaviour the card does not name (parity first, CLAUDE.md rule 4).
2. **Tests (owner's rules).** The fewest tests that drive the real behaviour and assert exact outcomes, hard-coded from
   the card. A test must be able to fail: show it **red on the current code for the right reason**, then green. After
   it is green, a **red check**: break the implementation on purpose, show the test fail, restore. Never edit a test or an
   expected number to pass; a wrong test is reported (card `blocked`). No sleeps that hide races: wait on `app.settle`,
   counters or marks. Never mock the thing under test (fakes only for the OS around it). No test restates a getter.
3. **Evidence.** Per task: criteria, method (E2E > integration > unit > manual), command, **verbatim output**, verdict PASS /
   FAIL / NOT VERIFIED (+ exact command for the owner). Final report per `docs/convention.md` §17.2.
4. **Numbers come from P1** (`cargo xtask resource`), on a release build, 3-run median, and the card records before/after in
   its handoff. A card that claims a gain it did not measure says **[E]**.
5. **Convention.** OS access only through `crates/platform` traits; `unsafe` only in `crates/platform/src/native` with
   `// SAFETY:`; argv only from library builders; a row in `docs/dependencies.md` for every new crate; step comments in the
   same edit (§7.1); no decisions in drawing code (§8); Fluent keys for text; no secrets or user content in logs or marks.
6. **UI parity.** A visible change (toast picture, overlay timing, window open) keeps the design: existing visual suites
   stay green and the owner signs a side-by-side for any screen whose look could change (toast, preview, overlay). Toast
   size stays fixed; long text goes to the main window (owner policy).
7. **Gates before merge:** `cargo build --workspace --all-targets`, `cargo xtask ci`, `cargo xtask trace --card <id>` only when
   it prints more than 0 checked ids (EC12: a `V6-*` card prints 0 today) and always the card's own `cargo test` command with its `N passed` line, `cargo xtask e2e --suite <name>` for UI/E2E cards, `cargo xtask resource --check` once P1 and
   X1 exist. Update `apps/desktop/tests/e2e/E2E-REPORT.md` for every E2E case added, changed or re-run (CLAUDE.md rule 9). `cargo xtask budget` fails only past a 20 % slack
   (`xtask/src/budget.rs`, `RUST_SLACK`): wherever a card says "within 5 %", its handoff shows the medians of the same
   bench before and after on the same machine and their ratio.
8. **Commits:** Conventional Commits, `Refs: V6-<id>`, **no co-author or AI trailer** (CLAUDE.md rule 8).
9. **Roles (owner contract):** one TEST agent writes the tests from the card and shows them red; one IMPL agent changes
   source files only; one VERIFY agent runs the red checks and re-runs every gate. The orchestrator reviews and re-runs
   commands; it does not edit project files.
10. **Handoff:** `docs/plan/v6/handoffs/<ID>.md` with the AGENT_PROTOCOL §5 template and the §17.2
    table; the Progress board (§10) row changes in the same commit.
11. **Execution contract.** §0.4 (EC1–EC10) and the script of §12 override anything in a card that is looser: a card is done
    only when every real-run proof line of its §12 row is shown PASS; `cargo xtask ci` alone is never the proof.

---

## 5. Cards

Format: **Depends** · **Files** (existing paths checked; *(new)* = created) · **Spec** · **Test first** (red now, why) ·
**Verify** · **Accept** · **Gain** (label) · **Risk / rollback**. A card lists only what it needs; "Report M#" points to the
shared step of the research report, "Study x.y" to the owner's phase table.

### 5.0 Track P0 · A green starting line (owner order, 2026-12-15)

#### P0 · Make `cargo xtask ci`, the full E2E run and the visual run green before any card starts
- **Depends:** E-00 · **Size:** M to L (the red list is re-measured in P0.1) · **Fit:** local-mac with the primary display at least 1300 px wide (2560 here) and the Mac unlocked and awake (`caffeinate -d`)
- **Why this card exists:** the last full run (`docs/plan/v5/03-implementation-status.md` §1, 2026-12-14) is **921 passed, 17 failed of 946**, plus the two F-HIST-11 cases that went red again after the revert (§3 of that file) and one flaky control test. Every card below says "`cargo xtask ci` green" and "no suite changes result"; on a red start line neither can be proven. The owner answered "fix the 17 first".
- **The 17 (2026-12-14) and their stated cause:** 12 display-width cases (`main_window_opens_at_the_saved_size_and_position`, `custom_uploader` 1080 vs 1120, `history_windows` 1080 vs 1300, `layout_parity` `s_ed_01`, 8 × `visual_editor`: the display then in use was 1080 px wide; the primary display is 2560 wide now); `visual_capture` `s_cap_01` (baseline unresolved); `visual_shell` `s_shell_01/02/03` (4.40 / 4.40 / 2.75 %: the design-kit font change of 2026-12-14, baselines waiting for the owner's `--update-baselines`); the `scrolling` options test (F-SCR-06, BLOCKED after three attempts: `Timed out waiting for the options in the saved settings; saved options Err(EOF while parsing a value)`).
- **Spec (sub-steps in this order; each that changes a file is its own commit):**
  - **P0.1 Freeze (no code).** Clean worktree at the base commit, own `CARGO_TARGET_DIR`. Run `cargo xtask ci`, `cargo xtask e2e` (full) and `cargo xtask e2e --visual`. Write `docs/plan/v6/handoffs/P0-red-list.md`: every failing test id with its failure text, grouped by cause. Run each failing suite a second time; a test that fails once and passes once is a flake and is listed as one.
  - **P0.2 The display-width group.** Expected to pass on the 2560 px primary display. Any that still fails is traced to its cause (which display the window opens on, which size the harness asks for) and fixed in the product or harness code. The expected values (1120, 1300 …) are not edited.
  - **P0.3 F-HIST-11 (D10).** Apply the owner's choice from `03-implementation-status.md` §3 to the two E2E cases and the `layout_history` expectations: **A** keeps the Electron layout (tile 250, picture 248) and the two ported cases expect 248; **B** keeps 250 for the picture and changes two `layout_history` expectations. Rule 9 forbids touching a test without the answer.
  - **P0.4 Visual baselines (D11).** For `s_cap_01`, `s_shell_01`, `s_shell_02`, `s_shell_03`: produce the side-by-side (actual, stored baseline, `docs/old_screenshot/<id>.light.png` and `.dark.png`, `docs/design/v2/sharex-design.html`) and the pixel-diff number. `--update-baselines` is run **only for the ids the owner has marked approved**. If the actual image differs from the old reference, the code is fixed instead and the baseline is left alone.
  - **P0.5 F-SCR-06.** Trace the options dialog's Save to `scrolling_host::save_options` (v5 §6 step 2). The saved file read back fails with `EOF while parsing a value`: find whether the write is missing, truncated or racing the read. Fix the root cause; the existing failing test is the red test. At most two root-cause attempts with evidence, then STOP-3.
  - **P0.6 The flaky control test** `control::the_running_app_answers_auth_inspect_and_quits_with_code_zero`: run it 10 times; if it fails once, find the race and fix it. No retry wrapper.
  - **P0.7 Close.** Run the three commands again and a second time in a row. Update `apps/desktop/tests/e2e/E2E-REPORT.md` with date, OS and counts.
- **Test first:** the failing tests are the red tests; each is shown red in P0.1 and green after its fix. Nothing new is written unless P0.5 or P0.6 finds a defect no test names.
- **Real-run proof (RP):** the E2E and visual runs are real runs of the e2e build of the app. P0.5 also: the scrolling options case passes and `ApplicationConfig.json` read back from the personal folder holds the saved options.
- **Accept:** [ ] `cargo xtask ci` exit 0; [ ] `cargo xtask e2e` 0 failed, counts pasted; [ ] `cargo xtask e2e --visual` 0 failed; [ ] the three commands green a second time in a row; [ ] the handoff lists every changed test, expected value and baseline file with the owner answer that allowed it (none without one).
- **Stops:** STOP-1 (D10 unanswered), STOP-2 (a baseline needs the owner), STOP-3 (F-SCR-06 or a flake not fixed after two attempts, or a red caused outside the code, such as a display setting).

### 5.1 Track P · Measure correctly first

#### P1 · `cargo xtask resource`: the measurement harness
- **Depends:** none · **Lane:** local-mac · **Size:** M
- **Files:** `xtask/src/resource/{mod,sample,scenario,report}.rs` *(new)*, `xtask/src/main.rs` (command list), `xtask/budgets/resource.toml` *(new)*, `xtask/tests/resource.rs` *(new)*, `docs/dependencies.md` (none expected: argv + std only).
- **Spec:**
  - Runs a built binary (`--bin`, default `target/release/sharex-desktop`; `--e2e` uses `target/e2e/...` and the control channel for scenarios that need it) in a fresh `SHAREX_PERSONAL_FOLDER` / `SHAREX_DOCUMENTS_FOLDER`, with `SHAREX_PERF=1` and `SHAREX_PERF_FILE=<tmp>`; arguments: `idle-tray` passes `-multi -NSAppSleepDisabled YES` (the mode §2 measured); `idle-real` passes `-silent` only (a user's launch: the single-instance loop runs and App Nap is on); `idle-matrix` varies the two flags independently. **Every scenario except `idle-first-run` seeds the tray state** (RR-2: `ShowStartScreen` false, after-capture job save-only) into the fresh personal folder before the launch (C-11, C-16).
  - Samples only through the OS and by argv, never a shell (convention §11.1): `footprint -p <pid>` (parse total and categories), `ps -o rss=,time=` and `ps -M` (CPU time in 10 ms steps, threads), `lsof -p` (file descriptors), `top -l 2 -s <n> -pid <pid> -stats pid,cpu,idlew,power,threads,ports` (CPU %, idle wakeups, power over a window). No sample is taken inside a CPU or wake-up measurement window (a `footprint` call may perturb the target; the baseline of §2 took samples at fixed times and the `top` window last).
  - Scenarios with fixed names: `start-silent` (spawn → mark `tray_ready`, CPU time, 10 runs, p50/p95), `start-window` (→ `main_window_first_frame`), `idle-real` (**the gate scenario**: footprint at +5, +15, +30, +60, +90 s, then a 5-min CPU/wakeup window), `idle-first-run` (the same without the seed: the start screen opens; the state §2 measured and the one in which L7's spike shows), `idle-tray` (the same with `-multi -NSAppSleepDisabled YES`: the diagnostic and the §2 baseline), `idle-matrix` (`-multi` on/off × `-NSAppSleepDisabled YES` on/off, 3 runs each, footprint at +100 s and a 60 s `top` window: separates the allocator, the accept loop and App Nap), `idle-window`, `wake-main` (second launch without arguments; marks `launch_received` → `main_window_first_frame`, from Down and from linger, 10 runs), `wake-capture` (e2e: fake hotkey → `overlay_first_frame`), `soak-35` (e2e: 35 captures + editor open/close ×5, footprint 90 s later), `size` (binary, `size -m` sections, gzip/xz, `.app` when present).
  - Output `target/resource/<scenario>.json` (schema in the module doc: `scenario, commit, os, machine, runs[], median, p50, p95`) and `target/resource/report.md`. `--check` reads `xtask/budgets/resource.toml` (one row per gate id of §1.2: `hard`, `goal`, `ratchet`) and exits 1 naming the metric when a hard gate or a ratchet is broken; goal misses are printed as warnings.
  - macOS only now; the sampler sits behind a `trait Sampler` so Windows (G5) adds a second implementation.
- **Test first** (`xtask/tests/resource.rs`, fixtures copied from real output in Appendix A):
  1. `reads_the_footprint_and_malloc_large_from_footprint_output`: the A.1 text of the research report → 105 MB, Malloc Large 58 MB (red: parser absent).
  2. `reads_cpu_wakeups_and_power_from_a_top_window`: the `top` row of §2.2 → cpu 0.0, idlew 2, threads 19.
  3. `check_names_the_metric_that_breaks_a_hard_gate`: results JSON with footprint 47 MB and a budget row `hard = 40` → exit code 1 and the line `T1a`; the same JSON with `hard = 50` → exit 0.
  4. `idle_matrix_runs_each_flag_combination_exactly_once` (the pure argv builder returns the four argument sets, no duplicate; red: scenario absent).
  5. `only_idle_first_run_leaves_the_start_screen_on` (the seed writer: every scenario's personal folder holds `"ShowStartScreen": false` except `idle-first-run`; red: seed absent).
  Red check: change the parser's unit (MB → KB) and the budget comparison; tests must fail.
- **Verify:** `cargo test -p xtask resource`; `cargo xtask resource --scenario idle-tray --runs 1` prints a table whose +30 s footprint is within ±1 MB of a manual `footprint -p <pid>` taken at the same second (show both outputs).
- **Accept:** [ ] the 9 release-build scenarios (`start-silent`, `start-window`, `idle-real`, `idle-first-run`, `idle-tray`, `idle-matrix`, `idle-window`, `wake-main`, `size`) run; [ ] the 2 `--e2e` scenarios (`wake-capture`, `soak-35`) run on the e2e build; [ ] `--check` exits 1 when `T1a` is set below today's value and 0 at the plan's gate; [ ] the doc comment lists the JSON schema.
- **Gain:** enables every other card. **Risk:** `top` wakeup units differ by macOS version: the card records the exact column meaning from one `top -l 2 -s 10` run in the module doc.

#### P2 · Perf marks in the app
- **Depends:** none · **Size:** S · **Fit:** local-mac (run), any (code)
- **Files:** `apps/desktop/src/perf.rs` *(new)*, `apps/desktop/src/lib.rs`, `apps/desktop/src/app.rs`, `crates/shell/src/lib.rs` (frame hook), `crates/kernel/src/observe.rs` (existing `Perf`, no change expected), `apps/desktop/tests/e2e/app_lifecycle.rs`.
- **Spec:** `Perf::from_env()` (exists: `SHAREX_PERF=1`, `SHAREX_PERF_FILE`; disabled = no-op, nothing written) is created once in `run` and kept in a `OnceLock`. Marks (static names, no user content): `main_entered` (first line of `run`), `kernel_ready` (after `compose_in`), `tray_ready` (after `TrayHost::new`), `ui_ready` (end of the window-loop creator), `main_window_first_frame` (first presented frame of the main window), `overlay_first_frame`, `toast_first_frame`, `launch_received` (a second launch's arguments arrive), `hotkey_pressed`, and for design B `ui_warming`, `ui_up`, `ui_down`. The harness measures from its own spawn time to the first appearance of a mark line in `SHAREX_PERF_FILE`.
- **Decision D1 (owner):** marks are compiled into release builds (no content, one `OnceLock` read when off). If refused: feature `perf-marks` and a build variant `perf` in `architect.md` §18; the harness then builds with it.
- **Test first:** `app_lifecycle.rs::a_silent_start_writes_the_start_marks_in_order` (e2e: start with `SHAREX_PERF_FILE`, `app.settle`, read the file: `main_entered` < `kernel_ready` < `tray_ready`, each exactly once) and `…::without_the_perf_variable_nothing_is_written` (same start, variable unset, file absent). Red: no marks exist.
- **Verify:** `cargo xtask e2e --suite app_lifecycle`; `SHAREX_PERF=1 SHAREX_PERF_FILE=/tmp/p target/release/sharex-desktop -multi -silent` then `cat /tmp/p`.
- **Accept:** [ ] marks present and ordered; [ ] nothing written when off; [ ] no mark text contains a path, title or setting value (the test greps for `/` and `=`).
- **Gain:** enables T3 gates. **Risk:** none.

#### P2b · App counters on the control channel (e2e build only) (F15)
- **Depends:** P2 · **Size:** S · **Fit:** any · **Owns** the counters that S2, S3, G2, B6, B7, B9 and X3 assert.
- **Files:** `apps/desktop/src/counters.rs` *(new)*, `apps/desktop/src/e2e.rs`, `crates/control/src/bridge.rs` (new method), `docs/control-protocol.md` (method table), `crates/e2e-client/src/` (accessor `app_counters()`), `apps/desktop/tests/e2e/app_lifecycle.rs`, `crates/control/tests/app_counters.rs` *(new)*.
- **Spec:** the method `app.counters` answers `{ counters: { <name>: u64 } }` with static names and no user content. A counter is a static atomic whose `bump(name)` / `set(name, value)` compiles to nothing without the `e2e` feature, so a release build has neither counters nor the method (invariant I14; `release_has_no_e2e` stays green). This card adds only the mechanism and registers the names at 0: `history_opened`, `window_contents_built`, `window_contents_dropped`, `gpu_surface_created`, `toast_requested`, `parked_windows` (a gauge). The card that owns an event adds its `bump` call and its test: S2 → `history_opened`, `window_contents_built`; S3 → `gpu_surface_created`; G2 → `parked_windows`; B6 and B7 → `window_contents_dropped`, `toast_requested`. `state.inspect` is not extended: it stays the kernel store view.
- **Test first:** `crates/control/tests/app_counters.rs::app_counters_lists_every_registered_name_at_zero` (red: the method is absent), `apps/desktop/tests/e2e/app_lifecycle.rs::app_counters_answers_after_a_silent_start` (e2e: the six names are present; values are asserted by the owning cards, not here). Red check: unregister one name, the test names it.
- **Verify:** `cargo test -p sx-control app_counters`; `cargo xtask e2e --suite app_lifecycle`; `strings target/release/sharex-desktop | grep -c 'app.counters'` → 0 on a plain release build.
- **Accept:** [ ] `docs/control-protocol.md` lists `app.counters`; [ ] `cargo xtask ci` (includes `release_has_no_e2e`) green; [ ] the release binary holds no `app.counters` string.
- **Gain:** enables the S2, S3, G2, B6, B7, B9 tests. **Risk:** none (e2e build only).

#### P3 · Allocation tracer for blocks ≥ 1 MiB
- **Depends:** none · **Size:** S · **Fit:** local-mac
- **Files:** `crates/platform/src/native/memory/trace.rs` *(new, `unsafe` with `// SAFETY:`)*, `apps/desktop/Cargo.toml` (feature `alloc-trace`, off by default, never in a shipped build), `apps/desktop/src/main.rs`.
- **Spec:** a `GlobalAlloc` wrapper over `System` that, for every allocation ≥ 1 MiB, appends `size, thread name, backtrace` to `SHAREX_ALLOC_TRACE_FILE` (re-entrancy guard in a thread-local; the backtrace is captured before the line is written). Build for symbols: `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only CARGO_PROFILE_RELEASE_STRIP=none cargo build --release -p sharex-desktop --features alloc-trace`; resolve with `atos`.
- **Test first** (`crates/platform/tests/alloc_trace.rs`, installs the tracer as the test binary's allocator): `logs_one_line_for_a_3_mib_allocation` (size ≥ 3,145,728, one line) and `ignores_a_900_kib_allocation`. Red: the module does not exist; red check: lower the threshold to 0, the second test fails.
- **Verify:** run the traced build three ways for 10 s each (first-run granted, tray-only seeded granted, first-run without Screen Recording through RR-9; E-05); write `docs/plan/v6/alloc-trace-start-up.md`: every ≥ 1 MiB allocation in the first 5 s with its top 6 frames, per run.
- **Accept:** [ ] the report names the owner of each of the 3 × 14.1 MiB and the 7.9 MiB blocks (expected: `DesktopWarmHost::call`, F1), or says "not found"; [ ] the feature is absent from `cargo tree -p sharex-desktop` without it.
- **Gain:** proves F1; feeds L7. **Risk:** tracing perturbs timing: never used for T3 numbers.

#### P4 · Baseline report on the release build
- **Depends:** P1, P2 · **Size:** S · **Fit:** local-mac
- **Spec:** run every P1 scenario on **`$BASE`** (the release binary frozen at E-08.0, `--bin`), `idle-matrix` and `idle-first-run` included (3 runs, 10 for latency), and write `docs/plan/v6/app-resource-baseline-release-macos.md`: commit, machine, displays, every §1.2 row with the measured value, the raw JSON path, and the NOT VERIFIED list (Retina, Windows, MDM, `.app`).
- **Accept:** [ ] every row of §1.2 has a "today" value or an explicit NOT VERIFIED with its command; [ ] numbers reproduce within ±10 % in a second run (show both); [ ] the report holds the `vmmap -summary` diff of `idle-real` against `idle-tray` at +100 s (the ≈ 10 MB outside Malloc Large, §2.2 reading 3), the verdict on C1's real size from `idle-matrix`, and the real-hotkey → overlay baseline of the current on-demand overlay (T3e; RR-5, ten presses, run by the AI).

#### P5 · Start-up profile (Instruments)
- **Depends:** P2 · **Size:** S · **Fit:** local-mac, run by the AI (`xctrace` works here, §13.1 PF-7; `sample` is unusable: it blocks dyld, report §3.6)
- **Spec:** build with line tables (`CARGO_PROFILE_RELEASE_DEBUG=line-tables-only CARGO_PROFILE_RELEASE_STRIP=none`), then
  `xcrun xctrace record --template 'Time Profiler' --time-limit 5s --launch -- target/release/sharex-desktop -multi -silent`
  and a second record without `-multi`. Write `docs/plan/v6/start-up-profile-macos.md`: wall-clock timeline of the main thread until
  `tray_ready` (top 15 frames by wall time, with the time spent waiting), and the same for threads other than main.
- **Accept:** [ ] the report explains where the first 200 ms go to within 20 ms (today: e2e control port 277 ms with 0.14 CPU-s, half unexplained); [ ] S1–S3 are sized from it.
- **Out of scope:** fixing anything.

#### P6 · Final measurement and report
- **Depends:** every card marked `done` or `skipped` · **Size:** S · **Fit:** local-mac
- **Spec:** re-run every P1 scenario on the release build of the final commit (3-run medians, 10 for latency) and write `docs/review/2026-12-23_2152_app-resource-final-release-macos.md`: the §1.2 table with baseline (§2), result, gate verdict PASS / FAIL / NOT VERIFIED, the cards that moved each number, and the owner's NOT VERIFIED commands (Windows, Retina, real hotkey, MDM, `.app`). Update `docs/reseach/memory-and-resource-reduction-macos.md` §0 with a pointer to it. The plan's progress board (§10) is closed in the same commit.
- **Accept:** [ ] every hard gate has a number; a failed hard gate names the card that owns it and what is left; [ ] numbers reproduce within ±10 % in a second run.

### 5.2 Track L · Memory comes back (leaks and retained blocks)

#### L7 · Capture warm-up without full-screen grabs (F1)
- **Depends:** P1 (P3 confirms) · **Size:** S · **Fit:** local-mac · **Study 1.7**
- **Step 0 (no code, P3):** name the owner of the four start-up blocks (14.1 MiB × 3, 7.9 MiB). Run the traced build twice, with Screen Recording granted to the launching terminal and without (`tccutil` is not used; the status is read the way `DesktopWarmHost::enabled` reads it). If the warm-up is the owner, the card below applies as written. If another start-up path is the owner (tray icon render, a first-frame image, the history thumbnails), this card is **renamed to that owner** and fixed the same way (no full-size buffer is created at start) **only after the owner approves it (STOP-4)**. Known before the step (C-11): the spike needs Screen Recording granted and a visible window; E-05 traces three states (first-run granted, tray-only granted, first-run without permission through RR-9). The red test below is then written against the real owner.
- **Files:** `apps/desktop/src/capture_bridge.rs:246–258` (`DesktopWarmHost::call`), `features/domain/capture/src/warmup.rs`, `crates/platform/src/capture.rs` (`DisplayCaptureRequest`), the macOS capturer behind it.
- **Spec:** the warm-up keeps its purpose (the first real grab is slow after start, resume and unlock) but never allocates a full display. Preferred: add `DisplayCaptureRequest::max_pixels: Option<u32>` (the capturer downsizes or crops before it hands the frame over; a warm-up asks for 64×64); the fake honours it. Fallback if the OS call itself allocates full-size inside the framework: warm **one** display (the smallest) and drop it at once, together with L4. Latency of the first real grab after start must not get worse (RS1 harness).
- **Test first:** `apps/desktop/tests/wiring_capture_warmup.rs::the_warm_up_asks_for_a_tiny_frame` (fake capturer records the request: `max_pixels == Some(64)` and `display_ids` set; red: `None`/`None` today) and `crates/platform/tests/contract/capture.rs::max_pixels_limits_the_frame` (fake and native suites). Red check: remove the limit in the capture code, the contract test fails.
- **Verify:** `cargo xtask resource --scenario idle-first-run`: footprint at +5 s (the seeded `idle-real` has no spike to remove, C-11); `vmmap -summary <pid>`: "Malloc Large (empty)" below 5 MB. Also first-grab latency: RS1-style 10 runs after a 30 s idle, before/after.
- **Accept:** [ ] T1b ≤ 60 MB in `idle-first-run` (today 112 MB); [ ] no Malloc Large (empty) block ≥ 4 MiB at +15 s; [ ] first capture after start not slower than +10 ms median; [ ] permission rule kept: no warm-up without Screen Recording granted (real proof: RR-9, a launchd run without permission).
- **Gain:** −40 to −55 MB at +5 s; steady state 0 with a settling allocator, deterministic with L4 **[E]**. **Risk:** the OS-side set-up the warm-up buys may need a real frame: then keep the fallback and accept one small block.

#### L6 · Map the system font instead of reading it (F2)
- **Depends:** P1 · **Size:** S · **Fit:** local-mac · **Report M2 · Study 1.6**
- **Files:** `crates/platform/src/fs.rs` (new trait `FileMapper`), `crates/platform/src/fake/` (fake: `Vec`-backed), `crates/platform/src/native/memory/map.rs` *(new; prefer the `memmap2` crate behind the trait, which keeps our own `unsafe` to one `// SAFETY:` block and needs a row in `docs/dependencies.md`; direct `libc::mmap`/`munmap` only if the dependency is refused)*, `crates/ui-kit/src/fonts.rs:146–160` (`get_system_ui_font`), the composition root that passes the mapper.
- **Spec:** the 7,872,432-byte `SFNS.ttf` is mapped, not copied; `Blob` wraps the mapping (`Arc<dyn AsRef<[u8]> + Send + Sync>`), dropped when the font definitions are dropped (design B drops them at teardown). Clean file pages are not in the footprint. Fallback to the bundled Inter when mapping fails (as today when the read fails).
- **Test first:** `crates/platform/tests/contract/file_map.rs::a_mapped_file_equals_a_read_file` (fake and native); `crates/ui-kit/tests/fonts.rs::the_system_font_is_not_copied_to_the_heap` (counting allocator in the test binary: allocated bytes during `definitions_for_app(&mapper)` < 1 MiB; red today: 7.9 MB). Red check: make the mapper read into a `Vec`, the second test fails.
- **Verify:** `cargo xtask resource --scenario idle-tray`: Malloc Large at +60 s from 7696 KB to ≈ 0.
- **Accept:** [ ] footprint S0 −7 MB or more; [ ] text renders identically (visual suite `cov_d_*` green, no baseline edited); [ ] RSS may stay (file-backed) — footprint is the gate.
- **Gain:** −7.7 MB **[M on the allocation, D on the footprint]**.

#### L4 · Large allocations outside malloc (deterministic return)
- **Depends:** P1 · **Size:** M · **Fit:** local-mac · **Report M1 · Study 1.4**
- **Files:** `crates/platform/src/native/memory/large.rs` *(new)* + `mod.rs`, `apps/desktop/src/main.rs` (`#[global_allocator]`), `docs/dependencies.md` (a `libc` row if the crate is not yet a direct dependency), `docs/convention.md` §7 note on the allocator.
- **Spec:** a `GlobalAlloc` over `System`: requests ≥ **1 MiB** with alignment ≤ the page size go to `mmap(MAP_ANON|MAP_PRIVATE)` / `munmap`; `alloc_zeroed` returns the fresh zero pages without a memset; `realloc` between the two classes allocates, copies, frees; everything else is `System`. No env switch in release. Windows (`VirtualAlloc`) is added by G5 after a measurement there; Linux unchanged until measured **[NV]**.
- **Test first** (`crates/platform/tests/large_alloc.rs`, the wrapper installed as the test binary's allocator, footprint read with `proc_pid_rusage` in a test-only `unsafe` helper):
  1. `a_64_mib_block_is_returned_at_once`: allocate and touch 64 MiB, drop, footprint falls by ≥ 56 MiB within 200 ms. **Red on `System` first** (the research probe kept the block; if this test is green on `System`, stop: the premise is wrong, report it).
  2. `realloc_keeps_the_bytes_across_the_threshold` (1 MiB → 8 MiB → 512 KiB, contents compared).
  3. `a_64_kib_aligned_request_still_works` (alignment above the page size falls back to `System`).
  Red check: set the threshold to `usize::MAX`, test 1 fails.
- **Verify:** `cargo xtask resource --scenario idle-tray` three times: footprint at +30 s identical within ±2 MB across runs (today the allocator frees at +15 s in one run and not at +60 s in another, §2.2); `--scenario soak-35`.
- **Accept:** [ ] T1b/T1a stable across 3 runs; [ ] `vmmap -summary`: Malloc Large (empty) 0; [ ] the imaging benches of `xtask/budgets/imaging.toml` (`cargo xtask budget`: 4K PNG/JPEG encode, 1080p effects) within 5 % of before (mmap/page-fault cost on big buffers).
- **Gain:** removes allocator-dependent variance and the retained tail after sessions (e2e bench: 203 MB plateau, 2 GB after captures) **[E]**; steady S0 gain small on release. **Risk:** a copy per doubling of a growing 1–64 MiB `Vec` (no `mremap`): measured by the benches; raise the threshold to 4 MiB if they regress.

#### L1 · Thumbnails, never full-size files, in egui
- **Depends:** P1 · **Size:** M · **Fit:** any (logic), local-mac (visual) · **Report M3 · Study 1.1**
- **Files:** `features/core/notifications/src/ui/{logic,render}.rs` (`picture_uri`, `egui::Image::new(uri)` at `render.rs:110`), `features/domain/tasks/src/ui/{logic,render}.rs` (`file_uri`, `render.rs:209`), `crates/ui-kit/src/thumb.rs` *(new: `ThumbCache`)*, `features/domain/tasks/src/pipeline/*` (thumbnail made from the pixels the pipeline already holds), `features/domain/main-window` picture loader (`ui/pictures.rs`, check it already downscales).
- **Spec:** (1) A 192 px max-edge thumbnail is made **once** per capture from the in-memory pixels and kept as bytes with the task; the toast and task lists use it. (2) The task preview pane uses a preview image (max edge = pane size, at most 1024 px) decoded on demand by a job. (3) No code hands a file larger than 1 MP to egui. (4) `ThumbCache` in `ui-kit` owns every egui image URI the UI creates: byte budget **24 MB**, LRU, `ctx.forget_image(uri)` on eviction, a window's entries are dropped by `ThumbCache::forget_owner(window)`, which L5 calls from `on_release` (L1 creates the method and tests it directly). (5) `ctx.options_mut(|o| o.reduce_texture_memory = true)` (`egui::Options`, egui 0.37 `memory/mod.rs:323`, default `false`; after a texture is made the loaders forget the source bytes and the decoded image, `load/texture_loader.rs:90–100`), set where the context is created (G1). (6) The toast looks the same at its fixed 96 px slot.
- **Test first:** `features/domain/tasks/tests/ui.rs::the_preview_never_loads_the_full_file` (kittest: a 3840×2160 PNG fixture, render the pane, sum `byte_size()` of `ctx.loaders().image` and of the texture manager < 4 MiB; red today ≈ 33 MB + file) and `apps/desktop/tests/e2e/idle_release.rs::thirty_five_captures_grow_the_footprint_by_at_most_20_mb` (e2e build, fake capture, the 35-capture mix of §1.1, `footprint` 90 s after, ≤ S0 + 20 MB; red today: +1.8 GB). Red check: route the toast back to `file://` and watch both fail.
- **Verify:** `cargo test -p sx-feature-tasks --features ui ui`; `cargo xtask e2e --suite idle_release`; `cargo xtask e2e --visual` (toast and preview baselines unchanged); `cargo xtask resource --scenario soak-35 --e2e`.
- **Accept:** [ ] soak growth ≤ 20 MB; [ ] visual suites green with **no baseline file changed**; [ ] owner side-by-side of the toast and the preview pane (owner rule); [ ] xtask check X2 `no-file-uri` green.
- **Gain:** +1.8 GB → < +20 MB over 35 captures **[E from F3; E2E proves]**. **Risk:** a thumbnail shown larger than 192 px looks soft: the preview pane uses the larger image.

#### L2 · Share the capture buffer: no copy between the capture, the blob and the pipeline (F16)
- **Depends:** P1 · **Size:** M (was S: a type changes in three crates) · **Fit:** any · **Report M5 · Study 1.2**
- **Why the first draft ("move the `Vec`, `Arc::try_unwrap`") could not work [C, verified]:** the pixels are `Arc<[u8]>` in the capture frame (`crates/contracts/src/image.rs:33`), `Arc<Vec<u8>>` in the kernel blob (`crates/kernel/src/blobs.rs:19`) and an owned `Vec<u8>` in `sx_raster::RgbaImage` (`libs/raster/src/image.rs:12`). An `Arc<[u8]>` cannot become a `Vec` or an `Arc<Vec<u8>>` without a copy, so there is no `Vec` to move; and `take_blob` runs while the blob table still owns its own `Arc` (the blob is released afterwards, `features/domain/tasks/src/commands.rs:381`), so `Arc::try_unwrap` there can never succeed.
- **Files:** `crates/kernel/src/blobs.rs` (`BlobData::Rgba.bytes: Arc<[u8]>`; reader at `:129`), `features/domain/capture/src/commands/mod.rs:255–260,344–349` (`Arc::clone(&image.data)`, no `.to_vec()`), `features/domain/pin/src/feature.rs:328` (reader), `features/domain/tasks/src/pipeline/store.rs:586` and the store's pixel slot, `libs/raster/src/image.rs` (a shared read view and one copy-on-write accessor), `crates/kernel/tests/store_blobs.rs`.
- **Spec:** **Step 0 (no code):** list every consumer of a task's pixels in the pipeline (`git grep -n "put_image\|get_image\|take_image" features/domain/tasks`) and mark each *read* (save, clipboard, upload, thumbnail) or *mutate* (effects, annotations, crop); the list decides the exact store API. Then: (1) `BlobData::Rgba.bytes` becomes `Arc<[u8]>` (this type change is not optional); the capture hands its `Arc` to the blob, a pointer copy. (2) The pipeline store keeps the pixels as that shared `Arc<[u8]>`; `take_blob` clones the `Arc`, no byte is copied. (3) A step that mutates gets its own buffer through **one** copy-on-write at the first mutating step (the one copy that cannot be avoided); read-only steps share. (4) `BlobData::Encoded` stays `Arc<Vec<u8>>`. The blob's lifetime and the order of events are unchanged (released after the copy event, `commands.rs:381`).
- **Test first:** `features/domain/tasks/tests/pipeline_copy.rs::a_4k_capture_adds_one_frame_until_a_step_mutates` and `…::the_first_mutating_step_adds_exactly_one_more_frame` (a counting allocator tracks peak live bytes while the fake capture → pipeline path runs; peak ≤ 1 frame (33.2 MB) + 6 MB with save, clipboard and upload only, and ≤ 2 frames + 6 MB when an effect runs; red today ≈ 3 frames), `…::a_mutating_step_never_changes_the_shared_original` (the blob's bytes are equal before and after an effect), `crates/kernel/tests/store_blobs.rs::an_rgba_blob_shares_the_buffer_it_was_given` (the capture's `Arc::strong_count` rises by 1 and no byte is copied; red: the field is `Arc<Vec<u8>>`). Red check: reintroduce `.to_vec()`; the first and fourth tests fail.
- **Verify:** `cargo test -p sx-feature-tasks --test pipeline_copy`; `cargo test -p sx-kernel --test store_blobs`; `cargo test -p sx-feature-pin`; `cargo test -p sx-raster`; e2e `capture_kinds` and `pipeline` suites green.
- **Accept:** [ ] peak per 4K capture on the read-only path −66 MB, on the mutating path −33 MB **[D 2 × 33.2 MB; 1 × 33.2 MB]**; [ ] bench "one 4K capture" footprint delta ≤ +39 MB on the read-only path (bench today: +78 MB); [ ] the effects and raster tests pass **unedited**; [ ] X2 check 5 (`no-large-vec-clone`) flips to enforcing in this card's commit.
- **Gain:** −33 to −66 MB peak per 4K capture **[D]**. **Risk:** a mutating step that forgets its own buffer would change a shared one: the third test is the proof; do not weaken it. L3 builds on this card.

#### L3 · Keep the file and a thumbnail, drop the raw pixels once nothing needs them
- **Depends:** L1, L2 · **Size:** M · **Fit:** any · **Study 1.3**
- **Files:** `features/domain/tasks/src/pipeline/{complete,store}.rs` (release at `complete.rs:252–254` only on `Completed`), `features/domain/tasks/src/lib.rs:221`.
- **Spec:** after the "save to file" step the file is the source of truth (persist before risk, convention §11.4 unchanged). Step 1 of the card lists every consumer of `take_blob` after save (clipboard, upload, effects, editor). A consumer that needs pixels takes them from the saved file or from an `Encoded` blob on demand; the raw RGBA is released when the last step that needs it ends, **including for a failed task** (the file exists, a retry reloads it). Per task: 8–33 MB → about 0.1 MB (thumbnail) **[E]**.
- **Test first:** `features/domain/tasks/tests/pipeline_release.rs::a_failed_upload_keeps_the_file_and_holds_no_pixels` (fake upload fails; assert the saved file exists with the exact bytes and `pipeline.held_bytes() == 0`; red today: pixels kept for the retry) and `…::a_retry_reads_the_saved_file` (second attempt succeeds and uploads identical bytes). Red check: skip the release, the first test fails.
- **Accept:** [ ] the §11.4 safety invariants still green (`cargo test -p sx-feature-tasks safety`); [ ] E2E `pipeline` suite green; [ ] 35-capture soak footprint ≤ S0 + 10 MB.
- **Risk:** "never lose a capture": the tests above are the proof; do not weaken them.

#### L5 · Release on close, driven by the idle clock (F4)
- **Depends:** P1 · **Size:** S · **Fit:** any · **Report M7 · Study 1.5**
- **Files:** `crates/shell/src/windows.rs` (`WindowContent::on_release(&mut self, ctx)` default no-op), `crates/shell/src/lib.rs:442` (use the list `release_idle` returns), `features/domain/editor/src/ui/{window,window_host}.rs` (`preview_texture`, `texture`), `features/domain/tools-video/src/ui/player.rs`, `features/domain/main-window` pictures, every window that holds a `TextureHandle`.
- **Spec:** 60 s after a window closes, `Shell::logic` calls `on_release` on its content: textures and decoded images are dropped, the URIs it owns in `ThumbCache` are forgotten (`ThumbCache::forget_owner(window)`, created by L1). State that the user would miss (form fields) stays.
- **Test first:** `crates/shell/tests/shell.rs::a_window_closed_for_60_s_is_told_to_release` (fake clock; red: never called), `features/domain/editor/tests/ui.rs::releasing_the_editor_frees_its_textures` (`ctx.tex_manager().read().num_allocated()` drops to the pre-open count). Red check: stop calling the hook.
- **Accept:** [ ] after editor close + 90 s the footprint is ≤ S0 + 5 MB (bench: +133 MB plateau on e2e); [ ] no `TextureHandle` survives the release (test above).

#### L8 · Measure-first diet of the small stuff (report M8)
- **Depends:** P3, P4 · **Size:** S to M, **only the parts a number justifies** · **Fit:** local-mac
- **Spec:** the report found three residues no card above explains: ≈ 37,000 small Rust-heap allocations, ≈ 4.4 MB of ColorSync, and 5.7 MB of dirty binary data pages (against 1.7 MB in a bare probe). Step 1 (no code): at S0 on the release build run `heap -s <pid>` (size classes), `vmmap -summary` (ColorSync, `__DATA` dirty), and the P3 tracer lowered to 64 KiB for the first 5 s; write `docs/plan/v6/small-allocations-start-up.md` with the top 10 owners of each residue. Step 2: for each owner larger than 1 MB that is not needed in tray mode, one fix card is added to this track (lazy init, `OnceLock`, smaller table, compact type), each with its own red test on the owner's size and a before/after footprint. Candidates the report named: ColorSync (colour-managed `CGImage` use at start: the tray icon render or the warm-up grab, so it may vanish with L7), `static` tables with relocations in `__DATA` (check with `size -m`, `vmmap`), `HashMap`s built at start for the 43 window contents (S2c).
- **Accept:** [ ] the report exists with named owners; [ ] each follow-up card lists its measured saving; [ ] no change is made without a number.
- **Gain:** −3 to −8 MB at S0 **[E from the report]**.

### 5.3 Track C · CPU and wake-ups: nothing runs when nothing happens

#### C1 · Single-instance accept without polling, and the idle-loop audit (F5)
- **Depends:** P1 · **Size:** S · **Fit:** any (Unix socket), Windows pipe **[NV owner]** · **T2b**
- **Files:** `crates/platform/src/native/shell/single_instance.rs:27–31,193–205` (`ACCEPT_POLL`, `accept` + `sleep(20 ms)` loop), its stop path (`stop` flag, `Primary`), contract tests `crates/platform/tests/contract/single_instance.rs`; audit sites: `crates/platform/src/native/shell/watcher.rs:210` (`recv_timeout(QUIET_WINDOW)`), `crates/platform/src/native/common/net/{watch.rs:36,http.rs:175,oauth.rs:169}` (`POLL` slices, live only during a request).
- **Spec:** the listener is **blocking** (`ListenerNonblockingMode::Neither`); the accept thread sleeps in the kernel until a peer connects. `stop` sets the flag and then connects once to the primary's own socket to wake the accept (the woken loop sees the flag and ends; the socket file is removed as today). Behaviour kept: argv in order, `ok` acknowledgement, stale socket recovery after `kill -9`, one forward delivered before `forward` returns. Audit (same card): the watcher delivery thread blocks on `recv()` while its batch is empty and uses `recv_timeout(QUIET_WINDOW)` only while events are pending; the three net poll loops are bounded by a request (no change) and listed in the allow-list of X2. `hooks.rs:112` (2 ms) and `permissions.rs:72` (40 ms) are shutdown/one-shot waits (allow-list, reason in the entry).
- **Test first:** `crates/platform/tests/contract/single_instance.rs::the_accept_thread_does_not_wake_while_nothing_connects` (native only: after `claim`, read the accept thread's CPU time with `thread_info` in a test-only helper, wait 2 s, delta ≤ 5 ms; red today ≈ 40 wake-ups/s ⇒ tens of ms — if the delta is already ≤ 5 ms the premise is wrong, stop and report), `…::stop_returns_within_100_ms_and_removes_the_socket`, `…::forwards_arrive_in_order_after_the_change` (the existing ordering test must stay green unedited). Watcher: `crates/platform/tests/contract/watcher.rs::an_empty_batch_blocks_without_a_timeout` (fake clock through the `QUIET_WINDOW` constant made a parameter of the loop). Red check: restore the 20 ms sleep, the first test fails.
- **Verify:** `cargo test -p sx-platform single_instance watcher`; `cargo xtask resource --scenario idle-real` (real launch, `top` window 5 min).
- **Accept:** [ ] T2b ≤ 1 wake-up/s at the real launch (today 110+ per 10 s); [ ] T2a CPU ≤ 0.05 %; [ ] the launch and single-instance suites (`app_lifecycle`, `w3_int_launch`, `apps/desktop/tests/launch_router.rs`) green; [ ] `cargo xtask resource --check` fails if the 20 ms sleep returns.
- **Gain:** ≈ −10 wake-ups/s, −0.1 % CPU at tray idle **[M on the cause, E on the result]**. **Risk:** the wake-up connection must not be mistaken for a user launch: the serve path ignores a connection that sends no line within the ACK timeout (test in the same suite).

#### C2 · Repaint contract: nobody asks for a frame without a reason (F6)
- **Depends:** P1 · **Size:** M · **Fit:** any · **Report M4 · Study 2.1**
- **Files:** `crates/ui-kit/src/repaint.rs` *(new: `RepaintPolicy`)*, `crates/shell/src/lib.rs:56,399,428–445` (`PROGRESS_REPAINT = 16 ms`, `schedule_repaint`), `features/core/notifications/src/ui/window.rs:98` (toast), `features/domain/tasks/src/ui/after_upload.rs:664`, `features/domain/capture/src/ui/overlay.rs:693`, the other ~30 call sites listed by `grep -rn 'request_repaint()' features crates` (62 in UI crates: 33 are `request_repaint_after`, the rest are bare).
- **Spec:** (1) A frame is requested only for: input (egui does it), an animation with a deadline, a task or progress that changed, or a result that arrived. (2) Animations use `request_repaint_after(period)` with the period of the animation: toast fade **33 ms (30 fps)**, progress bars 100 ms (bar moves visibly at 10 fps; the 16 ms `PROGRESS_REPAINT` becomes a constant per use, not a global), spinners 50 ms. (3) A toast whose lifetime has not changed paints nothing between state changes. (4) The ones that today call a bare `ctx.request_repaint()` from `ui()` are replaced by the change that makes the request unnecessary or by a deadline. (5) After the last animation ends no frame is requested (`ctx.has_requested_repaint()` false for the next second). Behavioural parity: the fade looks the same on the design checklist; the visual suite baselines stay.
- **Test first:** `crates/shell/tests/repaint.rs::an_idle_shell_requests_no_repaint` (kittest harness runs 120 frames at fixed dt with no input; count `ctx.has_requested_repaint()`/`repaint_delay`; red today: the toast kinds and parked windows ask), `…::a_toast_fade_asks_every_33_ms_and_stops` (exact deadline values from the policy, fake clock), `apps/desktop/tests/e2e/idle_frames.rs::five_seconds_after_start_no_frame_is_drawn` (e2e: `ui.inspect` frame counter delta == 0 over 5 s with the main window open, then with a toast open until it expires, then 5 s again). Red check: put `request_repaint()` back in `after_upload.rs`; the e2e test must fail naming the counter.
- **Verify:** `cargo test -p sx-shell repaint`; `cargo xtask e2e --suite idle_frames`; X2 `no-bare-repaint` (below) green.
- **Accept:** [ ] T2c = 0 frames in 5 s in S1 and with every window kind open once; [ ] fade at 30 fps (frame spacing 33 ± 5 ms in the E2E trace); [ ] CPU of an open idle window ≤ 0.05 % (release, `top`); [ ] visual suites unchanged.
- **Gain:** idle-window CPU to ≈ 0, and the parked-toast 60 Hz wake-ups gone **[E]**. **Risk:** a UI that relied on the accidental redraw (a stale label) shows stale content: the E2E suites catch it; each fixed site carries a test naming the event that now triggers its frame.

#### C3 · Separate windows are deferred viewports, not immediate ones (F6)
- **Depends:** C2 · **Size:** M · **Fit:** local-mac (visual) · **Report R1 · Study 2.2**
- **Files:** `crates/ui-kit/src/viewport.rs` (`show_immediate` and its creation-pass workaround that reads eframe internals), `crates/shell/src/{viewports,windows}.rs`, the window hosts `features/domain/*/src/ui/window.rs`.
- **Spec:** every window that is not the main window is a **deferred** viewport: its own callback runs only when that window needs a frame, so a progress bar in the toast no longer redraws the main window and the 40 other windows' content. State shared with the callback lives in `Arc<Mutex<…>>` owned by the window content (the Shell state it already has). This card is **skipped if B4 lands first** (design B draws each window on its own surface and gets the same effect); decide at the B0 gate.
- **Test first:** `crates/shell/tests/viewports.rs::a_toast_repaint_does_not_run_the_main_window_pass` (counts passes per viewport id over 60 toast frames; red today: main pass count > 0).
- **Accept:** [ ] main-window passes during a 60-frame toast = 0; [ ] window creation/ordering E2E (`app_windows`, `shell_app_windows`) green; [ ] `show_immediate` creation-pass workaround deleted or documented as still required.
- **Gain:** CPU while a toast shows ≈ −50 % **[E]**.

#### C4 · A lazy worker pool that replaces rayon; idle workers leave (F7)
- **Depends:** P1 · **Size:** M (was S: rayon goes) · **Fit:** any · **Report M6 · T2d**
- **Files:** `crates/kernel/src/jobs/pool.rs:30–95` (`IoPool`, `Pools`; the `rayon::ThreadPoolBuilder` at `:75`), `crates/kernel/src/runtime.rs:23–27` (`RuntimeConfig`), `crates/kernel/src/effects.rs:53`, `features/domain/editor/src/effects_browser.rs:96`, `crates/kernel/Cargo.toml` and the root `Cargo.toml` (`rayon` removed), `docs/dependencies.md:19` (the `rayon` row), `docs/architect.md` (lines 165, 467, 796, 1199, 1282 say "rayon": reworded to "CPU pool").
- **Why a replacement, not a tweak [C, verified]:** `rayon::ThreadPoolBuilder::build()` starts all `num_threads` workers at once, and a `rayon::ThreadPool` can neither start a worker on demand nor let an idle one exit. `git grep rayon` finds it only in `jobs/pool.rs`, so nothing else depends on it. "0 workers, 30 s exit" cannot be built on rayon.
- **Spec:** one small `WorkerPool` (task queue + condvar, a `max` and an idle timeout) serves both pools: CPU with `max = cpu_threads`, I/O with `max = 4` (replacing `IoPool`'s four fixed threads and its shared-receiver mutex). It starts with **0 workers**; queuing a task spawns a worker when none is idle and fewer than `max` run; a worker with no task for **30 s** exits. Thread names stay (`sx-cpu-N`, `sx-io-N`). Effects (`sx-effects`) and effects-browser (`editor-effect-preview`) threads start on first use. Job semantics are unchanged: priorities, cancel and ordering live in `JobManager`, and a panic inside a job already becomes the job's failure completion (`catch_unwind` at `crates/kernel/src/jobs/mod.rs:175`, invariant I9); a panic that still reaches the pool is caught by the worker (logged without content) and the worker keeps serving.
- **Test first:** `crates/kernel/tests/pools.rs::a_new_runtime_has_no_pool_threads` (count threads named `sx-*` through a platform helper: 0), `…::a_burst_of_8_tasks_starts_at_most_8_workers_and_they_leave_after_idle` (fake clock injected into the pool: after 30 s the count is 0), `…::a_task_is_never_dropped_when_the_last_worker_exits` (race test: submit exactly while the worker times out, 1,000 rounds, all tasks run), `…::a_panic_that_reaches_the_pool_does_not_kill_the_worker` (a raw task panics, the next task still runs). Red today: 11 threads at construction. Red check: remove the exit rule.
- **Verify:** `cargo test -p sx-kernel pools`; full E2E smoke (`cargo xtask e2e --suite app_lifecycle --suite pipeline_flows` (`--suite` is repeatable)); `ps -M` at S0; `grep -n rayon Cargo.toml crates/kernel/Cargo.toml` → no match (a dependency of a dependency may still pull it in; that is not this card's concern).
- **Accept:** [ ] T2d ≤ 12 threads at S0 (today 18–19); [ ] start CPU −0.01 s or more (T3f); [ ] benches of the CPU pool (`cargo xtask budget`) within 5 % (before/after medians, §4 rule 7); [ ] `rayon` is gone from the workspace's own manifests and from `docs/dependencies.md`.
- **Gain:** −11 threads at idle, ≈ −8 MB of thread stacks reserved but only ≈ −1 MB resident **[E]**.

#### C5 · Background threads run at a low QoS (Study 2.4)
- **Depends:** C4 · **Size:** S · **Fit:** local-mac
- **Files:** `crates/platform/src/native/macos/qos.rs` *(new, `pthread_set_qos_class_self_np`, `// SAFETY:`)*, `crates/platform/src/process.rs` (new `ThreadQos` trait, fake records calls), `crates/kernel/src/jobs/pool.rs`.
- **Spec:** worker threads of the CPU pool run at `QOS_CLASS_UTILITY`, the I/O pool and the watcher at `QOS_CLASS_BACKGROUND`; the UI thread and the capture path stay user-interactive. Windows maps to `SetThreadPriority`/EcoQoS in G5 **[NV]**.
- **Test first:** `crates/platform/tests/contract/qos.rs::a_worker_reports_the_requested_class` (native: `pthread_get_qos_class_np`), `crates/kernel/tests/pools.rs::workers_are_started_with_the_pool_class` (fake `ThreadQos`). Red check: skip the call.
- **Accept:** [ ] `top` power ≤ today's on a 4K capture + upload run (energy-efficiency cores used; show both); [ ] capture latency (T3e, RS1 harness) not worse than +5 ms.
- **Gain:** energy only, no memory **[E]**; drop the card if P1 shows no `top` power difference.

#### C6 · System notification instead of the custom toast (Study 2.5) — owner decision, default OFF
- **Depends:** owner decision D5 · **Size:** M
- The toast stays a custom window (UI policy: fixed size, red notice in the main UI on overflow). If the owner accepts the OS notification for the "after capture" toast, the card adds `NotificationCenter` through `crates/platform` and a setting `Toast: use system notification`. With it on, no toast window, GPU surface or egui frame is needed to say "captured": the main saving of design B's tray-only mode. **Not started until D5 is answered**; B8 treats the toast as a window either way.

### 5.4 Track S · Start-up: tray ready in 200 ms

All S cards are sized from P5 (profile). Until P5 exists, the numbers below are hypotheses.

#### S1 · No `plutil` on the critical path (F8)
- **Depends:** P2, P5 · **Size:** S · **Fit:** local-mac
- **Files:** `apps/desktop/src/lib.rs:114–125` (`folder_policies`, `rules_run`), `crates/platform/src/native/shell/policy.rs:181–192` (`NativePolicySource::read` runs `/usr/bin/plutil` once per domain), `crates/platform/src/policy.rs`.
- **Spec:** **Step 0 (no code, E-22):** with `kidwatch` (RR-8) list every child process of five real launches of `$BASE` and trace each to its call site. 2026-12-15 shows one `/bin/date` (+80–90 ms; `features/domain/tools-screen/src/system/real.rs:154`) and six `/usr/bin/plutil` (+180–250 ms), **with a named personal folder too**, so the first draft's "twice, skipped for a named folder" was incomplete (C-12). Then: the managed-preferences read (a folder-rule policy that the OS admin sets) uses `CFPreferencesCopyAppValue`/the file directly through the `PolicySource` trait, **without a child process**, and runs on a worker thread that the kernel waits for only when a feature asks for a policy; first-frame work does not wait. If P5 shows `plutil` ≤ 5 ms, the card shrinks to "read in parallel with kernel build". Same decision for any other child process on the start path (P5 lists them).
- **Test first:** `crates/platform/tests/contract/policy.rs::reading_policies_spawns_no_process` (native, counts `fork`/`posix_spawn` via a test hook on `process::Launcher`: 0), `apps/desktop/tests/wiring_policy.rs::start_does_not_wait_for_the_policy_read` (slow fake `PolicySource` 500 ms: `tray_ready` mark is earlier than the read ends). Red today: 7 spawns (1 `date` + 6 `plutil`, C-12) and the start waits.
- **Accept:** [ ] 0 child processes before `tray_ready` in ten real launches (`kidwatch`, RR-8, against the `tray_ready` time of the perf file; the test hook is the unit proof; `sudo fs_usage` is an optional owner cross-check, §13.3); [ ] the same policy values as before on a machine with a real managed preference (**NOT VERIFIED (owner)**: needs an MDM profile; fake covered by the contract test); [ ] T3a improved by the P5-measured amount.

#### S2 · Nothing optional at start (Study 3.1)
- **Depends:** P5, P2b · **Size:** M · **Fit:** local-mac
- **Files:** `apps/desktop/src/lib.rs:445–650` (`show` creator), `apps/desktop/src/startup.rs` (`startup::run`, `read_permissions`), `crates/shell/src/windows.rs` (`register`), `features/domain/history`, `crates/ui-kit/src/fonts.rs`.
- **Spec:** from the P5 list, in this order, each as its own commit with its own mark and number: (a) permission checks (Screen Recording, Accessibility, notifications) run on first use or on a worker after `tray_ready`; (b) the history database is opened on first read or write, behind the `HistoryDb` trait; (c) window contents are registered as factories (`register_lazy(kind, || content)`) and built the first time the window opens; (d) only the current language's Fluent bundle is built (the other `.ftl` files are not parsed; check what `include_str!` pulls in); (e) hubs/services nobody uses in tray mode are built on first use. Order of start-up work is written in the card's handoff as a timeline.
- **Test first:** `apps/desktop/tests/e2e/app_lifecycle.rs::a_silent_start_opens_no_database_and_builds_no_window_content` (counters from `app.counters` (P2b): `history_opened == false`, `window_contents_built == 0`; red today: all built), `…::the_first_open_builds_exactly_that_window` and `…::a_second_open_does_not_rebuild` (counters), plus existing E2E suites unedited. Red check: build everything eagerly, the first test fails.
- **Accept:** [ ] `[perf] tray_ready` p50 improves by each sub-step's measured amount (table in the handoff, ≥ 3 runs each); [ ] no feature's first-use latency grows by more than 20 ms (E2E timing of the open-window cases); [ ] `cargo xtask e2e` full suite green.
- **Gain:** start CPU and RAM down together; the list is the main lever for T3a **[E]**.

#### S3 · Tray first, with no GPU, fonts or window in `-silent` (Study 3.2)
- **Depends:** S2; **supersedes itself inside B4** (in design B this is the default state) · **Size:** M
- **Files:** `apps/desktop/src/lib.rs:340–823`, `apps/desktop/src/app.rs`, `crates/shell/src/lib.rs`.
- **Spec (design A, only if B0 fails or until B4 lands):** with `-silent` or a tray-only start, the first eframe window is created hidden with the smallest size, the wgpu surface is created on the first show, and `definitions_for_app()` runs on the first frame of the first visible window, not at start. The tray, hotkeys, single instance and job runtime are up before the UI's first frame. This card is the **design-A fallback** of B (§5.8, Gate G0); if G0 passes it is not built.
- **Test first:** `apps/desktop/tests/e2e/app_lifecycle.rs::a_silent_start_creates_no_gpu_surface` (counter `gpu_surface_created`: 0, then 1 after the first show; red today: created at start).
- **Accept:** [ ] T3a ≤ 200 ms p50; [ ] T3f ≤ 0.30 s; [ ] hotkey → overlay (T3e) not worse than +20 ms over P4's baseline of the current on-demand overlay (F11: the overlay is created at the hotkey, not parked).

### 5.5 Track G · GPU, surfaces and windows

#### G1 · Fewer buffers, smaller atlas, smaller textures (F12)
- **Depends:** P1 · **Size:** S · **Fit:** local-mac · **Report R5 · Study 4.1**
- **Files:** `apps/desktop/src/lib.rs` (`NativeOptions::wgpu_options`; today none is set anywhere in the repo, so eframe's defaults apply: `desired_maximum_frame_latency: Some(2)` at `egui-wgpu-0.37.0/src/lib.rs:99`), `crates/ui-kit/src/fonts.rs`/`theme` (where the context is first configured: `reduce_texture_memory`).
- **Spec:** (1) `desired_maximum_frame_latency: Some(1)` (two drawables instead of three) while a window is not being resized (egui-wgpu already raises it to 2 while resizing, `winit.rs:125–128`). (2) `ctx.options_mut(|o| o.reduce_texture_memory = true)`. (3) The glyph atlas side: epaint takes `max_texture_side.at_most(16 * 1024)` (`glyph_atlas.rs:221`) — set `max_texture_side` in the wgpu setup to **8192** so a 16 k atlas is never allocated; verify with P1 `vmmap` that the largest IOSurface/Metal heap shrinks. (4) The three sub-items are separate commits, each measured.
- **Test first:** `apps/desktop/tests/wiring_gpu.rs::the_native_options_ask_for_one_frame_of_latency_and_an_8k_atlas` (reads the `NativeOptions` the app builds, as a pure function `gpu_options()`; red today: defaults), `crates/ui-kit/tests/context.rs::reduce_texture_memory_is_on` (red: false). Visual suites for any pixel change. Red check: revert one option each, the matching test fails.
- **Verify:** `cargo xtask resource --scenario idle-window` before/after (footprint of S1, `footprint` categories IOSurface/IOAccelerator); `cargo xtask e2e --visual`.
- **Accept:** [ ] S1 footprint −10 MB or measured less (one number per sub-item in the handoff); [ ] no tearing/flicker in the 10-minute resize/drag check (**owner sign-off OS-2**, §12.4: eyes needed; the card is not `done` until signed); [ ] visual baselines unchanged.
- **Gain:** ≈ −10 to −30 MB in S1 **[E from the study's R5; M by the card]**.

#### G2 · Toast and dialog windows exist only while shown (F11)
- **Depends:** B4 (design B), or S3 (design A); P2b · **Size:** M · **Study 4.2**
- **Files:** `crates/shell/src/lib.rs:474–500` (`parked_kinds`: today the toast kinds that have content and the dialog are created once, hidden, "because eframe cannot create a window while the root window is hidden"), `features/core/notifications/src/ui/window.rs`, `apps/desktop/src/app.rs`; for the overlay guard only: `features/domain/capture/src/ui/overlay.rs`.
- **Spec:** **the region overlay needs no change.** Since 2026-12-11 it is created on demand through `show_immediate`, and `OverlayWindows::show` draws nothing while the hub holds no request (F11; `E2E-REPORT.md:70`). The parked windows are the toast kinds with content and the dialog. Under eframe they cannot be created while the root window is hidden (ADR 0004; `show_immediate` works around it only for the first show of a window the shell then keeps), so removing the parking is **part of B8** (an own loop creates a window at any time). In design A the card only stops parking kinds that have no content **[E]**.
- **Premise check (no code):** run both tests below on today's code. The overlay guard must be green; if it is red the F11 correction is wrong, stop and report. If the toast test is already green (no parked window exists at S0 in a `-silent` start, because a hidden root may run no first pass), record it and fold the card into B8.
- **Test first:** guard `apps/desktop/tests/e2e/capture_overlay.rs::the_overlay_windows_are_gone_after_the_capture` (window list from `ui.inspect`: 0 overlay windows after Esc and after a completed capture; **expected green today**, a guard and not a red test); red test `apps/desktop/tests/e2e/shell_toast.rs::no_toast_or_dialog_window_exists_at_s0` (`app.counters` entry `parked_windows == 0` after a `-silent` start and `app.settle`; red today only if the first root pass creates the parked windows, which the premise check reads).
- **Accept:** [ ] no toast or dialog window or surface at S0; [ ] the overlay guard is green before and after; [ ] T3e not worse than P4's measured baseline of the current on-demand overlay + 20 ms. In design B this card is closed by B8 (E-47), which carries these three lines.

#### G3 · wgpu memory hints and power preference (Study 4.3)
- **Depends:** G1 · **Size:** S
- **Files:** `apps/desktop/src/lib.rs` (`WgpuSetup::CreateNew { device_descriptor, power_preference, … }`, `egui-wgpu-0.37.0/src/setup.rs:206,255,260`).
- **Spec:** `memory_hints: wgpu::MemoryHints::MemoryUsage` in the device descriptor (default is `Performance`, `wgpu-types-30.0.2/src/device.rs:57–62`) and `PowerPreference::LowPower` (egui reads `PowerPreference::from_env()` by default, so today the high-performance GPU can be woken on a dual-GPU Mac).
- **Test first:** extend `wiring_gpu.rs` (descriptor closure returns `MemoryUsage`; power preference `LowPower`). **Measured by** P1 `idle-window`: footprint and `top` power before/after.
- **Accept:** [ ] each of the two keeps only if it lowers footprint or power by ≥ 1 MB / ≥ 5 % in 3 runs; otherwise reverted and the numbers go in the handoff; [ ] 4K editor redraw frame time not worse than +2 ms (editor bench or `[perf]` marks).

#### G4 · Frame pacing: no vsync spin, no redraw on occlusion
- **Depends:** C2 · **Size:** S
- **Spec:** hidden or fully occluded windows request no frames (winit `Occluded(true)` stops the redraw request in B4; in eframe, the root visibility check in `Shell::logic` already skips parked windows — add the occlusion case). Checked by the C2 idle E2E with the window behind another app.
- **Accept:** [ ] 0 frames while occluded (`ui.inspect` counter, `-NSAppSleepDisabled YES`).

#### G5 · Windows: backend, allocator, QoS (Study 4.4) — **owner-run, NOT VERIFIED here**
- **Depends:** P1 port to Windows (second `Sampler`) · **Size:** M · **Lane:** Windows machine
- **Spec:** measure on Windows (release build, 3 runs) tray idle, window open, `-silent` start: (a) wgpu DX12 (today) vs Vulkan vs **glow/OpenGL** (`eframe` `glow` feature, `renderer: Glow`; the study found 26–31 MB hello-world on GL against 90–142 MB on DX12/Vulkan); (b) `VirtualAlloc` large-block router (L4 for Windows); (c) EcoQoS for background threads (C5); (d) `PowerThrottling` for the tray process while idle. Decision rule: keep a backend only if it passes the visual suite and saves ≥ 15 MB in S1.
- **Commands for the owner (Windows, PowerShell):** `cargo build --release -p sharex-desktop`; `cargo xtask resource --scenario idle-tray,idle-window,start-silent --runs 3` (needs the Windows sampler: `Get-Process -Id <pid> | Select PrivateMemorySize64,WorkingSet64,CPU`, `typeperf "\Process(sharex-desktop)\% Processor Time"`), then paste `target/resource/report.md` into the handoff. T1d/T1a for Windows are **NOT VERIFIED** until then.

### 5.6 Track Z · Bundle size on disk

The release binary is **43.7 MB**; the long tail in §2.1 means no single removal wins. Every option below is built and
measured on its own in a scratch `CARGO_TARGET_DIR` (the repo volume is nearly full: delete each target after reading its size), and
kept only if it passes the **size rule**: ≥ 0.5 MB smaller, `cargo xtask budget` within 5 % of before on the imaging
benches, `cargo xtask e2e --suite app_lifecycle --suite pipeline_flows` (`--suite` is repeatable) green, and no `$TS` feature removed (CLAUDE.md rule 4).

#### Z1 · Size measurement and ratchet
- **Depends:** P1 · **Size:** S · **Fit:** local-mac
- **Files:** `xtask/src/resource/size.rs` *(new)*, `xtask/budgets/resource.toml` (rows `T4a`, `T4b`).
- **Spec:** `cargo xtask resource --scenario size` builds nothing; it reads a given binary and prints: bytes, `size -m` section table, gzip -9 and xz -9e sizes (std `flate2`/`xz` are not dependencies: use `gzip`/`xz` by argv; if `xz` is absent the line says "not measured"), and with `--by-crate` the per-crate code size from a symbol build (`CARGO_PROFILE_RELEASE_STRIP=none`): `nm -n` address deltas assigned to the crate named in the demangled path (the method used for §2.1; `cargo bloat` is **not** installed and not to be installed). The ratchet row stores the last accepted size; `--check` fails when the binary grows by more than 100 KB over it, and `--update-ratchet` (human only) lowers it.
- **Test first:** `xtask/tests/resource_size.rs::sections_and_crate_attribution_from_a_fixture` (a tiny binary built in the test with two crates of known sizes: attribution within 10 %), `…::the_ratchet_rejects_growth_and_accepts_shrinking`. Red check: invert the comparison.
- **Accept:** [ ] §2.1 numbers reproduce (±1 %); [ ] CI step prints the table.

#### Z2 · Build-profile matrix
- **Depends:** Z1 · **Size:** M · **Fit:** local-mac (3 min per variant)
- **Variants, each alone and then the passing ones together:** (a) `lto = "fat"`; (b) `opt-level = "s"` through `[profile.release.package.<name>]` for cold crates only (`russh`, `rustls`, `lettre`, `rxing`, `naga`, `zip`, `image` codecs, `sx-uploaders`; **not** `sx-raster`, `sx-effects`, `egui`, `wgpu-*` which are hot); (c) `opt-level = "s"` for everything (upper bound of the gain, expected to fail the bench rule); (d) `panic = "abort"` — removes the landing pads and most exception tables of Rust code (the three sections are `__eh_frame` 2.65 MB + `__gcc_except_tab` 1.18 MB + `__unwind_info` 0.47 MB = 4.3 MB of the 43.7, but the C++/Skia frames and backtrace support keep part of `__eh_frame`, so the real gain is smaller than the sections suggest) **but** `catch_unwind` guards **12 production sites** (F13): three macOS FFI sites (a panic must not cross the boundary), five in the kernel (command, after-commit hook, effect, event handler, job: a panic there today becomes a failed command or job), two in the capture flow and two XPath wrappers; under abort every one of them ends the process in the middle of a pipeline, against CLAUDE.md rule 2 "never lose a capture" (decision D3: the card measures the gain first and the owner decides; recommended: no); (e) `-C link-arg=-Wl,-dead_strip_dylibs`; (f) `codegen-units = 16` is **not** tried (it grows the binary).
- **Test first:** a table in the handoff is the test: for each variant `size`, `gzip`, bench deltas, E2E result; the card fails if the table is missing a column. For (d): a platform test `crates/platform/tests/panic_boundary.rs` that today proves "a panic in the hook callback does not cross FFI" and the same test **must fail under `panic = "abort"`**, proving why D3 exists; the same for one kernel site (a panicking job completes as failed, `crates/kernel/tests/jobs_effects.rs`, the case is added there if none exists).
- **Accept:** [ ] T4a ≤ 38 MB by the passing set; [ ] every rejected variant has its reason with numbers; [ ] `Cargo.toml` comments say why each setting exists (§7.1).
- **Gain:** (d) ≈ −1 to −3 MB, (a) ≈ −1 MB, (b) ≈ −2 to −4 MB **[E]**.

#### Z3 · Feature and dependency diet
- **Depends:** Z1 · **Size:** M
- **Files:** root `Cargo.toml` (`skia-safe = "0.158"` uses its default features; `eframe` features), `crates/ui-kit/Cargo.toml` (`egui_extras` `svg`, `file`, `image`), `libs/raster/Cargo.toml`, `docs/dependencies.md`.
- **Spec:** from `cargo tree -p sharex-desktop -e features` and `cargo tree -d` (duplicate versions): (a) `skia-safe` with `default-features = false` and only the features `libs/raster` needs (SkSL symbols are 0.29 MB, whole Skia/C++ ≈ 2.1 MB in the by-crate table); (b) `egui_extras` `svg` pulls `resvg` into the egui path — the app already has `resvg` for the tray icon: share one copy; `file`/`image` loaders go away with L1 if the thumbnail path no longer uses URIs; (c) duplicates from `cargo tree -d` (list first, fix by aligning versions in `[workspace.dependencies]`); (d) `rxing` codecs kept to the QR formats `$TS` uses (`qrcode`, `encoders`, `decoders`, `multi_barcode_readers`) — check for unused formats; (e) `image` codecs: the six enabled (`png jpeg bmp webp tiff ico`) are all in `$TS` parity, so none is removed without an owner decision.
- **Test first:** per change: the crate's own tests (unedited) + `cargo xtask deny` + `cargo xtask duplicates`; the size table of Z2 for the delta.
- **Accept:** [ ] each removal has bytes saved and the proof that the feature it served is unused (grep + test); [ ] `docs/dependencies.md` rows updated in the same commit; [ ] `cargo xtask ci` green.

#### Z4 · Assets
- **Depends:** Z1 · **Size:** S
- **Spec:** (a) egui's `default_fonts` (Ubuntu-Light, Hack, NotoEmoji, emoji icon font) are in the binary through `eframe` `default_fonts` and `FontDefinitions::default()` (`crates/ui-kit/src/fonts.rs:176`): measure the size with the feature off and `FontDefinitions::empty()` plus the app's own families; keep only fallback glyphs the design uses (emoji font if a screen shows emoji). (b) The 2.0 MB of embedded fonts: Noto Sans Arabic/Devanagari/Hebrew/Thai (0.55 MB) are needed only for those scripts: load from a compressed blob (`miniz_oxide` is already a dependency) decoded on first use of a script; weigh −0.3 MB on disk against a decode cost the first time. (c) Icons and images in `crates/ui-kit/assets` and the app icon: check PNG sizes with `oxipng`-level lossless tools **by argv only if present**, else skip. All sub-items are optional and sized by measurement; (a) is the likely one.
- **Test first:** visual suites for every script sample (`cov_d_*`), a unit test that an Arabic/Thai/Devanagari string renders non-tofu glyphs through the lazy path.
- **Accept:** [ ] saved bytes per item in the handoff; [ ] visual baselines unchanged.

#### Z5 · Remove `eframe` after design B parity (only if B4 is accepted)
- **Depends:** B4–B9 · **Size:** S
- **Spec:** delete `eframe` from `Cargo.toml` and `apps/desktop`; keep `winit` features `wayland`/`x11` for Linux lane D through `ui-host`; delete `show_immediate` workaround; update `docs/dependencies.md`.
- **Accept:** [ ] `cargo tree -p sharex-desktop | grep eframe` empty; [ ] binary size delta in the handoff (expected −1 to −2 MB **[E]**); [ ] all suites green.

#### Z6 · `.app` and disk image (measure after R9-11)
- **Depends:** R9-11 (packaging) · **Size:** S · **NOT VERIFIED until packaging exists**
- **Commands for the owner after R9-11:** `du -sk ShareX.app`, `ls -l ShareX.dmg`, `hdiutil create -format UDZO|ULFO|ULMO …` size comparison (ULMO = lzma, smallest, macOS 10.15+), listing of `Contents/Resources` with sizes. The gate T4c: `.app` ≤ binary + 2 MB; installer < 40 MB (architect §16).

### 5.7 Track X · Guardrails: keep it small, keep it quiet

#### X1 · Budgets file and CI job
- **Depends:** P1, Z1 · **Size:** S · **Fit:** CI (macOS runner), any
- **Files:** `xtask/budgets/resource.toml`, `.github/workflows/bench.yml` (new job `resource`), `docs/architect.md` §16.
- **Spec:** `resource.toml` holds one row per gate id of §1.2: `{ id, metric, hard, goal, ratchet, scope = "ci" | "local" }`. **CI (hosted macOS runner) enforces** the metrics that do not depend on the speed of the machine: binary size, footprint of S0 and of S0′ (relative to S0), thread count, frame counts, wake-ups; **latency gates are `local`** (owner's machine) and only warn in CI. A budget changes only in a commit that says why (a ratchet moves down, never up, without owner sign-off in the handoff).
- **Test first:** `xtask/tests/resource.rs::a_ci_scope_row_fails_the_job_and_a_local_scope_row_only_warns`.
- **Accept:** [ ] job runs on a PR that touches `crates/**` or `apps/**`; [ ] a deliberate +3 MB in the binary (red check, not committed) makes it fail.

#### X2 · xtask checks that keep the fixes in place
- **Depends:** B1 (check 3 then has no offender), P1; checks 1, 2, 4, 5 are registered in warn mode before L1, C2, C1 and L2 land and are flipped by those cards (Rollout below) · **Size:** M · **Fit:** any
- **Files:** `xtask/src/resource_rules.rs` *(new, `syn` visitor like the existing `ui-rule`/`comments` checks)*, registered in `cargo xtask ci`, allow-lists `xtask/resource-allow.toml` (path, pattern, reason; every entry needs a reason).
- **Checks:** (1) `no-file-uri`: no `egui::Image::new`/`from_uri` with a `file://` string or a `file_uri(…)` result outside `crates/ui-kit/src/thumb.rs`; (2) `no-bare-repaint`: no `request_repaint()` (without `_after`) outside `crates/ui-kit/src/repaint.rs` and allow-list entries; (3) `no-stored-context`: a struct field or closure capture of `egui::Context` only in `crates/ui-host` and `crates/ui-kit` (after B1); (4) `idle-audit`: `thread::sleep`/`recv_timeout`/`park_timeout` with a constant below 1 s in non-test code must be in the allow-list with a reason ("shutdown wait", "bounded by a request"); (5) `no-large-vec-clone`: no `.to_vec()` on a `RgbaImage`/`CapturedFrame` pixel buffer in `features/domain/{capture,tasks}` (the L2 regression).
- **Rollout (no red CI between waves):** a check that is red on today's repo is registered in `cargo xtask ci` in **warn mode** (it prints every offending site and exits 0). Each offending site sits in the allow-list with `reason = "fixed by <card>"`; the card that removes the last offender (check 1 → L1, 2 → C2, 3 → B1, 4 → C1, 5 → L2) deletes its entries and flips its check to enforcing **in the same commit**. A check with no offender left on the repo is enforcing from the start.
- **Test first** (`xtask/tests/resource_rules.rs`): for each check one failing fixture (exit code 1 and `file:line` in the message) and one passing fixture, then the check on the real repo: red today for (1) `file_uri` sites in notifications/tasks, (2) the bare sites listed by C2, (3) ~24 holders, (4) `single_instance.rs:202`. Red check: add the offending line back after each fix and see the check fail. Plus `…::a_warn_mode_check_prints_and_exits_zero_and_an_enforcing_one_exits_one`.
- **Accept:** [ ] `cargo xtask ci` runs them and stays green in every wave; [ ] allow-lists contain only reasoned entries, each naming the card that deletes it (count printed).

#### X3 · Soak tests that run in CI
- **Depends:** L1–L5, C2 · **Size:** M · **Fit:** e2e build (relative numbers only), nightly + before release
- **Split in §12:** **X3-a** (E-34) writes the tests that can pass before design B (the 35-capture test, which L1 already created and which only gains its `Covers:` ids here, the 20 editor cycles, the idle-returns test, the overlay guard); **X3-b** (E-50) adds `a_toast_window_is_gone_after_it_expires`, which needs B8, and closes the five ids.
- **Suites:** the five `$TS` `idle-release` cases (ids `F-PIPE-06`, `F-RGN-01`, `F-TASK-10`, `PERF-SOAK`) are today a 6-line stub `apps/desktop/tests/e2e/idle_release.rs` marked NOT RUN in `docs/plan/v5/02-e2e-comparison.md` ("the soak check of the capture path is B-52"). This card writes their Rust equivalents there, with the same ids in `/// Covers:` so `cargo xtask trace` shows them closed: `thirty_five_captures_grow_the_footprint_by_at_most_20_mb` (35 captures, §1.1 mix, footprint 90 s later ≤ S0 + 20 MB, falling to ≤ S0 + 10 MB after L3), `editor_open_close_20_times_grows_at_most_5_mb` (4K editor, 90 s after), `an_idle_app_returns_to_its_start_footprint_and_draws_no_frame` (90 s idle after the others: `ui.inspect` `frame` does not move, footprint ≤ S0 + 3 MB), `an_overlay_made_for_a_capture_is_gone_after_it` and `a_toast_window_is_gone_after_it_expires` (the Rust meaning of the old overlay/toast refresh cases; B8), and B9 for UI cycles. Absolute numbers on the e2e build are not gates (it holds more); only deltas inside one run.
- **Test first:** the suites are the tests; red check = break each fix (L1, L3, L5) once and watch the matching suite fail (show the output).
- **Accept:** [ ] the five `idle_release` tests (they replace the five `#[ignore]`d `$TS` cases) in `E2E-REPORT.md` with date and result; [ ] nightly job in `.github/workflows/e2e.yml`.

#### X4 · Docs and report upkeep
- **Depends:** each track · **Size:** S · **Split in §12:** **X4-1** (E-10) is the "now" part (the ADR 0004 status note and the research report's baseline corrections); **X4-2** (E-53, or E-57 in wave 4′) is the rest.
- **Spec:** at the end of every track: `docs/architect.md` §16 gets the per-state, per-OS budget table of §1.2 (replacing "idle memory after start < 80 MB"); §18 build variants gets the perf-mark decision D1; `docs/convention.md` gets four rules (no stored `egui::Context`; repaint only for a reason; thumbnails only in egui; no polling loops); `docs/plan/v6/app-resource-baseline-release-macos.md` (P4) is re-run at the end and the table "today → after" is filled; `docs/reseach/memory-and-resource-reduction-macos.md` receives the corrections of the baseline (release tray idle 47–61 MB, not 98 MB); `docs/adr/0004-ui-egui-multi-viewport.md` gets a status note now, not at B10: overlays are created on demand since 2026-12-11, only the toast kinds and the dialog stay parked (F11), and RS1's 52 / 146 ms belong to the retired design.

### 5.8 Track B · Design B: the UI stack exists only while a window is wanted

```
 process lifetime ─────────────────────────────────────────────────────────────────────────────────►
 core (always): kernel · jobs · pipeline · tray · hotkeys · single-instance · settings · history (lazy)

 UI stack (GPU device · surfaces · egui Context · fonts · window contents · ThumbCache)

   Down ──WindowWanted / hotkey / 2nd launch──► Warming ──first frame──► Up ──last window closed──► Linger(60 s)
     ▲                                                                    ▲                              │
     └────────────── Teardown: drop windows, Painter::destroy, Context, fonts ◄────── timer ends ─────────┘
                                                                          └── WindowWanted during Linger ► Up (no cost)
```

Two facts from the code decide the shape of this track:

- Today the toast kinds and the dialog are **parked windows created once and only shown/hidden**, because "eframe cannot
  create a window while the root window is hidden" (`crates/shell/src/lib.rs:474–476`, ADR 0004, RS1). With an own
  event loop that limit does not exist, which is what makes *Down* possible without a hidden root window.
- ~24 production sites **store** an `egui::Context` (`apps/desktop/src/lib.rs` ×14, `capture_bridge.rs:36`, `app.rs:1278,1843`,
  `crates/shell/src/lib.rs:93,110`, `main-window/src/ui/pictures.rs:134`, `tools-video/src/ui/player.rs:161,169,194,403`).
  A stored context outlives the UI and keeps it alive. The 62 UI-crate `request_repaint` calls are *not* blockers: they run
  inside a frame where the context is live (C2 reduces them for CPU reasons).

#### B0 · Spike G0: can the UI stack really leave the process?  **[GATE]**
- **Depends:** none (starts at once, in parallel with P and B1–B3) · **Size:** M · **Fit:** local-mac · **Study 5.1**
- **Files:** `spikes/g0-ui-lifecycle/` *(own Cargo workspace, like the removed RS spikes, outside the main build)*, report `docs/reseach/spikes-rust/RS9-ui-lifecycle.md`, handoff `handoffs/B0.md`.
- **Spec:** one small program with the **real** font set (the repo's embedded files + the system font mapped as in L6), a tray icon with "Open window"/"Quit", a global hotkey, and **four variants plus a leak control (V0, below)** selected by `--variant`: **V1 own loop** (winit `EventLoop` + `egui-winit` + `egui_wgpu::winit::Painter`, full teardown: `Painter::destroy()` (`egui-wgpu-0.37.0/src/winit.rs:808`), drop windows, drop `wgpu` surface/device/queue/adapter/instance, drop the `egui::Context`); **V2 eframe `run_and_return`** (`NativeOptions::run_and_return` exists, default `true`, `eframe-0.37.0/src/epi.rs:345,477`: run, close, return to the tray loop, run again; the question is whether a second winit `EventLoop` can be created in one process on macOS, and whether the tray loop can live outside it); **V3 device kept** (V1 but keep `wgpu::Instance` and `Device`, drop surfaces and egui: the middle rung of the fallback ladder); **V4 eframe hide-only** (today's design, the control). Each variant runs the scenario: start → +30 s idle (S0) → open → draw one window with text and one 1920×1080 texture, 5 s → close → +5 s, +30 s, +90 s → 50 cycles of open (5 s) / close (5 s) → record footprint after cycle 2, 10, 50.
- **Measures per variant:** footprint at S0, Up, +30 s after Down; drift (cycle 50 − cycle 2); start → tray ready; Down → first frame (p50 of 10); Up → Down time; threads; `top` wake-ups while Down; `vmmap -summary` of the categories that remain after Down (IOSurface, IOAccelerator, Malloc, `__DATA`); `ps` CPU time per cycle.
- **Gate G0 (all must hold for V1, the design):** S0 ≤ **28 MB**; start → tray ready ≤ **150 ms**; drift over 50 cycles ≤ **2 MB**; Down → first frame ≤ **150 ms** with the real fonts and one texture; Down wake-ups ≤ 1/s. **Decision rules:** if V1 passes → go on with B4…B10; if V1 fails on memory but V3 (device kept) passes with S0 ≤ 35 MB → go on with the device kept (ladder rung 1, gate T1a ≤ 40 MB still met, goal 30 MB not); if both fail → **stop track B**, finish A (P, L, C, S, G, Z, X) and report tray idle ≈ 40 MB to the owner with the numbers, and ask for the design-C decision (resident core + UI process, report §6.3).
- **Test first:** the spike's own check is its control: a variant **V0 leak** (V1 with the `Painter` deliberately not destroyed) must show the footprint staying up after Down, proving the measurement can see a leak; if V0 shows no difference, the measurement is wrong and nothing else counts.
- **Verify:** `cargo run --release --manifest-path spikes/g0-ui-lifecycle/Cargo.toml -- --variant own-loop --cycles 50 --out target/g0/own-loop.json` (and `eframe-return`, `device-kept`, `eframe-hide`, `leak`), then `cargo xtask resource` is **not** used (the spike is outside the workspace): the spike prints the same JSON schema so P1 can read it.
- **Accept:** [ ] the report has the table, the decision, and raw JSON; [ ] a clear PASS / FAIL for each gate line; [ ] owner reads and signs the decision in `handoffs/B0.md` before B4 starts.

#### B1 · `UiWaker`: no stored `egui::Context` (F10)
- **Depends:** none (parallel to B0) · **Size:** M · **Fit:** any (behaviour-preserving on eframe)
- **Files:** `crates/ui-kit/src/waker.rs` *(new)*; the ~24 holders listed above; `crates/shell/src/lib.rs:93,108–111` (`Shell { ctx }` and its waker); `apps/desktop/src/lib.rs:445,553–646,716,718` (waker closures); `capture_bridge.rs:36`; `app.rs:1278,1843`; `main-window/src/ui/pictures.rs:134`; `tools-video/src/ui/player.rs:161,169,194,403`.
- **Spec:** `UiWaker` = `Arc<dyn Fn() + Send + Sync>` with `wake()` and `wake_after(Duration)`. It is created by the UI host (today from `ctx.clone()` inside a closure that only calls `request_repaint[_after]`), handed to anything that must nudge the UI from another thread, and is **inert when the UI is Down** (it records "UI wanted" for the lifecycle if the caller asked for `wake_and_want()`, otherwise it does nothing). Code that needs a *drawing* context gets it as a parameter of its `ui()`/`show()` call, never from a field. Textures (`TextureHandle`) are owned only by UI-side structs that implement `on_release` (L5).
- **Test first:** `crates/ui-kit/tests/waker.rs::wake_after_the_context_is_gone_does_nothing_and_does_not_panic`, `…::wake_and_want_raises_one_ui_request`; the `git grep` count of stored `egui::Context` holders outside `crates/ui-host` and `crates/ui-kit` is **24 before and 0 after** (X2's check 3 is registered later, at E-15, and is enforcing from the start because no holder is left). Red check: store a context again in one holder; the count is 1 and, once X2 exists, the check names it.
- **Verify:** every existing suite unedited: `cargo test --workspace`, `cargo xtask e2e` (full), `cargo xtask e2e --visual`.
- **Accept:** [ ] the holder count is 0 outside `crates/ui-host`/`ui-kit` (X2 check 3 is later green with no allow-list entry); [ ] E2E-REPORT unchanged results; [ ] no behaviour or timing change (T3 numbers within ±5 %).
- **Risk:** the 14 closures in `apps/desktop/src/lib.rs` are in the hottest file: serialise with S2, C2, G1 (§7).

#### B2 · `ShellCore` and `ShellUi`: the shell without egui
- **Depends:** B1 · **Size:** L · **Fit:** any
- **Files:** `crates/shell/src/lib.rs` (721 lines: `Shell::new`, `logic`, `ui`, `parked_kinds`, `ShellApp`), `windows.rs` (`WindowRegistry`, `WindowContent`), `viewports.rs` (idle clock `release_idle`, `viewports.rs:119–140`), new crate `crates/shell-core` (no `egui` dependency; register it in the layer table so `cargo xtask layers` and `boundaries` accept it, red first).
- **Spec:** `ShellCore` owns what is not drawing: the job pump, intents, settings follow, the toast and dialog **models**, which windows are wanted/open and when each last changed (the idle clock), and the quit intent. It speaks to the UI through two small enums: `UiRequest` (`WantWindow(kind)`, `CloseWindow(kind)`, `ShowOverlay{displays}`, `HideOverlay`, `Quit`) and `UiEvent` (`WindowClosed(kind)`, `FrameShown`, `UiDown`). `ShellUi` (stays in `crates/shell`) draws, owns `WindowContent`s and the egui state, and turns requests into viewports. The `WindowContent` trait gains `on_release` (L5). Behaviour on eframe stays identical: `Shell` becomes the pair plus the glue.
- **Test first:** `crates/shell-core/tests/core.rs::a_job_runs_to_completion_with_no_ui` (the test crate has no egui in its tree: `cargo tree -p sx-shell-core -e normal | grep -c egui` → 0 is part of the verify), `…::wanting_a_window_emits_one_request_and_closing_it_starts_the_idle_clock`, `…::a_task_that_finishes_with_the_ui_down_queues_one_toast_request`. Existing `crates/shell/tests` stay green **unedited** (the proof of behaviour parity). Red check: let the core import `egui` and see `layers` fail.
- **Accept:** [ ] `cargo tree -p sx-shell-core | grep egui` empty; [ ] all shell/E2E/visual suites unchanged; [ ] `docs/architect.md` crate table updated in the same commit.

#### B3 · `AppCore` and `AppUi`: the application without egui
- **Depends:** B2 · **Size:** L · **Fit:** any
- **Files:** `apps/desktop/src/app.rs:1754–1930` (`impl eframe::App for DesktopApp`: `on_exit`, `logic`, `ui`), `apps/desktop/src/lib.rs:340–823`, `apps/desktop/src/startup.rs`.
- **Spec:** `logic()` today mixes kernel work (launch queue, tray picks, shell jobs, capture requests, settings follow, show/hide intents) with window commands (`show_window`/`hide_window`, `remember_main_bounds`, which need a `Context`). `AppCore` takes the first group and returns `UiRequest`s; `AppUi` takes the second and executes requests on the live context. Window bounds the user would expect to survive a teardown (`remember_main_bounds`) are stored in `AppCore` (settings) at every change. The `eframe::App for DesktopApp` stays as the thin adapter calling both until B4.
- **Test first:** `apps/desktop/tests/wiring_core.rs::a_tray_pick_and_a_second_launch_with_no_ui_emit_one_want_window_each` (fake tray, fake single-instance, `AppCore` alone: red today because the logic needs a `Context`), `…::the_main_window_bounds_are_saved_without_a_ui`. Red check: call `ctx` from the core (does not compile: the test crate has no egui).
- **Accept:** [ ] all `apps/desktop` suites unchanged and green; [ ] `AppCore` compiles in a crate with no egui dependency.

#### B4 · `crates/ui-host`: our own frame loop
- **Depends:** B0 gate passed, B1, B2, B3 · **Size:** XL (four sub-steps, each its own commit and handoff) · **Study 5.2**
- **Files:** `crates/ui-host/{Cargo.toml,src/{lib,loop,viewport,input,plan,platform_mac,platform_win}.rs}` *(new)*, `apps/desktop/src/lib.rs` (`show()` replaced by `UiHost::run`), `crates/ui-kit/src/viewport.rs` (the creation-pass workaround that reads eframe internals is deleted), `docs/dependencies.md` rows for `winit` 0.30.13, `egui-winit` 0.37, `egui-wgpu` 0.37 with the `winit` feature (the same versions eframe resolves today: the lock file does not move).
- **Spec:** one winit `EventLoop<UserEvent>` for the whole process (tray, hotkeys and the single-instance accept deliver `UserEvent`s through its proxy); `ControlFlow::Wait` when nothing is due, `WaitUntil(earliest deadline)` where the deadline comes from `ctx.set_request_repaint_callback` (replacing `request_repaint_after` polling); per viewport an `egui_winit::State`, a window and a surface of one shared `Painter`; `egui_winit::process_viewport_commands` and `update_viewport_info` for the commands eframe applied; deferred/immediate callbacks as egui defines them. **Sub-steps:** **B4a** loop, one window, painter, parity with eframe's root window (mode `always-up`, selected by `--features host-own` until parity is shown; eframe stays the default); **B4b** multiple viewports, commands, viewport info, transparent/borderless/always-on-top windows for overlay and toast (replaces what `parked_kinds` and `RequestPaintWhileHidden` worked around); **B4c** input details eframe handled: IME, drag-and-drop, clipboard events, accesskit adapter, cursor icons, scale-factor changes, `Occluded` (G4); **B4d** platform behaviour: macOS activation policy, Dock, `launch_without_activation`, reopen and open-file events, Windows window styles. A list of every eframe behaviour the app relies on (`ViewportBuilder` fields, `NativeOptions` fields, `Frame` calls) is written into the B4a handoff first by grepping `eframe::` (17 files) and checked off by B4d.
- **Test first:** `crates/ui-host/tests/plan.rs`: the pure function `plan_wake(deadlines, now) -> ControlFlow` — no deadlines → `Wait`; one at +33 ms → `WaitUntil(now+33ms)`; two viewports → the earlier; a deadline already past → `Poll` for one pass (red: function absent) — plus `…::a_second_window_does_not_redraw_the_first` on the real loop with two windows and counters; and the **parity ladder**: the existing E2E suites run one by one on the new host in this order — `app_lifecycle`, `shell_main_window`, `settings_window`, `editor_window`, `capture_overlay`, `capture_hotkey`, `shell_toast`, `recording_bar`, `scrolling`, then `cargo xtask e2e` in full — `cargo xtask e2e --suite <s> --host own` (the `--host` flag is added to `xtask/src/e2e.rs` by B4a; `--suite` is repeatable), each result recorded in `E2E-REPORT.md` (new column **host**). Red check: make the loop ignore `RedrawRequested` for the second window; the counter test fails.
- **Verify:** the ladder plus `cargo xtask e2e --visual --host own` with **no baseline file changed**; owner side-by-side of the toast, overlay and main window against `docs/design/v2/sharex-design.html`.
- **Accept:** [ ] every suite green on `--host own` with the same case ids as on eframe; [ ] visual baselines unchanged; [ ] input check list (IME composition in a text field, a file dropped onto the main window, accesskit tree for a screen reader) each shown by test or queued as owner sign-off OS-3 (§12.4) with the manual steps; [ ] `host-own` becomes the default only after B5, B6 and B9 are green.
- **Risk:** this card is where behaviour can silently differ from eframe (window ordering on macOS, focus on show, transparency). The ladder and the side-by-side exist for that; if a difference cannot be closed in two commits, stop and take the B0 decision again (fallback: A only).

#### B5 · The E2E control bridge on the new host (F14)
- **Depends:** B4a · **Size:** M · **Fit:** e2e build only
- **Files:** `crates/control/src/bridge.rs` (accesskit via `ctx.enable_accesskit()`, `platform_output.accesskit_update`, `input_hook`), `apps/desktop/src/e2e.rs:780–850` (`name_viewport` lists, wake closures, `launch_without_activation`, tray extension), `crates/ui-host/src/hooks.rs` *(new)*.
- **Spec:** the host offers three hooks the e2e build implements: *before-frame* (inject input), *after-frame* (take the accesskit update), *viewport naming*; release builds compile none of them (invariant I14, `release_has_no_e2e` stays green). Control commands that need the UI (`ui.*`) behave this way when the UI is Down: `ui.state` always answers (`Down|Warming|Up|Linger`); the others return `ui_down` unless the e2e env `SHAREX_E2E_UI=always` is set, which keeps the UI Up so **every existing suite stays valid**; only the new `ui_lifecycle` suite runs with the real lifecycle. `docs/control-protocol.md` gets the `ui.state` method and the `ui_down` error.
- **Test first:** `crates/control/tests/ui_state.rs::ui_state_answers_in_every_state_and_other_ui_methods_say_ui_down` (fake host in each state; red: method absent); the parity ladder of B4 covers the rest.
- **Accept:** [ ] `cargo xtask ci` (includes `release_has_no_e2e`) green; [ ] the whole E2E set green on the new host with `SHAREX_E2E_UI=always`.

#### B6 · Lifecycle: Down, Warming, Up, Linger, Teardown, pre-warm
- **Depends:** B4, B5, P2b · **Size:** L · **Study 5.2**
- **Files:** `crates/ui-host/src/lifecycle.rs` *(new)*, `crates/ui-host/src/teardown.rs` *(new)*, `apps/desktop/src/lib.rs`, the hotkey sink and the second-launch sink (pre-warm hints), `crates/ui-kit/src/thumb.rs` (`clear`), every `WindowContent::on_release`.
- **Spec:** a pure state machine `step(state, event, now) -> (state, Vec<Action>)`. Events: `WindowWanted`, `LastWindowClosed`, `Tick`, `WarmReady`, `PrewarmHint`, `Quit`. Actions: `CreateGpu`, `BuildContext`, `LoadFonts`, `OpenWindows`, `StartLinger(until)`, `Teardown`. **Linger = 60 s** (constant; D4 for the owner, e2e env `SHAREX_UI_LINGER_MS` shortens it in the e2e build only). **Pre-warm:** the hotkey press and a forwarded second launch send `PrewarmHint` the moment they arrive, so GPU and fonts are being built while the screen grab (or argument parsing) runs. **Teardown** (order matters, each step has a comment and a test hook): drop windows → `Painter::destroy()` → drop surfaces, then `Device`/`Queue`/`Adapter`/`Instance` → drop `egui::Context` (fonts, textures, loaders) → `ThumbCache::clear` → every `UiWaker` becomes inert → mapped system font unmapped (L6) → drop UI-side window contents. **Never torn down while** a window is wanted, a dialog is pending, or a viewport reports unsaved work (editor dirty): those count as "wanted". **No capture is ever lost** because of the UI state: a pipeline step never waits for the UI, and a toast request raised while Down just starts Warming.
- **Test first:** `crates/ui-host/tests/lifecycle.rs` table tests: `Down + WindowWanted → Warming, [CreateGpu, BuildContext, LoadFonts, OpenWindows]`; `Up + LastWindowClosed(now) → Linger(now+60 s), [StartLinger]`; `Linger + WindowWanted → Up, []` (no work); `Linger + Tick(before) → Linger, []`; `Linger + Tick(after) → Down, [Teardown]`; `Up + Tick → Up`; `Down + PrewarmHint → Warming`; `Warming + LastWindowClosed → Linger`; `Linger + dirty editor → Linger (extended)`. `apps/desktop/tests/e2e/ui_lifecycle.rs` (new suite; e2e build, `SHAREX_UI_LINGER_MS=300`): `open_then_close_ends_in_down_after_the_linger` (`ui.state` sequence Up → Linger → Down), `a_capture_finishes_while_the_ui_is_down` (file saved, history row exists, `toast_requested` counter 1, state goes Warming → Up → Linger → Down), `reopening_in_linger_costs_no_gpu_creation` (`gpu_surface_created` counter unchanged), `the_footprint_after_down_returns_near_the_start` (relative: ≤ S0 + 6 MB, +30 s after Down). Red checks: skip `Painter::destroy` in `Teardown` (footprint test fails), skip the dirty check (a dedicated test fails and names the unsaved editor).
- **Verify:** `cargo test -p sx-ui-host`; `cargo xtask e2e --suite ui_lifecycle`; **release numbers** `cargo xtask resource --scenario wake-main` (forwarded launch from Down and from Linger, 10 runs, marks `launch_received` → `main_window_first_frame`) and `idle-tray`. On the release build the "Down after Up" cycle is AI-run (E-45): RR-6 wake, RR-7 close, wait 70 s, then `footprint -p` and `winlist`; the e2e suite proves the same relative to S0.
- **Accept:** [ ] T3c ≤ 200 ms p50 (Down → first frame), T3d ≤ 100 ms (Linger); [ ] T1a on release ≤ 40 MB (goal < 30 MB) with the tray-only start; [ ] T1c: S0′ ≤ S0 + 3 MB; [ ] T2: 0 frames and ≤ 1 wake-up/s while Down.

#### B7 · Window contents built when the UI comes up, dropped when it goes down
- **Depends:** S2(c), B6 · **Size:** S
- **Spec:** with S2(c) every `WindowContent` is a factory. In B the factories run when the UI reaches Up for the first time and the contents are dropped at Teardown (their `on_release` first). If P3 shows the 43 contents hold < 1 MB of heap together, the card is only the drop; otherwise contents are built on first open of each window (S2(c) already).
- **Test first:** `ui_lifecycle.rs::a_window_content_is_built_once_per_up_and_dropped_at_down` (counters `window_contents_built`, `window_contents_dropped`).
- **Accept:** [ ] counters match the cycle count; [ ] footprint drift after 50 cycles (B9) ≤ 2 MB.

#### B8 · Toast and dialog without parked windows; the overlay created from Down (F11)
- **Depends:** B4b, B6 · **Size:** M · **Study 4.2 · covers G2**
- **Files:** `crates/shell/src/lib.rs:474–500,~428–445` (`parked_kinds`, the `RequestPaintWhileHidden` handling), `features/domain/capture/src/ui/overlay.rs`, `features/core/notifications/src/ui/window.rs`, `apps/desktop/src/app.rs:1278`.
- **Spec:** the toast window is created when a toast is raised and destroyed when it expires; the dialog window likewise; **no window is parked** (these two are the only parked kinds today, F11). The region overlay (one window per display) is already created on demand under eframe; here it is created on `ShowOverlay` and destroyed on `HideOverlay` **from Down**, which is the real risk of this card: the creation pass the overlay needs today now also waits for the GPU device, the context and the fonts. The **fallback ladder** if T3e (hotkey → overlay ≤ 150 ms from Down, with pre-warm) fails: **rung 0** full teardown (default) → **rung 1** keep `wgpu::Instance`+`Device` while Down (the B0 variant V3 gives its footprint) → **rung 2** longer Linger after any capture (D4). The rung is chosen from the numbers, not guessed.
- **Test first:** `shell_toast.rs::a_toast_window_is_gone_after_it_expires` (window list 0 after expiry and `ui.state` goes Linger; red today: the toast window stays parked), `capture_hotkey.rs::hotkey_from_down_shows_the_overlay` (marks `hotkey_pressed` → `overlay_first_frame` present; red: from Down no window), and the overlay **guard** `capture_overlay.rs::the_overlay_windows_exist_only_during_a_capture` (window list: 0 → N displays → 0; **green on eframe today** and it must stay green on `--host own`; it is not a red test). Red check: park the toast again, the first test fails.
- **Verify:** e2e suites above; `cargo xtask resource --scenario wake-capture --e2e` (fake hotkey; regression only) and the **real hotkey** run, AI-run from Down (E-47): RR-2 with `SHAREX_PERF=1`, RR-5 ten times with the UI Down (70 s after the last window closed), `grep -E 'hotkey_pressed|overlay_first_frame' $RR/perf.txt`; p50 of the differences ≤ 150 ms.
- **Accept:** [ ] no parked window anywhere (`ui.inspect` at S0 lists none); [ ] the toast looks identical (owner side-by-side with the design, sign-off OS-4); [ ] T3e ≤ 150 ms p50 on the real run (RR-5).

#### B9 · Soak and leak tests of the lifecycle
- **Depends:** B6 · **Size:** S · **Study 5.1 (50 cycles)**
- **Test (e2e, relative):** `ui_lifecycle.rs::fifty_open_close_cycles_grow_at_most_2_mb` (footprint after cycle 2 vs cycle 50, each 1 s Up and Down forced by `SHAREX_UI_LINGER_MS=0`; also thread count and file-descriptor count equal to cycle 2: a leaked thread or FD fails it), `…::ten_cycles_with_a_4k_editor_open_each_time` (the editor's textures are freed: footprint after cycle 10 ≤ cycle 2 + 3 MB), `…::quit_while_warming_exits_cleanly` (no hang, exit code 0, no zombie GPU resources: `lsof` shows no leftover IOSurface FDs). Red check: skip `ThumbCache::clear` (drift test fails).
- **Release (`cycle-50`, AI-run, E-48):** 50 × (RR-6 wake, 5 s, RR-7 close, 70 s Down) with `footprint -p` at cycles 2, 10, 50 (about one hour; announced in the handoff first).
- **Accept:** [ ] drift ≤ 2 MB over 50 cycles (e2e), `E2E-REPORT.md` updated.

#### B10 · ADR and docs for design B
- **Depends:** B6 · **Size:** S
- **Spec:** `docs/adr/0024-ui-stack-on-demand.md` (next free number after 0023) supersedes the eframe and parked-window parts of ADR 0004 (its overlay-parking decision is already stale: F11) (it stays valid for egui as the toolkit and the multi-viewport model; mark "superseded in part", as the research report says); `docs/architect.md` §3 (process model: core always, UI on demand), §16 (budgets per state), §18 (build variants unchanged: release has no control channel); `docs/convention.md` rules from X4; `docs/control-protocol.md` (`ui.state`, `ui_down`); `apps/desktop/tests/e2e/E2E-REPORT.md` (the `host` column and the `ui_lifecycle`, `idle`, `soak_*` suites).
- **Accept:** [ ] `cargo xtask ci` green (doc checks included); [ ] ADR cites the G0 numbers.

---

## 6. Verification matrix: which build proves what

| Claim | Build | Method | Command | Run by |
|---|---|---|---|---|
| Logic, state machines, parsers, policies | any | unit / contract with fakes | `cargo test --workspace`, `cargo xtask ci` | agent + parent re-run |
| Native contracts (mmap, QoS, single-instance, capture size limit) | macOS native | contract tests on the real OS | `cargo xtask ci` on macOS (`native.yml`) | CI + local-mac |
| Behaviour, no regression, counters (frames, windows built, GPU created), **relative** memory (delta inside one run) | **e2e** (`target/e2e`, has the control channel) | E2E with the real app | `cargo xtask e2e [--suite <name> …]` | agent + parent re-run |
| Pixels unchanged (toast, preview, overlay, fonts) | e2e | visual baselines | `cargo xtask e2e --visual` + owner side-by-side | agent + owner |
| **Absolute** footprint, CPU, wake-ups, latency, size | **plain release** (`target/release`) | OS tools, no control channel | `cargo xtask resource --scenario … --check` | local-mac (owner or agent) |
| Leaks over time | e2e (relative) and release (S0′) | soak suites, P1 `soak-35` | `cargo xtask e2e --suite idle_release`; `cargo xtask resource --scenario soak-35` | nightly CI + local |
| Real hotkey, wake, window close, a run without Screen Recording | **plain release** | OS input and OS tools (§13.4) | RR-5 … RR-9 | AI |
| Windows, Retina, MDM policy, `.app`, hosted-runner CI (the closed list of §13.3); resize, IME and drag-and-drop by eye (sign-offs of §12.4) | – | **NOT VERIFIED here** / owner sign-off | §13.3, §12.4 | owner |

Rules: (1) an absolute number is never taken from the e2e build (it kept 98 MB at tray idle where the release build
settles at 47 MB); (2) a gate that needs a state only the e2e build can reach (a counter, a window list from the control channel) is measured
there as a delta, and every state a user can reach is also run on the release build with the recipes of §13.4; (3) every card's handoff
repeats its `cargo xtask resource` line before and after.

---

## 7. Order, lanes, hot files

### 7.1 Waves

Size legend: S ≤ ½ day, M 1–2 days, L 3–5 days, XL > 1 week of agent work (sub-steps are separate commits). Sizes are
effort labels, not promises.

| Wave | Cards (parallel inside a wave unless a hot file says otherwise) | Gate to leave the wave |
|---|---|---|
| **0** | P1, P2, P2b, P3, **B0 spike**, B1, C1 | P1 prints a table for the release build; B0 report started |
| **1** | P4, P5, L7, L6, L4, X2 (checks 1, 2, 4, 5 with their red fixtures; warn mode until the fixing card flips each, so CI stays green), Z1 | P4 baseline accepted by the owner; L7 shows the +5 s footprint ≤ 60 MB |
| **2** | L1, L2, C2, L5, C4, S1, G1, Z2 (measure all variants), L8 (step 1) | T1b met; T2b met (C1); T2c = 0 |
| **3** | L3, S2, G3, G4, C5, Z3, Z4, X1, X3, B2 | **S0 ≤ 40 MB (T1a hard gate) on the release build** or the failing owner is named; C3 only if B0 fails |
| **G0** | decision on B0 (and P4): continue B, or stop B | owner signs `handoffs/B0.md` |
| **4 (B passes)** | B3 → B4a → B4b → B4c → B4d → B5 → B6 → B7 → B8 → B9 → B10, then Z5, X4 | each B card keeps every existing suite green; T3c/T3d/T3e, T1a goal |
| **4′ (B fails)** | S3, C3, G2 (trimmed), X4 | report tray idle ≈ 40 MB and the design-C question to the owner |
| **5** | P6 final measurement, G5 (owner, Windows), Z6 (after R9-11), final report | §11 |

**The executable order is §12.** The waves above say what may run together; the script runs one row at a time. Where the two
differ (L5 after C2; P4 on the frozen `$BASE`; X3 and X4 each split in two; B4's default switch after B9) §12 wins and Appendix
C-14 gives the reason.

### 7.2 Hot files (one card at a time)

| File | Cards that edit it | Order |
|---|---|---|
| `apps/desktop/src/lib.rs` | B1, S1, G1, S2, B3, B4 | B1 → S1 → G1 → S2 → B3 → B4 (B1 is wave 0, S1 wave 2) |
| `apps/desktop/src/app.rs` | B1, C2, B3, B8 | B1 → C2 → B3 → B8 |
| `crates/shell/src/lib.rs` | B1, C2, L5, C3, B2, B8 | B1 → C2 → L5 → C3 → B2 → B8 |
| `crates/ui-kit/src/viewport.rs` | C3, B4 | C3 (if built) → B4 |
| `Cargo.toml`, `docs/dependencies.md` | C4 (rayon out), L4, L6, Z2, Z3, B4, Z5, G5 | by wave; each commit rebases first |
| `crates/control/src/bridge.rs`, `apps/desktop/src/e2e.rs`, `docs/control-protocol.md` | P2b, B5 | P2b → B5 |
| `xtask/src/main.rs` | P1, Z1, X1, X2, B4 | P1 first; the rest add one command each |

Lane rule (owner memory): one worktree per card, **one `CARGO_TARGET_DIR` per worktree** (a shared target directory
gives stale test binaries), builds in the scratch area and deleted after reading the number (the data volume is nearly full).

### 7.3 Dependency picture

```
P1 ─┬─ P4 ─┬─ everything that claims a number
P2 ─┘      └─ G0 decision ◄── B0
P3 ──► L7 (confirm), L8
P2 ─► P2b ──► S2, G2, B6 (app counters; S3 through S2)
P5 ──► S1, S2
B1 ─► B2 ─► B3 ─► B4a ─► B4b ─► B4c ─► B4d ─► B5 ─► B6 ─► B7, B8 ─► B9 ─► B10 ─► Z5
S2(c) ───────────────────────────────────────────────────────► B7
C2 ─► C3 (design A only), G4;  L1 ─► L3;  L2 ─► L3;  L5 ─► B2 (L5 adds `on_release`, B2 moves it) 
P1 + Z1 ─► X1;  L1, C2, B1 ─► X2 checks 1, 2, 3;  L1–L5, C2 ─► X3
```

Note: L5 adds `WindowContent::on_release` (a default no-op) before B2 splits the shell, so B2 moves an existing method rather than inventing it.

---

## 8. Risks and rollback

| # | Risk | Detected by | Rollback / answer |
|---|---|---|---|
| R1 | Metal/wgpu does not give memory back after teardown (the whole of design B rests on it) | B0 gate, V0 leak control | stop track B; finish A (tray idle ≈ 40 MB); ask the owner about design C |
| R2 | The own loop behaves differently from eframe (focus, window order, transparency, IME, drag-and-drop) | parity ladder, visual baselines, owner side-by-side | `host-own` stays behind a feature until all suites pass; eframe path kept until Z5; revert Z5 only |
| R3 | Hotkey → overlay from Down is slower than 150 ms | B8 with real hotkey run (owner) | pre-warm on hotkey; fallback ladder rung 1 (keep device) → rung 2 (longer linger); numbers decide |
| R4 | Teardown crashes or leaks (stale waker/surface use) | B9 soak, teardown-order test, `quit_while_warming` | `UiWaker` inert; on any teardown error log and stay Up (never crash, never lose a capture) |
| R5 | The mmap router (L4) slows code that grows big buffers | `cargo xtask budget` benches | raise the threshold to 4 MiB; per-site `Vec::with_capacity` |
| R6 | L3 drops pixels something still needs | pipeline safety tests, retry-from-file test | keep the raw pixels until the last consumer; the saved file is the source of truth |
| R7 | Size gains are smaller than estimated | Z1 table | the ratchet records only what was measured; the plan reports the final number, not the target |
| R8 | CI runner timings are noisy | X1 scope split | only deterministic metrics hard-fail in CI; latency warns in CI, gates locally |
| R9 | `panic = "abort"` changes how every panic ends (12 `catch_unwind` sites, F13) | `panic_boundary` test red under abort | owner decision D3; default: not adopted |
| R10 | UI on demand changes the feel of "click tray → window" | T3c/T3d marks, owner use | Linger 60 s (D4); raise it if the owner notices |
| R11 | Windows has a different memory story (the study: DX12 90–142 MB vs GL 26–31 MB hello-world) | G5, owner-run | Windows gates stay NOT VERIFIED; choose backend by G5 numbers |
| R12 | Allocator timing hides or fakes a gain (47 MB at one run, 97 MB at another) | 3-run medians, L4, fixed settle time | measure after +30 s and again at +100 s; L4 makes it deterministic |
| R13 | Hot-file conflicts between parallel cards | §7.2 | order table; one card per file at a time |
| R14 | Perf marks leak data or cost CPU | P2 tests (no `/`, no `=`, off by default) | D1; feature-gate if refused |
| R15 | A fix removes something the `$TS` app had (parity, CLAUDE.md rule 4) | E2E + visual + trace | each card's Accept says which behaviour must stay; owner decides any exception |

---

## 9. Owner decisions

| ID | Question | Default if not answered | Blocks |
|---|---|---|---|
| D1 | Are perf marks (names + timings, no content, off unless `SHAREX_PERF=1`) compiled into the shipped release build? | yes | P2, all T3 measures on release |
| D2 | Confirm or change the gates of §1.2 (T1a ≤ 40 hard / < 30 goal; T3 ≤ 200 ms; T4a ≤ 38 / 30 MB) | as written | P1 budgets file |
| D3 | May the release profile use `panic = "abort"` (≈ −1 to −3 MB [E]; **12** production `catch_unwind` sites change meaning, F13: a panic in a command, hook, event handler, effect, job or capture flow becomes a process abort mid-pipeline)? | **no** (recommended), measure only | Z2 (d) |
| D4 | Linger time 60 s and the pre-warm policy (hotkey, second launch) | 60 s, pre-warm on | B6, B8 |
| D5 | May the "after capture" toast become an OS notification (setting, off by default)? | no | C6 |
| D6 | Windows graphics backend rule: keep GL/Vulkan only if it saves ≥ 15 MB in S1 and passes visual suites | as written | G5 |
| D7 | If G0 fails: evaluate design C (resident core + UI process, report §6.3)? | ask | after B0 |
| D8 | New crate `sx-shell-core` (default) or a module boundary only | crate | B2 |
| D9 | Close the five `idle-release` `$TS` cases (F-PIPE-06, F-RGN-01, F-TASK-10, PERF-SOAK) with the Rust soak tests of X3, with the same ids | yes | X3 |
| D10 | F-HIST-11, the image-history tile: **A** keep the Electron layout (tile 250, picture 248) and change the expected picture width to 248 in the two ported cases, or **B** keep 250 for the picture and change two `layout_history` expectations (`docs/plan/v5/03-implementation-status.md` §3; that file recommends A: the Electron pixels are the evidence) | ask (STOP-1) | P0.3 |
| D11 | Visual baselines that are red at the start (`s_cap_01`, `s_shell_01/02/03`): a baseline is updated only for an id the owner marks approved after the side-by-side; otherwise the code is fixed | ask per id (STOP-2) | P0.4 |
| D12 | Confirm the Revision 4 contract additions: EC11, EC12, §12.1 rules 5 and 6, the borderline rule of §1.2, the ±1 MB check of E-02 (Appendix E.2) | confirm | E-03 on (EC11, EC12), E-02 |
| D13 | T4a and the 9 MB emoji table (`features/domain/editor/data/emoji-noto.tsv`, `include_str!`): measure it at E-09 and E-16, then shrink it (new work) or accept the larger binary | measure first, then ask | E-16, E-58 |
| D14 | Execution mode: §4 rule 9 (TEST, IMPL and VERIFY agents, the orchestrator edits no file) or one agent doing everything directly | ask per run | §4 rule 9 |

**Answered 2026-12-15:** D1 yes · D2 as written · D3 **no** · D4 60 s and pre-warm on · D5 **no** (C6 closed) · D6 as written · D7 ask · D8 crate `sx-shell-core` · D9 yes. **Open:** D10, D11 (§0.6); **open since Revision 4:** D12, D13, D14 (§0.6).

---

## 10. Progress board

Status values: `todo` · `doing` · `blocked` · `done` (only with evidence) · `skipped` (with reason). A card moves to `done` in the
same commit as its handoff `handoffs/<ID>.md`.

| ID | Card | Depends | Size | Fit | Status | Evidence |
|---|---|---|---|---|---|---|
| P0 | Green starting line (owner order: fix the 17 first) | E-00 | M–L | local-mac | todo | |
| P1 | `cargo xtask resource` harness | P0 | M | local-mac | todo | |
| P2 | Perf marks | – | S | local-mac | todo | |
| P2b | App counters on the control channel (e2e) | P2 | S | any | todo | |
| P3 | Allocation tracer | – | S | local-mac | todo | |
| P4 | Release baseline report | P1, P2 | S | local-mac | todo | |
| P5 | Start-up profile (Instruments) | P2 | S | local-mac (AI-run) | todo | |
| P6 | Final measurement and report | all | S | local-mac | todo | |
| L1 | Thumbnails, no full files in egui | P1 | M | any | todo | |
| L2 | Share the capture buffer (type change) | P1 | M | any | todo | |
| L3 | Drop raw pixels after save | L1, L2 | M | any | todo | |
| L4 | Large blocks outside malloc | P1 | M | local-mac | todo | |
| L5 | Release on close | P1 | S | any | todo | |
| L6 | Map the system font | P1 | S | local-mac | todo | |
| L7 | Warm-up without full-screen grabs | P1 | S | local-mac | todo | |
| L8 | Small-allocation diet (measure first) | P3, P4 | S–M | local-mac | todo | |
| C1 | Accept loop without polling, idle audit | P1 | S | any | todo | |
| C2 | Repaint contract | P1 | M | any | todo | |
| C3 | Deferred viewports (design A only) | C2 | M | local-mac | todo | |
| C4 | Lazy worker pool, rayon replaced | P1 | M | any | todo | |
| C5 | QoS for background threads | C4 | S | local-mac | todo | |
| C6 | OS notification instead of toast | D5 | M | local-mac | closed by owner decision D5 = no (2026-12-15) | |
| S1 | No `plutil` on the critical path | P2, P5 | S | local-mac | todo | |
| S2 | Nothing optional at start | P5, P2b | M | local-mac | todo | |
| S3 | Tray first, no GPU at start (design-A fallback) | S2 | M | local-mac | todo | |
| G1 | 2 drawables, 8k atlas, reduced textures | P1 | S | local-mac | todo | |
| G2 | Toast and dialog only while shown (overlay already on demand) | B4 or S3, P2b | M | local-mac | todo | |
| G3 | wgpu memory hints, power preference | G1 | S | local-mac | todo | |
| G4 | No frames when occluded | C2 | S | local-mac | todo | |
| G5 | Windows backend, allocator, QoS | P1 (Windows) | M | owner, Windows | todo | |
| Z1 | Size gate and ratchet | P1 | S | local-mac | todo | |
| Z2 | Build-profile matrix | Z1 | M | local-mac | todo | |
| Z3 | Feature and dependency diet | Z1 | M | any | todo | |
| Z4 | Assets (fonts, icons) | Z1 | S | any | todo | |
| Z5 | Remove `eframe` | B4–B9 | S | any | todo | |
| Z6 | `.app` and disk image size | R9-11 | S | owner | blocked (R9-11) | |
| X1 | Budgets file and CI job | P1, Z1 | S | CI | todo | |
| X2 | xtask guardrail checks | L1, C2, B1 | M | any | todo | |
| X3 | Soak tests (`idle_release` suite) | L1–L5, C2 | M | e2e | todo | |
| X4 | Docs upkeep | each track | S | any | todo | |
| B0 | **Spike G0: UI stack leaves the process** | – | M | local-mac | todo | |
| B1 | `UiWaker`, no stored context | – | M | any | todo | |
| B2 | `ShellCore` / `ShellUi` | B1 | L | any | todo | |
| B3 | `AppCore` / `AppUi` | B2 | L | any | todo | |
| B4 | `ui-host` own frame loop (a–d) | G0, B1–B3 | XL | local-mac | blocked (G0) | |
| B5 | E2E control bridge on the new host | B4a | M | e2e | blocked (G0) | |
| B6 | Lifecycle, teardown, pre-warm | B4, B5, P2b | L | local-mac | blocked (G0) | |
| B7 | Window contents per Up | S2, B6 | S | any | blocked (G0) | |
| B8 | Toast/dialog without parked windows; overlay from Down | B4b, B6 | M | local-mac | blocked (G0) | |
| B9 | Lifecycle soak and leak tests | B6 | S | e2e | blocked (G0) | |
| B10 | ADR and docs for design B | B6 | S | any | blocked (G0) | |

**Gates:** G0 (B0) · T1a hard (after wave 3) · T1a goal, T2, T3 (after wave 4) · T4a (after Z2/Z3) · each card's Accept.
The order of work is §12 (E-00 … E-62); a board row changes in the same commit as its handoff.

---

## 11. Closing: final report, commands, handoff

### 11.1 Commands (copy into the handoffs)

```sh
# build
cargo build --release -p sharex-desktop                      # the measured binary (profile release)
cargo build --workspace --all-targets
# measure (macOS, release build; P1)
cargo xtask resource --scenario idle-tray --runs 3
cargo xtask resource --scenario idle-real --runs 3           # real launch, no -multi, tray seed
cargo xtask resource --scenario idle-first-run --runs 3      # start screen on (the state §2 measured)
cargo xtask resource --scenario start-silent --runs 10
cargo xtask resource --scenario wake-main --runs 10
cargo xtask resource --scenario size
cargo xtask resource --check                                  # budgets of xtask/budgets/resource.toml
# verify behaviour
cargo xtask ci
cargo xtask e2e --suite <name> [--suite <name> …]
cargo xtask e2e --visual
cargo xtask trace --card <id>
cargo xtask budget                                            # imaging benches (L4, Z2 guard)
# by hand (OS tools the harness wraps)
footprint -p <pid>;  vmmap -summary <pid>;  ps -o rss=,time= -p <pid>;  ps -M -p <pid>
top -l 2 -s 10 -pid <pid> -stats pid,cpu,idlew,power,threads,ports
```

### 11.2 Final report (convention §17.2) at the end of each card and of the plan

1. Per-task table: criterion · method · command · **verbatim output** (or file link) · PASS / FAIL / NOT VERIFIED.
2. Failures found and fixes, with the re-run output.
3. Full-suite counts: `cargo xtask ci` and `cargo xtask e2e` passed/failed/ignored, `cargo xtask trace` counts.
4. **Before → after table of every §1.2 gate** from `cargo xtask resource` (3-run medians), with the baseline of §2.
5. NOT VERIFIED list with the exact command for the owner (Windows, Retina, real hotkey, MDM, `.app`, eyes-on checks).
6. Open owner decisions of §9.

### 11.3 Handoff note (`handoffs/<ID>.md`)

Use the AGENT_PROTOCOL §5 template: card id, commit hashes, files changed, tests written (red output), red-check output, gate
output, numbers before/after, NOT VERIFIED list, next card. No secrets, no user content.

---

## 12. Execution script: every step, in order, with its real-run proof

This is the order of work. It follows the waves of §7.1 and the hot-file order of §7.2; where they differ, **this section wins**
(Appendix C, C-14 lists the five places where the first draft contradicted itself). Nothing in the cards is removed: a row
points to its card, and the card text stays the spec.

Symbols: `$WT` the worktree, `$TGT` its target directory, `$BIN` = `$TGT/release/sharex-desktop`, `$E2E` = the e2e binary of the
same target directory, `$BASE` the release binary frozen at E-08.0, `$RR` a fresh run folder (§13.4), `TOOLS` the five
helpers of Appendix D. `RR-n` are the recipes of §13.4.

### 12.1 Rules that apply to every row

1. **A row is `done` only when:** (a) its new tests were shown red for the right reason, then green, then red-checked (EC5);
   (b) **every RP line below is shown PASS** with the pasted output (EC4); (c) each number has its before and after from the
   same command (EC6); (d) `cargo xtask ci` shows no failure (P0 made it green, so any red is new) (a red that the row cannot explain is run alone 10 times first: rule 5) and the card's own `cargo test` command shows its ids and `N passed`; `cargo xtask trace --card <id>` counts only when it prints more than 0 ids checked (EC12); (e) `apps/desktop/tests/e2e/E2E-REPORT.md` is updated when an E2E case was
   added, changed or run (CLAUDE.md rule 10); (f) `docs/plan/v6/handoffs/<row>.md` and the §10 board row change in the same commit.
2. **The "before" of a row** is measured at the start of the row on the binary built from the commit before it. Rows that
   change a number say which scenario; a row that cannot be measured before and after is `blocked`.
3. **Rows are not reordered, merged or split** except where this section lists a split (E-23, E-27, E-28, E-34 with E-50,
   E-10 with E-53, E-40 … E-43 with E-49).
4. **After a row** the AI stops only for a STOP of §12.3; it never waits for a verdict or a sign-off of §12.4.
5. **A red that may be a flake (Revision 4, D12).** The full runs of the UI parity work showed tests that wait for threads or for a settle and pass alone: one in the workspace run (`hash_ui::compare_two_files_shows_the_second_row`; `ocr_ui::select_region_recognizes_again_and_cancel_changes_nothing` flaked earlier), three `task_toast_actions` cases in the E2E run under load. A red that the row's change cannot explain is run alone 10 times: 10 of 10 green is a flake, written to `handoffs/flakes.md` with the command and the count, and the row goes on; any red among the 10 is a bug of the row. A flaky test is never wrapped in a retry, edited or ignored (as in P0.6).
6. **Resume after a break (Revision 4).** The state of the script is the §10 board and the last `handoffs/<row>.md`. A new session reads §0.4, §12.1, §12.3 and §13, then **only its row and the card the row names**, not the whole file (about 210 KB). Before the first command of a session: `git status`, `git log -1`, and the PF lines that read the machine (PF-4, PF-5, PF-13), because displays, disk and running apps change between sessions.

### 12.2 The script

**Start line**

| Step | Card · part | Real-run proof: every line must be shown PASS | Stops |
|---|---|---|---|
| E-00 | Pre-flight | §13.1 PF-1 … PF-16 re-run on the day, in the worktree: `git worktree add -b v6/resource $HOME/sharex-v6 <commit>` with `CARGO_TARGET_DIR=$HOME/sharex-v6-target` (the system volume, §13.1 PF-5); this plan and the research report are committed there as the first, docs-only commit; the five TOOLS are built from Appendix D; `$BIN` is built (RR-1). Output pasted | any PF line red, the owner's own ShareX running, or less than 40 GiB free → STOP-0 |
| E-01 | **P0** Green starting line (§5.0), P0.1 … P0.7 | `cargo xtask ci` exit 0; `cargo xtask e2e` and `cargo xtask e2e --visual` 0 failed (counts pasted); the three green twice in a row; P0.5: the scrolling options case passes and the saved `ApplicationConfig.json` read back holds the options | STOP-1, STOP-2, STOP-3 |

**Wave 0**

| Step | Card · part | Real-run proof | Stops |
|---|---|---|---|
| E-02 | P1 `cargo xtask resource` | On a real release binary: `cargo xtask resource --scenario idle-tray --runs 1` prints a table whose +30 s footprint is within ±1 MB of a manual `footprint -p <pid>` taken the same second (both outputs pasted); each of the other release scenarios runs once and leaves its JSON (`idle-real`, `idle-first-run`, `idle-matrix`, `start-silent`, `start-window`, `idle-window`, `wake-main`, `size`); the two `--e2e` scenarios (`wake-capture`, `soak-35`) run on `$E2E`; `--check` exits 1 with T1a set below today's value and 0 at the gate; the module doc records the `top` column meaning from one `top -l 2 -s 10` run | — |
| E-03 | P2 perf marks | RR-2 with `SHAREX_PERF=1` on `$BIN`: `cat $RR/perf.txt` shows `main_entered`, `kernel_ready`, `tray_ready` once each and in that order; the same launch without the variable leaves no file; no mark text holds `/` or `=` (grep output) | — |
| E-04 | P2b `app.counters` | `cargo xtask e2e --suite app_lifecycle` passes with the six names listed at 0; `strings $BIN \| grep -c app.counters` prints `0` | — |
| E-05 | P3 allocation tracer | Traced build (P3 command) run three ways for 10 s each and the ≥ 1 MiB allocations of the first 5 s resolved with `atos`: (1) first-run state, Screen Recording granted (RR-2 `first-run`); (2) tray-only seeded state, granted (RR-2 `tray`); (3) first-run state **without** Screen Recording (RR-9). The report names the owner of each block per run. This is the evidence for E-12 | no owner found → recorded, decided at E-12 |
| E-06 | B0 spike G0 | The spike's variants `own-loop`, `eframe-return`, `device-kept`, `eframe-hide` and the leak control `leak` each run their 50-cycle scenario on this Mac (windows open and close on the owner's displays); JSON per variant; the table gives PASS/FAIL per gate line; the leak control **must** show the footprint staying up after Down | the leak control shows no difference → the measurement is wrong → STOP-5 |
| E-07 | B1 `UiWaker` | `git grep` count of stored `egui::Context` holders outside `crates/ui-host` and `crates/ui-kit`: 24 before, 0 after (commands pasted); `cargo xtask e2e` and `--visual` results identical to P0's; `cargo xtask resource --scenario start-silent --runs 10` p50 before/after within ±5 % | any suite changes result → STOP-5 |
| E-08 | C1 accept loop and idle audit | **E-08.0** copy `$BIN` (built from the commit before C1) to `$BASE` and record its commit hash; it is the "today" of the plan. Before: `idle-real` 5-min `top` window on `$BASE`. After: the same on the new binary: wakeups ≤ 1/s, CPU ≤ 0.05 %. The second-launch path still works: RR-6 wakes the app (exit code 0, `ShareX` window on screen). Suites `app_lifecycle`, `w3_int_launch`, `apps/desktop/tests/launch_router.rs` green; `resource --check` fails when the 20 ms sleep is put back (red check) | the card's first test is already green on today's code → STOP-5 |

**Wave 1**

| Step | Card · part | Real-run proof | Stops |
|---|---|---|---|
| E-09 | P4 baseline report | Every P1 scenario run on **`$BASE`** (`--bin`), `idle-matrix` and `idle-first-run` included, 3 runs (10 for latency); the real-hotkey → overlay run (RR-5 ten times, 3 s apart, marks `hotkey_pressed` → `overlay_first_frame`); the `vmmap -summary` diff of `idle-real` against `idle-tray` at +100 s; a second run reproduces within ±10 % (both shown). The report is the §1.2 "today" column | — |
| E-10 | X4-1: the "now" part of X4 (ADR 0004 status note; the research report's baseline corrections) | `cargo xtask ci` (doc checks) green; the two diffs pasted | — |
| E-11 | P5 start-up profile | `xcrun xctrace record --template 'Time Profiler' --launch` run twice on a line-tables build (with and without `-multi`; verified working on this Mac, §13.1 PF-7); the report explains the first 200 ms within 20 ms and lists every child process of the start path (`kidwatch`, RR-8) | xctrace fails → STOP-5 |
| E-12 | L7 warm-up | **Step 0** from E-05: if the warm-up is not the owner of the start-up blocks (or none was found) → STOP-4 before any code. Else: `idle-first-run` footprint at +5 s ≤ 60 MB in 3 runs (BASE: 112 MB); `vmmap`: no Malloc Large (empty) block ≥ 4 MiB at +15 s; first capture after 30 s idle: RR-5 ten times, `hotkey_pressed` → `overlay_first_frame` p50 not worse than `$BASE` + 10 ms; **no-permission run** (RR-9): no warm-up grab (footprint at +5 s ≤ the granted run's) | STOP-4 |
| E-13 | L6 map the system font | `idle-tray` (seeded) at +60 s: Malloc Large from 7,696 KB to ≈ 0 and footprint −7 MB or more, 3 runs; `cargo xtask e2e --visual` `cov_d_*` green and `git status` shows no baseline file changed | — |
| E-14 | L4 large blocks outside malloc | `idle-tray` three runs: +30 s footprint identical within ±2 MB; `vmmap -summary`: Malloc Large (empty) 0; `cargo xtask budget` imaging benches before/after medians within 5 % (ratio shown); RR-12 (real soak) runs | the card's first test is green on `System` → STOP-5 |
| E-15 | X2 guardrail checks 1–5 | `cargo xtask ci` prints the offender count of each warn-mode check (1, 2, 5) and exits 0; each fixture fails with `file:line` and each passing fixture passes; checks 3 (`no-stored-context`) and 4 (`idle-audit`) are registered **enforcing** because E-07 and E-08 left no offender (check 1 flips at E-17, check 5 at E-18, check 2 at E-19); allow-list entries each carry a reason and the card that deletes them (count printed) | — |
| E-16 | Z1 size measurement and ratchet | `cargo xtask resource --scenario size` on the stripped release binary reproduces §2.1 within 1 % (bytes, sections, gzip, xz); the ratchet rejects +100 KB and accepts a shrink (red check) | — |

**Wave 2**

| Step | Card · part | Real-run proof | Stops |
|---|---|---|---|
| E-17 | L1 thumbnails | e2e `idle_release::thirty_five_captures_grow_the_footprint_by_at_most_20_mb` ≤ +20 MB; `cargo xtask e2e --visual` green with `git status` showing no baseline file changed; **release RR-12**: footprint 90 s after 35 real captures ≤ S0 + 20 MB; the toast and preview side-by-side files are produced for sign-off OS-1; X2 check 1 flips to enforcing | — |
| E-18 | L2 shared capture buffer | `pipeline_copy` tests (counting allocator) and the card's other tests green with the red check; **release RR-13**: peak footprint over one real capture, `$BASE` against the new binary, ≥ 33 MB lower on the read-only path; X2 check 5 flips to enforcing | — |
| E-19 | C2 repaint contract | e2e `idle_frames`: frame counter delta 0 over 5 s with each window kind open once and with a toast open until it expires; fade spacing 33 ± 5 ms in the trace; **release**: RR-6 opens the main window, `top -l 2 -s 60` CPU ≤ 0.05 % with it open and idle; X2 check 2 flips to enforcing | — |
| E-20 | L5 release on close (calls `ThumbCache::forget_owner`, C-14) | e2e: editor open/close, footprint 90 s after ≤ S0 + 5 MB, no `TextureHandle` survives (test); **release**: five RR-6/RR-7 cycles, 90 s settle, footprint ≤ S0 + 5 MB | — |
| E-21 | C4 lazy worker pool | `idle-real`: `ps -M` thread count ≤ 12 (BASE 18–19) and start CPU −0.01 s or better; `cargo xtask budget` CPU-pool bench before/after medians within 5 %; `grep -n rayon Cargo.toml crates/kernel/Cargo.toml docs/dependencies.md` finds nothing; suites `app_lifecycle` and `pipeline_flows` green | — |
| E-22 | S1 no child process on the start path | **Step 0:** `kidwatch` (RR-8) on five real launches of `$BASE` lists every child (2026-12-15: one `/bin/date` at +80–90 ms and six `/usr/bin/plutil` at +180–250 ms, §13.1 PF-12) and each is traced to its call site. After: ten launches show **0 children before the `tray_ready` mark** and `start-silent` p50 improved by the measured amount | a child cannot be removed without a different approach → STOP-10 |
| E-23 | G1 three sub-commits: **E-23a** latency 1, **E-23b** `reduce_texture_memory`, **E-23c** 8k atlas | After each: `idle-window` footprint and the IOSurface / IOAccelerator categories before/after (3 runs), `cargo xtask e2e --visual` unchanged; the 10-minute resize and drag check is queued as sign-off OS-2 | — |
| E-24 | Z2 build-profile matrix (a)–(f) | Each variant built in its own scratch `CARGO_TARGET_DIR`, sized (`ls -l`, `gzip -9`), imaging benches compared, `app_lifecycle` + `pipeline_flows` run on that binary, then the target is deleted; the table has every column; (d) `panic = "abort"` is **measured, not adopted** (D3 = no) and `panic_boundary` is shown failing under it | a variant that fails the size rule is listed `awaiting-verdict` (§12.4), not dropped |
| E-25 | L8 step 1 | `heap -s <pid>`, `vmmap -summary`, and the P3 tracer at 64 KiB for 5 s on a real tray-only launch; `docs/plan/v6/small-allocations-start-up.md` names the top 10 owners of each residue | — |

**Wave 3**

| Step | Card · part | Real-run proof | Stops |
|---|---|---|---|
| E-26 | L3 drop raw pixels after save | `pipeline_release` tests green; `cargo test -p sx-feature-tasks safety` green; e2e soak ≤ S0 + 10 MB; **release RR-12** ≤ S0 + 10 MB | — |
| E-27 | S2, five commits **E-27a** permission checks, **E-27b** history DB, **E-27c** window factories, **E-27d** one language bundle, **E-27e** unused hubs | After each: `start-silent` p50 before/after (≥ 3 runs, 10 for p50) and the matching `app.counters` assertion; first-use latency of each window grows by ≤ 20 ms; `cargo xtask e2e` full green | a sub-step with no measured gain → `awaiting-verdict` |
| E-28 | G3 **E-28a** memory hints, **E-28b** power preference | Each: `idle-window` footprint and `top` power, 3 runs before/after; the 4K editor frame time (instrument in §13.2 B-21) not worse than +2 ms | a result below the card's threshold → `awaiting-verdict`; no instrument → STOP-11 |
| E-29 | G4 no frames when occluded | e2e: `ui.inspect` frame counter delta 0 over 5 s with the window behind another app (Finder activated by `osascript`), run with `-NSAppSleepDisabled YES` | — |
| E-30 | C5 low QoS | Contract test on the native OS; `top` power on a 4K capture + upload run (e2e build, fake upload server) before/after; capture latency (RR-5) not worse than +5 ms | no power difference → `awaiting-verdict` (the card says drop) |
| E-31 | Z3 dependency diet | Per change: bytes saved on the release binary, the crate's tests unedited, `cargo xtask deny` and `duplicates` green, `docs/dependencies.md` updated in the same commit | an item with no saving → `awaiting-verdict` |
| E-32 | Z4 assets | Per item: bytes saved; `--visual` unchanged; a script-sample test renders Arabic, Thai and Devanagari without missing glyphs | an item with no saving → `awaiting-verdict` |
| E-33 | X1 budgets and CI job | `xtask/budgets/resource.toml` has one row per §1.2 id; `cargo xtask resource --check` run locally with scope `ci` passes, and fails with a deliberate +3 MB binary (red check, not committed). The GitHub run itself is `NOT VERIFIED (owner)` (§13.3) | — |
| E-34 | X3-a soak suites that can pass now | `idle_release`: the 35-capture test (made by L1; gets its `Covers:` ids here), `editor_open_close_20_times_grows_at_most_5_mb`, `an_idle_app_returns_to_its_start_footprint_and_draws_no_frame`, `an_overlay_made_for_a_capture_is_gone_after_it`; red checks: break L1, L3 and L5 once each, the matching test fails (outputs pasted); `E2E-REPORT.md` updated | — |
| E-35 | B2 `ShellCore` / `ShellUi` | `cargo tree -p sx-shell-core \| grep -c egui` prints `0`; `crates/shell/tests` unedited and green; `cargo xtask layers` and `boundaries` accept the new crate; e2e full and `--visual` identical to P0's | — |
| E-36 | **Wave-3 gate** | Real runs on `$BIN` of the final wave-3 commit: `idle-real` ×3, `idle-matrix`, `idle-first-run` ×3, `start-silent` ×10, `size`; the table T1a, T1b, T2a, T2b, T2d, T3a, T3f, T4a with PASS/FAIL against §1.2 and the card that owns each FAIL. A FAIL is recorded and the script goes on (§7.1 allows it); it is a P6 item | — |

**Gate G0**

| Step | Card · part | Real-run proof | Stops |
|---|---|---|---|
| E-37 | B0 decision | `handoffs/B0.md` has the table of E-06, the PASS/FAIL per gate line and the decision. The owner signs it and, in the same answer, (1) confirms that C3, S3 and design-A G2 are **not built** when B passes, (2) confirms assumption A-1 (AppCore lives in `sx-shell-core`, §13.2 B-13), (3) answers the open verdicts of §12.4 | **STOP-6** (hard). V1 fails → STOP-6 with D7 |
| E-38 | Apply the owner's verdicts of §12.4 | Each answered item is carried out as its own commit with its own RP: a revert shows the number back at its "before"; a closure is written in the handoff and the board; each approved L8 step 2 fix card runs its red test, its before/after footprint on a real tray-only launch and `cargo xtask ci` | — |

**Wave 4 (only when the owner signed "B passes")**

| Step | Card · part | Real-run proof | Stops |
|---|---|---|---|
| E-39 | B3 `AppCore` / `AppUi` | `wiring_core` tests (red, then green); `AppCore` compiles with no egui in its tree (`cargo tree` grep 0); all `apps/desktop` suites unchanged; RR-5 and RR-6 on the release build still work | — |
| E-40 | B4a loop, one window | The list of every eframe behaviour the app relies on is written (grep `eframe::`, 17 files); `cargo xtask e2e --suite app_lifecycle --host own` (the `--host` flag is added here) green; **release with `--features host-own`**: RR-2, RR-6, RR-7, RR-5 work and `winlist` shows the same windows as on eframe | — |
| E-41 | B4b several viewports | The B4 ladder up to `shell_toast` on `--host own`; `plan_wake` table tests; `a_second_window_does_not_redraw_the_first` (red check: ignore `RedrawRequested` for the second window); real: RR-5 shows overlay windows on both displays, then none | — |
| E-42 | B4c input details | The ladder continues (`recording_bar`, `scrolling`); IME, file drop and accesskit: each shown by test or queued as sign-off OS-3 with the manual steps; G4's occlusion proof (E-29) re-run on `--host own` | a difference not closed in two commits → STOP-7 |
| E-43 | B4d platform behaviour | `cargo xtask e2e` full and `--visual` on `--host own`, no baseline file changed; the checklist from E-40 fully ticked; side-by-side files for sign-off OS-3 | STOP-7 |
| E-44 | B5 control bridge on the new host | `ui.state` answers in every state (test); the whole E2E set green on `--host own` with `SHAREX_E2E_UI=always`; `cargo xtask ci` incl. `release_has_no_e2e` | — |
| E-45 | B6 lifecycle | Table tests of the state machine; `ui_lifecycle` suite; **release with `--features host-own`**, tray-only start: T1a footprint (3 runs); RR-6 ten wakes from Down: `launch_received` → `main_window_first_frame` p50 ≤ 200 ms; wake in linger p50 ≤ 100 ms; "Down after Up": RR-6, RR-7, wait 70 s, `footprint` ≤ S0 + 6 MB, `winlist` shows no UI window; `top` while Down ≤ 1 wakeup/s | — |
| E-46 | B7 window contents per Up | `window_contents_built` / `window_contents_dropped` counters match the cycle count (e2e) | — |
| E-47 | B8 toast and dialog without parked windows; overlay from Down (**covers G2: its three Accept lines are copied here**) | e2e `shell_toast`, `capture_hotkey`, `capture_overlay` green; **real:** `winlist` at S0 lists no toast or dialog window and the total drops from `$BASE`'s 11; RR-5 ten times **from Down** (wait 70 s after the last window closed): `hotkey_pressed` → `overlay_first_frame` p50 ≤ 150 ms and not worse than P4's + 20 ms; the toast appears after a capture and is gone after it expires (`winlist` twice); toast side-by-side for sign-off OS-4 | T3e fails after ladder rung 2 → STOP-8 |
| E-48 | B9 lifecycle soak | e2e: 50 cycles ≤ +2 MB, thread and file-descriptor counts equal to cycle 2, 10 cycles with a 4K editor, `quit_while_warming_exits_cleanly`; **release `cycle-50`** (AI-run, ≈ 1 h): 50 × (RR-6, 5 s, RR-7, 70 s Down) with `footprint` at cycles 2, 10, 50: drift ≤ 2 MB | — |
| E-49 | B4e make `host-own` the default (the last Accept line of B4; allowed once B5, B6, B9 are green) | `cargo xtask e2e` full and `--visual` on the default build; release smoke RR-2 … RR-7 | — |
| E-50 | X3-b the cases that needed B8 | `a_toast_window_is_gone_after_it_expires` carries its `Covers:` ids; the five `idle_release` ids are closed in `E2E-REPORT.md` with date and result (D9); `cargo xtask trace` shows them closed | — |
| E-51 | B10 ADR and docs | `cargo xtask ci` (doc checks) green; the ADR cites the G0 numbers | — |
| E-52 | Z5 remove `eframe` | `cargo tree -p sharex-desktop \| grep eframe` empty; binary size before/after; `cargo xtask e2e` full and `--visual` green | — |
| E-53 | X4-2 the rest of X4 | `docs/architect.md` §16/§18, `docs/convention.md` four rules, the P4 table re-run and filled; `cargo xtask ci` green | — |

**Wave 4′ (only when the owner signed "B fails"; D7 is asked at the same time; E-39 … E-53 are then not run)**

| Step | Card · part | Real-run proof | Stops |
|---|---|---|---|
| E-54 | S3 tray first, no GPU at start | `a_silent_start_creates_no_gpu_surface` (counter); `start-silent` p50 ≤ 200 ms; start CPU ≤ 0.30 s; RR-5 p50 not worse than `$BASE` + 20 ms | — |
| E-55 | C3 deferred viewports | `a_toast_repaint_does_not_run_the_main_window_pass`; `app_windows` and `shell_app_windows` suites green | — |
| E-56 | G2 (design A, trimmed) | the card's premise check, then `no_toast_or_dialog_window_exists_at_s0`; overlay guard green before and after | — |
| E-57 | X4-2 | as E-53 | — |

**Wave 5**

| Step | Card · part | Real-run proof | Stops |
|---|---|---|---|
| E-58 | P6 final measurement | Every P1 scenario on the final commit's release binary, 3-run medians (10 for latency), a second run within ±10 %; `docs/review/2026-12-23_2152_app-resource-final-release-macos.md` has the §1.2 table with baseline, result, PASS/FAIL, and the card that moved each number | a hard gate FAIL → STOP-9 |
| E-59 | G5 Windows | The owner command pack is written into `handoffs/G5.md` (commands of §5.5 G5); no Windows code is written that cannot be run here. State: `NOT VERIFIED (owner)` | — |
| E-60 | Z6 `.app` and disk image | The command pack (§5.6 Z6) is written into `handoffs/Z6.md`. State: `NOT VERIFIED (owner)` until R9-11 exists | — |
| E-61 | C6 | Closed by owner decision D5 = no (2026-12-15); the board row says so | — |
| E-62 | Final report (§11.2) | Per-step table, failures and re-runs, full-suite counts, the §1.2 before → after table, the NOT VERIFIED list with commands, the open sign-offs of §12.4 | — |

### 12.3 STOP table: the only places that may stop the script

| ID | Where | Trigger | The AI has ready | The owner answers |
|---|---|---|---|---|
| STOP-0 | E-00 and before every real run | A pre-flight line is red; the owner's own ShareX is running (its hotkey would conflict); less than 40 GiB free; the Mac is locked or asleep | the failing command and output | fix the machine state, or say how to go on |
| STOP-1 | P0.3 | D10 (F-HIST-11 A or B) not answered | the two options with the numbers of v5 §3 | A or B |
| STOP-2 | P0.4 | A red visual baseline needs a decision (D11) | side-by-side, diff %, the old reference | per id: approved (update the baseline) or fix the code |
| STOP-3 | P0.2 / P0.5 / P0.6 | A red not fixed after two root-cause attempts, or caused outside the code | both attempts with evidence | how to proceed |
| STOP-4 | E-12 | P3 names an owner of the start-up blocks other than the warm-up, or none | the three E-05 traces | approve renaming L7 to the real owner (same goal: no full-size buffer at start) |
| STOP-5 | any row | A card's own premise check fails ("if already green, stop and report"), a required tool fails, or the leak control shows nothing | the output | how to proceed |
| STOP-6 | E-37 | The G0 sign-off (always asked). V1 fails: also D7 and the device-kept rung | `handoffs/B0.md` | continue B / device kept / stop B and design C |
| STOP-7 | E-42, E-43 | A difference from eframe cannot be closed in two commits | the difference with a screenshot or trace | continue, or take the B0 decision again (fallback: A only) |
| STOP-8 | E-47 | T3e still above 150 ms after ladder rung 2 | the numbers per rung | accept, or another rung |
| STOP-9 | E-58 | A hard gate of §1.2 FAILs in the final run | the table, the owning card, what is left | accept, or approve more work |
| STOP-10 | any row | The only way to finish is a different approach or a workaround | why the written approach cannot work | explicit approval, or another instruction |
| STOP-11 | E-28 | G3's "4K editor frame time" has no instrument (§13.2 B-21) | what exists and what is missing | approve an instrument |

### 12.4 Verdict items and sign-offs: the script goes on, the owner answers at E-37 at the latest

**Verdict items** (`awaiting-verdict`: the measured numbers are written; the AI neither drops, reverts nor closes the item, and
keeps the code as measured until the owner answers): C5 (E-30); G3 a and b (E-28); Z2 variants rejected by the size rule (E-24);
Z3 and Z4 items with no saving (E-31, E-32); S2 sub-steps with no gain (E-27); the L8 step 2 list of owners above 1 MB (E-25);
the Wave-3 gate FAILs (E-36). The answers are applied at E-38.

**Owner sign-offs** (`awaiting-sign-off`: the card is complete except for the owner's eyes; it is not `done` until signed, and the final report lists every open one):

| ID | Card | What the owner looks at | Files the AI prepares |
|---|---|---|---|
| OS-1 | L1 | Toast and task preview, before and after | side-by-side PNGs under `handoffs/L1/` |
| OS-2 | G1 | 10-minute resize and drag: no tearing or flicker | the exact manual steps |
| OS-3 | B4 | Toast, overlay and main window against `docs/design/v2/sharex-design.html`; IME composition, file drop, screen-reader tree | side-by-side PNGs, the manual steps |
| OS-4 | B8 | The toast looks identical | side-by-side PNGs |

## 13. Pre-flight, blocker register, owner-run list and real-run recipes

Written so that no step discovers a blocker after it has started. Everything in §13.1 was run on this Mac on 2026-12-15 (macOS
27.2.1, Apple M1, user session unlocked); §13.1 is re-run by E-00 on the day of execution.

### 13.1 Pre-flight register (verified, label [M])

| # | Check | Command | Result on 2026-12-15 | If red |
|---|---|---|---|---|
| PF-1 | Tools exist | `command -v footprint vmmap heap top ps lsof size nm strip gzip xz strings atos xctrace otool hdiutil caffeinate osascript screencapture sample leaks malloc_history swiftc clang` | all present (`xz` in `/opt/homebrew/bin`) | STOP-0 |
| PF-2 | Memory tools run | `footprint -p <pid>`, `vmmap -summary <pid>` on a running app | both print; the line to read is `phys_footprint: N MB` | STOP-0 |
| PF-3 | Permissions of the launching shell | `TOOLS/preflight` (Appendix D) | `screen_recording_granted=true`, `accessibility_trusted=true` | STOP-0 |
| PF-4 | Displays | `TOOLS/preflight` | 2560×1440 (main) and 1080×1920, scale 1.0 both; no Retina display on this machine | STOP-0 |
| PF-5 | Disk | `df -h /Users/tam /private/tmp /Users/tam/data` | the repo volume `/Users/tam/data`: 17 GiB free, 82 % used (**no builds there**); the system volume (home, `/private/tmp`): 133 GiB free. The worktree and every target directory go on the system volume; `target/` in the repo is 37 GB | STOP-0 below 40 GiB |
| PF-6 | Release build | `CARGO_TARGET_DIR=<system volume> cargo build --release -p sharex-desktop` | 3 m 23 s; stripped binary **43,760,240 B** (§2.1 had 43,745,768 B from a symbol build, then stripped) | — |
| PF-7 | Instruments | `xcrun xctrace record --template 'Time Profiler' --launch -- <binary>` | works on an ad-hoc signed binary although `DevToolsSecurity -status` says developer mode is disabled: **P5 is not blocked** | STOP-5 |
| PF-8 | Real hotkey | launch `$BIN -silent` (seeded), `TOOLS/inject 19 ca` (Ctrl+Option+2, the macOS default of `PrintScreen`, `libs/hotkeys-model/src/defaults.rs`) | a file appeared under `Screenshots/2026-12/` within 3 s | STOP-0 (owner's ShareX running?) |
| PF-9 | Real wake | second launch with no arguments, same environment | exit code 0, still one process, a `ShareX` window of 900×752 on screen within 2 s | — |
| PF-10 | Real window close | `TOOLS/axclose <pid>` (Accessibility close button) | the window leaves the screen (`winlist`); System Events could **not** bring the raw binary to the front, so ⌘W through the keyboard is not used | — |
| PF-11 | Run without permission | `launchctl submit -l v6.<id> -o … -e … -- /usr/bin/env <vars> $BIN …`, `launchctl remove v6.<id>` | the launchd child reports both permissions `false` and the app's footprint at +5 s was 66 MB against 112 MB with permission | — |
| PF-12 | Child-process probe | `TOOLS/kidwatch 4 -- $BIN -silent` | self-test sees 15 ms children; **a real launch spawns one `/bin/date` at +80–90 ms and six `/usr/bin/plutil` at +180–250 ms**, also with `SHAREX_PERSONAL_FOLDER` set (C-12) | — |
| PF-13 | Owner's ShareX not running | `pgrep -fl sharex-desktop` | nothing running | STOP-0 |
| PF-14 | Git remote | `git remote -v`, `gh auth status` | an SSH remote on GitHub; `gh` is not logged in | CI proof stays `NOT VERIFIED (owner)` (§13.3) |
| PF-15 | Root tools | `sudo -n true` | needs a password: no `fs_usage`, `dtruss`, `eslogger` | replaced by `kidwatch` (B-4) |
| PF-16 | Start line | `cargo xtask ci` on HEAD | red (v5: 17 E2E failures); P0 turns it green | P0 |
| PF-17 | Plan drift (Revision 4) | `git rev-list --count e77f4460..HEAD`; `git diff --name-only e77f4460..HEAD` against the paths this file names; `git diff -U0` against the cited lines | 2026-12-17: 119 commits; 12 of the 101 paths the Revision 3 text names changed; 10 cited lines sit in 5 changed files (`apps/desktop/src/{app,e2e,lib}.rs`, `crates/control/src/bridge.rs`, `features/core/notifications/src/ui/window.rs`); no cited line is inside a changed hunk, but insertions above them move the numbers | read by symbol, not by line; the handoff lists the files re-read |
| PF-18 | Gate validity (Revision 4, EC12) | run each gate command a row names once and read how many items it checked | 2026-12-17: `cargo xtask trace --card V6-L7` prints `trace (card, unit): 0 ids checked, 0 with gaps` | do not use that command as a gate; use the card's `cargo test` line |

**Read-only lines re-run on 2026-12-17 (Revision 4).** PF-1 every tool present. PF-4 `DELL U2520D` 2560×1440 (main) and `DELL P2319H` 1080×1920: P0's width rule is met today (the UI parity work ran for a while on a single 1080×1920 display, where the display-width cases cannot pass, so PF-4 is re-read at the start of every session, §12.1 rule 6). PF-5 system volume 122 GiB free (65 % used); repo volume `/Users/tam/data` **4.2 GiB free, 96 % used** (17 GiB and 82 % on 2026-12-15). The 40 GiB rule is read on the volume of `$WT` and `$TGT` (the system volume); the repo volume holds `.git` and the handoffs and must not be built on; making room there is the owner's call. PF-13 no `sharex-desktop` running. PF-15 `sudo: a password is required`. Not re-run today (they need a build or the app): PF-3, PF-6 … PF-12, PF-14.

### 13.2 Blockers found before the first step, and how each is closed

| # | Blocker | Evidence | Closed by |
|---|---|---|---|
| B-1 | `cargo xtask ci` is red on the unchanged commit; every "ci green" and "no suite changed" Accept line was unprovable | v5 status §1, PF-16 | **P0** (owner order) |
| B-2 | The §2 "tray idle" numbers were taken from a fresh personal folder, and a fresh folder opens a 1000×752 **start screen** even with `-silent` (`apps/desktop/src/startup.rs:156`, default `ShowStartScreen = true` at `libs/config/src/generated.rs:91`). Real runs side by side, both `-multi -NSAppSleepDisabled YES -silent`: fresh folder 112 → 97 MB (+5 … +100 s, one window on screen); seeded `{"ShowStartScreen": false}` **52 → 52 MB, no window, no start-up spike**; fresh folder launched without Screen Recording 66 → 72 MB | C-11 | P1 seeds the tray state and adds `idle-first-run`; §1.1 S0, §2.2 and L7 reworded; P4 re-baselines on `$BASE` |
| B-3 | F8 said "`plutil` twice, skipped for a named folder"; a real launch spawns one `date` and six `plutil` in the first 250 ms with a named folder too | PF-12, C-12 | S1 step 0 and `kidwatch` |
| B-4 | `sudo fs_usage -f exec` (S1's proof) needs a password | PF-15 | `kidwatch` is the AI-run proof; `fs_usage` is an optional owner cross-check (§13.3) |
| B-5 | X1 and X3 are proved on a hosted runner; no push or `gh` login is available to the AI | PF-14 | local run of the same command is the RP; the GitHub run is `NOT VERIFIED (owner)` |
| B-6 | P4 (wave 1) comes after C1 (wave 0), so the "today" numbers would already contain C1's gain | wave table of §7.1 | E-08.0 freezes `$BASE`; P4 runs on `$BASE` with `--bin` |
| B-7 | B1's "red with 24 sites" used X2's check, which is registered later | §5.8 B1 | B1's proof is the `git grep` count 24 → 0; X2 registers check 3 enforcing at E-15 |
| B-8 | L1 spec (4) drops entries "by `on_release` (L5)" but L1 runs before L5; wave 2 listed L5 before C2 while §7.2 orders C2 → L5 | §5.2, §7.2 | L1 makes `ThumbCache::forget_owner`; L5 calls it (E-20); order L1, L2, C2, L5 |
| B-9 | X3 lists a toast-gone-after-expiry test that cannot pass before B8 | §5.7 | X3-a (E-34) and X3-b (E-50) |
| B-10 | "S0′ with the fake capture" is not a real run | §1.1 | RR-12 real captures on the release build; the e2e soak stays as the relative check |
| B-11 | "Owner runs the real hotkey / closes the window / Down after Up" | first draft | AI-run (PF-8, PF-9, PF-10) |
| B-12 | L7's "no warm-up without Screen Recording" had no real proof | PF-11 | RR-9 |
| B-13 | B3 says `AppCore` compiles in a crate with no egui, but `apps/desktop` depends on egui, and it names no crate | §5.8 B3 | **Assumption A-1:** `AppCore` lives in `sx-shell-core` (D8); confirmed at E-37; if `cargo xtask layers` refuses it, STOP-5 |
| B-14 | B4's last Accept line (default switch) can only be met after B9 | §5.8 B4 | E-49 |
| B-15 | X4 says "now" for the ADR note and "end of every track" for the rest | §5.7 X4 | E-10 and E-53 |
| B-16 | G2 is trimmed or covered by B8; its three Accept lines could be lost | §5.5 G2 | E-47 copies them; E-56 for design A |
| B-17 | Design branches and measure-then-close items are not pre-approved | owner answer | §12.3 and §12.4 |
| B-18 | The repo volume has 17 GiB free | PF-5 | worktree and targets on the system volume; Z2 targets deleted after reading their size |
| B-19 | Another session may edit the same tree and a shared target directory serves stale binaries (memory notes) | owner memory | own worktree and `CARGO_TARGET_DIR` (E-00) |
| B-20 | A real capture with the default after-capture job overwrites the owner's **clipboard** | PF-8 (the clipboard held a screenshot afterwards) | every real-run state is seeded with `"AfterCaptureJob": "SaveImageToFile"`; shown: the clipboard listing is byte-identical before and after a seeded capture |
| B-21 | G3 asks for "4K editor redraw frame time not worse than +2 ms (editor bench or marks)": the only editor bench is a CPU render bench (`xtask/budgets/imaging.toml`), and P2 has no editor frame mark | `imaging.toml`, P2 marks | **Default instrument:** in the e2e build open the editor on a 4K picture, make the harness pan it for 60 frames and divide the wall time by the `ui.inspect` frame delta; if the control protocol has no way to pan, STOP-11 |
| B-22 | Hotkey conflict if the owner's own ShareX is running | PF-13 | STOP-0 check before every real run |
| B-23 | The base `e77f4460` is 119 commits old: the UI parity work changed windows, the control bridge and the capture call of `crates/platform`; the "Today" cells of §1.2 and §2 were taken before it | PF-17 | E-00 builds from the commit chosen on the day; E-09 re-measures `$BASE` and replaces every "Today" cell; until then those cells are history |
| B-24 | `cargo xtask trace --card V6-*` is not a gate: it checks 0 ids and exits 0 | PF-18 | EC12, §4 rule 7, §12.1 (d) |
| B-25 | `features/domain/editor/data/emoji-noto.tsv` (8,994,611 B, added since the base) is `include_str!`-ed at `features/domain/editor/src/emoji.rs:101`: T4a's "43.7 MB today" and "no growth" no longer describe the tree. The size of the release binary with it is **not measured** [NV] | `git diff --diff-filter=A --name-only e77f4460..HEAD` and `stat` | E-09 and E-16 measure the delta; D13 |
| B-26 | P0's red list is stale: the last full E2E run of the UI parity work had 21 failures (18 older, 3 load flakes) against the 17 of §5.0; `history_image` 2 are the F-HIST-11 cases; the display-width cases fail only on a 1080-wide display | `apps/desktop/tests/e2e/E2E-REPORT.md`; PF-4 passes today | P0.1 re-measures; the counts above are not a gate |
| B-27 | Flaky tests that wait for threads turn `cargo xtask ci` red at random, so "any red is new" (§12.1 (d)) is false | the UI parity work's last workspace run: 1 failure, 50 of 50 green when run alone | §12.1 rule 5 |
| B-28 | The control bridge grew: seven new methods (`platform.fake.clock.advance`, `app.windowshot`, `app.openWindow`, `app.panic`, `prompts.select`, `prompts.error`, `prompts.result`), `ui.screenshot` now reports `scale`, and `SHAREX_E2E_FAKE_UPDATE`, `_CLOCK` and `_SCROLL` are read; `apps/desktop/src/e2e.rs` grew by 402 lines | `git diff e77f4460..HEAD -- docs/control-protocol.md apps/desktop/src/e2e.rs` | B5's "whole E2E set green" already includes the suites that use them; B5 reads `e2e.rs` by symbol (`name_viewport`, `launch_without_activation`), not by `e2e.rs:780–850` |

### 13.3 `NOT VERIFIED (owner)`: the closed list (pre-approved 2026-12-15)

They never count as done and never hold up a later step; the final report lists each with its command.

| Item | Card | Owner command |
|---|---|---|
| Windows numbers and backend choice | G5 | on Windows: `cargo build --release -p sharex-desktop`; `cargo xtask resource --scenario idle-tray,idle-window,start-silent --runs 3` with the Windows sampler; paste `target/resource/report.md` into `handoffs/G5.md` |
| `.app` and disk image | Z6 | after R9-11: `du -sk ShareX.app`; `ls -l ShareX.dmg`; `hdiutil create -format UDZO\|ULFO\|ULMO …` size comparison |
| T1d on a Retina display | S1-state gate | on a Retina Mac: `cargo xtask resource --scenario idle-window --runs 3` |
| Managed-preference value check | S1 | a machine with an MDM profile that sets a `PersonalPath` policy: start the app and read the personal folder it chose |
| Process-spawn cross-check | S1 | `sudo fs_usage -w -f exec -t 5 <pid>` while launching the app (optional; `kidwatch` is the proof) |
| CI proof on the hosted runner | X1, X3 | `gh auth login`; push the branch; `gh run watch` on the `resource` job and the nightly e2e job |

### 13.4 Real-run recipes

All recipes use argv only (never a shell string built from user data), touch only processes the step started (by pid or by a
`launchctl` label that starts with `v6.`), and never type into another application. Before the first injected key of a step,
`pgrep -fl sharex-desktop` must list only the step's own process (STOP-0).

- **RR-1 Build.** `CARGO_TARGET_DIR=$TGT cargo build --release -p sharex-desktop` (about 3.5 min). The e2e binary: `cargo xtask e2e --suite app_lifecycle` builds it.
- **RR-2 Launch in a state.** `RR=$(mktemp -d)`; `mkdir -p $RR/p $RR/d`.
  - State `tray` (the gate state): write `$RR/p/ApplicationConfig.json` = `{"ShowStartScreen": false, "DefaultTaskSettings": {"UseDefaultAfterCaptureJob": true, "AfterCaptureJob": "SaveImageToFile"}}`.
  - State `first-run`: write no file (the start screen opens; captures would copy to the clipboard, so take none).
  - Then `SHAREX_PERSONAL_FOLDER=$RR/p SHAREX_DOCUMENTS_FOLDER=$RR/d SHAREX_PERF=1 SHAREX_PERF_FILE=$RR/perf.txt $BIN -silent &` and `PID=$!`. Scenario flags: `idle-tray` adds `-multi -NSAppSleepDisabled YES`; `idle-real` adds nothing.
- **RR-3 Sample.** At +5, +15, +30, +60, +90 s: `footprint -p $PID` (read `phys_footprint:`), `ps -o rss=,time= -p $PID`, `ps -M -p $PID` (threads = lines − 1), `lsof -p $PID | wc -l`; at +100 s also `vmmap -summary $PID`. No sample is taken inside a CPU window.
- **RR-4 CPU window.** `top -l 2 -s <seconds> -pid $PID -stats pid,cpu,idlew,power,threads,ports`; read the second sample (the first is since launch).
- **RR-5 Hotkey.** `TOOLS/inject 19 ca` = Ctrl+Option+2 = full-screen capture. Evidence: a new file under `$RR/p/Screenshots/`, the marks in `$RR/perf.txt`, `TOOLS/winlist $PID` before, during and after. Other defaults: 1 region (18), 3 active window (20), 4 recorder (21), 5 GIF (23). The saved image is never opened or read by the AI (only its existence and size).
- **RR-6 Wake.** Run `$BIN` again with the same environment and no arguments (a second launch forwards to the first); exit code 0; `TOOLS/winlist $PID` shows the `ShareX` window.
- **RR-7 Close.** `TOOLS/axclose $PID` presses every window's close button; `winlist` shows it gone. Down in design B is read by waiting the linger (70 s) and then `winlist` and `footprint`.
- **RR-8 Children.** `TOOLS/kidwatch <seconds> -- $BIN -silent` with the RR-2 environment exported; prints each child process once and again when it execs, with its time since launch.
- **RR-9 No permission.** `launchctl submit -l v6.<step> -o $RR/out.log -e $RR/err.log -- /usr/bin/env SHAREX_PERSONAL_FOLDER=$RR/p SHAREX_DOCUMENTS_FOLDER=$RR/d $BIN -silent`; read the pid with `pgrep -f "$BIN"`; end with `launchctl remove v6.<step>` and check nothing is left.
- **RR-10 Stop.** `kill $PID` (SIGTERM), wait 5 s, check with `ps -o pid= -p $PID`. Never `pkill` by name; never stop a process the step did not start.
- **RR-11 Awake.** `caffeinate -d -i -t <seconds> &` for the length of the run (its pid is the step's too). The windows that open are on the owner's displays; runs of more than 10 minutes are announced in the handoff first.
- **RR-12 Real soak (S0′-real).** Tray state; `footprint` at +60 s is S0; then 35 × (`inject 19 ca`, wait 4 s) and 5 × (RR-6, wait 2 s, RR-7, wait 2 s); wait 90 s; `footprint` is S0′. Pass: the 35 files exist and S0′ − S0 is within the card's bound. The image-size mix of §1.1 (4K and 5760×2160) cannot be made on these two displays; the e2e soak keeps it as a relative check.
- **RR-13 Peak.** While RR-5 runs, `footprint -p $PID` in a loop (about 4 samples a second) for 6 s; the peak minus the value just before the key is the capture's peak. Observational; the counting-allocator tests are the strict proof.

---

## Appendix A · Raw baseline of §2 (release build, M1, 2026-12-15)

Script (paths neutral; it stops only the process it started). **Caveat (Appendix C, C-5):** the `single` mode passes `-silent`
only, so it differs from `silent` and `window` by `-multi` **and** by `-NSAppSleepDisabled YES`; one run per mode. **Second caveat (C-11):** every mode used a fresh personal folder, so the start screen was open in all of them.

<details><summary>runrel2.sh</summary>

```zsh
#!/bin/zsh
# Plain release build. Modes: silent (-multi -silent), window (-multi), single (-silent, no -multi: the single-instance accept loop runs).
# Samples footprint, RSS, CPU time, threads at fixed times; at the end a 10 s `top` window for CPU %, idle wakeups, power. Stops only the pid it started.
OUT=<a scratch folder holding target/release/sharex-desktop>
BIN=$OUT/target/release/sharex-desktop
for MODE in silent window single; do
  P=$(mktemp -d $OUT/relprof.XXXX)
  case $MODE in
    silent) ARGS=(-multi -NSAppSleepDisabled YES -silent) ;;
    window) ARGS=(-multi -NSAppSleepDisabled YES) ;;
    single) ARGS=(-silent) ;;
  esac
  SHAREX_PERSONAL_FOLDER=$P SHAREX_DOCUMENTS_FOLDER=$P/Documents $BIN $ARGS >$OUT/rel-$MODE.log 2>&1 &
  PID=$!
  START=$SECONDS
  for t in 5 15 30 60 100; do
    while (( SECONDS - START < t )); do sleep 1; done
    kill -0 $PID 2>/dev/null || { echo "$MODE t=$t: process gone"; break; }
    FPOUT=$(footprint -p $PID 2>/dev/null)
    FP=$(echo "$FPOUT" | awk "/Footprint:/{print \$(NF-5)\" \"\$(NF-4)}" | head -1)
    ML=$(echo "$FPOUT" | awk '/Malloc Large/{print $1" "$2}' | head -1)
    PS=$(ps -o rss=,time= -p $PID | tr -s ' ')
    TH=$(ps -M -p $PID | tail -n +2 | wc -l | tr -d ' ')
    echo "$MODE t=${t}s footprint=[$FP] mallocLarge=[$ML] rss_kb,cputime=[$PS] threads=$TH"
  done
  if kill -0 $PID 2>/dev/null; then
    echo "$MODE top(10s window): $(top -l 2 -s 10 -pid $PID -stats pid,cpu,idlew,power,threads,ports 2>/dev/null | tail -1)"
    echo "$MODE fds: $(lsof -p $PID 2>/dev/null | tail -n +2 | wc -l | tr -d ' ')"
  fi
  kill $PID 2>/dev/null; sleep 2; kill -0 $PID 2>/dev/null && kill -9 $PID
  echo "$MODE stopped"
done
echo done
```

</details>

Output, verbatim:

```
silent t=5s footprint=[102 MB] mallocLarge=[60 MB] rss_kb,cputime=[182928 0:00.45] threads=25
silent t=15s footprint=[87 MB] mallocLarge=[46 MB] rss_kb,cputime=[168304 0:00.46] threads=20
silent t=30s footprint=[47 MB] mallocLarge=[7696 KB] rss_kb,cputime=[128752 0:00.46] threads=18
silent t=60s footprint=[48 MB] mallocLarge=[7696 KB] rss_kb,cputime=[128816 0:00.49] threads=19
silent t=100s footprint=[48 MB] mallocLarge=[7696 KB] rss_kb,cputime=[113136 0:00.49] threads=19
silent top(10s window): 46864  0.0  2     0.0   19  249   
silent fds: 42
silent stopped
window t=5s footprint=[119 MB] mallocLarge=[60 MB] rss_kb,cputime=[192864 0:00.49] threads=25
window t=15s footprint=[119 MB] mallocLarge=[60 MB] rss_kb,cputime=[192560 0:00.49] threads=20
window t=30s footprint=[119 MB] mallocLarge=[60 MB] rss_kb,cputime=[191392 0:00.49] threads=20
window t=60s footprint=[104 MB] mallocLarge=[46 MB] rss_kb,cputime=[176992 0:00.49] threads=20
window t=100s footprint=[73 MB] mallocLarge=[15 MB] rss_kb,cputime=[145104 0:00.50] threads=20
window top(10s window): 48305  0.0  1     0.0   20  325   
window fds: 43
window stopped
single t=5s footprint=[113 MB] mallocLarge=[60 MB] rss_kb,cputime=[191840 0:00.47] threads=26
single t=15s footprint=[112 MB] mallocLarge=[60 MB] rss_kb,cputime=[191536 0:00.49] threads=21
single t=30s footprint=[97 MB] mallocLarge=[46 MB] rss_kb,cputime=[177136 0:00.51] threads=21
single t=60s footprint=[97 MB] mallocLarge=[46 MB] rss_kb,cputime=[177136 0:00.55] threads=21
single t=100s footprint=[61 MB] mallocLarge=[10 MB] rss_kb,cputime=[138432 0:00.62] threads=21
single top(10s window): 49971  0.1  110+  0.1   21  327   
single fds: 44
single stopped
done
```

Size commands: `ls -l` and `strip` for bytes; `size -m` for sections; `gzip -9 -c`, `xz -9e -c` for compressed sizes; code by crate from
`nm -n` address differences on the symbol build (`CARGO_PROFILE_RELEASE_STRIP=none`), the name of the defining crate read from the
demangled path (`cargo-bloat` is not installed and must not be installed here).

## Appendix B · Map from the owner's study and the research report to cards

| Study item | Card | Report step | Card |
|---|---|---|---|
| 0 Measure correctly | P1–P5 | M1 large blocks to `mmap` | L4 |
| 1.1 192 px thumbnail, no full images in egui | L1 | M2 map the system font | L6 |
| 1.2 move the buffer, not copy twice | L2 | M3 thumbnails | L1 |
| 1.3 keep PNG + thumbnail, drop raw pixels | L3 | M4 repaint contract | C2 |
| 1.4 large buffers outside the allocator | L4 | M5 move the buffer | L2 |
| 1.5 real release on close | L5 | M6 lazy pools | C4 |
| 1.6 map the system font | L6 | M7 release on close | L5 |
| 1.7 no full-screen images at start | L7 (+P3) | M8 measure-first diet | L8 |
| 2.1 repaint rule, fade at 30 fps | C2 | R1 deferred viewports | C3 |
| 2.2 separate windows as deferred viewports | C3 | R2 no full images in egui | L1 |
| 2.3 lazy pools, workers exit after 30 s | C4 | R3 large blocks | L4 |
| 2.4 QoS utility/background | C5 | R4 map font | L6 |
| 2.5 OS notification | C6 (D5) | R5 2 drawables, reduced textures | G1 |
| 3.1 nothing optional at start | S1, S2 | design B | B0–B10 |
| 3.2 no GPU/fonts/windows at start | S3 / B6 | design C | only if D7 |
| 3.3 build tuning | Z2 | | |
| 4.1 2 drawables, `reduce_texture_memory`, atlas 8192 | G1 | | |
| 4.2 overlay only for a capture (already so, F11) and toast / dialog only while shown | G2 / B8 | | |
| 4.3 `MemoryHints::MemoryUsage` | G3 | | |
| 4.4 Windows GL backend | G5 | | |
| 5.1 spike G0 | B0 | | |
| 5.2 UI stack on demand | B4–B9 | | |
| 5.3 if G0 fails | wave 4′ | | |
| Guardrail G1 (cache budgets) | L1 `ThumbCache`, X2 | | |
| Guardrail G2 (xtask checks) | X2 | | |
| Guardrail G3 (soak in CI) | X3 | | |
| Guardrail G4 (budgets per state and OS) | X1, X4 | | |

## Appendix C · Review corrections (2026-12-15)

A code review of the first draft checked every cited file, line and external API against the tree and the pinned crate
sources (`egui`/`epaint`/`egui-wgpu`/`wgpu`/`eframe` 0.37, `winit` 0.30.13, `interprocess` 2.4.10). All 40 cited files exist and
the line citations of F1–F5, F7, F8 and the C1 audit sites matched. The rows below are what did **not** hold, and what changed.

| # | First draft said | The code / measurement shows | Change in this file |
|---|---|---|---|
| C-1 | L2: move the capture `Vec` into the blob, `Arc::try_unwrap` in `take_blob` | Pixels are `Arc<[u8]>` (`crates/contracts/src/image.rs:33`), `Arc<Vec<u8>>` (`crates/kernel/src/blobs.rs:19`) and `Vec<u8>` (`libs/raster/src/image.rs:12`); the blob is released after the copy (`features/domain/tasks/src/commands.rs:381`), so `try_unwrap` never succeeds | L2 rewritten as a type change (shared `Arc<[u8]>`, one copy-on-write at the first mutating step), size M, accept split into read-only and mutating paths; F16 |
| C-2 | C4: pools start with 0 workers (on rayon) | `rayon::ThreadPool` starts all workers at `build()` and has no idle exit (`crates/kernel/src/jobs/pool.rs:75`); rayon is used only there | C4 replaces rayon with a `WorkerPool`; files, dependency rows, tests and size updated; F7 |
| C-3 | F11 / G2 / B8: the region overlay is a parked window; T3e baseline 52 / 146 ms | The overlay is created on demand since 2026-12-11 (`apps/desktop/tests/e2e/E2E-REPORT.md:70`, `features/domain/capture/src/ui/overlay.rs:94–98`); only the toast kinds with content and the dialog are parked (`crates/shell/src/lib.rs:476–486`); RS1's numbers are the retired park design | F11, T3e, G2, B8, S3 accept, Appendix B corrected; G2 and B8 carry a premise check and the overlay test is a green guard, not a red test; P4 adds the real-hotkey baseline; ADR 0004 note moved to X4 |
| C-4 | S2, S3, B6, B7, B9 assert counters "from `state.inspect`" | No such counters exist; `state.inspect` is the kernel store view (`docs/control-protocol.md:41`). `ui.inspect.frame` does exist (`crates/control/src/bridge.rs:917`) | New card P2b (`app.counters`, e2e build only); S2, G2, B6 depend on it; F15 |
| C-5 | Accept-loop effect measured as "the only difference"; T1a read with `-multi` | The `single` run also lacked `-NSAppSleepDisabled YES`; 20 ms predicts ≈ 50 wakeups/s and ≈ 11/s were measured (App Nap coalescing); the real launch is 13 MB above `-multi` at +100 s with only 2.3 MB of it in Malloc Large | §2.2 reworded with the confound and a third reading; S0, T1a, T1b read on `idle-real` (§1.1, §1.2); P1 gets `idle-matrix`; P4 gets the `vmmap` diff and the real-hotkey run; §0.2 states the 0.7 MB margin; Appendix A caveat |
| C-6 | D3 / Z2 (d): three `catch_unwind` sites | 13 production sites (list in F13), five of them in the kernel; **Revision 4: the list has 12 entries and grep finds the same 12, Appendix E R4-1** | F13, Z2 (d), D3, R9 updated; D3 recommends "no" |
| C-7 | Wave 0 has B1, §7.2 orders S1 before B1; X2 registered in `cargo xtask ci` while red on the repo; §7.3 draws `L5 ◄─ B2` | The hot-file order contradicted the wave table; X2's checks are red until L1, C2, B1, L2 land (waves 2–3); L5 adds `on_release` first | §7.2 order B1 → S1; X2 rollout rule (warn mode, the fixing card flips it); §7.3 arrow reversed; control files added to §7.2 |
| C-8 | Handoffs in `docs/plan/v6_improve_resource_consume/handoffs/`; the research report links to `…/PLAN.md` there | The plan lives in `docs/plan/v6/`; the old directory does not exist | §4 rule 10 and the link in `docs/reseach/memory-and-resource-reduction-macos.md` corrected |
| C-9 | "within 5 %" proved by `cargo xtask budget` | `budget` fails only past 20 % slack (`xtask/src/budget.rs`, `RUST_SLACK = 1.20`) | §4 rule 7: the handoff shows before/after medians and their ratio |
| C-10 | X3: "the three suites" | Five tests are listed (the five `$TS` cases) | X3 accept says five |
| C-11 | §2 "tray idle" and S0 read as "no window ever opened" | A fresh personal folder opens a 1000×752 **start screen** even with `-silent` (`apps/desktop/src/startup.rs:156`; `ShowStartScreen` defaults to true, `libs/config/src/generated.rs:91`), and the capture warm-up spike (3 × 14.1 MiB + 7.9 MiB, F1) appears with it. Real runs on 2026-12-15, `-multi -NSAppSleepDisabled YES -silent`, same binary, side by side: fresh folder **112 → 97 MB** (+5 … +100 s); folder seeded with `{"ShowStartScreen": false}` **52 MB at every sample, no window, no spike**; fresh folder launched without Screen Recording (launchd) **66 → 72 MB** | §0.2 item 0, §1.1 S0, §2.2 note, F1, L7 step 0 and accept, P1 (seed, `idle-first-run`), §13.2 B-2. The §2 numbers are first-run numbers; P4 re-baselines **Corrected 2026-12-19: Appendix F R5-1.** |
| C-12 | F8: "`plutil` twice before the kernel exists; skipped for a named folder" | `kidwatch` on real launches: one `/bin/date` at +80–90 ms (`features/domain/tools-screen/src/system/real.rs:154`, `local_offset_minutes`) and **six** `/usr/bin/plutil` at +180–250 ms, **also with `SHAREX_PERSONAL_FOLDER` set**; `folder_policies` (two reads) is skipped for a named folder, so another caller reads the policy source three times | F8, S1 step 0 and RP (`kidwatch`, 0 children before `tray_ready`); the `sudo fs_usage` proof is optional |
| C-13 | Real hotkey, window close and "Down after Up" are owner-run; the S0′ soak runs on a fake capture | The AI can inject Ctrl+Option+2 (a real capture was saved), wake the app with a second launch, close its window through the Accessibility API, and run without Screen Recording through `launchctl submit` (§13.1 PF-8 … PF-11) | §6 last row, P4, B6, B8, B9 and §1.1 S0′ now name AI-run recipes (§13.4); `NOT VERIFIED (owner)` is the closed list of §13.3 |
| C-14 | Wave order and card text contradict each other in places | (a) P4 after C1 lost the "today"; (b) L1 needs L5's call and wave 2 put L5 before C2; (c) B1's red evidence used X2 before X2 exists; (d) X3 holds a test that needs B8; (e) X4 says both "now" and "end"; (f) B4's last Accept line needs B9; (g) B3 names no crate for `AppCore`; (h) G2's Accept lines would be lost inside B8 | §12 resolves each (E-08.0, E-20, E-07/E-15, E-34/E-50, E-10/E-53, E-49, assumption A-1, E-47); the cards keep their text |
| C-15 | "`cargo xtask ci` green" as an Accept line | `ci` is red on the unchanged commit (v5 status: 921 passed, 17 failed) | New card P0 (owner order), E-01 |
| C-16 | Real captures are harmless to run | The default after-capture job copies the picture to the **clipboard** (the owner's clipboard held a screenshot after the first hotkey test) | Every real-run state is seeded with `"AfterCaptureJob": "SaveImageToFile"` (§13.4 RR-2); shown: the clipboard listing is identical before and after a seeded capture |

Rows C-11 … C-16 were found by running the real app on 2026-12-15 (§13.1) and by reading every card for a step that could not be completed (§13.2).

**Not changed, on purpose:** F1 stays a hypothesis until P3 names the owner of the start-up blocks (C-11 narrows it: the spike needs
Screen Recording **and** a visible window); every [E] gain stays [E]; Windows, Retina, MDM, `.app` and the hosted-runner proof stay
NOT VERIFIED (owner) (§13.3).

## Appendix D · Real-run tools (macOS developer aids, not part of the build)

Five small programs, written and run on 2026-12-15 (§13.1). They are verification aids for the recipes of §13.4, not product code:
they are compiled by hand into `$RR_TOOLS` (outside the repo) and never linked into the app. Build once at E-00:

```sh
swiftc -O inject.swift -o inject; swiftc -O winlist.swift -o winlist; swiftc -O axclose.swift -o axclose
swiftc -O preflight.swift -o preflight; clang -O2 kidwatch.c -o kidwatch
```

`inject <keycode> <c|a|s|m…>` posts a key down and up with the modifiers (control, option, shift, command) at the HID level;
`winlist <pid>` prints the on-screen windows of one process and the totals (hidden windows included in `total`);
`axclose <pid>` presses the close button of every window of the process; `preflight` prints the permissions of the process
that runs it and the displays; `kidwatch <seconds> -- <command…>` starts the command and prints every child process once,
again at its exec, with the time since launch.

**inject.swift**

```swift
import CoreGraphics
import Foundation
// usage: inject <virtual keycode> <modifiers: any of c a s m>   e.g. `inject 19 ca` = Ctrl+Option+2
let args = CommandLine.arguments
guard args.count == 3, let code = UInt16(args[1]) else { print("usage: inject <keycode> <c|a|s|m...>"); exit(2) }
var flags: CGEventFlags = []
if args[2].contains("c") { flags.insert(.maskControl) }
if args[2].contains("a") { flags.insert(.maskAlternate) }
if args[2].contains("s") { flags.insert(.maskShift) }
if args[2].contains("m") { flags.insert(.maskCommand) }
// Key down then key up, with the modifiers on both events
for down in [true, false] {
    guard let event = CGEvent(keyboardEventSource: nil, virtualKey: CGKeyCode(code), keyDown: down) else { print("cannot make the event"); exit(1) }
    event.flags = flags
    event.post(tap: .cghidEventTap)
    usleep(60_000)
}
print("posted keycode=\(code) flags=\(args[2])")
```

**winlist.swift**

```swift
import CoreGraphics
import Foundation
// usage: winlist <pid>   one line per window of the process, hidden ones included; the last line is the totals
guard CommandLine.arguments.count == 2, let pid = Int32(CommandLine.arguments[1]) else { print("usage: winlist <pid>"); exit(2) }
let all = (CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as? [[String: Any]]) ?? []
var total = 0, onscreen = 0
for w in all where (w[kCGWindowOwnerPID as String] as? Int32) == pid {
    total += 1
    let on = (w[kCGWindowIsOnscreen as String] as? Bool) ?? false
    if on { onscreen += 1 }
    let b = (w[kCGWindowBounds as String] as? [String: Any]) ?? [:]
    let size = "\(Int((b["Width"] as? Double) ?? 0))x\(Int((b["Height"] as? Double) ?? 0))"
    let name = (w[kCGWindowName as String] as? String) ?? ""
    if on { print("onscreen layer=\(w[kCGWindowLayer as String] ?? "?") size=\(size) name=\"\(name)\"") }
}
print("total=\(total) onscreen=\(onscreen)")
```

**axclose.swift**

```swift
import ApplicationServices
import Foundation
// usage: axclose <pid>   presses the close button of every window of the process (Accessibility API, no focus needed)
guard CommandLine.arguments.count == 2, let pid = Int32(CommandLine.arguments[1]) else { print("usage: axclose <pid>"); exit(2) }
guard AXIsProcessTrusted() else { print("accessibility not granted"); exit(3) }
let app = AXUIElementCreateApplication(pid)
var value: CFTypeRef?
// The process's windows as the OS sees them
guard AXUIElementCopyAttributeValue(app, kAXWindowsAttribute as CFString, &value) == .success, let windows = value as? [AXUIElement] else { print("windows=0 (no accessible window)"); exit(0) }
var closed = 0
for window in windows {
    var button: CFTypeRef?
    // The standard close button of the title bar
    if AXUIElementCopyAttributeValue(window, kAXCloseButtonAttribute as CFString, &button) == .success, let button = button {
        if AXUIElementPerformAction(button as! AXUIElement, kAXPressAction as CFString) == .success { closed += 1 }
    }
}
print("windows=\(windows.count) close_pressed=\(closed)")
```

**preflight.swift**

```swift
import CoreGraphics
import ApplicationServices
import Foundation
// What the process that launched this binary may do, and which displays exist
print("screen_recording_granted=\(CGPreflightScreenCaptureAccess())")
print("accessibility_trusted=\(AXIsProcessTrusted())")
var ids = [CGDirectDisplayID](repeating: 0, count: 8)
var n: UInt32 = 0
CGGetActiveDisplayList(8, &ids, &n)
for i in 0..<Int(n) {
    let d = ids[i]
    // scale = backing pixels per point (1 = not Retina)
    let mode = CGDisplayCopyDisplayMode(d)
    let scale = mode.map { Double($0.pixelWidth) / Double(max(1, $0.width)) } ?? 0
    print("display \(d): \(CGDisplayPixelsWide(d))x\(CGDisplayPixelsHigh(d)) scale=\(scale) main=\(CGDisplayIsMain(d) != 0)")
}
print("displays=\(n)")
```

**kidwatch.c**

```c
// kidwatch: start a command, then poll its direct children every ~1 ms and print each distinct child once.
// usage: kidwatch <seconds> -- <command> [args...]    (the command is killed when the time is up)
#include <libproc.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static double now_ms(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1000.0 + t.tv_nsec / 1e6;
}

int main(int argc, char **argv) {
    if (argc < 4 || strcmp(argv[2], "--") != 0) { fprintf(stderr, "usage: kidwatch <seconds> -- cmd args\n"); return 2; }
    double limit_ms = atof(argv[1]) * 1000.0;
    pid_t pid = fork();
    if (pid == 0) { execv(argv[3], &argv[3]); _exit(127); }   // child: become the command
    double t0 = now_ms();
    pid_t seen[256]; char name[256][64]; double first[256]; int nseen = 0;
    while (now_ms() - t0 < limit_ms) {
        pid_t kids[64];
        memset(kids, 0, sizeof kids);
        proc_listchildpids(pid, kids, sizeof kids);   // direct children of the command, same user: no root needed
        int n = 0;                                    // the return value is a count or a byte size by macOS version: count the filled slots
        while (n < 64 && kids[n] > 0) n++;
        for (int i = 0; i < n; i++) {
            int idx = -1;
            for (int j = 0; j < nseen; j++) if (seen[j] == kids[i]) idx = j;
            if (idx < 0 && nseen < 256) {
                idx = nseen++;
                seen[idx] = kids[i]; first[idx] = now_ms() - t0; name[idx][0] = 0;
            }
            if (idx < 0) continue;
            char path[PROC_PIDPATHINFO_MAXSIZE] = "?";
            if (proc_pidpath(kids[i], path, sizeof path) <= 0) continue;
            const char *base = strrchr(path, '/') ? strrchr(path, '/') + 1 : path;
            if (strncmp(name[idx], base, 63) != 0) {            // print the first sight and every change (the exec)
                strncpy(name[idx], base, 63); name[idx][63] = 0;
                printf("child pid=%d first seen +%.0f ms, now +%.0f ms: %s\n", kids[i], first[idx], now_ms() - t0, path);
            }
        }
        usleep(1000);
    }
    printf("children_seen=%d watched_ms=%.0f\n", nseen, now_ms() - t0);
    kill(pid, SIGTERM);
    int st; waitpid(pid, &st, 0);
    return 0;
}
```


## Appendix E · Revision 4 corrections (2026-12-17)

Source: the review of the UI parity plan and of its one full execution (`docs/plan/v6/PLAN_REVIEW_ui_parity_readiness.md`, §3 blockers B1-B13), applied to this plan, and read-only checks run on 2026-12-17 (outputs in the rows). **E.1** corrects facts. **E.2** adds rules that change how the script is run: they need the owner's confirmation (D12) and are marked in the text as Revision 4. **E.3** says what was reviewed and kept. Nothing in a card's Spec, Test first or Accept lines was changed.

### E.1 Facts corrected or added

| # | Was | Is | Evidence | Where |
|---|---|---|---|---|
| R4-1 | `catch_unwind` guards 13 production sites | **12**: the four groups of F13 add to 3 + 5 + 2 + 2 and its list has 12 `file:line` entries; `grep -rn "catch_unwind(" --include=*.rs crates features apps libs`, minus comments, `tests/`, `crates/e2e-client` and `crates/kernel/src/testing`, lists the same 12 | the list in F13; the grep above, run 2026-12-17 | F13, Z2 (d), R9, D3 (C-6 keeps its history with a note) |
| R4-2 | `cargo xtask trace --card <id>` is green when the card names `Covers:` ids | for `V6-L7` it prints `trace (card, unit): 0 ids checked, 0 with gaps` and exits 0: it checks nothing | run 2026-12-17; the same finding for the UI parity cards | §4 rule 7, §12.1 (d), EC12, PF-18, B-24 |
| R4-3 | the plan's numbers and `file:line` citations describe `e77f4460` | the branch is 119 commits ahead; 12 of 101 paths named by the Revision 3 text changed; 10 cited lines sit in 5 changed files (moved, none rewritten); counted with the snippet of the review file, §11 | `git rev-list --count`, `git diff --name-only`, `git diff -U0` | PF-17, B-23 |
| R4-4 | T4a: 43.7 MB today, "no growth" | `features/domain/editor/data/emoji-noto.tsv` (8,994,611 B) is `include_str!`-ed into the editor crate; the binary size with it is not measured [NV] | `git diff --diff-filter=A --name-only`, `stat`, `emoji.rs:101` | §1.2 T4a, B-25, D13 |
| R4-5 | P0's red list is 17 failures | the last full E2E run of the UI parity work: 21 failed (18 older, 3 load flakes) | `apps/desktop/tests/e2e/E2E-REPORT.md`; `docs/plan/v6/ui-parity-fix/logs/S-13-e2e-full.txt` | B-26, §0.6 D11 |
| R4-6 | PF-4 and PF-5 were taken on 2026-12-15 | 2026-12-17: two displays 2560×1440 and 1080×1920 (PF-4 holds); system volume 122 GiB free; **repo volume 4.2 GiB free, 96 % used** (was 17 GiB, 82 %) | `system_profiler SPDisplaysDataType`, `df -h` | §13.1 readings |
| R4-7 | B5 names only `ui.state` and `e2e.rs:780-850` | seven new control methods, `ui.screenshot` reports `scale`, the three fake switches are read, `e2e.rs` grew by 402 lines | `git diff e77f4460..HEAD -- docs/control-protocol.md` | B-28 |

### E.2 Contract additions (need the owner's confirmation, D12)

| Rule | What it adds | Why (review blocker) | Cost |
|---|---|---|---|
| EC11 regression sweep | after each row that changes code: binary size, one `idle-real` run and the row's suites against the previous `done` row; worse than the E-09 band (T4a: +100 KB) is a FAIL | B7: a shared change broke other screens and was found by the last sweep only | one extra `ls -l`, one 2-minute run per row |
| EC12 a gate must prove it can fail | a gate prints its checked count; 0 is not a pass; `trace --card V6-*` is not a gate | B5: the UI parity plan relied on a gate that checked nothing | none |
| §12.1 rule 5 flakes | red that the row cannot explain: run alone 10 times; 10 of 10 green = flake, list it, go on | B11: 1-3 flaky tests per full run in the UI parity work | 10 runs of one test |
| §12.1 rule 6 resume | read §0.4, §12.1, §12.3, §13 and only the current row and card; re-read PF-4, PF-5, PF-13 each session | B9 (a 210 KB plan) and B1/B10 (display and disk change between sessions) | none |
| §1.2 borderline rule | median within ±10 % of a hard gate: ten runs and min/median/max before the verdict; the limit does not move | B2: a noisy measure decides a hard gate (first-run 47-61 MB) | seven more runs at the gate |
| E-02 / P1 check ±1 MB | the harness reading matches a manual `footprint -p` of the same second within ±1 MB (was ±5 MB: 12 % of the 40 MB gate, 17 % of the 30 MB goal) | B12: a harness fault must be visible against the gate it serves | none; the state is flat from +30 s (52 MB at every sample, §0.2 item 0) |
| §0.6 one batch, D12-D14 | all open questions asked once before E-00 | B3: decisions that appeared mid-run each stopped a stage | none |

### E.3 Reviewed and kept (these already close the review's blockers)

| Review blocker | Where this plan closes it | Verdict |
|---|---|---|
| B1 display | PF-4, P0 "Fit" (primary display at least 1300 px), STOP-0 | covered; holds today |
| B2 acceptance unreachable | numeric gates, EC7 (nothing edited to pass), STOP-9, verdict items (§12.4) | gap on noise: borderline rule added |
| B3 decisions appear late | D1-D11, the STOP table, the closed list of §13.3, §12.4 | covered; D12-D14 added |
| B4 plan numbers wrong | labels [M] [C] [D] [E] [NV], EC6 before/after, Appendix C (16 corrections) | covered by method; one arithmetic slip found (R4-1) |
| B5 vacuous gate | EC4, EC5 (deliberate break for static checks) | gap on `trace --card`: EC12 |
| B6 verify too coarse | every row of §12.2 names its real-run proof and command; recipes RR-1 … RR-13 | covered |
| B7 no regression step | §7.2 hot files, `resource --check` after X1 | gap before X1: EC11 |
| B8 tests under-specified | each card names a test file and function and its red reason | covered |
| B9 plan size | §12 is the index; "Start at §12" | partly: resume rule added |
| B10 environment | PF-5, STOP-0, own worktree and `CARGO_TARGET_DIR` (B-19, B-18) | covered; PF-5 reading clarified, repo volume at 4.2 GiB |
| B11 flaky tests | P0.6 for one control test | gap: §12.1 rule 5 |
| B12 harness faults | PF-8 … PF-12, RR recipes, the manual cross-check of E-02 | covered; tolerance tightened |
| B13 NOT VERIFIED | §13.3 closed list, §12.4 | covered |

### E.4 Not verified in this revision

- A release build of today's tree: the size with the emoji table, the footprint and the start-up numbers are still the 2026-12-15 values on `e77f4460` (E-09 and E-16 measure them).
- PF-3 and PF-6 … PF-12, PF-14 were not re-run (they need a build or the app).
- That `PICTURES` in `emoji.rs` is linked into the release binary is read from the declaration only [C]; no `size`/`nm` was run.
- The drift of line numbers is checked by `git diff -U0` (old-side hunks), not by reading each cited line again.
- Whether the three-agent roles of §4 rule 9 or a direct run applies is the owner's word (D14).


---

## Appendix F · Revision 5 corrections (2026-12-19)

Written by card F-02 of `docs/plan/v7/plan_v6_rev5_remain.md`. As in Appendices C and E, no row above is deleted: the old text stays where it is and carries a pointer to the row below. Each "Is" cell quotes the file that shows it.

| # | Was | Is | Evidence (verbatim) | Where it was said |
|---|---|---|---|---|
| R5-1 | C-11: in the seeded tray-only state the release build holds "**52 MB at every sample, no window, no spike**", so T1b is "already met there" and "the F1 spike belongs to the first window of a session" | The start-up grab of full-size pictures **also happens in the seeded tray state** (Screen Recording granted). On `$BASE` with both displays on the same build read 100 to 101 MB at +5 s; the 52 MB of C-11 was one run ("one run each", §2.2) | `alloc-trace-start-up.md` §2 "tray-only seeded state, Screen Recording granted (RR-2 `tray`)", rows 12 to 17: `to_vec ← cg_image_to_rgba ← grab_display ← capture_displays`, `to_rgba …`, `rgba_image …`, 14,745,600 B and 8,294,400 B; `app-resource-baseline-release-macos.md` Conditions: "with both displays on, the same build read 100 to 101 MB at +5 s with 58 MB of Malloc Large (`E-12.md` §4)" | §0.2 item 0; Appendix C C-11; §13.2 B-2; §1.2 T1a and T1b "Today" |
| R5-2 | F1: "**Hypothesis:** the capture warm-up grabs every display at full size at start and drops the pictures (P3 confirms or names another owner)" | **Confirmed**, and bigger than the hypothesis: each display is grabbed in **three** full copies, not one | `alloc-trace-start-up.md` finding 1: "The warm-up is the owner of the display-sized blocks. Each display is grabbed in three full copies (`to_vec`, `to_rgba`, `rgba_image`) at start: 3 × 14.06 + 3 × 7.91…7.97 MiB, about 66 MiB of address space for two displays"; the fix of card L7: `handoffs/E-12.md` "median +5 s 100 to 51 MB in `idle-real`". The three copies are also made by every real capture (new card K-01 of Rev 5, owner decision D18) | §3 F1; §0.2 item 1 |
| R5-3 | F5 / §0.2 item 4 / §2.2: the real launch idles at "≈ 11 wakeups/s" and "110+ per 10 s", and the accept loop is "the T2 fix" | `IDLEW` of `top` is a **counter since the start**, not a count per window; the rate is the growth between two samples. The accept loop is worth **about 0.07 to 0.1 % of a core and about 1.5 wake-ups per second**, and card C1 (E-08) removed it | `handoffs/E-02.md` §3: "The wake-ups of a window are the growth between its two samples: **83 → 102 in 10 s = 1.9 a second**"; `app-resource-baseline-release-macos.md` verdict on card C1: "worth about **0.07 to 0.1 % of a core and about 1.5 wake-ups per second**: that is what `E-08` removed" | §0.2 item 4; §2.2 (the `single` table and reading 2); §1.2 T2b "Today"; Appendix A `single` row |
| R5-4 | §2.2 reading 3: "**about 10 MB sits outside the large blocks and no card names its owner**" (real launch against `-multi`, at +100 s) | **Not reproduced** on `$BASE` in the fixed conditions of E-09: the two states are the same to the megabyte in every `vmmap` category. What stands out is 27 MB of dirty Malloc Small (card L8) | `app-resource-baseline-release-macos.md` §3 reading: "at +100 s the two states are the same to the megabyte in every category. Plan §2.2 reading 3 … is **not reproduced** on this build and in this condition" | §2.2 reading 3; §0.2 item 2 (last sentence) |

**Not corrected here (other cards own them):** the T3e gate judged at 250 / 200 ms in the E-09 report (card F-01, owner decision D15 "Not approved"); the reduction of T1a to one number (card P-04, D16 "Highest sample"); the "Today" cells that this appendix does not name (card P-06 re-measures them).
