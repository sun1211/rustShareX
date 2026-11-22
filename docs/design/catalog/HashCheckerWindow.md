# HashCheckerWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/HashChecker/HashCheckerWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Hash Checker", Width="700", MinWidth="700", SizeToContent="Height", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Hash Checker"
  - TextBlock · Text="Files"
  - CheckBox · IsChecked={CompareTwoFiles} · IsEnabled={IsIdle}
    - TextBlock · Text="Compare two files"
  - TextBlock · Text="File"
  - TextBox · Text={FirstFilePath} · PlaceholderText="Choose a file or drop it here" · IsEnabled={IsIdle}
  - Button · Content="Browse..." · Command={BrowseFirstFileCommand} · IsEnabled={IsIdle}
  - Border #SecondFileDropZone · IsVisible={CompareTwoFiles}
    - TextBlock · Text="Second file"
    - TextBox · Text={SecondFilePath} · PlaceholderText="Choose a second file or drop it here" · IsEnabled={IsIdle}
    - Button · Content="Browse..." · Command={BrowseSecondFileCommand} · IsEnabled={IsIdle}
  - TextBlock · Text="Hash type"
  - ComboBox · ItemsSource={x:Static vm:HashCheckerViewModel.Algorithms} · SelectedItem={SelectedAlgorithm} · IsEnabled={IsIdle}
    - ComboBox.ItemTemplate
      - TextBlock · Text={DisplayName}
  - ProgressBar · Minimum="0" · Maximum="100" · Value={Progress} · IsVisible={IsWorking}
  - Button · Command={CheckCommand} · IsEnabled={CanCheck} · IsVisible={IsIdle}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:search_check
      - TextBlock · Text="Check"
  - Button · Command={StopCommand} · IsVisible={IsWorking}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:square_stop
      - TextBlock · Text="Stop"
  - TextBlock · Text="Results"
  - TextBlock · Text={ResultLabel}
  - TextBox · Text={ResultHash} · IsReadOnly="True" · PlaceholderText="Calculated hash will appear here"
  - TextBlock · Text={TargetLabel}
  - TextBox · Text={TargetHash} · IsReadOnly={CompareTwoFiles} · PlaceholderText="Paste a hash to compare"
  - Border · IsVisible={HashesMatch}
  - Border · IsVisible={HashesDiffer}
