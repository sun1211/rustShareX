# URLUploadWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/URLUpload/URLUploadWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - URL upload", Width="620", SizeToContent="Height", MinWidth="480", CanResize="False", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - URL upload"
  - TextBlock · Text=icon:link
  - TextBlock · Text="URL upload"
  - TextBlock #PromptText
  - TextBlock · Text="URL"
  - TextBox #URLTextBox · PlaceholderText="https://example.com/file"
  - TextBlock #ValidationText · Text="Enter a valid HTTP, HTTPS, or FTP URL." · IsVisible="False"
  - StackPanel · Orientation="Horizontal"
    - Button · Content="Cancel" · Click="OnCancelClick"
    - Button #UploadButton · Content="Upload" · Click="OnUploadClick"

## User-visible strings in code (`URLUploadWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `PromptText.Text = "URL to download and upload";`
