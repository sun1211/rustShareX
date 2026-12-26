# Plan v8: project structure and performance

Source: read-only review of `rust_migrate` at `afd404f6`, 2026-12-24. **Status: proposed, nothing implemented.**
Method for every performance card: [`PERF_RESOURCE_METHODS_v8.md`](PERF_RESOURCE_METHODS_v8.md) (measure, red test, smallest
change, break-it, A/B, keep or revert).

## 1. Verdict

The crate split is good and stays. Three problems need work:

1. Translations never reach the user: the app runs only in English.
2. The full settings document is converted 11 times on every pass of the app's logic.
3. `apps/desktop` has grown into a second home for feature logic, so wiring is not central.

Most of the "too many files" feeling comes from plan logs and evidence, not from code.

## 2. Findings

| ID | Finding | Evidence | Confidence |
|---|---|---|---|
| F1 | Settings offers 29 languages plus Automatic; choosing one changes nothing | 756 translated `.ftl` files in git; the app adds only `en` catalogs; `I18n::set_language` has no caller outside tests; `compose.rs:249` lists only `en` | Confirmed in code |
| F2 | 11 whole-document settings conversions per pass | 8 hooks from `tool_options.rs:95`, plus `recent_settings.rs:82`, `capture_options.rs:167`, `runtime_settings.rs:472` | Confirmed in code; cost measured (§3) |
| F3 | A silent start probably builds a window and GPU stack, then drops it | The loop starts in `Warming`, never `Down` (`vendor/ui-host-native/src/native/wgpu_integration.rs:189`) | Read from code; the possible gain is not measured |
| F4 | `apps/desktop/src` is about 14,900 lines, while `architect.md` §4 says apps never "contain behaviour" | `app.rs` 2,055 lines; `show()` in `lib.rs` about 500 lines | Confirmed |
| F5 | One new feature with a window can touch the catalog, `compose.rs`, `lib.rs`, `app.rs`, a `*_host.rs` and a settings hook | Wiring code read | Confirmed |
| F6 | No gate covers active use | `xtask/budgets/resource.toml` has idle, latency and size rows only; F2 went unseen in v6 and v7 | Confirmed |
| F7 | Stale docs mislead AI agents | `architect.md:20` "No Rust code exists yet"; `CLAUDE.md:38` "this branch is docs only" | Confirmed |

## 3. Cost of F2

Throwaway release benchmark on the default 23,280-byte `ApplicationConfig`; three runs, median of 2,001 calls each, Apple M1,
machine loaded (load average about 15).

| Conversion | Calls per pass | Time per call | Allocations per call |
|---|---|---|---|
| `tool_options::plain` (write text, parse again) | 8 | 111–119 µs | 975 |
| `sx_sharex_json::from_value` | 2 | 117–127 µs | 975 |
| `serde_json::to_value` | 1 | 54–60 µs | 952 |
| **Per pass** | **11** | **about 1.2 ms** | **10,702 (1.7 MB)** |

This is a sum of isolated calls, not a measurement inside the app. A real user's document is larger. It is not an idle cost.

## 4. Structure today

| Group | Tracked files | Decision |
|---|---|---|
| Plan logs, evidence, handoffs, parity captures | 2,226 (60 MB, 40 % of the tracked size) | Archive (S4) |
| Rust code | 2,169 (about 351k production lines, 259k tests and tooling) | Keep |
| Translations | 792, English included | Keep, and load them (S2) |
| Old and new screenshots | 355 | Keep until UI parity is signed off |
| `spikes/g0-ui-lifecycle` | 11 | Remove (S4); the result is in ADR 0024 |
| `web/` and `glow` in `vendor/ui-host-native` | about 6,300 lines | Keep by default: removal makes egui updates harder to compare |

**Independence is strong.** No feature crate uses another, `cargo xtask layers` enforces it, and only about 600 lines are identical
functions in several crates. Do not merge the small crates: it saves few files and weakens the boundaries.

**Central control is half done.** State changes go through one dispatcher. Wiring and settings sync do not have one owner.

## 5. Cards, in order

### S1 · Settings sync service (fixes F2)

- **Do:** one service in the desktop app watches `SettingsDocs.revision`, converts the document once per change and gives the result
  to each subscriber. `editor_host.rs:349` already uses the revision this way.
- **Watch out:**
  - `tool_options` hooks also write tool edits back, so an unchanged revision alone is not a reason to skip.
  - `recent_settings` also follows `RecentState.revision`.
  - `runtime_settings` retries a refused `tasks.configure` on the next pass; keep the retry.
- **Tests first:** N passes with no change do 0 conversions; one edit does 1; tool edits are still saved; a refused command is retried.
- **Done when:** the tests were seen red, then green; per-pass time and allocations are recorded before and after.

### S2 · Load translations (fixes F1)

- **Do:** embed the catalogs compressed (2.1 MB raw), parse only the chosen language with `en` as fallback, and apply it at start
  (the setting is already marked "restarts"). `Automatic` follows the OS language.
- **Watch out:**
  - The tray and native menus are built at start from catalogs that are parsed at once.
  - Right-to-left and complex scripts (Arabic, Persian, Hebrew, Hindi, Thai) depend on ADR 0013, still Pending.
  - The binary is already over its size gate, and the ratchet T4d allows only 0.1 MB of growth.
- **Tests first:** a start with German shows German text in the main window and the tray; a missing key shows English.
- **Done when:** every offered language loads, or an unsupported one is not offered and is recorded as a parity gap.

### S3 · Silent start in `Down` (experiment for F3)

- **Hypothesis:** not building the window and GPU stack on `-silent` shortens start to tray. Window and GPU set-up was 177 of 225 ms on
  the old eframe loop. AppKit and winit start-up is inside that number and stays, so the gain is smaller than 177 ms.
- **Do:** A/B `start-silent`, interleaved, 10 runs per side, on the current loop.
- **Watch out:** the shell is built in the loop's creator, which needs an egui context. These cases still need a window: no tray icon,
  the start screen, onboarding and start-up errors.
- **Done when:** a gain is measured and kept, or the change is reverted and the reason recorded.

### S4 · Archive and clean up

- **Do:** move logs, evidence, handoffs and captures of finished plans to an archive branch or release asset; keep plans and final reports.
  Remove the spike. Correct the two stale lines (F7).
- **Watch out:** `xtask/tests/resource.rs:1451` includes two files of `docs/plan/v6/rev5/evidence`; move them to `fixtures/` first.
  Kept reports link to evidence, so add one note with the archive location. The 159 MB git history does not shrink.
- **Done when:** the archive can be opened, the `xtask` tests pass and no kept code path points at a moved file.

### S5 · Features declare their own UI (fixes F4, F5)

- **Do:** each feature gets one `install_ui` that registers its windows, strings and settings binding; the desktop app loops over the list.
  Split `app.rs` into tray, window lifecycle, launch questions and window registration. Move the common widgets of `actions-toolbar`,
  `print`, `tools-image` and `tools-screen` (about 1,300 lines of `widgets.rs`) into `ui-kit`.
- **Watch out:** move one feature per commit with no behaviour change. The history windows must stay eagerly registered: they remember
  the request they followed.
- **Done when:** a new feature window needs its own crate, one catalog line and its window kind; the layer checks and layout tests pass.
- **Timing:** before the v8 studio work adds more windows and hooks.

### S6 · Close the measurement gaps (F6)

| Gap | Add |
|---|---|
| No active-use metric | CPU time and allocations per pass, with a gate; take the baseline before S1 |
| Editor move (< 8 ms) and 4K region to clipboard (< 300 ms) are only in `architect.md` §16 | Rows in `resource.toml` and scenarios that fill them |
| The 26 MB tray footprint is one reading on a loaded machine | 3 `idle-real` runs; provisional until then |
| 11 of 20 gate rows have no final number | One quiet-machine session; commands in `docs/review/2026-12-23_2152_app-resource-final-release-macos.md` §3 |

## 6. Targets still open

| Target | Now | Next step |
|---|---|---|
| Start to tray ≤ 200 ms | about 230 ms (loaded) | S3. Threaded composition and Metal-only were tried with no gain |
| Memory after the first window | +15 MB | Owner decision O2 |
| Binary ≤ 38 MB | 42.6 MB | Owner decision O1 |
| Eager window contents | 22 eager registration calls in the desktop app, 2 lazy | Measure one lazy group before changing more |

## 7. Owner decisions

| ID | Question | Recommendation |
|---|---|---|
| O1 | Close the 4.6 MB size gap how? `panic = "abort"` saves 7.8 MB but a panic in one job would end the app | Keep "no" for `abort`; drop a large dependency or raise the limit |
| O2 | Try the accessory activation policy while no window is open? It changes Dock and menu bar behaviour | Experiment only, then decide |
| O3 | Archive the logs to a branch or to a release asset? | Branch: simplest to browse |
| O4 | Languages that cannot be drawn correctly yet: hide or show? | Hide until ADR 0013 is settled |

## 8. Not verified

- The app, the test suite and the resource scenarios were not run for this review. Gate numbers come from the v7 reports.
- `PLAN_v8_recordly_studio.md` was not reviewed.
- Windows and Linux: nothing measured.
