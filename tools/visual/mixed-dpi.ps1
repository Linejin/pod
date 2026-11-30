$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'capture.ps1') -HelpersOnly
$out = Join-Path $root 'crates/pod-app/qa/d3/mixed-dpi'
New-Item -ItemType Directory -Force $out | Out-Null
$config = Join-Path $root ('target/visual/'+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force $config | Out-Null
$old = $env:POD_APP_CONFIG_DIR
$env:POD_APP_CONFIG_DIR = $config
[IO.File]::WriteAllText((Join-Path $config 'settings.json'), '{"theme":"dark","reduced_motion":true,"font":"Malgun Gothic"}')
$screens = [Windows.Forms.Screen]::AllScreens
$primary = $screens | Where-Object Primary | Select-Object -First 1
# Secondary: same choice as capture.ps1 (POD_VISUAL_DISPLAY, fit check for 1024x700).
$secondary = (Get-PodCaptureMonitor '' 1024 700).Screen
if (-not $primary -or $secondary.Primary) { throw 'Mixed-DPI test needs a non-primary monitor (POD_VISUAL_DISPLAY must not select the primary one)' }
Invoke-PodCpuGate
$app = Start-Process (Resolve-PodAppExe $root) -ArgumentList '--ui-fixture --display secondary --no-sound --fixture-scene settings' -PassThru
$results = @()
try {
 for ($i=0; $i -lt 100; $i++) { $app.Refresh(); if ($app.MainWindowHandle -ne 0) { break }; Start-Sleep -Milliseconds 100 }
 $h = $app.MainWindowHandle
 if ($h -eq 0) { throw 'No fixture window' }
 [void][PodCapture]::ShowWindow($h,4)
 $step = 0
 foreach ($screen in @($secondary,$primary,$secondary)) {
  # Move without activation, then measure actual target DPI before sizing.
  [void][PodCapture]::SetWindowPos($h,[IntPtr]::Zero,$screen.WorkingArea.X+24,$screen.WorkingArea.Y+24,1000,700,0x14)
  Start-Sleep -Milliseconds 500
  $dpi = [PodCapture]::GetDpiForWindow($h)
  $width = [int](1024*$dpi/96); $height = [int](700*$dpi/96)
  [void][PodCapture]::SetWindowPos($h,[IntPtr]::Zero,$screen.WorkingArea.X+24,$screen.WorkingArea.Y+24,$width,$height,0x14)
  Start-Sleep -Seconds 2
  $r = New-Object PodCapture+RECT
  [void][PodCapture]::GetWindowRect($h,[ref]$r)
  $bitmap = New-Object Drawing.Bitmap ($r.R-$r.L),($r.B-$r.T)
  $graphics = [Drawing.Graphics]::FromImage($bitmap); $dc = $graphics.GetHdc()
  try { $ok = [PodCapture]::PrintWindow($h,$dc,2) } finally { $graphics.ReleaseHdc($dc); $graphics.Dispose() }
  if (-not $ok) { $bitmap.Dispose(); throw 'PrintWindow failed' }
  $name = "$step-$dpi-dpi.png"; $bitmap.Save((Join-Path $out $name)); $bitmap.Dispose()
  $results += [pscustomobject]@{Image=$name;DPI=[PodCapture]::GetDpiForWindow($h);Primary=$screen.Primary;Rect=@($r.L,$r.T,$r.R,$r.B);LogicalSize=@(1024,700)}
  $step++
 }
} finally {
 if (-not $app.HasExited) { [void]$app.CloseMainWindow(); if (-not $app.WaitForExit(5000)) { Stop-Process -Id $app.Id } }
 $env:POD_APP_CONFIG_DIR = $old
}
$results | ConvertTo-Json -Depth 4 | Set-Content -Encoding UTF8 (Join-Path $out 'manifest.json')
$results | Format-Table
