# AnimatedGifMakerWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/AnimatedGifMaker/AnimatedGifMakerWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="Animated GIF maker", Width="1120", Height="650", MinWidth="900", MinHeight="560", WindowStartupLocation="CenterScreen"

- Window · Title="Animated GIF maker"
  - Button · Command={AddCommand}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:plus
      - TextBlock · Text="Add..."
  - Button · Command={RemoveCommand} · IsEnabled={CanRemove}
    - TextBlock · Text=icon:trash_2
  - Button · Command={MoveUpCommand} · IsEnabled={CanMoveUp}
    - TextBlock · Text=icon:arrow_up
  - Button · Command={MoveDownCommand} · IsEnabled={CanMoveDown}
    - TextBlock · Text=icon:arrow_down
  - TextBlock · Text={ImageCountText}
  - ListBox #ImagesList · ItemsSource={Images} · SelectedItem={SelectedImage} · SelectionMode="Multiple"
    - ListBox.ItemTemplate
      - TextBlock · Text=icon:image
      - TextBlock · Text={.}
  - StackPanel · IsVisible={!HasImages}
    - TextBlock · Text=icon:square_dashed
    - TextBlock · Text="Drop images here or use the Add button"
  - TextBlock · Text="Animation"
  - TextBlock · Text="Frame delay"
  - NumericUpDown · Minimum="10" · Maximum="60000" · Increment="100" · Value={Delay}
  - TextBlock · Text={FrameDelayUnit}
  - CheckBox · IsChecked={Loop} · Content="Loop animation"
  - TextBlock · Text="Repeat count"
  - NumericUpDown · Minimum="0" · Maximum="65535" · Value={RepeatCount} · IsEnabled={Loop}
  - TextBlock · Text="0 repeats forever."
  - Border · IsVisible={HasOutput}
    - TextBlock · Text="Output"
    - TextBlock · Text={OutputFilePath}
    - Button · Command={OpenOutputCommand}
      - TextBlock · Text=icon:folder_open
  - Border · IsVisible={HasMessage}
    - TextBlock · Text={Message}
  - TextBlock · Text="Preview"
  - TextBlock · Text={PreviewInfoText}
  - ProgressBar · IsVisible={IsPreviewLoading}
  - Image · Source={PreviewImage}
  - StackPanel · IsVisible={!HasPreview}
    - TextBlock · Text=icon:film
    - TextBlock · Text="Add at least two images to preview the animation."
  - Button · Command={CreateCommand} · IsEnabled={CanCreate}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:film
      - TextBlock · Text="Create GIF..."

## User-visible strings in code (`AnimatedGifMakerWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (SelectFilesAsync) `Title = "Add images",`
- (SelectOutputFileAsync) `Title = "Save animated GIF",`
- (SelectOutputFileAsync) `new FilePickerFileType("GIF images")`
