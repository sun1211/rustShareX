# ImageEffectsConfirmationWindow (control outline)

Generated from `$ORIG/ShareX.ImageEffectsLib/Presentation/ImageEffectsConfirmationWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Confirmation", Width="460", SizeToContent="Height", CanResize="False", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterOwner"

- Window · Title="ShareX - Confirmation"
  - TextBlock #MessageText
  - Button · Content="Yes" · Click="OnYesClick"
  - Button · Content="No" · Click="OnNoClick"

## User-visible strings in code (`ImageEffectsConfirmationWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `public ImageEffectsConfirmationWindow() : this("Continue?")`
