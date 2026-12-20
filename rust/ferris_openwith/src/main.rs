#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(non_snake_case, non_camel_case_types, dead_code, clippy::missing_safety_doc)]

use std::ffi::{c_void, OsStr};
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;

// ---------------------------------------------------------------------------
// Theme palette (COLORREF = 0x00BBGGRR) — Dark Fluent 2
// ---------------------------------------------------------------------------
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const COL_BG: u32 = rgb(0x1E, 0x21, 0x24); // #1E2124
const COL_HEADER_BG: u32 = rgb(0x1A, 0x1D, 0x20); // slightly deeper header
const COL_CARD: u32 = rgb(0x27, 0x27, 0x27); // #272727
const COL_CARD_HOVER: u32 = rgb(0x31, 0x33, 0x37); // hover card
const COL_CARD_SEL: u32 = rgb(0x2F, 0x27, 0x24); // subtle warm selected card
const COL_BORDER: u32 = rgb(0x30, 0x30, 0x30); // #303030
const COL_BORDER_LIGHT: u32 = rgb(0x3D, 0x3D, 0x40);
const COL_ACCENT: u32 = rgb(0xE0, 0x5A, 0x2B); // #E05A2B
const COL_ACCENT_HOVER: u32 = rgb(0xEC, 0x6B, 0x3E);
const COL_ACCENT_PRESS: u32 = rgb(0xC6, 0x4B, 0x20);
const COL_ACCENT_SOFT: u32 = rgb(0x3B, 0x27, 0x21); // badge bg
const COL_TEXT: u32 = rgb(0xF2, 0xF2, 0xF2);
const COL_TEXT_SUB: u32 = rgb(0xA8, 0xAB, 0xB2);
const COL_TEXT_MUTED: u32 = rgb(0x78, 0x7C, 0x84);
const COL_BADGE_BG: u32 = rgb(0x2E, 0x32, 0x38);
const COL_CLOSE_HOVER: u32 = rgb(0xC4, 0x2B, 0x1C);
const COL_FOOTER_BG: u32 = rgb(0x1B, 0x1D, 0x20);
const COL_WHITE: u32 = rgb(0xFF, 0xFF, 0xFF);
const COL_BTN_SEC_HOVER: u32 = rgb(0x34, 0x36, 0x3A);
const COL_BTN_SEC_PRESS: u32 = rgb(0x22, 0x23, 0x26);

// ---------------------------------------------------------------------------
// Win32 types & constants
// ---------------------------------------------------------------------------
type BOOL = i32;
type UINT = u32;
type DWORD = u32;
type WORD = u16;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type HWND = *mut c_void;
type HDC = *mut c_void;
type HBITMAP = *mut c_void;
type HINSTANCE = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HBRUSH = *mut c_void;
type HFONT = *mut c_void;
type HGDIOBJ = *mut c_void;
type HPEN = *mut c_void;
type HMENU = *mut c_void;
type WndProc = unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl RECT {
    const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
    const fn width(&self) -> i32 {
        self.right - self.left
    }
    const fn height(&self) -> i32 {
        self.bottom - self.top
    }
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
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
    lpfn_wnd_proc: Option<WndProc>,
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
struct OPENFILENAMEW {
    l_struct_size: DWORD,
    hwnd_owner: HWND,
    h_instance: HINSTANCE,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: DWORD,
    n_filter_index: DWORD,
    lpstr_file: *mut u16,
    n_max_file: DWORD,
    lpstr_file_title: *mut u16,
    n_max_file_title: DWORD,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: DWORD,
    n_file_offset: WORD,
    n_file_extension: WORD,
    lpstr_def_ext: *const u16,
    l_cust_data: LPARAM,
    lpfn_hook: *const c_void,
    lp_template_name: *const u16,
    pv_reserved: *mut c_void,
    dw_reserved: DWORD,
    flags_ex: DWORD,
}

// Window styles
const WS_POPUP: DWORD = 0x8000_0000;
const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
const WS_EX_TOPMOST: DWORD = 0x0000_0008;
const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;
const CS_DBLCLKS: UINT = 0x0008;
const CS_DROPSHADOW: UINT = 0x0002_0000;

// Messages
const WM_DESTROY: UINT = 0x0002;
const WM_SIZE: UINT = 0x0005;
const WM_ACTIVATE: UINT = 0x0006;
const WM_PAINT: UINT = 0x000F;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_SETCURSOR: UINT = 0x0020;
const WM_NCHITTEST: UINT = 0x0084;
const WM_KEYDOWN: UINT = 0x0100;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_LBUTTONDBLCLK: UINT = 0x0203;
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_DPICHANGED: UINT = 0x02E0;

// Hit test & activate
const HTCLIENT: LRESULT = 1;
const HTCAPTION: LRESULT = 2;
const WA_INACTIVE: usize = 0;

// Virtual keys
const VK_RETURN: usize = 0x0D;
const VK_ESCAPE: usize = 0x1B;
const VK_UP: usize = 0x26;
const VK_DOWN: usize = 0x28;
const VK_HOME: usize = 0x24;
const VK_END: usize = 0x23;

// Show / SPI / Cursors
const SW_SHOW: i32 = 5;
const SW_SHOWNORMAL: i32 = 1;
const SPI_GETWORKAREA: UINT = 0x0030;
const IDC_ARROW: *const u16 = 32512 as *const u16;
const IDC_HAND: *const u16 = 32649 as *const u16;
const TME_LEAVE: DWORD = 0x0000_0002;
const GWLP_USERDATA: i32 = -21;

// DWM attributes
const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
const DWMWA_BORDER_COLOR: DWORD = 34;
const DWMWCP_ROUND: i32 = 2;

// GDI constants
const TRANSPARENT: i32 = 1;
const SRCCOPY: DWORD = 0x00CC_0020;
const PS_SOLID: i32 = 0;
const PS_NULL: i32 = 5;
const NULL_BRUSH: i32 = 5;
const FW_NORMAL: i32 = 400;
const FW_MEDIUM: i32 = 500;
const FW_SEMIBOLD: i32 = 600;
const FW_BOLD: i32 = 700;
const DEFAULT_CHARSET: DWORD = 1;
const OUT_DEFAULT_PRECIS: DWORD = 0;
const CLIP_DEFAULT_PRECIS: DWORD = 0;
const CLEARTYPE_QUALITY: DWORD = 5;
const DEFAULT_PITCH: DWORD = 0;
const DT_LEFT: UINT = 0x0000;
const DT_CENTER: UINT = 0x0001;
const DT_VCENTER: UINT = 0x0004;
const DT_SINGLELINE: UINT = 0x0020;
const DT_NOPREFIX: UINT = 0x0800;
const DT_END_ELLIPSIS: UINT = 0x8000;
const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

// OpenFileName flags
const OFN_FILEMUSTEXIST: DWORD = 0x0000_1000;
const OFN_PATHMUSTEXIST: DWORD = 0x0000_0800;
const OFN_HIDEREADONLY: DWORD = 0x0000_0004;
const OFN_NOCHANGEDIR: DWORD = 0x0000_0008;

// ---------------------------------------------------------------------------
// Win32 FFI imports
// ---------------------------------------------------------------------------
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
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
    fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn PostQuitMessage(nExitCode: i32);
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    fn SystemParametersInfoW(
        uiAction: UINT,
        uiParam: UINT,
        pvParam: *mut c_void,
        fWinIni: UINT,
    ) -> BOOL;
    fn FillRect(hDC: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn DrawTextW(
        hdc: HDC,
        lpchText: *const u16,
        cchText: i32,
        lprc: *mut RECT,
        format: UINT,
    ) -> i32;
    fn SetWindowLongPtrW(hWnd: HWND, nIndex: i32, dwNewLong: isize) -> isize;
    fn GetWindowLongPtrW(hWnd: HWND, nIndex: i32) -> isize;
    fn SetProcessDpiAwarenessContext(value: isize) -> BOOL;
    fn GetDpiForSystem() -> UINT;
    fn GetDpiForWindow(hwnd: HWND) -> UINT;
    fn SetCapture(hWnd: HWND) -> HWND;
    fn ReleaseCapture() -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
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
    fn CreateSolidBrush(color: u32) -> HBRUSH;
    fn CreatePen(iStyle: i32, cWidth: i32, color: u32) -> HPEN;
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
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: *const c_void,
        cbAttribute: DWORD,
    ) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: HWND,
        lpOperation: *const u16,
        lpFile: *const u16,
        lpParameters: *const u16,
        lpDirectory: *const u16,
        nShowCmd: i32,
    ) -> isize;
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(lpofn: *mut OPENFILENAMEW) -> BOOL;
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------
fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn wide_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn scale(px: i32, dpi: u32) -> i32 {
    ((px as i64 * dpi as i64 + 48) / 96) as i32
}

fn ferris_dir() -> PathBuf {
    if let Some(user_profile) = std::env::var_os("USERPROFILE") {
        let p = PathBuf::from(user_profile).join(".config").join("ferris-bar");
        if p.exists() {
            return p;
        }
    }
    PathBuf::from(r"C:\Users\v3nn7\.config\ferris-bar")
}

fn ini_path() -> PathBuf {
    ferris_dir().join("openwith.ini")
}

fn extract_extension(path: &str) -> String {
    let trimmed = path.trim().trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        return String::new();
    }
    let name = Path::new(trimmed)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if let Some(dot) = name.rfind('.') {
        if dot > 0 && dot + 1 < name.len() {
            return format!(".{}", name[dot + 1..].to_ascii_lowercase());
        }
    }
    String::new()
}

fn center_in_work_area(wa: RECT, win_w: i32, win_h: i32) -> RECT {
    let avail_w = wa.width().max(1);
    let avail_h = wa.height().max(1);
    let w = win_w.min(avail_w);
    let h = win_h.min(avail_h);
    let x = wa.left + (avail_w - w) / 2;
    let y = wa.top + (avail_h - h) / 2;
    RECT::new(x, y, x + w, y + h)
}

// ---------------------------------------------------------------------------
// App choices & INI persistence
// ---------------------------------------------------------------------------
#[derive(Clone, Debug, PartialEq, Eq)]
struct AppChoice {
    id: &'static str,
    name: String,
    subtitle: String,
    exe: String,
    icon_glyph: &'static str,
    badge: String,
    is_browse: bool,
}

fn load_ini_associations(content: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut in_section = true;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let sec = line[1..line.len() - 1].trim().to_ascii_lowercase();
            in_section = sec == "associations" || sec == "openwith";
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let mut ext = k.trim().to_ascii_lowercase();
            if !ext.is_empty() && !ext.starts_with('.') {
                ext.insert(0, '.');
            }
            let val = v.trim().to_string();
            if !ext.is_empty() && !val.is_empty() {
                if let Some(existing) = out.iter_mut().find(|(e, _)| *e == ext) {
                    existing.1 = val;
                } else {
                    out.push((ext, val));
                }
            }
        }
    }
    out
}

fn upsert_ini_association(content: &str, ext: &str, exe: &str) -> String {
    let mut norm_ext = ext.trim().to_ascii_lowercase();
    if !norm_ext.is_empty() && !norm_ext.starts_with('.') {
        norm_ext.insert(0, '.');
    }
    let mut pairs = load_ini_associations(content);
    if !norm_ext.is_empty() && !exe.trim().is_empty() {
        if let Some(existing) = pairs.iter_mut().find(|(e, _)| *e == norm_ext) {
            existing.1 = exe.trim().to_string();
        } else {
            pairs.push((norm_ext, exe.trim().to_string()));
        }
    }
    let mut out = String::from("[associations]\r\n");
    for (k, v) in pairs {
        out.push_str(&k);
        out.push('=');
        out.push_str(&v);
        out.push_str("\r\n");
    }
    out
}

fn read_saved_app(path: &Path, ext: &str) -> Option<String> {
    if ext.is_empty() {
        return None;
    }
    let text = fs::read_to_string(path).ok()?;
    let norm = ext.to_ascii_lowercase();
    load_ini_associations(&text)
        .into_iter()
        .find(|(k, _)| *k == norm)
        .map(|(_, v)| v)
}

fn save_app_association(path: &Path, ext: &str, exe: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let existing = fs::read_to_string(path).unwrap_or_default();
    let updated = upsert_ini_association(&existing, ext, exe);
    fs::write(path, updated)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExtCategory {
    Text,
    Image,
    Script,
    Archive,
    Directory,
    Other,
}

fn classify_extension(ext: &str, is_dir: bool) -> ExtCategory {
    if is_dir {
        return ExtCategory::Directory;
    }
    match ext.to_ascii_lowercase().as_str() {
        ".txt" | ".md" | ".markdown" | ".log" | ".rs" | ".py" | ".js" | ".mjs" | ".ts" | ".tsx"
        | ".jsx" | ".json" | ".toml" | ".yaml" | ".yml" | ".ini" | ".cfg" | ".conf" | ".xml"
        | ".html" | ".htm" | ".css" | ".scss" | ".c" | ".cpp" | ".h" | ".hpp" | ".go" | ".java"
        | ".cs" | ".sql" | ".csv" | ".env" | ".gitignore" | ".editorconfig" => ExtCategory::Text,
        ".png" | ".jpg" | ".jpeg" | ".gif" | ".bmp" | ".webp" | ".ico" | ".svg" | ".tif"
        | ".tiff" | ".avif" | ".heic" => ExtCategory::Image,
        ".exe" | ".bat" | ".cmd" | ".ps1" | ".psm1" | ".sh" | ".zsh" | ".bash" => {
            ExtCategory::Script
        }
        ".zip" | ".7z" | ".rar" | ".tar" | ".gz" | ".bz2" | ".xz" => ExtCategory::Archive,
        _ => ExtCategory::Other,
    }
}

fn build_app_choices(
    base_dir: &Path,
    ext: &str,
    is_dir: bool,
    saved_exe: Option<&str>,
) -> Vec<AppChoice> {
    let note_exe = base_dir.join("ferris-note.exe").to_string_lossy().into_owned();
    let view_exe = base_dir.join("ferris-view.exe").to_string_lossy().into_owned();
    let files_exe = base_dir.join("ferris-files.exe").to_string_lossy().into_owned();
    let sh_exe = base_dir.join("ferris-sh.exe").to_string_lossy().into_owned();
    let zip_exe = base_dir.join("ferris-zip.exe").to_string_lossy().into_owned();
    let notepad_exe = "notepad.exe".to_string();

    let note = AppChoice {
        id: "ferris-note",
        name: "Ferris Note".into(),
        subtitle: "Lekki edytor tekstu i kodu".into(),
        exe: note_exe,
        icon_glyph: "\u{E70F}",
        badge: String::new(),
        is_browse: false,
    };
    let view = AppChoice {
        id: "ferris-view",
        name: "Ferris View".into(),
        subtitle: "Szybka przeglądarka obrazów".into(),
        exe: view_exe,
        icon_glyph: "\u{EB9F}",
        badge: String::new(),
        is_browse: false,
    };
    let files = AppChoice {
        id: "ferris-files",
        name: "Ferris Files".into(),
        subtitle: "Menedżer plików i katalogów".into(),
        exe: files_exe,
        icon_glyph: "\u{E8B7}",
        badge: String::new(),
        is_browse: false,
    };
    let shell = AppChoice {
        id: "ferris-sh",
        name: "Terminal / Ferris Shell".into(),
        subtitle: "Otwórz w powłoce Ferris Shell".into(),
        exe: sh_exe,
        icon_glyph: "\u{E756}",
        badge: String::new(),
        is_browse: false,
    };
    let notepad = AppChoice {
        id: "notepad",
        name: "Notatnik".into(),
        subtitle: "Systemowy Notepad (Windows)".into(),
        exe: notepad_exe,
        icon_glyph: "\u{E8A5}",
        badge: String::new(),
        is_browse: false,
    };
    let zip = AppChoice {
        id: "ferris-zip",
        name: "Ferris Zip".into(),
        subtitle: "Menedżer archiwów ZIP / TAR".into(),
        exe: zip_exe,
        icon_glyph: "\u{E7B8}",
        badge: String::new(),
        is_browse: false,
    };
    let browse = AppChoice {
        id: "browse",
        name: "Wybierz inną aplikację…".into(),
        subtitle: "Wskaż plik wykonywalny (.exe) na dysku".into(),
        exe: String::new(),
        icon_glyph: "\u{E721}",
        badge: String::new(),
        is_browse: true,
    };

    let cat = classify_extension(ext, is_dir);
    let mut list: Vec<AppChoice> = match cat {
        ExtCategory::Text => vec![note, notepad, shell, files, view],
        ExtCategory::Image => vec![view, files, note, shell, notepad],
        ExtCategory::Script => vec![shell, note, notepad, files, view],
        ExtCategory::Archive => {
            if base_dir.join("ferris-zip.exe").exists() {
                vec![zip, files, shell, note, notepad]
            } else {
                vec![files, shell, note, notepad, view]
            }
        }
        ExtCategory::Directory => vec![files, shell, note, view, notepad],
        ExtCategory::Other => vec![note, view, files, shell, notepad],
    };

    if let Some(saved) = saved_exe {
        if let Some(pos) = list
            .iter()
            .position(|a| a.exe.eq_ignore_ascii_case(saved))
        {
            let mut item = list.remove(pos);
            item.badge = "Zapisane".into();
            list.insert(0, item);
        } else {
            let file_name = Path::new(saved)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Aplikacja")
                .to_string();
            list.insert(
                0,
                AppChoice {
                    id: "custom",
                    name: file_name,
                    subtitle: saved.to_string(),
                    exe: saved.to_string(),
                    icon_glyph: "\u{E71D}",
                    badge: "Zapisane".into(),
                    is_browse: false,
                },
            );
        }
    } else if let Some(first) = list.first_mut() {
        first.badge = "Zalecane".into();
    }

    list.push(browse);
    list
}

// ---------------------------------------------------------------------------
// Hit regions & UI state
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HitTarget {
    None,
    Close,
    Row(usize),
    BtnAlways,
    BtnOnce,
}

struct Layout {
    client_w: i32,
    client_h: i32,
    header_rc: RECT,
    close_rc: RECT,
    list_top: i32,
    row_rects: Vec<RECT>,
    footer_rc: RECT,
    btn_always_rc: RECT,
    btn_once_rc: RECT,
}

struct CachedFonts {
    title: HFONT,
    subtitle: HFONT,
    row_title: HFONT,
    row_sub: HFONT,
    badge: HFONT,
    btn: HFONT,
    icon_lg: HFONT,
    icon_sm: HFONT,
    icon_file: HFONT,
}

impl CachedFonts {
    unsafe fn create(dpi: u32) -> Self {
        let ui = to_wide("Segoe UI");
        let icons = to_wide("Segoe Fluent Icons");
        let mk = |h: i32, weight: i32, face: &[u16]| -> HFONT {
            CreateFontW(
                -scale(h, dpi),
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
                face.as_ptr(),
            )
        };
        Self {
            title: mk(16, FW_SEMIBOLD, &ui),
            subtitle: mk(12, FW_NORMAL, &ui),
            row_title: mk(13, FW_SEMIBOLD, &ui),
            row_sub: mk(11, FW_NORMAL, &ui),
            badge: mk(10, FW_MEDIUM, &ui),
            btn: mk(13, FW_SEMIBOLD, &ui),
            icon_lg: mk(18, FW_NORMAL, &icons),
            icon_sm: mk(12, FW_NORMAL, &icons),
            icon_file: mk(20, FW_NORMAL, &icons),
        }
    }

    unsafe fn destroy(&mut self) {
        for f in [
            self.title,
            self.subtitle,
            self.row_title,
            self.row_sub,
            self.badge,
            self.btn,
            self.icon_lg,
            self.icon_sm,
            self.icon_file,
        ] {
            if !f.is_null() {
                DeleteObject(f);
            }
        }
    }
}

struct Backbuffer {
    dc: HDC,
    bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    w: i32,
    h: i32,
}

impl Backbuffer {
    fn empty() -> Self {
        Self {
            dc: ptr::null_mut(),
            bmp: ptr::null_mut(),
            old_bmp: ptr::null_mut(),
            w: 0,
            h: 0,
        }
    }

    unsafe fn ensure(&mut self, ref_dc: HDC, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        if !self.dc.is_null() && self.w == w && self.h == h {
            return;
        }
        self.destroy();
        let dc = CreateCompatibleDC(ref_dc);
        let bmp = CreateCompatibleBitmap(ref_dc, w, h);
        let old = SelectObject(dc, bmp);
        self.dc = dc;
        self.bmp = bmp;
        self.old_bmp = old;
        self.w = w;
        self.h = h;
    }

    unsafe fn destroy(&mut self) {
        if !self.dc.is_null() {
            if !self.old_bmp.is_null() {
                SelectObject(self.dc, self.old_bmp);
            }
            if !self.bmp.is_null() {
                DeleteObject(self.bmp);
            }
            DeleteDC(self.dc);
        }
        self.dc = ptr::null_mut();
        self.bmp = ptr::null_mut();
        self.old_bmp = ptr::null_mut();
        self.w = 0;
        self.h = 0;
    }
}

struct AppState {
    hwnd: HWND,
    dpi: u32,
    target_path: String,
    file_name: String,
    ext: String,
    is_dir: bool,
    apps: Vec<AppChoice>,
    selected_idx: usize,
    hover: HitTarget,
    pressed: HitTarget,
    tracking_mouse: bool,
    in_modal_dialog: bool,
    closing: bool,
    fonts: CachedFonts,
    backbuffer: Backbuffer,
}

impl AppState {
    fn compute_layout(&self, w: i32, h: i32) -> Layout {
        let s = |v: i32| scale(v, self.dpi);
        let pad = s(18);
        let header_h = s(88);
        let footer_h = s(68);
        let row_h = s(54);
        let row_gap = s(6);
        let close_sz = s(32);

        let close_rc = RECT::new(w - s(10) - close_sz, s(10), w - s(10), s(10) + close_sz);
        let header_rc = RECT::new(0, 0, w, header_h);

        let list_top = header_h + s(12);
        let mut row_rects = Vec::with_capacity(self.apps.len());
        let mut y = list_top;
        for _ in &self.apps {
            row_rects.push(RECT::new(pad, y, w - pad, y + row_h));
            y += row_h + row_gap;
        }

        let footer_rc = RECT::new(0, h - footer_h, w, h);
        let btn_h = s(38);
        let btn_y = footer_rc.top + (footer_h - btn_h) / 2;
        let btn_gap = s(10);
        let btn_w = (w - pad * 2 - btn_gap) / 2;
        let btn_always_rc = RECT::new(pad, btn_y, pad + btn_w, btn_y + btn_h);
        let btn_once_rc = RECT::new(pad + btn_w + btn_gap, btn_y, w - pad, btn_y + btn_h);

        Layout {
            client_w: w,
            client_h: h,
            header_rc,
            close_rc,
            list_top,
            row_rects,
            footer_rc,
            btn_always_rc,
            btn_once_rc,
        }
    }

    fn hit_test(&self, x: i32, y: i32, layout: &Layout) -> HitTarget {
        if layout.close_rc.contains(x, y) {
            return HitTarget::Close;
        }
        if layout.btn_always_rc.contains(x, y) {
            return HitTarget::BtnAlways;
        }
        if layout.btn_once_rc.contains(x, y) {
            return HitTarget::BtnOnce;
        }
        for (i, rc) in layout.row_rects.iter().enumerate() {
            if rc.contains(x, y) {
                return HitTarget::Row(i);
            }
        }
        HitTarget::None
    }

    unsafe fn paint(&mut self, screen_dc: HDC, w: i32, h: i32) {
        self.backbuffer.ensure(screen_dc, w, h);
        let hdc = self.backbuffer.dc;
        if hdc.is_null() {
            return;
        }
        let s = |v: i32| scale(v, self.dpi);
        let layout = self.compute_layout(w, h);

        // Background
        let bg_brush = CreateSolidBrush(COL_BG);
        let full_rc = RECT::new(0, 0, w, h);
        FillRect(hdc, &full_rc, bg_brush);
        DeleteObject(bg_brush);

        // Header bg
        let hdr_brush = CreateSolidBrush(COL_HEADER_BG);
        FillRect(hdc, &layout.header_rc, hdr_brush);
        DeleteObject(hdr_brush);

        // Header bottom hairline
        draw_hline(hdc, 0, w, layout.header_rc.bottom - 1, COL_BORDER);

        // Footer bg & hairline
        let ftr_brush = CreateSolidBrush(COL_FOOTER_BG);
        FillRect(hdc, &layout.footer_rc, ftr_brush);
        DeleteObject(ftr_brush);
        draw_hline(hdc, 0, w, layout.footer_rc.top, COL_BORDER);

        SetBkMode(hdc, TRANSPARENT);

        // Close button
        if self.hover == HitTarget::Close || self.pressed == HitTarget::Close {
            fill_round_rect(
                hdc,
                layout.close_rc,
                s(6),
                COL_CLOSE_HOVER,
                COL_CLOSE_HOVER,
                0,
            );
        }
        draw_text_centered(
            hdc,
            "\u{E8BB}",
            layout.close_rc,
            self.fonts.icon_sm,
            if self.hover == HitTarget::Close {
                COL_WHITE
            } else {
                COL_TEXT_SUB
            },
        );

        // Header file badge icon
        let pad = s(18);
        let icon_box = RECT::new(pad, s(20), pad + s(44), s(20) + s(44));
        fill_round_rect(hdc, icon_box, s(10), COL_ACCENT_SOFT, COL_ACCENT, 1);
        let file_glyph = if self.is_dir {
            "\u{E8B7}"
        } else {
            "\u{E8A5}"
        };
        draw_text_centered(hdc, file_glyph, icon_box, self.fonts.icon_file, COL_ACCENT);

        // Header title & filename subtitle
        let text_left = icon_box.right + s(14);
        let text_right = layout.close_rc.left - s(8);
        let title_rc = RECT::new(text_left, s(18), text_right, s(42));
        draw_text_left(
            hdc,
            "Jak chcesz otworzyć ten plik?",
            title_rc,
            self.fonts.title,
            COL_TEXT,
        );

        let sub_text = if self.ext.is_empty() {
            self.file_name.clone()
        } else {
            format!("{}  •  {}", self.file_name, self.ext.to_ascii_uppercase())
        };
        let sub_rc = RECT::new(text_left, s(43), text_right, s(66));
        draw_text_left(hdc, &sub_text, sub_rc, self.fonts.subtitle, COL_TEXT_SUB);

        // App choice cards
        for (i, (app, &rc)) in self.apps.iter().zip(layout.row_rects.iter()).enumerate() {
            let is_sel = i == self.selected_idx;
            let is_hover = self.hover == HitTarget::Row(i);

            let (fill_col, border_col) = if is_sel {
                (COL_CARD_SEL, COL_ACCENT)
            } else if is_hover {
                (COL_CARD_HOVER, COL_BORDER_LIGHT)
            } else {
                (COL_CARD, COL_BORDER)
            };

            fill_round_rect(hdc, rc, s(8), fill_col, border_col, 1);

            // Accent left indicator bar on selected row
            if is_sel {
                let pill = RECT::new(
                    rc.left + s(3),
                    rc.top + s(12),
                    rc.left + s(6),
                    rc.bottom - s(12),
                );
                fill_round_rect(hdc, pill, s(2), COL_ACCENT, COL_ACCENT, 0);
            }

            // App icon box
            let ib_x = rc.left + s(14);
            let ib_sz = s(32);
            let ib_y = rc.top + (rc.height() - ib_sz) / 2;
            let ib_rc = RECT::new(ib_x, ib_y, ib_x + ib_sz, ib_y + ib_sz);
            let ib_bg = if is_sel {
                COL_ACCENT_SOFT
            } else {
                COL_BADGE_BG
            };
            let ib_fg = if is_sel {
                COL_ACCENT
            } else if app.is_browse {
                COL_TEXT_SUB
            } else {
                COL_TEXT
            };
            fill_round_rect(hdc, ib_rc, s(7), ib_bg, ib_bg, 0);
            draw_text_centered(hdc, app.icon_glyph, ib_rc, self.fonts.icon_lg, ib_fg);

            // Badge (Zalecane / Zapisane) on the right
            let mut txt_right = rc.right - s(14);
            if !app.badge.is_empty() {
                let badge_w = s(68);
                let badge_h = s(22);
                let badge_y = rc.top + (rc.height() - badge_h) / 2;
                let badge_rc = RECT::new(
                    rc.right - s(12) - badge_w,
                    badge_y,
                    rc.right - s(12),
                    badge_y + badge_h,
                );
                let (b_bg, b_fg) = if app.badge == "Zapisane" {
                    (COL_ACCENT_SOFT, COL_ACCENT)
                } else {
                    (COL_BADGE_BG, COL_TEXT_SUB)
                };
                fill_round_rect(hdc, badge_rc, s(5), b_bg, b_bg, 0);
                draw_text_centered(hdc, &app.badge, badge_rc, self.fonts.badge, b_fg);
                txt_right = badge_rc.left - s(8);
            } else if is_sel {
                let chk_rc = RECT::new(rc.right - s(34), rc.top, rc.right - s(12), rc.bottom);
                draw_text_centered(hdc, "\u{E73E}", chk_rc, self.fonts.icon_sm, COL_ACCENT);
                txt_right = chk_rc.left - s(6);
            }

            // App name & subtitle
            let t_left = ib_rc.right + s(12);
            let name_rc = RECT::new(t_left, rc.top + s(9), txt_right, rc.top + s(29));
            let sub_rc = RECT::new(t_left, rc.top + s(28), txt_right, rc.bottom - s(7));
            draw_text_left(hdc, &app.name, name_rc, self.fonts.row_title, COL_TEXT);
            draw_text_left(
                hdc,
                &app.subtitle,
                sub_rc,
                self.fonts.row_sub,
                COL_TEXT_MUTED,
            );
        }

        // Bottom buttons: "Zawsze" (accent) and "Tylko raz" (secondary)
        let always_bg = if self.pressed == HitTarget::BtnAlways {
            COL_ACCENT_PRESS
        } else if self.hover == HitTarget::BtnAlways {
            COL_ACCENT_HOVER
        } else {
            COL_ACCENT
        };
        fill_round_rect(
            hdc,
            layout.btn_always_rc,
            s(6),
            always_bg,
            always_bg,
            0,
        );
        draw_text_centered(
            hdc,
            "Zawsze",
            layout.btn_always_rc,
            self.fonts.btn,
            COL_WHITE,
        );

        let once_bg = if self.pressed == HitTarget::BtnOnce {
            COL_BTN_SEC_PRESS
        } else if self.hover == HitTarget::BtnOnce {
            COL_BTN_SEC_HOVER
        } else {
            COL_CARD
        };
        fill_round_rect(
            hdc,
            layout.btn_once_rc,
            s(6),
            once_bg,
            COL_BORDER_LIGHT,
            1,
        );
        draw_text_centered(
            hdc,
            "Tylko raz",
            layout.btn_once_rc,
            self.fonts.btn,
            COL_TEXT,
        );

        BitBlt(screen_dc, 0, 0, w, h, hdc, 0, 0, SRCCOPY);
    }

    unsafe fn pick_other_app(&mut self) {
        self.in_modal_dialog = true;
        let mut file_buf = vec![0u16; 1024];
        let filter: Vec<u16> = "Aplikacje (*.exe)\0*.exe\0Wszystkie pliki (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();
        let title = to_wide("Wybierz aplikację");
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.l_struct_size = std::mem::size_of::<OPENFILENAMEW>() as DWORD;
        ofn.hwnd_owner = self.hwnd;
        ofn.lpstr_filter = filter.as_ptr();
        ofn.lpstr_file = file_buf.as_mut_ptr();
        ofn.n_max_file = file_buf.len() as DWORD;
        ofn.lpstr_title = title.as_ptr();
        ofn.flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR;

        let ok = GetOpenFileNameW(&mut ofn);
        self.in_modal_dialog = false;

        if ok != 0 {
            let chosen = wide_to_string(&file_buf);
            if !chosen.is_empty() {
                if let Some(pos) = self.apps.iter().position(|a| a.exe.eq_ignore_ascii_case(&chosen))
                {
                    self.selected_idx = pos;
                } else {
                    let name = Path::new(&chosen)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Aplikacja")
                        .to_string();
                    let insert_pos = self.apps.len().saturating_sub(1);
                    self.apps.insert(
                        insert_pos,
                        AppChoice {
                            id: "custom",
                            name,
                            subtitle: chosen,
                            exe: wide_to_string(&file_buf),
                            icon_glyph: "\u{E71D}",
                            badge: "Wybrane".into(),
                            is_browse: false,
                        },
                    );
                    self.selected_idx = insert_pos;
                }
                InvalidateRect(self.hwnd, ptr::null(), 0);
                SetForegroundWindow(self.hwnd);
            }
        }
    }

    unsafe fn launch_selected(&mut self, save_always: bool) {
        if self.selected_idx >= self.apps.len() {
            return;
        }
        let is_browse = self.apps[self.selected_idx].is_browse;
        if is_browse {
            self.pick_other_app();
            return;
        }
        let exe = self.apps[self.selected_idx].exe.clone();
        if exe.is_empty() {
            return;
        }
        if save_always && !self.ext.is_empty() {
            let _ = save_app_association(&ini_path(), &self.ext, &exe);
        }

        let verb = to_wide("open");
        let exe_w = to_wide(&exe);
        let params_str = if self.target_path.is_empty() {
            String::new()
        } else {
            format!("\"{}\"", self.target_path)
        };
        let params_w = to_wide(&params_str);
        let params_ptr = if self.target_path.is_empty() {
            ptr::null()
        } else {
            params_w.as_ptr()
        };

        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            exe_w.as_ptr(),
            params_ptr,
            ptr::null(),
            SW_SHOWNORMAL,
        );

        self.closing = true;
        DestroyWindow(self.hwnd);
    }
}

// ---------------------------------------------------------------------------
// GDI drawing helpers
// ---------------------------------------------------------------------------
unsafe fn fill_round_rect(
    hdc: HDC,
    rc: RECT,
    radius: i32,
    fill_col: u32,
    border_col: u32,
    border_w: i32,
) {
    let brush = CreateSolidBrush(fill_col);
    let pen = if border_w > 0 {
        CreatePen(PS_SOLID, border_w, border_col)
    } else {
        CreatePen(PS_NULL, 0, 0)
    };
    let old_b = SelectObject(hdc, brush);
    let old_p = SelectObject(hdc, pen);
    let d = radius * 2;
    RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, d, d);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(brush);
    DeleteObject(pen);
}

unsafe fn draw_hline(hdc: HDC, x1: i32, x2: i32, y: i32, col: u32) {
    let pen = CreatePen(PS_SOLID, 1, col);
    let old_p = SelectObject(hdc, pen);
    MoveToEx(hdc, x1, y, ptr::null_mut());
    LineTo(hdc, x2, y);
    SelectObject(hdc, old_p);
    DeleteObject(pen);
}

unsafe fn draw_text_left(hdc: HDC, text: &str, mut rc: RECT, font: HFONT, col: u32) {
    let old_f = SelectObject(hdc, font);
    SetTextColor(hdc, col);
    let w = to_wide(text);
    DrawTextW(
        hdc,
        w.as_ptr(),
        (w.len() - 1) as i32,
        &mut rc,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
    );
    SelectObject(hdc, old_f);
}

unsafe fn draw_text_centered(hdc: HDC, text: &str, mut rc: RECT, font: HFONT, col: u32) {
    let old_f = SelectObject(hdc, font);
    SetTextColor(hdc, col);
    let w = to_wide(text);
    DrawTextW(
        hdc,
        w.as_ptr(),
        (w.len() - 1) as i32,
        &mut rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    SelectObject(hdc, old_f);
}

// ---------------------------------------------------------------------------
// Window procedure
// ---------------------------------------------------------------------------
fn loword(l: LPARAM) -> i32 {
    (l & 0xFFFF) as i16 as i32
}

fn hiword(l: LPARAM) -> i32 {
    ((l >> 16) & 0xFFFF) as i16 as i32
}

unsafe fn get_state<'a>(hwnd: HWND) -> Option<&'a mut AppState> {
    let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if p.is_null() {
        None
    } else {
        Some(&mut *p)
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(st) = get_state(hwnd) {
                let mut cr = RECT::default();
                GetClientRect(hwnd, &mut cr);
                st.paint(hdc, cr.width(), cr.height());
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_SIZE => {
            InvalidateRect(hwnd, ptr::null(), 0);
            0
        }
        WM_DPICHANGED => {
            if let Some(st) = get_state(hwnd) {
                let new_dpi = (w_param & 0xFFFF) as u32;
                if new_dpi > 0 && new_dpi != st.dpi {
                    st.dpi = new_dpi;
                    st.fonts.destroy();
                    st.fonts = CachedFonts::create(new_dpi);
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_NCHITTEST => {
            let def = DefWindowProcW(hwnd, msg, w_param, l_param);
            if def == HTCLIENT {
                if let Some(st) = get_state(hwnd) {
                    let mut pt = POINT {
                        x: loword(l_param),
                        y: hiword(l_param),
                    };
                    let mut wr = RECT::default();
                    GetClientRect(hwnd, &mut wr);
                    // Convert screen -> client manually using window rect if needed
                    let mut screen_rc = RECT::default();
                    if GetWindowRect(hwnd, &mut screen_rc) != 0 {
                        pt.x -= screen_rc.left;
                        pt.y -= screen_rc.top;
                        let layout = st.compute_layout(wr.width(), wr.height());
                        if layout.header_rc.contains(pt.x, pt.y)
                            && !layout.close_rc.contains(pt.x, pt.y)
                        {
                            return HTCAPTION;
                        }
                    }
                }
            }
            def
        }
        WM_SETCURSOR => {
            if let Some(st) = get_state(hwnd) {
                let cursor_id = if st.hover != HitTarget::None {
                    IDC_HAND
                } else {
                    IDC_ARROW
                };
                SetCursor(LoadCursorW(ptr::null_mut(), cursor_id));
                return 1;
            }
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
        WM_MOUSEMOVE => {
            if let Some(st) = get_state(hwnd) {
                if !st.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cb_size: std::mem::size_of::<TRACKMOUSEEVENT>() as DWORD,
                        dw_flags: TME_LEAVE,
                        hwnd_track: hwnd,
                        dw_hover_time: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    st.tracking_mouse = true;
                }
                let mut cr = RECT::default();
                GetClientRect(hwnd, &mut cr);
                let layout = st.compute_layout(cr.width(), cr.height());
                let ht = st.hit_test(loword(l_param), hiword(l_param), &layout);
                if ht != st.hover {
                    st.hover = ht;
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Some(st) = get_state(hwnd) {
                st.tracking_mouse = false;
                if st.hover != HitTarget::None {
                    st.hover = HitTarget::None;
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            if let Some(st) = get_state(hwnd) {
                let mut cr = RECT::default();
                GetClientRect(hwnd, &mut cr);
                let layout = st.compute_layout(cr.width(), cr.height());
                let ht = st.hit_test(loword(l_param), hiword(l_param), &layout);
                st.pressed = ht;
                if let HitTarget::Row(idx) = ht {
                    if st.apps[idx].is_browse {
                        st.pressed = HitTarget::None;
                        st.pick_other_app();
                        return 0;
                    }
                    st.selected_idx = idx;
                }
                SetCapture(hwnd);
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            if let Some(st) = get_state(hwnd) {
                ReleaseCapture();
                let mut cr = RECT::default();
                GetClientRect(hwnd, &mut cr);
                let layout = st.compute_layout(cr.width(), cr.height());
                let ht = st.hit_test(loword(l_param), hiword(l_param), &layout);
                let prev_pressed = st.pressed;
                st.pressed = HitTarget::None;

                if ht == prev_pressed {
                    match ht {
                        HitTarget::Close => {
                            st.closing = true;
                            DestroyWindow(hwnd);
                            return 0;
                        }
                        HitTarget::BtnAlways => {
                            st.launch_selected(true);
                            return 0;
                        }
                        HitTarget::BtnOnce => {
                            st.launch_selected(false);
                            return 0;
                        }
                        _ => {}
                    }
                }
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONDBLCLK => {
            if let Some(st) = get_state(hwnd) {
                let mut cr = RECT::default();
                GetClientRect(hwnd, &mut cr);
                let layout = st.compute_layout(cr.width(), cr.height());
                if let HitTarget::Row(idx) = st.hit_test(loword(l_param), hiword(l_param), &layout) {
                    st.selected_idx = idx;
                    st.launch_selected(false);
                }
            }
            0
        }
        WM_KEYDOWN => {
            if let Some(st) = get_state(hwnd) {
                match w_param {
                    VK_ESCAPE => {
                        st.closing = true;
                        DestroyWindow(hwnd);
                    }
                    VK_UP => {
                        if st.selected_idx > 0 {
                            st.selected_idx -= 1;
                            InvalidateRect(hwnd, ptr::null(), 0);
                        }
                    }
                    VK_DOWN => {
                        if st.selected_idx + 1 < st.apps.len() {
                            st.selected_idx += 1;
                            InvalidateRect(hwnd, ptr::null(), 0);
                        }
                    }
                    VK_HOME => {
                        st.selected_idx = 0;
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                    VK_END => {
                        if !st.apps.is_empty() {
                            st.selected_idx = st.apps.len() - 1;
                            InvalidateRect(hwnd, ptr::null(), 0);
                        }
                    }
                    VK_RETURN => {
                        st.launch_selected(false);
                    }
                    _ => {}
                }
            }
            0
        }
        WM_ACTIVATE => {
            let active = w_param & 0xFFFF;
            if active == WA_INACTIVE {
                if let Some(st) = get_state(hwnd) {
                    if !st.in_modal_dialog && !st.closing {
                        st.closing = true;
                        DestroyWindow(hwnd);
                    }
                }
            }
            0
        }
        WM_DESTROY => {
            let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
            if !p.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let mut st = Box::from_raw(p);
                st.fonts.destroy();
                st.backbuffer.destroy();
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w_param, l_param),
    }
}

#[link(name = "user32")]
extern "system" {
    fn GetWindowRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------
fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let args: Vec<String> = std::env::args().skip(1).collect();
        let target_path = args.first().cloned().unwrap_or_default();
        let is_dir = !target_path.is_empty() && Path::new(&target_path).is_dir();
        let file_name = if target_path.is_empty() {
            "Nie wybrano pliku".to_string()
        } else {
            Path::new(&target_path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&target_path)
                .to_string()
        };
        let ext = if is_dir {
            String::new()
        } else {
            extract_extension(&target_path)
        };

        let base_dir = ferris_dir();
        let saved = read_saved_app(&ini_path(), &ext);
        let apps = build_app_choices(&base_dir, &ext, is_dir, saved.as_deref());

        let dpi = {
            let d = GetDpiForSystem();
            if d > 0 {
                d
            } else {
                96
            }
        };

        let win_w = scale(440, dpi);
        let header_h = scale(88, dpi);
        let footer_h = scale(68, dpi);
        let row_h = scale(54, dpi);
        let row_gap = scale(6, dpi);
        let list_pad = scale(24, dpi);
        let win_h = header_h + list_pad + (apps.len() as i32) * (row_h + row_gap) - row_gap + footer_h;

        let mut wa = RECT::default();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut RECT as *mut c_void, 0) == 0 {
            wa = RECT::new(0, 0, 1920, 1040);
        }
        let centered = center_in_work_area(wa, win_w, win_h);

        let h_inst = GetModuleHandleW(ptr::null());
        let cls_name = to_wide("FerrisOpenWithClass");
        let wc = WNDCLASSEXW {
            cb_size: std::mem::size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS | CS_DROPSHADOW,
            lpfn_wnd_proc: Some(wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: h_inst,
            h_icon: ptr::null_mut(),
            h_cursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbr_background: GetStockObject(NULL_BRUSH),
            lpsz_menu_name: ptr::null(),
            lpsz_class_name: cls_name.as_ptr(),
            h_icon_sm: ptr::null_mut(),
        };
        RegisterClassExW(&wc);

        let title = to_wide("Ferris Open With");
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST,
            cls_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            centered.left,
            centered.top,
            centered.width(),
            centered.height(),
            ptr::null_mut(),
            ptr::null_mut(),
            h_inst,
            ptr::null_mut(),
        );
        if hwnd.is_null() {
            return;
        }

        // Apply Windows 11 DWM dark mode, rounded corners, and #303030 border
        let dark_mode: i32 = 1;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_mode as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as DWORD,
        );
        let corner: i32 = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as DWORD,
        );
        let border_col: u32 = COL_BORDER;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_col as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as DWORD,
        );

        let win_dpi = GetDpiForWindow(hwnd);
        let final_dpi = if win_dpi > 0 { win_dpi } else { dpi };

        let state = Box::new(AppState {
            hwnd,
            dpi: final_dpi,
            target_path,
            file_name,
            ext,
            is_dir,
            apps,
            selected_idx: 0,
            hover: HitTarget::None,
            pressed: HitTarget::None,
            tracking_mouse: false,
            in_modal_dialog: false,
            closing: false,
            fonts: CachedFonts::create(final_dpi),
            backbuffer: Backbuffer::empty(),
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        UpdateWindow(hwnd);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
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
    fn colorref_values_match_palette() {
        assert_eq!(COL_BG, 0x0024_211E); // #1E2124
        assert_eq!(COL_CARD, 0x0027_2727); // #272727
        assert_eq!(COL_BORDER, 0x0030_3030); // #303030
        assert_eq!(COL_ACCENT, 0x002B_5AE0); // #E05A2B
    }

    #[test]
    fn extract_extension_handles_edge_cases() {
        assert_eq!(extract_extension(r"C:\tmp\hello.TXT"), ".txt");
        assert_eq!(extract_extension(r"C:\tmp\archive.tar.gz"), ".gz");
        assert_eq!(extract_extension(r"C:\tmp\.gitignore"), "");
        assert_eq!(extract_extension(r"C:\tmp\README"), "");
        assert_eq!(extract_extension(""), "");
        assert_eq!(extract_extension(r"C:\tmp\notes.md\"), ".md");
    }

    #[test]
    fn center_in_work_area_positions_correctly() {
        let wa = RECT::new(0, 0, 1920, 1032);
        let rc = center_in_work_area(wa, 440, 520);
        assert_eq!(rc.left, 740);
        assert_eq!(rc.top, 256);
        assert_eq!(rc.width(), 440);
        assert_eq!(rc.height(), 520);

        let wa_offset = RECT::new(40, 0, 1920, 1080);
        let rc2 = center_in_work_area(wa_offset, 400, 500);
        assert_eq!(rc2.left, 40 + (1880 - 400) / 2);
        assert_eq!(rc2.top, (1080 - 500) / 2);

        let rc_clamped = center_in_work_area(RECT::new(0, 0, 300, 300), 440, 520);
        assert_eq!(rc_clamped, RECT::new(0, 0, 300, 300));
    }

    #[test]
    fn ini_parse_and_upsert_preserves_entries() {
        let initial = "; comment\n[associations]\n.txt=C:\\apps\\note.exe\npng=C:\\apps\\view.exe\n";
        let updated = upsert_ini_association(initial, ".RS", r"C:\apps\ferris-note.exe");
        let parsed = load_ini_associations(&updated);
        assert_eq!(
            parsed,
            vec![
                (".txt".to_string(), r"C:\apps\note.exe".to_string()),
                (".png".to_string(), r"C:\apps\view.exe".to_string()),
                (".rs".to_string(), r"C:\apps\ferris-note.exe".to_string()),
            ]
        );

        let replaced = upsert_ini_association(&updated, ".txt", r"C:\Windows\notepad.exe");
        let parsed2 = load_ini_associations(&replaced);
        assert_eq!(parsed2.len(), 3);
        assert_eq!(parsed2[0].1, r"C:\Windows\notepad.exe");
    }

    #[test]
    fn smart_app_choices_order_by_extension() {
        let base = Path::new(r"C:\Users\v3nn7\.config\ferris-bar");

        let txt = build_app_choices(base, ".txt", false, None);
        assert_eq!(txt[0].name, "Ferris Note");
        assert_eq!(txt[0].badge, "Zalecane");
        assert!(txt.last().unwrap().is_browse);

        let img = build_app_choices(base, ".png", false, None);
        assert_eq!(img[0].name, "Ferris View");
        assert_eq!(img[0].badge, "Zalecane");

        let sh = build_app_choices(base, ".ps1", false, None);
        assert_eq!(sh[0].name, "Terminal / Ferris Shell");

        let dir = build_app_choices(base, "", true, None);
        assert_eq!(dir[0].name, "Ferris Files");

        let saved = build_app_choices(base, ".txt", false, Some("notepad.exe"));
        assert_eq!(saved[0].name, "Notatnik");
        assert_eq!(saved[0].badge, "Zapisane");
    }
}
