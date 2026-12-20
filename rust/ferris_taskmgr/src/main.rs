#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(non_snake_case, non_camel_case_types, dead_code)]

mod tm_groups;
mod tm_icons;

use std::collections::HashSet;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

// ---------------------------------------------------------------------------
// Win11 Fluent 2 Neutral Dark Palette (COLORREF = 0x00BBGGRR)
// ---------------------------------------------------------------------------
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const fn lerp_rgb(bg: u32, fg: u32, alpha: u32) -> u32 {
    let br = bg & 0xFF;
    let bgc = (bg >> 8) & 0xFF;
    let bb = (bg >> 16) & 0xFF;
    let fr = fg & 0xFF;
    let fgc = (fg >> 8) & 0xFF;
    let fb = (fg >> 16) & 0xFF;
    let r = (br * (255 - alpha) + fr * alpha) / 255;
    let g = (bgc * (255 - alpha) + fgc * alpha) / 255;
    let b = (bb * (255 - alpha) + fb * alpha) / 255;
    r | (g << 8) | (b << 16)
}

const C_BG: u32 = rgb(0x19, 0x19, 0x19);
const C_SIDEBAR: u32 = rgb(0x20, 0x20, 0x20);
const C_CARD: u32 = rgb(0x27, 0x27, 0x27);
const C_CARD_ALT: u32 = rgb(0x23, 0x23, 0x23);
const C_CARD_HEADER: u32 = rgb(0x27, 0x27, 0x27);
const C_PLOT_BG: u32 = rgb(0x14, 0x14, 0x14);
const C_BORDER: u32 = rgb(0x33, 0x33, 0x33);
const C_BORDER_LIGHT: u32 = rgb(0x45, 0x45, 0x45);
const C_HAIRLINE: u32 = rgb(0x33, 0x33, 0x33);
const C_HOVER: u32 = rgb(0x2F, 0x2F, 0x2F);
const C_NAV_ACTIVE: u32 = rgb(0x2E, 0x2E, 0x2E);
const C_ACCENT: u32 = rgb(0xE0, 0x5A, 0x2B);
const C_ACCENT_HOVER: u32 = rgb(0xF0, 0x6B, 0x3C);
const C_ACCENT_SOFT: u32 = lerp_rgb(C_PLOT_BG, C_ACCENT, 58);
const C_ROW_SELECTED: u32 = lerp_rgb(C_CARD, C_ACCENT, 34);
const C_ROW_SELECTED_BORDER: u32 = lerp_rgb(C_BORDER, C_ACCENT, 80);
const C_ACCENT_WARM: u32 = rgb(0xE8, 0x9B, 0x4A);
const C_ACCENT_WARM_SOFT: u32 = lerp_rgb(C_PLOT_BG, C_ACCENT_WARM, 56);
const C_DANGER: u32 = rgb(0xC9, 0x3B, 0x2B);
const C_DANGER_HOVER: u32 = rgb(0xE0, 0x4B, 0x3A);
const C_TEXT: u32 = rgb(0xF3, 0xF3, 0xF3);
const C_TEXT_SEC: u32 = rgb(0xB0, 0xB0, 0xB0);
const C_TEXT_MUTED: u32 = rgb(0x78, 0x78, 0x78);
const C_BADGE_HKCU: u32 = rgb(0x20, 0x33, 0x3F);
const C_BADGE_HKCU_FG: u32 = rgb(0x70, 0xC6, 0xEB);
const C_BADGE_HKLM: u32 = rgb(0x3A, 0x29, 0x1F);
const C_BADGE_HKLM_FG: u32 = rgb(0xF2, 0x94, 0x5E);
const C_GRID: u32 = rgb(0x24, 0x24, 0x24);
const C_GRID_MAJOR: u32 = rgb(0x33, 0x33, 0x33);
const C_SCROLL_TRACK: u32 = rgb(0x1E, 0x1E, 0x1E);
const C_SCROLL_THUMB: u32 = rgb(0x4A, 0x4A, 0x4A);
const C_SCROLL_THUMB_HOVER: u32 = rgb(0x64, 0x64, 0x64);
const C_WHITE: u32 = rgb(0xFF, 0xFF, 0xFF);
const C_OK: u32 = rgb(0x57, 0xC0, 0x84);

// ---------------------------------------------------------------------------
// Win32 Types & Constants
// ---------------------------------------------------------------------------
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
type HANDLE = *mut c_void;
type HKEY = *mut c_void;
type LRESULT = isize;
type WPARAM = usize;
type LPARAM = isize;
type BOOL = i32;
type DWORD = u32;
type WNDPROC = Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>;

const INVALID_HANDLE_VALUE: HANDLE = (-1isize) as HANDLE;
const MAX_PATH: usize = 260;

const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;

const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const WS_CLIPCHILDREN: u32 = 0x0200_0000;
const WS_CLIPSIBLINGS: u32 = 0x0400_0000;
const CW_USEDEFAULT: i32 = -2147483648i32;
const SW_SHOW: i32 = 5;

const WM_CREATE: u32 = 0x0001;
const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_GETMINMAXINFO: u32 = 0x0024;
const WM_KEYDOWN: u32 = 0x0100;
const WM_CHAR: u32 = 0x0102;
const WM_TIMER: u32 = 0x0113;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_DPICHANGED: u32 = 0x02E0;
const WM_SETICON: u32 = 0x0080;
const ICON_SMALL: usize = 0;
const ICON_BIG: usize = 1;
const WM_SETFOCUS: u32 = 0x0007;
const WM_KILLFOCUS: u32 = 0x0008;

const VK_BACK: usize = 0x08;
const VK_ESCAPE: usize = 0x1B;
const VK_PRIOR: usize = 0x21;
const VK_NEXT: usize = 0x22;
const VK_END: usize = 0x23;
const VK_HOME: usize = 0x24;
const VK_UP: usize = 0x26;
const VK_DOWN: usize = 0x28;
const VK_RETURN: usize = 0x0D;
const VK_CONTROL: i32 = 0x11;

const TME_LEAVE: u32 = 0x0000_0002;

const IDC_ARROW: *const u16 = 32512 as *const u16;
const IDC_IBEAM: *const u16 = 32513 as *const u16;
const IDC_HAND: *const u16 = 32649 as *const u16;

const TRANSPARENT: i32 = 1;
const SRCCOPY: u32 = 0x00CC_0020;
const PS_SOLID: i32 = 0;
const PS_NULL: i32 = 5;
const PS_GEOMETRIC: u32 = 0x0001_0000;
const PS_ENDCAP_ROUND: u32 = 0x0000_0000;
const PS_JOIN_ROUND: u32 = 0x0000_0000;
const BS_SOLID: u32 = 0;
const NULL_BRUSH: i32 = 5;

const DT_LEFT: u32 = 0x0000_0000;
const DT_CENTER: u32 = 0x0000_0001;
const DT_RIGHT: u32 = 0x0000_0002;
const DT_VCENTER: u32 = 0x0000_0004;
const DT_SINGLELINE: u32 = 0x0000_0020;
const DT_NOPREFIX: u32 = 0x0000_0800;
const DT_END_ELLIPSIS: u32 = 0x0000_8000;

const FW_NORMAL: i32 = 400;
const FW_MEDIUM: i32 = 500;
const FW_SEMIBOLD: i32 = 600;
const FW_BOLD: i32 = 700;
const CLEARTYPE_QUALITY: u32 = 5;
const DEFAULT_CHARSET: u32 = 1;
const OUT_DEFAULT_PRECIS: u32 = 0;
const CLIP_DEFAULT_PRECIS: u32 = 0;
const DEFAULT_PITCH: u32 = 0;

const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWA_BORDER_COLOR: u32 = 34;
const DWMWA_CAPTION_COLOR: u32 = 35;
const DWMWA_TEXT_COLOR: u32 = 36;
const DWMWCP_ROUND: i32 = 2;

const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const PROCESS_VM_READ: u32 = 0x0010;
const PROCESS_TERMINATE: u32 = 0x0001;

const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;

const HKEY_CURRENT_USER: HKEY = 0x8000_0001usize as HKEY;
const HKEY_LOCAL_MACHINE: HKEY = 0x8000_0002usize as HKEY;
const KEY_READ: u32 = 0x0002_0019;
const ERROR_SUCCESS: i32 = 0;
const ERROR_NO_MORE_ITEMS: i32 = 259;
const REG_SZ: u32 = 1;
const REG_EXPAND_SZ: u32 = 2;

const TIMER_REFRESH: usize = 1;
const REFRESH_INTERVAL_MS: u32 = 1000;
const HISTORY_LEN: usize = 60;

#[repr(C)]
#[derive(Clone, Copy)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl RECT {
    const fn new(l: i32, t: i32, r: i32, b: i32) -> Self {
        Self {
            left: l,
            top: t,
            right: r,
            bottom: b,
        }
    }
    const fn w(&self) -> i32 {
        self.right - self.left
    }
    const fn h(&self) -> i32 {
        self.bottom - self.top
    }
    const fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

#[repr(C)]
struct SIZE {
    cx: i32,
    cy: i32,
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
struct WNDCLASSEXW {
    cb_size: u32,
    style: u32,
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
struct MSG {
    hwnd: HWND,
    message: u32,
    w_param: WPARAM,
    l_param: LPARAM,
    time: u32,
    pt: POINT,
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
    cb_size: u32,
    dw_flags: u32,
    hwnd_track: HWND,
    dw_hover_time: u32,
}

#[repr(C)]
struct PROCESSENTRY32W {
    dw_size: u32,
    cnt_usage: u32,
    th32_process_id: u32,
    th32_default_heap_id: usize,
    th32_module_id: u32,
    cnt_threads: u32,
    th32_parent_process_id: u32,
    pc_pri_class_base: i32,
    dw_flags: u32,
    sz_exe_file: [u16; MAX_PATH],
}

#[repr(C)]
struct PROCESS_MEMORY_COUNTERS {
    cb: u32,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FILETIME {
    dw_low_date_time: u32,
    dw_high_date_time: u32,
}

impl FILETIME {
    fn to_u64(self) -> u64 {
        ((self.dw_high_date_time as u64) << 32) | (self.dw_low_date_time as u64)
    }
}

#[repr(C)]
struct MEMORYSTATUSEX {
    dw_length: u32,
    dw_memory_load: u32,
    ull_total_phys: u64,
    ull_avail_phys: u64,
    ull_total_page_file: u64,
    ull_avail_page_file: u64,
    ull_total_virtual: u64,
    ull_avail_virtual: u64,
    ull_avail_extended_virtual: u64,
}

#[repr(C)]
struct SYSTEM_INFO {
    dw_oem_id: u32,
    dw_page_size: u32,
    lp_minimum_application_address: *mut c_void,
    lp_maximum_application_address: *mut c_void,
    dw_active_processor_mask: usize,
    dw_number_of_processors: u32,
    dw_processor_type: u32,
    dw_allocation_granularity: u32,
    w_processor_level: u16,
    w_processor_revision: u16,
}

// ---------------------------------------------------------------------------
// Win32 Imports
// ---------------------------------------------------------------------------
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> HANDLE;
    fn Process32FirstW(snapshot: HANDLE, entry: *mut PROCESSENTRY32W) -> BOOL;
    fn Process32NextW(snapshot: HANDLE, entry: *mut PROCESSENTRY32W) -> BOOL;
    fn OpenProcess(access: u32, inherit: BOOL, pid: u32) -> HANDLE;
    fn TerminateProcess(process: HANDLE, exit_code: u32) -> BOOL;
    fn CloseHandle(handle: HANDLE) -> BOOL;
    fn GetSystemTimes(idle: *mut FILETIME, kernel: *mut FILETIME, user: *mut FILETIME) -> BOOL;
    fn GlobalMemoryStatusEx(buffer: *mut MEMORYSTATUSEX) -> BOOL;
    fn GetTickCount64() -> u64;
    fn GetSystemInfo(info: *mut SYSTEM_INFO);
    fn GetLogicalDrives() -> u32;
    fn GetDriveTypeW(root: *const u16) -> u32;
    fn GetDiskFreeSpaceExW(
        dir: *const u16,
        free_avail: *mut u64,
        total: *mut u64,
        total_free: *mut u64,
    ) -> BOOL;
    fn GetVolumeInformationW(
        root: *const u16,
        vol_name: *mut u16,
        vol_size: u32,
        serial: *mut u32,
        max_comp: *mut u32,
        flags: *mut u32,
        fs_name: *mut u16,
        fs_size: u32,
    ) -> BOOL;
    fn GetLastError() -> DWORD;
    fn GetProcessHandleCount(process: HANDLE, count: *mut u32) -> BOOL;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: HWND,
        op: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> isize;
}

#[link(name = "psapi")]
extern "system" {
    fn GetProcessMemoryInfo(
        process: HANDLE,
        counters: *mut PROCESS_MEMORY_COUNTERS,
        cb: u32,
    ) -> BOOL;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(
        hkey: HKEY,
        subkey: *const u16,
        options: u32,
        sam: u32,
        result: *mut HKEY,
    ) -> i32;
    fn RegEnumValueW(
        hkey: HKEY,
        index: u32,
        name: *mut u16,
        name_len: *mut u32,
        reserved: *mut u32,
        val_type: *mut u32,
        data: *mut u8,
        data_len: *mut u32,
    ) -> i32;
    fn RegCloseKey(hkey: HKEY) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(wc: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class_name: *const u16,
        window_name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: *mut c_void,
        instance: HINSTANCE,
        param: *mut c_void,
    ) -> HWND;
    fn ShowWindow(hwnd: HWND, cmd: i32) -> BOOL;
    fn UpdateWindow(hwnd: HWND) -> BOOL;
    fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: u32, max: u32) -> BOOL;
    fn TranslateMessage(msg: *const MSG) -> BOOL;
    fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    fn DefWindowProcW(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT;
    fn PostQuitMessage(code: i32);
    fn DestroyWindow(hwnd: HWND) -> BOOL;
    fn SetTimer(hwnd: HWND, id: usize, elapse: u32, func: *mut c_void) -> usize;
    fn KillTimer(hwnd: HWND, id: usize) -> BOOL;
    fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: BOOL) -> BOOL;
    fn BeginPaint(hwnd: HWND, ps: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hwnd: HWND, ps: *const PAINTSTRUCT) -> BOOL;
    fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> BOOL;
    fn FillRect(hdc: HDC, rect: *const RECT, brush: HBRUSH) -> i32;
    fn DrawTextW(hdc: HDC, text: *const u16, count: i32, rect: *mut RECT, format: u32) -> i32;
    fn GetDpiForWindow(hwnd: HWND) -> u32;
    fn SetProcessDpiAwarenessContext(value: isize) -> BOOL;
    fn SetProcessDPIAware() -> BOOL;
    fn LoadCursorW(instance: HINSTANCE, name: *const u16) -> HCURSOR;
    fn SetCursor(cursor: HCURSOR) -> HCURSOR;
    fn SetCapture(hwnd: HWND) -> HWND;
    fn ReleaseCapture() -> BOOL;
    fn TrackMouseEvent(tme: *mut TRACKMOUSEEVENT) -> BOOL;
    fn GetSystemMetrics(index: i32) -> i32;
    fn GetKeyState(vk: i32) -> i16;
    fn SendMessageW(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT;
    fn DestroyIcon(icon: HICON) -> BOOL;
    fn IsIconic(hwnd: HWND) -> BOOL;
}

#[repr(C)]
struct LOGBRUSH {
    lb_style: u32,
    lb_color: u32,
    lb_hatch: usize,
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    fn SelectObject(hdc: HDC, obj: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(obj: HGDIOBJ) -> BOOL;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn BitBlt(
        dst: HDC,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        src: HDC,
        sx: i32,
        sy: i32,
        rop: u32,
    ) -> BOOL;
    fn CreateSolidBrush(color: u32) -> HBRUSH;
    fn CreatePen(style: i32, width: i32, color: u32) -> HPEN;
    fn ExtCreatePen(
        pen_style: u32,
        width: u32,
        brush: *const LOGBRUSH,
        style_count: u32,
        style: *const u32,
    ) -> HPEN;
    fn GetStockObject(i: i32) -> HGDIOBJ;
    fn RoundRect(hdc: HDC, l: i32, t: i32, r: i32, b: i32, rw: i32, rh: i32) -> BOOL;
    fn Rectangle(hdc: HDC, l: i32, t: i32, r: i32, b: i32) -> BOOL;
    fn MoveToEx(hdc: HDC, x: i32, y: i32, pt: *mut POINT) -> BOOL;
    fn LineTo(hdc: HDC, x: i32, y: i32) -> BOOL;
    fn Polyline(hdc: HDC, pts: *const POINT, count: i32) -> BOOL;
    fn Polygon(hdc: HDC, pts: *const POINT, count: i32) -> BOOL;
    fn Ellipse(hdc: HDC, l: i32, t: i32, r: i32, b: i32) -> BOOL;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: u32) -> u32;
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strikeout: u32,
        charset: u32,
        out_prec: u32,
        clip_prec: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> HFONT;
    fn GetTextExtentPoint32W(hdc: HDC, text: *const u16, c: i32, sz: *mut SIZE) -> BOOL;
    fn GetTextFaceW(hdc: HDC, count: i32, name: *mut u16) -> i32;
    fn IntersectClipRect(hdc: HDC, l: i32, t: i32, r: i32, b: i32) -> i32;
    fn SaveDC(hdc: HDC) -> i32;
    fn RestoreDC(hdc: HDC, saved: i32) -> BOOL;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        attr: u32,
        value: *const c_void,
        size: u32,
    ) -> i32;
}

// ---------------------------------------------------------------------------
// Pure Helpers (unit-tested)
// ---------------------------------------------------------------------------
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide_nul(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ProcessItem {
    pid: u32,
    name: String,
    ram_bytes: u64,
    threads: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SortColumn {
    Name,
    Pid,
    Ram,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SortDir {
    Asc,
    Desc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Processes,
    Performance,
    Autostart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PerfMetric {
    Cpu,
    Ram,
    Drive(usize),
}

#[derive(Clone, Debug)]
struct DriveInfo {
    letter: char,
    label: String,
    fs_name: String,
    total_bytes: u64,
    free_bytes: u64,
}

fn ram_heat_alpha(ram_bytes: u64) -> u32 {
    const MB: u64 = 1024 * 1024;
    if ram_bytes >= 1024 * MB {
        72
    } else if ram_bytes >= 512 * MB {
        52
    } else if ram_bytes >= 200 * MB {
        34
    } else if ram_bytes >= 80 * MB {
        18
    } else {
        0
    }
}

fn reorder_grouped_rows(
    rows: Vec<tm_groups::GroupedRow>,
    col: SortColumn,
    dir: SortDir,
) -> Vec<tm_groups::GroupedRow> {
    if col == SortColumn::Ram && dir == SortDir::Desc {
        return rows;
    }
    let mut out = Vec::with_capacity(rows.len());
    let mut idx = 0usize;
    while idx < rows.len() {
        if let tm_groups::GroupedRow::SectionHeader { .. } = rows[idx] {
            out.push(rows[idx].clone());
            idx += 1;
            let mut blocks: Vec<(tm_groups::GroupedRow, Vec<tm_groups::GroupedRow>)> = Vec::new();
            while idx < rows.len() {
                match &rows[idx] {
                    tm_groups::GroupedRow::SectionHeader { .. } => break,
                    tm_groups::GroupedRow::Group { .. } => {
                        let parent = rows[idx].clone();
                        idx += 1;
                        let mut children = Vec::new();
                        while idx < rows.len() {
                            if let tm_groups::GroupedRow::Child { .. } = rows[idx] {
                                children.push(rows[idx].clone());
                                idx += 1;
                            } else {
                                break;
                            }
                        }
                        blocks.push((parent, children));
                    }
                    _ => idx += 1,
                }
            }
            blocks.sort_by(|(a, _), (b, _)| {
                let ord = match (a, b) {
                    (
                        tm_groups::GroupedRow::Group {
                            name: na,
                            rep_pid: pa,
                            total_ram_bytes: ra,
                            ..
                        },
                        tm_groups::GroupedRow::Group {
                            name: nb,
                            rep_pid: pb,
                            total_ram_bytes: rb,
                            ..
                        },
                    ) => match col {
                        SortColumn::Name => na
                            .to_lowercase()
                            .cmp(&nb.to_lowercase())
                            .then_with(|| pa.cmp(pb)),
                        SortColumn::Pid => pa.cmp(pb),
                        SortColumn::Ram => ra
                            .cmp(rb)
                            .then_with(|| na.to_lowercase().cmp(&nb.to_lowercase()))
                            .then_with(|| pa.cmp(pb)),
                    },
                    _ => std::cmp::Ordering::Equal,
                };
                match dir {
                    SortDir::Asc => ord,
                    SortDir::Desc => ord.reverse(),
                }
            });
            for (parent, children) in blocks {
                out.push(parent);
                out.extend(children);
            }
        } else {
            out.push(rows[idx].clone());
            idx += 1;
        }
    }
    out
}

fn launch_command(cmd_line: &str) -> Result<(), String> {
    let trimmed = cmd_line.trim();
    if trimmed.is_empty() {
        return Err("Wpisz nazwę programu lub polecenie".to_string());
    }
    let (file, params) = if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            (&rest[..end], rest[end + 1..].trim())
        } else {
            (trimmed, "")
        }
    } else if let Some(sp) = trimmed.find(' ') {
        (&trimmed[..sp], trimmed[sp + 1..].trim())
    } else {
        (trimmed, "")
    };
    let op = to_wide("open");
    let wf = to_wide(file);
    let wp = to_wide(params);
    let rc = unsafe {
        ShellExecuteW(
            null_mut(),
            op.as_ptr(),
            wf.as_ptr(),
            if params.is_empty() { null() } else { wp.as_ptr() },
            null(),
            SW_SHOW,
        )
    };
    if rc > 32 {
        Ok(())
    } else {
        Err(format!("Nie udało się uruchomić „{}”", file))
    }
}

#[derive(Clone, Debug)]
struct AutostartEntry {
    name: String,
    source: &'static str, // "HKCU" | "HKLM"
    command: String,
}

fn is_protected_pid(pid: u32) -> bool {
    pid == 0 || pid == 4
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

fn format_gb(bytes: u64) -> String {
    let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    format!("{:.1} GB", gb)
}

fn format_uptime(total_secs: u64) -> String {
    let days = total_secs / 86_400;
    let hours = (total_secs % 86_400) / 3_600;
    let mins = (total_secs % 3_600) / 60;
    let secs = total_secs % 60;
    if days > 0 {
        format!("{}d {:02}:{:02}:{:02}", days, hours, mins, secs)
    } else {
        format!("{:02}:{:02}:{:02}", hours, mins, secs)
    }
}

fn calc_cpu_percent(
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    cur_idle: u64,
    cur_kernel: u64,
    cur_user: u64,
) -> f32 {
    let idle = cur_idle.saturating_sub(prev_idle);
    let kernel = cur_kernel.saturating_sub(prev_kernel);
    let user = cur_user.saturating_sub(prev_user);
    let total = kernel.saturating_add(user);
    if total == 0 {
        return 0.0;
    }
    let busy = total.saturating_sub(idle);
    ((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
}

fn filter_processes(items: &[ProcessItem], query: &str) -> Vec<ProcessItem> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return items.to_vec();
    }
    items
        .iter()
        .filter(|p| p.name.to_lowercase().contains(&q) || p.pid.to_string().contains(&q))
        .cloned()
        .collect()
}

fn sort_processes(items: &mut [ProcessItem], col: SortColumn, dir: SortDir) {
    items.sort_by(|a, b| {
        let ord = match col {
            SortColumn::Name => a
                .name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.pid.cmp(&b.pid)),
            SortColumn::Pid => a.pid.cmp(&b.pid),
            SortColumn::Ram => a
                .ram_bytes
                .cmp(&b.ram_bytes)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.pid.cmp(&b.pid)),
        };
        match dir {
            SortDir::Asc => ord,
            SortDir::Desc => ord.reverse(),
        }
    });
}

fn ring_push(history: &mut Vec<f32>, val: f32, max_len: usize) {
    history.push(val.clamp(0.0, 100.0));
    if history.len() > max_len {
        let drain = history.len() - max_len;
        history.drain(0..drain);
    }
}

fn default_sort_dir(col: SortColumn) -> SortDir {
    match col {
        SortColumn::Name | SortColumn::Pid => SortDir::Asc,
        SortColumn::Ram => SortDir::Desc,
    }
}

// ---------------------------------------------------------------------------
// Data Collection (Win32)
// ---------------------------------------------------------------------------
fn collect_processes() -> (Vec<ProcessItem>, u32, u32) {
    let mut out = Vec::with_capacity(256);
    let mut total_threads: u32 = 0;
    let mut total_handles: u32 = 0;
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return (out, 0, 0);
        }
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dw_size = size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let pid = entry.th32_process_id;
                let mut name = from_wide_nul(&entry.sz_exe_file);
                if pid == 0 && (name.is_empty() || name == "[System Process]") {
                    name = "System Idle Process".to_string();
                } else if pid == 4 && name.is_empty() {
                    name = "System".to_string();
                }
                let (ram_bytes, handles) = query_process_stats(pid);
                total_threads = total_threads.saturating_add(entry.cnt_threads);
                total_handles = total_handles.saturating_add(handles);
                out.push(ProcessItem {
                    pid,
                    name,
                    ram_bytes,
                    threads: entry.cnt_threads,
                });
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    (out, total_threads, total_handles)
}

fn query_process_stats(pid: u32) -> (u64, u32) {
    if pid == 0 {
        return (0, 0);
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid);
        let h = if h.is_null() {
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid)
        } else {
            h
        };
        if h.is_null() {
            return (0, 0);
        }
        let mut pmc: PROCESS_MEMORY_COUNTERS = zeroed();
        pmc.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let ok = GetProcessMemoryInfo(h, &mut pmc, pmc.cb);
        let mut hcount: u32 = 0;
        let _ = GetProcessHandleCount(h, &mut hcount);
        CloseHandle(h);
        let ram = if ok != 0 {
            pmc.working_set_size as u64
        } else {
            0
        };
        (ram, hcount)
    }
}

fn terminate_process(pid: u32) -> Result<(), String> {
    if is_protected_pid(pid) {
        return Err("Proces systemowy jest chroniony".to_string());
    }
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if h.is_null() {
            let err = GetLastError();
            return Err(format!("Brak uprawnień (błąd {})", err));
        }
        let ok = TerminateProcess(h, 1);
        let err = GetLastError();
        CloseHandle(h);
        if ok != 0 {
            Ok(())
        } else {
            Err(format!("Nie udało się zakończyć (błąd {})", err))
        }
    }
}

fn get_system_times() -> (u64, u64, u64) {
    unsafe {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        if GetSystemTimes(&mut idle, &mut kernel, &mut user) != 0 {
            (idle.to_u64(), kernel.to_u64(), user.to_u64())
        } else {
            (0, 0, 0)
        }
    }
}

fn get_memory_status() -> (u64, u64, f32) {
    unsafe {
        let mut ms: MEMORYSTATUSEX = zeroed();
        ms.dw_length = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut ms) != 0 && ms.ull_total_phys > 0 {
            let used = ms.ull_total_phys.saturating_sub(ms.ull_avail_phys);
            let pct = (used as f64 / ms.ull_total_phys as f64 * 100.0) as f32;
            (used, ms.ull_total_phys, pct.clamp(0.0, 100.0))
        } else {
            (0, 0, 0.0)
        }
    }
}

fn get_cpu_cores() -> u32 {
    unsafe {
        let mut si: SYSTEM_INFO = zeroed();
        GetSystemInfo(&mut si);
        si.dw_number_of_processors.max(1)
    }
}

fn collect_drives() -> Vec<DriveInfo> {
    let mut out = Vec::new();
    unsafe {
        let mask = GetLogicalDrives();
        for i in 0..26u32 {
            if (mask & (1 << i)) == 0 {
                continue;
            }
            let letter = (b'A' + i as u8) as char;
            let root = to_wide(&format!("{}:\\", letter));
            let dtype = GetDriveTypeW(root.as_ptr());
            if dtype != DRIVE_FIXED && dtype != DRIVE_REMOVABLE {
                continue;
            }
            let mut free_avail: u64 = 0;
            let mut total: u64 = 0;
            let mut total_free: u64 = 0;
            if GetDiskFreeSpaceExW(root.as_ptr(), &mut free_avail, &mut total, &mut total_free) == 0
                || total == 0
            {
                continue;
            }
            let mut vol_buf = [0u16; 128];
            let mut fs_buf = [0u16; 64];
            let ok = GetVolumeInformationW(
                root.as_ptr(),
                vol_buf.as_mut_ptr(),
                vol_buf.len() as u32,
                null_mut(),
                null_mut(),
                null_mut(),
                fs_buf.as_mut_ptr(),
                fs_buf.len() as u32,
            );
            let label = if ok != 0 {
                from_wide_nul(&vol_buf)
            } else {
                String::new()
            };
            let fs_name = if ok != 0 {
                from_wide_nul(&fs_buf)
            } else {
                String::from("NTFS")
            };
            out.push(DriveInfo {
                letter,
                label,
                fs_name,
                total_bytes: total,
                free_bytes: total_free,
            });
        }
    }
    out
}

fn read_run_key(root: HKEY, source: &'static str, out: &mut Vec<AutostartEntry>) {
    let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    unsafe {
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(root, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != ERROR_SUCCESS {
            return;
        }
        let mut index: u32 = 0;
        let mut name_buf = vec![0u16; 512];
        let mut data_buf = vec![0u8; 4096];
        loop {
            let mut name_len = name_buf.len() as u32;
            let mut data_len = data_buf.len() as u32;
            let mut val_type: u32 = 0;
            let rc = RegEnumValueW(
                hkey,
                index,
                name_buf.as_mut_ptr(),
                &mut name_len,
                null_mut(),
                &mut val_type,
                data_buf.as_mut_ptr(),
                &mut data_len,
            );
            if rc == ERROR_NO_MORE_ITEMS {
                break;
            }
            if rc == ERROR_SUCCESS && (val_type == REG_SZ || val_type == REG_EXPAND_SZ) {
                let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                let u16_count = (data_len as usize) / 2;
                let mut wide = Vec::with_capacity(u16_count);
                for j in 0..u16_count {
                    wide.push(u16::from_le_bytes([data_buf[j * 2], data_buf[j * 2 + 1]]));
                }
                let command = from_wide_nul(&wide);
                if !name.is_empty() || !command.is_empty() {
                    out.push(AutostartEntry {
                        name,
                        source,
                        command,
                    });
                }
            }
            index += 1;
        }
        RegCloseKey(hkey);
    }
}

fn collect_autostart() -> Vec<AutostartEntry> {
    let mut out = Vec::new();
    read_run_key(HKEY_CURRENT_USER, "HKCU", &mut out);
    read_run_key(HKEY_LOCAL_MACHINE, "HKLM", &mut out);
    out.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.source.cmp(b.source))
    });
    out
}

// ---------------------------------------------------------------------------
// Fonts & GDI Helpers
// ---------------------------------------------------------------------------
struct Fonts {
    dpi: u32,
    brand: HFONT,
    title: HFONT,
    nav: HFONT,
    nav_active: HFONT,
    body: HFONT,
    body_bold: HFONT,
    small: HFONT,
    small_bold: HFONT,
    big_num: HFONT,
    mono: HFONT,
    icon_nav: HFONT,
    icon_sm: HFONT,
    icon_xs: HFONT,
}

unsafe fn pick_icon_font_face() -> Vec<u16> {
    let fluent = to_wide("Segoe Fluent Icons");
    let mdl2 = to_wide("Segoe MDL2 Assets");
    let probe = CreateFontW(
        -16,
        0,
        0,
        0,
        FW_NORMAL,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY,
        DEFAULT_PITCH,
        fluent.as_ptr(),
    );
    if probe.is_null() {
        return mdl2;
    }
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        DeleteObject(probe as HGDIOBJ);
        return mdl2;
    }
    let old = SelectObject(dc, probe as HGDIOBJ);
    let mut name_buf = [0u16; 64];
    let len = GetTextFaceW(dc, name_buf.len() as i32, name_buf.as_mut_ptr());
    SelectObject(dc, old);
    DeleteDC(dc);
    DeleteObject(probe as HGDIOBJ);
    if len > 0 && from_wide_nul(&name_buf[..len as usize]).eq_ignore_ascii_case("Segoe Fluent Icons")
    {
        fluent
    } else {
        mdl2
    }
}

impl Fonts {
    unsafe fn create(dpi: u32) -> Self {
        let s = |pt: i32| -((pt as f32 * dpi as f32 / 96.0).round() as i32);
        let segoe = to_wide("Segoe UI");
        let consolas = to_wide("Consolas");
        let icon_face = pick_icon_font_face();
        let mk = |face: &[u16], h: i32, w: i32| {
            CreateFontW(
                s(h),
                0,
                0,
                0,
                w,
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
            dpi,
            brand: mk(&segoe, 15, FW_BOLD),
            title: mk(&segoe, 21, FW_SEMIBOLD),
            nav: mk(&segoe, 14, FW_NORMAL),
            nav_active: mk(&segoe, 14, FW_SEMIBOLD),
            body: mk(&segoe, 13, FW_NORMAL),
            body_bold: mk(&segoe, 13, FW_SEMIBOLD),
            small: mk(&segoe, 11, FW_NORMAL),
            small_bold: mk(&segoe, 11, FW_SEMIBOLD),
            big_num: mk(&segoe, 27, FW_SEMIBOLD),
            mono: mk(&consolas, 12, FW_NORMAL),
            icon_nav: mk(&icon_face, 16, FW_NORMAL),
            icon_sm: mk(&icon_face, 12, FW_NORMAL),
            icon_xs: mk(&icon_face, 9, FW_NORMAL),
        }
    }

    unsafe fn destroy(&mut self) {
        for f in [
            self.brand,
            self.title,
            self.nav,
            self.nav_active,
            self.body,
            self.body_bold,
            self.small,
            self.small_bold,
            self.big_num,
            self.mono,
            self.icon_nav,
            self.icon_sm,
            self.icon_xs,
        ] {
            if !f.is_null() {
                DeleteObject(f as HGDIOBJ);
            }
        }
        self.brand = null_mut();
    }
}

unsafe fn fill_rect_color(hdc: HDC, r: RECT, color: u32) {
    let br = CreateSolidBrush(color);
    FillRect(hdc, &r, br);
    DeleteObject(br as HGDIOBJ);
}

unsafe fn draw_round_rect(hdc: HDC, r: RECT, radius: i32, fill: u32, border: Option<u32>) {
    let br = CreateSolidBrush(fill);
    let pen = match border {
        Some(bc) => CreatePen(PS_SOLID, 1, bc),
        None => CreatePen(PS_NULL, 0, 0),
    };
    let old_br = SelectObject(hdc, br as HGDIOBJ);
    let old_pen = SelectObject(hdc, pen as HGDIOBJ);
    RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
    SelectObject(hdc, old_br);
    SelectObject(hdc, old_pen);
    DeleteObject(br as HGDIOBJ);
    DeleteObject(pen as HGDIOBJ);
}

unsafe fn draw_line(hdc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, color: u32, width: i32) {
    let pen = CreatePen(PS_SOLID, width, color);
    let old = SelectObject(hdc, pen as HGDIOBJ);
    MoveToEx(hdc, x1, y1, null_mut());
    LineTo(hdc, x2, y2);
    SelectObject(hdc, old);
    DeleteObject(pen as HGDIOBJ);
}

unsafe fn draw_text(hdc: HDC, text: &str, mut r: RECT, font: HFONT, color: u32, flags: u32) {
    let old_f = SelectObject(hdc, font as HGDIOBJ);
    SetBkMode(hdc, TRANSPARENT);
    SetTextColor(hdc, color);
    let w = to_wide(text);
    DrawTextW(hdc, w.as_ptr(), (w.len() - 1) as i32, &mut r, flags | DT_NOPREFIX);
    SelectObject(hdc, old_f);
}

// ---------------------------------------------------------------------------
// Icons (Segoe Fluent Icons / MDL2 fallback + crisp brand badge)
// ---------------------------------------------------------------------------
const GLYPH_PROCESSES: &str = "\u{E8FD}"; // BulletedList
const GLYPH_PERF: &str = "\u{E9D9}";      // Diagnostic (ECG pulse)
const GLYPH_AUTOSTART: &str = "\u{EC4A}"; // SpeedHigh (gauge)
const GLYPH_ADD: &str = "\u{E710}";       // Add (+)
const GLYPH_CANCEL: &str = "\u{E711}";    // Cancel (end task / clear)
const GLYPH_SEARCH: &str = "\u{E721}";    // Search
const GLYPH_CHEVRON_UP: &str = "\u{E70E}";
const GLYPH_CHEVRON_DOWN: &str = "\u{E70D}";
const GLYPH_CHEVRON_RIGHT: &str = "\u{E76C}";

unsafe fn draw_glyph(hdc: HDC, glyph: &str, r: RECT, font: HFONT, color: u32) {
    draw_text(
        hdc,
        glyph,
        r,
        font,
        color,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
}

unsafe fn draw_icon_brand(hdc: HDC, cx: i32, cy: i32, s: i32, color: u32) {
    let br = CreateSolidBrush(color);
    let pen = CreatePen(PS_NULL, 0, 0);
    let old_b = SelectObject(hdc, br as HGDIOBJ);
    let old_p = SelectObject(hdc, pen as HGDIOBJ);
    let r = s / 2;
    RoundRect(hdc, cx - r, cy - r, cx + r, cy + r, s / 2, s / 2);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(br as HGDIOBJ);
    DeleteObject(pen as HGDIOBJ);

    // Smooth round-joined white pulse line inside badge
    let lb = LOGBRUSH {
        lb_style: BS_SOLID,
        lb_color: C_WHITE,
        lb_hatch: 0,
    };
    let p2 = ExtCreatePen(
        PS_GEOMETRIC | PS_SOLID as u32 | PS_ENDCAP_ROUND | PS_JOIN_ROUND,
        (s / 13).max(2) as u32,
        &lb,
        0,
        null(),
    );
    let old = SelectObject(hdc, p2 as HGDIOBJ);
    let q = (r as f32 * 0.62) as i32;
    let pts = [
        POINT { x: cx - q, y: cy },
        POINT { x: cx - q / 2, y: cy },
        POINT { x: cx - q / 6, y: cy - q / 2 },
        POINT { x: cx + q / 5, y: cy + q / 2 },
        POINT { x: cx + q / 2, y: cy },
        POINT { x: cx + q, y: cy },
    ];
    Polyline(hdc, pts.as_ptr(), pts.len() as i32);
    SelectObject(hdc, old);
    DeleteObject(p2 as HGDIOBJ);
}

// ---------------------------------------------------------------------------
// Hit Regions
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, PartialEq, Eq)]
enum HitId {
    None,
    Nav(Tab),
    SearchBox,
    SearchClear,
    RunTaskBtn,
    RunInputBox,
    RunSubmitBtn,
    RunCancelBtn,
    ColHeader(SortColumn),
    ProcRow(usize),
    ProcChevron(usize),
    ProcScrollTrack,
    ProcScrollThumb,
    EndTaskBtn,
    ConfirmKillBtn,
    CancelKillBtn,
    PerfItem(PerfMetric),
    AutoRow(usize),
    AutoScrollTrack,
    AutoScrollThumb,
}

struct HitZone {
    rect: RECT,
    id: HitId,
}

// ---------------------------------------------------------------------------
// Application State
// ---------------------------------------------------------------------------
struct AppState {
    hwnd: HWND,
    dpi: u32,
    width: i32,
    height: i32,
    fonts: Fonts,
    tab: Tab,

    // Processes
    all_procs: Vec<ProcessItem>,
    view_procs: Vec<ProcessItem>,
    expanded_groups: HashSet<String>,
    grouped_rows: Vec<tm_groups::GroupedRow>,
    icon_cache: tm_icons::ProcIconCache,
    win_icon_big: Option<isize>,
    win_icon_small: Option<isize>,
    search: String,
    search_focused: bool,
    sort_col: SortColumn,
    sort_dir: SortDir,
    selected_pid: Option<u32>,
    proc_scroll: i32,
    confirm_kill_pid: Option<u32>,
    run_open: bool,
    run_input: String,
    status_msg: String,
    status_ok: bool,
    status_ticks: u32,

    // Performance
    perf_sel: PerfMetric,
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    cpu_pct: f32,
    cpu_history: Vec<f32>,
    ram_used: u64,
    ram_total: u64,
    ram_pct: f32,
    ram_history: Vec<f32>,
    total_threads: u32,
    total_handles: u32,
    uptime_secs: u64,
    cpu_cores: u32,
    drives: Vec<DriveInfo>,

    // Autostart
    autostart: Vec<AutostartEntry>,
    auto_selected: Option<usize>,
    auto_scroll: i32,

    // Interaction
    hover: HitId,
    hits: Vec<HitZone>,
    tracking_mouse: bool,
    dragging_scroll: bool,
    drag_scroll_is_auto: bool,
    drag_start_y: i32,
    drag_start_scroll: i32,
    proc_table_rect: RECT,
    proc_max_scroll: i32,
    proc_thumb_rect: RECT,
    auto_table_rect: RECT,
    auto_max_scroll: i32,
    auto_thumb_rect: RECT,

    // Cached offscreen double buffer
    buf_dc: HDC,
    buf_bmp: HBITMAP,
    buf_old_bmp: HGDIOBJ,
    buf_w: i32,
    buf_h: i32,
}

impl AppState {
    fn px(&self, logical: i32) -> i32 {
        (logical as f32 * self.dpi as f32 / 96.0).round() as i32
    }

    unsafe fn free_backbuffer(&mut self) {
        if !self.buf_dc.is_null() {
            if !self.buf_old_bmp.is_null() {
                SelectObject(self.buf_dc, self.buf_old_bmp);
                self.buf_old_bmp = null_mut();
            }
            if !self.buf_bmp.is_null() {
                DeleteObject(self.buf_bmp as HGDIOBJ);
                self.buf_bmp = null_mut();
            }
            DeleteDC(self.buf_dc);
            self.buf_dc = null_mut();
        }
        self.buf_w = 0;
        self.buf_h = 0;
    }

    unsafe fn ensure_backbuffer(&mut self, hdc: HDC, w: i32, h: i32) {
        let w = w.max(1);
        let h = h.max(1);
        if !self.buf_dc.is_null()
            && !self.buf_bmp.is_null()
            && self.buf_w == w
            && self.buf_h == h
        {
            return;
        }
        self.free_backbuffer();
        let mem_dc = CreateCompatibleDC(hdc);
        if mem_dc.is_null() {
            return;
        }
        let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
        if mem_bmp.is_null() {
            DeleteDC(mem_dc);
            return;
        }
        let old_bmp = SelectObject(mem_dc, mem_bmp as HGDIOBJ);
        self.buf_dc = mem_dc;
        self.buf_bmp = mem_bmp;
        self.buf_old_bmp = old_bmp;
        self.buf_w = w;
        self.buf_h = h;
    }

    fn rebuild_view_procs(&mut self) {
        let mut filtered = filter_processes(&self.all_procs, &self.search);
        sort_processes(&mut filtered, self.sort_col, self.sort_dir);
        self.view_procs = filtered;

        let entries: Vec<tm_groups::ProcEntry> = self
            .view_procs
            .iter()
            .map(|p| tm_groups::ProcEntry::new(p.pid, p.name.clone(), p.ram_bytes, p.threads))
            .collect();
        let grouped = tm_groups::group_processes(&entries, &self.expanded_groups);
        self.grouped_rows = reorder_grouped_rows(grouped, self.sort_col, self.sort_dir);

        if let Some(pid) = self.selected_pid {
            if !self.view_procs.iter().any(|p| p.pid == pid) {
                self.selected_pid = None;
                self.confirm_kill_pid = None;
            }
        }
        if let Some(pid) = self.confirm_kill_pid {
            if !self.view_procs.iter().any(|p| p.pid == pid) {
                self.confirm_kill_pid = None;
            }
        }
    }

    fn refresh_metrics(&mut self, first: bool) {
        // CPU
        let (idle, kernel, user) = get_system_times();
        if !first {
            self.cpu_pct = calc_cpu_percent(
                self.prev_idle,
                self.prev_kernel,
                self.prev_user,
                idle,
                kernel,
                user,
            );
        }
        self.prev_idle = idle;
        self.prev_kernel = kernel;
        self.prev_user = user;
        ring_push(&mut self.cpu_history, self.cpu_pct, HISTORY_LEN);

        // RAM
        let (used, total, pct) = get_memory_status();
        self.ram_used = used;
        self.ram_total = total;
        self.ram_pct = pct;
        ring_push(&mut self.ram_history, self.ram_pct, HISTORY_LEN);

        // Uptime
        unsafe {
            self.uptime_secs = GetTickCount64() / 1000;
        }

        // Processes
        let (procs, threads, handles) = collect_processes();
        let live_pids: HashSet<u32> = procs.iter().map(|p| p.pid).collect();
        self.icon_cache.prune_dead_pids(&live_pids);
        self.all_procs = procs;
        self.total_threads = threads;
        self.total_handles = handles;
        self.rebuild_view_procs();

        // Drives (refresh every tick is cheap and keeps bars live)
        self.drives = collect_drives();

        if self.status_ticks > 0 {
            self.status_ticks -= 1;
            if self.status_ticks == 0 {
                self.status_msg.clear();
            }
        }
    }

    fn set_status(&mut self, msg: String, ok: bool) {
        self.status_msg = msg;
        self.status_ok = ok;
        self.status_ticks = 4;
    }

    fn selected_proc(&self) -> Option<&ProcessItem> {
        let pid = self.selected_pid?;
        self.view_procs.iter().find(|p| p.pid == pid)
    }

    fn ensure_selected_visible(&mut self) {
        let Some(pid) = self.selected_pid else {
            return;
        };
        let Some(idx) = self.grouped_rows.iter().position(|r| match r {
            tm_groups::GroupedRow::Group { rep_pid, .. } => *rep_pid == pid,
            tm_groups::GroupedRow::Child { pid: cpid, .. } => *cpid == pid,
            tm_groups::GroupedRow::SectionHeader { .. } => false,
        }) else {
            return;
        };
        let row_h = self.px(32);
        let vis_h = self.proc_table_rect.h();
        if row_h <= 0 || vis_h <= 0 {
            return;
        }
        let top = idx as i32 * row_h;
        let bot = top + row_h;
        if top < self.proc_scroll {
            self.proc_scroll = top;
        } else if bot > self.proc_scroll + vis_h {
            self.proc_scroll = bot - vis_h;
        }
        self.proc_scroll = self.proc_scroll.clamp(0, self.proc_max_scroll);
    }

    fn hit_test(&self, x: i32, y: i32) -> HitId {
        for z in self.hits.iter().rev() {
            if z.rect.contains(x, y) {
                return z.id;
            }
        }
        HitId::None
    }

    fn handle_click(&mut self, id: HitId, y: i32) {
        match id {
            HitId::Nav(tab) => {
                if self.tab != tab {
                    self.tab = tab;
                    self.search_focused = false;
                    self.confirm_kill_pid = None;
                    self.run_open = false;
                    if tab == Tab::Autostart {
                        self.autostart = collect_autostart();
                    }
                }
            }
            HitId::SearchBox => {
                self.search_focused = true;
                self.run_open = false;
            }
            HitId::SearchClear => {
                self.search.clear();
                self.proc_scroll = 0;
                self.rebuild_view_procs();
                self.search_focused = true;
            }
            HitId::RunTaskBtn => {
                self.search_focused = false;
                self.confirm_kill_pid = None;
                self.run_open = !self.run_open;
                if self.run_open {
                    self.run_input.clear();
                }
            }
            HitId::RunInputBox => {
                self.search_focused = false;
                self.run_open = true;
            }
            HitId::RunSubmitBtn => {
                let cmd = self.run_input.clone();
                match launch_command(&cmd) {
                    Ok(()) => {
                        self.set_status(format!("Uruchomiono: {}", cmd.trim()), true);
                        self.run_open = false;
                        self.run_input.clear();
                    }
                    Err(e) => {
                        self.set_status(e, false);
                    }
                }
            }
            HitId::RunCancelBtn => {
                self.run_open = false;
                self.run_input.clear();
            }
            HitId::PerfItem(m) => {
                self.perf_sel = m;
            }
            HitId::ColHeader(col) => {
                self.search_focused = false;
                if self.sort_col == col {
                    self.sort_dir = match self.sort_dir {
                        SortDir::Asc => SortDir::Desc,
                        SortDir::Desc => SortDir::Asc,
                    };
                } else {
                    self.sort_col = col;
                    self.sort_dir = default_sort_dir(col);
                }
                self.rebuild_view_procs();
            }
            HitId::ProcChevron(idx) => {
                self.search_focused = false;
                if let Some(tm_groups::GroupedRow::Group { key, count, .. }) =
                    self.grouped_rows.get(idx)
                {
                    if *count > 1 {
                        let k = key.clone();
                        tm_groups::toggle_expand(&mut self.expanded_groups, &k);
                        self.rebuild_view_procs();
                    }
                }
            }
            HitId::ProcRow(idx) => {
                self.search_focused = false;
                if let Some(row) = self.grouped_rows.get(idx) {
                    let pid = match row {
                        tm_groups::GroupedRow::Group { rep_pid, .. } => Some(*rep_pid),
                        tm_groups::GroupedRow::Child { pid, .. } => Some(*pid),
                        tm_groups::GroupedRow::SectionHeader { .. } => None,
                    };
                    if let Some(pid) = pid {
                        if self.selected_pid != Some(pid) {
                            self.selected_pid = Some(pid);
                            self.confirm_kill_pid = None;
                        }
                    }
                }
            }
            HitId::EndTaskBtn => {
                self.search_focused = false;
                if let Some(p) = self.selected_proc() {
                    if !is_protected_pid(p.pid) {
                        self.confirm_kill_pid = Some(p.pid);
                    }
                }
            }
            HitId::ConfirmKillBtn => {
                if let Some(pid) = self.confirm_kill_pid.take() {
                    let name = self
                        .all_procs
                        .iter()
                        .find(|p| p.pid == pid)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| format!("PID {}", pid));
                    match terminate_process(pid) {
                        Ok(()) => {
                            self.set_status(format!("Zakończono {} (PID {})", name, pid), true);
                            self.selected_pid = None;
                            let (procs, threads, handles) = collect_processes();
                            self.all_procs = procs;
                            self.total_threads = threads;
                            self.total_handles = handles;
                            self.rebuild_view_procs();
                        }
                        Err(e) => {
                            self.set_status(e, false);
                        }
                    }
                }
            }
            HitId::CancelKillBtn => {
                self.confirm_kill_pid = None;
            }
            HitId::ProcScrollThumb => {
                self.dragging_scroll = true;
                self.drag_scroll_is_auto = false;
                self.drag_start_y = y;
                self.drag_start_scroll = self.proc_scroll;
                unsafe { SetCapture(self.hwnd) };
            }
            HitId::ProcScrollTrack => {
                let page = (self.proc_table_rect.h() - self.px(32)).max(self.px(32));
                if y < self.proc_thumb_rect.top {
                    self.proc_scroll = (self.proc_scroll - page).clamp(0, self.proc_max_scroll);
                } else if y > self.proc_thumb_rect.bottom {
                    self.proc_scroll = (self.proc_scroll + page).clamp(0, self.proc_max_scroll);
                }
            }
            HitId::AutoRow(idx) => {
                if idx < self.autostart.len() {
                    self.auto_selected = Some(idx);
                }
            }
            HitId::AutoScrollThumb => {
                self.dragging_scroll = true;
                self.drag_scroll_is_auto = true;
                self.drag_start_y = y;
                self.drag_start_scroll = self.auto_scroll;
                unsafe { SetCapture(self.hwnd) };
            }
            HitId::AutoScrollTrack => {
                let page = (self.auto_table_rect.h() - self.px(34)).max(self.px(34));
                if y < self.auto_thumb_rect.top {
                    self.auto_scroll = (self.auto_scroll - page).clamp(0, self.auto_max_scroll);
                } else if y > self.auto_thumb_rect.bottom {
                    self.auto_scroll = (self.auto_scroll + page).clamp(0, self.auto_max_scroll);
                }
            }
            HitId::None => {
                self.search_focused = false;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------
unsafe fn render(hdc: HDC, st: &mut AppState) {
    st.hits.clear();
    let w = st.width;
    let h = st.height;
    let bg_rect = RECT::new(0, 0, w, h);
    fill_rect_color(hdc, bg_rect, C_BG);

    let sidebar_w = st.px(212);
    render_sidebar(hdc, st, sidebar_w, h);

    let content = RECT::new(sidebar_w, 0, w, h);
    match st.tab {
        Tab::Processes => render_processes_tab(hdc, st, content),
        Tab::Performance => render_performance_tab(hdc, st, content),
        Tab::Autostart => render_autostart_tab(hdc, st, content),
    }
}

unsafe fn render_sidebar(hdc: HDC, st: &mut AppState, sidebar_w: i32, h: i32) {
    fill_rect_color(hdc, RECT::new(0, 0, sidebar_w, h), C_SIDEBAR);
    draw_line(hdc, sidebar_w - 1, 0, sidebar_w - 1, h, C_BORDER, 1);

    // Brand header
    let pad = st.px(16);
    let icon_sz = st.px(28);
    draw_icon_brand(hdc, pad + icon_sz / 2, st.px(30), icon_sz, C_ACCENT);
    draw_text(
        hdc,
        "Ferris TaskMgr",
        RECT::new(pad + icon_sz + st.px(10), st.px(14), sidebar_w - pad, st.px(46)),
        st.fonts.brand,
        C_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    // Subtle divider under brand
    draw_line(
        hdc,
        pad,
        st.px(60),
        sidebar_w - pad,
        st.px(60),
        C_HAIRLINE,
        1,
    );

    // Nav items
    let items = [
        (Tab::Processes, "Procesy", GLYPH_PROCESSES),
        (Tab::Performance, "Wydajność", GLYPH_PERF),
        (Tab::Autostart, "Autostart", GLYPH_AUTOSTART),
    ];
    let nav_h = st.px(42);
    let nav_gap = st.px(6);
    let mut y = st.px(74);

    for (tab, label, glyph) in items {
        let r = RECT::new(st.px(10), y, sidebar_w - st.px(10), y + nav_h);
        let active = st.tab == tab;
        let hovered = st.hover == HitId::Nav(tab);
        if active {
            draw_round_rect(hdc, r, st.px(10), C_NAV_ACTIVE, Some(C_BORDER_LIGHT));
            // Left Rust accent indicator pill
            let pill = RECT::new(
                r.left + st.px(4),
                r.top + st.px(10),
                r.left + st.px(7),
                r.bottom - st.px(10),
            );
            draw_round_rect(hdc, pill, st.px(4), C_ACCENT, None);
        } else if hovered {
            draw_round_rect(hdc, r, st.px(10), C_HOVER, Some(C_HAIRLINE));
        }

        let icon_color = if active { C_ACCENT } else { C_TEXT_SEC };
        let icon_rect = RECT::new(r.left + st.px(12), r.top, r.left + st.px(40), r.bottom);
        draw_glyph(hdc, glyph, icon_rect, st.fonts.icon_nav, icon_color);

        draw_text(
            hdc,
            label,
            RECT::new(r.left + st.px(44), r.top, r.right - st.px(10), r.bottom),
            if active { st.fonts.nav_active } else { st.fonts.nav },
            if active { C_TEXT } else { C_TEXT_SEC },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        st.hits.push(HitZone {
            rect: r,
            id: HitId::Nav(tab),
        });
        y += nav_h + nav_gap;
    }

    // Bottom live mini-metrics card
    let card_h = st.px(86);
    let card = RECT::new(st.px(12), h - card_h - st.px(14), sidebar_w - st.px(12), h - st.px(14));
    if card.top > y + st.px(12) {
        draw_round_rect(hdc, card, st.px(10), C_CARD, Some(C_BORDER));
        let inner_l = card.left + st.px(12);
        let inner_r = card.right - st.px(12);

        // CPU mini bar
        draw_text(
            hdc,
            "CPU",
            RECT::new(inner_l, card.top + st.px(10), inner_r, card.top + st.px(26)),
            st.fonts.small_bold,
            C_TEXT_SEC,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            hdc,
            &format!("{:.0}%", st.cpu_pct),
            RECT::new(inner_l, card.top + st.px(10), inner_r, card.top + st.px(26)),
            st.fonts.small_bold,
            C_ACCENT,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_progress_bar(
            hdc,
            RECT::new(inner_l, card.top + st.px(30), inner_r, card.top + st.px(36)),
            st.cpu_pct / 100.0,
            C_ACCENT,
        );

        // RAM mini bar
        draw_text(
            hdc,
            "RAM",
            RECT::new(inner_l, card.top + st.px(44), inner_r, card.top + st.px(60)),
            st.fonts.small_bold,
            C_TEXT_SEC,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            hdc,
            &format!("{:.0}%", st.ram_pct),
            RECT::new(inner_l, card.top + st.px(44), inner_r, card.top + st.px(60)),
            st.fonts.small_bold,
            C_ACCENT_WARM,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_progress_bar(
            hdc,
            RECT::new(inner_l, card.top + st.px(64), inner_r, card.top + st.px(70)),
            st.ram_pct / 100.0,
            C_ACCENT_WARM,
        );
    }
}

unsafe fn draw_progress_bar(hdc: HDC, r: RECT, frac: f32, color: u32) {
    let f = frac.clamp(0.0, 1.0);
    let rad = r.h().max(2);
    draw_round_rect(hdc, r, rad, C_BG, None);
    let fill_w = (r.w() as f32 * f).round() as i32;
    if fill_w > 0 {
        let fr = RECT::new(r.left, r.top, r.left + fill_w.max(rad.min(r.w())), r.bottom);
        draw_round_rect(hdc, fr, rad, color, None);
    }
}

unsafe fn render_processes_tab(hdc: HDC, st: &mut AppState, area: RECT) {
    let pad = st.px(20);
    let left = area.left + pad;
    let right = area.right - pad;
    let top = area.top + st.px(18);

    // Header
    draw_text(
        hdc,
        "Procesy",
        RECT::new(left, top, right - st.px(260), top + st.px(32)),
        st.fonts.title,
        C_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    let subtitle = format!(
        "{} procesów · RAM {} / {} ({:.0}%)",
        st.view_procs.len(),
        format_gb(st.ram_used),
        format_gb(st.ram_total),
        st.ram_pct
    );
    draw_text(
        hdc,
        &subtitle,
        RECT::new(left, top + st.px(32), right - st.px(260), top + st.px(52)),
        st.fonts.small,
        C_TEXT_SEC,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    // Search box + "Uruchom nowe zadanie" button (top right, auto-measured width so never clipped)
    let run_label = "Uruchom nowe zadanie";
    let run_text_w = {
        let wl = to_wide(run_label);
        let mut sz = SIZE { cx: 0, cy: 0 };
        let old_f = SelectObject(hdc, st.fonts.small_bold as HGDIOBJ);
        GetTextExtentPoint32W(hdc, wl.as_ptr(), (wl.len() - 1) as i32, &mut sz);
        SelectObject(hdc, old_f);
        sz.cx
    };
    let run_btn_w = (run_text_w + st.px(48)).max(st.px(208));
    let sb_h = st.px(36);
    let run_btn = RECT::new(right - run_btn_w, top + st.px(8), right, top + st.px(8) + sb_h);
    let run_bg = if st.run_open || st.hover == HitId::RunTaskBtn {
        C_HOVER
    } else {
        C_CARD
    };
    let run_border = if st.run_open {
        C_ACCENT
    } else if st.hover == HitId::RunTaskBtn {
        C_BORDER_LIGHT
    } else {
        C_BORDER
    };
    draw_round_rect(hdc, run_btn, st.px(8), run_bg, Some(run_border));
    let run_fg = if st.run_open { C_ACCENT } else { C_TEXT };
    draw_glyph(
        hdc,
        GLYPH_ADD,
        RECT::new(run_btn.left + st.px(10), run_btn.top, run_btn.left + st.px(30), run_btn.bottom),
        st.fonts.icon_sm,
        run_fg,
    );
    draw_text(
        hdc,
        run_label,
        RECT::new(run_btn.left + st.px(32), run_btn.top, run_btn.right - st.px(12), run_btn.bottom),
        st.fonts.small_bold,
        run_fg,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    st.hits.push(HitZone {
        rect: run_btn,
        id: HitId::RunTaskBtn,
    });

    let sb_w = st.px(216).min((run_btn.left - left - st.px(120)).max(st.px(130)));
    let sb = RECT::new(
        run_btn.left - st.px(10) - sb_w,
        top + st.px(8),
        run_btn.left - st.px(10),
        top + st.px(8) + sb_h,
    );
    let sb_border = if st.search_focused {
        C_ACCENT
    } else if st.hover == HitId::SearchBox {
        C_BORDER_LIGHT
    } else {
        C_BORDER
    };
    draw_round_rect(hdc, sb, st.px(9), C_CARD, Some(sb_border));
    draw_glyph(
        hdc,
        GLYPH_SEARCH,
        RECT::new(sb.left + st.px(6), sb.top, sb.left + st.px(30), sb.bottom),
        st.fonts.icon_sm,
        if st.search_focused { C_ACCENT } else { C_TEXT_MUTED },
    );
    st.hits.push(HitZone {
        rect: sb,
        id: HitId::SearchBox,
    });

    let clear_reserve = if !st.search.is_empty() {
        let cr = RECT::new(sb.right - st.px(28), sb.top + st.px(4), sb.right - st.px(4), sb.bottom - st.px(4));
        draw_glyph(
            hdc,
            GLYPH_CANCEL,
            cr,
            st.fonts.icon_xs,
            if st.hover == HitId::SearchClear { C_TEXT } else { C_TEXT_SEC },
        );
        st.hits.push(HitZone {
            rect: cr,
            id: HitId::SearchClear,
        });
        st.px(28)
    } else {
        st.px(10)
    };

    let text_rect = RECT::new(sb.left + st.px(30), sb.top, sb.right - clear_reserve, sb.bottom);
    if st.search.is_empty() {
        draw_text(
            hdc,
            "Szukaj nazwy lub PID...",
            text_rect,
            st.fonts.body,
            C_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    } else {
        draw_text(
            hdc,
            &st.search,
            text_rect,
            st.fonts.body,
            C_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    }
    if st.search_focused {
        let wbuf = to_wide(&st.search);
        let mut sz = SIZE { cx: 0, cy: 0 };
        let old_f = SelectObject(hdc, st.fonts.body as HGDIOBJ);
        GetTextExtentPoint32W(hdc, wbuf.as_ptr(), (wbuf.len() - 1) as i32, &mut sz);
        SelectObject(hdc, old_f);
        let cx = (text_rect.left + sz.cx + 1).min(text_rect.right - 1);
        draw_line(hdc, cx, sb.top + st.px(8), cx, sb.bottom - st.px(8), C_ACCENT, 1);
    }

    // Optional inline "Uruchom nowe zadanie" bar
    let mut table_top = top + st.px(64);
    if st.run_open {
        let bar_h = st.px(42);
        let bar = RECT::new(left, table_top, right, table_top + bar_h);
        draw_round_rect(hdc, bar, st.px(8), C_CARD, Some(C_ACCENT));
        let cancel_w = st.px(74);
        let ok_w = st.px(86);
        let cancel_r = RECT::new(bar.right - st.px(6) - cancel_w, bar.top + st.px(5), bar.right - st.px(6), bar.bottom - st.px(5));
        let ok_r = RECT::new(cancel_r.left - st.px(6) - ok_w, bar.top + st.px(5), cancel_r.left - st.px(6), bar.bottom - st.px(5));
        let lbl_w = st.px(76);
        draw_text(
            hdc,
            "Uruchom:",
            RECT::new(bar.left + st.px(12), bar.top, bar.left + lbl_w, bar.bottom),
            st.fonts.small_bold,
            C_ACCENT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let inp_r = RECT::new(bar.left + lbl_w, bar.top, ok_r.left - st.px(10), bar.bottom);
        if st.run_input.is_empty() {
            draw_text(
                hdc,
                "np. notepad, cmd, calc, explorer...",
                inp_r,
                st.fonts.body,
                C_TEXT_MUTED,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        } else {
            draw_text(
                hdc,
                &st.run_input,
                inp_r,
                st.fonts.mono,
                C_TEXT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
        let wbuf = to_wide(&st.run_input);
        let mut sz = SIZE { cx: 0, cy: 0 };
        let old_f = SelectObject(hdc, st.fonts.mono as HGDIOBJ);
        GetTextExtentPoint32W(hdc, wbuf.as_ptr(), (wbuf.len() - 1) as i32, &mut sz);
        SelectObject(hdc, old_f);
        let cx = (inp_r.left + sz.cx + 1).min(inp_r.right - 1);
        draw_line(hdc, cx, bar.top + st.px(10), cx, bar.bottom - st.px(10), C_ACCENT, 1);

        draw_round_rect(hdc, ok_r, st.px(6), if st.hover == HitId::RunSubmitBtn { C_ACCENT_HOVER } else { C_ACCENT }, None);
        draw_text(hdc, "Uruchom", ok_r, st.fonts.small_bold, C_WHITE, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        draw_round_rect(hdc, cancel_r, st.px(6), if st.hover == HitId::RunCancelBtn { C_HOVER } else { C_SIDEBAR }, Some(C_BORDER_LIGHT));
        draw_text(hdc, "Anuluj", cancel_r, st.fonts.small, C_TEXT, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

        st.hits.push(HitZone { rect: inp_r, id: HitId::RunInputBox });
        st.hits.push(HitZone { rect: ok_r, id: HitId::RunSubmitBtn });
        st.hits.push(HitZone { rect: cancel_r, id: HitId::RunCancelBtn });
        table_top += bar_h + st.px(10);
    }

    // Table card
    let footer_h = st.px(54);
    let table_bottom = area.bottom - footer_h - st.px(10);
    let card = RECT::new(left, table_top, right, table_bottom);
    draw_round_rect(hdc, card, st.px(12), C_CARD, Some(C_BORDER));

    let header_h = st.px(38);
    let scroll_w = st.px(8);
    let col_right = card.right - scroll_w - st.px(8);
    let ram_w = st.px(124);
    let pid_w = st.px(96);
    let name_left = card.left + st.px(18);
    let pid_left = col_right - ram_w - pid_w;
    let ram_left = col_right - ram_w;

    let hdr_name = RECT::new(card.left + 1, card.top + 1, pid_left, card.top + header_h);
    let hdr_pid = RECT::new(pid_left, card.top + 1, ram_left, card.top + header_h);
    let hdr_ram = RECT::new(ram_left, card.top + 1, card.right - 1, card.top + header_h);

    for (col, rect, label, align) in [
        (SortColumn::Name, hdr_name, "Nazwa", DT_LEFT),
        (SortColumn::Pid, hdr_pid, "PID", DT_RIGHT),
        (SortColumn::Ram, hdr_ram, "RAM", DT_RIGHT),
    ] {
        let is_sort = st.sort_col == col;
        let is_hov = st.hover == HitId::ColHeader(col);
        if is_hov {
            draw_round_rect(
                hdc,
                RECT::new(rect.left + st.px(4), rect.top + st.px(4), rect.right - st.px(4), rect.bottom - st.px(3)),
                st.px(6),
                C_HOVER,
                None,
            );
        }
        let mut tr = rect;
        if col == SortColumn::Name {
            tr.left += st.px(17);
        } else {
            tr.right -= st.px(18);
        }
        if col == SortColumn::Ram {
            tr.right = col_right - st.px(14);
        }
        let arrow_pad = if is_sort { st.px(15) } else { 0 };
        if align == DT_RIGHT && is_sort {
            tr.right -= arrow_pad;
        }
        draw_text(
            hdc,
            label,
            tr,
            st.fonts.small_bold,
            if is_sort { C_ACCENT } else { C_TEXT_SEC },
            align | DT_VCENTER | DT_SINGLELINE,
        );
        if is_sort {
            let ax = if col == SortColumn::Name {
                let old_f = SelectObject(hdc, st.fonts.small_bold as HGDIOBJ);
                let wl = to_wide(label);
                let mut sz = SIZE { cx: 0, cy: 0 };
                GetTextExtentPoint32W(hdc, wl.as_ptr(), (wl.len() - 1) as i32, &mut sz);
                SelectObject(hdc, old_f);
                tr.left + sz.cx + st.px(4)
            } else {
                tr.right + st.px(2)
            };
            let glyph = match st.sort_dir {
                SortDir::Asc => GLYPH_CHEVRON_UP,
                SortDir::Desc => GLYPH_CHEVRON_DOWN,
            };
            draw_glyph(
                hdc,
                glyph,
                RECT::new(ax, rect.top, ax + st.px(14), rect.bottom),
                st.fonts.icon_xs,
                C_ACCENT,
            );
        }
        st.hits.push(HitZone {
            rect,
            id: HitId::ColHeader(col),
        });
    }

    draw_line(
        hdc,
        card.left + st.px(10),
        card.top + header_h,
        card.right - st.px(10),
        card.top + header_h,
        C_HAIRLINE,
        1,
    );

    // Rows region (grouped: Aplikacje / Procesy w tle with real icons & expand chevrons)
    let body_rect = RECT::new(card.left + 1, card.top + header_h + 1, card.right - 1, card.bottom - 1);
    let row_h = st.px(32);
    let total_rows = st.grouped_rows.len();
    let total_h = total_rows as i32 * row_h;
    st.proc_table_rect = body_rect;
    st.proc_max_scroll = (total_h - body_rect.h()).max(0);
    st.proc_scroll = st.proc_scroll.clamp(0, st.proc_max_scroll);

    let saved = SaveDC(hdc);
    IntersectClipRect(hdc, body_rect.left, body_rect.top, body_rect.right, body_rect.bottom);

    let first_idx = (st.proc_scroll / row_h).max(0) as usize;
    let vis_count = (body_rect.h() / row_h + 2) as usize;
    let end_idx = (first_idx + vis_count).min(total_rows);

    if total_rows == 0 {
        draw_text(
            hdc,
            "Brak pasujących procesów",
            body_rect,
            st.fonts.body,
            C_TEXT_MUTED,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }

    let icon_sz = st.px(16);
    let chev_w = st.px(20);
    let rows_slice = st.grouped_rows[first_idx..end_idx].to_vec();
    for (offset, row) in rows_slice.iter().enumerate() {
        let i = first_idx + offset;
        let ry = body_rect.top + i as i32 * row_h - st.proc_scroll;
        let row_r = RECT::new(body_rect.left, ry, col_right + st.px(2), ry + row_h);
        let vis_top = ry.max(body_rect.top);
        let vis_bot = (ry + row_h).min(body_rect.bottom);

        match row {
            tm_groups::GroupedRow::SectionHeader { title, count, .. } => {
                fill_rect_color(
                    hdc,
                    RECT::new(row_r.left + st.px(2), ry, col_right + st.px(2), ry + row_h),
                    C_CARD_HEADER,
                );
                let label = format!("{} ({})", title, count);
                draw_text(
                    hdc,
                    &label,
                    RECT::new(name_left, ry, col_right - st.px(8), ry + row_h),
                    st.fonts.small_bold,
                    C_TEXT_SEC,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                draw_line(
                    hdc,
                    name_left,
                    ry + row_h - 1,
                    col_right - st.px(6),
                    ry + row_h - 1,
                    C_HAIRLINE,
                    1,
                );
            }
            tm_groups::GroupedRow::Group {
                name,
                count,
                rep_pid,
                total_ram_bytes,
                expanded,
                ..
            } => {
                let selected = st.selected_pid == Some(*rep_pid);
                let hovered = st.hover == HitId::ProcRow(i) || st.hover == HitId::ProcChevron(i);
                let pill_r = RECT::new(
                    row_r.left + st.px(6),
                    row_r.top + st.px(2),
                    row_r.right - st.px(2),
                    row_r.bottom - st.px(2),
                );
                if selected {
                    draw_round_rect(hdc, pill_r, st.px(6), C_ROW_SELECTED, Some(C_ROW_SELECTED_BORDER));
                    draw_round_rect(
                        hdc,
                        RECT::new(
                            pill_r.left + st.px(2),
                            pill_r.top + st.px(6),
                            pill_r.left + st.px(5),
                            pill_r.bottom - st.px(6),
                        ),
                        st.px(3),
                        C_ACCENT,
                        None,
                    );
                } else if hovered {
                    draw_round_rect(hdc, pill_r, st.px(6), C_HOVER, None);
                } else if i % 2 == 1 {
                    fill_rect_color(
                        hdc,
                        RECT::new(row_r.left + st.px(4), row_r.top, row_r.right, row_r.bottom),
                        C_CARD_ALT,
                    );
                }

                // Soft Win11 Task Manager heat-map shading on RAM column
                let heat = ram_heat_alpha(*total_ram_bytes);
                if heat > 0 {
                    let (base, eff_alpha) = if selected {
                        (C_ROW_SELECTED, (heat * 2) / 3)
                    } else if hovered {
                        (C_HOVER, heat)
                    } else if i % 2 == 1 {
                        (C_CARD_ALT, heat)
                    } else {
                        (C_CARD, heat)
                    };
                    let cell_bg = lerp_rgb(base, C_ACCENT_WARM, eff_alpha);
                    let cell_r = RECT::new(
                        ram_left + st.px(6),
                        ry + st.px(4),
                        col_right - st.px(4),
                        ry + row_h - st.px(4),
                    );
                    draw_round_rect(hdc, cell_r, st.px(4), cell_bg, None);
                }

                // Expand/collapse chevron for multi-process groups
                let chev_l = name_left - st.px(6);
                if *count > 1 {
                    let chev_r = RECT::new(chev_l, ry, chev_l + chev_w, ry + row_h);
                    let chev_glyph = if *expanded {
                        GLYPH_CHEVRON_DOWN
                    } else {
                        GLYPH_CHEVRON_RIGHT
                    };
                    let chev_col = if st.hover == HitId::ProcChevron(i) {
                        C_TEXT
                    } else {
                        C_TEXT_SEC
                    };
                    draw_glyph(hdc, chev_glyph, chev_r, st.fonts.icon_xs, chev_col);
                    if vis_bot > vis_top {
                        st.hits.push(HitZone {
                            rect: RECT::new(chev_r.left, vis_top, chev_r.right, vis_bot),
                            id: HitId::ProcChevron(i),
                        });
                    }
                }

                // Real process icon
                let icon_x = chev_l + chev_w + st.px(2);
                let icon_y = ry + (row_h - icon_sz) / 2;
                if let Some(hicon) = st.icon_cache.get_icon_for_pid(*rep_pid) {
                    tm_icons::draw_icon(hdc as isize, hicon, icon_x, icon_y, icon_sz);
                }

                let label = tm_groups::format_group_label(name, *count);
                let text_l = icon_x + icon_sz + st.px(8);
                let name_color = if is_protected_pid(*rep_pid) {
                    C_TEXT_SEC
                } else {
                    C_TEXT
                };
                draw_text(
                    hdc,
                    &label,
                    RECT::new(text_l, ry, pid_left - st.px(8), ry + row_h),
                    if selected { st.fonts.body_bold } else { st.fonts.body },
                    name_color,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                draw_text(
                    hdc,
                    &rep_pid.to_string(),
                    RECT::new(pid_left, ry, ram_left - st.px(18), ry + row_h),
                    st.fonts.body,
                    C_TEXT_SEC,
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                );
                draw_text(
                    hdc,
                    &format_bytes(*total_ram_bytes),
                    RECT::new(ram_left, ry, col_right - st.px(14), ry + row_h),
                    if selected { st.fonts.body_bold } else { st.fonts.body },
                    if *total_ram_bytes >= 512 * 1024 * 1024 {
                        C_ACCENT_WARM
                    } else {
                        C_TEXT
                    },
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                );

                if !selected {
                    draw_line(
                        hdc,
                        name_left,
                        ry + row_h - 1,
                        col_right - st.px(6),
                        ry + row_h - 1,
                        C_HAIRLINE,
                        1,
                    );
                }

                if vis_bot > vis_top {
                    let row_hit_l = if *count > 1 { chev_l + chev_w } else { row_r.left };
                    st.hits.push(HitZone {
                        rect: RECT::new(row_hit_l, vis_top, row_r.right, vis_bot),
                        id: HitId::ProcRow(i),
                    });
                }
            }
            tm_groups::GroupedRow::Child {
                pid,
                name,
                ram_bytes,
                ..
            } => {
                let selected = st.selected_pid == Some(*pid);
                let hovered = st.hover == HitId::ProcRow(i);
                let pill_r = RECT::new(
                    row_r.left + st.px(18),
                    row_r.top + st.px(2),
                    row_r.right - st.px(2),
                    row_r.bottom - st.px(2),
                );
                if selected {
                    draw_round_rect(hdc, pill_r, st.px(6), C_ROW_SELECTED, Some(C_ROW_SELECTED_BORDER));
                } else if hovered {
                    draw_round_rect(hdc, pill_r, st.px(6), C_HOVER, None);
                }

                // Subtle tree indent guide
                let guide_x = name_left + st.px(6);
                draw_line(hdc, guide_x, ry, guide_x, ry + row_h, C_BORDER, 1);

                let heat = ram_heat_alpha(*ram_bytes);
                if heat > 0 {
                    let base = if selected {
                        C_ROW_SELECTED
                    } else if hovered {
                        C_HOVER
                    } else {
                        C_CARD
                    };
                    let eff = if selected { (heat * 2) / 3 } else { heat };
                    let cell_bg = lerp_rgb(base, C_ACCENT_WARM, eff);
                    let cell_r = RECT::new(
                        ram_left + st.px(6),
                        ry + st.px(4),
                        col_right - st.px(4),
                        ry + row_h - st.px(4),
                    );
                    draw_round_rect(hdc, cell_r, st.px(4), cell_bg, None);
                }

                let icon_x = name_left + chev_w + st.px(12);
                let icon_y = ry + (row_h - icon_sz) / 2;
                if let Some(hicon) = st.icon_cache.get_icon_for_pid(*pid) {
                    tm_icons::draw_icon(hdc as isize, hicon, icon_x, icon_y, icon_sz);
                }

                let text_l = icon_x + icon_sz + st.px(8);
                draw_text(
                    hdc,
                    name,
                    RECT::new(text_l, ry, pid_left - st.px(8), ry + row_h),
                    if selected { st.fonts.body_bold } else { st.fonts.body },
                    C_TEXT_SEC,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                draw_text(
                    hdc,
                    &pid.to_string(),
                    RECT::new(pid_left, ry, ram_left - st.px(18), ry + row_h),
                    st.fonts.body,
                    C_TEXT_MUTED,
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                );
                draw_text(
                    hdc,
                    &format_bytes(*ram_bytes),
                    RECT::new(ram_left, ry, col_right - st.px(14), ry + row_h),
                    if selected { st.fonts.body_bold } else { st.fonts.body },
                    if *ram_bytes >= 512 * 1024 * 1024 {
                        C_ACCENT_WARM
                    } else {
                        C_TEXT_SEC
                    },
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                );

                if vis_bot > vis_top {
                    st.hits.push(HitZone {
                        rect: RECT::new(row_r.left, vis_top, row_r.right, vis_bot),
                        id: HitId::ProcRow(i),
                    });
                }
            }
        }
    }
    RestoreDC(hdc, saved);

    // Sleek rounded scrollbar
    st.proc_thumb_rect = RECT::default();
    if st.proc_max_scroll > 0 {
        let track = RECT::new(card.right - scroll_w - st.px(3), body_rect.top + st.px(4), card.right - st.px(3), body_rect.bottom - st.px(4));
        draw_round_rect(hdc, track, scroll_w, C_SCROLL_TRACK, None);
        let thumb_h = ((track.h() as f32 * body_rect.h() as f32 / total_h as f32).round() as i32)
            .max(st.px(32))
            .min(track.h());
        let avail = (track.h() - thumb_h).max(1);
        let thumb_y = track.top + (avail as f32 * st.proc_scroll as f32 / st.proc_max_scroll as f32).round() as i32;
        let thumb = RECT::new(track.left, thumb_y, track.right, thumb_y + thumb_h);
        let tcolor = if st.hover == HitId::ProcScrollThumb || (st.dragging_scroll && !st.drag_scroll_is_auto) {
            C_SCROLL_THUMB_HOVER
        } else {
            C_SCROLL_THUMB
        };
        draw_round_rect(hdc, thumb, scroll_w, tcolor, None);
        st.proc_thumb_rect = thumb;
        st.hits.push(HitZone { rect: track, id: HitId::ProcScrollTrack });
        st.hits.push(HitZone { rect: thumb, id: HitId::ProcScrollThumb });
    }

    // Bottom action bar
    let foot_top = area.bottom - footer_h;
    let btn_h = st.px(36);
    let btn_y = foot_top + (footer_h - btn_h) / 2;

    if let Some(pid) = st.confirm_kill_pid {
        let pname = st
            .view_procs
            .iter()
            .find(|p| p.pid == pid)
            .map(|p| p.name.as_str())
            .unwrap_or("proces");
        let cancel_w = st.px(88);
        let confirm_w = st.px(110);
        let cancel_r = RECT::new(right - cancel_w, btn_y, right, btn_y + btn_h);
        let confirm_r = RECT::new(cancel_r.left - st.px(8) - confirm_w, btn_y, cancel_r.left - st.px(8), btn_y + btn_h);

        let prompt = format!("Zakończyć „{}” (PID {})?", pname, pid);
        draw_text(
            hdc,
            &prompt,
            RECT::new(left, foot_top, confirm_r.left - st.px(12), area.bottom),
            st.fonts.body_bold,
            C_ACCENT_WARM,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        let c_bg = if st.hover == HitId::ConfirmKillBtn { C_DANGER_HOVER } else { C_DANGER };
        draw_round_rect(hdc, confirm_r, st.px(7), c_bg, None);
        draw_text(
            hdc,
            "Potwierdź",
            confirm_r,
            st.fonts.body_bold,
            C_WHITE,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        let x_bg = if st.hover == HitId::CancelKillBtn { C_HOVER } else { C_CARD };
        draw_round_rect(hdc, cancel_r, st.px(7), x_bg, Some(C_BORDER_LIGHT));
        draw_text(
            hdc,
            "Anuluj",
            cancel_r,
            st.fonts.body,
            C_TEXT,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        st.hits.push(HitZone { rect: confirm_r, id: HitId::ConfirmKillBtn });
        st.hits.push(HitZone { rect: cancel_r, id: HitId::CancelKillBtn });
    } else {
        let btn_w = st.px(164);
        let btn_r = RECT::new(right - btn_w, btn_y, right, btn_y + btn_h);

        let (can_kill, info_text, info_color) = if !st.status_msg.is_empty() {
            let sel_ok = st.selected_proc().map(|p| !is_protected_pid(p.pid)).unwrap_or(false);
            (sel_ok, st.status_msg.clone(), if st.status_ok { C_OK } else { C_DANGER_HOVER })
        } else if let Some(p) = st.selected_proc() {
            if is_protected_pid(p.pid) {
                (false, format!("{} (PID {}) — proces systemowy (chroniony)", p.name, p.pid), C_TEXT_MUTED)
            } else {
                (true, format!("Wybrano: {} (PID {} · {})", p.name, p.pid, format_bytes(p.ram_bytes)), C_TEXT_SEC)
            }
        } else {
            (false, "Wybierz proces, aby zakończyć zadanie".to_string(), C_TEXT_MUTED)
        };

        draw_text(
            hdc,
            &info_text,
            RECT::new(left, foot_top, btn_r.left - st.px(12), area.bottom),
            st.fonts.body,
            info_color,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        let btn_bg = if !can_kill {
            C_CARD
        } else if st.hover == HitId::EndTaskBtn {
            C_ACCENT_HOVER
        } else {
            C_ACCENT
        };
        let btn_border = if can_kill { None } else { Some(C_BORDER) };
        let btn_fg = if can_kill { C_WHITE } else { C_TEXT_MUTED };
        draw_round_rect(hdc, btn_r, st.px(8), btn_bg, btn_border);
        draw_glyph(
            hdc,
            GLYPH_CANCEL,
            RECT::new(btn_r.left + st.px(12), btn_r.top, btn_r.left + st.px(32), btn_r.bottom),
            st.fonts.icon_xs,
            btn_fg,
        );
        draw_text(
            hdc,
            "Zakończ zadanie",
            RECT::new(btn_r.left + st.px(30), btn_r.top, btn_r.right - st.px(10), btn_r.bottom),
            st.fonts.body_bold,
            btn_fg,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        if can_kill {
            st.hits.push(HitZone { rect: btn_r, id: HitId::EndTaskBtn });
        }
    }
}

unsafe fn render_sparkline(
    hdc: HDC,
    plot: RECT,
    history: &[f32],
    stroke: u32,
    fill: u32,
    line_w: i32,
) {
    // High-contrast recessed dark background + crisp grid
    fill_rect_color(hdc, plot, C_PLOT_BG);
    for step in 1..4 {
        let gy = plot.top + (plot.h() * step) / 4;
        let gc = if step == 2 { C_GRID_MAJOR } else { C_GRID };
        draw_line(hdc, plot.left, gy, plot.right, gy, gc, 1);
    }
    for step in 1..6 {
        let gx = plot.left + (plot.w() * step) / 6;
        draw_line(hdc, gx, plot.top, gx, plot.bottom, C_GRID, 1);
    }

    if history.is_empty() {
        let pen = CreatePen(PS_SOLID, 1, C_BORDER);
        let op = SelectObject(hdc, pen as HGDIOBJ);
        let ob = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        Rectangle(hdc, plot.left, plot.top, plot.right, plot.bottom);
        SelectObject(hdc, ob);
        SelectObject(hdc, op);
        DeleteObject(pen as HGDIOBJ);
        return;
    }

    let n = HISTORY_LEN.max(2);
    let offset = n.saturating_sub(history.len());
    let mut pts: Vec<POINT> = Vec::with_capacity(history.len() + 2);
    let mut line_pts: Vec<POINT> = Vec::with_capacity(history.len());

    let pw = (plot.w() - 2).max(1) as f32;
    let ph = (plot.h() - 4).max(1) as f32;

    for (i, &v) in history.iter().enumerate() {
        let slot = offset + i;
        let x = plot.left + 1 + (pw * slot as f32 / (n - 1) as f32).round() as i32;
        let y = plot.bottom - 2 - (ph * v.clamp(0.0, 100.0) / 100.0).round() as i32;
        line_pts.push(POINT { x, y });
    }

    if let (Some(first), Some(last)) = (line_pts.first(), line_pts.last()) {
        pts.push(POINT { x: first.x, y: plot.bottom - 1 });
        pts.extend_from_slice(&line_pts);
        pts.push(POINT { x: last.x, y: plot.bottom - 1 });

        let br = CreateSolidBrush(fill);
        let null_pen = CreatePen(PS_NULL, 0, 0);
        let ob = SelectObject(hdc, br as HGDIOBJ);
        let op = SelectObject(hdc, null_pen as HGDIOBJ);
        Polygon(hdc, pts.as_ptr(), pts.len() as i32);
        SelectObject(hdc, ob);
        SelectObject(hdc, op);
        DeleteObject(br as HGDIOBJ);
        DeleteObject(null_pen as HGDIOBJ);

        if line_pts.len() >= 2 {
            let lb = LOGBRUSH {
                lb_style: BS_SOLID,
                lb_color: stroke,
                lb_hatch: 0,
            };
            let pen = ExtCreatePen(
                PS_GEOMETRIC | PS_SOLID as u32 | PS_ENDCAP_ROUND | PS_JOIN_ROUND,
                line_w.max(1) as u32,
                &lb,
                0,
                null(),
            );
            let op = SelectObject(hdc, pen as HGDIOBJ);
            Polyline(hdc, line_pts.as_ptr(), line_pts.len() as i32);
            SelectObject(hdc, op);
            DeleteObject(pen as HGDIOBJ);
        }

        // Latest sample dot (only draw on larger plots so mini sparklines stay uncluttered)
        if plot.w() >= 120 {
            let r = (line_w + 2).max(4);
            let br2 = CreateSolidBrush(stroke);
            let pen2 = CreatePen(PS_SOLID, 1, C_WHITE);
            let ob2 = SelectObject(hdc, br2 as HGDIOBJ);
            let op2 = SelectObject(hdc, pen2 as HGDIOBJ);
            Ellipse(hdc, last.x - r, last.y - r, last.x + r, last.y + r);
            SelectObject(hdc, ob2);
            SelectObject(hdc, op2);
            DeleteObject(br2 as HGDIOBJ);
            DeleteObject(pen2 as HGDIOBJ);
        }
    }

    // Crisp outer plot hairline border
    let pen = CreatePen(PS_SOLID, 1, C_BORDER_LIGHT);
    let op = SelectObject(hdc, pen as HGDIOBJ);
    let ob = SelectObject(hdc, GetStockObject(NULL_BRUSH));
    Rectangle(hdc, plot.left, plot.top, plot.right, plot.bottom);
    SelectObject(hdc, ob);
    SelectObject(hdc, op);
    DeleteObject(pen as HGDIOBJ);
}

unsafe fn render_performance_tab(hdc: HDC, st: &mut AppState, area: RECT) {
    let pad = st.px(20);
    let left = area.left + pad;
    let right = area.right - pad;
    let top = area.top + st.px(18);
    let gap = st.px(14);
    let cp = st.px(16);

    draw_text(
        hdc,
        "Wydajność",
        RECT::new(left, top, right, top + st.px(32)),
        st.fonts.title,
        C_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    let sub = format!(
        "Czas pracy: {} · {} wątków logicznych · {} procesów",
        format_uptime(st.uptime_secs),
        st.cpu_cores,
        st.all_procs.len()
    );
    draw_text(
        hdc,
        &sub,
        RECT::new(left, top + st.px(32), right, top + st.px(52)),
        st.fonts.small,
        C_TEXT_SEC,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    // Win11-style left sub-rail with mini sparkline cards
    let body_top = top + st.px(64);
    let body_bottom = area.bottom - st.px(18);
    let rail_w = st.px(196);
    let rail_r = RECT::new(left, body_top, left + rail_w, body_bottom);
    let mut ry = rail_r.top;
    let mini_h = st.px(64);
    let mini_gap = st.px(8);

    // Mini CPU card
    let draw_mini = |hdc: HDC,
                     st: &mut AppState,
                     r: RECT,
                     metric: PerfMetric,
                     title: &str,
                     val: &str,
                     history: Option<&[f32]>,
                     drive_frac: Option<f32>,
                     accent: u32,
                     soft: u32| {
        let active = st.perf_sel == metric;
        let hovered = st.hover == HitId::PerfItem(metric);
        let bg = if active {
            C_NAV_ACTIVE
        } else if hovered {
            C_HOVER
        } else {
            C_CARD
        };
        let border = if active { C_ACCENT } else { C_BORDER };
        draw_round_rect(hdc, r, st.px(8), bg, Some(border));

        let plot_sz = st.px(48);
        let plot_r = RECT::new(r.left + st.px(8), r.top + st.px(8), r.left + st.px(8) + plot_sz, r.bottom - st.px(8));
        if let Some(h) = history {
            render_sparkline(hdc, plot_r, h, accent, soft, 1);
        } else if let Some(frac) = drive_frac {
            fill_rect_color(hdc, plot_r, C_BG);
            let f = frac.clamp(0.0, 1.0);
            let fh = ((plot_r.h() - 2) as f32 * f).round() as i32;
            if fh > 0 {
                fill_rect_color(hdc, RECT::new(plot_r.left + 1, plot_r.bottom - 1 - fh, plot_r.right - 1, plot_r.bottom - 1), soft);
                draw_line(hdc, plot_r.left + 1, plot_r.bottom - 1 - fh, plot_r.right - 1, plot_r.bottom - 1 - fh, accent, 2);
            }
            let pen = CreatePen(PS_SOLID, 1, C_BORDER);
            let op = SelectObject(hdc, pen as HGDIOBJ);
            let ob = SelectObject(hdc, GetStockObject(NULL_BRUSH));
            Rectangle(hdc, plot_r.left, plot_r.top, plot_r.right, plot_r.bottom);
            SelectObject(hdc, ob);
            SelectObject(hdc, op);
            DeleteObject(pen as HGDIOBJ);
        }

        let tx = plot_r.right + st.px(10);
        draw_text(
            hdc,
            title,
            RECT::new(tx, r.top + st.px(10), r.right - st.px(8), r.top + st.px(30)),
            st.fonts.body_bold,
            C_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        draw_text(
            hdc,
            val,
            RECT::new(tx, r.top + st.px(30), r.right - st.px(8), r.bottom - st.px(10)),
            st.fonts.small,
            if active { accent } else { C_TEXT_SEC },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        st.hits.push(HitZone {
            rect: r,
            id: HitId::PerfItem(metric),
        });
    };

    let cpu_hist_clone = st.cpu_history.clone();
    draw_mini(
        hdc,
        st,
        RECT::new(rail_r.left, ry, rail_r.right, ry + mini_h),
        PerfMetric::Cpu,
        "CPU",
        &format!("{:.0}%", st.cpu_pct),
        Some(&cpu_hist_clone),
        None,
        C_ACCENT,
        C_ACCENT_SOFT,
    );
    ry += mini_h + mini_gap;

    let ram_hist_clone = st.ram_history.clone();
    let ram_mini_val = format!("{}/{} GB ({:.0}%)", (st.ram_used as f64 / (1024.0 * 1024.0 * 1024.0)).round() as u64, (st.ram_total as f64 / (1024.0 * 1024.0 * 1024.0)).round() as u64, st.ram_pct);
    draw_mini(
        hdc,
        st,
        RECT::new(rail_r.left, ry, rail_r.right, ry + mini_h),
        PerfMetric::Ram,
        "Pamięć",
        &ram_mini_val,
        Some(&ram_hist_clone),
        None,
        C_ACCENT_WARM,
        C_ACCENT_WARM_SOFT,
    );
    ry += mini_h + mini_gap;

    let drives_snap = st.drives.clone();
    for (idx, d) in drives_snap.iter().enumerate() {
        if ry + mini_h > rail_r.bottom {
            break;
        }
        let used = d.total_bytes.saturating_sub(d.free_bytes);
        let frac = if d.total_bytes > 0 {
            used as f32 / d.total_bytes as f32
        } else {
            0.0
        };
        let label = format!("Dysk {}:", d.letter);
        let val = format!("{:.0}% zajęte", frac * 100.0);
        let accent = if frac >= 0.9 { C_DANGER_HOVER } else { C_ACCENT };
        draw_mini(
            hdc,
            st,
            RECT::new(rail_r.left, ry, rail_r.right, ry + mini_h),
            PerfMetric::Drive(idx),
            &label,
            &val,
            None,
            Some(frac),
            accent,
            lerp_rgb(C_CARD, accent, 46),
        );
        ry += mini_h + mini_gap;
    }

    // Clamp selection if drive list shrunk
    if let PerfMetric::Drive(i) = st.perf_sel {
        if i >= st.drives.len() {
            st.perf_sel = PerfMetric::Cpu;
        }
    }

    // Right main detail panel
    let detail = RECT::new(rail_r.right + gap, body_top, right, body_bottom);
    draw_round_rect(hdc, detail, st.px(12), C_CARD, Some(C_BORDER));

    let draw_stat = |hdc: HDC, x: i32, y: i32, w: i32, label: &str, value: &str, color: u32| {
        draw_text(
            hdc,
            label,
            RECT::new(x, y, x + w, y + st.px(18)),
            st.fonts.small,
            C_TEXT_SEC,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            hdc,
            value,
            RECT::new(x, y + st.px(18), x + w, y + st.px(44)),
            st.fonts.body_bold,
            color,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    };

    let stats_h = st.px(136);
    let plot_r = RECT::new(
        detail.left + cp,
        detail.top + st.px(66),
        detail.right - cp,
        (detail.bottom - stats_h).max(detail.top + st.px(120)),
    );
    let st_top = plot_r.bottom + st.px(18);
    let st_col_w = (detail.w() - cp * 2 - gap) / 2;
    let c1 = detail.left + cp;
    let c2 = c1 + st_col_w + gap;

    match st.perf_sel {
        PerfMetric::Cpu => {
            draw_text(hdc, "CPU", RECT::new(detail.left + cp, detail.top + st.px(14), detail.right - cp, detail.top + st.px(38)), st.fonts.title, C_TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            draw_text(hdc, &format!("{:.1}%", st.cpu_pct), RECT::new(detail.left + cp, detail.top + st.px(14), detail.right - cp, detail.top + st.px(46)), st.fonts.big_num, C_ACCENT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
            draw_text(hdc, "Wykorzystanie — ostatnie 60 sekund", RECT::new(detail.left + cp, detail.top + st.px(40), detail.right - cp, detail.top + st.px(58)), st.fonts.small, C_TEXT_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            render_sparkline(hdc, plot_r, &st.cpu_history, C_ACCENT, C_ACCENT_SOFT, st.px(2).max(2));

            draw_stat(hdc, c1, st_top, st_col_w, "Wykorzystanie", &format!("{:.1}%", st.cpu_pct), C_ACCENT);
            draw_stat(hdc, c2, st_top, st_col_w, "Procesy", &st.all_procs.len().to_string(), C_TEXT);
            draw_stat(hdc, c1, st_top + st.px(46), st_col_w, "Wątki", &st.total_threads.to_string(), C_TEXT);
            draw_stat(hdc, c2, st_top + st.px(46), st_col_w, "Dojścia", &st.total_handles.to_string(), C_TEXT);
            draw_stat(hdc, c1, st_top + st.px(92), st_col_w, "Czas pracy", &format_uptime(st.uptime_secs), C_TEXT);
            draw_stat(hdc, c2, st_top + st.px(92), st_col_w, "Procesory logiczne", &st.cpu_cores.to_string(), C_TEXT);
        }
        PerfMetric::Ram => {
            draw_text(hdc, "Pamięć (RAM)", RECT::new(detail.left + cp, detail.top + st.px(14), detail.right - cp, detail.top + st.px(38)), st.fonts.title, C_TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            draw_text(hdc, &format!("{:.1}%", st.ram_pct), RECT::new(detail.left + cp, detail.top + st.px(14), detail.right - cp, detail.top + st.px(46)), st.fonts.big_num, C_ACCENT_WARM, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
            draw_text(hdc, "Użycie pamięci fizycznej — ostatnie 60 sekund", RECT::new(detail.left + cp, detail.top + st.px(40), detail.right - cp, detail.top + st.px(58)), st.fonts.small, C_TEXT_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            render_sparkline(hdc, plot_r, &st.ram_history, C_ACCENT_WARM, C_ACCENT_WARM_SOFT, st.px(2).max(2));

            let avail = st.ram_total.saturating_sub(st.ram_used);
            draw_stat(hdc, c1, st_top, st_col_w, "W użyciu", &format_gb(st.ram_used), C_ACCENT_WARM);
            draw_stat(hdc, c2, st_top, st_col_w, "Dostępna", &format_gb(avail), C_TEXT);
            draw_stat(hdc, c1, st_top + st.px(46), st_col_w, "Zainstalowana", &format_gb(st.ram_total), C_TEXT);
            draw_stat(hdc, c2, st_top + st.px(46), st_col_w, "Wykorzystanie", &format!("{:.1}%", st.ram_pct), C_TEXT);
            draw_stat(hdc, c1, st_top + st.px(92), st_col_w, "Procesy", &st.all_procs.len().to_string(), C_TEXT);
            draw_stat(hdc, c2, st_top + st.px(92), st_col_w, "Czas pracy", &format_uptime(st.uptime_secs), C_TEXT);
        }
        PerfMetric::Drive(idx) => {
            if let Some(d) = st.drives.get(idx) {
                let used = d.total_bytes.saturating_sub(d.free_bytes);
                let frac = if d.total_bytes > 0 { used as f32 / d.total_bytes as f32 } else { 0.0 };
                let accent = if frac >= 0.9 { C_DANGER_HOVER } else { C_ACCENT };
                let title = if d.label.is_empty() {
                    format!("Dysk ({}:)", d.letter)
                } else {
                    format!("{} ({}:)", d.label, d.letter)
                };
                draw_text(hdc, &title, RECT::new(detail.left + cp, detail.top + st.px(14), detail.right - cp, detail.top + st.px(38)), st.fonts.title, C_TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                draw_text(hdc, &format!("{:.0}%", frac * 100.0), RECT::new(detail.left + cp, detail.top + st.px(14), detail.right - cp, detail.top + st.px(46)), st.fonts.big_num, accent, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
                draw_text(hdc, &format!("System plików: {}", d.fs_name), RECT::new(detail.left + cp, detail.top + st.px(40), detail.right - cp, detail.top + st.px(58)), st.fonts.small, C_TEXT_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

                // Clean usage bar visualization inside plot area
                fill_rect_color(hdc, plot_r, C_BG);
                let bar_h = st.px(26);
                let bar_y = (plot_r.top + plot_r.bottom - bar_h) / 2;
                let bar_r = RECT::new(plot_r.left + st.px(24), bar_y, plot_r.right - st.px(24), bar_y + bar_h);
                draw_progress_bar(hdc, bar_r, frac, accent);
                draw_text(
                    hdc,
                    &format!("Zajęte: {} / {} ({:.1}%)", format_gb(used), format_gb(d.total_bytes), frac * 100.0),
                    RECT::new(bar_r.left, bar_r.top - st.px(26), bar_r.right, bar_r.top - st.px(6)),
                    st.fonts.body_bold,
                    C_TEXT,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                draw_text(
                    hdc,
                    &format!("Wolne miejsce: {}", format_gb(d.free_bytes)),
                    RECT::new(bar_r.left, bar_r.bottom + st.px(8), bar_r.right, bar_r.bottom + st.px(28)),
                    st.fonts.small,
                    C_TEXT_SEC,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );

                draw_stat(hdc, c1, st_top, st_col_w, "Pojemność", &format_gb(d.total_bytes), C_TEXT);
                draw_stat(hdc, c2, st_top, st_col_w, "System plików", &d.fs_name, C_TEXT);
                draw_stat(hdc, c1, st_top + st.px(46), st_col_w, "Zajęte", &format_gb(used), accent);
                draw_stat(hdc, c2, st_top + st.px(46), st_col_w, "Wolne", &format_gb(d.free_bytes), C_OK);
            }
        }
    }
}

unsafe fn render_autostart_tab(hdc: HDC, st: &mut AppState, area: RECT) {
    let pad = st.px(20);
    let left = area.left + pad;
    let right = area.right - pad;
    let top = area.top + st.px(18);

    draw_text(
        hdc,
        "Autostart",
        RECT::new(left, top, right, top + st.px(32)),
        st.fonts.title,
        C_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    let sub = format!(
        "{} wpisów z rejestru HKCU / HKLM Run (tylko do odczytu)",
        st.autostart.len()
    );
    draw_text(
        hdc,
        &sub,
        RECT::new(left, top + st.px(32), right, top + st.px(52)),
        st.fonts.small,
        C_TEXT_SEC,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    let table_top = top + st.px(64);
    let footer_h = st.px(54);
    let card = RECT::new(left, table_top, right, area.bottom - footer_h - st.px(10));
    draw_round_rect(hdc, card, st.px(12), C_CARD, Some(C_BORDER));

    let header_h = st.px(38);
    let scroll_w = st.px(10);
    let col_right = card.right - scroll_w - st.px(8);
    let name_w = ((col_right - card.left) * 28 / 100).max(st.px(140));
    let src_w = st.px(78);
    let name_left = card.left + st.px(18);
    let src_left = card.left + name_w;
    let cmd_left = src_left + src_w + st.px(12);

    draw_text(
        hdc,
        "Nazwa",
        RECT::new(name_left, card.top + 1, src_left - st.px(8), card.top + header_h),
        st.fonts.small_bold,
        C_TEXT_SEC,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text(
        hdc,
        "Źródło",
        RECT::new(src_left, card.top + 1, src_left + src_w, card.top + header_h),
        st.fonts.small_bold,
        C_TEXT_SEC,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text(
        hdc,
        "Polecenie",
        RECT::new(cmd_left, card.top + 1, col_right - st.px(8), card.top + header_h),
        st.fonts.small_bold,
        C_TEXT_SEC,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    draw_line(
        hdc,
        card.left + st.px(10),
        card.top + header_h,
        card.right - st.px(10),
        card.top + header_h,
        C_HAIRLINE,
        1,
    );

    let body_rect = RECT::new(card.left + 1, card.top + header_h + 1, card.right - 1, card.bottom - 1);
    let row_h = st.px(36);
    let total_h = st.autostart.len() as i32 * row_h;
    st.auto_table_rect = body_rect;
    st.auto_max_scroll = (total_h - body_rect.h()).max(0);
    st.auto_scroll = st.auto_scroll.clamp(0, st.auto_max_scroll);

    let saved = SaveDC(hdc);
    IntersectClipRect(hdc, body_rect.left, body_rect.top, body_rect.right, body_rect.bottom);

    if st.autostart.is_empty() {
        draw_text(
            hdc,
            "Brak wpisów autostartu w HKCU/HKLM Run",
            body_rect,
            st.fonts.body,
            C_TEXT_MUTED,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }

    let first_idx = (st.auto_scroll / row_h).max(0) as usize;
    let vis_count = (body_rect.h() / row_h + 2) as usize;
    let end_idx = (first_idx + vis_count).min(st.autostart.len());

    for i in first_idx..end_idx {
        let e = &st.autostart[i];
        let ry = body_rect.top + i as i32 * row_h - st.auto_scroll;
        let row_r = RECT::new(body_rect.left, ry, col_right + st.px(2), ry + row_h);
        let selected = st.auto_selected == Some(i);
        let hovered = st.hover == HitId::AutoRow(i);

        let pill_r = RECT::new(
            row_r.left + st.px(6),
            row_r.top + st.px(2),
            row_r.right - st.px(2),
            row_r.bottom - st.px(2),
        );
        if selected {
            draw_round_rect(hdc, pill_r, st.px(8), C_ROW_SELECTED, Some(C_ROW_SELECTED_BORDER));
            draw_round_rect(
                hdc,
                RECT::new(
                    pill_r.left + st.px(3),
                    pill_r.top + st.px(6),
                    pill_r.left + st.px(6),
                    pill_r.bottom - st.px(6),
                ),
                st.px(3),
                C_ACCENT,
                None,
            );
        } else if hovered {
            draw_round_rect(hdc, pill_r, st.px(8), C_HOVER, None);
        } else if i % 2 == 1 {
            fill_rect_color(
                hdc,
                RECT::new(row_r.left + st.px(4), row_r.top, row_r.right, row_r.bottom),
                C_CARD_ALT,
            );
        }

        draw_text(
            hdc,
            &e.name,
            RECT::new(name_left, ry, src_left - st.px(10), ry + row_h),
            if selected { st.fonts.body_bold } else { st.fonts.body },
            C_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        let badge = RECT::new(src_left + st.px(8), ry + st.px(8), src_left + src_w - st.px(8), ry + row_h - st.px(8));
        let (bbg, bfg, bbd) = if e.source == "HKCU" {
            (C_BADGE_HKCU, C_BADGE_HKCU_FG, lerp_rgb(C_BADGE_HKCU, C_BADGE_HKCU_FG, 60))
        } else {
            (C_BADGE_HKLM, C_BADGE_HKLM_FG, lerp_rgb(C_BADGE_HKLM, C_BADGE_HKLM_FG, 60))
        };
        draw_round_rect(hdc, badge, st.px(6), bbg, Some(bbd));
        draw_text(
            hdc,
            e.source,
            badge,
            st.fonts.small_bold,
            bfg,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        draw_text(
            hdc,
            &e.command,
            RECT::new(cmd_left, ry, col_right - st.px(8), ry + row_h),
            st.fonts.mono,
            C_TEXT_SEC,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        let vis_top = ry.max(body_rect.top);
        let vis_bot = (ry + row_h).min(body_rect.bottom);
        if vis_bot > vis_top {
            st.hits.push(HitZone {
                rect: RECT::new(row_r.left, vis_top, row_r.right, vis_bot),
                id: HitId::AutoRow(i),
            });
        }
    }
    RestoreDC(hdc, saved);

    st.auto_thumb_rect = RECT::default();
    if st.auto_max_scroll > 0 {
        let track = RECT::new(card.right - scroll_w - st.px(2), body_rect.top + st.px(4), card.right - st.px(3), body_rect.bottom - st.px(4));
        draw_round_rect(hdc, track, st.px(4), C_SCROLL_TRACK, None);
        let thumb_h = ((track.h() as f32 * body_rect.h() as f32 / total_h as f32).round() as i32)
            .max(st.px(28))
            .min(track.h());
        let avail = (track.h() - thumb_h).max(1);
        let thumb_y = track.top + (avail as f32 * st.auto_scroll as f32 / st.auto_max_scroll as f32).round() as i32;
        let thumb = RECT::new(track.left, thumb_y, track.right, thumb_y + thumb_h);
        let tcolor = if st.hover == HitId::AutoScrollThumb || (st.dragging_scroll && st.drag_scroll_is_auto) {
            C_SCROLL_THUMB_HOVER
        } else {
            C_SCROLL_THUMB
        };
        draw_round_rect(hdc, thumb, st.px(4), tcolor, None);
        st.auto_thumb_rect = thumb;
        st.hits.push(HitZone { rect: track, id: HitId::AutoScrollTrack });
        st.hits.push(HitZone { rect: thumb, id: HitId::AutoScrollThumb });
    }

    // Bottom detail bar
    let foot_top = area.bottom - footer_h;
    let detail = if let Some(idx) = st.auto_selected {
        st.autostart
            .get(idx)
            .map(|e| format!("{}: {}", e.name, e.command))
            .unwrap_or_default()
    } else {
        "Kliknij wpis, aby zobaczyć pełne polecenie (lista tylko do odczytu)".to_string()
    };
    draw_text(
        hdc,
        &detail,
        RECT::new(left, foot_top, right, area.bottom),
        st.fonts.small,
        if st.auto_selected.is_some() { C_TEXT_SEC } else { C_TEXT_MUTED },
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
}

// ---------------------------------------------------------------------------
// Window Procedure & Lifecycle
// ---------------------------------------------------------------------------
static mut STATE: *mut AppState = null_mut();

unsafe fn apply_dwm_dark(hwnd: HWND) {
    let dark: i32 = 1;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &dark as *const _ as *const c_void,
        size_of::<i32>() as u32,
    );
    let corner: i32 = DWMWCP_ROUND;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const _ as *const c_void,
        size_of::<i32>() as u32,
    );
    let caption = C_BG;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_CAPTION_COLOR,
        &caption as *const _ as *const c_void,
        size_of::<u32>() as u32,
    );
    let border = C_BORDER;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_BORDER_COLOR,
        &border as *const _ as *const c_void,
        size_of::<u32>() as u32,
    );
    let text = C_TEXT;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_TEXT_COLOR,
        &text as *const _ as *const c_void,
        size_of::<u32>() as u32,
    );
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            apply_dwm_dark(hwnd);
            let (win_icon_big, win_icon_small) = tm_icons::load_taskmgr_window_icon();
            if let Some(hbig) = win_icon_big {
                SendMessageW(hwnd, WM_SETICON, ICON_BIG, hbig as LPARAM);
            }
            if let Some(hsm) = win_icon_small {
                SendMessageW(hwnd, WM_SETICON, ICON_SMALL, hsm as LPARAM);
            }
            let dpi = GetDpiForWindow(hwnd).max(96);
            let (idle, kernel, user) = get_system_times();
            let mut st = Box::new(AppState {
                hwnd,
                dpi,
                width: 980,
                height: 640,
                fonts: Fonts::create(dpi),
                tab: Tab::Processes,
                all_procs: Vec::new(),
                view_procs: Vec::new(),
                expanded_groups: HashSet::new(),
                grouped_rows: Vec::new(),
                icon_cache: tm_icons::ProcIconCache::new(),
                win_icon_big,
                win_icon_small,
                search: String::new(),
                search_focused: false,
                sort_col: SortColumn::Ram,
                sort_dir: SortDir::Desc,
                selected_pid: None,
                proc_scroll: 0,
                confirm_kill_pid: None,
                run_open: false,
                run_input: String::new(),
                status_msg: String::new(),
                status_ok: true,
                status_ticks: 0,
                perf_sel: PerfMetric::Cpu,
                prev_idle: idle,
                prev_kernel: kernel,
                prev_user: user,
                cpu_pct: 0.0,
                cpu_history: Vec::with_capacity(HISTORY_LEN),
                ram_used: 0,
                ram_total: 0,
                ram_pct: 0.0,
                ram_history: Vec::with_capacity(HISTORY_LEN),
                total_threads: 0,
                total_handles: 0,
                uptime_secs: 0,
                cpu_cores: get_cpu_cores(),
                drives: Vec::new(),
                autostart: collect_autostart(),
                auto_selected: None,
                auto_scroll: 0,
                hover: HitId::None,
                hits: Vec::with_capacity(64),
                tracking_mouse: false,
                dragging_scroll: false,
                drag_scroll_is_auto: false,
                drag_start_y: 0,
                drag_start_scroll: 0,
                proc_table_rect: RECT::default(),
                proc_max_scroll: 0,
                proc_thumb_rect: RECT::default(),
                auto_table_rect: RECT::default(),
                auto_max_scroll: 0,
                auto_thumb_rect: RECT::default(),
                buf_dc: null_mut(),
                buf_bmp: null_mut(),
                buf_old_bmp: null_mut(),
                buf_w: 0,
                buf_h: 0,
            });
            st.refresh_metrics(true);
            STATE = Box::into_raw(st);
            SetTimer(hwnd, TIMER_REFRESH, REFRESH_INTERVAL_MS, null_mut());
            0
        }
        WM_SIZE => {
            if !STATE.is_null() {
                let st = &mut *STATE;
                let cw = (lp & 0xFFFF) as i32;
                let ch = ((lp >> 16) & 0xFFFF) as i32;
                st.width = cw;
                st.height = ch;
                if cw > 0 && ch > 0 {
                    st.free_backbuffer();
                }
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_GETMINMAXINFO => {
            let mmi = &mut *(lp as *mut MINMAXINFO);
            let dpi = if !STATE.is_null() { (*STATE).dpi } else { 96 };
            let scale = dpi as f32 / 96.0;
            mmi.pt_min_track_size.x = (740.0 * scale) as i32;
            mmi.pt_min_track_size.y = (480.0 * scale) as i32;
            0
        }
        WM_DPICHANGED => {
            if !STATE.is_null() {
                let st = &mut *STATE;
                let new_dpi = (wp & 0xFFFF) as u32;
                if new_dpi > 0 && new_dpi != st.dpi {
                    st.dpi = new_dpi;
                    st.free_backbuffer();
                st.fonts.destroy();
                    st.fonts = Fonts::create(new_dpi);
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !STATE.is_null() {
                let st = &mut *STATE;
                let mut rc = RECT::default();
                GetClientRect(hwnd, &mut rc);
                let cw = rc.w().max(1);
                let ch = rc.h().max(1);
                st.width = cw;
                st.height = ch;

                st.ensure_backbuffer(hdc, cw, ch);
                if !st.buf_dc.is_null() {
                    render(st.buf_dc, st);
                    BitBlt(hdc, 0, 0, cw, ch, st.buf_dc, 0, 0, SRCCOPY);
                }
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_TIMER => {
            if wp == TIMER_REFRESH && !STATE.is_null() && IsIconic(hwnd) == 0 {
                let st = &mut *STATE;
                st.refresh_metrics(false);
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_MOUSEMOVE => {
            if !STATE.is_null() {
                let st = &mut *STATE;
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
                let x = (lp & 0xFFFF) as i16 as i32;
                let y = ((lp >> 16) & 0xFFFF) as i16 as i32;

                if st.dragging_scroll {
                    let dy = y - st.drag_start_y;
                    if !st.drag_scroll_is_auto {
                        let avail = (st.proc_table_rect.h() - st.proc_thumb_rect.h()).max(1);
                        let delta = (dy as f32 * st.proc_max_scroll as f32 / avail as f32).round() as i32;
                        st.proc_scroll = (st.drag_start_scroll + delta).clamp(0, st.proc_max_scroll);
                    } else {
                        let avail = (st.auto_table_rect.h() - st.auto_thumb_rect.h()).max(1);
                        let delta = (dy as f32 * st.auto_max_scroll as f32 / avail as f32).round() as i32;
                        st.auto_scroll = (st.drag_start_scroll + delta).clamp(0, st.auto_max_scroll);
                    }
                    InvalidateRect(hwnd, null(), 0);
                    return 0;
                }

                let new_hover = st.hit_test(x, y);
                let cursor_id = match new_hover {
                    HitId::SearchBox | HitId::RunInputBox => IDC_IBEAM,
                    HitId::Nav(_)
                    | HitId::SearchClear
                    | HitId::RunTaskBtn
                    | HitId::RunSubmitBtn
                    | HitId::RunCancelBtn
                    | HitId::PerfItem(_)
                    | HitId::ColHeader(_)
                    | HitId::ProcChevron(_)
                    | HitId::EndTaskBtn
                    | HitId::ConfirmKillBtn
                    | HitId::CancelKillBtn
                    | HitId::ProcScrollThumb
                    | HitId::AutoScrollThumb => IDC_HAND,
                    _ => IDC_ARROW,
                };
                SetCursor(LoadCursorW(null_mut(), cursor_id));

                if new_hover != st.hover {
                    st.hover = new_hover;
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if !STATE.is_null() {
                let st = &mut *STATE;
                st.tracking_mouse = false;
                if st.hover != HitId::None {
                    st.hover = HitId::None;
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            if !STATE.is_null() {
                let st = &mut *STATE;
                let x = (lp & 0xFFFF) as i16 as i32;
                let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
                let id = st.hit_test(x, y);
                st.handle_click(id, y);
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            if !STATE.is_null() {
                let st = &mut *STATE;
                if st.dragging_scroll {
                    st.dragging_scroll = false;
                    ReleaseCapture();
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_MOUSEWHEEL => {
            if !STATE.is_null() {
                let st = &mut *STATE;
                let delta = ((wp >> 16) & 0xFFFF) as i16 as i32;
                let step = st.px(32) * 3;
                match st.tab {
                    Tab::Processes => {
                        let d = if delta > 0 { -step } else { step };
                        st.proc_scroll = (st.proc_scroll + d).clamp(0, st.proc_max_scroll);
                        InvalidateRect(hwnd, null(), 0);
                    }
                    Tab::Autostart => {
                        let d = if delta > 0 { -step } else { step };
                        st.auto_scroll = (st.auto_scroll + d).clamp(0, st.auto_max_scroll);
                        InvalidateRect(hwnd, null(), 0);
                    }
                    Tab::Performance => {}
                }
            }
            0
        }
        WM_KEYDOWN => {
            if !STATE.is_null() {
                let st = &mut *STATE;
                match wp {
                    VK_ESCAPE => {
                        if st.confirm_kill_pid.is_some() {
                            st.confirm_kill_pid = None;
                            InvalidateRect(hwnd, null(), 0);
                        } else if st.run_open {
                            st.run_open = false;
                            st.run_input.clear();
                            InvalidateRect(hwnd, null(), 0);
                        } else {
                            DestroyWindow(hwnd);
                        }
                        return 0;
                    }
                    VK_BACK if st.tab == Tab::Processes && st.run_open => {
                        let ctrl = (GetKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
                        if ctrl {
                            st.run_input.clear();
                        } else {
                            st.run_input.pop();
                        }
                        InvalidateRect(hwnd, null(), 0);
                        return 0;
                    }
                    VK_BACK if st.tab == Tab::Processes && st.search_focused => {
                        let ctrl = (GetKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
                        if ctrl {
                            st.search.clear();
                        } else {
                            st.search.pop();
                        }
                        st.proc_scroll = 0;
                        st.rebuild_view_procs();
                        InvalidateRect(hwnd, null(), 0);
                        return 0;
                    }
                    VK_RETURN if st.tab == Tab::Processes && st.run_open => {
                        st.handle_click(HitId::RunSubmitBtn, 0);
                        InvalidateRect(hwnd, null(), 0);
                        return 0;
                    }
                    VK_RETURN if st.tab == Tab::Processes && st.confirm_kill_pid.is_some() => {
                        st.handle_click(HitId::ConfirmKillBtn, 0);
                        InvalidateRect(hwnd, null(), 0);
                        return 0;
                    }
                    VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT | VK_HOME | VK_END
                        if st.tab == Tab::Processes && !st.grouped_rows.is_empty() =>
                    {
                        let selectable: Vec<u32> = st
                            .grouped_rows
                            .iter()
                            .filter_map(|r| match r {
                                tm_groups::GroupedRow::Group { rep_pid, .. } => Some(*rep_pid),
                                tm_groups::GroupedRow::Child { pid, .. } => Some(*pid),
                                tm_groups::GroupedRow::SectionHeader { .. } => None,
                            })
                            .collect();
                        if !selectable.is_empty() {
                            let len = selectable.len();
                            let cur = st
                                .selected_pid
                                .and_then(|pid| selectable.iter().position(|&p| p == pid));
                            let next = match wp {
                                VK_UP => cur.map(|i| i.saturating_sub(1)).unwrap_or(0),
                                VK_DOWN => cur.map(|i| (i + 1).min(len - 1)).unwrap_or(0),
                                VK_PRIOR => cur.map(|i| i.saturating_sub(10)).unwrap_or(0),
                                VK_NEXT => cur.map(|i| (i + 10).min(len - 1)).unwrap_or(0),
                                VK_HOME => 0,
                                VK_END => len - 1,
                                _ => 0,
                            };
                            st.selected_pid = Some(selectable[next]);
                            st.confirm_kill_pid = None;
                            st.ensure_selected_visible();
                            InvalidateRect(hwnd, null(), 0);
                        }
                        return 0;
                    }
                    _ => {}
                }
            }
            0
        }
        WM_CHAR => {
            if !STATE.is_null() {
                let st = &mut *STATE;
                if st.tab == Tab::Processes && st.run_open {
                    if let Some(ch) = char::from_u32(wp as u32) {
                        if !ch.is_control() && st.run_input.len() < 160 {
                            st.run_input.push(ch);
                            InvalidateRect(hwnd, null(), 0);
                        }
                    }
                } else if st.tab == Tab::Processes && st.search_focused {
                    if let Some(ch) = char::from_u32(wp as u32) {
                        if !ch.is_control() && st.search.len() < 80 {
                            st.search.push(ch);
                            st.proc_scroll = 0;
                            st.rebuild_view_procs();
                            InvalidateRect(hwnd, null(), 0);
                        }
                    }
                }
            }
            0
        }
        WM_SETFOCUS | WM_KILLFOCUS => {
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_REFRESH);
            if !STATE.is_null() {
                let mut st = Box::from_raw(STATE);
                if let Some(hbig) = st.win_icon_big.take() {
                    DestroyIcon(hbig as HICON);
                }
                if let Some(hsm) = st.win_icon_small.take() {
                    DestroyIcon(hsm as HICON);
                }
                st.free_backbuffer();
                st.fonts.destroy();
                STATE = null_mut();
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

#[cfg(not(test))]
fn main() {
    unsafe {
        if SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) == 0 {
            SetProcessDPIAware();
        }
        let hinst = GetModuleHandleW(null());
        let cls_name = to_wide("FerrisTaskMgrWnd");
        let wc = WNDCLASSEXW {
            cb_size: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfn_wnd_proc: Some(wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinst,
            h_icon: null_mut(),
            h_cursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbr_background: null_mut(),
            lpsz_menu_name: null(),
            lpsz_class_name: cls_name.as_ptr(),
            h_icon_sm: null_mut(),
        };
        if RegisterClassExW(&wc) == 0 {
            return;
        }
        let title = to_wide("Ferris Task Manager");
        let w = 980;
        let h = 640;
        let sw = GetSystemMetrics(0);
        let sh = GetSystemMetrics(1);
        let x = if sw > w { (sw - w) / 2 } else { CW_USEDEFAULT };
        let y = if sh > h { (sh - h) / 2 } else { CW_USEDEFAULT };

        let hwnd = CreateWindowExW(
            0,
            cls_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            x,
            y,
            w,
            h,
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

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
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

    fn sample_procs() -> Vec<ProcessItem> {
        vec![
            ProcessItem {
                pid: 4,
                name: "System".into(),
                ram_bytes: 1024 * 1024,
                threads: 120,
            },
            ProcessItem {
                pid: 1200,
                name: "firefox.exe".into(),
                ram_bytes: 850 * 1024 * 1024,
                threads: 64,
            },
            ProcessItem {
                pid: 420,
                name: "Code.exe".into(),
                ram_bytes: 512 * 1024 * 1024,
                threads: 32,
            },
            ProcessItem {
                pid: 0,
                name: "System Idle Process".into(),
                ram_bytes: 0,
                threads: 16,
            },
            ProcessItem {
                pid: 3300,
                name: "ferris-bar.exe".into(),
                ram_bytes: 42 * 1024 * 1024,
                threads: 12,
            },
        ]
    }

    #[test]
    fn test_format_bytes_units() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(4096), "4 KB");
        assert_eq!(format_bytes(42 * 1024 * 1024 + 512 * 1024), "42.5 MB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.00 GB");
    }

    #[test]
    fn test_format_gb() {
        assert_eq!(format_gb(0), "0.0 GB");
        assert_eq!(format_gb(16 * 1024 * 1024 * 1024), "16.0 GB");
    }

    #[test]
    fn test_format_uptime() {
        assert_eq!(format_uptime(0), "00:00:00");
        assert_eq!(format_uptime(3661), "01:01:01");
        assert_eq!(format_uptime(90061), "1d 01:01:01");
    }

    #[test]
    fn test_calc_cpu_percent() {
        // 50% busy
        let p = calc_cpu_percent(100, 150, 50, 200, 250, 150);
        assert!((p - 50.0).abs() < 0.01);
        // 0% delta
        assert_eq!(calc_cpu_percent(100, 100, 100, 100, 100, 100), 0.0);
        // 100% busy
        assert!((calc_cpu_percent(100, 100, 100, 100, 160, 140) - 100.0).abs() < 0.01);
        // saturating when idle > total
        assert_eq!(calc_cpu_percent(0, 0, 0, 500, 100, 100), 0.0);
    }

    #[test]
    fn test_protected_pids() {
        assert!(is_protected_pid(0));
        assert!(is_protected_pid(4));
        assert!(!is_protected_pid(8));
        assert!(!is_protected_pid(1234));
    }

    #[test]
    fn test_filter_processes_by_name_and_pid() {
        let procs = sample_procs();
        assert_eq!(filter_processes(&procs, "").len(), 5);
        assert_eq!(filter_processes(&procs, "   ").len(), 5);
        let f_name = filter_processes(&procs, "FIRE");
        assert_eq!(f_name.len(), 1);
        assert_eq!(f_name[0].name, "firefox.exe");
        let f_pid = filter_processes(&procs, "420");
        assert_eq!(f_pid.len(), 1);
        assert_eq!(f_pid[0].pid, 420);
        assert!(filter_processes(&procs, "nonexistent").is_empty());
    }

    #[test]
    fn test_sort_processes_name() {
        let mut procs = sample_procs();
        sort_processes(&mut procs, SortColumn::Name, SortDir::Asc);
        let names: Vec<&str> = procs.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "Code.exe",
                "ferris-bar.exe",
                "firefox.exe",
                "System",
                "System Idle Process"
            ]
        );
        sort_processes(&mut procs, SortColumn::Name, SortDir::Desc);
        assert_eq!(procs[0].name, "System Idle Process");
    }

    #[test]
    fn test_sort_processes_pid() {
        let mut procs = sample_procs();
        sort_processes(&mut procs, SortColumn::Pid, SortDir::Asc);
        let pids: Vec<u32> = procs.iter().map(|p| p.pid).collect();
        assert_eq!(pids, vec![0, 4, 420, 1200, 3300]);
        sort_processes(&mut procs, SortColumn::Pid, SortDir::Desc);
        assert_eq!(procs[0].pid, 3300);
    }

    #[test]
    fn test_sort_processes_ram() {
        let mut procs = sample_procs();
        sort_processes(&mut procs, SortColumn::Ram, SortDir::Desc);
        assert_eq!(procs[0].name, "firefox.exe");
        assert_eq!(procs[1].name, "Code.exe");
        assert_eq!(procs[4].pid, 0);
        sort_processes(&mut procs, SortColumn::Ram, SortDir::Asc);
        assert_eq!(procs[0].pid, 0);
    }

    #[test]
    fn test_ring_push_cap_and_clamp() {
        let mut hist = Vec::new();
        for i in 0..75 {
            ring_push(&mut hist, i as f32 * 2.0, HISTORY_LEN);
        }
        assert_eq!(hist.len(), HISTORY_LEN);
        assert_eq!(hist[0], 30.0);
        assert_eq!(*hist.last().unwrap(), 100.0);
        ring_push(&mut hist, -10.0, HISTORY_LEN);
        assert_eq!(*hist.last().unwrap(), 0.0);
    }

    #[test]
    fn test_ram_heat_alpha() {
        const MB: u64 = 1024 * 1024;
        assert_eq!(ram_heat_alpha(10 * MB), 0);
        assert_eq!(ram_heat_alpha(100 * MB), 18);
        assert_eq!(ram_heat_alpha(300 * MB), 34);
        assert_eq!(ram_heat_alpha(600 * MB), 52);
        assert_eq!(ram_heat_alpha(2048 * MB), 72);
    }
}
