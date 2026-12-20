//! Taskbar window grouping, pin alias matching, and group cycling.
//!
//! Pure-Rust port of `FerrisBar.cs`'s `GetAppGroupKey`, `DoesWindowMatchPin`,
//! `RefreshApps` unpinned grouping loop, `ActivateOrCycleGroup` index math,
//! and `AddGroupBadge` label formatting. Zero external crates (`std` only).

use std::collections::HashMap;

/// Canonical group key for Windows Explorer and `ferris-files`.
pub const GROUP_KEY_EXPLORER: &str = "__explorer__";
/// Canonical group key for Windows Settings and `ferris-settings`.
pub const GROUP_KEY_SETTINGS: &str = "__settings__";
/// Canonical group key for Windows Task Manager and `ferris-taskmgr`.
pub const GROUP_KEY_TASKMGR: &str = "__taskmgr__";

/// Minimal metadata describing an open taskbar window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowEntry {
    pub hwnd: isize,
    pub exe_path: String,
    pub is_active: bool,
    pub is_minimized: bool,
}

impl WindowEntry {
    /// Creates a new [`WindowEntry`].
    pub fn new(hwnd: isize, exe_path: impl Into<String>, is_active: bool, is_minimized: bool) -> Self {
        Self {
            hwnd,
            exe_path: exe_path.into(),
            is_active,
            is_minimized,
        }
    }
}

/// Minimal metadata describing a pinned taskbar item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinEntry {
    pub name: String,
    pub target_path: String,
}

impl PinEntry {
    /// Creates a new [`PinEntry`].
    pub fn new(name: impl Into<String>, target_path: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            target_path: target_path.into(),
        }
    }
}

/// A group of windows sharing the same canonical application group key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowGroup {
    pub key: String,
    pub windows: Vec<WindowEntry>,
}

impl WindowGroup {
    /// Returns `true` if any window in the group is currently active.
    pub fn is_active(&self) -> bool {
        self.windows.iter().any(|w| w.is_active)
    }

    /// Returns the index of the first active window in the group, if any.
    pub fn active_index(&self) -> Option<usize> {
        self.windows.iter().position(|w| w.is_active)
    }

    /// Returns the badge label for this group (`None` for 0 or 1 window).
    pub fn badge_label(&self) -> Option<String> {
        group_badge_label(self.windows.len())
    }
}

/// Extracts the file name component after the last `\` or `/` separator.
fn file_name(path: &str) -> &str {
    match path.rfind(|c| c == '\\' || c == '/') {
        Some(idx) => &path[idx + 1..],
        None => path,
    }
}

/// Mirrors .NET's `Path.GetFileNameWithoutExtension`.
fn file_name_without_ext(path: &str) -> &str {
    let name = file_name(path);
    if name.is_empty() {
        return "";
    }
    match name.rfind('.') {
        Some(dot) => &name[..dot],
        None => name,
    }
}

/// Returns `true` if `haystack` ends with `suffix` ignoring ASCII case.
fn ends_with_ignore_ascii_case(haystack: &str, suffix: &str) -> bool {
    if haystack.len() < suffix.len() {
        return false;
    }
    let tail = &haystack[haystack.len() - suffix.len()..];
    tail.eq_ignore_ascii_case(suffix)
}

/// Maps a lowercased executable base name to its canonical alias group key, if any.
///
/// Mirrors the alias table in `FerrisBar.cs`:
/// - `ferris-files` <-> `explorer` -> `__explorer__`
/// - `ferris-settings` <-> `systemsettings` -> `__settings__`
/// - `ferris-taskmgr` <-> `taskmgr` -> `__taskmgr__`
pub fn canonical_alias(base_name: &str) -> Option<&'static str> {
    let lower = base_name.to_lowercase();
    match lower.as_str() {
        "ferris-files" | "explorer" => Some(GROUP_KEY_EXPLORER),
        "ferris-settings" | "systemsettings" => Some(GROUP_KEY_SETTINGS),
        "ferris-taskmgr" | "taskmgr" => Some(GROUP_KEY_TASKMGR),
        _ => None,
    }
}

/// Returns `true` if two executable paths (or base names) refer to the same
/// pin-matching alias family (`ferris-files`↔`explorer`,
/// `ferris-settings`↔`systemsettings`, `ferris-taskmgr`↔`taskmgr`).
pub fn are_pin_aliases(exe_a: &str, exe_b: &str) -> bool {
    let base_a = file_name_without_ext(exe_a);
    let base_b = file_name_without_ext(exe_b);
    if base_a.is_empty() || base_b.is_empty() {
        return false;
    }
    match (canonical_alias(base_a), canonical_alias(base_b)) {
        (Some(ka), Some(kb)) => ka == kb,
        _ => false,
    }
}

/// Computes the taskbar group key for a window.
///
/// Port of `FerrisBar.cs`'s `GetAppGroupKey(WinItem w)`:
/// - Empty `exe_path` or empty file stem falls back to `"hwnd:<hwnd>"`.
/// - Known Ferris/Windows pairs collapse to [`GROUP_KEY_EXPLORER`],
///   [`GROUP_KEY_SETTINGS`], or [`GROUP_KEY_TASKMGR`].
/// - All other executables group by lowercased file name without extension.
pub fn get_app_group_key(exe_path: &str, hwnd: isize) -> String {
    if exe_path.is_empty() {
        return format!("hwnd:{}", hwnd);
    }
    let base_name = file_name_without_ext(exe_path).to_lowercase();
    if base_name.is_empty() {
        return format!("hwnd:{}", hwnd);
    }
    if let Some(alias) = canonical_alias(&base_name) {
        return alias.to_string();
    }
    base_name
}

/// Returns `true` if `win` should bind to `pin`.
///
/// Port of `FerrisBar.cs`'s `DoesWindowMatchPin(WinItem w, PinnedItem item)`,
/// including bidirectional alias matching on `target_path`
/// (`ferris-files`↔`explorer`, `ferris-settings`↔`systemsettings`,
/// `ferris-taskmgr`↔`taskmgr`).
pub fn matches_pin(win: &WindowEntry, pin: &PinEntry) -> bool {
    let exe = win.exe_path.as_str();
    let exe_file = file_name(exe);
    let pin_name_lower = pin.name.to_lowercase();

    if !pin.target_path.is_empty()
        && (exe.eq_ignore_ascii_case(&pin.target_path) || are_pin_aliases(exe, &pin.target_path))
    {
        return true;
    }

    if pin_name_lower.contains("explorer")
        && (ends_with_ignore_ascii_case(exe, "explorer.exe")
            || ends_with_ignore_ascii_case(exe, "ferris-files.exe"))
    {
        return true;
    }

    if (pin_name_lower.contains("settings") || pin_name_lower.contains("ustawienia"))
        && (ends_with_ignore_ascii_case(exe, "ferris-settings.exe")
            || ends_with_ignore_ascii_case(exe, "SystemSettings.exe"))
    {
        return true;
    }

    if (pin_name_lower.contains("task") || pin_name_lower.contains("mened"))
        && (ends_with_ignore_ascii_case(exe, "ferris-taskmgr.exe")
            || ends_with_ignore_ascii_case(exe, "taskmgr.exe"))
    {
        return true;
    }

    if !exe_file.is_empty() && pin.name.chars().count() >= 3 {
        let exe_stem_lower = file_name_without_ext(exe_file).to_lowercase();
        if exe_stem_lower.contains(&pin_name_lower) {
            return true;
        }
    }

    false
}

/// Groups windows by [`get_app_group_key`], preserving first-seen group order
/// and input window order within each group.
///
/// Matches `FerrisBar.cs`'s `RefreshApps` unpinned grouping loop.
pub fn group_windows(windows: &[WindowEntry]) -> Vec<WindowGroup> {
    let mut index_by_key: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<WindowGroup> = Vec::new();

    for win in windows {
        let key = get_app_group_key(&win.exe_path, win.hwnd);
        if let Some(&idx) = index_by_key.get(&key) {
            groups[idx].windows.push(win.clone());
        } else {
            let idx = groups.len();
            index_by_key.insert(key.clone(), idx);
            groups.push(WindowGroup {
                key,
                windows: vec![win.clone()],
            });
        }
    }

    groups
}

/// Returns the next window index to activate when clicking a grouped taskbar button.
///
/// Port of `FerrisBar.cs`'s `ActivateOrCycleGroup`:
/// - `len == 0` -> `None`
/// - `Some(active_idx)` with `active_idx < len` -> `Some((active_idx + 1) % len)`
/// - `None` or out-of-bounds `active_idx` -> `Some(0)`
pub fn next_cycle_index(len: usize, active_index: Option<usize>) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match active_index {
        Some(idx) if idx < len => Some((idx + 1) % len),
        _ => Some(0),
    }
}

/// Formats the count badge shown on a grouped taskbar icon.
///
/// Port of `FerrisBar.cs`'s `AddGroupBadge`:
/// - `0` or `1` -> `None`
/// - `2..=9` -> `Some("2")` .. `Some("9")`
/// - `>= 10` -> `Some("9+")`
pub fn group_badge_label(count: usize) -> Option<String> {
    if count <= 1 {
        None
    } else if count > 9 {
        Some("9+".to_string())
    } else {
        Some(count.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_key_aliases_and_case_folding() {
        assert_eq!(
            get_app_group_key(r"C:\Windows\Explorer.EXE", 1),
            GROUP_KEY_EXPLORER
        );
        assert_eq!(
            get_app_group_key(r"C:\Users\u\.config\ferris-bar\ferris-files.exe", 2),
            GROUP_KEY_EXPLORER
        );
        assert_eq!(
            get_app_group_key(r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe", 3),
            GROUP_KEY_SETTINGS
        );
        assert_eq!(
            get_app_group_key(r"C:\Users\u\.config\ferris-bar\FERRIS-SETTINGS.exe", 4),
            GROUP_KEY_SETTINGS
        );
        assert_eq!(
            get_app_group_key(r"C:\Windows\System32\taskmgr.exe", 5),
            GROUP_KEY_TASKMGR
        );
        assert_eq!(
            get_app_group_key(r"C:/ferris-bar/ferris-taskmgr.exe", 6),
            GROUP_KEY_TASKMGR
        );
        assert_eq!(
            get_app_group_key(r"C:\Program Files\App\MyApp.exe", 7),
            "myapp"
        );
        assert_eq!(get_app_group_key("notepad", 8), "notepad");
    }

    #[test]
    fn group_key_hwnd_fallback_for_empty_or_dot_only() {
        assert_eq!(get_app_group_key("", 42), "hwnd:42");
        assert_eq!(get_app_group_key(r"C:\dir\.exe", 99), "hwnd:99");
        assert_eq!(get_app_group_key(r"C:\dir\", 100), "hwnd:100");
        assert_eq!(get_app_group_key("", -5), "hwnd:-5");
    }

    #[test]
    fn canonical_alias_and_bidirectional_pairs() {
        assert_eq!(canonical_alias("ferris-files"), Some(GROUP_KEY_EXPLORER));
        assert_eq!(canonical_alias("EXPLORER"), Some(GROUP_KEY_EXPLORER));
        assert_eq!(canonical_alias("ferris-settings"), Some(GROUP_KEY_SETTINGS));
        assert_eq!(canonical_alias("SystemSettings"), Some(GROUP_KEY_SETTINGS));
        assert_eq!(canonical_alias("ferris-taskmgr"), Some(GROUP_KEY_TASKMGR));
        assert_eq!(canonical_alias("TaskMgr"), Some(GROUP_KEY_TASKMGR));
        assert_eq!(canonical_alias("firefox"), None);

        assert!(are_pin_aliases(
            r"C:\ferris\ferris-files.exe",
            r"C:\Windows\explorer.exe"
        ));
        assert!(are_pin_aliases(
            r"C:\Windows\explorer.exe",
            r"C:\ferris\ferris-files.exe"
        ));
        assert!(are_pin_aliases("ferris-settings.exe", "SystemSettings.exe"));
        assert!(are_pin_aliases("SystemSettings.exe", "ferris-settings.exe"));
        assert!(are_pin_aliases("ferris-taskmgr.exe", "taskmgr.exe"));
        assert!(are_pin_aliases("taskmgr.exe", "ferris-taskmgr.exe"));
        assert!(!are_pin_aliases("ferris-files.exe", "taskmgr.exe"));
        assert!(!are_pin_aliases("code.exe", "code.exe"));
        assert!(!are_pin_aliases("", "explorer.exe"));
    }

    #[test]
    fn matches_pin_target_alias_name_and_substring() {
        let explorer_win = WindowEntry::new(1, r"C:\Windows\explorer.exe", false, false);
        let ferris_files_win =
            WindowEntry::new(2, r"C:\ferris\ferris-files.exe", true, false);
        let settings_win =
            WindowEntry::new(3, r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe", false, false);
        let ferris_settings_win =
            WindowEntry::new(4, r"C:\ferris\ferris-settings.exe", false, false);
        let taskmgr_win = WindowEntry::new(5, r"C:\Windows\System32\taskmgr.exe", false, false);
        let ferris_taskmgr_win =
            WindowEntry::new(6, r"C:\ferris\ferris-taskmgr.exe", false, false);
        let code_win = WindowEntry::new(7, r"C:\Apps\VSCode\Code.exe", false, false);

        // Exact & bidirectional alias match via target_path (even with neutral pin name).
        let files_pin = PinEntry::new("Files", r"C:\ferris\ferris-files.exe");
        assert!(matches_pin(&ferris_files_win, &files_pin));
        assert!(matches_pin(&explorer_win, &files_pin));
        assert!(!matches_pin(&taskmgr_win, &files_pin));

        let explorer_pin = PinEntry::new("Explorer", "");
        assert!(matches_pin(&explorer_win, &explorer_pin));
        assert!(matches_pin(&ferris_files_win, &explorer_pin));

        let settings_pin_pl = PinEntry::new("Ustawienia", "");
        assert!(matches_pin(&settings_win, &settings_pin_pl));
        assert!(matches_pin(&ferris_settings_win, &settings_pin_pl));

        let settings_target_pin = PinEntry::new("Prefs", r"C:\Windows\SystemSettings.exe");
        assert!(matches_pin(&ferris_settings_win, &settings_target_pin));

        let task_pin_pl = PinEntry::new("Menedżer zadań", "");
        assert!(matches_pin(&taskmgr_win, &task_pin_pl));
        assert!(matches_pin(&ferris_taskmgr_win, &task_pin_pl));

        let task_target_pin = PinEntry::new("Monitor", r"C:\ferris\ferris-taskmgr.exe");
        assert!(matches_pin(&taskmgr_win, &task_target_pin));

        // Substring fallback requires name length >= 3.
        assert!(matches_pin(&code_win, &PinEntry::new("code", "")));
        assert!(!matches_pin(&code_win, &PinEntry::new("co", "")));
    }

    #[test]
    fn group_windows_preserves_order_and_merges_aliases() {
        let windows = vec![
            WindowEntry::new(10, r"C:\Windows\explorer.exe", false, false),
            WindowEntry::new(20, r"C:\Apps\Code.exe", false, false),
            WindowEntry::new(30, r"C:\ferris\ferris-files.exe", true, false),
            WindowEntry::new(40, "", false, false),
            WindowEntry::new(50, r"C:\Apps\code.EXE", false, true),
            WindowEntry::new(60, "", false, false),
        ];

        let groups = group_windows(&windows);
        assert_eq!(groups.len(), 4);

        assert_eq!(groups[0].key, GROUP_KEY_EXPLORER);
        assert_eq!(groups[0].windows.len(), 2);
        assert_eq!(groups[0].windows[0].hwnd, 10);
        assert_eq!(groups[0].windows[1].hwnd, 30);
        assert!(groups[0].is_active());
        assert_eq!(groups[0].active_index(), Some(1));
        assert_eq!(groups[0].badge_label().as_deref(), Some("2"));

        assert_eq!(groups[1].key, "code");
        assert_eq!(groups[1].windows.len(), 2);
        assert_eq!(groups[1].windows[0].hwnd, 20);
        assert_eq!(groups[1].windows[1].hwnd, 50);
        assert!(!groups[1].is_active());
        assert_eq!(groups[1].active_index(), None);

        assert_eq!(groups[2].key, "hwnd:40");
        assert_eq!(groups[2].windows.len(), 1);
        assert_eq!(groups[2].badge_label(), None);

        assert_eq!(groups[3].key, "hwnd:60");
        assert_eq!(groups[3].windows.len(), 1);
    }

    #[test]
    fn group_windows_empty_input() {
        assert!(group_windows(&[]).is_empty());
    }

    #[test]
    fn next_cycle_index_wraps_and_handles_edge_cases() {
        assert_eq!(next_cycle_index(0, None), None);
        assert_eq!(next_cycle_index(0, Some(0)), None);
        assert_eq!(next_cycle_index(1, None), Some(0));
        assert_eq!(next_cycle_index(1, Some(0)), Some(0));
        assert_eq!(next_cycle_index(3, None), Some(0));
        assert_eq!(next_cycle_index(3, Some(0)), Some(1));
        assert_eq!(next_cycle_index(3, Some(1)), Some(2));
        assert_eq!(next_cycle_index(3, Some(2)), Some(0));
        assert_eq!(next_cycle_index(3, Some(9)), Some(0));
    }

    #[test]
    fn badge_label_thresholds() {
        assert_eq!(group_badge_label(0), None);
        assert_eq!(group_badge_label(1), None);
        assert_eq!(group_badge_label(2).as_deref(), Some("2"));
        assert_eq!(group_badge_label(9).as_deref(), Some("9"));
        assert_eq!(group_badge_label(10).as_deref(), Some("9+"));
        assert_eq!(group_badge_label(42).as_deref(), Some("9+"));
    }
}
