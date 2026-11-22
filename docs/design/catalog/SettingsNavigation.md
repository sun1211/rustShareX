# SettingsNavigation (control outline)

Generated from `$ORIG/ShareX.Avalonia/Controls/SettingsNavigation.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #Root
  - TextBlock · Text=icon:search
  - TextBox · PlaceholderText="Search settings" · Text={SearchText}
  - TreeView · ItemsSource={Items} · SelectedItem={SelectedItem}
    - TreeView.ItemTemplate
      - TreeDataTemplate · ItemsSource={Children}
        - TextBlock · Text={Icon} · IsVisible={HasIcon}
        - TextBlock · Text={Title}
