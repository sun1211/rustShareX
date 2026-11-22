# ColorPickerDropdown (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Controls/ColorPickerDropdown.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #ColorPickerDropdownRoot
  - Button #DropdownButton · Click="OnDropdownButtonClick"
    - Border.Background
      - DynamicResource
    - Border · IsVisible={ShowBorderHole}
      - Border.Background
        - DynamicResource
    - TextBlock · Text="A" · IsVisible={ShowTextLabel}
    - TextBlock · Text={x:Static theming:EditorIcons.ChevronDown}
  - Popup #ColorPopup · Placement="Bottom"
    - ColorPickerPanel
