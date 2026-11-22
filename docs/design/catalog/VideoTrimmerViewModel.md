# VideoTrimmerViewModel (code-built UI)

No layout file; generated from `$ORIG/ShareX.Tools/Tools/VideoTrimmer/VideoTrimmerViewModel.cs`.

## User-visible strings in code (`VideoTrimmerViewModel.cs`)

Each line: (method) source line with strings resolved to English.

- (VideoTrimmerThumbnail) `[ObservableProperty] private string _statusText = "Open or drop a video to begin";`
- (VideoTrimmerThumbnail) `public string PlayActionText => IsPlaying ? "Pause" : "Play";`
- (VideoTrimmerThumbnail) `public string PrimaryActionText => IsExporting ? "Cancel" : "Save trimmed video…";`
- (VideoTrimmerThumbnail) `public string SelectionText => string.Format("Keep {0}", FormatTime(End - Start));`
- (VideoTrimmerThumbnail) `public string InputDisplay => string.IsNullOrEmpty(InputFilePath) ? "Open or drop a video to begin" : InputFilePath;`
- (LoadInputAsync) `StatusText = "Preparing timeline previews…";`
- (LoadInputAsync) `if (!File.Exists(file)) throw new FileNotFoundException("Select a video with a known, finite duration.");`
- (LoadInputAsync) `StatusText = string.Format("Windows could not play this video. Check that Windows supports its format and that the Windows media components are installed. {0}", ex.Message);`
- (HandlePlaybackFailure) `StatusText = string.Format("Windows could not play this video. Check that Windows supports its format and that the Windows media components are installed. {0}", error.Message);`
- (Cancel) `if (!IsExporting) StatusText = "Cancelled.";`
- (ExportAsync) `StatusText = "Saving trimmed video…";`
- (ExportAsync) `StatusText = string.Format("Saved: {0}", output);`
- (ExportAsync) `StatusText = "Cancelled.";`
