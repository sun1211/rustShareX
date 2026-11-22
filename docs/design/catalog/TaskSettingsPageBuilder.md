# TaskSettingsPageBuilder (code-built pages)

Generated from `$ORIG/ShareX/Presentation/TaskSettings/TaskSettingsPageBuilder.cs`: every builder call that carries a user-visible string, with strings resolved to English.
- `pages.Add("general", ParentPage("general", "General", icon:settings, _generalOverride, "Override general settings"));`
- `pages.Add("upload", ParentPage("upload", "Upload", icon:upload, _uploadOverride, "Override upload settings"));`

#### BuildTaskPage

- `accountControls.Add(Check("Override default FTP account", ftpOverride));`
- `accountControls.Add(Row("FTP account:", ftp));`
- `accountControls.Add(Check("Override default custom uploader", customOverride));`
- `accountControls.Add(Row("Custom uploader:", custom));`
- `Button browseFolder = Button("Browse...", async () =>`
- `return Page("task", "Task", icon:keyboard,`
- `Card("Task", Row("Task:", TaskMenu(() => _settings.Job, value => _settings.Job = value)),`
- `Row("Description:", Text(() => _settings.Description, value => _settings.Description = value))),`
- `Card("After capture tasks", Check("Override after capture tasks", afterCaptureOverride), afterCapture),`
- `Card("After upload tasks", Check("Override after upload tasks", afterUploadOverride), afterUpload),`
- `Card("Destinations", Check("Override destinations", destinationsOverride), destinations),`
- `Card("Uploader accounts", accountControls.ToArray()),`
- `Card("Screenshots folder", Check("Override screenshots folder", folderOverride), folderRow));`

#### BuildNotificationsPage

- `toastOptions.Children.Add(Row("Duration (seconds):", Number(() => (decimal)general.ToastWindowDuration, value => general.ToastWindowDuration = (float)value, 0, 60, 0.1m)));`
- `toastOptions.Children.Add(Row("Fade duration (seconds):", Number(() => (decimal)general.ToastWindowFadeDuration, value => general.ToastWindowFadeDuration = (float)value, 0, 10, 0.1m)));`
- `toastOptions.Children.Add(Row("Placement:", EnumCombo(() => general.ToastWindowPlacement, value => general.ToastWindowPlacement = value)));`
- `toastOptions.Children.Add(Row("Width:", Number(() => general.ToastWindowSize.Width, value => general.ToastWindowSize = new DrawingSize((int)value, general.ToastWindowSize.Height), 100, 2000)));`
- `toastOptions.Children.Add(Row("Height:", Number(() => general.ToastWindowSize.Height, value => general.ToastWindowSize = new DrawingSize(general.ToastWindowSize.Width, (int)value), 50, 2000)));`
- `toastOptions.Children.Add(Row("Left click action:", EnumCombo(() => general.ToastWindowLeftClickAction, value => general.ToastWindowLeftClickAction = value)));`
- `toastOptions.Children.Add(Row("Right click action:", EnumCombo(() => general.ToastWindowRightClickAction, value => general.ToastWindowRightClickAction = value)));`
- `toastOptions.Children.Add(Row("Middle click action:", EnumCombo(() => general.ToastWindowMiddleClickAction, value => general.ToastWindowMiddleClickAction = value)));`
- `toastOptions.Children.Add(Row("Notification button size:", Number(() => general.ToastWindowButtonSize,`
- `toastOptions.Children.Add(Row("Notification buttons:", Button("Configure...", () =>`
- `toastOptions.Children.Add(Check("Automatically hide on screen capture", () => general.ToastWindowAutoHide, value => general.ToastWindowAutoHide = value));`
- `toastOptions.Children.Add(Check("Disable toast notifications on fullscreen", () => general.DisableNotificationsOnFullscreen, value => general.DisableNotificationsOnFullscreen = value));`
- `return Page("general-notifications", "Notifications", icon:bell,`
- `EnabledCard(_generalOverride, "Sounds",`
- `Check("Play sound after capture is made", () => general.PlaySoundAfterCapture, value => general.PlaySoundAfterCapture = value),`
- `Check("Play sound after task is completed", () => general.PlaySoundAfterUpload, value => general.PlaySoundAfterUpload = value),`
- `Check("Play sound after action is completed", () => general.PlaySoundAfterAction, value => general.PlaySoundAfterAction = value)),`
- `EnabledCard(_generalOverride, "Toast notification",`
- `Check("Show toast notification after task is completed", showToast), toastOptions),`
- `EnabledCard(_generalOverride, "Custom sounds",`
- `SoundPath("Use custom capture sound", () => general.UseCustomCaptureSound, value => general.UseCustomCaptureSound = value,`
- `SoundPath("Use custom task completed sound", () => general.UseCustomTaskCompletedSound, value => general.UseCustomTaskCompletedSound = value,`
- `SoundPath("Use custom action completed sound", () => general.UseCustomActionCompletedSound, value => general.UseCustomActionCompletedSound = value,`
- `SoundPath("Use custom error sound", () => general.UseCustomErrorSound, value => general.UseCustomErrorSound = value,`

#### BuildImagePage

- `CheckBox autoQuality = Check("Adjust JPEG quality automatically to keep image size near the specified size", () => image.ImageAutoJPEGQuality, value => image.ImageAutoJPEGQuality = value);`
- `Row("PNG bit depth:", EnumCombo(() => image.ImagePNGBitDepth, value => image.ImagePNGBitDepth = value)),`
- `Row("PNG compression level:",`
- `Row("PNG filter:", ObjectCombo(`
- `Row("JPEG quality:", Number(() => image.ImageJPEGQuality, value => image.ImageJPEGQuality = (int)value, 0, 100)),`
- `Row("JPEG chroma subsampling:", ObjectCombo(`
- `Control gifOptions = Row("GIF quality:", EnumCombo(() => image.ImageGIFQuality, value => image.ImageGIFQuality = value));`
- `Control bmpOptions = Row("BMP bit depth:", EnumCombo(() => image.ImageBMPBitDepth, value => image.ImageBMPBitDepth = value));`
- `Child = EnabledCard(_imageOverride, "Automatic JPEG",`
- `Check("Use JPEG if image size is bigger than the specified size", autoJpeg),`
- `Row("Size limit (kB):", autoJpegSize), autoQuality)`
- `return Page("image", "Image", icon:image,`
- `EnabledCard(_imageOverride, "Image quality",`
- `Row("Image format:", EnumCombo(() => image.ImageFormat, value =>`
- `Row("If file exists:", EnumCombo(() => image.FileExistAction, value => image.FileExistAction = value))),`

#### BuildImageEffectsPage

- `return Page("image-effects", "Effects", icon:wand_sparkles,`
- `EnabledCard(_imageOverride, "Image effects",`
- `Check("Show image effects window after capture", () => image.ShowImageEffectsWindowAfterCapture, value => image.ShowImageEffectsWindowAfterCapture = value),`
- `Check("Only apply effects to region capture", () => image.ImageEffectOnlyRegionCapture, value => image.ImageEffectOnlyRegionCapture = value),`
- `Check("Use random image effect", () => image.UseRandomImageEffect, value => image.UseRandomImageEffect = value),`
- `Button("Image effects configuration...", () => TaskHelpers.OpenImageEffectsSingleton(_settings)),`
- `Hint("You can enable or disable image effects from After capture tasks → Add image effects.")));`

#### BuildThumbnailPage

- `TextBlock preview = Hint("ImageName" + image.ThumbnailName + ".jpg");`
- `name.PropertyChanged += (_, _) => preview.Text = "ImageName" + name.Value + ".jpg";`
- `return Page("image-thumbnail", "Thumbnail", icon:images,`
- `EnabledCard(_imageOverride, "Thumbnail",`
- `Row("Width:", Number(() => image.ThumbnailWidth, value => image.ThumbnailWidth = (int)value, 0, 10000)),`
- `Row("Height:", Number(() => image.ThumbnailHeight, value => image.ThumbnailHeight = (int)value, 0, 10000)),`
- `Row("Thumbnail name:", Text(name)),`
- `Row("Preview:", preview),`
- `Check("Create thumbnail only if image is bigger than thumbnail size", () => image.ThumbnailCheckSize, value => image.ThumbnailCheckSize = value)));`

#### BuildCapturePage

- `CheckBox shadow = Check("Capture window with shadow", () => capture.CaptureShadow, value => capture.CaptureShadow = value);`
- `Button selectRegion = Button("Select region...", async () =>`
- `return Page("capture", "Capture", icon:camera,`
- `EnabledCard(_captureOverride, "Screenshots",`
- `Check("Show cursor in screenshots", () => capture.ShowCursor, value => capture.ShowCursor = value),`
- `Row("Screenshot delay (seconds):", Number(() => capture.ScreenshotDelay, value => capture.ScreenshotDelay = value, 0, 60, 0.1m)),`
- `Check("Capture window with transparency", transparent), shadow,`
- `Row("Shadow offset:", shadowOffset),`
- `Check("Capture client area for window captures", () => capture.CaptureClientArea, value => capture.CaptureClientArea = value),`
- `Check("Hide taskbar when it intersects a captured window", () => capture.CaptureAutoHideTaskbar, value => capture.CaptureAutoHideTaskbar = value),`
- `Check("Automatically hide desktop icons", () => capture.CaptureAutoHideDesktopIcons, value => capture.CaptureAutoHideDesktopIcons = value),`
- `Check("HDR screenshot color corrector", () => capture.HDRScreenshotColorCorrection, value => capture.HDRScreenshotColorCorrection = value)),`
- `EnabledCard(_captureOverride, "Preconfigured region", regionGrid, selectRegion),`
- `EnabledCard(_captureOverride, "Preconfigured window",`
- `Row("Window title:", Text(() => capture.CaptureCustomWindow, value => capture.CaptureCustomWindow = value))));`

#### BuildRegionCapturePage

- `CheckBox detectControls = Check("Also detect controls inside windows", () => options.DetectControls, value => options.DetectControls = value);`
- `CheckBox squareMagnifier = Check("Use square magnifier", () => options.UseSquareMagnifier, value => options.UseSquareMagnifier = value);`
- `return Page("capture-region", "Region capture", icon:crop,`
- `EnabledCard(_captureOverride, "Selection",`
- `Check("Quick capture", () => options.QuickCapture, value => options.QuickCapture = value),`
- `Check("Detect window regions", detectWindows), detectControls,`
- `Check("Restrict capture and cursor to the active monitor", () => options.ActiveMonitorMode, value => options.ActiveMonitorMode = value),`
- `Row("Background dim strength (%):", Number(() => options.BackgroundDimStrength, value => options.BackgroundDimStrength = (int)value, 0, 100))),`
- `EnabledCard(_captureOverride, "Mouse actions",`
- `Row("Right click:", EnumCombo(() => options.RegionCaptureActionRightClick, value => options.RegionCaptureActionRightClick = value)),`
- `Row("Middle click:", EnumCombo(() => options.RegionCaptureActionMiddleClick, value => options.RegionCaptureActionMiddleClick = value)),`
- `Row("Mouse 4 click:", EnumCombo(() => options.RegionCaptureActionX1Click, value => options.RegionCaptureActionX1Click = value)),`
- `Row("Mouse 5 click:", EnumCombo(() => options.RegionCaptureActionX2Click, value => options.RegionCaptureActionX2Click = value))),`
- `EnabledCard(_captureOverride, "Information and magnifier",`
- `Check("Show position and size info", () => options.ShowInfo, value => options.ShowInfo = value),`
- `Check("Use custom info text", customInfo), customInfoText,`
- `Check("Show magnifier near cursor", magnifier), squareMagnifier,`
- `Row("Magnifier size:", magnifierSize),`
- `Row("Magnifier pixel count:", pixelCount),`
- `Check("Show center crosshair", () => options.ShowCenterCrosshair, value => options.ShowCenterCrosshair = value),`
- `Check("Show screen-wide crosshair", () => options.ShowScreenCrosshair, value => options.ShowScreenCrosshair = value)));`

#### BuildScreenRecorderPage

- `Control systemAudio = Check("Record system audio", recordSystemAudio);`
- `Control systemAudioDevice = Row("System audio device:", systemAudioDevices);`
- `Control microphone = Check("Record microphone", recordMicrophone);`
- `Control microphoneDevice = Row("Microphone:", microphones);`
- `Control showBar = Check("Show recorder bar before recording", () => capture.ScreenRecordShowBar, value => capture.ScreenRecordShowBar = value);`
- `Control hardware = Check("Require hardware video encoding", () => capture.ScreenRecordRequireHardwareEncoder, value => capture.ScreenRecordRequireHardwareEncoder = value);`
- `Control bitrate = Row("Video bitrate (kbps):", bitrateControl);`
- `Control cameraEnabled = Check("Show camera overlay", recordCamera);`
- `Control cameraDevice = Row("Camera:", cameras);`
- `Control cameraResolution = Row("Capture resolution:",`
- `Control cameraFps = Row("Camera FPS:",`
- `Control cameraPosition = Row("Placement:",`
- `Control cameraWidth = Row("Width (% of recording):",`
- `Control cameraShape = Row("Shape:",`
- `Control cameraMargin = Row("Margin (pixels):",`
- `Control cameraPanel = EnabledCard(_captureOverride, "Camera overlay", cameraContent);`
- `Control twoPass = Check("Record losslessly first, then apply encoding options", () => capture.ScreenRecordTwoPassEncoding, value => capture.ScreenRecordTwoPassEncoding = value);`
- `Control legacyOptions = Button("Screen recording options...", ShowScreenRecordingOptions);`
- `return Page("capture-screen-recorder", "Screen recorder", icon:video,`
- `EnabledCard(_captureOverride, "Built-in screen recorder",`
- `Check("Use built-in screen recorder", native),`
- `EnabledCard(_captureOverride, "Recording",`
- `Row("Screen recording FPS:", Number(() => capture.ScreenRecordFPS, value => capture.ScreenRecordFPS = (int)value, 1, 120)),`
- `Row("GIF FPS:", Number(() => capture.GIFFPS, value => capture.GIFFPS = (int)value, 1, HelpersOptions.DevMode ? 60 : 30)),`
- `Check("Show cursor in recording", () => capture.ScreenRecordShowCursor, value => capture.ScreenRecordShowCursor = value),`
- `Check("Automatically start mouse highlighter", () => capture.ScreenRecordMouseHighlighter, value => capture.ScreenRecordMouseHighlighter = value),`
- `Button("Mouse highlighter options...", () => _window.NavigateToPage("tools-mouse-highlighter")),`
- `Check("Show recording timer", () => capture.ScreenRecordShowTimer, value => capture.ScreenRecordShowTimer = value),`
- `Check("Show recording toolbar button labels", () => capture.ScreenRecordShowButtonLabels, value => capture.ScreenRecordShowButtonLabels = value),`
- `Check("Use start delay", startDelayEnabled), Row("Start delay (seconds):", startDelay),`
- `Check("Use fixed duration", fixedDuration), Row("Duration (seconds):", duration)),`
- `EnabledCard(_captureOverride, "Encoding and capture",`
- `Check("Ask for confirmation when aborting", () => capture.ScreenRecordAskConfirmationOnAbort, value => capture.ScreenRecordAskConfirmationOnAbort = value),`

#### BuildOcrPage

- `language = new ComboBox { IsEnabled = false, PlaceholderText = "OCR languages are unavailable" };`
- `CheckBox autoCopy = Check("Automatically copy results to clipboard", () => options.AutoCopy, value => options.AutoCopy = value);`
- `return Page("capture-ocr", "OCR", icon:scan_text,`
- `EnabledCard(_captureOverride, "Optical character recognition",`
- `Row("Default language:", language),`
- `Check("Process OCR silently", silent), autoCopy,`
- `Check("Close OCR window after opening service link", () => options.CloseWindowAfterOpeningServiceLink, value => options.CloseWindowAfterOpeningServiceLink = value),`
- `Button("OCR help...", () => URLHelpers.OpenURL(Links.DocsOCR))));`

#### BuildFileNamingPage

- `return Page("upload-file-naming", "File naming", icon:file_pen,`
- `EnabledCard(_uploadOverride, "Name patterns",`
- `Row("Capture or clipboard upload:", capturePatternTextBox), Row("Preview:", capturePreview),`
- `Row("Window capture:", windowPatternTextBox), Row("Preview:", windowPreview),`
- `Check("Use name pattern for file uploads", () => upload.FileUploadUseNamePattern, value => upload.FileUploadUseNamePattern = value),`
- `Check("Replace URL-problematic characters with underscores", () => upload.FileUploadReplaceProblematicCharacters, value => upload.FileUploadReplaceProblematicCharacters = value),`
- `Row("Auto increment number:", autoIncrement)),`
- `EnabledCard(_uploadOverride, "Time zone",`
- `Check("Use custom time zone", customTimeZone), Row("Time zone:", timeZone)),`
- `EnabledCard(_uploadOverride, "URL replacement",`
- `Check("Replace result URL using a regular expression", regexReplace),`
- `Row("Pattern:", regexPattern), Row("Replacement:", regexReplacement)));`

#### BuildClipboardUploadPage

- `return Page("upload-clipboard", "Clipboard upload", icon:clipboard,`
- `EnabledCard(_uploadOverride, "Clipboard content",`
- `Check("If clipboard contains a file URL, download and upload it", () => upload.ClipboardUploadURLContents, value => upload.ClipboardUploadURLContents = value),`
- `Check("If clipboard contains a URL, use URL shortener", () => upload.ClipboardUploadShortenURL, value => upload.ClipboardUploadShortenURL = value),`
- `Check("If clipboard contains a URL, share it using URL sharing service", () => upload.ClipboardUploadShareURL, value => upload.ClipboardUploadShareURL = value),`
- `Check("If clipboard contains a folder path, index and upload it", () => upload.ClipboardUploadAutoIndexFolder, value => upload.ClipboardUploadAutoIndexFolder = value)));`

#### BuildUploaderFiltersPage

- `Button add = Button("Add", () =>`
- `Button update = Button("Update", () =>`
- `Button remove = Button("Remove", () =>`
- `return Page("upload-filters", "Uploader filters", icon:filter,`
- `EnabledCard(_uploadOverride, "Filters", list,`
- `Row("Uploader:", uploader),`
- `Row("Extensions:", extensions),`
- `Hint("Separate extensions with commas, for example: png, jpg, jpeg"),`

#### BuildToolsPage

- `return Page("tools", "Tools", icon:wrench,`
- `EnabledCard(_toolsOverride, "Screen color picker",`
- `Row("Format:", PixelInfoText(new(picker.Format, value => picker.Format = value))),`
- `Row("Format (Ctrl + click):", PixelInfoText(new(picker.FormatCtrl, value => picker.FormatCtrl = value))),`
- `Row("Info text:", PixelInfoText(new(picker.InfoText, value => picker.InfoText = value))),`
- `Check("Show magnifier", () => picker.ShowMagnifier, value => picker.ShowMagnifier = value)));`

#### BuildMouseHighlighterPage

- `return Page("tools-mouse-highlighter", "Mouse highlighter", icon:mouse_pointer_click,`
- `EnabledCard(_toolsOverride, "Mouse highlighter",`

#### BuildImageEditorPage

- `return Page("tools-image-editor", "Image editor", icon:image,`
- `EnabledCard(_toolsOverride, "General",`
- `Check("Remember window state", () => options.RememberWindowState, value => options.RememberWindowState = value),`
- `Check("Show exit confirmation", () => options.ShowExitConfirmation, value => options.ShowExitConfirmation = value),`
- `Check("Zoom to fit on open", () => options.ZoomToFitOnOpen, value => options.ZoomToFitOnOpen = value),`
- `Check("Quick crop", () => options.QuickCrop, value => options.QuickCrop = value),`
- `Check("Auto close editor on task", () => options.AutoCloseEditorOnTask, value => options.AutoCloseEditorOnTask = value),`
- `Check("Auto copy image to clipboard", () => options.AutoCopyImageToClipboard, value => options.AutoCopyImageToClipboard = value),`
- `Check("Show insert image dialog", () => options.ShowInsertImageDialog, value => options.ShowInsertImageDialog = value),`
- `Check("Show notifications", () => options.ShowNotifications, value => options.ShowNotifications = value),`
- `Button("Customize toolbar...", () => _window.ShowImageEditorToolbarEditor(options))));`

#### BuildActionsPage

- `Button add = Button("Add...", () =>`
- `Button edit = Button("Edit...", () =>`
- `Button duplicate = Button("Duplicate", () =>`
- `Button remove = Button("Remove", () =>`
- `return Page("actions", "Actions", icon:zap,`
- `EnabledCard(_actionsOverride, "Actions", list, ButtonRow(add, edit, duplicate, remove),`
- `Hint("You can enable or disable actions from After capture tasks → Perform actions.")));`

#### BuildWatchFoldersPage

- `Button add = Button("Add...", () =>`
- `Button edit = Button("Edit...", () =>`
- `Button remove = Button("Remove", () =>`
- `return Page("watch-folders", "Watch folders", icon:folder_search,`
- `Card("Watch folders",`
- `Check("Watch folders and upload newly created files", enabled),`

#### BuildAdvancedPage

- `return Page("advanced", "Advanced", icon:sliders_horizontal, controls.ToArray());`

#### ParentPage

- `Header = "Upload result",`
- `Text = "Destinations" + "...",`
