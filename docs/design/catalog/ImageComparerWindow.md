# ImageComparerWindow (control outline)

Generated from `$ORIG/ShareX.Tools/Tools/ImageComparer/ImageComparerWindow.axaml`. Strings resolved to English; `{X}` = data binding; `icon:` = Lucide icon.

Window/root attributes: Title="ShareX - Image Comparer", Width="1180", Height="760", MinWidth="900", MinHeight="600", WindowStartupLocation="CenterScreen"

- Window · Title="ShareX - Image Comparer"
  - TextBlock · Text="Image 1"
  - TextBlock · Text={Image1Path}
  - Button · Content="Choose..." · Command={SelectImage1Command}
  - TextBlock · Text="Image 2"
  - TextBlock · Text={Image2Path}
  - Button · Content="Choose..." · Command={SelectImage2Command}
  - RadioButton · Content="Slider" · IsChecked={IsSliderMode}
  - RadioButton · Content="Diff View" · IsChecked={IsDiffViewMode}
  - TextBlock · Text={SimilarityText}
  - TextBlock · Text="Select Image 1 and Image 2 to show the comparison preview." · IsVisible={!CanShowComparison}
  - ImageComparisonSlider · IsVisible={IsSliderComparisonVisible}
  - Image · Source={DiffPreview} · IsVisible={IsDiffComparisonVisible}
