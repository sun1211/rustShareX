# ActionsToolbarWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/ActionsToolbar/ActionsToolbarWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Actions toolbar", CanResize="False", ShowInTaskbar="False", SizeToContent="WidthAndHeight", Background={DynamicResource ShareX.Brush.Background.Toolbar}, WindowStartupLocation="Manual"

- Window · Title="ShareX - Actions toolbar"
  - ThemeVariantScope
    - Border #ToolbarFrame
      - StackPanel #ToolbarItems · Orientation="Horizontal"
        - Border #TitleHandle
          - TextBlock · Text="ShareX"
      - Border #DropOverlay · IsVisible="False"
        - StackPanel · Orientation="Horizontal"
          - TextBlock · Text=icon:upload
          - TextBlock · Text="Drop to upload"

## User-visible strings in code (`ActionsToolbarWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `ToolTip.SetTip(TitleHandle, "Drag to move; right-click for menu");`
- (CreateToolbarMenu) `MenuItem close = new() { Header = "Close" };`
- (CreateToolbarMenu) `Header = "Lock position",`
- (CreateToolbarMenu) `Header = "Stay on top",`
- (CreateToolbarMenu) `Header = "Open at ShareX startup",`
- (CreateToolbarMenu) `MenuItem edit = new() { Header = "Edit..." };`
