# ActionsToolbarEditorWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/ActionsToolbar/ActionsToolbarEditorWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Edit actions toolbar", Width="620", Height="570", MinWidth="520", MinHeight="430", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterOwner"

- Window · Title="ShareX - Edit actions toolbar"
  - ThemeVariantScope
    - Button #AddButton · Click="OnAddClick"
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:plus
        - TextBlock · Text="Add..."
    - Button #RemoveButton · Click="OnRemoveClick"
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:trash_2
        - TextBlock · Text="Remove"
    - Button #MoveUpButton · ToolTip.Tip="Move up" · Click="OnMoveUpClick"
      - TextBlock · Text=icon:chevron_up
    - Button #MoveDownButton · ToolTip.Tip="Move down" · Click="OnMoveDownClick"
      - TextBlock · Text=icon:chevron_down
    - ListBox #ActionList
      - ListBox.ItemTemplate
        - Grid · IsVisible={!IsSeparator}
          - TextBlock · Text={Icon}
          - TextBlock · Text={Title}
        - Grid · IsVisible={IsSeparator}
          - TextBlock · Text="Separator"
    - Button · Content="Close" · Click="OnCloseClick"

## User-visible strings in code (`ActionsToolbarEditorWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (BuildActionMenu) `? "Separator"`
- (OnWindowKeyDown) `public string Title => IsSeparator ? "Separator" : Action.GetLocalizedDescription();`
