# Plan v8 · Questions for the owner

| # | Question | Blocks | Recommended |
|---|---|---|---|
| D7 | Which speech engine and models make the captions, and may the app download a model? | U-37 | see `REQUIREMENTS.md` |
| D11 | May Studio use native capture (ScreenCaptureKit is already linked on macOS; Windows and the Wayland portal need new dependencies)? | U-46, U-47, **K-04 on macOS** | macOS first |
| D12 | Should Studio import `.recordly` projects? | U-45 | see `REQUIREMENTS.md` |

**D11, new evidence (K-08, 2026-12-24).** On macOS 27.3 FFmpeg's screen device records the resting pointer whenever any window redraws,
although it is told not to (`logs/K-08-run/cursor-trials.txt`). ScreenCaptureKit does not. Until D11 is answered with yes, a Studio
recording on this macOS can hold the real pointer, and the pointer Studio draws would appear next to it.
