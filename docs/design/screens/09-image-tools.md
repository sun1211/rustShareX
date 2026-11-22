# 09 · Image tools, recognition tools, pin to screen, image viewer

Behaviour: [`../../flow/15-tools-flows.md`](../../flow/15-tools-flows.md) and
[`14-editor-and-image-flows.md`](../../flow/14-editor-and-image-flows.md) §5–6. Entry format as in
[`01-app-shell.md`](01-app-shell.md). All tools open from the main nav **Tools** grid (S-SHELL-03), the tray Tools submenu,
hotkey jobs and CLI. Source root: `$ORIG/ShareX.Tools/Tools/<Tool>/` unless noted.

## Shared pattern: batch image tool

Image resizer, converter, watermark and thumbnailer (and the image combiner's list) share one layout, documented as the
**batch tool** component in [`../components.md`](../components.md#batch-tool):

```
┌ <Tool title> ───────────────────────────────────────────────────────────────────────────────┐
│ [＋ Add...] [🗑]  3 images           │ <file path>                    <W × H → W × H>        │ <Options card>      │
│ 🖼 a.png                             │                                                     │ …                   │
│ 🖼 b.jpg                             │      before/after ImageComparisonSlider             │ <Output card>       │
│ (empty: ⬚ Drop images here or use   │      (progress while preview renders)               │ File name template  │
│  the Add button)                     │                                                     │ [folder] [Browse…]  │
│                                      │                                                     │ message             │
│                                      │                                                     │ [▶ <Primary action>]│
└──────────────────────────────────────┴─────────────────────────────────────────────────────┴─────────────────────┘
```

- File list: multi-select, drag-and-drop target, Add… ("Add images"), Remove; count "{0} image(s)".
- Preview: selected file path, size text, `ImageComparisonSlider` (original vs result) or placeholder icon.
- Output card: output format combo (with JPEG quality slider 0–100 or background colour for formats without alpha), "File
  name template" (name-pattern variables), output folder + Browse… ("Choose output folder"), result/error message, primary
  button (disabled until valid).

---

## S-TOOL-01 · Image combiner

- **Original:** `ImageCombiner/{ImageCombinerWindow.axaml(.cs),ImageCombinerViewModel.cs}` · catalog [`ImageCombinerWindow`](../catalog/ImageCombinerWindow.md), [`ImageCombinerViewModel`](../catalog/ImageCombinerViewModel.md)
- **Window:** "ShareX - Image Combiner", 980 × 650, min 820 × 560.
- **Content:** list (Add…, Remove, Move up, Move down, count; drop target); **Layout** card: Orientation (Horizontal /
  Vertical), Alignment (Top/Center/Bottom for horizontal, Left/Center/Right for vertical), Spacing 0–1000, Wrap after 0–1000,
  ☐ Auto fill background; live preview ("Add at least two images to preview"); [Combine images]; status ("Add at least two
  images to combine.", "Previewing {n} images.", "Combining images...", "Images combined and sent to the configured
  after-capture workflow.", "Failed to combine images: {0}").
- **Opens also from:** main window thumbnail drag onto another (combine overlay), task "Combine images".
- **Links:** F-T-09 · P7-09, P2-23.

## S-TOOL-02 · Image splitter

- **Original:** `ImageSplitter/…` · catalog [`ImageSplitterWindow`](../catalog/ImageSplitterWindow.md)
- **Window:** "ShareX - Image Splitter", 680 wide, height to content.
- **Content:** "Image" path + Browse… ("Choose image"); "Output folder" + Browse…; **Split layout**: Columns 1–100, Rows 1–100,
  grid size text "{c} × {r}"; [Split image] (grid_2x2).
- **Links:** F-T-10 · P7-09.

## S-TOOL-03 · Image resizer

- **Original:** `ImageResizer/…` · catalog [`ImageResizerWindow`](../catalog/ImageResizerWindow.md)
- **Window:** "Image resizer", 1180 × 650, min 960 × 560. Batch tool.
- **Options:** **Resize image** — Width 1–10000, Height 1–10000, Resize mode (Fill, Fit, Stretch). **Output** — format, JPEG
  quality / background colour, template, folder. Primary [Resize image] (maximize_2).
- **Links:** F-T-11 · P7-09.

## S-TOOL-04 · Image converter

- **Original:** `ImageConverter/…` · catalog [`ImageConverterWindow`](../catalog/ImageConverterWindow.md), [`ImageConverterViewModel`](../catalog/ImageConverterViewModel.md)
- **Window:** "Image converter", 1180 × 650, min 960 × 560. Batch tool.
- **Options (Output):** "Output format:"; quality slider labelled "Quality:" or "Compression effort:" (lossless formats; hint
  "Lower values encode faster. Higher values produce smaller files. All values preserve image quality."); PNG: bit depth,
  compression level (tooltip "0 = no compression, 1 = fastest, 9 = smallest files. All levels are lossless."), filter
  (Automatic (all filters), No filtering, Sub (left pixel), Up (pixel above), Average (left and above), Paeth (prediction));
  BMP bit depth; GIF "Quality:"; JPEG chroma subsampling (4:2:0 (smaller files), 4:2:2 (balanced), 4:4:4 (full color
  resolution); tooltip "4:4:4 preserves more color detail around text and sharp edges, but usually produces larger files.");
  WebP "Lossless:" ☐; "Background color:"; "File name template:"; folder. Primary [Convert images].
- **Links:** F-T-12 · P7-09.

## S-TOOL-05 · Image watermark

- **Original:** `ImageWatermark/…` · catalog [`ImageWatermarkWindow`](../catalog/ImageWatermarkWindow.md)
- **Window:** "Image watermark", 1220 × 700, min 1000 × 600. Batch tool.
- **Options:** **Watermark** — "Watermark type" (Text / Image); Text: text (default "Watermark"), Font size 1–500, Color; Image: path +
  Browse… ("Select image"), Scale 1–100; Position (Top left … Bottom right, 9 positions); Margin 0–10000; Opacity 0–100;
  Rotation −180–180. **Output** as batch tool. Primary [Apply watermark] (stamp).
- **Links:** F-T-13 · P7-09, P2-16.

## S-TOOL-06 · Image thumbnailer

- **Original:** `ImageThumbnailer/…` · catalog [`ImageThumbnailerWindow`](../catalog/ImageThumbnailerWindow.md)
- **Window:** "ShareX - Image Thumbnailer", 900 × 590, min 760 × 520. Batch list without preview.
- **Options:** **Thumbnail size** — Width/Height 1–10000, JPEG quality 0–100. **Output** — template (placeholder
  `$filename_th`), folder. Primary [Generate thumbnails]; messages "Generating thumbnails...", "Generated {n} thumbnail(s).",
  "Generation failed: {0}".
- **Links:** F-T-14 · P7-09.

## S-TOOL-07 · Image comparer

- **Original:** `ImageComparer/…` · catalog [`ImageComparerWindow`](../catalog/ImageComparerWindow.md), [`ImageComparerViewModel`](../catalog/ImageComparerViewModel.md)
- **Window:** "ShareX - Image Comparer", 1180 × 760, min 900 × 600.
- **Content:** "Image 1" / "Image 2" paths + Choose… ("Select Image {n}"); mode ( ) Slider / ( ) Diff View; "Similarity:
  {0:0.##}%"; placeholder "Select Image 1 and Image 2 to show the comparison preview."; `ImageComparisonSlider` or diff image;
  status ("Select two images to compare.", "{a} of {b} pixels match.", load errors).
- **Links:** F-T-15 · P7-09, P2-24.

## S-TOOL-08 · Icon converter

- **Original:** `IconConverter/…` · catalog [`IconConverterWindow`](../catalog/IconConverterWindow.md)
- **Window:** "ShareX - Icon Converter", 860 × 570, min 720 × 500.
- **Content:** "Image" + Browse…; **Sizes** check boxes "16 pixels", "32 pixels", "48 pixels", "64 pixels", "128 pixels", "256 pixels"; **Bit depth** ( ) 8 bits (256 colors) /
  ( ) 32 bits (16.7M colors); drop area ("Drop an image here" / "or use Browse to choose a file") or preview + "{W} × {H}
  pixels"; status ("Creating icon...", "Icon saved to {0}", errors); [Convert…] (save `*.ico`, "Save icon as").
- **Links:** F-T-16 · P7-09.

## S-TOOL-09 · Background remover

- **Original:** `BackgroundRemover/…` · catalog [`BackgroundRemoverWindow`](../catalog/BackgroundRemoverWindow.md)
- **Window:** "ShareX - Background Remover", 1080 × 720, min 760 × 520.
- **Content:** "Image" + Browse… ("Select image"); **Models** combo (tooltip "Background removal model") + Refresh models +
  Open models folder + Open guide page…; **Device** combo ("Processing device": CPU / GPU providers); [Remove Background];
  preview placeholder "Select an image to preview it here." or `ImageComparisonSlider`; [Save] [Save as…]; in-window
  notification ("Background removed in {0} ms.", "Image saved.\nFile path: {0}").
- **Rebuild notes:** model runtime is pluggable (ONNX in Node / WebGPU on web; P7-02).
- **Links:** F-T-17 · P7-02.

## S-TOOL-10 · OCR

- **Original:** `OCR/{OCRWindow.axaml(.cs),OCRViewModel.cs}` · catalog [`OCRWindow`](../catalog/OCRWindow.md)
- **Window:** "ShareX - Optical character recognition", 940 × 600, min 780 × 540.
- **Content:** source buttons Select region… / Select image…; **Recognition** — Language combo (disabled when none), OCR help,
  Scale factor 1–4 step 0.5, Single line toggle, "Copy recognized text automatically" toggle; **Services** — combo of service
  links + Edit services (gear), "Close after opening" toggle, [Open service…] (opens the URL with the text); **Result** —
  [Copy all], progress, editable result text, error (triangle_alert).
- **Edit services overlay:** "Edit services", [New] [Remove] [Reset], service combo ("Select a service"), "Name", "URL"
  (placeholder "Use {0} where the recognized text belongs"; new item "Name" / `https://example.com/search?q={0}`), [Close].
- **Links:** F-T-01 · P7-01.

## S-TOOL-11 · QR code

- **Original:** `QRCode/…` · catalog [`QRCodeWindow`](../catalog/QRCodeWindow.md), [`QRCodeViewModel`](../catalog/QRCodeViewModel.md)
- **Window:** "ShareX - QR Code", 940 × 610, min 760 × 520.
- **Content:** scan buttons Scan screen / Scan region… / Scan image… ("Select image containing a QR code"); "Content"
  multi-line ("Enter text or a URL to encode"; decoded text lands here); "QR code size" 0–2048 step 64 "px"; preview (click
  opens image viewer "QR Code") or placeholder "Enter content to generate a QR code"; [Copy image] [Save…] (PNG/JPEG/BMP/SVG)
  [Upload]; status ("The content is too large for a QR code.", "Unable to generate a QR code from this content.", "QR code
  saved.", "Decoded {n} value(s).", "No QR code was found.").
- **Links:** F-T-02 · P7-07, P2-21.

## S-TOOL-12 · Metadata

- **Original:** `Metadata/…` · catalog [`MetadataWindow`](../catalog/MetadataWindow.md), [`MetadataViewModel`](../catalog/MetadataViewModel.md)
- **Window:** "ShareX - Metadata" / "ShareX - Metadata - {file}", 900 × 650, min 700 × 500; drop target.
- **Content:** header file_search + file name ("No file selected") + path ("Open or drop any supported file"); [Open…]
  [Copy all] [Strip metadata…]; progress; "Metadata" + "{n} tags"; search "Search metadata"; groups (name + count) of
  tag/value rows (values selectable; URLs as links); empty messages ("Open or drop a file to inspect its metadata", "Reading
  metadata...", "No metadata matches the current search", "No metadata was found in this file", errors).
- **Strip confirmation (in-window):** "Strip all metadata?", "This permanently removes all non-essential metadata from the
  selected file. This action cannot be undone.", [Strip metadata] (danger) [Cancel].
- **Links:** F-T-06 · P7-08, P2-22.

## S-TOOL-13 · Analyze image

- **Original:** `AnalyzeImage/…` · catalog [`AnalyzeImageWindow`](../catalog/AnalyzeImageWindow.md), [`AnalyzeImageOptionsWindow`](../catalog/AnalyzeImageOptionsWindow.md)
- **Window:** "ShareX - Analyze image", 1000 × 650, min 820 × 560; drop target.
- **Content:** "Image" (file name or "Captured region") + Select region… / Select image…; preview or "Select or drop an image";
  "Prompt" — preset combo (placeholder "Choose a preset prompt"; "What is in this image?", "Thoroughly describe this image.", "Transcribe the image's text. Do not
  write anything else.", "Translate this text into English. Do not write anything else.") + editable prompt; "Result" —
  [Options…] [Copy all], progress, read-only result ("Thinking..."), error ("Configure an API key in Options before
  analyzing."), "Time: {n} ms"; [Analyze image] (sparkles).
#### S-TOOL-13a · Analyze image options

"ShareX - Analyze image options", 650 × 590: Provider combo + [API key page...] (tooltip "Get API key"; opens the provider's API key page); provider sections —
  OpenAI (API key ●, Model combo + [Load models], Custom base URL `https://api.openai.com`, Reasoning, Verbosity), Google
  Gemini (API key ●, Model), OpenRouter (API key ●, Model); **Behavior** toggles: Capture a region when opened without an
  image, Analyze automatically when opened, Copy result automatically; [Test connection]; status ("Testing...", "Loading
  models...", "{n} models loaded.", "No models found."); [Save] [Cancel].
- **Rebuild notes:** API keys → `SecureStore` (they were plaintext in the original task settings). No streaming and no
  save command (parity). Default model ids are validated at release; an imported choice is kept.
- **Links:** F-T-07 · P7-03.

---

## S-PIN-01 · Pin to screen — startup

- **Original:** `PinToScreen/{PinToScreenStartupWindow.axaml(.cs),PinToScreenStartupViewModel.cs}` · catalog [`PinToScreenStartupWindow`](../catalog/PinToScreenStartupWindow.md)
- **Window:** "ShareX - Pin to Screen", 560 wide, height to content, fixed.
- **Content:** "Choose an image", "Pin an image above your other windows for quick reference."; large buttons Select region…
  (scan), From clipboard (clipboard_paste), Select image… (folder_open); error ("No region was selected.", "The clipboard does
  not contain an image.", "No image was selected.", "Unable to load the image. {0}").
- **Links:** F-PIN-01 · P4-09.

## S-PIN-02 · Pinned image window

- **Original:** `PinToScreenWindow.axaml(.cs)` · catalog [`PinToScreenWindow`](../catalog/PinToScreenWindow.md)
- **Window:** "Pinned image", borderless, transparent, no taskbar, topmost (option), sized to image × scale; optional shadow and border.
- **Content:** image; hover toolbar: Copy image, scale text "100%" (click = "Reset scale and opacity"), Options (S-PIN-03), Close.
- **Interactions:** drag moves; double-click minimises to a small preview (size from options); wheel scales; Ctrl+wheel
  opacity; middle click resets; right click closes; arrows move 1 px (Shift 10 px); Ctrl+C copies; +/- zoom.
- **Links:** F-PIN-02..04 · P4-09.

## S-PIN-03 · Pin to screen options

- **Original:** `PinToScreenOptionsWindow.axaml(.cs)` · catalog [`PinToScreenOptionsWindow`](../catalog/PinToScreenOptionsWindow.md)
- **Window:** "ShareX - Pin to Screen options", 760 × 560, min 700 × 520, centred on owner.
- **Content:** **Size and opacity** — Initial scale 20–500, Scale step 1–100, Initial opacity 10–100, Opacity step 1–90, High
  quality scaling toggle. **Placement** — Default position (9 positions), Screen edge offset 0–300, Keep center while
  resizing. **Appearance** — Always on top, Window shadow, Image border (+ Border size 1–30, Border color flyout), Background
  color flyout. **Minimized preview** — Preview size W × H 1–1000. Hint "Mouse wheel changes scale, Ctrl + mouse wheel changes
  opacity."; [Save] [Cancel].
- **Links:** F-PIN-05 · P4-09.

## S-VIEW-01 · Image viewer

- **Original:** `$ORIG/ShareX.HelpersLib/Presentation/ImageViewer/ImageViewerWindow.axaml(.cs)` · catalog [`ImageViewerWindow`](../catalog/ImageViewerWindow.md)
- **Window:** "ShareX - Image viewer", full screen, topmost, dark backdrop.
- **Content:** centred image (fit), status text (index / name / size), previous / next chevrons when a list is shown.
  Opened without an image → file picker "Open image" (closes if cancelled).
- **Input:** ←/→ navigate; Esc, Enter, Space close; left or right click closes; middle click resets zoom; wheel navigates
  previous/next; Ctrl+wheel zooms around the pointer; closes when the window loses focus.
- **Links:** F-VIEW-01 · P4-10.
