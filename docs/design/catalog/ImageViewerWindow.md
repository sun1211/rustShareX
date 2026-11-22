# ImageViewerWindow (control outline)

Generated from `$ORIG/ShareX.HelpersLib/Presentation/ImageViewer/ImageViewerWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Image viewer", WindowState="FullScreen", CanResize="False", Topmost="True"

- Window · Title="ShareX - Image viewer"
  - Image #PreviewImage · Source={CurrentImage}
  - Border · IsVisible={HasImage}
    - TextBlock · Text={StatusText}
  - Button · IsVisible={CanNavigateLeft} · Click="OnPreviousClick"
    - TextBlock · Text=icon:chevron_left
  - Button · IsVisible={CanNavigateRight} · Click="OnNextClick"
    - TextBlock · Text=icon:chevron_right

## User-visible strings in code (`ImageViewerWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (Initialize) `Title = "ShareX - Image viewer";`
- (SelectImageAsync) `Title = "Open image",`
