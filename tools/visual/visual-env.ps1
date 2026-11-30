# Machine-specific setup shared by the tools/visual scripts. Dot-source it:
#   . (Join-Path $PSScriptRoot 'visual-env.ps1')
# Nothing here hard-codes a path on one PC. Optional tools are used only when
# present or named by a parameter or environment variable (README "Machine setup").

# None of these scripts runs cargo: build pod-app yourself (README "Build").
$PodVisualDir = $PSScriptRoot

# `powershell -File x.ps1 -Scenes a,b` passes one string 'a,b'; `-Command` and
# `&` pass an array. Accept both, trim, and drop empty items.
function Split-PodList([string[]]$Items) {
 @($Items | ForEach-Object { "$_" -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
}

# Runs $Block with [Console]::OutputEncoding set to UTF-8 (no BOM) and restores
# the previous encoding afterwards. Windows PowerShell decodes a native command's
# stdout (orca prints UTF-8) with that encoding; in a code page 949 console the
# Korean UIA names otherwise arrive as mojibake.
function Invoke-PodUtf8Output([scriptblock]$Block) {
 $saved = [Console]::OutputEncoding
 [Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
 try { & $Block } finally { [Console]::OutputEncoding = $saved }
}

# Why $Text is not a usable Korean UIA tree, or '' when it is. The fixture UI is
# Korean, so a tree without Hangul syllables (U+AC00..U+D7A3) is wrong. UTF-8 read
# as CP949 is lossy ('?' for invalid pairs) and still ~85% Hangul, but it turns
# about one Korean character in ten into a CJK ideograph (Hanja), which Pod's UI
# does not use: refuse a tree with at least 5 ideographs per 100 Hangul syllables.
function Test-PodTreeEncoding([string]$Text) {
 $hangul = 0; $hanja = 0
 foreach ($c in $Text.ToCharArray()) {
  $n = [int]$c
  if ($n -ge 0xAC00 -and $n -le 0xD7A3) { $hangul++ }
  elseif (($n -ge 0x4E00 -and $n -le 0x9FFF) -or ($n -ge 0xF900 -and $n -le 0xFAFF)) { $hanja++ }
 }
 if (-not $hangul) { return 'it has no Hangul' }
 if ($hanja -ge 5 -and $hanja * 20 -ge $hangul) { return "it looks like UTF-8 decoded as code page 949 (mojibake: $hanja CJK ideographs, $hangul Hangul)" }
 ''
}

# The UIA tree text of process $AppPid from `orca computer get-app-state`, read as
# UTF-8. Throws when the snapshot fails or the text is not a Korean tree.
function Get-PodAppTreeText([int]$AppPid) {
 $json = Invoke-PodUtf8Output { orca computer get-app-state --app "pid:$AppPid" --no-screenshot --json }.GetNewClosure()
 $state = $json | ConvertFrom-Json
 if (-not $state.ok) { throw 'Accessibility snapshot failed' }
 $text = [string]$state.result.snapshot.treeText
 $why = Test-PodTreeEncoding $text
 if ($why) { throw "UIA tree of pid $AppPid is unusable: $why. The orca output must be read as UTF-8 (Invoke-PodUtf8Output); see tools/visual/README.md." }
 $text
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
# Returns @{ Screen; AppDisplay } where AppDisplay is pod-app's --display value:
# 'primary' or 'secondary'. Not a monitor index: pod-app's display order need not
# match Screen.AllScreens. With several secondary monitors the app may open on
# another one first; the caller then moves the window onto Screen.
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
 @{ Screen = $screen; AppDisplay = $(if ($screen.Primary) { 'primary' } else { 'secondary' }) }
}
