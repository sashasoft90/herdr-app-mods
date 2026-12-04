# Opens a URL in a dedicated Microsoft Edge window beside Herdr.
# One Edge profile (%LOCALAPPDATA%\herdr-edge), one window: later URLs become tabs in it.
# On first launch the window is placed over the right part of the Herdr window.
# Usage: open.ps1 [url]   (no url: bring the window to front, or start it on a new tab)
param([string]$Url = "", [double]$Share = 0.45)

$ErrorActionPreference = "Stop"
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
if (-not (Test-Path $edge)) { $edge = "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe" }
$profileDir = Join-Path $env:LOCALAPPDATA "herdr-edge"

Add-Type -Namespace HerdrEdge -Name W -MemberDefinition @"
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint f);
[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
[DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
public struct RECT { public int Left, Top, Right, Bottom; }
"@
# Per-monitor DPI aware: rectangles are physical pixels on every display.
[void][HerdrEdge.W]::SetProcessDpiAwarenessContext([IntPtr](-4))

function Get-EdgeWindow {
  $needle = "*" + $profileDir + "*"
  $main = Get-CimInstance Win32_Process -Filter "Name='msedge.exe'" |
    Where-Object { $_.CommandLine -like $needle -and $_.CommandLine -notlike "*--type=*" } |
    Select-Object -First 1
  if (-not $main) { return [IntPtr]::Zero }
  $p = Get-Process -Id $main.ProcessId -ErrorAction SilentlyContinue
  if ($p) { return $p.MainWindowHandle }
  return [IntPtr]::Zero
}

$existing = Get-EdgeWindow
$base = @("--user-data-dir=$profileDir", "--no-first-run", "--no-default-browser-check")

if ($existing -ne [IntPtr]::Zero) {
  if ($Url) { Start-Process -FilePath $edge -ArgumentList ($base + @($Url)) }
  if ([HerdrEdge.W]::IsIconic($existing)) { [void][HerdrEdge.W]::ShowWindow($existing, 9) }
  [void][HerdrEdge.W]::SetForegroundWindow($existing)
  exit 0
}

$target = if ($Url) { $Url } else { "edge://newtab" }
Start-Process -FilePath $edge -ArgumentList ($base + @("--new-window", $target))

# Wait for the window, then lay it over the right part of Herdr.
$hwnd = [IntPtr]::Zero
for ($i = 0; $i -lt 40 -and $hwnd -eq [IntPtr]::Zero; $i++) {
  Start-Sleep -Milliseconds 250
  $hwnd = Get-EdgeWindow
}
$herdr = Get-Process -Name herdr-app -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if ($hwnd -eq [IntPtr]::Zero -or -not $herdr) { exit 0 }

$r = New-Object HerdrEdge.W+RECT
[void][HerdrEdge.W]::GetWindowRect($herdr.MainWindowHandle, [ref]$r)
$w = [int](($r.Right - $r.Left) * $Share)
[void][HerdrEdge.W]::ShowWindow($hwnd, 9)
[void][HerdrEdge.W]::SetWindowPos($hwnd, [IntPtr]::Zero, $r.Right - $w, $r.Top, $w, $r.Bottom - $r.Top, 0x0040)
[void][HerdrEdge.W]::SetForegroundWindow($hwnd)
exit 0
