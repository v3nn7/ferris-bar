//! Alt+Tab visual window switcher grid layout, DWM thumbnail fitting, and cycling state.
//!
//! Pure-Rust port of `FerrisAltTab.cs` covering:
//! - Window eligibility filtering and MRU ordering
//! - Responsive grid column calculation, scaling, scroll viewport, and centered last row
//! - Aspect-ratio-preserving DWM thumbnail destination rect fitting with viewport culling
//! - Linear and 2D row/col wrap cycling state machine with `commit` / `cancel` semantics
//!
//! Zero external crates (`std` only, Rust edition 2021).

// ---- DWM / Win32 constants -------------------------------------------------

pub const DWM_TNP_RECTDESTINATION: u32 = 0x0000_0001;
pub const DWM_TNP_OPACITY: u32 = 0x0000_0004;
pub const DWM_TNP_VISIBLE: u32 = 0x0000_0008;
pub const DWM_TNP_SOURCECLIENTAREAONLY: u32 = 0x0000_0010;

pub const DWMWA_CLOAKED: u32 = 14;
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
pub const WS_EX_APPWINDOW: u32 = 0x0004_0000;
pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;

// ---- Layout constants (DIPs) -----------------------------------------------

pub const DEFAULT_CARD_W: f64 = 236.0;
pub const DEFAULT_THUMB_H: f64 = 138.0;
pub const MIN_CARD_W: f64 = 164.0;
pub const MIN_THUMB_H: f64 = 96.0;
pub const CARD_FOOTER_H: f64 = 28.0;
pub const CARD_PAD: f64 = 8.0;
pub const CARD_GAP: f64 = 12.0;
pub const OUTER_PAD: f64 = 18.0;
pub const TITLE_BAR_H: f64 = 36.0;
pub const FOOTER_BAR_H: f64 = 28.0;
pub const MAX_COLS_CAP: usize = 6;
pub const THUMB_INNER_PAD: f64 = 2.0;
pub const SCROLL_BAR_PAD: f64 = 18.0;

// ---- Fluent Dark + Rust palette --------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

pub const BACKDROP_BASE_COLOR: RgbColor = RgbColor::new(0x1A, 0x1D, 0x21);
pub const HAIRLINE_BORDER_COLOR: RgbColor = RgbColor::new(0x3A, 0x40, 0x47);
pub const RUST_ACCENT_COLOR: RgbColor = RgbColor::new(0xE0, 0x5A, 0x2B);
pub const TILE_SURFACE_COLOR: RgbColor = RgbColor::new(0x22, 0x26, 0x2C);
pub const TILE_BORDER_COLOR: RgbColor = RgbColor::new(0x2F, 0x35, 0x3D);
pub const THUMB_SURFACE_COLOR: RgbColor = RgbColor::new(0x13, 0x16, 0x1A);
pub const THUMB_BORDER_COLOR: RgbColor = RgbColor::new(0x2A, 0x2F, 0x36);

/// Linearly blends two RGB colors with `t` clamped to `[0.0, 1.0]`.
pub fn blend_color(a: RgbColor, b: RgbColor, t: f64) -> RgbColor {
    let t = t.clamp(0.0, 1.0);
    let r = (a.r as f64 + (b.r as f64 - a.r as f64) * t).round() as u8;
    let g = (a.g as f64 + (b.g as f64 - a.g as f64) * t).round() as u8;
    let bl = (a.b as f64 + (b.b as f64 - a.b as f64) * t).round() as u8;
    RgbColor::new(r, g, bl)
}

/// Returns `(border_thickness, padding)` for a card, keeping outer box geometry constant.
pub fn card_border_and_pad(selected: bool) -> (f64, f64) {
    if selected {
        (2.0, CARD_PAD - 1.0)
    } else {
        (1.0, CARD_PAD)
    }
}

// ---- Geometry primitives ---------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    pub const fn empty() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        }
    }

    pub fn right(self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(self) -> f64 {
        self.y + self.h
    }

    pub fn is_empty(self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl IntRect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }
}

/// Platform-independent mirror of `DWM_THUMBNAIL_PROPERTIES`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThumbProps {
    pub dw_flags: u32,
    pub rc_destination: IntRect,
    pub opacity: u8,
    pub visible: bool,
    pub source_client_area_only: bool,
}

impl ThumbProps {
    pub fn visible(rc_destination: IntRect) -> Self {
        Self {
            dw_flags: DWM_TNP_RECTDESTINATION
                | DWM_TNP_VISIBLE
                | DWM_TNP_OPACITY
                | DWM_TNP_SOURCECLIENTAREAONLY,
            rc_destination,
            opacity: 255,
            visible: true,
            source_client_area_only: false,
        }
    }

    pub fn hidden() -> Self {
        Self {
            dw_flags: DWM_TNP_VISIBLE,
            rc_destination: IntRect::new(0, 0, 0, 0),
            opacity: 0,
            visible: false,
            source_client_area_only: false,
        }
    }
}

// ---- Window metadata & MRU ordering ----------------------------------------

/// Snapshot of a top-level window considered by the Alt+Tab switcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AltTabWindowInfo {
    pub hwnd: isize,
    pub title: String,
    pub class_name: String,
    pub is_minimized: bool,
    pub is_visible: bool,
    pub ex_style: u32,
    pub has_owner: bool,
    pub is_cloaked: bool,
    /// Monotonic focus sequence number; higher means more recently used.
    /// When `0` for all items, incoming Z-order is preserved.
    pub last_active_seq: u64,
}

impl AltTabWindowInfo {
    pub fn new(hwnd: isize, title: impl Into<String>) -> Self {
        Self {
            hwnd,
            title: title.into(),
            class_name: String::new(),
            is_minimized: false,
            is_visible: true,
            ex_style: 0,
            has_owner: false,
            is_cloaked: false,
            last_active_seq: 0,
        }
    }
}

/// Compact switcher card entry stored inside [`AltTabSwitcher`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AltTabEntry {
    pub hwnd: isize,
    pub title: String,
    pub is_minimized: bool,
    pub thumb_handle: isize,
}

/// Returns `true` if `win` should appear in the Alt+Tab switcher.
///
/// Mirrors `FerrisAltTab.IsAltTabEligible`.
pub fn is_alt_tab_eligible(win: &AltTabWindowInfo, self_hwnd: isize) -> bool {
    if win.hwnd == 0 || win.hwnd == self_hwnd {
        return false;
    }
    if !win.is_visible {
        return false;
    }

    let is_app_window = (win.ex_style & WS_EX_APPWINDOW) != 0;
    let is_tool_window = (win.ex_style & WS_EX_TOOLWINDOW) != 0;
    let is_no_activate = (win.ex_style & WS_EX_NOACTIVATE) != 0;

    if is_tool_window && !is_app_window {
        return false;
    }
    if is_no_activate && !is_app_window {
        return false;
    }
    if !is_app_window && win.has_owner {
        return false;
    }
    if win.title.trim().is_empty() {
        return false;
    }
    if matches!(
        win.class_name.as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    ) {
        return false;
    }
    if win.is_cloaked {
        return false;
    }

    true
}

/// Moves `hwnd` to the front (index 0) of an MRU history list without duplicates.
pub fn record_focus(history: &mut Vec<isize>, hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    history.retain(|&h| h != hwnd);
    history.insert(0, hwnd);
}

/// Orders windows by MRU history first, then descending `last_active_seq`,
/// preserving original Z-order stably on ties.
pub fn order_mru(mut windows: Vec<AltTabWindowInfo>, history: &[isize]) -> Vec<AltTabWindowInfo> {
    windows.sort_by(|a, b| {
        let pos_a = history.iter().position(|&h| h == a.hwnd);
        let pos_b = history.iter().position(|&h| h == b.hwnd);
        match (pos_a, pos_b) {
            (Some(ia), Some(ib)) => ia.cmp(&ib),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => b.last_active_seq.cmp(&a.last_active_seq),
        }
    });
    windows
}

/// Extracts the uppercase monogram initial for fallback icon badges.
pub fn monogram_letter(title: &str) -> char {
    title
        .trim()
        .chars()
        .next()
        .and_then(|c| c.to_uppercase().next())
        .unwrap_or('?')
}

/// Formats the header title matching `FerrisAltTab.SetSelectedIndex`.
pub fn format_header_title(title: &str, is_minimized: bool) -> String {
    let clean = title.trim();
    let display = if clean.is_empty() { "Window" } else { clean };
    if is_minimized {
        format!("{display}  (Minimized)")
    } else {
        display.to_string()
    }
}

/// Formats the index pill badge (`"2 / 5"`).
pub fn format_count_badge(selected_index: usize, count: usize) -> String {
    format!("{} / {}", selected_index + 1, count)
}

// ---- Grid layout -----------------------------------------------------------

/// Computed layout for the switcher overlay window and every card cell.
#[derive(Debug, Clone, PartialEq)]
pub struct GridLayout {
    pub cols: usize,
    pub rows: usize,
    pub card_w: f64,
    pub thumb_h: f64,
    pub card_total_h: f64,
    pub grid_w: f64,
    pub grid_full_h: f64,
    pub view_h: f64,
    pub needs_scroll: bool,
    pub scroll_pad: f64,
    pub window_w: f64,
    pub window_h: f64,
    pub window_left: f64,
    pub window_top: f64,
    /// Card bounds relative to the grid origin `(0, 0)`, with the last row centered.
    pub cells: Vec<Rect>,
}

impl GridLayout {
    pub fn empty() -> Self {
        Self {
            cols: 1,
            rows: 0,
            card_w: DEFAULT_CARD_W,
            thumb_h: DEFAULT_THUMB_H,
            card_total_h: DEFAULT_THUMB_H + CARD_FOOTER_H + CARD_PAD * 2.0,
            grid_w: 0.0,
            grid_full_h: 0.0,
            view_h: 0.0,
            needs_scroll: false,
            scroll_pad: 0.0,
            window_w: 0.0,
            window_h: 0.0,
            window_left: 0.0,
            window_top: 0.0,
            cells: Vec::new(),
        }
    }
}

/// Mirrors `FerrisAltTab.ComputeColumns`.
pub fn compute_columns(count: usize, work_width: f64, card_w: f64) -> usize {
    let max_by_width =
        ((work_width * 0.88 - OUTER_PAD * 2.0 + CARD_GAP) / (card_w + CARD_GAP)).floor() as isize;
    let max_by_width = max_by_width.max(1) as usize;
    let max_cols = MAX_COLS_CAP.min(max_by_width);
    if count <= max_cols {
        count.max(1)
    } else {
        max_cols
    }
}

/// Computes cell positions matching `UniformGridHost.ArrangeOverride` (centered last row).
pub fn arrange_grid_cells(
    count: usize,
    cols: usize,
    cell_w: f64,
    cell_h: f64,
    gap: f64,
    final_width: f64,
) -> Vec<Rect> {
    if count == 0 {
        return Vec::new();
    }
    let cols = cols.max(1);
    let cell_w = cell_w.max(1.0);
    let cell_h = cell_h.max(1.0);
    let gap = gap.max(0.0);
    let rows = (count + cols - 1) / cols;

    let mut cells = Vec::with_capacity(count);
    for i in 0..count {
        let row = i / cols;
        let col = i % cols;
        let items_in_row = if row == rows - 1 {
            count - row * cols
        } else {
            cols
        };
        let row_width =
            items_in_row as f64 * cell_w + items_in_row.saturating_sub(1) as f64 * gap;
        let row_start_x = ((final_width - row_width) * 0.5).max(0.0);
        let x = row_start_x + col as f64 * (cell_w + gap);
        let y = row as f64 * (cell_h + gap);
        cells.push(Rect::new(x, y, cell_w, cell_h));
    }
    cells
}

/// Computes the full switcher layout mirroring `FerrisAltTab.Show`.
pub fn compute_layout(count: usize, work_area: Rect, dpi_x: f64, dpi_y: f64) -> GridLayout {
    if count == 0 {
        return GridLayout::empty();
    }

    let dpi_x = if dpi_x > 0.0 { dpi_x } else { 1.0 };
    let dpi_y = if dpi_y > 0.0 { dpi_y } else { 1.0 };

    let work_w = work_area.w.max(480.0);
    let work_h = work_area.h.max(320.0);

    let cols = compute_columns(count, work_w, DEFAULT_CARD_W);
    let mut card_w = DEFAULT_CARD_W;
    let mut thumb_h = DEFAULT_THUMB_H;

    let max_inner_w = (work_w * 0.88 - OUTER_PAD * 2.0).max(320.0);
    let max_grid_h = (work_h * 0.72 - TITLE_BAR_H - FOOTER_BAR_H - OUTER_PAD * 2.0).max(180.0);

    let rows = (count + cols - 1) / cols;
    let needed_w = cols as f64 * card_w + cols.saturating_sub(1) as f64 * CARD_GAP;
    let needed_h = rows as f64 * (thumb_h + CARD_FOOTER_H + CARD_PAD * 2.0)
        + rows.saturating_sub(1) as f64 * CARD_GAP;

    if needed_w > max_inner_w || (needed_h > max_grid_h && rows <= 3) {
        let scale_w = if needed_w > max_inner_w {
            max_inner_w / needed_w
        } else {
            1.0
        };
        let scale_h = if needed_h > max_grid_h && rows <= 3 {
            max_grid_h / needed_h
        } else {
            1.0
        };
        let scale = scale_w.min(scale_h);
        card_w = (DEFAULT_CARD_W * scale).floor().max(MIN_CARD_W);
        thumb_h = (DEFAULT_THUMB_H * scale).floor().max(MIN_THUMB_H);
    }

    let card_total_h = thumb_h + CARD_FOOTER_H + CARD_PAD * 2.0;
    let grid_w = cols as f64 * card_w + cols.saturating_sub(1) as f64 * CARD_GAP;
    let grid_full_h = rows as f64 * card_total_h + rows.saturating_sub(1) as f64 * CARD_GAP;
    let needs_scroll = grid_full_h > max_grid_h;
    let view_h = if needs_scroll { max_grid_h } else { grid_full_h };
    let scroll_pad = if needs_scroll { SCROLL_BAR_PAD } else { 0.0 };

    let mut total_win_w = grid_w + scroll_pad + OUTER_PAD * 2.0;
    let mut total_win_h = view_h + TITLE_BAR_H + FOOTER_BAR_H + OUTER_PAD * 2.0;

    let work_left_dip = work_area.x / dpi_x;
    let work_top_dip = work_area.y / dpi_y;
    let work_w_dip = work_area.w / dpi_x;
    let work_h_dip = work_area.h / dpi_y;

    let (mut needs_scroll, mut view_h) = (needs_scroll, view_h);
    if total_win_w > work_w_dip * 0.94 || total_win_h > work_h_dip * 0.90 {
        total_win_w = total_win_w.min(work_w_dip * 0.94);
        total_win_h = total_win_h.min(work_h_dip * 0.90);
        view_h = (total_win_h - TITLE_BAR_H - FOOTER_BAR_H - OUTER_PAD * 2.0).max(140.0);
        needs_scroll = true;
    }

    let window_left = (work_left_dip + (work_w_dip - total_win_w) * 0.5).round();
    let window_top = (work_top_dip + (work_h_dip - total_win_h) * 0.5).round();
    let cells = arrange_grid_cells(count, cols, card_w, card_total_h, CARD_GAP, grid_w);

    GridLayout {
        cols,
        rows,
        card_w,
        thumb_h,
        card_total_h,
        grid_w,
        grid_full_h,
        view_h,
        needs_scroll,
        scroll_pad,
        window_w: total_win_w,
        window_h: total_win_h,
        window_left,
        window_top,
        cells,
    }
}

/// Computes the thumbnail host container rectangle inside a card cell (in DIPs).
pub fn compute_thumb_host_rect(cell: Rect, card_pad: f64, card_footer_h: f64) -> Rect {
    let w = (cell.w - card_pad * 2.0).max(0.0);
    let h = (cell.h - card_pad * 2.0 - card_footer_h).max(0.0);
    Rect::new(cell.x + card_pad, cell.y + card_pad, w, h)
}

// ---- DWM thumbnail rect fitting --------------------------------------------

/// Fits a source thumbnail `(src_w, src_h)` into `host_rect_dip` while preserving
/// aspect ratio, applying DPI scaling and optional scroll-viewport clipping.
///
/// Mirrors `FerrisAltTab.UpdateSingleThumbnail`. Returns `None` when the thumbnail
/// should be hidden or fall back to an app icon.
pub fn fit_thumbnail_rect(
    host_rect_dip: Rect,
    clip_dip: Option<Rect>,
    src_w: i32,
    src_h: i32,
    dpi_x: f64,
    dpi_y: f64,
) -> Option<IntRect> {
    if src_w <= 0 || src_h <= 0 {
        return None;
    }
    if host_rect_dip.w <= 2.0 || host_rect_dip.h <= 2.0 {
        return None;
    }

    if let Some(clip) = clip_dip {
        if !clip.is_empty()
            && (host_rect_dip.bottom() < clip.y + 1.0 || host_rect_dip.y > clip.bottom() - 1.0)
        {
            return None;
        }
    }

    let dpi_x = if dpi_x > 0.0 { dpi_x } else { 1.0 };
    let dpi_y = if dpi_y > 0.0 { dpi_y } else { 1.0 };

    let pad = THUMB_INNER_PAD;
    let box_x = (host_rect_dip.x + pad) * dpi_x;
    let box_y = (host_rect_dip.y + pad) * dpi_y;
    let box_w = ((host_rect_dip.w - pad * 2.0) * dpi_x).max(1.0);
    let box_h = ((host_rect_dip.h - pad * 2.0) * dpi_y).max(1.0);

    let scale = (box_w / src_w as f64).min(box_h / src_h as f64);
    let dest_w = (src_w as f64 * scale).round().max(1.0) as i32;
    let dest_h = (src_h as f64 * scale).round().max(1.0) as i32;
    let dest_x = (box_x + (box_w - dest_w as f64) * 0.5).round() as i32;
    let dest_y = (box_y + (box_h - dest_h as f64) * 0.5).round() as i32;

    Some(IntRect::new(
        dest_x,
        dest_y,
        dest_x + dest_w,
        dest_y + dest_h,
    ))
}

// ---- Switcher cycling state machine ----------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitcherKey {
    Tab,
    ShiftTab,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Enter,
    Space,
    Escape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitcherAction {
    None,
    SelectionChanged(usize),
    Commit(isize),
    Cancelled,
}

/// Pure-state Alt+Tab switcher matching `FerrisAltTab` open/cycle/commit/cancel logic.
#[derive(Debug, Clone)]
pub struct AltTabSwitcher {
    is_open: bool,
    entries: Vec<AltTabEntry>,
    selected_index: Option<usize>,
    layout: GridLayout,
    mru_history: Vec<isize>,
}

impl Default for AltTabSwitcher {
    fn default() -> Self {
        Self::new()
    }
}

impl AltTabSwitcher {
    pub fn new() -> Self {
        Self {
            is_open: false,
            entries: Vec::new(),
            selected_index: None,
            layout: GridLayout::empty(),
            mru_history: Vec::new(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn entries(&self) -> &[AltTabEntry] {
        &self.entries
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    pub fn layout(&self) -> &GridLayout {
        &self.layout
    }

    pub fn mru_history(&self) -> &[isize] {
        &self.mru_history
    }

    /// Records a window focus event externally so MRU ordering stays warm across opens.
    pub fn record_focus(&mut self, hwnd: isize) {
        record_focus(&mut self.mru_history, hwnd);
    }

    /// Opens the switcher for `windows`. Selects index `1` (previous window) if at least
    /// two eligible windows exist, otherwise index `0`. Returns `false` if none are eligible.
    pub fn open(
        &mut self,
        windows: Vec<AltTabWindowInfo>,
        self_hwnd: isize,
        work_area: Rect,
        dpi_x: f64,
        dpi_y: f64,
    ) -> bool {
        let eligible: Vec<AltTabWindowInfo> = windows
            .into_iter()
            .filter(|w| is_alt_tab_eligible(w, self_hwnd))
            .collect();

        if eligible.is_empty() {
            self.cancel();
            return false;
        }

        let ordered = order_mru(eligible, &self.mru_history);
        let layout = compute_layout(ordered.len(), work_area, dpi_x, dpi_y);

        self.entries = ordered
            .into_iter()
            .map(|w| AltTabEntry {
                hwnd: w.hwnd,
                title: {
                    let t = w.title.trim();
                    if t.is_empty() {
                        "Window".to_string()
                    } else {
                        t.to_string()
                    }
                },
                is_minimized: w.is_minimized,
                thumb_handle: 0,
            })
            .collect();
        self.layout = layout;
        self.selected_index = Some(if self.entries.len() >= 2 { 1 } else { 0 });
        self.is_open = true;
        true
    }

    pub fn selected_hwnd(&self) -> Option<isize> {
        let idx = self.selected_index?;
        self.entries.get(idx).map(|e| e.hwnd)
    }

    pub fn selected_row_col(&self) -> Option<(usize, usize)> {
        let idx = self.selected_index?;
        let cols = self.layout.cols.max(1);
        Some((idx / cols, idx % cols))
    }

    pub fn header_title(&self) -> Option<String> {
        let idx = self.selected_index?;
        let e = self.entries.get(idx)?;
        Some(format_header_title(&e.title, e.is_minimized))
    }

    pub fn count_badge(&self) -> Option<String> {
        let idx = self.selected_index?;
        if self.entries.is_empty() {
            None
        } else {
            Some(format_count_badge(idx, self.entries.len()))
        }
    }

    pub fn select_index(&mut self, index: usize) -> bool {
        if !self.is_open || index >= self.entries.len() {
            return false;
        }
        self.selected_index = Some(index);
        true
    }

    /// Advances selection linearly, wrapping from last to first.
    pub fn cycle_next(&mut self) -> Option<usize> {
        if !self.is_open || self.entries.is_empty() {
            return None;
        }
        let next = (self.selected_index.unwrap_or(0) + 1) % self.entries.len();
        self.selected_index = Some(next);
        Some(next)
    }

    /// Moves selection backward linearly, wrapping from first to last.
    pub fn cycle_prev(&mut self) -> Option<usize> {
        if !self.is_open || self.entries.is_empty() {
            return None;
        }
        let len = self.entries.len();
        let prev = (self.selected_index.unwrap_or(0) + len - 1) % len;
        self.selected_index = Some(prev);
        Some(prev)
    }

    /// Moves right within the current row, wrapping to the next row (and last -> first).
    pub fn move_right(&mut self) -> Option<usize> {
        self.cycle_next()
    }

    /// Moves left within the current row, wrapping to the previous row (and first -> last).
    pub fn move_left(&mut self) -> Option<usize> {
        self.cycle_prev()
    }

    /// Moves down one row in the same column, wrapping cleanly across rows (including ragged last row).
    pub fn move_down(&mut self) -> Option<usize> {
        if !self.is_open || self.entries.is_empty() {
            return None;
        }
        let len = self.entries.len();
        let cols = self.layout.cols.max(1);
        let idx = self.selected_index.unwrap_or(0);
        let col = idx % cols;
        let next = if idx + cols < len { idx + cols } else { col };
        self.selected_index = Some(next);
        Some(next)
    }

    /// Moves up one row in the same column, wrapping cleanly to the lowest occupied row in that column.
    pub fn move_up(&mut self) -> Option<usize> {
        if !self.is_open || self.entries.is_empty() {
            return None;
        }
        let len = self.entries.len();
        let cols = self.layout.cols.max(1);
        let idx = self.selected_index.unwrap_or(0);
        let col = idx % cols;
        let prev = if idx >= cols {
            idx - cols
        } else {
            let last_row = (len - 1) / cols;
            let candidate = last_row * cols + col;
            if candidate < len {
                candidate
            } else {
                candidate.saturating_sub(cols)
            }
        };
        self.selected_index = Some(prev);
        Some(prev)
    }

    pub fn select_home(&mut self) -> Option<usize> {
        if !self.is_open || self.entries.is_empty() {
            return None;
        }
        self.selected_index = Some(0);
        Some(0)
    }

    pub fn select_end(&mut self) -> Option<usize> {
        if !self.is_open || self.entries.is_empty() {
            return None;
        }
        let last = self.entries.len() - 1;
        self.selected_index = Some(last);
        Some(last)
    }

    /// Commits the current selection, promotes it to the front of MRU history,
    /// clears switcher state, and returns the target `hwnd`.
    pub fn commit(&mut self) -> Option<isize> {
        if !self.is_open {
            return None;
        }
        let target = self.selected_hwnd();
        if let Some(hwnd) = target {
            record_focus(&mut self.mru_history, hwnd);
        }
        self.clear_state();
        target
    }

    /// Cancels and hides the switcher without modifying MRU history.
    pub fn cancel(&mut self) {
        self.clear_state();
    }

    /// Handles a key event mirroring `FerrisAltTab.OnPreviewKeyDown`.
    pub fn handle_key(&mut self, key: SwitcherKey) -> SwitcherAction {
        if !self.is_open {
            return SwitcherAction::None;
        }
        match key {
            SwitcherKey::Escape => {
                self.cancel();
                SwitcherAction::Cancelled
            }
            SwitcherKey::Enter | SwitcherKey::Space => match self.commit() {
                Some(hwnd) => SwitcherAction::Commit(hwnd),
                None => SwitcherAction::Cancelled,
            },
            SwitcherKey::Tab => match self.cycle_next() {
                Some(idx) => SwitcherAction::SelectionChanged(idx),
                None => SwitcherAction::None,
            },
            SwitcherKey::ShiftTab => match self.cycle_prev() {
                Some(idx) => SwitcherAction::SelectionChanged(idx),
                None => SwitcherAction::None,
            },
            SwitcherKey::Right => match self.move_right() {
                Some(idx) => SwitcherAction::SelectionChanged(idx),
                None => SwitcherAction::None,
            },
            SwitcherKey::Left => match self.move_left() {
                Some(idx) => SwitcherAction::SelectionChanged(idx),
                None => SwitcherAction::None,
            },
            SwitcherKey::Down => match self.move_down() {
                Some(idx) => SwitcherAction::SelectionChanged(idx),
                None => SwitcherAction::None,
            },
            SwitcherKey::Up => match self.move_up() {
                Some(idx) => SwitcherAction::SelectionChanged(idx),
                None => SwitcherAction::None,
            },
            SwitcherKey::Home => match self.select_home() {
                Some(idx) => SwitcherAction::SelectionChanged(idx),
                None => SwitcherAction::None,
            },
            SwitcherKey::End => match self.select_end() {
                Some(idx) => SwitcherAction::SelectionChanged(idx),
                None => SwitcherAction::None,
            },
        }
    }

    fn clear_state(&mut self) {
        self.is_open = false;
        self.entries.clear();
        self.selected_index = None;
        self.layout = GridLayout::empty();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(hwnd: isize, title: &str, seq: u64) -> AltTabWindowInfo {
        let mut w = AltTabWindowInfo::new(hwnd, title);
        w.last_active_seq = seq;
        w
    }

    fn fhd_work_area() -> Rect {
        Rect::new(0.0, 0.0, 1920.0, 1040.0)
    }

    #[test]
    fn eligibility_filters_self_hidden_tool_owned_cloaked_and_shell() {
        let self_hwnd = 999;
        assert!(!is_alt_tab_eligible(&win(0, "Zero", 1), self_hwnd));
        assert!(!is_alt_tab_eligible(&win(self_hwnd, "Self", 1), self_hwnd));

        let mut hidden = win(1, "Hidden", 1);
        hidden.is_visible = false;
        assert!(!is_alt_tab_eligible(&hidden, self_hwnd));

        let mut tool = win(2, "Tool", 1);
        tool.ex_style = WS_EX_TOOLWINDOW;
        assert!(!is_alt_tab_eligible(&tool, self_hwnd));
        tool.ex_style |= WS_EX_APPWINDOW;
        assert!(is_alt_tab_eligible(&tool, self_hwnd));

        let mut no_act = win(3, "NoAct", 1);
        no_act.ex_style = WS_EX_NOACTIVATE;
        assert!(!is_alt_tab_eligible(&no_act, self_hwnd));

        let mut owned = win(4, "Owned", 1);
        owned.has_owner = true;
        assert!(!is_alt_tab_eligible(&owned, self_hwnd));
        owned.ex_style = WS_EX_APPWINDOW;
        assert!(is_alt_tab_eligible(&owned, self_hwnd));

        let mut cloaked = win(5, "Cloaked", 1);
        cloaked.is_cloaked = true;
        assert!(!is_alt_tab_eligible(&cloaked, self_hwnd));

        let mut shell = win(6, "Desktop", 1);
        shell.class_name = "Progman".to_string();
        assert!(!is_alt_tab_eligible(&shell, self_hwnd));

        assert!(!is_alt_tab_eligible(&win(7, "   ", 1), self_hwnd));
        assert!(is_alt_tab_eligible(&win(8, "Terminal", 1), self_hwnd));
    }

    #[test]
    fn mru_ordering_uses_history_then_seq_then_zorder() {
        let windows = vec![
            win(10, "A", 1),
            win(20, "B", 3),
            win(30, "C", 2),
            win(40, "D", 2),
        ];
        let ordered = order_mru(windows, &[10]);
        let hwnds: Vec<isize> = ordered.into_iter().map(|w| w.hwnd).collect();
        assert_eq!(hwnds, vec![10, 20, 30, 40]);

        let mut history = vec![10, 20];
        record_focus(&mut history, 20);
        assert_eq!(history, vec![20, 10]);
        record_focus(&mut history, 30);
        assert_eq!(history, vec![30, 20, 10]);
    }

    #[test]
    fn compute_columns_respects_cap_and_width() {
        assert_eq!(compute_columns(1, 1920.0, DEFAULT_CARD_W), 1);
        assert_eq!(compute_columns(4, 1920.0, DEFAULT_CARD_W), 4);
        assert_eq!(compute_columns(10, 1920.0, DEFAULT_CARD_W), MAX_COLS_CAP);
        assert_eq!(compute_columns(5, 600.0, DEFAULT_CARD_W), 2);
        assert_eq!(compute_columns(0, 1920.0, DEFAULT_CARD_W), 1);
    }

    #[test]
    fn grid_layout_centers_last_row_and_scales_down() {
        let layout = compute_layout(8, fhd_work_area(), 1.0, 1.0);
        assert_eq!(layout.cols, 6);
        assert_eq!(layout.rows, 2);
        assert_eq!(layout.cells.len(), 8);
        assert!(!layout.needs_scroll);

        let row1_w = 2.0 * layout.card_w + CARD_GAP;
        let expected_start_x = (layout.grid_w - row1_w) * 0.5;
        assert!((layout.cells[6].x - expected_start_x).abs() < 1e-6);
        assert!((layout.cells[7].x - (expected_start_x + layout.card_w + CARD_GAP)).abs() < 1e-6);
        assert!((layout.cells[6].y - (layout.card_total_h + CARD_GAP)).abs() < 1e-6);

        // Many windows trigger scrolling.
        let many = compute_layout(30, fhd_work_area(), 1.0, 1.0);
        assert!(many.needs_scroll);
        assert_eq!(many.scroll_pad, SCROLL_BAR_PAD);
        assert!(many.view_h < many.grid_full_h);
    }

    #[test]
    fn fit_thumbnail_rect_preserves_aspect_ratio_and_culls() {
        let host = Rect::new(10.0, 20.0, 220.0, 138.0);
        // Box inside 2px padding is 216 x 134.
        // Wide 16:9 source (1920x1080) should fit width-limited or height-limited symmetrically.
        let r_wide = fit_thumbnail_rect(host, None, 1920, 1080, 1.0, 1.0).unwrap();
        let ratio = r_wide.width() as f64 / r_wide.height() as f64;
        assert!((ratio - 16.0 / 9.0).abs() < 0.02);
        assert!(r_wide.left >= 12 && r_wide.right <= 228);
        assert!(r_wide.top >= 22 && r_wide.bottom <= 156);

        // Tall 1:2 source (500x1000) should be height-limited and horizontally centered.
        let r_tall = fit_thumbnail_rect(host, None, 500, 1000, 1.0, 1.0).unwrap();
        assert_eq!(r_tall.height(), 134);
        assert_eq!(r_tall.width(), 67);
        let center_x = (r_tall.left + r_tall.right) as f64 * 0.5;
        assert!((center_x - 120.0).abs() <= 1.0);

        // DPI scaling multiplies coordinates by 1.5.
        let r_hidpi = fit_thumbnail_rect(host, None, 1920, 1080, 1.5, 1.5).unwrap();
        assert!(r_hidpi.width() > r_wide.width());

        // Viewport clipping hides cards scrolled outside clip rect.
        let clip = Rect::new(0.0, 200.0, 500.0, 300.0);
        assert!(fit_thumbnail_rect(host, Some(clip), 1920, 1080, 1.0, 1.0).is_none());

        // Invalid dimensions return None.
        assert!(fit_thumbnail_rect(host, None, 0, 100, 1.0, 1.0).is_none());
        assert!(fit_thumbnail_rect(Rect::new(0.0, 0.0, 2.0, 50.0), None, 100, 100, 1.0, 1.0).is_none());
    }

    #[test]
    fn switcher_open_selects_previous_and_wraps_linear_and_2d() {
        let mut sw = AltTabSwitcher::new();
        let windows = vec![
            win(1, "One", 7),
            win(2, "Two", 6),
            win(3, "Three", 5),
            win(4, "Four", 4),
            win(5, "Five", 3),
            win(6, "Six", 2),
            win(7, "Seven", 1),
            win(8, "Eight", 0),
        ];

        assert!(sw.open(windows, 999, fhd_work_area(), 1.0, 1.0));
        assert!(sw.is_open());
        assert_eq!(sw.selected_index(), Some(1));
        assert_eq!(sw.count_badge().as_deref(), Some("2 / 8"));

        // 6 cols, 2 rows (row 1 has cols 0..1 => indices 6, 7).
        assert_eq!(sw.move_down(), Some(7));
        assert_eq!(sw.selected_row_col(), Some((1, 1)));
        assert_eq!(sw.move_down(), Some(1));
        assert_eq!(sw.move_up(), Some(7));

        // Column 3 has no item in row 1, so Up wraps to col 3 row 0 (stays at 3).
        assert!(sw.select_index(3));
        assert_eq!(sw.move_up(), Some(3));
        assert_eq!(sw.move_down(), Some(3));

        // Linear wrap.
        assert_eq!(sw.select_end(), Some(7));
        assert_eq!(sw.cycle_next(), Some(0));
        assert_eq!(sw.cycle_prev(), Some(7));
        assert_eq!(sw.select_home(), Some(0));
    }

    #[test]
    fn switcher_commit_updates_mru_and_cancel_preserves_mru() {
        let mut sw = AltTabSwitcher::new();
        let windows = vec![win(1, "Alpha", 3), win(2, "Beta", 2), win(3, "Gamma", 1)];

        assert!(sw.open(windows.clone(), 0, fhd_work_area(), 1.0, 1.0));
        assert_eq!(sw.handle_key(SwitcherKey::Tab), SwitcherAction::SelectionChanged(2));
        assert_eq!(sw.handle_key(SwitcherKey::Enter), SwitcherAction::Commit(3));
        assert!(!sw.is_open());
        assert_eq!(sw.mru_history(), &[3]);

        // Cancel must not change MRU history.
        assert!(sw.open(windows.clone(), 0, fhd_work_area(), 1.0, 1.0));
        assert_eq!(sw.entries()[0].hwnd, 3);
        assert_eq!(sw.handle_key(SwitcherKey::Escape), SwitcherAction::Cancelled);
        assert!(!sw.is_open());
        assert_eq!(sw.mru_history(), &[3]);
        assert_eq!(sw.commit(), None);

        // Opening with zero eligible windows returns false and stays closed.
        assert!(!sw.open(vec![win(0, "Invalid", 1)], 0, fhd_work_area(), 1.0, 1.0));
        assert!(!sw.is_open());
    }

    #[test]
    fn helpers_format_title_monogram_and_card_geometry() {
        assert_eq!(monogram_letter("  ferris "), 'F');
        assert_eq!(monogram_letter(""), '?');
        assert_eq!(format_header_title("Editor", false), "Editor");
        assert_eq!(format_header_title("Editor", true), "Editor  (Minimized)");
        assert_eq!(card_border_and_pad(false), (1.0, 8.0));
        assert_eq!(card_border_and_pad(true), (2.0, 7.0));
        let blended = blend_color(RgbColor::new(0, 0, 0), RgbColor::new(100, 200, 50), 0.5);
        assert_eq!(blended, RgbColor::new(50, 100, 25));
    }
}
