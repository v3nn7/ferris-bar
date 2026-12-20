<#
.SYNOPSIS
    Exports or imports Ferris Bar theme settings from config.ini as a JSON preset file.
.PARAMETER Export
    Export theme settings from config.ini to the JSON file path.
.PARAMETER Import
    Import theme settings from a JSON preset file into config.ini (atomic write, preserves other keys).
.PARAMETER ConfigPath
    Path to config.ini. Defaults to config.ini beside this script.
.PARAMETER Force
    Allow overwriting an existing preset file when exporting.
.EXAMPLE
    .\export-theme.ps1 -Export .\presets\ember.json
.EXAMPLE
    .\export-theme.ps1 -Import .\presets\ember.json
#>
[CmdletBinding(DefaultParameterSetName = 'Export')]
param(
    [Parameter(ParameterSetName = 'Export', Mandatory = $true, Position = 0)]
    [ValidateNotNullOrEmpty()]
    [string]$Export,

    [Parameter(ParameterSetName = 'Import', Mandatory = $true)]
    [ValidateNotNullOrEmpty()]
    [string]$Import,

    [string]$ConfigPath = '',

    [switch]$Force
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$script:Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
$script:Invariant = [System.Globalization.CultureInfo]::InvariantCulture

$script:ThemeKeys = [ordered]@{
    bg            = 'color'
    accent        = 'color'
    height        = 'int:20:120'
    iconsize      = 'int:12:96'
    ferrissize    = 'int:12:128'
    showseconds   = 'bool'
    showdate      = 'bool'
    centericons   = 'bool'
    dockanimation = 'bool'
    magscale      = 'double:1.0:3.0'
}

function Write-FileAtomic {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$Content
    )
    $dir = Split-Path -Parent $Path
    if ($dir -and -not (Test-Path -LiteralPath $dir)) {
        [void](New-Item -ItemType Directory -Path $dir -Force)
    }
    $tmp = "$Path.$([Guid]::NewGuid().ToString('N')).tmp"
    try {
        [System.IO.File]::WriteAllText($tmp, $Content, $script:Utf8NoBom)
        if (Test-Path -LiteralPath $Path) {
            $bak = "$Path.bak"
            [System.IO.File]::Replace($tmp, $Path, $bak, $true)
            if (Test-Path -LiteralPath $bak) {
                Remove-Item -LiteralPath $bak -Force -ErrorAction SilentlyContinue
            }
        }
        else {
            [System.IO.File]::Move($tmp, $Path)
        }
    }
    finally {
        if (Test-Path -LiteralPath $tmp) {
            Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
        }
    }
}

function Parse-IniLines {
    param([string[]]$Lines)
    $map = [ordered]@{}
    foreach ($line in $Lines) {
        $trimmed = $line.Trim()
        if ($trimmed.Length -eq 0 -or $trimmed.StartsWith('#') -or $trimmed.StartsWith(';')) {
            continue
        }
        $idx = $trimmed.IndexOf('=')
        if ($idx -le 0) { continue }
        $k = $trimmed.Substring(0, $idx).Trim().ToLowerInvariant()
        $v = $trimmed.Substring($idx + 1).Trim()
        $map[$k] = $v
    }
    return $map
}

function ConvertFrom-ThemeValue {
    param(
        [string]$Key,
        [string]$Raw,
        [string]$Spec
    )
    $parts = $Spec.Split(':')
    switch ($parts[0]) {
        'color' {
            if ($Raw -notmatch '^#([0-9A-Fa-f]{6}|[0-9A-Fa-f]{8})$') {
                throw "Invalid color value for '$Key': '$Raw' (expected #RRGGBB or #AARRGGBB)."
            }
            return $Raw.ToUpperInvariant()
        }
        'int' {
            $val = 0
            if (-not [int]::TryParse($Raw, [System.Globalization.NumberStyles]::Integer, $script:Invariant, [ref]$val)) {
                throw "Invalid integer value for '$Key': '$Raw'."
            }
            $min = [int]$parts[1]; $max = [int]$parts[2]
            if ($val -lt $min -or $val -gt $max) {
                throw "Value for '$Key' out of range [$min..$max]: $val."
            }
            return $val
        }
        'double' {
            $val = 0.0
            if (-not [double]::TryParse($Raw, [System.Globalization.NumberStyles]::Float, $script:Invariant, [ref]$val) -or
                [double]::IsNaN($val) -or [double]::IsInfinity($val)) {
                throw "Invalid number value for '$Key': '$Raw'."
            }
            $min = [double]::Parse($parts[1], $script:Invariant)
            $max = [double]::Parse($parts[2], $script:Invariant)
            if ($val -lt $min -or $val -gt $max) {
                throw "Value for '$Key' out of range [$min..$max]: $val."
            }
            return $val
        }
        'bool' {
            $val = $false
            if (-not [bool]::TryParse($Raw, [ref]$val)) {
                throw "Invalid boolean value for '$Key': '$Raw'."
            }
            return $val
        }
        default { throw "Unknown spec '$Spec' for '$Key'." }
    }
}

function Format-IniValue {
    param(
        [string]$Key,
        $Value,
        [string]$Spec
    )
    $str = if ($Value -is [bool]) {
        if ($Value) { 'True' } else { 'False' }
    }
    elseif ($Value -is [double] -or $Value -is [float] -or $Value -is [decimal]) {
        [System.Convert]::ToDouble($Value, $script:Invariant).ToString('0.####', $script:Invariant)
    }
    else {
        [string]$Value
    }
    $typed = ConvertFrom-ThemeValue -Key $Key -Raw $str -Spec $Spec
    if ($typed -is [bool]) { if ($typed) { return 'True' } else { return 'False' } }
    if ($typed -is [double]) { return $typed.ToString('0.####', $script:Invariant) }
    return [string]$typed
}

if ([string]::IsNullOrWhiteSpace($ConfigPath)) {
    $baseDir = if ($PSScriptRoot) { $PSScriptRoot } else { Split-Path -Parent $MyInvocation.MyCommand.Path }
    $ConfigPath = Join-Path $baseDir 'config.ini'
}
$resolvedConfig = [System.IO.Path]::GetFullPath($ConfigPath)

if ($PSCmdlet.ParameterSetName -eq 'Export') {
    if (-not (Test-Path -LiteralPath $resolvedConfig)) {
        throw "Config file not found: $resolvedConfig"
    }
    $resolvedOut = [System.IO.Path]::GetFullPath($Export)
    if ((Test-Path -LiteralPath $resolvedOut) -and -not $Force) {
        throw "Output file already exists: $resolvedOut (use -Force to overwrite)."
    }

    $lines = [System.IO.File]::ReadAllLines($resolvedConfig, $script:Utf8NoBom)
    $ini = Parse-IniLines -Lines $lines

    $theme = [ordered]@{}
    foreach ($key in $script:ThemeKeys.Keys) {
        if ($ini.Contains($key)) {
            $theme[$key] = ConvertFrom-ThemeValue -Key $key -Raw $ini[$key] -Spec $script:ThemeKeys[$key]
        }
    }
    if ($theme.Count -eq 0) {
        throw "No theme keys found in $resolvedConfig."
    }

    $payload = [ordered]@{
        version = 1
        theme   = $theme
    }
    $json = ($payload | ConvertTo-Json -Depth 4) + [Environment]::NewLine
    Write-FileAtomic -Path $resolvedOut -Content $json
    Write-Output "Exported $($theme.Count) theme settings to $resolvedOut"
}
else {
    $resolvedIn = [System.IO.Path]::GetFullPath($Import)
    if (-not (Test-Path -LiteralPath $resolvedIn)) {
        throw "Preset file not found: $resolvedIn"
    }
    $rawJson = [System.IO.File]::ReadAllText($resolvedIn, $script:Utf8NoBom)
    $obj = $rawJson | ConvertFrom-Json
    if ($null -eq $obj) {
        throw "Preset file is empty or invalid JSON: $resolvedIn"
    }

    $source = if ($null -ne $obj.PSObject.Properties['theme']) { $obj.theme } else { $obj }
    $updates = [ordered]@{}
    foreach ($prop in $source.PSObject.Properties) {
        $k = $prop.Name.ToLowerInvariant()
        if ($script:ThemeKeys.Contains($k)) {
            $updates[$k] = Format-IniValue -Key $k -Value $prop.Value -Spec $script:ThemeKeys[$k]
        }
    }
    if ($updates.Count -eq 0) {
        throw "No recognized theme keys found in $resolvedIn."
    }

    $existingLines = @()
    if (Test-Path -LiteralPath $resolvedConfig) {
        $existingLines = [System.IO.File]::ReadAllLines($resolvedConfig, $script:Utf8NoBom)
    }

    $applied = @{}
    $output = New-Object System.Collections.Generic.List[string]
    foreach ($line in $existingLines) {
        $trimmed = $line.Trim()
        if ($trimmed.Length -gt 0 -and -not $trimmed.StartsWith('#') -and -not $trimmed.StartsWith(';')) {
            $idx = $trimmed.IndexOf('=')
            if ($idx -gt 0) {
                $k = $trimmed.Substring(0, $idx).Trim().ToLowerInvariant()
                if ($updates.Contains($k)) {
                    $output.Add("$k=$($updates[$k])")
                    $applied[$k] = $true
                    continue
                }
            }
        }
        $output.Add($line)
    }
    foreach ($k in $updates.Keys) {
        if (-not $applied.ContainsKey($k)) {
            $output.Add("$k=$($updates[$k])")
        }
    }

    $content = ($output -join [Environment]::NewLine) + [Environment]::NewLine
    Write-FileAtomic -Path $resolvedConfig -Content $content
    Write-Output "Imported $($updates.Count) theme settings into $resolvedConfig"
}
