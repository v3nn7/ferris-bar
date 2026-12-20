//! Bookmarks model, store, search, and INI persistence for Ferris Files.
//!
//! Pure `std` implementation (Rust edition 2021) with no external crates.

use std::fmt::Write as _;

/// A single saved folder bookmark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bookmark {
    pub label: String,
    pub path: String,
    pub icon: Option<String>,
}

impl Bookmark {
    /// Creates a new bookmark with no custom icon.
    pub fn new(label: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            path: path.into(),
            icon: None,
        }
    }

    /// Attaches an optional icon identifier (e.g. glyph name or emoji).
    pub fn with_icon(mut self, icon: impl Into<String>) -> Self {
        let icon = icon.into();
        self.icon = if icon.is_empty() { None } else { Some(icon) };
        self
    }

    /// Returns the canonical comparison key for this bookmark's path.
    pub fn normalized_path(&self) -> String {
        normalize_path(&self.path)
    }
}

/// Normalizes a path string for deduplication and lookup.
///
/// - Trims surrounding whitespace
/// - Replaces `/` with `\`
/// - Strips trailing `\` except for drive roots (`C:\`) or single root (`\`)
/// - Lowercases for Windows case-insensitive comparison
pub fn normalize_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut s = trimmed.replace('/', "\\");
    while s.len() > 1 && s.ends_with('\\') {
        let bytes = s.as_bytes();
        // Keep trailing slash for Windows drive roots like "C:\"
        if s.len() == 3 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
            break;
        }
        s.pop();
    }
    s.to_lowercase()
}

/// Extracts a fallback label from a path when an INI entry omits `label`.
fn basename_from_path(path: &str) -> String {
    let trimmed = path.trim().trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        return path.trim().to_string();
    }
    trimmed
        .rsplit(['\\', '/'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(trimmed)
        .to_string()
}

fn escape_ini_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_ini_value(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Ordered collection of unique folder bookmarks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BookmarkStore {
    items: Vec<Bookmark>,
}

impl BookmarkStore {
    /// Creates an empty bookmark store.
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Returns the number of stored bookmarks.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if there are no bookmarks.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns a slice of all bookmarks in display order.
    pub fn items(&self) -> &[Bookmark] {
        &self.items
    }

    /// Returns a bookmark by index.
    pub fn get(&self, index: usize) -> Option<&Bookmark> {
        self.items.get(index)
    }

    /// Removes all bookmarks.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Finds the index of a bookmark matching `path` (normalized, case-insensitive).
    pub fn find_index(&self, path: &str) -> Option<usize> {
        let target = normalize_path(path);
        if target.is_empty() {
            return None;
        }
        self.items
            .iter()
            .position(|b| normalize_path(&b.path) == target)
    }

    /// Returns `true` if a bookmark for `path` exists.
    pub fn contains(&self, path: &str) -> bool {
        self.find_index(path).is_some()
    }

    /// Adds a bookmark if its path is non-empty and not already present.
    ///
    /// Returns `true` if inserted, `false` if empty or duplicate.
    pub fn add(&mut self, bookmark: Bookmark) -> bool {
        let norm = normalize_path(&bookmark.path);
        if norm.is_empty() || self.items.iter().any(|b| normalize_path(&b.path) == norm) {
            return false;
        }
        self.items.push(bookmark);
        true
    }

    /// Convenience helper to add a bookmark from `label` and `path`.
    pub fn add_path(&mut self, label: impl Into<String>, path: impl Into<String>) -> bool {
        self.add(Bookmark::new(label, path))
    }

    /// Removes and returns the bookmark matching `path`, if present.
    pub fn remove(&mut self, path: &str) -> Option<Bookmark> {
        let idx = self.find_index(path)?;
        Some(self.items.remove(idx))
    }

    /// Removes and returns the bookmark at `index`, if in bounds.
    pub fn remove_at(&mut self, index: usize) -> Option<Bookmark> {
        if index < self.items.len() {
            Some(self.items.remove(index))
        } else {
            None
        }
    }

    /// Moves the bookmark at index `from` to index `to`.
    ///
    /// Returns `false` if either index is out of bounds.
    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        if from >= self.items.len() || to >= self.items.len() {
            return false;
        }
        if from == to {
            return true;
        }
        let item = self.items.remove(from);
        self.items.insert(to, item);
        true
    }

    /// Toggles a bookmark by path.
    ///
    /// Removes it and returns `false` if already present; otherwise adds it and returns `true`.
    /// Returns `false` without modifying the store if `path` is empty.
    pub fn toggle(&mut self, label: impl Into<String>, path: impl Into<String>) -> bool {
        let path = path.into();
        if normalize_path(&path).is_empty() {
            return false;
        }
        if self.remove(&path).is_some() {
            false
        } else {
            self.items.push(Bookmark::new(label, path));
            true
        }
    }

    /// Searches bookmarks using a case-insensitive substring match against label, path, and icon.
    ///
    /// An empty or whitespace-only query returns all bookmarks.
    pub fn search(&self, query: &str) -> Vec<&Bookmark> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return self.items.iter().collect();
        }
        self.items
            .iter()
            .filter(|b| {
                b.label.to_lowercase().contains(&q)
                    || b.path.to_lowercase().contains(&q)
                    || b.icon
                        .as_deref()
                        .map(|i| i.to_lowercase().contains(&q))
                        .unwrap_or(false)
            })
            .collect()
    }

    /// Serializes all bookmarks into an INI-formatted string.
    pub fn to_ini(&self) -> String {
        let mut out = String::new();
        for (idx, b) in self.items.iter().enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            out.push_str("[bookmark]\n");
            let _ = writeln!(out, "label={}", escape_ini_value(&b.label));
            let _ = writeln!(out, "path={}", escape_ini_value(&b.path));
            if let Some(icon) = &b.icon {
                let _ = writeln!(out, "icon={}", escape_ini_value(icon));
            }
        }
        out
    }

    /// Parses bookmarks from an INI-formatted string.
    ///
    /// Tolerates blank lines, `;`/`#` comments, UTF-8 BOM, unknown sections/keys,
    /// and missing `label` (falls back to path basename). Entries with empty or
    /// duplicate paths are skipped.
    pub fn from_ini(text: &str) -> Self {
        let mut store = Self::new();
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);

        let mut in_bookmark = false;
        let mut cur_label: Option<String> = None;
        let mut cur_path: Option<String> = None;
        let mut cur_icon: Option<String> = None;

        let flush = |store: &mut BookmarkStore,
                     label: &mut Option<String>,
                     path: &mut Option<String>,
                     icon: &mut Option<String>| {
            let l = label.take();
            let p = path.take();
            let i = icon.take();
            if let Some(p_val) = p {
                if !normalize_path(&p_val).is_empty() {
                    let final_label = l
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| basename_from_path(&p_val));
                    let mut bm = Bookmark::new(final_label, p_val);
                    if let Some(ic) = i.filter(|s| !s.is_empty()) {
                        bm = bm.with_icon(ic);
                    }
                    store.add(bm);
                }
            }
        };

        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                if in_bookmark {
                    flush(&mut store, &mut cur_label, &mut cur_path, &mut cur_icon);
                }
                let section = line[1..line.len() - 1].trim().to_ascii_lowercase();
                in_bookmark = section == "bookmark"
                    || section.starts_with("bookmark.")
                    || section.starts_with("bookmarks.");
                continue;
            }
            if !in_bookmark {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let key = k.trim().to_ascii_lowercase();
                let val = unescape_ini_value(v.trim());
                match key.as_str() {
                    "label" | "name" => cur_label = Some(val),
                    "path" => cur_path = Some(val),
                    "icon" => cur_icon = Some(val),
                    _ => {}
                }
            }
        }

        if in_bookmark {
            flush(&mut store, &mut cur_label, &mut cur_path, &mut cur_icon);
        }

        store
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_and_deduplicate_case_and_slashes() {
        let mut store = BookmarkStore::new();
        assert!(store.is_empty());

        assert!(store.add(Bookmark::new("Docs", r"C:\Users\V\Documents\")));
        assert!(!store.add(Bookmark::new("Duplicate", "c:/users/v/documents")));
        assert!(!store.add(Bookmark::new("Empty", "   ")));

        assert_eq!(store.len(), 1);
        assert!(store.contains(r"C:\users\v\DOCUMENTS"));
        assert!(store.contains("C:/Users/V/Documents/"));
        assert!(!store.contains(r"C:\Users\V\Downloads"));
    }

    #[test]
    fn drive_root_normalization() {
        assert_eq!(normalize_path("C:/"), r"c:\");
        assert_eq!(normalize_path(r"C:\\\"), r"c:\");
        assert_eq!(normalize_path(r"D:\Projects\"), r"d:\projects");
        assert_eq!(normalize_path("   "), "");
    }

    #[test]
    fn remove_and_remove_at() {
        let mut store = BookmarkStore::new();
        store.add_path("A", r"C:\A");
        store.add_path("B", r"C:\B");
        store.add_path("C", r"C:\C");

        let removed = store.remove("c:/b/");
        assert_eq!(removed, Some(Bookmark::new("B", r"C:\B")));
        assert_eq!(store.len(), 2);
        assert!(store.remove(r"C:\Missing").is_none());

        let first = store.remove_at(0);
        assert_eq!(first, Some(Bookmark::new("A", r"C:\A")));
        assert!(store.remove_at(5).is_none());
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn move_item_reorders_and_checks_bounds() {
        let mut store = BookmarkStore::new();
        store.add_path("One", r"C:\1");
        store.add_path("Two", r"C:\2");
        store.add_path("Three", r"C:\3");

        assert!(store.move_item(2, 0));
        let labels: Vec<&str> = store.items().iter().map(|b| b.label.as_str()).collect();
        assert_eq!(labels, vec!["Three", "One", "Two"]);

        assert!(store.move_item(0, 2));
        let labels: Vec<&str> = store.items().iter().map(|b| b.label.as_str()).collect();
        assert_eq!(labels, vec!["One", "Two", "Three"]);

        assert!(store.move_item(1, 1));
        assert!(!store.move_item(0, 3));
        assert!(!store.move_item(3, 0));
    }

    #[test]
    fn toggle_adds_and_removes() {
        let mut store = BookmarkStore::new();
        assert!(store.toggle("Music", r"C:\Music"));
        assert_eq!(store.len(), 1);
        assert!(store.contains(r"C:\Music"));

        assert!(!store.toggle("Music", "c:/music/"));
        assert!(store.is_empty());

        assert!(!store.toggle("Blank", "  "));
        assert!(store.is_empty());
    }

    #[test]
    fn search_matches_label_path_and_icon() {
        let mut store = BookmarkStore::new();
        store.add(Bookmark::new("Projekty", r"D:\Work\Rust").with_icon("code"));
        store.add(Bookmark::new("Pobrane", r"C:\Users\V\Downloads").with_icon("down"));
        store.add(Bookmark::new("Zdjęcia", r"E:\Photos\2026"));

        assert_eq!(store.search("").len(), 3);
        assert_eq!(store.search("   ").len(), 3);

        let by_label = store.search("proj");
        assert_eq!(by_label.len(), 1);
        assert_eq!(by_label[0].label, "Projekty");

        let by_path = store.search("downloads");
        assert_eq!(by_path.len(), 1);
        assert_eq!(by_path[0].label, "Pobrane");

        let by_icon = store.search("CODE");
        assert_eq!(by_icon.len(), 1);
        assert_eq!(by_icon[0].label, "Projekty");

        assert!(store.search("nieistnieje").is_empty());
    }

    #[test]
    fn ini_roundtrip_preserves_windows_paths_and_special_chars() {
        let mut store = BookmarkStore::new();
        store.add(Bookmark::new("Home", r"C:\Users\v3nn7").with_icon("home"));
        store.add(Bookmark::new("Notes\t2026", r"D:\Docs\Line 1\Line 2"));
        store.add(Bookmark::new("Root", r"C:\"));

        let ini = store.to_ini();
        let parsed = BookmarkStore::from_ini(&ini);
        assert_eq!(parsed, store);
    }

    #[test]
    fn ini_parse_handles_comments_bom_sections_and_dedup() {
        let raw = "\u{feff}# header comment\n\
                   ; another comment\n\
                   [other]\n\
                   path=C:\\Ignored\n\
                   \n\
                   [bookmark.0]\n\
                   path=C:\\\\Users\\\\V\\\\Desktop\n\
                   \n\
                   [Bookmark]\n\
                   name=Pulpit dup\n\
                   path=c:/users/v/desktop/\n\
                   \n\
                   [bookmarks.2]\n\
                   label=Music\n\
                   path=D:\\\\Music\n\
                   icon=music\n\
                   unknown_key=ignored\n";

        let store = BookmarkStore::from_ini(raw);
        assert_eq!(store.len(), 2);
        assert_eq!(store.get(0).unwrap().label, "Desktop");
        assert_eq!(store.get(0).unwrap().path, r"C:\Users\V\Desktop");
        assert_eq!(store.get(1).unwrap().label, "Music");
        assert_eq!(store.get(1).unwrap().icon.as_deref(), Some("music"));
    }

    #[test]
    fn ini_empty_store_and_whitespace() {
        let store = BookmarkStore::new();
        assert_eq!(store.to_ini(), "");
        assert!(BookmarkStore::from_ini("").is_empty());
        assert!(BookmarkStore::from_ini("  \n# only comment\n").is_empty());
    }
}
