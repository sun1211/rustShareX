# FontSizePickerDropdown (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Controls/FontSizePickerDropdown.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #FontSizePickerDropdownRoot
  - Button #DropdownButton · Click="OnDropdownButtonClick"
    - TextBlock · Text={SelectedFontSize}
    - TextBlock · Text={x:Static theming:EditorIcons.ChevronDown}
  - Popup #FontSizePopup · Placement="Bottom"
    - ItemsControl · ItemsSource={FontSizeOptions}
      - ItemsControl.ItemsPanel
        - StackPanel · Orientation="Vertical"
      - ItemsControl.ItemTemplate
        - Button · Click="OnFontSizeSelected"
          - TextBlock · Text={.}
