# UpdateMessageWindow (control outline)

Generated from `$ORIG/ShareX.HelpersLib/Presentation/UpdateChecker/UpdateMessageWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Width="400", MinWidth="300", SizeToContent="Height", Background={DynamicResource ShareX.Brush.Background.Main}, CanResize="False", WindowStartupLocation="CenterScreen"

- Window
  - TextBlock · Text=icon:download
  - TextBlock · Text={HeaderText}
  - TextBlock · Text={MessageText}
  - HyperlinkButton · Content="View changelog" · IsVisible={ShowChangelog} · Click="OnViewChangelogClick"
  - StackPanel · Orientation="Horizontal"
    - Button · Content={YesText} · Click="OnYesClick"
    - Button · Content={NoText} · Click="OnNoClick"

## User-visible strings in code (`UpdateMessageWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `public string HeaderText => "ShareX update is available";`
- (None) `public string DialogTitle => "Update is available";`
- (None) `public string YesText => "Yes";`
- (None) `public string NoText => "No";`
- (BuildMessage) `? "Would you like to download it?"`
- (BuildMessage) `: "Would you like to download and install it?");`
- (BuildMessage) `text.Append("Current version");`
- (BuildMessage) `text.Append("Latest version");`
- (BuildMessage) `text.Append($" ({"Pre-release"})");`
