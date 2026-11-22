# TextUploadWindow (control outline)

Generated from `$ORIG/ShareX.UploadersLib/Presentation/TextUpload/TextUploadWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Text upload", Width="680", Height="560", MinWidth="480", MinHeight="380", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Text upload"
  - TextBlock · Text=icon:file_text
  - TextBlock · Text="Text upload"
  - TextBlock · Text="Enter or paste the text you want to upload."
  - TextBox #ContentTextBox · AcceptsReturn="True"
  - TextBlock #CharacterCountText
  - StackPanel · Orientation="Horizontal"
    - Button · Content="Cancel" · Click="OnCancelClick"
    - Button · Content="Upload" · Click="OnUploadClick"

## User-visible strings in code (`TextUploadWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (UpdateCharacterCount) `? "{0:N0} character"`
- (UpdateCharacterCount) `: "{0:N0} characters",`
