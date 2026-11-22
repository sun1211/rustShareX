# AboutWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/About/AboutWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - About", Width="920", Height="540", MinWidth="650", MinHeight="500", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - About"
  - ThemeVariantScope
    - Border #AboutPanel
      - Image #LogoImage
      - TextBlock #BrandText · Text="ShareX"
      - Canvas #ClickerOverlay
      - TextBlock #ProductNameText
      - StackPanel #AboutDetailsPanel
        - TextBlock #BuildText · IsVisible="False"
        - StackPanel #UpdatePanel · IsVisible="False"
          - ProgressBar #UpdateProgress
          - TextBlock #UpdateStatusText
          - HyperlinkButton #UpdateAvailableButton · IsVisible="False" · Click="OnUpdateAvailableClick"
      - TextBlock #CopyrightText
    - ScrollViewer #SectionsViewer
      - ItemsControl #SectionsControl
        - ItemsControl.ItemTemplate
          - TextBlock · Text={Title}
          - ItemsControl · ItemsSource={Items}
            - ItemsControl.ItemTemplate
              - TextBlock · Text={Label}
              - HyperlinkButton · Content={DisplayText} · Click="OnLinkClick"
    - ContentControl #ClickerHost · IsVisible="False"
    - Canvas #ClickerParticleOverlay

## User-visible strings in code (`AboutWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `using DrawingBitmap logo = ShareX"Logo";`
- (None) `CopyrightText.Text = "Copyright © 2007–2026 ShareX Team";`
- (None) `BuildText.Text = "Steam build";`
- (None) `BuildText.Text = "Microsoft Store build";`
- (None) `UpdateStatusText.Text = "Checking for updates...";`
- (OnOpened) `UpdateStatusText.Text = "Update check failed.";`
- (OnOpened) `UpdateAvailableButton.Content = "A newer version of ShareX is available";`
- (OnOpened) `UpdateStatusText.Text = "ShareX is up to date.";`
- (CreateSections) `new AboutSection("Team",`
- (CreateSections) `new AboutSection("Links",`
- (CreateSections) `Link("Website", Links.Website),`
- (CreateSections) `Link("Project page", Links.GitHub),`
- (CreateSections) `Link("Changelog", Links.Changelog),`
- (CreateSections) `Link("Privacy policy", Links.PrivacyPolicy),`
- (CreateSections) `Link("Donate", Links.Donate),`
