# BorderlessWindowWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/BorderlessWindow/BorderlessWindowWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Borderless Window", Width="580", MinWidth="520", SizeToContent="Height", CanResize="False", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Borderless Window"
  - TextBlock · Text="Window"
  - TextBlock · Text="Window list"
  - ComboBox · ItemsSource={Windows} · SelectedItem={SelectedWindow} · PlaceholderText="Select window"
    - ComboBox.ItemTemplate
      - Image · Source={Icon}
      - TextBlock · IsVisible={!HasIcon} · Text=icon:app_window
      - TextBlock · Text={DisplayName}
  - TextBlock · Text="Window title"
  - TextBox · Text={WindowTitle} · PlaceholderText="Enter a window title manually"
  - TextBlock · Text={ErrorMessage} · IsVisible={HasError}
  - TextBlock · Text="Options"
  - TextBlock · Text="Remember window title"
  - ToggleSwitch · IsChecked={RememberWindowTitle}
  - TextBlock · Text="Close after toggling"
  - ToggleSwitch · IsChecked={AutoCloseWindow}
  - TextBlock · Text="Keep taskbar visible"
  - ToggleSwitch · IsChecked={ExcludeTaskbarArea}
  - TextBlock · Text="Toggle again to restore the original border and window size."
  - Button · Command={ToggleCommand} · IsEnabled={CanToggle}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:maximize_2
      - TextBlock · Text="Toggle borderless"
