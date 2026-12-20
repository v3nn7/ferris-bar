<#
.SYNOPSIS
    FerrisShell v2 read-only verification test suite (PowerShell 5.1+).

.DESCRIPTION
    Executes end-to-end diagnostic checks without modifying system state:
      1. ferris-bench.exe against ferris_core.dll
      2. ferris-hash.exe verify-shell integrity check
      3. install.ps1 -Status check
      4. FerrisBar process live check
      5. Shell_TrayWnd hidden check (via ferris-watchdog.exe --status)

.PARAMETER Root
    Directory containing FerrisShell binaries and scripts. Defaults to $PSScriptRoot.

.PARAMETER BenchIterations
    Iteration count passed to ferris-bench.exe (default: 100000).
#>
[CmdletBinding()]
param(
    [string]$Root = $PSScriptRoot,

    [ValidateRange(1, 100000000)]
    [int]$BenchIterations = 100000
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrWhiteSpace($Root)) {
    $Root = 'C:\Users\v3nn7\.config\ferris-bar'
}
$Root = $Root.TrimEnd('\')

$BenchExe      = Join-Path $Root 'ferris-bench.exe'
$CoreDll       = Join-Path $Root 'ferris_core.dll'
$HashExe       = Join-Path $Root 'ferris-hash.exe'
$WatchdogExe   = Join-Path $Root 'ferris-watchdog.exe'
$InstallScript = Join-Path $Root 'install.ps1'

$Results = New-Object System.Collections.Generic.List[object]

function Add-CheckResult {
    param(
        [string]$Name,
        [bool]$Passed,
        [double]$ElapsedMs,
        [string]$Detail
    )
    $status = if ($Passed) { 'PASS' } else { 'FAIL' }
    $color  = if ($Passed) { 'Green' } else { 'Red' }
    $Results.Add([PSCustomObject]@{
        Test      = $Name
        Result    = $status
        TimeMs    = [math]::Round($ElapsedMs, 1)
        Detail    = $Detail
    }) | Out-Null
    Write-Host ('[{0}] {1} ({2:N1} ms) - {3}' -f $status, $Name, $ElapsedMs, $Detail) -ForegroundColor $color
}

function Invoke-NativeCapture {
    param(
        [string]$FilePath,
        [string[]]$Arguments
    )
    $prevPref = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $output = & $FilePath @Arguments 2>&1 | ForEach-Object { [string]$_ }
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prevPref
    }
    return [PSCustomObject]@{
        ExitCode = $code
        Lines    = @($output)
    }
}

Write-Host ''
Write-Host '=== FerrisShell v2 Test Suite ===' -ForegroundColor Cyan
Write-Host ('Root: ' + $Root) -ForegroundColor Gray
Write-Host ''

# 1. ferris-bench
$sw = [System.Diagnostics.Stopwatch]::StartNew()
if (-not (Test-Path -LiteralPath $BenchExe)) {
    $sw.Stop()
    Add-CheckResult -Name 'ferris-bench' -Passed $false -ElapsedMs $sw.Elapsed.TotalMilliseconds -Detail ('Missing binary: ' + $BenchExe)
} elseif (-not (Test-Path -LiteralPath $CoreDll)) {
    $sw.Stop()
    Add-CheckResult -Name 'ferris-bench' -Passed $false -ElapsedMs $sw.Elapsed.TotalMilliseconds -Detail ('Missing DLL: ' + $CoreDll)
} else {
    $res = Invoke-NativeCapture -FilePath $BenchExe -Arguments @($CoreDll, [string]$BenchIterations)
    $sw.Stop()
    foreach ($line in $res.Lines) { Write-Host ('     ' + $line) -ForegroundColor Gray }
    $ok = ($res.ExitCode -eq 0)
    $detail = if ($ok) { "exit 0 ($BenchIterations iters)" } else { "exit $($res.ExitCode)" }
    Add-CheckResult -Name 'ferris-bench' -Passed $ok -ElapsedMs $sw.Elapsed.TotalMilliseconds -Detail $detail
}

# 2. ferris-hash verify-shell
$sw = [System.Diagnostics.Stopwatch]::StartNew()
if (-not (Test-Path -LiteralPath $HashExe)) {
    $sw.Stop()
    Add-CheckResult -Name 'ferris-hash verify-shell' -Passed $false -ElapsedMs $sw.Elapsed.TotalMilliseconds -Detail ('Missing binary: ' + $HashExe)
} else {
    $res = Invoke-NativeCapture -FilePath $HashExe -Arguments @('verify-shell')
    $sw.Stop()
    foreach ($line in $res.Lines) {
        $fg = if ($line -match '\b(MISSING|ERROR|FAIL)\b') { 'Yellow' } else { 'Gray' }
        Write-Host ('     ' + $line) -ForegroundColor $fg
    }
    $ok = ($res.ExitCode -eq 0)
    $summaryLine = ($res.Lines | Where-Object { $_ -match '\bOK\b.*missing/error' } | Select-Object -Last 1)
    $detail = if ($summaryLine) { "exit $($res.ExitCode): $($summaryLine.Trim())" } else { "exit $($res.ExitCode)" }
    Add-CheckResult -Name 'ferris-hash verify-shell' -Passed $ok -ElapsedMs $sw.Elapsed.TotalMilliseconds -Detail $detail
}

# 3. install.ps1 -Status
$sw = [System.Diagnostics.Stopwatch]::StartNew()
if (-not (Test-Path -LiteralPath $InstallScript)) {
    $sw.Stop()
    Add-CheckResult -Name 'install.ps1 -Status' -Passed $false -ElapsedMs $sw.Elapsed.TotalMilliseconds -Detail ('Missing script: ' + $InstallScript)
} else {
    $res = Invoke-NativeCapture -FilePath 'powershell.exe' -Arguments @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $InstallScript, '-Status')
    $sw.Stop()
    foreach ($line in $res.Lines) { Write-Host ('     ' + $line) -ForegroundColor Gray }
    $ok = ($res.ExitCode -eq 0)
    Add-CheckResult -Name 'install.ps1 -Status' -Passed $ok -ElapsedMs $sw.Elapsed.TotalMilliseconds -Detail "exit $($res.ExitCode)"
}

# 4. FerrisBar live check
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$procs = @(Get-Process -Name 'FerrisBar' -ErrorAction SilentlyContinue)
$sw.Stop()
if ($procs.Count -gt 0) {
    $unresponsive = @($procs | Where-Object { -not $_.Responding })
    $pidList = ($procs | ForEach-Object { $_.Id }) -join ', '
    if ($unresponsive.Count -eq 0) {
        Add-CheckResult -Name 'FerrisBar live' -Passed $true -ElapsedMs $sw.Elapsed.TotalMilliseconds -Detail "running & responding (PID: $pidList)"
    } else {
        $badPids = ($unresponsive | ForEach-Object { $_.Id }) -join ', '
        Add-CheckResult -Name 'FerrisBar live' -Passed $false -ElapsedMs $sw.Elapsed.TotalMilliseconds -Detail "not responding (PID: $badPids)"
    }
} else {
    Add-CheckResult -Name 'FerrisBar live' -Passed $false -ElapsedMs $sw.Elapsed.TotalMilliseconds -Detail 'process not running'
}

# 5. Shell_TrayWnd hidden check
$sw = [System.Diagnostics.Stopwatch]::StartNew()
if (-not (Test-Path -LiteralPath $WatchdogExe)) {
    $sw.Stop()
    Add-CheckResult -Name 'Shell_TrayWnd hidden' -Passed $false -ElapsedMs $sw.Elapsed.TotalMilliseconds -Detail ('Missing binary: ' + $WatchdogExe)
} else {
    $res = Invoke-NativeCapture -FilePath $WatchdogExe -Arguments @('--status')
    $sw.Stop()
    $trayLine = ($res.Lines | Where-Object { $_ -match '^Shell_TrayWnd\b' } | Select-Object -First 1)
    $isHidden = ($res.ExitCode -eq 0 -and $null -ne $trayLine -and $trayLine -match ':\s*HIDDEN\b')
    $detail = if ($null -ne $trayLine) { $trayLine.Trim() } else { "exit $($res.ExitCode), Shell_TrayWnd line not found" }
    Add-CheckResult -Name 'Shell_TrayWnd hidden' -Passed $isHidden -ElapsedMs $sw.Elapsed.TotalMilliseconds -Detail $detail
}

# Summary
Write-Host ''
Write-Host '=== Summary ===' -ForegroundColor Cyan
$Results | Format-Table -AutoSize | Out-String | ForEach-Object { Write-Host $_.TrimEnd() }

$passedCount = @($Results | Where-Object { $_.Result -eq 'PASS' }).Count
$failedCount = @($Results | Where-Object { $_.Result -eq 'FAIL' }).Count
$summaryColor = if ($failedCount -eq 0) { 'Green' } else { 'Yellow' }
Write-Host ("{0} passed, {1} failed" -f $passedCount, $failedCount) -ForegroundColor $summaryColor

if ($failedCount -gt 0) {
    exit 1
}
exit 0
