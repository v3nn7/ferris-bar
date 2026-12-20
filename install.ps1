<#
.SYNOPSIS
    FerrisShell v2 one-click installer and manager (PowerShell 5.1+).

.DESCRIPTION
    Manages installation, status checks, taskbar recovery, and uninstallation for FerrisShell v2
    located in C:\Users\v3nn7\.config\ferris-bar (or the directory containing this script).
    Automatically self-elevates via UAC for -Install (including -Autostart) and -Uninstall
    (including -Purge). -Status and -RestoreTaskbar run without UAC prompts.

.PARAMETER Install
    Default action. Verifies binaries with ferris-hash.exe, builds FerrisBar.exe via build.ps1
    if missing, adds the install directory to User PATH idempotently, creates the Start Menu
    shortcut "FerrisShell", and optionally configures autostart when -Autostart is supplied.

.PARAMETER Autostart
    Used with -Install. Registers an elevated Scheduled Task named "FerrisBar" (AtLogOn,
    RunLevel Highest, no UAC prompt on logon) and removes any legacy HKCU Run entry.

.PARAMETER Status
    Displays running PIDs, Windows taskbar visibility via ferris-watchdog.exe --status,
    autostart registry entry, User PATH / shortcut status, and binary checksums.

.PARAMETER RestoreTaskbar
    Safely executes restore-taskbar.ps1 to show the Windows taskbar and stop FerrisBar.

.PARAMETER Uninstall
    Restores the Windows taskbar FIRST, stops FerrisBar and ferris-watchdog processes, removes
    the Run registry entry, removes the User PATH entry, and removes the Start Menu shortcut.
    Preserves configuration files unless -Purge is specified.

.PARAMETER Purge
    Used with -Uninstall. Also removes user configuration, state, and log files.
#>
[CmdletBinding(DefaultParameterSetName = 'Install')]
param(
    [Parameter(ParameterSetName = 'Install')]
    [switch]$Install,

    [Parameter(ParameterSetName = 'Install')]
    [switch]$Autostart,

    [Parameter(ParameterSetName = 'Status', Mandatory = $true)]
    [switch]$Status,

    [Parameter(ParameterSetName = 'RestoreTaskbar', Mandatory = $true)]
    [switch]$RestoreTaskbar,

    [Parameter(ParameterSetName = 'Uninstall', Mandatory = $true)]
    [switch]$Uninstall,

    [Parameter(ParameterSetName = 'Uninstall')]
    [switch]$Purge
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# ---------------------------------------------------------------------------
# Paths & Constants
# ---------------------------------------------------------------------------
$Root = $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($Root)) {
    $Root = 'C:\Users\v3nn7\.config\ferris-bar'
}
$Root = $Root.TrimEnd('\')

$ExePath        = Join-Path $Root 'FerrisBar.exe'
$BuildScript    = Join-Path $Root 'build.ps1'
$RestoreScript  = Join-Path $Root 'restore-taskbar.ps1'
$HashExe        = Join-Path $Root 'ferris-hash.exe'
$WatchdogExe    = Join-Path $Root 'ferris-watchdog.exe'
$RunKeyPath     = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$RunValueName   = 'FerrisBar'
$TaskName       = 'FerrisBar'
$ProgramsDir    = [Environment]::GetFolderPath('Programs')
$ShortcutPath   = Join-Path $ProgramsDir 'FerrisShell.lnk'

$ConfigStateFiles = @(
    'config.ini',
    'hotkeys.ini',
    'telemetry.env',
    'launcher-history.txt',
    'install_id.txt',
    '.first_run_sent',
    'ferris.log',
    'ferris.log.old'
)

# ---------------------------------------------------------------------------
# Colored Output Helpers
# ---------------------------------------------------------------------------
function Write-Banner {
    param([string]$Title)
    Write-Host ''
    Write-Host ('=== ' + $Title + ' ===') -ForegroundColor Cyan
}

function Write-Step {
    param([string]$Message)
    Write-Host ('[..] ' + $Message) -ForegroundColor Cyan
}

function Write-Ok {
    param([string]$Message)
    Write-Host ('[OK] ' + $Message) -ForegroundColor Green
}

function Write-Warn {
    param([string]$Message)
    Write-Host ('[!!] ' + $Message) -ForegroundColor Yellow
}

function Write-Err {
    param([string]$Message)
    Write-Host ('[XX] ' + $Message) -ForegroundColor Red
}

function Write-Info {
    param([string]$Message)
    Write-Host ('     ' + $Message) -ForegroundColor Gray
}

# ---------------------------------------------------------------------------
# Utility Helpers
# ---------------------------------------------------------------------------
function Normalize-DirPath {
    param([string]$Path)
    if ([string]::IsNullOrWhiteSpace($Path)) { return '' }
    return $Path.Trim().Trim('"').TrimEnd('\')
}

function Test-InUserPath {
    param([string]$TargetDir)
    $normTarget = Normalize-DirPath $TargetDir
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if ([string]::IsNullOrWhiteSpace($userPath)) { return $false }
    foreach ($entry in ($userPath -split ';')) {
        if ((Normalize-DirPath $entry).Equals($normTarget, [StringComparison]::OrdinalIgnoreCase)) {
            return $true
        }
    }
    return $false
}

function Add-ToUserPath {
    param([string]$TargetDir)
    $normTarget = Normalize-DirPath $TargetDir
    if (Test-InUserPath $normTarget) {
        Write-Ok ('User PATH already contains: ' + $normTarget)
        return
    }
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $parts = @()
    if (-not [string]::IsNullOrWhiteSpace($userPath)) {
        $parts = @($userPath -split ';' | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
    }
    $parts += $normTarget
    $newUserPath = ($parts -join ';')
    [Environment]::SetEnvironmentVariable('Path', $newUserPath, 'User')

    # Keep current session synchronized
    if (-not (($env:Path -split ';') | Where-Object { (Normalize-DirPath $_).Equals($normTarget, [StringComparison]::OrdinalIgnoreCase) })) {
        $env:Path = ($env:Path.TrimEnd(';')) + ';' + $normTarget
    }
    Write-Ok ('Added to User PATH: ' + $normTarget)
}

function Remove-FromUserPath {
    param([string]$TargetDir)
    $normTarget = Normalize-DirPath $TargetDir
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if ([string]::IsNullOrWhiteSpace($userPath)) {
        Write-Info 'User PATH is empty; nothing to remove.'
        return
    }
    $original = @($userPath -split ';')
    $filtered = @($original | Where-Object {
        -not [string]::IsNullOrWhiteSpace($_) -and
        -not (Normalize-DirPath $_).Equals($normTarget, [StringComparison]::OrdinalIgnoreCase)
    })
    if ($filtered.Count -eq ($original | Where-Object { -not [string]::IsNullOrWhiteSpace($_) }).Count) {
        Write-Info ('User PATH does not contain: ' + $normTarget)
        return
    }
    [Environment]::SetEnvironmentVariable('Path', ($filtered -join ';'), 'User')
    Write-Ok ('Removed from User PATH: ' + $normTarget)
}

function Get-AutostartValue {
    try {
        $prop = Get-ItemProperty -Path $RunKeyPath -Name $RunValueName -ErrorAction SilentlyContinue
        if ($null -ne $prop -and $null -ne $prop.$RunValueName) {
            return [string]$prop.$RunValueName
        }
    } catch { }
    return $null
}

function Get-AutostartTask {
    try {
        return Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
    } catch {
        return $null
    }
}

function Set-AutostartTask {
    param(
        [string]$TargetExe,
        [string]$WorkingDir
    )
    $userId = $env:USERDOMAIN + '\' + $env:USERNAME
    if ([string]::IsNullOrWhiteSpace($env:USERDOMAIN)) {
        $userId = $env:USERNAME
    }

    $action    = New-ScheduledTaskAction -Execute $TargetExe -WorkingDirectory $WorkingDir
    $trigger   = New-ScheduledTaskTrigger -AtLogOn -User $userId
    $principal = New-ScheduledTaskPrincipal -UserId $userId -LogonType Interactive -RunLevel Highest
    $settings  = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
        -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew

    Register-ScheduledTask -TaskName $TaskName `
        -Action $action `
        -Trigger $trigger `
        -Principal $principal `
        -Settings $settings `
        -Description 'FerrisShell v2 Taskbar & Shell (elevated logon, no UAC prompt)' `
        -Force | Out-Null

    Write-Ok ('Scheduled Task registered: ' + $TaskName + ' (AtLogOn, RunLevel=Highest, User=' + $userId + ')')

    # Remove legacy Run key so FerrisBar does not double-launch
    if ($null -ne (Get-AutostartValue)) {
        Remove-ItemProperty -Path $RunKeyPath -Name $RunValueName -ErrorAction Stop
        Write-Ok ('Removed legacy Run registry entry: ' + $RunKeyPath + '\' + $RunValueName)
    }
}

function Remove-AutostartTask {
    $task = Get-AutostartTask
    if ($null -eq $task) {
        Write-Info ('Scheduled Task not present: ' + $TaskName)
        return
    }
    Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false -ErrorAction Stop
    Write-Ok ('Unregistered Scheduled Task: ' + $TaskName)
}

function Remove-AutostartValue {
    $current = Get-AutostartValue
    if ($null -eq $current) {
        Write-Info ('Autostart entry not present: ' + $RunValueName)
        return
    }
    Remove-ItemProperty -Path $RunKeyPath -Name $RunValueName -ErrorAction Stop
    Write-Ok ('Removed autostart entry: ' + $RunKeyPath + '\' + $RunValueName)
}

function New-StartMenuShortcut {
    param(
        [string]$LinkPath,
        [string]$TargetExe,
        [string]$WorkingDir
    )
    $linkDir = Split-Path -Path $LinkPath -Parent
    if (-not (Test-Path -LiteralPath $linkDir)) {
        New-Item -Path $linkDir -ItemType Directory -Force | Out-Null
    }
    $shell = New-Object -ComObject WScript.Shell
    try {
        $sc = $shell.CreateShortcut($LinkPath)
        $sc.TargetPath = $TargetExe
        $sc.WorkingDirectory = $WorkingDir
        $sc.Description = 'FerrisShell v2 Taskbar & Shell'
        $sc.IconLocation = $TargetExe + ',0'
        $sc.Save()
    } finally {
        [System.Runtime.InteropServices.Marshal]::ReleaseComObject($shell) | Out-Null
    }
    Write-Ok ('Start Menu shortcut created/updated: ' + $LinkPath)
}

function Remove-StartMenuShortcut {
    param([string]$LinkPath)
    if (-not (Test-Path -LiteralPath $LinkPath)) {
        Write-Info ('Start Menu shortcut not present: ' + $LinkPath)
        return
    }
    Remove-Item -LiteralPath $LinkPath -Force -ErrorAction Stop
    Write-Ok ('Removed Start Menu shortcut: ' + $LinkPath)
}

function Invoke-BinaryVerification {
    if (-not (Test-Path -LiteralPath $HashExe)) {
        Write-Warn ('ferris-hash.exe not found at: ' + $HashExe)
        return $false
    }
    $prevPref = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $lines = & $HashExe verify-shell 2>&1
        $exitCode = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prevPref
    }
    foreach ($line in $lines) {
        $text = [string]$line
        if ($text -match '\bMISSING\b|\bERROR\b|\bFAIL\b') {
            Write-Host ('     ' + $text) -ForegroundColor Yellow
        } elseif ($text -match '\bOK\b') {
            Write-Host ('     ' + $text) -ForegroundColor Green
        } else {
            Write-Host ('     ' + $text) -ForegroundColor Gray
        }
    }
    if ($exitCode -eq 0) {
        Write-Ok 'Binary verification passed (exit 0).'
        return $true
    }
    Write-Warn ('Binary verification reported missing/error items (exit ' + $exitCode + ').')
    return $false
}

function Invoke-RestoreTaskbar {
    Write-Step 'Restoring Windows taskbar...'
    if (-not (Test-Path -LiteralPath $RestoreScript)) {
        Write-Err ('restore-taskbar.ps1 not found at: ' + $RestoreScript)
        throw ('Missing restore script: ' + $RestoreScript)
    }
    $prevPref = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $RestoreScript
        $exitCode = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prevPref
    }
    if ($exitCode -ne 0) {
        Write-Warn ('restore-taskbar.ps1 exited with code ' + $exitCode)
        return $false
    }
    Write-Ok 'Windows taskbar restore script completed.'
    return $true
}

function Stop-FerrisProcesses {
    $names = @('FerrisBar', 'ferris-watchdog')
    foreach ($name in $names) {
        $procs = @(Get-Process -Name $name -ErrorAction SilentlyContinue)
        if ($procs.Count -eq 0) {
            Write-Info ($name + ': not running.')
            continue
        }
        $pidList = ($procs | ForEach-Object { $_.Id }) -join ', '
        Write-Step ('Stopping ' + $name + ' (PID: ' + $pidList + ')...')
        foreach ($p in $procs) {
            try {
                Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
            } catch { }
        }
        try {
            $procs | Wait-Process -Timeout 5 -ErrorAction SilentlyContinue
        } catch { }
        Write-Ok ('Stopped ' + $name + ' (PID: ' + $pidList + ').')
    }
}

# ---------------------------------------------------------------------------
# Action Implementations
# ---------------------------------------------------------------------------
function Invoke-InstallAction {
    Write-Banner 'FerrisShell v2 Installer'
    Write-Info ('Install directory: ' + $Root)

    if (-not (Test-Path -LiteralPath $Root)) {
        Write-Err ('Install directory does not exist: ' + $Root)
        exit 1
    }

    # 1. Build FerrisBar.exe if missing
    if (-not (Test-Path -LiteralPath $ExePath)) {
        Write-Step 'FerrisBar.exe not found; running build.ps1...'
        if (-not (Test-Path -LiteralPath $BuildScript)) {
            Write-Err ('build.ps1 not found at: ' + $BuildScript)
            exit 1
        }
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $BuildScript
        if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $ExePath)) {
            Write-Err ('Build failed (exit ' + $LASTEXITCODE + ').')
            exit 1
        }
        Write-Ok 'Built FerrisBar.exe successfully.'
    } else {
        Write-Ok ('FerrisBar.exe found: ' + $ExePath)
    }

    # 2. Verify binaries with ferris-hash.exe verify-shell
    Write-Step 'Verifying binaries with ferris-hash.exe verify-shell...'
    $null = Invoke-BinaryVerification

    # 3. Add directory to User PATH idempotently
    Write-Step 'Configuring User PATH...'
    Add-ToUserPath -TargetDir $Root

    # 4. Create Start Menu shortcut
    Write-Step 'Creating Start Menu shortcut...'
    New-StartMenuShortcut -LinkPath $ShortcutPath -TargetExe $ExePath -WorkingDir $Root

    # 5. Optional Autostart (elevated Scheduled Task, no UAC prompt on logon)
    if ($Autostart) {
        Write-Step 'Configuring elevated autostart Scheduled Task...'
        Set-AutostartTask -TargetExe $ExePath -WorkingDir $Root
    } else {
        Write-Info 'Autostart skipped (pass -Autostart to register elevated Scheduled Task).'
    }

    Write-Banner 'Install Complete'
    Write-Ok 'FerrisShell v2 is ready. Run install.ps1 -Status to inspect runtime state.'
}

function Invoke-StatusAction {
    Write-Banner 'FerrisShell v2 Status'
    Write-Info ('Directory: ' + $Root)

    # 1. Running PIDs
    Write-Host ''
    Write-Host 'Processes:' -ForegroundColor White
    foreach ($name in @('FerrisBar', 'ferris-watchdog')) {
        $procs = @(Get-Process -Name $name -ErrorAction SilentlyContinue)
        if ($procs.Count -gt 0) {
            $pidText = ($procs | ForEach-Object { $_.Id }) -join ', '
            Write-Ok ($name + ' running (PID: ' + $pidText + ')')
        } else {
            Write-Info ($name + ': not running')
        }
    }

    # 2. Taskbar visibility via ferris-watchdog.exe --status
    Write-Host ''
    Write-Host 'Taskbar Visibility:' -ForegroundColor White
    if (Test-Path -LiteralPath $WatchdogExe) {
        $prevPref = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        try {
            $tbLines = & $WatchdogExe --status 2>&1
            $tbExit = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $prevPref
        }
        foreach ($line in $tbLines) {
            $text = [string]$line
            if ($text -match '\bHIDDEN\b') {
                Write-Host ('     ' + $text) -ForegroundColor Yellow
            } elseif ($text -match '\bVISIBLE\b') {
                Write-Host ('     ' + $text) -ForegroundColor Green
            } else {
                Write-Host ('     ' + $text) -ForegroundColor Gray
            }
        }
        if ($tbExit -ne 0) {
            Write-Warn ('ferris-watchdog.exe --status exited with code ' + $tbExit)
        }
    } else {
        Write-Warn ('ferris-watchdog.exe not found at: ' + $WatchdogExe)
    }

    # 3. Autostart Scheduled Task + legacy Run key check
    Write-Host ''
    Write-Host 'Integration:' -ForegroundColor White
    $task = Get-AutostartTask
    if ($null -ne $task) {
        $runLevel = [string]$task.Principal.RunLevel
        $state    = [string]$task.State
        Write-Ok ('Autostart Scheduled Task: ' + $TaskName + ' (State=' + $state + ', RunLevel=' + $runLevel + ')')
    } else {
        Write-Info ('Autostart Scheduled Task: not registered (' + $TaskName + ')')
    }

    $autoVal = Get-AutostartValue
    if ($null -ne $autoVal) {
        Write-Warn ('Legacy Run registry entry present: ' + $autoVal + ' (re-run -Install -Autostart to migrate)')
    } else {
        Write-Info 'Legacy Run registry entry: none'
    }

    if (Test-InUserPath $Root) {
        Write-Ok ('User PATH: includes ' + $Root)
    } else {
        Write-Info ('User PATH: does not include ' + $Root)
    }

    if (Test-Path -LiteralPath $ShortcutPath) {
        Write-Ok ('Start Menu shortcut: ' + $ShortcutPath)
    } else {
        Write-Info 'Start Menu shortcut: not installed'
    }

    # 4. Binary checksums
    Write-Host ''
    Write-Host 'Binary Checksums:' -ForegroundColor White
    $null = Invoke-BinaryVerification
    Write-Host ''
}

function Invoke-UninstallAction {
    Write-Banner 'FerrisShell v2 Uninstall'

    # 1. Restore Windows taskbar FIRST (before removing anything)
    try {
        $null = Invoke-RestoreTaskbar
    } catch {
        Write-Warn ('Taskbar restore failed: ' + $_.Exception.Message)
    }

    # 2. Stop FerrisBar and ferris-watchdog
    Write-Step 'Stopping running FerrisShell processes...'
    Stop-FerrisProcesses

    # 3. Unregister Scheduled Task and remove legacy Run registry entry
    Write-Step 'Removing autostart Scheduled Task and legacy registry entry...'
    Remove-AutostartTask
    Remove-AutostartValue

    # 4. Remove User PATH entry
    Write-Step 'Removing User PATH entry...'
    Remove-FromUserPath -TargetDir $Root

    # 5. Remove Start Menu shortcut
    Write-Step 'Removing Start Menu shortcut...'
    Remove-StartMenuShortcut -LinkPath $ShortcutPath

    # 6. Keep config unless -Purge
    if ($Purge) {
        Write-Step 'Purging configuration and runtime state files...'
        $removed = 0
        foreach ($file in $ConfigStateFiles) {
            $full = Join-Path $Root $file
            if (Test-Path -LiteralPath $full) {
                Remove-Item -LiteralPath $full -Force -ErrorAction Stop
                Write-Ok ('Removed: ' + $file)
                $removed++
            }
        }
        if ($removed -eq 0) {
            Write-Info 'No configuration or state files found to purge.'
        }
    } else {
        Write-Info 'Configuration files preserved (pass -Purge to remove config/state/log files).'
    }

    Write-Banner 'Uninstall Complete'
    Write-Ok 'FerrisShell v2 integration removed and Windows taskbar restored.'
}

# ---------------------------------------------------------------------------
# UAC Self-Elevation Helpers
# ---------------------------------------------------------------------------
function Test-IsAdmin {
    $identity  = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Invoke-SelfElevate {
    $scriptPath = $PSCommandPath
    if ([string]::IsNullOrWhiteSpace($scriptPath)) {
        $scriptPath = Join-Path $Root 'install.ps1'
    }

    $argList = @(
        '-NoProfile',
        '-ExecutionPolicy', 'Bypass',
        '-File', ('"' + $scriptPath + '"')
    )

    switch ($PSCmdlet.ParameterSetName) {
        'Install' {
            $argList += '-Install'
            if ($Autostart) { $argList += '-Autostart' }
        }
        'Uninstall' {
            $argList += '-Uninstall'
            if ($Purge) { $argList += '-Purge' }
        }
        'Status'         { $argList += '-Status' }
        'RestoreTaskbar' { $argList += '-RestoreTaskbar' }
    }

    Write-Step 'Requesting administrator privileges (UAC)...'
    try {
        $proc = Start-Process -FilePath 'powershell.exe' -ArgumentList $argList -Verb RunAs -Wait -PassThru
        if ($null -ne $proc) {
            exit $proc.ExitCode
        }
        exit 0
    } catch {
        Write-Err ('Elevation cancelled or failed: ' + $_.Exception.Message)
        exit 1
    }
}

# ---------------------------------------------------------------------------
# Entry Point
# ---------------------------------------------------------------------------
try {
    if ($PSCmdlet.ParameterSetName -in @('Install', 'Uninstall') -and -not (Test-IsAdmin)) {
        Invoke-SelfElevate
    }

    switch ($PSCmdlet.ParameterSetName) {
        'Install'        { Invoke-InstallAction }
        'Status'         { Invoke-StatusAction }
        'RestoreTaskbar' {
            Write-Banner 'FerrisShell v2 Restore Taskbar'
            $null = Invoke-RestoreTaskbar
        }
        'Uninstall'      { Invoke-UninstallAction }
    }
    exit 0
} catch {
    Write-Err ('Fatal error: ' + $_.Exception.Message)
    exit 1
}
