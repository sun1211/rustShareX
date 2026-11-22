# ResponseWindow (control outline)

Generated from `$ORIG/ShareX.UploadersLib/Presentation/Response/ResponseWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Response", Width="820", Height="600", MinWidth="620", MinHeight="440", Background={DynamicResource ShareX.Brush.Background.Main}, WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Response"
  - ThemeVariantScope
    - TextBlock · Text=icon:server
    - TextBlock · Text="Upload response"
    - TextBlock #ResponseSummaryText
    - ListBox #SectionList
      - ListBox.ItemsPanel
        - StackPanel · Orientation="Horizontal"
      - ListBoxItem
        - StackPanel · Orientation="Horizontal"
          - TextBlock · Text=icon:circle_check
          - TextBlock · Text="Result"
      - ListBoxItem
        - StackPanel · Orientation="Horizontal"
          - TextBlock · Text=icon:info
          - TextBlock · Text="Response info"
      - ListBoxItem
        - StackPanel · Orientation="Horizontal"
          - TextBlock · Text=icon:code_xml
          - TextBlock · Text="Response text"
    - Grid #ResultPanel
      - WrapPanel · Orientation="Horizontal"
        - Button #CopyShortenedUrlButton · Click="OnCopyShortenedUrlClick"
          - StackPanel · Orientation="Horizontal"
            - TextBlock · Text=icon:copy
            - TextBlock · Text="Copy shortened URL"
        - Button #CopyUrlButton · Click="OnCopyUrlClick"
          - StackPanel · Orientation="Horizontal"
            - TextBlock · Text=icon:copy
            - TextBlock · Text="Copy URL"
        - Button #OpenUrlButton · Click="OnOpenUrlClick"
          - StackPanel · Orientation="Horizontal"
            - TextBlock · Text=icon:external_link
            - TextBlock · Text="Open URL"
        - Button #CopyThumbnailUrlButton · Click="OnCopyThumbnailUrlClick"
          - StackPanel · Orientation="Horizontal"
            - TextBlock · Text=icon:copy
            - TextBlock · Text="Copy thumbnail URL"
        - Button #CopyDeletionUrlButton · Click="OnCopyDeletionUrlClick"
          - StackPanel · Orientation="Horizontal"
            - TextBlock · Text=icon:copy
            - TextBlock · Text="Copy deletion URL"
      - TextBox #ResultTextBox
    - Grid #ResponseInfoPanel · IsVisible="False"
      - StackPanel · Orientation="Horizontal"
        - Button · Click="OnCopyResponseInfoClick"
          - StackPanel · Orientation="Horizontal"
            - TextBlock · Text=icon:copy
            - TextBlock · Text="Copy response info"
        - Button #OpenResponseUrlButton · Click="OnOpenResponseUrlClick"
          - StackPanel · Orientation="Horizontal"
            - TextBlock · Text=icon:external_link
            - TextBlock · Text="Open response URL"
      - TextBox #ResponseInfoTextBox
    - Grid #ResponseTextPanel · IsVisible="False"
      - StackPanel · Orientation="Horizontal"
        - Button · Click="OnJsonFormatClick"
          - StackPanel · Orientation="Horizontal"
            - TextBlock · Text=icon:file_json
            - TextBlock · Text="JSON format"
        - Button · Click="OnXmlFormatClick"
          - StackPanel · Orientation="Horizontal"
            - TextBlock · Text=icon:code_xml
            - TextBlock · Text="XML format"
        - Button · Click="OnCopyResponseTextClick"
          - StackPanel · Orientation="Horizontal"
            - TextBlock · Text=icon:copy
            - TextBlock · Text="Copy response"
      - TextBlock #FormatStatusText · IsVisible="False"
      - TextBox #ResponseTextBox · IsReadOnly="False"

## User-visible strings in code (`ResponseWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (UpdateResult) `: "No response information is available.";`
- (UpdateResult) `? "The upload completed with an error."`
- (UpdateResult) `: "Inspect the URLs and response returned by the destination.";`
- (BuildResultText) `AppendInfo(text, "Shortened URL", result.ShortenedURL);`
- (BuildResultText) `AppendInfo(text, "URL", result.URL);`
- (BuildResultText) `AppendInfo(text, "Thumbnail URL", result.ThumbnailURL);`
- (BuildResultText) `AppendInfo(text, "Deletion URL", result.DeletionURL);`
- (BuildResultText) `AppendInfo(text, "Error", result.ErrorsToString());`
- (BuildResultText) `: "No result details are available.";`
- (BuildResponseInfoText) `AppendInfo(text, "Status code",`
- (BuildResponseInfoText) `AppendInfo(text, "Response URL", responseInfo.ResponseURL);`
- (BuildResponseInfoText) `AppendInfo(text, "Headers",`
- (BuildResponseInfoText) `AppendInfo(text, "Response text", responseInfo.ResponseText);`
- (OnJsonFormatClick) `"Formatting failed.");`
- (OnXmlFormatClick) `FormatResponse(Helpers.XMLFormat, "Formatting failed.");`
