# Test migration: porting the `$TS` tests to Rust

`$TS` is the oracle (RD8). Its tests are the most valuable thing it leaves behind: they encode the parity decisions,
the original quirks and every bug fixed since October 2026. This page says how each group is ported, where it lands and
how completeness is checked.

## 1. What exists in `$TS` (counted on `main` @ `6f1119d1`)

| Group | Files | Cases (`it`/`test` calls; `.each` counted once) | Rust destination |
|---|---|---|---|
| `packages/core/test` | 184 | 2,194 | library tests, kernel tests, feature tests |
| `packages/ui-dom/test` | 72 | 640 | in-process UI tests (`egui_kittest`) of the owning feature |
| `packages/canvaskit/test` | 19 | 147 | `libs/raster` contract suite and golden tests |
| `packages/node/test` | 21 | 113 | platform native contract suites |
| `packages/{protocol,react,i18n,tokens}/test` | 10 | 60 | i18n/tokens → `xtask` tests; protocol/react dropped (no IPC) |
| `apps/cli/test` + `e2e` | 11 | 54 | `apps/cli/tests` (`assert_cmd`) |
| `apps/desktop/test` (main-process units) | ~90 | 466 | composition, shell and feature tests |
| `apps/desktop/e2e` | 182 | 1,019 (1,199 report entries with `.each` rows) | `apps/desktop/tests/e2e/**` |
| Visual baselines | — | 348 PNGs (macOS) | re-recorded per OS (egui looks different); reviewed in R9-15 |

## 2. Rules for porting a test

1. **Translate, do not re-derive.** Each `$TS` case becomes one Rust test with the same behaviour sentence as its
   name (`"keeps the capture when the upload fails"` → `keeps_the_capture_when_the_upload_fails`) and the same ids
   (`/// Covers: [F-…][FS-…]`). Expected values are copied from the `$TS` test, never produced by the new code.
2. **Port the test before the code** for library cards; for feature cards, port the service test scenario as commands
   in → state, effects and fake-platform records out.
3. **Counts are tracked.** Each card's handoff states `$TS cases → Rust cases` per file. A lower Rust count needs a
   reason per missing case (e.g. "IPC framing test, no IPC"). `cargo xtask port-count --card <id>` (R0-05 follow-up)
   prints both sides.
4. **Weak tests are fixed while porting.** The `$TS` E2E report lists names that claim more than they check ("Cancel
   ends the upload" never presses Cancel, the time-zone case of `pipeline-capture-flags`, "Exit", "clamps",
   "names"). The Rust test asserts what its name says.
5. **Platform gates are explicit.** A test that only makes sense on one OS uses `#[cfg_attr(not(target_os = "…"),
   ignore = "macOS only: …")]`, never a silent early return (the `$TS` `w3-mac-*` gating gap).
6. **Differential corpus where the output is data.** Name patterns, FFmpeg argv, pipeline plans, settings round-trips,
   upload request shapes, metadata reads, indexer outputs and effect pixels are also checked against
   `fixtures/oracle/` (R0-09), which covers inputs the hand-written `$TS` cases do not.

## 3. Unit-level tests by destination

| `$TS` test folder (`packages/core/test/…`) | Cases | Rust crate | Card |
|---|---|---|---|
| `domain`, `errors`, `log`, `interfaces`, `testing`, `stores` | 63 | `sx-contracts`, `sx-kernel`, `sx-platform` | R1-01, R1-04, R1-08, R1-10..R1-12 |
| `sharex-json` | 17 | `sx-sharex-json` | R2-01 |
| `settings`, `workflows` | 70 | `sx-config` | R2-02..R2-04 |
| `formats` (name pattern, zip, tokens, …), `tokens` | 80 | `sx-name-pattern`, `sx-zip-safe`, `sx-tokens` | R2-05..R2-07 |
| `http`, `oauth` | 32 | `sx-http-codec` | R2-08 |
| `history` | 28 | `sx-history-format` | R2-09 |
| `ffmpeg`, `recording` | 121 | `sx-ffmpeg`, `sx-recording-model` | R2-10, R2-11, R2-16 |
| `metadata` | 54 | `sx-metadata` | R2-12 |
| `cli` | 19 | `sx-cli-args`, `sx-native-message` | R2-13 |
| `pipeline` | 86 | `sx-pipeline-plan` | R2-14 |
| `hotkeys` | 16 | `sx-hotkeys-model` | R2-15 |
| `capture`, `pin` | 45 | `sx-capture-math` | R2-16 |
| `tools` | 115 | `sx-tools-data`, `sx-tools-image` | R2-17, R3-17 |
| `app-menu` | 33 | `sx-menu-model` | R2-18 |
| `color` | 42 | `sx-color`, `sx-raster` | R2-06, R3-01 |
| `imaging` | 34 | `sx-codecs`, `sx-raster` | R3-01, R3-03 |
| `image-effects` | 231 | `sx-effects` | R3-04..R3-13 |
| `editor` | 115 | `sx-annotations`, `sx-editor-core` | R3-15, R3-16 |
| `scrolling` | 20 | `sx-stitching` | R3-17 |
| `custom-uploader` | 51 | `sx-sxcu` | R7-03 |
| `uploaders` | 184 | `sx-uploaders` | R7-02, R7-06..R7-11 |
| `services` | 572 | the owning features (module-map §3.4) | R4-*, R5-10, R7-04, R7-05, R7-15, R8-*, R9-* |
| `features` (mixed) | 116 | by subject (file name → card in module-map) | as mapped |
| `settings-ui` | 46 | `sx-feature-settings` (page model) | R4-01 |
| `image-viewer` | 4 | `sx-feature-viewer` | R6-06 |
| `packages/canvaskit/test` | 147 | `sx-raster` contract + goldens | R3-01, R3-02 |
| `packages/node/test` | 113 | `sx-platform` native contract suites | R5-01, R7-01, R8-01, R8-02, R9-02 |
| `packages/ui-dom/test` | 640 | feature `ui` in-process tests | the UI card of each screen |
| `apps/desktop/test` | 466 | `apps/desktop` (composition), `crates/shell`, features | R5-06, R5-08 and the features they cover |
| `apps/cli/{test,e2e}` | 54 | `apps/cli/tests` | R4-12, R9-10 |

## 4. E2E suites by destination

Rust suites live in `apps/desktop/tests/e2e/<suite>/`. The `$TS` file list of each card is in its **Port from** line;
every `$TS` E2E file is assigned to exactly one card (checked when this plan was written: 182 files, 1,019 cases).

| Rust suite | Card | `$TS` files | `$TS` cases |
|---|---|---|---|
| `support` (harness self-test, smoke) | R5-07 | 1 (+ `support/*`) | 4 |
| `lifecycle` | R5-16 | 15 | 72 |
| `hotkeys` | R5-17 | 7 | 28 |
| `capture` | R5-18 | 11 | 78 |
| `pipeline` | R5-19 | 15 | 126 |
| `shell` | R5-20 | 13 | 94 |
| `settings` | R5-21 | 15 | 55 |
| `editor` | R6-07 | 21 | 104 |
| `upload` | R7-16 | 20 | 115 |
| `history` | R7-17 | 10 | 55 |
| `recording` | R8-09 | 7 | 43 |
| `scrolling`, `video_tools` | R8-10 | 13 | 55 |
| `tools` | R9-13 | 25 | 156 |
| `integration` | R9-14 | 9 | 34 |
| **Total** | | **182** | **1,019** |

Cases that need a feature from a later phase are ported in their suite as `#[ignore = "pending(R7-16)"]` and
re-enabled by the named card; `cargo xtask e2e --audit` fails on an ignore without a card id.

## 5. Harness translation

| `$TS` (Playwright-Electron) | Rust (`sx-e2e-client` over the control channel) |
|---|---|
| `launchApp(env, personalFolder)` | `App::launch(Env { … })` (temp personal folder, port, token) |
| `fakeDisplays(layout)` / `SHAREX_E2E_FAKE_CAPTURE` | same variable, `FixtureScreenCapturer` |
| `triggerJob(app, "RectangleRegion")` (calls the `globalShortcut` callback in main) | `app.press_hotkey(JobKind::RectangleRegion)` → `platform.fake.hotkey` |
| `overlay(app, i)` + `dragRegion` | `app.overlay(i).drag_region(from, to)` (input injection into the overlay viewport) |
| `page.getByTestId("s-set-01-save").click()` | `app.click_id("s-set-01.save")` (AccessKit id) |
| `callBridge(page, method, params)` (service call for setup) | `app.execute("settings.set", json!({…}))` |
| `app.evaluate(() => …)` in main | `app.execute(…)` or `platform.fake.*`; nothing else reaches inside the process |
| `readClipboard(app)` | `app.clipboard()` (recording fake) or the real clipboard in native runs |
| `stubShell`, `shellCalls` | `app.launches()` (recording launcher) |
| `stubDialogs` | `SHAREX_E2E_DIALOGS` script → `ScriptedDialogs` |
| `startMockUploadServer()`, FTP/SFTP servers | `MockUploadServer`, `FtpServer`, `SftpServer` in `sx-e2e-client` |
| `whenIdle` / polling DOM | `app.wait_until(\|s\| …)` on `state.inspect` + settled flag |
| `captureOnFailure` | `on_failure_capture()` (screenshot + state dump) |
| `compareScreenshot(name)` (pixelmatch) | `app.assert_visual(name)` (per-OS baselines, light + dark) |
| `data-testid` audit (`check-e2e-coverage.mjs`) | `xtask e2e --audit`: every interactive AccessKit id is used by an E2E or allow-listed |

**What changes in assertions.** DOM structure, CSS classes and React state are gone; assert on AccessKit nodes
(role, label, id, value, enabled), on `state.inspect`, and on the system (files, clipboard, mock server, history DB),
as the `$TS` testing guide already demanded ("verify against the system, not the UI").

## 6. Visual baselines

egui renders differently from Chromium, so the 348 `$TS` baselines cannot be reused as pixel baselines. Each S-ID gets
new Rust baselines per OS in light and dark when its E2E card lands. R9-15 compares them side by side with the `$TS`
baselines (and the original's screenshots if P0-12b is ever done) and the owner signs off each screen.

## 7. `E2E-REPORT.md`

`apps/desktop/tests/e2e/E2E-REPORT.md` keeps the `$TS` format (per case: input, flow, purpose, expected output) and a
**Latest result** line (pass/fail, OS, date). Each E2E card ports the `$TS` sections of its files, marks the cases
fixed per rule 4 above, and updates the results whenever it runs the suite (CLAUDE.md rule).
