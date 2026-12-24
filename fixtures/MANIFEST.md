# Fixtures manifest

Every file under `fixtures/` has a row (or a folder row ending in `/`). Checked by `cargo xtask fixtures --check`
(also rejects secret markers). `sxcu-public/` (git-ignored, fetched) and `oracle/` (own manifest) are exempt.

| Path | Origin | Used by | Notes |
|---|---|---|---|
| `display-layouts/` | `$TS fixtures/display-layouts` (6f1119d1); regenerate with `cargo xtask fixtures gen-display-layouts` | capture, E2E (R5) | pixel `(x,y)` = `[(x*3)&255,(y*5)&255,100*index+50]` in virtual-screen coordinates; layouts single, 720p, two-mixed-dpi, negative-origin |
| `fake-ffmpeg/fake_ffmpeg.rs` | port of `$TS fixtures/fake-ffmpeg/ffmpeg` | recording E2E (R8) | built by `cargo xtask fixtures build-fake-ffmpeg` |
| `fake-ffmpeg/BEHAVIOUR.md` | this branch | R1-11, R8 | behaviour table |
| `models/tiny-mask.onnx` | `$TS packages/node/test/fixtures/tiny-mask.onnx` | background removal (R4) | 139 bytes |
| `ocr/ocr-hello.png` | `$TS apps/desktop/test/fixtures/ocr-hello.png` | OCR (R4) | text "hello" |
| `workflows/ts-default-windows.json` | literals of `$TS packages/core/test/workflows/workflows.test.ts` ("creates the default list per OS"), written as `HotkeysConfig` | `libs/config/tests/workflows.rs` (R2-03) | the five Windows/Linux default workflows, minimal (the lenient reader fills the rest) |
| `workflows/ts-default-macos.json` | same `$TS` test, X6 macOS table | `libs/config/tests/workflows.rs` (R2-03) | Ctrl+Option+1..5 defaults |
| `settings/uploaders-secrets.json` | built from the `$TS packages/core/test/settings/secrets.test.ts` literals (client secret, OAuth token, FTP password) with `PLACEHOLDER_*` values | `libs/config/tests/secrets.rs` (R2-04) | an `UploadersConfig`; secrets split and joined back losslessly |
| `settings/application-ai-keys.json` | same `$TS` test ("never writes secrets into the encoded JSON"), `PLACEHOLDER_*` values | `libs/config/tests/secrets.rs` (R2-04) | an `ApplicationConfig` with AI keys in the default task settings |
| `workflows/ts-edited-and-missing-task-settings.json` | built from the `$TS` migration and edited-workflow test literals | `libs/config/tests/workflows.rs` (R2-03) | a workflow without `TaskSettings`; one with `UseDefaultCaptureSettings=false`, `OverrideFTP=true` and the Win key |
| `media-devices/avfoundation-real-macos-ffmpeg9.txt` | **captured** on macOS with FFmpeg 9.0.2: `ffmpeg -hide_banner -f avfoundation -list_devices true -i ""` (stdout+stderr, exit 251) | `crates/platform/src/tests_r802.rs` (R8-02) | real listing: one camera before two screens, four audio devices, trailing error lines |
| `media-devices/avfoundation-blackhole.txt` | `$TS` `devices.test.ts` AVF literal, plus the FFmpeg error line | R8-02 | hand-written: camera, two screens, microphone and a BlackHole loopback driver |
| `media-devices/dshow-old-layout.txt` | `$TS` `devices.test.ts` DSHOW literal, plus Alternative-name lines and a unicode/CJK device name | R8-02 | hand-written from the FFmpeg dshow format, not captured on Windows (NOT VERIFIED against a real machine) |
| `http/framework/form-post.json` | built from the `$TS packages/core/test/uploaders/framework.test.ts` form-post literals | `libs/uploaders/tests/replay.rs` (R2-08) | recorded exchange for the replay transport; no secrets |
| `http/imgur/anonymous.json` | `$TS packages/core/test/uploaders/destinations/imgur.test.ts` anonymous upload literals | `libs/uploaders/tests/image_hosts.rs` (R7-06) | golden request and answer for the replay transport; placeholder client id, no secrets |
| `media-devices/dshow-new-layout.txt` | FFmpeg 7+ `[in#0 @ …] "name" (video\|audio)` layout (`$TS` `parsers.test.ts` literals) | R8-02 | hand-written, not captured on Windows |
| `media-devices/pactl-short-sources.txt` | `pactl list short sources` format (`$TS` `devices.test.ts` PULSE literal), PipeWire and bluez names | R8-02 | hand-written, tab separated, not captured on Linux |
| `golden/annotations/shapes.png` | this branch: rendered by `libs/annotations` with `UPDATE_GOLDENS=1`, checked by eye | `libs/annotations/tests` (R3-15) | Rust-only golden; pixel parity with `$ORIG` NOT VERIFIED (R0-09 exports) |
| `golden/annotations/effects.png` | same as above | `libs/annotations/tests` (R3-15) | Rust-only golden (shadow, glow, blur effects) |
| `golden/beautify/gradient_card_shadow.png` | this branch: rendered by `libs/beautify` with `UPDATE_GOLDENS=1` after the pixel assertions passed | `libs/beautify/tests/render.rs` (R3-14) | Rust-only golden |
| `golden/beautify/before_k06_color.png` | the beautify renderer before plan v8 K-06 (macOS) | plan v8 K-06 | old settings must keep these exact bytes |
| `golden/beautify/before_k06_gradient.png` | the beautify renderer before plan v8 K-06 (macOS) | plan v8 K-06 | old settings must keep these exact bytes |
| `golden/beautify/before_k06_image.png` | the beautify renderer before plan v8 K-06 (macOS) | plan v8 K-06 | old settings must keep these exact bytes |
| `golden/beautify/before_k06_transparent.png` | the beautify renderer before plan v8 K-06 (macOS) | plan v8 K-06 | old settings must keep these exact bytes |
| `golden/beautify/before_k06_wallpaper.png` | the beautify renderer before plan v8 K-06 (macOS) | plan v8 K-06 | old settings must keep these exact bytes |
| `golden/studio_scene/crop_half.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 K-07 | crop to the green quarter; tolerance 1 per channel |
| `golden/studio_scene/custom_ratio.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 K-07 | 4:5 canvas with a blurred plain background; tolerance 1 per channel |
| `golden/studio_scene/native_full.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 K-07 | no padding: the recording fills the canvas; tolerance 1 per channel |
| `golden/studio_scene/tall_with_padding.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 K-07 | 9:16 canvas with padding 25; tolerance 1 per channel |
| `golden/studio_scene/annotation_arrow_left.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-16 | an arrow to the left; tolerance 1 per channel |
| `golden/studio_scene/annotation_arrow_up_right.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-16 | an arrow up and to the right; tolerance 1 per channel |
| `golden/studio_scene/annotation_blur.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-16 | a blurred field over stripes; tolerance 1 per channel |
| `golden/studio_scene/annotation_image.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-16 | a picture as an annotation; tolerance 1 per channel |
| `golden/studio_scene/caption_classic.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-38 | a caption while its second word is spoken, style classic, the font of the repository; tolerance 24 per channel, 0.2 % of the pixels |
| `golden/studio_scene/caption_karaoke.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-38 | a caption while its second word is spoken, style karaoke, the font of the repository; tolerance 24 per channel, 0.2 % of the pixels |
| `golden/studio_scene/caption_reveal.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-38 | a caption while its second word is spoken, style reveal, the font of the repository; tolerance 24 per channel, 0.2 % of the pixels |
| `golden/studio_scene/click_burst_0.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-23 | the click effect "burst" after 0 % of its time; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/click_burst_100.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-23 | the click effect "burst" after 100 % of its time; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/click_burst_50.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-23 | the click effect "burst" after 50 % of its time; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/click_echo_0.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-23 | the click effect "echo" after 0 % of its time; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/click_echo_100.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-23 | the click effect "echo" after 100 % of its time; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/click_echo_50.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-23 | the click effect "echo" after 50 % of its time; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/click_ripple_0.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-23 | the click effect "ripple" after 0 % of its time; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/click_ripple_100.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-23 | the click effect "ripple" after 100 % of its time; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/click_ripple_50.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-23 | the click effect "ripple" after 50 % of its time; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/click_spotlight_0.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-23 | the click effect "spotlight" after 0 % of its time; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/click_spotlight_100.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-23 | the click effect "spotlight" after 100 % of its time; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/click_spotlight_50.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-23 | the click effect "spotlight" after 50 % of its time; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/cursor_arrow.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-21 | the arrow over the recording; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/cursor_pointer.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-21 | the hand over the recording; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/cursor_shapes.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-21 | all cursor shapes side by side; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/cursor_text.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-21 | the text beam over the recording; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/webcam_circle.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-28 | the webcam as a circle; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/webcam_not_mirrored.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-28 | the webcam without the mirror; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/webcam_own_place.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-28 | the webcam as a rectangle at its own place; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/webcam_squircle.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-28 | the webcam as a squircle at the top left; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/zoom_on_the_way.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-25/U-27 | the camera moving in, with motion blur; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/studio_scene/zoom_there.png` | the Studio scene renderer (macOS), looked at before it was accepted | plan v8 U-25 | the camera at the end of a zoom; tolerance 2 per channel and 0.1 % of the pixels |
| `golden/tools_image/combine_row_center.png` | this branch: rendered by `libs/tools-image` after the pixel assertions passed | `libs/tools-image/tests` (R3-17) | Rust-only golden; parity with `$ORIG` NOT VERIFIED |
| `golden/tools_image/icon_256_letterbox.png` | same as above | `libs/tools-image/tests` (R3-17) | Rust-only golden |
| `golden/tools_image/resize_fit_30.png` | same as above | `libs/tools-image/tests` (R3-17) | Rust-only golden |
| `golden/tools_image/split_tile_4.png` | same as above | `libs/tools-image/tests` (R3-17) | Rust-only golden |
| `golden/tools_image/thumbnail_cover_40x30.png` | same as above | `libs/tools-image/tests` (R3-17) | Rust-only golden |
| `studio/README.md` | this branch | plan v8 P-02 | the FFmpeg commands, sizes and `ffprobe` output of this folder |
| `studio/screen-720p30-10s.mkv` | generated by FFmpeg 9.0.2 (command in `studio/README.md`) | plan v8 K-04, K-05, K-09, I-03 | 10 s, 1280x720 at 30 fps with a burned-in frame counter; two audio streams (system 440 Hz, mic 880 Hz) |
| `studio/webcam-320x240-10s.mkv` | generated by FFmpeg 9.0.2 (command in `studio/README.md`) | plan v8 K-05, U-28 | 10 s, 320x240 at 30 fps with a counter |
| `studio/clicks.cursor.json` | hand-written from the telemetry shape of `Recordly-analysis.md` §5 | plan v8 K-01, U-14, U-21 to U-26 | moves every 33 ms, four presses, one manual zoom |
| `studio/project-v1.sxstudio` | hand-written from the project fields of `Recordly-analysis.md` §5 | plan v8 K-03, U-39 | a full version 1 project |
| `studio/project-gaps-legacy.json` | hand-written from the project fields of `Recordly-analysis.md` §5 | plan v8 K-03 | an old project whose clips have gaps |
| `studio/session.recordly-like.json` | hand-written from the manifest of `Recordly-analysis.md` §5 | plan v8 K-03 | a session manifest of a window recording |
| `studio/project-v2.recordly` | hand-written from the project fields of `Recordly-analysis.md` §5 | plan v8 U-45 | a version 2 project of Recordly |
| `studio/speech-en.json` | output of whisper.cpp v1.9.6 (`whisper-cli -ojf`, `ggml-base.bin`) for a sentence read by macOS `say`, without its paths | plan v8 U-37 | three sentences, 2.7 s of silence after the first; the words after the silence have no length |
| `studio/speech-ja.json` | the same with a Japanese voice | plan v8 U-37 | a language without spaces |
| `studio/project-v2-imported.sxstudio` | written by the import (`libs/studio-model/tests/import_recordly.rs`), read through by hand | plan v8 U-45 | what `project-v2.recordly` becomes |

## Known gaps (not fabricated)

- Original ShareX 21 exports (settings, history, backups from a Windows machine) are unavailable here: owners must
  supply them into `fixtures/settings/`, `history/`, `backup/`; cards using them stay `partial` until then.
- `fixtures/ts-install/` (a `$TS` v1.1.0 personal folder after a scripted session) needs a running Electron app; not
  produced here. NOT VERIFIED; owner: run the `$TS` app with placeholder secrets and copy the folder.
- `sxcu-public/` is fetched on demand (`cargo xtask fixtures fetch-sxcu-corpus`); upstream has no licence, so it is
  git-ignored.
