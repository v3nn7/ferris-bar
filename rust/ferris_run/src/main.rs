#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(clippy::upper_case_acronyms)]

use std::env;
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

// ── Palette (matches FerrisRunDialog.cs / Fluent 2 Dark) ──────────────────────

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

    fn blend(self, other: Rgb, t: f32) -> Rgb {
        let inv = 1.0 - t;
        Rgb {
            r: (self.r as f32 * inv + other.r as f32 * t).round().clamp(0.0, 255.0) as u8,
            g: (self.g as f32 * inv + other.g as f32 * t).round().clamp(0.0, 255.0) as u8,
            b: (self.b as f32 * inv + other.b as f32 * t).round().clamp(0.0, 255.0) as u8,
        }
    }
}

const CARD_BG: Rgb = Rgb::new(0x1E, 0x21, 0x24);
const CARD_BORDER: Rgb = Rgb::new(0x33, 0x38, 0x3E);
const INPUT_BG: Rgb = Rgb::new(0x15, 0x17, 0x1A);
const ACCENT: Rgb = Rgb::new(0xE0, 0x5A, 0x2B);
const ACCENT_HOVER: Rgb = Rgb::new(0xEC, 0x6D, 0x40);
const ACCENT_PRESSED: Rgb = Rgb::new(0xC9, 0x4E, 0x22);
const ACCENT_BADGE_BG: Rgb = Rgb::new(0x38, 0x28, 0x25);
const ACCENT_BADGE_BORDER: Rgb = Rgb::new(0x70, 0x3A, 0x28);
const SURFACE_RAISED: Rgb = Rgb::new(0x26, 0x2A, 0x2F);
const SURFACE_HOVER: Rgb = Rgb::new(0x2E, 0x33, 0x39);
const SURFACE_PRESSED: Rgb = Rgb::new(0x36, 0x3C, 0x43);
const SUBTLE_LINE: Rgb = Rgb::new(0x2C, 0x31, 0x37);
const TEXT_PRIMARY: Rgb = Rgb::new(0xF0, 0xF3, 0xF6);
const TEXT_SECONDARY: Rgb = Rgb::new(0xB4, 0xBC, 0xC6);
const TEXT_MUTED: Rgb = Rgb::new(0x88, 0x92, 0x9E);
const TEXT_PLACEHOLDER: Rgb = Rgb::new(0x63, 0x6A, 0x73);
const ERROR_BG: Rgb = Rgb::new(0x3B, 0x24, 0x26);
const ERROR_BORDER: Rgb = Rgb::new(0x84, 0x3B, 0x3D);
const ERROR_FG: Rgb = Rgb::new(0xFC, 0xA2, 0xA2);
const WHITE: Rgb = Rgb::new(0xFF, 0xFF, 0xFF);

const GLYPH_TERMINAL: &str = "\u{E756}";
const GLYPH_PLAY: &str = "\u{E768}";
const GLYPH_HISTORY: &str = "\u{E81C}";
const GLYPH_CLOSE: &str = "\u{E711}";
const GLYPH_WARNING: &str = "\u{E783}";
const GLYPH_SHIELD: &str = "\u{EA18}";

const MAX_HISTORY_ENTRIES: usize = 30;
const MAX_VISIBLE_SUGGESTIONS: usize = 5;
const QUICK_CHIPS: &[&str] = &["wt", "explorer", "cmd", "regedit", "taskmgr", "ms-settings:"];

// Logical layout metrics (scaled by DPI)
const WIN_W: i32 = 560;
const PAD_X: i32 = 20;
const PAD_TOP: i32 = 18;
const PAD_BOTTOM: i32 = 16;
const HEADER_H: i32 = 36;
const INPUT_H: i32 = 40;
const CHIPS_H: i32 = 28;
const ERROR_H: i32 = 34;
const SUGG_HEADER_H: i32 = 18;
const SUGG_ROW_H: i32 = 30;
const FOOTER_H: i32 = 34;

const TIMER_CARET: usize = 1;
const CARET_BLINK_MS: u32 = 530;

// ── Win32 Types & Constants ───────────────────────────────────────────────────

type BOOL = i32;
type UINT = u32;
type DWORD = u32;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type ATOM = u16;
type HANDLE = *mut c_void;
type HWND = *mut c_void;
type HINSTANCE = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HBRUSH = *mut c_void;
type HPEN = *mut c_void;
type HFONT = *mut c_void;
type HBITMAP = *mut c_void;
type HDC = *mut c_void;
type HGDIOBJ = *mut c_void;
type HRGN = *mut c_void;
type HGLOBAL = *mut c_void;
type HMENU = *mut c_void;
type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;
const WS_POPUP: DWORD = 0x8000_0000;
const WS_EX_TOPMOST: DWORD = 0x0000_0008;
const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;

const SW_SHOW: i32 = 5;
const SW_SHOWNORMAL: i32 = 1;

const WM_DESTROY: UINT = 0x0002;
const WM_SIZE: UINT = 0x0005;
const WM_ACTIVATE: UINT = 0x0006;
const WM_SETFOCUS: UINT = 0x0007;
const WM_KILLFOCUS: UINT = 0x0008;
const WM_PAINT: UINT = 0x000F;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_SETCURSOR: UINT = 0x0020;
const WM_KEYDOWN: UINT = 0x0100;
const WM_KEYUP: UINT = 0x0101;
const WM_CHAR: UINT = 0x0102;
const WM_SYSKEYDOWN: UINT = 0x0104;
const WM_SYSKEYUP: UINT = 0x0105;
const WM_TIMER: UINT = 0x0113;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_DPICHANGED: UINT = 0x02E0;

const WA_INACTIVE: usize = 0;

const VK_BACK: usize = 0x08;
const VK_RETURN: usize = 0x0D;
const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;
const VK_ESCAPE: usize = 0x1B;
const VK_END: usize = 0x23;
const VK_HOME: usize = 0x24;
const VK_LEFT: usize = 0x25;
const VK_UP: usize = 0x26;
const VK_RIGHT: usize = 0x27;
const VK_DOWN: usize = 0x28;
const VK_DELETE: usize = 0x2E;

const IDC_ARROW: *const u16 = 32512 as *const u16;
const IDC_IBEAM: *const u16 = 32513 as *const u16;
const IDC_HAND: *const u16 = 32649 as *const u16;

const TRANSPARENT: i32 = 1;
const SRCCOPY: DWORD = 0x00CC_0020;
const PS_SOLID: i32 = 0;
const PS_NULL: i32 = 5;
const NULL_BRUSH: i32 = 5;
const CLEARTYPE_QUALITY: DWORD = 5;
const DEFAULT_CHARSET: DWORD = 1;
const OUT_DEFAULT_PRECIS: DWORD = 0;
const CLIP_DEFAULT_PRECIS: DWORD = 0;
const FF_DONTCARE: DWORD = 0;
const FW_NORMAL: i32 = 400;
const FW_MEDIUM: i32 = 500;
const FW_SEMIBOLD: i32 = 600;

const DT_LEFT: UINT = 0x0000;
const DT_CENTER: UINT = 0x0001;
const DT_VCENTER: UINT = 0x0004;
const DT_SINGLELINE: UINT = 0x0020;
const DT_NOPREFIX: UINT = 0x0800;
const DT_END_ELLIPSIS: UINT = 0x8000;

const SPI_GETWORKAREA: UINT = 0x0030;
const SWP_NOZORDER: UINT = 0x0004;
const SWP_NOACTIVATE: UINT = 0x0010;
const HTCLIENT: isize = 1;

const TME_LEAVE: DWORD = 0x0000_0002;
const CF_UNICODETEXT: UINT = 13;
const GMEM_MOVEABLE: UINT = 0x0002;

const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
const DWMWA_BORDER_COLOR: DWORD = 34;
const DWMWCP_ROUND: DWORD = 2;

const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl RECT {
    const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self { left, top, right, bottom }
    }

    const fn width(&self) -> i32 {
        self.right - self.left
    }

    const fn height(&self) -> i32 {
        self.bottom - self.top
    }

    const fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

#[repr(C)]
struct POINT {
    x: i32,
    y: i32,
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
    wparam: WPARAM,
    lparam: LPARAM,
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
        h_wnd_parent: HWND,
        h_menu: HMENU,
        h_instance: HINSTANCE,
        lp_param: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
    fn DestroyWindow(hwnd: HWND) -> BOOL;
    fn ShowWindow(hwnd: HWND, n_cmd_show: i32) -> BOOL;
    fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    fn SetFocus(hwnd: HWND) -> HWND;
    fn UpdateWindow(hwnd: HWND) -> BOOL;
    fn InvalidateRect(hwnd: HWND, lp_rect: *const RECT, b_erase: BOOL) -> BOOL;
    fn BeginPaint(hwnd: HWND, lp_paint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hwnd: HWND, lp_paint: *const PAINTSTRUCT) -> BOOL;
    fn GetMessageW(lp_msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> BOOL;
    fn TranslateMessage(lp_msg: *const MSG) -> BOOL;
    fn DispatchMessageW(lp_msg: *const MSG) -> LRESULT;
    fn PostQuitMessage(n_exit_code: i32);
    fn LoadCursorW(h_instance: HINSTANCE, lp_cursor_name: *const u16) -> HCURSOR;
    fn SetCursor(h_cursor: HCURSOR) -> HCURSOR;
    fn GetKeyState(n_virt_key: i32) -> i16;
    fn SetTimer(hwnd: HWND, n_id_event: usize, u_elapse: UINT, lp_timer_func: *const c_void) -> usize;
    fn KillTimer(hwnd: HWND, u_id_event: usize) -> BOOL;
    fn SystemParametersInfoW(ui_action: UINT, ui_param: UINT, pv_param: *mut c_void, f_win_ini: UINT) -> BOOL;
    fn SetWindowPos(hwnd: HWND, hwnd_after: HWND, x: i32, y: i32, cx: i32, cy: i32, flags: UINT) -> BOOL;
    fn GetClientRect(hwnd: HWND, lp_rect: *mut RECT) -> BOOL;
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
    fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn DrawTextW(hdc: HDC, lpch_text: *const u16, cch_text: i32, lprc: *mut RECT, format: UINT) -> i32;
    fn TrackMouseEvent(lp_event_track: *mut TRACKMOUSEEVENT) -> BOOL;
    fn SetProcessDpiAwarenessContext(value: isize) -> BOOL;
    fn GetDpiForWindow(hwnd: HWND) -> UINT;
    fn OpenClipboard(hwnd_new_owner: HWND) -> BOOL;
    fn CloseClipboard() -> BOOL;
    fn EmptyClipboard() -> BOOL;
    fn GetClipboardData(u_format: UINT) -> HANDLE;
    fn SetClipboardData(u_format: UINT, h_mem: HANDLE) -> HANDLE;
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
    fn CreateSolidBrush(color: u32) -> HBRUSH;
    fn CreatePen(i_style: i32, c_width: i32, color: u32) -> HPEN;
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
    fn MoveToEx(hdc: HDC, x: i32, y: i32, lppt: *mut POINT) -> BOOL;
    fn LineTo(hdc: HDC, x: i32, y: i32) -> BOOL;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: u32) -> u32;
    fn CreateFontW(
        c_height: i32,
        c_width: i32,
        c_escapement: i32,
        c_orientation: i32,
        c_weight: i32,
        b_italic: DWORD,
        b_underline: DWORD,
        b_strikeout: DWORD,
        i_char_set: DWORD,
        i_out_precision: DWORD,
        i_clip_precision: DWORD,
        i_quality: DWORD,
        i_pitch_and_family: DWORD,
        psz_face_name: *const u16,
    ) -> HFONT;
    fn GetTextExtentPoint32W(hdc: HDC, lp_string: *const u16, c: i32, psizl: *mut SIZE) -> BOOL;
    fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> HRGN;
    fn SetWindowRgn(hwnd: HWND, hrgn: HRGN, b_redraw: BOOL) -> i32;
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

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: HWND,
        lp_operation: *const u16,
        lp_file: *const u16,
        lp_parameters: *const u16,
        lp_directory: *const u16,
        n_show_cmd: i32,
    ) -> isize;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
    fn ExpandEnvironmentStringsW(lp_src: *const u16, lp_dst: *mut u16, n_size: DWORD) -> DWORD;
    fn GlobalAlloc(u_flags: UINT, dw_bytes: usize) -> HGLOBAL;
    fn GlobalLock(h_mem: HGLOBAL) -> *mut c_void;
    fn GlobalUnlock(h_mem: HGLOBAL) -> BOOL;
    fn GlobalFree(h_mem: HGLOBAL) -> HGLOBAL;
}

// ── String Helpers ────────────────────────────────────────────────────────────

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn to_wide_no_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn expand_env_vars(input: &str) -> String {
    let src = to_wide(input);
    unsafe {
        let needed = ExpandEnvironmentStringsW(src.as_ptr(), null_mut(), 0);
        if needed == 0 {
            return input.to_string();
        }
        let mut buf = vec![0u16; needed as usize];
        let written = ExpandEnvironmentStringsW(src.as_ptr(), buf.as_mut_ptr(), needed);
        if written == 0 {
            return input.to_string();
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }
}

// ── History & Command Parsing (pure, unit-tested) ─────────────────────────────

fn history_path() -> PathBuf {
    if let Ok(local) = env::var("LOCALAPPDATA") {
        if !local.is_empty() {
            return PathBuf::from(local).join("ferris-run-history.txt");
        }
    }
    if let Ok(profile) = env::var("USERPROFILE") {
        if !profile.is_empty() {
            return PathBuf::from(profile)
                .join("AppData")
                .join("Local")
                .join("ferris-run-history.txt");
        }
    }
    PathBuf::from("ferris-run-history.txt")
}

fn load_history_from_str(content: &str) -> Vec<String> {
    let mut history = Vec::new();
    for line in content.lines() {
        let entry = line.trim();
        if entry.is_empty() {
            continue;
        }
        if !history.iter().any(|h: &String| h.eq_ignore_ascii_case(entry)) {
            history.push(entry.to_string());
        }
        if history.len() >= MAX_HISTORY_ENTRIES {
            break;
        }
    }
    history
}

fn serialize_history(history: &[String]) -> String {
    if history.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for (i, entry) in history.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(entry);
    }
    out.push('\n');
    out
}

fn record_history_entry(history: &mut Vec<String>, command: &str) {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return;
    }
    history.retain(|h| !h.eq_ignore_ascii_case(trimmed));
    history.insert(0, trimmed.to_string());
    if history.len() > MAX_HISTORY_ENTRIES {
        history.truncate(MAX_HISTORY_ENTRIES);
    }
}

fn load_history() -> Vec<String> {
    let path = history_path();
    match fs::read_to_string(&path) {
        Ok(content) => load_history_from_str(&content),
        Err(_) => Vec::new(),
    }
}

fn save_history(history: &[String]) {
    let path = history_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&path, serialize_history(history));
}

fn filter_suggestions(history: &[String], query: &str, max: usize) -> Vec<String> {
    let q = query.trim().to_ascii_lowercase();
    let mut out = Vec::new();
    for entry in history {
        if q.is_empty() || entry.to_ascii_lowercase().contains(&q) {
            out.push(entry.clone());
            if out.len() >= max {
                break;
            }
        }
    }
    out
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedCommand {
    file: String,
    args: String,
    is_uri: bool,
}

fn is_valid_uri_scheme(prefix: &str) -> bool {
    let bytes = prefix.as_bytes();
    if bytes.len() <= 1 {
        return false;
    }
    if !bytes[0].is_ascii_alphabetic() {
        return false;
    }
    bytes[1..].iter().all(|&b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.')
}

fn parse_command_line(input: &str) -> ParsedCommand {
    if input.is_empty() {
        return ParsedCommand {
            file: String::new(),
            args: String::new(),
            is_uri: false,
        };
    }

    if let Some(colon) = input.find(':') {
        if is_valid_uri_scheme(&input[..colon]) {
            return ParsedCommand {
                file: input.to_string(),
                args: String::new(),
                is_uri: true,
            };
        }
    }

    if Path::new(input).exists() {
        return ParsedCommand {
            file: input.to_string(),
            args: String::new(),
            is_uri: false,
        };
    }

    if let Some(rest) = input.strip_prefix('"') {
        if let Some(close) = rest.find('"') {
            let file = rest[..close].to_string();
            let args = rest[close + 1..].trim().to_string();
            return ParsedCommand {
                file,
                args,
                is_uri: false,
            };
        }
    }

    if let Some(space) = input.find(' ') {
        return ParsedCommand {
            file: input[..space].to_string(),
            args: input[space + 1..].trim().to_string(),
            is_uri: false,
        };
    }

    ParsedCommand {
        file: input.to_string(),
        args: String::new(),
        is_uri: false,
    }
}

fn shell_execute(command: &str, elevated: bool) -> Result<(), String> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let expanded = expand_env_vars(trimmed);
    let parsed = parse_command_line(&expanded);

    let verb = if elevated { Some(to_wide("runas")) } else { None };
    let file_w = to_wide(&parsed.file);
    let args_w = if parsed.args.is_empty() { None } else { Some(to_wide(&parsed.args)) };
    let dir_w = if !parsed.is_uri {
        env::var("USERPROFILE").ok().filter(|p| !p.is_empty() && Path::new(p).is_dir()).map(|p| to_wide(&p))
    } else {
        None
    };

    let ret = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ref().map_or(null(), |v| v.as_ptr()),
            file_w.as_ptr(),
            args_w.as_ref().map_or(null(), |a| a.as_ptr()),
            dir_w.as_ref().map_or(null(), |d| d.as_ptr()),
            SW_SHOWNORMAL,
        )
    };

    if ret > 32 {
        Ok(())
    } else {
        Err(match ret {
            2 => format!("Nie znaleziono pliku: \"{}\"", trimmed),
            3 => format!("Nie znaleziono ścieżki: \"{}\"", trimmed),
            5 => "Odmowa dostępu.".to_string(),
            1223 => "Anulowano podniesienie uprawnień.".to_string(),
            _ => format!("Nie udało się uruchomić \"{}\" (kod {})", trimmed, ret),
        })
    }
}

// ── UI State & Hit Testing ────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HitTarget {
    None,
    CloseBtn,
    InputBox,
    Chip(usize),
    Suggestion(usize),
    CancelBtn,
    RunBtn,
}

struct FontSet {
    title: HFONT,
    subtitle: HFONT,
    input: HFONT,
    chip: HFONT,
    sugg: HFONT,
    hint: HFONT,
    btn: HFONT,
    btn_bold: HFONT,
    badge_text: HFONT,
    icon_lg: HFONT,
    icon_md: HFONT,
    icon_sm: HFONT,
}

impl FontSet {
    fn new(dpi: u32) -> Self {
        let scale = |pt: i32| -((pt * dpi as i32 + 36) / 72);
        let mk = |h: i32, weight: i32, face: &str| unsafe {
            let f = to_wide(face);
            CreateFontW(
                h, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, FF_DONTCARE, f.as_ptr(),
            )
        };
        let mk_icon = |h: i32| {
            let mut f = mk(h, FW_NORMAL, "Segoe Fluent Icons");
            if f.is_null() {
                f = mk(h, FW_NORMAL, "Segoe MDL2 Assets");
            }
            f
        };
        let mk_mono = |h: i32| {
            let mut f = mk(h, FW_NORMAL, "Cascadia Mono");
            if f.is_null() {
                f = mk(h, FW_NORMAL, "Consolas");
            }
            f
        };
        Self {
            title: mk(scale(11), FW_SEMIBOLD, "Segoe UI"),
            subtitle: mk(scale(9), FW_NORMAL, "Segoe UI"),
            input: mk_mono(scale(10)),
            chip: mk_mono(scale(9)),
            sugg: mk_mono(scale(9)),
            hint: mk(scale(8), FW_NORMAL, "Segoe UI"),
            btn: mk(scale(9), FW_MEDIUM, "Segoe UI"),
            btn_bold: mk(scale(9), FW_SEMIBOLD, "Segoe UI"),
            badge_text: mk(scale(8), FW_SEMIBOLD, "Segoe UI"),
            icon_lg: mk_icon(scale(12)),
            icon_md: mk_icon(scale(10)),
            icon_sm: mk_icon(scale(8)),
        }
    }

    fn destroy(&mut self) {
        let handles = [
            self.title, self.subtitle, self.input, self.chip, self.sugg, self.hint,
            self.btn, self.btn_bold, self.badge_text, self.icon_lg, self.icon_md, self.icon_sm,
        ];
        unsafe {
            for h in handles {
                if !h.is_null() {
                    DeleteObject(h as HGDIOBJ);
                }
            }
        }
    }
}

struct BackBuffer {
    hdc: HDC,
    bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    w: i32,
    h: i32,
}

impl BackBuffer {
    fn new() -> Self {
        Self {
            hdc: null_mut(),
            bmp: null_mut(),
            old_bmp: null_mut(),
            w: 0,
            h: 0,
        }
    }

    fn ensure(&mut self, hwnd: HWND, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        if !self.hdc.is_null() && self.w == w && self.h == h {
            return;
        }
        self.destroy();
        unsafe {
            let screen_dc = GetDC(hwnd);
            let mem_dc = CreateCompatibleDC(screen_dc);
            let mem_bmp = CreateCompatibleBitmap(screen_dc, w, h);
            let old = SelectObject(mem_dc, mem_bmp as HGDIOBJ);
            ReleaseDC(hwnd, screen_dc);
            self.hdc = mem_dc;
            self.bmp = mem_bmp;
            self.old_bmp = old;
            self.w = w;
            self.h = h;
        }
    }

    fn destroy(&mut self) {
        unsafe {
            if !self.hdc.is_null() {
                if !self.old_bmp.is_null() {
                    SelectObject(self.hdc, self.old_bmp);
                }
                if !self.bmp.is_null() {
                    DeleteObject(self.bmp as HGDIOBJ);
                }
                DeleteDC(self.hdc);
            }
        }
        self.hdc = null_mut();
        self.bmp = null_mut();
        self.old_bmp = null_mut();
        self.w = 0;
        self.h = 0;
    }
}

struct Layout {
    win_w: i32,
    win_h: i32,
    close_btn: RECT,
    input_box: RECT,
    error_rect: Option<RECT>,
    chip_rects: Vec<RECT>,
    sugg_header_rect: Option<RECT>,
    sugg_rects: Vec<RECT>,
    divider_y: i32,
    footer_hint_rect: RECT,
    cancel_btn: RECT,
    run_btn: RECT,
}

struct AppState {
    hwnd: HWND,
    dpi: u32,
    fonts: FontSet,
    backbuffer: BackBuffer,
    input: String,
    cursor: usize, // char index
    select_all: bool,
    focused: bool,
    caret_on: bool,
    history: Vec<String>,
    suggestions: Vec<String>,
    selected_sugg: Option<usize>,
    draft_text: String,
    error_msg: Option<String>,
    hover: HitTarget,
    pressed: HitTarget,
    tracking_mouse: bool,
    elevate_held: bool,
    layout: Layout,
}

impl AppState {
    fn new(hwnd: HWND, dpi: u32) -> Self {
        let history = load_history();
        let suggestions = filter_suggestions(&history, "", MAX_VISIBLE_SUGGESTIONS);
        let mut s = Self {
            hwnd,
            dpi,
            fonts: FontSet::new(dpi),
            backbuffer: BackBuffer::new(),
            input: String::new(),
            cursor: 0,
            select_all: false,
            focused: true,
            caret_on: true,
            history,
            suggestions,
            selected_sugg: None,
            draft_text: String::new(),
            error_msg: None,
            hover: HitTarget::None,
            pressed: HitTarget::None,
            tracking_mouse: false,
            elevate_held: false,
            layout: Layout {
                win_w: WIN_W,
                win_h: 260,
                close_btn: RECT::default(),
                input_box: RECT::default(),
                error_rect: None,
                chip_rects: Vec::new(),
                sugg_header_rect: None,
                sugg_rects: Vec::new(),
                divider_y: 0,
                footer_hint_rect: RECT::default(),
                cancel_btn: RECT::default(),
                run_btn: RECT::default(),
            },
        };
        s.recompute_layout();
        s
    }

    fn px(&self, logical: i32) -> i32 {
        (logical * self.dpi as i32 + 48) / 96
    }

    fn refresh_suggestions(&mut self) {
        self.suggestions = filter_suggestions(&self.history, &self.input, MAX_VISIBLE_SUGGESTIONS);
        self.selected_sugg = None;
    }

    fn char_len(&self) -> usize {
        self.input.chars().count()
    }

    fn char_to_byte(s: &str, char_idx: usize) -> usize {
        s.char_indices().nth(char_idx).map_or(s.len(), |(b, _)| b)
    }

    fn delete_selection_if_any(&mut self) -> bool {
        if self.select_all {
            self.input.clear();
            self.cursor = 0;
            self.select_all = false;
            return true;
        }
        false
    }

    fn insert_text(&mut self, text: &str) {
        let filtered: String = text.chars().filter(|&c| c != '\r' && c != '\n' && !c.is_control()).collect();
        if filtered.is_empty() {
            return;
        }
        self.delete_selection_if_any();
        let byte_idx = Self::char_to_byte(&self.input, self.cursor);
        self.input.insert_str(byte_idx, &filtered);
        self.cursor += filtered.chars().count();
        self.error_msg = None;
        self.caret_on = true;
        self.refresh_suggestions();
        self.relayout_and_repaint();
    }

    fn backspace(&mut self, word: bool) {
        if self.delete_selection_if_any() {
            self.error_msg = None;
            self.caret_on = true;
            self.refresh_suggestions();
            self.relayout_and_repaint();
            return;
        }
        if self.cursor == 0 {
            return;
        }
        let end = self.cursor;
        let mut start = end - 1;
        if word {
            let chars: Vec<char> = self.input.chars().collect();
            while start > 0 && chars[start - 1].is_whitespace() {
                start -= 1;
            }
            while start > 0 && !chars[start - 1].is_whitespace() {
                start -= 1;
            }
        }
        let b_start = Self::char_to_byte(&self.input, start);
        let b_end = Self::char_to_byte(&self.input, end);
        self.input.drain(b_start..b_end);
        self.cursor = start;
        self.error_msg = None;
        self.caret_on = true;
        self.refresh_suggestions();
        self.relayout_and_repaint();
    }

    fn delete_forward(&mut self) {
        if self.delete_selection_if_any() {
            self.error_msg = None;
            self.caret_on = true;
            self.refresh_suggestions();
            self.relayout_and_repaint();
            return;
        }
        let len = self.char_len();
        if self.cursor >= len {
            return;
        }
        let b_start = Self::char_to_byte(&self.input, self.cursor);
        let b_end = Self::char_to_byte(&self.input, self.cursor + 1);
        self.input.drain(b_start..b_end);
        self.error_msg = None;
        self.caret_on = true;
        self.refresh_suggestions();
        self.relayout_and_repaint();
    }

    fn navigate_suggestions(&mut self, delta: isize) {
        let count = self.suggestions.len();
        if count == 0 {
            return;
        }
        match self.selected_sugg {
            None => {
                if delta > 0 {
                    self.draft_text = self.input.clone();
                    self.selected_sugg = Some(0);
                    self.input = self.suggestions[0].clone();
                } else {
                    self.draft_text = self.input.clone();
                    self.selected_sugg = Some(count - 1);
                    self.input = self.suggestions[count - 1].clone();
                }
            }
            Some(idx) => {
                let next = idx as isize + delta;
                if next < 0 {
                    self.selected_sugg = None;
                    self.input = self.draft_text.clone();
                } else if next as usize >= count {
                    self.selected_sugg = Some(count - 1);
                    self.input = self.suggestions[count - 1].clone();
                } else {
                    let ni = next as usize;
                    self.selected_sugg = Some(ni);
                    self.input = self.suggestions[ni].clone();
                }
            }
        }
        self.cursor = self.char_len();
        self.select_all = false;
        self.error_msg = None;
        self.caret_on = true;
        self.repaint();
    }

    fn execute(&mut self, cmd: String, elevated: bool) {
        let trimmed = cmd.trim();
        if trimmed.is_empty() {
            return;
        }
        match shell_execute(trimmed, elevated) {
            Ok(()) => {
                record_history_entry(&mut self.history, trimmed);
                save_history(&self.history);
                unsafe {
                    DestroyWindow(self.hwnd);
                }
            }
            Err(msg) => {
                self.error_msg = Some(msg);
                self.relayout_and_repaint();
            }
        }
    }

    fn recompute_layout(&mut self) {
        let w = self.px(WIN_W);
        let pad_x = self.px(PAD_X);
        let mut y = self.px(PAD_TOP);

        // Close button in top-right of header
        let close_sz = self.px(30);
        let close_btn = RECT::new(w - pad_x - close_sz, y + self.px(3), w - pad_x, y + self.px(3) + close_sz);
        y += self.px(HEADER_H) + self.px(14);

        // Input box
        let input_h = self.px(INPUT_H);
        let input_box = RECT::new(pad_x, y, w - pad_x, y + input_h);
        y += input_h;

        // Optional error banner
        let error_rect = if self.error_msg.is_some() {
            y += self.px(10);
            let h = self.px(ERROR_H);
            let r = RECT::new(pad_x, y, w - pad_x, y + h);
            y += h;
            Some(r)
        } else {
            None
        };

        // Quick chips row (measure widths with temp DC)
        y += self.px(12);
        let mut chip_rects = Vec::with_capacity(QUICK_CHIPS.len());
        let chip_h = self.px(CHIPS_H);
        let chip_gap = self.px(6);
        let chip_pad = self.px(11);
        let mut cx = pad_x;
        unsafe {
            let dc = GetDC(self.hwnd);
            let old = SelectObject(dc, self.fonts.chip as HGDIOBJ);
            for &chip in QUICK_CHIPS {
                let wide = to_wide_no_nul(chip);
                let mut sz = SIZE { cx: 0, cy: 0 };
                GetTextExtentPoint32W(dc, wide.as_ptr(), wide.len() as i32, &mut sz);
                let cw = sz.cx + chip_pad * 2;
                if cx + cw > w - pad_x && cx > pad_x {
                    cx = pad_x;
                    y += chip_h + self.px(5);
                }
                chip_rects.push(RECT::new(cx, y, cx + cw, y + chip_h));
                cx += cw + chip_gap;
            }
            SelectObject(dc, old);
            ReleaseDC(self.hwnd, dc);
        }
        y += chip_h;

        // Suggestions list
        let mut sugg_header_rect = None;
        let mut sugg_rects = Vec::new();
        if !self.suggestions.is_empty() {
            y += self.px(12);
            let sh = self.px(SUGG_HEADER_H);
            sugg_header_rect = Some(RECT::new(pad_x + self.px(2), y, w - pad_x, y + sh));
            y += sh + self.px(4);
            let rh = self.px(SUGG_ROW_H);
            for _ in 0..self.suggestions.len() {
                sugg_rects.push(RECT::new(pad_x, y, w - pad_x, y + rh));
                y += rh + self.px(2);
            }
        }

        // Hairline divider
        y += self.px(12);
        let divider_y = y;
        y += self.px(13);

        // Footer
        let fh = self.px(FOOTER_H);
        let run_w = self.px(108);
        let cancel_w = self.px(82);
        let btn_gap = self.px(8);
        let run_btn = RECT::new(w - pad_x - run_w, y, w - pad_x, y + fh);
        let cancel_btn = RECT::new(run_btn.left - btn_gap - cancel_w, y, run_btn.left - btn_gap, y + fh);
        let footer_hint_rect = RECT::new(pad_x, y, cancel_btn.left - self.px(12), y + fh);
        y += fh + self.px(PAD_BOTTOM);

        self.layout = Layout {
            win_w: w,
            win_h: y,
            close_btn,
            input_box,
            error_rect,
            chip_rects,
            sugg_header_rect,
            sugg_rects,
            divider_y,
            footer_hint_rect,
            cancel_btn,
            run_btn,
        };
    }

    fn relayout_and_repaint(&mut self) {
        let old_h = self.layout.win_h;
        let old_w = self.layout.win_w;
        self.recompute_layout();
        if self.layout.win_w != old_w || self.layout.win_h != old_h {
            unsafe {
                SetWindowPos(
                    self.hwnd,
                    null_mut(),
                    0,
                    0,
                    self.layout.win_w,
                    self.layout.win_h,
                    SWP_NOZORDER | SWP_NOACTIVATE | 0x0002, // SWP_NOMOVE
                );
                let r = self.px(14) * 2;
                let rgn = CreateRoundRectRgn(0, 0, self.layout.win_w + 1, self.layout.win_h + 1, r, r);
                SetWindowRgn(self.hwnd, rgn, 1);
            }
        }
        self.repaint();
    }

    fn hit_test(&self, x: i32, y: i32) -> HitTarget {
        if self.layout.close_btn.contains(x, y) {
            return HitTarget::CloseBtn;
        }
        if self.layout.input_box.contains(x, y) {
            return HitTarget::InputBox;
        }
        for (i, r) in self.layout.chip_rects.iter().enumerate() {
            if r.contains(x, y) {
                return HitTarget::Chip(i);
            }
        }
        for (i, r) in self.layout.sugg_rects.iter().enumerate() {
            if r.contains(x, y) {
                return HitTarget::Suggestion(i);
            }
        }
        if self.layout.cancel_btn.contains(x, y) {
            return HitTarget::CancelBtn;
        }
        if self.layout.run_btn.contains(x, y) {
            return HitTarget::RunBtn;
        }
        HitTarget::None
    }

    fn repaint(&self) {
        unsafe {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }

    fn copy_to_clipboard(&self) {
        if self.input.is_empty() {
            return;
        }
        let wide = to_wide(&self.input);
        let bytes = wide.len() * 2;
        unsafe {
            if OpenClipboard(self.hwnd) != 0 {
                EmptyClipboard();
                let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
                if !hmem.is_null() {
                    let ptr = GlobalLock(hmem) as *mut u16;
                    if !ptr.is_null() {
                        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                        GlobalUnlock(hmem);
                        if SetClipboardData(CF_UNICODETEXT, hmem).is_null() {
                            GlobalFree(hmem);
                        }
                    } else {
                        GlobalFree(hmem);
                    }
                }
                CloseClipboard();
            }
        }
    }

    fn paste_from_clipboard(&mut self) {
        unsafe {
            if OpenClipboard(self.hwnd) == 0 {
                return;
            }
            let h = GetClipboardData(CF_UNICODETEXT);
            let mut text = None;
            if !h.is_null() {
                let ptr = GlobalLock(h) as *const u16;
                if !ptr.is_null() {
                    let mut len = 0usize;
                    while *ptr.add(len) != 0 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(ptr, len);
                    text = Some(String::from_utf16_lossy(slice));
                    GlobalUnlock(h);
                }
            }
            CloseClipboard();
            if let Some(t) = text {
                self.insert_text(&t);
            }
        }
    }

    fn paint(&mut self, hdc: HDC) {
        let mut rc = RECT::default();
        unsafe {
            GetClientRect(self.hwnd, &mut rc);
        }
        let w = rc.width();
        let h = rc.height();
        if w <= 0 || h <= 0 {
            return;
        }

        self.backbuffer.ensure(self.hwnd, w, h);
        let mdc = self.backbuffer.hdc;
        if mdc.is_null() {
            return;
        }

        unsafe {
            SetBkMode(mdc, TRANSPARENT);

            // Card background & outer border
            let bg_brush = CreateSolidBrush(CARD_BG.to_colorref());
            let card_rect = RECT::new(0, 0, w, h);
            FillRect(mdc, &card_rect, bg_brush);
            DeleteObject(bg_brush as HGDIOBJ);

            let rad = self.px(14);
            draw_round_rect(mdc, RECT::new(0, 0, w, h), rad, None, Some((CARD_BORDER, self.px(1))));

            // Header badge
            let pad_x = self.px(PAD_X);
            let pad_top = self.px(PAD_TOP);
            let badge_sz = self.px(36);
            let badge_rc = RECT::new(pad_x, pad_top, pad_x + badge_sz, pad_top + badge_sz);
            draw_round_rect(mdc, badge_rc, self.px(10), Some(ACCENT_BADGE_BG), Some((ACCENT_BADGE_BORDER, 1)));
            draw_text(mdc, GLYPH_TERMINAL, self.fonts.icon_lg, ACCENT, badge_rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

            // Header title & subtitle
            let title_x = badge_rc.right + self.px(12);
            let title_rc = RECT::new(title_x, pad_top + self.px(1), self.layout.close_btn.left - self.px(8), pad_top + self.px(20));
            draw_text(mdc, "Uruchom", self.fonts.title, TEXT_PRIMARY, title_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            let sub_rc = RECT::new(title_x, pad_top + self.px(20), self.layout.close_btn.left - self.px(8), pad_top + self.px(36));
            draw_text(mdc, "Otwórz program, folder, dokument lub adres URL", self.fonts.subtitle, TEXT_MUTED, sub_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);

            // Close button
            let close_bg = if self.pressed == HitTarget::CloseBtn {
                Some(SURFACE_PRESSED)
            } else if self.hover == HitTarget::CloseBtn {
                Some(SURFACE_HOVER)
            } else {
                None
            };
            if let Some(c) = close_bg {
                draw_round_rect(mdc, self.layout.close_btn, self.px(15), Some(c), None);
            }
            let close_fg = if self.hover == HitTarget::CloseBtn || self.pressed == HitTarget::CloseBtn {
                TEXT_PRIMARY
            } else {
                TEXT_MUTED
            };
            draw_text(mdc, GLYPH_CLOSE, self.fonts.icon_sm, close_fg, self.layout.close_btn, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

            // Input box with #E05A2B focus ring
            let ring_color = if self.focused { ACCENT } else { CARD_BORDER };
            let ring_w = if self.focused { self.px(2).max(1) } else { 1 };
            draw_round_rect(mdc, self.layout.input_box, self.px(10), Some(INPUT_BG), Some((ring_color, ring_w)));

            // Terminal icon inside input
            let ib = self.layout.input_box;
            let in_glyph_rc = RECT::new(ib.left + self.px(12), ib.top, ib.left + self.px(32), ib.bottom);
            draw_text(mdc, GLYPH_TERMINAL, self.fonts.icon_md, ACCENT, in_glyph_rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

            // Enter key badge on right
            let eb_w = self.px(42);
            let eb_h = self.px(22);
            let eb_rc = RECT::new(
                ib.right - self.px(10) - eb_w,
                ib.top + (ib.height() - eb_h) / 2,
                ib.right - self.px(10),
                ib.top + (ib.height() + eb_h) / 2,
            );
            draw_round_rect(mdc, eb_rc, self.px(5), Some(SURFACE_RAISED), Some((CARD_BORDER, 1)));
            draw_text(mdc, "Enter", self.fonts.badge_text, TEXT_MUTED, eb_rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

            // Input text or placeholder + caret
            let text_rc = RECT::new(in_glyph_rc.right + self.px(8), ib.top + 1, eb_rc.left - self.px(10), ib.bottom - 1);
            if self.input.is_empty() {
                draw_text(
                    mdc,
                    "Wpisz polecenie, np. wt, cmd, C:\\ lub https://...",
                    self.fonts.subtitle,
                    TEXT_PLACEHOLDER,
                    text_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                );
                if self.focused && self.caret_on {
                    let cx = text_rc.left;
                    let cy1 = ib.top + self.px(10);
                    let cy2 = ib.bottom - self.px(10);
                    draw_line(mdc, cx, cy1, cx, cy2, ACCENT, self.px(2).max(1));
                }
            } else {
                let old_font = SelectObject(mdc, self.fonts.input as HGDIOBJ);
                let full_w = to_wide_no_nul(&self.input);
                let mut total_sz = SIZE { cx: 0, cy: 0 };
                GetTextExtentPoint32W(mdc, full_w.as_ptr(), full_w.len() as i32, &mut total_sz);

                if self.select_all {
                    let sel_w = total_sz.cx.min(text_rc.width());
                    let sel_rc = RECT::new(text_rc.left, ib.top + self.px(8), text_rc.left + sel_w, ib.bottom - self.px(8));
                    let sel_bg = CARD_BG.blend(ACCENT, 0.45);
                    let br = CreateSolidBrush(sel_bg.to_colorref());
                    FillRect(mdc, &sel_rc, br);
                    DeleteObject(br as HGDIOBJ);
                }

                SelectObject(mdc, old_font);
                draw_text(mdc, &self.input, self.fonts.input, TEXT_PRIMARY, text_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);

                if self.focused && self.caret_on && !self.select_all {
                    let byte_idx = Self::char_to_byte(&self.input, self.cursor);
                    let prefix_w = to_wide_no_nul(&self.input[..byte_idx]);
                    let old_font = SelectObject(mdc, self.fonts.input as HGDIOBJ);
                    let mut p_sz = SIZE { cx: 0, cy: 0 };
                    GetTextExtentPoint32W(mdc, prefix_w.as_ptr(), prefix_w.len() as i32, &mut p_sz);
                    SelectObject(mdc, old_font);
                    let cx = (text_rc.left + p_sz.cx).min(text_rc.right - 1);
                    let cy1 = ib.top + self.px(10);
                    let cy2 = ib.bottom - self.px(10);
                    draw_line(mdc, cx, cy1, cx, cy2, ACCENT, self.px(2).max(1));
                }
            }

            // Error banner
            if let (Some(er), Some(ref msg)) = (self.layout.error_rect, &self.error_msg) {
                draw_round_rect(mdc, er, self.px(8), Some(ERROR_BG), Some((ERROR_BORDER, 1)));
                let ic_rc = RECT::new(er.left + self.px(10), er.top, er.left + self.px(28), er.bottom);
                draw_text(mdc, GLYPH_WARNING, self.fonts.icon_md, ERROR_FG, ic_rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                let msg_rc = RECT::new(ic_rc.right + self.px(6), er.top, er.right - self.px(10), er.bottom);
                draw_text(mdc, msg, self.fonts.subtitle, ERROR_FG, msg_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
            }

            // Quick chips
            for (i, &chip) in QUICK_CHIPS.iter().enumerate() {
                if let Some(&cr) = self.layout.chip_rects.get(i) {
                    let is_hover = self.hover == HitTarget::Chip(i);
                    let is_press = self.pressed == HitTarget::Chip(i);
                    let (bg, border, fg) = if is_press {
                        (SURFACE_PRESSED, ACCENT, TEXT_PRIMARY)
                    } else if is_hover {
                        (SURFACE_HOVER.blend(ACCENT, 0.16), ACCENT, TEXT_PRIMARY)
                    } else {
                        (SURFACE_RAISED, CARD_BORDER, TEXT_SECONDARY)
                    };
                    draw_round_rect(mdc, cr, self.px(12), Some(bg), Some((border, 1)));
                    draw_text(mdc, chip, self.fonts.chip, fg, cr, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                }
            }

            // Suggestions
            if let Some(shr) = self.layout.sugg_header_rect {
                let header_txt = if self.input.trim().is_empty() {
                    format!("Ostatnie polecenia ({})", self.history.len())
                } else {
                    "Sugestie z historii".to_string()
                };
                draw_text(mdc, &header_txt, self.fonts.badge_text, TEXT_MUTED, shr, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

                for (i, entry) in self.suggestions.iter().enumerate() {
                    if let Some(&sr) = self.layout.sugg_rects.get(i) {
                        let is_sel = self.selected_sugg == Some(i);
                        let is_hover = self.hover == HitTarget::Suggestion(i);
                        let is_press = self.pressed == HitTarget::Suggestion(i);
                        let active = is_sel || is_hover;
                        if is_press {
                            draw_round_rect(mdc, sr, self.px(8), Some(SURFACE_HOVER), Some((SUBTLE_LINE, 1)));
                        } else if active {
                            draw_round_rect(mdc, sr, self.px(8), Some(SURFACE_RAISED), Some((if is_sel { ACCENT } else { SUBTLE_LINE }, 1)));
                        }
                        let ic_rc = RECT::new(sr.left + self.px(10), sr.top, sr.left + self.px(28), sr.bottom);
                        let ic_fg = if active { ACCENT } else { TEXT_MUTED };
                        draw_text(mdc, GLYPH_HISTORY, self.fonts.icon_sm, ic_fg, ic_rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

                        let right_pad = if active { self.px(66) } else { self.px(12) };
                        let txt_rc = RECT::new(ic_rc.right + self.px(6), sr.top, sr.right - right_pad, sr.bottom);
                        let txt_fg = if active { TEXT_PRIMARY } else { TEXT_SECONDARY };
                        draw_text(mdc, entry, self.fonts.sugg, txt_fg, txt_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);

                        if active {
                            let hint_rc = RECT::new(sr.right - self.px(62), sr.top, sr.right - self.px(10), sr.bottom);
                            draw_text(mdc, "Uruchom", self.fonts.badge_text, ACCENT, hint_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                        }
                    }
                }
            }

            // Divider
            draw_line(mdc, pad_x, self.layout.divider_y, w - pad_x, self.layout.divider_y, SUBTLE_LINE, 1);

            // Footer hint
            let hr = self.layout.footer_hint_rect;
            if self.elevate_held {
                let ic_rc = RECT::new(hr.left, hr.top, hr.left + self.px(16), hr.bottom);
                draw_text(mdc, GLYPH_SHIELD, self.fonts.icon_sm, ACCENT, ic_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                let tx_rc = RECT::new(ic_rc.right + self.px(4), hr.top, hr.right, hr.bottom);
                draw_text(mdc, "Tryb administratora (Ctrl+Shift+Enter)", self.fonts.hint, ACCENT, tx_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
            } else {
                draw_text(mdc, "Ctrl+Shift+Enter  Admin  •  ↑↓  Historia", self.fonts.hint, TEXT_MUTED, hr, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
            }

            // Cancel pill button
            let (cbg, cfg) = if self.pressed == HitTarget::CancelBtn {
                (SURFACE_PRESSED, TEXT_PRIMARY)
            } else if self.hover == HitTarget::CancelBtn {
                (SURFACE_HOVER, TEXT_PRIMARY)
            } else {
                (SURFACE_RAISED, TEXT_SECONDARY)
            };
            draw_round_rect(mdc, self.layout.cancel_btn, self.px(16), Some(cbg), Some((CARD_BORDER, 1)));
            draw_text(mdc, "Anuluj", self.fonts.btn, cfg, self.layout.cancel_btn, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

            // Run pill button
            let rbg = if self.pressed == HitTarget::RunBtn {
                ACCENT_PRESSED
            } else if self.hover == HitTarget::RunBtn {
                ACCENT_HOVER
            } else {
                ACCENT
            };
            let rb = self.layout.run_btn;
            draw_round_rect(mdc, rb, self.px(16), Some(rbg), None);
            let run_label = if self.elevate_held { "Admin" } else { "Uruchom" };
            let run_icon = if self.elevate_held { GLYPH_SHIELD } else { GLYPH_PLAY };
            let content_rc = RECT::new(rb.left + self.px(14), rb.top, rb.right - self.px(14), rb.bottom);
            let ic_w = self.px(14);
            let ic_rc = RECT::new(content_rc.left + self.px(4), rb.top, content_rc.left + self.px(4) + ic_w, rb.bottom);
            draw_text(mdc, run_icon, self.fonts.icon_sm, WHITE, ic_rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            let lbl_rc = RECT::new(ic_rc.right + self.px(4), rb.top, content_rc.right, rb.bottom);
            draw_text(mdc, run_label, self.fonts.btn_bold, WHITE, lbl_rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

            // Blit cached backbuffer to window DC
            BitBlt(hdc, 0, 0, w, h, mdc, 0, 0, SRCCOPY);
        }
    }
}

// ── GDI Draw Helpers ──────────────────────────────────────────────────────────

unsafe fn draw_round_rect(hdc: HDC, rc: RECT, radius: i32, fill: Option<Rgb>, border: Option<(Rgb, i32)>) {
    let brush = match fill {
        Some(c) => CreateSolidBrush(c.to_colorref()) as HGDIOBJ,
        None => GetStockObject(NULL_BRUSH),
    };
    let pen = match border {
        Some((c, width)) => CreatePen(PS_SOLID, width, c.to_colorref()),
        None => CreatePen(PS_NULL, 0, 0),
    };
    let old_b = SelectObject(hdc, brush);
    let old_p = SelectObject(hdc, pen as HGDIOBJ);
    let d = radius * 2;
    RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, d, d);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    if fill.is_some() {
        DeleteObject(brush);
    }
    DeleteObject(pen as HGDIOBJ);
}

unsafe fn draw_line(hdc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, color: Rgb, width: i32) {
    let pen = CreatePen(PS_SOLID, width, color.to_colorref());
    let old = SelectObject(hdc, pen as HGDIOBJ);
    MoveToEx(hdc, x1, y1, null_mut());
    LineTo(hdc, x2, y2);
    SelectObject(hdc, old);
    DeleteObject(pen as HGDIOBJ);
}

unsafe fn draw_text(hdc: HDC, text: &str, font: HFONT, color: Rgb, mut rc: RECT, flags: UINT) {
    let old = SelectObject(hdc, font as HGDIOBJ);
    SetTextColor(hdc, color.to_colorref());
    let wide = to_wide_no_nul(text);
    DrawTextW(hdc, wide.as_ptr(), wide.len() as i32, &mut rc, flags);
    SelectObject(hdc, old);
}

fn is_elevate_held() -> bool {
    unsafe { (GetKeyState(VK_CONTROL) < 0) && (GetKeyState(VK_SHIFT) < 0) }
}

fn is_ctrl_held() -> bool {
    unsafe { GetKeyState(VK_CONTROL) < 0 }
}

fn loword_i32(lp: LPARAM) -> i32 {
    (lp & 0xFFFF) as i16 as i32
}

fn hiword_i32(lp: LPARAM) -> i32 {
    ((lp >> 16) & 0xFFFF) as i16 as i32
}

// ── Window Procedure ──────────────────────────────────────────────────────────

const GWLP_USERDATA: i32 = -21;

unsafe fn get_state<'a>(hwnd: HWND) -> Option<&'a mut AppState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = std::mem::zeroed::<PAINTSTRUCT>();
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(state) = get_state(hwnd) {
                state.paint(hdc);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_SIZE => {
            if let Some(state) = get_state(hwnd) {
                let w = (lparam & 0xFFFF) as i32;
                let h = ((lparam >> 16) & 0xFFFF) as i32;
                state.backbuffer.ensure(hwnd, w, h);
            }
            0
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) == WA_INACTIVE {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_SETFOCUS => {
            if let Some(state) = get_state(hwnd) {
                state.focused = true;
                state.caret_on = true;
                state.repaint();
            }
            0
        }
        WM_KILLFOCUS => {
            if let Some(state) = get_state(hwnd) {
                state.focused = false;
                state.repaint();
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_CARET {
                if let Some(state) = get_state(hwnd) {
                    if state.focused {
                        state.caret_on = !state.caret_on;
                        state.repaint();
                    }
                }
            }
            0
        }
        WM_SETCURSOR => {
            if (lparam & 0xFFFF) == HTCLIENT {
                if let Some(state) = get_state(hwnd) {
                    let cur = match state.hover {
                        HitTarget::InputBox => IDC_IBEAM,
                        HitTarget::CloseBtn
                        | HitTarget::Chip(_)
                        | HitTarget::Suggestion(_)
                        | HitTarget::CancelBtn
                        | HitTarget::RunBtn => IDC_HAND,
                        HitTarget::None => IDC_ARROW,
                    };
                    SetCursor(LoadCursorW(null_mut(), cur));
                    return 1;
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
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
                    TrackMouseEvent(&mut tme);
                    state.tracking_mouse = true;
                }
                let x = loword_i32(lparam);
                let y = hiword_i32(lparam);
                let hit = state.hit_test(x, y);
                if hit != state.hover {
                    state.hover = hit;
                    state.repaint();
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Some(state) = get_state(hwnd) {
                state.tracking_mouse = false;
                if state.hover != HitTarget::None || state.pressed != HitTarget::None {
                    state.hover = HitTarget::None;
                    state.pressed = HitTarget::None;
                    state.repaint();
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            if let Some(state) = get_state(hwnd) {
                let x = loword_i32(lparam);
                let y = hiword_i32(lparam);
                let hit = state.hit_test(x, y);
                state.pressed = hit;
                if hit == HitTarget::InputBox {
                    state.select_all = false;
                    state.cursor = state.char_len();
                    state.caret_on = true;
                }
                state.repaint();
            }
            0
        }
        WM_LBUTTONUP => {
            if let Some(state) = get_state(hwnd) {
                let x = loword_i32(lparam);
                let y = hiword_i32(lparam);
                let hit = state.hit_test(x, y);
                let was_pressed = state.pressed;
                state.pressed = HitTarget::None;
                let elevated = is_elevate_held();
                if hit == was_pressed {
                    match hit {
                        HitTarget::CloseBtn | HitTarget::CancelBtn => {
                            DestroyWindow(hwnd);
                            return 0;
                        }
                        HitTarget::RunBtn => {
                            let cmd = state.input.clone();
                            state.execute(cmd, elevated);
                            return 0;
                        }
                        HitTarget::Chip(i) => {
                            if let Some(&chip) = QUICK_CHIPS.get(i) {
                                state.execute(chip.to_string(), elevated);
                                return 0;
                            }
                        }
                        HitTarget::Suggestion(i) => {
                            if let Some(entry) = state.suggestions.get(i).cloned() {
                                state.execute(entry, elevated);
                                return 0;
                            }
                        }
                        _ => {}
                    }
                }
                state.repaint();
            }
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if let Some(state) = get_state(hwnd) {
                let elev = is_elevate_held();
                if elev != state.elevate_held {
                    state.elevate_held = elev;
                    state.repaint();
                }
                let ctrl = is_ctrl_held();
                match wparam {
                    VK_ESCAPE => {
                        DestroyWindow(hwnd);
                    }
                    VK_RETURN => {
                        let cmd = state.input.clone();
                        state.execute(cmd, elev);
                    }
                    VK_UP => state.navigate_suggestions(-1),
                    VK_DOWN => state.navigate_suggestions(1),
                    VK_BACK => state.backspace(ctrl),
                    VK_DELETE => state.delete_forward(),
                    VK_LEFT => {
                        state.select_all = false;
                        if state.cursor > 0 {
                            state.cursor -= 1;
                        }
                        state.caret_on = true;
                        state.repaint();
                    }
                    VK_RIGHT => {
                        state.select_all = false;
                        let len = state.char_len();
                        if state.cursor < len {
                            state.cursor += 1;
                        }
                        state.caret_on = true;
                        state.repaint();
                    }
                    VK_HOME => {
                        state.select_all = false;
                        state.cursor = 0;
                        state.caret_on = true;
                        state.repaint();
                    }
                    VK_END => {
                        state.select_all = false;
                        state.cursor = state.char_len();
                        state.caret_on = true;
                        state.repaint();
                    }
                    0x41 if ctrl => {
                        // Ctrl+A
                        state.select_all = !state.input.is_empty();
                        state.repaint();
                    }
                    0x43 if ctrl => {
                        // Ctrl+C
                        state.copy_to_clipboard();
                    }
                    0x58 if ctrl => {
                        // Ctrl+X
                        state.copy_to_clipboard();
                        if state.select_all {
                            state.input.clear();
                            state.cursor = 0;
                            state.select_all = false;
                            state.refresh_suggestions();
                            state.relayout_and_repaint();
                        }
                    }
                    0x56 if ctrl => {
                        // Ctrl+V
                        state.paste_from_clipboard();
                    }
                    _ => {}
                }
            }
            0
        }
        WM_KEYUP | WM_SYSKEYUP => {
            if let Some(state) = get_state(hwnd) {
                let elev = is_elevate_held();
                if elev != state.elevate_held {
                    state.elevate_held = elev;
                    state.repaint();
                }
            }
            0
        }
        WM_CHAR => {
            if let Some(state) = get_state(hwnd) {
                if !is_ctrl_held() {
                    if let Some(ch) = char::from_u32(wparam as u32) {
                        if !ch.is_control() {
                            let mut buf = [0u8; 4];
                            state.insert_text(ch.encode_utf8(&mut buf));
                        }
                    }
                }
            }
            0
        }
        WM_DPICHANGED => {
            if let Some(state) = get_state(hwnd) {
                let new_dpi = (wparam & 0xFFFF) as u32;
                if new_dpi > 0 && new_dpi != state.dpi {
                    state.dpi = new_dpi;
                    state.fonts.destroy();
                    state.fonts = FontSet::new(new_dpi);
                    state.relayout_and_repaint();
                }
            }
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_CARET);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let mut boxed = Box::from_raw(ptr);
                boxed.backbuffer.destroy();
                boxed.fonts.destroy();
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ── Entry Point ───────────────────────────────────────────────────────────────

fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let hinst = GetModuleHandleW(null());
        let class_name = to_wide("FerrisRunWindowClass");
        let wc = WNDCLASSEXW {
            cb_size: std::mem::size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfn_wnd_proc: Some(wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinst,
            h_icon: null_mut(),
            h_cursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbr_background: null_mut(),
            lpsz_menu_name: null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: null_mut(),
        };
        RegisterClassExW(&wc);

        let title = to_wide("Ferris Run");
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            WIN_W,
            260,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );
        if hwnd.is_null() {
            return;
        }

        let mut dpi = GetDpiForWindow(hwnd);
        if dpi == 0 {
            dpi = 96;
        }

        let state = Box::new(AppState::new(hwnd, dpi));
        let win_w = state.layout.win_w;
        let win_h = state.layout.win_h;
        let rad = state.px(14) * 2;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

        // Center horizontally and place slightly above center (27% of work area height)
        let mut work = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut RECT as *mut c_void, 0);
        let x = work.left + (work.width() - win_w) / 2;
        let y = work.top + (work.height() * 27) / 100;
        SetWindowPos(hwnd, null_mut(), x, y, win_w, win_h, SWP_NOZORDER);

        // DWM Fluent 2 rounded corners, dark mode, subtle #33383E border
        let dark: BOOL = 1;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const BOOL as *const c_void,
            std::mem::size_of::<BOOL>() as DWORD,
        );
        let corner: DWORD = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const DWORD as *const c_void,
            std::mem::size_of::<DWORD>() as DWORD,
        );
        let border_col: DWORD = CARD_BORDER.to_colorref();
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_col as *const DWORD as *const c_void,
            std::mem::size_of::<DWORD>() as DWORD,
        );

        let rgn = CreateRoundRectRgn(0, 0, win_w + 1, win_h + 1, rad, rad);
        SetWindowRgn(hwnd, rgn, 1);

        SetTimer(hwnd, TIMER_CARET, CARET_BLINK_MS, null());
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
        UpdateWindow(hwnd);

        let mut msg = std::mem::zeroed::<MSG>();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

// ── Unit Tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_to_colorref_bgr_order() {
        assert_eq!(ACCENT.to_colorref(), 0x002B_5AE0);
        assert_eq!(CARD_BG.to_colorref(), 0x0024_211E);
        assert_eq!(CARD_BORDER.to_colorref(), 0x003E_3833);
    }

    #[test]
    fn parse_uri_schemes() {
        let p = parse_command_line("https://example.com/test?a=1");
        assert!(p.is_uri);
        assert_eq!(p.file, "https://example.com/test?a=1");
        assert_eq!(p.args, "");

        let p2 = parse_command_line("ms-settings:display");
        assert!(p2.is_uri);
        assert_eq!(p2.file, "ms-settings:display");
    }

    #[test]
    fn parse_quoted_and_unquoted_args() {
        let q = parse_command_line("\"C:\\Program Files\\App\\app.exe\" --flag \"val\"");
        assert!(!q.is_uri);
        assert_eq!(q.file, "C:\\Program Files\\App\\app.exe");
        assert_eq!(q.args, "--flag \"val\"");

        let u = parse_command_line("cmd /k echo hi");
        assert!(!u.is_uri);
        assert_eq!(u.file, "cmd");
        assert_eq!(u.args, "/k echo hi");

        let s = parse_command_line("notepad");
        assert!(!s.is_uri);
        assert_eq!(s.file, "notepad");
        assert_eq!(s.args, "");
    }

    #[test]
    fn history_dedup_prepend_and_cap() {
        let mut h = load_history_from_str("wt\nCMD\ncmd\n  \nregedit\n");
        assert_eq!(h, vec!["wt", "CMD", "regedit"]);

        record_history_entry(&mut h, "cmd");
        assert_eq!(h, vec!["cmd", "wt", "regedit"]);

        for i in 0..40 {
            record_history_entry(&mut h, &format!("app-{i}"));
        }
        assert_eq!(h.len(), MAX_HISTORY_ENTRIES);
        assert_eq!(h[0], "app-39");

        let roundtrip = load_history_from_str(&serialize_history(&h));
        assert_eq!(roundtrip, h);
    }

    #[test]
    fn filter_suggestions_case_insensitive_and_limited() {
        let h = vec![
            "wt".to_string(),
            "explorer".to_string(),
            "cmd /k dir".to_string(),
            "regedit".to_string(),
            "taskmgr".to_string(),
            "ms-settings:".to_string(),
            "cmd /c cls".to_string(),
        ];
        let all = filter_suggestions(&h, "", 5);
        assert_eq!(all.len(), 5);
        assert_eq!(all[0], "wt");

        let cmds = filter_suggestions(&h, "CMD", 5);
        assert_eq!(cmds, vec!["cmd /k dir", "cmd /c cls"]);

        let none = filter_suggestions(&h, "zzzz", 5);
        assert!(none.is_empty());
    }
}
