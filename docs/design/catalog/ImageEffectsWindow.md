# ImageEffectsWindow (control outline)

Generated from `$ORIG/ShareX.ImageEffectsLib/Presentation/ImageEffectsWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title={WindowTitle}, Width="1180", Height="760", MinWidth="1040", MinHeight="620", WindowStartupLocation="CenterScreen"

- Window · Title={WindowTitle}
  - TextBlock · Text="Presets"
  - Button · Command={NewPresetCommand} · ToolTip.Tip="New preset"
    - TextBlock · Text=icon:plus
  - Button · Command={RemovePresetCommand} · IsEnabled={HasSelectedPreset} · ToolTip.Tip="Remove preset"
    - TextBlock · Text=icon:minus
  - Button · Command={DuplicatePresetCommand} · IsEnabled={HasSelectedPreset} · ToolTip.Tip="Duplicate preset"
    - TextBlock · Text=icon:copy
  - Button · Command={MovePresetUpCommand} · IsEnabled={HasSelectedPreset} · ToolTip.Tip="Move up"
    - TextBlock · Text=icon:arrow_up
  - Button · Command={MovePresetDownCommand} · IsEnabled={HasSelectedPreset} · ToolTip.Tip="Move down"
    - TextBlock · Text=icon:arrow_down
  - ComboBox · ItemsSource={Presets} · SelectedItem={SelectedPreset}
    - ComboBox.ItemTemplate
      - TextBlock · Text={DisplayName}
  - TextBox · Text={PresetName} · PlaceholderText="Preset name" · IsEnabled={HasSelectedPreset}
  - TextBlock · Text="Effects"
  - Button · Command={RefreshPreviewCommand} · ToolTip.Tip="Refresh preview"
    - TextBlock · Text=icon:refresh_cw
  - TextBox · Text={EffectName} · PlaceholderText="Custom effect name" · IsEnabled={HasSelectedEffect}
  - ListBox · ItemsSource={Effects} · SelectedItem={SelectedEffect}
    - ListBox.ItemTemplate
      - CheckBox · IsChecked={Enabled}
      - TextBlock · Text={DisplayName}
  - Button · Click="OnAddEffectClick" · IsEnabled={HasSelectedPreset} · ToolTip.Tip="Add effect"
    - TextBlock · Text=icon:plus
  - Button · Command={RemoveEffectCommand} · IsEnabled={HasSelectedEffect} · ToolTip.Tip="Remove effect"
    - TextBlock · Text=icon:minus
  - Button · Command={DuplicateEffectCommand} · IsEnabled={HasSelectedEffect} · ToolTip.Tip="Duplicate effect"
    - TextBlock · Text=icon:copy
  - Button · Command={MoveEffectUpCommand} · IsEnabled={HasSelectedEffect} · ToolTip.Tip="Move up"
    - TextBlock · Text=icon:arrow_up
  - Button · Command={MoveEffectDownCommand} · IsEnabled={HasSelectedEffect} · ToolTip.Tip="Move down"
    - TextBlock · Text=icon:arrow_down
  - Button · Click="OnClearEffectsClick" · IsEnabled={HasSelectedPreset} · ToolTip.Tip="Clear effects"
    - TextBlock · Text=icon:eraser
  - ImageEffectOptionsPanel #EffectOptionsPanel
  - Image · Source={Preview}
  - ProgressBar · IsVisible={IsBusy}
  - Border · IsVisible={HasError}
    - TextBlock · Text={ErrorMessage}
  - StackPanel · Orientation="Horizontal"
    - Button · Command={LoadFileCommand} · IsVisible={IsToolMode}
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:folder_open
        - TextBlock · Text="Open image..."
    - Button · Command={LoadClipboardCommand} · IsVisible={IsToolMode}
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:clipboard_paste
        - TextBlock · Text="Load from clipboard"
    - Button · Command={PackagePresetCommand} · IsEnabled={HasSelectedPreset}
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:package
        - TextBlock · Text="Package preset..."
    - Button · Command={OpenHelpCommand}
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:external_link
        - TextBlock · Text="Image effects page..."
  - Button · Command={SaveCommand} · IsVisible={IsToolMode}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:save
      - TextBlock · Text="Save image..."
  - Button · Command={UploadCommand} · IsVisible={IsToolMode}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:upload
      - TextBlock · Text="Upload image"
  - Button · Command={AcceptCommand} · IsVisible={IsEditorMode} · Content="Continue"
  - Button · Command={CancelCommand} · Content={CloseButtonText}

## User-visible strings in code (`ImageEffectsWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (OnClearEffectsClick) `if (await new ImageEffectsConfirmationWindow("Clear all effects from the selected preset?").ShowDialog<bool>(this))`
- (OnPreviewPointerPressed) `? "Image effects preview"`
