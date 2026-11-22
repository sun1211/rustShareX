# QuickTaskMenuEditorWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/QuickTaskMenuEditor/QuickTaskMenuEditorWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Quick task menu editor", Width="760", Height="640", MinWidth="620", MinHeight="500", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Quick task menu editor"
  - ThemeVariantScope
    - Button · Click="OnAddClick"
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:plus
        - TextBlock · Text="Add..."
    - Button #EditButton · Click="OnEditClick"
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:settings_2
        - TextBlock · Text="Edit..."
    - Button #RemoveButton · Click="OnRemoveClick"
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:trash_2
        - TextBlock · Text="Remove"
    - Button #MoveUpButton · ToolTip.Tip="Move up" · Click="OnMoveUpClick"
      - TextBlock · Text=icon:chevron_up
    - Button #MoveDownButton · ToolTip.Tip="Move down" · Click="OnMoveDownClick"
      - TextBlock · Text=icon:chevron_down
    - Button · Click="OnResetClick"
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:rotate_ccw
        - TextBlock · Text="Reset..."
    - ListBox #TaskList
      - ListBox.ItemTemplate
        - StackPanel · IsVisible={!IsSeparator}
          - TextBlock · Text={Title}
          - TextBlock · Text={Summary}
        - Grid · IsVisible={IsSeparator}
          - TextBlock · Text="Separator"
    - TextBlock · Text="A task with no after-capture actions appears as a separator in the Quick Task menu."
    - Button · Content="Close" · Click="OnCloseClick"
    - Border #ItemEditorOverlay · IsVisible="False"
      - TextBlock · Text=icon:list_checks
      - TextBlock #ItemEditorTitle · Text="Add quick task"
      - TextBlock · Text="Choose the actions that this Quick Task menu item should run."
      - TextBlock · Text="Menu text"
      - TextBox #TaskNameBox
      - TextBlock · Text="Leave empty to generate the menu text from the selected actions."
      - TextBlock · Text="After capture tasks"
      - ItemsControl #AfterCaptureTaskOptions
        - ItemsControl.ItemTemplate
          - CheckBox · Content={Name} · IsChecked={IsChecked}
      - TextBlock · Text="After upload tasks"
      - ItemsControl #AfterUploadTaskOptions
        - ItemsControl.ItemTemplate
          - CheckBox · Content={Name} · IsChecked={IsChecked}
      - StackPanel · Orientation="Horizontal"
        - Button · Content="Save" · Click="OnSaveItemClick"
        - Button · Content="Cancel" · Click="OnCancelItemClick"
    - Border #ResetConfirmationOverlay · IsVisible="False"
      - TextBlock · Text=icon:rotate_ccw
      - TextBlock · Text="Reset Quick Tasks?"
      - TextBlock #ResetConfirmationText
      - StackPanel · Orientation="Horizontal"
        - Button · Content="Reset" · Click="OnConfirmResetClick"
        - Button · Content="Cancel" · Click="OnCancelResetClick"

## User-visible strings in code (`QuickTaskMenuEditorWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `ResetConfirmationText.Text = "Reset all Quick Tasks to their defaults? This cannot be undone.";`
- (ShowItemEditor) `? "Add quick task"`
- (ShowItemEditor) `: "Edit quick task";`
- (UpdateEditorPreview) `? "Separator"`
- (SaveSettings) `public string Title => IsSeparator ? "Separator" : Model.ToString();`
- (SaveSettings) `: string.Format("{0}  •  After upload: {1}", capture, upload);`
