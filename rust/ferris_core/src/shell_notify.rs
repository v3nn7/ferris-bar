//! Notification queue, Do Not Disturb (DND) mode, and Win32 shell hook event
//! constants ported from `FerrisShellNotify.cs`.
//!
//! Zero external crates (`std` only, Rust edition 2021).

/// Default maximum number of notifications retained in a [`NotifCenter`].
pub const DEFAULT_MAX_CAP: usize = 64;

// ---- Win32 HSHELL_* codes (from FerrisShellNotify.cs) ----

pub const HSHELL_WINDOWCREATED: i32 = 1;
pub const HSHELL_WINDOWDESTROYED: i32 = 2;
pub const HSHELL_ACTIVATESHELLWINDOW: i32 = 3;
pub const HSHELL_WINDOWACTIVATED: i32 = 4;
pub const HSHELL_GETMINRECT: i32 = 5;
pub const HSHELL_REDRAW: i32 = 6;
pub const HSHELL_TASKMAN: i32 = 7;
pub const HSHELL_LANGUAGE: i32 = 8;
pub const HSHELL_SYSMENU: i32 = 9;
pub const HSHELL_ENDTASK: i32 = 10;
pub const HSHELL_ACCESSIBILITYSTATE: i32 = 11;
pub const HSHELL_APPCOMMAND: i32 = 12;
pub const HSHELL_WINDOWREPLACED: i32 = 13;
pub const HSHELL_WINDOWREPLACING: i32 = 14;
pub const HSHELL_MONITORCHANGED: i32 = 16;
pub const HSHELL_HIGHBIT: i32 = 0x8000;
pub const HSHELL_FLASH: i32 = HSHELL_REDRAW | HSHELL_HIGHBIT;
pub const HSHELL_RUDEAPPACTIVATED: i32 = HSHELL_WINDOWACTIVATED | HSHELL_HIGHBIT;

/// Returns a static diagnostic name for a known `HSHELL_*` code, or `"UNKNOWN"`.
pub fn shell_hook_name(code: i32) -> &'static str {
    match code {
        HSHELL_WINDOWCREATED => "WINDOWCREATED",
        HSHELL_WINDOWDESTROYED => "WINDOWDESTROYED",
        HSHELL_ACTIVATESHELLWINDOW => "ACTIVATESHELLWINDOW",
        HSHELL_WINDOWACTIVATED => "WINDOWACTIVATED",
        HSHELL_GETMINRECT => "GETMINRECT",
        HSHELL_REDRAW => "REDRAW",
        HSHELL_TASKMAN => "TASKMAN",
        HSHELL_LANGUAGE => "LANGUAGE",
        HSHELL_SYSMENU => "SYSMENU",
        HSHELL_ENDTASK => "ENDTASK",
        HSHELL_ACCESSIBILITYSTATE => "ACCESSIBILITYSTATE",
        HSHELL_APPCOMMAND => "APPCOMMAND",
        HSHELL_WINDOWREPLACED => "WINDOWREPLACED",
        HSHELL_WINDOWREPLACING => "WINDOWREPLACING",
        HSHELL_MONITORCHANGED => "MONITORCHANGED",
        HSHELL_FLASH => "FLASH",
        HSHELL_RUDEAPPACTIVATED => "RUDEAPPACTIVATED",
        _ => "UNKNOWN",
    }
}

/// Payload of a `WM_SHELLHOOK` event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellHookEvent {
    pub code: i32,
    pub hwnd: usize,
}

impl ShellHookEvent {
    pub const fn new(code: i32, hwnd: usize) -> Self {
        Self { code, hwnd }
    }

    pub const fn is_created(self) -> bool {
        self.code == HSHELL_WINDOWCREATED
    }

    pub const fn is_destroyed(self) -> bool {
        self.code == HSHELL_WINDOWDESTROYED
    }

    pub const fn is_activated(self) -> bool {
        self.code == HSHELL_WINDOWACTIVATED || self.code == HSHELL_RUDEAPPACTIVATED
    }

    pub const fn is_redraw(self) -> bool {
        self.code == HSHELL_REDRAW
    }

    pub const fn is_flash(self) -> bool {
        self.code == HSHELL_FLASH
    }

    pub fn name(self) -> &'static str {
        shell_hook_name(self.code)
    }
}

/// Severity level for a [`Notification`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum NotifSeverity {
    #[default]
    Info,
    Warning,
    Error,
    Critical,
}

impl NotifSeverity {
    /// Returns the lowercase label for this severity level.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
            Self::Critical => "critical",
        }
    }

    /// Default time-to-live in milliseconds (`0` means persistent).
    pub const fn default_ttl_ms(self) -> u64 {
        match self {
            Self::Info => 4_000,
            Self::Warning => 6_000,
            Self::Error => 8_000,
            Self::Critical => 0,
        }
    }
}

/// A single queued notification entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub id: u64,
    pub title: String,
    pub body: String,
    pub source: String,
    pub severity: NotifSeverity,
    /// Original TTL in milliseconds (`0` means persistent and never auto-expires).
    pub ttl_ms: u64,
    /// Remaining TTL in milliseconds (ignored when `ttl_ms == 0`).
    pub remaining_ms: u64,
    /// Monotonic center clock timestamp when pushed.
    pub created_ms: u64,
    pub read: bool,
    /// `true` when pushed during Do Not Disturb mode with severity below `Critical`.
    pub suppressed: bool,
}

impl Notification {
    /// Returns `true` if the notification does not auto-expire.
    pub const fn is_persistent(&self) -> bool {
        self.ttl_ms == 0
    }

    /// Returns `true` if a non-persistent notification has run out of time.
    pub const fn is_expired(&self) -> bool {
        self.ttl_ms > 0 && self.remaining_ms == 0
    }
}

/// Bounded notification queue with TTL expiration, unread tracking, and DND mode.
#[derive(Debug, Clone)]
pub struct NotifCenter {
    items: Vec<Notification>,
    max_cap: usize,
    next_id: u64,
    dnd: bool,
    now_ms: u64,
    suppressed_count: u64,
}

impl Default for NotifCenter {
    fn default() -> Self {
        Self::with_default_cap()
    }
}

impl NotifCenter {
    /// Creates a new notification center with the given capacity (clamped to at least `1`).
    pub fn new(max_cap: usize) -> Self {
        Self {
            items: Vec::new(),
            max_cap: max_cap.max(1),
            next_id: 1,
            dnd: false,
            now_ms: 0,
            suppressed_count: 0,
        }
    }

    /// Creates a new notification center using [`DEFAULT_MAX_CAP`].
    pub fn with_default_cap() -> Self {
        Self::new(DEFAULT_MAX_CAP)
    }

    /// Maximum number of notifications retained at once.
    pub const fn max_cap(&self) -> usize {
        self.max_cap
    }

    /// Current number of stored notifications.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if the queue contains no notifications.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns whether Do Not Disturb mode is active.
    pub const fn dnd(&self) -> bool {
        self.dnd
    }

    /// Enables or disables Do Not Disturb mode.
    pub fn set_dnd(&mut self, enabled: bool) {
        self.dnd = enabled;
    }

    /// Toggles Do Not Disturb mode and returns the new state.
    pub fn toggle_dnd(&mut self) -> bool {
        self.dnd = !self.dnd;
        self.dnd
    }

    /// Current monotonic clock value (in milliseconds) advanced by [`Self::tick`].
    pub const fn now_ms(&self) -> u64 {
        self.now_ms
    }

    /// Total number of notifications suppressed while DND was active.
    pub const fn suppressed_count(&self) -> u64 {
        self.suppressed_count
    }

    /// Returns all active notifications in insertion order (oldest first).
    pub fn items(&self) -> &[Notification] {
        &self.items
    }

    /// Looks up a notification by ID.
    pub fn get(&self, id: u64) -> Option<&Notification> {
        self.items.iter().find(|n| n.id == id)
    }

    /// Returns notifications visible as active toasts/popups.
    ///
    /// While DND is enabled, only `Critical` notifications are returned.
    pub fn visible(&self) -> Vec<&Notification> {
        if self.dnd {
            self.items
                .iter()
                .filter(|n| n.severity == NotifSeverity::Critical)
                .collect()
        } else {
            self.items.iter().collect()
        }
    }

    /// Counts unread notifications currently in the queue.
    ///
    /// Suppressed (DND) notifications remain counted so the user sees what arrived
    /// while Do Not Disturb was active.
    pub fn unread_count(&self) -> usize {
        self.items.iter().filter(|n| !n.read).count()
    }

    /// Pushes a notification using the severity's default TTL and an empty source.
    pub fn push(&mut self, title: &str, body: &str, severity: NotifSeverity) -> u64 {
        self.push_full(title, body, "", severity, None)
    }

    /// Pushes a notification with explicit source and optional TTL override (`Some(0)` = persistent).
    ///
    /// When the queue is at `max_cap`, the oldest non-`Critical` notification is evicted first;
    /// if every queued entry is `Critical`, the oldest entry is evicted.
    pub fn push_full(
        &mut self,
        title: &str,
        body: &str,
        source: &str,
        severity: NotifSeverity,
        ttl_ms: Option<u64>,
    ) -> u64 {
        while self.items.len() >= self.max_cap {
            let evict_idx = self
                .items
                .iter()
                .position(|n| n.severity != NotifSeverity::Critical)
                .unwrap_or(0);
            self.items.remove(evict_idx);
        }

        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);

        let ttl = ttl_ms.unwrap_or_else(|| severity.default_ttl_ms());
        let suppressed = self.dnd && severity != NotifSeverity::Critical;
        if suppressed {
            self.suppressed_count = self.suppressed_count.saturating_add(1);
        }

        self.items.push(Notification {
            id,
            title: title.to_string(),
            body: body.to_string(),
            source: source.to_string(),
            severity,
            ttl_ms: ttl,
            remaining_ms: ttl,
            created_ms: self.now_ms,
            read: false,
            suppressed,
        });

        id
    }

    /// Removes the notification with the given ID. Returns `true` if found and removed.
    pub fn dismiss(&mut self, id: u64) -> bool {
        if let Some(idx) = self.items.iter().position(|n| n.id == id) {
            self.items.remove(idx);
            true
        } else {
            false
        }
    }

    /// Marks a notification as read. Returns `true` if found and newly marked read.
    pub fn mark_read(&mut self, id: u64) -> bool {
        if let Some(n) = self.items.iter_mut().find(|n| n.id == id) {
            if !n.read {
                n.read = true;
                return true;
            }
        }
        false
    }

    /// Marks all queued notifications as read and returns how many changed.
    pub fn mark_all_read(&mut self) -> usize {
        let mut count = 0;
        for n in &mut self.items {
            if !n.read {
                n.read = true;
                count += 1;
            }
        }
        count
    }

    /// Clears all notifications from the queue and returns how many were removed.
    pub fn clear(&mut self) -> usize {
        let count = self.items.len();
        self.items.clear();
        count
    }

    /// Removes all notifications marked as read and returns how many were removed.
    pub fn clear_read(&mut self) -> usize {
        let before = self.items.len();
        self.items.retain(|n| !n.read);
        before - self.items.len()
    }

    /// Advances the internal clock by `elapsed_ms`, decrements remaining TTLs on
    /// non-persistent notifications, removes expired entries, and returns their IDs.
    pub fn tick(&mut self, elapsed_ms: u64) -> Vec<u64> {
        self.now_ms = self.now_ms.saturating_add(elapsed_ms);

        let mut expired = Vec::new();
        self.items.retain_mut(|n| {
            if !n.is_persistent() {
                n.remaining_ms = n.remaining_ms.saturating_sub(elapsed_ms);
            }
            if n.is_expired() {
                expired.push(n.id);
                false
            } else {
                true
            }
        });
        expired
    }

    /// Converts actionable [`ShellHookEvent`]s (currently `HSHELL_FLASH`) into notifications.
    pub fn from_shell_hook(&mut self, event: &ShellHookEvent) -> Option<u64> {
        if event.is_flash() {
            let body = format!("Window 0x{:X} requested attention", event.hwnd);
            Some(self.push_full("Window Attention", &body, "shell", NotifSeverity::Warning, None))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_ordering_and_defaults() {
        assert!(NotifSeverity::Info < NotifSeverity::Warning);
        assert!(NotifSeverity::Warning < NotifSeverity::Error);
        assert!(NotifSeverity::Error < NotifSeverity::Critical);
        assert_eq!(NotifSeverity::default(), NotifSeverity::Info);
        assert_eq!(NotifSeverity::Critical.default_ttl_ms(), 0);
        assert_eq!(NotifSeverity::Info.as_str(), "info");
        assert_eq!(NotifSeverity::Warning.as_str(), "warning");
        assert_eq!(NotifSeverity::Error.as_str(), "error");
        assert_eq!(NotifSeverity::Critical.as_str(), "critical");
    }

    #[test]
    fn push_dismiss_and_clear() {
        let mut center = NotifCenter::with_default_cap();
        assert!(center.is_empty());
        assert_eq!(center.unread_count(), 0);

        let id1 = center.push("Hello", "World", NotifSeverity::Info);
        let id2 = center.push_full("Disk", "Low space", "sysmon", NotifSeverity::Error, Some(5_000));
        assert_eq!(id1, 1);
        assert_eq!(id2, 2);
        assert_eq!(center.len(), 2);
        assert_eq!(center.unread_count(), 2);

        let n2 = center.get(id2).unwrap();
        assert_eq!(n2.source, "sysmon");
        assert_eq!(n2.ttl_ms, 5_000);
        assert_eq!(n2.remaining_ms, 5_000);
        assert!(!n2.suppressed);

        assert!(center.dismiss(id1));
        assert!(!center.dismiss(id1));
        assert_eq!(center.len(), 1);
        assert_eq!(center.unread_count(), 1);

        assert_eq!(center.clear(), 1);
        assert!(center.is_empty());
        assert_eq!(center.unread_count(), 0);
    }

    #[test]
    fn tick_expires_only_non_persistent_items() {
        let mut center = NotifCenter::new(8);
        let id_short = center.push_full("Short", "1s", "app", NotifSeverity::Info, Some(1_000));
        let id_long = center.push_full("Long", "5s", "app", NotifSeverity::Warning, Some(5_000));
        let id_crit = center.push("Crit", "Stay", NotifSeverity::Critical);

        let exp = center.tick(600);
        assert!(exp.is_empty());
        assert_eq!(center.now_ms(), 600);
        assert_eq!(center.get(id_short).unwrap().remaining_ms, 400);
        assert!(center.get(id_crit).unwrap().is_persistent());

        let exp = center.tick(500);
        assert_eq!(exp, vec![id_short]);
        assert!(center.get(id_short).is_none());
        assert_eq!(center.get(id_long).unwrap().remaining_ms, 3_900);
        assert!(center.get(id_crit).is_some());

        let exp = center.tick(10_000);
        assert_eq!(exp, vec![id_long]);
        assert_eq!(center.len(), 1);
        assert_eq!(center.items()[0].id, id_crit);
    }

    #[test]
    fn dnd_suppresses_non_critical_toasts_but_keeps_queue_and_unread() {
        let mut center = NotifCenter::new(8);
        assert!(!center.dnd());
        assert!(center.toggle_dnd());
        assert!(center.dnd());

        let id_info = center.push("Info", "Quiet", NotifSeverity::Info);
        let id_err = center.push("Error", "Quiet", NotifSeverity::Error);
        let id_crit = center.push("Critical", "Wake up", NotifSeverity::Critical);

        assert_eq!(center.len(), 3);
        assert_eq!(center.unread_count(), 3);
        assert_eq!(center.suppressed_count(), 2);
        assert!(center.get(id_info).unwrap().suppressed);
        assert!(center.get(id_err).unwrap().suppressed);
        assert!(!center.get(id_crit).unwrap().suppressed);

        let vis: Vec<u64> = center.visible().iter().map(|n| n.id).collect();
        assert_eq!(vis, vec![id_crit]);

        center.set_dnd(false);
        assert_eq!(center.visible().len(), 3);
    }

    #[test]
    fn max_cap_evicts_oldest_non_critical_first() {
        let mut center = NotifCenter::new(3);
        let id_crit = center.push("C1", "Keep", NotifSeverity::Critical);
        let id_i1 = center.push("I1", "Drop", NotifSeverity::Info);
        let id_i2 = center.push("I2", "Stay", NotifSeverity::Info);
        assert_eq!(center.len(), 3);

        let id_i3 = center.push("I3", "New", NotifSeverity::Warning);
        assert_eq!(center.len(), 3);
        assert!(center.get(id_crit).is_some());
        assert!(center.get(id_i1).is_none());
        assert!(center.get(id_i2).is_some());
        assert!(center.get(id_i3).is_some());

        // When all items are Critical, oldest Critical is evicted.
        let mut crit_only = NotifCenter::new(2);
        let c1 = crit_only.push("C1", "", NotifSeverity::Critical);
        let c2 = crit_only.push("C2", "", NotifSeverity::Critical);
        let c3 = crit_only.push("C3", "", NotifSeverity::Critical);
        assert_eq!(crit_only.len(), 2);
        assert!(crit_only.get(c1).is_none());
        assert!(crit_only.get(c2).is_some());
        assert!(crit_only.get(c3).is_some());
    }

    #[test]
    fn mark_read_and_clear_read() {
        let mut center = NotifCenter::new(8);
        let id1 = center.push("A", "1", NotifSeverity::Info);
        let id2 = center.push("B", "2", NotifSeverity::Info);
        let id3 = center.push("C", "3", NotifSeverity::Info);

        assert!(center.mark_read(id1));
        assert!(!center.mark_read(id1));
        assert!(!center.mark_read(999));
        assert_eq!(center.unread_count(), 2);

        assert_eq!(center.clear_read(), 1);
        assert_eq!(center.len(), 2);
        assert!(center.get(id1).is_none());
        assert!(center.get(id2).is_some());
        assert!(center.get(id3).is_some());

        assert_eq!(center.mark_all_read(), 2);
        assert_eq!(center.unread_count(), 0);
        assert_eq!(center.mark_all_read(), 0);
    }

    #[test]
    fn zero_capacity_clamps_to_one() {
        let mut center = NotifCenter::new(0);
        assert_eq!(center.max_cap(), 1);
        let id1 = center.push("First", "", NotifSeverity::Info);
        let id2 = center.push("Second", "", NotifSeverity::Info);
        assert_eq!(center.len(), 1);
        assert!(center.get(id1).is_none());
        assert!(center.get(id2).is_some());
    }

    #[test]
    fn shell_hook_constants_and_flash_bridge() {
        let ev_flash = ShellHookEvent::new(HSHELL_FLASH, 0x1234);
        assert!(ev_flash.is_flash());
        assert!(!ev_flash.is_created());
        assert_eq!(ev_flash.name(), "FLASH");

        let ev_act = ShellHookEvent::new(HSHELL_RUDEAPPACTIVATED, 0x5678);
        assert!(ev_act.is_activated());
        assert_eq!(ev_act.name(), "RUDEAPPACTIVATED");

        assert_eq!(shell_hook_name(HSHELL_WINDOWDESTROYED), "WINDOWDESTROYED");
        assert_eq!(shell_hook_name(0x7FFF), "UNKNOWN");

        let mut center = NotifCenter::new(4);
        assert!(center.from_shell_hook(&ev_act).is_none());
        let id = center.from_shell_hook(&ev_flash).expect("flash should notify");
        let n = center.get(id).unwrap();
        assert_eq!(n.severity, NotifSeverity::Warning);
        assert!(n.body.contains("0x1234"));
    }
}
