# MouseHighlighterSettingsControl (code-built UI)

No layout file; generated from `$ORIG/ShareX.Tools/Tools/MouseHighlighter/MouseHighlighterSettingsControl.cs`.

## User-visible strings in code (`MouseHighlighterSettingsControl.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `CheckBox primaryCrosshairs = Check("Show crosshairs on primary button release", options.ShowPrimaryReleaseCrosshairs,`
- (None) `CheckBox secondaryCrosshairs = Check("Show crosshairs on secondary button release", options.ShowSecondaryReleaseCrosshairs,`
- (None) `CheckBox middleCrosshairs = Check("Show crosshairs on middle button release", options.ShowMiddleReleaseCrosshairs,`
- (None) `Control primaryColor = EnabledColorRow("Primary button color:", options.HighlightPrimaryClicks,`
- (None) `Control secondaryColor = EnabledColorRow("Secondary button color:", options.HighlightSecondaryClicks,`
- (None) `Control middleColor = EnabledColorRow("Middle button color:", options.HighlightMiddleClicks,`
- (None) `ItemsSource = new[] { "Circle highlight", "Ripple" },`
- (None) `panel.Children.Add(Row("Highlight mode:", mode));`
- (None) `circle.Children.Add(ColorRow("Always highlight color:", options.AlwaysColor,`
- (None) `Text = "Use a transparent color to disable the persistent highlight.",`
- (None) `circle.Children.Add(NumberRow("Radius (px):", options.Radius, 5, 500, 1,`
- (None) `circle.Children.Add(NumberRow("Fade delay (ms):", options.FadeDelay, 0, 10000, 10,`
- (None) `circle.Children.Add(NumberRow("Fade duration (ms):", options.FadeDuration, 0, 10000, 10,`
- (None) `ripple.Children.Add(NumberRow("Ripple size (px):", options.RippleSize, 10, 300, 1,`
- (None) `ripple.Children.Add(NumberRow("Ripple intensity:", (decimal)options.RippleIntensity, 0.15m, 1.35m, 0.05m,`
- (None) `ripple.Children.Add(NumberRow("Ripple duration (ms):", options.RippleDuration, 60, 2000, 10,`
- (None) `ripple.Children.Add(Check("Follow cursor while a button is held", options.FollowCursorWhileHeld,`
- (None) `panel.Children.Add(Check("Automatically activate when ShareX starts", options.AutoActivate,`
