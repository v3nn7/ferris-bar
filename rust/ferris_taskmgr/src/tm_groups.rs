//! Windows 11 Task Manager style process grouping (`Aplikacje` vs `Procesy w tle`).
//!
//! Zero external crates (`std` only, edition 2021). Groups processes sharing the same
//! executable name (case-insensitive) into expandable rows with summed RAM, summed
//! thread counts, and a representative PID (the highest-RAM member, tie-broken by
//! lowest PID).

use std::collections::{HashMap, HashSet};

/// Input process snapshot used by [`group_processes`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcEntry {
    pub pid: u32,
    pub name: String,
    pub ram_bytes: u64,
    pub threads: u32,
}

impl ProcEntry {
    pub fn new(pid: u32, name: impl Into<String>, ram_bytes: u64, threads: u32) -> Self {
        Self {
            pid,
            name: name.into(),
            ram_bytes,
            threads,
        }
    }
}

/// Flattened display row produced by [`group_processes`] for rendering in the process list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupedRow {
    /// Section divider (`"Aplikacje"` or `"Procesy w tle"`).
    SectionHeader {
        title: String,
        count: usize,
        is_background: bool,
    },
    /// Top-level process row (single process or collapsed/expanded group).
    Group {
        key: String,
        name: String,
        count: usize,
        rep_pid: u32,
        total_ram_bytes: u64,
        total_threads: u32,
        expanded: bool,
        is_background: bool,
    },
    /// Indented child row emitted when a multi-process [`GroupedRow::Group`] is expanded.
    Child {
        group_key: String,
        pid: u32,
        name: String,
        ram_bytes: u64,
        threads: u32,
        is_background: bool,
    },
}

impl GroupedRow {
    /// Returns the display label formatted with Windows 11 style process count when applicable.
    pub fn display_label(&self) -> String {
        match self {
            GroupedRow::SectionHeader { title, count, .. } => format!("{} ({})", title, count),
            GroupedRow::Group { name, count, .. } => format_group_label(name, *count),
            GroupedRow::Child { name, .. } => name.clone(),
        }
    }
}

/// Formats a process group label like `"brave.exe (4)"` when `count > 1`, or `"name"` otherwise.
pub fn format_group_label(name: &str, count: usize) -> String {
    if count > 1 {
        format!("{} ({})", name, count)
    } else {
        name.to_string()
    }
}

/// Known Windows system, service, host, and background helper process names (lowercase).
const BACKGROUND_PROCESSES: &[&str] = &[
    "aggregatorhost.exe",
    "applicationframehost.exe",
    "audiodg.exe",
    "backgroundtaskhost.exe",
    "com.docker.service",
    "compattelrunner.exe",
    "conhost.exe",
    "consent.exe",
    "crashpad_handler.exe",
    "crossdeviceservice.exe",
    "csrss.exe",
    "ctfmon.exe",
    "dashost.exe",
    "dllhost.exe",
    "dockerd.exe",
    "dwm.exe",
    "ferris-desktop.exe",
    "ferris-launcher.exe",
    "ferris-secbar.exe",
    "ferris-watchdog.exe",
    "fontdrvhost.exe",
    "igfxem.exe",
    "igfxtray.exe",
    "lockapp.exe",
    "logonui.exe",
    "lsaiso.exe",
    "lsass.exe",
    "memory compression",
    "msdtc.exe",
    "msedgewebview2.exe",
    "msiexec.exe",
    "msmpeng.exe",
    "musnotification.exe",
    "nissrv.exe",
    "nvcontainer.exe",
    "nvdisplay.container.exe",
    "nvidia share.exe",
    "phoneexperiencehost.exe",
    "registry",
    "regsvr32.exe",
    "rtkauduservice64.exe",
    "rtkngui64.exe",
    "rundll32.exe",
    "runtimebroker.exe",
    "searchapp.exe",
    "searchfilterhost.exe",
    "searchhost.exe",
    "searchindexer.exe",
    "searchprotocolhost.exe",
    "secure system",
    "securityhealthservice.exe",
    "securityhealthsystray.exe",
    "services.exe",
    "shellexperiencehost.exe",
    "shellhost.exe",
    "sihost.exe",
    "smartscreen.exe",
    "smss.exe",
    "spoolsv.exe",
    "sppsvc.exe",
    "startmenuexperiencehost.exe",
    "svchost.exe",
    "system",
    "system idle process",
    "taskhostw.exe",
    "textinputhost.exe",
    "tiworker.exe",
    "trustedinstaller.exe",
    "unsecapp.exe",
    "useroobebroker.exe",
    "usoclient.exe",
    "vmmem",
    "vmmemwsl",
    "webview2.exe",
    "werfault.exe",
    "widgets.exe",
    "widgetservice.exe",
    "wininit.exe",
    "winlogon.exe",
    "wlanext.exe",
    "wmiprvse.exe",
    "wslservice.exe",
    "wuauclt.exe",
    "wudfhost.exe",
];

/// Returns `true` if `name` is classified as a background/system process (`Procesy w tle`),
/// or `false` for user-facing applications (`Aplikacje`).
pub fn is_background_process(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return true;
    }
    BACKGROUND_PROCESSES.binary_search(&lower.as_str()).is_ok()
}

/// Toggles the expanded state of a process group key (case-insensitive).
/// Returns `true` if the group is now expanded, or `false` if it was collapsed.
pub fn toggle_expand(expanded: &mut HashSet<String>, group_key: &str) -> bool {
    let key = group_key.trim().to_ascii_lowercase();
    if expanded.contains(&key) {
        expanded.remove(&key);
        false
    } else {
        expanded.insert(key);
        true
    }
}

struct GroupBucket<'a> {
    key: String,
    members: Vec<&'a ProcEntry>,
    rep: &'a ProcEntry,
    total_ram_bytes: u64,
    total_threads: u32,
    is_background: bool,
}

fn push_section(
    out: &mut Vec<GroupedRow>,
    title: &str,
    is_background: bool,
    mut buckets: Vec<GroupBucket<'_>>,
    expanded: &HashSet<String>,
) {
    if buckets.is_empty() {
        return;
    }

    buckets.sort_by(|a, b| {
        b.total_ram_bytes
            .cmp(&a.total_ram_bytes)
            .then_with(|| a.key.cmp(&b.key))
    });

    out.push(GroupedRow::SectionHeader {
        title: title.to_string(),
        count: buckets.len(),
        is_background,
    });

    for mut bucket in buckets {
        let count = bucket.members.len();
        let is_expanded = count > 1 && expanded.contains(&bucket.key);

        out.push(GroupedRow::Group {
            key: bucket.key.clone(),
            name: bucket.rep.name.clone(),
            count,
            rep_pid: bucket.rep.pid,
            total_ram_bytes: bucket.total_ram_bytes,
            total_threads: bucket.total_threads,
            expanded: is_expanded,
            is_background,
        });

        if is_expanded {
            bucket.members.sort_by(|a, b| {
                b.ram_bytes
                    .cmp(&a.ram_bytes)
                    .then_with(|| a.pid.cmp(&b.pid))
            });
            for member in bucket.members {
                out.push(GroupedRow::Child {
                    group_key: bucket.key.clone(),
                    pid: member.pid,
                    name: member.name.clone(),
                    ram_bytes: member.ram_bytes,
                    threads: member.threads,
                    is_background,
                });
            }
        }
    }
}

/// Groups processes into `Aplikacje` and `Procesy w tle` sections with summed RAM,
/// summed threads, representative PID, and optional expanded child rows.
pub fn group_processes(items: &[ProcEntry], expanded: &HashSet<String>) -> Vec<GroupedRow> {
    let mut by_key: HashMap<String, Vec<&ProcEntry>> = HashMap::new();
    for item in items {
        let key = item.name.trim().to_ascii_lowercase();
        by_key.entry(key).or_default().push(item);
    }

    let mut apps = Vec::new();
    let mut background = Vec::new();

    for (key, members) in by_key {
        let mut total_ram_bytes: u64 = 0;
        let mut total_threads: u32 = 0;
        let mut rep = members[0];

        for &m in &members {
            total_ram_bytes = total_ram_bytes.saturating_add(m.ram_bytes);
            total_threads = total_threads.saturating_add(m.threads);
            if m.ram_bytes > rep.ram_bytes || (m.ram_bytes == rep.ram_bytes && m.pid < rep.pid) {
                rep = m;
            }
        }

        let is_background = is_background_process(&rep.name);
        let bucket = GroupBucket {
            key,
            members,
            rep,
            total_ram_bytes,
            total_threads,
            is_background,
        };

        if bucket.is_background {
            background.push(bucket);
        } else {
            apps.push(bucket);
        }
    }

    let mut out = Vec::with_capacity(apps.len() + background.len() + 2);
    push_section(&mut out, "Aplikacje", false, apps, expanded);
    push_section(&mut out, "Procesy w tle", true, background, expanded);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_list_is_sorted_and_unique() {
        for pair in BACKGROUND_PROCESSES.windows(2) {
            assert!(
                pair[0] < pair[1],
                "BACKGROUND_PROCESSES must be strictly sorted: '{}' >= '{}'",
                pair[0],
                pair[1]
            );
        }
    }

    #[test]
    fn format_group_label_handles_single_and_multi() {
        assert_eq!(format_group_label("notepad.exe", 0), "notepad.exe");
        assert_eq!(format_group_label("notepad.exe", 1), "notepad.exe");
        assert_eq!(format_group_label("brave.exe", 4), "brave.exe (4)");
        assert_eq!(format_group_label("Spotify.exe", 3), "Spotify.exe (3)");
    }

    #[test]
    fn classifies_apps_and_background_processes() {
        assert!(!is_background_process("brave.exe"));
        assert!(!is_background_process("Spotify.exe"));
        assert!(!is_background_process("Discord.exe"));
        assert!(!is_background_process("explorer.exe"));
        assert!(is_background_process("svchost.exe"));
        assert!(is_background_process("SVCHOST.EXE"));
        assert!(is_background_process("dwm.exe"));
        assert!(is_background_process("conhost.exe"));
        assert!(is_background_process("RuntimeBroker.exe"));
        assert!(is_background_process("msedgewebview2.exe"));
        assert!(is_background_process(""));
    }

    #[test]
    fn toggle_expand_is_case_insensitive() {
        let mut expanded = HashSet::new();
        assert!(toggle_expand(&mut expanded, "Brave.exe"));
        assert!(expanded.contains("brave.exe"));
        assert!(!toggle_expand(&mut expanded, "BRAVE.EXE"));
        assert!(!expanded.contains("brave.exe"));
        assert!(toggle_expand(&mut expanded, "brave.exe"));
    }

    #[test]
    fn group_processes_collapses_sums_ram_and_picks_rep_pid() {
        let items = vec![
            ProcEntry::new(100, "brave.exe", 200, 10),
            ProcEntry::new(105, "Brave.exe", 500, 20),
            ProcEntry::new(102, "brave.exe", 500, 15), // ties max RAM, lower PID wins
            ProcEntry::new(200, "Spotify.exe", 300, 8),
            ProcEntry::new(201, "spotify.exe", 150, 4),
            ProcEntry::new(202, "Spotify.exe", 50, 2),
            ProcEntry::new(4, "svchost.exe", 80, 6),
            ProcEntry::new(8, "svchost.exe", 120, 9),
        ];

        let expanded = HashSet::new();
        let rows = group_processes(&items, &expanded);

        assert_eq!(rows.len(), 5);
        assert_eq!(
            rows[0],
            GroupedRow::SectionHeader {
                title: "Aplikacje".to_string(),
                count: 2,
                is_background: false,
            }
        );
        assert_eq!(rows[0].display_label(), "Aplikacje (2)");

        assert_eq!(
            rows[1],
            GroupedRow::Group {
                key: "brave.exe".to_string(),
                name: "brave.exe".to_string(),
                count: 3,
                rep_pid: 102,
                total_ram_bytes: 1200,
                total_threads: 45,
                expanded: false,
                is_background: false,
            }
        );
        assert_eq!(rows[1].display_label(), "brave.exe (3)");

        assert_eq!(
            rows[2],
            GroupedRow::Group {
                key: "spotify.exe".to_string(),
                name: "Spotify.exe".to_string(),
                count: 3,
                rep_pid: 200,
                total_ram_bytes: 500,
                total_threads: 14,
                expanded: false,
                is_background: false,
            }
        );
        assert_eq!(rows[2].display_label(), "Spotify.exe (3)");

        assert_eq!(
            rows[3],
            GroupedRow::SectionHeader {
                title: "Procesy w tle".to_string(),
                count: 1,
                is_background: true,
            }
        );
        assert_eq!(
            rows[4],
            GroupedRow::Group {
                key: "svchost.exe".to_string(),
                name: "svchost.exe".to_string(),
                count: 2,
                rep_pid: 8,
                total_ram_bytes: 200,
                total_threads: 15,
                expanded: false,
                is_background: true,
            }
        );
    }

    #[test]
    fn group_processes_emits_sorted_children_when_expanded() {
        let items = vec![
            ProcEntry::new(10, "brave.exe", 100, 3),
            ProcEntry::new(20, "brave.exe", 400, 9),
            ProcEntry::new(15, "brave.exe", 400, 7),
            ProcEntry::new(30, "notepad.exe", 50, 2),
        ];

        let mut expanded = HashSet::new();
        toggle_expand(&mut expanded, "brave.exe");
        toggle_expand(&mut expanded, "notepad.exe"); // single-process group stays unexpanded

        let rows = group_processes(&items, &expanded);
        assert_eq!(rows.len(), 6);

        assert!(matches!(rows[0], GroupedRow::SectionHeader { count: 2, .. }));
        assert!(matches!(rows[1], GroupedRow::Group { ref key, expanded: true, count: 3, .. } if key == "brave.exe"));
        assert_eq!(
            rows[2],
            GroupedRow::Child {
                group_key: "brave.exe".to_string(),
                pid: 15,
                name: "brave.exe".to_string(),
                ram_bytes: 400,
                threads: 7,
                is_background: false,
            }
        );
        assert_eq!(rows[2].display_label(), "brave.exe");
        assert_eq!(
            rows[3],
            GroupedRow::Child {
                group_key: "brave.exe".to_string(),
                pid: 20,
                name: "brave.exe".to_string(),
                ram_bytes: 400,
                threads: 9,
                is_background: false,
            }
        );
        assert_eq!(
            rows[4],
            GroupedRow::Child {
                group_key: "brave.exe".to_string(),
                pid: 10,
                name: "brave.exe".to_string(),
                ram_bytes: 100,
                threads: 3,
                is_background: false,
            }
        );
        assert!(matches!(rows[5], GroupedRow::Group { ref key, expanded: false, count: 1, .. } if key == "notepad.exe"));
    }

    #[test]
    fn group_processes_empty_input() {
        let rows = group_processes(&[], &HashSet::new());
        assert!(rows.is_empty());
    }

    #[test]
    fn group_processes_saturates_sums() {
        let items = vec![
            ProcEntry::new(1, "big.exe", u64::MAX - 5, u32::MAX - 1),
            ProcEntry::new(2, "big.exe", 100, 10),
        ];
        let rows = group_processes(&items, &HashSet::new());
        assert_eq!(
            rows[1],
            GroupedRow::Group {
                key: "big.exe".to_string(),
                name: "big.exe".to_string(),
                count: 2,
                rep_pid: 1,
                total_ram_bytes: u64::MAX,
                total_threads: u32::MAX,
                expanded: false,
                is_background: false,
            }
        );
    }
}
