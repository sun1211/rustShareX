# MultiUploadConfirmationWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/UploadConfirmation/MultiUploadConfirmationWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Upload files", Width="440", MinWidth="360", SizeToContent="Height", CanResize="False", Topmost="True", ShowInTaskbar="False", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Upload files"
  - ThemeVariantScope
    - TextBlock · Text=icon:files
    - TextBlock #MessageText
    - CheckBox #DontShowAgainCheckBox · Content="Don't show this message again."
    - StackPanel · Orientation="Horizontal"
      - Button · Content="Upload" · Click="OnUploadClick"
      - Button · Content="Cancel" · Click="OnCancelClick"

## User-visible strings in code (`MultiUploadConfirmationWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `"Are you sure you want to upload {0} files?",`
