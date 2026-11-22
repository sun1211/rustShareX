# ToolbarCustomizationDialogView (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Views/ToolbarCustomizationDialogView.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #ToolbarCustomizationDialogRoot
  - TextBlock · Text="Customize Toolbar"
  - StackPanel · Orientation="Horizontal"
    - Button · Command={ResetCommand} · Content="Reset toolbar to default"
  - ItemsControl · ItemsSource={Items}
    - ItemsControl.ItemTemplate
      - TextBox · Text={HotkeyDisplayText} · IsEnabled={IsHotkeyEditable} · IsReadOnly="True" · ToolTip.Tip="Click and press a shortcut. Backspace or Delete clears it."
      - StackPanel · Orientation="Horizontal"
        - Button · IsEnabled={CanMoveUp} · Click="OnMoveUpClick" · ToolTip.Tip="Move up"
          - TextBlock · Text=icon:chevron_up
        - Button · IsEnabled={CanMoveDown} · Click="OnMoveDownClick" · ToolTip.Tip="Move down"
          - TextBlock · Text=icon:chevron_down
        - ToggleButton · IsChecked={BeginGroup} · ToolTip.Tip="Begin group"
          - TextBlock · Text=icon:arrow_right_from_line
        - ToggleSwitch · IsChecked={IsVisible} · IsEnabled={IsVisibilityEditable} · ToolTip.Tip="Show / Hide"
      - TextBlock · Text={Icon}
      - TextBlock · Text={Name}
  - TextBlock · Text={ValidationMessage} · IsVisible={HasValidationMessage}
  - StackPanel · Orientation="Horizontal"
    - Button · Content="OK" · Command={OkCommand}
    - Button · Content="Cancel" · Command={CancelCommand}
