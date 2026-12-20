//! Collapsible grouping engine for `ferris_files`.
//!
//! Pure `std`, Rust edition 2021, zero external crates. Supports grouping by
//! date, type, size, and first letter with Polish bucket labels, persistent
//! per-mode collapse/expand state, and visible-row flattening for virtualized
//! list rendering.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

/// Win32 FILETIME ticks (100-ns intervals) between 1601-01-01 and 1970-01-01.
pub const FILETIME_UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;
const SECS_PER_DAY: u64 = 86_400;
const TICKS_PER_DAY: u64 = SECS_PER_DAY * 10_000_000;

const KIB: u64 = 1_024;
const MIB: u64 = 1_024 * KIB;
const GIB: u64 = 1_024 * MIB;

/// Grouping mode for the file list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GroupBy {
    #[default]
    None,
    Date,
    Type,
    Size,
    FirstLetter,
}

impl GroupBy {
    /// Returns all supported grouping modes in menu order.
    pub const fn all() -> &'static [GroupBy] {
        &[
            GroupBy::None,
            GroupBy::Date,
            GroupBy::Type,
            GroupBy::Size,
            GroupBy::FirstLetter,
        ]
    }

    /// Returns the Polish display label for this grouping mode.
    pub const fn label_pl(self) -> &'static str {
        match self {
            GroupBy::None => "Brak",
            GroupBy::Date => "Data",
            GroupBy::Type => "Typ",
            GroupBy::Size => "Rozmiar",
            GroupBy::FirstLetter => "Nazwa (A–Z)",
        }
    }

    /// Returns the next grouping mode in cycle order.
    pub const fn next(self) -> Self {
        match self {
            GroupBy::None => GroupBy::Date,
            GroupBy::Date => GroupBy::Type,
            GroupBy::Type => GroupBy::Size,
            GroupBy::Size => GroupBy::FirstLetter,
            GroupBy::FirstLetter => GroupBy::None,
        }
    }

    /// Returns `true` when grouping is enabled (not `GroupBy::None`).
    pub const fn is_active(self) -> bool {
        !matches!(self, GroupBy::None)
    }

    /// Stable key prefix used to namespace collapse state per mode.
    const fn key_prefix(self) -> &'static str {
        match self {
            GroupBy::None => "none:",
            GroupBy::Date => "date:",
            GroupBy::Type => "type:",
            GroupBy::Size => "size:",
            GroupBy::FirstLetter => "letter:",
        }
    }
}

/// Reference date context used when bucketing items by `GroupBy::Date`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupContext {
    /// Current local calendar day as days since Unix epoch (`1970-01-01` -> `0`).
    pub today_days_since_epoch: i64,
}

impl GroupContext {
    /// Creates a context from a day count since Unix epoch.
    pub const fn from_days_since_epoch(days: i64) -> Self {
        Self {
            today_days_since_epoch: days,
        }
    }

    /// Creates a context from Unix seconds (UTC day).
    pub const fn from_unix_secs(secs: u64) -> Self {
        Self {
            today_days_since_epoch: days_from_unix_secs(secs),
        }
    }
}

/// Converts Unix seconds into whole days since `1970-01-01`.
pub const fn days_from_unix_secs(secs: u64) -> i64 {
    (secs / SECS_PER_DAY) as i64
}

/// Converts a Win32 FILETIME value (100-ns ticks since 1601-01-01) into days
/// since Unix epoch (`1970-01-01`). Returns `None` if `ft == 0`.
pub const fn days_from_filetime(ft: u64) -> Option<i64> {
    if ft == 0 {
        return None;
    }
    let delta = ft as i128 - FILETIME_UNIX_EPOCH_TICKS as i128;
    Some(delta.div_euclid(TICKS_PER_DAY as i128) as i64)
}

/// Borrowed descriptor for a file-system entry passed to the grouping engine.
#[derive(Clone, Copy, Debug)]
pub struct GroupItem<'a> {
    pub name: &'a str,
    pub is_dir: bool,
    pub size: u64,
    pub type_label: &'a str,
    pub mtime_days_since_epoch: Option<i64>,
}

/// A single collapsible group bucket produced by the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupBucket {
    /// Stable mode-namespaced key (e.g. `"date:today"`, `"size:small"`).
    pub key: String,
    /// Human-readable Polish header label.
    pub label: String,
    /// Primary sort tier (lower appears first).
    pub sort_rank: u8,
    /// Indices into the input slice, preserving input order within the bucket.
    pub indices: Vec<usize>,
    /// Whether this bucket is currently collapsed.
    pub collapsed: bool,
}

impl GroupBucket {
    /// Number of entries in this bucket.
    pub fn len(&self) -> usize {
        self.indices.len()
    }

    /// Returns `true` if this bucket contains no entries.
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }
}

/// A row in the flattened visible list produced for rendering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VisibleRow {
    Header {
        group_index: usize,
        key: String,
        label: String,
        count: usize,
        collapsed: bool,
    },
    Item {
        item_index: usize,
        group_index: usize,
    },
}

/// Stateful controller managing active grouping mode and collapsed buckets.
#[derive(Clone, Debug, Default)]
pub struct GroupingState {
    mode: GroupBy,
    collapsed: HashSet<String>,
}

impl GroupingState {
    /// Creates a new grouping state with the given mode and all groups expanded.
    pub fn new(mode: GroupBy) -> Self {
        Self {
            mode,
            collapsed: HashSet::new(),
        }
    }

    /// Returns the active grouping mode.
    pub fn mode(&self) -> GroupBy {
        self.mode
    }

    /// Changes the active grouping mode while preserving per-mode collapse state.
    pub fn set_mode(&mut self, mode: GroupBy) {
        self.mode = mode;
    }

    /// Advances to the next grouping mode and returns it.
    pub fn cycle_mode(&mut self) -> GroupBy {
        self.mode = self.mode.next();
        self.mode
    }

    /// Returns `true` if the bucket with `key` is collapsed.
    pub fn is_collapsed(&self, key: &str) -> bool {
        self.collapsed.contains(key)
    }

    /// Toggles the collapsed state of `key` and returns the new state.
    pub fn toggle_group(&mut self, key: &str) -> bool {
        if self.collapsed.contains(key) {
            self.collapsed.remove(key);
            false
        } else {
            self.collapsed.insert(key.to_string());
            true
        }
    }

    /// Explicitly sets whether `key` is collapsed.
    pub fn set_collapsed(&mut self, key: &str, collapsed: bool) {
        if collapsed {
            self.collapsed.insert(key.to_string());
        } else {
            self.collapsed.remove(key);
        }
    }

    /// Expands all groups belonging to the active mode.
    pub fn expand_all(&mut self) {
        let prefix = self.mode.key_prefix();
        self.collapsed.retain(|k| !k.starts_with(prefix));
    }

    /// Collapses every bucket in `groups`.
    pub fn collapse_all(&mut self, groups: &[GroupBucket]) {
        for g in groups {
            self.collapsed.insert(g.key.clone());
        }
    }

    /// Groups `items` according to the active mode and applies collapsed flags.
    pub fn build_groups(&self, items: &[GroupItem<'_>], ctx: GroupContext) -> Vec<GroupBucket> {
        let mut groups = group_items(items, self.mode, ctx);
        for g in &mut groups {
            g.collapsed = self.collapsed.contains(&g.key);
        }
        groups
    }

    /// Builds groups and flattens them into visible rows for rendering.
    pub fn flatten_visible(&self, items: &[GroupItem<'_>], ctx: GroupContext) -> Vec<VisibleRow> {
        if !self.mode.is_active() {
            return (0..items.len())
                .map(|i| VisibleRow::Item {
                    item_index: i,
                    group_index: 0,
                })
                .collect();
        }
        let groups = self.build_groups(items, ctx);
        flatten_groups(&groups)
    }
}

/// Statelessly partitions `items` into ordered `GroupBucket`s for `mode`.
///
/// For `GroupBy::None`, returns an empty vector (callers should render items flat).
/// Within each bucket, the relative order from `items` is preserved.
pub fn group_items(
    items: &[GroupItem<'_>],
    mode: GroupBy,
    ctx: GroupContext,
) -> Vec<GroupBucket> {
    if !mode.is_active() || items.is_empty() {
        return Vec::new();
    }

    let mut buckets: Vec<GroupBucket> = Vec::new();
    let mut index_by_key: HashMap<String, usize> = HashMap::new();

    for (item_idx, item) in items.iter().enumerate() {
        let (key, label, sort_rank) = classify_item(item, mode, ctx);
        if let Some(&bucket_idx) = index_by_key.get(&key) {
            buckets[bucket_idx].indices.push(item_idx);
        } else {
            let bucket_idx = buckets.len();
            index_by_key.insert(key.clone(), bucket_idx);
            buckets.push(GroupBucket {
                key,
                label,
                sort_rank,
                indices: vec![item_idx],
                collapsed: false,
            });
        }
    }

    buckets.sort_by(|a, b| {
        a.sort_rank
            .cmp(&b.sort_rank)
            .then_with(|| cmp_case_insensitive(&a.label, &b.label))
            .then_with(|| a.key.cmp(&b.key))
    });

    buckets
}

/// Flattens grouped buckets into visible rows, omitting items inside collapsed buckets.
pub fn flatten_groups(groups: &[GroupBucket]) -> Vec<VisibleRow> {
    let mut rows = Vec::new();
    for (group_index, g) in groups.iter().enumerate() {
        rows.push(VisibleRow::Header {
            group_index,
            key: g.key.clone(),
            label: g.label.clone(),
            count: g.indices.len(),
            collapsed: g.collapsed,
        });
        if !g.collapsed {
            for &item_index in &g.indices {
                rows.push(VisibleRow::Item {
                    item_index,
                    group_index,
                });
            }
        }
    }
    rows
}

fn classify_item(item: &GroupItem<'_>, mode: GroupBy, ctx: GroupContext) -> (String, String, u8) {
    match mode {
        GroupBy::None => ("none:all".to_string(), String::new(), 0),
        GroupBy::Date => classify_date(item.mtime_days_since_epoch, ctx.today_days_since_epoch),
        GroupBy::Type => classify_type(item),
        GroupBy::Size => classify_size(item.is_dir, item.size),
        GroupBy::FirstLetter => classify_first_letter(item.name),
    }
}

fn classify_date(mtime_days: Option<i64>, today_days: i64) -> (String, String, u8) {
    let Some(day) = mtime_days else {
        return ("date:unknown".to_string(), "Nieznana data".to_string(), 7);
    };

    let days_ago = today_days - day;
    if days_ago <= 0 {
        return ("date:today".to_string(), "Dzisiaj".to_string(), 0);
    }
    if days_ago == 1 {
        return ("date:yesterday".to_string(), "Wczoraj".to_string(), 1);
    }

    let today_weekday = weekday_mon0(today_days) as i64;
    let this_week_start = today_days - today_weekday;
    let last_week_start = this_week_start - 7;

    if day >= this_week_start {
        return (
            "date:this_week".to_string(),
            "Wcześniej w tym tygodniu".to_string(),
            2,
        );
    }
    if day >= last_week_start {
        return (
            "date:last_week".to_string(),
            "W zeszłym tygodniu".to_string(),
            3,
        );
    }

    let (ty, tm, _) = days_to_ymd(today_days);
    let (dy, dm, _) = days_to_ymd(day);

    if dy == ty && dm == tm {
        return (
            "date:this_month".to_string(),
            "Wcześniej w tym miesiącu".to_string(),
            4,
        );
    }
    if dy == ty {
        return (
            "date:this_year".to_string(),
            "Wcześniej w tym roku".to_string(),
            5,
        );
    }

    ("date:older".to_string(), "Dawniej".to_string(), 6)
}

fn classify_type(item: &GroupItem<'_>) -> (String, String, u8) {
    if item.is_dir {
        return ("type:folder".to_string(), "Foldery".to_string(), 0);
    }

    let trimmed = item.type_label.trim();
    let label = if !trimmed.is_empty() {
        trimmed.to_string()
    } else if let Some(ext) = file_extension(item.name) {
        format!("Plik {}", ext.to_ascii_uppercase())
    } else {
        "Plik".to_string()
    };

    let key = format!("type:{}", label.to_lowercase());
    (key, label, 1)
}

fn classify_size(is_dir: bool, size: u64) -> (String, String, u8) {
    if is_dir {
        return ("size:folder".to_string(), "Foldery".to_string(), 0);
    }
    if size == 0 {
        return ("size:empty".to_string(), "Pusty (0 B)".to_string(), 1);
    }
    if size <= 16 * KIB {
        return (
            "size:tiny".to_string(),
            "Bardzo mały (0–16 KB)".to_string(),
            2,
        );
    }
    if size <= MIB {
        return ("size:small".to_string(), "Mały (16 KB–1 MB)".to_string(), 3);
    }
    if size <= 128 * MIB {
        return (
            "size:medium".to_string(),
            "Średni (1–128 MB)".to_string(),
            4,
        );
    }
    if size <= GIB {
        return ("size:large".to_string(), "Duży (128 MB–1 GB)".to_string(), 5);
    }
    if size <= 4 * GIB {
        return (
            "size:very_large".to_string(),
            "Bardzo duży (1–4 GB)".to_string(),
            6,
        );
    }
    ("size:huge".to_string(), "Ogromny (> 4 GB)".to_string(), 7)
}

fn classify_first_letter(name: &str) -> (String, String, u8) {
    let trimmed = name.trim_start();
    let Some(ch) = trimmed.chars().next() else {
        return ("letter:#".to_string(), "#".to_string(), 2);
    };

    if ch.is_ascii_digit() {
        return ("letter:0-9".to_string(), "0–9".to_string(), 0);
    }
    if ch.is_alphabetic() {
        let upper: String = ch.to_uppercase().collect();
        let key = format!("letter:{upper}");
        return (key, upper, 1);
    }
    ("letter:#".to_string(), "#".to_string(), 2)
}

fn file_extension(name: &str) -> Option<&str> {
    let dot = name.rfind('.')?;
    if dot == 0 || dot + 1 >= name.len() {
        return None;
    }
    Some(&name[dot + 1..])
}

fn cmp_case_insensitive(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().flat_map(|c| c.to_lowercase());
    let mut bi = b.chars().flat_map(|c| c.to_lowercase());
    loop {
        match (ai.next(), bi.next()) {
            (Some(ac), Some(bc)) => {
                let ord = ac.cmp(&bc);
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (None, None) => return Ordering::Equal,
        }
    }
}

/// Weekday index with Monday = `0` .. Sunday = `6`.
fn weekday_mon0(days_since_epoch: i64) -> u8 {
    // 1970-01-01 (day 0) was a Thursday (index 3 in Mon=0..Sun=6).
    (days_since_epoch + 3).rem_euclid(7) as u8
}

/// Converts days since Unix epoch (`1970-01-01` -> `0`) to `(year, month, day)`.
///
/// Uses Howard Hinnant's civil-from-days algorithm for exact proleptic Gregorian dates.
fn days_to_ymd(days: i64) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + i64::from(m <= 2);
    (year as i32, m as u8, d as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ymd_to_days(year: i32, month: u8, day: u8) -> i64 {
        let y = year as i64 - i64::from(month <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = month as i64;
        let d = day as i64;
        let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    fn item<'a>(
        name: &'a str,
        is_dir: bool,
        size: u64,
        type_label: &'a str,
        mtime: Option<i64>,
    ) -> GroupItem<'a> {
        GroupItem {
            name,
            is_dir,
            size,
            type_label,
            mtime_days_since_epoch: mtime,
        }
    }

    #[test]
    fn group_by_mode_metadata_and_cycle() {
        assert_eq!(GroupBy::default(), GroupBy::None);
        assert!(!GroupBy::None.is_active());
        assert_eq!(GroupBy::None.label_pl(), "Brak");
        assert_eq!(GroupBy::Date.label_pl(), "Data");
        assert_eq!(GroupBy::Type.label_pl(), "Typ");
        assert_eq!(GroupBy::Size.label_pl(), "Rozmiar");
        assert_eq!(GroupBy::FirstLetter.label_pl(), "Nazwa (A–Z)");

        let mut m = GroupBy::None;
        for expected in [
            GroupBy::Date,
            GroupBy::Type,
            GroupBy::Size,
            GroupBy::FirstLetter,
            GroupBy::None,
        ] {
            m = m.next();
            assert_eq!(m, expected);
        }
    }

    #[test]
    fn group_none_flattens_without_headers() {
        let state = GroupingState::new(GroupBy::None);
        let ctx = GroupContext::from_days_since_epoch(20_000);
        let items = [
            item("a.txt", false, 10, "Dokument tekstowy", Some(20_000)),
            item("b.txt", false, 20, "Dokument tekstowy", Some(19_999)),
        ];

        assert!(state.build_groups(&items, ctx).is_empty());
        let rows = state.flatten_visible(&items, ctx);
        assert_eq!(
            rows,
            vec![
                VisibleRow::Item {
                    item_index: 0,
                    group_index: 0
                },
                VisibleRow::Item {
                    item_index: 1,
                    group_index: 0
                },
            ]
        );
    }

    #[test]
    fn group_by_date_polish_buckets_and_order() {
        // 2026-12-19 is a Saturday (weekday_mon0 = 5).
        let today = ymd_to_days(2026, 12, 19);
        assert_eq!(weekday_mon0(today), 5);
        let ctx = GroupContext::from_days_since_epoch(today);

        let items = [
            item("unknown.bin", false, 1, "", None),
            item("old_2025.zip", false, 1, "", Some(ymd_to_days(2025, 6, 1))),
            item(
                "earlier_year.pdf",
                false,
                1,
                "",
                Some(ymd_to_days(2026, 5, 10)),
            ),
            item(
                "earlier_month.txt",
                false,
                1,
                "",
                Some(ymd_to_days(2026, 12, 2)),
            ),
            item("last_week.doc", false, 1, "", Some(ymd_to_days(2026, 12, 11))),
            item("this_week.rs", false, 1, "", Some(ymd_to_days(2026, 12, 15))),
            item("yesterday.log", false, 1, "", Some(today - 1)),
            item("today.md", false, 1, "", Some(today)),
            item("future.md", false, 1, "", Some(today + 2)),
        ];

        let groups = group_items(&items, GroupBy::Date, ctx);
        let labels: Vec<&str> = groups.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(
            labels,
            vec![
                "Dzisiaj",
                "Wczoraj",
                "Wcześniej w tym tygodniu",
                "W zeszłym tygodniu",
                "Wcześniej w tym miesiącu",
                "Wcześniej w tym roku",
                "Dawniej",
                "Nieznana data",
            ]
        );
        // "today.md" (7) and "future.md" (8) preserve relative order.
        assert_eq!(groups[0].indices, vec![7, 8]);
    }

    #[test]
    fn group_by_type_folders_first_and_extension_fallback() {
        let ctx = GroupContext::from_days_since_epoch(20_000);
        let items = [
            item("notes.txt", false, 12, "Dokument tekstowy", Some(20_000)),
            item("photo.png", false, 500, "", Some(20_000)),
            item("README", false, 100, "", Some(20_000)),
            item("Docs", true, 0, "Folder", Some(20_000)),
            item("second.png", false, 700, "", Some(20_000)),
            item(".hidden", false, 5, "", Some(20_000)),
        ];

        let groups = group_items(&items, GroupBy::Type, ctx);
        let labels: Vec<&str> = groups.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(
            labels,
            vec!["Foldery", "Dokument tekstowy", "Plik", "Plik PNG"]
        );
        assert_eq!(groups[0].indices, vec![3]);
        assert_eq!(groups[2].indices, vec![2, 5]);
        assert_eq!(groups[3].indices, vec![1, 4]);
    }

    #[test]
    fn group_by_size_all_tiers() {
        let ctx = GroupContext::from_days_since_epoch(20_000);
        let items = [
            item("huge.iso", false, 5 * GIB, "", None),
            item("vlarge.mkv", false, 2 * GIB, "", None),
            item("large.tar", false, 500 * MIB, "", None),
            item("medium.zip", false, 10 * MIB, "", None),
            item("small.png", false, 200 * KIB, "", None),
            item("tiny.txt", false, 16 * KIB, "", None),
            item("empty.txt", false, 0, "", None),
            item("dir", true, 0, "", None),
        ];

        let groups = group_items(&items, GroupBy::Size, ctx);
        let labels: Vec<&str> = groups.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(
            labels,
            vec![
                "Foldery",
                "Pusty (0 B)",
                "Bardzo mały (0–16 KB)",
                "Mały (16 KB–1 MB)",
                "Średni (1–128 MB)",
                "Duży (128 MB–1 GB)",
                "Bardzo duży (1–4 GB)",
                "Ogromny (> 4 GB)",
            ]
        );
    }

    #[test]
    fn group_by_first_letter_digits_unicode_and_symbols() {
        let ctx = GroupContext::from_days_since_epoch(20_000);
        let items = [
            item("_cache", true, 0, "", None),
            item("beta.txt", false, 1, "", None),
            item("2026.log", false, 1, "", None),
            item("Alpha.md", false, 1, "", None),
            item("alpha2.md", false, 1, "", None),
            item("łódź.jpg", false, 1, "", None),
            item("   ", false, 0, "", None),
        ];

        let groups = group_items(&items, GroupBy::FirstLetter, ctx);
        let labels: Vec<&str> = groups.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(labels, vec!["0–9", "A", "B", "Ł", "#"]);
        assert_eq!(groups[1].indices, vec![3, 4]);
        assert_eq!(groups[4].indices, vec![0, 6]);
    }

    #[test]
    fn collapse_expand_and_flatten_visible_rows() {
        let ctx = GroupContext::from_days_since_epoch(20_000);
        let items = [
            item("DirA", true, 0, "", None),
            item("empty.txt", false, 0, "", None),
            item("big.bin", false, 2 * MIB, "", None),
            item("empty2.txt", false, 0, "", None),
        ];

        let mut state = GroupingState::new(GroupBy::Size);
        let initial_rows = state.flatten_visible(&items, ctx);
        // 3 headers + 4 items = 7 rows
        assert_eq!(initial_rows.len(), 7);

        // Collapse "Pusty (0 B)" -> hides 2 items.
        assert!(state.toggle_group("size:empty"));
        assert!(state.is_collapsed("size:empty"));
        let after_collapse = state.flatten_visible(&items, ctx);
        assert_eq!(after_collapse.len(), 5);
        assert_eq!(
            after_collapse[2],
            VisibleRow::Header {
                group_index: 1,
                key: "size:empty".to_string(),
                label: "Pusty (0 B)".to_string(),
                count: 2,
                collapsed: true,
            }
        );

        // Collapse all in Size mode -> only 3 headers remain.
        let groups = state.build_groups(&items, ctx);
        state.collapse_all(&groups);
        assert_eq!(state.flatten_visible(&items, ctx).len(), 3);

        // Switching to Type mode does not inherit collapsed Size buckets.
        state.set_mode(GroupBy::Type);
        let type_groups = state.build_groups(&items, ctx);
        assert!(type_groups.iter().all(|g| !g.collapsed));

        // Expanding all in Type mode does not clear Size mode collapse state.
        state.toggle_group("type:folder");
        state.expand_all();
        assert!(!state.is_collapsed("type:folder"));
        assert!(state.is_collapsed("size:empty"));
    }

    #[test]
    fn filetime_and_unix_conversion_helpers() {
        assert_eq!(days_from_filetime(0), None);
        assert_eq!(days_from_filetime(FILETIME_UNIX_EPOCH_TICKS), Some(0));
        assert_eq!(
            days_from_filetime(FILETIME_UNIX_EPOCH_TICKS + 3 * TICKS_PER_DAY),
            Some(3)
        );
        assert_eq!(
            days_from_filetime(FILETIME_UNIX_EPOCH_TICKS - TICKS_PER_DAY),
            Some(-1)
        );
        assert_eq!(days_from_unix_secs(SECS_PER_DAY * 20_000 + 500), 20_000);
        assert_eq!(days_to_ymd(0), (1970, 1, 1));
    }
}
