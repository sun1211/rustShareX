# MetadataWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/Metadata/MetadataWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title={WindowTitle}, Width="900", Height="650", MinWidth="700", MinHeight="500", WindowStartupLocation="CenterScreen"

- Window · Title={WindowTitle}
  - TextBlock · Text=icon:file_search
  - TextBlock · Text={FileName}
  - TextBlock · Text={FileDescription}
  - Button · Command={BrowseCommand} · IsEnabled={CanOpen}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:folder_open
      - TextBlock · Text="Open..."
  - Button · Command={CopyAllCommand} · IsEnabled={CanCopy}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:copy
      - TextBlock · Text="Copy all"
  - Button · Command={RequestStripCommand} · IsEnabled={CanStrip}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:eraser
      - TextBlock · Text="Strip metadata..."
  - ProgressBar · IsVisible={IsBusy}
  - StackPanel · Orientation="Horizontal"
    - TextBlock · Text="Metadata"
    - TextBlock · Text={MetadataCountText}
  - TextBox · Text={SearchText} · PlaceholderText="Search metadata" · IsEnabled={CanCopy}
  - TextBlock · Text=icon:search
  - ScrollViewer · IsVisible={HasGroups}
    - ItemsControl · ItemsSource={Groups}
      - ItemsControl.ItemTemplate
        - TextBlock · Text={Name}
        - TextBlock · Text={Entries.Count}
        - ItemsControl · ItemsSource={Entries}
          - ItemsControl.ItemTemplate
            - TextBlock · Text={Tag}
            - SelectableTextBlock · Text={Value} · IsVisible={!HasUrl}
            - SelectableTextBlock · Text={Value} · IsVisible={HasUrl}
  - StackPanel · IsVisible={!HasGroups}
    - TextBlock · Text=icon:tags
    - TextBlock · Text={EmptyMessage}
  - Grid · IsVisible={IsConfirmingStrip}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:triangle_alert
      - TextBlock · Text="Strip all metadata?"
    - TextBlock · Text="This permanently removes all non-essential metadata from the selected file. This action cannot be undone."
    - StackPanel · Orientation="Horizontal"
      - Button · Command={ConfirmStripCommand}
        - StackPanel · Orientation="Horizontal"
          - TextBlock · Text=icon:eraser
          - TextBlock · Text="Strip metadata"
      - Button · Content="Cancel" · Command={CancelStripCommand}

## User-visible strings in code (`MetadataWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (SelectFileAsync) `Title = "Open file",`
