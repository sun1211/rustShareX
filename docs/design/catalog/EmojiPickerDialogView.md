# EmojiPickerDialogView (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Views/EmojiPickerDialogView.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #Root
  - TextBox #SearchBox · Text={SearchText} · PlaceholderText={SearchWatermark} · IsEnabled={!IsLoading}
  - ComboBox · ItemsSource={GroupOptions} · SelectedItem={SelectedGroup} · IsEnabled={!IsLoading}
  - ScrollViewer · IsVisible={!IsLoading}
    - ItemsControl · IsVisible={HasResults} · ItemsSource={VisibleEmojis}
      - ItemsControl.ItemsPanel
        - WrapPanel · Orientation="Horizontal"
      - ItemsControl.ItemTemplate
        - Button · Click="OnEmojiSelected" · ToolTip.Tip={DisplayName}
          - EmojiPreviewImage
    - StackPanel · IsVisible={!HasResults}
      - TextBlock · Text="No emojis match this search."
      - TextBlock · Text="Try a different keyword."
      - Button · Content="Cancel" · Command={CancelCommand}
  - StackPanel · IsVisible={IsLoading}
    - ProgressBar
    - TextBlock · Text="Loading emojis..."
    - TextBlock · Text="The picker is ready. Emoji previews are loading in the background."
