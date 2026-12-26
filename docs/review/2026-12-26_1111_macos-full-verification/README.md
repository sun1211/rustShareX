# ShareX (Rust) on macOS: full verification

Started 2026-12-26 11:11, commit `e05ab748` (`main`), branch `review/macos-verification`. MacBook with Apple M1, 16 GB, macOS 27.3, two screens
(2560x1440 and 1080x1920). The review itself changed no product code; findings 1-5, M and 11 were **fixed afterwards**, see
[section 8](#8-after-the-fixes). Sections 1 to 7 describe the app before those fixes. Windows and Linux: list only, in [windows-linux-issues.md](windows-linux-issues.md).

"Proven live" means it was made to happen on the release build; "read in the code" means the line was opened but the failure was not run.

## 1. What can go wrong, and what to do

The app is very light when idle and nearly all its tests are green. But its memory grows with every capture, and the release build loses captures in some settings, does nothing for
many tray actions, and has a real encryption fault. The tests do not see these.

| # | Severity | What the user meets | What to do | Proof |
|---|---|---|---|---|
| 1 | **High, security** | "Encrypted" PrivateBin pastes all use the **same key**. Anyone who knows this can read them | Take the key from the system's random source. Treat pastes already sent as public | proven live |
| 2 | **High, data loss** | After-capture task "Save image to file as...": no dialog appears and the picture is never saved | Connect the save dialog, or save to the normal folder when there is none | proven live |
| 3 | **High, data loss** | A recording that was paused is deleted completely when joining its parts fails (for example a full disk). Same for a GIF whose conversion fails | Keep the parts and tell the user where they are | proven live |
| 4 | **High, data loss** | With "Beautify image" on, the picture exists only in memory while the editor is open; a crash loses it | Add `beautify` to the steps that save a recovery copy first | proven live |
| 5 | **High, function** | From the tray (no window open), many commands do nothing until something else wakes the app: recorder bar, video tools, history, upload text, Studio... | Read the "open this window" wishes after the commands ran, or wake the loop once more | proven live |
| M | **High, memory** | The app grows by about 1.4 MB with **every** full-screen capture and gives little back: 25 MB at the start, 160 MB after 80 captures | Find which picture buffers break up the heap and take them from separate memory; check with [growth.py](evidence/growth.py) | proven live |
| 6 | Medium | An upload that takes longer than 100 seconds always fails | No total limit for uploads; limit only the time without progress | proven live |
| 7 | High if it happens | Screens with different scale factors can be placed wrongly when the main screen is not the sharpest one | Test on a mixed-scale pair, then use one scale for position and size | read in the code |
| 8 | Medium | "If the file exists: cancel" counts as saved, then the upload is refused and the picture is gone | Do not count a skipped save as a save | read in the code |
| 9 | Medium | Recovery copies are found at start, but nothing in the app offers to restore them | Add the restore question | read in the code |
| 10 | Medium | Exit during uploads leaves at once, without the question the design asks for | Ask before leaving | read in the code |
| 11 | Low | Custom uploader `{random:a\|b\|c}` always gives the same value | Same fix as 1 | proven live |
| 12 | Low, unproven | If the Keychain cannot be read at start, a later save may remove stored passwords | Do not write secrets after a failed read | plausible |

**Suggested order:** 1, 2, 3, 4, 5, M, 6. The fixes for 1-4 and 6 look local; 5 touches the main loop and needs a test that lets the UI go
down; M needs an investigation first.

### Why the tests stayed green

`cargo xtask e2e` runs every suite except `ui_lifecycle` and `flows_from_down` with the UI held up (`SHAREX_E2E_UI=always`, `xtask/src/e2e.rs:296`).
A real user's app is in the tray with the UI **down**, so finding 5 cannot appear in the normal run.

## 2. Evidence for each finding

**1. Same key for every encrypted paste.** `features/domain/upload/src/engine.rs:429`: `let unit = || 0.5_f64;`, given to the uploaders as their
random source. Two uploads of different runs to a local server both returned the key `#9ecqKYcJhB1zrb1xqEkcF3neFKvmD8sxXEJzTejgdeHV`, with the same
IV and salt, and the text could be decrypted with that constant alone: `{"paste":"top secret note"}`
([log](evidence/upload/local-server-log.jsonl)). It matters because the key is the only secret in such a paste.
The same value also feeds MEGA file keys (`libs/uploaders/src/destinations/files/mega.rs:906`) and the OAuth nonces of Flickr and Photobucket; read
in the code, not run.

**2. "Save as" saves nothing.** 5 s after the capture, and after ending the app:
`pictures and videos on disk = []`, `total=0 onscreen=0` windows ([log](evidence/proofs/saveas.txt)). No file and no dialog means there is nothing to
answer and nothing to recover. Cause: `features/domain/tasks/src/pipeline/image_steps.rs:649` waits for an answer that `tasks/src/ui/window.rs:95`
gives no window for. Rule: convention §11.4, persist first.

**3. Recordings deleted.** FFmpeg was real except that the join step ended with an error. Before:
`ScreenRecording-1.part0.mp4 (511057 B)`, `part1.mp4 (262192 B)`. After stop: `[]`
([join](evidence/proofs/join-fails.txt), [GIF](evidence/proofs/gif-fails.txt)). Good parts existed and the app removed them. Convention §11.4 allows
deleting a partial output "only on abort". Code: `features/domain/recording/src/recorder.rs`, `finish_failed`.

**4. Beautify.** Same crash (`kill -9`) in two settings: with "Annotate" the file `Recovery/capture-1-1798262225475.png (5903595 B)` is left; with
"Beautify" the list is `[]` ([annotate](evidence/proofs/annotate.txt), [beautify](evidence/proofs/beautify.txt)). The first shows the safety net
works, the second that this step is not in it (`tasks/src/policy.rs:12`).

**5. Tray commands wait.** The app in the tray, then `-VideoConverter`; 12 s later `total=0 onscreen=0`. An unrelated `-HashCheck` then opened **both**
windows ([log](evidence/proofs/tray-two-commands.txt)). So the request was kept but nobody looked at it. Cause: `apps/desktop/src/app.rs:1874-1926`
reads the window wishes in `shell.logic()`, then runs the command lines and tray clicks; with no window there is no next pass.
[All 43 commands tried](evidence/proofs/tray-jobs.txt): 27 open their window, 16 do not. All 16 were repeated on a quiet machine, again
nothing ([1](evidence/proofs/tray-jobs-quiet.txt), [2](evidence/proofs/tray-jobs-quiet2.txt), first log above).
Hotkeys take another way (the inbox is read first) and should not be affected: read in the code. A real click on a tray row: BLOCKED after two tries
of my script; by the code it has the same fault.

**M. Memory grows with use.** Tray app, 80 captures in four groups, no window opened: 24.8, 76.0, 102.4, 131.7, 159.9 MB; 75 s later still 138.2 MB
([log](evidence/resource/capture-growth.txt)). Each group of 20 adds 26-29 MB after the first, so it does not level off within 80. The project's own
long-use scenario (35 captures, 5 window cycles) agrees in 3 of 3 runs: **+55 to +60 MB, limit 3 MB** ([log](evidence/resource/soak-real.txt)).
`vmmap` shows 18.6 MB really in use and 104.8 MB "fragmentation" (85 %): the memory is free inside the app but not returned to the system.
So it is mostly not a forgotten object. An older note says `malloc_zone_pressure_relief` returned 0 B (`ui_lifecycle.rs:702`), so that call is not the
fix. This was never measured on a release build before (plan v7: "not measured on release").

**6. 100 s limit.** 150 MB at about 1 MB/s stopped at 1:40.32: `I/O error: request timed out`, 86.7 of 157.3 MB sent
([log](evidence/upload/slow-upload-100s.txt)). The time is exactly the default in `crates/platform/src/native/common/net/http.rs:52`, used for the whole
request. No spec line asks for it on uploads.

**7.** `crates/platform/src/native/macos/support.rs:122-129` multiplies a screen's position by the main screen's scale but its size by its own. Both
screens here have scale 1, so it could not be run.

**8-10, 12.** `tasks/src/policy.rs:35`; no caller of `recovery.restore` in `apps/`; `apps/desktop/src/shell_jobs.rs:149` against
architect §9.12; `features/core/settings/src/store.rs:224`.

**11.** Eight of eight requests sent `c` for `{random:a|b|c|d|e|f|g}`. Spec, `docs/flow/09-custom-uploader.md`: "one at random".

## 3. Resource use

Release build, empty profile. Full table: [report.md](evidence/resource/report.md). The machine was not fully quiet, so times can be a little high.

| State | Memory (footprint) | CPU | Limit | Result |
|---|---|---|---|---|
| Tray, idle, 5 minutes | **25.0 MB** | 0.00 %, 0.02 wake-ups/s | 40 MB, 0.05 %, 1/s | PASS |
| Main window open, idle | 44.9 MB | 0.003-0.013 wake-ups/s | 55 MB | PASS |
| 10 full-screen captures in a row | peak 106 MB, 48 MB after 30 s | 6.8 % over 5 s | none | - |
| Recording 1280x720 at 30 fps | app 57 MB + FFmpeg 87 MB | 2.6 % + 11.8 % | none | - |
| GIF: conversion after the stop | app 58 MB + **FFmpeg 596 MB** | 13.8 % + 44.6 % | none | short, only while converting |
| Editor with a 3840x2160 picture | 246 MB (peak 250) | 0 % without input | none | - |
| 70 s after closing the editor | 68 MB | 0 % | none | does not come back to 25 MB |
| One hotkey capture | peak 81 MB, from 25 MB | - | none | 3 of 3 runs alike |
| Long use: 35 captures, 5 window cycles, 90 s wait | **80-85 MB, +55 to +60 MB** | - | +3 MB | **FAIL**, finding M |

The third-press delay is in the step from window to first picture (77 ms, then 212 ms; [log](evidence/resource/hotkey-real.txt)). Cause not looked for.

CPU is a share of one core. Raw logs: [evidence/active](evidence/active/).

| Speed and size | Measured | Limit | Result |
|---|---|---|---|
| Start to tray ready | 238 ms | 200 ms | **FAIL** |
| Start to main window | 262 ms | 300 ms | PASS |
| Second launch to window, from the tray | 83 ms | 200 ms | PASS |
| Hotkey to capture overlay, 10 real presses | median 88 ms, but presses 3, 6 and 9: **223 ms** | 150 ms | PASS on the median; every third press is over |
| Program file | 37.6 MB | 38 MB | PASS, 0.4 MB left |
| Program, gzip / xz | 19.2 / 13.7 MB | 17 / 11 MB | **FAIL** |
| `ShareX.app` on disk | 46.0 MB (of this, speech program 7.8 MB) | none | builds, signature valid |
| Imaging, 286 benchmarks (`cargo xtask budget`) | 279 inside, 7 more than 20 % slower | 20 % | **FAIL**, see below |

**Imaging.** The 7 were run again: 6 came back inside the limit ([first](evidence/imaging/budget.txt), [again](evidence/imaging/repeat.txt)).
`legacy.Resize` stayed outside: 2.80 and 3.16 ms, accepted 2.20 ms. One millisecond on a Full HD picture is not something a user notices.

## 4. Tests and gates

| Check | Result |
|---|---|
| `cargo nextest run --workspace` | 5,862 of 5,862 pass, 11 skipped ([tail](evidence/tests/nextest-tail.txt)) |
| Doctests | 1 pass, 0 fail |
| Clippy, whole workspace, warnings as errors | PASS |
| Native macOS adapter tests | 39 of 39 pass ([list](evidence/tests/native.txt)) |
| End-to-end cases that need a quiet Mac (5 of the 14 ignored) | 2 pass, **3 fail** ([list](evidence/tests/e2e-quiet.txt)) |
| 19 static gates | 17 pass, **2 fail** ([logs](evidence/gates/)) |
| End-to-end, all 147 suites, real app | 1,132 results after repeats: **1,117 pass, 1 fails**, 14 ignored |


**The two failing gates** are `orig-check` and `trace --check-ports`: `commit 6f1119d1 is not in this clone`. That commit is not on GitHub either
(`couldn't find remote ref`). So `cargo xtask ci`, which `.github/workflows/ci.yml:55` runs, cannot pass from a fresh clone, and nobody can compare with
the TypeScript original. **To do:** push that commit as a tag, or change the gate.

**End-to-end, what still fails**

| Case | Message | Meaning |
|---|---|---|
| `visual_editor`: pinned picture (`s-pin-02`) | `differs from its baseline in 19.12% of pixels`, twice the same | The pinned picture looks different from the saved reference. The owner has to look: a change of the app, or an old reference |
| `idle_release`: app returns to its start size | `after 7 captures and 90 s the footprint is 6.0 MB over its start`, limit 3 | fits finding M |
| `idle_release`: 5 editor sessions | `grew the footprint by 14.0 MB`, limit 5 | memory is kept after the editor too |
| `idle_frames`: toast fade | `48 frames in 2 s with a median gap of 42 ms; 33 ± 5 ms was expected` | small: the fade is a little uneven; other apps were running |
| `editor_start_and_dialogs`: Upload (normally ignored) | `Timed out waiting for upload request` | The editor said "Image is uploading.", but nothing reached the test server. Either a real fault or an unfinished test: NOT VERIFIED |

The 50-cycle window test failed once with one open file too many (45, then 46) and passed on two repeats. Threads stayed at 16, so there is no thread leak.
The ignored "run actions" test passes when it is run, so its `#[ignore]` can go.

**Why there were repeats.** In the first full run (12:42-13:30) 158 cases failed. The display had turned off at 12:49 and the Mac was locked
([that run](evidence/tests/e2e-full-run-locked-screen.txt)). A second try was stopped because a full-screen app covered the main screen; it closed 3 cases
([log](evidence/tests/e2e-repeat-1-stopped.txt)). The third (15:29-15:52) closed all but the one above ([log](evidence/tests/e2e-repeat-2.txt),
[single cases](evidence/tests/e2e-repeat-single-cases.txt)). No expected value or reference picture was changed. The suites were built with link-time
optimisation off to save hours of building; code and assertions are the shipping ones.

## 5. Structure

- The layers hold: `layers`, `boundaries`, `contracts`, `ui-rule` and `duplicates` pass. No screen code calls the system directly.
- About 404,000 lines of Rust outside the test folders. Largest hand-written file: `apps/desktop/src/app.rs`, 2,075 lines, and the fault of
  finding 5 sits in its main loop, where the order of about 15 steps matters and is only described in comments.
- `cargo xtask deny` says it checks security advisories but does not (`xtask/src/structure.rs:436-439`). Run by hand: `advisories ok`.
- Idle design is good: every repaint request read is guarded by "something is running".
- The bundle says version 0.1.0, the running program says 17.0.0 (`apps/desktop/src/compose.rs:25`).
- Outdated documents: 41 broken links outside `docs/plan`; README says 45 MB (now 37.6) and clones the old repository name and branch.
- The `#[ignore]` reason of the run-actions test (`pipeline_flows.rs:374`) is no longer true, and three ignored tests have an empty body, so they would
  pass without testing.

## 6. Not verified, and how to do it

| What | Why not | Command |
|---|---|---|
| Finding 7 | no pair of screens with different scale here | by hand: main screen 1x, Retina screen on its left, capture both |
| Findings 8, 9, 10, 12 | read in the code only | - |
| A click on a tray-menu row | the script could not reach the row in two tries | by hand: no window open, tray > Tools > Video converter |
| Editor Upload | see the table in section 4 | `cargo test --profile e2e -p sharex-desktop --features e2e --test editor_start_and_dialogs -- --ignored` |
| Memory beyond 80 captures | not run | `python3 evidence/growth.py <release app> <work folder>` with more groups |
| Result of the hosted CI | `gh` is not logged in | `gh run list` |
| Comparison with the TypeScript original | commit `6f1119d1` is not available | `cargo xtask orig-check` after it is pushed |

## 7. State of each task

| Task | State |
|---|---|
| New branch | DONE |
| Structure and logic review | DONE, except most per-destination answer parsers and vendored code |
| Unit, integration, doctests, native tests, gates | DONE |
| End-to-end on macOS | DONE, 1 case fails; 3 of 5 quiet-only cases fail |
| Benchmark: idle, start, size, active use | DONE |
| Benchmark: imaging speed | DONE |
| Benchmark: hotkey, long use, peak | DONE |
| Click a tray-menu row on the real app | BLOCKED: script could not reach the row in two tries |
| `ShareX.app` bundle | DONE: built, signature valid, starts and shows its window ([log](evidence/active/sharex-app-bundle.txt)) |
| Windows and Linux list | DONE |
| Reviews renamed with date and time | DONE |

## 8. After the fixes

Same day, same branch, one commit per finding. Each has a test that failed before the fix, and each was repeated on the shipping build
([evidence](evidence/after-fixes/)).

| # | Commit | Before | After, on the real app |
|---|---|---|---|
| 1, 11 | `1b08383a` | every paste had the same key | [two uploads, two different keys](evidence/after-fixes/privatebin-two-uploads.txt) |
| 2 | `adfc2488` | no dialog, nothing saved | [the system's dialog opens; Save writes the file, Cancel writes nothing](evidence/after-fixes/saveas.txt) |
| 3 | `4380890f` | all parts deleted, no message | [both parts](evidence/after-fixes/join-fails.txt) and [the recording behind a GIF](evidence/after-fixes/gif-fails.txt) stay; a toast names the file |
| 4 | `71f287d3` | nothing left after a crash | [recovery copy on disk while the window is open](evidence/after-fixes/beautify.txt) |
| 5 | `49809830` | 16 of 43 commands opened nothing | [all 16 open their window](evidence/after-fixes/tray-jobs.txt) |
| M | `6d1eb4db` | 159.9 MB after 80 captures, 138.2 MB at rest | [62.7 MB, 46.5 MB at rest](evidence/after-fixes/capture-growth.txt) |

**Pastes sent before the fix stay readable by anyone who knows the old key.** Delete or replace those that matter.

**What caused M.** Each capture asks macOS for the mouse cursor and gets 1.2 MB of pictures. macOS frees them at the end of an "autorelease
pool"; the app's worker threads had none, so the pictures stayed about a minute and left the memory broken up.

**Corrections to the sections above**

- M is a forgotten release, not only fragmentation: after 40 captures 66 MB were really in use. The earlier look came 75 s too late to see it.
- Finding 5 does not affect the rows of the tray menu: with the UI down, "History..." opened its window. Only command lines were affected.
- Finding 3 was worse than described: no failed recording told the user anything, because nothing listened to the message.

**Still open**

- Memory still grows in long use. The project's own scenario (35 captures, 5 window cycles) now adds [35 to 38 MB](evidence/after-fixes/soak-real.txt);
  before it was 55 to 60 MB, the limit is 3 MB. What keeps the rest is not known yet.
- If FFmpeg crashes in a recording that was paused before, the parts from before the pause are still deleted (`recorder.rs`, `give_up`). It is
  the same kind of loss as finding 3, but another path, which was not part of the approved fix.
- Findings 6, 7, 8, 9, 10 and 12 were not touched.

**Tests after the fixes.** `cargo nextest run --workspace`: 5,869 of 5,869 pass, 11 skipped. Clippy passes; the static gates are as in section 4 (the same two
fail, for the missing commit). End to end, all 147 suites
(17:53-18:50): 1,102 pass, 17 failed. The suites with failures were run again: 15 of the 17 pass ([list](evidence/after-fixes/e2e.txt)). In 6 of those the
window existed but was not on screen; why is not proven.

| Case that still fails | Result | Caused by the fixes? |
|---|---|---|
| `visual_editor`, `s-pin-02` | the same picture difference as in section 4 | no, failed before |
| `ui_lifecycle`, 50 cycles | fails now and then: one open file or 3 to 4 threads more | no: 2 of 6 runs fail now, 3 of 12 on the code before the fixes |
| `idle_release`, 7 captures | +5.0 MB, limit 3 (was +6.0) | no, failed before |
| `idle_release`, 5 editor sessions | +80 to +82 MB, limit 5 | no: the code before the fixes gives +80 too, when run at the same time |
| `idle_frames`, toast fade | median gap 43 ms, limit 38 (was 42) | no, failed before |

The editor number was +14 MB in the morning, on the same old code. Why it is +80 now is **not known**; 63 MB of it are 2 large blocks, about the size of
two 4K pictures. This needs a look of its own.
