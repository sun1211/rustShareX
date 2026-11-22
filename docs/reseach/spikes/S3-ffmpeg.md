# Spike S3: FFmpeg recording (macOS run, partial)

Run 2026-10-19 on macOS 27.0.1, FFmpeg 8.1.2 (Homebrew, `/opt/homebrew/bin/ffmpeg`), by `claude-cli`.
**State: partial.** Windows (gdigrab/ddagrab, WASAPI) and Linux (x11grab, pulse, Wayland) are not run; macOS screen
capture is blocked on a permission only the owner can grant (below).

## Results (macOS)

| Check | Result |
|---|---|
| `-f avfoundation -list_devices true -i ""` | Works; exits non-zero by design ("Error opening input"), which is the normal end of the listing. Video: `[0] USB Camera`, `[1] Capture screen 0`, `[2] Capture screen 1`. Audio: `[0] Microphone`, plus virtual devices (Zoom, Teams). |
| Screen index | Cameras come **before** screens, so the screen index depends on the camera count. Resolve by name `Capture screen N` (`findAvfoundationScreenIndex`), never assume 1. |
| Screen capture `-i "1:none"` | Opens the device, then **delivers no frames and never exits** (SIGTERM ignored; needed SIGKILL). Cause: the host terminal has no Screen Recording permission. Prints `Configuration of video device failed, falling back to default` and `Overriding selected pixel format to use uyvy422`. |
| Encoders present | libx264, h264_videotoolbox (hardware), libx265, libvpx, libvpx-vp9, aac, aac_at, libmp3lame, libopus. |
| GIF two-pass from a file | `-i in.mp4 -lavfi "palettegen=stats_mode=full[palette],[0:v][palette]paletteuse=dither=sierra2_4a"` works (the core `gifPaletteArgs` filter). Putting `-t` on the **output** with a `split`/`palettegen` graph on a live source deadlocked; use input-side `-t` or file input. |
| VP9/WebM, h264_videotoolbox MP4, APNG, AAC m4a, Opus | All encode correctly from a synthetic source. |

## Findings that change code or plan

1. **Permission is a first-class state.** FFmpeg hangs instead of failing when Screen Recording is denied. The
   recorder must (a) check the permission through the `Permissions` interface before spawning, and (b) treat "no
   first frame within N seconds" as a failure and kill the process (SIGKILL after SIGTERM grace).
2. Screen index by name (done in core this commit).
3. avfoundation delivers `uyvy422`; keep an explicit output `-pix_fmt yuv420p` (the builder already does).
4. `timeout(1)` does not exist on macOS; test scripts must not rely on it.

## Still to run (needs the owner)

Grant Screen Recording (and Microphone for audio) to the terminal app in System Settings → Privacy & Security, then
rerun: region crop on a Retina display (points vs pixels scale), cursor capture, 30 s CPU/dropped frames, mic
levels, pause by segment-and-concat, graceful `q` stop. System-audio loopback (ScreenCaptureKit helper) and
Linux/Windows rows remain open.
