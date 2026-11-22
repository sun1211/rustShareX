# CursorTypePickerDropdown (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Controls/CursorTypePickerDropdown.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #CursorTypePickerDropdownRoot
  - Button #DropdownButton · Click="OnDropdownButtonClick"
    - TextBlock · Text={SelectedCursorType}
    - Image · Source={SelectedCursorType}
    - TextBlock · Text={x:Static theming:EditorIcons.ChevronDown}
  - Popup #CursorTypePopup · Placement="Bottom"
    - ItemsControl · ItemsSource={CursorTypeOptions}
      - ItemsControl.ItemsPanel
        - StackPanel · Orientation="Vertical"
      - ItemsControl.ItemTemplate
        - Button · Click="OnCursorTypeSelected" · ToolTip.Tip={.}
          - TextBlock · Text={.}
          - Image · Source={.}
