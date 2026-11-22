# ErrorWindow (control outline)

Generated from `$ORIG/ShareX.HelpersLib/Presentation/Error/ErrorWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Error", Width="760", Height="560", MinWidth="620", MinHeight="440", Topmost="True", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Error"
  - TextBlock · Text=icon:triangle_alert
  - TextBlock · Text="An error occurred"
  - TextBlock · Text="Review the details below or use the available support options."
  - TextBlock #ErrorTitleText
  - TextBox #ExceptionTextBox · IsReadOnly="True" · AcceptsReturn="True"
  - Button #BugReportButton · Content="Send bug report" · Click="OnSendBugReportClick"
  - Button #OpenLogButton · Content="Open log file" · Click="OnOpenLogClick"
  - Button #ContinueButton · Content="Continue" · Click="OnContinueClick"
  - Button #QuitButton · Content="Quit" · Click="OnQuitClick"
  - Button #OKButton · Content="OK" · Click="OnOKClick"

## User-visible strings in code (`ErrorWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `public ErrorWindow() : this("Error",`
- (None) `"An unexpected error occurred.", null, null, false)`
