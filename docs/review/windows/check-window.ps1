# Two checks on the real release app: is it a console program, and does a second start restore a minimized main window?
# Uses a throw-away personal folder and stops only the process it started. Close your own ShareX first.
#
#   powershell -ExecutionPolicy Bypass -File docs\review\windows\check-window.ps1
param([string]$Bin = "target\release\sharex-desktop.exe")
$ErrorActionPreference = "Stop"
$Bin = (Resolve-Path $Bin).Path
if (Get-Process sharex-desktop, ShareX -ErrorAction SilentlyContinue) { throw "A ShareX process is running; close it first." }

# The PE header names the subsystem: 2 = window program, 3 = console program (a console opens when started from Explorer)
$bytes = [IO.File]::ReadAllBytes($Bin)
$header = [BitConverter]::ToInt32($bytes, 0x3C)
"subsystem=$([BitConverter]::ToUInt16($bytes, $header + 24 + 68))"

Add-Type @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class Win {
    delegate bool EnumProc(IntPtr window, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint id);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int length);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr window);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int command);
    public static List<string> Windows(int process) {
        var found = new List<string>();
        EnumWindows((window, data) => {
            uint id; GetWindowThreadProcessId(window, out id);
            if (id == process && IsWindowVisible(window)) {
                var title = new StringBuilder(256); GetWindowText(window, title, 256);
                if (title.Length > 0) found.Add(window.ToInt64() + "|" + title);
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }
}
"@

$root = Join-Path ([IO.Path]::GetTempPath()) ("sx-win-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force "$root\p", "$root\d" | Out-Null
[IO.File]::WriteAllText("$root\p\ApplicationConfig.json", '{"ShowStartScreen": false}')
$env:SHAREX_PERSONAL_FOLDER = "$root\p"
$env:SHAREX_DOCUMENTS_FOLDER = "$root\d"
$app = Start-Process -FilePath $Bin -PassThru -RedirectStandardError "$root\app.log"
try {
    Start-Sleep -Seconds 4
    $main = [Win]::Windows($app.Id) | Where-Object { $_ -match "ShareX" } | Select-Object -First 1
    if (-not $main) { throw "no main window; visible: $([Win]::Windows($app.Id) -join ', ')" }
    $handle = [IntPtr][long]($main.Split("|")[0])
    "window=$($main.Split('|')[1]) minimized=$([Win]::IsIconic($handle))"
    [Win]::ShowWindow($handle, 6) | Out-Null   # SW_MINIMIZE
    Start-Sleep -Seconds 2
    "after minimize: minimized=$([Win]::IsIconic($handle))"
    (Start-Process -FilePath $Bin -PassThru).WaitForExit(10000) | Out-Null
    Start-Sleep -Seconds 3
    "after second start: minimized=$([Win]::IsIconic($handle))"
}
finally {
    if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force -Confirm:$false; $app.WaitForExit(5000) | Out-Null }
    Start-Sleep -Milliseconds 300
    Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
}
