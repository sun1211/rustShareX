# PrintWindow (control outline)

Generated from `$ORIG/ShareX.HelpersLib/Presentation/Print/PrintWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Print options", Width="470", SizeToContent="Height", CanResize="False", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterOwner"

- Window · Title="ShareX - Print options"
  - TextBlock · Text=icon:printer
  - TextBlock · Text="Print options"
  - TextBlock · Text="Configure image placement and scaling."
  - TextBlock #MarginLabel · Text="Margin:"
  - NumericUpDown #MarginInput · Minimum="0" · Maximum="1000" · Increment="1"
  - TextBlock · Text="px"
  - CheckBox #AutoRotateCheckBox · Content="Auto rotate image"
  - CheckBox #AutoScaleCheckBox · Content="Auto scale image"
  - CheckBox #AllowEnlargeCheckBox · Content="Allow image to enlarge"
  - CheckBox #CenterImageCheckBox · Content="Center image position"
  - Button #PreviewButton · Content="Preview..." · Click="OnPreviewClick"
  - Button #PrintButton · Click="OnPrintClick"
  - Button #CancelButton · Click="OnCancelClick"

## User-visible strings in code (`PrintWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `PrintButton.Content = "Print";`
- (None) `CancelButton.Content = "Cancel";`
- (None) `PrintButton.Content = "Print" +`
- (None) `CancelButton.Content = "Cancel";`
