//! Directory comparison utilities for `ferris_files`.
//!
//! Pure `std` implementation (edition 2021) supporting signature-based
//! comparison of two directory listings, optional content hashing (FNV-1a),
//! deterministic diff sorting, and summary statistics.

use std::collections::BTreeMap;
use std::fs::{self, DirEntry, File};
use std::io::{self, Read};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Lightweight signature describing a single directory entry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DirEntrySig {
    /// Entry file name (basename, not full path).
    pub name: String,
    /// `true` if this entry is a directory.
    pub is_dir: bool,
    /// File size in bytes (`0` for directories).
    pub size: u64,
    /// Last modification timestamp in milliseconds since UNIX_EPOCH, if known.
    pub modified_ms: Option<u64>,
    /// Optional 64-bit FNV-1a content hash for files.
    pub content_hash: Option<u64>,
}

impl DirEntrySig {
    /// Creates a file signature with name, byte size, and optional modification time.
    pub fn file(name: impl Into<String>, size: u64, modified_ms: Option<u64>) -> Self {
        Self {
            name: name.into(),
            is_dir: false,
            size,
            modified_ms,
            content_hash: None,
        }
    }

    /// Creates a directory signature with the given name.
    pub fn dir(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            is_dir: true,
            size: 0,
            modified_ms: None,
            content_hash: None,
        }
    }

    /// Attaches a content hash to this signature.
    pub fn with_hash(mut self, hash: u64) -> Self {
        self.content_hash = Some(hash);
        self
    }

    /// Attaches a modification timestamp in milliseconds since UNIX_EPOCH.
    pub fn with_modified_ms(mut self, modified_ms: u64) -> Self {
        self.modified_ms = Some(modified_ms);
        self
    }

    /// Builds a signature from a filesystem [`DirEntry`].
    ///
    /// When `hash_file` is `true` and the entry is a regular file, reads the file
    /// and computes a 64-bit FNV-1a hash.
    pub fn from_fs_entry(entry: &DirEntry, hash_file: bool) -> io::Result<Self> {
        let name = entry.file_name().to_string_lossy().into_owned();
        let meta = entry.metadata()?;
        let is_dir = meta.is_dir();
        let size = if is_dir { 0 } else { meta.len() };
        let modified_ms = meta.modified().ok().and_then(system_time_to_ms);
        let content_hash = if hash_file && !is_dir && meta.is_file() {
            Some(fnv1a_file(&entry.path())?)
        } else {
            None
        };

        Ok(Self {
            name,
            is_dir,
            size,
            modified_ms,
            content_hash,
        })
    }

    /// Returns `true` if `self` and `other` represent the same entry content
    /// under the given [`DiffOptions`].
    pub fn matches_with(&self, other: &Self, options: &DiffOptions) -> bool {
        if self.is_dir != other.is_dir {
            return false;
        }
        if self.is_dir {
            return true;
        }
        if options.use_hash_when_available {
            if let (Some(lh), Some(rh)) = (self.content_hash, other.content_hash) {
                return lh == rh;
            }
        }
        if self.size != other.size {
            return false;
        }
        if !options.ignore_mtime {
            if let (Some(lm), Some(rm)) = (self.modified_ms, other.modified_ms) {
                if lm != rm {
                    return false;
                }
            }
        }
        true
    }
}

/// Classification of a single entry in a directory comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiffKind {
    /// Entry exists only in the left directory.
    OnlyLeft,
    /// Entry exists only in the right directory.
    OnlyRight,
    /// Entry exists in both directories, but differs in type, size, mtime, or hash.
    Modified,
    /// Entry exists in both directories and matches.
    Same,
}

impl DiffKind {
    /// Short human-readable label for UI badges/columns.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OnlyLeft => "only-left",
            Self::OnlyRight => "only-right",
            Self::Modified => "modified",
            Self::Same => "same",
        }
    }

    /// Returns `true` if this entry represents a difference between left and right.
    pub const fn is_diff(self) -> bool {
        !matches!(self, Self::Same)
    }
}

/// One row of a directory diff result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffEntry {
    /// Canonical entry name used for display.
    pub name: String,
    /// Comparison outcome.
    pub kind: DiffKind,
    /// Signature from the left directory, if present.
    pub left: Option<DirEntrySig>,
    /// Signature from the right directory, if present.
    pub right: Option<DirEntrySig>,
}

impl DiffEntry {
    /// Signed size difference (`right - left`) when both sides are files.
    pub fn size_delta(&self) -> Option<i128> {
        let (l, r) = (self.left.as_ref()?, self.right.as_ref()?);
        if l.is_dir || r.is_dir {
            return None;
        }
        Some(i128::from(r.size) - i128::from(l.size))
    }

    /// Returns `true` if either side is a directory.
    pub fn involves_dir(&self) -> bool {
        self.left.as_ref().is_some_and(|e| e.is_dir)
            || self.right.as_ref().is_some_and(|e| e.is_dir)
    }
}

/// Aggregate statistics for a directory comparison.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DiffSummary {
    /// Number of entries only on the left.
    pub only_left: usize,
    /// Number of entries only on the right.
    pub only_right: usize,
    /// Number of entries present on both sides that differ.
    pub modified: usize,
    /// Number of entries present on both sides that match.
    pub same: usize,
    /// Total number of compared entries.
    pub total: usize,
    /// Sum of file byte sizes on the left.
    pub left_bytes: u64,
    /// Sum of file byte sizes on the right.
    pub right_bytes: u64,
}

impl DiffSummary {
    /// Computes summary statistics from a slice of [`DiffEntry`] rows.
    pub fn from_entries(entries: &[DiffEntry]) -> Self {
        let mut s = Self::default();
        for entry in entries {
            match entry.kind {
                DiffKind::OnlyLeft => s.only_left += 1,
                DiffKind::OnlyRight => s.only_right += 1,
                DiffKind::Modified => s.modified += 1,
                DiffKind::Same => s.same += 1,
            }
            if let Some(l) = &entry.left {
                if !l.is_dir {
                    s.left_bytes = s.left_bytes.saturating_add(l.size);
                }
            }
            if let Some(r) = &entry.right {
                if !r.is_dir {
                    s.right_bytes = s.right_bytes.saturating_add(r.size);
                }
            }
        }
        s.total = entries.len();
        s
    }

    /// Number of entries that differ (`only_left + only_right + modified`).
    pub const fn diff_count(&self) -> usize {
        self.only_left + self.only_right + self.modified
    }

    /// Returns `true` when both directories match with zero differences.
    pub const fn is_identical(&self) -> bool {
        self.diff_count() == 0
    }
}

/// Complete output of comparing two directories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffResult {
    /// Deterministically sorted comparison rows.
    pub entries: Vec<DiffEntry>,
    /// Summary statistics computed over `entries`.
    pub summary: DiffSummary,
}

impl DiffResult {
    /// Returns references to entries matching `kind`.
    pub fn filter_by_kind(&self, kind: DiffKind) -> Vec<&DiffEntry> {
        self.entries.iter().filter(|e| e.kind == kind).collect()
    }

    /// Returns references to entries that differ (excludes [`DiffKind::Same`]).
    pub fn diffs_only(&self) -> Vec<&DiffEntry> {
        self.entries.iter().filter(|e| e.kind.is_diff()).collect()
    }
}

/// Configurable comparison options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffOptions {
    /// Match entry names case-insensitively (e.g., Windows defaults).
    pub case_insensitive: bool,
    /// Ignore modification timestamps when comparing files of equal size.
    pub ignore_mtime: bool,
    /// Use `content_hash` when both sides provide one.
    pub use_hash_when_available: bool,
    /// Skip entries whose name starts with `.`.
    pub ignore_hidden: bool,
}

impl Default for DiffOptions {
    fn default() -> Self {
        Self {
            case_insensitive: false,
            ignore_mtime: false,
            use_hash_when_available: true,
            ignore_hidden: false,
        }
    }
}

/// Compares two directory signature slices using default [`DiffOptions`].
pub fn diff_dirs(left: &[DirEntrySig], right: &[DirEntrySig]) -> DiffResult {
    diff_dirs_with_options(left, right, &DiffOptions::default())
}

/// Compares two directory signature slices using the provided [`DiffOptions`].
///
/// Entries are keyed by exact name (or lowercased name when
/// `options.case_insensitive` is `true`). Results are sorted deterministically:
/// directories before files, then by lowercase name, then exact name.
pub fn diff_dirs_with_options(
    left: &[DirEntrySig],
    right: &[DirEntrySig],
    options: &DiffOptions,
) -> DiffResult {
    let mut map: BTreeMap<String, (Option<DirEntrySig>, Option<DirEntrySig>)> = BTreeMap::new();

    for sig in left {
        if options.ignore_hidden && is_hidden_name(&sig.name) {
            continue;
        }
        let key = entry_key(&sig.name, options.case_insensitive);
        map.entry(key).or_default().0 = Some(sig.clone());
    }

    for sig in right {
        if options.ignore_hidden && is_hidden_name(&sig.name) {
            continue;
        }
        let key = entry_key(&sig.name, options.case_insensitive);
        map.entry(key).or_default().1 = Some(sig.clone());
    }

    let mut entries: Vec<DiffEntry> = map
        .into_values()
        .map(|(l, r)| match (l, r) {
            (Some(l_sig), None) => DiffEntry {
                name: l_sig.name.clone(),
                kind: DiffKind::OnlyLeft,
                left: Some(l_sig),
                right: None,
            },
            (None, Some(r_sig)) => DiffEntry {
                name: r_sig.name.clone(),
                kind: DiffKind::OnlyRight,
                left: None,
                right: Some(r_sig),
            },
            (Some(l_sig), Some(r_sig)) => {
                let kind = if l_sig.matches_with(&r_sig, options) {
                    DiffKind::Same
                } else {
                    DiffKind::Modified
                };
                DiffEntry {
                    name: l_sig.name.clone(),
                    kind,
                    left: Some(l_sig),
                    right: Some(r_sig),
                }
            }
            (None, None) => unreachable!("BTreeMap entry always has at least one side"),
        })
        .collect();

    entries.sort_by(|a, b| {
        let a_dir = a.left.as_ref().or(a.right.as_ref()).is_some_and(|e| e.is_dir);
        let b_dir = b.left.as_ref().or(b.right.as_ref()).is_some_and(|e| e.is_dir);
        b_dir
            .cmp(&a_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });

    let summary = DiffSummary::from_entries(&entries);
    DiffResult { entries, summary }
}

/// Reads immediate children of `dir` into [`DirEntrySig`] values.
pub fn collect_dir_sigs(dir: &Path, hash_files: bool) -> io::Result<Vec<DirEntrySig>> {
    let mut sigs = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        sigs.push(DirEntrySig::from_fs_entry(&entry, hash_files)?);
    }
    Ok(sigs)
}

/// Convenience helper that reads two filesystem directories and compares them.
pub fn diff_dir_paths(
    left: &Path,
    right: &Path,
    options: &DiffOptions,
    hash_files: bool,
) -> io::Result<DiffResult> {
    let l = collect_dir_sigs(left, hash_files)?;
    let r = collect_dir_sigs(right, hash_files)?;
    Ok(diff_dirs_with_options(&l, &r, options))
}

fn entry_key(name: &str, case_insensitive: bool) -> String {
    if case_insensitive {
        name.to_lowercase()
    } else {
        name.to_owned()
    }
}

fn is_hidden_name(name: &str) -> bool {
    name.starts_with('.') && name != "." && name != ".."
}

fn system_time_to_ms(t: SystemTime) -> Option<u64> {
    let dur = t.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(dur.as_millis()).ok()
}

fn fnv1a_file(path: &Path) -> io::Result<u64> {
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0100_0000_01b3;

    let mut file = File::open(path)?;
    let mut hash = FNV_OFFSET;
    let mut buf = [0u8; 8192];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        for &byte in &buf[..n] {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    Ok(hash)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    fn unique_temp_dir(label: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "ferris_files_compare_{label}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn empty_dirs_are_identical() {
        let res = diff_dirs(&[], &[]);
        assert!(res.entries.is_empty());
        assert_eq!(res.summary.total, 0);
        assert_eq!(res.summary.diff_count(), 0);
        assert!(res.summary.is_identical());
    }

    #[test]
    fn detects_only_left_only_right_modified_and_same() {
        let left = vec![
            DirEntrySig::file("only_l.txt", 10, Some(100)),
            DirEntrySig::file("same.txt", 20, Some(200)),
            DirEntrySig::file("mod_size.txt", 30, Some(300)),
            DirEntrySig::file("mod_mtime.txt", 40, Some(400)),
            DirEntrySig::dir("assets"),
        ];
        let right = vec![
            DirEntrySig::file("only_r.txt", 15, Some(150)),
            DirEntrySig::file("same.txt", 20, Some(200)),
            DirEntrySig::file("mod_size.txt", 35, Some(300)),
            DirEntrySig::file("mod_mtime.txt", 40, Some(450)),
            DirEntrySig::dir("assets"),
        ];

        let res = diff_dirs(&left, &right);
        assert_eq!(res.summary.only_left, 1);
        assert_eq!(res.summary.only_right, 1);
        assert_eq!(res.summary.modified, 2);
        assert_eq!(res.summary.same, 2);
        assert_eq!(res.summary.total, 6);
        assert_eq!(res.summary.diff_count(), 4);
        assert!(!res.summary.is_identical());
        assert_eq!(res.summary.left_bytes, 10 + 20 + 30 + 40);
        assert_eq!(res.summary.right_bytes, 15 + 20 + 35 + 40);

        // Directories sort before files.
        assert_eq!(res.entries[0].name, "assets");
        assert_eq!(res.entries[0].kind, DiffKind::Same);

        let mod_size = res.entries.iter().find(|e| e.name == "mod_size.txt").unwrap();
        assert_eq!(mod_size.kind, DiffKind::Modified);
        assert_eq!(mod_size.size_delta(), Some(5));

        assert_eq!(res.filter_by_kind(DiffKind::OnlyLeft).len(), 1);
        assert_eq!(res.filter_by_kind(DiffKind::OnlyRight).len(), 1);
        assert_eq!(res.diffs_only().len(), 4);
    }

    #[test]
    fn file_vs_dir_with_same_name_is_modified() {
        let left = vec![DirEntrySig::file("item", 0, None)];
        let right = vec![DirEntrySig::dir("item")];

        let res = diff_dirs(&left, &right);
        assert_eq!(res.entries.len(), 1);
        assert_eq!(res.entries[0].kind, DiffKind::Modified);
        assert!(res.entries[0].involves_dir());
        assert_eq!(res.entries[0].size_delta(), None);
    }

    #[test]
    fn hash_comparison_overrides_mtime() {
        let left = vec![DirEntrySig::file("a.bin", 10, Some(100)).with_hash(0xDEAD_BEEF)];
        let right = vec![DirEntrySig::file("a.bin", 10, Some(999)).with_hash(0xDEAD_BEEF)];
        let res = diff_dirs(&left, &right);
        assert_eq!(res.entries[0].kind, DiffKind::Same);

        let right_diff = vec![DirEntrySig::file("a.bin", 10, Some(100)).with_hash(0xCAFE_BABE)];
        let res2 = diff_dirs(&left, &right_diff);
        assert_eq!(res2.entries[0].kind, DiffKind::Modified);
    }

    #[test]
    fn options_case_insensitive_ignore_mtime_and_hidden() {
        let left = vec![
            DirEntrySig::file("Readme.md", 50, Some(100)),
            DirEntrySig::file(".gitignore", 5, Some(100)),
        ];
        let right = vec![
            DirEntrySig::file("readme.md", 50, Some(200)),
            DirEntrySig::file(".env", 10, Some(100)),
        ];

        let opts = DiffOptions {
            case_insensitive: true,
            ignore_mtime: true,
            use_hash_when_available: true,
            ignore_hidden: true,
        };
        let res = diff_dirs_with_options(&left, &right, &opts);
        assert_eq!(res.summary.total, 1);
        assert_eq!(res.summary.same, 1);
        assert!(res.summary.is_identical());
    }

    #[test]
    fn diff_dir_paths_with_real_temp_dirs_and_hashing() {
        let left_dir = unique_temp_dir("left");
        let right_dir = unique_temp_dir("right");

        fs::write(left_dir.join("same.txt"), b"hello world").unwrap();
        fs::write(right_dir.join("same.txt"), b"hello world").unwrap();
        fs::write(left_dir.join("changed.txt"), b"v1").unwrap();
        fs::write(right_dir.join("changed.txt"), b"v2").unwrap();
        fs::write(left_dir.join("left_only.txt"), b"only left").unwrap();
        fs::write(right_dir.join("right_only.txt"), b"only right").unwrap();
        fs::create_dir(left_dir.join("sub")).unwrap();
        fs::create_dir(right_dir.join("sub")).unwrap();

        let opts = DiffOptions {
            ignore_mtime: true,
            ..DiffOptions::default()
        };
        let res = diff_dir_paths(&left_dir, &right_dir, &opts, true).unwrap();

        let _ = fs::remove_dir_all(&left_dir);
        let _ = fs::remove_dir_all(&right_dir);

        assert_eq!(res.summary.same, 2); // same.txt + sub
        assert_eq!(res.summary.modified, 1); // changed.txt (same size, different hash)
        assert_eq!(res.summary.only_left, 1);
        assert_eq!(res.summary.only_right, 1);
        assert_eq!(res.summary.total, 5);
    }

    #[test]
    fn diff_kind_helpers() {
        assert_eq!(DiffKind::OnlyLeft.as_str(), "only-left");
        assert_eq!(DiffKind::OnlyRight.as_str(), "only-right");
        assert_eq!(DiffKind::Modified.as_str(), "modified");
        assert_eq!(DiffKind::Same.as_str(), "same");
        assert!(DiffKind::OnlyLeft.is_diff());
        assert!(DiffKind::OnlyRight.is_diff());
        assert!(DiffKind::Modified.is_diff());
        assert!(!DiffKind::Same.is_diff());
    }
}
