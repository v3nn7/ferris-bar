//! File-conflict resolution model, unique copy naming, and prompt formatting
//! for copy/move operations in `ferris_files`.

use std::fmt;
use std::path::PathBuf;

/// Known multi-part extensions preserved as a single unit when inserting a
/// copy suffix like `" (2)"`. Matched case-insensitively on the filename tail.
const COMPOUND_EXTENSIONS: &[&str] = &[
    ".tar.gz",
    ".tar.bz2",
    ".tar.xz",
    ".tar.zst",
    ".tar.lz",
    ".tar.lzma",
    ".tar.br",
    ".tar.z",
    ".cpio.gz",
    ".d.ts",
    ".d.mts",
    ".d.cts",
    ".min.js",
    ".min.css",
    ".user.js",
    ".spec.ts",
    ".spec.js",
    ".test.ts",
    ".test.js",
    ".source.map",
];

/// Action chosen by the user (or remembered via "apply to all") when a copy or
/// move encounters an existing destination entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ConflictAction {
    /// Overwrite the existing destination entry with the source entry.
    Replace,
    /// Leave the existing destination untouched and skip the source entry.
    Skip,
    /// Keep the destination and write the source under a unique copy name.
    #[default]
    KeepBoth,
    /// Overwrite only when the source modification timestamp is strictly newer
    /// than the destination; otherwise skip.
    ReplaceIfNewer,
}

impl ConflictAction {
    /// All supported conflict actions in default UI presentation order.
    pub const ALL: [ConflictAction; 4] = [
        ConflictAction::Replace,
        ConflictAction::Skip,
        ConflictAction::KeepBoth,
        ConflictAction::ReplaceIfNewer,
    ];

    /// Short Polish button label for the action.
    pub fn label(self) -> &'static str {
        match self {
            ConflictAction::Replace => "Zamień",
            ConflictAction::Skip => "Pomiń",
            ConflictAction::KeepBoth => "Zachowaj oba",
            ConflictAction::ReplaceIfNewer => "Zamień, jeśli nowszy",
        }
    }

    /// Brief Polish explanation shown in tooltips or prompt sub-labels.
    pub fn description(self) -> &'static str {
        match self {
            ConflictAction::Replace => "Nadpisuje istniejący plik plikiem źródłowym.",
            ConflictAction::Skip => "Pozostawia istniejący element bez zmian.",
            ConflictAction::KeepBoth => "Zapisuje nowy element pod unikalną nazwą kopii.",
            ConflictAction::ReplaceIfNewer => {
                "Nadpisuje cel tylko wtedy, gdy źródło ma nowszą datę modyfikacji."
            }
        }
    }
}

impl fmt::Display for ConflictAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Splits a filename (not a full path) into `(stem, ext)` while preserving
/// recognized multi-part extensions and keeping dotfiles intact.
///
/// Examples:
/// - `"raport.pdf"` -> `("raport", ".pdf")`
/// - `"backup.tar.gz"` -> `("backup", ".tar.gz")`
/// - `".gitignore"` -> `(".gitignore", "")`
/// - `".env.local"` -> `(".env", ".local")`
/// - `"README"` -> `("README", "")`
/// - `"trailing."` -> `("trailing.", "")`
pub fn split_stem_and_ext(name: &str) -> (&str, &str) {
    if name.is_empty() {
        return ("", "");
    }

    let lower = name.to_ascii_lowercase();
    for compound in COMPOUND_EXTENSIONS {
        if lower.ends_with(compound) && name.len() > compound.len() {
            let split_at = name.len() - compound.len();
            // Ensure there is a non-dot stem character before the compound ext,
            // so a bare ".tar.gz" is treated as a dotfile stem rather than empty.
            let stem = &name[..split_at];
            if !stem.is_empty() {
                return (stem, &name[split_at..]);
            }
        }
    }

    match name.rfind('.') {
        // Leading dot only (e.g. ".gitignore") or trailing dot (e.g. "file.")
        None | Some(0) => (name, ""),
        Some(idx) if idx + 1 == name.len() => (name, ""),
        Some(idx) => (&name[..idx], &name[idx..]),
    }
}

/// Generates a unique copy name for `name` by inserting `" (2)"`, `" (3)"`, ...
/// before the (possibly multi-part) extension until `exists` returns `false`.
///
/// If `name` does not currently exist, it is returned unchanged.
pub fn unique_copy_name(name: &str, exists: impl Fn(&str) -> bool) -> String {
    if !exists(name) {
        return name.to_string();
    }

    let (stem, ext) = split_stem_and_ext(name);
    let mut n: u64 = 2;
    loop {
        let candidate = if stem.is_empty() {
            format!("({n}){ext}")
        } else {
            format!("{stem} ({n}){ext}")
        };
        if !exists(&candidate) {
            return candidate;
        }
        n = n.saturating_add(1);
    }
}

/// Metadata describing either the source or destination side of a conflict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictEntry {
    pub name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub modified_epoch_secs: Option<u64>,
    pub is_dir: bool,
}

impl ConflictEntry {
    /// Creates a file conflict entry with the given name and path.
    pub fn file(name: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        Self {
            name: name.into(),
            path: path.into(),
            size_bytes: 0,
            modified_epoch_secs: None,
            is_dir: false,
        }
    }

    /// Creates a directory conflict entry with the given name and path.
    pub fn dir(name: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        Self {
            name: name.into(),
            path: path.into(),
            size_bytes: 0,
            modified_epoch_secs: None,
            is_dir: true,
        }
    }

    /// Sets the entry size in bytes.
    pub fn with_size(mut self, size_bytes: u64) -> Self {
        self.size_bytes = size_bytes;
        self
    }

    /// Sets the last-modified Unix timestamp in seconds.
    pub fn with_modified(mut self, epoch_secs: u64) -> Self {
        self.modified_epoch_secs = Some(epoch_secs);
        self
    }

    /// Returns `Some(true)` if `self` is strictly newer than `other`,
    /// `Some(false)` if older or equal, or `None` if either timestamp is missing.
    pub fn is_newer_than(&self, other: &ConflictEntry) -> Option<bool> {
        match (self.modified_epoch_secs, other.modified_epoch_secs) {
            (Some(a), Some(b)) => Some(a > b),
            _ => None,
        }
    }
}

/// Structural relationship between colliding source and destination entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConflictKind {
    FileOverFile,
    DirOverDir,
    FileOverDir,
    DirOverFile,
}

impl ConflictKind {
    /// Classifies the collision between `source` and `destination`.
    pub fn classify(source: &ConflictEntry, destination: &ConflictEntry) -> Self {
        match (source.is_dir, destination.is_dir) {
            (false, false) => ConflictKind::FileOverFile,
            (true, true) => ConflictKind::DirOverDir,
            (false, true) => ConflictKind::FileOverDir,
            (true, false) => ConflictKind::DirOverFile,
        }
    }

    /// Returns `true` when replacing the destination directly is incompatible
    /// (file vs directory or directory vs file).
    pub fn is_incompatible_replace(self) -> bool {
        matches!(self, ConflictKind::FileOverDir | ConflictKind::DirOverFile)
    }
}

/// Concrete outcome produced after applying a [`ConflictAction`] to a prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConflictResolution {
    Replace {
        source: PathBuf,
        destination: PathBuf,
    },
    Skip {
        path: PathBuf,
    },
    KeepBoth {
        source: PathBuf,
        destination: PathBuf,
        new_name: String,
    },
    Incompatible {
        reason: &'static str,
    },
}

/// Prompt model describing a single file or directory collision and the
/// actions available to resolve it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictPrompt {
    pub source: ConflictEntry,
    pub destination: ConflictEntry,
    pub kind: ConflictKind,
    pub suggested_copy_name: String,
    pub apply_to_all: bool,
    pub remaining_count: usize,
    pub default_action: ConflictAction,
}

impl ConflictPrompt {
    /// Builds a conflict prompt for `source` colliding with `destination`,
    /// computing a unique copy name using `exists`.
    pub fn new(
        source: ConflictEntry,
        destination: ConflictEntry,
        exists: impl Fn(&str) -> bool,
    ) -> Self {
        let kind = ConflictKind::classify(&source, &destination);
        let suggested_copy_name = unique_copy_name(&source.name, exists);
        let default_action = match kind {
            ConflictKind::FileOverFile => {
                if source.is_newer_than(&destination) == Some(true) {
                    ConflictAction::ReplaceIfNewer
                } else {
                    ConflictAction::KeepBoth
                }
            }
            ConflictKind::DirOverDir => ConflictAction::KeepBoth,
            ConflictKind::FileOverDir | ConflictKind::DirOverFile => ConflictAction::Skip,
        };

        Self {
            source,
            destination,
            kind,
            suggested_copy_name,
            apply_to_all: false,
            remaining_count: 0,
            default_action,
        }
    }

    /// Sets how many additional items remain in the current batch.
    pub fn with_remaining(mut self, remaining_count: usize) -> Self {
        self.remaining_count = remaining_count;
        self
    }

    /// Sets the initial state of the "apply to all" checkbox.
    pub fn with_apply_to_all(mut self, apply_to_all: bool) -> Self {
        self.apply_to_all = apply_to_all;
        self
    }

    /// Overrides the default highlighted action.
    pub fn with_default_action(mut self, action: ConflictAction) -> Self {
        self.default_action = action;
        self
    }

    /// Actions offered to the user for this conflict kind.
    pub fn available_actions(&self) -> Vec<ConflictAction> {
        match self.kind {
            ConflictKind::FileOverFile => ConflictAction::ALL.to_vec(),
            ConflictKind::DirOverDir => vec![
                ConflictAction::Replace,
                ConflictAction::Skip,
                ConflictAction::KeepBoth,
            ],
            ConflictKind::FileOverDir | ConflictKind::DirOverFile => {
                vec![ConflictAction::Skip, ConflictAction::KeepBoth]
            }
        }
    }

    /// Returns `Some(true)` if the source is strictly newer than the destination.
    pub fn is_source_newer(&self) -> Option<bool> {
        self.source.is_newer_than(&self.destination)
    }

    /// Signed byte difference (`source - destination`).
    pub fn size_delta_bytes(&self) -> i128 {
        i128::from(self.source.size_bytes) - i128::from(self.destination.size_bytes)
    }

    /// Localized Polish dialog title.
    pub fn title(&self) -> String {
        match self.kind {
            ConflictKind::FileOverFile => format!("Plik „{}” już istnieje", self.destination.name),
            ConflictKind::DirOverDir => format!("Folder „{}” już istnieje", self.destination.name),
            ConflictKind::FileOverDir => {
                format!("Konflikt typu dla „{}”", self.destination.name)
            }
            ConflictKind::DirOverFile => {
                format!("Konflikt typu dla „{}”", self.destination.name)
            }
        }
    }

    /// Localized Polish explanation of the collision.
    pub fn message(&self) -> String {
        match self.kind {
            ConflictKind::FileOverFile => {
                format!(
                    "W miejscu docelowym znajduje się już plik „{}”. Wybierz, co zrobić.",
                    self.destination.name
                )
            }
            ConflictKind::DirOverDir => {
                format!(
                    "W miejscu docelowym znajduje się już folder „{}”. Wybierz, co zrobić.",
                    self.destination.name
                )
            }
            ConflictKind::FileOverDir => {
                format!(
                    "Nie można zastąpić folderu „{}” plikiem o tej samej nazwie.",
                    self.destination.name
                )
            }
            ConflictKind::DirOverFile => {
                format!(
                    "Nie można zastąpić pliku „{}” folderem o tej samej nazwie.",
                    self.destination.name
                )
            }
        }
    }

    /// Short Polish comparison line covering modification time and file size.
    pub fn comparison_summary(&self) -> String {
        let time_part = match (
            self.source.modified_epoch_secs,
            self.destination.modified_epoch_secs,
        ) {
            (Some(s), Some(d)) if s > d => "źródło jest nowsze",
            (Some(s), Some(d)) if s < d => "źródło jest starsze",
            (Some(_), Some(_)) => "ta sama data modyfikacji",
            _ => "brak danych o dacie modyfikacji",
        };

        if self.kind != ConflictKind::FileOverFile {
            return time_part.to_string();
        }

        let size_part = match self.size_delta_bytes().cmp(&0) {
            std::cmp::Ordering::Greater => "większy rozmiar",
            std::cmp::Ordering::Less => "mniejszy rozmiar",
            std::cmp::Ordering::Equal => "ten sam rozmiar",
        };

        format!("{time_part}, {size_part}")
    }

    /// Resolves this prompt according to `action`.
    pub fn resolve(&self, action: ConflictAction) -> ConflictResolution {
        match action {
            ConflictAction::Skip => ConflictResolution::Skip {
                path: self.source.path.clone(),
            },
            ConflictAction::KeepBoth => {
                let new_name = self.suggested_copy_name.clone();
                let mut destination = self.destination.path.clone();
                destination.set_file_name(&new_name);
                ConflictResolution::KeepBoth {
                    source: self.source.path.clone(),
                    destination,
                    new_name,
                }
            }
            ConflictAction::Replace => {
                if self.kind.is_incompatible_replace() {
                    ConflictResolution::Incompatible {
                        reason: "Nie można zastąpić pliku folderem ani folderu plikiem.",
                    }
                } else {
                    ConflictResolution::Replace {
                        source: self.source.path.clone(),
                        destination: self.destination.path.clone(),
                    }
                }
            }
            ConflictAction::ReplaceIfNewer => {
                if self.kind.is_incompatible_replace() {
                    ConflictResolution::Incompatible {
                        reason: "Nie można zastąpić pliku folderem ani folderu plikiem.",
                    }
                } else if self.is_source_newer() == Some(true) {
                    ConflictResolution::Replace {
                        source: self.source.path.clone(),
                        destination: self.destination.path.clone(),
                    }
                } else {
                    ConflictResolution::Skip {
                        path: self.source.path.clone(),
                    }
                }
            }
        }
    }
}

/// Summary counters accumulated across a batch of resolved conflicts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConflictStats {
    pub replaced: usize,
    pub skipped: usize,
    pub kept_both: usize,
    pub incompatible: usize,
}

impl ConflictStats {
    /// Total number of conflicts processed in this session.
    pub fn total(&self) -> usize {
        self.replaced + self.skipped + self.kept_both + self.incompatible
    }

    fn record(&mut self, resolution: &ConflictResolution) {
        match resolution {
            ConflictResolution::Replace { .. } => self.replaced += 1,
            ConflictResolution::Skip { .. } => self.skipped += 1,
            ConflictResolution::KeepBoth { .. } => self.kept_both += 1,
            ConflictResolution::Incompatible { .. } => self.incompatible += 1,
        }
    }
}

/// Tracks batch-level conflict state, including a remembered "apply to all"
/// action and resolution counters.
#[derive(Debug, Clone, Default)]
pub struct ConflictSession {
    remembered_action: Option<ConflictAction>,
    stats: ConflictStats,
}

impl ConflictSession {
    /// Starts a new batch session with no remembered action.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the action remembered from a previous "apply to all" choice.
    pub fn remembered_action(&self) -> Option<ConflictAction> {
        self.remembered_action
    }

    /// Returns resolution counters accumulated so far.
    pub fn stats(&self) -> ConflictStats {
        self.stats
    }

    /// Clears any remembered action without resetting statistics.
    pub fn clear_remembered(&mut self) {
        self.remembered_action = None;
    }

    /// Resolves `prompt` immediately if a batch action is remembered.
    pub fn auto_resolve(&mut self, prompt: &ConflictPrompt) -> Option<ConflictResolution> {
        let action = self.remembered_action?;
        let resolution = prompt.resolve(action);
        self.stats.record(&resolution);
        Some(resolution)
    }

    /// Resolves `prompt` using the user's explicit choice, optionally storing
    /// `chosen` for all subsequent prompts in the session.
    pub fn resolve_prompt(
        &mut self,
        prompt: &ConflictPrompt,
        chosen: ConflictAction,
        apply_to_all: bool,
    ) -> ConflictResolution {
        if apply_to_all {
            self.remembered_action = Some(chosen);
        }
        let resolution = prompt.resolve(chosen);
        self.stats.record(&resolution);
        resolution
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn set_of(items: &[&str]) -> HashSet<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn unique_copy_name_returns_original_when_free() {
        let existing = set_of(&["other.pdf"]);
        assert_eq!(
            unique_copy_name("raport.pdf", |n| existing.contains(n)),
            "raport.pdf"
        );
    }

    #[test]
    fn unique_copy_name_appends_copy_index_two_then_increments() {
        let existing = set_of(&["raport.pdf"]);
        assert_eq!(
            unique_copy_name("raport.pdf", |n| existing.contains(n)),
            "raport (2).pdf"
        );

        let existing = set_of(&["raport.pdf", "raport (2).pdf", "raport (3).pdf"]);
        assert_eq!(
            unique_copy_name("raport.pdf", |n| existing.contains(n)),
            "raport (4).pdf"
        );
    }

    #[test]
    fn unique_copy_name_preserves_multipart_extensions() {
        let existing = set_of(&["archive.tar.gz", "archive (2).tar.gz"]);
        assert_eq!(
            unique_copy_name("archive.tar.gz", |n| existing.contains(n)),
            "archive (3).tar.gz"
        );

        let existing = set_of(&["types.D.TS"]);
        assert_eq!(
            unique_copy_name("types.D.TS", |n| existing.contains(n)),
            "types (2).D.TS"
        );

        let existing = set_of(&["bundle.min.js"]);
        assert_eq!(
            unique_copy_name("bundle.min.js", |n| existing.contains(n)),
            "bundle (2).min.js"
        );
    }

    #[test]
    fn unique_copy_name_handles_dotfiles_and_extensionless_names() {
        let existing = set_of(&[".gitignore", "Makefile", "notes."]);
        assert_eq!(
            unique_copy_name(".gitignore", |n| existing.contains(n)),
            ".gitignore (2)"
        );
        assert_eq!(
            unique_copy_name("Makefile", |n| existing.contains(n)),
            "Makefile (2)"
        );
        assert_eq!(
            unique_copy_name("notes.", |n| existing.contains(n)),
            "notes. (2)"
        );

        let existing = set_of(&[".env.local", ".archive.tar.bz2"]);
        assert_eq!(
            unique_copy_name(".env.local", |n| existing.contains(n)),
            ".env (2).local"
        );
        assert_eq!(
            unique_copy_name(".archive.tar.bz2", |n| existing.contains(n)),
            ".archive (2).tar.bz2"
        );
    }

    #[test]
    fn split_stem_and_ext_handles_empty_and_compound_only() {
        assert_eq!(split_stem_and_ext(""), ("", ""));
        assert_eq!(split_stem_and_ext(".tar.gz"), (".tar", ".gz"));
        assert_eq!(split_stem_and_ext("a.tar.gz"), ("a", ".tar.gz"));
    }

    #[test]
    fn conflict_action_labels_and_display() {
        assert_eq!(ConflictAction::ALL.len(), 4);
        assert_eq!(ConflictAction::Replace.label(), "Zamień");
        assert_eq!(ConflictAction::Skip.to_string(), "Pomiń");
        assert_eq!(ConflictAction::KeepBoth.label(), "Zachowaj oba");
        assert_eq!(
            ConflictAction::ReplaceIfNewer.label(),
            "Zamień, jeśli nowszy"
        );
        assert!(!ConflictAction::ReplaceIfNewer.description().is_empty());
    }

    #[test]
    fn prompt_resolves_replace_if_newer_properly() {
        let src = ConflictEntry::file("raport.pdf", "/src/raport.pdf")
            .with_size(2048)
            .with_modified(200);
        let dst = ConflictEntry::file("raport.pdf", "/dst/raport.pdf")
            .with_size(1024)
            .with_modified(100);
        let prompt = ConflictPrompt::new(src, dst, |n| n == "raport.pdf");

        assert_eq!(prompt.default_action, ConflictAction::ReplaceIfNewer);
        assert_eq!(prompt.suggested_copy_name, "raport (2).pdf");
        assert_eq!(prompt.is_source_newer(), Some(true));
        assert_eq!(prompt.size_delta_bytes(), 1024);
        assert_eq!(
            prompt.resolve(ConflictAction::ReplaceIfNewer),
            ConflictResolution::Replace {
                source: PathBuf::from("/src/raport.pdf"),
                destination: PathBuf::from("/dst/raport.pdf"),
            }
        );

        let older_src = ConflictEntry::file("raport.pdf", "/src/raport.pdf").with_modified(100);
        let newer_dst = ConflictEntry::file("raport.pdf", "/dst/raport.pdf").with_modified(100);
        let equal_prompt = ConflictPrompt::new(older_src, newer_dst, |n| n == "raport.pdf");
        assert_eq!(
            equal_prompt.resolve(ConflictAction::ReplaceIfNewer),
            ConflictResolution::Skip {
                path: PathBuf::from("/src/raport.pdf"),
            }
        );

        let unknown_time = ConflictPrompt::new(
            ConflictEntry::file("raport.pdf", "/src/raport.pdf"),
            ConflictEntry::file("raport.pdf", "/dst/raport.pdf"),
            |n| n == "raport.pdf",
        );
        assert_eq!(unknown_time.is_source_newer(), None);
        assert_eq!(
            unknown_time.resolve(ConflictAction::ReplaceIfNewer),
            ConflictResolution::Skip {
                path: PathBuf::from("/src/raport.pdf"),
            }
        );
    }

    #[test]
    fn prompt_keep_both_rewrites_destination_filename() {
        let prompt = ConflictPrompt::new(
            ConflictEntry::file("raport.pdf", "/src/raport.pdf"),
            ConflictEntry::file("raport.pdf", "/dst/raport.pdf"),
            |n| n == "raport.pdf",
        );

        assert_eq!(
            prompt.resolve(ConflictAction::KeepBoth),
            ConflictResolution::KeepBoth {
                source: PathBuf::from("/src/raport.pdf"),
                destination: PathBuf::from("/dst/raport (2).pdf"),
                new_name: "raport (2).pdf".to_string(),
            }
        );
    }

    #[test]
    fn incompatible_file_dir_conflicts_disallow_replace() {
        let prompt = ConflictPrompt::new(
            ConflictEntry::file("data", "/src/data"),
            ConflictEntry::dir("data", "/dst/data"),
            |n| n == "data",
        );

        assert_eq!(prompt.kind, ConflictKind::FileOverDir);
        assert_eq!(prompt.default_action, ConflictAction::Skip);
        assert_eq!(
            prompt.available_actions(),
            vec![ConflictAction::Skip, ConflictAction::KeepBoth]
        );
        assert!(matches!(
            prompt.resolve(ConflictAction::Replace),
            ConflictResolution::Incompatible { .. }
        ));
        assert!(matches!(
            prompt.resolve(ConflictAction::ReplaceIfNewer),
            ConflictResolution::Incompatible { .. }
        ));
        assert!(prompt.title().contains("Konflikt typu"));
        assert!(prompt.message().contains("folderu"));
    }

    #[test]
    fn session_applies_remembered_action_and_tracks_stats() {
        let p1 = ConflictPrompt::new(
            ConflictEntry::file("a.txt", "/src/a.txt").with_modified(10),
            ConflictEntry::file("a.txt", "/dst/a.txt").with_modified(5),
            |n| n == "a.txt",
        );
        let p2 = ConflictPrompt::new(
            ConflictEntry::file("b.txt", "/src/b.txt").with_modified(20),
            ConflictEntry::file("b.txt", "/dst/b.txt").with_modified(10),
            |n| n == "b.txt",
        );
        let p3 = ConflictPrompt::new(
            ConflictEntry::file("c.txt", "/src/c.txt"),
            ConflictEntry::dir("c.txt", "/dst/c.txt"),
            |n| n == "c.txt",
        );

        let mut session = ConflictSession::new();
        assert_eq!(session.auto_resolve(&p1), None);

        let r1 = session.resolve_prompt(&p1, ConflictAction::Replace, true);
        assert!(matches!(r1, ConflictResolution::Replace { .. }));
        assert_eq!(session.remembered_action(), Some(ConflictAction::Replace));

        let r2 = session.auto_resolve(&p2).expect("remembered action");
        assert!(matches!(r2, ConflictResolution::Replace { .. }));

        let r3 = session.auto_resolve(&p3).expect("remembered action");
        assert!(matches!(r3, ConflictResolution::Incompatible { .. }));

        session.clear_remembered();
        assert_eq!(session.remembered_action(), None);
        let r4 = session.resolve_prompt(&p1, ConflictAction::Skip, false);
        assert!(matches!(r4, ConflictResolution::Skip { .. }));

        let stats = session.stats();
        assert_eq!(stats.replaced, 2);
        assert_eq!(stats.incompatible, 1);
        assert_eq!(stats.skipped, 1);
        assert_eq!(stats.kept_both, 0);
        assert_eq!(stats.total(), 4);
    }

    #[test]
    fn polish_prompt_comparison_summary_covers_cases() {
        let newer_larger = ConflictPrompt::new(
            ConflictEntry::file("a.bin", "/s/a.bin")
                .with_size(20)
                .with_modified(200),
            ConflictEntry::file("a.bin", "/d/a.bin")
                .with_size(10)
                .with_modified(100),
            |n| n == "a.bin",
        );
        assert_eq!(
            newer_larger.comparison_summary(),
            "źródło jest nowsze, większy rozmiar"
        );

        let older_smaller = ConflictPrompt::new(
            ConflictEntry::file("a.bin", "/s/a.bin")
                .with_size(5)
                .with_modified(50),
            ConflictEntry::file("a.bin", "/d/a.bin")
                .with_size(10)
                .with_modified(100),
            |n| n == "a.bin",
        );
        assert_eq!(
            older_smaller.comparison_summary(),
            "źródło jest starsze, mniejszy rozmiar"
        );
    }
}
