# AnalyzeImageWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/AnalyzeImage/AnalyzeImageWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Analyze image", Width="1000", Height="650", MinWidth="820", MinHeight="560", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Analyze image"
  - TextBlock · Text="Image"
  - TextBlock · Text={ImageDescription} · IsVisible={HasImage}
  - StackPanel · Orientation="Horizontal"
    - Button · Command={SelectRegionCommand} · IsEnabled={IsIdle}
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:crop
        - TextBlock · Text="Select region..."
    - Button · Command={SelectImageCommand} · IsEnabled={IsIdle}
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:image
        - TextBlock · Text="Select image..."
  - Border #PreviewHost
    - Image · Source={PreviewImage}
    - StackPanel · IsVisible={!HasImage}
      - TextBlock · Text=icon:image_up
      - TextBlock · Text="Select or drop an image"
  - TextBlock · Text="Prompt"
  - ComboBox · ItemsSource={PresetPrompts} · SelectedItem={SelectedPreset} · PlaceholderText="Choose a preset prompt"
  - TextBox · Text={Prompt} · AcceptsReturn="True"
  - TextBlock · Text="Result"
  - Button · Command={EditOptionsCommand} · IsEnabled={IsIdle}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:settings
      - TextBlock · Text="Options..."
  - Button · Command={CopyResultCommand} · IsEnabled={HasResult}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:copy
      - TextBlock · Text="Copy all"
  - ProgressBar · IsVisible={IsBusy}
  - TextBox · Text={ResultText} · IsReadOnly="True" · AcceptsReturn="True"
  - StackPanel · IsVisible={HasError}
    - TextBlock · Text=icon:triangle_alert
    - TextBlock · Text={ErrorMessage}
  - TextBlock · Text={ElapsedText}
  - Button · Command={AnalyzeCommand} · IsEnabled={CanAnalyze}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:sparkles
      - TextBlock · Text="Analyze image"

## User-visible strings in code (`AnalyzeImageWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (SelectImageAsync) `Title = "Select image",`
