//! Clean Polish status bar text builder for Ferris Files.
//!
//! Zero external crates, Rust edition 2021.

/// Separator used between status bar segments.
pub const SEGMENT_SEP: &str = "   |   ";

/// Active view mode shown on the right side of the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatusViewMode {
    #[default]
    Details,
    Icons,
}

impl StatusViewMode {
    /// Returns the Polish display label for the view mode.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Details => "Szczegóły",
            Self::Icons => "Ikony",
        }
    }
}

/// Input snapshot used to compose the status bar text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StatusBarInput<'a> {
    /// Total number of visible items in the current folder.
    pub total_items: usize,
    /// Number of currently selected items (clamped only if caller chooses; displayed as given).
    pub selected_count: usize,
    /// Optional total byte size of selected items (omit for folder-only selections).
    pub selected_bytes: Option<u64>,
    /// Optional active search/filter query. Blank strings are ignored.
    pub filter_query: Option<&'a str>,
    /// Current folder view mode (`Szczegóły` / `Ikony`).
    pub view_mode: StatusViewMode,
}

/// Structured status bar text ready for split left/chip/right rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusBarParts {
    /// Primary summary text, e.g. `Elementy: 55   |   Wybrano: 3 (1,2 MB)`.
    pub left: String,
    /// Optional active filter chip text, e.g. `Filtr: *.rs`.
    pub filter_chip: Option<String>,
    /// Right-aligned view mode indicator (`Szczegóły` or `Ikony`).
    pub right: String,
}

impl StatusBarParts {
    /// Joins all non-empty parts into a single status line separated by [`SEGMENT_SEP`].
    pub fn combined(&self) -> String {
        let mut parts = Vec::with_capacity(3);
        if !self.left.is_empty() {
            parts.push(self.left.as_str());
        }
        if let Some(chip) = self.filter_chip.as_deref() {
            if !chip.is_empty() {
                parts.push(chip);
            }
        }
        if !self.right.is_empty() {
            parts.push(self.right.as_str());
        }
        parts.join(SEGMENT_SEP)
    }
}

/// Formats an integer with ASCII space thousands separators (`1234` -> `"1 234"`).
pub fn format_count_pl(n: usize) -> String {
    let digits = n.to_string();
    let len = digits.len();
    if len <= 3 {
        return digits;
    }
    let mut out = String::with_capacity(len + (len - 1) / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

/// Formats a byte count using Polish decimal commas (e.g. `1,2 MB`, `61,2 KB`, `1 234 B`).
pub fn format_bytes_pl(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;

    let b = bytes as f64;
    if bytes < 1024 {
        format!("{} B", format_count_pl(bytes as usize))
    } else if b < MB {
        format_scaled_pl(b / KB, "KB")
    } else if b < GB {
        format_scaled_pl(b / MB, "MB")
    } else if b < TB {
        format_scaled_pl(b / GB, "GB")
    } else {
        format_scaled_pl(b / TB, "TB")
    }
}

fn format_scaled_pl(value: f64, unit: &str) -> String {
    let formatted = format!("{:.1}", value);
    let trimmed = formatted.strip_suffix(".0").unwrap_or(&formatted);
    let localized = trimmed.replace('.', ",");
    format!("{} {}", localized, unit)
}

/// Builds the active filter chip text if the trimmed query is non-empty.
pub fn build_filter_chip(filter_query: Option<&str>) -> Option<String> {
    let query = filter_query?.trim();
    if query.is_empty() {
        None
    } else {
        Some(format!("Filtr: {}", query))
    }
}

/// Builds the selection segment (`Wybrano: 3 (1,2 MB)` or `Wybrano: 3`), or `None` when 0 items are selected.
pub fn build_selection_segment(selected_count: usize, selected_bytes: Option<u64>) -> Option<String> {
    if selected_count == 0 {
        return None;
    }
    let count_str = format_count_pl(selected_count);
    match selected_bytes {
        Some(bytes) => Some(format!("Wybrano: {} ({})", count_str, format_bytes_pl(bytes))),
        None => Some(format!("Wybrano: {}", count_str)),
    }
}

/// Builds structured status bar parts from the given input snapshot.
pub fn build_status_parts(input: &StatusBarInput<'_>) -> StatusBarParts {
    let mut left = format!("Elementy: {}", format_count_pl(input.total_items));
    if let Some(sel) = build_selection_segment(input.selected_count, input.selected_bytes) {
        left.push_str(SEGMENT_SEP);
        left.push_str(&sel);
    }
    StatusBarParts {
        left,
        filter_chip: build_filter_chip(input.filter_query),
        right: input.view_mode.label().to_string(),
    }
}

/// Convenience helper returning the combined single-line status bar text.
pub fn build_status_text(input: &StatusBarInput<'_>) -> String {
    build_status_parts(input).combined()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_counts_with_polish_spaces() {
        assert_eq!(format_count_pl(0), "0");
        assert_eq!(format_count_pl(55), "55");
        assert_eq!(format_count_pl(999), "999");
        assert_eq!(format_count_pl(1_000), "1 000");
        assert_eq!(format_count_pl(12_345), "12 345");
        assert_eq!(format_count_pl(1_234_567), "1 234 567");
    }

    #[test]
    fn formats_bytes_with_polish_comma() {
        assert_eq!(format_bytes_pl(0), "0 B");
        assert_eq!(format_bytes_pl(512), "512 B");
        assert_eq!(format_bytes_pl(1023), "1 023 B");
        assert_eq!(format_bytes_pl(1024), "1 KB");
        assert_eq!(format_bytes_pl(1536), "1,5 KB");
        let one_point_two_mb = (1.2 * 1024.0 * 1024.0) as u64;
        assert_eq!(format_bytes_pl(one_point_two_mb), "1,2 MB");
        let twelve_point_three_gb = (12.3 * 1024.0 * 1024.0 * 1024.0) as u64;
        assert_eq!(format_bytes_pl(twelve_point_three_gb), "12,3 GB");
    }

    #[test]
    fn view_mode_labels() {
        assert_eq!(StatusViewMode::default(), StatusViewMode::Details);
        assert_eq!(StatusViewMode::Details.label(), "Szczegóły");
        assert_eq!(StatusViewMode::Icons.label(), "Ikony");
    }

    #[test]
    fn filter_chip_ignores_empty_and_trims() {
        assert_eq!(build_filter_chip(None), None);
        assert_eq!(build_filter_chip(Some("")), None);
        assert_eq!(build_filter_chip(Some("   \t ")), None);
        assert_eq!(build_filter_chip(Some("  *.rs  ")), Some("Filtr: *.rs".to_string()));
    }

    #[test]
    fn builds_selection_segment_variants() {
        assert_eq!(build_selection_segment(0, None), None);
        assert_eq!(build_selection_segment(0, Some(100)), None);
        assert_eq!(build_selection_segment(2, None), Some("Wybrano: 2".to_string()));
        let bytes = (1.2 * 1024.0 * 1024.0) as u64;
        assert_eq!(
            build_selection_segment(3, Some(bytes)),
            Some("Wybrano: 3 (1,2 MB)".to_string())
        );
    }

    #[test]
    fn builds_parts_without_selection_or_filter() {
        let input = StatusBarInput {
            total_items: 55,
            selected_count: 0,
            selected_bytes: None,
            filter_query: None,
            view_mode: StatusViewMode::Details,
        };
        let parts = build_status_parts(&input);
        assert_eq!(parts.left, "Elementy: 55");
        assert_eq!(parts.filter_chip, None);
        assert_eq!(parts.right, "Szczegóły");
        assert_eq!(parts.combined(), "Elementy: 55   |   Szczegóły");
    }

    #[test]
    fn builds_parts_with_selection_and_filter_and_icons() {
        let bytes = (1.2 * 1024.0 * 1024.0) as u64;
        let input = StatusBarInput {
            total_items: 55,
            selected_count: 3,
            selected_bytes: Some(bytes),
            filter_query: Some("*.rs"),
            view_mode: StatusViewMode::Icons,
        };
        let parts = build_status_parts(&input);
        assert_eq!(parts.left, "Elementy: 55   |   Wybrano: 3 (1,2 MB)");
        assert_eq!(parts.filter_chip.as_deref(), Some("Filtr: *.rs"));
        assert_eq!(parts.right, "Ikony");
        assert_eq!(
            build_status_text(&input),
            "Elementy: 55   |   Wybrano: 3 (1,2 MB)   |   Filtr: *.rs   |   Ikony"
        );
    }

    #[test]
    fn handles_selection_without_byte_size_and_blank_filter() {
        let input = StatusBarInput {
            total_items: 1_250,
            selected_count: 4,
            selected_bytes: None,
            filter_query: Some("   "),
            view_mode: StatusViewMode::Details,
        };
        assert_eq!(
            build_status_text(&input),
            "Elementy: 1 250   |   Wybrano: 4   |   Szczegóły"
        );
    }
}
