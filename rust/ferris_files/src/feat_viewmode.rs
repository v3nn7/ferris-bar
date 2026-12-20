//! View mode definitions and layout/hit-test geometry (pure Rust, zero external crates).
//!
//! Edition 2021. Supports four Explorer-style view modes (`Details`, `Icons`,
//! `Compact`, `Tiles`) with Polish UI labels, responsive grid metrics, O(1)
//! item rectangle computation, scroll-aware hit-testing, and keyboard grid
//! navigation helpers.

use std::fmt;

/// Default horizontal outer padding in logical pixels.
pub const DEFAULT_PADDING_X: i32 = 8;

/// Default vertical outer padding in logical pixels.
pub const DEFAULT_PADDING_Y: i32 = 6;

/// Minimum width for a single `Details` row in logical pixels.
pub const MIN_DETAILS_ROW_WIDTH: i32 = 120;

/// Supported file list view modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ViewMode {
    /// Tabular single-column rows with metadata columns.
    #[default]
    Details,
    /// Large icon grid with centered captions below each icon.
    Icons,
    /// Compact multi-column list of narrow icon+name rows.
    Compact,
    /// Medium cards with icon on the left and title + metadata on the right.
    Tiles,
}

impl ViewMode {
    /// All view modes in canonical cycle order.
    pub const ALL: [ViewMode; 4] = [
        ViewMode::Details,
        ViewMode::Icons,
        ViewMode::Compact,
        ViewMode::Tiles,
    ];

    /// Full Polish label for menus, tooltips, and accessibility.
    pub const fn label_pl(self) -> &'static str {
        match self {
            ViewMode::Details => "Szczegóły",
            ViewMode::Icons => "Ikony",
            ViewMode::Compact => "Lista kompaktowa",
            ViewMode::Tiles => "Kafelki",
        }
    }

    /// Short Polish label suitable for compact toolbar buttons.
    pub const fn short_label_pl(self) -> &'static str {
        match self {
            ViewMode::Details => "Szczegóły",
            ViewMode::Icons => "Ikony",
            ViewMode::Compact => "Kompaktowy",
            ViewMode::Tiles => "Kafelki",
        }
    }

    /// Polish tooltip description explaining what this view mode shows.
    pub const fn description_pl(self) -> &'static str {
        match self {
            ViewMode::Details => "Wyświetla pliki jako listę z kolumnami szczegółów",
            ViewMode::Icons => "Wyświetla pliki jako siatkę dużych ikon",
            ViewMode::Compact => "Wyświetla pliki w gęstych kolumnach",
            ViewMode::Tiles => "Wyświetla pliki jako kafelki z podstawowymi informacjami",
        }
    }

    /// Stable ASCII identifier for config/session persistence.
    pub const fn as_key(self) -> &'static str {
        match self {
            ViewMode::Details => "details",
            ViewMode::Icons => "icons",
            ViewMode::Compact => "compact",
            ViewMode::Tiles => "tiles",
        }
    }

    /// Parses a persisted view mode key (case-insensitive).
    pub fn from_key(key: &str) -> Option<Self> {
        match key.trim().to_ascii_lowercase().as_str() {
            "details" | "szczegoly" | "szczegóły" => Some(ViewMode::Details),
            "icons" | "ikony" => Some(ViewMode::Icons),
            "compact" | "list" | "kompaktowy" => Some(ViewMode::Compact),
            "tiles" | "kafelki" => Some(ViewMode::Tiles),
            _ => None,
        }
    }

    /// Returns the next view mode in cycle order.
    pub const fn next(self) -> Self {
        next_view_mode(self)
    }

    /// Returns the previous view mode in cycle order.
    pub const fn prev(self) -> Self {
        prev_view_mode(self)
    }

    /// Returns whether this mode renders sortable column headers.
    pub const fn shows_columns(self) -> bool {
        matches!(self, ViewMode::Details)
    }

    /// Returns whether this mode displays secondary metadata text per item.
    pub const fn shows_secondary_text(self) -> bool {
        matches!(self, ViewMode::Details | ViewMode::Tiles)
    }

    /// Default icon size in logical pixels for this mode.
    pub const fn default_icon_size(self) -> i32 {
        match self {
            ViewMode::Details => 16,
            ViewMode::Icons => 64,
            ViewMode::Compact => 16,
            ViewMode::Tiles => 48,
        }
    }

    /// Computes responsive [`GridMetrics`] using default viewport padding.
    pub fn metrics(self, viewport_width: i32) -> GridMetrics {
        GridMetrics::for_mode(self, viewport_width)
    }

    /// Computes responsive [`GridMetrics`] with custom outer padding.
    pub fn metrics_with_padding(
        self,
        viewport_width: i32,
        padding_x: i32,
        padding_y: i32,
    ) -> GridMetrics {
        GridMetrics::for_mode_with_padding(self, viewport_width, padding_x, padding_y)
    }
}

impl fmt::Display for ViewMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_pl())
    }
}

/// Cycles to the next view mode: `Details -> Icons -> Compact -> Tiles -> Details`.
pub const fn next_view_mode(current: ViewMode) -> ViewMode {
    match current {
        ViewMode::Details => ViewMode::Icons,
        ViewMode::Icons => ViewMode::Compact,
        ViewMode::Compact => ViewMode::Tiles,
        ViewMode::Tiles => ViewMode::Details,
    }
}

/// Cycles to the previous view mode: `Details -> Tiles -> Compact -> Icons -> Details`.
pub const fn prev_view_mode(current: ViewMode) -> ViewMode {
    match current {
        ViewMode::Details => ViewMode::Tiles,
        ViewMode::Tiles => ViewMode::Compact,
        ViewMode::Compact => ViewMode::Icons,
        ViewMode::Icons => ViewMode::Details,
    }
}

/// Axis-aligned item rectangle in content-space logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl ItemRect {
    /// Creates a new rectangle.
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    /// Exclusive right edge (`x + w`).
    pub const fn right(self) -> i32 {
        self.x + self.w
    }

    /// Exclusive bottom edge (`y + h`).
    pub const fn bottom(self) -> i32 {
        self.y + self.h
    }

    /// Returns `true` if width or height is non-positive.
    pub const fn is_empty(self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    /// Returns `true` if `(px, py)` falls inside `[x, x + w) x [y, y + h)`.
    pub const fn contains(self, px: i32, py: i32) -> bool {
        self.w > 0
            && self.h > 0
            && px >= self.x
            && px < self.x + self.w
            && py >= self.y
            && py < self.y + self.h
    }
}

/// Layout parameters describing how items are arranged for a [`ViewMode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridMetrics {
    pub mode: ViewMode,
    pub viewport_width: i32,
    pub item_width: i32,
    pub item_height: i32,
    pub gap_x: i32,
    pub gap_y: i32,
    pub padding_x: i32,
    pub padding_y: i32,
    pub icon_size: i32,
    pub columns: usize,
}

impl GridMetrics {
    /// Builds responsive layout metrics for `mode` and `viewport_width` using
    /// [`DEFAULT_PADDING_X`] and [`DEFAULT_PADDING_Y`].
    pub fn for_mode(mode: ViewMode, viewport_width: i32) -> Self {
        Self::for_mode_with_padding(mode, viewport_width, DEFAULT_PADDING_X, DEFAULT_PADDING_Y)
    }

    /// Builds responsive layout metrics for `mode`, `viewport_width`, and custom padding.
    pub fn for_mode_with_padding(
        mode: ViewMode,
        viewport_width: i32,
        padding_x: i32,
        padding_y: i32,
    ) -> Self {
        let padding_x = padding_x.max(0);
        let padding_y = padding_y.max(0);
        let viewport_width = viewport_width.max(0);
        let available = (viewport_width - 2 * padding_x).max(0);

        let (item_width, item_height, gap_x, gap_y, columns) = match mode {
            ViewMode::Details => (available.max(MIN_DETAILS_ROW_WIDTH), 34, 0, 0, 1),
            ViewMode::Icons => {
                let w = 112;
                let gx = 12;
                (w, 108, gx, 12, calc_columns(available, w, gx))
            }
            ViewMode::Compact => {
                let w = 220;
                let gx = 8;
                (w, 26, gx, 2, calc_columns(available, w, gx))
            }
            ViewMode::Tiles => {
                let w = 260;
                let gx = 12;
                (w, 68, gx, 10, calc_columns(available, w, gx))
            }
        };

        Self {
            mode,
            viewport_width,
            item_width,
            item_height,
            gap_x,
            gap_y,
            padding_x,
            padding_y,
            icon_size: mode.default_icon_size(),
            columns: columns.max(1),
        }
    }

    /// Horizontal distance from the start of one column to the next.
    pub const fn col_stride(&self) -> i32 {
        self.item_width + self.gap_x
    }

    /// Vertical distance from the start of one row to the next.
    pub const fn row_stride(&self) -> i32 {
        self.item_height + self.gap_y
    }

    /// Number of rows required to lay out `item_count` items.
    pub fn row_count(&self, item_count: usize) -> usize {
        if item_count == 0 {
            return 0;
        }
        let cols = self.columns.max(1);
        (item_count + cols - 1) / cols
    }

    /// Total scrollable content height in logical pixels for `item_count` items.
    pub fn content_height(&self, item_count: usize) -> i32 {
        let rows = self.row_count(item_count);
        if rows == 0 {
            return 0;
        }
        let items_h = (rows as i32) * self.item_height;
        let gaps_h = ((rows - 1) as i32) * self.gap_y;
        2 * self.padding_y + items_h + gaps_h
    }

    /// Returns a conservative half-open item index range `[start, end)` visible
    /// inside `[scroll_y, scroll_y + viewport_height)`.
    pub fn visible_range(
        &self,
        item_count: usize,
        scroll_y: i32,
        viewport_height: i32,
    ) -> (usize, usize) {
        if item_count == 0 || viewport_height <= 0 {
            return (0, 0);
        }
        let stride = self.row_stride();
        if stride <= 0 {
            return (0, item_count);
        }

        let top = (scroll_y - self.padding_y).max(0);
        let bottom = (scroll_y.saturating_add(viewport_height) - self.padding_y).max(0);

        let first_row = (top / stride) as usize;
        let last_row = if bottom == 0 {
            0
        } else {
            ((bottom - 1) / stride) as usize
        };

        let cols = self.columns.max(1);
        let start = first_row.saturating_mul(cols).min(item_count);
        let end = last_row
            .saturating_add(1)
            .saturating_mul(cols)
            .min(item_count);
        (start, end.max(start))
    }

    /// Moves focus from `current` by `(dx, dy)` grid cells, clamped to valid indices.
    pub fn navigate(&self, current: usize, item_count: usize, dx: i32, dy: i32) -> Option<usize> {
        if item_count == 0 {
            return None;
        }
        let cols = self.columns.max(1) as isize;
        let idx = current.min(item_count - 1) as isize;
        let next = idx + (dx as isize) + (dy as isize) * cols;
        if next < 0 {
            Some(0)
        } else if next as usize >= item_count {
            Some(item_count - 1)
        } else {
            Some(next as usize)
        }
    }
}

fn calc_columns(available_width: i32, item_width: i32, gap_x: i32) -> usize {
    if available_width <= item_width || item_width <= 0 {
        return 1;
    }
    let stride = item_width + gap_x.max(0);
    if stride <= 0 {
        return 1;
    }
    ((available_width + gap_x.max(0)) / stride).max(1) as usize
}

/// Computes the content-space bounding rectangle for item `index`.
pub fn compute_item_rect(index: usize, metrics: &GridMetrics) -> ItemRect {
    let cols = metrics.columns.max(1);
    let col = index % cols;
    let row = index / cols;
    let x = metrics.padding_x + (col as i32) * metrics.col_stride();
    let y = metrics.padding_y + (row as i32) * metrics.row_stride();
    ItemRect::new(x, y, metrics.item_width, metrics.item_height)
}

/// Computes the viewport-space bounding rectangle for item `index` at `scroll_y`.
pub fn compute_item_rect_scrolled(index: usize, metrics: &GridMetrics, scroll_y: i32) -> ItemRect {
    let mut rect = compute_item_rect(index, metrics);
    rect.y = rect.y.saturating_sub(scroll_y);
    rect
}

/// Hit-tests viewport coordinates `(px, py)` at vertical scroll offset `scroll_y`
/// against `item_count` items laid out with `metrics`.
///
/// Returns `Some(index)` if the point lies strictly inside an item rectangle,
/// or `None` if it falls in outer padding, a gap between items, or past the
/// last item. Runs in O(1) time.
pub fn hit_test_view_item(
    px: i32,
    py: i32,
    scroll_y: i32,
    item_count: usize,
    metrics: &GridMetrics,
) -> Option<usize> {
    if item_count == 0 || metrics.item_width <= 0 || metrics.item_height <= 0 {
        return None;
    }

    let content_x = px.checked_sub(metrics.padding_x)?;
    let content_y = py.checked_add(scroll_y)?.checked_sub(metrics.padding_y)?;
    if content_x < 0 || content_y < 0 {
        return None;
    }

    let col_stride = metrics.col_stride();
    let row_stride = metrics.row_stride();
    if col_stride <= 0 || row_stride <= 0 {
        return None;
    }

    let col = (content_x / col_stride) as usize;
    let row = (content_y / row_stride) as usize;
    let cols = metrics.columns.max(1);
    if col >= cols {
        return None;
    }

    let in_cell_x = content_x % col_stride;
    let in_cell_y = content_y % row_stride;
    if in_cell_x >= metrics.item_width || in_cell_y >= metrics.item_height {
        return None;
    }

    let idx = row.checked_mul(cols)?.checked_add(col)?;
    if idx < item_count {
        Some(idx)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycle_next_and_prev_roundtrip() {
        let mut mode = ViewMode::Details;
        let expected_next = [
            ViewMode::Icons,
            ViewMode::Compact,
            ViewMode::Tiles,
            ViewMode::Details,
        ];
        for exp in expected_next {
            mode = next_view_mode(mode);
            assert_eq!(mode, exp);
        }

        let expected_prev = [
            ViewMode::Tiles,
            ViewMode::Compact,
            ViewMode::Icons,
            ViewMode::Details,
        ];
        for exp in expected_prev {
            mode = prev_view_mode(mode);
            assert_eq!(mode, exp);
        }
        assert_eq!(ViewMode::default(), ViewMode::Details);
        assert_eq!(ViewMode::Details.next(), ViewMode::Icons);
        assert_eq!(ViewMode::Details.prev(), ViewMode::Tiles);
    }

    #[test]
    fn polish_labels_and_keys() {
        assert_eq!(ViewMode::Details.label_pl(), "Szczegóły");
        assert_eq!(ViewMode::Icons.label_pl(), "Ikony");
        assert_eq!(ViewMode::Compact.label_pl(), "Lista kompaktowa");
        assert_eq!(ViewMode::Tiles.label_pl(), "Kafelki");
        assert_eq!(ViewMode::Compact.short_label_pl(), "Kompaktowy");
        assert_eq!(format!("{}", ViewMode::Tiles), "Kafelki");

        for mode in ViewMode::ALL {
            assert!(!mode.label_pl().is_empty());
            assert!(!mode.short_label_pl().is_empty());
            assert!(!mode.description_pl().is_empty());
            assert_eq!(ViewMode::from_key(mode.as_key()), Some(mode));
        }
        assert_eq!(ViewMode::from_key("  ICONS "), Some(ViewMode::Icons));
        assert_eq!(ViewMode::from_key("szczegóły"), Some(ViewMode::Details));
        assert_eq!(ViewMode::from_key("unknown"), None);
    }

    #[test]
    fn details_metrics_single_column_full_width() {
        let m = GridMetrics::for_mode(ViewMode::Details, 800);
        assert_eq!(m.columns, 1);
        assert_eq!(m.item_width, 800 - 2 * DEFAULT_PADDING_X);
        assert_eq!(m.item_height, 34);
        assert!(m.mode.shows_columns());
        assert!(m.mode.shows_secondary_text());

        let r0 = compute_item_rect(0, &m);
        let r1 = compute_item_rect(1, &m);
        assert_eq!(r0, ItemRect::new(DEFAULT_PADDING_X, DEFAULT_PADDING_Y, m.item_width, 34));
        assert_eq!(r1.y, r0.bottom());
        assert_eq!(m.content_height(10), 2 * DEFAULT_PADDING_Y + 340);
    }

    #[test]
    fn narrow_viewport_clamps_to_one_column() {
        for mode in ViewMode::ALL {
            let m = GridMetrics::for_mode(mode, 40);
            assert_eq!(m.columns, 1);
            assert!(m.item_width > 0);
            assert!(m.item_height > 0);
        }
        let d = GridMetrics::for_mode(ViewMode::Details, 0);
        assert_eq!(d.item_width, MIN_DETAILS_ROW_WIDTH);
    }

    #[test]
    fn icons_grid_columns_and_fit() {
        // padding_x = 8 => available = 500 - 16 = 484
        // item_width = 112, gap_x = 12 => stride = 124
        // (484 + 12) / 124 = 496 / 124 = 4 columns
        let m = GridMetrics::for_mode(ViewMode::Icons, 500);
        assert_eq!(m.columns, 4);
        assert_eq!(m.icon_size, 64);

        let last_in_row = compute_item_rect(3, &m);
        assert!(last_in_row.right() <= 500 - m.padding_x);

        let first_next_row = compute_item_rect(4, &m);
        assert_eq!(first_next_row.x, m.padding_x);
        assert_eq!(first_next_row.y, last_in_row.bottom() + m.gap_y);
        assert_eq!(m.row_count(0), 0);
        assert_eq!(m.row_count(4), 1);
        assert_eq!(m.row_count(5), 2);
        assert_eq!(m.content_height(0), 0);
        assert_eq!(
            m.content_height(5),
            2 * m.padding_y + 2 * m.item_height + m.gap_y
        );
    }

    #[test]
    fn hit_test_exact_edges_and_gaps() {
        let m = GridMetrics::for_mode(ViewMode::Tiles, 600);
        // available = 584, item_width = 260, gap_x = 12 => 2 cols
        assert_eq!(m.columns, 2);
        let count = 5;

        for idx in 0..count {
            let r = compute_item_rect(idx, &m);
            assert_eq!(hit_test_view_item(r.x, r.y, 0, count, &m), Some(idx));
            assert_eq!(
                hit_test_view_item(r.right() - 1, r.bottom() - 1, 0, count, &m),
                Some(idx)
            );
            // Right/bottom exclusive boundaries fall in gap or outside.
            assert_ne!(hit_test_view_item(r.right(), r.y, 0, count, &m), Some(idx));
            assert_ne!(hit_test_view_item(r.x, r.bottom(), 0, count, &m), Some(idx));
        }

        // Gap between col 0 and col 1.
        let r0 = compute_item_rect(0, &m);
        assert_eq!(hit_test_view_item(r0.right() + 2, r0.y + 4, 0, count, &m), None);
        // Gap between row 0 and row 1.
        assert_eq!(hit_test_view_item(r0.x + 4, r0.bottom() + 2, 0, count, &m), None);
        // Empty slot after last item (row 2, col 1 -> index 5).
        let r5 = compute_item_rect(5, &m);
        assert_eq!(hit_test_view_item(r5.x + 5, r5.y + 5, 0, count, &m), None);
        // Outer padding.
        assert_eq!(hit_test_view_item(0, 0, 0, count, &m), None);
        // Empty list.
        assert_eq!(hit_test_view_item(r0.x, r0.y, 0, 0, &m), None);
    }

    #[test]
    fn hit_test_with_scroll_offset() {
        let m = GridMetrics::for_mode(ViewMode::Compact, 700);
        let count = 40;
        let scroll_y = 140;
        let target = 21;
        let sr = compute_item_rect_scrolled(target, &m, scroll_y);
        assert_eq!(
            hit_test_view_item(sr.x + 10, sr.y + 10, scroll_y, count, &m),
            Some(target)
        );
        // Confirm same viewport point hits a different item when scroll changes.
        assert_ne!(
            hit_test_view_item(sr.x + 10, sr.y + 10, 0, count, &m),
            Some(target)
        );
    }

    #[test]
    fn visible_range_tracks_scroll_window() {
        let m = GridMetrics::for_mode(ViewMode::Details, 600);
        assert_eq!(m.visible_range(0, 0, 300), (0, 0));
        assert_eq!(m.visible_range(50, 0, 0), (0, 0));

        // 34px row height, 6px top padding: viewport [0, 100) covers rows 0..3
        let (start, end) = m.visible_range(50, 0, 100);
        assert_eq!((start, end), (0, 3));

        // Scrolled past first two rows
        let (s2, e2) = m.visible_range(50, 6 + 2 * 34, 68);
        assert_eq!((s2, e2), (2, 4));
    }

    #[test]
    fn grid_navigation_clamps_bounds() {
        let m = GridMetrics::for_mode(ViewMode::Icons, 500);
        assert_eq!(m.columns, 4);
        assert_eq!(m.navigate(0, 0, 1, 0), None);
        assert_eq!(m.navigate(0, 10, -1, 0), Some(0));
        assert_eq!(m.navigate(0, 10, 1, 0), Some(1));
        assert_eq!(m.navigate(1, 10, 0, 1), Some(5));
        assert_eq!(m.navigate(7, 10, 0, 1), Some(9));
        assert_eq!(m.navigate(2, 10, 0, -1), Some(0));
    }

    #[test]
    fn mode_capability_flags() {
        assert!(!ViewMode::Icons.shows_columns());
        assert!(!ViewMode::Compact.shows_columns());
        assert!(!ViewMode::Tiles.shows_columns());
        assert!(ViewMode::Details.shows_columns());

        assert!(ViewMode::Details.shows_secondary_text());
        assert!(ViewMode::Tiles.shows_secondary_text());
        assert!(!ViewMode::Icons.shows_secondary_text());
        assert!(!ViewMode::Compact.shows_secondary_text());
    }
}
