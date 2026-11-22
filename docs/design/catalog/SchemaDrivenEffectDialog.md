# SchemaDrivenEffectDialog (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Views/Dialogs/SchemaDrivenEffectDialog.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl
  - StackPanel · Orientation="Horizontal"
    - TextBlock · Text={Definition.Icon}
    - TextBlock · Text={Title}
  - ItemsControl · ItemsSource={ParameterStates}
    - ItemsControl.DataTemplates
      - TextBlock · Text={Label}
      - TextBlock · Text={Value}
      - Slider · Minimum={Minimum} · Maximum={Maximum} · Value={Value}
      - LabeledToggleSwitch · Label={Label} · IsChecked={Value}
      - TextBlock · Text={Label}
      - ComboBox · ItemsSource={Options} · SelectedItem={SelectedOption}
      - TextBlock · Text={Label}
      - ColorPickerDropdown
      - TextBlock · Text={Label}
      - NumericUpDown · Value={Value} · Minimum={Minimum} · Maximum={Maximum} · Increment={Increment}
      - TextBlock · Text={Label}
      - TextBox · Text={Value}
      - TextBlock · Text={Label}
      - TextBox · Text={Value}
      - Button · Content="Browse..." · Click="OnBrowseFilePathClick" · Tag={.}
  - Button #CancelButton · Content="Cancel" · Click="OnCancelClick"
  - Button #ApplyButton · Content="Apply" · Click="OnApplyClick"
