#![windows_subsystem = "windows"]
#![allow(
    non_snake_case,
    non_camel_case_types,
    dead_code,
    clippy::upper_case_acronyms
)]

use std::env;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicI32, Ordering};

// ============================================================================
// Pure Rust CLI parsing & formatting (unit tested)
// ============================================================================

#[derive(Debug, PartialEq, Eq, Clone)]
enum CliAction {
    Demo,
    Elevate { program: String, args: Vec<String> },
    MissingArgs,
}

fn parse_cli_args<I, S>(iter: I) -> CliAction
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut items: Vec<String> = iter.into_iter().map(Into::into).collect();
    if items.is_empty() {
        return CliAction::MissingArgs;
    }
    if items.len() == 1 && items[0] == "--demo" {
        return CliAction::Demo;
    }
    if items[0] == "--demo" {
        return CliAction::Demo;
    }
    let program = items.remove(0);
    if program.trim().is_empty() {
        return CliAction::MissingArgs;
    }
    CliAction::Elevate {
        program,
        args: items,
    }
}

/// Quotes a single Windows command-line argument following CommandLineToArgvW rules.
fn quote_win32_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.chars().any(|c| c == ' ' || c == '\t' || c == '"' || c == '\n') {
        return arg.to_string();
    }

    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut backslashes = 0usize;

    for ch in arg.chars() {
        if ch == '\\' {
            backslashes += 1;
        } else if ch == '"' {
            for _ in 0..(backslashes * 2 + 1) {
                out.push('\\');
            }
            out.push('"');
            backslashes = 0;
        } else {
            for _ in 0..backslashes {
                out.push('\\');
            }
            backslashes = 0;
            out.push(ch);
        }
    }

    for _ in 0..(backslashes * 2) {
        out.push('\\');
    }
    out.push('"');
    out
}

fn format_command_line_args(args: &[String]) -> String {
    args.iter()
        .map(|a| quote_win32_arg(a))
        .collect::<Vec<_>>()
        .join(" ")
}

fn extract_display_name(program: &str) -> String {
    let trimmed = program.trim().trim_matches('"');
    trimmed
        .rsplit(['\\', '/'])
        .find(|seg| !seg.is_empty())
        .unwrap_or(trimmed)
        .to_string()
}

fn truncate_end(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    if max_chars <= 3 {
        return text.chars().take(max_chars).collect();
    }
    let prefix: String = text.chars().take(max_chars - 3).collect();
    format!("{prefix}...")
}

fn truncate_path_middle(path: &str, max_chars: usize) -> String {
    let chars: Vec<char> = path.chars().collect();
    if chars.len() <= max_chars {
        return path.to_string();
    }
    if max_chars <= 5 {
        return truncate_end(path, max_chars);
    }
    let keep = max_chars - 3;
    let head = keep / 2;
    let tail = keep - head;
    let mut out = String::with_capacity(max_chars);
    for &c in &chars[..head] {
        out.push(c);
    }
    out.push_str("...");
    for &c in &chars[chars.len() - tail..] {
        out.push(c);
    }
    out
}

fn format_args_display(args: &[String], max_chars: usize) -> String {
    if args.is_empty() {
        return "(brak argumentów)".to_string();
    }
    truncate_end(&format_command_line_args(args), max_chars)
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

// ============================================================================
// Minimal Win32 FFI bindings (user32, gdi32, shell32, dwmapi, kernel32)
// ============================================================================

type BOOL = i32;
type UINT = u32;
type DWORD = u32;
type ULONG = u32;
type WORD = u16;
type LONG = i32;
type LRESULT = isize;
type WPARAM = usize;
type LPARAM = isize;
type COLORREF = u32;
type HANDLE = *mut c_void;
type HWND = *mut c_void;
type HINSTANCE = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HBRUSH = *mut c_void;
type HMENU = *mut c_void;
type HDC = *mut c_void;
type HGDIOBJ = *mut c_void;
type HFONT = *mut c_void;
type HPEN = *mut c_void;
type HBITMAP = *mut c_void;
type HRGN = *mut c_void;
type HKEY = *mut c_void;
type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

// FerrisShell dark palette
const COL_BG: COLORREF = rgb(0x16, 0x1B, 0x1D); // #161B1D
const COL_FOOTER_BG: COLORREF = rgb(0x12, 0x16, 0x18);
const COL_CARD_BG: COLORREF = rgb(0x1E, 0x25, 0x28);
const COL_CARD_BORDER: COLORREF = rgb(0x2D, 0x37, 0x3C);
const COL_DIVIDER: COLORREF = rgb(0x26, 0x30, 0x35);
const COL_ACCENT: COLORREF = rgb(0xE0, 0x5A, 0x2B); // #E05A2B
const COL_ACCENT_LIGHT: COLORREF = rgb(0xF0, 0x6E, 0x40);
const COL_ACCENT_DARK: COLORREF = rgb(0xC2, 0x48, 0x1D);
const COL_TEXT_PRIMARY: COLORREF = rgb(0xF2, 0xF5, 0xF7);
const COL_TEXT_SECONDARY: COLORREF = rgb(0xA9, 0xB4, 0xB9);
const COL_TEXT_MUTED: COLORREF = rgb(0x78, 0x86, 0x8C);
const COL_BTN_SEC: COLORREF = rgb(0x25, 0x2E, 0x32);
const COL_BTN_SEC_HOVER: COLORREF = rgb(0x30, 0x3B, 0x40);
const COL_BTN_SEC_DOWN: COLORREF = rgb(0x1C, 0x23, 0x26);
const COL_BTN_SEC_BORDER: COLORREF = rgb(0x3B, 0x47, 0x4E);
const COL_SHIELD_INNER: COLORREF = rgb(0x1B, 0x22, 0x25);
const COL_FOCUS_RING: COLORREF = rgb(0xFF, 0x9C, 0x76);

// Window / message constants
const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;
const WS_OVERLAPPED: DWORD = 0x0000_0000;
const WS_CAPTION: DWORD = 0x00C0_0000;
const WS_SYSMENU: DWORD = 0x0008_0000;
const WS_MINIMIZEBOX: DWORD = 0x0002_0000;
const WS_VISIBLE: DWORD = 0x1000_0000;
const WS_EX_APPWINDOW: DWORD = 0x0004_0000;
const WS_EX_TOPMOST: DWORD = 0x0000_0008;

const SW_HIDE: i32 = 0;
const SW_SHOWNORMAL: i32 = 1;
const SW_SHOW: i32 = 5;

const WM_DESTROY: UINT = 0x0002;
const WM_PAINT: UINT = 0x000F;
const WM_CLOSE: UINT = 0x0010;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_SETCURSOR: UINT = 0x0020;
const WM_KEYDOWN: UINT = 0x0100;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_CREATE: UINT = 0x0001;

const VK_TAB: usize = 0x09;
const VK_RETURN: usize = 0x0D;
const VK_ESCAPE: usize = 0x1B;
const VK_SPACE: usize = 0x20;
const VK_LEFT: usize = 0x25;
const VK_RIGHT: usize = 0x27;

const IDC_ARROW: *const u16 = 32512 as *const u16;
const IDC_HAND: *const u16 = 32649 as *const u16;
const HTCLIENT: isize = 1;

const SPI_GETWORKAREA: UINT = 0x0030;
const LOGPIXELSY: i32 = 90;
const LOGPIXELSX: i32 = 88;
const TRANSPARENT: i32 = 1;
const PS_SOLID: i32 = 0;
const SRCCOPY: DWORD = 0x00CC_0020;
const NULL_BRUSH: i32 = 5;

const FW_NORMAL: i32 = 400;
const FW_SEMIBOLD: i32 = 600;
const FW_BOLD: i32 = 700;
const DEFAULT_CHARSET: DWORD = 1;
const OUT_DEFAULT_PRECIS: DWORD = 0;
const CLIP_DEFAULT_PRECIS: DWORD = 0;
const CLEARTYPE_QUALITY: DWORD = 5;
const DEFAULT_PITCH: DWORD = 0;

const DT_CENTER: UINT = 0x0001;
const DT_VCENTER: UINT = 0x0004;
const DT_WORDBREAK: UINT = 0x0010;
const DT_SINGLELINE: UINT = 0x0020;
const DT_NOPREFIX: UINT = 0x0800;
const DT_END_ELLIPSIS: UINT = 0x8000;
const DT_PATH_ELLIPSIS: UINT = 0x4000;

const TME_LEAVE: DWORD = 0x0000_0002;

const DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1: DWORD = 19;
const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
const DWMWA_CAPTION_COLOR: DWORD = 35;
const DWMWA_TEXT_COLOR: DWORD = 36;
const DWMWCP_ROUND: i32 = 2;

const SEE_MASK_NOASYNC: ULONG = 0x0000_0100;
const ERROR_CANCELLED: DWORD = 1223;
const MB_OK: UINT = 0x0000_0000;
const MB_ICONINFORMATION: UINT = 0x0000_0040;
const MB_ICONERROR: UINT = 0x0000_0010;

#[repr(C)]
#[derive(Clone, Copy, Default)]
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
struct MSG {
    hwnd: HWND,
    message: UINT,
    wParam: WPARAM,
    lParam: LPARAM,
    time: DWORD,
    pt: POINT,
    lPrivate: DWORD,
}

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: UINT,
    style: UINT,
    lpfnWndProc: WNDPROC,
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
struct PAINTSTRUCT {
    hdc: HDC,
    fErase: BOOL,
    rcPaint: RECT,
    fRestore: BOOL,
    fIncUpdate: BOOL,
    rgbReserved: [u8; 32],
}

#[repr(C)]
struct TRACKMOUSEEVENT {
    cbSize: DWORD,
    dwFlags: DWORD,
    hwndTrack: HWND,
    dwHoverTime: DWORD,
}

#[repr(C)]
struct SHELLEXECUTEINFOW {
    cbSize: DWORD,
    fMask: ULONG,
    hwnd: HWND,
    lpVerb: *const u16,
    lpFile: *const u16,
    lpParameters: *const u16,
    lpDirectory: *const u16,
    nShow: i32,
    hInstApp: HINSTANCE,
    lpIDList: *mut c_void,
    lpClass: *const u16,
    hkeyClass: HKEY,
    dwHotKey: DWORD,
    hIconOrMonitor: HANDLE,
    hProcess: HANDLE,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
    fn GetLastError() -> DWORD;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> WORD;
    fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: DWORD,
        X: i32,
        Y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    fn UpdateWindow(hWnd: HWND) -> BOOL;
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn PostQuitMessage(nExitCode: i32);
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn AdjustWindowRectEx(
        lpRect: *mut RECT,
        dwStyle: DWORD,
        bMenu: BOOL,
        dwExStyle: DWORD,
    ) -> BOOL;
    fn SystemParametersInfoW(
        uiAction: UINT,
        uiParam: UINT,
        pvParam: *mut c_void,
        fWinIni: UINT,
    ) -> BOOL;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    fn FillRect(hDC: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn DrawTextW(
        hdc: HDC,
        lpchText: *const u16,
        cchText: i32,
        lprc: *mut RECT,
        format: UINT,
    ) -> i32;
    fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    fn SetCapture(hWnd: HWND) -> HWND;
    fn ReleaseCapture() -> BOOL;
    fn MessageBoxW(
        hWnd: HWND,
        lpText: *const u16,
        lpCaption: *const u16,
        uType: UINT,
    ) -> i32;
    fn GetDC(hWnd: HWND) -> HDC;
    fn ReleaseDC(hWnd: HWND, hDC: HDC) -> i32;
    fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    fn ScreenToClient(hWnd: HWND, lpPoint: *mut POINT) -> BOOL;
    fn SetProcessDPIAware() -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    fn CreatePen(iStyle: i32, cWidth: i32, color: COLORREF) -> HPEN;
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
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    fn GetStockObject(i: i32) -> HGDIOBJ;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    fn RoundRect(
        hdc: HDC,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> BOOL;
    fn Polygon(hdc: HDC, apt: *const POINT, cpt: i32) -> BOOL;
    fn MoveToEx(hdc: HDC, x: i32, y: i32, lppt: *mut POINT) -> BOOL;
    fn LineTo(hdc: HDC, x: i32, y: i32) -> BOOL;
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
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
    fn GetDeviceCaps(hdc: HDC, index: i32) -> i32;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: *const c_void,
        cbAttribute: DWORD,
    ) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteExW(pExecInfo: *mut SHELLEXECUTEINFOW) -> BOOL;
}

// ============================================================================
// Application State & Layout
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonId {
    None,
    Yes,
    No,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DialogResult {
    Cancelled,
    Confirmed,
}

struct AppState {
    is_demo: bool,
    program: String,
    args: Vec<String>,
    display_name: String,
    display_path: String,
    display_args: String,
    scale: f32,
    client_w: i32,
    client_h: i32,
    yes_rect: RECT,
    no_rect: RECT,
    hover_btn: ButtonId,
    down_btn: ButtonId,
    focus_btn: ButtonId,
    tracking_mouse: bool,
    result: DialogResult,
}

static EXIT_CODE: AtomicI32 = AtomicI32::new(1);
static mut APP_PTR: *mut AppState = null_mut();

impl AppState {
    fn s(&self, px: i32) -> i32 {
        (px as f32 * self.scale).round() as i32
    }

    fn compute_layout(&mut self) {
        let w = self.client_w;
        let h = self.client_h;
        let footer_h = self.s(68);
        let btn_w = self.s(112);
        let btn_h = self.s(36);
        let btn_gap = self.s(12);
        let margin_r = self.s(24);
        let btn_y = h - footer_h + (footer_h - btn_h) / 2;

        let no_right = w - margin_r;
        let no_left = no_right - btn_w;
        let yes_right = no_left - btn_gap;
        let yes_left = yes_right - btn_w;

        self.yes_rect = RECT {
            left: yes_left,
            top: btn_y,
            right: yes_right,
            bottom: btn_y + btn_h,
        };
        self.no_rect = RECT {
            left: no_left,
            top: btn_y,
            right: no_right,
            bottom: btn_y + btn_h,
        };
    }

    fn hit_test(&self, x: i32, y: i32) -> ButtonId {
        if pt_in_rect(&self.yes_rect, x, y) {
            ButtonId::Yes
        } else if pt_in_rect(&self.no_rect, x, y) {
            ButtonId::No
        } else {
            ButtonId::None
        }
    }
}

fn pt_in_rect(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

fn loword(lparam: LPARAM) -> i32 {
    (lparam as u16) as i16 as i32
}

fn hiword(lparam: LPARAM) -> i32 {
    (((lparam >> 16) as u16) as i16) as i32
}

// ============================================================================
// Drawing Helpers
// ============================================================================

unsafe fn make_font(dpi_y: i32, pt: i32, weight: i32, face: &str) -> HFONT {
    let height = -((pt as f32 * dpi_y as f32) / 72.0).round() as i32;
    let face_w = to_wide(face);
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
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY,
        DEFAULT_PITCH,
        face_w.as_ptr(),
    )
}

unsafe fn draw_rounded_box(
    hdc: HDC,
    r: &RECT,
    radius: i32,
    fill: COLORREF,
    border: COLORREF,
    border_w: i32,
) {
    let brush = CreateSolidBrush(fill);
    let pen = if border_w > 0 {
        CreatePen(PS_SOLID, border_w, border)
    } else {
        CreatePen(PS_SOLID, 1, fill)
    };
    let old_b = SelectObject(hdc, brush as HGDIOBJ);
    let old_p = SelectObject(hdc, pen as HGDIOBJ);
    RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(brush as HGDIOBJ);
    DeleteObject(pen as HGDIOBJ);
}

unsafe fn draw_shield_badge(hdc: HDC, x: i32, y: i32, size: i32) {
    // Badge circle/rounded square backdrop
    let bg_rect = RECT {
        left: x,
        top: y,
        right: x + size,
        bottom: y + size,
    };
    draw_rounded_box(
        hdc,
        &bg_rect,
        size / 3,
        rgb(0x28, 0x1B, 0x17),
        rgb(0x52, 0x2C, 0x20),
        1,
    );

    // Shield polygon inside the badge
    let cx = x + size / 2;
    let pad_y = (size as f32 * 0.18).round() as i32;
    let sh_h = size - pad_y * 2;
    let sh_w = (size as f32 * 0.56).round() as i32;
    let top = y + pad_y;
    let half = sh_w / 2;
    let mid_y = top + (sh_h as f32 * 0.52).round() as i32;
    let bottom = top + sh_h;

    let pts = [
        POINT { x: cx, y: top },
        POINT {
            x: cx + half,
            y: top + (sh_h as f32 * 0.16).round() as i32,
        },
        POINT {
            x: cx + half - 1,
            y: mid_y,
        },
        POINT { x: cx, y: bottom },
        POINT {
            x: cx - half + 1,
            y: mid_y,
        },
        POINT {
            x: cx - half,
            y: top + (sh_h as f32 * 0.16).round() as i32,
        },
    ];

    let fill_brush = CreateSolidBrush(COL_ACCENT);
    let border_pen = CreatePen(PS_SOLID, 1, COL_ACCENT_LIGHT);
    let old_b = SelectObject(hdc, fill_brush as HGDIOBJ);
    let old_p = SelectObject(hdc, border_pen as HGDIOBJ);
    Polygon(hdc, pts.as_ptr(), pts.len() as i32);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(fill_brush as HGDIOBJ);
    DeleteObject(border_pen as HGDIOBJ);

    // Right half subtle darker facet for UAC-style split shield
    let right_pts = [
        POINT { x: cx, y: top + 1 },
        POINT {
            x: cx + half - 1,
            y: top + (sh_h as f32 * 0.17).round() as i32,
        },
        POINT {
            x: cx + half - 2,
            y: mid_y,
        },
        POINT {
            x: cx,
            y: bottom - 1,
        },
    ];
    let dark_brush = CreateSolidBrush(COL_ACCENT_DARK);
    let dark_pen = CreatePen(PS_SOLID, 1, COL_ACCENT_DARK);
    let old_b2 = SelectObject(hdc, dark_brush as HGDIOBJ);
    let old_p2 = SelectObject(hdc, dark_pen as HGDIOBJ);
    Polygon(hdc, right_pts.as_ptr(), right_pts.len() as i32);
    SelectObject(hdc, old_b2);
    SelectObject(hdc, old_p2);
    DeleteObject(dark_brush as HGDIOBJ);
    DeleteObject(dark_pen as HGDIOBJ);

    // Crisp inner check/chevron line in dark surface color
    let inner_pen = CreatePen(PS_SOLID, (size / 18).max(2), COL_SHIELD_INNER);
    let old_p3 = SelectObject(hdc, inner_pen as HGDIOBJ);
    MoveToEx(hdc, cx - half / 2 + 1, mid_y - 2, null_mut());
    LineTo(hdc, cx - 1, mid_y + sh_h / 7);
    LineTo(hdc, cx + half / 2, mid_y - sh_h / 6);
    SelectObject(hdc, old_p3);
    DeleteObject(inner_pen as HGDIOBJ);
}

unsafe fn draw_button(
    hdc: HDC,
    r: &RECT,
    label: &str,
    primary: bool,
    hover: bool,
    down: bool,
    focused: bool,
    font: HFONT,
    radius: i32,
) {
    let (fill, border, text_col) = if primary {
        let f = if down {
            COL_ACCENT_DARK
        } else if hover {
            COL_ACCENT_LIGHT
        } else {
            COL_ACCENT
        };
        let b = if focused { COL_FOCUS_RING } else { f };
        (f, b, COL_TEXT_PRIMARY)
    } else {
        let f = if down {
            COL_BTN_SEC_DOWN
        } else if hover {
            COL_BTN_SEC_HOVER
        } else {
            COL_BTN_SEC
        };
        let b = if focused {
            COL_ACCENT
        } else {
            COL_BTN_SEC_BORDER
        };
        (f, b, COL_TEXT_PRIMARY)
    };

    draw_rounded_box(hdc, r, radius, fill, border, if focused { 2 } else { 1 });

    let old_f = SelectObject(hdc, font as HGDIOBJ);
    SetTextColor(hdc, text_col);
    let mut tr = *r;
    let text_w = to_wide(label);
    DrawTextW(
        hdc,
        text_w.as_ptr(),
        -1,
        &mut tr,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    SelectObject(hdc, old_f);
}

unsafe fn draw_text_line(
    hdc: HDC,
    text: &str,
    rect: RECT,
    font: HFONT,
    color: COLORREF,
    flags: UINT,
) {
    let old_f = SelectObject(hdc, font as HGDIOBJ);
    SetTextColor(hdc, color);
    let mut r = rect;
    let w = to_wide(text);
    DrawTextW(hdc, w.as_ptr(), -1, &mut r, flags | DT_NOPREFIX);
    SelectObject(hdc, old_f);
}

unsafe fn paint_window(hwnd: HWND, state: &AppState) {
    let mut ps = PAINTSTRUCT {
        hdc: null_mut(),
        fErase: 0,
        rcPaint: RECT::default(),
        fRestore: 0,
        fIncUpdate: 0,
        rgbReserved: [0; 32],
    };
    let screen_dc = BeginPaint(hwnd, &mut ps);
    let mut cr = RECT::default();
    GetClientRect(hwnd, &mut cr);
    let w = cr.right - cr.left;
    let h = cr.bottom - cr.top;
    if w <= 0 || h <= 0 {
        EndPaint(hwnd, &ps);
        return;
    }

    // Offscreen double buffer to prevent flicker
    let mem_dc = CreateCompatibleDC(screen_dc);
    let mem_bmp = CreateCompatibleBitmap(screen_dc, w, h);
    let old_bmp = SelectObject(mem_dc, mem_bmp as HGDIOBJ);

    let dpi_y = GetDeviceCaps(screen_dc, LOGPIXELSY).max(96);
    SetBkMode(mem_dc, TRANSPARENT);

    // 1. Background fill (#161B1D)
    let bg_brush = CreateSolidBrush(COL_BG);
    FillRect(mem_dc, &cr, bg_brush);
    DeleteObject(bg_brush as HGDIOBJ);

    // 2. Top Rust accent strip (#E05A2B)
    let accent_h = state.s(3).max(2);
    let accent_rect = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: accent_h,
    };
    let accent_brush = CreateSolidBrush(COL_ACCENT);
    FillRect(mem_dc, &accent_rect, accent_brush);
    DeleteObject(accent_brush as HGDIOBJ);

    // 3. Footer bar
    let footer_h = state.s(68);
    let footer_top = h - footer_h;
    let footer_rect = RECT {
        left: 0,
        top: footer_top,
        right: w,
        bottom: h,
    };
    let footer_brush = CreateSolidBrush(COL_FOOTER_BG);
    FillRect(mem_dc, &footer_rect, footer_brush);
    DeleteObject(footer_brush as HGDIOBJ);

    let divider_rect = RECT {
        left: 0,
        top: footer_top,
        right: w,
        bottom: footer_top + 1,
    };
    let divider_brush = CreateSolidBrush(COL_DIVIDER);
    FillRect(mem_dc, &divider_rect, divider_brush);
    DeleteObject(divider_brush as HGDIOBJ);

    // Fonts
    let font_title = make_font(dpi_y, 13, FW_SEMIBOLD, "Segoe UI");
    let font_sub = make_font(dpi_y, 9, FW_NORMAL, "Segoe UI");
    let font_app = make_font(dpi_y, 11, FW_BOLD, "Segoe UI");
    let font_label = make_font(dpi_y, 9, FW_SEMIBOLD, "Segoe UI");
    let font_mono = make_font(dpi_y, 9, FW_NORMAL, "Consolas");
    let font_btn = make_font(dpi_y, 10, FW_SEMIBOLD, "Segoe UI");
    let font_hint = make_font(dpi_y, 8, FW_NORMAL, "Segoe UI");

    let pad_x = state.s(24);
    let shield_size = state.s(48);
    let shield_x = pad_x;
    let shield_y = state.s(26);

    // 4. Shield badge
    draw_shield_badge(mem_dc, shield_x, shield_y, shield_size);

    // 5. Title & subtitle
    let text_x = shield_x + shield_size + state.s(16);
    let text_right = w - pad_x;
    draw_text_line(
        mem_dc,
        "Czy zezwolić tej aplikacji na wprowadzenie zmian?",
        RECT {
            left: text_x,
            top: shield_y - state.s(2),
            right: text_right,
            bottom: shield_y + state.s(54),
        },
        font_title,
        COL_TEXT_PRIMARY,
        DT_WORDBREAK,
    );

    let sub_text = if state.is_demo {
        "TRYB PODGLĄDU (--demo) — kliknięcie „Tak” niczego nie uruchomi"
    } else {
        "Wymagane podwyższenie uprawnień administratora (UAC)"
    };
    let sub_color = if state.is_demo {
        COL_ACCENT_LIGHT
    } else {
        COL_TEXT_SECONDARY
    };
    draw_text_line(
        mem_dc,
        sub_text,
        RECT {
            left: text_x,
            top: shield_y + state.s(48),
            right: text_right,
            bottom: shield_y + state.s(72),
        },
        font_sub,
        sub_color,
        DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    // 6. Details card
    let card_top = state.s(108);
    let card_bottom = footer_top - state.s(18);
    let card_rect = RECT {
        left: pad_x,
        top: card_top,
        right: w - pad_x,
        bottom: card_bottom,
    };
    draw_rounded_box(
        mem_dc,
        &card_rect,
        state.s(10),
        COL_CARD_BG,
        COL_CARD_BORDER,
        1,
    );

    let inner_l = card_rect.left + state.s(16);
    let inner_r = card_rect.right - state.s(16);
    let label_w = state.s(78);

    // App name heading inside card
    draw_text_line(
        mem_dc,
        &state.display_name,
        RECT {
            left: inner_l,
            top: card_top + state.s(13),
            right: inner_r,
            bottom: card_top + state.s(36),
        },
        font_app,
        COL_TEXT_PRIMARY,
        DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    // Subtle hairline inside card
    let line_rect = RECT {
        left: inner_l,
        top: card_top + state.s(40),
        right: inner_r,
        bottom: card_top + state.s(41),
    };
    let line_brush = CreateSolidBrush(COL_CARD_BORDER);
    FillRect(mem_dc, &line_rect, line_brush);
    DeleteObject(line_brush as HGDIOBJ);

    // Row 1: Ścieżka
    let row1_y = card_top + state.s(50);
    draw_text_line(
        mem_dc,
        "Ścieżka:",
        RECT {
            left: inner_l,
            top: row1_y,
            right: inner_l + label_w,
            bottom: row1_y + state.s(22),
        },
        font_label,
        COL_TEXT_MUTED,
        DT_SINGLELINE | DT_VCENTER,
    );
    draw_text_line(
        mem_dc,
        &state.display_path,
        RECT {
            left: inner_l + label_w,
            top: row1_y,
            right: inner_r,
            bottom: row1_y + state.s(22),
        },
        font_mono,
        COL_TEXT_SECONDARY,
        DT_SINGLELINE | DT_VCENTER | DT_PATH_ELLIPSIS,
    );

    // Row 2: Argumenty
    let row2_y = row1_y + state.s(26);
    draw_text_line(
        mem_dc,
        "Argumenty:",
        RECT {
            left: inner_l,
            top: row2_y,
            right: inner_l + label_w,
            bottom: row2_y + state.s(40),
        },
        font_label,
        COL_TEXT_MUTED,
        DT_SINGLELINE,
    );
    draw_text_line(
        mem_dc,
        &state.display_args,
        RECT {
            left: inner_l + label_w,
            top: row2_y,
            right: inner_r,
            bottom: row2_y + state.s(40),
        },
        font_mono,
        if state.args.is_empty() {
            COL_TEXT_MUTED
        } else {
            COL_TEXT_SECONDARY
        },
        DT_WORDBREAK | DT_END_ELLIPSIS,
    );

    // 7. Footer shortcut hint
    draw_text_line(
        mem_dc,
        "Enter: Tak   •   Esc: Nie",
        RECT {
            left: pad_x,
            top: footer_top,
            right: state.yes_rect.left - state.s(12),
            bottom: h,
        },
        font_hint,
        COL_TEXT_MUTED,
        DT_SINGLELINE | DT_VCENTER,
    );

    // 8. Buttons: "Tak" (primary Rust accent) & "Nie" (secondary dark)
    let btn_radius = state.s(8);
    draw_button(
        mem_dc,
        &state.yes_rect,
        "Tak",
        true,
        state.hover_btn == ButtonId::Yes,
        state.down_btn == ButtonId::Yes,
        state.focus_btn == ButtonId::Yes,
        font_btn,
        btn_radius,
    );
    draw_button(
        mem_dc,
        &state.no_rect,
        "Nie",
        false,
        state.hover_btn == ButtonId::No,
        state.down_btn == ButtonId::No,
        state.focus_btn == ButtonId::No,
        font_btn,
        btn_radius,
    );

    // Blit back buffer
    BitBlt(screen_dc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);

    // Cleanup GDI objects
    DeleteObject(font_title as HGDIOBJ);
    DeleteObject(font_sub as HGDIOBJ);
    DeleteObject(font_app as HGDIOBJ);
    DeleteObject(font_label as HGDIOBJ);
    DeleteObject(font_mono as HGDIOBJ);
    DeleteObject(font_btn as HGDIOBJ);
    DeleteObject(font_hint as HGDIOBJ);

    SelectObject(mem_dc, old_bmp);
    DeleteObject(mem_bmp as HGDIOBJ);
    DeleteDC(mem_dc);
    EndPaint(hwnd, &ps);
}

unsafe fn apply_dark_title_bar(hwnd: HWND) {
    let dark: BOOL = 1;
    let hr = DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &dark as *const _ as *const c_void,
        std::mem::size_of::<BOOL>() as DWORD,
    );
    if hr != 0 {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1,
            &dark as *const _ as *const c_void,
            std::mem::size_of::<BOOL>() as DWORD,
        );
    }

    let caption_col: COLORREF = COL_FOOTER_BG;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_CAPTION_COLOR,
        &caption_col as *const _ as *const c_void,
        std::mem::size_of::<COLORREF>() as DWORD,
    );

    let text_col: COLORREF = COL_TEXT_PRIMARY;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_TEXT_COLOR,
        &text_col as *const _ as *const c_void,
        std::mem::size_of::<COLORREF>() as DWORD,
    );

    let corner: i32 = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const _ as *const c_void,
        std::mem::size_of::<i32>() as DWORD,
    );
}

unsafe fn complete_dialog(hwnd: HWND, state: &mut AppState, result: DialogResult) {
    state.result = result;
    match result {
        DialogResult::Confirmed => {
            if state.is_demo {
                EXIT_CODE.store(0, Ordering::SeqCst);
                DestroyWindow(hwnd);
                return;
            }
            ShowWindow(hwnd, SW_HIDE);
            let code = run_elevated(&state.program, &state.args, null_mut());
            EXIT_CODE.store(code, Ordering::SeqCst);
            DestroyWindow(hwnd);
        }
        DialogResult::Cancelled => {
            EXIT_CODE.store(1, Ordering::SeqCst);
            DestroyWindow(hwnd);
        }
    }
}

unsafe fn run_elevated(program: &str, args: &[String], hwnd: HWND) -> i32 {
    let verb_w = to_wide("runas");
    let file_w = to_wide(program);
    let params_str = format_command_line_args(args);
    let params_w = if params_str.is_empty() {
        None
    } else {
        Some(to_wide(&params_str))
    };

    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as DWORD,
        fMask: SEE_MASK_NOASYNC,
        hwnd,
        lpVerb: verb_w.as_ptr(),
        lpFile: file_w.as_ptr(),
        lpParameters: params_w.as_ref().map_or(null(), |v| v.as_ptr()),
        lpDirectory: null(),
        nShow: SW_SHOWNORMAL,
        hInstApp: null_mut(),
        lpIDList: null_mut(),
        lpClass: null(),
        hkeyClass: null_mut(),
        dwHotKey: 0,
        hIconOrMonitor: null_mut(),
        hProcess: null_mut(),
    };

    if ShellExecuteExW(&mut sei) != 0 {
        return 0;
    }

    let err = GetLastError();
    if err == ERROR_CANCELLED {
        return ERROR_CANCELLED as i32;
    }

    let msg = format!(
        "Nie udało się uruchomić aplikacji z uprawnieniami administratora.\n\nProgram: {program}\nKod błędu Win32: {err}"
    );
    show_message_box("Ferris Elevate — Błąd", &msg, MB_OK | MB_ICONERROR);
    err as i32
}

unsafe fn show_message_box(title: &str, body: &str, flags: UINT) {
    let title_w = to_wide(title);
    let body_w = to_wide(body);
    MessageBoxW(null_mut(), body_w.as_ptr(), title_w.as_ptr(), flags);
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state_ptr = APP_PTR;
    if state_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *state_ptr;

    match msg {
        WM_CREATE => {
            apply_dark_title_bar(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint_window(hwnd, state);
            0
        }
        WM_SETCURSOR => {
            if (lparam & 0xFFFF) == HTCLIENT {
                let mut pt = POINT::default();
                GetCursorPos(&mut pt);
                ScreenToClient(hwnd, &mut pt);
                let hit = state.hit_test(pt.x, pt.y);
                let cursor_id = if hit != ButtonId::None {
                    IDC_HAND
                } else {
                    IDC_ARROW
                };
                SetCursor(LoadCursorW(null_mut(), cursor_id));
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            if !state.tracking_mouse {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as DWORD,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
                state.tracking_mouse = true;
            }
            let hit = state.hit_test(loword(lparam), hiword(lparam));
            if hit != state.hover_btn {
                state.hover_btn = hit;
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_MOUSELEAVE => {
            state.tracking_mouse = false;
            if state.hover_btn != ButtonId::None {
                state.hover_btn = ButtonId::None;
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let hit = state.hit_test(loword(lparam), hiword(lparam));
            if hit != ButtonId::None {
                state.down_btn = hit;
                state.focus_btn = hit;
                SetCapture(hwnd);
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            let prev_down = state.down_btn;
            if prev_down != ButtonId::None {
                ReleaseCapture();
                state.down_btn = ButtonId::None;
                let hit = state.hit_test(loword(lparam), hiword(lparam));
                InvalidateRect(hwnd, null(), 0);
                if hit == prev_down {
                    match hit {
                        ButtonId::Yes => complete_dialog(hwnd, state, DialogResult::Confirmed),
                        ButtonId::No => complete_dialog(hwnd, state, DialogResult::Cancelled),
                        ButtonId::None => {}
                    }
                }
            }
            0
        }
        WM_KEYDOWN => {
            match wparam {
                VK_ESCAPE => complete_dialog(hwnd, state, DialogResult::Cancelled),
                VK_RETURN => match state.focus_btn {
                    ButtonId::No => complete_dialog(hwnd, state, DialogResult::Cancelled),
                    _ => complete_dialog(hwnd, state, DialogResult::Confirmed),
                },
                VK_SPACE => match state.focus_btn {
                    ButtonId::Yes => complete_dialog(hwnd, state, DialogResult::Confirmed),
                    ButtonId::No => complete_dialog(hwnd, state, DialogResult::Cancelled),
                    ButtonId::None => {}
                },
                VK_TAB | VK_LEFT | VK_RIGHT => {
                    state.focus_btn = if state.focus_btn == ButtonId::Yes {
                        ButtonId::No
                    } else {
                        ButtonId::Yes
                    };
                    InvalidateRect(hwnd, null(), 0);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            complete_dialog(hwnd, state, DialogResult::Cancelled);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    let action = parse_cli_args(env::args().skip(1));

    let (is_demo, program, args) = match action {
        CliAction::Demo => (
            true,
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe".to_string(),
            vec![
                "-NoProfile".to_string(),
                "-ExecutionPolicy".to_string(),
                "Bypass".to_string(),
                "-File".to_string(),
                r"C:\Scripts\ferris-maintenance.ps1".to_string(),
            ],
        ),
        CliAction::Elevate { program, args } => (false, program, args),
        CliAction::MissingArgs => {
            unsafe {
                show_message_box(
                    "Ferris Elevate",
                    "Użycie:\n  ferris-elevate.exe <program> [argumenty...]\n  ferris-elevate.exe --demo\n\nWyświetla ciemne okno potwierdzenia UAC i po kliknięciu „Tak” uruchamia program przez ShellExecuteExW (\"runas\").",
                    MB_OK | MB_ICONINFORMATION,
                );
            }
            std::process::exit(2);
        }
    };

    unsafe {
        SetProcessDPIAware();

        let screen_dc = GetDC(null_mut());
        let dpi_x = if !screen_dc.is_null() {
            let d = GetDeviceCaps(screen_dc, LOGPIXELSX).max(96);
            ReleaseDC(null_mut(), screen_dc);
            d
        } else {
            96
        };
        let scale = dpi_x as f32 / 96.0;

        let client_w = (520.0 * scale).round() as i32;
        let client_h = (324.0 * scale).round() as i32;

        let mut state = AppState {
            is_demo,
            display_name: extract_display_name(&program),
            display_path: truncate_path_middle(&program, 60),
            display_args: format_args_display(&args, 140),
            program,
            args,
            scale,
            client_w,
            client_h,
            yes_rect: RECT::default(),
            no_rect: RECT::default(),
            hover_btn: ButtonId::None,
            down_btn: ButtonId::None,
            focus_btn: ButtonId::Yes,
            tracking_mouse: false,
            result: DialogResult::Cancelled,
        };
        state.compute_layout();
        APP_PTR = &mut state as *mut AppState;

        let hinst = GetModuleHandleW(null());
        let class_name = to_wide("FerrisElevateWindow");
        let title_w = to_wide(if is_demo {
            "Ferris Elevate — Podgląd UAC"
        } else {
            "Ferris Elevate — Kontrola konta użytkownika"
        });

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: GetStockObject(NULL_BRUSH) as HBRUSH,
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE;
        let ex_style = WS_EX_APPWINDOW | WS_EX_TOPMOST;

        let mut win_rect = RECT {
            left: 0,
            top: 0,
            right: client_w,
            bottom: client_h,
        };
        AdjustWindowRectEx(&mut win_rect, style, 0, ex_style);
        let win_w = win_rect.right - win_rect.left;
        let win_h = win_rect.bottom - win_rect.top;

        let mut work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as *mut c_void, 0);
        let x = work.left + ((work.right - work.left) - win_w) / 2;
        let y = work.top + ((work.bottom - work.top) - win_h) / 2;

        let hwnd = CreateWindowExW(
            ex_style,
            class_name.as_ptr(),
            title_w.as_ptr(),
            style,
            x,
            y,
            win_w,
            win_h,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );

        if hwnd.is_null() {
            std::process::exit(1);
        }

        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);

        let mut msg = MSG {
            hwnd: null_mut(),
            message: 0,
            wParam: 0,
            lParam: 0,
            time: 0,
            pt: POINT::default(),
            lPrivate: 0,
        };
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        APP_PTR = null_mut();
    }

    std::process::exit(EXIT_CODE.load(Ordering::SeqCst));
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_empty_args_returns_missing() {
        let empty: Vec<&str> = vec![];
        assert_eq!(parse_cli_args(empty), CliAction::MissingArgs);
    }

    #[test]
    fn parse_demo_flag() {
        assert_eq!(parse_cli_args(vec!["--demo"]), CliAction::Demo);
        assert_eq!(
            parse_cli_args(vec!["--demo", "ignored.exe"]),
            CliAction::Demo
        );
    }

    #[test]
    fn parse_program_only() {
        assert_eq!(
            parse_cli_args(vec!["cmd.exe"]),
            CliAction::Elevate {
                program: "cmd.exe".to_string(),
                args: vec![],
            }
        );
    }

    #[test]
    fn parse_program_with_multiple_args() {
        assert_eq!(
            parse_cli_args(vec!["powershell.exe", "-NoProfile", "-Command", "Write-Host hi"]),
            CliAction::Elevate {
                program: "powershell.exe".to_string(),
                args: vec![
                    "-NoProfile".to_string(),
                    "-Command".to_string(),
                    "Write-Host hi".to_string(),
                ],
            }
        );
    }

    #[test]
    fn parse_blank_program_returns_missing() {
        assert_eq!(parse_cli_args(vec!["   "]), CliAction::MissingArgs);
    }

    #[test]
    fn quote_arg_plain_unchanged() {
        assert_eq!(quote_win32_arg("-NoProfile"), "-NoProfile");
        assert_eq!(quote_win32_arg(r"C:\Tools\app.exe"), r"C:\Tools\app.exe");
    }

    #[test]
    fn quote_arg_with_spaces_and_quotes() {
        assert_eq!(quote_win32_arg("hello world"), "\"hello world\"");
        assert_eq!(quote_win32_arg(""), "\"\"");
        assert_eq!(quote_win32_arg(r#"a"b"#), r#""a\"b""#);
        assert_eq!(quote_win32_arg(r"C:\My Folder\"), r#""C:\My Folder\\""#);
    }

    #[test]
    fn format_command_line_joins_quoted_args() {
        let args = vec![
            "-File".to_string(),
            r"C:\My Scripts\run.ps1".to_string(),
            "-Verbose".to_string(),
        ];
        assert_eq!(
            format_command_line_args(&args),
            r#"-File "C:\My Scripts\run.ps1" -Verbose"#
        );
    }

    #[test]
    fn extract_display_name_handles_paths() {
        assert_eq!(
            extract_display_name(r"C:\Windows\System32\cmd.exe"),
            "cmd.exe"
        );
        assert_eq!(extract_display_name("C:/Tools/setup.exe"), "setup.exe");
        assert_eq!(extract_display_name("\"C:\\Program Files\\app.exe\""), "app.exe");
        assert_eq!(extract_display_name("pwsh.exe"), "pwsh.exe");
    }

    #[test]
    fn truncate_path_middle_preserves_ends() {
        let short = r"C:\app.exe";
        assert_eq!(truncate_path_middle(short, 40), short);

        let long = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
        let t = truncate_path_middle(long, 30);
        assert_eq!(t.chars().count(), 30);
        assert!(t.starts_with(r"C:\Windows"));
        assert!(t.contains("..."));
        assert!(t.ends_with("powershell.exe"));
    }

    #[test]
    fn format_args_display_handles_empty_and_long() {
        assert_eq!(format_args_display(&[], 80), "(brak argumentów)");
        let args = vec!["a".repeat(50), "b".repeat(50)];
        let d = format_args_display(&args, 40);
        assert_eq!(d.chars().count(), 40);
        assert!(d.ends_with("..."));
    }
}
