//! Taskbar window grouping, pin binding, window cycling, and badge labeling
//! for native Rust FerrisBar.
//!
//! Zero external crates (`std` only, edition 2021).
//! Ports the window grouping/stacking logic from `FerrisBar.cs`
//! (`GetAppGroupKey`, `DoesWindowMatchPin`, `RenderPinned`,
//! `ActivateOrCycleGroup`, `AddGroupBadge`, and `RefreshApps` signature).

use std::collections::{HashMap, HashSet};

/// Canonical group key for Windows Explorer and `ferris-files.exe`.
pub const KEY_EXPLORER: &str = "__explorer__";
/// Canonical group key for Windows Settings and `ferris-settings.exe`.
pub const KEY_SETTINGS: &str = "__settings__";
/// Canonical group key for Task Manager and `ferris-taskmgr.exe`.
pub const KEY_TASKMGR: &str = "__taskmgr__";

/// A single top-level window discovered on the taskbar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskWindow {
    /// Win32 `HWND` encoded as `u64`.
    pub hwnd: u64,
    /// Window title text.
    pub title: String,
    /// Full executable path (may be empty if access denied).
    pub exe_path: String,
    /// Whether this window is currently the foreground window.
    pub is_active: bool,
    /// Whether this window is currently minimized (`IsIconic`).
    pub is_minimized: bool,
}

impl TaskWindow {
    /// Construct a new [`TaskWindow`].
    pub fn new(
        hwnd: u64,
        title: impl Into<String>,
        exe_path: impl Into<String>,
        is_active: bool,
        is_minimized: bool,
    ) -> Self {
        Self {
            hwnd,
            title: title.into(),
            exe_path: exe_path.into(),
            is_active,
            is_minimized,
        }
    }

    /// Lowercased executable file stem (without directory or extension).
    pub fn exe_stem(&self) -> String {
        extract_file_stem(&self.exe_path)
    }
}

/// Lightweight pinned-app descriptor used during grouping so this module
/// remains completely standalone without cross-module dependencies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinSlot {
    /// Display name (typically shortcut name without `.lnk`).
    pub name: String,
    /// Resolved target executable path (may be empty).
    pub target_path: String,
}

impl PinSlot {
    /// Construct a new [`PinSlot`].
    pub fn new(name: impl Into<String>, target_path: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            target_path: target_path.into(),
        }
    }
}

/// A grouped taskbar button representing either a pinned app (possibly with 0
/// running windows) or a group of unpinned running windows sharing a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskGroup {
    /// Canonical grouping key (`__explorer__`, exe stem, or `hwnd:<id>`).
    pub key: String,
    /// Display label for tooltips / accessibility.
    pub label: String,
    /// Index into the input `pins` slice if this group represents a pin.
    pub pin_index: Option<usize>,
    /// Ordered windows belonging to this group.
    pub windows: Vec<TaskWindow>,
}

impl TaskGroup {
    /// Returns `true` if this group is bound to a pinned taskbar slot.
    pub fn is_pinned(&self) -> bool {
        self.pin_index.is_some()
    }

    /// Returns `true` if at least one window is currently open in this group.
    pub fn is_running(&self) -> bool {
        !self.windows.is_empty()
    }

    /// Returns `true` if any window in this group is the foreground window.
    pub fn is_active(&self) -> bool {
        self.windows.iter().any(|w| w.is_active)
    }

    /// Number of windows currently in this group.
    pub fn window_count(&self) -> usize {
        self.windows.len()
    }

    /// Returns the active window in the group, or the first window if none is active.
    pub fn primary_window(&self) -> Option<&TaskWindow> {
        self.windows
            .iter()
            .find(|w| w.is_active)
            .or_else(|| self.windows.first())
    }

    /// Returns the primary `HWND` for preview/context-menu targeting.
    pub fn primary_hwnd(&self) -> Option<u64> {
        self.primary_window().map(|w| w.hwnd)
    }

    /// Returns the count badge label (`"2"`..`"9"` or `"9+"`), or `None` if `<= 1`.
    pub fn badge_label(&self) -> Option<String> {
        badge_label(self.windows.len())
    }

    /// Returns the next `HWND` to activate when clicking a stacked group.
    pub fn cycle_next_hwnd(&self) -> Option<u64> {
        cycle_next_hwnd(&self.windows)
    }
}

/// Action to perform when the user left-clicks a taskbar group button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickAction {
    /// Nothing to do (unpinned empty group).
    None,
    /// Launch the pinned app at the given pin index.
    LaunchPin(usize),
    /// Minimize the single currently active, non-minimized window.
    Minimize(u64),
    /// Restore a minimized window and bring it to the foreground.
    RestoreAndActivate(u64),
    /// Bring an already-restored window to the foreground.
    Activate(u64),
}

/// Extract the lowercased file stem (filename without directory or extension)
/// supporting both Windows (`\`) and POSIX (`/`) path separators.
fn extract_file_stem(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let file = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
    let stem = match file.rfind('.') {
        Some(idx) if idx > 0 => &file[..idx],
        _ => file,
    };
    stem.to_ascii_lowercase()
}

/// Normalize path separators and ASCII case for target path comparison.
fn normalize_path(path: &str) -> String {
    path.trim().replace('/', "\\").to_ascii_lowercase()
}

/// Map a lowercased exe stem to its canonical FerrisShell alias if any.
fn canonical_alias(stem: &str) -> Option<&'static str> {
    match stem {
        "ferris-files" | "explorer" => Some(KEY_EXPLORER),
        "ferris-settings" | "systemsettings" => Some(KEY_SETTINGS),
        "ferris-taskmgr" | "taskmgr" => Some(KEY_TASKMGR),
        _ => None,
    }
}

/// Compute the canonical taskbar grouping key for a window.
///
/// Mirrors `GetAppGroupKey` in `FerrisBar.cs`:
/// - `ferris-files` / `explorer` -> `"__explorer__"`
/// - `ferris-settings` / `systemsettings` -> `"__settings__"`
/// - `ferris-taskmgr` / `taskmgr` -> `"__taskmgr__"`
/// - empty path / stem -> `"hwnd:<hwnd>"`
/// - otherwise -> lowercased executable stem
pub fn canonical_group_key(exe_path: &str, hwnd: u64) -> String {
    let stem = extract_file_stem(exe_path);
    if stem.is_empty() {
        return format!("hwnd:{hwnd}");
    }
    if let Some(alias) = canonical_alias(&stem) {
        return alias.to_string();
    }
    stem
}

/// Format the taskbar stack count badge label.
///
/// - `0` or `1` -> `None` (no badge shown)
/// - `2..=9` -> `Some("2")` .. `Some("9")`
/// - `10+` -> `Some("9+")`
pub fn badge_label(count: usize) -> Option<String> {
    if count <= 1 {
        None
    } else if count > 9 {
        Some("9+".to_string())
    } else {
        Some(count.to_string())
    }
}

/// Returns `true` if `win` should be grouped under the pinned item described by
/// `pin_name` and `pin_target`.
///
/// Mirrors `DoesWindowMatchPin` in `FerrisBar.cs` with canonical alias support.
pub fn does_window_match_pin(win: &TaskWindow, pin_name: &str, pin_target: &str) -> bool {
    let exe_norm = normalize_path(&win.exe_path);
    let target_norm = normalize_path(pin_target);
    let exe_stem = extract_file_stem(&win.exe_path);
    let name_lower = pin_name.trim().to_ascii_lowercase();

    // 1. Exact target executable path match.
    if !exe_norm.is_empty() && !target_norm.is_empty() && exe_norm == target_norm {
        return true;
    }

    // 2. Canonical FerrisShell <-> Windows exe alias match via target path.
    if !exe_stem.is_empty() && !target_norm.is_empty() {
        let target_stem = extract_file_stem(pin_target);
        if let (Some(a), Some(b)) = (canonical_alias(&exe_stem), canonical_alias(&target_stem)) {
            if a == b {
                return true;
            }
        }
    }

    // 3. Name-based alias matching (matches Explorer / Settings / Ustawienia / Task / Menedżer).
    if name_lower.contains("explorer")
        && (exe_stem == "explorer" || exe_stem == "ferris-files")
    {
        return true;
    }
    if (name_lower.contains("settings") || name_lower.contains("ustawienia"))
        && (exe_stem == "ferris-settings" || exe_stem == "systemsettings")
    {
        return true;
    }
    if (name_lower.contains("task") || name_lower.contains("mened"))
        && (exe_stem == "ferris-taskmgr" || exe_stem == "taskmgr")
    {
        return true;
    }

    // 4. Fallback: pin name (len >= 3) is a substring of the executable stem.
    if !exe_stem.is_empty() && name_lower.chars().count() >= 3 && exe_stem.contains(&name_lower) {
        return true;
    }

    false
}

/// Group open windows against pinned taskbar items.
///
/// Order of returned groups:
/// 1. All pins in `pins` order (even if not currently running). Each matching
///    window is bound to the first pin it matches (never duplicated).
/// 2. Remaining unbound windows grouped by [`canonical_group_key`], preserving
///    the order in which each group key was first encountered.
pub fn group_with_pins(pins: &[PinSlot], windows: &[TaskWindow]) -> Vec<TaskGroup> {
    let mut bound: HashSet<u64> = HashSet::new();
    let mut groups: Vec<TaskGroup> = Vec::with_capacity(pins.len() + windows.len());

    for (idx, pin) in pins.iter().enumerate() {
        let mut matched: Vec<TaskWindow> = Vec::new();
        for w in windows {
            if !bound.contains(&w.hwnd) && does_window_match_pin(w, &pin.name, &pin.target_path) {
                bound.insert(w.hwnd);
                matched.push(w.clone());
            }
        }

        let key = if !pin.target_path.trim().is_empty() {
            canonical_group_key(&pin.target_path, idx as u64)
        } else if let Some(first) = matched.first() {
            canonical_group_key(&first.exe_path, first.hwnd)
        } else {
            format!("pin:{idx}:{}", pin.name.trim().to_ascii_lowercase())
        };

        groups.push(TaskGroup {
            key,
            label: pin.name.clone(),
            pin_index: Some(idx),
            windows: matched,
        });
    }

    let mut unpinned_index: HashMap<String, usize> = HashMap::new();
    for w in windows {
        if bound.contains(&w.hwnd) {
            continue;
        }
        let gkey = canonical_group_key(&w.exe_path, w.hwnd);
        if let Some(&pos) = unpinned_index.get(&gkey) {
            groups[pos].windows.push(w.clone());
        } else {
            let label = {
                let stem = w.exe_stem();
                if stem.is_empty() {
                    w.title.clone()
                } else {
                    stem
                }
            };
            let pos = groups.len();
            unpinned_index.insert(gkey.clone(), pos);
            groups.push(TaskGroup {
                key: gkey,
                label,
                pin_index: None,
                windows: vec![w.clone()],
            });
        }
    }

    groups
}

/// Given a group's window list, return the next `HWND` to activate on click.
///
/// Mirrors `ActivateOrCycleGroup` in `FerrisBar.cs`:
/// - empty -> `None`
/// - single window -> `Some(windows[0].hwnd)`
/// - multiple windows -> if one is active at index `i`, returns `(i + 1) % len`;
///   otherwise returns the first window's `HWND`.
pub fn cycle_next_hwnd(windows: &[TaskWindow]) -> Option<u64> {
    if windows.is_empty() {
        return None;
    }
    if windows.len() == 1 {
        return Some(windows[0].hwnd);
    }
    let active_idx = windows.iter().position(|w| w.is_active);
    let next_idx = match active_idx {
        Some(i) => (i + 1) % windows.len(),
        None => 0,
    };
    Some(windows[next_idx].hwnd)
}

/// Determine the action to execute when a user left-clicks a [`TaskGroup`].
pub fn click_action(group: &TaskGroup) -> ClickAction {
    if group.windows.is_empty() {
        return match group.pin_index {
            Some(idx) => ClickAction::LaunchPin(idx),
            None => ClickAction::None,
        };
    }

    if group.windows.len() == 1 {
        let single = &group.windows[0];
        if single.is_active && !single.is_minimized {
            return ClickAction::Minimize(single.hwnd);
        }
        return if single.is_minimized {
            ClickAction::RestoreAndActivate(single.hwnd)
        } else {
            ClickAction::Activate(single.hwnd)
        };
    }

    let next_hwnd = match cycle_next_hwnd(&group.windows) {
        Some(h) => h,
        None => return ClickAction::None,
    };
    let target = group.windows.iter().find(|w| w.hwnd == next_hwnd);
    match target {
        Some(w) if w.is_minimized => ClickAction::RestoreAndActivate(w.hwnd),
        Some(w) => ClickAction::Activate(w.hwnd),
        None => ClickAction::None,
    }
}

/// Compute a compact change-detection signature for a window snapshot.
///
/// Mirrors `RefreshApps` signature building in `FerrisBar.cs`.
pub fn compute_signature(windows: &[TaskWindow]) -> String {
    let mut out = String::with_capacity(windows.len() * 32);
    for w in windows {
        out.push_str(&w.hwnd.to_string());
        out.push(':');
        out.push(if w.is_active { '1' } else { '0' });
        out.push(':');
        out.push(if w.is_minimized { 'm' } else { 'r' });
        out.push(':');
        out.push_str(&w.title);
        out.push('|');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(hwnd: u64, title: &str, exe: &str, active: bool) -> TaskWindow {
        TaskWindow::new(hwnd, title, exe, active, false)
    }

    #[test]
    fn canonical_key_aliases_and_case() {
        assert_eq!(
            canonical_group_key(r"C:\Windows\explorer.exe", 1),
            KEY_EXPLORER
        );
        assert_eq!(
            canonical_group_key(r"C:\Users\v3nn7\.config\ferris-bar\ferris-files.exe", 2),
            KEY_EXPLORER
        );
        assert_eq!(
            canonical_group_key(r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe", 3),
            KEY_SETTINGS
        );
        assert_eq!(
            canonical_group_key(r"C:\Users\v3nn7\.config\ferris-bar\ferris-settings.exe", 4),
            KEY_SETTINGS
        );
        assert_eq!(
            canonical_group_key(r"C:\Windows\System32\Taskmgr.exe", 5),
            KEY_TASKMGR
        );
        assert_eq!(
            canonical_group_key(r"C:\Users\v3nn7\.config\ferris-bar\ferris-taskmgr.exe", 6),
            KEY_TASKMGR
        );
        assert_eq!(
            canonical_group_key(r"C:\Program Files\Firefox\FIREFOX.EXE", 7),
            "firefox"
        );
        assert_eq!(canonical_group_key("/opt/apps/code.exe", 8), "code");
        assert_eq!(canonical_group_key("", 42), "hwnd:42");
        assert_eq!(canonical_group_key("   ", 99), "hwnd:99");
    }

    #[test]
    fn badge_labels_cover_bounds() {
        assert_eq!(badge_label(0), None);
        assert_eq!(badge_label(1), None);
        assert_eq!(badge_label(2).as_deref(), Some("2"));
        assert_eq!(badge_label(5).as_deref(), Some("5"));
        assert_eq!(badge_label(9).as_deref(), Some("9"));
        assert_eq!(badge_label(10).as_deref(), Some("9+"));
        assert_eq!(badge_label(42).as_deref(), Some("9+"));
    }

    #[test]
    fn group_with_pins_binds_aliases_and_keeps_order() {
        let pins = vec![
            PinSlot::new("File Explorer", r"C:\Windows\explorer.exe"),
            PinSlot::new("Settings", r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe"),
            PinSlot::new("Notepad", r"C:\Windows\System32\notepad.exe"),
        ];
        let windows = vec![
            win(10, "Downloads", r"C:\Users\v3nn7\.config\ferris-bar\ferris-files.exe", false),
            win(11, "Tab 1 - Firefox", r"C:\Program Files\Mozilla Firefox\firefox.exe", false),
            win(12, "Documents", r"C:\Windows\explorer.exe", true),
            win(13, "Tab 2 - Firefox", r"C:\Program Files\Mozilla Firefox\firefox.exe", false),
            win(14, "Ustawienia", r"C:\Users\v3nn7\.config\ferris-bar\ferris-settings.exe", false),
            win(15, "Discord", r"C:\Users\v3nn7\AppData\Local\Discord\Discord.exe", false),
        ];

        let groups = group_with_pins(&pins, &windows);
        assert_eq!(groups.len(), 5);

        // Pin 0: Explorer + ferris-files stacked together.
        assert_eq!(groups[0].key, KEY_EXPLORER);
        assert_eq!(groups[0].pin_index, Some(0));
        assert_eq!(groups[0].window_count(), 2);
        assert!(groups[0].is_active());
        assert_eq!(groups[0].primary_hwnd(), Some(12));
        assert_eq!(groups[0].badge_label().as_deref(), Some("2"));

        // Pin 1: Settings matched ferris-settings.
        assert_eq!(groups[1].key, KEY_SETTINGS);
        assert_eq!(groups[1].window_count(), 1);
        assert!(!groups[1].is_active());
        assert_eq!(groups[1].badge_label(), None);

        // Pin 2: Notepad not running, kept as empty pin slot.
        assert_eq!(groups[2].pin_index, Some(2));
        assert!(!groups[2].is_running());
        assert_eq!(groups[2].primary_hwnd(), None);
        assert_eq!(groups[2].badge_label(), None);

        // Unpinned groups preserve first-seen order: firefox, then discord.
        assert_eq!(groups[3].key, "firefox");
        assert_eq!(groups[3].pin_index, None);
        assert_eq!(groups[3].window_count(), 2);
        assert_eq!(groups[3].badge_label().as_deref(), Some("2"));

        assert_eq!(groups[4].key, "discord");
        assert_eq!(groups[4].window_count(), 1);
    }

    #[test]
    fn duplicate_pin_does_not_steal_bound_windows() {
        let pins = vec![
            PinSlot::new("Explorer", r"C:\Windows\explorer.exe"),
            PinSlot::new("Files", r"C:\Users\v3nn7\.config\ferris-bar\ferris-files.exe"),
        ];
        let windows = vec![win(1, "Home", r"C:\Windows\explorer.exe", false)];
        let groups = group_with_pins(&pins, &windows);
        assert_eq!(groups[0].window_count(), 1);
        assert_eq!(groups[1].window_count(), 0);
    }

    #[test]
    fn does_window_match_pin_polish_and_short_names() {
        let settings_win = win(
            1,
            "Ustawienia",
            r"C:\Users\v3nn7\.config\ferris-bar\ferris-settings.exe",
            false,
        );
        assert!(does_window_match_pin(&settings_win, "Ustawienia", ""));
        assert!(does_window_match_pin(&settings_win, "Settings", ""));

        let task_win = win(
            2,
            "Menedżer zadań",
            r"C:\Users\v3nn7\.config\ferris-bar\ferris-taskmgr.exe",
            false,
        );
        assert!(does_window_match_pin(&task_win, "Menedżer zadań", ""));
        assert!(does_window_match_pin(&task_win, "Task Manager", ""));

        // Short pin name (< 3 chars) must not match arbitrary substrings.
        let code_win = win(3, "editor", r"C:\Apps\vscode.exe", false);
        assert!(!does_window_match_pin(&code_win, "co", ""));
        assert!(does_window_match_pin(&code_win, "code", ""));
    }

    #[test]
    fn cycle_next_hwnd_wraps_around() {
        assert_eq!(cycle_next_hwnd(&[]), None);

        let single = vec![win(100, "Solo", "app.exe", true)];
        assert_eq!(cycle_next_hwnd(&single), Some(100));

        let none_active = vec![
            win(1, "A", "app.exe", false),
            win(2, "B", "app.exe", false),
            win(3, "C", "app.exe", false),
        ];
        assert_eq!(cycle_next_hwnd(&none_active), Some(1));

        let first_active = vec![
            win(1, "A", "app.exe", true),
            win(2, "B", "app.exe", false),
            win(3, "C", "app.exe", false),
        ];
        assert_eq!(cycle_next_hwnd(&first_active), Some(2));

        let last_active = vec![
            win(1, "A", "app.exe", false),
            win(2, "B", "app.exe", false),
            win(3, "C", "app.exe", true),
        ];
        assert_eq!(cycle_next_hwnd(&last_active), Some(1));
    }

    #[test]
    fn click_action_covers_launch_minimize_restore_and_cycle() {
        let empty_pin = TaskGroup {
            key: "notepad".into(),
            label: "Notepad".into(),
            pin_index: Some(3),
            windows: vec![],
        };
        assert_eq!(click_action(&empty_pin), ClickAction::LaunchPin(3));

        let empty_unpinned = TaskGroup {
            key: "ghost".into(),
            label: "Ghost".into(),
            pin_index: None,
            windows: vec![],
        };
        assert_eq!(click_action(&empty_unpinned), ClickAction::None);

        let active_single = TaskGroup {
            key: "a".into(),
            label: "A".into(),
            pin_index: None,
            windows: vec![TaskWindow::new(10, "A", "a.exe", true, false)],
        };
        assert_eq!(click_action(&active_single), ClickAction::Minimize(10));

        let min_single = TaskGroup {
            key: "a".into(),
            label: "A".into(),
            pin_index: None,
            windows: vec![TaskWindow::new(10, "A", "a.exe", false, true)],
        };
        assert_eq!(
            click_action(&min_single),
            ClickAction::RestoreAndActivate(10)
        );

        let stacked = TaskGroup {
            key: "a".into(),
            label: "A".into(),
            pin_index: None,
            windows: vec![
                TaskWindow::new(10, "A1", "a.exe", true, false),
                TaskWindow::new(20, "A2", "a.exe", false, true),
            ],
        };
        assert_eq!(click_action(&stacked), ClickAction::RestoreAndActivate(20));
    }

    #[test]
    fn unpinned_windows_without_exe_path_do_not_collide() {
        let windows = vec![
            win(101, "Unknown A", "", false),
            win(102, "Unknown B", "", false),
        ];
        let groups = group_with_pins(&[], &windows);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].key, "hwnd:101");
        assert_eq!(groups[1].key, "hwnd:102");
    }

    #[test]
    fn compute_signature_detects_state_changes() {
        let a = vec![TaskWindow::new(1, "Title", "a.exe", false, false)];
        let b = vec![TaskWindow::new(1, "Title", "a.exe", true, false)];
        let c = vec![TaskWindow::new(1, "Title", "a.exe", false, true)];
        let d = vec![TaskWindow::new(1, "Other", "a.exe", false, false)];
        let sig_a = compute_signature(&a);
        assert_ne!(sig_a, compute_signature(&b));
        assert_ne!(sig_a, compute_signature(&c));
        assert_ne!(sig_a, compute_signature(&d));
    }
}
