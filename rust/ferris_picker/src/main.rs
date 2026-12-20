#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

// ============================================================================
// Pure Domain Logic (Zero Win32 dependency — unit tested)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Folder,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub mode: Mode,
    pub dir: PathBuf,
    pub title: String,
    pub filter: Option<String>,
}

pub fn normalize_filter(raw: &str) -> Option<String> {
    let parts: Vec<String> = raw
        .split(|c| c == ',' || c == ';')
        .map(|s| s.trim().trim_start_matches('*').trim_start_matches('.').to_lowercase())
        .filter(|s| !s.is_empty() && s != "*")
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(","))
    }
}

pub fn default_start_dir() -> PathBuf {
    env::current_dir()
        .ok()
        .filter(|p| p.is_dir())
        .or_else(|| env::var_os("USERPROFILE").map(PathBuf::from).filter(|p| p.is_dir()))
        .unwrap_or_else(|| PathBuf::from(r"C:\"))
}

pub fn parse_args(args: &[String]) -> Result<Config, String> {
    let mut mode = Mode::Folder;
    let mut dir: Option<PathBuf> = None;
    let mut title: Option<String> = None;
    let mut filter: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let (flag, inline_val) = match arg.split_once('=') {
            Some((k, v)) => (k, Some(v)),
            None => (arg.as_str(), None),
        };

        let take_val = |idx: &mut usize, inline: Option<&str>, name: &str| -> Result<String, String> {
            if let Some(v) = inline {
                Ok(v.to_string())
            } else if *idx + 1 < args.len() {
                *idx += 1;
                Ok(args[*idx].clone())
            } else {
                Err(format!("Brak wartości dla argumentu {name}"))
            }
        };

        match flag {
            "--mode" | "-m" => {
                let v = take_val(&mut i, inline_val, flag)?.to_lowercase();
                mode = match v.as_str() {
                    "folder" | "dir" | "directory" => Mode::Folder,
                    "file" => Mode::File,
                    other => return Err(format!("Nieznany tryb: '{other}' (użyj folder lub file)")),
                };
            }
            "--dir" | "-d" => {
                let v = take_val(&mut i, inline_val, flag)?;
                dir = Some(PathBuf::from(v));
            }
            "--title" | "-t" => {
                let v = take_val(&mut i, inline_val, flag)?;
                title = Some(v);
            }
            "--filter" | "-f" => {
                let v = take_val(&mut i, inline_val, flag)?;
                filter = normalize_filter(&v);
            }
            "--help" | "-h" => {
                return Err("HELP".to_string());
            }
            other => {
                return Err(format!("Nieznany argument: {other}"));
            }
        }
        i += 1;
    }

    let resolved_dir = match dir {
        Some(p) if p.is_dir() => p,
        Some(p) => p
            .parent()
            .filter(|par| par.is_dir())
            .map(|par| par.to_path_buf())
            .unwrap_or_else(default_start_dir),
        None => default_start_dir(),
    };

    let resolved_title = title.unwrap_or_else(|| match mode {
        Mode::Folder => "Wybierz folder".to_string(),
        Mode::File => "Otwórz plik".to_string(),
    });

    Ok(Config {
        mode,
        dir: resolved_dir,
        title: resolved_title,
        filter,
    })
}

#[derive(Debug, Clone)]
pub struct DirEntryItem {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified_secs: i64,
    pub type_label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Date,
    Type,
    Size,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDir {
    Asc,
    Desc,
}

impl SortDir {
    pub fn toggled(self) -> Self {
        match self {
            SortDir::Asc => SortDir::Desc,
            SortDir::Desc => SortDir::Asc,
        }
    }
}

pub fn file_type_label(name: &str, is_dir: bool) -> String {
    if is_dir {
        return "Folder plików".to_string();
    }
    match Path::new(name).extension().and_then(|e| e.to_str()) {
        Some(ext) if !ext.is_empty() => format!("Plik {}", ext.to_uppercase()),
        _ => "Plik".to_string(),
    }
}

pub fn sort_entries(entries: &mut [DirEntryItem], key: SortKey, dir: SortDir) {
    entries.sort_by(|a, b| {
        // Folders always come first regardless of sort key or direction.
        match (a.is_dir, b.is_dir) {
            (true, false) => return std::cmp::Ordering::Less,
            (false, true) => return std::cmp::Ordering::Greater,
            _ => {}
        }

        let ord = match key {
            SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortKey::Date => a.modified_secs.cmp(&b.modified_secs),
            SortKey::Type => a.type_label.to_lowercase().cmp(&b.type_label.to_lowercase()),
            SortKey::Size => a.size.cmp(&b.size),
        };

        let ord = match dir {
            SortDir::Asc => ord,
            SortDir::Desc => ord.reverse(),
        };

        ord.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

pub fn matches_ext_filter(name: &str, is_dir: bool, ext_filter: Option<&str>) -> bool {
    if is_dir {
        return true;
    }
    let Some(filter) = ext_filter else {
        return true;
    };
    if filter.is_empty() {
        return true;
    }
    let file_ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    filter
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .any(|wanted| file_ext == wanted)
}

pub fn filter_entries(
    entries: &[DirEntryItem],
    search: &str,
    mode: Mode,
    ext_filter: Option<&str>,
) -> Vec<usize> {
    let q = search.trim().to_lowercase();
    entries
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            if mode == Mode::Folder && !e.is_dir {
                return false;
            }
            if mode == Mode::File && !matches_ext_filter(&e.name, e.is_dir, ext_filter) {
                return false;
            }
            if q.is_empty() {
                true
            } else {
                e.name.to_lowercase().contains(&q)
            }
        })
        .map(|(idx, _)| idx)
        .collect()
}

pub fn split_breadcrumbs(path: &Path) -> Vec<(String, PathBuf)> {
    let raw = path.to_string_lossy();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();

    // Handle UNC paths: \\server\share\rest...
    if let Some(rest) = trimmed.strip_prefix(r"\\") {
        let parts: Vec<&str> = rest.split('\\').filter(|s| !s.is_empty()).collect();
        if parts.len() >= 2 {
            let root = format!(r"\\{}\{}", parts[0], parts[1]);
            let mut acc = PathBuf::from(&root);
            out.push((root, acc.clone()));
            for part in &parts[2..] {
                acc.push(part);
                out.push(((*part).to_string(), acc.clone()));
            }
            return out;
        }
    }

    // Handle standard Windows drive paths: C:\foo\bar
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        let root = format!("{}:\\", (bytes[0] as char).to_ascii_uppercase());
        let mut acc = PathBuf::from(&root);
        out.push((root, acc.clone()));
        let after = trimmed[2..].trim_start_matches(|c| c == '\\' || c == '/');
        for part in after.split(|c| c == '\\' || c == '/').filter(|s| !s.is_empty()) {
            acc.push(part);
            out.push((part.to_string(), acc.clone()));
        }
        return out;
    }

    // Fallback for relative or POSIX-like paths
    let mut acc = PathBuf::new();
    for part in trimmed.split(|c| c == '\\' || c == '/').filter(|s| !s.is_empty()) {
        acc.push(part);
        out.push((part.to_string(), acc.clone()));
    }
    out
}

pub fn format_size(bytes: u64, is_dir: bool) -> String {
    if is_dir {
        return String::new();
    }
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if b < MB {
        format!("{:.1} KB", b / KB)
    } else if b < GB {
        format!("{:.1} MB", b / MB)
    } else if b < TB {
        format!("{:.2} GB", b / GB)
    } else {
        format!("{:.2} TB", b / TB)
    }
}

/// Converts Unix timestamp (seconds) to `YYYY-MM-DD HH:MM` in UTC using
/// Howard Hinnant's civil calendar algorithm. Zero dependencies, never panics.
pub fn format_datetime(unix_secs: i64) -> String {
    if unix_secs <= 0 {
        return String::new();
    }
    let days = unix_secs.div_euclid(86_400);
    let secs_of_day = unix_secs.rem_euclid(86_400);
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };

    format!("{y:04}-{m:02}-{d:02} {hour:02}:{minute:02}")
}

pub fn make_unique_folder_name(parent: &Path, base: &str) -> String {
    let first = parent.join(base);
    if !first.exists() {
        return base.to_string();
    }
    for n in 2..1000u32 {
        let candidate = format!("{base} ({n})");
        if !parent.join(&candidate).exists() {
            return candidate;
        }
    }
    format!("{base} (new)")
}

pub fn validate_rename_name(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() {
        return Err("Nazwa nie może być pusta".to_string());
    }
    if name == "." || name == ".." {
        return Err("Nieprawidłowa nazwa".to_string());
    }
    const INVALID: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
    if let Some(bad) = name.chars().find(|c| INVALID.contains(c)) {
        return Err(format!("Nazwa zawiera niedozwolony znak: '{bad}'"));
    }
    Ok(name.to_string())
}

fn read_directory(path: &Path) -> Result<Vec<DirEntryItem>, String> {
    let rd = fs::read_dir(path).map_err(|e| format!("Nie można otworzyć katalogu: {e}"))?;
    let mut items = Vec::new();
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let full = entry.path();
        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let is_dir = meta.is_dir();
        let size = if is_dir { 0 } else { meta.len() };
        let modified_secs = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let type_label = file_type_label(&name, is_dir);
        items.push(DirEntryItem {
            name,
            path: full,
            is_dir,
            size,
            modified_secs,
            type_label,
        });
    }
    Ok(items)
}

fn local_tz_offset_secs() -> i64 {
    // Use Win32 GetTimeZoneInformation so displayed timestamps match Windows Explorer.
    #[repr(C)]
    struct SYSTEMTIME {
        w_year: u16,
        w_month: u16,
        w_day_of_week: u16,
        w_day: u16,
        w_hour: u16,
        w_minute: u16,
        w_second: u16,
        w_milliseconds: u16,
    }
    #[repr(C)]
    struct TIME_ZONE_INFORMATION {
        bias: i32,
        standard_name: [u16; 32],
        standard_date: SYSTEMTIME,
        standard_bias: i32,
        daylight_name: [u16; 32],
        daylight_date: SYSTEMTIME,
        daylight_bias: i32,
    }
    extern "system" {
        fn GetTimeZoneInformation(lpTimeZoneInformation: *mut TIME_ZONE_INFORMATION) -> u32;
    }
    let mut tzi = unsafe { std::mem::zeroed::<TIME_ZONE_INFORMATION>() };
    let res = unsafe { GetTimeZoneInformation(&mut tzi) };
    let bias_mins = match res {
        1 => tzi.bias + tzi.standard_bias,
        2 => tzi.bias + tzi.daylight_bias,
        _ => tzi.bias,
    };
    -(bias_mins as i64) * 60
}

fn detect_drives() -> Vec<(String, PathBuf)> {
    let mask = unsafe { GetLogicalDrives() };
    let mut out = Vec::new();
    for i in 0..26u8 {
        if (mask & (1u32 << i)) != 0 {
            let letter = (b'A' + i) as char;
            let s = format!("{letter}:\\");
            out.push((s.clone(), PathBuf::from(s)));
        }
    }
    out
}

fn quick_places() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    if let Some(home) = env::var_os("USERPROFILE").map(PathBuf::from) {
        let candidates = [
            ("Home", home.clone()),
            ("Pulpit", home.join("Desktop")),
            ("Pobrane", home.join("Downloads")),
            ("Dokumenty", home.join("Documents")),
            ("Obrazy", home.join("Pictures")),
            ("Muzyka", home.join("Music")),
            ("Wideo", home.join("Videos")),
            ("FerrisBar", home.join(".config").join("ferris-bar")),
        ];
        for (label, path) in candidates {
            if path.is_dir() {
                out.push((label.to_string(), path));
            }
        }
    }
    out
}

// ============================================================================
// Win32 FFI Declarations (user32, gdi32, dwmapi, kernel32)
// ============================================================================

type HWND = usize;
type HDC = usize;
type HBITMAP = usize;
type HFONT = usize;
type HBRUSH = usize;
type HPEN = usize;
type HGDIOBJ = usize;
type HCURSOR = usize;
type HICON = usize;
type HMENU = usize;
type HINSTANCE = usize;
type HMODULE = usize;
type HANDLE = usize;
type COLORREF = u32;
type ATOM = u16;
type WndProc = Option<unsafe extern "system" fn(HWND, u32, usize, isize) -> isize>;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl RECT {
    fn new(l: i32, t: i32, r: i32, b: i32) -> Self {
        Self { left: l, top: t, right: r, bottom: b }
    }
    fn width(self) -> i32 {
        (self.right - self.left).max(0)
    }
    fn height(self) -> i32 {
        (self.bottom - self.top).max(0)
    }
    fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
struct MINMAXINFO {
    pt_reserved: POINT,
    pt_max_size: POINT,
    pt_max_position: POINT,
    pt_min_track_size: POINT,
    pt_max_track_size: POINT,
}

#[repr(C)]
struct PAINTSTRUCT {
    hdc: HDC,
    f_erase: i32,
    rc_paint: RECT,
    f_restore: i32,
    f_inc_update: i32,
    rgb_reserved: [u8; 32],
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt: POINT,
}

#[repr(C)]
struct WNDCLASSEXW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: WndProc,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: HINSTANCE,
    h_icon: usize,
    h_cursor: HCURSOR,
    hbr_background: HBRUSH,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: usize,
}

const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const CW_USEDEFAULT: i32 = i32::MIN;
const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;
const CS_DBLCLKS: u32 = 0x0008;

const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_GETMINMAXINFO: u32 = 0x0024;
const WM_SETCURSOR: u32 = 0x0020;
const WM_KEYDOWN: u32 = 0x0100;
const WM_CHAR: u32 = 0x0102;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_DPICHANGED: u32 = 0x02E0;

const GWLP_USERDATA: i32 = -21;
const SW_SHOW: i32 = 5;
const IDC_ARROW: usize = 32512;
const IDC_IBEAM: usize = 32513;
const IDC_HAND: usize = 32649;

const VK_BACK: usize = 0x08;
const VK_TAB: usize = 0x09;
const VK_RETURN: usize = 0x0D;
const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;
const VK_ESCAPE: usize = 0x1B;
const VK_PRIOR: usize = 0x21; // Page Up
const VK_NEXT: usize = 0x22;  // Page Down
const VK_END: usize = 0x23;
const VK_HOME: usize = 0x24;
const VK_LEFT: usize = 0x25;
const VK_UP: usize = 0x26;
const VK_RIGHT: usize = 0x27;
const VK_DOWN: usize = 0x28;
const VK_DELETE: usize = 0x2E;
const VK_F2: usize = 0x71;
const VK_F5: usize = 0x74;
const VK_A: usize = 0x41;
const VK_C: usize = 0x43;
const VK_L: usize = 0x4C;
const VK_N: usize = 0x4E;
const VK_V: usize = 0x56;

const TRANSPARENT: i32 = 1;
const DT_LEFT: u32 = 0x0000;
const DT_CENTER: u32 = 0x0001;
const DT_RIGHT: u32 = 0x0002;
const DT_VCENTER: u32 = 0x0004;
const DT_SINGLELINE: u32 = 0x0020;
const DT_NOPREFIX: u32 = 0x0800;
const DT_END_ELLIPSIS: u32 = 0x8000;

const SRCCOPY: u32 = 0x00CC_0020;
const PS_SOLID: i32 = 0;
const NULL_BRUSH: i32 = 5;
const CLEARTYPE_QUALITY: u32 = 5;
const FW_NORMAL: i32 = 400;
const FW_SEMIBOLD: i32 = 600;
const FW_BOLD: i32 = 700;
const DEFAULT_CHARSET: u32 = 1;
const CF_UNICODETEXT: u32 = 13;
const GMEM_MOVEABLE: u32 = 0x0002;

const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_USE_IMMERSIVE_DARK_MODE_OLD: u32 = 19;
const DWMWA_BORDER_COLOR: u32 = 34;
const DWMWA_CAPTION_COLOR: u32 = 35;
const DWMWA_TEXT_COLOR: u32 = 36;

const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;

const HTCLIENT: isize = 1;

const MF_STRING: u32 = 0x0000_0000;
const MF_SEPARATOR: u32 = 0x0000_0800;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_RETURNCMD: u32 = 0x0100;

const MB_YESNO: u32 = 0x0000_0004;
const MB_ICONWARNING: u32 = 0x0000_0030;
const IDYES: i32 = 6;

const CMD_OPEN: usize = 1001;
const CMD_RENAME: usize = 1002;
const CMD_DELETE: usize = 1003;
const CMD_COPY_PATH: usize = 1004;
const CMD_NEW_FOLDER: usize = 1005;
const CMD_REFRESH: usize = 1006;

const DI_NORMAL: u32 = 0x0003;
const SHGFI_ICON: u32 = 0x0000_0100;
const SHGFI_SMALLICON: u32 = 0x0000_0001;
const SHGFI_USEFILEATTRIBUTES: u32 = 0x0000_0010;
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x0000_0010;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x0000_0080;
const MAX_ICON_CACHE: usize = 192;

#[repr(C)]
struct SHFILEINFOW {
    hIcon: HICON,
    iIcon: i32,
    dwAttributes: u32,
    szDisplayName: [u16; 260],
    szTypeName: [u16; 80],
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: *const u16) -> HMODULE;
    fn GetLogicalDrives() -> u32;
    fn GlobalAlloc(uFlags: u32, dwBytes: usize) -> HANDLE;
    fn GlobalLock(hMem: HANDLE) -> *mut u8;
    fn GlobalUnlock(hMem: HANDLE) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpWndClass: *const WNDCLASSEXW) -> ATOM;
    fn CreateWindowExW(
        dwExStyle: u32,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: u32,
        x: i32,
        y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: HWND,
        hMenu: usize,
        hInstance: HINSTANCE,
        lpParam: *mut u8,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: u32, wParam: usize, lParam: isize) -> isize;
    fn ShowWindow(hwnd: HWND, nCmdShow: i32) -> i32;
    fn UpdateWindow(hwnd: HWND) -> i32;
    fn DestroyWindow(hwnd: HWND) -> i32;
    fn GetMessageW(lpMsg: *mut MSG, hwnd: HWND, wMsgFilterMin: u32, wMsgFilterMax: u32) -> i32;
    fn TranslateMessage(lpMsg: *const MSG) -> i32;
    fn DispatchMessageW(lpMsg: *const MSG) -> isize;
    fn PostQuitMessage(nExitCode: i32);
    fn BeginPaint(hwnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hwnd: HWND, lpPaint: *const PAINTSTRUCT) -> i32;
    fn GetClientRect(hwnd: HWND, lpRect: *mut RECT) -> i32;
    fn InvalidateRect(hwnd: HWND, lpRect: *const RECT, bErase: i32) -> i32;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    fn SetCapture(hwnd: HWND) -> HWND;
    fn ReleaseCapture() -> i32;
    fn SetWindowLongPtrW(hwnd: HWND, nIndex: i32, dwNewLong: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: HWND, nIndex: i32) -> isize;
    fn DrawTextW(hdc: HDC, lpchText: *const u16, cchText: i32, lprc: *mut RECT, format: u32) -> i32;
    fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn GetKeyState(nVirtKey: i32) -> i16;
    fn GetSystemMetrics(nIndex: i32) -> i32;
    fn OpenClipboard(hWndNewOwner: HWND) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn GetClipboardData(uFormat: u32) -> HANDLE;
    fn SetClipboardData(uFormat: u32, hMem: HANDLE) -> HANDLE;
    fn SetProcessDPIAware() -> i32;
    fn GetDpiForWindow(hwnd: HWND) -> u32;
    fn DrawIconEx(
        hdc: HDC,
        xLeft: i32,
        yTop: i32,
        hIcon: HICON,
        cxWidth: i32,
        cyWidth: i32,
        istepIfAniCur: u32,
        hbrFlickerFreeDraw: HBRUSH,
        diFlags: u32,
    ) -> i32;
    fn DestroyIcon(hIcon: HICON) -> i32;
    fn CreatePopupMenu() -> HMENU;
    fn AppendMenuW(hMenu: HMENU, uFlags: u32, uIDNewItem: usize, lpNewItem: *const u16) -> i32;
    fn TrackPopupMenu(
        hMenu: HMENU,
        uFlags: u32,
        x: i32,
        y: i32,
        nReserved: i32,
        hWnd: HWND,
        prcRect: *const RECT,
    ) -> i32;
    fn DestroyMenu(hMenu: HMENU) -> i32;
    fn GetCursorPos(lpPoint: *mut POINT) -> i32;
    fn MessageBoxW(hWnd: HWND, lpText: *const u16, lpCaption: *const u16, uType: u32) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn SHGetFileInfoW(
        pszPath: *const u16,
        dwFileAttributes: u32,
        psfi: *mut SHFILEINFOW,
        cbFileInfo: u32,
        uFlags: u32,
    ) -> usize;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> i32;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(ho: HGDIOBJ) -> i32;
    fn BitBlt(hdc: HDC, x: i32, y: i32, cx: i32, cy: i32, hdcSrc: HDC, x1: i32, y1: i32, rop: u32) -> i32;
    fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    fn CreatePen(iStyle: i32, cWidth: i32, color: COLORREF) -> HPEN;
    fn GetStockObject(i: i32) -> HGDIOBJ;
    fn RoundRect(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32, width: i32, height: i32) -> i32;
    fn Rectangle(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn Polygon(hdc: HDC, apt: *const POINT, cpt: i32) -> i32;
    fn MoveToEx(hdc: HDC, x: i32, y: i32, lppt: *mut POINT) -> i32;
    fn LineTo(hdc: HDC, x: i32, y: i32) -> i32;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    fn CreateFontW(
        cHeight: i32,
        cWidth: i32,
        cEscapement: i32,
        cOrientation: i32,
        cWeight: i32,
        bItalic: u32,
        bUnderline: u32,
        bStrikeOut: u32,
        iCharSet: u32,
        iOutPrecision: u32,
        iClipPrecision: u32,
        iQuality: u32,
        iPitchAndFamily: u32,
        pszFaceName: *const u16,
    ) -> HFONT;
    fn GetTextExtentPoint32W(hdc: HDC, lpString: *const u16, c: i32, psizl: *mut POINT) -> i32;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(hwnd: HWND, dwAttribute: u32, pvAttribute: *const u8, cbAttribute: u32) -> i32;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

fn hex_color(hex: u32) -> COLORREF {
    let r = ((hex >> 16) & 0xFF) as u8;
    let g = ((hex >> 8) & 0xFF) as u8;
    let b = (hex & 0xFF) as u8;
    rgb(r, g, b)
}

// FerrisShell Dark Palette
const COL_BG_MAIN: u32 = 0x161B1D;
const COL_BG_PANEL: u32 = 0x1E2528;
const COL_BG_HEADER: u32 = 0x1A2023;
const COL_BG_INPUT: u32 = 0x111517;
const COL_BG_HOVER: u32 = 0x263034;
const COL_BG_SEL: u32 = 0x39221A;
const COL_BORDER: u32 = 0x2C363A;
const COL_BORDER_HI: u32 = 0x3E4B50;
const COL_ACCENT: u32 = 0xE05A2B;
const COL_ACCENT_HOV: u32 = 0xF06A3A;
const COL_TEXT_PRI: u32 = 0xE8EEF0;
const COL_TEXT_SEC: u32 = 0x9AA8AE;
const COL_TEXT_DIM: u32 = 0x67767C;
const COL_ICON_FOLDER: u32 = 0xE8AE4A;
const COL_ICON_FILE: u32 = 0x8BA0A8;
const COL_SCROLL: u32 = 0x3B474C;
const COL_SCROLL_HOV: u32 = 0x526268;
const COL_ERROR: u32 = 0xF06B6B;

fn get_clipboard_text(hwnd: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return None;
        }
        let h = GetClipboardData(CF_UNICODETEXT);
        let mut result = None;
        if h != 0 {
            let ptr = GlobalLock(h) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while len < 4096 && *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let s = String::from_utf16_lossy(slice);
                result = Some(s.replace(['\r', '\n'], ""));
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
        result
    }
}

fn set_clipboard_text(hwnd: HWND, text: &str) {
    let wide = to_wide(text);
    let bytes = wide.len() * 2;
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return;
        }
        EmptyClipboard();
        let h = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if h != 0 {
            let ptr = GlobalLock(h) as *mut u16;
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                GlobalUnlock(h);
                SetClipboardData(CF_UNICODETEXT, h);
            }
        }
        CloseClipboard();
    }
}

fn key_down(vk: i32) -> bool {
    unsafe { (GetKeyState(vk) as u16 & 0x8000) != 0 }
}

// ============================================================================
// Text Input Widget (dark custom-drawn, zero Win32 white artifacts)
// ============================================================================

#[derive(Default)]
struct TextInput {
    text: String,
    cursor: usize, // char index
    sel_all: bool,
}

impl TextInput {
    fn set(&mut self, s: impl Into<String>) {
        self.text = s.into();
        self.cursor = self.text.chars().count();
        self.sel_all = false;
    }

    fn byte_idx(&self, char_idx: usize) -> usize {
        self.text
            .char_indices()
            .nth(char_idx)
            .map(|(i, _)| i)
            .unwrap_or(self.text.len())
    }

    fn delete_selected_all(&mut self) -> bool {
        if self.sel_all {
            self.text.clear();
            self.cursor = 0;
            self.sel_all = false;
            true
        } else {
            false
        }
    }

    fn insert_char(&mut self, ch: char) {
        self.delete_selected_all();
        let bi = self.byte_idx(self.cursor);
        self.text.insert(bi, ch);
        self.cursor += 1;
    }

    fn insert_str(&mut self, s: &str) {
        self.delete_selected_all();
        let bi = self.byte_idx(self.cursor);
        self.text.insert_str(bi, s);
        self.cursor += s.chars().count();
    }

    fn backspace(&mut self) {
        if self.delete_selected_all() {
            return;
        }
        if self.cursor > 0 {
            let end = self.byte_idx(self.cursor);
            let start = self.byte_idx(self.cursor - 1);
            self.text.replace_range(start..end, "");
            self.cursor -= 1;
        }
    }

    fn delete(&mut self) {
        if self.delete_selected_all() {
            return;
        }
        let len = self.text.chars().count();
        if self.cursor < len {
            let start = self.byte_idx(self.cursor);
            let end = self.byte_idx(self.cursor + 1);
            self.text.replace_range(start..end, "");
        }
    }

    fn left(&mut self) {
        self.sel_all = false;
        if self.cursor > 0 {
            self.cursor -= 1;
        }
    }

    fn right(&mut self) {
        self.sel_all = false;
        let len = self.text.chars().count();
        if self.cursor < len {
            self.cursor += 1;
        }
    }

    fn home(&mut self) {
        self.sel_all = false;
        self.cursor = 0;
    }

    fn end(&mut self) {
        self.sel_all = false;
        self.cursor = self.text.chars().count();
    }
}

// ============================================================================
// UI Hit Regions & Application State
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    List,
    PathEdit,
    Search,
    BottomInput,
    Rename,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    None,
    Back,
    Forward,
    Up,
    BreadcrumbBar,
    BreadcrumbSeg(usize),
    SearchBox,
    SearchClear,
    SidebarItem(usize),
    ColHeader(SortKey),
    Row(usize),
    ScrollTrack,
    ScrollThumb,
    BottomInput,
    NewFolderBtn,
    ConfirmBtn,
    CancelBtn,
    RenameCard,
    RenameInput,
    RenameConfirmBtn,
    RenameCancelBtn,
}

struct Layout {
    width: i32,
    height: i32,
    scale: f32,
    back_btn: RECT,
    fwd_btn: RECT,
    up_btn: RECT,
    path_box: RECT,
    search_box: RECT,
    search_clear: RECT,
    sidebar_rect: RECT,
    sidebar_items: Vec<(RECT, usize)>, // (rect, index into all_places)
    list_area: RECT,
    header_rect: RECT,
    col_rects: [(RECT, SortKey); 4],
    rows_area: RECT,
    scroll_track: RECT,
    scroll_thumb: RECT,
    bottom_bar: RECT,
    new_folder_btn: RECT,
    bottom_label: RECT,
    bottom_input: RECT,
    confirm_btn: RECT,
    cancel_btn: RECT,
    rename_card: RECT,
    rename_input: RECT,
    rename_ok_btn: RECT,
    rename_cancel_btn: RECT,
    crumbs: Vec<(RECT, PathBuf)>,
    row_h: i32,
    toolbar_h: i32,
    header_h: i32,
    bottom_h: i32,
}

struct SidebarPlace {
    label: String,
    path: PathBuf,
    is_drive: bool,
}

struct App {
    cfg: Config,
    tz_offset: i64,
    current_dir: PathBuf,
    history: Vec<PathBuf>,
    history_idx: usize,
    entries: Vec<DirEntryItem>,
    visible: Vec<usize>,
    selected: Option<usize>, // index into `visible`
    scroll_px: i32,
    sort_key: SortKey,
    sort_dir: SortDir,
    places: Vec<SidebarPlace>,
    search: TextInput,
    path_input: TextInput,
    bottom_input: TextInput,
    rename_input: TextInput,
    renaming: Option<(PathBuf, String, bool)>, // (orig_path, orig_name, is_dir)
    rename_error: Option<String>,
    focus: Focus,
    hover: Hit,
    status_msg: Option<(String, bool)>, // (msg, is_error)
    dragging_scroll: bool,
    drag_start_y: i32,
    drag_start_scroll: i32,
    result: Option<PathBuf>,
    exited: bool,
    dpi: u32,
    font_ui: HFONT,
    font_small: HFONT,
    font_bold: HFONT,
    font_head: HFONT,
    icon_cache: HashMap<String, Option<HICON>>,
    layout: Layout,
}

impl App {
    fn new(cfg: Config) -> Self {
        let mut places = Vec::new();
        for (label, path) in quick_places() {
            places.push(SidebarPlace { label, path, is_drive: false });
        }
        for (label, path) in detect_drives() {
            places.push(SidebarPlace { label, path, is_drive: true });
        }

        let start = cfg.dir.clone();
        let mut bottom_input = TextInput::default();
        if cfg.mode == Mode::Folder {
            bottom_input.set(start.to_string_lossy().to_string());
        }

        let mut app = Self {
            cfg,
            tz_offset: local_tz_offset_secs(),
            current_dir: start.clone(),
            history: vec![start],
            history_idx: 0,
            entries: Vec::new(),
            visible: Vec::new(),
            selected: None,
            scroll_px: 0,
            sort_key: SortKey::Name,
            sort_dir: SortDir::Asc,
            places,
            search: TextInput::default(),
            path_input: TextInput::default(),
            bottom_input,
            rename_input: TextInput::default(),
            renaming: None,
            rename_error: None,
            focus: Focus::List,
            hover: Hit::None,
            status_msg: None,
            dragging_scroll: false,
            drag_start_y: 0,
            drag_start_scroll: 0,
            result: None,
            exited: false,
            dpi: 96,
            font_ui: 0,
            font_small: 0,
            font_bold: 0,
            font_head: 0,
            icon_cache: HashMap::new(),
            layout: Layout {
                width: 960,
                height: 600,
                scale: 1.0,
                back_btn: RECT::default(),
                fwd_btn: RECT::default(),
                up_btn: RECT::default(),
                path_box: RECT::default(),
                search_box: RECT::default(),
                search_clear: RECT::default(),
                sidebar_rect: RECT::default(),
                sidebar_items: Vec::new(),
                list_area: RECT::default(),
                header_rect: RECT::default(),
                col_rects: [
                    (RECT::default(), SortKey::Name),
                    (RECT::default(), SortKey::Date),
                    (RECT::default(), SortKey::Type),
                    (RECT::default(), SortKey::Size),
                ],
                rows_area: RECT::default(),
                scroll_track: RECT::default(),
                scroll_thumb: RECT::default(),
                bottom_bar: RECT::default(),
                new_folder_btn: RECT::default(),
                bottom_label: RECT::default(),
                bottom_input: RECT::default(),
                confirm_btn: RECT::default(),
                cancel_btn: RECT::default(),
                rename_card: RECT::default(),
                rename_input: RECT::default(),
                rename_ok_btn: RECT::default(),
                rename_cancel_btn: RECT::default(),
                crumbs: Vec::new(),
                row_h: 28,
                toolbar_h: 48,
                header_h: 30,
                bottom_h: 64,
            },
        };
        app.reload_dir(true);
        app
    }

    fn s(&self, px: i32) -> i32 {
        ((px as f32) * (self.dpi as f32 / 96.0)).round() as i32
    }

    fn rebuild_fonts(&mut self) {
        let face = to_wide("Segoe UI");
        for f in [self.font_ui, self.font_small, self.font_bold, self.font_head] {
            if f != 0 {
                unsafe { DeleteObject(f) };
            }
        }
        unsafe {
            self.font_ui = CreateFontW(-self.s(13), 0, 0, 0, FW_NORMAL, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, face.as_ptr());
            self.font_small = CreateFontW(-self.s(12), 0, 0, 0, FW_NORMAL, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, face.as_ptr());
            self.font_bold = CreateFontW(-self.s(13), 0, 0, 0, FW_SEMIBOLD, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, face.as_ptr());
            self.font_head = CreateFontW(-self.s(11), 0, 0, 0, FW_BOLD, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, face.as_ptr());
        }
    }

    fn destroy_fonts(&mut self) {
        for f in [&mut self.font_ui, &mut self.font_small, &mut self.font_bold, &mut self.font_head] {
            if *f != 0 {
                unsafe { DeleteObject(*f) };
                *f = 0;
            }
        }
    }

    fn destroy_icons(&mut self) {
        for (_, hicon) in self.icon_cache.drain() {
            if let Some(h) = hicon {
                if h != 0 {
                    unsafe { DestroyIcon(h) };
                }
            }
        }
    }

    fn reload_dir(&mut self, reset_scroll: bool) {
        match read_directory(&self.current_dir) {
            Ok(items) => {
                self.entries = items;
                self.status_msg = None;
            }
            Err(err) => {
                self.entries.clear();
                self.status_msg = Some((err, true));
            }
        }
        sort_entries(&mut self.entries, self.sort_key, self.sort_dir);
        self.apply_filter();
        if reset_scroll {
            self.scroll_px = 0;
            self.selected = None;
        }
        if self.cfg.mode == Mode::Folder && self.focus != Focus::BottomInput {
            self.bottom_input.set(self.current_dir.to_string_lossy().to_string());
        }
        self.path_input.set(self.current_dir.to_string_lossy().to_string());
    }

    fn apply_filter(&mut self) {
        self.visible = filter_entries(
            &self.entries,
            &self.search.text,
            self.cfg.mode,
            self.cfg.filter.as_deref(),
        );
        if let Some(sel) = self.selected {
            if sel >= self.visible.len() {
                self.selected = if self.visible.is_empty() { None } else { Some(self.visible.len() - 1) };
            }
        }
        self.clamp_scroll();
    }

    fn navigate_to(&mut self, path: PathBuf, push_history: bool) {
        if !path.is_dir() {
            self.status_msg = Some((format!("Ścieżka nie istnieje: {}", path.display()), true));
            return;
        }
        let target = fs::canonicalize(&path).map(strip_verbatim).unwrap_or(path);
        if push_history {
            if self.history.get(self.history_idx) != Some(&target) {
                self.history.truncate(self.history_idx + 1);
                self.history.push(target.clone());
                self.history_idx = self.history.len() - 1;
            }
        }
        self.current_dir = target;
        self.search.set("");
        self.reload_dir(true);
        self.focus = Focus::List;
    }

    fn go_back(&mut self) {
        if self.history_idx > 0 {
            self.history_idx -= 1;
            let p = self.history[self.history_idx].clone();
            self.current_dir = p;
            self.search.set("");
            self.reload_dir(true);
        }
    }

    fn go_forward(&mut self) {
        if self.history_idx + 1 < self.history.len() {
            self.history_idx += 1;
            let p = self.history[self.history_idx].clone();
            self.current_dir = p;
            self.search.set("");
            self.reload_dir(true);
        }
    }

    fn go_up(&mut self) {
        if let Some(parent) = self.current_dir.parent() {
            let p = parent.to_path_buf();
            if p != self.current_dir {
                self.navigate_to(p, true);
            }
        }
    }

    fn create_new_folder(&mut self) {
        let name = make_unique_folder_name(&self.current_dir, "Nowy folder");
        let full = self.current_dir.join(&name);
        match fs::create_dir(&full) {
            Ok(()) => {
                self.reload_dir(false);
                if let Some(pos) = self.visible.iter().position(|&idx| self.entries[idx].name == name) {
                    self.selected = Some(pos);
                    self.ensure_selected_visible();
                    if self.cfg.mode == Mode::Folder {
                        self.bottom_input.set(full.to_string_lossy().to_string());
                    }
                }
                self.status_msg = Some((format!("Utworzono folder: {name}"), false));
            }
            Err(e) => {
                self.status_msg = Some((format!("Błąd tworzenia folderu: {e}"), true));
            }
        }
    }

    fn start_rename(&mut self) {
        let Some(ent) = self.selected_entry().cloned() else { return };
        self.rename_input.set(ent.name.clone());
        self.rename_input.sel_all = true;
        self.renaming = Some((ent.path, ent.name, ent.is_dir));
        self.rename_error = None;
        self.focus = Focus::Rename;
    }

    fn cancel_rename(&mut self) {
        self.renaming = None;
        self.rename_error = None;
        self.focus = Focus::List;
    }

    fn commit_rename(&mut self) {
        let Some((old_path, old_name, _is_dir)) = self.renaming.clone() else {
            self.cancel_rename();
            return;
        };
        let new_name = match validate_rename_name(&self.rename_input.text) {
            Ok(n) => n,
            Err(err) => {
                self.rename_error = Some(err.clone());
                self.status_msg = Some((err, true));
                return;
            }
        };
        if new_name == old_name {
            self.cancel_rename();
            return;
        }
        let parent = old_path.parent().unwrap_or(&self.current_dir);
        let new_path = parent.join(&new_name);
        match fs::rename(&old_path, &new_path) {
            Ok(()) => {
                self.renaming = None;
                self.rename_error = None;
                self.focus = Focus::List;
                self.reload_dir(false);
                if let Some(pos) = self.visible.iter().position(|&idx| self.entries[idx].name == new_name) {
                    self.selected = Some(pos);
                    self.ensure_selected_visible();
                }
                self.sync_bottom_to_selection();
                self.status_msg = Some((format!("Zmieniono nazwę na: {new_name}"), false));
            }
            Err(e) => {
                let msg = format!("Błąd zmiany nazwy: {e}");
                self.rename_error = Some(msg.clone());
                self.status_msg = Some((msg, true));
            }
        }
    }

    fn delete_selected(&mut self, hwnd: HWND) {
        let Some(ent) = self.selected_entry().cloned() else { return };
        let msg = if ent.is_dir {
            format!("Czy na pewno chcesz trwale usunąć folder „{}” wraz z całą zawartością?", ent.name)
        } else {
            format!("Czy na pewno chcesz trwale usunąć plik „{}”?", ent.name)
        };
        let title_w = to_wide("Potwierdź usunięcie");
        let msg_w = to_wide(&msg);
        let res = unsafe {
            MessageBoxW(hwnd, msg_w.as_ptr(), title_w.as_ptr(), MB_YESNO | MB_ICONWARNING)
        };
        if res != IDYES {
            return;
        }
        let del_res = if ent.is_dir {
            fs::remove_dir_all(&ent.path)
        } else {
            fs::remove_file(&ent.path)
        };
        match del_res {
            Ok(()) => {
                self.reload_dir(false);
                self.sync_bottom_to_selection();
                self.status_msg = Some((format!("Usunięto: {}", ent.name), false));
            }
            Err(e) => {
                self.status_msg = Some((format!("Błąd usuwania: {e}"), true));
            }
        }
    }

    fn open_selected(&mut self, hwnd: HWND) {
        let Some(ent) = self.selected_entry().cloned() else { return };
        if ent.is_dir {
            self.navigate_to(ent.path, true);
        } else if self.cfg.mode == Mode::File {
            let final_path = fs::canonicalize(&ent.path).map(strip_verbatim).unwrap_or(ent.path);
            self.result = Some(final_path);
            self.exited = true;
            unsafe { DestroyWindow(hwnd) };
        }
    }

    fn copy_selected_path(&mut self, hwnd: HWND) {
        let Some(ent) = self.selected_entry() else { return };
        let path_str = ent.path.to_string_lossy().to_string();
        set_clipboard_text(hwnd, &path_str);
        self.status_msg = Some(("Skopiowano ścieżkę do schowka".to_string(), false));
    }

    fn show_context_menu(&mut self, hwnd: HWND, on_row: bool) {
        let cmd = unsafe {
            let menu = CreatePopupMenu();
            if menu == 0 {
                return;
            }
            if on_row {
                let s_open = to_wide("Otwórz");
                let s_rename = to_wide("Zmień nazwę (F2)");
                let s_delete = to_wide("Usuń (Del)");
                let s_copy = to_wide("Kopiuj ścieżkę");
                let s_new = to_wide("Nowy folder");
                AppendMenuW(menu, MF_STRING, CMD_OPEN, s_open.as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_RENAME, s_rename.as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_DELETE, s_delete.as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_COPY_PATH, s_copy.as_ptr());
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                AppendMenuW(menu, MF_STRING, CMD_NEW_FOLDER, s_new.as_ptr());
            } else {
                let s_new = to_wide("Nowy folder");
                let s_refresh = to_wide("Odśwież");
                AppendMenuW(menu, MF_STRING, CMD_NEW_FOLDER, s_new.as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_REFRESH, s_refresh.as_ptr());
            }
            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            let picked = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                hwnd,
                std::ptr::null(),
            ) as usize;
            DestroyMenu(menu);
            picked
        };

        match cmd {
            CMD_OPEN => self.open_selected(hwnd),
            CMD_RENAME => self.start_rename(),
            CMD_DELETE => self.delete_selected(hwnd),
            CMD_COPY_PATH => self.copy_selected_path(hwnd),
            CMD_NEW_FOLDER => self.create_new_folder(),
            CMD_REFRESH => self.reload_dir(false),
            _ => {}
        }
    }

    fn toggle_sort(&mut self, key: SortKey) {
        if self.sort_key == key {
            self.sort_dir = self.sort_dir.toggled();
        } else {
            self.sort_key = key;
            self.sort_dir = SortDir::Asc;
        }
        let prev_name = self.selected_entry().map(|e| e.name.clone());
        sort_entries(&mut self.entries, self.sort_key, self.sort_dir);
        self.apply_filter();
        if let Some(name) = prev_name {
            self.selected = self.visible.iter().position(|&i| self.entries[i].name == name);
        }
    }

    fn selected_entry(&self) -> Option<&DirEntryItem> {
        let vis_idx = self.selected?;
        let ent_idx = *self.visible.get(vis_idx)?;
        self.entries.get(ent_idx)
    }

    fn sync_bottom_to_selection(&mut self) {
        if let Some(e) = self.selected_entry() {
            match self.cfg.mode {
                Mode::Folder => {
                    if e.is_dir {
                        self.bottom_input.set(e.path.to_string_lossy().to_string());
                    }
                }
                Mode::File => {
                    if !e.is_dir {
                        self.bottom_input.set(e.name.clone());
                    }
                }
            }
        } else if self.cfg.mode == Mode::Folder {
            self.bottom_input.set(self.current_dir.to_string_lossy().to_string());
        }
    }

    fn content_height(&self) -> i32 {
        (self.visible.len() as i32) * self.layout.row_h
    }

    fn max_scroll(&self) -> i32 {
        (self.content_height() - self.layout.rows_area.height()).max(0)
    }

    fn clamp_scroll(&mut self) {
        let max_s = self.max_scroll();
        self.scroll_px = self.scroll_px.clamp(0, max_s);
    }

    fn ensure_selected_visible(&mut self) {
        let Some(idx) = self.selected else { return };
        let rh = self.layout.row_h;
        let top = idx as i32 * rh;
        let bot = top + rh;
        let view_h = self.layout.rows_area.height();
        if top < self.scroll_px {
            self.scroll_px = top;
        } else if bot > self.scroll_px + view_h {
            self.scroll_px = bot - view_h;
        }
        self.clamp_scroll();
    }

    fn accept_selection(&mut self, hwnd: HWND) {
        match self.cfg.mode {
            Mode::Folder => {
                let raw = self.bottom_input.text.trim();
                let candidate = if !raw.is_empty() {
                    let p = PathBuf::from(raw);
                    if p.is_absolute() { p } else { self.current_dir.join(p) }
                } else {
                    self.current_dir.clone()
                };
                if candidate.is_dir() {
                    let final_path = fs::canonicalize(&candidate).map(strip_verbatim).unwrap_or(candidate);
                    self.result = Some(final_path);
                    self.exited = true;
                    unsafe { DestroyWindow(hwnd) };
                } else {
                    self.status_msg = Some(("Wybrany folder nie istnieje".to_string(), true));
                }
            }
            Mode::File => {
                let raw = self.bottom_input.text.trim().to_string();
                let candidate = if !raw.is_empty() {
                    let p = PathBuf::from(&raw);
                    if p.is_absolute() { p } else { self.current_dir.join(p) }
                } else if let Some(e) = self.selected_entry() {
                    e.path.clone()
                } else {
                    self.status_msg = Some(("Wybierz plik".to_string(), true));
                    return;
                };

                if candidate.is_dir() {
                    self.navigate_to(candidate, true);
                    self.bottom_input.set("");
                } else if candidate.is_file() {
                    let final_path = fs::canonicalize(&candidate).map(strip_verbatim).unwrap_or(candidate);
                    self.result = Some(final_path);
                    self.exited = true;
                    unsafe { DestroyWindow(hwnd) };
                } else {
                    self.status_msg = Some(("Wybrany plik nie istnieje".to_string(), true));
                }
            }
        }
    }

    fn cancel(&mut self, hwnd: HWND) {
        self.result = None;
        self.exited = true;
        unsafe { DestroyWindow(hwnd) };
    }

    fn compute_layout(&mut self, w: i32, h: i32, hdc: HDC) {
        let s = |v: i32| ((v as f32) * (self.dpi as f32 / 96.0)).round() as i32;
        let toolbar_h = s(48);
        let bottom_h = s(64);
        let header_h = s(30);
        let row_h = s(28);
        let sidebar_w = s(196).min((w / 3).max(s(140)));
        let pad = s(10);

        let btn_w = s(30);
        let btn_h = s(28);
        let btn_y = (toolbar_h - btn_h) / 2;
        let back_btn = RECT::new(pad, btn_y, pad + btn_w, btn_y + btn_h);
        let fwd_btn = RECT::new(back_btn.right + s(4), btn_y, back_btn.right + s(4) + btn_w, btn_y + btn_h);
        let up_btn = RECT::new(fwd_btn.right + s(4), btn_y, fwd_btn.right + s(4) + btn_w, btn_y + btn_h);

        let search_w = s(200).min((w / 4).max(s(120)));
        let search_box = RECT::new(w - pad - search_w, btn_y, w - pad, btn_y + btn_h);
        let search_clear = RECT::new(search_box.right - s(24), search_box.top, search_box.right, search_box.bottom);
        let path_box = RECT::new(up_btn.right + s(10), btn_y, search_box.left - s(10), btn_y + btn_h);

        let sidebar_rect = RECT::new(0, toolbar_h, sidebar_w, h - bottom_h);
        let mut sidebar_items = Vec::new();
        let mut sy = toolbar_h + s(30);
        let item_h = s(27);
        let mut saw_drive = false;
        for (idx, place) in self.places.iter().enumerate() {
            if place.is_drive && !saw_drive {
                saw_drive = true;
                sy += s(30);
            }
            let r = RECT::new(s(6), sy, sidebar_w - s(6), sy + item_h);
            sidebar_items.push((r, idx));
            sy += item_h + s(1);
        }

        let list_area = RECT::new(sidebar_w, toolbar_h, w, h - bottom_h);
        let header_rect = RECT::new(list_area.left, list_area.top, list_area.right, list_area.top + header_h);
        let rows_area = RECT::new(list_area.left, header_rect.bottom, list_area.right, list_area.bottom);

        let list_w = list_area.width() - s(10);
        let size_w = s(88);
        let type_w = s(112).min((list_w / 5).max(s(76)));
        let date_w = s(132).min((list_w / 4).max(s(96)));
        let name_w = (list_w - size_w - type_w - date_w).max(s(120));

        let c0 = RECT::new(list_area.left, header_rect.top, list_area.left + name_w, header_rect.bottom);
        let c1 = RECT::new(c0.right, header_rect.top, c0.right + date_w, header_rect.bottom);
        let c2 = RECT::new(c1.right, header_rect.top, c1.right + type_w, header_rect.bottom);
        let c3 = RECT::new(c2.right, header_rect.top, list_area.right, header_rect.bottom);

        let scroll_w = s(10);
        let scroll_track = RECT::new(list_area.right - scroll_w, rows_area.top, list_area.right, rows_area.bottom);
        let total_h = (self.visible.len() as i32) * row_h;
        let view_h = rows_area.height();
        let scroll_thumb = if total_h > view_h && view_h > 0 {
            let thumb_h = ((view_h as f32 / total_h as f32) * view_h as f32).round() as i32;
            let thumb_h = thumb_h.clamp(s(24), view_h);
            let max_s = (total_h - view_h).max(1);
            let max_y = (view_h - thumb_h).max(0);
            let y = rows_area.top + ((self.scroll_px as f32 / max_s as f32) * max_y as f32).round() as i32;
            RECT::new(scroll_track.left + s(2), y, scroll_track.right - s(2), y + thumb_h)
        } else {
            RECT::default()
        };

        let bottom_bar = RECT::new(0, h - bottom_h, w, h);
        let b_btn_h = s(30);
        let b_btn_y = bottom_bar.top + (bottom_h - b_btn_h) / 2;
        let new_folder_btn = RECT::new(pad, b_btn_y, pad + s(106), b_btn_y + b_btn_h);

        let cancel_w = s(86);
        let confirm_w = if self.cfg.mode == Mode::Folder { s(126) } else { s(96) };
        let cancel_btn = RECT::new(w - pad - cancel_w, b_btn_y, w - pad, b_btn_y + b_btn_h);
        let confirm_btn = RECT::new(cancel_btn.left - s(8) - confirm_w, b_btn_y, cancel_btn.left - s(8), b_btn_y + b_btn_h);

        let lbl_w = s(48);
        let bottom_label = RECT::new(new_folder_btn.right + s(14), b_btn_y, new_folder_btn.right + s(14) + lbl_w, b_btn_y + b_btn_h);
        let bottom_input = RECT::new(bottom_label.right + s(4), b_btn_y, confirm_btn.left - s(14), b_btn_y + b_btn_h);

        // Inline dark rename overlay card centered in rows_area
        let card_w = s(420).min((rows_area.width() - s(24)).max(s(220)));
        let card_h = s(128);
        let card_l = rows_area.left + (rows_area.width() - card_w) / 2;
        let card_t = rows_area.top + ((rows_area.height() - card_h) / 2).max(s(12));
        let rename_card = RECT::new(card_l, card_t, card_l + card_w, card_t + card_h);
        let rename_input = RECT::new(card_l + s(16), card_t + s(40), card_l + card_w - s(16), card_t + s(70));
        let rbtn_h = s(28);
        let rbtn_y = card_t + card_h - s(14) - rbtn_h;
        let rename_cancel_btn = RECT::new(card_l + card_w - s(16) - s(80), rbtn_y, card_l + card_w - s(16), rbtn_y + rbtn_h);
        let rename_ok_btn = RECT::new(rename_cancel_btn.left - s(8) - s(84), rbtn_y, rename_cancel_btn.left - s(8), rbtn_y + rbtn_h);

        // Compute breadcrumb segments
        let mut crumbs = Vec::new();
        let segs = split_breadcrumbs(&self.current_dir);
        let mut cx = path_box.left + s(6);
        let prev_font = if self.font_small != 0 {
            unsafe { SelectObject(hdc, self.font_small) }
        } else {
            0
        };
        for (idx, (label, path)) in segs.iter().enumerate() {
            let tw = measure_text_w(hdc, label);
            let seg_w = tw + s(12);
            let sep_w = if idx + 1 < segs.len() { s(12) } else { 0 };
            if cx + seg_w > path_box.right - s(6) && !crumbs.is_empty() {
                break;
            }
            crumbs.push((RECT::new(cx, path_box.top + s(2), cx + seg_w, path_box.bottom - s(2)), path.clone()));
            cx += seg_w + sep_w;
        }
        if prev_font != 0 {
            unsafe { SelectObject(hdc, prev_font) };
        }

        self.layout = Layout {
            width: w,
            height: h,
            scale: self.dpi as f32 / 96.0,
            back_btn,
            fwd_btn,
            up_btn,
            path_box,
            search_box,
            search_clear,
            sidebar_rect,
            sidebar_items,
            list_area,
            header_rect,
            col_rects: [
                (c0, SortKey::Name),
                (c1, SortKey::Date),
                (c2, SortKey::Type),
                (c3, SortKey::Size),
            ],
            rows_area,
            scroll_track,
            scroll_thumb,
            bottom_bar,
            new_folder_btn,
            bottom_label,
            bottom_input,
            confirm_btn,
            cancel_btn,
            rename_card,
            rename_input,
            rename_ok_btn,
            rename_cancel_btn,
            crumbs,
            row_h,
            toolbar_h,
            header_h,
            bottom_h,
        };
    }

    fn hit_test(&self, x: i32, y: i32) -> Hit {
        let l = &self.layout;
        if self.focus == Focus::Rename {
            if l.rename_ok_btn.contains(x, y) { return Hit::RenameConfirmBtn; }
            if l.rename_cancel_btn.contains(x, y) { return Hit::RenameCancelBtn; }
            if l.rename_input.contains(x, y) { return Hit::RenameInput; }
            if l.rename_card.contains(x, y) { return Hit::RenameCard; }
            return Hit::None;
        }
        if l.back_btn.contains(x, y) { return Hit::Back; }
        if l.fwd_btn.contains(x, y) { return Hit::Forward; }
        if l.up_btn.contains(x, y) { return Hit::Up; }
        if !self.search.text.is_empty() && l.search_clear.contains(x, y) { return Hit::SearchClear; }
        if l.search_box.contains(x, y) { return Hit::SearchBox; }
        if l.path_box.contains(x, y) {
            if self.focus != Focus::PathEdit {
                for (i, (r, _)) in l.crumbs.iter().enumerate() {
                    if r.contains(x, y) {
                        return Hit::BreadcrumbSeg(i);
                    }
                }
            }
            return Hit::BreadcrumbBar;
        }
        for &(r, idx) in &l.sidebar_items {
            if r.contains(x, y) {
                return Hit::SidebarItem(idx);
            }
        }
        for &(r, key) in &l.col_rects {
            if r.contains(x, y) {
                return Hit::ColHeader(key);
            }
        }
        if l.scroll_thumb.height() > 0 && l.scroll_thumb.contains(x, y) {
            return Hit::ScrollThumb;
        }
        if l.scroll_thumb.height() > 0 && l.scroll_track.contains(x, y) {
            return Hit::ScrollTrack;
        }
        if l.rows_area.contains(x, y) {
            let rel_y = y - l.rows_area.top + self.scroll_px;
            if rel_y >= 0 {
                let row = (rel_y / l.row_h) as usize;
                if row < self.visible.len() {
                    return Hit::Row(row);
                }
            }
            return Hit::None;
        }
        if l.new_folder_btn.contains(x, y) { return Hit::NewFolderBtn; }
        if l.bottom_input.contains(x, y) { return Hit::BottomInput; }
        if l.confirm_btn.contains(x, y) { return Hit::ConfirmBtn; }
        if l.cancel_btn.contains(x, y) { return Hit::CancelBtn; }
        Hit::None
    }

    fn paint(&mut self, hdc: HDC) {
        let l = &self.layout;
        let w = l.width;
        let h = l.height;
        if w <= 0 || h <= 0 { return; }

        unsafe {
            SetBkMode(hdc, TRANSPARENT);
        }

        // Backgrounds
        fill_rect(hdc, RECT::new(0, 0, w, l.toolbar_h), COL_BG_PANEL);
        fill_rect(hdc, l.sidebar_rect, COL_BG_PANEL);
        fill_rect(hdc, l.header_rect, COL_BG_HEADER);
        fill_rect(hdc, l.rows_area, COL_BG_MAIN);
        fill_rect(hdc, l.bottom_bar, COL_BG_PANEL);

        // Hairline borders
        fill_rect(hdc, RECT::new(0, l.toolbar_h - 1, w, l.toolbar_h), COL_BORDER);
        fill_rect(hdc, RECT::new(l.sidebar_rect.right - 1, l.toolbar_h, l.sidebar_rect.right, h - l.bottom_h), COL_BORDER);
        fill_rect(hdc, RECT::new(l.list_area.left, l.header_rect.bottom - 1, w, l.header_rect.bottom), COL_BORDER);
        fill_rect(hdc, RECT::new(0, l.bottom_bar.top, w, l.bottom_bar.top + 1), COL_BORDER);

        // Top toolbar buttons: Back, Forward, Up
        let can_back = self.history_idx > 0;
        let can_fwd = self.history_idx + 1 < self.history.len();
        let can_up = self.current_dir.parent().is_some();
        draw_nav_button(hdc, l.back_btn, self.hover == Hit::Back && can_back, can_back, 0, self.s(1));
        draw_nav_button(hdc, l.fwd_btn, self.hover == Hit::Forward && can_fwd, can_fwd, 1, self.s(1));
        draw_nav_button(hdc, l.up_btn, self.hover == Hit::Up && can_up, can_up, 2, self.s(1));

        // Path / Breadcrumb bar
        let path_focused = self.focus == Focus::PathEdit;
        draw_round_box(
            hdc,
            l.path_box,
            COL_BG_INPUT,
            if path_focused { COL_ACCENT } else { COL_BORDER },
            self.s(6),
        );
        if path_focused {
            draw_text_input(
                hdc,
                l.path_box,
                &self.path_input,
                self.font_small,
                COL_TEXT_PRI,
                true,
                self.s(8),
                "",
            );
        } else {
            unsafe { SelectObject(hdc, self.font_small) };
            for (i, (r, _)) in l.crumbs.iter().enumerate() {
                let seg_label = split_breadcrumbs(&self.current_dir)
                    .get(i)
                    .map(|(lbl, _)| lbl.clone())
                    .unwrap_or_default();
                let is_hov = self.hover == Hit::BreadcrumbSeg(i);
                if is_hov {
                    draw_round_box(hdc, *r, COL_BG_HOVER, COL_BORDER_HI, self.s(4));
                }
                let col = if i + 1 == l.crumbs.len() { COL_TEXT_PRI } else { COL_TEXT_SEC };
                draw_text(hdc, *r, &seg_label, col, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                if i + 1 < l.crumbs.len() {
                    let sep = RECT::new(r.right, r.top, r.right + self.s(12), r.bottom);
                    draw_text(hdc, sep, "›", COL_TEXT_DIM, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                }
            }
        }

        // Search input
        let search_focused = self.focus == Focus::Search;
        draw_round_box(
            hdc,
            l.search_box,
            COL_BG_INPUT,
            if search_focused { COL_ACCENT } else { COL_BORDER },
            self.s(6),
        );
        let search_inner = if !self.search.text.is_empty() {
            RECT::new(l.search_box.left, l.search_box.top, l.search_clear.left, l.search_box.bottom)
        } else {
            l.search_box
        };
        draw_text_input(
            hdc,
            search_inner,
            &self.search,
            self.font_small,
            COL_TEXT_PRI,
            search_focused,
            self.s(8),
            "Szukaj...",
        );
        if !self.search.text.is_empty() {
            let col = if self.hover == Hit::SearchClear { COL_TEXT_PRI } else { COL_TEXT_DIM };
            unsafe { SelectObject(hdc, self.font_small) };
            draw_text(hdc, l.search_clear, "×", col, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        }

        // Sidebar sections
        unsafe { SelectObject(hdc, self.font_head) };
        let hdr1 = RECT::new(self.s(14), l.toolbar_h + self.s(10), l.sidebar_rect.right - self.s(8), l.toolbar_h + self.s(26));
        draw_text(hdc, hdr1, "SZYBKI DOSTĘP", COL_TEXT_DIM, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        let mut drew_drive_hdr = false;
        unsafe { SelectObject(hdc, self.font_small) };
        let cur_canon = self.current_dir.to_string_lossy().to_lowercase();
        for &(r, idx) in &l.sidebar_items {
            let place = &self.places[idx];
            if place.is_drive && !drew_drive_hdr {
                drew_drive_hdr = true;
                fill_rect(hdc, RECT::new(self.s(12), r.top - self.s(26), l.sidebar_rect.right - self.s(12), r.top - self.s(25)), COL_BORDER);
                unsafe { SelectObject(hdc, self.font_head) };
                let hdr2 = RECT::new(self.s(14), r.top - self.s(20), l.sidebar_rect.right - self.s(8), r.top - self.s(4));
                draw_text(hdc, hdr2, "DYSKI", COL_TEXT_DIM, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                unsafe { SelectObject(hdc, self.font_small) };
            }
            let active = place.path.to_string_lossy().to_lowercase().trim_end_matches('\\')
                == cur_canon.trim_end_matches('\\');
            let is_hov = self.hover == Hit::SidebarItem(idx);
            if active {
                draw_round_box(hdc, r, COL_BG_SEL, COL_BG_SEL, self.s(5));
                fill_rect(hdc, RECT::new(r.left, r.top + self.s(5), r.left + self.s(3), r.bottom - self.s(5)), COL_ACCENT);
            } else if is_hov {
                draw_round_box(hdc, r, COL_BG_HOVER, COL_BG_HOVER, self.s(5));
            }
            let icon_cx = r.left + self.s(15);
            let icon_cy = (r.top + r.bottom) / 2;
            let icon_sz = self.s(16);
            if let Some(hicon) = icon_for_place(&mut self.icon_cache, &place.path) {
                draw_shell_icon(hdc, icon_cx, icon_cy, icon_sz, hicon);
            } else if place.is_drive {
                draw_drive_icon(hdc, icon_cx, icon_cy, self.s(6), COL_ACCENT);
            } else {
                draw_folder_icon(hdc, icon_cx, icon_cy, self.s(6), if active { COL_ACCENT } else { COL_ICON_FOLDER });
            }
            let txt_r = RECT::new(r.left + self.s(28), r.top, r.right - self.s(6), r.bottom);
            let col = if active { COL_TEXT_PRI } else { COL_TEXT_SEC };
            draw_text(hdc, txt_r, &place.label, col, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
        }

        // Column headers
        unsafe { SelectObject(hdc, self.font_head) };
        let col_labels = ["Nazwa", "Data modyfikacji", "Typ", "Rozmiar"];
        for (i, &(r, key)) in l.col_rects.iter().enumerate() {
            if self.hover == Hit::ColHeader(key) {
                fill_rect(hdc, r, COL_BG_HOVER);
            }
            let align = if key == SortKey::Size { DT_RIGHT } else { DT_LEFT };
            let pad_r = if key == SortKey::Size {
                RECT::new(r.left + self.s(6), r.top, r.right - self.s(14), r.bottom)
            } else {
                RECT::new(r.left + self.s(10), r.top, r.right - self.s(8), r.bottom)
            };
            let arrow = if self.sort_key == key {
                match self.sort_dir { SortDir::Asc => " ▲", SortDir::Desc => " ▼" }
            } else {
                ""
            };
            let label = format!("{}{}", col_labels[i], arrow);
            let col = if self.sort_key == key { COL_TEXT_PRI } else { COL_TEXT_SEC };
            draw_text(hdc, pad_r, &label, col, align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            if i > 0 {
                fill_rect(hdc, RECT::new(r.left, r.top + self.s(6), r.left + 1, r.bottom - self.s(6)), COL_BORDER);
            }
        }

        // Main file list rows (clipped logically to rows_area)
        unsafe { SelectObject(hdc, self.font_ui) };
        if self.visible.is_empty() {
            let empty_msg = if !self.search.text.is_empty() {
                "Brak wyników dla wyszukiwania."
            } else if self.cfg.mode == Mode::Folder {
                "Brak podfolderów w tym katalogu."
            } else {
                "Ten katalog jest pusty."
            };
            let msg_r = RECT::new(l.rows_area.left, l.rows_area.top + self.s(28), l.rows_area.right, l.rows_area.top + self.s(56));
            draw_text(hdc, msg_r, empty_msg, COL_TEXT_DIM, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        } else {
            let first_row = (self.scroll_px / l.row_h).max(0) as usize;
            let max_vis = (l.rows_area.height() / l.row_h) as usize + 2;
            let last_row = (first_row + max_vis).min(self.visible.len());

            for vis_idx in first_row..last_row {
                let y = l.rows_area.top + (vis_idx as i32) * l.row_h - self.scroll_px;
                if y + l.row_h <= l.rows_area.top || y >= l.rows_area.bottom {
                    continue;
                }
                let clip_top = y.max(l.rows_area.top);
                let clip_bot = (y + l.row_h).min(l.rows_area.bottom);
                let row_r = RECT::new(l.rows_area.left + self.s(4), clip_top, l.scroll_track.left - self.s(2), clip_bot);

                let ent = &self.entries[self.visible[vis_idx]];
                let is_sel = self.selected == Some(vis_idx);
                let is_hov = self.hover == Hit::Row(vis_idx);

                if is_sel {
                    draw_round_box(hdc, row_r, COL_BG_SEL, COL_ACCENT, self.s(4));
                } else if is_hov {
                    draw_round_box(hdc, row_r, COL_BG_HOVER, COL_BG_HOVER, self.s(4));
                }

                // Row content (only draw text when row fits reasonably)
                if clip_bot - clip_top >= self.s(14) {
                    let cy = (y + y + l.row_h) / 2;
                    let c0 = l.col_rects[0].0;
                    let c1 = l.col_rects[1].0;
                    let c2 = l.col_rects[2].0;
                    let c3 = l.col_rects[3].0;

                    let icon_cx = c0.left + self.s(18);
                    let icon_sz = self.s(16);
                    if let Some(hicon) = icon_for_entry(&mut self.icon_cache, &ent.path, ent.is_dir) {
                        draw_shell_icon(hdc, icon_cx, cy, icon_sz, hicon);
                    } else if ent.is_dir {
                        draw_folder_icon(hdc, icon_cx, cy, self.s(6), COL_ICON_FOLDER);
                    } else {
                        draw_file_icon(hdc, icon_cx, cy, self.s(6), COL_ICON_FILE);
                    }

                    unsafe { SelectObject(hdc, self.font_ui) };
                    draw_text(
                        hdc,
                        RECT::new(c0.left + self.s(32), clip_top, c0.right - self.s(6), clip_bot),
                        &ent.name,
                        if is_sel { COL_TEXT_PRI } else { COL_TEXT_PRI },
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                    );

                    unsafe { SelectObject(hdc, self.font_small) };
                    let dt = format_datetime(ent.modified_secs + self.tz_offset);
                    draw_text(
                        hdc,
                        RECT::new(c1.left + self.s(10), clip_top, c1.right - self.s(6), clip_bot),
                        &dt,
                        COL_TEXT_SEC,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                    );
                    draw_text(
                        hdc,
                        RECT::new(c2.left + self.s(10), clip_top, c2.right - self.s(6), clip_bot),
                        &ent.type_label,
                        COL_TEXT_SEC,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                    );
                    let sz = format_size(ent.size, ent.is_dir);
                    draw_text(
                        hdc,
                        RECT::new(c3.left + self.s(4), clip_top, l.scroll_track.left - self.s(10), clip_bot),
                        &sz,
                        COL_TEXT_SEC,
                        DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                    );
                }
            }
        }

        // Scrollbar
        if l.scroll_thumb.height() > 0 {
            let col = if self.dragging_scroll || self.hover == Hit::ScrollThumb {
                COL_SCROLL_HOV
            } else {
                COL_SCROLL
            };
            draw_round_box(hdc, l.scroll_thumb, col, col, self.s(3));
        }

        // Bottom bar
        draw_round_box(
            hdc,
            l.new_folder_btn,
            if self.hover == Hit::NewFolderBtn { COL_BG_HOVER } else { COL_BG_HEADER },
            COL_BORDER_HI,
            self.s(6),
        );
        unsafe { SelectObject(hdc, self.font_small) };
        draw_text(hdc, l.new_folder_btn, "Nowy folder", COL_TEXT_PRI, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        let lbl = if self.cfg.mode == Mode::Folder { "Folder:" } else { "Plik:" };
        draw_text(hdc, l.bottom_label, lbl, COL_TEXT_SEC, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        let bot_focused = self.focus == Focus::BottomInput;
        draw_round_box(
            hdc,
            l.bottom_input,
            COL_BG_INPUT,
            if bot_focused { COL_ACCENT } else { COL_BORDER },
            self.s(6),
        );
        draw_text_input(
            hdc,
            l.bottom_input,
            &self.bottom_input,
            self.font_small,
            COL_TEXT_PRI,
            bot_focused,
            self.s(8),
            if self.cfg.mode == Mode::Folder { "Ścieżka folderu..." } else { "Nazwa pliku..." },
        );

        // Status message subtle line right under bottom input if present
        if let Some((ref msg, is_err)) = self.status_msg {
            let sr = RECT::new(l.bottom_input.left, l.bottom_input.bottom + self.s(1), l.bottom_input.right, l.bottom_bar.bottom - self.s(1));
            draw_text(hdc, sr, msg, if is_err { COL_ERROR } else { COL_TEXT_DIM }, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
        }

        // Primary confirm button (Rust accent)
        let confirm_col = if self.hover == Hit::ConfirmBtn { COL_ACCENT_HOV } else { COL_ACCENT };
        draw_round_box(hdc, l.confirm_btn, confirm_col, confirm_col, self.s(6));
        unsafe { SelectObject(hdc, self.font_bold) };
        let confirm_lbl = if self.cfg.mode == Mode::Folder { "Wybierz folder" } else { "Otwórz" };
        draw_text(hdc, l.confirm_btn, confirm_lbl, 0xFFFFFF, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        // Cancel button
        draw_round_box(
            hdc,
            l.cancel_btn,
            if self.hover == Hit::CancelBtn { COL_BG_HOVER } else { COL_BG_HEADER },
            COL_BORDER_HI,
            self.s(6),
        );
        unsafe { SelectObject(hdc, self.font_small) };
        draw_text(hdc, l.cancel_btn, "Anuluj", COL_TEXT_PRI, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

        // Inline dark rename overlay prompt
        if self.focus == Focus::Rename {
            let c = l.rename_card;
            draw_round_box(hdc, c, COL_BG_PANEL, COL_ACCENT, self.s(8));
            unsafe { SelectObject(hdc, self.font_bold) };
            let title = match self.renaming.as_ref().map(|(_, _, is_dir)| *is_dir) {
                Some(true) => "Zmień nazwę folderu",
                _ => "Zmień nazwę pliku",
            };
            draw_text(
                hdc,
                RECT::new(c.left + self.s(16), c.top + self.s(10), c.right - self.s(16), c.top + self.s(32)),
                title,
                COL_TEXT_PRI,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            draw_round_box(hdc, l.rename_input, COL_BG_INPUT, COL_ACCENT, self.s(6));
            draw_text_input(
                hdc,
                l.rename_input,
                &self.rename_input,
                self.font_ui,
                COL_TEXT_PRI,
                true,
                self.s(8),
                "Nowa nazwa...",
            );
            unsafe { SelectObject(hdc, self.font_small) };
            let hint_r = RECT::new(c.left + self.s(16), l.rename_ok_btn.top, l.rename_ok_btn.left - self.s(8), l.rename_ok_btn.bottom);
            if let Some(ref err) = self.rename_error {
                draw_text(hdc, hint_r, err, COL_ERROR, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
            } else {
                draw_text(hdc, hint_r, "Enter — zapisz  •  Esc — anuluj", COL_TEXT_DIM, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
            }
            let ok_col = if self.hover == Hit::RenameConfirmBtn { COL_ACCENT_HOV } else { COL_ACCENT };
            draw_round_box(hdc, l.rename_ok_btn, ok_col, ok_col, self.s(6));
            unsafe { SelectObject(hdc, self.font_bold) };
            draw_text(hdc, l.rename_ok_btn, "Zapisz", 0xFFFFFF, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            draw_round_box(
                hdc,
                l.rename_cancel_btn,
                if self.hover == Hit::RenameCancelBtn { COL_BG_HOVER } else { COL_BG_HEADER },
                COL_BORDER_HI,
                self.s(6),
            );
            unsafe { SelectObject(hdc, self.font_small) };
            draw_text(hdc, l.rename_cancel_btn, "Anuluj", COL_TEXT_PRI, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        }
    }
}

// ============================================================================
// GDI Drawing Helpers
// ============================================================================

fn fill_rect(hdc: HDC, r: RECT, hex: u32) {
    if r.width() <= 0 || r.height() <= 0 { return; }
    unsafe {
        let br = CreateSolidBrush(hex_color(hex));
        FillRect(hdc, &r, br);
        DeleteObject(br);
    }
}

fn draw_round_box(hdc: HDC, r: RECT, fill_hex: u32, border_hex: u32, radius: i32) {
    if r.width() <= 0 || r.height() <= 0 { return; }
    unsafe {
        let br = CreateSolidBrush(hex_color(fill_hex));
        let pen = CreatePen(PS_SOLID, 1, hex_color(border_hex));
        let old_br = SelectObject(hdc, br);
        let old_pen = SelectObject(hdc, pen);
        RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
        SelectObject(hdc, old_br);
        SelectObject(hdc, old_pen);
        DeleteObject(br);
        DeleteObject(pen);
    }
}

fn draw_text(hdc: HDC, mut r: RECT, text: &str, hex: u32, flags: u32) {
    if text.is_empty() || r.width() <= 0 || r.height() <= 0 { return; }
    let wide: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        SetTextColor(hdc, hex_color(hex));
        DrawTextW(hdc, wide.as_ptr(), wide.len() as i32, &mut r, flags);
    }
}

fn measure_text_w(hdc: HDC, text: &str) -> i32 {
    if text.is_empty() { return 0; }
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut pt = POINT::default();
    unsafe {
        GetTextExtentPoint32W(hdc, wide.as_ptr(), wide.len() as i32, &mut pt);
    }
    pt.x
}

fn draw_text_input(
    hdc: HDC,
    r: RECT,
    input: &TextInput,
    font: HFONT,
    color_hex: u32,
    focused: bool,
    pad: i32,
    placeholder: &str,
) {
    unsafe { SelectObject(hdc, font) };
    let inner = RECT::new(r.left + pad, r.top, r.right - pad, r.bottom);
    if input.text.is_empty() && !placeholder.is_empty() && !focused {
        draw_text(hdc, inner, placeholder, COL_TEXT_DIM, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        return;
    }
    if focused && input.sel_all && !input.text.is_empty() {
        let tw = measure_text_w(hdc, &input.text).min(inner.width());
        let sr = RECT::new(inner.left, inner.top + 4, inner.left + tw, inner.bottom - 4);
        fill_rect(hdc, sr, COL_BG_SEL);
    }
    draw_text(hdc, inner, &input.text, color_hex, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
    if focused && !input.sel_all {
        let bi = input.byte_idx(input.cursor);
        let prefix = &input.text[..bi];
        let cx = inner.left + measure_text_w(hdc, prefix).min(inner.width() - 1);
        fill_rect(hdc, RECT::new(cx, inner.top + 6, cx + 1, inner.bottom - 6), COL_ACCENT);
    }
}

fn draw_nav_button(hdc: HDC, r: RECT, hovered: bool, enabled: bool, kind: u8, pen_w: i32) {
    let fill = if hovered { COL_BG_HOVER } else { COL_BG_HEADER };
    let border = if hovered { COL_BORDER_HI } else { COL_BORDER };
    draw_round_box(hdc, r, fill, border, 6);
    let col = if enabled { COL_TEXT_PRI } else { COL_TEXT_DIM };
    let cx = (r.left + r.right) / 2;
    let cy = (r.top + r.bottom) / 2;
    let d = 4;
    unsafe {
        let pen = CreatePen(PS_SOLID, pen_w.max(1), hex_color(col));
        let old = SelectObject(hdc, pen);
        match kind {
            0 => { // Back <
                MoveToEx(hdc, cx + 2, cy - d, std::ptr::null_mut());
                LineTo(hdc, cx - 2, cy);
                LineTo(hdc, cx + 2, cy + d);
            }
            1 => { // Forward >
                MoveToEx(hdc, cx - 2, cy - d, std::ptr::null_mut());
                LineTo(hdc, cx + 2, cy);
                LineTo(hdc, cx - 2, cy + d);
            }
            _ => { // Up ^
                MoveToEx(hdc, cx - d, cy + 2, std::ptr::null_mut());
                LineTo(hdc, cx, cy - 2);
                LineTo(hdc, cx + d, cy + 2);
            }
        }
        SelectObject(hdc, old);
        DeleteObject(pen);
    }
}

fn load_shell_icon(path: &str, attrs: u32, use_file_attrs: bool) -> Option<HICON> {
    let wide = to_wide(path);
    let mut sfi = unsafe { std::mem::zeroed::<SHFILEINFOW>() };
    let mut flags = SHGFI_ICON | SHGFI_SMALLICON;
    if use_file_attrs {
        flags |= SHGFI_USEFILEATTRIBUTES;
    }
    let res = unsafe {
        SHGetFileInfoW(
            wide.as_ptr(),
            attrs,
            &mut sfi,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            flags,
        )
    };
    if res != 0 && sfi.hIcon != 0 {
        Some(sfi.hIcon)
    } else {
        None
    }
}

fn get_cached_icon(
    cache: &mut HashMap<String, Option<HICON>>,
    key: String,
    path: &str,
    attrs: u32,
    use_file_attrs: bool,
) -> Option<HICON> {
    if let Some(&cached) = cache.get(&key) {
        return cached;
    }
    let icon = load_shell_icon(path, attrs, use_file_attrs);
    if cache.len() >= MAX_ICON_CACHE {
        if let Some(evict_key) = cache.keys().find(|k| k.as_str() != "__dir__").cloned() {
            if let Some(Some(old_h)) = cache.remove(&evict_key) {
                if old_h != 0 {
                    unsafe { DestroyIcon(old_h) };
                }
            }
        }
    }
    cache.insert(key, icon);
    icon
}

fn icon_for_entry(
    cache: &mut HashMap<String, Option<HICON>>,
    path: &Path,
    is_dir: bool,
) -> Option<HICON> {
    if is_dir {
        return get_cached_icon(
            cache,
            "__dir__".to_string(),
            "folder",
            FILE_ATTRIBUTE_DIRECTORY,
            true,
        );
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| format!(".{}", s.to_lowercase()));
    match ext.as_deref() {
        Some(".exe") | Some(".lnk") | Some(".ico") => {
            let full = path.to_string_lossy().to_string();
            let key = full.to_lowercase();
            get_cached_icon(cache, key, &full, 0, false)
        }
        Some(e) => {
            let dummy = format!("file{e}");
            get_cached_icon(cache, e.to_string(), &dummy, FILE_ATTRIBUTE_NORMAL, true)
        }
        None => get_cached_icon(
            cache,
            "__file__".to_string(),
            "file",
            FILE_ATTRIBUTE_NORMAL,
            true,
        ),
    }
}

fn icon_for_place(cache: &mut HashMap<String, Option<HICON>>, path: &Path) -> Option<HICON> {
    let full = path.to_string_lossy().to_string();
    let key = format!("__place__{}", full.to_lowercase());
    get_cached_icon(cache, key, &full, 0, false)
}

fn draw_shell_icon(hdc: HDC, cx: i32, cy: i32, size: i32, hicon: HICON) {
    let x = cx - size / 2;
    let y = cy - size / 2;
    unsafe {
        DrawIconEx(hdc, x, y, hicon, size, size, 0, 0, DI_NORMAL);
    }
}

fn draw_folder_icon(hdc: HDC, cx: i32, cy: i32, r: i32, hex: u32) {
    unsafe {
        let br = CreateSolidBrush(hex_color(hex));
        let pen = CreatePen(PS_SOLID, 1, hex_color(hex));
        let old_br = SelectObject(hdc, br);
        let old_pen = SelectObject(hdc, pen);
        let pts = [
            POINT { x: cx - r, y: cy - r + 1 },
            POINT { x: cx - 1, y: cy - r + 1 },
            POINT { x: cx + 1, y: cy - r + 3 },
            POINT { x: cx + r, y: cy - r + 3 },
            POINT { x: cx + r, y: cy + r - 1 },
            POINT { x: cx - r, y: cy + r - 1 },
        ];
        Polygon(hdc, pts.as_ptr(), pts.len() as i32);
        SelectObject(hdc, old_br);
        SelectObject(hdc, old_pen);
        DeleteObject(br);
        DeleteObject(pen);
    }
}

fn draw_file_icon(hdc: HDC, cx: i32, cy: i32, r: i32, hex: u32) {
    unsafe {
        let pen = CreatePen(PS_SOLID, 1, hex_color(hex));
        let old_br = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        let old_pen = SelectObject(hdc, pen);
        Rectangle(hdc, cx - r + 1, cy - r, cx + r - 1, cy + r);
        SelectObject(hdc, old_br);
        SelectObject(hdc, old_pen);
        DeleteObject(pen);
    }
}

fn draw_drive_icon(hdc: HDC, cx: i32, cy: i32, r: i32, hex: u32) {
    unsafe {
        let pen = CreatePen(PS_SOLID, 1, hex_color(hex));
        let old_br = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        let old_pen = SelectObject(hdc, pen);
        Rectangle(hdc, cx - r, cy - r + 2, cx + r, cy + r - 2);
        SelectObject(hdc, old_br);
        SelectObject(hdc, old_pen);
        DeleteObject(pen);
    }
    fill_rect(hdc, RECT::new(cx + r - 4, cy, cx + r - 2, cy + 2), hex);
}

fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p
    }
}

fn apply_dark_titlebar(hwnd: HWND) {
    unsafe {
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const i32 as *const u8, 4);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE_OLD, &dark as *const i32 as *const u8, 4);
        let caption = hex_color(COL_BG_PANEL);
        let border = hex_color(COL_BORDER);
        let text = hex_color(COL_TEXT_PRI);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, &caption as *const u32 as *const u8, 4);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &border as *const u32 as *const u8, 4);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_TEXT_COLOR, &text as *const u32 as *const u8, 4);
    }
}

fn request_repaint(hwnd: HWND) {
    unsafe {
        InvalidateRect(hwnd, std::ptr::null(), 0);
    }
}

fn get_x_lparam(lp: isize) -> i32 {
    (lp as u16) as i16 as i32
}

fn get_y_lparam(lp: isize) -> i32 {
    ((lp >> 16) as u16) as i16 as i32
}

fn active_input_mut(app: &mut App) -> Option<&mut TextInput> {
    match app.focus {
        Focus::PathEdit => Some(&mut app.path_input),
        Focus::Search => Some(&mut app.search),
        Focus::BottomInput => Some(&mut app.bottom_input),
        Focus::Rename => Some(&mut app.rename_input),
        Focus::List => None,
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &mut *ptr;

    match msg {
        WM_GETMINMAXINFO => {
            let mmi = &mut *(lparam as *mut MINMAXINFO);
            mmi.pt_min_track_size.x = app.s(680);
            mmi.pt_min_track_size.y = app.s(440);
            0
        }
        WM_ERASEBKGND => 1,
        WM_DPICHANGED => {
            let new_dpi = (wparam & 0xFFFF) as u32;
            if new_dpi >= 72 {
                app.dpi = new_dpi;
                app.rebuild_fonts();
            }
            request_repaint(hwnd);
            0
        }
        WM_SIZE => {
            request_repaint(hwnd);
            0
        }
        WM_PAINT => {
            let mut ps = std::mem::zeroed::<PAINTSTRUCT>();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            GetClientRect(hwnd, &mut rc);
            let w = rc.width();
            let h = rc.height();
            if w > 0 && h > 0 {
                let mem_dc = CreateCompatibleDC(hdc);
                let bmp = CreateCompatibleBitmap(hdc, w, h);
                let old_bmp = SelectObject(mem_dc, bmp);
                app.compute_layout(w, h, mem_dc);
                app.paint(mem_dc);
                BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
                SelectObject(mem_dc, old_bmp);
                DeleteObject(bmp);
                DeleteDC(mem_dc);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_SETCURSOR => {
            if (lparam & 0xFFFF) as isize == HTCLIENT {
                let cur_id = match app.hover {
                    Hit::SearchBox | Hit::BottomInput | Hit::RenameInput => IDC_IBEAM,
                    Hit::BreadcrumbBar if app.focus == Focus::PathEdit => IDC_IBEAM,
                    Hit::Back | Hit::Forward | Hit::Up | Hit::SearchClear
                    | Hit::BreadcrumbSeg(_) | Hit::SidebarItem(_) | Hit::ColHeader(_)
                    | Hit::NewFolderBtn | Hit::ConfirmBtn | Hit::CancelBtn
                    | Hit::RenameConfirmBtn | Hit::RenameCancelBtn => IDC_HAND,
                    _ => IDC_ARROW,
                };
                let c = LoadCursorW(0, cur_id as *const u16);
                SetCursor(c);
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            let x = get_x_lparam(lparam);
            let y = get_y_lparam(lparam);
            if app.dragging_scroll {
                let track_h = app.layout.rows_area.height();
                let thumb_h = app.layout.scroll_thumb.height();
                let max_y = (track_h - thumb_h).max(1);
                let max_s = app.max_scroll();
                let dy = y - app.drag_start_y;
                app.scroll_px = (app.drag_start_scroll + ((dy as f32 / max_y as f32) * max_s as f32).round() as i32)
                    .clamp(0, max_s);
                request_repaint(hwnd);
                return 0;
            }
            let new_hit = app.hit_test(x, y);
            if new_hit != app.hover {
                app.hover = new_hit;
                request_repaint(hwnd);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = get_x_lparam(lparam);
            let y = get_y_lparam(lparam);
            let hit = app.hit_test(x, y);
            match hit {
                Hit::Back => app.go_back(),
                Hit::Forward => app.go_forward(),
                Hit::Up => app.go_up(),
                Hit::BreadcrumbSeg(i) => {
                    if let Some((_, p)) = app.layout.crumbs.get(i).cloned() {
                        app.navigate_to(p, true);
                    }
                }
                Hit::BreadcrumbBar => {
                    app.focus = Focus::PathEdit;
                    app.path_input.set(app.current_dir.to_string_lossy().to_string());
                    app.path_input.sel_all = true;
                }
                Hit::SearchBox => {
                    app.focus = Focus::Search;
                }
                Hit::SearchClear => {
                    app.search.set("");
                    app.apply_filter();
                    app.focus = Focus::Search;
                }
                Hit::SidebarItem(idx) => {
                    if let Some(place) = app.places.get(idx) {
                        let p = place.path.clone();
                        app.navigate_to(p, true);
                    }
                }
                Hit::ColHeader(key) => {
                    app.toggle_sort(key);
                }
                Hit::Row(vis_idx) => {
                    app.focus = Focus::List;
                    app.selected = Some(vis_idx);
                    app.sync_bottom_to_selection();
                }
                Hit::ScrollThumb => {
                    app.dragging_scroll = true;
                    app.drag_start_y = y;
                    app.drag_start_scroll = app.scroll_px;
                    SetCapture(hwnd);
                }
                Hit::ScrollTrack => {
                    let page = (app.layout.rows_area.height() - app.layout.row_h).max(app.layout.row_h);
                    if y < app.layout.scroll_thumb.top {
                        app.scroll_px -= page;
                    } else {
                        app.scroll_px += page;
                    }
                    app.clamp_scroll();
                }
                Hit::BottomInput => {
                    app.focus = Focus::BottomInput;
                }
                Hit::NewFolderBtn => {
                    app.create_new_folder();
                }
                Hit::ConfirmBtn => {
                    app.accept_selection(hwnd);
                    return 0;
                }
                Hit::CancelBtn => {
                    app.cancel(hwnd);
                    return 0;
                }
                Hit::RenameCard | Hit::RenameInput => {
                    app.focus = Focus::Rename;
                }
                Hit::RenameConfirmBtn => {
                    app.commit_rename();
                }
                Hit::RenameCancelBtn => {
                    app.cancel_rename();
                }
                Hit::None => {
                    if app.focus == Focus::Rename {
                        app.cancel_rename();
                    } else {
                        app.focus = Focus::List;
                    }
                }
            }
            request_repaint(hwnd);
            0
        }
        WM_LBUTTONUP => {
            if app.dragging_scroll {
                app.dragging_scroll = false;
                ReleaseCapture();
                request_repaint(hwnd);
            }
            0
        }
        WM_RBUTTONDOWN => {
            if app.focus == Focus::Rename {
                return 0;
            }
            let x = get_x_lparam(lparam);
            let y = get_y_lparam(lparam);
            let hit = app.hit_test(x, y);
            match hit {
                Hit::Row(vis_idx) => {
                    app.focus = Focus::List;
                    app.selected = Some(vis_idx);
                    app.sync_bottom_to_selection();
                    request_repaint(hwnd);
                    UpdateWindow(hwnd);
                    app.show_context_menu(hwnd, true);
                    request_repaint(hwnd);
                }
                _ if app.layout.rows_area.contains(x, y) => {
                    app.focus = Focus::List;
                    request_repaint(hwnd);
                    UpdateWindow(hwnd);
                    app.show_context_menu(hwnd, false);
                    request_repaint(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_LBUTTONDBLCLK => {
            let x = get_x_lparam(lparam);
            let y = get_y_lparam(lparam);
            if let Hit::Row(vis_idx) = app.hit_test(x, y) {
                app.selected = Some(vis_idx);
                if let Some(ent) = app.selected_entry().cloned() {
                    if ent.is_dir {
                        app.navigate_to(ent.path, true);
                    } else if app.cfg.mode == Mode::File {
                        let final_path = fs::canonicalize(&ent.path).map(strip_verbatim).unwrap_or(ent.path);
                        app.result = Some(final_path);
                        app.exited = true;
                        DestroyWindow(hwnd);
                        return 0;
                    }
                }
                request_repaint(hwnd);
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) as u16) as i16 as i32;
            let step = app.layout.row_h * 3;
            if delta > 0 {
                app.scroll_px -= step;
            } else if delta < 0 {
                app.scroll_px += step;
            }
            app.clamp_scroll();
            request_repaint(hwnd);
            0
        }
        WM_KEYDOWN => {
            let ctrl = key_down(VK_CONTROL);
            let shift = key_down(VK_SHIFT);

            // Global shortcuts
            if wparam == VK_ESCAPE {
                if app.focus == Focus::Rename {
                    app.cancel_rename();
                    request_repaint(hwnd);
                    return 0;
                }
                if app.focus == Focus::PathEdit {
                    app.focus = Focus::List;
                    request_repaint(hwnd);
                    return 0;
                }
                if app.focus == Focus::Search && !app.search.text.is_empty() {
                    app.search.set("");
                    app.apply_filter();
                    request_repaint(hwnd);
                    return 0;
                }
                app.cancel(hwnd);
                return 0;
            }
            if app.focus == Focus::Rename {
                // Keep all shortcuts isolated while renaming.
                if ctrl && wparam == VK_A {
                    app.rename_input.sel_all = true;
                } else if ctrl && wparam == VK_C {
                    let txt = app.rename_input.text.clone();
                    set_clipboard_text(hwnd, &txt);
                } else if ctrl && wparam == VK_V {
                    if let Some(clip) = get_clipboard_text(hwnd) {
                        app.rename_input.insert_str(&clip);
                        app.rename_error = None;
                    }
                } else {
                    match wparam {
                        VK_BACK => { app.rename_input.backspace(); app.rename_error = None; }
                        VK_DELETE => { app.rename_input.delete(); app.rename_error = None; }
                        VK_LEFT => app.rename_input.left(),
                        VK_RIGHT => app.rename_input.right(),
                        VK_HOME => app.rename_input.home(),
                        VK_END => app.rename_input.end(),
                        VK_RETURN => app.commit_rename(),
                        _ => {}
                    }
                }
                request_repaint(hwnd);
                return 0;
            }
            if wparam == VK_F5 {
                app.reload_dir(false);
                request_repaint(hwnd);
                return 0;
            }
            if ctrl && wparam == VK_L {
                app.focus = Focus::PathEdit;
                app.path_input.set(app.current_dir.to_string_lossy().to_string());
                app.path_input.sel_all = true;
                request_repaint(hwnd);
                return 0;
            }
            if ctrl && shift && wparam == VK_N {
                app.create_new_folder();
                request_repaint(hwnd);
                return 0;
            }
            if wparam == VK_TAB {
                app.focus = match app.focus {
                    Focus::List => Focus::BottomInput,
                    Focus::BottomInput => Focus::Search,
                    Focus::Search => Focus::PathEdit,
                    Focus::PathEdit => Focus::List,
                    Focus::Rename => Focus::Rename,
                };
                request_repaint(hwnd);
                return 0;
            }

            // Text input handling
            if app.focus != Focus::List {
                if ctrl && wparam == VK_A {
                    if let Some(inp) = active_input_mut(app) { inp.sel_all = true; }
                } else if ctrl && wparam == VK_C {
                    if let Some(inp) = active_input_mut(app) {
                        let txt = inp.text.clone();
                        set_clipboard_text(hwnd, &txt);
                    }
                } else if ctrl && wparam == VK_V {
                    if let Some(clip) = get_clipboard_text(hwnd) {
                        if let Some(inp) = active_input_mut(app) { inp.insert_str(&clip); }
                        if app.focus == Focus::Search { app.apply_filter(); }
                    }
                } else {
                    match wparam {
                        VK_BACK => {
                            if let Some(inp) = active_input_mut(app) { inp.backspace(); }
                            if app.focus == Focus::Search { app.apply_filter(); }
                        }
                        VK_DELETE => {
                            if let Some(inp) = active_input_mut(app) { inp.delete(); }
                            if app.focus == Focus::Search { app.apply_filter(); }
                        }
                        VK_LEFT => { if let Some(inp) = active_input_mut(app) { inp.left(); } }
                        VK_RIGHT => { if let Some(inp) = active_input_mut(app) { inp.right(); } }
                        VK_HOME => { if let Some(inp) = active_input_mut(app) { inp.home(); } }
                        VK_END => { if let Some(inp) = active_input_mut(app) { inp.end(); } }
                        VK_RETURN => {
                            match app.focus {
                                Focus::PathEdit => {
                                    let p = PathBuf::from(app.path_input.text.trim());
                                    app.navigate_to(p, true);
                                }
                                Focus::BottomInput => {
                                    app.accept_selection(hwnd);
                                    return 0;
                                }
                                Focus::Search => {
                                    app.focus = Focus::List;
                                }
                                Focus::List | Focus::Rename => {}
                            }
                        }
                        _ => {}
                    }
                }
                request_repaint(hwnd);
                return 0;
            }

            // List keyboard navigation
            let count = app.visible.len();
            match wparam {
                VK_UP => {
                    if count > 0 {
                        app.selected = Some(match app.selected {
                            Some(i) if i > 0 => i - 1,
                            _ => 0,
                        });
                        app.ensure_selected_visible();
                        app.sync_bottom_to_selection();
                    }
                }
                VK_DOWN => {
                    if count > 0 {
                        app.selected = Some(match app.selected {
                            Some(i) if i + 1 < count => i + 1,
                            Some(i) => i,
                            None => 0,
                        });
                        app.ensure_selected_visible();
                        app.sync_bottom_to_selection();
                    }
                }
                VK_HOME => {
                    if count > 0 {
                        app.selected = Some(0);
                        app.ensure_selected_visible();
                        app.sync_bottom_to_selection();
                    }
                }
                VK_END => {
                    if count > 0 {
                        app.selected = Some(count - 1);
                        app.ensure_selected_visible();
                        app.sync_bottom_to_selection();
                    }
                }
                VK_PRIOR => {
                    let step = (app.layout.rows_area.height() / app.layout.row_h).max(1) as usize;
                    if count > 0 {
                        app.selected = Some(app.selected.unwrap_or(0).saturating_sub(step));
                        app.ensure_selected_visible();
                        app.sync_bottom_to_selection();
                    }
                }
                VK_NEXT => {
                    let step = (app.layout.rows_area.height() / app.layout.row_h).max(1) as usize;
                    if count > 0 {
                        app.selected = Some((app.selected.unwrap_or(0) + step).min(count - 1));
                        app.ensure_selected_visible();
                        app.sync_bottom_to_selection();
                    }
                }
                VK_BACK => {
                    app.go_up();
                }
                VK_F2 => {
                    app.start_rename();
                }
                VK_DELETE => {
                    app.delete_selected(hwnd);
                }
                VK_RETURN => {
                    if let Some(ent) = app.selected_entry().cloned() {
                        if ent.is_dir {
                            app.navigate_to(ent.path, true);
                        } else if app.cfg.mode == Mode::File {
                            let final_path = fs::canonicalize(&ent.path).map(strip_verbatim).unwrap_or(ent.path);
                            app.result = Some(final_path);
                            app.exited = true;
                            DestroyWindow(hwnd);
                            return 0;
                        }
                    } else {
                        app.accept_selection(hwnd);
                        return 0;
                    }
                }
                _ => {}
            }
            request_repaint(hwnd);
            0
        }
        WM_CHAR => {
            if app.focus != Focus::List {
                let code = wparam as u32;
                if code >= 0x20 && code != 0x7F {
                    if let Some(ch) = char::from_u32(code) {
                        if let Some(inp) = active_input_mut(app) {
                            inp.insert_char(ch);
                        }
                        if app.focus == Focus::Search {
                            app.apply_filter();
                        } else if app.focus == Focus::Rename {
                            app.rename_error = None;
                        }
                        request_repaint(hwnd);
                    }
                }
            }
            0
        }
        WM_CLOSE => {
            app.cancel(hwnd);
            0
        }
        WM_DESTROY => {
            app.destroy_icons();
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn run_gui(cfg: Config) -> Option<PathBuf> {
    unsafe {
        let _ = SetProcessDPIAware();
        let h_inst = GetModuleHandleW(std::ptr::null());
        let cls_name = to_wide("FerrisPickerWindowClass");
        let wc = WNDCLASSEXW {
            cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfn_wnd_proc: Some(wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: h_inst,
            h_icon: 0,
            h_cursor: LoadCursorW(0, IDC_ARROW as *const u16),
            hbr_background: 0,
            lpsz_menu_name: std::ptr::null(),
            lpsz_class_name: cls_name.as_ptr(),
            h_icon_sm: 0,
        };
        RegisterClassExW(&wc);

        let win_w = 960;
        let win_h = 600;
        let scr_w = GetSystemMetrics(SM_CXSCREEN);
        let scr_h = GetSystemMetrics(SM_CYSCREEN);
        let x = if scr_w > win_w { (scr_w - win_w) / 2 } else { CW_USEDEFAULT };
        let y = if scr_h > win_h { (scr_h - win_h) / 2 } else { CW_USEDEFAULT };

        let title_w = to_wide(&cfg.title);
        let hwnd = CreateWindowExW(
            0,
            cls_name.as_ptr(),
            title_w.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            x,
            y,
            win_w,
            win_h,
            0,
            0,
            h_inst,
            std::ptr::null_mut(),
        );
        if hwnd == 0 {
            return None;
        }

        let mut app = Box::new(App::new(cfg));
        let dpi = GetDpiForWindow(hwnd);
        app.dpi = if dpi >= 72 { dpi } else { 96 };
        app.rebuild_fonts();

        let raw_ptr = Box::into_raw(app);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw_ptr as isize);

        apply_dark_titlebar(hwnd);
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg = std::mem::zeroed::<MSG>();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let mut finished = Box::from_raw(raw_ptr);
        finished.destroy_icons();
        finished.destroy_fonts();
        finished.result.take()
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let cfg = match parse_args(&args) {
        Ok(c) => c,
        Err(msg) if msg == "HELP" => {
            println!("Użycie: ferris-picker [--mode folder|file] [--dir <path>] [--title <text>] [--filter <ext>]");
            std::process::exit(0);
        }
        Err(err) => {
            let _ = writeln!(io::stderr(), "ferris-picker: {err}");
            std::process::exit(2);
        }
    };

    // Touch SystemTime import only on non-empty fallback (keeps warnings clean).
    let _ = SystemTime::now();

    if let Some(selected) = run_gui(cfg) {
        let _ = writeln!(io::stdout(), "{}", selected.display());
        let _ = io::stdout().flush();
        std::process::exit(0);
    } else {
        std::process::exit(1);
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_entry(name: &str, is_dir: bool, size: u64, modified: i64) -> DirEntryItem {
        DirEntryItem {
            name: name.to_string(),
            path: PathBuf::from(format!(r"C:\test\{name}")),
            is_dir,
            size,
            modified_secs: modified,
            type_label: file_type_label(name, is_dir),
        }
    }

    #[test]
    fn cli_defaults_are_sane() {
        let cfg = parse_args(&[]).unwrap();
        assert_eq!(cfg.mode, Mode::Folder);
        assert_eq!(cfg.title, "Wybierz folder");
        assert!(cfg.filter.is_none());
    }

    #[test]
    fn cli_parses_all_flags_and_inline_values() {
        let args = vec![
            "--mode".into(),
            "file".into(),
            "--title=Wybierz plik Rust".into(),
            "--filter".into(),
            "*.RS; .toml".into(),
        ];
        let cfg = parse_args(&args).unwrap();
        assert_eq!(cfg.mode, Mode::File);
        assert_eq!(cfg.title, "Wybierz plik Rust");
        assert_eq!(cfg.filter.as_deref(), Some("rs,toml"));
    }

    #[test]
    fn cli_rejects_invalid_mode_and_missing_value() {
        assert!(parse_args(&["--mode".into(), "invalid".into()]).is_err());
        assert!(parse_args(&["--dir".into()]).is_err());
        assert!(parse_args(&["--unknown".into()]).is_err());
    }

    #[test]
    fn sort_keeps_folders_first_for_all_keys() {
        let mut items = vec![
            mk_entry("zebra.txt", false, 10, 300),
            mk_entry("beta", true, 0, 100),
            mk_entry("alpha.rs", false, 500, 200),
            mk_entry("alpha", true, 0, 400),
        ];

        sort_entries(&mut items, SortKey::Name, SortDir::Asc);
        assert_eq!(items.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
                   vec!["alpha", "beta", "alpha.rs", "zebra.txt"]);

        sort_entries(&mut items, SortKey::Name, SortDir::Desc);
        assert_eq!(items.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
                   vec!["beta", "alpha", "zebra.txt", "alpha.rs"]);

        sort_entries(&mut items, SortKey::Size, SortDir::Desc);
        assert!(items[0].is_dir && items[1].is_dir);
        assert_eq!(items[2].name, "alpha.rs");
        assert_eq!(items[3].name, "zebra.txt");

        sort_entries(&mut items, SortKey::Date, SortDir::Desc);
        assert_eq!(items[0].name, "alpha");
        assert_eq!(items[1].name, "beta");
        assert_eq!(items[2].name, "zebra.txt");
    }

    #[test]
    fn filter_respects_mode_extension_and_search() {
        let items = vec![
            mk_entry("src", true, 0, 0),
            mk_entry("Docs", true, 0, 0),
            mk_entry("main.rs", false, 100, 0),
            mk_entry("Cargo.toml", false, 50, 0),
            mk_entry("README.md", false, 80, 0),
        ];

        // Folder mode hides files
        let f_idxs = filter_entries(&items, "", Mode::Folder, None);
        assert_eq!(f_idxs, vec![0, 1]);

        // Folder mode + search
        let fs_idxs = filter_entries(&items, "doc", Mode::Folder, None);
        assert_eq!(fs_idxs, vec![1]);

        // File mode + ext filter keeps folders + matching files
        let rs_idxs = filter_entries(&items, "", Mode::File, Some("rs,toml"));
        assert_eq!(rs_idxs, vec![0, 1, 2, 3]);

        // File mode + search + ext filter
        let rs_q = filter_entries(&items, "main", Mode::File, Some("rs"));
        assert_eq!(rs_q, vec![2]);
    }

    #[test]
    fn breadcrumb_splitting_handles_drive_and_unc() {
        let crumbs = split_breadcrumbs(Path::new(r"C:\Users\v3nn7\.config\ferris-bar"));
        assert_eq!(crumbs.len(), 5);
        assert_eq!(crumbs[0], ("C:\\".to_string(), PathBuf::from(r"C:\")));
        assert_eq!(crumbs[1], ("Users".to_string(), PathBuf::from(r"C:\Users")));
        assert_eq!(crumbs[4], ("ferris-bar".to_string(), PathBuf::from(r"C:\Users\v3nn7\.config\ferris-bar")));

        let root_only = split_breadcrumbs(Path::new(r"d:\"));
        assert_eq!(root_only, vec![("D:\\".to_string(), PathBuf::from(r"D:\"))]);

        let unc = split_breadcrumbs(Path::new(r"\\server\share\dir\sub"));
        assert_eq!(unc.len(), 3);
        assert_eq!(unc[0], (r"\\server\share".to_string(), PathBuf::from(r"\\server\share")));
        assert_eq!(unc[2], ("sub".to_string(), PathBuf::from(r"\\server\share\dir\sub")));
    }

    #[test]
    fn size_formatting_works() {
        assert_eq!(format_size(999_999, true), "");
        assert_eq!(format_size(0, false), "0 B");
        assert_eq!(format_size(512, false), "512 B");
        assert_eq!(format_size(1536, false), "1.5 KB");
        assert_eq!(format_size(5 * 1024 * 1024, false), "5.0 MB");
        assert_eq!(format_size(2 * 1024 * 1024 * 1024, false), "2.00 GB");
    }

    #[test]
    fn datetime_formatting_works() {
        assert_eq!(format_datetime(0), "");
        // 2024-02-29 12:34:00 UTC (leap day)
        assert_eq!(format_datetime(1_709_210_040), "2024-02-29 12:34");
    }

    #[test]
    fn rename_validation_rejects_empty_and_invalid_chars() {
        assert_eq!(validate_rename_name("  nowa_nazwa.txt  ").unwrap(), "nowa_nazwa.txt");
        assert!(validate_rename_name("").is_err());
        assert!(validate_rename_name("   ").is_err());
        assert!(validate_rename_name(".").is_err());
        assert!(validate_rename_name("..").is_err());
        for bad in ['/', '\\', ':', '*', '?', '"', '<', '>', '|'] {
            let candidate = format!("foo{bad}bar");
            assert!(
                validate_rename_name(&candidate).is_err(),
                "expected error for invalid char {bad:?}"
            );
        }
    }
}
