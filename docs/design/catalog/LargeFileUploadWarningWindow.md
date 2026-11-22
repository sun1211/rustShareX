# LargeFileUploadWarningWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/UploadConfirmation/LargeFileUploadWarningWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Large file upload", Width="440", MinWidth="360", SizeToContent="Height", CanResize="False", Topmost="True", ShowInTaskbar="False", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Large file upload"
  - ThemeVariantScope
    - TextBlock · Text=icon:triangle_alert
    - TextBlock #MessageText
    - CheckBox #DontShowAgainCheckBox · Content="Don't show this message again."
    - StackPanel · Orientation="Horizontal"
      - Button · Content="Continue" · Click="OnContinueClick"
      - Button · Content="Cancel" · Click="OnCancelClick"

## User-visible strings in code (`LargeFileUploadWarningWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `MessageText.Text = "You are attempting to upload a large file.";`
