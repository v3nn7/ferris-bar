use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const MAX_ENTRIES: usize = 500;
const HISTORY_REL_PATH: &str = r".config\ferris-bar\sh-history.txt";

/// Resolves the persistent history file path:
/// `%USERPROFILE%\.config\ferris-bar\sh-history.txt`.
pub fn default_history_path() -> PathBuf {
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        if !profile.is_empty() {
            return PathBuf::from(profile).join(HISTORY_REL_PATH);
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home).join(HISTORY_REL_PATH);
        }
    }
    PathBuf::from(r"C:\Users\v3nn7").join(HISTORY_REL_PATH)
}

/// Appends `line` (trimmed) to `entries` if non-empty and not equal to the last entry.
/// Returns `true` if the entry was appended.
pub fn push_history_dedup(entries: &mut Vec<String>, line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return false;
    }
    if entries.last().map(|s| s.as_str()) == Some(trimmed) {
        return false;
    }
    entries.push(trimmed.to_string());
    true
}

/// Enforces `max_entries` by draining the oldest entries from the front.
/// Returns `true` if any entries were dropped.
pub fn history_cap(entries: &mut Vec<String>, max_entries: usize) -> bool {
    if entries.len() > max_entries {
        let excess = entries.len() - max_entries;
        entries.drain(0..excess);
        return true;
    }
    false
}

#[derive(Debug, Clone)]
pub struct History {
    entries: Vec<String>,
    path: PathBuf,
}

impl Default for History {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            path: default_history_path(),
        }
    }
}

impl History {
    /// Loads shell history from the default history file.
    pub fn load() -> Self {
        Self::load_from(&default_history_path())
    }

    fn load_from(path: &Path) -> Self {
        let mut history = Self {
            entries: Vec::new(),
            path: path.to_path_buf(),
        };

        if let Ok(content) = fs::read_to_string(path) {
            for line in content.lines() {
                history.push(line);
            }
        }

        history
    }

    /// Persists shell history to disk, creating parent directories if needed.
    pub fn save(&self) {
        if self.path.as_os_str().is_empty() {
            return;
        }
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut buf = self.entries.join("\n");
        if !buf.is_empty() {
            buf.push('\n');
        }
        let _ = fs::write(&self.path, buf);
    }

    /// Appends a command line, ignoring empty lines and consecutive duplicates,
    /// and enforcing the maximum entry bound.
    pub fn push(&mut self, line: &str) {
        if push_history_dedup(&mut self.entries, line) {
            history_cap(&mut self.entries, MAX_ENTRIES);
        }
    }

    /// Pushes a command line and immediately persists it to disk.
    /// Appends a single line when within `MAX_ENTRIES`, or rewrites the file if capped.
    pub fn push_and_append(&mut self, line: &str) {
        if !push_history_dedup(&mut self.entries, line) {
            return;
        }
        let dropped = history_cap(&mut self.entries, MAX_ENTRIES);
        if self.path.as_os_str().is_empty() {
            return;
        }
        if dropped {
            self.save();
        } else if let Some(last) = self.entries.last() {
            if let Some(parent) = self.path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(mut file) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)
            {
                let _ = writeln!(file, "{}", last);
            }
        }
    }

    /// Returns all stored history entries in chronological order.
    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    /// Returns entries matching `q` (case-insensitive substring match).
    pub fn search(&self, q: &str) -> Vec<&str> {
        if q.is_empty() {
            return self.entries.iter().map(|s| s.as_str()).collect();
        }
        let needle = q.to_lowercase();
        self.entries
            .iter()
            .filter(|entry| entry.to_lowercase().contains(&needle))
            .map(|s| s.as_str())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_history_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("ferris_sh_history_test_{}_{}.txt", name, nanos))
    }

    #[test]
    fn skips_empty_and_consecutive_duplicates() {
        let mut h = History::default();
        h.push("");
        h.push("   \r\n");
        h.push("ls");
        h.push("ls");
        h.push("  ls  ");
        h.push("pwd");
        h.push("ls");
        assert_eq!(h.entries(), &["ls", "pwd", "ls"]);
    }

    #[test]
    fn bounded_to_max_entries() {
        let mut h = History::default();
        for i in 0..(MAX_ENTRIES + 50) {
            h.push(&format!("cmd {}", i));
        }
        assert_eq!(h.entries().len(), MAX_ENTRIES);
        assert_eq!(h.entries().first().map(|s| s.as_str()), Some("cmd 50"));
        assert_eq!(
            h.entries().last().map(|s| s.as_str()),
            Some(&format!("cmd {}", MAX_ENTRIES + 49)[..])
        );
    }

    #[test]
    fn search_case_insensitive_and_empty_query() {
        let mut h = History::default();
        h.push("cargo test");
        h.push("git status");
        h.push("Cargo build --release");

        assert_eq!(
            h.search("cargo"),
            vec!["cargo test", "Cargo build --release"]
        );
        assert_eq!(h.search("STATUS"), vec!["git status"]);
        assert_eq!(h.search("nonexistent"), Vec::<&str>::new());
        assert_eq!(
            h.search(""),
            vec!["cargo test", "git status", "Cargo build --release"]
        );
    }

    #[test]
    fn save_and_load_round_trip() {
        let path = temp_history_path("roundtrip");
        let mut h = History::load_from(&path);
        assert!(h.entries().is_empty());

        h.push("echo one");
        h.push("echo one");
        h.push("echo two");
        h.save();

        let loaded = History::load_from(&path);
        assert_eq!(loaded.entries(), &["echo one", "echo two"]);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn load_trims_and_bounds_existing_file() {
        let path = temp_history_path("bounds");
        let mut content = String::new();
        for i in 0..(MAX_ENTRIES + 10) {
            content.push_str(&format!("line {}\r\n", i));
        }
        let last_expected = format!("line {}", MAX_ENTRIES + 9);
        content.push_str(&format!("{}\r\n", last_expected));
        content.push_str("\r\n");
        fs::write(&path, content).unwrap();

        let loaded = History::load_from(&path);
        assert_eq!(loaded.entries().len(), MAX_ENTRIES);
        assert_eq!(loaded.entries().first().map(|s| s.as_str()), Some("line 10"));
        assert_eq!(
            loaded.entries().last().map(|s| s.as_str()),
            Some(last_expected.as_str())
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn pure_helpers_push_dedup_and_cap() {
        let mut entries = Vec::new();
        assert!(!push_history_dedup(&mut entries, "   "));
        assert!(push_history_dedup(&mut entries, "echo a"));
        assert!(!push_history_dedup(&mut entries, "  echo a "));
        assert!(push_history_dedup(&mut entries, "echo b"));
        assert!(push_history_dedup(&mut entries, "echo c"));
        assert_eq!(entries, vec!["echo a", "echo b", "echo c"]);

        assert!(!history_cap(&mut entries, 5));
        assert!(history_cap(&mut entries, 2));
        assert_eq!(entries, vec!["echo b", "echo c"]);
    }

    #[test]
    fn push_and_append_persists_immediately_and_caps() {
        let path = temp_history_path("append");
        let mut h = History::load_from(&path);

        h.push_and_append("first");
        h.push_and_append("first");
        h.push_and_append("second");
        let reloaded = History::load_from(&path);
        assert_eq!(reloaded.entries(), &["first", "second"]);

        for i in 0..MAX_ENTRIES {
            h.push_and_append(&format!("c{}", i));
        }
        let reloaded = History::load_from(&path);
        assert_eq!(reloaded.entries().len(), MAX_ENTRIES);
        assert_eq!(
            reloaded.entries().last().map(|s| s.as_str()),
            Some(&format!("c{}", MAX_ENTRIES - 1)[..])
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn default_history_path_ends_with_sh_history() {
        let path = default_history_path();
        assert!(
            path.ends_with(Path::new(".config").join("ferris-bar").join("sh-history.txt")),
            "unexpected path: {:?}",
            path
        );
    }
}
