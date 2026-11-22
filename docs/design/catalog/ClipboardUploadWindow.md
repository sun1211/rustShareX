# ClipboardUploadWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/ClipboardUpload/ClipboardUploadWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Width="620", Height="500", MinWidth="480", MinHeight="380", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window
  - TextBlock · Text=icon:clipboard
  - TextBlock #HeaderTitle
  - TextBlock #ClipboardSummary
  - Border #ImagePreviewContainer
    - Image #ImagePreview
  - TextBox #TextPreview · IsReadOnly="True" · AcceptsReturn="True"
  - ListBox #FilePreview
  - TextBlock #EmptyPreview
  - CheckBox #DontShowAgainCheckBox · Content="Don't show this window again"
  - StackPanel · Orientation="Horizontal"
    - Button · Content="Cancel" · Click="OnCancelClick"
    - Button #UploadButton · Content="Upload" · Click="OnUploadClick"

## User-visible strings in code (`ClipboardUploadWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `Title = $"ShareX - {"Clipboard upload"}";`
- (None) `HeaderTitle.Text = "Clipboard upload";`
- (LoadClipboardContent) `"Clipboard content: Image, Size: {0} × {1}",`
- (LoadClipboardContent) `"Clipboard content: Text, Length: {0}",`
- (LoadClipboardContent) `"Clipboard content: Files, Count: {0}",`
- (LoadClipboardContent) `ClipboardSummary.Text = "Clipboard is empty or contains unsupported data.";`
