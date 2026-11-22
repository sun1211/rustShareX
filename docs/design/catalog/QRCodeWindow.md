# QRCodeWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/QRCode/QRCodeWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - QR Code", Width="940", Height="610", MinWidth="760", MinHeight="520", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - QR Code"
  - Button · Command={ScanScreenCommand} · IsEnabled={!IsScanning}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:scan_qr_code
      - TextBlock · Text="Scan screen"
  - Button · Command={ScanRegionCommand} · IsEnabled={!IsScanning}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:scan_line
      - TextBlock · Text="Scan region..."
  - Button · Command={ScanImageFileCommand} · IsEnabled={!IsScanning}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:file_scan
      - TextBlock · Text="Scan image..."
  - TextBlock · Text="Content"
  - TextBox · Text={Text} · PlaceholderText="Enter text or a URL to encode" · AcceptsReturn="True"
  - TextBlock · Text="QR code size"
  - NumericUpDown · Minimum="0" · Maximum="2048" · Increment="64" · Value={QRCodeSize}
  - TextBlock · Text="px"
  - Border #PreviewHost
    - Border · IsVisible={HasQRCode}
      - Image · Source={PreviewImage}
    - StackPanel · IsVisible={!HasQRCode}
      - TextBlock · Text=icon:qr_code
      - TextBlock · Text="Enter content to generate a QR code"
  - Button · Command={CopyImageCommand} · IsEnabled={HasQRCode}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:copy
      - TextBlock · Text="Copy image"
  - Button · Command={SaveImageCommand} · IsEnabled={HasQRCode}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:save
      - TextBlock · Text="Save..."
  - Button · Command={UploadImageCommand} · IsEnabled={HasQRCode}
    - StackPanel · Orientation="Horizontal"
      - TextBlock · Text=icon:upload
      - TextBlock · Text="Upload"

## User-visible strings in code (`QRCodeWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (ScanImageFileAsync) `Title = "Select image containing a QR code",`
- (SaveAsync) `Title = "Save QR code",`
- (SaveAsync) `new FilePickerFileType("PNG image") { Patterns = ["*.png"] },`
- (SaveAsync) `new FilePickerFileType("JPEG image") { Patterns = ["*.jpg", "*.jpeg"] },`
- (SaveAsync) `new FilePickerFileType("Bitmap image") { Patterns = ["*.bmp"] },`
- (SaveAsync) `new FilePickerFileType("SVG image") { Patterns = ["*.svg"] }`
- (OnPreviewPointerPressed) `ImageViewerWindowIntegration.ShowImage(stream.ToArray(), "QR Code", this);`
