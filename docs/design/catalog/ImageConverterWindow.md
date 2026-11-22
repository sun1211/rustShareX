# ImageConverterWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/ImageConverter/ImageConverterWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="Image converter", Width="1180", Height="650", MinWidth="960", MinHeight="560", WindowStartupLocation="CenterScreen"

- Window · Title="Image converter"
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
  - TextBlock · Text="Output"
  - TextBlock · Text="Output format:"
  - ComboBox · ItemsSource={OutputFormatOptions} · SelectedIndex={SelectedOutputFormatIndex}
  - Grid · IsVisible={HasQuality}
    - TextBlock #QualityLabel · Text={QualityLabel} · ToolTip.Tip={QualityHint}
    - Slider #QualitySlider · Minimum="0" · Maximum="100" · Value={Quality} · ToolTip.Tip={QualityHint}
    - TextBlock · Text={Quality}
  - StackPanel #PngOptionsPanel · IsVisible={IsPng}
    - TextBlock · Text="PNG bit depth:"
    - ComboBox #PngBitDepthBox · ItemsSource={PngBitDepthOptions} · SelectedIndex={SelectedPngBitDepthIndex}
    - TextBlock · ToolTip.Tip="0 = no compression, 1 = fastest, 9 = smallest files. All levels are lossless." · Text="PNG compression level:"
    - ComboBox #PngCompressionLevelBox · ItemsSource={PngCompressionLevelOptions} · ToolTip.Tip="0 = no compression, 1 = fastest, 9 = smallest files. All levels are lossless." · SelectedItem={PngCompressionLevel}
    - TextBlock · Text="PNG filter:"
    - ComboBox #PngFilterBox · ItemsSource={PngFilterOptions} · SelectedIndex={SelectedPngFilterIndex}
  - StackPanel #BmpOptionsPanel · IsVisible={IsBmp}
    - TextBlock · Text="BMP bit depth:"
    - ComboBox #BmpBitDepthBox · ItemsSource={BmpBitDepthOptions} · SelectedIndex={SelectedBmpBitDepthIndex}
  - StackPanel #GifOptionsPanel · IsVisible={IsGif}
    - TextBlock · Text="Quality:"
    - ComboBox #GifQualityBox · ItemsSource={GifQualityOptions} · SelectedIndex={SelectedGifQualityIndex}
  - StackPanel #JpegSubsamplingPanel · IsVisible={IsJpeg}
    - TextBlock · ToolTip.Tip="4:4:4 preserves more color detail around text and sharp edges, but usually produces larger files." · Text="JPEG chroma subsampling:"
    - ComboBox #JpegSubsamplingBox · ItemsSource={JpegSubsamplingOptions} · ToolTip.Tip="4:4:4 preserves more color detail around text and sharp edges, but usually produces larger files." · SelectedIndex={SelectedJpegSubsamplingIndex}
  - CheckBox #WebpLosslessBox · IsVisible={IsWebp} · IsChecked={WebpLossless} · Content="Lossless:"
  - Grid · IsVisible={HasBackgroundColor}
    - TextBlock · Text="Background color:"
    - ColorPicker
  - TextBlock · Text="File name template:"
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
  - Button · Command={ConvertCommand} · IsEnabled={CanConvert}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:refresh_cw
      - TextBlock · Text="Convert images"

## User-visible strings in code (`ImageConverterWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (SelectFilesAsync) `Title = "Add images",`
- (SelectOutputFolderAsync) `Title = "Choose output folder",`
