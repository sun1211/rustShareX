# v3 · What is left to make the Rust app the Electron app

**Question this answers:** compared with the Electron app (`$TS` = `main` @ `6f1119d1`), what is still missing before
the Rust app has the same functions, the same screens and the same layout?

- Measured on branch `rust_migrate` @ `7f71eb2b`, macOS arm64, 2026-11-29. Every number comes from a command or a
  scan of the tracked source (method below), **not** from `STATUS.md`, `PLAN.md` PROGRESS rows or handoffs, which are
  out of date in both directions.
- Nothing here has been fixed; this is a report only.

| File | What it covers |
|---|---|
| [01-screens.md](01-screens.md) | all 69 `$TS` windows and all 115 screens: built, proven, missing; layout and visual parity |
| [02-functionality.md](02-functionality.md) | the 468 functions, 81 jobs, 78 destinations and 205 flow scenarios; confirmed functional gaps |
| [03-tests.md](03-tests.md) | unit, E2E and visual tests vs `$TS`; how much of the reported coverage is fake |
| [04-platform-and-release.md](04-platform-and-release.md) | OS services, Windows and Linux, CLI, native host, updates, installers, signing |
| [05-remaining-work.md](05-remaining-work.md) | the ordered work list to reach "same as the Electron app" |
| [06-parity-map-and-next-steps.md](06-parity-map-and-next-steps.md) | Electron vs Rust side by side: core domains, every screen with both components, shared and area components; the step-by-step plan to make the app fully usable on macOS |

## Summary

**The Rust app is not a drop-in replacement yet.** Most windows exist and most logic has a unit test. What is left is
the parts that make the app usable end to end: upload settings and prompts, uploads proven against a server, history
and recording proven end to end, layout matched to the Electron screens, and Windows and Linux.

| Measure | Electron (`$TS`) | Rust today | Left |
|---|---|---|---|
| **Build** | builds | **test build fails**: `apps/desktop/src/toolbar_host.rs:306-310` uses `AfterCaptureTasks`/`AfterUploadTasks` without an import; `cargo xtask ui-rule` 4 and `comments` 97 violations | fix first: nothing else can be proven while the tests do not compile |
| Window kinds | 69 | 65 have a Rust window, 2 are drawn inside another window, 2 are missing (`update-message`, `inspect-picker`, replaced on purpose) | 1 real gap (Update available) |
| Screens (S-ids) | 115 (2 are web/mobile, out of scope) | 77 built + real E2E · 25 built, no real E2E · **10 missing** · 1 unclear | 10 to build, 26 to prove |
| Layout parity | 286 macOS visual baselines on 111 screens | 21 baselines on 19 screens, **taken from the Rust app itself, never compared with `$TS`** | every screen: compare with the `$TS` PNG |
| Functions (F-ids) | 468 | 452 have a tagged unit test; **174 have a real E2E test** | 294 functions not proven in the running app |
| Jobs (hotkey actions) | 81 | 76 have a handler | 5: VideoConverter, VideoTrimmer, VideoThumbnailer, AnimatedGifTrimmer, DisableHotkeys |
| Upload destinations | 78 | all 78 exist in `libs/uploaders`; **0 with a real E2E test, 0 tried against a live service** | the destination settings window, the prompts, E2E against the mock host |
| Flow scenarios (FS-ids) | 205 | 166 unit-tagged, 56 real E2E | 149 scenarios not proven end to end |
| E2E cases | ≈ 1,016 in 182 files | **≈ 326 real** + 320 `#[ignore]` (308 are `panic!("not ported yet")` stubs) | ≈ 690 cases |
| Unit-test files | 407 `*.test.ts` | ≈ 4,150 `#[test]` functions | small (44 ids without a unit test) |
| Languages | English only (`packages/i18n/src/en.ts`) | 29 (imported from the original ShareX) | none |
| OS | macOS, Windows, Linux | macOS only | Windows and Linux backends (lane D, not started) |

**Why the plan's numbers look better than this:** `cargo xtask trace` counts a `/// Covers:` tag even when the test is
`#[ignore]`d and only calls `panic!("not ported yet")`. 190 E2E ids are "covered" only by such a stub, so trace reports
455 of 788 ids covered on the E2E side while about 311 are covered by a test that runs (03-tests.md).

## Method (how to reproduce)

| What | How |
|---|---|
| `$TS` windows | `git show 6f1119d1:packages/ui-dom/src/windows/registry.ts` (`WINDOW_KINDS`) |
| Rust windows | `crates/shell/src/kinds.rs` (id, a11y root = lowercase S-id, size); a kind counts as built when `apps/desktop/src/*.rs` registers it |
| Ids and titles | `docs/review/sharex-functionality-inventory.md` (F), `docs/flow/*.md` (FS), `docs/design/README.md` (S): the same files `xtask trace` reads |
| Coverage per id | every `/// Covers: [ID]` tag above a test function, split into unit / E2E / visual by path, and into real / `#[ignore]`d / stub by attributes and body |
| `$TS` E2E cases | `test(`/`it(` calls in `git show 6f1119d1:apps/desktop/e2e/*.test.ts` |
| `$TS` visual baselines | `git ls-tree -r 6f1119d1 apps/desktop/e2e/visual/mac` |
| Gaps marked "confirmed" | read in today's code (file and line given); gaps from handoffs that could not be confirmed are left out |
| Official totals | `cargo xtask trace` (unit 44 ids with gaps), `cargo xtask trace --side e2e` (333 with gaps) |

"Built" means a window or component exists and draws. "Proven" means a real E2E test drives it in the running app.
Neither means "same layout as `$TS`": nothing has been compared with the `$TS` screenshots yet.
