# NotificationWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/Notification/NotificationWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: CanResize="False", ShowInTaskbar="False", Topmost="True", SizeToContent="WidthAndHeight", TransparencyLevelHint="Transparent", Background="Transparent"

- Window
  - Border #NotificationCard
    - Image #PreviewImage
    - StackPanel #TextContent
      - TextBlock · Text=icon:image
      - TextBlock #TitleText
      - TextBlock #BodyText
    - Border #ImageCaption
      - TextBlock #ImageTitleText
      - TextBlock #ImageBodyText
    - Border #ActionsPanel
      - WrapPanel #ActionButtons

## User-visible strings in code (`NotificationWindow.cs`)

Each line: (method) source line with strings resolved to English.

- (ExecuteAction) `if (MessageBox.Show("Do you really want to delete this file?",`
- (ExecuteAction) `"ShareX - " + "File delete confirmation",`
