#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(non_snake_case, non_camel_case_types, dead_code, clippy::upper_case_acronyms)]

use std::ffi::OsStr;
use std::fs;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::{SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------------------
// Constants & Fluent 2 Dark palette
// ---------------------------------------------------------------------------

const MAX_HISTORY_ITEMS: usize = 50;
const PANEL_W: i32 = 384;
const PAD_X: i32 = 16;
const PAD_Y: i32 = 14;
const HEADER_H: i32 = 32;
const DND_BANNER_H: i32 = 30;
const DND_BANNER_GAP: i32 = 10;
const DIVIDER_GAP: i32 = 11;
const MAX_LIST_H: i32 = 420;
const EMPTY_STATE_H: i32 = 178;
const CARD_GAP: i32 = 7;
const CARD_PAD_Y: i32 = 9;
const CARD_MIN_H: i32 = 60;
const SCREEN_EDGE_GAP: i32 = 8;
const SCROLL_STEP: i32 = 44;

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const COL_BG: COLORREF = rgb(0x19, 0x19, 0x19);
const COL_SURFACE: COLORREF = rgb(0x25, 0x25, 0x25);
const COL_SURFACE_HOVER: COLORREF = rgb(0x2E, 0x2E, 0x2E);
const COL_BORDER: COLORREF = rgb(0x33, 0x33, 0x33);
const COL_BORDER_HOVER: COLORREF = rgb(0x47, 0x47, 0x47);
const COL_ACCENT: COLORREF = rgb(0xE0, 0x5A, 0x2B);
const COL_ACCENT_SOFT: COLORREF = rgb(0x36, 0x20, 0x19);
const COL_ACCENT_BORDER: COLORREF = rgb(0x70, 0x35, 0x20);
const COL_ACCENT_TEXT: COLORREF = rgb(0xF3, 0x92, 0x6F);

const COL_WARN: COLORREF = rgb(0xF5, 0x9E, 0x0B);
const COL_WARN_SOFT: COLORREF = rgb(0x35, 0x2A, 0x18);
const COL_ERR: COLORREF = rgb(0xEF, 0x44, 0x44);
const COL_ERR_SOFT: COLORREF = rgb(0x35, 0x1D, 0x1D);
const COL_OK: COLORREF = rgb(0x22, 0xC5, 0x5E);
const COL_OK_SOFT: COLORREF = rgb(0x1A, 0x30, 0x22);

const COL_TEXT_BRIGHT: COLORREF = rgb(0xF3, 0xF5, 0xF8);
const COL_TEXT_SUBTLE: COLORREF = rgb(0xC2, 0xC8, 0xD0);
const COL_TEXT_MUTED: COLORREF = rgb(0x88, 0x90, 0x9A);
const COL_TEXT_DIM: COLORREF = rgb(0x5E, 0x64, 0x6C);
const COL_SWITCH_OFF: COLORREF = rgb(0x3A, 0x3A, 0x3A);
const COL_WHITE: COLORREF = rgb(0xFF, 0xFF, 0xFF);
const COL_SCROLL_THUMB: COLORREF = rgb(0x55, 0x55, 0x55);

// Segoe Fluent Icons glyphs
const GLYPH_BELL: &str = "\u{EA8F}";
const GLYPH_MOON: &str = "\u{E708}";
const GLYPH_CLOSE: &str = "\u{E711}";
const GLYPH_DELETE: &str = "\u{E74D}";
const GLYPH_INFO: &str = "\u{E946}";
const GLYPH_WARNING: &str = "\u{E7BA}";
const GLYPH_ERROR: &str = "\u{EA39}";
const GLYPH_SUCCESS: &str = "\u{E930}";

// ---------------------------------------------------------------------------
// Win32 types & constants
// ---------------------------------------------------------------------------

type BOOL = i32;
type BYTE = u8;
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
type LPCWSTR = *const u16;
type LPWSTR = *mut u16;

type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;
const CS_DROPSHADOW: UINT = 0x0002_0000;

const WS_POPUP: DWORD = 0x8000_0000;
const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
const WS_EX_TOPMOST: DWORD = 0x0000_0008;
const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;

const SW_SHOW: INT = 5;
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

const WA_INACTIVE: u16 = 0;
const VK_ESCAPE: usize = 0x1B;
const HTCLIENT: LRESULT = 1;

const IDC_ARROW: LPCWSTR = 32512 as LPCWSTR;
const IDC_HAND: LPCWSTR = 32649 as LPCWSTR;

const SPI_GETWORKAREA: UINT = 0x0030;
const TME_LEAVE: DWORD = 0x0000_0002;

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
const DT_VCENTER: UINT = 0x0004;
const DT_WORDBREAK: UINT = 0x0010;
const DT_SINGLELINE: UINT = 0x0020;
const DT_CALCRECT: UINT = 0x0400;
const DT_NOPREFIX: UINT = 0x0800;
const DT_END_ELLIPSIS: UINT = 0x8000;
const DT_EDITCONTROL: UINT = 0x2000;

const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
const DWMWA_BORDER_COLOR: DWORD = 34;
const DWMWCP_ROUND: DWORD = 2;

const GWLP_USERDATA: INT = -21;
const TIMER_REFRESH: UINT_PTR = 1;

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
        Self { left, top, right, bottom }
    }

    const fn width(&self) -> LONG {
        self.right - self.left
    }

    const fn height(&self) -> LONG {
        self.bottom - self.top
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
// Win32 FFI declarations (user32 / gdi32 / dwmapi / kernel32)
// ---------------------------------------------------------------------------

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: LPCWSTR) -> HMODULE;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
    fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: LPCWSTR,
        lpWindowName: LPCWSTR,
        dwStyle: DWORD,
        X: INT,
        Y: INT,
        nWidth: INT,
        nHeight: INT,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *mut core::ffi::c_void,
    ) -> HWND;
    fn DefWindowProcW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn ShowWindow(hWnd: HWND, nCmdShow: INT) -> BOOL;
    fn UpdateWindow(hWnd: HWND) -> BOOL;
    fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    fn SetWindowPos(
        hWnd: HWND,
        hWndInsertAfter: HWND,
        X: INT,
        Y: INT,
        cx: INT,
        cy: INT,
        uFlags: UINT,
    ) -> BOOL;
    fn FindWindowW(lpClassName: LPCWSTR, lpWindowName: LPCWSTR) -> HWND;
    fn PostMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    fn PostQuitMessage(nExitCode: INT);
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn FillRect(hDC: HDC, lprc: *const RECT, hbr: HBRUSH) -> INT;
    fn DrawTextW(
        hdc: HDC,
        lpchText: LPCWSTR,
        cchText: INT,
        lprc: *mut RECT,
        format: UINT,
    ) -> INT;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: LPCWSTR) -> HCURSOR;
    fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    fn SystemParametersInfoW(
        uiAction: UINT,
        uiParam: UINT,
        pvParam: *mut core::ffi::c_void,
        fWinIni: UINT,
    ) -> BOOL;
    fn SetTimer(hWnd: HWND, nIDEvent: UINT_PTR, uElapse: UINT, lpTimerFunc: *const core::ffi::c_void) -> UINT_PTR;
    fn KillTimer(hWnd: HWND, uIDEvent: UINT_PTR) -> BOOL;
    fn SetWindowLongPtrW(hWnd: HWND, nIndex: INT, dwNewLong: LONG_PTR) -> LONG_PTR;
    fn GetWindowLongPtrW(hWnd: HWND, nIndex: INT) -> LONG_PTR;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn CreateCompatibleBitmap(hdc: HDC, cx: INT, cy: INT) -> HBITMAP;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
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
    fn SetBkMode(hdc: HDC, mode: INT) -> INT;
    fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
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
    fn IntersectClipRect(hdc: HDC, left: INT, top: INT, right: INT, bottom: INT) -> INT;
    fn SaveDC(hdc: HDC) -> INT;
    fn RestoreDC(hdc: HDC, nSavedDC: INT) -> BOOL;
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
    ) -> LONG;
}

// ---------------------------------------------------------------------------
// Utility helpers
// ---------------------------------------------------------------------------

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn wide_chars(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().collect()
}

const fn loword(v: usize) -> u16 {
    (v & 0xFFFF) as u16
}

const fn get_x_lparam(lp: LPARAM) -> i32 {
    (lp & 0xFFFF) as i16 as i32
}

const fn get_y_lparam(lp: LPARAM) -> i32 {
    ((lp >> 16) & 0xFFFF) as i16 as i32
}

const fn get_wheel_delta(wp: WPARAM) -> i16 {
    ((wp >> 16) & 0xFFFF) as u16 as i16
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn store_path() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        PathBuf::from(profile)
            .join(".config")
            .join("ferris-bar")
            .join("notifications.tsv")
    } else {
        PathBuf::from("notifications.tsv")
    }
}

// ---------------------------------------------------------------------------
// Data model & persistence (pure Rust, unit-tested)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NotifLevel {
    Info,
    Warning,
    Error,
    Success,
}

impl NotifLevel {
    fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "warn" | "warning" => Self::Warning,
            "err" | "error" | "critical" => Self::Error,
            "ok" | "success" => Self::Success,
            _ => Self::Info,
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
            Self::Success => "success",
        }
    }

    const fn accent_color(self) -> COLORREF {
        match self {
            Self::Info => COL_ACCENT,
            Self::Warning => COL_WARN,
            Self::Error => COL_ERR,
            Self::Success => COL_OK,
        }
    }

    const fn soft_bg(self) -> COLORREF {
        match self {
            Self::Info => COL_ACCENT_SOFT,
            Self::Warning => COL_WARN_SOFT,
            Self::Error => COL_ERR_SOFT,
            Self::Success => COL_OK_SOFT,
        }
    }

    const fn glyph(self) -> &'static str {
        match self {
            Self::Info => GLYPH_INFO,
            Self::Warning => GLYPH_WARNING,
            Self::Error => GLYPH_ERROR,
            Self::Success => GLYPH_SUCCESS,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct NotifItem {
    id: u64,
    timestamp_secs: u64,
    level: NotifLevel,
    title: String,
    message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct NotifStore {
    dnd: bool,
    items: Vec<NotifItem>,
}

fn escape_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

impl NotifStore {
    fn parse(raw: &str) -> Self {
        let mut store = Self::default();
        for line in raw.lines() {
            let line = line.trim_end_matches('\r');
            if line.is_empty() {
                continue;
            }
            if let Some(val) = line.strip_prefix("#dnd=") {
                store.dnd = matches!(val.trim(), "1" | "true" | "on");
                continue;
            }
            if line.starts_with('#') {
                continue;
            }
            let mut parts = line.splitn(5, '\t');
            let Some(id_s) = parts.next() else { continue };
            let Some(ts_s) = parts.next() else { continue };
            let Some(level_s) = parts.next() else { continue };
            let Some(title_s) = parts.next() else { continue };
            let msg_s = parts.next().unwrap_or("");
            let Ok(id) = id_s.parse::<u64>() else { continue };
            let Ok(ts) = ts_s.parse::<u64>() else { continue };
            let title = unescape_field(title_s);
            let safe_title = if title.trim().is_empty() {
                "Powiadomienie".to_string()
            } else {
                title
            };
            store.items.push(NotifItem {
                id,
                timestamp_secs: ts,
                level: NotifLevel::parse(level_s),
                title: safe_title,
                message: unescape_field(msg_s),
            });
            if store.items.len() >= MAX_HISTORY_ITEMS {
                break;
            }
        }
        store
    }

    fn serialize(&self) -> String {
        let mut out = String::new();
        out.push_str(if self.dnd { "#dnd=1\n" } else { "#dnd=0\n" });
        for item in self.items.iter().take(MAX_HISTORY_ITEMS) {
            out.push_str(&item.id.to_string());
            out.push('\t');
            out.push_str(&item.timestamp_secs.to_string());
            out.push('\t');
            out.push_str(item.level.as_str());
            out.push('\t');
            out.push_str(&escape_field(&item.title));
            out.push('\t');
            out.push_str(&escape_field(&item.message));
            out.push('\n');
        }
        out
    }

    fn load_from(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(raw) => Self::parse(&raw),
            Err(_) => Self::default(),
        }
    }

    fn save_to(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path, self.serialize());
    }

    fn push(&mut self, title: &str, message: &str, level: &str, now_secs: u64) {
        let next_id = self.items.iter().map(|it| it.id).max().unwrap_or(0) + 1;
        let safe_title = if title.trim().is_empty() {
            "Powiadomienie".to_string()
        } else {
            title.trim().to_string()
        };
        self.items.insert(
            0,
            NotifItem {
                id: next_id,
                timestamp_secs: now_secs,
                level: NotifLevel::parse(level),
                title: safe_title,
                message: message.trim().to_string(),
            },
        );
        self.items.truncate(MAX_HISTORY_ITEMS);
    }

    fn dismiss(&mut self, id: u64) -> bool {
        if let Some(pos) = self.items.iter().position(|it| it.id == id) {
            self.items.remove(pos);
            true
        } else {
            false
        }
    }

    fn clear(&mut self) {
        self.items.clear();
    }
}

fn format_relative_time(timestamp_secs: u64, now_secs: u64) -> String {
    let diff = now_secs.saturating_sub(timestamp_secs);
    if diff < 45 {
        return "przed chwilą".to_string();
    }
    if diff < 3600 {
        let mins = (diff / 60).max(1);
        return format!("{mins} min temu");
    }
    if diff < 86_400 {
        let hours = (diff / 3600).max(1);
        return format!("{hours} godz. temu");
    }
    let days = diff / 86_400;
    if days == 1 {
        "wczoraj".to_string()
    } else {
        format!("{days} dni temu")
    }
}

// ---------------------------------------------------------------------------
// CLI handling
// ---------------------------------------------------------------------------

#[derive(Debug, PartialEq, Eq)]
enum CliAction {
    ShowPopup,
    Push { title: String, message: String, level: String },
    Clear,
    SetDnd(Option<bool>),
    ToggleDnd,
}

fn parse_cli(args: &[String]) -> CliAction {
    if args.is_empty() {
        return CliAction::ShowPopup;
    }
    match args[0].as_str() {
        "--push" => {
            let title = args.get(1).cloned().unwrap_or_default();
            let message = args.get(2).cloned().unwrap_or_default();
            let level = args.get(3).cloned().unwrap_or_else(|| "info".to_string());
            CliAction::Push { title, message, level }
        }
        "--clear" => CliAction::Clear,
        "--dnd" => match args.get(1).map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("on" | "1" | "true") => CliAction::SetDnd(Some(true)),
            Some("off" | "0" | "false") => CliAction::SetDnd(Some(false)),
            Some("toggle") | None => CliAction::ToggleDnd,
            Some(_) => CliAction::SetDnd(None),
        },
        _ => CliAction::ShowPopup,
    }
}

// ---------------------------------------------------------------------------
// Hit zones & layout
// ---------------------------------------------------------------------------

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum HitZone {
    None,
    ClearBtn,
    DndBtn,
    Dismiss(u64),
    Card(u64),
}

#[derive(Clone, Debug)]
struct CardLayout {
    id: u64,
    card_rc: RECT,
    dismiss_rc: RECT,
}

#[derive(Clone, Debug, Default)]
struct Layout {
    clear_rc: RECT,
    dnd_rc: RECT,
    dnd_banner_rc: RECT,
    divider_y: i32,
    list_viewport: RECT,
    total_list_h: i32,
    cards: Vec<CardLayout>,
    win_h: i32,
}

fn compute_window_height(dnd: bool, total_list_h: i32, has_items: bool) -> i32 {
    let mut y = PAD_Y + HEADER_H;
    if dnd {
        y += DND_BANNER_GAP + DND_BANNER_H;
    }
    y += DIVIDER_GAP + 1 + DIVIDER_GAP;
    if has_items {
        y += total_list_h.min(MAX_LIST_H).max(CARD_MIN_H);
    } else {
        y += EMPTY_STATE_H;
    }
    y + PAD_Y
}

fn hit_test(layout: &Layout, has_items: bool, x: i32, y: i32) -> HitZone {
    if layout.dnd_rc.contains(x, y) {
        return HitZone::DndBtn;
    }
    if has_items && layout.clear_rc.contains(x, y) {
        return HitZone::ClearBtn;
    }
    if has_items && layout.list_viewport.contains(x, y) {
        for card in &layout.cards {
            if card.dismiss_rc.contains(x, y) {
                return HitZone::Dismiss(card.id);
            }
            if card.card_rc.contains(x, y) {
                return HitZone::Card(card.id);
            }
        }
    }
    HitZone::None
}

// ---------------------------------------------------------------------------
// Drawing helpers
// ---------------------------------------------------------------------------

unsafe fn fill_round_rect(dc: HDC, rc: RECT, radius: i32, fill: COLORREF, border: Option<COLORREF>) {
    let brush = CreateSolidBrush(fill);
    let pen = match border {
        Some(c) => CreatePen(PS_SOLID, 1, c),
        None => null_mut(),
    };
    let old_brush = SelectObject(dc, brush);
    let old_pen = if pen.is_null() {
        SelectObject(dc, GetStockObject(NULL_PEN))
    } else {
        SelectObject(dc, pen)
    };
    let d = radius * 2;
    RoundRect(dc, rc.left, rc.top, rc.right, rc.bottom, d, d);
    SelectObject(dc, old_pen);
    SelectObject(dc, old_brush);
    if !pen.is_null() {
        DeleteObject(pen);
    }
    DeleteObject(brush);
}

unsafe fn stroke_round_rect(dc: HDC, rc: RECT, radius: i32, border: COLORREF) {
    let pen = CreatePen(PS_SOLID, 1, border);
    let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
    let old_pen = SelectObject(dc, pen);
    let d = radius * 2;
    RoundRect(dc, rc.left, rc.top, rc.right, rc.bottom, d, d);
    SelectObject(dc, old_pen);
    SelectObject(dc, old_brush);
    DeleteObject(pen);
}

unsafe fn fill_circle(dc: HDC, cx: i32, cy: i32, r: i32, fill: COLORREF, border: Option<(COLORREF, i32)>) {
    let brush = CreateSolidBrush(fill);
    let pen = match border {
        Some((c, w)) => CreatePen(PS_SOLID, w, c),
        None => null_mut(),
    };
    let old_brush = SelectObject(dc, brush);
    let old_pen = if pen.is_null() {
        SelectObject(dc, GetStockObject(NULL_PEN))
    } else {
        SelectObject(dc, pen)
    };
    Ellipse(dc, cx - r, cy - r, cx + r, cy + r);
    SelectObject(dc, old_pen);
    SelectObject(dc, old_brush);
    if !pen.is_null() {
        DeleteObject(pen);
    }
    DeleteObject(brush);
}

unsafe fn draw_text(dc: HDC, font: HFONT, text: &str, mut rc: RECT, color: COLORREF, flags: UINT) {
    let old_font = SelectObject(dc, font);
    SetTextColor(dc, color);
    let w = wide_chars(text);
    DrawTextW(dc, w.as_ptr(), w.len() as INT, &mut rc, flags | DT_NOPREFIX);
    SelectObject(dc, old_font);
}

unsafe fn measure_wrapped_height(dc: HDC, font: HFONT, text: &str, width: i32) -> i32 {
    if text.is_empty() || width <= 0 {
        return 0;
    }
    let old_font = SelectObject(dc, font);
    let mut rc = RECT::new(0, 0, width, 0);
    let w = wide_chars(text);
    DrawTextW(
        dc,
        w.as_ptr(),
        w.len() as INT,
        &mut rc,
        DT_LEFT | DT_WORDBREAK | DT_CALCRECT | DT_NOPREFIX | DT_EDITCONTROL,
    );
    SelectObject(dc, old_font);
    rc.height().min(48) // cap at ~3 lines
}

unsafe fn make_font(height: i32, weight: INT, face: &[u16]) -> HFONT {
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
        face.as_ptr(),
    )
}

unsafe fn apply_dwm_style(hwnd: HWND) {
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

unsafe fn get_work_area() -> RECT {
    let mut wa = RECT::new(0, 0, 1920, 1040);
    let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut _ as *mut _, 0);
    wa
}

// ---------------------------------------------------------------------------
// Application state
// ---------------------------------------------------------------------------

struct AppState {
    hwnd: HWND,
    path: PathBuf,
    store: NotifStore,
    layout: Layout,
    scroll_y: i32,
    hover: HitZone,
    pressed: HitZone,
    tracking_mouse: bool,
    width: i32,
    height: i32,
    // Cached double buffer (mem_dc, mem_bmp)
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    buf_w: i32,
    buf_h: i32,
    // Cached fonts
    font_title: HFONT,
    font_badge: HFONT,
    font_btn: HFONT,
    font_card_title: HFONT,
    font_card_msg: HFONT,
    font_card_time: HFONT,
    font_empty_title: HFONT,
    font_empty_sub: HFONT,
    font_icon_sm: HFONT,
    font_icon_md: HFONT,
    font_icon_lg: HFONT,
}

impl AppState {
    unsafe fn new(path: PathBuf, store: NotifStore) -> Self {
        let segoe = wide("Segoe UI");
        let icons = wide("Segoe Fluent Icons");
        Self {
            hwnd: null_mut(),
            path,
            store,
            layout: Layout::default(),
            scroll_y: 0,
            hover: HitZone::None,
            pressed: HitZone::None,
            tracking_mouse: false,
            width: PANEL_W,
            height: 280,
            mem_dc: null_mut(),
            mem_bmp: null_mut(),
            old_bmp: null_mut(),
            buf_w: 0,
            buf_h: 0,
            font_title: make_font(-16, FW_SEMIBOLD, &segoe),
            font_badge: make_font(-11, FW_SEMIBOLD, &segoe),
            font_btn: make_font(-11, FW_SEMIBOLD, &segoe),
            font_card_title: make_font(-13, FW_SEMIBOLD, &segoe),
            font_card_msg: make_font(-12, FW_NORMAL, &segoe),
            font_card_time: make_font(-11, FW_NORMAL, &segoe),
            font_empty_title: make_font(-14, FW_SEMIBOLD, &segoe),
            font_empty_sub: make_font(-12, FW_NORMAL, &segoe),
            font_icon_sm: make_font(-11, FW_NORMAL, &icons),
            font_icon_md: make_font(-13, FW_MEDIUM, &icons),
            font_icon_lg: make_font(-22, FW_NORMAL, &icons),
        }
    }

    unsafe fn destroy_backbuffer(&mut self) {
        if !self.mem_dc.is_null() {
            if !self.old_bmp.is_null() {
                SelectObject(self.mem_dc, self.old_bmp);
                self.old_bmp = null_mut();
            }
            if !self.mem_bmp.is_null() {
                DeleteObject(self.mem_bmp);
                self.mem_bmp = null_mut();
            }
            DeleteDC(self.mem_dc);
            self.mem_dc = null_mut();
            self.buf_w = 0;
            self.buf_h = 0;
        }
    }

    unsafe fn ensure_backbuffer(&mut self, hdc: HDC, w: i32, h: i32) {
        if !self.mem_dc.is_null() && self.buf_w == w && self.buf_h == h {
            return;
        }
        self.destroy_backbuffer();
        let mem_dc = CreateCompatibleDC(hdc);
        let mem_bmp = CreateCompatibleBitmap(hdc, w.max(1), h.max(1));
        let old_bmp = SelectObject(mem_dc, mem_bmp);
        self.mem_dc = mem_dc;
        self.mem_bmp = mem_bmp;
        self.old_bmp = old_bmp;
        self.buf_w = w;
        self.buf_h = h;
    }

    unsafe fn compute_layout(&mut self, dc: HDC) {
        let mut lay = Layout::default();
        let header_y = PAD_Y;
        let right_edge = PANEL_W - PAD_X;

        // DND toggle pill (rightmost)
        let dnd_w = 88;
        let dnd_h = 26;
        let dnd_top = header_y + (HEADER_H - dnd_h) / 2;
        lay.dnd_rc = RECT::new(right_edge - dnd_w, dnd_top, right_edge, dnd_top + dnd_h);

        // Clear pill ("Wyczyść") to the left of DND
        let clear_w = 82;
        let clear_h = 26;
        let clear_right = lay.dnd_rc.left - 7;
        lay.clear_rc = RECT::new(clear_right - clear_w, dnd_top, clear_right, dnd_top + clear_h);

        let mut y = header_y + HEADER_H;
        if self.store.dnd {
            y += DND_BANNER_GAP;
            lay.dnd_banner_rc = RECT::new(PAD_X, y, right_edge, y + DND_BANNER_H);
            y += DND_BANNER_H;
        }

        y += DIVIDER_GAP;
        lay.divider_y = y;
        y += 1 + DIVIDER_GAP;

        let list_top = y;
        let has_items = !self.store.items.is_empty();

        if has_items {
            // Measure cards
            let needs_scrollbar_guess = self.store.items.len() > 5;
            let card_right = if needs_scrollbar_guess {
                right_edge - 9
            } else {
                right_edge
            };
            let card_w = card_right - PAD_X;
            let text_w = (card_w - 10 - 3 - 9 - 26 - 10 - 28 - 8).max(80);

            let mut cur_y = 0;
            let mut heights = Vec::with_capacity(self.store.items.len());
            for item in &self.store.items {
                let msg_h = measure_wrapped_height(dc, self.font_card_msg, &item.message, text_w);
                let msg_gap = if msg_h > 0 { 2 } else { 0 };
                let inner_h = 18 + msg_gap + msg_h + 4 + 14;
                let h = (inner_h + CARD_PAD_Y * 2).max(CARD_MIN_H);
                heights.push(h);
                cur_y += h + CARD_GAP;
            }
            if cur_y > 0 {
                cur_y -= CARD_GAP;
            }
            lay.total_list_h = cur_y;

            let max_scroll = (lay.total_list_h - MAX_LIST_H).max(0);
            if self.scroll_y > max_scroll {
                self.scroll_y = max_scroll;
            }
            if self.scroll_y < 0 {
                self.scroll_y = 0;
            }

            let vis_h = lay.total_list_h.min(MAX_LIST_H).max(CARD_MIN_H);
            lay.list_viewport = RECT::new(PAD_X, list_top, right_edge, list_top + vis_h);

            let actual_right = if lay.total_list_h > MAX_LIST_H {
                right_edge - 9
            } else {
                right_edge
            };

            let mut cy = list_top - self.scroll_y;
            for (item, h) in self.store.items.iter().zip(heights.into_iter()) {
                let card_rc = RECT::new(PAD_X, cy, actual_right, cy + h);
                let dismiss_rc = RECT::new(actual_right - 31, cy + 8, actual_right - 7, cy + 32);
                lay.cards.push(CardLayout {
                    id: item.id,
                    card_rc,
                    dismiss_rc,
                });
                cy += h + CARD_GAP;
            }
        } else {
            self.scroll_y = 0;
            lay.list_viewport = RECT::new(PAD_X, list_top, right_edge, list_top + EMPTY_STATE_H);
        }

        lay.win_h = compute_window_height(self.store.dnd, lay.total_list_h, has_items);
        self.layout = lay;
    }

    unsafe fn sync_window_size(&mut self) {
        if self.hwnd.is_null() {
            return;
        }
        let target_h = self.layout.win_h;
        if target_h != self.height && target_h > 0 {
            self.height = target_h;
            let wa = get_work_area();
            let x = wa.right - self.width - SCREEN_EDGE_GAP;
            let y = wa.bottom - self.height - SCREEN_EDGE_GAP;
            SetWindowPos(
                self.hwnd,
                null_mut(),
                x,
                y,
                self.width,
                self.height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    unsafe fn paint(&mut self, hdc: HDC) {
        let mut rc = RECT::default();
        GetClientRect(self.hwnd, &mut rc);
        let w = rc.width().max(1);
        let h = rc.height().max(1);

        self.ensure_backbuffer(hdc, w, h);
        let dc = self.mem_dc;
        SetBkMode(dc, TRANSPARENT);

        self.compute_layout(dc);
        if self.layout.win_h != self.height {
            self.sync_window_size();
            let mut rc2 = RECT::default();
            GetClientRect(self.hwnd, &mut rc2);
            let w2 = rc2.width().max(1);
            let h2 = rc2.height().max(1);
            self.ensure_backbuffer(hdc, w2, h2);
        }

        let dc = self.mem_dc;
        let full_rc = RECT::new(0, 0, self.buf_w, self.buf_h);
        let bg_brush = CreateSolidBrush(COL_BG);
        FillRect(dc, &full_rc, bg_brush);
        DeleteObject(bg_brush);

        // Header: Title + count badge
        let header_y = PAD_Y;
        let title_rc = RECT::new(PAD_X, header_y, PAD_X + 122, header_y + HEADER_H);
        draw_text(
            dc,
            self.font_title,
            "Powiadomienia",
            title_rc,
            COL_TEXT_BRIGHT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let count = self.store.items.len();
        if count > 0 {
            let badge_txt = count.to_string();
            let bw = if count >= 10 { 28 } else { 22 };
            let bh = 18;
            let by = header_y + (HEADER_H - bh) / 2 + 1;
            let bx = PAD_X + 118;
            let badge_rc = RECT::new(bx, by, bx + bw, by + bh);
            fill_round_rect(dc, badge_rc, 9, COL_ACCENT_SOFT, Some(COL_ACCENT_BORDER));
            draw_text(
                dc,
                self.font_badge,
                &badge_txt,
                badge_rc,
                COL_ACCENT_TEXT,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }

        // Clear button ("Wyczyść")
        let has_items = count > 0;
        let clear_hover = has_items && self.hover == HitZone::ClearBtn;
        let clear_bg = if clear_hover { COL_SURFACE_HOVER } else { COL_SURFACE };
        let clear_border = if clear_hover { COL_ACCENT_BORDER } else { COL_BORDER };
        let clear_fg = if !has_items {
            COL_TEXT_DIM
        } else if clear_hover {
            COL_ACCENT_TEXT
        } else {
            COL_TEXT_SUBTLE
        };
        fill_round_rect(dc, self.layout.clear_rc, 12, clear_bg, Some(clear_border));
        draw_text(
            dc,
            self.font_icon_sm,
            GLYPH_DELETE,
            RECT::new(
                self.layout.clear_rc.left + 9,
                self.layout.clear_rc.top,
                self.layout.clear_rc.left + 25,
                self.layout.clear_rc.bottom,
            ),
            clear_fg,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            dc,
            self.font_btn,
            "Wyczyść",
            RECT::new(
                self.layout.clear_rc.left + 25,
                self.layout.clear_rc.top,
                self.layout.clear_rc.right - 7,
                self.layout.clear_rc.bottom,
            ),
            clear_fg,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        // DND toggle pill
        let dnd_hover = self.hover == HitZone::DndBtn;
        let dnd_bg = if dnd_hover { COL_SURFACE_HOVER } else { COL_SURFACE };
        let dnd_border = if dnd_hover { COL_BORDER_HOVER } else { COL_BORDER };
        let dnd_fg = if self.store.dnd { COL_ACCENT_TEXT } else { COL_TEXT_SUBTLE };
        let dnd_icon_fg = if self.store.dnd { COL_ACCENT_TEXT } else { COL_TEXT_MUTED };

        fill_round_rect(dc, self.layout.dnd_rc, 12, dnd_bg, Some(dnd_border));
        draw_text(
            dc,
            self.font_icon_sm,
            GLYPH_MOON,
            RECT::new(
                self.layout.dnd_rc.left + 8,
                self.layout.dnd_rc.top,
                self.layout.dnd_rc.left + 23,
                self.layout.dnd_rc.bottom,
            ),
            dnd_icon_fg,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            dc,
            self.font_btn,
            "DND",
            RECT::new(
                self.layout.dnd_rc.left + 24,
                self.layout.dnd_rc.top,
                self.layout.dnd_rc.left + 54,
                self.layout.dnd_rc.bottom,
            ),
            dnd_fg,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        // Switch track & thumb inside DND pill
        let track_r = self.layout.dnd_rc.right - 6;
        let track_l = track_r - 26;
        let track_cy = (self.layout.dnd_rc.top + self.layout.dnd_rc.bottom) / 2;
        let track_rc = RECT::new(track_l, track_cy - 7, track_r, track_cy + 7);
        let track_col = if self.store.dnd { COL_ACCENT } else { COL_SWITCH_OFF };
        fill_round_rect(dc, track_rc, 7, track_col, None);
        let thumb_cx = if self.store.dnd { track_r - 7 } else { track_l + 7 };
        fill_circle(dc, thumb_cx, track_cy, 5, COL_WHITE, None);

        // DND status banner
        if self.store.dnd {
            let brc = self.layout.dnd_banner_rc;
            fill_round_rect(dc, brc, 9, COL_ACCENT_SOFT, Some(COL_ACCENT_BORDER));
            draw_text(
                dc,
                self.font_icon_sm,
                GLYPH_MOON,
                RECT::new(brc.left + 10, brc.top, brc.left + 26, brc.bottom),
                COL_ACCENT_TEXT,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            draw_text(
                dc,
                self.font_card_msg,
                "Tryb „Nie przeszkadzać” aktywny",
                RECT::new(brc.left + 30, brc.top, brc.right - 10, brc.bottom),
                COL_ACCENT_TEXT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }

        // Hairline divider
        let div_brush = CreateSolidBrush(COL_BORDER);
        let div_rc = RECT::new(PAD_X, self.layout.divider_y, PANEL_W - PAD_X, self.layout.divider_y + 1);
        FillRect(dc, &div_rc, div_brush);
        DeleteObject(div_brush);

        // Content: empty state or notification cards
        if !has_items {
            self.paint_empty_state(dc);
        } else {
            self.paint_cards(dc);
        }

        // Subtle outer border matching DWM rounded frame
        stroke_round_rect(dc, RECT::new(0, 0, self.buf_w, self.buf_h), 8, COL_BORDER);

        BitBlt(hdc, 0, 0, self.buf_w, self.buf_h, dc, 0, 0, SRCCOPY);
    }

    unsafe fn paint_empty_state(&self, dc: HDC) {
        let vp = self.layout.list_viewport;
        let cx = (vp.left + vp.right) / 2;
        let emblem_cy = vp.top + 62;

        // Layered Fluent emblem: outer halo + inner disc + bell + accent dot
        fill_circle(dc, cx, emblem_cy, 36, COL_ACCENT_SOFT, Some((COL_ACCENT_BORDER, 1)));
        fill_circle(dc, cx, emblem_cy, 25, COL_SURFACE, Some((COL_BORDER, 1)));
        draw_text(
            dc,
            self.font_icon_lg,
            GLYPH_BELL,
            RECT::new(cx - 20, emblem_cy - 20, cx + 20, emblem_cy + 20),
            COL_ACCENT_TEXT,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        fill_circle(dc, cx + 20, emblem_cy - 20, 5, COL_ACCENT, Some((COL_BG, 2)));

        draw_text(
            dc,
            self.font_empty_title,
            "Brak powiadomień",
            RECT::new(vp.left, emblem_cy + 46, vp.right, emblem_cy + 68),
            COL_TEXT_BRIGHT,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            dc,
            self.font_empty_sub,
            "Wszystkie alerty systemowe pojawią się tutaj",
            RECT::new(vp.left, emblem_cy + 70, vp.right, emblem_cy + 90),
            COL_TEXT_MUTED,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }

    unsafe fn paint_cards(&self, dc: HDC) {
        let vp = self.layout.list_viewport;
        let now = now_unix_secs();

        let saved = SaveDC(dc);
        IntersectClipRect(dc, vp.left, vp.top, vp.right, vp.bottom);

        for (item, cl) in self.store.items.iter().zip(self.layout.cards.iter()) {
            let rc = cl.card_rc;
            if rc.bottom < vp.top || rc.top > vp.bottom {
                continue;
            }
            let is_card_hover = matches!(self.hover, HitZone::Card(id) | HitZone::Dismiss(id) if id == item.id);
            let is_dismiss_hover = self.hover == HitZone::Dismiss(item.id);

            let card_bg = if is_card_hover { COL_SURFACE_HOVER } else { COL_SURFACE };
            let card_border = if is_card_hover { COL_BORDER_HOVER } else { COL_BORDER };
            fill_round_rect(dc, rc, 10, card_bg, Some(card_border));

            // Left accent indicator pill
            let lvl_col = item.level.accent_color();
            let pill_rc = RECT::new(rc.left + 9, rc.top + 11, rc.left + 12, rc.bottom - 11);
            fill_round_rect(dc, pill_rc, 2, lvl_col, None);

            // Icon badge circle
            let icon_cx = rc.left + 34;
            let icon_cy = rc.top + 23;
            fill_circle(dc, icon_cx, icon_cy, 13, item.level.soft_bg(), Some((lvl_col, 1)));
            draw_text(
                dc,
                self.font_icon_md,
                item.level.glyph(),
                RECT::new(icon_cx - 12, icon_cy - 12, icon_cx + 12, icon_cy + 12),
                lvl_col,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            // Text area
            let tx_l = rc.left + 56;
            let tx_r = cl.dismiss_rc.left - 6;
            let mut ty = rc.top + CARD_PAD_Y;

            draw_text(
                dc,
                self.font_card_title,
                &item.title,
                RECT::new(tx_l, ty, tx_r, ty + 18),
                COL_TEXT_BRIGHT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            ty += 18;

            if !item.message.is_empty() {
                ty += 2;
                let msg_h = measure_wrapped_height(dc, self.font_card_msg, &item.message, tx_r - tx_l);
                draw_text(
                    dc,
                    self.font_card_msg,
                    &item.message,
                    RECT::new(tx_l, ty, tx_r, ty + msg_h),
                    COL_TEXT_SUBTLE,
                    DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS,
                );
                ty += msg_h;
            }

            ty += 4;
            let rel = format_relative_time(item.timestamp_secs, now);
            draw_text(
                dc,
                self.font_card_time,
                &rel,
                RECT::new(tx_l, ty, tx_r, ty + 14),
                COL_TEXT_MUTED,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );

            // Dismiss × button
            let drc = cl.dismiss_rc;
            if is_dismiss_hover {
                fill_round_rect(dc, drc, 12, COL_BORDER_HOVER, Some(COL_TEXT_DIM));
            }
            let x_col = if is_dismiss_hover {
                COL_TEXT_BRIGHT
            } else if is_card_hover {
                COL_TEXT_SUBTLE
            } else {
                COL_TEXT_MUTED
            };
            draw_text(
                dc,
                self.font_icon_sm,
                GLYPH_CLOSE,
                drc,
                x_col,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }

        // Sleek scrollbar thumb when overflowing
        if self.layout.total_list_h > vp.height() {
            let max_scroll = (self.layout.total_list_h - vp.height()).max(1);
            let track_h = vp.height();
            let thumb_h = ((track_h as i64 * track_h as i64) / self.layout.total_list_h.max(1) as i64)
                .max(24) as i32;
            let thumb_y = vp.top + ((track_h - thumb_h) as i64 * self.scroll_y as i64 / max_scroll as i64) as i32;
            let sb_rc = RECT::new(vp.right - 4, thumb_y, vp.right, thumb_y + thumb_h);
            fill_round_rect(dc, sb_rc, 2, COL_SCROLL_THUMB, None);
        }

        RestoreDC(dc, saved);
    }

    unsafe fn handle_click(&mut self, zone: HitZone) {
        match zone {
            HitZone::DndBtn => {
                self.store.dnd = !self.store.dnd;
                self.store.save_to(&self.path);
                self.invalidate();
            }
            HitZone::ClearBtn => {
                if !self.store.items.is_empty() {
                    self.store.clear();
                    self.scroll_y = 0;
                    self.store.save_to(&self.path);
                    self.invalidate();
                }
            }
            HitZone::Dismiss(id) => {
                if self.store.dismiss(id) {
                    self.store.save_to(&self.path);
                    self.invalidate();
                }
            }
            HitZone::Card(_) | HitZone::None => {}
        }
    }

    unsafe fn invalidate(&self) {
        if !self.hwnd.is_null() {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        unsafe {
            self.destroy_backbuffer();
            for f in [
                self.font_title,
                self.font_badge,
                self.font_btn,
                self.font_card_title,
                self.font_card_msg,
                self.font_card_time,
                self.font_empty_title,
                self.font_empty_sub,
                self.font_icon_sm,
                self.font_icon_md,
                self.font_icon_lg,
            ] {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Window procedure
// ---------------------------------------------------------------------------

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_CREATE {
        let cs = lp as *const *mut AppState;
        if !cs.is_null() {
            let state = *cs;
            if !state.is_null() {
                (*state).hwnd = hwnd;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as LONG_PTR);
            }
        }
        return 0;
    }

    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if state_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let state = &mut *state_ptr;

    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !hdc.is_null() {
                state.paint(hdc);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_SIZE => {
            state.invalidate();
            0
        }
        WM_SETCURSOR => {
            if loword(lp as usize) as LRESULT == HTCLIENT {
                let hand = !matches!(state.hover, HitZone::None | HitZone::Card(_));
                SetCursor(LoadCursorW(null_mut(), if hand { IDC_HAND } else { IDC_ARROW }));
                return 1;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_MOUSEMOVE => {
            if !state.tracking_mouse {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as DWORD,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
                state.tracking_mouse = true;
            }
            let x = get_x_lparam(lp);
            let y = get_y_lparam(lp);
            let hit = hit_test(&state.layout, !state.store.items.is_empty(), x, y);
            if hit != state.hover {
                state.hover = hit;
                state.invalidate();
            }
            0
        }
        WM_MOUSELEAVE => {
            state.tracking_mouse = false;
            if state.hover != HitZone::None {
                state.hover = HitZone::None;
                state.invalidate();
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = get_x_lparam(lp);
            let y = get_y_lparam(lp);
            state.pressed = hit_test(&state.layout, !state.store.items.is_empty(), x, y);
            0
        }
        WM_LBUTTONUP => {
            let x = get_x_lparam(lp);
            let y = get_y_lparam(lp);
            let hit = hit_test(&state.layout, !state.store.items.is_empty(), x, y);
            let pressed = state.pressed;
            state.pressed = HitZone::None;
            if hit != HitZone::None && hit == pressed {
                state.handle_click(hit);
            }
            0
        }
        WM_MOUSEWHEEL => {
            if state.layout.total_list_h > state.layout.list_viewport.height() {
                let delta = get_wheel_delta(wp) as i32;
                let max_scroll = (state.layout.total_list_h - state.layout.list_viewport.height()).max(0);
                let step = if delta > 0 { -SCROLL_STEP } else { SCROLL_STEP };
                let next = (state.scroll_y + step).clamp(0, max_scroll);
                if next != state.scroll_y {
                    state.scroll_y = next;
                    state.invalidate();
                }
            }
            0
        }
        WM_KEYDOWN => {
            if wp == VK_ESCAPE {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            0
        }
        WM_ACTIVATE => {
            if loword(wp) == WA_INACTIVE {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            0
        }
        WM_TIMER => {
            if wp == TIMER_REFRESH {
                state.invalidate();
            }
            0
        }
        WM_CLOSE => {
            KillTimer(hwnd, TIMER_REFRESH);
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = store_path();

    match parse_cli(&args) {
        CliAction::Push { title, message, level } => {
            let mut store = NotifStore::load_from(&path);
            store.push(&title, &message, &level, now_unix_secs());
            store.save_to(&path);
            return;
        }
        CliAction::Clear => {
            let mut store = NotifStore::load_from(&path);
            store.clear();
            store.save_to(&path);
            return;
        }
        CliAction::SetDnd(Some(on)) => {
            let mut store = NotifStore::load_from(&path);
            store.dnd = on;
            store.save_to(&path);
            return;
        }
        CliAction::ToggleDnd => {
            let mut store = NotifStore::load_from(&path);
            store.dnd = !store.dnd;
            store.save_to(&path);
            return;
        }
        CliAction::SetDnd(None) => return,
        CliAction::ShowPopup => {}
    }

    let class_name = wide("FerrisNotifsPopup");
    let win_title = wide("Powiadomienia");

    unsafe {
        // Single-instance toggle: close existing popup if already open
        let existing = FindWindowW(class_name.as_ptr(), null());
        if !existing.is_null() {
            PostMessageW(existing, WM_CLOSE, 0, 0);
            return;
        }

        let store = NotifStore::load_from(&path);
        let init_h = compute_window_height(store.dnd, (store.items.len() as i32) * 74, !store.items.is_empty());

        let hinstance = GetModuleHandleW(null());
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };
        if RegisterClassExW(&wc) == 0 {
            return;
        }

        let mut state = Box::new(AppState::new(path, store));
        state.height = init_h;

        let wa = get_work_area();
        let x = wa.right - PANEL_W - SCREEN_EDGE_GAP;
        let y = wa.bottom - init_h - SCREEN_EDGE_GAP;

        let state_raw: *mut AppState = &mut *state;
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            win_title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            x,
            y,
            PANEL_W,
            init_h,
            null_mut(),
            null_mut(),
            hinstance,
            state_raw as *mut _,
        );
        if hwnd.is_null() {
            return;
        }

        apply_dwm_style(hwnd);
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
        SetTimer(hwnd, TIMER_REFRESH, 30_000, null());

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
    fn test_escape_unescape_roundtrip() {
        let original = "Line 1\twith tab\nLine 2\r\nC:\\ferris\\bar";
        let escaped = escape_field(original);
        assert!(!escaped.contains('\t'));
        assert!(!escaped.contains('\n'));
        assert!(!escaped.contains('\r'));
        assert_eq!(unescape_field(&escaped), original);
    }

    #[test]
    fn test_level_parse_variants() {
        assert_eq!(NotifLevel::parse("warn"), NotifLevel::Warning);
        assert_eq!(NotifLevel::parse("WARNING"), NotifLevel::Warning);
        assert_eq!(NotifLevel::parse("err"), NotifLevel::Error);
        assert_eq!(NotifLevel::parse("critical"), NotifLevel::Error);
        assert_eq!(NotifLevel::parse("ok"), NotifLevel::Success);
        assert_eq!(NotifLevel::parse("Success"), NotifLevel::Success);
        assert_eq!(NotifLevel::parse(""), NotifLevel::Info);
        assert_eq!(NotifLevel::parse("unknown"), NotifLevel::Info);
    }

    #[test]
    fn test_store_serialize_parse_roundtrip() {
        let mut store = NotifStore::default();
        store.dnd = true;
        store.push("Build OK", "ferris-notifs.exe\nReady", "success", 1_700_000_010);
        store.push("Uwaga\tTest", "Sprawdź konfigurację", "warn", 1_700_000_020);

        let serialized = store.serialize();
        let parsed = NotifStore::parse(&serialized);
        assert_eq!(parsed.dnd, true);
        assert_eq!(parsed.items.len(), 2);
        assert_eq!(parsed.items[0].title, "Uwaga\tTest");
        assert_eq!(parsed.items[0].level, NotifLevel::Warning);
        assert_eq!(parsed.items[1].message, "ferris-notifs.exe\nReady");
        assert_eq!(parsed.items[1].level, NotifLevel::Success);
    }

    #[test]
    fn test_store_caps_at_max_history() {
        let mut store = NotifStore::default();
        for i in 0..70 {
            store.push(&format!("T{i}"), "msg", "info", 100 + i);
        }
        assert_eq!(store.items.len(), MAX_HISTORY_ITEMS);
        assert_eq!(store.items[0].title, "T69");
        assert_eq!(store.items[MAX_HISTORY_ITEMS - 1].title, "T20");
    }

    #[test]
    fn test_store_dismiss_and_clear() {
        let mut store = NotifStore::default();
        store.push("One", "m1", "info", 10);
        store.push("Two", "m2", "error", 20);
        let id = store.items[0].id;
        assert!(store.dismiss(id));
        assert!(!store.dismiss(9999));
        assert_eq!(store.items.len(), 1);
        store.clear();
        assert!(store.items.is_empty());
    }

    #[test]
    fn test_format_relative_time_polish() {
        assert_eq!(format_relative_time(1000, 1020), "przed chwilą");
        assert_eq!(format_relative_time(1000, 1060), "1 min temu");
        assert_eq!(format_relative_time(1000, 1300), "5 min temu");
        assert_eq!(format_relative_time(1000, 4600), "1 godz. temu");
        assert_eq!(format_relative_time(1000, 87_400), "wczoraj");
        assert_eq!(format_relative_time(1000, 1000 + 3 * 86_400), "3 dni temu");
    }

    #[test]
    fn test_parse_cli_actions() {
        assert_eq!(parse_cli(&[]), CliAction::ShowPopup);
        assert_eq!(parse_cli(&["--clear".into()]), CliAction::Clear);
        assert_eq!(parse_cli(&["--dnd".into(), "on".into()]), CliAction::SetDnd(Some(true)));
        assert_eq!(parse_cli(&["--dnd".into(), "off".into()]), CliAction::SetDnd(Some(false)));
        assert_eq!(parse_cli(&["--dnd".into()]), CliAction::ToggleDnd);
        assert_eq!(
            parse_cli(&["--push".into(), "Hello".into(), "World".into(), "warn".into()]),
            CliAction::Push {
                title: "Hello".into(),
                message: "World".into(),
                level: "warn".into(),
            }
        );
    }

    #[test]
    fn test_layout_height_and_hit_test() {
        let h_empty = compute_window_height(false, 0, false);
        let h_empty_dnd = compute_window_height(true, 0, false);
        assert_eq!(h_empty_dnd - h_empty, DND_BANNER_GAP + DND_BANNER_H);

        let h_many = compute_window_height(false, 900, true);
        let h_clamped = compute_window_height(false, MAX_LIST_H, true);
        assert_eq!(h_many, h_clamped);

        let lay = Layout {
            clear_rc: RECT::new(100, 10, 180, 36),
            dnd_rc: RECT::new(190, 10, 280, 36),
            list_viewport: RECT::new(16, 60, 368, 300),
            cards: vec![CardLayout {
                id: 7,
                card_rc: RECT::new(16, 60, 368, 120),
                dismiss_rc: RECT::new(330, 68, 354, 92),
            }],
            ..Layout::default()
        };
        assert_eq!(hit_test(&lay, false, 120, 20), HitZone::None);
        assert_eq!(hit_test(&lay, true, 120, 20), HitZone::ClearBtn);
        assert_eq!(hit_test(&lay, false, 220, 20), HitZone::DndBtn);
        assert_eq!(hit_test(&lay, true, 340, 80), HitZone::Dismiss(7));
        assert_eq!(hit_test(&lay, true, 50, 80), HitZone::Card(7));
    }
}
