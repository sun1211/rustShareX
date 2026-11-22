# OAuthListenerWindow (control outline)

Generated from `$ORIG/ShareX.UploadersLib/Presentation/OAuth/OAuthListenerWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Authorization", Width="500", MinWidth="420", SizeToContent="Height", CanResize="False", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Authorization"
  - ThemeVariantScope
    - TextBlock · Text="Waiting for authorization in your browser to complete..."
    - ProgressBar
    - Button · Content="Cancel" · Click="OnCancelClick"
