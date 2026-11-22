# BackgroundRemoverWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/BackgroundRemover/BackgroundRemoverWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Background Remover", Width="1080", Height="720", MinWidth="760", MinHeight="520", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Background Remover"
  - TextBlock · Text="Image"
  - TextBlock · Text={ImagePath}
  - Button · Content="Browse..." · Command={BrowseImageCommand}
  - TextBlock · Text="Models"
  - ComboBox · ItemsSource={AvailableModels} · SelectedItem={SelectedModel} · IsEnabled={!IsProcessing} · ToolTip.Tip="Background removal model"
  - Button · Command={RefreshModelsCommand} · ToolTip.Tip="Refresh models"
    - TextBlock · Text=icon:refresh_cw
  - Button · Command={OpenModelsFolderCommand} · ToolTip.Tip="Open models folder"
    - TextBlock · Text=icon:folder_open
  - Button · Command={OpenBackgroundRemoverGuideCommand} · ToolTip.Tip="Open guide page..."
    - TextBlock · Text=icon:circle_help
  - TextBlock · Text="Device"
  - ComboBox · ItemsSource={AvailableDevices} · SelectedItem={SelectedDevice} · IsEnabled={!IsProcessing} · ToolTip.Tip="Processing device"
    - ComboBox.ItemTemplate
      - TextBlock · Text={Converter={StaticResource LocalizedDisplayConverter}
  - Button · Content="Remove Background" · Command={RemoveBackgroundCommand}
  - TextBlock · Text="Select an image to preview it here." · IsVisible={!HasImage}
  - ImageComparisonSlider · IsVisible={HasImage}
  - StackPanel · Orientation="Horizontal"
    - Button · Command={SaveCommand}
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:save
        - TextBlock · Text="Save"
    - Button · Command={SaveAsCommand}
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:save_all
        - TextBlock · Text="Save as..."
  - Border · IsVisible={IsNotificationVisible}
    - TextBlock · Text={NotificationIcon} · IsVisible={HasNotificationIcon}
    - TextBlock · Text={NotificationMessage}

## User-visible strings in code (`BackgroundRemoverWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (SaveImageAsAsync) `Title = "Save image as",`
