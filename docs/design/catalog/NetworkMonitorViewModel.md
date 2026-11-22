# NetworkMonitorViewModel (code-built UI)

No layout file; generated from `$ORIG/ShareX.Tools/Tools/NetworkMonitor/NetworkMonitorViewModel.cs`.

## User-visible strings in code (`NetworkMonitorViewModel.cs`)

Each line: (method) source line with strings resolved to English.

- (None) `new("Last 5 minutes", TimeSpan.FromMinutes(5)),`
- (None) `new("Last 15 minutes", TimeSpan.FromMinutes(15)),`
- (None) `new("Last hour", TimeSpan.FromHours(1)),`
- (None) `new("Last 6 hours", TimeSpan.FromHours(6)),`
- (None) `new("Session", null)`
- (None) `private string _statusText = "Checking...";`
- (StopMonitoring) `StatusText = "Paused";`
- (UpdateConnectionStateAsync) `StatusText = "Connected.";`
- (AddTransitionAsync) `? "Connected."`
- (AddTransitionAsync) `: "Disconnected.";`
- (UpdateSampleSummary) `"{0:0} ms", result.LatencyMilliseconds.Value);`
- (UpdateAggregateSummary) `? string.Format(CultureInfo.CurrentCulture, "{0:0} ms", successfulLatencies.Average())`
- (UpdateAggregateSummary) `? string.Format(CultureInfo.CurrentCulture, "{0:0.0}%",`
- (CreateTargets) `new("Automatic (recommended)", [cloudflare, google, quad9]),`
