# ZoomPickerDropdown (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Controls/ZoomPickerDropdown.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #ZoomPickerDropdownRoot
  - Button #DropdownButton · Click="OnDropdownButtonClick"
    - TextBlock · Text={x:Static theming:EditorIcons.Zoom}
    - TextBlock · Text={SelectedZoom}
    - TextBlock · Text={x:Static theming:EditorIcons.ChevronDown}
  - Popup #ZoomPopup · Placement="Bottom"
    - StackPanel · Orientation="Vertical"
      - ItemsControl · ItemsSource={ZoomLevels}
        - ItemsControl.ItemsPanel
        - ItemsControl.ItemTemplate
          - Button · Click="OnZoomSelected"
            - TextBlock · Text={.}
      - Button · Click="OnZoomToFitSelected"
        - TextBlock · Text="Zoom to Fit"
