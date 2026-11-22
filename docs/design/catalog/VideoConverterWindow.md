# VideoConverterWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/VideoConverter/VideoConverterWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Video Converter", Width="850", Height="475", MinWidth="700", MinHeight="475", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Video Converter"
  - TextBlock · Text="Input file"
  - TextBlock · Text={InputFileDisplay}
  - Button · Content="Browse..." · Command={BrowseInputCommand} · IsEnabled={IsIdle}
  - TextBlock · Text="Encoding"
  - TextBlock · Text="Video encoder"
  - ComboBox · ItemsSource={x:Static vm:VideoConverterViewModel.Codecs} · SelectedItem={SelectedCodec} · IsEnabled={IsIdle}
    - ComboBox.ItemTemplate
      - TextBlock · Text={DisplayName}
  - StackPanel · IsVisible={ShowsQualityControls}
    - TextBlock · Text="Quality"
    - CheckBox · IsChecked={UseBitrate} · IsVisible={CanChooseRateControl} · IsEnabled={IsIdle}
      - TextBlock · Text="Use a target bitrate"
    - StackPanel · IsVisible={ShowsQualitySlider}
      - TextBlock · Text="Constant quality"
      - TextBlock · Text={VideoQuality}
      - Slider · Minimum={QualityMinimum} · Maximum={QualityMaximum} · Value={VideoQuality} · IsEnabled={IsIdle}
      - TextBlock · Text="Higher quality"
      - TextBlock · Text="Smaller file"
    - StackPanel · IsVisible={ShowsBitrate}
      - TextBlock · Text="Target bitrate"
      - NumericUpDown · Minimum="100" · Maximum="100000" · Increment="100" · Value={VideoBitrate} · IsEnabled={IsIdle}
      - TextBlock · Text="kbps"
  - TextBlock · Text="Output"
  - TextBlock · Text="Folder"
  - TextBox · Text={OutputFolderPath} · PlaceholderText="Choose an output folder" · IsEnabled={IsIdle}
  - Button · Command={BrowseOutputFolderCommand} · IsEnabled={IsIdle}
    - TextBlock · Text=icon:folder_open
  - TextBlock · Text="File name"
  - TextBox · Text={OutputFileName} · PlaceholderText="video-output" · IsEnabled={IsIdle}
  - TextBlock · Text={OutputFilePath}
  - CheckBox · IsChecked={AutoOpenFolder} · IsEnabled={IsIdle}
    - TextBlock · Text="Open the output folder when finished"
  - ProgressBar · Minimum="0" · Maximum="100" · Value={Progress} · IsVisible={IsEncoding}
  - TextBlock · Text={StatusText}
  - Button · Command={StartEncodingCommand} · IsVisible={IsIdle}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:play
      - TextBlock · Text="Start encoding"
  - Button · Command={StopEncodingCommand} · IsVisible={IsEncoding}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:square_stop
      - TextBlock · Text="Stop encoding"

## User-visible strings in code (`VideoConverterWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `(_, _, _) => Task.FromResult(new VideoConversionResult(false, false, "FFmpeg is unavailable.")))`
- (SelectInputFileAsync) `new FilePickerFileType("Video and animation files")`
