## 11. Ledger (copied to `TASKS.md` by P-01)

Columns: id | title | req | depends on | files | state | attempts | last failure | reason | evidence | next.
States: NOT STARTED · IN PROGRESS · DONE · PARTIAL · STUCK · BLOCKED-BY x · NEW · DEFERRED/DROPPED (owner only).
Never delete or renumber rows. Every state change has a reason and evidence.

| id | title | req | depends on | files | state | attempts | last failure | reason | evidence | next |
|---|---|---|---|---|---|---|---|---|---|---|
| P-01 | Worktree, branch, baseline | setup | — | docs/plan/v8 | DONE | 1 | — | base is 0a66c357 (b2975fc5 lacks the plan); 12 E2E tests fail before v8 | logs/baseline.txt, logs/P-01-run/window.png | tray icon on screen NOT VERIFIED |
| P-02 | Studio fixtures | setup | P-01 | fixtures/studio, MANIFEST | DONE | 1 | — | testsrc2 burns the counter: this FFmpeg has no drawtext | logs/P-02-green.txt |  |
| P-03 | Scope labels, ADR 0024 | D1–D18 | P-01 | docs/adr, docs/flow, xtask/trace | DONE | 1 | — | ADR is 0025 and the deviation X19 (0024 and X14 were taken) | logs/P-03-{red,green,breakit,gate}.txt | owner accepts ADR 0025 |
| P-04 | Setup proof, tools, gap evidence | setup, §6 | P-01, P-02 | TOOLS, GAPS.md | DONE | 2 | synthetic drag gives a 24x14 region | recorded through the custom region job instead | logs/P-04-run, logs/gaps | owner: answer the macOS dialog |
| K-01 | cursor-telemetry lib | RL-REC-03/04 | P-02, P-03 | libs/cursor-telemetry | DONE | 1 | — | — | logs/K-01-{red,green,breakit,gate}.txt | K-02 |
| K-02 | telemetry recorder service | RL-REC-03/04/14 | K-01 | features/domain/recording | DONE | 1 | — | — | logs/K-02-{red,green,breakit,gate}.txt | K-04 |
| K-03 | studio-model: project, session, mapping | RL-AP-01, RL-TL-02 | P-02, P-03 | libs/studio-model | DONE | 1 | — | — | logs/K-03-{red,green,breakit,gate}.txt | K-04, K-07, U-12 |
| K-04 | raw multi-track capture | RL-REC-02/04/05 | K-02, K-03 | libs/ffmpeg, recording-model, recording, fake-ffmpeg | DONE | 2 | — | pointer gone since U-46 (macOS) | logs/K-04-{red,green,breakit,gate}.txt, logs/U-46-run/ | K-08 |
| K-05 | frame decoder | RL-EX-01 | P-02 | libs/ffmpeg, features/domain/studio | DONE | 1 | — | — | logs/K-05-{red,green,breakit,gate}.txt | K-07, K-08 |
| K-06 | beautify per-side padding + blur | RL-LK-01/02 | P-01 | libs/beautify | DONE | 1 | — | — | logs/K-06-{red,green,breakit,gate,e2e}.txt, logs/K-06-run/ | K-07 |
| K-07 | scene core | RL-EX-01, RL-LK-01..04 | K-03, K-06 | libs/studio-scene | DONE | 1 | — | — | logs/K-07-{red,green,breakit,timing,gate}.txt | K-08 |
| K-08 | studio job + editor shell | RL-REC-01, RL-AP-07/08 | K-04, K-05, K-07 | contracts, studio, apps/desktop | DONE | 1 | — | — | logs/K-08-{red,green,breakit,gate}.txt, logs/K-08-run/ | K-09 |
| K-09 | export pipeline | RL-EX-01/06/07/08 | K-07, K-08 | libs/ffmpeg, studio | DONE | 1 | — | — | logs/K-09-{red,green,breakit,gate}.txt, logs/K-09-run/ | U-01 |
| U-01 | studio entry points | RL-REC-01 | K-08 | menu-model, hotkeys-model | DONE | 1 | — | — | logs/U-01-* | — |
| U-02 | cursor shape per OS | RL-REC-03 | K-02 | platform, recording | DONE | 1 | — | — | logs/U-02-* | — |
| U-03 | mark-zoom hotkey | RL-REC-06 | K-02, K-08 | recording, studio | DONE | 1 | — | — | logs/U-03-* | — |
| U-04 | unified picker | RL-REC-08 | K-08 | capture overlay, capture-math | DONE | 1 | — | — | logs/U-04-* | — |
| U-05 | HUD pill | RL-REC-07 | U-04 | studio ui/hud | DONE | 1 | the dashed frame was in the video, found by I-02 | fixed with a test | logs/U-05-* | — |
| U-06 | hide HUD from capture | RL-REC-09 | U-05 | platform windows, studio | DONE | 3 | — | macOS; elsewhere the user is told | logs/U-06-{red,break-it}.txt, logs/U-06-run/ | — |
| U-07 | warm start under countdown | RL-REC-11 | K-04, U-05, U-06 | recording, studio-model | DONE | 1 | — | — | logs/U-07-* | — |
| U-08 | missing audio toast | RL-REC-12 | K-04, U-05 | recording-model, studio | DONE | 1 | — | — | logs/U-08-* | — |
| U-09 | floating webcam preview | RL-REC-10 | K-05, U-05 | ffmpeg, studio | PARTIAL | 1 | — | a whole recording with a real camera was not run | logs/U-09-* | NOT VERIFIED list |
| U-10 | session persistence + recovery | RL-REC-13 | K-04, K-08 | recovery, studio, recording | DONE | 1 | — | — | logs/U-10-* | — |
| U-11 | Accessibility permission | RL-REC-15 | K-08 | permissions, studio | PARTIAL | 1 | — | the permission dialog of an app without the permission was not run | logs/U-11-* | NOT VERIFIED list |
| U-12 | clip sequence ops | RL-TL-01/02 | K-03, D18 | studio-model | DONE | 1 | — | — | logs/U-12-* | — |
| U-13 | zoom regions | RL-TL-03 | K-03 | studio-model | DONE | 1 | — | — | logs/U-13-* | — |
| U-14 | auto-zoom suggestions | RL-TL-04 | K-01, U-12, U-13 | studio-model | DONE | 1 | — | — | logs/U-14-* | — |
| U-15 | speed regions | RL-TL-05 | K-03, D17 | studio-model | DONE | 1 | — | — | logs/U-15-* | — |
| U-16 | annotations | RL-TL-06 | K-03, K-07 | studio-model, studio-scene | DONE | 1 | — | — | logs/U-16-* | — |
| U-17 | audio regions | RL-TL-07, RL-EX-08 | K-03, K-09 | studio-model, ffmpeg, studio | DONE | 1 | — | — | logs/U-17-*, U-34-more-run/waveform.png | — |
| U-18 | caption cues | RL-TL-08 | K-03, U-12 | studio-model | DONE | 1 | — | — | logs/U-18-* | — |
| U-19 | undo/redo history | RL-TL-10 | K-03, U-12 | studio-model | DONE | 1 | — | — | logs/U-19-* | — |
| U-20 | insert other recordings | RL-TL-11 | U-12, U-19, K-09 | ffmpeg, telemetry, studio | DONE | 1 | — | — | logs/U-20-* | — |
| U-21 | rendered cursor | RL-LK-05 | K-01, K-07 | studio-motion, studio-scene | DONE | 1 | — | — | logs/U-21-* | — |
| U-22 | idle hide | RL-LK-06 | U-21 | studio-motion, studio-scene | DONE | 1 | — | — | logs/U-22-* | — |
| U-23 | click effects | RL-LK-07 | U-21 | studio-scene, studio-model | DONE | 1 | — | — | logs/U-23-* | — |
| U-24 | loop cursor | RL-LK-15 | U-21 | studio-motion | DONE | 1 | — | — | logs/U-24-* | — |
| U-25 | zoom camera transitions | RL-LK-08, RL-TL-03 | U-13, U-21, K-07 | studio-motion, studio-scene | DONE | 1 | — | — | logs/U-25-* | — |
| U-26 | follow camera + focus spaces | RL-LK-09 | U-25 | studio-motion, studio-scene | DONE | 1 | — | — | logs/U-26-* | — |
| U-27 | zoom motion blur | RL-LK-16 | U-25 | studio-scene | DONE | 1 | — | — | logs/U-27-* | — |
| U-28 | webcam bubble | RL-LK-11 | K-05, K-07, U-25 | studio-model, studio-scene, studio | DONE | 1 | — | — | logs/U-28-*, U-34-more-run/webcam-*.png | — |
| U-29 | motion presets | RL-LK-10 | U-21, U-25 | studio-model | DONE | 1 | — | — | logs/U-29-* | — |
| U-30 | style presets | RL-LK-12 | K-03, U-28 | studio-model, studio | DONE | 1 | — | — | logs/U-30-* | — |
| U-31 | per-clip source audio | RL-LK-14, RL-EX-08 | K-09, U-12 | studio-model, ffmpeg, studio | DONE | 2 | — | export (run 1) and preview (N-01) follow the sound of each clip | logs/U-31-run, N-01-run | — |
| U-32 | timeline widget | RL-TL-09, RL-AP-07 | K-08, U-12, U-13, U-15..U-18 | studio | DONE | 1 | — | — | logs/U-32-* | — |
| U-33 | clip operations UI | RL-TL-01/05/10 | U-19, U-32 | studio | DONE | 1 | — | — | logs/U-33-* | — |
| U-34 | inspectors, Add/Help menus, crop editor | RL-AP-07, RL-LK-01..04/10/12 | K-08, U-21..U-30, U-32 | studio ui | DONE | 1 | — | — | logs/U-34-* | — |
| U-35 | selection, delete, copy/paste, Tab | RL-TL-12/13 | U-32, U-34 | studio | DONE | 1 | — | — | logs/U-35-* | — |
| U-36 | configurable shortcuts | RL-AP-06 | U-33, U-35 | hotkeys-model, studio | DONE | 1 | — | — | logs/U-36-* | — |
| U-37 | caption generation | RL-LK-13 | D7, U-18, K-05 | per D7 | DONE | 1 | - | the program comes with the macOS app | logs/U-37-* | R9-11 copies and signs whisper-cli |
| U-38 | caption styles + sidecars | RL-LK-13, RL-EX-05, RL-TL-08 | U-18, K-07, K-09 | studio-scene, studio-model, studio | DONE | 1 | — | — | logs/U-38-* | — |
| U-39 | project lifecycle | RL-AP-01/02/08 | K-03, K-08, U-19 | studio, apps/desktop | DONE | 1 | — | — | logs/U-39-* | — |
| U-40 | recent projects + thumbnails | RL-AP-03 | U-39 | recent / studio | DONE | 1 | — | — | logs/U-40-* | — |
| U-41 | export dialog | RL-EX-02/04/06 | K-09 | studio-model, studio | DONE | 1 | — | — | logs/U-41-* | — |
| U-42 | GIF export + optimize | RL-EX-03 | K-09, U-41 | ffmpeg, studio | DONE | 1 | — | — | logs/U-42-* | — |
| U-43 | Home dashboard | RL-AP-04 | U-39, U-40 | studio | DONE | 1 | — | — | logs/U-43-* | — |
| U-44 | clips library | RL-AP-05 | U-20, U-43 | studio | DONE | 1 | — | — | logs/U-44-* | — |
| U-45 | import .recordly | RL-AP-10 | D12, K-03 | studio-model | DONE | 1 | — | import + save + export in the running app; the .recordly file is unchanged; both break-its red | logs/U-45-red.txt, U-45-breakit.txt, U-45-run | — |
| U-46 | native capture backends | RL-REC-16 | D11, K-04 | platform, recording | DONE | 1 | — | macOS only; Windows (WGC) not built, no machine | logs/U-46-{red,break-it}.txt, logs/U-46-run/ | U-06 |
| U-47 | Wayland portal capture | RL-REC-17 | D11, K-04 | platform | BLOCKED | 0 | - | needs new dependencies (ashpd, pipewire) and a Linux machine with Wayland to test on; the yes to D11 was for macOS first | - | owner: Q-WAYLAND |
| I-01 | telemetry ↔ video sync (real) | RL-REC-02/03/04 | U-01, U-05, U-07, K-04 | xtask, E2E-REPORT | DONE | 2 | — | two runs, 24 clicks, worst 14.6 ms of 33.3 | logs/I-01-run/, logs/U-46-red.txt | — |
| I-02 | record → edit → export → tasks | RL-REC-01, RL-TL-04, RL-EX-01/06 | I-01, U-14, U-33, U-34, U-41 | e2e studio_export | DONE | 1 | — | — | logs/I-02-* | — |
| I-03 | preview equals export | RL-EX-01 | K-09, U-16, U-21..U-28, U-38 | studio tests | DONE | 1 | — | — | logs/I-03-* | — |
| I-04 | crash recovery | RL-REC-13 | U-10, U-39 | e2e studio_recording | DONE | 1 | — | — | logs/I-04-* | — |
| I-05 | project round trip | RL-AP-01/02, RL-TL-10 | U-39, U-19, U-34 | e2e studio_editor | DONE | 1 | — | — | logs/I-05-* | — |
| I-06 | GIF export + upload | RL-EX-03/06 | U-42, I-02 | e2e studio_export | DONE | 1 | — | — | logs/I-06-* | — |
| N-01 | sound in the preview | RL-LK-14 | U-31 | platform (new sound output), studio | DONE | 1 | — | macOS lists an audio output of the app while it plays, none before and after; 3 break-its red; Windows and Linux: no output | logs/N-01-red.txt, N-01-breakit.txt, N-01-join.txt, N-01-run | — |
| N-02 | FFmpeg ends when the app is killed | R16, privacy | — | platform, recording | DONE | 1 | — | real FFmpeg: gone 0.6 s after a kill, file readable; before: went on. Windows NOT VERIFIED | logs/N-02-run/kill.txt, N-02-breakit.txt | — |
| N-03 | suggested zooms at least as long as their way in and out | RL-TL-03 | U-13 | studio-model | DONE | 1 | — | real export: 1.76, 1.81 and 1.79 of 1.8 at the three clicks; before at most 1.28 | logs/N-03-red.txt, N-03-run | — |
| N-04 | export speed with zooms and motion blur | RL-EX-01 | K-09 | studio | DONE | 1 | - | 62.3 s to 19.9 s in the app, same pictures | logs/N-04-* | - |
| C-01 | re-run gap check | §6 | I-01..I-06 | GAPS.md | DONE | 1 | — | all rows checked again; five wait for D7, D11 or N-01 | GAPS.md 6.4, logs/gaps | C-02 |
| C-02 | gates, trace, report, NOT VERIFIED | D2 | C-01 | REPORT.md, E2E-REPORT | PARTIAL | 1 | ci not green | 12 E2E tests and one OCR test were red before v8 too | REPORT.md closing checks, logs/checkpoint-C*.txt, C-02-gates.txt | owner: fix the old red tests in another plan? |
| C-03 | owner sign-off | R14 | C-02 | REPORT.md | BLOCKED-BY | 0 | — | needs the written yes of the owner | REPORT.md | owner |

### 11.1 Checkpoint 0

```text
total 69 = P 4 + F 0 + K 9 + U 47 + I 6 + C 3   (previous 0 + NEW 0 → no mismatch)
NOT STARTED 65 · BLOCKED 4 (U-37 by D7, U-45 by D12, U-46 and U-47 by D11) · DONE 0
open questions: D7, D11, D12 · ASSUMED: D1–D6, D8–D10, D13–D18
next card: P-01
```
