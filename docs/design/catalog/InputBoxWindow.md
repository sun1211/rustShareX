# InputBoxWindow (control outline)

Generated from `$ORIG/ShareX.HelpersLib/Presentation/InputBox/InputBoxWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Width="520", Height="120", MinWidth="384", MinHeight="120", CanResize="True", Topmost="True", ShowInTaskbar="False", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window
  - ThemeVariantScope
    - TextBox #InputTextBox
    - StackPanel · Orientation="Horizontal"
      - Button #OKButton · Click="OnOKClick"
      - Button #CancelButton · Click="OnCancelClick"

## User-visible strings in code (`InputBoxWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `public InputBoxWindow() : this("Input")`
- (None) `Title = string.Format("ShareX - {0}", title);`
- (None) `? "OK"`
- (None) `? "Cancel"`
