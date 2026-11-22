# MainViewModel.Notifications (code-built UI)

No layout file; generated from `$ORIG/ShareX.ImageEditor/Presentation/ViewModels/MainViewModel.Notifications.cs`.

## User-visible strings in code (`MainViewModel.Notifications.cs`)

Each line: (method) source line with strings resolved to English.

- (ShowOpenImageNotification) `ShowNotification(BuildFilePathNotification("Image opened.", filePath), EditorIcons.FileOpen);`
- (ShowNewImageNotification) `ShowNotification(BuildImageSizeNotification("New image created.", width, height), EditorIcons.FileNew);`
- (ShowImageCroppedNotification) `ShowNotification(BuildImageSizeNotification("Image cropped.", width, height), EditorIcons.ToolCrop);`
- (ShowImageCutOutNotification) `ShowNotification(BuildImageSizeNotification("Image cut out.", width, height), EditorIcons.ToolCutOut);`
- (ShowImageInsertedNotification) `ShowNotification("Image inserted.", EditorIcons.ToolImage);`
- (ShowImageAutoCroppedNotification) `ShowNotification("Image auto-cropped.", EditorIcons.ToolCrop);`
- (ShowImageResizedNotification) `ShowNotification("Image resized.", EditorIcons.ToolImage);`
- (ShowCanvasResizedNotification) `ShowNotification("Canvas resized.", EditorIcons.PanelBackground);`
- (ShowImageRotatedClockwiseNotification) `ShowNotification("Image rotated 90 degrees clockwise.", EditorIcons.ActionRotateRight);`
- (ShowImageRotatedCounterClockwiseNotification) `ShowNotification("Image rotated 90 degrees counterclockwise.", EditorIcons.ActionRotateLeft);`
- (ShowImageRotated180Notification) `ShowNotification("Image rotated 180 degrees.", EditorIcons.ActionRotateRight);`
- (ShowImageRotatedCustomAngleNotification) `ShowNotification(string.Format("Image rotated by {0} degrees.", formattedAngle), EditorIcons.ActionRotateRight);`
- (ShowImageFlippedHorizontallyNotification) `ShowNotification("Image flipped horizontally.", EditorIcons.PanelEffects);`
- (ShowImageFlippedVerticallyNotification) `ShowNotification("Image flipped vertically.", EditorIcons.PanelEffects);`
- (ShowEffectAppliedNotification) `ShowNotification("Image effect applied.", EditorIcons.PanelEffects);`
- (ShowSaveNotification) `ShowTaskActionNotification(BuildFilePathNotification("Image saved to file.", savedPath), icon);`
- (BuildFilePathNotification) `return $"{headline}\n{string.Format("File path: {0}", filePath)}";`
- (BuildImageSizeNotification) `? $"{headline}\n{string.Format("Size: {0}x{1}", width, height)}"`
