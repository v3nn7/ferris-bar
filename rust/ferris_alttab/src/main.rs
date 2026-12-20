#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(dead_code, non_snake_case, non_camel_case_types, clippy::upper_case_acronyms)]

//! Native dark Win32 Fluent 2 DWM-thumbnail Alt+Tab window switcher.
//! Zero external crates (`std` + Win32 FFI only).

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

// ---- Types & Handles --------------------------------------------------------

type HWND = *mut c_void;
type HINSTANCE = *mut c_void;
type HMODULE = *mut c_void;
type HDC = *mut c_void;
type HBITMAP = *mut c_void;
type HGDIOBJ = *mut c_void;
type HBRUSH = *mut c_void;
type HPEN = *mut c_void;
type HFONT = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HMENU = *mut c_void;
type HMONITOR = *mut c_void;
type HTHUMBNAIL = *mut c_void;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type BOOL = i32;
type UINT = u32;
type DWORD = u32;
type LONG = i32;
type WORD = u16;
type BYTE = u8;
type COLORREF = u32;
type ATOM = u16;
type HRESULT = i32;

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct RECT {
    left: LONG,
    top: LONG,
    right: LONG,
    bottom: LONG,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT {
    x: LONG,
    y: LONG,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SIZE {
    cx: LONG,
    cy: LONG,
}

#[repr(C)]
struct MONITORINFO {
    cbSize: DWORD,
    rcMonitor: RECT,
    rcWork: RECT,
    dwFlags: DWORD,
}

#[repr(C)]
struct DWM_THUMBNAIL_PROPERTIES {
    dwFlags: DWORD,
    rcDestination: RECT,
    rcSource: RECT,
    opacity: BYTE,
    fVisible: BOOL,
    fSourceClientAreaOnly: BOOL,
}

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: UINT,
    style: UINT,
    lpfnWndProc: Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>,
    cbClsExtra: i32,
    cbWndExtra: i32,
    hInstance: HINSTANCE,
    hIcon: HICON,
    hCursor: HCURSOR,
    hbrBackground: HBRUSH,
    lpszMenuName: *const u16,
    lpszClassName: *const u16,
    hIconSm: HICON,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: UINT,
    wParam: WPARAM,
    lParam: LPARAM,
    time: DWORD,
    pt: POINT,
}

#[repr(C)]
struct PAINTSTRUCT {
    hdc: HDC,
    fErase: BOOL,
    rcPaint: RECT,
    fRestore: BOOL,
    fIncUpdate: BOOL,
    rgbReserved: [BYTE; 32],
}

#[repr(C)]
struct TRACKMOUSEEVENT {
    cbSize: DWORD,
    dwFlags: DWORD,
    hwndTrack: HWND,
    dwHoverTime: DWORD,
}

// ---- Win32 Constants --------------------------------------------------------

const DWM_TNP_RECTDESTINATION: DWORD = 0x0000_0001;
const DWM_TNP_OPACITY: DWORD = 0x0000_0004;
const DWM_TNP_VISIBLE: DWORD = 0x0000_0008;
const DWM_TNP_SOURCECLIENTAREAONLY: DWORD = 0x0000_0010;

const DWMWA_CLOAKED: DWORD = 14;
const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
const DWMWA_BORDER_COLOR: DWORD = 34;
const DWMWCP_ROUND: DWORD = 2;

const WS_POPUP: DWORD = 0x8000_0000;
const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
const WS_EX_TOPMOST: DWORD = 0x0000_0008;
const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;
const WS_EX_APPWINDOW: DWORD = 0x0004_0000;
const WS_EX_NOACTIVATE: DWORD = 0x0800_0000;

const GWL_EXSTYLE: i32 = -20;
const GCL_HICON: i32 = -14;
const GCL_HICONSM: i32 = -34;
const GW_OWNER: UINT = 4;

const SW_SHOW: i32 = 5;
const SW_RESTORE: i32 = 9;
const MONITOR_DEFAULTTONEAREST: DWORD = 2;

const WM_DESTROY: UINT = 0x0002;
const WM_PAINT: UINT = 0x000F;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_ACTIVATE: UINT = 0x0006;
const WM_GETICON: UINT = 0x007F;
const WM_KEYDOWN: UINT = 0x0100;
const WM_KEYUP: UINT = 0x0101;
const WM_SYSKEYDOWN: UINT = 0x0104;
const WM_SYSKEYUP: UINT = 0x0105;
const WM_TIMER: UINT = 0x0113;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_MOUSEWHEEL: UINT = 0x020A;
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_SIZE: UINT = 0x0005;

const WA_INACTIVE: usize = 0;

const VK_TAB: usize = 0x09;
const VK_RETURN: usize = 0x0D;
const VK_SHIFT: i32 = 0x10;
const VK_MENU: i32 = 0x12;
const VK_ESCAPE: usize = 0x1B;
const VK_SPACE: usize = 0x20;
const VK_END: usize = 0x23;
const VK_HOME: usize = 0x24;
const VK_LEFT: usize = 0x25;
const VK_UP: usize = 0x26;
const VK_RIGHT: usize = 0x27;
const VK_DOWN: usize = 0x28;

const ICON_SMALL: WPARAM = 0;
const ICON_BIG: WPARAM = 1;
const ICON_SMALL2: WPARAM = 2;
const SMTO_ABORTIFHUNG: UINT = 0x0002;
const DI_NORMAL: UINT = 0x0003;

const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;
const IDC_ARROW: *const u16 = 32512 as *const u16;
const IDC_HAND: *const u16 = 32649 as *const u16;

const TRANSPARENT_BK: i32 = 1;
const DT_LEFT: UINT = 0x0000;
const DT_CENTER: UINT = 0x0001;
const DT_RIGHT: UINT = 0x0002;
const DT_VCENTER: UINT = 0x0004;
const DT_SINGLELINE: UINT = 0x0020;
const DT_NOPREFIX: UINT = 0x0800;
const DT_END_ELLIPSIS: UINT = 0x8000;

const FW_NORMAL: i32 = 400;
const FW_MEDIUM: i32 = 500;
const FW_SEMIBOLD: i32 = 600;
const DEFAULT_CHARSET: DWORD = 1;
const OUT_DEFAULT_PRECIS: DWORD = 0;
const CLIP_DEFAULT_PRECIS: DWORD = 0;
const CLEARTYPE_QUALITY: DWORD = 5;
const DEFAULT_PITCH: DWORD = 0;
const PS_SOLID: i32 = 0;
const NULL_BRUSH: i32 = 5;
const NULL_PEN: i32 = 8;

const TME_LEAVE: DWORD = 0x0000_0002;
const TIMER_ALT_CHECK: usize = 1;
const ALT_CHECK_INTERVAL_MS: UINT = 30;
const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

// ---- Palette (Fluent 2 Dark + Rust accent) ----------------------------------

const CLR_BG: COLORREF = rgb(0x1A, 0x1D, 0x21);
const CLR_OUTER_BORDER: COLORREF = rgb(0x33, 0x38, 0x3E);
const CLR_ACCENT: COLORREF = rgb(0xE0, 0x5A, 0x2B);
const CLR_TILE: COLORREF = rgb(0x22, 0x26, 0x2C);
const CLR_TILE_HOVER: COLORREF = rgb(0x28, 0x2D, 0x35);
const CLR_TILE_SELECTED: COLORREF = rgb(0x2A, 0x2F, 0x37);
const CLR_TILE_BORDER: COLORREF = rgb(0x2F, 0x35, 0x3D);
const CLR_THUMB_BG: COLORREF = rgb(0x13, 0x16, 0x1A);
const CLR_THUMB_BORDER: COLORREF = rgb(0x2A, 0x2F, 0x36);
const CLR_DIVIDER: COLORREF = rgb(0x2B, 0x30, 0x38);
const CLR_PILL_BG: COLORREF = rgb(0x25, 0x2A, 0x31);
const CLR_TEXT: COLORREF = rgb(0xF0, 0xF2, 0xF5);
const CLR_MUTED: COLORREF = rgb(0x9A, 0xA3, 0xAE);
const CLR_HINT: COLORREF = rgb(0x7E, 0x87, 0x93);
const CLR_BADGE_BG: COLORREF = rgb(0x2C, 0x32, 0x3B);

// ---- Layout Constants (DIPs) ------------------------------------------------

const DEFAULT_CARD_W: f64 = 236.0;
const DEFAULT_THUMB_H: f64 = 138.0;
const MIN_CARD_W: f64 = 164.0;
const MIN_THUMB_H: f64 = 96.0;
const CARD_FOOTER_H: f64 = 28.0;
const CARD_PAD: f64 = 8.0;
const CARD_GAP: f64 = 12.0;
const OUTER_PAD: f64 = 18.0;
const TITLE_BAR_H: f64 = 36.0;
const FOOTER_BAR_H: f64 = 28.0;
const MAX_COLS_CAP: usize = 6;
const THUMB_INNER_PAD: f64 = 2.0;
const SCROLL_BAR_PAD: f64 = 12.0;

// ---- Win32 FFI --------------------------------------------------------------

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: *const u16) -> HMODULE;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
    fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: DWORD,
        x: i32,
        y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *mut c_void,
    ) -> HWND;
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn DefWindowProcW(hWnd: HWND, msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    fn UpdateWindow(hWnd: HWND) -> BOOL;
    fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    fn BringWindowToTop(hWnd: HWND) -> BOOL;
    fn SetFocus(hWnd: HWND) -> HWND;
    fn PostQuitMessage(nExitCode: i32);
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn GetDC(hWnd: HWND) -> HDC;
    fn ReleaseDC(hWnd: HWND, hDC: HDC) -> i32;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    fn SetTimer(
        hWnd: HWND,
        nIDEvent: usize,
        uElapse: UINT,
        lpTimerFunc: Option<unsafe extern "system" fn(HWND, UINT, usize, DWORD)>,
    ) -> usize;
    fn KillTimer(hWnd: HWND, uIDEvent: usize) -> BOOL;
    fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    fn GetKeyState(nVirtKey: i32) -> i16;
    fn GetAsyncKeyState(vKey: i32) -> i16;
    fn EnumWindows(
        lpEnumFunc: Option<unsafe extern "system" fn(HWND, LPARAM) -> BOOL>,
        lParam: LPARAM,
    ) -> BOOL;
    fn IsWindow(hWnd: HWND) -> BOOL;
    fn IsWindowVisible(hWnd: HWND) -> BOOL;
    fn IsIconic(hWnd: HWND) -> BOOL;
    fn GetWindow(hWnd: HWND, uCmd: UINT) -> HWND;
    fn GetWindowLongPtrW(hWnd: HWND, nIndex: i32) -> isize;
    fn SetWindowLongPtrW(hWnd: HWND, nIndex: i32, dwNewLong: isize) -> isize;
    fn GetClassLongPtrW(hWnd: HWND, nIndex: i32) -> usize;
    fn GetWindowTextW(hWnd: HWND, lpString: *mut u16, nMaxCount: i32) -> i32;
    fn GetWindowTextLengthW(hWnd: HWND) -> i32;
    fn GetClassNameW(hWnd: HWND, lpClassName: *mut u16, nMaxCount: i32) -> i32;
    fn SendMessageTimeoutW(
        hWnd: HWND,
        msg: UINT,
        wParam: WPARAM,
        lParam: LPARAM,
        fuFlags: UINT,
        uTimeout: UINT,
        lpdwResult: *mut usize,
    ) -> LRESULT;
    fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    fn MonitorFromPoint(pt: POINT, dwFlags: DWORD) -> HMONITOR;
    fn GetMonitorInfoW(hMonitor: HMONITOR, lpmi: *mut MONITORINFO) -> BOOL;
    fn GetDpiForWindow(hWnd: HWND) -> UINT;
    fn SetProcessDpiAwarenessContext(value: isize) -> BOOL;
    fn SetWindowPos(
        hWnd: HWND,
        hWndInsertAfter: HWND,
        X: i32,
        Y: i32,
        cx: i32,
        cy: i32,
        uFlags: UINT,
    ) -> BOOL;
    fn DrawIconEx(
        hdc: HDC,
        xLeft: i32,
        yTop: i32,
        hIcon: HICON,
        cxWidth: i32,
        cyWidth: i32,
        istepIfAniCur: UINT,
        hbrFlickerFreeDraw: HBRUSH,
        diFlags: UINT,
    ) -> BOOL;
    fn DrawTextW(
        hdc: HDC,
        lpchText: *const u16,
        cchText: i32,
        lprc: *mut RECT,
        format: UINT,
    ) -> i32;
    fn FillRect(hDC: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn BitBlt(
        hdc: HDC,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdcSrc: HDC,
        x1: i32,
        y1: i32,
        rop: DWORD,
    ) -> BOOL;
    fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    fn CreatePen(iStyle: i32, cWidth: i32, color: COLORREF) -> HPEN;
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
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    fn CreateFontW(
        cHeight: i32,
        cWidth: i32,
        cEscapement: i32,
        cOrientation: i32,
        cWeight: i32,
        bItalic: DWORD,
        bUnderline: DWORD,
        bStrikeOut: DWORD,
        iCharSet: DWORD,
        iOutPrecision: DWORD,
        iClipPrecision: DWORD,
        iQuality: DWORD,
        iPitchAndFamily: DWORD,
        pszFaceName: *const u16,
    ) -> HFONT;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmRegisterThumbnail(
        hwndDestination: HWND,
        hwndSource: HWND,
        phThumbnailId: *mut HTHUMBNAIL,
    ) -> HRESULT;
    fn DwmUnregisterThumbnail(hThumbnailId: HTHUMBNAIL) -> HRESULT;
    fn DwmUpdateThumbnailProperties(
        hThumbnailId: HTHUMBNAIL,
        ptnProperties: *const DWM_THUMBNAIL_PROPERTIES,
    ) -> HRESULT;
    fn DwmQueryThumbnailSourceSize(hThumbnailId: HTHUMBNAIL, pSize: *mut SIZE) -> HRESULT;
    fn DwmGetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: *mut c_void,
        cbAttribute: DWORD,
    ) -> HRESULT;
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: *const c_void,
        cbAttribute: DWORD,
    ) -> HRESULT;
}

const SRCCOPY: DWORD = 0x00CC_0020;

// ---- Helpers ----------------------------------------------------------------

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

// ---- Pure Geometry & Filtering Logic (unit-tested) --------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
struct RectF {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl RectF {
    const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }
    fn right(self) -> f64 {
        self.x + self.w
    }
    fn bottom(self) -> f64 {
        self.y + self.h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct WindowMeta {
    hwnd: isize,
    title: String,
    class_name: String,
    is_visible: bool,
    is_cloaked: bool,
    ex_style: u32,
    has_owner: bool,
}

fn is_alt_tab_eligible(win: &WindowMeta, self_hwnd: isize) -> bool {
    if win.hwnd == 0 || win.hwnd == self_hwnd {
        return false;
    }
    if !win.is_visible || win.is_cloaked {
        return false;
    }
    let is_app_window = (win.ex_style & WS_EX_APPWINDOW) != 0;
    let is_tool_window = (win.ex_style & WS_EX_TOOLWINDOW) != 0;
    let is_no_activate = (win.ex_style & WS_EX_NOACTIVATE) != 0;
    if (is_tool_window || is_no_activate) && !is_app_window {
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
    true
}

fn monogram_letter(title: &str) -> char {
    title
        .trim()
        .chars()
        .next()
        .and_then(|c| c.to_uppercase().next())
        .unwrap_or('?')
}

fn format_header_title(title: &str, is_minimized: bool) -> String {
    let clean = title.trim();
    let display = if clean.is_empty() { "Window" } else { clean };
    if is_minimized {
        format!("{display}  (Minimized)")
    } else {
        display.to_string()
    }
}

fn format_count_badge(selected_index: usize, count: usize) -> String {
    format!("{} / {}", selected_index + 1, count)
}

fn compute_columns(count: usize, work_w_dip: f64, card_w: f64) -> usize {
    let max_by_width =
        ((work_w_dip * 0.88 - OUTER_PAD * 2.0 + CARD_GAP) / (card_w + CARD_GAP)).floor() as isize;
    let max_cols = MAX_COLS_CAP.min(max_by_width.max(1) as usize);
    if count <= max_cols {
        count.max(1)
    } else {
        max_cols
    }
}

fn arrange_grid_cells(
    count: usize,
    cols: usize,
    cell_w: f64,
    cell_h: f64,
    gap: f64,
    grid_w: f64,
) -> Vec<RectF> {
    if count == 0 {
        return Vec::new();
    }
    let cols = cols.max(1);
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
        let row_start_x = ((grid_w - row_width) * 0.5).max(0.0);
        let x = row_start_x + col as f64 * (cell_w + gap);
        let y = row as f64 * (cell_h + gap);
        cells.push(RectF::new(x, y, cell_w, cell_h));
    }
    cells
}

#[derive(Debug, Clone)]
struct GridLayout {
    cols: usize,
    rows: usize,
    card_w: f64,
    thumb_h: f64,
    card_total_h: f64,
    grid_w: f64,
    grid_full_h: f64,
    view_h: f64,
    needs_scroll: bool,
    scroll_pad: f64,
    win_w_dip: f64,
    win_h_dip: f64,
    cells: Vec<RectF>,
}

fn compute_layout(count: usize, work_w_dip: f64, work_h_dip: f64) -> GridLayout {
    let work_w = work_w_dip.max(480.0);
    let work_h = work_h_dip.max(320.0);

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
    let mut needs_scroll = grid_full_h > max_grid_h;
    let mut view_h = if needs_scroll { max_grid_h } else { grid_full_h };
    let scroll_pad = if needs_scroll { SCROLL_BAR_PAD } else { 0.0 };

    let mut win_w_dip = grid_w + scroll_pad + OUTER_PAD * 2.0;
    let mut win_h_dip = view_h + TITLE_BAR_H + FOOTER_BAR_H + OUTER_PAD * 2.0;

    if win_w_dip > work_w * 0.94 || win_h_dip > work_h * 0.90 {
        win_w_dip = win_w_dip.min(work_w * 0.94);
        win_h_dip = win_h_dip.min(work_h * 0.90);
        view_h = (win_h_dip - TITLE_BAR_H - FOOTER_BAR_H - OUTER_PAD * 2.0).max(140.0);
        needs_scroll = true;
    }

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
        win_w_dip,
        win_h_dip,
        cells,
    }
}

fn fit_thumbnail_rect(
    host_px: RECT,
    clip_px: Option<RECT>,
    src_w: i32,
    src_h: i32,
    pad_px: i32,
) -> Option<RECT> {
    if src_w <= 0 || src_h <= 0 {
        return None;
    }
    let hw = host_px.right - host_px.left;
    let hh = host_px.bottom - host_px.top;
    if hw <= 2 || hh <= 2 {
        return None;
    }
    if let Some(clip) = clip_px {
        if host_px.bottom < clip.top + 1 || host_px.top > clip.bottom - 1 {
            return None;
        }
    }
    let box_x = (host_px.left + pad_px) as f64;
    let box_y = (host_px.top + pad_px) as f64;
    let box_w = ((hw - pad_px * 2) as f64).max(1.0);
    let box_h = ((hh - pad_px * 2) as f64).max(1.0);

    let scale = (box_w / src_w as f64).min(box_h / src_h as f64);
    let dest_w = (src_w as f64 * scale).round().max(1.0) as i32;
    let dest_h = (src_h as f64 * scale).round().max(1.0) as i32;
    let dest_x = (box_x + (box_w - dest_w as f64) * 0.5).round() as i32;
    let dest_y = (box_y + (box_h - dest_h as f64) * 0.5).round() as i32;

    Some(RECT {
        left: dest_x,
        top: dest_y,
        right: dest_x + dest_w,
        bottom: dest_y + dest_h,
    })
}

fn cycle_index(current: usize, count: usize, delta: isize) -> usize {
    if count == 0 {
        return 0;
    }
    let c = count as isize;
    ((current as isize + delta).rem_euclid(c)) as usize
}

fn move_index_vertical(current: usize, count: usize, cols: usize, down: bool) -> usize {
    if count == 0 || cols == 0 {
        return 0;
    }
    if down {
        let next = current + cols;
        if next < count {
            next
        } else {
            current % cols
        }
    } else if current >= cols {
        current - cols
    } else {
        let col = current % cols;
        let last_row = (count - 1) / cols;
        let candidate = last_row * cols + col;
        if candidate < count {
            candidate
        } else {
            candidate.saturating_sub(cols)
        }
    }
}

// ---- App State --------------------------------------------------------------

struct Card {
    target_hwnd: HWND,
    title: String,
    is_minimized: bool,
    icon: HICON, // borrowed from target window; do NOT DestroyIcon
    thumb: HTHUMBNAIL,
    thumb_valid: bool,
}

struct AppState {
    hwnd: HWND,
    cards: Vec<Card>,
    layout: GridLayout,
    selected: usize,
    hovered: Option<usize>,
    scroll_y: f64,
    dpi_scale: f64,
    alt_held_on_start: bool,
    tracking_mouse: bool,
    closing: bool,

    // Cached backbuffer (rebuilt only on resize, freed on WM_DESTROY)
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    mem_old_bmp: HGDIOBJ,
    buf_w: i32,
    buf_h: i32,

    // Cached GDI resources
    br_bg: HBRUSH,
    br_tile: HBRUSH,
    br_tile_hover: HBRUSH,
    br_tile_sel: HBRUSH,
    br_thumb: HBRUSH,
    br_pill: HBRUSH,
    br_badge: HBRUSH,
    br_divider: HBRUSH,
    pen_outer: HPEN,
    pen_tile: HPEN,
    pen_sel: HPEN,
    pen_thumb: HPEN,
    font_title: HFONT,
    font_card: HFONT,
    font_count: HFONT,
    font_hint: HFONT,
    font_mono: HFONT,
}

impl AppState {
    fn new(dpi_scale: f64, layout: GridLayout, cards: Vec<Card>, alt_held: bool) -> Self {
        let selected = if cards.len() >= 2 { 1 } else { 0 };
        unsafe {
            let font_name = to_wide("Segoe UI");
            let px = |dip: f64| -((dip * dpi_scale).round().max(1.0) as i32);
            let mk_font = |dip: f64, weight: i32| {
                CreateFontW(
                    px(dip),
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
                    font_name.as_ptr(),
                )
            };
            let pen_w = (2.0 * dpi_scale).round().max(2.0) as i32;
            Self {
                hwnd: null_mut(),
                cards,
                layout,
                selected,
                hovered: None,
                scroll_y: 0.0,
                dpi_scale,
                alt_held_on_start: alt_held,
                tracking_mouse: false,
                closing: false,
                mem_dc: null_mut(),
                mem_bmp: null_mut(),
                mem_old_bmp: null_mut(),
                buf_w: 0,
                buf_h: 0,
                br_bg: CreateSolidBrush(CLR_BG),
                br_tile: CreateSolidBrush(CLR_TILE),
                br_tile_hover: CreateSolidBrush(CLR_TILE_HOVER),
                br_tile_sel: CreateSolidBrush(CLR_TILE_SELECTED),
                br_thumb: CreateSolidBrush(CLR_THUMB_BG),
                br_pill: CreateSolidBrush(CLR_PILL_BG),
                br_badge: CreateSolidBrush(CLR_BADGE_BG),
                br_divider: CreateSolidBrush(CLR_DIVIDER),
                pen_outer: CreatePen(PS_SOLID, 1, CLR_OUTER_BORDER),
                pen_tile: CreatePen(PS_SOLID, 1, CLR_TILE_BORDER),
                pen_sel: CreatePen(PS_SOLID, pen_w, CLR_ACCENT),
                pen_thumb: CreatePen(PS_SOLID, 1, CLR_THUMB_BORDER),
                font_title: mk_font(13.5, FW_SEMIBOLD),
                font_card: mk_font(11.5, FW_MEDIUM),
                font_count: mk_font(11.0, FW_SEMIBOLD),
                font_hint: mk_font(10.5, FW_NORMAL),
                font_mono: mk_font(28.0, FW_SEMIBOLD),
            }
        }
    }

    fn ensure_backbuffer(&mut self, hdc: HDC, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        if !self.mem_dc.is_null() && self.buf_w == w && self.buf_h == h {
            return;
        }
        self.free_backbuffer();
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
            let old = SelectObject(mem_dc, mem_bmp as HGDIOBJ);
            self.mem_dc = mem_dc;
            self.mem_bmp = mem_bmp;
            self.mem_old_bmp = old;
            self.buf_w = w;
            self.buf_h = h;
        }
    }

    fn free_backbuffer(&mut self) {
        unsafe {
            if !self.mem_dc.is_null() {
                if !self.mem_old_bmp.is_null() {
                    SelectObject(self.mem_dc, self.mem_old_bmp);
                    self.mem_old_bmp = null_mut();
                }
                if !self.mem_bmp.is_null() {
                    DeleteObject(self.mem_bmp as HGDIOBJ);
                    self.mem_bmp = null_mut();
                }
                DeleteDC(self.mem_dc);
                self.mem_dc = null_mut();
            }
            self.buf_w = 0;
            self.buf_h = 0;
        }
    }

    fn unregister_all_thumbnails(&mut self) {
        unsafe {
            for card in &mut self.cards {
                if !card.thumb.is_null() {
                    DwmUnregisterThumbnail(card.thumb);
                    card.thumb = null_mut();
                    card.thumb_valid = false;
                }
            }
        }
    }

    fn register_thumbnails(&mut self) {
        if self.hwnd.is_null() {
            return;
        }
        unsafe {
            for card in &mut self.cards {
                if !card.thumb.is_null() {
                    DwmUnregisterThumbnail(card.thumb);
                    card.thumb = null_mut();
                }
                let mut thumb: HTHUMBNAIL = null_mut();
                let hr = DwmRegisterThumbnail(self.hwnd, card.target_hwnd, &mut thumb);
                if hr >= 0 && !thumb.is_null() {
                    card.thumb = thumb;
                    card.thumb_valid = true;
                } else {
                    card.thumb_valid = false;
                }
            }
        }
        self.update_thumbnail_rects();
    }

    fn grid_origin_dip(&self) -> (f64, f64) {
        (OUTER_PAD, OUTER_PAD + TITLE_BAR_H)
    }

    fn card_rect_px(&self, idx: usize) -> RECT {
        let cell = self.layout.cells[idx];
        let (gx, gy) = self.grid_origin_dip();
        let s = self.dpi_scale;
        let left = ((gx + cell.x) * s).round() as i32;
        let top = ((gy + cell.y - self.scroll_y) * s).round() as i32;
        let right = ((gx + cell.x + cell.w) * s).round() as i32;
        let bottom = ((gy + cell.y + cell.h - self.scroll_y) * s).round() as i32;
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    fn thumb_host_px(&self, idx: usize) -> RECT {
        let cell = self.layout.cells[idx];
        let (gx, gy) = self.grid_origin_dip();
        let s = self.dpi_scale;
        let left = ((gx + cell.x + CARD_PAD) * s).round() as i32;
        let top = ((gy + cell.y + CARD_PAD - self.scroll_y) * s).round() as i32;
        let right = ((gx + cell.x + cell.w - CARD_PAD) * s).round() as i32;
        let bottom = ((gy + cell.y + cell.h - CARD_PAD - CARD_FOOTER_H - self.scroll_y) * s).round()
            as i32;
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    fn viewport_clip_px(&self) -> RECT {
        let (gx, gy) = self.grid_origin_dip();
        let s = self.dpi_scale;
        RECT {
            left: (gx * s).round() as i32,
            top: (gy * s).round() as i32,
            right: ((gx + self.layout.grid_w) * s).round() as i32,
            bottom: ((gy + self.layout.view_h) * s).round() as i32,
        }
    }

    fn update_thumbnail_rects(&mut self) {
        let clip = self.viewport_clip_px();
        let pad_px = (THUMB_INNER_PAD * self.dpi_scale).round().max(1.0) as i32;
        for i in 0..self.cards.len() {
            let host = self.thumb_host_px(i);
            let card = &mut self.cards[i];
            if card.thumb.is_null() {
                continue;
            }
            unsafe {
                let mut src_size = SIZE::default();
                let hr = DwmQueryThumbnailSourceSize(card.thumb, &mut src_size);
                if hr < 0 {
                    card.thumb_valid = false;
                    let props = DWM_THUMBNAIL_PROPERTIES {
                        dwFlags: DWM_TNP_VISIBLE,
                        rcDestination: RECT::default(),
                        rcSource: RECT::default(),
                        opacity: 0,
                        fVisible: 0,
                        fSourceClientAreaOnly: 0,
                    };
                    DwmUpdateThumbnailProperties(card.thumb, &props);
                    continue;
                }
                if let Some(dest) =
                    fit_thumbnail_rect(host, Some(clip), src_size.cx, src_size.cy, pad_px)
                {
                    card.thumb_valid = true;
                    let props = DWM_THUMBNAIL_PROPERTIES {
                        dwFlags: DWM_TNP_RECTDESTINATION
                            | DWM_TNP_VISIBLE
                            | DWM_TNP_OPACITY
                            | DWM_TNP_SOURCECLIENTAREAONLY,
                        rcDestination: dest,
                        rcSource: RECT::default(),
                        opacity: 255,
                        fVisible: 1,
                        fSourceClientAreaOnly: 0,
                    };
                    DwmUpdateThumbnailProperties(card.thumb, &props);
                } else {
                    card.thumb_valid = src_size.cx > 0 && src_size.cy > 0;
                    let props = DWM_THUMBNAIL_PROPERTIES {
                        dwFlags: DWM_TNP_VISIBLE,
                        rcDestination: RECT::default(),
                        rcSource: RECT::default(),
                        opacity: 0,
                        fVisible: 0,
                        fSourceClientAreaOnly: 0,
                    };
                    DwmUpdateThumbnailProperties(card.thumb, &props);
                }
            }
        }
    }

    fn ensure_selected_visible(&mut self) {
        if !self.layout.needs_scroll || self.selected >= self.layout.cells.len() {
            return;
        }
        let cell = self.layout.cells[self.selected];
        let max_scroll = (self.layout.grid_full_h - self.layout.view_h).max(0.0);
        if cell.y < self.scroll_y {
            self.scroll_y = cell.y.max(0.0);
        } else if cell.bottom() > self.scroll_y + self.layout.view_h {
            self.scroll_y = (cell.bottom() - self.layout.view_h).clamp(0.0, max_scroll);
        }
    }

    fn hit_test_card(&self, x_px: i32, y_px: i32) -> Option<usize> {
        let clip = self.viewport_clip_px();
        if y_px < clip.top || y_px > clip.bottom {
            return None;
        }
        for i in 0..self.cards.len() {
            let r = self.card_rect_px(i);
            if x_px >= r.left && x_px <= r.right && y_px >= r.top && y_px <= r.bottom {
                return Some(i);
            }
        }
        None
    }

    fn set_selected(&mut self, idx: usize) {
        if self.cards.is_empty() {
            return;
        }
        let next = idx.min(self.cards.len() - 1);
        if next != self.selected {
            self.selected = next;
            self.ensure_selected_visible();
            self.update_thumbnail_rects();
            unsafe {
                InvalidateRect(self.hwnd, null(), 0);
            }
        }
    }

    fn scroll_by(&mut self, delta_dip: f64) {
        if !self.layout.needs_scroll {
            return;
        }
        let max_scroll = (self.layout.grid_full_h - self.layout.view_h).max(0.0);
        let next = (self.scroll_y + delta_dip).clamp(0.0, max_scroll);
        if (next - self.scroll_y).abs() > 0.5 {
            self.scroll_y = next;
            self.update_thumbnail_rects();
            unsafe {
                InvalidateRect(self.hwnd, null(), 0);
            }
        }
    }

    fn commit(&mut self, idx: usize) {
        if self.closing || idx >= self.cards.len() {
            return;
        }
        self.closing = true;
        let target = self.cards[idx].target_hwnd;
        self.unregister_all_thumbnails();
        unsafe {
            KillTimer(self.hwnd, TIMER_ALT_CHECK);
            DestroyWindow(self.hwnd);
            if !target.is_null() && IsWindow(target) != 0 {
                if IsIconic(target) != 0 {
                    ShowWindow(target, SW_RESTORE);
                }
                BringWindowToTop(target);
                SetForegroundWindow(target);
            }
        }
    }

    fn cancel(&mut self) {
        if self.closing {
            return;
        }
        self.closing = true;
        self.unregister_all_thumbnails();
        unsafe {
            KillTimer(self.hwnd, TIMER_ALT_CHECK);
            DestroyWindow(self.hwnd);
        }
    }

    fn free_gdi(&mut self) {
        self.unregister_all_thumbnails();
        self.free_backbuffer();
        unsafe {
            for obj in [
                self.br_bg as HGDIOBJ,
                self.br_tile as HGDIOBJ,
                self.br_tile_hover as HGDIOBJ,
                self.br_tile_sel as HGDIOBJ,
                self.br_thumb as HGDIOBJ,
                self.br_pill as HGDIOBJ,
                self.br_badge as HGDIOBJ,
                self.br_divider as HGDIOBJ,
                self.pen_outer as HGDIOBJ,
                self.pen_tile as HGDIOBJ,
                self.pen_sel as HGDIOBJ,
                self.pen_thumb as HGDIOBJ,
                self.font_title as HGDIOBJ,
                self.font_card as HGDIOBJ,
                self.font_count as HGDIOBJ,
                self.font_hint as HGDIOBJ,
                self.font_mono as HGDIOBJ,
            ] {
                if !obj.is_null() {
                    DeleteObject(obj);
                }
            }
        }
    }

    fn paint(&mut self, hdc: HDC, cw: i32, ch: i32) {
        self.ensure_backbuffer(hdc, cw, ch);
        let dc = if !self.mem_dc.is_null() {
            self.mem_dc
        } else {
            hdc
        };

        let s = self.dpi_scale;
        let sc = |dip: f64| (dip * s).round() as i32;

        unsafe {
            SetBkMode(dc, TRANSPARENT_BK);

            // Background fill + outer rounded border
            let full = RECT {
                left: 0,
                top: 0,
                right: cw,
                bottom: ch,
            };
            FillRect(dc, &full, self.br_bg);
            let old_br = SelectObject(dc, GetStockObject(NULL_BRUSH));
            let old_pen = SelectObject(dc, self.pen_outer as HGDIOBJ);
            RoundRect(dc, 0, 0, cw, ch, sc(12.0), sc(12.0));
            SelectObject(dc, old_br);
            SelectObject(dc, old_pen);

            // Header bar: active window title + count pill
            let hdr_l = sc(OUTER_PAD);
            let hdr_t = sc(OUTER_PAD);
            let hdr_b = sc(OUTER_PAD + TITLE_BAR_H - 8.0);
            let pill_w = sc(58.0);
            let pill_h = sc(24.0);
            let pill_r = cw - sc(OUTER_PAD);
            let pill_l = pill_r - pill_w;
            let pill_t = hdr_t + ((hdr_b - hdr_t) - pill_h) / 2;

            if let Some(card) = self.cards.get(self.selected) {
                let title_text = to_wide(&format_header_title(&card.title, card.is_minimized));
                let mut tr = RECT {
                    left: hdr_l + sc(2.0),
                    top: hdr_t,
                    right: pill_l - sc(12.0),
                    bottom: hdr_b,
                };
                SelectObject(dc, self.font_title as HGDIOBJ);
                SetTextColor(dc, CLR_TEXT);
                DrawTextW(
                    dc,
                    title_text.as_ptr(),
                    -1,
                    &mut tr,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                );
            }

            // Count badge pill
            let old_br = SelectObject(dc, self.br_pill as HGDIOBJ);
            let old_pen = SelectObject(dc, self.pen_tile as HGDIOBJ);
            RoundRect(dc, pill_l, pill_t, pill_r, pill_t + pill_h, sc(8.0), sc(8.0));
            SelectObject(dc, old_br);
            SelectObject(dc, old_pen);

            let badge = to_wide(&format_count_badge(self.selected, self.cards.len()));
            let mut br_rc = RECT {
                left: pill_l,
                top: pill_t,
                right: pill_r,
                bottom: pill_t + pill_h,
            };
            SelectObject(dc, self.font_count as HGDIOBJ);
            SetTextColor(dc, CLR_MUTED);
            DrawTextW(
                dc,
                badge.as_ptr(),
                -1,
                &mut br_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            // Header divider
            let div_y = sc(OUTER_PAD + TITLE_BAR_H - 5.0);
            let div_rc = RECT {
                left: hdr_l,
                top: div_y,
                right: cw - sc(OUTER_PAD),
                bottom: div_y + 1,
            };
            FillRect(dc, &div_rc, self.br_divider);

            // Cards (clipped to grid viewport vertically)
            let clip = self.viewport_clip_px();
            let rad_card = sc(8.0);
            let rad_thumb = sc(5.0);
            let icon_sz = sc(16.0);

            for i in 0..self.cards.len() {
                let cr = self.card_rect_px(i);
                if cr.bottom < clip.top || cr.top > clip.bottom {
                    continue;
                }
                let is_sel = i == self.selected;
                let is_hov = self.hovered == Some(i) && !is_sel;

                let card_br = if is_sel {
                    self.br_tile_sel
                } else if is_hov {
                    self.br_tile_hover
                } else {
                    self.br_tile
                };
                let card_pen = if is_sel { self.pen_sel } else { self.pen_tile };

                let old_br = SelectObject(dc, card_br as HGDIOBJ);
                let old_pen = SelectObject(dc, card_pen as HGDIOBJ);
                RoundRect(dc, cr.left, cr.top, cr.right, cr.bottom, rad_card, rad_card);
                SelectObject(dc, old_br);
                SelectObject(dc, old_pen);

                // Thumbnail host well
                let th = self.thumb_host_px(i);
                let old_br = SelectObject(dc, self.br_thumb as HGDIOBJ);
                let old_pen = SelectObject(dc, self.pen_thumb as HGDIOBJ);
                RoundRect(dc, th.left, th.top, th.right, th.bottom, rad_thumb, rad_thumb);
                SelectObject(dc, old_br);
                SelectObject(dc, old_pen);

                // Fallback monogram badge when DWM thumbnail isn't available
                let card = &self.cards[i];
                if !card.thumb_valid {
                    let badge_sz = sc(52.0);
                    let cx = (th.left + th.right) / 2;
                    let cy = (th.top + th.bottom) / 2;
                    let old_br = SelectObject(dc, self.br_badge as HGDIOBJ);
                    let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
                    RoundRect(
                        dc,
                        cx - badge_sz / 2,
                        cy - badge_sz / 2,
                        cx + badge_sz / 2,
                        cy + badge_sz / 2,
                        sc(12.0),
                        sc(12.0),
                    );
                    SelectObject(dc, old_br);
                    SelectObject(dc, old_pen);
                    if !card.icon.is_null() {
                        let big = sc(32.0);
                        DrawIconEx(
                            dc,
                            cx - big / 2,
                            cy - big / 2,
                            card.icon,
                            big,
                            big,
                            0,
                            null_mut(),
                            DI_NORMAL,
                        );
                    } else {
                        let ch_str = monogram_letter(&card.title).to_string();
                        let ch_w = to_wide(&ch_str);
                        let mut mr = RECT {
                            left: cx - badge_sz / 2,
                            top: cy - badge_sz / 2,
                            right: cx + badge_sz / 2,
                            bottom: cy + badge_sz / 2,
                        };
                        SelectObject(dc, self.font_mono as HGDIOBJ);
                        SetTextColor(dc, CLR_ACCENT);
                        DrawTextW(
                            dc,
                            ch_w.as_ptr(),
                            -1,
                            &mut mr,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                        );
                    }
                }

                // Footer row: icon + title
                let foot_t = th.bottom + sc(4.0);
                let foot_b = cr.bottom - sc(4.0);
                let mut text_left = cr.left + sc(CARD_PAD);

                if !card.icon.is_null() {
                    let iy = foot_t + ((foot_b - foot_t) - icon_sz) / 2;
                    DrawIconEx(
                        dc,
                        text_left,
                        iy,
                        card.icon,
                        icon_sz,
                        icon_sz,
                        0,
                        null_mut(),
                        DI_NORMAL,
                    );
                    text_left += icon_sz + sc(6.0);
                } else {
                    // Small monogram chip
                    let chip = sc(16.0);
                    let iy = foot_t + ((foot_b - foot_t) - chip) / 2;
                    let old_br = SelectObject(dc, self.br_badge as HGDIOBJ);
                    let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
                    RoundRect(dc, text_left, iy, text_left + chip, iy + chip, sc(4.0), sc(4.0));
                    SelectObject(dc, old_br);
                    SelectObject(dc, old_pen);
                    text_left += chip + sc(6.0);
                }

                let mut card_tr = RECT {
                    left: text_left,
                    top: foot_t,
                    right: cr.right - sc(CARD_PAD),
                    bottom: foot_b,
                };
                SelectObject(dc, self.font_card as HGDIOBJ);
                SetTextColor(dc, if is_sel { CLR_TEXT } else { CLR_MUTED });
                let title_w = to_wide(&card.title);
                DrawTextW(
                    dc,
                    title_w.as_ptr(),
                    -1,
                    &mut card_tr,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                );
            }

            // Minimal scrollbar indicator when scrolled
            if self.layout.needs_scroll && self.layout.grid_full_h > self.layout.view_h {
                let track_l = clip.right + sc(4.0);
                let track_r = track_l + sc(4.0);
                let track_h = (clip.bottom - clip.top) as f64;
                let ratio = self.layout.view_h / self.layout.grid_full_h;
                let thumb_h = (track_h * ratio).max(sc(24.0) as f64);
                let max_scroll = self.layout.grid_full_h - self.layout.view_h;
                let thumb_y = clip.top as f64
                    + (self.scroll_y / max_scroll) * (track_h - thumb_h);
                let old_br = SelectObject(dc, self.br_pill as HGDIOBJ);
                let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
                RoundRect(
                    dc,
                    track_l,
                    thumb_y.round() as i32,
                    track_r,
                    (thumb_y + thumb_h).round() as i32,
                    sc(2.0),
                    sc(2.0),
                );
                SelectObject(dc, old_br);
                SelectObject(dc, old_pen);
            }

            // Footer hint bar
            let fdiv_y = ch - sc(OUTER_PAD + FOOTER_BAR_H - 4.0);
            let fdiv_rc = RECT {
                left: hdr_l,
                top: fdiv_y,
                right: cw - sc(OUTER_PAD),
                bottom: fdiv_y + 1,
            };
            FillRect(dc, &fdiv_rc, self.br_divider);

            let hint = to_wide(
                "Tab / Shift+Tab: Cycle   \u{2022}   Arrows: Move   \u{2022}   Enter / Click / Release Alt: Switch   \u{2022}   Esc: Cancel",
            );
            let mut fr = RECT {
                left: hdr_l,
                top: fdiv_y + sc(4.0),
                right: cw - sc(OUTER_PAD),
                bottom: ch - sc(OUTER_PAD - 2.0),
            };
            SelectObject(dc, self.font_hint as HGDIOBJ);
            SetTextColor(dc, CLR_HINT);
            DrawTextW(
                dc,
                hint.as_ptr(),
                -1,
                &mut fr,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            if !self.mem_dc.is_null() {
                BitBlt(hdc, 0, 0, cw, ch, self.mem_dc, 0, 0, SRCCOPY);
            }
        }
    }
}

// ---- Window Enumeration & Icon Retrieval ------------------------------------

unsafe fn get_window_text(hwnd: HWND) -> String {
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len as usize) + 2];
    let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if n <= 0 {
        return String::new();
    }
    from_wide(&buf[..n as usize])
}

unsafe fn get_class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if n <= 0 {
        return String::new();
    }
    from_wide(&buf[..n as usize])
}

unsafe fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: DWORD = 0;
    let hr = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut DWORD as *mut c_void,
        size_of::<DWORD>() as DWORD,
    );
    hr >= 0 && cloaked != 0
}

unsafe fn get_window_icon(hwnd: HWND) -> HICON {
    for kind in [ICON_SMALL2, ICON_SMALL, ICON_BIG] {
        let mut result: usize = 0;
        let ok = SendMessageTimeoutW(
            hwnd,
            WM_GETICON,
            kind,
            0,
            SMTO_ABORTIFHUNG,
            40,
            &mut result,
        );
        if ok != 0 && result != 0 {
            return result as HICON;
        }
    }
    for idx in [GCL_HICONSM, GCL_HICON] {
        let h = GetClassLongPtrW(hwnd, idx);
        if h != 0 {
            return h as HICON;
        }
    }
    null_mut()
}

struct EnumCtx {
    self_hwnd: isize,
    out: Vec<Card>,
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam as *mut EnumCtx);
    let visible = IsWindowVisible(hwnd) != 0;
    if !visible {
        return 1;
    }
    let meta = WindowMeta {
        hwnd: hwnd as isize,
        title: get_window_text(hwnd),
        class_name: get_class_name(hwnd),
        is_visible: true,
        is_cloaked: is_cloaked(hwnd),
        ex_style: GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32,
        has_owner: !GetWindow(hwnd, GW_OWNER).is_null(),
    };
    if is_alt_tab_eligible(&meta, ctx.self_hwnd) {
        ctx.out.push(Card {
            target_hwnd: hwnd,
            title: meta.title,
            is_minimized: IsIconic(hwnd) != 0,
            icon: get_window_icon(hwnd),
            thumb: null_mut(),
            thumb_valid: false,
        });
    }
    1
}

unsafe fn enumerate_cards(self_hwnd: HWND) -> Vec<Card> {
    let mut ctx = EnumCtx {
        self_hwnd: self_hwnd as isize,
        out: Vec::new(),
    };
    EnumWindows(Some(enum_proc), &mut ctx as *mut EnumCtx as LPARAM);
    ctx.out
}

unsafe fn cursor_work_area() -> RECT {
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as DWORD;
    if !mon.is_null() && GetMonitorInfoW(mon, &mut mi) != 0 {
        mi.rcWork
    } else {
        RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        }
    }
}

unsafe fn apply_dwm_chrome(hwnd: HWND) {
    let dark: DWORD = 1;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &dark as *const DWORD as *const c_void,
        size_of::<DWORD>() as DWORD,
    );
    let corner: DWORD = DWMWCP_ROUND;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const DWORD as *const c_void,
        size_of::<DWORD>() as DWORD,
    );
    let border: COLORREF = CLR_OUTER_BORDER;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_BORDER_COLOR,
        &border as *const COLORREF as *const c_void,
        size_of::<COLORREF>() as DWORD,
    );
}

// ---- Window Procedure -------------------------------------------------------

const GWLP_USERDATA: i32 = -21;

unsafe fn get_state(hwnd: HWND) -> Option<&'static mut AppState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(st) = get_state(hwnd) {
                let mut rc = RECT::default();
                GetClientRect(hwnd, &mut rc);
                st.paint(hdc, rc.right - rc.left, rc.bottom - rc.top);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_SIZE => {
            if let Some(st) = get_state(hwnd) {
                st.update_thumbnail_rects();
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if let Some(st) = get_state(hwnd) {
                let shift = (GetKeyState(VK_SHIFT) as u16 & 0x8000) != 0;
                match wparam {
                    VK_ESCAPE => st.cancel(),
                    VK_RETURN | VK_SPACE => st.commit(st.selected),
                    VK_TAB => {
                        let next = cycle_index(
                            st.selected,
                            st.cards.len(),
                            if shift { -1 } else { 1 },
                        );
                        st.set_selected(next);
                    }
                    VK_RIGHT => {
                        let next = cycle_index(st.selected, st.cards.len(), 1);
                        st.set_selected(next);
                    }
                    VK_LEFT => {
                        let next = cycle_index(st.selected, st.cards.len(), -1);
                        st.set_selected(next);
                    }
                    VK_DOWN => {
                        let next = move_index_vertical(
                            st.selected,
                            st.cards.len(),
                            st.layout.cols,
                            true,
                        );
                        st.set_selected(next);
                    }
                    VK_UP => {
                        let next = move_index_vertical(
                            st.selected,
                            st.cards.len(),
                            st.layout.cols,
                            false,
                        );
                        st.set_selected(next);
                    }
                    VK_HOME => st.set_selected(0),
                    VK_END => {
                        if !st.cards.is_empty() {
                            st.set_selected(st.cards.len() - 1);
                        }
                    }
                    _ => {}
                }
            }
            0
        }
        WM_KEYUP | WM_SYSKEYUP => {
            if let Some(st) = get_state(hwnd) {
                if wparam == VK_MENU as usize && st.alt_held_on_start {
                    st.commit(st.selected);
                }
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_ALT_CHECK {
                if let Some(st) = get_state(hwnd) {
                    if st.alt_held_on_start && (GetAsyncKeyState(VK_MENU) as u16 & 0x8000) == 0 {
                        st.commit(st.selected);
                    }
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            if let Some(st) = get_state(hwnd) {
                if !st.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as DWORD,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    st.tracking_mouse = true;
                }
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                let hit = st.hit_test_card(x, y);
                SetCursor(LoadCursorW(
                    null_mut(),
                    if hit.is_some() { IDC_HAND } else { IDC_ARROW },
                ));
                if hit != st.hovered {
                    st.hovered = hit;
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Some(st) = get_state(hwnd) {
                st.tracking_mouse = false;
                if st.hovered.is_some() {
                    st.hovered = None;
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            if let Some(st) = get_state(hwnd) {
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                if let Some(idx) = st.hit_test_card(x, y) {
                    st.commit(idx);
                }
            }
            0
        }
        WM_MOUSEWHEEL => {
            if let Some(st) = get_state(hwnd) {
                let wheel_delta = ((wparam >> 16) & 0xFFFF) as i16 as f64;
                let step = -wheel_delta / 120.0 * 64.0;
                st.scroll_by(step);
            }
            0
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) == WA_INACTIVE {
                if let Some(st) = get_state(hwnd) {
                    if !st.closing {
                        st.cancel();
                    }
                }
            }
            0
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
            if !ptr.is_null() {
                let mut st = Box::from_raw(ptr);
                st.free_gdi();
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ---- Entry Point ------------------------------------------------------------

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let cards = enumerate_cards(null_mut());
        if cards.is_empty() {
            return;
        }

        let work = cursor_work_area();
        let hdc_screen = GetDC(null_mut());
        ReleaseDC(null_mut(), hdc_screen);

        let hinst = GetModuleHandleW(null());
        let cls_name = to_wide("FerrisAltTabClass");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls_name.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);

        let alt_held = (GetAsyncKeyState(VK_MENU) as u16 & 0x8000) != 0;
        let initial_layout = compute_layout(cards.len(), (work.right - work.left) as f64, (work.bottom - work.top) as f64);

        let title = to_wide("FerrisAltTab");
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            work.left,
            work.top,
            1,
            1,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );
        if hwnd.is_null() {
            return;
        }

        let dpi = GetDpiForWindow(hwnd);
        let dpi_scale = if dpi > 0 { dpi as f64 / 96.0 } else { 1.0 };
        let work_w_dip = (work.right - work.left) as f64 / dpi_scale;
        let work_h_dip = (work.bottom - work.top) as f64 / dpi_scale;
        let layout = if (dpi_scale - 1.0).abs() > 0.01 {
            compute_layout(cards.len(), work_w_dip, work_h_dip)
        } else {
            initial_layout
        };

        let win_w = (layout.win_w_dip * dpi_scale).round() as i32;
        let win_h = (layout.win_h_dip * dpi_scale).round() as i32;
        let win_x = work.left + ((work.right - work.left) - win_w) / 2;
        let win_y = work.top + ((work.bottom - work.top) - win_h) / 2;

        let mut state = Box::new(AppState::new(dpi_scale, layout, cards, alt_held));
        state.hwnd = hwnd;

        let state_ptr = Box::into_raw(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

        apply_dwm_chrome(hwnd);

        // Move & resize to centered position before showing
        const SWP_NOZORDER: UINT = 0x0004;
        SetWindowPos(hwnd, null_mut(), win_x, win_y, win_w, win_h, SWP_NOZORDER);

        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);

        (*state_ptr).register_thumbnails();
        if alt_held {
            SetTimer(hwnd, TIMER_ALT_CHECK, ALT_CHECK_INTERVAL_MS, None);
        }

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

// ---- Unit Tests -------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_win(hwnd: isize, title: &str) -> WindowMeta {
        WindowMeta {
            hwnd,
            title: title.to_string(),
            class_name: "TestWindow".to_string(),
            is_visible: true,
            is_cloaked: false,
            ex_style: 0,
            has_owner: false,
        }
    }

    #[test]
    fn eligibility_filters_self_hidden_cloaked_and_empty() {
        assert!(!is_alt_tab_eligible(&mk_win(10, "Self"), 10));
        let mut hidden = mk_win(2, "Hidden");
        hidden.is_visible = false;
        assert!(!is_alt_tab_eligible(&hidden, 1));
        let mut cloaked = mk_win(3, "Cloaked");
        cloaked.is_cloaked = true;
        assert!(!is_alt_tab_eligible(&cloaked, 1));
        assert!(!is_alt_tab_eligible(&mk_win(4, "   "), 1));
    }

    #[test]
    fn eligibility_respects_ex_style_and_shell_classes() {
        let mut tool = mk_win(2, "Tool");
        tool.ex_style = WS_EX_TOOLWINDOW;
        assert!(!is_alt_tab_eligible(&tool, 1));
        tool.ex_style = WS_EX_TOOLWINDOW | WS_EX_APPWINDOW;
        assert!(is_alt_tab_eligible(&tool, 1));

        let mut owned = mk_win(3, "Dialog");
        owned.has_owner = true;
        assert!(!is_alt_tab_eligible(&owned, 1));
        owned.ex_style = WS_EX_APPWINDOW;
        assert!(is_alt_tab_eligible(&owned, 1));

        let mut shell = mk_win(4, "Program Manager");
        shell.class_name = "Progman".to_string();
        assert!(!is_alt_tab_eligible(&shell, 1));
    }

    #[test]
    fn layout_columns_and_centered_last_row() {
        assert_eq!(compute_columns(3, 1920.0, DEFAULT_CARD_W), 3);
        assert_eq!(compute_columns(10, 1920.0, DEFAULT_CARD_W), 6);
        let cells = arrange_grid_cells(5, 3, 200.0, 100.0, 10.0, 620.0);
        assert_eq!(cells.len(), 5);
        // Second row has 2 items -> total width 410 -> centered start_x = 105
        assert!((cells[3].x - 105.0).abs() < 0.001);
        assert!((cells[4].x - 315.0).abs() < 0.001);
    }

    #[test]
    fn layout_scrolls_when_many_windows() {
        let lay = compute_layout(30, 1920.0, 1080.0);
        assert!(lay.needs_scroll);
        assert!(lay.win_h_dip <= 1080.0 * 0.90);
        assert_eq!(lay.cells.len(), 30);
    }

    #[test]
    fn fit_thumbnail_preserves_aspect_and_culls_outside_clip() {
        let host = RECT {
            left: 10,
            top: 20,
            right: 210,
            bottom: 120,
        };
        let clip = RECT {
            left: 0,
            top: 0,
            right: 500,
            bottom: 500,
        };
        let fit = fit_thumbnail_rect(host, Some(clip), 1920, 1080, 2).unwrap();
        let w = (fit.right - fit.left) as f64;
        let h = (fit.bottom - fit.top) as f64;
        assert!(((w / h) - (16.0 / 9.0)).abs() < 0.05);

        let offscreen = RECT {
            left: 10,
            top: 600,
            right: 210,
            bottom: 700,
        };
        assert!(fit_thumbnail_rect(offscreen, Some(clip), 1920, 1080, 2).is_none());
        assert!(fit_thumbnail_rect(host, None, 0, 100, 2).is_none());
    }

    #[test]
    fn cycling_and_vertical_navigation_wrap() {
        assert_eq!(cycle_index(0, 5, 1), 1);
        assert_eq!(cycle_index(4, 5, 1), 0);
        assert_eq!(cycle_index(0, 5, -1), 4);
        assert_eq!(move_index_vertical(0, 5, 3, true), 3);
        assert_eq!(move_index_vertical(2, 5, 3, true), 2);
        assert_eq!(move_index_vertical(3, 5, 3, false), 0);
        assert_eq!(move_index_vertical(2, 5, 3, false), 2);
    }

    #[test]
    fn formatting_helpers() {
        assert_eq!(monogram_letter("  ferris bar "), 'F');
        assert_eq!(monogram_letter(""), '?');
        assert_eq!(format_header_title("Editor", false), "Editor");
        assert_eq!(format_header_title("Editor", true), "Editor  (Minimized)");
        assert_eq!(format_count_badge(1, 5), "2 / 5");
    }
}
