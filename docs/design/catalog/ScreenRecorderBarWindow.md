# ScreenRecorderBarWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/ScreenRecording/ScreenRecorderBarWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="Built-in screen recorder", CanResize="False", ShowInTaskbar="False", Topmost="True", SizeToContent="WidthAndHeight", TransparencyLevelHint="Transparent", Background="Transparent"

- Window · Title="Built-in screen recorder"
  - ThemeVariantScope
    - Grid #Toolbar
    - TextBlock #ErrorMessage · IsVisible="False"
    - Border #SettingsPanel · IsVisible="False"
      - TextBlock #PanelTitle
      - Button #ClosePanelButton
      - ScrollViewer #PanelScroll
        - ContentControl #PanelContent

## User-visible strings in code (`ScreenRecorderBarWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `_recordButton = ActionButton("Record", icon:circle, RequestRecord, toolbar: true);`
- (None) `AddSource("System audio", icon:volume_2,`
- (None) `"Default output device", "Unavailable output device");`
- (None) `AddSource("Microphone", icon:mic,`
- (None) `"Default microphone", "Unavailable microphone");`
- (None) `AddSource("Camera", icon:video,`
- (None) `"First available camera", "Camera unavailable");`
- (None) `ToolTip.SetTip(ClosePanelButton, "Close");`
- (None) `AutomationProperties.SetName(ClosePanelButton, "Close");`
- (RequestRecord) `ShowError("The selected recording window is no longer available.");`
- (BuildBar) `_recordButton.Content = ButtonContent("Record", icon:circle, toolbar: true);`
- (BuildBar) `StackPanel startDelay = (StackPanel)SplitControl("Start delay", icon:timer,`
- (BuildBar) `inputs.Children.Add(ToggleControl("Cursor", icon:mouse_pointer_2,`
- (BuildBar) `inputs.Children.Add(SplitControl("Mouse highlighter", icon:mouse_pointer_click,`
- (BuildBar) `() => ShowPanel("highlighter", "Mouse highlighter", BuildHighlighterPanel)));`
- (BuildBar) `Button options = ActionButton("Options", icon:settings,`
- (BuildBar) `() => ShowPanel("options", "Options", BuildOptionsPanel), toolbar: true);`
- (BuildBar) `Button cancel = ActionButton("Cancel", icon:x, Cancel, iconOnly: true);`
- (UpdateStartDelay) `_startDelayToggle.Content = ButtonContent("Start delay", icon:timer, enabled, toolbar: true);`
- (UpdateStartDelay) `ToolTip.SetTip(_startDelayToggle, TwoLineToolTip("Start delay",`
- (UpdateStartDelay) `enabled ? StartDelayLabel(Capture.ScreenRecordStartDelay) : "Off"));`
- (StartDelayLabel) `1 => "1 second",`
- (StartDelayLabel) `2 => "2 seconds",`
- (StartDelayLabel) `3 => "3 seconds",`
- (StartDelayLabel) `4 => "4 seconds",`
- (StartDelayLabel) `5 => "5 seconds",`
- (StartDelayLabel) `_ => $"{delay:0.##} {"seconds"}"`
- (BuildSourcePanel) `? ReferenceEquals(source, _sources[2]) ? "No cameras detected" : $"{source.DefaultLabel} ({source.UnavailableLabel})"`
- (BuildSourcePanel) `Button refresh = ActionButton("Refresh devices", icon:refresh_cw, Refresh, iconOnly: true);`
- (BuildCameraPanel) `overlay.Children.Add(Hint("Layout preview"));`
- (BuildCameraPanel) `overlay.Children.Add(Row("Shape:",`
- (BuildCameraPanel) `value => value == CameraOverlayShape.Circle ? "Circle" : "Rectangle")));`
- (BuildCameraPanel) `overlay.Children.Add(Row("Placement:",`
- (BuildCameraPanel) `CameraOverlayPosition.TopLeft => "Top left",`
- (BuildCameraPanel) `CameraOverlayPosition.TopRight => "Top right",`
- (BuildCameraPanel) `CameraOverlayPosition.BottomLeft => "Bottom left",`
- (BuildCameraPanel) `_ => "Bottom right"`
- (BuildCameraPanel) `overlay.Children.Add(Row("Width (% of recording):",`
- (BuildCameraPanel) `overlay.Children.Add(Row("Margin (pixels):",`
- (BuildCameraPanel) `capture.Children.Add(Row("Capture resolution:",`
- (BuildCameraPanel) `capture.Children.Add(Row("Camera FPS:",`
- (BuildCameraPanel) `return Tabs(("Overlay", overlay), ("Capture", capture));`
- (BuildOptionsPanel) `recording.Children.Add(Row("Screen recording FPS:",`
- (BuildOptionsPanel) `recording.Children.Add(Row("Video bitrate (kbps):",`
- (BuildOptionsPanel) `recording.Children.Add(Check("Use fixed duration", Capture.ScreenRecordFixedDuration,`
- (BuildOptionsPanel) `recording.Children.Add(Row("Duration (seconds):", duration));`
- (BuildOptionsPanel) `bar.Children.Add(Check("Show recorder bar before recording", Capture.ScreenRecordShowBar, value => Capture.ScreenRecordShowBar = value));`
- (BuildOptionsPanel) `bar.Children.Add(Check("Show recording timer", Capture.ScreenRecordShowTimer, value => Capture.ScreenRecordShowTimer = value));`
- (BuildOptionsPanel) `bar.Children.Add(Check("Show recording toolbar button labels", Capture.ScreenRecordShowButtonLabels,`
- (BuildOptionsPanel) `return Tabs(("Recording", recording), ("Bar", bar));`
- (SplitControl) `Button arrow = ActionButton(string.Format("{0} options", label), icon:chevron_down,`
- (ButtonContent) `Text = enabled.Value ? "On" : "Off",`
- (VolumeControl) `AutomationProperties.SetName(volume, "Recording volume (%)");`
- (VolumeControl) `panel.Children.Add(Row("Recording volume (%)", percentage));`
