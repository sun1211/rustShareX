# OCRWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/OCR/OCRWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Optical character recognition", Width="940", Height="600", MinWidth="780", MinHeight="540", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Optical character recognition"
  - StackPanel · Orientation="Horizontal"
    - Button · Command={SelectRegionCommand} · IsEnabled={IsIdle}
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:crop
        - TextBlock · Text="Select region..."
    - Button · Command={SelectImageCommand} · IsEnabled={IsIdle}
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:image
        - TextBlock · Text="Select image..."
  - TextBlock · Text="Recognition"
  - TextBlock · Text="Language"
  - ComboBox · ItemsSource={Languages} · SelectedItem={SelectedLanguage} · IsEnabled={HasLanguages}
    - ComboBox.ItemTemplate
      - TextBlock · Text={DisplayName}
  - Button · Command={OpenHelpCommand} · ToolTip.Tip="OCR help"
    - TextBlock · Text=icon:circle_help
  - TextBlock · Text="Scale factor"
  - NumericUpDown · Minimum="1" · Maximum="4" · Increment="0.5" · Value={ScaleFactor}
  - TextBlock · Text="Single line"
  - ToggleSwitch · IsChecked={SingleLine}
  - TextBlock · Text="Copy recognized text automatically"
  - ToggleSwitch · IsChecked={AutoCopy}
  - TextBlock · Text="Services"
  - ComboBox · ItemsSource={ServiceLinks} · SelectedItem={SelectedServiceLink} · IsEnabled={HasServices}
  - Button · Command={EditServicesCommand} · ToolTip.Tip="Edit services"
    - TextBlock · Text=icon:settings
  - TextBlock · Text="Close after opening"
  - ToggleSwitch · IsChecked={CloseAfterOpeningService}
  - Button · Command={OpenServiceCommand} · IsEnabled={CanUseResult}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:external_link
      - TextBlock · Text="Open service..."
  - TextBlock · Text="Result"
  - Button · Command={CopyAllCommand} · IsEnabled={CanUseResult}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:copy
      - TextBlock · Text="Copy all"
  - ProgressBar · IsVisible={IsBusy}
  - TextBox · Text={ResultText} · AcceptsReturn="True" · IsEnabled={IsIdle}
  - StackPanel · IsVisible={HasError}
    - TextBlock · Text=icon:triangle_alert
    - TextBlock · Text={ErrorMessage}
  - Grid · IsVisible={IsEditingServices}
    - TextBlock · Text="Edit services"
    - StackPanel · Orientation="Horizontal"
      - Button · Command={NewServiceCommand}
        - StackPanel · Orientation="Horizontal"
          - TextBlock · Text=icon:plus
          - TextBlock · Text="New"
      - Button · Command={RemoveServiceCommand} · IsEnabled={HasEditingService}
        - StackPanel · Orientation="Horizontal"
          - TextBlock · Text=icon:trash_2
          - TextBlock · Text="Remove"
      - Button · Command={ResetServicesCommand}
        - StackPanel · Orientation="Horizontal"
          - TextBlock · Text=icon:rotate_ccw
          - TextBlock · Text="Reset"
    - ComboBox · ItemsSource={ServiceLinks} · SelectedItem={EditingServiceLink} · PlaceholderText="Select a service"
    - TextBlock · Text="Name"
    - TextBox · Text={EditingServiceLink.Name} · IsEnabled={HasEditingService}
    - TextBlock · Text="URL"
    - TextBox · Text={EditingServiceLink.Url} · IsEnabled={HasEditingService} · PlaceholderText="Use {0} where the recognized text belongs"
    - Button · Content="Close" · Command={CloseServiceEditorCommand}

## User-visible strings in code (`OCRWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (SelectImageAsync) `Title = "Select image",`
