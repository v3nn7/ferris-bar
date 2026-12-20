//! "+ Nowy" dropdown templates and safe, collision-free default filename
//! generation for `ferris_files`.
//!
//! Pure `std` module (edition 2021) providing:
//! - [`NewItemKind`] and [`NewItemTemplate`] for the 6 standard templates:
//!   Folder, Plik tekstowy, Skrypt PowerShell, Plik Rust, JSON, and Markdown.
//! - Windows-safe base name sanitization (forbidden characters, control chars,
//!   trailing dots/spaces, and reserved device names).
//! - Collision-free filename generation via predicate, case-insensitive entry
//!   slice, or filesystem directory inspection.
//! - Race-safe creation on disk using `create_dir` / `create_new(true)`.

use std::collections::HashSet;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// First Win32 command ID reserved for the "+ Nowy" dropdown menu items.
pub const NEW_MENU_ID_BASE: u16 = 4100;

/// Maximum collision suffix attempts before falling back or returning an error.
const MAX_COLLISION_ATTEMPTS: u32 = 10_000;

/// Fallback base name used when sanitization leaves an empty string.
const FALLBACK_BASE_NAME: &str = "Nowy element";

/// Supported item templates shown in the "+ Nowy" dropdown menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NewItemKind {
    /// Empty directory (`Nowy folder`).
    Folder,
    /// Plain UTF-8 text file (`.txt`).
    TextFile,
    /// PowerShell script (`.ps1`).
    PowerShellScript,
    /// Rust source file (`.rs`).
    RustFile,
    /// JSON document (`.json`).
    JsonFile,
    /// Markdown document (`.md`).
    MarkdownFile,
}

impl NewItemKind {
    /// All templates in "+ Nowy" dropdown presentation order.
    pub const ALL: [NewItemKind; 6] = [
        NewItemKind::Folder,
        NewItemKind::TextFile,
        NewItemKind::PowerShellScript,
        NewItemKind::RustFile,
        NewItemKind::JsonFile,
        NewItemKind::MarkdownFile,
    ];

    /// Returns `true` if this template creates a directory rather than a file.
    pub fn is_folder(self) -> bool {
        matches!(self, NewItemKind::Folder)
    }

    /// Polish display label used in the "+ Nowy" dropdown menu.
    pub fn label(self) -> &'static str {
        match self {
            NewItemKind::Folder => "Folder",
            NewItemKind::TextFile => "Plik tekstowy",
            NewItemKind::PowerShellScript => "Skrypt PowerShell",
            NewItemKind::RustFile => "Plik Rust",
            NewItemKind::JsonFile => "JSON",
            NewItemKind::MarkdownFile => "Markdown",
        }
    }

    /// Default filename stem (without extension).
    pub fn base_name(self) -> &'static str {
        match self {
            NewItemKind::Folder => "Nowy folder",
            NewItemKind::TextFile => "Nowy dokument",
            NewItemKind::PowerShellScript => "Nowy skrypt",
            NewItemKind::RustFile => "nowy_plik",
            NewItemKind::JsonFile => "dane",
            NewItemKind::MarkdownFile => "notatka",
        }
    }

    /// Default file extension without leading dot, or `None` for folders.
    pub fn extension(self) -> Option<&'static str> {
        match self {
            NewItemKind::Folder => None,
            NewItemKind::TextFile => Some("txt"),
            NewItemKind::PowerShellScript => Some("ps1"),
            NewItemKind::RustFile => Some("rs"),
            NewItemKind::JsonFile => Some("json"),
            NewItemKind::MarkdownFile => Some("md"),
        }
    }

    /// Default filename including extension when applicable.
    pub fn default_filename(self) -> String {
        format_filename(self.base_name(), self.extension())
    }

    /// Default UTF-8 starter content written into newly created files.
    /// Returns an empty string for folders and plain text files.
    pub fn default_content(self) -> &'static str {
        match self {
            NewItemKind::Folder => "",
            NewItemKind::TextFile => "",
            NewItemKind::PowerShellScript => {
                "#requires -Version 5.1\n\
                 Set-StrictMode -Version Latest\n\
                 $ErrorActionPreference = 'Stop'\n"
            }
            NewItemKind::RustFile => {
                "fn main() {\n\
                 \x20   println!(\"Hello, world!\");\n\
                 }\n"
            }
            NewItemKind::JsonFile => "{\n}\n",
            NewItemKind::MarkdownFile => "# Tytuł\n\n",
        }
    }

    /// Keyboard shortcut hint shown next to the menu item, if any.
    pub fn shortcut_hint(self) -> &'static str {
        match self {
            NewItemKind::Folder => "Ctrl+Shift+N",
            _ => "",
        }
    }

    /// Stable Win32 menu command ID for this template.
    pub fn menu_id(self) -> u16 {
        let offset = match self {
            NewItemKind::Folder => 0,
            NewItemKind::TextFile => 1,
            NewItemKind::PowerShellScript => 2,
            NewItemKind::RustFile => 3,
            NewItemKind::JsonFile => 4,
            NewItemKind::MarkdownFile => 5,
        };
        NEW_MENU_ID_BASE + offset
    }

    /// Resolves a [`NewItemKind`] from its Win32 menu command ID.
    pub fn from_menu_id(id: u16) -> Option<Self> {
        let offset = id.checked_sub(NEW_MENU_ID_BASE)?;
        match offset {
            0 => Some(NewItemKind::Folder),
            1 => Some(NewItemKind::TextFile),
            2 => Some(NewItemKind::PowerShellScript),
            3 => Some(NewItemKind::RustFile),
            4 => Some(NewItemKind::JsonFile),
            5 => Some(NewItemKind::MarkdownFile),
            _ => None,
        }
    }

    /// Looks up a file template by extension (case-insensitive, optional leading dot).
    pub fn from_extension(ext: &str) -> Option<Self> {
        let normalized = normalize_extension(Some(ext))?;
        match normalized.to_ascii_lowercase().as_str() {
            "txt" => Some(NewItemKind::TextFile),
            "ps1" => Some(NewItemKind::PowerShellScript),
            "rs" => Some(NewItemKind::RustFile),
            "json" => Some(NewItemKind::JsonFile),
            "md" | "markdown" => Some(NewItemKind::MarkdownFile),
            _ => None,
        }
    }

    /// Builds the full [`NewItemTemplate`] metadata record for this kind.
    pub fn template(self) -> NewItemTemplate {
        NewItemTemplate {
            kind: self,
            label: self.label(),
            base_name: self.base_name(),
            extension: self.extension(),
            is_folder: self.is_folder(),
            default_content: self.default_content(),
            menu_id: self.menu_id(),
            shortcut_hint: self.shortcut_hint(),
        }
    }
}

impl fmt::Display for NewItemKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Complete descriptor for one entry in the "+ Nowy" dropdown menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewItemTemplate {
    pub kind: NewItemKind,
    pub label: &'static str,
    pub base_name: &'static str,
    pub extension: Option<&'static str>,
    pub is_folder: bool,
    pub default_content: &'static str,
    pub menu_id: u16,
    pub shortcut_hint: &'static str,
}

impl NewItemTemplate {
    /// Returns the default filename without checking for collisions.
    pub fn default_filename(&self) -> String {
        format_filename(self.base_name, self.extension)
    }

    /// Generates a collision-free filename using the provided existence predicate.
    pub fn resolve_name<F>(&self, exists: F) -> String
    where
        F: FnMut(&str) -> bool,
    {
        unique_name(self.base_name, self.extension, exists)
    }

    /// Generates a collision-free path inside `dir` by checking the filesystem.
    pub fn resolve_path(&self, dir: &Path) -> PathBuf {
        unique_path(dir, self.base_name, self.extension)
    }
}

/// Returns all "+ Nowy" dropdown templates in presentation order.
pub fn templates() -> [NewItemTemplate; 6] {
    NewItemKind::ALL.map(NewItemKind::template)
}

/// Sanitizes a proposed base name so it is valid on Windows filesystems.
///
/// - Replaces forbidden characters (`<>:"/\|?*`) and ASCII control chars with `_`.
/// - Trims leading/trailing whitespace and trailing dots (Windows disallows both).
/// - Prefixes an underscore when the stem matches a Windows reserved device name
///   (`CON`, `PRN`, `AUX`, `NUL`, `COM1`..`COM9`, `LPT1`..`LPT9`).
/// - Falls back to `"Nowy element"` if nothing usable remains.
pub fn sanitize_base_name(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if is_forbidden_windows_char(ch) {
            cleaned.push('_');
        } else {
            cleaned.push(ch);
        }
    }

    let trimmed = cleaned.trim().trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    if trimmed.is_empty() {
        return FALLBACK_BASE_NAME.to_string();
    }

    if is_reserved_windows_name(trimmed) {
        format!("_{trimmed}")
    } else {
        trimmed.to_string()
    }
}

/// Generates a collision-free filename for `base_name` + optional `extension`.
///
/// Tries `base.ext`, then `base (2).ext`, `base (3).ext`, and so on until
/// `exists(candidate)` returns `false`. For folders pass `extension = None`.
///
/// # Safety against non-terminating predicates
/// Stops after [`MAX_COLLISION_ATTEMPTS`] iterations and returns the last candidate.
pub fn unique_name<F>(base_name: &str, extension: Option<&str>, mut exists: F) -> String
where
    F: FnMut(&str) -> bool,
{
    let safe_base = sanitize_base_name(base_name);
    let clean_ext = normalize_extension(extension);

    let first = format_filename(&safe_base, clean_ext);
    if !exists(&first) {
        return first;
    }

    for n in 2..=MAX_COLLISION_ATTEMPTS {
        let numbered_base = format!("{safe_base} ({n})");
        let candidate = format_filename(&numbered_base, clean_ext);
        if !exists(&candidate) {
            return candidate;
        }
    }

    let fallback_base = format!("{safe_base} ({})", MAX_COLLISION_ATTEMPTS + 1);
    format_filename(&fallback_base, clean_ext)
}

/// Generates a collision-free filename against an existing list of entry names,
/// comparing case-insensitively to match Windows NTFS semantics.
pub fn unique_name_case_insensitive<S: AsRef<str>>(
    base_name: &str,
    extension: Option<&str>,
    existing: &[S],
) -> String {
    let taken: HashSet<String> = existing
        .iter()
        .map(|s| s.as_ref().to_lowercase())
        .collect();
    unique_name(base_name, extension, |candidate| {
        taken.contains(&candidate.to_lowercase())
    })
}

/// Generates a collision-free [`PathBuf`] inside `dir` by inspecting existing
/// directory entries (case-insensitive on name match plus direct path check).
pub fn unique_path(dir: &Path, base_name: &str, extension: Option<&str>) -> PathBuf {
    let existing = read_entry_names_lower(dir);
    let name = unique_name(base_name, extension, |candidate| {
        existing.contains(&candidate.to_lowercase()) || dir.join(candidate).exists()
    });
    dir.join(name)
}

/// Generates a collision-free [`PathBuf`] inside `dir` for the given [`NewItemKind`].
pub fn unique_path_for_kind(dir: &Path, kind: NewItemKind) -> PathBuf {
    unique_path(dir, kind.base_name(), kind.extension())
}

/// Creates a new folder or template file inside `dir` using `kind`'s default name.
///
/// Retries automatically on `ErrorKind::AlreadyExists` so creation remains
/// collision-free even if another process creates a matching entry concurrently.
pub fn create_new_item(dir: &Path, kind: NewItemKind) -> io::Result<PathBuf> {
    create_new_item_named(dir, kind, kind.base_name())
}

/// Creates a new folder or template file inside `dir` using a custom `base_name`.
///
/// The name is sanitized for Windows safety and suffixed with ` (2)`, ` (3)`, ...
/// if collisions exist. Files are written with `OpenOptions::create_new(true)`.
pub fn create_new_item_named(dir: &Path, kind: NewItemKind, base_name: &str) -> io::Result<PathBuf> {
    let safe_base = sanitize_base_name(base_name);
    let clean_ext = normalize_extension(kind.extension());

    for n in 1..=MAX_COLLISION_ATTEMPTS {
        let stem = if n == 1 {
            safe_base.clone()
        } else {
            format!("{safe_base} ({n})")
        };
        let candidate = dir.join(format_filename(&stem, clean_ext));

        let result = if kind.is_folder() {
            fs::create_dir(&candidate)
        } else {
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&candidate)
                .and_then(|mut file| {
                    let content = kind.default_content();
                    if !content.is_empty() {
                        file.write_all(content.as_bytes())?;
                    }
                    Ok(())
                })
        };

        match result {
            Ok(()) => return Ok(candidate),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    }

    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "Nie udało się wygenerować unikalnej nazwy elementu.",
    ))
}

fn read_entry_names_lower(dir: &Path) -> HashSet<String> {
    let mut names = HashSet::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                names.insert(name.to_lowercase());
            }
        }
    }
    names
}

fn normalize_extension(ext: Option<&str>) -> Option<&str> {
    let raw = ext?;
    let trimmed = raw.trim().trim_start_matches('.').trim_end();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn format_filename(base_name: &str, extension: Option<&str>) -> String {
    match normalize_extension(extension) {
        Some(ext) => format!("{base_name}.{ext}"),
        None => base_name.to_string(),
    }
}

fn is_forbidden_windows_char(ch: char) -> bool {
    matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control()
}

fn is_reserved_windows_name(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    if let Some(rest) = upper.strip_prefix("COM").or_else(|| upper.strip_prefix("LPT")) {
        return matches!(rest, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9");
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "ferris_files_new_menu_{tag}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn templates_match_expected_labels_and_extensions() {
        let list = templates();
        assert_eq!(list.len(), 6);

        let expected = [
            (NewItemKind::Folder, "Folder", None, true),
            (NewItemKind::TextFile, "Plik tekstowy", Some("txt"), false),
            (
                NewItemKind::PowerShellScript,
                "Skrypt PowerShell",
                Some("ps1"),
                false,
            ),
            (NewItemKind::RustFile, "Plik Rust", Some("rs"), false),
            (NewItemKind::JsonFile, "JSON", Some("json"), false),
            (NewItemKind::MarkdownFile, "Markdown", Some("md"), false),
        ];

        for (tpl, (kind, label, ext, is_folder)) in list.iter().zip(expected.iter()) {
            assert_eq!(tpl.kind, *kind);
            assert_eq!(tpl.label, *label);
            assert_eq!(tpl.extension, *ext);
            assert_eq!(tpl.is_folder, *is_folder);
            assert_eq!(tpl.kind.to_string(), *label);
        }
    }

    #[test]
    fn menu_ids_are_unique_and_round_trip() {
        let mut seen = HashSet::new();
        for kind in NewItemKind::ALL {
            let id = kind.menu_id();
            assert!(seen.insert(id), "duplicate menu id {id}");
            assert_eq!(NewItemKind::from_menu_id(id), Some(kind));
        }
        assert_eq!(NewItemKind::from_menu_id(NEW_MENU_ID_BASE - 1), None);
        assert_eq!(NewItemKind::from_menu_id(NEW_MENU_ID_BASE + 99), None);
    }

    #[test]
    fn from_extension_is_case_insensitive_and_strips_dot() {
        assert_eq!(NewItemKind::from_extension(".TXT"), Some(NewItemKind::TextFile));
        assert_eq!(NewItemKind::from_extension("ps1"), Some(NewItemKind::PowerShellScript));
        assert_eq!(NewItemKind::from_extension(".rs"), Some(NewItemKind::RustFile));
        assert_eq!(NewItemKind::from_extension("JSON"), Some(NewItemKind::JsonFile));
        assert_eq!(NewItemKind::from_extension("markdown"), Some(NewItemKind::MarkdownFile));
        assert_eq!(NewItemKind::from_extension(".md"), Some(NewItemKind::MarkdownFile));
        assert_eq!(NewItemKind::from_extension("exe"), None);
        assert_eq!(NewItemKind::from_extension("   "), None);
    }

    #[test]
    fn default_contents_are_sensible_and_valid() {
        assert!(NewItemKind::Folder.default_content().is_empty());
        assert!(NewItemKind::TextFile.default_content().is_empty());
        assert!(NewItemKind::PowerShellScript
            .default_content()
            .contains("#requires"));
        assert!(NewItemKind::RustFile.default_content().contains("fn main()"));
        assert_eq!(NewItemKind::JsonFile.default_content().trim(), "{\n}");
        assert!(NewItemKind::MarkdownFile.default_content().starts_with('#'));
    }

    #[test]
    fn unique_name_handles_no_collision_and_sequential_collisions() {
        assert_eq!(
            unique_name("Nowy folder", None, |_| false),
            "Nowy folder"
        );
        assert_eq!(
            unique_name("notatka", Some("md"), |_| false),
            "notatka.md"
        );
        assert_eq!(
            unique_name("notatka", Some(".md"), |n| n == "notatka.md"),
            "notatka (2).md"
        );

        let existing = [
            "Nowy folder",
            "Nowy folder (2)",
            "Nowy folder (4)",
        ];
        assert_eq!(
            unique_name_case_insensitive("Nowy folder", None, &existing),
            "Nowy folder (3)"
        );
    }

    #[test]
    fn unique_name_is_case_insensitive_for_windows() {
        let existing = ["DANE.JSON", "dane (2).json"];
        assert_eq!(
            unique_name_case_insensitive("dane", Some("json"), &existing),
            "dane (3).json"
        );
    }

    #[test]
    fn sanitize_base_name_cleans_invalid_and_reserved_names() {
        assert_eq!(sanitize_base_name("raport:2026*final?. "), "raport_2026_final_");
        assert_eq!(sanitize_base_name("   ...   "), FALLBACK_BASE_NAME);
        assert_eq!(sanitize_base_name("a\0b\nc"), "a_b_c");
        assert_eq!(sanitize_base_name("CON"), "_CON");
        assert_eq!(sanitize_base_name("nul"), "_nul");
        assert_eq!(sanitize_base_name("COM1"), "_COM1");
        assert_eq!(sanitize_base_name("lpt9"), "_lpt9");
        assert_eq!(sanitize_base_name("COM10"), "COM10");
        assert_eq!(sanitize_base_name("notatka..."), "notatka");
    }

    #[test]
    fn create_new_item_creates_unique_folders_and_files_on_disk() {
        let dir = make_temp_dir("disk");

        let f1 = create_new_item(&dir, NewItemKind::Folder).expect("folder 1");
        let f2 = create_new_item(&dir, NewItemKind::Folder).expect("folder 2");
        assert!(f1.is_dir());
        assert!(f2.is_dir());
        assert_eq!(f1.file_name().and_then(|n| n.to_str()), Some("Nowy folder"));
        assert_eq!(
            f2.file_name().and_then(|n| n.to_str()),
            Some("Nowy folder (2)")
        );

        let r1 = create_new_item(&dir, NewItemKind::RustFile).expect("rust 1");
        let r2 = create_new_item(&dir, NewItemKind::RustFile).expect("rust 2");
        assert_eq!(r1.file_name().and_then(|n| n.to_str()), Some("nowy_plik.rs"));
        assert_eq!(
            r2.file_name().and_then(|n| n.to_str()),
            Some("nowy_plik (2).rs")
        );
        assert_eq!(
            fs::read_to_string(&r1).expect("read r1"),
            NewItemKind::RustFile.default_content()
        );

        let next_json = unique_path_for_kind(&dir, NewItemKind::JsonFile);
        assert_eq!(
            next_json.file_name().and_then(|n| n.to_str()),
            Some("dane.json")
        );
        let j1 = create_new_item_named(&dir, NewItemKind::JsonFile, "AUX").expect("json aux");
        assert_eq!(j1.file_name().and_then(|n| n.to_str()), Some("_AUX.json"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn template_resolve_name_and_path_helpers_work() {
        let tpl = NewItemKind::MarkdownFile.template();
        assert_eq!(tpl.default_filename(), "notatka.md");
        assert_eq!(
            tpl.resolve_name(|n| n == "notatka.md"),
            "notatka (2).md"
        );

        let dir = make_temp_dir("resolve");
        assert_eq!(
            tpl.resolve_path(&dir).file_name().and_then(|n| n.to_str()),
            Some("notatka.md")
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
