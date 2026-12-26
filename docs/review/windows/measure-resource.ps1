# Resource use of the release build on Windows. `cargo xtask resource` has a macOS sampler only, so this script measures the
# same states with Windows counters. It starts only its own copies of the app, on a throw-away personal folder, and stops them
# by their process id. Close your own ShareX first: both would share one single-instance pipe.
#
#   powershell -ExecutionPolicy Bypass -File docs\review\windows\measure-resource.ps1
#
# The `soak` scenario takes real full-screen captures into the throw-away folder and deletes them at the end.
param(
    [string]$Bin = "target\release\sharex-desktop.exe",
    [string]$Out = "docs\review\windows\resource",
    [string[]]$Scenario = @("size", "start-silent", "start-window", "wake", "idle-tray", "idle-window", "soak"),
    [int]$Runs = 10,
    [int]$WindowSecs = 300
)
$ErrorActionPreference = "Stop"
$Bin = (Resolve-Path $Bin).Path
New-Item -ItemType Directory -Force $Out | Out-Null
$seed = '{"ShowStartScreen": false, "DefaultTaskSettings": {"UseDefaultAfterCaptureJob": true, "AfterCaptureJob": "SaveImageToFile"}}'

if (Get-Process sharex-desktop, ShareX -ErrorAction SilentlyContinue) { throw "A ShareX process is running; close it first." }

function Start-App([string[]]$AppArgs) {
    $root = Join-Path ([IO.Path]::GetTempPath()) ("sx-res-" + [guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force "$root\p", "$root\d" | Out-Null
    [IO.File]::WriteAllText("$root\p\ApplicationConfig.json", $seed)
    $env:SHAREX_PERSONAL_FOLDER = "$root\p"
    $env:SHAREX_DOCUMENTS_FOLDER = "$root\d"
    $env:SHAREX_PERF = "1"
    $env:SHAREX_PERF_FILE = "$root\perf.txt"
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $start = @{ FilePath = $Bin; PassThru = $true; WindowStyle = "Hidden"; RedirectStandardError = "$root\app.log" }
    if ($AppArgs) { $start.ArgumentList = $AppArgs }
    $process = Start-Process @start
    @{ Process = $process; Root = $root; Watch = $watch }
}

function Get-Marks($app, [string]$mark) {
    $file = "$($app.Root)\perf.txt"
    if (-not (Test-Path $file)) { return @() }
    try {
        $stream = [IO.File]::Open($file, "Open", "Read", "ReadWrite")
        $text = (New-Object IO.StreamReader($stream)).ReadToEnd()
        $stream.Dispose()
    } catch { return @() }
    @($text -split "`n" | Where-Object { $_ -match "\s$mark\b" })
}

# Milliseconds on `$watch` when the mark count of `$mark` passes `$seen`; $null after 10 s
function Wait-Mark($app, [string]$mark, [int]$seen, $watch) {
    while ($watch.Elapsed.TotalSeconds -lt 10) {
        if ((Get-Marks $app $mark).Count -gt $seen) { return [math]::Round($watch.Elapsed.TotalMilliseconds, 1) }
        [Threading.Thread]::Sleep(2)
    }
    $null
}

function Stop-App($app) {
    if (-not $app.Process.HasExited) { Stop-Process -Id $app.Process.Id -Force -Confirm:$false; $app.Process.WaitForExit(5000) | Out-Null }
    Start-Sleep -Milliseconds 300
    Remove-Item -Recurse -Force $app.Root -ErrorAction SilentlyContinue
}

function Get-Sample($app) {
    $id = $app.Process.Id
    $p = Get-Process -Id $id
    $perf = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$id"
    $switches = (Get-CimInstance Win32_PerfRawData_PerfProc_Thread -Filter "IDProcess=$id" | Measure-Object ContextSwitchesPersec -Sum).Sum
    [ordered]@{
        private_working_set_mb = [math]::Round($perf.WorkingSetPrivate / 1MB, 1)
        working_set_mb         = [math]::Round($p.WorkingSet64 / 1MB, 1)
        private_bytes_mb       = [math]::Round($p.PrivateMemorySize64 / 1MB, 1)
        threads                = $p.Threads.Count
        handles                = $p.HandleCount
        cpu_ms                 = [math]::Round($p.TotalProcessorTime.TotalMilliseconds)
        context_switches       = [long]$switches
    }
}

function Get-Median($values) {
    $sorted = @($values | Where-Object { $null -ne $_ } | Sort-Object)
    if ($sorted.Count -eq 0) { return $null }
    $sorted[[math]::Ceiling($sorted.Count / 2) - 1]
}

function Save-Result([string]$name, $value) {
    $value["commit"] = (git rev-parse --short HEAD)
    $value["date"] = (Get-Date -Format "yyyy-MM-dd HH:mm")
    $value | ConvertTo-Json -Depth 6 | Set-Content -Encoding utf8 "$Out\$name.json"
    "== $name"; $value | ConvertTo-Json -Depth 6
}

foreach ($name in $Scenario) {
    if ($name -eq "size") {
        $bytes = [IO.File]::ReadAllBytes($Bin)
        $memory = New-Object IO.MemoryStream
        $gzip = New-Object IO.Compression.GZipStream($memory, [IO.Compression.CompressionLevel]::Optimal)
        $gzip.Write($bytes, 0, $bytes.Length); $gzip.Dispose()
        Save-Result $name ([ordered]@{ file_mb = [math]::Round($bytes.Length / 1e6, 2); gzip_mb = [math]::Round($memory.ToArray().Length / 1e6, 2) })
    }
    elseif ($name -in "start-silent", "start-window") {
        $silent = $name -eq "start-silent"
        $mark = if ($silent) { "tray_ready" } else { "main_window_first_frame" }
        $runList = foreach ($i in 1..$Runs) {
            $app = Start-App $(if ($silent) { @("-silent") })
            try {
                $ms = Wait-Mark $app $mark 0 $app.Watch
                Start-Sleep -Milliseconds ([math]::Max(0, 5000 - $app.Watch.Elapsed.TotalMilliseconds))
                $app.Process.Refresh()
                [ordered]@{ to_mark_ms = $ms; cpu_first_5s_ms = [math]::Round($app.Process.TotalProcessorTime.TotalMilliseconds) }
            } finally { Stop-App $app }
        }
        Save-Result $name ([ordered]@{ mark = $mark; runs = @($runList)
                median_to_mark_ms = (Get-Median ($runList | ForEach-Object { $_.to_mark_ms }))
                median_cpu_first_5s_ms = (Get-Median ($runList | ForEach-Object { $_.cpu_first_5s_ms })) })
    }
    elseif ($name -eq "wake") {
        $runList = foreach ($i in 1..$Runs) {
            $app = Start-App @("-silent")
            try {
                Start-Sleep -Seconds 3
                $seen = (Get-Marks $app "main_window_first_frame").Count
                $watch = [Diagnostics.Stopwatch]::StartNew()
                $second = Start-Process -FilePath $Bin -PassThru -WindowStyle Hidden
                $ms = Wait-Mark $app "main_window_first_frame" $seen $watch
                $second.WaitForExit(5000) | Out-Null
                $ms
            } finally { Stop-App $app }
        }
        Save-Result $name ([ordered]@{ second_start_to_first_frame_ms = @($runList); median_ms = (Get-Median $runList) })
    }
    elseif ($name -in "idle-tray", "idle-window") {
        $app = Start-App $(if ($name -eq "idle-tray") { @("-silent") })
        try {
            # 90 s: the window and graphics of a silent start are long gone, a shown window has settled
            Start-Sleep -Seconds 90
            $first = Get-Sample $app
            Start-Sleep -Seconds $WindowSecs
            $last = Get-Sample $app
            Save-Result $name ([ordered]@{ window_secs = $WindowSecs; at_90s = $first; at_end = $last
                    cpu_percent_of_one_core = [math]::Round(($last.cpu_ms - $first.cpu_ms) / ($WindowSecs * 10), 4)
                    context_switches_per_s = [math]::Round(($last.context_switches - $first.context_switches) / $WindowSecs, 2) })
        } finally { Stop-App $app }
    }
    elseif ($name -eq "soak") {
        $app = Start-App @("-silent")
        try {
            function Invoke-Captures([int]$count) {
                foreach ($i in 1..$count) {
                    (Start-Process -FilePath $Bin -ArgumentList "-PrintScreen" -PassThru -WindowStyle Hidden).WaitForExit(10000) | Out-Null
                    Start-Sleep -Milliseconds 700
                }
            }
            Start-Sleep -Seconds 20
            $start = Get-Sample $app
            Invoke-Captures 1
            Start-Sleep -Seconds 90
            $one = Get-Sample $app
            Invoke-Captures 34
            Start-Sleep -Seconds 90
            $all = Get-Sample $app
            # A large capture is saved as JPEG
            $saved = @(Get-ChildItem -Recurse -File "$($app.Root)" | Where-Object Extension -in ".png", ".jpg").Count
            Save-Result $name ([ordered]@{ captures_saved = $saved; before = $start; after_1 = $one; after_35 = $all
                    growth_first_use_mb = [math]::Round($one.private_working_set_mb - $start.private_working_set_mb, 1)
                    growth_1_to_35_mb = [math]::Round($all.private_working_set_mb - $one.private_working_set_mb, 1) })
        } finally { Stop-App $app }
    }
    else { throw "unknown scenario $name" }
}
