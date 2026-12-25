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

## Answers of the owner (2026-12-25)

The owner's words: "For all question yes". Read as:

| # | Answer | What follows |
|---|---|---|
| D11 | yes, ScreenCaptureKit on macOS | U-46 (macOS), then U-06, K-04 and I-01 again. Windows and Wayland (U-47) need new dependencies and machines: after macOS |
| D7 | yes, option a: the whisper.cpp program and a model, downloaded after a prompt and checked | U-37 |
| D12 | yes, import `.recordly` projects one way | U-45 |
| Q-CRASH | yes, FFmpeg ends when the app is killed, in both recorders | new row N-02 |
| Q-SOUND | yes | N-01, then U-31 |
| Q-ZOOM | yes, at least as long as the way in and out | new row N-03 |
| Q-SPEED | yes, a card for speed | new row N-04 |
| Q-QHD, D17, Q-U06 | as recommended: the source; multiply; solved by D11 | nothing to change |

Not a sign-off of C-03: that was not one of the questions.

## Q-IMPORT-SOUND (2026-12-25, U-45)

Recordly on macOS and Windows keeps the sound of the recording in files beside the video (`<name>.system.m4a`, `<name>.mic.m4a`, on Windows
`.wav`); the card maps only the fields of the project. An imported project of such a recording is therefore silent unless the video itself has
sound. Recommended: at import, join video and sounds without a new encoding into one file `<name>.mkv` beside the project (the Studio's own
format), so that clips cut the sound too. Not built, because the card does not ask for it.

**Answer of the owner (2026-12-25): yes, built.**

## Q-WHISPER-MAC (2026-12-25, U-37)

The answer to D7 was: download the whisper.cpp program and a model. For Windows and Linux whisper.cpp publishes programs with checksums; the app
downloads them. For macOS it publishes only a library, no program. So on macOS the app uses an installed `whisper-cli` (`brew install whisper-cpp`) and
says so when it is missing. Choices: a) build the program from the pinned source and put it into the app bundle, as Recordly does (about 8 MB, MIT
licence; every release build then needs `cmake`) · b) leave it as it is. Recommended: a, because a user without Homebrew gets no captions.

**Answer of the owner (2026-12-25): a, built.** `cargo xtask whisper`.

## Q-WAYLAND (2026-12-25, U-47)

 The yes to D11 was recorded as macOS first. The Wayland portal needs new dependencies (`ashpd`, `pipewire`) and a Linux machine
with a Wayland desktop; there is none here, so nothing I write could be run. a) wait for such a machine (recommended); b) build it untested.
