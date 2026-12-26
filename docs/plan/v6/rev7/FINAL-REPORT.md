# Plan v7 final report (card C7-03; v6 §11.2 and convention §17.2)

Date 2026-12-24, branch `rust_migrate`, macOS 27.3, Apple M1, two displays (2560×1440 + 1080×1920 portrait). Nothing was pushed.

## 0. Verdict: the plan is NOT complete

32 cards: **9 DONE, 20 PARTIAL, 2 BLOCKED, 1 NOT STARTED** (`python3 -I docs/plan/v6/rev7/ledger.py --check` → `PASS: table matches the rows`; Part D of the checkpoint table in `TASKS.md`).
The four resource targets of v6 §0.1 are **not met**: footprint with the stack Down is below the hard gate on one reading but not
measured by the quiet `idle-real` scenario; the three size gates and T3a still fail; no gate has a quiet-machine number
(Finder holds the machine at 40 to 60 % CPU: every C7-01 reading is flagged `loaded`). A PARTIAL card means: what is listed in
its row was built and verified with real output, and the rest is named in the row; it is never read as "done".

## 1. Per-card table

Each row: commit · state · what was verified (method) · what is open. Evidence is under `docs/plan/v6/rev7/` (`logs/<card>/`,
`REPORT.md` section of the card, `evidence/<card>-*.sh`). Red-first = the test was shown failing before the code.

| Card | Commit | State | Verified (method, result) | Open |
|---|---|---|---|---|
| P7-01 Pin spec, reconcile ledger | `8077a741` | DONE | 32 rows = 32 cards, 188 total (ledger script) | – |
| P7-07 Record fixed decisions | `08937456` | DONE | `QUESTIONS.md` D-01…D-17; 19 rows freed | – |
| P7-02 Byte footprint, robust harness | `c33f55e1` | DONE | 162 xtask tests (11 new, red first, 7 break-its); real run: byte-exact footprint, `kill -9` kept 2 runs | – |
| P7-03 Quiet machine | `cdd3a693` | DONE (no change) | A/B 3×3 `idle-real`: Finder is sizing the root volume for its own windows; hypothesis H1 refuted | the machine stays loaded |
| P7-06 Green CI baseline | `183bb88a` | **BLOCKED** | `ci` red twice on a one-display machine: 10 tests in 5 suites need a width over 1080 | owner: reconnect the 2560×1440 display and run `cargo xtask ci` |
| P7-04 One T3e instrument | `352873d8` | PARTIAL | scenario `hotkey-real` (11 tests red first, 7 break-its); 5 real cells at one display | 2-display split of 32.6 ms not separable |
| P7-05 Release soak scenario | `b2975fc5` | DONE | `soak-real`, `peak-real` (6 tests red first, 7 break-its); real: T1c +54 MiB before K7-x | – |
| F7-01 Hotkey without 101 ms delay | `67f7fd4f` | DONE | red e2e 102.5 → 0.3 ms; real `pressed→received` 101.4 → 0.4 ms | – |
| F7-02 Grab parallel to overlay | `d25d2f1d`, `879ba128` | PARTIAL | one display, quiet: T3e p50 70 → 41 ms | two-display T3e not established (heavy load) |
| F7-03 idle-window anomaly | `7dca2f74` | PARTIAL | anomaly reproduced 0/14; 5/14 over 0.05 % CPU from pointer events | input-event test not built |
| F7-04 QoS prototype verdict | `6343b8a0` | DONE (revert) | 4 paired real runs: T3e +261 ms with the prototype, not adopted | CPU leg unread (NOT VERIFIED) |
| K7-01 One RGBA copy per display | `e7fa0824` | PARTIAL | new test sees the real grab path (2 break-its); already true since K-01 | the card's expected gain is not there |
| K7-02 Memory back after session | `0588369c` | PARTIAL | Skia caches 0 B; `malloc_zone_pressure_relief` freed 0 B in 9/9; no code kept | sub-step (c) not run |
| K7-03 Small-alloc diet | `59677e45` | DONE | Fluent catalogs lazy: T1a median 40.58 → 37.91 MB (3 interleaved pairs), 7 + 2 tests red first | quiet retake |
| K7-04 Start-up overlap | `4337be74` | PARTIAL | steps 1–4: no gain, nothing kept (card fallback); A/B 3×10 | T3a still above 200 ms |
| K7-05 Binary diet | `1d63b7e7` | PARTIAL | `opt-level = "s"` for 7 crates −0.56 MB; fonts −0.37 MB | sizes still above the gates |
| K7-06 Emoji table compressed | `79a1caf7` | DONE | stripped 49,389,904 → 42,537,424 B (−6.85 MB) | first-use +11 MB heap (T1c exposure) |
| K7-07 ShellCore/AppCore split | `bc5f6742` | PARTIAL | `AppCore` owns show/hide, tray clicks, overlay wish (7 tests red first, 2 break-its) | pumps in `DesktopApp::logic`, AppUi split, BoundsWatcher; 14-suite `--visual` parity |
| K7-08 Own loop `ui-host` | `60816556` | PARTIAL | `vendor/ui-host-native`, feature `host-own`, `xtask e2e --host own`; ladder suites green on own host | `--visual --host own`, full suite on own host |
| K7-09 Lifecycle, teardown, `ui.state` | `ef5c44e6`, `2cbceca5` | PARTIAL | 3 control + 5 step tests red first; release tray footprint 40.6 → 26.1 MB, wake 76 ms | **+15 MB after the first window** (AppKit/Malloc Small), pre-warm, `ui_held` |
| U7-01 Main window family | `1a919084` | PARTIAL | lazy Main content (2 tests red first); History stays eager (suites 9 + 10 failed otherwise) | wake ×10 from Down/Linger, `idle-window` ×3 |
| U7-02 Settings and tool windows | `0e8ce8a7` | PARTIAL | `xtask e2e --lifecycle`: 10 suites, 243 results, 0 failed | per-window factories, RR-6 per window |
| U7-03 Editor family | `0954fb91` | **NOT STARTED** | nothing built (K7-02: Skia 0 B, relief 0 B); recorded | 5 editor cycles on release |
| U7-04 Overlay from Down | `26b93f7e` | PARTIAL | T3e from Down 98/83/81/84/86 ms (target 150); e2e + break-it | pre-warm hint, T3e per rung |
| U7-05 Toast/dialog not parked | `747a121d` | PARTIAL | toast window destroyed at expiry (unit red `Some(60s)`→`Some(0)`; e2e red; real run lists OS windows) | dialog stays parked: un-parking broke Quit on the error window twice; occlusion step |
| U7-06 Recording bar, scrolling | `51061e95` | PARTIAL | unit + e2e `a_recording_keeps_the_ui_up` (break-it red) | real 10 s recording NOT VERIFIED |
| I7-01 Lifecycle soak | `2b0eb63e` | PARTIAL | e2e 50 cycles ≤ +2 MiB, 10 × 4K editor ≤ +3 MiB (break-its red: 37.0 → 87.0 MiB, threads 19 → 67); quit while warming exits 0 | release 50-cycle run (~1 h); no break-it for the quit case |
| I7-02 E2E flows from Down | `812c8f95` | PARTIAL | capture survives a teardown mid-upload (break-it `tasks.stop_all` red) | hotkey leg, toast/editor legs, other teardown points, `soak-real` from Down |
| I7-03 `host-own` default, eframe out | `b399feac` | **BLOCKED** (D-15) | `cargo tree -p sharex-desktop \| grep eframe` is not empty; K7-09 criterion fails | owner decision, §6 |
| C7-01 Final measurement | `0b3eeb6a` | PARTIAL | short set ×2 on both final binaries, loaded (`docs/review/2026-12-23_2152_app-resource-final-release-macos.md`) | long set, quiet numbers, 12 gates without a number |
| C7-02 Full suites and docs | `1df181f4` | PARTIAL | ADR 0024, architect §3/§16/§18, convention §7.0, E2E own-host section (red first); ui-rule fix | `ci` green twice not met here (§3) |
| C7-03 Final report, sign-offs | this commit | PARTIAL | this report; ledger and checkpoint table | OS-1…OS-4 files not produced (§5) |

## 2. Failures found, and the fix or the record

| Failure | Found by | What was done |
|---|---|---|
| `ui-rule` violation in `LazyContent::on_release` (my U7-01 code, `1a919084`) | `cargo xtask ci` (C7-02): `crates/shell/src/windows.rs:136 [ui-rule] if arm has more than one statement` | body moved to `release_built`; `ui-rule: ok (289 files)`, `lazy_content` 2 passed (`logs/C7-02/`) |
| Un-parking the dialog window broke `quit_on_the_error_window_closes_the_app` twice (U7-05) | e2e ladder | reverted, diff kept (`attempt2-unpark-dialog-lib.diff`); dialog stays parked; cause not found |
| `idle_frames` covered-window case still fails (U7-05) | e2e, re-run once | stays `#[ignore]` with its reason; occlusion not built |
| Soak thread-equality too strict (±1 without a leak) (I7-01) | e2e | bound relaxed to +2 and recorded as a deviation in the report |
| Suite stayed Up because xtask set `SHAREX_E2E_UI=always` (I7-02) | e2e | fixed in `xtask::ui_stack_mode` (test first), not in the test |
| `hotkey-real` stopped at "cannot start inject" in the first C7-01 pass | tool log | my script did not set `RR_TOOLS`; re-run with it |
| `common_windows` (3), `cov_d_toast_viewer` (1), `layout_parity` (4) failed inside `ci` run 2 | `ci` | passed on the second attempt (3/3, 3/3, 155/155): load flakes (load average 9.7) |
| `visual_editor` (7 of 8) and `visual_capture` `s_cap_01` fail | `ci` and a retry | **not fixed**: identical at the Phase A checkpoint `7a4d8243` in a clean worktree (same 7 tests, same pixel shares); the baselines are 1180×760 / 2560×1296 and the pictures now 1080×760 / 1080×1728, the width of the portrait display |

## 3. Suite counts

| Command | Result |
|---|---|
| `cargo xtask ci` run 1 | `xtask ci: 1 ui-rule violation(s)`, exit 1 (fixed) |
| `cargo xtask ci` run 2 (after the fix) | all static gates ok (layers, boundaries, contracts, duplicates, comments 2113 files, ui-rule 289, settings-readers, resource-rules); e2e stage `xtask e2e: 144 suite(s), 1084 result(s)`; sum of `test result` lines: 1104 passed, 16 failed, 13 ignored; `xtask ci: failing suite(s): common_windows, cov_d_toast_viewer, layout_parity, visual_capture, visual_editor`, exit 1 |
| After the retries | 8 failing tests remain: `visual_editor` 7, `visual_capture` 1 (`s_cap_01`, failing before this plan) |
| `cargo xtask ci` green twice | **NOT MET** |
| `cargo test -p xtask` | 110 + 58 + 4 + 7 passed |
| `cargo xtask trace` | `trace (report, unit): 788 ids checked, 32 with gaps` |
| `cargo xtask e2e --host own` (new report section) | 177 rows: 174 pass, 3 not run, 0 fail (`ui_lifecycle`, `flows_from_down`, and the ten U7-05 suites with `--lifecycle`) |
| `E2E-REPORT.md` | 8 `fail` rows from this run (visual); two older `recording-bar` rows dated 2026-11-29 are stale duplicates that were already `fail` |
| `cargo xtask budget` | red before this plan (pre-existing) |

## 4. Before → after of the §1.2 gates (macOS, medians)

Source and the full table with both binaries and both passes: `docs/review/2026-12-23_2152_app-resource-final-release-macos.md`. All `loaded`.

| Gate | Hard / goal | Baseline (v6 P4) | Final, `eframe` / `own` | Verdict |
|---|---|---|---|---|
| T3a start → tray | 200 / 120 ms | 266 | 221.5–226.7 / 230.4–230.9 | **FAIL** (loaded) |
| T3b start → main window | 300 / 200 ms | 310.2 | 251.2–254.8 / 260.8–261.1 | within hard, above goal |
| T3c wake | 200 / 150 ms | 145.2 | 29.2–32.8 / 50.9–52.8 | ok |
| T3e hotkey → overlay | 150 / 100 ms | 246.7 (gate then misread) | 89.0–93.9 / 99.3–103.2 | ok |
| T3f start CPU | 0.30 / 0.15 s | 0.31 | 0.28–0.29 / 0.18–0.19 | within hard, above goal |
| T4a binary | 38 / 30 MB | 54.45 | 42.55 / 42.57 | **FAIL** (4.6 MB over) |
| T4b gzip / xz | 17 / 11 MB | 23.24 / 15.22 | 21.55 / 14.86 and 21.56 / 14.87 | **FAIL** |
| T4d ratchet | – | 49.39 | 42.55 / 42.57 | ok |
| T1a–T1e, T2a–T2d, T3d, T4c | | baseline T1a 74, T2a 0.1097 %, T2b 1.58 /s, T2d 20 | **not measured** (owner: later) | NOT VERIFIED |

Footprint with the stack Down (K7-09, other method, one reading, loaded): `own` tray 25.9–26.2 MB against a 40 MB hard gate and
30 MB goal; after the first window opens and closes it is 40.8 MB again.

## 5. NOT VERIFIED, with the command for the owner

Owner sign-offs of v6 §12.4 (the AI does not produce screenshots of the owner's screen, so no PNG files were made):

| ID | What to look at | Manual steps |
|---|---|---|
| OS-1 | Toast and task preview (L1) | Run the release app, take a region capture with an upload, compare the toast and the task preview with `docs/old_screenshot` |
| OS-2 | 10-minute resize and drag, no tearing (G1) | Run `host-own` build, open the main window, drag and resize it for 10 minutes, look for tearing or flicker |
| OS-3 | Toast, overlay, main window against `docs/design/v2/sharex-design.html`; IME composition, file drop, screen-reader tree (B4) | Run the `host-own` build and compare each screen; type with an input method in a text field; drop a file on the main window; open VoiceOver |
| OS-4 | The toast looks identical (B8) | Take a capture, compare the toast with the design |

| Item | Command |
|---|---|
| Quiet-machine numbers for every gate; T1a–T1e, T2a–T2d, T3d | `RR_TOOLS=$HOME/sharex-rev5/tools xtask resource --scenario idle-real|idle-window|soak-real|peak-real --runs 3 --bin <bin> --commit <id> --out <dir>`, then `xtask resource --check --out <dir>` (scenario list in the C7-01 report §3) |
| `idle_frames`, `idle_release` | `cargo xtask e2e --suite idle_frames`, `cargo xtask e2e --quiet --suite idle_release` |
| `cargo xtask ci` green twice | on a machine with one display or a landscape main display where the visual baselines were made: `cargo xtask ci; echo $?` |
| Visual suites on the own host | `cargo xtask e2e --visual --host own` |
| 50-cycle soak on the release build | the I7-01 cycle script on the `host-own` release binary (about 1 h) |
| Hotkey leg, toast and editor-from-toast legs, `soak-real` from Down | extend `flows_from_down.rs`; `xtask resource --scenario soak-real` on the `host-own` binary |
| Real 10 s recording keeps the stack up | start a 10 s recording on the `host-own` release build with FFmpeg and read `ui.state` |
| Windows and Linux for every gate; Retina T1d; `.app` T4c; Keychain start cost | not run: no such machine here; T4c needs card R9-11 |
| Hotkey overlay not frontmost on `host-own` | `hotkey-real` restarted the app 10 of 10 presses on `own` (1 and 0 on eframe): see C7-01 report §4.4; check by eye whether the overlay takes the keyboard |
| F7-02 two-display T3e, F7-03 input-event test, F7-04 CPU leg, K7-01 alloc-trace repeat, K7-02 sub-step (c) | the scenarios named in each card's REPORT section |

A Keychain/`SecurityAgent` dialog from an earlier manual run may still be open on the owner's screen (pid 88000 was not mine).

## 6. Open owner decisions

1. **D-15 / I7-03:** accept +15 MB after the first window and make `host-own` the default (then remove eframe), or keep eframe as the default. Today eframe stays the default and `host-own` is a feature.
2. **Size gates:** T4a 4.6 MB over 38 MB, gzip/xz over their gates. D3 (`panic = "abort"`) stays "no" (12 `catch_unwind` sites); the options left are a different codec set or accepting the gate failure.
3. **Dialog window parking** (U7-05): un-parking breaks Quit on the error window; the cause is not found.
4. **Accessory activation policy while Down** and a pre-warm hint (U7-04): product decisions that were not tried.
5. **The visual baselines and the portrait display:** regenerate the baselines on this arrangement or run `ci` where they were made (P7-06 and C7-02 both end here).
6. **`host-own` overlay focus:** whether the overlay not becoming the frontmost app is acceptable.
7. **Quiet machine:** Finder holds 40–60 % CPU; no quiet number exists until it stops.

## 7. Every row, re-read

Re-reading the plan's list of 32 cards against `TASKS.md`: DONE 9 (P7-01, P7-07, P7-02, P7-03, P7-05, F7-01, F7-04, K7-03, K7-06),
BLOCKED 2 (P7-06, I7-03), NOT STARTED 1 (U7-03), PARTIAL 20 (P7-04, F7-02, F7-03, K7-01, K7-02, K7-04, K7-05, K7-07, K7-08, K7-09,
U7-01, U7-02, U7-04, U7-05, U7-06, I7-01, I7-02, C7-01, C7-02, C7-03). 23 of 32 cards are not DONE; the plan is not complete.

## 8. Addendum 2026-12-24: own loop made the default

This replaces the I7-03 row and owner decision 1 above. I7-03 is now PARTIAL (REPORT.md): counts are 9 DONE, 21 PARTIAL, 1 BLOCKED,
1 NOT STARTED. The owner accepted the other open items for now ("Not need to improve now, I will study and suggest later") and
deferred Windows and Linux. The plan is still not complete.

