# DownloaderWindow (control outline)

Generated from `$ORIG/ShareX.HelpersLib/Presentation/UpdateChecker/DownloaderWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - File downloader", Width="560", Height="310", MinWidth="480", MinHeight="280", CanResize="False", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - File downloader"
  - TextBlock · Text=icon:download
  - TextBlock · Text="File downloader"
  - TextBlock · Text="Download ShareX updates and other required files."
  - TextBlock #FileNameText
  - TextBlock #StatusText
  - TextBlock #ProgressText
  - ProgressBar #DownloadProgress · Minimum="0" · Maximum="100" · Value="0"
  - Button #ActionButton · Click="OnActionClick"

## User-visible strings in code (`DownloaderWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (DownloaderInstallEventHandler) `FileNameText.Text = Helpers.SafeStringFormat("Filename: {0}", FileName);`
- (DownloaderInstallEventHandler) `ActionButton.Content = "Download";`
- (DownloaderInstallEventHandler) `ChangeStatus("Waiting...");`
- (Install) `"Windows could not verify a valid digital signature for the downloaded installer. The file may have been modified or may not be an official ShareX installer.  Do you still want to run it?",`
- (Install) `"Invalid digital signature",`
- (StartDownloadAsync) `ActionButton.Content = "Cancel";`
- (StartDownloadAsync) `ChangeStatus("Getting file size...");`
- (StartDownloadAsync) `ChangeStatus("Download completed.");`
- (StartDownloadAsync) `ActionButton.Content = "Install";`
- (OnFileSizeReceived) `ChangeStatus("Downloading...");`
- (UpdateProgress) `ProgressText.Text = $@"{"Progress"}: {_fileDownloader.DownloadPercentage:0.0}%`
- (UpdateProgress) `{"Download speed"}: {((long)_fileDownloader.DownloadSpeed).ToSizeString()}/s`
- (UpdateProgress) `{"File size"}: {_fileDownloader.DownloadedSize.ToSizeString()} / {_fileDownloader.FileSize.ToSizeString()}";`
- (ChangeStatus) `void Update() => StatusText.Text = Helpers.SafeStringFormat("Status: {0}", status);`
