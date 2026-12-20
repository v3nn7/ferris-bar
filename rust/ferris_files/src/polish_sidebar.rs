//! Collapsible Quick Access & Drives sidebar state and `sidebar.ini` persistence.
//!
//! Zero external dependencies; edition 2021.

use std::fs;
use std::io;
use std::path::Path;

/// Canonical section identifier for the Quick Access section.
pub const SECTION_QUICK_ACCESS: &str = "quick_access";

/// Canonical section identifier for the Drives section.
pub const SECTION_DRIVES: &str = "drives";

/// Default filename for persisted sidebar state and pinned folders.
pub const SIDEBAR_INI_NAME: &str = "sidebar.ini";

/// A single pinned folder entry persisted in `sidebar.ini`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidebarPin {
    pub label: String,
    pub path: String,
}

impl SidebarPin {
    /// Creates a new pin, falling back to the path's leaf name when `label` is blank.
    pub fn new(path: impl Into<String>, label: impl Into<String>) -> Self {
        let path = normalize_path(&path.into());
        let raw_label = label.into();
        let trimmed = raw_label.trim();
        let label = if trimmed.is_empty() {
            leaf_name(&path).to_string()
        } else {
            trimmed.to_string()
        };
        Self { label, path }
    }
}

/// A collapsible section in the file manager sidebar (e.g. Quick Access or Drives).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidebarSection {
    pub id: String,
    pub title: String,
    pub collapsed: bool,
    pub items: Vec<SidebarPin>,
}

impl SidebarSection {
    /// Creates an expanded sidebar section with the given identifier, display title, and items.
    pub fn new(id: impl Into<String>, title: impl Into<String>, items: Vec<SidebarPin>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            collapsed: false,
            items,
        }
    }

    /// Returns the default Polish Quick Access section.
    pub fn quick_access(items: Vec<SidebarPin>) -> Self {
        Self::new(SECTION_QUICK_ACCESS, "Szybki dostęp", items)
    }

    /// Returns the default Polish Drives section.
    pub fn drives(items: Vec<SidebarPin>) -> Self {
        Self::new(SECTION_DRIVES, "Ten komputer", items)
    }

    /// Returns `true` when the section is currently expanded and its items are visible.
    pub fn is_expanded(&self) -> bool {
        !self.collapsed
    }

    /// Returns the visible items (empty slice when collapsed).
    pub fn visible_items(&self) -> &[SidebarPin] {
        if self.collapsed {
            &[]
        } else {
            &self.items
        }
    }
}

/// Toggles the collapsed state of a section and returns the new `collapsed` value.
pub fn toggle_section(section: &mut SidebarSection) -> bool {
    section.collapsed = !section.collapsed;
    section.collapsed
}

/// Toggles a section by `id` inside a slice of sections.
///
/// Returns `Some(new_collapsed)` if a matching section was found, or `None` otherwise.
pub fn toggle_section_by_id(sections: &mut [SidebarSection], id: &str) -> Option<bool> {
    let sec = sections.iter_mut().find(|s| s.id == id)?;
    Some(toggle_section(sec))
}

/// Adds a pinned folder if no pin with the same normalized path exists (case-insensitive).
///
/// Returns `true` if a new pin was inserted, or `false` if the path was empty or already pinned.
pub fn add_pin(pins: &mut Vec<SidebarPin>, path: &str, label: &str) -> bool {
    let norm = normalize_path(path);
    if norm.is_empty() {
        return false;
    }
    if pins.iter().any(|p| path_eq_ci(&p.path, &norm)) {
        return false;
    }
    pins.push(SidebarPin::new(norm, label));
    true
}

/// Removes any pinned folder matching `path` (normalized, case-insensitive).
///
/// Returns `true` if a pin was removed, or `false` if no matching pin existed.
pub fn remove_pin(pins: &mut Vec<SidebarPin>, path: &str) -> bool {
    let norm = normalize_path(path);
    if norm.is_empty() {
        return false;
    }
    let before = pins.len();
    pins.retain(|p| !path_eq_ci(&p.path, &norm));
    pins.len() != before
}

/// Returns `true` if `path` is currently present in `pins` (normalized, case-insensitive).
pub fn is_pinned(pins: &[SidebarPin], path: &str) -> bool {
    let norm = normalize_path(path);
    !norm.is_empty() && pins.iter().any(|p| path_eq_ci(&p.path, &norm))
}

/// Serializes pinned folders to the `sidebar.ini` text format (`[pins]`).
///
/// Each entry is stored as `entry=<path>|<label>`, with control characters and
/// backslashes/pipes escaped so round-trips are lossless.
pub fn serialize_pins(pins: &[SidebarPin]) -> String {
    let mut out = String::from("[pins]\n");
    for pin in pins {
        let norm = normalize_path(&pin.path);
        if norm.is_empty() {
            continue;
        }
        let label = if pin.label.trim().is_empty() {
            leaf_name(&norm)
        } else {
            pin.label.trim()
        };
        out.push_str("entry=");
        out.push_str(&escape_value(&norm));
        out.push('|');
        out.push_str(&escape_value(label));
        out.push('\n');
    }
    out
}

/// Parses pinned folders from `sidebar.ini` text.
///
/// Reads entries inside the `[pins]` section (ignoring comments `;`/`#`, blank lines,
/// and other sections such as `[collapsed]`). Deduplicates paths case-insensitively
/// while preserving insertion order.
pub fn parse_pins(ini: &str) -> Vec<SidebarPin> {
    let mut pins = Vec::new();
    let mut in_pins = false;

    for raw_line in ini.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(section) = parse_section_header(line) {
            in_pins = section.eq_ignore_ascii_case("pins");
            continue;
        }
        if !in_pins {
            continue;
        }

        let payload = if let Some(rest) = line.strip_prefix("entry=") {
            rest.trim()
        } else if let Some(rest) = line.strip_prefix("pin=") {
            rest.trim()
        } else {
            line
        };

        if let Some((esc_path, esc_label)) = split_unescaped_pipe(payload) {
            let path = unescape_value(esc_path.trim());
            let label = unescape_value(esc_label.trim());
            add_pin(&mut pins, &path, &label);
        } else {
            let path = unescape_value(payload);
            add_pin(&mut pins, &path, "");
        }
    }

    pins
}

/// Serializes both pinned folders (`[pins]`) and section collapse states (`[collapsed]`).
pub fn serialize_sidebar_ini(sections: &[SidebarSection], pins: &[SidebarPin]) -> String {
    let mut out = serialize_pins(pins);
    out.push('\n');
    out.push_str("[collapsed]\n");
    for sec in sections {
        let id = sec.id.trim();
        if id.is_empty() {
            continue;
        }
        out.push_str(id);
        out.push('=');
        out.push_str(if sec.collapsed { "true" } else { "false" });
        out.push('\n');
    }
    out
}

/// Parses `[collapsed]` entries from `sidebar.ini` and applies them to matching sections.
///
/// Returns the parsed pins from `[pins]`.
pub fn apply_sidebar_ini(sections: &mut [SidebarSection], ini: &str) -> Vec<SidebarPin> {
    let mut in_collapsed = false;
    for raw_line in ini.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(header) = parse_section_header(line) {
            in_collapsed = header.eq_ignore_ascii_case("collapsed");
            continue;
        }
        if !in_collapsed {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let id = k.trim();
            let collapsed = parse_bool(v.trim());
            if let Some(sec) = sections.iter_mut().find(|s| s.id == id) {
                sec.collapsed = collapsed;
            }
        }
    }
    parse_pins(ini)
}

/// Loads `sidebar.ini` from disk, returning empty pins if the file does not exist.
pub fn load_pins_file(path: &Path) -> io::Result<Vec<SidebarPin>> {
    match fs::read_to_string(path) {
        Ok(content) => Ok(parse_pins(&content)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(err) => Err(err),
    }
}

/// Saves pinned folders to `sidebar.ini` on disk, creating parent directories if needed.
pub fn save_pins_file(path: &Path, pins: &[SidebarPin]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(path, serialize_pins(pins))
}

fn parse_section_header(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('[')?;
    let name = rest.strip_suffix(']')?;
    Some(name.trim())
}

fn parse_bool(val: &str) -> bool {
    matches!(
        val.to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn normalize_path(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"').trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let replaced = trimmed.replace('/', "\\");
    // Preserve drive roots like "C:\"
    if replaced.len() == 2 && replaced.as_bytes()[1] == b':' {
        let mut s = replaced;
        s.push('\\');
        return s;
    }
    if replaced.len() == 3 && replaced.as_bytes()[1] == b':' && replaced.ends_with('\\') {
        return replaced;
    }
    replaced.trim_end_matches('\\').to_string()
}

fn path_eq_ci(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn leaf_name(path: &str) -> &str {
    let trimmed = path.trim_end_matches('\\');
    if trimmed.len() == 2 && trimmed.as_bytes()[1] == b':' {
        return path;
    }
    trimmed.rsplit('\\').next().unwrap_or(path)
}

fn escape_value(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\|"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_value(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('|') => out.push('|'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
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

fn split_unescaped_pipe(s: &str) -> Option<(&str, &str)> {
    let mut escaped = false;
    for (idx, ch) in s.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
        } else if ch == '|' {
            return Some((&s[..idx], &s[idx + 1..]));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_section_flips_state_and_visibility() {
        let items = vec![SidebarPin::new(r"C:\Users\demo\Desktop", "Pulpit")];
        let mut qa = SidebarSection::quick_access(items);
        assert!(qa.is_expanded());
        assert_eq!(qa.visible_items().len(), 1);

        assert!(toggle_section(&mut qa));
        assert!(!qa.is_expanded());
        assert!(qa.visible_items().is_empty());

        assert!(!toggle_section(&mut qa));
        assert!(qa.is_expanded());
        assert_eq!(qa.visible_items().len(), 1);
    }

    #[test]
    fn toggle_section_by_id_targets_matching_section() {
        let mut sections = vec![
            SidebarSection::quick_access(vec![]),
            SidebarSection::drives(vec![]),
        ];
        assert_eq!(toggle_section_by_id(&mut sections, SECTION_DRIVES), Some(true));
        assert!(!sections[0].collapsed);
        assert!(sections[1].collapsed);
        assert_eq!(toggle_section_by_id(&mut sections, "missing"), None);
    }

    #[test]
    fn add_and_remove_pin_are_case_insensitive_and_normalized() {
        let mut pins = Vec::new();
        assert!(add_pin(&mut pins, r" C:/Users/Demo/Projects\ ", "Projekty"));
        assert_eq!(pins.len(), 1);
        assert_eq!(pins[0].path, r"C:\Users\Demo\Projects");
        assert_eq!(pins[0].label, "Projekty");

        // Duplicate with different casing/slashes should be rejected
        assert!(!add_pin(&mut pins, r"c:\users\demo\projects", "Dup"));
        assert!(!add_pin(&mut pins, "   ", "Empty"));
        assert_eq!(pins.len(), 1);
        assert!(is_pinned(&pins, r"C:/USERS/demo/projects/"));

        assert!(remove_pin(&mut pins, r"c:\users\demo\PROJECTS\"));
        assert!(pins.is_empty());
        assert!(!remove_pin(&mut pins, r"C:\Users\Demo\Projects"));
    }

    #[test]
    fn add_pin_defaults_label_to_leaf_name_or_drive_root() {
        let mut pins = Vec::new();
        assert!(add_pin(&mut pins, r"C:\Users\Demo\Downloads", ""));
        assert!(add_pin(&mut pins, "D:", ""));
        assert_eq!(pins[0].label, "Downloads");
        assert_eq!(pins[1].path, r"D:\");
        assert_eq!(pins[1].label, r"D:\");
    }

    #[test]
    fn serialize_and_parse_pins_round_trip() {
        let mut pins = Vec::new();
        add_pin(&mut pins, r"C:\Users\Demo\Desktop", "Pulpit");
        add_pin(&mut pins, r"E:\Work|2026\Notes", "Notatki | ważne");
        add_pin(&mut pins, r"D:\", "Dysk D");

        let ini = serialize_pins(&pins);
        assert!(ini.starts_with("[pins]\n"));
        let parsed = parse_pins(&ini);
        assert_eq!(parsed, pins);
    }

    #[test]
    fn parse_pins_ignores_comments_other_sections_and_duplicates() {
        let ini = "\
; header comment
[collapsed]
quick_access=true
entry=C:\\Ignored\\Path|Ignored

[pins]
# pinned items
entry=C:\\Users\\Demo\\Music|Muzyka
entry=c:/users/demo/music/|Duplicate
pin=C:\\Users\\Demo\\Videos|Filmy
C:\\Users\\Demo\\Pictures
";
        let parsed = parse_pins(ini);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].path, r"C:\Users\Demo\Music");
        assert_eq!(parsed[0].label, "Muzyka");
        assert_eq!(parsed[1].path, r"C:\Users\Demo\Videos");
        assert_eq!(parsed[1].label, "Filmy");
        assert_eq!(parsed[2].path, r"C:\Users\Demo\Pictures");
        assert_eq!(parsed[2].label, "Pictures");
    }

    #[test]
    fn serialize_and_apply_sidebar_ini_restores_collapsed_and_pins() {
        let mut sections = vec![
            SidebarSection::quick_access(vec![]),
            SidebarSection::drives(vec![]),
        ];
        sections[1].collapsed = true;

        let pins = vec![SidebarPin::new(r"C:\Projects", "Projekty")];
        let ini = serialize_sidebar_ini(&sections, &pins);

        let mut restored = vec![
            SidebarSection::quick_access(vec![]),
            SidebarSection::drives(vec![]),
        ];
        let restored_pins = apply_sidebar_ini(&mut restored, &ini);

        assert!(!restored[0].collapsed);
        assert!(restored[1].collapsed);
        assert_eq!(restored_pins, pins);
    }

    #[test]
    fn file_load_missing_returns_empty_and_save_round_trips() {
        let path = std::env::temp_dir().join(format!(
            "ferris_sidebar_test_{}.ini",
            std::process::id()
        ));
        let _ = fs::remove_file(&path);

        assert!(load_pins_file(&path).unwrap().is_empty());

        let pins = vec![SidebarPin::new(r"C:\Temp\Docs", "Dokumenty")];
        save_pins_file(&path, &pins).unwrap();
        let loaded = load_pins_file(&path).unwrap();
        assert_eq!(loaded, pins);

        let _ = fs::remove_file(&path);
    }
}
