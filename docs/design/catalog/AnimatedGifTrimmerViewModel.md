# AnimatedGifTrimmerViewModel (code-built UI)

No layout file; generated from `$ORIG/ShareX.Tools/Tools/AnimatedGifTrimmer/AnimatedGifTrimmerViewModel.cs`.

## User-visible strings in code (`AnimatedGifTrimmerViewModel.cs`)

Each line: (method) source line with strings resolved to English.

- (AnimatedGifTrimmerThumbnail) `[ObservableProperty] private string _statusText = "Open or drop an animated GIF to begin";`
- (AnimatedGifTrimmerThumbnail) `public string PrimaryActionText => IsExporting ? "Cancel" : "Save trimmed GIF…";`
- (AnimatedGifTrimmerThumbnail) `public string PlayActionText => IsPlaying ? "Pause" : "Play";`
- (AnimatedGifTrimmerThumbnail) `string.Format("Frame {0} of {1}", _positionIndex + 1, _document.FrameCount);`
- (AnimatedGifTrimmerThumbnail) `public string InputDisplay => string.IsNullOrEmpty(InputFilePath) ? "Open or drop an animated GIF to begin" : InputFilePath;`
- (NotifySelectionChanged) `? string.Empty : "This cut needs earlier frames and cannot be saved losslessly. Select Re-encode trim mode and save again.";`
- (LoadInputAsync) `StatusText = "Preparing GIF timeline…";`
- (RefreshPreviewAsync) `PreviewText = string.Format("Frame {0} of {1}", index + 1, document.FrameCount);`
- (ExportAsync) `ShowErrorRequested?.Invoke("This cut needs earlier frames and cannot be saved losslessly. Select Re-encode trim mode and save again.");`
- (ExportAsync) `StatusText = "Saving trimmed GIF…";`
- (ExportAsync) `StatusText = string.Format("Saved: {0}", output);`
- (ExportAsync) `StatusText = error = "This cut needs earlier frames and cannot be saved losslessly. Select Re-encode trim mode and save again.";`
- (ExportAsync) `catch (OperationCanceledException) { StatusText = "Cancelled."; }`
