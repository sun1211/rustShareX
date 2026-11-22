# InspectWindowViewModel (code-built UI)

No layout file; generated from `$ORIG/ShareX.Tools/Tools/InspectWindow/InspectWindowViewModel.cs`.

## User-visible strings in code (`InspectWindowViewModel.cs`)

Each line: (method) source line with strings resolved to English.

- (InspectWindowProperty) `private string _selectedTitle = "No target selected";`
- (InspectWindowProperty) `private string _selectedSubtitle = "Pick a window or control to inspect its properties";`
- (UpdateWindowInfo) `SelectedTitle = string.IsNullOrWhiteSpace(title) ? "Untitled window" : title;`
- (UpdateWindowInfo) `SelectedType = IsTopLevelWindow ? "Window" : "Control";`
- (UpdateWindowInfo) `new("Window handle", $"0x{handle.ToInt64():X8}"),`
- (UpdateWindowInfo) `new("Window title", title),`
- (UpdateWindowInfo) `new("Class name", className),`
- (UpdateWindowInfo) `new("Process name", processName),`
- (UpdateWindowInfo) `new("Process file name", processFileName),`
- (UpdateWindowInfo) `new("Process identifier", processId),`
- (UpdateWindowInfo) `new("Window rectangle", FormatRectangle(windowRectangle)),`
- (UpdateWindowInfo) `new("Client rectangle", FormatRectangle(clientRectangle)),`
- (UpdateWindowInfo) `new("Window styles", styles, true),`
- (UpdateWindowInfo) `new("Extended window styles", extendedStyles, true)`
- (ClearSelection) `SelectedTitle = "No target selected";`
- (ClearSelection) `SelectedSubtitle = "Pick a window or control to inspect its properties";`
- (FormatRectangle) `: string.Format("X: {0}  Y: {1}  /  Width: {2}  Height: {3}", rectangle.X, rectangle.Y, rectangle.Width, rectangle.Height);`
