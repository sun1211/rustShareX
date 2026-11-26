# Fixtures manifest

Every file under `fixtures/` has a row (or a folder row ending in `/`). Checked by `cargo xtask fixtures --check`
(also rejects secret markers). `sxcu-public/` (git-ignored, fetched) and `oracle/` (own manifest) are exempt.

| Path | Origin | Used by | Notes |
|---|---|---|---|
| `display-layouts/` | `$TS fixtures/display-layouts` (6f1119d1); regenerate with `cargo xtask fixtures gen-display-layouts` | capture, E2E (R5) | pixel `(x,y)` = `[(x*3)&255,(y*5)&255,100*index+50]` in virtual-screen coordinates; layouts single, two-mixed-dpi, negative-origin |
| `fake-ffmpeg/fake_ffmpeg.rs` | port of `$TS fixtures/fake-ffmpeg/ffmpeg` | recording E2E (R8) | built by `cargo xtask fixtures build-fake-ffmpeg` |
| `fake-ffmpeg/BEHAVIOUR.md` | this branch | R1-11, R8 | behaviour table |
| `models/tiny-mask.onnx` | `$TS packages/node/test/fixtures/tiny-mask.onnx` | background removal (R4) | 139 bytes |
| `ocr/ocr-hello.png` | `$TS apps/desktop/test/fixtures/ocr-hello.png` | OCR (R4) | text "hello" |

## Known gaps (not fabricated)

- Original ShareX 21 exports (settings, history, backups from a Windows machine) are unavailable here: owners must
  supply them into `fixtures/settings/`, `history/`, `backup/`; cards using them stay `partial` until then.
- `fixtures/ts-install/` (a `$TS` v1.1.0 personal folder after a scripted session) needs a running Electron app; not
  produced here. NOT VERIFIED; owner: run the `$TS` app with placeholder secrets and copy the folder.
- `sxcu-public/` is fetched on demand (`cargo xtask fixtures fetch-sxcu-corpus`); upstream has no licence, so it is
  git-ignored.
