#![cfg_attr(not(test), windows_subsystem = "windows")]

use std::ffi::c_void;
use std::ptr::{null, null_mut};

// ---------------------------------------------------------------------------
// Palette & Constants (Dark Fluent 2)
// ---------------------------------------------------------------------------

const BG_COLOR: Rgb = Rgb::new(0x19, 0x19, 0x19);
const SURFACE_COLOR: Rgb = Rgb::new(0x25, 0x25, 0x25);
const SURFACE_HOVER_COLOR: Rgb = Rgb::new(0x2F, 0x2F, 0x2F);
const BORDER_COLOR: Rgb = Rgb::new(0x33, 0x33, 0x33);
const DEFAULT_ACCENT: Rgb = Rgb::new(0xE0, 0x5A, 0x2B);

const TEXT_PRIMARY: Rgb = Rgb::new(0xF2, 0xF4, 0xF7);
const TEXT_SECONDARY: Rgb = Rgb::new(0xAC, 0xB4, 0xBE);
const TEXT_SEC_CLOCK: Rgb = Rgb::new(0x94, 0x9C, 0xA6);
const TEXT_DIM: Rgb = Rgb::new(0x66, 0x6E, 0x78);
const TEXT_HEADER_DAY: Rgb = Rgb::new(0x88, 0x90, 0x9A);
const WHITE: Rgb = Rgb::new(0xFF, 0xFF, 0xFF);

// Segoe Fluent Icons chevron glyphs
const GLYPH_CHEVRON_LEFT: &str = "\u{E76B}";
const GLYPH_CHEVRON_RIGHT: &str = "\u{E76C}";

const DAY_HEADERS: [&str; 7] = ["Pon", "Wt", "Śr", "Czw", "Pt", "Sob", "Nd"];
const MONTH_NAMES_NOM: [&str; 12] = [
    "Styczeń",
    "Luty",
    "Marzec",
    "Kwiecień",
    "Maj",
    "Czerwiec",
    "Lipiec",
    "Sierpień",
    "Wrzesień",
    "Październik",
    "Listopad",
    "Grudzień",
];
const MONTH_NAMES_GEN: [&str; 12] = [
    "stycznia",
    "lutego",
    "marca",
    "kwietnia",
    "maja",
    "czerwca",
    "lipca",
    "sierpnia",
    "września",
    "października",
    "listopada",
    "grudnia",
];
const WEEKDAY_NAMES: [&str; 7] = [
    "Poniedziałek",
    "Wtorek",
    "Środa",
    "Czwartek",
    "Piątek",
    "Sobota",
    "Niedziela",
];

// Logical layout dimensions (at 96 DPI)
const WIN_W: i32 = 336;
const PAD_X: i32 = 18;
const PAD_TOP: i32 = 16;
const PAD_BOTTOM: i32 = 16;
const CLOCK_ROW_H: i32 = 42;
const DATE_ROW_H: i32 = 20;
const BANNER_GAP_BOTTOM: i32 = 12;
const DIVIDER_H: i32 = 1;
const NAV_GAP_TOP: i32 = 12;
const NAV_ROW_H: i32 = 28;
const NAV_GAP_BOTTOM: i32 = 10;
const DOW_ROW_H: i32 = 22;
const DOW_GAP_BOTTOM: i32 = 4;
const GRID_ROW_H: i32 = 38;
const GRID_ROWS: i32 = 6;
const GRID_COLS: i32 = 7;
const CELL_DIAM: i32 = 34;

const TIMER_CLOCK_ID: usize = 1;
const TIMER_CLOCK_MS: u32 = 250;
const DEACTIVATE_GRACE_MS: u64 = 180;

// ---------------------------------------------------------------------------
// Color & Geometry Helpers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rgb {
    r: u8,
    g: u8,
    b: u8,
}

impl Rgb {
    const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    const fn to_colorref(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }

    fn shift(self, delta: i32) -> Self {
        Self {
            r: (self.r as i32 + delta).clamp(0, 255) as u8,
            g: (self.g as i32 + delta).clamp(0, 255) as u8,
            b: (self.b as i32 + delta).clamp(0, 255) as u8,
        }
    }

    fn over(self, bg: Rgb, alpha: u8) -> Self {
        let a = alpha as u32;
        let inv = 255 - a;
        Self {
            r: ((self.r as u32 * a + bg.r as u32 * inv + 127) / 255) as u8,
            g: ((self.g as u32 * a + bg.g as u32 * inv + 127) / 255) as u8,
            b: ((self.b as u32 * a + bg.b as u32 * inv + 127) / 255) as u8,
        }
    }
}

fn parse_hex_color(raw: &str) -> Option<Rgb> {
    let hex = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Rgb::new(r, g, b))
}

fn parse_accent_from_args<I, S>(args: I) -> Rgb
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut iter = args.into_iter().map(|s| s.as_ref().to_string());
    while let Some(arg) = iter.next() {
        if let Some(val) = arg.strip_prefix("--accent=") {
            if let Some(c) = parse_hex_color(val) {
                return c;
            }
        } else if arg == "--accent" {
            if let Some(val) = iter.next() {
                if let Some(c) = parse_hex_color(&val) {
                    return c;
                }
            }
        }
    }
    DEFAULT_ACCENT
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BoxRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl BoxRect {
    const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    const fn height(self) -> i32 {
        self.bottom - self.top
    }

    const fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    const fn to_win32(self) -> RECT {
        RECT {
            left: self.left,
            top: self.top,
            right: self.right,
            bottom: self.bottom,
        }
    }
}

fn scale_px(logical: i32, dpi: u32) -> i32 {
    let d = dpi.max(72) as i64;
    ((logical as i64 * d + 48) / 96) as i32
}

// ---------------------------------------------------------------------------
// Calendar Date Math (Pure, Zero Dependencies)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Date {
    year: i32,
    month: u32, // 1..=12
    day: u32,   // 1..=31
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GridCell {
    date: Date,
    in_month: bool,
    is_weekend: bool,
}

const fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

const fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Converts a civil date to days since 1970-01-01 (Howard Hinnant's algorithm).
const fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = year as i64 - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let d = day as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe as i64 - 719468
}

/// Returns day of week with Monday = 0 .. Sunday = 6.
const fn day_of_week_mon0(year: i32, month: u32, day: u32) -> usize {
    // 1970-01-01 was Thursday (index 3 in Mon=0..Sun=6).
    let z = days_from_civil(year, month, day);
    (z + 3).rem_euclid(7) as usize
}

/// Shifts `(year, month)` by `delta` months, handling year rollover.
fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let total = (year - 1) * 12 + (month as i32 - 1) + delta;
    let max_total = 9999 * 12 - 1;
    let clamped = total.clamp(0, max_total);
    let new_year = clamped / 12 + 1;
    let new_month = (clamped % 12 + 1) as u32;
    (new_year, new_month)
}

/// Builds a 6x7 (42-cell) Monday-first month grid.
fn build_month_grid(year: i32, month: u32) -> [GridCell; 42] {
    let first_dow = day_of_week_mon0(year, month, 1) as i32; // 0=Mon..6=Sun
    let cur_days = days_in_month(year, month) as i32;
    let (prev_y, prev_m) = shift_month(year, month, -1);
    let prev_days = days_in_month(prev_y, prev_m) as i32;
    let (next_y, next_m) = shift_month(year, month, 1);

    let mut cells = [GridCell {
        date: Date {
            year,
            month,
            day: 1,
        },
        in_month: true,
        is_weekend: false,
    }; 42];

    for i in 0..42 {
        let offset = i as i32 - first_dow;
        let (date, in_month) = if offset < 0 {
            let d = (prev_days + offset + 1).max(1) as u32;
            (
                Date {
                    year: prev_y,
                    month: prev_m,
                    day: d,
                },
                false,
            )
        } else if offset >= cur_days {
            let d = (offset - cur_days + 1) as u32;
            (
                Date {
                    year: next_y,
                    month: next_m,
                    day: d,
                },
                false,
            )
        } else {
            (
                Date {
                    year,
                    month,
                    day: (offset + 1) as u32,
                },
                true,
            )
        };
        cells[i] = GridCell {
            date,
            in_month,
            is_weekend: (i % 7) >= 5,
        };
    }

    cells
}

fn format_month_title(year: i32, month: u32) -> String {
    let idx = (month.clamp(1, 12) - 1) as usize;
    format!("{} {}", MONTH_NAMES_NOM[idx], year)
}

fn format_polish_date(d: Date) -> String {
    let dow = day_of_week_mon0(d.year, d.month, d.day);
    let m_idx = (d.month.clamp(1, 12) - 1) as usize;
    format!(
        "{}, {} {} {}",
        WEEKDAY_NAMES[dow], d.day, MONTH_NAMES_GEN[m_idx], d.year
    )
}

fn format_clock_hm(hour: u16, minute: u16) -> String {
    format!("{:02}:{:02}", hour, minute)
}

fn format_clock_sec(second: u16) -> String {
    format!(":{:02}", second)
}

// ---------------------------------------------------------------------------
// Layout Calculation
// ---------------------------------------------------------------------------

struct Layout {
    win_w: i32,
    win_h: i32,
    clock_rect: BoxRect,
    date_dot: BoxRect,
    date_rect: BoxRect,
    divider_y: i32,
    divider_left: i32,
    divider_right: i32,
    month_title_rect: BoxRect,
    today_btn: BoxRect,
    prev_btn: BoxRect,
    next_btn: BoxRect,
    dow_rects: [BoxRect; 7],
    cells: [BoxRect; 42],
    cell_circles: [BoxRect; 42],
}

fn compute_layout(dpi: u32) -> Layout {
    let s = |v: i32| scale_px(v, dpi);
    let win_w = s(WIN_W);
    let pad_x = s(PAD_X);
    let inner_w = win_w - pad_x * 2;

    let mut y = s(PAD_TOP);
    let clock_h = s(CLOCK_ROW_H);
    let clock_rect = BoxRect::new(pad_x, y, win_w - pad_x, y + clock_h);
    y += clock_h;

    let date_h = s(DATE_ROW_H);
    let dot_sz = s(6).max(4);
    let dot_y = y + (date_h - dot_sz) / 2;
    let date_dot = BoxRect::new(pad_x + s(1), dot_y, pad_x + s(1) + dot_sz, dot_y + dot_sz);
    let date_rect = BoxRect::new(date_dot.right + s(7), y, win_w - pad_x, y + date_h);
    y += date_h + s(BANNER_GAP_BOTTOM);

    let divider_y = y;
    y += s(DIVIDER_H).max(1) + s(NAV_GAP_TOP);

    let nav_h = s(NAV_ROW_H);
    let nav_btn_sz = nav_h;
    let next_btn = BoxRect::new(
        win_w - pad_x - nav_btn_sz,
        y,
        win_w - pad_x,
        y + nav_btn_sz,
    );
    let prev_btn = BoxRect::new(
        next_btn.left - s(2) - nav_btn_sz,
        y,
        next_btn.left - s(2),
        y + nav_btn_sz,
    );
    let today_w = s(48);
    let today_h = s(24);
    let today_y = y + (nav_h - today_h) / 2;
    let today_btn = BoxRect::new(
        prev_btn.left - s(8) - today_w,
        today_y,
        prev_btn.left - s(8),
        today_y + today_h,
    );
    let month_title_rect = BoxRect::new(pad_x + s(1), y, today_btn.left - s(6), y + nav_h);
    y += nav_h + s(NAV_GAP_BOTTOM);

    let dow_h = s(DOW_ROW_H);
    let mut dow_rects = [BoxRect::new(0, 0, 0, 0); 7];
    for c in 0..7 {
        let x0 = pad_x + (inner_w * c) / GRID_COLS;
        let x1 = pad_x + (inner_w * (c + 1)) / GRID_COLS;
        dow_rects[c as usize] = BoxRect::new(x0, y, x1, y + dow_h);
    }
    y += dow_h + s(DOW_GAP_BOTTOM);

    let row_h = s(GRID_ROW_H);
    let diam = s(CELL_DIAM);
    let mut cells = [BoxRect::new(0, 0, 0, 0); 42];
    let mut cell_circles = [BoxRect::new(0, 0, 0, 0); 42];
    for r in 0..GRID_ROWS {
        for c in 0..GRID_COLS {
            let i = (r * GRID_COLS + c) as usize;
            let x0 = pad_x + (inner_w * c) / GRID_COLS;
            let x1 = pad_x + (inner_w * (c + 1)) / GRID_COLS;
            let y0 = y + r * row_h;
            let y1 = y0 + row_h;
            cells[i] = BoxRect::new(x0, y0, x1, y1);
            let cx = x0 + (x1 - x0 - diam) / 2;
            let cy = y0 + (y1 - y0 - diam) / 2;
            cell_circles[i] = BoxRect::new(cx, cy, cx + diam, cy + diam);
        }
    }
    y += GRID_ROWS * row_h + s(PAD_BOTTOM);

    Layout {
        win_w,
        win_h: y,
        clock_rect,
        date_dot,
        date_rect,
        divider_y,
        divider_left: pad_x,
        divider_right: win_w - pad_x,
        month_title_rect,
        today_btn,
        prev_btn,
        next_btn,
        dow_rects,
        cells,
        cell_circles,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HitTarget {
    None,
    TodayBtn,
    PrevBtn,
    NextBtn,
    DayCell(usize),
}

fn hit_test(layout: &Layout, x: i32, y: i32) -> HitTarget {
    if layout.today_btn.contains(x, y) {
        return HitTarget::TodayBtn;
    }
    if layout.prev_btn.contains(x, y) {
        return HitTarget::PrevBtn;
    }
    if layout.next_btn.contains(x, y) {
        return HitTarget::NextBtn;
    }
    for (i, rect) in layout.cells.iter().enumerate() {
        if rect.contains(x, y) {
            return HitTarget::DayCell(i);
        }
    }
    HitTarget::None
}

// ---------------------------------------------------------------------------
// Win32 FFI (user32, gdi32, dwmapi, kernel32)
// ---------------------------------------------------------------------------

type BOOL = i32;
type UINT = u32;
type DWORD = u32;
type WORD = u16;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type HANDLE = *mut c_void;
type HWND = *mut c_void;
type HDC = *mut c_void;
type HBITMAP = *mut c_void;
type HBRUSH = *mut c_void;
type HPEN = *mut c_void;
type HFONT = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HINSTANCE = *mut c_void;
type HGDIOBJ = *mut c_void;
type HMONITOR = *mut c_void;
type COLORREF = u32;
type ATOM = u16;

type WNDPROC = unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT;

const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;
const CS_DROPSHADOW: UINT = 0x0002_0000;

const WS_POPUP: DWORD = 0x8000_0000;
const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
const WS_EX_TOPMOST: DWORD = 0x0000_0008;
const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;

const SW_SHOWNORMAL: i32 = 1;
const SWP_NOZORDER: UINT = 0x0004;
const SWP_NOACTIVATE: UINT = 0x0010;

const WM_CREATE: UINT = 0x0001;
const WM_DESTROY: UINT = 0x0002;
const WM_SIZE: UINT = 0x0005;
const WM_ACTIVATE: UINT = 0x0006;
const WM_PAINT: UINT = 0x000F;
const WM_CLOSE: UINT = 0x0010;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_SETCURSOR: UINT = 0x0020;
const WM_KEYDOWN: UINT = 0x0100;
const WM_TIMER: UINT = 0x0113;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_MOUSEWHEEL: UINT = 0x020A;
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_DPICHANGED: UINT = 0x02E0;

const WA_INACTIVE: usize = 0;

const VK_ESCAPE: WPARAM = 0x1B;
const VK_PRIOR: WPARAM = 0x21; // Page Up
const VK_NEXT: WPARAM = 0x22; // Page Down
const VK_HOME: WPARAM = 0x24;
const VK_LEFT: WPARAM = 0x25;
const VK_RIGHT: WPARAM = 0x27;

const IDC_ARROW: *const u16 = 32512 as *const u16;
const IDC_HAND: *const u16 = 32649 as *const u16;

const TRANSPARENT: i32 = 1;
const SRCCOPY: DWORD = 0x00CC_0020;
const DT_LEFT: UINT = 0x0000;
const DT_CENTER: UINT = 0x0001;
const DT_VCENTER: UINT = 0x0004;
const DT_SINGLELINE: UINT = 0x0020;
const DT_NOPREFIX: UINT = 0x0800;
const DT_END_ELLIPSIS: UINT = 0x8000;

const PS_SOLID: i32 = 0;
const PS_NULL: i32 = 5;
const NULL_BRUSH: i32 = 5;

const FW_NORMAL: i32 = 400;
const FW_SEMIBOLD: i32 = 600;
const FW_BOLD: i32 = 700;
const DEFAULT_CHARSET: DWORD = 1;
const OUT_DEFAULT_PRECIS: DWORD = 0;
const CLIP_DEFAULT_PRECIS: DWORD = 0;
const CLEARTYPE_QUALITY: DWORD = 5;
const DEFAULT_PITCH: DWORD = 0;

const MONITOR_DEFAULTTOPRIMARY: DWORD = 1;
const MONITOR_DEFAULTTONEAREST: DWORD = 2;

const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
const DWMWA_BORDER_COLOR: DWORD = 34;
const DWMWCP_ROUND: i32 = 2;

const GWLP_USERDATA: i32 = -21;
const TME_LEAVE: DWORD = 0x0000_0002;
const HTCLIENT: isize = 1;

const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

#[repr(C)]
#[derive(Clone, Copy)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct SIZE {
    cx: i32,
    cy: i32,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
    time: DWORD,
    pt: POINT,
}

#[repr(C)]
struct WNDCLASSEXW {
    cb_size: UINT,
    style: UINT,
    lpfn_wnd_proc: WNDPROC,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: HINSTANCE,
    h_icon: HICON,
    h_cursor: HCURSOR,
    hbr_background: HBRUSH,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: HICON,
}

#[repr(C)]
struct PAINTSTRUCT {
    hdc: HDC,
    f_erase: BOOL,
    rc_paint: RECT,
    f_restore: BOOL,
    f_inc_update: BOOL,
    rgb_reserved: [u8; 32],
}

#[repr(C)]
struct TRACKMOUSEEVENT {
    cb_size: DWORD,
    dw_flags: DWORD,
    hwnd_track: HWND,
    dw_hover_time: DWORD,
}

#[repr(C)]
struct MONITORINFO {
    cb_size: DWORD,
    rc_monitor: RECT,
    rc_work: RECT,
    dw_flags: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SYSTEMTIME {
    w_year: WORD,
    w_month: WORD,
    w_day_of_week: WORD,
    w_day: WORD,
    w_hour: WORD,
    w_minute: WORD,
    w_second: WORD,
    w_milliseconds: WORD,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
    fn CreateWindowExW(
        dw_ex_style: DWORD,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: DWORD,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        hwnd_parent: HWND,
        h_menu: HANDLE,
        h_instance: HINSTANCE,
        lp_param: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
    fn DestroyWindow(hwnd: HWND) -> BOOL;
    fn ShowWindow(hwnd: HWND, n_cmd_show: i32) -> BOOL;
    fn UpdateWindow(hwnd: HWND) -> BOOL;
    fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    fn SetWindowPos(
        hwnd: HWND,
        hwnd_insert_after: HWND,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        u_flags: UINT,
    ) -> BOOL;
    fn PostQuitMessage(n_exit_code: i32);
    fn GetMessageW(lp_msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> BOOL;
    fn TranslateMessage(lp_msg: *const MSG) -> BOOL;
    fn DispatchMessageW(lp_msg: *const MSG) -> LRESULT;
    fn BeginPaint(hwnd: HWND, lp_paint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hwnd: HWND, lp_paint: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hwnd: HWND, lp_rect: *const RECT, b_erase: BOOL) -> BOOL;
    fn GetClientRect(hwnd: HWND, lp_rect: *mut RECT) -> BOOL;
    fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn DrawTextW(
        hdc: HDC,
        lpch_text: *const u16,
        cch_text: i32,
        lprc: *mut RECT,
        format: UINT,
    ) -> i32;
    fn SetTimer(hwnd: HWND, n_id_event: usize, u_elapse: UINT, lp_timer_func: *const c_void)
        -> usize;
    fn KillTimer(hwnd: HWND, u_id_event: usize) -> BOOL;
    fn LoadCursorW(h_instance: HINSTANCE, lp_cursor_name: *const u16) -> HCURSOR;
    fn SetCursor(h_cursor: HCURSOR) -> HCURSOR;
    fn TrackMouseEvent(lp_event_track: *mut TRACKMOUSEEVENT) -> BOOL;
    fn GetCursorPos(lp_point: *mut POINT) -> BOOL;
    fn MonitorFromPoint(pt: POINT, dw_flags: DWORD) -> HMONITOR;
    fn GetMonitorInfoW(h_monitor: HMONITOR, lpmi: *mut MONITORINFO) -> BOOL;
    fn GetDpiForWindow(hwnd: HWND) -> UINT;
    fn SetProcessDpiAwarenessContext(value: isize) -> BOOL;
    fn SetWindowLongPtrW(hwnd: HWND, n_index: i32, dw_new_long: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: HWND, n_index: i32) -> isize;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    fn BitBlt(
        hdc: HDC,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdc_src: HDC,
        x1: i32,
        y1: i32,
        rop: DWORD,
    ) -> BOOL;
    fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    fn CreatePen(i_style: i32, c_width: i32, color: COLORREF) -> HPEN;
    fn GetStockObject(i: i32) -> HGDIOBJ;
    fn RoundRect(
        hdc: HDC,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> BOOL;
    fn Ellipse(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    fn CreateFontW(
        c_height: i32,
        c_width: i32,
        c_escapement: i32,
        c_orientation: i32,
        c_weight: i32,
        b_italic: DWORD,
        b_underline: DWORD,
        b_strike_out: DWORD,
        i_char_set: DWORD,
        i_out_precision: DWORD,
        i_clip_precision: DWORD,
        i_quality: DWORD,
        i_pitch_and_family: DWORD,
        psz_face_name: *const u16,
    ) -> HFONT;
    fn GetTextExtentPoint32W(hdc: HDC, lp_string: *const u16, c: i32, lp_size: *mut SIZE) -> BOOL;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dw_attribute: DWORD,
        pv_attribute: *const c_void,
        cb_attribute: DWORD,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
    fn GetLocalTime(lp_system_time: *mut SYSTEMTIME);
    fn GetTickCount64() -> u64;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn now_local() -> (Date, u16, u16, u16) {
    let mut st = SYSTEMTIME {
        w_year: 0,
        w_month: 0,
        w_day_of_week: 0,
        w_day: 0,
        w_hour: 0,
        w_minute: 0,
        w_second: 0,
        w_milliseconds: 0,
    };
    unsafe { GetLocalTime(&mut st) };
    (
        Date {
            year: st.w_year as i32,
            month: st.w_month as u32,
            day: st.w_day as u32,
        },
        st.w_hour,
        st.w_minute,
        st.w_second,
    )
}

fn create_font(dpi: u32, logical_px: i32, weight: i32, face: &str) -> HFONT {
    let h = -scale_px(logical_px, dpi);
    let face_w = to_wide(face);
    unsafe {
        CreateFontW(
            h,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            DEFAULT_PITCH,
            face_w.as_ptr(),
        )
    }
}

fn draw_text_box(hdc: HDC, text: &str, rect: BoxRect, color: Rgb, font: HFONT, flags: UINT) {
    let wide = to_wide(text);
    let mut rc = rect.to_win32();
    unsafe {
        SelectObject(hdc, font);
        SetTextColor(hdc, color.to_colorref());
        DrawTextW(
            hdc,
            wide.as_ptr(),
            (wide.len() - 1) as i32,
            &mut rc,
            flags | DT_NOPREFIX,
        );
    }
}

fn fill_rect(hdc: HDC, rect: BoxRect, color: Rgb) {
    let rc = rect.to_win32();
    unsafe {
        let brush = CreateSolidBrush(color.to_colorref());
        FillRect(hdc, &rc, brush);
        DeleteObject(brush);
    }
}

fn fill_round_rect(hdc: HDC, rect: BoxRect, radius: i32, fill: Rgb, border: Option<Rgb>) {
    unsafe {
        let brush = CreateSolidBrush(fill.to_colorref());
        let old_brush = SelectObject(hdc, brush);
        let (pen, old_pen) = match border {
            Some(bc) => {
                let p = CreatePen(PS_SOLID, 1, bc.to_colorref());
                (p, SelectObject(hdc, p))
            }
            None => {
                let p = CreatePen(PS_NULL, 0, 0);
                (p, SelectObject(hdc, p))
            }
        };
        let d = radius * 2;
        RoundRect(hdc, rect.left, rect.top, rect.right, rect.bottom, d, d);
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_brush);
        DeleteObject(pen);
        DeleteObject(brush);
    }
}

fn fill_ellipse(hdc: HDC, rect: BoxRect, fill: Option<Rgb>, border: Option<Rgb>) {
    unsafe {
        let owned_brush = fill.map(|c| CreateSolidBrush(c.to_colorref()));
        let brush = owned_brush.unwrap_or_else(|| GetStockObject(NULL_BRUSH));
        let old_brush = SelectObject(hdc, brush);
        let (pen, old_pen) = match border {
            Some(bc) => {
                let p = CreatePen(PS_SOLID, 1, bc.to_colorref());
                (p, SelectObject(hdc, p))
            }
            None => {
                let p = CreatePen(PS_NULL, 0, 0);
                (p, SelectObject(hdc, p))
            }
        };
        Ellipse(hdc, rect.left, rect.top, rect.right, rect.bottom);
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_brush);
        DeleteObject(pen);
        if let Some(b) = owned_brush {
            DeleteObject(b);
        }
    }
}

// ---------------------------------------------------------------------------
// Cached Font & Backbuffer Resources
// ---------------------------------------------------------------------------

struct Fonts {
    clock_hm: HFONT,
    clock_sec: HFONT,
    date: HFONT,
    month_title: HFONT,
    pill: HFONT,
    icon: HFONT,
    dow: HFONT,
    day: HFONT,
    day_bold: HFONT,
}

impl Fonts {
    fn new(dpi: u32) -> Self {
        Self {
            clock_hm: create_font(dpi, 36, FW_SEMIBOLD, "Segoe UI"),
            clock_sec: create_font(dpi, 18, FW_NORMAL, "Segoe UI"),
            date: create_font(dpi, 12, FW_NORMAL, "Segoe UI"),
            month_title: create_font(dpi, 14, FW_SEMIBOLD, "Segoe UI"),
            pill: create_font(dpi, 11, FW_SEMIBOLD, "Segoe UI"),
            icon: create_font(dpi, 11, FW_NORMAL, "Segoe Fluent Icons"),
            dow: create_font(dpi, 11, FW_SEMIBOLD, "Segoe UI"),
            day: create_font(dpi, 12, FW_NORMAL, "Segoe UI"),
            day_bold: create_font(dpi, 12, FW_BOLD, "Segoe UI"),
        }
    }

    fn destroy(&mut self) {
        unsafe {
            for f in [
                self.clock_hm,
                self.clock_sec,
                self.date,
                self.month_title,
                self.pill,
                self.icon,
                self.dow,
                self.day,
                self.day_bold,
            ] {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
        }
        self.clock_hm = null_mut();
        self.clock_sec = null_mut();
        self.date = null_mut();
        self.month_title = null_mut();
        self.pill = null_mut();
        self.icon = null_mut();
        self.dow = null_mut();
        self.day = null_mut();
        self.day_bold = null_mut();
    }
}

struct Backbuffer {
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    w: i32,
    h: i32,
}

impl Backbuffer {
    fn empty() -> Self {
        Self {
            mem_dc: null_mut(),
            mem_bmp: null_mut(),
            old_bmp: null_mut(),
            w: 0,
            h: 0,
        }
    }

    fn ensure(&mut self, hdc: HDC, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        if !self.mem_dc.is_null() && self.w == w && self.h == h {
            return;
        }
        self.destroy();
        unsafe {
            let mem_dc = CreateCompatibleDC(hdc);
            if mem_dc.is_null() {
                return;
            }
            let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
            if mem_bmp.is_null() {
                DeleteDC(mem_dc);
                return;
            }
            let old_bmp = SelectObject(mem_dc, mem_bmp);
            self.mem_dc = mem_dc;
            self.mem_bmp = mem_bmp;
            self.old_bmp = old_bmp;
            self.w = w;
            self.h = h;
        }
    }

    fn destroy(&mut self) {
        unsafe {
            if !self.mem_dc.is_null() {
                if !self.old_bmp.is_null() {
                    SelectObject(self.mem_dc, self.old_bmp);
                }
                if !self.mem_bmp.is_null() {
                    DeleteObject(self.mem_bmp);
                }
                DeleteDC(self.mem_dc);
            }
        }
        self.mem_dc = null_mut();
        self.mem_bmp = null_mut();
        self.old_bmp = null_mut();
        self.w = 0;
        self.h = 0;
    }
}

// ---------------------------------------------------------------------------
// Application State
// ---------------------------------------------------------------------------

struct AppState {
    accent: Rgb,
    dpi: u32,
    layout: Layout,
    fonts: Fonts,
    backbuffer: Backbuffer,
    show_tick_ms: u64,
    today: Date,
    display_year: i32,
    display_month: u32,
    selected_date: Date,
    hour: u16,
    minute: u16,
    second: u16,
    hover: HitTarget,
    pressed: HitTarget,
    tracking_mouse: bool,
    dirty: bool,
    cursor_arrow: HCURSOR,
    cursor_hand: HCURSOR,
}

impl AppState {
    fn new(accent: Rgb, dpi: u32) -> Self {
        let (today, hour, minute, second) = now_local();
        Self {
            accent,
            dpi,
            layout: compute_layout(dpi),
            fonts: Fonts::new(dpi),
            backbuffer: Backbuffer::empty(),
            show_tick_ms: unsafe { GetTickCount64() },
            today,
            display_year: today.year,
            display_month: today.month,
            selected_date: today,
            hour,
            minute,
            second,
            hover: HitTarget::None,
            pressed: HitTarget::None,
            tracking_mouse: false,
            dirty: true,
            cursor_arrow: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
            cursor_hand: unsafe { LoadCursorW(null_mut(), IDC_HAND) },
        }
    }

    fn update_dpi(&mut self, dpi: u32) {
        if dpi == self.dpi || dpi == 0 {
            return;
        }
        self.dpi = dpi;
        self.layout = compute_layout(dpi);
        self.fonts.destroy();
        self.fonts = Fonts::new(dpi);
        self.backbuffer.destroy();
        self.dirty = true;
    }

    fn jump_today(&mut self) {
        let (today, h, m, s) = now_local();
        self.today = today;
        self.hour = h;
        self.minute = m;
        self.second = s;
        self.display_year = today.year;
        self.display_month = today.month;
        self.selected_date = today;
        self.dirty = true;
    }

    fn shift_display_month(&mut self, delta: i32) {
        let (ny, nm) = shift_month(self.display_year, self.display_month, delta);
        if ny != self.display_year || nm != self.display_month {
            self.display_year = ny;
            self.display_month = nm;
            self.dirty = true;
        }
    }

    fn render(&mut self, hdc: HDC) {
        let l = &self.layout;
        self.backbuffer.ensure(hdc, l.win_w, l.win_h);
        if self.backbuffer.mem_dc.is_null() {
            return;
        }
        if !self.dirty {
            return;
        }

        let mem = self.backbuffer.mem_dc;
        unsafe {
            SetBkMode(mem, TRANSPARENT);
        }

        // Background
        let full = BoxRect::new(0, 0, l.win_w, l.win_h);
        fill_rect(mem, full, BG_COLOR);

        // Live HH:mm:ss clock banner
        let hm = format_clock_hm(self.hour, self.minute);
        let sec = format_clock_sec(self.second);
        let hm_w = to_wide(&hm);
        let mut ext = SIZE { cx: 0, cy: 0 };
        unsafe {
            SelectObject(mem, self.fonts.clock_hm);
            GetTextExtentPoint32W(mem, hm_w.as_ptr(), (hm_w.len() - 1) as i32, &mut ext);
        }
        draw_text_box(
            mem,
            &hm,
            l.clock_rect,
            TEXT_PRIMARY,
            self.fonts.clock_hm,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let sec_rect = BoxRect::new(
            l.clock_rect.left + ext.cx + scale_px(2, self.dpi),
            l.clock_rect.top + scale_px(10, self.dpi),
            l.clock_rect.right,
            l.clock_rect.bottom - scale_px(4, self.dpi),
        );
        draw_text_box(
            mem,
            &sec,
            sec_rect,
            TEXT_SEC_CLOCK,
            self.fonts.clock_sec,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        // Accent dot + Polish full date
        fill_ellipse(mem, l.date_dot, Some(self.accent), None);
        let full_date = format_polish_date(self.today);
        draw_text_box(
            mem,
            &full_date,
            l.date_rect,
            TEXT_SECONDARY,
            self.fonts.date,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        // Divider hairline
        fill_rect(
            mem,
            BoxRect::new(
                l.divider_left,
                l.divider_y,
                l.divider_right,
                l.divider_y + scale_px(DIVIDER_H, self.dpi).max(1),
            ),
            BORDER_COLOR,
        );

        // Month title
        let title = format_month_title(self.display_year, self.display_month);
        draw_text_box(
            mem,
            &title,
            l.month_title_rect,
            TEXT_PRIMARY,
            self.fonts.month_title,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        // "Dziś" pill button
        let today_hover = self.hover == HitTarget::TodayBtn;
        let today_fill = if today_hover {
            SURFACE_HOVER_COLOR
        } else {
            SURFACE_COLOR
        };
        let today_border = if today_hover {
            self.accent
        } else {
            BORDER_COLOR
        };
        fill_round_rect(
            mem,
            l.today_btn,
            l.today_btn.height() / 2,
            today_fill,
            Some(today_border),
        );
        draw_text_box(
            mem,
            "Dziś",
            l.today_btn,
            self.accent.shift(24),
            self.fonts.pill,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // Prev / Next chevron icon buttons
        let prev_hover = self.hover == HitTarget::PrevBtn;
        if prev_hover {
            fill_ellipse(mem, l.prev_btn, Some(SURFACE_COLOR), Some(BORDER_COLOR));
        }
        draw_text_box(
            mem,
            GLYPH_CHEVRON_LEFT,
            l.prev_btn,
            if prev_hover {
                TEXT_PRIMARY
            } else {
                TEXT_SECONDARY
            },
            self.fonts.icon,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        let next_hover = self.hover == HitTarget::NextBtn;
        if next_hover {
            fill_ellipse(mem, l.next_btn, Some(SURFACE_COLOR), Some(BORDER_COLOR));
        }
        draw_text_box(
            mem,
            GLYPH_CHEVRON_RIGHT,
            l.next_btn,
            if next_hover {
                TEXT_PRIMARY
            } else {
                TEXT_SECONDARY
            },
            self.fonts.icon,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // Weekday headers (Mon..Sun)
        let weekend_accent = self.accent.shift(26);
        for (i, label) in DAY_HEADERS.iter().enumerate() {
            let fg = if i >= 5 {
                weekend_accent
            } else {
                TEXT_HEADER_DAY
            };
            draw_text_box(
                mem,
                label,
                l.dow_rects[i],
                fg,
                self.fonts.dow,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }

        // 6x7 day grid
        let grid = build_month_grid(self.display_year, self.display_month);
        let selected_bg = self.accent.over(BG_COLOR, 42);
        let accent_hover = self.accent.shift(18);
        for (i, cell) in grid.iter().enumerate() {
            let is_today = cell.date == self.today;
            let is_selected = cell.date == self.selected_date;
            let is_hover = self.hover == HitTarget::DayCell(i);
            let circle = l.cell_circles[i];

            if is_today {
                let bg = if is_hover { accent_hover } else { self.accent };
                fill_ellipse(mem, circle, Some(bg), None);
            } else if is_selected {
                let bg = if is_hover {
                    SURFACE_HOVER_COLOR
                } else {
                    selected_bg
                };
                fill_ellipse(mem, circle, Some(bg), Some(self.accent));
            } else if is_hover {
                fill_ellipse(mem, circle, Some(SURFACE_COLOR), Some(BORDER_COLOR));
            }

            let fg = if is_today {
                WHITE
            } else if !cell.in_month {
                TEXT_DIM
            } else if cell.is_weekend {
                weekend_accent
            } else {
                TEXT_PRIMARY
            };
            let font = if is_today || is_selected {
                self.fonts.day_bold
            } else {
                self.fonts.day
            };
            let num_str = cell.date.day.to_string();
            draw_text_box(
                mem,
                &num_str,
                circle,
                fg,
                font,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }

        // Subtle crisp outer 1px border (complementing DWM rounded border)
        self.dirty = false;
    }

    fn blit(&self, hdc: HDC) {
        if self.backbuffer.mem_dc.is_null() {
            return;
        }
        unsafe {
            BitBlt(
                hdc,
                0,
                0,
                self.backbuffer.w,
                self.backbuffer.h,
                self.backbuffer.mem_dc,
                0,
                0,
                SRCCOPY,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Window Procedure & Positioning
// ---------------------------------------------------------------------------

unsafe fn get_state<'a>(hwnd: HWND) -> Option<&'a mut AppState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

unsafe fn apply_dwm_style(hwnd: HWND) {
    let dark: BOOL = 1;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        (&dark as *const BOOL).cast(),
        std::mem::size_of::<BOOL>() as DWORD,
    );
    let corner: i32 = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        (&corner as *const i32).cast(),
        std::mem::size_of::<i32>() as DWORD,
    );
    let border: COLORREF = BORDER_COLOR.to_colorref();
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_BORDER_COLOR,
        (&border as *const COLORREF).cast(),
        std::mem::size_of::<COLORREF>() as DWORD,
    );
}

unsafe fn calc_popup_origin(win_w: i32, win_h: i32, dpi: u32) -> (i32, i32) {
    let mut pt = POINT { x: 0, y: 0 };
    let _ = GetCursorPos(&mut pt);
    let mut mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    if mon.is_null() {
        mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
    }
    let mut mi = MONITORINFO {
        cb_size: std::mem::size_of::<MONITORINFO>() as DWORD,
        rc_monitor: RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        },
        rc_work: RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        },
        dw_flags: 0,
    };
    if !mon.is_null() {
        let _ = GetMonitorInfoW(mon, &mut mi);
    }
    let margin = scale_px(12, dpi);
    let x = mi.rc_work.right - win_w - margin;
    let y = mi.rc_work.bottom - win_h - margin;
    (
        x.max(mi.rc_work.left + margin),
        y.max(mi.rc_work.top + margin),
    )
}

fn mouse_xy(l_param: LPARAM) -> (i32, i32) {
    let x = (l_param & 0xFFFF) as u16 as i16 as i32;
    let y = ((l_param >> 16) & 0xFFFF) as u16 as i16 as i32;
    (x, y)
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let _ = SetTimer(hwnd, TIMER_CLOCK_ID, TIMER_CLOCK_MS, null());
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT {
                hdc: null_mut(),
                f_erase: 0,
                rc_paint: RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                },
                f_restore: 0,
                f_inc_update: 0,
                rgb_reserved: [0; 32],
            };
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(state) = get_state(hwnd) {
                state.render(hdc);
                state.blit(hdc);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_TIMER => {
            if w_param == TIMER_CLOCK_ID {
                if let Some(state) = get_state(hwnd) {
                    let (today, h, m, s) = now_local();
                    if today != state.today
                        || h != state.hour
                        || m != state.minute
                        || s != state.second
                    {
                        state.today = today;
                        state.hour = h;
                        state.minute = m;
                        state.second = s;
                        state.dirty = true;
                        let _ = InvalidateRect(hwnd, null(), 0);
                    }
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            if let Some(state) = get_state(hwnd) {
                if !state.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cb_size: std::mem::size_of::<TRACKMOUSEEVENT>() as DWORD,
                        dw_flags: TME_LEAVE,
                        hwnd_track: hwnd,
                        dw_hover_time: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                    state.tracking_mouse = true;
                }
                let (x, y) = mouse_xy(l_param);
                let hit = hit_test(&state.layout, x, y);
                if hit != state.hover {
                    state.hover = hit;
                    state.dirty = true;
                    let _ = InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Some(state) = get_state(hwnd) {
                state.tracking_mouse = false;
                state.pressed = HitTarget::None;
                if state.hover != HitTarget::None {
                    state.hover = HitTarget::None;
                    state.dirty = true;
                    let _ = InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_SETCURSOR => {
            if (l_param & 0xFFFF) as isize == HTCLIENT {
                if let Some(state) = get_state(hwnd) {
                    let cursor = if state.hover == HitTarget::None {
                        state.cursor_arrow
                    } else {
                        state.cursor_hand
                    };
                    SetCursor(cursor);
                    return 1;
                }
            }
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
        WM_LBUTTONDOWN => {
            if let Some(state) = get_state(hwnd) {
                let (x, y) = mouse_xy(l_param);
                state.pressed = hit_test(&state.layout, x, y);
            }
            0
        }
        WM_LBUTTONUP => {
            if let Some(state) = get_state(hwnd) {
                let (x, y) = mouse_xy(l_param);
                let hit = hit_test(&state.layout, x, y);
                let pressed = state.pressed;
                state.pressed = HitTarget::None;
                if hit == pressed {
                    match hit {
                        HitTarget::TodayBtn => {
                            state.jump_today();
                            let _ = InvalidateRect(hwnd, null(), 0);
                        }
                        HitTarget::PrevBtn => {
                            state.shift_display_month(-1);
                            let _ = InvalidateRect(hwnd, null(), 0);
                        }
                        HitTarget::NextBtn => {
                            state.shift_display_month(1);
                            let _ = InvalidateRect(hwnd, null(), 0);
                        }
                        HitTarget::DayCell(idx) => {
                            let grid = build_month_grid(state.display_year, state.display_month);
                            if let Some(cell) = grid.get(idx) {
                                state.selected_date = cell.date;
                                state.display_year = cell.date.year;
                                state.display_month = cell.date.month;
                                state.dirty = true;
                                let _ = InvalidateRect(hwnd, null(), 0);
                            }
                        }
                        HitTarget::None => {}
                    }
                }
            }
            0
        }
        WM_MOUSEWHEEL => {
            if let Some(state) = get_state(hwnd) {
                let delta = ((w_param >> 16) & 0xFFFF) as u16 as i16;
                if delta > 0 {
                    state.shift_display_month(-1);
                    let _ = InvalidateRect(hwnd, null(), 0);
                } else if delta < 0 {
                    state.shift_display_month(1);
                    let _ = InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_KEYDOWN => {
            match w_param {
                VK_ESCAPE => {
                    let _ = DestroyWindow(hwnd);
                }
                VK_LEFT | VK_PRIOR => {
                    if let Some(state) = get_state(hwnd) {
                        state.shift_display_month(-1);
                        let _ = InvalidateRect(hwnd, null(), 0);
                    }
                }
                VK_RIGHT | VK_NEXT => {
                    if let Some(state) = get_state(hwnd) {
                        state.shift_display_month(1);
                        let _ = InvalidateRect(hwnd, null(), 0);
                    }
                }
                VK_HOME => {
                    if let Some(state) = get_state(hwnd) {
                        state.jump_today();
                        let _ = InvalidateRect(hwnd, null(), 0);
                    }
                }
                _ => {}
            }
            0
        }
        WM_ACTIVATE => {
            if (w_param & 0xFFFF) == WA_INACTIVE {
                if let Some(state) = get_state(hwnd) {
                    let elapsed = GetTickCount64().saturating_sub(state.show_tick_ms);
                    if elapsed >= DEACTIVATE_GRACE_MS {
                        let _ = DestroyWindow(hwnd);
                    }
                }
            }
            0
        }
        WM_DPICHANGED => {
            let new_dpi = (w_param & 0xFFFF) as u32;
            if let Some(state) = get_state(hwnd) {
                state.update_dpi(new_dpi);
                let suggested = &*(l_param as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    null_mut(),
                    suggested.left,
                    suggested.top,
                    state.layout.win_w,
                    state.layout.win_h,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                let _ = InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_SIZE => {
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let _ = GetClientRect(hwnd, &mut rc);
            if let Some(state) = get_state(hwnd) {
                state.dirty = true;
            }
            0
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            let _ = KillTimer(hwnd, TIMER_CLOCK_ID);
            let ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut AppState;
            if !ptr.is_null() {
                let mut state = Box::from_raw(ptr);
                state.backbuffer.destroy();
                state.fonts.destroy();
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w_param, l_param),
    }
}

fn main() {
    let accent = parse_accent_from_args(std::env::args().skip(1));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let h_inst = GetModuleHandleW(null());
        let class_name = to_wide("FerrisCalendarPopup");
        let title = to_wide("Ferris Calendar");

        let wc = WNDCLASSEXW {
            cb_size: std::mem::size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfn_wnd_proc: wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: h_inst,
            h_icon: null_mut(),
            h_cursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbr_background: null_mut(),
            lpsz_menu_name: null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: null_mut(),
        };
        if RegisterClassExW(&wc) == 0 {
            return;
        }

        // Initial 96 DPI layout; adjusted immediately after HWND creation.
        let init_layout = compute_layout(96);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            init_layout.win_w,
            init_layout.win_h,
            null_mut(),
            null_mut(),
            h_inst,
            null_mut(),
        );
        if hwnd.is_null() {
            return;
        }

        let mut dpi = GetDpiForWindow(hwnd);
        if dpi == 0 {
            dpi = 96;
        }

        let state = Box::new(AppState::new(accent, dpi));
        let w = state.layout.win_w;
        let h = state.layout.win_h;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

        apply_dwm_style(hwnd);

        let (x, y) = calc_popup_origin(w, h, dpi);
        let _ = SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);

        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = UpdateWindow(hwnd);
        let _ = SetForegroundWindow(hwnd);

        let mut msg = MSG {
            hwnd: null_mut(),
            message: 0,
            w_param: 0,
            l_param: 0,
            time: 0,
            pt: POINT { x: 0, y: 0 },
        };
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leap_year_rules() {
        assert!(is_leap_year(2000));
        assert!(is_leap_year(2024));
        assert!(!is_leap_year(1900));
        assert!(!is_leap_year(2025));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2025, 2), 28);
        assert_eq!(days_in_month(2026, 12), 31);
        assert_eq!(days_in_month(2026, 4), 30);
    }

    #[test]
    fn weekday_monday_first() {
        // 1970-01-01 was Thursday (3)
        assert_eq!(day_of_week_mon0(1970, 1, 1), 3);
        // 2026-12-19 is Saturday (5)
        assert_eq!(day_of_week_mon0(2026, 12, 19), 5);
        // 2026-12-21 is Monday (0)
        assert_eq!(day_of_week_mon0(2026, 12, 21), 0);
        // 2026-12-20 is Sunday (6)
        assert_eq!(day_of_week_mon0(2026, 12, 20), 6);
    }

    #[test]
    fn month_rollover() {
        assert_eq!(shift_month(2026, 12, 1), (2027, 1));
        assert_eq!(shift_month(2026, 1, -1), (2025, 12));
        assert_eq!(shift_month(2026, 6, 0), (2026, 6));
        assert_eq!(shift_month(1, 1, -1), (1, 1));
        assert_eq!(shift_month(9999, 12, 1), (9999, 12));
    }

    #[test]
    fn grid_december_2026_6x7() {
        // 2026-12-01 is Tuesday (Mon=0 => offset 1)
        let grid = build_month_grid(2026, 12);
        assert_eq!(grid.len(), 42);
        assert_eq!(
            grid[0].date,
            Date {
                year: 2026,
                month: 11,
                day: 30
            }
        );
        assert!(!grid[0].in_month);
        assert_eq!(
            grid[1].date,
            Date {
                year: 2026,
                month: 12,
                day: 1
            }
        );
        assert!(grid[1].in_month);
        assert!(!grid[1].is_weekend);
        assert!(grid[5].is_weekend);
        assert!(grid[6].is_weekend);
        assert_eq!(
            grid[31].date,
            Date {
                year: 2026,
                month: 12,
                day: 31
            }
        );
        assert!(grid[31].in_month);
        assert_eq!(
            grid[32].date,
            Date {
                year: 2027,
                month: 1,
                day: 1
            }
        );
        assert!(!grid[32].in_month);
    }

    #[test]
    fn polish_formatting() {
        assert_eq!(format_month_title(2026, 12), "Grudzień 2026");
        assert_eq!(
            format_polish_date(Date {
                year: 2026,
                month: 12,
                day: 19
            }),
            "Sobota, 19 grudnia 2026"
        );
        assert_eq!(format_clock_hm(9, 5), "09:05");
        assert_eq!(format_clock_sec(7), ":07");
    }

    #[test]
    fn layout_and_hit_test() {
        let l = compute_layout(96);
        assert_eq!(l.win_w, WIN_W);
        assert!(l.win_h > 380 && l.win_h < 460);
        assert_eq!(
            hit_test(&l, l.today_btn.left + 2, l.today_btn.top + 2),
            HitTarget::TodayBtn
        );
        assert_eq!(
            hit_test(&l, l.prev_btn.left + 2, l.prev_btn.top + 2),
            HitTarget::PrevBtn
        );
        assert_eq!(
            hit_test(&l, l.next_btn.left + 2, l.next_btn.top + 2),
            HitTarget::NextBtn
        );
        assert_eq!(
            hit_test(&l, l.cells[0].left + 4, l.cells[0].top + 4),
            HitTarget::DayCell(0)
        );
        assert_eq!(
            hit_test(&l, l.cells[41].right - 4, l.cells[41].bottom - 4),
            HitTarget::DayCell(41)
        );
        assert_eq!(hit_test(&l, 0, 0), HitTarget::None);
    }

    #[test]
    fn accent_arg_parsing() {
        assert_eq!(
            parse_accent_from_args(["--accent=#112233"]),
            Rgb::new(0x11, 0x22, 0x33)
        );
        assert_eq!(
            parse_accent_from_args(["--accent", "445566"]),
            Rgb::new(0x44, 0x55, 0x66)
        );
        assert_eq!(parse_accent_from_args(["--bad"]), DEFAULT_ACCENT);
    }
}
