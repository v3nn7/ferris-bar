//! Desktop icon grid layout, snapping, and marquee hit-testing.
//!
//! Pure-Rust port of the icon grid geometry and marquee selection math from
//! `FerrisDesktopIcons.cs`. Zero external crates (`std` only, edition 2021).

/// Default icon tile width in logical pixels (`FerrisDesktopIcons.TileWidth`).
pub const DEFAULT_TILE_WIDTH: f64 = 108.0;

/// Default icon tile height in logical pixels (`FerrisDesktopIcons.TileHeight`).
pub const DEFAULT_TILE_HEIGHT: f64 = 96.0;

/// Default margin around each tile in logical pixels (`FerrisDesktopIcons.TileMargin`).
pub const DEFAULT_TILE_MARGIN: f64 = 4.0;

/// Default icon bitmap size in logical pixels (`FerrisDesktopIcons.IconSize`).
pub const DEFAULT_ICON_SIZE: f64 = 42.0;

/// Default outer padding of the desktop grid container (`FerrisDesktopIcons.GridPadding`).
pub const DEFAULT_GRID_PADDING: f64 = 12.0;

/// Minimum pointer drag distance (width or height) to commit a marquee selection.
pub const MARQUEE_MIN_DRAG: f64 = 4.0;

/// Axis-aligned rectangle in logical screen/canvas pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// Creates a rectangle from origin `(x, y)` and size `(width, height)`.
    #[inline]
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Creates a normalized rectangle from any two opposite corner points.
    ///
    /// Returns an invalid (`width = -1.0, height = -1.0`) rectangle if any
    /// coordinate is non-finite.
    #[inline]
    pub fn from_points(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        if !x0.is_finite() || !y0.is_finite() || !x1.is_finite() || !y1.is_finite() {
            return Self::new(0.0, 0.0, -1.0, -1.0);
        }
        Self {
            x: x0.min(x1),
            y: y0.min(y1),
            width: (x1 - x0).abs(),
            height: (y1 - y0).abs(),
        }
    }

    /// Returns the right edge coordinate (`x + width`).
    #[inline]
    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    /// Returns the bottom edge coordinate (`y + height`).
    #[inline]
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    /// Returns the center coordinate `(x + width / 2, y + height / 2)`.
    #[inline]
    pub fn center(&self) -> (f64, f64) {
        (self.x + self.width * 0.5, self.y + self.height * 0.5)
    }

    /// Returns `true` if all components are finite and dimensions are non-negative.
    #[inline]
    pub fn is_valid(&self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }

    /// Returns `true` if this rectangle intersects `other` (including touching edges),
    /// matching WPF `Rect.IntersectsWith`. Returns `false` if either rectangle is invalid.
    #[inline]
    pub fn intersects(&self, other: &Rect) -> bool {
        if !self.is_valid() || !other.is_valid() {
            return false;
        }
        self.x <= other.right()
            && self.right() >= other.x
            && self.y <= other.bottom()
            && self.bottom() >= other.y
    }

    /// Returns `true` if point `(px, py)` lies inside or on the boundary of this rectangle.
    #[inline]
    pub fn contains_point(&self, px: f64, py: f64) -> bool {
        if !self.is_valid() || !px.is_finite() || !py.is_finite() {
            return false;
        }
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }

    /// Returns `true` if the rectangle meets the minimum marquee drag threshold.
    #[inline]
    pub fn meets_marquee_threshold(&self) -> bool {
        self.is_valid() && (self.width >= MARQUEE_MIN_DRAG || self.height >= MARQUEE_MIN_DRAG)
    }
}

/// Configuration for the vertical column-major desktop icon grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridConfig {
    pub tile_width: f64,
    pub tile_height: f64,
    pub tile_margin: f64,
    pub icon_size: f64,
    pub grid_padding: f64,
    pub origin_x: f64,
    pub origin_y: f64,
    pub work_area_width: f64,
    pub work_area_height: f64,
}

impl Default for GridConfig {
    fn default() -> Self {
        Self::new(1920.0, 1040.0)
    }
}

impl GridConfig {
    /// Creates a grid configuration for the given work area dimensions using
    /// `FerrisDesktopIcons.cs` defaults.
    pub fn new(work_area_width: f64, work_area_height: f64) -> Self {
        Self {
            tile_width: DEFAULT_TILE_WIDTH,
            tile_height: DEFAULT_TILE_HEIGHT,
            tile_margin: DEFAULT_TILE_MARGIN,
            icon_size: DEFAULT_ICON_SIZE,
            grid_padding: DEFAULT_GRID_PADDING,
            origin_x: 0.0,
            origin_y: 0.0,
            work_area_width: work_area_width.max(0.0),
            work_area_height: work_area_height.max(0.0),
        }
    }

    /// Sets the work area top-left origin (for example, monitor or taskbar inset).
    pub fn with_origin(mut self, origin_x: f64, origin_y: f64) -> Self {
        self.origin_x = origin_x;
        self.origin_y = origin_y;
        self
    }

    /// Sanitizes a potentially non-finite or negative dimension.
    #[inline]
    fn clean_non_neg(value: f64, fallback: f64) -> f64 {
        if value.is_finite() && value >= 0.0 {
            value
        } else {
            fallback
        }
    }

    #[inline]
    fn safe_tile_width(&self) -> f64 {
        let w = Self::clean_non_neg(self.tile_width, DEFAULT_TILE_WIDTH);
        if w > 0.0 {
            w
        } else {
            DEFAULT_TILE_WIDTH
        }
    }

    #[inline]
    fn safe_tile_height(&self) -> f64 {
        let h = Self::clean_non_neg(self.tile_height, DEFAULT_TILE_HEIGHT);
        if h > 0.0 {
            h
        } else {
            DEFAULT_TILE_HEIGHT
        }
    }

    #[inline]
    fn safe_tile_margin(&self) -> f64 {
        Self::clean_non_neg(self.tile_margin, 0.0)
    }

    #[inline]
    fn safe_grid_padding(&self) -> f64 {
        Self::clean_non_neg(self.grid_padding, 0.0)
    }

    #[inline]
    fn safe_origin(&self) -> (f64, f64) {
        let ox = if self.origin_x.is_finite() {
            self.origin_x
        } else {
            0.0
        };
        let oy = if self.origin_y.is_finite() {
            self.origin_y
        } else {
            0.0
        };
        (ox, oy)
    }

    /// Horizontal pitch per grid slot (`tile_width + 2 * tile_margin`).
    #[inline]
    pub fn cell_width(&self) -> f64 {
        self.safe_tile_width() + self.safe_tile_margin() * 2.0
    }

    /// Vertical pitch per grid slot (`tile_height + 2 * tile_margin`).
    #[inline]
    pub fn cell_height(&self) -> f64 {
        self.safe_tile_height() + self.safe_tile_margin() * 2.0
    }

    /// Usable inner height matching `_gridPanel.MaxHeight = Math.Max(TileHeight, wa.Height - GridPadding * 2)`.
    #[inline]
    pub fn inner_height(&self) -> f64 {
        let wa_h = Self::clean_non_neg(self.work_area_height, 0.0);
        let pad = self.safe_grid_padding();
        (wa_h - pad * 2.0).max(self.safe_tile_height())
    }

    /// Usable inner width inside the work area padding.
    #[inline]
    pub fn inner_width(&self) -> f64 {
        let wa_w = Self::clean_non_neg(self.work_area_width, 0.0);
        let pad = self.safe_grid_padding();
        (wa_w - pad * 2.0).max(self.safe_tile_width())
    }

    /// Number of icon rows that fit in a single vertical column (always `>= 1`).
    #[inline]
    pub fn rows_per_column(&self) -> usize {
        let rows = (self.inner_height() / self.cell_height()).floor();
        if rows.is_finite() && rows >= 1.0 {
            rows as usize
        } else {
            1
        }
    }

    /// Number of columns that fit inside the work area width (always `>= 1`).
    #[inline]
    pub fn max_visible_cols(&self) -> usize {
        let cols = (self.inner_width() / self.cell_width()).floor();
        if cols.is_finite() && cols >= 1.0 {
            cols as usize
        } else {
            1
        }
    }
}

/// Returns the tile bounding rectangle (excluding outer margin) for grid cell `(col, row)`.
pub fn cell_rect(config: &GridConfig, col: usize, row: usize) -> Rect {
    let (ox, oy) = config.safe_origin();
    let pad = config.safe_grid_padding();
    let margin = config.safe_tile_margin();
    let cw = config.cell_width();
    let ch = config.cell_height();

    Rect::new(
        ox + pad + (col as f64) * cw + margin,
        oy + pad + (row as f64) * ch + margin,
        config.safe_tile_width(),
        config.safe_tile_height(),
    )
}

/// Computes auto-arranged icon rectangles in column-major order, matching
/// the vertical `WrapPanel` layout in `FerrisDesktopIcons.cs`.
pub fn auto_arrange_positions(config: &GridConfig, count: usize) -> Vec<Rect> {
    let rows = config.rows_per_column();
    let mut positions = Vec::with_capacity(count);
    for i in 0..count {
        let col = i / rows;
        let row = i % rows;
        positions.push(cell_rect(config, col, row));
    }
    positions
}

/// Snaps an arbitrary point `(x, y)` to the nearest grid cell `(col, row)`
/// clamped within the visible work area (`0..max_visible_cols`, `0..rows_per_column`).
///
/// Non-finite coordinates clamp to `(0, 0)`. Both a cell's tile top-left and its
/// center round-trip back to that exact `(col, row)`.
pub fn snap_to_nearest_cell(config: &GridConfig, x: f64, y: f64) -> (usize, usize) {
    if !x.is_finite() || !y.is_finite() {
        return (0, 0);
    }

    let (ox, oy) = config.safe_origin();
    let pad = config.safe_grid_padding();
    let cw = config.cell_width();
    let ch = config.cell_height();

    let max_col = config.max_visible_cols().saturating_sub(1);
    let max_row = config.rows_per_column().saturating_sub(1);

    let local_x = ((x - ox - pad) / cw).max(0.0).floor();
    let local_y = ((y - oy - pad) / ch).max(0.0).floor();

    let col = (local_x as usize).min(max_col);
    let row = (local_y as usize).min(max_row);
    (col, row)
}

/// Returns the indices (in ascending order) of all tile rectangles that
/// intersect `marquee`, matching `UpdateMarqueeSelection` in `FerrisDesktopIcons.cs`.
pub fn marquee_hit_indices(marquee: Rect, tiles: &[Rect]) -> Vec<usize> {
    if !marquee.is_valid() {
        return Vec::new();
    }

    let mut hits = Vec::new();
    for (i, tile) in tiles.iter().enumerate() {
        if marquee.intersects(tile) {
            hits.push(i);
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_constants_match_csharp() {
        let cfg = GridConfig::default();
        assert_eq!(cfg.tile_width, 108.0);
        assert_eq!(cfg.tile_height, 96.0);
        assert_eq!(cfg.tile_margin, 4.0);
        assert_eq!(cfg.icon_size, 42.0);
        assert_eq!(cfg.grid_padding, 12.0);
        assert_eq!(cfg.cell_width(), 116.0);
        assert_eq!(cfg.cell_height(), 104.0);
    }

    #[test]
    fn cell_rect_origin_and_pitch() {
        let cfg = GridConfig::new(1920.0, 1040.0);
        let r00 = cell_rect(&cfg, 0, 0);
        assert_eq!(r00, Rect::new(16.0, 16.0, 108.0, 96.0));

        let r01 = cell_rect(&cfg, 0, 1);
        assert_eq!(r01, Rect::new(16.0, 120.0, 108.0, 96.0));

        let r10 = cell_rect(&cfg, 1, 0);
        assert_eq!(r10, Rect::new(132.0, 16.0, 108.0, 96.0));
    }

    #[test]
    fn cell_rect_with_work_area_origin() {
        let cfg = GridConfig::new(1920.0, 1000.0).with_origin(10.0, 40.0);
        let r00 = cell_rect(&cfg, 0, 0);
        assert_eq!(r00, Rect::new(26.0, 56.0, 108.0, 96.0));
    }

    #[test]
    fn rows_per_column_clamps_to_at_least_one() {
        let tiny = GridConfig::new(50.0, 20.0);
        assert_eq!(tiny.rows_per_column(), 1);
        assert_eq!(tiny.max_visible_cols(), 1);

        // 1064 - 24 = 1040 -> exactly 10 rows of 104px.
        let exact = GridConfig::new(1920.0, 1064.0);
        assert_eq!(exact.rows_per_column(), 10);

        // 1040 - 24 = 1016 -> floor(1016 / 104) = 9 rows.
        let std_hd = GridConfig::new(1920.0, 1040.0);
        assert_eq!(std_hd.rows_per_column(), 9);
    }

    #[test]
    fn auto_arrange_is_column_major() {
        // Height allows exactly 2 rows: 2 * 104 + 24 = 232.
        let cfg = GridConfig::new(800.0, 232.0);
        assert_eq!(cfg.rows_per_column(), 2);

        let rects = auto_arrange_positions(&cfg, 5);
        assert_eq!(rects.len(), 5);
        assert_eq!(rects[0], cell_rect(&cfg, 0, 0));
        assert_eq!(rects[1], cell_rect(&cfg, 0, 1));
        assert_eq!(rects[2], cell_rect(&cfg, 1, 0));
        assert_eq!(rects[3], cell_rect(&cfg, 1, 1));
        assert_eq!(rects[4], cell_rect(&cfg, 2, 0));
    }

    #[test]
    fn auto_arrange_empty() {
        let cfg = GridConfig::default();
        assert!(auto_arrange_positions(&cfg, 0).is_empty());
    }

    #[test]
    fn snap_round_trips_tile_corners_and_centers() {
        let cfg = GridConfig::new(600.0, 350.0).with_origin(8.0, 24.0);
        let cols = cfg.max_visible_cols();
        let rows = cfg.rows_per_column();

        for c in 0..cols {
            for r in 0..rows {
                let rect = cell_rect(&cfg, c, r);
                assert_eq!(snap_to_nearest_cell(&cfg, rect.x, rect.y), (c, r));
                let (cx, cy) = rect.center();
                assert_eq!(snap_to_nearest_cell(&cfg, cx, cy), (c, r));
            }
        }
    }

    #[test]
    fn snap_clamps_negative_overflow_and_non_finite() {
        let cfg = GridConfig::new(500.0, 300.0);
        let max_c = cfg.max_visible_cols() - 1;
        let max_r = cfg.rows_per_column() - 1;

        assert_eq!(snap_to_nearest_cell(&cfg, -100.0, -50.0), (0, 0));
        assert_eq!(snap_to_nearest_cell(&cfg, 99999.0, 99999.0), (max_c, max_r));
        assert_eq!(snap_to_nearest_cell(&cfg, f64::NAN, 10.0), (0, 0));
        assert_eq!(snap_to_nearest_cell(&cfg, 10.0, f64::INFINITY), (0, 0));
        assert_eq!(snap_to_nearest_cell(&cfg, f64::NEG_INFINITY, 0.0), (0, 0));
    }

    #[test]
    fn marquee_hit_indices_matches_intersection() {
        let cfg = GridConfig::new(800.0, 232.0); // 2 rows per column
        let tiles = auto_arrange_positions(&cfg, 4);

        // Dragging bottom-right to top-left across column 0 row 1 and column 1 row 1.
        let m = Rect::from_points(200.0, 180.0, 50.0, 140.0);
        assert!(m.meets_marquee_threshold());
        assert_eq!(marquee_hit_indices(m, &tiles), vec![1, 3]);

        // Disjoint marquee.
        let miss = Rect::new(600.0, 600.0, 50.0, 50.0);
        assert!(marquee_hit_indices(miss, &tiles).is_empty());

        // Non-finite marquee.
        let bad = Rect::from_points(f64::NAN, 0.0, 100.0, 100.0);
        assert!(!bad.is_valid());
        assert!(marquee_hit_indices(bad, &tiles).is_empty());
    }

    #[test]
    fn rect_touching_edge_and_threshold() {
        let a = Rect::new(10.0, 10.0, 20.0, 20.0);
        let touching = Rect::new(30.0, 10.0, 20.0, 20.0);
        assert!(a.intersects(&touching));

        let small = Rect::from_points(10.0, 10.0, 13.0, 13.0);
        assert!(!small.meets_marquee_threshold());

        let exact = Rect::from_points(10.0, 10.0, 14.0, 10.0);
        assert!(exact.meets_marquee_threshold());

        assert!(a.contains_point(10.0, 10.0));
        assert!(a.contains_point(30.0, 30.0));
        assert!(!a.contains_point(30.1, 15.0));
    }
}
