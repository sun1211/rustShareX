# InspectWindowWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/InspectWindow/InspectWindowWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Inspect Window", Width="940", Height="650", MinWidth="800", MinHeight="540", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Inspect Window"
  - Button · Click="OnPickWindowClick"
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:scan
      - TextBlock · Text="Pick window"
  - Button · Click="OnPickControlClick"
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:mouse_pointer_2
      - TextBlock · Text="Pick control"
  - ComboBox · ItemsSource={Windows} · SelectedItem={SelectedListItem} · PlaceholderText="Select window"
    - ComboBox.ItemTemplate
      - Image · Source={Icon}
      - TextBlock · IsVisible={!HasIcon} · Text=icon:app_window
      - TextBlock · Text={DisplayName}
  - Image · Source={SelectedIcon}
  - TextBlock · IsVisible={!HasSelectedIcon} · Text=icon:app_window
  - TextBlock · Text={SelectedTitle}
  - TextBlock · Text={SelectedSubtitle}
  - Border · IsVisible={HasSelection}
    - TextBlock · Text={SelectedType}
  - Border · IsVisible={IsTopLevelWindow}
    - TextBlock · Text="Window settings"
    - ToggleSwitch · IsChecked={IsTopMost}
    - TextBlock · Text="Opacity"
    - TextBlock · Text={Opacity}
    - Slider · Minimum="10" · Maximum="100" · Value={Opacity}
  - TextBlock · Text="Window information"
  - Button · Click="OnCopyClick" · IsEnabled={HasSelection}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:copy
      - TextBlock · Text="Copy all"
  - Button · Command={RefreshCommand} · IsEnabled={CanRefresh}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:refresh_cw
      - TextBlock · Text="Refresh"
  - ScrollViewer · IsVisible={HasSelection}
    - ItemsControl · ItemsSource={Details}
      - ItemsControl.ItemTemplate
        - TextBlock · Text={Name}
        - TextBox · Text={Value} · IsReadOnly="True" · AcceptsReturn="True"
  - StackPanel · IsVisible={!HasSelection}
    - TextBlock · Text=icon:scan_search
    - TextBlock · Text="Pick a target to inspect its window properties"
