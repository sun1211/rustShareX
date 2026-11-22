# ImageResizerWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/ImageResizer/ImageResizerWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="Image resizer", Width="1180", Height="650", MinWidth="960", MinHeight="560", WindowStartupLocation="CenterScreen"

- Window · Title="Image resizer"
  - Button · Command={AddCommand}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:plus
      - TextBlock · Text="Add..."
  - Button · Command={RemoveCommand} · IsEnabled={CanRemove}
    - TextBlock · Text=icon:trash_2
  - TextBlock · Text={ImageCountText}
  - ListBox #ImagesList · ItemsSource={Images} · SelectedItem={SelectedImage} · SelectionMode="Multiple"
    - ListBox.ItemTemplate
      - TextBlock · Text=icon:image
      - TextBlock · Text={.}
  - StackPanel · IsVisible={!HasImages}
    - TextBlock · Text=icon:square_dashed
    - TextBlock · Text="Drop images here or use the Add button"
  - TextBlock · Text={PreviewFilePath}
  - TextBlock · Text={PreviewSizeText}
  - ProgressBar · IsVisible={IsPreviewLoading}
  - Border · IsVisible={HasPreview}
    - ImageComparisonSlider
  - TextBlock · Text=icon:image · IsVisible={!HasImages}
  - TextBlock · Text="Resize image"
  - TextBlock · Text="Width"
  - NumericUpDown · Minimum="1" · Maximum="10000" · Value={Width}
  - TextBlock · Text="Height"
  - NumericUpDown · Minimum="1" · Maximum="10000" · Value={Height}
  - TextBlock · Text="Resize mode"
  - ComboBox · ItemsSource={ResizeModeOptions} · SelectedIndex={SelectedResizeModeIndex}
  - TextBlock · Text="Output"
  - TextBlock · Text="Output format"
  - ComboBox · ItemsSource={OutputFormatOptions} · SelectedIndex={SelectedOutputFormatIndex}
  - Grid · IsVisible={IsJpeg}
    - TextBlock · Text="JPEG quality"
    - Slider · Minimum="0" · Maximum="100" · Value={Quality}
    - TextBlock · Text={Quality}
  - Grid · IsVisible={IsJpeg}
    - TextBlock · Text="Background color"
    - ColorPicker
  - TextBlock · Text="File name template"
  - TextBox · Text={OutputFileName}
  - TextBlock · Text={OutputFolderPath}
  - Button · Command={BrowseOutputFolderCommand} · Content="Browse..."
  - Border · IsVisible={HasMessage}
    - TextBlock · Text={Message}
  - Button · Command={ResizeCommand} · IsEnabled={CanResize}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:maximize_2
      - TextBlock · Text="Resize image"

## User-visible strings in code (`ImageResizerWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (SelectFilesAsync) `Title = "Add images",`
- (SelectOutputFolderAsync) `Title = "Choose output folder",`
