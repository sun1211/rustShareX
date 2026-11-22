# EditorBuiltInToolbars (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Views/EditorBuiltInToolbars.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl
  - AnnotationToolbar #AnnotationToolbarControl
  - StackPanel · Orientation="Horizontal"
    - ZoomPickerDropdown · ToolTip.Tip="Zoom (Ctrl + Wheel)"
    - Border · IsVisible={ShowBottomToolbar}
    - Grid · IsVisible={ShowTaskButtons}
      - Button · Command={CancelCommand} · ToolTip.Tip="Cancel (Esc)"
        - TextBlock · Text={x:Static editorTheming:EditorIcons.ActionCancel}
      - Button · Command={ContinueCommand} · ToolTip.Tip={ContinueButtonTooltip}
        - TextBlock · Text={x:Static editorTheming:EditorIcons.ActionContinue}
    - Button · Command={CopyCommand} · IsVisible={ShowBottomToolbar} · ToolTip.Tip="Copy image to clipboard (Ctrl+C)"
      - TextBlock · Text={x:Static editorTheming:EditorIcons.ActionCopy}
    - Button · Command={SaveCommand} · IsVisible={ShowBottomToolbar} · ToolTip.Tip="Save image (Ctrl+S)"
      - TextBlock · Text={x:Static editorTheming:EditorIcons.ActionSave}
    - Button · Command={SaveAsCommand} · IsVisible={ShowBottomToolbar} · ToolTip.Tip="Save image as... (Ctrl+Shift+S)"
      - TextBlock · Text={x:Static editorTheming:EditorIcons.ActionSaveAs}
    - Button · Command={PinToScreenCommand} · IsEnabled={HasPreviewImage} · IsVisible={ShowBottomToolbar} · ToolTip.Tip="Pin image to screen (Ctrl+P)"
      - TextBlock · Text={x:Static editorTheming:EditorIcons.ActionPinToScreen}
    - Button · Command={PrintCommand} · IsEnabled={HasPreviewImage} · IsVisible={ShowBottomToolbar} · ToolTip.Tip="Print image... (Ctrl+Shift+P)"
      - TextBlock · Text={x:Static editorTheming:EditorIcons.ActionPrint}
    - Button · Command={UploadCommand} · IsEnabled={HasPreviewImage} · IsVisible={ShowBottomToolbar} · ToolTip.Tip="Upload image (Ctrl+U)"
      - TextBlock · Text={x:Static editorTheming:EditorIcons.ActionUpload}
