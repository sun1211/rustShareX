# WidthPickerDropdown (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Controls/WidthPickerDropdown.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #WidthPickerDropdownRoot
  - Button #DropdownButton · Click="OnDropdownButtonClick"
    - Ellipse
    - TextBlock · Text={x:Static theming:EditorIcons.ChevronDown}
  - Popup #WidthPopup · Placement="Bottom"
    - ItemsControl · ItemsSource={WidthOptions}
      - ItemsControl.ItemsPanel
      - ItemsControl.ItemTemplate
        - Button · Click="OnWidthSelected" · ToolTip.Tip={.}
          - Ellipse
