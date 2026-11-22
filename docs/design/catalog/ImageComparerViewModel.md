# ImageComparerViewModel (code-built UI)

No layout file; generated from `$ORIG/ShareX.Tools/Tools/ImageComparer/ImageComparerViewModel.cs`.

## User-visible strings in code (`ImageComparerViewModel.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `private string _statusText = "Select two images to compare.";`
- (None) `private string _similarityText = "Similarity: -";`
- (SelectImageAsync) `StatusText = "Image picker is unavailable.";`
- (SelectImageAsync) `string? filePath = await SelectImageFileRequested(string.Format("Select Image {0}", imageNumber));`
- (SelectImageAsync) `StatusText = "The selected file could not be loaded as an image.";`
- (SelectImageAsync) `StatusText = string.Format("Failed to load image: {0}", ex.Message);`
- (UpdateComparison) `StatusText = "Select two images to compare.";`
- (UpdateComparison) `SimilarityText = "Similarity: -";`
- (UpdateComparison) `SimilarityText = string.Format(CultureInfo.CurrentCulture, "Similarity: {0:0.##}%", similarity);`
- (UpdateComparison) `StatusText = string.Format("{0:N0} of {1:N0} pixels match.", _comparisonResult.MatchingPixels, _comparisonResult.TotalPixels);`
