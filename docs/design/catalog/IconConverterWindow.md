# IconConverterWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/IconConverter/IconConverterWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Icon Converter", Width="860", Height="570", MinWidth="720", MinHeight="500", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Icon Converter"
  - TextBlock · Text="Image"
  - TextBlock · Text={ImagePath}
  - Button · Content="Browse..." · Command={BrowseCommand}
  - TextBlock · Text="Sizes"
  - CheckBox · IsChecked={Is16Selected}
    - TextBlock · Text="16 pixels"
  - CheckBox · IsChecked={Is32Selected}
    - TextBlock · Text="32 pixels"
  - CheckBox · IsChecked={Is48Selected}
    - TextBlock · Text="48 pixels"
  - CheckBox · IsChecked={Is64Selected}
    - TextBlock · Text="64 pixels"
  - CheckBox · IsChecked={Is128Selected}
    - TextBlock · Text="128 pixels"
  - CheckBox · IsChecked={Is256Selected}
    - TextBlock · Text="256 pixels"
  - TextBlock · Text="Bit depth"
  - RadioButton · IsChecked={IsPalette8}
    - TextBlock · Text="8 bits (256 colors)"
  - RadioButton · IsChecked={IsTrueColor32}
    - TextBlock · Text="32 bits (16.7M colors)"
  - StackPanel · IsVisible={!HasImage}
    - TextBlock · Text=icon:file_image
    - TextBlock · Text="Drop an image here"
    - TextBlock · Text="or use Browse to choose a file"
  - Grid · IsVisible={HasImage}
    - Image · Source={PreviewImage}
    - TextBlock · Text={ImageDetails}
  - TextBlock · Text={StatusText}
  - Button · Command={ConvertCommand}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:file_down
      - TextBlock · Text="Convert..."

## User-visible strings in code (`IconConverterWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (SaveIconAsync) `Title = "Save icon as",`
- (SaveIconAsync) `new FilePickerFileType("Icon file") { Patterns = ["*.ico"] }`
