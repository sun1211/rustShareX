# FileExistWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/FileExist/FileExistWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - How should the file be saved?", Width="580", SizeToContent="Height", CanResize="False", Topmost="True", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - How should the file be saved?"
  - TextBlock · Text=icon:triangle_alert
  - TextBlock · Text="A file with this name already exists"
  - TextBlock · Text="Choose a new file name or select how ShareX should continue."
  - TextBlock · Text=icon:file
  - TextBlock #ExistingPathText
  - TextBlock · Text="New file name"
  - TextBox #NewNameTextBox
  - Button #NewNameButton · Click="OnUseNewNameClick"
    - TextBlock · Text=icon:pencil
    - TextBlock #NewNameActionTitle
    - TextBlock #NewNameFileText
  - Button #OverwriteButton · Click="OnOverwriteClick"
    - TextBlock · Text=icon:file
    - TextBlock #OverwriteActionTitle
    - TextBlock #OverwriteFileText
  - Button #UniqueNameButton · Click="OnUseUniqueNameClick"
    - TextBlock · Text=icon:copy_plus
    - TextBlock #UniqueNameActionTitle
    - TextBlock #UniqueNameFileText
  - Button · Click="OnCancelClick"
    - TextBlock · Text=icon:x
    - TextBlock #CancelActionTitle

## User-visible strings in code (`FileExistWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `NewNameActionTitle.Text = "Use new name";`
- (None) `OverwriteActionTitle.Text = "Overwrite";`
- (None) `UniqueNameActionTitle.Text = "Use unique name";`
- (None) `CancelActionTitle.Text = "Cancel";`
