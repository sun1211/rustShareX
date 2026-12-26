# App resource gates on the final release binary, macOS (plan v7 card C7-01)

**Status: PARTIAL.** The short half of the §11.3 set ran twice on both final release binaries. The long half (idle, soak, peak,
window cycles, `idle_frames`, `idle_release`) did not run, by the owner's decision of 2026-12-23 ("not take long time testing
at the moment … we can re-verify all after all"): it is NOT VERIFIED below, with the exact commands. **Every number here is
flagged `loaded`** (decision D-03): the machine was never quiet (Finder 48 to 63 % CPU all the time, a Chrome helper, `rustc`
and `cargo-clippy` of other work, load average 4.8 to 6.8). A `loaded` number is a reading, not a gate verdict: it can only
make a time look worse than on a quiet machine, so a `loaded` FAIL on a time is not final, a `loaded` ok is.

## 1. What was measured

| Item | Value |
|---|---|
| Machine | Apple M1, macOS 27.3, two displays (2560x1440 main + 1080x1920), AC power |
| Sources | commit `b399feac` (`rust_migrate`), release profile, `CARGO_TARGET_DIR=$HOME/sharex-v7-target` |
| Binary `eframe` (the default build) | `$HOME/sharex-v7-bins/sharex-desktop-c701-eframe`, 42,553,968 B |
| Binary `own` (`--features host-own`) | `$HOME/sharex-v7-bins/sharex-desktop-c701-own`, 42,570,544 B |
| Tool | `$HOME/sharex-v7-bins/xtask-P705 resource --scenario <s> --runs <n> --quiet-wait 0 --quiet-window 3 --bin <bin> --commit c701<own\|eframe> --out <dir>` with `RR_TOOLS=$HOME/sharex-rev5/tools`; `--quiet-wait 0` is one look at the load, then the run is taken and flagged (D-03: "work never waits longer") |
| Scenarios | `size` x1, `start-silent` x10 (T3a, T3f), `start-window` x10 (T3b), `wake-main` x10 (T3c), `hotkey-real` x10 (T3e), each run twice (pass 1 and pass 2) on each binary |
| Evidence | `docs/plan/v6/rev7/logs/C7-01/`: `<binary>/` and `pass2/<binary>/` (`*.json`, `report.md`), `check-<binary>-pass<n>.txt` (the `resource --check` output), the scenario logs, `progress*.txt` |

The first `hotkey-real` attempt of pass 1 stopped at "cannot start inject" (my script did not set `RR_TOOLS`); the scenario was
run again on both binaries with it set, and the pass 1 logs and results of `hotkey-real` are from that second start. Pass 2 had it set from the start.

## 2. Result, final release binary, medians

Gates are `xtask/budgets/resource.toml` (hard / goal). "Baseline" is the v6 P4 table (`docs/plan/v6/app-resource-baseline-release-macos.md`,
rev 4 build). "Phase A" is the short pass of the checkpoint (`docs/plan/v6/rev7/REPORT.md`, K7-06 binary, 2026-12-23). Two numbers in a cell are pass 1 / pass 2.

| Gate | Hard / goal | Baseline | Phase A | `eframe` final | `own` final | Verdict | If FAIL: owner of what is left |
|---|---|---|---|---|---|---|---|
| T3a start → tray ready | 200 / 120 ms | 266 | 244.2 | 221.5 / 226.7 | 230.9 / 230.4 | **FAIL** (loaded) both | K7-04, K7-05 (nothing kept); see §4 |
| T3b start → first frame of the main window | 300 / 200 ms | 310.2 | 266.2 (max 347.6) | 251.2 / 254.8 (max 361.3 / 343.4) | 261.1 / 260.8 (max 379.3 / 329.3) | median ok vs hard; above goal; worst run above 300 (loaded) | K7-04, K7-05 |
| T3c wake of the main window (second launch to first frame; tray only, window never opened) | 200 / 150 ms | 145.2 | 27.6 | 32.8 / 29.2 | 52.8 / 50.9 | **ok** (loaded) | |
| T3e hotkey → overlay first frame, 2 displays | 150 / 100 ms | 246.7 (corrected gate 150 / 100) | 91.3 | 93.9 / 89.0 | 103.2 / 99.3 (max 144.8 / 195.1) | **ok** vs hard (loaded); `own` pass 1 is 3.2 ms above the goal | U7-04 for the `own` max above 150 |
| T3f CPU time, start to +5 s | 0.30 / 0.15 s | 0.31 | 0.40 | 0.28 / 0.29 | 0.18 / 0.19 | **ok** vs hard, above the goal (loaded) | |
| T4a stripped binary | 38 / 30 MB | 54.45 | 42.54 | 42.55 / 42.55 | 42.57 / 42.57 | **FAIL** (not affected by load) | K7-05, K7-06 (4.5 MB left); D3 stays "no" (D-05) |
| T4b gzip -9 | 17 / 14 MB | 23.24 | 21.55 | 21.55 / 21.55 | 21.56 / 21.56 | **FAIL** | same |
| T4b xz -9e | 11 / 9 MB | 15.22 | 14.86 | 14.86 / 14.86 | 14.87 / 14.87 | **FAIL** | same |
| T4d size ratchet | ≤ last committed | 49.39 | 42.54 | ok | ok | **ok** | |

`resource --check` over each result set (`check-*.txt`) prints exactly: `FAIL T3a`, `warn T3b`, `ok T3c`, `ok T3e` (`warn` for `own` pass 1),
`warn T3f`, `FAIL T4a`, `FAIL T4b-gzip`, `FAIL T4b-xz`, `ok T4d`, and `skip … not measured` for the other 12 gates, and exits non-zero
because of the FAIL lines.

### Second pass within ±10 %

| Gate | `eframe` pass 1 → 2 | Difference | `own` pass 1 → 2 | Difference |
|---|---|---|---|---|
| T3a | 221.5 → 226.7 | 2.3 % | 230.9 → 230.4 | 0.2 % |
| T3b | 251.2 → 254.8 | 1.5 % | 261.1 → 260.8 | 0.1 % |
| T3c | 32.8 → 29.2 | **11.0 % (over ±10 %)** | 52.8 → 50.9 | 3.7 % |
| T3e | 93.9 → 89.0 | 5.2 % | 103.2 → 99.3 | 3.8 % |
| T3f | 0.28 → 0.29 | 3.6 % | 0.18 → 0.19 | 5.6 % |
| T4a | 42.554 → 42.554 | 0.0 % | 42.571 → 42.571 | 0.0 % |

One of 12 pairs is outside ±10 %: `eframe` T3c, a 3.6 ms difference on a value 120 ms under its hard gate on a loaded machine; its verdict does not depend on it.

## 3. What is NOT VERIFIED here, with the command

These gates have no C7-01 number. They need the machine quiet (no Finder load); run on each binary with
`RR_TOOLS=$HOME/sharex-rev5/tools $HOME/sharex-v7-bins/xtask-P705 resource --scenario <s> --runs 3 --bin <bin> --commit <id> --out <dir>`
(then `resource --check --out <dir>`):

| Gate | Scenario / command | Last number we have (other card, other method) |
|---|---|---|
| T1a, T1b footprint of the tray | `idle-real` (3 runs) | K7-09 `own` tray (no window), one reading, loaded: 25.9 to 26.2 MB; `eframe` K7-06 A/B: 36 to 41 MB at +30 s |
| T1c growth after a session | `soak-real` (3 runs) | K7-09: after the first window opens and closes the `own` footprint is 40.8 MB again (+15 MB) |
| T1d footprint, main window open | `idle-window` (3 runs) | not re-measured since the baseline (72 MB) |
| T1e 50 window cycles | no `resource` scenario fills it; the e2e case `fifty_open_close_cycles_grow_at_most_2_mb` (`cargo xtask e2e --host own --lifecycle --suite ui_lifecycle`) is the check; the release-build 50-cycle run (about 1 h) was not done | I7-01: bound of +2 MiB held in the e2e build |
| T2a, T2b, T2d CPU, wake-ups, threads | `idle-real` (3 runs) | baseline 0.1097 %, 1.58 /s, 20 threads |
| T2c frames in 5 s, window open, no input | `cargo xtask e2e --suite idle_frames` (default host) and `cargo xtask e2e --host own --suite idle_frames` | U7-05: `idle_frames` 9 passed 2 ignored (covered-window case still fails, `#[ignore]`) |
| T3d idle to active, UI up (linger) | no `resource` scenario fills it (`xtask/src/resource/mod.rs`, "Gates not filled by a run here"); the e2e case `ui_lifecycle` reads the state, the time of a wake from Linger is the `wake-main` second-launch reading taken inside the 60 s linger | K7-09 / U7-01: wake of the main window from Down 75 to 110 ms (loaded) |
| T4c app bundle | `.app` package build (card R9) | none |
| `idle_release` | `cargo xtask e2e --quiet --suite idle_release` | none since K7-08 |
| Peak | `peak-real` (3 runs) | baseline only |

## 4. Findings of this run

1. **T3a is above 200 ms on both builds (221 to 231 ms), loaded.** Phase A said 244 ms, so this is not worse; K7-04 and K7-05 kept nothing
   that moves it, and nothing since did. The number on a quiet machine can only be lower; whether it is below 200 is NOT VERIFIED.
2. **The three size gates fail by the same amount as at Phase A** (T4a 4.6 MB over the hard gate, gzip 4.6 MB, xz 3.9 MB). Nothing in K7-07 to I7-03 changed the binary size; `own` is 16.6 KB larger than `eframe`.
3. **`own` is slower than `eframe` on the three time gates** (medians of the two passes: T3a +4 to +9 ms, T3c +21 to +22 ms, T3e +10 ms), and uses less CPU at start (T3f 0.18 to 0.19 vs 0.28 to 0.29 s). Both are inside the hard gates except T3a. The `wake-main` note printed by the harness ("the app today has no Down or linger state") is stale text; the state measured is "tray only, the main window never opened", which on `own` is the Down state of K7-09 (K7-09 reported 75 to 110 ms for that wake with its own script; this run reads 51 to 53 ms).
4. **Open parity finding, not investigated:** on `own`, `hotkey-real` restarted the app after every press, 10 of 10 in both passes: "the app was restarted 10 time(s) because another app was frontmost after a press (Escape was not typed)". On `eframe` it was 1 restart in pass 1 and none in pass 2. So after the hotkey the overlay of the own host does not become the frontmost application, where the eframe overlay does. The T3e time is measured to the first frame, so it is still a valid number, but each `own` press came from a freshly started app, the `eframe` presses from a running one. Whether a user sees the overlay without keyboard focus on `own` is NOT VERIFIED by eyes; this is a candidate cause for the "visual parity" check of D-15.
5. **No picture and no process was left:** `find $HOME/sharex-v7-runs -type f \( -name '*.jpg' -o -name '*.png' \)` printed 0 after the runs; no `sharex-desktop-c701-*` process remained (`pgrep -fl sharex-desktop` empty).

## 5. Verdict

| Part of C7-01 | Status |
|---|---|
| Final binaries built | DONE (both, `b399feac`) |
| Short set ×2, both binaries, in bytes, 10 latency runs | DONE, flagged `loaded` |
| Quiet runs (D-03) | NOT DONE: the machine never became quiet; every result is `loaded` |
| Long set (idle, soak, peak, window cycles, `idle_frames`, `idle_release`) | NOT VERIFIED (owner decision; commands in §3) |
| Gates with a number | T3a, T3b, T3c, T3e, T3f, T4a, T4b, T4d: 2 FAIL on time and size (T3a, T4a/b), rest ok or warn |
| Gates without a number | T1a-T1e, T2a-T2d, T3d, T4c (12) |

C7-01 is **PARTIAL**: the card's rule "every gate has a number or an §8 entry" is not met for 12 gates, and no gate has a quiet-machine number.
