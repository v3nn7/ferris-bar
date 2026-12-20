# FerrisShell Rust Turbo Profile for PowerShell
# Load in your $PROFILE with:
#   . "C:\Users\v3nn7\.config\ferris-bar\ferris-profile.ps1"

$global:FerrisRoot = "C:\Users\v3nn7\.config\ferris-bar"
if ($env:Path -notlike "*$global:FerrisRoot*") {
    $env:Path = "$global:FerrisRoot;$env:Path"
}

# Fast Rust replacements / shortcuts (8x-50x faster than equivalent PS cmdlets)
function ffind    { & "$global:FerrisRoot\ferris-find.exe" @args }
function fdu      { & "$global:FerrisRoot\ferris-du.exe" @args }
function fsys     { & "$global:FerrisRoot\ferris-sys.exe" @args }
function fproc    { & "$global:FerrisRoot\ferris-proc.exe" @args }
function fenv     { & "$global:FerrisRoot\ferris-env.exe" @args }
function fsvc     { & "$global:FerrisRoot\ferris-svc.exe" @args }
function fnet     { & "$global:FerrisRoot\ferris-net.exe" @args }
function fhash    { & "$global:FerrisRoot\ferris-hash.exe" @args }
function fchk     { & "$global:FerrisRoot\ferris-checksum.exe" @args }
function fclip    { & "$global:FerrisRoot\ferris-clip.exe" @args }
function fwin     { & "$global:FerrisRoot\ferris-win.exe" @args }
function fzip     { & "$global:FerrisRoot\ferris-zip.exe" @args }
function fwall    { & "$global:FerrisRoot\ferris-wall.exe" @args }
function flaunch  { & "$global:FerrisRoot\ferris-launch.exe" @args }
function ffiles   { Start-Process "$global:FerrisRoot\ferris-files.exe" -ArgumentList $args }
function fexp     { & "$global:FerrisRoot\ferris-explorer.exe" @args }
function fcopy    { & "$global:FerrisRoot\ferris-copy.exe" @args }
function fprops   { Start-Process "$global:FerrisRoot\ferris-props.exe" -ArgumentList $args }
function fpick    { & "$global:FerrisRoot\ferris-picker.exe" @args }
function ftoast   { & "$global:FerrisRoot\ferris-toast.exe" @args }
function fbench   { & "$global:FerrisRoot\ferris-bench.exe" @args }
function fshell   { & "$global:FerrisRoot\ferris-shell-info.exe" @args }
function tokferris { & "$global:FerrisRoot\tokferris.exe" @args }
function fsettings { Start-Process "$global:FerrisRoot\ferris-settings.exe" -ArgumentList $args }
function ferrisfetch { & "$global:FerrisRoot\ferrisfetch.exe" @args }
function fetch       { & "$global:FerrisRoot\ferrisfetch.exe" @args }

function fhelp {
    Write-Host "`nFerrisShell Rust Turbo Commands:" -ForegroundColor DarkYellow
    Write-Host "  ffind <q>     - Parallel DP fuzzy file/app finder (6 ms for 91 apps)"
    Write-Host "  fdu [path]    - Parallel disk usage bar chart (16 ms for 1,566 files)"
    Write-Host "  fsys [--json] - Live CPU/RAM/drives/top-8 dashboard"
    Write-Host "  fproc         - Fast process list/top/find/info/kill"
    Write-Host "  fsvc          - Fast Windows services inspector (276 services)"
    Write-Host "  fnet          - Network info, live RX/TX speed, RTT status"
    Write-Host "  fenv          - Env vars & PATH validator (duplicates/missing)"
    Write-Host "  fhash / fchk  - Streaming CRC32 / FNV-1a / SHA-256 checksums"
    Write-Host "  fzip          - Fast ZIP extract/pack/list (tar.exe libarchive)"
    Write-Host "  fclip         - Fast RAII clipboard get/set/hash/stats/clear"
    Write-Host "  fwin          - Window manager CLI (list/focus/minimize/close)"
    Write-Host "  flaunch <app> - Direct ShellExecuteExW app launcher (zero PS overhead)"
    Write-Host "  ffiles [dir]  - Native Rust GUI Win11 File Explorer (332 KB)"
    Write-Host "  fexp [dir]    - Native Rust TUI File Explorer (yazi-style)"
    Write-Host "  fcopy s d     - Native Rust dark copy/move progress dialog"
    Write-Host "  fprops <path> - Native Rust dark file/folder properties"
    Write-Host "  fpick         - Native Rust dark folder/file picker"
    Write-Host "  fwall         - Wallpaper get/set/clear"
    Write-Host "  ftoast        - Dark desktop toast notification"
    Write-Host "  fbench        - ferris_core.dll live FFI benchmarks"
    Write-Host "  fshell        - Explorer replacement readiness score`n"
}
