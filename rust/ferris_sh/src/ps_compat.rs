//! PowerShell compatibility detection and execution helpers for `ferris_sh`.
//!
//! Zero external crates — `std` only.

use std::io::ErrorKind;
use std::path::Path;
use std::process::{Command, Stdio};

/// PowerShell approved/common verb prefixes recognized by [`is_powershell_command`].
const PS_VERB_PREFIXES: &[&str] = &[
    "get-",
    "set-",
    "new-",
    "remove-",
    "invoke-",
    "write-",
    "select-",
    "where-",
    "foreach-",
    "start-",
    "stop-",
    "test-",
    "add-",
    "convertto-",
    "convertfrom-",
    "format-",
    "measure-",
    "out-",
    "export-",
    "import-",
];

/// Returns `true` if `line` should be delegated to PowerShell (`powershell.exe`).
///
/// Detects:
/// - Explicit `ps:` prefix (case-insensitive)
/// - Common PowerShell verb-noun cmdlets (`Get-*`, `Set-*`, `New-*`, `Remove-*`,
///   `Invoke-*`, `Write-*`, `Select-*`, `Where-*`, `ForEach-*`, `Start-*`,
///   `Stop-*`, `Test-*`, `Add-*`, `ConvertTo-*`, `ConvertFrom-*`, `Format-*`,
///   `Measure-*`, `Out-*`, `Export-*`, `Import-*`)
/// - `$env:` environment variable syntax
/// - `$PSVersionTable` automatic variable
/// - `*.ps1` script invocations (as the leading command token, optionally quoted)
pub fn is_powershell_command(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return false;
    }

    // Explicit `ps:` prefix.
    if starts_with_ignore_ascii_case(trimmed, "ps:") {
        return true;
    }

    // Check leading command token for cmdlets and `*.ps1` scripts.
    let first = first_token(trimmed);
    if is_ps_cmdlet(first) || is_ps1_script(first) {
        return true;
    }

    // Detect `$env:` and `$PSVersionTable` outside single quotes.
    contains_ps_variable(trimmed)
}

/// Executes `cmd` via `powershell.exe -NoProfile -ExecutionPolicy Bypass -Command <cmd>`
/// with working directory set to `cwd` and inherited stdio.
///
/// If `cmd` starts with an explicit `ps:` prefix (case-insensitive), the prefix is
/// stripped before passing the command to PowerShell.
pub fn run_powershell(cwd: &Path, cmd: &str) -> i32 {
    let effective = strip_ps_prefix(cmd).trim();
    if effective.is_empty() {
        return 0;
    }

    let status = Command::new("powershell.exe")
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-Command")
        .arg(effective)
        .current_dir(cwd)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status();

    match status {
        Ok(s) => s.code().unwrap_or(1),
        Err(err) => {
            eprintln!("ferris_sh: failed to launch powershell.exe: {err}");
            if err.kind() == ErrorKind::NotFound {
                127
            } else {
                1
            }
        }
    }
}

/// Strips a leading `ps:` prefix (case-insensitive) if present.
fn strip_ps_prefix(s: &str) -> &str {
    let trimmed = s.trim_start();
    if starts_with_ignore_ascii_case(trimmed, "ps:") {
        &trimmed[3..]
    } else {
        trimmed
    }
}

/// Returns `true` if `s` starts with ASCII string `prefix` (case-insensitive).
fn starts_with_ignore_ascii_case(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len()
        && s.is_char_boundary(prefix.len())
        && s[..prefix.len()].eq_ignore_ascii_case(prefix)
}

/// Extracts the leading command token from `trimmed`, respecting simple quotes
/// and stopping on unquoted whitespace, `|`, or `;`.
fn first_token(trimmed: &str) -> &str {
    let mut chars = trimmed.char_indices();
    if let Some((_, quote @ ('"' | '\''))) = chars.next() {
        for (i, ch) in chars {
            if ch == quote {
                return &trimmed[1..i];
            }
        }
        return &trimmed[1..];
    }

    for (i, ch) in trimmed.char_indices() {
        if ch.is_whitespace() || ch == '|' || ch == ';' {
            return &trimmed[..i];
        }
    }
    trimmed
}

/// Returns `true` if `token` matches one of the PowerShell verb prefixes followed
/// by a non-empty noun starting with an ASCII alphanumeric character.
fn is_ps_cmdlet(token: &str) -> bool {
    for prefix in PS_VERB_PREFIXES {
        if starts_with_ignore_ascii_case(token, prefix) {
            let noun = &token[prefix.len()..];
            if let Some(first_ch) = noun.chars().next() {
                if first_ch.is_ascii_alphanumeric() {
                    return true;
                }
            }
        }
    }
    false
}

/// Returns `true` if `token` ends with `.ps1` (case-insensitive) and has a non-empty stem.
fn is_ps1_script(token: &str) -> bool {
    token.len() > 4
        && token.is_char_boundary(token.len() - 4)
        && token[token.len() - 4..].eq_ignore_ascii_case(".ps1")
}

/// Scans `line` outside single quotes for `$env:` or `$PSVersionTable` (case-insensitive).
fn contains_ps_variable(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' && in_double && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if b == b'\'' && !in_double {
            in_single = !in_single;
            i += 1;
            continue;
        }
        if b == b'"' && !in_single {
            in_double = !in_double;
            i += 1;
            continue;
        }
        if !in_single && b == b'$' {
            let rest = &line[i..];
            if starts_with_ignore_ascii_case(rest, "$env:") {
                return true;
            }
            if starts_with_ignore_ascii_case(rest, "$psversiontable") {
                let after = rest.as_bytes().get("$psversiontable".len()).copied();
                let is_boundary = match after {
                    None => true,
                    Some(c) => !c.is_ascii_alphanumeric() && c != b'_',
                };
                if is_boundary {
                    return true;
                }
            }
        }
        i += 1;
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_all_cmdlet_verbs() {
        let samples = [
            "Get-ChildItem",
            "get-process | Select-Object Name",
            "Set-Location C:\\",
            "New-Item -ItemType Directory foo",
            "Remove-Item foo.txt",
            "Invoke-RestMethod https://example.com",
            "Write-Host 'hello'",
            "Select-String -Pattern foo bar.txt",
            "Where-Object { $_.Length -gt 10 }",
            "ForEach-Object { $_ * 2 }",
            "Start-Process notepad",
            "Stop-Service spooler",
            "Test-Path C:\\Windows",
            "Add-Content a.txt hi",
            "ConvertTo-Json",
            "ConvertFrom-Json",
            "Format-Table -AutoSize",
            "Measure-Object -Line",
            "Out-Null",
            "Export-Csv out.csv",
            "Import-Module Pester",
        ];
        for s in samples {
            assert!(is_powershell_command(s), "expected true for: {s}");
        }
    }

    #[test]
    fn detects_cmdlet_without_space_before_pipe() {
        assert!(is_powershell_command("Get-Process|Out-String"));
        assert!(is_powershell_command("Get-Date;Write-Host done"));
    }

    #[test]
    fn detects_env_and_psversiontable() {
        assert!(is_powershell_command("$env:PATH"));
        assert!(is_powershell_command("$ENV:USERPROFILE"));
        assert!(is_powershell_command("echo $env:TEMP"));
        assert!(is_powershell_command("$PSVersionTable"));
        assert!(is_powershell_command("$psversiontable.PSVersion"));
        assert!(is_powershell_command("Write-Output $PSVersionTable"));
    }

    #[test]
    fn ignores_ps_vars_in_single_quotes() {
        assert!(!is_powershell_command("echo '$env:PATH'"));
        assert!(!is_powershell_command("echo '$PSVersionTable'"));
    }

    #[test]
    fn ignores_psversiontable_prefix_of_other_var() {
        assert!(!is_powershell_command("echo $PSVersionTableCustom"));
    }

    #[test]
    fn detects_ps1_scripts() {
        assert!(is_powershell_command("build.ps1"));
        assert!(is_powershell_command("./deploy.ps1 -Force"));
        assert!(is_powershell_command(".\\scripts\\setup.PS1"));
        assert!(is_powershell_command("\"C:\\my scripts\\run me.ps1\" --flag"));
        assert!(is_powershell_command("'C:\\tools\\check.ps1'"));
    }

    #[test]
    fn ignores_ps1_as_argument_to_other_cmd() {
        assert!(!is_powershell_command("cat build.ps1"));
        assert!(!is_powershell_command("rm old.ps1"));
        assert!(!is_powershell_command(".ps1"));
    }

    #[test]
    fn detects_explicit_ps_prefix() {
        assert!(is_powershell_command("ps: ls"));
        assert!(is_powershell_command("PS:Get-Date"));
        assert!(is_powershell_command("  Ps: 1 + 2"));
    }

    #[test]
    fn ignores_normal_shell_commands_and_comments() {
        let negatives = [
            "",
            "   ",
            "# Get-Process",
            "ls -la",
            "dir",
            "cd C:\\Users",
            "git status",
            "cargo build --release",
            "set FOO=bar",
            "get",
            "Get-",
            "Get- foo",
            "echo hello world",
        ];
        for s in negatives {
            assert!(!is_powershell_command(s), "expected false for: {s}");
        }
    }

    #[test]
    fn strip_ps_prefix_works() {
        assert_eq!(strip_ps_prefix("ps: Get-Date"), " Get-Date");
        assert_eq!(strip_ps_prefix("  PS:1+1"), "1+1");
        assert_eq!(strip_ps_prefix("Get-Date"), "Get-Date");
    }

    #[test]
    fn run_powershell_empty_returns_zero() {
        let cwd = std::env::temp_dir();
        assert_eq!(run_powershell(&cwd, ""), 0);
        assert_eq!(run_powershell(&cwd, "ps:   "), 0);
    }

    #[test]
    fn run_powershell_executes_command_and_exit_code() {
        let cwd = std::env::temp_dir();
        assert_eq!(run_powershell(&cwd, "ps: exit 0"), 0);
        assert_eq!(run_powershell(&cwd, "exit 7"), 7);
    }
}
