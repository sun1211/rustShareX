# Is the app's see-through overlay really see-through? Starts the mouse highlighter with the app (a full-screen transparent
# window) and compares the screen before and after: a see-through window leaves most pixels as they were, an opaque one
# changes them (black). Only pixel counts are printed; no picture is kept. The throw-away folder is deleted at the end.
#
#   powershell -ExecutionPolicy Bypass -File docs\review\windows\check-transparency.ps1 -Backend gl
param([string]$Bin = "target\release\sharex-desktop.exe", [string]$Backend = "")
$ErrorActionPreference = "Stop"
$Bin = (Resolve-Path $Bin).Path
if (Get-Process sharex-desktop, ShareX -ErrorAction SilentlyContinue) { throw "A ShareX process is running; close it first." }

Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class Screen2 {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    delegate bool EnumProc(IntPtr window, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint id);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    public static List<Rect> Windows(int process) {
        var found = new List<Rect>();
        EnumWindows((window, data) => {
            uint id; GetWindowThreadProcessId(window, out id);
            Rect r;
            if (id == process && IsWindowVisible(window) && GetWindowRect(window, out r) && r.Right - r.Left > 100 && r.Bottom - r.Top > 30) found.Add(r);
            return true;
        }, IntPtr.Zero);
        return found;
    }
}
"@
[Screen2]::SetProcessDPIAware() | Out-Null

function Get-Shot($left, $top, $width, $height) {
    $bitmap = New-Object Drawing.Bitmap $width, $height
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($left, $top, 0, 0, $bitmap.Size)
    $graphics.Dispose()
    $bitmap
}

$root = Join-Path ([IO.Path]::GetTempPath()) ("sx-see-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force "$root\p", "$root\d" | Out-Null
$seed = '{"ShowStartScreen": false, "ApplicationVersion": "1.0.0", "DefaultTaskSettings": {"ToolsSettings": {"MouseHighlighterOptions": {"AutoActivate": true}}}}'
[IO.File]::WriteAllText("$root\p\ApplicationConfig.json", $seed)
$env:SHAREX_PERSONAL_FOLDER = "$root\p"
$env:SHAREX_DOCUMENTS_FOLDER = "$root\d"
$env:WGPU_BACKEND = $Backend
$before = Get-Shot 0 0 2560 1600
$app = Start-Process -FilePath $Bin -ArgumentList "-silent" -PassThru -RedirectStandardError "$root\app.log"
try {
    Start-Sleep -Seconds 7
    $after = Get-Shot 0 0 2560 1600
    $windows = [Screen2]::Windows($app.Id)
    "backend='$Backend' windows=$($windows.Count)"
    foreach ($r in $windows) {
        $same = 0; $black = 0; $count = 0
        for ($x = [math]::Max(0, $r.Left) + 12; $x -lt [math]::Min(2560, $r.Right) - 12; $x += 7) {
            for ($y = [math]::Max(0, $r.Top) + 12; $y -lt [math]::Min(1600, $r.Bottom) - 12; $y += 7) {
                $a = $before.GetPixel($x, $y); $b = $after.GetPixel($x, $y); $count++
                if ([math]::Abs($a.R - $b.R) + [math]::Abs($a.G - $b.G) + [math]::Abs($a.B - $b.B) -le 12) { $same++ }
                if ($b.R -lt 8 -and $b.G -lt 8 -and $b.B -lt 8) { $black++ }
            }
        }
        if ($count) { "  window $($r.Right - $r.Left)x$($r.Bottom - $r.Top) at $($r.Left),$($r.Top): unchanged={0:P0} black={1:P0}" -f ($same / $count), ($black / $count) }
    }
}
finally {
    if (-not $app.HasExited) { & taskkill /PID $app.Id /T /F | Out-Null }
    Start-Sleep -Seconds 1
    Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
}
