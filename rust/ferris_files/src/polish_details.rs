//! Windows 11 Details Pane metadata formatter (Polish locale).
//!
//! Zero external crates, Rust edition 2021.

/// Input metadata describing a selected file or folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailsInput<'a> {
    pub name: &'a str,
    pub path: &'a str,
    pub is_dir: bool,
    pub size_bytes: Option<u64>,
    pub item_count: Option<usize>,
    pub modified_unix: Option<u64>,
    pub readonly: bool,
    pub hidden: bool,
}

/// A single label/value row inside the Details Pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailsRow {
    pub label: String,
    pub value: String,
}

/// Formatted Windows 11 Details Pane card ready for rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailsCard {
    pub title: String,
    pub subtitle: String,
    pub rows: Vec<DetailsRow>,
    pub badges: Vec<String>,
}

impl DetailsCard {
    /// Looks up the first row value matching the given Polish label.
    pub fn get(&self, label: &str) -> Option<&str> {
        self.rows
            .iter()
            .find(|r| r.label == label)
            .map(|r| r.value.as_str())
    }

    /// Returns a compact one-line summary suitable for a status bar or tooltip.
    pub fn summary_line(&self) -> String {
        let mut parts = vec![self.title.clone(), self.subtitle.clone()];
        if let Some(size) = self.get("Rozmiar") {
            parts.push(size.to_string());
        } else if let Some(items) = self.get("Elementy") {
            parts.push(items.to_string());
        }
        if let Some(modified) = self.get("Data modyfikacji") {
            parts.push(modified.to_string());
        }
        parts.join(" · ")
    }
}

/// Builds a formatted Polish Details Pane card from raw item metadata.
pub fn format_details(input: &DetailsInput<'_>) -> DetailsCard {
    let display_name = if input.name.is_empty() {
        extract_leaf(input.path)
    } else {
        input.name
    };
    let subtitle = format_type_pl(display_name, input.is_dir);

    let mut rows = Vec::with_capacity(7);
    rows.push(DetailsRow {
        label: "Nazwa".to_string(),
        value: display_name.to_string(),
    });
    rows.push(DetailsRow {
        label: "Typ".to_string(),
        value: subtitle.clone(),
    });

    let location = extract_location(input.path);
    if !location.is_empty() {
        rows.push(DetailsRow {
            label: "Lokalizacja".to_string(),
            value: location,
        });
    }

    if let Some(bytes) = input.size_bytes {
        rows.push(DetailsRow {
            label: "Rozmiar".to_string(),
            value: format_size_pl(bytes),
        });
    }

    if let Some(count) = input.item_count {
        rows.push(DetailsRow {
            label: "Elementy".to_string(),
            value: format_item_count_pl(count),
        });
    } else if input.is_dir {
        rows.push(DetailsRow {
            label: "Elementy".to_string(),
            value: "—".to_string(),
        });
    }

    if let Some(ts) = input.modified_unix {
        rows.push(DetailsRow {
            label: "Data modyfikacji".to_string(),
            value: format_datetime_pl(ts),
        });
    }

    let mut badges = Vec::new();
    if input.readonly {
        badges.push("Tylko do odczytu".to_string());
    }
    if input.hidden {
        badges.push("Ukryty".to_string());
    }

    rows.push(DetailsRow {
        label: "Atrybuty".to_string(),
        value: format_attributes_pl(input.readonly, input.hidden),
    });

    DetailsCard {
        title: display_name.to_string(),
        subtitle,
        rows,
        badges,
    }
}

/// Formats a byte count using Polish decimal comma notation (e.g. `1,5 KB`).
pub fn format_size_pl(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;

    let b = bytes as f64;
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if b < MB {
        format_scaled_pl(b / KB, "KB", 1)
    } else if b < GB {
        format_scaled_pl(b / MB, "MB", 1)
    } else if b < TB {
        format_scaled_pl(b / GB, "GB", 2)
    } else {
        format_scaled_pl(b / TB, "TB", 2)
    }
}

fn format_scaled_pl(val: f64, unit: &str, decimals: usize) -> String {
    let raw = format!("{:.*}", decimals, val);
    let trimmed = raw
        .trim_end_matches('0')
        .trim_end_matches('.');
    format!("{} {}", trimmed.replace('.', ","), unit)
}

/// Formats a count using Polish pluralization rules (`element` / `elementy` / `elementów`).
pub fn format_item_count_pl(count: usize) -> String {
    let mod10 = count % 10;
    let mod100 = count % 100;
    let word = if count == 1 {
        "element"
    } else if (2..=4).contains(&mod10) && !(12..=14).contains(&mod100) {
        "elementy"
    } else {
        "elementów"
    };
    format!("{} {}", count, word)
}

/// Returns a Polish Windows-style type label for a file name or directory.
pub fn format_type_pl(name: &str, is_dir: bool) -> String {
    if is_dir {
        return "Folder plików".to_string();
    }
    let ext = name
        .rsplit_once('.')
        .and_then(|(stem, e)| {
            if stem.is_empty() || e.is_empty() {
                None
            } else {
                Some(e.to_ascii_lowercase())
            }
        });

    match ext.as_deref() {
        Some("rs") => "Plik źródłowy Rust".to_string(),
        Some("toml") => "Plik konfiguracji TOML".to_string(),
        Some("json") => "Plik JSON".to_string(),
        Some("yaml") | Some("yml") => "Plik YAML".to_string(),
        Some("md") => "Dokument Markdown".to_string(),
        Some("txt") => "Dokument tekstowy".to_string(),
        Some("log") => "Plik dziennika".to_string(),
        Some("pdf") => "Dokument PDF".to_string(),
        Some("png") => "Obraz PNG".to_string(),
        Some("jpg") | Some("jpeg") => "Obraz JPEG".to_string(),
        Some("gif") => "Obraz GIF".to_string(),
        Some("bmp") => "Obraz BMP".to_string(),
        Some("webp") => "Obraz WebP".to_string(),
        Some("svg") => "Obraz SVG".to_string(),
        Some("zip") => "Archiwum ZIP".to_string(),
        Some("7z") => "Archiwum 7-Zip".to_string(),
        Some("rar") => "Archiwum RAR".to_string(),
        Some("exe") => "Aplikacja".to_string(),
        Some("dll") => "Biblioteka DLL".to_string(),
        Some("bat") | Some("cmd") => "Skrypt wsadowy Windows".to_string(),
        Some("ps1") => "Skrypt PowerShell".to_string(),
        Some("py") => "Skrypt Python".to_string(),
        Some("js") => "Plik JavaScript".to_string(),
        Some("ts") => "Plik TypeScript".to_string(),
        Some("html") | Some("htm") => "Dokument HTML".to_string(),
        Some("css") => "Arkusz stylów CSS".to_string(),
        Some("mp3") | Some("wav") | Some("flac") => "Plik audio".to_string(),
        Some("mp4") | Some("mkv") | Some("avi") => "Plik wideo".to_string(),
        Some(other) => format!("Plik {}", other.to_ascii_uppercase()),
        None => "Plik".to_string(),
    }
}

/// Formats file attributes in Polish.
pub fn format_attributes_pl(readonly: bool, hidden: bool) -> String {
    match (readonly, hidden) {
        (false, false) => "Brak".to_string(),
        (true, false) => "Tylko do odczytu".to_string(),
        (false, true) => "Ukryty".to_string(),
        (true, true) => "Tylko do odczytu, Ukryty".to_string(),
    }
}

/// Formats a UTC Unix timestamp (seconds since 1970-01-01) as `DD.MM.YYYY HH:MM`.
pub fn format_datetime_pl(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let secs_of_day = unix_secs % 86_400;
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;

    let (year, month, day) = civil_from_days(days);
    format!("{:02}.{:02}.{:04} {:02}:{:02}", day, month, year, hour, minute)
}

/// Extracts the parent directory path (location) from a Windows or POSIX path.
pub fn extract_location(path: &str) -> String {
    let trimmed = trim_trailing_sep(path);
    if trimmed.is_empty() {
        return String::new();
    }
    // Preserve Windows drive root like "C:\".
    if is_drive_root(trimmed) {
        return format!("{}\\", &trimmed[..2]);
    }
    let sep_pos = trimmed.rfind(['\\', '/']);
    match sep_pos {
        Some(idx) => {
            let parent = &trimmed[..idx];
            if parent.len() == 2 && parent.as_bytes()[1] == b':' {
                format!("{}\\", parent)
            } else if parent.is_empty() && trimmed.starts_with('/') {
                "/".to_string()
            } else {
                parent.to_string()
            }
        }
        None => String::new(),
    }
}

fn extract_leaf(path: &str) -> &str {
    let trimmed = trim_trailing_sep(path);
    if trimmed.is_empty() || is_drive_root(trimmed) {
        return trimmed;
    }
    match trimmed.rfind(['\\', '/']) {
        Some(idx) => &trimmed[idx + 1..],
        None => trimmed,
    }
}

fn trim_trailing_sep(path: &str) -> &str {
    let mut s = path;
    while s.len() > 1 && (s.ends_with('\\') || s.ends_with('/')) {
        if s.len() == 3 && s.as_bytes()[1] == b':' {
            break;
        }
        s = &s[..s.len() - 1];
    }
    s
}

fn is_drive_root(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
        || (b.len() == 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && (b[2] == b'\\' || b[2] == b'/'))
}

// Howard Hinnant's civil_from_days algorithm (proleptic Gregorian calendar).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_formatting_polish() {
        assert_eq!(format_size_pl(0), "0 B");
        assert_eq!(format_size_pl(512), "512 B");
        assert_eq!(format_size_pl(1024), "1 KB");
        assert_eq!(format_size_pl(1536), "1,5 KB");
        assert_eq!(format_size_pl(2 * 1024 * 1024 + 512 * 1024), "2,5 MB");
        assert_eq!(format_size_pl(1_610_612_736), "1,5 GB");
        assert_eq!(format_size_pl(1024_u64.pow(4)), "1 TB");
    }

    #[test]
    fn item_count_polish_plurals() {
        assert_eq!(format_item_count_pl(0), "0 elementów");
        assert_eq!(format_item_count_pl(1), "1 element");
        assert_eq!(format_item_count_pl(2), "2 elementy");
        assert_eq!(format_item_count_pl(4), "4 elementy");
        assert_eq!(format_item_count_pl(5), "5 elementów");
        assert_eq!(format_item_count_pl(12), "12 elementów");
        assert_eq!(format_item_count_pl(14), "14 elementów");
        assert_eq!(format_item_count_pl(22), "22 elementy");
        assert_eq!(format_item_count_pl(25), "25 elementów");
        assert_eq!(format_item_count_pl(101), "101 elementów");
        assert_eq!(format_item_count_pl(103), "103 elementy");
        assert_eq!(format_item_count_pl(112), "112 elementów");
    }

    #[test]
    fn type_labels_polish() {
        assert_eq!(format_type_pl("src", true), "Folder plików");
        assert_eq!(format_type_pl("main.rs", false), "Plik źródłowy Rust");
        assert_eq!(format_type_pl("photo.JPG", false), "Obraz JPEG");
        assert_eq!(format_type_pl("archive.tar.gz", false), "Plik GZ");
        assert_eq!(format_type_pl(".gitignore", false), "Plik");
        assert_eq!(format_type_pl("Makefile", false), "Plik");
    }

    #[test]
    fn datetime_unix_conversion() {
        assert_eq!(format_datetime_pl(0), "01.01.1970 00:00");
        // 2024-02-29 14:35:00 UTC (leap day)
        let leap_ts = 1_709_217_300;
        assert_eq!(format_datetime_pl(leap_ts), "29.02.2024 14:35");
        // 2026-12-19 22:21:00 UTC
        assert_eq!(format_datetime_pl(1_797_718_860), "19.12.2026 22:21");
    }

    #[test]
    fn location_extraction() {
        assert_eq!(
            extract_location(r"C:\Users\v3nn7\notes.txt"),
            r"C:\Users\v3nn7"
        );
        assert_eq!(extract_location(r"C:\notes.txt"), r"C:\");
        assert_eq!(extract_location(r"C:\"), r"C:\");
        assert_eq!(extract_location(r"C:\Folder\"), r"C:\");
        assert_eq!(extract_location("/home/user/doc.md"), "/home/user");
        assert_eq!(extract_location("/doc.md"), "/");
        assert_eq!(extract_location("standalone.rs"), "");
    }

    #[test]
    fn attributes_formatting() {
        assert_eq!(format_attributes_pl(false, false), "Brak");
        assert_eq!(format_attributes_pl(true, false), "Tylko do odczytu");
        assert_eq!(format_attributes_pl(false, true), "Ukryty");
        assert_eq!(
            format_attributes_pl(true, true),
            "Tylko do odczytu, Ukryty"
        );
    }

    #[test]
    fn full_file_details_card() {
        let card = format_details(&DetailsInput {
            name: "main.rs",
            path: r"C:\proj\src\main.rs",
            is_dir: false,
            size_bytes: Some(4096),
            item_count: None,
            modified_unix: Some(1_709_217_300),
            readonly: true,
            hidden: false,
        });

        assert_eq!(card.title, "main.rs");
        assert_eq!(card.subtitle, "Plik źródłowy Rust");
        assert_eq!(card.get("Nazwa"), Some("main.rs"));
        assert_eq!(card.get("Typ"), Some("Plik źródłowy Rust"));
        assert_eq!(card.get("Lokalizacja"), Some(r"C:\proj\src"));
        assert_eq!(card.get("Rozmiar"), Some("4 KB"));
        assert_eq!(card.get("Elementy"), None);
        assert_eq!(card.get("Data modyfikacji"), Some("29.02.2024 14:35"));
        assert_eq!(card.get("Atrybuty"), Some("Tylko do odczytu"));
        assert_eq!(card.badges, vec!["Tylko do odczytu".to_string()]);
        assert!(card.summary_line().contains("4 KB"));
    }

    #[test]
    fn full_dir_details_card_and_fallback_name() {
        let card = format_details(&DetailsInput {
            name: "",
            path: r"C:\Users\v3nn7\Docs\",
            is_dir: true,
            size_bytes: None,
            item_count: Some(23),
            modified_unix: None,
            readonly: false,
            hidden: true,
        });

        assert_eq!(card.title, "Docs");
        assert_eq!(card.subtitle, "Folder plików");
        assert_eq!(card.get("Lokalizacja"), Some(r"C:\Users\v3nn7"));
        assert_eq!(card.get("Elementy"), Some("23 elementy"));
        assert_eq!(card.get("Atrybuty"), Some("Ukryty"));
        assert_eq!(card.badges, vec!["Ukryty".to_string()]);
        assert!(card.summary_line().contains("23 elementy"));
    }

    #[test]
    fn dir_without_item_count_shows_dash() {
        let card = format_details(&DetailsInput {
            name: "EmptyOrUnread",
            path: r"C:\EmptyOrUnread",
            is_dir: true,
            size_bytes: None,
            item_count: None,
            modified_unix: None,
            readonly: false,
            hidden: false,
        });

        assert_eq!(card.get("Elementy"), Some("—"));
        assert!(card.badges.is_empty());
    }
}
