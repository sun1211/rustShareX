# NumberPickerDropdown (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Controls/NumberPickerDropdown.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #NumberPickerDropdownRoot
  - Button #DropdownButton · Click="OnDropdownButtonClick"
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text={SelectedNumber}
      - TextBlock · Text="..."
    - TextBlock · Text={x:Static theming:EditorIcons.ChevronDown}
  - Popup #NumberPopup · Placement="Bottom"
    - ItemsControl · ItemsSource={NumberOptions}
      - ItemsControl.ItemsPanel
        - StackPanel · Orientation="Vertical"
      - ItemsControl.ItemTemplate
        - Button · Click="OnNumberSelected"
          - TextBlock · Text={.}
