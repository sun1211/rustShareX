# DebugLogWindow (control outline)

Generated from `$ORIG/ShareX/Presentation/DebugLog/DebugLogWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Debug log", Width="850", Height="600", MinWidth="600", MinHeight="420", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Debug log"
  - ThemeVariantScope
    - Button · Click="OnLoadedAssembliesClick"
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:blocks
        - TextBlock · Text="Loaded assemblies"
    - Button · Click="OnCopyAllClick"
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:copy
        - TextBlock · Text="Copy all"
    - Button #OpenLogFileButton · Click="OnOpenLogFileClick"
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:file_text
        - TextBlock · Text="Open log file..."
    - Button #UploadLogButton · Click="OnUploadLogClick"
      - StackPanel · Orientation="Horizontal"
        - TextBlock · Text=icon:upload
        - TextBlock · Text="Upload log..."
    - TextBox #LogTextBox · IsReadOnly="True" · AcceptsReturn="True"
    - TextBlock · Text="Startup path:"
    - HyperlinkButton #RunningFromButton · Click="OnRunningFromClick"
    - Border #UploadConfirmationOverlay · IsVisible="False"
      - TextBlock · Text=icon:triangle_alert
      - TextBlock · Text="Upload debug log?"
      - TextBlock #UploadWarningText
      - StackPanel · Orientation="Horizontal"
        - Button · Click="OnCancelUploadClick" · Content="Cancel"
        - Button · Click="OnConfirmUploadClick" · Content="Upload"
