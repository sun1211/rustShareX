# ArrowStylePickerDropdown (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Controls/ArrowStylePickerDropdown.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #ArrowStylePickerDropdownRoot
  - Button #DropdownButton · Click="OnDropdownButtonClick"
    - TextBlock · Text={SelectedArrowStyle}
    - Path · Data={SelectedArrowStyle}
    - TextBlock · Text={x:Static theming:EditorIcons.ChevronDown}
  - Popup #ArrowStylePopup · Placement="Bottom"
    - ItemsControl · ItemsSource={ArrowStyleOptions}
      - ItemsControl.ItemsPanel
        - StackPanel · Orientation="Vertical"
      - ItemsControl.ItemTemplate
        - Button · Click="OnArrowStyleSelected" · ToolTip.Tip={.}
          - TextBlock · Text={.}
          - Path · Data={.}
