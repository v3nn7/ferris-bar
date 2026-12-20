param(
    [string]$OutDir = (Join-Path $env:USERPROFILE 'Desktop')
)

$ErrorActionPreference = 'Stop'
$src = 'C:\Users\v3nn7\.config\ferris-bar'
$ts = Get-Date -Format 'yyyyMMdd_HHmmss'
$zip = Join-Path $OutDir "ferris-bar-backup_$ts.zip"

$stage = Join-Path $env:TEMP "ferris_backup_stage_$ts"
New-Item -ItemType Directory -Path $stage -Force | Out-Null

try {
    # Copy top-level binaries, scripts, configs, SQL, docs (skip rust/target build artifacts!)
    Get-ChildItem -Path $src -File | Where-Object {
        $_.Extension -in '.exe','.dll','.ps1','.ini','.json','.env','.sql','.md','.png','.txt'
    } | Copy-Item -Destination $stage -Force

    foreach ($sub in 'modules','pinned') {
        $p = Join-Path $src $sub
        if (Test-Path $p) {
            Copy-Item -Path $p -Destination (Join-Path $stage $sub) -Recurse -Force
        }
    }

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    if (Test-Path $zip) { Remove-Item $zip -Force }
    [System.IO.Compression.ZipFile]::CreateFromDirectory($stage, $zip, [System.IO.Compression.CompressionLevel]::Optimal, $false)
    $mb = [math]::Round((Get-Item $zip).Length / 1MB, 2)
    Write-Host "Backup saved: $zip ($mb MB)" -ForegroundColor Green
} finally {
    if (Test-Path $stage) { Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue }
}
