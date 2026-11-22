# VideoPlayerWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/VideoPlayer/VideoPlayerWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title={WindowTitle}, Background={DynamicResource ShareX.Brush.Background.Main}, Width="960", Height="600", MinWidth="540", MinHeight="320", WindowStartupLocation="CenterScreen"

- Window · Title={WindowTitle}
  - Border #VideoViewport
    - WindowsMediaPlayer #Player · IsVisible={HasVideo}
    - StackPanel · IsVisible={!HasVideo}
      - TextBlock · Text=icon:film
      - TextBlock · Text={StatusText}
      - ProgressBar · IsVisible={IsLoading}
    - Popup #ControlsPopup · Placement="AnchorAndGravity"
      - Border #PlaybackControls
        - Button #OpenButton · Command={BrowseCommand} · ToolTip.Tip="Open video…"
          - TextBlock · Text=icon:folder_open
        - Button · Command={StepBackwardCommand} · IsEnabled={HasVideo} · ToolTip.Tip="Previous frame"
          - TextBlock · Text=icon:step_back
        - Button #PlayButton · Command={TogglePlayCommand} · IsEnabled={HasVideo} · ToolTip.Tip={PlayActionText}
          - TextBlock · Text=icon:play · IsVisible={!IsPlaying}
          - TextBlock · Text=icon:pause · IsVisible={IsPlaying}
        - Button · Command={StepForwardCommand} · IsEnabled={HasVideo} · ToolTip.Tip="Next frame"
          - TextBlock · Text=icon:step_forward
        - TextBlock · Text={TimeText}
        - Button · Command={ToggleMuteCommand} · ToolTip.Tip={MuteActionText}
          - TextBlock · Text=icon:volume_2 · IsVisible={!SoundOff}
          - TextBlock · Text=icon:volume_x · IsVisible={SoundOff}
        - Slider · Minimum="0" · Maximum="1" · Value={Volume} · ToolTip.Tip="Playback volume"
        - Button #FullscreenButton · Click="OnFullscreenClick" · ToolTip.Tip="Fullscreen"
          - TextBlock #FullscreenIcon · Text=icon:maximize
        - Slider #SeekSlider · Minimum="0" · Maximum={Duration} · Value={Position} · IsEnabled={HasVideo}

## User-visible strings in code (`VideoPlayerWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (SelectInputAsync) `Title = "Open video…",`
- (SelectInputAsync) `new FilePickerFileType("Video files")`
- (SelectInputAsync) `new FilePickerFileType("All files (*.*)") { Patterns = ["*"] }`
- (ToggleFullscreen) `string actionText = fullscreen ? "Exit fullscreen" : "Fullscreen";`
