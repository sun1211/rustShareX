# VideoPlayerViewModel (code-built UI)

No layout file; generated from `$ORIG/ShareX.Tools/Tools/VideoPlayer/VideoPlayerViewModel.cs`.

## User-visible strings in code (`VideoPlayerViewModel.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `[ObservableProperty] private string _statusText = "Open or drop a video to begin";`
- (None) `public string PlayActionText => IsPlaying ? "Pause" : "Play";`
- (None) `public string MuteActionText => SoundOff ? "Unmute" : "Mute";`
- (None) `? "ShareX - Video player" : $"{Path.GetFileName(InputFilePath)} - {"ShareX - Video player"}";`
- (LoadInputAsync) `StatusText = "Loading video...";`
- (LoadInputAsync) `if (!File.Exists(path)) throw new FileNotFoundException("Select a video with a known, finite duration.");`
- (HandlePlaybackFailure) `StatusText = string.Format("Windows could not play this video. Check that Windows supports its format and that the Windows media components are installed. {0}", error.Message);`
