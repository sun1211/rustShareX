# MessageBox (control outline)

Generated from `$ORIG/ShareX.Avalonia/Controls/MessageBox.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Width="480", MinWidth="360", SizeToContent="Height", CanResize="False", ShowInTaskbar="False", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterOwner"

- Window
  - Border #IconContainer
    - TextBlock #IconText
  - SelectableTextBlock #MessageText
  - StackPanel #ButtonPanel · Orientation="Horizontal"

## User-visible strings in code (`MessageBox.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (GetAccentBrush) `(DialogResult.OK, "OK"),`
- (GetAccentBrush) `(DialogResult.Cancel, "Cancel")`
- (GetAccentBrush) `(DialogResult.Abort, "Abort"),`
- (GetAccentBrush) `(DialogResult.Retry, "Retry"),`
- (GetAccentBrush) `(DialogResult.Ignore, "Ignore")`
- (GetAccentBrush) `(DialogResult.Yes, "Yes"),`
- (GetAccentBrush) `(DialogResult.No, "No"),`
- (GetAccentBrush) `(DialogResult.Cancel, "Cancel")`
- (GetAccentBrush) `(DialogResult.Yes, "Yes"),`
- (GetAccentBrush) `(DialogResult.No, "No")`
- (GetAccentBrush) `(DialogResult.Retry, "Retry"),`
- (GetAccentBrush) `(DialogResult.Cancel, "Cancel")`
- (GetAccentBrush) `(DialogResult.Cancel, "Cancel"),`
- (GetAccentBrush) `(DialogResult.TryAgain, "Try again"),`
- (GetAccentBrush) `(DialogResult.Continue, "Continue")`
- (GetAccentBrush) `_ => [(DialogResult.OK, "OK")]`
