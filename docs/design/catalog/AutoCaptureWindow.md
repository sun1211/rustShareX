# AutoCaptureWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/AutoCapture/AutoCaptureWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Auto capture", Width="460", Height="430", MinWidth="420", MinHeight="390", CanResize="False", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Auto capture"
  - ThemeVariantScope
    - RadioButton #CustomRegionRadio · Content="Custom region" · IsChecked="True"
    - RadioButton #FullscreenRadio · Content="Fullscreen"
    - TextBlock #RegionText · Text="No region selected"
    - Button #SelectRegionButton · Click="OnSelectRegionClick"
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:scan
        - TextBlock · Text="Select region..."
    - TextBlock · Text="Repeat time:"
    - NumericUpDown #RepeatTimeInput · Minimum="1" · Maximum="86400" · Increment="0.1"
    - TextBlock · Text="seconds"
    - CheckBox #AutoMinimizeInput · Content="Automatically minimize to tray"
    - CheckBox #WaitUploadsInput · Content="Wait until tasks complete"
    - Button #ExecuteButton · IsEnabled="False" · Click="OnExecuteClick"
      - StackPanel · Orientation="Horizontal"
        - TextBlock #ExecuteIcon · Text=icon:play
        - TextBlock #ExecuteText · Text="Start"
    - TextBlock #StatusIcon · Text=icon:timer
    - TextBlock #StatusText · Text="Ready"
    - ProgressBar #StatusProgress · Minimum="0" · Maximum="100" · Value="0"

## User-visible strings in code (`AutoCaptureWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `ToolTipText = "ShareX - Auto capture",`
- (Start) `ExecuteText.Text = "Stop";`
- (Stop) `StatusText.Text = "Ready";`
- (Stop) `ExecuteText.Text = "Start";`
- (UpdateStatus) `"Time left: {0} s ({1}%) — Total: {2}",`
- (UpdateRegion) `? "No region selected"`
- (UpdateRegion) `"X: {0}, Y: {1}, Width: {2}, Height: {3}",`
