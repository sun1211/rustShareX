# RegionCaptureWindow (control outline)

Generated from `$ORIG/ShareX.ScreenCaptureLib/Presentation/RegionCapture/RegionCaptureWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: CanResize="False", ShowInTaskbar="False", Background="Black"

- Window
  - Grid #RootGrid
    - EditorView #EditorWorkspace
    - LayoutTransformControl #RegionTransform
      - Grid #RegionInputSurface
        - RegionSelectionOverlay #RegionOverlay
        - Canvas #RegionResizeNodeCanvas · IsVisible="False"
    - Canvas #HudCanvas
      - StackPanel #MagnifierPanel · IsVisible="False"
        - Grid #MagnifierView
          - Ellipse #MagnifierCircleOuter
          - Border #MagnifierSquareOuter · IsVisible="False"
          - Grid #MagnifierContent
            - Image #MagnifierImage
            - MagnifierPixelGrid #MagnifierPixelGrid
          - Ellipse #MagnifierCircleInner
          - Border #MagnifierSquareInner · IsVisible="False"
        - Border #PointerInfoPanel
          - TextBlock #PointerInfoText
      - Border #SelectionInfoPanel · IsVisible="False"
        - TextBlock #SelectionInfoText
    - Grid #CaptureToolbar
      - AnnotationToolbar #CaptureAnnotationToolbar
        - AnnotationToolbar.MainToolbarLeadingContent
          - Button #RegionToolButton · Click="OnRegionToolClick" · ToolTip.Tip="Rectangle region (Tab)" · Content=icon:scan

## User-visible strings in code (`RegionCaptureWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (InitializeCaptureWorkspace) `Title = "Region capture";`
