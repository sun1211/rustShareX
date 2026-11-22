# PinToScreenStartupWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/PinToScreen/PinToScreenStartupWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Pin to Screen", Width="560", SizeToContent="Height", CanResize="False", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Pin to Screen"
  - TextBlock · Text="Choose an image"
  - TextBlock · Text="Pin an image above your other windows for quick reference."
  - Button · Command={CaptureRegionCommand} · IsEnabled={IsIdle}
    - TextBlock · Text=icon:scan
    - TextBlock · Text="Select region..."
  - Button · Command={FromClipboardCommand} · IsEnabled={IsIdle}
    - TextBlock · Text=icon:clipboard_paste
    - TextBlock · Text="From clipboard"
  - Button · Command={FromFileCommand} · IsEnabled={IsIdle}
    - TextBlock · Text=icon:folder_open
    - TextBlock · Text="Select image..."
  - TextBlock · Text={ErrorMessage} · IsVisible={HasError}
