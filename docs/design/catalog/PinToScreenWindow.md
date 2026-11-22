# PinToScreenWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/PinToScreen/PinToScreenWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="Pinned image", ShowInTaskbar="False", CanResize="False", Background="Transparent", TransparencyLevelHint="Transparent"

- Window · Title="Pinned image"
  - Grid #Surface
    - Border #ImageBorder
      - Image #PinnedImage
    - Border #Toolbar · IsVisible="False"
      - StackPanel · Orientation="Horizontal"
        - Button · Click="OnCopyClick" · ToolTip.Tip="Copy image"
          - TextBlock · Text=icon:copy
        - Button · Click="OnResetScaleClick" · ToolTip.Tip="Reset scale and opacity"
          - TextBlock #ScaleText · Text="100%"
        - Button · Click="OnOptionsClick" · ToolTip.Tip="Options"
          - TextBlock · Text=icon:settings
        - Button · Click="OnCloseClick" · ToolTip.Tip="Close"
          - TextBlock · Text=icon:x
