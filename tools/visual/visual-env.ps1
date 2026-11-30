# Machine-specific setup shared by the tools/visual scripts. Dot-source it:
#   . (Join-Path $PSScriptRoot 'visual-env.ps1')
# Nothing here hard-codes a path on one PC. Optional tools are used only when
# present or named by a parameter or environment variable (README "Machine setup").

# `powershell -File x.ps1 -Scenes a,b` passes one string 'a,b'; `-Command` and
# `&` pass an array. Accept both, trim, and drop empty items.
$PodVisualDir = $PSScriptRoot

function Split-PodList([string[]]$Items) {
 @($Items | ForEach-Object { "$_" -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
}

# Build environment for scripts that may start cargo. Clears CARGO_TARGET_DIR (this
# worktree's target/), keeps an existing RUSTC_WRAPPER, and otherwise uses sccache
# only when $env:POD_SCCACHE names an existing file or `sccache` is on PATH.
function Initialize-PodBuildEnv {
 Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
 if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = '4' }
 if ($env:RUSTC_WRAPPER) { return }
 $sccache = $null
 if ($env:POD_SCCACHE) {
  if (Test-Path -LiteralPath $env:POD_SCCACHE -PathType Leaf) { $sccache = $env:POD_SCCACHE }
  else { Write-Warning "POD_SCCACHE '$env:POD_SCCACHE' not found; building without sccache" }
 } else {
  $cmd = Get-Command sccache -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
  if ($cmd) { $sccache = $cmd.Source }
 }
 if ($sccache) { $env:RUSTC_WRAPPER = $sccache }
}

# Waits for CPU headroom before starting an app. Gate script, in order: -Path,
# $env:POD_CPU_GATE, then the repository's tools/cpu-gate.ps1. 'off' (either
# source) or a missing script skips the gate; a missing named script warns.
function Invoke-PodCpuGate([string]$Path = '', [int]$MaxPct = 70, [int]$MaxCargo = 1) {
 $named = $true
 if (-not $Path) { $Path = $env:POD_CPU_GATE }
 if (-not $Path) { $Path = Join-Path $PodVisualDir '../cpu-gate.ps1'; $named = $false }
 if ($Path -eq 'off') { return }
 if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
  if ($named) { Write-Warning "CPU gate '$Path' not found; continuing without it" }
  return
 }
 & $Path -MaxPct $MaxPct -MaxCargo $MaxCargo
}

# The pod-app.exe to launch: -AppExe, else $env:POD_VISUAL_APP_EXE, else this
# worktree's target/release/pod-app.exe. Fails with the build command when absent.
function Resolve-PodAppExe([string]$Root, [string]$AppExe = '') {
 if (-not $AppExe) { $AppExe = $env:POD_VISUAL_APP_EXE }
 if (-not $AppExe) { $AppExe = Join-Path $Root 'target/release/pod-app.exe' }
 if (-not (Test-Path -LiteralPath $AppExe -PathType Leaf)) {
  throw "pod-app not found: $AppExe. Build it with 'cargo build --locked -p pod-app --release', or pass -AppExe <path to pod-app.exe> (or set POD_VISUAL_APP_EXE)."
 }
 (Resolve-Path -LiteralPath $AppExe).Path
}

# DISPLAY3 for \\.\DISPLAY3.
function Get-PodMonitorName($m) { $m.DeviceName -replace '^\\\\\.\\', '' }

function Format-PodMonitor($m) {
 $w = $m.WorkingArea
 $kind = if ($m.Primary) { 'primary' } else { 'secondary' }
 '{0} ({1}, working area {2}x{3} at {4},{5})' -f (Get-PodMonitorName $m), $kind, $w.Width, $w.Height, $w.X, $w.Y
}

# Picks the monitor for a $Width x $Height physical-pixel window placed at the
# working area +24 px. -Display: primary, secondary (default; the first non-primary
# monitor the window fits on), or a device name such as DISPLAY3 or \\.\DISPLAY3.
# Empty uses $env:POD_VISUAL_DISPLAY, then secondary. Call after the process is
# per-monitor DPI aware (capture.ps1 does this), so sizes are physical pixels.
# Returns @{ Screen; AppDisplay } where AppDisplay is pod-app's --display value
# (the monitor's index; the app falls back to primary, and the window is moved
# onto Screen afterwards anyway).
function Get-PodCaptureMonitor([string]$Display = '', [int]$Width, [int]$Height, [int]$Margin = 24) {
 Add-Type -AssemblyName System.Windows.Forms
 if (-not $Display) { $Display = $env:POD_VISUAL_DISPLAY }
 if (-not $Display) { $Display = 'secondary' }
 $screens = @([Windows.Forms.Screen]::AllScreens)
 $fits = { param($m) ($Width + $Margin) -le $m.WorkingArea.Width -and ($Height + $Margin) -le $m.WorkingArea.Height }
 switch -regex ($Display) {
  '^primary$' { $candidates = @($screens | Where-Object Primary) }
  '^secondary$' {
   $candidates = @($screens | Where-Object { -not $_.Primary })
   if (-not $candidates.Count) { throw "No secondary monitor. Use -Display primary. Monitors: $((@($screens | ForEach-Object { Format-PodMonitor $_ })) -join '; ')" }
  }
  default {
   $want = '\\.\' + ($Display -replace '^\\\\\.\\', '')
   $candidates = @($screens | Where-Object { $_.DeviceName -ieq $want })
   if (-not $candidates.Count) { throw "Unknown -Display '$Display'. Use primary, secondary or one of: $((@($screens | ForEach-Object { Format-PodMonitor $_ })) -join '; ')" }
  }
 }
 $screen = $candidates | Where-Object { & $fits $_ } | Select-Object -First 1
 if (-not $screen) {
  $tried = (@($candidates | ForEach-Object { Format-PodMonitor $_ })) -join '; '
  # Secondary monitors first: captures normally stay off the user's main screen.
  $ordered = @($screens | Where-Object { -not $_.Primary }) + @($screens | Where-Object Primary)
  $others = @($ordered | Where-Object { ($candidates -notcontains $_) -and (& $fits $_) } | ForEach-Object { Get-PodMonitorName $_ })
  $hint = if ($others.Count) { "pass -Display $($others[0]) (fits: $($others -join ', ')), or " } else { '' }
  throw "Capture window ${Width}x${Height} (+$Margin px offset) does not fit -Display $Display`: $tried. Fix: ${hint}use a smaller -Width/-Height (e.g. -Width 1024 -Height 700)."
 }
 if ($Display -eq 'secondary' -and $screen -ne $candidates[0]) {
  Write-Host "Capture: $(Format-PodMonitor $candidates[0]) is too small for ${Width}x${Height}; using $(Format-PodMonitor $screen)"
 }
 @{ Screen = $screen; AppDisplay = [string][array]::IndexOf($screens, $screen) }
}
