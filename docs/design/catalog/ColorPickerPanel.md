# ColorPickerPanel (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Controls/ColorPickerPanel.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #ColorPickerPanelRoot
  - ColorView #ColorViewControl · SelectedIndex="1"
  - Button · Click="OnScreenColorPickerClick"
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text={x:Static theming:EditorIcons.ScreenColorPicker}
      - TextBlock · Text="Pick color from screen"
