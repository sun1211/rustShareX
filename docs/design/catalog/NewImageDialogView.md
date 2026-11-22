# NewImageDialogView (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Views/NewImageDialogView.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl
  - TextBlock · Text="New Image"
  - TextBlock · Text="Width:"
  - NumericUpDown · Value={Width} · Minimum="1" · Maximum="10000" · Increment="1"
  - TextBlock · Text="pixels"
  - TextBlock · Text="Height:"
  - NumericUpDown · Value={Height} · Minimum="1" · Maximum="10000" · Increment="1"
  - TextBlock · Text="pixels"
  - TextBlock · Text="Background:"
  - StackPanel · Orientation="Horizontal"
    - RadioButton · IsChecked={Transparent}
      - TextBlock · Text="Transparent"
    - StackPanel · Orientation="Horizontal"
      - RadioButton · IsChecked={IsSolidBackground}
        - TextBlock · Text="Solid color"
      - ColorPickerDropdown #BackgroundColorPicker · IsEnabled={IsSolidBackground}
  - StackPanel · Orientation="Horizontal"
    - Button · Content="OK" · Command={OkCommand}
    - Button · Content="Cancel" · Command={CancelCommand}
