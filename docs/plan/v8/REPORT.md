# Plan v8 · Report

One section per card: what was tested, what was assumed, what is open.

## Deviations from the plan text

- Base commit is `0a66c357`, not `b2975fc5`: the named commit has neither this plan nor the own frame loop (ADR 0024).
- The ADR is 0025 and the deviation is X19: 0024 and X14 to X18 were taken after the plan was written.
- `cargo xtask ci` cannot be green on this Mac: 12 E2E tests failed before v8 (`logs/baseline.txt`). A card is held to
  "no failure outside that list".

## P-01 · Worktree, branch and baseline

- **Tested:** build PASS; workspace 5493 passed, 0 failed; E2E 1119 passed, 12 failed; the app starts and shows its window.
- **Assumed:** the size and position failures come from the 1080 px wide display (the tests report 1080 where they want 1120 and 1300).
- **Open:** tray icon on screen NOT VERIFIED (hidden by a menu bar manager).

## P-02 · Studio fixtures

- **Tested:** `cargo xtask fixtures --check` red without the MANIFEST rows, green with them; `ffprobe` shows 1 video and 2 audio
  streams in `screen-720p30-10s.mkv`; the frame at 2 s was viewed and reads `00:00:02.000` / `60`.
- **Deviation:** the counter comes from `testsrc2`, not `drawtext` (this FFmpeg build does not have that filter).
- **Open:** nothing.

## P-03 · Scope labels and decisions on record

- **Tested:** two new trace tests red then green (`logs/P-03-red.txt`, `-green.txt`); a renamed tag, an unknown `F-RL-` id and a
  picture without a licence file each turn a check red (`logs/P-03-breakit.txt`).
- **Behaviour of the id check:** `trace --card X` needs one tagged test for every requirement of card X, even when a later card
  shares it. The test may be a unit, E2E or visual one. An id outside `F-RL-*` that has no document row is still ignored: 101
  such ids exist in older tests.
- **Assumed:** every decision marked ASSUMED in ADR 0025.
- **Open:** D7, D11 and D12 wait for the owner. `docs/testing-matrix.md` is written again at C-02.

## P-04 · Setup proof, real-run tools and gap evidence

- **Tested (real app, macOS):** the ScreenRecorder hotkey (Ctrl+Alt+4) opens the setup bar; a recording of a fixed region gives
  a 500x300 H.264 file at 30 fps with 363 frames (`logs/P-04-run/ffprobe.txt`), the pointer sits at the coordinates it was moved
  to (`frames.png`), and the log has no error or warning.
- **Tools:** `TOOLS/{inject,mouse,pattern,axclose}` (untracked) work, except below. `axclose` ran only without a target window.
- **Changed way of working:** the recording was started with `-ScreenRecorderCustomRegion` and stopped with
  `-StopScreenRecording`. A synthetic drag on the region overlay gave a 24x14 region three times; the cause is not known.
  A drag by hand was not tried.
- **By design, not a bug:** a second press of the ScreenRecorder hotkey does not stop a recording; only the Start jobs toggle.
- **Mistake made:** one Escape key press was sent system-wide during the run and may have reached another app. No window changed.
  Bare keys are not sent any more.
- **Open:** a macOS dialog ("Visual Studio Code is requesting to bypass the system private window picker") waits for the owner.
  It covers part of the screen; recording works in spite of it.

## Gates per card

Each card runs `fmt`, `clippy` over the workspace, every checker, `trace --enforce`, `status`, `fixtures` and the tests of the crates it
touches (`logs/<card>-gate.txt`). The full workspace tests and the E2E suites run at the end of each group, compared with
`logs/baseline.txt`. This is less than the plan's "ci green per card": a full run takes about 90 minutes on this Mac and cannot be
green on it (see above).

## K-01 · Cursor telemetry library

- **Tested:** 7 tests, red with an empty crate, green now; leaving out the paused time turns T-K01-4 red (3500 instead of 1500).
- **Assumed:** when two samples have the same time, their order in the file is kept.
- **Open:** the real app proves the clock at I-01.

## K-02 · Telemetry recorder service

- **Tested:** 7 integration tests over the OS fakes, one of them with the real clock and thread (mean distance within 33 ± 5 ms);
  positions relative to the display instead of the area turn 4 of them red (`logs/K-02-breakit.txt`).
- **Choice:** the `.part` file has one sample per line and only grows, because writing the whole file again every second would write
  about 8 MB per second at the end of an hour. The final file is the version 2 JSON of the spec.
- **Assumed:** a press outside the captured area is kept at its clamped position; an OS error while reading the pointer leaves no sample.
- **Open:** no entry point yet, so no real run (U-01, I-01). Presses on the app's own HUD must be left out once the HUD exists (U-05).

## K-03 · Project model

- **Tested:** 10 tests (U-K03-1 to U-K03-8, a round trip of the fixture project, refused files), red with an empty crate; without the
  nearest-edge rule the edge test is red (`logs/K-03-breakit.txt`).
- **U-K03-9 (atomic write):** the library may not touch the disk; the app writes with `FileSystem::write_atomic`. The existing test
  `atomic_write_failure_keeps_old_content` (`crates/platform/src/native/shell/tests.rs:106`) shows on a real folder that no temp file
  stays. U-39 saves projects through it.
- **Assumed:** the limits of `shadowIntensity` (0 to 1) and motion blur (0 to 2); caption settings without a style get Reveal, where the
  reference reads an old settings object as Classic; a project without zoom durations gets 1522.575 and 1015.05 ms.
- **Open:** zooms and annotations are not moved when an old project is packed (U-12); the history is kept as raw JSON until U-19.

## K-05 · Frame decoder

- **Tested** with a real FFmpeg on the frame-counter fixture: the frame at six times equals the frame picked by counting without a seek
  (key frames and frames between them); playing gives 300 frames for 10 s; a seek during play leaves one FFmpeg process, dropping the
  stream leaves none; a time past the end gives frame 299. Without accurate seek three of the tests are red (`logs/K-05-breakit.txt`).
- **Time (1080p to 960x540, debug build):** 1.86 ms per frame while playing, 80 ms per seek (`logs/K-05-green.txt`). 30 fps leaves 33 ms.
- **Found by the tests:** the container rounds time stamps to 1 ms, so rounding down from the start of the file repeated 100 of 300
  frames. The seek now goes half a frame early and only then rounds down. The second half of the argv test was corrected before the
  first commit; the frame tests were not changed.
- **Added outside the listed files:** `ProcessRunner::spawn_piped` in `crates/platform` (raw pipes; the existing runner reads lines and
  keeps the whole output in memory). Its two tests run only with `--all-features` of `sx-platform`.
- **Assumed:** 64 cached frames as the plan says: up to 132 MB at 960x540 and 530 MB at 1080p; only seeks fill it.
- **Open:** the tests print `skipped` and pass on a machine without FFmpeg; Windows kill by `taskkill` was not run (no Windows machine).

## K-06 · Per-side padding and background blur

- **Tested:** five goldens written by the renderer before the change (one per background type, uneven sizes, smart padding, 16:9) match
  without a single different byte; padding 3/5/7/11 puts the picture at (3, 5) in a 50x46 output; blur 10 changes more than 5000 of the
  6000 background pixels and none inside the card. With the blur also on the content that test is red (`logs/K-06-breakit.txt`).
- **Real run:** the Background panel of the image editor looks the same before and after (`logs/K-06-run/`). E2E `cov_e_editor_panels` 11
  and `editor_background` 2 passed, the baseline counts.
- **Assumed:** the blur value is the standard deviation in pixels; the "linked" flag stays in the Studio project, here no per-side value
  means linked. The goldens are from macOS; another system may differ in the last bit.

## Mistake while preparing K-04

- To measure FFmpeg's delay I opened avfoundation device 0, which on this Mac is the USB camera and not the screen. The camera ran four
  times for about 4 seconds. The runs wrote one scratch file, which was not viewed and is deleted. Devices are now chosen by name.

## K-04 · Raw multi-track Studio capture

- **Tested (argv):** no backend draws the cursor; one stream per sound and no `amix`; the camera is a second file; the join keeps every
  stream. All classic argv tests, the 336-case oracle included, pass unchanged.
- **Tested (recorder, scripted FFmpeg):** record, pause for 60 s, resume, stop gives one video, camera file, telemetry and manifest and
  no leftovers; clicks at 1000 and 2800 ms land at exactly these times; an abort leaves nothing; when FFmpeg crashes in the second
  segment the first stays on the disk. Break-it: `logs/K-04-breakit.txt`.
- **Real run (macOS, argv by hand):** 500x300 H.264 at 30 fps with two AAC streams `system` and `mic` (`logs/K-04-run/ffprobe.txt`). With
  the pointer over the pattern no frame has a pixel of another colour; the same recording with the cursor switched on has 189 to 219
  (`cursor-check.txt`). The sounds came from two virtual devices, not from a microphone.
- **Colour:** the pattern #00FF00 is recorded as (20, 255, 9) on this display, more than the +-8 the plan expected. The check compares
  with the recorded pattern colour instead. The colour shift itself is not explained yet (display profile or matrix): see K-09.
- **Found:** FFmpeg moves every input to time 0, so a microphone that starts 0.4 s later was 0.4 s early in the file. The inputs now follow
  the clock of the screen (`-isync`), the screen opens last and `-ss 0` cuts what came before it. FFmpeg's first progress line comes
  0.58 s after the first frame; the telemetry uses the start time FFmpeg prints instead.
- **Added outside the listed files:** `uptime_ms` in the platform clock, `TelemetryRecorder::{align, discard}`, `PauseClock::set`,
  `SessionManifest::path_for`, `features/domain/recording/src/studio.rs`.
- **Different from the reference:** system audio on macOS is written to a raw file and added to each segment at the end, because a pipe
  on standard input would take away the `q` that ends FFmpeg. A Studio recording that FFmpeg breaks keeps its files.
- **Open:** the real recorder with the real mouse hook is checked in K-08 and I-01, among them clicks within one frame; the camera and the
  macOS system audio were not recorded for real; Windows and Linux are not run.

## Mistake while testing K-04

- Two test recordings (8 s and 4 s) showed a part of the owner's editor window, because a second display was connected and the pattern
  window was on the other one. Both videos and the two pictures were deleted, nothing was committed. Every test recording now goes
  through a check that deletes it unless its border has the pattern colour.

## K-07 · Scene renderer core

- **Tested:** places worked out by hand from the rules (linked and free padding, tall canvas); even sides, ratios and the refusal of 1:30;
  four golden pictures, looked at before they were accepted; same input, same bytes; layers draw over the recording and know the time.
  Break-it: `logs/K-07-breakit.txt` (crop ignored, 48.6 % of the pixels differ).
- **Timing (M1, release):** 6.25 ms per 960x540 frame from a 1080p picture, 4.04 ms from a picture of that size, 26 ms once per change of
  the look (`logs/K-07-timing.txt`). The limit was 16 ms, so D4 stays with the CPU renderer.
- **Assumed:** a wallpaper with two `#` colours is a gradient, one is a plain colour, any other text is a picture the caller loads; without
  one the background is black. The angle and further colours of a gradient come with U-21.
- **Different from the reference:** the corners are circle arcs, the reference draws "squircle" corners. No requirement asks for them on
  the recording (only on the camera, U-28).
- **Changed outside the listed files:** `draw_background` of `sx-beautify` is public and draws on any surface; its goldens are the same.
- **Not tested:** the interactive crop editor (RL-LK-04) and the wallpaper choices (RL-LK-01) are U cards; here only the drawing is.

## K-08 · Studio job and editor window

- **Tested (E2E, real app, fake encoder):** hotkey job → region → recording → second press → session files on the disk, then the editor
  opens with the name of the session (E-K08-1); a seek to 2.0 s shows exactly the picture drawn from frame 60, compared by a hash of
  all pixels (E-K08-2); Space plays and pauses; `recording_bar` 10 of 10 as in the baseline (E-K08-3). The job kind is read from and
  written to the settings (U-K08-4).
- **Real run (macOS, `logs/K-08-run/`):** job started and stopped with a hotkey, region dragged with the mouse, 500x300 at 30 fps for 6 s.
  The editor opened in front with the recording, Play ran in real time, 0.0 % CPU when paused. The two clicks of the test are in the
  telemetry at the right place and time.
- **Four faults that only the real run showed, all fixed with a test that failed first:**
  1. FFmpeg's description `500x300, 30 fps` was read as 500x30, so recordings without an aspect ratio in the file were squashed.
  2. Every window got an opaque background, also those that ask to be see-through (since `99133592`), and the frame loop took the
     see-through flag of the main window for all. The frame of the recorder was a dark panel over the recorded region, in the
     **classic recorder too**. Changed: `crates/shell/src/windows.rs`, `vendor/ui-host-native`.
  3. The dashed frame lay on the recorded pixels; it is now 3 points outside, as in `$TS`.
  4. The editor opened behind the windows of other apps.
- **Not met:** the pointer is in the video on this macOS although FFmpeg is told to leave it out. It is a fault of the system's capture
  device, reproduced without this app. K-04 is PARTIAL for that reason; the way out is question D11.
- **Assumed:** Studio skips the classic setup bar until its own HUD (U-05); the preview has no sound yet; the timeline is the raw recording
  until clips exist (K-09, U-12); playback without a viewer pauses after 2 s.
- **Open:** the classic region job did not stop on a second key press in my run, and an app that is killed leaves its FFmpeg running; both
  were so before. F9 with Ctrl+Shift did not fire as a test hotkey, Ctrl+Alt+9 did; not looked into. Windows and Linux are not run.

## Mistakes while testing K-08

- The first E2E run did not hand my settings to the job, so the **real** FFmpeg recorded a 200x120 px corner of the owner's screen and,
  for a moment, system sound, for about six minutes until I noticed. The files were deleted unopened. The test now gives the app no
  way to the real encoder.
- A few real runs recorded a small area that was not my pattern, because the drag went wrong; those files were deleted. One picture of the
  editor showed a 24 px piece of the screen, enlarged and unreadable; deleted as well.
- Three clicks meant for the Play button went to another app's window that lay in front (near x 1023, y 965 on the main display). Clicks
  now go through a check that the window on top is mine.

## K-09 · Export (frame pipe)

- **Tested against a real FFmpeg:** the fixture project (4 s, then 6 s at double speed) gives 7 s, 210 frames, 320x180, 30 fps, BT.709 tags,
  index before the pictures, sound 7 s ± 1 frame (IT-K09-3). A frame of the file is the scene of the right moment of the recording. Both
  sound tracks are heard at their own pitch at normal and double speed, a muted clip is silent. Cancel and failure leave no file (IT-K09-4).
- **Tested in the real app (E2E `studio_export`):** the exported file runs the file task and the fake file host receives exactly its bytes
  (E-K09-5); cancel in the middle leaves nothing and uploads nothing.
- **Real run (macOS, `logs/K-09-run/`):** pattern recorded with the real FFmpeg, 3.5 s; the export wrote 105 of 105 frames, H.264 500x300 30 fps
  BT.709, and it decodes to the end without an error. Cancelled at frame 31 it ended after 0.10 s, no file and no FFmpeg left. The file task asked
  the file manager to show each MP4. **NOT VERIFIED:** the Finder window itself: only the E2E build can export before U-41, and that build
  records such calls. It is checked in the real run of U-41.
- **Found by the E2E, then fixed with a test that failed first:** the first hand-over started a file task without settings, which runs no
  after-capture task at all. The export now announces the file the way the recorder does, with the settings of the document.
- **Found by trying the arguments:** FFmpeg 9 drops two of the three colour tags unless they are also set on the frames (`setparams`).
- **Different from the card:** leaving out `atempo` cannot change the length, because the file is cut to the timeline; the break-it is caught by
  the sound test and the argument test instead of the length test. The export has no button until its dialog (U-41), so it is started
  by command.
- **Assumed:** the MP4 stands beside the recording under its name, a number keeps an existing file; a finished export follows the default
  task settings, not those of the workflow that recorded; x264 `medium`, CRF 20, AAC 192 kbit/s until the export settings card.
- **Open:** the image combiner announces its file without settings too (`features/domain/tools-image/src/host.rs`, `DeliverCombined`), so its
  after-capture tasks may not run either. Not tested and not changed: outside this plan. Windows and Linux not run.
