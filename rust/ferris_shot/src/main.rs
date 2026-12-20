#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::c_void;
use std::fs;
use std::mem;
use std::path::{Path, PathBuf};
use std::ptr;

const MIN_SELECTION_PX: i32 = 2;
const DIM_FACTOR_256: u32 = 120; // ~47% brightness -> subtle ~53% dark dim outside selection

// #E05A2B as Win32 COLORREF (0x00BBGGRR)
const COLOR_ACCENT: u32 = 0x002B_5AE0;
const COLOR_BADGE_BG: u32 = 0x0019_1919;
const COLOR_BADGE_TEXT: u32 = 0x00F5_F5F5;

// Win32 constants
const WS_POPUP: u32 = 0x8000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;

const SM_XVIRTUALSCREEN: i32 = 76;
const SM_YVIRTUALSCREEN: i32 = 77;
const SM_CXVIRTUALSCREEN: i32 = 78;
const SM_CYVIRTUALSCREEN: i32 = 79;

const WM_DESTROY: u32 = 0x0002;
const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_KEYDOWN: u32 = 0x0100;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONDOWN: u32 = 0x0204;

const VK_ESCAPE: usize = 0x1B;
const IDC_CROSS: usize = 32515;

const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const HWND_TOPMOST: isize = -1;
const SWP_SHOWWINDOW: u32 = 0x0040;

const SRCCOPY: u32 = 0x00CC_0020;
const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;

const CF_BITMAP: u32 = 2;
const TRANSPARENT: i32 = 1;
const FW_SEMIBOLD: i32 = 600;
const DEFAULT_CHARSET: u32 = 1;
const CLEARTYPE_QUALITY: u32 = 5;
const DT_SINGLELINE: u32 = 0x0020;
const DT_CENTER: u32 = 0x0001;
const DT_VCENTER: u32 = 0x0004;
const DT_NOPREFIX: u32 = 0x0800;

const GWLP_USERDATA: i32 = -21;
const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;

type HWND = isize;
type HDC = isize;
type HBITMAP = isize;
type HGDIOBJ = isize;
type HFONT = isize;
type HBRUSH = isize;
type HCURSOR = isize;
type HICON = isize;
type HINSTANCE = isize;
type HMENU = isize;
type HMODULE = isize;
type HANDLE = isize;
type BOOL = i32;
type UINT = u32;
type DWORD = u32;
type WORD = u16;
type LONG = i32;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;

type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

#[repr(C)]
struct POINT {
    x: LONG,
    y: LONG,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RECT {
    left: LONG,
    top: LONG,
    right: LONG,
    bottom: LONG,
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
struct BITMAPINFOHEADER {
    biSize: DWORD,
    biWidth: LONG,
    biHeight: LONG,
    biPlanes: WORD,
    biBitCount: WORD,
    biCompression: DWORD,
    biSizeImage: DWORD,
    biXPelsPerMeter: LONG,
    biYPelsPerMeter: LONG,
    biClrUsed: DWORD,
    biClrImportant: DWORD,
}

#[repr(C)]
struct RGBQUAD {
    rgbBlue: u8,
    rgbGreen: u8,
    rgbRed: u8,
    rgbReserved: u8,
}

#[repr(C)]
struct BITMAPINFO {
    bmiHeader: BITMAPINFOHEADER,
    bmiColors: [RGBQUAD; 1],
}

#[repr(C)]
struct SYSTEMTIME {
    wYear: WORD,
    wMonth: WORD,
    wDayOfWeek: WORD,
    wDay: WORD,
    wHour: WORD,
    wMinute: WORD,
    wSecond: WORD,
    wMilliseconds: WORD,
}

#[repr(C)]
struct SIZE {
    cx: LONG,
    cy: LONG,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GUID {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: *const c_void,
    suppress_background_thread: BOOL,
    suppress_external_codecs: BOOL,
}

// PNG encoder CLSID: {557CF406-1A04-11D3-9A73-0000F81EF32E}
const CLSID_PNG: GUID = GUID {
    data1: 0x557C_F406,
    data2: 0x1A04,
    data3: 0x11D3,
    data4: [0x9A, 0x73, 0x00, 0x00, 0xF8, 0x1E, 0xF3, 0x2E],
};

// GDI+ PixelFormat32bppRGB: ignores unused alpha byte from screen BitBlt
const PIXEL_FORMAT_32BPP_RGB: i32 = 0x0002_2009;

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: *const u16) -> HMODULE;
    fn GetProcAddress(hModule: HMODULE, lpProcName: *const u8) -> *const c_void;
    fn GetLocalTime(lpSystemTime: *mut SYSTEMTIME);
    fn Sleep(dwMilliseconds: DWORD);
}

#[link(name = "user32")]
extern "system" {
    fn GetSystemMetrics(nIndex: i32) -> i32;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16;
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
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    fn SetWindowPos(
        hWnd: HWND,
        hWndInsertAfter: HWND,
        X: i32,
        Y: i32,
        cx: i32,
        cy: i32,
        uFlags: UINT,
    ) -> BOOL;
    fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    fn SetFocus(hWnd: HWND) -> HWND;
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn PostQuitMessage(nExitCode: i32);
    fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn GetDC(hWnd: HWND) -> HDC;
    fn ReleaseDC(hWnd: HWND, hDC: HDC) -> i32;
    fn SetCapture(hWnd: HWND) -> HWND;
    fn ReleaseCapture() -> BOOL;
    fn SetWindowLongPtrW(hWnd: HWND, nIndex: i32, dwNewLong: isize) -> isize;
    fn GetWindowLongPtrW(hWnd: HWND, nIndex: i32) -> isize;
    fn FillRect(hDC: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn DrawTextW(hDC: HDC, lpchText: *const u16, cchText: i32, lprc: *mut RECT, format: UINT) -> i32;
    fn OpenClipboard(hWndNewOwner: HWND) -> BOOL;
    fn EmptyClipboard() -> BOOL;
    fn SetClipboardData(uFormat: UINT, hMem: HANDLE) -> HANDLE;
    fn CloseClipboard() -> BOOL;
    fn SetProcessDPIAware() -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    fn CreateDIBSection(
        hdc: HDC,
        pbmi: *const BITMAPINFO,
        usage: UINT,
        ppvBits: *mut *mut c_void,
        hSection: HANDLE,
        offset: DWORD,
    ) -> HBITMAP;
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
    fn CreateSolidBrush(color: DWORD) -> HBRUSH;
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
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: DWORD) -> DWORD;
    fn GetTextExtentPoint32W(hdc: HDC, lpString: *const u16, c: i32, psizl: *mut SIZE) -> BOOL;
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(
        token: *mut usize,
        input: *const GdiplusStartupInput,
        output: *mut c_void,
    ) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipCreateBitmapFromScan0(
        width: i32,
        height: i32,
        stride: i32,
        format: i32,
        scan0: *mut u8,
        bitmap: *mut *mut c_void,
    ) -> i32;
    fn GdipSaveImageToFile(
        image: *mut c_void,
        filename: *const u16,
        clsid_encoder: *const GUID,
        encoder_params: *const c_void,
    ) -> i32;
    fn GdipDisposeImage(image: *mut c_void) -> i32;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SelectionRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl SelectionRect {
    fn is_valid(&self) -> bool {
        self.w >= MIN_SELECTION_PX && self.h >= MIN_SELECTION_PX
    }
}

fn clamp_i32(v: i32, min_v: i32, max_v: i32) -> i32 {
    if v < min_v {
        min_v
    } else if v > max_v {
        max_v
    } else {
        v
    }
}

fn compute_rect(ax: i32, ay: i32, bx: i32, by: i32, max_w: i32, max_h: i32) -> SelectionRect {
    let x1 = clamp_i32(ax, 0, max_w);
    let y1 = clamp_i32(ay, 0, max_h);
    let x2 = clamp_i32(bx, 0, max_w);
    let y2 = clamp_i32(by, 0, max_h);
    let left = x1.min(x2);
    let top = y1.min(y2);
    let right = x1.max(x2);
    let bottom = y1.max(y2);
    SelectionRect {
        x: left,
        y: top,
        w: right - left,
        h: bottom - top,
    }
}

fn dim_pixel_bgra(px: u32, factor_256: u32) -> u32 {
    let b = ((px & 0xFF) * factor_256) >> 8;
    let g = (((px >> 8) & 0xFF) * factor_256) >> 8;
    let r = (((px >> 16) & 0xFF) * factor_256) >> 8;
    let a = px & 0xFF00_0000;
    a | (r << 16) | (g << 8) | b
}

fn format_badge_text(w: i32, h: i32) -> String {
    format!("{} \u{00D7} {}", w, h)
}

fn badge_position(
    sel: SelectionRect,
    badge_w: i32,
    badge_h: i32,
    screen_w: i32,
    screen_h: i32,
) -> (i32, i32) {
    let gap = 6;
    let mut x = sel.x;
    if x + badge_w > screen_w - 4 {
        x = (screen_w - badge_w - 4).max(4);
    }
    if x < 4 {
        x = 4;
    }

    let y = if sel.y - badge_h - gap >= 4 {
        sel.y - badge_h - gap
    } else if sel.y + sel.h + gap + badge_h <= screen_h - 4 {
        sel.y + sel.h + gap
    } else {
        (sel.y + 4).min((screen_h - badge_h - 4).max(4))
    };

    (x, y)
}

fn format_timestamp_filename(
    year: u16,
    month: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    suffix: u32,
    ext: &str,
) -> String {
    if suffix == 0 {
        format!(
            "ferris_{:04}{:02}{:02}_{:02}{:02}{:02}.{}",
            year, month, day, hour, minute, second, ext
        )
    } else {
        format!(
            "ferris_{:04}{:02}{:02}_{:02}{:02}{:02}_{}.{}",
            year, month, day, hour, minute, second, suffix, ext
        )
    }
}

/// Encodes a cropped region from a top-down 32bpp BGRA buffer into a standard
/// bottom-up 24bpp uncompressed Windows BMP byte vector.
fn encode_bmp_24(
    bgra: &[u8],
    src_w: usize,
    src_h: usize,
    rx: usize,
    ry: usize,
    rw: usize,
    rh: usize,
) -> Vec<u8> {
    if rw == 0 || rh == 0 || rx >= src_w || ry >= src_h {
        return Vec::new();
    }
    let rw = rw.min(src_w - rx);
    let rh = rh.min(src_h - ry);
    let expected_src = src_w.saturating_mul(src_h).saturating_mul(4);
    if bgra.len() < expected_src {
        return Vec::new();
    }

    let raw_row_bytes = rw * 3;
    let row_stride = (raw_row_bytes + 3) & !3;
    let pixel_data_size = row_stride * rh;
    let file_size = 54 + pixel_data_size;

    let mut out = Vec::with_capacity(file_size);

    // BITMAPFILEHEADER (14 bytes)
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved1
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved2
    out.extend_from_slice(&54u32.to_le_bytes()); // pixel offset

    // BITMAPINFOHEADER (40 bytes)
    out.extend_from_slice(&40u32.to_le_bytes()); // biSize
    out.extend_from_slice(&(rw as i32).to_le_bytes()); // biWidth
    out.extend_from_slice(&(rh as i32).to_le_bytes()); // biHeight (positive = bottom-up)
    out.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    out.extend_from_slice(&24u16.to_le_bytes()); // biBitCount
    out.extend_from_slice(&0u32.to_le_bytes()); // biCompression = BI_RGB
    out.extend_from_slice(&(pixel_data_size as u32).to_le_bytes()); // biSizeImage
    out.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    out.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    out.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    out.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant

    let pad = row_stride - raw_row_bytes;
    let pad_bytes = [0u8; 3];

    // Write rows bottom-up (y from ry+rh-1 down to ry)
    for row in (0..rh).rev() {
        let src_row_off = (ry + row) * src_w * 4 + rx * 4;
        for col in 0..rw {
            let p = src_row_off + col * 4;
            out.push(bgra[p]); // B
            out.push(bgra[p + 1]); // G
            out.push(bgra[p + 2]); // R
        }
        if pad > 0 {
            out.extend_from_slice(&pad_bytes[..pad]);
        }
    }

    out
}

fn pick_unique_path(
    dir: &Path,
    year: u16,
    month: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    ext: &str,
) -> PathBuf {
    for suffix in 0..1000u32 {
        let name = format_timestamp_filename(year, month, day, hour, minute, second, suffix, ext);
        let candidate = dir.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format_timestamp_filename(year, month, day, hour, minute, second, 999, ext))
}

/// Saves a cropped region from a top-down 32bpp BGRA/BGRX buffer as PNG using
/// built-in `gdiplus.dll`. Shuts down GDI+ immediately after saving.
fn save_png_gdiplus(
    path: &Path,
    bgra: &[u8],
    src_w: usize,
    src_h: usize,
    rx: usize,
    ry: usize,
    rw: usize,
    rh: usize,
) -> bool {
    if rw == 0 || rh == 0 || rx >= src_w || ry >= src_h {
        return false;
    }
    let rw = rw.min(src_w - rx);
    let rh = rh.min(src_h - ry);
    let stride = match src_w.checked_mul(4) {
        Some(s) if s <= i32::MAX as usize => s,
        _ => return false,
    };
    let expected_src = match stride.checked_mul(src_h) {
        Some(n) => n,
        None => return false,
    };
    if bgra.len() < expected_src || rw > i32::MAX as usize || rh > i32::MAX as usize {
        return false;
    }
    let path_str = match path.to_str() {
        Some(s) => s,
        None => return false,
    };
    let wide_path = to_wide(path_str);
    let offset = ry * stride + rx * 4;

    unsafe {
        let mut token: usize = 0;
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: ptr::null(),
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        if GdiplusStartup(&mut token, &input, ptr::null_mut()) != 0 {
            return false;
        }

        let mut bitmap: *mut c_void = ptr::null_mut();
        let scan0 = bgra.as_ptr().add(offset) as *mut u8;
        let create_status = GdipCreateBitmapFromScan0(
            rw as i32,
            rh as i32,
            stride as i32,
            PIXEL_FORMAT_32BPP_RGB,
            scan0,
            &mut bitmap,
        );

        let ok = if create_status == 0 && !bitmap.is_null() {
            let save_status =
                GdipSaveImageToFile(bitmap, wide_path.as_ptr(), &CLSID_PNG, ptr::null());
            GdipDisposeImage(bitmap);
            save_status == 0
        } else {
            false
        };

        GdiplusShutdown(token);
        ok
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn get_param_xy(lp: LPARAM) -> (i32, i32) {
    let x = (lp as i16) as i32;
    let y = ((lp >> 16) as i16) as i32;
    (x, y)
}

fn enable_dpi_awareness() {
    unsafe {
        let user32_name = to_wide("user32.dll");
        let h_user32 = GetModuleHandleW(user32_name.as_ptr());
        if h_user32 != 0 {
            let proc = GetProcAddress(h_user32, b"SetProcessDpiAwarenessContext\0".as_ptr());
            if !proc.is_null() {
                type FnSetDpiCtx = unsafe extern "system" fn(isize) -> BOOL;
                let f: FnSetDpiCtx = mem::transmute(proc);
                // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = -4
                if f(-4) != 0 {
                    return;
                }
            }
        }
        SetProcessDPIAware();
    }
}

struct DibSurface {
    dc: HDC,
    bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    bits: *mut u8,
    w: i32,
    h: i32,
}

impl DibSurface {
    unsafe fn create(screen_dc: HDC, w: i32, h: i32) -> Option<Self> {
        let dc = CreateCompatibleDC(screen_dc);
        if dc == 0 {
            return None;
        }
        let mut bmi: BITMAPINFO = mem::zeroed();
        bmi.bmiHeader.biSize = mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h; // top-down
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut bits_ptr: *mut c_void = ptr::null_mut();
        let bmp = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, 0, 0);
        if bmp == 0 || bits_ptr.is_null() {
            if bmp != 0 {
                DeleteObject(bmp);
            }
            DeleteDC(dc);
            return None;
        }
        let old_bmp = SelectObject(dc, bmp);
        Some(Self {
            dc,
            bmp,
            old_bmp,
            bits: bits_ptr as *mut u8,
            w,
            h,
        })
    }

    fn byte_len(&self) -> usize {
        (self.w as usize) * (self.h as usize) * 4
    }
}

impl Drop for DibSurface {
    fn drop(&mut self) {
        unsafe {
            if self.dc != 0 {
                if self.old_bmp != 0 {
                    SelectObject(self.dc, self.old_bmp);
                }
                if self.bmp != 0 {
                    DeleteObject(self.bmp);
                }
                DeleteDC(self.dc);
            }
        }
    }
}

struct OverlayState {
    virt_x: i32,
    virt_y: i32,
    virt_w: i32,
    virt_h: i32,
    orig: DibSurface,
    dim: DibSurface,
    back: DibSurface,
    accent_brush: HBRUSH,
    badge_bg_brush: HBRUSH,
    badge_font: HFONT,
    is_dragging: bool,
    has_selection: bool,
    anchor_x: i32,
    anchor_y: i32,
    selection: SelectionRect,
}

impl Drop for OverlayState {
    fn drop(&mut self) {
        unsafe {
            if self.accent_brush != 0 {
                DeleteObject(self.accent_brush);
            }
            if self.badge_bg_brush != 0 {
                DeleteObject(self.badge_bg_brush);
            }
            if self.badge_font != 0 {
                DeleteObject(self.badge_font);
            }
        }
    }
}

impl OverlayState {
    unsafe fn capture_and_create() -> Option<Self> {
        let virt_x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let virt_y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let virt_w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let virt_h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if virt_w <= 0 || virt_h <= 0 {
            return None;
        }

        let screen_dc = GetDC(0);
        if screen_dc == 0 {
            return None;
        }

        let orig = DibSurface::create(screen_dc, virt_w, virt_h);
        let dim = DibSurface::create(screen_dc, virt_w, virt_h);
        let back = DibSurface::create(screen_dc, virt_w, virt_h);

        let (orig, dim, back) = match (orig, dim, back) {
            (Some(o), Some(d), Some(b)) => (o, d, b),
            _ => {
                ReleaseDC(0, screen_dc);
                return None;
            }
        };

        // Capture full virtual screen into cached DIB
        let ok = BitBlt(orig.dc, 0, 0, virt_w, virt_h, screen_dc, virt_x, virt_y, SRCCOPY);
        ReleaseDC(0, screen_dc);
        if ok == 0 {
            return None;
        }

        // Precompute dimmed copy once
        let count = (virt_w as usize) * (virt_h as usize);
        let src = std::slice::from_raw_parts(orig.bits as *const u32, count);
        let dst = std::slice::from_raw_parts_mut(dim.bits as *mut u32, count);
        for (d, &s) in dst.iter_mut().zip(src.iter()) {
            *d = dim_pixel_bgra(s, DIM_FACTOR_256);
        }

        let accent_brush = CreateSolidBrush(COLOR_ACCENT);
        let badge_bg_brush = CreateSolidBrush(COLOR_BADGE_BG);
        let font_name = to_wide("Segoe UI");
        let badge_font = CreateFontW(
            -13,
            0,
            0,
            0,
            FW_SEMIBOLD,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            0,
            0,
            CLEARTYPE_QUALITY,
            0,
            font_name.as_ptr(),
        );

        Some(Self {
            virt_x,
            virt_y,
            virt_w,
            virt_h,
            orig,
            dim,
            back,
            accent_brush,
            badge_bg_brush,
            badge_font,
            is_dragging: false,
            has_selection: false,
            anchor_x: 0,
            anchor_y: 0,
            selection: SelectionRect { x: 0, y: 0, w: 0, h: 0 },
        })
    }

    unsafe fn render_backbuffer(&self) {
        let dc = self.back.dc;
        // Fill backbuffer with dimmed screen
        BitBlt(dc, 0, 0, self.virt_w, self.virt_h, self.dim.dc, 0, 0, SRCCOPY);

        if !self.has_selection || self.selection.w <= 0 || self.selection.h <= 0 {
            return;
        }

        let sel = self.selection;
        // Cutout: blit original bright region inside the selection rect
        BitBlt(dc, sel.x, sel.y, sel.w, sel.h, self.orig.dc, sel.x, sel.y, SRCCOPY);

        // Crisp 2px #E05A2B selection border around the selection
        let t = 2;
        let top_r = RECT {
            left: sel.x - t,
            top: sel.y - t,
            right: sel.x + sel.w + t,
            bottom: sel.y,
        };
        let bot_r = RECT {
            left: sel.x - t,
            top: sel.y + sel.h,
            right: sel.x + sel.w + t,
            bottom: sel.y + sel.h + t,
        };
        let left_r = RECT {
            left: sel.x - t,
            top: sel.y,
            right: sel.x,
            bottom: sel.y + sel.h,
        };
        let right_r = RECT {
            left: sel.x + sel.w,
            top: sel.y,
            right: sel.x + sel.w + t,
            bottom: sel.y + sel.h,
        };
        FillRect(dc, &top_r, self.accent_brush);
        FillRect(dc, &bot_r, self.accent_brush);
        FillRect(dc, &left_r, self.accent_brush);
        FillRect(dc, &right_r, self.accent_brush);

        // Dimension badge ("W × H")
        let text = format_badge_text(sel.w, sel.h);
        let wide = to_wide(&text);
        let text_len = (wide.len() - 1) as i32;

        let old_font = if self.badge_font != 0 {
            SelectObject(dc, self.badge_font)
        } else {
            0
        };
        let mut sz = SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(dc, wide.as_ptr(), text_len, &mut sz);

        let pad_x = 8;
        let pad_y = 3;
        let badge_w = sz.cx + pad_x * 2;
        let badge_h = sz.cy + pad_y * 2;
        let (bx, by) = badge_position(sel, badge_w, badge_h, self.virt_w, self.virt_h);

        let outer_r = RECT {
            left: bx - 1,
            top: by - 1,
            right: bx + badge_w + 1,
            bottom: by + badge_h + 1,
        };
        FillRect(dc, &outer_r, self.accent_brush);

        let mut inner_r = RECT {
            left: bx,
            top: by,
            right: bx + badge_w,
            bottom: by + badge_h,
        };
        FillRect(dc, &inner_r, self.badge_bg_brush);

        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLOR_BADGE_TEXT);
        DrawTextW(
            dc,
            wide.as_ptr(),
            text_len,
            &mut inner_r,
            DT_SINGLELINE | DT_CENTER | DT_VCENTER | DT_NOPREFIX,
        );

        if old_font != 0 {
            SelectObject(dc, old_font);
        }
    }

    unsafe fn commit_selection(&self, hwnd: HWND) {
        let sel = self.selection;
        if !sel.is_valid() {
            return;
        }

        // Copy cropped region as CF_BITMAP to Windows clipboard
        let screen_dc = GetDC(0);
        if screen_dc != 0 {
            let crop_bmp = CreateCompatibleBitmap(screen_dc, sel.w, sel.h);
            let crop_dc = CreateCompatibleDC(screen_dc);
            ReleaseDC(0, screen_dc);

            if crop_bmp != 0 && crop_dc != 0 {
                let old = SelectObject(crop_dc, crop_bmp);
                let blt_ok = BitBlt(crop_dc, 0, 0, sel.w, sel.h, self.orig.dc, sel.x, sel.y, SRCCOPY);
                SelectObject(crop_dc, old);
                DeleteDC(crop_dc);

                if blt_ok != 0 {
                    let mut transferred = false;
                    for attempt in 0..4 {
                        if OpenClipboard(hwnd) != 0 {
                            EmptyClipboard();
                            if SetClipboardData(CF_BITMAP, crop_bmp) != 0 {
                                transferred = true;
                            }
                            CloseClipboard();
                            break;
                        }
                        if attempt < 3 {
                            Sleep(20);
                        }
                    }
                    // If clipboard did not take ownership, free the bitmap ourselves.
                    if !transferred {
                        DeleteObject(crop_bmp);
                    }
                } else {
                    DeleteObject(crop_bmp);
                }
            } else {
                if crop_dc != 0 {
                    DeleteDC(crop_dc);
                }
                if crop_bmp != 0 {
                    DeleteObject(crop_bmp);
                }
            }
        }

        // Save PNG to %USERPROFILE%\Pictures\ferris_YYYYMMDD_HHMMSS.png via GDI+ (BMP fallback on failure)
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let pictures_dir = PathBuf::from(profile).join("Pictures");
            let _ = fs::create_dir_all(&pictures_dir);

            let mut st: SYSTEMTIME = mem::zeroed();
            GetLocalTime(&mut st);
            let png_path = pick_unique_path(
                &pictures_dir,
                st.wYear,
                st.wMonth,
                st.wDay,
                st.wHour,
                st.wMinute,
                st.wSecond,
                "png",
            );

            let raw = std::slice::from_raw_parts(self.orig.bits, self.orig.byte_len());
            let saved_png = save_png_gdiplus(
                &png_path,
                raw,
                self.virt_w as usize,
                self.virt_h as usize,
                sel.x as usize,
                sel.y as usize,
                sel.w as usize,
                sel.h as usize,
            );
            if !saved_png {
                let bmp_path = pick_unique_path(
                    &pictures_dir,
                    st.wYear,
                    st.wMonth,
                    st.wDay,
                    st.wHour,
                    st.wMinute,
                    st.wSecond,
                    "bmp",
                );
                let bmp_bytes = encode_bmp_24(
                    raw,
                    self.virt_w as usize,
                    self.virt_h as usize,
                    sel.x as usize,
                    sel.y as usize,
                    sel.w as usize,
                    sel.h as usize,
                );
                if !bmp_bytes.is_empty() {
                    let _ = fs::write(bmp_path, bmp_bytes);
                }
            }
        }
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OverlayState;

    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !state_ptr.is_null() {
                let st = &*state_ptr;
                let w = ps.rcPaint.right - ps.rcPaint.left;
                let h = ps.rcPaint.bottom - ps.rcPaint.top;
                if w > 0 && h > 0 {
                    BitBlt(
                        hdc,
                        ps.rcPaint.left,
                        ps.rcPaint.top,
                        w,
                        h,
                        st.back.dc,
                        ps.rcPaint.left,
                        ps.rcPaint.top,
                        SRCCOPY,
                    );
                }
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_KEYDOWN => {
            if wp == VK_ESCAPE {
                DestroyWindow(hwnd);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_RBUTTONDOWN => {
            if !state_ptr.is_null() {
                let st = &mut *state_ptr;
                if st.is_dragging {
                    st.is_dragging = false;
                    ReleaseCapture();
                }
            }
            DestroyWindow(hwnd);
            0
        }
        WM_LBUTTONDOWN => {
            if !state_ptr.is_null() {
                let st = &mut *state_ptr;
                let (x, y) = get_param_xy(lp);
                st.is_dragging = true;
                st.has_selection = true;
                st.anchor_x = clamp_i32(x, 0, st.virt_w);
                st.anchor_y = clamp_i32(y, 0, st.virt_h);
                st.selection = SelectionRect {
                    x: st.anchor_x,
                    y: st.anchor_y,
                    w: 0,
                    h: 0,
                };
                SetCapture(hwnd);
                st.render_backbuffer();
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            0
        }
        WM_MOUSEMOVE => {
            if !state_ptr.is_null() {
                let st = &mut *state_ptr;
                if st.is_dragging {
                    let (x, y) = get_param_xy(lp);
                    st.selection = compute_rect(st.anchor_x, st.anchor_y, x, y, st.virt_w, st.virt_h);
                    st.render_backbuffer();
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            if !state_ptr.is_null() {
                let st = &mut *state_ptr;
                if st.is_dragging {
                    st.is_dragging = false;
                    ReleaseCapture();
                    let (x, y) = get_param_xy(lp);
                    st.selection = compute_rect(st.anchor_x, st.anchor_y, x, y, st.virt_w, st.virt_h);
                    if st.selection.is_valid() {
                        ShowWindow(hwnd, SW_HIDE);
                        st.commit_selection(hwnd);
                        DestroyWindow(hwnd);
                    } else {
                        st.has_selection = false;
                        st.render_backbuffer();
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                }
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn main() {
    enable_dpi_awareness();

    unsafe {
        let mut state = match OverlayState::capture_and_create() {
            Some(s) => Box::new(s),
            None => std::process::exit(1),
        };
        state.render_backbuffer();

        let h_inst = GetModuleHandleW(ptr::null());
        let class_name = to_wide("FerrisShotOverlayClass");
        let title = to_wide("FerrisShot");
        let cursor = LoadCursorW(0, IDC_CROSS as *const u16);

        let wc = WNDCLASSEXW {
            cbSize: mem::size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: h_inst,
            hIcon: 0,
            hCursor: cursor,
            hbrBackground: 0,
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: 0,
        };
        RegisterClassExW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_VISIBLE,
            state.virt_x,
            state.virt_y,
            state.virt_w,
            state.virt_h,
            0,
            0,
            h_inst,
            ptr::null_mut(),
        );
        if hwnd == 0 {
            std::process::exit(1);
        }

        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *state as *mut OverlayState) as isize);
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            state.virt_x,
            state.virt_y,
            state.virt_w,
            state.virt_h,
            SWP_SHOWWINDOW,
        );
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);

        let mut msg: MSG = mem::zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        // Clear user data before dropping state
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        drop(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_rect_all_directions_and_clamp() {
        assert_eq!(
            compute_rect(100, 200, 300, 500, 1920, 1080),
            SelectionRect { x: 100, y: 200, w: 200, h: 300 }
        );
        // Dragging bottom-right to top-left
        assert_eq!(
            compute_rect(300, 500, 100, 200, 1920, 1080),
            SelectionRect { x: 100, y: 200, w: 200, h: 300 }
        );
        // Out of bounds clamped
        assert_eq!(
            compute_rect(-50, -20, 2000, 1200, 1920, 1080),
            SelectionRect { x: 0, y: 0, w: 1920, h: 1080 }
        );
    }

    #[test]
    fn test_selection_valid_threshold() {
        assert!(!SelectionRect { x: 0, y: 0, w: 0, h: 0 }.is_valid());
        assert!(!SelectionRect { x: 0, y: 0, w: 1, h: 10 }.is_valid());
        assert!(!SelectionRect { x: 0, y: 0, w: 10, h: 1 }.is_valid());
        assert!(SelectionRect { x: 0, y: 0, w: 2, h: 2 }.is_valid());
    }

    #[test]
    fn test_dim_pixel_bgra() {
        let white: u32 = 0xFF_FF_FF_FF;
        let dimmed = dim_pixel_bgra(white, 128);
        assert_eq!(dimmed, 0xFF_7F_7F_7F);

        let black: u32 = 0xFF_00_00_00;
        assert_eq!(dim_pixel_bgra(black, 120), 0xFF_00_00_00);
    }

    #[test]
    fn test_format_badge_text() {
        assert_eq!(format_badge_text(1920, 1080), "1920 \u{00D7} 1080");
        assert_eq!(format_badge_text(320, 240), "320 \u{00D7} 240");
    }

    #[test]
    fn test_badge_position_flips_near_top_and_right() {
        // Normal: placed above selection
        let sel = SelectionRect { x: 100, y: 100, w: 200, h: 100 };
        assert_eq!(badge_position(sel, 80, 22, 1920, 1080), (100, 72));

        // Near top: flips below selection
        let top_sel = SelectionRect { x: 100, y: 10, w: 200, h: 100 };
        assert_eq!(badge_position(top_sel, 80, 22, 1920, 1080), (100, 116));

        // Near right edge: clamps horizontally inside screen
        let right_sel = SelectionRect { x: 1900, y: 100, w: 20, h: 50 };
        assert_eq!(badge_position(right_sel, 80, 22, 1920, 1080), (1836, 72));
    }

    #[test]
    fn test_format_timestamp_filename() {
        assert_eq!(
            format_timestamp_filename(2026, 12, 20, 1, 2, 3, 0, "png"),
            "ferris_20261220_010203.png"
        );
        assert_eq!(
            format_timestamp_filename(2026, 12, 20, 1, 2, 3, 4, "png"),
            "ferris_20261220_010203_4.png"
        );
        assert_eq!(
            format_timestamp_filename(2026, 12, 20, 1, 2, 3, 0, "bmp"),
            "ferris_20261220_010203.bmp"
        );
    }

    #[test]
    fn test_save_png_gdiplus_header_and_dimensions() {
        // 4x3 top-down BGRA buffer with alpha=0 to ensure PixelFormat32bppRGB ignores alpha
        let mut bgra = Vec::with_capacity(4 * 3 * 4);
        for y in 0..3u8 {
            for x in 0..4u8 {
                bgra.extend_from_slice(&[x * 60, y * 80, 0xE0, 0x00]);
            }
        }
        let temp_path = std::env::temp_dir().join(format!(
            "ferris_shot_test_{}.png",
            std::process::id()
        ));
        let ok = save_png_gdiplus(&temp_path, &bgra, 4, 3, 1, 1, 3, 2);
        assert!(ok, "GDI+ PNG save should succeed");
        let bytes = fs::read(&temp_path).expect("saved PNG should be readable");
        let _ = fs::remove_file(&temp_path);

        // PNG magic signature
        assert!(bytes.len() > 24);
        assert_eq!(&bytes[0..8], b"\x89PNG\r\n\x1a\n");
        // IHDR chunk follows at offset 8: length (4), "IHDR" (4), width (4 BE), height (4 BE)
        assert_eq!(&bytes[12..16], b"IHDR");
        let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
        let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
        assert_eq!((w, h), (3, 2));
    }

    #[test]
    fn test_encode_bmp_24_padding_and_bottom_up() {
        // 3x2 top-down BGRA image (tests 4-byte row padding: 3*3=9 -> stride 12)
        // Row 0 (top): red, green, blue
        // Row 1 (bottom): white, black, #E05A2B (BGR: 0x2B, 0x5A, 0xE0)
        let bgra: Vec<u8> = vec![
            0x00, 0x00, 0xFF, 0xFF,  0x00, 0xFF, 0x00, 0xFF,  0xFF, 0x00, 0x00, 0xFF,
            0xFF, 0xFF, 0xFF, 0xFF,  0x00, 0x00, 0x00, 0xFF,  0x2B, 0x5A, 0xE0, 0xFF,
        ];
        let bmp = encode_bmp_24(&bgra, 3, 2, 0, 0, 3, 2);
        assert_eq!(&bmp[0..2], b"BM");
        let file_size = u32::from_le_bytes(bmp[2..6].try_into().unwrap());
        assert_eq!(file_size, 54 + 24);
        assert_eq!(bmp.len(), 78);
        let width = i32::from_le_bytes(bmp[18..22].try_into().unwrap());
        let height = i32::from_le_bytes(bmp[22..26].try_into().unwrap());
        assert_eq!((width, height), (3, 2));
        let bpp = u16::from_le_bytes(bmp[28..30].try_into().unwrap());
        assert_eq!(bpp, 24);

        // First stored row is bottom row (row 1)
        assert_eq!(&bmp[54..66], &[
            0xFF, 0xFF, 0xFF,
            0x00, 0x00, 0x00,
            0x2B, 0x5A, 0xE0,
            0x00, 0x00, 0x00, // padding
        ]);
        // Second stored row is top row (row 0)
        assert_eq!(&bmp[66..78], &[
            0x00, 0x00, 0xFF,
            0x00, 0xFF, 0x00,
            0xFF, 0x00, 0x00,
            0x00, 0x00, 0x00, // padding
        ]);
    }
}
