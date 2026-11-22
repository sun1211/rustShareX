# ImageEffectPackagerWindow (control outline)

Generated from `$ORIG/ShareX.ImageEffectsLib/Presentation/ImageEffectPackagerWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Package image effect", Width="680", SizeToContent="Height", CanResize="False", WindowStartupLocation="CenterOwner"

- Window · Title="ShareX - Package image effect"
  - TextBlock · Text="Package preset"
  - TextBlock · Text="Assets folder"
  - TextBox #AssetsFolderTextBox
  - Button · Content="Browse..." · Click="OnBrowseAssetsClick"
  - TextBlock · Text="Package file"
  - TextBox #PackageFileTextBox
  - Button · Content="Browse..." · Click="OnBrowsePackageClick"
  - TextBlock · Text="Overwrite an existing package"
  - ToggleSwitch #OverwriteToggle
  - TextBlock #StatusText
  - Button · Content="Open effects folder" · Click="OnOpenFolderClick"
  - Button · Content="Create package" · Click="OnPackageClick"
  - Button · Content="Close" · Click="OnCloseClick"

## User-visible strings in code (`ImageEffectPackagerWindow.axaml.cs`)

Each line: (method) source line with strings resolved to English.

- (OnBrowseAssetsClick) `new FolderPickerOpenOptions { AllowMultiple = false, Title = "Select effect assets folder" });`
- (OnBrowsePackageClick) `Title = "Save image effect package",`
- (OnBrowsePackageClick) `FileTypeChoices = [new FilePickerFileType("ShareX image effect") { Patterns = ["*.sxie"] }]`
- (OnPackageClick) `_status.Text = "The assets folder must be inside the ShareX image effects folder.";`
- (OnPackageClick) `_status.Text = "Choose a package file path.";`
- (OnPackageClick) `_status.Text = "A package already exists at this path. Enable overwrite to replace it.";`
- (OnPackageClick) `_status.Text = "Package created successfully.";`
