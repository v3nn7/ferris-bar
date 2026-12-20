//! Startup & Scheduled Task detection helpers for `ferris-settings.exe`.
//!
//! Fixes the bug where `Autostart FerrisBar` reported `Wyłączony` even when
//! the elevated Windows Scheduled Task `\FerrisBar` (`AtLogOn`, `RunLevel Highest`)
//! was enabled. Zero external crates — `std` only (Rust 2021).

use std::fmt;
use std::path::Path;

/// Origin of a detected autostart entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupSource {
    ScheduledTask,
    RegistryRun,
    StartupFolder,
    None,
}

impl fmt::Display for StartupSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StartupSource::ScheduledTask => write!(f, "Harmonogram zadań"),
            StartupSource::RegistryRun => write!(f, "HKCU\\Run"),
            StartupSource::StartupFolder => write!(f, "Folder Autostart"),
            StartupSource::None => write!(f, "Brak"),
        }
    }
}

/// Safe formatting mode for displaying startup commands and paths in UI cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayMode {
    /// Full unmodified text.
    Full,
    /// Only the executable file name (e.g. `FerrisBar.exe`).
    ExeOnly,
    /// Truncated safely on UTF-8 character boundaries to at most `n` chars with `…`.
    Compact(usize),
}

impl DisplayMode {
    /// Formats `text` safely according to this mode without panicking on UTF-8 boundaries.
    pub fn format_text(self, text: &str) -> String {
        match self {
            DisplayMode::Full => text.to_string(),
            DisplayMode::ExeOnly => {
                let exe = extract_exe_path(text);
                if exe.is_empty() {
                    return String::new();
                }
                file_name_of(&exe)
            }
            DisplayMode::Compact(max_chars) => truncate_chars(text, max_chars),
        }
    }
}

impl fmt::Display for DisplayMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DisplayMode::Full => write!(f, "full"),
            DisplayMode::ExeOnly => write!(f, "exe"),
            DisplayMode::Compact(n) => write!(f, "compact({})", n),
        }
    }
}

/// A single autostart entry (e.g. from `HKCU\Run`, Startup folder, or Task Scheduler).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupEntry {
    pub name: String,
    pub cmd: String,
    pub exe_path: String,
    pub enabled: bool,
}

impl StartupEntry {
    /// Creates a new `StartupEntry`, automatically extracting `exe_path` from `cmd`.
    pub fn new(name: impl Into<String>, cmd: impl Into<String>, enabled: bool) -> Self {
        let cmd = cmd.into();
        let exe_path = extract_exe_path(&cmd);
        Self {
            name: name.into(),
            cmd,
            exe_path,
            enabled,
        }
    }

    /// Returns the localized status badge label.
    pub fn status_label(&self) -> &'static str {
        if self.enabled {
            "Włączony"
        } else {
            "Wyłączony"
        }
    }

    /// Formats this entry's command safely using the requested `DisplayMode`.
    pub fn format_cmd(&self, mode: DisplayMode) -> String {
        mode.format_text(&self.cmd)
    }

    /// Formats this entry's executable path safely using the requested `DisplayMode`.
    pub fn format_exe(&self, mode: DisplayMode) -> String {
        match mode {
            DisplayMode::Full => self.exe_path.clone(),
            DisplayMode::ExeOnly => file_name_of(&self.exe_path),
            DisplayMode::Compact(max_chars) => truncate_chars(&self.exe_path, max_chars),
        }
    }
}

impl fmt::Display for StartupEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} [{}] -> {}",
            self.name,
            self.status_label(),
            DisplayMode::Compact(64).format_text(&self.cmd)
        )
    }
}

/// Parsed fields from `schtasks /Query /TN <name> /FO LIST /V`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledTaskInfo {
    pub task_name: String,
    pub state: String,
    pub status: String,
    pub enabled: bool,
    pub schedule_type: Option<String>,
    pub run_as_user: Option<String>,
    pub task_to_run: Option<String>,
    pub exe_path: Option<String>,
    pub start_in: Option<String>,
    pub comment: Option<String>,
    pub run_level: Option<String>,
}

/// Resolved autostart status for `FerrisBar`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupStatus {
    pub enabled: bool,
    pub source: StartupSource,
    pub label: String,
    pub detail: String,
    pub task_name: Option<String>,
    pub trigger: Option<String>,
    pub run_level: Option<String>,
    pub command: Option<String>,
    pub exe_path: Option<String>,
}

impl StartupStatus {
    /// Builds a disabled status with an explanatory detail string.
    pub fn disabled(detail: impl Into<String>) -> Self {
        Self {
            enabled: false,
            source: StartupSource::None,
            label: "Wyłączony".to_string(),
            detail: detail.into(),
            task_name: None,
            trigger: None,
            run_level: None,
            command: None,
            exe_path: None,
        }
    }

    /// Builds a status from a parsed Windows Scheduled Task.
    pub fn from_scheduled_task(info: ScheduledTaskInfo) -> Self {
        let label = if info.enabled {
            "Włączony"
        } else {
            "Wyłączony"
        };
        let mut parts = vec![format!("Harmonogram zadań {}", info.task_name)];
        if let Some(ref trig) = info.schedule_type {
            if !trig.is_empty() {
                parts.push(trig.clone());
            }
        }
        if let Some(ref level) = info.run_level {
            if !level.is_empty() {
                parts.push(level.clone());
            }
        }
        if !info.enabled && !info.state.is_empty() {
            parts.push(info.state.clone());
        }
        let detail = parts.join(" · ");
        Self {
            enabled: info.enabled,
            source: StartupSource::ScheduledTask,
            label: label.to_string(),
            detail,
            task_name: Some(info.task_name),
            trigger: info.schedule_type,
            run_level: info.run_level,
            command: info.task_to_run,
            exe_path: info.exe_path,
        }
    }

    /// Builds an enabled status from an `HKCU\...\Run` registry value.
    pub fn from_registry_run(name: impl Into<String>, cmd: impl Into<String>) -> Self {
        let name = name.into();
        let cmd = cmd.into();
        let exe_path = extract_exe_path(&cmd);
        let short = DisplayMode::Compact(42).format_text(&cmd);
        Self {
            enabled: true,
            source: StartupSource::RegistryRun,
            label: "Włączony".to_string(),
            detail: format!("HKCU\\...\\Run ({}) → {}", name, short),
            task_name: None,
            trigger: Some("At logon".to_string()),
            run_level: None,
            command: Some(cmd),
            exe_path: if exe_path.is_empty() {
                None
            } else {
                Some(exe_path)
            },
        }
    }

    /// Builds an enabled status from a file inside the user's Startup folder.
    pub fn from_startup_folder(file_name: impl Into<String>) -> Self {
        let file_name = file_name.into();
        Self {
            enabled: true,
            source: StartupSource::StartupFolder,
            label: "Włączony".to_string(),
            detail: format!("Folder Autostart → {}", file_name),
            task_name: None,
            trigger: Some("At logon".to_string()),
            run_level: None,
            command: Some(file_name.clone()),
            exe_path: None,
        }
    }

    /// Returns the short UI badge text (`"Włączony"` or `"Wyłączony"`).
    pub fn badge_text(&self) -> &'static str {
        if self.enabled {
            "Włączony"
        } else {
            "Wyłączony"
        }
    }
}

impl fmt::Display for StartupStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} — {}", self.label, self.detail)
    }
}

/// Parses the verbose list output of `schtasks /Query /TN <name> /FO LIST /V`.
///
/// Supports both English and Polish localized Windows `schtasks.exe` output.
/// Returns `None` if the output is empty, reports an error, or contains no `TaskName`.
pub fn parse_schtasks_query(output: &str) -> Option<ScheduledTaskInfo> {
    let cleaned = output.strip_prefix('\u{feff}').unwrap_or(output);
    let mut task_name: Option<String> = None;
    let mut state = String::new();
    let mut status = String::new();
    let mut schedule_type: Option<String> = None;
    let mut run_as_user: Option<String> = None;
    let mut task_to_run: Option<String> = None;
    let mut start_in: Option<String> = None;
    let mut comment: Option<String> = None;
    let mut run_level: Option<String> = None;

    for raw_line in cleaned.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let upper = line.to_ascii_uppercase();
        if upper.starts_with("ERROR:") || line.starts_with("BŁĄD:") || line.starts_with("BLAD:") {
            return None;
        }
        // Split on the FIRST colon so Windows paths like `C:\foo\bar.exe` remain intact.
        let Some((key_raw, val_raw)) = line.split_once(':') else {
            continue;
        };
        let key = key_raw.trim().to_lowercase();
        let val = val_raw.trim();

        match key.as_str() {
            "taskname" | "nazwa zadania" => {
                if !val.is_empty() {
                    task_name = Some(val.to_string());
                }
            }
            "status" | "stan" => {
                status = val.to_string();
            }
            "scheduled task state" | "stan zaplanowanego zadania" => {
                state = val.to_string();
            }
            "schedule type" | "typ harmonogramu" => {
                if !val.is_empty() && !is_na(val) {
                    schedule_type = Some(val.to_string());
                }
            }
            "run as user" | "uruchom jako użytkownik" | "uruchom jako uzytkownik" => {
                if !val.is_empty() && !is_na(val) {
                    run_as_user = Some(val.to_string());
                }
            }
            "task to run" | "zadanie do uruchomienia" => {
                if !val.is_empty() && !is_na(val) {
                    task_to_run = Some(val.to_string());
                }
            }
            "start in" | "uruchom w" | "rozpocznij w" => {
                if !val.is_empty() && !is_na(val) {
                    start_in = Some(val.to_string());
                }
            }
            "comment" | "komentarz" => {
                if !val.is_empty() && !is_na(val) {
                    comment = Some(val.to_string());
                }
            }
            "run level" | "poziom uprawnień" | "poziom uprawnien" => {
                if !val.is_empty() && !is_na(val) {
                    run_level = Some(val.to_string());
                }
            }
            _ => {}
        }
    }

    let task_name = task_name?;
    let enabled = infer_task_enabled(&state, &status);
    let exe_path = task_to_run
        .as_deref()
        .map(extract_exe_path)
        .filter(|s| !s.is_empty());

    if run_level.is_none() {
        if let Some(ref c) = comment {
            let cl = c.to_lowercase();
            if cl.contains("elevated") || cl.contains("highest") {
                run_level = Some("Highest".to_string());
            }
        }
    }

    Some(ScheduledTaskInfo {
        task_name,
        state,
        status,
        enabled,
        schedule_type,
        run_as_user,
        task_to_run,
        exe_path,
        start_in,
        comment,
        run_level,
    })
}

/// Resolves the effective `FerrisBar` autostart status across all supported sources.
///
/// Priority:
/// 1. Enabled Windows Scheduled Task (`\FerrisBar`)
/// 2. `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` entry
/// 3. Startup folder shortcut (`shell:startup`)
/// 4. Disabled Scheduled Task (if found) or generic disabled message
pub fn resolve_ferrisbar_startup(
    schtasks_output: Option<&str>,
    registry_run_value: Option<&str>,
    startup_folder_file: Option<&str>,
) -> StartupStatus {
    let parsed_task = schtasks_output.and_then(parse_schtasks_query);

    if let Some(ref task) = parsed_task {
        if task.enabled {
            return StartupStatus::from_scheduled_task(task.clone());
        }
    }

    if let Some(cmd) = registry_run_value {
        let trimmed = cmd.trim();
        if !trimmed.is_empty() {
            return StartupStatus::from_registry_run("FerrisBar", trimmed);
        }
    }

    if let Some(file) = startup_folder_file {
        let trimmed = file.trim();
        if !trimmed.is_empty() {
            return StartupStatus::from_startup_folder(trimmed);
        }
    }

    if let Some(task) = parsed_task {
        return StartupStatus::from_scheduled_task(task);
    }

    StartupStatus::disabled("Nie wykryto wpisu w Harmonogramie zadań, HKCU\\Run ani Autostarcie")
}

/// Extracts the executable path from a Windows command line.
///
/// Examples:
/// - `"\"C:\\Program Files\\Ferris\\FerrisBar.exe\" --tray"` -> `"C:\\Program Files\\Ferris\\FerrisBar.exe"`
/// - `"C:\\Users\\a\\.config\\ferris-bar\\FerrisBar.exe --minimized"` -> `"C:\\Users\\a\\.config\\ferris-bar\\FerrisBar.exe"`
/// - `"C:\\Program Files\\My App\\app.exe -v"` -> `"C:\\Program Files\\My App\\app.exe"`
pub fn extract_exe_path(cmd: &str) -> String {
    let s = cmd.trim();
    if s.is_empty() {
        return String::new();
    }

    // Handle double-quoted or single-quoted executable paths.
    if let Some(rest) = s.strip_prefix('"') {
        return rest
            .split_once('"')
            .map(|(path, _)| path)
            .unwrap_or(rest)
            .trim()
            .to_string();
    }
    if let Some(rest) = s.strip_prefix('\'') {
        return rest
            .split_once('\'')
            .map(|(path, _)| path)
            .unwrap_or(rest)
            .trim()
            .to_string();
    }

    // Unquoted path: prefer stopping right after a `.exe` token (handles spaces in folder names).
    let lower = s.to_ascii_lowercase();
    let mut search_from = 0;
    while let Some(rel) = lower[search_from..].find(".exe") {
        let end = search_from + rel + 4;
        if end == s.len() || s[end..].starts_with(char::is_whitespace) {
            return s[..end].trim().to_string();
        }
        search_from = end;
    }

    // Fallback: first whitespace-delimited token.
    s.split_whitespace().next().unwrap_or("").to_string()
}

/// Queries `schtasks.exe` for the named Windows Scheduled Task without flashing a console window.
#[cfg(windows)]
pub fn query_scheduled_task(task_name: &str) -> Option<ScheduledTaskInfo> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = Command::new("schtasks")
        .args(["/Query", "/TN", task_name, "/FO", "LIST", "/V"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_schtasks_query(&text)
}

#[cfg(not(windows))]
pub fn query_scheduled_task(_task_name: &str) -> Option<ScheduledTaskInfo> {
    None
}

fn infer_task_enabled(state: &str, status: &str) -> bool {
    let st = state.trim().to_lowercase();
    if matches!(
        st.as_str(),
        "enabled" | "włączone" | "włączony" | "wlaczone" | "aktywne" | "yes" | "tak"
    ) {
        return true;
    }
    if matches!(
        st.as_str(),
        "disabled" | "wyłączone" | "wyłączony" | "wylaczone" | "nieaktywne" | "no" | "nie"
    ) {
        return false;
    }

    let s = status.trim().to_lowercase();
    matches!(
        s.as_str(),
        "ready" | "running" | "queued" | "gotowe" | "uruchomione" | "w kolejce"
    )
}

fn is_na(val: &str) -> bool {
    matches!(
        val.trim().to_lowercase().as_str(),
        "n/a" | "brak" | "none" | "nie dotyczy"
    )
}

fn file_name_of(path: &str) -> String {
    // Handle Windows separators even when tested on non-Windows hosts.
    if let Some((_, name)) = path.rsplit_once(['\\', '/']) {
        if !name.is_empty() {
            return name.to_string();
        }
    }
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    if max_chars == 1 {
        return "…".to_string();
    }
    let mut out: String = text.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_SCHTASKS_EN: &str = r#"
Folder: \
HostName:                             DESKTOP-563AT22
TaskName:                             \FerrisBar
Next Run Time:                        N/A
Status:                               Ready
Logon Mode:                           Interactive only
Last Run Time:                        30.11.1999 00:00:00
Last Result:                          267011
Author:                               N/A
Task To Run:                          C:\Users\v3nn7\.config\ferris-bar\FerrisBar.exe 
Start In:                             C:\Users\v3nn7\.config\ferris-bar
Comment:                              FerrisShell v2 Taskbar & Shell (elevated logon, no UAC prompt)
Scheduled Task State:                 Enabled
Run As User:                          v3nn7
Schedule Type:                        At logon time
"#;

    const SAMPLE_SCHTASKS_PL: &str = "\u{feff}
Folder: \\
Nazwa zadania:                        \\FerrisBar
Stan:                                 Gotowe
Zadanie do uruchomienia:              \"C:\\Program Files\\Ferris Bar\\FerrisBar.exe\" --tray
Uruchom w:                            C:\\Program Files\\Ferris Bar
Komentarz:                            FerrisShell elevated
Stan zaplanowanego zadania:           Włączone
Typ harmonogramu:                     Przy logowaniu
";

    const SAMPLE_SCHTASKS_DISABLED: &str = r#"
Folder: \
TaskName:                             \FerrisBar
Status:                               Disabled
Task To Run:                          "C:\Tools\FerrisBar.exe" --background
Scheduled Task State:                 Disabled
Schedule Type:                        At logon time
"#;

    #[test]
    fn parse_english_enabled_ferrisbar_task() {
        let info = parse_schtasks_query(SAMPLE_SCHTASKS_EN).expect("should parse EN output");
        assert_eq!(info.task_name, r"\FerrisBar");
        assert!(info.enabled);
        assert_eq!(info.status, "Ready");
        assert_eq!(info.state, "Enabled");
        assert_eq!(info.schedule_type.as_deref(), Some("At logon time"));
        assert_eq!(info.run_as_user.as_deref(), Some("v3nn7"));
        assert_eq!(info.run_level.as_deref(), Some("Highest"));
        assert_eq!(
            info.exe_path.as_deref(),
            Some(r"C:\Users\v3nn7\.config\ferris-bar\FerrisBar.exe")
        );
    }

    #[test]
    fn parse_polish_enabled_task_with_bom_and_quoted_args() {
        let info = parse_schtasks_query(SAMPLE_SCHTASKS_PL).expect("should parse PL output");
        assert_eq!(info.task_name, r"\FerrisBar");
        assert!(info.enabled);
        assert_eq!(info.schedule_type.as_deref(), Some("Przy logowaniu"));
        assert_eq!(
            info.exe_path.as_deref(),
            Some(r"C:\Program Files\Ferris Bar\FerrisBar.exe")
        );
    }

    #[test]
    fn parse_disabled_task() {
        let info = parse_schtasks_query(SAMPLE_SCHTASKS_DISABLED).expect("should parse disabled");
        assert!(!info.enabled);
        assert_eq!(info.state, "Disabled");
        assert_eq!(info.exe_path.as_deref(), Some(r"C:\Tools\FerrisBar.exe"));
    }

    #[test]
    fn parse_error_or_empty_returns_none() {
        assert!(parse_schtasks_query("").is_none());
        assert!(parse_schtasks_query("ERROR: The system cannot find the file specified.").is_none());
        assert!(parse_schtasks_query("BŁĄD: Nie można odnaleźć określonego pliku.").is_none());
    }

    #[test]
    fn resolve_reports_enabled_when_scheduled_task_is_enabled() {
        let st = resolve_ferrisbar_startup(Some(SAMPLE_SCHTASKS_EN), None, None);
        assert!(st.enabled);
        assert_eq!(st.source, StartupSource::ScheduledTask);
        assert_eq!(st.badge_text(), "Włączony");
        assert!(st.detail.contains(r"\FerrisBar"));
        assert!(st.detail.contains("At logon time"));
        assert!(st.detail.contains("Highest"));
    }

    #[test]
    fn resolve_falls_back_to_run_or_startup_folder_when_task_disabled() {
        let st = resolve_ferrisbar_startup(
            Some(SAMPLE_SCHTASKS_DISABLED),
            Some(r#""C:\Ferris\FerrisBar.exe" --autostart"#),
            None,
        );
        assert!(st.enabled);
        assert_eq!(st.source, StartupSource::RegistryRun);
        assert_eq!(st.exe_path.as_deref(), Some(r"C:\Ferris\FerrisBar.exe"));

        let st2 = resolve_ferrisbar_startup(None, None, Some("FerrisBar.lnk"));
        assert!(st2.enabled);
        assert_eq!(st2.source, StartupSource::StartupFolder);
        assert!(st2.detail.contains("FerrisBar.lnk"));
    }

    #[test]
    fn resolve_reports_disabled_when_nothing_found() {
        let st = resolve_ferrisbar_startup(None, None, None);
        assert!(!st.enabled);
        assert_eq!(st.source, StartupSource::None);
        assert_eq!(st.badge_text(), "Wyłączony");
    }

    #[test]
    fn extract_exe_path_handles_quotes_spaces_and_args() {
        assert_eq!(
            extract_exe_path(r#""C:\Program Files\My App\FerrisBar.exe" --args "hello world""#),
            r"C:\Program Files\My App\FerrisBar.exe"
        );
        assert_eq!(
            extract_exe_path(r"'C:\Tools\My App\tool.exe' /silent"),
            r"C:\Tools\My App\tool.exe"
        );
        assert_eq!(
            extract_exe_path(r"C:\Program Files\Ferris Bar\FerrisBar.exe --tray"),
            r"C:\Program Files\Ferris Bar\FerrisBar.exe"
        );
        assert_eq!(
            extract_exe_path(r"C:\Users\v3nn7\.config\ferris-bar\FerrisBar.exe "),
            r"C:\Users\v3nn7\.config\ferris-bar\FerrisBar.exe"
        );
        assert_eq!(extract_exe_path("   "), "");
    }

    #[test]
    fn startup_entry_and_display_mode_are_utf8_safe() {
        let entry = StartupEntry::new(
            "FerrisBar",
            r#""C:\Użytkownicy\żółć\FerrisBar.exe" --głośność"#,
            true,
        );
        assert_eq!(entry.name, "FerrisBar");
        assert_eq!(entry.exe_path, r"C:\Użytkownicy\żółć\FerrisBar.exe");
        assert!(entry.enabled);
        assert_eq!(entry.status_label(), "Włączony");
        assert_eq!(entry.format_exe(DisplayMode::ExeOnly), "FerrisBar.exe");
        assert_eq!(entry.format_exe(DisplayMode::Full), entry.exe_path);

        let compact = DisplayMode::Compact(10).format_text("C:\\Użytkownicy\\żółć\\app.exe");
        assert_eq!(compact.chars().count(), 10);
        assert!(compact.ends_with('…'));
        assert_eq!(DisplayMode::Compact(0).format_text("abc"), "");
        assert_eq!(DisplayMode::Compact(1).format_text("abc"), "…");
        assert_eq!(DisplayMode::Compact(5).to_string(), "compact(5)");
    }
}
