# AfterUploadWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/AfterUpload/AfterUploadWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - After upload", Width="940", Height="580", MinWidth="760", MinHeight="460", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - After upload"
  - TextBlock · Text=icon:circle_check
  - TextBlock · Text="Upload complete"
  - TextBlock · Text={ResultText}
  - TextBlock · Text=icon:link
  - TextBlock · Text="Clipboard formats"
  - ListBox #FormatList · ItemsSource={Formats} · SelectedIndex="0"
    - ListBox.ItemTemplate
      - TextBlock · Text={Group}
      - TextBlock · Text={Description}
      - TextBlock · Text={Text} · ToolTip.Tip={Text}
  - Border #PreviewSurface
    - Image #PreviewImage
      - Image.ContextMenu
        - ContextMenu
          - MenuItem · Header="Copy preview image" · Click="OnCopyImageClick"
    - StackPanel #EmptyPreview
      - TextBlock · Text=icon:link
      - TextBlock · Text="No image preview available"
    - Border #ImageSizeBadge
      - TextBlock #ImageSizeText
  - Button #CopyImageButton · ToolTip.Tip="Copy image" · Click="OnCopyImageClick"
    - TextBlock · Text=icon:image
  - Button #CopyLinkButton · ToolTip.Tip="Copy selected format" · Click="OnCopyLinkClick"
    - TextBlock · Text=icon:copy
  - Button #OpenLinkButton · ToolTip.Tip="Open link" · Click="OnOpenLinkClick"
    - TextBlock · Text=icon:external_link
  - Button #OpenFileButton · ToolTip.Tip="Open file" · Click="OnOpenFileClick"
    - TextBlock · Text=icon:file
  - Button #OpenFolderButton · ToolTip.Tip="Open containing folder" · Click="OnOpenFolderClick"
    - TextBlock · Text=icon:folder
  - Button · Content="Close" · Click="OnCloseClick"

## User-visible strings in code (`AfterUploadWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `Title = $"{"ShareX - After upload"} - {displayName}";`
- (CreateFormats) `AddFormat(formats, "Custom", format.Description, _parser.Parse(_info, format.Format));`
- (GetFormatGroup) `LinkFormatEnum.ForumImage or LinkFormatEnum.ForumLinkedImage => "Forums",`
- (GetFormatGroup) `LinkFormatEnum.LocalFilePath or LinkFormatEnum.LocalFilePathUri => "Local",`
- (GetFormatGroup) `_ => "Links"`
