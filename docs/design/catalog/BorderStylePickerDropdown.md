# BorderStylePickerDropdown (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Controls/BorderStylePickerDropdown.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #BorderStylePickerDropdownRoot
  - Button #DropdownButton · Click="OnDropdownButtonClick"
    - TextBlock · Text={SelectedBorderStyle}
    - Path · Data="M 2,7 L 34,7"
    - TextBlock · Text={x:Static theming:EditorIcons.ChevronDown}
  - Popup #BorderStylePopup · Placement="Bottom"
    - ItemsControl · ItemsSource={BorderStyleOptions}
      - ItemsControl.ItemsPanel
        - StackPanel · Orientation="Vertical"
      - ItemsControl.ItemTemplate
        - Button · Click="OnBorderStyleSelected" · ToolTip.Tip={.}
          - TextBlock · Text={.}
          - Path · Data="M 2,7 L 34,7"
