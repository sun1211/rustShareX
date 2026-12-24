# Plan v8 · Questions for the owner

| # | Question | Blocks | Recommended |
|---|---|---|---|
| D7 | Which speech engine and models make the captions, and may the app download a model? | U-37 | see `REQUIREMENTS.md` |
| D11 | May Studio use native capture (ScreenCaptureKit is already linked on macOS; Windows and the Wayland portal need new dependencies)? | U-46, U-47, **K-04 on macOS** | macOS first |
| D12 | Should Studio import `.recordly` projects? | U-45 | see `REQUIREMENTS.md` |

**D11, new evidence (K-08, 2026-12-24).** On macOS 27.3 FFmpeg's screen device records the resting pointer whenever any window redraws,
although it is told not to (`logs/K-08-run/cursor-trials.txt`). ScreenCaptureKit does not. Until D11 is answered with yes, a Studio
recording on this macOS can hold the real pointer, and the pointer Studio draws would appear next to it.

## Questions from the U and I cards (2026-12-24)

| # | Question | What happens now | Recommended |
|---|---|---|---|
| Q-U06 | May the recorder pill be in the video on macOS 27.3? FFmpeg records it although it asks to be left out. | It is in the video when it lies inside the recorded area. | D11 = yes: ScreenCaptureKit can leave it out |
| Q-CRASH | Shall FFmpeg stop when the app is killed? | It goes on recording the screen until somebody ends it, also in the classic recorder. This matters for privacy. | yes, for both recorders |
| Q-ZOOM | Shall suggested zooms around a single click be longer? | They last 1.2 to 1.6 s, less than their way in and out, and reach 1.28 of 1.8. The reference does the same. | yes, at least as long as both ways |
| Q-SPEED | Is 62 s for a 10 s video with zooms and motion blur acceptable? Without zooms it is 8 s. | Nothing is limited or warned about. | a card for speed |
| Q-QHD | What is QHD of a 2560x1600 recording? Test U-U41-1 of the plan and the cited source disagree. | As the source: 1920x1200 is FHD. | the source |
| Q-SOUND | Build a sound output for the preview (row N-01)? | The preview is silent, the export has all sounds. | yes |
| D17 | A speed region over a clip with its own speed: multiply or replace? | Multiplied; the reference replaces. | multiply |
