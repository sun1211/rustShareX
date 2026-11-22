# CustomUploaderKeyValueEditor (control outline)

Generated from `$ORIG/ShareX/Presentation/CustomUploaderSettings/CustomUploaderKeyValueEditor.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

- UserControl #Root
  - TextBlock · Text={Header}
  - Button · ToolTip.Tip="Add" · Click="OnAddClick"
    - TextBlock · Text=icon:plus
  - ItemsControl · ItemsSource={Rows}
    - ItemsControl.ItemTemplate
      - TextBox · PlaceholderText="Name" · Text={Key} · ToolTip.Tip={Error}
      - TextBox · PlaceholderText="Value" · Text={Value}
      - Button · ToolTip.Tip="Remove" · Click="OnRemoveClick"
        - TextBlock · Text=icon:trash_2
