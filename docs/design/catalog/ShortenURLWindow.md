# ShortenURLWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/ShortenURL/ShortenURLWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Shorten URL", Width="620", SizeToContent="Height", MinWidth="480", CanResize="False", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Shorten URL"
  - TextBlock · Text=icon:link_2
  - TextBlock · Text="Shorten URL"
  - TextBlock · Text="URL"
  - TextBox #URLTextBox · PlaceholderText="https://example.com/long-url"
  - TextBlock #ValidationText · Text="Enter a valid HTTP, HTTPS, or FTP URL." · IsVisible="False"
  - StackPanel · Orientation="Horizontal"
    - Button · Content="Cancel" · Click="OnCancelClick"
    - Button #ShortenButton · Content="Shorten" · Click="OnShortenClick"
