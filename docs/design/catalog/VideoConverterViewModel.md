# VideoConverterViewModel (code-built UI)

No layout file; generated from `$ORIG/ShareX.Tools/Tools/VideoConverter/VideoConverterViewModel.cs`.

## User-visible strings in code (`VideoConverterViewModel.cs`)

Each line: (method) source line with strings resolved to English.

- (VideoConverterCodecItem) `private string _statusText = "Choose a video to get started.";`
- (VideoConverterCodecItem) `? "Choose a video or animation to get started."`
- (VideoConverterCodecItem) `public string InputFileDisplay => string.IsNullOrWhiteSpace(InputFilePath) ? "No file selected" : InputFilePath;`
- (BrowseInputAsync) `string? filePath = await SelectInputFileRequested("Select video or animation");`
- (BrowseOutputFolderAsync) `string? folderPath = await SelectOutputFolderRequested("Select output folder");`
- (StartEncodingAsync) `StatusText = "Select an existing input file.";`
- (StartEncodingAsync) `StatusText = "Select an existing output folder.";`
- (StartEncodingAsync) `StatusText = "Enter an output file name.";`
- (StartEncodingAsync) `StatusText = "Converting video...";`
- (StartEncodingAsync) `StatusText = string.Format("Conversion complete: {0}", OutputFilePath);`
- (StartEncodingAsync) `StatusText = "Conversion stopped.";`
- (StartEncodingAsync) `? "Video conversion failed."`
- (StartEncodingAsync) `: string.Format("Video conversion failed: {0}", result.ErrorMessage);`
- (StartEncodingAsync) `StatusText = "Conversion stopped.";`
- (StartEncodingAsync) `StatusText = string.Format("Video conversion failed: {0}", ex.Message);`
- (StopEncoding) `StatusText = "Stopping conversion...";`
