#![windows_subsystem = "windows"]

mod gpu_d2d;

use std::cell::RefCell;
use std::collections::HashSet;
use std::ffi::c_void;
use std::fs;
use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

// ---------------------------------------------------------------------------
// Layout & Visual Constants
// ---------------------------------------------------------------------------

const TILE_W: i32 = 108;
const TILE_H: i32 = 96;
const ICON_SIZE: i32 = 42;
const GRID_PAD: i32 = 12;

const FALLBACK_BG_R: u8 = 0x11;
const FALLBACK_BG_G: u8 = 0x16;
const FALLBACK_BG_B: u8 = 0x18;

const LABEL_COLOR: u32 = 0x00FAF7F5; // COLORREF BGR for #F5F7FA
const SHADOW_COLOR: u32 = 0x00000000; // #000000 offset 1px

const MARQUEE_R: u8 = 0xE0;
const MARQUEE_G: u8 = 0x5A;
const MARQUEE_B: u8 = 0x2B;
const MARQUEE_FILL_A: u8 = 0x38;
const MARQUEE_BORDER_A: u8 = 0xD8;

const PILL_FILL_R: u8 = 0x12;
const PILL_FILL_G: u8 = 0x16;
const PILL_FILL_B: u8 = 0x1A;
const PILL_FILL_A: u8 = 0x8C;
const PILL_BORDER_A: u8 = 0x99;

// ---------------------------------------------------------------------------
// Win32 Types & Constants
// ---------------------------------------------------------------------------

type BOOL = i32;
type DWORD = u32;
type UINT = u32;
type WORD = u16;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type ATOM = u16;
type COLORREF = u32;

type HANDLE = *mut c_void;
type HWND = *mut c_void;
type HINSTANCE = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HBRUSH = *mut c_void;
type HMENU = *mut c_void;
type HDC = *mut c_void;
type HBITMAP = *mut c_void;
type HFONT = *mut c_void;
type HGDIOBJ = *mut c_void;
type HKEY = *mut c_void;

type HMONITOR = *mut c_void;

type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;
type MONITORENUMPROC =
    Option<unsafe extern "system" fn(HMONITOR, HDC, *mut RECT, LPARAM) -> BOOL>;

const CS_DBLCLKS: UINT = 0x0008;
const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;

const WS_POPUP: DWORD = 0x8000_0000;
const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
const WS_CLIPSIBLINGS: DWORD = 0x0400_0000;
const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;
const WS_EX_NOACTIVATE: DWORD = 0x0800_0000;

const SW_SHOWNOACTIVATE: i32 = 4;
const SW_SHOWNORMAL: i32 = 1;

const HWND_BOTTOM: HWND = 1isize as HWND;
const SWP_NOSIZE: UINT = 0x0001;
const SWP_NOMOVE: UINT = 0x0002;
const SWP_NOACTIVATE: UINT = 0x0010;

const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;
const SM_XVIRTUALSCREEN: i32 = 76;
const SM_YVIRTUALSCREEN: i32 = 77;
const SM_CXVIRTUALSCREEN: i32 = 78;
const SM_CYVIRTUALSCREEN: i32 = 79;

const SPI_GETWORKAREA: UINT = 0x0030;
const SPI_GETDESKWALLPAPER: UINT = 0x0073;
const FALLBACK_TASKBAR_RESERVE: i32 = 52;

const COINIT_APARTMENTTHREADED: DWORD = 0x2;
const CLSCTX_INPROC_SERVER: DWORD = 0x1;
const STGM_READ: DWORD = 0x0;
const SLGP_RAWPATH: DWORD = 0x4;

const WM_DESTROY: UINT = 0x0002;
const WM_PAINT: UINT = 0x000F;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_SETTINGCHANGE: UINT = 0x001A;
const WM_MOUSEACTIVATE: UINT = 0x0021;
const WM_WINDOWPOSCHANGING: UINT = 0x0046;
const WM_DISPLAYCHANGE: UINT = 0x007E;
const WM_KEYDOWN: UINT = 0x0100;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_LBUTTONDBLCLK: UINT = 0x0203;

const MA_ACTIVATE: LRESULT = 1;
const IDC_ARROW: *const u16 = 32512usize as *const u16;

const VK_ESCAPE: WPARAM = 0x1B;
const VK_DELETE: WPARAM = 0x2E;
const VK_F5: WPARAM = 0x74;
const VK_CONTROL: i32 = 0x11;

const BI_RGB: DWORD = 0;
const DIB_RGB_COLORS: UINT = 0;
const SRCCOPY: DWORD = 0x00CC_0020;
const TRANSPARENT: i32 = 1;
const FW_NORMAL: i32 = 400;
const DEFAULT_CHARSET: DWORD = 1;
const OUT_DEFAULT_PRECIS: DWORD = 0;
const CLIP_DEFAULT_PRECIS: DWORD = 0;
const CLEARTYPE_QUALITY: DWORD = 5;
const DEFAULT_PITCH: DWORD = 0;

const DT_TOP: UINT = 0x0000;
const DT_CENTER: UINT = 0x0001;
const DT_WORDBREAK: UINT = 0x0010;
const DT_NOPREFIX: UINT = 0x0800;
const DT_END_ELLIPSIS: UINT = 0x8000;

const DI_NORMAL: UINT = 0x0003;

const SHGFI_ICON: UINT = 0x0000_0100;
const SHGFI_LARGEICON: UINT = 0x0000_0000;

const FO_DELETE: UINT = 0x0003;
const FOF_ALLOWUNDO: WORD = 0x0040;

const HKEY_CURRENT_USER: HKEY = 0x8000_0001usize as HKEY;
const KEY_READ: DWORD = 0x0002_0019;
const REG_SZ: DWORD = 1;

const INTERPOLATION_MODE_HIGH_QUALITY_BICUBIC: i32 = 7;
const PIXEL_OFFSET_MODE_HALF: i32 = 4;
const UNIT_PIXEL: i32 = 2;

const MAX_WALLPAPER_PATH: usize = 520;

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
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
    time: DWORD,
    pt: POINT,
    l_private: DWORD,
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
struct WINDOWPOS {
    hwnd: HWND,
    hwnd_insert_after: HWND,
    x: i32,
    y: i32,
    cx: i32,
    cy: i32,
    flags: UINT,
}

#[repr(C)]
struct BITMAPINFOHEADER {
    bi_size: DWORD,
    bi_width: i32,
    bi_height: i32,
    bi_planes: WORD,
    bi_bit_count: WORD,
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
struct SHFILEINFOW {
    h_icon: HICON,
    i_icon: i32,
    dw_attributes: DWORD,
    sz_display_name: [u16; 260],
    sz_type_name: [u16; 80],
}

#[repr(C)]
struct SHFILEOPSTRUCTW {
    hwnd: HWND,
    w_func: UINT,
    p_from: *const u16,
    p_to: *const u16,
    f_flags: WORD,
    f_any_operations_aborted: BOOL,
    h_name_mappings: *mut c_void,
    lpsz_progress_title: *const u16,
}

#[repr(C)]
struct GUID {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const CLSID_SHELL_LINK: GUID = GUID {
    data1: 0x00021401,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_ISHELL_LINK_W: GUID = GUID {
    data1: 0x000214F9,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_IPERSIST_FILE: GUID = GUID {
    data1: 0x0000010B,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: *const c_void,
    suppress_background_thread: BOOL,
    suppress_external_codecs: BOOL,
}

// ---------------------------------------------------------------------------
// Win32 FFI Links
// ---------------------------------------------------------------------------

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(wc: *const WNDCLASSEXW) -> ATOM;
    fn CreateWindowExW(
        ex_style: DWORD,
        class_name: *const u16,
        window_name: *const u16,
        style: DWORD,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: HWND,
        menu: HMENU,
        instance: HINSTANCE,
        param: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
    fn ShowWindow(hwnd: HWND, cmd_show: i32) -> BOOL;
    fn UpdateWindow(hwnd: HWND) -> BOOL;
    fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> BOOL;
    fn TranslateMessage(msg: *const MSG) -> BOOL;
    fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    fn PostQuitMessage(exit_code: i32);
    fn BeginPaint(hwnd: HWND, ps: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hwnd: HWND, ps: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: BOOL) -> BOOL;
    fn LoadCursorW(instance: HINSTANCE, cursor_name: *const u16) -> HCURSOR;
    fn GetSystemMetrics(index: i32) -> i32;
    fn SetWindowPos(
        hwnd: HWND,
        insert_after: HWND,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: UINT,
    ) -> BOOL;
    fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    fn SetFocus(hwnd: HWND) -> HWND;
    fn SetCapture(hwnd: HWND) -> HWND;
    fn ReleaseCapture() -> BOOL;
    fn GetKeyState(virt_key: i32) -> i16;
    fn SystemParametersInfoW(
        ui_action: UINT,
        ui_param: UINT,
        pv_param: *mut c_void,
        f_win_ini: UINT,
    ) -> BOOL;
    fn DrawIconEx(
        hdc: HDC,
        x_left: i32,
        y_top: i32,
        h_icon: HICON,
        cx_width: i32,
        cy_width: i32,
        istep_if_ani_cur: UINT,
        hbr_flicker_free_draw: HBRUSH,
        di_flags: UINT,
    ) -> BOOL;
    fn DestroyIcon(h_icon: HICON) -> BOOL;
    fn DrawTextW(hdc: HDC, text: *const u16, count: i32, rect: *mut RECT, format: UINT) -> i32;
    fn SetProcessDPIAware() -> BOOL;
    fn EnumDisplayMonitors(
        hdc: HDC,
        lprc_clip: *const RECT,
        lpfn_enum: MONITORENUMPROC,
        dw_data: LPARAM,
    ) -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn CreateDIBSection(
        hdc: HDC,
        pbmi: *const BITMAPINFO,
        usage: UINT,
        ppv_bits: *mut *mut c_void,
        h_section: HANDLE,
        offset: DWORD,
    ) -> HBITMAP;
    fn SelectObject(hdc: HDC, obj: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(obj: HGDIOBJ) -> BOOL;
    fn BitBlt(
        hdc_dest: HDC,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
        hdc_src: HDC,
        x_src: i32,
        y_src: i32,
        rop: DWORD,
    ) -> BOOL;
    fn CreateFontW(
        c_height: i32,
        c_width: i32,
        c_escapement: i32,
        c_orientation: i32,
        c_weight: i32,
        b_italic: DWORD,
        b_underline: DWORD,
        b_strike_out: DWORD,
        i_char_set: DWORD,
        i_out_precision: DWORD,
        i_clip_precision: DWORD,
        i_quality: DWORD,
        i_pitch_and_family: DWORD,
        psz_face_name: *const u16,
    ) -> HFONT;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    fn GdiFlush() -> BOOL;
}

#[link(name = "shell32")]
extern "system" {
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
    fn SHFileOperationW(lp_file_op: *mut SHFILEOPSTRUCTW) -> i32;
    fn ExtractIconExW(
        lpsz_file: *const u16,
        n_icon_index: i32,
        phicon_large: *mut HICON,
        phicon_small: *mut HICON,
        n_icons: UINT,
    ) -> UINT;
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: DWORD) -> i32;
    fn CoUninitialize();
    fn CoCreateInstance(
        rclsid: *const GUID,
        p_unk_outer: *mut c_void,
        dw_cls_context: DWORD,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(
        h_key: HKEY,
        lp_sub_key: *const u16,
        ul_options: DWORD,
        sam_desired: DWORD,
        phk_result: *mut HKEY,
    ) -> i32;
    fn RegQueryValueExW(
        h_key: HKEY,
        lp_value_name: *const u16,
        lp_reserved: *mut DWORD,
        lp_type: *mut DWORD,
        lp_data: *mut u8,
        lpcb_data: *mut DWORD,
    ) -> i32;
    fn RegCloseKey(h_key: HKEY) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(module_name: *const u16) -> HINSTANCE;
    fn ExpandEnvironmentStringsW(src: *const u16, dst: *mut u16, size: DWORD) -> DWORD;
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
    fn GdipGetImageWidth(image: *mut c_void, width: *mut u32) -> i32;
    fn GdipGetImageHeight(image: *mut c_void, height: *mut u32) -> i32;
    fn GdipCreateFromHDC(hdc: HDC, graphics: *mut *mut c_void) -> i32;
    fn GdipSetInterpolationMode(graphics: *mut c_void, mode: i32) -> i32;
    fn GdipSetPixelOffsetMode(graphics: *mut c_void, mode: i32) -> i32;
    fn GdipDrawImageRectRectI(
        graphics: *mut c_void,
        image: *mut c_void,
        dst_x: i32,
        dst_y: i32,
        dst_w: i32,
        dst_h: i32,
        src_x: i32,
        src_y: i32,
        src_w: i32,
        src_h: i32,
        src_unit: i32,
        img_attrs: *const c_void,
        callback: *const c_void,
        callback_data: *mut c_void,
    ) -> i32;
    fn GdipDeleteGraphics(graphics: *mut c_void) -> i32;
    fn GdipDisposeImage(image: *mut c_void) -> i32;
}

// ---------------------------------------------------------------------------
// Pure Helpers (unit-testable)
// ---------------------------------------------------------------------------

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_buf_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn is_skipped_desktop_file(name: &str) -> bool {
    name.eq_ignore_ascii_case("desktop.ini")
}

fn strip_desktop_ext(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".lnk") || lower.ends_with(".url") {
        let new_len = name.len() - 4;
        if new_len > 0 {
            return name[..new_len].to_string();
        }
    }
    name.to_string()
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct DesktopItem {
    full_path: String,
    display_name: String,
    display_utf16: Vec<u16>,
    is_dir: bool,
    h_icon: HICON,
    tile_rect: RECT,
}

fn sort_items(items: &mut [DesktopItem]) {
    items.sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a
            .display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
            .then_with(|| a.display_name.cmp(&b.display_name)),
    });
}

fn compute_cover_crop_rect(src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> (i32, i32, i32, i32) {
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 {
        return (0, 0, src_w.max(1) as i32, src_h.max(1) as i32);
    }
    let src_ratio = src_w as f64 / src_h as f64;
    let dst_ratio = dst_w as f64 / dst_h as f64;

    if src_ratio > dst_ratio {
        // Source is wider than destination: crop left/right
        let crop_w = ((src_h as f64) * dst_ratio).round().clamp(1.0, src_w as f64) as i32;
        let offset_x = (src_w as i32 - crop_w) / 2;
        (offset_x, 0, crop_w, src_h as i32)
    } else {
        // Source is taller than destination: crop top/bottom
        let crop_h = ((src_w as f64) / dst_ratio).round().clamp(1.0, src_h as f64) as i32;
        let offset_y = (src_h as i32 - crop_h) / 2;
        (0, offset_y, src_w as i32, crop_h)
    }
}

fn compute_work_rect(screen_w: i32, screen_h: i32, raw_work: Option<RECT>) -> RECT {
    let mut work = raw_work.unwrap_or(RECT {
        left: 0,
        top: 0,
        right: screen_w,
        bottom: screen_h,
    });
    if work.right <= work.left || work.bottom <= work.top {
        work = RECT {
            left: 0,
            top: 0,
            right: screen_w,
            bottom: screen_h,
        };
    }
    if work.bottom >= screen_h {
        work.bottom = (screen_h - FALLBACK_TASKBAR_RESERVE).max(work.top + TILE_H + 2 * GRID_PAD);
    }
    work
}

fn translate_rect_to_client(r: &RECT, vx: i32, vy: i32) -> RECT {
    RECT {
        left: r.left - vx,
        top: r.top - vy,
        right: r.right - vx,
        bottom: r.bottom - vy,
    }
}

fn monitor_client_rects(vx: i32, vy: i32, vw: i32, vh: i32, raw_monitors: &[RECT]) -> Vec<RECT> {
    let mut out: Vec<RECT> = raw_monitors
        .iter()
        .filter(|r| r.right > r.left && r.bottom > r.top)
        .map(|r| translate_rect_to_client(r, vx, vy))
        .collect();
    if out.is_empty() {
        out.push(RECT {
            left: 0,
            top: 0,
            right: vw,
            bottom: vh,
        });
    }
    out
}

fn get_virtual_screen_bounds() -> (i32, i32, i32, i32) {
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if vw > 0 && vh > 0 {
            (vx, vy, vw.max(200), vh.max(200))
        } else {
            (
                0,
                0,
                GetSystemMetrics(SM_CXSCREEN).max(200),
                GetSystemMetrics(SM_CYSCREEN).max(200),
            )
        }
    }
}

unsafe extern "system" fn enum_monitor_cb(
    _hmon: HMONITOR,
    _hdc: HDC,
    lprc: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    if !lprc.is_null() && lparam != 0 {
        let list = &mut *(lparam as *mut Vec<RECT>);
        list.push(*lprc);
    }
    1
}

fn get_monitor_client_rects(vx: i32, vy: i32, vw: i32, vh: i32) -> Vec<RECT> {
    let mut raw: Vec<RECT> = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(enum_monitor_cb),
            &mut raw as *mut Vec<RECT> as LPARAM,
        );
    }
    monitor_client_rects(vx, vy, vw, vh, &raw)
}

fn get_work_rect(vx: i32, vy: i32) -> RECT {
    let primary_w = unsafe { GetSystemMetrics(SM_CXSCREEN).max(200) };
    let primary_h = unsafe { GetSystemMetrics(SM_CYSCREEN).max(200) };
    let mut rc = RECT::default();
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            &mut rc as *mut RECT as *mut c_void,
            0,
        )
    };
    let raw = if ok != 0 { Some(rc) } else { None };
    let screen_work = compute_work_rect(primary_w, primary_h, raw);
    translate_rect_to_client(&screen_work, vx, vy)
}

#[cfg(test)]
fn compute_tile_rect(index: usize, screen_h: i32) -> RECT {
    compute_tile_rect_in_work(
        index,
        &RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: screen_h,
        },
    )
}

fn compute_tile_rect_in_work(index: usize, work: &RECT) -> RECT {
    let avail_h = (work.bottom - work.top - 2 * GRID_PAD).max(TILE_H);
    let rows_per_col = (avail_h / TILE_H).max(1) as usize;
    let col = (index / rows_per_col) as i32;
    let row = (index % rows_per_col) as i32;
    let x = work.left + GRID_PAD + col * TILE_W;
    let y = work.top + GRID_PAD + row * TILE_H;
    RECT {
        left: x,
        top: y,
        right: x + TILE_W,
        bottom: y + TILE_H,
    }
}

fn parse_url_icon_info(content: &str) -> Option<(String, i32)> {
    let mut icon_file: Option<String> = None;
    let mut icon_index: i32 = 0;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim().trim_matches('"');
            if key.eq_ignore_ascii_case("IconFile") && !val.is_empty() {
                icon_file = Some(val.to_string());
            } else if key.eq_ignore_ascii_case("IconIndex") {
                if let Ok(idx) = val.parse::<i32>() {
                    icon_index = idx;
                }
            }
        }
    }
    icon_file.map(|f| (f, icon_index))
}

fn point_in_rect(x: i32, y: i32, r: &RECT) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

fn normalize_rect(x1: i32, y1: i32, x2: i32, y2: i32) -> RECT {
    RECT {
        left: x1.min(x2),
        top: y1.min(y2),
        right: x1.max(x2),
        bottom: y1.max(y2),
    }
}

fn clamp_paint_rect(rc: &RECT, buf_w: i32, buf_h: i32) -> Option<(i32, i32, i32, i32)> {
    let x0 = rc.left.max(0);
    let y0 = rc.top.max(0);
    let x1 = rc.right.min(buf_w);
    let y1 = rc.bottom.min(buf_h);
    let rw = x1 - x0;
    let rh = y1 - y0;
    if rw > 0 && rh > 0 {
        Some((x0, y0, rw, rh))
    } else {
        None
    }
}

fn rects_intersect(a: &RECT, b: &RECT) -> bool {
    a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
}

fn build_double_null_pfrom(paths: &[String]) -> Vec<u16> {
    let mut out = Vec::new();
    for p in paths {
        if !p.is_empty() {
            out.extend(p.encode_utf16());
            out.push(0);
        }
    }
    out.push(0);
    if out.len() == 1 {
        out.push(0);
    }
    out
}

#[inline]
fn blend_pixel(dst: &mut u32, sr: u8, sg: u8, sb: u8, sa: u8) {
    let inv = 255u32 - sa as u32;
    let a = sa as u32;
    let dr = (*dst >> 16) & 0xFF;
    let dg = (*dst >> 8) & 0xFF;
    let db = *dst & 0xFF;
    let r = (sr as u32 * a + dr * inv) / 255;
    let g = (sg as u32 * a + dg * inv) / 255;
    let b = (sb as u32 * a + db * inv) / 255;
    *dst = (r << 16) | (g << 8) | b;
}

fn blend_rect_border(
    bits: &mut [u32],
    buf_w: i32,
    buf_h: i32,
    rect: &RECT,
    fill: (u8, u8, u8, u8),
    border: (u8, u8, u8, u8),
) {
    let x0 = rect.left.max(0);
    let y0 = rect.top.max(0);
    let x1 = rect.right.min(buf_w);
    let y1 = rect.bottom.min(buf_h);
    if x1 <= x0 || y1 <= y0 {
        return;
    }

    for y in y0..y1 {
        let row_off = (y * buf_w) as usize;
        let is_edge_y = y == y0 || y == y1 - 1;
        for x in x0..x1 {
            let is_edge = is_edge_y || x == x0 || x == x1 - 1;
            let (r, g, b, a) = if is_edge { border } else { fill };
            blend_pixel(&mut bits[row_off + x as usize], r, g, b, a);
        }
    }
}

fn blend_pill_rect(
    bits: &mut [u32],
    buf_w: i32,
    buf_h: i32,
    rect: &RECT,
    radius: i32,
    fill: (u8, u8, u8, u8),
    border: (u8, u8, u8, u8),
) {
    let x0 = rect.left.max(0);
    let y0 = rect.top.max(0);
    let x1 = rect.right.min(buf_w);
    let y1 = rect.bottom.min(buf_h);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let rad = radius.min((x1 - x0) / 2).min((y1 - y0) / 2).max(0);
    let rad_sq = (rad * rad) as f32;
    let inner_rad_sq = ((rad - 1).max(0) * (rad - 1).max(0)) as f32;

    for y in y0..y1 {
        let row_off = (y * buf_w) as usize;
        let dy = if y < y0 + rad {
            (y0 + rad - y) as f32
        } else if y >= y1 - rad {
            (y - (y1 - rad - 1)) as f32
        } else {
            0.0
        };
        for x in x0..x1 {
            let dx = if x < x0 + rad {
                (x0 + rad - x) as f32
            } else if x >= x1 - rad {
                (x - (x1 - rad - 1)) as f32
            } else {
                0.0
            };

            let is_border = if dx > 0.0 && dy > 0.0 {
                let d2 = dx * dx + dy * dy;
                if d2 > rad_sq {
                    continue;
                }
                d2 > inner_rad_sq
            } else {
                x == x0 || x == x1 - 1 || y == y0 || y == y1 - 1
            };

            let (r, g, b, a) = if is_border { border } else { fill };
            blend_pixel(&mut bits[row_off + x as usize], r, g, b, a);
        }
    }
}

// ---------------------------------------------------------------------------
// DIB Surface Wrapper
// ---------------------------------------------------------------------------

struct DibSurface {
    hdc: HDC,
    hbmp: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u32,
    w: i32,
    h: i32,
}

impl DibSurface {
    fn new(w: i32, h: i32) -> Option<Self> {
        let w = w.max(1);
        let h = h.max(1);
        unsafe {
            let hdc = CreateCompatibleDC(null_mut());
            if hdc.is_null() {
                return None;
            }
            let bmi = BITMAPINFO {
                bmi_header: BITMAPINFOHEADER {
                    bi_size: size_of::<BITMAPINFOHEADER>() as DWORD,
                    bi_width: w,
                    bi_height: -h, // top-down DIB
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
            let mut raw_bits: *mut c_void = null_mut();
            let hbmp = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut raw_bits, null_mut(), 0);
            if hbmp.is_null() || raw_bits.is_null() {
                DeleteDC(hdc);
                return None;
            }
            let old_obj = SelectObject(hdc, hbmp);
            Some(Self {
                hdc,
                hbmp,
                old_obj,
                bits: raw_bits as *mut u32,
                w,
                h,
            })
        }
    }

    fn pixels_mut(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize) }
    }

    fn pixels(&self) -> &[u32] {
        unsafe { std::slice::from_raw_parts(self.bits, (self.w * self.h) as usize) }
    }

    fn fill_rgb(&mut self, r: u8, g: u8, b: u8) {
        let color = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
        self.pixels_mut().fill(color);
    }
}

impl Drop for DibSurface {
    fn drop(&mut self) {
        unsafe {
            if !self.hdc.is_null() {
                if !self.old_obj.is_null() {
                    SelectObject(self.hdc, self.old_obj);
                }
                if !self.hbmp.is_null() {
                    DeleteObject(self.hbmp);
                }
                DeleteDC(self.hdc);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Wallpaper Loading (SPI -> HKCU Registry -> TranscodedWallpaper)
// ---------------------------------------------------------------------------

fn read_spi_wallpaper() -> Option<String> {
    let mut buf = vec![0u16; MAX_WALLPAPER_PATH];
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as UINT,
            buf.as_mut_ptr() as *mut c_void,
            0,
        )
    };
    if ok != 0 {
        let s = wide_buf_to_string(&buf).trim().to_string();
        if !s.is_empty() && Path::new(&s).is_file() {
            return Some(s);
        }
    }
    None
}

fn read_reg_wallpaper() -> Option<String> {
    let subkey = to_wide_null("Control Panel\\Desktop");
    let value_name = to_wide_null("WallPaper");
    let mut hkey: HKEY = null_mut();
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) };
    if status != 0 || hkey.is_null() {
        return None;
    }

    let mut val_type: DWORD = 0;
    let mut byte_len: DWORD = (MAX_WALLPAPER_PATH * 2) as DWORD;
    let mut buf = vec![0u16; MAX_WALLPAPER_PATH];
    let q = unsafe {
        RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            null_mut(),
            &mut val_type,
            buf.as_mut_ptr() as *mut u8,
            &mut byte_len,
        )
    };
    unsafe { RegCloseKey(hkey) };

    if q == 0 && val_type == REG_SZ {
        let chars = (byte_len as usize) / 2;
        let s = wide_buf_to_string(&buf[..chars.min(buf.len())])
            .trim()
            .to_string();
        if !s.is_empty() && Path::new(&s).is_file() {
            return Some(s);
        }
    }
    None
}

fn transcoded_wallpaper_path() -> Option<String> {
    let appdata = std::env::var("APPDATA").ok()?;
    let p = PathBuf::from(appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Themes")
        .join("TranscodedWallpaper");
    if p.is_file() {
        return Some(p.to_string_lossy().into_owned());
    }
    None
}

fn resolve_wallpaper_path() -> Option<String> {
    read_spi_wallpaper()
        .or_else(read_reg_wallpaper)
        .or_else(transcoded_wallpaper_path)
}

fn load_wallpaper_surface(vx: i32, vy: i32, w: i32, h: i32) -> DibSurface {
    let mut surface = DibSurface::new(w, h).expect("create wallpaper DIB");
    surface.fill_rgb(FALLBACK_BG_R, FALLBACK_BG_G, FALLBACK_BG_B);

    let Some(path) = resolve_wallpaper_path() else {
        return surface;
    };

    let monitors = get_monitor_client_rects(vx, vy, w, h);

    unsafe {
        let mut token: usize = 0;
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: null(),
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        if GdiplusStartup(&mut token, &input, null_mut()) != 0 {
            return surface;
        }

        let wide_path = to_wide_null(&path);
        let mut img: *mut c_void = null_mut();
        if GdipCreateBitmapFromFile(wide_path.as_ptr(), &mut img) == 0 && !img.is_null() {
            let mut src_w: u32 = 0;
            let mut src_h: u32 = 0;
            if GdipGetImageWidth(img, &mut src_w) == 0
                && GdipGetImageHeight(img, &mut src_h) == 0
                && src_w > 0
                && src_h > 0
            {
                let mut g: *mut c_void = null_mut();
                if GdipCreateFromHDC(surface.hdc, &mut g) == 0 && !g.is_null() {
                    GdipSetInterpolationMode(g, INTERPOLATION_MODE_HIGH_QUALITY_BICUBIC);
                    GdipSetPixelOffsetMode(g, PIXEL_OFFSET_MODE_HALF);
                    for mon in &monitors {
                        let mw = mon.right - mon.left;
                        let mh = mon.bottom - mon.top;
                        if mw <= 0 || mh <= 0 {
                            continue;
                        }
                        let (sx, sy, sw, sh) =
                            compute_cover_crop_rect(src_w, src_h, mw as u32, mh as u32);
                        GdipDrawImageRectRectI(
                            g,
                            img,
                            mon.left,
                            mon.top,
                            mw,
                            mh,
                            sx,
                            sy,
                            sw,
                            sh,
                            UNIT_PIXEL,
                            null(),
                            null(),
                            null_mut(),
                        );
                    }
                    GdipDeleteGraphics(g);
                }
            }
            GdipDisposeImage(img);
        }

        GdiplusShutdown(token);
        GdiFlush();
    }

    surface
}

// ---------------------------------------------------------------------------
// Desktop Icon Enumeration
// ---------------------------------------------------------------------------

fn desktop_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(userprofile) = std::env::var("USERPROFILE") {
        let p = PathBuf::from(userprofile).join("Desktop");
        if p.is_dir() {
            dirs.push(p);
        }
    }
    if let Ok(public_dir) = std::env::var("PUBLIC") {
        let p = PathBuf::from(public_dir).join("Desktop");
        if p.is_dir() {
            dirs.push(p);
        }
    }
    dirs
}

fn expand_env_str(s: &str) -> String {
    let wide = to_wide_null(s);
    let mut buf = vec![0u16; 1024];
    let n = unsafe { ExpandEnvironmentStringsW(wide.as_ptr(), buf.as_mut_ptr(), buf.len() as DWORD) };
    if n > 0 && (n as usize) <= buf.len() {
        wide_buf_to_string(&buf[..(n as usize)])
    } else {
        s.to_string()
    }
}

fn extract_icon_from_file(path: &str, index: i32) -> HICON {
    let expanded = expand_env_str(path);
    if expanded.is_empty() {
        return null_mut();
    }
    let wide = to_wide_null(&expanded);
    let mut large: HICON = null_mut();
    let count = unsafe { ExtractIconExW(wide.as_ptr(), index, &mut large, null_mut(), 1) };
    if count > 0 && !large.is_null() {
        return large;
    }
    if Path::new(&expanded).exists() {
        let mut shfi: SHFILEINFOW = unsafe { zeroed() };
        let res = unsafe {
            SHGetFileInfoW(
                wide.as_ptr(),
                0,
                &mut shfi,
                size_of::<SHFILEINFOW>() as UINT,
                SHGFI_ICON | SHGFI_LARGEICON,
            )
        };
        if res != 0 && !shfi.h_icon.is_null() {
            return shfi.h_icon;
        }
    }
    null_mut()
}

fn extract_url_icon(path: &str) -> HICON {
    let Ok(content) = fs::read_to_string(path) else {
        return null_mut();
    };
    if let Some((icon_file, icon_index)) = parse_url_icon_info(&content) {
        let h = extract_icon_from_file(&icon_file, icon_index);
        if !h.is_null() {
            return h;
        }
    }
    null_mut()
}

unsafe fn extract_lnk_icon(path: &str) -> HICON {
    let mut shell_link: *mut c_void = null_mut();
    let hr = CoCreateInstance(
        &CLSID_SHELL_LINK,
        null_mut(),
        CLSCTX_INPROC_SERVER,
        &IID_ISHELL_LINK_W,
        &mut shell_link,
    );
    if hr < 0 || shell_link.is_null() {
        return null_mut();
    }

    let sl_vtbl = *(shell_link as *mut *const usize);
    let qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32 =
        std::mem::transmute(*sl_vtbl.add(0));
    let sl_release: unsafe extern "system" fn(*mut c_void) -> u32 =
        std::mem::transmute(*sl_vtbl.add(2));
    let sl_get_path: unsafe extern "system" fn(
        *mut c_void,
        *mut u16,
        i32,
        *mut c_void,
        DWORD,
    ) -> i32 = std::mem::transmute(*sl_vtbl.add(3));
    let sl_get_icon_loc: unsafe extern "system" fn(
        *mut c_void,
        *mut u16,
        i32,
        *mut i32,
    ) -> i32 = std::mem::transmute(*sl_vtbl.add(16));

    let mut persist_file: *mut c_void = null_mut();
    let mut result: HICON = null_mut();

    if qi(shell_link, &IID_IPERSIST_FILE, &mut persist_file) >= 0 && !persist_file.is_null() {
        let pf_vtbl = *(persist_file as *mut *const usize);
        let pf_release: unsafe extern "system" fn(*mut c_void) -> u32 =
            std::mem::transmute(*pf_vtbl.add(2));
        let pf_load: unsafe extern "system" fn(*mut c_void, *const u16, DWORD) -> i32 =
            std::mem::transmute(*pf_vtbl.add(5));

        let wide_lnk = to_wide_null(path);
        if pf_load(persist_file, wide_lnk.as_ptr(), STGM_READ) >= 0 {
            let mut icon_buf = vec![0u16; 520];
            let mut icon_idx: i32 = 0;
            if sl_get_icon_loc(
                shell_link,
                icon_buf.as_mut_ptr(),
                icon_buf.len() as i32,
                &mut icon_idx,
            ) >= 0
            {
                let icon_path = wide_buf_to_string(&icon_buf).trim().to_string();
                if !icon_path.is_empty() {
                    result = extract_icon_from_file(&icon_path, icon_idx);
                }
            }
            if result.is_null() {
                let mut target_buf = vec![0u16; 520];
                if sl_get_path(
                    shell_link,
                    target_buf.as_mut_ptr(),
                    target_buf.len() as i32,
                    null_mut(),
                    SLGP_RAWPATH,
                ) >= 0
                {
                    let target_path = wide_buf_to_string(&target_buf).trim().to_string();
                    if !target_path.is_empty() {
                        result = extract_icon_from_file(&target_path, 0);
                    }
                }
            }
        }
        pf_release(persist_file);
    }

    sl_release(shell_link);
    result
}

fn extract_shell_icon(path: &str) -> HICON {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".url") {
        let h = extract_url_icon(path);
        if !h.is_null() {
            return h;
        }
    } else if lower.ends_with(".lnk") {
        let h = unsafe { extract_lnk_icon(path) };
        if !h.is_null() {
            return h;
        }
    }

    let wide = to_wide_null(path);
    let mut shfi: SHFILEINFOW = unsafe { zeroed() };
    let res = unsafe {
        SHGetFileInfoW(
            wide.as_ptr(),
            0,
            &mut shfi,
            size_of::<SHFILEINFOW>() as UINT,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if res != 0 {
        shfi.h_icon
    } else {
        null_mut()
    }
}

fn load_desktop_items(work: &RECT) -> Vec<DesktopItem> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();

    for dir in desktop_dirs() {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let file_name = entry.file_name().to_string_lossy().into_owned();
            if is_skipped_desktop_file(&file_name) {
                continue;
            }
            let path = entry.path();
            let full_path = path.to_string_lossy().into_owned();
            if !seen.insert(full_path.to_lowercase()) {
                continue;
            }
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let display_name = strip_desktop_ext(&file_name);
            let display_utf16: Vec<u16> = display_name.encode_utf16().collect();
            let h_icon = extract_shell_icon(&full_path);

            items.push(DesktopItem {
                full_path,
                display_name,
                display_utf16,
                is_dir,
                h_icon,
                tile_rect: RECT::default(),
            });
        }
    }

    sort_items(&mut items);
    for (i, item) in items.iter_mut().enumerate() {
        item.tile_rect = compute_tile_rect_in_work(i, work);
    }
    items
}

fn destroy_item_icons(items: &mut [DesktopItem]) {
    unsafe {
        for item in items.iter_mut() {
            if !item.h_icon.is_null() {
                DestroyIcon(item.h_icon);
                item.h_icon = null_mut();
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Application State
// ---------------------------------------------------------------------------

#[inline]
fn pack_argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

#[inline]
fn marquee_colors_argb() -> (u32, u32) {
    (
        pack_argb(MARQUEE_FILL_A, MARQUEE_R, MARQUEE_G, MARQUEE_B),
        pack_argb(MARQUEE_BORDER_A, MARQUEE_R, MARQUEE_G, MARQUEE_B),
    )
}

fn should_draw_marquee(mr: &RECT) -> bool {
    (mr.right - mr.left).abs() > 2 || (mr.bottom - mr.top).abs() > 2
}

struct AppState {
    hwnd: HWND,
    origin_x: i32,
    origin_y: i32,
    screen_w: i32,
    screen_h: i32,
    wallpaper: DibSurface,
    backbuf: Option<DibSurface>,
    backbuf_dirty: bool,
    d2d: Option<gpu_d2d::D2dRenderer>,
    gpu_scene_uploaded: bool,
    font: HFONT,
    items: Vec<DesktopItem>,
    selected: HashSet<usize>,
    marquee_active: bool,
    marquee_start: (i32, i32),
    marquee_cur: (i32, i32),
    marquee_base_selection: HashSet<usize>,
}

thread_local! {
    static APP_STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn with_state_mut<R>(f: impl FnOnce(&mut AppState) -> R) -> Option<R> {
    APP_STATE.with(|cell| cell.borrow_mut().as_mut().map(f))
}

fn is_ctrl_down() -> bool {
    unsafe { (GetKeyState(VK_CONTROL) as u16) & 0x8000 != 0 }
}

fn relayout_items(state: &mut AppState) {
    let work = get_work_rect(state.origin_x, state.origin_y);
    for (i, item) in state.items.iter_mut().enumerate() {
        item.tile_rect = compute_tile_rect_in_work(i, &work);
    }
}

fn refresh_all(state: &mut AppState) {
    let work = get_work_rect(state.origin_x, state.origin_y);
    state.wallpaper =
        load_wallpaper_surface(state.origin_x, state.origin_y, state.screen_w, state.screen_h);
    let needs_backbuf = !matches!(
        state.backbuf.as_ref(),
        Some(b) if b.w == state.screen_w && b.h == state.screen_h
    );
    if needs_backbuf {
        state.backbuf = DibSurface::new(state.screen_w, state.screen_h);
    }
    destroy_item_icons(&mut state.items);
    state.items = load_desktop_items(&work);
    state.selected.clear();
    state.marquee_active = false;
    state.marquee_base_selection.clear();
    state.backbuf_dirty = true;
    state.gpu_scene_uploaded = false;
    if gpu_enabled() && state.d2d.is_none() {
        state.d2d = gpu_d2d::D2dRenderer::new(state.hwnd, state.screen_w as u32, state.screen_h as u32);
    }
    unsafe {
        InvalidateRect(state.hwnd, null(), 0);
    }
}

fn gpu_enabled() -> bool {
    std::env::args().any(|a| a == "--gpu")
}

fn refresh_icons_only(state: &mut AppState) {
    let work = get_work_rect(state.origin_x, state.origin_y);
    destroy_item_icons(&mut state.items);
    state.items = load_desktop_items(&work);
    state.selected.clear();
    state.backbuf_dirty = true;
    state.gpu_scene_uploaded = false;
    unsafe {
        InvalidateRect(state.hwnd, null(), 0);
    }
}

fn refresh_wallpaper_only(state: &mut AppState) {
    state.wallpaper =
        load_wallpaper_surface(state.origin_x, state.origin_y, state.screen_w, state.screen_h);
    let needs_backbuf = !matches!(
        state.backbuf.as_ref(),
        Some(b) if b.w == state.screen_w && b.h == state.screen_h
    );
    if needs_backbuf {
        state.backbuf = DibSurface::new(state.screen_w, state.screen_h);
    }
    state.backbuf_dirty = true;
    state.gpu_scene_uploaded = false;
    unsafe {
        InvalidateRect(state.hwnd, null(), 0);
    }
}

fn open_item(hwnd: HWND, path: &str) {
    let op = to_wide_null("open");
    let wide_path = to_wide_null(path);
    unsafe {
        ShellExecuteW(hwnd, op.as_ptr(), wide_path.as_ptr(), null(), null(), SW_SHOWNORMAL);
    }
}

fn delete_selected_to_recycle_bin(state: &mut AppState) {
    if state.selected.is_empty() {
        return;
    }
    let mut indices: Vec<usize> = state.selected.iter().copied().collect();
    indices.sort_unstable();
    let paths: Vec<String> = indices
        .into_iter()
        .filter_map(|i| state.items.get(i).map(|it| it.full_path.clone()))
        .collect();
    if paths.is_empty() {
        return;
    }

    let pfrom = build_double_null_pfrom(&paths);
    let mut op = SHFILEOPSTRUCTW {
        hwnd: state.hwnd,
        w_func: FO_DELETE,
        p_from: pfrom.as_ptr(),
        p_to: null(),
        f_flags: FOF_ALLOWUNDO,
        f_any_operations_aborted: 0,
        h_name_mappings: null_mut(),
        lpsz_progress_title: null(),
    };
    let res = unsafe { SHFileOperationW(&mut op) };
    if res == 0 && op.f_any_operations_aborted == 0 {
        refresh_icons_only(state);
    }
}

fn hit_test_item(items: &[DesktopItem], x: i32, y: i32) -> Option<usize> {
    items.iter().position(|it| point_in_rect(x, y, &it.tile_rect))
}

fn paint_scene(state: &mut AppState, target_hdc: HDC, rc_paint: &RECT) {
    let w = state.screen_w;
    let h = state.screen_h;

    let Some((bx, by, bw, bh)) = clamp_paint_rect(rc_paint, w, h) else {
        return;
    };

    // Reuse the single cached backbuffer; rebuild only on resize/missing surface.
    let needs_realloc = !matches!(state.backbuf.as_ref(), Some(b) if b.w == w && b.h == h);
    if needs_realloc {
        state.backbuf = DibSurface::new(w, h);
        state.backbuf_dirty = true;
        state.gpu_scene_uploaded = false;
    }

    let Some(ref mut buf) = state.backbuf else {
        return;
    };

    if state.backbuf_dirty {
        // 1. Copy cached wallpaper pixels into the persistent backbuffer
        buf.pixels_mut().copy_from_slice(state.wallpaper.pixels());

        // 2. Blend subtle translucent dark pill behind selected items
        let pixels = buf.pixels_mut();
        for &idx in &state.selected {
            if let Some(item) = state.items.get(idx) {
                let pill = RECT {
                    left: item.tile_rect.left + 4,
                    top: item.tile_rect.top + 3,
                    right: item.tile_rect.right - 4,
                    bottom: item.tile_rect.bottom - 3,
                };
                blend_pill_rect(
                    pixels,
                    w,
                    h,
                    &pill,
                    6,
                    (PILL_FILL_R, PILL_FILL_G, PILL_FILL_B, PILL_FILL_A),
                    (MARQUEE_R, MARQUEE_G, MARQUEE_B, PILL_BORDER_A),
                );
            }
        }

        // 3. Draw icons & crisp ClearType Segoe UI labels with 1px offset shadow
        unsafe {
            GdiFlush();
            SetBkMode(buf.hdc, TRANSPARENT);
            let old_font = SelectObject(buf.hdc, state.font);
            let dt_flags = DT_TOP | DT_CENTER | DT_WORDBREAK | DT_NOPREFIX | DT_END_ELLIPSIS;

            for item in &state.items {
                let r = &item.tile_rect;
                if !item.h_icon.is_null() {
                    let ix = r.left + (TILE_W - ICON_SIZE) / 2;
                    let iy = r.top + 10;
                    DrawIconEx(
                        buf.hdc,
                        ix,
                        iy,
                        item.h_icon,
                        ICON_SIZE,
                        ICON_SIZE,
                        0,
                        null_mut(),
                        DI_NORMAL,
                    );
                }

                if !item.display_utf16.is_empty() {
                    let mut shadow_rect = RECT {
                        left: r.left + 5,
                        top: r.top + 57,
                        right: r.right - 3,
                        bottom: r.bottom - 3,
                    };
                    SetTextColor(buf.hdc, SHADOW_COLOR);
                    DrawTextW(
                        buf.hdc,
                        item.display_utf16.as_ptr(),
                        item.display_utf16.len() as i32,
                        &mut shadow_rect,
                        dt_flags,
                    );

                    let mut text_rect = RECT {
                        left: r.left + 4,
                        top: r.top + 56,
                        right: r.right - 4,
                        bottom: r.bottom - 4,
                    };
                    SetTextColor(buf.hdc, LABEL_COLOR);
                    DrawTextW(
                        buf.hdc,
                        item.display_utf16.as_ptr(),
                        item.display_utf16.len() as i32,
                        &mut text_rect,
                        dt_flags,
                    );
                }
            }

            SelectObject(buf.hdc, old_font);
            GdiFlush();
        }

        state.backbuf_dirty = false;
        state.gpu_scene_uploaded = false;
    }

    // 4. Primary path: hardware Direct2D presentation (wallpaper+icons bitmap + GPU marquee)
    let marquee_rect = if state.marquee_active {
        let mr = normalize_rect(
            state.marquee_start.0,
            state.marquee_start.1,
            state.marquee_cur.0,
            state.marquee_cur.1,
        );
        if should_draw_marquee(&mr) {
            Some(mr)
        } else {
            None
        }
    } else {
        None
    };

    let mut presented_gpu = false;
    if let Some(ref mut d2d) = state.d2d {
        if !state.gpu_scene_uploaded {
            let bgra_len = (w as usize) * (h as usize) * 4;
            let bgra = unsafe { std::slice::from_raw_parts(buf.bits as *const u8, bgra_len) };
            if d2d.upload_wallpaper_bgra(w as u32, h as u32, bgra) {
                state.gpu_scene_uploaded = true;
            }
        }
        if state.gpu_scene_uploaded {
            d2d.begin_draw();
            d2d.draw_wallpaper(w as f32, h as f32);
            if let Some(mr) = marquee_rect {
                let (fill_argb, border_argb) = marquee_colors_argb();
                let x = mr.left as f32;
                let y = mr.top as f32;
                let rw = (mr.right - mr.left) as f32;
                let rh = (mr.bottom - mr.top) as f32;
                d2d.fill_rounded_rect(x, y, rw, rh, 2.0, fill_argb);
                d2d.stroke_rounded_rect(x, y, rw, rh, 2.0, 1.5, border_argb);
            }
            if d2d.end_draw() {
                presented_gpu = true;
            } else {
                // D2DERR_RECREATE_TARGET or device failure: gracefully fall back to GDI.
                state.d2d = None;
                state.gpu_scene_uploaded = false;
            }
        }
    }

    if presented_gpu {
        return;
    }

    // 5. Graceful GDI fallback: blend marquee (if active) and blit dirty rect
    if let Some(mr) = marquee_rect {
        blend_rect_border(
            buf.pixels_mut(),
            w,
            h,
            &mr,
            (MARQUEE_R, MARQUEE_G, MARQUEE_B, MARQUEE_FILL_A),
            (MARQUEE_R, MARQUEE_G, MARQUEE_B, MARQUEE_BORDER_A),
        );
        // Ensure the next rebuild starts from a clean scene without baked-in marquee.
        state.backbuf_dirty = true;
        state.gpu_scene_uploaded = false;
    }
    unsafe {
        BitBlt(target_hdc, bx, by, bw, bh, buf.hdc, bx, by, SRCCOPY);
    }
}

fn low_word_i32(lp: LPARAM) -> i32 {
    (lp as i16) as i32
}

fn high_word_i32(lp: LPARAM) -> i32 {
    ((lp >> 16) as i16) as i32
}

// ---------------------------------------------------------------------------
// Window Procedure
// ---------------------------------------------------------------------------

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    match msg {
        WM_WINDOWPOSCHANGING => {
            if l_param != 0 {
                let wp = l_param as *mut WINDOWPOS;
                (*wp).hwnd_insert_after = HWND_BOTTOM;
                (*wp).flags |= SWP_NOACTIVATE;
            }
            0
        }
        WM_MOUSEACTIVATE => MA_ACTIVATE,
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            with_state_mut(|state| paint_scene(state, hdc, &ps.rc_paint));
            EndPaint(hwnd, &ps);
            0
        }
        WM_LBUTTONDOWN => {
            let x = low_word_i32(l_param);
            let y = high_word_i32(l_param);
            let ctrl = is_ctrl_down();

            // Allow keyboard focus (F5/Delete) while keeping HWND_BOTTOM via WM_WINDOWPOSCHANGING
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);

            with_state_mut(|state| {
                if let Some(idx) = hit_test_item(&state.items, x, y) {
                    if ctrl {
                        if !state.selected.insert(idx) {
                            state.selected.remove(&idx);
                        }
                    } else {
                        state.selected.clear();
                        state.selected.insert(idx);
                    }
                    state.marquee_active = false;
                } else {
                    if ctrl {
                        state.marquee_base_selection = state.selected.clone();
                    } else {
                        state.marquee_base_selection.clear();
                        state.selected.clear();
                    }
                    state.marquee_active = true;
                    state.marquee_start = (x, y);
                    state.marquee_cur = (x, y);
                    SetCapture(hwnd);
                }
                state.backbuf_dirty = true;
                InvalidateRect(hwnd, null(), 0);
            });
            0
        }
        WM_MOUSEMOVE => {
            with_state_mut(|state| {
                if state.marquee_active {
                    let x = low_word_i32(l_param);
                    let y = high_word_i32(l_param);
                    state.marquee_cur = (x, y);
                    let mr = normalize_rect(
                        state.marquee_start.0,
                        state.marquee_start.1,
                        state.marquee_cur.0,
                        state.marquee_cur.1,
                    );
                    let mut new_selected = state.marquee_base_selection.clone();
                    for (i, item) in state.items.iter().enumerate() {
                        if rects_intersect(&mr, &item.tile_rect) {
                            new_selected.insert(i);
                        }
                    }
                    if new_selected != state.selected {
                        state.selected = new_selected;
                        state.backbuf_dirty = true;
                        state.gpu_scene_uploaded = false;
                    }
                    InvalidateRect(hwnd, null(), 0);
                }
            });
            0
        }
        WM_LBUTTONUP => {
            with_state_mut(|state| {
                if state.marquee_active {
                    state.marquee_active = false;
                    state.marquee_base_selection.clear();
                    ReleaseCapture();
                    InvalidateRect(hwnd, null(), 0);
                }
            });
            0
        }
        WM_LBUTTONDBLCLK => {
            let x = low_word_i32(l_param);
            let y = high_word_i32(l_param);
            let target_path = APP_STATE
                .with(|cell| {
                    cell.borrow().as_ref().and_then(|state| {
                        hit_test_item(&state.items, x, y)
                            .map(|idx| state.items[idx].full_path.clone())
                    })
                });
            if let Some(path) = target_path {
                open_item(hwnd, &path);
            }
            0
        }
        WM_KEYDOWN => {
            with_state_mut(|state| match w_param {
                VK_F5 => refresh_all(state),
                VK_DELETE => delete_selected_to_recycle_bin(state),
                VK_ESCAPE => {
                    if state.marquee_active {
                        state.marquee_active = false;
                        ReleaseCapture();
                    }
                    state.selected.clear();
                    state.backbuf_dirty = true;
                    InvalidateRect(hwnd, null(), 0);
                }
                _ => {}
            });
            0
        }
        WM_SETTINGCHANGE => {
            with_state_mut(|state| {
                refresh_wallpaper_only(state);
                relayout_items(state);
                state.backbuf_dirty = true;
                InvalidateRect(hwnd, null(), 0);
            });
            0
        }
        WM_DISPLAYCHANGE => {
            with_state_mut(|state| {
                let (vx, vy, w, h) = get_virtual_screen_bounds();
                state.origin_x = vx;
                state.origin_y = vy;
                state.screen_w = w;
                state.screen_h = h;
                SetWindowPos(hwnd, HWND_BOTTOM, vx, vy, w, h, SWP_NOACTIVATE);
                state.wallpaper = load_wallpaper_surface(vx, vy, w, h);
                state.backbuf = DibSurface::new(w, h);
                state.backbuf_dirty = true;
                state.gpu_scene_uploaded = false;
                if let Some(ref mut d2d) = state.d2d {
                    if !d2d.resize(w as u32, h as u32) {
                        state.d2d = None;
                    }
                } else if gpu_enabled() {
                    state.d2d = gpu_d2d::D2dRenderer::new(hwnd, w as u32, h as u32);
                }
                relayout_items(state);
                InvalidateRect(hwnd, null(), 0);
            });
            0
        }
        WM_DESTROY => {
            let taken = APP_STATE.with(|cell| cell.borrow_mut().take());
            if let Some(mut state) = taken {
                destroy_item_icons(&mut state.items);
                if !state.font.is_null() {
                    DeleteObject(state.font);
                }
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w_param, l_param),
    }
}

fn create_ui_font() -> HFONT {
    let face = to_wide_null("Segoe UI");
    unsafe {
        CreateFontW(
            -12,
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
            face.as_ptr(),
        )
    }
}

fn main() {
    unsafe {
        SetProcessDPIAware();
        CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED);

        let h_instance = GetModuleHandleW(null());
        let class_name = to_wide_null("FerrisDesktopRust");
        let title = to_wide_null("Ferris Desktop");

        let wc = WNDCLASSEXW {
            cb_size: size_of::<WNDCLASSEXW>() as UINT,
            style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW,
            lpfn_wnd_proc: Some(wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance,
            h_icon: null_mut(),
            h_cursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbr_background: null_mut(),
            lpsz_menu_name: null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: null_mut(),
        };

        if RegisterClassExW(&wc) == 0 {
            return;
        }

        let (origin_x, origin_y, screen_w, screen_h) = get_virtual_screen_bounds();

        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            origin_x,
            origin_y,
            screen_w,
            screen_h,
            null_mut(),
            null_mut(),
            h_instance,
            null_mut(),
        );
        if hwnd.is_null() {
            return;
        }

        let wallpaper = load_wallpaper_surface(origin_x, origin_y, screen_w, screen_h);
        let backbuf = DibSurface::new(screen_w, screen_h);
        let d2d = if gpu_enabled() {
            gpu_d2d::D2dRenderer::new(hwnd, screen_w as u32, screen_h as u32)
        } else {
            None
        };
        let work = get_work_rect(origin_x, origin_y);
        let items = load_desktop_items(&work);
        let font = create_ui_font();

        APP_STATE.with(|cell| {
            *cell.borrow_mut() = Some(AppState {
                hwnd,
                origin_x,
                origin_y,
                screen_w,
                screen_h,
                wallpaper,
                backbuf,
                backbuf_dirty: true,
                d2d,
                gpu_scene_uploaded: false,
                font,
                items,
                selected: HashSet::new(),
                marquee_active: false,
                marquee_start: (0, 0),
                marquee_cur: (0, 0),
                marquee_base_selection: HashSet::new(),
            });
        });

        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetWindowPos(
            hwnd,
            HWND_BOTTOM,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        UpdateWindow(hwnd);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&mut msg);
        }
        CoUninitialize();
    }
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_desktop_ext() {
        assert_eq!(strip_desktop_ext("Code.lnk"), "Code");
        assert_eq!(strip_desktop_ext("Site.url"), "Site");
        assert_eq!(strip_desktop_ext("UPPER.LNK"), "UPPER");
        assert_eq!(strip_desktop_ext("Mixed.UrL"), "Mixed");
        assert_eq!(strip_desktop_ext("notes.txt"), "notes.txt");
        assert_eq!(strip_desktop_ext("README"), "README");
        assert_eq!(strip_desktop_ext(".lnk"), ".lnk");
    }

    #[test]
    fn test_is_skipped_desktop_file() {
        assert!(is_skipped_desktop_file("desktop.ini"));
        assert!(is_skipped_desktop_file("DESKTOP.INI"));
        assert!(is_skipped_desktop_file("Desktop.Ini"));
        assert!(!is_skipped_desktop_file("desktop.txt"));
        assert!(!is_skipped_desktop_file("my_desktop.ini"));
    }

    #[test]
    fn test_compute_cover_crop_rect_exact_match() {
        assert_eq!(compute_cover_crop_rect(1920, 1080, 1920, 1080), (0, 0, 1920, 1080));
    }

    #[test]
    fn test_compute_cover_crop_rect_wide_source() {
        // 2560x1080 (ultrawide) onto 1920x1080 (16:9) -> crop width to 1920 centered
        assert_eq!(compute_cover_crop_rect(2560, 1080, 1920, 1080), (320, 0, 1920, 1080));
    }

    #[test]
    fn test_compute_cover_crop_rect_tall_source() {
        // 1080x1920 onto 1080x1080 -> crop height to 1080 centered
        assert_eq!(compute_cover_crop_rect(1080, 1920, 1080, 1080), (0, 420, 1080, 1080));
    }

    #[test]
    fn test_compute_cover_crop_rect_zero_guard() {
        assert_eq!(compute_cover_crop_rect(0, 1080, 1920, 1080), (0, 0, 1, 1080));
    }

    #[test]
    fn test_compute_tile_rect_column_major() {
        // screen_h = 1080 -> avail = 1056 -> rows_per_col = 11
        let r0 = compute_tile_rect(0, 1080);
        assert_eq!(
            r0,
            RECT {
                left: 12,
                top: 12,
                right: 120,
                bottom: 108
            }
        );

        let r1 = compute_tile_rect(1, 1080);
        assert_eq!(r1.left, 12);
        assert_eq!(r1.top, 108);

        let r11 = compute_tile_rect(11, 1080);
        assert_eq!(r11.left, 12 + TILE_W);
        assert_eq!(r11.top, 12);
    }

    #[test]
    fn test_normalize_rect_all_quadrants() {
        let expected = RECT {
            left: 10,
            top: 20,
            right: 50,
            bottom: 80,
        };
        assert_eq!(normalize_rect(10, 20, 50, 80), expected);
        assert_eq!(normalize_rect(50, 80, 10, 20), expected);
        assert_eq!(normalize_rect(10, 80, 50, 20), expected);
        assert_eq!(normalize_rect(50, 20, 10, 80), expected);
    }

    #[test]
    fn test_rects_intersect() {
        let a = RECT {
            left: 0,
            top: 0,
            right: 100,
            bottom: 100,
        };
        let b = RECT {
            left: 50,
            top: 50,
            right: 150,
            bottom: 150,
        };
        let c = RECT {
            left: 100,
            top: 0,
            right: 200,
            bottom: 100,
        };
        assert!(rects_intersect(&a, &b));
        assert!(!rects_intersect(&a, &c));
    }

    #[test]
    fn test_point_in_rect() {
        let r = RECT {
            left: 10,
            top: 20,
            right: 30,
            bottom: 40,
        };
        assert!(point_in_rect(10, 20, &r));
        assert!(point_in_rect(29, 39, &r));
        assert!(!point_in_rect(30, 20, &r));
        assert!(!point_in_rect(9, 20, &r));
    }

    #[test]
    fn test_build_double_null_pfrom() {
        let paths = vec!["C:\\a".to_string(), "C:\\b".to_string()];
        let buf = build_double_null_pfrom(&paths);
        let expected: Vec<u16> = "C:\\a\0C:\\b\0\0".encode_utf16().collect();
        assert_eq!(buf, expected);

        let empty = build_double_null_pfrom(&[]);
        assert_eq!(empty, vec![0, 0]);
    }

    #[test]
    fn test_sort_items_dirs_first_case_insensitive() {
        let make = |name: &str, is_dir: bool| DesktopItem {
            full_path: name.to_string(),
            display_name: name.to_string(),
            display_utf16: Vec::new(),
            is_dir,
            h_icon: null_mut(),
            tile_rect: RECT::default(),
        };
        let mut items = vec![
            make("zebra.txt", false),
            make("beta", true),
            make("Alpha.txt", false),
            make("AlphaDir", true),
        ];
        sort_items(&mut items);
        let names: Vec<&str> = items.iter().map(|i| i.display_name.as_str()).collect();
        assert_eq!(names, vec!["AlphaDir", "beta", "Alpha.txt", "zebra.txt"]);
    }

    #[test]
    fn test_to_wide_null_and_back() {
        let w = to_wide_null("ferris-desktop");
        assert_eq!(w.last(), Some(&0));
        assert_eq!(wide_buf_to_string(&w), "ferris-desktop");
    }

    #[test]
    fn test_compute_work_rect_reserves_taskbar_when_full_height() {
        let full = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let work = compute_work_rect(1920, 1080, Some(full));
        assert_eq!(work.bottom, 1080 - FALLBACK_TASKBAR_RESERVE);

        let shrunk = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1032,
        };
        let work2 = compute_work_rect(1920, 1080, Some(shrunk));
        assert_eq!(work2.bottom, 1032);
    }

    #[test]
    fn test_parse_url_icon_info() {
        let sample = "[InternetShortcut]\r\nURL=steam://rungameid/123\r\nIconIndex=2\r\nIconFile=C:\\Games\\icon.ico\r\n";
        assert_eq!(
            parse_url_icon_info(sample),
            Some(("C:\\Games\\icon.ico".to_string(), 2))
        );
        let no_icon = "[InternetShortcut]\r\nURL=https://example.com\r\n";
        assert_eq!(parse_url_icon_info(no_icon), None);
    }

    #[test]
    fn test_clamp_paint_rect() {
        let full = RECT {
            left: -10,
            top: -5,
            right: 2000,
            bottom: 1200,
        };
        assert_eq!(clamp_paint_rect(&full, 1920, 1080), Some((0, 0, 1920, 1080)));

        let sub = RECT {
            left: 100,
            top: 200,
            right: 350,
            bottom: 450,
        };
        assert_eq!(clamp_paint_rect(&sub, 1920, 1080), Some((100, 200, 250, 250)));

        let empty = RECT {
            left: 500,
            top: 100,
            right: 500,
            bottom: 200,
        };
        assert_eq!(clamp_paint_rect(&empty, 1920, 1080), None);

        let outside = RECT {
            left: 2000,
            top: 100,
            right: 2100,
            bottom: 200,
        };
        assert_eq!(clamp_paint_rect(&outside, 1920, 1080), None);
    }

    #[test]
    fn test_marquee_colors_and_threshold() {
        let (fill, border) = marquee_colors_argb();
        assert_eq!(fill, 0x38_E0_5A_2B);
        assert_eq!(border, 0xD8_E0_5A_2B);

        assert!(!should_draw_marquee(&RECT {
            left: 10,
            top: 10,
            right: 12,
            bottom: 12,
        }));
        assert!(should_draw_marquee(&RECT {
            left: 10,
            top: 10,
            right: 13,
            bottom: 10,
        }));
    }

    #[test]
    fn test_translate_and_monitor_client_rects() {
        // Two 1920x1080 monitors side-by-side with secondary on the right
        let raw = vec![
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            RECT {
                left: 1920,
                top: 0,
                right: 3840,
                bottom: 1080,
            },
        ];
        assert_eq!(monitor_client_rects(0, 0, 3840, 1080, &raw), raw);

        // Secondary on the left (negative virtual origin)
        let raw_neg = vec![
            RECT {
                left: -1920,
                top: 0,
                right: 0,
                bottom: 1080,
            },
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
        ];
        let mapped = monitor_client_rects(-1920, 0, 3840, 1080, &raw_neg);
        assert_eq!(mapped, raw);

        // Empty list falls back to full virtual screen rect
        let fallback = monitor_client_rects(0, 0, 3840, 1080, &[]);
        assert_eq!(
            fallback,
            vec![RECT {
                left: 0,
                top: 0,
                right: 3840,
                bottom: 1080,
            }]
        );
    }
}
