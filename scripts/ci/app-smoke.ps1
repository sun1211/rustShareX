# Starts the real app on the desktop of this machine, takes captures with real keys and with a second launch, and checks the
# files. Pictures and logs go to `target/smoke/`. Exit code 1 when a capture failed.
$out = Join-Path (Get-Location) "target/smoke"
New-Item -ItemType Directory -Force $out | Out-Null
$env:SHAREX_PERSONAL_FOLDER = Join-Path $out "personal"
$script:failed = $false
Add-Type -Namespace Win -Name Keys -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

# A picture of the whole screen taken by Windows itself
function Save-Screen($name) {
    $bounds = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
    [System.Drawing.Graphics]::FromImage($bitmap).CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
    $bitmap.Save((Join-Path $out $name))
}

# Presses the keys in order and lets them go in reverse
function Send-Keys([byte[]]$keys) {
    foreach ($key in $keys) { [Win.Keys]::keybd_event($key, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 50 }
    [array]::Reverse($keys)
    foreach ($key in $keys) { [Win.Keys]::keybd_event($key, 0, 2, [UIntPtr]::Zero) }
}

function Get-Pictures {
    @(Get-ChildItem $env:SHAREX_PERSONAL_FOLDER -Recurse -Filter *.png -ErrorAction SilentlyContinue | Where-Object FullName -Like "*Screenshots*")
}

# Waits until there are more pictures than before
function Wait-Capture($before, $what) {
    foreach ($i in 1..40) {
        if ((Get-Pictures).Count -gt $before) { Write-Host "PASS $what"; return }
        Start-Sleep -Milliseconds 500
    }
    Write-Host "FAIL $what"
    $script:failed = $true
}

# Windows 11 gives Print Screen to its Snipping Tool; this is what the original installer offers to change (flow 03, section 5)
Set-ItemProperty "HKCU:\Control Panel\Keyboard" PrintScreenKeyForSnippingEnabled 0 -Type DWord
Stop-Process -Name explorer -Force -ErrorAction SilentlyContinue
Start-Sleep 5
$notepad = Start-Process notepad -PassThru
$app = Start-Process target\debug\sharex-desktop.exe -PassThru -RedirectStandardError (Join-Path $out "app.err.log") -RedirectStandardOutput (Join-Path $out "app.log")
# Until the main window is there, then a moment for the hotkeys
$clock = [System.Diagnostics.Stopwatch]::StartNew()
while ($clock.Elapsed.TotalSeconds -lt 90) {
    $app.Refresh()
    if ($app.HasExited -or $app.MainWindowHandle -ne 0) { break }
    Start-Sleep -Milliseconds 500
}
Write-Host "main window after $([int]$clock.Elapsed.TotalSeconds) s: '$($app.MainWindowTitle)'"
Start-Sleep 10
Save-Screen "start.png"

$before = (Get-Pictures).Count
Send-Keys 0x2C
Wait-Capture $before "PrintScreen captures the screen"
$before = (Get-Pictures).Count
Send-Keys 0x12, 0x2C
Wait-Capture $before "Alt+PrintScreen captures the active window"
$before = (Get-Pictures).Count
$second = Start-Process target\debug\sharex-desktop.exe -ArgumentList "-PrintScreen" -PassThru
if (-not $second.WaitForExit(20000)) { Write-Host "FAIL the second launch does not end"; $script:failed = $true; $second.Kill() }
Wait-Capture $before "a second launch hands its command to the running app"
Save-Screen "end.png"

foreach ($file in Get-Pictures) {
    $image = [System.Drawing.Image]::FromFile($file.FullName)
    Write-Host "$($file.Name): $($image.Width) x $($image.Height)"
    $image.Dispose()
}
if ($app.HasExited) { Write-Host "FAIL the app has ended with $($app.ExitCode)"; $script:failed = $true }
Stop-Process -Id $app.Id, $notepad.Id -ErrorAction SilentlyContinue
Get-Content (Join-Path $out "app.err.log") -Tail 40
Get-ChildItem $env:SHAREX_PERSONAL_FOLDER -Recurse -Filter *.txt | Get-Content -Tail 40
# The log is the only part of a run that is readable everywhere, so small copies of the pictures go there
foreach ($file in @(Get-ChildItem $out -Filter *.png) + @(Get-Pictures)) {
    $image = [System.Drawing.Image]::FromFile($file.FullName)
    $small = New-Object System.Drawing.Bitmap $image, 640, ([int](640 * $image.Height / $image.Width))
    $stream = New-Object System.IO.MemoryStream
    $small.Save($stream, [System.Drawing.Imaging.ImageFormat]::Jpeg)
    Write-Host "PICTURE $($file.Name) $([Convert]::ToBase64String($stream.ToArray()))"
}
if ($script:failed) { exit 1 }
