# EmailWindow (control outline)

Generated from `$ORIG/ShareX.UploadersLib/Presentation/Email/EmailWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Send email", Width="620", Height="480", MinWidth="480", MinHeight="360", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Send email"
  - ThemeVariantScope
    - TextBlock · Text="To email"
    - TextBox #ToEmailTextBox · PlaceholderText="name@example.com"
    - TextBlock · Text="Subject"
    - TextBox #SubjectTextBox · PlaceholderText="Email subject"
    - TextBlock · Text="Message"
    - TextBox #MessageTextBox · AcceptsReturn="True"
    - StackPanel · Orientation="Horizontal"
      - Button · Content="Send" · Click="OnSendClick"
      - Button · Content="Cancel" · Click="OnCancelClick"
