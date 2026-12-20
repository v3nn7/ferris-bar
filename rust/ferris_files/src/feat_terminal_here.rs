//! Command-line builder for opening terminals in a target directory (pure Rust, std only).
//!
//! Edition 2021. Builds safe, properly quoted Windows launch specifications for:
//! - `ferris-sh.exe`
//! - `wt.exe` (Windows Terminal)
//! - `powershell.exe` (Windows PowerShell)
//! - `cmd.exe` (Command Prompt)
//!
//! All quoting follows Microsoft's `CommandLineToArgvW` / C runtime rules, with
//! shell-specific escaping for PowerShell (`-LiteralPath` single-quoted strings)
//! and `cmd.exe` (`/K cd /D "..."` with injection checks).

use std::error::Error;
use std::fmt;
use std::path::Path;
use std::process::Command;

/// Supported terminals for "Open terminal here".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TerminalKind {
    /// Lightweight FerrisShell REPL (`ferris-sh.exe`).
    #[default]
    FerrisSh,
    /// Windows Terminal (`wt.exe`).
    WindowsTerminal,
    /// Windows PowerShell (`powershell.exe`).
    PowerShell,
    /// Windows Command Prompt (`cmd.exe`).
    Cmd,
}

impl TerminalKind {
    /// All supported terminals in canonical display order.
    pub const ALL: [TerminalKind; 4] = [
        TerminalKind::FerrisSh,
        TerminalKind::WindowsTerminal,
        TerminalKind::PowerShell,
        TerminalKind::Cmd,
    ];

    /// Default executable file name on Windows.
    pub const fn executable(self) -> &'static str {
        match self {
            TerminalKind::FerrisSh => "ferris-sh.exe",
            TerminalKind::WindowsTerminal => "wt.exe",
            TerminalKind::PowerShell => "powershell.exe",
            TerminalKind::Cmd => "cmd.exe",
        }
    }

    /// Stable lowercase key suitable for configuration persistence.
    pub const fn as_key(self) -> &'static str {
        match self {
            TerminalKind::FerrisSh => "ferris-sh",
            TerminalKind::WindowsTerminal => "wt",
            TerminalKind::PowerShell => "powershell",
            TerminalKind::Cmd => "cmd",
        }
    }

    /// Human-readable display name.
    pub const fn display_name(self) -> &'static str {
        match self {
            TerminalKind::FerrisSh => "FerrisShell",
            TerminalKind::WindowsTerminal => "Windows Terminal",
            TerminalKind::PowerShell => "PowerShell",
            TerminalKind::Cmd => "Command Prompt",
        }
    }

    /// Parses a terminal key or executable name (case-insensitive).
    pub fn from_key(key: &str) -> Option<Self> {
        let lower = key.trim().to_ascii_lowercase();
        match lower.as_str() {
            "ferris-sh" | "ferris_sh" | "ferris-sh.exe" | "ferrisshell" => Some(Self::FerrisSh),
            "wt" | "wt.exe" | "windowsterminal" | "windows-terminal" => Some(Self::WindowsTerminal),
            "powershell" | "powershell.exe" | "pwsh" | "ps" => Some(Self::PowerShell),
            "cmd" | "cmd.exe" | "command" | "commandprompt" => Some(Self::Cmd),
            _ => None,
        }
    }
}

impl fmt::Display for TerminalKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

/// Errors produced when validating or building a terminal launch command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalError {
    /// The supplied directory path was empty or whitespace-only.
    EmptyDirectory,
    /// A path, executable, or option contained a forbidden control character (`\0`, `\r`, `\n`).
    ForbiddenControlChar(char),
    /// A path contained a double quote (`"`), which cannot be safely represented in `cmd.exe /K cd /D "..."`.
    UnsupportedCmdQuote,
}

impl fmt::Display for TerminalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TerminalError::EmptyDirectory => f.write_str("directory path must not be empty"),
            TerminalError::ForbiddenControlChar(ch) => {
                write!(
                    f,
                    "value contains forbidden control character (U+{:04X})",
                    *ch as u32
                )
            }
            TerminalError::UnsupportedCmdQuote => {
                f.write_str("cmd.exe directory path must not contain double quotes")
            }
        }
    }
}

impl Error for TerminalError {}

/// Optional customization applied when constructing a [`LaunchSpec`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LaunchOptions {
    /// Overrides the default executable path (e.g. `C:\Tools\ferris-sh.exe`).
    pub executable_override: Option<String>,
    /// Windows Terminal profile name (`-p <profile>`). Ignored by other terminals.
    pub wt_profile: Option<String>,
    /// Windows Terminal tab title (`--title <title>`). Ignored by other terminals.
    pub wt_title: Option<String>,
    /// Optional startup command to execute inside the terminal.
    pub startup_command: Option<String>,
}

impl LaunchOptions {
    /// Creates default options with no overrides.
    pub fn new() -> Self {
        Self::default()
    }

    /// Overrides the executable path.
    pub fn with_executable(mut self, exe: impl Into<String>) -> Self {
        self.executable_override = Some(exe.into());
        self
    }

    /// Sets the Windows Terminal profile (`-p`).
    pub fn with_wt_profile(mut self, profile: impl Into<String>) -> Self {
        self.wt_profile = Some(profile.into());
        self
    }

    /// Sets the Windows Terminal tab title (`--title`).
    pub fn with_wt_title(mut self, title: impl Into<String>) -> Self {
        self.wt_title = Some(title.into());
        self
    }

    /// Sets an optional startup command to run in the target directory.
    pub fn with_startup_command(mut self, cmd: impl Into<String>) -> Self {
        self.startup_command = Some(cmd.into());
        self
    }
}

/// Fully constructed terminal launch specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchSpec {
    /// Target terminal kind.
    pub kind: TerminalKind,
    /// Executable name or overridden path.
    pub executable: String,
    /// Normalized Windows working directory.
    pub working_dir: String,
    /// Unquoted argument list suitable for `std::process::Command::args`.
    pub args: Vec<String>,
    /// Complete Windows command line string suitable for `CreateProcessW` or logging.
    pub command_line: String,
    /// Argument-only portion of `command_line` (e.g. for `ShellExecuteW` `lpParameters`).
    pub args_line: String,
}

impl LaunchSpec {
    /// Builds a [`std::process::Command`] configured with `executable`, `working_dir`, and `args`.
    pub fn to_std_command(&self) -> Command {
        let mut cmd = Command::new(&self.executable);
        cmd.current_dir(&self.working_dir);
        cmd.args(&self.args);
        cmd
    }
}

/// Checks a string for `\0`, `\r`, or `\n`.
fn validate_no_control_chars(s: &str) -> Result<(), TerminalError> {
    for ch in s.chars() {
        if matches!(ch, '\0' | '\r' | '\n') {
            return Err(TerminalError::ForbiddenControlChar(ch));
        }
    }
    Ok(())
}

/// Normalizes a Windows directory path string for terminal launching:
/// - rejects empty/whitespace-only strings and `\0`/`\r`/`\n`
/// - converts `/` to `\`
/// - strips extended-length prefixes (`\\?\C:\...` -> `C:\...`, `\\?\UNC\...` -> `\\...`)
/// - collapses redundant trailing backslashes while preserving drive roots (`C:\`) and UNC share roots (`\\server\share\`)
pub fn normalize_windows_dir(dir: &str) -> Result<String, TerminalError> {
    validate_no_control_chars(dir)?;
    let trimmed = dir.trim();
    if trimmed.is_empty() {
        return Err(TerminalError::EmptyDirectory);
    }

    let mut path = trimmed.replace('/', "\\");

    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        path = format!(r"\\{}", rest);
    } else if let Some(rest) = path.strip_prefix(r"\\?\") {
        // Only strip verbatim prefix when followed by a drive root (e.g. C:\...)
        if rest.len() >= 3 && rest.as_bytes()[1] == b':' && rest.as_bytes()[2] == b'\\' {
            path = rest.to_string();
        }
    }

    // Preserve root backslashes while trimming redundant trailing backslashes.
    while path.ends_with('\\') {
        if is_windows_root(&path) {
            break;
        }
        path.pop();
    }

    Ok(path)
}

/// Normalizes a [`Path`] for Windows terminal launching.
pub fn normalize_windows_path(path: &Path) -> Result<String, TerminalError> {
    normalize_windows_dir(&path.to_string_lossy())
}

/// Returns `true` if `path` is a Windows drive root (`C:\`) or UNC share root (`\\server\share\`).
fn is_windows_root(path: &str) -> bool {
    let bytes = path.as_bytes();
    // Drive root: e.g. `C:\`
    if bytes.len() == 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && bytes[2] == b'\\'
    {
        return true;
    }
    // UNC share root: e.g. `\\server\share\`
    if let Some(rest) = path.strip_prefix(r"\\") {
        let trimmed = rest.trim_end_matches('\\');
        // Must have exactly two components (`server` and `share`) and end with a single `\`.
        if rest.ends_with('\\') && !rest.ends_with(r"\\") {
            let mut parts = trimmed.split('\\');
            if let (Some(server), Some(share), None) = (parts.next(), parts.next(), parts.next()) {
                return !server.is_empty() && !share.is_empty();
            }
        }
    }
    false
}

/// Quotes a single argument following Microsoft's `CommandLineToArgvW` / C runtime rules.
///
/// - Empty arguments become `""`.
/// - Arguments without whitespace or `"` are returned unchanged.
/// - Backslashes immediately preceding `"` are doubled (`2n + 1` backslashes + `"`).
/// - Trailing backslashes immediately preceding the closing `"` are doubled.
pub fn quote_windows_arg(arg: &str) -> String {
    if arg.is_empty() {
        return "\"\"".to_string();
    }

    let needs_quotes = arg
        .chars()
        .any(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0B' | '"'));
    if !needs_quotes {
        return arg.to_string();
    }

    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');

    let mut backslashes = 0usize;
    for ch in arg.chars() {
        match ch {
            '\\' => {
                backslashes += 1;
            }
            '"' => {
                for _ in 0..(backslashes * 2 + 1) {
                    out.push('\\');
                }
                out.push('"');
                backslashes = 0;
            }
            other => {
                for _ in 0..backslashes {
                    out.push('\\');
                }
                backslashes = 0;
                out.push(other);
            }
        }
    }

    for _ in 0..(backslashes * 2) {
        out.push('\\');
    }
    out.push('"');
    out
}

/// Joins an executable and arguments using [`quote_windows_arg`].
pub fn join_windows_command_line(executable: &str, args: &[String]) -> String {
    let mut out = quote_windows_arg(executable);
    for arg in args {
        out.push(' ');
        out.push_str(&quote_windows_arg(arg));
    }
    out
}

/// Wraps a string as a PowerShell single-quoted literal, doubling any embedded `'`.
///
/// Single-quoted strings in PowerShell disable variable expansion (`$foo`),
/// subexpressions (`$(...)`), backtick escapes, and wildcard interpretation
/// when paired with `-LiteralPath`.
pub fn escape_powershell_single_quoted(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('\'');
    for ch in value.chars() {
        if ch == '\'' {
            out.push('\'');
        }
        out.push(ch);
    }
    out.push('\'');
    out
}

/// Escapes a directory path for `cmd.exe /K cd /D "..."`.
///
/// Rejects embedded double quotes because `cmd.exe` does not support `\"` escaping
/// inside double-quoted `cd /D` arguments. Characters such as `&`, `|`, `<`, `>`,
/// `(`, `)`, and `^` are safe literally inside double quotes.
pub fn quote_cmd_dir(dir: &str) -> Result<String, TerminalError> {
    validate_no_control_chars(dir)?;
    if dir.contains('"') {
        return Err(TerminalError::UnsupportedCmdQuote);
    }
    Ok(format!("\"{}\"", dir))
}

/// Builds a [`LaunchSpec`] for opening `kind` in `dir` with default options.
pub fn build_launch(kind: TerminalKind, dir: &str) -> Result<LaunchSpec, TerminalError> {
    build_launch_with_options(kind, dir, &LaunchOptions::default())
}

/// Builds a [`LaunchSpec`] for opening `kind` in `path` with default options.
pub fn build_launch_path(kind: TerminalKind, path: &Path) -> Result<LaunchSpec, TerminalError> {
    let dir = normalize_windows_path(path)?;
    build_launch_with_options(kind, &dir, &LaunchOptions::default())
}

/// Convenience helper returning just the full Windows command-line string.
pub fn build_command_line(kind: TerminalKind, dir: &str) -> Result<String, TerminalError> {
    Ok(build_launch(kind, dir)?.command_line)
}

/// Builds a [`LaunchSpec`] for opening `kind` in `dir` with custom [`LaunchOptions`].
pub fn build_launch_with_options(
    kind: TerminalKind,
    dir: &str,
    opts: &LaunchOptions,
) -> Result<LaunchSpec, TerminalError> {
    let working_dir = normalize_windows_dir(dir)?;
    let executable = match &opts.executable_override {
        Some(exe) => {
            validate_no_control_chars(exe)?;
            let trimmed = exe.trim();
            if trimmed.is_empty() {
                kind.executable().to_string()
            } else {
                trimmed.to_string()
            }
        }
        None => kind.executable().to_string(),
    };

    if let Some(ref cmd) = opts.startup_command {
        validate_no_control_chars(cmd)?;
    }

    match kind {
        TerminalKind::FerrisSh => build_ferris_sh(executable, working_dir, opts),
        TerminalKind::WindowsTerminal => build_windows_terminal(executable, working_dir, opts),
        TerminalKind::PowerShell => build_powershell(executable, working_dir, opts),
        TerminalKind::Cmd => build_cmd(executable, working_dir, opts),
    }
}

fn build_ferris_sh(
    executable: String,
    working_dir: String,
    opts: &LaunchOptions,
) -> Result<LaunchSpec, TerminalError> {
    // ferris-sh.exe inherits its working directory from the parent process and
    // rejects unknown flags like --cwd; -c <cmd> executes a command string.
    let mut args = Vec::new();
    if let Some(ref cmd) = opts.startup_command {
        if !cmd.trim().is_empty() {
            args.push("-c".to_string());
            args.push(cmd.clone());
        }
    }

    let args_line = args
        .iter()
        .map(|a| quote_windows_arg(a))
        .collect::<Vec<_>>()
        .join(" ");
    let command_line = if args_line.is_empty() {
        quote_windows_arg(&executable)
    } else {
        format!("{} {}", quote_windows_arg(&executable), args_line)
    };

    Ok(LaunchSpec {
        kind: TerminalKind::FerrisSh,
        executable,
        working_dir,
        args,
        command_line,
        args_line,
    })
}

fn build_windows_terminal(
    executable: String,
    working_dir: String,
    opts: &LaunchOptions,
) -> Result<LaunchSpec, TerminalError> {
    let mut args = Vec::new();

    if let Some(ref profile) = opts.wt_profile {
        validate_no_control_chars(profile)?;
        if !profile.trim().is_empty() {
            args.push("-p".to_string());
            args.push(profile.trim().to_string());
        }
    }

    if let Some(ref title) = opts.wt_title {
        validate_no_control_chars(title)?;
        if !title.trim().is_empty() {
            args.push("--title".to_string());
            args.push(title.trim().to_string());
        }
    }

    args.push("-d".to_string());
    args.push(working_dir.clone());

    if let Some(ref cmd) = opts.startup_command {
        if !cmd.trim().is_empty() {
            args.push("cmd.exe".to_string());
            args.push("/K".to_string());
            args.push(cmd.clone());
        }
    }

    let args_line = args
        .iter()
        .map(|a| quote_windows_arg(a))
        .collect::<Vec<_>>()
        .join(" ");
    let command_line = format!("{} {}", quote_windows_arg(&executable), args_line);

    Ok(LaunchSpec {
        kind: TerminalKind::WindowsTerminal,
        executable,
        working_dir,
        args,
        command_line,
        args_line,
    })
}

fn build_powershell(
    executable: String,
    working_dir: String,
    opts: &LaunchOptions,
) -> Result<LaunchSpec, TerminalError> {
    let ps_literal = escape_powershell_single_quoted(&working_dir);
    let mut ps_command = format!("Set-Location -LiteralPath {}", ps_literal);
    if let Some(ref cmd) = opts.startup_command {
        if !cmd.trim().is_empty() {
            ps_command.push_str("; ");
            ps_command.push_str(cmd.trim());
        }
    }

    let args = vec![
        "-NoExit".to_string(),
        "-Command".to_string(),
        ps_command,
    ];
    let args_line = args
        .iter()
        .map(|a| quote_windows_arg(a))
        .collect::<Vec<_>>()
        .join(" ");
    let command_line = format!("{} {}", quote_windows_arg(&executable), args_line);

    Ok(LaunchSpec {
        kind: TerminalKind::PowerShell,
        executable,
        working_dir,
        args,
        command_line,
        args_line,
    })
}

fn build_cmd(
    executable: String,
    working_dir: String,
    opts: &LaunchOptions,
) -> Result<LaunchSpec, TerminalError> {
    let quoted_dir = quote_cmd_dir(&working_dir)?;
    let mut body = format!("cd /D {}", quoted_dir);
    if let Some(ref cmd) = opts.startup_command {
        if !cmd.trim().is_empty() {
            body.push_str(" && ");
            body.push_str(cmd.trim());
        }
    }

    let args = vec!["/K".to_string(), body.clone()];
    // cmd.exe parses `/K` using its own rules rather than CommandLineToArgvW,
    // so emitting `cd /D "<dir>"` directly avoids breaking root paths like `C:\`.
    let args_line = format!("/K {}", body);
    let command_line = format!("{} {}", quote_windows_arg(&executable), args_line);

    Ok(LaunchSpec {
        kind: TerminalKind::Cmd,
        executable,
        working_dir,
        args,
        command_line,
        args_line,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_kind_roundtrip_and_names() {
        for kind in TerminalKind::ALL {
            assert_eq!(TerminalKind::from_key(kind.as_key()), Some(kind));
            assert_eq!(
                TerminalKind::from_key(&kind.executable().to_ascii_uppercase()),
                Some(kind)
            );
            assert!(!kind.display_name().is_empty());
        }
        assert_eq!(TerminalKind::from_key("pwsh"), Some(TerminalKind::PowerShell));
        assert_eq!(TerminalKind::from_key("unknown"), None);
    }

    #[test]
    fn normalize_paths_handles_slashes_roots_and_unc() {
        assert_eq!(
            normalize_windows_dir("C:/Users/Alice/Projects/").unwrap(),
            r"C:\Users\Alice\Projects"
        );
        assert_eq!(normalize_windows_dir(r"C:\").unwrap(), r"C:\");
        assert_eq!(normalize_windows_dir(r"C:\\\").unwrap(), r"C:\");
        assert_eq!(normalize_windows_dir(r"\\?\C:\Temp\Sub\").unwrap(), r"C:\Temp\Sub");
        assert_eq!(normalize_windows_dir(r"\\?\C:\").unwrap(), r"C:\");
        assert_eq!(
            normalize_windows_dir(r"\\?\UNC\server\share\dir\").unwrap(),
            r"\\server\share\dir"
        );
        assert_eq!(
            normalize_windows_dir(r"\\server\share\").unwrap(),
            r"\\server\share\"
        );
        assert_eq!(
            normalize_windows_dir(r"\\server\share\\\").unwrap(),
            r"\\server\share\"
        );
        assert_eq!(
            normalize_windows_dir(r"\\server\share\folder\").unwrap(),
            r"\\server\share\folder"
        );
    }

    #[test]
    fn normalize_paths_rejects_empty_and_control_chars() {
        assert_eq!(normalize_windows_dir(""), Err(TerminalError::EmptyDirectory));
        assert_eq!(normalize_windows_dir("   \t  "), Err(TerminalError::EmptyDirectory));
        assert_eq!(
            normalize_windows_dir("C:\\bad\0path"),
            Err(TerminalError::ForbiddenControlChar('\0'))
        );
        assert_eq!(
            normalize_windows_dir("C:\\bad\npath"),
            Err(TerminalError::ForbiddenControlChar('\n'))
        );
        assert_eq!(
            normalize_windows_dir("C:\\bad\rpath"),
            Err(TerminalError::ForbiddenControlChar('\r'))
        );
    }

    #[test]
    fn quote_windows_arg_follows_crt_rules() {
        assert_eq!(quote_windows_arg(""), "\"\"");
        assert_eq!(quote_windows_arg("simple"), "simple");
        assert_eq!(quote_windows_arg(r"C:\Temp"), r"C:\Temp");
        assert_eq!(quote_windows_arg(r"C:\"), r"C:\");
        assert_eq!(quote_windows_arg(r"C:\My Folder"), r#""C:\My Folder""#);
        // Trailing backslashes must be doubled before closing quote.
        assert_eq!(quote_windows_arg(r"C:\My Folder\"), r#""C:\My Folder\\""#);
        assert_eq!(quote_windows_arg(r"C:\My Folder\\"), r#""C:\My Folder\\\\""#);
        // Quotes inside argument require 2n+1 backslashes.
        assert_eq!(quote_windows_arg(r#"a"b"#), r#""a\"b""#);
        assert_eq!(quote_windows_arg(r#"a\"b"#), r#""a\\\"b""#);
        assert_eq!(quote_windows_arg(r#"a\\"b"#), r#""a\\\\\"b""#);
        // Tabs also trigger quoting.
        assert_eq!(quote_windows_arg("a\tb"), "\"a\tb\"");
    }

    #[test]
    fn escape_powershell_single_quoted_doubles_apostrophes() {
        assert_eq!(escape_powershell_single_quoted(r"C:\Temp"), r"'C:\Temp'");
        assert_eq!(
            escape_powershell_single_quoted(r"C:\Users\O'Brien\Files [1]"),
            r"'C:\Users\O''Brien\Files [1]'"
        );
        assert_eq!(
            escape_powershell_single_quoted(r"C:\$env:PATH;`rm"),
            r"'C:\$env:PATH;`rm'"
        );
    }

    #[test]
    fn ferris_sh_launch_inherits_cwd_and_supports_command() {
        let spec = build_launch(TerminalKind::FerrisSh, r"C:\My Projects\demo\").unwrap();
        assert_eq!(spec.executable, "ferris-sh.exe");
        assert_eq!(spec.working_dir, r"C:\My Projects\demo");
        assert!(spec.args.is_empty());
        assert_eq!(spec.args_line, "");
        assert_eq!(spec.command_line, "ferris-sh.exe");

        let opts = LaunchOptions::new()
            .with_executable(r"C:\Program Files\Ferris\ferris-sh.exe")
            .with_startup_command("ls -la");
        let spec = build_launch_with_options(TerminalKind::FerrisSh, r"C:\Work", &opts).unwrap();
        assert_eq!(spec.args, vec!["-c", "ls -la"]);
        assert_eq!(
            spec.command_line,
            r#""C:\Program Files\Ferris\ferris-sh.exe" -c "ls -la""#
        );
    }

    #[test]
    fn windows_terminal_launch_quotes_dir_and_options() {
        let spec = build_launch(TerminalKind::WindowsTerminal, r"C:\My Projects\app").unwrap();
        assert_eq!(spec.args, vec!["-d", r"C:\My Projects\app"]);
        assert_eq!(spec.command_line, r#"wt.exe -d "C:\My Projects\app""#);

        // Drive root needs no quotes and stays valid.
        let root = build_launch(TerminalKind::WindowsTerminal, r"C:\").unwrap();
        assert_eq!(root.command_line, r"wt.exe -d C:\");

        // UNC share root with space gets doubled trailing backslash inside quotes.
        let unc = build_launch(TerminalKind::WindowsTerminal, r"\\server\my share\").unwrap();
        assert_eq!(unc.command_line, r#"wt.exe -d "\\server\my share\\""#);

        // Profile and title options.
        let opts = LaunchOptions::new()
            .with_wt_profile("Ferris Shell")
            .with_wt_title("Dev & Build");
        let spec =
            build_launch_with_options(TerminalKind::WindowsTerminal, r"D:\repo", &opts).unwrap();
        assert_eq!(
            spec.args,
            vec!["-p", "Ferris Shell", "--title", "Dev & Build", "-d", r"D:\repo"]
        );
        assert_eq!(
            spec.command_line,
            r#"wt.exe -p "Ferris Shell" --title "Dev & Build" -d D:\repo"#
        );
    }

    #[test]
    fn powershell_launch_uses_literal_path_and_escapes_special_chars() {
        let dir = r"C:\Users\O'Brien\My [Projects] $test";
        let spec = build_launch(TerminalKind::PowerShell, dir).unwrap();
        assert_eq!(spec.args[0], "-NoExit");
        assert_eq!(spec.args[1], "-Command");
        assert_eq!(
            spec.args[2],
            r"Set-Location -LiteralPath 'C:\Users\O''Brien\My [Projects] $test'"
        );
        assert_eq!(
            spec.command_line,
            r#"powershell.exe -NoExit -Command "Set-Location -LiteralPath 'C:\Users\O''Brien\My [Projects] $test'""#
        );

        // Embedded double quotes inside a PowerShell path are properly CRT-escaped.
        let opts = LaunchOptions::new().with_startup_command(r#"Write-Host "hi""#);
        let spec = build_launch_with_options(TerminalKind::PowerShell, r"C:\Work", &opts).unwrap();
        assert_eq!(
            spec.args[2],
            r#"Set-Location -LiteralPath 'C:\Work'; Write-Host "hi""#
        );
        assert_eq!(
            spec.command_line,
            r#"powershell.exe -NoExit -Command "Set-Location -LiteralPath 'C:\Work'; Write-Host \"hi\"""#
        );
    }

    #[test]
    fn cmd_launch_handles_spaces_metachars_and_rejects_quotes() {
        let spec = build_launch(TerminalKind::Cmd, r"C:\A & B (Test)\dir").unwrap();
        assert_eq!(spec.args, vec!["/K", r#"cd /D "C:\A & B (Test)\dir""#]);
        assert_eq!(spec.args_line, r#"/K cd /D "C:\A & B (Test)\dir""#);
        assert_eq!(
            spec.command_line,
            r#"cmd.exe /K cd /D "C:\A & B (Test)\dir""#
        );

        let root = build_launch(TerminalKind::Cmd, r"C:\").unwrap();
        assert_eq!(root.command_line, r#"cmd.exe /K cd /D "C:\""#);

        let opts = LaunchOptions::new().with_startup_command("dir /b");
        let spec = build_launch_with_options(TerminalKind::Cmd, r"D:\Logs", &opts).unwrap();
        assert_eq!(spec.command_line, r#"cmd.exe /K cd /D "D:\Logs" && dir /b"#);

        assert_eq!(
            build_launch(TerminalKind::Cmd, r#"C:\bad"dir"#),
            Err(TerminalError::UnsupportedCmdQuote)
        );
    }

    #[test]
    fn build_launch_path_and_command_line_helpers() {
        let path = Path::new(r"C:/Projects/ferris");
        let spec = build_launch_path(TerminalKind::WindowsTerminal, path).unwrap();
        assert_eq!(spec.working_dir, r"C:\Projects\ferris");
        assert_eq!(
            build_command_line(TerminalKind::WindowsTerminal, r"C:/Projects/ferris").unwrap(),
            spec.command_line
        );
        let cmd = spec.to_std_command();
        assert_eq!(cmd.get_program(), "wt.exe");
    }

    #[test]
    fn join_windows_command_line_quotes_exe_and_args() {
        let line = join_windows_command_line(
            r"C:\Program Files\App\app.exe",
            &["--dir".to_string(), r"C:\My Dir\".to_string()],
        );
        assert_eq!(line, r#""C:\Program Files\App\app.exe" --dir "C:\My Dir\\""#);
    }
}
