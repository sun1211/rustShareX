# ImageCombinerViewModel (code-built UI)

No layout file; generated from `$ORIG/ShareX.Tools/Tools/ImageCombiner/ImageCombinerViewModel.cs`.

## User-visible strings in code (`ImageCombinerViewModel.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `private string _statusText = "Add at least two images to combine.";`
- (None) `? ["Top", "Center", "Bottom"]`
- (None) `: ["Left", "Center", "Right"];`
- (None) `public string ImageCountText => string.Format(Images.Count == 1 ? "{0} image" : "{0} images", Images.Count);`
- (CombineAsync) `StatusText = "Combining images...";`
- (CombineAsync) `StatusText = "Images combined and sent to the configured after-capture workflow.";`
- (CombineAsync) `StatusText = string.Format("Failed to combine images: {0}", ex.Message);`
- (RefreshPreviewAsync) `StatusText = "Add at least two images to combine.";`
- (RefreshPreviewAsync) `StatusText = string.Format("Previewing {0}.", ImageCountText);`
- (RefreshPreviewAsync) `StatusText = string.Format("Preview failed: {0}", ex.Message);`
