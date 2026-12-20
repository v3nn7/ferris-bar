#![windows_subsystem = "windows"]
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::collections::HashMap;
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::MetadataExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut};

// ============================================================================
// Windows 11 Fluent 2 Neutral Dark Palette (COLORREF = 0x00BBGGRR)
// ============================================================================
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const COL_BG: u32 = rgb(0x19, 0x19, 0x19);          // Main file list canvas
const COL_SIDEBAR: u32 = rgb(0x20, 0x20, 0x20);     // Sidebar, tab strip, status bar
const COL_SURFACE: u32 = rgb(0x2B, 0x2B, 0x2B);     // Active tab + nav bar + menus
const COL_CMD_BAR: u32 = rgb(0x24, 0x24, 0x24);     // Command bar
const COL_INPUT_BG: u32 = rgb(0x2C, 0x2C, 0x2C);    // Address bar & search box
const COL_SURFACE_ALT: u32 = rgb(0x2B, 0x2B, 0x2B); // Controls / overlays
const COL_HOVER: u32 = rgb(0x2E, 0x2E, 0x2E);       // Subtle neutral hover
const COL_ROW_HOVER: u32 = rgb(0x25, 0x25, 0x25);   // Subtle row hover
const COL_SELECTED: u32 = rgb(0x2C, 0x32, 0x38);    // Soft neutral selection fill
const COL_SELECTED_BORDER: u32 = rgb(0x3C, 0x43, 0x4A); // Faint focused row outline
const COL_BORDER: u32 = rgb(0x2F, 0x2F, 0x2F);      // Faint hairline dividers
const COL_BORDER_STRONG: u32 = rgb(0x3A, 0x3A, 0x3A); // Pill/menu border
const COL_ACCENT: u32 = rgb(0xE0, 0x5A, 0x2B);      // Rust accent (used sparingly)
const COL_ACCENT_HOVER: u32 = rgb(0xEB, 0x6B, 0x3E);
const COL_TEXT: u32 = rgb(0xE8, 0xE8, 0xE8);        // Primary text
const COL_TEXT_GROUP: u32 = rgb(0xE0, 0xE0, 0xE0);  // Group header text
const COL_TEXT_DIM: u32 = rgb(0xA0, 0xA0, 0xA0);    // Metadata columns
const COL_TEXT_MUTED: u32 = rgb(0x78, 0x78, 0x78);  // Disabled / placeholders
const COL_FOLDER: u32 = rgb(0xEB, 0xBE, 0x5C);      // Classic warm folder yellow
const COL_FILE_ICON: u32 = rgb(0xA0, 0xAA, 0xB2);
const COL_DANGER: u32 = rgb(0xE0, 0x6C, 0x65);

// ============================================================================
// Win32 Types & Constants
// ============================================================================
type HWND = *mut core::ffi::c_void;
type HDC = *mut core::ffi::c_void;
type HINSTANCE = *mut core::ffi::c_void;
type HICON = *mut core::ffi::c_void;
type HCURSOR = *mut core::ffi::c_void;
type HBRUSH = *mut core::ffi::c_void;
type HFONT = *mut core::ffi::c_void;
type HBITMAP = *mut core::ffi::c_void;
type HGDIOBJ = *mut core::ffi::c_void;
type HPEN = *mut core::ffi::c_void;
type HMENU = *mut core::ffi::c_void;
type HGLOBAL = *mut core::ffi::c_void;
type HANDLE = *mut core::ffi::c_void;
type BOOL = i32;
type UINT = u32;
type DWORD = u32;
type WORD = u16;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type ATOM = u16;

const WS_OVERLAPPEDWINDOW: DWORD = 0x00CF_0000;
const WS_POPUP: DWORD = 0x8000_0000;
const WS_THICKFRAME: DWORD = 0x0004_0000;
const WS_MINIMIZEBOX: DWORD = 0x0002_0000;
const WS_MAXIMIZEBOX: DWORD = 0x0001_0000;
const WS_SYSMENU: DWORD = 0x0008_0000;
const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
const SWP_NOSIZE: UINT = 0x0001;
const SWP_NOMOVE: UINT = 0x0002;
const SWP_NOZORDER: UINT = 0x0004;
const SWP_FRAMECHANGED: UINT = 0x0020;
const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;
const SM_CXFRAME: i32 = 32;
const SM_CYFRAME: i32 = 33;
const SM_CXPADDEDBORDER: i32 = 92;
const CW_USEDEFAULT: i32 = -2147483648;
const SW_SHOW: i32 = 5;
const SW_MINIMIZE: i32 = 6;
const SW_MAXIMIZE: i32 = 3;
const SW_RESTORE: i32 = 9;

const WM_CREATE: UINT = 0x0001;
const WM_DESTROY: UINT = 0x0002;
const WM_SIZE: UINT = 0x0005;
const WM_PAINT: UINT = 0x000F;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_NCCALCSIZE: UINT = 0x0083;
const WM_NCHITTEST: UINT = 0x0084;
const WM_NCPAINT: UINT = 0x0085;
const WM_NCACTIVATE: UINT = 0x0086;

const HTCLIENT: LRESULT = 1;
const HTCAPTION: LRESULT = 2;
const HTLEFT: LRESULT = 10;
const HTRIGHT: LRESULT = 11;
const HTTOP: LRESULT = 12;
const HTTOPLEFT: LRESULT = 13;
const HTTOPRIGHT: LRESULT = 14;
const HTBOTTOM: LRESULT = 15;
const HTBOTTOMLEFT: LRESULT = 16;
const HTBOTTOMRIGHT: LRESULT = 17;
const WM_KEYDOWN: UINT = 0x0100;
const WM_CHAR: UINT = 0x0102;
const WM_SYSKEYDOWN: UINT = 0x0104;
const WM_TIMER: UINT = 0x0113;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_LBUTTONDBLCLK: UINT = 0x0203;
const WM_RBUTTONDOWN: UINT = 0x0204;
const WM_MOUSEWHEEL: UINT = 0x020A;
const WM_XBUTTONDOWN: UINT = 0x020B;
const XBUTTON1: usize = 0x0001;
const XBUTTON2: usize = 0x0002;
const WM_DROPFILES: UINT = 0x0233;
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_DPICHANGED: UINT = 0x02E0;
const WM_SETICON: UINT = 0x0080;
const WM_APP_ICON_READY: UINT = 0x8000 + 10;
const WM_APP_ARCHIVE_DONE: UINT = 0x8000 + 11;
const REAL_ICON_CACHE_CAP: usize = 256;

struct RealIconCache {
    map: HashMap<String, usize>,
    order: std::collections::VecDeque<String>,
}

impl RealIconCache {
    fn new() -> Self {
        Self {
            map: HashMap::new(),
            order: std::collections::VecDeque::new(),
        }
    }

    fn contains_key(&self, key: &str) -> bool {
        self.map.contains_key(key)
    }

    fn get(&self, key: &str) -> Option<&usize> {
        self.map.get(key)
    }

    fn insert(&mut self, key: String, raw: usize) {
        if let Some(old_raw) = self.map.insert(key.clone(), raw) {
            if old_raw != 0 && old_raw != raw {
                unsafe {
                    DestroyIcon(old_raw as HICON);
                }
            }
            if let Some(pos) = self.order.iter().position(|k| k == &key) {
                self.order.remove(pos);
            }
            self.order.push_back(key);
            return;
        }
        self.order.push_back(key);
        while self.order.len() > REAL_ICON_CACHE_CAP {
            if let Some(oldest) = self.order.pop_front() {
                if let Some(evicted) = self.map.remove(&oldest) {
                    if evicted != 0 {
                        unsafe {
                            DestroyIcon(evicted as HICON);
                        }
                    }
                }
            }
        }
    }

    fn drain_destroy(&mut self) {
        for (_, raw) in self.map.drain() {
            if raw != 0 {
                unsafe {
                    DestroyIcon(raw as HICON);
                }
            }
        }
        self.order.clear();
    }
}

struct ArchiveDoneMsg {
    parent: PathBuf,
    reload: bool,
    status: String,
}
const COINIT_APARTMENTTHREADED: DWORD = 0x2;
const ICON_SMALL: WPARAM = 0;
const ICON_BIG: WPARAM = 1;
const NULL_BRUSH: i32 = 5;
const NULL_PEN: i32 = 8;

const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;
const CS_DBLCLKS: UINT = 0x0008;

const IDC_ARROW: usize = 32512;
const IDC_HAND: usize = 32649;
const IDC_IBEAM: usize = 32513;

const TRANSPARENT: i32 = 1;
const SRCCOPY: DWORD = 0x00CC_0020;
const PS_SOLID: i32 = 0;

const DT_LEFT: UINT = 0x0000;
const DT_CENTER: UINT = 0x0001;
const DT_RIGHT: UINT = 0x0002;
const DT_VCENTER: UINT = 0x0004;
const DT_SINGLELINE: UINT = 0x0020;
const DT_NOPREFIX: UINT = 0x0800;
const DT_END_ELLIPSIS: UINT = 0x8000;

const CLEARTYPE_QUALITY: u8 = 5;
const DEFAULT_CHARSET: u8 = 1;
const FW_NORMAL: i32 = 400;
const FW_MEDIUM: i32 = 500;
const FW_SEMIBOLD: i32 = 600;
const FW_BOLD: i32 = 700;

const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
const DWMWA_BORDER_COLOR: DWORD = 34;
const DWMWA_CAPTION_COLOR: DWORD = 35;
const DWMWCP_ROUND: i32 = 2;

const SHGFI_ICON: UINT = 0x0000_0100;
const SHGFI_LARGEICON: UINT = 0x0000_0000;
const SHGFI_SMALLICON: UINT = 0x0000_0001;
const SHGFI_USEFILEATTRIBUTES: UINT = 0x0000_0010;
const FILE_ATTRIBUTE_DIRECTORY: DWORD = 0x0000_0010;
const FILE_ATTRIBUTE_NORMAL: DWORD = 0x0000_0080;
const INVALID_HANDLE_VALUE: HANDLE = (-1isize) as HANDLE;
const FIND_EX_INFO_BASIC: i32 = 1;
const FIND_EX_SEARCH_NAME_MATCH: i32 = 0;
const FIND_FIRST_EX_LARGE_FETCH: DWORD = 2;
const ERROR_FILE_NOT_FOUND: DWORD = 2;
const ERROR_NO_MORE_FILES: DWORD = 18;
const DI_NORMAL: UINT = 0x0003;

const MB_YESNO: UINT = 0x0004;
const MB_ICONWARNING: UINT = 0x0030;
const MB_DEFBUTTON2: UINT = 0x0100;
const IDYES: i32 = 6;

const VK_BACK: usize = 0x08;
const VK_RETURN: usize = 0x0D;
const VK_ESCAPE: usize = 0x1B;
const VK_PRIOR: usize = 0x21;
const VK_NEXT: usize = 0x22;
const VK_END: usize = 0x23;
const VK_HOME: usize = 0x24;
const VK_UP: usize = 0x26;
const VK_DOWN: usize = 0x28;
const VK_DELETE: usize = 0x2E;
const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;
const VK_F2: usize = 0x71;
const VK_F5: usize = 0x74;

const CF_UNICODETEXT: UINT = 13;
const CF_HDROP: UINT = 15;
const GMEM_MOVEABLE: UINT = 0x0002;
const GMEM_ZEROINIT: UINT = 0x0040;
const MK_LBUTTON: WPARAM = 0x0001;
const TME_LEAVE: DWORD = 0x0000_0002;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const TIMER_STATUS_CLEAR: usize = 1;

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: UINT,
    style: UINT,
    lpfnWndProc: unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT,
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
#[derive(Default)]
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
    fn new(l: i32, t: i32, r: i32, b: i32) -> Self {
        Self {
            left: l,
            top: t,
            right: r,
            bottom: b,
        }
    }
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
    fn width(&self) -> i32 {
        (self.right - self.left).max(0)
    }
    fn height(&self) -> i32 {
        (self.bottom - self.top).max(0)
    }
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: UINT,
    wParam: WPARAM,
    lParam: LPARAM,
    time: DWORD,
    pt: POINT,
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
struct FILETIME {
    dwLowDateTime: DWORD,
    dwHighDateTime: DWORD,
}

#[repr(C)]
struct WIN32_FIND_DATAW {
    dwFileAttributes: DWORD,
    ftCreationTime: FILETIME,
    ftLastAccessTime: FILETIME,
    ftLastWriteTime: FILETIME,
    nFileSizeHigh: DWORD,
    nFileSizeLow: DWORD,
    dwReserved0: DWORD,
    dwReserved1: DWORD,
    cFileName: [u16; 260],
    cAlternateFileName: [u16; 14],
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
struct SHFILEINFOW {
    hIcon: HICON,
    iIcon: i32,
    dwAttributes: DWORD,
    szDisplayName: [u16; 260],
    szTypeName: [u16; 80],
}

#[repr(C)]
struct TRACKMOUSEEVENT {
    cbSize: DWORD,
    dwFlags: DWORD,
    hwndTrack: HWND,
    dwHoverTime: DWORD,
}

#[repr(C)]
struct ICONINFO {
    fIcon: BOOL,
    xHotspot: DWORD,
    yHotspot: DWORD,
    hbmMask: HBITMAP,
    hbmColor: HBITMAP,
}

#[repr(C)]
struct MARGINS {
    cxLeftWidth: i32,
    cxRightWidth: i32,
    cyTopHeight: i32,
    cyBottomHeight: i32,
}

#[repr(C)]
struct NCCALCSIZE_PARAMS {
    rgrc: [RECT; 3],
    lppos: *mut core::ffi::c_void,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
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
        lpParam: *mut core::ffi::c_void,
    ) -> HWND;
    fn DefWindowProcW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    fn UpdateWindow(hWnd: HWND) -> BOOL;
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn PostQuitMessage(nExitCode: i32);
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn FillRect(hDC: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn DrawTextW(hDC: HDC, lpchText: *const u16, cchText: i32, lprc: *mut RECT, format: UINT) -> i32;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    fn DrawIconEx(
        hdc: HDC,
        xLeft: i32,
        yTop: i32,
        hIcon: HICON,
        cxWidth: i32,
        cyWidth: i32,
        istepIfAniCur: UINT,
        hbrFlickerFreeDraw: HBRUSH,
        diFlags: UINT,
    ) -> BOOL;
    fn DestroyIcon(hIcon: HICON) -> BOOL;
    fn MessageBoxW(hWnd: HWND, lpText: *const u16, lpCaption: *const u16, uType: UINT) -> i32;
    fn GetKeyState(nVirtKey: i32) -> i16;
    fn SetTimer(hWnd: HWND, nIDEvent: usize, uElapse: UINT, lpTimerFunc: usize) -> usize;
    fn KillTimer(hWnd: HWND, uIDEvent: usize) -> BOOL;
    fn GetDpiForWindow(hwnd: HWND) -> UINT;
    fn OpenClipboard(hWndNewOwner: HWND) -> BOOL;
    fn CloseClipboard() -> BOOL;
    fn EmptyClipboard() -> BOOL;
    fn GetClipboardData(uFormat: UINT) -> HGLOBAL;
    fn SetClipboardData(uFormat: UINT, hMem: HGLOBAL) -> HGLOBAL;
    fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    fn SetWindowLongPtrW(hWnd: HWND, nIndex: i32, dwNewLong: isize) -> isize;
    fn GetWindowLongPtrW(hWnd: HWND, nIndex: i32) -> isize;
    fn SendMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn CreateIconIndirect(piconinfo: *const ICONINFO) -> HICON;
    fn PostMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    fn ScreenToClient(hWnd: HWND, lpPoint: *mut POINT) -> BOOL;
    fn IsZoomed(hWnd: HWND) -> BOOL;
    fn SetWindowPos(
        hWnd: HWND,
        hWndInsertAfter: HWND,
        X: i32,
        Y: i32,
        cx: i32,
        cy: i32,
        uFlags: UINT,
    ) -> BOOL;
    fn GetSystemMetrics(nIndex: i32) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    fn DeleteDC(hdc: HDC) -> BOOL;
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
    fn RoundRect(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32, w: i32, h: i32) -> BOOL;
    fn Rectangle(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    fn Ellipse(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    fn Polygon(hdc: HDC, apt: *const POINT, cpt: i32) -> BOOL;
    fn CreateBitmap(nWidth: i32, nHeight: i32, nPlanes: UINT, nBitCount: UINT, lpBits: *const core::ffi::c_void) -> HBITMAP;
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
    fn GetTextExtentPoint32W(hdc: HDC, lpString: *const u16, c: i32, psizl: *mut POINT) -> BOOL;
}

#[link(name = "shell32")]
extern "system" {
    fn SHGetFileInfoW(
        pszPath: *const u16,
        dwFileAttributes: DWORD,
        psfi: *mut SHFILEINFOW,
        cbFileInfo: UINT,
        uFlags: UINT,
    ) -> usize;
    fn ShellExecuteW(
        hwnd: HWND,
        lpOperation: *const u16,
        lpFile: *const u16,
        lpParameters: *const u16,
        lpDirectory: *const u16,
        nShowCmd: i32,
    ) -> isize;
    fn DragAcceptFiles(hwnd: HWND, fAccept: BOOL);
    fn DragQueryFileW(
        hDrop: *mut core::ffi::c_void,
        iFile: UINT,
        lpszFile: *mut u16,
        cch: UINT,
    ) -> UINT;
    fn DragFinish(hDrop: *mut core::ffi::c_void);
    fn ExtractIconExW(
        lpszFile: *const u16,
        nIconIndex: i32,
        phiconLarge: *mut HICON,
        phiconSmall: *mut HICON,
        nIcons: UINT,
    ) -> UINT;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: *const core::ffi::c_void,
        cbAttribute: DWORD,
    ) -> i32;
    fn DwmExtendFrameIntoClientArea(hwnd: HWND, pMarInset: *const MARGINS) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(pvReserved: *mut core::ffi::c_void, dwCoInit: DWORD) -> i32;
    fn CoUninitialize();
    fn OleInitialize(pvReserved: *mut core::ffi::c_void) -> i32;
    fn OleUninitialize();
    fn DoDragDrop(
        pDataObj: *mut core::ffi::c_void,
        pDropSource: *mut core::ffi::c_void,
        dwOKEffects: DWORD,
        pdwEffect: *mut DWORD,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
    fn GetLogicalDrives() -> DWORD;
    fn GetVolumeInformationW(
        lpRootPathName: *const u16,
        lpVolumeNameBuffer: *mut u16,
        nVolumeNameSize: DWORD,
        lpVolumeSerialNumber: *mut DWORD,
        lpMaximumComponentLength: *mut DWORD,
        lpFileSystemFlags: *mut DWORD,
        lpFileSystemNameBuffer: *mut u16,
        nFileSystemNameSize: DWORD,
    ) -> BOOL;
    fn GetDiskFreeSpaceExW(
        lpDirectoryName: *const u16,
        lpFreeBytesAvailableToCaller: *mut u64,
        lpTotalNumberOfBytes: *mut u64,
        lpTotalNumberOfFreeBytes: *mut u64,
    ) -> BOOL;
    fn FileTimeToLocalFileTime(lpFileTime: *const FILETIME, lpLocalFileTime: *mut FILETIME) -> BOOL;
    fn FileTimeToSystemTime(lpFileTime: *const FILETIME, lpSystemTime: *mut SYSTEMTIME) -> BOOL;
    fn GetLocalTime(lpSystemTime: *mut SYSTEMTIME);
    fn GlobalAlloc(uFlags: UINT, dwBytes: usize) -> HGLOBAL;
    fn GlobalLock(hMem: HGLOBAL) -> *mut core::ffi::c_void;
    fn GlobalUnlock(hMem: HGLOBAL) -> BOOL;
    fn GlobalFree(hMem: HGLOBAL) -> HGLOBAL;
    fn FindFirstFileExW(
        lpFileName: *const u16,
        fInfoLevelId: i32,
        lpFindFileData: *mut WIN32_FIND_DATAW,
        fSearchOp: i32,
        lpSearchFilter: *const core::ffi::c_void,
        dwAdditionalFlags: DWORD,
    ) -> HANDLE;
    fn FindNextFileW(hFindFile: HANDLE, lpFindFileData: *mut WIN32_FIND_DATAW) -> BOOL;
    fn FindClose(hFindFile: HANDLE) -> BOOL;
    fn GetLastError() -> DWORD;
}

const GWLP_USERDATA: i32 = -21;

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn to_wide_no_nul(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().collect()
}

fn filetime_to_local_ymd_hm(ft_u64: u64) -> (u16, u8, u8, u8, u8) {
    let ft = FILETIME {
        dwLowDateTime: (ft_u64 & 0xFFFF_FFFF) as DWORD,
        dwHighDateTime: (ft_u64 >> 32) as DWORD,
    };
    let mut local_ft = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut st = SYSTEMTIME {
        wYear: 1970,
        wMonth: 1,
        wDayOfWeek: 0,
        wDay: 1,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    unsafe {
        if FileTimeToLocalFileTime(&ft, &mut local_ft) != 0
            && FileTimeToSystemTime(&local_ft, &mut st) != 0
        {
            (
                st.wYear,
                st.wMonth as u8,
                st.wDay as u8,
                st.wHour as u8,
                st.wMinute as u8,
            )
        } else {
            (1970, 1, 1, 0, 0)
        }
    }
}

fn local_today() -> (i32, u32, u32) {
    let mut st = SYSTEMTIME {
        wYear: 2026,
        wMonth: 1,
        wDayOfWeek: 0,
        wDay: 1,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    unsafe {
        GetLocalTime(&mut st);
    }
    (st.wYear as i32, st.wMonth as u32, st.wDay as u32)
}

fn copy_text_to_clipboard(hwnd: HWND, text: &str) -> bool {
    let wide = to_wide(text);
    let bytes = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return false;
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if hmem.is_null() {
            CloseClipboard();
            return false;
        }
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        GlobalUnlock(hmem);
        SetClipboardData(CF_UNICODETEXT, hmem);
        CloseClipboard();
        true
    }
}

fn get_clipboard_text(hwnd: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return None;
        }
        let hmem = GetClipboardData(CF_UNICODETEXT);
        if hmem.is_null() {
            CloseClipboard();
            return None;
        }
        let ptr = GlobalLock(hmem) as *const u16;
        if ptr.is_null() {
            CloseClipboard();
            return None;
        }
        let mut len = 0usize;
        while len < 1_048_576 && *ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        let mut text = String::from_utf16_lossy(slice);
        GlobalUnlock(hmem);
        CloseClipboard();
        text.retain(|c| c != '\r' && c != '\n');
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    }
}

// ============================================================================
// Pure Helper Types & Logic (unit-tested)
// ============================================================================

/// Build a Win32 CF_HDROP payload: 20-byte DROPFILES header (pFiles = 20, fWide = 1)
/// followed by NUL-terminated UTF-16LE paths and a final terminating NUL.
fn build_cf_hdrop_bytes(paths: &[&Path]) -> Vec<u8> {
    let mut wide_chars: Vec<u16> = Vec::new();
    for p in paths {
        wide_chars.extend(p.as_os_str().encode_wide());
        wide_chars.push(0);
    }
    wide_chars.push(0); // double-NUL terminator

    let mut out = Vec::with_capacity(20 + wide_chars.len() * 2);
    out.extend_from_slice(&20u32.to_le_bytes()); // pFiles
    out.extend_from_slice(&0i32.to_le_bytes()); // pt.x
    out.extend_from_slice(&0i32.to_le_bytes()); // pt.y
    out.extend_from_slice(&0i32.to_le_bytes()); // fNC
    out.extend_from_slice(&1i32.to_le_bytes()); // fWide = TRUE
    for ch in wide_chars {
        out.extend_from_slice(&ch.to_le_bytes());
    }
    out
}

unsafe fn alloc_hglobal_bytes(bytes: &[u8]) -> HGLOBAL {
    let hmem = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len());
    if hmem.is_null() {
        return null_mut();
    }
    let ptr = GlobalLock(hmem) as *mut u8;
    if ptr.is_null() {
        GlobalFree(hmem);
        return null_mut();
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
    GlobalUnlock(hmem);
    hmem
}

// ============================================================================
// Native OLE Drag-Out (CF_HDROP IDataObject + IDropSource + IEnumFORMATETC)
// ============================================================================
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct GUID {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const IID_IUNKNOWN: GUID = GUID {
    data1: 0x0000_0000,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};
const IID_IENUMFORMATETC: GUID = GUID {
    data1: 0x0000_0103,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};
const IID_IDATAOBJECT: GUID = GUID {
    data1: 0x0000_010E,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};
const IID_IDROPSOURCE: GUID = GUID {
    data1: 0x0000_0121,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const S_OK: i32 = 0;
const S_FALSE: i32 = 1;
const E_NOINTERFACE: i32 = 0x8000_4002_u32 as i32;
const E_POINTER: i32 = 0x8000_4003_u32 as i32;
const E_NOTIMPL: i32 = 0x8000_4001_u32 as i32;
const E_INVALIDARG: i32 = 0x8007_0057_u32 as i32;
const E_OUTOFMEMORY: i32 = 0x8007_000E_u32 as i32;
const DV_E_FORMATETC: i32 = 0x8004_0064_u32 as i32;
const DATA_S_SAMEFORMATETC: i32 = 0x0004_0130_u32 as i32;
const DRAGDROP_S_DROP: i32 = 0x0004_0100_u32 as i32;
const DRAGDROP_S_CANCEL: i32 = 0x0004_0101_u32 as i32;
const DRAGDROP_S_USEDEFAULTCURSORS: i32 = 0x0004_0102_u32 as i32;

const DROPEFFECT_COPY: DWORD = 1;
const DROPEFFECT_MOVE: DWORD = 2;
const DROPEFFECT_LINK: DWORD = 4;
const DVASPECT_CONTENT: DWORD = 1;
const TYMED_HGLOBAL: DWORD = 1;
const DATADIR_GET: DWORD = 1;

#[repr(C)]
#[derive(Clone, Copy)]
struct FORMATETC {
    cfFormat: WORD,
    ptd: *mut core::ffi::c_void,
    dwAspect: DWORD,
    lindex: i32,
    tymed: DWORD,
}

#[repr(C)]
struct STGMEDIUM {
    tymed: DWORD,
    u: HGLOBAL,
    pUnkForRelease: *mut core::ffi::c_void,
}

fn cf_hdrop_formatetc() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP as WORD,
        ptd: null_mut(),
        dwAspect: DVASPECT_CONTENT,
        lindex: -1,
        tymed: TYMED_HGLOBAL,
    }
}

fn is_cf_hdrop_format(fmt: &FORMATETC) -> bool {
    fmt.cfFormat == CF_HDROP as WORD
        && (fmt.dwAspect & DVASPECT_CONTENT) != 0
        && (fmt.tymed & TYMED_HGLOBAL) != 0
}

#[repr(C)]
struct IEnumFORMATETCVtbl {
    QueryInterface: unsafe extern "system" fn(*mut EnumFormatEtcObj, *const GUID, *mut *mut core::ffi::c_void) -> i32,
    AddRef: unsafe extern "system" fn(*mut EnumFormatEtcObj) -> u32,
    Release: unsafe extern "system" fn(*mut EnumFormatEtcObj) -> u32,
    Next: unsafe extern "system" fn(*mut EnumFormatEtcObj, u32, *mut FORMATETC, *mut u32) -> i32,
    Skip: unsafe extern "system" fn(*mut EnumFormatEtcObj, u32) -> i32,
    Reset: unsafe extern "system" fn(*mut EnumFormatEtcObj) -> i32,
    Clone: unsafe extern "system" fn(*mut EnumFormatEtcObj, *mut *mut core::ffi::c_void) -> i32,
}

#[repr(C)]
struct EnumFormatEtcObj {
    lpVtbl: *const IEnumFORMATETCVtbl,
    ref_count: std::sync::atomic::AtomicU32,
    index: std::cell::Cell<usize>,
    fmt: FORMATETC,
}

static ENUM_FORMATETC_VTBL: IEnumFORMATETCVtbl = IEnumFORMATETCVtbl {
    QueryInterface: enum_fmt_qi,
    AddRef: enum_fmt_addref,
    Release: enum_fmt_release,
    Next: enum_fmt_next,
    Skip: enum_fmt_skip,
    Reset: enum_fmt_reset,
    Clone: enum_fmt_clone,
};

unsafe extern "system" fn enum_fmt_qi(
    this: *mut EnumFormatEtcObj,
    riid: *const GUID,
    ppv: *mut *mut core::ffi::c_void,
) -> i32 {
    if ppv.is_null() {
        return E_POINTER;
    }
    *ppv = null_mut();
    if riid.is_null() {
        return E_INVALIDARG;
    }
    let iid = *riid;
    if iid == IID_IUNKNOWN || iid == IID_IENUMFORMATETC {
        *ppv = this as *mut core::ffi::c_void;
        enum_fmt_addref(this);
        S_OK
    } else {
        E_NOINTERFACE
    }
}

unsafe extern "system" fn enum_fmt_addref(this: *mut EnumFormatEtcObj) -> u32 {
    (*this).ref_count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
}

unsafe extern "system" fn enum_fmt_release(this: *mut EnumFormatEtcObj) -> u32 {
    let prev = (*this).ref_count.fetch_sub(1, std::sync::atomic::Ordering::Release);
    if prev == 1 {
        std::sync::atomic::fence(std::sync::atomic::Ordering::Acquire);
        drop(Box::from_raw(this));
        0
    } else {
        prev - 1
    }
}

unsafe extern "system" fn enum_fmt_next(
    this: *mut EnumFormatEtcObj,
    celt: u32,
    rgelt: *mut FORMATETC,
    pcelt_fetched: *mut u32,
) -> i32 {
    if !pcelt_fetched.is_null() {
        *pcelt_fetched = 0;
    }
    if celt == 0 {
        return S_OK;
    }
    if rgelt.is_null() {
        return E_POINTER;
    }
    let idx = (*this).index.get();
    if idx == 0 {
        *rgelt = (*this).fmt;
        (*this).index.set(1);
        if !pcelt_fetched.is_null() {
            *pcelt_fetched = 1;
        }
        if celt == 1 { S_OK } else { S_FALSE }
    } else {
        S_FALSE
    }
}

unsafe extern "system" fn enum_fmt_skip(this: *mut EnumFormatEtcObj, celt: u32) -> i32 {
    let idx = (*this).index.get();
    let new_idx = idx.saturating_add(celt as usize);
    if new_idx <= 1 {
        (*this).index.set(new_idx);
        S_OK
    } else {
        (*this).index.set(1);
        S_FALSE
    }
}

unsafe extern "system" fn enum_fmt_reset(this: *mut EnumFormatEtcObj) -> i32 {
    (*this).index.set(0);
    S_OK
}

unsafe extern "system" fn enum_fmt_clone(
    this: *mut EnumFormatEtcObj,
    ppenum: *mut *mut core::ffi::c_void,
) -> i32 {
    if ppenum.is_null() {
        return E_POINTER;
    }
    let cloned = Box::new(EnumFormatEtcObj {
        lpVtbl: &ENUM_FORMATETC_VTBL,
        ref_count: std::sync::atomic::AtomicU32::new(1),
        index: std::cell::Cell::new((*this).index.get()),
        fmt: (*this).fmt,
    });
    *ppenum = Box::into_raw(cloned) as *mut core::ffi::c_void;
    S_OK
}

#[repr(C)]
struct IDataObjectVtbl {
    QueryInterface: unsafe extern "system" fn(*mut FileDataObject, *const GUID, *mut *mut core::ffi::c_void) -> i32,
    AddRef: unsafe extern "system" fn(*mut FileDataObject) -> u32,
    Release: unsafe extern "system" fn(*mut FileDataObject) -> u32,
    GetData: unsafe extern "system" fn(*mut FileDataObject, *const FORMATETC, *mut STGMEDIUM) -> i32,
    GetDataHere: unsafe extern "system" fn(*mut FileDataObject, *const FORMATETC, *mut STGMEDIUM) -> i32,
    QueryGetData: unsafe extern "system" fn(*mut FileDataObject, *const FORMATETC) -> i32,
    GetCanonicalFormatEtc: unsafe extern "system" fn(*mut FileDataObject, *const FORMATETC, *mut FORMATETC) -> i32,
    SetData: unsafe extern "system" fn(*mut FileDataObject, *const FORMATETC, *mut STGMEDIUM, BOOL) -> i32,
    EnumFormatEtc: unsafe extern "system" fn(*mut FileDataObject, DWORD, *mut *mut core::ffi::c_void) -> i32,
    DAdvise: unsafe extern "system" fn(*mut FileDataObject, *const FORMATETC, DWORD, *mut core::ffi::c_void, *mut DWORD) -> i32,
    DUnadvise: unsafe extern "system" fn(*mut FileDataObject, DWORD) -> i32,
    EnumDAdvise: unsafe extern "system" fn(*mut FileDataObject, *mut *mut core::ffi::c_void) -> i32,
}

#[repr(C)]
struct FileDataObject {
    lpVtbl: *const IDataObjectVtbl,
    ref_count: std::sync::atomic::AtomicU32,
    payload: Vec<u8>,
}

static DATA_OBJECT_VTBL: IDataObjectVtbl = IDataObjectVtbl {
    QueryInterface: data_obj_qi,
    AddRef: data_obj_addref,
    Release: data_obj_release,
    GetData: data_obj_get_data,
    GetDataHere: data_obj_get_data_here,
    QueryGetData: data_obj_query_get_data,
    GetCanonicalFormatEtc: data_obj_get_canonical,
    SetData: data_obj_set_data,
    EnumFormatEtc: data_obj_enum_format_etc,
    DAdvise: data_obj_dadvise,
    DUnadvise: data_obj_dunadvise,
    EnumDAdvise: data_obj_enum_dadvise,
};

unsafe extern "system" fn data_obj_qi(
    this: *mut FileDataObject,
    riid: *const GUID,
    ppv: *mut *mut core::ffi::c_void,
) -> i32 {
    if ppv.is_null() {
        return E_POINTER;
    }
    *ppv = null_mut();
    if riid.is_null() {
        return E_INVALIDARG;
    }
    let iid = *riid;
    if iid == IID_IUNKNOWN || iid == IID_IDATAOBJECT {
        *ppv = this as *mut core::ffi::c_void;
        data_obj_addref(this);
        S_OK
    } else {
        E_NOINTERFACE
    }
}

unsafe extern "system" fn data_obj_addref(this: *mut FileDataObject) -> u32 {
    (*this).ref_count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
}

unsafe extern "system" fn data_obj_release(this: *mut FileDataObject) -> u32 {
    let prev = (*this).ref_count.fetch_sub(1, std::sync::atomic::Ordering::Release);
    if prev == 1 {
        std::sync::atomic::fence(std::sync::atomic::Ordering::Acquire);
        drop(Box::from_raw(this));
        0
    } else {
        prev - 1
    }
}

unsafe extern "system" fn data_obj_get_data(
    this: *mut FileDataObject,
    pformatetc_in: *const FORMATETC,
    pmedium: *mut STGMEDIUM,
) -> i32 {
    if pformatetc_in.is_null() || pmedium.is_null() {
        return E_INVALIDARG;
    }
    if !is_cf_hdrop_format(&*pformatetc_in) {
        return DV_E_FORMATETC;
    }
    let hmem = alloc_hglobal_bytes(&(*this).payload);
    if hmem.is_null() {
        return E_OUTOFMEMORY;
    }
    *pmedium = STGMEDIUM {
        tymed: TYMED_HGLOBAL,
        u: hmem,
        pUnkForRelease: null_mut(),
    };
    S_OK
}

unsafe extern "system" fn data_obj_get_data_here(
    _this: *mut FileDataObject,
    _pformatetc: *const FORMATETC,
    _pmedium: *mut STGMEDIUM,
) -> i32 {
    E_NOTIMPL
}

unsafe extern "system" fn data_obj_query_get_data(
    _this: *mut FileDataObject,
    pformatetc: *const FORMATETC,
) -> i32 {
    if pformatetc.is_null() {
        return E_INVALIDARG;
    }
    if is_cf_hdrop_format(&*pformatetc) {
        S_OK
    } else {
        DV_E_FORMATETC
    }
}

unsafe extern "system" fn data_obj_get_canonical(
    _this: *mut FileDataObject,
    _in: *const FORMATETC,
    out: *mut FORMATETC,
) -> i32 {
    if !out.is_null() {
        (*out).ptd = null_mut();
    }
    DATA_S_SAMEFORMATETC
}

unsafe extern "system" fn data_obj_set_data(
    _this: *mut FileDataObject,
    _pformatetc: *const FORMATETC,
    _pmedium: *mut STGMEDIUM,
    _f_release: BOOL,
) -> i32 {
    E_NOTIMPL
}

unsafe extern "system" fn data_obj_enum_format_etc(
    _this: *mut FileDataObject,
    dw_direction: DWORD,
    ppenum: *mut *mut core::ffi::c_void,
) -> i32 {
    if ppenum.is_null() {
        return E_POINTER;
    }
    *ppenum = null_mut();
    if dw_direction != DATADIR_GET {
        return E_NOTIMPL;
    }
    let en = Box::new(EnumFormatEtcObj {
        lpVtbl: &ENUM_FORMATETC_VTBL,
        ref_count: std::sync::atomic::AtomicU32::new(1),
        index: std::cell::Cell::new(0),
        fmt: cf_hdrop_formatetc(),
    });
    *ppenum = Box::into_raw(en) as *mut core::ffi::c_void;
    S_OK
}

unsafe extern "system" fn data_obj_dadvise(
    _this: *mut FileDataObject,
    _pformatetc: *const FORMATETC,
    _advf: DWORD,
    _p_adv_sink: *mut core::ffi::c_void,
    _pdw_connection: *mut DWORD,
) -> i32 {
    E_NOTIMPL
}

unsafe extern "system" fn data_obj_dunadvise(_this: *mut FileDataObject, _dw_connection: DWORD) -> i32 {
    E_NOTIMPL
}

unsafe extern "system" fn data_obj_enum_dadvise(
    _this: *mut FileDataObject,
    _ppenum: *mut *mut core::ffi::c_void,
) -> i32 {
    E_NOTIMPL
}

#[repr(C)]
struct IDropSourceVtbl {
    QueryInterface: unsafe extern "system" fn(*mut DropSourceObj, *const GUID, *mut *mut core::ffi::c_void) -> i32,
    AddRef: unsafe extern "system" fn(*mut DropSourceObj) -> u32,
    Release: unsafe extern "system" fn(*mut DropSourceObj) -> u32,
    QueryContinueDrag: unsafe extern "system" fn(*mut DropSourceObj, BOOL, DWORD) -> i32,
    GiveFeedback: unsafe extern "system" fn(*mut DropSourceObj, DWORD) -> i32,
}

#[repr(C)]
struct DropSourceObj {
    lpVtbl: *const IDropSourceVtbl,
    ref_count: std::sync::atomic::AtomicU32,
}

static DROP_SOURCE_VTBL: IDropSourceVtbl = IDropSourceVtbl {
    QueryInterface: drop_src_qi,
    AddRef: drop_src_addref,
    Release: drop_src_release,
    QueryContinueDrag: drop_src_query_continue,
    GiveFeedback: drop_src_give_feedback,
};

unsafe extern "system" fn drop_src_qi(
    this: *mut DropSourceObj,
    riid: *const GUID,
    ppv: *mut *mut core::ffi::c_void,
) -> i32 {
    if ppv.is_null() {
        return E_POINTER;
    }
    *ppv = null_mut();
    if riid.is_null() {
        return E_INVALIDARG;
    }
    let iid = *riid;
    if iid == IID_IUNKNOWN || iid == IID_IDROPSOURCE {
        *ppv = this as *mut core::ffi::c_void;
        drop_src_addref(this);
        S_OK
    } else {
        E_NOINTERFACE
    }
}

unsafe extern "system" fn drop_src_addref(this: *mut DropSourceObj) -> u32 {
    (*this).ref_count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
}

unsafe extern "system" fn drop_src_release(this: *mut DropSourceObj) -> u32 {
    let prev = (*this).ref_count.fetch_sub(1, std::sync::atomic::Ordering::Release);
    if prev == 1 {
        std::sync::atomic::fence(std::sync::atomic::Ordering::Acquire);
        drop(Box::from_raw(this));
        0
    } else {
        prev - 1
    }
}

unsafe extern "system" fn drop_src_query_continue(
    _this: *mut DropSourceObj,
    f_escape_pressed: BOOL,
    grf_key_state: DWORD,
) -> i32 {
    if f_escape_pressed != 0 {
        DRAGDROP_S_CANCEL
    } else if (grf_key_state & (MK_LBUTTON as DWORD)) == 0 {
        DRAGDROP_S_DROP
    } else {
        S_OK
    }
}

unsafe extern "system" fn drop_src_give_feedback(
    _this: *mut DropSourceObj,
    _dw_effect: DWORD,
) -> i32 {
    DRAGDROP_S_USEDEFAULTCURSORS
}

unsafe fn start_drag_out(paths: &[PathBuf]) -> (i32, DWORD) {
    if paths.is_empty() {
        return (E_INVALIDARG, 0);
    }
    let refs: Vec<&Path> = paths.iter().map(|p| p.as_path()).collect();
    let payload = build_cf_hdrop_bytes(&refs);
    let data_obj = Box::into_raw(Box::new(FileDataObject {
        lpVtbl: &DATA_OBJECT_VTBL,
        ref_count: std::sync::atomic::AtomicU32::new(1),
        payload,
    }));
    let drop_source = Box::into_raw(Box::new(DropSourceObj {
        lpVtbl: &DROP_SOURCE_VTBL,
        ref_count: std::sync::atomic::AtomicU32::new(1),
    }));
    let mut effect: DWORD = 0;
    let hr = DoDragDrop(
        data_obj as *mut core::ffi::c_void,
        drop_source as *mut core::ffi::c_void,
        DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK,
        &mut effect,
    );
    drop_src_release(drop_source);
    data_obj_release(data_obj);
    (hr, effect)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SortCol {
    Name,
    Date,
    Type,
    Size,
}

impl SortCol {
    fn next(self) -> Self {
        match self {
            SortCol::Name => SortCol::Date,
            SortCol::Date => SortCol::Size,
            SortCol::Size => SortCol::Type,
            SortCol::Type => SortCol::Name,
        }
    }
    fn label(self) -> &'static str {
        match self {
            SortCol::Name => "Nazwa",
            SortCol::Date => "Data",
            SortCol::Size => "Rozmiar",
            SortCol::Type => "Typ",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DateGroup {
    Today,
    Yesterday,
    Older,
}

impl DateGroup {
    fn label(self) -> &'static str {
        match self {
            DateGroup::Today => "Dzisiaj",
            DateGroup::Yesterday => "Wczoraj",
            DateGroup::Older => "Starsze",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileEntry {
    name: String,
    path: PathBuf,
    is_dir: bool,
    size: u64,
    mtime_ft: u64,
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    type_label: String,
    date_str: String,
    size_str: String,
}

impl FileEntry {
    fn day_key(&self) -> u32 {
        (self.year as u32) * 10000 + (self.month as u32) * 100 + (self.day as u32)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct BreadcrumbSegment {
    label: String,
    full_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ListRow {
    Header(DateGroup, usize),
    Item(usize), // index into tab.filtered_entries
}

fn day_key_from_ymd(year: i32, month: u32, day: u32) -> u32 {
    (year.max(0) as u32) * 10000 + month * 100 + day
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn compute_yesterday(year: i32, month: u32, day: u32) -> (i32, u32, u32) {
    if day > 1 {
        (year, month, day - 1)
    } else if month > 1 {
        let pm = month - 1;
        (year, pm, days_in_month(year, pm))
    } else {
        (year - 1, 12, 31)
    }
}

fn classify_group(file_day_key: u32, today_key: u32, yesterday_key: u32) -> DateGroup {
    if file_day_key == today_key {
        DateGroup::Today
    } else if file_day_key == yesterday_key {
        DateGroup::Yesterday
    } else {
        DateGroup::Older
    }
}

fn format_size(bytes: u64, is_dir: bool) -> String {
    if is_dir {
        return String::new();
    }
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{} B", bytes)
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

fn format_date(year: u16, month: u8, day: u8, hour: u8, minute: u8) -> String {
    format!(
        "{:02}.{:02}.{:04} {:02}:{:02}",
        day, month, year, hour, minute
    )
}

fn file_type_label(name: &str, is_dir: bool) -> String {
    if is_dir {
        return "Folder".to_string();
    }
    if let Some(pos) = name.rfind('.') {
        if pos > 0 && pos + 1 < name.len() {
            let ext = name[pos + 1..].to_ascii_uppercase();
            return format!("Plik {}", ext);
        }
    }
    "Plik".to_string()
}

fn is_archive_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".zip")
        || lower.ends_with(".tar")
        || lower.ends_with(".tar.gz")
        || lower.ends_with(".tgz")
        || lower.ends_with(".7z")
        || lower.ends_with(".gz")
        || lower.ends_with(".rar")
}

fn is_zip_name(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".zip")
}

fn validate_windows_filename(input: &str) -> Result<String, &'static str> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Nazwa nie może być pusta");
    }
    if trimmed == "." || trimmed == ".." {
        return Err("Nieprawidłowa nazwa pliku");
    }
    if trimmed.ends_with('.') || trimmed.ends_with(' ') {
        return Err("Nazwa nie może kończyć się kropką ani spacją");
    }
    for ch in trimmed.chars() {
        if (ch as u32) < 0x20 {
            return Err("Nazwa zawiera znaki sterujące");
        }
        if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            return Err("Nazwa zawiera niedozwolone znaki: < > : \" / \\ | ? *");
        }
    }
    let stem = trimmed.split('.').next().unwrap_or(trimmed).to_ascii_uppercase();
    let is_reserved = matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    );
    if is_reserved {
        return Err("Zarezerwowana nazwa urządzenia Windows");
    }
    Ok(trimmed.to_string())
}

fn split_name_ext(name: &str, is_dir: bool) -> (&str, &str) {
    if is_dir {
        return (name, "");
    }
    if let Some(pos) = name.rfind('.') {
        if pos > 0 && pos + 1 < name.len() {
            return (&name[..pos], &name[pos..]);
        }
    }
    (name, "")
}

fn generate_copy_name(
    original: &str,
    is_dir: bool,
    force_suffix: bool,
    exists: impl Fn(&str) -> bool,
) -> String {
    if !force_suffix && !exists(original) {
        return original.to_string();
    }
    let (stem, ext) = split_name_ext(original, is_dir);
    let first = format!("{} (copy){}", stem, ext);
    if !exists(&first) {
        return first;
    }
    let mut n = 2usize;
    loop {
        let candidate = format!("{} (copy {}){}", stem, n, ext);
        if !exists(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

fn copy_recursive(src: &Path, dst: &Path, is_dir: bool) -> std::io::Result<()> {
    if is_dir {
        if dst.starts_with(src) && dst != src {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Nie można skopiować folderu do samego siebie",
            ));
        }
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            let child_src = entry.path();
            let child_dst = dst.join(entry.file_name());
            let child_is_dir = entry.file_type()?.is_dir();
            copy_recursive(&child_src, &child_dst, child_is_dir)?;
        }
        Ok(())
    } else {
        fs::copy(src, dst)?;
        Ok(())
    }
}

fn move_path_with_fallback(src: &Path, dst: &Path, is_dir: bool) -> std::io::Result<()> {
    if is_dir && dst.starts_with(src) && dst != src {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Nie można przenieść folderu do samego siebie",
        ));
    }
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    copy_recursive(src, dst, is_dir)?;
    if is_dir {
        fs::remove_dir_all(src)
    } else {
        fs::remove_file(src)
    }
}

fn parse_breadcrumbs(path: &str) -> Vec<BreadcrumbSegment> {
    let normalized = path.replace('/', "\\");
    let trimmed = normalized.trim_end_matches('\\');
    if trimmed.is_empty() {
        return vec![];
    }

    let mut segments = Vec::new();
    let parts: Vec<&str> = trimmed.split('\\').filter(|s| !s.is_empty()).collect();
    let mut acc = String::new();

    for (i, part) in parts.iter().enumerate() {
        if i == 0 && part.len() == 2 && part.as_bytes()[1] == b':' {
            acc = format!("{}\\", part);
            segments.push(BreadcrumbSegment {
                label: acc.clone(),
                full_path: acc.clone(),
            });
        } else {
            if !acc.is_empty() && !acc.ends_with('\\') {
                acc.push('\\');
            }
            acc.push_str(part);
            segments.push(BreadcrumbSegment {
                label: (*part).to_string(),
                full_path: acc.clone(),
            });
        }
    }
    segments
}

fn sort_entries(entries: &mut [FileEntry], col: SortCol, asc: bool) {
    entries.sort_by(|a, b| {
        // Folders always come first
        match (a.is_dir, b.is_dir) {
            (true, false) => return std::cmp::Ordering::Less,
            (false, true) => return std::cmp::Ordering::Greater,
            _ => {}
        }
        let ord = match col {
            SortCol::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortCol::Date => a.mtime_ft.cmp(&b.mtime_ft),
            SortCol::Size => a.size.cmp(&b.size),
            SortCol::Type => a
                .type_label
                .to_lowercase()
                .cmp(&b.type_label.to_lowercase())
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        };
        if asc {
            ord
        } else {
            ord.reverse()
        }
    });
}

fn build_display_rows(entries: &[FileEntry], today: (i32, u32, u32)) -> Vec<ListRow> {
    let today_key = day_key_from_ymd(today.0, today.1, today.2);
    let yest = compute_yesterday(today.0, today.1, today.2);
    let yesterday_key = day_key_from_ymd(yest.0, yest.1, yest.2);

    let mut today_idx = Vec::new();
    let mut yest_idx = Vec::new();
    let mut older_idx = Vec::new();

    for (i, entry) in entries.iter().enumerate() {
        match classify_group(entry.day_key(), today_key, yesterday_key) {
            DateGroup::Today => today_idx.push(i),
            DateGroup::Yesterday => yest_idx.push(i),
            DateGroup::Older => older_idx.push(i),
        }
    }

    let mut rows = Vec::with_capacity(entries.len() + 3);
    for (group, list) in [
        (DateGroup::Today, today_idx),
        (DateGroup::Yesterday, yest_idx),
        (DateGroup::Older, older_idx),
    ] {
        if !list.is_empty() {
            rows.push(ListRow::Header(group, list.len()));
            for idx in list {
                rows.push(ListRow::Item(idx));
            }
        }
    }
    rows
}

fn status_text(count: usize, selected: Option<&FileEntry>) -> String {
    match selected {
        Some(entry) => {
            let sz = if entry.is_dir {
                "Folder".to_string()
            } else {
                format_size(entry.size, false)
            };
            format!("Elementy: {} | wybrano: {} ({})", count, entry.name, sz)
        }
        None => format!("Elementy: {}", count),
    }
}

fn folder_title(path: &Path) -> String {
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        if !name.is_empty() {
            return name.to_string();
        }
    }
    let s = path.to_string_lossy().to_string();
    if s.is_empty() {
        "Ten komputer".to_string()
    } else {
        s
    }
}

// ============================================================================
// Sidebar Places & Drives
// ============================================================================
fn format_gb_pl(bytes: u64) -> String {
    let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    format!("{:.1} GB", gb).replace('.', ",")
}

fn has_real_app_icon_ext(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".exe")
        || lower.ends_with(".ico")
        || lower.ends_with(".lnk")
        || lower.ends_with(".scr")
        || lower.ends_with(".cpl")
}

fn load_real_path_icon(path: &Path, large: bool) -> HICON {
    let mut sfi = SHFILEINFOW {
        hIcon: null_mut(),
        iIcon: 0,
        dwAttributes: 0,
        szDisplayName: [0; 260],
        szTypeName: [0; 80],
    };
    let pw = to_wide(&path.to_string_lossy());
    let size_flag = if large { SHGFI_LARGEICON } else { SHGFI_SMALLICON };
    let res = unsafe {
        SHGetFileInfoW(
            pw.as_ptr(),
            0,
            &mut sfi,
            std::mem::size_of::<SHFILEINFOW>() as UINT,
            SHGFI_ICON | size_flag,
        )
    };
    if res != 0 {
        sfi.hIcon
    } else {
        null_mut()
    }
}

fn load_dll_icon(dll_path: &str, index: i32) -> (HICON, HICON) {
    let pw = to_wide(dll_path);
    let mut h_lg: HICON = null_mut();
    let mut h_sm: HICON = null_mut();
    let got = unsafe { ExtractIconExW(pw.as_ptr(), index, &mut h_lg, &mut h_sm, 1) };
    if got > 0 {
        (h_sm, h_lg)
    } else {
        (null_mut(), null_mut())
    }
}

#[derive(Clone)]
struct SidebarItem {
    label: String,
    path: PathBuf,
    is_drive: bool,
    is_custom_pin: bool,
    free_bytes: u64,
    total_bytes: u64,
    icon_sm: HICON,
    icon_lg: HICON,
}

const FILES_PINS_PATH: &str = r"C:\Users\v3nn7\.config\ferris-bar\files-pins.txt";
const FERRIS_OPENWITH_EXE: &str = r"C:\Users\v3nn7\.config\ferris-bar\ferris-openwith.exe";
const FERRIS_SH_EXE: &str = r"C:\Users\v3nn7\.config\ferris-bar\ferris-sh.exe";

fn parse_pins_txt(content: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for raw in content.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let key = trimmed.to_lowercase();
        if !seen.contains(&key) {
            seen.push(key);
            out.push(PathBuf::from(trimmed));
        }
    }
    out
}

fn serialize_pins_txt(pins: &[PathBuf]) -> String {
    let mut s = String::new();
    for p in pins {
        s.push_str(&p.to_string_lossy());
        s.push_str("\r\n");
    }
    s
}

fn load_custom_pins() -> Vec<PathBuf> {
    match fs::read_to_string(FILES_PINS_PATH) {
        Ok(content) => parse_pins_txt(&content),
        Err(_) => Vec::new(),
    }
}

fn save_custom_pins(pins: &[PathBuf]) {
    let data = serialize_pins_txt(pins);
    if let Some(parent) = Path::new(FILES_PINS_PATH).parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(FILES_PINS_PATH, data);
}

fn pin_display_label(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

#[derive(Clone)]
struct RecentItem {
    name: String,
    path: PathBuf,
    parent_label: String,
    date_str: String,
    size_str: String,
    mtime_ft: u64,
}

fn load_recent_files() -> Vec<RecentItem> {
    let home = env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".to_string());
    let hp = PathBuf::from(home);
    let dirs = [
        ("Pobrane", hp.join("Downloads")),
        ("Pulpit", hp.join("Desktop")),
        ("Dokumenty", hp.join("Documents")),
    ];
    let mut items = Vec::new();
    for (label, dir) in dirs {
        if let Ok(rd) = fs::read_dir(&dir) {
            for ent in rd.flatten().take(40) {
                let meta = match ent.metadata() {
                    Ok(m) if !m.is_dir() => m,
                    _ => continue,
                };
                let name = ent.file_name().to_string_lossy().to_string();
                let mtime_ft = meta.last_write_time();
                let (y, m, d, hh, mm) = filetime_to_local_ymd_hm(mtime_ft);
                items.push(RecentItem {
                    name,
                    path: ent.path(),
                    parent_label: label.to_string(),
                    date_str: format_date(y, m, d, hh, mm),
                    size_str: format_size(meta.file_size(), false),
                    mtime_ft,
                });
            }
        }
    }
    items.sort_by(|a, b| b.mtime_ft.cmp(&a.mtime_ft));
    items.truncate(8);
    items
}

fn load_sidebar_items() -> (Vec<SidebarItem>, Vec<SidebarItem>) {
    let home = env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".to_string());
    let home_path = PathBuf::from(&home);

    let candidates = [
        ("Home", home_path.clone()),
        ("Pulpit", home_path.join("Desktop")),
        ("Pobrane", home_path.join("Downloads")),
        ("Dokumenty", home_path.join("Documents")),
        ("Obrazy", home_path.join("Pictures")),
        ("Muzyka", home_path.join("Music")),
        ("Wideo", home_path.join("Videos")),
        ("FerrisBar", home_path.join(".config").join("ferris-bar")),
    ];

    let mut places: Vec<SidebarItem> = candidates
        .into_iter()
        .map(|(label, path)| {
            let (icon_sm, icon_lg) = if label == "Home" {
                let (sm, lg) = load_dll_icon(r"C:\Windows\System32\shell32.dll", 43);
                if sm.is_null() && lg.is_null() {
                    (load_real_path_icon(&path, false), load_real_path_icon(&path, true))
                } else {
                    (sm, lg)
                }
            } else {
                (load_real_path_icon(&path, false), load_real_path_icon(&path, true))
            };
            SidebarItem {
                label: label.to_string(),
                path,
                is_drive: false,
                is_custom_pin: false,
                free_bytes: 0,
                total_bytes: 0,
                icon_sm,
                icon_lg,
            }
        })
        .collect();

    for pin_path in load_custom_pins() {
        let pin_lower = pin_path.to_string_lossy().to_lowercase();
        if places
            .iter()
            .any(|p| p.path.to_string_lossy().to_lowercase() == pin_lower)
        {
            continue;
        }
        let label = pin_display_label(&pin_path);
        let icon_sm = load_real_path_icon(&pin_path, false);
        let icon_lg = load_real_path_icon(&pin_path, true);
        places.push(SidebarItem {
            label,
            path: pin_path,
            is_drive: false,
            is_custom_pin: true,
            free_bytes: 0,
            total_bytes: 0,
            icon_sm,
            icon_lg,
        });
    }

    let mut drives = Vec::new();
    let mask = unsafe { GetLogicalDrives() };
    for i in 0..26u32 {
        if (mask & (1 << i)) != 0 {
            let letter = (b'A' + i as u8) as char;
            let root = format!("{}:\\", letter);
            let root_w = to_wide(&root);
            let mut vol_name = [0u16; 64];
            let ok = unsafe {
                GetVolumeInformationW(
                    root_w.as_ptr(),
                    vol_name.as_mut_ptr(),
                    vol_name.len() as DWORD,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    0,
                )
            };
            let label = if ok != 0 {
                let len = vol_name.iter().position(|&c| c == 0).unwrap_or(0);
                let name = std::ffi::OsString::from_wide(&vol_name[..len])
                    .to_string_lossy()
                    .trim()
                    .to_string();
                if name.is_empty() {
                    format!("Dysk lokalny ({}:)", letter)
                } else {
                    format!("{} ({}:)", name, letter)
                }
            } else {
                format!("{}:\\", letter)
            };
            let mut free_avail: u64 = 0;
            let mut total_bytes: u64 = 0;
            let mut total_free: u64 = 0;
            unsafe {
                GetDiskFreeSpaceExW(
                    root_w.as_ptr(),
                    &mut free_avail,
                    &mut total_bytes,
                    &mut total_free,
                );
            }
            let drv_path = PathBuf::from(&root);
            let icon_sm = load_real_path_icon(&drv_path, false);
            let icon_lg = load_real_path_icon(&drv_path, true);
            drives.push(SidebarItem {
                label,
                path: drv_path,
                is_drive: true,
                is_custom_pin: false,
                free_bytes: free_avail,
                total_bytes,
                icon_sm,
                icon_lg,
            });
        }
    }

    (places, drives)
}

// ============================================================================
// Tab & App State
// ============================================================================
#[derive(Clone, Copy, PartialEq, Eq)]
enum FocusTarget {
    FileList,
    Search,
    AddressBar,
    NewFolder,
    Rename,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClipboardOp {
    Copy,
    Cut,
}

#[derive(Clone, Debug)]
struct FileClipboard {
    op: ClipboardOp,
    path: PathBuf,
    name: String,
    is_dir: bool,
    items: Vec<(PathBuf, String, bool)>,
}

impl FileClipboard {
    fn contains_path(&self, path: &Path) -> bool {
        self.path == path || self.items.iter().any(|(p, _, _)| p == path)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ContextAction {
    Open,
    OpenInNewTab,
    OpenWith,
    PinToSidebar,
    UnpinFromSidebar,
    Rename,
    Copy,
    CopyPath,
    Cut,
    Paste,
    Zip,
    Unzip,
    Delete,
    TerminalHere,
    Properties,
}

struct ContextMenuState {
    x: i32,
    y: i32,
    target_idx: Option<usize>,
    sidebar_place_idx: Option<usize>,
}

#[derive(Clone, PartialEq, Eq)]
enum HitRegion {
    None,
    Tab(usize),
    TabClose(usize),
    TabAdd,
    NavBack,
    NavForward,
    NavUp,
    NavRefresh,
    Breadcrumb(usize),
    AddressBarEmpty,
    SearchBox,
    CmdNew,
    CmdCut,
    CmdCopy,
    CmdPaste,
    CmdRename,
    CmdDelete,
    CmdZip,
    CmdUnzip,
    CmdSort,
    CmdTerminal,
    SidebarPlace(usize),
    SidebarDrive(usize),
    SidebarTag(usize),
    SbSecPinned,
    SbSecDrives,
    SbSecTags,
    HomeSecQuick,
    HomeSecDrives,
    HomeSecRecent,
    HomeQuickCard(usize),
    HomeDriveCard(usize),
    HomeRecentFile(usize),
    ColHeader(SortCol),
    Row(usize), // index into tab.filtered_entries
    ContextMenuBg,
    ContextItem(ContextAction),
    WinMin,
    WinMax,
    WinClose,
}

struct HitRect {
    rect: RECT,
    region: HitRegion,
}

struct TabState {
    path: PathBuf,
    is_home: bool,
    history: Vec<PathBuf>,
    history_pos: usize,
    entries: Vec<FileEntry>,
    filtered_entries: Vec<FileEntry>,
    rows: Vec<ListRow>,
    selected_idx: Option<usize>, // index into filtered_entries
    selected_indices: std::collections::BTreeSet<usize>,
    selection_anchor: Option<usize>,
    scroll_y: i32,
    search: String,
    sort_col: SortCol,
    sort_asc: bool,
    load_error: Option<String>,
}

struct FindHandle(HANDLE);

impl Drop for FindHandle {
    fn drop(&mut self) {
        if self.0 != INVALID_HANDLE_VALUE && !self.0.is_null() {
            unsafe {
                FindClose(self.0);
            }
        }
    }
}

fn dir_search_pattern_wide(dir: &Path) -> Vec<u16> {
    let mut wide: Vec<u16> = dir.as_os_str().encode_wide().collect();
    if let Some(&last) = wide.last() {
        if last != b'\\' as u16 && last != b'/' as u16 {
            wide.push(b'\\' as u16);
        }
    }
    wide.push(b'*' as u16);
    wide.push(0);
    wide
}

fn cfilename_slice(buf: &[u16; 260]) -> &[u16] {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    &buf[..len]
}

fn is_dot_or_dotdot(name: &[u16]) -> bool {
    (name.len() == 1 && name[0] == b'.' as u16)
        || (name.len() == 2 && name[0] == b'.' as u16 && name[1] == b'.' as u16)
}

fn read_dir_fast(dir: &Path) -> std::io::Result<Vec<FileEntry>> {
    let pattern = dir_search_pattern_wide(dir);
    let mut data = unsafe { std::mem::zeroed::<WIN32_FIND_DATAW>() };
    let handle = unsafe {
        FindFirstFileExW(
            pattern.as_ptr(),
            FIND_EX_INFO_BASIC,
            &mut data,
            FIND_EX_SEARCH_NAME_MATCH,
            null(),
            FIND_FIRST_EX_LARGE_FETCH,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        let err = unsafe { GetLastError() };
        if err == ERROR_FILE_NOT_FOUND || err == ERROR_NO_MORE_FILES {
            return Ok(Vec::new());
        }
        return Err(std::io::Error::from_raw_os_error(err as i32));
    }
    let _guard = FindHandle(handle);

    let mut entries = Vec::new();
    loop {
        let name_slice = cfilename_slice(&data.cFileName);
        if !is_dot_or_dotdot(name_slice) {
            let os_name = std::ffi::OsString::from_wide(name_slice);
            let path = dir.join(&os_name);
            let name = os_name.to_string_lossy().into_owned();
            let is_dir = (data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0;
            let size = if is_dir {
                0
            } else {
                ((data.nFileSizeHigh as u64) << 32) | (data.nFileSizeLow as u64)
            };
            let mtime_ft = ((data.ftLastWriteTime.dwHighDateTime as u64) << 32)
                | (data.ftLastWriteTime.dwLowDateTime as u64);
            let (year, month, day, hour, minute) = filetime_to_local_ymd_hm(mtime_ft);
            let type_label = file_type_label(&name, is_dir);
            let date_str = format_date(year, month, day, hour, minute);
            let size_str = format_size(size, is_dir);
            entries.push(FileEntry {
                name,
                path,
                is_dir,
                size,
                mtime_ft,
                year,
                month,
                day,
                hour,
                minute,
                type_label,
                date_str,
                size_str,
            });
        }

        if unsafe { FindNextFileW(handle, &mut data) } == 0 {
            break;
        }
    }

    Ok(entries)
}

impl TabState {
    fn new(path: PathBuf) -> Self {
        let mut t = Self {
            path: path.clone(),
            is_home: false,
            history: vec![path],
            history_pos: 0,
            entries: Vec::new(),
            filtered_entries: Vec::new(),
            rows: Vec::new(),
            selected_idx: None,
            selected_indices: std::collections::BTreeSet::new(),
            selection_anchor: None,
            scroll_y: 0,
            search: String::new(),
            sort_col: SortCol::Name,
            sort_asc: true,
            load_error: None,
        };
        t.reload();
        t
    }

    fn navigate(&mut self, new_path: PathBuf, push_history: bool) {
        if !new_path.exists() {
            return;
        }
        self.is_home = false;
        self.path = new_path.clone();
        self.search.clear();
        self.scroll_y = 0;
        self.clear_selection();
        if push_history {
            self.history.truncate(self.history_pos + 1);
            self.history.push(new_path);
            self.history_pos = self.history.len() - 1;
        }
        self.reload();
    }

    fn reload(&mut self) {
        let prev_name = self
            .selected_idx
            .and_then(|i| self.filtered_entries.get(i))
            .map(|e| e.name.clone());

        self.entries.clear();
        self.load_error = None;

        match read_dir_fast(&self.path) {
            Ok(entries) => {
                self.entries = entries;
            }
            Err(err) => {
                self.load_error = Some(format!("Brak dostępu: {}", err));
            }
        }

        self.apply_filter_and_sort(prev_name.as_deref());
    }

    fn apply_filter_and_sort(&mut self, keep_name: Option<&str>) {
        let q = self.search.trim().to_lowercase();
        let mut list: Vec<FileEntry> = if q.is_empty() {
            self.entries.clone()
        } else {
            self.entries
                .iter()
                .filter(|e| e.name.to_lowercase().contains(&q))
                .cloned()
                .collect()
        };
        sort_entries(&mut list, self.sort_col, self.sort_asc);
        self.rows = build_display_rows(&list, local_today());
        self.selected_indices.clear();
        self.selection_anchor = None;
        self.selected_idx = keep_name
            .and_then(|n| list.iter().position(|e| e.name == n))
            .or_else(|| if list.is_empty() { None } else { Some(0) });
        self.filtered_entries = list;
    }

    fn is_selected(&self, idx: usize) -> bool {
        if self.selected_indices.is_empty() {
            self.selected_idx == Some(idx)
        } else {
            self.selected_indices.contains(&idx)
        }
    }

    fn select_only(&mut self, idx: usize) {
        self.selected_indices.clear();
        if idx < self.filtered_entries.len() {
            self.selected_indices.insert(idx);
            self.selected_idx = Some(idx);
            self.selection_anchor = Some(idx);
        } else {
            self.selected_idx = None;
            self.selection_anchor = None;
        }
    }

    fn toggle_select(&mut self, idx: usize) {
        if idx >= self.filtered_entries.len() {
            return;
        }
        if self.selected_indices.is_empty() {
            if let Some(prev) = self.selected_idx {
                if prev < self.filtered_entries.len() {
                    self.selected_indices.insert(prev);
                }
            }
        }
        if self.selected_indices.contains(&idx) {
            self.selected_indices.remove(&idx);
            if self.selected_idx == Some(idx) {
                self.selected_idx = self.selected_indices.iter().next_back().copied();
            }
        } else {
            self.selected_indices.insert(idx);
            self.selected_idx = Some(idx);
        }
        self.selection_anchor = Some(idx);
    }

    fn select_range(&mut self, idx: usize) {
        let len = self.filtered_entries.len();
        if len == 0 || idx >= len {
            return;
        }
        let anchor = self
            .selection_anchor
            .unwrap_or_else(|| self.selected_idx.unwrap_or(idx))
            .min(len - 1);
        let (lo, hi) = if anchor <= idx {
            (anchor, idx)
        } else {
            (idx, anchor)
        };
        self.selected_indices.clear();
        for i in lo..=hi {
            self.selected_indices.insert(i);
        }
        self.selected_idx = Some(idx);
        self.selection_anchor = Some(anchor);
    }

    fn clear_selection(&mut self) {
        self.selected_indices.clear();
        self.selected_idx = None;
        self.selection_anchor = None;
    }

    fn select_all(&mut self) {
        self.selected_indices.clear();
        let len = self.filtered_entries.len();
        if len == 0 {
            self.selected_idx = None;
            self.selection_anchor = None;
            return;
        }
        for i in 0..len {
            self.selected_indices.insert(i);
        }
        self.selected_idx = Some(self.selected_idx.unwrap_or(0).min(len - 1));
        self.selection_anchor = Some(0);
    }

    fn selected_entries(&self) -> Vec<&FileEntry> {
        if !self.selected_indices.is_empty() {
            self.selected_indices
                .iter()
                .filter_map(|&i| self.filtered_entries.get(i))
                .collect()
        } else if let Some(i) = self.selected_idx {
            self.filtered_entries.get(i).into_iter().collect()
        } else {
            Vec::new()
        }
    }

    fn selected_entry(&self) -> Option<&FileEntry> {
        self.selected_idx
            .and_then(|i| self.filtered_entries.get(i))
    }

    fn can_back(&self) -> bool {
        self.history_pos > 0
    }

    fn can_forward(&self) -> bool {
        self.history_pos + 1 < self.history.len()
    }

    fn go_back(&mut self) {
        if self.can_back() {
            self.history_pos -= 1;
            let p = self.history[self.history_pos].clone();
            self.navigate(p, false);
        }
    }

    fn go_forward(&mut self) {
        if self.can_forward() {
            self.history_pos += 1;
            let p = self.history[self.history_pos].clone();
            self.navigate(p, false);
        }
    }

    fn go_up(&mut self) {
        if let Some(parent) = self.path.parent() {
            let p = parent.to_path_buf();
            if p != self.path {
                self.navigate(p, true);
            }
        }
    }
}

struct AppState {
    hwnd: HWND,
    dpi: u32,
    width: i32,
    height: i32,
    tabs: Vec<TabState>,
    active_tab: usize,
    places: Vec<SidebarItem>,
    drives: Vec<SidebarItem>,
    recent_files: Vec<RecentItem>,
    sb_pinned_open: bool,
    sb_drives_open: bool,
    sb_tags_open: bool,
    home_quick_open: bool,
    home_drives_open: bool,
    home_recent_open: bool,
    focus: FocusTarget,
    last_row_click: Option<(usize, std::time::Instant)>,
    drag_pending: Option<(usize, i32, i32)>,
    collapse_selection_on_up: Option<usize>,
    ole_initialized: bool,
    text_sel_all: bool,
    address_input: String,
    new_folder_input: String,
    rename_input: String,
    rename_target_path: Option<PathBuf>,
    rename_original_name: String,
    rename_error: Option<String>,
    clipboard: Option<FileClipboard>,
    context_menu: Option<ContextMenuState>,
    hover: HitRegion,
    hit_rects: Vec<HitRect>,
    status_msg: Option<String>,
    icon_cache: HashMap<String, HICON>,
    real_icon_cache: std::sync::Arc<std::sync::Mutex<RealIconCache>>,
    icon_tx: Option<std::sync::mpsc::Sender<Vec<PathBuf>>>,
    app_icon: HICON,
    recycle_icon_lg: HICON,
    // Fonts (recreated on DPI change)
    font_reg: HFONT,
    font_semi: HFONT,
    font_bold: HFONT,
    font_small: HFONT,
    font_icon: HFONT,
    font_icon_sm: HFONT,
    // Cached GDI double-buffer (rebuilt only on WM_SIZE / size mismatch)
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    mem_old_bmp: HGDIOBJ,
    mem_w: i32,
    mem_h: i32,
    // Mouse leave tracking
    tracking_mouse: bool,
    // Max scroll cache for clamping
    max_scroll: i32,
    list_viewport_h: i32,
}

const FERRIS_NOTE_EXE: &str = r"C:\Users\v3nn7\.config\ferris-bar\ferris-note.exe";
const FERRIS_VIEW_EXE: &str = r"C:\Users\v3nn7\.config\ferris-bar\ferris-view.exe";
const FERRIS_PLAY_EXE: &str = r"C:\Users\v3nn7\.config\ferris-bar\ferris-play.exe";

fn preferred_app_for_file(path: &Path) -> Option<&'static str> {
    let file_name = path.file_name()?.to_string_lossy();
    let lower_name = file_name.to_ascii_lowercase();
    if matches!(lower_name.as_str(), "license" | "codeowners") {
        return Some(FERRIS_NOTE_EXE);
    }
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    match ext.as_str() {
        "md" | "txt" | "rs" | "cs" | "json" | "toml" | "yaml" | "yml" | "ini" | "sql" | "log"
        | "ps1" | "bat" | "sh" | "xml" | "csv" => Some(FERRIS_NOTE_EXE),
        "png" | "jpg" | "jpeg" | "bmp" | "gif" | "tif" | "tiff" => Some(FERRIS_VIEW_EXE),
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "m4v" | "wmv" => Some(FERRIS_PLAY_EXE),
        _ => None,
    }
}

fn open_file_with_routing(hwnd: HWND, path: &Path, working_dir: Option<&Path>) {
    if let Some(app_exe) = preferred_app_for_file(path) {
        if Path::new(app_exe).is_file() {
            let mut cmd = Command::new(app_exe);
            cmd.arg(path);
            if let Some(dir) = working_dir {
                cmd.current_dir(dir);
            }
            if cmd.spawn().is_ok() {
                return;
            }
        }
    }
    let op = to_wide("open");
    let file = to_wide(&path.to_string_lossy());
    let dir_wide = working_dir.map(|d| to_wide(&d.to_string_lossy()));
    let dir_ptr = dir_wide.as_ref().map(|v| v.as_ptr()).unwrap_or(null());
    unsafe {
        ShellExecuteW(hwnd, op.as_ptr(), file.as_ptr(), null(), dir_ptr, SW_SHOW);
    }
}

impl AppState {
    fn new(hwnd: HWND, initial_path: PathBuf) -> Self {
        let dpi = unsafe {
            let d = GetDpiForWindow(hwnd);
            if d == 0 {
                96
            } else {
                d
            }
        };
        let (width, height) = unsafe {
            let mut rc = RECT::default();
            if GetClientRect(hwnd, &mut rc) != 0 && rc.width() > 0 && rc.height() > 0 {
                (rc.width(), rc.height())
            } else {
                (1180, 760)
            }
        };
        let (places, drives) = load_sidebar_items();
        let recent_files = load_recent_files();
        let mut tab = TabState::new(initial_path);
        tab.is_home = env::args().nth(1).is_none();
        let real_icon_cache = std::sync::Arc::new(std::sync::Mutex::new(RealIconCache::new()));
        let (tx, rx) = std::sync::mpsc::channel::<Vec<PathBuf>>();
        let worker_cache = std::sync::Arc::clone(&real_icon_cache);
        let hwnd_usize = hwnd as usize;
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED);
            }
            while let Ok(batch) = rx.recv() {
                let mut resolved_since_notify = 0usize;
                for path in batch {
                    let key = path.to_string_lossy().to_lowercase();
                    {
                        if let Ok(guard) = worker_cache.lock() {
                            if guard.contains_key(&key) {
                                continue;
                            }
                        }
                    }
                    let hicon = load_real_path_icon(&path, false);
                    if let Ok(mut guard) = worker_cache.lock() {
                        guard.insert(key, hicon as usize);
                    }
                    resolved_since_notify += 1;
                    if resolved_since_notify >= 6 {
                        resolved_since_notify = 0;
                        unsafe {
                            PostMessageW(hwnd_usize as HWND, WM_APP_ICON_READY, 0, 0);
                        }
                    }
                }
                if resolved_since_notify > 0 {
                    unsafe {
                        PostMessageW(hwnd_usize as HWND, WM_APP_ICON_READY, 0, 0);
                    }
                }
            }
            unsafe {
                CoUninitialize();
            }
        });

        let mut app = Self {
            hwnd,
            dpi,
            width,
            height,
            tabs: vec![tab],
            active_tab: 0,
            places,
            drives,
            recent_files,
            sb_pinned_open: true,
            sb_drives_open: true,
            sb_tags_open: true,
            home_quick_open: true,
            home_drives_open: true,
            home_recent_open: true,
            focus: FocusTarget::FileList,
            last_row_click: None,
            drag_pending: None,
            collapse_selection_on_up: None,
            ole_initialized: false,
            text_sel_all: false,
            address_input: String::new(),
            new_folder_input: String::new(),
            rename_input: String::new(),
            rename_target_path: None,
            rename_original_name: String::new(),
            rename_error: None,
            clipboard: None,
            context_menu: None,
            hover: HitRegion::None,
            hit_rects: Vec::new(),
            status_msg: None,
            icon_cache: HashMap::new(),
            real_icon_cache,
            icon_tx: Some(tx),
            app_icon: null_mut(),
            recycle_icon_lg: {
                let (sm, lg) = load_dll_icon(r"C:\Windows\System32\imageres.dll", 50);
                if !sm.is_null() {
                    unsafe { DestroyIcon(sm); }
                }
                if !lg.is_null() {
                    lg
                } else {
                    let (sm2, lg2) = load_dll_icon(r"C:\Windows\System32\shell32.dll", 31);
                    if !sm2.is_null() {
                        unsafe { DestroyIcon(sm2); }
                    }
                    lg2
                }
            },
            font_reg: null_mut(),
            font_semi: null_mut(),
            font_bold: null_mut(),
            font_small: null_mut(),
            font_icon: null_mut(),
            font_icon_sm: null_mut(),
            mem_dc: null_mut(),
            mem_bmp: null_mut(),
            mem_old_bmp: null_mut(),
            mem_w: 0,
            mem_h: 0,
            tracking_mouse: false,
            max_scroll: 0,
            list_viewport_h: 0,
        };
        app.recreate_fonts();
            app.app_icon = unsafe { create_app_icon() };
        if !app.app_icon.is_null() {
            unsafe {
                SendMessageW(hwnd, WM_SETICON, ICON_SMALL, app.app_icon as LPARAM);
                SendMessageW(hwnd, WM_SETICON, ICON_BIG, app.app_icon as LPARAM);
            }
        }
        // Queue any initial real app icons (recent files + initial tab)
        app.queue_real_icons_for_recent();
        app.queue_real_icons_for_active_tab();
        app
    }

    fn s(&self, px: i32) -> i32 {
        (px * self.dpi as i32 + 48) / 96
    }

    fn recreate_fonts(&mut self) {
        unsafe {
            for f in [
                &mut self.font_reg,
                &mut self.font_semi,
                &mut self.font_bold,
                &mut self.font_small,
                &mut self.font_icon,
                &mut self.font_icon_sm,
            ] {
                if !f.is_null() {
                    DeleteObject(*f);
                    *f = null_mut();
                }
            }
            let face = to_wide("Segoe UI");
            self.font_reg = CreateFontW(
                -self.s(13),
                0,
                0,
                0,
                FW_NORMAL,
                0,
                0,
                0,
                DEFAULT_CHARSET as DWORD,
                0,
                0,
                CLEARTYPE_QUALITY as DWORD,
                0,
                face.as_ptr(),
            );
            self.font_semi = CreateFontW(
                -self.s(13),
                0,
                0,
                0,
                FW_SEMIBOLD,
                0,
                0,
                0,
                DEFAULT_CHARSET as DWORD,
                0,
                0,
                CLEARTYPE_QUALITY as DWORD,
                0,
                face.as_ptr(),
            );
            self.font_bold = CreateFontW(
                -self.s(14),
                0,
                0,
                0,
                FW_MEDIUM,
                0,
                0,
                0,
                DEFAULT_CHARSET as DWORD,
                0,
                0,
                CLEARTYPE_QUALITY as DWORD,
                0,
                face.as_ptr(),
            );
            self.font_small = CreateFontW(
                -self.s(12),
                0,
                0,
                0,
                FW_NORMAL,
                0,
                0,
                0,
                DEFAULT_CHARSET as DWORD,
                0,
                0,
                CLEARTYPE_QUALITY as DWORD,
                0,
                face.as_ptr(),
            );
            let icon_face = to_wide("Segoe Fluent Icons");
            self.font_icon = CreateFontW(
                -self.s(14),
                0,
                0,
                0,
                FW_NORMAL,
                0,
                0,
                0,
                DEFAULT_CHARSET as DWORD,
                0,
                0,
                CLEARTYPE_QUALITY as DWORD,
                0,
                icon_face.as_ptr(),
            );
            self.font_icon_sm = CreateFontW(
                -self.s(10),
                0,
                0,
                0,
                FW_NORMAL,
                0,
                0,
                0,
                DEFAULT_CHARSET as DWORD,
                0,
                0,
                CLEARTYPE_QUALITY as DWORD,
                0,
                icon_face.as_ptr(),
            );
        }
    }

    fn queue_real_icons_for_active_tab(&self) {
        let Some(tx) = &self.icon_tx else {
            return;
        };
        let cache = self.real_icon_cache.lock().ok();
        let tab = &self.tabs[self.active_tab];
        let row_h = self.s(30);
        let hdr_h = self.s(28);
        let vp_top = tab.scroll_y;
        let vp_bot = vp_top + self.list_viewport_h.max(self.s(600));

        let mut visible = Vec::new();
        let mut offscreen = Vec::new();
        let mut y = 0i32;

        for row in &tab.rows {
            match *row {
                ListRow::Header(_, _) => {
                    y += hdr_h;
                }
                ListRow::Item(idx) => {
                    let row_bot = y + row_h;
                    if let Some(entry) = tab.filtered_entries.get(idx) {
                        if !entry.is_dir && has_real_app_icon_ext(&entry.name) {
                            let key = entry.path.to_string_lossy().to_lowercase();
                            let already = cache.as_ref().map(|g| g.contains_key(&key)).unwrap_or(false);
                            if !already {
                                if row_bot > vp_top && y < vp_bot {
                                    visible.push(entry.path.clone());
                                } else if offscreen.len() < 120 {
                                    offscreen.push(entry.path.clone());
                                }
                            }
                        }
                    }
                    y = row_bot;
                }
            }
        }
        drop(cache);

        visible.extend(offscreen.into_iter().take(120usize.saturating_sub(visible.len())));
        if !visible.is_empty() {
            let _ = tx.send(visible);
        }
    }

    fn queue_real_icons_for_recent(&self) {
        let Some(tx) = &self.icon_tx else {
            return;
        };
        let batch: Vec<PathBuf> = self
            .recent_files
            .iter()
            .filter(|r| has_real_app_icon_ext(&r.name))
            .map(|r| r.path.clone())
            .collect();
        if !batch.is_empty() {
            let _ = tx.send(batch);
        }
    }

    fn free_backbuffer(&mut self) {
        unsafe {
            if !self.mem_dc.is_null() {
                if !self.mem_old_bmp.is_null() {
                    SelectObject(self.mem_dc, self.mem_old_bmp);
                    self.mem_old_bmp = null_mut();
                }
                if !self.mem_bmp.is_null() {
                    DeleteObject(self.mem_bmp);
                    self.mem_bmp = null_mut();
                }
                DeleteDC(self.mem_dc);
                self.mem_dc = null_mut();
            } else if !self.mem_bmp.is_null() {
                DeleteObject(self.mem_bmp);
                self.mem_bmp = null_mut();
            }
        }
        self.mem_w = 0;
        self.mem_h = 0;
    }

    fn ensure_backbuffer(&mut self, hdc: HDC, w: i32, h: i32) -> HDC {
        if !self.mem_dc.is_null() && !self.mem_bmp.is_null() && self.mem_w == w && self.mem_h == h {
            return self.mem_dc;
        }
        self.free_backbuffer();
        unsafe {
            let mem_dc = CreateCompatibleDC(hdc);
            if mem_dc.is_null() {
                return null_mut();
            }
            let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
            if mem_bmp.is_null() {
                DeleteDC(mem_dc);
                return null_mut();
            }
            let old_bmp = SelectObject(mem_dc, mem_bmp);
            SetBkMode(mem_dc, TRANSPARENT);
            self.mem_dc = mem_dc;
            self.mem_bmp = mem_bmp;
            self.mem_old_bmp = old_bmp;
            self.mem_w = w;
            self.mem_h = h;
            mem_dc
        }
    }

    fn destroy_resources(&mut self) {
        self.icon_tx = None;
        self.free_backbuffer();
        unsafe {
            if let Ok(mut guard) = self.real_icon_cache.lock() {
                guard.drain_destroy();
            }
            for (_, icon) in self.icon_cache.drain() {
                if !icon.is_null() {
                    DestroyIcon(icon);
                }
            }
            if !self.app_icon.is_null() {
                DestroyIcon(self.app_icon);
                self.app_icon = null_mut();
            }
            if !self.recycle_icon_lg.is_null() {
                DestroyIcon(self.recycle_icon_lg);
                self.recycle_icon_lg = null_mut();
            }
            for item in self.places.iter_mut().chain(self.drives.iter_mut()) {
                if !item.icon_sm.is_null() {
                    DestroyIcon(item.icon_sm);
                    item.icon_sm = null_mut();
                }
                if !item.icon_lg.is_null() {
                    DestroyIcon(item.icon_lg);
                    item.icon_lg = null_mut();
                }
            }
            for f in [
                &mut self.font_reg,
                &mut self.font_semi,
                &mut self.font_bold,
                &mut self.font_small,
                &mut self.font_icon,
                &mut self.font_icon_sm,
            ] {
                if !f.is_null() {
                    DeleteObject(*f);
                    *f = null_mut();
                }
            }
        }
    }

    fn tab(&self) -> &TabState {
        &self.tabs[self.active_tab]
    }

    fn tab_mut(&mut self) -> &mut TabState {
        &mut self.tabs[self.active_tab]
    }

    fn set_status(&mut self, msg: impl Into<String>) {
        self.status_msg = Some(msg.into());
        unsafe {
            SetTimer(self.hwnd, TIMER_STATUS_CLEAR, 3500, 0);
        }
        self.repaint();
    }

    fn repaint(&self) {
        unsafe {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }

    fn get_icon_cached(icon_cache: &mut HashMap<String, HICON>, name: &str, is_dir: bool) -> HICON {
        // Pure extension lookup via SHGFI_USEFILEATTRIBUTES — instant (<0.05ms), zero disk I/O!
        let key = if is_dir {
            "::dir".to_string()
        } else if let Some(pos) = name.rfind('.') {
            if pos > 0 {
                name[pos..].to_ascii_lowercase()
            } else {
                "::file".to_string()
            }
        } else {
            "::file".to_string()
        };

        if let Some(&hicon) = icon_cache.get(&key) {
            return hicon;
        }

        let mut sfi = SHFILEINFOW {
            hIcon: null_mut(),
            iIcon: 0,
            dwAttributes: 0,
            szDisplayName: [0; 260],
            szTypeName: [0; 80],
        };

        let query_str = if is_dir {
            "folder".to_string()
        } else {
            format!("file{}", if key == "::file" { "" } else { &key })
        };
        let qw = to_wide(&query_str);
        let attr = if is_dir {
            FILE_ATTRIBUTE_DIRECTORY
        } else {
            FILE_ATTRIBUTE_NORMAL
        };
        let flags = SHGFI_ICON | SHGFI_SMALLICON | SHGFI_USEFILEATTRIBUTES;

        let res = unsafe {
            SHGetFileInfoW(
                qw.as_ptr(),
                attr,
                &mut sfi,
                std::mem::size_of::<SHFILEINFOW>() as UINT,
                flags,
            )
        };
        let hicon = if res != 0 && !sfi.hIcon.is_null() {
            sfi.hIcon
        } else {
            null_mut()
        };
        icon_cache.insert(key, hicon);
        hicon
    }

    fn open_entry(&mut self, idx: usize) {
        let entry = match self.tab().filtered_entries.get(idx) {
            Some(e) => e.clone(),
            None => return,
        };
        if entry.is_dir {
            self.tab_mut().navigate(entry.path, true);
            self.queue_real_icons_for_active_tab();
            self.repaint();
        } else {
            let cwd = self.tab().path.clone();
            open_file_with_routing(self.hwnd, &entry.path, Some(&cwd));
            self.set_status(format!("Otwarto: {}", entry.name));
        }
    }

    fn add_tab(&mut self) {
        let p = self.tab().path.clone();
        self.tabs.push(TabState::new(p));
        self.active_tab = self.tabs.len() - 1;
        self.repaint();
    }

    fn close_tab(&mut self, idx: usize) {
        if self.tabs.len() <= 1 {
            unsafe {
                DestroyWindow(self.hwnd);
            }
            return;
        }
        self.tabs.remove(idx);
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        } else if idx < self.active_tab {
            self.active_tab -= 1;
        }
        self.repaint();
    }

    fn cmd_new_folder(&mut self) {
        self.focus = FocusTarget::NewFolder;
        self.new_folder_input = "Nowy folder".to_string();
        self.repaint();
    }

    fn commit_new_folder(&mut self) {
        let name = self.new_folder_input.trim().to_string();
        self.focus = FocusTarget::FileList;
        if name.is_empty() {
            self.repaint();
            return;
        }
        let target = self.tab().path.join(&name);
        match fs::create_dir(&target) {
            Ok(_) => {
                self.tab_mut().reload();
                if let Some(pos) = self
                    .tab()
                    .filtered_entries
                    .iter()
                    .position(|e| e.name == name)
                {
                    self.tab_mut().selected_idx = Some(pos);
                }
                self.set_status(format!("Utworzono folder: {}", name));
            }
            Err(e) => {
                self.set_status(format!("Błąd tworzenia folderu: {}", e));
            }
        }
    }

    fn cmd_copy(&mut self) {
        let entries: Vec<FileEntry> = self
            .tab()
            .selected_entries()
            .into_iter()
            .cloned()
            .collect();
        if entries.is_empty() {
            self.set_status("Najpierw wybierz element");
            return;
        }
        let path_str = if entries.len() == 1 {
            entries[0].path.to_string_lossy().to_string()
        } else {
            entries
                .iter()
                .map(|e| e.path.to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join("\r\n")
        };
        let _ = copy_text_to_clipboard(self.hwnd, &path_str);
        let first = entries[0].clone();
        let items: Vec<(PathBuf, String, bool)> = entries
            .iter()
            .map(|e| (e.path.clone(), e.name.clone(), e.is_dir))
            .collect();
        self.clipboard = Some(FileClipboard {
            op: ClipboardOp::Copy,
            path: first.path,
            name: first.name.clone(),
            is_dir: first.is_dir,
            items,
        });
        if entries.len() == 1 {
            self.set_status(format!("Skopiowano: {}", first.name));
        } else {
            self.set_status(format!("Skopiowano elementów: {}", entries.len()));
        }
    }

    fn cmd_cut(&mut self) {
        let entries: Vec<FileEntry> = self
            .tab()
            .selected_entries()
            .into_iter()
            .cloned()
            .collect();
        if entries.is_empty() {
            self.set_status("Najpierw wybierz element");
            return;
        }
        let first = entries[0].clone();
        let items: Vec<(PathBuf, String, bool)> = entries
            .iter()
            .map(|e| (e.path.clone(), e.name.clone(), e.is_dir))
            .collect();
        self.clipboard = Some(FileClipboard {
            op: ClipboardOp::Cut,
            path: first.path,
            name: first.name.clone(),
            is_dir: first.is_dir,
            items,
        });
        if entries.len() == 1 {
            self.set_status(format!("Wycięto: {}", first.name));
        } else {
            self.set_status(format!("Wycięto elementów: {}", entries.len()));
        }
    }

    fn cmd_paste(&mut self) {
        let clip = match self.clipboard.clone() {
            Some(c) => c,
            None => {
                self.set_status("Schowek plików jest pusty");
                return;
            }
        };
        let items: Vec<(PathBuf, String, bool)> = if !clip.items.is_empty() {
            clip.items.clone()
        } else {
            vec![(clip.path.clone(), clip.name.clone(), clip.is_dir)]
        };
        let dest_dir = self.tab().path.clone();

        if items.len() > 1 {
            let mut ok_count = 0usize;
            let mut err_count = 0usize;
            let mut last_name = String::new();
            for (src_path, src_name, is_dir) in &items {
                if !src_path.exists() {
                    err_count += 1;
                    continue;
                }
                let src_parent = src_path.parent().map(|p| p.to_path_buf());
                let same_dir = src_parent
                    .as_ref()
                    .map(|p| p.to_string_lossy().eq_ignore_ascii_case(&dest_dir.to_string_lossy()))
                    .unwrap_or(false);
                match clip.op {
                    ClipboardOp::Copy => {
                        let dest_name =
                            generate_copy_name(src_name, *is_dir, same_dir, |cand| {
                                dest_dir.join(cand).exists()
                            });
                        let dst = dest_dir.join(&dest_name);
                        match copy_recursive(src_path, &dst, *is_dir) {
                            Ok(_) => {
                                ok_count += 1;
                                last_name = dest_name;
                            }
                            Err(_) => err_count += 1,
                        }
                    }
                    ClipboardOp::Cut => {
                        if same_dir {
                            continue;
                        }
                        let dest_name = generate_copy_name(src_name, *is_dir, false, |cand| {
                            dest_dir.join(cand).exists()
                        });
                        let dst = dest_dir.join(&dest_name);
                        match move_path_with_fallback(src_path, &dst, *is_dir) {
                            Ok(_) => {
                                ok_count += 1;
                                last_name = dest_name;
                            }
                            Err(_) => err_count += 1,
                        }
                    }
                }
            }
            if clip.op == ClipboardOp::Cut {
                self.clipboard = None;
            }
            self.tab_mut().reload();
            if !last_name.is_empty() {
                if let Some(pos) = self
                    .tab()
                    .filtered_entries
                    .iter()
                    .position(|e| e.name == last_name)
                {
                    self.tab_mut().select_only(pos);
                    self.ensure_selected_visible();
                }
            }
            let verb = if clip.op == ClipboardOp::Cut {
                "Przeniesiono"
            } else {
                "Wklejono"
            };
            if err_count == 0 {
                self.set_status(format!("{}: {} elementów", verb, ok_count));
            } else {
                self.set_status(format!(
                    "{}: {} elementów (błędy: {})",
                    verb, ok_count, err_count
                ));
            }
            return;
        }

        if !clip.path.exists() {
            self.clipboard = None;
            self.set_status("Plik źródłowy już nie istnieje");
            return;
        }
        let dest_dir = self.tab().path.clone();
        let src_parent = clip.path.parent().map(|p| p.to_path_buf());
        let same_dir = src_parent
            .as_ref()
            .map(|p| p.to_string_lossy().eq_ignore_ascii_case(&dest_dir.to_string_lossy()))
            .unwrap_or(false);

        match clip.op {
            ClipboardOp::Copy => {
                let dest_name = generate_copy_name(&clip.name, clip.is_dir, same_dir, |cand| {
                    dest_dir.join(cand).exists()
                });
                let dst = dest_dir.join(&dest_name);
                match copy_recursive(&clip.path, &dst, clip.is_dir) {
                    Ok(_) => {
                        self.tab_mut().reload();
                        if let Some(pos) = self
                            .tab()
                            .filtered_entries
                            .iter()
                            .position(|e| e.name == dest_name)
                        {
                            self.tab_mut().selected_idx = Some(pos);
                            self.ensure_selected_visible();
                        }
                        self.set_status(format!("Wklejono: {}", dest_name));
                    }
                    Err(e) => {
                        self.set_status(format!("Błąd kopiowania: {}", e));
                    }
                }
            }
            ClipboardOp::Cut => {
                if same_dir {
                    self.clipboard = None;
                    self.set_status("Element już znajduje się w tym folderze");
                    return;
                }
                let dest_name = generate_copy_name(&clip.name, clip.is_dir, false, |cand| {
                    dest_dir.join(cand).exists()
                });
                let dst = dest_dir.join(&dest_name);
                match move_path_with_fallback(&clip.path, &dst, clip.is_dir) {
                    Ok(_) => {
                        self.clipboard = None;
                        self.tab_mut().reload();
                        if let Some(pos) = self
                            .tab()
                            .filtered_entries
                            .iter()
                            .position(|e| e.name == dest_name)
                        {
                            self.tab_mut().selected_idx = Some(pos);
                            self.ensure_selected_visible();
                        }
                        self.set_status(format!("Przeniesiono: {}", dest_name));
                    }
                    Err(e) => {
                        self.set_status(format!("Błąd przenoszenia: {}", e));
                    }
                }
            }
        }
    }

    fn cmd_start_rename(&mut self) {
        let entry = match self.tab().selected_entry() {
            Some(e) => e.clone(),
            None => {
                self.set_status("Najpierw wybierz element do zmiany nazwy");
                return;
            }
        };
        self.rename_input = entry.name.clone();
        self.rename_original_name = entry.name;
        self.rename_target_path = Some(entry.path);
        self.rename_error = None;
        self.focus = FocusTarget::Rename;
        self.repaint();
    }

    fn commit_rename(&mut self) {
        let old_path = match self.rename_target_path.clone() {
            Some(p) => p,
            None => {
                self.focus = FocusTarget::FileList;
                self.repaint();
                return;
            }
        };
        let new_name = match validate_windows_filename(&self.rename_input) {
            Ok(n) => n,
            Err(msg) => {
                self.rename_error = Some(msg.to_string());
                self.repaint();
                return;
            }
        };
        if new_name == self.rename_original_name {
            self.rename_target_path = None;
            self.rename_error = None;
            self.focus = FocusTarget::FileList;
            self.repaint();
            return;
        }
        let parent = match old_path.parent() {
            Some(p) => p.to_path_buf(),
            None => {
                self.rename_error = Some("Nie można zmienić nazwy katalogu głównego".to_string());
                self.repaint();
                return;
            }
        };
        let new_path = parent.join(&new_name);
        let case_only = new_name.eq_ignore_ascii_case(&self.rename_original_name);
        if !case_only && new_path.exists() {
            self.rename_error = Some("Element o tej nazwie już istnieje".to_string());
            self.repaint();
            return;
        }
        match fs::rename(&old_path, &new_path) {
            Ok(_) => {
                let old_name = self.rename_original_name.clone();
                if let Some(clip) = &mut self.clipboard {
                    if clip.path == old_path {
                        clip.path = new_path;
                        clip.name = new_name.clone();
                    }
                }
                self.rename_target_path = None;
                self.rename_error = None;
                self.focus = FocusTarget::FileList;
                self.tab_mut().reload();
                if let Some(pos) = self
                    .tab()
                    .filtered_entries
                    .iter()
                    .position(|e| e.name == new_name)
                {
                    self.tab_mut().selected_idx = Some(pos);
                    self.ensure_selected_visible();
                }
                self.set_status(format!("Zmieniono nazwę: {} → {}", old_name, new_name));
            }
            Err(e) => {
                self.rename_error = Some(format!("Błąd zmiany nazwy: {}", e));
                self.repaint();
            }
        }
    }

    fn cmd_open_terminal_in(&mut self, dir_path: &Path) {
        if Path::new(FERRIS_SH_EXE).is_file() {
            if Command::new(FERRIS_SH_EXE).current_dir(dir_path).spawn().is_ok() {
                self.set_status("Otwarto terminal");
                return;
            }
        }
        let dir = dir_path.to_string_lossy().to_string();
        let op = to_wide("open");
        let wt = to_wide("wt.exe");
        let params = to_wide(&format!("-d \"{}\"", dir));
        let dir_w = to_wide(&dir);
        let res = unsafe {
            ShellExecuteW(
                self.hwnd,
                op.as_ptr(),
                wt.as_ptr(),
                params.as_ptr(),
                dir_w.as_ptr(),
                SW_SHOW,
            )
        };
        if res <= 32 {
            let ps = to_wide("powershell.exe");
            unsafe {
                ShellExecuteW(
                    self.hwnd,
                    op.as_ptr(),
                    ps.as_ptr(),
                    null(),
                    dir_w.as_ptr(),
                    SW_SHOW,
                );
            }
        }
        self.set_status("Otwarto terminal");
    }

    fn handle_drop_files(&mut self, paths: &[PathBuf]) {
        let dest_dir = self.tab().path.clone();
        let mut copied = 0usize;
        let mut last_name = String::new();
        let mut last_err: Option<String> = None;

        for src in paths {
            if !src.exists() {
                continue;
            }
            let name = match src.file_name() {
                Some(n) => n.to_string_lossy().to_string(),
                None => continue,
            };
            let is_dir = src.is_dir();
            let same_dir = src
                .parent()
                .map(|p| p == dest_dir.as_path())
                .unwrap_or(false);
            let dest_name = generate_copy_name(&name, is_dir, same_dir, |cand| {
                dest_dir.join(cand).exists()
            });
            let dst = dest_dir.join(&dest_name);
            match copy_recursive(src, &dst, is_dir) {
                Ok(_) => {
                    copied += 1;
                    last_name = dest_name;
                }
                Err(e) => {
                    last_err = Some(e.to_string());
                }
            }
        }

        if copied > 0 {
            self.tab_mut().reload();
            if copied == 1 {
                if let Some(pos) = self
                    .tab()
                    .filtered_entries
                    .iter()
                    .position(|e| e.name == last_name)
                {
                    self.tab_mut().selected_idx = Some(pos);
                    self.ensure_selected_visible();
                }
                if let Some(err) = last_err {
                    self.set_status(format!("Skopiowano: {} (błąd: {})", last_name, err));
                } else {
                    self.set_status(format!("Skopiowano: {}", last_name));
                }
            } else if let Some(err) = last_err {
                self.set_status(format!("Skopiowano {} elementów (błąd: {})", copied, err));
            } else {
                self.set_status(format!("Skopiowano {} elementów", copied));
            }
        } else if let Some(err) = last_err {
            self.set_status(format!("Błąd kopiowania: {}", err));
        }
    }

    fn cmd_properties(&mut self) {
        let path = match self.tab().selected_entry() {
            Some(e) => e.path.clone(),
            None => {
                self.set_status("Najpierw wybierz element");
                return;
            }
        };
        let props_exe = Path::new(r"C:\Users\v3nn7\.config\ferris-bar\ferris-props.exe");
        if !props_exe.is_file() {
            self.set_status("Brak ferris-props.exe");
            return;
        }
        match Command::new(props_exe).arg(&path).spawn() {
            Ok(_) => self.set_status("Otwarto właściwości"),
            Err(e) => self.set_status(format!("Nie można uruchomić ferris-props.exe: {}", e)),
        }
    }

    fn current_custom_pin_paths(&self) -> Vec<PathBuf> {
        self.places
            .iter()
            .filter(|p| p.is_custom_pin)
            .map(|p| p.path.clone())
            .collect()
    }

    fn pin_folder_to_sidebar(&mut self, path: PathBuf) {
        let key = path.to_string_lossy().to_lowercase();
        if self
            .places
            .iter()
            .any(|p| p.path.to_string_lossy().to_lowercase() == key)
        {
            self.set_status("Ten folder jest już przypięty");
            return;
        }
        let label = pin_display_label(&path);
        let icon_sm = load_real_path_icon(&path, false);
        let icon_lg = load_real_path_icon(&path, true);
        self.places.push(SidebarItem {
            label: label.clone(),
            path,
            is_drive: false,
            is_custom_pin: true,
            free_bytes: 0,
            total_bytes: 0,
            icon_sm,
            icon_lg,
        });
        save_custom_pins(&self.current_custom_pin_paths());
        self.set_status(format!("Przypięto: {}", label));
    }

    fn unpin_sidebar_place(&mut self, place_idx: usize) {
        let should_remove = self
            .places
            .get(place_idx)
            .map(|p| p.is_custom_pin)
            .unwrap_or(false);
        if !should_remove {
            return;
        }
        let removed = self.places.remove(place_idx);
        save_custom_pins(&self.current_custom_pin_paths());
        self.set_status(format!("Odpięto: {}", removed.label));
    }

    fn cmd_open_with(&mut self, path: &Path) {
        if Path::new(FERRIS_OPENWITH_EXE).is_file() {
            let mut cmd = Command::new(FERRIS_OPENWITH_EXE);
            cmd.arg(path);
            if cmd.spawn().is_ok() {
                self.set_status("Otwarto wybór aplikacji");
                return;
            }
        }
        let op = to_wide("openas");
        let file = to_wide(&path.to_string_lossy());
        unsafe {
            ShellExecuteW(self.hwnd, op.as_ptr(), file.as_ptr(), null(), null(), SW_SHOW);
        }
    }

    fn execute_context_action(&mut self, action: ContextAction) {
        let (target_idx, sidebar_place_idx) = self
            .context_menu
            .as_ref()
            .map(|m| (m.target_idx, m.sidebar_place_idx))
            .unwrap_or((None, None));
        self.context_menu = None;
        if let Some(idx) = target_idx {
            self.tab_mut().selected_idx = Some(idx);
        }
        match action {
            ContextAction::Open => {
                if let Some(place_idx) = sidebar_place_idx {
                    if let Some(item) = self.places.get(place_idx).cloned() {
                        self.tab_mut().navigate(item.path, true);
                        self.focus = FocusTarget::FileList;
                        self.queue_real_icons_for_active_tab();
                        self.repaint();
                    }
                } else if let Some(idx) = self.tab().selected_idx {
                    self.open_entry(idx);
                }
            }
            ContextAction::OpenInNewTab => {
                let path = if let Some(place_idx) = sidebar_place_idx {
                    self.places.get(place_idx).map(|p| p.path.clone())
                } else {
                    target_idx
                        .and_then(|i| self.tab().filtered_entries.get(i))
                        .filter(|e| e.is_dir)
                        .map(|e| e.path.clone())
                };
                if let Some(dir) = path {
                    self.tabs.push(TabState::new(dir));
                    self.active_tab = self.tabs.len() - 1;
                    self.focus = FocusTarget::FileList;
                    self.queue_real_icons_for_active_tab();
                    self.repaint();
                }
            }
            ContextAction::OpenWith => {
                if let Some(entry) = target_idx
                    .and_then(|i| self.tab().filtered_entries.get(i))
                    .cloned()
                {
                    self.cmd_open_with(&entry.path);
                }
            }
            ContextAction::PinToSidebar => {
                if let Some(entry) = target_idx
                    .and_then(|i| self.tab().filtered_entries.get(i))
                    .filter(|e| e.is_dir)
                    .cloned()
                {
                    self.pin_folder_to_sidebar(entry.path);
                }
            }
            ContextAction::UnpinFromSidebar => {
                if let Some(place_idx) = sidebar_place_idx {
                    self.unpin_sidebar_place(place_idx);
                }
            }
            ContextAction::Rename => self.cmd_start_rename(),
            ContextAction::Copy => self.cmd_copy(),
            ContextAction::CopyPath => {
                let path = if let Some(place_idx) = sidebar_place_idx {
                    self.places.get(place_idx).map(|p| p.path.clone())
                } else {
                    target_idx
                        .and_then(|i| self.tab().filtered_entries.get(i))
                        .map(|e| e.path.clone())
                        .or_else(|| Some(self.tab().path.clone()))
                };
                if let Some(p) = path {
                    copy_text_to_clipboard(self.hwnd, &p.to_string_lossy());
                    self.set_status("Skopiowano ścieżkę");
                }
            }
            ContextAction::Cut => self.cmd_cut(),
            ContextAction::Paste => self.cmd_paste(),
            ContextAction::Zip => self.cmd_zip(),
            ContextAction::Unzip => self.cmd_unzip(),
            ContextAction::Delete => self.cmd_delete(),
            ContextAction::TerminalHere => {
                let target_dir = if let Some(place_idx) = sidebar_place_idx {
                    self.places
                        .get(place_idx)
                        .map(|p| p.path.clone())
                        .unwrap_or_else(|| self.tab().path.clone())
                } else {
                    target_idx
                        .and_then(|i| self.tab().filtered_entries.get(i))
                        .filter(|e| e.is_dir)
                        .map(|e| e.path.clone())
                        .unwrap_or_else(|| self.tab().path.clone())
                };
                self.cmd_open_terminal_in(&target_dir);
            }
            ContextAction::Properties => self.cmd_properties(),
        }
    }

    fn cmd_delete(&mut self) {
        let entries: Vec<FileEntry> = self
            .tab()
            .selected_entries()
            .into_iter()
            .cloned()
            .collect();
        if entries.is_empty() {
            self.set_status("Najpierw wybierz element do usunięcia");
            return;
        }
        let msg = if entries.len() == 1 {
            let entry = &entries[0];
            let kind = if entry.is_dir { "folder" } else { "plik" };
            format!(
                "Czy na pewno chcesz trwale usunąć {}:\n\n{}?",
                kind, entry.name
            )
        } else {
            format!(
                "Czy na pewno chcesz trwale usunąć {} wybranych elementów?",
                entries.len()
            )
        };
        let msg_w = to_wide(&msg);
        let cap_w = to_wide("Potwierdzenie usunięcia — Ferris Files");
        let res = unsafe {
            MessageBoxW(
                self.hwnd,
                msg_w.as_ptr(),
                cap_w.as_ptr(),
                MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
            )
        };
        if res != IDYES {
            return;
        }
        if entries.len() == 1 {
            let entry = &entries[0];
            let outcome = if entry.is_dir {
                fs::remove_dir_all(&entry.path)
            } else {
                fs::remove_file(&entry.path)
            };
            match outcome {
                Ok(_) => {
                    self.tab_mut().reload();
                    self.set_status(format!("Usunięto: {}", entry.name));
                }
                Err(e) => {
                    self.set_status(format!("Błąd usuwania: {}", e));
                }
            }
        } else {
            let mut ok_count = 0usize;
            let mut err_count = 0usize;
            for entry in &entries {
                let outcome = if entry.is_dir {
                    fs::remove_dir_all(&entry.path)
                } else {
                    fs::remove_file(&entry.path)
                };
                if outcome.is_ok() {
                    ok_count += 1;
                } else {
                    err_count += 1;
                }
            }
            self.tab_mut().reload();
            if err_count == 0 {
                self.set_status(format!("Usunięto elementów: {}", ok_count));
            } else {
                self.set_status(format!(
                    "Usunięto: {} elementów (błędy: {})",
                    ok_count, err_count
                ));
            }
        }
    }

    fn cmd_zip(&mut self) {
        let entry = match self.tab().selected_entry() {
            Some(e) => e.clone(),
            None => {
                self.set_status("Wybierz plik lub folder do spakowania");
                return;
            }
        };
        let parent = self.tab().path.clone();
        let stem = if entry.is_dir {
            entry.name.clone()
        } else {
            Path::new(&entry.name)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| entry.name.clone())
        };
        let zip_name = format!("{}.zip", stem);
        let zip_path = parent.join(&zip_name);
        let entry_name = entry.name.clone();
        let hwnd_usize = self.hwnd as usize;

        self.set_status(format!("Pakowanie: {}...", zip_name));

        std::thread::spawn(move || {
            let output = Command::new(r"C:\Windows\System32\tar.exe")
                .args([
                    "-a",
                    "-c",
                    "-f",
                    &zip_path.to_string_lossy(),
                    "-C",
                    &parent.to_string_lossy(),
                    &entry_name,
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output();

            let (reload, status) = match output {
                Ok(out) if out.status.success() => {
                    (true, format!("Utworzono archiwum: {}", zip_name))
                }
                Ok(out) => {
                    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    (
                        false,
                        format!(
                            "Błąd ZIP: {}",
                            if err.is_empty() {
                                "tar zwrócił błąd".to_string()
                            } else {
                                err
                            }
                        ),
                    )
                }
                Err(e) => (false, format!("Nie można uruchomić tar.exe: {}", e)),
            };

            let msg_ptr = Box::into_raw(Box::new(ArchiveDoneMsg {
                parent,
                reload,
                status,
            }));
            unsafe {
                if PostMessageW(hwnd_usize as HWND, WM_APP_ARCHIVE_DONE, 0, msg_ptr as LPARAM) == 0 {
                    drop(Box::from_raw(msg_ptr));
                }
            }
        });
    }

    fn cmd_unzip(&mut self) {
        let entry = match self.tab().selected_entry() {
            Some(e) => e.clone(),
            None => {
                self.set_status("Wybierz archiwum do rozpakowania");
                return;
            }
        };
        if entry.is_dir || !is_archive_name(&entry.name) {
            self.set_status("Wybrany element nie jest obsługiwanym archiwum");
            return;
        }
        let stem = Path::new(&entry.name)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "rozpakowane".to_string());
        let parent = self.tab().path.clone();
        let dest_dir = parent.join(&stem);
        let entry_path = entry.path.clone();
        let hwnd_usize = self.hwnd as usize;

        self.set_status(format!("Rozpakowywanie: {}...", entry.name));

        std::thread::spawn(move || {
            let _ = fs::create_dir_all(&dest_dir);

            let output = Command::new(r"C:\Windows\System32\tar.exe")
                .args([
                    "-x",
                    "-f",
                    &entry_path.to_string_lossy(),
                    "-C",
                    &dest_dir.to_string_lossy(),
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output();

            let (reload, status) = match output {
                Ok(out) if out.status.success() => (true, format!("Rozpakowano do: {}", stem)),
                Ok(out) => {
                    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    (
                        false,
                        format!(
                            "Błąd rozpakowania: {}",
                            if err.is_empty() {
                                "tar zwrócił błąd".to_string()
                            } else {
                                err
                            }
                        ),
                    )
                }
                Err(e) => (false, format!("Nie można uruchomić tar.exe: {}", e)),
            };

            let msg_ptr = Box::into_raw(Box::new(ArchiveDoneMsg {
                parent,
                reload,
                status,
            }));
            unsafe {
                if PostMessageW(hwnd_usize as HWND, WM_APP_ARCHIVE_DONE, 0, msg_ptr as LPARAM) == 0 {
                    drop(Box::from_raw(msg_ptr));
                }
            }
        });
    }

    fn cmd_cycle_sort(&mut self) {
        let tab = self.tab_mut();
        tab.sort_col = tab.sort_col.next();
        let col = tab.sort_col;
        let prev = tab.selected_entry().map(|e| e.name.clone());
        tab.apply_filter_and_sort(prev.as_deref());
        self.set_status(format!("Sortowanie: {}", col.label()));
    }

    fn cmd_toggle_sort(&mut self, col: SortCol) {
        let tab = self.tab_mut();
        if tab.sort_col == col {
            tab.sort_asc = !tab.sort_asc;
        } else {
            tab.sort_col = col;
            tab.sort_asc = true;
        }
        let prev = tab.selected_entry().map(|e| e.name.clone());
        tab.apply_filter_and_sort(prev.as_deref());
        self.repaint();
    }

    fn cmd_open_terminal(&mut self) {
        let dir = self.tab().path.clone();
        self.cmd_open_terminal_in(&dir);
    }

    fn ensure_selected_visible(&mut self) {
        let row_h = self.s(28);
        let hdr_h = self.s(26);
        let selected = match self.tab().selected_idx {
            Some(i) => i,
            None => return,
        };
        let mut y = 0;
        for row in &self.tab().rows {
            match row {
                ListRow::Header(_, _) => y += hdr_h,
                ListRow::Item(i) => {
                    if *i == selected {
                        let vp = self.list_viewport_h.max(row_h);
                        let tab = self.tab_mut();
                        if y < tab.scroll_y {
                            tab.scroll_y = y;
                        } else if y + row_h > tab.scroll_y + vp {
                            tab.scroll_y = y + row_h - vp;
                        }
                        return;
                    }
                    y += row_h;
                }
            }
        }
    }

    fn hit_test(&self, x: i32, y: i32) -> HitRegion {
        for item in self.hit_rects.iter().rev() {
            if item.rect.contains(x, y) {
                return item.region.clone();
            }
        }
        HitRegion::None
    }

    fn hit_test_row(&self, x: i32, y: i32) -> Option<usize> {
        for item in self.hit_rects.iter().rev() {
            if let HitRegion::Row(i) = item.region {
                if item.rect.contains(x, y) {
                    return Some(i);
                }
            }
        }
        None
    }
}

// ============================================================================
// GDI Drawing Helpers
// ============================================================================
unsafe fn fill_rect(hdc: HDC, r: RECT, color: u32) {
    let br = CreateSolidBrush(color);
    FillRect(hdc, &r, br);
    DeleteObject(br);
}

unsafe fn draw_round_rect(hdc: HDC, r: RECT, radius: i32, fill: u32, border: Option<u32>) {
    let br = CreateSolidBrush(fill);
    let old_br = SelectObject(hdc, br);
    let (pen, old_pen) = if let Some(bc) = border {
        let p = CreatePen(PS_SOLID, 1, bc);
        (p, SelectObject(hdc, p))
    } else {
        let p = CreatePen(PS_SOLID, 1, fill);
        (p, SelectObject(hdc, p))
    };
    RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
    SelectObject(hdc, old_br);
    SelectObject(hdc, old_pen);
    DeleteObject(br);
    DeleteObject(pen);
}

unsafe fn draw_line(hdc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, color: u32) {
    let pen = CreatePen(PS_SOLID, 1, color);
    let old = SelectObject(hdc, pen);
    let mut pt = POINT::default();
    MoveToEx(hdc, x1, y1, &mut pt);
    LineTo(hdc, x2, y2);
    SelectObject(hdc, old);
    DeleteObject(pen);
}

unsafe fn draw_text(hdc: HDC, text: &str, mut r: RECT, font: HFONT, color: u32, flags: UINT) {
    if text.is_empty() || r.right <= r.left || r.bottom <= r.top {
        return;
    }
    let old_font = SelectObject(hdc, font);
    SetTextColor(hdc, color);
    let w = to_wide(text);
    let cch = w.len().saturating_sub(1) as i32;
    DrawTextW(hdc, w.as_ptr(), cch, &mut r, flags | DT_NOPREFIX);
    SelectObject(hdc, old_font);
}

unsafe fn measure_text_w(hdc: HDC, text: &str, font: HFONT) -> i32 {
    if text.is_empty() {
        return 0;
    }
    let old_font = SelectObject(hdc, font);
    let w = to_wide(text);
    let cch = w.len().saturating_sub(1) as i32;
    let mut sz = POINT::default();
    GetTextExtentPoint32W(hdc, w.as_ptr(), cch, &mut sz);
    SelectObject(hdc, old_font);
    sz.x
}

unsafe fn draw_fallback_icon(hdc: HDC, x: i32, y: i32, size: i32, is_dir: bool) {
    if is_dir {
        let tab = RECT::new(x, y + 1, x + size / 2, y + size / 3 + 1);
        let body = RECT::new(x, y + size / 4, x + size, y + size - 1);
        draw_round_rect(hdc, tab, 3, COL_FOLDER, None);
        draw_round_rect(hdc, body, 3, COL_FOLDER, None);
    } else {
        let body = RECT::new(x + 2, y + 1, x + size - 2, y + size - 1);
        let br = CreateSolidBrush(COL_SURFACE_ALT);
        let pen = CreatePen(PS_SOLID, 1, COL_FILE_ICON);
        let old_br = SelectObject(hdc, br);
        let old_pen = SelectObject(hdc, pen);
        Rectangle(hdc, body.left, body.top, body.right, body.bottom);
        SelectObject(hdc, old_br);
        SelectObject(hdc, old_pen);
        DeleteObject(br);
        DeleteObject(pen);
    }
}

unsafe fn create_app_icon() -> HICON {
    let size: i32 = 32;
    let mut pixels = vec![0u32; (size * size) as usize]; // BGRA
    let set_px = |buf: &mut [u32], x: i32, y: i32, r: u8, g: u8, b: u8, a: u8| {
        if x >= 0 && x < size && y >= 0 && y < size {
            buf[(y * size + x) as usize] =
                ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
        }
    };
    let inside_round_rect = |x: i32, y: i32, l: i32, t: i32, r: i32, b: i32, rad: i32| -> bool {
        if x < l || x > r || y < t || y > b {
            return false;
        }
        let cx = if x < l + rad {
            l + rad
        } else if x > r - rad {
            r - rad
        } else {
            return true;
        };
        let cy = if y < t + rad {
            t + rad
        } else if y > b - rad {
            b - rad
        } else {
            return true;
        };
        let dx = x - cx;
        let dy = y - cy;
        dx * dx + dy * dy <= rad * rad
    };

    // Crisp Win11-style amber folder with subtle dark-orange tab
    for y in 0..size {
        for x in 0..size {
            if inside_round_rect(x, y, 2, 6, 13, 14, 2) {
                set_px(&mut pixels, x, y, 0xD8, 0x9C, 0x2A, 0xFF);
            }
            if inside_round_rect(x, y, 2, 9, 29, 26, 3) {
                // Subtle top-to-bottom warm gradient
                let t = (y - 9) as f32 / 17.0;
                let r = (0xF5 as f32 - t * 18.0) as u8;
                let g = (0xC9 as f32 - t * 24.0) as u8;
                let b = (0x54 as f32 - t * 20.0) as u8;
                set_px(&mut pixels, x, y, r, g, b, 0xFF);
            }
            // Top subtle highlight stripe
            if y == 10 && x >= 5 && x <= 26 {
                set_px(&mut pixels, x, y, 0xFF, 0xE2, 0x92, 0xFF);
            }
            // Small Ferris Rust accent bar at bottom-left
            if inside_round_rect(x, y, 5, 22, 12, 23, 0) {
                set_px(&mut pixels, x, y, 0xE0, 0x5A, 0x2B, 0xFF);
            }
        }
    }

    let mask = vec![0u8; ((size * size) / 8) as usize];
    let hbm_color = CreateBitmap(size, size, 1, 32, pixels.as_ptr() as *const core::ffi::c_void);
    let hbm_mask = CreateBitmap(size, size, 1, 1, mask.as_ptr() as *const core::ffi::c_void);
    if hbm_color.is_null() || hbm_mask.is_null() {
        if !hbm_color.is_null() {
            DeleteObject(hbm_color);
        }
        if !hbm_mask.is_null() {
            DeleteObject(hbm_mask);
        }
        return null_mut();
    }
    let ii = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: hbm_mask,
        hbmColor: hbm_color,
    };
    let hicon = CreateIconIndirect(&ii);
    DeleteObject(hbm_color);
    DeleteObject(hbm_mask);
    hicon
}

unsafe fn draw_search_icon(hdc: HDC, x: i32, y: i32, size: i32, color: u32) {
    let pen = CreatePen(PS_SOLID, 1, color);
    let old_pen = SelectObject(hdc, pen);
    let old_br = SelectObject(hdc, GetStockObject(NULL_BRUSH));
    let d = (size * 7) / 10;
    Ellipse(hdc, x, y, x + d, y + d);
    let mut pt = POINT::default();
    MoveToEx(hdc, x + d - 1, y + d - 1, &mut pt);
    LineTo(hdc, x + size, y + size);
    SelectObject(hdc, old_br);
    SelectObject(hdc, old_pen);
    DeleteObject(pen);
}

unsafe fn draw_sidebar_icon(hdc: HDC, x: i32, y: i32, s: i32, label: &str, is_drive: bool) {
    let mut pt = POINT::default();
    if is_drive {
        // Gray SSD drive
        let body = RECT::new(x, y + s / 4, x + s, y + s - s / 6);
        draw_round_rect(hdc, body, 3, rgb(0x52, 0x5A, 0x62), Some(rgb(0x88, 0x92, 0x9C)));
        let slot = RECT::new(x + 3, y + s - s / 3 - 1, x + s - 3, y + s - s / 3 + 1);
        fill_rect(hdc, slot, rgb(0x2A, 0x30, 0x36));
        fill_rect(hdc, RECT::new(x + s - 4, y + s / 2 - 1, x + s - 2, y + s / 2 + 1), rgb(0x60, 0xCD, 0xFF));
        return;
    }

    match label {
        "Home" => {
            // Warm house
            let roof = [
                POINT { x: x + s / 2, y: y + 1 },
                POINT { x: x + s, y: y + s / 2 },
                POINT { x, y: y + s / 2 },
            ];
            let br = CreateSolidBrush(rgb(0xE8, 0x9A, 0x4C));
            let pen = CreatePen(PS_SOLID, 1, rgb(0xE8, 0x9A, 0x4C));
            let ob = SelectObject(hdc, br);
            let op = SelectObject(hdc, pen);
            Polygon(hdc, roof.as_ptr(), 3);
            SelectObject(hdc, ob);
            SelectObject(hdc, op);
            DeleteObject(br);
            DeleteObject(pen);
            fill_rect(hdc, RECT::new(x + 2, y + s / 2, x + s - 2, y + s - 1), rgb(0xD9, 0x82, 0x3B));
            fill_rect(hdc, RECT::new(x + s / 2 - 2, y + s - 6, x + s / 2 + 2, y + s - 1), rgb(0x20, 0x20, 0x20));
        }
        "Pulpit" => {
            // Blue monitor
            draw_round_rect(
                hdc,
                RECT::new(x, y + 1, x + s, y + s - 4),
                2,
                rgb(0x3B, 0x82, 0xF6),
                Some(rgb(0x70, 0xA8, 0xFF)),
            );
            fill_rect(hdc, RECT::new(x + s / 2 - 1, y + s - 4, x + s / 2 + 1, y + s - 1), rgb(0x90, 0x98, 0xA0));
            draw_line(hdc, x + 3, y + s - 1, x + s - 3, y + s - 1, rgb(0x90, 0x98, 0xA0));
        }
        "Pobrane" => {
            // Green down-arrow
            let c = rgb(0x3D, 0xC9, 0x7A);
            let pen = CreatePen(PS_SOLID, 2, c);
            let op = SelectObject(hdc, pen);
            let cx = x + s / 2;
            MoveToEx(hdc, cx, y + 1, &mut pt);
            LineTo(hdc, cx, y + s - 4);
            MoveToEx(hdc, cx - 4, y + s - 8, &mut pt);
            LineTo(hdc, cx, y + s - 3);
            LineTo(hdc, cx + 4, y + s - 8);
            SelectObject(hdc, op);
            DeleteObject(pen);
            draw_line(hdc, x + 2, y + s - 1, x + s - 2, y + s - 1, c);
        }
        "Dokumenty" => {
            // Silver page
            draw_round_rect(
                hdc,
                RECT::new(x + 2, y + 1, x + s - 2, y + s - 1),
                2,
                rgb(0xC8, 0xD0, 0xD8),
                Some(rgb(0x94, 0xA0, 0xAC)),
            );
            draw_line(hdc, x + 5, y + 5, x + s - 5, y + 5, rgb(0x52, 0x5A, 0x62));
            draw_line(hdc, x + 5, y + 8, x + s - 5, y + 8, rgb(0x52, 0x5A, 0x62));
            draw_line(hdc, x + 5, y + 11, x + s - 7, y + 11, rgb(0x52, 0x5A, 0x62));
        }
        "Obrazy" => {
            // Sky picture
            draw_round_rect(
                hdc,
                RECT::new(x, y + 2, x + s, y + s - 2),
                2,
                rgb(0x38, 0x9B, 0xC8),
                Some(rgb(0x70, 0xC4, 0xEB)),
            );
            let mtn = [
                POINT { x: x + 2, y: y + s - 3 },
                POINT { x: x + s / 2 - 1, y: y + s / 2 },
                POINT { x: x + s - 2, y: y + s - 3 },
            ];
            let br = CreateSolidBrush(rgb(0xE8, 0xF4, 0xF8));
            let pen = CreatePen(PS_SOLID, 1, rgb(0xE8, 0xF4, 0xF8));
            let ob = SelectObject(hdc, br);
            let op = SelectObject(hdc, pen);
            Polygon(hdc, mtn.as_ptr(), 3);
            SelectObject(hdc, ob);
            SelectObject(hdc, op);
            DeleteObject(br);
            DeleteObject(pen);
        }
        "Muzyka" => {
            // Pink music note
            let c = rgb(0xE8, 0x6A, 0x9E);
            let br = CreateSolidBrush(c);
            let pen = CreatePen(PS_SOLID, 2, c);
            let ob = SelectObject(hdc, br);
            let op = SelectObject(hdc, pen);
            Ellipse(hdc, x + 2, y + s - 6, x + 7, y + s - 1);
            Ellipse(hdc, x + s - 6, y + s - 7, x + s - 1, y + s - 2);
            MoveToEx(hdc, x + 6, y + s - 4, &mut pt);
            LineTo(hdc, x + 6, y + 2);
            LineTo(hdc, x + s - 2, y + 1);
            LineTo(hdc, x + s - 2, y + s - 5);
            SelectObject(hdc, ob);
            SelectObject(hdc, op);
            DeleteObject(br);
            DeleteObject(pen);
        }
        "Wideo" => {
            // Purple clapperboard
            draw_round_rect(
                hdc,
                RECT::new(x, y + 3, x + s, y + s - 2),
                2,
                rgb(0x8B, 0x5C, 0xF6),
                Some(rgb(0xB4, 0x94, 0xFA)),
            );
            fill_rect(hdc, RECT::new(x + 1, y + 3, x + s - 1, y + 6), rgb(0x63, 0x3D, 0xB8));
            draw_line(hdc, x + 4, y + 3, x + 6, y + 6, rgb(0xE8, 0xE8, 0xE8));
            draw_line(hdc, x + 9, y + 3, x + 11, y + 6, rgb(0xE8, 0xE8, 0xE8));
        }
        "FerrisBar" => {
            // Rust-orange mini dock
            draw_round_rect(
                hdc,
                RECT::new(x, y + s - 6, x + s, y + s - 1),
                3,
                rgb(0x2E, 0x32, 0x36),
                Some(COL_ACCENT),
            );
            fill_rect(hdc, RECT::new(x + 2, y + s - 5, x + 5, y + s - 2), COL_ACCENT);
            fill_rect(hdc, RECT::new(x + 6, y + s - 5, x + 9, y + s - 2), rgb(0x60, 0xCD, 0xFF));
            fill_rect(hdc, RECT::new(x + 10, y + s - 5, x + 12, y + s - 2), rgb(0xEB, 0xBE, 0x5C));
        }
        "Kosz" => {
            // Crisp recycle bin
            draw_round_rect(
                hdc,
                RECT::new(x + s / 6, y + s / 4, x + s - s / 6, y + s - 1),
                2,
                rgb(0x3D, 0x45, 0x4D),
                Some(rgb(0x98, 0xA4, 0xB0)),
            );
            draw_line(hdc, x + 1, y + s / 4, x + s - 1, y + s / 4, rgb(0xB0, 0xBC, 0xC8));
            draw_line(hdc, x + s / 3, y + 2, x + s - s / 3, y + 2, rgb(0xB0, 0xBC, 0xC8));
            draw_line(hdc, x + s / 2, y + s / 2 - 2, x + s / 2, y + s - 4, rgb(0x60, 0xCD, 0xFF));
        }
        _ => {
            draw_fallback_icon(hdc, x, y, s, true);
        }
    }
}

unsafe fn draw_cmd_icon(hdc: HDC, x: i32, y: i32, s: i32, region: &HitRegion, color: u32) {
    let mut pt = POINT::default();
    let pen = CreatePen(PS_SOLID, 1, color);
    let old_pen = SelectObject(hdc, pen);
    let old_br = SelectObject(hdc, GetStockObject(NULL_BRUSH));
    let cx = x + s / 2;
    let cy = y + s / 2;

    match region {
        HitRegion::CmdNew => {
            let p2 = CreatePen(PS_SOLID, 2, rgb(0x60, 0xCD, 0xFF));
            SelectObject(hdc, p2);
            MoveToEx(hdc, cx, y + 2, &mut pt);
            LineTo(hdc, cx, y + s - 2);
            MoveToEx(hdc, x + 2, cy, &mut pt);
            LineTo(hdc, x + s - 2, cy);
            SelectObject(hdc, pen);
            DeleteObject(p2);
        }
        HitRegion::CmdCut => {
            // Minimal scissors
            Ellipse(hdc, x + 1, y + s - 6, x + 6, y + s - 1);
            Ellipse(hdc, x + s - 6, y + s - 6, x + s - 1, y + s - 1);
            MoveToEx(hdc, x + 5, y + s - 5, &mut pt);
            LineTo(hdc, x + s - 2, y + 2);
            MoveToEx(hdc, x + s - 5, y + s - 5, &mut pt);
            LineTo(hdc, x + 2, y + 2);
        }
        HitRegion::CmdCopy => {
            Rectangle(hdc, x + 2, y + 1, x + s - 4, y + s - 4);
            Rectangle(hdc, x + 5, y + 4, x + s - 1, y + s - 1);
        }
        HitRegion::CmdPaste => {
            Rectangle(hdc, x + 2, y + 3, x + s - 2, y + s - 1);
            Rectangle(hdc, x + 5, y + 1, x + s - 5, y + 4);
        }
        HitRegion::CmdRename => {
            // I-beam / cursor
            MoveToEx(hdc, cx - 3, y + 2, &mut pt);
            LineTo(hdc, cx + 3, y + 2);
            MoveToEx(hdc, cx, y + 2, &mut pt);
            LineTo(hdc, cx, y + s - 2);
            MoveToEx(hdc, cx - 3, y + s - 2, &mut pt);
            LineTo(hdc, cx + 3, y + s - 2);
        }
        HitRegion::CmdDelete => {
            // Trash can
            MoveToEx(hdc, x + 2, y + 4, &mut pt);
            LineTo(hdc, x + s - 2, y + 4);
            MoveToEx(hdc, x + 5, y + 2, &mut pt);
            LineTo(hdc, x + s - 5, y + 2);
            Rectangle(hdc, x + 3, y + 4, x + s - 3, y + s - 1);
            MoveToEx(hdc, cx, y + 6, &mut pt);
            LineTo(hdc, cx, y + s - 3);
        }
        HitRegion::CmdZip | HitRegion::CmdUnzip => {
            // Archive box
            Rectangle(hdc, x + 2, y + 2, x + s - 2, y + s - 2);
            MoveToEx(hdc, x + 2, cy, &mut pt);
            LineTo(hdc, x + s - 2, cy);
            MoveToEx(hdc, cx, y + 2, &mut pt);
            LineTo(hdc, cx, y + s - 2);
        }
        HitRegion::CmdSort => {
            // Up/down arrows
            MoveToEx(hdc, x + 4, y + s - 2, &mut pt);
            LineTo(hdc, x + 4, y + 2);
            MoveToEx(hdc, x + s - 4, y + 2, &mut pt);
            LineTo(hdc, x + s - 4, y + s - 2);
        }
        HitRegion::CmdTerminal => {
            Rectangle(hdc, x + 1, y + 2, x + s - 1, y + s - 2);
            MoveToEx(hdc, x + 4, y + 6, &mut pt);
            LineTo(hdc, x + 7, cy);
            LineTo(hdc, x + 4, y + s - 6);
            MoveToEx(hdc, x + 8, y + s - 5, &mut pt);
            LineTo(hdc, x + s - 4, y + s - 5);
        }
        _ => {}
    }

    SelectObject(hdc, old_br);
    SelectObject(hdc, old_pen);
    DeleteObject(pen);
}

// ============================================================================
// Paint Pipeline (double-buffered GDI)
// ============================================================================
unsafe fn paint(app: &mut AppState, hdc: HDC) {
    let w = app.width.max(1);
    let h = app.height.max(1);

    let mem_dc = app.ensure_backbuffer(hdc, w, h);
    if mem_dc.is_null() {
        fill_rect(hdc, RECT::new(0, 0, w, h), COL_BG);
        return;
    }
    SetBkMode(mem_dc, TRANSPARENT);

    app.hit_rects.clear();

    // Base background
    fill_rect(mem_dc, RECT::new(0, 0, w, h), COL_BG);

    let tab_bar_h = app.s(38);
    let nav_bar_h = app.s(42);
    let cmd_bar_h = app.s(40);
    let status_h = app.s(26);
    let sidebar_w = app.s(200);

    // ---------------- 1. Multi-tab bar (merged into Win11 title bar) ----------------
    fill_rect(mem_dc, RECT::new(0, 0, w, tab_bar_h), COL_SIDEBAR);
    let cap_btn_w = app.s(46);
    let cap_total_w = cap_btn_w * 3;
    let mut tx = app.s(8);
    let max_tab_w = app.s(210);
    let min_tab_w = app.s(110);
    let avail_w = (w - cap_total_w - app.s(56)).max(min_tab_w);
    let tab_w = (avail_w / app.tabs.len().max(1) as i32).clamp(min_tab_w, max_tab_w);

    for i in 0..app.tabs.len() {
        let is_active = i == app.active_tab;
        let tab_rect = RECT::new(tx, app.s(7), tx + tab_w - app.s(4), tab_bar_h);
        let is_hover = app.hover == HitRegion::Tab(i) || app.hover == HitRegion::TabClose(i);
        if is_active {
            // Active tab merges smoothly into the #2B2B2B nav bar below
            draw_round_rect(
                mem_dc,
                RECT::new(tab_rect.left, tab_rect.top, tab_rect.right, tab_bar_h + app.s(8)),
                app.s(8),
                COL_SURFACE,
                Some(COL_BORDER_STRONG),
            );
            fill_rect(
                mem_dc,
                RECT::new(tab_rect.left + 1, tab_bar_h - 1, tab_rect.right - 1, tab_bar_h + 2),
                COL_SURFACE,
            );
        } else if is_hover {
            draw_round_rect(
                mem_dc,
                RECT::new(tab_rect.left, tab_rect.top + app.s(1), tab_rect.right, tab_rect.bottom - app.s(2)),
                app.s(6),
                COL_HOVER,
                None,
            );
        }

        // Small folder glyph
        draw_fallback_icon(mem_dc, tab_rect.left + app.s(10), tab_rect.top + app.s(9), app.s(13), true);

        let title = if app.tabs[i].is_home {
            "Strona główna".to_string()
        } else {
            folder_title(&app.tabs[i].path)
        };
        let text_r = RECT::new(
            tab_rect.left + app.s(28),
            tab_rect.top,
            tab_rect.right - app.s(28),
            tab_rect.bottom,
        );
        draw_text(
            mem_dc,
            &title,
            text_r,
            app.font_reg,
            if is_active { COL_TEXT } else { COL_TEXT_DIM },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        let close_r = RECT::new(
            tab_rect.right - app.s(25),
            tab_rect.top + app.s(5),
            tab_rect.right - app.s(5),
            tab_rect.bottom - app.s(5),
        );
        if app.hover == HitRegion::TabClose(i) {
            draw_round_rect(mem_dc, close_r, app.s(4), rgb(0x3C, 0x3C, 0x3C), None);
        }
        draw_text(
            mem_dc,
            "\u{E8BB}",
            close_r,
            app.font_icon_sm,
            if app.hover == HitRegion::TabClose(i) {
                COL_TEXT
            } else {
                COL_TEXT_MUTED
            },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        app.hit_rects.push(HitRect {
            rect: tab_rect,
            region: HitRegion::Tab(i),
        });
        app.hit_rects.push(HitRect {
            rect: close_r,
            region: HitRegion::TabClose(i),
        });
        tx += tab_w;
    }

    // Add tab button '+' (Segoe Fluent Icons)
    let add_r = RECT::new(tx + app.s(2), app.s(9), tx + app.s(30), tab_bar_h - app.s(4));
    if app.hover == HitRegion::TabAdd {
        draw_round_rect(mem_dc, add_r, app.s(5), COL_HOVER, None);
    }
    draw_text(
        mem_dc,
        "\u{E710}",
        add_r,
        app.font_icon_sm,
        COL_TEXT_DIM,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    app.hit_rects.push(HitRect {
        rect: add_r,
        region: HitRegion::TabAdd,
    });

    // Window caption buttons (Minimize / Maximize / Close) on far right
    let is_max = IsZoomed(app.hwnd) != 0;
    let cap_buttons = [
        (w - cap_btn_w * 3, "\u{E921}", HitRegion::WinMin, false),
        (w - cap_btn_w * 2, if is_max { "\u{E923}" } else { "\u{E922}" }, HitRegion::WinMax, false),
        (w - cap_btn_w, "\u{E8BB}", HitRegion::WinClose, true),
    ];
    for (bx, glyph, region, is_close) in cap_buttons {
        let br = RECT::new(bx, 0, bx + cap_btn_w, tab_bar_h);
        let is_hov = app.hover == region;
        if is_hov {
            fill_rect(
                mem_dc,
                br,
                if is_close { rgb(0xC4, 0x2B, 0x1C) } else { rgb(0x33, 0x33, 0x33) },
            );
        }
        draw_text(
            mem_dc,
            glyph,
            br,
            app.font_icon_sm,
            if is_hov && is_close { rgb(0xFF, 0xFF, 0xFF) } else { COL_TEXT_DIM },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        app.hit_rects.push(HitRect { rect: br, region });
    }

    // ---------------- 2. Navigation bar (#2B2B2B) ----------------
    let nav_y = tab_bar_h;
    fill_rect(mem_dc, RECT::new(0, nav_y, w, nav_y + nav_bar_h), COL_SURFACE);
    let btn_y = nav_y + app.s(7);
    let btn_h = app.s(28);
    let btn_w = app.s(30);
    let mut nx = app.s(8);

    let can_back = app.tab().can_back();
    let can_fwd = app.tab().can_forward();
    let can_up = app.tab().path.parent().is_some();

    let nav_buttons = [
        ("\u{E72B}", HitRegion::NavBack, can_back),
        ("\u{E72A}", HitRegion::NavForward, can_fwd),
        ("\u{E74A}", HitRegion::NavUp, can_up),
        ("\u{E72C}", HitRegion::NavRefresh, true),
    ];
    for (glyph, region, enabled) in nav_buttons {
        let r = RECT::new(nx, btn_y, nx + btn_w, btn_y + btn_h);
        if enabled && app.hover == region {
            draw_round_rect(mem_dc, r, app.s(5), rgb(0x38, 0x38, 0x38), None);
        }
        draw_text(
            mem_dc,
            glyph,
            r,
            app.font_icon,
            if enabled { COL_TEXT } else { COL_TEXT_MUTED },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        if enabled {
            app.hit_rects.push(HitRect { rect: r, region });
        }
        nx += btn_w + app.s(2);
    }

    // Search input box pill on the right
    let search_w = app.s(220).min((w / 4).max(app.s(130)));
    let search_r = RECT::new(w - search_w - app.s(10), btn_y, w - app.s(10), btn_y + btn_h);
    let search_focused = app.focus == FocusTarget::Search;
    draw_round_rect(
        mem_dc,
        search_r,
        app.s(12),
        COL_INPUT_BG,
        Some(if search_focused {
            COL_ACCENT
        } else {
            COL_BORDER_STRONG
        }),
    );
    draw_text(
        mem_dc,
        "\u{E721}",
        RECT::new(
            search_r.left + app.s(8),
            search_r.top,
            search_r.left + app.s(26),
            search_r.bottom,
        ),
        app.font_icon_sm,
        COL_TEXT_MUTED,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    let search_text = if app.tab().search.is_empty() && !search_focused {
        "Szukaj..."
    } else {
        app.tab().search.as_str()
    };
    let s_display = if search_focused {
        format!("{}|", search_text)
    } else {
        search_text.to_string()
    };
    draw_text(
        mem_dc,
        &s_display,
        RECT::new(
            search_r.left + app.s(28),
            search_r.top,
            search_r.right - app.s(10),
            search_r.bottom,
        ),
        app.font_reg,
        if app.tab().search.is_empty() && !search_focused {
            COL_TEXT_MUTED
        } else {
            COL_TEXT
        },
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    app.hit_rects.push(HitRect {
        rect: search_r,
        region: HitRegion::SearchBox,
    });

    // Pill-rounded Breadcrumb / Address bar
    let addr_r = RECT::new(nx + app.s(6), btn_y, search_r.left - app.s(10), btn_y + btn_h);
    let addr_focused = app.focus == FocusTarget::AddressBar;
    draw_round_rect(
        mem_dc,
        addr_r,
        app.s(12),
        COL_INPUT_BG,
        Some(if addr_focused {
            COL_ACCENT
        } else {
            COL_BORDER_STRONG
        }),
    );

    if addr_focused {
        let txt = format!("{}|", app.address_input);
        draw_text(
            mem_dc,
            &txt,
            RECT::new(
                addr_r.left + app.s(12),
                addr_r.top,
                addr_r.right - app.s(12),
                addr_r.bottom,
            ),
            app.font_reg,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    } else if app.tab().is_home {
        app.hit_rects.push(HitRect {
            rect: addr_r,
            region: HitRegion::AddressBarEmpty,
        });
        let home_icon = app.places.first().map(|p| p.icon_sm).unwrap_or(null_mut());
        let icon_sz = app.s(16);
        let ix = addr_r.left + app.s(10);
        let iy = addr_r.top + (addr_r.height() - icon_sz) / 2;
        if !home_icon.is_null() {
            DrawIconEx(mem_dc, ix, iy, home_icon, icon_sz, icon_sz, 0, null_mut(), DI_NORMAL);
        } else {
            draw_sidebar_icon(mem_dc, ix, iy, icon_sz, "Home", false);
        }
        draw_text(
            mem_dc,
            "Strona główna",
            RECT::new(ix + icon_sz + app.s(8), addr_r.top, addr_r.right - app.s(10), addr_r.bottom),
            app.font_reg,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
    } else {
        app.hit_rects.push(HitRect {
            rect: addr_r,
            region: HitRegion::AddressBarEmpty,
        });
        let path_str = app.tab().path.to_string_lossy().to_string();
        let segs = parse_breadcrumbs(&path_str);
        let mut bx = addr_r.left + app.s(10);
        for (i, seg) in segs.iter().enumerate() {
            let tw = measure_text_w(mem_dc, &seg.label, app.font_reg) + app.s(12);
            if bx + tw > addr_r.right - app.s(10) {
                break;
            }
            let seg_r = RECT::new(bx, addr_r.top + app.s(3), bx + tw, addr_r.bottom - app.s(3));
            let is_hov = app.hover == HitRegion::Breadcrumb(i);
            if is_hov {
                draw_round_rect(mem_dc, seg_r, app.s(6), rgb(0x3A, 0x3A, 0x3A), None);
            }
            draw_text(
                mem_dc,
                &seg.label,
                seg_r,
                app.font_reg,
                if is_hov || i + 1 == segs.len() {
                    COL_TEXT
                } else {
                    COL_TEXT_DIM
                },
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            app.hit_rects.push(HitRect {
                rect: seg_r,
                region: HitRegion::Breadcrumb(i),
            });
            bx += tw;
            if i + 1 < segs.len() {
                let sep_r = RECT::new(bx, addr_r.top, bx + app.s(12), addr_r.bottom);
                draw_text(
                    mem_dc,
                    "\u{E76C}",
                    sep_r,
                    app.font_icon_sm,
                    COL_TEXT_MUTED,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                bx += app.s(12);
            }
        }
    }

    draw_line(mem_dc, 0, nav_y + nav_bar_h, w, nav_y + nav_bar_h, COL_BORDER);

    // ---------------- 3. Flat Win11 Command Toolbar (#242424) ----------------
    let cmd_y = nav_y + nav_bar_h;
    fill_rect(mem_dc, RECT::new(0, cmd_y, w, cmd_y + cmd_bar_h), COL_CMD_BAR);
    let mut cx = app.s(10);
    let icon_sz = app.s(14);
    let btn_top = cmd_y + app.s(5);
    let btn_bot = cmd_y + cmd_bar_h - app.s(5);

    let app_s2 = app.s(2);
    let s4 = app.s(4);
    let s5 = app.s(5);
    let s6 = app.s(6);
    let s8 = app.s(8);
    let s9 = app.s(9);
    let s10 = app.s(10);
    let s14 = app.s(14);
    let sort_label = format!("Sortuj: {}", app.tab().sort_col.label());
    let font_reg = app.font_reg;
    let font_icon = app.font_icon;
    let font_icon_sm = app.font_icon_sm;
    let hover = app.hover.clone();
    let hit_rects = &mut app.hit_rects;

    // Helper closure for flat icon+label button using Segoe Fluent Icons
    let mut draw_cmd_btn = |glyph: &str, label: &str, region: HitRegion, show_label: bool, x: &mut i32| {
        let tw = if show_label {
            measure_text_w(mem_dc, label, font_reg) + s10
        } else {
            0
        };
        let extra_chev = if region == HitRegion::CmdSort { s14 } else { 0 };
        let bw = s10 + icon_sz + tw + extra_chev + s8;
        let r = RECT::new(*x, btn_top, *x + bw, btn_bot);
        let is_hov = hover == region;
        if is_hov {
            draw_round_rect(mem_dc, r, s5, COL_HOVER, None);
        }
        let tc = if region == HitRegion::CmdDelete && is_hov {
            COL_DANGER
        } else if region == HitRegion::CmdNew {
            rgb(0x60, 0xCD, 0xFF)
        } else {
            COL_TEXT
        };
        let label_c = if region == HitRegion::CmdDelete && is_hov {
            COL_DANGER
        } else {
            COL_TEXT
        };
        draw_text(
            mem_dc,
            glyph,
            RECT::new(r.left + s8, r.top, r.left + s8 + icon_sz + app_s2, r.bottom),
            font_icon,
            tc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        if show_label {
            draw_text(
                mem_dc,
                label,
                RECT::new(r.left + s9 + icon_sz + s6, r.top, r.right - extra_chev - s4, r.bottom),
                font_reg,
                label_c,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            if extra_chev > 0 {
                draw_text(
                    mem_dc,
                    "\u{E70D}",
                    RECT::new(r.right - extra_chev - s4, r.top, r.right - s4, r.bottom),
                    font_icon_sm,
                    COL_TEXT_DIM,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
        }
        hit_rects.push(HitRect { rect: r, region });
        *x += bw + app_s2;
    };

    draw_cmd_btn("\u{E710}", "Nowy", HitRegion::CmdNew, true, &mut cx);
    cx += s4;
    draw_line(mem_dc, cx, cmd_y + s10, cx, cmd_y + cmd_bar_h - s10, COL_BORDER_STRONG);
    cx += s6;

    draw_cmd_btn("\u{E8C6}", "", HitRegion::CmdCut, false, &mut cx);
    draw_cmd_btn("\u{E8C8}", "", HitRegion::CmdCopy, false, &mut cx);
    draw_cmd_btn("\u{E77F}", "", HitRegion::CmdPaste, false, &mut cx);
    draw_cmd_btn("\u{E8AC}", "", HitRegion::CmdRename, false, &mut cx);
    draw_cmd_btn("\u{E74D}", "", HitRegion::CmdDelete, false, &mut cx);

    cx += s4;
    draw_line(mem_dc, cx, cmd_y + s10, cx, cmd_y + cmd_bar_h - s10, COL_BORDER_STRONG);
    cx += s6;

    draw_cmd_btn("\u{F012}", "ZIP", HitRegion::CmdZip, true, &mut cx);
    draw_cmd_btn("\u{E8DE}", "Rozpakuj", HitRegion::CmdUnzip, true, &mut cx);

    cx += s4;
    draw_line(mem_dc, cx, cmd_y + s10, cx, cmd_y + cmd_bar_h - s10, COL_BORDER_STRONG);
    cx += s6;

    draw_cmd_btn("\u{E8CB}", &sort_label, HitRegion::CmdSort, true, &mut cx);
    draw_cmd_btn("\u{E756}", "Terminal", HitRegion::CmdTerminal, true, &mut cx);

    draw_line(mem_dc, 0, cmd_y + cmd_bar_h, w, cmd_y + cmd_bar_h, COL_BORDER);

    // ---------------- 4. Content Area ----------------
    let content_top = cmd_y + cmd_bar_h;
    let content_bottom = h - status_h;

    // 4a. Left Sidebar (#202020)
    fill_rect(
        mem_dc,
        RECT::new(0, content_top, sidebar_w, content_bottom),
        COL_SIDEBAR,
    );
    let mut sy = content_top + app.s(10);
    let tab_is_home = app.tab().is_home;
    let current_path_lower = app.tab().path.to_string_lossy().to_lowercase();

    // Collapsible: Przypięte
    let hdr_pin = RECT::new(app.s(8), sy, sidebar_w - app.s(8), sy + app.s(22));
    draw_text(
        mem_dc,
        if app.sb_pinned_open { "\u{E70D}" } else { "\u{E76C}" },
        RECT::new(app.s(10), sy, app.s(24), sy + app.s(22)),
        app.font_icon_sm,
        COL_TEXT_MUTED,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text(
        mem_dc,
        "Przypięte",
        RECT::new(app.s(26), sy, sidebar_w - app.s(8), sy + app.s(22)),
        app.font_small,
        COL_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    app.hit_rects.push(HitRect {
        rect: hdr_pin,
        region: HitRegion::SbSecPinned,
    });
    sy += app.s(24);

    if app.sb_pinned_open {
        for (i, place) in app.places.iter().enumerate() {
            let r = RECT::new(app.s(8), sy, sidebar_w - app.s(8), sy + app.s(28));
            let is_active = if place.label == "Home" {
                tab_is_home
            } else {
                !tab_is_home && place.path.to_string_lossy().to_lowercase() == current_path_lower
            };
            let is_hov = app.hover == HitRegion::SidebarPlace(i);
            if is_active {
                draw_round_rect(mem_dc, r, app.s(5), rgb(0x2D, 0x2D, 0x2D), None);
                fill_rect(
                    mem_dc,
                    RECT::new(r.left, r.top + app.s(7), r.left + app.s(3), r.bottom - app.s(7)),
                    COL_ACCENT,
                );
            } else if is_hov {
                draw_round_rect(mem_dc, r, app.s(5), COL_HOVER, None);
            }
            let sb_isz = app.s(16);
            if !place.icon_sm.is_null() {
                DrawIconEx(mem_dc, r.left + app.s(9), r.top + (r.height() - sb_isz) / 2, place.icon_sm, sb_isz, sb_isz, 0, null_mut(), DI_NORMAL);
            } else {
                draw_sidebar_icon(mem_dc, r.left + app.s(10), r.top + app.s(7), app.s(14), &place.label, false);
            }
            draw_text(
                mem_dc,
                &place.label,
                RECT::new(r.left + app.s(32), r.top, r.right - app.s(6), r.bottom),
                app.font_reg,
                if is_active { COL_TEXT } else { COL_TEXT_DIM },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            app.hit_rects.push(HitRect {
                rect: r,
                region: HitRegion::SidebarPlace(i),
            });
            sy += app.s(29);
        }
    }

    sy += app.s(6);
    draw_line(mem_dc, app.s(14), sy, sidebar_w - app.s(14), sy, COL_BORDER);
    sy += app.s(8);

    // Collapsible: Dyski
    let hdr_drv = RECT::new(app.s(8), sy, sidebar_w - app.s(8), sy + app.s(22));
    draw_text(
        mem_dc,
        if app.sb_drives_open { "\u{E70D}" } else { "\u{E76C}" },
        RECT::new(app.s(10), sy, app.s(24), sy + app.s(22)),
        app.font_icon_sm,
        COL_TEXT_MUTED,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text(
        mem_dc,
        "Dyski",
        RECT::new(app.s(26), sy, sidebar_w - app.s(8), sy + app.s(22)),
        app.font_small,
        COL_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    app.hit_rects.push(HitRect {
        rect: hdr_drv,
        region: HitRegion::SbSecDrives,
    });
    sy += app.s(24);

    if app.sb_drives_open {
        for (i, drv) in app.drives.iter().enumerate() {
            let r = RECT::new(app.s(8), sy, sidebar_w - app.s(8), sy + app.s(28));
            let is_active = !tab_is_home && drv.path.to_string_lossy().to_lowercase() == current_path_lower;
            let is_hov = app.hover == HitRegion::SidebarDrive(i);
            if is_active {
                draw_round_rect(mem_dc, r, app.s(5), rgb(0x2D, 0x2D, 0x2D), None);
                fill_rect(
                    mem_dc,
                    RECT::new(r.left, r.top + app.s(7), r.left + app.s(3), r.bottom - app.s(7)),
                    COL_ACCENT,
                );
            } else if is_hov {
                draw_round_rect(mem_dc, r, app.s(5), COL_HOVER, None);
            }
            let sb_isz = app.s(16);
            if !drv.icon_sm.is_null() {
                DrawIconEx(mem_dc, r.left + app.s(9), r.top + (r.height() - sb_isz) / 2, drv.icon_sm, sb_isz, sb_isz, 0, null_mut(), DI_NORMAL);
            } else {
                draw_sidebar_icon(mem_dc, r.left + app.s(10), r.top + app.s(7), app.s(14), &drv.label, true);
            }
            draw_text(
                mem_dc,
                &drv.label,
                RECT::new(r.left + app.s(32), r.top, r.right - app.s(6), r.bottom),
                app.font_reg,
                if is_active { COL_TEXT } else { COL_TEXT_DIM },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            app.hit_rects.push(HitRect {
                rect: r,
                region: HitRegion::SidebarDrive(i),
            });
            sy += app.s(29);
        }
    }

    sy += app.s(6);
    draw_line(mem_dc, app.s(14), sy, sidebar_w - app.s(14), sy, COL_BORDER);
    sy += app.s(8);

    // Collapsible: Tagi
    let hdr_tag = RECT::new(app.s(8), sy, sidebar_w - app.s(8), sy + app.s(22));
    draw_text(
        mem_dc,
        if app.sb_tags_open { "\u{E70D}" } else { "\u{E76C}" },
        RECT::new(app.s(10), sy, app.s(24), sy + app.s(22)),
        app.font_icon_sm,
        COL_TEXT_MUTED,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text(
        mem_dc,
        "Tagi",
        RECT::new(app.s(26), sy, sidebar_w - app.s(8), sy + app.s(22)),
        app.font_small,
        COL_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    app.hit_rects.push(HitRect {
        rect: hdr_tag,
        region: HitRegion::SbSecTags,
    });
    sy += app.s(24);

    if app.sb_tags_open && sy + app.s(26) < content_bottom {
        let tags: [(&str, u32); 3] = [
            ("Praca", rgb(0x3B, 0x82, 0xF6)),
            ("Zdjęcia", rgb(0x10, 0xB9, 0x81)),
            ("Ważne", rgb(0xF5, 0x9E, 0x0B)),
        ];
        for (i, (label, dot_col)) in tags.iter().enumerate() {
            if sy + app.s(26) > content_bottom {
                break;
            }
            let r = RECT::new(app.s(8), sy, sidebar_w - app.s(8), sy + app.s(26));
            if app.hover == HitRegion::SidebarTag(i) {
                draw_round_rect(mem_dc, r, app.s(5), COL_HOVER, None);
            }
            let br = CreateSolidBrush(*dot_col);
            let pen = CreatePen(PS_SOLID, 1, *dot_col);
            let ob = SelectObject(mem_dc, br);
            let op = SelectObject(mem_dc, pen);
            let dx = r.left + app.s(14);
            let dy = r.top + app.s(9);
            let ds = app.s(8);
            Ellipse(mem_dc, dx, dy, dx + ds, dy + ds);
            SelectObject(mem_dc, ob);
            SelectObject(mem_dc, op);
            DeleteObject(br);
            DeleteObject(pen);
            draw_text(
                mem_dc,
                label,
                RECT::new(r.left + app.s(32), r.top, r.right - app.s(6), r.bottom),
                app.font_reg,
                COL_TEXT_DIM,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            app.hit_rects.push(HitRect {
                rect: r,
                region: HitRegion::SidebarTag(i),
            });
            sy += app.s(26);
        }
    }

    // Sidebar vertical divider
    draw_line(mem_dc, sidebar_w, content_top, sidebar_w, content_bottom, COL_BORDER);

    // 4b. Main Content: Home Dashboard (Files Community style) OR Folder List
    let list_x = sidebar_w + 1;
    let list_w = (w - list_x).max(100);
    if tab_is_home {
        fill_rect(
            mem_dc,
            RECT::new(list_x, content_top, w, content_bottom),
            COL_BG,
        );
        let pad_x = app.s(24);
        let mut hy = content_top + app.s(18);
        let max_x = w - pad_x;

        // --- Section 1: Szybki dostęp (collapsible 128x96 cards) ---
        let sec_q_r = RECT::new(list_x + pad_x, hy, list_x + pad_x + app.s(180), hy + app.s(24));
        draw_text(
            mem_dc,
            if app.home_quick_open { "\u{E70D}" } else { "\u{E70E}" },
            RECT::new(sec_q_r.left, hy, sec_q_r.left + app.s(16), hy + app.s(24)),
            app.font_icon_sm,
            COL_TEXT_DIM,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            mem_dc,
            "Szybki dostęp",
            RECT::new(sec_q_r.left + app.s(22), hy, sec_q_r.right, hy + app.s(24)),
            app.font_semi,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        app.hit_rects.push(HitRect {
            rect: sec_q_r,
            region: HitRegion::HomeSecQuick,
        });
        hy += app.s(34);

        if app.home_quick_open {
            let cw = app.s(128);
            let ch = app.s(96);
            let gap = app.s(12);
            let mut qx = list_x + pad_x;
            let quick_labels = ["Pulpit", "Pobrane", "Dokumenty", "Obrazy", "Muzyka", "Wideo", "FerrisBar", "Kosz"];
            for (i, label) in quick_labels.iter().enumerate() {
                if qx + cw > max_x && qx > list_x + pad_x {
                    qx = list_x + pad_x;
                    hy += ch + gap;
                }
                if hy + ch > content_bottom {
                    break;
                }
                let card_r = RECT::new(qx, hy, qx + cw, hy + ch);
                let is_hov = app.hover == HitRegion::HomeQuickCard(i);
                draw_round_rect(
                    mem_dc,
                    card_r,
                    app.s(8),
                    if is_hov { rgb(0x2E, 0x2E, 0x2E) } else { rgb(0x25, 0x25, 0x25) },
                    Some(if is_hov { rgb(0x45, 0x45, 0x45) } else { rgb(0x33, 0x33, 0x33) }),
                );
                // Top-right subtle pin glyph
                if *label != "Kosz" {
                    draw_text(
                        mem_dc,
                        "\u{E718}",
                        RECT::new(card_r.right - app.s(22), card_r.top + app.s(6), card_r.right - app.s(6), card_r.top + app.s(22)),
                        app.font_icon_sm,
                        rgb(0x66, 0x66, 0x66),
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                }
                let isz = app.s(32);
                let hicon = if *label == "Kosz" {
                    app.recycle_icon_lg
                } else {
                    app.places.get(i + 1).map(|p| p.icon_lg).unwrap_or(null_mut())
                };
                if !hicon.is_null() {
                    DrawIconEx(
                        mem_dc,
                        card_r.left + (cw - isz) / 2,
                        card_r.top + app.s(20),
                        hicon,
                        isz,
                        isz,
                        0,
                        null_mut(),
                        DI_NORMAL,
                    );
                } else {
                    draw_sidebar_icon(
                        mem_dc,
                        card_r.left + (cw - isz) / 2,
                        card_r.top + app.s(20),
                        isz,
                        label,
                        false,
                    );
                }
                draw_text(
                    mem_dc,
                    label,
                    RECT::new(card_r.left + app.s(6), card_r.top + app.s(62), card_r.right - app.s(6), card_r.bottom - app.s(10)),
                    app.font_reg,
                    COL_TEXT,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                app.hit_rects.push(HitRect {
                    rect: card_r,
                    region: HitRegion::HomeQuickCard(i),
                });
                qx += cw + gap;
            }
            hy += ch + app.s(24);
        }

        // --- Section 2: Dyski (collapsible 240x74 wide cards) ---
        if hy + app.s(30) < content_bottom {
            let sec_d_r = RECT::new(list_x + pad_x, hy, list_x + pad_x + app.s(180), hy + app.s(24));
            draw_text(
                mem_dc,
                if app.home_drives_open { "\u{E70D}" } else { "\u{E70E}" },
                RECT::new(sec_d_r.left, hy, sec_d_r.left + app.s(16), hy + app.s(24)),
                app.font_icon_sm,
                COL_TEXT_DIM,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            draw_text(
                mem_dc,
                "Dyski",
                RECT::new(sec_d_r.left + app.s(22), hy, sec_d_r.right, hy + app.s(24)),
                app.font_semi,
                COL_TEXT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            app.hit_rects.push(HitRect {
                rect: sec_d_r,
                region: HitRegion::HomeSecDrives,
            });
            hy += app.s(34);

            if app.home_drives_open {
                let dw = app.s(248);
                let dh = app.s(74);
                let gap = app.s(12);
                let mut dx = list_x + pad_x;
                for (i, drv) in app.drives.iter().enumerate() {
                    if dx + dw > max_x && dx > list_x + pad_x {
                        dx = list_x + pad_x;
                        hy += dh + gap;
                    }
                    if hy + dh > content_bottom {
                        break;
                    }
                    let cr = RECT::new(dx, hy, dx + dw, hy + dh);
                    let is_hov = app.hover == HitRegion::HomeDriveCard(i);
                    draw_round_rect(
                        mem_dc,
                        cr,
                        app.s(8),
                        if is_hov { rgb(0x2E, 0x2E, 0x2E) } else { rgb(0x25, 0x25, 0x25) },
                        Some(if is_hov { rgb(0x45, 0x45, 0x45) } else { rgb(0x33, 0x33, 0x33) }),
                    );
                    let disz = app.s(32);
                    if !drv.icon_lg.is_null() {
                        DrawIconEx(
                            mem_dc,
                            cr.left + app.s(12),
                            cr.top + (dh - disz) / 2,
                            drv.icon_lg,
                            disz,
                            disz,
                            0,
                            null_mut(),
                            DI_NORMAL,
                        );
                    } else {
                        draw_sidebar_icon(mem_dc, cr.left + app.s(14), cr.top + app.s(22), app.s(28), &drv.label, true);
                    }
                    draw_text(
                        mem_dc,
                        &drv.label,
                        RECT::new(cr.left + app.s(54), cr.top + app.s(12), cr.right - app.s(12), cr.top + app.s(32)),
                        app.font_semi,
                        COL_TEXT,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    );
                    let bar_l = cr.left + app.s(54);
                    let bar_r = cr.right - app.s(14);
                    let bar_t = cr.top + app.s(38);
                    let bar_h = app.s(5);
                    draw_round_rect(mem_dc, RECT::new(bar_l, bar_t, bar_r, bar_t + bar_h), app.s(3), rgb(0x3A, 0x3A, 0x3A), None);
                    let used_ratio = if drv.total_bytes > 0 {
                        (drv.total_bytes.saturating_sub(drv.free_bytes) as f64 / drv.total_bytes as f64).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let fill_w = ((bar_r - bar_l) as f64 * used_ratio) as i32;
                    if fill_w > 0 {
                        let bar_col = if used_ratio > 0.85 { rgb(0xF5, 0x9E, 0x0B) } else { COL_ACCENT };
                        draw_round_rect(mem_dc, RECT::new(bar_l, bar_t, bar_l + fill_w, bar_t + bar_h), app.s(3), bar_col, None);
                    }
                    let cap_txt = if drv.total_bytes > 0 {
                        format!("{} wolnych z {}", format_gb_pl(drv.free_bytes), format_gb_pl(drv.total_bytes))
                    } else {
                        "Dysk lokalny".to_string()
                    };
                    draw_text(
                        mem_dc,
                        &cap_txt,
                        RECT::new(bar_l, cr.top + app.s(46), bar_r, cr.bottom - app.s(8)),
                        app.font_small,
                        COL_TEXT_DIM,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    );
                    app.hit_rects.push(HitRect {
                        rect: cr,
                        region: HitRegion::HomeDriveCard(i),
                    });
                    dx += dw + gap;
                }
                hy += dh + app.s(24);
            }
        }

        // --- Section 3: Ostatnie pliki (collapsible list) ---
        if hy + app.s(30) < content_bottom {
            let sec_r_r = RECT::new(list_x + pad_x, hy, list_x + pad_x + app.s(180), hy + app.s(24));
            draw_text(
                mem_dc,
                if app.home_recent_open { "\u{E70D}" } else { "\u{E70E}" },
                RECT::new(sec_r_r.left, hy, sec_r_r.left + app.s(16), hy + app.s(24)),
                app.font_icon_sm,
                COL_TEXT_DIM,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            draw_text(
                mem_dc,
                "Ostatnie pliki",
                RECT::new(sec_r_r.left + app.s(22), hy, sec_r_r.right, hy + app.s(24)),
                app.font_semi,
                COL_TEXT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            app.hit_rects.push(HitRect {
                rect: sec_r_r,
                region: HitRegion::HomeSecRecent,
            });
            hy += app.s(30);

            if app.home_recent_open {
                let row_h = app.s(28);
                let icon_sz = app.s(16);
                let date_w = app.s(130);
                let loc_w = app.s(96);
                let sz_w = app.s(84);
                let pad_r = app.s(16);
                let pad_5 = app.s(5);
                let pad_6 = app.s(6);
                let pad_8 = app.s(8);
                let pad_2 = app.s(2);
                let icon_cache = &mut app.icon_cache;
                let real_cache_guard = app.real_icon_cache.lock().ok();
                let hit_rects = &mut app.hit_rects;
                let recent = &app.recent_files;
                let font_reg = app.font_reg;
                let font_small = app.font_small;
                let hover = &app.hover;
                for (i, item) in recent.iter().enumerate() {
                    if hy + row_h > content_bottom - pad_6 {
                        break;
                    }
                    let rr = RECT::new(list_x + pad_x, hy, max_x, hy + row_h);
                    if *hover == HitRegion::HomeRecentFile(i) {
                        draw_round_rect(mem_dc, rr, pad_5, rgb(0x28, 0x28, 0x28), None);
                    }
                    let real_hicon = if has_real_app_icon_ext(&item.name) {
                        let key = item.path.to_string_lossy().to_lowercase();
                        real_cache_guard
                            .as_ref()
                            .and_then(|g| g.get(&key).copied())
                            .filter(|&raw| raw != 0)
                            .map(|raw| raw as HICON)
                    } else {
                        None
                    };
                    let hicon = real_hicon.unwrap_or_else(|| AppState::get_icon_cached(icon_cache, &item.name, false));
                    let ix = rr.left + pad_8;
                    let iy = hy + (row_h - icon_sz) / 2;
                    if !hicon.is_null() {
                        DrawIconEx(mem_dc, ix, iy, hicon, icon_sz, icon_sz, 0, null_mut(), DI_NORMAL);
                    } else {
                        draw_fallback_icon(mem_dc, ix, iy, icon_sz, false);
                    }
                    let name_r = rr.right - date_w - loc_w - sz_w - pad_r;
                    draw_text(
                        mem_dc,
                        &item.name,
                        RECT::new(ix + icon_sz + pad_8, hy, name_r, hy + row_h),
                        font_reg,
                        COL_TEXT,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    );
                    draw_text(
                        mem_dc,
                        &item.parent_label,
                        RECT::new(name_r + pad_6, hy, name_r + loc_w, hy + row_h),
                        font_small,
                        COL_TEXT_MUTED,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                    );
                    draw_text(
                        mem_dc,
                        &item.date_str,
                        RECT::new(name_r + loc_w + pad_6, hy, rr.right - sz_w - pad_8, hy + row_h),
                        font_small,
                        COL_TEXT_DIM,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                    );
                    draw_text(
                        mem_dc,
                        &item.size_str,
                        RECT::new(rr.right - sz_w, hy, rr.right - pad_8, hy + row_h),
                        font_small,
                        COL_TEXT_DIM,
                        DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                    );
                    hit_rects.push(HitRect {
                        rect: rr,
                        region: HitRegion::HomeRecentFile(i),
                    });
                    hy += row_h + pad_2;
                }
            }
        }
    } else {
    let col_hdr_h = app.s(28);
    let list_top = content_top + col_hdr_h;
    app.list_viewport_h = (content_bottom - list_top).max(1);

    // Column widths
    let col_date_w = app.s(144);
    let col_type_w = app.s(118);
    let col_size_w = app.s(98);
    let col_name_w = (list_w - col_date_w - col_type_w - col_size_w - app.s(16)).max(app.s(120));

    let x_name = list_x;
    let x_date = x_name + col_name_w;
    let x_type = x_date + col_date_w;
    let x_size = x_type + col_type_w;

    // Column header bar
    fill_rect(
        mem_dc,
        RECT::new(list_x, content_top, w, list_top),
        COL_BG,
    );
    let cols = [
        ("Nazwa", SortCol::Name, x_name + app.s(16), x_date - app.s(6), DT_LEFT),
        ("Data modyfikacji", SortCol::Date, x_date + app.s(6), x_type - app.s(6), DT_LEFT),
        ("Typ", SortCol::Type, x_type + app.s(6), x_size - app.s(6), DT_LEFT),
        ("Rozmiar", SortCol::Size, x_size + app.s(6), w - app.s(16), DT_RIGHT),
    ];
    for (title, col, l, r, align) in cols {
        let cr = RECT::new(l, content_top, r, list_top);
        let active = app.tab().sort_col == col;
        let label = if active {
            format!("{} {}", title, if app.tab().sort_asc { "▲" } else { "▼" })
        } else {
            title.to_string()
        };
        draw_text(
            mem_dc,
            &label,
            cr,
            app.font_small,
            if active { COL_TEXT } else { COL_TEXT_DIM },
            align | DT_VCENTER | DT_SINGLELINE,
        );
        app.hit_rects.push(HitRect {
            rect: cr,
            region: HitRegion::ColHeader(col),
        });
    }
    // Faint vertical column header dividers
    draw_line(mem_dc, x_date, content_top + app.s(6), x_date, list_top - app.s(6), COL_BORDER);
    draw_line(mem_dc, x_type, content_top + app.s(6), x_type, list_top - app.s(6), COL_BORDER);
    draw_line(mem_dc, x_size, content_top + app.s(6), x_size, list_top - app.s(6), COL_BORDER);
    draw_line(mem_dc, list_x, list_top, w, list_top, COL_BORDER);

    // Rows
    let row_h = app.s(30);
    let hdr_h = app.s(28);
    let total_content_h: i32 = app
        .tab()
        .rows
        .iter()
        .map(|row| match row {
            ListRow::Header(_, _) => hdr_h,
            ListRow::Item(_) => row_h,
        })
        .sum();
    app.max_scroll = (total_content_h - app.list_viewport_h).max(0);
    if app.tab().scroll_y > app.max_scroll {
        app.tab_mut().scroll_y = app.max_scroll;
    }
    if app.tab().scroll_y < 0 {
        app.tab_mut().scroll_y = 0;
    }

    let s4 = app.s(4);
    let s6 = app.s(6);
    let s8 = app.s(8);
    let s10 = app.s(10);
    let s12 = app.s(12);
    let s16 = app.s(16);
    let s18 = app.s(18);
    let s24 = app.s(24);
    let s26 = app.s(26);
    let s28 = app.s(28);
    let s34 = app.s(34);
    let s40 = app.s(40);
    let s60 = app.s(60);
    let scroll_y = app.tabs[app.active_tab].scroll_y;
    let active_tab = &app.tabs[app.active_tab];
    let icon_cache = &mut app.icon_cache;
    let real_cache_guard = app.real_icon_cache.lock().ok();
    let hit_rects = &mut app.hit_rects;
    let font_reg = app.font_reg;
    let font_semi = app.font_semi;
    let font_icon_sm = app.font_icon_sm;
    let hover = &app.hover;
    let clipboard_ref = &app.clipboard;

    if let Some(err) = active_tab.load_error.as_deref() {
        draw_text(
            mem_dc,
            err,
            RECT::new(list_x + s24, list_top + s24, w - s24, list_top + s60),
            font_reg,
            COL_DANGER,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    } else if active_tab.rows.is_empty() {
        let empty_msg = if active_tab.search.is_empty() {
            "Ten folder jest pusty."
        } else {
            "Brak elementów pasujących do filtra."
        };
        draw_text(
            mem_dc,
            empty_msg,
            RECT::new(list_x, list_top + s24, w, list_top + s60),
            font_reg,
            COL_TEXT_MUTED,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    } else {
        let mut ry = list_top - scroll_y;
        for row in &active_tab.rows {
            if ry >= content_bottom {
                break;
            }
            match *row {
                ListRow::Header(group, _count) => {
                    if ry + hdr_h > list_top {
                        let clipped_top = ry.max(list_top);
                        let clipped_bot = (ry + hdr_h).min(content_bottom);
                        draw_text(
                            mem_dc,
                            "\u{E70D}",
                            RECT::new(list_x + s12, clipped_top, list_x + s26, clipped_bot),
                            font_icon_sm,
                            COL_TEXT_DIM,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                        );
                        let label = group.label();
                        let tw = measure_text_w(mem_dc, label, font_semi);
                        draw_text(
                            mem_dc,
                            label,
                            RECT::new(list_x + s28, clipped_top, list_x + s34 + tw, clipped_bot),
                            font_semi,
                            COL_TEXT_GROUP,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                        );
                        let line_y = (clipped_top + clipped_bot) / 2;
                        if list_x + s40 + tw < w - s18 {
                            draw_line(
                                mem_dc,
                                list_x + s40 + tw,
                                line_y,
                                w - s18,
                                line_y,
                                COL_BORDER,
                            );
                        }
                    }
                    ry += hdr_h;
                }
                ListRow::Item(idx) => {
                    if ry + row_h > list_top {
                        let entry = &active_tab.filtered_entries[idx];
                        let rr = RECT::new(list_x + s6, ry + 1, w - s10, ry + row_h - 1);
                        let is_sel = active_tab.is_selected(idx);
                        let is_hov = *hover == HitRegion::Row(idx);
                        if is_sel {
                            draw_round_rect(mem_dc, rr, s4, COL_SELECTED, Some(COL_SELECTED_BORDER));
                        } else if is_hov {
                            draw_round_rect(mem_dc, rr, s4, COL_ROW_HOVER, None);
                        }

                        // Real async app icon if resolved, else instant cached extension icon
                        let icon_size = s16;
                        let ix = x_name + s16;
                        let iy = ry + (row_h - icon_size) / 2;
                        let real_hicon = if !entry.is_dir && has_real_app_icon_ext(&entry.name) {
                            let key = entry.path.to_string_lossy().to_lowercase();
                            real_cache_guard
                                .as_ref()
                                .and_then(|g| g.get(&key).copied())
                                .filter(|&raw| raw != 0)
                                .map(|raw| raw as HICON)
                        } else {
                            None
                        };
                        let hicon = real_hicon.unwrap_or_else(|| AppState::get_icon_cached(icon_cache, &entry.name, entry.is_dir));
                        if !hicon.is_null() {
                            DrawIconEx(
                                mem_dc,
                                ix,
                                iy,
                                hicon,
                                icon_size,
                                icon_size,
                                0,
                                null_mut(),
                                DI_NORMAL,
                            );
                        } else {
                            draw_fallback_icon(mem_dc, ix, iy, icon_size, entry.is_dir);
                        }

                        // Columns — pre-formatted cached strings, Regular (400) weight
                        let is_cut = clipboard_ref
                            .as_ref()
                            .map(|c| c.op == ClipboardOp::Cut && c.contains_path(&entry.path))
                            .unwrap_or(false);
                        draw_text(
                            mem_dc,
                            &entry.name,
                            RECT::new(ix + icon_size + s8, ry, x_date - s8, ry + row_h),
                            font_reg,
                            if is_cut { COL_TEXT_DIM } else { COL_TEXT },
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                        draw_text(
                            mem_dc,
                            &entry.date_str,
                            RECT::new(x_date + s6, ry, x_type - s8, ry + row_h),
                            font_reg,
                            COL_TEXT_DIM,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                        );
                        draw_text(
                            mem_dc,
                            &entry.type_label,
                            RECT::new(x_type + s6, ry, x_size - s8, ry + row_h),
                            font_reg,
                            COL_TEXT_DIM,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                        draw_text(
                            mem_dc,
                            &entry.size_str,
                            RECT::new(x_size + s6, ry, w - s16, ry + row_h),
                            font_reg,
                            COL_TEXT_DIM,
                            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                        );

                        let hit_top = ry.max(list_top);
                        let hit_bot = (ry + row_h).min(content_bottom);
                        if hit_bot > hit_top {
                            hit_rects.push(HitRect {
                                rect: RECT::new(list_x, hit_top, w, hit_bot),
                                region: HitRegion::Row(idx),
                            });
                        }
                    }
                    ry += row_h;
                }
            }
        }
    }

    // Sleek Win11 rounded scrollbar thumb
    if app.max_scroll > 0 {
        let track_h = app.list_viewport_h - app.s(8);
        let thumb_h = ((track_h as f64 * app.list_viewport_h as f64) / total_content_h.max(1) as f64)
            .max(app.s(30) as f64) as i32;
        let ratio = scroll_y as f64 / app.max_scroll as f64;
        let thumb_y = list_top + app.s(4) + ((track_h - thumb_h).max(0) as f64 * ratio) as i32;
        draw_round_rect(
            mem_dc,
            RECT::new(w - app.s(8), thumb_y, w - app.s(3), thumb_y + thumb_h),
            app.s(5),
            rgb(0x52, 0x52, 0x52),
            None,
        );
    }
    } // end else (folder list view)

    // ---------------- 5. New Folder Inline Overlay ----------------
    if app.focus == FocusTarget::NewFolder {
        let mw = app.s(360);
        let mh = app.s(108);
        let mx = (w - mw) / 2;
        let my = (h - mh) / 2;
        let modal_r = RECT::new(mx, my, mx + mw, my + mh);
        draw_round_rect(mem_dc, modal_r, app.s(8), COL_SURFACE, Some(COL_ACCENT));
        draw_text(
            mem_dc,
            "Nowy folder — wpisz nazwę (Enter / Esc)",
            RECT::new(mx + app.s(16), my + app.s(12), mx + mw - app.s(16), my + app.s(34)),
            app.font_semi,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let inp_r = RECT::new(mx + app.s(16), my + app.s(46), mx + mw - app.s(16), my + app.s(80));
        draw_round_rect(mem_dc, inp_r, app.s(6), COL_BG, Some(COL_ACCENT));
        let txt = format!("{}|", app.new_folder_input);
        draw_text(
            mem_dc,
            &txt,
            RECT::new(inp_r.left + app.s(10), inp_r.top, inp_r.right - app.s(10), inp_r.bottom),
            app.font_reg,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
    }

    // ---------------- 5b. Rename Dark Prompt Modal ----------------
    if app.focus == FocusTarget::Rename {
        let has_err = app.rename_error.is_some();
        let mw = app.s(400);
        let mh = if has_err { app.s(132) } else { app.s(108) };
        let mx = (w - mw) / 2;
        let my = (h - mh) / 2;
        let modal_r = RECT::new(mx, my, mx + mw, my + mh);
        draw_round_rect(
            mem_dc,
            modal_r,
            app.s(8),
            COL_SURFACE,
            Some(if has_err { COL_DANGER } else { COL_ACCENT }),
        );
        draw_text(
            mem_dc,
            "Zmień nazwę — wpisz nową nazwę (Enter / Esc)",
            RECT::new(mx + app.s(16), my + app.s(12), mx + mw - app.s(16), my + app.s(34)),
            app.font_semi,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        let inp_r = RECT::new(mx + app.s(16), my + app.s(46), mx + mw - app.s(16), my + app.s(80));
        draw_round_rect(
            mem_dc,
            inp_r,
            app.s(6),
            COL_BG,
            Some(if has_err { COL_DANGER } else { COL_ACCENT }),
        );
        let txt = format!("{}|", app.rename_input);
        draw_text(
            mem_dc,
            &txt,
            RECT::new(inp_r.left + app.s(10), inp_r.top, inp_r.right - app.s(10), inp_r.bottom),
            app.font_reg,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        if let Some(err) = &app.rename_error {
            draw_text(
                mem_dc,
                err,
                RECT::new(mx + app.s(16), my + app.s(88), mx + mw - app.s(16), my + app.s(118)),
                app.font_small,
                COL_DANGER,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
    }

    // ---------------- 6. Status Bar (#202020) ----------------
    draw_line(mem_dc, 0, content_bottom, w, content_bottom, COL_BORDER);
    fill_rect(mem_dc, RECT::new(0, content_bottom + 1, w, h), COL_SIDEBAR);
    let sel_count = app.tab().selected_indices.len();
    let st_left = if sel_count > 1 {
        format!("Elementy: {} | Wybrano: {}", app.tab().filtered_entries.len(), sel_count)
    } else {
        status_text(app.tab().filtered_entries.len(), app.tab().selected_entry())
    };
    draw_text(
        mem_dc,
        &st_left,
        RECT::new(app.s(12), content_bottom, w / 2 + app.s(120), h),
        app.font_small,
        COL_TEXT_DIM,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    if let Some(msg) = &app.status_msg {
        draw_text(
            mem_dc,
            msg,
            RECT::new(w / 2, content_bottom, w - app.s(12), h),
            app.font_small,
            COL_ACCENT,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    }

    // ---------------- 7. Right-Click Dark Context Menu ----------------
    if let Some(menu) = &app.context_menu {
        enum MenuEntry {
            Item {
                label: &'static str,
                action: ContextAction,
                enabled: bool,
                danger: bool,
            },
            Sep,
        }

        let target_entry = menu
            .target_idx
            .and_then(|i| app.tab().filtered_entries.get(i));
        let has_target = target_entry.is_some();
        let is_zip = target_entry
            .map(|e| !e.is_dir && is_zip_name(&e.name))
            .unwrap_or(false);
        let has_clip = app.clipboard.is_some();

        let mut items = Vec::new();
        if let Some(place_idx) = menu.sidebar_place_idx {
            let is_custom = app
                .places
                .get(place_idx)
                .map(|p| p.is_custom_pin)
                .unwrap_or(false);
            items.push(MenuEntry::Item {
                label: "Otwórz",
                action: ContextAction::Open,
                enabled: true,
                danger: false,
            });
            items.push(MenuEntry::Item {
                label: "Otwórz w nowej karcie",
                action: ContextAction::OpenInNewTab,
                enabled: true,
                danger: false,
            });
            items.push(MenuEntry::Item {
                label: "Otwórz w Terminalu",
                action: ContextAction::TerminalHere,
                enabled: true,
                danger: false,
            });
            items.push(MenuEntry::Item {
                label: "Kopiuj ścieżkę",
                action: ContextAction::CopyPath,
                enabled: true,
                danger: false,
            });
            items.push(MenuEntry::Sep);
            items.push(MenuEntry::Item {
                label: "Odepnij z paska bocznego",
                action: ContextAction::UnpinFromSidebar,
                enabled: is_custom,
                danger: is_custom,
            });
        } else if let Some(entry) = target_entry {
            if entry.is_dir {
                items.push(MenuEntry::Item {
                    label: "Otwórz",
                    action: ContextAction::Open,
                    enabled: true,
                    danger: false,
                });
                items.push(MenuEntry::Item {
                    label: "Otwórz w nowej karcie",
                    action: ContextAction::OpenInNewTab,
                    enabled: true,
                    danger: false,
                });
                items.push(MenuEntry::Item {
                    label: "Przypnij do paska bocznego",
                    action: ContextAction::PinToSidebar,
                    enabled: true,
                    danger: false,
                });
                items.push(MenuEntry::Item {
                    label: "Otwórz w Terminalu",
                    action: ContextAction::TerminalHere,
                    enabled: true,
                    danger: false,
                });
                items.push(MenuEntry::Sep);
                items.push(MenuEntry::Item {
                    label: "Wytnij (Ctrl+X)",
                    action: ContextAction::Cut,
                    enabled: true,
                    danger: false,
                });
                items.push(MenuEntry::Item {
                    label: "Kopiuj (Ctrl+C)",
                    action: ContextAction::Copy,
                    enabled: true,
                    danger: false,
                });
                items.push(MenuEntry::Item {
                    label: "Zmień nazwę (F2)",
                    action: ContextAction::Rename,
                    enabled: true,
                    danger: false,
                });
                items.push(MenuEntry::Item {
                    label: "Kopiuj ścieżkę",
                    action: ContextAction::CopyPath,
                    enabled: true,
                    danger: false,
                });
                items.push(MenuEntry::Sep);
                items.push(MenuEntry::Item {
                    label: "Spakuj ZIP",
                    action: ContextAction::Zip,
                    enabled: true,
                    danger: false,
                });
                items.push(MenuEntry::Sep);
                items.push(MenuEntry::Item {
                    label: "Usuń (Del)",
                    action: ContextAction::Delete,
                    enabled: true,
                    danger: true,
                });
                items.push(MenuEntry::Sep);
                items.push(MenuEntry::Item {
                    label: "Właściwości (Alt+Enter)",
                    action: ContextAction::Properties,
                    enabled: true,
                    danger: false,
                });
            } else {
                items.push(MenuEntry::Item {
                    label: "Otwórz",
                    action: ContextAction::Open,
                    enabled: true,
                    danger: false,
                });
                items.push(MenuEntry::Item {
                    label: "Otwórz za pomocą…",
                    action: ContextAction::OpenWith,
                    enabled: true,
                    danger: false,
                });
                items.push(MenuEntry::Sep);
                items.push(MenuEntry::Item {
                    label: "Wytnij (Ctrl+X)",
                    action: ContextAction::Cut,
                    enabled: true,
                    danger: false,
                });
                items.push(MenuEntry::Item {
                    label: "Kopiuj (Ctrl+C)",
                    action: ContextAction::Copy,
                    enabled: true,
                    danger: false,
                });
                items.push(MenuEntry::Item {
                    label: "Zmień nazwę (F2)",
                    action: ContextAction::Rename,
                    enabled: true,
                    danger: false,
                });
                items.push(MenuEntry::Item {
                    label: "Kopiuj ścieżkę",
                    action: ContextAction::CopyPath,
                    enabled: true,
                    danger: false,
                });
                items.push(MenuEntry::Sep);
                items.push(MenuEntry::Item {
                    label: "Spakuj ZIP",
                    action: ContextAction::Zip,
                    enabled: true,
                    danger: false,
                });
                if is_zip {
                    items.push(MenuEntry::Item {
                        label: "Rozpakuj ZIP",
                        action: ContextAction::Unzip,
                        enabled: true,
                        danger: false,
                    });
                }
                items.push(MenuEntry::Sep);
                items.push(MenuEntry::Item {
                    label: "Usuń (Del)",
                    action: ContextAction::Delete,
                    enabled: true,
                    danger: true,
                });
                items.push(MenuEntry::Sep);
                items.push(MenuEntry::Item {
                    label: "Właściwości (Alt+Enter)",
                    action: ContextAction::Properties,
                    enabled: true,
                    danger: false,
                });
            }
        } else {
            items.push(MenuEntry::Item {
                label: "Wklej (Ctrl+V)",
                action: ContextAction::Paste,
                enabled: has_clip,
                danger: false,
            });
            items.push(MenuEntry::Item {
                label: "Terminal tutaj",
                action: ContextAction::TerminalHere,
                enabled: true,
                danger: false,
            });
            items.push(MenuEntry::Item {
                label: "Kopiuj ścieżkę",
                action: ContextAction::CopyPath,
                enabled: true,
                danger: false,
            });
        }

        let menu_w = app.s(236);
        let item_h = app.s(28);
        let sep_h = app.s(9);
        let pad_y = app.s(6);
        let menu_h: i32 = pad_y * 2
            + items
                .iter()
                .map(|it| match it {
                    MenuEntry::Item { .. } => item_h,
                    MenuEntry::Sep => sep_h,
                })
                .sum::<i32>();

        let mx = menu.x.min((w - menu_w - app.s(6)).max(app.s(4))).max(app.s(4));
        let my = menu.y.min((h - menu_h - app.s(6)).max(app.s(4))).max(app.s(4));
        let menu_r = RECT::new(mx, my, mx + menu_w, my + menu_h);

        // Subtle drop shadow
        draw_round_rect(
            mem_dc,
            RECT::new(mx + app.s(3), my + app.s(3), mx + menu_w + app.s(3), my + menu_h + app.s(3)),
            app.s(8),
            rgb(0x0D, 0x10, 0x12),
            None,
        );
        draw_round_rect(mem_dc, menu_r, app.s(8), COL_SURFACE, Some(COL_BORDER_STRONG));

        app.hit_rects.push(HitRect {
            rect: menu_r,
            region: HitRegion::ContextMenuBg,
        });

        let mut cy = my + pad_y;
        for it in items {
            match it {
                MenuEntry::Sep => {
                    let ly = cy + sep_h / 2;
                    draw_line(mem_dc, mx + app.s(10), ly, mx + menu_w - app.s(10), ly, COL_BORDER);
                    cy += sep_h;
                }
                MenuEntry::Item {
                    label,
                    action,
                    enabled,
                    danger,
                } => {
                    let ir = RECT::new(mx + app.s(5), cy, mx + menu_w - app.s(5), cy + item_h);
                    let is_hov = enabled && app.hover == HitRegion::ContextItem(action);
                    if is_hov {
                        draw_round_rect(mem_dc, ir, app.s(5), COL_HOVER, None);
                    }
                    let tc = if !enabled {
                        COL_TEXT_MUTED
                    } else if danger && is_hov {
                        COL_DANGER
                    } else {
                        COL_TEXT
                    };
                    draw_text(
                        mem_dc,
                        label,
                        RECT::new(ir.left + app.s(10), ir.top, ir.right - app.s(10), ir.bottom),
                        app.font_reg,
                        tc,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                    );
                    if enabled {
                        app.hit_rects.push(HitRect {
                            rect: ir,
                            region: HitRegion::ContextItem(action),
                        });
                    }
                    cy += item_h;
                }
            }
        }
    }

    // Blit cached back buffer to screen
    BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
}

// ============================================================================
// Window Procedure
// ============================================================================
unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;

    match msg {
        WM_CREATE => {
            let dark: i32 = 1;
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<i32>() as DWORD,
            );
            let corner: i32 = DWMWCP_ROUND;
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<i32>() as DWORD,
            );
            let border_color: u32 = 0x0030_3030;
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                &border_color as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as DWORD,
            );
            let caption_color: u32 = COL_SIDEBAR;
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_COLOR,
                &caption_color as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<u32>() as DWORD,
            );
            DragAcceptFiles(hwnd, 1);
            0
        }
        WM_ERASEBKGND => {
            let mut rc = RECT::default();
            if GetClientRect(hwnd, &mut rc) != 0 && rc.width() > 0 && rc.height() > 0 {
                fill_rect(wparam as HDC, rc, COL_BG);
            }
            1
        }
        WM_APP_ICON_READY => {
            if !ptr.is_null() {
                (*ptr).repaint();
            }
            0
        }
        WM_APP_ARCHIVE_DONE => {
            if lparam != 0 {
                let done = Box::from_raw(lparam as *mut ArchiveDoneMsg);
                if !ptr.is_null() {
                    let app = &mut *ptr;
                    if done.reload {
                        for tab in &mut app.tabs {
                            if tab.path == done.parent {
                                tab.reload();
                            }
                        }
                    }
                    app.set_status(done.status);
                }
            }
            0
        }
        WM_NCPAINT => 0,
        WM_NCACTIVATE => 1,
        WM_NCCALCSIZE => {
            if wparam != 0 {
                if IsZoomed(hwnd) != 0 {
                    let params = &mut *(lparam as *mut NCCALCSIZE_PARAMS);
                    let pad = GetSystemMetrics(SM_CXPADDEDBORDER);
                    let fx = GetSystemMetrics(SM_CXFRAME) + pad;
                    let fy = GetSystemMetrics(SM_CYFRAME) + pad;
                    params.rgrc[0].left += fx;
                    params.rgrc[0].top += fy;
                    params.rgrc[0].right -= fx;
                    params.rgrc[0].bottom -= fy;
                }
                0
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_NCHITTEST => {
            if !ptr.is_null() {
                let app = &*ptr;
                let mut pt = POINT {
                    x: (lparam & 0xFFFF) as i16 as i32,
                    y: ((lparam >> 16) & 0xFFFF) as i16 as i32,
                };
                ScreenToClient(hwnd, &mut pt);
                let mut rc = RECT::default();
                GetClientRect(hwnd, &mut rc);
                let w = rc.width();
                let h = rc.height();
                let border = app.s(6);

                if IsZoomed(hwnd) == 0 {
                    let left = pt.x < border;
                    let right = pt.x >= w - border;
                    let top = pt.y < border;
                    let bottom = pt.y >= h - border;
                    if top && left { return HTTOPLEFT; }
                    if top && right { return HTTOPRIGHT; }
                    if bottom && left { return HTBOTTOMLEFT; }
                    if bottom && right { return HTBOTTOMRIGHT; }
                    if left { return HTLEFT; }
                    if right { return HTRIGHT; }
                    if top { return HTTOP; }
                    if bottom { return HTBOTTOM; }
                }

                let tab_bar_h = app.s(38);
                if pt.y < tab_bar_h {
                    let hit = app.hit_test(pt.x, pt.y);
                    if hit == HitRegion::None {
                        return HTCAPTION;
                    }
                }
            }
            HTCLIENT
        }
        WM_SIZE => {
            if !ptr.is_null() {
                let app = &mut *ptr;
                let mut rc = RECT::default();
                GetClientRect(hwnd, &mut rc);
                let nw = rc.width();
                let nh = rc.height();
                if nw != app.mem_w || nh != app.mem_h {
                    app.free_backbuffer();
                }
                app.width = nw;
                app.height = nh;
                app.context_menu = None;
                app.repaint();
            }
            0
        }
        WM_DPICHANGED => {
            if !ptr.is_null() {
                let app = &mut *ptr;
                app.dpi = (wparam & 0xFFFF) as u32;
                app.recreate_fonts();
                app.repaint();
            }
            0
        }
        WM_PAINT => {
            let mut ps = std::mem::zeroed::<PAINTSTRUCT>();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !ptr.is_null() {
                paint(&mut *ptr, hdc);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_TIMER => {
            if !ptr.is_null() && wparam == TIMER_STATUS_CLEAR {
                KillTimer(hwnd, TIMER_STATUS_CLEAR);
                let app = &mut *ptr;
                app.status_msg = None;
                app.repaint();
            }
            0
        }
        WM_MOUSEMOVE => {
            if !ptr.is_null() {
                let app = &mut *ptr;
                if !app.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as DWORD,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    app.tracking_mouse = true;
                }
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;

                if let Some((row_idx, sx, sy)) = app.drag_pending {
                    if (wparam & MK_LBUTTON) == 0 {
                        app.drag_pending = None;
                        app.collapse_selection_on_up = None;
                    } else if (x - sx).abs() >= 6 || (y - sy).abs() >= 6 {
                        app.drag_pending = None;
                        app.collapse_selection_on_up = None;
                        app.last_row_click = None;
                        let drag_paths: Vec<PathBuf> = if app.tab().is_selected(row_idx)
                            && app.tab().selected_indices.len() > 1
                        {
                            app.tab()
                                .selected_entries()
                                .into_iter()
                                .map(|e| e.path.clone())
                                .collect()
                        } else {
                            app.tab()
                                .filtered_entries
                                .get(row_idx)
                                .map(|e| vec![e.path.clone()])
                                .unwrap_or_default()
                        };
                        if !drag_paths.is_empty() {
                            if !app.ole_initialized {
                                let hr_init = OleInitialize(null_mut());
                                if hr_init >= 0 {
                                    app.ole_initialized = true;
                                }
                            }
                            if app.ole_initialized {
                                let (hr, effect) = start_drag_out(&drag_paths);
                                if hr == DRAGDROP_S_DROP && (effect & DROPEFFECT_MOVE) != 0 {
                                    app.tab_mut().reload();
                                    app.queue_real_icons_for_active_tab();
                                    app.repaint();
                                }
                            }
                        }
                        return 0;
                    }
                }

                let hit = app.hit_test(x, y);
                let cursor_id = match hit {
                    HitRegion::SearchBox | HitRegion::AddressBarEmpty => IDC_IBEAM,
                    HitRegion::None => IDC_ARROW,
                    _ => IDC_HAND,
                };
                SetCursor(LoadCursorW(null_mut(), cursor_id as *const u16));
                if hit != app.hover {
                    app.hover = hit;
                    app.repaint();
                }
            }
            0
        }
        WM_LBUTTONUP => {
            if !ptr.is_null() {
                let app = &mut *ptr;
                app.drag_pending = None;
                if let Some(row_i) = app.collapse_selection_on_up.take() {
                    app.tab_mut().select_only(row_i);
                    app.repaint();
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if !ptr.is_null() {
                let app = &mut *ptr;
                app.tracking_mouse = false;
                if app.hover != HitRegion::None {
                    app.hover = HitRegion::None;
                    app.repaint();
                }
            }
            0
        }
        WM_XBUTTONDOWN => {
            if !ptr.is_null() {
                let app = &mut *ptr;
                app.context_menu = None;
                let btn = (wparam >> 16) & 0xFFFF;
                if btn == XBUTTON1 {
                    app.tab_mut().go_back();
                    app.queue_real_icons_for_active_tab();
                    app.repaint();
                } else if btn == XBUTTON2 {
                    app.tab_mut().go_forward();
                    app.queue_real_icons_for_active_tab();
                    app.repaint();
                }
            }
            1
        }
        WM_MOUSEWHEEL => {
            if !ptr.is_null() {
                let app = &mut *ptr;
                app.context_menu = None;
                let delta = ((wparam >> 16) & 0xFFFF) as i16 as i32;
                let step = app.s(56);
                let max_scroll = app.max_scroll;
                let tab = app.tab_mut();
                if delta > 0 {
                    tab.scroll_y = (tab.scroll_y - step).max(0);
                } else {
                    tab.scroll_y = (tab.scroll_y + step).min(max_scroll);
                }
                app.repaint();
            }
            0
        }
        WM_LBUTTONDOWN => {
            if !ptr.is_null() {
                let app = &mut *ptr;
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                let hit = app.hit_test(x, y);

                if app.context_menu.is_some() {
                    match hit {
                        HitRegion::ContextItem(action) => {
                            app.execute_context_action(action);
                        }
                        HitRegion::ContextMenuBg => {}
                        _ => {
                            app.context_menu = None;
                            app.repaint();
                        }
                    }
                    return 0;
                }

                if app.focus == FocusTarget::NewFolder {
                    app.focus = FocusTarget::FileList;
                    app.repaint();
                    return 0;
                }

                if app.focus == FocusTarget::Rename {
                    app.focus = FocusTarget::FileList;
                    app.rename_target_path = None;
                    app.rename_error = None;
                    app.repaint();
                    return 0;
                }

                match hit {
                    HitRegion::TabClose(i) => app.close_tab(i),
                    HitRegion::Tab(i) => {
                        app.active_tab = i;
                        app.focus = FocusTarget::FileList;
                        app.queue_real_icons_for_active_tab();
                        app.repaint();
                    }
                    HitRegion::TabAdd => app.add_tab(),
                    HitRegion::NavBack => {
                        app.tab_mut().go_back();
                        app.queue_real_icons_for_active_tab();
                        app.repaint();
                    }
                    HitRegion::NavForward => {
                        app.tab_mut().go_forward();
                        app.queue_real_icons_for_active_tab();
                        app.repaint();
                    }
                    HitRegion::NavUp => {
                        app.tab_mut().go_up();
                        app.queue_real_icons_for_active_tab();
                        app.repaint();
                    }
                    HitRegion::NavRefresh => {
                        app.tab_mut().reload();
                        app.queue_real_icons_for_active_tab();
                        app.set_status("Odświeżono");
                    }
                    HitRegion::Breadcrumb(i) => {
                        let p = app.tab().path.to_string_lossy().to_string();
                        let segs = parse_breadcrumbs(&p);
                        if let Some(seg) = segs.get(i) {
                            app.tab_mut().navigate(PathBuf::from(&seg.full_path), true);
                            app.focus = FocusTarget::FileList;
                            app.queue_real_icons_for_active_tab();
                            app.repaint();
                        }
                    }
                    HitRegion::AddressBarEmpty => {
                        app.address_input = app.tab().path.to_string_lossy().to_string();
                        app.focus = FocusTarget::AddressBar;
                        app.repaint();
                    }
                    HitRegion::SearchBox => {
                        app.focus = FocusTarget::Search;
                        app.repaint();
                    }
                    HitRegion::CmdNew => app.cmd_new_folder(),
                    HitRegion::CmdCut => app.cmd_cut(),
                    HitRegion::CmdCopy => app.cmd_copy(),
                    HitRegion::CmdPaste => app.cmd_paste(),
                    HitRegion::CmdRename => app.cmd_start_rename(),
                    HitRegion::CmdDelete => app.cmd_delete(),
                    HitRegion::CmdZip => app.cmd_zip(),
                    HitRegion::CmdUnzip => app.cmd_unzip(),
                    HitRegion::CmdSort => app.cmd_cycle_sort(),
                    HitRegion::CmdTerminal => app.cmd_open_terminal(),
                    HitRegion::SidebarPlace(i) => {
                        if let Some(item) = app.places.get(i).cloned() {
                            if item.label == "Home" {
                                app.tab_mut().is_home = true;
                            } else {
                                app.tab_mut().navigate(item.path, true);
                                app.queue_real_icons_for_active_tab();
                            }
                            app.focus = FocusTarget::FileList;
                            app.repaint();
                        }
                    }
                    HitRegion::SidebarDrive(i) | HitRegion::HomeDriveCard(i) => {
                        if let Some(p) = app.drives.get(i).map(|s| s.path.clone()) {
                            app.tab_mut().navigate(p, true);
                            app.focus = FocusTarget::FileList;
                            app.queue_real_icons_for_active_tab();
                            app.repaint();
                        }
                    }
                    HitRegion::HomeQuickCard(i) => {
                        if i == 7 {
                            // Kosz
                            let op = to_wide("open");
                            let target = to_wide("shell:RecycleBinFolder");
                            ShellExecuteW(app.hwnd, op.as_ptr(), target.as_ptr(), null(), null(), SW_SHOW);
                        } else if let Some(item) = app.places.get(i + 1).cloned() {
                            app.tab_mut().navigate(item.path, true);
                            app.focus = FocusTarget::FileList;
                            app.queue_real_icons_for_active_tab();
                            app.repaint();
                        }
                    }
                    HitRegion::HomeRecentFile(i) => {
                        if let Some(item) = app.recent_files.get(i).cloned() {
                            open_file_with_routing(app.hwnd, &item.path, item.path.parent());
                        }
                    }
                    HitRegion::SbSecPinned => {
                        app.sb_pinned_open = !app.sb_pinned_open;
                        app.repaint();
                    }
                    HitRegion::SbSecDrives => {
                        app.sb_drives_open = !app.sb_drives_open;
                        app.repaint();
                    }
                    HitRegion::SbSecTags => {
                        app.sb_tags_open = !app.sb_tags_open;
                        app.repaint();
                    }
                    HitRegion::HomeSecQuick => {
                        app.home_quick_open = !app.home_quick_open;
                        app.repaint();
                    }
                    HitRegion::HomeSecDrives => {
                        app.home_drives_open = !app.home_drives_open;
                        app.repaint();
                    }
                    HitRegion::HomeSecRecent => {
                        app.home_recent_open = !app.home_recent_open;
                        app.repaint();
                    }
                    HitRegion::SidebarTag(i) => {
                        let home = env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".to_string());
                        let target = match i {
                            0 => PathBuf::from(&home).join("Documents"),
                            1 => PathBuf::from(&home).join("Pictures"),
                            _ => PathBuf::from(&home).join("Desktop"),
                        };
                        app.tab_mut().navigate(target, true);
                        app.focus = FocusTarget::FileList;
                        app.queue_real_icons_for_active_tab();
                        app.repaint();
                    }
                    HitRegion::ColHeader(col) => app.cmd_toggle_sort(col),
                    HitRegion::Row(i) => {
                        app.focus = FocusTarget::FileList;
                        let ctrl = GetKeyState(VK_CONTROL) < 0;
                        let shift = GetKeyState(VK_SHIFT) < 0;
                        if shift {
                            app.drag_pending = None;
                            app.collapse_selection_on_up = None;
                            app.last_row_click = None;
                            app.tab_mut().select_range(i);
                            app.repaint();
                        } else if ctrl {
                            app.drag_pending = None;
                            app.collapse_selection_on_up = None;
                            app.last_row_click = None;
                            app.tab_mut().toggle_select(i);
                            app.repaint();
                        } else {
                            let keep_multi = app.tab().is_selected(i)
                                && app.tab().selected_indices.len() > 1;
                            if keep_multi {
                                app.collapse_selection_on_up = Some(i);
                            } else {
                                app.collapse_selection_on_up = None;
                                app.tab_mut().select_only(i);
                            }
                            let now = std::time::Instant::now();
                            let is_dbl = matches!(
                                app.last_row_click,
                                Some((prev, ts)) if prev == i && now.duration_since(ts).as_millis() <= 500
                            );
                            if is_dbl {
                                app.drag_pending = None;
                                app.collapse_selection_on_up = None;
                                app.last_row_click = None;
                                app.open_entry(i);
                            } else {
                                app.last_row_click = Some((i, now));
                                app.drag_pending = Some((i, x, y));
                                app.repaint();
                            }
                        }
                    }
                    HitRegion::WinMin => {
                        ShowWindow(app.hwnd, SW_MINIMIZE);
                    }
                    HitRegion::WinMax => {
                        if IsZoomed(app.hwnd) != 0 {
                            ShowWindow(app.hwnd, SW_RESTORE);
                        } else {
                            ShowWindow(app.hwnd, SW_MAXIMIZE);
                        }
                    }
                    HitRegion::WinClose => {
                        DestroyWindow(app.hwnd);
                    }
                    HitRegion::ContextMenuBg | HitRegion::ContextItem(_) => {}
                    HitRegion::None => {
                        app.focus = FocusTarget::FileList;
                        app.repaint();
                    }
                }
            }
            0
        }
        WM_RBUTTONDOWN => {
            if !ptr.is_null() {
                let app = &mut *ptr;
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;

                if app.focus == FocusTarget::NewFolder || app.focus == FocusTarget::Rename {
                    return 0;
                }

                app.context_menu = None;
                if let HitRegion::SidebarPlace(i) = app.hit_test(x, y) {
                    app.context_menu = Some(ContextMenuState {
                        x,
                        y,
                        target_idx: None,
                        sidebar_place_idx: Some(i),
                    });
                    app.repaint();
                    return 0;
                }
                let target_idx = match app.hit_test_row(x, y) {
                    Some(i) => {
                        app.focus = FocusTarget::FileList;
                        if !app.tab().is_selected(i) {
                            app.tab_mut().select_only(i);
                        }
                        Some(i)
                    }
                    None => {
                        // Only open context menu inside the file list area
                        let list_x = app.s(200) + 1;
                        let list_top = app.s(38) + app.s(42) + app.s(40) + app.s(28);
                        let content_bottom = app.height - app.s(26);
                        if x >= list_x && y >= list_top && y < content_bottom {
                            app.focus = FocusTarget::FileList;
                            None
                        } else {
                            app.repaint();
                            return 0;
                        }
                    }
                };
                app.context_menu = Some(ContextMenuState {
                    x,
                    y,
                    target_idx,
                    sidebar_place_idx: None,
                });
                app.repaint();
            }
            0
        }
        WM_LBUTTONDBLCLK => {
            if !ptr.is_null() {
                let app = &mut *ptr;
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                if let HitRegion::Row(i) = app.hit_test(x, y) {
                    app.last_row_click = None;
                    app.tab_mut().selected_idx = Some(i);
                    app.open_entry(i);
                }
            }
            0
        }
        WM_DROPFILES => {
            let hdrop = wparam as *mut core::ffi::c_void;
            let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, null_mut(), 0);
            let mut paths = Vec::with_capacity(count as usize);
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, null_mut(), 0);
                if len == 0 {
                    continue;
                }
                let mut buf = vec![0u16; (len + 1) as usize];
                let got = DragQueryFileW(hdrop, i, buf.as_mut_ptr(), len + 1);
                if got > 0 {
                    paths.push(PathBuf::from(String::from_utf16_lossy(
                        &buf[..got as usize],
                    )));
                }
            }
            DragFinish(hdrop);
            if !ptr.is_null() && !paths.is_empty() {
                let app = &mut *ptr;
                app.handle_drop_files(&paths);
            }
            0
        }
        WM_SYSKEYDOWN => {
            if !ptr.is_null() && wparam == VK_RETURN && (lparam & (1 << 29)) != 0 {
                let app = &mut *ptr;
                app.context_menu = None;
                if app.focus == FocusTarget::FileList {
                    app.cmd_properties();
                }
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_KEYDOWN => {
            if !ptr.is_null() {
                let app = &mut *ptr;
                let ctrl = (GetKeyState(VK_CONTROL) as u16 & 0x8000) != 0;

                if ctrl {
                    match wparam {
                        0x54 => {
                            // Ctrl+T
                            app.context_menu = None;
                            app.add_tab();
                            return 0;
                        }
                        0x57 => {
                            // Ctrl+W
                            app.context_menu = None;
                            let idx = app.active_tab;
                            app.close_tab(idx);
                            return 0;
                        }
                        0x4C => {
                            // Ctrl+L
                            app.context_menu = None;
                            app.address_input = app.tab().path.to_string_lossy().to_string();
                            app.focus = FocusTarget::AddressBar;
                            app.repaint();
                            return 0;
                        }
                        0x46 => {
                            // Ctrl+F
                            app.context_menu = None;
                            app.focus = FocusTarget::Search;
                            app.repaint();
                            return 0;
                        }
                        0x41 => {
                            // Ctrl+A
                            if app.focus == FocusTarget::FileList {
                                app.context_menu = None;
                                app.tab_mut().select_all();
                                app.repaint();
                            } else {
                                app.text_sel_all = true;
                                app.repaint();
                            }
                            return 0;
                        }
                        0x43 => {
                            // Ctrl+C
                            app.context_menu = None;
                            if app.focus == FocusTarget::FileList {
                                app.cmd_copy();
                            } else {
                                let txt = match app.focus {
                                    FocusTarget::AddressBar => app.address_input.clone(),
                                    FocusTarget::Search => app.tab().search.clone(),
                                    FocusTarget::NewFolder => app.new_folder_input.clone(),
                                    FocusTarget::Rename => app.rename_input.clone(),
                                    FocusTarget::FileList => String::new(),
                                };
                                if !txt.is_empty() {
                                    copy_text_to_clipboard(hwnd, &txt);
                                }
                            }
                            return 0;
                        }
                        0x58 => {
                            // Ctrl+X
                            app.context_menu = None;
                            if app.focus == FocusTarget::FileList {
                                app.cmd_cut();
                            } else {
                                let txt = match app.focus {
                                    FocusTarget::AddressBar => std::mem::take(&mut app.address_input),
                                    FocusTarget::Search => {
                                        let tab = app.tab_mut();
                                        let s = std::mem::take(&mut tab.search);
                                        tab.apply_filter_and_sort(None);
                                        s
                                    }
                                    FocusTarget::NewFolder => std::mem::take(&mut app.new_folder_input),
                                    FocusTarget::Rename => {
                                        app.rename_error = None;
                                        std::mem::take(&mut app.rename_input)
                                    }
                                    FocusTarget::FileList => String::new(),
                                };
                                app.text_sel_all = false;
                                if !txt.is_empty() {
                                    copy_text_to_clipboard(hwnd, &txt);
                                }
                                app.repaint();
                            }
                            return 0;
                        }
                        0x08 if app.focus != FocusTarget::FileList => {
                            // Ctrl+Backspace: clear active input
                            app.text_sel_all = false;
                            match app.focus {
                                FocusTarget::AddressBar => app.address_input.clear(),
                                FocusTarget::Search => {
                                    let tab = app.tab_mut();
                                    tab.search.clear();
                                    tab.apply_filter_and_sort(None);
                                }
                                FocusTarget::NewFolder => app.new_folder_input.clear(),
                                FocusTarget::Rename => {
                                    app.rename_input.clear();
                                    app.rename_error = None;
                                }
                                FocusTarget::FileList => {}
                            }
                            app.repaint();
                            return 0;
                        }
                        0x56 => {
                            // Ctrl+V
                            app.context_menu = None;
                            if app.focus == FocusTarget::FileList {
                                app.cmd_paste();
                            } else if let Some(text) = get_clipboard_text(hwnd) {
                                let replace = app.text_sel_all;
                                app.text_sel_all = false;
                                match app.focus {
                                    FocusTarget::AddressBar => {
                                        if replace { app.address_input.clear(); }
                                        app.address_input.push_str(&text);
                                        app.repaint();
                                    }
                                    FocusTarget::Search => {
                                        let tab = app.tab_mut();
                                        if replace { tab.search.clear(); }
                                        tab.search.push_str(&text);
                                        tab.apply_filter_and_sort(None);
                                        app.repaint();
                                    }
                                    FocusTarget::NewFolder => {
                                        if replace { app.new_folder_input.clear(); }
                                        app.new_folder_input.push_str(&text);
                                        app.repaint();
                                    }
                                    FocusTarget::Rename => {
                                        if replace { app.rename_input.clear(); }
                                        app.rename_input.push_str(&text);
                                        app.rename_error = None;
                                        app.repaint();
                                    }
                                    FocusTarget::FileList => unreachable!(),
                                }
                            }
                            return 0;
                        }
                        _ => {}
                    }
                }

                if app.context_menu.is_some() && wparam == VK_ESCAPE {
                    app.context_menu = None;
                    app.repaint();
                    return 0;
                }

                match app.focus {
                    FocusTarget::NewFolder => match wparam {
                        VK_RETURN => app.commit_new_folder(),
                        VK_ESCAPE => {
                            app.focus = FocusTarget::FileList;
                            app.repaint();
                        }
                        VK_BACK => {
                            app.new_folder_input.pop();
                            app.repaint();
                        }
                        _ => {}
                    },
                    FocusTarget::Rename => match wparam {
                        VK_RETURN => app.commit_rename(),
                        VK_ESCAPE => {
                            app.focus = FocusTarget::FileList;
                            app.rename_target_path = None;
                            app.rename_error = None;
                            app.repaint();
                        }
                        VK_BACK => {
                            app.rename_input.pop();
                            app.rename_error = None;
                            app.repaint();
                        }
                        _ => {}
                    },
                    FocusTarget::AddressBar => match wparam {
                        VK_RETURN => {
                            let target = PathBuf::from(app.address_input.trim());
                            app.focus = FocusTarget::FileList;
                            if target.is_dir() {
                                app.tab_mut().navigate(target, true);
                                app.repaint();
                            } else {
                                app.set_status("Ścieżka nie istnieje");
                            }
                        }
                        VK_ESCAPE => {
                            app.focus = FocusTarget::FileList;
                            app.repaint();
                        }
                        VK_BACK => {
                            app.address_input.pop();
                            app.repaint();
                        }
                        _ => {}
                    },
                    FocusTarget::Search => match wparam {
                        VK_ESCAPE => {
                            app.tab_mut().search.clear();
                            app.tab_mut().apply_filter_and_sort(None);
                            app.focus = FocusTarget::FileList;
                            app.repaint();
                        }
                        VK_RETURN => {
                            app.focus = FocusTarget::FileList;
                            app.repaint();
                        }
                        VK_BACK => {
                            let tab = app.tab_mut();
                            tab.search.pop();
                            tab.apply_filter_and_sort(None);
                            app.repaint();
                        }
                        _ => {}
                    },
                    FocusTarget::FileList => match wparam {
                        VK_UP => {
                            let tab = app.tab_mut();
                            if !tab.filtered_entries.is_empty() {
                                let cur = tab.selected_idx.unwrap_or(0);
                                tab.select_only(cur.saturating_sub(1));
                                app.ensure_selected_visible();
                                app.repaint();
                            }
                        }
                        VK_DOWN => {
                            let tab = app.tab_mut();
                            let len = tab.filtered_entries.len();
                            if len > 0 {
                                let cur = tab.selected_idx.unwrap_or(0);
                                tab.select_only((cur + 1).min(len - 1));
                                app.ensure_selected_visible();
                                app.repaint();
                            }
                        }
                        VK_HOME => {
                            if !app.tab().filtered_entries.is_empty() {
                                app.tab_mut().select_only(0);
                                app.ensure_selected_visible();
                                app.repaint();
                            }
                        }
                        VK_END => {
                            let len = app.tab().filtered_entries.len();
                            if len > 0 {
                                app.tab_mut().select_only(len - 1);
                                app.ensure_selected_visible();
                                app.repaint();
                            }
                        }
                        VK_PRIOR => {
                            let tab = app.tab_mut();
                            if !tab.filtered_entries.is_empty() {
                                let cur = tab.selected_idx.unwrap_or(0);
                                tab.select_only(cur.saturating_sub(10));
                                app.ensure_selected_visible();
                                app.repaint();
                            }
                        }
                        VK_NEXT => {
                            let tab = app.tab_mut();
                            let len = tab.filtered_entries.len();
                            if len > 0 {
                                let cur = tab.selected_idx.unwrap_or(0);
                                tab.select_only((cur + 10).min(len - 1));
                                app.ensure_selected_visible();
                                app.repaint();
                            }
                        }
                        VK_RETURN => {
                            if let Some(idx) = app.tab().selected_idx {
                                app.open_entry(idx);
                            }
                        }
                        VK_BACK => {
                            app.tab_mut().go_up();
                            app.repaint();
                        }
                        VK_DELETE => app.cmd_delete(),
                        VK_F2 => app.cmd_start_rename(),
                        VK_F5 => {
                            app.tab_mut().reload();
                            app.set_status("Odświeżono");
                        }
                        _ => {}
                    },
                }
            }
            0
        }
        WM_CHAR => {
            if !ptr.is_null() {
                let app = &mut *ptr;
                if let Some(ch) = char::from_u32(wparam as u32) {
                    if !ch.is_control() {
                        match app.focus {
                            FocusTarget::Search => {
                                let tab = app.tab_mut();
                                tab.search.push(ch);
                                tab.apply_filter_and_sort(None);
                                app.repaint();
                            }
                            FocusTarget::AddressBar => {
                                app.address_input.push(ch);
                                app.repaint();
                            }
                            FocusTarget::NewFolder => {
                                app.new_folder_input.push(ch);
                                app.repaint();
                            }
                            FocusTarget::Rename => {
                                app.rename_input.push(ch);
                                app.rename_error = None;
                                app.repaint();
                            }
                            FocusTarget::FileList => {}
                        }
                    }
                }
            }
            0
        }
        WM_DESTROY => {
            if !ptr.is_null() {
                let mut boxed = Box::from_raw(ptr);
                let need_ole_uninit = boxed.ole_initialized;
                boxed.destroy_resources();
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(boxed);
                if need_ole_uninit {
                    OleUninitialize();
                }
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn resolve_initial_path() -> PathBuf {
    if let Some(arg) = env::args().nth(1) {
        let p = PathBuf::from(&arg);
        if p.is_dir() {
            return p;
        }
    }
    if let Ok(home) = env::var("USERPROFILE") {
        let p = PathBuf::from(home);
        if p.is_dir() {
            return p;
        }
    }
    PathBuf::from("C:\\")
}

fn main() {
    let initial_path = resolve_initial_path();
    let class_name = to_wide("FerrisFilesWindowClass");
    let title = to_wide("Ferris Files");

    unsafe {
        let hinst = GetModuleHandleW(null());
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: wnd_proc,
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
            hbrBackground: CreateSolidBrush(COL_BG),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);

        let win_w = 1180;
        let win_h = 760;
        let win_x = ((GetSystemMetrics(SM_CXSCREEN) - win_w) / 2).max(0);
        let win_y = ((GetSystemMetrics(SM_CYSCREEN) - win_h) / 2).max(0);

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU | WS_CLIPCHILDREN,
            win_x,
            win_y,
            win_w,
            win_h,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );
        if hwnd.is_null() {
            return;
        }

        // Keep Win11 rounded corners & dark border with zero bright top seam line
        let margins = MARGINS {
            cxLeftWidth: 0,
            cxRightWidth: 0,
            cyTopHeight: 0,
            cyBottomHeight: 0,
        };
        DwmExtendFrameIntoClientArea(hwnd, &margins);
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
        );

        let app = Box::new(AppState::new(hwnd, initial_path));
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(app) as isize);

        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg = std::mem::zeroed::<MSG>();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

// ============================================================================
// Unit Tests
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    fn mk_entry(name: &str, is_dir: bool, size: u64, mtime_ft: u64, y: u16, m: u8, d: u8) -> FileEntry {
        FileEntry {
            name: name.to_string(),
            path: PathBuf::from(format!("C:\\test\\{}", name)),
            is_dir,
            size,
            mtime_ft,
            year: y,
            month: m,
            day: d,
            hour: 12,
            minute: 30,
            type_label: file_type_label(name, is_dir),
            date_str: format_date(y, m, d, 12, 30),
            size_str: format_size(size, is_dir),
        }
    }

    #[test]
    fn test_format_size() {
        assert_eq!(format_size(4096, true), "");
        assert_eq!(format_size(0, false), "0 B");
        assert_eq!(format_size(512, false), "512 B");
        assert_eq!(format_size(2048, false), "2.0 KB");
        assert_eq!(format_size(5 * 1024 * 1024, false), "5.0 MB");
        assert_eq!(format_size(3 * 1024 * 1024 * 1024, false), "3.00 GB");
    }

    #[test]
    fn test_format_date() {
        assert_eq!(format_date(2026, 12, 19, 9, 5), "19.12.2026 09:05");
        assert_eq!(format_date(2025, 1, 2, 23, 59), "02.01.2025 23:59");
    }

    #[test]
    fn test_file_type_label() {
        assert_eq!(file_type_label("docs", true), "Folder");
        assert_eq!(file_type_label("main.rs", false), "Plik RS");
        assert_eq!(file_type_label("archive.tar.gz", false), "Plik GZ");
        assert_eq!(file_type_label("LICENSE", false), "Plik");
        assert_eq!(file_type_label(".gitignore", false), "Plik");
    }

    #[test]
    fn test_compute_yesterday() {
        assert_eq!(compute_yesterday(2026, 12, 19), (2026, 12, 18));
        assert_eq!(compute_yesterday(2026, 1, 1), (2025, 12, 31));
        assert_eq!(compute_yesterday(2024, 3, 1), (2024, 2, 29)); // leap year
        assert_eq!(compute_yesterday(2026, 3, 1), (2026, 2, 28)); // non-leap year
        assert_eq!(compute_yesterday(2026, 5, 1), (2026, 4, 30));
    }

    #[test]
    fn test_parse_breadcrumbs() {
        let segs = parse_breadcrumbs(r"C:\Users\v3nn7\.config\ferris-bar");
        assert_eq!(segs.len(), 5);
        assert_eq!(segs[0].label, r"C:\");
        assert_eq!(segs[0].full_path, r"C:\");
        assert_eq!(segs[1].label, "Users");
        assert_eq!(segs[1].full_path, r"C:\Users");
        assert_eq!(segs[4].label, "ferris-bar");
        assert_eq!(segs[4].full_path, r"C:\Users\v3nn7\.config\ferris-bar");
    }

    #[test]
    fn test_sort_entries_dirs_first() {
        let mut entries = vec![
            mk_entry("zebra.txt", false, 100, 10, 2026, 12, 19),
            mk_entry("alpha", true, 0, 5, 2026, 12, 18),
            mk_entry("beta.rs", false, 500, 20, 2026, 12, 19),
            mk_entry("Gamma", true, 0, 1, 2026, 12, 10),
        ];

        sort_entries(&mut entries, SortCol::Name, true);
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["alpha", "Gamma", "beta.rs", "zebra.txt"]);

        sort_entries(&mut entries, SortCol::Size, false);
        let names_sz: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names_sz, vec!["alpha", "Gamma", "beta.rs", "zebra.txt"]);

        sort_entries(&mut entries, SortCol::Date, false);
        assert_eq!(entries[0].name, "alpha"); // newer dir first
        assert_eq!(entries[2].name, "beta.rs"); // newer file first
    }

    #[test]
    fn test_build_display_rows_grouping() {
        let entries = vec![
            mk_entry("today.rs", false, 10, 30, 2026, 12, 19),
            mk_entry("old.txt", false, 10, 10, 2026, 11, 1),
            mk_entry("yest.log", false, 10, 20, 2026, 12, 18),
        ];
        let rows = build_display_rows(&entries, (2026, 12, 19));
        assert_eq!(
            rows,
            vec![
                ListRow::Header(DateGroup::Today, 1),
                ListRow::Item(0),
                ListRow::Header(DateGroup::Yesterday, 1),
                ListRow::Item(2),
                ListRow::Header(DateGroup::Older, 1),
                ListRow::Item(1),
            ]
        );
    }

    #[test]
    fn test_status_text() {
        let f = mk_entry("report.pdf", false, 2048, 0, 2026, 12, 19);
        assert_eq!(
            status_text(12, Some(&f)),
            "Elementy: 12 | wybrano: report.pdf (2.0 KB)"
        );
        let d = mk_entry("src", true, 0, 0, 2026, 12, 19);
        assert_eq!(
            status_text(3, Some(&d)),
            "Elementy: 3 | wybrano: src (Folder)"
        );
        assert_eq!(status_text(0, None), "Elementy: 0");
    }

    #[test]
    fn test_sort_col_cycle() {
        assert_eq!(SortCol::Name.next(), SortCol::Date);
        assert_eq!(SortCol::Date.next(), SortCol::Size);
        assert_eq!(SortCol::Size.next(), SortCol::Type);
        assert_eq!(SortCol::Type.next(), SortCol::Name);
    }

    #[test]
    fn test_is_archive_name() {
        assert!(is_archive_name("backup.zip"));
        assert!(is_archive_name("src.tar.gz"));
        assert!(is_archive_name("DATA.7Z"));
        assert!(!is_archive_name("notes.txt"));
    }

    #[test]
    fn test_validate_windows_filename() {
        assert_eq!(validate_windows_filename("report.pdf"), Ok("report.pdf".to_string()));
        assert_eq!(validate_windows_filename("  nowy_folder  "), Ok("nowy_folder".to_string()));
        assert!(validate_windows_filename("").is_err());
        assert!(validate_windows_filename("   ").is_err());
        assert!(validate_windows_filename(".").is_err());
        assert!(validate_windows_filename("..").is_err());
        assert!(validate_windows_filename("bad.").is_err());
        assert!(validate_windows_filename("a/b").is_err());
        assert!(validate_windows_filename("a\\b").is_err());
        assert!(validate_windows_filename("a:b").is_err());
        assert!(validate_windows_filename("a*b?c").is_err());
        assert!(validate_windows_filename("CON").is_err());
        assert!(validate_windows_filename("con.txt").is_err());
        assert!(validate_windows_filename("NUL").is_err());
        assert!(validate_windows_filename("LPT1").is_err());
        assert!(validate_windows_filename("COM9.log").is_err());
    }

    #[test]
    fn test_generate_copy_name() {
        let existing = ["report.pdf", "report (copy).pdf", "docs", "docs (copy)"];
        let exists = |n: &str| existing.contains(&n);

        // Same dir forces suffix and increments past existing copy
        assert_eq!(
            generate_copy_name("report.pdf", false, true, exists),
            "report (copy 2).pdf"
        );
        // Different dir with no collision keeps original name
        assert_eq!(
            generate_copy_name("notes.txt", false, false, exists),
            "notes.txt"
        );
        // Different dir with collision appends (copy)
        assert_eq!(
            generate_copy_name("notes.txt", false, false, |n| n == "notes.txt"),
            "notes (copy).txt"
        );
        // Folder copy naming
        assert_eq!(
            generate_copy_name("docs", true, true, exists),
            "docs (copy 2)"
        );
        // Dotfile without extension
        assert_eq!(
            generate_copy_name(".gitignore", false, true, |_| false),
            ".gitignore (copy)"
        );
    }

    #[test]
    fn test_win32_find_data_layout_and_helpers() {
        assert_eq!(std::mem::size_of::<WIN32_FIND_DATAW>(), 592);
        assert_eq!(
            std::ffi::OsString::from_wide(
                dir_search_pattern_wide(Path::new(r"C:\"))
                    .split(|&c| c == 0)
                    .next()
                    .unwrap()
            ),
            r"C:\*"
        );
        assert_eq!(
            std::ffi::OsString::from_wide(
                dir_search_pattern_wide(Path::new(r"C:\Windows\System32"))
                    .split(|&c| c == 0)
                    .next()
                    .unwrap()
            ),
            r"C:\Windows\System32\*"
        );
        assert!(is_dot_or_dotdot(&[b'.' as u16]));
        assert!(is_dot_or_dotdot(&[b'.' as u16, b'.' as u16]));
        assert!(!is_dot_or_dotdot(&[b'.' as u16, b'g' as u16]));
    }

    #[test]
    fn test_read_dir_fast_smoke_timing() {
        use std::time::Instant;

        let home = env::var("USERPROFILE").unwrap_or_else(|_| r"C:\".to_string());
        let downloads = PathBuf::from(home).join("Downloads");
        let sys32 = PathBuf::from(r"C:\Windows\System32");

        for dir in [&sys32, &downloads] {
            if !dir.is_dir() {
                continue;
            }
            let t0 = Instant::now();
            let fast = read_dir_fast(dir).expect("read_dir_fast should succeed");
            let fast_ms = t0.elapsed().as_secs_f64() * 1000.0;

            let t1 = Instant::now();
            let mut slow_count = 0usize;
            if let Ok(rd) = fs::read_dir(dir) {
                for item in rd.flatten() {
                    if item.metadata().is_ok() {
                        slow_count += 1;
                    }
                }
            }
            let slow_ms = t1.elapsed().as_secs_f64() * 1000.0;

            println!(
                "TIMING {} => fast(FindFirstFileExW)={} entries in {:.2} ms | old(read_dir+metadata)={} entries in {:.2} ms",
                dir.display(),
                fast.len(),
                fast_ms,
                slow_count,
                slow_ms
            );
            assert!(fast.iter().all(|e| e.name != "." && e.name != ".."));
            assert!(!fast.is_empty() || slow_count == 0);
        }

        let missing = Path::new(r"C:\__definitely_missing_ferris_dir__");
        assert!(read_dir_fast(missing).is_err());
    }

    #[test]
    fn test_preferred_app_for_file() {
        for name in [
            "README.md",
            "notes.TXT",
            "main.rs",
            "Program.cs",
            "data.json",
            "Cargo.toml",
            "ci.yaml",
            "cfg.yml",
            "lang.ini",
            "query.sql",
            "app.log",
            "run.ps1",
            "build.bat",
            "deploy.sh",
            "layout.xml",
            "table.csv",
            "LICENSE",
            "CODEOWNERS",
        ] {
            assert_eq!(
                preferred_app_for_file(Path::new(name)),
                Some(FERRIS_NOTE_EXE),
                "expected ferris-note for {name}"
            );
        }
        for name in ["a.png", "b.JPG", "c.jpeg", "d.bmp", "e.gif", "f.tif", "g.TIFF"] {
            assert_eq!(
                preferred_app_for_file(Path::new(name)),
                Some(FERRIS_VIEW_EXE),
                "expected ferris-view for {name}"
            );
        }
        for name in ["a.mp4", "b.MKV", "c.webm", "d.avi", "e.MOV", "f.m4v", "g.wmv"] {
            assert_eq!(
                preferred_app_for_file(Path::new(name)),
                Some(FERRIS_PLAY_EXE),
                "expected ferris-play for {name}"
            );
        }
        assert_eq!(preferred_app_for_file(Path::new("setup.exe")), None);
        assert_eq!(preferred_app_for_file(Path::new("archive.zip")), None);
    }

    #[test]
    fn test_pins_txt_roundtrip_and_dedup() {
        let raw = "# comment\r\nC:\\Projects\r\n\r\nc:\\projects\r\nD:\\Games\r\n";
        let pins = parse_pins_txt(raw);
        assert_eq!(pins, vec![PathBuf::from(r"C:\Projects"), PathBuf::from(r"D:\Games")]);
        let serialized = serialize_pins_txt(&pins);
        assert_eq!(parse_pins_txt(&serialized), pins);
        assert_eq!(pin_display_label(Path::new(r"C:\Projects\ferris")), "ferris");
    }

    #[test]
    fn build_cf_hdrop_bytes_format() {
        let p1 = Path::new(r"C:\Temp\hello.txt");
        let p2 = Path::new(r"D:\Folder\zażółć.md");
        let bytes = build_cf_hdrop_bytes(&[p1, p2]);
        assert!(bytes.len() >= 20 + 4);
        assert_eq!(u32::from_le_bytes(bytes[0..4].try_into().unwrap()), 20);
        assert_eq!(i32::from_le_bytes(bytes[4..8].try_into().unwrap()), 0);
        assert_eq!(i32::from_le_bytes(bytes[8..12].try_into().unwrap()), 0);
        assert_eq!(i32::from_le_bytes(bytes[12..16].try_into().unwrap()), 0);
        assert_eq!(i32::from_le_bytes(bytes[16..20].try_into().unwrap()), 1);
        let payload_u16: Vec<u16> = bytes[20..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let mut expected: Vec<u16> = Vec::new();
        expected.extend(p1.as_os_str().encode_wide());
        expected.push(0);
        expected.extend(p2.as_os_str().encode_wide());
        expected.push(0);
        expected.push(0);
        assert_eq!(payload_u16, expected);
        assert_eq!(payload_u16[payload_u16.len() - 2..], [0, 0]);
    }

    fn make_test_tab(count: usize) -> TabState {
        let filtered_entries: Vec<FileEntry> = (0..count)
            .map(|i| mk_entry(&format!("file_{i}.txt"), false, i as u64, 0, 2026, 1, 1))
            .collect();
        TabState {
            path: PathBuf::from(r"C:\Test"),
            is_home: false,
            history: vec![PathBuf::from(r"C:\Test")],
            history_pos: 0,
            entries: filtered_entries.clone(),
            filtered_entries,
            rows: Vec::new(),
            selected_idx: None,
            selected_indices: std::collections::BTreeSet::new(),
            selection_anchor: None,
            scroll_y: 0,
            search: String::new(),
            sort_col: SortCol::Name,
            sort_asc: true,
            load_error: None,
        }
    }

    #[test]
    fn test_multi_select_operations() {
        let mut tab = make_test_tab(6);

        // select_only
        tab.select_only(2);
        assert_eq!(tab.selected_idx, Some(2));
        assert_eq!(tab.selection_anchor, Some(2));
        assert_eq!(tab.selected_indices.iter().copied().collect::<Vec<_>>(), vec![2]);
        assert!(tab.is_selected(2));
        assert!(!tab.is_selected(1));

        // toggle_select adds & removes
        tab.toggle_select(4);
        assert_eq!(tab.selected_indices.iter().copied().collect::<Vec<_>>(), vec![2, 4]);
        assert_eq!(tab.selected_idx, Some(4));
        assert_eq!(tab.selection_anchor, Some(4));
        tab.toggle_select(2);
        assert_eq!(tab.selected_indices.iter().copied().collect::<Vec<_>>(), vec![4]);
        assert!(tab.is_selected(4));
        assert!(!tab.is_selected(2));

        // select_range top-to-bottom (anchor stays at 1)
        tab.select_only(1);
        tab.select_range(4);
        assert_eq!(tab.selected_indices.iter().copied().collect::<Vec<_>>(), vec![1, 2, 3, 4]);
        assert_eq!(tab.selected_idx, Some(4));
        assert_eq!(tab.selection_anchor, Some(1));

        // select_range bottom-to-top (anchor stays at 4)
        tab.select_only(4);
        tab.select_range(1);
        assert_eq!(tab.selected_indices.iter().copied().collect::<Vec<_>>(), vec![1, 2, 3, 4]);
        assert_eq!(tab.selected_idx, Some(1));
        assert_eq!(tab.selection_anchor, Some(4));

        // selected_entries returns items in ascending order
        let names: Vec<&str> = tab.selected_entries().iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["file_1.txt", "file_2.txt", "file_3.txt", "file_4.txt"]);

        // select_all
        tab.select_all();
        assert_eq!(tab.selected_indices.iter().copied().collect::<Vec<_>>(), vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(tab.selected_entries().len(), 6);

        // clear_selection
        tab.clear_selection();
        assert!(tab.selected_indices.is_empty());
        assert_eq!(tab.selected_idx, None);
        assert_eq!(tab.selection_anchor, None);
        assert!(tab.selected_entries().is_empty());
    }
}
