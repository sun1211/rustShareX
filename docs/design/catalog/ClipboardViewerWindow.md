# ClipboardViewerWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/ClipboardViewer/ClipboardViewerWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Clipboard Viewer", Width="900", Height="580", MinWidth="720", MinHeight="460", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Clipboard Viewer"
  - TextBlock · Text="Formats"
  - TextBlock · Text={FormatCountText}
  - ListBox · ItemsSource={Formats} · SelectedItem={SelectedFormat}
    - ListBox.ItemTemplate
      - TextBlock · Text=icon:file_text
      - TextBlock · Text={.}
  - StackPanel · IsVisible={!HasFormats}
    - TextBlock · Text=icon:clipboard_x
    - TextBlock · Text="No formats"
  - TextBlock · Text={PreviewTitle}
  - TextBlock · Text={PreviewDetails}
  - Button · Command={RefreshCommand}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:refresh_cw
      - TextBlock · Text="Refresh"
  - Button · Command={ClearClipboardCommand} · IsEnabled={HasFormats}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:trash_2
      - TextBlock · Text="Clear"
  - TextBox · Text={PreviewText} · IsReadOnly="True" · IsVisible={HasText} · AcceptsReturn="True"
  - ImageComparisonSlider · IsVisible={HasImage}
  - StackPanel · IsVisible={!HasPreview}
    - TextBlock · Text=icon:clipboard_list
    - TextBlock · Text={EmptyMessage}
