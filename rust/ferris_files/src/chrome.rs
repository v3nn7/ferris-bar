//! Windows 11 Explorer-style top chrome layout, breadcrumb splitting, and GDI draw helpers.
//!
//! Pure layout geometry (`compute_chrome`, `split_breadcrumbs`, `RectI`) is completely
//! self-contained and unit-testable. GDI drawing helpers use direct `gdi32`/`user32` FFI
//! with zero external crates.

use std::ffi::c_void;
use std::ptr::null_mut;

// ============================================================================
// Constants & Palette (Windows 11 Fluent 2 Neutral Dark, COLORREF = 0x00BBGGRR)
// ============================================================================

/// Converts RGB bytes into a Win32 `COLORREF` (`0x00BBGGRR`).
pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

pub const TAB_STRIP_H: i32 = 36;
pub const NAV_BAR_H: i32 = 44;
pub const CMD_BAR_H: i32 = 40;
pub const CHROME_TOTAL_H: i32 = TAB_STRIP_H + NAV_BAR_H + CMD_BAR_H; // 120px

pub const TAB_TOP_RADIUS: i32 = 8;
pub const PILL_RADIUS: i32 = 8;
pub const HOVER_PILL_RADIUS: i32 = 6;

pub const COL_TAB_STRIP_BG: u32 = rgb(0x20, 0x20, 0x20);
pub const COL_SURFACE: u32 = rgb(0x2B, 0x2B, 0x2B);
pub const COL_CMD_BAR: u32 = rgb(0x24, 0x24, 0x24);
pub const COL_INPUT_BG: u32 = rgb(0x2C, 0x2C, 0x2C);
pub const COL_HOVER: u32 = rgb(0x2E, 0x2E, 0x2E);
pub const COL_HOVER_PRESSED: u32 = rgb(0x38, 0x38, 0x38);
pub const COL_BORDER: u32 = rgb(0x2F, 0x2F, 0x2F);
pub const COL_BORDER_STRONG: u32 = rgb(0x3A, 0x3A, 0x3A);
pub const COL_TEXT: u32 = rgb(0xE8, 0xE8, 0xE8);
pub const COL_TEXT_DIM: u32 = rgb(0x9E, 0x9E, 0x9E);

// ============================================================================
// Pure Geometry Types
// ============================================================================

/// Integer screen-space rectangle (`x, y` top-left, `w, h` dimensions).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RectI {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl RectI {
    #[inline]
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    #[inline]
    pub const fn empty() -> Self {
        Self {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
        }
    }

    #[inline]
    pub const fn right(&self) -> i32 {
        self.x + self.w
    }

    #[inline]
    pub const fn bottom(&self) -> i32 {
        self.y + self.h
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    /// Returns `true` when `(px, py)` lies inside `[x, x + w) × [y, y + h)`.
    #[inline]
    pub const fn contains(&self, px: i32, py: i32) -> bool {
        !self.is_empty()
            && px >= self.x
            && px < self.x + self.w
            && py >= self.y
            && py < self.y + self.h
    }
}

/// Logical identifier for each flat command bar button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmdId {
    New,
    Cut,
    Copy,
    Paste,
    Rename,
    Delete,
    Zip,
    Unzip,
    Sort,
    Terminal,
}

/// Geometry and label for one flat command bar item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CmdButton {
    pub id: CmdId,
    pub label: &'static str,
    pub rect: RectI,
}

/// Geometry for a single tab and its inline close (`×`) hitbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabRect {
    pub rect: RectI,
    pub close_rect: RectI,
}

/// Complete layout for the top Win11 Explorer chrome (tab strip + nav bar + command bar).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChromeLayout {
    pub total_height: i32,

    // Band 1: Tab strip (36px, #202020)
    pub tab_strip: RectI,
    pub tabs: Vec<TabRect>,
    pub new_tab_btn: RectI,

    // Band 2: Navigation bar (44px, #2B2B2B)
    pub nav_bar: RectI,
    pub back_btn: RectI,
    pub forward_btn: RectI,
    pub up_btn: RectI,
    pub address_bar: RectI,
    pub refresh_btn: RectI,
    pub search_box: RectI,

    // Band 3: Flat command bar (40px, #242424)
    pub cmd_bar: RectI,
    pub cmd_buttons: Vec<CmdButton>,
    /// X coordinates of thin vertical dividers between command bar groups.
    pub cmd_dividers: Vec<i32>,
}

// ============================================================================
// Layout Calculator
// ============================================================================

/// Computes exact hitboxes for the tab strip, navigation bar, and flat command bar
/// for a client width of `width` pixels and `tab_count` open tabs.
pub fn compute_chrome(width: i32, tab_count: usize) -> ChromeLayout {
    let w = width.max(0);

    // ------------------------------------------------------------------
    // 1. Tab strip (36px tall, #202020)
    // ------------------------------------------------------------------
    let tab_strip = RectI::new(0, 0, w, TAB_STRIP_H);
    let tab_pad_left = 8;
    let tab_top = 6;
    let tab_h = TAB_STRIP_H - tab_top; // 30px tall, flush with nav bar bottom edge
    let tab_gap = 2;
    let new_tab_w = 28;
    let new_tab_h = 26;
    let new_tab_gap = 4;
    let right_reserve = 12;

    let count = tab_count.max(1);
    let avail_for_tabs = (w - tab_pad_left - right_reserve - new_tab_gap - new_tab_w).max(0);
    let total_gaps = (count.saturating_sub(1) as i32) * tab_gap;
    let raw_tab_w = if count > 0 {
        (avail_for_tabs - total_gaps) / (count as i32)
    } else {
        0
    };
    let tab_w = raw_tab_w.clamp(48, 220);

    let mut tabs = Vec::with_capacity(tab_count);
    let mut tx = tab_pad_left;
    for _ in 0..tab_count {
        let actual_w = tab_w.min((w - right_reserve - new_tab_gap - new_tab_w - tx).max(0));
        let rect = RectI::new(tx, tab_top, actual_w, tab_h);
        let close_sz = 18;
        let close_rect = if actual_w >= 64 {
            RectI::new(
                rect.right() - close_sz - 6,
                rect.y + (rect.h - close_sz) / 2,
                close_sz,
                close_sz,
            )
        } else {
            RectI::empty()
        };
        tabs.push(TabRect { rect, close_rect });
        tx += actual_w + tab_gap;
    }

    let new_tab_x = (tx + new_tab_gap).min((w - right_reserve - new_tab_w).max(0));
    let new_tab_btn = RectI::new(
        new_tab_x,
        tab_top + (tab_h - new_tab_h) / 2,
        new_tab_w.min(w),
        new_tab_h,
    );

    // ------------------------------------------------------------------
    // 2. Navigation bar (44px tall, #2B2B2B)
    // ------------------------------------------------------------------
    let nav_y = TAB_STRIP_H;
    let nav_bar = RectI::new(0, nav_y, w, NAV_BAR_H);
    let nav_btn_sz = 30;
    let nav_btn_y = nav_y + (NAV_BAR_H - nav_btn_sz) / 2;
    let nav_gap = 2;

    let mut nx = 8;
    let back_btn = RectI::new(nx, nav_btn_y, nav_btn_sz, nav_btn_sz);
    nx += nav_btn_sz + nav_gap;
    let forward_btn = RectI::new(nx, nav_btn_y, nav_btn_sz, nav_btn_sz);
    nx += nav_btn_sz + nav_gap;
    let up_btn = RectI::new(nx, nav_btn_y, nav_btn_sz, nav_btn_sz);
    nx += nav_btn_sz + 8;

    let pill_h = 30;
    let pill_y = nav_y + (NAV_BAR_H - pill_h) / 2;
    let pad_right = 12;
    let mid_gap = 8;

    let avail_pills = (w - nx - pad_right).max(0);
    let search_w = if avail_pills >= 420 {
        (w / 4).clamp(180, 260)
    } else if avail_pills >= 220 {
        140
    } else {
        0
    };

    let addr_w = if search_w > 0 {
        (avail_pills - search_w - mid_gap).max(0)
    } else {
        avail_pills
    };

    let address_bar = RectI::new(nx, pill_y, addr_w, pill_h);
    let refresh_w = 28;
    let refresh_btn = if addr_w >= 80 {
        RectI::new(address_bar.right() - refresh_w - 2, pill_y + 1, refresh_w, pill_h - 2)
    } else {
        RectI::empty()
    };

    let search_box = if search_w > 0 {
        RectI::new(address_bar.right() + mid_gap, pill_y, search_w, pill_h)
    } else {
        RectI::empty()
    };

    // ------------------------------------------------------------------
    // 3. Flat command bar (40px tall, #242424)
    // ------------------------------------------------------------------
    let cmd_y = TAB_STRIP_H + NAV_BAR_H;
    let cmd_bar = RectI::new(0, cmd_y, w, CMD_BAR_H);
    let btn_h = 28;
    let btn_y = cmd_y + (CMD_BAR_H - btn_h) / 2;
    let btn_gap = 2;
    let div_pad = 6;

    // Logical groups separated by thin vertical dividers:
    //   [+ Nowy] | [Cut, Copy, Paste, Rename, Delete] | [ZIP, Unzip] | [Sortuj] | [Terminal]
    let groups: &[&[(CmdId, &'static str, i32)]] = &[
        &[(CmdId::New, "+ Nowy", 82)],
        &[
            (CmdId::Cut, "Cut", 58),
            (CmdId::Copy, "Copy", 64),
            (CmdId::Paste, "Paste", 66),
            (CmdId::Rename, "Rename", 78),
            (CmdId::Delete, "Delete", 72),
        ],
        &[(CmdId::Zip, "ZIP", 56), (CmdId::Unzip, "Unzip", 66)],
        &[(CmdId::Sort, "Sortuj", 72)],
        &[(CmdId::Terminal, "Terminal", 84)],
    ];

    let mut cmd_buttons = Vec::with_capacity(10);
    let mut cmd_dividers = Vec::with_capacity(groups.len().saturating_sub(1));
    let mut cx = 10;

    for (gi, group) in groups.iter().enumerate() {
        for &(id, label, bw) in *group {
            if cx + bw <= w - 8 {
                cmd_buttons.push(CmdButton {
                    id,
                    label,
                    rect: RectI::new(cx, btn_y, bw, btn_h),
                });
            } else {
                // Keep entry in list with empty rect so callers can index/match cleanly
                cmd_buttons.push(CmdButton {
                    id,
                    label,
                    rect: RectI::empty(),
                });
            }
            cx += bw + btn_gap;
        }
        if gi + 1 < groups.len() {
            let div_x = cx - btn_gap + div_pad;
            if div_x < w - 8 {
                cmd_dividers.push(div_x);
            }
            cx = div_x + 1 + div_pad;
        }
    }

    ChromeLayout {
        total_height: CHROME_TOTAL_H,
        tab_strip,
        tabs,
        new_tab_btn,
        nav_bar,
        back_btn,
        forward_btn,
        up_btn,
        address_bar,
        refresh_btn,
        search_box,
        cmd_bar,
        cmd_buttons,
        cmd_dividers,
    }
}

// ============================================================================
// Breadcrumb Splitter
// ============================================================================

/// Splits a filesystem path into clickable Win11-style `(label, full_path)` breadcrumb pairs.
///
/// Examples:
/// - `r"C:\Users\v3nn7\Desktop"` -> `[("C:", "C:\\"), ("Users", "C:\\Users"), ("v3nn7", "C:\\Users\\v3nn7"), ("Desktop", "C:\\Users\\v3nn7\\Desktop")]`
/// - `r"D:\"` -> `[("D:", "D:\\")]`
/// - `r"\\server\share\docs"` -> `[("\\\\server\\share", "\\\\server\\share\\"), ("docs", "\\\\server\\share\\docs")]`
pub fn split_breadcrumbs(path: &str) -> Vec<(String, String)> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let normalized = trimmed.replace('/', "\\");

    // UNC path: \\server\share\...
    if let Some(rest) = normalized.strip_prefix("\\\\") {
        let parts: Vec<&str> = rest.split('\\').filter(|s| !s.is_empty()).collect();
        if parts.len() < 2 {
            let root = format!("\\\\{}", parts.join("\\"));
            return vec![(root.clone(), root)];
        }
        let share_label = format!("\\\\{}\\{}", parts[0], parts[1]);
        let share_root = format!("{}\\", share_label);
        let mut out = Vec::with_capacity(parts.len() - 1);
        out.push((share_label, share_root.clone()));

        let mut acc = share_root;
        for seg in &parts[2..] {
            if !acc.ends_with('\\') {
                acc.push('\\');
            }
            acc.push_str(seg);
            out.push(((*seg).to_string(), acc.clone()));
        }
        return out;
    }

    let parts: Vec<&str> = normalized.split('\\').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(parts.len());
    let first = parts[0];

    // Drive letter root like "C:"
    let bytes = first.as_bytes();
    let is_drive = bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';

    let mut acc = if is_drive {
        let root = format!("{}\\", first);
        out.push((first.to_string(), root.clone()));
        root
    } else {
        out.push((first.to_string(), first.to_string()));
        first.to_string()
    };

    for seg in &parts[1..] {
        if !acc.ends_with('\\') {
            acc.push('\\');
        }
        acc.push_str(seg);
        out.push(((*seg).to_string(), acc.clone()));
    }

    out
}

// ============================================================================
// Win32 GDI Draw Helpers
// ============================================================================

pub type HDC = *mut c_void;
pub type HBRUSH = *mut c_void;
pub type HPEN = *mut c_void;
pub type HGDIOBJ = *mut c_void;

#[repr(C)]
#[allow(non_snake_case)]
struct WinRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

const NULL_PEN: i32 = 8;
const PS_SOLID: i32 = 0;

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: u32) -> HBRUSH;
    fn CreatePen(style: i32, width: i32, color: u32) -> HPEN;
    fn GetStockObject(index: i32) -> HGDIOBJ;
    fn SelectObject(hdc: HDC, obj: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(obj: HGDIOBJ) -> i32;
    fn RoundRect(
        hdc: HDC,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> i32;
    fn MoveToEx(hdc: HDC, x: i32, y: i32, lp_pt: *mut c_void) -> i32;
    fn LineTo(hdc: HDC, x: i32, y: i32) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn FillRect(hdc: HDC, rect: *const WinRect, brush: HBRUSH) -> i32;
}

/// Fills a rectangle with rounded top-left and top-right corners (`radius`) and square
/// bottom corners so an active tab merges seamlessly into the navigation bar below.
///
/// # Safety
/// `hdc` must be a valid Win32 device context handle.
pub unsafe fn fill_top_round_rect(hdc: HDC, r: RectI, radius: i32, fill_color: u32) {
    if hdc.is_null() || r.is_empty() {
        return;
    }
    let rad = radius.max(0).min(r.w / 2).min(r.h);
    let brush = CreateSolidBrush(fill_color);
    if brush.is_null() {
        return;
    }

    if rad == 0 {
        let wr = WinRect {
            left: r.x,
            top: r.y,
            right: r.right(),
            bottom: r.bottom(),
        };
        FillRect(hdc, &wr, brush);
        DeleteObject(brush);
        return;
    }

    let old_brush = SelectObject(hdc, brush);
    let old_pen = SelectObject(hdc, GetStockObject(NULL_PEN));

    // Rounded top cap: extend bottom beyond the target rect so only the top corners round.
    let d = rad * 2;
    let cap_bottom = (r.y + rad * 2).min(r.bottom() + 1);
    RoundRect(hdc, r.x, r.y, r.right() + 1, cap_bottom, d, d);

    // Square bottom body merged seamlessly under the top corners.
    let body = WinRect {
        left: r.x,
        top: r.y + rad,
        right: r.right(),
        bottom: r.bottom(),
    };
    if body.bottom > body.top {
        FillRect(hdc, &body, brush);
    }

    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_brush);
    DeleteObject(brush);
}

/// Fills a fully rounded rectangle with an optional 1px solid border.
///
/// # Safety
/// `hdc` must be a valid Win32 device context handle.
pub unsafe fn fill_round_rect(
    hdc: HDC,
    r: RectI,
    radius: i32,
    fill_color: u32,
    border_color: Option<u32>,
) {
    if hdc.is_null() || r.is_empty() {
        return;
    }
    let brush = CreateSolidBrush(fill_color);
    if brush.is_null() {
        return;
    }
    let pen = match border_color {
        Some(c) => CreatePen(PS_SOLID, 1, c),
        None => null_mut(),
    };
    let pen_to_use = if pen.is_null() {
        GetStockObject(NULL_PEN)
    } else {
        pen
    };

    let old_brush = SelectObject(hdc, brush);
    let old_pen = SelectObject(hdc, pen_to_use);

    let d = radius.max(0).min(r.w / 2).min(r.h / 2) * 2;
    RoundRect(hdc, r.x, r.y, r.right(), r.bottom(), d, d);

    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_brush);
    if !pen.is_null() {
        DeleteObject(pen);
    }
    DeleteObject(brush);
}

/// Draws a subtle flat hover or pressed pill behind a toolbar/tab button.
///
/// # Safety
/// `hdc` must be a valid Win32 device context handle.
pub unsafe fn draw_hover_pill(hdc: HDC, r: RectI, hovered: bool, pressed: bool, radius: i32) {
    if !hovered && !pressed {
        return;
    }
    let col = if pressed {
        COL_HOVER_PRESSED
    } else {
        COL_HOVER
    };
    fill_round_rect(hdc, r, radius, col, None);
}

/// Draws a crisp 1px horizontal hairline separator from `x1` to `x2` (exclusive) at `y`.
///
/// # Safety
/// `hdc` must be a valid Win32 device context handle.
pub unsafe fn draw_hline(hdc: HDC, x1: i32, x2: i32, y: i32, color: u32) {
    if hdc.is_null() || x2 <= x1 {
        return;
    }
    let pen = CreatePen(PS_SOLID, 1, color);
    if pen.is_null() {
        return;
    }
    let old_pen = SelectObject(hdc, pen);
    MoveToEx(hdc, x1, y, null_mut());
    LineTo(hdc, x2, y);
    SelectObject(hdc, old_pen);
    DeleteObject(pen);
}

/// Draws a crisp 1px vertical hairline divider from `y1` to `y2` (exclusive) at `x`.
///
/// # Safety
/// `hdc` must be a valid Win32 device context handle.
pub unsafe fn draw_vline(hdc: HDC, x: i32, y1: i32, y2: i32, color: u32) {
    if hdc.is_null() || y2 <= y1 {
        return;
    }
    let pen = CreatePen(PS_SOLID, 1, color);
    if pen.is_null() {
        return;
    }
    let old_pen = SelectObject(hdc, pen);
    MoveToEx(hdc, x, y1, null_mut());
    LineTo(hdc, x, y2);
    SelectObject(hdc, old_pen);
    DeleteObject(pen);
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_contains_bounds() {
        let r = RectI::new(10, 20, 100, 40);
        assert!(r.contains(10, 20));
        assert!(r.contains(109, 59));
        assert!(!r.contains(9, 20));
        assert!(!r.contains(10, 19));
        assert!(!r.contains(110, 20));
        assert!(!r.contains(10, 60));
        assert!(!RectI::empty().contains(0, 0));
    }

    #[test]
    fn compute_chrome_band_heights_and_non_overlapping() {
        let c = compute_chrome(1200, 3);
        assert_eq!(c.total_height, 120);
        assert_eq!(c.tab_strip, RectI::new(0, 0, 1200, 36));
        assert_eq!(c.nav_bar, RectI::new(0, 36, 1200, 44));
        assert_eq!(c.cmd_bar, RectI::new(0, 80, 1200, 40));

        // Tabs stay inside tab strip and merge with nav bar bottom edge
        assert_eq!(c.tabs.len(), 3);
        for (i, t) in c.tabs.iter().enumerate() {
            assert_eq!(t.rect.bottom(), c.nav_bar.y);
            assert!(t.rect.y >= c.tab_strip.y);
            assert!(t.rect.right() <= c.new_tab_btn.x);
            assert!(t.close_rect.contains(t.close_rect.x, t.close_rect.y));
            if i > 0 {
                assert!(t.rect.x >= c.tabs[i - 1].rect.right());
            }
        }
        assert!(c.new_tab_btn.right() <= 1200);

        // Nav bar controls ordered left-to-right without overlap
        assert!(c.back_btn.right() <= c.forward_btn.x);
        assert!(c.forward_btn.right() <= c.up_btn.x);
        assert!(c.up_btn.right() <= c.address_bar.x);
        assert!(c.address_bar.right() <= c.search_box.x);
        assert!(c.search_box.right() <= 1200);
        assert!(c.refresh_btn.x >= c.address_bar.x);
        assert!(c.refresh_btn.right() <= c.address_bar.right());
    }

    #[test]
    fn compute_chrome_command_bar_items_and_dividers() {
        let c = compute_chrome(1200, 1);
        assert_eq!(c.cmd_buttons.len(), 10);
        assert_eq!(c.cmd_buttons[0].id, CmdId::New);
        assert_eq!(c.cmd_buttons[0].label, "+ Nowy");
        assert_eq!(c.cmd_buttons[8].id, CmdId::Sort);
        assert_eq!(c.cmd_buttons[8].label, "Sortuj");
        assert_eq!(c.cmd_buttons[9].id, CmdId::Terminal);
        assert_eq!(c.cmd_buttons[9].label, "Terminal");

        assert_eq!(c.cmd_dividers.len(), 4);
        for pair in c.cmd_buttons.windows(2) {
            assert!(pair[0].rect.right() <= pair[1].rect.x);
        }
        for b in &c.cmd_buttons {
            assert!(!b.rect.is_empty());
            assert!(b.rect.y >= c.cmd_bar.y && b.rect.bottom() <= c.cmd_bar.bottom());
            assert!(b.rect.right() <= 1200);
        }
    }

    #[test]
    fn compute_chrome_narrow_and_zero_width() {
        let narrow = compute_chrome(200, 2);
        assert_eq!(narrow.tabs.len(), 2);
        assert!(narrow.search_box.is_empty());

        let zero = compute_chrome(0, 0);
        assert_eq!(zero.tabs.len(), 0);
        assert_eq!(zero.tab_strip.w, 0);
        assert!(zero.address_bar.is_empty());
    }

    #[test]
    fn split_breadcrumbs_drive_paths() {
        assert_eq!(split_breadcrumbs(""), vec![]);
        assert_eq!(
            split_breadcrumbs(r"C:\"),
            vec![("C:".to_string(), r"C:\".to_string())]
        );
        assert_eq!(
            split_breadcrumbs(r"C:\Users\v3nn7\Desktop\"),
            vec![
                ("C:".to_string(), r"C:\".to_string()),
                ("Users".to_string(), r"C:\Users".to_string()),
                ("v3nn7".to_string(), r"C:\Users\v3nn7".to_string()),
                ("Desktop".to_string(), r"C:\Users\v3nn7\Desktop".to_string()),
            ]
        );
    }

    #[test]
    fn split_breadcrumbs_forward_slashes_and_unc() {
        assert_eq!(
            split_breadcrumbs("D:/Projects/ferris"),
            vec![
                ("D:".to_string(), r"D:\".to_string()),
                ("Projects".to_string(), r"D:\Projects".to_string()),
                ("ferris".to_string(), r"D:\Projects\ferris".to_string()),
            ]
        );
        assert_eq!(
            split_breadcrumbs(r"\\nas\media\music"),
            vec![
                (r"\\nas\media".to_string(), r"\\nas\media\".to_string()),
                ("music".to_string(), r"\\nas\media\music".to_string()),
            ]
        );
    }
}
