# CornerRadiusPickerDropdown (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Controls/CornerRadiusPickerDropdown.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #CornerRadiusPickerDropdownRoot
  - Button #DropdownButton · Click="OnDropdownButtonClick"
    - Path · Data={SelectedCornerRadius}
    - TextBlock · Text={x:Static theming:EditorIcons.ChevronDown}
  - Popup #CornerRadiusPopup · Placement="Bottom"
    - ItemsControl · ItemsSource={CornerRadiusOptions}
      - ItemsControl.ItemsPanel
      - ItemsControl.ItemTemplate
        - Button · Click="OnCornerRadiusSelected" · ToolTip.Tip={.}
          - Path · Data={.}
