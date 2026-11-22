# Testing

How the Rust rebuild is tested, what each level proves, and how to write a test. Rules are in
[`convention.md`](convention.md) §15; the plan for porting the existing `$TS` tests is
[`plan/test-migration.md`](plan/test-migration.md).

## 1. Levels

| Level | Tool | Where | Needs a display? | Proves |
|---|---|---|---|---|
| Library | `cargo test`, `proptest`, `insta` | `libs/*/tests`, `#[cfg(test)]` | no | Rules, codecs, planners, name patterns, uploader request shapes, argv |
| Contracts & fixtures | `cargo test` + `fixtures/` | `libs/{sharex-json,config,sxcu,history-format,zip-safe}/tests` | no | Lossless read/write of every Contract, unknown keys kept |
| Golden images | `cargo test` + `crates/test-support::compare_images` | `libs/{raster,effects,annotations,beautify,codecs}/tests` | no | Pixels match the goldens within the manifest tolerance |
| Kernel | `cargo test` | `crates/kernel/tests` | no | Pipeline steps, rollback, events, jobs, scheduler, inbox, invariants I1–I12 |
| Feature | test kernel + fake platform | `features/*/tests/{commands,reactions}.rs` | no | Commands, reactions, state machines, safety policies (convention §11.4) |
| Composition | test kernel + several features | `features/catalog/tests` | no | Cross-feature event chains (capture → tasks → upload → history → notifications) |
| Robustness | all commands with junk params; malformed files; `cargo fuzz` | `features/*/tests/robustness.rs`, `fuzz/` | no | Never panics, state unchanged |
| Platform contract | contract suites | `crates/platform/tests/contract` | fake: no · native: yes (OS job) | Each native implementation behaves like the trait says |
| UI in-process | `egui_kittest` (offscreen) | `features/*/tests/ui.rs`, `crates/ui-kit/tests` | no (wgpu software or snapshot) | Every widget and window section in every state; AccessKit ids present |
| Desktop E2E | `crates/e2e-client` over the control channel, **built e2e binary** | `apps/desktop/tests/e2e` | **yes** (xvfb on Linux) | Real user journeys verified on the system |
| Visual | `ui.screenshot` + pixel diff | `apps/desktop/tests/e2e/visual/<os>/` | **yes** | Every S-ID light and dark |
| CLI | `assert_cmd` on `sharex-cli` | `apps/cli/tests` | no | Every command, flag, `--json`, exit code |
| Performance | `cargo xtask budget` + benches | `apps/desktop/benches`, `libs/*/benches` | yes for app benches | Budgets of architect §16 |
| Traceability | `cargo xtask trace` | whole repo | no | Coverage contract (§6) |

## 2. Fakes (`crates/platform/src/fake`, feature `fake`)

| Fake | Behaviour |
|---|---|
| `FixtureScreenCapturer` | Frames cut from a fixture PNG by a display-layout JSON (multi-monitor, mixed scale) — the `$TS` `SHAREX_E2E_FAKE_CAPTURE` layouts |
| `ScriptedWindowInspector` | Scripted window list (z-order) and active window |
| `ReplayHttpClient` | Replays recorded exchanges; fails on an unexpected request with a readable diff; simulates progress and errors |
| `FakeProcessRunner` | Scripted stdout/stderr/exit (the `$TS` `fixtures/fake-ffmpeg` behaviours); records argv |
| `MemoryFileSystem`, `MemorySecureStore`, `MemoryHistoryDb` | In memory; pass their own contract suites |
| `RecordingClipboard`, `RecordingLauncher`, `RecordingSoundPlayer`, `RecordingTray`, `FakeGlobalHotkeys` | Record calls; hotkey presses and tray clicks can be injected |
| `FakeClock` + kernel test scheduler | Deterministic time; timers fire when the test advances the clock |
| `SeededRandom` | Deterministic `%rn %ra %guid` |
| `FakePermissions`, `FakePolicySource`, `FakeIntegration`, `FakeUpdater` | Scripted answers (`$TS` `SHAREX_E2E_PERMISSIONS`, `…_POLICIES`, `…_FAKE_INTEGRATION`, `…_FAKE_UPDATE`) |

## 3. Fixtures (`fixtures/`, manifest `fixtures/MANIFEST.md`)

| Set | Source | Used by |
|---|---|---|
| `settings/`, `workflows/`, `uploaders-config/`, `backup/`, `json/` | Original exports (Windows run) + `$TS` fixtures | `libs/config`, `libs/sharex-json`, settings import |
| `ts-install/` | A `$TS` v1.1.0 personal folder (with placeholder secrets) | `$TS` → Rust upgrade path |
| `history/` | `History.db`, legacy `History.json`/`.xml` | `libs/history-format`, `HistoryDb` |
| `sxcu/` | Hand-written cases for every syntax function + public corpus slice | `libs/sxcu` |
| `http/<destination>/` | Recorded exchanges from `$TS` (secrets replaced) | `libs/uploaders` |
| `golden/<effect>/` | `$TS` CanvasKit outputs and original SkiaSharp outputs where available, tolerance per effect | `libs/effects`, `libs/annotations` |
| `ffmpeg/` | Device lists and progress output per OS | `libs/ffmpeg` |
| `display-layouts/` | Multi-monitor layouts + PNGs (from `$TS fixtures/display-layouts`) | Capture tests, E2E fake displays |
| `documents/` | Malformed and huge inputs (zip bombs, truncated PNG/JPEG/MP4 metadata, deep JSON) | Robustness and fuzz seeds |

## 4. Desktop E2E harness

```
cargo test (apps/desktop/tests/e2e) ──spawn──► target/<profile>/sharex (built with --features e2e)
     │                                            env: SHAREX_CONTROL_PORT, SHAREX_CONTROL_TOKEN,
     │                                                 SHAREX_PERSONAL_FOLDER=<temp>, SHAREX_E2E_* fakes
     └── sx-e2e-client ── TCP JSON lines ──────► control channel: engine.* · state.inspect · ui.* · platform.fake.*
```

| Client function | Use |
|---|---|
| `App::launch(env)` | Free port, token, temp personal folder, waits for `settled` |
| `app.press_hotkey(job)` / `app.tray_click(item)` | Trigger a job as the OS would (`platform.fake.*`) |
| `app.overlay(display)` + `drag_region(from, to)` | Drive the region overlay |
| `app.click_id("s-set-01.save")`, `type_text`, `key`, `wheel` | Inject input by AccessKit id |
| `app.wait_until(|state| …)` | Poll `state.inspect` until a condition holds or a named timeout fails |
| `app.clipboard()`, `app.launches()`, `app.sounds()` | Read the recording fakes |
| `MockUploadServer::start()`, `FtpServer`, `SftpServer` | Local destinations (Imgur-like, S3-like, `.sxcu` endpoints) recording what they received |
| `app.screenshot(viewport)` + `assert_visual(name)` | Visual baselines (`UPDATE_BASELINES=1` writes missing, `=all` re-records) |
| `on_failure_capture()` | Screenshot + state dump to `test-results/` |

Environment variables read **only** by the e2e build's composition root (same names as `$TS` so the scenarios port
1:1):

| Variable | Effect |
|---|---|
| `SHAREX_CONTROL_PORT`, `SHAREX_CONTROL_TOKEN` | Enable the control channel |
| `SHAREX_PERSONAL_FOLDER` | Personal folder |
| `SHAREX_E2E_FAKE_CAPTURE=<layout>` | Fixture displays |
| `SHAREX_E2E_UPLOAD_SERVER=<url>` | Rewrites every destination base URL to the mock server |
| `SHAREX_E2E_FAKE_CLOCK`, `…_FAKE_WINDOWS`, `…_FAKE_SCROLL`, `…_FAKE_INTEGRATION`, `…_FAKE_UPDATE`, `…_PERMISSIONS`, `…_POLICIES`, `…_HOTKEY_PLATFORM`, `…_DOCUMENTS`, `…_EXE_DIR`, `…_TEMP`, `…_START_SCREEN`, `…_LOGIN_LAUNCH`, `…_NO_OS_THUMBNAILS`, `…_FILE_TYPES_DELAY_MS`, `…_OVERLAY_REFRESH_MS`, `…_TOAST_REFRESH_MS` | As in `$TS` (`apps/desktop/src/main/test-hooks.ts`) |
| `SHAREX_E2E_DIALOGS=<json>` | Scripted answers for native file dialogs (replaces the `$TS` `stubDialogs` main-process hook) |
| `SHAREX_FFMPEG_PATH` | Use this FFmpeg (CI provides one, or the fake FFmpeg script) |
| `SHAREX_NO_QUIT_PROMPT=1` | Quitting never asks |
| `SHAREX_PERF=1`, `SHAREX_PERF_FILE` | Perf marks (all builds; off by default) |

**Results are verified against the system, not the UI:** the PNG on disk (decoded and compared to the expected crop
of the fake display), the clipboard, the request the mock server received, the history row in `History.db`.

Not covered by E2E (manual list in `docs/release-verification.md`, written by R9-17): real global key presses,
real permission prompts, real multi-monitor hardware, Wayland portals, signing/notarization, real destinations.

## 5. Commands

| Command | Does |
|---|---|
| `cargo xtask ci` | Everything CI runs, in CI order |
| `cargo test --workspace` | All unit, feature, kernel and contract tests (fakes) |
| `cargo test -p <crate>` | One crate |
| `cargo test -p sx-platform --features native-tests -- --ignored` | Native contract suites on this OS |
| `cargo xtask e2e [--filter <suite>]` | Build `sharex --features e2e`, run `apps/desktop/tests/e2e` |
| `cargo xtask e2e --visual` | Visual baselines only |
| `cargo xtask trace [--card <id>]` | Coverage contract |
| `cargo xtask budget` | Size and performance budgets |
| `cargo fuzz run <target>` | A fuzz target (nightly, CI weekly) |

## 6. Coverage contract (every function, flow, screen and control)

Unchanged from the TS project: "tested" is defined against the inventories, not against the code.

| What | Inventory | Unit / feature tests | Desktop E2E | Visual |
|---|---|---|---|---|
| Every function (410 F-IDs) | `review/sharex-functionality-inventory.md` | **required** `[F-…]` in the crate that owns the logic | **required** for every F-ID with a user-visible effect | — |
| Every flow scenario (205 FS-IDs) | `flow/*.md` "Test scenarios" | **required** `[FS-…]` | **required** `[FS-…]` | — |
| Every screen (115 S-IDs) | `design/README.md` | in-process UI test for every state | **required** `[S-…]`: open it, find root id `s-…`, assert and exercise every control, menu item, shortcut and state of its design section | **required** light + dark per OS |
| Every setting key | `review/sharex-settings-reference.md` | **required** round-trip + default tests generated from the reference | E2E for every key with a UI control: change, restart, kept, behaviour changed | — |
| Every platform trait | architect §7.11 | **required** contract suite (fake) | native contract suite per OS + E2E | — |

**Exemptions** only in `xtask/trace-exemptions.toml`, one entry per id with a reason and owner approval (typical:
needs real hardware or a real OS prompt → then it is listed in `docs/release-verification.md`). The `$TS`
exemptions (`tools/trace-exemptions.json`) are carried over by card R0-05 and reviewed, not copied blindly. D11
out-of-scope ids (F-CAP-18, F-INT-11, F-INT-12, F-UI-21) stay pre-exempted.

**Checker.** `cargo xtask trace` reads ids from the four inventories and `Covers:` tags from every `*.rs` under
`libs/`, `crates/`, `features/`, `apps/`; prints a matrix (`docs/testing-matrix.md`, generated); runs in **report
mode** for ids whose owning Rust card is not done and **enforce mode** for ids whose owning card is `done`. Ownership
comes from the Rust cards' `Ports:` lines (plan README §5): an id owned by `$TS` card `P3-12` is owned by the Rust card
that lists `P3-12`.

**Line coverage** (`cargo llvm-cov`, CI): libraries ≥ 90 % lines; kernel ≥ 90 %; features (behaviour) ≥ 85 %;
platform fakes ≥ 80 %; UI modules ≥ 70 % through in-process tests.
