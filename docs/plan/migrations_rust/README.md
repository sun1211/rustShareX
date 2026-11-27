# Plan: migrate ShareX from TypeScript/Electron (`$TS`) to native Rust

This is the step-by-step plan to rebuild the `$TS` app (branch `main` @ `6f1119d1`, release v1.1.0) as a native Rust
desktop application on the architecture of [`../architect.md`](../architect.md), with the same behaviour, verified by
unit tests and E2E tests. **Nothing is implemented yet.** Start with the review report.

| File | Purpose |
|---|---|
| [`00-migration-report.md`](00-migration-report.md) | **Read first.** Analysis of `$TS`, strategy, stack, risks, effort, and the decisions the owner must take before R0 starts |
| `README.md` (this) | Decisions, phases, gates, lanes, critical path, card format, hot files, shared rules |
| [`AGENT_PROTOCOL.md`](AGENT_PROTOCOL.md) | How a human or an agent picks up, executes and hands off a card |
| [`IMPLEMENTATION_GUIDE.md`](IMPLEMENTATION_GUIDE.md) | **For agents running without the owner:** review of the current state, the work queue across phases, how to finish partial cards, and how to write every test level (unit, integration, E2E, visual, benchmark, performance) with templates |
| [`STATUS.md`](STATUS.md) | Status board: every card, dependencies, state |
| [`module-map.md`](module-map.md) | Every `$TS` package/folder → its Rust home, port kind and card |
| [`test-migration.md`](test-migration.md) | How the 3,675 `$TS` unit-level cases and 1,019 E2E cases (182 files) are ported, suite by suite |
| [`phase-R0-foundations.md`](phase-R0-foundations.md) | Workspace, xtask checks, CI, ADRs, fixtures and `$TS` oracle corpus, spikes RS1–RS8 |
| [`phase-R1-kernel-platform.md`](phase-R1-kernel-platform.md) | Contracts, kernel, platform traits + fakes + contract suites |
| [`phase-R2-libraries.md`](phase-R2-libraries.md) | Pure libraries: JSON codec, config, name patterns, tokens, zip, HTTP codecs, history, FFmpeg, metadata, planners |
| [`phase-R3-imaging.md`](phase-R3-imaging.md) | Raster, codecs, GIF, 232 + 51 effects, 19 annotations, editor core, beautifier, stitching, image tools |
| [`phase-R4-core-features.md`](phase-R4-core-features.md) | Headless features: settings, import, notifications, workflows, hotkeys, jobs, tasks pipeline, history, recovery, actions, update; CLI skeleton |
| [`phase-R5-desktop-shell-capture.md`](phase-R5-desktop-shell-capture.md) | Native platform, ui-kit, shell, control channel, composition root, main window, tray, capture and overlays, dialogs, settings windows, Phase 3-equivalent E2E |
| [`phase-R6-editor.md`](phase-R6-editor.md) | Editor UI, effects window, beautifier panel, pin to screen, image viewer, E2E |
| [`phase-R7-uploaders.md`](phase-R7-uploaders.md) | Network clients, uploader framework, `.sxcu`, OAuth, every live destination, upload windows, history UI, watch folders, remote storage, E2E |
| [`phase-R8-recording.md`](phase-R8-recording.md) | FFmpeg, devices, system audio, recorder, scrolling, auto capture, video tools, E2E |
| [`phase-R9-tools-release.md`](phase-R9-tools-release.md) | Tools, i18n, OS integration, native host, CLI parity, updates, packaging, signing, soak, parity audit, cut-over → **v2.0.0** |

**Governing docs:** [`../architect.md`](../architect.md) (design), [`../convention.md`](../convention.md) (rules),
[`../testing.md`](../testing.md) (tests). **Behaviour references (unchanged from `$TS`):** [`../flow/`](../flow/README.md)
(205 FS-IDs), [`../design/`](../design/README.md) (115 S-IDs), [`../review/sharex-functionality-inventory.md`](../review/sharex-functionality-inventory.md)
(410 F-IDs), [`../review/sharex-settings-reference.md`](../review/sharex-settings-reference.md) (every settings key).

**Reference sources:** `$ORIG` = `6f1119d1:docs/reseach/shareX_old/` (upstream HEAD `f9607b8f8f`; not in this branch); `$TS` = `main` @ `6f1119d1`. Cards
abbreviate `$TS` paths from the repo root: `$TS packages/core/src/formats/name-pattern/`. Read them with
`git show main:<path>` or in a worktree (`git worktree add ../sharex-ts main`).

---

## 1. Decisions this plan is built on

Decisions marked **owner** are proposals waiting for the owner (report §8); the plan assumes the recommendation.

| # | Decision | State |
|---|---|---|
| RD1 | Scope: **desktop** (`sharex`: Windows, macOS, Linux X11, Wayland best-effort) + **`sharex-cli`** + **`sharex-native-host`**. Web and mobile (`$TS` phases 8–9) are out of scope; libraries stay portable | owner |
| RD2 | UI = `egui`/`eframe` (wgpu), multi-viewport; overlays are pre-created hidden viewports (spike RS1 confirms) | owner, RS1 |
| RD3 | Raster engine = `skia-safe` (same Skia as the original and `$TS`), unless spike RS2 shows `tiny-skia` meets parity and size budgets | owner, RS2 |
| RD4 | No async runtime below the platform layer; blocking I/O pool; network stack chosen by RS7 | RS7 |
| RD5 | Native code via the `windows` and `objc2-*` crates and `x11rb`/`ashpd`; **no helper processes** (the `$TS` Swift helper, PowerShell/C# helper and system-audio helper are replaced) | owner |
| RD6 | **Behaviour target = `$TS` v1.1.0**, which is the original plus the labelled deviations X1–X16 (`docs/flow/README.md`). A `$TS` behaviour that differs from the original without an X-row is a `$TS` bug: follow the original and note it in the card's handoff | owner |
| RD7 | **Rewrite in parallel, no mixed runtime.** `$TS` stays on `main` and keeps shipping fixes; the Rust app grows on `rust_migrate` and replaces it at cut-over (R9-18). No napi bridge, no Electron shell around Rust code | owner |
| RD8 | `$TS` is the **oracle**: its unit cases, E2E scenarios, fixtures, recorded HTTP exchanges, FFmpeg argv and CanvasKit outputs are ported or exported and become the Rust tests' expected values (R0-08, R0-09) | — |
| RD9 | Traceability unchanged: the same F/FS/S-IDs and settings keys, tagged `/// Covers: [ID]…` in Rust tests; ownership flows from `$TS` cards to Rust cards through each card's **Ports:** line (§5) | — |
| RD10 | Version: the Rust app releases as **2.0.0**; settings keep D17 (`ApplicationVersion` = parity ShareX version, `RebuildVersion` = 2.x) | owner |
| RD11 | `$TS` users' secrets (`Secrets.json`, Electron `safeStorage`) are **imported** by decrypting with the per-OS Chromium OSCrypt key (Keychain "Safe Storage" item, DPAPI key in `Local State`, libsecret), with a re-entry report as fallback | owner |
| RD12 | Upgrade channel: the last `$TS` release (1.2.x) shows a "ShareX 2 is available" notice and download link; no in-place electron-updater swap | owner |
| RD13 | Work mode: **direct mode** (one commit or more per card on `rust_migrate`, `Refs: R?-??`, STATUS row + handoff per card), card mode allowed for parallel agents | owner |
| RD14 | CI: GitHub Actions, `windows-latest`, `macos-14` (arm64), `ubuntu-22.04` (+ xvfb); E2E on all three; native contract suites on all three | — |
| RD15 | Golden images: `$TS` CanvasKit outputs are the primary goldens (the original's SkiaSharp goldens were never generated, `$TS` P0-11 todo); original goldens are added where a Windows run produces them | owner |
| RD16 | `$TS` on `main` takes bug fixes only from now on; each fix adds a regression test there and a PROGRESS note naming the Rust card that must port it | owner |
| RD17 | Budgets are measured on the reference machines used for `$TS` issues 002 and 005 (one Mac, one Windows PC) plus one Ubuntu 22.04 X11 box | owner |

**Master-plan decisions that still hold** (from `$TS docs/plan/01-master-parity/README.md` §1): D1 (GPL-3.0), D2
(working name), D5 (`$ORIG` pinned, read-only), D8 (signing is a human task), D9 (dead destinations keep keys only),
D10 (import is required), D11 (out of scope: Steam/MS Store builds, native Windows recorder, HDR, easter eggs, orphan
uploaders), D13 (no telemetry), D14 (FFmpeg on demand with checksum), D15 (51 legacy effects 1:1), D16 (scope table:
only the desktop and CLI columns), D17 (settings version), D18 (parity first), D19 (Wayland via portals, best-effort),
D20 (every function, flow, screen and control tested). D3, D4, D6, D7 and D12 are replaced by RD1, RD13, RD14 and
the Rust toolchain.

---

## 2. Phases and gates

| Phase | Goal | Gate (all required) | Cards |
|---|---|---|---|
| **R0** Foundations | Workspace, checks, CI, ADRs, fixtures, oracle corpus, spikes | `cargo xtask ci` green on an empty-but-real workspace on 3 OSes; ADRs 0001–0005 accepted; RS1–RS8 reports merged with ADRs 0004, 0006–0008, 0012–0014; fixtures and oracle corpus committed with manifest | 17 |
| **R1** Kernel & platform | Contracts, kernel, platform traits, fakes, contract suites | Kernel tests prove invariants I1–I12; every trait has a fake passing its contract suite; a test kernel installs a dummy feature and runs a command from every origin | 12 |
| **R2** Libraries | All non-imaging pure logic | Every Contract fixture round-trips (read → write → read equal, unknown keys kept); every ported `$TS` case for these modules passes; `xtask trace` unit side green for owned ids | 18 |
| **R3** Imaging | Raster, codecs, effects, annotations, editor core, tools | Every effect and annotation within its golden tolerance; every legacy preset fixture renders equal to its golden; imaging budgets met (R3-18) | 18 |
| **R4** Core features | Headless behaviour | Every job's command path runs on the test kernel; every FS scenario of flows 01–04, 06, 07, 13, 16, 17 has its unit/feature test; safety policies I16–I18 proven; `sharex-cli commands` runs | 14 |
| **R5** Desktop shell & capture | The real app, capture, dialogs, settings | E2E (R5-16..21) green on macOS, Windows, Linux X11: every capture job and non-upload after-capture task verified on disk/clipboard; hotkey → overlay < 150 ms; every shell/capture/settings/pipeline screen passes its control checklist with light/dark baselines; trace enforce for owned ids | 21 |
| **R6** Editor | Editor, effects window, beautifier, pin, viewer | R6-07 green; editor pointer move < 8 ms at 4K / 50 annotations; trace enforce | 7 |
| **R7** Uploaders | Every live destination, OAuth, `.sxcu`, upload windows, history, watch folders, remote storage | Recorded-exchange tests for every live destination; E2E upload flows vs mock HTTP/FTP/SFTP; history import of every fixture; trace enforce | 17 |
| **R8** Recording | FFmpeg, recorder, GIF, scrolling, auto capture, video tools | 30 s recording + GIF on 3 OSes in CI (lavfi) and on hardware; system audio where available; R8-09/10 green; trace enforce | 10 |
| **R9** Tools & release | Tools, i18n, integration, CLI, packaging, soak, audit, cut-over | Parity audit signs off every F/FS/S-ID and settings key (done with tests, or out of scope by decision); budgets of architect §16 met in the soak; installers built and signed; **v2.0.0 tagged**; `rust_migrate` merged into `main` | 18 |
| **Total** | | | **152** |

Phases start in order, but **cards inside a phase run in parallel waves**, and a later phase may start cards whose
dependencies are done (libraries of R2/R3 do not wait for R1 to close; uploader libraries R7-02/R7-03 can start after
R2-08). The gate only blocks the milestone.

---

## 3. Lanes

| Lane | Code | Owns (paths) |
|---|---|---|
| Infrastructure | `INFRA` | root manifests, `.cargo/`, `xtask/`, `.github/`, `.githooks/`, `.claude/` |
| Docs | `DOCS` | `docs/**` (except STATUS rows, which every card updates) |
| Data | `DATA` | `fixtures/**`, `assets/**`, `xtask` importers (`i18n-import`, `gen-config`, `gen-theme`) |
| Kernel | `KERN` | `crates/{contracts,kernel,test-support}` |
| Platform | `PLAT` | `crates/platform/**` |
| Libraries | `LIB` | `libs/*` except imaging and uploaders |
| Imaging | `IMG` | `libs/{raster,codecs,effects,annotations,editor-core,beautify,stitching,tools-image}` |
| Features | `FEAT` | `features/{core,domain}/*` behaviour parts, `features/catalog` |
| Uploaders | `UP` | `libs/{uploaders,sxcu,http-codec}`, `features/domain/upload` |
| UI | `UI` | `crates/{ui-kit,shell}`, every feature's `ui/` module |
| Apps | `APP` | `apps/{desktop,cli,native-host}`, `packaging/` |
| QA | `QA` | `crates/{control,e2e-client}`, `apps/desktop/tests/e2e`, benches, `fuzz/` |

---

## 4. Critical path

```mermaid
flowchart LR
  subgraph R0
    W[R0-01 workspace] --> X[R0-03..06 xtask checks] --> CI[R0-07 CI]
    FX[R0-08 fixtures] & OR[R0-09 oracle corpus]
    S1[R0-10 RS1 overlays/capture] & S2[R0-11 RS2 raster] & S5[R0-14 RS5 control channel]
  end
  subgraph R1
    C[R1-01 contracts] --> K[R1-03..09 kernel] --> T[R1-10/11 platform traits + fakes]
  end
  subgraph R2_R3[R2 + R3 libraries]
    J[R2-01 sharex-json] --> CFG[R2-02..04 config] --> PP[R2-14 pipeline-plan]
    RA[R3-01 raster] --> FXS[R3-04..13 effects] & AN[R3-15 annotations] --> ED[R3-16 editor-core]
  end
  subgraph R4
    SET[R4-01 settings] --> JOB[R4-05 jobs] --> TASK[R4-06..08 tasks]
  end
  subgraph R5
    PN[R5-01..04 native platform] --> SH[R5-06 shell] --> ROOT[R5-08 composition root] --> OV[R5-11 region overlay] --> E2E[R5-16..21 E2E]
    CTL[R5-07 control + e2e-client] --> E2E
  end
  W --> C
  S2 --> RA
  S1 --> PN
  S5 --> CTL
  T --> SET
  CFG --> SET
  PP --> TASK
  TASK --> ROOT
  R5 --> R6[R6 editor] & R7[R7 uploaders] & R8[R8 recording]
  R6 & R7 & R8 --> R9[R9 → v2.0.0]
```

R6, R7 and R8 run **in parallel** once the composition root (R5-08), the task pipeline (R4-06..08) and the overlay
(R5-11) are in. Maximum useful parallelism (agents without file overlap): R0 ≈ 6 · R1 ≈ 4 · R2 ≈ 8 · R3 ≈ 10 (effect
batches) · R4 ≈ 5 · R5 ≈ 6 · R6–R8 together ≈ 10 · R9 ≈ 8.

---

## 5. Card format

```md
### R<phase>-<nn> · <Title>
- **Lane:** LIB · **Size:** M · **Fit:** any | local-mac | local-win | local-linux | local-any | human
- **Depends on:** R2-01 · **Unblocks:** R4-01 · **Parallel-safe with:** R2-05, R2-06
- **Ports:** P1-08 (the `$TS` cards whose F/FS/S-IDs this card now owns; `—` for new work) · **Also uses:** P1-05 (`$TS` cards this card ports a part of, without owning their ids)
- **Port from:** `$TS packages/core/src/formats/name-pattern/` + tests `$TS packages/core/test/formats/name-pattern*.test.ts`; `$ORIG NameParser`
- **Creates / modifies:** `libs/name-pattern/**`; **Hot files:** `Cargo.toml` (members)
- **Covers:** F-… / FS-… / S-… prefixes, for humans. The exact list is computed by `cargo xtask trace --card <id>` from
  the inventories' owner columns through **Ports**
- **Steps:** 1. …
- **Acceptance:**
  - [ ] … (observable, testable)
  - [ ] Every `$TS` test case of the modules in **Port from** is ported (count before → after in the handoff), tagged with the same ids
  - [ ] `cargo xtask trace --card <id>` green (unit side; E2E side where the card owns E2E ids)
- **Verify:** `cargo test -p sx-name-pattern` (exact commands; the minimum, not the whole proof — every task is
  verified with evidence per convention §17.2 and reported in the handoff table)
- **Out of scope:** …
```

**Size:** **S** ≤ 300 changed lines of Rust (≈ ½ agent session). **M** ≤ 800 (1 session). **L** ≤ 1,500 (2–3
sessions; split into `a/b` sub-cards where possible). A card that grows beyond L is split before continuing.

**Fit:** **any** = pure Rust with tests (cloud agents fine). **local-mac / local-win / local-linux / local-any** =
needs that OS, a display, OS permissions, hardware or the original app; `A and B` = evidence from each listed OS.
**human** = accounts, certificates, API keys, product decisions.

**Ports rule.** Every `$TS` card P0-01…P10-02 is in the **Ports** line of exactly one Rust card (188 cards), or in the
"not ported" table of [`module-map.md`](module-map.md) §4 with the decision that drops it (29 cards: RD1 web/mobile,
IPC/protocol, Hermes, docs already delivered). **Also uses** never transfers ownership. `cargo xtask trace
--check-ports` fails otherwise.

---

## 6. Hot files

| Hot file | Rule |
|---|---|
| `Cargo.lock` | Never hand-merge; after a rebase run `cargo update -w` (no version bumps) and commit |
| root `Cargo.toml` (`members`, `[workspace.dependencies]`) | Append-only, sorted; one concern per commit |
| `docs/dependencies.md` | One row per new dependency |
| `crates/contracts/src/{events,shared,contrib}/*` | Additive; a breaking change needs an ADR |
| `crates/contracts/src/jobs.rs` | Edit only your job rows |
| `libs/effects/src/catalog.rs` | Append your batch between `// === batch: <id> ===` markers |
| `libs/uploaders/src/registry.rs` | One entry per destination, sorted by id |
| `crates/platform/src/lib.rs` (Platform bundle) | Append one field per trait |
| `crates/platform/src/native/unsupported.rs` | Replace only your traits' stubs |
| `xtask/layers.toml` | Change only with the matching architect §5.4 / A.12 edit |
| `features/catalog/src/lib.rs` | One line per feature in `all()` and `all_ui()` |
| `fixtures/MANIFEST.md`, `fixtures/golden/MANIFEST.md` | Append rows |
| `apps/desktop/tests/e2e/E2E-REPORT.md` | Change only your suites' sections |
| `docs/plan/STATUS.md` | Change only your card's row |

---

## 7. Shared engineering rules (summary; the full rules are in convention.md)

- L0–L3 never touch egui or the OS; the OS only through platform traits; argv only from library builders; never a
  shell (convention §0, §11).
- No inline decisions in egui drawing code (§8). Step comments as you write (§7.1, machine-checked).
- **Port behaviour with evidence.** Each ported behaviour has a test whose expected value comes from a `$TS` test
  case, the `$TS` oracle corpus (R0-09), an original fixture, a flow spec or a cited `$ORIG` member, tagged
  `// Ported:` / `// Original:`.
- **Translate tests first.** For a library card, port the `$TS` test file before the code, then make it pass.
- **Verify with evidence** (convention §17.2): per task, criteria → strongest method → real command and output →
  edge cases → PASS / FAIL / NOT VERIFIED; then the full build, `cargo xtask ci` and trace with counts.
- **Every function, flow, screen and control is tested** (D20): `/// Covers:` tags; a card is `done` only when `cargo
  xtask trace --card <id>` is green.
- **Parity first** (D18, RD6): no unlabelled additions, no silent omissions; read the screen and flow sections before
  any UI or behaviour card.
- One card per PR (card mode) or per commit series (direct mode). Missing piece → new card, not wider scope.

---

## 8. Verification commands (stubbed by R0-01; each made real by the card named in architect A.1 / the row)

A stub prints "not implemented (card R?-??)" and exits 0, so `cargo xtask ci` stays green before the card lands.

| Command | Does |
|---|---|
| `cargo xtask ci` | fmt + clippy + layers + boundaries + contracts + duplicates + comments + ui-rule + i18n + deny + tests + trace (report) |
| `cargo test --workspace` | Unit, feature, kernel and fake contract tests |
| `cargo test -p <crate>` | One crate |
| `cargo xtask e2e [--filter <suite>] [--visual]` | Build `sharex --features e2e` and run the E2E suites |
| `cargo xtask trace --card <id>` | Coverage contract for one card |
| `cargo xtask status` · `cargo xtask port-count --card <id>` | Regenerate STATUS from the phase files · `$TS` vs Rust case counts (R0-05) |
| `cargo xtask i18n` · `cargo xtask fixtures --check` · `cargo xtask orig-check` | String catalogs (R1-08, R9-08) · fixture manifests (R0-08) · `$ORIG` pin readable and unchanged (R0-01) |
| `cargo xtask budget` | Size and performance budgets |
| `cargo run -p sharex` / `cargo run -p sharex-cli -- <cmd>` | Run the app / CLI |

---

## 9. Work modes

| Mode | When | Obligations |
|---|---|---|
| **Direct mode** (default, RD13) | One session implements a slice on `rust_migrate` | One commit or more **per card** (Conventional Commit, `Refs: R?-??`, no AI trailer); every task verified per convention §17.2; STATUS row → `done` with the commit hash or `partial` with the missing or NOT VERIFIED items; handoff note with the verification table; evidence appended to [`PROGRESS.md`](PROGRESS.md) |
| **Card mode** | Several agents in parallel | AGENT_PROTOCOL in full: branch `task/<id>-…` off `rust_migrate`, draft PR = claim, one card per PR |
