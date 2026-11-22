# EffectBrowserPanel (control outline)

Generated from `$ORIG/ShareX.ImageEditor/Presentation/Controls/EffectBrowserPanel.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl
  - TextBox #SearchBox · PlaceholderText="Search image effects..."
  - ItemsControl #CategoriesControl
    - ItemsControl.DataTemplates
      - StackPanel · IsVisible={IsVisible}
        - TextBlock · Text={HeaderText}
        - Border · IsVisible={HasHeaderHint} · ToolTip.Tip={HeaderHint}
          - TextBlock · Text=icon:lightbulb
        - ItemsControl · ItemsSource={VisibleEffects}
          - ItemsControl.ItemsPanel
            - WrapPanel · Orientation="Horizontal"
          - ItemsControl.ItemTemplate
            - Button · Command={ExecuteCommand} · ToolTip.Tip={Description}
              - StackPanel · Orientation="Horizontal"
                - TextBlock · Text={Icon}
                - TextBlock · Text={Name}

## User-visible strings in code (`EffectBrowserPanel.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (Execute) `private readonly EffectCategory _recentCategory = new("Recent", headerHint: "Right-click an effect item to remove it from Recent.");`
- (Execute) `private readonly EffectCategory _favoritesCategory = new("Favorites", headerHint: "Right-click an effect item to add or remove it from Favorites.");`
- (UpdateSearchWatermark) `searchBox.PlaceholderText = string.Format("Search image effects... ({0})", totalEffectCount);`
