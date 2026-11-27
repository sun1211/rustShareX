# Implementation guide: running the Rust migration to v2.0.0 without stopping

This guide is for an agent (or a person) who has to keep implementing cards session after session without asking the
owner what to do next. The plan files say **what** each card builds. This guide says **in what order**, **where to
find the expected values**, **how to write each kind of test** (unit, integration, E2E, visual, benchmark,
performance), **how to finish the cards that are partial**, and **what to do when something is missing**.

It does not replace [`README.md`](README.md), [`AGENT_PROTOCOL.md`](AGENT_PROTOCOL.md), the phase files,
[`../convention.md`](../convention.md) or [`../testing.md`](../testing.md). Where they disagree, those files win; fix this
guide in the same change.

Written 2026-11-26, from `rust_migrate` @ `4b696960` plus the uncommitted work in the tree at that time.

---

## What can go wrong, and what to do about it

| # | Risk | What happens | What to do |
|---|---|---|---|
| 1 | **Two sessions work on the same card.** The tree held uncommitted work for R1-09, R2-07, R2-12, R2-13 and R2-15 while STATUS still said `todo` | Overwritten files, lost work, duplicate PROGRESS entries (already seen: R1-06, R1-08 and R1-10 logged two or three times) | §2.1: run `git status` first; never touch an uncommitted crate you did not create; claim in STATUS **before** writing code |
| 2 | **Expected values come from the new Rust code** | Tests pass and prove nothing (R2-16's handoff shows the risk: two expected values were first wrong and then recomputed) | §4.1: every expected value is copied from a `$TS` test, `fixtures/oracle/`, `$ORIG` or a flow spec, with a `// Ported:` or `// Original:` line above it |
| 3 | **Fixtures the docs promise do not exist.** `testing.md` §3 lists `fixtures/{settings,workflows,uploaders-config,backup,json,http,history,ffmpeg,documents}/`. None exist. `$TS` has no recorded-exchange files: its HTTP exchanges are inline in `packages/core/test/uploaders/destinations/*.test.ts` and `helpers.ts` | Agents search for files that are not there and stop | §4.2: build each fixture from the `$TS` test literals (Origin column = the `$TS` test file and case), and add a `fixtures/MANIFEST.md` row. Original-ShareX exports stay a NOT VERIFIED owner item |
| 4 | **Spikes are not done** (R0-10..R0-17 all `todo`) | R3-01 (raster engine), R5 (overlays, tray, control channel) and R7-01 (network stack) cannot start | §3.2: RS2, RS4, RS5 and RS7 are `local-any` and can run on the Mac now. Run them early in the local lane |
| 5 | **The oracle corpus is partial.** Only naming, FFmpeg argv and effect goldens are exported | Pipeline plans, settings round-trips, upload shapes, annotations, beautifier and metadata have no differential check | §5.10: write the missing exporters on branch `oracle/export` in a `$TS` worktree. Until they exist, the `$TS` test cases are the only reference, and the handoff must say so |
| 6 | **No E2E harness yet** (R5-07) | E2E cases cannot run. Agents either skip them silently or fake them | §4.9: port every E2E case of your card anyway, as `#[ignore = "pending(R5-07)"]`, tagged with its ids. `cargo xtask e2e --audit` (once it exists) fails on an ignore without a card id |
| 7 | **Benchmarks and performance tests have no harness.** `cargo xtask budget` is a stub; nothing ports `$TS` `packages/canvaskit/bench` or `apps/desktop/bench` yet | Performance regressions go unnoticed until R9-16, when they are expensive to fix | §4.12 and §4.13 define the benches, the `$TS` numbers to beat and the budget file. Imaging benches land with R3-18, app benches with R5-07 + R9-16 |
| 8 | **The plan has small errors** (wrong stub card numbers, a flag that does not exist, a copied STATUS note) | Agents follow the docs into a dead end | §1.3 lists every error found. Fix them in one `docs(plan)` commit before the next card |
| 9 | **`cargo` is not on `PATH`** in non-interactive shells on the owner's Mac | Every command fails with `exec(cargo): No such file or directory` | Start each shell with `export PATH="$HOME/.cargo/bin:$PATH"` |

---

## 0. How to use this guide

> Superseded for ordering by `../completion/PLAN.md` (2026-11-27). The templates in §4 still apply.

1. Read §1 once per session (it is short), then go to §2 and run the loop.
2. When the loop asks "how do I test this?", go to §4. Each test level has a template that compiles against the real
   APIs where they exist. Where an API is still a target (E2E client, UI kit), the template says which card makes it
   real.
3. When the loop asks "how do I build this kind of card?", go to §5.
4. When you finish a phase, check its gate in §6.

---

## 1. Review: where the plan stands (2026-11-26)

### 1.1 Cards by state

| Phase | Done | Partial | In the tree, not committed, STATUS `todo` | Todo |
|---|---|---|---|---|
| R0 (17) | R0-03, R0-04, R0-05, R0-06 | R0-01 (Win/Linux not run), R0-02 (ADRs `Proposed`), R0-07 (3-OS runs), R0-08 (original exports, `ts-install`), R0-09 (6 corpora missing) | `spikes/rs1-overlays/` (R0-10 started, no handoff) | R0-10..R0-17 |
| R1 (12) | R1-01..R1-08, R1-12 | R1-10, R1-11 | R1-09 (`crates/kernel/src/testing/`, `crates/kernel/tests/testkit.rs`, `crates/test-support/src/{fixtures,settle}.rs`) | — |
| R2 (18) | R2-01, R2-10, R2-11 | R2-05, R2-08, R2-16 | R2-07 (`libs/zip-safe`, ~1,160 lines), R2-12, R2-13, R2-15 (empty crates) | R2-02, R2-03, R2-04, R2-06, R2-09, R2-14, R2-17, R2-18 |
| R3 (18) | — | R3-02 (**wrong**: its Notes are a copy of R0-09's; no golden harness exists) | — | all others |
| R4–R9 (87) | — | — | — | all |

Code size: kernel ~8.8k lines, platform ~6.1k, name-pattern ~6.2k, ffmpeg ~4.1k, http-codec ~2.9k; 457 tests at the
last full run (PROGRESS). No `features/`, `apps/`, `crates/{ui-kit,shell,control,e2e-client}` yet.

### 1.2 Gaps that stop an agent from running on its own

| Gap | Where it bites | Resolution (apply it, do not ask) |
|---|---|---|
| G1 · No queue across phases. Each phase file lists waves, but nothing says what to do **now**, given partial cards and spikes not done | Agents stop after one card | §3 is the queue. Re-derive it with §2.2 when it goes stale |
| G2 · Partial cards say what is missing, but not what the next step is | Nobody picks them up | §3.4 lists the exact remaining items per card |
| G3 · Missing fixture sets (risk 3) | R2-02..R2-04, R2-09, R2-12, R7-* | §4.2 "fixtures from `$TS` literals" |
| G4 · Missing oracle corpora (risk 5) | R2-14, R3-14, R3-15, R7-* | §5.10 exporter recipe; until then, port the `$TS` cases only and record "oracle: not available" in the handoff |
| G5 · ADRs 0001–0005 are `Proposed`; the plan assumes the recommendation | Agents ask whether they may continue | They may: README §1 says "the plan assumes the recommendation". Build behind the abstraction the ADR names, so a rejected ADR changes one crate |
| G6 · Spikes not done (risk 4) | R3-01, R5-*, R7-01 | §3.2 local lane. Cloud agents do not wait: they take Lane A cards |
| G7 · Test templates for feature, contract, UI, E2E, bench and soak levels are not written anywhere | Each agent invents its own style | §4 |
| G8 · No E2E or bench harness (risks 6, 7) | R5+ | §4.9, §4.12, §4.13 |
| G9 · `$TS` tests use Vitest idioms (`it.each`, fake timers, spies, snapshots) with no Rust equivalent written down | Ports drift; `port-count` numbers do not match | §4.1 translation table |
| G10 · When the owner is away, `blocked` stops the whole session | Idle sessions | §2.7 and §2.8: block only the item, write the question, take the next card |

### 1.3 Plan errors to fix (one `docs(plan)` commit, `Refs: R0-02`)

| # | Where | Error | Fix |
|---|---|---|---|
| E1 | `STATUS.md` R3-02 | Notes copied from R0-09 ("naming, ffmpeg argv, 914 effect goldens exported…"); state `partial`, but no `golden.rs`/`images.rs` exists in `crates/test-support` | Status `todo`, Notes empty |
| E2 | `AGENT_PROTOCOL.md` §3 step 6 | `cargo xtask trace --card <id> --list`: there is no `--list` flag | Use `cargo xtask trace --card <id> --verbose` (ids and gaps) and `cargo xtask port-count --card <id>` (`$TS` files and case counts) |
| E3 | `xtask/src/main.rs` `STUBS` | `budget` points at R9-15 and `e2e` at R5-16 | `budget` → R3-18 (imaging rows) and R9-16 (app rows); `e2e` → R5-07 (harness) |
| E4 | `testing.md` §3 | Lists fixture folders that do not exist and says recorded exchanges come "from `$TS`" | Add: "built from `$TS` test literals by the card that needs them; see `fixtures/MANIFEST.md` for what exists" |
| E5 | `testing.md` §5, convention §17.2 | `cargo test -p sx-platform --features native-tests -- --ignored`: the `native-tests` feature does not exist yet | Note "(feature added by R5-01)" |
| E6 | `PROGRESS.md` | Duplicate entries (R1-06 ×2, R1-08 ×2, R1-10 ×3) and entries not in the format of its own header | Keep one entry per session in the header format |
| E7 | `STATUS.md` R0-01 | Handoff says `done`, row says `partial` | Leave `partial` (Windows and Linux not run); fix the handoff's State line |
| E8 | `STATUS.md` R1-01 | Notes end with "(handoffs/R1-01.md) (handoffs/R1-01.md)" | Remove the duplicate |

---

## 2. The continuous loop

Run this loop until the session's context or time runs out. One card at a time. Commit at the end of every card,
and also in the middle of an L card (§2.6).

### 2.1 Session start (every session, about 2 minutes)

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cd <repo>
git status --short                  # uncommitted work: whose? (risk 1)
git log --oneline -10
cargo xtask orig-check              # $ORIG pin readable
cargo build --workspace --all-targets 2>&1 | tail -3
```

- **Uncommitted files you did not create** belong to another session. Do not edit, format, delete or commit them.
  If they break the build, note it in your handoff ("workspace broken by <path>, not mine") and verify your crate
  with `cargo test -p <your crate>`. Do not "fix" them.
- **Build broken by committed code** is a regression. Fix it first, in its own commit (`fix(<scope>): …`,
  `Refs: <card that broke it>`).

### 2.2 Pick the next card

Take the first card that passes every check, in this order:

1. A card in **§3.4 (partial, next step known)** whose missing items you can do in this environment.
2. The next card of **your lane in §3** (Lane A if you are a cloud agent or have no display; Lane B on the Mac;
   Lane C on Windows or Linux).
3. Checks, for every candidate:
   - STATUS row is `todo` (or `partial` with the missing items stated in Notes).
   - Every **Depends on** card is `done`, or `partial` with the part you need done. Read its handoff to be sure.
   - **Fit** matches your machine. `any` runs anywhere. `local-X` needs that OS. `X and Y` means you deliver the X
     part and leave the row `partial`, with the Y part listed as NOT VERIFIED.
   - No other session is on it: the row has no Owner, and `git status` shows none of its paths.

If nothing qualifies, take a §1.3 doc fix, a §3.4 test-only item (more `$TS` cases ported), or an oracle exporter
(§5.10, on a machine with Node). Never end a session for lack of work while Lane A has cards.

### 2.3 Load the context (in this order, nothing else)

```sh
sed -n '/^### R2-02 /,/^### R2-03 /p' docs/plan/phase-R2-libraries.md      # 1. the card
cargo xtask trace --card R2-02 --verbose                                    # 2. ids you own, gaps
cargo xtask port-count --card R2-02                                         # 3. $TS test files + case counts
cat docs/plan/handoffs/<each Depends-on card>.md                            # 4. what exists, decisions
git show main:packages/core/test/settings/<file>.test.ts                    # 5. the $TS TESTS first
git show main:packages/core/src/features/settings/<file>.ts                 # 6. then the $TS source
git grep -n ApplicationConfig 6f1119d1 -- docs/reseach/shareX_old | head    # 7. $ORIG members the card cites
git show 6f1119d1:docs/reseach/shareX_old/<path>
```

Then read the flow (`docs/flow/NN-*.md`, "Test scenarios" table) and screen (`docs/design/…`) sections the card names.
To browse a whole folder of `$TS` at once, use a worktree: `git worktree add ../sharex-ts main` (read-only; never
commit there).

### 2.4 Execute: tests first, then code

1. **Claim.** Commit only your STATUS row: Status `in-progress`, Owner your id
   (`chore(plan): claim R2-02`, `Refs: R2-02`).
2. **Scaffold the crate** if new: `Cargo.toml` with `[lints] workspace = true`, `publish = false`, a `sx-` name;
   its row in `xtask/layers.toml` `[libs]` if it is a library (the table already lists every planned library);
   `lib.rs` with a module doc that names `Original:` and `Ported from:`.
3. **Port the tests** (§4.1): every `$TS` case of the card's test files becomes a Rust test with the same behaviour
   sentence and the same ids. Make the code a stub that returns a wrong value (`Default::default()`, an empty
   `Vec`, `Err(Unsupported)`), and **run the tests to show they fail**. Keep the output for the handoff.
4. **Port the code** module by module, with step comments in the same edit (§7.1; the hook checks every edited `.rs`
   file). Tag ported logic `// Ported: $TS <path>` and original quirks `// Original: Type.Member`.
5. **Run the tests until they pass.** A test that still fails means the code is wrong. If you believe the `$TS`
   expectation is wrong, follow §2.7. Never edit the expected value to make the test pass.
6. **Add the edge cases** §17.2 requires: one invalid or empty input, one boundary, one failure path, each tagged.
7. **Mutation check** (cheap and convincing; used by R1-05..R1-10): break one line of the real code (flip a
   condition, drop a step), show that at least one test fails, then restore it. Record this in the handoff.

### 2.5 Verify (per card)

```sh
cargo test -p <crate>                                   # the card's Verify line
cargo clippy -p <crate> --all-targets -- -D warnings
cargo xtask comments <crate dir>
cargo xtask trace --card <ID> --verbose                 # 0 gaps for the unit side
cargo xtask port-count --card <ID>                      # $TS N -> Rust N (explain every missing case)
cargo build --workspace --all-targets
cargo xtask ci                                          # fmt, clippy, checkers, trace, status, fixtures, all tests
cargo xtask e2e --filter <suite>                        # only for UI/shell/app/E2E cards, once R5-07 exists
```

Record the pass and fail counts. If `cargo xtask ci` fails in code you did not touch, write "NOT VERIFIED: ci broken
by <path>" and still show that your own crate is green.

### 2.6 Close the card

1. Handoff `docs/plan/handoffs/<ID>.md` in the AGENT_PROTOCOL §5 format, with the §17.2 table. Name the counts:
   `$TS cases → Rust cases` per file, oracle `n/n`, mutation check result.
2. STATUS row: `done` + commit hash, or `partial` + the exact missing items + "see handoffs/<ID>.md".
3. PROGRESS: **one** entry for the session, in the header format (risk 1: do not append the same text twice).
4. Commits: Conventional Commits, `Refs: <ID>` footer, no `Co-Authored-By` or AI trailer (CLAUDE.md rule 8, which
   takes precedence over any tool default). Split an L card into commits after each step that builds and passes.
5. If the card was wrong (wrong path, missing dependency, impossible acceptance), fix the card text and the later
   cards it affects in the same change, and say so in the handoff under "Plan updates".

### 2.7 When something blocks: block the item, not the session

| Situation | Do this | Then |
|---|---|---|
| A `$TS` expected value looks wrong | Check `$ORIG`. If the original agrees with `$TS`, the test is right and your code is wrong. If the original differs and there is no X-row in `docs/flow/README.md`, follow the original (RD6) and write `// Original: …; $TS differs (no X-row), see handoff` above the test | Note it under "`$TS` vs original differences found" in the handoff |
| Cannot decide between `$TS` and `$ORIG` | Mark only that test `#[ignore = "blocked(<ID>): <question>"]`, write the question with options and your recommendation in the handoff | Finish the rest of the card. State `partial` |
| Needs another OS, hardware, credentials, a real account | Do every part that is OS-independent; write the native part's test as `#[cfg_attr(not(target_os = "windows"), ignore = "Windows only: …")]` | NOT VERIFIED with the exact command for the owner |
| A dependency card is not done | Take another card. If only a small piece is missing (one function), and it lives in a library, you may add it to that library with a test, listed under "Out-of-card changes" | — |
| An architecture change seems needed | Write an ADR draft (`Proposed`) in `docs/adr/` in the same change; implement behind the existing interface if possible | Owner reviews |
| Fixture from original ShareX needed | Build the case from `$TS` literals or `$ORIG` source (default values, serializer attributes); mark the original-export test `#[ignore = "fixture(owner): …"]` | Card `partial` on that item only |

### 2.8 Default answers when the owner is not there

These are the answers the plan already implies. Use them and record "assumed default §2.8" in the handoff.

| Question | Default |
|---|---|
| May I build on a `Proposed` ADR? | Yes. README §1: "the plan assumes the recommendation" |
| Raster engine before RS2 is done? | Do not start R3-01. The rest of R3 depends on it. Run RS2 (R0-11) first, on the Mac |
| May I add a dependency? | Yes, if it is pure Rust (or the plan already names it: `skia-safe`, `egui`, `eframe`, `criterion`, `insta`, `proptest`, `egui_kittest`, `assert_cmd`), with a `[workspace.dependencies]` entry, a `docs/dependencies.md` row and `cargo xtask deny` green |
| A `$TS` case is about IPC, the preload bridge, React or Electron windows | Not ported. Count it as "dropped: <reason>" in the port count (test-migration §1) |
| A behaviour is in `$TS` but not in the original, with an X-row | Port it (X-rows are part of the target, RD6) |
| A behaviour is in `$TS` but not in the original, without an X-row | Follow the original; note it (RD6) |
| Same id covered twice | Fine. Trace counts coverage, not uniqueness |
| Test needs the real clock or the network | It is not a unit test. Use `FakeClock` / `ReplayHttpClient`, or move it to the integration level |
| Wayland | Best-effort (D19). Mark it NOT VERIFIED; never block the card on it |

---

## 3. Work queue

> Superseded for ordering by `../completion/PLAN.md` (2026-11-27). The templates in §4 still apply.

Re-derive it with §2.2 when it goes stale. Inside a wave the cards are independent; take them in any order.
Hot-file rules (README §6) still apply.

### 3.1 Lane A: `Fit: any` (cloud agents, or any machine without a display)

| Wave | Cards | Unblocked by | Notes |
|---|---|---|---|
| A0 | §1.3 doc fixes | — | One commit |
| A1 | **R1-09**, **R2-07**, **R2-13**, **R2-15**, **R2-12** | done cards | In the tree already, uncommitted. Only the session that started them finishes them. Other sessions start A2 |
| A2 | R2-02 → then R2-03 and R2-04 in parallel · R2-06 · R2-09 · R3-02 | R2-01, R1-01, R0-09 | R2-02 is on the critical path (settings → everything). R3-02 needs only the effect goldens, which exist |
| A3 | R2-05 rest (folder helpers, after R2-04) · R2-14 (R2-03 + R2-06) · R2-17 (R2-06 + R2-08) · R2-18 (R2-03) · R7-02 (R2-08 + R2-04) · R7-03 (R2-08 + R2-01) | A2 | R7-02/R7-03 may start early (README §2) |
| A4 | R4-03 · R4-09 (R2-09) · R4-10 · R4-11 (R2-06) · R4-14 (after R4-01) | R1-09 | First feature crates; build the feature skeleton of §5.5 once and copy it |
| A5 | R4-01 (R2-02..R2-04, R2-07) | A2, A1 | Settings feature; everything in R4 waits on it |
| A6 | R4-04 · R4-06 (R2-14) · R7-06..R7-11 (one destination family per session) | R4-01, R7-02 | Destinations are the best parallel work for cloud agents |
| A7 | R4-05 (R4-04, R2-13) · R4-08 (R4-06, R4-03, R2-06) · R4-02 (OS-independent parts; DPAPI/Keychain NOT VERIFIED) | A6 | — |
| A8 | R4-12 (R4-05, R4-08) · R4-13 · R4-07 (needs R3-03, R3-13, R3-14 from Lane B/IMG) | A7 + imaging | R4 gate |
| IMG (after R3-01) | R3-03, R3-04 → R3-05..R3-13 (one effect batch per session) · R3-14 · R3-15 → R3-16 · R3-17 | R3-01 | Effects are `any`; R3-18 (benchmarks) is `local-any` |

### 3.2 Lane B: the Mac (`local-mac`, `local-any`)

Do these in this order. Each unblocks more Lane A work than the next.

| Order | Card | Why now |
|---|---|---|
| B1 | **R0-11 RS2** raster engine parity and performance → ADR 0006 | Unblocks all of R3 (about 18 cards, most `any`) |
| B2 | **R0-09 rest**: oracle exporters for pipeline plans, settings round-trips, upload shapes, metadata, annotations, beautifier (needs Node 22 + pnpm in a `$TS` worktree) | Differential checks for R2-14, R2-02..04, R7, R2-12, R3-15, R3-14 |
| B3 | **R0-14 RS5** control channel, AccessKit inspection, input injection | Unblocks the E2E harness (R5-07) |
| B4 | **R0-16 RS7** network stack → ADR 0007 | Unblocks R7-01 and then every upload, FFmpeg download and update card |
| B5 | **R0-13 RS4** text, fonts, RTL → ADR 0012/0013 | Unblocks R5-05 ui-kit |
| B6 | **R0-10 RS1** (Mac part; `spikes/rs1-overlays/` exists, uncommitted) and **R0-12 RS3** (Mac part) | `partial` until Windows and Linux run them |
| B7 | R0-15 RS6 (Mac part), R0-17 RS8 (after R0-10, R0-11) | Budgets baseline (§4.13) |
| B8 | R3-01 (if no Lane A agent took it), R3-18 | — |
| B9 | R5-01..R5-04 Mac parts → R5-05 → R5-06 → R5-07 → R5-08 → R5-09..R5-15 → R5-16..R5-21 | R5 gate (needs Lane C for the other OSes) |
| B10 | R6-*, R7-01, R7-12..R7-17, R8-*, R9-* in dependency order | — |

### 3.3 Lane C: Windows and Linux

Run each `local-mac and local-win and local-linux` card's other-OS part, plus the NOT VERIFIED lists of every handoff.
The current list, from the handoffs:

| Card | Command / steps |
|---|---|
| R0-01 | `cargo build --workspace && cargo test --workspace` on Windows and Ubuntu 22.04 |
| R0-07 | Push a branch; check the three OS jobs of `.github/workflows/*` go green |
| R0-08 | On Windows with original ShareX 21: export `ApplicationConfig.json`, `HotkeysConfig.json`, `UploadersConfig.json`, `History.json`/`.xml`, a `.sxb` backup into `fixtures/{settings,history,backup}/` with secrets replaced; produce `fixtures/ts-install/` from a scripted `$TS` v1.1.0 session |
| R2-01 | Newtonsoft escapes of U+2028/U+2029/U+0085 and hex case: serialize with real Newtonsoft (`dotnet script` or the original app) and compare |
| R0-10, R0-12, R0-15 | Windows and Linux parts of the spikes |

### 3.4 Partial cards: what is left, exactly

| Card | Remaining items | Fit | Next step |
|---|---|---|---|
| R0-02 | ADRs 0001, 0002, 0003, 0005 accepted | human | Owner reads and sets `Accepted` |
| R0-08 | Original exports; `ts-install/` | local-win, local-any + Node | §3.3 |
| R0-09 | Exporters: annotations, beautifier, pipeline plans, settings round-trips, upload shapes, metadata | local-any + Node | §5.10, one corpus per commit |
| R1-10 | `$TS` FileSystem contract cases carry no ids; native implementations (R5-01) | any / local | Add `/// Covers:` with the `$TS` ids of `packages/core/test/interfaces/*` to the contract tests |
| R1-11 | Generic contract suites (`contract/*.rs` functions taking `&dyn Trait`) for `GlobalHotkeys`, input, media, SMTP/FTP/SFTP, OCR, ML; today only targeted tests exist | any | One suite per trait, run on the fake, in the style of `contract/data.rs` |
| R2-01 | Fuzz target `sharex_json` (needs `fuzz/` and nightly) | any (nightly) | §4.6 |
| R2-05 | Screenshot-folder helpers | any | After R2-04 |
| R2-08 | AES for MEGA; the OAuth registrations table; the Requester + fake HTTP layer of `$TS` | any | Port `$TS packages/core/src/http/requester*` into the uploader framework (R7-02) rather than `http-codec` (no I/O in a codec), and say so in both handoffs |
| R2-16 | `recording/{options-model,setup-bar,windows,mac-screen,recorder-tray,backend}`, `pin/*`, `capture/with-cursor`, imaging helpers, GIF conversion plan, camera layout | any | `cargo xtask port-count --card R2-16`, port the files with the highest case counts first |
| R3-02 | Everything (see E1) | any | §4.3 |

---

## 4. Test levels: how to write each one

### 4.0 `$TS` command → Rust command

| `$TS` (branch `main`) | Rust (`rust_migrate`) | Exists? |
|---|---|---|
| `pnpm test` (Vitest, every package) | `cargo test --workspace` | yes |
| `pnpm check` | `cargo xtask ci` | yes |
| `pnpm check:trace` | `cargo xtask trace [--card <id>] [--enforce]` | yes |
| `pnpm check:comments` | `cargo xtask comments [<path>]` | yes |
| `pnpm boundaries` | `cargo xtask layers` + `cargo xtask boundaries` | yes |
| `pnpm lint:render` | `cargo xtask ui-rule` | yes |
| `pnpm test:e2e` | `cargo xtask e2e` | stub → R5-07 |
| `pnpm test:e2e:visual` | `cargo xtask e2e --visual` | stub → R5-07 / R9-15 |
| `pnpm --filter @sharex/canvaskit bench` (+ `tools/bench-compare.mjs`) | `cargo bench -p <lib>` + `cargo xtask budget --imaging` | stub → R3-18 |
| `vitest run --config vitest.bench.config.ts bench/{capture,recording,session}` | `cargo xtask budget --app` | stub → R9-16 (harness from R5-07) |
| `SOAK=1 … bench/soak` · `LONG_RUN=1 … bench/long-idle` | `cargo xtask budget --soak` · `--long-idle` | stub → R9-16 |
| `bench/windows-real` | `cargo xtask budget --app --real` (Windows) | stub → R9-16 |
| fast-check properties | `proptest` | yes |
| `apps/cli` Vitest + e2e | `assert_cmd` in `apps/cli/tests` | → R4-12 |

### 4.1 Unit tests (libraries): translating Vitest to Rust

**Where:** `libs/<name>/tests/<topic>.rs` (one file per `$TS` test file is easiest to count) or `#[cfg(test)] mod
tests` for private helpers.

**Translation table:**

| Vitest | Rust | Note |
|---|---|---|
| `describe("[F-X-01] parser", …)` | A file or a `mod parser` | The ids go on each test, not on the module |
| `it("keeps unknown keys", …)` | `fn keeps_unknown_keys()` | Same sentence, snake_case. Shorten only to stay below about 80 characters |
| `it.each(table)("…%s", …)` | One `#[test]` that loops over a `const CASES: &[(&str, &str)]` table, with the input in the assert message | `port-count` counts `.each` once, so one test per table keeps the counts equal |
| `expect(a).toEqual(b)` / `toBe` | `assert_eq!(a, b)` | For floats use the `$TS` tolerance |
| `toBeCloseTo(v, d)` | `assert!((a - v).abs() < 0.5 * 10f64.powi(-d))` | Vitest's own rule |
| `toThrow(/msg/)` | `assert!(matches!(r, Err(Error::Kind { .. })))` | Assert the error **kind**, and the message key if the case checks text |
| `toMatchInlineSnapshot` | `assert_eq!` against the literal | `insta` only when the snapshot is large (dependency row needed) |
| `toMatchObject(partial)` | Assert each field the `$TS` case names | Do not compare fields the case did not check |
| `vi.useFakeTimers()` / `advanceTimersByTime` | `FakeClock` (`sx_platform` fake) or `TestKernel::advance` | Never `sleep` in a unit test |
| `vi.fn()` spy on a collaborator | A recording fake from `sx_platform::fake` | Never fake the thing under test (§17.2) |
| `beforeEach(setup)` | A plain `fn setup() -> Fixture` called by each test | No shared mutable state between tests |
| `fc.assert(fc.property(…))` | `proptest! { #[test] fn …(x in …) { … } }` | Keep the `$TS` generator bounds |
| async test awaiting a promise | Blocking call; a job is run with `TestKernel::settle()` | No async below the platform (convention §18) |
| `it.skip` / `it.todo` | `#[ignore = "<reason or card>"]` | Carry the reason over |
| OS-gated `if (process.platform !== "darwin") return;` | `#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: …")]` | Never an early return (test-migration §2 rule 5) |

**Template** (library, ported case + edge cases). The ids and file names in every template of §4 show the shape;
take the real ids from `cargo xtask trace --card <ID> --verbose` and the real case names from the `$TS` file.

```rust
//! Ported from: `$TS packages/core/test/formats/zip.test.ts` (N cases → N tests).
// Test helpers unwrap on purpose: a panic is the failure report.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use sx_zip_safe::{ZipError, read_sxb};

/// Covers: [F-SET-14]
#[test]
fn a_symbolic_link_entry_rejects_the_backup() {
    // Ported: $TS zip.test.ts "rejects symbolic links"
    let bytes = zip_with_symlink("link", "/etc/passwd");
    // The reader must refuse the archive, not skip the entry silently
    let result = read_sxb(&bytes);
    assert!(matches!(result, Err(ZipError::Symlink { .. })), "{result:?}");
}

/// Covers: [F-SET-14]
#[test]
fn every_row_of_the_entry_name_table() {
    // Ported: $TS zip.test.ts it.each over entry names (one Rust test for the whole table, as port-count counts it)
    const CASES: &[(&str, bool)] = &[("ApplicationConfig.json", true), ("History.json", true), ("../evil.json", false)];
    // One assertion per row; the row is in the message so a failure names it
    for (name, accepted) in CASES {
        let ok = read_sxb(&zip_with_entry(name, b"{}")).is_ok();
        assert_eq!(ok, *accepted, "entry name {name:?}");
    }
}

// Edge cases required by convention §17.2: empty input, a boundary, a failure path.
/// Covers: [F-SET-14]
#[test]
fn an_empty_buffer_is_not_a_zip() {
    // Empty: not a zip at all
    assert_eq!(read_sxb(&[]).err(), Some(ZipError::NotAZip));
}
```

`zip_with_entry` / `zip_with_symlink` are local test helpers that build the archive in memory (no files).

**Show it fails first.** With the stub in place:

```sh
cargo test -p sx-zip-safe 2>&1 | grep -E 'test result|FAILED|panicked' | head
```

Keep the `test result: FAILED. 0 passed; 12 failed` line for the handoff.

### 4.2 Fixture round-trips and the oracle (differential tests)

**Fixture round-trip** (every Contract file: settings, workflows, uploaders, history, `.sxcu`, `.sxb`, `.sxie`):

```rust
/// Covers: [F-SET-01]
#[test]
fn every_application_config_fixture_round_trips_with_unknown_keys_kept() {
    // Every fixture of the folder, so a new file is tested without editing this test
    // (fixture_files: add it to crates/test-support/src/fixtures.rs next to fixture_text when first needed)
    for path in fixture_files("settings", "json") {
        let text = fixture_text(&path).unwrap();
        // read → write → read: equal values, and the unknown keys survive the trip
        let first = ApplicationConfig::read(&text).unwrap();
        let again = ApplicationConfig::read(&first.write()).unwrap();
        assert_eq!(first, again, "{path}");
        assert_eq!(first.extra_keys(), again.extra_keys(), "{path}");
    }
}
```

**Building a fixture from `$TS` literals** (gap G3). `$TS` keeps its inputs in the tests. To turn one into a file:

1. Copy the literal (object, JSON string, HTTP request/response) from the `$TS` test into
   `fixtures/<set>/<name>.json`.
2. Replace any secret-looking value with `PLACEHOLDER_<NAME>`. `cargo xtask fixtures --check` rejects secret
   markers.
3. Add a row to `fixtures/MANIFEST.md`:
   `| settings/ts-defaults.json | $TS packages/core/test/settings/defaults.test.ts "writes the defaults" (6f1119d1) | R2-02 | literal copied, no change |`.
4. Run `cargo xtask fixtures --check`.

**HTTP exchanges for uploaders.** Port `packages/core/test/uploaders/destinations/helpers.ts` once (R7-02), as a
fixture format `fixtures/http/<destination>/<case>.json` = `{ "request": {method, url, headers, body}, "response":
{status, headers, body} }`. Each destination test (R7-06..R7-11) then writes its `$TS` literals into that format and
replays them with `ReplayHttpClient`, which fails on an unexpected request with a diff.

**Oracle comparison** (data-shaped outputs; template from `libs/name-pattern/tests/oracle.rs`):

```rust
/// Covers: [F-PIPE-01]
#[test]
fn every_oracle_plan_matches_ts() {
    // Corpus exported from $TS by the oracle/export branch (fixtures/oracle/MANIFEST.md)
    let corpus: Vec<Case> = serde_json::from_str(&fixture_text("oracle/pipeline/plans.json").unwrap()).unwrap();
    // Count mismatches instead of failing on the first, so the handoff can report n/n
    let mismatches: Vec<_> = corpus.iter().filter(|c| plan(&c.input) != c.expected).map(|c| &c.id).collect();
    assert!(mismatches.is_empty(), "{} of {} differ: {:?}", mismatches.len(), corpus.len(), &mismatches[..mismatches.len().min(10)]);
}
```

### 4.3 Golden image tests (R3-02 builds the harness; R3-* use it)

The harness lives in `crates/test-support/src/{images,golden}.rs`:

- `decode_png(&[u8]) -> Rgba` (via the `png` crate already in `[workspace.dependencies]`).
- `compare_images(actual, expected, Tolerance) -> Diff { max_channel_delta, differing_pixels, psnr }`.
- `assert_golden(name, actual)` reads `fixtures/golden/<effect>/<case>.png` or the hash in
  `fixtures/oracle/effects/` (large outputs are stored as hashes), reads the tolerance row of
  `fixtures/golden/MANIFEST.md` (RF-30), and on failure writes `target/golden-diff/<name>.{actual,diff}.png`.
- `UPDATE_GOLDENS=1` never overwrites a `$TS` golden. It only writes goldens marked `rust-only` in the manifest.

```rust
/// Covers: [F-FX-01]
#[test]
fn gaussian_blur_radius_5_matches_the_ts_golden() {
    // Ported: $TS packages/core/test/image-effects/filters.test.ts; golden from fixtures/oracle/effects
    let input = test_picture(256, 256);
    let out = effects::apply("gaussian_blur", &input, &params!{ "radius": 5 }).unwrap();
    // Tolerance from fixtures/golden/MANIFEST.md (blur: max channel delta 2, CanvasKit sigma rounding)
    assert_golden("gaussian_blur/radius-5", &out);
}
```

Each effect needs two cases: the default parameters and one edge parameter set (convention §15).

### 4.4 Integration: feature tests on the test kernel

**Where:** `features/<core|domain>/<name>/tests/{commands,reactions,robustness}.rs`.
**API:** `sx_kernel::testing::{TestKernel, fake_platform, robustness}` (R1-09; see
`crates/kernel/tests/testkit.rs` for a complete, working example).

```rust
//! Commands of the `history` feature. Ported from: `$TS packages/core/test/services/history-service.test.ts`.
#![cfg(feature = "testing")]
#![allow(clippy::unwrap_used)]

use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::KernelBuilder;
use sx_contracts::origin::Origin;
use sx_platform::history_db::HistoryFilter;
use serde_json::json;

/// A kernel with the real `history` feature and the in-memory platform.
fn kit() -> TestKernel {
    TestKernel::with(KernelBuilder::new().add(sx_feature_history::History))
        .platform(fake_platform())
        .start()
        .unwrap()
}

/// Covers: [F-HIST-03][FS-14-02]
#[test]
fn a_completed_task_adds_one_history_row() {
    let mut k = kit();
    // 1. The event the tasks feature emits when a task completes, sent as that origin would
    k.dispatch_as(Origin::Event, "history.record", json!({ "file": "a.png", "url": "https://x/a.png" })).unwrap();
    // 2. Jobs (the DB write) run on the pools; settle waits until nothing is pending
    k.settle().unwrap();
    // 3. Checked against the platform (the in-memory History.db), not only the slice
    let rows = k.platform().history.query(&HistoryFilter::default()).unwrap();
    assert_eq!(rows.len(), 1);
}

/// Covers: [F-HIST-07]
#[test]
fn the_debounced_save_waits_for_the_quiet_period() {
    let mut k = kit();
    k.dispatch_as(Origin::Ui, "history.toggle_favorite", json!({ "id": 1 })).unwrap();
    // Before the debounce interval nothing is written; FakeClock drives the timer, no sleep
    k.advance(std::time::Duration::from_millis(400)).unwrap();
    // … assert not yet written, then advance past the interval and assert written
}
```

What a feature test must cover (convention §15): every command (happy path + `enabled` refusal + error), every
reaction, every state transition, every §11.4 policy (persist before risk, delete last, no silent overwrite, secrets
only in `SecureStore`). Assert against **the system** (fake file system, clipboard, history DB, HTTP replay
records), not only against slices.

**Porting a `$TS` service test.** A `$TS` test that calls `service.method(args)` and checks the result plus fake
calls becomes: `dispatch_as(<origin>, "<feature>.<command>", params)` → `settle()` → assert on `view()` and on the
recording fakes. The origin is what triggers the action in the app: `Hotkey`, `Ui`, `Cli`, `Watch`, `Timer`, `Event`.

### 4.5 Composition tests (`features/catalog/tests`)

The cross-feature chains: capture → tasks → upload → history → notifications. Build the kernel with
`sx_feature_catalog::all()` and `fake_platform()`, set the display layout with `FixtureScreenCapturer`, then
dispatch the job and assert on the file system, clipboard, replay records and history DB. R4-13 owns the flow
scenario sweep. Every FS-ID of flows 01–04, 06, 07, 13, 16 and 17 needs a test here or in a feature crate (R4 gate).

### 4.6 Robustness and fuzz

- **Every feature** gets `tests/robustness.rs`:
  ```rust
  #[test]
  fn no_command_panics_or_changes_state_on_junk_params() {
      // Every registered command with every junk value of robustness::junk_params()
      let report = sx_kernel::testing::robustness::run(&mut kit());
      assert!(report.violations.is_empty(), "{:#?}", report.violations);
  }
  ```
- **Every parser of untrusted input** (`sharex-json`, `zip-safe`, `metadata`, `sxcu`, `history-format`, FFmpeg
  output, native messages) gets a `cargo fuzz` target in `fuzz/fuzz_targets/<name>.rs`, seeded from
  `fixtures/documents/`. `fuzz/` is exempt from the layer checks. It needs nightly: `cargo +nightly fuzz run
  <name> -- -max_total_time=60`. If nightly is not installed, the proptests are the substitute; record the fuzz run
  as NOT VERIFIED (as R2-01 did).

### 4.7 Platform contract suites (fake now, native later)

A contract is one generic function per trait in `crates/platform/src/contract/<group>.rs`. It takes `&dyn Trait`, so
the fake and every native implementation run **the same checks** (see `contract/data.rs`):

```rust
/// The GlobalHotkeys contract: register, conflict, unregister (ported: the $TS hotkeys contract cases under packages/core/test/interfaces).
pub fn global_hotkeys(h: &dyn GlobalHotkeys, free: &str, held_by_another_app: &str) {
    // 1. A free accelerator registers and reports Registered
    h.register("a", free).unwrap();
    assert_eq!(h.status("a"), HotkeyStatus::Registered);
    // 2. An accelerator another app holds is a Conflict, never a silent success
    let _ = h.register("b", held_by_another_app);
    assert_eq!(h.status("b"), HotkeyStatus::Conflict);
    // 3. The same combination under a second id of ours is refused (AlreadyExists)
    assert!(h.register("c", free).is_err());
    // 4. Unregister frees it; an unknown id is fine
    h.unregister("a").unwrap();
    h.unregister("never-registered").unwrap();
    assert_eq!(h.status("a"), HotkeyStatus::Unregistered);
}
```

- Fake run: `crates/platform/src/tests*.rs`, always on.
- Native run (from R5-01): `crates/platform/tests/contract/<os>.rs` behind cargo feature `native-tests`, each test
  `#[ignore = "native: needs <OS> + display"]`, run with `cargo test -p sx-platform --features native-tests --
  --ignored`. CI runs it on the three OS jobs (RD14).
- Port the cases of `$TS packages/node/test/*.test.ts` (113 cases) into the native suites, and
  `$TS packages/core/test/interfaces/*` into the generic functions, with their ids.

### 4.8 UI in-process tests (from R5-05)

**Tool:** `egui_kittest` (offscreen; snapshots need its `wgpu` feature). **Where:** `features/*/tests/ui.rs`,
`crates/ui-kit/tests/`. Each `$TS packages/ui-dom/test/*.test.tsx` case (640 cases) is ported to the feature that
owns the screen.

```rust
/// Covers: [S-SET-01]
#[test]
fn save_is_disabled_until_a_field_changes() {
    // A read view with the default settings; the window draws from it and pushes intents
    let view = settings_view_with_defaults();
    let mut intents = Vec::new();
    let mut harness = egui_kittest::Harness::new_ui(|ui| sx_feature_settings::ui::application_window(ui, &view, &mut intents));
    harness.run();
    // Controls are found by their AccessKit id: lowercase S-ID + "." + control (convention §9)
    let save = sx_ui_kit::testing::by_id(&harness, "s-set-01.save");
    assert!(save.is_disabled());
}
```

`sx_ui_kit::testing::by_id` is a target API: R5-05 provides it in `crates/ui-kit/src/a11y.rs`. Test every state of
the screen's design section: empty, loading, error, disabled, every tab and every dialog.

### 4.9 Desktop E2E (from R5-07)

**Architecture** (testing.md §4): the test binary `apps/desktop/tests/e2e/main.rs` starts the **built**
`sharex` (`--profile e2e --features e2e`), talks to it over the control channel (`SHAREX_CONTROL_PORT`,
`SHAREX_CONTROL_TOKEN`), uses a temp personal folder, and enables fakes by the same `SHAREX_E2E_*` variables as `$TS`
(`apps/desktop/src/main/test-hooks.ts`).

**`$TS` support module → Rust** (extends test-migration §5):

| `$TS apps/desktop/e2e/support/` | Rust `crates/e2e-client` / `apps/desktop/tests/e2e/support/` |
|---|---|
| `session.ts` `useSession({layout, env})`: one launch per **file**, `reset()` before each test, removes screenshots | `Session::new(env)` static per module; `session.reset()` returns a guard that holds the module lock (tests of a file run one at a time) and calls the control method `app.reset` |
| `harness.ts` `launchApp`, `waitFor`, `triggerJob`, `pressAccelerator`, `trayMenu`, `tasksOf`, `openWindow`, `whenIdle`, `patchSettings`, `readClipboard`, `shellLog`, `toastLog`, `soundLog`, `screenshotFiles`, `seedTasks`, `e2eCounts` | `App::launch`, `wait_until`, `press_hotkey(JobKind)`, `press_accelerator`, `tray_menu()`, `tasks()`, `open_window(kind)`, `settled()`, `patch_settings(kind, json)`, `clipboard()`, `launches()`, `toasts()`, `sounds()`, `screenshot_files()`, `seed_tasks(n)`, `counters()` |
| `capture.ts` `savedShot`, `setCursor`, `mainHides`, `nativeCalls` | `wait_saved_shot()`, `set_cursor(p)`, `main_hidden()`, `native_calls()` |
| `png.ts` `pixelAt`, `fixturePixel` | `test-support::images::{pixel_at, fixture_pixel}` (the display-layout formula of `fixtures/MANIFEST.md`) |
| `mock-server.ts` | `test-support::servers::MockUploadServer` (requests recorded, scripted replies, `/__host/<host><path>` provider routing) |
| `pipeline.ts`, `editor.ts`, `recording.ts`, `history-fixture.ts`, `settings-sweep.ts`, `screens.ts`, `visual.ts` | `apps/desktop/tests/e2e/support/{pipeline,editor,recording,history,settings_sweep,screens,visual}.rs` |

**Template** (ported from `$TS apps/desktop/e2e/capture-kinds.test.ts`):

```rust
//! Capture kinds E2E (flow 05). Ported from: `$TS apps/desktop/e2e/capture-kinds.test.ts` (14 cases).
use sx_contracts::jobs::JobKind;
use sx_e2e_client::{Env, Session};

// Front-most first, physical virtual-screen pixels (same JSON as $TS FAKE_WINDOWS)
const FAKE_WINDOWS: &str = r#"{"windows":[{"id":"101","title":"Notes - Editor","processName":"notes","bounds":{"x":20,"y":30,"width":120,"height":80}}],"active":"101"}"#;

/// One app for the whole file, reset before each test (the $TS useSession).
static SESSION: Session = Session::new(|| Env::layout("negative-origin").var("SHAREX_E2E_FAKE_WINDOWS", FAKE_WINDOWS));

/// Covers: [F-CAP-06][FS-05-01]
#[test]
fn print_screen_stitches_both_displays_into_one_700_by_300_picture() {
    let app = SESSION.reset();
    // 1. Trigger the job as the OS hotkey would
    app.press_hotkey(JobKind::PrintScreen).unwrap();
    // 2. The saved file is the union of the two displays (verified on disk, not in the UI)
    let png = app.wait_saved_shot().unwrap();
    assert_eq!((png.width, png.height), (700, 300));
    // 3. The capture sound was requested
    assert!(app.sounds().unwrap().iter().any(|s| s.contains("capture")));
}
```

**Rules:**

- Results are checked **on the system**: the PNG on disk compared to the fixture crop, the clipboard, the request the
  mock server received, the `History.db` row. The UI state is a secondary check.
- Cases that need a later feature are ported now as `#[ignore = "pending(R7-16)"]`.
- Weak `$TS` cases (E2E-REPORT "Weak tests to review") are fixed: the Rust test checks what its name says.
- Run: `cargo xtask e2e --filter capture` (one suite) or `cargo xtask e2e` (all). It runs one file at a time, like
  `$TS`. Linux CI uses xvfb.
- On failure, `on_failure_capture()` writes a screenshot and a `state.inspect` dump to `test-results/<test>/`.
- **Update `apps/desktop/tests/e2e/E2E-REPORT.md`** (CLAUDE.md rule 10) in the `$TS` format: per file a section, per
  case `#### n. [ids] name` with **Input**, **Flow**, **Purpose**, **Expected output**, plus a
  **Latest result:** `PASS · macOS 26.1 arm64 · 2026-11-26` line.

### 4.10 Visual tests

`app.screenshot(viewport)` + `assert_visual("s-set-01-light")`. Baselines go in
`apps/desktop/tests/e2e/visual/<os>/` per S-ID, light and dark. `UPDATE_BASELINES=1` writes the missing ones,
`=all` re-records them. The `$TS` macOS PNGs are **not** pixel baselines (egui renders differently). R9-15 compares
both sets side by side for the owner's sign-off. Pin everything that changes between runs: fake clock, fixed window
size, fonts from `assets/fonts`, animations off (`shell/determinism.rs`).

### 4.11 CLI and native-host tests (R4-12, R9-10, R9-09)

```rust
/// Covers: [F-APP-…] (the id of the CLI row in the inventory)
#[test]
fn json_output_of_commands_lists_every_job() {
    // Built binary, temp personal folder; output parsed, not grepped
    let out = assert_cmd::Command::cargo_bin("sharex-cli").unwrap()
        .env("SHAREX_PERSONAL_FOLDER", tempdir().path())
        .args(["commands", "--json"]).assert().success().get_output().stdout.clone();
    let jobs: Vec<serde_json::Value> = serde_json::from_slice(&out).unwrap();
    assert_eq!(jobs.len(), 81);
}
```

Port the 54 cases of `$TS apps/cli/{test,e2e}`. Check every exit code and every `--json` shape. The native host is
tested by writing length-prefixed frames to its stdin (`libs/native-message` framing) and reading the reply.

### 4.12 Benchmarks (micro): imaging and hot libraries (R3-18, plus any hot path)

**Tool:** `criterion` (named by R3-18; add it to `[workspace.dependencies]` and `docs/dependencies.md`).
**Where:** `libs/<lib>/benches/<name>.rs` with `[[bench]] name = "…" harness = false`.

**Rows to port**, with the `$TS` numbers to beat (from `$TS packages/canvaskit/bench/baseline.json`, CanvasKit CPU,
ms per iteration; workflow `$TS .github/workflows/bench.yml`):

| `$TS` row | Rust bench (group/id) | `$TS` ms | Rust budget |
|---|---|---|---|
| `effects 1080p cpu > <effect>` (one row per effect, e.g. `brightness` 153.9, `colorize` 597.4, `clarity` 560.3) | `effects_1080p/<effect_id>` in `libs/effects/benches/effects_1080p.rs` | per row | Adjustments < 100 ms (R3 gate); every other effect ≤ its `$TS` number |
| `editor render 4k cpu > 50 annotations` | `editor_render_4k/full_50` in `libs/annotations/benches/render_4k.rs` | 565.1 | < 500 ms (R3 gate) |
| (new) incremental render of the active annotation | `editor_render_4k/incremental_1_of_50` | 7–332 (issue 001) | < 8 ms (R3 gate, R6 gate) |
| `encode > png 4k (level 1)` | `encode/png_4k_level1` in `libs/codecs/benches/encode.rs` | 1512.9 | ≤ `$TS` |
| `encode > jpeg 4k (quality 90)` | `encode/jpeg_4k_q90` | 530.9 | ≤ `$TS` |
| `encode > gif 100 frames 320x180 (adaptive)` | `encode/gif_100f_320x180_adaptive` | 9676.8 | ≤ `$TS` |
| `$TS packages/core/test/custom-uploader/regex-budget.test.ts` | stays a **test** in `libs/sxcu` (a time budget assertion with a generous bound) | — | as `$TS` |

Inputs are the same synthetic pictures as `$TS` (`packages/canvaskit/bench/support.ts` `testPicture`: port the
generator, not the bytes) so the numbers can be compared.

**Budget file and comparison** (`cargo xtask budget --imaging`, R3-18):

- `xtask/budgets/imaging.toml`: per row `ts_ms` (the `$TS` number above), `budget_ms` (the gate value) and
  `baseline_ms` (the last accepted Rust median on the reference machine, written by `--write-baseline`).
- The command runs `cargo bench -p sx-effects -p sx-annotations -p sx-codecs -- --save-baseline current`, reads
  criterion's `target/criterion/**/new/estimates.json`, and fails when a median is **> 20 % slower than
  `baseline_ms`** (R3-18) or **above `budget_ms`**. It writes `target/budget/imaging.md` (a table: row, `$TS`,
  baseline, now, delta) for the handoff.
- CI: run on pull requests that touch `libs/{raster,codecs,effects,annotations,editor-core}` (the path filter of the
  `$TS` bench workflow). CI runners are noisy, so CI fails only at > 2× (as `$TS` did). The 20 % rule is checked on
  the reference machine (RD17), and the result goes in the handoff.

**Template:**

```rust
//! 1080p effect benchmarks. Ported from: `$TS packages/canvaskit/bench/effects.bench.ts`.
use criterion::{Criterion, criterion_group, criterion_main};

fn effects_1080p(c: &mut Criterion) {
    // Same synthetic 1920x1080 picture as $TS testPicture, so the numbers compare
    let picture = sx_test_support::images::test_picture(1920, 1080);
    let mut group = c.benchmark_group("effects_1080p");
    // One bench per catalog entry with its default parameters
    for effect in sx_effects::catalog::all() {
        group.bench_function(effect.id, |b| b.iter(|| effect.apply_default(&picture)));
    }
    group.finish();
}
criterion_group!(benches, effects_1080p);
criterion_main!(benches);
```

Other hot paths worth a bench (no `$TS` number, Rust baseline only): `sharex-json` read of a 1 MB settings file,
`name-pattern` evaluation, `history-format` 10k-row legacy import, `pipeline-plan` planning, `stitching` of 20 frames.

### 4.13 Performance testing (app level): start-up, capture, recording, session, soak (R0-17, R5-*, R9-16)

These tests drive the **built e2e binary** through `sx-e2e-client`, like the `$TS` benches drove the built Electron
app through Playwright. They are slow and opt-in. They never run in `cargo test --workspace`.

**Where:** `apps/desktop/benches/{startup,capture,recording,session,soak,long_idle,windows_real}.rs`,
`harness = false` bench targets started by `cargo xtask budget --app [--soak] [--long-idle] [--real]`. Shared code goes
in `apps/desktop/benches/support/` (port of `$TS bench/{support,probes,soak-stats}.ts`).

**Measurement rules (ported from `$TS bench/support.ts`):**

- `RUNS = 7` after `WARMUP = 2` (env `BENCH_RUNS`, `BENCH_WARMUP`). Report median, p95, min, max.
- Fixture screens at 1080p, 1440p and 4K (port `syntheticScreen`/`layoutFor`), so every machine grabs the same
  pixels. The `--real` variant uses the real OS grab and the real FFmpeg (Windows reference machine, `$TS`
  `windows-real`).
- Timings come from **perf marks** (`SHAREX_PERF=1`, `SHAREX_PERF_FILE=<path>`; `sx_kernel::observe::Perf`, R1-08)
  plus wall-clock in the bench. Keep the `$TS` mark names where the step still exists: `app-ready`,
  `tray-created`, `hotkeys-registered`, `before-main-window`, `pipeline-created`, `file-types`, `update-check`,
  `startup-complete`, `editor-size-start`, `editor-size-end`, `editor-finish-received`. Add `overlay-shown` and
  `capture-saved`. Drop the Electron-only marks (`main-module-evaluated`, `imaging-ready`).
- Memory: process resident size from the OS (`ps -o rss`, Windows `GetProcessMemoryInfo`), and macOS `footprint`
  for the idle row. One process now, so there is no renderer sum.
- UI-thread stall: the shell records the longest frame (`shell/app.rs` logic phase + draw phase) between two control
  calls (`app.max_frame_ms_since(mark)`). This replaces the `$TS` main-thread lag probe.
- Every sample is appended to `target/bench-results/<run>/samples.jsonl` as it is taken. `report.md` is built from
  it at the end, so a crash loses nothing (as `$TS` soak does).

**Rows and budgets.** The architect §16 budgets are the gate. The `$TS` plan-02 rows are added as regression guards,
because each one was a real bug in `$TS` (these are test additions, not product behaviour, so D18 does not apply).

| Bench | Row | `$TS` v1.1.0 | Rust budget | Source |
|---|---|---|---|---|
| startup | spawn → tray ready (Windows) | ~1 s to main window | < 400 ms | architect §16, issue 002 |
| startup | idle memory 8 s after start (macOS footprint) | ~240 MB | < 80 MB | architect §16, issue 005 |
| startup | idle CPU over 30 s | 0.1 % | ≈ 0 % | architect §16 |
| capture | hotkey → overlay shown, 2 displays | < 150 ms target | < 150 ms | architect §16, `$TS bench/capture` |
| capture | 4K region → clipboard | < 500 ms target | < 300 ms | architect §16 |
| capture | capture → file saved (1080p / 4K) | 300 / 500 ms targets | ≤ `$TS` targets | `$TS bench/capture` |
| capture | longest UI-thread stall during a capture | 16 ms target | < 16 ms | `$TS bench/capture` |
| session | memory growth over 100 copy-only 1440p captures | +150 MB before PERF-01 | < 10 MB | `$TS` PERF-01 |
| session | window enumerations per capture | 1 extra | 0 extra (one, inside the grab job) | `$TS` PERF-03 |
| session | longest stall in the 1.5 s after a settings change | 41 ms | ≤ quiet + 5 ms | `$TS` PERF-03 |
| session | editor "Save as" JPEG 1440p: longest UI stall | ~135 ms | < 16 ms | `$TS` PERF-04 |
| session | 500 tasks in the main window: longest frame during a capture | not measured | < 50 ms (`$TS` target), aim < 16 ms | `$TS` PERF-20 |
| session | settings save with unchanged secrets: SecureStore writes / file writes | N / 2N | 0 / 1 | `$TS` PERF-18 |
| session | first capture after resume vs warm | cold ≈ 400 ms | within 100 ms of warm | `$TS` PERF-10 |
| session | overlay after 5 min idle vs warm | 262 vs 122 ms | within 30 ms | `$TS` PERF-11 |
| session | memory 5 min after a 4K heavy session | ~440 MB after fixes | < idle + 30 MB | architect §16, issue 005 |
| recording | job start → recorder bar "recording" (fake FFmpeg) | 330 ms (macOS), 455 ms (Windows) | < 230 ms | `$TS` PERF-09 |
| recording | memory growth over 10 min with FFmpeg throttled to 0.5× | unbounded | < 20 MB | `$TS` PERF-07 |
| recording | encoder capacity at 1080p/1440p/4K (real FFmpeg, synthetic 30 fps) | report | report only | `$TS bench/recording` |
| editor | pointer move, 4K, 50 annotations | 7–332 ms | < 8 ms | architect §16, issue 001 |
| soak | six phases (start, idle, wake, running, load, recover); after recover, memory back within idle + 30 MB and idle CPU ≈ 0 | see issue 005 | as rows above | `$TS bench/soak` |
| size | installer | Electron + Chromium | < 40 MB (FFmpeg downloaded separately) | architect §16 |

**Procedure for R9-16** (and for any card that moves a row):

1. Build both: Rust `cargo build --profile e2e -p sharex --features e2e`, and `$TS` v1.1.0 from a worktree.
2. Run the same bench against both on the same reference machine (RD17), on mains power, with no other heavy apps.
3. Write `target/bench-results/<run>/report.md`: row, `$TS`, Rust, budget, verdict. Copy it into the handoff and
   into `docs/reseach/spikes-rust/RS8-baseline.md` (final numbers).
4. A miss is either fixed in the card or turned into a new card with the row named in its acceptance. It is never
   waived silently.

**Soak** (`--soak`, opt-in, `SMOKE=1` for a ~6-minute dry run): port `$TS bench/soak.bench.test.ts` phase by phase
(`START_RUNS=5`, `IDLE_MIN=45`, `WAKE_CYCLES=5`, `RUN_MIN=30`, `LOAD_MIN`, `RECOVER_MIN`). A 4K capture every
`CAPTURE_EVERY_SEC`, a region capture every 3rd, the editor flow every 6th, the history windows every 15th. Wake is
simulated through the control channel (`platform.fake.power` suspend/resume). Threads, open files and disk use are
sampled every `HEAVY_EVERY` samples.

### 4.14 Coverage

`cargo llvm-cov --workspace --lcov` (CI). Floors from testing.md §6: libraries and kernel ≥ 90 % lines, features
≥ 85 %, fakes ≥ 80 %, UI modules ≥ 70 %. A card's handoff quotes its crate's number when the card is a library or
feature card. Coverage never replaces the trace check: the trace check proves that each **behaviour** is tested.

---

## 5. Playbooks by card type

### 5.1 Library port (R2, R3, R7-02/03, R7-06..11)

1. §2.3 context. `cargo xtask port-count --card <ID>` gives the `$TS` test files and their case counts. That is the
   target.
2. Create the crate if missing (§2.4 step 2). Its allowed dependencies are in `xtask/layers.toml` `[libs]`.
3. Port the test files one by one (§4.1); stub; show them failing.
4. Port the source **file by file in the `$TS` order**, keeping the `$TS` function names in snake_case, so a later
   reader can diff the two side by side.
5. Fixture round-trips (§4.2), oracle comparison if a corpus exists, edge cases, mutation check.
6. Public API: the smallest set the next card needs. Write it in the handoff ("Public API").
7. Close (§2.6).

### 5.2 Generated schema (`libs/config`, R2-02..R2-04)

1. `xtask gen-config` (stub → R2-02) reads `docs/review/sharex-settings-reference.md` (field, original name, type,
   default, secret, kind, platform flags) and `libs/config/data/enums.toml`, and writes
   `libs/config/src/application/generated.rs` with `// @generated`. Port it from `$TS tools/gen_schemas.py`.
2. `--check` mode: regenerate in memory and fail on a diff. Add it to `CI_CHECKS`.
3. Generated tests: one default test and one round-trip test per key (testing.md §6, "every setting key").
4. Hand-written code only for upgrades, effective defaults and validation, each with `// Original:
   ApplicationConfig.<Member>`.

### 5.3 Effect batch (R3-05..R3-13)

1. Append your batch to `libs/effects/src/catalog.rs` between `// === batch: R3-0x ===` markers (hot file).
2. One file per effect: `libs/effects/src/<category>/<name>.rs`. Port the `$TS` code line by line and comment the
   math (§7.1).
3. Two golden tests per effect (§4.3). Measure any difference to CanvasKit and record it in
   `fixtures/golden/MANIFEST.md`, within the ADR 0006 tolerance policy.
4. Add each effect to the `effects_1080p` bench (§4.12). It picks up the catalog automatically.

### 5.4 Uploader destination (R7-06..R7-11)

1. `libs/uploaders/src/destinations/<id>.rs`: request builder + response mapper over `HttpExchange` data (sans-IO,
   like `http-codec`). Registry entry sorted by id (hot file). The id is the original enum name.
2. Fixtures from the `$TS` literals in `packages/core/test/uploaders/destinations/<family>.test.ts` (§4.2): request
   shape, success mapping, every error mapping, and the OAuth refresh where the destination has one.
3. Dead destinations (D9) keep their settings keys only, with a test that the keys round-trip.
4. Real-account smoke tests are `human` (NOT VERIFIED with the steps).

### 5.5 Feature crate (R4, then the domain features of R5–R9)

Skeleton (architect A.7), created once by the first feature card and copied after:

```
features/domain/<name>/
  Cargo.toml        name = "sx-feature-<name>"; features: ui = [sx-shell, sx-ui-kit, egui], testing = [sx-kernel/testing]
  src/lib.rs        Feature impl: id, kind, requires, install (slices, commands, job handlers, reactions, contributions)
  src/state.rs      slices (Serialize for state.inspect; secrets never in a slice)
  src/commands/     one file per command group; Command impls with metadata (label key, origins)
  src/reactions.rs  event handlers (Origin::Event)
  src/jobs.rs       JobSpec builders (Pool::Cpu / Pool::Io, key, group, failure command)
  src/ui/           only with cargo feature `ui`; drawing helpers obey convention §8
  i18n/en.ftl       every user-visible string; `cargo xtask i18n` checks keys
  tests/{commands,reactions,robustness}.rs, tests/ui.rs (with `ui`)
```

Register it in `features/catalog/src/lib.rs` (one line in `all()`, and in `all_ui()` if it has UI). Port the `$TS`
service test (`packages/core/test/services/<name>*.test.ts`) as described in §4.4. The `$TS` desktop main-process
tests (`apps/desktop/test/*.test.ts`) for the same service go here too, minus the IPC parts.

### 5.6 Native platform implementation (R5-01..R5-04, R7-01, R8-01/02)

1. Implement the trait in `crates/platform/src/native/<os>/<group>.rs`. `unsafe` only here, each block with
   `// SAFETY:`. External commands only as argv from a library builder (§11.1), never through a shell.
2. Replace only your traits' stubs in `native/unsupported.rs` (hot file).
3. Run the generic contract function (§4.7) on the native type in `tests/contract/<os>.rs`, and port the
   `$TS packages/node/test` cases for it.
4. Fill in the capability entries (contracts) so features do not branch on the OS (§18).
5. The other OSes are NOT VERIFIED until Lane C runs them. The row stays `partial`.

### 5.7 Screen (UI cards of R5–R9)

1. Read the screen's section in `docs/design/` (S-ID, controls, states) and the original window it cites.
2. Root AccessKit id = lowercase S-ID; each control `s-xxx-nn.<control>`.
3. Data from the read view only; every decision in a helper (`fn show_retry(task: &TaskRow) -> bool`), and each
   `if`/`match` arm in drawing code is one `render_*` call (§8; `cargo xtask ui-rule`).
4. Strings through `tr`; colours and sizes from theme tokens.
5. In-process test per state (§4.8), then the E2E control checklist and the light and dark baselines (§4.9, §4.10)
   in the E2E card that owns the S-ID.

### 5.8 E2E suite card (R5-16..21, R6-07, R7-16/17, R8-09/10, R9-13/14)

1. List the `$TS` files: the card's **Port from** line; test-migration §4 has the per-suite counts.
2. Port each file to `apps/desktop/tests/e2e/<suite>/<file>.rs`, case by case (§4.9), keeping the order of the `$TS`
   file.
3. Port the matching `E2E-REPORT.md` sections from `$TS` and add **Latest result** lines.
4. Run on your OS. The other two OSes are NOT VERIFIED until Lane C runs them.
5. `cargo xtask trace --card <ID> --side e2e --verbose` must show 0 gaps.

### 5.9 Spike card (R0-10..R0-17)

1. The crate goes in `spikes/rs<n>-<name>/`, with its own `[workspace]` table, outside the members and exempt from
   the checks.
2. Answer the card's questions with **measured numbers** (timings, sizes, pixel diffs) on the named OSes.
3. Report in `docs/reseach/spikes-rust/RS<n>-<name>.md`: question, method, numbers, recommendation, fallback.
4. ADR draft (`Proposed`) for the decision the spike settles (0004, 0006–0008, 0012–0014).
5. The spike code is frozen after the R0 gate. Do not import it from the workspace; port what survives into the
   real crate under its card.

### 5.10 Oracle exporter (R0-09 rest)

On a machine with Node 22 + pnpm:

```sh
git worktree add ../sharex-oracle oracle/export        # the branch with the existing exporters (0e6b80d1)
cd ../sharex-oracle && pnpm i --frozen-lockfile
# Add a case to packages/core/test/oracle-export.test.ts that runs the $TS function over generated inputs and
# writes { id, input, expected } rows to fixtures/oracle/<corpus>/<name>.json (hash outputs > 64 KB, as effects do)
npx vitest run test/oracle-export.test.ts
```

Then copy the corpus into `rust_migrate` `fixtures/oracle/<corpus>/`, add its rows to `fixtures/oracle/MANIFEST.md`
(regeneration command, input generator seed, count), run `cargo xtask fixtures --check-oracle`, and commit
(`feat(fixtures): oracle <corpus>`, `Refs: R0-09`). Run the exporter twice and compare hashes: the output must be
reproducible. Inputs: cover every enum value and the boundary values of each parameter, not just random samples.

| Corpus | `$TS` function | Rust consumer |
|---|---|---|
| `pipeline/plans.json` | `packages/core/src/features/pipeline/plan*.ts` | R2-14 |
| `settings/round-trips.json` | settings read/write + effective task settings | R2-02, R2-03, R2-04 |
| `upload/requests.json` | each destination's request builder, with placeholder credentials | R7-06..R7-11, R7-03 |
| `metadata/reads.json` | metadata readers over generated files | R2-12 |
| `annotations/*.png` hashes | each annotation renderer, default + edge style | R3-15 |
| `beautify/*.png` hashes | background panel, watermark, thumbnail | R3-14 |

---

## 6. Phase gates: definition of done

A phase is closed by whoever finishes its last card, with `handoffs/PHASE-R<n>-SUMMARY.md` (card list, counts, the
NOT VERIFIED list carried forward). The gate rows of README §2 are the authority. This is the practical checklist.

| Phase | Checklist |
|---|---|
| R0 | `cargo xtask ci` green on 3 OSes (CI run link); ADRs 0001–0005 `Accepted`; RS1–RS8 reports and ADRs 0004, 0006–0008, 0012–0014; fixtures + oracle manifests complete or their gaps listed |
| R1 | Kernel invariants I1–I12 each named by a test (list in the summary); every trait has a fake **and a generic contract function**; the R1-09 dummy feature runs a command from every origin |
| R2 | Every Contract fixture round-trips; `port-count` equal (or explained) for every R2 card; trace unit side 0 gaps for R2 ids |
| R3 | Every effect and annotation within tolerance; legacy presets equal; `cargo xtask budget --imaging` green on the reference machine with the §4.12 table in the summary |
| R4 | Every job's command path runs on the test kernel; FS scenarios of flows 01–04, 06, 07, 13, 16, 17 tagged; §11.4 policies proven (property tests for I16–I18); `cargo run -p sharex-cli -- commands` works |
| R5 | `cargo xtask e2e` suites R5-16..21 green on macOS, Windows, Linux X11; hotkey → overlay < 150 ms (§4.13 capture bench); every S-ID of these screens has light and dark baselines; trace enforce |
| R6 | R6-07 green; editor pointer move < 8 ms at 4K/50 (§4.13 editor row) |
| R7 | Every live destination has request/response/error fixture tests; E2E upload flows against the mock HTTP/FTP/SFTP servers; history import of every fixture |
| R8 | 30 s recording + GIF on 3 OSes in CI (lavfi source); system audio where available; R8-09/10 green |
| R9 | Parity audit: every F/FS/S-ID and settings key tested or out of scope by decision; §4.13 table met in the soak; installers signed; v2.0.0 tagged; `rust_migrate` merged |

---

## 7. Checklist per card (copy into your notes)

```
[ ] git status clean of other sessions' paths I would touch; build green
[ ] STATUS row claimed (own commit)
[ ] card + trace --verbose + port-count + dependency handoffs read
[ ] $TS tests read before $TS source; $ORIG members read
[ ] tests ported (same sentences, same ids); stub run FAILS (output kept)
[ ] code ported with step comments, // Ported: / // Original: tags
[ ] tests PASS; edge cases (empty, boundary, failure) added and tagged
[ ] fixture round-trip / oracle / golden where the output is data or pixels
[ ] mutation check: broke one line → a test failed → restored
[ ] bench row added if the card owns a hot path (§4.12) or moves a §4.13 row
[ ] E2E cases ported (run, or #[ignore = "pending(<card>)"]); E2E-REPORT.md updated
[ ] clippy, comments, trace --card (0 gaps), port-count, cargo xtask ci
[ ] handoff with the §17.2 table, counts, NOT VERIFIED commands
[ ] STATUS done/partial + hash; ONE PROGRESS entry; commits with Refs:, no AI trailer
```
