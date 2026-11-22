# YouTubeVideoOptionsWindow (control outline)

Generated from `$ORIG/ShareX.UploadersLib/Presentation/YouTube/YouTubeVideoOptionsWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - YouTube video options", Width="600", Height="460", MinWidth="500", MinHeight="380", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - YouTube video options"
  - ThemeVariantScope
    - TextBlock · Text="Title"
    - TextBox #TitleTextBox · PlaceholderText="Video title"
    - TextBlock · Text="Description"
    - TextBox #DescriptionTextBox · AcceptsReturn="True"
    - TextBlock · Text="Visibility"
    - ComboBox #VisibilityComboBox
    - StackPanel · Orientation="Horizontal"
      - Button · Content="OK" · Click="OnConfirmClick"
      - Button · Content="Cancel" · Click="OnCancelClick"
