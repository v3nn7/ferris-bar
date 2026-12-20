//! Win11 Explorer File List polish helpers (pure layout, state, and formatting).
//!
//! Zero external dependencies; edition 2021. Designed to be used by `ferris_files`
//! for consistent Win11-style columns, subtle group headers, row visual states,
//! sleek overlay scrollbar geometry, Polish date formatting, and minimal status bar.

/// Default height of a file row in logical pixels.
pub const ROW_HEIGHT: i32 = 34;

/// Default height of the column header strip in logical pixels.
pub const HEADER_HEIGHT: i32 = 30;

/// Default height of a subtle group header strip (`Dzisiaj`, `Wczoraj`, `Wcześniej`).
pub const GROUP_HEADER_HEIGHT: i32 = 28;

/// Width of the sleek rounded pill scrollbar thumb.
pub const SCROLLBAR_WIDTH: i32 = 6;

/// Minimum height of the scrollbar thumb in logical pixels.
pub const SCROLLBAR_MIN_THUMB: i32 = 28;

/// Default height of the bottom status bar.
pub const STATUS_BAR_HEIGHT: i32 = 26;

/// Corner radius for row hover/selection highlight pills.
pub const ROW_CORNER_RADIUS: i32 = 4;

/// Horizontal spacing between adjacent columns.
pub const COL_GAP: i32 = 10;

/// Visual state for a file list row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowState {
    Normal,
    Hovered,
    Selected,
    SelectedHovered,
}

impl RowState {
    /// Derives the row visual state from selection and hover flags.
    pub fn from_flags(selected: bool, hovered: bool) -> Self {
        match (selected, hovered) {
            (true, true) => Self::SelectedHovered,
            (true, false) => Self::Selected,
            (false, true) => Self::Hovered,
            (false, false) => Self::Normal,
        }
    }
}

/// Computed horizontal geometry for the four Explorer detail columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnLayout {
    pub name_x: i32,
    pub name_w: i32,
    pub date_x: i32,
    pub date_w: i32,
    pub type_x: i32,
    pub type_w: i32,
    pub size_x: i32,
    pub size_w: i32,
}

/// Computes responsive column positions and widths inside `[list_x, list_x + list_w]`.
///
/// The size column is right-aligned to the inner trailing edge (leaving room for the
/// sleek `6px` overlay scrollbar). All widths are clamped to non-negative values even
/// for very narrow viewports.
pub fn compute_columns(list_x: i32, list_w: i32) -> ColumnLayout {
    let total_w = list_w.max(0);
    let left_pad = if total_w >= 240 { 8 } else { 0 };
    let right_pad = if total_w >= 240 { 14 } else { 0 };
    let inner_w = (total_w - left_pad - right_pad).max(0);
    let gap = if inner_w >= 360 { COL_GAP } else { 4 };
    let gaps_total = gap * 3;
    let usable = (inner_w - gaps_total).max(0);

    let (mut date_w, mut type_w, mut size_w) = if usable >= 520 {
        let s = (usable * 13 / 100).clamp(80, 120);
        let t = (usable * 18 / 100).clamp(96, 172);
        let d = (usable * 20 / 100).clamp(124, 168);
        (d, t, s)
    } else {
        let s = usable * 17 / 100;
        let t = usable * 20 / 100;
        let d = usable * 23 / 100;
        (d, t, s)
    };

    let mut name_w = usable - date_w - type_w - size_w;
    if name_w < 0 {
        name_w = 0;
        date_w = 0;
        type_w = 0;
        size_w = usable;
    }

    let name_x = list_x + left_pad;
    let date_x = name_x + name_w + gap;
    let type_x = date_x + date_w + gap;
    let size_x = type_x + type_w + gap;

    ColumnLayout {
        name_x,
        name_w,
        date_x,
        date_w,
        type_x,
        type_w,
        size_x,
        size_w,
    }
}

/// Logical recency bucket for grouping files by modification date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgeGroup {
    Today,
    Yesterday,
    EarlierWeek,
    Older,
}

impl AgeGroup {
    /// Returns the subtle Polish Win11 Explorer group header label.
    ///
    /// Deliberately omits item counts and loud styling (e.g. `"Dzisiaj"`,
    /// never `"Dzisiaj (19)"`).
    pub fn label(self) -> &'static str {
        match self {
            Self::Today => "Dzisiaj",
            Self::Yesterday => "Wczoraj",
            Self::EarlierWeek | Self::Older => "Wcześniej",
        }
    }
}

/// Classifies an ISO-like date string into an [`AgeGroup`].
pub fn classify_age_group(
    date_str: &str,
    today_prefix: &str,
    yesterday_prefix: &str,
) -> AgeGroup {
    let d = date_str.trim();
    let today = today_prefix.trim();
    let yesterday = yesterday_prefix.trim();

    if !today.is_empty() && d.starts_with(today) {
        return AgeGroup::Today;
    }
    if !yesterday.is_empty() && d.starts_with(yesterday) {
        return AgeGroup::Yesterday;
    }

    if let (Some(day_d), Some(day_today)) = (parse_iso_days(d), parse_iso_days(today)) {
        let diff = day_today - day_d;
        if (2..=7).contains(&diff) {
            return AgeGroup::EarlierWeek;
        }
    }

    AgeGroup::Older
}

/// Classifies a date string and returns its subtle Polish group label
/// (`"Dzisiaj"`, `"Wczoraj"`, or `"Wcześniej"`).
pub fn classify_group_label(
    date_str: &str,
    today_prefix: &str,
    yesterday_prefix: &str,
) -> &'static str {
    classify_age_group(date_str, today_prefix, yesterday_prefix).label()
}

/// Vertical geometry for the sleek `6px` rounded pill scrollbar thumb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollThumb {
    pub track_y: i32,
    pub track_h: i32,
    pub thumb_y: i32,
    pub thumb_h: i32,
}

/// Computes scrollbar thumb geometry, or `None` if scrolling is not needed.
///
/// Guarantees a minimum thumb height of `28px` (clamped to `track_h` if the track
/// itself is shorter than `28px`).
pub fn compute_scrollbar(
    viewport_h: i32,
    content_h: i32,
    scroll_y: i32,
    track_y: i32,
    track_h: i32,
) -> Option<ScrollThumb> {
    if viewport_h <= 0 || track_h <= 0 || content_h <= viewport_h {
        return None;
    }

    let raw_thumb = (track_h as i64 * viewport_h as i64) / content_h as i64;
    let min_thumb = SCROLLBAR_MIN_THUMB.min(track_h);
    let thumb_h = (raw_thumb as i32).clamp(min_thumb, track_h);

    let max_scroll = content_h - viewport_h;
    let clamped_scroll = scroll_y.clamp(0, max_scroll);
    let travel = (track_h - thumb_h).max(0);
    let thumb_y = track_y + ((travel as i64 * clamped_scroll as i64) / max_scroll as i64) as i32;

    Some(ScrollThumb {
        track_y,
        track_h,
        thumb_y,
        thumb_h,
    })
}

/// Formats the minimal Win11 Explorer status bar text in Polish.
///
/// Examples:
/// - `format_status(55, 0, "")` -> `"Elementy: 55"`
/// - `format_status(55, 1, "61,2 KB")` -> `"Elementy: 55   |   Wybrano: 1 (61,2 KB)"`
/// - `format_status(55, 3, "")` -> `"Elementy: 55   |   Wybrano: 3"`
pub fn format_status(total: usize, selected: usize, selected_size_str: &str) -> String {
    if selected == 0 {
        return format!("Elementy: {total}");
    }
    let size = selected_size_str.trim();
    if size.is_empty() {
        format!("Elementy: {total}   |   Wybrano: {selected}")
    } else {
        format!("Elementy: {total}   |   Wybrano: {selected} ({size})")
    }
}

/// Converts an ISO date-time string (`"2026-12-19 22:11"`) to Polish Win11 Explorer
/// format (`"19.12.2026 22:11"`).
///
/// Also supports `'T'` separators and date-only strings (`"2026-12-19"` -> `"19.12.2026"`).
/// Non-ISO strings are returned trimmed as-is.
pub fn format_win11_date(iso: &str) -> String {
    let s = iso.trim();
    let bytes = s.as_bytes();
    if bytes.len() >= 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[0..4].iter().all(|b| b.is_ascii_digit())
        && bytes[5..7].iter().all(|b| b.is_ascii_digit())
        && bytes[8..10].iter().all(|b| b.is_ascii_digit())
    {
        let year = &s[0..4];
        let month = &s[5..7];
        let day = &s[8..10];
        if bytes.len() >= 16
            && (bytes[10] == b' ' || bytes[10] == b'T')
            && bytes[13] == b':'
            && bytes[11..13].iter().all(|b| b.is_ascii_digit())
            && bytes[14..16].iter().all(|b| b.is_ascii_digit())
        {
            let time = &s[11..16];
            return format!("{day}.{month}.{year} {time}");
        }
        return format!("{day}.{month}.{year}");
    }
    s.to_string()
}

/// Parses the leading `YYYY-MM-DD` portion of `s` into days since civil epoch (1970-01-01).
fn parse_iso_days(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let y: i64 = s[0..4].parse().ok()?;
    let m: i64 = s[5..7].parse().ok()?;
    let d: i64 = s[8..10].parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(days_from_civil(y, m, d))
}

/// Howard Hinnant's civil-from-days inverse: converts (year, month, day) to days since 1970-01-01.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_state_transitions() {
        assert_eq!(RowState::from_flags(false, false), RowState::Normal);
        assert_eq!(RowState::from_flags(false, true), RowState::Hovered);
        assert_eq!(RowState::from_flags(true, false), RowState::Selected);
        assert_eq!(RowState::from_flags(true, true), RowState::SelectedHovered);
    }

    #[test]
    fn compute_columns_standard_width() {
        let cols = compute_columns(220, 900);
        assert_eq!(cols.name_x, 228);
        assert!(cols.name_w > cols.date_w);
        assert!(cols.date_x > cols.name_x + cols.name_w);
        assert!(cols.type_x > cols.date_x + cols.date_w);
        assert!(cols.size_x > cols.type_x + cols.type_w);
        // Right-aligned size column ends at list_x + list_w - right_pad (14px)
        assert_eq!(cols.size_x + cols.size_w, 220 + 900 - 14);
    }

    #[test]
    fn compute_columns_narrow_and_zero_width() {
        let narrow = compute_columns(10, 180);
        assert!(narrow.name_w >= 0);
        assert!(narrow.date_w >= 0);
        assert!(narrow.type_w >= 0);
        assert!(narrow.size_w >= 0);
        assert!(narrow.size_x + narrow.size_w <= 10 + 180);

        let zero = compute_columns(50, 0);
        assert_eq!(zero.name_w, 0);
        assert_eq!(zero.date_w, 0);
        assert_eq!(zero.type_w, 0);
        assert_eq!(zero.size_w, 0);
    }

    #[test]
    fn classify_group_labels_subtle_polish() {
        let today = "2026-12-19";
        let yesterday = "2026-12-18";

        assert_eq!(
            classify_age_group("2026-12-19 22:11", today, yesterday),
            AgeGroup::Today
        );
        assert_eq!(
            classify_group_label("2026-12-19 22:11", today, yesterday),
            "Dzisiaj"
        );
        assert_eq!(
            classify_age_group("2026-12-18 09:05", today, yesterday),
            AgeGroup::Yesterday
        );
        assert_eq!(
            classify_group_label("2026-12-18 09:05", today, yesterday),
            "Wczoraj"
        );
        assert_eq!(
            classify_age_group("2026-12-15 12:00", today, yesterday),
            AgeGroup::EarlierWeek
        );
        assert_eq!(
            classify_group_label("2026-12-15 12:00", today, yesterday),
            "Wcześniej"
        );
        assert_eq!(
            classify_age_group("2026-01-03 08:30", today, yesterday),
            AgeGroup::Older
        );
        assert_eq!(
            classify_group_label("2026-01-03 08:30", today, yesterday),
            "Wcześniej"
        );
    }

    #[test]
    fn compute_scrollbar_not_needed_when_fits() {
        assert_eq!(compute_scrollbar(400, 300, 0, 10, 380), None);
        assert_eq!(compute_scrollbar(400, 400, 0, 10, 380), None);
        assert_eq!(compute_scrollbar(0, 400, 0, 10, 380), None);
        assert_eq!(compute_scrollbar(400, 800, 0, 10, 0), None);
    }

    #[test]
    fn compute_scrollbar_min_thumb_and_bounds() {
        // Huge content -> thumb clamped to minimum 28px
        let top = compute_scrollbar(300, 100_000, 0, 20, 280).unwrap();
        assert_eq!(top.thumb_h, SCROLLBAR_MIN_THUMB);
        assert_eq!(top.thumb_y, 20);
        assert_eq!(top.track_y, 20);
        assert_eq!(top.track_h, 280);

        // Scrolled past bottom -> thumb clamped cleanly to bottom of track
        let bottom = compute_scrollbar(300, 100_000, 999_999, 20, 280).unwrap();
        assert_eq!(bottom.thumb_h, SCROLLBAR_MIN_THUMB);
        assert_eq!(bottom.thumb_y + bottom.thumb_h, 20 + 280);

        // Negative scroll -> clamped to top
        let neg = compute_scrollbar(300, 100_000, -50, 20, 280).unwrap();
        assert_eq!(neg.thumb_y, 20);
    }

    #[test]
    fn compute_scrollbar_midpoint() {
        let mid = compute_scrollbar(400, 800, 200, 0, 400).unwrap();
        assert_eq!(mid.thumb_h, 200);
        assert_eq!(mid.thumb_y, 100);
    }

    #[test]
    fn format_status_variants() {
        assert_eq!(format_status(55, 0, ""), "Elementy: 55");
        assert_eq!(
            format_status(55, 1, "61,2 KB"),
            "Elementy: 55   |   Wybrano: 1 (61,2 KB)"
        );
        assert_eq!(
            format_status(12, 3, "   "),
            "Elementy: 12   |   Wybrano: 3"
        );
    }

    #[test]
    fn format_win11_date_variants() {
        assert_eq!(format_win11_date("2026-12-19 22:11"), "19.12.2026 22:11");
        assert_eq!(format_win11_date("2026-12-19T22:11:45"), "19.12.2026 22:11");
        assert_eq!(format_win11_date("2026-12-19"), "19.12.2026");
        assert_eq!(format_win11_date("19.12.2026 22:11"), "19.12.2026 22:11");
        assert_eq!(format_win11_date(""), "");
    }
}
