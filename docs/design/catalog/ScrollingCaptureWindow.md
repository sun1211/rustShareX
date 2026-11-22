# ScrollingCaptureWindow (control outline)

Generated from `$ORIG/ShareX.ScreenCaptureLib/Presentation/ScrollingCapture/ScrollingCaptureWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Scrolling capture", Width="900", Height="650", MinWidth="620", MinHeight="440", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Scrolling capture"
  - Button #CaptureButton · Click="OnCaptureClick"
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:scan_line
      - TextBlock · Text="Capture..."
  - Button #UploadButton · IsEnabled="False" · Click="OnUploadClick"
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:upload
      - TextBlock · Text="Upload / Save"
  - Button #CopyButton · IsEnabled="False" · Click="OnCopyClick"
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:copy
      - TextBlock · Text="Copy"
  - Button #OptionsButton · Click="OnOptionsClick"
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:settings_2
      - TextBlock · Text="Options..."
  - Button · Click="OnHelpClick" · ToolTip.Tip="Scrolling screenshot help"
    - TextBlock · Text=icon:circle_help
  - ScrollViewer #PreviewScrollViewer
    - Image #PreviewImage
  - StackPanel #EmptyState
    - TextBlock · Text=icon:scroll_text
    - TextBlock · Text="Select a scrollable window to begin"
  - TextBlock #StatusIcon · Text=icon:circle_dashed
  - TextBlock #StatusText · Text="Ready"
  - TextBlock #ResultSizeText
  - Border #OptionsOverlay · IsVisible="False"
    - TextBlock · Text=icon:settings_2
    - TextBlock · Text="Scrolling capture options"
    - TextBlock · Text="Start delay:"
    - NumericUpDown #StartDelayInput · Minimum="100" · Maximum="5000" · Increment="100"
    - TextBlock · Text="ms"
    - TextBlock · Text="Scroll delay:"
    - NumericUpDown #ScrollDelayInput · Minimum="100" · Maximum="5000" · Increment="100"
    - TextBlock · Text="ms"
    - TextBlock · Text="Scroll method:"
    - ComboBox #ScrollMethodInput
    - TextBlock #ScrollAmountLabel · Text="Scroll amount:"
    - NumericUpDown #ScrollAmountInput · Minimum="1" · Maximum="6" · Increment="1"
    - TextBlock #ScrollAmountHint · Text="times"
    - CheckBox #AutoScrollTopInput · Content="Automatically scroll to top"
    - CheckBox #AutoIgnoreBottomEdgeInput · Content="Auto ignore bottom edge"
    - CheckBox #ShowRegionInput · Content="Show scrolling capture region"
    - CheckBox #AutoUploadInput · Content="Automatically upload / save"
    - StackPanel · Orientation="Horizontal"
      - Button · Click="OnCancelOptionsClick" · Content="Cancel"
      - Button · Click="OnSaveOptionsClick" · Content="OK"

## User-visible strings in code (`ScrollingCaptureWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (StartStopAsync) `StatusText.Text = "Stopping capture...";`
- (OnActivated) `StatusText.Text = "Stopping capture...";`
- (SelectWindowAsync) `StatusText.Text = "Window selection cancelled";`
- (CaptureSelectedWindowAsync) `StatusText.Text = "Capturing...";`
- (SetStatus) `StatusText.Text = "Capture failed";`
- (SetStatus) `StatusText.Text = "Capture partially successful";`
- (SetStatus) `StatusText.Text = "Capture successful";`
