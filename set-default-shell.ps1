<#
.SYNOPSIS
    Safely set / inspect / restore FerrisBar as the Windows logon shell (per-user only).

.DESCRIPTION
    -Status   Show HKCU and HKLM Winlogon\Shell values and whether a backup exists. (read-only)
    -Enable   Back up the current per-user Shell value to shell-backup.json, then set
              HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon\Shell to FerrisBar.exe.
              Requires explicit -Confirm:$false or typing YES interactively.
    -Restore  Restore the per-user Shell value from the backup (or delete the HKCU override,
              falling back to the machine default, normally explorer.exe).

    Only the per-user (HKCU) value is ever written. HKLM is never modified, so other users
    and Safe Mode keep explorer.exe.

    -Enable / -Restore self-elevate via UAC. The original user's SID is passed to the elevated
    process so the write lands in YOUR hive (HKEY_USERS\<SID>) even if UAC prompts for a
    different admin account.

.EXAMPLE
    .\set-default-shell.ps1 -Status
    .\set-default-shell.ps1 -Enable
    .\set-default-shell.ps1 -Enable -Confirm:$false
    .\set-default-shell.ps1 -Restore
#>
[CmdletBinding(SupportsShouldProcess = $true, DefaultParameterSetName = 'Status')]
param(
    [Parameter(ParameterSetName = 'Status')]  [switch]$Status,
    [Parameter(ParameterSetName = 'Enable', Mandatory = $true)]  [switch]$Enable,
    [Parameter(ParameterSetName = 'Restore', Mandatory = $true)] [switch]$Restore,
    # Internal: SID of the original (non-elevated) user, passed on self-elevation.
    [string]$UserSid,
    # Internal: skip pause at the end of an elevated window.
    [switch]$NoPause
)

Set-StrictMode -Version 2
$ErrorActionPreference = 'Stop'

$BaseDir    = 'C:\Users\v3nn7\.config\ferris-bar'
$FerrisExe  = Join-Path $BaseDir 'FerrisBar.exe'
$BackupFile = Join-Path $BaseDir 'shell-backup.json'
$SubKey     = 'Software\Microsoft\Windows NT\CurrentVersion\Winlogon'
$HklmPath   = "Registry::HKEY_LOCAL_MACHINE\$SubKey"
$Elevated   = $PSBoundParameters.ContainsKey('UserSid')

if (-not $UserSid) {
    $UserSid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
}
$UserPath = "Registry::HKEY_USERS\$UserSid\$SubKey"

function Write-Recovery {
    Write-Host ''
    Write-Host '=== RECOVERY (if you get a black screen / no desktop) ===' -ForegroundColor Yellow
    Write-Host '  1. Press Ctrl+Shift+Esc to open Task Manager'
    Write-Host '  2. File -> Run new task -> type: explorer.exe -> OK'
    Write-Host "  3. Then run: powershell -ExecutionPolicy Bypass -File `"$PSCommandPath`" -Restore"
    Write-Host '  Manual fallback (no admin needed, per-user):'
    Write-Host '     reg delete "HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon" /v Shell /f'
    Write-Host '  Safe Mode is unaffected (HKLM Shell is never modified).'
    Write-Host ''
}

function Get-ShellValue([string]$Path) {
    try {
        $p = Get-ItemProperty -LiteralPath $Path -Name Shell -ErrorAction Stop
        return [string]$p.Shell
    } catch { return $null }
}

function Test-Admin {
    $id = [System.Security.Principal.WindowsIdentity]::GetCurrent()
    return (New-Object System.Security.Principal.WindowsPrincipal($id)).IsInRole(
        [System.Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Show-Status {
    $u = Get-ShellValue $UserPath
    $m = Get-ShellValue $HklmPath
    Write-Host '=== FerrisBar shell status ===' -ForegroundColor Cyan
    Write-Host ("User SID         : {0}" -f $UserSid)
    Write-Host ("HKCU Shell       : {0}" -f $(if ($null -eq $u) { '<not set> (uses HKLM)' } else { $u }))
    Write-Host ("HKLM Shell       : {0}" -f $(if ($null -eq $m) { '<not set>' } else { $m }))
    $effective = if ($null -ne $u) { $u } elseif ($null -ne $m) { $m } else { 'explorer.exe' }
    Write-Host ("Effective shell  : {0}" -f $effective)
    Write-Host ("FerrisBar active : {0}" -f ($effective -like '*FerrisBar.exe*'))
    if (Test-Path -LiteralPath $BackupFile) {
        try {
            $b = Get-Content -LiteralPath $BackupFile -Raw | ConvertFrom-Json
            $orig = if ($b.HkcuShellExisted) { $b.HkcuShell } else { '<HKCU not set>' }
            Write-Host ("Backup           : present ({0}) - original HKCU: {1}, saved {2}" -f $BackupFile, $orig, $b.Timestamp)
        } catch {
            Write-Host ("Backup           : present but UNREADABLE ({0})" -f $BackupFile) -ForegroundColor Red
        }
    } else {
        Write-Host ("Backup           : none ({0})" -f $BackupFile)
    }
    Write-Host ("FerrisBar.exe    : {0}" -f $(if (Test-Path -LiteralPath $FerrisExe) { 'found' } else { 'MISSING' }))
}

function Invoke-Elevated([string]$Mode) {
    $argList = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"",
                 "-$Mode", '-UserSid', $UserSid)
    # Confirmation is enforced here (non-elevated) before relaunching; pass it through.
    if ($Mode -eq 'Enable') { $argList += '-Confirm:$false' }
    Write-Host 'Requesting elevation (UAC)...' -ForegroundColor Cyan
    try {
        $proc = Start-Process -FilePath 'powershell.exe' -ArgumentList $argList -Verb RunAs -Wait -PassThru
        exit $proc.ExitCode
    } catch {
        Write-Host "Elevation cancelled or failed: $($_.Exception.Message)" -ForegroundColor Red
        exit 1
    }
}

function Confirm-Enable {
    if ($script:ConfirmGiven) { return $true }
    Write-Host ''
    Write-Host 'WARNING: This replaces explorer.exe with FerrisBar as YOUR logon shell.' -ForegroundColor Yellow
    Write-Host 'After the next sign-in there will be no Explorer taskbar/desktop unless FerrisBar provides it.'
    Write-Recovery
    $ans = Read-Host 'Type YES (uppercase) to continue'
    return ($ans -ceq 'YES')
}

function Finish([int]$Code) {
    if ($Elevated -and -not $NoPause) { Read-Host 'Press Enter to close' | Out-Null }
    exit $Code
}

# Was -Confirm:$false explicitly supplied?
$script:ConfirmGiven = $PSBoundParameters.ContainsKey('Confirm') -and (-not [bool]$PSBoundParameters['Confirm'])

switch ($PSCmdlet.ParameterSetName) {
    'Status' {
        Show-Status
        Write-Recovery
        exit 0
    }

    'Enable' {
        if (-not (Test-Path -LiteralPath $FerrisExe)) {
            Write-Host "ABORT: $FerrisExe not found. Build it first." -ForegroundColor Red
            exit 2
        }
        if (-not $Elevated) {
            if (-not (Confirm-Enable)) { Write-Host 'Aborted. Nothing changed.'; exit 1 }
        }
        try {
            if (-not (Test-Path -LiteralPath $UserPath)) { throw "User hive key not found: $UserPath" }
            $current = Get-ShellValue $UserPath
            if ($current -like '*FerrisBar.exe*') {
                Write-Host 'FerrisBar is already the per-user shell. Nothing to do.' -ForegroundColor Green
                Show-Status; Write-Recovery; Finish 0
            }
            # Never overwrite an existing backup (it holds the TRUE original).
            if (Test-Path -LiteralPath $BackupFile) {
                Write-Host "Existing backup kept: $BackupFile" -ForegroundColor Yellow
            } else {
                $backup = [ordered]@{
                    Timestamp        = (Get-Date).ToString('o')
                    UserSid          = $UserSid
                    HkcuShellExisted = ($null -ne $current)
                    HkcuShell        = $current
                    HklmShell        = (Get-ShellValue $HklmPath)
                }
                $json = $backup | ConvertTo-Json
                [System.IO.File]::WriteAllText($BackupFile, $json, (New-Object System.Text.UTF8Encoding($false)))
                # Verify backup round-trips before touching the registry.
                $null = Get-Content -LiteralPath $BackupFile -Raw | ConvertFrom-Json
                Write-Host "Backup written: $BackupFile" -ForegroundColor Green
            }
            $value = "`"$FerrisExe`""
            Set-ItemProperty -LiteralPath $UserPath -Name Shell -Value $value -Type String
            Write-Host "Per-user Shell set to: $value" -ForegroundColor Green
            Write-Host 'Takes effect at next sign-in. HKLM (other users / Safe Mode) untouched.'
            Show-Status; Write-Recovery; Finish 0
        } catch {
            Write-Host "FAILED: $($_.Exception.Message)" -ForegroundColor Red
            Write-Recovery; Finish 1
        }
    }

    'Restore' {
        # HKCU is normally writable without admin; elevate only if access is denied.
        try {
            $restored = $false
            if (Test-Path -LiteralPath $BackupFile) {
                $b = Get-Content -LiteralPath $BackupFile -Raw | ConvertFrom-Json
                if ($b.HkcuShellExisted -and $b.HkcuShell -and ($b.HkcuShell -notlike '*FerrisBar.exe*')) {
                    Set-ItemProperty -LiteralPath $UserPath -Name Shell -Value ([string]$b.HkcuShell) -Type String
                    Write-Host "Restored per-user Shell to: $($b.HkcuShell)" -ForegroundColor Green
                } else {
                    Remove-ItemProperty -LiteralPath $UserPath -Name Shell -ErrorAction SilentlyContinue
                    Write-Host 'Removed per-user Shell override (machine default applies).' -ForegroundColor Green
                }
                $restored = $true
                $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
                Rename-Item -LiteralPath $BackupFile -NewName "shell-backup.restored-$stamp.json"
                Write-Host "Backup archived as shell-backup.restored-$stamp.json"
            }
            if (-not $restored) {
                Write-Host 'No backup found; removing per-user Shell override.' -ForegroundColor Yellow
                Remove-ItemProperty -LiteralPath $UserPath -Name Shell -ErrorAction SilentlyContinue
            }
            $m = Get-ShellValue $HklmPath
            if ($m -and ($m -notmatch '^\s*explorer(\.exe)?\s*$')) {
                Write-Host "NOTE: HKLM Shell is '$m' (not explorer.exe). This script never edits HKLM." -ForegroundColor Yellow
            }
            Write-Host 'Sign out and back in (or run explorer.exe now) to get Explorer back.'
            Show-Status; Finish 0
        } catch {
            $denied = ($_.Exception -is [System.UnauthorizedAccessException]) -or
                      ($_.Exception -is [System.Security.SecurityException])
            if ($denied -and -not $Elevated -and -not (Test-Admin)) { Invoke-Elevated 'Restore' }
            Write-Host "FAILED: $($_.Exception.Message)" -ForegroundColor Red
            Write-Recovery; Finish 1
        }
    }
}
