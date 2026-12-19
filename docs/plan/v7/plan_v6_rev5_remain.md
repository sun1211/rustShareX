# Plan v6 · Revision 5 · The remaining work, spec-driven

- **Date:** 2026-12-19 · **Branch:** `v6/resource` · **Last known commit:** `052141c4` ("every row up to E-23", from `small-allocations-start-up.md`).
- **What this file is:** the execution plan for everything in plan v6 Revision 4 (called **V6** below) that has not been proven done. It also covers the problems found by the four results of E-05, E-09, E-11 and E-25.
- **What this file is not:** a new spec. The V6 cards (§5 of V6) stay the spec of each card. This file says what is left, in which order, and how each item is proven.
- **Start at:** §8 (workflow) with card **P-01**. **Stop when:** every row of §7 is DONE, or BLOCKED / STUCK with a written question, or DEFERRED / DROPPED by the owner (quoted).
- **Output files:** `PLAN.md` (this file) · `TASKS.md` (the ledger, §7) · `QUESTIONS.md` (§9) · `REPORT.md` (§10) · `logs/` · `evidence/`, all under `docs/plan/v6/rev5/`.

---

## 1. INPUT

| Field | Value |
|---|---|
| SPEC SOURCES (authority 1 > 2 > 3) | **1.** The owner's answers and decisions: V6 §0.5, V6 §9 (D1–D14), and the decisions of §3.2 below once they are answered. **2.** The V6 targets and gates (V6 §0.1, §1.1, §1.2), and the V6 cards' Spec and Accept lines (V6 §5). **3.** The V6 real-run recipes and tools (V6 §13.4 RR-1 … RR-13, Appendix D). The four result reports are **evidence, not spec**: `docs/plan/v6/alloc-trace-start-up.md` (E-05), `docs/plan/v6/app-resource-baseline-release-macos.md` (E-09), `docs/plan/v6/start-up-profile-macos.md` (E-11), `docs/plan/v6/small-allocations-start-up.md` (E-25). The code and its output are never a source of an expected value. |
| SCOPE | Original rows E-00 … E-62 (§7 part A), and the cards P-01 … C-06 of §5 (§7 part B). |
| COMMANDS: build | `CARGO_TARGET_DIR=$TGT cargo build --release -p sharex-desktop` (RR-1). The e2e build is made by `cargo xtask e2e --suite app_lifecycle`. |
| COMMANDS: tests | unit and integration: `cargo test -p <crate> --test <file> <name>` (the card names it; the output must show its ids and `N passed`). e2e: `cargo xtask e2e --suite <s> [--suite <s> …]`, `cargo xtask e2e --visual`. |
| COMMANDS: gates | `cargo xtask ci`; `cargo xtask resource --scenario <s> --runs <n> [--bin $BASE]`; `cargo xtask resource --check`; `cargo xtask budget`. `cargo xtask trace --card V6-*` is **not** a gate: it checks 0 ids (V6 EC12). |
| COMMANDS: real run | RR-1 build · RR-2 launch in state `tray` or `first-run` · RR-3 sample (`footprint -p`, `ps`, `lsof`, `vmmap -summary`) · RR-4 CPU window (`top -l 2 -s <s>`) · RR-5 real hotkey (`TOOLS/inject`) · RR-6 wake by a second launch · RR-7 close windows (`TOOLS/axclose`) · RR-8 child processes (`TOOLS/kidwatch`) · RR-9 run without Screen Recording (`launchctl submit`) · RR-10 stop own pid · RR-11 keep awake · RR-12 real soak (35 captures, 5 wake/close) · RR-13 peak during a capture. Full text: V6 §13.4. |
| ATTEMPT BUDGET | **2 attempts per card, 2 for a regression fix** (the owner's checklist says "try at most 2 times"; the template says 3; the stricter one applies until D17 is answered). |
| EXECUTION MODE | **One agent works directly. No sub-agent.** Owner, 2026-12-19: "Directly implemented, not use or assign for any sub-agent". This answers V6 D14. |

---

## 2. RULES (they outrank anything said later in this file or in V6)

### 2.1 Truth and scope
- **R1** The spec is the truth: spec > tests > code. Never take an expected value from the current code or its output.
- **R2** If the spec is silent, the item is NOT VERIFIED. Never invent behaviour, data or numbers.
- **R3** A choice the spec does not settle is an OWNER DECISION (Dn). The card that depends on it is BLOCKED-BY Dn. Never solve it "another way".
- **R4** Make the smallest change that meets the spec. Reuse existing code first. No refactor, clean-up, new dependency, new layer, new abstraction, speculative feature, "future-proofing" or unrelated edit. Shared code only when a listed card needs it.
- **R4a** Define the behaviour and the interface (in the card's Expected and Tests fields) before writing any code.

### 2.2 Tests and evidence
- **R5** Test first, and keep the RED output (`logs/<card>-red.txt`). Tests assert behaviour and contract from the spec, never lines of code. A test that is green before the change proves nothing.
- **R6** One BREAK-IT per behaviour: back up the file, break the product, the test must go red, restore, `diff -q` prints nothing.
- **R7** Never weaken a test, expected value, threshold, budget row or reference to pass. Never mock the thing under test. A test changed to match the spec is listed in `QUESTIONS.md` for the owner to veto.
- **R8** Evidence is the real output of a real command, saved under `logs/` or `evidence/` and quoted. **`cargo xtask ci` green, green unit tests or a green CI run never mean done.** The real app run, its logs and the e2e/integration runs decide.
- **R8a** Every conclusion quotes its evidence verbatim and says in one sentence why that evidence supports it.
- **R9** Only these verdicts: **PASS** / **FAIL** / **NOT VERIFIED** (+ exact command) / **BLOCKED** (+ reason).
- **R9a** Report honestly what was tested, what was assumed and what is left open.

### 2.3 Order and completeness
- **R10** A new problem found while working becomes a NEW ledger row. It is not fixed inside the current card.
- **R11** NO SILENT DROP. Every task stays in `TASKS.md` until the end. Only the owner may set DROPPED or DEFERRED, and the owner's words are quoted. Never write "skipped", "out of scope", "for brevity", "similar to above", "later" or "not needed" without a ledger row and a reason.
- **R11a** Do every listed task in the order of §6. Never skip, merge or silently drop one.
- **R11b** Never replace a task with a different approach or a workaround unless the owner explicitly approves it. If a task looks impossible, say so and ask (`QUESTIONS.md`).
- **R12** BOUNDED LOOP: no card gets more than the ATTEMPT BUDGET (§8.2 LOOP GUARD).
- **R13** Safety: one real-app run at a time; stop only your own processes (by pid or a `v6.` launchd label); never touch the owner's data or clipboard (every real-run state is seeded with `"AfterCaptureJob": "SaveImageToFile"`, V6 C-16); never leave the build or the tests broken; never push without the owner's instruction.
- **R14** Every answer ends with a ledger checkpoint (§8.3).
- **R15** Before the final answer, re-read the task list and mark every item DONE / PARTIAL / STUCK / BLOCKED / NOT STARTED. Never write "complete" while any item is not DONE.

### 2.4 Rules kept from V6 (unchanged)
- **V6 EC6** Every number has a "before" and an "after" from the same command on the same machine.
- **V6 EC10** One local commit per card (sub-steps as listed), Conventional Commits, `Refs: V6-<id>`, no AI trailer.
- **V6 EC11** After a product change: re-check the stripped binary size, run one `idle-real`, run the card's suites, and compare with the last DONE row. Worse by more than ±10 % (size: more than +100 KB) is a FAIL. **Pending owner confirmation D12.**
- **V6 EC12** A gate prints how many items it checked; 0 checked is not a pass.
- **V6 §1.2 borderline rule** If a 3-run median is within ±10 % of a hard gate, make 10 runs and show min / median / max. The limit does not move. **Pending D12.**
- **V6 §12.1 rule 5 (flakes)** A red the change cannot explain is run alone 10 times. 10 of 10 green = a flake: write it to `logs/flakes.md` and go on. Never wrap a flaky test in a retry, edit it or ignore it.

### 2.5 How answers are written
- Address the specific point directly. No unrelated or long background.
- Give enough context that a reader without background can follow: say what a number measures and against which limit.

---

## 3. STEP 1 · REQUIREMENTS

### 3.1 Requirements table

`V6` = `docs/plan/v6/PLAN_v6_improve_resource_consume.md` (plan v6 Revision 4); `V6:<n>` = line `n` of that file (P-01 step 5, 2026-12-19: lines checked with `sed -n`, `evidence/P-01-refs.txt`). Other "V6 §x" references in this file stay section names; the card rows are found by `#### <id>` in that file.

| id | Requirement (one sentence) | Source | Type | How to test |
|---|---|---|---|---|
| REQ-T1a | Physical footprint at tray idle (`idle-real`, seeded tray state), +30 s … +5 min: ≤ 40 MB hard, < 30 MB goal. | V6:179 | NONFUNC | `cargo xtask resource --scenario idle-real --runs 3`; reduction rule per D16 |
| REQ-T1b | Footprint at +5 s (`idle-real`): ≤ 60 MB hard, ≤ 40 MB goal. | V6:180 | NONFUNC | same scenario, +5 s sample |
| REQ-T1c | Footprint after the session (S0′): ≤ S0 + 3 MB hard, ≤ S0 + 1 MB goal. | V6:170, V6:181 | NONFUNC | RR-12 on the release build |
| REQ-T1d | Footprint with the main window open, 90 s after start: ≤ 55 MB (1×) / 70 MB (Retina). | V6:182 | NONFUNC | `--scenario idle-window`; Retina is NOT VERIFIED (owner) |
| REQ-T1e | Growth over 50 window open/close cycles ≤ +2 MB (design B only). | V6:183 | NONFUNC | B9 tests, `cycle-50` |
| REQ-T2a | CPU over 5 min at S0 ≤ 0.05 % hard, ≤ 0.01 % goal. | V6:184 | NONFUNC | `idle-real`, `top` window |
| REQ-T2b | Interrupt wake-ups at S0, real launch: ≤ 1/s hard, ≤ 0.2/s goal. | V6:185 | NONFUNC | `idle-real` |
| REQ-T2c | 0 egui frames in 5 s with a window open and idle. | V6:186 | BEHAV | e2e `idle_frames` |
| REQ-T2d | Threads at S0 ≤ 12 hard, ≤ 9 goal. | V6:187 | NONFUNC | `ps -M` in `idle-real` |
| REQ-T3a | Start → tray ready p50/p95 of 10 ≤ 200 / 250 ms. | V6:188 | NONFUNC | `--scenario start-silent --runs 10` |
| REQ-T3b | Start → main window first frame ≤ 300 ms. | V6:189 | NONFUNC | `--scenario start-window --runs 10` |
| REQ-T3c | Idle → active with the UI Down ≤ 200 ms p50. | V6:190 | NONFUNC | `--scenario wake-main --runs 10` |
| REQ-T3d | Idle → active with the UI Up (linger) ≤ 100 ms. | V6:191 | NONFUNC | design B, `wake-main` |
| REQ-T3e | Real hotkey → overlay first frame ≤ **150 ms** hard, ≤ 100 ms goal. | V6:192 (architect §16) | NONFUNC | RR-5 ×10, marks `hotkey_pressed` → `overlay_first_frame` |
| REQ-T3f | CPU time from start to +5 s ≤ 0.30 s hard. | V6:193 | NONFUNC | `start-silent` |
| REQ-T4a | Stripped binary ≤ 38 MB hard, ≤ 30 MB goal. | V6:194 | NONFUNC | `--scenario size` |
| REQ-T4b | gzip -9 ≤ 17 MB, xz -9e ≤ 11 MB. | V6:195 | NONFUNC | `--scenario size` |
| REQ-T4c | `.app` ≤ binary + 2 MB. | V6:196 | NONFUNC | NOT VERIFIED (owner, needs R9-11) |
| REQ-T4d | No size regression: ratchet +100 KB. | V6:197, V6:653 | CONTRACT | `cargo xtask resource --check` |
| REQ-INV1 | Never lose a capture (a failing step keeps the saved file). | CLAUDE.md rule 2; V6:518 (L3), V6:796 (B6) | BEHAV | `cargo test -p sx-feature-tasks safety`; e2e `pipeline` |
| REQ-INV2 | Parity with the `$TS` app: no feature removed; visuals unchanged unless the owner approves. | CLAUDE.md rule 4; V6:347 | BEHAV / LOOK | full e2e, `--visual`, owner side-by-side |
| REQ-INV3 | No warm-up grab without Screen Recording permission. | V6:469 | BEHAV | RR-9 |
| REQ-INV4 | The release build has no control channel and no `app.counters`. | V6:426, V6:429 (P2b, invariant I14) | CONTRACT | `release_has_no_e2e`; `strings $BIN \| grep -c app.counters` → 0 |
| REQ-INV5 | No user content, path or setting value in perf marks or logs. | V6:420, V6:344 | CONTRACT | grep for `/` and `=` in the perf file |
| REQ-PROC1 | Every gate value comes from the budgets file, and the budgets file equals V6 §1.2 (V6 EC7). | V6:122 | CONTRACT | diff `xtask/budgets/resource.toml` against V6 §1.2 |
| REQ-PROC2 | A baseline reproduces within ±10 % in a second run. | V6:444 | NONFUNC | P-06 |

### 3.2 DECISION REGISTER

D1–D9 were answered on 2026-12-15 (V6 §0.5). D14 is answered by this request (§1). The rest are open or need confirming.

**Answers recorded by P-03 (2026-12-19; quotes and sources in `docs/plan/v6/rev5/QUESTIONS.md`):** D10 = A, D11 = all 12 ids, D12 = adopt Revision 4 (all three already in `handoffs/P0-red-list.md:62`, 2026-12-17) · D13 = declined, **T4a gate stays and is reported FAIL**, U-09 DROPPED by the owner · D15 = 250 ms not approved (F-01 restores 150 / 100) · D16 = highest sample in the window · D17 = 2 · D18 = K-01 approved · D19 = (f) retro-approved · D20 = approved · D21 = accept + record `$BASE` · D22 = retro-approved · D23 = accept as is (**conflicts with the later "approve all"; P-06 asks again**) · D24 = two displays (the owner connects the second display) · D25 = empty `HOME` · D27 = record only · D26 = asked after P-07.

| # | Question | Options | Recommended | Blocks |
|---|---|---|---|---|
| D10 | F-HIST-11: A or B (V6 §9). | A / B | confirm the answer used in P0 | P-01 (confirm only) |
| D11 | Which red visual baselines were approved in P0. | per id | confirm the answer used in P0 | P-01 (confirm only) |
| D12 | Confirm the Revision 4 rules EC11, EC12, the flake rule, the resume rule, the borderline rule and the ±1 MB check. | confirm / reject per rule | confirm | every card from P-04 on (EC11 applies) |
| D13 | The 9 MB emoji table (`features/domain/editor/data/emoji-noto.tsv`, `include_str!`) keeps T4a above 38 MB. | (a) shrink it with a new card U-09; (b) accept a larger binary and change T4a | measure first (U-09 step 0), then (a) | U-09, C-01 |
| D14 | Execution mode. | — | **answered:** one agent, directly, no sub-agent | — |
| D15 | The E-09 report judged T3e against **250 / 200 ms**; V6 §1.2 says **150 / 100 ms**. Was 250 ever approved? | (a) not approved: restore 150 / 100 in the budgets file (F-01); (b) approved: quote the approval | (a) | F-01, U-21, C-01 |
| D16 | T1a's window is "+30 s … +5 min", but the spec does not say how to reduce it to one number. E-09 reported the +30 s sample (74 MB); the same runs end at 48–49 MB. | (a) the highest sample in the window; (b) the +5 min sample; (c) the median of the samples | (a): the gate covers the whole window | P-04, every T1a verdict |
| D17 | Attempt budget. | 2 (owner checklist) / 3 (template) | 2 | §8.2 |
| D18 | The capture conversion makes **three full copies per display** (`to_vec`, `to_rgba`, `rgba_image` in `cg_image_to_rgba`). That runs on the warm-up **and on every real capture**. No V6 card covers it. | (a) new card K-01 (one RGBA buffer per grab); (b) add it to L2; (c) record only | (a) | K-01 |
| D19 | E-11 found the display list at start (`MacPlatform::displays`, about 7 ms CPU + 12 ms asleep). Add it as S2 item (f)? | approve / reject | approve | U-03 step (f) |
| D20 | New perf marks to split T3e (`hotkey_received`, `grab_started`, `grab_done`, `overlay_window_created`): same mechanism as D1, static names, no content. | approve / reject | approve | P-05 |
| D21 | E-11 ran out of order (on `052141c4`, after E-22 and E-23; V6 places it before E-12). | (a) accept as is; (b) also re-record the plain profile on `$BASE` | (a) + (b) (cheap, 1 record) | P-09 |
| D22 | E-25 replaced the 64 KiB tracer with `malloc_history` without asking first. | retro-approve / redo with the tracer | retro-approve (the tracer cannot see non-Rust or < 64 KiB allocations) | P-08 |
| D23 | E-09's second pass missed ±10 % on T2b (1.58 → 2.03) and T3c (145 → 175 ms). | (a) re-run those two with 10 runs each and judge on that; (b) accept as is | (a) | P-06 |
| D24 | Gate numbers on one display or on two (the V6 machine has two; E-09 ran with one). | two / one | two (V6 §1.1 machine) | P-02, P-06 |
| D25 | Timed runs use an empty `HOME`, so no Keychain read (E-09 did; a real `HOME` showed a 34–443 s Keychain dialog). | (a) empty `HOME` for all gates, one real-`HOME` run as NOT VERIFIED; (b) real `HOME` with an approved signed build | (a) | P-02 |
| D26 | The fix scope for the soak growth (T1c: +141 … +307 MB in e2e with 320×200 pictures). | asked with the numbers of P-07 | — | F-03 |
| D27 | Window and Dock icon buffers: 5–11 transient 1 MiB blocks at start (`render_logo`, `dock_icon`, `to_winit_icon`, `set_title_and_icon_mac`). | (a) new fix card; (b) record only (below L8's "live > 1 MB" rule) | (b) | F-04 |

### 3.3 Setup proof (must hold before any number is taken)

| # | Condition | Why | Card |
|---|---|---|---|
| SP-1 | The ledger states of E-00 … E-25 are read from their handoffs and commits, not assumed. | This file only saw four result reports. | P-01 |
| SP-2 | Two displays on, as in the V6 machine (2560×1440 + 1080×1920), or D24 answered. | The warm-up scales with displays (E-05). | P-02 |
| SP-3 | No Keychain dialog inside a timed window. | E-05 runs waited 443 s and 34 s. | P-02 |
| SP-4 | The machine is quiet: no other build or test while measuring. | E-25 measured 51 MB with "another build running"; stripped binaries read 41 MB. | P-02 |
| SP-5 | The harness reduces each gate to one number the way the spec (or D16) says, and every column has data. | The `idle-matrix` "threads at +30 s" column reads 0 for every variant (E-09 §5). | P-04 |
| SP-6 | The budgets file equals V6 §1.2. | T3e was judged against 250 ms (E-09 §1). | F-01 |

---

## 4. STEP 2 · GAP TABLE (from the four results; current HEAD values are re-read by P-06)

"Base" = `$BASE`, commit `48df4d2a`, one display (E-09). "HEAD" = `052141c4`. A HEAD value that no report gives is **NOT VERIFIED**.

| id | Variant | Type | Sev | Difference | Spec value (source) | Current value | Evidence | Common cause | Req |
|---|---|---|---|---|---|---|---|---|---|
| G-01 | `idle-real`, tray | NONFUNC | S2 | T1a over the hard gate | ≤ 40 MB (V6 §1.2) | Base: 74 MB at +30 s, 48–49 MB at +5 min. HEAD: "41 MB at the same state" (stripped, +30 s, `idle-tray` launch) | E-09 §1 "T1a … **74** [57 .. 75]"; E-09 §6 `footprint_end_mb` 48 / 49 / 49; E-25 §1 "the stripped release binaries measure 41 MB" | CC-2, CC-3 | REQ-T1a |
| G-02 | `idle-real` and `idle-tray` (seeded) | NONFUNC | S2 | Start-up spike also in the seeded tray state. V6 C-11 said "52 MB flat, no spike". | ≤ 60 MB at +5 s | Base, 1 display: 74 MB; 2 displays: 100–101 MB. HEAD: NOT VERIFIED | E-05 run 2 rows 12–17 (`grab_display` blocks in the tray state); E-09 header "100 to 101 MB at +5 s … with both displays on" | CC-1 | REQ-T1b |
| G-03 | real hotkey | NONFUNC + CONTRACT | S2 | Over the gate, and judged against the wrong gate | ≤ 150 ms (V6 §1.2 T3e) | Base: 246.7 ms p50 of 20; the report's gate: 250 ms | E-09 §4 "T3e today: p50 246.7 ms"; E-09 §1 row "T3e … 250 / 200 ms" | CC-1 (likely; no mark proves it), CC-3 | REQ-T3e, REQ-PROC1 |
| G-04 | size | NONFUNC | S2 | Binary over the gate | ≤ 38 MB | Base: 54.45 MB stripped; `__TEXT.__const` 14,756,168 B | E-09 §6 size `binary_bytes 54451680` | — (emoji table, D13) | REQ-T4a, T4b |
| G-05 | `soak-35` (e2e, 320×200 fake display) | NONFUNC | S3 | Growth far beyond what the pixels explain (35 × 320×200×4 ≈ 9 MB) | ≤ S0 + 3 MB (release) | +141 / +226 / +307 MB | E-09 §6 soak-35 `growth_mb 141 226 307` | unknown → P-07 | REQ-T1c |
| G-06 | `idle-real` | NONFUNC | S1 | Wake-ups over the gate at Base | ≤ 1/s | Base 1.58 and 2.03/s; after E-08 "0.01 to 0.02 per second" (quoted, not re-run here) | E-09 §2, §5 | — | REQ-T2b |
| G-07 | `idle-real` | NONFUNC | S1 | Threads over the gate at Base | ≤ 12 | Base 20; HEAD NOT VERIFIED (C4 is in "rows up to E-23") | E-09 §1 T2d | — | REQ-T2d |
| G-08 | `start-silent` | NONFUNC | S2 | Over the gate at Base; about 130 of 175 ms is eframe/winit/AppKit/Metal set-up in a `-silent` start | ≤ 200 ms | Base 266 ms. HEAD: `tray_ready` +174.6 ms from `main_entered`; spawn → mark NOT VERIFIED (about +35 ms by E-11, [D]) | E-09 §1; E-11 §1 "`tray_ready` +174.6 ms"; E-11 §5 "about 130 ms of the start is the window system" | CC-2 | REQ-T3a |
| G-09 | `start-window` | NONFUNC | S1 | Over the gate | ≤ 300 ms | Base 310.2 ms | E-09 §1 T3b | CC-2 | REQ-T3b |
| G-10 | `start-silent` | NONFUNC | S1 | Over the gate | ≤ 0.30 s | Base 0.31 s | E-09 §1 T3f | CC-2 | REQ-T3f |
| G-11 | `idle-window` | NONFUNC | S2 | Over the gate | ≤ 55 MB | Base 72 MB; 0.23 % CPU, 2.3 wake-ups/s with the window open | E-09 §1 T1d; §6 idle-window | CC-2 | REQ-T1d, T2c |
| G-12 | `idle-real` | NONFUNC | S1 | CPU over the gate at Base | ≤ 0.05 % | Base 0.1097 %; after E-08 "0.0033 %" (quoted) | E-09 §1 T2a, §5 | — | REQ-T2a |
| G-13 | P4 second pass | NONFUNC | S1 | Reproduction outside ±10 % | ±10 % (V6 P4 Accept) | T2b +28.5 %, T3c +20.5 % | E-09 §2 "Two rows are not within ±10 %" | CC-3 | REQ-PROC2 |
| G-14 | `idle-matrix` | SETUP | S2 | Threads column is 0 for every variant; `-silent` reads 0.25/s in the 60 s window but 1.58/s in the 5 min `idle-real` | data in every column; same flags give comparable rates | 0 / 0 / 0 / 0; 0.25 vs 1.58 /s | E-09 §5 table; §6 idle-real `T2b 1.58` | CC-3 | REQ-T2b, T2d |
| G-15 | every capture and the warm-up | STRUCT | S2 | Three full RGBA copies per display per grab | no V6 card covers it (spec silent → D18) | 3 × 14.06 MiB (2560×1440) + 3 × 7.91–7.97 MiB (1080×1920) | E-05 "Each display is grabbed in three full copies (`to_vec`, `to_rgba`, `rgba_image`)" | CC-1 | REQ-T1b, T3e |
| G-16 | tray idle, heap | NONFUNC | S2 | About 16 MB of Malloc Small has no owner (blocks 1 KiB – 1 MiB, including 27 × 272 KB) | V6 L8 step 1: "top 10 owners of each residue" | 26.8 MB on the heap; owners listed only for blocks < 1 KiB (10.8 MB) | E-25 §1 "272 KB ×27"; "106,353 are under 1 KiB and together 10.8 MB" | — | REQ-T1a |
| G-17 | tray idle, no window | NONFUNC | S3 | The UI stack is resident with no window: IOSurface 5.8, Untagged 4.2, graphics 2.4, IOAccelerator 1.5, CoreAnimation 1.3, CG Image 1.1 MB, + 4.9 MB of eframe/AppKit malloc | the G0 target S0 ≤ 28 MB (V6 B0) | ≈ 17 MB [D, sum of the quoted lines] | E-25 §1 `footprint` categories; §2 row 1 "53,510 … 4,879 KiB … eframe::run_native" | CC-2 | REQ-T1a goal |
| G-18 | signed binary, real `HOME` | SETUP | S2 | Keychain dialog blocks the start | no dialog inside a timed window | 443 s and 34 s wait before `tray_ready` | E-05 "Not verified" first bullet | CC-3 | all T3 |
| G-19 | machine | SETUP | S1 | One display instead of two | V6 §1.1 machine: two displays | `displays=1` | E-09 "Conditions": "**one**: DELL P2319H" | CC-3 | all T1 |
| G-20 | T1a reduction | CONTRACT | S1 | The spec gives a window, not a reduction rule | V6 §1.2 T1a "+30 s … +5 min" | report used the +30 s sample | E-09 §1 vs §6 `footprint_end_mb` | CC-3 | REQ-T1a |
| G-21 | E-25 measurement | SETUP | S1 | The symbols build measured 51 MB while another build ran; stripped builds measure 41 MB | quiet machine (V6 §1) | 51 vs 41 MB | E-25 §1 first row | CC-3 | REQ-T1a |
| G-22 | E-11 | SETUP | S1 | Profile taken after E-22/E-23, against the V6 order | V6 §12 order (E-11 before E-12) | profile on `052141c4` | E-11 header | — | process (D21) |
| G-23 | E-25 | SETUP | S1 | Tool swapped without approval | V6 L8 step 1 (tracer at 64 KiB) | `malloc_history` | E-25 "Deviation (EC2)" | — | process (D22) |
| G-24 | V6 text | CONTRACT | S1 | V6 C-11, F1, F5 and §2.2 reading 3 are refuted or changed by evidence | — | see G-02, G-15, G-06; reading 3: "not reproduced" | E-09 §3 "**not reproduced** on this build" | CC-4 | — |
| G-25 | T2c, T3d, T1e | STATE | S4 | Not measurable on the current build | V6 §1.2 | no scenario | E-09 §1 "Not measured by any scenario" | CC-2 | REQ-T2c, T3d, T1e |
| G-26 | start icons | NONFUNC | S1 | 5–11 transient 1 MiB icon buffers | spec silent → D27 | 5 to 11 | E-05 table row "1,048,576 to 1,048,592 … 5 to 11" | — | — |

**Common causes**
- **CC-1 Capture conversion copies three times** (G-02, G-03, G-15) → one shared card K-01 (BLOCKED-BY D18).
- **CC-2 The UI stack lives in the process with no window** (G-01 goal, G-08 … G-11, G-17, G-25) → this is the V6 G0 question; it is not a new card. It is decided at I-02 (E-37) with the B0 numbers, and built by design B (U-13 … U-27) or design A (U-28 … U-31).
- **CC-3 The measuring chain is not yet reproducible** (G-13, G-14, G-18 … G-21) → cards P-02, P-04, P-06.
- **CC-4 V6 text is out of date** (G-24) → card F-02.

---

## 5. STEP 3 · PLAN: the cards

**Definition of Done (DoD), used by every card's "Done when":** (1) the RED output of every new test is saved and red for the reason the card names; (2) the test is green after the change; (3) every BREAK-IT made the named test red and `diff -q` is empty after the restore; (4) the card's real run is PASS in every variant it lists, with the app log scanned for new errors or warnings (or "none" written); (5) regression zero by V6 EC11 (if D12 confirms it); (6) the card's requirement ids are named in `REPORT.md` with their verdict; (7) one commit, worktree clean, ledger row updated with its evidence file. A card that changes no product code replaces (1)–(3) with "the measurement is shown able to fail" (V6 EC12) where the card says so.

"n/a" fields carry their reason.

### 5.1 P · Prerequisites

#### P-01 · Ledger reconciliation of E-00 … E-25
| Field | Content |
|---|---|
| Task | Set the true state of every original row E-00 … E-25 from its handoff, commit and evidence, and record the plan file path. |
| Requirement | SP-1; all REQ (state of the work) |
| Evidence | This plan saw only four reports; E-25 says "every row up to E-23" is on `052141c4`. |
| Expected | V6 §12.1 rule 1: a row is DONE only with every RP line PASS and pasted. |
| Depends on | none |
| Steps | 1. `git log --oneline e77f4460..HEAD` and list `Refs: V6-*` per commit. 2. For each row E-00 … E-25, open `docs/plan/v6/handoffs/<row>.md` and check each RP line of V6 §12.2 for a pasted PASS output. 3. Set the row state in §7 part A: DONE (all RP lines PASS), PARTIAL (name the missing lines), or NOT STARTED. 4. Read D10 and D11 answers from `handoffs/E-01.md`. 5. Record the path of the V6 file and replace each "V6 §x" in §3.1 with `path:line`. |
| Tests | n/a: no product change; the output is the reconciled ledger. |
| Break-it | n/a: no product change. |
| Real run | n/a: reads files only. |
| Verify | `git log --oneline e77f4460..HEAD`; `ls docs/plan/v6/handoffs/`; `git status` clean. |
| Done when | every E-00 … E-25 row has a state with a quoted evidence line; D10/D11 answers quoted. |

#### P-02 · Measuring environment
| Field | Content |
|---|---|
| Task | Make the machine match the measuring conditions and prove it before any number. |
| Requirement | SP-2, SP-3, SP-4; all NONFUNC REQ |
| Evidence | G-18, G-19, G-21 |
| Expected | V6 §1 (release build, quiet machine) and §13.1 PF-1 … PF-18; two displays per D24; empty `HOME` per D25. |
| Depends on | P-01; D24, D25 (BLOCKED-BY D24, D25 until answered; PF lines that do not depend on them run at once) |
| Steps | 1. Re-run PF-1, PF-3, PF-4, PF-5, PF-13, PF-15, PF-17, PF-18 and save the output. 2. Write `evidence/P-02-quiet.txt`: `ps -A -o pid,%cpu,comm \| sort -k2 -nr \| head` before every measuring session; a process above 5 % CPU means not quiet. 3. Write the launch environment used by every timed run (empty `HOME`, seeded `$RR/p`) to `evidence/P-02-env.txt`. 4. Check that a timed launch reaches `tray_ready` without a dialog: one RR-2 `tray` launch, `cat $RR/perf.txt`. |
| Tests | the PF outputs themselves (each shows its value). |
| Break-it | start the run with the real `HOME`: the Keychain wait must show in the time to `tray_ready` (proves the check can see it). |
| Real run | RR-2 `tray`, RR-3 at +5 s, RR-10. |
| Verify | `TOOLS/preflight` shows `displays=2` (or D24 answer); `cat $RR/perf.txt` has `tray_ready` within 1 s of start. |
| Done when | all PF lines PASS or have an owner answer; quiet check and env files saved. |

#### P-03 · Owner decision batch
| Field | Content |
|---|---|
| Task | Ask D12, D13, D15 … D27 in one numbered message and record the answers. |
| Requirement | R3 |
| Evidence | §3.2 |
| Expected | each answer quoted in `QUESTIONS.md` with its date. |
| Depends on | none (sent at the start of the session, together with P-01) |
| Steps | 1. Copy §9 into `QUESTIONS.md`. 2. Send it. 3. On each answer, update §3.2 and unblock the cards it names. |
| Tests | n/a: a question, not a change. |
| Break-it | n/a. |
| Real run | n/a. |
| Verify | `QUESTIONS.md` has an answer or "open" per Dn. |
| Done when | every Dn is answered or still listed as open with the cards it blocks. |

#### P-04 · Harness fixes: reduction rule, matrix threads, min/median/max
| Field | Content |
|---|---|
| Task | Make `cargo xtask resource` reduce T1a by the rule of D16, fill the `idle-matrix` thread column, and print min / median / max for every gate. |
| Requirement | SP-5; REQ-T1a, T2d, PROC2 |
| Evidence | G-14 ("Threads at +30 s … 0" for every variant, while §6 shows `threads_100s` 18–20), G-20 |
| Expected | V6 P1 Spec (scenarios, output schema); D16 for the reduction; V6 §1.2 borderline rule (min/median/max). |
| Depends on | P-01; BLOCKED-BY D16 for step 2 |
| Steps | 1. In `xtask/src/resource/scenario.rs`, sample threads in `idle-matrix` at the time the report column names, or rename the column to the time it is sampled (the smaller change that matches V6 P1). 2. In `xtask/src/resource/report.rs`, compute T1a by D16 over all samples in +30 s … +5 min. 3. Print min / median / max per gate row. |
| Tests | `xtask/tests/resource.rs::idle_matrix_reports_threads_for_every_variant` (fixture of real `ps -M` output → non-zero); `…::t1a_is_reduced_by_the_rule_of_d16` (samples 74, 74, 57, 49 → the D16 value, e.g. 74 for "highest"); both red first. |
| Break-it | make the reducer return the first sample: the D16 test goes red. |
| Real run | `cargo xtask resource --scenario idle-matrix --runs 1` on `$BASE`: the thread column is 18–20, not 0. |
| Verify | `cargo test -p xtask resource`; the real run above; `cargo xtask ci`. |
| Done when | DoD; the matrix table shows non-zero threads for all four variants. |

#### P-05 · Marks that split hotkey → overlay
| Field | Content |
|---|---|
| Task | Add four static perf marks between `hotkey_pressed` and `overlay_first_frame`. |
| Requirement | REQ-T3e, REQ-INV5 |
| Evidence | G-03: real 247 ms vs e2e 35–51 ms; no mark shows where the 200 ms go. |
| Expected | D20 names: `hotkey_received`, `grab_started`, `grab_done`, `overlay_window_created`; V6 P2 rules (static names, off unless `SHAREX_PERF=1`). |
| Depends on | BLOCKED-BY D20; P-02 |
| Steps | 1. Add the four names to `apps/desktop/src/perf.rs`. 2. Place each mark at its call site (hotkey sink, before and after `capture_displays`, at overlay window creation). |
| Tests | e2e `app_lifecycle.rs::a_region_capture_writes_the_six_capture_marks_in_order` (fake hotkey; order `hotkey_pressed` < `hotkey_received` < `grab_started` < `grab_done` < `overlay_window_created` < `overlay_first_frame`; red first: marks absent); the existing "no `/` or `=`" test stays green. |
| Break-it | remove the `grab_done` mark: the order test goes red. |
| Real run | RR-2 `tray` with `SHAREX_PERF=1`, RR-5 ten times, `grep` the six marks, table of the five intervals. |
| Verify | `cargo xtask e2e --suite app_lifecycle`; RR-5 run; `strings $BIN \| grep -c app.counters` → 0. |
| Done when | DoD; the five intervals of 10 real presses are in `evidence/P-05-t3e-split.txt`. |

#### P-06 · Re-baseline `$BASE` and HEAD (STEP 2 snapshot)
| Field | Content |
|---|---|
| Task | Re-measure `$BASE` under the fixed conditions to close V6 P4's reproduction line, and take the same table on HEAD as the current gap snapshot. |
| Requirement | REQ-PROC2 and every NONFUNC REQ |
| Evidence | G-13 (T2b +28.5 %, T3c +20.5 %), G-19 (one display) |
| Expected | V6 P4 Accept (every §1.2 row; second run within ±10 %); D23 for T2b and T3c (10 runs). |
| Depends on | P-02, P-04; BLOCKED-BY D23, D24 |
| Steps | 1. On `$BASE`: every scenario of V6 P1, 3 runs (10 for latency; 10 for T2b and T3c per D23), two passes. 2. The same set once on the HEAD release build. 3. Write the tables into `docs/plan/v6/app-resource-baseline-release-macos.md` (new section, the old one kept) and the HEAD column into §4 of this file. |
| Tests | n/a: measurement; V6 EC12 → each scenario prints its run count. |
| Break-it | n/a: no product change. The harness's own break-it is in P-04. |
| Real run | the scenarios themselves (release binaries, two displays, empty `HOME`, quiet check before each). |
| Verify | `cargo xtask resource --scenario <s> --runs <n> --bin $BASE`; the same with `--bin $BIN`. |
| Done when | every §1.2 row has a Base and a HEAD value or NOT VERIFIED + command; pass 2 within ±10 % per row, or the row is FAIL with both values. |

#### P-07 · Attribute the soak growth (no code)
| Field | Content |
|---|---|
| Task | Name what grows by +141 … +307 MB during `soak-35`. |
| Requirement | REQ-T1c |
| Evidence | G-05 |
| Expected | V6 §1.2 T1c (≤ S0 + 3 MB on the release build). |
| Depends on | P-02 |
| Steps | 1. e2e: `footprint -p` categories and `vmmap -summary` at S0, after 35 captures only, after 5 editor cycles only, after both. 2. Release: RR-12 with the same samples. 3. Write `docs/plan/v6/soak-growth.md`: per category, the growth per phase. |
| Tests | n/a: no product change. |
| Break-it | n/a. |
| Real run | RR-12 on HEAD release; `soak-35` on the e2e build. |
| Verify | the files of step 3 with quoted `footprint` output. |
| Done when | each category that grows by ≥ 1 MB is named with its phase; D26 is asked with the numbers. |

#### P-08 · Finish L8 step 1 (reopens E-25)
| Field | Content |
|---|---|
| Task | Name the owners of the Malloc Small blocks from 1 KiB to 1 MiB, starting with the 27 × 272 KB group. |
| Requirement | REQ-T1a |
| Evidence | G-16, G-21 |
| Expected | V6 L8 step 1: "top 10 owners of each residue"; "no change is made without a number". |
| Depends on | P-02; BLOCKED-BY D22 (tool) |
| Steps | 1. Quiet machine, stripped symbols-kept build, `MallocStackLogging=1`, +30 s. 2. `malloc_history <pid> -allBySize`, grouped by size class ≥ 1 KiB. 3. Add the table to `small-allocations-start-up.md` (new section). 4. Each owner ≥ 1 MB not needed in tray mode becomes a NEW ledger row (V6 L8 step 2), not a fix here. |
| Tests | n/a: measurement. |
| Break-it | n/a. |
| Real run | RR-2 `tray` with the environment above. |
| Verify | `heap -s`, `malloc_history` outputs saved. |
| Done when | the 27 × 272 KB group and the top 10 of 1 KiB – 1 MiB have named owners, or "not found" with the command. |

#### P-09 · Plain start-up profile on `$BASE`
| Field | Content |
|---|---|
| Task | Record the plain Time Profiler run on `$BASE` so S1–S3 have the pre-change profile V6 asked for. |
| Requirement | REQ-T3a |
| Evidence | G-22 |
| Expected | V6 P5 Spec and Accept. |
| Depends on | BLOCKED-BY D21 (only if (b)); P-02 |
| Steps | 1. Line-tables build of `48df4d2a`. 2. `xcrun xctrace record --template 'Time Profiler' --time-limit 5s --launch -- <bin> -silent`. 3. Same export and report script as E-11; add a section to `start-up-profile-macos.md`. |
| Tests | n/a. |
| Break-it | n/a. |
| Real run | the record itself. |
| Verify | the exported report shows CPU + asleep within 20 ms of the `tray_ready` mark. |
| Done when | the section exists with the comparison Base vs HEAD. |

### 5.2 F · Behaviour and contract fixes

#### F-01 · Budgets file equals the spec (T3e)
| Field | Content |
|---|---|
| Task | Set the T3e row of `xtask/budgets/resource.toml` to the V6 §1.2 values, and judge E-09's T3e again. |
| Requirement | REQ-PROC1, REQ-T3e |
| Evidence | G-03: E-09 §1 "T3e … 250 / 200 ms … within the hard gate by 3 ms" |
| Expected | V6 §1.2 T3e: hard 150 ms, goal 100 ms. |
| Depends on | BLOCKED-BY D15 |
| Steps | 1. `git log -p xtask/budgets/resource.toml` to find when 250 entered (quote it). 2. If D15 = (a): set 150 / 100. 3. Change the T3e verdict in E-09's report to FAIL with a dated note (the old line kept). 4. Diff every other row against V6 §1.2 and list any other mismatch as a NEW row. |
| Tests | `xtask/tests/resource.rs::the_budgets_file_matches_the_plan_gates` (table of V6 §1.2 hard/goal values hard-coded from the spec; red now on T3e). |
| Break-it | set T3e back to 250: the test goes red. |
| Real run | `cargo xtask resource --check` on the E-09 RR-5 data: exits 1 naming T3e. |
| Verify | `cargo test -p xtask resource`; `cargo xtask resource --check`. |
| Done when | DoD; every row of the budgets file equals V6 §1.2. |

#### F-02 · Correct the V6 text that evidence has refuted
| Field | Content |
|---|---|
| Task | Add a dated correction appendix to V6 for C-11, F1, F5 and §2.2 reading 3. |
| Requirement | CC-4 |
| Evidence | G-02, G-06, G-15, G-24 |
| Expected | V6 practice of Appendix C / E: rows are corrected, never deleted. |
| Depends on | P-01 |
| Steps | 1. Write V6 Appendix F with one row per correction: was / is / quoted evidence. 2. Point §0.2 item 0 and C-11 to it. |
| Tests | n/a: docs. |
| Break-it | n/a: docs. |
| Real run | n/a: docs. |
| Verify | `cargo xtask ci` (doc checks). |
| Done when | the appendix exists with quoted evidence for each row. |

#### F-03 · Fix the soak growth (scope from P-07)
| Field | Content |
|---|---|
| Task | Remove the growth named by P-07, in the scope the owner sets. |
| Requirement | REQ-T1c |
| Evidence | G-05; `docs/plan/v6/soak-growth.md` (P-07) |
| Expected | V6 §1.2 T1c: ≤ S0 + 3 MB on the release build. |
| Depends on | P-07; BLOCKED-BY D26 |
| Steps | defined after D26 (one change per step, the owner's scope only). |
| Tests | the e2e soak test of V6 X3 that matches the named owner (e.g. `editor_open_close_20_times_grows_at_most_5_mb`), red first. |
| Break-it | undo the fix: the soak test goes red. |
| Real run | RR-12 on the release build, S0′ − S0. |
| Verify | `cargo xtask e2e --suite idle_release`; RR-12. |
| Done when | DoD; RR-12 S0′ ≤ S0 + 3 MB, or FAIL with the number. |

#### F-04 · Icon buffers at start
| Field | Content |
|---|---|
| Task | Record the transient icon buffers; build a fix only if the owner asks. |
| Requirement | — (spec silent) |
| Evidence | G-26 |
| Expected | NOT VERIFIED: no spec value. |
| Depends on | BLOCKED-BY D27 |
| Steps | (b): write the row in `REPORT.md`. (a): defined after the answer. |
| Tests | n/a until (a). |
| Break-it | n/a until (a). |
| Real run | n/a until (a). |
| Verify | n/a until (a). |
| Done when | the owner's answer is applied. |

### 5.3 K · Shared base (one card per common cause)

#### K-01 · One RGBA buffer per grab (CC-1)
| Field | Content |
|---|---|
| Task | Make `cg_image_to_rgba` produce the RGBA picture with one full-size buffer instead of three. |
| Requirement | REQ-T1b, REQ-T3e, REQ-INV1, REQ-INV2 |
| Evidence | G-15: E-05 rows 10, 12, 14 (`to_vec`, `to_rgba`, `rgba_image`, 14,745,600 B each, thread `unnamed`, under `grab_display`). |
| Expected | D18 (a); pixels byte-identical to today's (REQ-INV2); V6 L7 latency rule (first capture not slower). |
| Depends on | BLOCKED-BY D18; P-02, P-05 |
| Steps | 1. Read `crates/platform/src/native/macos/capture.rs` `grab_display` / `cg_image_to_rgba`; write the three copies and why each exists into the attempt log. 2. Convert the CGImage rows (with their row padding, 4,352 B for 1080 wide) into the final buffer in one pass. |
| Tests | native contract `crates/platform/tests/contract/capture.rs::a_grab_allocates_one_frame` (counting allocator; peak live bytes during one grab ≤ 1 frame + 1 MiB; red now ≈ 3 frames); `…::a_grab_has_the_same_pixels_as_before` (a fixed CGImage with padded rows → expected bytes hard-coded from the input, not from today's output). |
| Break-it | put the extra `to_vec` back: the first test goes red. |
| Real run | RR-13 peak over one real capture, Base vs new; RR-5 ten times with the P-05 marks: `grab_started` → `grab_done` before/after; `idle-real` +5 s footprint with two displays. |
| Verify | `cargo test -p sx-platform --test contract capture`; e2e `capture_kinds`, `pipeline`, `--visual`; the real runs. |
| Done when | DoD; peak per grab lower by about 2 frames [E]; T3e and T1b before/after recorded. |

### 5.4 U · Units (the remaining V6 cards)

Every U card's Expected is its V6 card (Spec + Accept); its Real run and Verify are its V6 §12.2 row. They are repeated here only where the evidence changed them.

#### U-01 · Z2 build-profile matrix (E-24)
| Task | Measure the build variants (a)–(f) and keep only those that pass the size rule. |
|---|---|
| Requirement | REQ-T4a, T4b |
| Evidence | G-04 (54.45 MB) |
| Expected | V6 §5.6 Z2; D3 = no (`panic = "abort"` measured, not adopted). |
| Depends on | P-01 (state of E-24), P-02 |
| Steps | V6 Z2 variants (a) `lto = "fat"`, (b) `opt-level = "s"` for cold crates, (c) for all, (d) `panic = "abort"` measure only, (e) `-dead_strip_dylibs`; each in its own scratch `CARGO_TARGET_DIR`, deleted after reading. |
| Tests | the size table (every column); `crates/platform/tests/panic_boundary.rs` red under (d). |
| Break-it | (d) itself is the break: the panic-boundary test must go red. |
| Real run | `app_lifecycle` + `pipeline_flows` on each variant's binary. |
| Verify | `ls -l`, `gzip -9`, `cargo xtask budget` ratio per variant. |
| Done when | DoD; table complete; failing variants are `awaiting-verdict` (V6 §12.4). |

#### U-02 · L3 drop raw pixels after save (E-26)
| Task | Release raw RGBA once the last step that needs it ends, also for a failed task. |
|---|---|
| Requirement | REQ-T1c, REQ-INV1 |
| Evidence | V6 F3; G-05 (growth owner may differ: P-07) |
| Expected | V6 §5.2 L3. |
| Depends on | L1, L2 states from P-01; P-07 (so the gain is read against the named owner) |
| Steps | V6 L3 step 1 (list consumers after save), then the release. |
| Tests | `pipeline_release.rs::a_failed_upload_keeps_the_file_and_holds_no_pixels`, `…::a_retry_reads_the_saved_file`. |
| Break-it | skip the release: the first test goes red. |
| Real run | RR-12 ≤ S0 + 10 MB. |
| Verify | `cargo test -p sx-feature-tasks --test pipeline_release`; `cargo test -p sx-feature-tasks safety`; e2e `pipeline`. |
| Done when | DoD. |

#### U-03 · S2 nothing optional at start (E-27a–f)
| Task | Six sub-commits: (a) permission checks, (b) history DB, (c) window factories, (d) one language bundle, (e) unused hubs, (f) display list only when a saved position needs it. |
|---|---|
| Requirement | REQ-T3a, T3f, T1a |
| Evidence | E-11 §5: (b) 1–3 ms, (c)/(e) "a few ms", (a) not on the main thread, (d) memory 1.4 MB live (E-25 §2 row 2), (f) about 19 ms |
| Expected | V6 §5.4 S2; (f) by D19. |
| Depends on | P-02, P-09; (f) BLOCKED-BY D19 |
| Steps | one sub-commit per item, in the order a–f. |
| Tests | V6 S2 tests with `app.counters`; for (d) `…::only_the_current_language_bundle_is_parsed`; for (f) `wiring_*::start_with_no_saved_position_lists_no_displays` (fake platform counts `displays()` calls: 0; red now: 1). |
| Break-it | per item: undo it, its counter test goes red. |
| Real run | `start-silent` ×10 before/after each sub-commit; `idle-real` footprint for (d). |
| Verify | V6 E-27 row; full e2e. |
| Done when | DoD per sub-commit; a sub-step with no measured gain is `awaiting-verdict`. |

#### U-04 · G3 memory hints and power preference (E-28a, b)
| Task | Try `MemoryHints::MemoryUsage` and `PowerPreference::LowPower`; keep each only with its measured gain. |
|---|---|
| Requirement | REQ-T1d |
| Evidence | G-11 |
| Expected | V6 §5.5 G3; instrument per V6 B-21 or STOP-11. |
| Depends on | G1 state (P-01) |
| Steps / Tests / Break-it / Real run / Verify | V6 G3 and row E-28. |
| Done when | DoD; below threshold → `awaiting-verdict`. |

#### U-05 · G4 no frames when occluded (E-29)
| Task | 0 frames while the window is behind another app. |
|---|---|
| Requirement | REQ-T2c |
| Evidence | G-11 (0.23 % CPU with a window open) |
| Expected | V6 §5.5 G4. |
| Depends on | C2 state (P-01) |
| Steps / Tests / Break-it / Real run / Verify | V6 G4 and row E-29 (Finder activated by `osascript`, `-NSAppSleepDisabled YES`). |
| Done when | DoD. |

#### U-06 · C5 low QoS (E-30)
| Task | Background threads at utility/background QoS. |
|---|---|
| Requirement | energy only (no REQ gate) |
| Evidence | none new |
| Expected | V6 §5.3 C5. |
| Depends on | C4 state (P-01) |
| Steps / Tests / Break-it / Real run / Verify | V6 C5 and row E-30. |
| Done when | DoD; no power difference → `awaiting-verdict`. |

#### U-07 · Z3 dependency diet (E-31)
| Task | Remove unused features and duplicate versions, one per commit, each with bytes saved. |
|---|---|
| Requirement | REQ-T4a |
| Evidence | G-04 |
| Expected | V6 §5.6 Z3. |
| Depends on | U-01 |
| Steps / Tests / Break-it / Real run / Verify | V6 Z3 and row E-31. |
| Done when | DoD; no saving → `awaiting-verdict`. |

#### U-08 · Z4 assets (E-32)
| Task | Default egui fonts, lazy script fonts, icon sizes; each sized by measurement. |
|---|---|
| Requirement | REQ-T4a |
| Evidence | G-04 |
| Expected | V6 §5.6 Z4. |
| Depends on | U-01 |
| Steps / Tests / Break-it / Real run / Verify | V6 Z4 and row E-32. |
| Done when | DoD; no saving → `awaiting-verdict`. |

#### U-09 · The emoji table (NEW, D13)
| Task | Measure the emoji table's share of the binary, then apply D13. |
|---|---|
| Requirement | REQ-T4a, T4b |
| Evidence | G-04; V6 B-25: `emoji-noto.tsv` 8,994,611 B via `include_str!` at `features/domain/editor/src/emoji.rs:101` |
| Expected | D13. |
| Depends on | U-01; steps 2+ BLOCKED-BY D13 |
| Steps | 0. Build once with the table replaced by an empty string (scratch target, not committed); read `ls -l`, `gzip -9`, `xz -9e` of both binaries and of the `.tsv` alone. 1. Ask D13 with the numbers. 2+. Defined after D13. |
| Tests | after D13 (a): an editor test that every emoji the picker shows today is still found (expected list from the `.tsv`, which is the spec data). |
| Break-it | after D13 (a): drop one entry: the test goes red. |
| Real run | open the editor's emoji picker on the release build (RR-6, then the picker through the e2e build) and check it lists emoji. |
| Verify | `--scenario size`; editor tests; `--visual`. |
| Done when | step 0 numbers saved and D13 applied with DoD. |

#### U-10 · X1 budgets and CI job (E-33)
| Task | One budgets row per §1.2 id; CI enforces the deterministic ones. |
|---|---|
| Requirement | REQ-T4d, REQ-PROC1 |
| Evidence | G-03 (budget row mismatch) |
| Expected | V6 §5.7 X1. |
| Depends on | F-01 |
| Steps / Tests / Break-it / Real run / Verify | V6 X1 and row E-33; the GitHub run is NOT VERIFIED (owner). |
| Done when | DoD. |

#### U-11 · X3-a soak suites (E-34)
| Task | Write the soak tests that can pass before design B. |
|---|---|
| Requirement | REQ-T1c, REQ-T2c |
| Evidence | G-05 |
| Expected | V6 §5.7 X3 (X3-a part). |
| Depends on | U-02, F-03 (or its owner answer) |
| Steps / Tests / Break-it / Real run / Verify | V6 X3 and row E-34. |
| Done when | DoD; `E2E-REPORT.md` updated. |

#### U-12 · B2 ShellCore / ShellUi (E-35)
| Task | Split the shell into a core without egui and a drawing part. |
|---|---|
| Requirement | CC-2 (preparation), REQ-INV2 |
| Evidence | V6 F10 |
| Expected | V6 §5.8 B2; D8 = crate `sx-shell-core`. |
| Depends on | B1, L5 states (P-01) |
| Steps / Tests / Break-it / Real run / Verify | V6 B2 and row E-35. |
| Done when | DoD; `cargo tree -p sx-shell-core \| grep -c egui` → 0. |

**Wave 4 (only if I-02 signs "B passes")** — each card is BLOCKED-BY I-02:

| Card | V6 card · row | Task (one sentence) | Change from V6 because of the evidence |
|---|---|---|---|
| U-13 | B3 · E-39 | AppCore / AppUi, AppCore in `sx-shell-core` (A-1). | none |
| U-14 | B4a · E-40 | Own winit loop, one window, `--host own`. | none |
| U-15 | B4b · E-41 | Several viewports and commands. | none |
| U-16 | B4c · E-42 | IME, drop, accesskit, occlusion. | none |
| U-17 | B4d · E-43 | Platform behaviour; eframe checklist ticked. | none |
| U-18 | B5 · E-44 | Control bridge on the new host. | read `e2e.rs` by symbol (V6 B-28) |
| U-19 | B6 · E-45 | Lifecycle, teardown, pre-warm. | T1a read by D16 |
| U-20 | B7 · E-46 | Window contents per Up. | none |
| U-21 | B8 · E-47 | Toast/dialog not parked; overlay from Down. | T3e gate is 150 ms (F-01); P-05 marks used to choose the ladder rung |
| U-22 | B9 · E-48 | Lifecycle soak, `cycle-50`. | none |
| U-23 | B4e · E-49 | `host-own` becomes the default. | none |
| U-24 | X3-b · E-50 | Toast-gone test; close the five ids. | none |
| U-25 | B10 · E-51 | ADR 0024 and docs. | cite G-17 and the P-06 numbers |
| U-26 | Z5 · E-52 | Remove eframe. | none |
| U-27 | X4-2 · E-53 | Docs upkeep. | include F-02's corrections |

For each of U-13 … U-27 the fields are: **Requirement** as in the V6 card; **Evidence** the V6 card's finding; **Expected** the V6 card's Spec and Accept; **Depends on** I-02 and the previous U card; **Steps / Tests / Break-it / Real run / Verify** the V6 card and its §12.2 row; **Done when** DoD.

**Wave 4′ (only if I-02 signs "B fails")** — each card is BLOCKED-BY I-02:

| Card | V6 card · row | Task | Change from V6 |
|---|---|---|---|
| U-28 | S3 · E-54 | Tray first: no GPU, fonts or window at a `-silent` start. | E-11 shows this is the 130 ms of G-08 and most of G-17's 17 MB; measure both before/after |
| U-29 | C3 · E-55 | Deferred viewports. | none |
| U-30 | G2 · E-56 | Toast/dialog only while shown (design A, trimmed). | none |
| U-31 | X4-2 · E-57 | Docs upkeep. | include F-02's corrections |

Fields as for wave 4.

### 5.5 I · Integration

#### I-01 · Wave-3 gate (E-36)
| Field | Content |
|---|---|
| Task | Measure every gate on the last wave-3 commit and name the owner of each FAIL. |
| Requirement | all NONFUNC REQ |
| Evidence | §4 gap table |
| Expected | V6 §1.2 values; borderline rule. |
| Depends on | P-04, P-06, F-01, U-01 … U-12, K-01 (or its BLOCKED state) |
| Steps | V6 row E-36, plus the P-05 T3e split. |
| Tests | n/a: measurement. |
| Break-it | n/a. |
| Real run | `idle-real` ×3, `idle-matrix`, `idle-first-run` ×3, `start-silent` ×10, `size`, RR-5 ×10, two displays. |
| Verify | `cargo xtask resource --check` (exit code and the named rows). |
| Done when | table with PASS/FAIL and the owning card per row. A FAIL does not stop the script (V6 §7.1). |

#### I-02 · G0 decision (E-37) — STOP-6
| Field | Content |
|---|---|
| Task | Put the B0 table, I-01's table and G-17 to the owner and get "B passes / device kept / B fails (+ D7)". |
| Requirement | CC-2 |
| Evidence | `handoffs/B0.md` (E-06), I-01, G-17 |
| Expected | V6 B0 gate lines and decision rules. |
| Depends on | I-01; E-06 state (P-01) |
| Steps | V6 row E-37 (1)–(3); add G-17 and the 130 ms of E-11 as input. |
| Tests | n/a. |
| Break-it | n/a. |
| Real run | n/a (the numbers come from E-06 and I-01). |
| Verify | the owner's signed answer quoted in `handoffs/B0.md`. |
| Done when | answer quoted; the U-13 … U-31 rows set to NOT STARTED or BLOCKED by it. |

#### I-03 · Apply the verdicts (E-38)
| Field | Content |
|---|---|
| Task | Carry out each `awaiting-verdict` answer as its own commit. |
| Requirement | as the item |
| Evidence | V6 §12.4 list |
| Expected | the owner's answers. |
| Depends on | I-02 |
| Steps / Tests / Break-it / Real run / Verify | V6 row E-38. |
| Done when | each answer applied with its own evidence. |

#### I-04 · STEP 2 re-run after each group (I-04a after P/F/K, I-04b after U-01 … U-12, I-04c after wave 4 or 4′)
| Field | Content |
|---|---|
| Task | Re-run the §4 gap table on HEAD and record previous → new verdict per id. |
| Requirement | all |
| Evidence | §4 |
| Expected | V6 §1.2 |
| Depends on | the group it closes |
| Steps | the scenarios of P-06 step 2 on HEAD; update §4 with a dated column. |
| Tests | n/a. |
| Break-it | n/a. |
| Real run | as P-06 step 2. |
| Verify | the dated column in §4. |
| Done when | every G-id has a new verdict. |

### 5.6 C · Close-out

| Card | Task | Requirement | Depends on | Expected / Steps / Verify | Done when |
|---|---|---|---|---|---|
| C-01 | P6 final measurement (E-58) | all NONFUNC | I-04c | V6 P6 and row E-58 (two displays, D16, borderline rule) | DoD; a hard-gate FAIL → STOP-9 |
| C-02 | G5 Windows command pack (E-59) | REQ-T1a/T1d on Windows | none | V6 G5 commands into `handoffs/G5.md` | pack written; state NOT VERIFIED (owner) |
| C-03 | Z6 `.app` command pack (E-60) | REQ-T4c | none | V6 Z6 commands into `handoffs/Z6.md` | pack written; NOT VERIFIED (owner) until R9-11 |
| C-04 | C6 closed (E-61) | — | none | owner D5 = no (2026-12-15) quoted on the board | board row says so |
| C-05 | Owner sign-offs OS-1 … OS-4 | REQ-INV2 | their cards | V6 §12.4: files prepared per sign-off | each signed or listed open in REPORT |
| C-06 | Final report (E-62) | all | C-01 … C-05 | V6 §11.2 + this file's §10 | every ledger row has a final state; nothing called "complete" while a row is not DONE |

For C-01 … C-06, Tests / Break-it are n/a (measurement and documents); Real run is C-01's scenarios.

---

## 6. Order, size, dependencies, risks, NOT VERIFIED, open decisions

### 6.1 Order and size

| # | Card | Size | May start when |
|---|---|---|---|
| 1 | P-03 (send) | S | at once |
| 2 | P-01 | S | at once |
| 3 | P-02 | S | P-01 (D24, D25 for the display/Keychain lines) |
| 4 | F-02 | S | P-01 |
| 5 | F-01 | S | D15 |
| 6 | P-04 | S | P-01 (+ D16) |
| 7 | P-05 | S | D20, P-02 |
| 8 | P-06 | M | P-02, P-04, D23, D24 |
| 9 | P-07 | S | P-02 |
| 10 | P-08 | S | P-02, D22 |
| 11 | P-09 | S | D21 = (b), P-02 |
| 12 | I-04a | S | P and F cards above |
| 13 | K-01 | M | D18, P-02, P-05 |
| 14 | F-03 | M | P-07, D26 |
| 15 | F-04 | S | D27 |
| 16 | U-01 | M | P-01, P-02 |
| 17 | U-02 | M | P-07 |
| 18 | U-03 | M | P-02, P-09 |
| 19 | U-04 | S | P-01 |
| 20 | U-05 | S | P-01 |
| 21 | U-06 | S | P-01 |
| 22 | U-07 | M | U-01 |
| 23 | U-08 | S | U-01 |
| 24 | U-09 | S–M | U-01, D13 |
| 25 | U-10 | S | F-01 |
| 26 | U-11 | M | U-02, F-03 |
| 27 | U-12 | L | P-01 |
| 28 | I-04b | S | U-01 … U-12 |
| 29 | I-01 | S | I-04b |
| 30 | I-02 | — | I-01 (STOP-6) |
| 31 | I-03 | S–M | I-02 |
| 32–46 | U-13 … U-27 | see V6 sizes | I-02 = B passes |
| 32′–35′ | U-28 … U-31 | see V6 sizes | I-02 = B fails |
| 47 | I-04c | S | wave 4 or 4′ |
| 48 | C-01 | S | I-04c |
| 49 | C-02, C-03, C-04 | S | any time (no dependency) |
| 50 | C-05 | — | their cards |
| 51 | C-06 | S | C-01 … C-05 |

Hot files (one card at a time, V6 §7.2): `crates/platform/src/native/macos/capture.rs` (K-01, U-02 readers), `apps/desktop/src/lib.rs` (P-05, U-03, U-13, U-14), `xtask/budgets/resource.toml` (F-01, U-10), `xtask/src/resource/*` (P-04, U-10).

### 6.2 Dependency graph

```
P-03 ─────────────► answers D12..D27 ──► unblock F-01, P-04(2), P-05, P-06, P-08, P-09, K-01, F-03, F-04, U-03(f), U-09
P-01 ─► P-02 ─┬─► P-04 ─► P-06 ─┐
              ├─► P-05 ─► K-01  │
              ├─► P-07 ─► F-03 ─┼─► U-02 ─► U-11
              ├─► P-08          │
              └─► P-09 ─► U-03  │
P-01 ─► F-02                    │
D15 ─► F-01 ─► U-10             │
P-01 ─► U-01 ─► U-07, U-08, U-09│
P-01 ─► U-04, U-05, U-06, U-12  │
all above ─► I-04b ─► I-01 ─► I-02 (STOP-6) ─┬─► U-13 … U-27 (B passes)
                                             └─► U-28 … U-31 (B fails)
                       ─► I-03 ─► I-04c ─► C-01 ─► C-06
C-02, C-03, C-04: independent
```

Independent of each other once P-01/P-02 are done: P-07, P-08, U-01, U-04, U-05, U-06, U-12, F-02.

### 6.3 Risks

| # | Risk | Detected by | Answer |
|---|---|---|---|
| RK-1 | The ledger states of E-00 … E-23 are weaker than "done" (missing RP lines). | P-01 | rows become PARTIAL; their missing RP lines become NEW rows before I-01 |
| RK-2 | Numbers move with displays, Keychain and background load. | P-02, P-06 | fixed conditions; quiet check before each session; borderline rule |
| RK-3 | K-01 changes pixels. | `a_grab_has_the_same_pixels_as_before`, `--visual` | revert; ask |
| RK-4 | T3e cannot reach 150 ms without design B or K-01. | P-05 split, I-01 | report the split; the owner decides at I-02 |
| RK-5 | T4a cannot reach 38 MB while the emoji table is in the binary. | U-09 step 0 | D13 |
| RK-6 | The soak growth owner is outside any card. | P-07 | F-03 scope by D26 |
| RK-7 | Many decisions stay open and block most cards. | P-03 | run the independent cards of §6.2; STOP when none is left (§8.2) |
| RK-8 | V6 design-B risks R1–R4 still hold. | V6 §8 | unchanged |

### 6.4 NOT VERIFIED (with commands)

| Item | Command | Why not here |
|---|---|---|
| HEAD values of every gate | P-06 step 2 | not in the four reports |
| Spawn → `tray_ready` on HEAD | `cargo xtask resource --scenario start-silent --runs 10 --bin $BIN` | E-11 measured from `main_entered` |
| C1's gain after E-08 | `idle-real` on HEAD (P-06) | quoted from E-08.md, not re-run here |
| What the main thread sleeps on at start | `xcrun xctrace record --template 'System Trace' --launch -- $BIN -silent` | E-11 used Time Profiler only |
| Windows, Retina, MDM, `.app`, hosted CI | V6 §13.3 | owner-run list |
| Real-`HOME` start time (Keychain) | `cargo xtask resource --scenario start-silent --bin <approved build>` with the real `HOME` | D25 |

### 6.5 Open decisions

D12, D13, D15, D16, D17, D18, D19, D20, D21, D22, D23, D24, D25, D26, D27 (§3.2); D7 at I-02 if B fails. D10/D11 confirm only.

---

## 7. TASKS.md · the ledger (initial state, 2026-12-19)

Columns: id | title | req | depends on | state | attempts n/max | last failure signature | reason | evidence | next.

### 7.1 Part A · the original rows (never deleted; each points to the card that closes it)

| id | title | state | reason | evidence | closed by |
|---|---|---|---|---|---|
| E-00 … E-04 | pre-flight, P0, P1, P2, P2b | BLOCKED-BY P-01 | claimed done; RP lines not re-read in this plan | handoffs E-00 … E-04 | P-01 |
| E-05 | P3 allocation tracer | DONE | both Accept lines ticked with traces | `alloc-trace-start-up.md` "Accept lines of the card" | — |
| E-06, E-07, E-08 | B0 spike, B1, C1 | BLOCKED-BY P-01 | claimed done; RP lines not re-read | handoffs | P-01 |
| E-09 | P4 baseline | PARTIAL | ±10 % missed on T2b, T3c; T3e judged against 250 ms; one display | E-09 §1, §2 | P-06, F-01 |
| E-10 | X4-1 | BLOCKED-BY P-01 | not re-read | — | P-01 |
| E-11 | P5 profile | BLOCKED-BY D21 | Accept met (within 2 ms plain), but run out of order | E-11 §1 | P-09 / owner |
| E-12 … E-21 | L7, L6, L4, X2, Z1, L1, L2, C2, L5, C4 | BLOCKED-BY P-01 | claimed done ("every row up to E-23") | E-25 header | P-01; L7 also checked against G-02 |
| E-22 | S1 | BLOCKED-BY P-01 | claimed done ("none before `tray_ready`") | E-11 §4 | P-01 |
| E-23 | G1 a–c | BLOCKED-BY P-01 | claimed done (commit `052141c4`) | E-25 header | P-01 |
| E-24 | Z2 | NOT STARTED | no evidence seen | — | U-01 |
| E-25 | L8 step 1 | PARTIAL | owners only for blocks < 1 KiB; tool swapped (D22) | E-25 §1, §2 | P-08 |
| E-26 … E-35 | L3, S2, G3, G4, C5, Z3, Z4, X1, X3-a, B2 | NOT STARTED | — | — | U-02 … U-12 |
| E-36 | Wave-3 gate | NOT STARTED | — | — | I-01 |
| E-37, E-38 | G0 decision, verdicts | NOT STARTED | — | — | I-02, I-03 |
| E-39 … E-53 | wave 4 | BLOCKED-BY I-02 | — | — | U-13 … U-27 |
| E-54 … E-57 | wave 4′ | BLOCKED-BY I-02 | — | — | U-28 … U-31 |
| E-58 | P6 | NOT STARTED | — | — | C-01 |
| E-59, E-60 | G5, Z6 packs | NOT STARTED | — | — | C-02, C-03 |
| E-61 | C6 | DONE | owner D5 = no (2026-12-15) | V6 §0.5 | C-04 |
| E-62 | final report | NOT STARTED | — | — | C-06 |

(The grouped lines above are one row per id in `TASKS.md`; P-01 writes them out one per line.)

### 7.2 Part B · the cards of this plan

| id | title | req | depends on | state | attempts | last failure | reason | evidence | next |
|---|---|---|---|---|---|---|---|---|---|
| P-01 | ledger reconciliation | SP-1 | — | NOT STARTED | 0/2 | — | — | — | run first |
| P-02 | measuring environment | SP-2..4 | P-01, D24, D25 | NOT STARTED | 0/2 | — | — | — | after P-01 |
| P-03 | decision batch | R3 | — | NOT STARTED | 0/2 | — | — | — | send first |
| P-04 | harness fixes | SP-5 | P-01, D16 | NOT STARTED | 0/2 | — | — | — | |
| P-05 | T3e split marks | T3e | D20, P-02 | BLOCKED-BY D20 | 0/2 | — | new marks need approval | — | |
| P-06 | re-baseline + HEAD snapshot | PROC2 | P-02, P-04, D23, D24 | BLOCKED-BY D23, D24 | 0/2 | — | — | — | |
| P-07 | soak growth attribution | T1c | P-02 | NOT STARTED | 0/2 | — | — | — | |
| P-08 | L8 step 1 finish | T1a | P-02, D22 | BLOCKED-BY D22 | 0/2 | — | — | — | |
| P-09 | `$BASE` profile | T3a | D21, P-02 | BLOCKED-BY D21 | 0/2 | — | — | — | |
| F-01 | budgets = spec (T3e) | PROC1 | D15 | BLOCKED-BY D15 | 0/2 | — | — | — | |
| F-02 | V6 corrections appendix | CC-4 | P-01 | NOT STARTED | 0/2 | — | — | — | |
| F-03 | soak growth fix | T1c | P-07, D26 | BLOCKED-BY P-07, D26 | 0/2 | — | — | — | |
| F-04 | icon buffers | — | D27 | BLOCKED-BY D27 | 0/2 | — | — | — | |
| K-01 | one RGBA buffer per grab | T1b, T3e | D18, P-02, P-05 | BLOCKED-BY D18 | 0/2 | — | — | — | |
| U-01 | Z2 | T4a | P-01, P-02 | NOT STARTED | 0/2 | — | — | — | |
| U-02 | L3 | T1c, INV1 | P-07 | NOT STARTED | 0/2 | — | — | — | |
| U-03 | S2 a–f | T3a | P-02, P-09, D19 | NOT STARTED ((f) BLOCKED-BY D19) | 0/2 | — | — | — | |
| U-04 | G3 | T1d | P-01 | NOT STARTED | 0/2 | — | — | — | |
| U-05 | G4 | T2c | P-01 | NOT STARTED | 0/2 | — | — | — | |
| U-06 | C5 | — | P-01 | NOT STARTED | 0/2 | — | — | — | |
| U-07 | Z3 | T4a | U-01 | NOT STARTED | 0/2 | — | — | — | |
| U-08 | Z4 | T4a | U-01 | NOT STARTED | 0/2 | — | — | — | |
| U-09 | emoji table | T4a | U-01, D13 | NEW | 0/2 | — | from V6 B-25 / D13 | — | |
| U-10 | X1 | T4d | F-01 | NOT STARTED | 0/2 | — | — | — | |
| U-11 | X3-a | T1c | U-02, F-03 | NOT STARTED | 0/2 | — | — | — | |
| U-12 | B2 | INV2 | P-01 | NOT STARTED | 0/2 | — | — | — | |
| U-13 … U-27 | wave 4 (15 rows) | per V6 | I-02 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| U-28 … U-31 | wave 4′ (4 rows) | per V6 | I-02 | BLOCKED-BY I-02 | 0/2 | — | — | — | |
| I-01 | wave-3 gate | all | I-04b | NOT STARTED | 0/2 | — | — | — | |
| I-02 | G0 decision | CC-2 | I-01 | NOT STARTED | — | — | owner STOP-6 | — | |
| I-03 | apply verdicts | — | I-02 | NOT STARTED | 0/2 | — | — | — | |
| I-04a/b/c | STEP 2 re-runs (3 rows) | all | groups | NOT STARTED | 0/2 | — | — | — | |
| C-01 | final measurement | all | I-04c | NOT STARTED | 0/2 | — | — | — | |
| C-02 | G5 pack | — | — | NOT STARTED | 0/2 | — | — | — | |
| C-03 | Z6 pack | — | — | NOT STARTED | 0/2 | — | — | — | |
| C-04 | C6 closed | — | — | NOT STARTED | 0/2 | — | — | — | |
| C-05 | sign-offs | INV2 | cards | NOT STARTED | — | — | owner | — | |
| C-06 | final report | all | C-01..C-05 | NOT STARTED | 0/2 | — | — | — | |

**Count check:** cards in §5 = 9 P + 4 F + 1 K + 31 U + 6 I (I-01, I-02, I-03, I-04a, I-04b, I-04c) + 6 C = **57**. Rows in part B, with the grouped lines written one per id = 9 + 4 + 1 + 12 + 15 + 4 + 6 + 6 = **57**. They must stay equal; P-01 checks it.

---

## 8. STEP 4 · Workflow, loop guard, checkpoint

### 8.1 Per card
1. **PICK** the first NOT STARTED card in §6.1 whose dependencies are all DONE → IN PROGRESS (one at a time).
2. **CHECK** re-read the spec (the V6 card and §3.1) and confirm the gap still exists on the real app. Gone already → DONE "no change", with the evidence.
3. **DIAGNOSE** per difference: spec value (source) | current value | smallest change | file | shared or local.
4. **TEST RED** write the tests from the spec, run them, save `logs/<card>-red.txt`.
5. **ATTEMPT** write the hypothesis in `logs/<card>-attempts.md` first, then the smallest change, then the gates.
6. **VERIFY** in this order, each output saved: unit → integration → REAL APP RUN (drive it, save the evidence, scan the app log; write "none" if clean) → e2e → edge cases (empty / invalid / boundary / failure) → BREAK-IT. All PASS → 7. Else → LOOP GUARD.
7. **REGRESSION** if shared code, config, schema or harness changed: re-run every user of it and diff the verdicts against the last run. Any ok → not ok is its own attempt and commit.
8. **RECORD** a `REPORT.md` section; the ledger row with its evidence; one commit; worktree clean.
9. **FEEDBACK** new gaps → NEW rows; mark changed assumptions (never delete). Re-order only if a dependency changed, and say why.
10. **CHECKPOINT** (§8.3), then back to 1. After each group, run the matching I-04 card.

### 8.2 LOOP GUARD
Attempt log `logs/<card>-attempts.md`: `# | hypothesis | change | expected | actual (quoted) | failure signature` (failure signature = failing test ids + first error line + the value that is off).

The card is **STUCK** when any of these holds: (a) the attempt budget (2) is spent; (b) the same failure signature twice in a row; (c) the number of failing checks did not go down; (d) the attempt undoes or contradicts an earlier one; (e) passing needs a forbidden move (R7, R2, R13); (f) the cause is outside the card.

When STUCK: leave the code safe (commit the green part as PARTIAL, or save the change as a patch and restore); write in `QUESTIONS.md`: card | still failing (quoted) | attempts (link) | causes ruled out | best hypothesis | ONE precise question | options and consequences | what is needed to resume; mark the dependent cards BLOCKED-BY <card>; continue with the next independent card (free dependency chain, no shared files).

**Stop the session and ask (all questions at once, numbered)** when: no independent card is left; the setup or measuring chain is broken; a spec contradiction hits several cards; an unsafe or irreversible action would be needed; or one of the V6 STOPs applies (STOP-0 machine state, STOP-6 G0, STOP-7 eframe difference, STOP-8 T3e after rung 2, STOP-9 final hard-gate FAIL, STOP-10 different approach, STOP-11 no instrument). Out of context or time → write `HANDOFF.md` (checkpoint, current card and attempt, last command and output, exact next step).

### 8.3 CHECKPOINT (end of every card, every step, every answer)
- counts per state; total = previous total + NEW rows (report any mismatch first)
- rows changed since the last checkpoint, with their evidence
- STUCK / BLOCKED questions
- next card to run

---

## 9. QUESTIONS.md · the first batch (send with P-03)

1. **D12** Confirm the Revision 4 rules (EC11 regression sweep, EC12, flakes, resume, borderline, ±1 MB)?
2. **D13** The emoji table: shrink it (U-09) or accept a larger binary? (U-09 step 0 gives the size first.)
3. **D15** T3e was judged against 250 ms; V6 says 150 ms. Was 250 approved? If not, F-01 restores 150 and E-09's T3e becomes FAIL (246.7 ms).
4. **D16** How is T1a's window reduced: highest sample, +5 min sample, or median? (Base: 74 MB highest, 49 MB at +5 min.)
5. **D17** Attempt budget 2 or 3?
6. **D18** The capture makes three full copies per display on every grab. New card K-01 to make one?
7. **D19** Add S2 item (f): list the displays only when a saved window position needs it (≈ 19 ms)?
8. **D20** Add four perf marks to split hotkey → overlay?
9. **D21** Accept E-11 as run (after E-22/E-23), and also record the plain profile on `$BASE`?
10. **D22** Accept `malloc_history` instead of the 64 KiB tracer for L8 step 1?
11. **D23** Re-run T2b and T3c with 10 runs each and judge reproduction on that?
12. **D24** Gate numbers on two displays (the V6 machine)?
13. **D25** Empty `HOME` (no Keychain) for every timed gate, with one real-`HOME` run as NOT VERIFIED?
14. **D27** Icon buffers at start: record only, or a fix card?
15. **D10 / D11** Confirm the answers used in P0 (read from `handoffs/E-01.md`).

(D26 is asked after P-07 with its numbers.)

---

## 10. REPORT.md and evidence layout

- `REPORT.md`, one section per card: criteria · method · command · verbatim output (or the file link) · PASS / FAIL / NOT VERIFIED / BLOCKED · why the output supports the verdict · what was assumed · what is left open.
- At the end (C-06): full-suite counts (`cargo xtask ci`, `cargo xtask e2e`), the §1.2 before → after table (Base, HEAD after each I-04, final), the NOT VERIFIED list with commands, open sign-offs, open decisions, and the final state of every ledger row.
- `logs/<card>-red.txt`, `logs/<card>-attempts.md`, `logs/<card>-breakit.txt`, `logs/flakes.md`; `evidence/<card>-*.txt|json|png`.
