# TextHorizontalAlignmentPickerDropdown (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Controls/TextHorizontalAlignmentPickerDropdown.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #TextHorizontalAlignmentPickerDropdownRoot
  - Button #DropdownButton · Click="OnDropdownButtonClick"
    - TextBlock · Text={SelectedTextHorizontalAlignment}
    - TextBlock · Text={x:Static theming:EditorIcons.ChevronDown}
  - Popup #TextHorizontalAlignmentPopup · Placement="Bottom"
    - ItemsControl · ItemsSource={TextHorizontalAlignmentOptions}
      - ItemsControl.ItemsPanel
        - StackPanel · Orientation="Vertical"
      - ItemsControl.ItemTemplate
        - Button · Click="OnTextHorizontalAlignmentSelected"
          - TextBlock · Text={.}
          - TextBlock · Text={.}
