# FontFamilyPickerDropdown (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Controls/FontFamilyPickerDropdown.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #FontFamilyPickerDropdownRoot
  - Button #DropdownButton · Click="OnDropdownButtonClick"
    - TextBlock · Text={SelectedFontFamily}
    - TextBlock · Text={x:Static theming:EditorIcons.ChevronDown}
  - Popup #FontFamilyPopup · Placement="Bottom"
    - ItemsControl · ItemsSource={FontFamilyOptions}
      - ItemsControl.ItemsPanel
        - StackPanel · Orientation="Vertical"
      - ItemsControl.ItemTemplate
        - Button · Click="OnFontFamilySelected" · ToolTip.Tip={.}
          - TextBlock · Text={.}
