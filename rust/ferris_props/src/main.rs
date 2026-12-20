#![windows_subsystem = "windows"]

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Read};
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

// ---------------------------------------------------------------------------
// Win32 types & constants (zero external crates)
// ---------------------------------------------------------------------------

type HWND = *mut core::ffi::c_void;
type HINSTANCE = *mut core::ffi::c_void;
type HICON = *mut core::ffi::c_void;
type HCURSOR = *mut core::ffi::c_void;
type HBRUSH = *mut core::ffi::c_void;
type HPEN = *mut core::ffi::c_void;
type HFONT = *mut core::ffi::c_void;
type HDC = *mut core::ffi::c_void;
type HBITMAP = *mut core::ffi::c_void;
type HGDIOBJ = *mut core::ffi::c_void;
type HGLOBAL = *mut core::ffi::c_void;
type HMENU = *mut core::ffi::c_void;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type BOOL = i32;
type COLORREF = u32;

const WS_OVERLAPPED: u32 = 0x0000_0000;
const WS_CAPTION: u32 = 0x00C0_0000;
const WS_SYSMENU: u32 = 0x0008_0000;
const WS_MINIMIZEBOX: u32 = 0x0002_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_EX_DLGMODALFRAME: u32 = 0x0000_0001;

const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;

const SW_SHOW: i32 = 5;
const GWLP_USERDATA: i32 = -21;

const WM_NCCREATE: u32 = 0x0081;
const WM_NCDESTROY: u32 = 0x0082;
const WM_DESTROY: u32 = 0x0002;
const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_KEYDOWN: u32 = 0x0100;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_TIMER: u32 = 0x0113;
const WM_APP: u32 = 0x8000;
const WM_APP_SCAN_UPDATE: u32 = WM_APP + 1;
const WM_APP_SCAN_DONE: u32 = WM_APP + 2;
const WM_APP_CHECKSUM_DONE: u32 = WM_APP + 3;

const VK_RETURN: usize = 0x0D;
const VK_ESCAPE: usize = 0x1B;
const VK_CONTROL: i32 = 0x11;
const VK_C: usize = 0x43;

const TIMER_COPIED_RESET: usize = 1;

const IDC_ARROW: usize = 32512;
const IDC_HAND: usize = 32649;

const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;
const LOGPIXELSX: i32 = 88;

const TRANSPARENT: i32 = 1;
const PS_SOLID: i32 = 0;
const FW_NORMAL: i32 = 400;
const FW_MEDIUM: i32 = 500;
const FW_SEMIBOLD: i32 = 600;
const FW_BOLD: i32 = 700;
const CLEARTYPE_QUALITY: u32 = 5;
const DEFAULT_CHARSET: u32 = 1;
const OUT_DEFAULT_PRECIS: u32 = 0;
const CLIP_DEFAULT_PRECIS: u32 = 0;
const DEFAULT_PITCH: u32 = 0;
const SRCCOPY: u32 = 0x00CC_0020;

const DT_LEFT: u32 = 0x0000_0000;
const DT_CENTER: u32 = 0x0000_0001;
const DT_RIGHT: u32 = 0x0000_0002;
const DT_VCENTER: u32 = 0x0000_0004;
const DT_WORDBREAK: u32 = 0x0000_0010;
const DT_SINGLELINE: u32 = 0x0000_0020;
const DT_NOPREFIX: u32 = 0x0000_0800;
const DT_END_ELLIPSIS: u32 = 0x0000_8000;
const DT_EDITCONTROL: u32 = 0x0000_2000;

const TME_LEAVE: u32 = 0x0000_0002;
const DI_NORMAL: u32 = 0x0003;

const GMEM_MOVEABLE: u32 = 0x0002;
const CF_UNICODETEXT: u32 = 13;

const SHGFI_ICON: u32 = 0x0000_0100;
const SHGFI_LARGEICON: u32 = 0x0000_0000;
const SHGFI_TYPENAME: u32 = 0x0000_0400;

const GET_FILE_EX_INFO_STANDARD: i32 = 0;

const FILE_ATTRIBUTE_READONLY: u32 = 0x0000_0001;
const FILE_ATTRIBUTE_HIDDEN: u32 = 0x0000_0002;
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x0000_0004;
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x0000_0010;
const FILE_ATTRIBUTE_ARCHIVE: u32 = 0x0000_0020;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
const FILE_ATTRIBUTE_COMPRESSED: u32 = 0x0000_0800;
const FILE_ATTRIBUTE_ENCRYPTED: u32 = 0x0000_4000;

const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWA_BORDER_COLOR: u32 = 34;
const DWMWA_CAPTION_COLOR: u32 = 35;
const DWMWA_TEXT_COLOR: u32 = 36;
const DWMWCP_ROUND: u32 = 2;

// FerrisShell Dark palette (COLORREF = 0x00BBGGRR)
const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const COL_BG: COLORREF = rgb(0x16, 0x1B, 0x1D);
const COL_CARD: COLORREF = rgb(0x1E, 0x25, 0x28);
const COL_BTN_HOVER: COLORREF = rgb(0x27, 0x31, 0x35);
const COL_BORDER: COLORREF = rgb(0x2C, 0x36, 0x3A);
const COL_ACCENT: COLORREF = rgb(0xE0, 0x5A, 0x2B);
const COL_ACCENT_HOVER: COLORREF = rgb(0xEE, 0x6B, 0x3D);
const COL_ACCENT_PRESS: COLORREF = rgb(0xC9, 0x4E, 0x23);
const COL_ACCENT_TINT: COLORREF = rgb(0x2B, 0x1E, 0x1A);
const COL_TEXT: COLORREF = rgb(0xEA, 0xEF, 0xF1);
const COL_MUTED: COLORREF = rgb(0x90, 0xA0, 0xA8);
const COL_DIM: COLORREF = rgb(0x5F, 0x6E, 0x76);
const COL_BADGE_OFF_BG: COLORREF = rgb(0x18, 0x1E, 0x21);
const COL_SUCCESS: COLORREF = rgb(0x4C, 0xAF, 0x7D);
const COL_SUCCESS_TINT: COLORREF = rgb(0x1A, 0x2B, 0x22);
const COL_ERROR: COLORREF = rgb(0xE0, 0x52, 0x52);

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

    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    fn width(&self) -> i32 {
        self.right - self.left
    }

    fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FILETIME {
    dw_low_date_time: u32,
    dw_high_date_time: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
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
#[derive(Clone, Copy, Default)]
struct WIN32_FILE_ATTRIBUTE_DATA {
    dw_file_attributes: u32,
    ft_creation_time: FILETIME,
    ft_last_access_time: FILETIME,
    ft_last_write_time: FILETIME,
    n_file_size_high: u32,
    n_file_size_low: u32,
}

#[repr(C)]
struct SHFILEINFOW {
    h_icon: HICON,
    i_icon: i32,
    dw_attributes: u32,
    sz_display_name: [u16; 260],
    sz_type_name: [u16; 80],
}

#[repr(C)]
struct WNDCLASSEXW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: HINSTANCE,
    h_icon: HICON,
    h_cursor: HCURSOR,
    h_br_background: HBRUSH,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: HICON,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: u32,
    w_param: WPARAM,
    l_param: LPARAM,
    time: u32,
    pt: POINT,
    l_private: u32,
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
struct CREATESTRUCTW {
    lp_create_params: *mut core::ffi::c_void,
    h_instance: HINSTANCE,
    h_menu: HMENU,
    hwnd_parent: HWND,
    cy: i32,
    cx: i32,
    y: i32,
    x: i32,
    style: i32,
    lpsz_name: *const u16,
    lpsz_class: *const u16,
    dw_ex_style: u32,
}

#[repr(C)]
struct TRACKMOUSEEVENT {
    cb_size: u32,
    dw_flags: u32,
    hwnd_track: HWND,
    dw_hover_time: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
    fn GetFileAttributesExW(
        lp_file_name: *const u16,
        f_info_level_id: i32,
        lp_file_information: *mut WIN32_FILE_ATTRIBUTE_DATA,
    ) -> BOOL;
    fn FileTimeToLocalFileTime(
        lp_file_time: *const FILETIME,
        lp_local_file_time: *mut FILETIME,
    ) -> BOOL;
    fn FileTimeToSystemTime(
        lp_file_time: *const FILETIME,
        lp_system_time: *mut SYSTEMTIME,
    ) -> BOOL;
    fn GlobalAlloc(u_flags: u32, dw_bytes: usize) -> HGLOBAL;
    fn GlobalLock(h_mem: HGLOBAL) -> *mut core::ffi::c_void;
    fn GlobalUnlock(h_mem: HGLOBAL) -> BOOL;
    fn GlobalFree(h_mem: HGLOBAL) -> HGLOBAL;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        hwnd_parent: HWND,
        h_menu: HMENU,
        h_instance: HINSTANCE,
        lp_param: *mut core::ffi::c_void,
    ) -> HWND;
    fn AdjustWindowRectEx(lp_rect: *mut RECT, dw_style: u32, b_menu: BOOL, dw_ex_style: u32) -> BOOL;
    fn DefWindowProcW(hwnd: HWND, msg: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
    fn ShowWindow(hwnd: HWND, n_cmd_show: i32) -> BOOL;
    fn UpdateWindow(hwnd: HWND) -> BOOL;
    fn GetMessageW(lp_msg: *mut MSG, hwnd: HWND, w_min: u32, w_max: u32) -> BOOL;
    fn TranslateMessage(lp_msg: *const MSG) -> BOOL;
    fn DispatchMessageW(lp_msg: *const MSG) -> LRESULT;
    fn PostQuitMessage(n_exit_code: i32);
    fn PostMessageW(hwnd: HWND, msg: u32, w_param: WPARAM, l_param: LPARAM) -> BOOL;
    fn DestroyWindow(hwnd: HWND) -> BOOL;
    fn BeginPaint(hwnd: HWND, lp_paint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hwnd: HWND, lp_paint: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hwnd: HWND, lp_rect: *const RECT, b_erase: BOOL) -> BOOL;
    fn GetClientRect(hwnd: HWND, lp_rect: *mut RECT) -> BOOL;
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
    fn LoadCursorW(h_instance: HINSTANCE, lp_cursor_name: *const u16) -> HCURSOR;
    fn SetCursor(h_cursor: HCURSOR) -> HCURSOR;
    fn TrackMouseEvent(lp_event_track: *mut TRACKMOUSEEVENT) -> BOOL;
    fn GetSystemMetrics(n_index: i32) -> i32;
    fn GetKeyState(n_virt_key: i32) -> i16;
    fn SetTimer(hwnd: HWND, n_id_event: usize, u_elapse: u32, lp_timer_func: *const core::ffi::c_void) -> usize;
    fn KillTimer(hwnd: HWND, u_id_event: usize) -> BOOL;
    fn OpenClipboard(hwnd_new_owner: HWND) -> BOOL;
    fn EmptyClipboard() -> BOOL;
    fn SetClipboardData(u_format: u32, h_mem: HGLOBAL) -> HGLOBAL;
    fn CloseClipboard() -> BOOL;
    fn DrawTextW(hdc: HDC, lpch_text: *const u16, cch_text: i32, lprc: *mut RECT, format: u32) -> i32;
    fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn DrawIconEx(
        hdc: HDC,
        x_left: i32,
        y_top: i32,
        h_icon: HICON,
        cx_width: i32,
        cy_width: i32,
        istep_if_ani_cur: u32,
        hbr_flicker_free_draw: HBRUSH,
        di_flags: u32,
    ) -> BOOL;
    fn DestroyIcon(h_icon: HICON) -> BOOL;
    fn SetWindowLongPtrW(hwnd: HWND, n_index: i32, dw_new_long: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: HWND, n_index: i32) -> isize;
    fn SetProcessDPIAware() -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    fn CreatePen(i_style: i32, c_width: i32, color: COLORREF) -> HPEN;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn CreateFontW(
        c_height: i32,
        c_width: i32,
        c_escapement: i32,
        c_orientation: i32,
        c_weight: i32,
        b_italic: u32,
        b_underline: u32,
        b_strike_out: u32,
        i_char_set: u32,
        i_out_precision: u32,
        i_clip_precision: u32,
        i_quality: u32,
        i_pitch_and_family: u32,
        psz_face_name: *const u16,
    ) -> HFONT;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    fn RoundRect(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32, width: i32, height: i32) -> BOOL;
    fn Ellipse(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    fn MoveToEx(hdc: HDC, x: i32, y: i32, lppt: *mut POINT) -> BOOL;
    fn LineTo(hdc: HDC, x: i32, y: i32) -> BOOL;
    fn GetDeviceCaps(hdc: HDC, index: i32) -> i32;
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    fn BitBlt(
        hdc: HDC,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdc_src: HDC,
        x1: i32,
        y1: i32,
        rop: u32,
    ) -> BOOL;
    fn DeleteDC(hdc: HDC) -> BOOL;
}

#[link(name = "shell32")]
extern "system" {
    fn SHGetFileInfoW(
        psz_path: *const u16,
        dw_file_attributes: u32,
        psfi: *mut SHFILEINFOW,
        cb_file_info: u32,
        u_flags: u32,
    ) -> usize;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dw_attribute: u32,
        pv_attribute: *const core::ffi::c_void,
        cb_attribute: u32,
    ) -> i32;
}

// ---------------------------------------------------------------------------
// Pure helpers (unit tested)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum AppMode {
    Demo,
    Path(PathBuf),
    SelfPath,
}

fn parse_args<I: IntoIterator<Item = String>>(args: I) -> AppMode {
    let mut it = args.into_iter();
    let _exe = it.next();
    match it.next() {
        Some(arg) if arg == "--demo" || arg == "-d" => AppMode::Demo,
        Some(arg) if !arg.trim().is_empty() => AppMode::Path(PathBuf::from(arg)),
        _ => AppMode::SelfPath,
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn wide_slice_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    std::ffi::OsString::from_wide(&buf[..len]).to_string_lossy().into_owned()
}

fn format_with_commas(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{} B", bytes);
    }
    let mut val = bytes as f64;
    let mut idx = 0;
    while val >= 1024.0 && idx < UNITS.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    format!("{:.2} {}", val, UNITS[idx])
}

fn format_systemtime(st: SYSTEMTIME) -> String {
    if st.w_year == 0 {
        return "—".to_string();
    }
    format!(
        "{:04}-{:02}-{:02}  {:02}:{:02}:{:02}",
        st.w_year, st.w_month, st.w_day, st.w_hour, st.w_minute, st.w_second
    )
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct FileAttrs {
    read_only: bool,
    hidden: bool,
    system: bool,
    archive: bool,
    directory: bool,
    reparse_point: bool,
    compressed: bool,
    encrypted: bool,
}

fn parse_attributes(raw: u32) -> FileAttrs {
    FileAttrs {
        read_only: raw & FILE_ATTRIBUTE_READONLY != 0,
        hidden: raw & FILE_ATTRIBUTE_HIDDEN != 0,
        system: raw & FILE_ATTRIBUTE_SYSTEM != 0,
        archive: raw & FILE_ATTRIBUTE_ARCHIVE != 0,
        directory: raw & FILE_ATTRIBUTE_DIRECTORY != 0,
        reparse_point: raw & FILE_ATTRIBUTE_REPARSE_POINT != 0,
        compressed: raw & FILE_ATTRIBUTE_COMPRESSED != 0,
        encrypted: raw & FILE_ATTRIBUTE_ENCRYPTED != 0,
    }
}

fn file_type_label(path: &Path, is_dir: bool, shell_type: Option<&str>) -> String {
    if let Some(st) = shell_type.map(str::trim).filter(|s| !s.is_empty()) {
        if !is_dir {
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                return format!("{} (.{})", st, ext.to_ascii_lowercase());
            }
        }
        return st.to_string();
    }
    if is_dir {
        return "File folder".to_string();
    }
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => format!("{} File (.{})", ext.to_ascii_uppercase(), ext.to_ascii_lowercase()),
        None => "File".to_string(),
    }
}

// IEEE 802.3 CRC32
const CRC32_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut j = 0;
        while j < 8 {
            if c & 1 != 0 {
                c = 0xEDB8_8320 ^ (c >> 1);
            } else {
                c >>= 1;
            }
            j += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};

fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    for &b in data {
        let idx = ((crc ^ b as u32) & 0xFF) as usize;
        crc = CRC32_TABLE[idx] ^ (crc >> 8);
    }
    crc
}

fn crc32_bytes(data: &[u8]) -> u32 {
    !crc32_update(!0u32, data)
}

const FNV1A_64_OFFSET: u64 = 0xCBF2_9CE4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01B3;

fn fnv1a_64_update(mut hash: u64, data: &[u8]) -> u64 {
    for &b in data {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn fnv1a_64_bytes(data: &[u8]) -> u64 {
    fnv1a_64_update(FNV1A_64_OFFSET, data)
}

fn compute_file_checksums(path: &Path) -> io::Result<(u32, u64, u64)> {
    let mut file = File::open(path)?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut crc = !0u32;
    let mut fnv = FNV1A_64_OFFSET;
    let mut total: u64 = 0;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        crc = crc32_update(crc, &buf[..n]);
        fnv = fnv1a_64_update(fnv, &buf[..n]);
        total += n as u64;
    }
    Ok((!crc, fnv, total))
}

#[derive(Debug, Default, Clone)]
struct ScanProgress {
    files: u64,
    folders: u64,
    total_bytes: u64,
    done: bool,
    errors: u64,
}

fn scan_folder_recursive(root: &Path, cancel: &AtomicBool, progress: &Arc<Mutex<ScanProgress>>, mut on_tick: impl FnMut()) {
    let mut stack = vec![root.to_path_buf()];
    let mut files = 0u64;
    let mut folders = 0u64;
    let mut total_bytes = 0u64;
    let mut errors = 0u64;
    let mut since_notify = 0u32;

    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => {
                errors += 1;
                continue;
            }
        };
        for entry_res in entries {
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let entry = match entry_res {
                Ok(e) => e,
                Err(_) => {
                    errors += 1;
                    continue;
                }
            };
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(_) => {
                    errors += 1;
                    continue;
                }
            };
            if meta.is_dir() {
                // Skip symlink/junction reparse points to prevent cycles
                let is_reparse = is_reparse_point(&entry.path());
                folders += 1;
                if !is_reparse {
                    stack.push(entry.path());
                }
            } else {
                files += 1;
                total_bytes = total_bytes.saturating_add(meta.len());
            }
            since_notify += 1;
            if since_notify >= 128 {
                since_notify = 0;
                if let Ok(mut p) = progress.lock() {
                    p.files = files;
                    p.folders = folders;
                    p.total_bytes = total_bytes;
                    p.errors = errors;
                }
                on_tick();
            }
        }
    }

    if let Ok(mut p) = progress.lock() {
        p.files = files;
        p.folders = folders;
        p.total_bytes = total_bytes;
        p.errors = errors;
        p.done = true;
    }
}

fn is_reparse_point(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    fs::symlink_metadata(path)
        .map(|m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
        .unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Application state & Win32 helpers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum ChecksumState {
    Idle,
    Computing,
    Done { crc32: u32, fnv1a: u64 },
    Error(String),
    NotApplicable,
}

struct PropsData {
    name: String,
    type_label: String,
    full_path: String,
    size_bytes: u64,
    is_dir: bool,
    is_demo: bool,
    created: String,
    modified: String,
    accessed: String,
    attrs: FileAttrs,
    icon: HICON,
    scan: Arc<Mutex<ScanProgress>>,
    scan_cancel: Arc<AtomicBool>,
    checksum: Arc<Mutex<ChecksumState>>,
    error_banner: Option<String>,
}

fn filetime_to_string(ft: FILETIME) -> String {
    if ft.dw_low_date_time == 0 && ft.dw_high_date_time == 0 {
        return "—".to_string();
    }
    unsafe {
        let mut local = FILETIME::default();
        let mut st = SYSTEMTIME::default();
        if FileTimeToLocalFileTime(&ft, &mut local) != 0
            && FileTimeToSystemTime(&local, &mut st) != 0
        {
            format_systemtime(st)
        } else {
            "—".to_string()
        }
    }
}

fn get_shell_info(path: &Path) -> (HICON, Option<String>) {
    unsafe {
        let wide = to_wide(&path.to_string_lossy());
        let mut sfi: SHFILEINFOW = zeroed();
        let res = SHGetFileInfoW(
            wide.as_ptr(),
            0,
            &mut sfi,
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON | SHGFI_TYPENAME,
        );
        if res != 0 {
            let ty = wide_slice_to_string(&sfi.sz_type_name);
            let ty_opt = if ty.is_empty() { None } else { Some(ty) };
            (sfi.h_icon, ty_opt)
        } else {
            (null_mut(), None)
        }
    }
}

fn load_demo_data() -> PropsData {
    PropsData {
        name: "ferris-bar.exe".to_string(),
        type_label: "Application (.exe)".to_string(),
        full_path: r"C:\Users\v3nn7\.config\ferris-bar\ferris-bar.exe".to_string(),
        size_bytes: 1_488_896,
        is_dir: false,
        is_demo: true,
        created: "2026-11-18  09:14:22".to_string(),
        modified: "2026-12-19  20:51:04".to_string(),
        accessed: "2026-12-19  21:05:11".to_string(),
        attrs: FileAttrs {
            read_only: false,
            hidden: false,
            system: false,
            archive: true,
            ..Default::default()
        },
        icon: null_mut(),
        scan: Arc::new(Mutex::new(ScanProgress { done: true, ..Default::default() })),
        scan_cancel: Arc::new(AtomicBool::new(false)),
        checksum: Arc::new(Mutex::new(ChecksumState::Idle)),
        error_banner: None,
    }
}

fn load_path_data(path: &Path) -> PropsData {
    let abs = fs::canonicalize(path)
        .map(|p| {
            let s = p.to_string_lossy().into_owned();
            // Strip extended-length prefix for clean display
            if let Some(stripped) = s.strip_prefix(r"\\?\") {
                stripped.to_string()
            } else {
                s
            }
        })
        .unwrap_or_else(|_| path.to_string_lossy().into_owned());

    let display_path = PathBuf::from(&abs);
    let name = display_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| abs.clone());

    let wide = to_wide(&abs);
    let mut info = WIN32_FILE_ATTRIBUTE_DATA::default();
    let ok = unsafe {
        GetFileAttributesExW(wide.as_ptr(), GET_FILE_EX_INFO_STANDARD, &mut info) != 0
    };

    if !ok {
        return PropsData {
            name,
            type_label: "Not found".to_string(),
            full_path: abs,
            size_bytes: 0,
            is_dir: false,
            is_demo: false,
            created: "—".to_string(),
            modified: "—".to_string(),
            accessed: "—".to_string(),
            attrs: FileAttrs::default(),
            icon: null_mut(),
            scan: Arc::new(Mutex::new(ScanProgress { done: true, ..Default::default() })),
            scan_cancel: Arc::new(AtomicBool::new(false)),
            checksum: Arc::new(Mutex::new(ChecksumState::NotApplicable)),
            error_banner: Some("Could not access file or folder attributes.".to_string()),
        };
    }

    let attrs = parse_attributes(info.dw_file_attributes);
    let size_bytes = ((info.n_file_size_high as u64) << 32) | (info.n_file_size_low as u64);
    let (icon, shell_type) = get_shell_info(&display_path);
    let type_label = file_type_label(&display_path, attrs.directory, shell_type.as_deref());

    PropsData {
        name,
        type_label,
        full_path: abs,
        size_bytes,
        is_dir: attrs.directory,
        is_demo: false,
        created: filetime_to_string(info.ft_creation_time),
        modified: filetime_to_string(info.ft_last_write_time),
        accessed: filetime_to_string(info.ft_last_access_time),
        attrs,
        icon,
        scan: Arc::new(Mutex::new(ScanProgress::default())),
        scan_cancel: Arc::new(AtomicBool::new(false)),
        checksum: Arc::new(Mutex::new(if attrs.directory {
            ChecksumState::NotApplicable
        } else {
            ChecksumState::Idle
        })),
        error_banner: None,
    }
}

fn copy_text_to_clipboard(hwnd: HWND, text: &str) -> bool {
    let wide = to_wide(text);
    let byte_len = wide.len() * size_of::<u16>();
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
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        GlobalUnlock(hmem);
        if SetClipboardData(CF_UNICODETEXT, hmem).is_null() {
            GlobalFree(hmem);
            CloseClipboard();
            return false;
        }
        CloseClipboard();
        true
    }
}

// ---------------------------------------------------------------------------
// UI State, Fonts & Layout
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HoverTarget {
    None,
    Copy,
    Checksum,
    Ok,
}

struct Layout {
    rc_copy: RECT,
    rc_checksum: RECT,
    rc_ok: RECT,
}

const LOGICAL_W: i32 = 468;
const LOGICAL_H: i32 = 576;

struct AppState {
    data: PropsData,
    dpi_scale: f32,
    hover: HoverTarget,
    pressed: HoverTarget,
    copied_flash: bool,
    tracking_mouse: bool,
    layout: Layout,
    f_title: HFONT,
    f_subtitle: HFONT,
    f_section: HFONT,
    f_body: HFONT,
    f_body_bold: HFONT,
    f_mono: HFONT,
    f_badge: HFONT,
    f_btn: HFONT,
    cur_arrow: HCURSOR,
    cur_hand: HCURSOR,
}

impl AppState {
    fn new(data: PropsData, dpi_scale: f32) -> Self {
        let px = |pt: i32| -> i32 { -((pt as f32 * dpi_scale).round() as i32) };
        let segoe = to_wide("Segoe UI");
        let consolas = to_wide("Consolas");
        let make_font = |face: &[u16], height: i32, weight: i32| -> HFONT {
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
                    OUT_DEFAULT_PRECIS,
                    CLIP_DEFAULT_PRECIS,
                    CLEARTYPE_QUALITY,
                    DEFAULT_PITCH,
                    face.as_ptr(),
                )
            }
        };

        let s = |v: i32| -> i32 { (v as f32 * dpi_scale).round() as i32 };
        let pad = s(20);
        let cw = s(LOGICAL_W) - pad * 2;
        let rc_copy = RECT::new(pad + cw - s(76), s(109), pad + cw - s(12), s(137));
        let rc_checksum = RECT::new(pad + cw - s(104), s(449), pad + cw - s(12), s(479));
        let rc_ok = RECT::new(pad + cw - s(98), s(520), pad + cw, s(556));

        Self {
            data,
            dpi_scale,
            hover: HoverTarget::None,
            pressed: HoverTarget::None,
            copied_flash: false,
            tracking_mouse: false,
            layout: Layout { rc_copy, rc_checksum, rc_ok },
            f_title: make_font(&segoe, px(16), FW_SEMIBOLD),
            f_subtitle: make_font(&segoe, px(12), FW_NORMAL),
            f_section: make_font(&segoe, px(10), FW_SEMIBOLD),
            f_body: make_font(&segoe, px(12), FW_NORMAL),
            f_body_bold: make_font(&segoe, px(13), FW_SEMIBOLD),
            f_mono: make_font(&consolas, px(11), FW_NORMAL),
            f_badge: make_font(&segoe, px(11), FW_MEDIUM),
            f_btn: make_font(&segoe, px(12), FW_SEMIBOLD),
            cur_arrow: unsafe { LoadCursorW(null_mut(), IDC_ARROW as *const u16) },
            cur_hand: unsafe { LoadCursorW(null_mut(), IDC_HAND as *const u16) },
        }
    }

    fn s(&self, v: i32) -> i32 {
        (v as f32 * self.dpi_scale).round() as i32
    }

    fn hit_test(&self, x: i32, y: i32) -> HoverTarget {
        if self.layout.rc_ok.contains(x, y) {
            HoverTarget::Ok
        } else if self.layout.rc_copy.contains(x, y) {
            HoverTarget::Copy
        } else if self.layout.rc_checksum.contains(x, y) && self.checksum_clickable() {
            HoverTarget::Checksum
        } else {
            HoverTarget::None
        }
    }

    fn checksum_clickable(&self) -> bool {
        if self.data.is_dir || self.data.error_banner.is_some() {
            return false;
        }
        match self.data.checksum.lock().map(|c| c.clone()) {
            Ok(ChecksumState::Idle | ChecksumState::Error(_)) => true,
            _ => false,
        }
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        self.data.scan_cancel.store(true, Ordering::Relaxed);
        unsafe {
            if !self.data.icon.is_null() {
                DestroyIcon(self.data.icon);
            }
            for f in [
                self.f_title,
                self.f_subtitle,
                self.f_section,
                self.f_body,
                self.f_body_bold,
                self.f_mono,
                self.f_badge,
                self.f_btn,
            ] {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Drawing helpers
// ---------------------------------------------------------------------------

unsafe fn fill_round_rect(hdc: HDC, r: RECT, radius: i32, fill: COLORREF, border: COLORREF) {
    let br = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, 1, border);
    let old_br = SelectObject(hdc, br);
    let old_pen = SelectObject(hdc, pen);
    RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
    SelectObject(hdc, old_br);
    SelectObject(hdc, old_pen);
    DeleteObject(br);
    DeleteObject(pen);
}

unsafe fn draw_hline(hdc: HDC, x1: i32, x2: i32, y: i32, color: COLORREF) {
    let pen = CreatePen(PS_SOLID, 1, color);
    let old_pen = SelectObject(hdc, pen);
    MoveToEx(hdc, x1, y, null_mut());
    LineTo(hdc, x2, y);
    SelectObject(hdc, old_pen);
    DeleteObject(pen);
}

unsafe fn draw_text(
    hdc: HDC,
    font: HFONT,
    color: COLORREF,
    text: &str,
    mut rc: RECT,
    flags: u32,
) {
    let old_font = SelectObject(hdc, font);
    SetTextColor(hdc, color);
    let wide = to_wide(text);
    DrawTextW(hdc, wide.as_ptr(), -1, &mut rc, flags | DT_NOPREFIX);
    SelectObject(hdc, old_font);
}

unsafe fn paint(hwnd: HWND, st: &mut AppState) {
    let mut ps = zeroed::<PAINTSTRUCT>();
    let hdc_win = BeginPaint(hwnd, &mut ps);
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    let w = client.width();
    let h = client.height();

    // Offscreen double buffer to prevent flicker
    let hdc = CreateCompatibleDC(hdc_win);
    let bmp = CreateCompatibleBitmap(hdc_win, w, h);
    let old_bmp = SelectObject(hdc, bmp);

    let bg_brush = CreateSolidBrush(COL_BG);
    FillRect(hdc, &client, bg_brush);
    DeleteObject(bg_brush);
    SetBkMode(hdc, TRANSPARENT);

    let dpi_scale = st.dpi_scale;
    let s = |v: i32| (v as f32 * dpi_scale).round() as i32;
    let pad = s(20);
    let cw = w - pad * 2;
    let rad = s(10);

    // --- Header ---
    let icon_box = RECT::new(pad, s(20), pad + s(48), s(68));
    fill_round_rect(hdc, icon_box, s(10), COL_CARD, COL_BORDER);
    if !st.data.icon.is_null() {
        let icon_sz = s(32);
        let ix = icon_box.left + (icon_box.width() - icon_sz) / 2;
        let iy = icon_box.top + (icon_box.height() - icon_sz) / 2;
        DrawIconEx(hdc, ix, iy, st.data.icon, icon_sz, icon_sz, 0, null_mut(), DI_NORMAL);
    } else {
        // Sleek Rust-accent fallback badge for --demo or missing shell icon
        let inner = RECT::new(icon_box.left + s(11), icon_box.top + s(11), icon_box.right - s(11), icon_box.bottom - s(11));
        fill_round_rect(hdc, inner, s(6), COL_ACCENT_TINT, COL_ACCENT);
        draw_text(
            hdc,
            st.f_body_bold,
            COL_ACCENT,
            if st.data.is_dir { "D" } else { "F" },
            inner,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }

    let name_rc = RECT::new(pad + s(62), s(21), pad + cw, s(47));
    draw_text(hdc, st.f_title, COL_TEXT, &st.data.name, name_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    let type_rc = RECT::new(pad + s(62), s(46), pad + cw, s(66));
    let type_col = if st.data.error_banner.is_some() { COL_ERROR } else { COL_MUTED };
    draw_text(hdc, st.f_subtitle, type_col, &st.data.type_label, type_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);

    draw_hline(hdc, pad, pad + cw, s(82), COL_BORDER);

    // --- Card 1: Location ---
    let c1 = RECT::new(pad, s(96), pad + cw, s(166));
    fill_round_rect(hdc, c1, rad, COL_CARD, COL_BORDER);
    draw_text(hdc, st.f_section, COL_DIM, "LOCATION", RECT::new(c1.left + s(14), c1.top + s(10), c1.right - s(90), c1.top + s(26)), DT_LEFT | DT_SINGLELINE);

    let copy_hover = st.hover == HoverTarget::Copy;
    let copy_bg = if st.copied_flash {
        COL_SUCCESS_TINT
    } else if copy_hover {
        COL_BTN_HOVER
    } else {
        COL_BG
    };
    let copy_border = if st.copied_flash {
        COL_SUCCESS
    } else if copy_hover {
        COL_ACCENT
    } else {
        COL_BORDER
    };
    let copy_fg = if st.copied_flash { COL_SUCCESS } else { COL_TEXT };
    st.layout.rc_copy = RECT::new(c1.right - s(76), c1.top + s(11), c1.right - s(12), c1.top + s(37));
    fill_round_rect(hdc, st.layout.rc_copy, s(6), copy_bg, copy_border);
    draw_text(
        hdc,
        st.f_badge,
        copy_fg,
        if st.copied_flash { "Copied" } else { "Copy" },
        st.layout.rc_copy,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    let path_rc = RECT::new(c1.left + s(14), c1.top + s(29), c1.right - s(88), c1.bottom - s(10));
    draw_text(hdc, st.f_body, COL_TEXT, &st.data.full_path, path_rc, DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS);

    // --- Card 2: Size & Contents ---
    let c2 = RECT::new(pad, s(178), pad + cw, s(250));
    fill_round_rect(hdc, c2, rad, COL_CARD, COL_BORDER);
    draw_text(hdc, st.f_section, COL_DIM, if st.data.is_dir { "SIZE & CONTENTS" } else { "SIZE" }, RECT::new(c2.left + s(14), c2.top + s(10), c2.right - s(14), c2.top + s(26)), DT_LEFT | DT_SINGLELINE);

    if st.data.is_dir {
        let snap = st.data.scan.lock().map(|p| p.clone()).unwrap_or_default();
        let size_line = if snap.done {
            format!("{}  ({} bytes)", human_bytes(snap.total_bytes), format_with_commas(snap.total_bytes))
        } else {
            format!("{}  (scanning...)", human_bytes(snap.total_bytes))
        };
        draw_text(hdc, st.f_body_bold, COL_TEXT, &size_line, RECT::new(c2.left + s(14), c2.top + s(27), c2.right - s(14), c2.top + s(48)), DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);

        let contents_line = if snap.done {
            format!(
                "{} files, {} folders{}",
                format_with_commas(snap.files),
                format_with_commas(snap.folders),
                if snap.errors > 0 {
                    format!(" ({} skipped)", snap.errors)
                } else {
                    String::new()
                }
            )
        } else {
            format!(
                "{} files, {} folders scanned...",
                format_with_commas(snap.files),
                format_with_commas(snap.folders)
            )
        };
        draw_text(hdc, st.f_body, COL_MUTED, &contents_line, RECT::new(c2.left + s(14), c2.top + s(47), c2.right - s(14), c2.bottom - s(8)), DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
    } else if let Some(ref err) = st.data.error_banner {
        draw_text(hdc, st.f_body, COL_ERROR, err, RECT::new(c2.left + s(14), c2.top + s(32), c2.right - s(14), c2.bottom - s(10)), DT_LEFT | DT_WORDBREAK);
    } else {
        let human = human_bytes(st.data.size_bytes);
        let exact = format!("{} bytes", format_with_commas(st.data.size_bytes));
        draw_text(hdc, st.f_body_bold, COL_TEXT, &human, RECT::new(c2.left + s(14), c2.top + s(29), c2.right - s(14), c2.top + s(50)), DT_LEFT | DT_SINGLELINE);
        draw_text(hdc, st.f_mono, COL_MUTED, &exact, RECT::new(c2.left + s(14), c2.top + s(48), c2.right - s(14), c2.bottom - s(8)), DT_LEFT | DT_SINGLELINE);
    }

    // --- Card 3: Timestamps ---
    let c3 = RECT::new(pad, s(262), pad + cw, s(350));
    fill_round_rect(hdc, c3, rad, COL_CARD, COL_BORDER);
    draw_text(hdc, st.f_section, COL_DIM, "TIMESTAMPS", RECT::new(c3.left + s(14), c3.top + s(9), c3.right - s(14), c3.top + s(24)), DT_LEFT | DT_SINGLELINE);

    let rows = [
        ("Created", st.data.created.as_str()),
        ("Modified", st.data.modified.as_str()),
        ("Accessed", st.data.accessed.as_str()),
    ];
    for (i, (label, val)) in rows.iter().enumerate() {
        let y = c3.top + s(28) + (i as i32) * s(19);
        draw_text(hdc, st.f_body, COL_MUTED, label, RECT::new(c3.left + s(14), y, c3.left + s(104), y + s(18)), DT_LEFT | DT_SINGLELINE);
        draw_text(hdc, st.f_mono, COL_TEXT, val, RECT::new(c3.left + s(108), y + s(1), c3.right - s(14), y + s(19)), DT_LEFT | DT_SINGLELINE);
    }

    // --- Card 4: Attributes ---
    let c4 = RECT::new(pad, s(362), pad + cw, s(426));
    fill_round_rect(hdc, c4, rad, COL_CARD, COL_BORDER);
    draw_text(hdc, st.f_section, COL_DIM, "ATTRIBUTES", RECT::new(c4.left + s(14), c4.top + s(9), c4.right - s(14), c4.top + s(24)), DT_LEFT | DT_SINGLELINE);

    let badges = [
        ("ReadOnly", st.data.attrs.read_only),
        ("Hidden", st.data.attrs.hidden),
        ("System", st.data.attrs.system),
        ("Archive", st.data.attrs.archive),
    ];
    let gap = s(8);
    let inner_w = c4.width() - s(28);
    let bw = (inner_w - gap * 3) / 4;
    for (i, (label, active)) in badges.iter().enumerate() {
        let bx = c4.left + s(14) + (i as i32) * (bw + gap);
        let brc = RECT::new(bx, c4.top + s(28), bx + bw, c4.top + s(53));
        let (bfill, bborder, btext, dot_col) = if *active {
            (COL_ACCENT_TINT, COL_ACCENT, COL_TEXT, COL_ACCENT)
        } else {
            (COL_BADGE_OFF_BG, COL_BORDER, COL_DIM, COL_DIM)
        };
        fill_round_rect(hdc, brc, s(6), bfill, bborder);
        let dot_r = s(3);
        let dx = brc.left + s(10);
        let dy = (brc.top + brc.bottom) / 2;
        let dot_br = CreateSolidBrush(dot_col);
        let dot_pen = CreatePen(PS_SOLID, 1, dot_col);
        let ob = SelectObject(hdc, dot_br);
        let op = SelectObject(hdc, dot_pen);
        Ellipse(hdc, dx - dot_r, dy - dot_r, dx + dot_r, dy + dot_r);
        SelectObject(hdc, ob);
        SelectObject(hdc, op);
        DeleteObject(dot_br);
        DeleteObject(dot_pen);

        draw_text(hdc, st.f_badge, btext, label, RECT::new(brc.left + s(16), brc.top, brc.right - s(4), brc.bottom), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    }

    // --- Card 5: Checksum (CRC32 + FNV-1a) ---
    let c5 = RECT::new(pad, s(438), pad + cw, s(508));
    fill_round_rect(hdc, c5, rad, COL_CARD, COL_BORDER);
    draw_text(hdc, st.f_section, COL_DIM, "CHECKSUM  (CRC32 + FNV-1a)", RECT::new(c5.left + s(14), c5.top + s(9), c5.right - s(120), c5.top + s(24)), DT_LEFT | DT_SINGLELINE);

    let chk_state = st.data.checksum.lock().map(|c| c.clone()).unwrap_or(ChecksumState::Idle);
    st.layout.rc_checksum = RECT::new(c5.right - s(108), c5.top + s(12), c5.right - s(12), c5.top + s(40));

    let (btn_label, btn_enabled) = match &chk_state {
        ChecksumState::Idle => ("Compute", true),
        ChecksumState::Computing => ("Hashing...", false),
        ChecksumState::Done { .. } => ("Done", false),
        ChecksumState::Error(_) => ("Retry", true),
        ChecksumState::NotApplicable => ("N/A", false),
    };
    let chk_hover = st.hover == HoverTarget::Checksum && btn_enabled;
    let chk_bg = match &chk_state {
        ChecksumState::Done { .. } => COL_SUCCESS_TINT,
        _ if chk_hover => COL_BTN_HOVER,
        _ if btn_enabled => COL_BG,
        _ => COL_BADGE_OFF_BG,
    };
    let chk_border = match &chk_state {
        ChecksumState::Done { .. } => COL_SUCCESS,
        _ if chk_hover => COL_ACCENT,
        _ => COL_BORDER,
    };
    let chk_fg = match &chk_state {
        ChecksumState::Done { .. } => COL_SUCCESS,
        _ if btn_enabled => COL_TEXT,
        _ => COL_DIM,
    };
    fill_round_rect(hdc, st.layout.rc_checksum, s(6), chk_bg, chk_border);
    draw_text(hdc, st.f_badge, chk_fg, btn_label, st.layout.rc_checksum, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

    match chk_state {
        ChecksumState::Idle => {
            draw_text(hdc, st.f_body, COL_MUTED, "Click Compute to verify file integrity.", RECT::new(c5.left + s(14), c5.top + s(32), c5.right - s(118), c5.bottom - s(10)), DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        }
        ChecksumState::Computing => {
            draw_text(hdc, st.f_body, COL_ACCENT, "Computing CRC32 and FNV-1a...", RECT::new(c5.left + s(14), c5.top + s(32), c5.right - s(118), c5.bottom - s(10)), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        }
        ChecksumState::Done { crc32, fnv1a } => {
            let line1 = format!("CRC32   {:08X}", crc32);
            let line2 = format!("FNV-1a  {:016X}", fnv1a);
            draw_text(hdc, st.f_mono, COL_TEXT, &line1, RECT::new(c5.left + s(14), c5.top + s(27), c5.right - s(118), c5.top + s(45)), DT_LEFT | DT_SINGLELINE);
            draw_text(hdc, st.f_mono, COL_TEXT, &line2, RECT::new(c5.left + s(14), c5.top + s(45), c5.right - s(118), c5.bottom - s(6)), DT_LEFT | DT_SINGLELINE);
        }
        ChecksumState::Error(ref msg) => {
            draw_text(hdc, st.f_body, COL_ERROR, msg, RECT::new(c5.left + s(14), c5.top + s(32), c5.right - s(118), c5.bottom - s(10)), DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        }
        ChecksumState::NotApplicable => {
            draw_text(hdc, st.f_body, COL_DIM, "Checksums apply to files only.", RECT::new(c5.left + s(14), c5.top + s(32), c5.right - s(118), c5.bottom - s(10)), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        }
    }

    // --- Footer ---
    let hint_rc = RECT::new(pad, s(522), pad + s(220), s(556));
    draw_text(
        hdc,
        st.f_subtitle,
        COL_DIM,
        if st.data.is_demo { "Demo preview  ·  Esc / Enter to close" } else { "Esc / Enter to close" },
        hint_rc,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    st.layout.rc_ok = RECT::new(pad + cw - s(96), s(522), pad + cw, s(556));
    let ok_bg = if st.pressed == HoverTarget::Ok {
        COL_ACCENT_PRESS
    } else if st.hover == HoverTarget::Ok {
        COL_ACCENT_HOVER
    } else {
        COL_ACCENT
    };
    fill_round_rect(hdc, st.layout.rc_ok, s(8), ok_bg, ok_bg);
    draw_text(hdc, st.f_btn, rgb(0xFF, 0xFF, 0xFF), "OK", st.layout.rc_ok, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

    BitBlt(hdc_win, 0, 0, w, h, hdc, 0, 0, SRCCOPY);
    SelectObject(hdc, old_bmp);
    DeleteObject(bmp);
    DeleteDC(hdc);
    EndPaint(hwnd, &ps);
}

fn spawn_checksum_thread(hwnd: HWND, st: &mut AppState) {
    if let Ok(mut c) = st.data.checksum.lock() {
        *c = ChecksumState::Computing;
    }
    let hwnd_val = hwnd as usize;
    let state = Arc::clone(&st.data.checksum);
    let path = PathBuf::from(&st.data.full_path);
    let is_demo = st.data.is_demo;

    thread::spawn(move || {
        let next = if is_demo {
            let sample = b"ferris-bar-demo-payload";
            ChecksumState::Done {
                crc32: crc32_bytes(sample),
                fnv1a: fnv1a_64_bytes(sample),
            }
        } else {
            match compute_file_checksums(&path) {
                Ok((crc32, fnv1a, _)) => ChecksumState::Done { crc32, fnv1a },
                Err(e) => ChecksumState::Error(format!("Read error: {}", e)),
            }
        };
        if let Ok(mut c) = state.lock() {
            *c = next;
        }
        unsafe {
            PostMessageW(hwnd_val as HWND, WM_APP_CHECKSUM_DONE, 0, 0);
        }
    });
}

fn spawn_folder_scan(hwnd: HWND, st: &AppState) {
    if !st.data.is_dir {
        return;
    }
    let hwnd_val = hwnd as usize;
    let path = PathBuf::from(&st.data.full_path);
    let cancel = Arc::clone(&st.data.scan_cancel);
    let progress = Arc::clone(&st.data.scan);

    thread::spawn(move || {
        scan_folder_recursive(&path, &cancel, &progress, || unsafe {
            PostMessageW(hwnd_val as HWND, WM_APP_SCAN_UPDATE, 0, 0);
        });
        unsafe {
            PostMessageW(hwnd_val as HWND, WM_APP_SCAN_DONE, 0, 0);
        }
    });
}

fn apply_dwm_dark_theme(hwnd: HWND) {
    unsafe {
        let dark: BOOL = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const _ as *const _,
            size_of::<BOOL>() as u32,
        );
        let corner: u32 = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            size_of::<u32>() as u32,
        );
        let caption_col: COLORREF = COL_BG;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            &caption_col as *const _ as *const _,
            size_of::<COLORREF>() as u32,
        );
        let border_col: COLORREF = COL_BORDER;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_col as *const _ as *const _,
            size_of::<COLORREF>() as u32,
        );
        let text_col: COLORREF = COL_TEXT;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR,
            &text_col as *const _ as *const _,
            size_of::<COLORREF>() as u32,
        );
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = l_param as *const CREATESTRUCTW;
        if !cs.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*cs).lp_create_params as isize);
        }
        return DefWindowProcW(hwnd, msg, w_param, l_param);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, w_param, l_param);
    }
    let st = &mut *ptr;

    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint(hwnd, st);
            0
        }
        WM_MOUSEMOVE => {
            if !st.tracking_mouse {
                let mut tme = TRACKMOUSEEVENT {
                    cb_size: size_of::<TRACKMOUSEEVENT>() as u32,
                    dw_flags: TME_LEAVE,
                    hwnd_track: hwnd,
                    dw_hover_time: 0,
                };
                TrackMouseEvent(&mut tme);
                st.tracking_mouse = true;
            }
            let x = (l_param & 0xFFFF) as i16 as i32;
            let y = ((l_param >> 16) & 0xFFFF) as i16 as i32;
            let next = st.hit_test(x, y);
            SetCursor(if next == HoverTarget::None { st.cur_arrow } else { st.cur_hand });
            if next != st.hover {
                st.hover = next;
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_MOUSELEAVE => {
            st.tracking_mouse = false;
            if st.hover != HoverTarget::None || st.pressed != HoverTarget::None {
                st.hover = HoverTarget::None;
                st.pressed = HoverTarget::None;
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (l_param & 0xFFFF) as i16 as i32;
            let y = ((l_param >> 16) & 0xFFFF) as i16 as i32;
            st.pressed = st.hit_test(x, y);
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_LBUTTONUP => {
            let x = (l_param & 0xFFFF) as i16 as i32;
            let y = ((l_param >> 16) & 0xFFFF) as i16 as i32;
            let target = st.hit_test(x, y);
            let clicked = if target == st.pressed { target } else { HoverTarget::None };
            st.pressed = HoverTarget::None;

            match clicked {
                HoverTarget::Ok => {
                    DestroyWindow(hwnd);
                }
                HoverTarget::Copy => {
                    if copy_text_to_clipboard(hwnd, &st.data.full_path) {
                        st.copied_flash = true;
                        KillTimer(hwnd, TIMER_COPIED_RESET);
                        SetTimer(hwnd, TIMER_COPIED_RESET, 1800, null());
                    }
                    InvalidateRect(hwnd, null(), 0);
                }
                HoverTarget::Checksum => {
                    spawn_checksum_thread(hwnd, st);
                    InvalidateRect(hwnd, null(), 0);
                }
                HoverTarget::None => {
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_TIMER => {
            if w_param == TIMER_COPIED_RESET {
                KillTimer(hwnd, TIMER_COPIED_RESET);
                st.copied_flash = false;
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_KEYDOWN => {
            if w_param == VK_ESCAPE || w_param == VK_RETURN {
                DestroyWindow(hwnd);
                return 0;
            }
            if w_param == VK_C && (GetKeyState(VK_CONTROL) as u16 & 0x8000) != 0 {
                if copy_text_to_clipboard(hwnd, &st.data.full_path) {
                    st.copied_flash = true;
                    KillTimer(hwnd, TIMER_COPIED_RESET);
                    SetTimer(hwnd, TIMER_COPIED_RESET, 1800, null());
                    InvalidateRect(hwnd, null(), 0);
                }
                return 0;
            }
            0
        }
        WM_APP_SCAN_UPDATE | WM_APP_SCAN_DONE | WM_APP_CHECKSUM_DONE => {
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
        _ => DefWindowProcW(hwnd, msg, w_param, l_param),
    }
}

fn main() {
    let mode = parse_args(std::env::args());
    let data = match mode {
        AppMode::Demo => load_demo_data(),
        AppMode::Path(p) => load_path_data(&p),
        AppMode::SelfPath => {
            let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
            load_path_data(&exe)
        }
    };

    unsafe {
        SetProcessDPIAware();
        let hdc = GetDC(null_mut());
        let dpi = if !hdc.is_null() {
            let d = GetDeviceCaps(hdc, LOGPIXELSX);
            ReleaseDC(null_mut(), hdc);
            d
        } else {
            96
        };
        let dpi_scale = (dpi as f32 / 96.0).max(1.0);

        let h_inst = GetModuleHandleW(null());
        let class_name = to_wide("FerrisPropsDialog");
        let wc = WNDCLASSEXW {
            cb_size: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfn_wnd_proc: Some(wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: h_inst,
            h_icon: null_mut(),
            h_cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
            h_br_background: null_mut(),
            lpsz_menu_name: null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: null_mut(),
        };
        RegisterClassExW(&wc);

        let title = if data.is_demo {
            format!("{} — Properties (Demo)", data.name)
        } else {
            format!("{} — Properties", data.name)
        };
        let wide_title = to_wide(&title);

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE;
        let ex_style = WS_EX_DLGMODALFRAME;
        let mut wr = RECT::new(
            0,
            0,
            (LOGICAL_W as f32 * dpi_scale).round() as i32,
            (LOGICAL_H as f32 * dpi_scale).round() as i32,
        );
        AdjustWindowRectEx(&mut wr, style, 0, ex_style);
        let win_w = wr.width();
        let win_h = wr.height();
        let sx = GetSystemMetrics(SM_CXSCREEN);
        let sy = GetSystemMetrics(SM_CYSCREEN);
        let x = ((sx - win_w) / 2).max(0);
        let y = ((sy - win_h) / 2).max(0);

        let state = Box::new(AppState::new(data, dpi_scale));
        let state_ptr = Box::into_raw(state);

        let hwnd = CreateWindowExW(
            ex_style,
            class_name.as_ptr(),
            wide_title.as_ptr(),
            style,
            x,
            y,
            win_w,
            win_h,
            null_mut(),
            null_mut(),
            h_inst,
            state_ptr as *mut _,
        );
        if hwnd.is_null() {
            drop(Box::from_raw(state_ptr));
            return;
        }

        apply_dwm_dark_theme(hwnd);
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        spawn_folder_scan(hwnd, &*state_ptr);

        let mut msg = zeroed::<MSG>();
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
    fn test_format_with_commas() {
        assert_eq!(format_with_commas(0), "0");
        assert_eq!(format_with_commas(999), "999");
        assert_eq!(format_with_commas(1_000), "1,000");
        assert_eq!(format_with_commas(1_234_567), "1,234,567");
        assert_eq!(format_with_commas(1_000_000_000), "1,000,000,000");
    }

    #[test]
    fn test_human_bytes() {
        assert_eq!(human_bytes(0), "0 B");
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(1024), "1.00 KB");
        assert_eq!(human_bytes(1536), "1.50 KB");
        assert_eq!(human_bytes(1024 * 1024), "1.00 MB");
        assert_eq!(human_bytes(3 * 1024 * 1024 * 1024), "3.00 GB");
    }

    #[test]
    fn test_crc32_known_vector() {
        // Standard IEEE 802.3 CRC32 of "123456789" is 0xCBF43926
        assert_eq!(crc32_bytes(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32_bytes(b""), 0x0000_0000);
    }

    #[test]
    fn test_fnv1a_64_known_vectors() {
        assert_eq!(fnv1a_64_bytes(b""), 0xCBF2_9CE4_8422_2325);
        assert_eq!(fnv1a_64_bytes(b"a"), 0xAF63_DC4C_8601_EC8C);
        assert_eq!(fnv1a_64_bytes(b"foobar"), 0x8594_4171_F739_67E8);
    }

    #[test]
    fn test_parse_attributes() {
        let a = parse_attributes(FILE_ATTRIBUTE_READONLY | FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_ARCHIVE);
        assert!(a.read_only);
        assert!(a.hidden);
        assert!(!a.system);
        assert!(a.archive);
        assert!(!a.directory);
    }

    #[test]
    fn test_parse_args() {
        assert_eq!(parse_args(vec!["ferris-props.exe".into()]), AppMode::SelfPath);
        assert_eq!(parse_args(vec!["ferris-props.exe".into(), "--demo".into()]), AppMode::Demo);
        assert_eq!(parse_args(vec!["ferris-props.exe".into(), "-d".into()]), AppMode::Demo);
        assert_eq!(
            parse_args(vec!["ferris-props.exe".into(), r"C:\Windows".into()]),
            AppMode::Path(PathBuf::from(r"C:\Windows"))
        );
    }

    #[test]
    fn test_file_type_label() {
        assert_eq!(
            file_type_label(Path::new("a.exe"), false, Some("Application")),
            "Application (.exe)"
        );
        assert_eq!(
            file_type_label(Path::new("folder"), true, Some("File folder")),
            "File folder"
        );
        assert_eq!(
            file_type_label(Path::new("notes.rs"), false, None),
            "RS File (.rs)"
        );
        assert_eq!(file_type_label(Path::new("LICENSE"), false, None), "File");
    }

    #[test]
    fn test_format_systemtime() {
        let st = SYSTEMTIME {
            w_year: 2026,
            w_month: 12,
            w_day_of_week: 6,
            w_day: 19,
            w_hour: 9,
            w_minute: 5,
            w_second: 3,
            w_milliseconds: 0,
        };
        assert_eq!(format_systemtime(st), "2026-12-19  09:05:03");
        assert_eq!(format_systemtime(SYSTEMTIME::default()), "—");
    }
}
