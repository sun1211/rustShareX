# RemoteStorageBrowserWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/RemoteStorageBrowser/RemoteStorageBrowserWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Remote Storage Browser", Width="1000", Height="650", MinWidth="760", MinHeight="480", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Remote Storage Browser"
  - TextBlock · Text="Provider:"
  - ComboBox · ItemsSource={Providers} · SelectedItem={SelectedProvider} · IsEnabled={!IsBusy}
    - ComboBox.ItemTemplate
      - TextBlock · Text={DisplayName}
  - Button · IsEnabled={CanCreateFolder} · Click="OnCreateFolderClick"
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:folder_plus
      - TextBlock · Text="Create folder..."
  - Button · IsEnabled={CanUpload} · Click="OnUploadClick"
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:upload
      - TextBlock · Text="Upload..."
  - TextBlock · Text="Location:"
  - TextBox · Text={LocationText} · IsReadOnly="True"
  - Button · IsEnabled={CanGoUp} · Click="OnUpClick" · ToolTip.Tip="Up"
    - TextBlock · Text=icon:arrow_up
  - Button · IsEnabled={!IsBusy} · Click="OnRefreshClick" · ToolTip.Tip="Refresh"
    - TextBlock · Text=icon:refresh_cw
  - TextBlock · Text=icon:search
  - TextBox · Text={SearchText} · PlaceholderText="Search current folder..." · ToolTip.Tip="Search current folder..." · IsEnabled={!IsBusy}
  - Button · IsEnabled={!IsBusy} · Click="OnNameSortClick"
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text="Name"
      - TextBlock · IsVisible={IsNameSortColumn} · Text={SortIndicator}
  - Button · IsEnabled={!IsBusy} · Click="OnSizeSortClick"
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text="Size"
      - TextBlock · IsVisible={IsSizeSortColumn} · Text={SortIndicator}
  - Button · IsEnabled={!IsBusy} · Click="OnModifiedSortClick"
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text="Modified"
      - TextBlock · IsVisible={IsModifiedSortColumn} · Text={SortIndicator}
  - ListBox · ItemsSource={Items} · SelectedItem={SelectedItem} · IsEnabled={!IsBusy}
    - ListBox.ContextMenu
      - ContextMenu
        - MenuItem · Header="Download..." · Click="OnDownloadClick"
        - MenuItem · Header="Upload..." · Click="OnUploadClick"
        - MenuItem · Header="Create folder..." · Click="OnCreateFolderClick"
        - Separator
        - MenuItem · Header="Rename..." · Click="OnRenameClick"
        - MenuItem · Header="Delete..." · Click="OnDeleteClick"
        - Separator
        - MenuItem · Header="View" · Click="OnViewClick"
        - MenuItem · Header="Open URL" · Click="OnOpenUrlClick"
        - MenuItem · Header="Copy URL" · Click="OnCopyUrlClick"
    - ListBox.ItemTemplate
      - TextBlock · Text={Icon}
      - TextBlock · Text={Name}
      - TextBlock · Text={SizeText}
      - TextBlock · Text={ModifiedText}
  - StackPanel · IsVisible={IsEmpty}
    - TextBlock · Text=icon:folder_open
    - TextBlock · Text={EmptyMessage}
  - Border · IsVisible={IsDragOver}
    - TextBlock · Text=icon:upload
    - TextBlock · Text="Drop files to upload to this folder"
  - Border · IsVisible={IsBusy}
    - ProgressBar
    - TextBlock · Text={StatusText}
  - TextBlock · Text={StatusText}

## User-visible strings in code (`RemoteStorageBrowserWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (OnUploadClick) `Title = "Select files to upload",`
- (OnCreateFolderClick) `string dialogTitle = "Create folder...".TrimEnd('.', '…');`
- (OnCreateFolderClick) `"New folder",`
- (OnCreateFolderClick) `"Cancel");`
- (DownloadSelectedAsync) `Title = "Save downloaded file",`
- (OnRenameClick) `string dialogTitle = "Rename...".TrimEnd('.', '…');`
- (OnRenameClick) `"Cancel");`
- (OnDeleteClick) `? string.Format("Delete the folder “{0}”?", item.Name)`
- (OnDeleteClick) `: string.Format("Delete the file “{0}”?", item.Name);`
- (OnDeleteClick) `string dialogTitle = "Delete...".TrimEnd('.', '…');`
- (OnDeleteClick) `"The folder “{0}” is not empty. Delete it and all of its contents? This action cannot be undone.", item.Name);`
- (ShowError) `MessageBox.Show(this, message, "ShareX - Remote Storage Browser",`
