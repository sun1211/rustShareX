# VideoThumbnailerWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/VideoThumbnailer/VideoThumbnailerWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Video Thumbnailer", Width="900", Height="650", MinWidth="760", MinHeight="580", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Video Thumbnailer"
  - TextBlock · Text="Video"
  - TextBlock · Text={VideoPath}
  - Button · Content="Browse..." · Command={SelectVideoCommand} · IsEnabled={IsIdle}
  - TextBlock · Text="Thumbnails"
  - TextBlock · Text="Count"
  - NumericUpDown · Minimum="1" · Maximum="100" · Value={ThumbnailCount}
  - TextBlock · Text="Image format"
  - ComboBox · ItemsSource={ImageFormats} · SelectedItem={SelectedImageFormat}
    - ComboBox.ItemTemplate
      - TextBlock · Text={Name}
  - TextBlock · Text="Maximum width"
  - NumericUpDown · Minimum="0" · Maximum="10000" · Value={MaxThumbnailWidth} · PlaceholderText="0 keeps original size"
  - TextBlock · Text="Filename suffix"
  - TextBox · Text={FilenameSuffix}
  - TextBlock · Text="Choose a random frame for each thumbnail"
  - ToggleSwitch · IsChecked={RandomFrame}
  - TextBlock · Text="Output"
  - TextBlock · Text="Save to"
  - ComboBox · ItemsSource={OutputLocations} · SelectedItem={SelectedOutputLocation}
    - ComboBox.ItemTemplate
      - TextBlock · Text={Name}
  - Grid · IsVisible={IsCustomOutput}
    - TextBox · Text={CustomOutputDirectory} · PlaceholderText="Choose an output folder"
    - Button · Content="Browse..." · Command={SelectOutputFolderCommand} · IsEnabled={IsIdle}
  - TextBlock · Text="Upload created thumbnails"
  - ToggleSwitch · IsChecked={UploadThumbnails}
  - TextBlock · Text="Open output folder when finished"
  - ToggleSwitch · IsChecked={OpenDirectory}
  - StackPanel · Orientation="Horizontal"
    - TextBlock · Text="Combined contact sheet"
  - ToggleSwitch · IsChecked={CombineScreenshots} · IsEnabled={IsIdle}
  - Grid · IsEnabled={CombinedOptionsEnabled}
    - TextBlock · Text="Columns"
    - NumericUpDown · Minimum="1" · Maximum="20" · Value={ColumnCount}
    - TextBlock · Text="Outer padding"
    - NumericUpDown · Minimum="0" · Maximum="500" · Value={Padding}
    - TextBlock · Text="Thumbnail spacing"
    - NumericUpDown · Minimum="0" · Maximum="500" · Value={Spacing}
    - TextBlock · Text="Add video information"
    - ToggleSwitch · IsChecked={AddVideoInfo}
    - TextBlock · Text="Show timestamps"
    - ToggleSwitch · IsChecked={AddTimestamp}
    - TextBlock · Text="Draw thumbnail shadows"
    - ToggleSwitch · IsChecked={DrawShadow}
    - TextBlock · Text="Draw thumbnail borders"
    - ToggleSwitch · IsChecked={DrawBorder}
    - TextBlock · Text="Keep individual screenshots"
    - ToggleSwitch · IsChecked={KeepScreenshots}
  - ProgressBar · Minimum="0" · Maximum={ProgressMaximum} · Value={ProgressValue} · IsVisible={IsBusy}
  - TextBlock · Text={ErrorMessage} · IsVisible={HasError}
  - Button · Command={StartCommand} · IsEnabled={CanStart}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:images
      - TextBlock · Text="Create thumbnails"

## User-visible strings in code (`VideoThumbnailerWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (SelectVideoAsync) `Title = "Select video",`
- (SelectVideoAsync) `new FilePickerFileType("Video files")`
- (SelectOutputFolderAsync) `Title = "Select output folder",`
