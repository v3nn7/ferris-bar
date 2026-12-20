#![cfg_attr(not(test), windows_subsystem = "windows")]

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};

// ---------------------------------------------------------------------------
// Theme palette & constants
// ---------------------------------------------------------------------------

type HWND = isize;
type HINSTANCE = isize;
type HICON = isize;
type HCURSOR = isize;
type HBRUSH = isize;
type HPEN = isize;
type HFONT = isize;
type HDC = isize;
type HBITMAP = isize;
type HGDIOBJ = isize;
type HMENU = isize;
type HMONITOR = isize;
type HHOOK = isize;
type HANDLE = isize;
type BOOL = i32;
type UINT = u32;
type DWORD = u32;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type COLORREF = u32;

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const COL_BG: COLORREF = rgb(0x1E, 0x1E, 0x1E);
const COL_TOP_LINE: COLORREF = rgb(0x30, 0x30, 0x30);
const COL_ACCENT: COLORREF = rgb(0xE0, 0x5A, 0x2B);
const COL_BTN_ACTIVE: COLORREF = rgb(0x2D, 0x2D, 0x2D);
const COL_BTN_HOVER: COLORREF = rgb(0x38, 0x38, 0x38);
const COL_BADGE_BG: COLORREF = rgb(0x3A, 0x3A, 0x3A);
const COL_INDICATOR_IDLE: COLORREF = rgb(0x78, 0x80, 0x84);
const COL_SEP: COLORREF = rgb(0x34, 0x34, 0x34);
const COL_TEXT: COLORREF = rgb(0xEA, 0xEA, 0xEA);
const COL_TIME: COLORREF = rgb(0xF2, 0xF2, 0xF2);
const COL_DATE: COLORREF = rgb(0xA4, 0xA4, 0xA4);
const COL_WHITE: COLORREF = rgb(0xFF, 0xFF, 0xFF);
const COL_PLACEHOLDER: COLORREF = rgb(0x44, 0x44, 0x44);

// Chevron dark popup menu palette
const COL_MENU_BG: COLORREF = rgb(0x1F, 0x1F, 0x1F);
const COL_MENU_BORDER: COLORREF = rgb(0x35, 0x35, 0x35);
const COL_MENU_HOVER: COLORREF = rgb(0x2F, 0x2F, 0x2F);
const COL_MENU_TEXT: COLORREF = rgb(0xEE, 0xEE, 0xEE);
const COL_MENU_MUTED: COLORREF = rgb(0xB8, 0xB8, 0xB8);
const COL_MENU_DANGER: COLORREF = rgb(0xF2, 0x6B, 0x5E);

const BAR_HEIGHT_DIP: i32 = 48;
const MIN_BAR_HEIGHT: i32 = 32;
const ICON_CACHE_CAP: usize = 128;
const MAX_GROUPS: usize = 32;
const REFRESH_TIMER_ID: usize = 1;
const REFRESH_INTERVAL_MS: u32 = 750;
const SMOKE_EXIT_TIMER_ID: usize = 2;
const WEATHER_REFRESH_SECS: u64 = 60;
const NET_REFRESH_SECS: u64 = 15;

// AppBar constants
const ABM_NEW: DWORD = 0;
const ABM_REMOVE: DWORD = 1;
const ABM_SETPOS: DWORD = 3;
const ABE_BOTTOM: UINT = 3;
const ABN_POSCHANGED: WPARAM = 1;
const ABN_FULLSCREENAPP: WPARAM = 2;

// Window styles & flags
const WS_POPUP: DWORD = 0x8000_0000;
const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
const WS_CLIPSIBLINGS: DWORD = 0x0400_0000;
const WS_EX_TOPMOST: DWORD = 0x0000_0008;
const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;
const WS_EX_APPWINDOW: DWORD = 0x0004_0000;
const WS_EX_NOACTIVATE: DWORD = 0x0800_0000;

const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;

const WM_NULL: UINT = 0x0000;
const WM_DESTROY: UINT = 0x0002;
const WM_SIZE: UINT = 0x0005;
const WM_ACTIVATE: UINT = 0x0006;
const WM_PAINT: UINT = 0x000F;
const WM_CLOSE: UINT = 0x0010;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_SETTINGCHANGE: UINT = 0x001A;
const WM_DISPLAYCHANGE: UINT = 0x007E;
const WM_GETICON: UINT = 0x007F;
const WM_KEYDOWN: UINT = 0x0100;
const WM_KEYUP: UINT = 0x0101;
const WM_SYSKEYDOWN: UINT = 0x0104;
const WM_SYSKEYUP: UINT = 0x0105;
const WM_TIMER: UINT = 0x0113;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_RBUTTONUP: UINT = 0x0205;
const WM_MBUTTONUP: UINT = 0x0208;
const WM_MOUSEWHEEL: UINT = 0x020A;
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_DPICHANGED: UINT = 0x02E0;
const WM_HOTKEY: UINT = 0x0312;
const WM_APP: UINT = 0x8000;
const WM_APPBAR_CB: UINT = WM_APP + 101;
const WM_APP_LAUNCHER: UINT = WM_APP + 102;
const WM_APP_ALTTAB: UINT = WM_APP + 103;
const WM_APP_MENU_CMD: UINT = WM_APP + 104;
const WM_APP_TASKMGR: UINT = WM_APP + 105;

const WA_INACTIVE: usize = 0;

// Hotkeys
const HK_PRTSC_ID: i32 = 0xF501;
const HK_WINV_ID: i32 = 0xF502;
const HK_TASKMGR_ID: i32 = 0xF503;
const HK_WINR_ID: i32 = 0xF504;

const MOD_CONTROL: UINT = 0x0002;
const MOD_SHIFT: UINT = 0x0004;
const MOD_WIN: UINT = 0x0008;
const MOD_NOREPEAT: UINT = 0x4000;

const VK_TAB: DWORD = 0x09;
const VK_ESCAPE: DWORD = 0x1B;
const VK_CONTROL: i32 = 0x11;
const VK_SHIFT: i32 = 0x10;
const VK_SNAPSHOT: UINT = 0x2C;
const VK_R: UINT = 0x52;
const VK_V: UINT = 0x56;
const VK_LWIN: DWORD = 0x5B;
const VK_RWIN: DWORD = 0x5C;

const WH_KEYBOARD_LL: i32 = 13;
const LLKHF_ALTDOWN: DWORD = 0x20;
const LLKHF_INJECTED: DWORD = 0x10;

// Icons / window queries
const ICON_SMALL: WPARAM = 0;
const ICON_BIG: WPARAM = 1;
const ICON_SMALL2: WPARAM = 2;
const GWL_EXSTYLE: i32 = -20;
const GCLP_HICON: i32 = -14;
const GCLP_HICONSM: i32 = -34;
const GW_OWNER: UINT = 4;
const DWMWA_CLOAKED: DWORD = 14;
const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
const DWMWCP_ROUND: i32 = 2;

const MONITORINFOF_PRIMARY: DWORD = 1;
const MONITOR_DEFAULTTONEAREST: DWORD = 2;

const SW_HIDE: i32 = 0;
const SW_SHOWNORMAL: i32 = 1;
const SW_MINIMIZE: i32 = 6;
const SW_RESTORE: i32 = 9;

const HWND_TOPMOST: HWND = -1;
const SWP_NOACTIVATE: UINT = 0x0010;
const SWP_SHOWWINDOW: UINT = 0x0040;
const SWP_HIDEWINDOW: UINT = 0x0080;

const SMTO_ABORTIFHUNG: UINT = 0x0002;
const PROCESS_TERMINATE: DWORD = 0x0001;
const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;
const TH32CS_SNAPPROCESS: DWORD = 0x0000_0002;
const INVALID_HANDLE_VALUE: HANDLE = -1;
const CREATE_NO_WINDOW: DWORD = 0x0800_0000;
const ASFW_ANY: DWORD = u32::MAX;

const SHGFI_ICON: UINT = 0x0000_0100;
const SHGFI_LARGEICON: UINT = 0x0000_0000;
const SHGFI_SMALLICON: UINT = 0x0000_0001;
const DI_NORMAL: UINT = 0x0003;

const IDC_ARROW: usize = 32512;
const IDC_HAND: usize = 32649;

const TRANSPARENT: i32 = 1;
const PS_NULL: i32 = 5;
const FW_NORMAL: i32 = 400;
const FW_SEMIBOLD: i32 = 600;
const DEFAULT_CHARSET: u8 = 1;
const CLEARTYPE_QUALITY: u8 = 5;
const SRCCOPY: DWORD = 0x00CC_0020;
const BI_RGB: DWORD = 0;
const DIB_RGB_COLORS: UINT = 0;
const AC_SRC_OVER: u8 = 0x00;
const AC_SRC_ALPHA: u8 = 0x01;

const DT_LEFT: UINT = 0x0000;
const DT_CENTER: UINT = 0x0001;
const DT_VCENTER: UINT = 0x0004;
const DT_SINGLELINE: UINT = 0x0020;
const DT_NOPREFIX: UINT = 0x0800;
const TME_LEAVE: DWORD = 0x0000_0002;

const MF_STRING: UINT = 0x0000;
const MF_SEPARATOR: UINT = 0x0800;
const TPM_RIGHTBUTTON: UINT = 0x0002;
const TPM_BOTTOMALIGN: UINT = 0x0020;
const TPM_NONOTIFY: UINT = 0x0080;
const TPM_RETURNCMD: UINT = 0x0100;

const CMD_LAUNCH: usize = 1001;
const CMD_RESTORE: usize = 1002;
const CMD_MINIMIZE: usize = 1003;
const CMD_CLOSE: usize = 1004;
const CMD_KILL: usize = 1005;

// Chevron popup menu IDs
const MENU_SETTINGS: usize = 2001;
const MENU_FILES: usize = 2002;
const MENU_TASKMGR: usize = 2003;
const MENU_TERMINAL: usize = 2004;
const MENU_SHOT: usize = 2005;
const MENU_POWER: usize = 2006;
const MENU_EXIT: usize = 2007;

const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;
const ERROR_ALREADY_EXISTS: DWORD = 183;
const WAVE_MAPPER: usize = usize::MAX;
const PIXEL_FORMAT_32BPP_PARGB: i32 = 0x000E_200B;
const INTERPOLATION_MODE_HIGH_QUALITY_BICUBIC: i32 = 7;
const PIXEL_OFFSET_MODE_HALF: i32 = 4;

// ---------------------------------------------------------------------------
// Win32 structs
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl RECT {
    fn width(&self) -> i32 {
        (self.right - self.left).max(0)
    }
    fn height(&self) -> i32 {
        (self.bottom - self.top).max(0)
    }
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct POINT {
    x: i32,
    y: i32,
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
struct MONITORINFO {
    cb_size: DWORD,
    rc_monitor: RECT,
    rc_work: RECT,
    dw_flags: DWORD,
}

#[repr(C)]
struct APPBARDATA {
    cb_size: DWORD,
    hwnd: HWND,
    u_callback_message: UINT,
    u_edge: UINT,
    rc: RECT,
    lparam: LPARAM,
}

#[repr(C)]
struct SHFILEINFOW {
    hicon: HICON,
    i_icon: i32,
    dw_attributes: DWORD,
    sz_display_name: [u16; 260],
    sz_type_name: [u16; 80],
}

type WndProc = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;
type MonitorEnumProc = Option<unsafe extern "system" fn(HMONITOR, HDC, *mut RECT, LPARAM) -> BOOL>;
type EnumWindowsProc = Option<unsafe extern "system" fn(HWND, LPARAM) -> BOOL>;
type HookProc = Option<unsafe extern "system" fn(i32, WPARAM, LPARAM) -> LRESULT>;

#[repr(C)]
struct WNDCLASSEXW {
    cb_size: UINT,
    style: UINT,
    lpfn_wnd_proc: WndProc,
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
struct KBDLLHOOKSTRUCT {
    vk_code: DWORD,
    scan_code: DWORD,
    flags: DWORD,
    time: DWORD,
    dw_extra_info: usize,
}

#[repr(C)]
struct PROCESSENTRY32W {
    dw_size: DWORD,
    cnt_usage: DWORD,
    th32_process_id: DWORD,
    th32_default_heap_id: usize,
    th32_module_id: DWORD,
    cnt_threads: DWORD,
    th32_parent_process_id: DWORD,
    pc_pri_class_base: i32,
    dw_flags: DWORD,
    sz_exe_file: [u16; 260],
}

#[repr(C)]
struct STARTUPINFOW {
    cb: DWORD,
    lp_reserved: *mut u16,
    lp_desktop: *mut u16,
    lp_title: *mut u16,
    dw_x: DWORD,
    dw_y: DWORD,
    dw_x_size: DWORD,
    dw_y_size: DWORD,
    dw_x_count_chars: DWORD,
    dw_y_count_chars: DWORD,
    dw_fill_attribute: DWORD,
    dw_flags: DWORD,
    w_show_window: u16,
    cb_reserved2: u16,
    lp_reserved2: *mut u8,
    h_std_input: HANDLE,
    h_std_output: HANDLE,
    h_std_error: HANDLE,
}

#[repr(C)]
struct PROCESS_INFORMATION {
    h_process: HANDLE,
    h_thread: HANDLE,
    dw_process_id: DWORD,
    dw_thread_id: DWORD,
}

#[repr(C)]
struct BITMAPINFOHEADER {
    bi_size: DWORD,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: DWORD,
    bi_size_image: DWORD,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: DWORD,
    bi_clr_important: DWORD,
}

#[repr(C)]
struct BITMAPINFO {
    bmi_header: BITMAPINFOHEADER,
    bmi_colors: [u32; 1],
}

#[repr(C)]
struct BLENDFUNCTION {
    blend_op: u8,
    blend_flags: u8,
    source_constant_alpha: u8,
    alpha_format: u8,
}

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: *const c_void,
    suppress_background_thread: BOOL,
    suppress_external_codecs: BOOL,
}

// ---------------------------------------------------------------------------
// Win32 FFI imports
// ---------------------------------------------------------------------------

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        ex_style: DWORD,
        class_name: *const u16,
        window_name: *const u16,
        style: DWORD,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: HMENU,
        instance: HINSTANCE,
        param: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT;
    fn DestroyWindow(hwnd: HWND) -> BOOL;
    fn ShowWindow(hwnd: HWND, cmd: i32) -> BOOL;
    fn SetWindowPos(hwnd: HWND, after: HWND, x: i32, y: i32, cx: i32, cy: i32, flags: UINT) -> BOOL;
    fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> BOOL;
    fn TranslateMessage(msg: *const MSG) -> BOOL;
    fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    fn PostQuitMessage(exit_code: i32);
    fn PostMessageW(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> BOOL;
    fn BeginPaint(hwnd: HWND, ps: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hwnd: HWND, ps: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hwnd: HWND, rc: *const RECT, erase: BOOL) -> BOOL;
    fn GetClientRect(hwnd: HWND, rc: *mut RECT) -> BOOL;
    fn GetWindowRect(hwnd: HWND, rc: *mut RECT) -> BOOL;
    fn LoadCursorW(instance: HINSTANCE, name: *const u16) -> HCURSOR;
    fn SetCursor(cursor: HCURSOR) -> HCURSOR;
    fn SetTimer(hwnd: HWND, id: usize, elapse: UINT, proc_fn: *const c_void) -> usize;
    fn KillTimer(hwnd: HWND, id: usize) -> BOOL;
    fn TrackMouseEvent(tme: *mut TRACKMOUSEEVENT) -> BOOL;
    fn RegisterWindowMessageW(name: *const u16) -> UINT;
    fn EnumDisplayMonitors(hdc: HDC, clip: *const RECT, proc_fn: MonitorEnumProc, data: LPARAM) -> BOOL;
    fn GetMonitorInfoW(mon: HMONITOR, mi: *mut MONITORINFO) -> BOOL;
    fn MonitorFromWindow(hwnd: HWND, flags: DWORD) -> HMONITOR;
    fn GetDpiForWindow(hwnd: HWND) -> UINT;
    fn SetProcessDpiAwarenessContext(ctx: isize) -> BOOL;
    fn EnumWindows(proc_fn: EnumWindowsProc, lp: LPARAM) -> BOOL;
    fn IsWindow(hwnd: HWND) -> BOOL;
    fn IsWindowVisible(hwnd: HWND) -> BOOL;
    fn IsIconic(hwnd: HWND) -> BOOL;
    fn IsZoomed(hwnd: HWND) -> BOOL;
    fn GetWindow(hwnd: HWND, cmd: UINT) -> HWND;
    fn GetWindowLongPtrW(hwnd: HWND, idx: i32) -> isize;
    fn GetClassLongPtrW(hwnd: HWND, idx: i32) -> usize;
    fn GetWindowTextW(hwnd: HWND, buf: *mut u16, max: i32) -> i32;
    fn GetClassNameW(hwnd: HWND, buf: *mut u16, max: i32) -> i32;
    fn GetWindowThreadProcessId(hwnd: HWND, pid: *mut DWORD) -> DWORD;
    fn GetForegroundWindow() -> HWND;
    fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    fn AllowSetForegroundWindow(pid: DWORD) -> BOOL;
    fn SendMessageTimeoutW(
        hwnd: HWND,
        msg: UINT,
        wp: WPARAM,
        lp: LPARAM,
        flags: UINT,
        timeout: UINT,
        result: *mut usize,
    ) -> LRESULT;
    fn DrawIconEx(
        hdc: HDC,
        x: i32,
        y: i32,
        icon: HICON,
        cx: i32,
        cy: i32,
        step: UINT,
        flicker: HBRUSH,
        flags: UINT,
    ) -> BOOL;
    fn CopyIcon(icon: HICON) -> HICON;
    fn DestroyIcon(icon: HICON) -> BOOL;
    fn DrawTextW(hdc: HDC, text: *const u16, count: i32, rc: *mut RECT, format: UINT) -> i32;
    fn FillRect(hdc: HDC, rc: *const RECT, brush: HBRUSH) -> i32;
    fn CreatePopupMenu() -> HMENU;
    fn AppendMenuW(menu: HMENU, flags: UINT, id: usize, item: *const u16) -> BOOL;
    fn TrackPopupMenu(menu: HMENU, flags: UINT, x: i32, y: i32, res: i32, hwnd: HWND, rc: *const RECT) -> BOOL;
    fn DestroyMenu(menu: HMENU) -> BOOL;
    fn GetCursorPos(pt: *mut POINT) -> BOOL;
    fn RegisterHotKey(hwnd: HWND, id: i32, fs_modifiers: UINT, vk: UINT) -> BOOL;
    fn UnregisterHotKey(hwnd: HWND, id: i32) -> BOOL;
    fn SetWindowsHookExW(id_hook: i32, lpfn: HookProc, hmod: HINSTANCE, thread_id: DWORD) -> HHOOK;
    fn UnhookWindowsHookEx(hhk: HHOOK) -> BOOL;
    fn CallNextHookEx(hhk: HHOOK, code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT;
    fn GetAsyncKeyState(vkey: i32) -> i16;
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
    fn SystemParametersInfoW(ui_action: UINT, ui_param: UINT, pv_param: *mut c_void, f_win_ini: UINT) -> BOOL;
}

#[repr(C)]
struct MINIMIZEDMETRICS {
    cb_size: UINT,
    i_width: i32,
    i_horz_gap: i32,
    i_vert_gap: i32,
    i_arrange: i32,
}

const SPI_GETMINIMIZEDMETRICS: UINT = 0x002B;
const SPI_SETMINIMIZEDMETRICS: UINT = 0x002C;
const SPI_SETWORKAREA: UINT = 0x002F;
const SPIF_SENDCHANGE: UINT = 0x0002;
const ARW_HIDE: i32 = 0x0008;

fn set_work_area(mut rc: RECT) {
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_SETWORKAREA,
            0,
            (&mut rc as *mut RECT).cast(),
            SPIF_SENDCHANGE,
        );
    }
}

fn kill_stray_explorer() {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap == 0 {
            return;
        }
        let mut pe: PROCESSENTRY32W = zeroed();
        pe.dw_size = size_of::<PROCESSENTRY32W>() as DWORD;
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                let len = pe.sz_exe_file.iter().position(|&c| c == 0).unwrap_or(pe.sz_exe_file.len());
                let name = String::from_utf16_lossy(&pe.sz_exe_file[..len]);
                if name.eq_ignore_ascii_case("explorer.exe") && pe.th32_process_id != 0 {
                    let h = OpenProcess(PROCESS_TERMINATE, 0, pe.th32_process_id);
                    if h != 0 {
                        TerminateProcess(h, 0);
                        CloseHandle(h);
                    }
                }
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
}

fn hide_minimized_titlebars() {
    unsafe {
        let mut mm = MINIMIZEDMETRICS {
            cb_size: size_of::<MINIMIZEDMETRICS>() as UINT,
            i_width: 154,
            i_horz_gap: 0,
            i_vert_gap: 0,
            i_arrange: ARW_HIDE,
        };
        let _ = SystemParametersInfoW(
            SPI_GETMINIMIZEDMETRICS,
            mm.cb_size,
            (&mut mm as *mut MINIMIZEDMETRICS).cast(),
            0,
        );
        mm.i_arrange = ARW_HIDE;
        let _ = SystemParametersInfoW(
            SPI_SETMINIMIZEDMETRICS,
            mm.cb_size,
            (&mut mm as *mut MINIMIZEDMETRICS).cast(),
            0,
        );
    }
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn CreateCompatibleBitmap(hdc: HDC, w: i32, h: i32) -> HBITMAP;
    fn CreateDIBSection(
        hdc: HDC,
        pbmi: *const BITMAPINFO,
        usage: UINT,
        ppv_bits: *mut *mut c_void,
        hsection: HANDLE,
        offset: DWORD,
    ) -> HBITMAP;
    fn SelectObject(hdc: HDC, obj: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(obj: HGDIOBJ) -> BOOL;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn BitBlt(hdc: HDC, x: i32, y: i32, cx: i32, cy: i32, src: HDC, x1: i32, y1: i32, rop: DWORD) -> BOOL;
    fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    fn CreatePen(style: i32, width: i32, color: COLORREF) -> HPEN;
    fn RoundRect(hdc: HDC, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> BOOL;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    fn CreateFontW(
        height: i32,
        width: i32,
        esc: i32,
        orient: i32,
        weight: i32,
        italic: DWORD,
        underline: DWORD,
        strike: DWORD,
        charset: DWORD,
        out_prec: DWORD,
        clip_prec: DWORD,
        quality: DWORD,
        pitch: DWORD,
        face: *const u16,
    ) -> HFONT;
    fn GdiFlush() -> BOOL;
}

#[link(name = "msimg32")]
extern "system" {
    fn AlphaBlend(
        hdc_dest: HDC,
        xorigin_dest: i32,
        yorigin_dest: i32,
        w_dest: i32,
        h_dest: i32,
        hdc_src: HDC,
        xorigin_src: i32,
        yorigin_src: i32,
        w_src: i32,
        h_src: i32,
        ftn: BLENDFUNCTION,
    ) -> BOOL;
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const GdiplusStartupInput, output: *mut c_void) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipCreateBitmapFromFile(filename: *const u16, bitmap: *mut *mut c_void) -> i32;
    fn GdipCreateBitmapFromScan0(
        width: i32,
        height: i32,
        stride: i32,
        format: i32,
        scan0: *mut u8,
        bitmap: *mut *mut c_void,
    ) -> i32;
    fn GdipGetImageGraphicsContext(image: *mut c_void, graphics: *mut *mut c_void) -> i32;
    fn GdipSetInterpolationMode(graphics: *mut c_void, mode: i32) -> i32;
    fn GdipSetPixelOffsetMode(graphics: *mut c_void, mode: i32) -> i32;
    fn GdipDrawImageRectI(
        graphics: *mut c_void,
        image: *mut c_void,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> i32;
    fn GdipDeleteGraphics(graphics: *mut c_void) -> i32;
    fn GdipDisposeImage(image: *mut c_void) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn SHAppBarMessage(msg: DWORD, data: *mut APPBARDATA) -> usize;
    fn SHGetFileInfoW(path: *const u16, attrs: DWORD, info: *mut SHFILEINFOW, cb: UINT, flags: UINT) -> usize;
    fn ShellExecuteW(
        hwnd: HWND,
        op: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> isize;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmGetWindowAttribute(hwnd: HWND, attr: DWORD, pv: *mut c_void, cb: DWORD) -> i32;
    fn DwmSetWindowAttribute(hwnd: HWND, attr: DWORD, pv: *const c_void, cb: DWORD) -> i32;
}

#[link(name = "winmm")]
extern "system" {
    fn waveOutGetVolume(hwo: usize, pdw_volume: *mut DWORD) -> UINT;
    fn waveOutSetVolume(hwo: usize, dw_volume: DWORD) -> UINT;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
    fn CreateMutexW(attrs: *const c_void, initial_owner: BOOL, name: *const u16) -> HANDLE;
    fn GetLastError() -> DWORD;
    fn CloseHandle(h: HANDLE) -> BOOL;
    fn OpenProcess(access: DWORD, inherit: BOOL, pid: DWORD) -> HANDLE;
    fn TerminateProcess(proc_h: HANDLE, exit_code: UINT) -> BOOL;
    fn QueryFullProcessImageNameW(proc_h: HANDLE, flags: DWORD, buf: *mut u16, size: *mut DWORD) -> BOOL;
    fn GetCurrentProcessId() -> DWORD;
    fn GetLocalTime(st: *mut SYSTEMTIME);
    fn GetTickCount64() -> u64;
    fn CreateToolhelp32Snapshot(flags: DWORD, pid: DWORD) -> HANDLE;
    fn Process32FirstW(snap: HANDLE, pe: *mut PROCESSENTRY32W) -> BOOL;
    fn Process32NextW(snap: HANDLE, pe: *mut PROCESSENTRY32W) -> BOOL;
    fn CreateProcessW(
        app: *const u16,
        cmd_line: *mut u16,
        proc_attrs: *const c_void,
        thread_attrs: *const c_void,
        inherit: BOOL,
        flags: DWORD,
        env: *const c_void,
        cwd: *const u16,
        si: *const STARTUPINFOW,
        pi: *mut PROCESS_INFORMATION,
    ) -> BOOL;
}

// ---------------------------------------------------------------------------
// Global keyboard hook atomics (zero alloc, zero locks)
// ---------------------------------------------------------------------------

static HOOK_TARGET_HWND: AtomicIsize = AtomicIsize::new(0);
static HOOK_HANDLE: AtomicIsize = AtomicIsize::new(0);
static LWIN_DOWN: AtomicBool = AtomicBool::new(false);
static RWIN_DOWN: AtomicBool = AtomicBool::new(false);
static WIN_COMBO_USED: AtomicBool = AtomicBool::new(false);
static WIN_DOWN_TIME_MS: AtomicU32 = AtomicU32::new(0);

// Global state pointers (single-threaded UI thread only)
static mut APP_PTR: *mut AppState = null_mut();
static mut MENU_PTR: *mut MenuState = null_mut();

// ---------------------------------------------------------------------------
// Pure helpers (unit tested)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
struct CliFlags {
    smoke: bool,
    no_appbar: bool,
    no_hotkeys: bool,
    no_spawn: bool,
    test_exit_ms: Option<u32>,
}

fn parse_cli_flags(args: &[String]) -> CliFlags {
    let mut flags = CliFlags {
        smoke: false,
        no_appbar: false,
        no_hotkeys: false,
        no_spawn: false,
        test_exit_ms: None,
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--smoke" => {
                flags.smoke = true;
                flags.no_appbar = true;
                flags.no_hotkeys = true;
                flags.no_spawn = true;
                if flags.test_exit_ms.is_none() {
                    flags.test_exit_ms = Some(1500);
                }
            }
            "--no-appbar" => flags.no_appbar = true,
            "--no-hotkeys" => flags.no_hotkeys = true,
            "--no-spawn" => flags.no_spawn = true,
            "--test-exit-ms" => {
                if let Some(next) = args.get(i + 1) {
                    if let Ok(ms) = next.parse::<u32>() {
                        flags.test_exit_ms = Some(ms.max(100));
                        i += 1;
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    flags
}

fn dpi_scale(val_dip: i32, dpi: u32) -> i32 {
    let d = if dpi == 0 { 96 } else { dpi };
    ((val_dip as i64 * d as i64 + 48) / 96) as i32
}

fn compute_bar_rect(rc_monitor: RECT, dpi: u32, height_dip: i32) -> RECT {
    let h = dpi_scale(height_dip.max(MIN_BAR_HEIGHT), dpi);
    RECT {
        left: rc_monitor.left,
        top: rc_monitor.bottom - h,
        right: rc_monitor.right,
        bottom: rc_monitor.bottom,
    }
}

fn is_fullscreen_rect(win: RECT, mon: RECT) -> bool {
    win.left <= mon.left + 1
        && win.top <= mon.top + 1
        && win.right >= mon.right - 1
        && win.bottom >= mon.bottom - 1
}

fn extract_exe_stem(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let stem = file.strip_suffix(".exe")
        .or_else(|| file.strip_suffix(".EXE"))
        .or_else(|| file.rsplit_once('.').map(|(s, _)| s))
        .unwrap_or(file);
    stem.to_ascii_lowercase()
}

fn canonical_group_key(exe_path: &str, hwnd: HWND) -> String {
    let stem = extract_exe_stem(exe_path);
    match stem.as_str() {
        "" => format!("__hwnd_{hwnd}"),
        "ferris-files" | "explorer" => "__explorer__".to_string(),
        "ferris-settings" | "systemsettings" => "__settings__".to_string(),
        "ferris-taskmgr" | "taskmgr" => "__taskmgr__".to_string(),
        _ => stem,
    }
}

fn is_excluded_class(cls: &str) -> bool {
    matches!(
        cls,
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Windows.UI.Core.CoreWindow"
            | "FerrisDesktopWnd"
            | "FerrisSecBarWnd"
            | "FerrisBarRustWnd"
            | "FerrisBarChevronMenuWnd"
    )
}

fn is_excluded_process(exe_path: &str) -> bool {
    let stem = extract_exe_stem(exe_path);
    if stem.is_empty() {
        return false;
    }
    matches!(
        stem.as_str(),
        "ferris-bar"
            | "ferrisbar"
            | "ferris-desktop"
            | "ferris-secbar"
            | "ferris-watchdog"
            | "ferris-launcher"
            | "ferris-clip-ui"
            | "ferris-clip"
            | "ferris-quicksettings"
            | "ferris-alttab"
            | "ferris-run"
            | "ferris-power"
            | "ferris-calendar"
            | "ferris-notifs"
            | "ferris-network"
            | "ferris-audio"
            | "ferris-shot"
            | "ferris-weather"
            | "ferris-toast"
            | "searchhost"
            | "startmenuexperiencehost"
            | "shellexperiencehost"
            | "textinputhost"
            | "applicationframehost"
    )
}

fn badge_label(count: usize) -> Option<&'static str> {
    match count {
        0 | 1 => None,
        2 => Some("2"),
        3 => Some("3"),
        4 => Some("4"),
        5 => Some("5"),
        6 => Some("6"),
        7 => Some("7"),
        8 => Some("8"),
        9 => Some("9"),
        _ => Some("9+"),
    }
}

fn next_cycle_index(len: usize, active_idx: Option<usize>) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match active_idx {
        Some(i) => Some((i + 1) % len),
        None => Some(0),
    }
}

fn volume_from_word(word: u32) -> i32 {
    let left = word & 0xFFFF;
    let right = (word >> 16) & 0xFFFF;
    let avg = (left + right) / 2;
    ((avg * 100 + 32767) / 65535).min(100) as i32
}

fn volume_to_word(pct: i32) -> u32 {
    let clamped = pct.clamp(0, 100) as u32;
    let ch = (clamped * 65535 + 50) / 100;
    ch | (ch << 16)
}

fn volume_step(current: i32, delta_ticks: i32) -> i32 {
    (current + delta_ticks * 2).clamp(0, 100)
}

fn format_clock(hour: u16, minute: u16) -> String {
    format!("{hour:02}:{minute:02}")
}

fn format_date(day: u16, month: u16, year: u16) -> String {
    format!("{day:02}.{month:02}.{year:04}")
}

fn weather_glyph(code: i32) -> &'static str {
    match code {
        113 => "\u{E706}",                                           // Sunny
        176..=200 | 263..=314 | 353..=365 | 386..=395 => "\u{E9C4}", // Rain / showers / thunder
        _ => "\u{E753}",                                             // Cloud / overcast / fog / snow
    }
}

fn extract_json_string_field(json: &str, key: &str) -> Option<String> {
    let pattern = format!("\"{key}\"");
    let idx = json.find(&pattern)?;
    let after_key = &json[idx + pattern.len()..];
    let colon = after_key.find(':')?;
    let val = after_key[colon + 1..].trim_start();
    if let Some(rest) = val.strip_prefix('"') {
        let mut out = String::new();
        let mut esc = false;
        for ch in rest.chars() {
            if esc {
                out.push(ch);
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                return Some(out);
            } else {
                out.push(ch);
            }
        }
        None
    } else {
        let end = val
            .find(|c: char| !c.is_ascii_digit() && c != '-' && c != '.')
            .unwrap_or(val.len());
        if end == 0 {
            None
        } else {
            Some(val[..end].to_string())
        }
    }
}

fn parse_weather_json(json: &str) -> Option<(i32, i32)> {
    let scope = json
        .find("\"current_condition\"")
        .map(|i| &json[i..])
        .unwrap_or(json);
    let temp_str = extract_json_string_field(scope, "temp_C")
        .or_else(|| extract_json_string_field(scope, "temp_c"))
        .or_else(|| extract_json_string_field(scope, "temp"))?;
    let temp = temp_str.trim().parse::<f64>().ok()?.round() as i32;
    let code = extract_json_string_field(scope, "weatherCode")
        .or_else(|| extract_json_string_field(scope, "code"))
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(122);
    Some((temp, code))
}

fn read_u16_le(bytes: &[u8], off: usize) -> Option<u16> {
    let s = bytes.get(off..off + 2)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32_le(bytes: &[u8], off: usize) -> Option<u32> {
    let s = bytes.get(off..off + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_cstr_lossy(bytes: &[u8], off: usize) -> Option<String> {
    if off >= bytes.len() {
        return None;
    }
    let slice = &bytes[off..];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    if end == 0 {
        return None;
    }
    Some(String::from_utf8_lossy(&slice[..end]).into_owned())
}

fn read_widestr_lossy(bytes: &[u8], off: usize) -> Option<String> {
    if off + 2 > bytes.len() {
        return None;
    }
    let mut u16s = Vec::new();
    let mut p = off;
    while p + 2 <= bytes.len() {
        let code = u16::from_le_bytes([bytes[p], bytes[p + 1]]);
        if code == 0 {
            break;
        }
        u16s.push(code);
        p += 2;
    }
    if u16s.is_empty() {
        None
    } else {
        Some(String::from_utf16_lossy(&u16s))
    }
}

/// Lightweight MS-SHLLINK (.lnk) target path parser (zero COM / zero external crates).
fn parse_lnk_target(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 76 {
        return None;
    }
    let header_size = read_u32_le(bytes, 0)?;
    if header_size != 0x4C {
        return None;
    }
    let link_flags = read_u32_le(bytes, 20)?;
    let has_target_id_list = (link_flags & 0x01) != 0;
    let has_link_info = (link_flags & 0x02) != 0;
    let has_name = (link_flags & 0x04) != 0;
    let has_rel_path = (link_flags & 0x08) != 0;
    let has_working_dir = (link_flags & 0x10) != 0;
    let is_unicode = (link_flags & 0x80) != 0;

    let mut pos: usize = 76;
    if has_target_id_list {
        let id_len = read_u16_le(bytes, pos)? as usize;
        pos = pos.checked_add(2)?.checked_add(id_len)?;
    }
    if has_link_info && pos + 28 <= bytes.len() {
        let info_size = read_u32_le(bytes, pos)? as usize;
        let info_hdr_size = read_u32_le(bytes, pos + 4)? as usize;
        let info_flags = read_u32_le(bytes, pos + 8)?;
        if (info_flags & 0x01) != 0 {
            if info_hdr_size >= 0x24 && pos + 32 <= bytes.len() {
                let uni_off = read_u32_le(bytes, pos + 28)? as usize;
                if uni_off > 0 {
                    if let Some(s) = read_widestr_lossy(bytes, pos.checked_add(uni_off)?) {
                        if !s.is_empty() {
                            return Some(s);
                        }
                    }
                }
            }
            let local_off = read_u32_le(bytes, pos + 16)? as usize;
            if local_off > 0 {
                if let Some(s) = read_cstr_lossy(bytes, pos.checked_add(local_off)?) {
                    if !s.is_empty() {
                        return Some(s);
                    }
                }
            }
        }
        pos = pos.checked_add(info_size)?;
    }

    // Fallback: StringData (RelativePath when present)
    let skip_string = |p: usize| -> Option<(usize, Option<String>)> {
        let count = read_u16_le(bytes, p)? as usize;
        let start = p + 2;
        if is_unicode {
            let byte_len = count.checked_mul(2)?;
            let end = start.checked_add(byte_len)?;
            if end > bytes.len() {
                return None;
            }
            let mut u16s = Vec::with_capacity(count);
            for k in 0..count {
                u16s.push(u16::from_le_bytes([bytes[start + k * 2], bytes[start + k * 2 + 1]]));
            }
            Some((end, Some(String::from_utf16_lossy(&u16s))))
        } else {
            let end = start.checked_add(count)?;
            if end > bytes.len() {
                return None;
            }
            Some((end, Some(String::from_utf8_lossy(&bytes[start..end]).into_owned())))
        }
    };

    if has_name {
        pos = skip_string(pos)?.0;
    }
    let rel_path = if has_rel_path {
        let (next, s) = skip_string(pos)?;
        pos = next;
        s
    } else {
        None
    };
    let work_dir = if has_working_dir {
        skip_string(pos)?.1
    } else {
        None
    };
    if let Some(rel) = rel_path.filter(|s| !s.is_empty()) {
        if Path::new(&rel).is_absolute() {
            return Some(rel);
        }
        if let Some(wd) = work_dir.filter(|s| !s.is_empty()) {
            let joined = Path::new(&wd).join(&rel);
            return Some(joined.to_string_lossy().into_owned());
        }
        return Some(rel);
    }
    None
}

// ---------------------------------------------------------------------------
// Data models & layout hit-testing
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct PinnedApp {
    name: String,
    lnk_path: String,
    target_path: String,
    group_key: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TaskWindow {
    hwnd: HWND,
    exe_path: String,
    is_active: bool,
    is_minimized: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct AppGroup {
    key: String,
    icon_source: String,
    pinned_lnk: Option<String>,
    pinned_target: Option<String>,
    windows: Vec<TaskWindow>,
    rect: RECT,
}

impl AppGroup {
    fn is_running(&self) -> bool {
        !self.windows.is_empty()
    }
    fn is_active(&self) -> bool {
        self.windows.iter().any(|w| w.is_active)
    }
    fn active_hwnd(&self) -> Option<HWND> {
        self.windows.iter().find(|w| w.is_active).map(|w| w.hwnd)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HitTarget {
    None,
    Start,
    App(usize),
    Chevron,
    Weather,
    Network,
    Audio,
    Clock,
}

#[derive(Clone, Copy, Debug, Default)]
struct TrayRects {
    start: RECT,
    chevron: RECT,
    weather: RECT,
    network: RECT,
    audio: RECT,
    clock: RECT,
    sep_x: Option<i32>,
}

fn hit_test(rects: &TrayRects, app_rects: &[RECT], x: i32, y: i32) -> HitTarget {
    if rects.start.contains(x, y) {
        return HitTarget::Start;
    }
    for (i, r) in app_rects.iter().enumerate() {
        if r.contains(x, y) {
            return HitTarget::App(i);
        }
    }
    if rects.chevron.contains(x, y) {
        return HitTarget::Chevron;
    }
    if rects.weather.contains(x, y) {
        return HitTarget::Weather;
    }
    if rects.network.contains(x, y) {
        return HitTarget::Network;
    }
    if rects.audio.contains(x, y) {
        return HitTarget::Audio;
    }
    if rects.clock.contains(x, y) {
        return HitTarget::Clock;
    }
    HitTarget::None
}

struct CachedIcon {
    hicon: HICON,
    last_used: u64,
}

struct IconCache {
    entries: HashMap<String, CachedIcon>,
    tick: u64,
}

impl IconCache {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            tick: 0,
        }
    }

    fn get(&mut self, key: &str) -> Option<HICON> {
        self.tick += 1;
        let t = self.tick;
        if let Some(entry) = self.entries.get_mut(key) {
            entry.last_used = t;
            return Some(entry.hicon);
        }
        None
    }

    fn insert(&mut self, key: String, hicon: HICON) {
        if hicon == 0 {
            return;
        }
        self.tick += 1;
        if let Some(old) = self.entries.insert(
            key,
            CachedIcon {
                hicon,
                last_used: self.tick,
            },
        ) {
            unsafe {
                DestroyIcon(old.hicon);
            }
        }
        while self.entries.len() > ICON_CACHE_CAP {
            if let Some(oldest_key) = self
                .entries
                .iter()
                .min_by_key(|(_, v)| v.last_used)
                .map(|(k, _)| k.clone())
            {
                if let Some(evicted) = self.entries.remove(&oldest_key) {
                    unsafe {
                        DestroyIcon(evicted.hicon);
                    }
                }
            } else {
                break;
            }
        }
    }

    fn clear(&mut self) {
        for (_, v) in self.entries.drain() {
            unsafe {
                DestroyIcon(v.hicon);
            }
        }
    }
}

impl Drop for IconCache {
    fn drop(&mut self) {
        self.clear();
    }
}

struct MenuItemDef {
    id: usize,
    glyph: &'static str,
    label: &'static str,
    danger: bool,
    separator_before: bool,
}

const CHEVRON_ITEMS: &[MenuItemDef] = &[
    MenuItemDef { id: MENU_SETTINGS, glyph: "\u{E713}", label: "Ustawienia", danger: false, separator_before: false },
    MenuItemDef { id: MENU_FILES, glyph: "\u{E8B7}", label: "Ferris Files", danger: false, separator_before: false },
    MenuItemDef { id: MENU_TASKMGR, glyph: "\u{E9D9}", label: "Menedżer zadań", danger: false, separator_before: false },
    MenuItemDef { id: MENU_TERMINAL, glyph: "\u{E756}", label: "Terminal", danger: false, separator_before: false },
    MenuItemDef { id: MENU_SHOT, glyph: "\u{E722}", label: "Zrzut ekranu", danger: false, separator_before: false },
    MenuItemDef { id: MENU_POWER, glyph: "\u{E7E8}", label: "Menu zasilania", danger: false, separator_before: false },
    MenuItemDef { id: MENU_EXIT, glyph: "\u{E711}", label: "Zamknij", danger: true, separator_before: true },
];

struct MenuState {
    hwnd: HWND,
    owner_hwnd: HWND,
    dpi: u32,
    hover_idx: Option<usize>,
    tracking_leave: bool,
    item_rects: Vec<RECT>,
    font_text: HFONT,
    font_icon: HFONT,
    width: i32,
    height: i32,
}

struct AppState {
    hwnd: HWND,
    menu_hwnd: HWND,
    base_dir: PathBuf,
    dpi: u32,
    width: i32,
    height: i32,
    mon_rect: RECT,
    appbar_registered: bool,
    taskbar_created_msg: UINT,
    flags: CliFlags,
    fullscreen_hidden: bool,
    tracking_leave: bool,
    hover: HitTarget,

    // Cached backbuffer
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    mem_old_bmp: HGDIOBJ,
    buf_w: i32,
    buf_h: i32,

    // Cached ferris.png premultiplied DIB
    ferris_dc: HDC,
    ferris_bmp: HBITMAP,
    ferris_old_bmp: HGDIOBJ,
    ferris_size: i32,

    // Fonts
    font_icon: HFONT,
    font_time: HFONT,
    font_date: HFONT,
    font_weather: HFONT,
    font_badge: HFONT,

    // Data
    pinned: Vec<PinnedApp>,
    groups: Vec<AppGroup>,
    rects: TrayRects,
    icon_cache: IconCache,
    pid_cache: HashMap<DWORD, String>,

    // Tray states
    weather_temp: Option<i32>,
    weather_code: i32,
    weather_last_ms: u64,
    net_online: bool,
    net_last_ms: u64,
    volume_pct: i32,
    muted_restore_pct: i32,
    clock_str: String,
    date_str: String,

    // Hotkeys
    hotkeys_registered: bool,
}

// ---------------------------------------------------------------------------
// Wide string & Win32 utility helpers
// ---------------------------------------------------------------------------

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide_slice(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn resolve_base_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("ferris-launcher.exe").exists() || dir.join("ferris.png").exists() {
                return dir.to_path_buf();
            }
        }
    }
    let fallback = PathBuf::from(r"C:\Users\v3nn7\.config\ferris-bar");
    if fallback.exists() {
        return fallback;
    }
    std::env::var_os("USERPROFILE")
        .map(|p| PathBuf::from(p).join(".config").join("ferris-bar"))
        .unwrap_or(fallback)
}

fn resolve_ferris_png(base_dir: &Path) -> Option<PathBuf> {
    let candidates = [
        base_dir.join("ferris.png"),
        PathBuf::from(r"C:\Users\v3nn7\.config\ferris.png"),
        PathBuf::from(r"C:\Users\v3nn7\.config\ferris-bar\ferris.png"),
    ];
    candidates.into_iter().find(|p| p.exists())
}

fn launch_exe(path: &Path, args: Option<&str>) {
    let path_str = path.to_string_lossy();
    let mut cmd = match args {
        Some(a) if !a.is_empty() => format!("\"{path_str}\" {a}"),
        _ => format!("\"{path_str}\""),
    };
    let mut cmd_w = to_wide(&cmd);
    let cwd_w = path.parent().map(|d| to_wide(&d.to_string_lossy()));
    unsafe {
        AllowSetForegroundWindow(ASFW_ANY);
        let mut si: STARTUPINFOW = zeroed();
        si.cb = size_of::<STARTUPINFOW>() as DWORD;
        let mut pi: PROCESS_INFORMATION = zeroed();
        let ok = CreateProcessW(
            null(),
            cmd_w.as_mut_ptr(),
            null(),
            null(),
            0,
            CREATE_NO_WINDOW,
            null(),
            cwd_w.as_ref().map(|v| v.as_ptr()).unwrap_or(null()),
            &si,
            &mut pi,
        );
        if ok != 0 {
            if pi.h_process != 0 {
                CloseHandle(pi.h_process);
            }
            if pi.h_thread != 0 {
                CloseHandle(pi.h_thread);
            }
        } else {
            let op = to_wide("open");
            let file_w = to_wide(&path_str);
            let params_w = args.map(to_wide);
            ShellExecuteW(
                0,
                op.as_ptr(),
                file_w.as_ptr(),
                params_w.as_ref().map(|v| v.as_ptr()).unwrap_or(null()),
                null(),
                SW_SHOWNORMAL,
            );
            let _ = &mut cmd;
        }
    }
}

fn launch_tool(base_dir: &Path, exe_name: &str, args: Option<&str>) {
    let p = base_dir.join(exe_name);
    if p.exists() {
        launch_exe(&p, args);
    }
}

fn shell_open(target: &str) {
    unsafe {
        AllowSetForegroundWindow(ASFW_ANY);
        let op = to_wide("open");
        let file_w = to_wide(target);
        ShellExecuteW(0, op.as_ptr(), file_w.as_ptr(), null(), null(), SW_SHOWNORMAL);
    }
}

fn launch_terminal(base_dir: &Path) {
    let wt = std::env::var_os("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join(r"Microsoft\WindowsApps\wt.exe"));
    if let Some(p) = wt {
        if p.exists() {
            shell_open(&p.to_string_lossy());
            return;
        }
    }
    let sh = base_dir.join("ferris-sh.exe");
    if sh.exists() {
        shell_open(&sh.to_string_lossy());
        return;
    }
    shell_open("powershell.exe");
}

fn get_running_process_names() -> HashSet<String> {
    let mut set = HashSet::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap == 0 {
            return set;
        }
        let mut pe: PROCESSENTRY32W = zeroed();
        pe.dw_size = size_of::<PROCESSENTRY32W>() as DWORD;
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                let name = from_wide_slice(&pe.sz_exe_file).to_ascii_lowercase();
                if !name.is_empty() {
                    set.insert(name);
                }
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    set
}

fn count_monitors() -> usize {
    unsafe extern "system" fn cb(_: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
        let count = &mut *(lp as *mut usize);
        *count += 1;
        1
    }
    let mut count: usize = 0;
    unsafe {
        EnumDisplayMonitors(0, null(), Some(cb), &mut count as *mut usize as LPARAM);
    }
    count.max(1)
}

fn get_primary_monitor_rect() -> RECT {
    unsafe extern "system" fn cb(mon: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
        let mut mi: MONITORINFO = zeroed();
        mi.cb_size = size_of::<MONITORINFO>() as DWORD;
        if GetMonitorInfoW(mon, &mut mi) != 0 && (mi.dw_flags & MONITORINFOF_PRIMARY) != 0 {
            let out = &mut *(lp as *mut RECT);
            *out = mi.rc_monitor;
            return 0;
        }
        1
    }
    let mut out = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    unsafe {
        EnumDisplayMonitors(0, null(), Some(cb), &mut out as *mut RECT as LPARAM);
    }
    out
}

fn maybe_spawn_companions(base_dir: &Path) {
    let procs = get_running_process_names();
    if procs.contains("explorer.exe") {
        return;
    }
    if !procs.contains("ferris-desktop.exe") {
        let p = base_dir.join("ferris-desktop.exe");
        if p.exists() {
            launch_exe(&p, None);
        }
    }
    if count_monitors() > 1 && !procs.contains("ferris-secbar.exe") {
        let p = base_dir.join("ferris-secbar.exe");
        if p.exists() {
            launch_exe(&p, None);
        }
    }
    if !procs.contains("ferris-watchdog.exe") {
        let p = base_dir.join("ferris-watchdog.exe");
        if p.exists() {
            let pid = unsafe { GetCurrentProcessId() };
            launch_exe(&p, Some(&format!("--pid {pid}")));
        }
    }
}

fn get_process_path(hwnd: HWND, pid_cache: &mut HashMap<DWORD, String>) -> String {
    unsafe {
        let mut pid: DWORD = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return String::new();
        }
        if let Some(cached) = pid_cache.get(&pid) {
            return cached.clone();
        }
        let mut path = String::new();
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h != 0 {
            let mut buf = [0u16; 1024];
            let mut sz = buf.len() as DWORD;
            if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut sz) != 0 && sz > 0 {
                path = String::from_utf16_lossy(&buf[..sz as usize]);
            }
            CloseHandle(h);
        }
        if pid_cache.len() > 512 {
            pid_cache.clear();
        }
        pid_cache.insert(pid, path.clone());
        path
    }
}

fn is_window_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: DWORD = 0;
    unsafe {
        let hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut DWORD as *mut c_void,
            size_of::<DWORD>() as DWORD,
        );
        hr == 0 && cloaked != 0
    }
}

fn get_window_class(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if n > 0 {
        String::from_utf16_lossy(&buf[..n as usize])
    } else {
        String::new()
    }
}

fn get_window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if n > 0 {
        String::from_utf16_lossy(&buf[..n as usize])
    } else {
        String::new()
    }
}

fn is_primary_foreground_fullscreen(self_hwnd: HWND, pid_cache: &mut HashMap<DWORD, String>) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg == 0 || fg == self_hwnd || IsWindowVisible(fg) == 0 || IsIconic(fg) != 0 || IsZoomed(fg) != 0 {
            return false;
        }
        let mut pid: DWORD = 0;
        GetWindowThreadProcessId(fg, &mut pid);
        if pid == GetCurrentProcessId() {
            return false;
        }
        let cls = get_window_class(fg);
        if is_excluded_class(&cls) {
            return false;
        }
        let exe = get_process_path(fg, pid_cache);
        if is_excluded_process(&exe) {
            return false;
        }
        let title = get_window_title(fg);
        if matches!(title.as_str(), "Ferris Desktop" | "Ferris Secondary Bar" | "Ferris Start") {
            return false;
        }
        let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        if mon == 0 {
            return false;
        }
        let mut mi: MONITORINFO = zeroed();
        mi.cb_size = size_of::<MONITORINFO>() as DWORD;
        if GetMonitorInfoW(mon, &mut mi) == 0 || (mi.dw_flags & MONITORINFOF_PRIMARY) == 0 {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(fg, &mut r) == 0 {
            return false;
        }
        is_fullscreen_rect(r, mi.rc_monitor)
    }
}

// ---------------------------------------------------------------------------
// Pinned apps loader
// ---------------------------------------------------------------------------

fn icon_source_for_app(name: &str, target: &str, lnk: &str) -> String {
    let target_lower = target.to_ascii_lowercase();
    let name_lower = name.to_ascii_lowercase();
    if target_lower.ends_with("ferris-files.exe") || name_lower.contains("explorer") {
        return r"C:\Windows\explorer.exe".to_string();
    }
    if target_lower.ends_with("ferris-settings.exe") {
        return r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe".to_string();
    }
    if target_lower.ends_with("ferris-taskmgr.exe") {
        return r"C:\Windows\System32\taskmgr.exe".to_string();
    }
    if !target.is_empty() && Path::new(target).exists() {
        return target.to_string();
    }
    lnk.to_string()
}

fn load_pinned_from_dir(dir: &Path, out: &mut Vec<PinnedApp>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut lnks: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("lnk"))
                .unwrap_or(false)
        })
        .collect();
    lnks.sort_by(|a, b| {
        a.file_name()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .cmp(&b.file_name().unwrap_or_default().to_ascii_lowercase())
    });

    for lnk in lnks {
        let name = lnk
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let target = std::fs::read(&lnk)
            .ok()
            .and_then(|b| parse_lnk_target(&b))
            .unwrap_or_default();
        let key_basis = if !target.is_empty() {
            target.as_str()
        } else {
            name.as_str()
        };
        let group_key = if name.to_ascii_lowercase().contains("explorer") {
            "__explorer__".to_string()
        } else {
            canonical_group_key(key_basis, 0)
        };
        out.push(PinnedApp {
            name,
            lnk_path: lnk.to_string_lossy().into_owned(),
            target_path: target,
            group_key,
        });
    }
}

fn load_pinned_apps(base_dir: &Path) -> Vec<PinnedApp> {
    let mut out = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = PathBuf::from(appdata).join(
            r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar",
        );
        load_pinned_from_dir(&dir, &mut out);
    }
    if out.is_empty() {
        load_pinned_from_dir(&base_dir.join("pinned"), &mut out);
    }
    if out.is_empty() {
        let ff = base_dir.join("ferris-files.exe");
        if ff.exists() {
            out.push(PinnedApp {
                name: "Ferris Files".to_string(),
                lnk_path: String::new(),
                target_path: ff.to_string_lossy().into_owned(),
                group_key: "__explorer__".to_string(),
            });
        }
    }
    out
}

// ---------------------------------------------------------------------------
// GDI+ PNG decoder (loads ferris.png once -> shuts down GDI+ immediately!)
// ---------------------------------------------------------------------------

fn load_png_premul_dib(path: &Path, target_size: i32) -> (HDC, HBITMAP, HGDIOBJ, i32) {
    let sz = target_size.max(16);
    unsafe {
        let mut token: usize = 0;
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: null(),
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        if GdiplusStartup(&mut token, &input, null_mut()) != 0 {
            return (0, 0, 0, 0);
        }

        let wide_path = to_wide(&path.to_string_lossy());
        let mut src_img: *mut c_void = null_mut();
        if GdipCreateBitmapFromFile(wide_path.as_ptr(), &mut src_img) != 0 || src_img.is_null() {
            GdiplusShutdown(token);
            return (0, 0, 0, 0);
        }

        let screen = GetDC(0);
        let mem_dc = CreateCompatibleDC(screen);
        let bi = BITMAPINFO {
            bmi_header: BITMAPINFOHEADER {
                bi_size: size_of::<BITMAPINFOHEADER>() as DWORD,
                bi_width: sz,
                bi_height: -sz, // top-down matching GDI+ scan0 stride
                bi_planes: 1,
                bi_bit_count: 32,
                bi_compression: BI_RGB,
                bi_size_image: 0,
                bi_x_pels_per_meter: 0,
                bi_y_pels_per_meter: 0,
                bi_clr_used: 0,
                bi_clr_important: 0,
            },
            bmi_colors: [0],
        };
        let mut bits: *mut c_void = null_mut();
        let dib = CreateDIBSection(mem_dc, &bi, DIB_RGB_COLORS, &mut bits, 0, 0);
        ReleaseDC(0, screen);

        if dib == 0 || bits.is_null() {
            GdipDisposeImage(src_img);
            GdiplusShutdown(token);
            if mem_dc != 0 {
                DeleteDC(mem_dc);
            }
            return (0, 0, 0, 0);
        }

        std::ptr::write_bytes(bits as *mut u8, 0, (sz * sz * 4) as usize);
        let old_bmp = SelectObject(mem_dc, dib);

        let mut dst_bmp: *mut c_void = null_mut();
        if GdipCreateBitmapFromScan0(
            sz,
            sz,
            sz * 4,
            PIXEL_FORMAT_32BPP_PARGB,
            bits as *mut u8,
            &mut dst_bmp,
        ) == 0
            && !dst_bmp.is_null()
        {
            let mut g: *mut c_void = null_mut();
            if GdipGetImageGraphicsContext(dst_bmp, &mut g) == 0 && !g.is_null() {
                GdipSetInterpolationMode(g, INTERPOLATION_MODE_HIGH_QUALITY_BICUBIC);
                GdipSetPixelOffsetMode(g, PIXEL_OFFSET_MODE_HALF);
                GdipDrawImageRectI(g, src_img, 0, 0, sz, sz);
                GdipDeleteGraphics(g);
            }
            GdipDisposeImage(dst_bmp);
        }

        GdipDisposeImage(src_img);
        GdiplusShutdown(token);
        GdiFlush();

        (mem_dc, dib, old_bmp, sz)
    }
}

// ---------------------------------------------------------------------------
// Icons & shell helpers
// ---------------------------------------------------------------------------

fn fetch_shell_icon(path: &str, large: bool) -> HICON {
    if path.is_empty() {
        return 0;
    }
    let w = to_wide(path);
    let mut sfi: SHFILEINFOW = unsafe { zeroed() };
    let flags = SHGFI_ICON | if large { SHGFI_LARGEICON } else { SHGFI_SMALLICON };
    let r = unsafe { SHGetFileInfoW(w.as_ptr(), 0, &mut sfi, size_of::<SHFILEINFOW>() as UINT, flags) };
    if r != 0 {
        sfi.hicon
    } else {
        0
    }
}

fn fetch_window_icon(hwnd: HWND) -> HICON {
    unsafe {
        for wp in [ICON_BIG, ICON_SMALL2, ICON_SMALL] {
            let mut res: usize = 0;
            let ok = SendMessageTimeoutW(hwnd, WM_GETICON, wp, 0, SMTO_ABORTIFHUNG, 60, &mut res);
            if ok != 0 && res != 0 {
                let copy = CopyIcon(res as HICON);
                if copy != 0 {
                    return copy;
                }
            }
        }
        for idx in [GCLP_HICON, GCLP_HICONSM] {
            let h = GetClassLongPtrW(hwnd, idx);
            if h != 0 {
                let copy = CopyIcon(h as HICON);
                if copy != 0 {
                    return copy;
                }
            }
        }
        0
    }
}

fn get_group_icon(state: &mut AppState, group: &AppGroup) -> HICON {
    let cache_key = if !group.icon_source.is_empty() {
        group.icon_source.to_ascii_lowercase()
    } else {
        group.key.clone()
    };
    if let Some(h) = state.icon_cache.get(&cache_key) {
        return h;
    }
    let mut h: HICON = 0;
    if !group.icon_source.is_empty() {
        h = fetch_shell_icon(&group.icon_source, true);
    }
    if h == 0 {
        if let Some(w) = group.windows.first() {
            h = fetch_window_icon(w.hwnd);
        }
    }
    if h == 0 {
        if let Some(lnk) = &group.pinned_lnk {
            h = fetch_shell_icon(lnk, true);
        }
    }
    if h != 0 {
        state.icon_cache.insert(cache_key, h);
    }
    h
}

// ---------------------------------------------------------------------------
// Audio / Network / Weather / Clock refreshers
// ---------------------------------------------------------------------------

fn read_volume_pct() -> i32 {
    let mut word: DWORD = 0;
    let res = unsafe { waveOutGetVolume(WAVE_MAPPER, &mut word) };
    if res == 0 {
        volume_from_word(word)
    } else {
        50
    }
}

fn set_volume_pct(pct: i32) {
    let word = volume_to_word(pct);
    unsafe {
        waveOutSetVolume(WAVE_MAPPER, word);
    }
}

fn check_network_online() -> bool {
    match std::net::UdpSocket::bind("0.0.0.0:0") {
        Ok(sock) => sock.connect("1.1.1.1:80").is_ok(),
        Err(_) => false,
    }
}

fn refresh_weather(state: &mut AppState, force: bool) {
    let now = unsafe { GetTickCount64() };
    if !force && state.weather_last_ms != 0 && now.saturating_sub(state.weather_last_ms) < WEATHER_REFRESH_SECS * 1000 {
        return;
    }
    state.weather_last_ms = now;
    let mut candidates = Vec::new();
    if let Some(tmp) = std::env::var_os("TEMP") {
        candidates.push(PathBuf::from(tmp).join("ferris-weather.json"));
    }
    candidates.push(state.base_dir.join("weather_cache.json"));

    for p in candidates {
        if let Ok(text) = std::fs::read_to_string(&p) {
            if let Some((temp, code)) = parse_weather_json(&text) {
                state.weather_temp = Some(temp);
                state.weather_code = code;
                return;
            }
        }
    }
}

fn refresh_network(state: &mut AppState, force: bool) {
    let now = unsafe { GetTickCount64() };
    if !force && state.net_last_ms != 0 && now.saturating_sub(state.net_last_ms) < NET_REFRESH_SECS * 1000 {
        return;
    }
    state.net_last_ms = now;
    state.net_online = check_network_online();
}

fn refresh_clock(state: &mut AppState) -> bool {
    let mut st: SYSTEMTIME = unsafe { zeroed() };
    unsafe {
        GetLocalTime(&mut st);
    }
    let c = format_clock(st.w_hour, st.w_minute);
    let d = format_date(st.w_day, st.w_month, st.w_year);
    let changed = c != state.clock_str || d != state.date_str;
    if changed {
        state.clock_str = c;
        state.date_str = d;
    }
    changed
}

// ---------------------------------------------------------------------------
// EnumWindows & app grouping
// ---------------------------------------------------------------------------

struct EnumCtx<'a> {
    self_hwnd: HWND,
    menu_hwnd: HWND,
    fg_hwnd: HWND,
    self_pid: DWORD,
    pid_cache: &'a mut HashMap<DWORD, String>,
    found: Vec<TaskWindow>,
}

fn refresh_windows(state: &mut AppState) -> bool {
    unsafe extern "system" fn enum_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp as *mut EnumCtx);
        if hwnd == ctx.self_hwnd || hwnd == ctx.menu_hwnd || IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut pid: DWORD = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == ctx.self_pid {
            return 1;
        }
        if is_window_cloaked(hwnd) {
            return 1;
        }
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as DWORD;
        if (ex_style & WS_EX_TOOLWINDOW) != 0 && (ex_style & WS_EX_APPWINDOW) == 0 {
            return 1;
        }
        if GetWindow(hwnd, GW_OWNER) != 0 && (ex_style & WS_EX_APPWINDOW) == 0 {
            return 1;
        }
        let cls = get_window_class(hwnd);
        if is_excluded_class(&cls) {
            return 1;
        }
        let title = get_window_title(hwnd);
        if title.trim().is_empty() {
            return 1;
        }
        let exe_path = get_process_path(hwnd, ctx.pid_cache);
        if is_excluded_process(&exe_path) {
            return 1;
        }
        ctx.found.push(TaskWindow {
            hwnd,
            exe_path,
            is_active: hwnd == ctx.fg_hwnd,
            is_minimized: IsIconic(hwnd) != 0,
        });
        1
    }

    let fg = unsafe { GetForegroundWindow() };
    let self_pid = unsafe { GetCurrentProcessId() };
    let mut ctx = EnumCtx {
        self_hwnd: state.hwnd,
        menu_hwnd: state.menu_hwnd,
        fg_hwnd: fg,
        self_pid,
        pid_cache: &mut state.pid_cache,
        found: Vec::with_capacity(24),
    };
    unsafe {
        EnumWindows(Some(enum_cb), &mut ctx as *mut EnumCtx as LPARAM);
    }

    let mut groups: Vec<AppGroup> = Vec::with_capacity(state.pinned.len() + 8);
    let mut key_to_idx: HashMap<String, usize> = HashMap::new();

    for p in &state.pinned {
        let icon_src = icon_source_for_app(&p.name, &p.target_path, &p.lnk_path);
        let idx = groups.len();
        key_to_idx.insert(p.group_key.clone(), idx);
        groups.push(AppGroup {
            key: p.group_key.clone(),
            icon_source: icon_src,
            pinned_lnk: if p.lnk_path.is_empty() {
                None
            } else {
                Some(p.lnk_path.clone())
            },
            pinned_target: if p.target_path.is_empty() {
                None
            } else {
                Some(p.target_path.clone())
            },
            windows: Vec::new(),
            rect: RECT::default(),
        });
    }

    for w in ctx.found {
        let key = canonical_group_key(&w.exe_path, w.hwnd);
        if let Some(&idx) = key_to_idx.get(&key) {
            groups[idx].windows.push(w);
        } else if groups.len() < MAX_GROUPS {
            let icon_src = match key.as_str() {
                "__explorer__" => r"C:\Windows\explorer.exe".to_string(),
                "__settings__" => r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe".to_string(),
                "__taskmgr__" => r"C:\Windows\System32\taskmgr.exe".to_string(),
                _ => w.exe_path.clone(),
            };
            let idx = groups.len();
            key_to_idx.insert(key.clone(), idx);
            groups.push(AppGroup {
                key,
                icon_source: icon_src,
                pinned_lnk: None,
                pinned_target: None,
                windows: vec![w],
                rect: RECT::default(),
            });
        }
    }

    let old_groups = std::mem::replace(&mut state.groups, groups);
    layout_items(state);
    old_groups != state.groups
}

// ---------------------------------------------------------------------------
// Layout & Painting
// ---------------------------------------------------------------------------

fn layout_items(state: &mut AppState) {
    let d = state.dpi;
    let w = state.width;
    let h = state.height;
    let pad_y = dpi_scale(5, d);
    let pad_x = dpi_scale(8, d);
    let gap = dpi_scale(2, d);

    // Right tray cluster (right-to-left)
    let mut rx = w - dpi_scale(8, d);

    let clock_w = dpi_scale(82, d);
    state.rects.clock = RECT {
        left: rx - clock_w,
        top: pad_y,
        right: rx,
        bottom: h - pad_y,
    };
    rx = state.rects.clock.left - gap;

    let audio_w = dpi_scale(32, d);
    state.rects.audio = RECT {
        left: rx - audio_w,
        top: pad_y,
        right: rx,
        bottom: h - pad_y,
    };
    rx = state.rects.audio.left - gap;

    let net_w = dpi_scale(32, d);
    state.rects.network = RECT {
        left: rx - net_w,
        top: pad_y,
        right: rx,
        bottom: h - pad_y,
    };
    rx = state.rects.network.left - gap;

    let weather_w = if state.weather_temp.is_some() {
        dpi_scale(60, d)
    } else {
        dpi_scale(34, d)
    };
    state.rects.weather = RECT {
        left: rx - weather_w,
        top: pad_y,
        right: rx,
        bottom: h - pad_y,
    };
    rx = state.rects.weather.left - gap;

    let chev_w = dpi_scale(28, d);
    state.rects.chevron = RECT {
        left: rx - chev_w,
        top: pad_y,
        right: rx,
        bottom: h - pad_y,
    };
    let right_limit = state.rects.chevron.left - dpi_scale(10, d);

    // Left Start button
    let start_w = dpi_scale(44, d);
    state.rects.start = RECT {
        left: pad_x,
        top: pad_y,
        right: pad_x + start_w,
        bottom: h - pad_y,
    };

    // Center-left pinned + running app groups
    let btn_w = dpi_scale(42, d);
    let mut lx = state.rects.start.right + dpi_scale(8, d);
    let mut sep_x = None;
    let mut saw_pinned = false;

    for g in &mut state.groups {
        let is_pin = g.pinned_lnk.is_some() || g.pinned_target.is_some();
        if is_pin {
            saw_pinned = true;
        } else if saw_pinned && sep_x.is_none() {
            lx += dpi_scale(6, d);
            sep_x = Some(lx);
            lx += dpi_scale(7, d);
        }
        if lx + btn_w > right_limit {
            g.rect = RECT::default();
            continue;
        }
        g.rect = RECT {
            left: lx,
            top: pad_y,
            right: lx + btn_w,
            bottom: h - pad_y,
        };
        lx += btn_w + gap;
    }
    state.rects.sep_x = sep_x;
}

fn ensure_backbuffer(state: &mut AppState, hdc_ref: HDC) {
    if state.mem_dc != 0 && state.buf_w == state.width && state.buf_h == state.height {
        return;
    }
    unsafe {
        if state.mem_dc != 0 {
            if state.mem_old_bmp != 0 {
                SelectObject(state.mem_dc, state.mem_old_bmp);
            }
            if state.mem_bmp != 0 {
                DeleteObject(state.mem_bmp);
            }
            DeleteDC(state.mem_dc);
        }
        let dc = CreateCompatibleDC(hdc_ref);
        let bmp = CreateCompatibleBitmap(hdc_ref, state.width.max(1), state.height.max(1));
        let old = SelectObject(dc, bmp);
        state.mem_dc = dc;
        state.mem_bmp = bmp;
        state.mem_old_bmp = old;
        state.buf_w = state.width;
        state.buf_h = state.height;
    }
}

fn create_font(face: &str, px_height: i32, weight: i32) -> HFONT {
    let w = to_wide(face);
    unsafe {
        CreateFontW(
            -px_height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as DWORD,
            0,
            0,
            CLEARTYPE_QUALITY as DWORD,
            0,
            w.as_ptr(),
        )
    }
}

fn rebuild_resources(state: &mut AppState) {
    let d = state.dpi;
    unsafe {
        for f in [
            state.font_icon,
            state.font_time,
            state.font_date,
            state.font_weather,
            state.font_badge,
        ] {
            if f != 0 {
                DeleteObject(f);
            }
        }
    }
    state.font_icon = create_font("Segoe Fluent Icons", dpi_scale(15, d), FW_NORMAL);
    state.font_time = create_font("Segoe UI", dpi_scale(12, d), FW_SEMIBOLD);
    state.font_date = create_font("Segoe UI", dpi_scale(11, d), FW_NORMAL);
    state.font_weather = create_font("Segoe UI", dpi_scale(12, d), FW_NORMAL);
    state.font_badge = create_font("Segoe UI", dpi_scale(9, d), FW_SEMIBOLD);

    unsafe {
        if state.ferris_dc != 0 {
            if state.ferris_old_bmp != 0 {
                SelectObject(state.ferris_dc, state.ferris_old_bmp);
            }
            if state.ferris_bmp != 0 {
                DeleteObject(state.ferris_bmp);
            }
            DeleteDC(state.ferris_dc);
            state.ferris_dc = 0;
            state.ferris_bmp = 0;
            state.ferris_old_bmp = 0;
            state.ferris_size = 0;
        }
    }
    if let Some(png_path) = resolve_ferris_png(&state.base_dir) {
        let target = dpi_scale(30, d);
        let (dc, bmp, old, sz) = load_png_premul_dib(&png_path, target);
        state.ferris_dc = dc;
        state.ferris_bmp = bmp;
        state.ferris_old_bmp = old;
        state.ferris_size = sz;
    }
}

fn draw_round_fill(hdc: HDC, r: RECT, radius: i32, color: COLORREF) {
    unsafe {
        let brush = CreateSolidBrush(color);
        let pen = CreatePen(PS_NULL, 0, 0);
        let old_b = SelectObject(hdc, brush);
        let old_p = SelectObject(hdc, pen);
        RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        DeleteObject(brush);
        DeleteObject(pen);
    }
}

fn draw_text_centered(hdc: HDC, text: &str, mut r: RECT, font: HFONT, color: COLORREF) {
    let w: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        let old_f = SelectObject(hdc, font);
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, color);
        DrawTextW(
            hdc,
            w.as_ptr(),
            w.len() as i32,
            &mut r,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(hdc, old_f);
    }
}

fn paint_bar(state: &mut AppState, hdc_out: HDC) {
    ensure_backbuffer(state, hdc_out);
    let hdc = state.mem_dc;
    if hdc == 0 {
        return;
    }
    let d = state.dpi;
    let w = state.width;
    let h = state.height;
    let rad = dpi_scale(6, d);

    unsafe {
        // Background + 1px #303030 top hairline
        let bg_brush = CreateSolidBrush(COL_BG);
        let full = RECT { left: 0, top: 0, right: w, bottom: h };
        FillRect(hdc, &full, bg_brush);
        DeleteObject(bg_brush);

        let top_brush = CreateSolidBrush(COL_TOP_LINE);
        let top_line = RECT { left: 0, top: 0, right: w, bottom: 1 };
        FillRect(hdc, &top_line, top_brush);
        DeleteObject(top_brush);

        // Start button (ferris.png via AlphaBlend)
        if state.hover == HitTarget::Start {
            draw_round_fill(hdc, state.rects.start, rad, COL_BTN_HOVER);
        }
        if state.ferris_dc != 0 && state.ferris_size > 0 {
            let sz = state.ferris_size;
            let sx = state.rects.start.left + (state.rects.start.width() - sz) / 2;
            let sy = state.rects.start.top + (state.rects.start.height() - sz) / 2;
            let bf = BLENDFUNCTION {
                blend_op: AC_SRC_OVER,
                blend_flags: 0,
                source_constant_alpha: 255,
                alpha_format: AC_SRC_ALPHA,
            };
            AlphaBlend(hdc, sx, sy, sz, sz, state.ferris_dc, 0, 0, sz, sz, bf);
        } else {
            draw_text_centered(hdc, "\u{E80F}", state.rects.start, state.font_icon, COL_ACCENT);
        }

        // Optional separator between pinned & unpinned running apps
        if let Some(sx) = state.rects.sep_x {
            let sep_brush = CreateSolidBrush(COL_SEP);
            let sep_rc = RECT {
                left: sx,
                top: dpi_scale(13, d),
                right: sx + 1,
                bottom: h - dpi_scale(13, d),
            };
            FillRect(hdc, &sep_rc, sep_brush);
            DeleteObject(sep_brush);
        }

        // App buttons
        let icon_sz = dpi_scale(24, d);
        let count = state.groups.len();
        for i in 0..count {
            let r = state.groups[i].rect;
            if r.width() <= 0 {
                continue;
            }
            let active = state.groups[i].is_active();
            let running = state.groups[i].is_running();
            let win_count = state.groups[i].windows.len();
            let hovered = state.hover == HitTarget::App(i);

            if hovered {
                draw_round_fill(hdc, r, rad, COL_BTN_HOVER);
            } else if active {
                draw_round_fill(hdc, r, rad, COL_BTN_ACTIVE);
            }

            let g_clone = state.groups[i].clone();
            let hicon = get_group_icon(state, &g_clone);
            let ix = r.left + (r.width() - icon_sz) / 2;
            let iy = r.top + (r.height() - icon_sz) / 2;
            if hicon != 0 {
                DrawIconEx(hdc, ix, iy, hicon, icon_sz, icon_sz, 0, 0, DI_NORMAL);
            } else {
                let ph = RECT { left: ix + 2, top: iy + 2, right: ix + icon_sz - 2, bottom: iy + icon_sz - 2 };
                draw_round_fill(hdc, ph, dpi_scale(5, d), COL_PLACEHOLDER);
            }

            // Running / active bottom pill indicator
            if running {
                let pill_w = if active { dpi_scale(18, d) } else { dpi_scale(8, d) };
                let pill_h = dpi_scale(3, d);
                let px = r.left + (r.width() - pill_w) / 2;
                let py = h - dpi_scale(4, d);
                let pr = RECT { left: px, top: py, right: px + pill_w, bottom: py + pill_h };
                draw_round_fill(
                    hdc,
                    pr,
                    pill_h,
                    if active { COL_ACCENT } else { COL_INDICATOR_IDLE },
                );
            }

            // Group count badge (2..9+)
            if let Some(lbl) = badge_label(win_count) {
                let bsz = dpi_scale(14, d);
                let br = RECT {
                    left: r.right - bsz - dpi_scale(2, d),
                    top: r.top + dpi_scale(2, d),
                    right: r.right - dpi_scale(2, d),
                    bottom: r.top + bsz + dpi_scale(2, d),
                };
                draw_round_fill(hdc, br, bsz, COL_BADGE_BG);
                draw_text_centered(hdc, lbl, br, state.font_badge, COL_WHITE);
            }
        }

        // Right tray buttons
        if state.hover == HitTarget::Chevron {
            draw_round_fill(hdc, state.rects.chevron, rad, COL_BTN_HOVER);
        }
        draw_text_centered(hdc, "\u{E70E}", state.rects.chevron, state.font_icon, COL_TEXT);

        // Weather pill
        if state.hover == HitTarget::Weather {
            draw_round_fill(hdc, state.rects.weather, rad, COL_BTN_HOVER);
        }
        let wr = state.rects.weather;
        if let Some(t) = state.weather_temp {
            let icon_rc = RECT {
                left: wr.left + dpi_scale(4, d),
                top: wr.top,
                right: wr.left + dpi_scale(26, d),
                bottom: wr.bottom,
            };
            let txt_rc = RECT {
                left: icon_rc.right - dpi_scale(2, d),
                top: wr.top,
                right: wr.right - dpi_scale(3, d),
                bottom: wr.bottom,
            };
            draw_text_centered(hdc, weather_glyph(state.weather_code), icon_rc, state.font_icon, COL_TEXT);
            draw_text_centered(hdc, &format!("{t}°C"), txt_rc, state.font_weather, COL_TEXT);
        } else {
            draw_text_centered(hdc, "\u{E753}", wr, state.font_icon, COL_DATE);
        }

        // Network icon
        if state.hover == HitTarget::Network {
            draw_round_fill(hdc, state.rects.network, rad, COL_BTN_HOVER);
        }
        let net_glyph = if state.net_online { "\u{E839}" } else { "\u{F384}" };
        let net_col = if state.net_online { COL_TEXT } else { COL_DATE };
        draw_text_centered(hdc, net_glyph, state.rects.network, state.font_icon, net_col);

        // Audio icon
        if state.hover == HitTarget::Audio {
            draw_round_fill(hdc, state.rects.audio, rad, COL_BTN_HOVER);
        }
        let aud_glyph = if state.volume_pct <= 0 {
            "\u{E74F}"
        } else if state.volume_pct < 34 {
            "\u{E993}"
        } else if state.volume_pct < 67 {
            "\u{E994}"
        } else {
            "\u{E767}"
        };
        draw_text_centered(hdc, aud_glyph, state.rects.audio, state.font_icon, COL_TEXT);

        // Clock & Date
        if state.hover == HitTarget::Clock {
            draw_round_fill(hdc, state.rects.clock, rad, COL_BTN_HOVER);
        }
        let cr = state.rects.clock;
        let mid_y = cr.top + cr.height() / 2;
        let time_rc = RECT {
            left: cr.left,
            top: cr.top + dpi_scale(2, d),
            right: cr.right,
            bottom: mid_y + dpi_scale(1, d),
        };
        let date_rc = RECT {
            left: cr.left,
            top: mid_y - dpi_scale(1, d),
            right: cr.right,
            bottom: cr.bottom - dpi_scale(2, d),
        };
        draw_text_centered(hdc, &state.clock_str, time_rc, state.font_time, COL_TIME);
        draw_text_centered(hdc, &state.date_str, date_rc, state.font_date, COL_DATE);

        BitBlt(hdc_out, 0, 0, w, h, hdc, 0, 0, SRCCOPY);
    }
}

// ---------------------------------------------------------------------------
// AppBar & positioning
// ---------------------------------------------------------------------------

fn register_and_position_appbar(state: &mut AppState) {
    state.mon_rect = get_primary_monitor_rect();
    let d = unsafe {
        let wd = GetDpiForWindow(state.hwnd);
        if wd > 0 { wd } else { 96 }
    };
    state.dpi = d;
    let bar = compute_bar_rect(state.mon_rect, d, BAR_HEIGHT_DIP);
    state.width = bar.width();
    state.height = bar.height();

    if !state.flags.no_appbar {
        unsafe {
            let mut abd: APPBARDATA = zeroed();
            abd.cb_size = size_of::<APPBARDATA>() as DWORD;
            abd.hwnd = state.hwnd;
            abd.u_callback_message = WM_APPBAR_CB;
            if !state.appbar_registered {
                SHAppBarMessage(ABM_NEW, &mut abd);
                state.appbar_registered = true;
                hide_minimized_titlebars();
                kill_stray_explorer();
            }
            abd.u_edge = ABE_BOTTOM;
            abd.rc = bar;
            SHAppBarMessage(ABM_SETPOS, &mut abd);
            // SHAppBarMessage is a no-op without explorer.exe, so also set rcWork directly!
            let work = RECT {
                left: state.mon_rect.left,
                top: state.mon_rect.top,
                right: state.mon_rect.right,
                bottom: state.mon_rect.bottom - bar.height(),
            };
            set_work_area(work);
        }
    }

    let flags = SWP_NOACTIVATE | if state.fullscreen_hidden { SWP_HIDEWINDOW } else { SWP_SHOWWINDOW };
    unsafe {
        SetWindowPos(
            state.hwnd,
            HWND_TOPMOST,
            bar.left,
            bar.top,
            bar.width(),
            bar.height(),
            flags,
        );
    }
    rebuild_resources(state);
    layout_items(state);
}

fn unregister_appbar(state: &mut AppState) {
    if state.appbar_registered {
        unsafe {
            let mut abd: APPBARDATA = zeroed();
            abd.cb_size = size_of::<APPBARDATA>() as DWORD;
            abd.hwnd = state.hwnd;
            SHAppBarMessage(ABM_REMOVE, &mut abd);
        }
        state.appbar_registered = false;
    }
}

fn set_fullscreen_hidden(state: &mut AppState, hidden: bool) {
    if state.fullscreen_hidden == hidden {
        return;
    }
    state.fullscreen_hidden = hidden;
    unsafe {
        if hidden {
            ShowWindow(state.hwnd, SW_HIDE);
        } else {
            let bar = compute_bar_rect(state.mon_rect, state.dpi, BAR_HEIGHT_DIP);
            SetWindowPos(
                state.hwnd,
                HWND_TOPMOST,
                bar.left,
                bar.top,
                bar.width(),
                bar.height(),
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            refresh_windows(state);
            InvalidateRect(state.hwnd, null(), 0);
        }
    }
}

// ---------------------------------------------------------------------------
// Actions (clicking apps, tray items, hotkeys)
// ---------------------------------------------------------------------------

fn focus_window(hwnd: HWND) {
    unsafe {
        if IsWindow(hwnd) == 0 {
            return;
        }
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd);
    }
}

fn activate_or_launch_group(state: &AppState, idx: usize) {
    let Some(g) = state.groups.get(idx) else {
        return;
    };
    if g.windows.is_empty() {
        if let Some(target) = &g.pinned_target {
            let p = Path::new(target);
            if p.exists() {
                launch_exe(p, None);
                return;
            }
        }
        if let Some(lnk) = &g.pinned_lnk {
            shell_open(lnk);
        }
        return;
    }
    if g.windows.len() == 1 {
        let w = &g.windows[0];
        if w.is_active && !w.is_minimized {
            unsafe {
                ShowWindow(w.hwnd, SW_MINIMIZE);
            }
        } else {
            focus_window(w.hwnd);
        }
        return;
    }
    let active_idx = g.windows.iter().position(|w| w.is_active);
    if let Some(next) = next_cycle_index(g.windows.len(), active_idx) {
        focus_window(g.windows[next].hwnd);
    }
}

fn show_group_context_menu(state: &AppState, idx: usize) {
    let Some(g) = state.groups.get(idx) else {
        return;
    };
    unsafe {
        let menu = CreatePopupMenu();
        if menu == 0 {
            return;
        }
        let has_launch = g.pinned_target.is_some() || g.pinned_lnk.is_some();
        if has_launch {
            let s = to_wide("Nowe okno / Uruchom");
            AppendMenuW(menu, MF_STRING, CMD_LAUNCH, s.as_ptr());
        }
        if let Some(w) = g.windows.first() {
            if has_launch {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
            let r_s = to_wide("Przywróć");
            let m_s = to_wide("Minimalizuj");
            let c_s = to_wide("Zamknij okno");
            let k_s = to_wide("Zabij proces");
            AppendMenuW(menu, MF_STRING, CMD_RESTORE, r_s.as_ptr());
            AppendMenuW(menu, MF_STRING, CMD_MINIMIZE, m_s.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, CMD_CLOSE, c_s.as_ptr());
            AppendMenuW(menu, MF_STRING, CMD_KILL, k_s.as_ptr());
            let _ = w;
        }
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(state.hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_NONOTIFY | TPM_RETURNCMD,
            pt.x,
            pt.y,
            0,
            state.hwnd,
            null(),
        ) as usize;
        DestroyMenu(menu);
        match cmd {
            CMD_LAUNCH => {
                if let Some(t) = &g.pinned_target {
                    launch_exe(Path::new(t), None);
                } else if let Some(l) = &g.pinned_lnk {
                    shell_open(l);
                }
            }
            CMD_RESTORE => {
                if let Some(w) = g.windows.first() {
                    focus_window(w.hwnd);
                }
            }
            CMD_MINIMIZE => {
                for w in &g.windows {
                    ShowWindow(w.hwnd, SW_MINIMIZE);
                }
            }
            CMD_CLOSE => {
                for w in &g.windows {
                    PostMessageW(w.hwnd, WM_CLOSE, 0, 0);
                }
            }
            CMD_KILL => {
                let self_pid = GetCurrentProcessId();
                let mut seen: Vec<DWORD> = Vec::new();
                for w in &g.windows {
                    let mut pid: DWORD = 0;
                    GetWindowThreadProcessId(w.hwnd, &mut pid);
                    if pid != 0 && pid != self_pid && !seen.contains(&pid) {
                        seen.push(pid);
                        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
                        if h != 0 {
                            TerminateProcess(h, 1);
                            CloseHandle(h);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn handle_chevron_command(state: &AppState, cmd_id: usize) {
    match cmd_id {
        MENU_SETTINGS => launch_tool(&state.base_dir, "ferris-settings.exe", None),
        MENU_FILES => launch_tool(&state.base_dir, "ferris-files.exe", None),
        MENU_TASKMGR => launch_tool(&state.base_dir, "ferris-taskmgr.exe", None),
        MENU_TERMINAL => launch_terminal(&state.base_dir),
        MENU_SHOT => launch_tool(&state.base_dir, "ferris-shot.exe", None),
        MENU_POWER => launch_tool(&state.base_dir, "ferris-power.exe", None),
        MENU_EXIT => unsafe {
            PostMessageW(state.hwnd, WM_CLOSE, 0, 0);
        },
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Dark custom Win32 popup menu for chevron (^)
// ---------------------------------------------------------------------------

unsafe extern "system" fn menu_wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if MENU_PTR.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let ms = &mut *MENU_PTR;
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint_chevron_menu(ms, hdc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE => {
            if !ms.tracking_leave {
                let mut tme = TRACKMOUSEEVENT {
                    cb_size: size_of::<TRACKMOUSEEVENT>() as DWORD,
                    dw_flags: TME_LEAVE,
                    hwnd_track: hwnd,
                    dw_hover_time: 0,
                };
                TrackMouseEvent(&mut tme);
                ms.tracking_leave = true;
            }
            let x = (lp & 0xFFFF) as i16 as i32;
            let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
            let next = ms.item_rects.iter().position(|r| r.contains(x, y));
            if next != ms.hover_idx {
                ms.hover_idx = next;
                InvalidateRect(hwnd, null(), 0);
            }
            SetCursor(LoadCursorW(0, if next.is_some() { IDC_HAND } else { IDC_ARROW } as *const u16));
            0
        }
        WM_MOUSELEAVE => {
            ms.tracking_leave = false;
            if ms.hover_idx.is_some() {
                ms.hover_idx = None;
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            let x = (lp & 0xFFFF) as i16 as i32;
            let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
            if let Some(i) = ms.item_rects.iter().position(|r| r.contains(x, y)) {
                let id = CHEVRON_ITEMS[i].id;
                ShowWindow(hwnd, SW_HIDE);
                PostMessageW(ms.owner_hwnd, WM_APP_MENU_CMD, id, 0);
            }
            0
        }
        WM_KEYDOWN => {
            if wp as DWORD == VK_ESCAPE {
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_ACTIVATE => {
            if (wp & 0xFFFF) == WA_INACTIVE {
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn paint_chevron_menu(ms: &MenuState, hdc: HDC) {
    let d = ms.dpi;
    unsafe {
        let rc = RECT { left: 0, top: 0, right: ms.width, bottom: ms.height };
        let border_brush = CreateSolidBrush(COL_MENU_BORDER);
        FillRect(hdc, &rc, border_brush);
        DeleteObject(border_brush);

        let inner = RECT { left: 1, top: 1, right: ms.width - 1, bottom: ms.height - 1 };
        let bg_brush = CreateSolidBrush(COL_MENU_BG);
        FillRect(hdc, &inner, bg_brush);
        DeleteObject(bg_brush);

        for (i, def) in CHEVRON_ITEMS.iter().enumerate() {
            let ir = ms.item_rects[i];
            if def.separator_before {
                let sep_brush = CreateSolidBrush(COL_MENU_BORDER);
                let sep_rc = RECT {
                    left: dpi_scale(10, d),
                    top: ir.top - dpi_scale(5, d),
                    right: ms.width - dpi_scale(10, d),
                    bottom: ir.top - dpi_scale(4, d),
                };
                FillRect(hdc, &sep_rc, sep_brush);
                DeleteObject(sep_brush);
            }
            if ms.hover_idx == Some(i) {
                draw_round_fill(hdc, ir, dpi_scale(6, d), COL_MENU_HOVER);
            }
            let icon_rc = RECT {
                left: ir.left + dpi_scale(6, d),
                top: ir.top,
                right: ir.left + dpi_scale(32, d),
                bottom: ir.bottom,
            };
            let text_col = if def.danger { COL_MENU_DANGER } else { COL_MENU_TEXT };
            let icon_col = if def.danger { COL_MENU_DANGER } else { COL_MENU_MUTED };
            draw_text_centered(hdc, def.glyph, icon_rc, ms.font_icon, icon_col);

            let mut text_rc = RECT {
                left: icon_rc.right + dpi_scale(4, d),
                top: ir.top,
                right: ir.right - dpi_scale(8, d),
                bottom: ir.bottom,
            };
            let w: Vec<u16> = def.label.encode_utf16().collect();
            let old_f = SelectObject(hdc, ms.font_text);
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, text_col);
            DrawTextW(
                hdc,
                w.as_ptr(),
                w.len() as i32,
                &mut text_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            SelectObject(hdc, old_f);
        }
    }
}

fn ensure_chevron_menu(state: &mut AppState) -> HWND {
    unsafe {
        if !MENU_PTR.is_null() {
            return (*MENU_PTR).hwnd;
        }
        let d = state.dpi;
        let cls_w = to_wide("FerrisBarChevronMenuWnd");
        let hinst = GetModuleHandleW(null());
        let wc = WNDCLASSEXW {
            cb_size: size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfn_wnd_proc: Some(menu_wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinst,
            h_icon: 0,
            h_cursor: LoadCursorW(0, IDC_ARROW as *const u16),
            hbr_background: 0,
            lpsz_menu_name: null(),
            lpsz_class_name: cls_w.as_ptr(),
            h_icon_sm: 0,
        };
        RegisterClassExW(&wc);

        let w = dpi_scale(210, d);
        let row_h = dpi_scale(32, d);
        let pad = dpi_scale(6, d);
        let mut y = pad;
        let mut rects = Vec::with_capacity(CHEVRON_ITEMS.len());
        for def in CHEVRON_ITEMS {
            if def.separator_before {
                y += dpi_scale(9, d);
            }
            rects.push(RECT { left: pad, top: y, right: w - pad, bottom: y + row_h });
            y += row_h + dpi_scale(1, d);
        }
        let h = y + pad;

        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            cls_w.as_ptr(),
            to_wide("Ferris Menu").as_ptr(),
            WS_POPUP,
            0,
            0,
            w,
            h,
            0,
            0,
            hinst,
            null_mut(),
        );
        let round: i32 = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &round as *const i32 as *const c_void,
            size_of::<i32>() as DWORD,
        );

        let ms = Box::new(MenuState {
            hwnd,
            owner_hwnd: state.hwnd,
            dpi: d,
            hover_idx: None,
            tracking_leave: false,
            item_rects: rects,
            font_text: create_font("Segoe UI", dpi_scale(13, d), FW_NORMAL),
            font_icon: create_font("Segoe Fluent Icons", dpi_scale(14, d), FW_NORMAL),
            width: w,
            height: h,
        });
        MENU_PTR = Box::into_raw(ms);
        state.menu_hwnd = hwnd;
        hwnd
    }
}

fn toggle_chevron_menu(state: &mut AppState) {
    let hwnd = ensure_chevron_menu(state);
    unsafe {
        if IsWindowVisible(hwnd) != 0 {
            ShowWindow(hwnd, SW_HIDE);
            return;
        }
        let ms = &mut *MENU_PTR;
        ms.hover_idx = None;
        let bar = compute_bar_rect(state.mon_rect, state.dpi, BAR_HEIGHT_DIP);
        let cx = bar.left + state.rects.chevron.left + state.rects.chevron.width() / 2;
        let mut x = cx - ms.width / 2;
        if x + ms.width > state.mon_rect.right - 4 {
            x = state.mon_rect.right - ms.width - 4;
        }
        if x < state.mon_rect.left + 4 {
            x = state.mon_rect.left + 4;
        }
        let y = bar.top - ms.height - dpi_scale(6, state.dpi);
        SetWindowPos(hwnd, HWND_TOPMOST, x, y, ms.width, ms.height, SWP_SHOWWINDOW);
        SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, null(), 0);
    }
}

// ---------------------------------------------------------------------------
// Global hotkeys & lightweight WH_KEYBOARD_LL hook
// ---------------------------------------------------------------------------

unsafe extern "system" fn ll_keyboard_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 && lp != 0 {
        let kb = &*(lp as *const KBDLLHOOKSTRUCT);
        if (kb.flags & LLKHF_INJECTED) == 0 {
            let msg = wp as UINT;
            let vk = kb.vk_code;
            let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

            // Ctrl+Shift+Esc -> ferris-taskmgr.exe (swallow so Windows doesn't open taskmgr.exe)
            if is_down && vk == VK_ESCAPE {
                let ctrl = (GetAsyncKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
                let shift = (GetAsyncKeyState(VK_SHIFT) as u16 & 0x8000) != 0;
                let alt = (kb.flags & LLKHF_ALTDOWN) != 0;
                if ctrl && shift && !alt && !LWIN_DOWN.load(Ordering::Relaxed) && !RWIN_DOWN.load(Ordering::Relaxed) {
                    let target = HOOK_TARGET_HWND.load(Ordering::Relaxed);
                    if target != 0 {
                        PostMessageW(target, WM_APP_TASKMGR, 0, 0);
                        return 1;
                    }
                }
            }

            // Alt+Tab -> ferris-alttab.exe
            if is_down && vk == VK_TAB && (kb.flags & LLKHF_ALTDOWN) != 0 {
                let ctrl = (GetAsyncKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
                if !ctrl && !LWIN_DOWN.load(Ordering::Relaxed) && !RWIN_DOWN.load(Ordering::Relaxed) {
                    let target = HOOK_TARGET_HWND.load(Ordering::Relaxed);
                    if target != 0 {
                        PostMessageW(target, WM_APP_ALTTAB, 0, 0);
                        return 1;
                    }
                }
            }

            // Solo Win tap -> ferris-launcher.exe
            if vk == VK_LWIN || vk == VK_RWIN {
                let flag = if vk == VK_LWIN { &LWIN_DOWN } else { &RWIN_DOWN };
                if is_down {
                    let was_any = LWIN_DOWN.load(Ordering::Relaxed) || RWIN_DOWN.load(Ordering::Relaxed);
                    flag.store(true, Ordering::Relaxed);
                    if !was_any {
                        WIN_COMBO_USED.store(false, Ordering::Relaxed);
                        WIN_DOWN_TIME_MS.store(kb.time, Ordering::Relaxed);
                    }
                } else if is_up {
                    flag.store(false, Ordering::Relaxed);
                    let still_down = LWIN_DOWN.load(Ordering::Relaxed) || RWIN_DOWN.load(Ordering::Relaxed);
                    if !still_down && !WIN_COMBO_USED.load(Ordering::Relaxed) {
                        let elapsed = kb.time.wrapping_sub(WIN_DOWN_TIME_MS.load(Ordering::Relaxed));
                        if elapsed <= 500 {
                            let target = HOOK_TARGET_HWND.load(Ordering::Relaxed);
                            if target != 0 {
                                PostMessageW(target, WM_APP_LAUNCHER, 0, 0);
                            }
                        }
                    }
                }
            } else if is_down && (LWIN_DOWN.load(Ordering::Relaxed) || RWIN_DOWN.load(Ordering::Relaxed)) {
                WIN_COMBO_USED.store(true, Ordering::Relaxed);
            }
        }
    }
    CallNextHookEx(HOOK_HANDLE.load(Ordering::Relaxed), code, wp, lp)
}

fn install_hotkeys(state: &mut AppState) {
    if state.flags.no_hotkeys {
        return;
    }
    unsafe {
        RegisterHotKey(state.hwnd, HK_PRTSC_ID, 0, VK_SNAPSHOT);
        RegisterHotKey(state.hwnd, HK_WINV_ID, MOD_WIN | MOD_NOREPEAT, VK_V);
        RegisterHotKey(state.hwnd, HK_WINR_ID, MOD_WIN | MOD_NOREPEAT, VK_R);
        RegisterHotKey(state.hwnd, HK_TASKMGR_ID, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, VK_ESCAPE);
        state.hotkeys_registered = true;

        HOOK_TARGET_HWND.store(state.hwnd, Ordering::Relaxed);
        let hinst = GetModuleHandleW(null());
        let hhk = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), hinst, 0);
        HOOK_HANDLE.store(hhk, Ordering::Relaxed);
    }
}

fn remove_hotkeys(state: &mut AppState) {
    unsafe {
        let hhk = HOOK_HANDLE.swap(0, Ordering::Relaxed);
        if hhk != 0 {
            UnhookWindowsHookEx(hhk);
        }
        HOOK_TARGET_HWND.store(0, Ordering::Relaxed);
        if state.hotkeys_registered {
            UnregisterHotKey(state.hwnd, HK_PRTSC_ID);
            UnregisterHotKey(state.hwnd, HK_WINV_ID);
            UnregisterHotKey(state.hwnd, HK_WINR_ID);
            UnregisterHotKey(state.hwnd, HK_TASKMGR_ID);
            state.hotkeys_registered = false;
        }
    }
}

// ---------------------------------------------------------------------------
// Main bar WndProc
// ---------------------------------------------------------------------------

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if APP_PTR.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let state = &mut *APP_PTR;

    if msg == state.taskbar_created_msg && state.taskbar_created_msg != 0 {
        state.appbar_registered = false;
        register_and_position_appbar(state);
        return 0;
    }

    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint_bar(state, hdc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_SIZE => {
            let mut rc = RECT::default();
            GetClientRect(hwnd, &mut rc);
            if rc.width() > 0 && rc.height() > 0 {
                state.width = rc.width();
                state.height = rc.height();
                layout_items(state);
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED => {
            register_and_position_appbar(state);
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_APPBAR_CB => {
            if wp == ABN_POSCHANGED {
                register_and_position_appbar(state);
            } else if wp == ABN_FULLSCREENAPP {
                let fs = if lp != 0 {
                    is_primary_foreground_fullscreen(hwnd, &mut state.pid_cache)
                } else {
                    false
                };
                set_fullscreen_hidden(state, fs);
            }
            0
        }
        WM_APP_LAUNCHER => {
            launch_tool(&state.base_dir, "ferris-launcher.exe", None);
            0
        }
        WM_APP_ALTTAB => {
            launch_tool(&state.base_dir, "ferris-alttab.exe", None);
            0
        }
        WM_APP_TASKMGR => {
            launch_tool(&state.base_dir, "ferris-taskmgr.exe", None);
            0
        }
        WM_APP_MENU_CMD => {
            handle_chevron_command(state, wp);
            0
        }
        WM_HOTKEY => {
            match wp as i32 {
                HK_PRTSC_ID => launch_tool(&state.base_dir, "ferris-shot.exe", None),
                HK_WINV_ID => launch_tool(&state.base_dir, "ferris-clip-ui.exe", None),
                HK_WINR_ID => launch_tool(&state.base_dir, "ferris-run.exe", None),
                HK_TASKMGR_ID => launch_tool(&state.base_dir, "ferris-taskmgr.exe", None),
                _ => {}
            }
            0
        }
        WM_TIMER => {
            if wp == SMOKE_EXIT_TIMER_ID {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                return 0;
            }
            if wp == REFRESH_TIMER_ID {
                let fs = is_primary_foreground_fullscreen(hwnd, &mut state.pid_cache);
                set_fullscreen_hidden(state, fs);
                if state.fullscreen_hidden {
                    return 0;
                }
                let prev_w_temp = state.weather_temp;
                let prev_w_code = state.weather_code;
                let prev_net = state.net_online;
                let win_changed = refresh_windows(state);
                let clock_changed = refresh_clock(state);
                refresh_weather(state, false);
                refresh_network(state, false);
                let new_vol = read_volume_pct();
                let vol_changed = new_vol != state.volume_pct;
                state.volume_pct = new_vol;
                if win_changed
                    || clock_changed
                    || vol_changed
                    || state.weather_temp != prev_w_temp
                    || state.weather_code != prev_w_code
                    || state.net_online != prev_net
                {
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            if !state.tracking_leave {
                let mut tme = TRACKMOUSEEVENT {
                    cb_size: size_of::<TRACKMOUSEEVENT>() as DWORD,
                    dw_flags: TME_LEAVE,
                    hwnd_track: hwnd,
                    dw_hover_time: 0,
                };
                TrackMouseEvent(&mut tme);
                state.tracking_leave = true;
            }
            let x = (lp & 0xFFFF) as i16 as i32;
            let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
            let app_rects: Vec<RECT> = state.groups.iter().map(|g| g.rect).collect();
            let hit = hit_test(&state.rects, &app_rects, x, y);
            if hit != state.hover {
                state.hover = hit;
                InvalidateRect(hwnd, null(), 0);
            }
            let cur = if hit != HitTarget::None { IDC_HAND } else { IDC_ARROW };
            SetCursor(LoadCursorW(0, cur as *const u16));
            0
        }
        WM_MOUSELEAVE => {
            state.tracking_leave = false;
            if state.hover != HitTarget::None {
                state.hover = HitTarget::None;
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            let x = (lp & 0xFFFF) as i16 as i32;
            let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
            let app_rects: Vec<RECT> = state.groups.iter().map(|g| g.rect).collect();
            match hit_test(&state.rects, &app_rects, x, y) {
                HitTarget::Start => launch_tool(&state.base_dir, "ferris-launcher.exe", None),
                HitTarget::App(idx) => {
                    activate_or_launch_group(state, idx);
                    refresh_windows(state);
                    InvalidateRect(hwnd, null(), 0);
                }
                HitTarget::Chevron => toggle_chevron_menu(state),
                HitTarget::Weather => launch_tool(&state.base_dir, "ferris-weather.exe", None),
                HitTarget::Network => launch_tool(&state.base_dir, "ferris-network.exe", None),
                HitTarget::Audio => launch_tool(&state.base_dir, "ferris-audio.exe", None),
                HitTarget::Clock => launch_tool(&state.base_dir, "ferris-calendar.exe", None),
                HitTarget::None => {}
            }
            0
        }
        WM_RBUTTONUP => {
            let x = (lp & 0xFFFF) as i16 as i32;
            let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
            let app_rects: Vec<RECT> = state.groups.iter().map(|g| g.rect).collect();
            match hit_test(&state.rects, &app_rects, x, y) {
                HitTarget::App(idx) => show_group_context_menu(state, idx),
                HitTarget::Clock => launch_tool(&state.base_dir, "ferris-notifs.exe", None),
                HitTarget::Chevron => toggle_chevron_menu(state),
                _ => {}
            }
            0
        }
        WM_MBUTTONUP => {
            let x = (lp & 0xFFFF) as i16 as i32;
            let y = ((lp >> 16) & 0xFFFF) as i16 as i32;
            if state.rects.audio.contains(x, y) {
                if state.volume_pct > 0 {
                    state.muted_restore_pct = state.volume_pct;
                    state.volume_pct = 0;
                } else {
                    state.volume_pct = state.muted_restore_pct.max(20);
                }
                set_volume_pct(state.volume_pct);
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp >> 16) & 0xFFFF) as i16 as i32;
            let ticks = delta / 120;
            if ticks != 0 {
                let next = volume_step(state.volume_pct, ticks);
                state.volume_pct = next;
                set_volume_pct(next);
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_CLOSE => {
            KillTimer(hwnd, REFRESH_TIMER_ID);
            if state.flags.test_exit_ms.is_some() {
                KillTimer(hwnd, SMOKE_EXIT_TIMER_ID);
            }
            remove_hotkeys(state);
            unregister_appbar(state);
            if state.menu_hwnd != 0 {
                DestroyWindow(state.menu_hwnd);
                state.menu_hwnd = 0;
            }
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        WM_NULL => 0,
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flags = parse_cli_flags(&args);

    unsafe {
        // Single-instance Mutex
        let mutex_name = to_wide(r"Local\FerrisBarRust_SingleInstance");
        let mutex = CreateMutexW(null(), 1, mutex_name.as_ptr());
        if mutex == 0 {
            return;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(mutex);
            return;
        }

        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let base_dir = resolve_base_dir();
        if !flags.no_spawn {
            maybe_spawn_companions(&base_dir);
        }

        let hinst = GetModuleHandleW(null());
        let cls_name = to_wide("FerrisBarRustWnd");
        let wc = WNDCLASSEXW {
            cb_size: size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfn_wnd_proc: Some(wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinst,
            h_icon: 0,
            h_cursor: LoadCursorW(0, IDC_ARROW as *const u16),
            hbr_background: 0,
            lpsz_menu_name: null(),
            lpsz_class_name: cls_name.as_ptr(),
            h_icon_sm: 0,
        };
        RegisterClassExW(&wc);

        let mon = get_primary_monitor_rect();
        let init_bar = compute_bar_rect(mon, 96, BAR_HEIGHT_DIP);
        let title = to_wide("Ferris Bar");
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            cls_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            init_bar.left,
            init_bar.top,
            init_bar.width(),
            init_bar.height(),
            0,
            0,
            hinst,
            null_mut(),
        );
        if hwnd == 0 {
            CloseHandle(mutex);
            return;
        }

        let taskbar_created_msg = RegisterWindowMessageW(to_wide("TaskbarCreated").as_ptr());
        let pinned = load_pinned_apps(&base_dir);

        let mut state = Box::new(AppState {
            hwnd,
            menu_hwnd: 0,
            base_dir,
            dpi: 96,
            width: init_bar.width(),
            height: init_bar.height(),
            mon_rect: mon,
            appbar_registered: false,
            taskbar_created_msg,
            flags: flags.clone(),
            fullscreen_hidden: false,
            tracking_leave: false,
            hover: HitTarget::None,
            mem_dc: 0,
            mem_bmp: 0,
            mem_old_bmp: 0,
            buf_w: 0,
            buf_h: 0,
            ferris_dc: 0,
            ferris_bmp: 0,
            ferris_old_bmp: 0,
            ferris_size: 0,
            font_icon: 0,
            font_time: 0,
            font_date: 0,
            font_weather: 0,
            font_badge: 0,
            pinned,
            groups: Vec::new(),
            rects: TrayRects::default(),
            icon_cache: IconCache::new(),
            pid_cache: HashMap::new(),
            weather_temp: None,
            weather_code: 122,
            weather_last_ms: 0,
            net_online: true,
            net_last_ms: 0,
            volume_pct: read_volume_pct(),
            muted_restore_pct: 50,
            clock_str: String::new(),
            date_str: String::new(),
            hotkeys_registered: false,
        });

        APP_PTR = &mut *state;
        register_and_position_appbar(&mut state);
        refresh_clock(&mut state);
        refresh_weather(&mut state, true);
        refresh_network(&mut state, true);
        refresh_windows(&mut state);
        install_hotkeys(&mut state);

        SetTimer(hwnd, REFRESH_TIMER_ID, REFRESH_INTERVAL_MS, null());
        if let Some(ms) = state.flags.test_exit_ms {
            SetTimer(hwnd, SMOKE_EXIT_TIMER_ID, ms, null());
        }
        InvalidateRect(hwnd, null(), 0);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        // Clean up GDI resources
        remove_hotkeys(&mut state);
        unregister_appbar(&mut state);
        state.icon_cache.clear();
        if state.mem_dc != 0 {
            if state.mem_old_bmp != 0 {
                SelectObject(state.mem_dc, state.mem_old_bmp);
            }
            if state.mem_bmp != 0 {
                DeleteObject(state.mem_bmp);
            }
            DeleteDC(state.mem_dc);
        }
        if state.ferris_dc != 0 {
            if state.ferris_old_bmp != 0 {
                SelectObject(state.ferris_dc, state.ferris_old_bmp);
            }
            if state.ferris_bmp != 0 {
                DeleteObject(state.ferris_bmp);
            }
            DeleteDC(state.ferris_dc);
        }
        for f in [
            state.font_icon,
            state.font_time,
            state.font_date,
            state.font_weather,
            state.font_badge,
        ] {
            if f != 0 {
                DeleteObject(f);
            }
        }
        APP_PTR = null_mut();
        if !MENU_PTR.is_null() {
            let ms = Box::from_raw(MENU_PTR);
            if ms.font_text != 0 {
                DeleteObject(ms.font_text);
            }
            if ms.font_icon != 0 {
                DeleteObject(ms.font_icon);
            }
            MENU_PTR = null_mut();
        }
        CloseHandle(mutex);
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_canonical_group_key_merges_replacements() {
        assert_eq!(canonical_group_key(r"C:\Windows\explorer.exe", 1), "__explorer__");
        assert_eq!(
            canonical_group_key(r"C:\Users\v3nn7\.config\ferris-bar\ferris-files.exe", 2),
            "__explorer__"
        );
        assert_eq!(
            canonical_group_key(r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe", 3),
            "__settings__"
        );
        assert_eq!(
            canonical_group_key(r"C:\Users\v3nn7\.config\ferris-bar\ferris-settings.exe", 4),
            "__settings__"
        );
        assert_eq!(canonical_group_key(r"C:\Windows\System32\taskmgr.exe", 5), "__taskmgr__");
        assert_eq!(
            canonical_group_key(r"C:\Users\v3nn7\.config\ferris-bar\ferris-taskmgr.exe", 6),
            "__taskmgr__"
        );
        assert_eq!(canonical_group_key(r"C:\Program Files\Brave\brave.exe", 7), "brave");
        assert_eq!(canonical_group_key("", 42), "__hwnd_42");
    }

    #[test]
    fn test_is_excluded_process() {
        assert!(is_excluded_process(r"C:\x\ferris-desktop.exe"));
        assert!(is_excluded_process(r"C:\x\ferris-secbar.exe"));
        assert!(is_excluded_process(r"C:\x\ferris-watchdog.exe"));
        assert!(is_excluded_process(r"C:\x\ferris-launcher.exe"));
        assert!(is_excluded_process(r"C:\x\ferris-clip-ui.exe"));
        assert!(is_excluded_process(r"C:\x\ferris-alttab.exe"));
        assert!(is_excluded_process(r"C:\x\ferris-weather.exe"));
        assert!(is_excluded_process(r"C:\x\ferris-bar.exe"));
        assert!(!is_excluded_process(r"C:\x\ferris-files.exe"));
        assert!(!is_excluded_process(r"C:\x\ferris-settings.exe"));
        assert!(!is_excluded_process(r"C:\x\ferris-taskmgr.exe"));
        assert!(!is_excluded_process(r"C:\Program Files\Discord\Discord.exe"));
    }

    #[test]
    fn test_badge_label() {
        assert_eq!(badge_label(0), None);
        assert_eq!(badge_label(1), None);
        assert_eq!(badge_label(2), Some("2"));
        assert_eq!(badge_label(9), Some("9"));
        assert_eq!(badge_label(10), Some("9+"));
        assert_eq!(badge_label(99), Some("9+"));
    }

    #[test]
    fn test_next_cycle_index() {
        assert_eq!(next_cycle_index(0, None), None);
        assert_eq!(next_cycle_index(3, None), Some(0));
        assert_eq!(next_cycle_index(3, Some(0)), Some(1));
        assert_eq!(next_cycle_index(3, Some(2)), Some(0));
    }

    #[test]
    fn test_dpi_and_bar_rect() {
        let mon = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        assert_eq!(compute_bar_rect(mon, 96, 48), RECT { left: 0, top: 1032, right: 1920, bottom: 1080 });
        assert_eq!(compute_bar_rect(mon, 120, 48), RECT { left: 0, top: 1020, right: 1920, bottom: 1080 });
        assert_eq!(compute_bar_rect(mon, 144, 48), RECT { left: 0, top: 1008, right: 1920, bottom: 1080 });
        assert_eq!(compute_bar_rect(mon, 192, 48), RECT { left: 0, top: 984, right: 1920, bottom: 1080 });
    }

    #[test]
    fn test_is_fullscreen_rect() {
        let mon = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        assert!(is_fullscreen_rect(mon, mon));
        assert!(is_fullscreen_rect(RECT { left: 1, top: 1, right: 1919, bottom: 1079 }, mon));
        assert!(!is_fullscreen_rect(RECT { left: 0, top: 0, right: 1920, bottom: 1032 }, mon));
        assert!(!is_fullscreen_rect(RECT { left: 100, top: 100, right: 900, bottom: 700 }, mon));
    }

    #[test]
    fn test_volume_helpers() {
        assert_eq!(volume_step(50, 1), 52);
        assert_eq!(volume_step(99, 2), 100);
        assert_eq!(volume_step(1, -2), 0);
        for pct in [0, 2, 25, 50, 75, 100] {
            let w = volume_to_word(pct);
            assert_eq!(volume_from_word(w), pct);
        }
    }

    #[test]
    fn test_format_clock_date() {
        assert_eq!(format_clock(7, 5), "07:05");
        assert_eq!(format_clock(23, 59), "23:59");
        assert_eq!(format_date(3, 4, 2026), "03.04.2026");
        assert_eq!(format_date(20, 12, 2026), "20.12.2026");
    }

    #[test]
    fn test_parse_weather_json() {
        let wttr = r#"{"current_condition":[{"temp_C":"6","weatherCode":"122","humidity":"88"}]}"#;
        assert_eq!(parse_weather_json(wttr), Some((6, 122)));
        let flat = r#"{"temp_C": "-3", "weatherCode": "338"}"#;
        assert_eq!(parse_weather_json(flat), Some((-3, 338)));
        assert_eq!(parse_weather_json("{}"), None);
    }

    #[test]
    fn test_parse_lnk_target_ascii_linkinfo() {
        let mut buf = vec![0u8; 76];
        buf[0..4].copy_from_slice(&0x4Cu32.to_le_bytes()); // HeaderSize
        buf[20..24].copy_from_slice(&0x02u32.to_le_bytes()); // HasLinkInfo only
        let target = b"C:\\Apps\\brave.exe\0";
        let info_hdr_size = 28u32;
        let info_size = info_hdr_size + target.len() as u32;
        buf.extend_from_slice(&info_size.to_le_bytes());
        buf.extend_from_slice(&info_hdr_size.to_le_bytes());
        buf.extend_from_slice(&0x01u32.to_le_bytes()); // VolumeIDAndLocalBasePath
        buf.extend_from_slice(&0u32.to_le_bytes()); // VolumeIDOffset
        buf.extend_from_slice(&info_hdr_size.to_le_bytes()); // LocalBasePathOffset
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(target);
        assert_eq!(parse_lnk_target(&buf).as_deref(), Some(r"C:\Apps\brave.exe"));
        assert_eq!(parse_lnk_target(&buf[..20]), None);
    }

    #[test]
    fn test_parse_lnk_target_unicode_linkinfo() {
        let mut buf = vec![0u8; 76];
        buf[0..4].copy_from_slice(&0x4Cu32.to_le_bytes());
        buf[20..24].copy_from_slice(&0x02u32.to_le_bytes());
        let wide: Vec<u8> = "C:\\Ferris\\ferris-files.exe\0"
            .encode_utf16()
            .flat_map(|c| c.to_le_bytes())
            .collect();
        let info_hdr_size = 0x24u32;
        let info_size = info_hdr_size + wide.len() as u32;
        buf.extend_from_slice(&info_size.to_le_bytes());
        buf.extend_from_slice(&info_hdr_size.to_le_bytes());
        buf.extend_from_slice(&0x01u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes()); // LocalBasePathOffset
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&info_hdr_size.to_le_bytes()); // LocalBasePathOffsetUnicode
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&wide);
        assert_eq!(
            parse_lnk_target(&buf).as_deref(),
            Some(r"C:\Ferris\ferris-files.exe")
        );
    }

    #[test]
    fn test_hit_test_and_cli_flags() {
        let rects = TrayRects {
            start: RECT { left: 8, top: 5, right: 52, bottom: 43 },
            chevron: RECT { left: 1650, top: 5, right: 1678, bottom: 43 },
            weather: RECT { left: 1680, top: 5, right: 1740, bottom: 43 },
            network: RECT { left: 1742, top: 5, right: 1774, bottom: 43 },
            audio: RECT { left: 1776, top: 5, right: 1808, bottom: 43 },
            clock: RECT { left: 1810, top: 5, right: 1892, bottom: 43 },
            sep_x: None,
        };
        let apps = [RECT { left: 60, top: 5, right: 102, bottom: 43 }];
        assert_eq!(hit_test(&rects, &apps, 20, 20), HitTarget::Start);
        assert_eq!(hit_test(&rects, &apps, 80, 20), HitTarget::App(0));
        assert_eq!(hit_test(&rects, &apps, 1660, 20), HitTarget::Chevron);
        assert_eq!(hit_test(&rects, &apps, 1700, 20), HitTarget::Weather);
        assert_eq!(hit_test(&rects, &apps, 1760, 20), HitTarget::Network);
        assert_eq!(hit_test(&rects, &apps, 1790, 20), HitTarget::Audio);
        assert_eq!(hit_test(&rects, &apps, 1850, 20), HitTarget::Clock);
        assert_eq!(hit_test(&rects, &apps, 500, 20), HitTarget::None);

        let f = parse_cli_flags(&["--smoke".into()]);
        assert!(f.smoke && f.no_appbar && f.no_hotkeys && f.no_spawn);
        assert_eq!(f.test_exit_ms, Some(1500));
    }
}
