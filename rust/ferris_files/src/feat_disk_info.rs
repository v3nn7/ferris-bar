//! Drive space bar metrics and Polish health/usage formatting (std only, edition 2021).

#![allow(dead_code)]

/// Usage percentage strictly above which a drive is highlighted in amber.
pub const WARN_THRESHOLD_PCT: f64 = 85.0;

/// Usage percentage strictly above which a drive is highlighted in red.
pub const CRIT_THRESHOLD_PCT: f64 = 95.0;

/// Packs 8-bit RGB components into a Win32 `COLORREF` (`0x00BBGGRR`).
#[inline]
pub const fn colorref(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

/// Converts a `0xRRGGBB` hex literal into a Win32 `COLORREF` (`0x00BBGGRR`).
#[inline]
pub const fn hex_colorref(rgb: u32) -> u32 {
    let r = ((rgb >> 16) & 0xFF) as u8;
    let g = ((rgb >> 8) & 0xFF) as u8;
    let b = (rgb & 0xFF) as u8;
    colorref(r, g, b)
}

/// Bar fill color for normal usage (`<= 85%`) — Fluent 2 blue (`#2B9EF2`).
pub const COLOR_NORMAL: u32 = hex_colorref(0x2B9EF2);

/// Bar fill color for warning usage (`> 85%` and `<= 95%`) — amber (`#F7B500`).
pub const COLOR_AMBER: u32 = hex_colorref(0xF7B500);

/// Bar fill color for critical usage (`> 95%`) — red (`#E81123`).
pub const COLOR_RED: u32 = hex_colorref(0xE81123);

/// Bar track background color (`#3A3A3A`).
pub const COLOR_TRACK: u32 = hex_colorref(0x3A3A3A);

/// Health/warning tier derived from disk usage percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HealthLevel {
    /// Usage is `<= 85%`.
    #[default]
    Normal,
    /// Usage is `> 85%` and `<= 95%` (amber warning).
    Warning,
    /// Usage is `> 95%` (red critical warning).
    Critical,
}

impl HealthLevel {
    /// Classifies a usage percentage (`0.0..=100.0`) into a [`HealthLevel`].
    ///
    /// Non-finite or negative values map to [`HealthLevel::Normal`].
    #[inline]
    pub fn from_used_pct(used_pct: f64) -> Self {
        if !used_pct.is_finite() || used_pct <= WARN_THRESHOLD_PCT {
            Self::Normal
        } else if used_pct <= CRIT_THRESHOLD_PCT {
            Self::Warning
        } else {
            Self::Critical
        }
    }

    /// Returns the Win32 `COLORREF` (`0x00BBGGRR`) bar fill color for this health tier.
    #[inline]
    pub const fn colorref(self) -> u32 {
        match self {
            Self::Normal => COLOR_NORMAL,
            Self::Warning => COLOR_AMBER,
            Self::Critical => COLOR_RED,
        }
    }

    /// Returns the `#RRGGBB` hex string for this health tier.
    #[inline]
    pub const fn css_hex(self) -> &'static str {
        match self {
            Self::Normal => "#2B9EF2",
            Self::Warning => "#F7B500",
            Self::Critical => "#E81123",
        }
    }

    /// Returns a concise Polish health status label.
    #[inline]
    pub const fn label_pl(self) -> &'static str {
        match self {
            Self::Normal => "W normie",
            Self::Warning => "Mało miejsca",
            Self::Critical => "Krytycznie mało miejsca",
        }
    }
}

/// Computed rendering metrics for a horizontal drive space bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpaceBarMetrics {
    /// Used space as a percentage in `0.0..=100.0`.
    pub used_pct: f64,
    /// Free space as a percentage in `0.0..=100.0`.
    pub free_pct: f64,
    /// Filled bar width in pixels, clamped to `0..=track_width`.
    pub fill_px: u32,
    /// Health tier corresponding to `used_pct`.
    pub health: HealthLevel,
    /// Win32 `COLORREF` fill color for the used portion.
    pub fill_color: u32,
    /// Win32 `COLORREF` track background color.
    pub track_color: u32,
}

/// Computes space bar metrics from raw byte counts and track width in pixels.
pub fn format_bar_metrics(used_bytes: u64, total_bytes: u64, track_width: u32) -> SpaceBarMetrics {
    if total_bytes == 0 {
        return SpaceBarMetrics {
            used_pct: 0.0,
            free_pct: 0.0,
            fill_px: 0,
            health: HealthLevel::Normal,
            fill_color: COLOR_NORMAL,
            track_color: COLOR_TRACK,
        };
    }

    let clamped_used = used_bytes.min(total_bytes);
    let used_ratio = (clamped_used as f64 / total_bytes as f64).clamp(0.0, 1.0);
    let used_pct = used_ratio * 100.0;
    let free_pct = (1.0 - used_ratio) * 100.0;
    let fill_px = (used_ratio * track_width as f64)
        .round()
        .clamp(0.0, track_width as f64) as u32;
    let health = HealthLevel::from_used_pct(used_pct);

    SpaceBarMetrics {
        used_pct,
        free_pct,
        fill_px,
        health,
        fill_color: health.colorref(),
        track_color: COLOR_TRACK,
    }
}

/// Metadata and usage state for a single logical drive card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveCard {
    /// Drive letter or root identifier (e.g. `"C:"`).
    pub letter: String,
    /// Volume label (e.g. `"System"`). May be empty.
    pub label: String,
    /// Filesystem name (e.g. `"NTFS"`, `"exFAT"`). May be empty.
    pub fs_type: String,
    /// Total capacity in bytes.
    pub total_bytes: u64,
    /// Available free space in bytes (clamped to `<= total_bytes`).
    pub free_bytes: u64,
}

impl DriveCard {
    /// Creates a new [`DriveCard`], clamping `free_bytes` to `total_bytes`.
    pub fn new(
        letter: impl Into<String>,
        label: impl Into<String>,
        fs_type: impl Into<String>,
        total_bytes: u64,
        free_bytes: u64,
    ) -> Self {
        Self {
            letter: normalize_letter(&letter.into()),
            label: label.into().trim().to_string(),
            fs_type: fs_type.into().trim().to_string(),
            total_bytes,
            free_bytes: free_bytes.min(total_bytes),
        }
    }

    /// Returns the used space in bytes (`total_bytes - free_bytes`).
    #[inline]
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.free_bytes.min(self.total_bytes))
    }

    /// Returns the used fraction in `0.0..=1.0`.
    #[inline]
    pub fn used_ratio(&self) -> f64 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.used_bytes() as f64 / self.total_bytes as f64).clamp(0.0, 1.0)
        }
    }

    /// Returns the used percentage in `0.0..=100.0`.
    #[inline]
    pub fn used_pct(&self) -> f64 {
        self.used_ratio() * 100.0
    }

    /// Returns the free percentage in `0.0..=100.0` (`0.0` if `total_bytes == 0`).
    #[inline]
    pub fn free_pct(&self) -> f64 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (1.0 - self.used_ratio()) * 100.0
        }
    }

    /// Returns the [`HealthLevel`] for this drive's current usage.
    #[inline]
    pub fn health(&self) -> HealthLevel {
        HealthLevel::from_used_pct(self.used_pct())
    }

    /// Returns the Win32 `COLORREF` bar fill color based on usage thresholds.
    #[inline]
    pub fn bar_color(&self) -> u32 {
        self.health().colorref()
    }

    /// Returns the filled bar width in pixels for a track of `track_width` pixels.
    #[inline]
    pub fn bar_fill_width(&self, track_width: u32) -> u32 {
        format_bar_metrics(self.used_bytes(), self.total_bytes, track_width).fill_px
    }

    /// Computes the full [`SpaceBarMetrics`] for a track of `track_width` pixels.
    #[inline]
    pub fn bar_metrics(&self, track_width: u32) -> SpaceBarMetrics {
        format_bar_metrics(self.used_bytes(), self.total_bytes, track_width)
    }

    /// Returns the display title, e.g. `"System (C:)"` or `"Dysk lokalny (D:)"`.
    pub fn display_title(&self) -> String {
        let name = if self.label.is_empty() {
            "Dysk lokalny"
        } else {
            &self.label
        };
        if self.letter.is_empty() {
            name.to_string()
        } else {
            format!("{name} ({})", self.letter)
        }
    }

    /// Formats a Polish free-space summary, e.g. `"Wolne: 120,0 GB z 500,0 GB (24%)"`.
    pub fn format_summary_pl(&self) -> String {
        if self.total_bytes == 0 {
            return "Brak danych o pojemności".to_string();
        }
        format!(
            "Wolne: {} z {} ({})",
            format_bytes_pl(self.free_bytes.min(self.total_bytes)),
            format_bytes_pl(self.total_bytes),
            format_pct_int_pl(self.free_pct()),
        )
    }

    /// Formats a Polish used-space line, e.g. `"Użyto: 380,0 GB / 500,0 GB (76%)"`.
    pub fn format_usage_pl(&self) -> String {
        if self.total_bytes == 0 {
            return "Użyto: 0 B / 0 B (0%)".to_string();
        }
        format!(
            "Użyto: {} / {} ({})",
            format_bytes_pl(self.used_bytes()),
            format_bytes_pl(self.total_bytes),
            format_pct_int_pl(self.used_pct()),
        )
    }

    /// Formats a Polish health status line, e.g. `"Mało miejsca — użyto 90%"`.
    pub fn format_health_line_pl(&self) -> String {
        format!(
            "{} — użyto {}",
            self.health().label_pl(),
            format_pct_int_pl(self.used_pct()),
        )
    }

    /// Renders a fixed-width ASCII space bar (e.g. `"[████████░░]"`).
    pub fn format_bar_ascii(&self, width: usize) -> String {
        if width == 0 {
            return "[]".to_string();
        }
        let filled = (self.used_ratio() * width as f64)
            .round()
            .clamp(0.0, width as f64) as usize;
        let empty = width - filled;
        let mut s = String::with_capacity(2 + width * 3);
        s.push('[');
        for _ in 0..filled {
            s.push('█');
        }
        for _ in 0..empty {
            s.push('░');
        }
        s.push(']');
        s
    }

    /// Formats a multi-line Polish tooltip describing this drive.
    pub fn format_tooltip_pl(&self) -> String {
        let mut lines = Vec::with_capacity(4);
        if self.fs_type.is_empty() {
            lines.push(self.display_title());
        } else {
            lines.push(format!("{} [{}]", self.display_title(), self.fs_type));
        }
        lines.push(self.format_usage_pl());
        lines.push(self.format_summary_pl());
        lines.push(self.format_health_line_pl());
        lines.join("\n")
    }
}

fn normalize_letter(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches(['\\', '/']);
    trimmed.to_string()
}

/// Formats an unsigned integer with ASCII space thousands separators (`1 024`).
fn format_int_pl(n: u64) -> String {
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

const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];

/// Formats a byte count using binary (1024) units and Polish decimal comma (`,`).
pub fn format_bytes_pl(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{} B", format_int_pl(bytes));
    }
    let mut value = bytes as f64;
    let mut unit_idx = 0usize;
    while value >= 1024.0 && unit_idx < UNITS.len() - 1 {
        value /= 1024.0;
        unit_idx += 1;
    }
    let formatted = format!("{value:.1}").replace('.', ",");
    format!("{formatted} {}", UNITS[unit_idx])
}

/// Formats a percentage clamped to `0.0..=100.0` with Polish decimal comma (e.g. `"85,5%"`).
pub fn format_pct_pl(pct: f64, decimals: usize) -> String {
    let clamped = if pct.is_finite() {
        pct.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let raw = format!("{clamped:.prec$}", prec = decimals).replace('.', ",");
    format!("{raw}%")
}

/// Formats a percentage rounded to the nearest integer (e.g. `"76%"`).
pub fn format_pct_int_pl(pct: f64) -> String {
    let clamped = if pct.is_finite() {
        pct.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("{}%", clamped.round() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;

    #[test]
    fn health_thresholds_respect_strict_boundaries() {
        assert_eq!(HealthLevel::from_used_pct(0.0), HealthLevel::Normal);
        assert_eq!(HealthLevel::from_used_pct(85.0), HealthLevel::Normal);
        assert_eq!(HealthLevel::from_used_pct(85.01), HealthLevel::Warning);
        assert_eq!(HealthLevel::from_used_pct(95.0), HealthLevel::Warning);
        assert_eq!(HealthLevel::from_used_pct(95.01), HealthLevel::Critical);
        assert_eq!(HealthLevel::from_used_pct(100.0), HealthLevel::Critical);
        assert_eq!(HealthLevel::from_used_pct(f64::NAN), HealthLevel::Normal);
        assert_eq!(HealthLevel::from_used_pct(-5.0), HealthLevel::Normal);
    }

    #[test]
    fn health_colors_match_spec() {
        assert_eq!(HealthLevel::Normal.colorref(), COLOR_NORMAL);
        assert_eq!(HealthLevel::Warning.colorref(), COLOR_AMBER);
        assert_eq!(HealthLevel::Critical.colorref(), COLOR_RED);
        assert_eq!(HealthLevel::Warning.css_hex(), "#F7B500");
        assert_eq!(HealthLevel::Critical.css_hex(), "#E81123");
    }

    #[test]
    fn zero_capacity_drive_is_safe() {
        let card = DriveCard::new("E:\\", "", "", 0, 0);
        assert_eq!(card.letter, "E:");
        assert_eq!(card.used_bytes(), 0);
        assert_eq!(card.used_pct(), 0.0);
        assert_eq!(card.free_pct(), 0.0);
        assert_eq!(card.health(), HealthLevel::Normal);
        assert_eq!(card.bar_fill_width(200), 0);
        assert_eq!(card.display_title(), "Dysk lokalny (E:)");
        assert_eq!(card.format_summary_pl(), "Brak danych o pojemności");
    }

    #[test]
    fn free_bytes_clamped_to_total() {
        let card = DriveCard::new("C:", "System", "NTFS", 100 * GIB, 150 * GIB);
        assert_eq!(card.free_bytes, 100 * GIB);
        assert_eq!(card.used_bytes(), 0);
        assert_eq!(card.used_pct(), 0.0);
        assert_eq!(card.free_pct(), 100.0);
    }

    #[test]
    fn percentages_and_bar_metrics_compute_correctly() {
        let card = DriveCard::new("C:", "System", "NTFS", 500 * GIB, 120 * GIB);
        assert_eq!(card.used_bytes(), 380 * GIB);
        assert!((card.used_pct() - 76.0).abs() < 1e-6);
        assert!((card.free_pct() - 24.0).abs() < 1e-6);
        assert!((card.used_pct() + card.free_pct() - 100.0).abs() < 1e-9);
        assert_eq!(card.health(), HealthLevel::Normal);
        assert_eq!(card.bar_color(), COLOR_NORMAL);

        let metrics = card.bar_metrics(200);
        assert_eq!(metrics.fill_px, 152);
        assert_eq!(metrics.fill_color, COLOR_NORMAL);
        assert_eq!(metrics.track_color, COLOR_TRACK);
    }

    #[test]
    fn polish_formatting_output() {
        assert_eq!(format_bytes_pl(0), "0 B");
        assert_eq!(format_bytes_pl(999), "999 B");
        assert_eq!(format_bytes_pl(1000), "1 000 B");
        assert_eq!(format_bytes_pl(1536), "1,5 KB");
        assert_eq!(format_bytes_pl(500 * GIB), "500,0 GB");
        assert_eq!(format_pct_pl(85.5, 1), "85,5%");
        assert_eq!(format_pct_int_pl(75.6), "76%");
        assert_eq!(format_pct_int_pl(f64::NAN), "0%");

        let warn = DriveCard::new("D:", "Dane", "NTFS", 100 * GIB, 10 * GIB);
        assert_eq!(warn.health(), HealthLevel::Warning);
        assert_eq!(warn.bar_color(), COLOR_AMBER);
        assert_eq!(warn.format_summary_pl(), "Wolne: 10,0 GB z 100,0 GB (10%)");
        assert_eq!(warn.format_usage_pl(), "Użyto: 90,0 GB / 100,0 GB (90%)");
        assert_eq!(warn.format_health_line_pl(), "Mało miejsca — użyto 90%");
        assert!(warn.format_tooltip_pl().contains("Dane (D:) [NTFS]"));
        assert!(warn.format_tooltip_pl().contains("Mało miejsca — użyto 90%"));

        let crit = DriveCard::new("C:", "System", "NTFS", 100 * GIB, 2 * GIB);
        assert_eq!(crit.health(), HealthLevel::Critical);
        assert_eq!(crit.bar_color(), COLOR_RED);
        assert_eq!(crit.format_health_line_pl(), "Krytycznie mało miejsca — użyto 98%");
    }

    #[test]
    fn ascii_bar_renders_expected_length() {
        let card = DriveCard::new("C:", "System", "NTFS", 100 * GIB, 25 * GIB);
        assert_eq!(card.format_bar_ascii(0), "[]");
        assert_eq!(card.format_bar_ascii(8), "[██████░░]");
    }
}
