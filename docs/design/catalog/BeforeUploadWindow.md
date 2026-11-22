# BeforeUploadWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/BeforeUpload/BeforeUploadWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Before upload", Width="900", Height="560", MinWidth="720", MinHeight="460", Topmost="True", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Before upload"
  - TextBlock · Text=icon:upload
  - TextBlock · Text="Before upload"
  - TextBlock #PromptText
  - TextBlock · Text=icon:upload
  - TextBlock · Text="Destination"
  - ListBox #DestinationList · ItemsSource={DestinationOptions}
    - ListBox.ItemTemplate
      - RadioButton · Content={Label} · IsChecked={IsSelected}
  - Border #PreviewSurface
    - Image #PreviewImage
      - Image.ContextMenu
        - ContextMenu
          - MenuItem · Header="Copy preview image" · Click="OnCopyPreviewClick"
    - StackPanel #EmptyPreview
      - TextBlock · Text=icon:file_text
      - TextBlock #EmptyPreviewText
    - Border #ImageSizeBadge
      - TextBlock #ImageSizeText
  - Button · Content="Cancel" · Click="OnCancelClick"
  - Button · Content="Upload" · Click="OnUploadClick"

## User-visible strings in code (`BeforeUploadWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (GetDestinationLabel) `return string.Format("Custom [{0}]", uploader);`
- (UpdatePrompt) `? "Please choose a destination."`
- (UpdatePrompt) `"{0} is about to be uploaded to {1}. You may choose a different destination.",`
- (LoadPreview) `EmptyPreviewText.Text = string.IsNullOrEmpty(_info.FileName) ? "No preview available" : _info.FileName;`
