# InsertImageDialogView (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Views/InsertImageDialogView.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl
  - TextBlock · Text={Title}
  - Button · Command={CancelCommand}
    - TextBlock · Text=icon:x
  - Button #CenterButton · Command={InsertCenterCommand}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:locate_fixed
      - TextBlock · Text="Insert image in the center"
      - TextBlock · Text="Keeps the current canvas size."
  - Button · Command={InsertBelowCommand}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:arrow_down_to_line
      - TextBlock · Text="Insert image below"
      - TextBlock · Text="Expands the canvas downward before adding the image."
  - Button · Command={InsertRightCommand}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:arrow_right_to_line
      - TextBlock · Text="Insert image on right side"
      - TextBlock · Text="Expands the canvas to the right before adding the image."
