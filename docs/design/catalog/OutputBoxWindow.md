# OutputBoxWindow (control outline)

Generated from `$ORIG/ShareX.HelpersLib/Presentation/OutputBox/OutputBoxWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Width="900", Height="650", MinWidth="520", MinHeight="360", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window
  - ThemeVariantScope
    - TextBox #OutputTextBox · IsReadOnly="True" · AcceptsReturn="True"
    - Button · Content="Copy all" · Click="OnCopyAllClick"
    - Button · Content="Close" · Click="OnCloseClick"

## User-visible strings in code (`OutputBoxWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `public OutputBoxWindow() : this(string.Empty, "Output")`
- (None) `Title = string.Format("ShareX - {0}", title);`
