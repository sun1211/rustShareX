# CustomUploaderSettingsViewModel (code-built UI)

No layout file; generated from `$ORIG/ShareX/Presentation/CustomUploaderSettings/CustomUploaderSettingsViewModel.cs`.

## User-visible strings in code (`CustomUploaderSettingsViewModel.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `private string _statusMessage = "Changes are applied immediately.";`
- (None) `new("Overview", icon:layout_dashboard),`
- (None) `new("Request", icon:send),`
- (None) `new("Body", icon:braces),`
- (None) `new("Response", icon:reply),`
- (None) `new("Test", icon:flask_conical)`
- (None) `? "{0} uploader"`
- (None) `: "{0} uploaders", Uploaders.Count)`
- (None) `: string.Format("{0} of {1}", FilteredUploaders.Count, Uploaders.Count);`
- (None) `? "Create a custom uploader or import an .sxcu file."`
- (None) `: "No uploaders match this search.";`
- (NewUploader) `StatusMessage = "New custom uploader created.";`
- (DuplicateSelected) `StatusMessage = "Custom uploader duplicated.";`
- (RemoveSelected) `StatusMessage = "Custom uploader removed.";`
- (Clear) `StatusMessage = "All custom uploaders removed.";`
- (ImportFiles) `if (imported > 0) StatusMessage = string.Format("Imported {0} custom uploader(s).", imported);`
- (ExportSelected) `if (SelectedUploader == null) return "Select a custom uploader to export.";`
- (ExportSelected) `if (string.IsNullOrWhiteSpace(item.RequestURL)) return "Request URL must be configured before exporting.";`
- (ExportSelected) `if (item.DestinationType == CustomUploaderDestinationType.None) return "At least one destination type must be selected before exporting.";`
- (ExportSelected) `StatusMessage = string.Format("Exported {0}.", item);`
- (ExportAll) `StatusMessage = string.Format("Exported {0} custom uploader(s).", exported);`
- (UpdateFolder) `StatusMessage = string.Format("Updated {0} custom uploader file(s).", updated);`
- (TestAsync) `StatusMessage = string.Format("Testing {0}...", SelectedUploader.Title);`
- (TestAsync) `? "Test cancelled."`
- (TestAsync) `? "Test failed."`
- (TestAsync) `: "Test completed.";`
- (RunTestAsync) `using (Stream stream = ShareX"Logo".GetStream())`
- (RunTestAsync) `using (Stream stream = ShareX"Logo".GetStream())`
- (UpdateSyntaxTestResult) `SyntaxTestResult = "Error" + "\r\n" + exception.Message;`
