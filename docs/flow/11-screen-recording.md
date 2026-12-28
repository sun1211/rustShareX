# 11 · Screen recording

Sources: `$ORIG/ShareX/ScreenRecordManager.cs`, `$ORIG/ShareX/Presentation/ScreenRecording/{ScreenRecorderBarWindow,ScreenRecorderBarSettings,CameraLayoutPreview}.cs`,
`$ORIG/ShareX.ScreenCaptureLib/ScreenRecording/{ScreenRecorder,ScreenRecordingOptions,FFmpegOptions,FFmpegCaptureDevice}.cs`,
`$ORIG/ShareX.ScreenCaptureLib/Presentation/ScreenRecording/{ScreenRecordWindow,RecordingRegionBorder}.cs`,
`$ORIG/ShareX.ScreenRecordingLib/*` (native recorder), `$ORIG/ShareX.HelpersLib/Media/FFmpegCLIManager.cs`.

**Deviation X7:** the rebuild uses FFmpeg as the primary recorder on all desktops (the native Windows recorder path
below is documented for parity of options; its options map onto FFmpeg inputs/filters).

Rebuild: `packages/core/src/services/recording-service.ts` (`RecordingService`), `packages/core/src/features/recording/{plan,state-machine,
setup-bar,recorder-tray,extras}.ts`, `packages/core/src/formats/ffmpeg/{recording-args,codecs,gif-args}.ts`, host/wiring in
`apps/desktop/src/main/pipeline.ts` (`createRecordingService`).

## Sequence diagram

Start, segments and delivery (§1–§3, §6):

```mermaid
sequenceDiagram
    participant J as JobService (ScreenRecorder* jobs)
    participant R as RecordingService
    participant F as FfmpegService
    participant H as RecordingHost
    participant P as planRecording
    participant X as FfmpegRunner
    participant I as TaskInteraction
    J->>R: toggle(method, output, taskSettings)
    alt recording active
        R->>R: stop()
    else idle
        R->>F: ensure(ffmpegUi)
        Note over R,F: missing and not installed: not-started (ffmpeg)
        R->>H: pickRegion / activeWindowRect / customRegion or last ScreenRecordRegion
        opt ScreenRecordShowBar
            R->>H: setup(request) setup bar
            H-->>R: draft + Record or Cancel
            Note over R: draft is committed even on Cancel, Cancel starts nothing
        end
        R->>P: planRecording(output, capture, rect, virtualScreen)
        Note over P: gif forces codec, animated codecs force two-pass, both sources None is a problem, even size
        R->>R: persist ScreenRecordRegion
        R->>H: outputPath(extension) file-exists rule
        loop segments
            R->>R: countdown(StartDelay) before the first segment
            R->>X: run(argv of the segment)
            X-->>R: progress lines, first frame within 15 s
            R->>X: stop (q) on stop or pause, kill on abort or restart
        end
        R->>X: join segments (rename one, or concat -c copy)
        opt two-pass
            R->>X: encode lossless mp4 into the final format
        end
        R->>I: reviewAfterCapture (when ShowAfterCaptureWindow)
        R->>J: runFileJob(path, settings)
    end
```

Controls and states (§5):

```mermaid
sequenceDiagram
    participant U as Recorder bar / tray / jobs
    participant R as RecordingService
    participant SM as state-machine
    participant H as RecordingHost
    U->>R: pause()
    R->>SM: pause only from recording
    Note over R: segment ends with q, state paused
    U->>R: resume()
    Note over R: next segment starts (before-start then recording)
    U->>R: restart()
    Note over R: kill FFmpeg, delete all segments, start again
    U->>R: abort()
    opt ScreenRecordAskConfirmationOnAbort
        R->>H: confirmAbort()
        H-->>R: false keeps recording
    end
    Note over R: kill FFmpeg, delete files, state aborted
    U->>R: moveRegion(dx, dy)
    Note over R: only in countdown or paused, next segment uses the moved region
```

## 1. Start / toggle (`StartStopRecording(output, startMethod, settings)`)

- Already recording → if the setup bar is open, "record" it; else toggle the recording window (start/stop).
- Else `StartRecording` (§2).

Rebuild (`RecordingService.toggle`, jobs `ScreenRecorder`, `…ActiveWindow`, `…CustomRegion`, `StartScreenRecorder` and the four `…GIF`
variants): an active recording is **stopped**; otherwise `start`. Deviation: while the setup bar is open the service is not yet
"active", so a second press does not "record" the bar; `start` returns `not-started`/`busy` only when a recording is already active.
`StopScreenRecording` stops, `PauseScreenRecording` toggles pause/resume, `AbortScreenRecording` aborts (with the confirmation).

## 2. Start sequence (`StartRecording`)

1. `useNative = ScreenRecordUseNative && output != GIF` (native = Windows.Graphics.Capture + Media Foundation).
2. GIF output → `VideoCodec = gif`. FFmpeg path with an animated codec (gif, webp, apng) → force
   `ScreenRecordTwoPassEncoding = true`.
3. FPS = `GIFFPS` for GIF (default 15), else `ScreenRecordFPS` (default 30).
4. FFmpeg path: `CheckFFmpeg` (exists; 32-bit OS needs a custom CLI path) else stop; both video and audio sources
   `None` → error "video and audio source both can't be None".
   Rebuild: `FfmpegService.ensure(ffmpegUi)` (prompt to download/choose) runs **first**, before the region is picked; declined →
   `not-started` (`ffmpeg`). The both-None check is `planRecording` → "The video and audio source both can't be None." and is
   shown through `interaction.showOutput` by the job. Steps 1–3 are in `plan.ts`.
5. Close the active toast if `ToastWindowAutoHide`. Status: not handled in `RecordingService` (no toast step in the service).
6. **Capture rectangle by start method:**
   - Region → region overlay returning a rectangle (+ window info for metadata).
   - Active window → window rectangle (client rectangle when `CaptureClientArea`; the window handle is kept for
     window capture when not client area).
   - Custom region → `CaptureCustomRegion`.
   - Last region → `ApplicationSettings.ScreenRecordRegion` (persisted); none stored → treated as cancelled.
7. Intersect with the virtual screen; **even width/height** when native or the codec requires it.
   Rebuild: `planRecording` (`features/recording/plan.ts`) does this when `isEvenSizeRequiredFor(options)`; an empty rectangle with a
   picture source → problem "empty-region"; audio-only recordings skip the rectangle check.
8. Stop if already recording, the rectangle is empty, or a recorder exists. `IsRecording = true`.
9. Native + `ScreenRecordShowBar` → **setup bar** (§4) shows first; the user may change region, devices, FPS, etc.;
   committing saves ApplicationConfig and HotkeysConfig; cancel → not recording.
   Rebuild: runs on every backend when `ScreenRecordShowBar` and the host provides `setup` (X7), **before** the plan; the draft is
   committed to the default task settings (only the parts the task inherits) even on Cancel, Cancel records nothing, closing the window
   cancels without change (`commitSetup`). The region is the one picked in step 6, not re-edited by the bar in the service.
10. Persist `ScreenRecordRegion = rectangle` (rebuild: the planned, clipped rectangle, after the plan succeeded; `moveRegion`
    updates it again).
11. Open the **recording window** (border + controls) around the region: activate it for region start, fixed
    duration (`ScreenRecordFixedDuration` → `ScreenRecordDuration` s), abort confirmation, timer, button labels;
    native: in-process pause and exclusion from capture.
    Rebuild: the window/border/tray are desktop UI driven by `RecordingService.events` (`state`, `region`, `encoding`); the service
    only owns the states `idle → before-start → countdown → recording ⇄ paused → stopping → encoding → done | aborted | failed`
    (`state-machine.ts`). Fixed duration becomes `-t <seconds>` in the argv (`plan.durationSeconds`).
12. Background thread (§3), then completion (§6). Rebuild: `record()` runs inside `start()`; `start` resolves with
    `done | aborted | failed | not-started`.

## 3. Recording loop (FFmpeg path)

1. Extension: `mp4` when two-pass (lossless intermediate) or native, else the codec's extension.
2. Output path = screenshots folder + name pattern + extension, with the file-exists rule; empty → abort. Prepare
   `-concat` and `-temp` sibling paths (deleted first).
   Rebuild: `deps.outputPath(extension, settings)` (undefined → `not-started`/`no-output`); the folder is created first. Deviation:
   segment files are `<output>.part<N>.<ext>`, the list file `<output>.concat.txt` and the joined file `<output>.joined.<ext>`
   (`segmentPath`, `joinedPath`) instead of `-concat`/`-temp`.
3. Loop while the window status is Waiting or Paused:
   1. State `BeforeStart`. Paused → wait for resume. Waiting → start delay countdown (`ScreenRecordStartDelayEnabled`,
      `ScreenRecordStartDelay` s) shown on the window.
   Rebuild: the countdown runs once, before the first segment only, one second per step; Stop during the delay starts at once
   (original "start event"), Abort aborts, Restart restarts the countdown. Pause is accepted only in the `recording` state.
   2. Aborted → abort. **Restart** requested → dispose recorder, delete output/concat/temp, loop again.
   3. Resuming from pause with an existing output → rename it to the `-concat` file (segment).
   4. State `AfterStart`; rectangle = the window's (possibly moved/resized) region (rebuild: `live.rect`, moved by `moveRegion`); build `ScreenRecordingOptions`
      (lossless when two-pass, FFmpeg options, FPS, duration, output, area, `ScreenRecordShowCursor`); create
      `ScreenRecorder`; while the optional mouse highlighter runs (`ScreenRecordMouseHighlighter`), **start FFmpeg**
      (blocks until FFmpeg ends: stop, duration, or error).
      Rebuild: the highlighter is held for the whole recording (`highlighter.beginRecording()`), not per segment. The state moves to
      `recording` on FFmpeg's first progress line; no frame within 15 s (`firstFrameSeconds`) kills FFmpeg and fails with
      "FFmpeg did not start capturing in time."; a non-zero exit without a requested stop fails with "FFmpeg stopped with exit code N"
      plus its last three messages. Extra inputs (system audio, microphone, camera) are prepared per segment (`prepareExtras`).
   5. State `RecordingEnd`; aborted → abort; restart → continue.
4. Action-completed sound. If a `-concat` segment exists → FFmpeg concat `[concat, output] → temp` → rename to output
   (this is how **pause** works with FFmpeg).
   Rebuild: one segment is simply renamed to the output; several are joined with `-f concat -safe 0 -c copy` (`concatArgs`), a failed
   join fails the recording, keeps the segments and names them in the message (so does a failed second pass with its intermediate). The action-completed sound plays after the (optional) encode, just before delivery.
5. Two-pass (and not aborted): state `Encoding` with progress → encode the lossless MP4 into the final codec/format
   (GIF via `palettegen=stats_mode=<GIFStatsMode>` + `paletteuse=dither=<GIFDither>[:bayer_scale]`), new file name
   from the pattern, delete the intermediate.
   Deviation: the rebuild keeps the output name and only swaps the extension to the final one (`plan.finalExtension`); progress is
   emitted as `encoding.percent` from FFmpeg `time=` over the fixed duration (only when a duration is set).
6. Close the window; dispose recorders; aborted (FFmpeg) → delete output; always delete concat/temp.

### 3.1 FFmpeg argv (`ScreenRecordingOptions.GetFFmpegArgs`)

- Inputs: `gdigrab` (offset/size/framerate/draw_mouse) with optional `dshow` audio input; DirectShow video devices;
  `ddagrab`; custom command template (`UseCustomCommands`) with `$fps$ $area_x$ $area_y$ $area_width$ $area_height$
  $cursor$ $duration$ $output$`.
- Video codecs and their flags: x264/x265 (`preset`, `tune`, `crf` or bitrate, `-pix_fmt yuv420p`, `-movflags
  +faststart`), VP8/VP9 (bitrate, `yuv420p`), Xvid (`qscale`), NVENC/AMF/QSV (preset/tune/usage/quality/bitrate),
  GIF, WebP, APNG; lossless intermediate uses a lossless x264 setting.
- Windows `gdigrab`/`ddagrab` and macOS `avfoundation` / Linux `x11grab` branches live in `formats/ffmpeg/recording-args.ts`
  (`buildRecordingArgs`); macOS records one whole screen and crops (`resolveAvfoundationScreen`).
- Audio codecs: AAC (bitrate), Opus (bitrate), Vorbis (qscale), MP3 (qscale).
- `UserArgs` appended; `-t <duration>` for fixed duration; `-y`.
- **Output extension** (`FFmpegOptions.Extension`, `:82-128`): with a video source → mp4 (x264/x265/NVENC/AMF/QSV),
  webm (VP8/VP9), avi (Xvid), gif, webp, apng. **Audio-only recording:** video source "None" plus an audio source →
  m4a (AAC), opus, ogg (Vorbis), mp3. Only "both sources None" is an error (§2). The rebuild supports audio-only
  recording on every desktop (P6-03).

## 4. Setup bar (`ScreenRecorderBarWindow`; native path in the original, every backend in the rebuild, X7)

Before recording: adjust region (drag), choose system audio device + gain, microphone + gain, camera (device,
resolution, FPS, position, shape rectangle/circle, width %, margin, live layout preview), FPS, bitrate, cursor,
hardware-encoder requirement, start delay, fixed duration; Record / Cancel. Settings are written back to the task
settings.

Rebuild: `packages/core/src/features/recording/setup-bar.ts` + `RecorderSetupWindowRequest`; the bar's edited keys are applied with
`applySetupCapture`.

**System audio is ON by default** in the original (`ScreenRecordUseNative = true`, `ScreenRecordSystemAudio = true`,
`TaskSettings.cs:403,405`), captured by WASAPI loopback on the native path. The FFmpeg path of the original cannot
capture loopback without the virtual-audio-capturer device (D11 drops it). The rebuild provides a system-audio
source per OS (P6-06a; Windows WASAPI loopback helper piping PCM into FFmpeg, macOS ScreenCaptureKit audio on 13+,
Linux PulseAudio/PipeWire `.monitor` source) so the default stays "system audio on" where the OS allows it; where it
does not (macOS 12), the toggle is disabled with a hint.

In the Rust app a video recording that is not of the Studio mixes the chosen microphone and the chosen (or first) system-audio
device into its file. A chosen device that is gone, or a sound FFmpeg cannot open, is left out with a message and the video
goes on. The macOS and Windows sound of the computer without a loopback device is only recorded by the Studio.

## 5. Controls during recording

| Control | Window button | Job | Behaviour |
|---|---|---|---|
| Start/stop | Start/Stop | recording job again / `StopScreenRecording` | stop → FFmpeg `q` (graceful) / native stop |
| Pause/resume | Pause | `PauseScreenRecording` | FFmpeg: end segment, later concat; native: in-process pause/resume (region may be re-read) |
| Restart | Restart (enabled while recording/paused) | — | discard and start again |
| Abort | Abort | `AbortScreenRecording` | confirmation when `ScreenRecordAskConfirmationOnAbort`; output deleted |
| Tray menu of the recorder | Start / Pause / Restart / Abort | — | same actions |

Timer shown when `ScreenRecordShowTimer`; countdown during start delay; encoding progress during two-pass.

## 6. After recording

If not aborted and the file exists → **after-capture window** (flow 06 §1, with the file path) → accepted: optional
rename to the custom file name → `WorkerTask.CreateFileJobTask(path, metadata, settings)` (job `Job` with the file;
file jobs + upload as configured) → `TaskManager.Start`. Finally `IsRecording = false`.

Rebuild (`deliver`): the window opens only when the `ShowAfterCaptureWindow` flag is set (`interaction.reviewAfterCapture`); Cancel leaves
the file where it is and starts no task (the result is still `done`); a new name renames the file unless that name already exists;
the window's edited after-capture/after-upload flags apply to this task only; then `runFileJob(path, settings)`.

## 7. Native recorder (original only; options to map)

Windows.Graphics.Capture of the region or window, D3D11 GPU processing, Media Foundation H.264 MP4 writer (bitrate
`ScreenRecordVideoBitrate` kbps, hardware encoder required or software fallback), WASAPI loopback system audio + mic
mixing with gains, webcam overlay (position, circle shader, width %, margin), fixed duration, frame/dropped-frame
statistics; output moved into place (replace when overwrite chosen).

Native-only behaviour and its rebuild substitute (X7):

| Native behaviour | Rebuild |
|---|---|
| Window capture by handle (works while occluded, follows the window) | Region of the window rectangle at start (`activeWindowRect`); on Windows `gdigrab title=` and on macOS a ScreenCaptureKit window filter where available (P6-03). Status: `gdigrab title=` / window filter not implemented yet (card P6-03) — no such argv in `recording-args.ts`; only the rectangle is recorded. |
| Hardware encoder required, H.264 MP4, one `ScreenRecordVideoBitrate` | `ScreenRecordRequireHardwareEncoder` → pick `h264_nvenc`/`h264_amf`/`h264_qsv`/`h264_videotoolbox` when present, else x264; `ScreenRecordVideoBitrate` → that codec's bitrate (P6-03). Only for x264 video that is not two-pass (`planRecording`, per-OS lists in `HARDWARE_ENCODERS`). Deviation: "fail when required and none" is **not** implemented — the plan sets `hardwareFallback = true` and records with x264 (the flag is not surfaced anywhere yet). |
| Gapless in-process pause | Segment + concat pause (FFmpeg path of the original) |
| Region re-read on resume | Region may be moved while paused; read again on resume (P6-04) |
| WASAPI system audio + mic mixing with gains | System-audio helper (P6-06a) + FFmpeg `amix` with `volume` per input (P6-06) |
| Webcam overlay shader | FFmpeg overlay filter with mask for the circle shape (P6-06) |

`ScreenRecordUseNative` is read, kept on save, and ignored at runtime (the FFmpeg recorder with the same setup bar is
used); the native-only fields map as in the table.

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-11-01 | Each start method; even-size rule; last-region persistence. | P1-13, P6-03 | P6-14 |
| FS-11-02 | Start delay countdown; fixed duration auto-stop; stop/abort/restart/pause-resume (concat) end states and files. | P1-13, P6-03 | P6-14 |
| FS-11-03 | GIF two-pass with dither/stats options; WebP/APNG force two-pass. | P1-13, P6-03 | P6-14 |
| FS-11-04 | After-capture window rename → file task → upload. | P1-13, P6-03 | P6-14 |
| FS-11-05 | FFmpeg missing / both sources None errors. | P1-13, P6-03 | P6-14 |
| FS-11-06 | Exit while recording asks to abort (flow 01 §6). | P1-13, P6-03 | P6-14 |
| FS-11-07 | Audio-only recording (video None + audio) → `.m4a`/`.opus`/`.ogg`/`.mp3` per audio codec. | P1-13, P6-03 | P6-14 |
| FS-11-08 | System audio on by default where supported; mic + system mixing with gains. | P6-06, P6-06a | P6-14 |
| FS-11-09 | Recorder tray menu Start/Pause/Restart/Abort with state texts; restart deletes partial outputs and starts again. | P1-13, P6-03 | P6-14 |
| FS-11-10 | Setup bar: every source toggle, device panels, start-delay presets, cursor, highlighter, options and bar tabs (E2E, the resulting FFmpeg plan matches). | P1-13, P6-03 | P6-14 |
| FS-11-11 | Region moved while paused is used on resume. | P1-13, P6-03 | P6-14 |
| FS-11-12 | Imported native-recorder settings produce the equivalent FFmpeg plan (hardware encoder, bitrate). | P1-13, P6-03 | P6-14 |
