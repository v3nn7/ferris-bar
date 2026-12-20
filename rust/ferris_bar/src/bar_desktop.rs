//! Pure layout, selection, marquee, color, and wallpaper cover-crop model
//! ported from `FerrisDesktopIcons.cs`.
//!
//! Zero external crates (`std` only, Rust edition 2021).

/// A packed ARGB color (`0xAARRGGBB`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ArgbColor {
    pub a: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl ArgbColor {
    pub const fn argb(a: u8, r: u8, g: u8, b: u8) -> Self {
        Self { a, r, g, b }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { a: 0xFF, r, g, b }
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub const fn to_u32(self) -> u32 {
        ((self.a as u32) << 24)
            | ((self.r as u32) << 16)
            | ((self.g as u32) << 8)
            | (self.b as u32)
    }

    pub const fn to_colorref(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }
}

// ---------------------------------------------------------------------------
// Rust-orange #E05A2B & FerrisDesktopIcons.cs color constants
// ---------------------------------------------------------------------------

/// Default Rust-orange accent (`#E05A2B`).
pub const ACCENT_RUST_ORANGE: ArgbColor = ArgbColor::rgb(0xE0, 0x5A, 0x2B);
/// Default window background (`rgb(18, 22, 26)`).
pub const DEFAULT_BG_COLOR: ArgbColor = ArgbColor::rgb(18, 22, 26);
/// Fallback background when no wallpaper is loaded (`#111618`).
pub const FALLBACK_BG_COLOR: ArgbColor = ArgbColor::rgb(0x11, 0x16, 0x18);
/// Nearly-transparent background to enable background hit-testing.
pub const HIT_TEST_BG_COLOR: ArgbColor = ArgbColor::argb(0x01, 0x00, 0x00, 0x00);
/// Icon label drop shadow (`#CC000000`).
pub const LABEL_SHADOW_COLOR: ArgbColor = ArgbColor::argb(0xCC, 0x00, 0x00, 0x00);
/// Icon label text (`rgb(245, 247, 250)`).
pub const LABEL_TEXT_COLOR: ArgbColor = ArgbColor::rgb(245, 247, 250);
/// Marquee selection fill (`#38E05A2B`).
pub const MARQUEE_FILL_COLOR: ArgbColor = ArgbColor::argb(0x38, 0xE0, 0x5A, 0x2B);
/// Marquee selection stroke (`#D8E05A2B`).
pub const MARQUEE_STROKE_COLOR: ArgbColor = ArgbColor::argb(0xD8, 0xE0, 0x5A, 0x2B);
/// Selected tile fill alpha (`95 / 255`).
pub const TILE_SELECTED_BG_ALPHA: u8 = 95;
/// Selected tile border alpha (`200 / 255`).
pub const TILE_SELECTED_BORDER_ALPHA: u8 = 200;
/// Hovered tile fill alpha (`75 / 255`).
pub const TILE_HOVER_BG_ALPHA: u8 = 75;
/// Hovered tile border color (`rgba(255, 255, 255, 110)`).
pub const TILE_HOVER_BORDER_COLOR: ArgbColor = ArgbColor::argb(110, 255, 255, 255);
/// Marquee rectangle stroke thickness in DIPs.
pub const MARQUEE_STROKE_THICKNESS: f64 = 1.5;
/// Marquee rectangle corner radius in DIPs.
pub const MARQUEE_CORNER_RADIUS: f64 = 2.0;

// ---------------------------------------------------------------------------
// Grid & interaction constants (matching FerrisDesktopIcons.cs)
// ---------------------------------------------------------------------------

pub const TILE_WIDTH: f64 = 108.0;
pub const TILE_HEIGHT: f64 = 96.0;
pub const TILE_MARGIN: f64 = 4.0;
pub const ICON_SIZE: f64 = 42.0;
pub const GRID_PADDING: f64 = 12.0;
/// Minimum marquee drag width or height (in DIPs) to commit a marquee selection.
pub const MARQUEE_MIN_DRAG: f64 = 4.0;
/// Default double-click interval threshold in milliseconds (Windows standard).
pub const DEFAULT_DOUBLE_CLICK_MS: u64 = 500;
/// Default maximum pointer drift (in DIPs) between clicks for a double-click.
pub const DEFAULT_DOUBLE_CLICK_MAX_DIST: f64 = 4.0;
/// Minimum/maximum wallpaper decode pixel width.
pub const WALLPAPER_DECODE_MIN_W: u32 = 640;
pub const WALLPAPER_DECODE_MAX_W: u32 = 2560;

// ---------------------------------------------------------------------------
// Geometry primitives
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn distance_to(self, other: Point) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        (dx * dx + dy * dy).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Build a normalized rectangle from two arbitrary corner points.
    pub fn from_points(a: Point, b: Point) -> Self {
        let x = a.x.min(b.x);
        let y = a.y.min(b.y);
        let width = (b.x - a.x).abs();
        let height = (b.y - a.y).abs();
        Self {
            x,
            y,
            width,
            height,
        }
    }

    #[inline]
    pub fn right(self) -> f64 {
        self.x + self.width
    }

    #[inline]
    pub fn bottom(self) -> f64 {
        self.y + self.height
    }

    #[inline]
    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    /// Inclusive left/top, exclusive right/bottom hit-test.
    pub fn contains_point(self, p: Point) -> bool {
        if self.is_empty() {
            return false;
        }
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }

    /// Axis-aligned rectangle intersection test.
    pub fn intersects(self, other: Rect) -> bool {
        if self.width < 0.0 || self.height < 0.0 || other.width < 0.0 || other.height < 0.0 {
            return false;
        }
        self.x <= other.right()
            && self.right() >= other.x
            && self.y <= other.bottom()
            && self.bottom() >= other.y
    }
}

// ---------------------------------------------------------------------------
// DesktopIcon & visual state
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct DesktopIcon {
    pub full_path: String,
    pub display_name: String,
    pub is_directory: bool,
    pub bounds: Rect,
    pub selected: bool,
    pub hovered: bool,
}

impl DesktopIcon {
    pub fn new(
        full_path: impl Into<String>,
        display_name: impl Into<String>,
        is_directory: bool,
    ) -> Self {
        Self {
            full_path: full_path.into(),
            display_name: display_name.into(),
            is_directory,
            bounds: Rect::new(0.0, 0.0, TILE_WIDTH, TILE_HEIGHT),
            selected: false,
            hovered: false,
        }
    }

    /// Compute the tile's background and border colors matching `ApplyTileState`.
    pub fn tile_colors(&self, bg: ArgbColor, accent: ArgbColor) -> (Option<ArgbColor>, Option<ArgbColor>) {
        if self.selected {
            (
                Some(accent.with_alpha(TILE_SELECTED_BG_ALPHA)),
                Some(accent.with_alpha(TILE_SELECTED_BORDER_ALPHA)),
            )
        } else if self.hovered {
            (
                Some(bg.with_alpha(TILE_HOVER_BG_ALPHA)),
                Some(TILE_HOVER_BORDER_COLOR),
            )
        } else {
            (None, None)
        }
    }

    /// Returns the fallback glyph text (`"D"` for directories, `"F"` for files).
    pub fn fallback_glyph(&self) -> &'static str {
        if self.is_directory {
            "D"
        } else {
            "F"
        }
    }
}

/// Sort entries the same way as `DesktopEntryComparer`: directories first,
/// then case-insensitive display name.
pub fn sort_icons(icons: &mut [DesktopIcon]) {
    icons.sort_by(|a, b| match (a.is_directory, b.is_directory) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a
            .display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
            .then_with(|| a.display_name.cmp(&b.display_name)),
    });
}

/// Derive display label matching `TryAddEntry`: strips `.lnk` and `.url`
/// extensions for non-directories (case-insensitive).
pub fn format_display_name(file_name: &str, is_directory: bool) -> String {
    if is_directory {
        return file_name.to_string();
    }
    if let Some((stem, ext)) = file_name.rsplit_once('.') {
        if !stem.is_empty()
            && (ext.eq_ignore_ascii_case("lnk") || ext.eq_ignore_ascii_case("url"))
        {
            return stem.to_string();
        }
    }
    file_name.to_string()
}

// ---------------------------------------------------------------------------
// Column-major grid layout & hit-testing
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridConfig {
    pub tile_width: f64,
    pub tile_height: f64,
    pub tile_margin: f64,
    pub grid_padding: f64,
}

impl Default for GridConfig {
    fn default() -> Self {
        Self {
            tile_width: TILE_WIDTH,
            tile_height: TILE_HEIGHT,
            tile_margin: TILE_MARGIN,
            grid_padding: GRID_PADDING,
        }
    }
}

impl GridConfig {
    #[inline]
    pub fn cell_width(self) -> f64 {
        self.tile_width + self.tile_margin * 2.0
    }

    #[inline]
    pub fn cell_height(self) -> f64 {
        self.tile_height + self.tile_margin * 2.0
    }

    /// Number of rows that fit vertically inside `work_area` (minimum 1).
    pub fn rows_per_column(self, work_area: Rect) -> usize {
        let usable_h = (work_area.height - self.grid_padding * 2.0).max(self.tile_height);
        let cell_h = self.cell_height().max(1.0);
        let rows = (usable_h / cell_h).floor() as isize;
        rows.max(1) as usize
    }

    /// Compute the bounding rectangle of the icon at `index` using column-major
    /// ordering (top-to-bottom, then left-to-right), matching WPF vertical `WrapPanel`.
    pub fn slot_rect(self, work_area: Rect, index: usize) -> Rect {
        let rows = self.rows_per_column(work_area);
        let col = index / rows;
        let row = index % rows;
        let x = work_area.x + self.grid_padding + (col as f64) * self.cell_width() + self.tile_margin;
        let y = work_area.y + self.grid_padding + (row as f64) * self.cell_height() + self.tile_margin;
        Rect::new(x, y, self.tile_width, self.tile_height)
    }
}

/// Lay out all icons in place in column-major order within `work_area`.
pub fn layout_column_major(icons: &mut [DesktopIcon], work_area: Rect, cfg: GridConfig) {
    for (idx, icon) in icons.iter_mut().enumerate() {
        icon.bounds = cfg.slot_rect(work_area, idx);
    }
}

/// Return the index of the first icon whose `bounds` contain `pt`.
pub fn hit_test_icon(icons: &[DesktopIcon], pt: Point) -> Option<usize> {
    icons.iter().position(|icon| icon.bounds.contains_point(pt))
}

/// Clear `selected` on all icons.
pub fn clear_selection(icons: &mut [DesktopIcon]) {
    for icon in icons.iter_mut() {
        icon.selected = false;
    }
}

/// Select only the icon at `index` (if valid).
pub fn select_single(icons: &mut [DesktopIcon], index: usize) {
    clear_selection(icons);
    if let Some(icon) = icons.get_mut(index) {
        icon.selected = true;
    }
}

// ---------------------------------------------------------------------------
// Marquee drag-selection state machine
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct MarqueeState {
    pub active: bool,
    pub start: Point,
    pub current: Point,
    pub min_drag: f64,
}

impl Default for MarqueeState {
    fn default() -> Self {
        Self::new()
    }
}

impl MarqueeState {
    pub const fn new() -> Self {
        Self {
            active: false,
            start: Point::new(0.0, 0.0),
            current: Point::new(0.0, 0.0),
            min_drag: MARQUEE_MIN_DRAG,
        }
    }

    /// Begin marquee selection on background left-button down.
    pub fn begin(&mut self, start: Point) {
        self.active = true;
        self.start = start;
        self.current = start;
    }

    /// Update marquee corner during mouse move and return the normalized rect
    /// if the marquee is active.
    pub fn update(&mut self, current: Point) -> Option<Rect> {
        if !self.active {
            return None;
        }
        self.current = current;
        Some(self.rect())
    }

    /// Current normalized marquee rectangle.
    pub fn rect(&self) -> Rect {
        Rect::from_points(self.start, self.current)
    }

    /// Cancel an active marquee without committing selection.
    pub fn cancel(&mut self) {
        self.active = false;
        self.start = Point::new(0.0, 0.0);
        self.current = Point::new(0.0, 0.0);
    }

    /// Finish marquee drag on left-button up. Returns `Some(rect)` if the drag
    /// exceeded `min_drag` on either axis (matching `w >= 4.0 || h >= 4.0` in
    /// `FerrisDesktopIcons.cs`), or `None` if it was just a click.
    pub fn finish(&mut self, end: Point) -> Option<Rect> {
        if !self.active {
            return None;
        }
        self.current = end;
        let rect = self.rect();
        self.active = false;
        if rect.width >= self.min_drag || rect.height >= self.min_drag {
            Some(rect)
        } else {
            None
        }
    }

    /// Apply marquee intersection selection to `icons`.
    /// Returns the index of the first selected icon, if any.
    pub fn apply_selection(icons: &mut [DesktopIcon], marquee: Rect) -> Option<usize> {
        let mut first = None;
        for (idx, icon) in icons.iter_mut().enumerate() {
            let hit = marquee.intersects(icon.bounds);
            icon.selected = hit;
            if hit && first.is_none() {
                first = Some(idx);
            }
        }
        first
    }
}

// ---------------------------------------------------------------------------
// Double-click detector
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct DoubleClickTracker {
    pub threshold_ms: u64,
    pub max_distance: f64,
    last_time_ms: Option<u64>,
    last_pos: Option<Point>,
    last_icon: Option<usize>,
}

impl Default for DoubleClickTracker {
    fn default() -> Self {
        Self::new(DEFAULT_DOUBLE_CLICK_MS, DEFAULT_DOUBLE_CLICK_MAX_DIST)
    }
}

impl DoubleClickTracker {
    pub const fn new(threshold_ms: u64, max_distance: f64) -> Self {
        Self {
            threshold_ms,
            max_distance,
            last_time_ms: None,
            last_pos: None,
            last_icon: None,
        }
    }

    /// Register a left-click and return `true` if it completes a double-click.
    /// After a double-click fires, state resets so a third rapid click starts
    /// a fresh click sequence.
    pub fn register_click(&mut self, now_ms: u64, pos: Point, icon_index: Option<usize>) -> bool {
        let is_double = match (self.last_time_ms, self.last_pos, self.last_icon) {
            (Some(prev_t), Some(prev_p), Some(prev_i)) if icon_index == Some(prev_i) => {
                let dt = now_ms.saturating_sub(prev_t);
                now_ms >= prev_t
                    && dt <= self.threshold_ms
                    && prev_p.distance_to(pos) <= self.max_distance
            }
            _ => false,
        };

        if is_double {
            self.reset();
            true
        } else {
            self.last_time_ms = Some(now_ms);
            self.last_pos = Some(pos);
            self.last_icon = icon_index;
            false
        }
    }

    pub fn reset(&mut self) {
        self.last_time_ms = None;
        self.last_pos = None;
        self.last_icon = None;
    }
}

// ---------------------------------------------------------------------------
// Wallpaper cover-crop (UniformToFill) math
// ---------------------------------------------------------------------------

/// Result of cover-crop scaling (aspect-fill, centered).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoverCrop {
    /// Rectangle in source image pixel coordinates to sample from.
    pub src: Rect,
    /// Scaled destination rectangle centered inside the target viewport
    /// (may overflow on one axis when drawing uncropped image directly).
    pub dst_overflow: Rect,
}

/// Compute centered cover-crop (`UniformToFill`) geometry for an image of size
/// `(img_w, img_h)` covering a viewport of size `(dst_w, dst_h)`.
///
/// Returns `None` if any dimension is non-positive or non-finite.
pub fn compute_cover_crop(img_w: f64, img_h: f64, dst_w: f64, dst_h: f64) -> Option<CoverCrop> {
    if !img_w.is_finite()
        || !img_h.is_finite()
        || !dst_w.is_finite()
        || !dst_h.is_finite()
        || img_w <= 0.0
        || img_h <= 0.0
        || dst_w <= 0.0
        || dst_h <= 0.0
    {
        return None;
    }

    let img_aspect = img_w / img_h;
    let dst_aspect = dst_w / dst_h;

    let (src_w, src_h, scaled_w, scaled_h) = if img_aspect > dst_aspect {
        // Source is wider than target: crop left/right.
        let sw = img_h * dst_aspect;
        let dw = dst_h * img_aspect;
        (sw, img_h, dw, dst_h)
    } else {
        // Source is taller (or equal) than target: crop top/bottom.
        let sh = img_w / dst_aspect;
        let dh = dst_w / img_aspect;
        (img_w, sh, dst_w, dh)
    };

    let src = Rect::new((img_w - src_w) * 0.5, (img_h - src_h) * 0.5, src_w, src_h);
    let dst_overflow = Rect::new(
        (dst_w - scaled_w) * 0.5,
        (dst_h - scaled_h) * 0.5,
        scaled_w,
        scaled_h,
    );

    Some(CoverCrop { src, dst_overflow })
}

/// Compute clamped wallpaper decode width matching `GetWallpaperDecodeWidth`.
pub fn wallpaper_decode_width(primary_screen_width: f64, dpi_scale: f64) -> u32 {
    let scale = if !dpi_scale.is_finite() || dpi_scale <= 0.0 {
        1.0
    } else {
        dpi_scale
    };
    let px = (primary_screen_width.max(0.0) * scale).ceil() as u32;
    px.clamp(WALLPAPER_DECODE_MIN_W, WALLPAPER_DECODE_MAX_W)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn rust_orange_color_constants_match_csharp() {
        assert_eq!(ACCENT_RUST_ORANGE.to_u32(), 0xFF_E0_5A_2B);
        assert_eq!(MARQUEE_FILL_COLOR.to_u32(), 0x38_E0_5A_2B);
        assert_eq!(MARQUEE_STROKE_COLOR.to_u32(), 0xD8_E0_5A_2B);
        assert_eq!(FALLBACK_BG_COLOR.to_u32(), 0xFF_11_16_18);
        assert_eq!(LABEL_SHADOW_COLOR.to_u32(), 0xCC_00_00_00);
        assert_eq!(LABEL_TEXT_COLOR, ArgbColor::rgb(245, 247, 250));
        assert_eq!(ACCENT_RUST_ORANGE.to_colorref(), 0x00_2B_5A_E0);
    }

    #[test]
    fn tile_colors_reflect_selection_and_hover() {
        let mut icon = DesktopIcon::new(r"C:\Desktop\note.txt", "note.txt", false);
        assert_eq!(icon.tile_colors(DEFAULT_BG_COLOR, ACCENT_RUST_ORANGE), (None, None));

        icon.hovered = true;
        let (h_bg, h_border) = icon.tile_colors(DEFAULT_BG_COLOR, ACCENT_RUST_ORANGE);
        assert_eq!(h_bg, Some(DEFAULT_BG_COLOR.with_alpha(TILE_HOVER_BG_ALPHA)));
        assert_eq!(h_border, Some(TILE_HOVER_BORDER_COLOR));

        icon.selected = true;
        let (s_bg, s_border) = icon.tile_colors(DEFAULT_BG_COLOR, ACCENT_RUST_ORANGE);
        assert_eq!(s_bg, Some(ACCENT_RUST_ORANGE.with_alpha(TILE_SELECTED_BG_ALPHA)));
        assert_eq!(
            s_border,
            Some(ACCENT_RUST_ORANGE.with_alpha(TILE_SELECTED_BORDER_ALPHA))
        );
    }

    #[test]
    fn display_name_strips_shortcut_extensions_only() {
        assert_eq!(format_display_name("Ferris.lnk", false), "Ferris");
        assert_eq!(format_display_name("Site.URL", false), "Site");
        assert_eq!(format_display_name("Notes.txt", false), "Notes.txt");
        assert_eq!(format_display_name("Folder.lnk", true), "Folder.lnk");
        assert_eq!(format_display_name(".lnk", false), ".lnk");
    }

    #[test]
    fn sort_icons_directories_first_case_insensitive() {
        let mut icons = vec![
            DesktopIcon::new("c", "zeta.txt", false),
            DesktopIcon::new("a", "beta", true),
            DesktopIcon::new("b", "Alpha.txt", false),
            DesktopIcon::new("d", "alpha", true),
        ];
        sort_icons(&mut icons);
        let names: Vec<&str> = icons.iter().map(|i| i.display_name.as_str()).collect();
        assert_eq!(names, vec!["alpha", "beta", "Alpha.txt", "zeta.txt"]);
    }

    #[test]
    fn column_major_grid_wraps_vertically() {
        let work_area = Rect::new(0.0, 32.0, 1920.0, 336.0);
        let cfg = GridConfig::default();
        // Usable height = 336 - 24 = 312; cell height = 96 + 8 = 104 => exactly 3 rows/column.
        assert_eq!(cfg.rows_per_column(work_area), 3);

        let mut icons = vec![
            DesktopIcon::new("0", "0", true),
            DesktopIcon::new("1", "1", false),
            DesktopIcon::new("2", "2", false),
            DesktopIcon::new("3", "3", false),
        ];
        layout_column_major(&mut icons, work_area, cfg);

        // Index 0..=2 share column 0.
        assert!(approx_eq(icons[0].bounds.x, 16.0));
        assert!(approx_eq(icons[0].bounds.y, 48.0));
        assert!(approx_eq(icons[1].bounds.x, 16.0));
        assert!(approx_eq(icons[1].bounds.y, 152.0));
        assert!(approx_eq(icons[2].bounds.x, 16.0));
        assert!(approx_eq(icons[2].bounds.y, 256.0));

        // Index 3 wraps to column 1, row 0.
        assert!(approx_eq(icons[3].bounds.x, 16.0 + cfg.cell_width()));
        assert!(approx_eq(icons[3].bounds.y, 48.0));
    }

    #[test]
    fn hit_test_icon_and_selection_helpers() {
        let work_area = Rect::new(0.0, 0.0, 1280.0, 720.0);
        let mut icons = vec![
            DesktopIcon::new("a", "A", false),
            DesktopIcon::new("b", "B", false),
        ];
        layout_column_major(&mut icons, work_area, GridConfig::default());

        assert_eq!(hit_test_icon(&icons, Point::new(20.0, 20.0)), Some(0));
        assert_eq!(hit_test_icon(&icons, Point::new(20.0, 130.0)), Some(1));
        assert_eq!(hit_test_icon(&icons, Point::new(0.0, 0.0)), None);

        select_single(&mut icons, 1);
        assert!(!icons[0].selected);
        assert!(icons[1].selected);

        clear_selection(&mut icons);
        assert!(!icons[0].selected);
        assert!(!icons[1].selected);
    }

    #[test]
    fn marquee_drag_selection_and_cancel() {
        let work_area = Rect::new(0.0, 0.0, 1280.0, 720.0);
        let mut icons = vec![
            DesktopIcon::new("0", "0", false),
            DesktopIcon::new("1", "1", false),
            DesktopIcon::new("2", "2", false),
        ];
        layout_column_major(&mut icons, work_area, GridConfig::default());

        let mut marquee = MarqueeState::new();
        marquee.begin(Point::new(100.0, 200.0));
        // Drag backwards (bottom-right to top-left) to test normalization.
        let r = marquee.update(Point::new(30.0, 50.0)).expect("active marquee");
        assert!(approx_eq(r.x, 30.0));
        assert!(approx_eq(r.y, 50.0));
        assert!(approx_eq(r.width, 70.0));
        assert!(approx_eq(r.height, 150.0));

        let first = MarqueeState::apply_selection(&mut icons, r);
        assert_eq!(first, Some(0));
        assert!(icons[0].selected);
        assert!(icons[1].selected);
        assert!(!icons[2].selected);

        let committed = marquee.finish(Point::new(30.0, 50.0));
        assert!(committed.is_some());
        assert!(!marquee.active);

        // Tiny drag (< 4 DIPs) is treated as click, not marquee.
        marquee.begin(Point::new(10.0, 10.0));
        assert_eq!(marquee.finish(Point::new(12.0, 13.0)), None);

        marquee.begin(Point::new(10.0, 10.0));
        marquee.cancel();
        assert!(!marquee.active);
        assert_eq!(marquee.update(Point::new(50.0, 50.0)), None);
    }

    #[test]
    fn double_click_threshold_and_distance() {
        let mut dc = DoubleClickTracker::new(500, 4.0);
        assert!(!dc.register_click(1000, Point::new(50.0, 50.0), Some(2)));
        assert!(dc.register_click(1350, Point::new(52.0, 51.0), Some(2)));
        // Third click starts fresh.
        assert!(!dc.register_click(1500, Point::new(52.0, 51.0), Some(2)));
        // Too slow.
        assert!(!dc.register_click(2100, Point::new(52.0, 51.0), Some(2)));
        // Too far.
        assert!(!dc.register_click(2200, Point::new(60.0, 51.0), Some(2)));
        // Different icon.
        assert!(!dc.register_click(2300, Point::new(60.0, 51.0), Some(3)));
        // Valid on icon 3.
        assert!(dc.register_click(2600, Point::new(60.0, 51.0), Some(3)));
    }

    #[test]
    fn cover_crop_wide_tall_exact_and_invalid() {
        // Wide source (2000x1000, 2:1) into 1000x1000 (1:1) crops left/right.
        let wide = compute_cover_crop(2000.0, 1000.0, 1000.0, 1000.0).unwrap();
        assert!(approx_eq(wide.src.x, 500.0));
        assert!(approx_eq(wide.src.y, 0.0));
        assert!(approx_eq(wide.src.width, 1000.0));
        assert!(approx_eq(wide.src.height, 1000.0));
        assert!(approx_eq(wide.dst_overflow.x, -500.0));
        assert!(approx_eq(wide.dst_overflow.width, 2000.0));

        // Tall source (1000x2000, 1:2) into 1000x1000 (1:1) crops top/bottom.
        let tall = compute_cover_crop(1000.0, 2000.0, 1000.0, 1000.0).unwrap();
        assert!(approx_eq(tall.src.x, 0.0));
        assert!(approx_eq(tall.src.y, 500.0));
        assert!(approx_eq(tall.src.width, 1000.0));
        assert!(approx_eq(tall.src.height, 1000.0));
        assert!(approx_eq(tall.dst_overflow.y, -500.0));
        assert!(approx_eq(tall.dst_overflow.height, 2000.0));

        // Exact aspect match (1920x1080 into 1280x720).
        let exact = compute_cover_crop(1920.0, 1080.0, 1280.0, 720.0).unwrap();
        assert!(approx_eq(exact.src.x, 0.0));
        assert!(approx_eq(exact.src.y, 0.0));
        assert!(approx_eq(exact.src.width, 1920.0));
        assert!(approx_eq(exact.src.height, 1080.0));

        // Invalid dimensions return None.
        assert_eq!(compute_cover_crop(0.0, 100.0, 100.0, 100.0), None);
        assert_eq!(compute_cover_crop(100.0, 100.0, -10.0, 100.0), None);
        assert_eq!(compute_cover_crop(f64::NAN, 100.0, 100.0, 100.0), None);
    }

    #[test]
    fn wallpaper_decode_width_clamps_correctly() {
        assert_eq!(wallpaper_decode_width(400.0, 1.0), 640);
        assert_eq!(wallpaper_decode_width(1920.0, 1.0), 1920);
        assert_eq!(wallpaper_decode_width(3840.0, 1.5), 2560);
        assert_eq!(wallpaper_decode_width(1280.0, 0.0), 1280);
    }
}
