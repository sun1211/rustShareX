# ShareX settings reference (generated from the original source)

Every persisted key of the original ShareX 21 (`$ORIG` = `docs/reseach/shareX_old/`, HEAD `f9607b8f8f`): type, effective
default, secret flag, value kind and platform rule, so the rebuild's schemas (plan cards P1-15..P1-19, P2-06, P2-15,
P5-05) can be checked for completeness and losslessness (D10). Behaviour is in [`../flow/`](../flow/README.md); the
functional inventory is [`sharex-functionality-inventory.md`](sharex-functionality-inventory.md).

**How it was generated.** A script parsed every C# class under `$ORIG` and walked the type graph from the persisted roots
(`ApplicationConfig`, `HotkeysConfig`, `UploadersConfig`, `CustomUploaderItem`, `HistoryItem`, `ImageEffectPreset`) with
the rules of the original's Newtonsoft setup (`WritablePropertiesOnlyResolver`, from which the DPAPI resolver derives):
public fields and publicly writable properties are **stored**; `[JsonIgnore]`, get-only, non-public-setter,
expression-bodied and `ShouldSerializeX() => false` members are **not stored** (listed under each class, never emit
them). Base-class members are included (`SettingsBase.ApplicationVersion` in all three files, `ImageEffect.Enabled/Name`).
Regenerate when the pin moves (P0-01); the script is described in §"Regenerating".

**Columns.**
- **Default (effective):** the value after construction — field/property initializer, then the parameterless constructor
  (`(ctor)`); `(attr, applied in ctor)` means the constructor calls `ApplyDefaultPropertyValues()`, which applies the
  `[DefaultValue]` attribute. A `[DefaultValue]` attribute that is never applied only drives the original's "reset" in
  property editors and is noted as such. Values without an initializer are `default(T)`, written out explicitly.
  Symbolic defaults (lists built by static members) are resolved in the appendix.
- **Secret (rebuild):** `[JsonEncrypt]` fields (DPAPI-encrypted **only in UploadersConfig**; in TaskSettings they are
  plaintext in the original) plus values the original stores unencrypted but the rebuild treats as secrets (convention
  §13). Every "yes" row moves to `SecureStore` (P1-15, P1-16, P1-19, P5-05).
- **Kind:** `path`, `device`, `font` — values that may not exist on another OS; on cross-OS import they are kept raw,
  reported inert and replaced by the platform default at runtime (flow 02 §10, P1-32).
- **Platform:** the capability the key needs (architect §4.5); empty = available wherever its feature exists.
- **TaskSettings keys** appear in `ApplicationConfig.json` (`DefaultTaskSettings`) **and** in every workflow of
  `HotkeysConfig.json` (`HotkeySettings.TaskSettings`; only overridden sections are stored, F-SET-12).

## Summary

989 stored keys in 76 classes (+ 295 parameters in 51 legacy effect classes);
51 `[JsonEncrypt]` fields (48 in the UploadersConfig tree, DPAPI; 3 in `AIOptions`, plaintext) plus the
plaintext secrets listed in the Secret column.

| Class | File | Stored keys | `[JsonEncrypt]` | Source |
|---|---|---|---|---|
| [`ApplicationConfig`](#applicationconfig) | ApplicationConfig.json | 94 | 0 | `ShareX/ApplicationConfig.cs` |
| [`TaskSettings`](#tasksettings) | ApplicationConfig.json | 36 | 0 | `ShareX/TaskSettings.cs` |
| [`TaskSettingsGeneral`](#tasksettingsgeneral) | ApplicationConfig.json | 23 | 0 | `ShareX/TaskSettings.cs` |
| [`NotificationActionButton`](#notificationactionbutton) | ApplicationConfig.json | 4 | 0 | `ShareX/Presentation/Notification/NotificationActionButton.cs` |
| [`TaskSettingsImage`](#tasksettingsimage) | ApplicationConfig.json | 21 | 0 | `ShareX/TaskSettings.cs` |
| [`ImageEffectPreset`](#imageeffectpreset) | ApplicationConfig.json | 2 | 0 | `ShareX.ImageEffectsLib/ImageEffectPreset.cs` |
| [`TaskSettingsCapture`](#tasksettingscapture) | ApplicationConfig.json | 45 | 0 | `ShareX/TaskSettings.cs` |
| [`RegionCaptureOptions`](#regioncaptureoptions) | ApplicationConfig.json | 18 | 0 | `ShareX.ScreenCaptureLib/RegionCaptureOptions.cs` |
| [`FFmpegOptions`](#ffmpegoptions) | ApplicationConfig.json | 30 | 0 | `ShareX.ScreenCaptureLib/ScreenRecording/FFmpegOptions.cs` |
| [`ScrollingCaptureOptions`](#scrollingcaptureoptions) | ApplicationConfig.json | 8 | 0 | `ShareX.ScreenCaptureLib/ScrollingCaptureOptions.cs` |
| [`OCROptions`](#ocroptions) | ApplicationConfig.json | 8 | 0 | `ShareX.Tools/Tools/OCR/OCROptions.cs` |
| [`OCRServiceLinkOption`](#ocrservicelinkoption) | ApplicationConfig.json | 2 | 0 | `ShareX.Tools/Tools/OCR/OCRViewModel.cs` |
| [`TaskSettingsUpload`](#tasksettingsupload) | ApplicationConfig.json | 14 | 0 | `ShareX/TaskSettings.cs` |
| [`UploaderFilter`](#uploaderfilter) | ApplicationConfig.json | 2 | 0 | `ShareX.UploadersLib/UploaderFilter.cs` |
| [`ExternalProgram`](#externalprogram) | ApplicationConfig.json | 8 | 0 | `ShareX.HelpersLib/ExternalProgram.cs` |
| [`TaskSettingsTools`](#tasksettingstools) | ApplicationConfig.json | 12 | 0 | `ShareX/TaskSettings.cs` |
| [`ColorPickerOptions`](#colorpickeroptions) | ApplicationConfig.json | 1 | 0 | `ShareX.HelpersLib/ColorPickerOptions.cs` |
| [`ScreenColorPickerOptions`](#screencolorpickeroptions) | ApplicationConfig.json | 4 | 0 | `ShareX.Avalonia/Windows/ScreenColorPickerOptions.cs` |
| [`PinToScreenOptions`](#pintoscreenoptions) | ApplicationConfig.json | 15 | 0 | `ShareX.Tools/Tools/PinToScreen/PinToScreenContracts.cs` |
| [`MouseHighlighterOptions`](#mousehighlighteroptions) | ApplicationConfig.json | 19 | 0 | `ShareX.Tools/Tools/MouseHighlighter/MouseHighlighterOptions.cs` |
| [`IndexerSettings`](#indexersettings) | ApplicationConfig.json | 15 | 0 | `ShareX.Tools/Tools/DirectoryIndexer/IndexerSettings.cs` |
| [`ImageCombinerOptions`](#imagecombineroptions) | ApplicationConfig.json | 5 | 0 | `ShareX.Tools/Tools/ImageCombiner/ImageCombinerOptions.cs` |
| [`VideoConverterOptions`](#videoconverteroptions) | ApplicationConfig.json | 10 | 0 | `ShareX.Tools/Tools/VideoConverter/VideoConverterOptions.cs` |
| [`VideoThumbnailOptions`](#videothumbnailoptions) | ApplicationConfig.json | 20 | 0 | `ShareX.Tools/Tools/VideoThumbnailer/VideoThumbnailOptions.cs` |
| [`BorderlessWindowSettings`](#borderlesswindowsettings) | ApplicationConfig.json | 4 | 0 | `ShareX.Tools/Tools/BorderlessWindow/BorderlessWindowSettings.cs` |
| [`AIOptions`](#aioptions) | ApplicationConfig.json | 14 | 3 | `ShareX.Tools/Tools/AnalyzeImage/AIOptions.cs` |
| [`ImageEditorOptions`](#imageeditoroptions) | ApplicationConfig.json | 74 | 0 | `ShareX.ImageEditor/Integration/ImageEditorOptions.cs` |
| [`ImageEditorToolbarItemOptions`](#imageeditortoolbaritemoptions) | ApplicationConfig.json | 4 | 0 | `ShareX.ImageEditor/Integration/ImageEditorToolbarItemOptions.cs` |
| [`BackgroundRemoverOptions`](#backgroundremoveroptions) | ApplicationConfig.json | 2 | 0 | `ShareX.Tools/Tools/BackgroundRemover/BackgroundRemoverOptions.cs` |
| [`TaskSettingsAdvanced`](#tasksettingsadvanced) | ApplicationConfig.json | 22 | 0 | `ShareX/TaskSettings.cs` |
| [`WatchFolderSettings`](#watchfoldersettings) | ApplicationConfig.json | 4 | 0 | `ShareX/WatchFolderSettings.cs` |
| [`QuickTaskInfo`](#quicktaskinfo) | ApplicationConfig.json | 3 | 0 | `ShareX/QuickTaskInfo.cs` |
| [`ApplicationThemeOptions`](#applicationthemeoptions) | ApplicationConfig.json | 4 | 0 | `ShareX.Avalonia/Theming/ApplicationThemeOptions.cs` |
| [`ClipboardFormat`](#clipboardformat) | ApplicationConfig.json | 2 | 0 | `ShareX.HelpersLib/ClipboardFormat.cs` |
| [`RecentTask`](#recenttask) | ApplicationConfig.json | 6 | 0 | `ShareX/RecentTask.cs` |
| [`HistorySettings`](#historysettings) | ApplicationConfig.json | 7 | 0 | `ShareX.HistoryLib/Models/HistorySettings.cs` |
| [`WindowState`](#windowstate) | ApplicationConfig.json | 3 | 0 | `ShareX.HelpersLib/WindowState.cs` |
| [`ImageHistorySettings`](#imagehistorysettings) | ApplicationConfig.json | 11 | 0 | `ShareX.HistoryLib/Models/ImageHistorySettings.cs` |
| [`PrintSettings`](#printsettings) | ApplicationConfig.json | 8 | 0 | `ShareX.HelpersLib/Printer/PrintSettings.cs` |
| [`XmlFont`](#xmlfont) | ApplicationConfig.json | 4 | 0 | `ShareX.HelpersLib/XmlFont.cs` |
| [`ProxyInfo`](#proxyinfo) | ApplicationConfig.json | 5 | 0 | `ShareX.HelpersLib/ProxyInfo.cs` |
| [`HotkeysConfig`](#hotkeysconfig) | HotkeysConfig.json | 2 | 0 | `ShareX/HotkeysConfig.cs` |
| [`HotkeySettings`](#hotkeysettings) | HotkeysConfig.json | 2 | 0 | `ShareX/HotkeySettings.cs` |
| [`HotkeyInfo`](#hotkeyinfo) | HotkeysConfig.json | 2 | 0 | `ShareX.HelpersLib/Input/HotkeyInfo.cs` |
| [`UploadersConfig`](#uploadersconfig) | UploadersConfig.json | 173 | 25 | `ShareX.UploadersLib/UploadersConfig.cs` |
| [`OAuth2Info`](#oauth2info) | UploadersConfig.json | 4 | 0 | `ShareX.UploadersLib/OAuth/OAuth2Info.cs` |
| [`OAuth2Token`](#oauth2token) | UploadersConfig.json | 6 | 2 | `ShareX.UploadersLib/OAuth/OAuth2Token.cs` |
| [`OAuth2ProofKey`](#oauth2proofkey) | UploadersConfig.json | 0 | 0 | `ShareX.UploadersLib/OAuth/OAuth2ProofKey.cs` |
| [`ImgurAlbumData`](#imguralbumdata) | UploadersConfig.json | 20 | 0 | `ShareX.UploadersLib/ImageUploaders/Imgur.cs` |
| [`ImgurImageData`](#imgurimagedata) | UploadersConfig.json | 23 | 0 | `ShareX.UploadersLib/ImageUploaders/Imgur.cs` |
| [`ImageShackOptions`](#imageshackoptions) | UploadersConfig.json | 6 | 1 | `ShareX.UploadersLib/ImageUploaders/ImageShackUploader.cs` |
| [`OAuthInfo`](#oauthinfo) | UploadersConfig.json | 11 | 3 | `ShareX.UploadersLib/OAuth/OAuthInfo.cs` |
| [`FlickrSettings`](#flickrsettings) | UploadersConfig.json | 10 | 0 | `ShareX.UploadersLib/ImageUploaders/FlickrUploader.cs` |
| [`PhotobucketAccountInfo`](#photobucketaccountinfo) | UploadersConfig.json | 4 | 0 | `ShareX.UploadersLib/ImageUploaders/Photobucket.cs` |
| [`CheveretoUploader`](#cheveretouploader) | UploadersConfig.json | 2 | 1 | `ShareX.UploadersLib/ImageUploaders/CheveretoUploader.cs` |
| [`PastebinSettings`](#pastebinsettings) | UploadersConfig.json | 8 | 2 | `ShareX.UploadersLib/TextUploaders/Pastebin.cs` |
| [`PrivateBinSettings`](#privatebinsettings) | UploadersConfig.json | 7 | 2 | `ShareX.UploadersLib/TextUploaders/PrivateBin.cs` |
| [`FTPAccount`](#ftpaccount) | UploadersConfig.json | 16 | 2 | `ShareX.UploadersLib/FileUploaders/FTPAccount.cs` |
| [`OneDriveFileInfo`](#onedrivefileinfo) | UploadersConfig.json | 3 | 0 | `ShareX.UploadersLib/FileUploaders/OneDrive.cs` |
| [`OAuthUserInfo`](#oauthuserinfo) | UploadersConfig.json | 5 | 0 | `ShareX.UploadersLib/OAuth/OAuthUserInfo.cs` |
| [`GoogleDriveSharedDrive`](#googledriveshareddrive) | UploadersConfig.json | 2 | 0 | `ShareX.UploadersLib/FileUploaders/GoogleDrive.cs` |
| [`BoxFileEntry`](#boxfileentry) | UploadersConfig.json | 7 | 0 | `ShareX.UploadersLib/FileUploaders/Box.cs` |
| [`BoxFileSharedLink`](#boxfilesharedlink) | UploadersConfig.json | 1 | 0 | `ShareX.UploadersLib/FileUploaders/Box.cs` |
| [`MegaFolderInfo`](#megafolderinfo) | UploadersConfig.json | 2 | 0 | `ShareX.UploadersLib/FileUploaders/Mega.cs` |
| [`LocalhostAccount`](#localhostaccount) | UploadersConfig.json | 10 | 1 | `ShareX.UploadersLib/FileUploaders/LocalhostAccount.cs` |
| [`AmazonS3Settings`](#amazons3settings) | UploadersConfig.json | 17 | 1 | `ShareX.UploadersLib/FileUploaders/AmazonS3Settings.cs` |
| [`PushbulletSettings`](#pushbulletsettings) | UploadersConfig.json | 3 | 1 | `ShareX.UploadersLib/FileUploaders/Pushbullet.cs` |
| [`PushbulletDevice`](#pushbulletdevice) | UploadersConfig.json | 2 | 0 | `ShareX.UploadersLib/FileUploaders/Pushbullet.cs` |
| [`LambdaSettings`](#lambdasettings) | UploadersConfig.json | 2 | 1 | `ShareX.UploadersLib/FileUploaders/Lambda.cs` |
| [`ImgFishSettings`](#imgfishsettings) | UploadersConfig.json | 2 | 1 | `ShareX.UploadersLib/FileUploaders/ImgFish.cs` |
| [`LobFileSettings`](#lobfilesettings) | UploadersConfig.json | 1 | 1 | `ShareX.UploadersLib/FileUploaders/LobFile.cs` |
| [`PomfUploader`](#pomfuploader) | UploadersConfig.json | 2 | 0 | `ShareX.UploadersLib/FileUploaders/PomfUploader.cs` |
| [`PlikSettings`](#pliksettings) | UploadersConfig.json | 11 | 2 | `ShareX.UploadersLib/FileUploaders/PlikSettings.cs` |
| [`KuttSettings`](#kuttsettings) | UploadersConfig.json | 5 | 2 | `ShareX.UploadersLib/URLShorteners/KuttURLShortener.cs` |
| [`CustomUploaderItem`](#customuploaderitem) | UploadersConfig.json | 15 | 0 | `ShareX.UploadersLib/CustomUploader/CustomUploaderItem.cs` |
| [`HistoryItem`](#historyitem) | History | 10 | 0 | `ShareX.HistoryLib/Models/HistoryItem.cs` |

## ApplicationConfig.json


### ApplicationConfig

Source: `$ORIG/ShareX/ApplicationConfig.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `ApplicationVersion` | `string` | `null` |  |  |  | drives first run, upgrades and migrations; the rebuild writes the parity version (D17); inherited from `SettingsBase` |
|  | `DefaultTaskSettings` | `TaskSettings` | `new TaskSettings()` |  |  |  |  |
|  | `FirstTimeRunDate` | `DateTime` | `DateTime.Now` |  |  |  |  |
|  | `ShowStartScreen` | `bool` | `true` |  |  |  |  |
|  | `FileUploadDefaultDirectory` | `string` | `""` |  | path |  |  |
|  | `NameParserAutoIncrementNumber` | `int` | `0` |  |  |  |  |
|  | `QuickTaskPresets` | `List<QuickTaskInfo>` | `QuickTaskInfo.DefaultPresets` |  |  |  |  |
|  | `FirstTimeMinimizeToTray` | `bool` | `true` |  |  | requires `tray` |  |
| General | `Language` | `SupportedLanguage` | `SupportedLanguage.Automatic` |  |  |  |  |
| General | `ShowTray` | `bool` | `true` |  |  | requires `tray` |  |
| General | `SilentRun` | `bool` | `false` |  |  | requires `tray` |  |
| General | `TrayIconProgressEnabled` | `bool` | `true` |  |  | requires `tray` |  |
| General | `TaskbarProgressEnabled` | `bool` | `true` |  |  | requires `taskbar.progress` (Windows; macOS Dock / Unity partial) |  |
| General | `UseWhiteShareXIcon` | `bool` | `false` |  |  | inert on macOS (template icon) |  |
| General | `RememberMainFormPosition` | `bool` | `false` |  |  |  |  |
| General | `MainFormPosition` | `Point` | `Point.Empty` |  |  |  |  |
| General | `RememberMainFormSize` | `bool` | `false` |  |  |  |  |
| General | `MainFormSize` | `Size` | `Size.Empty` |  |  |  |  |
| General | `TrayLeftClickAction` | `HotkeyType` | `HotkeyType.RectangleRegion` |  |  | requires `tray` |  |
| General | `TrayLeftDoubleClickAction` | `HotkeyType` | `HotkeyType.OpenMainWindow` |  |  | requires `tray` |  |
| General | `TrayMiddleClickAction` | `HotkeyType` | `HotkeyType.ClipboardUploadWithContentViewer` |  |  | requires `tray` |  |
| General | `AutoCheckUpdate` | `bool` | `true` |  |  | requires `update.self` |  |
| General | `UpdateChannel` | `UpdateChannel` | `UpdateChannel.Release` |  |  | requires `update.self` |  |
| General | `CheckPreReleaseUpdates` | `bool` | `false` |  |  |  | temporary backward compatibility: read only by the 16.0.2 migration |
| Theme | `ThemeOptions` | `ApplicationThemeOptions` | `new ApplicationThemeOptions()` |  |  |  |  |
| Paths | `UseCustomScreenshotsPath` | `bool` | `false` |  |  |  |  |
| Paths | `CustomScreenshotsPath` | `string` | `""` |  | path |  |  |
| Paths | `SaveImageSubFolderPattern` | `string` | `"%y-%mo"` |  |  |  |  |
| Paths | `SaveImageSubFolderPatternWindow` | `string` | `""` |  |  |  |  |
| Settings | `AutoCleanupBackupFiles` | `bool` | `false` |  |  |  |  |
| Settings | `AutoCleanupLogFiles` | `bool` | `false` |  |  |  |  |
| Settings | `CleanupKeepFileCount` | `int` | `10` |  |  |  |  |
| Main window | `ShowThumbnailTitle` | `bool` | `true` |  |  |  |  |
| Main window | `ThumbnailTitleLocation` | `ThumbnailTitleLocation` | `ThumbnailTitleLocation.Top` |  |  |  |  |
| Main window | `ThumbnailSize` | `Size` | `new Size(200, 150)` |  |  |  |  |
| Main window | `ThumbnailClickAction` | `ThumbnailViewClickAction` | `ThumbnailViewClickAction.Default` |  |  |  |  |
| Main window | `HiddenTools` | `List<string>` | `new List<string>()` |  |  |  |  |
| Clipboard formats | `ClipboardContentFormats` | `List<ClipboardFormat>` | `new List<ClipboardFormat>()` |  |  |  |  |
| Upload | `UploadLimit` | `int` | `0` |  |  |  |  |
| Upload | `BufferSizePower` | `int` | `5` |  |  |  |  |
| Upload | `MaxUploadFailRetry` | `int` | `1` |  |  |  |  |
| History | `HistorySaveTasks` | `bool` | `true` |  |  |  |  |
| History | `HistoryCheckURL` | `bool` | `false` |  |  |  |  |
| History | `RecentTasks` | `RecentTask[]` | `null` |  |  |  |  |
| History | `RecentTasksSave` | `bool` | `false` |  |  |  |  |
| History | `RecentTasksMaxCount` | `int` | `10` |  |  |  |  |
| History | `RecentTasksShowInMainWindow` | `bool` | `true` |  |  |  |  |
| History | `RecentTasksShowInTrayMenu` | `bool` | `true` |  |  | requires `tray` |  |
| History | `RecentTasksTrayMenuMostRecentFirst` | `bool` | `false` |  |  | requires `tray` |  |
| History | `HistorySettings` | `HistorySettings` | `new HistorySettings()` |  |  |  |  |
| History | `ImageHistorySettings` | `ImageHistorySettings` | `new ImageHistorySettings()` |  |  |  |  |
| Print | `DontShowPrintSettingsDialog` | `bool` | `false` |  |  | requires `print` |  |
| Print | `PrintSettings` | `PrintSettings` | `new PrintSettings()` |  |  |  |  |
| Proxy | `ProxySettings` | `ProxyInfo` | `new ProxyInfo()` |  |  |  |  |
| Advanced | `BinaryUnits` | `bool` | `false` (attr, applied in ctor) |  |  |  | Calculate and show file sizes in binary units (KiB, MiB etc.) |
| Advanced | `ShowMostRecentTaskFirst` | `bool` | `false` (attr, applied in ctor) |  |  |  | Show most recent task first in main window. |
| Advanced | `WorkflowsOnlyShowEdited` | `bool` | `false` (attr, applied in ctor) |  |  |  | Show only customized tasks in main window workflows. |
| Advanced | `TrayAutoExpandCaptureMenu` | `bool` | `false` (attr, applied in ctor) |  |  | requires `tray` | Automatically expand capture menu when you open the tray menu. |
| Advanced | `BrowserPath` | `string` | `""` (attr, applied in ctor) |  | path |  | URLs will open using this path instead of default browser. Example path: chrome.exe |
| Advanced | `SaveSettingsAfterTaskCompleted` | `bool` | `false` (attr, applied in ctor) |  |  |  | Save settings after task completed but only if there are no other active tasks. |
| Advanced | `DevMode` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
| Advanced | `DisableHotkeys` | `bool` | `false` (attr, applied in ctor) |  |  |  | Disables hotkeys. |
| Advanced | `DisableHotkeysOnFullscreen` | `bool` | `false` (attr, applied in ctor) |  |  | requires `fullscreen-detect` | If active window is fullscreen then hotkeys won't be executed. |
| Advanced | `HotkeyRepeatLimit` | `int` | `500` (attr, applied in ctor) |  |  |  | setter clamps to ≥ 200; a smaller stored value loads as 200; If you hold hotkeys then it will only trigger every this milliseconds. |
| Advanced | `ShowClipboardContentViewer` | `bool` | `true` (attr, applied in ctor) |  |  |  | Show clipboard content viewer when using clipboard upload in main window. |
| Advanced | `DefaultClipboardCopyImageFillBackground` | `bool` | `true` (attr, applied in ctor) |  |  | Windows clipboard behaviour; inert elsewhere | Because default .NET image copying not supports alpha channel, background of image will be black. This option will fill background white. |
| Advanced | `UseAlternativeClipboardCopyImage` | `bool` | `false` (attr, applied in ctor) |  |  | requires `clipboard.alt-format` (Windows only) | Default .NET method can't copy image with alpha channel to clipboard. When this setting is true, ShareX copies \"PNG\" and 32 bit \"DIB\" to clipboard in order to retain image transparency. |
| Advanced | `UseAlternativeClipboardGetImage` | `bool` | `false` (attr, applied in ctor) |  |  | requires `clipboard.alt-format` (Windows only) | Default .NET method can't get image with alpha channel from clipboard. When this setting is true, ShareX checks if clipboard contains \"PNG\" or 32 bit \"DIB\" in order to retain image transparency. |
| Advanced | `RotateImageByExifOrientationData` | `bool` | `true` (attr, applied in ctor) |  |  |  | If JPEG exif contains orientation data then rotate image accordingly. |
| Advanced | `PNGStripColorSpaceInformation` | `bool` | `false` (attr, applied in ctor) |  |  |  | Strip color space information chunks from PNG image. |
| Advanced | `DisableUpload` | `bool` | `false` (attr, applied in ctor) |  |  |  | Can be used to disable uploading application wide. |
| Advanced | `URLEncodeIgnoreEmoji` | `bool` | `true` (attr, applied in ctor) |  |  |  | Ignore emojis while URL encoding upload results. |
| Advanced | `ShowMultiUploadWarning` | `bool` | `true` (attr, applied in ctor) |  |  |  | Show more than 10 files upload warning. |
| Advanced | `ShowLargeFileSizeWarning` | `int` | `100` (attr, applied in ctor) |  |  |  | Large file size defined in MB. ShareX will warn before uploading large files. 0 disables this feature. |
| Advanced | `UseMachineSpecificUploadersConfig` | `bool` | `false` (attr, applied in ctor) |  |  | desktop only | When enabled ShareX stores Uploaders configuration files per machine, e.g. UploadersConfig-MYPC.json. |
| Advanced | `CustomUploadersConfigPath` | `string` | `null` |  | path | desktop only | Custom uploaders configuration path. If you have already configured this setting in another device and you are attempting to use the same location, then backup the file before configuring this setting and restore after exiting ShareX. |
| Advanced | `CustomHotkeysConfigPath` | `string` | `null` |  | path | desktop only | Custom hotkeys configuration path. If you have already configured this setting in another device and you are attempting to use the same location, then backup the file before configuring this setting and restore after exiting ShareX. |
| Advanced | `CustomScreenshotsPath2` | `string` | `null` |  |  |  | Custom screenshot path (secondary location). If custom screenshot path is temporarily unavailable (e.g. network share), ShareX will use this location (recommended to be a local path). |
| Advanced | `DropSize` | `int` | `150` (attr, applied in ctor) |  |  |  | Size of drop window. |
| Advanced | `DropOffset` | `int` | `5` (attr, applied in ctor) |  |  |  | Position offset of drop window. |
| Advanced | `DropAlignment` | `ImageContentAlignment` | `ImageContentAlignment.BottomRight` (attr, applied in ctor) |  |  |  | Where drop window will open. |
| Advanced | `DropOpacity` | `int` | `100` (attr, applied in ctor) |  |  |  | Opacity of drop window. |
| Advanced | `DropHoverOpacity` | `int` | `255` (attr, applied in ctor) |  |  |  | When you drag file to drop window then opacity will change to this. |
| AutoCapture Form | `AutoCaptureRegion` | `Rectangle` | `Rectangle.Empty` |  |  |  |  |
| AutoCapture Form | `AutoCaptureRepeatTime` | `decimal` | `60` |  |  |  |  |
| AutoCapture Form | `AutoCaptureMinimizeToTray` | `bool` | `true` |  |  |  |  |
| AutoCapture Form | `AutoCaptureWaitUpload` | `bool` | `true` |  |  |  |  |
| ScreenRecord Form | `ScreenRecordRegion` | `Rectangle` | `Rectangle.Empty` |  |  |  |  |
| Actions toolbar | `ActionsToolbarList` | `List<HotkeyType>` | `new List<HotkeyType>() { HotkeyType.RectangleRegion, HotkeyType.PrintScreen, HotkeyType.ScreenRecorder, HotkeyType.None, HotkeyType.FileUpload, HotkeyType.ClipboardUploadWithContentViewer }` |  |  | desktop only |  |
| Actions toolbar | `ActionsToolbarRunAtStartup` | `bool` | `false` |  |  | desktop only |  |
| Actions toolbar | `ActionsToolbarPosition` | `Point` | `Point.Empty` |  |  |  |  |
| Studio | `StudioHudPosition` | `Point` | `Point.Empty` |  |  |  | **Rebuild addition** (not in the original, X19): the middle of the upper edge of the Studio pill. |
| Studio | `StudioHideHud` | `bool` | `true` |  |  |  | **Rebuild addition** (not in the original, X19): leaves the Studio pill and the floating camera picture out of the recording, where the system can do that. |
| Studio | `StudioWebcamPreview` | `bool` | `true` |  |  |  | **Rebuild addition** (not in the original, X19): shows the floating camera picture while the camera is on. |
| Studio | `StudioWebcamPreviewShape` | `string` | `"circle"` |  |  |  | **Rebuild addition** (not in the original, X19): outline of the floating camera picture: `circle`, `squircle` or `rectangle`. |
| Studio | `StudioWebcamPreviewDocked` | `bool` | `true` |  |  |  | **Rebuild addition** (not in the original, X19): keeps the floating camera picture above the Studio pill. |
| Studio | `StudioWebcamPreviewPosition` | `Point` | `Point.Empty` |  |  |  | **Rebuild addition** (not in the original, X19): the upper left corner of the floating camera picture when it is not docked. |
| Studio | `StudioAutoZoom` | `bool` | `false` |  |  |  | **Rebuild addition** (not in the original, X19): adds the suggested zooms when a new Studio recording opens. |
| Actions toolbar | `ActionsToolbarLockPosition` | `bool` | `false` |  |  | desktop only |  |
| Actions toolbar | `ActionsToolbarStayTopMost` | `bool` | `true` |  |  | desktop only |  |
| Color Picker Form | `RecentColors` | `List<Color>` | `new List<Color>()` |  |  |  |  |

**Not stored** (never written; do not emit): `FilePath` (non-public setter), `IsFirstTimeRun` (non-public setter), `IsUpgrade` (non-public setter), `BackupFolder` ([JsonIgnore]), `CreateBackup` ([JsonIgnore]), `CreateWeeklyBackup` ([JsonIgnore]), `SupportDPAPIEncryption` ([JsonIgnore])


### TaskSettings

Source: `$ORIG/ShareX/TaskSettings.cs` · reached via `ApplicationConfig.DefaultTaskSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Description` | `string` | `""` |  |  |  |  |
|  | `Job` | `HotkeyType` | `HotkeyType.None` |  |  |  |  |
|  | `UseDefaultAfterCaptureJob` | `bool` | `true` |  |  |  |  |
|  | `AfterCaptureJob` | `AfterCaptureTasks` | `AfterCaptureTasks.CopyImageToClipboard \| AfterCaptureTasks.SaveImageToFile` |  |  |  |  |
|  | `UseDefaultAfterUploadJob` | `bool` | `true` |  |  |  |  |
|  | `AfterUploadJob` | `AfterUploadTasks` | `AfterUploadTasks.CopyURLToClipboard` |  |  |  |  |
|  | `UseDefaultDestinations` | `bool` | `true` |  |  |  |  |
|  | `ImageDestination` | `ImageDestination` | `ImageDestination.Imgur` |  |  |  |  |
|  | `ImageFileDestination` | `FileDestination` | `FileDestination.Dropbox` |  |  |  |  |
|  | `TextDestination` | `TextDestination` | `TextDestination.Pastebin` |  |  |  |  |
|  | `TextFileDestination` | `FileDestination` | `FileDestination.Dropbox` |  |  |  |  |
|  | `FileDestination` | `FileDestination` | `FileDestination.Dropbox` |  |  |  |  |
|  | `URLShortenerDestination` | `UrlShortenerType` | `UrlShortenerType.BITLY` |  |  |  |  |
|  | `URLSharingServiceDestination` | `URLSharingServices` | `URLSharingServices.Email` |  |  |  |  |
|  | `OverrideFTP` | `bool` | `false` |  |  |  |  |
|  | `FTPIndex` | `int` | `0` |  |  |  |  |
|  | `OverrideCustomUploader` | `bool` | `false` |  |  |  |  |
|  | `CustomUploaderIndex` | `int` | `0` |  |  |  |  |
|  | `OverrideScreenshotsFolder` | `bool` | `false` |  |  |  |  |
|  | `ScreenshotsFolder` | `string` | `""` |  | path |  |  |
|  | `UseDefaultGeneralSettings` | `bool` | `true` |  |  |  |  |
|  | `GeneralSettings` | `TaskSettingsGeneral` | `new TaskSettingsGeneral()` |  |  |  |  |
|  | `UseDefaultImageSettings` | `bool` | `true` |  |  |  |  |
|  | `ImageSettings` | `TaskSettingsImage` | `new TaskSettingsImage()` |  |  |  |  |
|  | `UseDefaultCaptureSettings` | `bool` | `true` |  |  |  |  |
|  | `CaptureSettings` | `TaskSettingsCapture` | `new TaskSettingsCapture()` |  |  |  |  |
|  | `UseDefaultUploadSettings` | `bool` | `true` |  |  |  |  |
|  | `UploadSettings` | `TaskSettingsUpload` | `new TaskSettingsUpload()` |  |  |  |  |
|  | `UseDefaultActions` | `bool` | `true` |  |  |  |  |
|  | `ExternalPrograms` | `List<ExternalProgram>` | `new List<ExternalProgram>()` |  |  | requires `actions.external-programs` |  |
|  | `UseDefaultToolsSettings` | `bool` | `true` |  |  |  |  |
|  | `ToolsSettings` | `TaskSettingsTools` | `new TaskSettingsTools()` |  |  |  |  |
|  | `UseDefaultAdvancedSettings` | `bool` | `true` |  |  |  |  |
|  | `AdvancedSettings` | `TaskSettingsAdvanced` | `new TaskSettingsAdvanced()` |  |  |  |  |
|  | `WatchFolderEnabled` | `bool` | `false` |  |  | requires `watch-folders` |  |
|  | `WatchFolderList` | `List<WatchFolderSettings>` | `new List<WatchFolderSettings>()` |  |  | requires `watch-folders` |  |

**Not stored** (never written; do not emit): `TaskSettingsReference` (non-public setter), `IsSafeTaskSettings` (expression-bodied), `ImageSettingsReference` (get-only), `CaptureSettingsReference` (get-only), `ToolsSettingsReference` (get-only), `IsUsingDefaultSettings` (get-only)


### TaskSettingsGeneral

Source: `$ORIG/ShareX/TaskSettings.cs` · reached via `TaskSettings.GeneralSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
| General / Notifications | `PlaySoundAfterCapture` | `bool` | `true` |  |  |  |  |
| General / Notifications | `PlaySoundAfterUpload` | `bool` | `true` |  |  |  |  |
| General / Notifications | `PlaySoundAfterAction` | `bool` | `true` |  |  |  |  |
| General / Notifications | `ShowToastNotificationAfterTaskCompleted` | `bool` | `true` |  |  |  |  |
| General / Notifications | `ToastWindowDuration` | `float` | `3f` |  |  |  |  |
| General / Notifications | `ToastWindowFadeDuration` | `float` | `1f` |  |  |  |  |
| General / Notifications | `ToastWindowPlacement` | `ImageContentAlignment` | `ImageContentAlignment.BottomRight` |  |  |  |  |
| General / Notifications | `ToastWindowSize` | `Size` | `new Size(400, 300)` |  |  |  |  |
| General / Notifications | `ToastWindowLeftClickAction` | `ToastClickAction` | `ToastClickAction.OpenUrl` |  |  |  |  |
| General / Notifications | `ToastWindowRightClickAction` | `ToastClickAction` | `ToastClickAction.CloseNotification` |  |  |  |  |
| General / Notifications | `ToastWindowMiddleClickAction` | `ToastClickAction` | `ToastClickAction.AnnotateImage` |  |  |  |  |
| General / Notifications | `ToastWindowButtonSize` | `int` | `40` |  |  |  |  |
| General / Notifications | `ToastWindowButtons` | `List<NotificationActionButton>` | `NotificationActionButton.CreateDefaultButtons()` |  |  |  |  |
| General / Notifications | `ToastWindowAutoHide` | `bool` | `true` |  |  |  |  |
| General / Notifications | `DisableNotificationsOnFullscreen` | `bool` | `false` |  |  | requires `fullscreen-detect` |  |
| General / Notifications | `UseCustomCaptureSound` | `bool` | `false` |  |  |  |  |
| General / Notifications | `CustomCaptureSoundPath` | `string` | `""` |  | path |  |  |
| General / Notifications | `UseCustomTaskCompletedSound` | `bool` | `false` |  |  |  |  |
| General / Notifications | `CustomTaskCompletedSoundPath` | `string` | `""` |  | path |  |  |
| General / Notifications | `UseCustomActionCompletedSound` | `bool` | `false` |  |  |  |  |
| General / Notifications | `CustomActionCompletedSoundPath` | `string` | `""` |  | path |  |  |
| General / Notifications | `UseCustomErrorSound` | `bool` | `false` |  |  |  |  |
| General / Notifications | `CustomErrorSoundPath` | `string` | `""` |  | path |  |  |

### NotificationActionButton

Source: `$ORIG/ShareX/Presentation/Notification/NotificationActionButton.cs` · reached via `TaskSettingsGeneral.ToastWindowButtons`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Action` | `ToastClickAction` | `ToastClickAction.CloseNotification` (0) |  |  |  |  |
|  | `Label` | `string?` | `null` |  |  |  |  |
|  | `Icon` | `string?` | `null` |  |  |  |  |
|  | `DismissNotification` | `bool` | `true` |  |  |  |  |

### TaskSettingsImage

Source: `$ORIG/ShareX/TaskSettings.cs` · reached via `TaskSettings.ImageSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
| Image / General | `ImageFormat` | `EImageFormat` | `EImageFormat.PNG` |  |  |  |  |
| Image / General | `ImagePNGBitDepth` | `PNGBitDepth` | `PNGBitDepth.Default` |  |  |  |  |
| Image / General | `ImageBMPBitDepth` | `BMPBitDepth` | `BMPBitDepth.Bit24` |  |  |  |  |
| Image / General | `ImagePNGCompressionLevel` | `int` | `1` |  |  |  |  |
| Image / General | `ImagePNGFilter` | `SKPngEncoderFilterFlags` | `SKPngEncoderFilterFlags.AllFilters` |  |  |  |  |
| Image / General | `ImageJPEGQuality` | `int` | `90` |  |  |  |  |
| Image / General | `ImageJPEGSubsampling` | `SKJpegEncoderDownsample` | `SKJpegEncoderDownsample.Downsample420` |  |  |  |  |
| Image / General | `ImageGIFQuality` | `GIFQuality` | `GIFQuality.Adaptive` |  |  |  |  |
| Image / General | `ImageAutoUseJPEG` | `bool` | `true` |  |  |  |  |
| Image / General | `ImageAutoUseJPEGSize` | `int` | `2048` |  |  |  |  |
| Image / General | `ImageAutoJPEGQuality` | `bool` | `false` |  |  |  |  |
| Image / General | `FileExistAction` | `FileExistAction` | `FileExistAction.Ask` |  |  |  |  |
| Image / Effects | `ImageEffectPresets` | `List<ImageEffectPreset>` | `new List<ImageEffectPreset>() { ImageEffectPreset.GetDefaultPreset() }` |  |  |  |  |
| Image / Effects | `SelectedImageEffectPreset` | `int` | `0` |  |  |  |  |
| Image / Effects | `ShowImageEffectsWindowAfterCapture` | `bool` | `false` |  |  |  |  |
| Image / Effects | `ImageEffectOnlyRegionCapture` | `bool` | `false` |  |  |  |  |
| Image / Effects | `UseRandomImageEffect` | `bool` | `false` |  |  |  |  |
| Image / Thumbnail | `ThumbnailWidth` | `int` | `200` |  |  |  |  |
| Image / Thumbnail | `ThumbnailHeight` | `int` | `0` |  |  |  |  |
| Image / Thumbnail | `ThumbnailName` | `string` | `"-thumbnail"` |  |  |  |  |
| Image / Thumbnail | `ThumbnailCheckSize` | `bool` | `false` |  |  |  |  |

### ImageEffectPreset

Source: `$ORIG/ShareX.ImageEffectsLib/ImageEffectPreset.cs` · reached via `TaskSettingsImage.ImageEffectPresets`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Name` | `string` | `""` |  |  |  |  |
|  | `Effects` | `List<ImageEffect>` | `new List<ImageEffect>()` |  |  |  |  |

### TaskSettingsCapture

Source: `$ORIG/ShareX/TaskSettings.cs` · reached via `TaskSettings.CaptureSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
| Capture / General | `ShowCursor` | `bool` | `true` |  |  |  |  |
| Capture / General | `ScreenshotDelay` | `decimal` | `0` |  |  |  |  |
| Capture / General | `CaptureTransparent` | `bool` | `false` |  |  | requires `capture.transparent-window` |  |
| Capture / General | `CaptureShadow` | `bool` | `true` |  |  | requires `capture.transparent-window` |  |
| Capture / General | `CaptureShadowOffset` | `int` | `100` |  |  | requires `capture.transparent-window` |  |
| Capture / General | `CaptureClientArea` | `bool` | `false` |  |  | requires `capture.window` |  |
| Capture / General | `CaptureAutoHideTaskbar` | `bool` | `false` |  |  | requires `taskbar.progress`-class Windows feature (`desktop.icons`/taskbar; Windows only) |  |
| Capture / General | `CaptureAutoHideDesktopIcons` | `bool` | `false` |  |  | requires `desktop.icons` (Windows only) |  |
| Capture / General | `HDRScreenshotColorCorrection` | `bool` | `false` |  |  | D11: hidden everywhere, value kept |  |
| Capture / General | `CaptureCustomRegion` | `Rectangle` | `new Rectangle(0, 0, 0, 0)` |  |  |  |  |
| Capture / General | `CaptureCustomWindow` | `string` | `""` |  |  |  |  |
| Capture / Region capture | `RegionCaptureOptions` | `RegionCaptureOptions` | `new RegionCaptureOptions()` |  |  |  |  |
| Capture / Screen recorder | `FFmpegOptions` | `FFmpegOptions` | `new FFmpegOptions()` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordUseNative` | `bool` | `true` |  |  | D11: read and ignored, hidden, value kept |  |
| Capture / Screen recorder | `ScreenRecordShowBar` | `bool` | `true` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordSystemAudio` | `bool` | `true` |  |  | requires `record.system-audio` |  |
| Capture / Screen recorder | `ScreenRecordSystemAudioDeviceId` | `string` | `""` |  | device | requires `record.system-audio` |  |
| Capture / Screen recorder | `ScreenRecordSystemAudioGain` | `float` | `1f` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordMicrophone` | `bool` | `false` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordMicrophoneDeviceId` | `string` | `""` |  | device |  |  |
| Capture / Screen recorder | `ScreenRecordMicrophoneGain` | `float` | `1f` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordCamera` | `bool` | `false` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordCameraDeviceId` | `string` | `""` |  | device |  |  |
| Capture / Screen recorder | `ScreenRecordCameraResolution` | `ShareX.ScreenRecordingLib.CameraCaptureResolution` | `ShareX.ScreenRecordingLib.CameraCaptureResolution.Size1280x720` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordCameraFPS` | `int` | `30` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordCameraPosition` | `ShareX.ScreenRecordingLib.CameraOverlayPosition` | `ShareX.ScreenRecordingLib.CameraOverlayPosition.BottomRight` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordCameraShape` | `ShareX.ScreenRecordingLib.CameraOverlayShape` | `ShareX.ScreenRecordingLib.CameraOverlayShape.Rectangle` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordCameraWidthPercent` | `int` | `20` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordCameraMargin` | `int` | `20` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordRequireHardwareEncoder` | `bool` | `true` |  |  | maps to `ffmpeg.encoder.*` per OS (flow 11 §7) |  |
| Capture / Screen recorder | `ScreenRecordVideoBitrate` | `int` | `10000` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordFPS` | `int` | `30` |  |  |  |  |
| Capture / Screen recorder | `GIFFPS` | `int` | `15` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordShowCursor` | `bool` | `true` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordMouseHighlighter` | `bool` | `false` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordShowTimer` | `bool` | `true` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordShowButtonLabels` | `bool` | `false` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordStartDelayEnabled` | `bool` | `false` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordStartDelay` | `float` | `3f` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordFixedDuration` | `bool` | `false` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordDuration` | `float` | `3f` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordTwoPassEncoding` | `bool` | `false` |  |  |  |  |
| Capture / Screen recorder | `ScreenRecordAskConfirmationOnAbort` | `bool` | `false` |  |  |  |  |
| Capture / Scrolling capture | `ScrollingCaptureOptions` | `ScrollingCaptureOptions` | `new ScrollingCaptureOptions()` |  |  |  |  |
| Capture / OCR | `OCROptions` | `OCROptions` | `new OCROptions()` |  |  |  |  |

### RegionCaptureOptions

Source: `$ORIG/ShareX.ScreenCaptureLib/RegionCaptureOptions.cs` · reached via `TaskSettingsCapture.RegionCaptureOptions`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `QuickCapture` | `bool` | `true` |  |  |  |  |
|  | `DetectWindows` | `bool` | `true` |  |  |  |  |
|  | `DetectControls` | `bool` | `true` |  |  |  |  |
|  | `ActiveMonitorMode` | `bool` | `false` |  |  |  |  |
|  | `BackgroundDimStrength` | `int` | `20` |  |  |  |  |
|  | `RegionCaptureActionRightClick` | `RegionCaptureAction` | `RegionCaptureAction.RemoveShapeCancelCapture` |  |  |  |  |
|  | `RegionCaptureActionMiddleClick` | `RegionCaptureAction` | `RegionCaptureAction.SwapToolType` |  |  |  |  |
|  | `RegionCaptureActionX1Click` | `RegionCaptureAction` | `RegionCaptureAction.CaptureFullscreen` |  |  |  |  |
|  | `RegionCaptureActionX2Click` | `RegionCaptureAction` | `RegionCaptureAction.CaptureActiveMonitor` |  |  |  |  |
|  | `ShowInfo` | `bool` | `true` |  |  |  |  |
|  | `UseCustomInfoText` | `bool` | `false` |  |  |  |  |
|  | `CustomInfoText` | `string` | `"X: $x, Y: $y$nR: $r, G: $g, B: $b$nHex: $hex"` |  |  |  |  |
|  | `ShowMagnifier` | `bool` | `true` |  |  |  |  |
|  | `UseSquareMagnifier` | `bool` | `false` |  |  |  |  |
|  | `MagnifierSize` | `int` | `150` |  |  |  |  |
|  | `MagnifierPixelCount` | `int` | `15` |  |  |  |  |
|  | `ShowCenterCrosshair` | `bool` | `true` |  |  |  |  |
|  | `ShowScreenCrosshair` | `bool` | `false` |  |  |  |  |

### FFmpegOptions

Source: `$ORIG/ShareX.ScreenCaptureLib/ScreenRecording/FFmpegOptions.cs` · reached via `TaskSettingsCapture.FFmpegOptions`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `OverrideCLIPath` | `bool` | `false` |  |  |  |  |
|  | `CLIPath` | `string` | `""` |  | path |  |  |
|  | `VideoSource` | `string` | `FFmpegCaptureDevice.GDIGrab.Value` |  | device |  |  |
|  | `AudioSource` | `string` | `FFmpegCaptureDevice.None.Value` |  | device |  |  |
|  | `VideoCodec` | `FFmpegVideoCodec` | `FFmpegVideoCodec.libx264` |  |  |  |  |
|  | `AudioCodec` | `FFmpegAudioCodec` | `FFmpegAudioCodec.libvoaacenc` |  |  |  |  |
|  | `UserArgs` | `string` | `""` |  |  |  |  |
|  | `UseCustomCommands` | `bool` | `false` |  |  |  |  |
|  | `CustomCommands` | `string` | `""` |  |  |  |  |
|  | `x264_Preset` | `FFmpegPreset` | `FFmpegPreset.ultrafast` |  |  |  |  |
|  | `x264_CRF` | `int` | `28` |  |  |  |  |
|  | `x264_Use_Bitrate` | `bool` | `false` |  |  |  |  |
|  | `x264_Bitrate` | `int` | `3000` |  |  |  |  |
|  | `VPx_Bitrate` | `int` | `3000` |  |  |  |  |
|  | `XviD_QScale` | `int` | `10` |  |  |  |  |
|  | `NVENC_Preset` | `FFmpegNVENCPreset` | `FFmpegNVENCPreset.p4` |  |  | requires `ffmpeg.encoder.nvenc` |  |
|  | `NVENC_Tune` | `FFmpegNVENCTune` | `FFmpegNVENCTune.ll` |  |  | requires `ffmpeg.encoder.nvenc` |  |
|  | `NVENC_Bitrate` | `int` | `3000` |  |  | requires `ffmpeg.encoder.nvenc` |  |
|  | `GIFStatsMode` | `FFmpegPaletteGenStatsMode` | `FFmpegPaletteGenStatsMode.full` |  |  |  |  |
|  | `GIFDither` | `FFmpegPaletteUseDither` | `FFmpegPaletteUseDither.sierra2_4a` |  |  |  |  |
|  | `GIFBayerScale` | `int` | `2` |  |  |  |  |
|  | `AMF_Usage` | `FFmpegAMFUsage` | `FFmpegAMFUsage.lowlatency` |  |  | requires `ffmpeg.encoder.amf` |  |
|  | `AMF_Quality` | `FFmpegAMFQuality` | `FFmpegAMFQuality.speed` |  |  | requires `ffmpeg.encoder.amf` |  |
|  | `AMF_Bitrate` | `int` | `3000` |  |  | requires `ffmpeg.encoder.amf` |  |
|  | `QSV_Preset` | `FFmpegQSVPreset` | `FFmpegQSVPreset.fast` |  |  | requires `ffmpeg.encoder.qsv` |  |
|  | `QSV_Bitrate` | `int` | `3000` |  |  | requires `ffmpeg.encoder.qsv` |  |
|  | `AAC_Bitrate` | `int` | `128` |  |  |  |  |
|  | `Opus_Bitrate` | `int` | `128` |  |  |  |  |
|  | `Vorbis_QScale` | `int` | `3` |  |  |  |  |
|  | `MP3_QScale` | `int` | `4` |  |  |  |  |

**Not stored** (never written; do not emit): `FFmpegPath` (get-only), `Extension` (get-only), `IsSourceSelected` (expression-bodied), `IsVideoSourceSelected` (expression-bodied), `IsAudioSourceSelected` (expression-bodied), `IsAnimatedImage` (expression-bodied), `IsEvenSizeRequired` (expression-bodied)


### ScrollingCaptureOptions

Source: `$ORIG/ShareX.ScreenCaptureLib/ScrollingCaptureOptions.cs` · reached via `TaskSettingsCapture.ScrollingCaptureOptions`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `StartDelay` | `int` | `300` |  |  |  |  |
|  | `AutoScrollTop` | `bool` | `false` |  |  |  |  |
|  | `ScrollDelay` | `int` | `300` |  |  |  |  |
|  | `ScrollMethod` | `ScrollMethod` | `ScrollMethod.MouseWheel` |  |  |  |  |
|  | `ScrollAmount` | `int` | `2` |  |  |  |  |
|  | `AutoIgnoreBottomEdge` | `bool` | `true` |  |  |  |  |
|  | `AutoUpload` | `bool` | `false` |  |  |  |  |
|  | `ShowRegion` | `bool` | `true` |  |  |  |  |

### OCROptions

Source: `$ORIG/ShareX.Tools/Tools/OCR/OCROptions.cs` · reached via `TaskSettingsCapture.OCROptions`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Language` | `string` | `"en"` |  |  |  |  |
|  | `ScaleFactor` | `float` | `2f` |  |  |  |  |
|  | `SingleLine` | `bool` | `false` |  |  |  |  |
|  | `Silent` | `bool` | `false` |  |  |  |  |
|  | `AutoCopy` | `bool` | `false` |  |  |  |  |
|  | `ServiceLinks` | `List<OCRServiceLinkOption>` | `DefaultServiceLinks` |  |  |  |  |
|  | `CloseWindowAfterOpeningServiceLink` | `bool` | `false` |  |  |  |  |
|  | `SelectedServiceLink` | `int` | `0` |  |  |  |  |

### OCRServiceLinkOption

Source: `$ORIG/ShareX.Tools/Tools/OCR/OCRViewModel.cs` · reached via `OCROptions.ServiceLinks`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Name` | `string` | `null` |  |  |  |  |
|  | `Url` | `string` | `null` |  |  |  |  |

### TaskSettingsUpload

Source: `$ORIG/ShareX/TaskSettings.cs` · reached via `TaskSettings.UploadSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
| Upload / File naming | `UseCustomTimeZone` | `bool` | `false` |  |  |  |  |
| Upload / File naming | `CustomTimeZone` | `TimeZoneInfo` | `TimeZoneInfo.Utc` |  |  |  |  |
| Upload / File naming | `NameFormatPattern` | `string` | `"%ra{10}"` |  |  |  |  |
| Upload / File naming | `NameFormatPatternActiveWindow` | `string` | `"%pn_%ra{10}"` |  |  |  |  |
| Upload / File naming | `FileUploadUseNamePattern` | `bool` | `false` |  |  |  |  |
| Upload / File naming | `FileUploadReplaceProblematicCharacters` | `bool` | `false` |  |  |  |  |
| Upload / File naming | `URLRegexReplace` | `bool` | `false` |  |  |  |  |
| Upload / File naming | `URLRegexReplacePattern` | `string` | `"^https?://(.+)$"` |  |  |  |  |
| Upload / File naming | `URLRegexReplaceReplacement` | `string` | `"https://$1"` |  |  |  |  |
| Upload / Clipboard upload | `ClipboardUploadURLContents` | `bool` | `false` |  |  |  |  |
| Upload / Clipboard upload | `ClipboardUploadShortenURL` | `bool` | `false` |  |  |  |  |
| Upload / Clipboard upload | `ClipboardUploadShareURL` | `bool` | `false` |  |  |  |  |
| Upload / Clipboard upload | `ClipboardUploadAutoIndexFolder` | `bool` | `false` |  |  |  |  |
| Upload / Uploader filters | `UploaderFilters` | `List<UploaderFilter>` | `new List<UploaderFilter>()` |  |  |  |  |

### UploaderFilter

Source: `$ORIG/ShareX.UploadersLib/UploaderFilter.cs` · reached via `TaskSettingsUpload.UploaderFilters`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Uploader` | `string` | `null` |  |  |  |  |
|  | `Extensions` | `List<string>` | `new List<string>()` |  |  |  |  |

### ExternalProgram

Source: `$ORIG/ShareX.HelpersLib/ExternalProgram.cs` · reached via `TaskSettings.ExternalPrograms`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `IsActive` | `bool` | `false` |  |  |  |  |
|  | `Name` | `string` | `null` |  |  |  |  |
|  | `Path` | `string` | `null` |  | path |  |  |
|  | `Args` | `string` | `'"' + CodeMenuEntryActions.input.ToPrefixString() + '"'` (ctor) |  |  |  |  |
|  | `OutputExtension` | `string` | `null` |  |  |  |  |
|  | `Extensions` | `string` | `null` |  |  |  |  |
|  | `HiddenWindow` | `bool` | `false` |  |  |  |  |
|  | `DeleteInputFile` | `bool` | `false` |  |  |  |  |

### TaskSettingsTools

Source: `$ORIG/ShareX/TaskSettings.cs` · reached via `TaskSettings.ToolsSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `ColorPickerOptions` | `ColorPickerOptions` | `new ColorPickerOptions()` |  |  |  |  |
|  | `ScreenColorPickerOptions` | `ScreenColorPickerOptions` | `new ScreenColorPickerOptions()` |  |  |  |  |
|  | `PinToScreenOptions` | `PinToScreenOptions` | `new PinToScreenOptions()` |  |  |  |  |
|  | `MouseHighlighterOptions` | `MouseHighlighterOptions` | `new MouseHighlighterOptions()` |  |  |  |  |
|  | `IndexerSettings` | `IndexerSettings` | `new IndexerSettings()` |  |  |  |  |
|  | `ImageCombinerOptions` | `ImageCombinerOptions` | `new ImageCombinerOptions()` |  |  |  |  |
|  | `VideoConverterOptions` | `VideoConverterOptions` | `new VideoConverterOptions()` |  |  |  |  |
|  | `VideoThumbnailOptions` | `VideoThumbnailOptions` | `new VideoThumbnailOptions()` |  |  |  |  |
|  | `BorderlessWindowSettings` | `BorderlessWindowSettings` | `new BorderlessWindowSettings()` |  |  |  |  |
|  | `AIOptions` | `AIOptions` | `new AIOptions()` |  |  |  |  |
|  | `ImageEditorOptions` | `ImageEditorOptions` | `new ImageEditorOptions()` |  |  |  |  |
|  | `BackgroundRemoverOptions` | `BackgroundRemoverOptions` | `new BackgroundRemoverOptions()` |  |  |  |  |

### ColorPickerOptions

Source: `$ORIG/ShareX.HelpersLib/ColorPickerOptions.cs` · reached via `TaskSettingsTools.ColorPickerOptions`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `RecentColorsSelected` | `bool` | `true` |  |  |  |  |

### ScreenColorPickerOptions

Source: `$ORIG/ShareX.Avalonia/Windows/ScreenColorPickerOptions.cs` · reached via `TaskSettingsTools.ScreenColorPickerOptions`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Format` | `string` | `"$HEX"` |  |  |  |  |
|  | `FormatCtrl` | `string` | `"$r255, $g255, $b255"` |  |  |  |  |
|  | `InfoText` | `string` | `"#$HEX"` |  |  |  |  |
|  | `ShowMagnifier` | `bool` | `true` |  |  |  |  |

### PinToScreenOptions

Source: `$ORIG/ShareX.Tools/Tools/PinToScreen/PinToScreenContracts.cs` · reached via `TaskSettingsTools.PinToScreenOptions`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `InitialScale` | `int` | `100` |  |  |  |  |
|  | `ScaleStep` | `int` | `10` |  |  |  |  |
|  | `HighQualityScale` | `bool` | `true` |  |  |  |  |
|  | `InitialOpacity` | `int` | `100` |  |  |  |  |
|  | `OpacityStep` | `int` | `10` |  |  |  |  |
|  | `Placement` | `ImageContentAlignment` | `ImageContentAlignment.BottomRight` |  |  |  |  |
|  | `PlacementOffset` | `int` | `10` |  |  |  |  |
|  | `TopMost` | `bool` | `true` |  |  |  |  |
|  | `KeepCenterLocation` | `bool` | `true` |  |  |  |  |
|  | `BackgroundColor` | `Color` | `Color.White` |  |  |  |  |
|  | `Shadow` | `bool` | `true` |  |  |  |  |
|  | `Border` | `bool` | `true` |  |  |  |  |
|  | `BorderSize` | `int` | `2` |  |  |  |  |
|  | `BorderColor` | `Color` | `Color.CornflowerBlue` |  |  |  |  |
|  | `MinimizeSize` | `Size` | `new(100, 100)` |  |  |  |  |

### MouseHighlighterOptions

Source: `$ORIG/ShareX.Tools/Tools/MouseHighlighter/MouseHighlighterOptions.cs` · reached via `TaskSettingsTools.MouseHighlighterOptions`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `AutoActivate` | `bool` | `false` |  |  |  |  |
|  | `Mode` | `MouseHighlightMode` | `MouseHighlightMode.Ripple` |  |  |  |  |
|  | `HighlightPrimaryClicks` | `bool` | `true` |  |  |  |  |
|  | `PrimaryColor` | `Color` | `Color.FromArgb(166, 54, 169, 225)` |  |  |  |  |
|  | `ShowPrimaryReleaseCrosshairs` | `bool` | `false` |  |  |  |  |
|  | `HighlightSecondaryClicks` | `bool` | `true` |  |  |  |  |
|  | `SecondaryColor` | `Color` | `Color.FromArgb(166, 89, 184, 106)` |  |  |  |  |
|  | `ShowSecondaryReleaseCrosshairs` | `bool` | `false` |  |  |  |  |
|  | `HighlightMiddleClicks` | `bool` | `true` |  |  |  |  |
|  | `MiddleColor` | `Color` | `Color.FromArgb(166, 242, 193, 78)` |  |  |  |  |
|  | `ShowMiddleReleaseCrosshairs` | `bool` | `false` |  |  |  |  |
|  | `AlwaysColor` | `Color` | `Color.Transparent` |  |  |  |  |
|  | `Radius` | `int` | `20` |  |  |  |  |
|  | `FadeDelay` | `int` | `500` |  |  |  |  |
|  | `FadeDuration` | `int` | `250` |  |  |  |  |
|  | `RippleSize` | `int` | `60` |  |  |  |  |
|  | `RippleIntensity` | `double` | `0.7` |  |  |  |  |
|  | `RippleDuration` | `int` | `500` |  |  |  |  |
|  | `FollowCursorWhileHeld` | `bool` | `true` |  |  |  |  |

### IndexerSettings

Source: `$ORIG/ShareX.Tools/Tools/DirectoryIndexer/IndexerSettings.cs` · reached via `TaskSettingsTools.IndexerSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Output` | `IndexerOutput` | `IndexerOutput.Html` (attr, applied in ctor) |  |  |  | Indexer output type. |
|  | `SkipHiddenFolders` | `bool` | `true` (attr, applied in ctor) |  |  |  | Don't index hidden folders. |
|  | `SkipHiddenFiles` | `bool` | `true` (attr, applied in ctor) |  |  |  | Don't index hidden files. |
|  | `SkipFiles` | `bool` | `false` (attr, applied in ctor) |  |  |  | Index only folders and skip files. |
|  | `MaxDepthLevel` | `int` | `0` (attr, applied in ctor) |  |  |  | Maximum folder depth level for indexing. 0 means unlimited. |
|  | `ShowSizeInfo` | `bool` | `true` (attr, applied in ctor) |  |  |  | Write folder and file size. |
|  | `AddFooter` | `bool` | `true` (attr, applied in ctor) |  |  |  | Add footer information to show application and generated time. |
|  | `IndentationText` | `string` | `"\|___"` (attr, applied in ctor) |  |  |  | Padding text to show indentation in the folder hierarchy. |
|  | `AddEmptyLineAfterFolders` | `bool` | `false` (attr, applied in ctor) |  |  |  | Adds empty line after folders. |
|  | `UseCustomCSSFile` | `bool` | `false` (attr, applied in ctor) |  |  |  | Use custom Cascading Style Sheet file. |
|  | `DisplayPath` | `bool` | `false` (attr, applied in ctor) |  |  |  | Display the path for each subfolder. |
|  | `DisplayPathLimited` | `bool` | `false` (attr, applied in ctor) |  |  |  | Limit the display path to the selected root folder. Must have DisplayPath enabled. |
|  | `CustomCSSFilePath` | `string` | `""` (attr, applied in ctor) |  | path |  | Custom Cascading Style Sheet file path. |
|  | `UseAttribute` | `bool` | `true` (attr, applied in ctor) |  |  |  | Folder/File information (name, size etc.) will be written as attribute. |
|  | `CreateParseableJson` | `bool` | `true` (attr, applied in ctor) |  |  |  | Creates parseable but longer json output. |

**Not stored** (never written; do not emit): `BinaryUnits` ([JsonIgnore])


### ImageCombinerOptions

Source: `$ORIG/ShareX.Tools/Tools/ImageCombiner/ImageCombinerOptions.cs` · reached via `TaskSettingsTools.ImageCombinerOptions`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Orientation` | `ImageCombinerOrientation` | `ImageCombinerOrientation.Vertical` |  |  |  |  |
|  | `Alignment` | `ImageCombinerAlignment` | `ImageCombinerAlignment.LeftOrTop` |  |  |  |  |
|  | `Space` | `int` | `0` |  |  |  |  |
|  | `WrapAfter` | `int` | `0` |  |  |  |  |
|  | `AutoFillBackground` | `bool` | `true` |  |  |  |  |

### VideoConverterOptions

Source: `$ORIG/ShareX.Tools/Tools/VideoConverter/VideoConverterOptions.cs` · reached via `TaskSettingsTools.VideoConverterOptions`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `InputFilePath` | `string` | `null` |  | path |  |  |
|  | `OutputFolderPath` | `string` | `null` |  | path |  |  |
|  | `OutputFileName` | `string` | `null` |  |  |  |  |
|  | `VideoCodec` | `ConverterVideoCodecs` | `ConverterVideoCodecs.x264` |  |  |  |  |
|  | `VideoQuality` | `int` | `23` |  |  |  |  |
|  | `VideoQualityUseBitrate` | `bool` | `false` |  |  |  |  |
|  | `VideoQualityBitrate` | `int` | `3000` |  |  |  |  |
|  | `UseCustomArguments` | `bool` | `false` |  |  |  |  |
|  | `CustomArguments` | `string` | `""` |  |  |  |  |
|  | `AutoOpenFolder` | `bool` | `true` |  |  |  |  |

**Not stored** (never written; do not emit): `OutputFilePath` (get-only), `IsInputFileAnimationOnly` (get-only), `Arguments` (get-only)


### VideoThumbnailOptions

Source: `$ORIG/ShareX.Tools/Tools/VideoThumbnailer/VideoThumbnailOptions.cs` · reached via `TaskSettingsTools.VideoThumbnailOptions`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `OutputLocation` | `ThumbnailLocationType` | `ThumbnailLocationType.DefaultFolder` (attr, applied in ctor) |  |  |  | Create thumbnails in default screenshot folder, same folder as the media file or in a custom folder. |
|  | `CustomOutputDirectory` | `string` | `""` (attr, applied in ctor) |  | path |  | Output folder where thumbnails will get saved. |
|  | `ImageFormat` | `EImageFormat` | `EImageFormat.PNG` (attr, applied in ctor) |  |  |  | Thumbnail image format to save. |
|  | `ThumbnailCount` | `int` | `9` (attr, applied in ctor) |  |  |  | Total number of thumbnails to take. |
|  | `FilenameSuffix` | `string` | `"_Thumbnail"` (attr, applied in ctor) |  |  |  | Suffix to append to the thumbnail filename. |
|  | `RandomFrame` | `bool` | `false` (attr, applied in ctor) |  |  |  | Choose random frame each time a media file is processed. |
|  | `UploadThumbnails` | `bool` | `true` (attr, applied in ctor) |  |  |  | Upload thumbnails. |
|  | `KeepScreenshots` | `bool` | `false` (attr, applied in ctor) |  |  |  | After combine thumbnails keep single image files. |
|  | `OpenDirectory` | `bool` | `false` (attr, applied in ctor) |  |  |  | After all thumbnails taken open output directory automatically. |
|  | `MaxThumbnailWidth` | `int` | `512` (attr, applied in ctor) |  |  |  | Maximum thumbnail width size, 0 means don't resize. |
|  | `CombineScreenshots` | `bool` | `true` (attr, applied in ctor) |  |  |  | Combine all thumbnails to one large thumbnail. |
|  | `Padding` | `int` | `10` (attr, applied in ctor) |  |  |  | Space between border and content as pixel. |
|  | `Spacing` | `int` | `10` (attr, applied in ctor) |  |  |  | Space between thumbnails as pixel. |
|  | `ColumnCount` | `int` | `3` (attr, applied in ctor) |  |  |  | Number of thumbnails per row. |
|  | `AddVideoInfo` | `bool` | `true` (attr, applied in ctor) |  |  |  | Add video information to the combined thumbnail. |
|  | `AddTimestamp` | `bool` | `true` (attr, applied in ctor) |  |  |  | Add timestamp of thumbnail at corner of image. |
|  | `DrawShadow` | `bool` | `true` (attr, applied in ctor) |  |  |  | Draw rectangle shadow behind thumbnails. |
|  | `DrawBorder` | `bool` | `true` (attr, applied in ctor) |  |  |  | Draw border around thumbnails. |
|  | `DefaultOutputDirectory` | `string` | `null` |  | path |  | set at runtime by `TaskHelpers.cs:1248` |
|  | `LastVideoPath` | `string` | `null` |  | path |  |  |

### BorderlessWindowSettings

Source: `$ORIG/ShareX.Tools/Tools/BorderlessWindow/BorderlessWindowSettings.cs` · reached via `TaskSettingsTools.BorderlessWindowSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `RememberWindowTitle` | `bool` | `true` |  |  |  |  |
|  | `WindowTitle` | `string` | `string.Empty` |  |  |  |  |
|  | `AutoCloseWindow` | `bool` | `false` |  |  |  |  |
|  | `ExcludeTaskbarArea` | `bool` | `false` |  |  |  |  |

### AIOptions

Source: `$ORIG/ShareX.Tools/Tools/AnalyzeImage/AIOptions.cs` · reached via `TaskSettingsTools.AIOptions`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Provider` | `AIProvider` | `AIProvider.OpenAI` |  |  |  |  |
|  | `OpenAIAPIKey` | `string` | `null` | yes — `[JsonEncrypt]`, **plaintext** in the original |  |  |  |
|  | `OpenAIModel` | `string` | `"gpt-5-mini"` |  |  |  |  |
|  | `OpenAICustomURL` | `string` | `null` |  |  |  |  |
|  | `OpenAIReasoningEffort` | `string` | `"minimal"` |  |  |  |  |
|  | `OpenAIVerbosity` | `string` | `"medium"` |  |  |  |  |
|  | `GeminiAPIKey` | `string` | `null` | yes — `[JsonEncrypt]`, **plaintext** in the original |  |  |  |
|  | `GeminiModel` | `string` | `"gemini-1.5-flash-latest"` |  |  |  |  |
|  | `OpenRouterAPIKey` | `string` | `null` | yes — `[JsonEncrypt]`, **plaintext** in the original |  |  |  |
|  | `OpenRouterModel` | `string` | `"google/gemini-flash-1.5"` |  |  |  |  |
|  | `Input` | `string` | `Localization.Strings.AIOptions_What_is_in_this_image` |  |  |  |  |
|  | `AutoStartRegion` | `bool` | `true` |  |  |  |  |
|  | `AutoStartAnalyze` | `bool` | `true` |  |  |  |  |
|  | `AutoCopyResult` | `bool` | `false` |  |  |  |  |

**Not stored** (never written; do not emit): `HasAPIKey` (expression-bodied)


### ImageEditorOptions

Source: `$ORIG/ShareX.ImageEditor/Integration/ImageEditorOptions.cs` · reached via `TaskSettingsTools.ImageEditorOptions`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `LastUsedAnnotationTool` | `EditorTool` | `EditorTool.Rectangle` |  |  |  |  |
|  | `RememberWindowState` | `bool` | `true` |  |  |  |  |
|  | `IsWindowMaximized` | `bool` | `true` |  |  |  |  |
|  | `WindowWidth` | `double` | `1280` |  |  |  |  |
|  | `WindowHeight` | `double` | `720` |  |  |  |  |
|  | `ShowExitConfirmation` | `bool` | `true` |  |  |  |  |
|  | `ZoomToFitOnOpen` | `bool` | `false` |  |  |  |  |
|  | `QuickCrop` | `bool` | `true` |  |  |  |  |
|  | `AutoCloseEditorOnTask` | `bool` | `false` |  |  |  |  |
|  | `AutoCopyImageToClipboard` | `bool` | `false` |  |  |  |  |
|  | `ShowInsertImageDialog` | `bool` | `true` |  |  |  |  |
|  | `ShowNotifications` | `bool` | `true` |  |  |  |  |
|  | `ToolbarItems` | `List<ImageEditorToolbarItemOptions>` | `new List<ImageEditorToolbarItemOptions>()` |  |  |  |  |
|  | `BorderColorHex` | `string` | `ColorToHex(PrimaryColor)` |  |  |  |  |
|  | `FillColorHex` | `string` | `ColorToHex(Colors.Transparent)` |  |  |  |  |
|  | `Thickness` | `int` | `4` |  |  |  |  |
|  | `CornerRadius` | `int` | `4` |  |  |  |  |
|  | `Shadow` | `bool` | `false` |  |  |  |  |
|  | `ShadowColorHex` | `string` | `Annotation.DefaultShadowColorHex` |  |  |  |  |
|  | `ShadowBlurRadius` | `double` | `Annotation.DefaultShadowBlurRadius` |  |  |  |  |
|  | `ShadowOpacity` | `double` | `Annotation.DefaultShadowOpacity` |  |  |  |  |
|  | `ShadowOffsetX` | `double` | `Annotation.DefaultShadowOffsetX` |  |  |  |  |
|  | `ShadowOffsetY` | `double` | `Annotation.DefaultShadowOffsetY` |  |  |  |  |
|  | `BorderStyle` | `BorderStyle` | `BorderStyle.Solid` |  |  |  |  |
|  | `ArrowStyle` | `ArrowStyle` | `ArrowStyle.Classic` |  |  |  |  |
|  | `CursorType` | `CursorType` | `CursorType.Default` |  |  |  |  |
|  | `TextBorderColorHex` | `string` | `ColorToHex(PrimaryColor)` |  |  |  |  |
|  | `TextTextColorHex` | `string` | `ColorToHex(SecondaryColor)` |  |  |  |  |
|  | `TextFillColorHex` | `string` | `"#00000000"` |  |  |  | **Rebuild addition** (not in the original): background colour of the Text tool; transparent (the default) draws no background. |
|  | `TextThickness` | `int` | `8` |  |  |  |  |
|  | `TextFontSize` | `float` | `48` |  |  |  |  |
|  | `TextFontFamily` | `string` | `"Segoe UI"` |  | font |  |  |
|  | `TextHorizontalAlignment` | `TextHorizontalAlignment` | `TextHorizontalAlignment.Center` |  |  |  |  |
|  | `TextBold` | `bool` | `true` |  |  |  |  |
|  | `TextItalic` | `bool` | `false` |  |  |  |  |
|  | `TextUnderline` | `bool` | `false` |  |  |  | **Rebuild addition** (not in the original; the ShareX image editor web docs list underline as a Text option). |
|  | `SpeechBalloonBorderColorHex` | `string` | `ColorToHex(Colors.Transparent)` |  |  |  |  |
|  | `SpeechBalloonFillColorHex` | `string` | `ColorToHex(PrimaryColor)` |  |  |  |  |
|  | `SpeechBalloonTextColorHex` | `string` | `ColorToHex(SecondaryColor)` |  |  |  |  |
|  | `SpeechBalloonThickness` | `int` | `4` |  |  |  |  |
|  | `SpeechBalloonFontSize` | `float` | `48` |  |  |  |  |
|  | `SpeechBalloonFontFamily` | `string` | `"Segoe UI"` |  | font |  |  |
|  | `SpeechBalloonTextHorizontalAlignment` | `TextHorizontalAlignment` | `TextHorizontalAlignment.Center` |  |  |  |  |
|  | `SpeechBalloonTextBold` | `bool` | `true` |  |  |  |  |
|  | `SpeechBalloonTextItalic` | `bool` | `false` |  |  |  |  |
|  | `SpeechBalloonTextUnderline` | `bool` | `false` |  |  |  | **Rebuild addition** (not in the original), like `TextUnderline`. |
|  | `SpeechBalloonTail` | `bool` | `true` |  |  |  |  |
|  | `StepBorderColorHex` | `string` | `ColorToHex(Colors.Transparent)` |  |  |  |  |
|  | `StepFillColorHex` | `string` | `ColorToHex(PrimaryColor)` |  |  |  |  |
|  | `StepTextColorHex` | `string` | `ColorToHex(SecondaryColor)` |  |  |  |  |
|  | `StepThickness` | `int` | `4` |  |  |  |  |
|  | `StepFontSize` | `float` | `30` |  |  |  |  |
|  | `StepTextBold` | `bool` | `true` |  |  |  |  |
|  | `StepType` | `StepType` | `StepType.Numeric` |  |  |  |  |
|  | `StepTail` | `bool` | `true` |  |  |  |  |
|  | `HighlightFillColorHex` | `string` | `ColorToHex(Colors.Yellow)` |  |  |  |  |
|  | `BlurStrength` | `float` | `30` |  |  |  |  |
|  | `PixelateStrength` | `float` | `20` |  |  |  |  |
|  | `MagnifierStrength` | `float` | `2` |  |  |  |  |
|  | `MagnifierEllipse` | `bool` | `false` |  |  |  |  |
|  | `SpotlightStrength` | `float` | `30` |  |  |  |  |
|  | `SpotlightBlur` | `float` | `0` |  |  |  |  |
|  | `SpotlightEllipse` | `bool` | `false` |  |  |  |  |
|  | `BackgroundMargin` | `double` | `80` |  |  |  |  |
|  | `BackgroundPadding` | `double` | `40` |  |  |  |  |
|  | `BackgroundSmartPadding` | `bool` | `true` |  |  |  |  |
|  | `BackgroundRoundedCorner` | `double` | `20` |  |  |  |  |
|  | `BackgroundShadowRadius` | `double` | `30` |  |  |  |  |
|  | `BackgroundType` | `string` | `"Transparent"` |  |  | value Wallpaper requires `wallpaper.read` |  |
|  | `BackgroundGradientColor1Hex` | `string` | `ColorToHex(Color.FromArgb(255, 221, 36, 118))` |  |  |  |  |
|  | `BackgroundGradientColor2Hex` | `string` | `ColorToHex(Color.FromArgb(255, 255, 81, 47))` |  |  |  |  |
|  | `BackgroundColorHex` | `string` | `ColorToHex(Color.FromArgb(255, 34, 34, 34))` |  |  |  |  |
|  | `BackgroundImagePath` | `string` | `""` |  | path |  |  |
|  | `RecentImageFiles` | `List<string>` | `new List<string>()` |  | path |  |  |
|  | `MaxRecentImageFiles` | `int` | `10` |  |  |  |  |
|  | `RecentEffects` | `List<string>` | `new List<string>()` |  |  |  |  |
|  | `FavoriteEffects` | `List<string>` | `new List<string>(DefaultFavoriteEffects)` |  |  |  |  |

**Not stored** (never written; do not emit): `BorderColor` ([JsonIgnore]), `FillColor` ([JsonIgnore]), `ShadowColor` ([JsonIgnore]), `TextBorderColor` ([JsonIgnore]), `TextTextColor` ([JsonIgnore]), `SpeechBalloonBorderColor` ([JsonIgnore]), `SpeechBalloonFillColor` ([JsonIgnore]), `SpeechBalloonTextColor` ([JsonIgnore]), `StepBorderColor` ([JsonIgnore]), `StepFillColor` ([JsonIgnore]), `StepTextColor` ([JsonIgnore]), `HighlightFillColor` ([JsonIgnore]), `BackgroundGradientColor1` ([JsonIgnore]), `BackgroundGradientColor2` ([JsonIgnore]), `BackgroundColor` ([JsonIgnore])


### ImageEditorToolbarItemOptions

Source: `$ORIG/ShareX.ImageEditor/Integration/ImageEditorToolbarItemOptions.cs` · reached via `ImageEditorOptions.ToolbarItems`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Id` | `string` | `""` |  |  |  |  |
|  | `BeginGroup` | `bool?` | `null` |  |  |  |  |
|  | `IsVisible` | `bool` | `true` |  |  |  |  |
|  | `Hotkey` | `string` | `""` |  |  |  |  |

### BackgroundRemoverOptions

Source: `$ORIG/ShareX.Tools/Tools/BackgroundRemover/BackgroundRemoverOptions.cs` · reached via `TaskSettingsTools.BackgroundRemoverOptions`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `SelectedModelFileName` | `string` | `""` |  |  |  |  |
|  | `SelectedDevice` | `BackgroundRemovalDevice` | `BackgroundRemovalDevice.Auto` |  |  |  |  |

### TaskSettingsAdvanced

Source: `$ORIG/ShareX/TaskSettings.cs` · reached via `TaskSettings.AdvancedSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `ProcessImagesDuringFileUpload` | `bool` | `false` (attr, applied in ctor) |  |  |  | Allow after capture tasks for image files by loading them as bitmap when files are handled during file upload, clipboard file upload, drag && drop file upload, watch folder and other image file tasks. |
|  | `ProcessImagesDuringClipboardUpload` | `bool` | `false` (attr, applied in ctor) |  |  |  | Use after capture tasks for clipboard image uploads. |
|  | `ProcessImagesDuringExtensionUpload` | `bool` | `false` (attr, applied in ctor) |  |  |  | Use after capture tasks for browser extension image uploads. |
|  | `UseAfterCaptureTasksDuringFileUpload` | `bool` | `true` (attr, applied in ctor) |  |  |  | Allows file related after capture tasks (\"Perform actions\", \"Copy file to clipboard\" etc.) to be used when doing file upload. |
|  | `TextTaskSaveAsFile` | `bool` | `true` (attr, applied in ctor) |  |  |  | Save text as file for tasks such as clipboard text upload, drag and drop text upload, index folder etc. |
|  | `AutoClearClipboard` | `bool` | `false` (attr, applied in ctor) |  |  |  | If task contains upload job then this setting will clear clipboard when task start. |
|  | `RegionCaptureDisableAnnotation` | `bool` | `false` (attr, applied in ctor) |  |  |  | Disable annotation support in region capture. |
|  | `ImageExtensions` | `List<string>` | `FileHelpers.ImageFileExtensions.ToList()` (ctor) |  |  |  | Files with these file extensions will be uploaded using image uploader. |
|  | `TextExtensions` | `List<string>` | `FileHelpers.TextFileExtensions.ToList()` (ctor) |  |  |  | Files with these file extensions will be uploaded using text uploader. |
|  | `EarlyCopyURL` | `bool` | `false` (attr, applied in ctor) |  |  |  | Copy URL before start upload. Only works for FTP, FTPS, SFTP, Amazon S3, Google Cloud Storage and Azure Storage. |
|  | `TextFileExtension` | `string` | `"txt"` (attr, applied in ctor) |  |  |  | File extension when saving text to the local hard disk. |
|  | `TextFormat` | `string` | `"text"` (attr, applied in ctor) |  |  |  | Text format e.g. csharp, cpp, etc. |
|  | `TextCustom` | `string` | `""` (attr, applied in ctor) |  |  |  | Custom text input. Use %input for text input. Example you can create web page with your text in it. |
|  | `TextCustomEncodeInput` | `bool` | `true` (attr, applied in ctor) |  |  |  | HTML encode custom text input. |
|  | `ResultForceHTTPS` | `bool` | `false` (attr, applied in ctor) |  |  |  | If result URL starts with \"http://\" then replace it with \"https://\". |
|  | `ClipboardContentFormat` | `string` | `"$result"` (attr, applied in ctor) |  |  |  | Clipboard content format after uploading. Supported variables: $result, $url, $shorturl, $thumbnailurl, $deletionurl, $filepath, $filename, $filenamenoext, $folderpath, $foldername, $uploadtime and other variables such as %y-%mo-%d etc. |
|  | `BalloonTipContentFormat` | `string` | `"$result"` (attr, applied in ctor) |  |  |  | Balloon tip content format after uploading. Supported variables: $result, $url, $shorturl, $thumbnailurl, $deletionurl, $filepath, $filename, $filenamenoext, $folderpath, $foldername, $uploadtime and other variables such as %y-%mo-%d etc. |
|  | `OpenURLFormat` | `string` | `"$result"` (attr, applied in ctor) |  |  |  | After upload task \"Open URL\" format. Supported variables: $result, $url, $shorturl, $thumbnailurl, $deletionurl, $filepath, $filename, $filenamenoext, $folderpath, $foldername, $uploadtime and other variables such as %y-%mo-%d etc. |
|  | `AutoShortenURLLength` | `int` | `0` (attr, applied in ctor) |  |  |  | Automatically shorten URL if the URL is longer than the specified number of characters. 0 means automatic URL shortening is not active. |
|  | `AutoCloseAfterUploadForm` | `bool` | `false` (attr, applied in ctor) |  |  |  | After upload form will be automatically closed after 60 seconds. |
|  | `NamePatternMaxLength` | `int` | `100` (attr, applied in ctor) |  |  |  | Maximum name pattern length for file name. |
|  | `NamePatternMaxTitleLength` | `int` | `50` (attr, applied in ctor) |  |  |  | Maximum name pattern title (%t) length for file name. |

### WatchFolderSettings

Source: `$ORIG/ShareX/WatchFolderSettings.cs` · reached via `TaskSettings.WatchFolderList`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `FolderPath` | `string` | `null` |  | path |  |  |
|  | `Filter` | `string` | `null` |  |  |  |  |
|  | `IncludeSubdirectories` | `bool` | `false` |  |  |  |  |
|  | `MoveFilesToScreenshotsFolder` | `bool` | `false` |  |  |  |  |

### QuickTaskInfo

Source: `$ORIG/ShareX/QuickTaskInfo.cs` · reached via `ApplicationConfig.QuickTaskPresets`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Name` | `string` | `null` |  |  |  |  |
|  | `AfterCaptureTasks` | `AfterCaptureTasks` | `AfterCaptureTasks.None` (0) |  |  |  |  |
|  | `AfterUploadTasks` | `AfterUploadTasks` | `AfterUploadTasks.None` (0) |  |  |  |  |

**Not stored** (never written; do not emit): `IsValid` (get-only)


### ApplicationThemeOptions

Source: `$ORIG/ShareX.Avalonia/Theming/ApplicationThemeOptions.cs` · reached via `ApplicationConfig.ThemeOptions`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Theme` | `string` | `null` |  |  |  |  |
|  | `UseSystemTheme` | `bool` | `false` |  |  |  |  |
|  | `AccentColorHex` | `string` | `null` |  |  |  |  |
|  | `UseSystemAccentColor` | `bool` | `false` |  |  |  |  |

**Not stored** (never written; do not emit): `AccentColor` (ShouldSerialize => false)


### ClipboardFormat

Source: `$ORIG/ShareX.HelpersLib/ClipboardFormat.cs` · reached via `ApplicationConfig.ClipboardContentFormats`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Description` | `string` | `null` |  |  |  |  |
|  | `Format` | `string` | `null` |  |  |  |  |

### RecentTask

Source: `$ORIG/ShareX/RecentTask.cs` · reached via `ApplicationConfig.RecentTasks`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `FilePath` | `string` | `null` |  | path |  |  |
|  | `URL` | `string` | `null` |  |  |  |  |
|  | `ThumbnailURL` | `string` | `null` |  |  |  |  |
|  | `DeletionURL` | `string` | `null` |  |  |  |  |
|  | `ShortenedURL` | `string` | `null` |  |  |  |  |
|  | `Time` | `DateTime` | `DateTime.Now` (ctor) |  |  |  |  |

**Not stored** (never written; do not emit): `FileName` (get-only), `TrayMenuText` (get-only)


### HistorySettings

Source: `$ORIG/ShareX.HistoryLib/Models/HistorySettings.cs` · reached via `ApplicationConfig.HistorySettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `RememberWindowState` | `bool` | `true` |  |  |  |  |
|  | `WindowState` | `WindowState` | `new WindowState()` |  |  |  |  |
|  | `SplitterDistance` | `int` | `550` |  |  |  |  |
|  | `RememberSearchText` | `bool` | `false` |  |  |  |  |
|  | `SearchText` | `string` | `""` |  |  |  |  |
|  | `Favorites` | `bool` | `false` |  |  |  |  |
|  | `HistoryListWidth` | `double` | `720` |  |  |  |  |

### WindowState

Source: `$ORIG/ShareX.HelpersLib/WindowState.cs` · reached via `HistorySettings.WindowState`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Location` | `Point` | `default(Point)` |  |  |  |  |
|  | `Size` | `Size` | `default(Size)` |  |  |  |  |
|  | `IsMaximized` | `bool` | `false` |  |  |  |  |

### ImageHistorySettings

Source: `$ORIG/ShareX.HistoryLib/Models/ImageHistorySettings.cs` · reached via `ApplicationConfig.ImageHistorySettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `RememberWindowState` | `bool` | `true` |  |  |  |  |
|  | `WindowState` | `WindowState` | `new WindowState()` |  |  |  |  |
|  | `ThumbnailSize` | `Size` | `new Size(250, 150)` |  |  |  |  |
|  | `ThumbnailHeaderPosition` | `ImageHistoryThumbnailHeaderPosition` | `ImageHistoryThumbnailHeaderPosition.Top` |  |  |  |  |
|  | `MaxItemCount` | `int` | `500` |  |  |  |  |
|  | `AutoLoadMoreItems` | `bool` | `true` |  |  |  |  |
|  | `FilterMissingFiles` | `bool` | `false` |  |  |  |  |
|  | `ImageOnly` | `bool` | `true` |  |  |  |  |
|  | `RememberSearchText` | `bool` | `false` |  |  |  |  |
|  | `SearchText` | `string` | `""` |  |  |  |  |
|  | `Favorites` | `bool` | `false` |  |  |  |  |

### PrintSettings

Source: `$ORIG/ShareX.HelpersLib/Printer/PrintSettings.cs` · reached via `ApplicationConfig.PrintSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Margin` | `int` | `5` (ctor) |  |  |  |  |
|  | `AutoRotateImage` | `bool` | `true` (ctor) |  |  |  |  |
|  | `AutoScaleImage` | `bool` | `true` (ctor) |  |  |  |  |
|  | `AllowEnlargeImage` | `bool` | `false` (ctor) |  |  |  |  |
|  | `CenterImage` | `bool` | `false` (ctor) |  |  |  |  |
|  | `TextFont` | `XmlFont` | `new XmlFont("Arial", 10)` (ctor) |  | font |  |  |
|  | `ShowPrintDialog` | `bool` | `true` (ctor) |  |  |  |  |
|  | `DefaultPrinterOverride` | `string` | `""` (ctor) |  | device | requires `print.printer-select` |  |

### XmlFont

Source: `$ORIG/ShareX.HelpersLib/XmlFont.cs` · reached via `PrintSettings.TextFont`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `FontFamily` | `string` | `null` |  | font |  |  |
|  | `Size` | `float` | `0` |  |  |  |  |
|  | `Style` | `ImageFontStyle` | `ImageFontStyle.Regular` (0) |  |  |  |  |
|  | `GraphicsUnit` | `ImageFontUnit` | `ImageFontUnit.World` (0) |  |  |  |  |

### ProxyInfo

Source: `$ORIG/ShareX.HelpersLib/ProxyInfo.cs` · reached via `ApplicationConfig.ProxySettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `ProxyMethod` | `ProxyMethod` | `ProxyMethod.Manual` (ctor) |  |  |  |  |
|  | `Host` | `string` | `null` |  |  |  |  |
|  | `Port` | `int` | `0` |  |  |  |  |
|  | `Username` | `string` | `null` |  |  |  |  |
|  | `Password` | `string` | `null` | yes — plaintext in the original |  |  |  |

## HotkeysConfig.json


### HotkeysConfig

Source: `$ORIG/ShareX/HotkeysConfig.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `ApplicationVersion` | `string` | `null` |  |  |  | inherited from `SettingsBase` |
|  | `Hotkeys` | `List<HotkeySettings>` | `HotkeyManager.GetDefaultHotkeyList()` |  |  |  |  |

**Not stored** (never written; do not emit): `FilePath` (non-public setter), `IsFirstTimeRun` (non-public setter), `IsUpgrade` (non-public setter), `BackupFolder` ([JsonIgnore]), `CreateBackup` ([JsonIgnore]), `CreateWeeklyBackup` ([JsonIgnore]), `SupportDPAPIEncryption` ([JsonIgnore])


### HotkeySettings

Source: `$ORIG/ShareX/HotkeySettings.cs` · reached via `HotkeysConfig.Hotkeys`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `HotkeyInfo` | `HotkeyInfo` | `new HotkeyInfo()` (ctor) |  |  |  |  |
|  | `TaskSettings` | `TaskSettings` | `null` |  |  |  |  |

### HotkeyInfo

Source: `$ORIG/ShareX.HelpersLib/Input/HotkeyInfo.cs` · reached via `HotkeySettings.HotkeyInfo`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Hotkey` | `InputKey` | `InputKey.None` (0) |  |  |  |  |
|  | `Win` | `bool` | `false` |  |  |  |  |

**Not stored** (never written; do not emit): `ID` ([JsonIgnore]), `Status` ([JsonIgnore]), `KeyCode` (expression-bodied), `ModifiersKeys` (expression-bodied), `Control` (expression-bodied), `Shift` (expression-bodied), `Alt` (expression-bodied), `ModifiersEnum` (get-only), `IsOnlyModifiers` (expression-bodied), `IsValidHotkey` (expression-bodied)


## UploadersConfig.json


### UploadersConfig

Source: `$ORIG/ShareX.UploadersLib/UploadersConfig.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `ApplicationVersion` | `string` | `null` |  |  |  | inherited from `SettingsBase` |
| Imgur | `ImgurAccountType` | `AccountType` | `AccountType.Anonymous` |  |  |  |  |
| Imgur | `ImgurDirectLink` | `bool` | `true` |  |  |  |  |
| Imgur | `ImgurThumbnailType` | `ImgurThumbnailType` | `ImgurThumbnailType.Medium_Thumbnail` |  |  |  |  |
| Imgur | `ImgurUseGIFV` | `bool` | `true` |  |  |  |  |
| Imgur | `ImgurOAuth2Info` | `OAuth2Info` | `null` |  |  |  |  |
| Imgur | `ImgurUploadSelectedAlbum` | `bool` | `false` |  |  |  |  |
| Imgur | `ImgurSelectedAlbum` | `ImgurAlbumData` | `null` |  |  |  |  |
| Imgur | `ImgurAlbumList` | `List<ImgurAlbumData>` | `null` |  |  |  |  |
| ImageShack | `ImageShackSettings` | `ImageShackOptions` | `new ImageShackOptions()` |  |  |  |  |
| Flickr | `FlickrOAuthInfo` | `OAuthInfo` | `null` |  |  |  |  |
| Flickr | `FlickrSettings` | `FlickrSettings` | `new FlickrSettings()` |  |  |  |  |
| Photobucket | `PhotobucketOAuthInfo` | `OAuthInfo` | `null` |  |  |  |  |
| Photobucket | `PhotobucketAccountInfo` | `PhotobucketAccountInfo` | `null` |  |  |  |  |
| Chevereto | `CheveretoUploader` | `CheveretoUploader` | `new CheveretoUploader()` |  |  |  |  |
| Chevereto | `CheveretoDirectURL` | `bool` | `true` |  |  |  |  |
| vgy.me | `VgymeUserKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| Pastebin | `PastebinSettings` | `PastebinSettings` | `new PastebinSettings()` |  |  |  |  |
| Paste.ee | `Paste_eeUserKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| Paste.ee | `Paste_eeEncryptPaste` | `bool` | `false` |  |  |  |  |
| Gist | `GistOAuth2Info` | `OAuth2Info` | `null` |  |  |  |  |
| Gist | `GistPublishPublic` | `bool` | `false` |  |  |  |  |
| Gist | `GistRawURL` | `bool` | `false` |  |  |  |  |
| Gist | `GistCustomURL` | `string` | `""` |  |  |  |  |
| uPaste | `UpasteUserKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| uPaste | `UpasteIsPublic` | `bool` | `false` |  |  |  |  |
| Hastebin | `HastebinCustomDomain` | `string` | `"https://hastebin.com"` |  |  |  |  |
| Hastebin | `HastebinSyntaxHighlighting` | `string` | `"hs"` |  |  |  |  |
| Hastebin | `HastebinUseFileExtension` | `bool` | `true` |  |  |  |  |
| OneTimeSecret | `OneTimeSecretAPIUsername` | `string` | `""` |  |  |  |  |
| OneTimeSecret | `OneTimeSecretAPIKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| Pastie | `PastieIsPublic` | `bool` | `false` |  |  |  |  |
| PrivateBin | `PrivateBinSettings` | `PrivateBinSettings` | `new PrivateBinSettings()` |  |  |  |  |
| Dropbox | `DropboxOAuth2Info` | `OAuth2Info` | `null` |  |  |  |  |
| Dropbox | `DropboxUploadPath` | `string` | `"ShareX/%y/%mo"` |  | path |  |  |
| Dropbox | `DropboxAutoCreateShareableLink` | `bool` | `true` |  |  |  |  |
| Dropbox | `DropboxUseDirectLink` | `bool` | `false` |  |  |  |  |
| FTP | `FTPAccountList` | `List<FTPAccount>` | `new List<FTPAccount>()` |  |  |  |  |
| FTP | `FTPSelectedImage` | `int` | `0` |  |  |  |  |
| FTP | `FTPSelectedText` | `int` | `0` |  |  |  |  |
| FTP | `FTPSelectedFile` | `int` | `0` |  |  |  |  |
| OneDrive | `OneDriveV2OAuth2Info` | `OAuth2Info` | `null` |  |  |  |  |
| OneDrive | `OneDriveV2SelectedFolder` | `OneDriveFileInfo` | `OneDrive.RootFolder` |  |  |  |  |
| OneDrive | `OneDriveAutoCreateShareableLink` | `bool` | `true` |  |  |  |  |
| OneDrive | `OneDriveUseDirectLink` | `bool` | `false` |  |  |  |  |
| Google Drive | `GoogleDriveOAuth2Info` | `OAuth2Info` | `null` |  |  |  |  |
| Google Drive | `GoogleDriveUserInfo` | `OAuthUserInfo` | `null` |  |  |  |  |
| Google Drive | `GoogleDriveIsPublic` | `bool` | `true` |  |  |  |  |
| Google Drive | `GoogleDriveDirectLink` | `bool` | `false` |  |  |  |  |
| Google Drive | `GoogleDriveUseFolder` | `bool` | `false` |  |  |  |  |
| Google Drive | `GoogleDriveFolderID` | `string` | `""` |  |  |  |  |
| Google Drive | `GoogleDriveSelectedDrive` | `GoogleDriveSharedDrive` | `GoogleDrive.MyDrive` |  |  |  |  |
| puush | `PuushAPIKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| SendSpace | `SendSpaceAccountType` | `AccountType` | `AccountType.Anonymous` |  |  |  |  |
| SendSpace | `SendSpaceUsername` | `string` | `""` |  |  |  |  |
| SendSpace | `SendSpacePassword` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| Box | `BoxOAuth2Info` | `OAuth2Info` | `null` |  |  |  |  |
| Box | `BoxSelectedFolder` | `BoxFileEntry` | `Box.RootFolder` |  |  |  |  |
| Box | `BoxShare` | `bool` | `true` |  |  |  |  |
| Box | `BoxShareAccessLevel` | `BoxShareAccessLevel` | `BoxShareAccessLevel.Open` |  |  |  |  |
| MEGA | `MegaEmail` | `string` | `""` |  |  |  |  |
| MEGA | `MegaPassword` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| MEGA | `MegaSessionID` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| MEGA | `MegaMasterKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| MEGA | `MegaSelectedFolder` | `MegaFolderInfo` | `Mega.RootFolder` |  |  |  |  |
| Localhostr | `LocalhostrEmail` | `string` | `""` |  |  |  |  |
| Localhostr | `LocalhostrPassword` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| Localhostr | `LocalhostrDirectURL` | `bool` | `true` |  |  |  |  |
| Shared folder | `LocalhostAccountList` | `List<LocalhostAccount>` | `new List<LocalhostAccount>()` |  |  |  |  |
| Shared folder | `LocalhostSelectedImages` | `int` | `0` |  |  |  |  |
| Shared folder | `LocalhostSelectedText` | `int` | `0` |  |  |  |  |
| Shared folder | `LocalhostSelectedFiles` | `int` | `0` |  |  |  |  |
| Email | `EmailSmtpServer` | `string` | `"smtp.gmail.com"` |  |  |  |  |
| Email | `EmailSmtpPort` | `int` | `587` |  |  |  |  |
| Email | `EmailFrom` | `string` | `"...@gmail.com"` |  |  |  |  |
| Email | `EmailPassword` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| Email | `EmailRememberLastTo` | `bool` | `true` |  |  |  |  |
| Email | `EmailLastTo` | `string` | `""` |  |  |  |  |
| Email | `EmailDefaultSubject` | `string` | `"Sending email from ShareX"` |  |  |  |  |
| Email | `EmailDefaultBody` | `string` | `"Screenshot is attached."` |  |  |  |  |
| Email | `EmailAutomaticSend` | `bool` | `false` |  |  |  |  |
| Email | `EmailAutomaticSendTo` | `string` | `""` |  |  |  |  |
| Amazon S3 | `AmazonS3Settings` | `AmazonS3Settings` | `new AmazonS3Settings() { ObjectPrefix = "ShareX/%y/%mo" }` |  |  |  | root initializer sets `ObjectPrefix = "ShareX/%y/%mo"`, which overrides the class default |
| ownCloud / Nextcloud | `OwnCloudHost` | `string` | `""` |  |  |  |  |
| ownCloud / Nextcloud | `OwnCloudUsername` | `string` | `""` |  |  |  |  |
| ownCloud / Nextcloud | `OwnCloudPassword` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| ownCloud / Nextcloud | `OwnCloudPath` | `string` | `"/"` |  | path |  |  |
| ownCloud / Nextcloud | `OwnCloudExpiryTime` | `int` | `7` |  |  |  |  |
| ownCloud / Nextcloud | `OwnCloudCreateShare` | `bool` | `true` |  |  |  |  |
| ownCloud / Nextcloud | `OwnCloudDirectLink` | `bool` | `false` |  |  |  |  |
| ownCloud / Nextcloud | `OwnCloud81Compatibility` | `bool` | `true` |  |  |  |  |
| ownCloud / Nextcloud | `OwnCloudUsePreviewLinks` | `bool` | `false` |  |  |  |  |
| ownCloud / Nextcloud | `OwnCloudAppendFileNameToURL` | `bool` | `false` |  |  |  |  |
| ownCloud / Nextcloud | `OwnCloudAutoExpire` | `bool` | `false` |  |  |  |  |
| MediaFire | `MediaFireUsername` | `string` | `""` |  |  |  |  |
| MediaFire | `MediaFirePassword` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| MediaFire | `MediaFirePath` | `string` | `""` |  | path |  |  |
| MediaFire | `MediaFireUseLongLink` | `bool` | `false` |  |  |  |  |
| Pushbullet | `PushbulletSettings` | `PushbulletSettings` | `new PushbulletSettings()` |  |  |  |  |
| Lambda | `LambdaSettings` | `LambdaSettings` | `new LambdaSettings()` |  |  |  |  |
| img.fish | `ImgFishSettings` | `ImgFishSettings` | `new ImgFishSettings()` |  |  |  |  |
| LobFile | `LithiioSettings` | `LobFileSettings` | `new LobFileSettings()` |  |  |  |  |
| Pomf | `PomfUploader` | `PomfUploader` | `new PomfUploader()` |  |  |  |  |
| s-ul | `SulAPIKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| Seafile | `SeafileAPIURL` | `string` | `""` |  |  |  |  |
| Seafile | `SeafileAuthToken` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| Seafile | `SeafileRepoID` | `string` | `""` |  |  |  |  |
| Seafile | `SeafilePath` | `string` | `"/"` |  | path |  |  |
| Seafile | `SeafileIsLibraryEncrypted` | `bool` | `false` |  |  |  |  |
| Seafile | `SeafileEncryptedLibraryPassword` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| Seafile | `SeafileCreateShareableURL` | `bool` | `true` |  |  |  |  |
| Seafile | `SeafileCreateShareableURLRaw` | `bool` | `false` |  |  |  |  |
| Seafile | `SeafileShareDaysToExpire` | `int` | `0` |  |  |  |  |
| Seafile | `SeafileSharePassword` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| Seafile | `SeafileAccInfoEmail` | `string` | `""` |  |  |  |  |
| Seafile | `SeafileAccInfoUsage` | `string` | `""` |  |  |  |  |
| Streamable | `StreamableUsername` | `string` | `""` |  |  |  |  |
| Streamable | `StreamablePassword` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| Streamable | `StreamableUseDirectURL` | `bool` | `false` |  |  |  |  |
| Azure Storage | `AzureStorageAccountName` | `string` | `""` |  |  |  |  |
| Azure Storage | `AzureStorageAccountAccessKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| Azure Storage | `AzureStorageContainer` | `string` | `""` |  |  |  |  |
| Azure Storage | `AzureStorageEnvironment` | `string` | `"blob.core.windows.net"` |  |  |  |  |
| Azure Storage | `AzureStorageCustomDomain` | `string` | `""` |  |  |  |  |
| Azure Storage | `AzureStorageUploadPath` | `string` | `""` |  | path |  |  |
| Azure Storage | `AzureStorageCacheControl` | `string` | `""` |  |  |  |  |
| Backblaze B2 | `B2ApplicationKeyId` | `string` | `""` |  |  |  |  |
| Backblaze B2 | `B2ApplicationKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| Backblaze B2 | `B2BucketName` | `string` | `""` |  |  |  |  |
| Backblaze B2 | `B2UploadPath` | `string` | `"ShareX/%y/%mo"` |  | path |  |  |
| Backblaze B2 | `B2UseCustomUrl` | `bool` | `false` |  |  |  |  |
| Backblaze B2 | `B2CustomUrl` | `string` | `"https://example.com"` |  |  |  |  |
| Plik | `PlikSettings` | `PlikSettings` | `new PlikSettings()` |  |  |  |  |
| YouTube | `YouTubeOAuth2Info` | `OAuth2Info` | `null` |  |  |  |  |
| YouTube | `YouTubeUserInfo` | `OAuthUserInfo` | `null` |  |  |  |  |
| YouTube | `YouTubePrivacyType` | `YouTubeVideoPrivacy` | `YouTubeVideoPrivacy.Public` |  |  |  |  |
| YouTube | `YouTubeUseShortenedLink` | `bool` | `false` |  |  |  |  |
| YouTube | `YouTubeShowDialog` | `bool` | `false` |  |  |  |  |
| Google Cloud Storage | `GoogleCloudStorageOAuth2Info` | `OAuth2Info` | `null` |  |  |  |  |
| Google Cloud Storage | `GoogleCloudStorageUserInfo` | `OAuthUserInfo` | `null` |  |  |  |  |
| Google Cloud Storage | `GoogleCloudStorageBucket` | `string` | `""` |  |  |  |  |
| Google Cloud Storage | `GoogleCloudStorageDomain` | `string` | `""` |  |  |  |  |
| Google Cloud Storage | `GoogleCloudStorageObjectPrefix` | `string` | `"ShareX/%y/%mo"` |  |  |  |  |
| Google Cloud Storage | `GoogleCloudStorageRemoveExtensionImage` | `bool` | `false` |  |  |  |  |
| Google Cloud Storage | `GoogleCloudStorageRemoveExtensionVideo` | `bool` | `false` |  |  |  |  |
| Google Cloud Storage | `GoogleCloudStorageRemoveExtensionText` | `bool` | `false` |  |  |  |  |
| Google Cloud Storage | `GoogleCloudStorageSetPublicACL` | `bool` | `true` |  |  |  |  |
| Immich | `ImmichURL` | `string` | `""` |  |  |  |  |
| Immich | `ImmichAPIKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| Immich | `ImmichAutoCreateShareableLink` | `bool` | `true` |  |  |  |  |
| Immich | `ImmichShowMetadata` | `bool` | `false` |  |  |  |  |
| bit.ly | `BitlyOAuth2Info` | `OAuth2Info` | `null` |  |  |  |  |
| bit.ly | `BitlyDomain` | `string` | `""` |  |  |  |  |
| yourls.org | `YourlsAPIURL` | `string` | `"http://yoursite.com/yourls-api.php"` |  |  |  |  |
| yourls.org | `YourlsSignature` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| yourls.org | `YourlsUsername` | `string` | `""` |  |  |  |  |
| yourls.org | `YourlsPassword` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| polr | `PolrAPIHostname` | `string` | `""` |  |  |  |  |
| polr | `PolrAPIKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| polr | `PolrIsSecret` | `bool` | `false` |  |  |  |  |
| polr | `PolrUseAPIv1` | `bool` | `false` |  |  |  |  |
| Firebase Dynamic Links | `FirebaseWebAPIKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
| Firebase Dynamic Links | `FirebaseDynamicLinkDomain` | `string` | `""` |  |  |  |  |
| Firebase Dynamic Links | `FirebaseIsShort` | `bool` | `false` |  |  |  |  |
| Kutt | `KuttSettings` | `KuttSettings` | `new KuttSettings()` |  |  |  |  |
| Zero Width Shortener | `ZeroWidthShortenerURL` | `string` | `"https://api.zws.im"` |  |  |  |  |
| Zero Width Shortener | `ZeroWidthShortenerToken` | `string` | `""` | yes — plaintext in the original |  |  |  |
| Custom uploaders | `CustomUploadersList` | `List<CustomUploaderItem>` | `new List<CustomUploaderItem>()` |  |  |  |  |
| Custom uploaders | `CustomImageUploaderSelected` | `int` | `0` |  |  |  |  |
| Custom uploaders | `CustomTextUploaderSelected` | `int` | `0` |  |  |  |  |
| Custom uploaders | `CustomFileUploaderSelected` | `int` | `0` |  |  |  |  |
| Custom uploaders | `CustomURLShortenerSelected` | `int` | `0` |  |  |  |  |
| Custom uploaders | `CustomURLSharingServiceSelected` | `int` | `0` |  |  |  |  |

**Not stored** (never written; do not emit): `FilePath` (non-public setter), `IsFirstTimeRun` (non-public setter), `IsUpgrade` (non-public setter), `BackupFolder` ([JsonIgnore]), `CreateBackup` ([JsonIgnore]), `CreateWeeklyBackup` ([JsonIgnore]), `SupportDPAPIEncryption` ([JsonIgnore])


### OAuth2Info

Source: `$ORIG/ShareX.UploadersLib/OAuth/OAuth2Info.cs` · reached via `UploadersConfig.ImgurOAuth2Info`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Client_ID` | `string` | `null` |  |  |  |  |
|  | `Client_Secret` | `string` | `null` | yes — plaintext in the original |  |  |  |
|  | `Token` | `OAuth2Token` | `null` | yes — object holding encrypted tokens |  |  |  |
|  | `Proof` | `OAuth2ProofKey` | `null` |  |  |  | `OAuth2ProofKey` has private setters, so it is written as `{}`; preserve it |

### OAuth2Token

Source: `$ORIG/ShareX.UploadersLib/OAuth/OAuth2Token.cs` · reached via `OAuth2Info.Token`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `access_token` | `string` | `null` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `refresh_token` | `string` | `null` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `expires_in` | `int` | `0` |  |  |  |  |
|  | `token_type` | `string` | `null` |  |  |  |  |
|  | `scope` | `string` | `null` |  |  |  |  |
|  | `ExpireDate` | `DateTime` | `default(DateTime)` |  |  |  |  |

**Not stored** (never written; do not emit): `IsExpired` (get-only)


### OAuth2ProofKey

Source: `$ORIG/ShareX.UploadersLib/OAuth/OAuth2ProofKey.cs` · reached via `OAuth2Info.Proof`

No stored members (written as `{}`).


**Not stored** (never written; do not emit): `CodeVerifier` (non-public setter), `CodeChallenge` (non-public setter), `ChallengeMethod` (get-only)


### ImgurAlbumData

Source: `$ORIG/ShareX.UploadersLib/ImageUploaders/Imgur.cs` · reached via `UploadersConfig.ImgurSelectedAlbum`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `id` | `string` | `null` |  |  |  |  |
|  | `title` | `string` | `null` |  |  |  |  |
|  | `description` | `string` | `null` |  |  |  |  |
|  | `datetime` | `int` | `0` |  |  |  |  |
|  | `cover` | `string` | `null` |  |  |  |  |
|  | `cover_width` | `string` | `null` |  |  |  |  |
|  | `cover_height` | `string` | `null` |  |  |  |  |
|  | `account_url` | `string` | `null` |  |  |  |  |
|  | `account_id` | `long?` | `null` |  |  |  |  |
|  | `privacy` | `string` | `null` |  |  |  |  |
|  | `layout` | `string` | `null` |  |  |  |  |
|  | `views` | `int` | `0` |  |  |  |  |
|  | `link` | `string` | `null` |  |  |  |  |
|  | `favorite` | `bool` | `false` |  |  |  |  |
|  | `nsfw` | `bool?` | `null` |  |  |  |  |
|  | `section` | `string` | `null` |  |  |  |  |
|  | `order` | `int` | `0` |  |  |  |  |
|  | `deletehash` | `string` | `null` |  |  |  |  |
|  | `images_count` | `int` | `0` |  |  |  |  |
|  | `images` | `ImgurImageData[]` | `null` |  |  |  |  |

### ImgurImageData

Source: `$ORIG/ShareX.UploadersLib/ImageUploaders/Imgur.cs` · reached via `ImgurAlbumData.images`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `id` | `string` | `null` |  |  |  |  |
|  | `title` | `string` | `null` |  |  |  |  |
|  | `description` | `string` | `null` |  |  |  |  |
|  | `datetime` | `int` | `0` |  |  |  |  |
|  | `type` | `string` | `null` |  |  |  |  |
|  | `animated` | `bool` | `false` |  |  |  |  |
|  | `width` | `int` | `0` |  |  |  |  |
|  | `height` | `int` | `0` |  |  |  |  |
|  | `size` | `int` | `0` |  |  |  |  |
|  | `views` | `int` | `0` |  |  |  |  |
|  | `bandwidth` | `long` | `0` |  |  |  |  |
|  | `deletehash` | `string` | `null` |  |  |  |  |
|  | `name` | `string` | `null` |  |  |  |  |
|  | `section` | `string` | `null` |  |  |  |  |
|  | `link` | `string` | `null` |  |  |  |  |
|  | `gifv` | `string` | `null` |  |  |  |  |
|  | `mp4` | `string` | `null` |  |  |  |  |
|  | `webm` | `string` | `null` |  |  |  |  |
|  | `looping` | `bool` | `false` |  |  |  |  |
|  | `favorite` | `bool` | `false` |  |  |  |  |
|  | `nsfw` | `bool?` | `null` |  |  |  |  |
|  | `vote` | `string` | `null` |  |  |  |  |
|  | `comment_preview` | `string` | `null` |  |  |  |  |

### ImageShackOptions

Source: `$ORIG/ShareX.UploadersLib/ImageUploaders/ImageShackUploader.cs` · reached via `UploadersConfig.ImageShackSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Username` | `string` | `null` |  |  |  |  |
|  | `Password` | `string` | `null` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `IsPublic` | `bool` | `false` |  |  |  |  |
|  | `Auth_token` | `string` | `null` | yes — plaintext in the original |  |  |  |
|  | `ThumbnailWidth` | `int` | `256` |  |  |  |  |
|  | `ThumbnailHeight` | `int` | `0` |  |  |  |  |

### OAuthInfo

Source: `$ORIG/ShareX.UploadersLib/OAuth/OAuthInfo.cs` · reached via `UploadersConfig.FlickrOAuthInfo`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Description` | `string` | `Localization.Strings.OAuthInfo_New_account` (ctor) |  |  |  |  |
|  | `OAuthVersion` | `string` | `"1.0"` (ctor) |  |  |  |  |
|  | `ConsumerKey` | `string` | `null` |  |  |  |  |
|  | `ConsumerSecret` | `string` | `null` | yes — plaintext in the original |  |  |  |
|  | `ConsumerPrivateKey` | `string` | `null` |  |  |  |  |
|  | `SignatureMethod` | `OAuthInfoSignatureMethod` | `OAuthInfoSignatureMethod.HMAC_SHA1` (0) |  |  |  |  |
|  | `AuthToken` | `string` | `null` |  |  |  |  |
|  | `AuthSecret` | `string` | `null` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `AuthVerifier` | `string` | `null` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  | Verification Code from the Authorization Page |
|  | `UserToken` | `string` | `null` |  |  |  |  |
|  | `UserSecret` | `string` | `null` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |

### FlickrSettings

Source: `$ORIG/ShareX.UploadersLib/ImageUploaders/FlickrUploader.cs` · reached via `UploadersConfig.FlickrSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `DirectLink` | `bool` | `true` |  |  |  |  |
|  | `Title` | `string` | `null` |  |  |  | The title of the photo. |
|  | `Description` | `string` | `null` |  |  |  | A description of the photo. May contain some limited HTML. |
|  | `Tags` | `string` | `null` |  |  |  | A space-seperated list of tags to apply to the photo. |
|  | `IsPublic` | `string` | `null` |  |  |  | Set to 0 for no, 1 for yes. Specifies who can view the photo. |
|  | `IsFriend` | `string` | `null` |  |  |  | Set to 0 for no, 1 for yes. Specifies who can view the photo. |
|  | `IsFamily` | `string` | `null` |  |  |  | Set to 0 for no, 1 for yes. Specifies who can view the photo. |
|  | `SafetyLevel` | `string` | `null` |  |  |  | Set to 1 for Safe, 2 for Moderate, or 3 for Restricted. |
|  | `ContentType` | `string` | `null` |  |  |  | Set to 1 for Photo, 2 for Screenshot, or 3 for Other. |
|  | `Hidden` | `string` | `null` |  |  |  | Set to 1 to keep the photo in global search results, 2 to hide from public searches. |

### PhotobucketAccountInfo

Source: `$ORIG/ShareX.UploadersLib/ImageUploaders/Photobucket.cs` · reached via `UploadersConfig.PhotobucketAccountInfo`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Subdomain` | `string` | `null` |  |  |  |  |
|  | `AlbumID` | `string` | `null` |  |  |  |  |
|  | `AlbumList` | `List<string>` | `new List<string>()` |  |  |  |  |
|  | `ActiveAlbumID` | `int` | `0` |  |  |  |  |

**Not stored** (never written; do not emit): `ActiveAlbumPath` (get-only)


### CheveretoUploader

Source: `$ORIG/ShareX.UploadersLib/ImageUploaders/CheveretoUploader.cs` · reached via `UploadersConfig.CheveretoUploader`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `UploadURL` | `string` | `null` |  |  |  |  |
|  | `APIKey` | `string` | `null` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |

### PastebinSettings

Source: `$ORIG/ShareX.UploadersLib/TextUploaders/Pastebin.cs` · reached via `UploadersConfig.PastebinSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Username` | `string` | `null` |  |  |  |  |
|  | `Password` | `string` | `null` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `Exposure` | `PastebinPrivacy` | `PastebinPrivacy.Unlisted` |  |  |  |  |
|  | `Expiration` | `PastebinExpiration` | `PastebinExpiration.N` |  |  |  |  |
|  | `Title` | `string` | `null` |  |  |  |  |
|  | `TextFormat` | `string` | `"text"` |  |  |  |  |
|  | `UserKey` | `string` | `null` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `RawURL` | `bool` | `false` |  |  |  |  |

### PrivateBinSettings

Source: `$ORIG/ShareX.UploadersLib/TextUploaders/PrivateBin.cs` · reached via `UploadersConfig.PrivateBinSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Username` | `string` | `null` |  |  |  |  |
|  | `Password` | `string` | `null` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `BurnAfterReading` | `bool` | `false` |  |  |  |  |
|  | `Expiration` | `PrivateBinExpiration` | `PrivateBinExpiration.W1` |  |  |  |  |
|  | `Format` | `PrivateBinFormat` | `PrivateBinFormat.PlainText` |  |  |  |  |
|  | `CustomUrl` | `string` | `"https://privatebin.net/"` |  |  |  |  |
|  | `PastePassword` | `string` | `string.Empty` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |

### FTPAccount

Source: `$ORIG/ShareX.UploadersLib/FileUploaders/FTPAccount.cs` · reached via `UploadersConfig.FTPAccountList`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Name` | `string` | `"New account"` (ctor) |  |  |  | Shown in the list as: Name - Server:Port |
|  | `Protocol` | `FTPProtocol` | `FTPProtocol.FTP` (ctor) |  |  |  | Connection protocol |
|  | `Host` | `string` | `""` (ctor) |  |  |  | Host, e.g. google.com |
|  | `Port` | `int` | `21` (ctor) |  |  |  | Port number |
|  | `Username` | `string` | `null` |  |  |  |  |
|  | `Password` | `string` | `null` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `IsActive` | `bool` | `false` (ctor) |  |  |  | Set true for active or false for passive |
|  | `SubFolderPath` | `string` | `""` (ctor) |  | path |  | FTP sub folder path, example: Screenshots.\r\nYou can use name parsing: %y = year, %mo = month. |
|  | `BrowserProtocol` | `BrowserProtocol` | `BrowserProtocol.http` (ctor) |  |  |  | Choose an appropriate protocol to be accessed by the browser |
|  | `HttpHomePath` | `string` | `""` (ctor) |  | path |  | URL = HttpHomePath + SubFolderPath + FileName\r\nIf HttpHomePath is empty then URL = Host + SubFolderPath + FileName\r\n%host = Host |
|  | `HttpHomePathAutoAddSubFolderPath` | `bool` | `true` (ctor) |  |  |  | constructor sets true; the `[DefaultValue(false)]` attribute only drives the property-editor reset; Automatically add sub folder path to end of http home path |
|  | `HttpHomePathNoExtension` | `bool` | `false` (ctor) |  |  |  | Don't add file extension to URL |
|  | `FTPSEncryption` | `FTPSEncryption` | `FTPSEncryption.Explicit` (ctor) |  |  |  | Type of SSL to use. Explicit is TLS, Implicit is SSL. |
|  | `FTPSCertificateLocation` | `string` | `""` (ctor) |  |  |  | Certificate file location. Optional setting. |
|  | `Keypath` | `string` | `null` |  |  |  | Key location |
|  | `Passphrase` | `string` | `null` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  | OpenSSH key passphrase |

**Not stored** (never written; do not emit): `FTPAddress` (get-only), `PreviewFtpPath` (expression-bodied), `PreviewHttpPath` (get-only)


### OneDriveFileInfo

Source: `$ORIG/ShareX.UploadersLib/FileUploaders/OneDrive.cs` · reached via `UploadersConfig.OneDriveV2SelectedFolder`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `id` | `string` | `null` |  |  |  |  |
|  | `name` | `string` | `null` |  |  |  |  |
|  | `webUrl` | `string` | `null` |  |  |  |  |

### OAuthUserInfo

Source: `$ORIG/ShareX.UploadersLib/OAuth/OAuthUserInfo.cs` · reached via `UploadersConfig.GoogleDriveUserInfo`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `sub` | `string` | `null` |  |  |  |  |
|  | `name` | `string` | `null` |  |  |  |  |
|  | `given_name` | `string` | `null` |  |  |  |  |
|  | `picture` | `string` | `null` |  |  |  |  |
|  | `locale` | `string` | `null` |  |  |  |  |

### GoogleDriveSharedDrive

Source: `$ORIG/ShareX.UploadersLib/FileUploaders/GoogleDrive.cs` · reached via `UploadersConfig.GoogleDriveSelectedDrive`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `id` | `string` | `null` |  |  |  |  |
|  | `name` | `string` | `null` |  |  |  |  |

### BoxFileEntry

Source: `$ORIG/ShareX.UploadersLib/FileUploaders/Box.cs` · reached via `UploadersConfig.BoxSelectedFolder`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `type` | `string` | `null` |  |  |  |  |
|  | `id` | `string` | `null` |  |  |  |  |
|  | `sequence_id` | `string` | `null` |  |  |  |  |
|  | `etag` | `string` | `null` |  |  |  |  |
|  | `name` | `string` | `null` |  |  |  |  |
|  | `shared_link` | `BoxFileSharedLink` | `null` |  |  |  |  |
|  | `parent` | `BoxFileEntry` | `null` |  |  |  |  |

### BoxFileSharedLink

Source: `$ORIG/ShareX.UploadersLib/FileUploaders/Box.cs` · reached via `BoxFileEntry.shared_link`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `url` | `string` | `null` |  |  |  |  |

### MegaFolderInfo

Source: `$ORIG/ShareX.UploadersLib/FileUploaders/Mega.cs` · reached via `UploadersConfig.MegaSelectedFolder`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `ID` | `string` | `""` |  |  |  |  |
|  | `Name` | `string` | `""` |  |  |  |  |

### LocalhostAccount

Source: `$ORIG/ShareX.UploadersLib/FileUploaders/LocalhostAccount.cs` · reached via `UploadersConfig.LocalhostAccountList`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Name` | `string` | `"New account"` (ctor) |  |  |  | Shown in the list as: Name - LocalhostRoot:Port |
|  | `LocalhostRoot` | `string` | `""` (ctor) |  | path |  |  |
|  | `Port` | `int` | `80` (ctor) |  |  |  | Port Number |
|  | `UserName` | `string` | `null` |  |  |  |  |
|  | `Password` | `string` | `null` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `SubFolderPath` | `string` | `""` (ctor) |  | path |  | Localhost Sub-folder Path, e.g. screenshots, %y = year, %mo = month. SubFolderPath will be automatically appended to HttpHomePath if HttpHomePath does not start with @ |
|  | `HttpHomePath` | `string` | `""` (ctor) |  | path |  | HTTP Home Path, %host = Host e.g. google.com without http:// because you choose that in Remote Protocol.\nURL = HttpHomePath + SubFolderPath + FileName\nURL = Host + SubFolderPath + FileName (if HttpHomePath is empty) |
|  | `HttpHomePathAutoAddSubFolderPath` | `bool` | `true` (ctor) |  |  |  | Automatically add sub folder path to end of http home path |
|  | `HttpHomePathNoExtension` | `bool` | `false` (ctor) |  |  |  | Don't add file extension to URL |
|  | `RemoteProtocol` | `BrowserProtocol` | `BrowserProtocol.file` (ctor) |  |  |  | Choose an appropriate protocol to be accessed by the browser. Use 'file' for Shared Folders. RemoteProtocol will always be 'file' if HTTP Home Path is empty.  |

**Not stored** (never written; do not emit): `LocalUri` (get-only), `PreviewLocalPath` (get-only), `PreviewRemotePath` (get-only)


### AmazonS3Settings

Source: `$ORIG/ShareX.UploadersLib/FileUploaders/AmazonS3Settings.cs` · reached via `UploadersConfig.AmazonS3Settings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `AccessKeyID` | `string` | `null` |  |  |  |  |
|  | `SecretAccessKey` | `string` | `null` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `Endpoint` | `string` | `null` |  |  |  |  |
|  | `Region` | `string` | `null` |  |  |  |  |
|  | `UsePathStyle` | `bool` | `false` |  |  |  |  |
|  | `Bucket` | `string` | `null` |  |  |  |  |
|  | `ObjectPrefix` | `string` | `null` |  |  |  |  |
|  | `UseCustomCNAME` | `bool` | `false` |  |  |  |  |
|  | `CustomDomain` | `string` | `null` |  |  |  |  |
|  | `StorageClass` | `AmazonS3StorageClass` | `AmazonS3StorageClass.STANDARD` (0) |  |  |  |  |
|  | `SetPublicACL` | `bool` | `true` |  |  |  |  |
|  | `SignedPayload` | `bool` | `false` |  |  |  |  |
|  | `UseMultipartUpload` | `bool` | `false` |  |  |  |  |
|  | `MultipartConcurrency` | `int` | `DefaultMultipartConcurrency` |  |  |  |  |
|  | `RemoveExtensionImage` | `bool` | `false` |  |  |  |  |
|  | `RemoveExtensionVideo` | `bool` | `false` |  |  |  |  |
|  | `RemoveExtensionText` | `bool` | `false` |  |  |  |  |

### PushbulletSettings

Source: `$ORIG/ShareX.UploadersLib/FileUploaders/Pushbullet.cs` · reached via `UploadersConfig.PushbulletSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `UserAPIKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `DeviceList` | `List<PushbulletDevice>` | `new List<PushbulletDevice>()` |  |  |  |  |
|  | `SelectedDevice` | `int` | `0` |  |  |  |  |

**Not stored** (never written; do not emit): `CurrentDevice` (get-only)


### PushbulletDevice

Source: `$ORIG/ShareX.UploadersLib/FileUploaders/Pushbullet.cs` · reached via `PushbulletSettings.DeviceList`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Key` | `string` | `null` |  |  |  |  |
|  | `Name` | `string` | `null` |  |  |  |  |

### LambdaSettings

Source: `$ORIG/ShareX.UploadersLib/FileUploaders/Lambda.cs` · reached via `UploadersConfig.LambdaSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `UserAPIKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `UploadURL` | `string` | `"https://lbda.net/"` |  |  |  |  |

### ImgFishSettings

Source: `$ORIG/ShareX.UploadersLib/FileUploaders/ImgFish.cs` · reached via `UploadersConfig.ImgFishSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `APIKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `FileIDLength` | `int` | `MinFileIDLength` |  |  |  |  |

### LobFileSettings

Source: `$ORIG/ShareX.UploadersLib/FileUploaders/LobFile.cs` · reached via `UploadersConfig.LithiioSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `UserAPIKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |

### PomfUploader

Source: `$ORIG/ShareX.UploadersLib/FileUploaders/PomfUploader.cs` · reached via `UploadersConfig.PomfUploader`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `UploadURL` | `string` | `null` |  |  |  |  |
|  | `ResultURL` | `string` | `null` |  |  |  |  |

### PlikSettings

Source: `$ORIG/ShareX.UploadersLib/FileUploaders/PlikSettings.cs` · reached via `UploadersConfig.PlikSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `URL` | `string` | `""` |  |  |  |  |
|  | `APIKey` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `IsSecured` | `bool` | `false` |  |  |  |  |
|  | `Login` | `string` | `""` |  |  |  |  |
|  | `Password` | `string` | `""` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `Removable` | `bool` | `false` |  |  |  |  |
|  | `OneShot` | `bool` | `false` |  |  |  |  |
|  | `TTLUnit` | `int` | `2` |  |  |  |  |
|  | `TTL` | `decimal` | `30` |  |  |  |  |
|  | `HasComment` | `bool` | `false` |  |  |  |  |
|  | `Comment` | `string` | `""` |  |  |  |  |

### KuttSettings

Source: `$ORIG/ShareX.UploadersLib/URLShorteners/KuttURLShortener.cs` · reached via `UploadersConfig.KuttSettings`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Host` | `string` | `"https://kutt.it"` |  |  |  |  |
|  | `APIKey` | `string` | `null` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `Password` | `string` | `null` | yes — `[JsonEncrypt]`, DPAPI in the original |  |  |  |
|  | `Reuse` | `bool` | `false` |  |  |  |  |
|  | `Domain` | `string` | `null` |  |  |  |  |

### CustomUploaderItem

Source: `$ORIG/ShareX.UploadersLib/CustomUploader/CustomUploaderItem.cs` · reached via `UploadersConfig.CustomUploadersList`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Version` | `string` | `null` |  |  |  | `[DefaultValue("")]` attribute not applied at construction |
|  | `Name` | `string` | `null` |  |  |  | written when `!string.IsNullOrEmpty(Name) && Name != URLHelpers.GetHostName(RequestURL)`; `[DefaultValue("")]` attribute not applied at construction |
|  | `DestinationType` | `CustomUploaderDestinationType` | `CustomUploaderDestinationType.None` (0) |  |  |  | `[DefaultValue(CustomUploaderDestinationType.None)]` attribute not applied at construction |
|  | `RequestMethod` | `HttpMethod` | `HttpMethod.POST` |  |  |  |  |
|  | `RequestURL` | `string` | `null` |  |  |  | `[DefaultValue("")]` attribute not applied at construction |
|  | `Parameters` | `Dictionary<string, string>` | `null` | yes — values named *token*/*key*/*secret*/*password* |  |  | written when `Parameters != null && Parameters.Count > 0`; `[DefaultValue(null)]` attribute not applied at construction |
|  | `Headers` | `Dictionary<string, string>` | `null` | yes — values named Authorization/*token*/*key*/*secret*/*password* |  |  | written when `Headers != null && Headers.Count > 0`; `[DefaultValue(null)]` attribute not applied at construction |
|  | `Body` | `CustomUploaderBody` | `CustomUploaderBody.None` (0) |  |  |  | `[DefaultValue(CustomUploaderBody.None)]` attribute not applied at construction |
|  | `Arguments` | `Dictionary<string, string>` | `null` | yes — values named *token*/*key*/*secret*/*password* |  |  | written when `(Body == CustomUploaderBody.MultipartFormData \|\| Body == CustomUploaderBody.FormURLEncoded) && Arguments != null && Arguments.Count > 0`; `[DefaultValue(null)]` attribute not applied at construction |
|  | `FileFormName` | `string` | `null` |  |  |  | written when `Body == CustomUploaderBody.MultipartFormData && !string.IsNullOrEmpty(FileFormName)`; `[DefaultValue("")]` attribute not applied at construction |
|  | `Data` | `string` | `null` |  |  |  | written when `(Body == CustomUploaderBody.JSON \|\| Body == CustomUploaderBody.XML) && !string.IsNullOrEmpty(Data)`; `[DefaultValue("")]` attribute not applied at construction |
|  | `URL` | `string` | `null` |  |  |  | `[DefaultValue("")]` attribute not applied at construction |
|  | `ThumbnailURL` | `string` | `null` |  |  |  | `[DefaultValue("")]` attribute not applied at construction |
|  | `DeletionURL` | `string` | `null` |  |  |  | `[DefaultValue("")]` attribute not applied at construction |
|  | `ErrorMessage` | `string` | `null` |  |  |  | `[DefaultValue("")]` attribute not applied at construction |

## History item (`History.db` / legacy JSON, XML)


### HistoryItem

Source: `$ORIG/ShareX.HistoryLib/Models/HistoryItem.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `FileName` | `string` | `null` |  |  |  |  |
|  | `FilePath` | `string` | `null` |  | path |  |  |
|  | `DateTime` | `DateTime` | `default(DateTime)` |  |  |  | TEXT column in `History.db` |
|  | `Type` | `string` | `null` |  |  |  |  |
|  | `Host` | `string` | `null` |  |  |  |  |
|  | `URL` | `string` | `null` |  |  |  |  |
|  | `ThumbnailURL` | `string` | `null` |  |  |  |  |
|  | `DeletionURL` | `string` | `null` |  |  |  |  |
|  | `ShortenedURL` | `string` | `null` |  |  |  |  |
|  | `Tags` | `Dictionary<string, string>` | `null` |  |  |  | stored as JSON TEXT in `History.db` |

**Not stored** (never written; do not emit): `Id` ([JsonIgnore]), `TagsWindowTitle` (get-only), `TagsProcessName` (get-only), `Favorite` ([JsonIgnore]), `Tag` ([JsonIgnore])


## Custom uploader (`.sxcu`)

`CustomUploaderItem` is listed above under UploadersConfig (`CustomUploadersList`); the same object is the whole `.sxcu`
file. Its "written when" notes come from the `ShouldSerialize*` methods; the rebuild's writer follows them so the
original accepts its files.

## Appendix A · Legacy image effects (51 classes, 295 parameters)

Stored polymorphically in `ImageEffectPreset.Effects` (`[JsonProperty(ItemTypeNameHandling = TypeNameHandling.Auto)]`)
inside `TaskSettingsImage.ImageEffectPresets` and in `.sxie` packages. The `$type` value is the **short class name**
(`KnownTypesSerializationBinder.BindToName` writes `serializedType.Name`, no assembly). Every effect also has the base
members `Enabled` (default true) and `Name` (omitted when empty). The rebuild ports each class 1:1 as `legacy.<Type>`
with every parameter (D15, P2-15).

### Legacy effect `Alpha` (`"$type": "Alpha"`, folder Adjustments)

Source: `$ORIG/ShareX.ImageEffectsLib/Adjustments/Alpha.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Value` | `float` | `1f` (attr, applied in ctor) |  |  |  | Pixel alpha = Pixel alpha * Value\r\nExample 0.5 will decrease alpha of pixel 50% |
|  | `Addition` | `float` | `0f` (attr, applied in ctor) |  |  |  | Pixel alpha = Pixel alpha + Addition\r\nExample 0.5 will increase alpha of pixel 127.5 |


### Legacy effect `BlackWhite` (`"$type": "BlackWhite"`, folder Adjustments)

Source: `$ORIG/ShareX.ImageEffectsLib/Adjustments/BlackWhite.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `null` |  |  |  | `[DefaultValue("")]` attribute not applied at construction; inherited from `ImageEffect` |


### Legacy effect `Brightness` (`"$type": "Brightness"`, folder Adjustments)

Source: `$ORIG/ShareX.ImageEffectsLib/Adjustments/Brightness.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Value` | `float` | `0f` (attr, applied in ctor) |  |  |  | Pixel color = Pixel color + Value\r\nExample 0.5 will increase color of pixel 127.5 |


### Legacy effect `Colorize` (`"$type": "Colorize"`, folder Adjustments)

Source: `$ORIG/ShareX.ImageEffectsLib/Adjustments/Colorize.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Color` | `Color` | `typeof(Color), "Red"` (attr, applied in ctor) |  |  |  |  |
|  | `Value` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `Contrast` (`"$type": "Contrast"`, folder Adjustments)

Source: `$ORIG/ShareX.ImageEffectsLib/Adjustments/Contrast.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Value` | `float` | `1f` (attr, applied in ctor) |  |  |  | Pixel color = Pixel color * Value\r\nExample 1.5 will increase color of pixel 50% |


### Legacy effect `Gamma` (`"$type": "Gamma"`, folder Adjustments)

Source: `$ORIG/ShareX.ImageEffectsLib/Adjustments/Gamma.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Value` | `float` | `1f` (attr, applied in ctor) |  |  |  | Min 0.1, Max 5.0 |


### Legacy effect `Grayscale` (`"$type": "Grayscale"`, folder Adjustments)

Source: `$ORIG/ShareX.ImageEffectsLib/Adjustments/Grayscale.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Value` | `float` | `1f` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `Hue` (`"$type": "Hue"`, folder Adjustments)

Source: `$ORIG/ShareX.ImageEffectsLib/Adjustments/Hue.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Angle` | `float` | `0f` (attr, applied in ctor) |  |  |  | From 0 to 360 |


### Legacy effect `Inverse` (`"$type": "Inverse"`, folder Adjustments)

Source: `$ORIG/ShareX.ImageEffectsLib/Adjustments/Inverse.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `null` |  |  |  | `[DefaultValue("")]` attribute not applied at construction; inherited from `ImageEffect` |


### Legacy effect `MatrixColor` (`"$type": "MatrixColor"`, folder Adjustments)

Source: `$ORIG/ShareX.ImageEffectsLib/Adjustments/MatrixColor.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Rr` | `float` | `1f` (attr, applied in ctor) |  |  |  | Red = (Red * Rr) + (Green * Rg) + (Blue * Rb) + (Alpha * Ra) + Ro |
|  | `Rg` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |
|  | `Rb` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |
|  | `Ra` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |
|  | `Ro` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |
|  | `Gr` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |
|  | `Gg` | `float` | `1f` (attr, applied in ctor) |  |  |  |  |
|  | `Gb` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |
|  | `Ga` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |
|  | `Go` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |
|  | `Br` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |
|  | `Bg` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |
|  | `Bb` | `float` | `1f` (attr, applied in ctor) |  |  |  |  |
|  | `Ba` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |
|  | `Bo` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |
|  | `Ar` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |
|  | `Ag` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |
|  | `Ab` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |
|  | `Aa` | `float` | `1f` (attr, applied in ctor) |  |  |  |  |
|  | `Ao` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `Polaroid` (`"$type": "Polaroid"`, folder Adjustments)

Source: `$ORIG/ShareX.ImageEffectsLib/Adjustments/Polaroid.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `null` |  |  |  | `[DefaultValue("")]` attribute not applied at construction; inherited from `ImageEffect` |


### Legacy effect `ReplaceColor` (`"$type": "ReplaceColor"`, folder Adjustments)

Source: `$ORIG/ShareX.ImageEffectsLib/Adjustments/ReplaceColor.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `SourceColor` | `Color` | `typeof(Color), "White"` (attr, applied in ctor) |  |  |  |  |
|  | `AutoSourceColor` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `TargetColor` | `Color` | `typeof(Color), "Transparent"` (attr, applied in ctor) |  |  |  |  |
|  | `Threshold` | `int` | `0` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `Saturation` (`"$type": "Saturation"`, folder Adjustments)

Source: `$ORIG/ShareX.ImageEffectsLib/Adjustments/Saturation.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Value` | `float` | `1f` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `SelectiveColor` (`"$type": "SelectiveColor"`, folder Adjustments)

Source: `$ORIG/ShareX.ImageEffectsLib/Adjustments/SelectiveColor.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `LightColor` | `Color` | `typeof(Color), "White"` (attr, applied in ctor) |  |  |  |  |
|  | `DarkColor` | `Color` | `typeof(Color), "Black"` (attr, applied in ctor) |  |  |  |  |
|  | `PaletteSize` | `int` | `10` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `Sepia` (`"$type": "Sepia"`, folder Adjustments)

Source: `$ORIG/ShareX.ImageEffectsLib/Adjustments/Sepia.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Value` | `float` | `1f` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `DrawBackground` (`"$type": "DrawBackground"`, folder Drawings)

Source: `$ORIG/ShareX.ImageEffectsLib/Drawings/DrawBackground.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Color` | `Color` | `typeof(Color), "Black"` (attr, applied in ctor) |  |  |  |  |
|  | `UseGradient` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `Gradient` | `GradientInfo` | `null` |  |  |  |  |


### Legacy effect `DrawBackgroundImage` (`"$type": "DrawBackgroundImage"`, folder Drawings)

Source: `$ORIG/ShareX.ImageEffectsLib/Drawings/DrawBackgroundImage.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `ImageFilePath` | `string` | `""` (attr, applied in ctor) |  | path |  |  |
|  | `Center` | `bool` | `true` (attr, applied in ctor) |  |  |  |  |
|  | `Tile` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `DrawBorder` (`"$type": "DrawBorder"`, folder Drawings)

Source: `$ORIG/ShareX.ImageEffectsLib/Drawings/DrawBorder.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Type` | `BorderType` | `BorderType.Outside` (attr, applied in ctor) |  |  |  |  |
|  | `Size` | `int` | `1` (attr, applied in ctor) |  |  |  |  |
|  | `DashStyle` | `ImageDashStyle` | `ImageDashStyle.Solid` (attr, applied in ctor) |  |  |  |  |
|  | `Color` | `Color` | `typeof(Color), "Black"` (attr, applied in ctor) |  |  |  |  |
|  | `UseGradient` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `Gradient` | `GradientInfo` | `null` |  |  |  |  |


### Legacy effect `DrawCheckerboard` (`"$type": "DrawCheckerboard"`, folder Drawings)

Source: `$ORIG/ShareX.ImageEffectsLib/Drawings/DrawCheckerboard.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Size` | `int` | `10` (attr, applied in ctor) |  |  |  |  |
|  | `Color` | `Color` | `typeof(Color), "LightGray"` (attr, applied in ctor) |  |  |  |  |
|  | `Color2` | `Color` | `typeof(Color), "White"` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `DrawImage` (`"$type": "DrawImage"`, folder Drawings)

Source: `$ORIG/ShareX.ImageEffectsLib/Drawings/DrawImage.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `ImageLocation` | `string` | `""` (attr, applied in ctor) |  |  |  |  |
|  | `Placement` | `ImageContentAlignment` | `ImageContentAlignment.TopLeft` (attr, applied in ctor) |  |  |  |  |
|  | `Offset` | `Point` | `typeof(Point), "0, 0"` (attr, applied in ctor) |  |  |  |  |
|  | `SizeMode` | `DrawImageSizeMode` | `DrawImageSizeMode.DontResize` (attr, applied in ctor) |  |  |  | How the image watermark should be rescaled, if at all. |
|  | `Size` | `Size` | `typeof(Size), "0, 0"` (attr, applied in ctor) |  |  |  |  |
|  | `RotateFlip` | `ImageRotateFlipType` | `ImageRotateFlipType.None` (attr, applied in ctor) |  |  |  |  |
|  | `Tile` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `AutoHide` | `bool` | `false` (attr, applied in ctor) |  |  |  | If image watermark size bigger than source image then don't draw it. |
|  | `InterpolationMode` | `ImageInterpolationMode` | `ImageInterpolationMode.HighQualityBicubic` (attr, applied in ctor) |  |  |  |  |
|  | `CompositingMode` | `ImageCompositingMode` | `ImageCompositingMode.SourceOver` (attr, applied in ctor) |  |  |  |  |
|  | `Opacity` | `int` | `100` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `DrawParticles` (`"$type": "DrawParticles"`, folder Drawings)

Source: `$ORIG/ShareX.ImageEffectsLib/Drawings/DrawParticles.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `ImageFolder` | `string` | `""` (attr, applied in ctor) |  | path |  |  |
|  | `ImageCount` | `int` | `1` (attr, applied in ctor) |  |  |  |  |
|  | `Background` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `RandomSize` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `RandomSizeMin` | `int` | `64` (attr, applied in ctor) |  |  |  |  |
|  | `RandomSizeMax` | `int` | `128` (attr, applied in ctor) |  |  |  |  |
|  | `RandomAngle` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `RandomAngleMin` | `int` | `0` (attr, applied in ctor) |  |  |  |  |
|  | `RandomAngleMax` | `int` | `360` (attr, applied in ctor) |  |  |  |  |
|  | `RandomOpacity` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `RandomOpacityMin` | `int` | `0` (attr, applied in ctor) |  |  |  |  |
|  | `RandomOpacityMax` | `int` | `100` (attr, applied in ctor) |  |  |  |  |
|  | `NoOverlap` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `NoOverlapOffset` | `int` | `0` (attr, applied in ctor) |  |  |  |  |
|  | `EdgeOverlap` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `DrawText` (`"$type": "DrawText"`, folder Drawings)

Source: `$ORIG/ShareX.ImageEffectsLib/Drawings/DrawText.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Text` | `string` | `Localization.Strings.ImageEffectDefault_Text_watermark` (ctor) |  |  |  |  |
|  | `Placement` | `ImageContentAlignment` | `ImageContentAlignment.BottomRight` (attr, applied in ctor) |  |  |  |  |
|  | `Offset` | `Point` | `typeof(Point), "5, 5"` (attr, applied in ctor) |  |  |  |  |
|  | `AutoHide` | `bool` | `false` (attr, applied in ctor) |  |  |  | If text watermark size bigger than source image then don't draw it. |
|  | `TextFont` | `ImageFont` | `typeof(ImageFont), "Arial, 11.25pt"` (attr, applied in ctor) |  |  |  |  |
|  | `TextRenderingMode` | `ImageTextRenderingMode` | `ImageTextRenderingMode.SystemDefault` (attr, applied in ctor) |  |  |  |  |
|  | `TextColor` | `Color` | `typeof(Color), "235, 235, 235"` (attr, applied in ctor) |  |  |  |  |
|  | `DrawTextShadow` | `bool` | `true` (attr, applied in ctor) |  |  |  |  |
|  | `TextShadowColor` | `Color` | `typeof(Color), "Black"` (attr, applied in ctor) |  |  |  |  |
|  | `TextShadowOffset` | `Point` | `typeof(Point), "-1, -1"` (attr, applied in ctor) |  |  |  |  |
|  | `CornerRadius` | `int` | `4` (attr, applied in ctor) |  |  |  |  |
|  | `Padding` | `ImageMargins` | `typeof(ImageMargins), "5, 5, 5, 5"` (attr, applied in ctor) |  |  |  |  |
|  | `DrawBorder` | `bool` | `true` (attr, applied in ctor) |  |  |  |  |
|  | `BorderColor` | `Color` | `typeof(Color), "Black"` (attr, applied in ctor) |  |  |  |  |
|  | `BorderSize` | `int` | `1` (attr, applied in ctor) |  |  |  |  |
|  | `DrawBackground` | `bool` | `true` (attr, applied in ctor) |  |  |  |  |
|  | `BackgroundColor` | `Color` | `typeof(Color), "42, 47, 56"` (attr, applied in ctor) |  |  |  |  |
|  | `UseGradient` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `Gradient` | `GradientInfo` | `null` |  |  |  |  |


### Legacy effect `DrawTextEx` (`"$type": "DrawTextEx"`, folder Drawings)

Source: `$ORIG/ShareX.ImageEffectsLib/Drawings/DrawTextEx.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Text` | `string` | `Localization.Strings.ImageEffectDefault_Text` (ctor) |  |  |  |  |
|  | `Placement` | `ImageContentAlignment` | `ImageContentAlignment.TopLeft` (attr, applied in ctor) |  |  |  |  |
|  | `Offset` | `Point` | `typeof(Point), "0, 0"` (attr, applied in ctor) |  |  |  |  |
|  | `Angle` | `int` | `0` (attr, applied in ctor) |  |  |  |  |
|  | `AutoHide` | `bool` | `false` (attr, applied in ctor) |  |  |  | If text size bigger than source image then don't draw it. |
|  | `Font` | `ImageFont` | `typeof(ImageFont), "Arial, 36pt"` (attr, applied in ctor) |  |  |  |  |
|  | `Color` | `Color` | `typeof(Color), "235, 235, 235"` (attr, applied in ctor) |  |  |  |  |
|  | `UseGradient` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `Gradient` | `GradientInfo` | `AddDefaultGradient()` (ctor) |  |  |  |  |
|  | `Outline` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `OutlineSize` | `int` | `5` (attr, applied in ctor) |  |  |  |  |
|  | `OutlineColor` | `Color` | `typeof(Color), "235, 0, 0"` (attr, applied in ctor) |  |  |  |  |
|  | `OutlineUseGradient` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `OutlineGradient` | `GradientInfo` | `AddDefaultGradient()` (ctor) |  |  |  |  |
|  | `Shadow` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `ShadowOffset` | `Point` | `typeof(Point), "0, 5"` (attr, applied in ctor) |  |  |  |  |
|  | `ShadowColor` | `Color` | `typeof(Color), "125, 0, 0, 0"` (attr, applied in ctor) |  |  |  |  |
|  | `ShadowUseGradient` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `ShadowGradient` | `GradientInfo` | `AddDefaultGradient()` (ctor) |  |  |  |  |


### Legacy effect `Blur` (`"$type": "Blur"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/Blur.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Radius` | `int` | `15` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `ColorDepth` (`"$type": "ColorDepth"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/ColorDepth.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `BitsPerChannel` | `int` | `4` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `EdgeDetect` (`"$type": "EdgeDetect"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/EdgeDetect.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `null` |  |  |  | `[DefaultValue("")]` attribute not applied at construction; inherited from `ImageEffect` |


### Legacy effect `Emboss` (`"$type": "Emboss"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/Emboss.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `null` |  |  |  | `[DefaultValue("")]` attribute not applied at construction; inherited from `ImageEffect` |


### Legacy effect `GaussianBlur` (`"$type": "GaussianBlur"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/GaussianBlur.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Radius` | `int` | `15` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `Glow` (`"$type": "Glow"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/Glow.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Size` | `int` | `20` (attr, applied in ctor) |  |  |  |  |
|  | `Strength` | `float` | `1f` (attr, applied in ctor) |  |  |  |  |
|  | `Color` | `Color` | `typeof(Color), "White"` (attr, applied in ctor) |  |  |  |  |
|  | `UseGradient` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `Gradient` | `GradientInfo` | `AddDefaultGradient()` (ctor) |  |  |  |  |
|  | `Offset` | `Point` | `typeof(Point), "0, 0"` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `MatrixConvolution` (`"$type": "MatrixConvolution"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/MatrixConvolution.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `X0Y0` | `int` | `0` (attr, applied in ctor) |  |  |  |  |
|  | `X1Y0` | `int` | `0` (attr, applied in ctor) |  |  |  |  |
|  | `X2Y0` | `int` | `0` (attr, applied in ctor) |  |  |  |  |
|  | `X0Y1` | `int` | `0` (attr, applied in ctor) |  |  |  |  |
|  | `X1Y1` | `int` | `1` (attr, applied in ctor) |  |  |  |  |
|  | `X2Y1` | `int` | `0` (attr, applied in ctor) |  |  |  |  |
|  | `X0Y2` | `int` | `0` (attr, applied in ctor) |  |  |  |  |
|  | `X1Y2` | `int` | `0` (attr, applied in ctor) |  |  |  |  |
|  | `X2Y2` | `int` | `0` (attr, applied in ctor) |  |  |  |  |
|  | `Factor` | `double` | `1.0` (attr, applied in ctor) |  |  |  |  |
|  | `Offset` | `byte` | `(byte)0` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `MeanRemoval` (`"$type": "MeanRemoval"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/MeanRemoval.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `null` |  |  |  | `[DefaultValue("")]` attribute not applied at construction; inherited from `ImageEffect` |


### Legacy effect `Outline` (`"$type": "Outline"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/Outline.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Size` | `int` | `1` (attr, applied in ctor) |  |  |  |  |
|  | `Padding` | `int` | `0` (attr, applied in ctor) |  |  |  |  |
|  | `Color` | `Color` | `typeof(Color), "Black"` (attr, applied in ctor) |  |  |  |  |
|  | `OutlineOnly` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `Pixelate` (`"$type": "Pixelate"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/Pixelate.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Size` | `int` | `10` (attr, applied in ctor) |  |  |  |  |
|  | `BorderSize` | `int` | `0` (attr, applied in ctor) |  |  |  |  |
|  | `BorderColor` | `Color` | `typeof(Color), "Black"` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `RGBSplit` (`"$type": "RGBSplit"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/RGBSplit.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `null` |  |  |  | `[DefaultValue("")]` attribute not applied at construction; inherited from `ImageEffect` |
|  | `OffsetRed` | `Point` | `new Point(-5, 0)` |  |  |  |  |
|  | `OffsetGreen` | `Point` | `default(Point)` |  |  |  | `[DefaultValue(typeof(Point), "0, 0")]` attribute not applied at construction |
|  | `OffsetBlue` | `Point` | `new Point(5, 0)` |  |  |  |  |


### Legacy effect `Reflection` (`"$type": "Reflection"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/Reflection.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Percentage` | `int` | `20` (attr, applied in ctor) |  |  |  | Reflection height size relative to screenshot height.\nValue need to be between 1 to 100. |
|  | `MaxAlpha` | `int` | `255` (attr, applied in ctor) |  |  |  | Reflection transparency start from this value to MinAlpha.\nValue need to be between 0 to 255. |
|  | `MinAlpha` | `int` | `0` (attr, applied in ctor) |  |  |  | Reflection transparency start from MaxAlpha to this value.\nValue need to be between 0 to 255. |
|  | `Offset` | `int` | `0` (attr, applied in ctor) |  |  |  | Reflection start position will be: Screenshot height + Offset |
|  | `Skew` | `bool` | `false` (attr, applied in ctor) |  |  |  | Adding skew to reflection from bottom left to bottom right. |
|  | `SkewSize` | `int` | `25` (attr, applied in ctor) |  |  |  | How much pixel skew left to right. |


### Legacy effect `Shadow` (`"$type": "Shadow"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/Shadow.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Opacity` | `float` | `0.6f` (attr, applied in ctor) |  |  |  | Choose a value between 0.1 and 1.0 |
|  | `Size` | `int` | `10` (attr, applied in ctor) |  |  |  |  |
|  | `Darkness` | `float` | `0f` (attr, applied in ctor) |  |  |  |  |
|  | `Color` | `Color` | `typeof(Color), "Black"` (attr, applied in ctor) |  |  |  |  |
|  | `Offset` | `Point` | `typeof(Point), "0, 0"` (attr, applied in ctor) |  |  |  |  |
|  | `AutoResize` | `bool` | `true` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `Sharpen` (`"$type": "Sharpen"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/Sharpen.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `null` |  |  |  | `[DefaultValue("")]` attribute not applied at construction; inherited from `ImageEffect` |


### Legacy effect `Slice` (`"$type": "Slice"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/Slice.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `MinSliceHeight` | `int` | `10` (attr, applied in ctor) |  |  |  |  |
|  | `MaxSliceHeight` | `int` | `100` (attr, applied in ctor) |  |  |  |  |
|  | `MinSliceShift` | `int` | `0` (attr, applied in ctor) |  |  |  |  |
|  | `MaxSliceShift` | `int` | `10` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `Smooth` (`"$type": "Smooth"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/Smooth.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `null` |  |  |  | `[DefaultValue("")]` attribute not applied at construction; inherited from `ImageEffect` |


### Legacy effect `TornEdge` (`"$type": "TornEdge"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/TornEdge.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Depth` | `int` | `15` (attr, applied in ctor) |  |  |  |  |
|  | `Range` | `int` | `20` (attr, applied in ctor) |  |  |  |  |
|  | `Sides` | `ImageSides` | `ImageSides.Top \| ImageSides.Bottom \| ImageSides.Left \| ImageSides.Right` (attr, applied in ctor) |  |  |  |  |
|  | `CurvedEdges` | `bool` | `true` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `WaveEdge` (`"$type": "WaveEdge"`, folder Filters)

Source: `$ORIG/ShareX.ImageEffectsLib/Filters/WaveEdge.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Depth` | `int` | `15` (attr, applied in ctor) |  |  |  |  |
|  | `Range` | `int` | `20` (attr, applied in ctor) |  |  |  |  |
|  | `Sides` | `ImageSides` | `ImageSides.Top \| ImageSides.Bottom \| ImageSides.Left \| ImageSides.Right` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `AutoCrop` (`"$type": "AutoCrop"`, folder Manipulations)

Source: `$ORIG/ShareX.ImageEffectsLib/Manipulations/AutoCrop.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Sides` | `ImageSides` | `ImageSides.Top \| ImageSides.Bottom \| ImageSides.Left \| ImageSides.Right` (attr, applied in ctor) |  |  |  |  |
|  | `Padding` | `int` | `0` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `Canvas` (`"$type": "Canvas"`, folder Manipulations)

Source: `$ORIG/ShareX.ImageEffectsLib/Manipulations/Canvas.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Margin` | `ImageMargins` | `typeof(ImageMargins), "0, 0, 0, 0"` (attr, applied in ctor) |  |  |  |  |
|  | `MarginMode` | `CanvasMarginMode` | `CanvasMarginMode.AbsoluteSize` (attr, applied in ctor) |  |  |  | How the margin around the canvas will be calculated. |
|  | `Color` | `Color` | `typeof(Color), "Transparent"` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `Crop` (`"$type": "Crop"`, folder Manipulations)

Source: `$ORIG/ShareX.ImageEffectsLib/Manipulations/Crop.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Margin` | `ImageMargins` | `typeof(ImageMargins), "0, 0, 0, 0"` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `Flip` (`"$type": "Flip"`, folder Manipulations)

Source: `$ORIG/ShareX.ImageEffectsLib/Manipulations/Flip.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Horizontally` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |
|  | `Vertically` | `bool` | `false` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `ForceProportions` (`"$type": "ForceProportions"`, folder Manipulations)

Source: `$ORIG/ShareX.ImageEffectsLib/Manipulations/ForceProportions.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `null` |  |  |  | `[DefaultValue("")]` attribute not applied at construction; inherited from `ImageEffect` |
|  | `ProportionalWidth` | `int` | `0` |  |  |  | `[DefaultValue(1)]` attribute not applied at construction |
|  | `ProportionalHeight` | `int` | `0` |  |  |  | `[DefaultValue(1)]` attribute not applied at construction |
|  | `Method` | `ForceProportionsMethod` | `ForceProportionsMethod.Grow` |  |  |  |  |
|  | `GrowFillColor` | `Color` | `Color.Transparent` |  |  |  |  |


### Legacy effect `Resize` (`"$type": "Resize"`, folder Manipulations)

Source: `$ORIG/ShareX.ImageEffectsLib/Manipulations/Resize.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Width` | `int` | `250` (attr, applied in ctor) |  |  |  | Use width as 0 to automatically adjust width to maintain aspect ratio. |
|  | `Height` | `int` | `0` (attr, applied in ctor) |  |  |  | Use height as 0 to automatically adjust height to maintain aspect ratio. |
|  | `Mode` | `ResizeMode` | `ResizeMode.ResizeAll` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `Rotate` (`"$type": "Rotate"`, folder Manipulations)

Source: `$ORIG/ShareX.ImageEffectsLib/Manipulations/Rotate.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Angle` | `float` | `0f` (attr, applied in ctor) |  |  |  | Choose a value between -360 and 360. |
|  | `Upsize` | `bool` | `true` (attr, applied in ctor) |  |  |  | If true, output image will be larger than the input and no clipping will occur. |
|  | `Clip` | `bool` | `false` (attr, applied in ctor) |  |  |  | Upsize must be false for this setting to work. If true, clipping will occur or else image size will be reduced. |


### Legacy effect `RoundedCorners` (`"$type": "RoundedCorners"`, folder Manipulations)

Source: `$ORIG/ShareX.ImageEffectsLib/Manipulations/RoundedCorners.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `CornerRadius` | `int` | `20` (attr, applied in ctor) |  |  |  |  |


### Legacy effect `Scale` (`"$type": "Scale"`, folder Manipulations)

Source: `$ORIG/ShareX.ImageEffectsLib/Manipulations/Scale.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `WidthPercentage` | `float` | `100f` (attr, applied in ctor) |  |  |  | Use width percentage as 0 to maintain aspect ratio by automatically adjusting width. |
|  | `HeightPercentage` | `float` | `0f` (attr, applied in ctor) |  |  |  | Use height percentage as 0 to maintain aspect ratio by automatically adjusting height. |


### Legacy effect `Skew` (`"$type": "Skew"`, folder Manipulations)

Source: `$ORIG/ShareX.ImageEffectsLib/Manipulations/Skew.cs`

| Section | Key | Type | Default (effective) | Secret (rebuild) | Kind | Platform | Notes |
|---|---|---|---|---|---|---|---|
|  | `Enabled` | `bool` | `true` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Name` | `string` | `""` (attr, applied in ctor) |  |  |  | inherited from `ImageEffect` |
|  | `Horizontally` | `int` | `0` (attr, applied in ctor) |  |  |  | How much pixel skew left to right. |
|  | `Vertically` | `int` | `0` (attr, applied in ctor) |  |  |  | How much pixel skew top to bottom. |


## Appendix B · Resolved symbolic defaults

| Default | Value | Source |
|---|---|---|
| `QuickTaskInfo.DefaultPresets` | "Save, Upload, Copy URL" (Save + Upload → Copy URL); "Save, Copy image"; "Save, Copy image file"; "Annotate, Save, Upload, Copy URL"; (separator: no tasks); "Upload, Copy URL"; "Save"; "Copy image"; "Annotate" | `ShareX/QuickTaskInfo.cs:46-57` |
| `NotificationActionButton.CreateDefaultButtons()` | Copy image to clipboard, Annotate image, Pin to screen, Upload | `ShareX/Presentation/Notification/NotificationActionButton.cs:66-72` |
| `ImageEffectPreset.GetDefaultPreset()` | `Canvas { Margin = (0, 0, 0, 30) }`, `DrawText { Offset = (0, 0), UseGradient = true }` | `ShareX.ImageEffectsLib/ImageEffectPreset.cs:70-84` |
| `OCROptions.DefaultServiceLinks` | Google Translate `https://translate.google.com/?sl=auto&tl=en&text={0}&op=translate`; Google Search `https://www.google.com/search?q={0}`; Google Images `https://www.google.com/search?q={0}&tbm=isch`; Bing `https://www.bing.com/search?q={0}`; DuckDuckGo `https://duckduckgo.com/?q={0}`; DeepL `https://www.deepl.com/translator#auto/en/{0}` | `ShareX.Tools/Tools/OCR/OCROptions.cs:39-47` |
| `HotkeyManager.GetDefaultHotkeyList()` | RectangleRegion Ctrl+PrtSc; PrintScreen PrtSc; ActiveWindow Alt+PrtSc; ScreenRecorder Shift+PrtSc; ScreenRecorderGIF Ctrl+Shift+PrtSc (Windows; per-OS table X6) | `ShareX/HotkeyManager.cs:223-231` |
| `ImageEditorOptions.DefaultFavoriteEffects` | `resize_image`, `resize_canvas`, `crop_image`, `auto_crop_image`, `rotate_90_clockwise`, … (full list in the source) | `ShareX.ImageEditor/Integration/ImageEditorOptions.cs:37` |
| `ImageEditorOptions.PrimaryColor` / `SecondaryColor` | ARGB 255,242,60,60 (`#FFF23C3C`) / 255,250,250,250 (`#FFFAFAFA`) | `ImageEditorOptions.cs:34-35` |
| `Annotation.DefaultShadow*` | colour `#80000000`, blur 4, opacity, offset 3 / 3 | `ShareX.ImageEditor/Core/Annotations/Base/Annotation.cs` |
| `ApplicationThemeOptions.DefaultTheme` / `DefaultAccentColorHex` | `"Dark"` / `"#09AAFF"` | `ShareX.Avalonia/Theming/ApplicationThemeOptions.cs:34-35` |
| `AmazonS3Settings.DefaultMultipartConcurrency` | `4` | `ShareX.UploadersLib/FileUploaders/AmazonS3Settings.cs:34` |
| `FileHelpers.ImageFileExtensions` | jpg, jpeg, png, gif, bmp, ico | `ShareX.HelpersLib/Helpers/FileHelpers.cs:42` |
| `FileHelpers.TextFileExtensions` | txt, log, nfo, c, cpp, cc, cxx, h, hpp, hxx, cs, vb, html, htm, xhtml, xht, xml, css, js, php, bat, java, lua, py, pl, cfg, ini, dart, go, gohtml | `FileHelpers.cs:43-44` |
| `TaskSettingsAdvanced.ClipboardContentFormat` | `"$result"` | `ShareX/TaskSettings.cs` |
| `FFmpegCaptureDevice.GDIGrab.Value` / `None.Value` | `"gdigrab"` / `""` (none) | `ShareX.ScreenCaptureLib/ScreenRecording/FFmpegCaptureDevice.cs` |

## Regenerating

Run `python3 docs/review/tools/settings_reference/render.py` (stdlib only; `ORIG` env var overrides the source path). It does: (1) strip comments from every `.cs` under `$ORIG` and index classes, records and enums (first
member = `default`); (2) split each class body into depth-0 members, read attributes, modifiers, type, name,
initializer, accessors and `ShouldSerialize*` methods; (3) apply the stored/not-stored rules above; (4) walk member types
from the roots, following base classes and collection element types, treating `ImageEffect` as polymorphic (Appendix A);
(5) compute effective defaults (initializer → base constructor → own constructor, `ApplyDefaultPropertyValues` applies
`[DefaultValue]` at its position); (6) render. P1-15/P1-16/P1-19 check their schemas against these tables (closure list,
no missing and no extra key).
