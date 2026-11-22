# ImageWatermarkWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/ImageWatermark/ImageWatermarkWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="Image watermark", Width="1220", Height="700", MinWidth="1000", MinHeight="600", WindowStartupLocation="CenterScreen"

- Window · Title="Image watermark"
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
  - TextBlock · Text="Watermark"
  - TextBlock · Text="Watermark type"
  - ComboBox · ItemsSource={WatermarkTypeOptions} · SelectedIndex={SelectedWatermarkTypeIndex}
  - StackPanel · IsVisible={IsTextWatermark}
    - TextBlock · Text="Text"
    - TextBox · Text={WatermarkText}
    - TextBlock · Text="Font size"
    - NumericUpDown · Minimum="1" · Maximum="500" · Value={TextSize}
    - TextBlock · Text="Color"
    - ColorPicker
  - StackPanel · IsVisible={IsImageWatermark}
    - TextBlock · Text="Image"
    - TextBlock · Text={WatermarkImagePath}
    - Button · Command={BrowseWatermarkImageCommand} · Content="Browse..."
    - TextBlock · Text="Scale"
    - Slider · Minimum="1" · Maximum="100" · Value={ImageScale}
    - TextBlock · Text={ImageScale}
  - TextBlock · Text="Position"
  - ComboBox · ItemsSource={PositionOptions} · SelectedIndex={SelectedPositionIndex}
  - TextBlock · Text="Margin"
  - NumericUpDown · Minimum="0" · Maximum="10000" · Value={Margin}
  - TextBlock · Text="Opacity"
  - Slider · Minimum="0" · Maximum="100" · Value={Opacity}
  - TextBlock · Text={Opacity}
  - TextBlock · Text="Rotation"
  - Slider · Minimum="-180" · Maximum="180" · Value={Rotation}
  - TextBlock · Text={Rotation}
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
  - TextBlock · Text={PreviewFilePath}
  - TextBlock · Text={PreviewSizeText}
  - ProgressBar · IsVisible={IsPreviewLoading}
  - Border · IsVisible={HasPreview}
    - ImageComparisonSlider
  - TextBlock · Text=icon:image · IsVisible={!HasImages}
  - Button · Command={ApplyCommand} · IsEnabled={CanApply}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:stamp
      - TextBlock · Text="Apply watermark"

## User-visible strings in code (`ImageWatermarkWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (SelectFilesAsync) `Title = "Add images",`
- (SelectWatermarkImageAsync) `Title = "Select image",`
- (SelectOutputFolderAsync) `Title = "Choose output folder",`
