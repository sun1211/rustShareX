# PinToScreenOptionsWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/PinToScreen/PinToScreenOptionsWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Pin to Screen options", Width="760", Height="560", MinWidth="700", MinHeight="520", WindowStartupLocation="CenterOwner"

- Window · Title="ShareX - Pin to Screen options"
  - TextBlock · Text="Size and opacity"
  - TextBlock · Text="Initial scale"
  - NumericUpDown · Minimum="20" · Maximum="500" · Value={InitialScale}
  - TextBlock · Text="Scale step"
  - NumericUpDown · Minimum="1" · Maximum="100" · Value={ScaleStep}
  - TextBlock · Text="Initial opacity"
  - NumericUpDown · Minimum="10" · Maximum="100" · Value={InitialOpacity}
  - TextBlock · Text="Opacity step"
  - NumericUpDown · Minimum="1" · Maximum="90" · Value={OpacityStep}
  - TextBlock · Text="High quality scaling"
  - ToggleSwitch · IsChecked={HighQualityScale}
  - TextBlock · Text="Placement"
  - TextBlock · Text="Default position"
  - ComboBox · ItemsSource={Placements} · SelectedItem={SelectedPlacement}
  - TextBlock · Text="Screen edge offset"
  - NumericUpDown · Minimum="0" · Maximum="300" · Value={PlacementOffset}
  - TextBlock · Text="Keep center while resizing"
  - ToggleSwitch · IsChecked={KeepCenterLocation}
  - TextBlock · Text="Appearance"
  - TextBlock · Text="Always on top"
  - ToggleSwitch · IsChecked={TopMost}
  - TextBlock · Text="Window shadow"
  - ToggleSwitch · IsChecked={Shadow}
  - TextBlock · Text="Image border"
  - ToggleSwitch · IsChecked={Border}
  - Grid · IsEnabled={Border}
    - TextBlock · Text="Border size"
    - NumericUpDown · Minimum="1" · Maximum="30" · Value={BorderSize}
    - Button · ToolTip.Tip="Border color"
      - Button.Flyout
        - Flyout
          - ColorView
  - TextBlock · Text="Background color"
  - Button · ToolTip.Tip="Background color"
    - Button.Flyout
      - Flyout
        - ColorView
  - TextBlock · Text="Minimized preview"
  - TextBlock · Text="Preview size"
  - NumericUpDown · Minimum="1" · Maximum="1000" · Value={MinimizeWidth}
  - TextBlock · Text="×"
  - NumericUpDown · Minimum="1" · Maximum="1000" · Value={MinimizeHeight}
  - TextBlock · Text="Mouse wheel changes scale, Ctrl + mouse wheel changes opacity."
  - Button · Content="Save" · Command={SaveCommand}
  - Button · Content="Cancel" · Command={CancelCommand}
