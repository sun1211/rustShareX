# HashCheckerViewModel (code-built UI)

No layout file; generated from `$ORIG/ShareX.Tools/Tools/HashChecker/HashCheckerViewModel.cs`.

## User-visible strings in code (`HashCheckerViewModel.cs`)

Each line: (method) source line with strings resolved to English.

- (HashAlgorithmItem) `public string ResultLabel => CompareTwoFiles ? "First file hash" : "Result";`
- (HashAlgorithmItem) `public string TargetLabel => CompareTwoFiles ? "Second file hash" : "Target hash";`
- (BrowseFirstFileAsync) `string? filePath = await SelectFileRequested("Select file", FirstFilePath);`
- (BrowseSecondFileAsync) `string? filePath = await SelectFileRequested("Select second file", SecondFilePath);`
- (CheckAsync) `StatusText = CompareTwoFiles ? "Select two existing files." : "Select an existing file.";`
- (CheckAsync) `StatusText = "Calculating hash...";`
- (CheckAsync) `StatusText = _cancellationTokenSource.IsCancellationRequested ? "Hash check stopped." : "Unable to calculate the file hash.";`
- (CheckAsync) `StatusText = "Calculating second file hash...";`
- (CheckAsync) `? "Hash check stopped."`
- (CheckAsync) `: "Unable to calculate the second file hash.";`
- (CheckAsync) `? (HashesMatch ? "The files have matching hashes." : "The files have different hashes.")`
- (CheckAsync) `: "Hash calculation complete.";`
- (CheckAsync) `StatusText = "Hash check stopped.";`
- (CheckAsync) `StatusText = string.Format("Hash calculation failed: {0}", ex.Message);`
- (Stop) `StatusText = "Stopping hash check...";`
