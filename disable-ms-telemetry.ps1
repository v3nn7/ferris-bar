param(
    [switch]$Apply,
    [switch]$Restore,
    [switch]$Status
)

$ErrorActionPreference = 'SilentlyContinue'
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)

function Set-RegValue([string]$Path, [string]$Name, $Value, [string]$Type = 'DWord') {
    if (-not (Test-Path $Path)) { New-Item -Path $Path -Force | Out-Null }
    Set-ItemProperty -Path $Path -Name $Name -Value $Value -Type $Type -Force | Out-Null
}

function Show-Status {
    Write-Host "=== Microsoft Telemetry Status (Admin=$isAdmin) ===" -ForegroundColor Cyan
    $p1 = (Get-ItemProperty 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection' -Name AllowTelemetry).AllowTelemetry
    $ad = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo' -Name Enabled).Enabled
    $te = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Privacy' -Name TailoredExperiencesWithDiagnosticDataEnabled).TailoredExperiencesWithDiagnosticDataEnabled
    $siuf = (Get-ItemProperty 'HKCU:\Software\Microsoft\Siuf\Rules' -Name NumberOfSIUFInPeriod).NumberOfSIUFInPeriod
    Write-Host "HKLM AllowTelemetry : $p1 (0=minimal/off)"
    Write-Host "HKCU AdvertisingId  : $ad (0=off)"
    Write-Host "HKCU TailoredExp    : $te (0=off)"
    Write-Host "HKCU Feedback/SIUF  : $siuf (0=off)"
    foreach ($svc in 'DiagTrack', 'dmwappushservice') {
        $s = Get-Service -Name $svc
        if ($s) {
            Write-Host ("Service {0,-18}: Status={1}, StartType={2}" -f $svc, $s.Status, $s.StartType)
        }
    }
}

if ($Restore) {
    Write-Host "Restoring default Windows telemetry settings..." -ForegroundColor Yellow
    Set-RegValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo' 'Enabled' 1
    Set-RegValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Privacy' 'TailoredExperiencesWithDiagnosticDataEnabled' 1
    Remove-ItemProperty 'HKCU:\Software\Microsoft\Siuf\Rules' -Name 'NumberOfSIUFInPeriod' -Force
    Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager' -Name 'SubscribedContent-338388Enabled' -Force
    Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager' -Name 'SubscribedContent-338389Enabled' -Force
    Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager' -Name 'SystemPaneSuggestionsEnabled' -Force
    if ($isAdmin) {
        Remove-ItemProperty 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection' -Name 'AllowTelemetry' -Force
        Remove-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection' -Name 'AllowTelemetry' -Force
        Remove-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection' -Name 'MaxTelemetryAllowed' -Force
        Remove-ItemProperty 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\AdvertisingInfo' -Name 'DisabledByGroupPolicy' -Force
        Set-Service -Name 'DiagTrack' -StartupType Automatic
        Start-Service -Name 'DiagTrack'
        Set-Service -Name 'dmwappushservice' -StartupType Manual
    } else {
        Write-Host "NOTE: Run as Administrator to restore HKLM policies & DiagTrack/dmwappushservice." -ForegroundColor DarkYellow
    }
    Show-Status
    exit 0
}

if ($Apply) {
    Write-Host "Applying safe, reversible Microsoft telemetry reductions..." -ForegroundColor Green

    # Per-user (no admin required)
    Set-RegValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo' 'Enabled' 0
    Set-RegValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Privacy' 'TailoredExperiencesWithDiagnosticDataEnabled' 0
    Set-RegValue 'HKCU:\Software\Microsoft\Siuf\Rules' 'NumberOfSIUFInPeriod' 0
    Set-RegValue 'HKCU:\Software\Microsoft\Siuf\Rules' 'PeriodInNanoSeconds' 0 'QWord'
    Set-RegValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' 'Start_TrackProgs' 0
    Set-RegValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager' 'SubscribedContent-338388Enabled' 0
    Set-RegValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager' 'SubscribedContent-338389Enabled' 0
    Set-RegValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager' 'SystemPaneSuggestionsEnabled' 0
    Set-RegValue 'HKCU:\Software\Microsoft\InputPersonalization' 'RestrictImplicitInkCollection' 1
    Set-RegValue 'HKCU:\Software\Microsoft\InputPersonalization' 'RestrictImplicitTextCollection' 1
    Set-RegValue 'HKCU:\Software\Microsoft\Personalization\Settings' 'AcceptedPrivacyPolicy' 0

    if ($isAdmin) {
        # System-wide official policies & telemetry services (safe: does NOT touch Defender / Windows Update)
        Set-RegValue 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection' 'AllowTelemetry' 0
        Set-RegValue 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection' 'DoNotShowFeedbackNotifications' 1
        Set-RegValue 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection' 'AllowTelemetry' 0
        Set-RegValue 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\DataCollection' 'MaxTelemetryAllowed' 0
        Set-RegValue 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\AdvertisingInfo' 'DisabledByGroupPolicy' 1
        Set-RegValue 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System' 'PublishUserActivities' 0
        Set-RegValue 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System' 'UploadUserActivities' 0

        foreach ($svc in 'DiagTrack', 'dmwappushservice') {
            $s = Get-Service -Name $svc
            if ($s) {
                Stop-Service -Name $svc -Force
                Set-Service -Name $svc -StartupType Disabled
            }
        }
        Write-Host "Applied HKCU + HKLM policies and disabled DiagTrack / dmwappushservice." -ForegroundColor Green
    } else {
        Write-Host "Applied HKCU privacy settings." -ForegroundColor Green
        Write-Host "Run this script as Administrator to also disable HKLM AllowTelemetry & DiagTrack/dmwappushservice:" -ForegroundColor Yellow
        Write-Host '  Start-Process powershell -Verb RunAs -ArgumentList ''-ExecutionPolicy Bypass -File "C:\Users\v3nn7\.config\ferris-bar\disable-ms-telemetry.ps1" -Apply''' -ForegroundColor Gray
    }

    Write-Host "Restore anytime with:" -ForegroundColor Cyan
    Write-Host '  powershell -ExecutionPolicy Bypass -File "C:\Users\v3nn7\.config\ferris-bar\disable-ms-telemetry.ps1" -Restore' -ForegroundColor Gray
    Show-Status
    exit 0
}

Show-Status
