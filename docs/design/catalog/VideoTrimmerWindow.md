# VideoTrimmerWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/VideoTrimmer/VideoTrimmerWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Video trimmer", Background={DynamicResource ShareX.Brush.Background.Main}, Width="900", Height="720", MinWidth="760", MinHeight="620", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Video trimmer"
  - TextBlock · Text="Video"
  - TextBlock · Text={InputDisplay} · ToolTip.Tip={InputFilePath}
  - Button · Command={BrowseCommand} · IsEnabled={CanBrowse}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:folder_open
      - TextBlock · Text="Open video…"
  - WindowsMediaPlayer #Player · IsVisible={HasVideo}
  - StackPanel · IsVisible={!HasVideo}
    - TextBlock · Text=icon:film
    - TextBlock · Text="Open or drop a video to begin"
  - StackPanel · Orientation="Horizontal"
    - StackPanel · Orientation="Horizontal"
      - Button · Command={StepBackwardCommand} · IsEnabled={CanEdit} · ToolTip.Tip="Previous frame"
        - TextBlock · Text=icon:step_back
      - Button · Command={TogglePlayCommand} · IsEnabled={CanEdit} · ToolTip.Tip={PlayActionText}
        - TextBlock · Text=icon:play · IsVisible={!IsPlaying}
        - TextBlock · Text=icon:pause · IsVisible={IsPlaying}
      - Button · Command={StepForwardCommand} · IsEnabled={CanEdit} · ToolTip.Tip="Next frame"
        - TextBlock · Text=icon:step_forward
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text={PositionText}
      - TextBlock · Text="/"
      - TextBlock · Text={DurationText}
  - TextBlock · Text={StatusText} · IsVisible={HasStatus}
  - VideoTrimmerTimeline · IsEnabled={CanEdit}
  - ProgressBar · IsVisible={IsWorking} · Value={Progress}
  - Grid · IsEnabled={CanEdit}
    - TextBlock · Text="Start:"
    - TextBox · Text={StartTimeText}
    - Button · Command={SetStartCommand} · ToolTip.Tip="Set start here"
      - TextBlock · Text=icon:arrow_left_to_line
    - TextBlock · Text="End:"
    - TextBox · Text={EndTimeText}
    - Button · Command={SetEndCommand} · ToolTip.Tip="Set end here"
      - TextBlock · Text=icon:arrow_right_to_line
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text="Duration:"
      - TextBlock · Text={SelectionDurationText}
    - Button · Command={ResetCommand} · ToolTip.Tip="Reset selection"
      - TextBlock · Text=icon:rotate_ccw
  - TextBlock · Text="Trim mode:"
  - RadioButton · IsChecked={Lossless} · IsEnabled={CanBrowse} · ToolTip.Tip="Copies the original streams without re-encoding. Cut points may shift to nearby keyframes."
    - TextBlock · Text="Lossless"
  - RadioButton · IsChecked={Precise} · IsEnabled={CanBrowse} · ToolTip.Tip="Re-encodes to H.264 / AAC MP4 for exact cut points."
    - TextBlock · Text="Re-encode"
  - StackPanel · Orientation="Horizontal"
    - Button · Command={PrimaryActionCommand} · IsEnabled={CanUsePrimaryAction}
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:scissors · IsVisible={!IsExporting}
        - TextBlock · Text=icon:x · IsVisible={IsExporting}
        - TextBlock · Text={PrimaryActionText}
    - Button · Command={OpenOutputCommand} · IsEnabled={HasOutput} · ToolTip.Tip="Show output folder..."
      - TextBlock · Text=icon:folder_open

## User-visible strings in code (`VideoTrimmerWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `this, message, "ShareX - Video trimmer",`
- (SelectInputAsync) `Title = "Open video…",`
- (SelectInputAsync) `new FilePickerFileType("Video files")`
- (SelectInputAsync) `new FilePickerFileType("All files (*.*)") { Patterns = ["*"] }`
- (SelectOutputAsync) `Title = "Save trimmed video…",`
- (SelectOutputAsync) `FileTypeChoices = [new FilePickerFileType("Video files") { Patterns = ["*" + extension] }]`
