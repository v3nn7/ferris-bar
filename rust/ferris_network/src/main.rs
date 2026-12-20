#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(non_snake_case, non_camel_case_types, dead_code, clippy::upper_case_acronyms)]

use std::ffi::OsStr;
use std::mem::{size_of, zeroed};
use std::net::{IpAddr, UdpSocket};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;

// ---------------------------------------------------------------------------
// Win32 types & constants (zero external crates)
// ---------------------------------------------------------------------------

type BOOL = i32;
type BYTE = u8;
type WORD = u16;
type DWORD = u32;
type UINT = u32;
type INT = i32;
type LONG = i32;
type LONG_PTR = isize;
type UINT_PTR = usize;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type ATOM = u16;
type COLORREF = u32;
type HANDLE = *mut core::ffi::c_void;
type HWND = HANDLE;
type HINSTANCE = HANDLE;
type HMODULE = HANDLE;
type HMENU = HANDLE;
type HDC = HANDLE;
type HBITMAP = HANDLE;
type HGDIOBJ = HANDLE;
type HBRUSH = HANDLE;
type HPEN = HANDLE;
type HFONT = HANDLE;
type HICON = HANDLE;
type HCURSOR = HANDLE;
type HGLOBAL = HANDLE;
type LPCWSTR = *const u16;
type LPWSTR = *mut u16;
type LPVOID = *mut core::ffi::c_void;

type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;
const CS_DROPSHADOW: UINT = 0x0002_0000;

const WS_POPUP: DWORD = 0x8000_0000;
const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
const WS_EX_TOPMOST: DWORD = 0x0000_0008;
const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;

const SW_SHOW: INT = 5;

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
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_APP: UINT = 0x8000;
const WM_APP_PING_DONE: UINT = WM_APP + 1;

const WA_INACTIVE: u16 = 0;
const VK_ESCAPE: usize = 0x1B;

const IDC_ARROW: LPCWSTR = 32512 as LPCWSTR;
const IDC_HAND: LPCWSTR = 32649 as LPCWSTR;

const SPI_GETWORKAREA: UINT = 0x0030;
const TME_LEAVE: DWORD = 0x0000_0002;
const HTCLIENT: LRESULT = 1;

const SRCCOPY: DWORD = 0x00CC_0020;
const TRANSPARENT: INT = 1;
const PS_SOLID: INT = 0;
const NULL_BRUSH: INT = 5;
const NULL_PEN: INT = 8;

const CLEARTYPE_QUALITY: DWORD = 5;
const FW_NORMAL: INT = 400;
const FW_MEDIUM: INT = 500;
const FW_SEMIBOLD: INT = 600;
const DEFAULT_CHARSET: DWORD = 1;
const OUT_TT_PRECIS: DWORD = 4;
const CLIP_DEFAULT_PRECIS: DWORD = 0;
const DEFAULT_PITCH: DWORD = 0;
const FF_DONTCARE: DWORD = 0;

const DT_LEFT: UINT = 0x0000;
const DT_CENTER: UINT = 0x0001;
const DT_RIGHT: UINT = 0x0002;
const DT_VCENTER: UINT = 0x0004;
const DT_SINGLELINE: UINT = 0x0020;
const DT_NOPREFIX: UINT = 0x0800;
const DT_END_ELLIPSIS: UINT = 0x8000;

const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
const DWMWA_BORDER_COLOR: DWORD = 34;
const DWMWCP_ROUND: DWORD = 2;

const GWLP_USERDATA: INT = -21;

const CF_UNICODETEXT: UINT = 13;
const GMEM_MOVEABLE: UINT = 0x0002;

const TIMER_COPY_RESET: UINT_PTR = 1;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// Ping result sentinel encoding passed via LPARAM from background thread.
// >= 0 => RTT in ms, -1 => Timeout, -2 => Offline / unreachable / error.
const PING_LPARAM_TIMEOUT: LPARAM = -1;
const PING_LPARAM_ERROR: LPARAM = -2;

// ---------------------------------------------------------------------------
// Palette (Fluent 2 Dark) & Glyphs
// ---------------------------------------------------------------------------

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const COL_BG: COLORREF = rgb(0x19, 0x19, 0x19); // #191919
const COL_CARD: COLORREF = rgb(0x25, 0x25, 0x25); // #252525
const COL_BORDER: COLORREF = rgb(0x33, 0x33, 0x33); // #333333
const COL_DIVIDER: COLORREF = rgb(0x33, 0x33, 0x33); // #333333

const COL_PILL_BG: COLORREF = rgb(0x2E, 0x2E, 0x2E);
const COL_PILL_HOVER: COLORREF = rgb(0x3B, 0x3B, 0x3B);
const COL_PILL_PRESS: COLORREF = rgb(0x28, 0x28, 0x28);
const COL_PILL_BORDER: COLORREF = rgb(0x40, 0x40, 0x40);
const COL_PILL_BORDER_HOVER: COLORREF = rgb(0x55, 0x55, 0x55);

const COL_ACCENT: COLORREF = rgb(0xE0, 0x5A, 0x2B); // #E05A2B
const COL_ACCENT_HOVER: COLORREF = rgb(0xEE, 0x6A, 0x3B);
const COL_ACCENT_PRESS: COLORREF = rgb(0xC8, 0x4D, 0x23);
const COL_ACCENT_BORDER: COLORREF = rgb(0xF0, 0x6E, 0x40);
const COL_ACCENT_BADGE_BG: COLORREF = rgb(0x35, 0x20, 0x18);
const COL_ACCENT_BADGE_BORDER: COLORREF = rgb(0x6D, 0x35, 0x22);

const COL_TEXT: COLORREF = rgb(0xF2, 0xF2, 0xF2);
const COL_TEXT_MUTED: COLORREF = rgb(0x9A, 0x9A, 0x9A);
const COL_TEXT_DIM: COLORREF = rgb(0x70, 0x70, 0x70);
const COL_WHITE: COLORREF = rgb(0xFF, 0xFF, 0xFF);

const COL_OK: COLORREF = rgb(0x3F, 0xB9, 0x50);
const COL_OK_HALO: COLORREF = rgb(0x20, 0x3E, 0x26);
const COL_WARN: COLORREF = rgb(0xFB, 0xBF, 0x24);
const COL_ERR: COLORREF = rgb(0xF8, 0x71, 0x71);

const GLYPH_NETWORK: &str = "\u{E701}";
const GLYPH_OFFLINE: &str = "\u{E774}";
const GLYPH_COPY: &str = "\u{E8C8}";
const GLYPH_CHECK: &str = "\u{E73E}";
const GLYPH_SETTINGS: &str = "\u{E713}";
const GLYPH_REFRESH: &str = "\u{E72C}";

const POPUP_W: i32 = 360;
const POPUP_H: i32 = 278;

const SETTINGS_EXE_PATH: &str = r"C:\Users\v3nn7\.config\ferris-bar\ferris-settings.exe";

// ---------------------------------------------------------------------------
// Win32 structs
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Copy, Clone, Default, Debug, PartialEq, Eq)]
struct RECT {
    left: LONG,
    top: LONG,
    right: LONG,
    bottom: LONG,
}

impl RECT {
    const fn new(left: LONG, top: LONG, right: LONG, bottom: LONG) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    const fn contains(&self, x: LONG, y: LONG) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct POINT {
    x: LONG,
    y: LONG,
}

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: UINT,
    style: UINT,
    lpfnWndProc: WNDPROC,
    cbClsExtra: INT,
    cbWndExtra: INT,
    hInstance: HINSTANCE,
    hIcon: HICON,
    hCursor: HCURSOR,
    hbrBackground: HBRUSH,
    lpszMenuName: LPCWSTR,
    lpszClassName: LPCWSTR,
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

// ---------------------------------------------------------------------------
// Win32 FFI imports (only user32, gdi32, dwmapi, shell32, kernel32)
// ---------------------------------------------------------------------------

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
    fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: LPCWSTR,
        lpWindowName: LPCWSTR,
        dwStyle: DWORD,
        x: INT,
        y: INT,
        nWidth: INT,
        nHeight: INT,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: LPVOID,
    ) -> HWND;
    fn DefWindowProcW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn ShowWindow(hWnd: HWND, nCmdShow: INT) -> BOOL;
    fn UpdateWindow(hWnd: HWND) -> BOOL;
    fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn PostQuitMessage(nExitCode: INT);
    fn PostMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: LPCWSTR) -> HCURSOR;
    fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn SystemParametersInfoW(
        uiAction: UINT,
        uiParam: UINT,
        pvParam: LPVOID,
        fWinIni: UINT,
    ) -> BOOL;
    fn SetTimer(
        hWnd: HWND,
        nIDEvent: UINT_PTR,
        uElapse: UINT,
        lpTimerFunc: Option<unsafe extern "system" fn(HWND, UINT, UINT_PTR, DWORD)>,
    ) -> UINT_PTR;
    fn KillTimer(hWnd: HWND, uIDEvent: UINT_PTR) -> BOOL;
    fn SetWindowLongPtrW(hWnd: HWND, nIndex: INT, dwNewLong: LONG_PTR) -> LONG_PTR;
    fn GetWindowLongPtrW(hWnd: HWND, nIndex: INT) -> LONG_PTR;
    fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    fn DrawTextW(
        hdc: HDC,
        lpchText: LPCWSTR,
        cchText: INT,
        lprc: *mut RECT,
        format: UINT,
    ) -> INT;
    fn FillRect(hDC: HDC, lprc: *const RECT, hbr: HBRUSH) -> INT;
    fn OpenClipboard(hWndNewOwner: HWND) -> BOOL;
    fn CloseClipboard() -> BOOL;
    fn EmptyClipboard() -> BOOL;
    fn SetClipboardData(uFormat: UINT, hMem: HANDLE) -> HANDLE;
    fn GetDC(hWnd: HWND) -> HDC;
    fn ReleaseDC(hWnd: HWND, hDC: HDC) -> INT;
    fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    fn ScreenToClient(hWnd: HWND, lpPoint: *mut POINT) -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn CreateCompatibleBitmap(hdc: HDC, cx: INT, cy: INT) -> HBITMAP;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn BitBlt(
        hdc: HDC,
        x: INT,
        y: INT,
        cx: INT,
        cy: INT,
        hdcSrc: HDC,
        x1: INT,
        y1: INT,
        rop: DWORD,
    ) -> BOOL;
    fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    fn CreatePen(iStyle: INT, cWidth: INT, color: COLORREF) -> HPEN;
    fn GetStockObject(i: INT) -> HGDIOBJ;
    fn RoundRect(
        hdc: HDC,
        left: INT,
        top: INT,
        right: INT,
        bottom: INT,
        width: INT,
        height: INT,
    ) -> BOOL;
    fn Ellipse(hdc: HDC, left: INT, top: INT, right: INT, bottom: INT) -> BOOL;
    fn SetBkMode(hdc: HDC, mode: INT) -> INT;
    fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    fn CreateFontW(
        cHeight: INT,
        cWidth: INT,
        cEscapement: INT,
        cOrientation: INT,
        cWeight: INT,
        bItalic: DWORD,
        bUnderline: DWORD,
        bStrikeOut: DWORD,
        iCharSet: DWORD,
        iOutPrecision: DWORD,
        iClipPrecision: DWORD,
        iQuality: DWORD,
        iPitchAndFamily: DWORD,
        pszFaceName: LPCWSTR,
    ) -> HFONT;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: *const core::ffi::c_void,
        cbAttribute: DWORD,
    ) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: HWND,
        lpOperation: LPCWSTR,
        lpFile: LPCWSTR,
        lpParameters: LPCWSTR,
        lpDirectory: LPCWSTR,
        nShowCmd: INT,
    ) -> HINSTANCE;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: LPCWSTR) -> HMODULE;
    fn GetComputerNameW(lpBuffer: LPWSTR, nSize: *mut DWORD) -> BOOL;
    fn GlobalAlloc(uFlags: UINT, dwBytes: usize) -> HGLOBAL;
    fn GlobalLock(hMem: HGLOBAL) -> LPVOID;
    fn GlobalUnlock(hMem: HGLOBAL) -> BOOL;
    fn GlobalFree(hMem: HGLOBAL) -> HGLOBAL;
}

// ---------------------------------------------------------------------------
// Helpers: wide strings, clipboard, network & ping
// ---------------------------------------------------------------------------

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn wide_no_nul(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().collect()
}

fn get_hostname() -> String {
    let mut buf = [0u16; 256];
    let mut len = buf.len() as DWORD;
    let ok = unsafe { GetComputerNameW(buf.as_mut_ptr(), &mut len) };
    if ok != 0 && len > 0 {
        String::from_utf16_lossy(&buf[..len as usize])
    } else {
        std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Komputer".to_string())
    }
}

/// Detects the outbound local IPv4 address via a UDP route lookup (zero packets sent).
fn detect_local_ipv4() -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("1.1.1.1:53").ok()?;
    match sock.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_unspecified() && !ip.is_loopback() => Some(ip.to_string()),
        _ => None,
    }
}

fn copy_to_clipboard(hwnd: HWND, text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    let utf16 = wide(text);
    let byte_len = utf16.len() * size_of::<u16>();
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return false;
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len);
        if hmem.is_null() {
            CloseClipboard();
            return false;
        }
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            GlobalFree(hmem);
            CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(utf16.as_ptr(), ptr, utf16.len());
        GlobalUnlock(hmem);
        let res = SetClipboardData(CF_UNICODETEXT, hmem);
        CloseClipboard();
        if res.is_null() {
            GlobalFree(hmem);
            false
        } else {
            true
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PingState {
    Idle,
    Running,
    Ok(u32),
    Timeout,
    Error,
}

impl PingState {
    fn from_lparam(lp: LPARAM) -> Self {
        if lp >= 0 {
            Self::Ok(lp as u32)
        } else if lp == PING_LPARAM_TIMEOUT {
            Self::Timeout
        } else {
            Self::Error
        }
    }

    fn display(self) -> (String, COLORREF) {
        match self {
            Self::Idle => ("—".to_string(), COL_TEXT),
            Self::Running => ("Testowanie...".to_string(), COL_TEXT_MUTED),
            Self::Ok(ms) => {
                let col = if ms < 40 {
                    COL_OK
                } else if ms < 100 {
                    COL_WARN
                } else {
                    COL_ERR
                };
                (format!("{ms} ms"), col)
            }
            Self::Timeout => ("Timeout".to_string(), COL_WARN),
            Self::Error => ("Brak odp.".to_string(), COL_ERR),
        }
    }
}

/// Parses RTT in milliseconds from Windows `ping.exe` output (EN & PL locales).
fn parse_ping_ms(output: &str) -> Option<u32> {
    if let Some(ms) = find_first_token_ms(output, &["czas", "time"]) {
        return Some(ms);
    }
    find_first_token_ms(output, &["średni", "sredni", "average"])
}

fn find_first_token_ms(output: &str, keys: &[&str]) -> Option<u32> {
    let lower = output.to_lowercase();
    for key in keys {
        let mut search_from = 0usize;
        while let Some(rel) = lower[search_from..].find(key) {
            let start = search_from + rel;
            let end = start + key.len();
            search_from = end;

            // Require word boundary before key.
            if start > 0 {
                if let Some(prev) = lower[..start].chars().next_back() {
                    if prev.is_alphanumeric() {
                        continue;
                    }
                }
            }

            let rest = lower[end..].trim_start();
            let (is_lt, after_op) = if let Some(r) = rest.strip_prefix('<') {
                (true, r)
            } else if let Some(r) = rest.strip_prefix('=') {
                (false, r)
            } else {
                continue;
            };
            let after_op = after_op.trim_start();
            let digits_end = after_op
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(after_op.len());
            if digits_end == 0 {
                continue;
            }
            let num: u32 = after_op[..digits_end].parse().ok()?;
            let unit = after_op[digits_end..].trim_start();
            if unit.starts_with("ms") {
                return Some(if is_lt && num <= 1 { 0 } else { num });
            }
        }
    }
    None
}

fn run_ping_once() -> LPARAM {
    let output = Command::new("ping.exe")
        .args(["-n", "1", "-w", "1500", "1.1.1.1"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let Ok(out) = output else {
        return PING_LPARAM_ERROR;
    };

    let stdout = String::from_utf8_lossy(&out.stdout);
    if let Some(ms) = parse_ping_ms(&stdout) {
        return ms as LPARAM;
    }

    let lower = stdout.to_lowercase();
    if lower.contains("timed out")
        || lower.contains("upłynął")
        || lower.contains("uplynal")
        || lower.contains("limit czasu")
    {
        PING_LPARAM_TIMEOUT
    } else {
        PING_LPARAM_ERROR
    }
}

fn launch_network_settings() {
    let settings = PathBuf::from(SETTINGS_EXE_PATH);
    if settings.exists() {
        let _ = Command::new(settings).args(["--page", "network"]).spawn();
    } else {
        let file = wide("control.exe");
        let params = wide("ncpa.cpl");
        unsafe {
            ShellExecuteW(null_mut(), null(), file.as_ptr(), params.as_ptr(), null(), SW_SHOW);
        }
    }
}

// ---------------------------------------------------------------------------
// Layout & hit-testing
// ---------------------------------------------------------------------------

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum HitTarget {
    None,
    CopyIp,
    PingTest,
    Settings,
    Refresh,
}

#[derive(Copy, Clone, Debug)]
struct Layout {
    width: i32,
    height: i32,
    icon_badge: RECT,
    status_dot: RECT,
    header_title: RECT,
    header_sub: RECT,
    card_details: RECT,
    row_host_lbl: RECT,
    row_host_val: RECT,
    row_ip_lbl: RECT,
    row_ip_val: RECT,
    btn_copy: RECT,
    row_ping_lbl: RECT,
    row_ping_val: RECT,
    btn_ping: RECT,
    btn_settings: RECT,
    btn_refresh: RECT,
    div1_y: i32,
    div2_y: i32,
}

impl Layout {
    fn compute(w: i32, h: i32) -> Self {
        let pad = 16;
        let card_x = pad;
        let card_r = w - pad;
        let card_pad_x = 13;
        let inner_x = card_x + card_pad_x;
        let inner_r = card_r - card_pad_x;

        let icon_badge = RECT::new(pad, 16, pad + 40, 56);
        let status_dot = RECT::new(w - pad - 16, 28, w - pad, 44);
        let header_title = RECT::new(icon_badge.right + 12, 17, status_dot.left - 8, 37);
        let header_sub = RECT::new(icon_badge.right + 12, 37, status_dot.left - 8, 54);

        let card_top = 72;
        let row_h = 44;
        let card_bottom = card_top + row_h * 3 + 2; // 206
        let card_details = RECT::new(card_x, card_top, card_r, card_bottom);

        let lbl_w = 96;
        let pill_h = 26;

        // Row 1: Host / Status
        let r1_top = card_top + 1;
        let r1_bot = r1_top + row_h;
        let row_host_lbl = RECT::new(inner_x, r1_top, inner_x + lbl_w, r1_bot);
        let row_host_val = RECT::new(inner_x + lbl_w, r1_top, inner_r, r1_bot);
        let div1_y = r1_bot;

        // Row 2: IPv4 + Copy pill
        let r2_top = div1_y + 1;
        let r2_bot = r2_top + row_h;
        let btn_copy_w = 88;
        let btn_copy_y = r2_top + (row_h - pill_h) / 2;
        let btn_copy = RECT::new(inner_r - btn_copy_w, btn_copy_y, inner_r, btn_copy_y + pill_h);
        let row_ip_lbl = RECT::new(inner_x, r2_top, inner_x + lbl_w, r2_bot);
        let row_ip_val = RECT::new(inner_x + lbl_w, r2_top, btn_copy.left - 8, r2_bot);
        let div2_y = r2_bot;

        // Row 3: Ping (1.1.1.1) + Testuj pill
        let r3_top = div2_y + 1;
        let r3_bot = r3_top + row_h;
        let btn_ping_w = 68;
        let btn_ping_y = r3_top + (row_h - pill_h) / 2;
        let btn_ping = RECT::new(inner_r - btn_ping_w, btn_ping_y, inner_r, btn_ping_y + pill_h);
        let row_ping_lbl = RECT::new(inner_x, r3_top, inner_x + lbl_w, r3_bot);
        let row_ping_val = RECT::new(inner_x + lbl_w, r3_top, btn_ping.left - 8, r3_bot);

        // Footer buttons
        let foot_h = 38;
        let foot_bot = h - pad;
        let foot_top = foot_bot - foot_h;
        let gap = 8;
        let btn_refresh_w = 104;
        let btn_refresh = RECT::new(card_r - btn_refresh_w, foot_top, card_r, foot_bot);
        let btn_settings = RECT::new(card_x, foot_top, btn_refresh.left - gap, foot_bot);

        Self {
            width: w,
            height: h,
            icon_badge,
            status_dot,
            header_title,
            header_sub,
            card_details,
            row_host_lbl,
            row_host_val,
            row_ip_lbl,
            row_ip_val,
            btn_copy,
            row_ping_lbl,
            row_ping_val,
            btn_ping,
            btn_settings,
            btn_refresh,
            div1_y,
            div2_y,
        }
    }

    fn hit_test(&self, x: i32, y: i32) -> HitTarget {
        if self.btn_copy.contains(x, y) {
            HitTarget::CopyIp
        } else if self.btn_ping.contains(x, y) {
            HitTarget::PingTest
        } else if self.btn_settings.contains(x, y) {
            HitTarget::Settings
        } else if self.btn_refresh.contains(x, y) {
            HitTarget::Refresh
        } else {
            HitTarget::None
        }
    }
}

// ---------------------------------------------------------------------------
// GDI backbuffer & fonts
// ---------------------------------------------------------------------------

struct Fonts {
    title: HFONT,
    body: HFONT,
    body_semi: HFONT,
    small: HFONT,
    small_med: HFONT,
    mono: HFONT,
    icon_lg: HFONT,
    icon_sm: HFONT,
    icon_xs: HFONT,
}

impl Fonts {
    fn create() -> Self {
        let make = |face: &str, height: i32, weight: i32| -> HFONT {
            let f = wide(face);
            unsafe {
                CreateFontW(
                    height,
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    OUT_TT_PRECIS,
                    CLIP_DEFAULT_PRECIS,
                    CLEARTYPE_QUALITY,
                    DEFAULT_PITCH | FF_DONTCARE,
                    f.as_ptr(),
                )
            }
        };
        Self {
            title: make("Segoe UI", -15, FW_SEMIBOLD),
            body: make("Segoe UI", -12, FW_NORMAL),
            body_semi: make("Segoe UI", -12, FW_SEMIBOLD),
            small: make("Segoe UI", -11, FW_NORMAL),
            small_med: make("Segoe UI", -11, FW_MEDIUM),
            mono: make("Consolas", -12, FW_NORMAL),
            icon_lg: make("Segoe Fluent Icons", -18, FW_NORMAL),
            icon_sm: make("Segoe Fluent Icons", -13, FW_NORMAL),
            icon_xs: make("Segoe Fluent Icons", -11, FW_NORMAL),
        }
    }

    fn destroy(&mut self) {
        unsafe {
            for f in [
                self.title,
                self.body,
                self.body_semi,
                self.small,
                self.small_med,
                self.mono,
                self.icon_lg,
                self.icon_sm,
                self.icon_xs,
            ] {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
        }
        *self = Self {
            title: null_mut(),
            body: null_mut(),
            body_semi: null_mut(),
            small: null_mut(),
            small_med: null_mut(),
            mono: null_mut(),
            icon_lg: null_mut(),
            icon_sm: null_mut(),
            icon_xs: null_mut(),
        };
    }
}

struct BackBuffer {
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    width: i32,
    height: i32,
}

impl BackBuffer {
    fn new() -> Self {
        Self {
            mem_dc: null_mut(),
            mem_bmp: null_mut(),
            old_bmp: null_mut(),
            width: 0,
            height: 0,
        }
    }

    fn ensure(&mut self, hwnd: HWND, w: i32, h: i32) {
        let w = w.max(1);
        let h = h.max(1);
        if !self.mem_dc.is_null() && !self.mem_bmp.is_null() && self.width == w && self.height == h {
            return;
        }
        self.destroy();
        unsafe {
            let screen_dc = GetDC(hwnd);
            if screen_dc.is_null() {
                return;
            }
            let dc = CreateCompatibleDC(screen_dc);
            let bmp = CreateCompatibleBitmap(screen_dc, w, h);
            ReleaseDC(hwnd, screen_dc);
            if dc.is_null() || bmp.is_null() {
                if !bmp.is_null() {
                    DeleteObject(bmp);
                }
                if !dc.is_null() {
                    DeleteDC(dc);
                }
                return;
            }
            let old = SelectObject(dc, bmp);
            self.mem_dc = dc;
            self.mem_bmp = bmp;
            self.old_bmp = old;
            self.width = w;
            self.height = h;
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
        self.width = 0;
        self.height = 0;
    }
}

// ---------------------------------------------------------------------------
// Application state
// ---------------------------------------------------------------------------

struct AppState {
    hwnd: HWND,
    buf: BackBuffer,
    fonts: Fonts,
    layout: Layout,

    hostname: String,
    ipv4: Option<String>,
    ping: PingState,
    ping_gen: Arc<AtomicUsize>,
    copied: bool,

    hover: HitTarget,
    pressed: HitTarget,
    tracking_mouse: bool,
}

impl AppState {
    fn new(hwnd: HWND) -> Self {
        let mut s = Self {
            hwnd,
            buf: BackBuffer::new(),
            fonts: Fonts::create(),
            layout: Layout::compute(POPUP_W, POPUP_H),
            hostname: String::new(),
            ipv4: None,
            ping: PingState::Idle,
            ping_gen: Arc::new(AtomicUsize::new(0)),
            copied: false,
            hover: HitTarget::None,
            pressed: HitTarget::None,
            tracking_mouse: false,
        };
        s.refresh_info();
        s
    }

    fn is_online(&self) -> bool {
        self.ipv4.is_some()
    }

    fn refresh_info(&mut self) {
        self.hostname = get_hostname();
        self.ipv4 = detect_local_ipv4();
    }

    fn start_ping(&mut self) {
        if self.ping == PingState::Running {
            return;
        }
        self.ping = PingState::Running;
        let gen = self.ping_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let gen_arc = Arc::clone(&self.ping_gen);
        let hwnd_raw = self.hwnd as usize;
        self.invalidate();

        thread::spawn(move || {
            let result = run_ping_once();
            if gen_arc.load(Ordering::SeqCst) == gen {
                unsafe {
                    PostMessageW(hwnd_raw as HWND, WM_APP_PING_DONE, gen, result);
                }
            }
        });
    }

    fn invalidate(&self) {
        unsafe {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }

    fn on_click(&mut self, target: HitTarget) {
        match target {
            HitTarget::CopyIp => {
                if let Some(ip) = self.ipv4.clone() {
                    if copy_to_clipboard(self.hwnd, &ip) {
                        self.copied = true;
                        unsafe {
                            SetTimer(self.hwnd, TIMER_COPY_RESET, 1400, None);
                        }
                        self.invalidate();
                    }
                }
            }
            HitTarget::PingTest => {
                self.start_ping();
            }
            HitTarget::Settings => {
                launch_network_settings();
                unsafe {
                    DestroyWindow(self.hwnd);
                }
            }
            HitTarget::Refresh => {
                self.refresh_info();
                self.invalidate();
            }
            HitTarget::None => {}
        }
    }

    fn render(&mut self, target_dc: HDC) {
        self.buf.ensure(self.hwnd, self.layout.width, self.layout.height);
        let hdc = self.buf.mem_dc;
        if hdc.is_null() {
            return;
        }
        let l = self.layout;
        let online = self.is_online();

        unsafe {
            SetBkMode(hdc, TRANSPARENT);

            // Background fill (#191919)
            let bg_brush = CreateSolidBrush(COL_BG);
            let full_rc = RECT::new(0, 0, l.width, l.height);
            FillRect(hdc, &full_rc, bg_brush);
            DeleteObject(bg_brush);

            // Subtle outer 1px border (DWM handles rounded corner clip on Win11)
            draw_round_rect(hdc, &full_rc, 0, COL_BG, Some(COL_BORDER));

            // Header icon badge
            let (badge_bg, badge_border, badge_glyph, badge_fg) = if online {
                (COL_ACCENT_BADGE_BG, COL_ACCENT_BADGE_BORDER, GLYPH_NETWORK, COL_TEXT)
            } else {
                (COL_CARD, COL_BORDER, GLYPH_OFFLINE, COL_TEXT_MUTED)
            };
            draw_round_rect(hdc, &l.icon_badge, 10, badge_bg, Some(badge_border));
            draw_text(
                hdc,
                badge_glyph,
                l.icon_badge,
                self.fonts.icon_lg,
                badge_fg,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            // Header title (hostname) & subtitle (status)
            draw_text(
                hdc,
                &self.hostname,
                l.header_title,
                self.fonts.title,
                COL_TEXT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            let sub = if online {
                "Połączono  •  Online"
            } else {
                "Brak połączenia  •  Offline"
            };
            draw_text(
                hdc,
                sub,
                l.header_sub,
                self.fonts.small,
                COL_TEXT_MUTED,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );

            // Status dot + halo
            let dot_cx = (l.status_dot.left + l.status_dot.right) / 2;
            let dot_cy = (l.status_dot.top + l.status_dot.bottom) / 2;
            if online {
                draw_ellipse(hdc, dot_cx - 8, dot_cy - 8, dot_cx + 8, dot_cy + 8, COL_OK_HALO);
                draw_ellipse(hdc, dot_cx - 4, dot_cy - 4, dot_cx + 4, dot_cy + 4, COL_OK);
            } else {
                draw_ellipse(hdc, dot_cx - 4, dot_cy - 4, dot_cx + 4, dot_cy + 4, COL_TEXT_DIM);
            }

            // Details card (#252525 / #333333 border)
            draw_round_rect(hdc, &l.card_details, 10, COL_CARD, Some(COL_BORDER));

            // Dividers inside card
            let div_brush = CreateSolidBrush(COL_DIVIDER);
            let div1 = RECT::new(l.card_details.left + 13, l.div1_y, l.card_details.right - 13, l.div1_y + 1);
            let div2 = RECT::new(l.card_details.left + 13, l.div2_y, l.card_details.right - 13, l.div2_y + 1);
            FillRect(hdc, &div1, div_brush);
            FillRect(hdc, &div2, div_brush);
            DeleteObject(div_brush);

            // Row 1: Host / Status
            draw_text(
                hdc,
                "Status",
                l.row_host_lbl,
                self.fonts.small,
                COL_TEXT_MUTED,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            let (status_txt, status_col) = if online {
                ("Online", COL_OK)
            } else {
                ("Offline", COL_ERR)
            };
            draw_text(
                hdc,
                status_txt,
                l.row_host_val,
                self.fonts.body_semi,
                status_col,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );

            // Row 2: IPv4 + Copy pill
            draw_text(
                hdc,
                "IPv4",
                l.row_ip_lbl,
                self.fonts.small,
                COL_TEXT_MUTED,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            let ip_txt = self.ipv4.as_deref().unwrap_or("—");
            draw_text(
                hdc,
                ip_txt,
                l.row_ip_val,
                self.fonts.mono,
                COL_TEXT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );

            let copy_enabled = online;
            let (copy_bg, copy_border) = pill_colors(
                copy_enabled,
                self.hover == HitTarget::CopyIp,
                self.pressed == HitTarget::CopyIp,
            );
            draw_round_rect(hdc, &l.btn_copy, 8, copy_bg, Some(copy_border));
            let (copy_glyph, copy_icon_col, copy_label) = if self.copied {
                (GLYPH_CHECK, COL_OK, "Skopiow.")
            } else {
                (GLYPH_COPY, if copy_enabled { COL_TEXT_MUTED } else { COL_TEXT_DIM }, "Kopiuj")
            };
            let copy_text_col = if copy_enabled { COL_TEXT } else { COL_TEXT_DIM };
            draw_icon_and_label(
                hdc,
                l.btn_copy,
                copy_glyph,
                self.fonts.icon_xs,
                copy_icon_col,
                copy_label,
                self.fonts.small_med,
                copy_text_col,
                14,
                4,
            );

            // Row 3: Ping (1.1.1.1) + Testuj pill
            draw_text(
                hdc,
                "Ping (1.1.1.1)",
                l.row_ping_lbl,
                self.fonts.small,
                COL_TEXT_MUTED,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            let (ping_txt, ping_col) = self.ping.display();
            draw_text(
                hdc,
                &ping_txt,
                l.row_ping_val,
                self.fonts.mono,
                ping_col,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );

            let ping_enabled = self.ping != PingState::Running;
            let (ping_bg, ping_border) = pill_colors(
                ping_enabled,
                self.hover == HitTarget::PingTest,
                self.pressed == HitTarget::PingTest,
            );
            draw_round_rect(hdc, &l.btn_ping, 8, ping_bg, Some(ping_border));
            let ping_btn_label = if ping_enabled { "Testuj" } else { "..." };
            draw_text(
                hdc,
                ping_btn_label,
                l.btn_ping,
                self.fonts.small_med,
                if ping_enabled { COL_TEXT } else { COL_TEXT_DIM },
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            // Footer: Primary orange "Ustawienia sieci" button
            let (set_bg, set_border) = match (
                self.pressed == HitTarget::Settings,
                self.hover == HitTarget::Settings,
            ) {
                (true, _) => (COL_ACCENT_PRESS, COL_ACCENT),
                (false, true) => (COL_ACCENT_HOVER, COL_ACCENT_BORDER),
                _ => (COL_ACCENT, COL_ACCENT_BORDER),
            };
            draw_round_rect(hdc, &l.btn_settings, 9, set_bg, Some(set_border));
            draw_icon_and_label(
                hdc,
                l.btn_settings,
                GLYPH_SETTINGS,
                self.fonts.icon_sm,
                COL_WHITE,
                "Ustawienia sieci",
                self.fonts.body_semi,
                COL_WHITE,
                16,
                7,
            );

            // Footer: Secondary "Odśwież" button
            let (ref_bg, ref_border) = pill_colors(
                true,
                self.hover == HitTarget::Refresh,
                self.pressed == HitTarget::Refresh,
            );
            draw_round_rect(hdc, &l.btn_refresh, 9, ref_bg, Some(ref_border));
            draw_icon_and_label(
                hdc,
                l.btn_refresh,
                GLYPH_REFRESH,
                self.fonts.icon_sm,
                COL_TEXT,
                "Odśwież",
                self.fonts.body_semi,
                COL_TEXT,
                16,
                6,
            );

            BitBlt(target_dc, 0, 0, l.width, l.height, hdc, 0, 0, SRCCOPY);
        }
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        self.ping_gen.fetch_add(1, Ordering::SeqCst);
        self.buf.destroy();
        self.fonts.destroy();
    }
}

// ---------------------------------------------------------------------------
// Drawing primitives
// ---------------------------------------------------------------------------

fn pill_colors(enabled: bool, hover: bool, pressed: bool) -> (COLORREF, COLORREF) {
    if !enabled {
        return (COL_CARD, COL_BORDER);
    }
    if pressed {
        (COL_PILL_PRESS, COL_PILL_BORDER)
    } else if hover {
        (COL_PILL_HOVER, COL_PILL_BORDER_HOVER)
    } else {
        (COL_PILL_BG, COL_PILL_BORDER)
    }
}

unsafe fn draw_round_rect(
    hdc: HDC,
    rc: &RECT,
    radius: i32,
    fill: COLORREF,
    border: Option<COLORREF>,
) {
    let brush = CreateSolidBrush(fill);
    let pen = match border {
        Some(c) => CreatePen(PS_SOLID, 1, c),
        None => GetStockObject(NULL_PEN) as HPEN,
    };
    let old_b = SelectObject(hdc, brush);
    let old_p = SelectObject(hdc, pen);
    if radius > 0 {
        RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, radius * 2, radius * 2);
    } else {
        FillRect(hdc, rc, brush);
    }
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(brush);
    if border.is_some() {
        DeleteObject(pen);
    }
}

unsafe fn draw_ellipse(hdc: HDC, l: i32, t: i32, r: i32, b: i32, fill: COLORREF) {
    let brush = CreateSolidBrush(fill);
    let null_pen = GetStockObject(NULL_PEN);
    let old_b = SelectObject(hdc, brush);
    let old_p = SelectObject(hdc, null_pen);
    Ellipse(hdc, l, t, r, b);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(brush);
}

unsafe fn draw_text(
    hdc: HDC,
    text: &str,
    mut rc: RECT,
    font: HFONT,
    color: COLORREF,
    flags: UINT,
) {
    let old_f = SelectObject(hdc, font);
    SetTextColor(hdc, color);
    let w = wide_no_nul(text);
    DrawTextW(hdc, w.as_ptr(), w.len() as INT, &mut rc, flags);
    SelectObject(hdc, old_f);
}

unsafe fn draw_icon_and_label(
    hdc: HDC,
    rc: RECT,
    glyph: &str,
    icon_font: HFONT,
    icon_col: COLORREF,
    label: &str,
    label_font: HFONT,
    label_col: COLORREF,
    icon_w: i32,
    gap: i32,
) {
    // Measure label roughly using DT_CALCRECT
    const DT_CALCRECT: UINT = 0x0400;
    let old_f = SelectObject(hdc, label_font);
    let lw = wide_no_nul(label);
    let mut meas = RECT::new(0, 0, rc.right - rc.left, rc.bottom - rc.top);
    DrawTextW(
        hdc,
        lw.as_ptr(),
        lw.len() as INT,
        &mut meas,
        DT_LEFT | DT_SINGLELINE | DT_NOPREFIX | DT_CALCRECT,
    );
    SelectObject(hdc, old_f);

    let text_w = meas.right - meas.left;
    let total_w = icon_w + gap + text_w;
    let start_x = rc.left + ((rc.right - rc.left) - total_w) / 2;

    let icon_rc = RECT::new(start_x, rc.top, start_x + icon_w, rc.bottom);
    draw_text(
        hdc,
        glyph,
        icon_rc,
        icon_font,
        icon_col,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );

    let text_rc = RECT::new(start_x + icon_w + gap, rc.top, rc.right, rc.bottom);
    draw_text(
        hdc,
        label,
        text_rc,
        label_font,
        label_col,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
}

// ---------------------------------------------------------------------------
// Window procedure & positioning
// ---------------------------------------------------------------------------

fn get_state<'a>(hwnd: HWND) -> Option<&'a mut AppState> {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
    if ptr.is_null() {
        None
    } else {
        Some(unsafe { &mut *ptr })
    }
}

fn loword_i32(lp: LPARAM) -> i32 {
    (lp & 0xFFFF) as i16 as i32
}

fn hiword_i32(lp: LPARAM) -> i32 {
    ((lp >> 16) & 0xFFFF) as i16 as i32
}

fn apply_dwm_style(hwnd: HWND) {
    unsafe {
        let dark: BOOL = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const _ as *const _,
            size_of::<BOOL>() as DWORD,
        );
        let corner: DWORD = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            size_of::<DWORD>() as DWORD,
        );
        let border: COLORREF = COL_BORDER;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border as *const _ as *const _,
            size_of::<COLORREF>() as DWORD,
        );
    }
}

fn compute_popup_pos(w: i32, h: i32) -> (i32, i32) {
    let mut wa = RECT::default();
    let ok = unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut _ as LPVOID, 0)
    };
    if ok == 0 {
        return (100, 100);
    }
    let x = (wa.right - w - 12).max(wa.left + 8);
    let y = (wa.bottom - h - 10).max(wa.top + 8);
    (x, y)
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            apply_dwm_style(hwnd);
            let state = Box::new(AppState::new(hwnd));
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as LONG_PTR);
            0
        }
        WM_SIZE => {
            if let Some(s) = get_state(hwnd) {
                let mut rc = RECT::default();
                GetClientRect(hwnd, &mut rc);
                let w = (rc.right - rc.left).max(1);
                let h = (rc.bottom - rc.top).max(1);
                s.layout = Layout::compute(w, h);
                s.buf.ensure(hwnd, w, h);
                s.invalidate();
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(s) = get_state(hwnd) {
                s.render(hdc);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_ACTIVATE => {
            let active = (wparam & 0xFFFF) as u16;
            if active == WA_INACTIVE {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_KEYDOWN => {
            if wparam == VK_ESCAPE {
                DestroyWindow(hwnd);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            if let Some(s) = get_state(hwnd) {
                if !s.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as DWORD,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    s.tracking_mouse = true;
                }
                let x = loword_i32(lparam);
                let y = hiword_i32(lparam);
                let next = s.layout.hit_test(x, y);
                if next != s.hover {
                    s.hover = next;
                    s.invalidate();
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Some(s) = get_state(hwnd) {
                s.tracking_mouse = false;
                if s.hover != HitTarget::None || s.pressed != HitTarget::None {
                    s.hover = HitTarget::None;
                    s.pressed = HitTarget::None;
                    s.invalidate();
                }
            }
            0
        }
        WM_SETCURSOR => {
            if (lparam & 0xFFFF) as LRESULT == HTCLIENT {
                if let Some(s) = get_state(hwnd) {
                    let mut pt = POINT::default();
                    GetCursorPos(&mut pt);
                    ScreenToClient(hwnd, &mut pt);
                    let hit = s.layout.hit_test(pt.x, pt.y);
                    let clickable = match hit {
                        HitTarget::CopyIp => s.is_online(),
                        HitTarget::PingTest => s.ping != PingState::Running,
                        HitTarget::Settings | HitTarget::Refresh => true,
                        HitTarget::None => false,
                    };
                    let cur = LoadCursorW(null_mut(), if clickable { IDC_HAND } else { IDC_ARROW });
                    SetCursor(cur);
                    return 1;
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            if let Some(s) = get_state(hwnd) {
                let x = loword_i32(lparam);
                let y = hiword_i32(lparam);
                s.pressed = s.layout.hit_test(x, y);
                s.invalidate();
            }
            0
        }
        WM_LBUTTONUP => {
            if let Some(s) = get_state(hwnd) {
                let x = loword_i32(lparam);
                let y = hiword_i32(lparam);
                let target = s.layout.hit_test(x, y);
                let was_pressed = s.pressed;
                s.pressed = HitTarget::None;
                s.invalidate();
                if target != HitTarget::None && target == was_pressed {
                    s.on_click(target);
                }
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_COPY_RESET {
                KillTimer(hwnd, TIMER_COPY_RESET);
                if let Some(s) = get_state(hwnd) {
                    s.copied = false;
                    s.invalidate();
                }
            }
            0
        }
        WM_APP_PING_DONE => {
            if let Some(s) = get_state(hwnd) {
                if wparam == s.ping_gen.load(Ordering::SeqCst) {
                    s.ping = PingState::from_lparam(lparam);
                    s.invalidate();
                }
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_COPY_RESET);
            let ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut AppState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    let hinst = unsafe { GetModuleHandleW(null()) };
    let cls_name = wide("FerrisNetworkPopupClass");
    let win_title = wide("FerrisNetworkPopup");

    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: GetStockObject(NULL_BRUSH) as HBRUSH,
            lpszMenuName: null(),
            lpszClassName: cls_name.as_ptr(),
            hIconSm: null_mut(),
        };
        if RegisterClassExW(&wc) == 0 {
            return;
        }

        let (x, y) = compute_popup_pos(POPUP_W, POPUP_H);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls_name.as_ptr(),
            win_title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            x,
            y,
            POPUP_W,
            POPUP_H,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );
        if hwnd.is_null() {
            return;
        }

        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ping_english() {
        let out = "Reply from 1.1.1.1: bytes=32 time=14ms TTL=57";
        assert_eq!(parse_ping_ms(out), Some(14));
        let sub_ms = "Reply from 1.1.1.1: bytes=32 time<1ms TTL=57";
        assert_eq!(parse_ping_ms(sub_ms), Some(0));
    }

    #[test]
    fn parse_ping_polish() {
        let out = "Odpowiedź z 1.1.1.1: bajtów=32 czas=23ms TTL=56";
        assert_eq!(parse_ping_ms(out), Some(23));
        let sub_ms = "Odpowiedź z 1.1.1.1: bajtów=32 czas<1ms TTL=56";
        assert_eq!(parse_ping_ms(sub_ms), Some(0));
    }

    #[test]
    fn parse_ping_summary_and_timeout() {
        let summary = "Minimum = 10ms, Maximum = 14ms, Average = 12ms";
        assert_eq!(parse_ping_ms(summary), Some(12));
        let timeout = "Request timed out.";
        assert_eq!(parse_ping_ms(timeout), None);
    }

    #[test]
    fn parse_ping_word_boundary() {
        assert_eq!(parse_ping_ms("uptime=99ms"), None);
    }

    #[test]
    fn ping_state_display_and_colors() {
        assert_eq!(PingState::from_lparam(15), PingState::Ok(15));
        assert_eq!(PingState::from_lparam(PING_LPARAM_TIMEOUT), PingState::Timeout);
        assert_eq!(PingState::from_lparam(PING_LPARAM_ERROR), PingState::Error);
        assert_eq!(PingState::Ok(12).display(), ("12 ms".to_string(), COL_OK));
        assert_eq!(PingState::Ok(55).display(), ("55 ms".to_string(), COL_WARN));
        assert_eq!(PingState::Ok(140).display(), ("140 ms".to_string(), COL_ERR));
    }

    #[test]
    fn layout_hit_testing() {
        let l = Layout::compute(POPUP_W, POPUP_H);
        assert_eq!(
            l.hit_test(l.btn_copy.left + 2, l.btn_copy.top + 2),
            HitTarget::CopyIp
        );
        assert_eq!(
            l.hit_test(l.btn_ping.left + 2, l.btn_ping.top + 2),
            HitTarget::PingTest
        );
        assert_eq!(
            l.hit_test(l.btn_settings.left + 2, l.btn_settings.top + 2),
            HitTarget::Settings
        );
        assert_eq!(
            l.hit_test(l.btn_refresh.left + 2, l.btn_refresh.top + 2),
            HitTarget::Refresh
        );
        assert_eq!(l.hit_test(4, 4), HitTarget::None);
    }
}
