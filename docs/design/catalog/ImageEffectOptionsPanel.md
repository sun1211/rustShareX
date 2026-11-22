# ImageEffectOptionsPanel (control outline)

Generated from `$ORIG/ShareX.ImageEffectsLib/Presentation/ImageEffectOptionsPanel.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl
  - TextBlock #EffectTitle · Text="Effect options"
  - StackPanel #EditorPanel
  - TextBlock #ValidationText

## User-visible strings in code (`ImageEffectOptionsPanel.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (SetEffect) `_effectTitle.Text = string.Format("{0} options",`
- (ShowEmptyState) `_effectTitle.Text = "Effect options";`
- (ShowEmptyState) `Text = "Select an effect to edit its options.",`
- (BuildEditors) `Text = "This effect has no configurable properties.",`
- (CreateEditor) `return CreatePairEditor(point.X, point.Y, "X",`
- (CreateEditor) `"Y",`
- (CreateEditor) `return CreatePairEditor(size.Width, size.Height, "W",`
- (CreateEditor) `"H",`
- (CreateEditor) `Button button = new() { Content = "Edit gradient..." };`
- (CreateEditor) `Button browse = new() { Content = "Browse..." };`
- (CreateEditor) `Title = string.Format("Select {0}",`
- (CreateEditor) `Title = string.Format("Select {0}",`
- (CreatePaddingEditor) `"L",`
- (CreatePaddingEditor) `"T",`
- (CreatePaddingEditor) `"R",`
- (CreatePaddingEditor) `"B"`
