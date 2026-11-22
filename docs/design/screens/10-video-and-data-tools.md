# 10 · Video, GIF and data tools

Behaviour: [`../../flow/15-tools-flows.md`](../../flow/15-tools-flows.md) §4, §7, §10. Entry format as in
[`01-app-shell.md`](01-app-shell.md). Source root: `$ORIG/ShareX.Tools/Tools/<Tool>/`. Video tools need FFmpeg (missing →
the FFmpeg download prompt, flow 11).

## Shared pattern: media trimmer

Video trimmer and GIF trimmer share one layout (component **media trimmer**, [`../components.md`](../components.md#media-trimmer)):

```
┌ <title> ───────────────────────────────────────────────────────────────────────┐
│ Video  C:\…\clip.mp4                                         [📂 Open video…]  │
│ ┌────────────────────────────── player / frame preview ──────────────────────┐ │
│ │                (empty: 🎞 Open or drop a video to begin)                     │ │
│ └─────────────────────────────────────────────────────────────────────────────┘ │
│ [⏮][▶][⏭]  00:01.200 / 00:12.000   (GIF: Frame 12 of 80)                        │
│ status line                                                                     │
│ ═══[■■■■■■■■■■■■■■■■■■■]════ timeline with thumbnails, start/end handles, playhead │
│ Start: [00:01.200] [⇤]   End: [00:09.000] [⇥]   Duration: 00:07.800   [↺]        │
│ Trim mode: ( ) Lossless ( ) Re-encode            [✂ Save trimmed video…] [📂]     │
└──────────────────────────────────────────────────────────────────────────────────┘
```

---

## S-TOOL-14 · Video converter

- **Original:** `VideoConverter/…` · catalog [`VideoConverterWindow`](../catalog/VideoConverterWindow.md), [`VideoConverterViewModel`](../catalog/VideoConverterViewModel.md)
- **Window:** "ShareX - Video Converter", 850 × 475, min 700 × 475.
- **Content:** "Input file" ("No file selected") + Browse… ("Select video or animation"; filter "Video and animation files");
  **Encoding** — "Video encoder" combo (x264, x265, H.264/HEVC NVENC, AMF, Quick Sync, VP8, VP9, AV1, Xvid, GIF, WebP, APNG…);
  **Quality** — ☐ Use a target bitrate (when the codec supports both); "Constant quality" slider with value and ends "Higher
  quality" / "Smaller file", or "Target bitrate" 100–100000 kbps; **Output** — "Folder" (placeholder "Choose an output
  folder") + folder button, "File name" (placeholder "video-output"), resolved output path, ☐ Open the output folder when
  finished; progress 0–100; status ("Choose a video to get started.", "Converting video...", "Conversion complete: {0}",
  "Stopping conversion...", "Conversion stopped.", "Video conversion failed: {0}", "FFmpeg is unavailable."); [▶ Start
  encoding] / [■ Stop encoding].
- **Links:** F-T-18 · P6-10.

## S-TOOL-15 · Video trimmer

- **Original:** `VideoTrimmer/…` (+ `VideoTrimmerTimeline`) · catalog [`VideoTrimmerWindow`](../catalog/VideoTrimmerWindow.md), [`VideoTrimmerViewModel`](../catalog/VideoTrimmerViewModel.md)
- **Window:** "ShareX - Video trimmer", 900 × 720, min 760 × 620. Media trimmer layout.
- **Specifics:** player = OS media player (`WindowsMediaPlayer`); Previous frame / Play-Pause / Next frame; timeline previews
  ("Preparing timeline previews…"); Start/End text boxes + "Set start here" / "Set end here"; "Duration:"; Reset selection;
  Trim mode Lossless (tooltip "Copies the original streams without re-encoding. Cut points may shift to nearby keyframes.") /
  Re-encode ("Re-encodes to H.264 / AAC MP4 for exact cut points."); primary "Save trimmed video…" (becomes "Cancel" while
  exporting; save picker "Save trimmed video…"); "Show output folder…"; status ("Saving trimmed video…", "Saved: {0}",
  "Cancelled.", playback error "Windows could not play this video…").
- **Rebuild notes:** playback via `<video>` in the renderer; errors reworded per OS.
- **Links:** F-T-19 · P6-11.

## S-TOOL-16 · Video thumbnailer

- **Original:** `VideoThumbnailer/…` · catalog [`VideoThumbnailerWindow`](../catalog/VideoThumbnailerWindow.md), [`VideoThumbnailerViewModel`](../catalog/VideoThumbnailerViewModel.md)
- **Window:** "ShareX - Video Thumbnailer", 900 × 650, min 760 × 580.
- **Content:** "Video" + Browse… ("Select video"); **Thumbnails** — Count 1–100, Image format, Maximum width 0–10000 ("0 keeps
  original size"), Filename suffix, "Choose a random frame for each thumbnail"; **Output** — "Save to" (Default screenshots
  folder / Same folder as video / Custom folder + path + Browse…), "Upload created thumbnails", "Open output folder when
  finished"; **Combined contact sheet** toggle → Columns 1–20, Outer padding 0–500, Thumbnail spacing 0–500, Add video
  information, Show timestamps, Draw thumbnail shadows, Draw thumbnail borders, Keep individual screenshots; progress; error
  ("No thumbnails were created. Check that the video is valid and FFmpeg can read it."); [Create thumbnails].
- **Links:** F-T-20 · P6-12.

## S-TOOL-17 · Video player

- **Original:** `VideoPlayer/…` · catalog [`VideoPlayerWindow`](../catalog/VideoPlayerWindow.md)
- **Window:** "ShareX - Video player" / "{file} - ShareX - Video player", 960 × 600, min 540 × 320; drop target.
- **Content:** viewport (empty: film icon + "Open or drop a video to begin", "Loading video..."); floating control bar (popup
  over the bottom of the video, auto-hide): Open video…, Previous frame, Play/Pause, Next frame, time text, Mute/Unmute,
  volume slider "Playback volume", Fullscreen / Exit fullscreen, seek slider.
- **Input** (`VideoPlayerWindow.axaml.cs:216-233`): Ctrl+O open; drag-drop a file; Space play/pause; ←/→ seek ±5 s; ↑/↓ volume
  ±5 %; M mute; F11 or Alt+Enter fullscreen; Esc leaves fullscreen; Tab shows the controls.
- **Links:** F-T-21 · P6-11.

## S-TOOL-18 · Animated GIF maker

- **Original:** `AnimatedGifMaker/…` · catalog [`AnimatedGifMakerWindow`](../catalog/AnimatedGifMakerWindow.md)
- **Window:** "Animated GIF maker", 1120 × 650, min 900 × 560.
- **Content:** image list (Add…, Remove, Move up, Move down, count, drop area); **Animation** — Frame delay 10–60000 step 100
  ("{n} ms"), ☐ Loop animation, Repeat count 0–65535 (hint "0 repeats forever."); **Output** — path + folder button, message
  ("Creating animated GIF...", "Animated GIF created.", "Failed to create GIF: {0}"); **Preview** — "{n} frames • {ms} ms",
  animated preview or "Add at least two images to preview the animation."; [Create GIF…] (save picker "Save animated GIF").
- **Links:** F-T-22 · P6-13.

## S-TOOL-19 · Animated GIF trimmer

- **Original:** `AnimatedGifTrimmer/…` (+ `AnimatedGifTrimmerTimeline`) · catalog [`AnimatedGifTrimmerWindow`](../catalog/AnimatedGifTrimmerWindow.md), [`AnimatedGifTrimmerViewModel`](../catalog/AnimatedGifTrimmerViewModel.md)
- **Window:** "ShareX - Animated GIF trimmer", 900 × 720, min 760 × 620. Media trimmer layout with a frame preview and
  "Frame {n} of {total}"; empty state "Open or drop an animated GIF to begin".
- **Specifics:** Open GIF… ("GIF files"); Lossless / Re-encode; lossless error "This cut needs earlier frames and cannot be saved
  losslessly. Select Re-encode trim mode and save again."; "Save trimmed GIF…" / "Cancel"; "Preparing GIF timeline…",
  "Saving trimmed GIF…", "Saved: {0}", "Cancelled.".
- **Links:** F-T-23 · P6-13.

---

## S-TOOL-20 · Hash checker

- **Original:** `HashChecker/…` · catalog [`HashCheckerWindow`](../catalog/HashCheckerWindow.md), [`HashCheckerViewModel`](../catalog/HashCheckerViewModel.md)
- **Window:** "ShareX - Hash Checker", 700 wide, height to content; drop targets for both files.
- **Content:** **Files** — ☐ Compare two files; "File" (placeholder "Choose a file or drop it here") + Browse…; second-file
  drop zone (when comparing) "Second file" (placeholder "Choose a second file or drop it here") + Browse…; "Hash type" combo (CRC-32, MD5, SHA-1, SHA-256, SHA-384,
  SHA-512); progress; [Check] / [Stop]; **Results** — "Result" / "First file hash" (read-only, "Calculated hash will appear
  here"), "Target hash" (editable, "Paste a hash to compare") / "Second file hash"; match state colours the target box
  (success / error); status ("Calculating hash...", "Hash calculation complete.", "The files have matching hashes.", "The files
  have different hashes.", "Hash check stopped.", errors).
- **Links:** F-T-05 · P7-08, P2-25.

## S-TOOL-21 · Directory indexer

- **Original:** `DirectoryIndexer/…` · catalog [`DirectoryIndexerWindow`](../catalog/DirectoryIndexerWindow.md)
- **Window:** "ShareX - Directory Indexer", 980 × 680, min 820 × 580.
- **Content:** "Folder" + Browse… ("Select folder to index"); [Generate output]; **Index options** — Output format (HTML, Text,
  XML, JSON), Maximum depth 0–1000 ("0 is unlimited"), Skip hidden folders, Skip hidden files, Folders only, Show sizes, Add
  generated-by footer; per-format cards — **Text output**: Indentation, Empty line after folders; **HTML output**: Display
  folder paths (+ Limit paths to root folder), Use custom CSS file (+ path + Browse… `*.css`, dialog "Select a CSS file"); **XML output**: Write
  information as attributes; **JSON output**: Create parseable structured JSON. **Generated output** — "Ready to save or
  upload", progress, read-only source text (HTML: "The HTML index was generated successfully. HTML preview is unavailable,
  but the output is ready to save or upload."), empty "Choose a folder and generate output. Nothing is saved until you use
  Save as or Upload."; error; [Save as…] (default "Index for {folder}") [Upload].
- **Links:** F-T-08 · P7-08, P2-25.
