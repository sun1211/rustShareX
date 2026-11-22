# ImageCombinerWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/ImageCombiner/ImageCombinerWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Image Combiner", Width="980", Height="650", MinWidth="820", MinHeight="560", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Image Combiner"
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
  - TextBlock · Text="Layout"
  - TextBlock · Text="Orientation"
  - StackPanel · Orientation="Horizontal"
    - RadioButton · IsChecked={IsHorizontal}
      - TextBlock · Text="Horizontal"
    - RadioButton · IsChecked={IsVertical}
      - TextBlock · Text="Vertical"
  - TextBlock · Text="Alignment"
  - ComboBox · ItemsSource={AlignmentOptions} · SelectedIndex={SelectedAlignmentIndex}
  - TextBlock · Text="Spacing"
  - NumericUpDown · Minimum="0" · Maximum="1000" · Value={Space}
  - TextBlock · Text="Wrap after"
  - NumericUpDown · Minimum="0" · Maximum="1000" · Value={WrapAfter}
  - CheckBox · IsChecked={AutoFillBackground}
    - TextBlock · Text="Auto fill background"
  - Image · Source={PreviewImage}
  - StackPanel · IsVisible={!HasPreview}
    - TextBlock · Text=icon:images
    - TextBlock · Text="Add at least two images to preview"
  - Button · Command={CombineCommand} · IsEnabled={CanCombine}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:combine
      - TextBlock · Text="Combine images"

## User-visible strings in code (`ImageCombinerWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (SelectFilesAsync) `Title = "Add images",`
