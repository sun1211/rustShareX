# PinToScreenStartupViewModel (code-built UI)

No layout file; generated from `$ORIG/ShareX.Tools/Tools/PinToScreen/PinToScreenStartupViewModel.cs`.

## User-visible strings in code (`PinToScreenStartupViewModel.cs`)

Each line: (method) source line with strings resolved to English.

- (CaptureRegionAsync) `await SelectAsync(_services.CaptureRegionAsync, "No region was selected.");`
- (FromClipboardAsync) `private Task FromClipboardAsync() => SelectAsync(_services.GetClipboardImageAsync, "The clipboard does not contain an image.");`
- (FromFileAsync) `private Task FromFileAsync() => SelectAsync(_services.SelectImageFileAsync, "No image was selected.");`
- (SelectAsync) `ErrorMessage = string.Format("Unable to load the image. {0}", ex.Message);`
