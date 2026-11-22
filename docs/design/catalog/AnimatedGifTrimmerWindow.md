# AnimatedGifTrimmerWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/AnimatedGifTrimmer/AnimatedGifTrimmerWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Animated GIF trimmer", Background={DynamicResource ShareX.Brush.Background.Main}, Width="900", Height="720", MinWidth="760", MinHeight="620", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Animated GIF trimmer"
  - TextBlock · Text="Animated GIF"
  - TextBlock · Text={InputDisplay} · ToolTip.Tip={InputFilePath}
  - Button · Command={BrowseCommand} · IsEnabled={CanBrowse}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:folder_open
      - TextBlock · Text="Open GIF…"
  - Image · Source={Preview}
  - StackPanel · IsVisible={!HasGif}
    - TextBlock · Text=icon:film
    - TextBlock · Text="Open or drop an animated GIF to begin"
  - StackPanel · Orientation="Horizontal"
    - StackPanel · Orientation="Horizontal"
      - Button · Command={StepBackwardCommand} · IsEnabled={CanEdit} · ToolTip.Tip="Previous frame"
        - TextBlock · Text=icon:step_back
      - Button · Command={TogglePlayCommand} · IsEnabled={CanPlay} · ToolTip.Tip={PlayActionText}
        - TextBlock · Text=icon:play · IsVisible={!IsPlaying}
        - TextBlock · Text=icon:pause · IsVisible={IsPlaying}
      - Button · Command={StepForwardCommand} · IsEnabled={CanEdit} · ToolTip.Tip="Next frame"
        - TextBlock · Text=icon:step_forward
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text={PositionText}
      - TextBlock · Text="/"
      - TextBlock · Text={DurationText}
      - TextBlock · Text={FrameText}
  - AnimatedGifTrimmerTimeline · IsEnabled={CanEdit}
  - ProgressBar · IsVisible={IsWorking} · Value={Progress}
  - Grid · IsEnabled={CanEdit}
    - TextBlock · Text="Start:"
    - TextBox · Text={StartTimeText}
    - Button · Command={SetStartHereCommand} · ToolTip.Tip="Set start here"
      - TextBlock · Text=icon:arrow_left_to_line
    - TextBlock · Text="End:"
    - TextBox · Text={EndTimeText}
    - Button · Command={SetEndHereCommand} · ToolTip.Tip="Set end here"
      - TextBlock · Text=icon:arrow_right_to_line
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text="Duration:"
      - TextBlock · Text={SelectionDurationText}
    - Button · Command={ResetCommand} · ToolTip.Tip="Reset selection"
      - TextBlock · Text=icon:rotate_ccw
  - TextBlock · Text="Trim mode:"
  - RadioButton · IsChecked={Lossless} · IsEnabled={CanBrowse}
    - TextBlock · Text="Lossless"
  - RadioButton · IsChecked={Reencode} · IsEnabled={CanBrowse}
    - TextBlock · Text="Re-encode"
  - StackPanel · Orientation="Horizontal"
    - Button · Command={PrimaryActionCommand} · IsEnabled={CanUsePrimaryAction}
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:scissors · IsVisible={!IsExporting}
        - TextBlock · Text=icon:x · IsVisible={IsExporting}
        - TextBlock · Text={PrimaryActionText}
    - Button · Command={OpenOutputCommand} · IsEnabled={HasOutput} · ToolTip.Tip="Show output folder..."
      - TextBlock · Text=icon:folder_open

## User-visible strings in code (`AnimatedGifTrimmerWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `this, message, "ShareX - Animated GIF trimmer",`
- (SelectInputAsync) `Title = "Open GIF…",`
- (SelectInputAsync) `new FilePickerFileType("GIF files")`
- (SelectInputAsync) `new FilePickerFileType("All files (*.*)") { Patterns = ["*"] }`
- (SelectOutputAsync) `Title = "Save trimmed GIF…",`
- (SelectOutputAsync) `FileTypeChoices = [new FilePickerFileType("GIF files") { Patterns = ["*.gif"] }]`
