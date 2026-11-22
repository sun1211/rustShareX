# ImageThumbnailerWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/ImageThumbnailer/ImageThumbnailerWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Image Thumbnailer", Width="900", Height="590", MinWidth="760", MinHeight="520", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Image Thumbnailer"
  - Button · Command={AddCommand}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:plus
      - TextBlock · Text="Add..."
  - Button · Command={RemoveCommand} · IsEnabled={CanRemove}
    - TextBlock · Text=icon:trash_2
  - TextBlock · Text={ImageCountText}
  - ListBox #ImagesList · ItemsSource={Images} · SelectedItem={SelectedImage} · SelectionMode="Multiple"
    - ListBox.ItemTemplate
      - TextBlock · Text=icon:image
      - TextBlock · Text={.}
  - StackPanel · IsVisible={!HasImages}
    - TextBlock · Text=icon:square_dashed
    - TextBlock · Text="Drop images here or use the Add button"
  - TextBlock · Text="Thumbnail size"
  - TextBlock · Text="Width"
  - NumericUpDown · Minimum="1" · Maximum="10000" · Value={Width}
  - TextBlock · Text="Height"
  - NumericUpDown · Minimum="1" · Maximum="10000" · Value={Height}
  - TextBlock · Text="JPEG quality"
  - Slider · Minimum="0" · Maximum="100" · Value={Quality}
  - TextBlock · Text={Quality}
  - TextBlock · Text="Output"
  - TextBlock · Text="File name template"
  - TextBox · Text={OutputFileName} · PlaceholderText="$filename_th"
  - TextBlock · Text={OutputFolderPath}
  - Button · Command={BrowseOutputFolderCommand} · Content="Browse..."
  - Border · IsVisible={HasMessage}
    - TextBlock · Text={Message}
  - Button · Command={GenerateCommand} · IsEnabled={CanGenerate}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:images
      - TextBlock · Text="Generate thumbnails"

## User-visible strings in code (`ImageThumbnailerWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (SelectFilesAsync) `Title = "Add images",`
- (SelectOutputFolderAsync) `Title = "Choose output folder",`
