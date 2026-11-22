# TaskSettingsWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/TaskSettings/TaskSettingsWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Width="950", Height="720", MinWidth="950", MinHeight="600", WindowStartupLocation="CenterScreen"

- Window
  - ThemeVariantScope
    - SettingsNavigation #Navigation · Items={NavigationItems} · SelectedItem={SelectedNavigationItem}
    - Grid #SettingsPages
    - Border #ImageEditorToolbarEditorOverlay · IsVisible="False"
      - ContentControl #ImageEditorToolbarEditor
    - Border #ActionEditorOverlay · IsVisible="False"
      - TextBlock · Text=icon:zap
      - TextBlock #ActionEditorTitle · Text="Add action"
      - TextBlock · Text="Run an external program as part of a capture workflow."
      - Button · ToolTip.Tip="Close" · Click="OnCancelActionEditorClick"
        - TextBlock · Text=icon:x
      - TextBlock · Text="Name"
      - TextBox #ActionNameBox
      - TextBlock · Text="File path"
      - TextBox #ActionPathBox
      - Button · ToolTip.Tip="Browse..." · Click="OnBrowseActionPathClick"
        - TextBlock · Text=icon:folder
      - TextBlock · Text="Arguments"
      - TextBox #ActionArgumentsBox
      - TextBlock · Text="Right-click to insert an input or output file token."
      - TextBlock · Text="Output file name extension (empty uses the same file name)"
      - TextBox #ActionOutputExtensionBox
      - TextBlock · Text="Extension filter (example: jpg png mp4)"
      - TextBox #ActionExtensionsBox
      - StackPanel · Orientation="Horizontal"
        - CheckBox #ActionHiddenWindowCheckBox · Content="Hidden window"
        - CheckBox #ActionDeleteInputFileCheckBox · Content="Delete input file"
      - TextBlock #ActionEditorErrorText · IsVisible="False"
      - StackPanel · Orientation="Horizontal"
        - Button · Content="Save" · Click="OnSaveActionEditorClick"
        - Button · Content="Cancel" · Click="OnCancelActionEditorClick"
    - Border #WatchFolderEditorOverlay · IsVisible="False"
      - TextBlock · Text=icon:folder_search
      - TextBlock #WatchFolderEditorTitle · Text="Add watch folder"
      - TextBlock · Text="Upload files when they are created in this folder."
      - TextBlock · Text="Folder path"
      - TextBox #WatchFolderPathBox
      - Button · ToolTip.Tip="Browse..." · Click="OnBrowseWatchFolderClick"
        - TextBlock · Text=icon:folder
      - TextBlock · Text="Filter"
      - TextBox #WatchFolderFilterBox
      - TextBlock · Text="Example: *.png"
      - CheckBox #WatchFolderIncludeSubdirectoriesCheckBox · Content="Include subdirectories"
      - CheckBox #WatchFolderMoveToScreenshotsCheckBox · Content="Move file to screenshots folder"
      - StackPanel · Orientation="Horizontal"
        - Button · Content="Save" · Click="OnSaveWatchFolderEditorClick"
        - Button · Content="Cancel" · Click="OnCancelWatchFolderEditorClick"
    - Border #NotificationButtonsEditorOverlay · IsVisible="False"
      - TextBlock · Text=icon:bell
      - TextBlock · Text="Notification buttons"
      - TextBlock · Text="Choose the actions shown at the bottom of after-capture notifications."
      - StackPanel · Orientation="Horizontal"
        - Button #NotificationButtonAddButton · Click="OnAddNotificationButtonClick"
          - StackPanel · Orientation="Horizontal"
            - TextBlock · Text=icon:plus
            - TextBlock · Text="Add..."
        - Button #NotificationButtonRemoveButton · Click="OnRemoveNotificationButtonClick"
          - StackPanel · Orientation="Horizontal"
            - TextBlock · Text=icon:trash_2
            - TextBlock · Text="Remove"
        - Button #NotificationButtonMoveUpButton · ToolTip.Tip="Move up" · Click="OnMoveNotificationButtonUpClick"
          - TextBlock · Text=icon:chevron_up
        - Button #NotificationButtonMoveDownButton · ToolTip.Tip="Move down" · Click="OnMoveNotificationButtonDownClick"
          - TextBlock · Text=icon:chevron_down
      - ListBox #NotificationButtonList
        - ListBox.ItemTemplate
          - TextBlock · Text={Icon}
          - TextBlock · Text={Title}
      - TextBlock #NotificationButtonsEmptyText · Text="No buttons configured. The notification toolbar will be hidden."
      - StackPanel · Orientation="Horizontal"
        - Button · Content="Save" · Click="OnSaveNotificationButtonsClick"
        - Button · Content="Cancel" · Click="OnCancelNotificationButtonsClick"

## User-visible strings in code (`TaskSettingsWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `? "ShareX - Task settings"`
- (None) `: string.Format("ShareX - Task settings for {0}", settings);`
- (ShowActionEditor) `ActionEditorTitle.Text = action == null ? "Add action" : "Edit action";`
- (OnSaveActionEditorClick) `ShowActionEditorError("Name can't be empty.", ActionNameBox);`
- (OnSaveActionEditorClick) `ShowActionEditorError("File path can't be empty.", ActionPathBox);`
- (OnBrowseActionPathClick) `Title = "Choose program",`
- (ShowWatchFolderEditor) `WatchFolderEditorTitle.Text = folder == null ? "Add watch folder" : "Edit watch folder";`
- (OnBrowseWatchFolderClick) `Title = "Choose watch folder",`
