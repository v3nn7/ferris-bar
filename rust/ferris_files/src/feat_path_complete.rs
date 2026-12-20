//! Address-bar Tab path autocomplete with common-prefix expansion, cycling,
//! and automatic quoting for paths containing spaces.
//!
//! Zero external dependencies; edition 2021.

use std::fs;
use std::path::{Path, PathBuf};

/// Preferred path separator for the current target platform.
pub const DEFAULT_SEP: char = if cfg!(windows) { '\\' } else { '/' };

/// Default prefix-matching case sensitivity for the current target platform.
pub const DEFAULT_CASE_SENSITIVE: bool = !cfg!(windows);

/// A single filesystem autocomplete candidate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionCandidate {
    /// Leaf entry name (without parent directory or trailing separator).
    pub name: String,
    /// Full normalized path (directories include a trailing separator).
    pub path: String,
    /// Address-bar representation, quoted if `path` contains whitespace.
    pub formatted: String,
    /// Whether this candidate is a directory.
    pub is_dir: bool,
}

impl CompletionCandidate {
    /// Builds a candidate from its leaf name, full path, and directory flag.
    pub fn new(name: impl Into<String>, path: impl Into<String>, is_dir: bool) -> Self {
        let name = name.into();
        let path = path.into();
        let formatted = quote_if_needed(&path);
        Self {
            name,
            path,
            formatted,
            is_dir,
        }
    }
}

/// Output of a single path-completion lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionResult {
    /// String recommended for the address bar (quoted if needed).
    /// Empty when `candidates` is empty.
    pub completed: String,
    /// Raw (unquoted) longest common prefix across all matching candidates.
    pub common_prefix: String,
    /// All matching candidates in display/cycle order (directories first).
    pub candidates: Vec<CompletionCandidate>,
    /// True when exactly one candidate matched.
    pub is_unique: bool,
}

impl CompletionResult {
    fn empty() -> Self {
        Self {
            completed: String::new(),
            common_prefix: String::new(),
            candidates: Vec::new(),
            is_unique: false,
        }
    }
}

/// Quotes `path` in double quotes when it contains whitespace and is not
/// already wrapped in double quotes.
pub fn quote_if_needed(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    if path.len() >= 2 && path.starts_with('"') && path.ends_with('"') {
        return path.to_string();
    }
    if path.chars().any(char::is_whitespace) {
        let mut out = String::with_capacity(path.len() + 2);
        out.push('"');
        out.push_str(path);
        out.push('"');
        out
    } else {
        path.to_string()
    }
}

/// Strips outer double quotes from user input.
///
/// Also strips an unclosed leading quote so inputs like `"C:\Program Fi`
/// complete naturally while typing. Returns `(unquoted, had_quote)`.
pub fn strip_quotes(input: &str) -> (&str, bool) {
    let trimmed = input.trim_matches(|c| c == '\r' || c == '\n');
    if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(inner) = rest.strip_suffix('"') {
            (inner, true)
        } else {
            (rest, true)
        }
    } else {
        (trimmed, false)
    }
}

/// Splits a raw (unquoted) path string into `(dir_part, name_prefix, sep)`.
///
/// When present, the trailing separator is preserved on `dir_part`.
pub fn split_dir_and_prefix(input: &str) -> (String, String, char) {
    let last_backslash = input.rfind('\\');
    let last_slash = input.rfind('/');

    let split_idx = match (last_backslash, last_slash) {
        (Some(b), Some(s)) => Some(b.max(s)),
        (Some(b), None) => Some(b),
        (None, Some(s)) => Some(s),
        (None, None) => None,
    };

    if let Some(idx) = split_idx {
        let sep = input.as_bytes()[idx] as char;
        let dir = &input[..=idx];
        let prefix = &input[idx + 1..];
        (dir.to_string(), prefix.to_string(), sep)
    } else if input.len() >= 2 && input.as_bytes()[1] == b':' && input.as_bytes()[0].is_ascii_alphabetic() {
        // Drive-relative path such as `C:foo`.
        (input[..2].to_string(), input[2..].to_string(), DEFAULT_SEP)
    } else {
        (String::new(), input.to_string(), DEFAULT_SEP)
    }
}

/// Computes the longest common prefix of `items` on valid UTF-8 char boundaries.
///
/// When `case_sensitive` is false, characters are compared after lowercasing
/// while the returned prefix preserves the casing of the first item.
pub fn longest_common_prefix(items: &[&str], case_sensitive: bool) -> String {
    let Some((first, rest)) = items.split_first() else {
        return String::new();
    };
    if rest.is_empty() {
        return (*first).to_string();
    }

    let mut prefix_len = first.len();
    for item in rest {
        let mut matched_bytes = 0;
        for ((byte_idx, fc), ic) in first.char_indices().zip(item.chars()) {
            let eq = if case_sensitive {
                fc == ic
            } else {
                fc.to_lowercase().eq(ic.to_lowercase())
            };
            if !eq {
                break;
            }
            matched_bytes = byte_idx + fc.len_utf8();
            if matched_bytes >= prefix_len {
                break;
            }
        }
        prefix_len = prefix_len.min(matched_bytes);
        if prefix_len == 0 {
            break;
        }
    }

    first[..prefix_len].to_string()
}

/// Returns whether `name` starts with `prefix` using the given case sensitivity.
fn starts_with_prefix(name: &str, prefix: &str, case_sensitive: bool) -> bool {
    if prefix.is_empty() {
        return true;
    }
    if case_sensitive {
        return name.starts_with(prefix);
    }
    let mut name_chars = name.chars();
    for pc in prefix.chars() {
        let Some(nc) = name_chars.next() else {
            return false;
        };
        if !nc.to_lowercase().eq(pc.to_lowercase()) {
            return false;
        }
    }
    true
}

/// Completes `input` against the live filesystem using the current working
/// directory for relative paths.
pub fn complete_path(input: &str) -> CompletionResult {
    complete_path_with_base(input, Path::new("."))
}

/// Completes `input` against the live filesystem, resolving relative paths
/// against `base_dir`.
pub fn complete_path_with_base(input: &str, base_dir: &Path) -> CompletionResult {
    let (unquoted, _quoted) = strip_quotes(input);
    let (dir_part, prefix, sep) = split_dir_and_prefix(unquoted);

    let search_dir: PathBuf = if dir_part.is_empty() {
        base_dir.to_path_buf()
    } else {
        let candidate_dir = Path::new(&dir_part);
        if candidate_dir.is_absolute() {
            candidate_dir.to_path_buf()
        } else {
            base_dir.join(candidate_dir)
        }
    };

    let Ok(read_dir) = fs::read_dir(&search_dir) else {
        return CompletionResult::empty();
    };

    let mut entries = Vec::new();
    for entry in read_dir.flatten() {
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            continue;
        };
        let is_dir = entry
            .file_type()
            .map(|ft| ft.is_dir())
            .unwrap_or(false);
        entries.push((name.to_string(), is_dir));
    }

    complete_path_from_entries_with_case(&dir_part, &prefix, sep, &entries, DEFAULT_CASE_SENSITIVE)
}

/// Pure path-completion logic operating on pre-read `(name, is_dir)` entries
/// with platform-default case sensitivity.
pub fn complete_path_from_entries(
    dir_part: &str,
    prefix: &str,
    sep: char,
    entries: &[(String, bool)],
) -> CompletionResult {
    complete_path_from_entries_with_case(dir_part, prefix, sep, entries, DEFAULT_CASE_SENSITIVE)
}

/// Pure path-completion logic operating on pre-read `(name, is_dir)` entries
/// with explicit case sensitivity.
pub fn complete_path_from_entries_with_case(
    dir_part: &str,
    prefix: &str,
    sep: char,
    entries: &[(String, bool)],
    case_sensitive: bool,
) -> CompletionResult {
    let mut candidates: Vec<CompletionCandidate> = entries
        .iter()
        .filter(|(name, _)| starts_with_prefix(name, prefix, case_sensitive))
        .map(|(name, is_dir)| {
            let mut full = String::with_capacity(dir_part.len() + name.len() + usize::from(*is_dir));
            full.push_str(dir_part);
            full.push_str(name);
            if *is_dir {
                full.push(sep);
            }
            CompletionCandidate::new(name.clone(), full, *is_dir)
        })
        .collect();

    if candidates.is_empty() {
        return CompletionResult::empty();
    }

    // Directories first, then case-insensitive alphabetical, then exact name.
    candidates.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });

    let is_unique = candidates.len() == 1;
    let paths: Vec<&str> = candidates.iter().map(|c| c.path.as_str()).collect();
    let common_prefix = longest_common_prefix(&paths, case_sensitive);
    let completed = if is_unique {
        candidates[0].formatted.clone()
    } else {
        quote_if_needed(&common_prefix)
    };

    CompletionResult {
        completed,
        common_prefix,
        candidates,
        is_unique,
    }
}

/// Stateful Tab / Shift+Tab autocomplete session for an address bar.
#[derive(Debug, Clone, Default)]
pub struct PathCompleter {
    seed: String,
    candidates: Vec<CompletionCandidate>,
    common_prefix: String,
    index: Option<usize>,
}

impl PathCompleter {
    /// Creates an inactive completer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears the current completion session.
    pub fn reset(&mut self) {
        self.seed.clear();
        self.candidates.clear();
        self.common_prefix.clear();
        self.index = None;
    }

    /// Returns true if a completion session with candidates is currently active.
    pub fn is_active(&self) -> bool {
        !self.candidates.is_empty()
    }

    /// The original input string that started the current session.
    pub fn seed(&self) -> &str {
        &self.seed
    }

    /// Matching candidates for the current session.
    pub fn candidates(&self) -> &[CompletionCandidate] {
        &self.candidates
    }

    /// The raw (unquoted) common prefix for the current session.
    pub fn common_prefix(&self) -> &str {
        &self.common_prefix
    }

    /// The index of the currently selected candidate, if cycling has started.
    pub fn current_index(&self) -> Option<usize> {
        self.index
    }

    /// The currently selected candidate, if cycling has started.
    pub fn current(&self) -> Option<&CompletionCandidate> {
        self.index.and_then(|idx| self.candidates.get(idx))
    }

    /// Starts a new session from `input` against the live filesystem using
    /// `base_dir` for relative paths.
    ///
    /// If multiple candidates share a common prefix strictly longer than the
    /// input, returns that expanded common prefix first without advancing into
    /// individual cycling yet. Otherwise returns the first candidate.
    pub fn complete(&mut self, input: &str, base_dir: &Path) -> Option<String> {
        let result = complete_path_with_base(input, base_dir);
        self.load_result(input, result)
    }

    /// Starts a new session from pre-computed candidates (useful for custom
    /// providers or deterministic tests).
    pub fn complete_with_candidates(
        &mut self,
        seed: impl Into<String>,
        candidates: Vec<CompletionCandidate>,
        case_sensitive: bool,
    ) -> Option<String> {
        let seed = seed.into();
        if candidates.is_empty() {
            self.reset();
            return None;
        }
        let paths: Vec<&str> = candidates.iter().map(|c| c.path.as_str()).collect();
        let common_prefix = longest_common_prefix(&paths, case_sensitive);
        let is_unique = candidates.len() == 1;
        let completed = if is_unique {
            candidates[0].formatted.clone()
        } else {
            quote_if_needed(&common_prefix)
        };
        self.load_result(
            &seed,
            CompletionResult {
                completed,
                common_prefix,
                candidates,
                is_unique,
            },
        )
    }

    fn load_result(&mut self, input: &str, result: CompletionResult) -> Option<String> {
        if result.candidates.is_empty() {
            self.reset();
            return None;
        }

        let (unquoted_input, _) = strip_quotes(input);
        let prefix_extends = !result.is_unique
            && result.common_prefix.chars().count() > unquoted_input.chars().count();

        self.seed = input.to_string();
        self.common_prefix = result.common_prefix;
        self.candidates = result.candidates;

        if prefix_extends {
            self.index = None;
            Some(result.completed)
        } else {
            self.index = Some(0);
            Some(self.candidates[0].formatted.clone())
        }
    }

    /// Advances to the next candidate (wrapping around) and returns its
    /// formatted address-bar string.
    pub fn cycle_next(&mut self) -> Option<&str> {
        let len = self.candidates.len();
        if len == 0 {
            return None;
        }
        let next = match self.index {
            Some(idx) => (idx + 1) % len,
            None => 0,
        };
        self.index = Some(next);
        Some(self.candidates[next].formatted.as_str())
    }

    /// Moves to the previous candidate (wrapping around) and returns its
    /// formatted address-bar string.
    pub fn cycle_prev(&mut self) -> Option<&str> {
        let len = self.candidates.len();
        if len == 0 {
            return None;
        }
        let prev = match self.index {
            Some(idx) => (idx + len - 1) % len,
            None => len - 1,
        };
        self.index = Some(prev);
        Some(self.candidates[prev].formatted.as_str())
    }

    /// Convenience handler for Tab (`reverse = false`) and Shift+Tab
    /// (`reverse = true`).
    ///
    /// If the current session is active and `input` still matches the session
    /// state (the seed, common prefix, or currently selected candidate), this
    /// cycles to the next/previous candidate. Otherwise it starts a new session.
    pub fn tab(&mut self, input: &str, base_dir: &Path, reverse: bool) -> Option<String> {
        if self.matches_session(input) {
            let next = if reverse {
                self.cycle_prev()
            } else {
                self.cycle_next()
            };
            return next.map(str::to_string);
        }
        self.complete(input, base_dir)
    }

    fn matches_session(&self, input: &str) -> bool {
        if !self.is_active() {
            return false;
        }
        if input == self.seed || input == self.common_prefix || input == quote_if_needed(&self.common_prefix) {
            return true;
        }
        if let Some(current) = self.current() {
            if input == current.formatted || input == current.path {
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(tag: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time went backwards")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ferris_path_complete_{tag}_{stamp}"));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn quote_and_strip_roundtrip() {
        assert_eq!(quote_if_needed(""), "");
        assert_eq!(quote_if_needed(r"C:\Users\docs"), r"C:\Users\docs");
        assert_eq!(quote_if_needed(r"C:\My Docs\a.txt"), r#""C:\My Docs\a.txt""#);
        assert_eq!(quote_if_needed(r#""C:\My Docs\a.txt""#), r#""C:\My Docs\a.txt""#);

        assert_eq!(strip_quotes(r#"C:\Users"#), (r"C:\Users", false));
        assert_eq!(strip_quotes(r#""C:\My Docs""#), (r"C:\My Docs", true));
        assert_eq!(strip_quotes(r#""C:\My Do"#), (r"C:\My Do", true));
    }

    #[test]
    fn split_dir_handles_separators_and_drives() {
        assert_eq!(
            split_dir_and_prefix(r"C:\Users\ab"),
            (r"C:\Users\".to_string(), "ab".to_string(), '\\')
        );
        assert_eq!(
            split_dir_and_prefix("C:/Users/ab"),
            ("C:/Users/".to_string(), "ab".to_string(), '/')
        );
        assert_eq!(
            split_dir_and_prefix(r"C:\"),
            (r"C:\".to_string(), String::new(), '\\')
        );
        assert_eq!(
            split_dir_and_prefix("foo"),
            (String::new(), "foo".to_string(), DEFAULT_SEP)
        );
        assert_eq!(
            split_dir_and_prefix("C:foo"),
            ("C:".to_string(), "foo".to_string(), DEFAULT_SEP)
        );
    }

    #[test]
    fn longest_common_prefix_case_and_utf8() {
        assert_eq!(longest_common_prefix(&[], false), "");
        assert_eq!(longest_common_prefix(&["only"], true), "only");
        assert_eq!(
            longest_common_prefix(&["Report_2025.txt", "report_2026.txt"], false),
            "Report_202"
        );
        assert_eq!(
            longest_common_prefix(&["Report_2025.txt", "report_2026.txt"], true),
            ""
        );
        assert_eq!(
            longest_common_prefix(&["café_one", "café_two"], true),
            "café_"
        );
    }

    #[test]
    fn entries_sorting_and_common_prefix_expansion() {
        let entries = vec![
            ("notes_b.txt".to_string(), false),
            ("notes_dir".to_string(), true),
            ("notes_a.txt".to_string(), false),
            ("other.txt".to_string(), false),
        ];
        let res = complete_path_from_entries(r"C:\work\", "no", '\\', &entries);
        assert!(!res.is_unique);
        assert_eq!(res.common_prefix, r"C:\work\notes_");
        assert_eq!(res.completed, r"C:\work\notes_");
        let names: Vec<&str> = res.candidates.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["notes_dir", "notes_a.txt", "notes_b.txt"]);
        assert_eq!(res.candidates[0].path, r"C:\work\notes_dir\");
    }

    #[test]
    fn completer_expands_prefix_then_cycles_next_and_prev() {
        let cands = vec![
            CompletionCandidate::new("alpha_1", r"C:\dir\alpha_1\", true),
            CompletionCandidate::new("alpha_2", r"C:\dir\alpha_2.txt", false),
            CompletionCandidate::new("alpha_3", r"C:\dir\alpha_3.txt", false),
        ];
        let mut comp = PathCompleter::new();
        let first = comp.complete_with_candidates(r"C:\dir\al", cands, false);
        assert_eq!(first.as_deref(), Some(r"C:\dir\alpha_"));
        assert_eq!(comp.current_index(), None);

        assert_eq!(comp.cycle_next(), Some(r"C:\dir\alpha_1\"));
        assert_eq!(comp.cycle_next(), Some(r"C:\dir\alpha_2.txt"));
        assert_eq!(comp.cycle_next(), Some(r"C:\dir\alpha_3.txt"));
        // Wrap around forward
        assert_eq!(comp.cycle_next(), Some(r"C:\dir\alpha_1\"));
        // Wrap around backward
        assert_eq!(comp.cycle_prev(), Some(r"C:\dir\alpha_3.txt"));
        assert_eq!(comp.cycle_prev(), Some(r"C:\dir\alpha_2.txt"));
    }

    #[test]
    fn complete_path_with_real_fs_and_spaces() {
        let root = make_temp_dir("fs");
        let spaced = root.join("My Folder");
        fs::create_dir_all(&spaced).expect("create spaced dir");
        fs::write(root.join("My File.txt"), b"hi").expect("write spaced file");
        fs::write(root.join("other.log"), b"log").expect("write other file");

        let res = complete_path_with_base("My", &root);
        assert_eq!(res.candidates.len(), 2);
        assert_eq!(res.candidates[0].name, "My Folder");
        assert!(res.candidates[0].is_dir);
        assert_eq!(res.candidates[0].formatted, format!("\"My Folder{DEFAULT_SEP}\""));
        assert_eq!(res.completed, "\"My F\"");

        let mut comp = PathCompleter::new();
        let step1 = comp.tab("My", &root, false);
        assert_eq!(step1.as_deref(), Some("\"My F\""));
        let step2 = comp.tab(step1.as_deref().unwrap(), &root, false);
        assert_eq!(step2.as_deref(), Some(format!("\"My Folder{DEFAULT_SEP}\"").as_str()));
        let step3 = comp.tab(step2.as_deref().unwrap(), &root, false);
        assert_eq!(step3.as_deref(), Some("\"My File.txt\""));
        let step4 = comp.tab(step3.as_deref().unwrap(), &root, true);
        assert_eq!(step4.as_deref(), Some(format!("\"My Folder{DEFAULT_SEP}\"").as_str()));

        // Unique match inside spaced directory using unclosed leading quote.
        let inner = complete_path_with_base(&format!("\"{}", root.join("oth").display()), &root);
        assert!(inner.is_unique);
        assert_eq!(
            inner.completed,
            quote_if_needed(&root.join("other.log").display().to_string())
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn non_matching_and_missing_dir_return_empty() {
        let root = make_temp_dir("empty");
        let missing = root.join("does_not_exist");
        let res = complete_path_with_base(&format!("{}{DEFAULT_SEP}a", missing.display()), &root);
        assert!(res.candidates.is_empty());
        assert_eq!(res.completed, "");

        let mut comp = PathCompleter::new();
        assert_eq!(comp.complete("zzz", &root), None);
        assert!(!comp.is_active());
        assert_eq!(comp.cycle_next(), None);
        assert_eq!(comp.cycle_prev(), None);

        let _ = fs::remove_dir_all(&root);
    }
}
