# ClipboardViewerViewModel (code-built UI)

No layout file; generated from `$ORIG/ShareX.Tools/Tools/ClipboardViewer/ClipboardViewerViewModel.cs`.

## User-visible strings in code (`ClipboardViewerViewModel.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `private string _previewDetails = "Select a format to inspect its contents";`
- (None) `private string _emptyMessage = "The clipboard is empty";`
- (None) `public string PreviewTitle => SelectedFormat ?? "Clipboard content";`
- (None) `public string FormatCountText => Formats.Count == 1 ? "1 format" : string.Format("{0} formats", Formats.Count);`
- (Refresh) `EmptyMessage = "The clipboard is empty";`
- (Refresh) `EmptyMessage = string.Format("Unable to read the clipboard\n{0}", ex.Message);`
- (ClearClipboard) `EmptyMessage = "This format contains no previewable content";`
- (ClearClipboard) `PreviewDetails = string.Format("Image  /  {0} × {1} px", preview.ImageWidth, preview.ImageHeight);`
- (ClearClipboard) `PreviewDetails = string.Format("Text  /  {0:N0} characters", preview.Text.Length);`
- (ClearClipboard) `PreviewText = string.Format("This clipboard format could not be previewed.\n\n{0}", ex.Message);`
- (ClearClipboard) `PreviewDetails = "Preview unavailable";`
- (ClearPreview) `PreviewDetails = "Select a format to inspect its contents";`
