# DirectoryIndexerWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/DirectoryIndexer/DirectoryIndexerWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Directory Indexer", Width="980", Height="680", MinWidth="820", MinHeight="580", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Directory Indexer"
  - TextBlock · Text="Folder"
  - TextBlock · Text={FolderPath}
  - Button · Content="Browse..." · Command={BrowseFolderCommand} · IsEnabled={IsIdle}
  - Button · Command={IndexCommand} · IsEnabled={CanIndex}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:folder_search
      - TextBlock · Text="Generate output"
  - TextBlock · Text="Index options"
  - TextBlock · Text="Output format"
  - ComboBox · ItemsSource={OutputChoices} · SelectedItem={SelectedOutput}
    - ComboBox.ItemTemplate
      - TextBlock · Text={Name}
  - TextBlock · Text="Maximum depth"
  - NumericUpDown · Minimum="0" · Maximum="1000" · Value={MaxDepthLevel} · PlaceholderText="0 is unlimited"
  - TextBlock · Text="Skip hidden folders"
  - ToggleSwitch · IsChecked={SkipHiddenFolders}
  - TextBlock · Text="Skip hidden files"
  - ToggleSwitch · IsChecked={SkipHiddenFiles}
  - TextBlock · Text="Folders only"
  - ToggleSwitch · IsChecked={FoldersOnly}
  - TextBlock · Text="Show sizes"
  - ToggleSwitch · IsChecked={ShowSizeInfo}
  - TextBlock · Text="Add generated-by footer"
  - ToggleSwitch · IsChecked={AddFooter}
  - Border · IsVisible={IsText}
    - TextBlock · Text="Text output"
    - TextBlock · Text="Indentation"
    - TextBox · Text={IndentationText}
    - TextBlock · Text="Empty line after folders"
    - ToggleSwitch · IsChecked={AddEmptyLineAfterFolders}
  - Border · IsVisible={IsHtml}
    - TextBlock · Text="HTML output"
    - TextBlock · Text="Display folder paths"
    - ToggleSwitch · IsChecked={DisplayPath}
    - Grid · IsEnabled={CanLimitDisplayPath}
      - TextBlock · Text="Limit paths to root folder"
      - ToggleSwitch · IsChecked={DisplayPathLimited}
    - TextBlock · Text="Use custom CSS file"
    - ToggleSwitch · IsChecked={UseCustomCSSFile}
    - Grid · IsEnabled={UseCustomCSSFile}
      - TextBox · Text={CustomCSSFilePath} · PlaceholderText="Select a CSS file"
      - Button · Content="Browse..." · Command={BrowseCSSCommand}
  - Border · IsVisible={IsXml}
    - TextBlock · Text="XML output"
    - TextBlock · Text="Write information as attributes"
    - ToggleSwitch · IsChecked={UseAttribute}
  - Border · IsVisible={IsJson}
    - TextBlock · Text="JSON output"
    - TextBlock · Text="Create parseable structured JSON"
    - ToggleSwitch · IsChecked={CreateParseableJson}
  - TextBlock · Text="Generated output"
  - TextBlock · Text="Ready to save or upload" · IsVisible={HasSource}
  - ProgressBar · IsVisible={IsBusy}
  - TextBox · Text={Source} · IsVisible={CanPreview} · IsReadOnly="True" · AcceptsReturn="True"
  - StackPanel · IsVisible={ShowsHtmlPreviewNotice}
    - TextBlock · Text=icon:file_code
    - TextBlock · Text="The HTML index was generated successfully. HTML preview is unavailable, but the output is ready to save or upload."
  - StackPanel · IsVisible={!HasSource}
    - TextBlock · Text=icon:folder_tree
    - TextBlock · Text="Choose a folder and generate output. Nothing is saved until you use Save as or Upload."
  - TextBlock · Text={ErrorMessage} · IsVisible={HasError}
  - Button · Command={SaveAsCommand} · IsEnabled={HasSource}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:save
      - TextBlock · Text="Save as..."
  - Button · Command={UploadCommand} · IsEnabled={HasSource}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:upload
      - TextBlock · Text="Upload"

## User-visible strings in code (`DirectoryIndexerWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (SelectFolderAsync) `Title = "Select folder to index",`
- (SelectCSSFileAsync) `Title = "Select CSS file",`
- (SelectCSSFileAsync) `new FilePickerFileType("CSS files") { Patterns = ["*.css"] },`
- (SaveAsync) `Title = "Save directory index",`
- (SaveAsync) `new FilePickerFileType(string.Format("{0} file", extension.ToUpperInvariant())) { Patterns = [$"*.{extension}"] },`
