# MetadataViewModel (code-built UI)

No layout file; generated from `$ORIG/ShareX.Tools/Tools/Metadata/MetadataViewModel.cs`.

## User-visible strings in code (`MetadataViewModel.cs`)

Each line: (method) source line with strings resolved to English.

- (MetadataGroup) `private string _emptyMessage = "Open or drop a file to inspect its metadata";`
- (MetadataGroup) `public string FileName => File.Exists(FilePath) ? Path.GetFileName(FilePath) : "No file selected";`
- (MetadataGroup) `public string FileDescription => File.Exists(FilePath) ? FilePath : "Open or drop any supported file";`
- (MetadataGroup) `public string WindowTitle => File.Exists(FilePath) ? string.Format("ShareX - Metadata - {0}", FileName) : "ShareX - Metadata";`
- (MetadataGroup) `public string MetadataCountText => _allEntries.Count == 1 ? "1 tag" : string.Format("{0:N0} tags", _allEntries.Count);`
- (LoadMetadataAsync) `EmptyMessage = "Reading metadata...";`
- (LoadMetadataAsync) `? "No metadata matches the current search"`
- (LoadMetadataAsync) `: "No metadata was found in this file";`
- (LoadMetadataAsync) `EmptyMessage = string.Format("Unable to read metadata\n{0}", ex.Message);`
- (ConfirmStripAsync) `EmptyMessage = string.Format("Unable to strip metadata\n{0}", ex.Message);`
