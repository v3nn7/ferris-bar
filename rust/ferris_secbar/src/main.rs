#![windows_subsystem = "windows"]

use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

// ---------------------------------------------------------------------------
// Win32 types & constants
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

// Theme palette
const COL_BG: COLORREF = rgb(0x1E, 0x1E, 0x1E);
const COL_TOP_LINE: COLORREF = rgb(0x30, 0x30, 0x30);
const COL_ACCENT: COLORREF = rgb(0xE0, 0x5A, 0x2B);
const COL_BTN_ACTIVE: COLORREF = rgb(0x2D, 0x2D, 0x2D);
const COL_BTN_HOVER: COLORREF = rgb(0x38, 0x38, 0x38);
const COL_BTN_IDLE_BORDER: COLORREF = rgb(0x26, 0x26, 0x26);
const COL_BADGE_BG: COLORREF = rgb(0x3A, 0x3A, 0x3A);
const COL_INDICATOR_IDLE: COLORREF = rgb(0x78, 0x80, 0x84);
const COL_TEXT: COLORREF = rgb(0xEA, 0xEA, 0xEA);
const COL_TIME: COLORREF = rgb(0xF2, 0xF2, 0xF2);
const COL_DATE: COLORREF = rgb(0xA4, 0xA4, 0xA4);
const COL_WHITE: COLORREF = rgb(0xFF, 0xFF, 0xFF);
const COL_PLACEHOLDER: COLORREF = rgb(0x44, 0x44, 0x44);

// Dimensions (at 96 DPI)
const BAR_HEIGHT_DIP: i32 = 48;
const MIN_BAR_HEIGHT: i32 = 32;
const ICON_CACHE_CAP: usize = 128;
const MAX_APPS: usize = 32;
const REFRESH_TIMER_ID: usize = 1;
const REFRESH_INTERVAL_MS: u32 = 750;

// AppBar
const ABM_NEW: DWORD = 0;
const ABM_REMOVE: DWORD = 1;
const ABM_SETPOS: DWORD = 3;
const ABE_BOTTOM: UINT = 3;
const ABN_POSCHANGED: WPARAM = 1;
const ABN_FULLSCREENAPP: WPARAM = 2;

// Window styles & messages
const WS_POPUP: DWORD = 0x8000_0000;
const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
const WS_CLIPSIBLINGS: DWORD = 0x0400_0000;
const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;
const WS_EX_TOPMOST: DWORD = 0x0000_0008;
const WS_EX_NOACTIVATE: DWORD = 0x0800_0000;
const WS_EX_APPWINDOW: DWORD = 0x0004_0000;

const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;

const WM_NULL: UINT = 0x0000;
const WM_DESTROY: UINT = 0x0002;
const WM_SIZE: UINT = 0x0005;
const WM_PAINT: UINT = 0x000F;
const WM_CLOSE: UINT = 0x0010;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_SETTINGCHANGE: UINT = 0x001A;
const WM_DISPLAYCHANGE: UINT = 0x007E;
const WM_GETICON: UINT = 0x007F;
const WM_TIMER: UINT = 0x0113;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_RBUTTONUP: UINT = 0x0205;
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_DPICHANGED: UINT = 0x02E0;

const ICON_SMALL: WPARAM = 0;
const ICON_BIG: WPARAM = 1;
const ICON_SMALL2: WPARAM = 2;

const GWL_EXSTYLE: i32 = -20;
const GCLP_HICON: i32 = -14;
const GCLP_HICONSM: i32 = -34;
const GW_OWNER: UINT = 4;

const DWMWA_CLOAKED: DWORD = 14;

const MONITORINFOF_PRIMARY: DWORD = 1;
const MONITOR_DEFAULTTONEAREST: DWORD = 2;

const SW_HIDE: i32 = 0;
const SW_SHOWNOACTIVATE: i32 = 4;
const SW_MINIMIZE: i32 = 6;
const SW_RESTORE: i32 = 9;
const SW_SHOWNORMAL: i32 = 1;

const HWND_TOPMOST: HWND = -1;
const HWND_BOTTOM: HWND = 1;
const SWP_NOACTIVATE: UINT = 0x0010;
const SWP_SHOWWINDOW: UINT = 0x0040;

const SMTO_ABORTIFHUNG: UINT = 0x0002;
const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;
const SHGFI_ICON: UINT = 0x0000_0100;
const SHGFI_LARGEICON: UINT = 0x0000_0000;
const SHGFI_SMALLICON: UINT = 0x0000_0001;
const DI_NORMAL: UINT = 0x0003;

const IDC_ARROW: usize = 32512;
const IDC_HAND: usize = 32649;

const TRANSPARENT: i32 = 1;
const PS_SOLID: i32 = 0;
const PS_NULL: i32 = 5;

const FW_NORMAL: i32 = 400;
const FW_SEMIBOLD: i32 = 600;
const FW_BOLD: i32 = 700;
const DEFAULT_CHARSET: u8 = 1;
const CLEARTYPE_QUALITY: u8 = 5;

const DT_LEFT: UINT = 0x0000;
const DT_CENTER: UINT = 0x0001;
const DT_RIGHT: UINT = 0x0002;
const DT_VCENTER: UINT = 0x0004;
const DT_SINGLELINE: UINT = 0x0020;
const DT_NOPREFIX: UINT = 0x0800;
const DT_END_ELLIPSIS: UINT = 0x8000;

const TME_LEAVE: DWORD = 0x0000_0002;

const MF_STRING: UINT = 0x0000;
const MF_SEPARATOR: UINT = 0x0800;
const TPM_RIGHTBUTTON: UINT = 0x0002;
const TPM_BOTTOMALIGN: UINT = 0x0020;
const TPM_NONOTIFY: UINT = 0x0080;
const TPM_RETURNCMD: UINT = 0x0100;

const CMD_RESTORE: usize = 1001;
const CMD_MINIMIZE: usize = 1002;
const CMD_CLOSE: usize = 1003;

const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;
const ERROR_ALREADY_EXISTS: DWORD = 183;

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
struct LOGFONTW {
    lf_height: i32,
    lf_width: i32,
    lf_escapement: i32,
    lf_orientation: i32,
    lf_weight: i32,
    lf_italic: u8,
    lf_underline: u8,
    lf_strike_out: u8,
    lf_char_set: u8,
    lf_out_precision: u8,
    lf_clip_precision: u8,
    lf_quality: u8,
    lf_pitch_and_family: u8,
    lf_face_name: [u16; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SYSTEMTIME {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[repr(C)]
struct TRACKMOUSEEVENT {
    cb_size: DWORD,
    dw_flags: DWORD,
    hwnd_track: HWND,
    dw_hover_time: DWORD,
}

// ---------------------------------------------------------------------------
// FFI imports
// ---------------------------------------------------------------------------

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16;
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
    fn SetWindowPos(
        hwnd: HWND,
        hwnd_insert_after: HWND,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        u_flags: UINT,
    ) -> BOOL;
    fn InvalidateRect(hwnd: HWND, lp_rect: *const RECT, b_erase: BOOL) -> BOOL;
    fn BeginPaint(hwnd: HWND, lp_paint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hwnd: HWND, lp_paint: *const PAINTSTRUCT) -> BOOL;
    fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn DrawTextW(
        hdc: HDC,
        lpch_text: *const u16,
        cch_text: i32,
        lprc: *mut RECT,
        format: UINT,
    ) -> i32;
    fn DrawIconEx(
        hdc: HDC,
        x_left: i32,
        y_top: i32,
        h_icon: HICON,
        cx_width: i32,
        cy_height: i32,
        istep_if_ani_cur: UINT,
        hbr_flicker_free_draw: HBRUSH,
        di_flags: UINT,
    ) -> BOOL;
    fn GetMessageW(lp_msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> BOOL;
    fn TranslateMessage(lp_msg: *const MSG) -> BOOL;
    fn DispatchMessageW(lp_msg: *const MSG) -> LRESULT;
    fn PostQuitMessage(n_exit_code: i32);
    fn PostMessageW(hwnd: HWND, msg: UINT, wparam: WPARAM, lparam: LPARAM) -> BOOL;
    fn SendMessageTimeoutW(
        hwnd: HWND,
        msg: UINT,
        wparam: WPARAM,
        lparam: LPARAM,
        fu_flags: UINT,
        u_timeout: UINT,
        lpdw_result: *mut usize,
    ) -> LRESULT;
    fn RegisterWindowMessageW(lp_string: *const u16) -> UINT;
    fn SetTimer(hwnd: HWND, id_event: usize, elapse: UINT, lp_timer_func: *const c_void) -> usize;
    fn KillTimer(hwnd: HWND, id_event: usize) -> BOOL;
    fn EnumDisplayMonitors(
        hdc: HDC,
        lprc_clip: *const RECT,
        lpfn_enum: MonitorEnumProc,
        dw_data: LPARAM,
    ) -> BOOL;
    fn GetMonitorInfoW(h_monitor: HMONITOR, lpmi: *mut MONITORINFO) -> BOOL;
    fn MonitorFromRect(lprc: *const RECT, dw_flags: DWORD) -> HMONITOR;
    fn EnumWindows(lp_enum_func: EnumWindowsProc, lparam: LPARAM) -> BOOL;
    fn IsWindowVisible(hwnd: HWND) -> BOOL;
    fn IsIconic(hwnd: HWND) -> BOOL;
    fn IsZoomed(hwnd: HWND) -> BOOL;
    fn GetWindowRect(hwnd: HWND, lp_rect: *mut RECT) -> BOOL;
    fn GetWindowTextLengthW(hwnd: HWND) -> i32;
    fn GetWindowTextW(hwnd: HWND, lp_string: *mut u16, n_max_count: i32) -> i32;
    fn GetClassNameW(hwnd: HWND, lp_class_name: *mut u16, n_max_count: i32) -> i32;
    fn GetWindowLongW(hwnd: HWND, n_index: i32) -> i32;
    fn GetWindow(hwnd: HWND, u_cmd: UINT) -> HWND;
    fn GetWindowThreadProcessId(hwnd: HWND, lpdw_process_id: *mut DWORD) -> DWORD;
    fn GetForegroundWindow() -> HWND;
    fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    fn CopyIcon(h_icon: HICON) -> HICON;
    fn DestroyIcon(h_icon: HICON) -> BOOL;
    fn LoadCursorW(h_instance: HINSTANCE, lp_cursor_name: *const u16) -> HCURSOR;
    fn SetCursor(h_cursor: HCURSOR) -> HCURSOR;
    fn TrackMouseEvent(lp_event_track: *mut TRACKMOUSEEVENT) -> BOOL;
    fn GetCursorPos(lp_point: *mut POINT) -> BOOL;
    fn SystemParametersInfoW(ui_action: UINT, ui_param: UINT, pv_param: *mut c_void, f_win_ini: UINT) -> BOOL;
    fn CreatePopupMenu() -> HMENU;
    fn AppendMenuW(h_menu: HMENU, u_flags: UINT, u_id_new_item: usize, lp_new_item: *const u16) -> BOOL;
    fn TrackPopupMenu(
        h_menu: HMENU,
        u_flags: UINT,
        x: i32,
        y: i32,
        n_reserved: i32,
        hwnd: HWND,
        prc_rect: *const RECT,
    ) -> i32;
    fn DestroyMenu(h_menu: HMENU) -> BOOL;
    fn SetProcessDPIAware() -> BOOL;
    fn GetClientRect(hwnd: HWND, lp_rect: *mut RECT) -> BOOL;

    #[cfg(target_pointer_width = "64")]
    fn GetClassLongPtrW(hwnd: HWND, n_index: i32) -> usize;
    #[cfg(target_pointer_width = "32")]
    fn GetClassLongW(hwnd: HWND, n_index: i32) -> u32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    fn CreatePen(i_style: i32, c_width: i32, color: COLORREF) -> HPEN;
    fn CreateFontIndirectW(lplf: *const LOGFONTW) -> HFONT;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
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
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    fn DeleteDC(hdc: HDC) -> BOOL;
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
}

const SRCCOPY: DWORD = 0x00CC_0020;
const DIB_RGB_COLORS: UINT = 0;
const BI_RGB: DWORD = 0;
const AC_SRC_OVER: u8 = 0x00;
const AC_SRC_ALPHA: u8 = 0x01;
const PIXEL_FORMAT_32BPP_ARGB: i32 = 0x0026_200A;
const INTERPOLATION_HIGH_QUALITY_BICUBIC: i32 = 7;
const PIXEL_OFFSET_MODE_HALF: i32 = 4;
const COMPOSITING_QUALITY_HIGH_QUALITY: i32 = 2;
const SMOOTHING_MODE_HIGH_QUALITY: i32 = 2;
const FERRIS_LOGO_FALLBACK_PATH: &str = r"C:\Users\v3nn7\.config\ferris-bar\ferris.png";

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
#[derive(Clone, Copy)]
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

#[link(name = "gdi32")]
extern "system" {
    fn CreateDIBSection(
        hdc: HDC,
        pbmi: *const BITMAPINFO,
        usage: UINT,
        ppv_bits: *mut *mut c_void,
        h_section: HANDLE,
        offset: DWORD,
    ) -> HBITMAP;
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
    fn GdiplusStartup(
        token: *mut usize,
        input: *const GdiplusStartupInput,
        output: *mut c_void,
    ) -> i32;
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
    fn GdipGetImageWidth(image: *mut c_void, width: *mut u32) -> i32;
    fn GdipGetImageHeight(image: *mut c_void, height: *mut u32) -> i32;
    fn GdipGetImageGraphicsContext(image: *mut c_void, graphics: *mut *mut c_void) -> i32;
    fn GdipSetInterpolationMode(graphics: *mut c_void, mode: i32) -> i32;
    fn GdipSetPixelOffsetMode(graphics: *mut c_void, mode: i32) -> i32;
    fn GdipSetCompositingQuality(graphics: *mut c_void, quality: i32) -> i32;
    fn GdipSetSmoothingMode(graphics: *mut c_void, mode: i32) -> i32;
    fn GdipGraphicsClear(graphics: *mut c_void, color: u32) -> i32;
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

#[link(name = "dwmapi")]
extern "system" {
    fn DwmGetWindowAttribute(
        hwnd: HWND,
        dw_attribute: DWORD,
        pv_attribute: *mut c_void,
        cb_attribute: DWORD,
    ) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn SHAppBarMessage(dw_message: DWORD, p_data: *mut APPBARDATA) -> usize;
    fn SHGetFileInfoW(
        psz_path: *const u16,
        dw_file_attributes: DWORD,
        psfi: *mut SHFILEINFOW,
        cb_file_info: UINT,
        u_flags: UINT,
    ) -> usize;
    fn ShellExecuteW(
        hwnd: HWND,
        lp_operation: *const u16,
        lp_file: *const u16,
        lp_parameters: *const u16,
        lp_directory: *const u16,
        n_show_cmd: i32,
    ) -> HINSTANCE;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
    fn GetProcAddress(h_module: HINSTANCE, lp_proc_name: *const u8) -> *const c_void;
    fn GetCurrentProcessId() -> DWORD;
    fn OpenProcess(dw_desired_access: DWORD, b_inherit_handle: BOOL, dw_process_id: DWORD) -> HANDLE;
    fn QueryFullProcessImageNameW(
        h_process: HANDLE,
        dw_flags: DWORD,
        lp_exe_name: *mut u16,
        lpdw_size: *mut DWORD,
    ) -> BOOL;
    fn CloseHandle(h_object: HANDLE) -> BOOL;
    fn GetLocalTime(lp_system_time: *mut SYSTEMTIME);
    fn CreateMutexW(
        lp_mutex_attributes: *const c_void,
        b_initial_owner: BOOL,
        lp_name: *const u16,
    ) -> HANDLE;
    fn GetLastError() -> DWORD;
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn scale_dip(value: i32, dpi: u32) -> i32 {
    let d = if dpi == 0 { 96 } else { dpi };
    ((value as i64 * d as i64 + 48) / 96) as i32
}

fn compute_bar_height(dpi: u32, mon_height: i32) -> i32 {
    let h = scale_dip(BAR_HEIGHT_DIP, dpi).max(MIN_BAR_HEIGHT);
    let cap = (mon_height / 2).max(MIN_BAR_HEIGHT);
    h.min(cap)
}

fn enable_dpi_awareness() {
    unsafe {
        let user32 = GetModuleHandleW(to_wide("user32.dll").as_ptr());
        if user32 != 0 {
            let proc = GetProcAddress(user32, b"SetProcessDpiAwarenessContext\0".as_ptr());
            if !proc.is_null() {
                type FnSetDpiCtx = unsafe extern "system" fn(isize) -> BOOL;
                let f: FnSetDpiCtx = std::mem::transmute(proc);
                if f(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) != 0 {
                    return;
                }
            }
        }
        SetProcessDPIAware();
    }
}

fn get_dpi_for_hwnd(hwnd: HWND) -> u32 {
    unsafe {
        let user32 = GetModuleHandleW(to_wide("user32.dll").as_ptr());
        if user32 != 0 {
            let proc = GetProcAddress(user32, b"GetDpiForWindow\0".as_ptr());
            if !proc.is_null() {
                type FnGetDpi = unsafe extern "system" fn(HWND) -> UINT;
                let f: FnGetDpi = std::mem::transmute(proc);
                let dpi = f(hwnd);
                if dpi >= 72 && dpi <= 480 {
                    return dpi;
                }
            }
        }
    }
    96
}

fn get_class_long_ptr_safe(hwnd: HWND, index: i32) -> usize {
    unsafe {
        #[cfg(target_pointer_width = "64")]
        {
            GetClassLongPtrW(hwnd, index)
        }
        #[cfg(target_pointer_width = "32")]
        {
            GetClassLongW(hwnd, index) as usize
        }
    }
}

fn format_clock_time(st: &SYSTEMTIME) -> String {
    format!("{:02}:{:02}", st.hour, st.minute)
}

fn format_clock_date(st: &SYSTEMTIME) -> String {
    format!("{:02}.{:02}.{:04}", st.day, st.month, st.year)
}

fn extract_process_name(exe_path: &str) -> String {
    let trimmed = exe_path.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let file = trimmed
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(trimmed);
    file.to_ascii_lowercase()
}

fn friendly_app_label(process_name: &str, single_title: Option<&str>) -> String {
    if let Some(t) = single_title {
        let trimmed = t.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    let stem = process_name
        .strip_suffix(".exe")
        .or_else(|| process_name.strip_suffix(".EXE"))
        .unwrap_or(process_name);
    if stem.is_empty() {
        return "App".to_string();
    }
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => {
            let mut out = String::with_capacity(stem.len());
            for c in first.to_uppercase() {
                out.push(c);
            }
            out.push_str(chars.as_str());
            out
        }
        None => "App".to_string(),
    }
}

fn is_shell_class(cls: &str) -> bool {
    matches!(
        cls,
        "Progman"
            | "WorkerW"
            | "FerrisDesktopRust"
            | "FerrisBarRust"
            | "FerrisSecondaryBar"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Windows.UI.Core.CoreWindow"
    )
}

const SPI_SETWORKAREA: UINT = 0x002F;
const SPIF_SENDCHANGE: UINT = 0x0002;

fn set_monitor_work_area(mut rc: RECT) {
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_SETWORKAREA,
            0,
            (&mut rc as *mut RECT).cast(),
            SPIF_SENDCHANGE,
        );
    }
}

fn rect_covers_monitor(win_rect: RECT, mon_rect: RECT) -> bool {
    if mon_rect.right <= mon_rect.left || mon_rect.bottom <= mon_rect.top {
        return false;
    }
    win_rect.left <= mon_rect.left
        && win_rect.top <= mon_rect.top
        && win_rect.right >= mon_rect.right
        && win_rect.bottom >= mon_rect.bottom
}

// ---------------------------------------------------------------------------
// Monitor discovery
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MonitorCandidate {
    handle: HMONITOR,
    rect: RECT,
    is_primary: bool,
}

fn pick_first_secondary_monitor(candidates: &[MonitorCandidate]) -> Option<MonitorCandidate> {
    candidates.iter().copied().find(|m| !m.is_primary)
}

unsafe extern "system" fn enum_monitors_proc(
    h_monitor: HMONITOR,
    _hdc: HDC,
    _rc: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let out = &mut *(lparam as *mut Vec<MonitorCandidate>);
    let mut info: MONITORINFO = zeroed();
    info.cb_size = size_of::<MONITORINFO>() as DWORD;
    if GetMonitorInfoW(h_monitor, &mut info) != 0 {
        out.push(MonitorCandidate {
            handle: h_monitor,
            rect: info.rc_monitor,
            is_primary: (info.dw_flags & MONITORINFOF_PRIMARY) != 0,
        });
    }
    1
}

fn find_secondary_monitor() -> Option<MonitorCandidate> {
    let mut list: Vec<MonitorCandidate> = Vec::with_capacity(4);
    unsafe {
        EnumDisplayMonitors(
            0,
            null(),
            Some(enum_monitors_proc),
            &mut list as *mut Vec<MonitorCandidate> as LPARAM,
        );
    }
    pick_first_secondary_monitor(&list)
}

// ---------------------------------------------------------------------------
// Window enumeration & grouping
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
struct RawWindow {
    hwnd: HWND,
    process_key: String,
    exe_path: String,
    title: String,
    is_active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct AppGroup {
    process_key: String,
    exe_path: String,
    label: String,
    hwnds: Vec<HWND>,
    is_active: bool,
}

fn group_windows_by_process(windows: Vec<RawWindow>) -> Vec<AppGroup> {
    let mut groups: Vec<AppGroup> = Vec::new();
    for w in windows {
        let key = if !w.process_key.is_empty() {
            w.process_key
        } else {
            format!("hwnd:{}", w.hwnd)
        };
        if let Some(g) = groups.iter_mut().find(|g| g.process_key == key) {
            g.hwnds.push(w.hwnd);
            if w.is_active {
                g.is_active = true;
            }
            if g.exe_path.is_empty() && !w.exe_path.is_empty() {
                g.exe_path = w.exe_path;
            }
        } else {
            let title_opt = Some(w.title.as_str());
            let label = friendly_app_label(&key, title_opt);
            groups.push(AppGroup {
                process_key: key,
                exe_path: w.exe_path,
                label,
                hwnds: vec![w.hwnd],
                is_active: w.is_active,
            });
        }
    }

    for g in &mut groups {
        g.hwnds.sort_unstable();
        if g.hwnds.len() > 1 {
            g.label = friendly_app_label(&g.process_key, None);
        }
    }

    if groups.len() > MAX_APPS {
        groups.truncate(MAX_APPS);
    }
    groups
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClickAction {
    Focus(HWND),
    RestoreAndFocus(HWND),
    Minimize(HWND),
    None,
}

fn plan_group_click(hwnds: &[HWND], fg: HWND, fg_iconic: bool, target_iconic: impl Fn(HWND) -> bool) -> ClickAction {
    if hwnds.is_empty() {
        return ClickAction::None;
    }
    if hwnds.len() == 1 {
        let h = hwnds[0];
        if h == fg && !fg_iconic {
            return ClickAction::Minimize(h);
        }
        return if target_iconic(h) {
            ClickAction::RestoreAndFocus(h)
        } else {
            ClickAction::Focus(h)
        };
    }

    // Multiple windows in group: cycle to the next window if one is foreground.
    if let Some(idx) = hwnds.iter().position(|&h| h == fg) {
        let next = hwnds[(idx + 1) % hwnds.len()];
        return if target_iconic(next) {
            ClickAction::RestoreAndFocus(next)
        } else {
            ClickAction::Focus(next)
        };
    }

    let first = hwnds[0];
    if target_iconic(first) {
        ClickAction::RestoreAndFocus(first)
    } else {
        ClickAction::Focus(first)
    }
}

fn build_signature(groups: &[AppGroup], time_str: &str, date_str: &str) -> String {
    let mut s = String::with_capacity(groups.len() * 40 + 24);
    s.push_str(time_str);
    s.push('|');
    s.push_str(date_str);
    s.push(';');
    for g in groups {
        s.push_str(&g.process_key);
        s.push(':');
        s.push(if g.is_active { '1' } else { '0' });
        s.push(':');
        s.push_str(&g.hwnds.len().to_string());
        s.push(':');
        s.push_str(&g.label);
        s.push(';');
    }
    s
}

struct PidCacheEntry {
    exe_path: String,
    process_key: String,
    tick: u64,
}

struct EnumCtx<'a> {
    self_hwnd: HWND,
    self_pid: DWORD,
    fg_hwnd: HWND,
    pid_cache: &'a mut HashMap<DWORD, PidCacheEntry>,
    cache_tick: u64,
    windows: Vec<RawWindow>,
}

fn get_process_path(pid: DWORD) -> String {
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let h_proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h_proc == 0 {
            return String::new();
        }
        let mut buf = [0u16; 520];
        let mut len: DWORD = buf.len() as DWORD;
        let ok = QueryFullProcessImageNameW(h_proc, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(h_proc);
        if ok != 0 && len > 0 {
            String::from_utf16_lossy(&buf[..len as usize])
        } else {
            String::new()
        }
    }
}

fn get_window_class(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len > 0 {
        String::from_utf16_lossy(&buf[..len as usize])
    } else {
        String::new()
    }
}

fn get_window_title(hwnd: HWND) -> String {
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let cap = (len as usize + 1).min(512);
    let mut buf = vec![0u16; cap];
    let got = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), cap as i32) };
    if got > 0 {
        String::from_utf16_lossy(&buf[..got as usize]).trim().to_string()
    } else {
        String::new()
    }
}

fn is_window_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: i32 = 0;
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut i32 as *mut c_void,
            size_of::<i32>() as DWORD,
        )
    };
    hr == 0 && cloaked != 0
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam as *mut EnumCtx);
    if hwnd == ctx.self_hwnd {
        return 1;
    }
    if IsWindowVisible(hwnd) == 0 {
        return 1;
    }

    let mut pid: DWORD = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == 0 || pid == ctx.self_pid {
        return 1;
    }

    let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as DWORD;
    let has_appwindow = (ex_style & WS_EX_APPWINDOW) != 0;
    if (ex_style & WS_EX_TOOLWINDOW) != 0 && !has_appwindow {
        return 1;
    }
    if GetWindow(hwnd, GW_OWNER) != 0 && !has_appwindow {
        return 1;
    }
    if is_window_cloaked(hwnd) {
        return 1;
    }
    if GetWindowTextLengthW(hwnd) <= 0 {
        return 1;
    }

    let cls = get_window_class(hwnd);
    if is_shell_class(&cls) {
        return 1;
    }

    let title = get_window_title(hwnd);
    if title.is_empty() {
        return 1;
    }

    let (exe_path, process_key) = if let Some(entry) = ctx.pid_cache.get_mut(&pid) {
        entry.tick = ctx.cache_tick;
        (entry.exe_path.clone(), entry.process_key.clone())
    } else {
        let exe_path = get_process_path(pid);
        let process_key = extract_process_name(&exe_path);
        ctx.pid_cache.insert(
            pid,
            PidCacheEntry {
                exe_path: exe_path.clone(),
                process_key: process_key.clone(),
                tick: ctx.cache_tick,
            },
        );
        (exe_path, process_key)
    };

    ctx.windows.push(RawWindow {
        hwnd,
        process_key,
        exe_path,
        title,
        is_active: hwnd == ctx.fg_hwnd,
    });
    1
}

fn enumerate_grouped_apps(
    self_hwnd: HWND,
    self_pid: DWORD,
    pid_cache: &mut HashMap<DWORD, PidCacheEntry>,
    cache_tick: u64,
) -> Vec<AppGroup> {
    let fg_hwnd = unsafe { GetForegroundWindow() };
    let mut ctx = EnumCtx {
        self_hwnd,
        self_pid,
        fg_hwnd,
        pid_cache,
        cache_tick,
        windows: Vec::with_capacity(32),
    };
    unsafe {
        EnumWindows(
            Some(enum_windows_proc),
            &mut ctx as *mut EnumCtx as LPARAM,
        );
    }
    ctx.pid_cache.retain(|_, v| v.tick == cache_tick);
    group_windows_by_process(ctx.windows)
}

fn is_fullscreen_on_monitor(self_hwnd: HWND, mon_rect: RECT) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg == 0 || fg == self_hwnd {
            return false;
        }
        if IsWindowVisible(fg) == 0 || IsIconic(fg) != 0 || IsZoomed(fg) != 0 {
            return false;
        }
        if is_window_cloaked(fg) {
            return false;
        }
        let cls = get_window_class(fg);
        if is_shell_class(&cls) {
            return false;
        }
        let mut rc: RECT = zeroed();
        if GetWindowRect(fg, &mut rc) == 0 {
            return false;
        }
        rect_covers_monitor(rc, mon_rect)
    }
}

// ---------------------------------------------------------------------------
// Bounded HICON cache (up to 128 entries, FIFO/LRU eviction + DestroyIcon)
// ---------------------------------------------------------------------------

struct IconEntry {
    key: String,
    hicon: Option<HICON>,
    tick: u64,
}

struct IconCache {
    cap: usize,
    tick: u64,
    entries: Vec<IconEntry>,
}

impl IconCache {
    fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            tick: 0,
            entries: Vec::with_capacity(cap.min(128)),
        }
    }

    fn get(&mut self, key: &str) -> Option<Option<HICON>> {
        self.tick = self.tick.wrapping_add(1);
        let t = self.tick;
        if let Some(e) = self.entries.iter_mut().find(|e| e.key == key) {
            e.tick = t;
            return Some(e.hicon);
        }
        None
    }

    fn insert(&mut self, key: String, hicon: Option<HICON>) -> Option<HICON> {
        let hicon = hicon.filter(|&h| h != 0);
        self.tick = self.tick.wrapping_add(1);
        let t = self.tick;
        if let Some(e) = self.entries.iter_mut().find(|e| e.key == key) {
            let old = e.hicon;
            e.hicon = hicon;
            e.tick = t;
            return if old != hicon { old } else { None };
        }
        let mut evicted = None;
        if self.entries.len() >= self.cap {
            if let Some((idx, _)) = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(_, e)| e.tick)
            {
                evicted = self.entries.swap_remove(idx).hicon;
            }
        }
        self.entries.push(IconEntry { key, hicon, tick: t });
        evicted
    }

    fn drain_handles(&mut self) -> Vec<HICON> {
        self.entries.drain(..).filter_map(|e| e.hicon).collect()
    }
}

fn destroy_hicon_safe(hicon: HICON) {
    if hicon != 0 {
        unsafe {
            DestroyIcon(hicon);
        }
    }
}

fn clone_hicon(hicon: HICON) -> HICON {
    if hicon == 0 {
        return 0;
    }
    unsafe { CopyIcon(hicon) }
}

fn try_get_window_icon_owned(hwnd: HWND) -> HICON {
    unsafe {
        for wp in [ICON_BIG, ICON_SMALL2, ICON_SMALL] {
            let mut res: usize = 0;
            let ok = SendMessageTimeoutW(
                hwnd,
                WM_GETICON,
                wp,
                0,
                SMTO_ABORTIFHUNG,
                40,
                &mut res,
            );
            if ok != 0 && res != 0 {
                let cloned = clone_hicon(res as HICON);
                if cloned != 0 {
                    return cloned;
                }
            }
        }
        for idx in [GCLP_HICON, GCLP_HICONSM] {
            let raw = get_class_long_ptr_safe(hwnd, idx);
            if raw != 0 {
                let cloned = clone_hicon(raw as HICON);
                if cloned != 0 {
                    return cloned;
                }
            }
        }
    }
    0
}

fn try_extract_exe_icon_owned(exe_path: &str) -> HICON {
    if exe_path.is_empty() {
        return 0;
    }
    let wide = to_wide(exe_path);
    unsafe {
        let mut sfi: SHFILEINFOW = zeroed();
        let res = SHGetFileInfoW(
            wide.as_ptr(),
            0,
            &mut sfi,
            size_of::<SHFILEINFOW>() as UINT,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if res != 0 && sfi.hicon != 0 {
            return sfi.hicon;
        }
        let mut sfi_sm: SHFILEINFOW = zeroed();
        let res_sm = SHGetFileInfoW(
            wide.as_ptr(),
            0,
            &mut sfi_sm,
            size_of::<SHFILEINFOW>() as UINT,
            SHGFI_ICON | SHGFI_SMALLICON,
        );
        if res_sm != 0 && sfi_sm.hicon != 0 {
            return sfi_sm.hicon;
        }
    }
    0
}

// ---------------------------------------------------------------------------
// Layout & hit testing
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HitTarget {
    None,
    FerrisBtn,
    App(usize),
}

struct Layout {
    ferris_rect: RECT,
    app_rects: Vec<RECT>,
    clock_rect: RECT,
}

fn compute_layout(width: i32, height: i32, dpi: u32, app_count: usize) -> Layout {
    let pad_x = scale_dip(10, dpi);
    let gap = scale_dip(4, dpi);
    let btn_h = (height - scale_dip(10, dpi)).max(scale_dip(26, dpi));
    let btn_y = (height - btn_h) / 2;

    let ferris_sz = (height - scale_dip(14, dpi)).max(scale_dip(26, dpi)).min(scale_dip(34, dpi));
    let ferris_y = (height - ferris_sz) / 2;
    let ferris_rect = RECT {
        left: pad_x,
        top: ferris_y,
        right: pad_x + ferris_sz,
        bottom: ferris_y + ferris_sz,
    };

    let clock_w = scale_dip(86, dpi);
    let clock_rect = RECT {
        left: (width - pad_x - clock_w).max(ferris_rect.right + gap),
        top: 0,
        right: width - pad_x,
        bottom: height,
    };

    let apps_left = ferris_rect.right + scale_dip(10, dpi);
    let apps_right = (clock_rect.left - scale_dip(10, dpi)).max(apps_left);
    let avail = (apps_right - apps_left).max(0);

    let max_btn_w = scale_dip(180, dpi);
    let min_btn_w = scale_dip(44, dpi);

    let mut app_rects = Vec::with_capacity(app_count);
    if app_count > 0 && avail > 0 {
        let total_gaps = gap * (app_count as i32 - 1);
        let raw_w = ((avail - total_gaps) / app_count as i32).max(min_btn_w);
        let btn_w = raw_w.min(max_btn_w);
        let mut x = apps_left;
        for _ in 0..app_count {
            if x + min_btn_w > apps_right && !app_rects.is_empty() {
                break;
            }
            let r = (x + btn_w).min(apps_right);
            app_rects.push(RECT {
                left: x,
                top: btn_y,
                right: r,
                bottom: btn_y + btn_h,
            });
            x = r + gap;
        }
    }

    Layout {
        ferris_rect,
        app_rects,
        clock_rect,
    }
}

fn pt_in_rect(rc: RECT, x: i32, y: i32) -> bool {
    x >= rc.left && x < rc.right && y >= rc.top && y < rc.bottom
}

fn hit_test(layout: &Layout, x: i32, y: i32) -> HitTarget {
    if pt_in_rect(layout.ferris_rect, x, y) {
        return HitTarget::FerrisBtn;
    }
    for (i, &rc) in layout.app_rects.iter().enumerate() {
        if pt_in_rect(rc, x, y) {
            return HitTarget::App(i);
        }
    }
    HitTarget::None
}

// ---------------------------------------------------------------------------
// Application state
// ---------------------------------------------------------------------------

struct AppState {
    hwnd: HWND,
    self_pid: DWORD,
    appbar_msg: UINT,
    taskbar_created_msg: UINT,
    appbar_registered: bool,
    monitor: MonitorCandidate,
    dpi: u32,
    bar_height: i32,
    fullscreen_hidden: bool,
    groups: Vec<AppGroup>,
    time_str: String,
    date_str: String,
    last_sig: String,
    layout: Layout,
    hover: HitTarget,
    tracking_leave: bool,
    icon_cache: IconCache,
    pid_cache: HashMap<DWORD, PidCacheEntry>,
    pid_cache_tick: u64,
    // Cached double-buffer surface
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    mem_old_bmp: HGDIOBJ,
    mem_w: i32,
    mem_h: i32,
    // Cached GDI resources
    br_bg: HBRUSH,
    br_top: HBRUSH,
    br_accent: HBRUSH,
    br_btn_active: HBRUSH,
    br_btn_hover: HBRUSH,
    br_badge: HBRUSH,
    br_ind_idle: HBRUSH,
    br_placeholder: HBRUSH,
    pen_null: HPEN,
    pen_idle_border: HPEN,
    font_label: HFONT,
    font_badge: HFONT,
    font_time: HFONT,
    font_date: HFONT,
    logo_bmp: HBITMAP,
    logo_size: i32,
    cursor_arrow: HCURSOR,
    cursor_hand: HCURSOR,
}

impl AppState {
    fn new(monitor: MonitorCandidate, appbar_msg: UINT, taskbar_created_msg: UINT) -> Self {
        let mut st = SYSTEMTIME::default();
        unsafe { GetLocalTime(&mut st) };
        let mut state = Self {
            hwnd: 0,
            self_pid: unsafe { GetCurrentProcessId() },
            appbar_msg,
            taskbar_created_msg,
            appbar_registered: false,
            monitor,
            dpi: 96,
            bar_height: BAR_HEIGHT_DIP,
            fullscreen_hidden: false,
            groups: Vec::new(),
            time_str: format_clock_time(&st),
            date_str: format_clock_date(&st),
            last_sig: String::new(),
            layout: Layout {
                ferris_rect: RECT::default(),
                app_rects: Vec::new(),
                clock_rect: RECT::default(),
            },
            hover: HitTarget::None,
            tracking_leave: false,
            icon_cache: IconCache::new(ICON_CACHE_CAP),
            pid_cache: HashMap::with_capacity(32),
            pid_cache_tick: 0,
            mem_dc: 0,
            mem_bmp: 0,
            mem_old_bmp: 0,
            mem_w: 0,
            mem_h: 0,
            br_bg: unsafe { CreateSolidBrush(COL_BG) },
            br_top: unsafe { CreateSolidBrush(COL_TOP_LINE) },
            br_accent: unsafe { CreateSolidBrush(COL_ACCENT) },
            br_btn_active: unsafe { CreateSolidBrush(COL_BTN_ACTIVE) },
            br_btn_hover: unsafe { CreateSolidBrush(COL_BTN_HOVER) },
            br_badge: unsafe { CreateSolidBrush(COL_BADGE_BG) },
            br_ind_idle: unsafe { CreateSolidBrush(COL_INDICATOR_IDLE) },
            br_placeholder: unsafe { CreateSolidBrush(COL_PLACEHOLDER) },
            pen_null: unsafe { CreatePen(PS_NULL, 0, 0) },
            pen_idle_border: unsafe { CreatePen(PS_SOLID, 1, COL_BTN_IDLE_BORDER) },
            font_label: 0,
            font_badge: 0,
            font_time: 0,
            font_date: 0,
            logo_bmp: 0,
            logo_size: 0,
            cursor_arrow: unsafe { LoadCursorW(0, IDC_ARROW as *const u16) },
            cursor_hand: unsafe { LoadCursorW(0, IDC_HAND as *const u16) },
        };
        state.recreate_fonts();
        state.reload_ferris_logo();
        state
    }

    fn reload_ferris_logo(&mut self) {
        let target = scale_dip(26, self.dpi).clamp(16, 48);
        if self.logo_bmp != 0 && self.logo_size == target {
            return;
        }
        if self.logo_bmp != 0 {
            unsafe {
                DeleteObject(self.logo_bmp);
            }
            self.logo_bmp = 0;
            self.logo_size = 0;
        }
        if let Some(bmp) = load_ferris_logo_dib(target) {
            self.logo_bmp = bmp;
            self.logo_size = target;
        }
    }

    fn recreate_fonts(&mut self) {
        unsafe {
            for f in [
                &mut self.font_label,
                &mut self.font_badge,
                &mut self.font_time,
                &mut self.font_date,
            ] {
                if *f != 0 {
                    DeleteObject(*f);
                    *f = 0;
                }
            }
            self.font_label = make_segoe_font(-scale_dip(12, self.dpi), FW_NORMAL);
            self.font_badge = make_segoe_font(-scale_dip(14, self.dpi), FW_BOLD);
            self.font_time = make_segoe_font(-scale_dip(13, self.dpi), FW_SEMIBOLD);
            self.font_date = make_segoe_font(-scale_dip(11, self.dpi), FW_NORMAL);
        }
    }

    fn release_backbuffer(&mut self) {
        unsafe {
            if self.mem_dc != 0 {
                if self.mem_old_bmp != 0 {
                    SelectObject(self.mem_dc, self.mem_old_bmp);
                    self.mem_old_bmp = 0;
                }
                if self.mem_bmp != 0 {
                    DeleteObject(self.mem_bmp);
                    self.mem_bmp = 0;
                }
                DeleteDC(self.mem_dc);
                self.mem_dc = 0;
            } else if self.mem_bmp != 0 {
                DeleteObject(self.mem_bmp);
                self.mem_bmp = 0;
            }
        }
        self.mem_w = 0;
        self.mem_h = 0;
    }

    fn cleanup(&mut self) {
        self.appbar_remove();
        self.release_backbuffer();
        for h in self.icon_cache.drain_handles() {
            destroy_hicon_safe(h);
        }
        unsafe {
            for obj in [
                self.br_bg,
                self.br_top,
                self.br_accent,
                self.br_btn_active,
                self.br_btn_hover,
                self.br_badge,
                self.br_ind_idle,
                self.br_placeholder,
                self.pen_null,
                self.pen_idle_border,
                self.font_label,
                self.font_badge,
                self.font_time,
                self.font_date,
                self.logo_bmp,
            ] {
                if obj != 0 {
                    DeleteObject(obj);
                }
            }
        }
        self.br_bg = 0;
        self.font_label = 0;
        self.font_badge = 0;
        self.font_time = 0;
        self.font_date = 0;
        self.logo_bmp = 0;
        self.logo_size = 0;
    }

    fn new_appbar_data(&self) -> APPBARDATA {
        APPBARDATA {
            cb_size: size_of::<APPBARDATA>() as DWORD,
            hwnd: self.hwnd,
            u_callback_message: 0,
            u_edge: 0,
            rc: RECT::default(),
            lparam: 0,
        }
    }

    fn appbar_register(&mut self) {
        if self.hwnd == 0 {
            return;
        }
        if !self.appbar_registered {
            let mut abd = self.new_appbar_data();
            abd.u_callback_message = self.appbar_msg;
            unsafe {
                SHAppBarMessage(ABM_NEW, &mut abd);
            }
            self.appbar_registered = true;
        }
        self.appbar_set_pos();
    }

    fn appbar_remove(&mut self) {
        if !self.appbar_registered || self.hwnd == 0 {
            return;
        }
        let mut abd = self.new_appbar_data();
        unsafe {
            SHAppBarMessage(ABM_REMOVE, &mut abd);
        }
        self.appbar_registered = false;
    }

    fn appbar_set_pos(&mut self) {
        if self.hwnd == 0 {
            return;
        }
        let m = self.monitor.rect;
        let mon_h = (m.bottom - m.top).max(100);
        let mon_w = (m.right - m.left).max(100);
        self.bar_height = compute_bar_height(self.dpi, mon_h);

        let top = m.bottom - self.bar_height;
        if self.appbar_registered {
            let mut abd = self.new_appbar_data();
            abd.u_edge = ABE_BOTTOM;
            abd.rc = RECT {
                left: m.left,
                top,
                right: m.right,
                bottom: m.bottom,
            };
            // Skip ABM_QUERYPOS: hidden Shell_SecondaryTrayWnd could displace us upward.
            unsafe {
                SHAppBarMessage(ABM_SETPOS, &mut abd);
            }
            // SHAppBarMessage is a no-op without explorer.exe, so reserve rcWork directly at OS level!
            let work = RECT {
                left: m.left,
                top: m.top,
                right: m.right,
                bottom: top,
            };
            set_monitor_work_area(work);
        }

        unsafe {
            if self.fullscreen_hidden {
                SetWindowPos(
                    self.hwnd,
                    HWND_BOTTOM,
                    m.left,
                    top,
                    mon_w,
                    self.bar_height,
                    SWP_NOACTIVATE,
                );
                ShowWindow(self.hwnd, SW_HIDE);
            } else {
                SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    m.left,
                    top,
                    mon_w,
                    self.bar_height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
        self.layout = compute_layout(mon_w, self.bar_height, self.dpi, self.groups.len());
    }

    fn apply_fullscreen_state(&mut self, hide: bool) {
        if self.fullscreen_hidden == hide {
            return;
        }
        self.fullscreen_hidden = hide;
        unsafe {
            if hide {
                ShowWindow(self.hwnd, SW_HIDE);
            } else {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    self.monitor.rect.left,
                    self.monitor.rect.bottom - self.bar_height,
                    self.monitor.rect.right - self.monitor.rect.left,
                    self.bar_height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                InvalidateRect(self.hwnd, null(), 0);
            }
        }
    }

    fn refresh(&mut self) {
        let fs = is_fullscreen_on_monitor(self.hwnd, self.monitor.rect);
        self.apply_fullscreen_state(fs);
        if self.fullscreen_hidden {
            return;
        }

        let mut st = SYSTEMTIME::default();
        unsafe { GetLocalTime(&mut st) };
        let time_str = format_clock_time(&st);
        let date_str = format_clock_date(&st);
        self.pid_cache_tick = self.pid_cache_tick.wrapping_add(1);
        let groups = enumerate_grouped_apps(
            self.hwnd,
            self.self_pid,
            &mut self.pid_cache,
            self.pid_cache_tick,
        );
        let sig = build_signature(&groups, &time_str, &date_str);

        if sig != self.last_sig {
            self.last_sig = sig;
            self.time_str = time_str;
            self.date_str = date_str;
            self.groups = groups;
            let mon_w = (self.monitor.rect.right - self.monitor.rect.left).max(100);
            self.layout = compute_layout(mon_w, self.bar_height, self.dpi, self.groups.len());
            if !self.fullscreen_hidden {
                unsafe {
                    InvalidateRect(self.hwnd, null(), 0);
                }
            }
        }
    }

    fn handle_click(&mut self, x: i32, y: i32) {
        match hit_test(&self.layout, x, y) {
            HitTarget::FerrisBtn => launch_ferris_launcher(),
            HitTarget::App(idx) => {
                if let Some(g) = self.groups.get(idx) {
                    let fg = unsafe { GetForegroundWindow() };
                    let fg_iconic = fg != 0 && unsafe { IsIconic(fg) } != 0;
                    let action = plan_group_click(&g.hwnds, fg, fg_iconic, |h| unsafe {
                        IsIconic(h) != 0
                    });
                    unsafe {
                        match action {
                            ClickAction::Minimize(h) => {
                                ShowWindow(h, SW_MINIMIZE);
                            }
                            ClickAction::RestoreAndFocus(h) => {
                                ShowWindow(h, SW_RESTORE);
                                SetForegroundWindow(h);
                            }
                            ClickAction::Focus(h) => {
                                SetForegroundWindow(h);
                            }
                            ClickAction::None => {}
                        }
                    }
                    self.refresh();
                }
            }
            HitTarget::None => {}
        }
    }

    fn handle_right_click(&mut self, x: i32, y: i32) {
        let HitTarget::App(idx) = hit_test(&self.layout, x, y) else {
            return;
        };
        let Some(g) = self.groups.get(idx) else {
            return;
        };
        let hwnds = g.hwnds.clone();
        if hwnds.is_empty() {
            return;
        }

        unsafe {
            let menu = CreatePopupMenu();
            if menu == 0 {
                return;
            }
            let close_label = if hwnds.len() > 1 {
                format!("Zamknij ({})", hwnds.len())
            } else {
                "Zamknij".to_string()
            };
            AppendMenuW(menu, MF_STRING, CMD_RESTORE, to_wide("Przywróć").as_ptr());
            AppendMenuW(menu, MF_STRING, CMD_MINIMIZE, to_wide("Minimalizuj").as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, CMD_CLOSE, to_wide(&close_label).as_ptr());

            let mut pt = POINT { x, y };
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                null(),
            ) as usize;
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);

            match cmd {
                CMD_RESTORE => {
                    for &h in &hwnds {
                        ShowWindow(h, SW_RESTORE);
                    }
                    if let Some(&first) = hwnds.first() {
                        SetForegroundWindow(first);
                    }
                }
                CMD_MINIMIZE => {
                    for &h in &hwnds {
                        ShowWindow(h, SW_MINIMIZE);
                    }
                }
                CMD_CLOSE => {
                    for &h in &hwnds {
                        PostMessageW(h, WM_CLOSE, 0, 0);
                    }
                }
                _ => {}
            }
        }
        self.refresh();
    }

    fn paint(&mut self, hdc: HDC, width: i32, height: i32) {
        unsafe {
            if self.mem_dc == 0
                || self.mem_bmp == 0
                || self.mem_w != width
                || self.mem_h != height
            {
                self.release_backbuffer();
                let mem_dc = CreateCompatibleDC(hdc);
                if mem_dc == 0 {
                    self.paint_inner(hdc, width, height);
                    return;
                }
                let bmp = CreateCompatibleBitmap(hdc, width, height);
                if bmp == 0 {
                    DeleteDC(mem_dc);
                    self.paint_inner(hdc, width, height);
                    return;
                }
                self.mem_old_bmp = SelectObject(mem_dc, bmp);
                self.mem_dc = mem_dc;
                self.mem_bmp = bmp;
                self.mem_w = width;
                self.mem_h = height;
            }
            let mem_dc = self.mem_dc;
            self.paint_inner(mem_dc, width, height);
            BitBlt(hdc, 0, 0, width, height, mem_dc, 0, 0, SRCCOPY);
        }
    }

    fn paint_inner(&mut self, hdc: HDC, width: i32, height: i32) {
        unsafe {
            // Background
            let full = RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            };
            FillRect(hdc, &full, self.br_bg);

            // Subtle top 1px hairline (#303030)
            let hairline = RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: 1,
            };
            FillRect(hdc, &hairline, self.br_top);

            SetBkMode(hdc, TRANSPARENT);
            let old_pen = SelectObject(hdc, self.pen_null);

            // Left Ferris launcher button (transparent ferris.png via AlphaBlend, F badge fallback)
            let fr = self.layout.ferris_rect;
            let rad_badge = scale_dip(10, self.dpi);
            if self.logo_bmp != 0 && self.logo_size > 0 {
                if self.hover == HitTarget::FerrisBtn {
                    SelectObject(hdc, self.pen_null);
                    SelectObject(hdc, self.br_btn_hover);
                    RoundRect(hdc, fr.left, fr.top, fr.right, fr.bottom, rad_badge, rad_badge);
                }
                let src_dc = CreateCompatibleDC(hdc);
                if src_dc != 0 {
                    let old_bmp = SelectObject(src_dc, self.logo_bmp);
                    let dx = fr.left + (fr.right - fr.left - self.logo_size) / 2;
                    let dy = fr.top + (fr.bottom - fr.top - self.logo_size) / 2;
                    let bf = BLENDFUNCTION {
                        blend_op: AC_SRC_OVER,
                        blend_flags: 0,
                        source_constant_alpha: 255,
                        alpha_format: AC_SRC_ALPHA,
                    };
                    AlphaBlend(
                        hdc,
                        dx,
                        dy,
                        self.logo_size,
                        self.logo_size,
                        src_dc,
                        0,
                        0,
                        self.logo_size,
                        self.logo_size,
                        bf,
                    );
                    SelectObject(src_dc, old_bmp);
                    DeleteDC(src_dc);
                }
            } else {
                SelectObject(
                    hdc,
                    if self.hover == HitTarget::FerrisBtn {
                        self.br_btn_hover
                    } else {
                        self.br_accent
                    },
                );
                RoundRect(hdc, fr.left, fr.top, fr.right, fr.bottom, rad_badge, rad_badge);
                SelectObject(hdc, self.font_badge);
                SetTextColor(hdc, COL_WHITE);
                let mut fr_txt = fr;
                let f_wide = to_wide("F");
                DrawTextW(
                    hdc,
                    f_wide.as_ptr(),
                    1,
                    &mut fr_txt,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
            }

            // Running app group buttons
            let icon_sz = scale_dip(20, self.dpi);
            let rad_btn = scale_dip(8, self.dpi);
            let pad_in = scale_dip(8, self.dpi);
            let ind_h = scale_dip(3, self.dpi).max(2);
            let group_count = self.groups.len().min(self.layout.app_rects.len());

            for i in 0..group_count {
                let rc = self.layout.app_rects[i];
                let g = &self.groups[i];
                let is_hover = self.hover == HitTarget::App(i);

                if g.is_active || is_hover {
                    SelectObject(hdc, self.pen_null);
                    SelectObject(
                        hdc,
                        if is_hover {
                            self.br_btn_hover
                        } else {
                            self.br_btn_active
                        },
                    );
                    RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, rad_btn, rad_btn);
                } else {
                    SelectObject(hdc, self.pen_idle_border);
                    SelectObject(hdc, self.br_bg);
                    RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, rad_btn, rad_btn);
                }

                // Icon
                let btn_w = rc.right - rc.left;
                let compact = btn_w < scale_dip(76, self.dpi);
                let icon_x = if compact {
                    rc.left + (btn_w - icon_sz) / 2
                } else {
                    rc.left + pad_in
                };
                let icon_y = rc.top + (rc.bottom - rc.top - icon_sz) / 2 - scale_dip(1, self.dpi);

                let hicon = resolve_group_icon(&mut self.icon_cache, g);
                if hicon != 0 {
                    DrawIconEx(hdc, icon_x, icon_y, hicon, icon_sz, icon_sz, 0, 0, DI_NORMAL);
                } else {
                    SelectObject(hdc, self.pen_null);
                    SelectObject(hdc, self.br_placeholder);
                    RoundRect(
                        hdc,
                        icon_x,
                        icon_y,
                        icon_x + icon_sz,
                        icon_y + icon_sz,
                        scale_dip(4, self.dpi),
                        scale_dip(4, self.dpi),
                    );
                }

                // Label
                if !compact {
                    let count_reserve = if g.hwnds.len() > 1 {
                        scale_dip(22, self.dpi)
                    } else {
                        0
                    };
                    let mut text_rc = RECT {
                        left: icon_x + icon_sz + scale_dip(7, self.dpi),
                        top: rc.top,
                        right: (rc.right - pad_in - count_reserve).max(icon_x + icon_sz),
                        bottom: rc.bottom - ind_h,
                    };
                    if text_rc.right > text_rc.left + 8 {
                        SelectObject(hdc, self.font_label);
                        SetTextColor(hdc, if g.is_active { COL_WHITE } else { COL_TEXT });
                        let label_w: Vec<u16> = g.label.encode_utf16().collect();
                        DrawTextW(
                            hdc,
                            label_w.as_ptr(),
                            label_w.len() as i32,
                            &mut text_rc,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                        );
                    }

                    // Multi-window count pill
                    if g.hwnds.len() > 1 {
                        let badge_sz = scale_dip(16, self.dpi);
                        let bx = rc.right - pad_in - badge_sz;
                        let by = rc.top + (rc.bottom - rc.top - badge_sz) / 2 - scale_dip(1, self.dpi);
                        SelectObject(hdc, self.pen_null);
                        SelectObject(hdc, self.br_badge);
                        RoundRect(hdc, bx, by, bx + badge_sz, by + badge_sz, badge_sz / 2, badge_sz / 2);
                        let mut b_rc = RECT {
                            left: bx,
                            top: by,
                            right: bx + badge_sz,
                            bottom: by + badge_sz,
                        };
                        let cnt = format!("{}", g.hwnds.len().min(99));
                        let cnt_w: Vec<u16> = cnt.encode_utf16().collect();
                        SelectObject(hdc, self.font_date);
                        SetTextColor(hdc, COL_TEXT);
                        DrawTextW(
                            hdc,
                            cnt_w.as_ptr(),
                            cnt_w.len() as i32,
                            &mut b_rc,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                        );
                    }
                }

                // Bottom active / running indicator pill
                let ind_w = if g.is_active {
                    scale_dip(22, self.dpi).min(btn_w - scale_dip(12, self.dpi)).max(8)
                } else {
                    scale_dip(8, self.dpi)
                };
                let ind_x = rc.left + (btn_w - ind_w) / 2;
                let ind_rc = RECT {
                    left: ind_x,
                    top: rc.bottom - ind_h,
                    right: ind_x + ind_w,
                    bottom: rc.bottom,
                };
                FillRect(
                    hdc,
                    &ind_rc,
                    if g.is_active {
                        self.br_accent
                    } else {
                        self.br_ind_idle
                    },
                );
            }

            // Right-side clock & date (HH:mm / dd.MM.yyyy)
            let cr = self.layout.clock_rect;
            let mid_y = height / 2;
            let mut time_rc = RECT {
                left: cr.left,
                top: scale_dip(4, self.dpi),
                right: cr.right,
                bottom: mid_y + scale_dip(1, self.dpi),
            };
            let mut date_rc = RECT {
                left: cr.left,
                top: mid_y - scale_dip(1, self.dpi),
                right: cr.right,
                bottom: height - scale_dip(4, self.dpi),
            };

            SelectObject(hdc, self.font_time);
            SetTextColor(hdc, COL_TIME);
            let time_w: Vec<u16> = self.time_str.encode_utf16().collect();
            DrawTextW(
                hdc,
                time_w.as_ptr(),
                time_w.len() as i32,
                &mut time_rc,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            SelectObject(hdc, self.font_date);
            SetTextColor(hdc, COL_DATE);
            let date_w: Vec<u16> = self.date_str.encode_utf16().collect();
            DrawTextW(
                hdc,
                date_w.as_ptr(),
                date_w.len() as i32,
                &mut date_rc,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            SelectObject(hdc, old_pen);
        }
    }
}

fn resolve_group_icon(icon_cache: &mut IconCache, g: &AppGroup) -> HICON {
    if let Some(cached) = icon_cache.get(&g.process_key) {
        return cached.unwrap_or(0);
    }
    let mut hicon: HICON = 0;
    if let Some(&first_hwnd) = g.hwnds.first() {
        hicon = try_get_window_icon_owned(first_hwnd);
    }
    if hicon == 0 && !g.exe_path.is_empty() {
        hicon = try_extract_exe_icon_owned(&g.exe_path);
    }
    let entry = if hicon != 0 { Some(hicon) } else { None };
    if let Some(evicted) = icon_cache.insert(g.process_key.clone(), entry) {
        destroy_hicon_safe(evicted);
    }
    hicon
}

fn make_segoe_font(height: i32, weight: i32) -> HFONT {
    let mut lf: LOGFONTW = unsafe { zeroed() };
    lf.lf_height = height;
    lf.lf_weight = weight;
    lf.lf_char_set = DEFAULT_CHARSET;
    lf.lf_quality = CLEARTYPE_QUALITY;
    let face = "Segoe UI";
    for (i, u) in face.encode_utf16().enumerate().take(31) {
        lf.lf_face_name[i] = u;
    }
    unsafe { CreateFontIndirectW(&lf) }
}

fn resolve_ferris_logo_path() -> Option<std::path::PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let local = dir.join("ferris.png");
            if local.is_file() {
                return Some(local);
            }
        }
    }
    let fallback = std::path::PathBuf::from(FERRIS_LOGO_FALLBACK_PATH);
    if fallback.is_file() {
        Some(fallback)
    } else {
        None
    }
}

fn fit_rect_centered(src_w: u32, src_h: u32, box_sz: i32) -> (i32, i32, i32, i32) {
    if src_w == 0 || src_h == 0 || box_sz <= 0 {
        return (0, 0, box_sz.max(0), box_sz.max(0));
    }
    let b = box_sz as f64;
    let sw = src_w as f64;
    let sh = src_h as f64;
    let scale = (b / sw).min(b / sh);
    let dw = (sw * scale).round().max(1.0).min(b) as i32;
    let dh = (sh * scale).round().max(1.0).min(b) as i32;
    ((box_sz - dw) / 2, (box_sz - dh) / 2, dw, dh)
}

fn premultiply_bgra(buf: &mut [u8]) {
    for px in buf.chunks_exact_mut(4) {
        let a = px[3] as u32;
        if a == 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
        } else if a < 255 {
            px[0] = ((px[0] as u32 * a + 127) / 255) as u8;
            px[1] = ((px[1] as u32 * a + 127) / 255) as u8;
            px[2] = ((px[2] as u32 * a + 127) / 255) as u8;
        }
    }
}

fn load_ferris_logo_dib(target_sz: i32) -> Option<HBITMAP> {
    if target_sz <= 0 {
        return None;
    }
    let path = resolve_ferris_logo_path()?;
    let path_w = to_wide(&path.to_string_lossy());

    unsafe {
        let mut token: usize = 0;
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: null(),
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        if GdiplusStartup(&mut token, &input, null_mut()) != 0 {
            return None;
        }

        let mut src_img: *mut c_void = null_mut();
        let mut dst_bmp: *mut c_void = null_mut();
        let mut graphics: *mut c_void = null_mut();
        let mut out_dib: HBITMAP = 0;

        if GdipCreateBitmapFromFile(path_w.as_ptr(), &mut src_img) == 0 && !src_img.is_null() {
            let mut src_w: u32 = 0;
            let mut src_h: u32 = 0;
            if GdipGetImageWidth(src_img, &mut src_w) == 0
                && GdipGetImageHeight(src_img, &mut src_h) == 0
                && src_w > 0
                && src_h > 0
            {
                let bmi = BITMAPINFO {
                    bmi_header: BITMAPINFOHEADER {
                        bi_size: size_of::<BITMAPINFOHEADER>() as DWORD,
                        bi_width: target_sz,
                        bi_height: -target_sz, // top-down DIB
                        bi_planes: 1,
                        bi_bit_count: 32,
                        bi_compression: BI_RGB,
                        bi_size_image: (target_sz * target_sz * 4) as DWORD,
                        bi_x_pels_per_meter: 0,
                        bi_y_pels_per_meter: 0,
                        bi_clr_used: 0,
                        bi_clr_important: 0,
                    },
                    bmi_colors: [0],
                };
                let mut bits: *mut c_void = null_mut();
                let dib = CreateDIBSection(0, &bmi, DIB_RGB_COLORS, &mut bits, 0, 0);
                if dib != 0 && !bits.is_null() {
                    let stride = target_sz * 4;
                    let byte_len = (target_sz * stride) as usize;
                    if GdipCreateBitmapFromScan0(
                        target_sz,
                        target_sz,
                        stride,
                        PIXEL_FORMAT_32BPP_ARGB,
                        bits as *mut u8,
                        &mut dst_bmp,
                    ) == 0
                        && !dst_bmp.is_null()
                        && GdipGetImageGraphicsContext(dst_bmp, &mut graphics) == 0
                        && !graphics.is_null()
                    {
                        GdipSetInterpolationMode(graphics, INTERPOLATION_HIGH_QUALITY_BICUBIC);
                        GdipSetPixelOffsetMode(graphics, PIXEL_OFFSET_MODE_HALF);
                        GdipSetCompositingQuality(graphics, COMPOSITING_QUALITY_HIGH_QUALITY);
                        GdipSetSmoothingMode(graphics, SMOOTHING_MODE_HIGH_QUALITY);
                        GdipGraphicsClear(graphics, 0x0000_0000);
                        let (dx, dy, dw, dh) = fit_rect_centered(src_w, src_h, target_sz);
                        let drawn = GdipDrawImageRectI(graphics, src_img, dx, dy, dw, dh) == 0;
                        GdipDeleteGraphics(graphics);
                        graphics = null_mut();
                        if drawn {
                            let slice = std::slice::from_raw_parts_mut(bits as *mut u8, byte_len);
                            premultiply_bgra(slice);
                            out_dib = dib;
                        }
                    }
                    if out_dib == 0 {
                        DeleteObject(dib);
                    }
                }
            }
        }

        if !graphics.is_null() {
            GdipDeleteGraphics(graphics);
        }
        if !dst_bmp.is_null() {
            GdipDisposeImage(dst_bmp);
        }
        if !src_img.is_null() {
            GdipDisposeImage(src_img);
        }
        GdiplusShutdown(token);

        if out_dib != 0 {
            Some(out_dib)
        } else {
            None
        }
    }
}

fn launch_ferris_launcher() {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join("ferris-launcher.exe");
            if candidate.exists() {
                let open = to_wide("open");
                let path = to_wide(&candidate.to_string_lossy());
                let cwd = to_wide(&dir.to_string_lossy());
                unsafe {
                    ShellExecuteW(0, open.as_ptr(), path.as_ptr(), null(), cwd.as_ptr(), SW_SHOWNORMAL);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Global state pointer for WndProc
// ---------------------------------------------------------------------------

static mut STATE_PTR: *mut AppState = null_mut();

unsafe fn state_mut() -> Option<&'static mut AppState> {
    if STATE_PTR.is_null() {
        None
    } else {
        Some(&mut *STATE_PTR)
    }
}

fn loword_i32(lp: LPARAM) -> i32 {
    (lp & 0xFFFF) as i16 as i32
}

fn hiword_i32(lp: LPARAM) -> i32 {
    ((lp >> 16) & 0xFFFF) as i16 as i32
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if let Some(st) = state_mut() {
        if msg == st.appbar_msg {
            if wparam == ABN_POSCHANGED {
                st.appbar_set_pos();
            } else if wparam == ABN_FULLSCREENAPP {
                let fs = if lparam != 0 {
                    is_fullscreen_on_monitor(st.hwnd, st.monitor.rect)
                } else {
                    false
                };
                st.apply_fullscreen_state(fs);
            }
            return 0;
        }
        if msg == st.taskbar_created_msg {
            st.appbar_registered = false;
            st.appbar_register();
            return 0;
        }

        match msg {
            WM_ERASEBKGND => return 1,
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rc: RECT = zeroed();
                GetClientRect(hwnd, &mut rc);
                let w = (rc.right - rc.left).max(1);
                let h = (rc.bottom - rc.top).max(1);
                st.paint(hdc, w, h);
                EndPaint(hwnd, &ps);
                return 0;
            }
            WM_SIZE => {
                let w = loword_i32(lparam).max(1);
                let h = hiword_i32(lparam).max(1);
                st.layout = compute_layout(w, h, st.dpi, st.groups.len());
                InvalidateRect(hwnd, null(), 0);
                return 0;
            }
            WM_TIMER => {
                if wparam == REFRESH_TIMER_ID {
                    st.refresh();
                }
                return 0;
            }
            WM_MOUSEMOVE => {
                let x = loword_i32(lparam);
                let y = hiword_i32(lparam);
                let next_hover = hit_test(&st.layout, x, y);
                SetCursor(if next_hover == HitTarget::None {
                    st.cursor_arrow
                } else {
                    st.cursor_hand
                });
                if next_hover != st.hover {
                    st.hover = next_hover;
                    InvalidateRect(hwnd, null(), 0);
                }
                if !st.tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cb_size: size_of::<TRACKMOUSEEVENT>() as DWORD,
                        dw_flags: TME_LEAVE,
                        hwnd_track: hwnd,
                        dw_hover_time: 0,
                    };
                    if TrackMouseEvent(&mut tme) != 0 {
                        st.tracking_leave = true;
                    }
                }
                return 0;
            }
            WM_MOUSELEAVE => {
                st.tracking_leave = false;
                if st.hover != HitTarget::None {
                    st.hover = HitTarget::None;
                    InvalidateRect(hwnd, null(), 0);
                }
                return 0;
            }
            WM_LBUTTONUP => {
                let x = loword_i32(lparam);
                let y = hiword_i32(lparam);
                st.handle_click(x, y);
                return 0;
            }
            WM_RBUTTONUP => {
                let x = loword_i32(lparam);
                let y = hiword_i32(lparam);
                st.handle_right_click(x, y);
                return 0;
            }
            WM_DPICHANGED => {
                let new_dpi = ((wparam >> 16) & 0xFFFF) as u32;
                if new_dpi >= 72 && new_dpi <= 480 {
                    st.dpi = new_dpi;
                    st.recreate_fonts();
                    st.reload_ferris_logo();
                }
                st.appbar_set_pos();
                InvalidateRect(hwnd, null(), 0);
                return 0;
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                match find_secondary_monitor() {
                    Some(mon) => {
                        st.monitor = mon;
                        st.dpi = get_dpi_for_hwnd(st.hwnd);
                        st.recreate_fonts();
                        st.reload_ferris_logo();
                        st.appbar_set_pos();
                        st.refresh();
                        InvalidateRect(hwnd, null(), 0);
                    }
                    None => {
                        DestroyWindow(hwnd);
                    }
                }
                return 0;
            }
            WM_DESTROY => {
                KillTimer(hwnd, REFRESH_TIMER_ID);
                st.cleanup();
                PostQuitMessage(0);
                return 0;
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

fn main() {
    enable_dpi_awareness();

    // Single-instance guard
    let mutex_name = to_wide("Local\\FerrisSecBar_SingleInstance");
    let h_mutex = unsafe { CreateMutexW(null(), 0, mutex_name.as_ptr()) };
    if h_mutex != 0 && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { CloseHandle(h_mutex) };
        return;
    }

    // Exit cleanly with code 0 when no secondary monitor is attached.
    let Some(monitor) = find_secondary_monitor() else {
        if h_mutex != 0 {
            unsafe { CloseHandle(h_mutex) };
        }
        return;
    };

    let appbar_msg = unsafe { RegisterWindowMessageW(to_wide("FerrisSecBarAppBarMsg").as_ptr()) };
    let taskbar_created_msg = unsafe { RegisterWindowMessageW(to_wide("TaskbarCreated").as_ptr()) };

    let mut state = Box::new(AppState::new(monitor, appbar_msg, taskbar_created_msg));
    let raw_state: *mut AppState = &mut *state;
    unsafe { STATE_PTR = raw_state };

    let h_inst = unsafe { GetModuleHandleW(null()) };
    let cls_name = to_wide("FerrisSecBarClass");
    let title = to_wide("Ferris Secondary Bar");

    let wc = WNDCLASSEXW {
        cb_size: size_of::<WNDCLASSEXW>() as UINT,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfn_wnd_proc: Some(wnd_proc),
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance: h_inst,
        h_icon: 0,
        h_cursor: state.cursor_arrow,
        hbr_background: state.br_bg,
        lpsz_menu_name: null(),
        lpsz_class_name: cls_name.as_ptr(),
        h_icon_sm: 0,
    };

    unsafe {
        if RegisterClassExW(&wc) == 0 {
            state.cleanup();
            STATE_PTR = null_mut();
            if h_mutex != 0 {
                CloseHandle(h_mutex);
            }
            return;
        }

        let mon = state.monitor.rect;
        let mon_w = (mon.right - mon.left).max(100);
        let init_h = BAR_HEIGHT_DIP;
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            cls_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
            mon.left,
            mon.bottom - init_h,
            mon_w,
            init_h,
            0,
            0,
            h_inst,
            null_mut(),
        );
        if hwnd == 0 {
            state.cleanup();
            STATE_PTR = null_mut();
            if h_mutex != 0 {
                CloseHandle(h_mutex);
            }
            return;
        }

        state.hwnd = hwnd;
        state.dpi = get_dpi_for_hwnd(hwnd);
        state.recreate_fonts();
        state.reload_ferris_logo();
        // Ensure monitor handle stays synced with MonitorFromRect
        let mut r = state.monitor.rect;
        state.monitor.handle = MonitorFromRect(&mut r, MONITOR_DEFAULTTONEAREST);

        state.appbar_register();
        state.refresh();
        SetTimer(hwnd, REFRESH_TIMER_ID, REFRESH_INTERVAL_MS, null());

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        state.cleanup();
        STATE_PTR = null_mut();
        if h_mutex != 0 {
            CloseHandle(h_mutex);
        }
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_rect(l: i32, t: i32, r: i32, b: i32) -> RECT {
        RECT {
            left: l,
            top: t,
            right: r,
            bottom: b,
        }
    }

    #[test]
    fn rgb_packs_bgr_colorref() {
        assert_eq!(COL_BG, 0x001E_1E1E);
        assert_eq!(COL_TOP_LINE, 0x0030_3030);
        assert_eq!(COL_ACCENT, 0x002B_5AE0);
    }

    #[test]
    fn pick_secondary_monitor_returns_none_for_single() {
        let primary = MonitorCandidate {
            handle: 1,
            rect: mk_rect(0, 0, 1920, 1080),
            is_primary: true,
        };
        assert_eq!(pick_first_secondary_monitor(&[]), None);
        assert_eq!(pick_first_secondary_monitor(&[primary]), None);
    }

    #[test]
    fn pick_secondary_monitor_skips_primary() {
        let m1 = MonitorCandidate {
            handle: 1,
            rect: mk_rect(0, 0, 1920, 1080),
            is_primary: true,
        };
        let m2 = MonitorCandidate {
            handle: 2,
            rect: mk_rect(1920, 0, 3840, 1080),
            is_primary: false,
        };
        let m3 = MonitorCandidate {
            handle: 3,
            rect: mk_rect(-1920, 0, 0, 1080),
            is_primary: false,
        };
        assert_eq!(pick_first_secondary_monitor(&[m1, m2, m3]), Some(m2));
    }

    #[test]
    fn dpi_scaling_and_bar_height() {
        assert_eq!(scale_dip(48, 96), 48);
        assert_eq!(scale_dip(48, 120), 60);
        assert_eq!(scale_dip(48, 144), 72);
        assert_eq!(compute_bar_height(96, 1080), 48);
        assert_eq!(compute_bar_height(192, 1080), 96);
        assert_eq!(compute_bar_height(192, 120), 60);
    }

    #[test]
    fn clock_and_date_formatting() {
        let st = SYSTEMTIME {
            year: 2026,
            month: 12,
            day_of_week: 6,
            day: 5,
            hour: 9,
            minute: 7,
            second: 42,
            milliseconds: 0,
        };
        assert_eq!(format_clock_time(&st), "09:07");
        assert_eq!(format_clock_date(&st), "05.12.2026");
    }

    #[test]
    fn process_name_and_friendly_label() {
        assert_eq!(
            extract_process_name(r"C:\Program Files\Google\Chrome\chrome.exe"),
            "chrome.exe"
        );
        assert_eq!(extract_process_name("/usr/bin/Code.EXE"), "code.exe");
        assert_eq!(friendly_app_label("chrome.exe", None), "Chrome");
        assert_eq!(
            friendly_app_label("notepad.exe", Some("notes.txt - Notepad")),
            "notes.txt - Notepad"
        );
        assert_eq!(friendly_app_label("", None), "App");
    }

    #[test]
    fn groups_windows_by_process_and_sorts_hwnds() {
        let wins = vec![
            RawWindow {
                hwnd: 30,
                process_key: "code.exe".into(),
                exe_path: r"C:\VSCode\Code.exe".into(),
                title: "main.rs".into(),
                is_active: false,
            },
            RawWindow {
                hwnd: 10,
                process_key: "chrome.exe".into(),
                exe_path: r"C:\Chrome\chrome.exe".into(),
                title: "Docs".into(),
                is_active: false,
            },
            RawWindow {
                hwnd: 20,
                process_key: "code.exe".into(),
                exe_path: r"C:\VSCode\Code.exe".into(),
                title: "Cargo.toml".into(),
                is_active: true,
            },
        ];
        let groups = group_windows_by_process(wins);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].process_key, "code.exe");
        assert_eq!(groups[0].hwnds, vec![20, 30]);
        assert!(groups[0].is_active);
        assert_eq!(groups[0].label, "Code");
        assert_eq!(groups[1].process_key, "chrome.exe");
        assert_eq!(groups[1].hwnds, vec![10]);
        assert!(!groups[1].is_active);
        assert_eq!(groups[1].label, "Docs");
    }

    #[test]
    fn click_action_single_and_cycle() {
        // Single window: minimize when active, focus when inactive, restore when iconic.
        assert_eq!(
            plan_group_click(&[100], 100, false, |_| false),
            ClickAction::Minimize(100)
        );
        assert_eq!(
            plan_group_click(&[100], 200, false, |_| false),
            ClickAction::Focus(100)
        );
        assert_eq!(
            plan_group_click(&[100], 100, true, |_| true),
            ClickAction::RestoreAndFocus(100)
        );

        // Multiple windows: cycle reliably through hwnds.
        let multi = [10, 20, 30];
        assert_eq!(
            plan_group_click(&multi, 99, false, |_| false),
            ClickAction::Focus(10)
        );
        assert_eq!(
            plan_group_click(&multi, 10, false, |h| h == 20),
            ClickAction::RestoreAndFocus(20)
        );
        assert_eq!(
            plan_group_click(&multi, 30, false, |_| false),
            ClickAction::Focus(10)
        );
        assert_eq!(
            plan_group_click(&[], 10, false, |_| false),
            ClickAction::None
        );
    }

    #[test]
    fn icon_cache_enforces_cap_128_and_lru() {
        let mut cache = IconCache::new(ICON_CACHE_CAP);
        for i in 0..ICON_CACHE_CAP {
            assert_eq!(cache.insert(format!("k{i}"), Some((i + 1) as HICON)), None);
        }
        // Touch k0 so k1 becomes oldest.
        assert_eq!(cache.get("k0"), Some(Some(1)));
        let evicted = cache.insert("k_new".into(), Some(999));
        assert_eq!(evicted, Some(2));
        assert_eq!(cache.entries.len(), ICON_CACHE_CAP);
        assert_eq!(cache.get("k0"), Some(Some(1)));
        assert_eq!(cache.get("k1"), None);
        assert_eq!(cache.get("k_new"), Some(Some(999)));
    }

    #[test]
    fn icon_cache_stores_negative_lookups() {
        let mut cache = IconCache::new(4);
        assert_eq!(cache.get("missing.exe"), None);
        assert_eq!(cache.insert("missing.exe".into(), None), None);
        assert_eq!(cache.get("missing.exe"), Some(None));
        assert_eq!(cache.insert("zero.exe".into(), Some(0)), None);
        assert_eq!(cache.get("zero.exe"), Some(None));
        assert!(cache.drain_handles().is_empty());
    }

    #[test]
    fn fullscreen_detection_covers_monitor() {
        let mon = mk_rect(1920, 0, 3840, 1080);
        // Fullscreen borderless or slightly oversized
        assert!(rect_covers_monitor(mk_rect(1920, 0, 3840, 1080), mon));
        assert!(rect_covers_monitor(mk_rect(1912, -8, 3848, 1088), mon));
        // Maximized window respecting 48px AppBar is NOT fullscreen
        assert!(!rect_covers_monitor(mk_rect(1920, 0, 3840, 1032), mon));
        // Window on primary monitor is NOT fullscreen on secondary
        assert!(!rect_covers_monitor(mk_rect(0, 0, 1920, 1080), mon));
    }

    #[test]
    fn layout_and_hit_test() {
        let layout = compute_layout(1920, 48, 96, 3);
        assert_eq!(layout.app_rects.len(), 3);
        assert!(layout.app_rects[2].right < layout.clock_rect.left);
        let fx = layout.ferris_rect.left + 2;
        let fy = layout.ferris_rect.top + 2;
        assert_eq!(hit_test(&layout, fx, fy), HitTarget::FerrisBtn);
        let ax = layout.app_rects[1].left + 4;
        let ay = layout.app_rects[1].top + 4;
        assert_eq!(hit_test(&layout, ax, ay), HitTarget::App(1));
        assert_eq!(hit_test(&layout, 1910, 24), HitTarget::None);
    }

    #[test]
    fn signature_changes_on_time_or_active_state() {
        let mut g = vec![AppGroup {
            process_key: "notepad.exe".into(),
            exe_path: String::new(),
            label: "Notepad".into(),
            hwnds: vec![1],
            is_active: false,
        }];
        let s1 = build_signature(&g, "12:00", "20.12.2026");
        let s2 = build_signature(&g, "12:01", "20.12.2026");
        assert_ne!(s1, s2);
        g[0].is_active = true;
        let s3 = build_signature(&g, "12:00", "20.12.2026");
        assert_ne!(s1, s3);
    }

    #[test]
    fn premultiply_bgra_scales_rgb_by_alpha() {
        let mut px = [200u8, 100, 50, 0, 200, 100, 50, 128, 200, 100, 50, 255];
        premultiply_bgra(&mut px);
        assert_eq!(&px[0..4], &[0, 0, 0, 0]);
        assert_eq!(&px[4..8], &[100, 50, 25, 128]);
        assert_eq!(&px[8..12], &[200, 100, 50, 255]);
    }

    #[test]
    fn fit_rect_preserves_aspect_ratio() {
        assert_eq!(fit_rect_centered(512, 512, 26), (0, 0, 26, 26));
        assert_eq!(fit_rect_centered(200, 100, 26), (0, 6, 26, 13));
        assert_eq!(fit_rect_centered(100, 200, 26), (6, 0, 13, 26));
    }
}
