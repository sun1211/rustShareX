# ScreenRecordWindow (control outline)

Generated from `$ORIG/ShareX.ScreenCaptureLib/Presentation/ScreenRecording/ScreenRecordWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Screen recording", Width="430", Height="180", CanResize="False", ShowInTaskbar="False", Topmost="True", TransparencyLevelHint="Transparent", Background="Transparent"

- Window · Title="ShareX - Screen recording"
  - ThemeVariantScope
    - Canvas #WindowCanvas
      - RecordingRegionBorder #RegionBorder
      - Border #Toolbar
        - Grid #RecorderControls
          - Border #TimerDragHandle
            - StackPanel · Orientation="Horizontal"
              - Border #StatusIndicator
              - TextBlock #TimerText · Text="00:00:00"
          - StackPanel · Orientation="Horizontal"
            - Button #StartButton
              - StackPanel · Orientation="Horizontal"
                - TextBlock #StartIcon · Text=icon:circle_play
                - TextBlock #StartText · Text="Start"
            - Button #PauseButton
              - StackPanel · Orientation="Horizontal"
                - TextBlock #PauseIcon · Text=icon:pause
                - TextBlock #PauseText · Text="Pause"
            - Button #RestartButton · IsEnabled="False"
              - StackPanel · Orientation="Horizontal"
                - TextBlock · Text=icon:rotate_ccw
                - TextBlock #RestartText · Text="Restart"
            - Button #AbortButton
              - StackPanel · Orientation="Horizontal"
                - TextBlock · Text=icon:x
                - TextBlock #AbortText · Text="Abort"
        - Grid #AbortConfirmation · IsVisible="False"
          - TextBlock · Text="Abort this recording?"
          - Button #CancelAbortButton · Content="Cancel"
          - Button #ConfirmAbortButton · Content="Abort"

## User-visible strings in code (`ScreenRecordWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `_trayStartItem = new NativeMenuItem("Start");`
- (None) `_trayPauseItem = new NativeMenuItem("Pause");`
- (None) `_trayRestartItem = new NativeMenuItem("Restart");`
- (None) `_trayAbortItem = new NativeMenuItem("Abort");`
- (ChangeState) `SetTrayText("ShareX - " + "Waiting...");`
- (ChangeState) `SetTrayText("ShareX - " + "Encoding...");`
- (ChangeStateProgress) `SetTrayText($"ShareX - {"Encoding..."} {progress}%");`
- (UpdateUI) `SetTrayText("ShareX - " + "Click to stop recording.");`
- (UpdateUI) `StartText.Text = "Stop";`
- (UpdateUI) `_trayStartItem.Header = "Stop";`
- (UpdateUI) `? "Click to stop recording."`
- (UpdateUI) `: "Click to start recording."));`
- (UpdateUI) `StartText.Text = paused ? "Stop" : "Start";`
- (UpdateUI) `PauseText.Text = "Resume";`
- (UpdateUI) `_trayPauseItem.Header = "Resume";`
- (UpdateUI) `StartText.Text = "Stop";`
- (UpdateUI) `_trayStartItem.Header = "Stop";`
- (UpdateUI) `PauseText.Text = "Pause";`
- (UpdateUI) `_trayPauseItem.Header = "Pause";`
