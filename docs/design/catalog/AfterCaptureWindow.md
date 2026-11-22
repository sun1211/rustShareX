# AfterCaptureWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/AfterCapture/AfterCaptureWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - After capture", Width="1040", Height="680", MinWidth="820", MinHeight="540", Topmost="True", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - After capture"
  - TextBlock · Text=icon:image
  - TextBlock · Text="After capture"
  - TextBlock · Text="Review the captured content and choose what happens next."
  - ListBox #SectionNavigation · SelectedIndex="0"
    - ListBox.ItemsPanel
      - StackPanel · Orientation="Horizontal"
    - ListBoxItem
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:image
        - TextBlock · Text="After capture"
    - ListBoxItem
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:upload
        - TextBlock · Text="Destinations"
    - ListBoxItem
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:clipboard_list
        - TextBlock · Text="After upload"
  - ListBox #AfterCaptureOptionsPanel · ItemsSource={AfterCaptureOptions}
    - ListBox.ItemTemplate
      - CheckBox · Content={Label} · IsChecked={IsChecked}
  - ListBox #DestinationOptionsPanel · IsVisible="False" · ItemsSource={DestinationOptions}
    - ListBox.ItemTemplate
      - RadioButton · Content={Label} · IsChecked={IsSelected}
  - ListBox #AfterUploadOptionsPanel · IsVisible="False" · ItemsSource={AfterUploadOptions}
    - ListBox.ItemTemplate
      - CheckBox · Content={Label} · IsChecked={IsChecked}
  - TextBlock · Text="File name"
  - TextBox #FileNameTextBox
  - Button #CopyButton · ToolTip.Tip="Copy image" · Click="OnCopyClick"
    - TextBlock · Text=icon:copy
  - Button · Content="Cancel" · Click="OnCancelClick"
  - Button · Content="Continue" · Click="OnContinueClick"
  - Border #PreviewSurface
    - Image #PreviewImage
      - Image.ContextMenu
        - ContextMenu
          - MenuItem · Header="Copy preview image" · Click="OnCopyPreviewClick"
    - StackPanel #EmptyPreview
      - TextBlock · Text=icon:file_video
      - TextBlock #EmptyPreviewText
    - Border #ImageSizeBadge
      - TextBlock #ImageSizeText

## User-visible strings in code (`AfterCaptureWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (LoadPreview) `? "No image preview available"`
- (GetCustomDestinationLabel) `: string.Format("Custom [{0}]", uploader);`
