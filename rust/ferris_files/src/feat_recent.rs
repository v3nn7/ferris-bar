//! Recent-file and directory tracker with frecency scoring and lossless text
//! serialization (standard library only, edition 2021).

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Default maximum number of entries retained by a [`RecentTracker`].
pub const DEFAULT_MAX_ENTRIES: usize = 128;

/// Default frecency half-life in seconds (7 days).
pub const DEFAULT_HALF_LIFE_SECS: f64 = 7.0 * 24.0 * 60.0 * 60.0;

/// A single tracked path along with visit statistics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentEntry {
    pub path: PathBuf,
    pub visit_count: u64,
    pub last_visit_unix_secs: u64,
}

impl RecentEntry {
    /// Creates a new [`RecentEntry`].
    pub fn new(path: impl Into<PathBuf>, visit_count: u64, last_visit_unix_secs: u64) -> Self {
        Self {
            path: path.into(),
            visit_count,
            last_visit_unix_secs,
        }
    }

    /// Computes the frecency score at `now_unix_secs` using
    /// [`DEFAULT_HALF_LIFE_SECS`].
    pub fn frecency(&self, now_unix_secs: u64) -> f64 {
        self.frecency_with_half_life(now_unix_secs, DEFAULT_HALF_LIFE_SECS)
    }

    /// Computes an exponentially decayed frecency score:
    /// `visit_count * 0.5^(age / half_life_secs)`.
    ///
    /// Timestamps in the future are clamped to an age of `0`. Non-positive or
    /// non-finite half-lives score `visit_count` when age is `0` and `0.0`
    /// otherwise.
    pub fn frecency_with_half_life(&self, now_unix_secs: u64, half_life_secs: f64) -> f64 {
        let age_secs = now_unix_secs.saturating_sub(self.last_visit_unix_secs) as f64;
        if half_life_secs <= 0.0 || !half_life_secs.is_finite() {
            return if age_secs == 0.0 {
                self.visit_count as f64
            } else {
                0.0
            };
        }
        (self.visit_count as f64) * 0.5_f64.powf(age_secs / half_life_secs)
    }
}

/// Tracks recently visited paths and ranks them by frecency.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentTracker {
    entries: Vec<RecentEntry>,
    max_entries: usize,
}

impl Default for RecentTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl RecentTracker {
    /// Creates an empty tracker using [`DEFAULT_MAX_ENTRIES`].
    pub fn new() -> Self {
        Self::with_max_entries(DEFAULT_MAX_ENTRIES)
    }

    /// Creates an empty tracker capped at `max_entries` items.
    ///
    /// A `max_entries` of `0` is clamped to `1`.
    pub fn with_max_entries(max_entries: usize) -> Self {
        Self {
            entries: Vec::new(),
            max_entries: max_entries.max(1),
        }
    }

    /// Returns the number of tracked entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no entries are tracked.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the configured maximum number of entries.
    pub fn max_entries(&self) -> usize {
        self.max_entries
    }

    /// Returns a slice of all tracked entries in internal order.
    pub fn entries(&self) -> &[RecentEntry] {
        &self.entries
    }

    /// Looks up an entry by exact path.
    pub fn get(&self, path: impl AsRef<Path>) -> Option<&RecentEntry> {
        let target = path.as_ref();
        self.entries.iter().find(|e| e.path == target)
    }

    /// Records a visit to `path` at `now_unix_secs`.
    ///
    /// Existing entries increment `visit_count` and retain the later timestamp.
    /// If the tracker exceeds `max_entries`, the lowest-frecency entries at
    /// `now_unix_secs` are evicted.
    pub fn record_visit(&mut self, path: impl Into<PathBuf>, now_unix_secs: u64) {
        let path = path.into();
        if let Some(entry) = self.entries.iter_mut().find(|e| e.path == path) {
            entry.visit_count = entry.visit_count.saturating_add(1);
            entry.last_visit_unix_secs = entry.last_visit_unix_secs.max(now_unix_secs);
            return;
        }

        self.entries.push(RecentEntry::new(path, 1, now_unix_secs));
        self.enforce_cap(now_unix_secs);
    }

    /// Records a visit to `path` using the current system wall-clock time.
    pub fn record_visit_now(&mut self, path: impl Into<PathBuf>) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.record_visit(path, now);
    }

    /// Returns up to `n` entries ordered by highest frecency at `now_unix_secs`
    /// using [`DEFAULT_HALF_LIFE_SECS`].
    pub fn top_n(&self, n: usize, now_unix_secs: u64) -> Vec<&RecentEntry> {
        self.top_n_with_half_life(n, now_unix_secs, DEFAULT_HALF_LIFE_SECS)
    }

    /// Returns up to `n` entries ordered by highest frecency at `now_unix_secs`
    /// using a custom `half_life_secs`.
    pub fn top_n_with_half_life(
        &self,
        n: usize,
        now_unix_secs: u64,
        half_life_secs: f64,
    ) -> Vec<&RecentEntry> {
        if n == 0 || self.entries.is_empty() {
            return Vec::new();
        }
        let mut refs: Vec<&RecentEntry> = self.entries.iter().collect();
        refs.sort_by(|a, b| cmp_desc(a, b, now_unix_secs, half_life_secs));
        refs.truncate(n);
        refs
    }

    /// Removes the entry for `path`, returning it if it was present.
    pub fn remove(&mut self, path: impl AsRef<Path>) -> Option<RecentEntry> {
        let target = path.as_ref();
        let idx = self.entries.iter().position(|e| e.path == target)?;
        Some(self.entries.swap_remove(idx))
    }

    /// Removes all tracked entries.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Serializes all entries to a newline-delimited TSV format:
    /// `<visit_count>\t<last_visit_unix_secs>\t<escaped_path>\n`.
    pub fn serialize(&self) -> String {
        let mut out = String::new();
        for entry in &self.entries {
            out.push_str(&entry.visit_count.to_string());
            out.push('\t');
            out.push_str(&entry.last_visit_unix_secs.to_string());
            out.push('\t');
            push_escaped(&mut out, &entry.path.to_string_lossy());
            out.push('\n');
        }
        out
    }

    /// Parses a tracker from the format produced by [`Self::serialize`] using
    /// [`DEFAULT_MAX_ENTRIES`].
    pub fn parse(input: &str) -> Result<Self, String> {
        Self::parse_with_max_entries(input, DEFAULT_MAX_ENTRIES)
    }

    /// Parses a tracker from the format produced by [`Self::serialize`] with a
    /// custom `max_entries` cap.
    ///
    /// Blank lines and lines starting with `#` are ignored. Duplicate paths are
    /// merged by summing `visit_count` (saturating) and taking the later
    /// timestamp.
    pub fn parse_with_max_entries(input: &str, max_entries: usize) -> Result<Self, String> {
        let mut tracker = Self::with_max_entries(max_entries);
        let mut max_ts = 0u64;

        for (line_idx, raw_line) in input.lines().enumerate() {
            let line = raw_line.trim_end_matches('\r');
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let line_no = line_idx + 1;
            let mut parts = line.splitn(3, '\t');
            let count_str = parts
                .next()
                .ok_or_else(|| format!("line {line_no}: missing visit_count"))?;
            let ts_str = parts
                .next()
                .ok_or_else(|| format!("line {line_no}: missing last_visit_unix_secs"))?;
            let path_escaped = parts
                .next()
                .ok_or_else(|| format!("line {line_no}: missing path"))?;

            let visit_count: u64 = count_str
                .parse()
                .map_err(|e| format!("line {line_no}: invalid visit_count '{count_str}': {e}"))?;
            let last_visit_unix_secs: u64 = ts_str.parse().map_err(|e| {
                format!("line {line_no}: invalid last_visit_unix_secs '{ts_str}': {e}")
            })?;
            let path_str = unescape(path_escaped)
                .map_err(|e| format!("line {line_no}: invalid path escape: {e}"))?;
            if path_str.is_empty() {
                return Err(format!("line {line_no}: path must not be empty"));
            }

            max_ts = max_ts.max(last_visit_unix_secs);
            let path = PathBuf::from(path_str);
            if let Some(existing) = tracker.entries.iter_mut().find(|e| e.path == path) {
                existing.visit_count = existing.visit_count.saturating_add(visit_count);
                existing.last_visit_unix_secs =
                    existing.last_visit_unix_secs.max(last_visit_unix_secs);
            } else {
                tracker.entries.push(RecentEntry::new(
                    path,
                    visit_count,
                    last_visit_unix_secs,
                ));
            }
        }

        tracker.enforce_cap(max_ts);
        Ok(tracker)
    }

    fn enforce_cap(&mut self, now_unix_secs: u64) {
        if self.entries.len() <= self.max_entries {
            return;
        }
        self.entries
            .sort_by(|a, b| cmp_desc(a, b, now_unix_secs, DEFAULT_HALF_LIFE_SECS));
        self.entries.truncate(self.max_entries);
    }
}

fn cmp_desc(a: &RecentEntry, b: &RecentEntry, now_unix_secs: u64, half_life_secs: f64) -> Ordering {
    let sa = a.frecency_with_half_life(now_unix_secs, half_life_secs);
    let sb = b.frecency_with_half_life(now_unix_secs, half_life_secs);
    sb.total_cmp(&sa)
        .then_with(|| b.last_visit_unix_secs.cmp(&a.last_visit_unix_secs))
        .then_with(|| b.visit_count.cmp(&a.visit_count))
        .then_with(|| a.path.cmp(&b.path))
}

fn push_escaped(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
}

fn unescape(s: &str) -> Result<String, String> {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(other) => return Err(format!("unknown escape '\\{other}'")),
            None => return Err("trailing backslash".to_string()),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_tracker_defaults() {
        let tracker = RecentTracker::new();
        assert!(tracker.is_empty());
        assert_eq!(tracker.len(), 0);
        assert_eq!(tracker.max_entries(), DEFAULT_MAX_ENTRIES);
        assert!(tracker.top_n(5, 1_000).is_empty());
        assert!(tracker.get("/missing").is_none());

        let clamped = RecentTracker::with_max_entries(0);
        assert_eq!(clamped.max_entries(), 1);
    }

    #[test]
    fn record_visit_increments_and_keeps_latest_timestamp() {
        let mut tracker = RecentTracker::new();
        tracker.record_visit("/tmp/a.txt", 100);
        tracker.record_visit("/tmp/a.txt", 250);
        tracker.record_visit("/tmp/a.txt", 150);

        let entry = tracker.get("/tmp/a.txt").expect("entry exists");
        assert_eq!(entry.visit_count, 3);
        assert_eq!(entry.last_visit_unix_secs, 250);
        assert_eq!(tracker.len(), 1);
    }

    #[test]
    fn frecency_decays_with_half_life() {
        let entry = RecentEntry::new("/tmp/doc.md", 4, 1_000);
        assert!((entry.frecency_with_half_life(1_000, 100.0) - 4.0).abs() < 1e-9);
        assert!((entry.frecency_with_half_life(1_100, 100.0) - 2.0).abs() < 1e-9);
        assert!((entry.frecency_with_half_life(1_200, 100.0) - 1.0).abs() < 1e-9);
        // Future timestamp clamps age to zero.
        assert!((entry.frecency_with_half_life(500, 100.0) - 4.0).abs() < 1e-9);
        // Non-positive half-life edge cases.
        assert!((entry.frecency_with_half_life(1_000, 0.0) - 4.0).abs() < 1e-9);
        assert!((entry.frecency_with_half_life(1_001, 0.0) - 0.0).abs() < 1e-9);
        assert!((entry.frecency_with_half_life(1_001, f64::NAN) - 0.0).abs() < 1e-9);
    }

    #[test]
    fn top_n_ranks_and_truncates() {
        let mut tracker = RecentTracker::new();
        let day = 86_400;
        let now = 30 * day;

        // Visited once today -> score ~ 1.0
        tracker.record_visit("/recent_once", now);
        // Visited 10 times 30 days ago -> score ~ 10 * 0.5^(30/7) ~= 0.51
        for _ in 0..10 {
            tracker.record_visit("/old_many", now - 30 * day);
        }
        // Visited 4 times today -> score ~ 4.0
        for _ in 0..4 {
            tracker.record_visit("/recent_many", now);
        }

        assert!(tracker.top_n(0, now).is_empty());

        let top2 = tracker.top_n(2, now);
        assert_eq!(top2.len(), 2);
        assert_eq!(top2[0].path, PathBuf::from("/recent_many"));
        assert_eq!(top2[1].path, PathBuf::from("/recent_once"));

        let all = tracker.top_n(10, now);
        assert_eq!(all.len(), 3);
        assert_eq!(all[2].path, PathBuf::from("/old_many"));
    }

    #[test]
    fn top_n_tie_breaks_deterministically() {
        let mut tracker = RecentTracker::new();
        tracker.record_visit("/b", 500);
        tracker.record_visit("/a", 500);

        let top = tracker.top_n(2, 500);
        assert_eq!(top[0].path, PathBuf::from("/a"));
        assert_eq!(top[1].path, PathBuf::from("/b"));
    }

    #[test]
    fn max_entries_evicts_lowest_frecency() {
        let mut tracker = RecentTracker::with_max_entries(2);
        tracker.record_visit("/old", 10);
        tracker.record_visit("/frequent", 100);
        tracker.record_visit("/frequent", 100);
        tracker.record_visit("/new", 200);

        assert_eq!(tracker.len(), 2);
        assert!(tracker.get("/old").is_none());
        assert!(tracker.get("/frequent").is_some());
        assert!(tracker.get("/new").is_some());
    }

    #[test]
    fn remove_and_clear() {
        let mut tracker = RecentTracker::new();
        tracker.record_visit("/one", 1);
        tracker.record_visit("/two", 2);

        let removed = tracker.remove("/one").expect("should remove /one");
        assert_eq!(removed.path, PathBuf::from("/one"));
        assert!(tracker.remove("/one").is_none());
        assert_eq!(tracker.len(), 1);

        tracker.clear();
        assert!(tracker.is_empty());
        assert_eq!(tracker.len(), 0);
    }

    #[test]
    fn serialize_and_parse_round_trip_with_special_chars() {
        let mut tracker = RecentTracker::new();
        tracker.record_visit("C:\\Users\\demo\\file\tname.txt", 1_700_000_000);
        tracker.record_visit("/home/user/line\nbreak\r\nαβγ", 1_700_000_100);
        tracker.record_visit("/home/user/line\nbreak\r\nαβγ", 1_700_000_200);

        let raw = tracker.serialize();
        let parsed = RecentTracker::parse(&raw).expect("parse succeeds");

        assert_eq!(parsed.len(), 2);
        assert_eq!(
            parsed.get("C:\\Users\\demo\\file\tname.txt"),
            tracker.get("C:\\Users\\demo\\file\tname.txt")
        );
        assert_eq!(
            parsed.get("/home/user/line\nbreak\r\nαβγ"),
            tracker.get("/home/user/line\nbreak\r\nαβγ")
        );
    }

    #[test]
    fn parse_ignores_comments_blanks_and_merges_duplicates() {
        let input = "\
# recent entries header

2\t100\t/dup/file
3\t200\t/dup/file
1\t150\t/other
";
        let tracker = RecentTracker::parse(input).expect("parse succeeds");
        assert_eq!(tracker.len(), 2);

        let dup = tracker.get("/dup/file").expect("dup merged");
        assert_eq!(dup.visit_count, 5);
        assert_eq!(dup.last_visit_unix_secs, 200);
    }

    #[test]
    fn parse_with_max_entries_caps_result() {
        let input = "1\t10\t/oldest\n5\t100\t/keep_a\n2\t100\t/keep_b\n";
        let tracker = RecentTracker::parse_with_max_entries(input, 2).expect("parse succeeds");
        assert_eq!(tracker.len(), 2);
        assert!(tracker.get("/oldest").is_none());
        assert!(tracker.get("/keep_a").is_some());
        assert!(tracker.get("/keep_b").is_some());
    }

    #[test]
    fn parse_rejects_malformed_lines() {
        assert!(RecentTracker::parse("only_one_field\n").is_err());
        assert!(RecentTracker::parse("1\t2\n").is_err());
        assert!(RecentTracker::parse("nope\t2\t/a\n").is_err());
        assert!(RecentTracker::parse("1\tnope\t/a\n").is_err());
        assert!(RecentTracker::parse("1\t2\t\n").is_err());
        assert!(RecentTracker::parse("1\t2\t/bad\\x\n").is_err());
        assert!(RecentTracker::parse("1\t2\t/trailing\\\n").is_err());
    }

    #[test]
    fn record_visit_now_populates_entry() {
        let mut tracker = RecentTracker::new();
        tracker.record_visit_now("/now/path");
        let entry = tracker.get("/now/path").expect("entry exists");
        assert_eq!(entry.visit_count, 1);
    }
}
