use std::fs;
use std::path::{Path, PathBuf};

const MAX_ENTRIES: usize = 2000;
const HISTORY_PATH: &str = r"C:\Users\v3nn7\.config\ferris-bar\ferris-sh-history.txt";

#[derive(Debug, Clone)]
pub struct History {
    entries: Vec<String>,
    path: PathBuf,
}

impl Default for History {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            path: PathBuf::from(HISTORY_PATH),
        }
    }
}

impl History {
    /// Loads shell history from the default history file.
    pub fn load() -> Self {
        Self::load_from(Path::new(HISTORY_PATH))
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
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return;
        }
        if self.entries.last().map(|s| s.as_str()) == Some(trimmed) {
            return;
        }
        self.entries.push(trimmed.to_string());
        if self.entries.len() > MAX_ENTRIES {
            let excess = self.entries.len() - MAX_ENTRIES;
            self.entries.drain(0..excess);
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
        content.push_str("line 2009\r\n");
        content.push_str("\r\n");
        fs::write(&path, content).unwrap();

        let loaded = History::load_from(&path);
        assert_eq!(loaded.entries().len(), MAX_ENTRIES);
        assert_eq!(loaded.entries().first().map(|s| s.as_str()), Some("line 10"));
        assert_eq!(
            loaded.entries().last().map(|s| s.as_str()),
            Some("line 2009")
        );

        let _ = fs::remove_file(&path);
    }
}
