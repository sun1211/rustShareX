# Target verdict: does the real app reach the four targets of plan v6 §0.1?

Measured 2026-12-19 on the release build of commit `482e40c0` (`bins/p-final`, built with `lto = "fat"`, 49,867,568 B), on this Mac
(Apple M1, macOS 27.3), against `$BASE` (commit `48df4d2a`, measured in `docs/plan/v6/app-resource-baseline-release-macos.md`).
Every number below is copied from the tool output listed in `evidence.md` (the raw output of `cargo xtask resource`, the RR-5 script and the e2e run).

## 1. The answer

| Target | Deciding gates (hard limit) | Result | Verdict |
|---|---|---|---|
| **T1 RAM** | T1a footprint at tray idle ≤ 40 MB | **40 MB** in both sessions, 13 runs pooled: median 40, 3 runs at 41, 41, 44 | **REACHED at the hard gate, with no margin; the goal (< 30 MB) is not reached** |
| **T2 no CPU when idle** | T2a ≤ 0.05 %, T2b ≤ 1 wake-up/s, T2c 0 frames | T2a **0.027 % / 0.003 %** (two sessions), T2b **0.003 / 0.01 per s**, T2c **0 frames** (e2e `idle_frames`) | **REACHED** (the goals ≤ 0.01 % and ≤ 0.2/s are met too in session 2 and in the wake-ups) |
| **T3 below 200 ms** | T3a ≤ 200 ms, T3b ≤ 300 ms, T3c ≤ 200 ms, T3e ≤ 150 ms | T3a **212.6 / 201.1 ms** (40 runs pooled: **212.9**), T3b 272.5 / 273 ms, T3c 155.1 / 126 ms, T3e **235.6 / 236.8 ms** | **NOT REACHED**: T3a and T3e fail; T3b and T3c pass |
| **T4 bundle** | T4a stripped binary ≤ 38 MB | **49.87 MB** | **NOT REACHED** (12 MB over) |

In one sentence: **T2 is reached, T1 is reached only at its limit, T3 and T4 are not reached.**

## 2. How it was measured (and what that leaves out)

- **Build:** `cargo build --release -p sharex-desktop` of commit `482e40c0` (plain release, `-silent` for the tray scenarios, no `-multi`).
- **Harness:** `cargo xtask resource` (`idle-real`, `idle-window`, `start-silent`, `start-window`, `wake-main`, `size`) and `rr5.zsh` (20 real presses of the
  region-capture hotkey, `hotkey_pressed` to `overlay_first_frame`), the same list and run counts as the baseline of E-09.
- **Two sessions, "check and verify again":** session F1 (14:30 to 15:14) and session F2 (15:21 to 16:02), each a full set of new launches. They were run the same
  afternoon on the same Mac and not after a restart of the Mac's apps, so they show repeatability, not independence from the machine's state.
- **Borderline rule (D12):** T1a is within 10 % of its gate, so 7 more `idle-real` runs (20 s windows, footprint only) were added (`sessionF2x`); T3a is within 10 %
  of its gate, so 20 more `start-silent` runs were added (`sessionF3x`). The limits did not move.
- **Empty `HOME`:** every launch had an empty `HOME`, so the app does not read the macOS Keychain (a new build would otherwise stop at a password dialog that only a
  person can answer). The Keychain read at start is therefore **not in these numbers** (NOT VERIFIED, §5).
- **One display:** only the 1080 × 1920 display was on (`displays=1`); the plan's two-display state was not measured.
- **Footprint is reported in whole MB** by `footprint`, so "40 MB" means 39.5 to 40.5.

## 3. The gates, measured (medians with the [min .. max] of the runs; `evidence.md`)

| Gate | Hard / goal | `$BASE` | Final, session 1 | Final, session 2 | Verdict |
|---|---|---|---|---|---|
| **T1a** footprint, tray idle (`idle-real`, n = 3 per session) | 40 / 30 MB | 74 [57..75] | **40 [40..44]** | **40 [40..40]** | **PASS (at the limit)**; pooled with 7 more runs: n = 13, median 40, three runs above 40 (41, 41, 44) |
| T1b footprint at +5 s | 60 / 40 MB | 74 | 41 | 40 | PASS |
| T1c growth after 35 captures (soak) | 3 / 1 MB | 226 (e2e build) | not run on the release build | not run | **NOT VERIFIED on a release build**; the e2e-build soak is **+11.0 MB** (E-17, E-26), above the 3 MB gate |
| T1d footprint, main window open, 90 s | 55 / 45 MB | 72 | 47 | 47 | PASS |
| **T2a** CPU share over 5 minutes | 0.05 / 0.01 % | 0.1097 | **0.0266** [0.0199 .. 0.0532] | **0.0033** [0.0033 .. 0.0764] | **PASS** (the median is the gate; one of three runs in each session was above 0.05 %: 0.0532 and 0.0764) |
| **T2b** wake-ups per second | 1 / 0.2 | 1.58 | 0.0033 | 0.01 | PASS |
| **T2c** frames in 5 s, idle | 0 | not measured | 0 | – | PASS (e2e `idle_frames`, 2 of 2, on this tree; `evidence.md`) |
| T2d threads at idle | 12 / 9 | 20 | 9 | 10 | PASS (goal 9 met in session 1) |
| **T3a** start to tray ready, p50 of 10 | 200 / 120 ms | 266 | **212.6** [202.8 .. 239.1] | **201.1** [189.6 .. 246.2] | **FAIL**; 40 runs pooled: median **212.9**, p95 249.3, 6 of 40 at or under 200 ms |
| T3b start to first frame of the main window | 300 / 200 ms | 310 | 272.5 | 273 | PASS |
| T3c idle to active, UI down | 200 / 150 ms | 145 | 155.1 | 126 | PASS |
| T3d idle to active, UI up | 100 / 50 ms | – | not run | not run | **NOT MEASURED** in the final sessions |
| **T3e** hotkey to overlay visible (RR-5, 20 presses) | 150 / 100 ms | 246.7 | **p50 235.6** (max 252.0) | **p50 236.8** (max 241.3) | **FAIL** (86 ms over) |
| T3f CPU from start to +5 s | 0.30 / 0.15 s | 0.31 | 0.315 | 0.315 | **FAIL** (by 0.015 s) |
| **T4a** stripped binary | 38 / 30 MB | 54.45 | **49.87** | 49.87 | **FAIL** |
| T4b gzip -9 / xz -9e | 17 / 11 MB | 23.24 / 15.22 | 21.80 / 14.57 | same | FAIL |

## 4. What each result rests on

- **T1:** the steps from `$BASE` (74 MB) to 40 MB were, by their own before-and-after runs: the capture warm-up that no longer keeps full-size pictures (E-12, 100 → 51 MB in
  `idle-real` of that time), the memory-mapped system font (−8 MB, E-13), the block allocator (−2 to −3 MB, E-14), then thumbnails and shared buffers (E-17, E-18) for the soak.
  The window-open number (T1d) is 47 MB. The three runs of 13 above 40 MB, and the whole-MB reading, are why the verdict says "at the limit".
- **T2:** threads fell from 20 to 9, the accept thread no longer polls (CPU 0.11 → 0.003 to 0.03 %), no frame is drawn while idle (C2). The two single runs above 0.05 % were not explained.
- **T3:** the start-up profile (`docs/plan/v6/start-up-profile-macos.md`) puts about 130 of the 175 ms before `tray_ready` in eframe, winit, AppKit and Metal (70 ms of CPU and most of the
  69 ms of sleeping), which no card up to E-29 can reach; the work this plan could reach (display list, child processes) gave about 55 ms and about 15 ms. The 236 ms of the hotkey
  press was not profiled in this plan.
- **T4:** 54.45 → 49.87 MB is fat LTO (−5.9 MB, accepted by the owner) net of +1.3 MB for the custom allocator (E-14) and small growth elsewhere. The 9 MB emoji table (owner
  decision D13: kept) and everything else leave the binary 12 MB over the limit.

## 5. What would be needed, and what is not verified

| Gap | What closes it | Status |
|---|---|---|
| T3a 213 → 200 ms and T3e 236 → 150 ms | the own event loop of design B (plan cards B4 to B8, rows E-37 to E-58) that drops eframe/wgpu from the tray path, and a profile of the hotkey path | **NOT STARTED**; needs the owner's G0 sign-off (STOP-6) |
| T4a 49.9 → 38 MB | compress or download the emoji table (−7 MB, declined as D13), `panic = "abort"` (−7.8 MB, D3 = no), Skia features (≤ 0.3 MB) | declined or not worth it; **not reachable under the accepted decisions** |
| T3f 0.315 → 0.30 s | the same start-up work | not reached |
| T1 goal < 30 MB | design B (expected −10 MB or more) | not started |
| Real Keychain read at start | one click of the owner per binary on the first launch | NOT VERIFIED |
| Two displays, Retina, Windows | the other machine states | NOT VERIFIED |
| T1c and T3d on a release build, `--visual`, OS-2 (resize and drag by eye) | a person at the Mac, both displays on | NOT VERIFIED |

## 6. Evidence

`evidence.md` holds the tool output the numbers were copied from (the gate table as `verdict_table.py` printed it, the RR-5 lines, the pooled T1a and T3a runs, the e2e result lines).
**The raw per-run files of the sessions (`cargo xtask resource` output and JSON, the RR-5 files, the e2e log) were kept in `~/sharex-v6-target/logs/phase1/verdict/`, which no longer
exists on this Mac (the folder and the worktree `~/sharex-v6` were removed before the merge into `rust_migrate`), and the copy of this folder in that worktree was never committed
(`.gitignore` line 3, `target-*/`, matched `target-verdict/`; fixed by a negation line).** So the numbers can be checked against the transcript in `evidence.md`, not against the raw
files; repeating the sessions needs the scripts (`verdict_run.zsh`, `rr5.zsh`, `ab_run.zsh`; their steps are in `docs/plan/v6/handoffs/E-09.md` and the plan §13.4). The handoffs
`docs/plan/v6/handoffs/E-*.md` say how each change was proved.
