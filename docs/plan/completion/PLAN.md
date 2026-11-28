# ShareX Rust · Completion plan (final)

The one work plan for everything still missing in the Rust migration: cards, screens, components and layout, unit
tests, integration tests, E2E and visual tests, benchmarks, fuzzing and performance. An AI agent can take a lane and
work it to the end **without asking**, except where §7 or §10 says MUST ASK.

- Snapshot: branch `rust_migrate` @ `1443fd06` (clean tree), **verified 2026-11-28** on macOS arm64 (commands and
  outputs in §3.2). `$TS` = `main` @ `6f1119d1`.
- **Read first:** §0 (the autonomous run contract: how to work without asking), §3.2 (status), §3.2.1 (why the app
  could not start; resolved) and §3.2.2 (the walking-skeleton steps, done, and what follows). The first goal, a
  **running app verified by E2E** (lane B phase 1, B-1..B-7), was reached on 2026-11-27; the app is now widened
  screen by screen.
- **Mandate (owner, 2026-11-27):** implement everything this plan lists, end to end and without asking what to do
  next: all core functionality, every missing screen with its layout and components, and for each of them the unit,
  integration, E2E, visual, benchmark and long-running (soak) tests. Work continuously from one step to the next
  (§0.2). The only allowed stops are in §0.5.
- Card definitions stay in [`../migrations_rust/`](../migrations_rust/README.md) (phase files, `STATUS.md`, handoffs,
  `AGENT_PROTOCOL.md`, `IMPLEMENTATION_GUIDE.md`). This file says **what is left, in what order, and how to prove each
  item done**.
- Layout: §AI INSTRUCTIONS to §PROGRESS is the run sheet (read it fully). Appendices A–E are the reference that steps
  point to (`App. B §5` = Appendix B, section §5); read the part a step names.

| Part | What it gives you |
|---|---|
| §0 | **autonomous run contract**: definition of done (L1–L12), the run loop, next-step selection, allowed stops, hand-over, commands |
| §1–§8 | outcome, scope, context and current status, spec, examples, edge cases, decisions, rules |
| §9 | the steps of the four lanes: **A** plan fixes (10), **B** UI path (53), **C** headless (32), **D** OS runs (15) |
| §10–§11, PROGRESS | owner questions, done criteria and milestones, one progress block per lane |
| [App. A](#appendix-a--every-unfinished-card) | all 103 unfinished cards: state, READY/BLOCKED, ports, trace gaps, acceptance, next action |
| [App. B](#appendix-b--screens-components-and-layout) | screen recipe, widget backlog, 69 window kinds, 72 `$TS` component-test files, all 115 screens |
| [App. C](#appendix-c--integration-tests) | composition crate, flows, restart round trips, `$TS` desktop tests, HTTP replay, process streaming, oracle corpora, native runs |
| [App. D](#appendix-d--e2e-and-visual-tests) | control channel, e2e-client, `xtask e2e`, E2E-REPORT, first slice, port map of 182 files / 1,019 cases |
| [App. E](#appendix-e--unit-tests-benchmarks-fuzzing-performance) | unit gaps per card, F-DST owners, test-porting recipe, benches and budgets, fuzz targets, perf and soak |

## AI INSTRUCTIONS (do not edit)
- Read this whole file. Resume from PROGRESS → "Next action". Never restart finished steps. Work by §0.
- Run continuously. Do NOT stop after a step to report or ask "continue?".
- After each step: run its Check → update PROGRESS → start the next step.
- Small choices: decide yourself, log them in PROGRESS.
- NEVER invent facts, files, APIs, names, or requirements. If missing, see STOP.
- STOP ONLY IF: all steps DONE / a "MUST ASK" decision or Open Issue blocks you / a check fails 3 times.
  On stop: write reason + exact next action in PROGRESS; give 2 options + a recommendation.
- Be brief: no explanations between steps; full report only at the end.

**Lanes** (how the instructions above apply to this file):

1. Each agent works **one lane** (A, B, C or D) and updates **only that lane's block** in PROGRESS. "Read this whole
   file" means §AI INSTRUCTIONS to §PROGRESS; read an appendix part when a step's "Read first" names it.
2. Run **lane A first**: it fixes `xtask` after the plan-folder move, and every other lane needs `cargo xtask`.
3. Then lanes B (one agent, macOS), C (one or more agents, any machine) and D (owner machines) run at the same time.
   Two agents in lane C split it by step and write their name in the Notes cell before starting.
4. Step ids are `<lane>-<n>` (`C-20` = lane C, step 20). A step that needs another lane says `waits for C-20`; while
   that step is not DONE, mark yours BLOCKED, take the next step of your lane, and come back later.
5. Open issues have ids `OI-<lane><n>` (§10). The owner answers in the table; agents read the answer and continue.
6. Before editing PROGRESS: `git pull`/`git status`; edit only your lane's rows; commit with the step. If another
   agent's edit to this file is uncommitted, do not overwrite it.

## 0. AUTONOMOUS RUN CONTRACT (read at the start of every session)

This section turns the instructions above into a procedure. Follow it literally. It exists so that any agent, with no
earlier context, can open this file and keep working until the plan is finished, **without asking the owner what to
do next**. Asking "what should I do next?", "shall I continue?" or "do you want me to implement X?" is a defect: the
answer is always "the next step in §0.3, now".

### 0.1 What "fully implemented" means

A step or card is DONE only when **every row below that applies to it** is green. "Logic done, UI later" or "UI done,
tests later" is not DONE, unless the plan itself splits the card (R5-06a/b, R5-08a/b, R5-16a/b).

| # | Level | What must exist | Where it lives | Proof (command → expected) |
|---|---|---|---|---|
| L1 | Core functionality | the feature's commands, state, events, persistence and errors, ported from `$TS` (and `$ORIG` where the card says) | `features/<core\|domain>/<name>/`, `libs/*`, `crates/platform` | `cargo test -p <crate>` → 0 failed; every `$TS` case of the card ported with the same name and `/// Covers:` |
| L2 | Robustness | junk params on every command, no panic, typed errors | the feature's `tests/` | `sx_kernel::testing::robustness::run` → `violations` empty |
| L3 | Integration | the feature composed with the real others: catalog build, cross-feature flows, restart round trips, HTTP replay, process streaming | `features/catalog/tests/`, `fixtures/http/` | App. C test for the card → green |
| L4 | Screen layout | the window kind, regions, order, control types, default/min size and shortcuts of the spec in App. B §5 | `crates/shell`, the screen-owning feature `ui` module | kittest per state in the spec's States list; a11y root id = lowercase S-id |
| L5 | Components | every widget the screen uses, from `crates/ui-kit` (never a one-off widget inside a screen) | `crates/ui-kit/src/widgets/` | widget kittests + the `$TS` `packages/ui-dom/test` cases (App. B §4) |
| L6 | UI rules | no decisions in drawing code; Fluent keys only; step comments | all UI crates | `cargo xtask ui-rule`, `cargo xtask i18n`, `cargo xtask comments` → exit 0 |
| L7 | E2E | the `$TS` E2E files mapped to the card (App. D §7), driving the real binary over the control channel | `apps/desktop/tests/e2e/` | `cargo xtask e2e --suite <name>` → exit 0; the E2E-REPORT row updated (pass/fail, OS, date) |
| L8 | Visual | baselines for every screen state the `$TS` visual suite covers | `apps/desktop/tests/e2e/visual/macos/` | ≤ 0.2 % different pixels at channel threshold 8 |
| L9 | Benchmarks | criterion bench for every App. E §B row the card owns | `<crate>/benches/`, `xtask/budgets/*.toml` | `cargo xtask budget` → exit 0 (within 2× `$TS`) |
| L10 | Long-running | soak, long-idle and repeated E2E runs (flake check); fuzz runs for parsers | `apps/desktop/bench/`, `fuzz/` | E2E suite 20/20 green; soak: no least-squares growth in memory, threads, open files (App. E §P); idle CPU ≈ 0 %; fuzz 10 min per target, 0 crashes |
| L11 | Trace | every id of the card covered | — | `cargo xtask trace --card <id> [--side e2e] --verbose` → 0 gaps for the card |
| L12 | Gate | everything above, together | — | `cargo xtask ci` → exit 0 |

Which rows apply: lane C cards L1–L3, L9–L12 (no window); lane B cards all rows; lane D cards L1 (native backend), L3,
L7 and L12 on the target OS. When a row cannot run on this machine (another OS, no display, no Node), it is
**NOT VERIFIED** with the exact command in the handoff; it does not block the next step, but the card stays
`partial` until that row is green.

### 0.2 The run loop (repeat until §0.5 says stop)

```
loop:
  1. orient     git status; git log --oneline -5; df -h .  (need ≥ 15 GB free, else §0.7 "clean")
                read §3.2 and your lane's PROGRESS block ("Current step", "Next action", Blockers)
  2. pick       choose the step with §0.3 (deterministic: no question to the owner)
  3. claim      set its PROGRESS row to DOING; for a card also set STATUS owner/state (AGENT_PROTOCOL)
  4. read       the step's "Read first" list; the card in its phase file; its App. A entry;
                the $TS sources: git show 6f1119d1:<path>
  5. test first port the $TS tests of the card (same names, /// Covers:), run them, SHOW THEM FAIL
  6. build      implement the step's "Do" list, top to bottom, commenting every step (convention §7.1)
  7. prove      run every §0.1 row that applies; then the step's "Check"; edge cases + one mutation check
  8. on fail    apply the step's "On fail" list; max 3 attempts per failure; then mark the step BLOCKED
                (first error line in Blockers) and go to 2 — a blocked step never ends the session
  9. record     handoff (AGENT_PROTOCOL §5 + §17.2 table + NOT VERIFIED list), STATUS row, migrations_rust/PROGRESS.md,
                this file's PROGRESS row (Status, Check result with real counts, Notes), "Last completed",
                "Next action", E2E-REPORT rows if E2E changed
 10. commit     one Conventional Commit per step: `<type>(<scope>): <summary>` + blank line + `Refs: <card>`;
                no Co-Authored-By or AI trailer (CLAUDE.md rule 8)
 11. continue   go to 1 immediately. Do not summarise, do not ask, do not wait for a reply.
```

Rules inside the loop:

- **Small decisions** (names, module layout, private helpers, test-data shapes, which of two equivalent crates already in
  `[workspace.dependencies]` to use): decide, then write one line under "Decisions made" in your lane's block.
- **Missing fact** (a `$TS` behaviour you cannot find, an API that does not exist): search first
  (`git grep <name> 6f1119d1 -- apps packages docs`, `$ORIG` per CLAUDE.md Traps). If it is still missing, write it as
  an Open Issue row (§10, `OI-<lane><n>`), mark only the affected sub-item BLOCKED, and continue with the rest.
- **Uncommitted work in the tree** at session start belongs to the step marked DOING: read `git diff` and continue it;
  never `git checkout --`/`git clean` it away.
- **A step that is too big for one session:** split it into sub-commits that each keep `cargo xtask ci` green (for
  example one widget, one screen, one destination per commit) and keep the step DOING until its Check passes.
- **Never weaken a check** to move on: no edited expected values, no `#[ignore]` without a reason and command, no
  skipped `$TS` case without an E2E-REPORT/handoff line (§8 MUST NOT).

### 0.3 Choosing the next step (deterministic)

Take the **first** rule that yields a step:

1. Your lane's "Current step" is DOING → resume it (start from "Next action").
2. Your lane has a TODO step whose "waits for" steps are all DONE and whose Open Issue (if any) is answered →
   take the **lowest-numbered** one. Phase gate: in lane B no step after B-7 starts before B-7 is DONE.
3. Every remaining step of your lane is BLOCKED → switch lane: on macOS take lane B phase 1 if it is not DONE,
   otherwise lane C; on Windows/Linux take lane D. Write "switched from lane X: all steps blocked" in both lanes'
   Notes and follow that lane's PROGRESS from here on.
4. Nothing READY in any lane you can run on this machine → §0.5 stop.

No lane assigned to you? On macOS start with lane B (critical path); on another OS start with lane D; with no
display, lane C.

Priority across lanes when one agent does everything: **B phase 1 (B-1..B-7)** → C-1..C-4 → the B step that unblocks
the most others (§3.4) → the C step a waiting B step needs (`waits for C-n`) → the rest in number order.

### 0.4 Order of work inside a step (layout, components, tests)

For every screen step in lane B use this order, so the layout and components are never "missing":

1. **Spec:** open the screen's App. B §5 row and its spec file (`docs/design/screens/<nn>-*.md`, named in the
   step's "Read first"): regions, controls, States list, sizes, shortcuts, strings.
2. **Components first:** list every control the screen uses; any widget not in `crates/ui-kit` is added there first
   with its kittests (App. B §2), never drawn ad hoc inside the screen.
3. **View model:** a pure `*View` struct built from feature state (no egui), unit-tested per state.
4. **Layout:** `render_*` functions, one per region, no `if`/`match` decisions inside (convention §8).
5. **Wiring:** commands/intents to the feature; the viewport id equals the `$TS` window kind (App. B §3).
6. **In-process tests:** one kittest per state; the mapped `$TS` `packages/ui-dom/test` cases (App. B §4).
7. **E2E + visual:** the step's paired E2E card ports its `$TS` files (App. D §7) and baselines.
8. **Run the app** (`cargo run -p sharex-desktop`), open the screen, `screencapture -x target/run/<s-id>.png`, and
   compare with the `$TS` screenshot/baseline; record the result in the handoff.

For every feature step in lane C: `$TS` tests → feature crate (L1) → robustness (L2) → catalog entry + composition test
(L3) → bench if App. E §B lists one (L9) → fuzz target if App. E §F lists one (L10).

### 0.5 The only reasons to stop

| Stop when | Before stopping write |
|---|---|
| every step of every lane you can run is DONE | the §11 final report |
| every remaining step is BLOCKED (waits, Open Issue, MUST ASK, 3 failed attempts) and no other lane has a READY step on this machine | the blocker list; for each, 2 options + a recommendation |
| a MUST ASK decision (§7) is the only way forward | the question as an Open Issue row |

**Never stop for:** a finished step; a long build; a large or tedious step (split it, §0.2); "the context is getting
long" (do §0.6 and keep going); wanting confirmation of a choice the plan already marks AI MAY DECIDE or FIXED.

### 0.6 Hand-over (context limit, crash, end of session)

Keep the repository resumable at every moment, so the next agent (or you after a context reset) continues without
asking:

- commit every green sub-step; never leave more than one step's work uncommitted;
- keep "Next action" in your lane's block precise enough to execute blind, in the form
  `<step> · <file or command> · <the exact next edit or command> · <the check that proves it>`, for example
  `B-1 · features/catalog/src/lib.rs:38 · import HotkeyPlatform from its public path · cargo build -p sx-catalog`;
- record failing commands with their first error line in Blockers, not in chat.

### 0.7 Command sheet

| Purpose | Command |
|---|---|
| Environment (every shell) | `export PATH="$HOME/.cargo/bin:$PATH" CARGO_INCREMENTAL=0` |
| Free disk (K7) | `df -h .`; `scripts/clean.sh --dry-run`, then `scripts/clean.sh --keep-assets --yes` (deletes only git-ignored paths; keeps `target/ts-oracle`, `target/fake-ffmpeg`, spike assets) |
| One crate | `cargo test -p <crate>`; `cargo clippy -p <crate> --all-targets -- -D warnings` |
| Full gate | `cargo xtask ci` (fmt, clippy, layers, boundaries, comments, ui-rule, i18n, all tests) |
| Trace a card | `cargo xtask trace --card <id> --verbose`; E2E side: add `--side e2e` |
| Card table | `cargo xtask status` then `cargo xtask status --check` |
| Single checks | `cargo xtask comments`, `cargo xtask ui-rule`, `cargo xtask i18n`, `cargo xtask layers`, `cargo xtask deny` |
| Benchmarks | `cargo xtask budget` |
| E2E (from B-6) | `cargo xtask e2e --suite <name>`; flake check: run it 20 times |
| Run the app (from B-4) | `cargo run -p sharex-desktop [-- -silent \| -sandbox \| -multi]` |
| `$TS` source | `git show 6f1119d1:<path>`; search `git grep <text> 6f1119d1 -- apps packages docs` |
| `$ORIG` source | `git grep <name> 6f1119d1 -- docs/reseach/shareX_old` |

## 1. OUTCOME
- Result: the Rust `sharex` (egui, pure Rust) does everything the `$TS` Electron app does: every in-scope screen with
  the same structure, every feature and destination, every `$TS` unit, integration, E2E and visual case ported and
  green, benchmarks within budget, on macOS, Windows and Linux.
- Used by: ShareX users after cut-over (R9-18); the owner for the R9-15 visual review and the R9-17 parity audit.
- Success signal: `cargo xtask trace --verbose` shows **0 unit gaps** (today 229) and `cargo xtask trace --side e2e
  --verbose` shows **0 E2E gaps** (today 484); `cargo xtask e2e` and `cargo xtask budget` exit 0; CI, native and E2E
  workflows are green on 3 OSes.

| Lane | Result | Success signal |
|---|---|---|
| **A** · Fix the plan so the tools and the trace tell the truth | `xtask` reads the moved plan folder, every traced id has an owner card, every screen is in a card's Covers line, and the repo housekeeping items K1–K6 are closed. | `cargo xtask status --check` exits 0 **and** `cargo xtask trace --verbose | grep -c '()'` prints `0`. |
| **B** · UI critical path: widgets → shell → E2E harness → every screen and its E2E suite | the `sharex` desktop app (egui, pure Rust) draws all in-scope `$TS` screens with the same structure. Each screen has in-process UI tests, and its `$TS` E2E and visual cases are ported and green on macOS. | `cargo xtask trace --side e2e` reports **0 gaps** for the ids owned by this lane's cards, and `cargo xtask e2e` exits 0 on macOS. |
| **C** · Headless: composition tests, uploads, benchmarks, process streaming, library tails, fuzz, oracle | every unit-side and integration-side gap that needs no window is closed. That covers: features composed and tested together; all 78 destinations; the upload pipeline; process output streaming; benchmarks with budgets; fuzz targets; the remaining oracle corpora; the library tails. | `cargo xtask trace --verbose` shows **0 unit gaps** for the cards in this lane's SCOPE, and `cargo xtask budget` exits 0. |
| **D** · OS: Windows and Linux backends, original-ShareX exports, 3-OS runs | everything that works on macOS also builds, passes its contract suites, and runs its E2E suites on Windows 11 and Linux (X11 and Wayland); the original-ShareX fixtures are exported on Windows. | `.github/workflows/{ci,native,e2e}.yml` are green on `windows-latest`, `macos-14` and `ubuntu-22.04`, with links in the handoffs. |

## 2. SCOPE
- IN (by lane; the order is §9):
  - **Lane A:**
    - `xtask/src/**` path constants;
    - `CLAUDE.md`, `AGENTS.md`;
    - `docs/plan/migrations_rust/{phase-R7-uploaders.md, phase-R9-tools-release.md, phase-R5-*.md, phase-R6-*.md, PROGRESS.md, STATUS.md, handoffs/R3-11.md, handoffs/R3-12.md, IMPLEMENTATION_GUIDE.md}`;
    - `docs/adr/{0010,0015,0017}-*.md` (as Proposed drafts);
    - `.gitignore`;
    - removing `scratch_r316/` and `scratch_v.txt`.
  - **Lane B:**
    cards R5-05, R4-12, R5-06..R5-21, R6-01..R6-07, R7-12..R7-17, R8-03..R8-06 (UI parts), R8-07/R8-08 (windows), R8-09, R8-10, R9-01..R9-07 (windows), R9-10, R9-13, R9-14, R9-16, in the step order below.
  - **Lane C:**
    - R4-13;
    - R2-08 and the R7-02 tail;
    - R7-04..R7-11, R7-03 tail, R7-05 (closes R4-08);
    - R3-18;
    - R1-11 tail;
    - R8-01, R8-07, R8-08 live-progress tails;
    - R8-03 and R5-10 headless parts;
    - R3-16, R3-11, R3-12, R2-16, R2-02..R2-05;
    - R9-08, and the headless parts of R9-09, R9-11, R9-02;
    - the fuzz crate;
    - R0-09 corpora;
    - the R7-01 parts that need no OS-specific machine.
  - **Lane D:**
    - Windows and Linux legs of R0-01, R0-07, R0-10, R0-12..R0-17;
    - Windows and Linux backends of R5-01..R5-04;
    - the R7-01 trust store and proxy;
    - R8-02 device listing and system audio;
    - the R0-08 original exports;
    - the R3-13 `$ORIG` goldens;
    - the R9-11 installers;
    - 3-OS E2E runs of the lane B suites.
- OUT:
  - human-only work: R9-12 signing, R9-15 visual sign-off, R9-17 audit sign-off, R9-18 cut-over, accepting ADRs;
  - live servers with real credentials (NOT VERIFIED until OI-C2 is answered);
  - changing a card's acceptance or scope (lane A edits only Covers and Notes);
  - anything `$TS` does not do (CLAUDE.md rule 4), unless a spec's **Rebuild notes** require it.
- Do not touch:
  - `$TS` (`main`); `docs/reseach/` (misspelled on purpose); expected values ported from `$TS`;
  - another agent's `in-progress` card or another lane's PROGRESS rows;
  - lane C does not edit the UI crates lane B is writing (`crates/shell`, `crates/control`, `crates/e2e-client`,
    `apps/desktop`); lane D does not change macOS backends except to share code through `native/common`;
  - STATUS row cells 1–7 (generated by `cargo xtask status`).
- If goals conflict, prefer: correctness > simplicity > speed > completeness

## 3. CONTEXT (assume AI knows nothing)

### 3.1 Background
- ShareX is being rewritten from TypeScript/Electron (`$TS`, `main` @ `6f1119d1`) to Rust with egui/eframe 0.37
  (ADR 0004), on branch `rust_migrate`. `$ORIG` is original ShareX 21, read from
  `git show 6f1119d1:docs/reseach/shareX_old/<path>`.
- Layers: L0 `crates/contracts` · L1 `crates/platform` + `libs/*` · L2 `crates/kernel` · L3 `features/*` ·
  L4 `crates/ui-kit`, `shell`, `control`, `e2e-client` · L5 `apps/*` (architect A.7–A.10).
- Everything below the UI exists and is green on macOS (2,934 tests at `1443fd06`). The desktop app (`sharex`) and
  `sharex-cli` exist, 17 window kinds draw content, and E2E cases are ported (357 of the 428 test lines are still
  `#[ignore]`d with an owner step). The 78 upload destinations have no code; benchmarks exist for codecs, effects and
  annotations (R3-18) but there are no fuzz targets; Windows and Linux return `Unsupported`.
- The plan lives in `docs/plan/migrations_rust/` (card definitions) and this file (the work queue). Lane A fixed
  `xtask` for the move in `cae9c923`.

**Verdict (2026-11-28): partly migrated, and it runs on macOS.** The headless half (contracts, platform traits with
macOS backends, kernel, 30 libs, 21 features plus the catalog) is substantial and green, and `sharex` starts with a
tray, main window, settings, onboarding and the pipeline dialogs (B-4 manual run, 2026-11-27). What is missing is
breadth: 63 of 80 window kinds draw nothing, no destination exists, 61 jobs have no handler, the region overlay is
blocked on OI-B1, and nothing has run on Windows or Linux.

### 3.2 Current status (verified 2026-11-28 @ `1443fd06`, macOS arm64)

Every number below comes from a command run on this date, except the CI row, which is the recorded result of the last
`cargo xtask ci`. Re-run them at each review.

| Measure | `$TS` (Electron) | Rust today | Command (result) |
|---|---|---|---|
| Build | — | **passes** | `CARGO_INCREMENTAL=0 cargo test --workspace --no-fail-fast` (exit 0) |
| CI gate | — | green (2026-11-28 08:40): `cargo xtask ci` exit 0; 75 e2e suites, 457 results; control test 3/3 | `cargo xtask ci` (`target/ci.log`) |
| Cards | 152 | **61 done, 46 partial, 1 blocked, 44 todo** (16 rows synced from the handoffs on 2026-11-28) | `STATUS.md` (`cargo xtask status --check`: up to date) |
| Unit / integration test cases | 3,675 (`packages` 3,157 · `apps/desktop/test` 466 · `apps/cli/test` 52) | **2,934 passed, 0 failed, 1 ignored** (276 test binaries, 62 doc-test runs) | `cargo test --workspace --no-fail-fast` |
| Traced ids, unit side | 788 | **229 gaps** (71 % covered); 0 ids without an owner | `cargo xtask trace` |
| Traced ids, E2E side | 788 | **484 gaps** (39 % covered) | `cargo xtask trace --side e2e` |
| Tests that compose two or more real features | `apps/desktop/test` (91 files) | **passing**: `features/catalog/tests/` has `build`, `desktop_ports`, `robustness` (143 commands), `restart`, `unhandled_jobs` and 10 flow files | `cargo test -p sx-catalog` (in the workspace run) |
| E2E cases / visual baselines | 1,019 in 182 files / 348 PNG | **428 `#[test]` lines in 75 files, 357 of them `#[ignore]`d** (each names its owner step; macro-generated tests make the count approximate) / **4 PNG** | `grep -h '#\[ignore' apps/desktop/tests/e2e/*.rs \| wc -l` |
| Screens / window kinds | 115 S-ids / 69 (App. B §3) | **80 `ViewportKind`s defined, 17 draw content**: Main, Settings, TaskSettings, HotkeySettings, Onboarding, About, StartScreen, DebugLog, BackupDialog, ImportWizard, ImportReport, QuickTaskMenu, AfterCapture, FileExists, UploadConfirm, Toast, and the shell's own Dialog | `crates/shell/src/kinds.rs`, `apps/desktop/src/app.rs` |
| Jobs without a handler | 81 job kinds | **61 listed as "not yet ported"** (uploads, recording, pin and viewer, editor, effects, every tool window) | `features/catalog/src/pending.rs` |
| Benchmarks | canvaskit baseline | **286 budget rows**, Rust faster on every row above 1 ms | `cargo xtask budget` (R3-18 handoff) |
| Destinations | 78 | **0** (`libs/uploaders/src/destinations/` is 204 lines of empty module files; the upload command answers "The upload engine is not available yet.") | `cargo xtask trace --verbose \| grep -c F-DST` prints 77 |
| Fuzz targets | plan requires 6 | **0** (no `fuzz/` directory; C-30) | — |
| Apps | desktop, cli, native-messaging host | **`apps/desktop` (`sharex`) and `apps/cli` (`sharex-cli`)**; `apps/native-host` missing (R9-09) | `cargo run -p sharex-desktop`; `cargo run -p sharex-cli -- commands` |
| OS | macOS · Windows · Linux | **macOS only** (Windows and Linux return `Unsupported`); lane D has not started | — |

**Done since the previous review (2026-11-27 `cae9c923`):** lane B B-1..B-11 and B-14..B-20 (catalog and CLI, native
`Platform`, shell, the app, control channel, e2e client and runner, widgets, main window and tray, capture wiring,
pipeline dialogs, application settings, task and hotkey settings, onboarding, and the E2E ports for R5-16, R5-17,
R5-19 and R5-20); lane C C-1..C-7, C-20 and C-21. B-21 is DOING. Lane D has not started.

**Status at a glance (what is done, what is in progress, what is next):**

| State | Items |
|---|---|
| DONE | lane A (A-1..A-10); lane B B-1..B-11, B-14..B-21; lane C C-1..C-7, C-16, C-20, C-21; 61 of 152 cards |
| DOING | none |
| BLOCKED | none (B-12 was unblocked by OI-B1: follow the `$TS` per-display `scaleDipRect`; B-13 waits for B-12) |
| NEXT (in this order) | B-12 → B-22 (needs C-21, done) → B-23..; lane C C-8 → C-9 → … in parallel; lane D on owner machines |
| NOT STARTED | B-13, B-22..B-53 (editor, upload and history windows, recording, tools, CLI parity, visual review, soak); C-8..C-15, C-17..C-19, C-22..C-32; all 78 destinations; fuzz; Windows and Linux |

| Layer | State |
|---|---|
| L0 `crates/contracts` | done |
| L1 `crates/platform` | traits + fakes + contract suites done. The native macOS `Platform` is assembled (`native::platform`, B-2): files, watcher, paths, shell, process, dialogs, sound, policy, single instance, history DB, capture, displays, windows, input, clipboard, permissions, tray, hotkeys, secure store, HTTP/FTP/SFTP/SMTP/OAuth, network stats. `Unsupported` on macOS: input hooks, printer, integration, updater, media devices, system audio, OCR, ML. **Missing:** Windows; Linux; `Process::next_line` (C-17) |
| L1 `libs/*` | all 30 libs exist. Tails: destinations (0 of 78), typed config (C-24), R2-16 modules (C-23), 3 effect goldens (C-22), oracle corpora (C-31) |
| L2 `crates/kernel` | done: `KernelBuilder` → `Kernel`, `Dispatcher` + `Runtime` (pools, scheduler, effects, inbox with a waker for the shell), test kit, robustness harness |
| L3 features | **21 features plus `features/catalog`** (7 core, 14 domain; includes capture, upload, main-window, tray, workflows). Missing: editor, effects, pin, viewer, scrolling, watch-folders, tools-image, tools-data, tools-screen, remote-storage, integration, actions-toolbar, print |
| L4 UI | `crates/ui-kit` (all App. B §2 widgets, 103 tests), `crates/shell` (80 window kinds, registry, intents, menus, toasts, progress, prompts), `crates/control` and `crates/e2e-client` exist. 17 window kinds draw content (see above) |
| L5 apps | `apps/desktop` and `apps/cli` exist; **missing:** `apps/native-host` (R9-09) |

#### 3.2.1 Why the app could not start (root causes, verified 2026-11-27; all resolved by B-1..B-4)

History: kept so the order of the walking skeleton stays explained. Items 3 to 6 no longer hold (the workspace holds
`apps/*` and `features/catalog`, the native `Platform` is assembled, the catalog composes the features, and disk
space is checked by §0.2 step 1). The tense below is the one of the 2026-11-27 review.

1. **The order puts the binary last.** Lane B started with the full widget backlog (27 widgets, B-1 old), then the full
   shell (69 window kinds), then the control channel, client and runner, and only then `apps/desktop` (step 7). The
   card graph enforces it: R5-06 (shell) depends on R5-05 (all widgets); R5-08 (app) depends on R5-06 and R4-12; R5-16
   (first E2E) depends on R5-13 and R5-15 (settings and onboarding screens).
2. **All work so far went to headless lanes.** The 50 done cards are all below the UI (L0–L3, libs, effects, benches).
   No session has taken a lane B step.
3. **The workspace cannot hold an app yet.** `Cargo.toml` members were `crates/*`, `libs/*`, `features/*/*`, `xtask`
   (the uncommitted B-1 edit adds `features/catalog`; `apps/*` is still missing). `eframe` is not in `[workspace.dependencies]` (only `egui` via
   ui-kit; `docs/dependencies.md` already lists `eframe`).
4. **Nothing assembles the native platform.** The macOS backends exist as separate structs; no code builds a
   `Platform` from them, so a composition root has nothing to pass to the features.
5. **Nothing composes the features.** There is no `features/catalog`, so no test or program has ever run two real
   features together (integration gap) and no command list exists for a CLI or a menu.
6. **The build machine ran out of disk.** `target/` had grown to 35 GB, the volume had 32 MiB free, and
   `cargo build` failed inside rustc with exit 101 ("No space left on device"). This looks like a code failure but
   is not (K7).

**Fix (decided, §7):** a walking skeleton first. Lane B phase 1 builds the thinnest real app: catalog → native
platform → minimal shell → `sharex` binary with tray and main window → control channel → E2E client and runner →
first E2E slice. It uses only the 3 existing widgets. The full widget backlog and the full shell move to B-8a/B-8b,
after the app runs, and every later screen card widens a running, E2E-tested app.

#### 3.2.2 The walking-skeleton steps and what follows (each is a §9 step with its own Check)

Rows 1 to 8 are DONE (B-1..B-7, C-1..C-4; results in the lane B and C blocks of PROGRESS). Row 9 is in progress: B-21 is
DONE, B-12 is unblocked (OI-B1 answered), and the next steps are listed under "Status at a glance" in §3.2.

| # | Step | You can run after it | Verified by |
|---|---|---|---|
| 1 | **B-1** R4-12 (**DOING**, catalog written, not compiling): fix the 2 errors, make the catalog tests green, add `apps/*` to the workspace, write `apps/cli` | `cargo run -p sharex-cli -- commands` | `features/catalog/tests/{build,unhandled_jobs}.rs` (integration), `assert_cmd` tests |
| 2 | **C-1..C-4** R4-13 (in parallel, after B-1) | — | full-composition robustness, flow tests, restart round trips, `$TS` desktop-test ports |
| 3 | **B-2** R5-08a: `sx_platform::native::platform()` for macOS | `cargo run -p sharex-cli -- config path` shows the real folder | `native_platform` test listing native vs `Unsupported` services |
| 4 | **B-3** R5-06a: minimal `crates/shell` on eframe | — | kittests: main viewport, waker → repaint, idle no repaint 2 s |
| 5 | **B-4** R5-08b: `apps/desktop` (`sharex`) | **`cargo run -p sharex-desktop`: tray + main window + Quit** | `apps/desktop/tests/startup.rs` + the 6 manual run checks recorded in the handoff |
| 6 | **B-5** R5-07a: control channel in the e2e build | `SHAREX_CONTROL_PORT=… SHAREX_CONTROL_TOKEN=… cargo run -p sharex-desktop --features e2e` | negative tests + a live `ui.inspect` of the running app |
| 7 | **B-6** R5-07b/c: `crates/e2e-client`, `cargo xtask e2e`, `E2E-REPORT.md` | `cargo xtask e2e --suite harness` | client unit tests, report rows for 182 files |
| 8 | **B-7** R5-16a: first E2E slice (harness, smoke, app-lifecycle, log-file) | **`cargo xtask e2e --suite smoke`** (milestone M2) | 20/20 green runs, E2E-REPORT rows |
| 9 | **B-8a/B-8b**: finish widgets and shell; then **B-9..B-53** screens with their E2E cards; lane C and D in parallel | the app grows screen by screen | each screen card's kittests + its E2E card |

### 3.3 Known breakages and plan bugs

| # | Problem | Fix | State |
|---|---|---|---|
| K1 | The plan moved to `docs/plan/migrations_rust/`. `xtask` still reads `docs/plan/STATUS.md`, `docs/plan/phase-R*.md` and `docs/plan/module-map.md`. Today `cargo xtask status --check` fails with "No such file or directory". `CLAUDE.md` and `AGENTS.md` still point to `docs/plan/AGENT_PROTOCOL.md` | Change the paths in `xtask/src/{status.rs,trace/*.rs}`, or add a `PLAN_DIR` constant set to `docs/plan/migrations_rust`. Update `CLAUDE.md`/`AGENTS.md`. Re-run `cargo xtask status --check && cargo xtask trace --check-ports` | fixed (lane A, `cae9c923`) |
| K2 | The 78 F-DST ids have **no Rust owner** in trace: R7-06..R7-11 say "F-DST-* (image rows)", which the trace cannot resolve | List the explicit ids in each card's **Covers** line, using the mapping in App. E §U2 (step A-3) | fixed (lane A, `cae9c923`) |
| K3 | 9 screens are in no card's **Covers** (S-SHELL-04, S-DEST-02/03/04, S-ED-06, S-NEW-04/05/10; S-NEW-07/08 are out of scope) | Add them to the cards given in App. B §5 (marked ¹; step A-4) | fixed (lane A, `cae9c923`) |
| K4 | `scratch_r316/` and `scratch_v.txt` are committed | `git rm -r scratch_r316 scratch_v.txt`; add `scratch*` to `.gitignore` | fixed (lane A, `cae9c923`) |
| K5 | `PROGRESS.md` stops at R1/R2 and has duplicate entries; handoffs R3-11/R3-12 are missing; ADRs 0010/0015/0017 are missing | see the R0-02, R3-11 and R3-12 entries in App. A | fixed (lane A, `cae9c923`) |
| K6 | The `xtask` stubs point at the wrong cards: `e2e` → R5-16 (should be R5-07), `budget` → R9-15 (should be R3-18) | fix them in `xtask/src/main.rs` when R5-07 and R3-18 implement the commands | fixed (lane A, `cae9c923`) |
| K7 | The disk filled up: `target/` was 35 GB (`target/debug/build` 24 GB, `target/debug/incremental` 9.3 GB), the volume had 32 MiB free, and every crate failed with "No space left on device" | Before building: `df -h .` must show ≥ 15 GB free. Build with `CARGO_INCREMENTAL=0`. To free space, delete `target/debug/incremental` (cache), then `cargo clean -p <crate>` for big crates; keep `target/ts-oracle` and `target/fake-ffmpeg` | 9.3 GB freed on 2026-11-27 (incremental cache removed); recurring |
| K8 | `[workspace] members` do not match `apps/*` or `features/catalog` | add both in B-1 | fixed (B-1, B-4): `Cargo.toml` members now list `features/catalog` and `apps/*` |
| K9 | `eframe` is not in `[workspace.dependencies]` | add it in B-3 (`docs/dependencies.md` row exists) | fixed (B-3) |
| K10 | No native `Platform` assembly; `Platform::unsupported` is the only constructor outside tests | B-2 | fixed (B-2: `native::platform(&NativeConfig)`) |

### 3.4 Critical path

Phase 1 (walking skeleton: the app runs and is tested end to end), then phase 2 (widen screen by screen):

```
B-1 R4-12 catalog + sharex-cli ─► B-2 native Platform ─► B-3 minimal shell ─► B-4 sharex runs (tray, main window, quit)
     │                                                                              │
     └─► C-1..C-4 R4-13 composition tests                     B-5 control channel ◄─┘
                                                               └─► B-6 e2e-client + xtask e2e ─► B-7 first E2E slice (M2)
phase 2:
B-8a R5-05 widgets + B-8b R5-06 full shell ─► B-9 R5-09 main window/tray ─► B-10 R5-20
                                         ├─► B-11 R5-10 capture ─► B-12 R5-11 overlay ─► B-13 R5-18, R8-03/05, R9-03
                                         ├─► B-14 R5-12 pipeline dialogs ─► B-15 R5-19, R7-13
                                         ├─► B-16 R5-13 settings ─► B-17 R5-14 ─► B-21 R5-21, R7-12, R7-15
                                         ├─► B-18 R5-15 onboarding/about/log ─► B-19 R5-16b
                                         ├─► B-22 R6-01 editor (needs C-21 R3-16) ─► R6-02..R6-04 ─► R6-07
                                         └─► R6-05, R6-06, R7-14, R8-04, R9-01, R9-04..R9-06
```

### 3.5 Lanes

| Lane | Who | Order | Why |
|---|---|---|---|
| **B · UI** (critical) | one agent at a time, local-mac first | phase 1: R4-12 → native Platform → minimal R5-06 → R5-08 (app runs) → R5-07 → R5-16a (first E2E); phase 2: R5-05 + R5-06 rest → R5-09 → R5-10/R5-11 → R5-12 → R5-13 → R5-14 → R5-15 → R3-16 → R6-01..R6-06 → R7-12..R7-15 → R8-03..R8-05 → R9-01..R9-07 | each card unblocks the next; serial |
| **C · Headless** (parallel, any machine) | many agents | R4-13 → R2-08 Requester → R7-04 → R7-06..R7-11 (78 F-DST) → R7-05 → R3-18 benches → R1-11 streaming Process → R8-01/07/08 tails → R8-03 headless → R5-10 headless → R9-08/R9-09/R9-11/R9-02 headless → R3-11/12/13 → R2 tails → fuzz → oracle corpora | no display needed; closes ≈ 70 % of unit gaps |
| **D · OS** (owner machines) | owner or an agent on Windows / Linux | R0-01, R0-07 runs → spike legs R0-10..R0-17 → R5-01..R5-04 backends → R7-01 trust store → R8-02 devices | every E2E card needs mac **and** win **and** linux to close |

Pick rule: take the first unclaimed item of your lane whose App. A entry says **READY** and whose PROGRESS row is TODO. If none is ready,
take a headless item.

### 3.6 Inputs and code to reuse, by lane

**Lane A**

- Inputs:
  - §3.3 of this file (K1–K6).
  - App. E §U2: the F-DST and F-T owner tables.
  - App. B §5: rows marked ¹ are screens in no card's Covers line.
  - `xtask/src/status.rs`, `xtask/src/trace/*.rs` and `xtask/src/main.rs`: the hard-coded `docs/plan/...` paths. Find
    them with `grep -rn 'docs/plan' xtask/src`.
- Follow/reuse:
  - Write card Covers lines in the existing format: `- **Covers:** F-DST-001, F-DST-002 … unit side`.
  - Write PROGRESS entries in the existing format: `## <ID> <title> (<state>)` followed by one line.

**Lane B**

- Inputs:
  - Card definitions: `docs/plan/migrations_rust/phase-R5-desktop-shell-capture.md`, `phase-R6-editor.md`,
    `phase-R7-uploaders.md`, `phase-R8-recording.md`, `phase-R9-tools-release.md`.
  - The per-card summary with its next action: App. A.
  - Screens:
    - App. B (recipe §1, widgets §2, window kinds §3, component-test map §4, screen
      table §5);
    - the specs, one section per S-id: `docs/design/screens/*.md`;
    - behaviour: `docs/flow/*.md`.
  - E2E: App. D (control channel §2, client §3, runner §4, report §5, slice §6, port
    map §7).
  - Integration: App. C §I1 (catalog), §I5 (`$TS` desktop tests per card).
  - Architecture: `docs/architect.md`:
    - §7.10 feature UI;
    - §7.13 control channel;
    - §9.1 start-up;
    - §9.14 E2E;
    - A.7–A.10 crate layout.
  - Rules: `docs/convention.md` (§7.1 comments, §8 UI rule, §17.2 verification); `docs/plan/migrations_rust/AGENT_PROTOCOL.md`.
  - `$TS` sources: `git show 6f1119d1:<path>` (`packages/ui-dom/src/**`, `packages/ui-dom/test/**`,
    `apps/desktop/src/**`, `apps/desktop/test/**`, `apps/desktop/e2e/**`).
- Follow/reuse:
  - widget pattern: `crates/ui-kit/src/widgets/{logic,look,mod}.rs`;
  - control channel prototype: `spikes/rs5-control/`;
  - overlay prototype: `spikes/rs1-overlays/`;
  - tray and hotkeys: `crates/platform/src/native/desktop/`;
  - kernel test kit: `crates/kernel/src/testing/` (`TestKernel`, `fake_platform`, `robustness::run`);
  - golden and pixel diff: `crates/test-support/src/{golden,images}.rs`.

**Lane C**

- Inputs:
  - App. A (each card's state, ports, gaps, next action);
  - App. C §I1–§I10;
  - App. E §U, §B, §F;
  - the card definitions in `docs/plan/migrations_rust/phase-R*.md`;
  - the handoffs in `docs/plan/migrations_rust/handoffs/`;
  - `$TS` via `git show 6f1119d1:<path>`.
- Follow/reuse:
  - test kit: `crates/kernel/src/testing/` (`TestKernel::with(..).platform(..).start()`, `dispatch_as`, `settle`,
    `advance`, `view().inspect()`, `registry_len`, `robustness::run`, `robustness::junk_params`);
  - fakes: `crates/platform/src/fake/*` (`MemoryFileSystem`, which shares state across clones; `Exchange` and
    `ReplayHttpClient` in `fake/net.rs`);
  - jobs: `features/domain/jobs` (`jobs.status` returns `unhandled`, `jobs.mark_pending`, `HandlerTable::fill_from`);
  - fixtures: `crates/test-support/src/fixtures.rs` (`fixture_path`, `fixture_bytes`, `fixture_text`);
  - goldens: `crates/test-support/src/golden.rs` (`GoldenStore`);
  - the uploader registry: `libs/uploaders/src/registry.rs` (78 rows with F-DST id and `$TS` card);
  - process: `crates/platform/src/process.rs` (`ProcessRunner::spawn`, `Process::{write_stdin, wait, kill_tree}`).

**Lane D**

- Inputs:
  - the handoffs `R0-01, R0-07, R0-10, R0-12..R0-17, R5-01..R5-04, R7-01, R8-02, R0-08, R3-13, R9-11` (each has a
    NOT VERIFIED list with the exact commands);
  - ADRs 0004, 0007, 0008, 0010, 0013, 0014;
  - App. C §I9;
  - the spikes in `spikes/rs*`.
- Follow/reuse:
  - the macOS backend structure and its `SAFETY:` comments on every `unsafe` block (`handoffs/R5-02.md`);
  - the contract suites as they are (never weaken a suite for one OS; add an OS-specific suite instead).

### 3.7 Constraints
- Before cargo: `export PATH="$HOME/.cargo/bin:$PATH"` (cargo is not on `PATH` in non-interactive shells).
- egui/eframe/egui_kittest 0.37 (as in `crates/ui-kit/Cargo.toml`). Lane B runs on macOS arm64.
- New dependencies need `[workspace.dependencies]`, a `docs/dependencies.md` row and a passing `cargo deny`
  (convention §5).
- Fuzzing needs nightly, so `fuzz/` is its own workspace. Step C-31 needs Node 22 + pnpm on a `$TS` worktree.
- Lane D needs a Windows 11 machine and a Linux machine (Ubuntu 22.04 with an X11 and a Wayland session); `$ORIG`
  exports need original ShareX 21 on Windows (OI-D2); pushing the branch is outward-facing (OI-D1).
- The native macOS clipboard tests overwrite the real pasteboard: warn the owner before running them.
- Commits: one card (or lane-A step) per commit, Conventional Commits, `Refs: <card or "plan">`, **no
  `Co-Authored-By:` and no AI trailer** (CLAUDE.md rule 8).

### 3.8 Terms
- `$TS` = the TypeScript/Electron app on `main` @ `6f1119d1`; `$ORIG` = original ShareX 21.
- **Covers** = the ids a card owns; **trace** = `cargo xtask trace`, which links `/// Covers:` tags in tests to ids.
- **READY** = every card in "Depends on" is `done` or `partial`.
- **S-id** = screen id (`S-SET-01`); **window kind** = a `$TS` viewport id from
  `packages/ui-dom/src/windows/registry.ts`; **kittest** = `egui_kittest` in-process UI test.
- **E2E** = the real binary driven over the control channel; **composition** = several real features on one
  `TestKernel`; **exchange** = a recorded HTTP request and response; **oracle** = expected values exported by
  running `$TS`; **budget** = the allowed bench time.
- **leg** = the run of a card or spike on one OS; **portal** = xdg-desktop-portal (Wayland capture).

## 4. SPEC (exact shape of result)

| Lane | Item | Requirement | Required? |
|------|------|-------------|-----------|
| A | xtask plan dir | one constant (for example `PLAN_DIR = "docs/plan/migrations_rust"`) used by status, trace, port-count and module-map reads | Yes |
| A | CLAUDE.md / AGENTS.md | point to `docs/plan/migrations_rust/AGENT_PROTOCOL.md` and `docs/plan/completion/PLAN.md` | Yes |
| A | R7 Covers | R7-03/05/06/07/08/09/10/11 list their explicit F-DST ids (App. E §U2) | Yes |
| A | R9/R7-15 Covers | F-T-04 → R9-03; F-T-24, F-T-25, F-T-28 → R9-06; F-T-31 → R7-15 | Yes |
| A | Screen Covers | S-SHELL-04, S-NEW-05 → R5-09; S-DEST-02 → R7-12; S-DEST-03, S-DEST-04, S-NEW-10 → R7-13; S-ED-06 → R6-02; S-NEW-04 → R5-13 | Yes |
| A | Scratch files | `scratch_r316/`, `scratch_v.txt` removed; `scratch*` in `.gitignore` | Yes |
| A | PROGRESS.md | duplicates removed; one entry per card that is done or partial in STATUS but missing from PROGRESS (state + one line taken from its handoff) | Yes |
| A | Handoffs | `handoffs/R3-11.md`, `handoffs/R3-12.md` in the AGENT_PROTOCOL §5 format | Yes |
| A | xtask stubs | `e2e` → R5-07, `budget` → R3-18 | Yes |
| A | ADR drafts | 0010, 0015, 0017 with status `Proposed`, from `docs/adr/0000-template.md` | Yes |
| A | Guide pointer | `IMPLEMENTATION_GUIDE.md` §0 says "the current queue is `../completion/PLAN.md`" | Yes |
| B | Crates | `crates/shell`, `crates/control`, `crates/e2e-client`, `features/catalog`, `apps/cli`, `apps/desktop`, and the missing feature crates of architect A.7 that own screens (main-window, tray, capture, editor, effects, pin, viewer, upload, scrolling, watch-folders, remote-storage, tools-image, tools-data, tools-screen, actions-toolbar, print, integration) | Yes |
| B | Viewport ids | equal to the `$TS` window kinds (App. B §3); the region overlay is `overlay`, one per display | Yes |
| B | a11y | root id = lowercase S-id; control ids `"<s-id>.<control>"` | Yes |
| B | UI rule | no `if`/`match` decisions in drawing code; `cargo xtask ui-rule` green | Yes |
| B | Text | Fluent keys only; `cargo xtask i18n` green | Yes |
| B | In-process tests | one kittest per state in the spec's States list, plus the `$TS` `packages/ui-dom/test` cases mapped in App. B §4, with the same names | Yes |
| B | E2E | the `$TS` files mapped in App. D §7, with the same test names and `/// Covers:`; rows in `apps/desktop/tests/e2e/E2E-REPORT.md` | Yes |
| B | Visual | baselines in `apps/desktop/tests/e2e/visual/macos/`; thresholds channel 8, max 0.2 % different pixels (`$TS` `visual.ts`) | Yes |
| B | Layout | same regions, order, control types, default and minimum window sizes and shortcuts as the spec; pixel-exact is not required | Yes |
| B | Handoff per card | AGENT_PROTOCOL §5, with the convention §17.2 verification table | Yes |
| C | Composition tests | `features/catalog/tests/{build,unhandled_jobs,robustness}.rs` and `tests/flows/*.rs` per App. C §I1–§I4 | Yes |
| C | Exchange fixtures | `fixtures/http/<destination>/<case>.json` in the App. C §I6 format, with one MANIFEST row each and the `$TS` source line | Yes |
| C | Destinations | one module per `$TS` destination file under `libs/uploaders/src/destinations/`; tests replay the exchanges with `ReplayHttpClient`; `/// Covers: [F-DST-nnn]` | Yes |
| C | Process streaming | `Process::next_line(timeout)` in the trait, the fake and macOS native, with a contract suite (App. C §I7) | Yes |
| C | Benches | criterion benches for every App. E §B1 row; `xtask/budgets/imaging.toml`; `cargo xtask budget` | Yes |
| C | Fuzz | `fuzz/` crate with the 6 targets of App. E §F | Yes |
| C | Oracle | `fixtures/oracle/{annotations,beautifier,pipeline-plans,settings,upload-shapes,metadata}/` plus one replay test each | Yes |
| C | Handoff per card | AGENT_PROTOCOL §5, with the §17.2 table | Yes |
| D | Backends | `crates/platform/src/native/{windows,linux}/` implementing the same traits as `native/macos`; `unsafe` only there, each block with `SAFETY:` | Yes |
| D | Contract runs | `cargo test -p sx-platform --features native-tests` green on each OS; counts in the handoff | Yes |
| D | Spike legs | the numbers for each OS added to `docs/reseach/spikes-rust/RS<n>-*.md` and the ADR | Yes |
| D | Original exports | `fixtures/settings/original/`, `fixtures/history/original/` and `.sxb`/`.sxie` samples, with MANIFEST rows | Yes |
| D | `$ORIG` goldens | legacy effects parts 1–3 in `fixtures/golden/` with MANIFEST rows | Yes |
| D | E2E on 3 OSes | E2E-REPORT OS columns filled for every ported suite | Yes |

Detailed specs behind these rows: screens App. B; integration App. C; E2E App. D; unit, bench, fuzz, perf App. E.

## 5. EXAMPLES (min 3)

| Lane | Type (normal/variant/edge) | Input | Expected output |
|------|----------------------------|-------|-----------------|
| A | normal | `cargo xtask status --check` after A-1 | `xtask status: up to date`, exit 0 |
| A | normal | `cargo xtask trace --verbose \| grep F-DST-001` after A-3 | the line names owner `R7-06` (not `()`), or the id is gone because a test covers it |
| A | variant | a card is done in STATUS, but PROGRESS has no entry | add `## R3-05 Effects: Adjustments (32) (done)` plus one line taken from STATUS Notes |
| A | edge | `grep -rn 'docs/plan' xtask/src` also finds a path inside a test fixture string | change it only if the test reads the real file; otherwise leave it and log the choice in PROGRESS |
| B | normal | B-9 (R5-09), the spec S-SHELL-01 says "Window: 900 × 720, min width 760; close hides to tray" | viewport `main` with default size 900×720 and min width 760; the kittest `close_hides_to_tray_and_shows_the_first_time_toast` passes; the E2E `main-window` cases are green |
| B | normal | B-13 (R5-18), the `$TS` test `PrintScreen stitches both displays of the negative-origin layout into one 700 x 300 picture` | the Rust test `print_screen_stitches_both_displays_of_the_negative_origin_layout_into_one_700_x_300_picture` with `/// Covers: [F-CAP-06, FS-05-01]` asserts a 700×300 saved PNG and a `capture` sound log entry |
| B | variant | a `$TS` E2E case asserts an Electron-only detail (a BrowserWindow webPreferences flag) | drop it; the E2E-REPORT row says "dropped: Electron-only (<reason>)"; the handoff lists it |
| B | edge | a `$TS` case is "weak" (its name says more than its body checks, listed in the `$TS` E2E-REPORT) | port it **strong**: assert what the name says; note it in the report |
| B | edge | the next step's card is BLOCKED by a lane C card that is not done (for example R6-01 needs R3-16) | mark the step BLOCKED with "waits for R3-16"; do the next step whose dependencies are met; come back later |
| C | normal | C-8 (R7-06), the `$TS` test "uploads an image anonymously" in `packages/core/test/uploaders/destinations/imgur.test.ts` | `fixtures/http/imgur/anonymous.json` holds that test's request and response; the Rust test `uploads_an_image_anonymously` with `/// Covers: [F-DST-001]` replays it, returns the same URL, and `http.unused()` is empty |
| C | normal | C-1, `robustness::run` on the full catalog | `report.violations` is empty; `report.dispatched == registry_len × Origin::ALL.len() × junk_params().len()` |
| C | variant | C-16, the PNG 4K bench median is 1,700 ms while `$TS` is 1,512.85 ms | passes (under 2× `$TS`); the first run records `rust_ms`; the handoff shows both numbers |
| C | edge | C-17, a process that never prints and never exits | `next_line(100 ms)` returns `Ok(None)`-or-timeout without blocking forever; `kill_tree` ends it within 2 s |
| C | edge | a `$TS` destination test needs a live account (marked skip in `$TS`) | port it as `#[ignore]`, with the reason and the command to run it; list it as NOT VERIFIED |
| D | normal | D-5, Windows, `cargo test -p sx-platform --features native-tests` | all contract suites pass (for example the `displays`, `screen_capturer`, `cursor_source` and `wallpaper_reader` suites from `contract/capture.rs`); the counts are in `handoffs/R5-02.md` |
| D | variant | D-7, Wayland, screen capture | the portal asks once; `every_display_is_captured_at_its_pixel_size` passes after the grant; the denied path gives `Permission` |
| D | edge | a trait has no meaning on one OS (for example a macOS-only permission) | return the documented `Unsupported`, and add the case to that OS's suite with that expectation; record it in the handoff |

## 6. EDGE CASES

| Lane | Situation | Expected behavior |
|------|-----------|-------------------|
| A | Input missing/invalid (for example a handoff to copy from does not exist) | write only what the code and tests show (`cargo test -p <crate>` output); mark the rest NOT VERIFIED |
| A | External failure (cargo build fails in a crate this task did not touch) | record it in Blockers with the first error line; continue with the steps that do not need a green build |
| A | A Covers edit makes `cargo xtask trace --check-ports` fail | revert that edit; read the error; fix the id format; at most 3 tries, then BLOCKED |
| A | Another agent is editing the same plan file (shows in `git status`) | do not overwrite it; do the next step; come back later |
| B | Input missing/invalid: the spec lacks a control that the `$TS` component has | follow `$TS` (parity first, CLAUDE.md rule 4); record it in the handoff |
| B | Input missing/invalid: the `$TS` component lacks something the spec has | follow the spec only if its **Rebuild notes** require it; otherwise follow `$TS` and record the difference |
| B | External failure: the macOS permission (Screen Recording / Accessibility) is missing for an E2E run | the E2E uses the fakes (`SHAREX_E2E_FAKE_CAPTURE` …); the real-permission case is NOT VERIFIED with the command |
| B | A flaky E2E (fails 1 in 20) | treat it as failing; fix the cause (missing settle, timing); never add a sleep |
| B | A needed widget is missing from ui-kit | add it to ui-kit with logic and kittests in the same card; never draw raw egui in a feature |
| B | A dependency card in lanes C or D is not done | BLOCKED for that step only; continue with the next READY step |
| C | Input missing/invalid: a `$TS` exchange is built in code (a loop or a helper), not a literal | run the `$TS` test under Node and dump the requests to JSON (record the exporter command in MANIFEST); if Node is unavailable, write the fixture by reading the code, and mark it "hand-derived" in MANIFEST |
| C | External failure: a crate owned by lane B does not compile | do not fix it; run your crate's tests with `-p`; record it in Blockers |
| C | A ported test fails, and `$TS` code shows the Rust code is wrong | fix the Rust code, never the expected value |
| C | A ported test fails, and the `$TS` test itself looks wrong | keep the `$TS` value; add an Open Issue row; mark that test `#[ignore = "OI-n"]` |
| C | A bench exceeds 2× `$TS` | the Check fails; profile, then optimise or ask (AI MUST ASK to raise a budget) |
| D | Input missing/invalid: the machine for an OS is not available | BLOCKED for those steps; continue with the steps for the available OS |
| D | External failure: a CI runner image changed (missing package) | install the package in the workflow; record it |
| D | A contract case fails only on one OS because of a real OS difference | do not weaken the shared suite; ask whether `$TS` behaves differently on that OS (read `$TS` `apps/desktop/src/main/adapters/*`); follow `$TS` |
| all | `cargo build` fails inside rustc (exit 101) or with "No space left on device" | not a code bug: `df -h .`; free space per K7; rebuild with `CARGO_INCREMENTAL=0`; record it in Blockers only if it recurs |
| all | A card is blocked | block that item, not the session: write the blocker into the handoff and PROGRESS, take the next READY step |
| all | Ambiguous request | Stop and ask |

## 7. DECISIONS

| Lane | Topic | Decision | FIXED / AI MAY DECIDE / AI MUST ASK |
|------|-------|----------|-------------------------------------|
| all | Plan location | keep the owner's move to `docs/plan/migrations_rust/`; this file is the only completion plan | FIXED |
| all | Dropping a `$TS` test case that is not Electron-only | — | AI MUST ASK |
| all | Changing `crates/contracts` (L0) public types | needs an ADR | AI MUST ASK |
| all | Internal module layout inside a crate, helper names, private structs | — | AI MAY DECIDE |
| B | Order of lane B | walking skeleton first (B-1..B-7: the app runs and passes a first E2E slice with the 3 existing widgets); the full widget backlog (B-8a) and full shell (B-8b) after it. R5-06 and R5-08 are split into a minimal part (a) and the rest (b); R5-16a needs only R5-07 and R5-08b. Cards R5-05/R5-06/R5-08/R5-16 stay `partial` until their (b) part is done | FIXED (2026-11-27 review: no runnable app after 50 done cards) |
| B | Where the native `Platform` assembly lives | `crates/platform/src/native/` so `apps/cli` and `apps/desktop` share it | AI MAY DECIDE (another place inside L1 is fine) |
| B | Skeleton main window content | an empty S-SHELL-01 frame with the window title, size and close-to-tray behaviour; no unlabelled extra UI (CLAUDE.md rule 4) | FIXED |
| A | Constant name and where it lives in xtask | any clear name, one place | AI MAY DECIDE |
| A | ADR content for 0015 (OAuth registrations) and 0017 (FTPS/SFTP trust on first use) | `$TS` has these only as "Pending" rows (`$TS` `docs/adr/README.md` rows 0020 and 0022); there is no file to port. Write a Proposed draft that lists options and a recommendation | AI MAY DECIDE the draft; AI MUST ASK the acceptance |
| A | ADR 0010 content | port from `$TS` ADR 0010 (exists as "Proposed" in the `$TS` README); read the file with `git ls-tree 6f1119d1 docs/adr/` first. If no file exists, draft it as for 0015 | AI MAY DECIDE |
| A | Removing duplicate PROGRESS entries | keep the first one, delete the identical repeats | AI MAY DECIDE |
| A | Commit after each DONE step | yes, one commit per step | FIXED |
| B | UI toolkit | egui/eframe multi-viewport (ADR 0004) | FIXED |
| B | Control channel gate | `SHAREX_CONTROL_PORT` + `SHAREX_CONTROL_TOKEN`; cargo feature `e2e`; never in release (I14) | FIXED |
| B | Fake switches | the same `SHAREX_E2E_*` names as `$TS` (App. D §2) | FIXED |
| B | Viewport ids | `$TS` window kinds | FIXED |
| B | Visual thresholds | channel 8, max share 0.002 | FIXED |
| B | A new ui-kit widget not in the App. B §2 list | allowed if a spec needs it | AI MAY DECIDE |
| B | A new third-party dependency | allowed with `[workspace.dependencies]`, a `docs/dependencies.md` row and a passing `cargo deny` (convention §5); an architecture-level choice (for example a video decoder) needs an ADR | AI MAY DECIDE (plain crate) / AI MUST ASK (needs an ADR) |
| B | Updating visual baselines after the first acceptance | `--update-baselines` | AI MUST ASK |
| B | Mixed-DPI layout (R5-02 handoff: physical layout differs from `$TS` `scaleDipRect`) | — | AI MUST ASK (OI-B1) before B-12 |
| C | HTTP fake | reuse `Exchange` and `ReplayHttpClient`; extend them (for example with headers) behind tests | FIXED |
| C | Process streaming shape | one `next_line(timeout)` method on `Process` | AI MAY DECIDE (the exact signature and the `OutputLine` type) |
| C | Bench rule | fail when > 20 % slower than `rust_ms` or > 2× `ts_ms` | FIXED |
| C | Raising a budget | — | AI MUST ASK |
| C | Fuzz property | no panic, no hang over 1 s, no allocation over 256 MiB | FIXED |
| C | Order of destination modules inside a card | any | AI MAY DECIDE |
| C | Accept the 3 golden diffs of R3-12 as recorded differences | — | AI MUST ASK (OI-C1) |
| C | Lossy WebP for R3-17 parity | — | AI MUST ASK (OI-C3) |
| C | A new dependency (criterion, a test FTP/SFTP server crate) | allowed with register + deny | AI MAY DECIDE |
| D | Capture backend per OS | ADR 0008 (Windows DXGI/GDI; Linux X11 + portal) | FIXED |
| D | Secrets | ADR 0010 (`keyring`; DPAPI import) | FIXED once 0010 is accepted |
| D | Windows crate (`windows` vs `windows-sys`) and Linux crates | register + deny | AI MAY DECIDE |
| D | Pushing the branch / running GitHub Actions | outward-facing | AI MUST ASK (OI-D1) |
| D | Installing original ShareX on the Windows machine | — | AI MUST ASK (OI-D2) |

## 8. RULES
- MUST (every lane):
  - **tests first:** port each `$TS` test with the same name and `/// Covers: [ids]`, show it failing, then implement
    (CLAUDE.md 7 and 9; the recipe is App. E §U3);
  - copy expected values **from `$TS`**, never from the Rust output; when Rust differs on purpose, record it in the
    handoff under "Decisions / differences";
  - one mutation check per card (break the code, show a ported test fail, paste it into the handoff);
  - run edge cases: empty/invalid, boundary, failure path, and a junk-params robustness run for features;
  - `cargo xtask ci` and `cargo xtask trace --card <id> [--side e2e] --verbose` green before DONE;
  - in the same commit: the handoff (AGENT_PROTOCOL §5 with the convention §17.2 verification table and a NOT
    VERIFIED list with exact commands), the STATUS row, a `PROGRESS.md` entry, this file's PROGRESS row, and
    `apps/desktop/tests/e2e/E2E-REPORT.md` rows when E2E cases changed;
  - comment every step as you write it (convention §7.1; `cargo xtask comments`);
  - run every step's Check and put its result in PROGRESS;
  - lane D: run the same contract suites as macOS, paste the real outputs, list every case that could not run with its
    command.
- MUST NOT:
  - change an expected value to make a test pass;
  - mock the thing under test (fakes only at the platform, clock and HTTP edges);
  - put `if`/`match` decisions in egui drawing code: each arm is one `render_*` call (convention §8;
    `cargo xtask ui-rule`);
  - use `sleep` or real network in tests;
  - make a feature crate depend on another feature crate (I4); cross-feature tests live in `features/catalog/tests`;
  - edit `$TS`; rename `docs/reseach/`;
  - take an `in-progress` card owned by someone else;
  - change a card's acceptance or scope; mark an ADR `Accepted`; delete a handoff;
  - weaken a shared contract suite for one OS; mark a 3-OS card done with one OS missing;
  - commit secrets or personal data (strip tokens from exports; secrets go through the R2-04 secret split and
    `SecureStore`);
  - add a `Co-Authored-By:` or AI trailer.

## 9. STEPS (1 step = 1 output = 1 check; each self-contained)

### 9.0 Card loop (every step of lanes B, C and D that names a card)

1. `git status`; the STATUS row; the handoff if any. Do not take a card that is `in-progress` under another owner.
2. Read the card in its phase file, its App. A entry and the step's "Read first" list; the `$TS` files in **Port
   from** with `git show 6f1119d1:<path>`.
3. `cargo xtask trace --card <id> --verbose` (add `--side e2e` for E2E cards) gives the ids to cover.
4. Port the `$TS` tests (same names, `/// Covers:`), show them red, implement, show them green
   (`../migrations_rust/IMPLEMENTATION_GUIDE.md` §4 templates).
5. Edge cases and a mutation check.
6. `cargo xtask ci`.
7. Handoff, STATUS, PROGRESS (both), E2E-REPORT when E2E changed; one commit `Refs: <id>`.

"On fail: card loop" means: re-read the failing output, fix the cause, re-run (3 tries), then BLOCKED with the first
error line in Blockers.

### Lane A · Fix the plan so the tools and the trace tell the truth

#### A-1 · Point xtask at the moved plan folder (K1)
- Goal: `cargo xtask status`, `trace` and `port-count` read `docs/plan/migrations_rust/`.
- Read first: `grep -rn 'docs/plan' xtask/src`; `xtask/src/status.rs`; `xtask/src/trace/mod.rs`; `xtask/src/trace/ports.rs`.
- Do: add one plan-dir constant; replace every hard-coded `docs/plan/` path with it; run `cargo test -p xtask`.
- Check: `cargo xtask status --check && cargo xtask trace --check-ports && cargo test -p xtask` all exit 0.
- On fail: (1) grep for any path still missed; (2) check that the tests use fixture text rather than the real folder; (3) run `cargo xtask ci` to see the failing checker. Then BLOCKED.
- Next: A-2

#### A-2 · Update the agent entry docs
- Goal: agents land on the right protocol and plan.
- Read first: `CLAUDE.md`, `AGENTS.md`, `docs/plan/migrations_rust/README.md`.
- Do: change `docs/plan/AGENT_PROTOCOL.md` to `docs/plan/migrations_rust/AGENT_PROTOCOL.md`; add one line "Work queue: `docs/plan/completion/PLAN.md`".
- Check: `grep -rn 'docs/plan/AGENT_PROTOCOL.md' CLAUDE.md AGENTS.md docs | wc -l` prints `0`.
- On fail: grep the remaining hits and fix each one. Then BLOCKED.
- Next: A-3

#### A-3 · Give the 83 unowned ids an owner (K2)
- Goal: no id without a Rust owner in the trace.
- Read first: App. E §U2; the Covers lines of R7-03, R7-05..R7-11 in `phase-R7-uploaders.md`; R9-03, R9-06 in `phase-R9-tools-release.md`; R7-15.
- Do: append the explicit ids to each Covers line (keep the text already there); run `cargo xtask status`.
- Check: `cargo xtask trace --verbose | grep -c '()'` prints `0`, and `cargo xtask trace --check-ports` exits 0.
- On fail: (1) check how `xtask/src/trace` parses Covers (ranges or a list); (2) write ids one by one with no ranges; (3) run `cargo test -p xtask trace`. Then BLOCKED.
- Next: A-4

#### A-4 · Put the 9 unowned screens into Covers lines (K3)
- Goal: every in-scope S-id has a building card.
- Read first: App. B §5 rows marked ¹; the Covers lines of R5-09, R5-13, R6-02, R7-12 and R7-13.
- Do: add the S-ids listed in §4 SPEC "Screen Covers". For S-NEW-07 and S-NEW-08, check how `xtask trace` marks dropped ids (`grep -n dropped xtask/src/trace/*.rs`) and use that; if there is no mechanism, log them in Blockers.
- Check: `cargo xtask trace --side e2e --verbose | grep -E 'S-(SHELL-04|NEW-05|DEST-0[234]|ED-06|NEW-04|NEW-10) \(\)'` prints nothing.
- On fail: as A-3. Then BLOCKED.
- Next: A-5

#### A-5 · Remove committed scratch files (K4)
- Goal: no scratch files in the repo.
- Read first: `git ls-files | grep -E '^scratch'`; read each file, to be sure none is referenced (`grep -rn scratch_r316 -- . ':!scratch_r316'`).
- Do: `git rm -r scratch_r316 scratch_v.txt`; add `scratch*` to `.gitignore`.
- Check: `git ls-files | grep -c '^scratch'` prints `0`.
- On fail: if a file is referenced, keep it, log it and ask in Open Issues. Then BLOCKED.
- Next: A-6

#### A-6 · Make PROGRESS.md match STATUS.md (K5)
- Goal: one PROGRESS entry for every done or partial card, and no duplicates.
- Read first: `docs/plan/migrations_rust/PROGRESS.md`; the STATUS rows whose state is done or partial.
- Do: delete the identical repeated sections (R1-06, R1-08, R1-10 ×3 and any others); add the missing entries, taking the one-line summary from STATUS Notes or the handoff State line.
- Check: the shell below prints nothing.

  ```
  comm -13 <(grep -oE '^## R[0-9]-[0-9]+' PROGRESS.md | cut -c4- | sort -u) <(awk -F'|' '/^\| R[0-9]-[0-9]+ \|/ && ($9 ~ /done|partial/){gsub(/ /,"",$2);print $2}' STATUS.md | sort -u)
  ```

  Run it in `docs/plan/migrations_rust`.
- On fail: add the cards it prints. Then BLOCKED.
- Next: A-7

#### A-7 · Write the missing handoffs R3-11 and R3-12 (K5)
- Goal: every partial card has a handoff.
- Read first: `docs/plan/migrations_rust/AGENT_PROTOCOL.md` §5; `handoffs/R3-10.md` (the format of a sibling); `libs/effects/src/filters/batch4/`, the batch 5 sources and their tests.
- Do:
  - run `cargo test -p sx-effects` and `cargo xtask trace --card R3-11 --verbose` (and the same for R3-12);
  - write both handoffs with State, What exists, Verification table (real outputs) and NOT VERIFIED;
  - for R3-12, list the 3 golden diffs (`stained_glass_border`, `starfield_border`, `windows11_window(max)`) and the
    ignored test `every_effect_matches_the_oracle_goldens`.
- Check: both files exist; `grep -c 'NOT VERIFIED' handoffs/R3-1[12].md` ≥ 1 each; the STATUS notes no longer say MISSING.
- On fail: if tests fail, record the failures, do not fix effects here (that is lane C). Then BLOCKED.
- Next: A-8

#### A-8 · Fix the xtask stub card numbers (K6)
- Goal: the stubs name the cards that implement them.
- Read first: `xtask/src/main.rs` (the stub table: `("e2e", "R5-16")`, `("budget", "R9-15")`).
- Do: change them to `("e2e", "R5-07")` and `("budget", "R3-18")`.
- Check: `cargo xtask e2e 2>&1 | grep -c R5-07` ≥ 1, and `cargo xtask budget 2>&1 | grep -c R3-18` ≥ 1.
- On fail: read how stubs print their card. Then BLOCKED.
- Next: A-9

#### A-9 · Draft ADRs 0010, 0015, 0017 as Proposed
- Goal: the reserved ADR numbers have files, so R4-02, R7-04 and R7-01 can cite them.
- Read first: `docs/adr/README.md`; `docs/adr/0000-template.md`; `git ls-tree --name-only 6f1119d1 docs/adr/`; `git show 6f1119d1:docs/adr/README.md`; `handoffs/R4-02.md`, `handoffs/R7-01.md`; architect §12, §13.
- Do: write each file from the template. Status `Proposed`. Context comes from the sources above; Options are at least 2 with trade-offs; give a recommendation. Cite only files that exist. Update the README row status to `Proposed`.
- Check: `ls docs/adr/00{10,15,17}-*.md` lists 3 files; `grep -l 'Status: Proposed\|Proposed' docs/adr/00{10,15,17}-*.md` lists 3.
- On fail: if a fact is missing (for example the OAuth redirect rules per provider), write it as an open question inside the ADR. Then continue.
- Next: A-10

#### A-10 · Point the old guide at the new queue
- Goal: agents who open the old guide find the current queue.
- Read first: `docs/plan/migrations_rust/IMPLEMENTATION_GUIDE.md` §0 and §3.
- Do: add a note at the top of §0 and §3: "Superseded for ordering by `../completion/PLAN.md` (2026-11-27). The templates in §4 still apply."
- Check: `grep -c 'completion/' docs/plan/migrations_rust/IMPLEMENTATION_GUIDE.md` ≥ 2; `cargo xtask ci` exits 0.
- On fail: fix what `ci` reports (for example a markdown path checked by xtask). Then BLOCKED.
- Next: DONE

### Lane B · UI critical path: widgets → shell → E2E harness → every screen and its E2E suite

**Phase 1 · walking skeleton (B-1..B-7).** Goal of the phase: `cargo run -p sharex-desktop` starts ShareX on macOS
(tray, main window, quit), and `cargo xtask e2e --suite smoke` drives the running binary and passes. Use only the
widgets that exist (button, toggle, progress bar). Do not start B-8a or any screen before B-7 is DONE.

#### B-1 · R4-12 · `features/catalog` and `apps/cli`: the first runnable program
- Goal: one function composes every headless feature, and `cargo run -p sharex-cli -- commands` runs.
- Read first: App. C §I1 (the real constructor signatures); `Cargo.toml` `[workspace] members` (today `crates/*`, `libs/*`, `features/*/*`, `xtask`); `features/domain/jobs/src/{state,commands}.rs` (`HandlerTable::fill_from`, `jobs.status`, `jobs.mark_pending`); `crates/kernel/src/builder.rs` (`KernelBuilder::new().add(..).build()`); `$TS` `apps/cli/src/{main,cli,context,services}.ts`; `$TS` `apps/cli/test/*`.
- Do:
  - add `"features/catalog"` and `"apps/*"` to `members` (K8);
  - create `features/catalog` (`sx-catalog`) with `all(builder, &Platform, &CatalogConfig)` that adds the 17 existing features in catalog order; mark not-yet-ported jobs with `jobs.mark_pending`;
  - integration tests `features/catalog/tests/build.rs` (the full catalog builds; a duplicate feature fails at start-up, I12) and `tests/unhandled_jobs.rs` (`every_job_is_handled_or_marked_pending`);
  - create `apps/cli` (`sharex-cli`) with `commands`, `inspect`, `config path` over `Platform::unsupported(fs, paths)` (B-2 switches it to native); `assert_cmd` tests ported from `$TS` `apps/cli/test`;
  - add both crates to `xtask/layers.toml`.
- Check: `cargo run -p sharex-cli -- commands` prints one line per command and the count equals `registry_len`; `cargo test -p sx-catalog -p sharex-cli` green; `cargo xtask ci` exit 0.
- On fail: (1) an install-order error names the feature: follow its `requires()`; (2) a layers error: fix `layers.toml`; (3) a missing constructor argument: read the feature's `lib.rs`. Then BLOCKED.
- Next: B-2 (and lane C may start C-1..C-4)

#### B-2 · R5-08a · the native `Platform` for macOS
- Goal: one function returns a `Platform` filled with every macOS backend that exists and `Unsupported` for the rest (K10).
- Read first: `crates/platform/src/bundle.rs` (`Platform`, `Platform::unsupported`); `crates/platform/src/native/{macos,desktop,shell,common}/`; handoffs R5-01..R5-04, R7-01.
- Do:
  - add `native::platform(config) -> PlatformResult<Platform>` behind `cfg(target_os = "macos")` (other OSes keep `Platform::unsupported` until lane D);
  - fill it from the existing structs (find each with `grep -rn "impl <Trait> for" crates/platform/src/native`): `MacPlatform` (displays, capturer, windows, window_controller, cursor, wallpaper, input, clipboard, permissions), `NativeFileSystem`, `NativeFileWatcher`, `NativePaths`, `NativeLauncher`, `NativeProcessRunner`, `NativeDialogs`, `NativeSoundPlayer`, `NativePolicySource`, `NativeSingleInstance`, `NativeHistoryDb`, `NativeTray`, `NativeHotkeys`, `NativeSecureStore`, `NativeHttpClient`, `NativeFtpClient`, `NativeSftpClient`, `NativeSmtpClient`, `NativeOAuthReceiver`, `NativeNetworkStats`; configs from their `Default`;
  - `Unsupported` for hooks, printer, integration, updater, media, system_audio, ocr, ml (no native impl exists today);
  - a test `native_platform_lists_its_backends` that asserts which fields are native, so the card that adds a backend updates it;
  - switch `sharex-cli` to the native platform.
- Check: `cargo test -p sx-platform native_platform` green; `cargo run -p sharex-cli -- config path` prints the real personal folder (compare with `NativePaths`); `cargo xtask ci` exit 0.
- On fail: (1) a constructor returns `PlatformResult`: propagate; (2) a struct needs state (`NativeTray::new()`): construct it once and share the `Arc`; (3) run `cargo test -p sx-platform --features native-tests` to see which backend breaks. Then BLOCKED.
- Next: B-3

#### B-3 · R5-06a · minimal `crates/shell` (frame loop, one viewport)
- Goal: an eframe app that owns the `Dispatcher`, drains the kernel inbox when the waker fires, shows the `main` viewport, and does not repaint when idle.
- Read first: architect §7.10, §9.15, A.8; `spikes/rs1-overlays/` (eframe 0.37 multi-viewport); `crates/kernel/src/runtime.rs` (`Runtime::new(RuntimeConfig, clock, waker)`), `crates/kernel/src/dispatcher/mod.rs` (`Dispatcher::new`, `attach_runtime`, `pump`, `view`), `crates/kernel/src/testing/kit.rs` `start()` (the same wiring on a fake clock).
- Do:
  - add `eframe` 0.37 to `[workspace.dependencies]` with `default-features = false` and the spike features (`wgpu`, `accesskit`, `default_fonts`; `wayland`, `x11` for lane D) (K9); update the `docs/dependencies.md` row; `cargo deny check`;
  - `crates/shell` (`sx-shell`): build `Dispatcher` + `Runtime` (real clock, waker = `ctx.request_repaint`), `eframe::App::update` runs pump → logic → draw (I7), a viewport registry holding `main` only, a quit intent, theme from ui-kit;
  - draw with the existing widgets only.
- Check: `cargo test -p sx-shell` green with kittests: the `main` viewport exists with its a11y root id; a command dispatched from another thread changes the view after the waker fires; the frame counter stays flat for 2 s idle (I13).
- On fail: (1) compare with RS1; (2) remove everything but one viewport; (3) log waker calls. Then BLOCKED.
- Next: B-4

#### B-4 · R5-08b · `apps/desktop` (`sharex`): the app starts
- Goal: `cargo run -p sharex-desktop` starts ShareX on macOS with a tray icon and a main window, and quits cleanly.
- Read first: architect §9.1 (start-up steps 1–15), §9.12 (quit), A.10; `libs/cli-args`; `features/core/{settings,recovery}`, `features/domain/hotkeys`; `$TS` `apps/desktop/src/main/{index,startup,single-instance,session-end}.ts`; `$TS` `apps/desktop/test/{startup,startup-order,session-end}.test.ts`; App. C §I5 (the R5-08 row).
- Do: `apps/desktop/src/{main,compose,config,logging}.rs`:
  - §9.1 steps 1–7: redacting logging; original flags through `libs/cli-args`; single instance (forward argv, exit 0) unless `-multi`; personal folder (`-portable`, `-sandbox` = memory only); policies; native platform (B-2); kernel + catalog (B-1);
  - steps 8–10 with the features that exist: settings load, recovery scan, hotkey registration (watch-folders does not exist yet: log the skip);
  - step 11: tray with Show and Quit; main window titled "ShareX" with the S-SHELL-01 size rules and an empty frame (R5-09 draws its content); `-silent` = tray only;
  - step 15: first frame (steps 12–14 come in B-5 and later cards);
  - `apps/desktop/tests/startup.rs`: start-up order and single-instance cases with fakes, ported from the `$TS` tests above.
- Check (run the real app; paste each result into the handoff):
  1. `cargo run -p sharex-desktop` → a "ShareX" window and a tray icon appear; `screencapture -x target/run/first-start.png`;
  2. tray → Quit → the process exits with code 0 within 2 s;
  3. a second `cargo run -p sharex-desktop` while the first runs → the second exits 0 and the first shows its window;
  4. `cargo run -p sharex-desktop -- -silent` → tray only, no window;
  5. `cargo run -p sharex-desktop -- -sandbox` → nothing written to the personal folder (`ls -la` before and after);
  6. idle CPU ≈ 0 % after 10 s (`top -l 2 -s 5 -pid <pid>`, second sample);
  7. `cargo test -p sharex-desktop` green; `cargo xtask ci` exit 0.
- On fail: (1) start with `Platform::unsupported` to separate platform bugs from shell bugs; (2) skip the tray; (3) bisect the §9.1 order. Then BLOCKED.
- Next: B-5

#### B-5 · R5-07a · `crates/control`: drive the running app
- Goal: the e2e build of `sharex` listens on `SHAREX_CONTROL_PORT` (token `SHAREX_CONTROL_TOKEN`) and answers the App. D §2 methods; the release build has no listener (I14).
- Read first: App. D §2; `spikes/rs5-control/src/main.rs` (newline-delimited JSON over loopback TCP, `{id, method, params}`, an egui plugin with `input_hook`/`output_hook`; methods `ping`, `state.get`, `ui.inspect`, `ui.clickId`, `ui.typeText`, `ui.settle`, `ui.screenshot`) and `src/bin/client.rs`; `docs/reseach/spikes-rust/RS5-*.md`; `handoffs/R0-14.md`; architect §7.13, §9.1 step 12; `crates/platform/src/native/common/net/e2e.rs` (the existing mock-host wrapper).
- Do: port the spike into `crates/control` (auth first, 1 MiB line limit, idle limit, UI-thread bridge, method groups `auth`, `engine.*`, `state.inspect`, `ui.*`, `platform.fake.*`, `app.quit`); start it from `apps/desktop` only with cargo feature `e2e` and both variables; `apps/desktop/src/e2e_fakes.rs` with the `SHAREX_E2E_*` table (App. D §2); `docs/control-protocol.md`.
- Check: `cargo test -p sx-control --features e2e` green with the negative tests (no token → no listener; wrong token → closed; a line over 1 MiB → refused; unknown method → error, channel alive); live: `SHAREX_CONTROL_PORT=47631 SHAREX_CONTROL_TOKEN=t cargo run -p sharex-desktop --features e2e`, then `auth` + `ui.inspect` from a client returns the `main` tree; `app.quit` exits 0; a build without `--features e2e` has no listener (`lsof -iTCP:47631` empty).
- On fail: (1) compare with the spike; (2) log the bridge queue; (3) run one method at a time. Then BLOCKED.
- Next: B-6

#### B-6 · R5-07b + R5-07c · `crates/e2e-client`, `cargo xtask e2e`, E2E-REPORT
- Goal (client): the Rust mirror of `$TS` `apps/desktop/e2e/support/*`.
- Goal (runner): one command runs the suites against the e2e build and keeps `apps/desktop/tests/e2e/E2E-REPORT.md` in sync.
- Read first: App. D §3; `$TS` `apps/desktop/e2e/support/{session,harness,mock-server,pipeline,capture,editor,recording,history-fixture,settings-sweep,screens,visual,png}.ts`; App. D §4–§5; `.github/workflows/e2e.yml`; `$TS` `apps/desktop/e2e/E2E-REPORT.md`; `xtask/src/main.rs` (the `e2e` stub names R5-07).
- Do (client): write one module per `$TS` file with the same function names in snake_case; `failure.rs` saves the tree, screenshots and logs on failure; the mock server reuses `crates/test-support`.
- Do (runner): implement `cargo xtask e2e` (build with `--profile e2e --features e2e`, start one app per file with a fresh temp personal folder and a random port and token, run one file at a time, write `target/e2e/results.json`, rewrite the report columns); create `E2E-REPORT.md` with one row per `$TS` file (182), status "not ported".
- Check: `cargo test -p sx-e2e-client` green (`visual::difference_share` with the `$TS` thresholds, `png`); `cargo xtask e2e --suite harness` starts the app, connects, and writes a report row; `grep -c '^## ' apps/desktop/tests/e2e/E2E-REPORT.md` ≥ 182.
- On fail: (1) port the `$TS` helper line by line; (2) test the report rewrite as a pure function; (3) run a single suite. Then BLOCKED.
- Next: B-7

#### B-7 · R5-16a · first E2E slice (milestone M2: the app runs and passes E2E)
- Goal: `harness`, `smoke`, `app-lifecycle` and `log-file` green on macOS.
- Read first: App. D §6; `$TS` `apps/desktop/e2e/{harness,smoke,app-lifecycle,log-file}.test.ts`.
- Do: port the four files with the same test names; update their E2E-REPORT rows.
- Check: `cargo xtask e2e --suite harness --suite smoke --suite app_lifecycle --suite log_file` exits 0; then run it 20 times with 20/20 passing.
- On fail: (1) inspect `target/e2e/failures/`; (2) add the missing settle condition; (3) check the fake env vars. Then BLOCKED.
- Note: R5-16 as a card also depends on R5-13 and R5-15; this slice needs only B-5 and B-6. The rest of R5-16 is B-19.
- Next: B-8a

**Phase 2 · widen the running app (B-8a onward).** Every step below adds to the app that B-4 starts, and every
screen is checked in-process (kittest) and end to end (its E2E card).

#### B-8a · R5-05 · finish ui-kit widgets
- Goal: every widget in App. B §2 exists with logic, look, a11y and kittests.
- Read first: App. B §2; `crates/ui-kit/src/widgets/*`; `handoffs/R5-05.md`; `$TS` `packages/ui-dom/src/primitives/*.tsx`; `$TS` `packages/ui-dom/test/{primitives,hover-hint,icon-map,local-typefaces,theme}.test.tsx`.
- Do:
  - IconButton, TextField, TextArea, NumberField, Select, Checkbox, Radio, Slider, ColorInput, Capsule, Separator,
    Tabs, ListBox, Tree, Toolbar, Menu, SettingsNavigation, Dialog/WindowFrame, Tile, Card, PanelHead, StatusBar,
    EmptyBlock, Kbd, HoverHints, LabeledSwitchRow, virtual list;
  - wire `kit_tests.rs` (38 tests) into `widgets/mod.rs`;
  - implement `cargo xtask gen-theme --check`;
  - add the OFL text to `assets/fonts`.
- Check: `cargo test -p sx-ui-kit` shows the ported `$TS` case count (41) plus 38 kit tests passing; `cargo xtask gen-theme --check` exits 0.
- On fail: (1) read the kittest failure tree; (2) compare with the `$TS` primitive; (3) split the widget into logic plus look. Then BLOCKED.
- Next: B-8b

#### B-8b · R5-06b · the rest of `crates/shell`
- Goal: (on top of B-3) a viewport registry with all 69 window kinds, intents, menus from command metadata, toast area, progress, prompts, and determinism for E2E.
- Read first: architect §7.10, §9.15, A.8; `spikes/rs1-overlays/`; `$TS` `packages/ui-dom/src/windows/registry.ts`, `dialogs/*`; `$TS` `packages/ui-dom/test/dialogs.test.tsx`; screen specs S-COM-01..05 (`docs/design/screens/12-common-dialogs.md`).
- Do: extend the B-3 shell; draw S-COM-01 (message), S-COM-02 (input), S-COM-03 (output), S-COM-04 (error) and S-COM-05 (select) as shell prompts; port `dialogs.test.tsx` (15 cases).
- Check: `cargo test -p sx-shell` green; a kittest opens `main` and finds `s-com-01` after a prompt intent; idle shows no repaint over 2 s (I13), asserted with the frame counter.
- On fail: (1) separate the logic phase from the draw phase (I7); (2) check the viewport lifecycle in RS1; (3) reduce to one viewport and add the others back. Then BLOCKED.
- Next: B-9

#### B-9 · R5-09 · main window, navigation, tools flyout, tray (S-SHELL-01..04, S-NEW-05)
- Goal: the main window and tray as in `$TS`.
- Read first: `docs/design/screens/01-app-shell.md` S-SHELL-01..04; `docs/flow/19-main-window-and-tray.md`; `$TS` `packages/ui-dom/src/main-window/*`; `$TS` `packages/ui-dom/test/{main-window,menu-view-submenus,thumbnail-grid}.test.tsx` (26 cases); `$TS` `apps/desktop/test/{main-window,actions-toolbar}.test.ts`; `libs/menu-model`.
- Do: create `features/domain/main-window` and `features/domain/tray` with a `ui` feature; draw every control with ids; the thumbnail grid uses the virtual list; macOS app and Dock menus (S-NEW-05).
- Check: `cargo test -p sx-feature-main-window -p sx-feature-tray` green, with 26 ported cases plus one test per state; `cargo xtask trace --card R5-09 --verbose` shows 0 unit gaps.
- On fail: card loop retries. Then BLOCKED.
- Next: B-10

#### B-10 · R5-20 · E2E main window, tray, menus
- Goal: 11 `$TS` files / 88 cases green.
- Read first: App. D §7, the R5-20 row.
- Do: port `cov-c-toolbar`, `cov-d-empty-states`, `cov-d-main-window`, `cov-e-navigation`, `main-window`, `shell-app-windows`, `shell-main-window`, `shell-quick-windows`, `shell-toolbar-drop` (the drop-window parts wait for R7-13; mark them BLOCKED in the report), `shell-tray-menu` and `visual-shell`.
- Check: `cargo xtask e2e --suite <each file>` exits 0; the report rows are filled; `cargo xtask trace --card R5-20 --side e2e --verbose` shows no gap except the rows marked BLOCKED.
- On fail: as B-7. Then BLOCKED.
- Next: B-11

#### B-11 · R5-10 · capture feature, UI wiring (headless commands come from C-20)
- Goal: every capture kind reachable from tray, menu, hotkey and job.
- Read first: phase R5-10; `docs/design/screens/02-capture-and-recording.md`; `docs/flow/05-*`; `handoffs/R5-02.md`, `R5-03.md`; `$TS` `apps/desktop/test/{capturer,capture-targets-cache,capture-warmup}.test.ts`.
- Do: connect `features/domain/capture` (made in lane C) to the shell, tray and jobs; capture warm-up; `capture-targets-cache`.
- Check: `cargo test -p sx-feature-capture` green; `cargo xtask trace --card R5-10 --verbose` shows 0 unit gaps.
- On fail: if C-20 is not done, BLOCKED with "waits for C-20".
- Next: B-12

#### B-12 · R5-11 · region capture overlay (S-CAP-01) and annotations during capture
- Goal: an overlay per display, pre-created and parked, with the `$TS` selection, magnifier, crosshair and annotation toolbar.
- Read first: `02-capture-and-recording.md` S-CAP-01; `spikes/rs1-overlays/` plus `handoffs/R0-10.md` (latency); `$TS` `packages/ui-dom/src/capture/region-overlay/*`; `$TS` `packages/ui-dom/test/region-*.test.ts(x)` (56 cases); `libs/capture-math`; `libs/annotations`.
- Do: viewport `overlay` per display; selection logic in `capture-math`; draw using ui-kit; annotations from `libs/annotations`.
- Check: the 56 ported cases are green; `cargo xtask trace --card R5-11 --verbose` shows 0 unit gaps (17 F-RGN today); overlay latency ≤ 150 ms from hotkey to painted, measured in the handoff.
- On fail: (1) check the RS1 parked-viewport method; (2) profile with the Perf layer. Then BLOCKED. **Requires OI-B1 answered.**
- Next: B-13

#### B-13 · R5-18 · E2E capture and overlay
- Goal: 11 files / 79 cases green.
- Read first: App. D §7, the R5-18 row; `$TS` `apps/desktop/e2e/capture-kinds.test.ts` (the template in App. D §6).
- Do: port `capture-effect-presets`, `capture-flags`, `capture-kinds`, `capture-overlay`, `capture-warmup`, `capture-windows`, `overlay-lazy-annotation`, `region-capture-annotate`, `visual-capture`, `w3-int-capture` and `w3-tools-b-capture`.
- Check: `cargo xtask e2e --suite <each>` exits 0; 20/20 on `capture_overlay`.
- On fail: as B-7. Then BLOCKED.
- Next: B-14

#### B-14 · R5-12 · pipeline dialogs, toasts, sounds (S-PIPE-*, S-COM-10, S-SHELL-08)
- Goal: the after-capture, before-upload, file-exists, image-effects-choice, quick-task-menu and upload-confirm dialogs, plus toasts.
- Read first: `docs/design/screens/04-upload-and-pipeline-dialogs.md`; `$TS` `packages/ui-dom/src/{pipeline,notification}/*`; `$TS` `packages/ui-dom/test/{pipeline-dialogs,toast}.test.tsx` (20 cases); `$TS` `apps/desktop/test/toast.test.ts`; `features/domain/tasks` (the `tasks.answer` command).
- Do: `ui` modules in tasks and notifications; dialogs answer through `tasks.answer`.
- Check: the ported cases are green; `cargo xtask trace --card R5-12 --verbose` shows 0 unit gaps (11 today).
- On fail: card loop. Then BLOCKED.
- Next: B-15

#### B-15 · R5-19 · E2E pipeline, tasks, toasts
- Goal: 14 files / 120 cases green.
- Read first: App. D §7, the R5-19 row.
- Do: port `cov-c-pipeline`, `cov-d-toast-viewer`, `picture-size`, `pipeline-capture-flags`, `pipeline-dialogs`, `pipeline-flows`, `shell-toast`, `task-actions`, `task-completion`, `task-drop-remove`, `task-grid-pictures`, `task-tiles`, `task-toast-actions` and `visual-pipeline` (cases that need upload wait for B-33).
- Check: `cargo xtask e2e --suite <each>` exits 0 for the cases that do not need upload.
- On fail: as B-7. Then BLOCKED.
- Next: B-16

#### B-16 · R5-13 · application settings window (S-SET-01, S-NEW-03, S-NEW-04)
- Goal: every application settings page, the backup dialogs, the import wizard and the import report.
- Read first: `docs/design/screens/03-settings.md`; `$TS` `packages/ui-dom/src/settings/{application,kit,import-report}/*`; `$TS` `packages/ui-dom/test/{settings,backup-dialogs,import-report,import-wizard,integrations-editor}.test.tsx` (30 cases); `$TS` `apps/desktop/test/runtime-settings-host.test.ts`; `features/core/settings` (the `settings.set`, `settings.export`, `settings.import`, `settings.install.*` commands).
- Do: settings `ui`; pages contributed by features through `settings_pages()` (architect §7.10).
- Check: the ported cases are green; `cargo xtask trace --card R5-13 --verbose` shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: B-17

#### B-17 · R5-14 · task settings, workflow/hotkey settings, action editor
- Goal: the S-SET task and workflow pages.
- Read first: `03-settings.md`; `$TS` `packages/ui-dom/src/settings/{task,workflows}/*`; `$TS` `packages/ui-dom/test/{task-settings,hotkey-settings}.test.tsx` (22 cases); features workflows, hotkeys, actions.
- Do: the `ui` modules of workflows, hotkeys and actions.
- Check: the ported cases are green; `cargo xtask trace --card R5-14 --verbose` shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: B-18

#### B-18 · R5-15 · onboarding, checklist, start screen, about, debug log (S-NEW-01/02, S-SHELL-05..07)
- Goal: first run and the app windows.
- Read first: `01-app-shell.md`, `13-rebuild-only.md`; `$TS` `packages/ui-dom/src/{onboarding,app-windows}/*`; `$TS` `packages/ui-dom/test/{onboarding,checklist-page,app-windows}.test.tsx` (23 cases); features permissions and logs.
- Do: the `ui` modules of permissions and logs; the shell app windows.
- Check: the ported cases are green; `cargo xtask trace --card R5-15 --verbose` shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: B-19

#### B-19 · R5-16b · E2E lifecycle, dialogs, onboarding (the rest)
- Goal: the remaining 22 of 26 files (115 cases total) green.
- Read first: App. D §7, the R5-16 row.
- Do: port every R5-16 file not done in B-7.
- Check: `cargo xtask trace --card R5-16 --side e2e --verbose` shows 0 gaps.
- On fail: as B-7. Then BLOCKED.
- Next: B-20

#### B-20 · R5-17 · E2E hotkeys, workflows, jobs
- Goal: 7 files / 28 cases green.
- Read first: App. D §7, the R5-17 row.
- Do: port `cov-c-hotkeys`, `hotkeys-startup`, `jobs`, `settings-hotkeys`, `settings-workflows`, `w3-int-hotkeys` and `w3-mac-jobs` (the last with `#[cfg(target_os = "macos")]`).
- Check: `cargo xtask trace --card R5-17 --side e2e --verbose` shows 0 gaps.
- On fail: as B-7. Then BLOCKED.
- Next: B-21

#### B-21 · R5-21 · E2E settings windows
- Goal: 12 files / 51 cases green.
- Read first: App. D §7, the R5-21 row; `$TS` `apps/desktop/e2e/support/settings-sweep.ts`.
- Do: port the 12 files; the sweeps use `settings_sweep.rs`.
- Check: `cargo xtask trace --card R5-21 --side e2e --verbose` shows 0 gaps.
- On fail: as B-7. Then BLOCKED.
- Next: B-22

#### B-22 · R6-01 · editor viewport host (S-ED-01)
- Goal: canvas, render cache, interaction and document lifecycle on `libs/editor-core`.
- Read first: `docs/design/screens/06-image-editor.md`; `$TS` `packages/ui-dom/src/editor/{canvas,interactions,session}/*`; `$TS` `packages/ui-dom/test/{editor-canvas,editor-viewport,editor-interactions,editor-session}.test.ts(x)`; `libs/editor-core`; `handoffs/R3-16.md`.
- Do: create `features/domain/editor` with a `ui` feature.
- Check: the ported cases are green; `cargo xtask trace --card R6-01 --verbose` shows 0 unit gaps. **Requires C-21 (R3-16) DONE**; otherwise BLOCKED "waits for C-21".
- On fail: card loop. Then BLOCKED.
- Next: B-23

#### B-23 · R6-02 · editor toolbars, options, pickers (S-ED-05..08)
- Goal: toolbars, tool options, pickers (including the S-ED-06 emoji picker), context menu, toolbar customisation.
- Read first: `$TS` `packages/ui-dom/src/editor/{toolbar,options,pickers}/*`; `$TS` `packages/ui-dom/test/{editor-toolbars,editor-pickers}.test.tsx`.
- Do: the editor `ui` modules.
- Check: the ported cases are green; the trace for R6-02 shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: B-24

#### B-24 · R6-03 · image operations and effects in the editor
- Goal: operations panel and effects.
- Read first: `$TS` `packages/ui-dom/src/editor/{operations,effects}/*`; `$TS` `packages/ui-dom/test/{editor-operations,editor-operations-panel,editor-effects}.test.tsx`; `libs/effects`.
- Do: the editor `ui` modules.
- Check: the ported cases are green; the trace for R6-03 shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: B-25

#### B-25 · R6-04 · editor windows, entry points, dialogs, background panel (S-ED-02..04)
- Goal: start, new and exit dialogs; the background panel; the editor host.
- Read first: `$TS` `packages/ui-dom/src/editor/{session,background}/*`; `$TS` `packages/ui-dom/test/{editor-background-compose,editor-background-panel}.test.ts(x)`; `$TS` `apps/desktop/test/{editor-host,editor-sessions,editor-transcode,editor-window-size}.test.ts` (22 cases); `libs/beautify`.
- Do: the editor `ui` and host.
- Check: the ported cases are green; the trace for R6-04 shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: B-26

#### B-26 · R6-05 · image effects window and packager (S-FX-*)
- Goal: the effects browser, parameter editors and packager dialog.
- Read first: `docs/design/screens/07-image-effects.md`; `$TS` `packages/ui-dom/src/image-effects/*`; `$TS` `packages/ui-dom/test/image-effects-window.test.tsx`; `libs/effects` (presets, `.sxie`).
- Do: create `features/domain/effects` with `ui`.
- Check: the ported cases are green; the trace for R6-05 shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: B-27

#### B-27 · R6-06 · pin to screen and image viewer (S-PIN-*, S-VIEW-01)
- Goal: pin windows (options, startup) and the viewer.
- Read first: `$TS` `packages/ui-dom/src/{pin,image-viewer}/*`; `$TS` `packages/ui-dom/test/{pin,image-viewer}.test.tsx`; `handoffs/R2-16.md` (pin geometry not yet ported; C-23 ports it).
- Do: create `features/domain/pin` and `features/domain/viewer` with `ui`.
- Check: the ported cases are green; the trace for R6-06 shows 0 unit gaps (10 today).
- On fail: card loop; if the pin geometry is missing, BLOCKED "waits for C-23".
- Next: B-28

#### B-28 · R6-07 · E2E editor, effects, pin, viewer
- Goal: 21 files / 104 cases green.
- Read first: App. D §7, the R6-07 row; `$TS` `apps/desktop/e2e/support/editor.ts`.
- Do: port the 21 files.
- Check: `cargo xtask trace --card R6-07 --side e2e --verbose` shows 0 gaps.
- On fail: as B-7. Then BLOCKED.
- Next: B-29

#### B-29 · R7-12 · destination settings and custom uploader settings (S-DEST-01/02/06, S-CU-01/01a)
- Goal: service cards, editors, OAuth authorization window, custom uploader editor.
- Read first: `docs/design/screens/05-destinations-and-custom-uploaders.md`; `$TS` `packages/ui-dom/src/settings/{destinations,custom-uploaders}/*`; `$TS` `packages/ui-dom/test/{destination-settings,custom-uploader-settings}.test.tsx` (24 cases); the upload feature (C-7).
- Do: the upload `ui`.
- Check: the ported cases are green; the trace for R7-12 shows 0 unit gaps. **Requires C-7.**
- On fail: card loop. Then BLOCKED.
- Next: B-30

#### B-30 · R7-13 · upload windows (S-UPL-*, S-PIPE-02/03/05/06, S-SHELL-11, S-DEST-03/04/05, S-NEW-10)
- Goal: drop window, after-upload, response, option windows (email, YouTube), server trust prompt.
- Read first: `$TS` `packages/ui-dom/src/upload/*`; `$TS` `packages/ui-dom/test/{upload-windows,upload-entry-windows}.test.tsx` (23 cases); `$TS` `apps/desktop/test/uploader-prompts.test.ts`.
- Do: the upload `ui`.
- Check: the ported cases are green; the trace for R7-13 shows 0 unit gaps (12 today). **Requires C-15 (R7-05).**
- On fail: card loop. Then BLOCKED.
- Next: B-31

#### B-31 · R7-14 · history and image history windows (S-HIST-01/02)
- Goal: both windows on the existing `history` feature.
- Read first: `docs/design/screens/08-history.md`; `$TS` `packages/ui-dom/src/history/*`; `$TS` `packages/ui-dom/test/history-windows.test.tsx` (17 cases); `features/domain/history` (the `history.query`, `history.statistics`, `history.thumbnail` commands).
- Do: the history `ui`.
- Check: the ported cases are green; the trace for R7-14 shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: B-32

#### B-32 · R7-15 · watch folders and remote storage browser (S-DEST-07)
- Goal: the watch-folder settings and the remote storage browser.
- Read first: phase R7-15; `$TS` `packages/ui-dom/src/tools/remote-storage/*`; `$TS` `packages/ui-dom/test/remote-storage-browser.test.tsx`.
- Do: create `features/domain/watch-folders` and `features/domain/remote-storage`.
- Check: the ported cases are green; the trace for R7-15 shows 0 unit gaps (13 today, including F-T-31).
- On fail: card loop. Then BLOCKED.
- Next: B-33

#### B-33 · R7-16 · E2E uploads and destinations
- Goal: 18 files / 105 cases green against the mock server.
- Read first: App. D §7, the R7-16 row; `$TS` `apps/desktop/e2e/support/{mock-server,pipeline}.ts`.
- Do: port the 18 files; provider hosts are rewritten through `SHAREX_E2E_UPLOAD_SERVER`. **Requires C-32 (the R7-01 E2E rewrite hook).**
- Check: `cargo xtask trace --card R7-16 --side e2e --verbose` shows 0 gaps.
- On fail: as B-7. Then BLOCKED.
- Next: B-34

#### B-34 · R7-17 · E2E history and watch folders
- Goal: 11 files / 56 cases green.
- Read first: App. D §7, the R7-17 row; `$TS` `apps/desktop/e2e/support/history-fixture.ts`.
- Do: port the 11 files.
- Check: `cargo xtask trace --card R7-17 --side e2e --verbose` shows 0 gaps.
- On fail: as B-7. Then BLOCKED.
- Next: B-35

#### B-35 · R8-03 · recording feature wiring (the state machine comes from C-19)
- Goal: recording jobs from tray, hotkey and overlay; GIF, audio, mic and camera options.
- Read first: phase R8-03; `docs/flow/11-*`; `$TS` `apps/desktop/test/{recorder-tray,recorder-windows,recorder-windows-reuse}.test.ts`.
- Do: connect `features/domain/recording` to the overlay region and the tray.
- Check: the trace for R8-03 shows 0 unit gaps (13 today). **Requires C-19.**
- On fail: card loop. Then BLOCKED.
- Next: B-36

#### B-36 · R8-04 · recorder UI (S-REC-01..03)
- Goal: recorder bar, region border, countdown, setup bar, FFmpeg options window, FFmpeg downloader prompt (S-COM-09).
- Read first: `02-capture-and-recording.md` S-REC-*; `$TS` `packages/ui-dom/src/recording/*`; `$TS` `packages/ui-dom/test/{recorder-bar,recorder-setup,ffmpeg-options-window,ffmpeg-windows}.test.tsx` (27 cases).
- Do: the recording `ui`.
- Check: the ported cases are green; the trace for R8-04 shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: B-37

#### B-37 · R8-05 · scrolling capture (S-CAP-03/04)
- Goal: the scrolling window and region border on `libs/stitching`.
- Read first: `$TS` `packages/ui-dom/src/capture/scrolling/*`; `$TS` `packages/ui-dom/test/scrolling-capture-window.test.tsx`; `libs/stitching`.
- Do: create `features/domain/scrolling` with `ui`.
- Check: the ported cases are green; the trace for R8-05 shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: B-38

#### B-38 · R8-06 · auto capture window (S-CAP-05), finishing the card
- Goal: connect the existing headless auto-capture feature to capture and the window.
- Read first: `handoffs/R8-06.md` (the `ShotSink` impl is needed); `$TS` `packages/ui-dom/test/auto-capture-window.test.tsx`.
- Do: implement `ShotSink` over the capture feature; the window; tray hide/restore.
- Check: the ported cases are green; the trace for R8-06 shows 0 unit gaps; the STATUS row becomes done.
- On fail: card loop. Then BLOCKED.
- Next: B-39

#### B-39 · R8-07 + R8-08 · video tool windows
- Goal: video converter, thumbnailer, trimmer, player, GIF maker and GIF trimmer windows.
- Read first: `docs/design/screens/10-video-and-data-tools.md`; `$TS` `packages/ui-dom/src/tools/{video-*,gif-*}/*`; `$TS` `packages/ui-dom/test/{video-converter-window,video-thumbnailer-window,video-trim-player-windows,gif-windows}.test.tsx` (25 cases); `features/domain/tools-video`.
- Do: the tools-video `ui`. The player decode pipeline needs **OI-B2**.
- Check: the ported cases are green except the player decode cases (BLOCKED on OI-B2).
- On fail: card loop. Then BLOCKED.
- Next: B-40

#### B-40 · R8-09 · E2E recording
- Goal: 7 files / 43 cases green with `fixtures/fake-ffmpeg`.
- Read first: App. D §7, the R8-09 row; `$TS` `apps/desktop/e2e/support/recording.ts`.
- Do: port the 7 files.
- Check: `cargo xtask trace --card R8-09 --side e2e --verbose` shows 0 gaps.
- On fail: as B-7. Then BLOCKED.
- Next: B-41

#### B-41 · R8-10 · E2E scrolling, auto capture, video tools
- Goal: 13 files / 55 cases green.
- Read first: App. D §7, the R8-10 row.
- Do: port the 13 files.
- Check: `cargo xtask trace --card R8-10 --side e2e --verbose` shows 0 gaps.
- On fail: as B-7. Then BLOCKED.
- Next: B-42

#### B-42 · R9-01 · OCR windows
- Goal: the OCR window and OCR packs (engines per ADR 0014).
- Read first: phase R9-01; ADR 0014; `handoffs/R0-15.md`; `$TS` `packages/ui-dom/src/tools/ocr/*`; `$TS` `packages/ui-dom/test/ocr-window.test.tsx`; `$TS` `apps/desktop/test/{ocr-host,tesseract-ocr}.test.ts`.
- Do: the OCR commands and `ui` in `features/domain/tools-data`.
- Check: the ported cases are green; the trace for R9-01 shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: B-43

#### B-43 · R9-02 · background remover and analyze image windows
- Goal: the windows over the headless parts from C-29.
- Read first: `$TS` `packages/ui-dom/test/{analyze-image-windows,background-remover-window}.test.tsx` (14 cases); `$TS` `apps/desktop/test/{analyze-host,background-removal}.test.ts`.
- Do: the tools-image `ui`.
- Check: the ported cases are green; the trace for R9-02 shows 0 unit gaps. **Requires C-29.**
- On fail: card loop. Then BLOCKED.
- Next: B-44

#### B-44 · R9-03 · colour pickers, ruler, mouse highlighter (S-CAP-02, S-COM-06)
- Goal: the screen colour picker overlay, the colour picker, the ruler and the mouse highlighter.
- Read first: `$TS` `packages/ui-dom/src/tools/{color-picker,ruler,mouse-highlighter}/*`; `$TS` `packages/ui-dom/test/{color-picker-windows,ruler-window,mouse-highlighter-windows}.test.tsx` (28 cases); `$TS` `apps/desktop/test/mouse-highlighter-host.test.ts`.
- Do: create `features/domain/tools-screen` with `ui`.
- Check: the ported cases are green; the trace for R9-03 shows 0 unit gaps (including F-T-04).
- On fail: card loop. Then BLOCKED.
- Next: B-45

#### B-45 · R9-04 · QR, hash checker, metadata viewer, directory indexer windows
- Goal: four tool windows over `libs/tools-data` and `libs/metadata`.
- Read first: `$TS` `packages/ui-dom/test/{qr-code-window,hash-checker-window,metadata-window,directory-indexer-window}.test.tsx` (26 cases).
- Do: the tools-data `ui`.
- Check: the ported cases are green; the trace for R9-04 shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: B-46

#### B-46 · R9-05 · image tools windows
- Goal: combiner, splitter, resizer, converter, watermark, thumbnailer, comparer and icon converter.
- Read first: `docs/design/screens/09-image-tools.md`; `$TS` `packages/ui-dom/src/tools/image-tools/*`; `$TS` `packages/ui-dom/test/image-tool-windows.test.tsx` (12 cases); `libs/tools-image`.
- Do: the tools-image `ui`.
- Check: the ported cases are green; the trace for R9-05 shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: B-47

#### B-47 · R9-06 · window tools, clipboard viewer, monitor test, network monitor
- Goal: borderless window, inspect window, clipboard viewer, monitor test and network monitor.
- Read first: `docs/design/screens/11-system-tools.md`; `$TS` `packages/ui-dom/test/{window-tools-windows,clipboard-monitor-windows,network-monitor-window}.test.tsx` (19 cases); `$TS` `apps/desktop/test/frozen-tool-windows.test.ts`.
- Do: the tools-screen `ui`.
- Check: the ported cases are green; the trace for R9-06 shows 0 unit gaps (including F-T-24/25/28).
- On fail: card loop. Then BLOCKED.
- Next: B-48

#### B-48 · R9-07 · actions toolbar, quick task menu editor, print (S-SHELL-09/10, S-COM-07/07a)
- Goal: the toolbar and its editor, the quick task editor, print options and preview.
- Read first: `$TS` `packages/ui-dom/src/{actions-toolbar,print}/*`; `$TS` `packages/ui-dom/test/{actions-toolbar-windows,print-windows}.test.tsx` (15 cases); `$TS` `apps/desktop/test/{actions-toolbar,printer}.test.ts`.
- Do: create `features/domain/actions-toolbar` and `features/domain/print` with `ui`.
- Check: the ported cases are green; the trace for R9-07 shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: B-49

#### B-49 · R9-13 · E2E tool windows
- Goal: 23 files / 144 cases green.
- Read first: App. D §7, the R9-13 row.
- Do: port the 23 files (`w3-mac-*` with `cfg(target_os = "macos")`).
- Check: `cargo xtask trace --card R9-13 --side e2e --verbose` shows 0 gaps.
- On fail: as B-7. Then BLOCKED.
- Next: B-50

#### B-50 · R9-10 · command-line parity
- Goal: every `$TS` CLI command and every original desktop flag.
- Read first: architect §7.14; `$TS` `apps/cli/src/commands/*.ts`; `$TS` `apps/cli/test/*` (52 cases); `libs/cli-args`.
- Do: complete `apps/cli`; desktop flags forward to the running instance.
- Check: `cargo xtask port-count --card R9-10` equals the `$TS` count; `cargo test -p sharex-cli -p sharex-desktop` green.
- On fail: card loop. Then BLOCKED.
- Next: B-51

#### B-51 · R9-14 · E2E OS integration, CLI, updates, translations, themes
- Goal: 8 files / 31 cases green.
- Read first: App. D §7, the R9-14 row.
- Do: port the 8 files. **Requires C-26/27/28 (R9-08, R9-09, R9-11 headless).**
- Check: `cargo xtask trace --card R9-14 --side e2e --verbose` shows 0 gaps.
- On fail: as B-7. Then BLOCKED.
- Next: B-52

#### B-52 · R9-15 prep · visual comparison sheet
- Goal: a side-by-side page of each Rust baseline and its `$TS` baseline, ready for the owner's review.
- Read first: `$TS` `apps/desktop/e2e/visual/mac/` (348 PNG); `apps/desktop/tests/e2e/visual/macos/`.
- Do: `cargo xtask visual-report` (new) writes `target/visual-report/index.html` with both images, the diff share and the S-id for every pair.
- Check: the page lists ≥ 1 row per in-scope S-id that has a `$TS` baseline.
- On fail: list the missing pairs in the handoff. Then BLOCKED. **The sign-off is human (OI-B3).**
- Next: B-53

#### B-53 · R9-16 · performance and soak vs `$TS`
- Goal: the `$TS` `apps/desktop/bench/*` measurements ported and run on macOS.
- Read first: App. E §P; `$TS` `apps/desktop/bench/*`; `docs/reseach/spikes-rust/RS8-baseline.md`.
- Do: port `session`, `capture`, `recording`, `soak` (with `soak-stats` as pure functions plus tests) and `long-idle`; drop `dev-load-diag` with a reason.
- Check: the handoff table shows each budget with the measured value; the overlay is ≤ 150 ms; idle CPU is ≈ 0 %.
- On fail: profile with the Perf layer; open an issue per missed budget. Then BLOCKED.
- Next: DONE

### Lane C · Headless: composition tests, uploads, benchmarks, process streaming, library tails, fuzz, oracle

#### C-1 · R4-13a · full-composition robustness
- Goal: the whole headless app survives junk from every origin.
- Read first: App. C §I2; `crates/kernel/src/testing/robustness.rs`. **Requires B-1 (R4-12, `features/catalog`) DONE**; otherwise BLOCKED "waits for B-1" and go to C-5.
- Do: write `features/catalog/tests/robustness.rs`.
- Check: `cargo test -p sx-catalog --test robustness` is green with 0 violations.
- On fail: each violation is a feature bug; fix it in that feature with a regression test (at most 3 rounds per feature). Then BLOCKED.
- Next: C-2

#### C-2 · R4-13b · cross-feature flow tests
- Goal: close the headless FS ids (FS-01, FS-06, FS-16, FS-17, the hotkey → workflow → jobs → tasks chain, recovery → tasks).
- Read first: App. C §I3; `docs/flow/{01,06,16,17}-*.md`; `cargo xtask trace --verbose | grep FS-`; the command ids in `features/*/*/src/**` (`tasks.start_image`, `settings.set`, `history.record`, `history.query`, `workflows.trigger`, `hotkeys.press`, `recovery.scan`, `recovery.restore`).
- Do: write `features/catalog/tests/flows/{fs01_settings_lifecycle,fs06_after_capture,fs16_notifications,fs17_history,hotkeys_workflows_jobs,recovery_tasks}.rs`.
- Check: `cargo xtask trace --verbose | grep -cE 'FS-(01|06|16|17)-'` is lower than before by the number of ids covered; every new test is green.
- On fail: when an observation is missing from a fake, add it to the fake with its own test (App. C §I3 note). Then BLOCKED.
- Next: C-3

#### C-3 · R4-13c · restart round trips
- Goal: persistent state survives a restart on the same fake disk.
- Read first: App. C §I4; `$TS` `apps/desktop/e2e/{settings-lifecycle,history-append,overlay-crash-recovery}.test.ts` (the logic half).
- Do: write `features/catalog/tests/restart.rs` with 3 tests and a `persistent(json)` helper.
- Check: 3 tests green; the mutation (skip the debounced write) turns one red.
- On fail: card loop. Then BLOCKED.
- Next: C-4

#### C-4 · R4-13d · port the `$TS` composition tests
- Goal: the `$TS` `apps/desktop/test/{event-routing,intents,intent-handlers,shell-jobs,tool-jobs,pipeline-steps,default-actions,desktop-capabilities,ipc-symbols}.test.ts` (35 cases), `packages/core/test/stores/stores-wiring.test.ts` and `services/hotkey-workflow-services.test.ts`.
- Read first: those `$TS` files; App. C §I5.
- Do: port them into `features/catalog/tests/`; drop Electron-only cases with a reason in the handoff.
- Check: `cargo xtask port-count --card R4-13` equals the `$TS` count minus the listed drops; STATUS R4-13 becomes done.
- On fail: card loop. Then BLOCKED.
- Next: C-5

#### C-5 · R2-08 · Requester and exchange fixtures
- Goal: the `$TS` Requester ported, plus a loader for `fixtures/http/`.
- Read first: `handoffs/R2-08.md`; App. C §I6; `crates/platform/src/fake/net.rs`; `$TS` `packages/core/src/features/uploaders/request.ts`; `$TS` `packages/core/test/uploaders/{framework.test.ts,destinations/helpers.ts}`.
- Do:
  - port the Requester into `libs/uploaders/src/request.rs`;
  - add `crates/test-support/src/http.rs` (`exchanges(dest)`);
  - add AES for MEGA, and the OAuth registrations table.
- Check: the `$TS` request-helper cases are green; `cargo test -p sx-test-support http` is green; STATUS R2-08 becomes done.
- On fail: card loop. Then BLOCKED.
- Next: C-6

#### C-6 · R7-02 tail · framework request, stream and progress cases
- Goal: close the 11 F-UP unit gaps owned by R7-02.
- Read first: `handoffs/R7-02.md`; `cargo xtask trace --card R7-02 --verbose`.
- Do: port the remaining `$TS` framework cases on the C-5 Requester.
- Check: the trace for R7-02 shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: C-7

#### C-7 · R7-04 · `upload` feature A: uploader config, accounts, OAuth flavours
- Goal: create `features/domain/upload` (headless), with accounts and OAuth on fakes.
- Read first: phase R7-04; `docs/adr/0015-*` (draft from A-9); `$TS` `packages/core/src/features/oauth/*` and its tests; `handoffs/R4-02.md` (secret split).
- Do: the commands, slices and OAuth flows (loopback through a fake listener); secrets only in `SecureStore` (I18).
- Check: the trace for R7-04 shows 0 unit gaps (17 today); robustness for the feature is green.
- On fail: card loop. Then BLOCKED.
- Next: C-8

#### C-8 · R7-06 · image hosts (F-DST-001..006)
- Goal: 6 destinations, with exchanges.
- Read first: App. E §U2; `$TS` `packages/core/src/features/uploaders/destinations/{imgur,image-hosts,immich,api-keys,oauth1-hosts}.ts` and `packages/core/test/uploaders/destinations/` (find the exact paths with `git ls-tree -r --name-only 6f1119d1 packages/core | grep destinations`).
- Do: one module per `$TS` file; fixtures under `fixtures/http/<dest>/`.
- Check: `cargo xtask trace --verbose | grep -cE 'F-DST-00[1-6] '` prints `0`.
- On fail: card loop. Then BLOCKED.
- Next: C-9

#### C-9 · R7-07 · text hosts (F-DST-009..018)
- Goal: 10 destinations.
- Read first: `$TS` `…/destinations/{text-hosts,gist,pastebin-syntax,private-bin}.ts` and their tests.
- Do: as C-8.
- Check: none of F-DST-009..018 is open in the trace.
- On fail: card loop. Then BLOCKED.
- Next: C-10

#### C-10 · R7-08 · cloud A (F-DST-021, 023, 024, 026)
- Goal: Dropbox, OneDrive, Google Drive, Box.
- Read first: `$TS` `…/destinations/{dropbox,onedrive,google-drive,box}.ts` and their tests.
- Do: as C-8.
- Check: the 4 ids are closed in the trace.
- On fail: card loop. Then BLOCKED.
- Next: C-11

#### C-11 · R7-09 · cloud B (F-DST-028..031)
- Goal: S3 and compatibles, GCS, Azure, B2 (SigV4 is already in `libs/http-codec`).
- Read first: `$TS` `…/destinations/{amazon-s3,google-cloud-storage,azure-storage,backblaze-b2}.ts` and their tests.
- Do: as C-8.
- Check: the 4 ids are closed.
- On fail: card loop. Then BLOCKED.
- Next: C-12

#### C-12 · R7-10 · file hosts (F-DST-025, 027, 032..047)
- Goal: 18 destinations, including MEGA (AES from C-5).
- Read first: `$TS` `…/destinations/{file-hosts,account-hosts,owncloud,seafile,plik,streamable,mega,base58,xml}.ts` and their tests.
- Do: as C-8.
- Check: the 18 ids are closed.
- On fail: card loop. Then BLOCKED.
- Next: C-13

#### C-13 · R7-11 · FTP, email, shared folder, YouTube, shorteners, sharing (F-DST-022, 048..050, 052..064, 066..077)
- Goal: 29 destinations, plus F-UP-17 and F-UP-18.
- Read first: phase R7-11; the matching `$TS` destination files; `handoffs/R7-01.md` (the FTP/SFTP/SMTP clients are not native yet: use fakes of the platform traits).
- Do: as C-8. FTP, SFTP and SMTP are tested against a platform-trait fake; the real servers come in C-32.
- Check: the 29 ids are closed; the trace for R7-11 shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: C-14

#### C-14 · R7-03 tail · custom uploader
- Goal: close the F-CU gaps and F-DST-007/019/051/065/078; mutation of `is_secret_name`.
- Read first: `handoffs/R7-03.md`; `libs/sxcu`.
- Do: port the remaining cases (the fuzz target comes in C-30).
- Check: the trace for R7-03 shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: C-15

#### C-15 · R7-05 · `tasks` D: upload step and after-upload tasks (closes R4-08)
- Goal: uploads inside the task pipeline; after-upload tasks; upload-then-delete (I17).
- Read first: phase R7-05; `handoffs/R4-08.md`; `features/domain/tasks/src/**` (`tasks.delete_file_after`, `tasks.persist_first`); `cargo xtask trace --card R7-05 --verbose` (29 ids).
- Do: the upload step on the `upload` feature; F-DST-008 and 020.
- Check: the trace for R7-05 shows 0 unit gaps; the R4-08 upload-then-delete test is green; STATUS R4-08 becomes done.
- On fail: card loop. Then BLOCKED.
- Next: C-16

#### C-16 · R3-18 · benchmarks and budgets
- Goal: the criterion benches from App. E §B1, and `cargo xtask budget`.
- Read first: App. E §B; `$TS` `packages/canvaskit/bench/{baseline.json,editor.bench.ts,effects.bench.ts,encode.bench.ts,support.ts}`.
- Do:
  - port the input generators to `crates/test-support/src/bench.rs`;
  - add benches in `libs/{codecs,effects,annotations}/benches/`;
  - add `xtask/budgets/imaging.toml` with `ts_ms` from `baseline.json`;
  - implement `cargo xtask budget [--update]`;
  - add a nightly bench job.
- Check: `cargo xtask budget` exits 0; the handoff table lists every bench with its Rust and `$TS` values.
- On fail: a bench over 2× `$TS`: profile and optimise (3 tries), then AI MUST ASK. Then BLOCKED.
- Next: C-17

#### C-17 · R1-11 tail · `Process::next_line` and the remaining fake contract suites
- Goal: read process output while it runs.
- Read first: App. C §I7; `crates/platform/src/process.rs`; `crates/platform/src/native/shell/process.rs` (native runner); `handoffs/R1-11.md`; `fixtures/fake-ffmpeg`.
- Do: the trait method, the fake, the macOS native (reader threads), `contract/process.rs`, and the suites for the remaining fakes listed in the R1-11 handoff.
- Check: `cargo test -p sx-platform --features fake` is green; `cargo test -p sx-platform --features native-tests process` is green on macOS; the R1-11 STATUS note is updated.
- On fail: card loop. Then BLOCKED.
- Next: C-18

#### C-18 · R8-01 + R8-07 + R8-08 · live progress and stop
- Goal: FFmpeg progress before exit; stop and kill mid-run.
- Read first: `handoffs/R8-01.md`, `R8-07.md`, `R8-08.md`; `features/domain/{recording,tools-video}`.
- Do: switch those features from `wait` to `next_line`; stop uses `write_stdin(b"q")`, then `kill_tree`.
- Check: a converter test sees `[25, 50, 100]` before exit with fake-ffmpeg; the stop test ends the run within 2 s.
- On fail: card loop. Then BLOCKED.
- Next: C-19

#### C-19 · R8-03 headless · recorder state machine
- Goal: the `recording` feature commands and states for screen, GIF, audio, mic and camera on fakes.
- Read first: phase R8-03; `libs/recording-model`; `$TS` `packages/core/src/features/recording/*` and its tests; `cargo xtask trace --card R8-03 --verbose` (13 ids).
- Do: the commands and state machine; the region comes from a parameter (the overlay is B-35).
- Check: the trace for R8-03 shows 0 unit gaps for the ids that do not need a window.
- On fail: card loop. Then BLOCKED.
- Next: C-20

#### C-20 · R5-10 headless · `capture` feature commands
- Goal: create `features/domain/capture` with every capture kind on the fake capturer and fake windows.
- Read first: phase R5-10; `docs/flow/05-*`; `libs/capture-math`; `crates/platform/src/fake/capture.rs`; `$TS` `packages/core/src/features/capture/*` and its tests; `cargo xtask trace --card R5-10 --verbose` (19 ids).
- Do: the commands; dispatch `tasks.start_image` with the shot.
- Check: the trace for R5-10 shows 0 unit gaps for the non-UI ids; add the feature to `features/catalog`; catalog robustness is green.
- On fail: card loop. Then BLOCKED.
- Next: C-21

#### C-21 · R3-16 · finish `libs/editor-core`
- Goal: tool state machine, tool options (14 `$TS` cases), image operations, `EditorCore` (49 cases), effect-browser grouping, F-ED-29.
- Read first: `handoffs/R3-16.md`; `$TS` `packages/core/src/features/editor/*` and `packages/core/test/editor/*`.
- Do: port the missing parts.
- Check: the trace for R3-16 shows 0 unit gaps; `cargo xtask port-count --card R3-16` equals the `$TS` count; STATUS R3-16 becomes done.
- On fail: card loop. Then BLOCKED.
- Next: C-22

#### C-22 · R3-11 + R3-12 · close the filter batches
- Goal: the batch 4/5 golden replays pass, or the 3 differences are formally accepted.
- Read first: `handoffs/R3-11.md`, `R3-12.md` (written by A-7); `libs/effects/tests/*`; `fixtures/oracle/effects/`.
- Do: debug `stained_glass_border`, `starfield_border` and `windows11_window(max)` against the `$TS` code (`git show 6f1119d1:packages/core/src/features/image-effects/...`); fix the Rust code.
- Check: `cargo test -p sx-effects -- --ignored every_effect_matches_the_oracle_goldens` passes, and the `#[ignore]` is removed.
- On fail: after 3 tries, AI MUST ASK (OI-C1) whether to accept a recorded difference. Then BLOCKED.
- Next: C-23

#### C-23 · R2-16 tails · capture-math and recording-model gaps
- Goal: port `recording/options-model`, `setup-bar`, `windows`, `mac-screen`, `recorder-tray`, `backend`, the pin geometry (`pin/*`) and `capture/with-cursor`.
- Read first: `handoffs/R2-16.md`; those `$TS` modules (find them with `git ls-tree -r --name-only 6f1119d1 packages/core/src | grep -E 'recording/|pin/|with-cursor'`).
- Do: port them with their tests.
- Check: the trace for R2-16 shows 0 unit gaps (10 FS-05 ids today); STATUS R2-16 becomes done.
- On fail: card loop. Then BLOCKED.
- Next: C-24

#### C-24 · R2-02 + R2-03 + R2-04 · typed config and the FS-01 gaps
- Goal: typed serde structs over the schema; the `ImageEffectPreset` default; `parse_reg_query`; runtime-apply; the 8 R2-04 gaps.
- Read first: `handoffs/R2-02.md`, `R2-03.md`, `R2-04.md`; `libs/config`; `fixtures/settings/`; ADR 0005 (contract codec: typed structs + `extra` + `KnownOrRaw<T>`).
- Do: port them; round trips over `fixtures/settings/`.
- Check: the traces for R2-02, R2-03 and R2-04 show 0 unit gaps; round-trip tests are green (original exports from D-13 are NOT VERIFIED until then).
- On fail: card loop. Then BLOCKED.
- Next: C-25

#### C-25 · R2-05 · screenshot-folder functions
- Goal: close R2-05.
- Read first: `handoffs/R2-05.md`; `$TS` naming folder tests.
- Do: port them.
- Check: `cargo xtask port-count --card R2-05` equals the `$TS` count; STATUS R2-05 becomes done.
- On fail: card loop. Then BLOCKED.
- Next: C-26

#### C-26 · R9-08 · translations and theme options (headless)
- Goal: `cargo xtask i18n-import` from the original `.resx` files and the `$TS` English catalog, plus theme options.
- Read first: phase R9-08; ADR 0012; `xtask/src/i18n.rs`; `$TS` `packages/i18n/src/*`; the `.resx` files at `git grep -l resx 6f1119d1 -- docs/reseach/shareX_old`.
- Do: implement the importer; generate the `.ftl` files; add theme options in `features/core/appearance`.
- Check: `cargo xtask i18n` is green; the import is reproducible (two runs give identical output); the trace for R9-08 shows 0 unit gaps.
- On fail: card loop. Then BLOCKED.
- Next: C-27

#### C-27 · R9-09 headless · OS integration commands and the native-messaging host
- Goal: create `features/domain/integration` and `apps/native-host` on `libs/native-message`.
- Read first: phase R9-09; `libs/native-message`; `$TS` `apps/desktop/src/native-messaging-host/*`; `$TS` `apps/desktop/test/{os-integration,native-messaging-host,native-host-binary}.test.ts` (12 cases).
- Do: the commands on fakes; the host binary.
- Check: the trace for R9-09 shows 0 unit gaps for the non-UI ids (12 today); the ported cases are green.
- On fail: card loop. Then BLOCKED.
- Next: C-28

#### C-28 · R9-11 headless · update checker
- Goal: the update check on fake HTTP, on the existing `update` feature.
- Read first: phase R9-11; `features/domain/update`; `$TS` `apps/desktop/test/{updater,update-host}.test.ts`.
- Do: port them (installers and packaging are lane D).
- Check: the trace for R9-11 shows 0 unit gaps for the non-packaging ids.
- On fail: card loop. Then BLOCKED.
- Next: C-29

#### C-29 · R9-02 headless · background remover and analyze image
- Goal: ONNX background removal (ADR 0014, RS6) and AI providers on fake HTTP.
- Read first: phase R9-02; `handoffs/R0-15.md`; `crates/platform/src/ml.rs`; `$TS` `apps/desktop/test/{analyze-host,background-removal}.test.ts`.
- Do: create `features/domain/tools-image` with the commands.
- Check: the ported cases are green; the trace for R9-02 shows 0 unit gaps for the non-UI ids.
- On fail: card loop. Then BLOCKED.
- Next: C-30

#### C-30 · Fuzz crate
- Goal: 6 fuzz targets (App. E §F).
- Read first: App. E §F; `.github/workflows/fuzz.yml`.
- Do: create `fuzz/` (its own workspace) with targets `zip_safe`, `sxcu`, `config_decode`, `sharex_json`, `history_format` and `native_message`; seed corpora from `fixtures/`.
- Check: `cargo +nightly fuzz run <t> -- -runs=100000 -rss_limit_mb=256 -timeout=1` is clean for each target; every crash found becomes a regression test.
- On fail: if nightly or cargo-fuzz is not installed, record the exact install command as NOT VERIFIED and continue.
- Next: C-31

#### C-31 · R0-09 · remaining oracle corpora (needs Node 22 + pnpm)
- Goal: annotations, beautifier, pipeline-plans, settings, upload-shapes and metadata corpora, each with a replay test.
- Read first: `handoffs/R0-09.md` (generator branch `oracle/export`, `0e6b80d1`, `packages/core/test/oracle-export.test.ts`); `fixtures/oracle/MANIFEST.md`; App. C §I8.
- Do:
  - on a `$TS` worktree of `oracle/export`, add one exporter per corpus;
  - run `npx vitest run test/oracle-export.test.ts`;
  - copy the output, with hashes, into `fixtures/oracle/`;
  - write the replay test in each consumer lib.
- Check: `cargo xtask fixtures --check-oracle` exits 0; each replay test is green or its differences are listed.
- On fail: if Node is not available, BLOCKED with the exact commands (this step needs a local-any machine with Node).
- Next: C-32

#### C-32 · R7-01 any-machine parts · FTP/FTPS, SFTP, SMTP, OAuth loopback, NetworkStats, E2E rewrite hook
- Goal: the native network clients that do not depend on the OS. The rewrite hook is needed by B-33.
- Read first: `handoffs/R7-01.md`; ADR 0007; `docs/adr/0017-*` (lane A draft); architect A.9 (`crates/test-support/src/servers/` for the test servers).
- Do: the clients over the chosen crates (register + deny); local test servers in `crates/test-support/src/servers/`; the `SHAREX_E2E_UPLOAD_SERVER` host rewrite.
- Check: `cargo test -p sx-platform --features native-tests net` is green against the local servers; the trace for R7-01 shows 0 unit gaps (10 today).
- On fail: card loop. Then BLOCKED.
- Next: DONE

### Lane D · OS: Windows and Linux backends, original-ShareX exports, 3-OS runs

#### D-1 · R0-01 · build and test on Windows and Linux
- Goal: the workspace builds and tests on both OSes.
- Read first: `handoffs/R0-01.md`.
- Do: `cargo build --workspace && cargo test --workspace && cargo xtask orig-check` on each OS.
- Check: exit 0 on both; the outputs are in the handoff.
- On fail: fix path separators and line endings (`.gitattributes`) and the Linux system packages (see `e2e.yml`). Then BLOCKED.
- Next: D-2

#### D-2 · R0-07 · GitHub Actions on 3 OSes
- Goal: `ci.yml`, `native.yml` and `fuzz.yml` green on GitHub.
- Read first: `.github/workflows/*`; `handoffs/R0-07.md`. **Requires OI-D1.**
- Do: push; collect the run links; fix the failures.
- Check: the links of green runs are in the handoff.
- On fail: read the job log; fix; at most 3 pushes. Then BLOCKED.
- Next: D-3

#### D-3 · Spike legs R0-10, R0-12, R0-13, R0-14, R0-15, R0-16, R0-17
- Goal: each spike's Windows and Linux numbers.
- Read first: each handoff and `docs/reseach/spikes-rust/RS<n>-*.md`.
- Do: run `spikes/rs1-overlays`, `rs3-shell-os`, `rs4-text`, `rs5-control` (headless with `xvfb-run -a` on Linux), `rs6-ocr-ml` (Windows), `rs7-net` and `rs8-baseline` (Windows) as each handoff describes.
- Check: each RS report has a row per OS; ADRs 0004, 0007, 0008, 0013 and 0014 updated.
- On fail: record the failure as a finding in the RS report (a spike's result can be "does not work"). Then continue.
- Next: D-4

#### D-4 · R5-01 · native A on Windows and Linux
- Goal: files, paths, launcher, processes (including `next_line` from C-17), sound, single instance, policies, dialogs, history DB.
- Read first: `handoffs/R5-01.md`; `crates/platform/src/native/{shell,common}`; `$TS` `apps/desktop/src/main/adapters/*`.
- Do: the backends; run the suites.
- Check: `cargo test -p sx-platform --features native-tests` green on both OSes.
- On fail: card loop (§9.0). Then BLOCKED.
- Next: D-5

#### D-5 · R5-02 · displays and capture on Windows
- Goal: DXGI/GDI capture, displays, cursor, wallpaper.
- Read first: `handoffs/R5-02.md`; ADR 0008; `$TS` `apps/desktop/test/{native-display-grabber,capturer,wallpaper-reader}.test.ts`.
- Do: the backend.
- Check: the capture suites are green on Windows, including mixed DPI if available.
- On fail: card loop. Then BLOCKED.
- Next: D-6

#### D-6 · R5-02 · displays and capture on Linux X11
- Goal: X11 capture.
- Read first: as D-5.
- Do: the backend.
- Check: the capture suites are green under X11 and `xvfb-run -a`.
- On fail: card loop. Then BLOCKED.
- Next: D-7

#### D-7 · R5-02 · Wayland portal capture
- Goal: capture through xdg-desktop-portal.
- Read first: ADR 0008; `handoffs/R0-10.md` (the Wayland notes).
- Do: the backend.
- Check: the capture suites are green in a real Wayland session (the grant is manual; record it).
- On fail: card loop. Then BLOCKED.
- Next: D-8

#### D-8 · R5-03 · windows, input, permissions, clipboard on Windows and Linux
- Goal: native C.
- Read first: `handoffs/R5-03.md`; `$TS` `apps/desktop/test/{clipboard,input-synthesizer,permission-inspector,windows-helper-script}.test.ts`.
- Do: the backends.
- Check: the suites are green on both OSes.
- On fail: card loop. Then BLOCKED.
- Next: D-9

#### D-9 · R5-04 · hotkeys, tray, secure store on Windows and Linux
- Goal: native D (Windows message pump and Credential Manager; Linux tray and Secret Service).
- Read first: `handoffs/R5-04.md`; ADR 0010; `$TS` `apps/desktop/test/{hotkeys,tray,dpapi-decryptor}.test.ts`.
- Do: the backends.
- Check: the suites are green on both OSes; a real hotkey press reaches the sink in the desktop app (manual, recorded).
- On fail: card loop. Then BLOCKED.
- Next: D-10

#### D-10 · R7-01 · trust store and proxy on each OS
- Goal: TLS with the OS trust store, and an HTTP/SOCKS proxy.
- Read first: `handoffs/R7-01.md`.
- Do: run `cargo test -p sx-platform --features native-tests -- --ignored net` on each OS, behind a proxy.
- Check: green on all 3 OSes; the outputs are in the handoff.
- On fail: card loop. Then BLOCKED.
- Next: D-11

#### D-11 · R8-02 · media devices and system audio
- Goal: real device listing replaces the hand-written fixtures.
- Read first: `handoffs/R8-02.md`.
- Do: on Windows, `ffmpeg -hide_banner -list_devices true -f dshow -i dummy`; on Linux, `pactl list short sources` and `ls /dev/video*`. Save the outputs as fixtures; feed them to the parser tests; system audio per OS.
- Check: the parser tests are green on the real outputs; native audio suites are green.
- On fail: card loop. Then BLOCKED.
- Next: D-12

#### D-12 · R3-13 · `$ORIG` goldens for legacy effects (Windows)
- Goal: pixel parity of the 51 legacy effects.
- Read first: `handoffs/R3-13.md`; `fixtures/golden/MANIFEST.md`. **Requires OI-D2.**
- Do: export with original ShareX 21; add to `fixtures/golden/`; run the replay.
- Check: the replay test passes, or lists each difference; STATUS R3-13 is updated.
- On fail: record the differences; AI MUST ASK about acceptance. Then BLOCKED.
- Next: D-13

#### D-13 · R0-08 · original ShareX exports (Windows)
- Goal: real `ApplicationConfig.json`, `UploadersConfig.json`, `HotkeysConfig.json`, `History.json`, `.sxb` and `.sxie` as fixtures.
- Read first: `handoffs/R0-08.md`; `fixtures/MANIFEST.md`. **Requires OI-D2.**
- Do: export from a clean install with a few settings changed; strip secrets; add MANIFEST rows.
- Check: `cargo xtask fixtures --check` exits 0; the lane C round-trip tests pass on them.
- On fail: card loop. Then BLOCKED.
- Next: D-14

#### D-14 · R9-11 · installers and packaging
- Goal: MSI or MSIX on Windows, DMG on macOS, AppImage/deb on Linux; packaging tests.
- Read first: phase R9-11; `$TS` `apps/desktop/test/{packaging,verify-mac-signature}.test.ts`; `.github/workflows/release.yml`.
- Do: the build scripts; packaging tests (signing is R9-12, human).
- Check: `release.yml` produces the 3 artifacts in a dry run.
- On fail: card loop. Then BLOCKED.
- Next: D-15

#### D-15 · 3-OS E2E runs
- Goal: every E2E suite that is green on macOS (lane B) also runs on Windows and Linux.
- Read first: `apps/desktop/tests/e2e/E2E-REPORT.md`; App. D §8 rule 9.
- Do: `cargo xtask e2e` on each OS; fix OS-specific failures in the backends.
- Check: the E2E-REPORT Windows and Linux columns show `pass` for every suite that passes on macOS.
- On fail: card loop. Then BLOCKED.
- Next: DONE (repeat D-15 each time lane B finishes an E2E card)

## 10. OPEN ISSUES (AI asks, never guesses)

| Id | Question | Blocks step | Answer |
|----|----------|-------------|--------|
| OI-A1 | Accept ADRs 0001, 0002, 0003, 0005 (Proposed since R0-02)? | none (R0-02 stays partial) |  |
| OI-A2 | Accept or change the Proposed drafts 0010, 0015, 0017 after A-9? | none here; R7-01, R7-04 (lane C) |  |
| OI-B1 | Mixed-DPI layout: keep the Rust physical layout (origin = points × primary scale) from the R5-02 handoff, or match `$TS` per-display `scaleDipRect`? | B-12 | ANSWERED 2026-11-28: follow the `$TS` Electron approach (per-display `scaleDipRect`) |
| OI-B2 | Video player decode pipeline (R8-08 handoff "needs ADR and a decoder"): which decoder (FFmpeg CLI frames as in the recorder, or a library)? | B-39 (player cases) |  |
| OI-B3 | Who signs off the visual parity review (R9-15), and is "same structure, ≤ 0.2 % diff on unchanged areas" the bar? | B-52 |  |
| OI-C1 | If `stained_glass_border`, `starfield_border` or `windows11_window(max)` still differ from the `$TS` goldens after 3 fix attempts, may they be recorded as accepted differences? | C-22 |  |
| OI-C2 | Are there test accounts or credentials for live destination checks (OAuth apps per R7-04 "human (app registrations)")? Without them, live checks stay NOT VERIFIED | none (live checks only) |  |
| OI-C3 | Is lossy WebP required (R3-17 ships lossless only)? | none (R3-17 is done) |  |
| OI-D1 | May the agent push `rust_migrate` to the remote to run GitHub Actions? | D-2 | ANSWERED 2026-11-28: NO, keep local only |
| OI-D2 | Is there a Windows machine with original ShareX 21 that can be used for exports and goldens? | D-12, D-13 |  |
| OI-D3 | Which Linux distribution and desktop count as "Linux" for parity (Ubuntu 22.04 GNOME Wayland + X11 assumed by `e2e.yml`)? | D-6, D-7 |  |

## 11. DONE WHEN

### Milestones

Update the "Today" column at every review. Re-run the §3.2 commands to get the numbers.

| Milestone | Done when | Cards | Today |
|---|---|---|---|
| M0 plan fixed | K1–K6 done; `cargo xtask status --check` passes | housekeeping | ✓ (`cae9c923`) |
| M1 headless app (B-1, C-1..C-4) | `sharex-cli commands` lists every command; full-composition robustness has 0 violations; `jobs.status` reports 0 unhandled jobs (`features/catalog/tests/unhandled_jobs.rs`) | R4-12, R4-13 | ✓ (B-1, C-1..C-4; `cargo test --workspace` green 2026-11-28) |
| M1.5 app runs (B-4) | `cargo run -p sharex-desktop` shows the tray and the main window, Quit exits 0, single instance and `-silent`/`-sandbox` behave | R4-12, R5-06a, R5-08a/b | ✓ (B-4, manual run 2026-11-27, macOS) |
| M2 app tested end to end (B-7) | `cargo xtask e2e --suite harness --suite smoke --suite app_lifecycle --suite log_file` green 20/20 on macOS | R5-07, R5-16a | ✓ 2026-11-27 (B-7, 20/20 runs). Not re-run since: the GUI host was locked on 2026-11-28 (`control` test fails), so re-run it when unlocked |
| M3 capture to history | hotkey → region capture → save → history row, as E2E on mac + linux | R5-09..R5-12, R5-18, R5-19 | ✗ |
| M4 all R5 screens | the R5 rows in App. B §5 are drawn; R5-16..R5-21 green on one OS | R5-* | ✗ (R5-11 blocked on OI-B1, R5-18 not started) |
| M5 uploads | the 78 F-DST ids are covered; upload E2E against the mock server | R7-* | ✗ |
| M6 editor, recording, tools | R6-07, R8-09, R8-10, R9-13 green | R6, R8, R9 | ✗ |
| M7 parity | unit gaps 0 (today 229); E2E gaps 0 (today 484); visual review signed | R9-15, R9-17 | ✗ |
| M8 3-OS + perf | all workflows green on 3 OSes; R9-16 budgets met | R9-16 | ✗ |

### Checklist
- [ ] Outcome achieved (§1 success signal, every lane's row)
- [ ] All step Checks pass; all examples reproduce
- [ ] No MUST NOT violated; nothing changed outside scope
- [ ] Open issues resolved
- Final report: done / checks passed-failed / assumptions / unresolved

## PROGRESS (AI updates after EVERY step)

### Lane A · Fix the plan so the tools and the trace tell the truth

Current step: none (lane A DONE)
Last completed: A-10
Next action: lane C, e.g. C-1 (needs no other lane)

| Step | Status (TODO/DOING/DONE/BLOCKED) | Check result | Notes |
|------|----------------------------------|--------------|-------|
| A-1 | DONE | pass | `cargo xtask status --check`, `trace --check-ports`, `cargo test -p xtask` (47) exit 0. `PLAN_DIR` const in `trace/ports.rs`. |
| A-2 | DONE | pass | grep count 0 outside this plan; stale paths in README/convention/ADR 0003/PR template fixed too. |
| A-3 | DONE | pass | Root cause was the inventory parser reading the wrong owner column for F-DST/F-T rows: fixed in `trace/ids.rs` (+1 test); explicit ids also added to Covers. `trace --verbose | grep -c "()"` = 0. |
| A-4 | DONE | pass | S-ids added to R5-09, R5-13, R6-02, R7-12, R7-13 Covers. S-NEW-07/08 are in module-map §4 (dropped); `--check-ports` lists them as informational. |
| A-5 | DONE | pass | `git ls-files | grep -c ^scratch` = 0; `scratch*` in .gitignore. |
| A-6 | DONE | pass | Check command prints nothing; duplicates removed; 76 entries added. |
| A-7 | DONE | pass | handoffs R3-11 (26 pass) and R3-12 (21 pass, 1 ignored; 3 golden diffs confirmed red with `--ignored`). |
| A-8 | DONE | pass | `cargo xtask e2e` names R5-07; `budget` names R3-18. |
| A-9 | DONE | pass | ADRs 0010, 0015, 0017 Proposed; README rows updated. |
| A-10 | DONE | pass | 2 pointers added; `cargo xtask ci` exit 0 (fmt, clippy, checks, all tests). |

Decisions made: fixed K2 at the parser (ids.rs) as well as in Covers lines, because Covers lines are not read by trace.
Blockers: -

### Lane B · UI critical path: widgets → shell → E2E harness → every screen and its E2E suite

Current step: B-29 (B-22..B-28 done; B-12 unblocked by OI-B1)
Last completed: B-21 (2026-11-28; `cargo xtask ci` exit 0, 75 e2e suites 457 results; trace R5-21 e2e 6 ids, 0 gaps)
Next action: B-22 (R6-01, needs C-21 done) or B-12 (R5-11 region overlay, per-display `scaleDipRect`)

| Step | Status (TODO/DOING/DONE/BLOCKED) | Check result | Notes |
|------|----------------------------------|--------------|-------|
| B-1 R4-12 | DONE | pass (2026-11-27): `cargo test -p sx-catalog -p sharex-cli` green; `cargo run -p sharex-cli -- commands` prints 143 lines; `cargo xtask ci` exit 0 | `PENDING` lists 72 jobs with their owner cards; CLI tests use the built binary via `CARGO_BIN_EXE` (no `assert_cmd` dependency); `deny.toml` now allows BSL-1.0 (notify's `xxhash-rust`). C-1..C-4 are unblocked |
| B-2 R5-08a native Platform | DONE | pass (2026-11-27): `cargo test -p sx-platform --features native-tests native_platform` green; `sharex-cli commands` prints 143 on the native platform | `native::platform::platform(&NativeConfig)`; native: all R5-01..R5-04 and R7-01 backends; `Unsupported`: hooks, printer, integration, updater, media, system_audio, ocr, ml. Fixed a duplicate `mod test_remote` and shared the hotkey test lock |
| B-3 R5-06a minimal shell | DONE | pass (2026-11-27): `cargo test -p sx-shell` 3 kittests green; `cargo xtask ci` exit 0 (2403 tests) | `Shell` (`logic`/`ui`/`ui_frame`), `ShellApp` eframe adapter, `ViewportKind::Main`, `QuitIntent`; idle frame asks for no repaint within 2 s. `layers` allows `crates/shell` -> `crates/ui-kit` (architect A.12). eframe 0.37 added |
| B-4 R5-08b app runs | DONE | pass (2026-11-27, macOS): `cargo test -p sharex-desktop` 12 unit + 3 integration; `cargo xtask ci` exit 0 (2418 tests); manual: window and tray icon shown, tray Quit exits 0 in <1 s, 2nd launch forwards and shows window, `-silent` starts tray-only, close hides to tray, `-sandbox` writes nothing to ~/Documents/ShareX, idle CPU 0.1 % | M1.5 reached. Limits: hotkeys registered with `entries: []` until workflows (B-18); `-silent` hides on frame 2 (brief flash possible); sandbox uses a temp dir, not a memory FS; Windows/Linux builds unverified |
| B-5 R5-07a control | DONE | `cargo xtask ci` exit 0, 2456 tests; 15 channel tests + 2 live-binary tests (`cargo test -p sharex-desktop --features e2e`); I14 check; live macOS run: auth, `app.settle`, `ui.inspect`, `ui.screenshot`, `engine.commands` (143), `app.quit` exit 0 | `platform.fake.*`/`app.reset` return `unsupported` until the fakes exist; `force` of `app.quit` has no effect yet; `sx-control` has no own `e2e` feature (it is on `sharex-desktop`); Windows/Linux unverified |
| B-6 R5-07b/c client + runner | DONE | `cargo xtask ci` exit 0, 2475 tests; `cargo test -p sx-e2e-client` 10 pass; 7 xtask e2e unit tests; `cargo xtask e2e --suite harness` 2 passed, 3 ignored, report updated; 182 `## ` sections in E2E-REPORT.md; no leftover app process | Limits: modules pipeline, capture, editor, recording, settings_sweep not created yet; harness helpers `tray_menu`, clipboard, shell/toast/sound logs, `seed_tasks`, `press_accelerator` not built, so 3 of 5 harness rows are `#[ignore]`d; `seed_history_db` deferred to R7-14; `Session::reset` tolerates `unsupported` from `app.reset` until the fakes exist; direct `cargo test --test <suite>` leaks an app (use `cargo xtask e2e`); Windows/Linux unverified |
| B-7 R5-16a first E2E | DONE | `cargo xtask ci` exit 0, 2482 tests; `cargo xtask e2e --suite harness --suite smoke --suite app_lifecycle --suite log_file` ran 20/20 runs green, no leaked app; real tests: harness 2, smoke 1, app_lifecycle 3 (sandbox writes no files, `-multi` independent instance, Rust-only second launch forwards and exits 0), log_file 1 (start-up line reaches `Logs/ShareX-Log-yyyy-MM.txt` as JSON `{level,message,time}`); E2E-REPORT rows updated | M2 reached for what the app does today. Ported with `$TS` names but `#[ignore]` (reason on each): 3 harness, 5 smoke (display fake R5-13, overlay B-24, hotkeys B-18), 10 app_lifecycle (PersonalPath.cfg/policy/Portable, tray/window state, settings flush, `-AutoClose`, policies), 1 log_file (error window/panic hook). Logger changed to the original format (monthly file, JSON lines). Each ignored test must be un-ignored by the card named in its reason |
| B-8a R5-05 widgets | DONE | pass (2026-11-27): `cargo xtask ci` exit 0, 2570 tests; `cargo test -p sx-ui-kit` 103; `gen-theme --check` exit 0; port-count R5-05 28 ported + 8 dropped + 5 deferred | All App. B §2 widgets + 38 kit tests wired. NOT VERIFIED: wgpu pixel tests, Win/Linux rendering, custom hover-hint overlay (`handoffs/R5-05.md`). |
| B-8b R5-06b shell rest | DONE | pass (2026-11-27): `cargo xtask ci` exit 0, 2611 tests; `cargo test -p sx-shell` 44; port-count R5-06 ported 15 of 29 (rest belong to later cards) | 69 window kinds, registry, intents, menus, toasts, progress, prompts S-COM-01..05, e2e determinism. NOT BUILT: tray_model, per-screen sizes, bounds persistence (`handoffs/R5-06.md`). |
| B-9 R5-09 | DONE | pass (2026-11-27): `cargo xtask ci` exit 0, 2652 tests; trace R5-09 0 unit gaps; port-count 26 ported | Main window UI, tray rows, shell Main content wired; real app runs, no log errors. Gaps in `handoffs/R5-09.md` (nav disabled by default Capabilities, placeholder thumbnails, no E2E yet). |
| B-10 R5-20 | DONE | pass (2026-11-27): `cargo xtask ci` exit 0, 2676 tests; 11 e2e files run 3x, 13 pass / 74 ignored (owner step on each) / 4 blocked on R7-13; trace R5-20 0 gaps | 3 bugs fixed (nav disabled, delay label, blur); hooks tray.menu/pick, ui.hover/blur; dark visual baselines. Gaps: theme toggle, pin state, DisableUpload, default hotkeys (`E2E-REPORT.md`). |
| B-11 R5-10 | DONE | pass (2026-11-27): ci exit 0, 2835 tests; trace R5-10 28 ids 0 gaps; port-count 59+11 dropped; e2e capture_kinds 3 pass (fake) + real capture pass on macOS | Region overlay cancels until B-12; no resume re-warm; task-id collision gap open (`handoffs/R5-10.md`) |
| B-12 R5-11 | TODO | | OI-B1 answered: follow `$TS` per-display `scaleDipRect` |
| B-13 R5-18 | TODO | | |
| B-14 R5-12 | DONE | pass (2026-11-27): ci exit 0, 2865 tests; trace R5-12 36 ids 0 gaps; e2e pipeline_windows 2 pass | Only file-exists dialog opens end to end; other dialogs need queue questions + R5-13 fake (`handoffs/R5-12.md`) |
| B-15 R5-19 | DONE | pass (2026-11-27): ci exit 0, 2884 tests; 120/120 cases ported, 18 pass, 102 ignored with owner steps | Owners: B-33, B-16, B-22, B-24, B-27, B-28, B-30, B-34, R7-13 (`handoffs/R5-19.md`) |
| B-16 R5-13 | DONE | pass (2026-11-27): ci exit 0, ~2900+ tests; trace R5-13 9 ids 0 gaps; port-count 164; full e2e 252 results 0 failed; settings_window 7 pass | Gaps: folders editor Open/Browse, password export needs cipher, most runtime appliers no-op; 2 load-sensitive flakes noted (`handoffs/R5-13.md`) |
| B-17 R5-14 | DONE | pass (2026-11-27): ci exit 0, 2994 tests; trace R5-14 9 ids 0 gaps; port-count 98 tagged; e2e settings_task_hotkey 4 pass | Gaps: external programs e2e needs tasks job to call actions run_all; no visual baselines; toolbar/destinations/effects pages show 'not built' (`handoffs/R5-14.md`) |
| B-18 R5-15 | DONE | pass (2026-11-27): ci exit 0, 3032 tests; trace R5-15 10 ids 0 gaps; port-count 178 tagged; e2e shell_app_windows 9 pass 1 ignored | Gaps: no visual baselines, default-hotkeys tip is an R5-09 gap, About/debug-log sizes differ from $TS, unit tests not red-first (`handoffs/R5-15.md`) |
| B-19 R5-16b | DONE | pass (2026-11-28): ci exit 0; trace R5-16 e2e 34 ids 0 gaps; 22 files ported: 10 pass, 81 ignored with owner steps | Ignored wait on hooks/wiring (dialog-answer, ui.askPrompt, log-write, secret counters, onboarding at startup) (`handoffs/R5-16.md`) |
| B-20 R5-17 | DONE | pass (2026-11-28): ci exit 0, 3058 tests; trace R5-17 e2e 14 ids 0 gaps; 28 cases: 14 pass, 14 ignored | Fixed Reset params bug and missing hotkeys press_sink; some cases reduced vs $TS (`handoffs/R5-17.md`) |
| B-21 R5-21 | DONE | 2026-11-28: `cargo xtask ci` exit 0 (control 3/3, 75 e2e suites, 457 results); `cargo xtask e2e --suite settings_task --suite settings_application` pass (4+1 pass, 2 ignored with owner steps); trace R5-21 e2e 6 ids, 0 gaps | fixed: e2e build used the real Keychain (startup blocked, "app never listened"), bridge `inject` waited on any viewport's pass (Tab beat typed text), `settings_sweep` registered as a test target |
| B-22 R6-01 | DONE | pass (2026-11-29): `cargo xtask ci` exit 0; trace R6-01 24 ids 0 unit gaps; layers/ui-rule/i18n/comments ok | New `sx-feature-editor` + ui-kit canvas; Editor window registered. NOT VERIFIED: manual screenshot vs $TS, bench (`handoffs/R6-01.md`) |
| B-23 R6-02 | DONE | pass (2026-11-28): `cargo xtask ci` exit 0; trace R6-02 25 ids 0 gaps; kittests per state; e2e editor_toolbars 2/2 (handoffs/R6-02.md) | NOT VERIFIED: manual screenshot vs $TS; Win/Linux e2e |
| B-24 R6-03 | DONE | pass (2026-11-28): `cargo xtask ci` exit 0; trace R6-03 4 ids 0 gaps; e2e editor_operations 2/2 (handoffs/R6-03.md) | NOT VERIFIED: manual screenshot vs $TS; Win/Linux e2e |
| B-25 R6-04 | DONE | pass (2026-11-28): `cargo xtask ci` exit 0; trace R6-04 32 ids 0 gaps; catalog flow fs14_editor; e2e editor_start 3/3; ImageEditor/ImageBeautifier out of pending (handoffs/R6-04.md) | NOT VERIFIED: manual screenshot vs $TS; Win/Linux e2e |
| B-26 R6-05 | DONE | pass (2026-11-28): `cargo xtask ci` exit 0; trace R6-05 7 ids 0 gaps; e2e image_effects_window 3/3; ImageEffects out of pending (handoffs/R6-05.md) | NOT VERIFIED: manual screenshot vs $TS; Win/Linux e2e |
| B-27 R6-06 | DONE | pass (2026-11-28): `cargo xtask ci` exit 0; trace R6-06 46 ids 0 gaps; pin geometry (C-23 pin part) ported; e2e pin_to_screen 2/2, image_viewer 1/1; 6 jobs out of pending (handoffs/R6-06.md) | NOT VERIFIED: manual screenshot vs $TS; Win/Linux e2e |
| B-28 R6-07 | DONE | trace 0 gaps; ~130 cases pass, 15 ignored with owners | handoffs/R6-07.md; NOT-VERIFIED.md |
| B-29 R7-12 | TODO | | waits for C-7 |
| B-30 R7-13 | TODO | | waits for C-15 |
| B-31 R7-14 | TODO | | |
| B-32 R7-15 | TODO | | |
| B-33 R7-16 | TODO | | waits for C-32 |
| B-34 R7-17 | TODO | | |
| B-35 R8-03 | TODO | | waits for C-19 |
| B-36 R8-04 | TODO | | |
| B-37 R8-05 | TODO | | |
| B-38 R8-06 | TODO | | |
| B-39 R8-07/08 | TODO | | OI-B2 for player |
| B-40 R8-09 | TODO | | |
| B-41 R8-10 | TODO | | |
| B-42 R9-01 | TODO | | |
| B-43 R9-02 | TODO | | waits for C-29 |
| B-44 R9-03 | TODO | | |
| B-45 R9-04 | TODO | | |
| B-46 R9-05 | TODO | | |
| B-47 R9-06 | TODO | | |
| B-48 R9-07 | TODO | | |
| B-49 R9-13 | TODO | | |
| B-50 R9-10 | TODO | | |
| B-51 R9-14 | TODO | | waits for C-26/27/28 |
| B-52 R9-15 prep | TODO | | OI-B3 |
| B-53 R9-16 | TODO | | |

Decisions made: -
Blockers: -

### Lane C · Headless: composition tests, uploads, benchmarks, process streaming, library tails, fuzz, oracle

Current step: C-17
Last completed: C-21 (2026-11-27; `cargo xtask ci` exit 0)
Next action: C-8 (R7-06) · `libs/uploaders` / `features/domain/upload` destinations · per the C-8 spec · its check command; also extend `features/domain/upload/tests/robustness.rs` to the 12 account/MEGA commands

| Step | Status (TODO/DOING/DONE/BLOCKED) | Check result | Notes |
|------|----------------------------------|--------------|-------|
| C-1 R4-13a | DONE | pass | `features/catalog/tests/robustness.rs`: 143 commands × all origins × junk params, 0 violations (`cargo test -p sx-catalog --test robustness`). |
| C-2 R4-13b | DONE | pass | `features/catalog/tests/flows/` (12 tests: fs01, fs06, fs16, fs17, hotkeys→workflows→jobs, recovery). Found and fixed 2 real seam bugs: `history.record` rejected the camelCase params tasks sends, and `notifications.show`/`play_sound` refused the Event origin so no toast or sound ever played. Covers ids cover the headless half only; the flow docs' FS-06-06/16-04/17-07 are UI. |
| C-3 R4-13c | DONE | pass | `features/catalog/tests/restart.rs` (3 tests: settings, history, recovery). Mutation check: a fresh disk on restart turns all 3 red. |
| C-4 R4-13d | DONE | pass | 58 `$TS` cases: 36 ported/covered, 10 dropped (Electron-only), 12 deferred to the cards that build those features (`handoffs/R4-13.md`). 3 bugs fixed: hotkeys toggle never reached notifications; 2 recorder jobs lacked `windows.detect`; ClipboardViewer wrongly needed `clipboard.alt-format`. `port-count` now checks `Ports:` tags. |
| C-5 R2-08 | DONE | pass (2026-11-27): `cargo xtask ci` exit 0; AES (FIPS 197 vectors, mutation-checked) + OAuth registrations table (empty until ADR 0015); 3 http tests | Live MEGA/S3 runs NOT VERIFIED (need credentials). |
| C-6 R7-02 | DONE | pass (2026-11-27): `cargo xtask ci` exit 0; `libs/uploaders/src/stream.rs`, 5 tests; trace R7-02 15 ids | FS-10-01..11 open until C-7. |
| C-7 R7-04 | DONE | pass (2026-11-27): `cargo xtask ci` exit 0; upload Feature (config, accounts, MEGA, custom, settings bridge, test command); trace R7-04 20 ids 0 gaps | Left to later cards: real custom-uploader engine, MEGA protocol (R7-10), provider logins (R7-06..11), `import_opened` dialog. Robustness test not yet extended to the 12 new commands. Live OAuth/MEGA NOT VERIFIED. |
| C-8 R7-06 | DONE | trace 0 gaps | handoffs/R7-06.md |
| C-9 R7-07 | DONE | trace 0 gaps | handoffs/R7-07.md |
| C-10 R7-08 | DONE | trace 0 gaps | handoffs/R7-08.md |
| C-11 R7-09 | DONE | trace 0 gaps | handoffs/R7-09.md |
| C-12 R7-10 | DONE | trace 0 gaps | handoffs/R7-10.md |
| C-13 R7-11 | DONE | trace 0 gaps | handoffs/R7-11.md |
| C-14 R7-03 | DONE | trace 0 gaps | handoffs/R7-03.md |
| C-15 R7-05 | DONE | trace 0 gaps | handoffs/R7-05.md |
| C-16 R3-18 | DONE | pass | 286 budget rows: 3 encode, 281 effects at 1080p, 50 annotations on 4K (full and 512x512 region), `xtask budget`, `.github/workflows/bench.yml`. Rust is faster than `$TS` on every row above 1 ms (PNG 353 vs 1513, JPEG 110 vs 531, GIF 2053 vs 9677, editor 20.9 vs 565 ms); see handoffs/R3-18.md. No editor-core bench (no `$TS` key). |
| C-17 R1-11 | TODO | | |
| C-18 R8-01/07/08 | TODO | | |
| C-19 R8-03 | TODO | | |
| C-20 R5-10 | DONE | pass (2026-11-27): `cargo xtask ci` exit 0; `features/domain/capture` 9 kinds, 45 tests; trace R5-10 28 ids 0 gaps; port-count 38/38 | Gaps: per-run after-capture flags, blob release, `region_shot` command; real overlay adapters in R5-11 (`handoffs/R5-10.md`). Unblocks B-11. |
| C-21 R3-16 | DONE | pass (2026-11-27): `cargo xtask ci` exit 0; trace R3-16 18 ids 0 gaps; port-count 80 ported + 4 deferred of 97 | Fixed editor shadow defaults. Deferred: session#13..16 (save-as/upload host). Unblocks B-22. |
| C-22 R3-11/12 | TODO | | OI-C1 |
| C-23 R2-16 | TODO | | |
| C-24 R2-02/03/04 | TODO | | |
| C-25 R2-05 | TODO | | |
| C-26 R9-08 | TODO | | |
| C-27 R9-09 | TODO | | |
| C-28 R9-11 | TODO | | |
| C-29 R9-02 | TODO | | |
| C-30 fuzz | TODO | | |
| C-31 R0-09 | TODO | | needs Node 22 |
| C-32 R7-01 | TODO | | |

Decisions made: `xtask budget` runs `sx-codecs`, `sx-effects` and `sx-annotations` (`xtask/src/budget.rs`); bench workflow is its own file so ci.yml keeps its push trigger. Test pictures use a 64-bit LCG (the `$TS` double-precision LCG loses bits), so inputs are equivalent, not identical.
Blockers: -

### Lane D · OS: Windows and Linux backends, original-ShareX exports, 3-OS runs

Current step: D-1
Last completed: -
Next action: D-1, on a Windows 11 machine, run `cargo build --workspace`

| Step | Status (TODO/DOING/DONE/BLOCKED) | Check result | Notes |
|------|----------------------------------|--------------|-------|
| D-1 R0-01 | TODO | | |
| D-2 R0-07 | TODO | | OI-D1 |
| D-3 spikes | TODO | | |
| D-4 R5-01 | TODO | | |
| D-5 R5-02 win | TODO | | |
| D-6 R5-02 x11 | TODO | | |
| D-7 R5-02 wayland | TODO | | |
| D-8 R5-03 | TODO | | |
| D-9 R5-04 | TODO | | |
| D-10 R7-01 | TODO | | |
| D-11 R8-02 | TODO | | |
| D-12 R3-13 | TODO | | OI-D2 |
| D-13 R0-08 | TODO | | OI-D2 |
| D-14 R9-11 | TODO | | |
| D-15 3-OS E2E | TODO | | repeats |

Decisions made: -
Blockers: -

---

# Appendices (reference; read the part a step names)

## Appendix A · Every unfinished card

> `main §n` means a section of the run sheet above.

All **103** cards that are not `done` (40 `partial` and 63 `todo`), in phase order.

Each entry has:

- the card's state;
- whether it can start (**READY** means every card it depends on is `done` or `partial`);
- what it ports and creates (taken from the phase file in `../migrations_rust/phase-R*.md`);
- its open trace gaps;
- its acceptance checks;
- the **specific next action** from this review.

The phase file stays the full definition: read its **Steps** and **Out of scope** before you start.

The entries were generated on 2026-11-27 from the phase files, the STATUS file and the trace output, and the next
actions were then written by hand. To refresh the gap counts, run `cargo xtask trace --card <id> --verbose`, but fix K1
(main §3.3) first.

### How to finish a card (applies to every entry)

1. `git status`; check the STATUS row and the handoff. Do not take a card that is `in-progress` under another owner.
2. Read the phase-file entry, the handoff (when partial), and the `$TS` files in **Port from** (`git show 6f1119d1:<path>`).
3. `cargo xtask trace --card <id> --verbose` gives the exact ids to cover.
4. Port the `$TS` tests first (same names, `/// Covers:`), show them failing, then implement. Use the templates in
   `../migrations_rust/IMPLEMENTATION_GUIDE.md` §4.
5. Run the edge cases (empty/invalid, boundary, failure path), plus one mutation check.
6. `cargo xtask ci`, trace green, handoff with the verification table, STATUS row, PROGRESS entry, and one commit
   (`Refs: <id>`).

### Can start right now

The **READY** cards, excluding OS-machine-only work:

| Lane | Cards |
|---|---|
| UI critical path | **R4-12** (catalog + CLI, B-1 DOING), then R5-08a (native Platform), R5-06a (minimal shell), R5-08b (app), R5-07, R5-16a; **R5-05** (widgets) only after B-7 |
| Headless, highest value | **R4-13**, **R2-08** (Requester) → **R7-04**, **R7-06..R7-11**, **R3-18**, **R1-11** (`Process::next_line`), **R3-16**, **R5-10** (headless part), **R9-08**, **R9-09**, **R9-11**, **R9-02** (headless parts) |
| Small closures | R2-05, R3-11, R3-12 (handoffs + goldens), R2-07 / R7-03 / R2-02 (fuzz), R0-02 (ADRs 0010/0015/0017) |
| OS machines | R0-01, R0-07, R0-10, R0-12..R0-17, R5-01..R5-04, R7-01 trust store, R8-02 |

### Card entries

#### R0-01 · Workspace scaffold

- **State:** `partial` · **Fit:** any · **Size:** M · **READY**
- **STATUS note:** macOS arm64 verified; Windows+Linux NOT VERIFIED (handoffs/R0-01.md)
- **Port from:** `$TS package.json`, `tsconfig.base.json` (strictness intent), `.editorconfig`, `.gitattributes`
- **Creates / modifies:** `Cargo.toml` (workspace, `[workspace.dependencies]`, `[workspace.lints]`, profiles), `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `deny.toml`, `.cargo/config.toml` (`xtask` alias), `crates/{contracts,kernel,platform,test-support}/` with `lib.rs` + crate docs, `xtask/` (empty command dispatcher), `NOTICE`; **Hot files:** all root manifests
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R0-01 --verbose`)
- **Acceptance (phase file):** - [ ] `cargo build --workspace` and `cargo test --workspace` pass on the three OSes - [ ] `cargo clippy --workspace -- -D warnings` passes with the deny list active - [ ] `cargo xtask orig-check` passes, fails on a wrong tree id, and fails when `docs/reseach/shareX_old/` reappears
- **Verify:** `cargo xtask ci` (stubs) · `cargo xtask orig-check`
- **Next:** Run `cargo build --workspace && cargo test --workspace && cargo xtask orig-check` on Windows 11 and Ubuntu 22.04; paste outputs in the handoff. Nothing to code.

#### R0-02 · ADRs 0001–0005, dependency register, docs index

- **State:** `partial` · **Fit:** any + human (acceptance) · **Size:** M · **READY**
- **STATUS note:** ADR 0001,0002,0003,0005 written as Proposed: owner acceptance pending
- **Port from:** `$TS docs/adr/README.md`, `$TS docs/desktop/convention.md`
- **Creates / modifies:** `docs/adr/0001…0005-*.md`, `docs/dependencies.md`, `docs/README.md` (links), `docs/adr/README.md` statuses
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R0-02 --verbose`)
- **Acceptance (phase file):** - [ ] Five ADR files exist; 0001/0002/0003/0005 `Accepted` - [ ] Every crate named in architect §19.3 (SD1–SD6) and §6 of the report has a row in `docs/dependencies.md`
- **Verify:** docs review
- **Next:** Owner: accept ADRs 0001/0002/0003/0005. Agent: write the missing ADR files **0010** (secrets/keyring/DPAPI, with R4-02), **0015** (OAuth registrations, with R7-04), **0017** (FTPS/SFTP trust on first use, before R7-01 resumes); update `docs/adr/README.md`.

#### R0-07 · CI workflows and PR template

- **State:** `partial` · **Fit:** any + local-any (runner checks) · **Size:** M · **READY**
- **STATUS note:** Workflows written + local commands green; 3-OS runs NOT VERIFIED (handoffs/R0-07.md)
- **Port from:** `$TS .github/workflows/{ci,e2e,release,bench}.yml`, `$TS .github/pull_request_template.md`
- **Creates / modifies:** `.github/workflows/{ci,e2e,native,fuzz,release}.yml`, `.github/pull_request_template.md`
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R0-07 --verbose`)
- **Acceptance (phase file):** [ ] All workflows green on an empty-but-real workspace on the three OSes
- **Verify:** CI run links in the handoff
- **Next:** Push the branch; collect run links for `ci.yml`, `native.yml`, `fuzz.yml` on the three OSes; fix what fails (usually system packages on Linux, path separators on Windows).

#### R0-08 · Fixtures: import from `$TS` and the original

- **State:** `partial` · **Fit:** any + local-win (original exports) · **Size:** L · **READY** (partial deps: R0-01)
- **STATUS note:** Fixtures, generators, fake-ffmpeg, checks done; original exports and ts-install NOT VERIFIED (handoffs/R0-08.md)
- **Port from:** `$TS packages/core/fixtures/`, `$TS packages/core/test/**/fixtures`, `$TS fixtures/{display-layouts,fake-ffmpeg}`, `$TS tools/{gen-display-fixtures,fetch-sxcu-corpus}.mjs`, `$TS docs/release/parity-audit.md` (fixture gaps)
- **Creates / modifies:** `fixtures/**` (architect A.1 list), `fixtures/MANIFEST.md`, `fixtures/golden/MANIFEST.md`, `xtask/src/fixtures.rs` (`fetch-sxcu-corpus`, `gen-display-layouts`)
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R0-08 --verbose`)
- **Acceptance (phase file):** - [ ] Every `$TS` fixture file present with a manifest row; none contains a real secret (grep check in `xtask ci`) - [ ] `fixtures/ts-install/` exists with its manifest row
- **Verify:** `cargo xtask fixtures --check`
- **Next:** local-win: export original ShareX 21 files (`ApplicationConfig.json`, `UploadersConfig.json`, `HotkeysConfig.json`, `History.json`, a `.sxb`, a `.sxie`) into `fixtures/settings/original/` and `fixtures/history/original/`; add MANIFEST rows. Any machine: create `fixtures/http/` (see App. C §I6).

#### R0-09 · `$TS` oracle corpus (differential expected values)

- **State:** `partial` · **Fit:** local-any (Node 22 + pnpm on a `$TS` worktree) · **Size:** L · **READY** (partial deps: R0-01)
- **STATUS note:** naming, ffmpeg argv, 914 effect goldens exported; other corpora NOT exported (handoffs/R0-09.md)
- **Port from:** `$TS` test harness (`packages/core/test/**`, `@sharex/canvaskit` CPU, `compareImages`)
- **Creates / modifies:** `fixtures/oracle/**` (data only), `fixtures/oracle/MANIFEST.md`, `docs/plan/handoffs/R0-09.md` (how to regenerate). The generator scripts live on a throwaway branch `oracle/export` off `main` and are **not** merged into `rust_migrate`
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R0-09 --verbose`)
- **Acceptance (phase file):** - [ ] Corpus counts recorded: ≥ 566 effect goldens, every annotation type, every destination - [ ] Regeneration steps documented and reproducible on another machine (checksums match)
- **Verify:** `cargo xtask fixtures --check-oracle`
- **Next:** On a `$TS` worktree with Node 22 + pnpm, export the missing corpora listed in App. C §I8 into `fixtures/oracle/<area>/`; one replay test per corpus in the owning lib.

#### R0-10 · Spike RS1: egui multi-viewport overlays and capture latency

- **State:** `partial` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **READY** (partial deps: R0-01)
- **STATUS note:** macOS arm64; see handoffs/R0-10.md
- **Port from:** `$TS docs/reseach/spikes/s1-macos-capture-overlay.md` (kept in this branch), `$TS apps/desktop/src/main/overlays/`, `capture-warmup.ts`, `native-display-grabber.ts`
- **Creates / modifies:** `spikes/rs1-overlays/` (throwaway crate, excluded from the workspace default members), `docs/reseach/spikes-rust/RS1-overlays-capture.md`, ADR 0004 and 0008 drafts
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R0-10 --verbose`)
- **Acceptance (phase file):** - [ ] Report with numbers per OS; ADR 0004 and 0008 drafted with the chosen approach and fallbacks - [ ] Go/no-go statement for egui overlays (if no-go: a raw winit + wgpu overlay window plan)
- **Verify:** report review
- **Next:** Windows and Linux (X11 + Wayland) legs of RS1: run `spikes/rs1-overlays` on each, record latency and multi-monitor results in the handoff and ADR 0004/0008.

#### R0-12 · Spike RS3: tray, global hotkeys, menus, single instance with eframe

- **State:** `partial` · **Fit:** local-mac and local-win and local-linux · **Size:** M · **READY** (partial deps: R0-01)
- **STATUS note:** macOS arm64; see handoffs/R0-12.md
- **Port from:** `$TS apps/desktop/src/main/{tray,tray-menu,single-instance,adapters/electron-global-hotkeys}.ts`, `docs/reseach/spikes/s5-macos-platform.md`
- **Creates / modifies:** `spikes/rs3-shell-os/`, `docs/reseach/spikes-rust/RS3-tray-hotkeys.md`
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R0-12 --verbose`)
- **Acceptance (phase file):** [ ] Report with a working matrix per OS and the chosen crates; open issues listed
- **Verify:** report review
- **Next:** Windows and Linux legs of RS3 (tray, hotkeys, menus, single instance) with `spikes/rs3-shell-os`.

#### R0-13 · Spike RS4: text, fonts, RTL and complex scripts in egui; Fluent

- **State:** `partial` · **Fit:** local-any · **Size:** M · **READY** (partial deps: R0-01)
- **STATUS note:** macOS arm64; see handoffs/R0-13.md
- **Port from:** `$TS packages/i18n/src/languages.ts` (29 languages incl. ar, fa, he, hi, th, ja, ko, zh)
- **Creates / modifies:** `spikes/rs4-text/`, `docs/reseach/spikes-rust/RS4-text-i18n.md`, ADR 0012/0013 drafts
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R0-13 --verbose`)
- **Acceptance (phase file):** [ ] Report: languages that render correctly; the plan for the rest (fallback or D-entry)
- **Verify:** report review
- **Next:** Windows/Linux text rendering + CJK/RTL screenshots from `spikes/rs4-text`; confirm ADR 0012/0013.

#### R0-14 · Spike RS5: control channel, AccessKit inspection, input injection, screenshots

- **State:** `partial` · **Fit:** local-any · **Size:** M · **READY** (partial deps: R0-01)
- **STATUS note:** macOS arm64; see handoffs/R0-14.md
- **Port from:** `$TS apps/desktop/src/main/test-api.ts`, `$TS apps/desktop/e2e/support/*`
- **Creates / modifies:** `spikes/rs5-control/`, `docs/reseach/spikes-rust/RS5-control-channel.md`
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R0-14 --verbose`)
- **Acceptance (phase file):** [ ] Report: works on all three CI runners; round-trip numbers; limitations
- **Verify:** report review
- **Next:** Add the auth token and env gate (`SHAREX_CONTROL_PORT`, `SHAREX_CONTROL_TOKEN`) to the spike, then run it headless (`xvfb-run -a`) on Linux; this is the input to R5-07.

#### R0-15 · Spike RS6: OCR engines and ONNX runtime

- **State:** `partial` · **Fit:** local-mac and local-win · **Size:** M · **READY** (partial deps: R0-01)
- **STATUS note:** macOS arm64; see handoffs/R0-15.md
- **Port from:** `$TS apps/desktop/src/main/adapters/tesseract-ocr.ts`, `$TS packages/core/src/services/{ocr-service,ocr-packs-service,background-remover-service}.ts`, `$TS packages/node/src/onnx-ml-runtime.ts`
- **Creates / modifies:** `spikes/rs6-ocr-ml/`, `docs/reseach/spikes-rust/RS6-ocr-ml.md`, ADR 0014 draft
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R0-15 --verbose`)
- **Acceptance (phase file):** [ ] Report and ADR 0014 draft; language-pack story per engine (X8 manifest kept)
- **Verify:** report review
- **Next:** Windows leg of RS6 (Windows.Media.Ocr + ONNX); confirm ADR 0014.

#### R0-16 · Spike RS7: network stack, cancellation and progress

- **State:** `partial` · **Fit:** local-any · **Size:** M · **READY** (partial deps: R0-01)
- **STATUS note:** macOS arm64; see handoffs/R0-16.md
- **Port from:** `$TS packages/node/src/{node-http-client,ftp-client,sftp-client,smtp-client,loopback-oauth-receiver}.ts`
- **Creates / modifies:** `spikes/rs7-net/`, `docs/reseach/spikes-rust/RS7-network.md`, ADR 0007 draft
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R0-16 --verbose`)
- **Acceptance (phase file):** [ ] Report and ADR 0007 draft (crates, TLS choice, cancellation design)
- **Verify:** report review
- **Next:** Windows/Linux runs of `spikes/rs7-net` (trust store, proxy, cancellation).

#### R0-17 · Spike RS8: start-up, memory and size baseline vs `$TS`

- **State:** `partial` · **Fit:** local-mac and local-win · **Size:** M · **READY** (partial deps: R0-10)
- **STATUS note:** macOS arm64; see handoffs/R0-17.md
- **Port from:** `$TS apps/desktop/bench/*` (start-up, soak, windows-real), `$TS docs/issue/002`, `005` (methods)
- **Creates / modifies:** `spikes/rs8-baseline/`, `docs/reseach/spikes-rust/RS8-baseline.md`, architect §16 table update
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R0-17 --verbose`)
- **Acceptance (phase file):** [ ] Both measurement sets in the report; §16 targets approved
- **Verify:** report review
- **Next:** Windows baseline (start-up, idle memory, binary size) vs `$TS`; record in `docs/reseach/spikes-rust/RS8-*.md` for R9-16.

#### R1-10 · Platform traits A + fakes + contract suites: files, system, shell

- **State:** `partial` · **Fit:** any · **Size:** L · **READY**
- **STATUS note:** 13 trait groups (FileSystem, FileWatcher, Paths, Launcher, ProcessRunner, Tray, Dialogs, SoundPlayer, Printer, Integration, PolicySource, PermissionInspector, SingleInstance, Updater, Clock, Random) with typed PlatformError; in-memory fakes; generic contract suites run against every fake; Unsupported implements every fallible trait; kernel FsWriter backs persist AtomicWriter with the platform FileSystem. (handoffs/R1-10.md)
- **Port from:** `$TS packages/core/src/interfaces/{system,common,permissions,pin-windows,cipher}.ts`, `$TS packages/core/src/testing/{fakes,contracts}/`, `$TS packages/core/test/interfaces/`
- **Creates / modifies:** `crates/platform/src/{fs,launcher,process,tray,dialogs,sound,print,integration,policy,permissions,single_instance,updater,time}.rs`, `fake/*`, `tests/contract/*`
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R1-10 --verbose`)
- **Acceptance (phase file):** [ ] Each fake passes its contract suite; the `$TS` contract cases are ported 1:1
- **Verify:** `cargo test -p sx-platform --features fake`
- **Next:** Contract suites for the fakes that still have none (list in handoff); native legs come from R5-01..R5-04.

#### R1-11 · Platform traits B + fakes + contract suites: capture, input, media, network, data

- **State:** `partial` · **Fit:** any · **Size:** L · **READY**
- **STATUS note:** (handoffs/R1-11.md)
- **Port from:** `$TS packages/core/src/interfaces/{capture,recording,network,history-store,hasher,ml,remote-storage,interaction}.ts`, `$TS apps/desktop/src/main/adapters/{fixture-screen-capturer,fake-windows,fake-scroll}.ts`
- **Creates / modifies:** `crates/platform/src/{displays,capture,windows,input,clipboard,media,net,secure_store,history_db,ocr,ml}.rs`, `fake/*`, `tests/contract/*`
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R1-11 --verbose`)
- **Acceptance (phase file):** [ ] Each fake passes its contract suite; `FixtureScreenCapturer` crops pixel-exact on the mixed-DPI layout
- **Verify:** `cargo test -p sx-platform --features fake`
- **Next:** Contract suites for the remaining fakes; **add `Process::next_line(timeout)`** so output can be read while the process runs (`spawn`, `write_stdin`, `wait`, `kill_tree` already exist; App. C §I7) because R8-01/07/08 are blocked on it.

#### R2-02 · `libs/config` A: ApplicationConfig schema, defaults, migrations

- **State:** `partial` · **Fit:** any · **Size:** L · **READY**
- **STATUS note:** schema+normaliser+migrations done; typed serde structs missing (handoffs/R2-02.md)
- **Port from:** `$TS packages/core/src/features/settings/`, `$TS packages/core/src/domain/models/` (settings types), `$TS tools/gen_schemas.py`, `$TS packages/core/test/settings/`; `docs/review/sharex-settings-reference.md`; `$ORIG ApplicationConfig.cs`
- **Creates / modifies:** `libs/config/src/application/**`, `xtask/src/gen_config.rs` (generator from the settings reference: field, original name, type, default, secret, kind, platform requirement)
- **Covers:** F-SET-*, settings keys of ApplicationConfig — unit side
- **Open trace gaps:** unit 0 · E2E/visual 17 (`cargo xtask trace --card R2-02 --verbose`)
- **Acceptance (phase file):** [ ] Every ApplicationConfig fixture (original + `$TS`) round-trips; every key has a default test; `xtask gen-config --check` clean
- **Verify:** `cargo test -p sx-config -- application`
- **Next:** Typed serde structs (`ApplicationConfig`, …) generated or hand-written over the schema with round-trip tests against `fixtures/settings/`; fuzz target `config_decode` (App. E §F).

#### R2-03 · `libs/config` B: TaskSettings, effective settings, workflows, quick tasks

- **State:** `partial` · **Fit:** any · **Size:** L · **READY** (partial deps: R2-02)
- **STATUS note:** see handoffs/R2-03.md
- **Port from:** `$TS packages/core/src/features/workflows/`, `features/settings` (task settings), `$TS packages/core/test/workflows/`; `$ORIG TaskSettings.GetSafeTaskSettings`, `HotkeysConfig`, `HotkeySettings`, `QuickTaskInfo`
- **Creates / modifies:** `libs/config/src/{task,workflows}/**`
- **Covers:** F-HK-01, F-HK-02, F-SET-* (task sections), FS-03-* unit side
- **Open trace gaps:** unit 0 · E2E/visual 29 (`cargo xtask trace --card R2-03 --verbose`)
- **Acceptance (phase file):** [ ] All `$TS` cases pass; every workflows fixture round-trips; FS-03 unit scenarios tagged
- **Verify:** `cargo test -p sx-config -- task workflows`
- **Next:** `ImageEffectPreset` default; round trip of original TaskSettings fixtures (needs R0-08 exports); fuzz.

#### R2-04 · `libs/config` C: UploadersConfig with secret split; personal folder and backup rules

- **State:** `partial` · **Fit:** any · **Size:** M · **READY** (partial deps: R2-02)
- **STATUS note:** see handoffs/R2-04.md
- **Port from:** `$TS packages/core/src/features/uploaders/config/`, `$TS packages/core/src/features/settings/` (personal folder, backups), tests; `$ORIG UploadersConfig.cs`, `PersonalPathManager`, `SettingManager`
- **Creates / modifies:** `libs/config/src/{uploaders,paths,backup}/**`
- **Covers:** F-SET-*, F-APP-05..07 (folder precedence), FS-02-* unit side
- **Open trace gaps:** unit 8 · E2E/visual 18 (`cargo xtask trace --card R2-04 --verbose`)
- **Acceptance (phase file):** [ ] Fixtures round-trip with secrets split and joined back losslessly; folder precedence cases of `$TS` E2E `app-lifecycle` #1 covered as unit cases
- **Verify:** `cargo test -p sx-config -- uploaders paths backup`
- **Next:** Close the 8 FS-01 unit gaps (FS-01-04..09, 11) together with R4-01 tests: `cargo xtask trace --card R2-04 --verbose` lists them; `parse_reg_query`; runtime-apply.

#### R2-05 · `libs/name-pattern` and file-name rules

- **State:** `partial` · **Fit:** any · **Size:** M · **READY**
- **STATUS note:** (handoffs/R2-05.md)
- **Port from:** `$TS packages/core/src/formats/name-pattern/`, `features/naming/`, `domain/rules/`, tests; `$ORIG NameParser`, `CodeMenuEntry*`, `FileHelpers.GetValidFileName`
- **Creates / modifies:** `libs/name-pattern/**`
- **Covers:** F-PIPE-* (naming), F-TASK-* (file names) unit side
- **Open trace gaps:** unit 0 · E2E/visual 1 (`cargo xtask trace --card R2-05 --verbose`)
- **Acceptance (phase file):** [ ] All `$TS` cases pass; oracle corpus 100 % equal
- **Verify:** `cargo test -p sx-name-pattern`
- **Next:** Port the screenshot-folder functions (`$TS` naming folder tests) and close the card.

#### R2-07 · `libs/zip-safe`: `.sxb` and `.sxie` containers

- **State:** `partial` · **Fit:** any · **Size:** S · **READY** (partial deps: R0-08)
- **STATUS note:** (handoffs/R2-07.md)
- **Port from:** `$TS packages/core/src/formats/zip/`, `formats/sxie/`, tests; `$ORIG SettingManager.Export/Import`, `ImageEffectPackager`
- **Creates / modifies:** `libs/zip-safe/**`
- **Covers:** FS-02-* (backup), F-FX-* (package) unit side
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R2-07 --verbose`)
- **Acceptance (phase file):** [ ] Fixtures read and re-written equal; hostile archives rejected (fuzz target `zip_safe`)
- **Verify:** `cargo test -p sx-zip-safe`
- **Next:** Create `fuzz/` with target `zip_safe`; real `.sxb`/`.sxie` re-write check when R0-08 exports land.

#### R2-08 · `libs/http-codec`: multipart, query, SigV4, OAuth 1.0a, OAuth 2 + PKCE flows

- **State:** `partial` · **Fit:** any · **Size:** M · **READY**
- **STATUS note:** (handoffs/R2-08.md)
- **Port from:** `$TS packages/core/src/formats/{http,crypto,encoding}/`, `features/oauth/`, tests `http/`, `oauth/`; `$ORIG RequestHelpers`, `OAuthManager`, `AmazonS3`, `OAuth2ProofKey`
- **Creates / modifies:** `libs/http-codec/**`
- **Covers:** F-UP-*, F-CU-* (request encoding) unit side
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R2-08 --verbose`)
- **Acceptance (phase file):** [ ] All `$TS` cases and AWS test vectors pass
- **Verify:** `cargo test -p sx-http-codec`
- **Next:** Port the `$TS` Requester + fake-HTTP layer (`packages/core/src/features/uploaders/request.ts` and `packages/core/test/uploaders/destinations/helpers.ts`) into `libs/http-codec` or `libs/uploaders::request`; AES for MEGA; OAuth registrations table. This unblocks R7-06..R7-11.

#### R2-16 · `libs/capture-math` and `libs/recording-model`

- **State:** `partial` · **Fit:** any · **Size:** M · **READY**
- **STATUS note:** (handoffs/R2-16.md)
- **Port from:** `$TS packages/core/src/features/{capture,pin,imaging,recording}/`, tests `capture/`, `pin/`, `recording/`; `$ORIG ScreenCaptureLib/*`, `Screenshot_Transparent`, `ScreenRecorder`
- **Creates / modifies:** `libs/capture-math/**`, `libs/recording-model/**`
- **Covers:** F-CAP-*, F-RGN-*, F-PIN-*, F-REC-* unit side
- **Open trace gaps:** unit 10 · E2E/visual 16 (`cargo xtask trace --card R2-16 --verbose`)
- **Acceptance (phase file):** [ ] All `$TS` cases pass
- **Verify:** `cargo test -p sx-capture-math -p sx-recording-model`
- **Next:** Port the 10 unit gaps (FS-05-*) and the unread modules: `recording/options-model`, `setup-bar`, `windows`, `mac-screen`, `recorder-tray`, `backend`, pin geometry (`pin/*`), `capture/with-cursor`.

#### R3-11 · Effects: Filters batch 4 (31)

- **State:** `partial` · **Fit:** any · **Size:** L · **READY**
- **STATUS note:** batch 4 effects + 26 tests pass; goldens replay; handoffs/R3-11.md MISSING (review 2026-11-27)
- **Port from:** as R3-08, batch 4
- **Creates / modifies:** batch-4 files, block `filters-4`
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R3-11 --verbose`)
- **Acceptance (phase file):** as R3-05 (`… -- filters_4`)
- **Next:** Write `handoffs/R3-11.md` from the code and tests (what exists, verification table); then mark done if trace is green.

#### R3-12 · Effects: Filters batch 5 (29)

- **State:** `partial` · **Fit:** any · **Size:** L · **READY**
- **STATUS note:** batch 5: 22 tests; golden replay ignored: stained_glass_border, starfield_border, windows11_window(max) differ from oracle; handoffs/R3-12.md MISSING
- **Port from:** as R3-08, batch 5
- **Creates / modifies:** batch-5 files, block `filters-5`
- **Open trace gaps:** unit 0 · E2E/visual 1 (`cargo xtask trace --card R3-12 --verbose`)
- **Acceptance (phase file):** as R3-05 (`… -- filters_5`)
- **Next:** Write `handoffs/R3-12.md`; fix or formally record (owner sign-off) the 3 golden diffs `stained_glass_border`, `starfield_border`, `windows11_window(max)`; un-ignore `every_effect_matches_the_oracle_goldens`.

#### R3-13 · Legacy `ImageEffectsLib` effects (51), 1:1

- **State:** `partial` · **Fit:** any · **Size:** L · **READY**
- **STATUS note:** 51 legacy effects registered, 57 tests; parts 1-3 have no $ORIG goldens except Part 2 Outline; pixel parity NOT VERIFIED
- **Port from:** `$TS …/image-effects/legacy/` + tests; `$ORIG ShareX.ImageEffectsLib/*` (D15)
- **Creates / modifies:** `libs/effects/src/legacy/**`, block `legacy`
- **Covers:** F-FX-* unit side
- **Open trace gaps:** unit 0 · E2E/visual 1 (`cargo xtask trace --card R3-13 --verbose`)
- **Acceptance (phase file):** [ ] 51 effects within tolerance; every legacy preset fixture renders equal
- **Verify:** `cargo test -p sx-effects -- legacy`
- **Next:** local-win: export `$ORIG` goldens for legacy effects parts 1–3; replay test; pixel parity verdict per effect.

#### R3-16 · `libs/editor-core`: tools, interaction state machine, history, image operations

- **State:** `partial` · **Fit:** any · **Size:** L · **READY**
- **STATUS note:** editor-core core, geometry, options, toolbar: 78 tests; F-ED-29 trace gap
- **Port from:** `$TS packages/core/src/features/editor/{editor-core,tools,handles,history,image-operations,hotkeys,tool-options,session,effects-browser,events}.ts` + tests; `$ORIG ShareX.ImageEditor/Core/{Editor,History}`
- **Creates / modifies:** `libs/editor-core/**`
- **Covers:** F-ED-*, FS-14-* (editor logic) unit side
- **Open trace gaps:** unit 4 · E2E/visual 18 (`cargo xtask trace --card R3-16 --verbose`)
- **Acceptance (phase file):** [ ] All `$TS` editor cases pass; FS-14 unit scenarios tagged
- **Verify:** `cargo test -p sx-editor-core`
- **Next:** Port: tool state machine, tool options (14 `$TS` cases), image operations, `EditorCore` (49 cases), effect-browser grouping; close F-ED-29. R6-01 is blocked until this is done.

#### R3-18 · Imaging benchmarks and budgets

- **State:** `todo` · **Fit:** local-any · **Size:** S · **READY** (partial deps: R3-11, R3-12, R3-13, R3-16)
- **Port from:** `$TS packages/core/bench/*` (or `apps/desktop/bench` imaging rows), `$TS docs/issue/001_editor-realtime-performance.md`
- **Creates / modifies:** `libs/{effects,annotations,editor-core,codecs}/benches/*.rs` (criterion), `xtask/src/budget.rs` rows
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R3-18 --verbose`)
- **Acceptance (phase file):** [ ] Budgets of the phase gate met on the reference machine; numbers in the handoff next to `$TS` numbers
- **Verify:** `cargo bench -p sx-effects` · `cargo xtask budget --imaging`
- **Next:** **Start now.** Criterion benches + `xtask/budgets/imaging.toml` + `cargo xtask budget` (App. E §B).

#### R4-05 · `jobs` feature: the job table and dispatch of the 81 jobs

- **State:** `partial` · **Fit:** any · **Size:** M · **READY**
- **STATUS note:** macOS arm64; see handoffs/R4-05.md
- **Port from:** `$TS packages/core/src/services/job-service.ts`, `features/jobs/`, tests `services/job*`; `docs/flow/04-job-dispatch.md`
- **Creates / modifies:** `features/domain/jobs/**`
- **Covers:** F-HK-* (job rows), FS-04-* unit side
- **Open trace gaps:** unit 0 · E2E/visual 3 (`cargo xtask trace --card R4-05 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` tests ported; FS-04 tagged; every `JobKind` has a handler or is in the `NotYetPorted` list with its card
- **Verify:** `cargo test -p sx-feature-jobs`
- **Next:** Composition wiring (`HandlerTable::fill_from`, `jobs.configure` from settings) inside the R4-12 catalog; `unhandled_jobs.rs` allow-list test (App. C §I1).

#### R4-08 · `tasks` C: file and text jobs, completion, clipboard formats, delete rule

- **State:** `partial` · **Fit:** any · **Size:** M · **READY**
- **STATUS note:** 24 tests, I17; upload-then-delete needs R7-05
- **Port from:** `$TS packages/core/src/services/{task-completion,clipboard-service,destination-actions}.ts`, tests; `docs/flow/06` §file jobs, `07` §completion, `16`
- **Creates / modifies:** `features/domain/tasks/src/steps/{file,text,complete}.rs`
- **Covers:** F-TASK-*, F-PIPE-*, FS-07-*, FS-16-* unit side
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R4-08 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` tests ported; FS-07/16 tagged; I17 property test
- **Verify:** `cargo test -p sx-feature-tasks -- file text complete`
- **Next:** Upload-then-delete success path after R7-05.

#### R4-12 · Headless composition and `sharex-cli` skeleton

- **State:** `todo` · **Fit:** any · **Size:** M · **READY** (partial deps: R4-05, R4-08)
- **Port from:** `$TS apps/cli/src/{main,cli,context,services}.ts`
- **Creates / modifies:** `features/catalog/**`, `apps/cli/**` (`commands`, `inspect`, `config path`), `apps/cli/tests/`
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R4-12 --verbose`)
- **Acceptance (phase file):** [ ] `assert_cmd` tests for the three commands
- **Verify:** `cargo test -p sharex-cli`
- **Next:** **Step B-1, the first step of the run-first path (main §3.2.2).** `features/catalog` (`all()` in install order) + `apps/cli` (`commands`, `inspect`, `config path`, exit codes, `--json`) with `assert_cmd` tests (App. C §I1).

#### R4-13 · Composition and robustness tests; flow scenario sweep (unit side)

- **State:** `todo` · **Fit:** any · **Size:** M · **READY** (partial deps: R4-05, R4-08)
- **Port from:** `$TS packages/core/test/services/*` cross-service scenarios, `docs/flow/*` test-scenario tables
- **Creates / modifies:** `features/catalog/tests/{chains,robustness,invariants}.rs`
- **Covers:** FS-01..04, 06, 07, 16, 17 unit side (the ones not covered by a single feature)
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R4-13 --verbose`)
- **Acceptance (phase file):** [ ] `cargo xtask trace` shows no unit gap for ids owned by R4 cards
- **Verify:** `cargo test -p sx-feature-catalog`
- **Next:** Composition robustness, FS flow sweep, restart round trips, `$TS` desktop-test ports (App. C §I2–I5).

#### R5-01 · Native platform A: files, paths, launcher, processes, sound, single instance, policies, dialogs, history DB

- **State:** `partial` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **READY** (partial deps: R0-12, R1-10, R1-11)
- **STATUS note:** macOS only: native shell, 30 tests with native-tests; Windows/Linux NOT VERIFIED
- **Port from:** `$TS packages/node/src/{node-file-system,node-file-sources,node-process-launcher,node-clock,node-random,node-hasher,policy-source,sqlite-history-store,file-log-sink,parcel-file-watcher}.ts`, `$TS apps/desktop/src/main/{single-instance,adapters/sound-player,adapters/printer}.ts`
- **Creates / modifies:** `crates/platform/src/native/{common,windows,macos,linux}/…` for the listed traits
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R5-01 --verbose`)
- **Acceptance (phase file):** [ ] Native contract suites green on 3 OSes
- **Verify:** `cargo test -p sx-platform --features native-tests -- --ignored`
- **Next:** Windows and Linux backends of native A (files, paths, launcher, processes, sound, single instance, policies, dialogs, history DB); same contract suites with `--features native-tests`.

#### R5-02 · Native platform B: displays, screen capture, cursor, wallpaper (incl. Wayland portal)

- **State:** `partial` · **Fit:** local-mac and local-win and local-linux (+ Wayland) · **Size:** L · **READY** (partial deps: R0-10, R1-11)
- **STATUS note:** macOS only: displays, capture, cursor, wallpaper, windows, permissions, clipboard
- **Port from:** `$TS apps/desktop/src/main/adapters/{screen-capturer,native-display-grabber,displays,cursor-source,wallpaper-reader}.ts`, `capture-warmup.ts`, `wallpaper-png.ts`, `native/macos/sharex-helper.swift` (`captureDisplays`, `cursor`, `warmCapture`), `adapters/windows-helper-script.ts`
- **Creates / modifies:** `crates/platform/src/native/*/{displays,capture,cursor,wallpaper}.rs`
- **Open trace gaps:** unit 0 · E2E/visual 4 (`cargo xtask trace --card R5-02 --verbose`)
- **Acceptance (phase file):** [ ] Contract suite natively; pixel-exact crop on 2 mixed-DPI displays (manual evidence attached); grab timings in the handoff
- **Verify:** native contract tests per OS
- **Next:** Windows (DXGI/GDI) and Linux (X11 + xdg-desktop-portal ScreenCast) capture; ScreenCaptureKit window capture on macOS.

#### R5-03 · Native platform C: windows, input, permissions, clipboard

- **State:** `partial` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **READY** (partial deps: R1-11)
- **STATUS note:** macOS only; InputHooks, control_at not implemented
- **Port from:** `$TS apps/desktop/src/main/adapters/{window-inspector,input-synthesizer,permission-inspector,electron-clipboard,native-helper}.ts`, `sharex-helper.swift` (`listWindows`, `activeWindow`, `elementAt`, `inspectWindow`, `activate`, `setCursor`, `scroll`, `key`, `mouseState`, `accessibility`), `windows-helper-script.ts`, `docs/reseach/spikes/s5-macos-platform.md`
- **Creates / modifies:** `crates/platform/src/native/*/{windows,input,permissions,clipboard}.rs`
- **Open trace gaps:** unit 1 · E2E/visual 5 (`cargo xtask trace --card R5-03 --verbose`)
- **Acceptance (phase file):** [ ] Native contract suites; window detection works on a browser window per OS (manual evidence)
- **Verify:** native contract tests per OS
- **Next:** macOS `InputHooks`, `control_at`, top-most/borderless/opacity; Windows/Linux; 1 unit gap.

#### R5-04 · Native platform D: global hotkeys, tray, secure store

- **State:** `partial` · **Fit:** local-mac and local-win and local-linux · **Size:** M · **READY** (partial deps: R0-12, R1-10, R1-11)
- **STATUS note:** macOS only: desktop shell, single instance, tray, hotkey conflict
- **Port from:** `$TS apps/desktop/src/main/{adapters/electron-global-hotkeys,tray,tray-logo,electron-secure-store}.ts`, `packages/node/src/node-secrets-cipher.ts`
- **Creates / modifies:** `crates/platform/src/native/*/{hotkeys,tray,secure_store}.rs`
- **Open trace gaps:** unit 0 · E2E/visual 3 (`cargo xtask trace --card R5-04 --verbose`)
- **Acceptance (phase file):** [ ] Native contract suites; hotkey "in use" reported per binding
- **Verify:** native contract tests per OS
- **Next:** Real hotkey press and tray through the shell main thread (needs R5-06); Windows message pump + Credential Manager; Linux tray + Secret Service.

#### R5-05 · `crates/ui-kit`: theme tokens, fonts, icons, widgets, accessibility ids

- **State:** `partial` · **Fit:** any · **Size:** L · **READY** (partial deps: R0-13)
- **STATUS note:** theme, fonts, icons, a11y ids, Button/Checkbox/Switch/ProgressBar; kit_tests.rs not wired yet
- **Port from:** `docs/design/v2/sharex-design.html`, `docs/design/v2/icons/`, `docs/design/design-system.md`, `docs/design/components.md`, `$TS tools/{sync-design,sync-icons}.mjs`, `$TS packages/ui-dom/src/primitives/*`
- **Creates / modifies:** `crates/ui-kit/**`, `xtask/src/gen_theme.rs`, `assets/{fonts,icons}/`
- **Covers:** component rows of `docs/design/components.md` (in-process tests)
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R5-05 --verbose`)
- **Acceptance (phase file):** [ ] `egui_kittest` tests for every widget state and variant; generated files up to date
- **Verify:** `cargo test -p sx-ui-kit` · `cargo xtask gen-theme --check`
- **Next:** **Moved after the app runs: step B-8a** (the skeleton B-1..B-7 uses only the 3 existing widgets). Widgets: IconButton, Radio, TextField, NumberField, Select, Slider, Tabs, Menu/ContextMenu, Dialog, AutoComplete, ColorInput, virtual List, LabeledSwitchRow, Capsule, Separator, Hint; compile `kit_tests.rs` (38 tests); `cargo xtask gen-theme --check`; OFL text in `assets/fonts` (App. B §3).

#### R5-06 · `crates/shell`: frame loop, viewports, intents, menus, toasts area, progress, prompts

- **State:** `todo` · **Fit:** local-any · **Size:** L · **READY** (partial deps: R0-10, R5-05)
- **Port from:** `$TS apps/desktop/src/main/windows/{registry,defaults,event-routing}.ts`, `main/{dialog-window,lazy-window,idle-release,window-host-release}.ts` (lessons), `ui-dom/src/windows/registry.ts`, `renderer/{app,main,lazy-window}.tsx`
- **Creates / modifies:** `crates/shell/**`
- **Open trace gaps:** unit 0 · E2E/visual 6 (`cargo xtask trace --card R5-06 --verbose`)
- **Acceptance (phase file):** [ ] Idle app does not repaint (frame counter flat for 10 s); hidden viewports never draw; in-process tests for menus generation
- **Verify:** `cargo test -p sx-shell`
- **Next:** **Split:** B-3 (minimal: frame loop, `main` viewport, waker, idle; no R5-05 dependency) and B-8b (the rest). `crates/shell`: frame loop, viewport registry with the 69 `$TS` window kinds, intents, menus from command metadata, toasts area, progress, prompts, determinism (e2e). Hosts S-COM-01..05 (App. B).

#### R5-07 · Control channel, E2E client and harness

- **State:** `todo` · **Fit:** local-any · **Size:** L · **BLOCKED by R5-06**
- **Port from:** `$TS apps/desktop/src/main/{test-api,test-hooks,e2e-dialogs,e2e-http,e2e-logs,test-uploads}.ts`, `$TS apps/desktop/e2e/{support/*,harness.test.ts}` (harness, session, pipeline, mock-server, settings-sweep, visual, recording, png), `$TS apps/desktop/e2e/E2E-REPORT.md`
- **Creates / modifies:** `crates/control/**`, `crates/e2e-client/**`, `crates/test-support/src/servers/**` (mock upload, FTP, SFTP servers; re-exported by `e2e-client`), `xtask/src/e2e.rs` (`cargo xtask e2e [--filter <suite>] [--visual] [--audit]`), `docs/control-protocol.md`, `apps/desktop/tests/e2e/{main.rs,support/}`, `apps/desktop/tests/e2e/E2E-REPORT.md` (new, Rust)
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R5-07 --verbose`)
- **Acceptance (phase file):** [ ] A smoke E2E (`$TS smoke.test.ts` equivalent) passes on 3 OSes in CI
- **Verify:** `cargo xtask e2e --filter smoke`
- **Next:** **Steps B-5 (control, after B-4) and B-6 (client and runner).** `crates/control` + `crates/e2e-client` + `cargo xtask e2e` + `apps/desktop/tests/e2e/E2E-REPORT.md` (App. D §2–§5).

#### R5-08 · `apps/desktop` composition root and start-up sequence

- **State:** `todo` · **Fit:** local-any · **Size:** M · **BLOCKED by R4-12, R5-06**
- **Port from:** `$TS apps/desktop/src/main/{index,startup,create-services,deferred-start,intents,intent-handlers,service-map,session-end,login-item,error-reporter,perf-trace}.ts`; `docs/flow/01-app-lifecycle.md`
- **Creates / modifies:** `apps/desktop/src/{main,compose,config,logging,launch,e2e_fakes}.rs`
- **Covers:** F-APP-*, FS-01-* (start-up rows) unit side
- **Open trace gaps:** unit 13 · E2E/visual 17 (`cargo xtask trace --card R5-08 --verbose`)
- **Acceptance (phase file):** [ ] `-silent`, `-portable`, `-sandbox`, `-multi` behave as `$TS` (checked in R5-16); start → tray within budget on the reference machines
- **Verify:** `cargo run -p sharex -- -silent` · `cargo xtask e2e --filter lifecycle`
- **Next:** **Split:** B-2 (native `Platform` for macOS) and B-4 (the `sharex` binary runs). `apps/desktop` (`main.rs`, `compose.rs` §9.1 start-up order, `config.rs` flags, `e2e_fakes.rs`); port `$TS` `startup-order`, `startup`, `deferred-start` tests; first E2E slice (App. D §6).

#### R5-09 · Tray, tray menu and main window

- **State:** `todo` · **Fit:** local-any · **Size:** L · **BLOCKED by R5-08**
- **Port from:** `$TS ui-dom/src/main-window/*`, `apps/desktop/src/main/{tray-menu,menu-model,menu-actions,mac-menus,win-menus,app-menu-mac,app-menu-win,main-window,task-thumbnail,picture-size,picture-scaler-electron}.ts`; `docs/design/screens/01-app-shell.md` S-SHELL-01..04; `docs/flow/19-main-window-and-tray.md`
- **Creates / modifies:** `features/domain/{main-window,tray}/**`
- **Covers:** S-SHELL-01..04, F-UI-*, FS-19-*
- **Open trace gaps:** unit 11 · E2E/visual 42 (`cargo xtask trace --card R5-09 --verbose`)
- **Acceptance (phase file):** [ ] Control checklists of S-SHELL-01..04 drawn; ids present; tests per state
- **Verify:** `cargo test -p sx-feature-main-window -p sx-feature-tray`
- **Next:** `features/domain/{main-window,tray}` with S-SHELL-01..04 and S-NEW-05; kittest per state; 11 unit gaps (F-APP-10/11, F-CAP-01/07, …).

#### R5-10 · `capture` feature: every capture kind

- **State:** `todo` · **Fit:** local-any · **Size:** L · **READY** (partial deps: R2-16, R4-05, R5-02, R5-03)
- **Port from:** `$TS packages/core/src/services/{capture-service,screen-color-picker-service}.ts` (capture part), `apps/desktop/src/main/{capture-targets-cache,frozen-tool-windows}.ts`, tests; `docs/flow/05-capture.md`
- **Creates / modifies:** `features/domain/capture/**` (behaviour)
- **Covers:** F-CAP-*, FS-05-* (non-overlay) unit side
- **Open trace gaps:** unit 19 · E2E/visual 26 (`cargo xtask trace --card R5-10 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` capture-service tests ported
- **Verify:** `cargo test -p sx-feature-capture`
- **Next:** **Headless part can start now:** `features/domain/capture` commands for every capture kind on the fake capturer (19 unit gaps F-CAP-*, FS-05-*). The overlay is R5-11.

#### R5-11 · Region capture overlay (and annotations during capture)

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **BLOCKED by R5-06, R5-10**
- **Port from:** `$TS apps/desktop/src/main/overlays/*`, `ui-dom/src/capture/region-overlay/*`, `apps/desktop/src/overlay/main.tsx`; `docs/design/screens/02-capture-and-recording.md` S-CAP-01; `docs/flow/05` §overlay
- **Creates / modifies:** `features/domain/capture/src/ui/{overlay,magnifier,info_text,annotate}.rs`
- **Covers:** S-CAP-01, F-RGN-*, FS-05-* (overlay rows)
- **Open trace gaps:** unit 17 · E2E/visual 23 (`cargo xtask trace --card R5-11 --verbose`)
- **Acceptance (phase file):** [ ] In-process tests for every state; hotkey → overlay < 150 ms measured per OS
- **Verify:** `cargo test -p sx-feature-capture --features ui` · perf mark `SHAREX_PERF=1`
- **Next:** Region overlay (S-CAP-01) per display viewport, annotations during capture; 17 unit gaps F-RGN-*; latency budget from RS1.

#### R5-12 · Pipeline dialogs, toasts and sounds

- **State:** `todo` · **Fit:** local-any · **Size:** L · **BLOCKED by R5-06**
- **Port from:** `$TS ui-dom/src/pipeline/*`, `ui-dom/src/notification/toast.tsx`, `apps/desktop/src/main/{notifications,adapters/toast-notifier,adapters/task-interaction,adapters/status-notifier}.ts`, `renderer/{toast-window,sound-host}.tsx`; screens S-SHELL-08, S-SHELL-12, S-PIPE-01, S-PIPE-04, S-COM-10
- **Creates / modifies:** `features/domain/tasks/src/ui/**`, `features/core/notifications/src/ui/**`
- **Covers:** S-SHELL-08, S-SHELL-12, S-PIPE-01, S-PIPE-04, S-COM-10, F-TASK-* (UI)
- **Open trace gaps:** unit 11 · E2E/visual 36 (`cargo xtask trace --card R5-12 --verbose`)
- **Acceptance (phase file):** [ ] In-process tests for every dialog state
- **Verify:** `cargo test -p sx-feature-tasks --features ui`
- **Next:** Pipeline dialogs S-PIPE-*, toast S-COM-10 / S-SHELL-08, sounds; 11 unit gaps.

#### R5-13 · Application settings window

- **State:** `todo` · **Fit:** local-any · **Size:** L · **BLOCKED by R5-06**
- **Port from:** `$TS ui-dom/src/settings/{application,kit,import-report}/*`, `renderer/settings-window.tsx`, `apps/desktop/src/main/{settings-window-host,runtime-settings-host}.ts`; screens S-SET-01, S-SET-01a
- **Creates / modifies:** `features/core/settings/src/ui/application/**`, settings page contributions
- **Covers:** S-SET-01, S-SET-01a, F-SET-* (UI)
- **Open trace gaps:** unit 1 · E2E/visual 9 (`cargo xtask trace --card R5-13 --verbose`)
- **Acceptance (phase file):** [ ] Every control bound to its key; in-process tests per page
- **Verify:** `cargo test -p sx-feature-settings --features ui`
- **Next:** Application settings S-SET-01 + import S-NEW-03/04; settings pages contributed by features.

#### R5-14 · Task settings, hotkey (workflow) settings, action editor

- **State:** `todo` · **Fit:** local-any · **Size:** L · **BLOCKED by R5-13**
- **Port from:** `$TS ui-dom/src/settings/{task,workflows}/*`; screens S-SET-02, S-SET-02a..d, S-SET-03
- **Creates / modifies:** `features/domain/workflows/src/ui/**`, `features/domain/hotkeys/src/ui/**`, task settings pages
- **Covers:** S-SET-02, S-SET-02a..d, S-SET-03
- **Open trace gaps:** unit 0 · E2E/visual 9 (`cargo xtask trace --card R5-14 --verbose`)
- **Acceptance (phase file):** [ ] In-process tests per section
- **Verify:** `cargo test -p sx-feature-workflows -p sx-feature-hotkeys --features ui`
- **Next:** Task settings, workflow/hotkey settings, action editor (S-SET-*).

#### R5-15 · Onboarding and permissions checklist, start screen, about, debug log

- **State:** `todo` · **Fit:** local-mac + local-any · **Size:** M · **BLOCKED by R5-06**
- **Port from:** `$TS ui-dom/src/{onboarding,app-windows}/*`, `renderer/onboarding-window.tsx`; screens S-SHELL-05..07, S-NEW-01, S-NEW-02 (`docs/design/screens/13-rebuild-only.md`); `docs/issue/004` (macOS permission reset guidance)
- **Creates / modifies:** `features/core/{permissions,logs}/src/ui/**`, start screen + about in `main-window`
- **Covers:** S-SHELL-05..07, S-NEW-01, S-NEW-02
- **Open trace gaps:** unit 3 · E2E/visual 10 (`cargo xtask trace --card R5-15 --verbose`)
- **Acceptance (phase file):** [ ] In-process tests per state
- **Verify:** `cargo test -p sx-feature-permissions --features ui`
- **Next:** Onboarding S-NEW-01/02, start screen S-SHELL-05, about S-SHELL-06, debug log S-SHELL-07.

#### R5-16 · E2E: lifecycle, single instance, settings files, common dialogs

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **BLOCKED by R5-07, R5-08, R5-13, R5-15**
- **Port from:** `$TS apps/desktop/e2e/{app-lifecycle,smoke,startup-features,log-file,login-launch,settings-lifecycle,settings-secrets,import-wizard,overlay-crash-recovery,common-dialogs,common-windows,cov-c-backup,cov-c-import-integrations,cov-d-dialogs,w3-int-launch}.test.ts` and their E2E-REPORT sections; see test-migration.md §3
- **Creates / modifies:** `apps/desktop/tests/e2e/lifecycle/*.rs`, E2E-REPORT sections
- **Covers:** FS-01-*, FS-02-*, S-SHELL-05..07, S-COM-01..05 (E2E side)
- **Open trace gaps:** unit 7 · E2E/visual 34 (`cargo xtask trace --card R5-16 --verbose`)
- **Acceptance (phase file):** [ ] Case count ≥ the `$TS` count for these files; green on 3 OSes; trace enforce for owned ids
- **Verify:** `cargo xtask e2e --filter lifecycle`
- **Next:** **Split:** B-7 (first slice: harness, smoke, app-lifecycle, log-file; needs only R5-07 and R5-08) and B-19 (the rest). Port 26 `$TS` E2E files / 115 cases (App. D §7).

#### R5-17 · E2E: hotkeys, workflows and every job's entry path

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **BLOCKED by R5-07, R5-08, R5-14**
- **Port from:** `$TS apps/desktop/e2e/{jobs,hotkeys-startup,settings-hotkeys,settings-workflows,cov-c-hotkeys,w3-int-hotkeys,w3-mac-jobs}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/hotkeys/*.rs`
- **Covers:** FS-03-*, FS-04-*, S-SET-03 (E2E side)
- **Open trace gaps:** unit 0 · E2E/visual 14 (`cargo xtask trace --card R5-17 --verbose`)
- **Acceptance (phase file):** as R5-16 (`--filter hotkeys`); jobs whose handlers arrive in later phases are tagged `pending(R?-??)` in the suite and re-enabled by that card
- **Next:** Port 7 files / 28 cases.

#### R5-18 · E2E: capture kinds and region overlay

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **BLOCKED by R5-07, R5-11**
- **Port from:** `$TS apps/desktop/e2e/{capture-kinds,capture-overlay,capture-windows,capture-warmup,capture-flags,capture-effect-presets,region-capture-annotate,overlay-lazy-annotation,picture-size,w3-int-capture,visual-capture}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/capture/*.rs`, `visual/<os>/s-cap-01.*`
- **Covers:** FS-05-*, S-CAP-01 (E2E side)
- **Open trace gaps:** unit 10 · E2E/visual 15 (`cargo xtask trace --card R5-18 --verbose`)
- **Acceptance (phase file):** as R5-16 (`--filter capture`) + overlay latency assertion
- **Next:** Port 11 files / 79 cases.

#### R5-19 · E2E: after-capture pipeline, queue, notifications, task actions

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **BLOCKED by R5-07, R5-12**
- **Port from:** `$TS apps/desktop/e2e/{pipeline-flows,pipeline-dialogs,pipeline-capture-flags,interaction-dialogs,task-actions,task-completion,task-drop-remove,task-grid-pictures,task-tiles,task-toast-actions,shell-toast,cov-c-pipeline,cov-d-toast-viewer,permission-toast,visual-pipeline}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/pipeline/*.rs`
- **Covers:** FS-06-*, FS-07-*, FS-16-*, S-PIPE-01, S-PIPE-04, S-SHELL-08, S-SHELL-12, S-COM-10 (E2E side)
- **Open trace gaps:** unit 4 · E2E/visual 34 (`cargo xtask trace --card R5-19 --verbose`)
- **Acceptance (phase file):** as R5-16 (`--filter pipeline`); upload-dependent cases `pending(R7-16)`
- **Next:** Port 14 files / 120 cases.

#### R5-20 · E2E: main window, menus, tray (actions toolbar and drop window when they land)

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **BLOCKED by R5-07, R5-09**
- **Port from:** `$TS apps/desktop/e2e/{main-window,shell-main-window,shell-tray-menu,shell-app-windows,shell-quick-windows,shell-toolbar-drop,app-windows,cov-d-main-window,cov-d-empty-states,cov-d-start-screen,cov-e-navigation,cov-c-toolbar,visual-shell}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/shell/*.rs`
- **Covers:** FS-19-*, S-SHELL-01..04, S-SHELL-09..13 (E2E side; 09/10/13 `pending(R9-07)`, 11 `pending(R7-13)`)
- **Open trace gaps:** unit 3 · E2E/visual 18 (`cargo xtask trace --card R5-20 --verbose`)
- **Acceptance (phase file):** as R5-16 (`--filter shell`)
- **Next:** Port 11 files / 88 cases.

#### R5-21 · E2E: application, task and workflow settings windows

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **BLOCKED by R5-07, R5-13, R5-14**
- **Port from:** `$TS apps/desktop/e2e/{settings-application,settings-application-sweep,settings-task,settings-task-sweep,settings-fanout,settings-appearance,runtime-settings,cov-c-application-settings,cov-c-task-editors,cov-c-onboarding,onboarding,checklist-page,w3-int-settings,w3-mac-permissions,visual-settings}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/settings/*.rs`
- **Covers:** S-SET-01, S-SET-01a, S-SET-02, S-SET-02a..d, S-NEW-01, S-NEW-02, settings keys with UI controls (E2E side)
- **Open trace gaps:** unit 0 · E2E/visual 6 (`cargo xtask trace --card R5-21 --verbose`)
- **Acceptance (phase file):** as R5-16 (`--filter settings`); the settings sweep (change → restart → kept → behaviour) runs over every key with a control
- **Next:** Port 12 files / 51 cases.

#### R6-01 · Editor viewport host: canvas, render cache, interaction, document lifecycle

- **State:** `todo` · **Fit:** local-any · **Size:** L · **BLOCKED by R5-06, R5-08**
- **Port from:** `$TS ui-dom/src/editor/{canvas,interactions,session,editor-view.tsx}`, `apps/desktop/src/main/{editor-host,editor-sessions,editor-transcode,editor-window-size}.ts`, `renderer/editor-window.tsx`; `$TS docs/issue/001_editor-realtime-performance.md`
- **Creates / modifies:** `features/domain/editor/**`
- **Covers:** F-ED-*, FS-14-* (canvas/interaction rows), S-ED-01
- **Open trace gaps:** unit 1 · E2E/visual 24 (`cargo xtask trace --card R6-01 --verbose`)
- **Acceptance (phase file):** [ ] Budget met on the issue-001 scene (bench in the handoff); in-process tests
- **Verify:** `cargo test -p sx-feature-editor --features ui` · `cargo bench -p sx-feature-editor`
- **Next:** Editor viewport host on `editor-core` (needs R3-16 done): canvas, render cache, interaction, document lifecycle (S-ED-01).

#### R6-02 · Editor toolbars, tool options, pickers, context menu, toolbar customisation

- **State:** `todo` · **Fit:** local-any · **Size:** L · **BLOCKED by R6-01**
- **Port from:** `$TS ui-dom/src/editor/{toolbar,options,pickers}/*`, `use-editor-options.ts`; screens S-ED-*
- **Creates / modifies:** `features/domain/editor/src/ui/{toolbar,options,pickers,context_menu}.rs`
- **Covers:** S-ED-* (toolbar/picker sections), F-ED-*
- **Open trace gaps:** unit 1 · E2E/visual 25 (`cargo xtask trace --card R6-02 --verbose`)
- **Acceptance (phase file):** [ ] In-process tests per state
- **Verify:** `cargo test -p sx-feature-editor --features ui -- toolbar`
- **Next:** Toolbars, tool options, pickers (S-ED-05/06/07/08), context menu, toolbar customisation.

#### R6-03 · Editor image operations and effects in the editor

- **State:** `todo` · **Fit:** local-any · **Size:** M · **BLOCKED by R6-01**
- **Port from:** `$TS ui-dom/src/editor/{operations,effects}/*`
- **Creates / modifies:** `features/domain/editor/src/ui/{operations,effects_browser}.rs`
- **Covers:** S-ED-* (operations, effect browser), F-ED-*
- **Open trace gaps:** unit 0 · E2E/visual 4 (`cargo xtask trace --card R6-03 --verbose`)
- **Acceptance (phase file):** [ ] In-process tests; preview < 100 ms at 1080p
- **Verify:** `cargo test -p sx-feature-editor --features ui -- operations effects`
- **Next:** Image operations and effects in the editor.

#### R6-04 · Editor windows and entry points; Background panel

- **State:** `todo` · **Fit:** local-any · **Size:** M · **BLOCKED by R6-01**
- **Port from:** `$TS ui-dom/src/editor/background/*`, editor start screen and dialogs; `docs/flow/14-editor-and-image-flows.md`
- **Creates / modifies:** `features/domain/editor/src/ui/{windows,background,start}.rs`
- **Covers:** FS-14-* (entry rows), S-ED-* (start screen, dialogs, background panel), F-BEA-*
- **Open trace gaps:** unit 2 · E2E/visual 32 (`cargo xtask trace --card R6-04 --verbose`)
- **Acceptance (phase file):** [ ] In-process tests; annotate-in-task feature test (capture → edit → continue)
- **Verify:** `cargo test -p sx-feature-editor --features ui -- windows background`
- **Next:** Editor windows, entry points, start/new/exit dialogs (S-ED-02..04), background panel.

#### R6-05 · Image effects window and packager

- **State:** `todo` · **Fit:** local-any · **Size:** M · **BLOCKED by R5-06**
- **Port from:** `$TS ui-dom/src/image-effects/*`, `renderer/image-effects-window.tsx`, `apps/desktop/src/main/effects-windows.ts`; screens S-FX-*
- **Creates / modifies:** `features/domain/effects/**`
- **Covers:** S-FX-*, F-FX-*
- **Open trace gaps:** unit 1 · E2E/visual 7 (`cargo xtask trace --card R6-05 --verbose`)
- **Acceptance (phase file):** [ ] In-process tests per state
- **Verify:** `cargo test -p sx-feature-effects --features ui`
- **Next:** Image effects window + packager (S-FX-*).

#### R6-06 · Pin to screen and image viewer

- **State:** `todo` · **Fit:** local-any · **Size:** M · **BLOCKED by R5-06**
- **Port from:** `$TS ui-dom/src/{pin,image-viewer}/*`, `apps/desktop/src/main/{pin-windows,viewer-windows}.ts`, `packages/core/src/services/{pin-service,image-viewer-service}.ts`; screens S-PIN-*, S-VIEW-01
- **Creates / modifies:** `features/domain/{pin,viewer}/**`
- **Covers:** S-PIN-*, S-VIEW-01, F-PIN-*, F-VIEW-*
- **Open trace gaps:** unit 10 · E2E/visual 46 (`cargo xtask trace --card R6-06 --verbose`)
- **Acceptance (phase file):** [ ] In-process tests; the PinToScreen after-capture task enabled
- **Verify:** `cargo test -p sx-feature-pin -p sx-feature-viewer --features ui`
- **Next:** Pin to screen (S-PIN-*), image viewer (S-VIEW-01); 10 unit gaps (F-PIN-*, F-VIEW-*).

#### R6-07 · E2E: editor, effects window, pin, viewer

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **BLOCKED by R5-07, R6-01, R6-02, R6-03, R6-04, R6-05, R6-06**
- **Port from:** `$TS apps/desktop/e2e/{editor-*,image-effects-window,image-effects-operations,image-viewer,pin-to-screen,cov-d-image-effects,cov-d-pin-options,cov-e-editor-canvas,cov-e-editor-panels,visual-editor}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/editor/*.rs`
- **Covers:** FS-14-*, S-ED-*, S-FX-*, S-PIN-*, S-VIEW-01 (E2E side)
- **Open trace gaps:** unit 4 · E2E/visual 29 (`cargo xtask trace --card R6-07 --verbose`)
- **Acceptance (phase file):** as R5-16 (`cargo xtask e2e --filter editor`)
- **Next:** Port 21 files / 104 cases.

#### R7-01 · Native network clients: HTTP, FTP/FTPS, SFTP, SMTP, OAuth loopback, trust store

- **State:** `partial` · **Fit:** local-any · **Size:** L · **READY** (partial deps: R0-16, R1-11)
- **STATUS note:** native HTTP (ureq+rustls) and ftp/sftp/smtp/oauth modules compile; see handoff for verified parts
- **Port from:** `$TS packages/node/src/{node-http-client,ftp-client,sftp-client,smtp-client,loopback-oauth-receiver,remote-storage,ping}.ts`, `apps/desktop/src/main/{external-url,e2e-http}.ts`
- **Creates / modifies:** `crates/platform/src/native/common/net/**`, `docs/adr/0017-*.md`
- **Open trace gaps:** unit 10 · E2E/visual 13 (`cargo xtask trace --card R7-01 --verbose`)
- **Acceptance (phase file):** [ ] Contract suites against the local test servers of `crates/test-support/src/servers` (architect A.9) on 3 OSes
- **Verify:** `cargo test -p sx-platform --features native-tests -- --ignored net`
- **Next:** FTP/FTPS, SFTP, SMTP, OAuth loopback receiver, `NetworkStats`, E2E URL-rewrite hook (needed by App. D §3 mock HTTP), proxy and 307/308 tests; ADR 0017 first.

#### R7-02 · `libs/uploaders` framework: registry, types, filters, validation, errors

- **State:** `partial` · **Fit:** any · **Size:** M · **READY** (partial deps: R2-04, R2-08)
- **STATUS note:** macOS arm64; see handoffs/R7-02.md
- **Port from:** `$TS packages/core/src/features/uploaders/{registry,types,request,filters,validate,errors,progress,file-types}.ts`, `features/uploaders/destinations/define.ts`, tests `uploaders/`; `docs/reseach/destinations-audit.md`
- **Creates / modifies:** `libs/uploaders/src/{registry,types,filters,validate,errors,file_types}.rs`
- **Covers:** F-UP-*, F-DST-* (framework rows) unit side
- **Open trace gaps:** unit 11 · E2E/visual 15 (`cargo xtask trace --card R7-02 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` framework tests ported; 78 registry rows with their live/dead status
- **Verify:** `cargo test -p sx-uploaders -- framework`
- **Next:** Requester/stream/progress cases (with R2-08); 11 unit gaps F-UP-*.

#### R7-03 · `libs/sxcu`: custom uploader engine

- **State:** `partial` · **Fit:** any · **Size:** L · **READY** (partial deps: R2-08)
- **STATUS note:** see handoffs/R7-03.md
- **Port from:** `$TS packages/core/src/features/custom-uploader/` + tests `custom-uploader/` (9 files), `packages/node/src/node-regex-runner.ts`; `docs/flow/09-custom-uploader.md`; `$ORIG CustomUploader/*`
- **Creates / modifies:** `libs/sxcu/**`, `docs/adr/0016-*.md`
- **Covers:** F-CU-*, FS-09-* unit side
- **Open trace gaps:** unit 7 · E2E/visual 21 (`cargo xtask trace --card R7-03 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` cases ported; public corpus parses without panics (fuzz target `sxcu`)
- **Verify:** `cargo test -p sx-sxcu`
- **Next:** Fuzz target `sxcu`; mutation of `is_secret_name`; 7 unit gaps F-CU-*.

#### R7-04 · `upload` feature A: uploader config, accounts, OAuth flavours

- **State:** `todo` · **Fit:** any + human (app registrations) · **Size:** L · **READY** (partial deps: R7-01, R7-02)
- **Port from:** `$TS packages/core/src/services/{uploader-config-service,account-service,custom-uploader-service}.ts`, `apps/desktop/src/main/adapters/uploader-prompts.ts`, tests; `docs/flow/10-destinations-and-oauth.md`; ADR 0015 (X12)
- **Creates / modifies:** `features/domain/upload/src/{config,accounts,oauth}.rs`, `docs/adr/0015-*.md`
- **Covers:** F-UP-*, F-DST-* (accounts), FS-10-* unit side
- **Open trace gaps:** unit 17 · E2E/visual 20 (`cargo xtask trace --card R7-04 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` tests ported; FS-10 tagged
- **Verify:** `cargo test -p sx-feature-upload -- config oauth`
- **Next:** **Can start now.** `features/domain/upload` A: uploader config, accounts, OAuth flavours on fake HTTP + fake SecureStore; 17 unit gaps; ADR 0015.

#### R7-05 · `tasks` D: upload step and after-upload tasks

- **State:** `todo` · **Fit:** any · **Size:** L · **BLOCKED by R7-04**
- **Port from:** `$TS packages/core/src/services/{upload-service,upload-tasks-service,upload-windows-service}.ts`, `apps/desktop/src/main/test-uploads.ts`, tests; `docs/flow/08-upload.md`
- **Creates / modifies:** `features/domain/tasks/src/steps/upload/**`
- **Covers:** F-UP-*, FS-08-* unit side
- **Open trace gaps:** unit 29 · E2E/visual 59 (`cargo xtask trace --card R7-05 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` upload-service tests ported; FS-08 tagged
- **Verify:** `cargo test -p sx-feature-tasks -- upload`
- **Next:** `tasks` D: upload step, after-upload tasks, upload-then-delete (closes R4-08); 29 unit gaps F-UP-*, FS-08-*.

#### R7-06 · Destinations: image uploaders

- **State:** `todo` · **Fit:** any · **Size:** L · **READY** (partial deps: R7-02)
- **Port from:** `$TS …/uploaders/destinations/{imgur,image-hosts,immich,api-keys,oauth1-hosts}.ts` + tests + `fixtures/http/<destination>/`
- **Creates / modifies:** `libs/uploaders/src/destinations/<destination>.rs` (one per destination)
- **Covers:** F-DST-* (image rows) unit side
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R7-06 --verbose`)
- **Acceptance (phase file):** [ ] Every live image destination has passing exchange tests
- **Verify:** `cargo test -p sx-uploaders -- image`
- **Next:** **Can start now after R2-08 Requester.** Image hosts: F-DST-001..006 (6 ids) with `fixtures/http/<dest>/` exchanges.

#### R7-07 · Destinations: text uploaders

- **State:** `todo` · **Fit:** any · **Size:** M · **READY** (partial deps: R7-02)
- **Port from:** `$TS …/destinations/{text-hosts,gist,pastebin-syntax,private-bin}.ts` + tests + exchanges
- **Creates / modifies:** `libs/uploaders/src/destinations/*`
- **Covers:** F-DST-* (text rows)
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R7-07 --verbose`)
- **Acceptance (phase file):** as R7-06 (`-- text`)
- **Next:** Text hosts: F-DST-009..018 (10 ids).

#### R7-08 · Destinations: cloud A (Dropbox, OneDrive, Google Drive, Box)

- **State:** `todo` · **Fit:** any · **Size:** M · **READY** (partial deps: R7-02)
- **Port from:** `$TS …/destinations/{dropbox,onedrive,google-drive,box}.ts` + tests + exchanges
- **Creates / modifies:** `libs/uploaders/src/destinations/*`
- **Covers:** F-DST-* (cloud A rows)
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R7-08 --verbose`)
- **Acceptance (phase file):** as R7-06 (`-- cloud_a`), incl. chunked/resumable uploads
- **Next:** Cloud A: F-DST-021, 023, 024, 026 (Dropbox, OneDrive, Google Drive, Box).

#### R7-09 · Destinations: cloud B (S3 and compatible, GCS, Azure, Backblaze B2)

- **State:** `todo` · **Fit:** any · **Size:** M · **READY** (partial deps: R7-02)
- **Port from:** `$TS …/destinations/{amazon-s3,google-cloud-storage,azure-storage,backblaze-b2}.ts` + tests + exchanges
- **Creates / modifies:** `libs/uploaders/src/destinations/*`
- **Covers:** F-DST-* (cloud B rows)
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R7-09 --verbose`)
- **Acceptance (phase file):** as R7-06 (`-- cloud_b`), SigV4 vectors
- **Next:** Cloud B: F-DST-028..031 (S3, GCS, Azure, B2; SigV4 already in http-codec).

#### R7-10 · Destinations: self-hosted, simple and account-based file hosts

- **State:** `todo` · **Fit:** any · **Size:** L · **READY** (partial deps: R7-02)
- **Port from:** `$TS …/destinations/{file-hosts,account-hosts,owncloud,seafile,plik,streamable,mega,base58,xml}.ts` + tests + exchanges
- **Creates / modifies:** `libs/uploaders/src/destinations/*`
- **Covers:** F-DST-* (file-host rows)
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R7-10 --verbose`)
- **Acceptance (phase file):** as R7-06 (`-- file_hosts`)
- **Next:** File hosts: F-DST-025, 027, 032..047 (18 ids).

#### R7-11 · Destinations: FTP, email, shared folder, YouTube; URL shorteners; sharing services

- **State:** `todo` · **Fit:** any · **Size:** L · **READY** (partial deps: R7-02)
- **Port from:** `$TS …/destinations/{ftp,email,shared-folder,youtube,shorteners,sharing}.ts` + tests + exchanges
- **Creates / modifies:** `libs/uploaders/src/destinations/*`
- **Covers:** F-DST-*, F-UP-17, F-UP-18 unit side
- **Open trace gaps:** unit 2 · E2E/visual 6 (`cargo xtask trace --card R7-11 --verbose`)
- **Acceptance (phase file):** as R7-06 (`-- ftp email youtube shorteners sharing`)
- **Next:** F-DST-022 (FTP), 048..050 (email/shared folder/YouTube), 052..064 (shorteners), 066..077 (sharing) = 29 ids; S-DEST-03/04 logic.

#### R7-12 · Destination settings window and custom uploader settings window

- **State:** `todo` · **Fit:** local-any · **Size:** L · **BLOCKED by R5-13, R7-04**
- **Port from:** `$TS ui-dom/src/settings/{destinations,custom-uploaders}/*`; screens S-DEST-*, S-CU-01, S-CU-01a
- **Creates / modifies:** `features/domain/upload/src/ui/{destinations,custom_uploaders}/**`
- **Covers:** S-DEST-*, S-CU-01, S-CU-01a
- **Open trace gaps:** unit 5 · E2E/visual 13 (`cargo xtask trace --card R7-12 --verbose`)
- **Acceptance (phase file):** [ ] In-process tests per state
- **Verify:** `cargo test -p sx-feature-upload --features ui`
- **Next:** Destination settings + custom uploader settings windows (S-DEST-01/02, S-CU-01/01a, S-DEST-06).

#### R7-13 · Upload windows and entry points

- **State:** `todo` · **Fit:** local-any · **Size:** L · **BLOCKED by R5-12, R7-05**
- **Port from:** `$TS ui-dom/src/upload/*`, `apps/desktop/src/main/{upload-windows,drop-window,open-file,cloud-folder,file-head}.ts`; screens S-UPL-*, S-PIPE-02, S-PIPE-03, S-PIPE-05, S-PIPE-06, S-SHELL-11
- **Creates / modifies:** `features/domain/upload/src/ui/windows/**`
- **Covers:** S-UPL-*, S-PIPE-02/03/05/06, S-SHELL-11
- **Open trace gaps:** unit 12 · E2E/visual 29 (`cargo xtask trace --card R7-13 --verbose`)
- **Acceptance (phase file):** [ ] In-process tests per state
- **Verify:** `cargo test -p sx-feature-upload --features ui -- windows`
- **Next:** Upload windows (S-UPL-*, S-PIPE-02/03/05/06, S-SHELL-11, S-DEST-03/04/05, S-NEW-10).

#### R7-14 · History window and image history window

- **State:** `todo` · **Fit:** local-any · **Size:** M · **BLOCKED by R5-06**
- **Port from:** `$TS ui-dom/src/history/*`; screens S-HIST-01, S-HIST-02
- **Creates / modifies:** `features/domain/history/src/ui/**`
- **Covers:** S-HIST-01, S-HIST-02, F-HIST-*
- **Open trace gaps:** unit 5 · E2E/visual 24 (`cargo xtask trace --card R7-14 --verbose`)
- **Acceptance (phase file):** [ ] In-process tests; 100k-row fixture scrolls without stalls
- **Verify:** `cargo test -p sx-feature-history --features ui`
- **Next:** History + image history windows (S-HIST-01/02) on the existing `history` feature.

#### R7-15 · Watch folders and remote storage browser

- **State:** `todo` · **Fit:** local-any · **Size:** M · **BLOCKED by R5-14, R7-05**
- **Port from:** `$TS packages/core/src/services/{watch-folder-service,remote-storage-service}.ts`, `features/{watch-folders,remote-storage}/`, `ui-dom/src/tools/remote-storage/*`; `docs/flow/13-watch-folders.md`
- **Creates / modifies:** `features/domain/{watch-folders,remote-storage}/**`
- **Covers:** F-WF-*, FS-13-*, S-DEST-* (remote storage browser)
- **Open trace gaps:** unit 13 · E2E/visual 16 (`cargo xtask trace --card R7-15 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` tests ported; FS-13 tagged
- **Verify:** `cargo test -p sx-feature-watch-folders -p sx-feature-remote-storage`
- **Next:** Watch folders + remote storage browser (S-DEST-07); 13 unit gaps.

#### R7-16 · E2E: uploads, destinations, OAuth, custom uploaders

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **BLOCKED by R5-07, R7-05, R7-12, R7-13**
- **Port from:** `$TS apps/desktop/e2e/{uploads,upload-entries,upload-entry-windows,upload-after-flags,destinations,destination-*,custom-uploader,cov-c-custom-uploader,cov-c-destination-editors,cov-c-service-cards,cov-d-response,cov-b-remote-storage,visual-destinations}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/upload/*.rs`
- **Covers:** FS-08-*, FS-09-*, FS-10-*, S-UPL-*, S-PIPE-02/03/05/06, S-DEST-*, S-CU-* (E2E side)
- **Open trace gaps:** unit 28 · E2E/visual 56 (`cargo xtask trace --card R7-16 --verbose`)
- **Acceptance (phase file):** as R5-16 (`--filter upload`); re-enable the `pending(R7-16)` cases of R5-19
- **Next:** Port 18 files / 105 cases.

#### R7-17 · E2E: history, image history, watch folders

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** M · **BLOCKED by R5-07, R7-14, R7-15**
- **Port from:** `$TS apps/desktop/e2e/{history-*,cov-d-history,watch-folders,watch-folders-settings,watch-folders-timing,visual-history}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/history/*.rs`
- **Covers:** FS-13-*, FS-17-*, S-HIST-* (E2E side)
- **Open trace gaps:** unit 10 · E2E/visual 19 (`cargo xtask trace --card R7-17 --verbose`)
- **Acceptance (phase file):** as R5-16 (`--filter history`)
- **Next:** Port 11 files / 56 cases.

#### R8-01 · FFmpeg management: discovery, download, verify, update, custom path; process supervision

- **State:** `partial` · **Fit:** local-mac and local-win and local-linux · **Size:** M · **READY** (partial deps: R5-01, R7-01)
- **STATUS note:** headless slice; see handoffs/R8-01.md
- **Port from:** `$TS packages/core/src/services/ffmpeg-service.ts`, `packages/node/src/{ffmpeg-installer,node-ffmpeg-runner}.ts`, `apps/desktop/src/main/adapters/ffmpeg-ui.ts`, E2E `ffmpeg-missing`, `w3-tools-b-ffmpeg-download`; `docs/reseach/spikes/S3-ffmpeg.md`; D14, X10
- **Creates / modifies:** `features/domain/recording/src/ffmpeg/**`
- **Covers:** F-REC-* (FFmpeg rows), FS-11-* (setup) unit side
- **Open trace gaps:** unit 0 · E2E/visual 5 (`cargo xtask trace --card R8-01 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` tests ported; download verified against a local mirror in tests
- **Verify:** `cargo test -p sx-feature-recording -- ffmpeg`
- **Next:** Live progress / kill via streaming `Process` (R1-11); download prompt window S-COM-09 after R5-06.

#### R8-02 · Media devices and system audio per OS

- **State:** `partial` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **READY** (partial deps: R1-11)
- **STATUS note:** headless slice; see handoffs/R8-02.md
- **Port from:** `$TS packages/node/src/{media-device-sources,system-audio-source}.ts`, `packages/core/src/services/media-device-service.ts`, `apps/desktop/native/macos/sharex-audio.swift`
- **Creates / modifies:** `crates/platform/src/native/*/{media,system_audio}.rs`
- **Open trace gaps:** unit 0 · E2E/visual 3 (`cargo xtask trace --card R8-02 --verbose`)
- **Acceptance (phase file):** [ ] Native contract tests; manual evidence of system audio per OS
- **Verify:** native tests per OS
- **Next:** Real device listing on Windows (dshow) and Linux (pactl, /dev/video*) to replace hand-written fixtures; native system audio.

#### R8-03 · `recording` feature: recorder state machine, GIF, audio/mic/camera, Wayland backend

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **BLOCKED by R5-11**
- **Port from:** `$TS packages/core/src/services/recording-service.ts`, `features/recording/`, `apps/desktop/src/main/{recorder-windows,recorder-setup-host}.ts`, tests `recording/`; `docs/flow/11-screen-recording.md` (incl. §7 losses/substitutes table, X7)
- **Creates / modifies:** `features/domain/recording/src/{state,commands,jobs}.rs`
- **Covers:** F-REC-*, FS-11-* unit side
- **Open trace gaps:** unit 13 · E2E/visual 31 (`cargo xtask trace --card R8-03 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` recording-service tests ported; FS-11 tagged; lavfi recording test in CI
- **Verify:** `cargo test -p sx-feature-recording`
- **Next:** Headless recorder state machine can start before R5-11 on fakes; 13 unit gaps F-REC-*, FS-11-*.

#### R8-04 · Recorder UI: recorder bar, region border, countdown, setup bar, FFmpeg options window

- **State:** `todo` · **Fit:** local-any · **Size:** L · **BLOCKED by R5-06, R8-03**
- **Port from:** `$TS ui-dom/src/recording/*`, `ui-dom/src/settings/ffmpeg/*`; screens S-REC-01..03
- **Creates / modifies:** `features/domain/recording/src/ui/**`
- **Covers:** S-REC-01..03
- **Open trace gaps:** unit 3 · E2E/visual 9 (`cargo xtask trace --card R8-04 --verbose`)
- **Acceptance (phase file):** [ ] In-process tests per state
- **Verify:** `cargo test -p sx-feature-recording --features ui`
- **Next:** Recorder bar, region border, countdown, setup bar, FFmpeg options (S-REC-*).

#### R8-05 · Scrolling capture

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **BLOCKED by R5-11**
- **Port from:** `$TS packages/core/src/services/scrolling-capture-service.ts`, `apps/desktop/src/main/{scrolling-host,adapters/fake-scroll}.ts`, `ui-dom/src/capture/scrolling/*`; screens S-CAP-03, S-CAP-04; `docs/flow/12-scrolling-and-auto-capture.md`
- **Creates / modifies:** `features/domain/scrolling/**`
- **Covers:** F-SCR-*, FS-12-* (scrolling), S-CAP-03, S-CAP-04
- **Open trace gaps:** unit 3 · E2E/visual 12 (`cargo xtask trace --card R8-05 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` tests ported; FS-12 tagged
- **Verify:** `cargo test -p sx-feature-scrolling`
- **Next:** Scrolling capture (S-CAP-03/04) on `stitching`.

#### R8-06 · Auto capture

- **State:** `partial` · **Fit:** local-any · **Size:** S · **BLOCKED by R5-10**
- **STATUS note:** headless slice; see handoffs/R8-06.md
- **Port from:** `$TS packages/core/src/services/auto-capture-service.ts`, `ui-dom/src/capture/auto-capture/*`; screen S-CAP-05
- **Creates / modifies:** `features/domain/auto-capture/**`
- **Covers:** F-AUTO-*, FS-12-* (auto), S-CAP-05
- **Open trace gaps:** unit 3 · E2E/visual 9 (`cargo xtask trace --card R8-06 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` tests ported (fake clock)
- **Verify:** `cargo test -p sx-feature-auto-capture`
- **Next:** Hook `ShotSink` to the R5-10 capture service; S-CAP-05 window.

#### R8-07 · Video tools A: video converter and video thumbnailer

- **State:** `partial` · **Fit:** local-any · **Size:** M · **READY** (partial deps: R8-01)
- **STATUS note:** headless slice; see handoffs/R8-07.md
- **Port from:** `$TS packages/core/src/services/{video-tools-service,video-thumbnailer-service}.ts`, `ui-dom/src/tools/{video-converter,video-thumbnailer}/*`, `apps/desktop/src/main/{video-tools-host,video-tools-windows}.ts`; screens S-TOOL-14, S-TOOL-16
- **Creates / modifies:** `features/domain/tools-video/src/{converter,thumbnailer}/**`
- **Covers:** F-T-* (video converter/thumbnailer), S-TOOL-14, S-TOOL-16
- **Open trace gaps:** unit 0 · E2E/visual 3 (`cargo xtask trace --card R8-07 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` tests ported; in-process UI tests
- **Verify:** `cargo test -p sx-feature-tools-video -- converter thumbnailer`
- **Next:** Live progress after streaming `Process`; converter/thumbnailer windows.

#### R8-08 · Video tools B: video trimmer, video player, GIF maker, GIF trimmer

- **State:** `partial` · **Fit:** local-any · **Size:** L · **READY** (partial deps: R8-01)
- **STATUS note:** headless slice; see handoffs/R8-08.md
- **Port from:** `$TS packages/core/src/services/gif-tools-service.ts`, `features/tools/{video-trimmer,gif-maker,gif-trimmer}/`, `ui-dom/src/tools/{video-trimmer,video-player,gif-maker,gif-trimmer}/*`, `apps/desktop/src/main/media-protocol.ts`; screens S-TOOL-15, S-TOOL-17..19
- **Creates / modifies:** `features/domain/tools-video/src/{trimmer,player,gif}/**`
- **Covers:** F-T-* (trimmer, player, GIF tools), S-TOOL-15, S-TOOL-17..19
- **Open trace gaps:** unit 0 · E2E/visual 5 (`cargo xtask trace --card R8-08 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` tests ported; playback smooth at 1080p30 on reference machines
- **Verify:** `cargo test -p sx-feature-tools-video -- trimmer player gif`
- **Next:** GIF raster via R3-03; player decode ADR; trimmer/player/GIF windows.

#### R8-09 · E2E: screen recording

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **BLOCKED by R5-07, R8-03, R8-04**
- **Port from:** `$TS apps/desktop/e2e/{recording,recording-options,recorder-setup,cov-b-recorder,cov-c-ffmpeg-options,ffmpeg-missing,w3-tools-b-ffmpeg-download}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/recording/*.rs`
- **Covers:** FS-11-*, S-REC-01..03 (E2E side)
- **Open trace gaps:** unit 5 · E2E/visual 15 (`cargo xtask trace --card R8-09 --verbose`)
- **Acceptance (phase file):** as R5-16 (`--filter recording`), with real FFmpeg (lavfi) and the fake FFmpeg for error paths
- **Next:** Port 7 files / 43 cases.

#### R8-10 · E2E: scrolling capture, auto capture, video tools

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **BLOCKED by R5-07, R8-05**
- **Port from:** `$TS apps/desktop/e2e/{capture-scrolling,auto-capture-timing,cov-b-auto-capture,cov-b-scrolling,cov-b-gif-maker,cov-b-gif-trimmer,cov-b-video-*,tools-video,w3-tools-a-video,w3-tools-b-video}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/{scrolling,video_tools}/*.rs`
- **Covers:** FS-12-*, FS-15-* (video §10), S-CAP-03..05, S-TOOL-14..19 (E2E side)
- **Open trace gaps:** unit 3 · E2E/visual 15 (`cargo xtask trace --card R8-10 --verbose`)
- **Acceptance (phase file):** as R5-16 (`--filter scrolling video`)
- **Next:** Port 13 files / 55 cases.

#### R9-01 · OCR

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** M · **BLOCKED by R5-06**
- **Port from:** `$TS packages/core/src/services/{ocr-service,ocr-packs-service}.ts`, `features/ocr/`, `apps/desktop/src/main/{ocr-host,adapters/tesseract-ocr}.ts`, `ui-dom/src/tools/ocr/*`; X8; screen S-TOOL OCR section
- **Creates / modifies:** `crates/platform/src/native/*/ocr.rs`, `features/domain/tools-data/src/ocr/**`
- **Covers:** F-T-* (OCR), FS-15-* (§1), OCR S-ID
- **Open trace gaps:** unit 5 · E2E/visual 37 (`cargo xtask trace --card R9-01 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` tests ported; native contract tests per OS; in-process UI tests
- **Verify:** `cargo test -p sx-feature-tools-data -- ocr`
- **Next:** OCR engines per ADR 0014 + windows (S-TOOL OCR, packs).

#### R9-02 · Background remover and Analyze image (AI providers)

- **State:** `todo` · **Fit:** local-any · **Size:** M · **READY** (partial deps: R0-15, R7-01)
- **Port from:** `$TS packages/core/src/services/{background-remover-service,image-analysis-service}.ts`, `features/tools/{background-removal,analyze-image}/`, `packages/node/src/onnx-ml-runtime.ts`, `apps/desktop/src/main/analyze-host.ts`, `ui-dom/src/tools/{background-remover,analyze-image}/*`
- **Creates / modifies:** `crates/platform/src/native/common/ml.rs` (`ort`), `features/domain/tools-data/src/{bg_removal,analyze}/**`
- **Covers:** F-T-* (bg removal, analyze), FS-15-*, their S-IDs
- **Open trace gaps:** unit 0 · E2E/visual 25 (`cargo xtask trace --card R9-02 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` tests ported (recorded exchanges for providers)
- **Verify:** `cargo test -p sx-feature-tools-data -- bg_removal analyze`
- **Next:** **Headless part can start now:** background remover (ONNX) + analyze-image providers on fake HTTP.

#### R9-03 · Colour picker, screen colour picker, ruler, mouse highlighter

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **BLOCKED by R5-11**
- **Port from:** `$TS packages/core/src/services/{color-picker-service,screen-color-picker-service,ruler-service,mouse-highlighter-service}.ts`, `apps/desktop/src/main/mouse-highlighter-host.ts`, `ui-dom/src/tools/{color-picker,ruler,mouse-highlighter}/*`; screens S-CAP-02, S-TOOL-24, S-TOOL-25, S-COM colour picker
- **Creates / modifies:** `features/domain/tools-screen/src/{color,ruler,highlighter}/**`
- **Covers:** S-CAP-02, S-TOOL-24, S-TOOL-25, F-T-* (these tools)
- **Open trace gaps:** unit 2 · E2E/visual 7 (`cargo xtask trace --card R9-03 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` tests ported; in-process UI tests
- **Verify:** `cargo test -p sx-feature-tools-screen --features ui`
- **Next:** Colour pickers (S-CAP-02, S-COM-06), ruler, mouse highlighter.

#### R9-04 · QR code tool, hash checker, metadata viewer, directory indexer windows

- **State:** `todo` · **Fit:** local-any · **Size:** M · **BLOCKED by R5-06**
- **Port from:** `$TS packages/core/src/services/{qr-tool-service,metadata-service,indexer-service}.ts`, `ui-dom/src/tools/{qr-code,hash-checker,metadata,directory-indexer}/*`; screens S-TOOL QR/metadata, S-TOOL-20, S-TOOL-21
- **Creates / modifies:** `features/domain/tools-data/src/{qr,hash,metadata,indexer}/ui/**`
- **Covers:** S-TOOL-20, S-TOOL-21, QR/metadata S-IDs, F-T-*
- **Open trace gaps:** unit 6 · E2E/visual 33 (`cargo xtask trace --card R9-04 --verbose`)
- **Acceptance (phase file):** [ ] In-process UI tests; `$TS` service tests ported
- **Verify:** `cargo test -p sx-feature-tools-data --features ui`
- **Next:** QR, hash checker, metadata viewer, directory indexer windows on `tools-data`.

#### R9-05 · Image tools windows

- **State:** `todo` · **Fit:** local-any · **Size:** L · **BLOCKED by R5-06**
- **Port from:** `$TS packages/core/src/services/image-tools-service.ts`, `ui-dom/src/tools/image-tools/*`; screens S-TOOL-01..13 (image tools rows)
- **Creates / modifies:** `features/domain/tools-image/**`
- **Covers:** image-tool S-IDs, F-T-* (image tools)
- **Open trace gaps:** unit 0 · E2E/visual 8 (`cargo xtask trace --card R9-05 --verbose`)
- **Acceptance (phase file):** [ ] In-process UI tests; `$TS` service tests ported
- **Verify:** `cargo test -p sx-feature-tools-image --features ui`
- **Next:** Image tools windows on `tools-image`.

#### R9-06 · Window tools, clipboard viewer, monitor test, network monitor

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** M · **BLOCKED by R5-06**
- **Port from:** `$TS packages/core/src/services/{window-tools-service,clipboard-viewer-service,network-monitor-service}.ts`, `features/tools/{monitor-test,network-monitor}/`, `ui-dom/src/tools/{window-tools,clipboard-viewer,monitor-test,network-monitor}/*`; screens S-TOOL-22, 23, 26, 27, 28
- **Creates / modifies:** `features/domain/tools-screen/src/{window_tools,clipboard_viewer,monitor_test,network_monitor}/**`, `crates/platform/src/native/*/net_stats.rs`
- **Covers:** S-TOOL-22, 23, 26..28, F-T-*
- **Open trace gaps:** unit 5 · E2E/visual 18 (`cargo xtask trace --card R9-06 --verbose`)
- **Acceptance (phase file):** [ ] In-process UI tests; `$TS` service tests ported
- **Verify:** `cargo test -p sx-feature-tools-screen --features ui -- window clipboard monitor network`
- **Next:** Window tools, clipboard viewer, monitor test, network monitor.

#### R9-07 · Actions toolbar, quick task menu editor, print

- **State:** `todo` · **Fit:** local-any · **Size:** M · **BLOCKED by R5-09**
- **Port from:** `$TS ui-dom/src/{actions-toolbar,print}/*`, `apps/desktop/src/main/actions-toolbar.ts`, `packages/core/src/services/print-service.ts`, `features/print/`; screens S-SHELL-09, S-SHELL-10, S-SHELL-13, S-COM print + preview
- **Creates / modifies:** `features/domain/{actions-toolbar,print}/**`
- **Covers:** S-SHELL-09, 10, 13, print S-IDs, F-UI-*, F-T-* (print)
- **Open trace gaps:** unit 4 · E2E/visual 41 (`cargo xtask trace --card R9-07 --verbose`)
- **Acceptance (phase file):** [ ] In-process UI tests; re-enable `pending(R9-07)` cases of R5-20
- **Verify:** `cargo test -p sx-feature-actions-toolbar -p sx-feature-print --features ui`
- **Next:** Actions toolbar (S-SHELL-09/10), quick task menu editor, print (S-COM-07/07a).

#### R9-08 · Translations and theme options

- **State:** `todo` · **Fit:** any · **Size:** L · **READY** (partial deps: R0-13)
- **Port from:** `$TS packages/i18n/src/{en,languages,validate}.ts`, `$TS tools/validate-translations.mjs`, `$ORIG */Localization/*.resx`
- **Creates / modifies:** `xtask/src/i18n_import.rs`, `xtask/src/i18n.rs` (extends the R1-08 English checks to every language), every feature's `i18n/<lang>.ftl`, `features/core/appearance/src/ui/**`
- **Covers:** F-THEME-*, translation rows of F-UI (E2E in R9-14)
- **Open trace gaps:** unit 2 · E2E/visual 4 (`cargo xtask trace --card R9-08 --verbose`)
- **Acceptance (phase file):** [ ] All 29 languages imported where the original has them; RTL/complex scripts per ADR 0013 (or D-entry); `xtask i18n` green
- **Verify:** `cargo xtask i18n`
- **Next:** **Can start now (headless):** `cargo xtask i18n-import` from `.resx` and the `$TS` English catalog; theme options.

#### R9-09 · OS integration and native messaging host

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **READY** (partial deps: R4-05, R5-01)
- **Port from:** `$TS packages/core/src/services/{integration-service,native-messaging-service}.ts`, `features/integration/`, `apps/desktop/src/main/{os-integration,login-item,adapters/fake-integration}.ts`, `apps/desktop/src/native-messaging-host/*`, `apps/desktop/build.nativehost.mjs`; `docs/flow/18-cli-native-messaging-integration.md`; X13, X16
- **Creates / modifies:** `crates/platform/src/native/*/integration.rs`, `features/domain/integration/**`, `apps/native-host/**`
- **Covers:** F-INT-*, FS-18-* (integration, native messaging), S-COM-08, S-COM-09
- **Open trace gaps:** unit 12 · E2E/visual 22 (`cargo xtask trace --card R9-09 --verbose`)
- **Acceptance (phase file):** [ ] `$TS` tests ported; native contract tests; manual evidence per OS
- **Verify:** `cargo test -p sx-feature-integration -p sharex-native-host`
- **Next:** **Headless part can start now:** OS integration commands, native messaging host `apps/native-host` on `libs/native-message`; 12 unit gaps F-INT-*, FS-18-*.

#### R9-10 · Command-line parity: desktop flags and `sharex-cli`

- **State:** `todo` · **Fit:** local-any · **Size:** L · **BLOCKED by R4-12, R7-05**
- **Port from:** `$TS apps/cli/src/**` + `apps/cli/test`, `apps/cli/e2e`; `$TS docs/cli/{README,convention}.md` (on `main`); `$ORIG ShareXCLIManager`
- **Creates / modifies:** `apps/cli/src/commands/**`, `apps/cli/tests/**`, `docs/cli.md`
- **Covers:** F-INT-* (CLI), FS-18-* (CLI), F-HK-13, F-UP-17, F-UP-18, F-CU-18, F-T-32, F-FX-01/02/05 (CLI side)
- **Open trace gaps:** unit 5 · E2E/visual 17 (`cargo xtask trace --card R9-10 --verbose`)
- **Acceptance (phase file):** [ ] Every `$TS` CLI unit and e2e case ported (`assert_cmd`); `config import` added (the `$TS` gap)
- **Verify:** `cargo test -p sharex-cli`
- **Next:** All `$TS` CLI commands in `apps/cli` with the same flags and exit codes; port `apps/cli/test` (52 cases).

#### R9-11 · Update checker, auto-update, installers and packaging tests

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **READY** (partial deps: R7-01)
- **Port from:** `$TS apps/desktop/{electron-builder.yml,build/,scripts/}`, `apps/desktop/src/main/{updater,update-host}.ts`, `ui-dom/src/update/*`; `$TS docs/release/*` (on `main`); screen S-COM update
- **Creates / modifies:** `packaging/{windows,macos,linux}/**`, `crates/platform/src/native/*/updater.rs`, `.github/workflows/release.yml`, update S-ID UI, `docs/adr/0019-*.md`
- **Covers:** F-UPD-*, update S-IDs
- **Open trace gaps:** unit 6 · E2E/visual 17 (`cargo xtask trace --card R9-11 --verbose`)
- **Acceptance (phase file):** [ ] Installers built in CI for 3 OSes; update E2E against a fake feed
- **Verify:** `release.yml` dry run
- **Next:** **Headless part can start now:** update checker on fake HTTP; installers later.

#### R9-12 · Signing and notarization

- **State:** `todo` · **Fit:** human · **Size:** S · **BLOCKED by R9-11**
- **Port from:** `$TS docs/issue/004_macos-permission-lost-after-new-build.md`, `$TS docs/release/macos-*.md`
- **Creates / modifies:** CI secrets (owner), `packaging/*` signing config
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R9-12 --verbose`)
- **Acceptance (phase file):** [ ] Signed installers; a macOS update keeps Screen Recording permission
- **Verify:** manual checklist
- **Next:** Owner: certificates, notarization.

#### R9-13 · E2E: tool windows and common dialogs

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **BLOCKED by R5-07, R9-01, R9-02, R9-03, R9-04, R9-05, R9-06, R9-07**
- **Port from:** `$TS apps/desktop/e2e/{tool-windows,tools-data,tools-scenarios,tools-background-remover,image-tools,system-tools,ocr,ocr-packs,cov-a-*,cov-d-print,w3-tools-a-{analyze-indexer,image-tools,ocr-color-metadata},w3-tools-b-{actions,capture,ruler,window-tools},w3-mac-frozen-tools,visual-tools,visual-w3-tools-b,visual-common}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/tools/*.rs`
- **Covers:** FS-15-*, S-TOOL-01..13, S-TOOL-20..28, S-CAP-02, S-COM-06, S-COM-07, S-COM-07a (E2E side)
- **Open trace gaps:** unit 5 · E2E/visual 40 (`cargo xtask trace --card R9-13 --verbose`)
- **Acceptance (phase file):** as R5-16 (`--filter tools`)
- **Next:** Port 23 files / 144 cases.

#### R9-14 · E2E: OS integration, desktop CLI, native messaging, updates, translations, themes

- **State:** `todo` · **Fit:** local-mac and local-win and local-linux · **Size:** L · **BLOCKED by R5-07, R9-08, R9-09, R9-10, R9-11**
- **Port from:** `$TS apps/desktop/e2e/{integration-cli,update-flow,update-real-updater,cov-d-update,w3-int-integration,w3-mac-integration,host-impls,idle-release,window-host-release}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/integration/*.rs`
- **Covers:** FS-18-*, FS-01-* (§8 update), S-COM-08, S-COM-09, S-NEW-* (E2E side)
- **Open trace gaps:** unit 10 · E2E/visual 20 (`cargo xtask trace --card R9-14 --verbose`)
- **Acceptance (phase file):** as R5-16 (`--filter integration`)
- **Next:** Port 8 files / 31 cases.

#### R9-15 · Visual parity review

- **State:** `todo` · **Fit:** local-any + human · **Size:** M · **BLOCKED by all E2E suites**
- **Port from:** `$TS apps/desktop/e2e/visual/mac/*.png` (348 baselines, on `main`), original screenshots if P0-12b is done
- **Creates / modifies:** `docs/review/visual-parity-rust.md`
- **Covers:** every S-ID (review sign-off)
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R9-15 --verbose`)
- **Acceptance (phase file):** [ ] Every S-ID signed off
- **Verify:** review document
- **Next:** Visual parity review against the 348 `$TS` baselines.

#### R9-16 · Performance soak and budgets vs `$TS`

- **State:** `todo` · **Fit:** local-mac and local-win · **Size:** M · **BLOCKED by R5–R8 gates**
- **Port from:** `$TS apps/desktop/bench/{soak,long-idle,windows-real,dev-load-diag,*.bench.test.ts}`, `$TS docs/issue/{001,002,003,005}*.md`
- **Creates / modifies:** `apps/desktop/benches/**`, `xtask/src/budget.rs` (app rows), `docs/reseach/spikes-rust/RS8-baseline.md` (final numbers)
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R9-16 --verbose`)
- **Acceptance (phase file):** [ ] Architect §16 budgets met; the report compares Rust vs `$TS`
- **Verify:** `cargo xtask budget --app`
- **Next:** Soak/start-up/memory vs `$TS` `apps/desktop/bench/*` (App. E §P).

#### R9-17 · Parity audit, release verification, user guide

- **State:** `todo` · **Fit:** any + human · **Size:** L · **BLOCKED by R9-13, R9-14, R9-15, R9-16**
- **Port from:** `$TS docs/release/parity-audit.md`, `$TS docs/user-guide.md` (on `main`)
- **Creates / modifies:** `docs/release/parity-audit.md`, `docs/release-verification.md` (manual checks), `docs/user-guide.md` (rewritten for v2 with Rust screenshots)
- **Covers:** all ids (audit)
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R9-17 --verbose`)
- **Acceptance (phase file):** [ ] Audit signed by the owner; `cargo xtask trace` enforce for everything
- **Verify:** `cargo xtask trace`
- **Next:** Parity audit, user guide.

#### R9-18 · Cut-over: v2.0.0 release and merge into `main`

- **State:** `todo` · **Fit:** human + local-any · **Size:** M · **BLOCKED by R9-12, R9-17**
- **Port from:** `$TS` release process
- **Creates / modifies:** release notes, `main` (merge), `$TS` final 1.2.x notice (RD12) on a `release/1.x` branch
- **Open trace gaps:** unit 0 · E2E/visual 0 (`cargo xtask trace --card R9-18 --verbose`)
- **Acceptance (phase file):** [ ] v2.0.0 published; an upgrade from a `$TS` install keeps settings, history and secrets (R4-02) on each OS
- **Verify:** manual upgrade checklist per OS
- **Next:** Cut-over.

## Appendix B · Screens, components and layout

> Inside this appendix a bare `§n` means this appendix's section (`B §n`); `main §n` means the run sheet above.

No screen exists in Rust yet. This file covers:

- §1 how a screen is built;
- §2 the ui-kit widget backlog, which comes first;
- §3 the `$TS` window kinds that become viewports;
- §4 the `$TS` component tests that become in-process UI tests;
- §5 the full list of 115 screens, with the card that builds each one, where it lives, and its tests.

Sources:

- the screen specs, including layout ASCII, controls, states and keyboard, are in `../../design/screens/*.md` (one
  `## S-…` section per screen);
- the behaviour is in `../../flow/*.md`;
- the `$TS` components are in `packages/ui-dom/src/` at `6f1119d1`.

### B §1 · Recipe: one screen, end to end

Do these steps for every screen in §5, inside the card listed in its **Built by** column.

1. **Read the spec.** Read `docs/design/screens/<file>.md` § S-ID (layout, every control, states, keyboard), then the
   `$TS` component in the **`$TS` source** column (`git show 6f1119d1:packages/ui-dom/src/<path>`). Note every control
   id the `$TS` E2E files click; they appear as `getByTestId` / `data-testid` / role names.
2. **Logic first, in the feature crate (no egui).** Every decision the screen shows must come from a slice or a pure
   `get_*` function: enabled/disabled, visible tabs, validation messages, list contents. Port the `$TS` hook logic
   (`use-*.ts`, `*-model.ts`) here with unit tests.
3. **Declare the viewport.** Each feature exposes `viewports()` (architect §7.10):
   - stable id equal to the `$TS` window kind (§3);
   - kind: normal / tool / overlay / toast;
   - default and minimum size from the spec's **Window** line;
   - the AccessKit root id is the lowercase S-ID (`s-set-01`).

   A window is open because a slice says so. Closing it is an intent.
4. **Draw it in the feature's `ui/` module** (cargo feature `ui`), using ui-kit widgets only.
   - Every interactive control gets an a11y id `"<s-id>.<control>"` (for example `s-set-01.save`) through
     `sx_ui_kit::a11y`.
   - **No `if`/`match` decisions in drawing code.** Each state is one `render_*` call (convention §8,
     `cargo xtask ui-rule`).
   - All text comes from Fluent keys (`i18n/en.ftl`), never literals (`cargo xtask i18n`).
5. **In-process UI tests** (`tests/ui.rs`, `egui_kittest`). Write one test per state in the spec's **States** list,
   plus the ported `$TS` component tests from §4 with the same names. Each test asserts the AccessKit tree (roles,
   labels, ids, enabled, values) and the intents a click pushes. Template: `../migrations_rust/IMPLEMENTATION_GUIDE.md`
   §4.8.
6. **E2E and visual.** In the screen's E2E card (§5 **E2E card**), port the `$TS` E2E files listed, including the
   `visual-*` case. The Rust baseline goes under `apps/desktop/tests/e2e/visual/<os>/<s-id>-<state>.png`; keep the
   `$TS` PNG name in the E2E-REPORT row so R9-15 can compare the two. See App. D.
7. **Done when:**
   - every control in the spec's **Controls** table is drawn and has an id;
   - every state is tested;
   - `cargo xtask trace --card <id> --side e2e` shows no gap for the S-ID.

**Layout parity rule.** Match `$TS` structure: same regions, same order, same control types, same default and minimum
window sizes, same keyboard shortcuts. Pixel-exact matching is not required. R9-15 judges look against the 348 `$TS`
baselines, and a deviation is allowed only if the spec's **Rebuild notes** allow it or the handoff records it.

### B §2 · Widget backlog (R5-05, before any screen)

`$TS` primitives (`packages/ui-dom/src/primitives/*`) and their ui-kit equivalents. The ui-kit has three today. Build
the rest in R5-05, each with its logic in `widgets/logic.rs` (pure `get_*` functions plus unit tests), its look in
`look.rs`, and kittest cases in `kit_tests.rs` (38 already written but not compiled).

| `$TS` component (file) | ui-kit today | Needed by (first) |
|---|---|---|
| Button (`button`) | ✓ `button` | all |
| Switch, LabeledSwitchRow (`switch`) | ✓ `toggle`; LabeledSwitchRow ✗ | settings (R5-13) |
| ProgressBar (`misc`) | ✓ `progress_bar` | toasts, tasks |
| IconButton + tooltip (`icon-button`) | ✗ | title bar (R5-09), toolbars |
| TextField, TextArea, NumberField (clamp), Select, Checkbox, Radio (`fields`) | ✗ (Checkbox logic exists) | settings, dialogs |
| Slider, ColorInput, Capsule, Separator (`misc`) | ✗ | editor options, settings |
| Tabs, ListBox, Tree (+ filter), Toolbar, Menu, SettingsNavigation (`collections`) | ✗ | settings, main window, editor |
| Dialog, WindowFrame, focus trap (`dialog`) | ✗ | S-COM-01..05 (R5-06) |
| Tile, Card, PanelHead, HeadContent, StatusBar, StatusIcon, EmptyBlock, Kbd (`surfaces`) | ✗ | main window grid, empty states |
| HoverHints (`hover-hint`) | ✗ | every tool window |
| Virtualized list (no single `$TS` file; thumbnail grid and history use it) | ✗ | R5-09, R7-14 |
| Icons (`icon`, `generated/lucide-icon-paths`) | ✓ `icons` | all |
| Theme tokens (`theme/*`, `generated`) | ✓ `theme` (`gen-theme --check` missing) | all |

R5-05 is done when every row is ✓, `kit_tests.rs` is compiled and green, and the `$TS` `primitives`, `hover-hint`,
`icon-map`, `local-typefaces` and `theme` tests are ported (§4).

### B §3 · Window kinds → viewports

`$TS` `packages/ui-dom/src/windows/registry.ts` has 69 window kinds. Use the same ids as the Rust viewport ids, so the
E2E port can map `openWindow("<kind>")` one to one.

| Viewport ids | Feature (Rust home) | Card |
|---|---|---|
| `main` | main-window | R5-09 |
| `dialog`, `toast` | shell / notifications | R5-06, R5-12 |
| `settings` | settings | R5-13, R5-14 |
| `onboarding`, `about`, `debug-log`, `start-screen` | permissions / logs / shell | R5-15 |
| `editor` | editor | R6-01..R6-04 |
| `image-effects` | effects | R6-05 |
| `pin`, `pin-startup`, `pin-options`, `viewer` | pin, viewer | R6-06 |
| `history`, `image-history` | history | R7-14 |
| `after-upload`, `response`, `drop` | upload | R7-13 |
| `remote-storage` | remote-storage | R7-15 |
| `recorder-border`, `recorder-bar`, `recorder-setup`, `ffmpeg-options`, `downloader` | recording | R8-04, R8-01 |
| `scrolling-capture`, `scroll-border` | scrolling | R8-05 |
| `auto-capture` | auto-capture | R8-06 |
| `video-converter`, `video-trimmer`, `video-player`, `video-thumbnailer`, `gif-maker`, `gif-trimmer` | tools-video | R8-07, R8-08 |
| `ocr`, `ocr-packs`, `qr-code`, `directory-indexer`, `metadata-tool`, `hash-checker` | tools-data | R9-01, R9-04 |
| `analyze-image`, `analyze-options`, `background-remover`, `image-combiner`, `image-splitter`, `image-resizer`, `image-converter`, `image-watermark`, `image-thumbnailer`, `image-comparer`, `icon-converter` | tools-image | R9-02, R9-05 |
| `screen-color-picker`, `color-picker`, `ruler`, `mouse-highlighter`, `mouse-overlay`, `inspect-picker`, `inspect-window`, `borderless-window`, `clipboard-viewer`, `monitor-test`, `network-monitor` | tools-screen | R9-03, R9-06 |
| `tools` | main-window (tools grid flyout S-SHELL-03) | R5-09 |
| `actions-toolbar`, `actions-toolbar-editor`, `quick-task-editor` | actions-toolbar | R9-07 |
| `print-options`, `print-preview` | print | R9-07 |
| `update-message` | update | R9-11 |

The region overlay (S-CAP-01) is not in the `$TS` list (it is its own `overlay/` entry). Use viewport id `overlay`,
one per display, created hidden at start-up and shown on capture (RS1, ADR 0004/0008).

### B §4 · `$TS` component tests → Rust in-process UI tests

`$TS` `packages/ui-dom/test` has 72 files. Port each one into the `tests/ui.rs` of the card below (`egui_kittest`),
keeping the test names. Card E2E tests do **not** replace these.

| Card | Files | Cases | `$TS` files (`packages/ui-dom/test/<name>.test.tsx`) |
|---|---|---|---|
| R5-05 | 5 | 41 | primitives, hover-hint, icon-map, local-typefaces, theme |
| R5-06 | 1 | 15 | dialogs |
| R5-09 | 3 | 26 | main-window, menu-view-submenus, thumbnail-grid |
| R5-11 | 4 | 56 | region-crosshair, region-overlay, region-overlay-component, region-overlay-live |
| R5-12 | 2 | 20 | pipeline-dialogs, toast |
| R5-13 | 5 | 30 | settings, backup-dialogs, import-report, import-wizard, integrations-editor |
| R5-14 | 2 | 22 | hotkey-settings, task-settings |
| R5-15 | 3 | 23 | onboarding, checklist-page, app-windows |
| R6-01..R6-04 | 11 | 133 | editor-background-compose, editor-background-panel, editor-canvas, editor-effects, editor-interactions, editor-operations, editor-operations-panel, editor-pickers, editor-session, editor-toolbars, editor-viewport |
| R6-05 | 1 | 6 | image-effects-window |
| R6-06 | 2 | 7 | pin, image-viewer |
| R7-12 | 2 | 24 | destination-settings, custom-uploader-settings |
| R7-13 | 2 | 23 | upload-windows, upload-entry-windows |
| R7-14 | 1 | 17 | history-windows |
| R7-15 | 1 | 7 | remote-storage-browser |
| R8-01 | 1 | 4 | ffmpeg-windows |
| R8-04 | 3 | 23 | recorder-bar, recorder-setup, ffmpeg-options-window |
| R8-05, R8-06 | 2 | 9 | scrolling-capture-window, auto-capture-window |
| R8-07, R8-08 | 4 | 25 | video-converter-window, video-thumbnailer-window, video-trim-player-windows, gif-windows |
| R9-01 | 1 | 11 | ocr-window |
| R9-02 | 2 | 14 | analyze-image-windows, background-remover-window |
| R9-03 | 3 | 28 | color-picker-windows, ruler-window, mouse-highlighter-windows |
| R9-04 | 4 | 26 | qr-code-window, hash-checker-window, metadata-window, directory-indexer-window |
| R9-05 | 1 | 12 | image-tool-windows |
| R9-06 | 3 | 19 | window-tools-windows, clipboard-monitor-windows, network-monitor-window |
| R9-07 | 2 | 15 | actions-toolbar-windows, print-windows |
| R9-11 | 1 | 4 | update-message-window |

Total: 72 files and 640 cases. `helpers.tsx` becomes a `tests/common/ui.rs` helper (`harness_for(viewport, state)`).

### B §5 · Every screen

Columns:

- **Built by**: the UI card that draws the screen.
- **Rust home**: the crate and module.
- **Logic from**: the cards whose libraries or features supply its data.
- **`$TS` source**: the components to port.
- **E2E card**: the card that ports its E2E and visual cases.
- **`$TS` E2E files**: the files that exercise it (`apps/desktop/e2e/<name>.test.ts`).

Footnotes:

- ¹ This review assigned the owner. The screen is in no card's **Covers** line, so add it (main §3.3, K3).
- ² Out of scope by ADR 0003 (web and mobile). Mark the row `dropped` in the trace ownership.

The state of every row today: **not started** (no UI exists).

#### App shell (S-SHELL, 13 screens)

| Screen | Title | Built by | Rust home | Logic from | `$TS` source (`packages/ui-dom/src/`) | E2E card | `$TS` E2E files |
|---|---|---|---|---|---|---|---|
| S-SHELL-01 | Main window | R5-09 | features/domain/{main-window,tray} ui | — | main-window/empty-state.tsx, main-window/main-window.tsx, main-window/menu-icons.ts, main-window/menu-view.tsx +3 | R5-20 | cov-d-main-window, main-window, shell-main-window, task-actions, visual-shell |
| S-SHELL-02 | Main navigation menu and submenus | R5-09 | features/domain/{main-window,tray} ui | — | main-window/menu-icons.ts, main-window/menu-view.tsx, main-window/navigation.tsx | R5-20 | cov-e-navigation, main-window, shell-main-window, shell-tray-menu, visual-shell |
| S-SHELL-03 | Tools grid flyout | R5-09 | features/domain/{main-window,tray} ui | — | main-window/menu-icons.ts, main-window/navigation.tsx | R5-20 | cov-e-navigation, shell-main-window, shell-tray-menu, visual-shell |
| S-SHELL-04 | Tray icon and tray menu | R5-09 ¹ | features/domain/tray ui | R5-04, R2-18 | — | R5-20 | shell-tray-menu, visual-shell |
| S-SHELL-05 | Start screen (welcome) | R5-15 | features/core/{permissions,logs} ui + crates/shell app windows | — | app-windows/start-screen.tsx | R5-16 | app-windows, cov-d-start-screen, visual-shell |
| S-SHELL-06 | About | R5-15 | features/core/{permissions,logs} ui + crates/shell app windows | — | app-windows/about.tsx | R5-16 | app-windows, cov-d-update, shell-app-windows, shell-main-window, visual-shell |
| S-SHELL-07 | Debug log | R5-15 | features/core/{permissions,logs} ui + crates/shell app windows | — | app-windows/debug-log.tsx | R5-16 | app-windows, shell-app-windows, visual-shell |
| S-SHELL-08 | Toast notification | R5-12 | features/domain/tasks ui + features/core/notifications ui | — | notification/toast.tsx | R5-19 | cov-d-toast-viewer, permission-toast, shell-toast, visual-shell |
| S-SHELL-09 | Actions toolbar | R9-07 | features/domain/{actions-toolbar,print} ui | — | actions-toolbar/actions-toolbar-window.tsx | R5-20 | cov-c-toolbar, shell-quick-windows, shell-toolbar-drop, visual-shell |
| S-SHELL-10 | Actions toolbar editor | R9-07 | features/domain/{actions-toolbar,print} ui | — | actions-toolbar/actions-toolbar-editor.tsx | R5-20 | cov-c-toolbar, shell-quick-windows, shell-toolbar-drop, visual-shell |
| S-SHELL-11 | Drag-and-drop upload window | R7-13 | features/domain/upload ui | — | upload/drop-window.tsx, upload/drop.ts | R5-20 | shell-quick-windows, shell-toolbar-drop, visual-shell |
| S-SHELL-12 | Quick task menu (popup) | R5-12 | features/domain/tasks ui + features/core/notifications ui | — | pipeline/quick-task-menu.tsx | R5-19 | shell-quick-windows, visual-shell |
| S-SHELL-13 | Quick task menu editor | R9-07 | features/domain/{actions-toolbar,print} ui | — | actions-toolbar/quick-task-editor.tsx | R5-20 | cov-c-toolbar, shell-quick-windows, visual-shell |

#### Common dialogs (S-COM, 11 screens)

| Screen | Title | Built by | Rust home | Logic from | `$TS` source (`packages/ui-dom/src/`) | E2E card | `$TS` E2E files |
|---|---|---|---|---|---|---|---|
| S-COM-01 | Message box | R5-06 | crates/shell (prompts.rs, dialogs) | — | dialogs/message-box.tsx | R5-16 | cov-d-dialogs, custom-uploader, visual-common, w3-mac-integration |
| S-COM-02 | Input box | R5-06, R7-12 | crates/shell (prompts.rs, dialogs) | — | dialogs/input-box.tsx | R5-16 | common-windows, cov-d-dialogs, visual-common |
| S-COM-03 | Output box | R5-06, R7-12 | crates/shell (prompts.rs, dialogs) | — | dialogs/output-box.tsx | R5-16 | common-windows, visual-common |
| S-COM-04 | Error window | R5-06 | crates/shell (prompts.rs, dialogs) | — | dialogs/error-window.tsx | R5-16 | common-dialogs, visual-common |
| S-COM-05 | Select box | R5-06, R7-12 | crates/shell (prompts.rs, dialogs) | — | dialogs/select-box.tsx | R5-16 | cov-d-dialogs, visual-common |
| S-COM-06 | Color picker | R9-03 | features/domain/tools-screen ui | R3-01 | tools/color-picker/color-picker-window.tsx | R9-13 | cov-a-color-picker, tool-windows, visual-common |
| S-COM-07a | (variant; see design doc) | R9-07 | features/domain/{actions-toolbar,print} ui | — | print/print-windows.tsx | R9-13 | — |
| S-COM-07 | Print options | R9-07 | features/domain/{actions-toolbar,print} ui | — | editor/toolbar/bottom-bar.tsx, print/print-windows.tsx | R9-13 | common-windows, cov-d-print, editor-start-and-dialogs, visual-capture, visual-common |
| S-COM-08 | Update available | R9-11 | features/domain/update ui | — | update/update-message-window.tsx | R9-14 | cov-d-update, visual-common |
| S-COM-09 | File downloader | R8-01, R9-11 | features/domain/recording ui (FFmpeg downloader) | — | tools/ffmpeg/ffmpeg-windows.tsx | R9-14 | ffmpeg-missing, visual-w3-tools-b |
| S-COM-10 | Notification (toast) window | R5-12 | features/domain/tasks ui + features/core/notifications ui | — | notification/toast.tsx | R5-19 | shell-toast, visual-common, visual-shell |

#### Capture (S-CAP, 5 screens)

| Screen | Title | Built by | Rust home | Logic from | `$TS` source (`packages/ui-dom/src/`) | E2E card | `$TS` E2E files |
|---|---|---|---|---|---|---|---|
| S-CAP-01 | Region capture overlay | R5-11 | features/domain/capture ui | — | capture/region-overlay/annotation-toolbar.tsx, capture/region-overlay/draw.ts, capture/region-overlay/region-overlay.tsx | R5-18 | capture-overlay, capture-windows, overlay-lazy-annotation, region-capture-annotate, visual-capture |
| S-CAP-02 | Screen color picker overlay | R9-03 | features/domain/tools-screen ui | — | tools/color-picker/screen-color-picker-window.tsx | R5-18 | cov-a-color-picker, tool-windows, visual-capture, w3-mac-frozen-tools |
| S-CAP-03 | Scrolling capture window | R8-05 | features/domain/scrolling ui | — | capture/scrolling/scrolling-capture-window.tsx | R8-10 | capture-scrolling, capture-windows, cov-b-scrolling, visual-capture |
| S-CAP-04 | Scrolling capture region border | R8-05 | features/domain/scrolling ui | — | — | R8-10 | capture-scrolling, capture-windows, cov-b-scrolling, visual-capture, visual-w3-tools-b |
| S-CAP-05 | Auto capture window | R8-06 | features/domain/auto-capture ui | — | capture/auto-capture/auto-capture-window.tsx | R8-10 | capture-windows, cov-b-auto-capture, visual-capture |

#### Recording (S-REC, 3 screens)

| Screen | Title | Built by | Rust home | Logic from | `$TS` source (`packages/ui-dom/src/`) | E2E card | `$TS` E2E files |
|---|---|---|---|---|---|---|---|
| S-REC-01 | Screen recording window (recorder bar during recording) | R8-04 | features/domain/recording ui | — | recording/recorder-bar.tsx | R8-09 | cov-b-recorder, recording, visual-capture |
| S-REC-02 | Recorder setup bar (built-in recorder) | R8-04 | features/domain/recording ui | R8-03 | recording/recorder-setup.tsx | R8-09 | recorder-setup, visual-capture, visual-w3-tools-b |
| S-REC-03 | Screen recording options (FFmpeg) | R8-01, R8-04 | features/domain/recording ui (FFmpeg downloader) | — | settings/ffmpeg/ffmpeg-options-window.tsx | R8-09 | common-windows, cov-c-ffmpeg-options, visual-capture |

#### Settings (S-SET, 8 screens)

| Screen | Title | Built by | Rust home | Logic from | `$TS` source (`packages/ui-dom/src/`) | E2E card | `$TS` E2E files |
|---|---|---|---|---|---|---|---|
| S-SET-01 | Application settings | R5-13, R9-08, R9-09, R9-11 | features/core/settings ui | R2-04 | onboarding/checklist-list.tsx, settings/application/application-settings.tsx, settings/application/clipboard-formats-editor.tsx, settings/application/folder-editors.tsx +5 | R5-21 | checklist-page, cov-c-application-settings, cov-c-backup, cov-c-import-integrations, runtime-settings +3 |
| S-SET-01a | (variant; see design doc) | R5-13 | features/core/settings ui | — | settings/application/clipboard-formats-editor.tsx | R5-21 | cov-c-application-settings, visual-settings |
| S-SET-02c | (variant; see design doc) | R5-12, R5-14 | features/domain/tasks ui + features/core/notifications ui | — | settings/task/editors.tsx | R5-19 | cov-c-task-editors, settings-task-sweep, visual-settings |
| S-SET-02a | (variant; see design doc) | R5-14 | features/domain/{workflows,hotkeys,actions} ui | R4-11 | settings/task/editors.tsx | R5-21 | cov-c-task-editors, settings-task-sweep, visual-settings |
| S-SET-02 | Task settings (default task and per-workflow) | R5-14, R7-15, R9-03 | features/domain/{workflows,hotkeys,actions} ui | R2-03, R4-11 | settings/kit/control-view.tsx, settings/kit/pick-for.ts, settings/kit/settings-shell.tsx, settings/task/editors.tsx +1 | R5-21 | cov-c-task-editors, settings-task, settings-task-sweep, visual-settings |
| S-SET-02b | (variant; see design doc) | R5-14, R7-15 | features/domain/{workflows,hotkeys,actions} ui | — | settings/task/editors.tsx | R5-21 | cov-c-task-editors, visual-settings, watch-folders-settings |
| S-SET-02d | (variant; see design doc) | R5-14, R6-02 | features/domain/{workflows,hotkeys,actions} ui | — | editor/toolbar/toolbar-customization.tsx | R5-21 | visual-settings |
| S-SET-03 | Hotkey settings | R5-14 | features/domain/{workflows,hotkeys,actions} ui | R2-03, R2-15, R4-04, R5-04 | settings/workflows/hotkey-rows.ts, settings/workflows/hotkey-settings.tsx | R5-17 | cov-c-hotkeys, settings-hotkeys, settings-workflows, visual-settings |

#### Destinations (S-DEST, 7 screens)

| Screen | Title | Built by | Rust home | Logic from | `$TS` source (`packages/ui-dom/src/`) | E2E card | `$TS` E2E files |
|---|---|---|---|---|---|---|---|
| S-DEST-01 | Destination settings | R7-12 | features/domain/upload ui | R7-02, R7-04 | settings/destinations/destination-settings.tsx, settings/destinations/editors.tsx, settings/destinations/service-cards.tsx | R7-16 | cov-c-destination-editors, cov-c-service-cards, destinations, visual-destinations |
| S-DEST-02 | OAuth authorization (loopback listener) | R7-12 ¹ | features/domain/upload ui | R7-04 | settings/destinations/editors.tsx | R7-16 | cov-c-destination-editors, destinations, visual-destinations |
| S-DEST-03 | Send email | R7-13 ¹ | features/domain/upload ui | R7-11 | upload/option-windows.tsx | R7-16 | cov-d-dialogs, destinations, visual-destinations |
| S-DEST-04 | YouTube video options | R7-13 ¹ | features/domain/upload ui | R7-11 | upload/option-windows.tsx | R7-16 | cov-d-dialogs, destinations, visual-destinations |
| S-DEST-05 | Upload response | R7-13 | features/domain/upload ui | — | settings/custom-uploaders/custom-uploader-settings.tsx, upload/response-window.tsx | R7-16 | cov-d-response, custom-uploader, destinations, visual-destinations |
| S-DEST-06 | Select (custom uploader `{select:…}` prompt) | R7-12 | features/domain/upload ui | R7-03 | dialogs/parser-select.tsx | R7-16 | custom-uploader, visual-destinations |
| S-DEST-07 | Remote storage browser | R7-15 | features/domain/{watch-folders,remote-storage} ui | — | tools/remote-storage/remote-storage-browser.tsx | R7-16 | cov-b-remote-storage, destinations, visual-destinations |

#### Custom uploaders (S-CU, 2 screens)

| Screen | Title | Built by | Rust home | Logic from | `$TS` source (`packages/ui-dom/src/`) | E2E card | `$TS` E2E files |
|---|---|---|---|---|---|---|---|
| S-CU-01a | (variant; see design doc) | R7-12 | features/domain/upload ui | — | settings/custom-uploaders/custom-uploader-settings.tsx | R7-16 | custom-uploader, visual-destinations |
| S-CU-01 | Custom uploader settings | R7-12 | features/domain/upload ui | R7-03 | settings/custom-uploaders/custom-uploader-settings.tsx, settings/custom-uploaders/variable-field.tsx, settings/custom-uploaders/variables.ts | R7-16 | cov-c-custom-uploader, custom-uploader, visual-destinations |

#### Pipeline dialogs (S-PIPE, 6 screens)

| Screen | Title | Built by | Rust home | Logic from | `$TS` source (`packages/ui-dom/src/`) | E2E card | `$TS` E2E files |
|---|---|---|---|---|---|---|---|
| S-PIPE-01 | After capture | R5-12 | features/domain/tasks ui + features/core/notifications ui | — | pipeline/after-capture.tsx, pipeline/destination-label.ts, pipeline/preview-surface.tsx | R5-19 | cov-c-pipeline, pipeline-dialogs, visual-pipeline |
| S-PIPE-02 | Before upload | R5-12, R7-13 | features/domain/tasks ui + features/core/notifications ui | — | pipeline/before-upload.tsx, pipeline/destination-label.ts | R7-16 | cov-c-pipeline, pipeline-dialogs, visual-pipeline |
| S-PIPE-03 | After upload (upload complete) | R7-13 | features/domain/upload ui | — | upload/after-upload-window.tsx | R7-16 | cov-d-dialogs, pipeline-dialogs, visual-pipeline |
| S-PIPE-04 | File exists ("How should the file be saved?") | R5-12 | features/domain/tasks ui + features/core/notifications ui | — | pipeline/file-exists.tsx | R5-19 | pipeline-dialogs, visual-pipeline |
| S-PIPE-05 | Large file upload warning | R7-13 | features/domain/upload ui | — | pipeline/upload-confirm.tsx | R7-16 | pipeline-dialogs, visual-pipeline |
| S-PIPE-06 | Multi-file upload confirmation | R7-13 | features/domain/upload ui | — | pipeline/upload-confirm.tsx | R7-16 | pipeline-dialogs, visual-pipeline |

#### Upload windows (S-UPL, 4 screens)

| Screen | Title | Built by | Rust home | Logic from | `$TS` source (`packages/ui-dom/src/`) | E2E card | `$TS` E2E files |
|---|---|---|---|---|---|---|---|
| S-UPL-01 | Clipboard upload (clipboard content viewer) | R7-13 | features/domain/upload ui | — | upload/entry-windows.tsx | R7-16 | cov-d-dialogs, upload-entry-windows, visual-pipeline |
| S-UPL-02 | URL upload | R7-13 | features/domain/upload ui | — | upload/entry-windows.tsx | R7-16 | upload-entry-windows, visual-pipeline |
| S-UPL-03 | Shorten URL | R7-13 | features/domain/upload ui | R7-11 | upload/entry-windows.tsx | R7-16 | upload-entry-windows, visual-pipeline |
| S-UPL-04 | Text upload | R7-13 | features/domain/upload ui | — | upload/entry-windows.tsx | R7-16 | upload-entry-windows, visual-pipeline |

#### Editor (S-ED, 8 screens)

| Screen | Title | Built by | Rust home | Logic from | `$TS` source (`packages/ui-dom/src/`) | E2E card | `$TS` E2E files |
|---|---|---|---|---|---|---|---|
| S-ED-01 | Editor window and editor view | R6-01, R6-02, R6-03, R6-04 | features/domain/editor ui | R3-15, R3-16 | editor/background/background-panel.tsx, editor/canvas/editor-canvas.tsx, editor/canvas/viewport.ts, editor/editor-view.tsx +5 | R6-07 | cov-e-editor-canvas, cov-e-editor-panels, editor-background, editor-canvas, editor-tool-matrix +4 |
| S-ED-02 | Start screen (editor) | R6-04 | features/domain/editor ui | — | editor/session/dialogs.tsx | R6-07 | cov-e-editor-panels, editor-start-and-dialogs, visual-editor |
| S-ED-03 | New image | R6-04 | features/domain/editor ui | — | editor/session/dialogs.tsx | R6-07 | editor-start-and-dialogs, visual-editor |
| S-ED-04 | Exit confirmation | R6-04 | features/domain/editor ui | — | editor/session/dialogs.tsx | R6-07 | editor-start-and-dialogs, visual-editor |
| S-ED-05 | Insert image | R6-04 | features/domain/editor ui | R3-15 | editor/pickers/insert-image.tsx | R6-07 | cov-e-editor-panels, editor-start-and-dialogs, visual-editor |
| S-ED-06 | Emoji picker | R6-02 ¹ | features/domain/editor ui | R3-15 | editor/pickers/emoji-picker.tsx, editor/pickers/emoji.ts | R6-07 | cov-e-editor-panels, editor-pickers, editor-start-and-dialogs, visual-editor |
| S-ED-07 | Effect browser panel and effect parameter dialog | R6-03 | features/domain/editor ui | R3-04 | editor/effects/effect-parameters.tsx, editor/effects/effects-browser.tsx | R6-07 | cov-e-editor-panels, editor-tool-matrix, visual-editor |
| S-ED-08 | Customize toolbar | R6-02 | features/domain/editor ui | — | editor/toolbar/toolbar-customization.tsx | R6-07 | cov-e-editor-panels, editor-tool-matrix, visual-editor |

#### Image effects (S-FX, 3 screens)

| Screen | Title | Built by | Rust home | Logic from | `$TS` source (`packages/ui-dom/src/`) | E2E card | `$TS` E2E files |
|---|---|---|---|---|---|---|---|
| S-FX-01 | Image effects | R6-05 | features/domain/effects ui | R3-04 | image-effects/image-effects-window.tsx, image-effects/param-editors.tsx | R6-07 | cov-d-image-effects, image-effects-operations, image-effects-window, visual-editor |
| S-FX-02 | Package image effect | R6-05 | features/domain/effects ui | R3-04 | image-effects/packager-dialog.tsx | R6-07 | cov-d-image-effects, image-effects-operations, image-effects-window, visual-editor |
| S-FX-03 | Confirmation (image effects) | R6-05 | features/domain/effects ui | — | image-effects/packager-dialog.tsx | R6-07 | image-effects-operations, visual-editor |

#### History (S-HIST, 2 screens)

| Screen | Title | Built by | Rust home | Logic from | `$TS` source (`packages/ui-dom/src/`) | E2E card | `$TS` E2E files |
|---|---|---|---|---|---|---|---|
| S-HIST-01 | History | R7-14 | features/domain/history ui | R4-09 | history/history-window.tsx, history/modals.tsx, history/use-history.ts | R7-17 | cov-d-history, history-actions, history-window, shell-main-window, visual-history |
| S-HIST-02 | Image history | R7-14 | features/domain/history ui | — | history/image-history-window.tsx, history/modals.tsx, history/use-history.ts | R7-17 | history-image, history-no-os-thumbnails, visual-history |

#### Pin (S-PIN, 3 screens)

| Screen | Title | Built by | Rust home | Logic from | `$TS` source (`packages/ui-dom/src/`) | E2E card | `$TS` E2E files |
|---|---|---|---|---|---|---|---|
| S-PIN-01 | Pin to screen — startup | R6-06 | features/domain/{pin,viewer} ui | — | pin/pin-startup.tsx | R6-07 | pin-to-screen, visual-editor |
| S-PIN-02 | Pinned image window | R6-06 | features/domain/{pin,viewer} ui | — | pin/pinned-window.tsx | R6-07 | pin-to-screen, visual-editor |
| S-PIN-03 | Pin to screen options | R6-06 | features/domain/{pin,viewer} ui | — | pin/pin-options.tsx | R6-07 | cov-d-pin-options, pin-to-screen, visual-editor |

#### Viewer (S-VIEW, 1 screens)

| Screen | Title | Built by | Rust home | Logic from | `$TS` source (`packages/ui-dom/src/`) | E2E card | `$TS` E2E files |
|---|---|---|---|---|---|---|---|
| S-VIEW-01 | Image viewer | R6-06 | features/domain/{pin,viewer} ui | — | image-viewer/image-viewer-window.tsx | R6-07 | cov-d-toast-viewer, image-viewer, visual-editor |

#### Tools (S-TOOL, 29 screens)

| Screen | Title | Built by | Rust home | Logic from | `$TS` source (`packages/ui-dom/src/`) | E2E card | `$TS` E2E files |
|---|---|---|---|---|---|---|---|
| S-TOOL-01 | Image combiner | R9-05 | features/domain/tools-image ui | R3-17 | tools/image-tools/batch-tool-window.tsx, tools/image-tools/image-batch-windows.tsx | R9-13 | cov-a-image-tools, image-tools, visual-tools |
| S-TOOL-02 | Image splitter | R9-05 | features/domain/tools-image ui | — | tools/image-tools/image-single-windows.tsx | R9-13 | image-tools, visual-tools |
| S-TOOL-03 | Image resizer | R9-05 | features/domain/tools-image ui | — | tools/image-tools/image-batch-windows.tsx | R9-13 | cov-a-image-tools, image-tools, visual-tools |
| S-TOOL-04 | Image converter | R9-05 | features/domain/tools-image ui | — | tools/image-tools/image-batch-windows.tsx | R9-13 | cov-a-image-tools, image-tools, visual-tools |
| S-TOOL-05 | Image watermark | R9-05 | features/domain/tools-image ui | R3-14 | tools/image-tools/image-batch-windows.tsx | R9-13 | image-tools, visual-tools |
| S-TOOL-06 | Image thumbnailer | R9-05 | features/domain/tools-image ui | — | tools/image-tools/image-batch-windows.tsx | R9-13 | image-tools, visual-tools |
| S-TOOL-07 | Image comparer | R9-05 | features/domain/tools-image ui | R3-17 | tools/image-tools/image-single-windows.tsx | R9-13 | cov-a-image-tools, image-tools, visual-tools |
| S-TOOL-08 | Icon converter | R9-05 | features/domain/tools-image ui | — | tools/image-tools/image-single-windows.tsx | R9-13 | image-tools, visual-tools |
| S-TOOL-09 | Background remover | R9-02 | features/domain/tools-image ui | — | tools/background-remover/background-remover-window.tsx | R9-13 | cov-a-data-tools, tools-background-remover, visual-tools |
| S-TOOL-10 | OCR | R9-01 | features/domain/tools-data ui (ocr) | — | tools/ocr/ocr-window.tsx | R9-13 | cov-a-data-tools, cov-a-system-tools, ocr, ocr-packs, tool-windows +1 |
| S-TOOL-11 | QR code | R9-04 | features/domain/tools-data ui | R2-17 | tools/qr-code/qr-code-window.tsx | R9-13 | cov-a-system-tools, tools-data, visual-tools |
| S-TOOL-12 | Metadata | R9-04 | features/domain/tools-data ui | R2-12 | tools/metadata/metadata-window.tsx | R9-13 | cov-a-data-tools, tools-data, visual-tools |
| S-TOOL-13a | (variant; see design doc) | R9-02 | features/domain/tools-image ui | — | tools/analyze-image/analyze-image-windows.tsx | R9-13 | cov-a-analyze |
| S-TOOL-13 | Analyze image | R9-02 | features/domain/tools-image ui | — | tools/analyze-image/analyze-image-windows.tsx | R9-13 | cov-a-analyze, tool-windows, visual-tools |
| S-TOOL-14 | Video converter | R8-07 | features/domain/tools-video ui | — | tools/video-converter/video-converter-window.tsx | R8-10 | cov-b-video-converter, tool-windows, tools-video, visual-tools |
| S-TOOL-15 | Video trimmer | R8-08 | features/domain/tools-video ui | — | tools/video-trimmer/video-trimmer-window.tsx | R8-10 | cov-b-video-trimmer, tools-video, visual-tools |
| S-TOOL-16 | Video thumbnailer | R8-07 | features/domain/tools-video ui | — | tools/video-thumbnailer/video-thumbnailer-window.tsx | R8-10 | cov-b-video-thumbnailer, tools-video, visual-tools |
| S-TOOL-17 | Video player | R8-08 | features/domain/tools-video ui | — | tools/video-player/video-player-window.tsx | R8-10 | cov-b-video-player, tools-video, visual-tools |
| S-TOOL-18 | Animated GIF maker | R8-08 | features/domain/tools-video ui | — | tools/gif-maker/gif-maker-window.tsx | R8-10 | cov-b-gif-maker, tools-video, visual-tools |
| S-TOOL-19 | Animated GIF trimmer | R8-08 | features/domain/tools-video ui | — | tools/gif-trimmer/gif-trimmer-window.tsx | R8-10 | cov-b-gif-trimmer, tools-video, visual-tools |
| S-TOOL-20 | Hash checker | R9-04 | features/domain/tools-data ui | R2-17 | tools/hash-checker/hash-checker-window.tsx | R9-13 | cov-a-system-tools, tools-data, visual-tools |
| S-TOOL-21 | Directory indexer | R9-04 | features/domain/tools-data ui | R2-17 | tools/directory-indexer/directory-indexer-window.tsx | R9-13 | cov-a-data-tools, tools-data, visual-tools |
| S-TOOL-22 | Borderless window | R9-06 | features/domain/tools-screen ui | — | tools/window-tools/window-tools-windows.tsx | R9-13 | system-tools, visual-tools |
| S-TOOL-23 | Inspect window (+ picker overlay) | R9-06 | features/domain/tools-screen ui | R5-03 | tools/window-tools/window-tools-windows.tsx | R9-13 | cov-a-system-tools, system-tools, visual-tools, w3-tools-b-window-tools |
| S-TOOL-24 | Ruler | R9-03 | features/domain/tools-screen ui | R2-16 | tools/ruler/ruler-window.tsx | R9-13 | cov-a-system-tools, tool-windows, visual-tools, w3-mac-frozen-tools, w3-tools-b-ruler |
| S-TOOL-25 | Mouse highlighter | R9-03 | features/domain/tools-screen ui | — | tools/mouse-highlighter/mouse-highlighter-windows.tsx | R9-13 | cov-a-system-tools, system-tools, visual-tools, w3-tools-b-window-tools |
| S-TOOL-26 | Clipboard viewer | R9-06 | features/domain/tools-screen ui | — | tools/clipboard-viewer/clipboard-viewer-window.tsx | R9-13 | cov-a-system-tools, system-tools, visual-tools, w3-tools-b-window-tools |
| S-TOOL-27 | Monitor test | R9-06 | features/domain/tools-screen ui | — | tools/monitor-test/monitor-test-window.tsx | R9-13 | cov-a-system-tools, system-tools, visual-tools, w3-tools-b-window-tools |
| S-TOOL-28 | Network monitor | R9-06 | features/domain/tools-screen ui | — | tools/network-monitor/network-monitor-window.tsx | R9-13 | cov-a-system-tools, system-tools, visual-tools, w3-tools-b-window-tools |

#### Rebuild-only (S-NEW, 10 screens)

| Screen | Title | Built by | Rust home | Logic from | `$TS` source (`packages/ui-dom/src/`) | E2E card | `$TS` E2E files |
|---|---|---|---|---|---|---|---|
| S-NEW-01 | Permissions onboarding (first run) | R5-15 | features/core/{permissions,logs} ui + crates/shell app windows | — | onboarding/checklist.tsx, onboarding/onboarding.tsx | R5-16 | cov-c-onboarding, onboarding, visual-common, w3-mac-permissions |
| S-NEW-02 | Checklist page (application settings) | R5-15 | features/core/{permissions,logs} ui + crates/shell app windows | — | onboarding/checklist-page.tsx, onboarding/checklist.tsx | R5-16 | checklist-page, cov-c-onboarding, onboarding, permission-toast, shell-app-windows +2 |
| S-NEW-03 | Import from an existing ShareX | R5-13 | features/core/settings ui | R4-02 | settings/application/application-settings.tsx, settings/import-report/import-wizard.tsx | R5-16 | cov-c-import-integrations, import-wizard, visual-destinations |
| S-NEW-04 | Import report | R5-13 ¹ | features/core/settings ui | R4-02 | settings/import-report/import-report.tsx, settings/import-report/import-wizard.tsx | R7-16 | cov-c-import-integrations, import-wizard, visual-destinations |
| S-NEW-05 | macOS application menu, Dock menu; Linux tray fallback | R5-09 ¹ | features/domain/tray ui + crates/shell menus.rs | R2-18, R5-04 | — | R5-20 | settings-fanout, shell-tray-menu |
| S-NEW-06 | FFmpeg missing prompt | R8-01 | features/domain/recording ui (FFmpeg downloader) | — | tools/ffmpeg/ffmpeg-windows.tsx | R9-14 | cov-d-empty-states, ffmpeg-missing, visual-common |
| S-NEW-07 | Web shell | dropped ² | — | — | — | — | — |
| S-NEW-08 | Mobile Home and navigation | dropped ² | — | — | — | — | — |
| S-NEW-09 | OCR language packs | R9-01 | features/domain/tools-data ui (ocr) | — | tools/ocr/ocr-packs-window.tsx, tools/ocr/ocr-window.tsx | R9-13 | cov-a-data-tools, ocr-packs, visual-tools |
| S-NEW-10 | Server trust prompt (FTPS / SFTP) | R7-13 ¹ | features/domain/upload ui | R7-11 | upload/server-trust-prompt.tsx | R7-16 | cov-d-dialogs, destinations, visual-destinations |

### B §6 · Screen checklist (copy into the handoff of each UI card)

```
[ ] spec read: docs/design/screens/<file>.md § S-…; $TS component read
[ ] logic in the feature crate (no egui), unit tests ported
[ ] viewport declared (id = $TS window kind, kind, default/min size, a11y root = lowercase S-ID)
[ ] every control drawn with id "<s-id>.<control>"; texts from en.ftl
[ ] no inline decisions (cargo xtask ui-rule); comments (cargo xtask comments)
[ ] kittest: one test per state + $TS ui-dom tests ported with the same names
[ ] E2E + visual cases ported (or listed for the E2E card); E2E-REPORT.md rows updated
[ ] cargo xtask trace --card <id> [--side e2e] green for the S-IDs
```

## Appendix C · Integration tests

> Inside this appendix a bare `§n` means this appendix's section (`C §n`); `main §n` means the run sheet above.

**What "integration" means here:** more than one real unit working together, with fakes only at the platform, clock
and HTTP edges. There are three kinds:

1. **Composition:** several real features on one kernel.
2. **Contract:** a real native backend running the same suite as the fake.
3. **Oracle:** a Rust library replaying values exported from `$TS`.

### C §0 · State today

| Kind | Exists | Gap |
|---|---|---|
| Feature on the real kernel (`TestKernel` + fake platform) | yes, in all 17 features (`tests/commands.rs`, `tests/robustness.rs`) | — |
| **Two or more real features together** | **none.** Every test is `KernelBuilder::new().add(<one feature>).add(<probe/stub>)` | cross-feature events, slices and commands are untested |
| Headless composition root | none (R4-12 todo) | the R4-05 "unhandled jobs = 0" check and I12 (duplicates fail at start-up) are unchecked across features |
| Flow-scenario sweep (FS ids) | none (R4-13 todo) | 89 FS ids have no unit test |
| `$TS` main-process integration tests (`apps/desktop/test`, 91 files, 466 cases) | none ported | §5 |
| Platform contract suites | fakes and macOS native | Windows and Linux |
| Oracle corpora | naming 2,112 · FFmpeg argv 336 · effects 914 | annotations, beautifier, pipeline plans, settings, upload shapes, metadata (§I8) |
| HTTP exchange fixtures | none | every destination test (§I6) |
| Streaming process | `Process::wait` blocks | live FFmpeg progress and kill (§I7) |

### C §I1 · `features/catalog` + `apps/cli` (card R4-12)

The headless composition is created first, so that every later test can use it.

**Create:**

- `features/catalog/` (crate `sx-catalog`, L3/L5 per `xtask/layers.toml`; add it to `layers.toml` if it is missing).
- `apps/cli/` (crate `sharex-cli`).

```rust
// features/catalog/src/lib.rs
//! Every feature in install order (architect §9.1). Ported from: $TS apps/cli/src/services.ts, apps/desktop/src/main/create-services.ts.

/// What the composition needs from outside: the platform bundle plus the per-run values the constructors take.
pub struct CatalogConfig { /* os, arch, version, path_env, recovery folder, languages, settings deps, ShotSink … */ }

/// Adds every headless feature, core first, then domain in dependency order.
pub fn all(builder: KernelBuilder, platform: &Platform, cfg: &CatalogConfig) -> KernelBuilder {
    // One handler table shared by jobs (dispatch) and filled from the registry after install (R4-05).
    let table = HandlerTable::new();
    builder
        .add(Settings::new(cfg.settings_deps()))           // features/core/settings: new(deps: SettingsDeps)
        .add(Appearance::new(&cfg.languages))              // new(languages: &[&str])
        .add(Logs::new(platform))
        .add(Notifications::new(platform))
        .add(Permissions::new(platform))
        .add(Recent::new(platform))
        .add(Recovery::new(platform, cfg.recovery_folder.clone()))
        .add(Jobs::new(platform, table.clone()))
        .add(Hotkeys::new(platform, cfg.hotkey_platform))
        .add(Workflows::new(platform.clone()))
        .add(Tasks::new(platform, cfg.clock.clone()))
        .add(History::new(platform))
        .add(Actions::new(platform, cfg.os, cfg.search_path.clone()))
        .add(AutoCapture::new(platform, cfg.shot_sink.clone()))
        .add(Recording::new(platform, cfg.os, cfg.arch, cfg.path_env.clone()))
        .add(/* tools-video: check its lib.rs for the Feature type and constructor */)
        .add(Update::new(platform, &cfg.version))
}
```

The constructor signatures above are the real ones on 2026-11-27 (`grep -n "pub fn new" features/*/*/src/lib.rs`);
re-check them before writing. `features/domain/tools-video` exposes no `pub struct` in `lib.rs`, so read the crate to
find its `Feature` value. Take the install order from each feature's `requires()`; the builder rejects a wrong order.
After `start()`, call `table.fill_from(&registry)` (`features/domain/jobs/src/state.rs`) and dispatch `jobs.configure`
from the settings slice (R4-05).

**Tests** (`features/catalog/tests/`):

| File | Test | Asserts |
|---|---|---|
| `build.rs` | `all_features_install_in_order` | `TestKernel::with(all(KernelBuilder::new(), &p, &cfg)).platform(p.clone()).start()` is `Ok`, with `p = fake_platform()` |
| `build.rs` | `no_contribution_conflicts` | the contribution tables have no duplicates (a builder error would show it) |
| `unhandled_jobs.rs` | `every_job_is_handled_or_marked_pending` | dispatch the existing `jobs.status` command (`features/domain/jobs/src/commands.rs`): its `unhandled` list is **empty**. Jobs whose feature is not written yet are marked with the existing `jobs.mark_pending` command, naming the card that will handle them, so they appear in `not_yet_ported` instead. Second test: every `not_yet_ported` entry names a card whose STATUS is not `done` |
| `apps/cli/tests/cli.rs` (`assert_cmd`) | `commands_lists_every_command`, `inspect_prints_state_json`, `config_path_prints_the_personal_folder`, `unknown_command_exits_2` | stdout, `--json`, exit codes copied from `$TS` `apps/cli/test` |

### C §I2 · Full-composition robustness (R4-13)

```rust
// features/catalog/tests/robustness.rs
/// Covers: invariants I2 (a failed or panicking command changes nothing) and I3 (every origin goes through the same pipeline)
#[test]
fn the_whole_app_survives_junk_from_every_origin() {
    let p = fake_platform();
    let mut k = TestKernel::with(all(KernelBuilder::new(), &p, &test_config())).platform(p).start().unwrap();
    let report = robustness::run(&mut k);
    assert!(report.violations.is_empty(), "{:?}", report.violations);
    assert_eq!(report.dispatched, k.registry_len() * Origin::ALL.len() * robustness::junk_params().len());
}
```

Done when it is green with 0 violations. Any violation is a bug in the feature, never in the harness.

### C §I3 · Cross-feature flow tests, one file per flow group (R4-13)

Write them in `features/catalog/tests/flows/`, with `/// Covers: [FS-…]` on each test. The FS ids come from
`docs/flow/<nn>-*.md`; run `cargo xtask trace --verbose | grep FS-` for the open ones. Today 89 are open: FS-01 (7),
FS-05 (10), FS-06 (2), FS-11 (5), FS-12 (3), FS-14 (4), FS-15 (5), FS-16 (2), FS-17 (3), FS-18 (5), and more owned by
UI cards.

The headless ones R4-13 can close now:

| File | Flow | Steps (dispatch as the given origin; `settle()` after each) | Asserts |
|---|---|---|---|
| `fs01_settings_lifecycle.rs` | FS-01-04..09, 11 (`docs/flow/01-*`) | start on fs seeded with `fixtures/settings/<case>` → `settings.set` → advance debounce → backup rotation → `.sxb` export/import → reset | file bytes on the fake fs; backups count; secrets never in JSON (`SecureStore` fake holds them) |
| `fs06_after_capture.rs` | FS-06-06, 09 | `tasks.start_image` with after-capture flags (save, copy, add to history) | the file is on the fake fs before any upload/action step is requested (I16; the existing `tasks.persist_first` path); the clipboard fake has the image; the **history feature** has a row (tasks dispatches `history.record`) |
| `fs16_notifications.rs` | FS-16-04, 06 | task completes/fails | `notifications` slice has the toast with the right action ids; sound log of the fake |
| `fs17_history.rs` | FS-17-07, 09, 10 | tasks complete → history append → filter/search → delete | rows in the fake history DB, order and filter results equal to `$TS` |
| `hotkeys_workflows_jobs.rs` | (from `$TS` `services/hotkey-workflow-services.test.ts`) | `settings.set` a workflow with a hotkey → `platform().hotkeys` fake press | the hotkey registered; press → `workflows` → `jobs` → `tasks` started with that workflow's settings |
| `recovery_tasks.rs` | (R4-10 + R4-07) | task saves to the recovery folder then "crashes" (drop the kernel mid-task) → restart | the recovery feature lists the file; `recovery.restore` reopens it |

Template (the command ids are real; take each one's params type from its `commands.rs` before writing):

```rust
/// Covers: [FS-06-06]
#[test]
fn image_task_saves_first_and_appends_history() {
    let mut k = app();                                  // all(..) + fake_platform() + seeded settings
    k.dispatch_as(Origin::Hotkey, "tasks.start_image", json!({ /* params of tasks.start_image */ })).unwrap();
    k.settle().unwrap();
    // Persist-before-risk: the saved file exists on the fake fs.
    assert!(k.platform().fs.exists(&expected_path()).unwrap());
    // Cross-feature: tasks dispatched history.record, so the history DB has the row.
    let rows = k.platform().history.query(&HistoryFilter::default()).unwrap();
    assert_eq!(rows.len(), 1);
}
```

When a test needs to observe order (for example "saved before upload requested"), and the fake has no way to show it,
add a write log to the fake in `crates/platform/src/fake` with its own test. Check the `FileSystem` trait for the real
method names (`exists` above is a placeholder). Do not stub the thing under test.

### C §I4 · Restart round trips (R4-13)

```rust
#[test]
fn state_survives_a_restart() {
    let fs = MemoryFileSystem::new();                    // Clone shares the same Arc<Mutex<State>>, so both kernels see one disk
    let before = {
        let mut k = app_on(fs.clone());                  // app_on: fake_platform() with p.fs = Arc::new(fs)
        k.dispatch_as(Origin::Ui, "settings.set", json!({"path": "General.ShowTray", "value": false})).unwrap();
        k.dispatch_as(Origin::Ui, "tasks.start_image", json!({ /* params of tasks.start_image */ })).unwrap();
        k.settle().unwrap();
        k.advance(Duration::from_secs(2)).unwrap();      // past the persist debounce
        persistent(k.view().inspect())                   // test helper to write: drop the volatile slices from the JSON
    };
    let k = app_on(fs);
    assert_eq!(persistent(k.view().inspect()), before);
}
```

Port the logic half of these three `$TS` E2E files: `settings-lifecycle`, `history-append` and
`overlay-crash-recovery`. Mutation check: skip the debounced write, and the test must fail.

### C §I5 · Port the `$TS` main-process integration tests

`$TS` `apps/desktop/test` has 91 files and 466 cases. They test the Electron main process with fakes, so each one
becomes a Rust integration test in the card below. Use the same test names. Before you port a file, check whether the
native or platform cards already ported some of its cases:
`git grep -n "<test name>" -- crates features`.

| Rust card | Files | Cases | `$TS` files (`apps/desktop/test/<name>.test.ts`) |
|---|---|---|---|
| R4-13 (catalog tests) | 9 | 35 | event-routing, intents, intent-handlers, shell-jobs, tool-jobs, pipeline-steps, default-actions, desktop-capabilities, ipc-symbols (becomes "every command id is unique and documented") |
| R5-08 (`apps/desktop/tests/`) | 15 | 63 | startup, startup-order, deferred-start, session-end, crash-recovery, error-reporter, idle-release, responsive-pids, fake-clock, e2e-dialogs, test-uploads, renderer, main-bundle-split (becomes the binary-size check), bench-probes, bench-soak (go to R9-16) |
| R5-01 | 11 | 37 | dialogs, open-file, external-url, login-item, program-confirm, printer, notifications-sound, history-store-worker, history-window-cache, media-protocol, cloud-folder |
| R5-02 | 14 | 99 | capturer, native-display-grabber, cursor-source, capture-targets-cache, capture-warmup, wallpaper-png, wallpaper-reader, picture-scaler, picture-size, frame-chunks, parallel-encode, row-pool, imaging, task-thumbnail |
| R5-03 | 9 | 59 | clipboard, input-synthesizer, permission-inspector, native-helper, windows-helper-script, overlay, overlay-window, window-defaults, window-sizes |
| R5-04 | 7 | 35 | hotkeys, tray, tray-icon, electron-secure-store, dpapi-decryptor, app-menu-mac, app-menu-win |
| R5-09 | 2 | 16 | main-window, actions-toolbar (R9-07 part) |
| R5-12 | 1 | 10 | toast |
| R5-13 | 1 | 3 | runtime-settings-host |
| R6-04 | 4 | 22 | editor-host, editor-sessions, editor-transcode, editor-window-size |
| R7-13 | 1 | 5 | uploader-prompts |
| R8-01, R8-04 | 4 | 14 | ffmpeg-ui, recorder-tray, recorder-windows, recorder-windows-reuse |
| R9-01, R9-02 | 4 | 19 | ocr-host, tesseract-ocr, analyze-host, background-removal |
| R9-03, R9-06 | 2 | 7 | mouse-highlighter-host, frozen-tool-windows |
| R9-09 | 3 | 12 | os-integration, native-messaging-host, native-host-binary |
| R9-11 | 4 | 30 | updater, update-host, packaging, verify-mac-signature |

Electron-only cases are dropped, with a line in the handoff that names the case and gives the reason. Examples:
`ipc-symbols` cases about preload bridging, and `main-bundle-split` cases about chunk files. Every other case must be
ported.

`packages/core/test/stores/stores-wiring.test.ts` and `services/hotkey-workflow-services.test.ts` also go to R4-13.

### C §I6 · Fake HTTP replay and exchange fixtures (R2-08 + R7-02; unblocks R7-04..R7-11)

`$TS` keeps its HTTP exchanges inline in `packages/core/test/uploaders/destinations/*.test.ts` and `helpers.ts`. Copy
them into fixture files, so that the Rust destination tests and the E2E mock server share them.

**Format:** `fixtures/http/<destination>/<case>.json`. Add one row per file to `fixtures/MANIFEST.md` with its `$TS`
source line.

```json
{
  "source": "$TS packages/core/test/uploaders/destinations/imgur.test.ts › uploads an image anonymously",
  "request": {
    "method": "POST",
    "url": "https://api.imgur.com/3/image",
    "headers": { "authorization": "Client-ID {{client_id}}" },
    "body": { "kind": "multipart", "fields": { "type": "file" }, "files": [{ "name": "image", "filename": "a.png" }] }
  },
  "response": { "status": 200, "headers": { "content-type": "application/json" },
                "body": { "data": { "link": "https://i.imgur.com/x.png", "deletehash": "d" }, "success": true } },
  "expect": { "url": "https://i.imgur.com/x.png", "deletion_url": "https://imgur.com/delete/d" }
}
```

**Code.** Reuse what exists. `crates/platform/src/fake/net.rs` already has `Exchange` (method, url, `match_query`,
body, outcome, `fail_after_bytes`, chunk) and `ReplayHttpClient` (replays in order, fails on a differing request with a
diff, and `unused()` lists exchanges nobody asked for). Add:

- `crates/test-support/src/http.rs`: `exchanges(destination: &str) -> Vec<(Exchange, Expect)>`, which reads the
  fixture JSON and builds `Exchange` values. If headers have to be matched, extend `Exchange` with an optional
  `headers` field and add a contract test for it.
- `libs/uploaders/src/request.rs`: the port of the `$TS` Requester (streams, progress, retries, redirects), on the
  platform `HttpClient` trait.

Each destination test is then one loop:

```rust
/// Covers: [F-DST-001]
#[test]
fn imgur_exchanges() {
    for (exchange, expect) in exchanges("imgur") {
        let http = ReplayHttpClient::new(vec![exchange]);
        let out = /* the ported Imgur uploader */ upload(&http, &expect.input).unwrap();
        assert_eq!(out, expect.output, "{}", expect.source);
        assert!(http.unused().is_empty());
    }
}
```

### C §I7 · Read process output while it runs (R1-11, then R8-01/R8-07/R8-08)

`crates/platform/src/process.rs` already has `ProcessRunner::spawn(SpawnRequest) -> Box<dyn Process>`, and `Process`
has `write_stdin`, `wait` and `kill_tree`. **What is missing** is reading stdout/stderr lines *before* `wait` returns,
so progress arrives only after the run. Add one method to `Process`:

```rust
/// Next output line (stdout or stderr, tagged), waiting at most `timeout`; Ok(None) once both streams are closed.
fn next_line(&mut self, timeout: Duration) -> PlatformResult<Option<OutputLine>>;
```

Implement it in the fake and in the native runner (a reader thread per stream feeding a channel).

**Contract suite** (`contract/process.rs`), run on the fake and on native:

- lines arrive before `wait` returns;
- `write_stdin(b"q")` ends `fixtures/fake-ffmpeg` gracefully;
- `kill_tree` ends the process within 2 s;
- a missing binary is an error, not a panic.

**Then close:**

- R8-07: converter progress `[25, 50, 100]` observed **before** exit;
- R8-01: kill mid-download;
- R8-08: stop the trim.

### C §I8 · Oracle corpora still to export (R0-09, local-any with Node 22)

The generator is on branch `oracle/export` (`0e6b80d1`), in `packages/core/test/oracle-export.test.ts` of a `$TS`
worktree. Add one exporter per row, run `npx vitest run test/oracle-export.test.ts`, and copy the output to
`fixtures/oracle/<area>/` with its MANIFEST and hashes (`cargo xtask fixtures --check-oracle`).

| Corpus | `$TS` source | Rust consumer test |
|---|---|---|
| annotations | `packages/core/src/features/editor` annotation renderers (SVG/pixel per shape and option set) | `libs/annotations/tests/oracle.rs` |
| beautifier | `features/beautifier`, `features/watermark`, `features/thumbnails` | `libs/beautify/tests/oracle.rs` |
| pipeline plans | the pipeline planner (job + settings, giving an ordered step list) | `libs/pipeline-plan/tests/oracle.rs` |
| settings round trips | settings normaliser + migrations (input JSON, giving normalised JSON) | `libs/config/tests/oracle.rs` |
| upload shapes | `features/uploaders` request builders (destination + config, giving a request) | `libs/uploaders/tests/oracle.rs` (with §I6) |
| metadata | `formats` metadata readers (file, giving tags) | `libs/metadata/tests/oracle.rs` |

### C §I9 · Native contract runs on every OS (R5-01..R5-04, R7-01, R8-02)

The suites already exist. Run them on each OS and paste the counts into the card's handoff:

```
cargo test -p sx-platform --features native-tests            # macOS, Windows, Linux (X11), Linux (Wayland session)
cargo test -p sx-platform --features native-tests -- --ignored net   # trust store / proxy (R7-01)
```

On macOS, the clipboard cases overwrite the real pasteboard, so run them when nothing important is on it. On Linux,
run once under `xvfb-run -a` (CI) and once in a real Wayland session (portal capture).

### C §I10 · Integration done-checklist (per card that adds a feature)

```
[ ] feature added to features/catalog all(); build.rs + unhandled_jobs.rs still green (its jobs removed from jobs.mark_pending)
[ ] catalog robustness green
[ ] at least one flow test that crosses into another real feature (events or slices it reads/writes)
[ ] restart round trip if the feature persists anything
[ ] its $TS apps/desktop/test files ported (table I5) or dropped with a reason
```

## Appendix D · E2E and visual tests

> Inside this appendix a bare `§n` means this appendix's section (`D §n`); `main §n` means the run sheet above.

**What E2E means here:** start the real `sharex` binary (built with the cargo feature `e2e`), drive it only through
the control channel the way a user would, and check the **system**:

- files in a temp personal folder;
- the fake clipboard, sound, launcher and shell logs;
- requests received by the mock HTTP server;
- the history DB;
- the AccessKit tree and screenshots.

This is the same method as `$TS` (Playwright on Electron), moved to a TCP JSON channel inside the app (architect §7.13,
§9.14).

### D §1 · State today

There is no E2E:

| Piece | State |
|---|---|
| `crates/shell`, `crates/control`, `crates/e2e-client`, `apps/desktop` | do not exist |
| `cargo xtask e2e` | a stub, pointing at the wrong card (R5-16; it should be R5-07) |
| `.github/workflows/e2e.yml` | skips itself until `apps/desktop/Cargo.toml` exists (matrix: windows-latest, macos-14, ubuntu-22.04 with xvfb) |
| `apps/desktop/tests/e2e/E2E-REPORT.md` (CLAUDE.md rule 10) | does not exist |
| Proof of method | spike RS5 (R0-14) on a real macOS window: inspect, click, type, settle and screenshot. Medians: ping 0.14 ms, inspect 0.5 ms, click 50 ms, screenshot 67 ms. No auth and no headless run yet |
| `$TS` to port | 182 files · 1,019 `test(` calls (1,199 entries with `.each`) · 348 macOS baselines |
| Trace | 770 of 788 ids have no E2E; 111 of 115 screens have no E2E or visual test |

Order: R5-05 → R5-06 → **R5-07 (§2–§5)** → R5-08 + R5-16 smoke (§6) → each E2E card (§7). No E2E test can be written
before R5-07.

### D §2 · The control channel: `crates/control` (R5-07)

Compiled only with the cargo feature `e2e`. Invariant I14 says release builds contain none of it; add an xtask check
that `cargo tree -p sharex-desktop --release -e features` has no `e2e`.

**Start-up gate.** The app listens only when **both** `SHAREX_CONTROL_PORT` and `SHAREX_CONTROL_TOKEN` are set. The
first request must be `auth {token}`; anything else, or a wrong token, closes the connection. The transport is
localhost TCP, one JSON object per line, one reply per request. Limits: 1 MiB per line, and an idle timeout of 10 min.

**Methods** (architect §7.13; the protocol reference goes in `docs/control-protocol.md`, written in this card):

| Method | Args | Reply | Port of `$TS` |
|---|---|---|---|
| `auth` | `{token}` | `authenticated` | — |
| `engine.commands` | — | every command id + metadata | `unsupportedJobs`, `acceleratorsOf` |
| `engine.execute` | `{id, params}` (origin `Control`) | command output or error | `triggerJob`, `triggerJobOnFile`, `patchSettings`, `seedTasks` |
| `state.inspect` | `{feature?, since?}` | slices (blobs as metadata) or `unchanged` | `tasksOf`, `readApplicationConfig`, `stateOf` |
| `ui.inspect` | `{viewport?}` | AccessKit tree per open viewport (role, label, id, bounds, enabled, value), frame number, `settled` | `testIdsIn`, `screenRoot`, `control`, `isWindowVisible` |
| `ui.clickId` / `ui.clickText` / `ui.click` / `ui.drag` / `ui.key` / `ui.text` / `ui.wheel` | target + data | `queued` | Playwright `click`, `fill`, `press`, `dragRegion`, `drag`, `clickAt` |
| `ui.screenshot` / `ui.resize` | `{viewport}` | PNG bytes (base64) / ok | `page.screenshot`, `steadyScreen` |
| `platform.fake.*` | `hotkey.press {accelerator}`, `tray.click {item}`, `watch.drop {path}`, `clock.set/advance {ms}`, `clipboard.read/write`, `launcher.log`, `sound.log`, `shell.log`, `toast.log`, `dialog.answer {kind, answer}`, `cursor.set {x,y}` | result | `pressAccelerator`, `clickTrayItem`, `answerOpenDialog`, `answerDialog`, `readClipboard`, `putClipboardBitmap`, `soundLog`, `shellLog`, `toastLog`, `setCursor` |
| `app.reset` | — | ok: forgets windows, clipboard, logs, queued answers, tasks (the `$TS` `__sharexTest.reset`) | `resetApp` |
| `app.settle` | `{timeout_ms}` | ok when the inbox, jobs, effects and timers are idle and a frame is drawn | `whenIdle`, `waitFor` |
| `app.quit` | `{force?}` | `{}` | `close` |

**Fakes switched by environment** (`apps/desktop/src/e2e_fakes.rs`, the same names as `$TS`, so the E2E ports keep
their setup lines):

| Variable | Fake | Variable | Fake |
|---|---|---|---|
| `SHAREX_E2E_FAKE_CAPTURE=<fixtures/display-layouts/x>` | displays + capturer from a layout folder | `SHAREX_E2E_FAKE_WINDOWS=<json>` | window list |
| `SHAREX_E2E_FAKE_CLOCK=1` | scheduler clock driven by `clock.advance` | `SHAREX_E2E_SHELL_STUB=1` | launcher/explorer/browser record instead of open |
| `SHAREX_E2E_PERMISSIONS=<json>` | permission inspector answers | `SHAREX_E2E_POLICIES=<json>` | policy source |
| `SHAREX_E2E_UPLOAD_SERVER=<url>` | provider hosts rewritten to the mock server as `/__host/<host><path>` (needs the R7-01 rewrite hook) | `SHAREX_E2E_FAKE_UPDATE=<json>` | update feed |
| `SHAREX_E2E_FAKE_INTEGRATION=1` | OS integration registry | `SHAREX_E2E_HOTKEY_PLATFORM=<os>` | per-OS hotkey defaults |
| `SHAREX_E2E_FAKE_SCROLL=<json>` | scrolling frames | `SHAREX_E2E_LOGIN_LAUNCH=1` | launched at login |
| `SHAREX_E2E_START_SCREEN`, `SHAREX_E2E_NO_OS_THUMBNAILS`, `SHAREX_E2E_DOCUMENTS`, `SHAREX_E2E_TEMP`, `SHAREX_E2E_EXE_DIR`, `SHAREX_E2E_RESOLVE_FOLDER` | folders and first-run switches | `SHAREX_E2E_TOAST_REFRESH_MS`, `SHAREX_E2E_OVERLAY_REFRESH_MS`, `SHAREX_E2E_IMAGING_RECYCLE_MS`, `SHAREX_E2E_FILE_TYPES_DELAY_MS` | timing knobs |

**R5-07 tests** (`crates/control/tests/`):

- no token, so no listener (connect is refused);
- wrong token, so the connection is closed;
- a line over 1 MiB is refused and the channel stays alive;
- an unknown method gives an error reply, and the channel stays alive;
- `ui.clickId` on an unknown id gives an error naming the id;
- `app.settle` times out with a list of what is still busy.

### D §3 · The client: `crates/e2e-client` (R5-07)

It mirrors `$TS` `apps/desktop/e2e/support/*`, with one Rust module per `$TS` file and the same function names in
snake_case, so a ported test reads like the original.

| `$TS` support file | Rust module | Main items |
|---|---|---|
| `session.ts` (`useSession`) | `session.rs` | `Session::start(opts)` launches the app once per test file (a `static` `OnceLock` per file), with the mock server; `session.reset()` runs before each test (`app.reset`, server reset, delete screenshots, keep settings) |
| `harness.ts` | `harness.rs` | `launch_app`, `wait_for`, `trigger_job`, `trigger_job_on_file`, `press_accelerator`, `tray_menu`, `tasks_of`, `open_window`, `when_idle`, `read_clipboard`, `put_clipboard_bitmap`, `screenshot_files`, `patch_settings`, `read_application_config`, `shell_log`, `toast_log`, `sound_log`, `seed_tasks`, `work_area_size` |
| `mock-server.ts` | `mock_http.rs` (re-exports `crates/test-support::servers::mock_upload_server`) | `MockServer::start()`, `received()`, `reply(match, MockReply)`, `reset()`; uses the `fixtures/http` exchanges (App. C §I6) |
| `pipeline.ts` | `pipeline.rs` | `use_mock_uploader`, `answer_open_dialog`, `uploads_of`, `multipart_file_name`, `close_pipeline_windows` |
| `capture.ts` | `capture.rs` | `set_cursor`, `native_calls`, `saved_shot`, `main_hides`, `toast_shown`, `click_tray_item` |
| `editor.ts` | `editor.rs` | `open_editor`, `wait_for_picture`, `to_screen`, `drag`, `click_at`, `grey_png`, `answer_dialog` |
| `recording.ts` | `recording.rs` | `recorder_tray`, `start_job`, `ffmpeg_runs`, `media_files`, `wait_state`, `record_once` (with `fixtures/fake-ffmpeg`) |
| `history-fixture.ts` | `history_fixture.rs` | `solid_png`, `seed_history_db`, `make_fixture_folder` |
| `settings-sweep.ts` | `settings_sweep.rs` | `sweep_page`, `check_states`, `wait_saved` (clicks every editable control and checks that the config file changed) |
| `screens.ts` | `screens.rs` | `screen_root(s_id)`, `control(s_id, name)`, `test_ids_in`, `set_theme` |
| `visual.ts` | `visual.rs` | `compare_baseline`, `steady_screen`, `expect_baselines`. Thresholds copied from `$TS`: **channel tolerance 8, max 0.2 % different pixels** (`MAX_DIFFERENT_SHARE = 0.002`); the PNG diff comes from the R3-02 golden harness |
| `png.ts` | `png.rs` | `decode_png`, `pixel_at`, `fixture_pixel` |

`failure.rs`: when a test fails, the client saves the `ui.inspect` tree, a screenshot of every viewport, and the last
200 log lines to `target/e2e/failures/<file>/<test>/`.

### D §4 · The runner: `cargo xtask e2e` (R5-07)

```
cargo xtask e2e                      # every suite, current OS
cargo xtask e2e --suite capture-kinds
cargo xtask e2e --visual             # only visual-* suites
cargo xtask e2e --update-baselines   # rewrite visual baselines (owner review required)
```

What it does:

1. Builds `sharex-desktop` with `--profile e2e --features e2e`; the profile keeps debug assertions (architect §18).
2. Runs `cargo test -p sharex-desktop --test <suite> -- --test-threads=1` for each file in `apps/desktop/tests/e2e/`.
   It runs one file at a time, because a file owns one app instance.
3. Writes `target/e2e/results.json` (suite, test, ids, pass/fail, duration, OS).
4. Rewrites the result columns of `E2E-REPORT.md` and leaves the hand-written columns alone.
5. Exits non-zero on any failure.

Change the stub in `xtask/src/main.rs` from `("e2e", "R5-16")` to `R5-07`. Turn on `e2e.yml` by creating
`apps/desktop/Cargo.toml`.

### D §5 · `apps/desktop/tests/e2e/E2E-REPORT.md` (create in R5-07)

Copy the structure of the `$TS` `apps/desktop/e2e/E2E-REPORT.md`, with one section per file. Start it with one row
per `$TS` file from §7, status **not ported**, so progress is visible from the first day.

```markdown
## capture-kinds  (Rust: apps/desktop/tests/e2e/capture_kinds.rs · card R5-18 · $TS: apps/desktop/e2e/capture-kinds.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| PrintScreen stitches both displays of the negative-origin layout into one 700 x 300 picture | F-CAP-06, FS-05-01 | saved PNG 700x300; capture sound requested | pass | not run | not run | 2026-12-03 |
```

Rules:

- `cargo xtask e2e` fills the OS and "Last run" columns.
- The agent writes the "Expectation" column when porting.
- Keep the `$TS` report's "weak tests to review" list as a section. A weak `$TS` test must be ported **strong**, so
  assert what its name says, and note it.

### D §6 · First slice (R5-08 + R5-16)

| Step | Test file | Proves |
|---|---|---|
| 1 | `apps/desktop/tests/e2e/harness.rs` (port of `harness.test.ts`) | client, auth, settle, reset, logs work |
| 2 | `smoke.rs` | the app starts with a temp personal folder; main window `s-shell-01` in `ui.inspect`; tray menu served; quit is clean |
| 3 | `app_lifecycle.rs` | second launch forwards to the first (single instance); silent start; close hides to tray |
| 4 | `log_file.rs` | the log file is written and redacted (I15) |

The slice is done when all four are green with `cargo xtask e2e` on macOS, and `e2e.yml` is green on `macos-14` and
`ubuntu-22.04` (xvfb).

Template for every ported test:

```rust
//! Port of $TS apps/desktop/e2e/capture-kinds.test.ts (flow 05). One app per file; reset before each test.
use sx_e2e_client::{capture::saved_shot, harness::{sound_log, trigger_job}, session::{Session, SessionOptions}};

fn session() -> &'static Session {
    // Same layout and fake windows as the $TS file.
    Session::per_file(SessionOptions { layout: Some("negative-origin"), env: &[("SHAREX_E2E_FAKE_WINDOWS", FAKE_WINDOWS)], ..Default::default() })
}

/// Covers: [F-CAP-06, FS-05-01]
#[test]
fn print_screen_stitches_both_displays_of_the_negative_origin_layout_into_one_700_x_300_picture() {
    let s = session();
    s.reset();
    trigger_job(s, "PrintScreen");
    let png = saved_shot(s.personal_folder());
    // 1. The union of the displays is the picture.
    assert_eq!((png.width, png.height), (700, 300));
    // 2. The capture sound was requested.
    assert!(sound_log(s).contains("capture"));
}
```

### D §7 · Port map: every `$TS` E2E file to its Rust E2E card

There are 182 files and 1,019 cases. The counts are `test(`/`it(` calls in each file at `6f1119d1`. Rust file name =
`$TS` name with `-` replaced by `_` (`capture-kinds.test.ts` becomes `capture_kinds.rs`). A card can start when its
screens exist (see the App. A entry).

| Card | Files | Cases | Depends on (screens) | `$TS` files (`apps/desktop/e2e/<name>.test.ts`) |
|---|---|---|---|---|
| **R5-16** lifecycle, dialogs, onboarding | 26 | 115 | R5-06, R5-08, R5-13, R5-15 | smoke, harness, app-lifecycle, app-windows, checklist-page, common-dialogs, common-windows, cov-c-backup, cov-c-onboarding, cov-d-dialogs, cov-d-start-screen, idle-release, import-wizard, interaction-dialogs, log-file, login-launch, onboarding, overlay-crash-recovery, permission-toast, settings-lifecycle, settings-secrets, startup-features, visual-common, w3-int-launch, w3-mac-permissions, window-host-release |
| **R5-17** hotkeys, workflows, jobs | 7 | 28 | R5-14 | cov-c-hotkeys, hotkeys-startup, jobs, settings-hotkeys, settings-workflows, w3-int-hotkeys, w3-mac-jobs |
| **R5-18** capture, overlay | 11 | 79 | R5-10, R5-11 | capture-effect-presets, capture-flags, capture-kinds, capture-overlay, capture-warmup, capture-windows, overlay-lazy-annotation, region-capture-annotate, visual-capture, w3-int-capture, w3-tools-b-capture |
| **R5-19** pipeline, tasks, toasts | 14 | 120 | R5-12 | cov-c-pipeline, cov-d-toast-viewer, picture-size, pipeline-capture-flags, pipeline-dialogs, pipeline-flows, shell-toast, task-actions, task-completion, task-drop-remove, task-grid-pictures, task-tiles, task-toast-actions, visual-pipeline |
| **R5-20** main window, tray, menus | 11 | 88 | R5-09 | cov-c-toolbar, cov-d-empty-states, cov-d-main-window, cov-e-navigation, main-window, shell-app-windows, shell-main-window, shell-quick-windows, shell-toolbar-drop, shell-tray-menu, visual-shell |
| **R5-21** settings windows | 12 | 51 | R5-13, R5-14 | cov-c-application-settings, cov-c-service-cards, cov-c-task-editors, runtime-settings, settings-appearance, settings-application, settings-application-sweep, settings-fanout, settings-task, settings-task-sweep, visual-settings, w3-int-settings |
| **R6-07** editor, effects, pin, viewer | 21 | 104 | R6-01..R6-06 | cov-d-image-effects, cov-d-pin-options, cov-e-editor-canvas, cov-e-editor-panels, editor-annotations, editor-background, editor-canvas, editor-effects, editor-operations, editor-pickers, editor-save-as, editor-start-and-dialogs, editor-tool-matrix, editor-tools, editor-window, editor-window-fit, image-effects-operations, image-effects-window, image-viewer, pin-to-screen, visual-editor |
| **R7-16** uploads, destinations | 18 | 105 | R7-05, R7-12, R7-13 | cov-c-custom-uploader, cov-c-destination-editors, cov-d-response, custom-uploader, destination-account-files, destination-cloud-files, destination-file-hosts, destination-hosted-files, destination-image-hosts, destination-sharing, destination-shorteners, destination-text-hosts, destinations, upload-after-flags, upload-entries, upload-entry-windows, uploads, visual-destinations |
| **R7-17** history, watch folders | 11 | 56 | R7-14, R7-15 | cov-b-remote-storage, cov-d-history, history-actions, history-append, history-image, history-no-os-thumbnails, history-window, visual-history, watch-folders, watch-folders-settings, watch-folders-timing |
| **R8-09** recording | 7 | 43 | R8-03, R8-04 | cov-b-recorder, cov-c-ffmpeg-options, ffmpeg-missing, recorder-setup, recording, recording-options, w3-tools-b-ffmpeg-download |
| **R8-10** scrolling, auto capture, video tools | 13 | 55 | R8-05..R8-08 | auto-capture-timing, capture-scrolling, cov-b-auto-capture, cov-b-gif-maker, cov-b-gif-trimmer, cov-b-scrolling, cov-b-video-converter, cov-b-video-player, cov-b-video-thumbnailer, cov-b-video-trimmer, tools-video, w3-tools-a-video, w3-tools-b-video |
| **R9-13** tool windows | 23 | 144 | R9-01..R9-07 | cov-a-analyze, cov-a-color-picker, cov-a-data-tools, cov-a-image-tools, cov-a-system-tools, cov-d-print, image-tools, ocr, ocr-packs, system-tools, tool-windows, tools-background-remover, tools-data, tools-scenarios, visual-tools, visual-w3-tools-b, w3-mac-frozen-tools, w3-tools-a-analyze-indexer, w3-tools-a-image-tools, w3-tools-a-ocr-color-metadata, w3-tools-b-actions, w3-tools-b-ruler, w3-tools-b-window-tools |
| **R9-14** OS integration, CLI, updates | 8 | 31 | R9-08..R9-11 | cov-c-import-integrations, cov-d-update, host-impls, integration-cli, update-flow, update-real-updater, w3-int-integration, w3-mac-integration |

Files prefixed `w3-mac-` are macOS-specific in `$TS`. Port each one as `#[cfg(target_os = "macos")]`, and write the
Windows and Linux equivalents from the flow docs when the flow says the behaviour differs per OS.

### D §8 · Rules (from `$TS` and this repo)

1. **One app per file; `reset` before each test.** Never share state between files.
2. **Never sleep.** Use `app.settle` / `wait_for(cond, timeout)`; with the fake clock, use `clock.advance`.
3. **Fakes only at the edges:** displays, capturer, windows, clock, HTTP (mock server), shell, dialogs, permissions.
   Never fake a feature.
4. **No real network.** Provider hosts are rewritten to the mock server (`SHAREX_E2E_UPLOAD_SERVER`).
5. **Assert the system, not just the UI:** file on disk, request received, history row, clipboard content.
6. **Same test names and ids** as `$TS`, with `/// Covers: [...]` copied from the `[F-…][FS-…]` prefix of the `$TS`
   `describe`.
7. **Visual:** compare only after `steady_screen` (two identical frames). Use the fixed theme and fonts of the test
   build. Baselines are per OS under `visual/<os>/`. Updating them needs `--update-baselines` and owner review.
8. **Flaky = failing.** A test that fails once in 20 runs is a bug. Before closing an E2E card, run
   `cargo xtask e2e --suite <file>` 20 times and record "20/20" in the report.
9. **3 OSes to close a card.** Each E2E card's fit is "local-mac and local-win and local-linux". Until all three have
   run, the card stays `partial`, with the missing OS in the NOT VERIFIED list.
10. **Keep `E2E-REPORT.md` in sync** in the same commit (CLAUDE.md rule 10).

## Appendix E · Unit tests, benchmarks, fuzzing, performance

> Inside this appendix a bare `§n` means this appendix's section (`E §n`); `main §n` means the run sheet above.

### E §U · Unit tests

#### E §U1 · Where the 298 unit gaps are

Source: `cargo xtask trace --verbose` on 2026-11-27. An id can have several owners (for example
`FS-01-04 (R2-04+R4-01+R5-08+R5-16)`), and the gap closes when **any** owner adds a test with `/// Covers:` for it. So
the counts below add up to more than 298.

| Owner card | Open ids | | Owner card | Open ids |
|---|---|---|---|---|
| R7-05 | 29 | | R2-16 | 10 |
| R7-16 | 28 | | R7-01 | 10 |
| R5-10 | 19 | | R6-06 | 10 |
| R5-11 | 17 | | R5-18, R7-17, R9-14 | 10 each |
| R7-04 | 17 | | R4-01, R2-04 | 8 each (FS-01 shared) |
| R5-08, R7-15, R8-03 | 13 each | | R7-03 | 7 |
| R9-09, R7-13 | 12 each | | R5-16 | 7 |
| R7-02, R5-12, R5-09 | 11 each | | the rest | ≤ 6 each |
| **no owner** | **83** (78 F-DST + 5 F-T) | | | |

**Done cards that still have shared gaps.** R4-01 (8), R2-10/R2-13/R2-17/R3-15 (5 each), R3-04/R4-07 (4),
R3-17/R4-09 (3), R2-14/R3-03/R4-03 (2). These are FS flow ids that several cards share. Close them in **R4-13**
(composition flow tests, App. C §I3), not by reopening the done card.

#### E §U2 · Give the 83 unowned ids an owner (plan bug K2)

The trace cannot resolve "F-DST-* (image rows)". Write the explicit ids into each card's **Covers** line in
`../migrations_rust/phase-R7-uploaders.md` (and R9 for F-T). The mapping comes from the `$TS` card column of
`libs/uploaders/src/registry.rs`:

| Rust card | `$TS` card | F-DST ids |
|---|---|---|
| R7-03 (custom uploader) | P5-05 | 007, 019, 051, 065, 078 |
| R7-05 (tasks D) | P5-02 | 008, 020 |
| R7-06 image hosts | P5-06 | 001, 002, 003, 004, 005, 006 |
| R7-07 text hosts | P5-07 | 009–018 |
| R7-08 cloud A | P5-08 | 021, 023, 024, 026 |
| R7-09 cloud B | P5-09 | 028, 029, 030, 031 |
| R7-10 file hosts | P5-10a, P5-10b | 025, 027, 032–047 |
| R7-11 FTP, email, shorteners, sharing | P5-11..P5-14 | 022, 048–050, 052–064, 066–077 |

| F-T id | Function | `$TS` card | Rust card |
|---|---|---|---|
| F-T-04 | Screen color picker | P7-04 | R9-03 |
| F-T-24 | Borderless window | P7-10 | R9-06 |
| F-T-25 | Inspect window | P7-10 | R9-06 |
| F-T-28 | Clipboard viewer | P7-11 | R9-06 |
| F-T-31 | Remote storage browser | P5-20 | R7-15 |

To verify: after editing, `cargo xtask trace --verbose | grep -c '()'` must print **0**. Fix K1 (main §3.3) first.

#### E §U3 · How to port a `$TS` unit test (every card)

1. List the `$TS` tests the card owns: the **Port from** files of the card plus their `test/` twins, for example
   `git show 6f1119d1:packages/core/test/<area>/<name>.test.ts`.
2. Translate with the table in `../migrations_rust/IMPLEMENTATION_GUIDE.md` §4.1. In short:
   - `describe` becomes the file or module;
   - `it("x")` becomes `#[test] fn x()` with the same words;
   - `it.each` becomes one test per row, or a table loop with the row in the message;
   - `expect(a).toEqual(b)` becomes `assert_eq!`;
   - `toThrow` becomes `assert!(matches!(r, Err(..)))`;
   - `vi.useFakeTimers` becomes `TestKernel::advance`;
   - mocks become the platform fakes.
3. Put `/// Covers: [F-…]` from the `$TS` `describe("[F-…]")` prefix on each test.
4. Copy the expected values **from `$TS`**, never from the Rust output. When a value comes from an oracle corpus,
   replay it (App. C §I8).
5. Count: `cargo xtask port-count --card <id>` must equal the `$TS` count. The handoff lists every case that was
   dropped and why.
6. Add Rust-only edge cases after the ported ones: empty, invalid, boundary, failure path, and a junk-params robustness
   run for features.
7. Do a mutation check: change one operator in the code and show a ported test fail. Paste the failure into the
   handoff.

#### E §U4 · Test volume still to port

| `$TS` source | Cases | Rust destination |
|---|---|---|
| `packages/core/test` + other `packages/*/test` | 3,157 | libs + features (most ported; the trace shows what is left) |
| `packages/ui-dom/test` | 640 in 72 files | `tests/ui.rs` of each UI card (App. B §4) |
| `apps/desktop/test` | 466 in 91 files | catalog, desktop and native cards (App. C §I5) |
| `apps/cli/test` | 52 in 10 files | `apps/cli/tests` (R4-12 skeleton, R9-10 full) |
| `apps/desktop/e2e` | 1,019 in 182 files | E2E cards (App. D §7) |

### E §B · Benchmarks and budgets (R3-18: can start now)

None exist yet. There is no `benches/`, no criterion and no `xtask/budgets/`. The libraries to measure are done.

#### E §B1 · `$TS` numbers to beat

From `$TS` `packages/canvaskit/bench/baseline.json` (macOS, CanvasKit CPU, milliseconds):

| Bench | `$TS` ms | Rust bench (to create) |
|---|---|---|
| editor render 4K, 50 annotations | 565.08 | `libs/annotations/benches/render.rs` (`render_4k_50_annotations`) |
| encode PNG 4K (level 1) | 1,512.85 | `libs/codecs/benches/encode.rs` (`png_4k_level1`) |
| encode JPEG 4K (quality 90) | 530.85 | `libs/codecs/benches/encode.rs` (`jpeg_4k_q90`) |
| encode GIF 100 frames 320×180 (adaptive) | 9,676.75 | `libs/codecs/benches/encode.rs` (`gif_100_frames_adaptive`) |
| 281 effects at 1080p (e.g. brightness 153.9, colorize 597.36, resize_image 2,099.86, scale 5,019.39, displacement_map 1,566.59) | per effect | `libs/effects/benches/catalog.rs`, one bench id per effect key, the **same key names** as `$TS` (`effects 1080p cpu > <key>`) |

The inputs must match `$TS` `packages/canvaskit/bench/{editor,effects,encode}.bench.ts`: the same image size, the same
annotation set and the same effect parameters (their defaults). Read `support.ts` for the generators and port them to
`crates/test-support/src/bench.rs`.

#### E §B2 · Harness

- Add `criterion` to `[workspace.dependencies]`, with a row in `docs/dependencies.md`. Each bench crate gets
  `[[bench]] harness = false`.
- `xtask/budgets/imaging.toml`:

  ```toml
  # One row per bench id. ts_ms from $TS baseline.json; rust_ms = last accepted Rust median (macOS arm64 release).
  [[bench]]
  id = "encode > png 4k (level 1)"
  ts_ms = 1512.85
  rust_ms = 0          # filled by the first accepted run
  ```

- `cargo xtask budget [--update]`:
  1. runs `cargo bench -p sx-codecs -p sx-effects -p sx-annotations -- --save-baseline current`;
  2. reads `target/criterion/**/new/estimates.json` (median);
  3. **fails** when a median is more than **20 % slower than `rust_ms`**, or more than **2× slower than `ts_ms`**;
  4. `--update` writes the new `rust_ms` (owner review required).
- Change the stub in `xtask/src/main.rs` from `("budget", "R9-15")` to R3-18.
- CI: add a `bench` job to `ci.yml` that runs on `workflow_dispatch` and nightly, not on every push.

R3-18 is done when every row of B1 has a bench and a budget row, `cargo xtask budget` passes on macOS, and the handoff
lists the Rust and `$TS` numbers side by side.

### E §F · Fuzz targets

There is no `fuzz/` crate yet. `.github/workflows/fuzz.yml` exists but has nothing to run.

| Target | Input | Library | Closes |
|---|---|---|---|
| `zip_safe` | bytes, read as a `.sxb`/`.sxie` | `sx_zip_safe::read_sxb` | R2-07 |
| `sxcu` | bytes, parsed and run against a fake request | `sx_sxcu` | R7-03 |
| `config_decode` | bytes, normalised and migrated | `sx_config` | R2-02, R2-03 |
| `sharex_json` | bytes, read Newtonsoft-style | `sx_sharex_json` | R2-01 (hardening) |
| `history_format` | bytes, read as legacy history | `sx_history_format` | R2-09 (hardening) |
| `native_message` | bytes, a framed message | `sx_native_message` | R2-13 (hardening) |

Setup:

- `cargo install cargo-fuzz`; the toolchain is nightly, for this crate only.
- Create `fuzz/Cargo.toml` with `[workspace] members = ["."]`, so it stays out of the main workspace.
- Seed the corpora from `fixtures/` (`fuzz/corpus/<target>/`).

The property is **no panic, no hang over 1 s, and no allocation over 256 MiB** (`-rss_limit_mb=256 -timeout=1`).

Done when `cargo +nightly fuzz run <target> -- -runs=100000` is clean for each target, and `fuzz.yml` runs every target
for 60 s nightly. Every crash becomes a regression test in the library's `tests/`.

### E §P · Performance and soak (R9-16; needs `apps/desktop`)

`$TS` `apps/desktop/bench/*` drives the **built** app through the E2E harness. Port the benches onto `e2e-client` in
`apps/desktop/benches/` (or as `--ignored` tests under `apps/desktop/tests/perf/`).

| `$TS` bench | What | Budget (architect §16 and `$TS` perf plan 02) |
|---|---|---|
| `session.bench.test.ts` | cold start to tray ready; idle CPU; memory after start | start ≤ RS8 baseline; idle ≈ 0 % CPU (I13); memory ≤ RS8 baseline |
| `capture.bench.test.ts` | hotkey → overlay painted; select → saved file, per resolution | overlay ≤ **150 ms** (architect §4 row 4); save ≤ `$TS` |
| `recording.bench.test.ts` | job start → bar "recording"; Stop → file on disk (fake FFmpeg) | ≤ `$TS` |
| `soak.bench.test.ts` + `soak-stats.ts` | N cold launches, long session: CPU, memory, threads, open files, disk; least-squares growth | no growth trend; port `soak-stats.ts` as pure functions with unit tests |
| `long-idle.bench.test.ts` + `long-idle-report.mjs` | hours idle, then open the editor | no slow-down after idle; report written |
| `windows-real.bench.test.ts` | real GDI grab and real FFmpeg on Windows | Windows only, local-win |
| `dev-load-diag.bench.test.ts` | Vite dev-mode diagnosis | **dropped**: no Rust equivalent (record it in R9-16) |

Perf marks: `$TS` uses `SHAREX_PERF`. In Rust, the R1-08 opt-in `Perf` layer emits the same mark names, so the two
reports can be compared line by line.

### E §C · Coverage (optional, recommended from R4-13)

`cargo llvm-cov --workspace --lcov --output-path target/lcov.info`. Do not gate on a percentage. Use it to find
untested branches in libs that the trace calls "covered". Look first at `libs/effects`, `libs/pipeline-plan`,
`libs/config` and `features/domain/tasks`.
