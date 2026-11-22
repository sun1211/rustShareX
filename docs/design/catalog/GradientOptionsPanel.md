# GradientOptionsPanel (control outline)

Generated from `$ORIG/ShareX.ImageEffectsLib/Presentation/GradientOptionsPanel.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: MinWidth="380", Background="Transparent"

- UserControl
  - TextBlock · Text="Direction"
  - ComboBox #DirectionComboBox
  - TextBlock · Text="Color stops"
  - Button · Content="Add stop" · Click="OnAddStopClick"
  - StackPanel #StopsPanel

## User-visible strings in code (`GradientOptionsPanel.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (RebuildStops) `Button remove = new() { Content = "Remove" };`
