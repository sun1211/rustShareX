# StartScreenWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/StartScreen/StartScreenWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title={WindowTitle}, Width="1000", Height="720", MinWidth="840", MinHeight="580", CanResize="True", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window · Title={WindowTitle}
  - ThemeVariantScope
    - Ellipse
    - Ellipse
    - Ellipse
    - TextBlock · Text={WelcomeTitle}
    - TextBlock · Text={WelcomeSubtitle}
    - TextBlock · Text=icon:camera
    - TextBlock · Text={CaptureFeature}
    - TextBlock · Text=icon:wand_sparkles
    - TextBlock · Text={AutomateFeature}
    - TextBlock · Text=icon:zap
    - TextBlock · Text={ShareFeature}
    - TextBlock · Text={PlatformNote}
    - TextBlock · Text={PersonalizeTitle}
    - TextBlock · Text={PersonalizeSubtitle}
    - TextBlock · Text=icon:languages
    - TextBlock · Text={LanguageLabel}
    - ComboBox · ItemsSource={LanguageOptions} · SelectedItem={SelectedLanguage}
      - ComboBox.ItemTemplate
        - StackPanel · Orientation="Horizontal"
          - TextBlock · Text={IconGlyph}
          - Image · Source={Flag}
          - TextBlock · Text={DisplayName}
    - TextBlock · Text=icon:rocket
    - TextBlock · Text={StartWithWindowsText}
    - ToggleSwitch · IsEnabled={StartWithWindowsEnabled} · IsChecked={StartWithWindows}
    - TextBlock · Text=icon:monitor
    - TextBlock · Text={FollowSystemThemeLabel}
    - ToggleSwitch · IsChecked={UseSystemTheme}
    - TextBlock · Text=icon:sun_moon
    - TextBlock · Text={ThemeLabel}
    - ComboBox · IsEnabled={CanEditTheme} · ItemsSource={ThemeOptions} · SelectedItem={SelectedTheme}
      - ComboBox.ItemTemplate
        - TextBlock · Text={DisplayName}
    - TextBlock · Text=icon:palette
    - TextBlock · Text={FollowSystemAccentColorLabel}
    - ToggleSwitch · IsChecked={UseSystemAccentColor}
    - TextBlock · Text=icon:swatch_book
    - TextBlock · Text={AccentColorLabel}
    - ColorPickerDropdown · IsEnabled={CanEditAccentColor}
    - TextBlock · Text={SettingsNote}
    - Button · Click="OnGetStartedClick"
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text={GetStartedText}
        - TextBlock · Text=icon:arrow_right
