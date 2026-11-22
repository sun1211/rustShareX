# StepTypePickerDropdown (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Controls/StepTypePickerDropdown.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #StepTypePickerDropdownRoot
  - Button #DropdownButton · Click="OnDropdownButtonClick"
    - TextBlock · Text={SelectedStepType}
    - TextBlock · Text={x:Static theming:EditorIcons.ChevronDown}
  - Popup #StepTypePopup · Placement="Bottom"
    - ItemsControl · ItemsSource={StepTypeOptions}
      - ItemsControl.ItemsPanel
        - StackPanel · Orientation="Vertical"
      - ItemsControl.ItemTemplate
        - Button · Click="OnStepTypeSelected"
          - TextBlock · Text={.}
