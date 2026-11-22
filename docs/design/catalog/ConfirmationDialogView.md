# ConfirmationDialogView (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Views/ConfirmationDialogView.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl
  - TextBlock · Text={Title}
  - TextBlock · Text="⚠️"
  - TextBlock · Text={Message}
  - StackPanel · Orientation="Horizontal"
    - Button #YesButton · Content="Yes" · Command={YesCommand}
    - Button · Content="No" · Command={NoCommand}
    - Button · Content="Cancel" · Command={CancelCommand}
