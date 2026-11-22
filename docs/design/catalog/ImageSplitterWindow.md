# ImageSplitterWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/ImageSplitter/ImageSplitterWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Image Splitter", Width="680", MinWidth="580", SizeToContent="Height", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Image Splitter"
  - TextBlock · Text="Image"
  - TextBlock · Text={ImageFilePath}
  - Button · Command={BrowseImageCommand} · Content="Browse..."
  - TextBlock · Text="Output folder"
  - TextBlock · Text={OutputFolderPath}
  - Button · Command={BrowseOutputFolderCommand} · Content="Browse..."
  - TextBlock · Text="Split layout"
  - TextBlock · Text="Columns"
  - NumericUpDown · Minimum="1" · Maximum="100" · Value={ColumnCount}
  - TextBlock · Text={GridSizeText}
  - TextBlock · Text="Rows"
  - NumericUpDown · Minimum="1" · Maximum="100" · Value={RowCount}
  - StackPanel · Orientation="Horizontal"
    - Button · Command={SplitImageCommand} · IsEnabled={CanProcess}
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:grid_2x2
        - TextBlock · Text="Split image"

## User-visible strings in code (`ImageSplitterWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (SelectImageAsync) `Title = "Choose image",`
- (SelectOutputFolderAsync) `Title = "Choose output folder",`
