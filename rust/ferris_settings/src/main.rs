#![windows_subsystem = "windows"]
#![allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    dead_code,
    clippy::upper_case_acronyms
)]

use std::collections::HashMap;
use std::env;
use std::ffi::c_void;
use std::fs;
use std::mem::{size_of, zeroed};
use std::net::{SocketAddr, TcpStream};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

const FERRIS_DIR: &str = r"C:\Users\v3nn7\.config\ferris-bar";
const CONFIG_INI: &str = r"C:\Users\v3nn7\.config\ferris-bar\config.ini";
const LANG_INI: &str = r"C:\Users\v3nn7\.config\ferris-bar\lang.ini";
const LICENSE_PATH: &str = r"C:\Users\v3nn7\.config\ferris-bar\LICENSE";

const FERRIS_LANGS: [(&str, &str, &str); 6] = [
    ("pl", "PL", "Polski"),
    ("en", "EN", "English"),
    ("de", "DE", "Deutsch"),
    ("es", "ES", "Español"),
    ("fr", "FR", "Français"),
    ("uk", "UK", "Українська"),
];

const NOTE_EXTS: [&str; 4] = [".txt", ".md", ".rs", ".log"];
const VIEW_EXTS: [&str; 4] = [".png", ".jpg", ".jpeg", ".bmp"];
const NOTE_PROGID: &str = "FerrisShell.Note";
const VIEW_PROGID: &str = "FerrisShell.View";

const TZ_PRESETS: [(&str, &str); 6] = [
    ("UTC+1", "Central European Standard Time"),
    ("UTC", "UTC"),
    ("UTC+2", "E. Europe Standard Time"),
    ("UTC-5", "Eastern Standard Time"),
    ("UTC-8", "Pacific Standard Time"),
    ("UTC+9", "Tokyo Standard Time"),
];

const LOCALE_PRESETS: [(&str, &str); 6] = [
    ("pl-PL", "pl"),
    ("en-US", "en"),
    ("de-DE", "de"),
    ("es-ES", "es"),
    ("fr-FR", "fr"),
    ("uk-UA", "uk"),
];
const TELEMETRY_ENV: &str = r"C:\Users\v3nn7\.config\ferris-bar\telemetry.env";
const LOG_PATH: &str = r"C:\Users\v3nn7\.config\ferris-bar\ferris.log";
const README_PATH: &str = r"C:\Users\v3nn7\.config\ferris-bar\README.md";
const UNDO_PATH: &str = r"C:\Users\v3nn7\.config\ferris-bar\UNDO.md";
const TELEMETRY_SCRIPT: &str = r"C:\Users\v3nn7\.config\ferris-bar\disable-ms-telemetry.ps1";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// Colors (Win32 COLORREF = 0x00BBGGRR)
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const CLR_BG: u32 = rgb(0x1C, 0x1C, 0x1C);
const CLR_SIDEBAR: u32 = rgb(0x20, 0x20, 0x20);
const CLR_CARD: u32 = rgb(0x27, 0x27, 0x27);
const CLR_CARD_HOVER: u32 = rgb(0x2F, 0x2F, 0x2F);
const CLR_NAV_ACTIVE: u32 = rgb(0x2D, 0x2D, 0x2D);
const CLR_NAV_HOVER: u32 = rgb(0x29, 0x29, 0x29);
const CLR_BORDER: u32 = rgb(0x33, 0x33, 0x33);
const CLR_BORDER_STRONG: u32 = rgb(0x45, 0x45, 0x45);
const CLR_ACCENT: u32 = rgb(0xE0, 0x5A, 0x2B);
const CLR_ACCENT_HOVER: u32 = rgb(0xEE, 0x6D, 0x3F);
const CLR_ACCENT_DIM: u32 = rgb(0x38, 0x22, 0x1A);
const CLR_TEXT: u32 = rgb(0xF5, 0xF5, 0xF5);
const CLR_TEXT_MUTED: u32 = rgb(0xA8, 0xA8, 0xA8);
const CLR_TEXT_DIM: u32 = rgb(0x7D, 0x7D, 0x7D);
const CLR_INPUT_BG: u32 = rgb(0x2B, 0x2B, 0x2B);
const CLR_BTN_BG: u32 = rgb(0x32, 0x32, 0x32);
const CLR_BTN_HOVER: u32 = rgb(0x3C, 0x3C, 0x3C);
const CLR_DANGER_BG: u32 = rgb(0x3A, 0x20, 0x20);
const CLR_DANGER_HOVER: u32 = rgb(0x4C, 0x28, 0x28);
const CLR_SUCCESS: u32 = rgb(0x4A, 0xDE, 0x80);
const CLR_WARN: u32 = rgb(0xFB, 0xBF, 0x24);
const CLR_DANGER: u32 = rgb(0xF8, 0x71, 0x71);
const CLR_SWITCH_OFF: u32 = rgb(0x32, 0x32, 0x32);
const CLR_SWITCH_OFF_BORDER: u32 = rgb(0x6E, 0x6E, 0x6E);
const CLR_TRACK: u32 = rgb(0x3A, 0x3A, 0x3A);

// ---------------------------------------------------------------------------
// Win32 FFI
// ---------------------------------------------------------------------------

type HWND = *mut c_void;
type HINSTANCE = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HBRUSH = *mut c_void;
type HPEN = *mut c_void;
type HFONT = *mut c_void;
type HDC = *mut c_void;
type HBITMAP = *mut c_void;
type HGDIOBJ = *mut c_void;
type HMENU = *mut c_void;
type HKEY = *mut c_void;
type ATOM = u16;
type BOOL = i32;
type UINT = u32;
type DWORD = u32;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;

type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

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
#[derive(Clone, Copy, Default)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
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
    const fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
    const fn width(&self) -> i32 {
        self.right - self.left
    }
    const fn height(&self) -> i32 {
        self.bottom - self.top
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
struct MINMAXINFO {
    ptReserved: POINT,
    ptMaxSize: POINT,
    ptMaxPosition: POINT,
    ptMinTrackSize: POINT,
    ptMaxTrackSize: POINT,
}

#[repr(C)]
struct TRACKMOUSEEVENT {
    cbSize: DWORD,
    dwFlags: DWORD,
    hwndTrack: HWND,
    dwHoverTime: DWORD,
}

#[repr(C)]
struct SIZE {
    cx: i32,
    cy: i32,
}

#[repr(C)]
struct MEMORYSTATUSEX {
    dwLength: DWORD,
    dwMemoryLoad: DWORD,
    ullTotalPhys: u64,
    ullAvailPhys: u64,
    ullTotalPageFile: u64,
    ullAvailPageFile: u64,
    ullTotalVirtual: u64,
    ullAvailVirtual: u64,
    ullAvailExtendedVirtual: u64,
}

#[repr(C)]
struct DEVMODEW {
    dmDeviceName: [u16; 32],
    dmSpecVersion: u16,
    dmDriverVersion: u16,
    dmSize: u16,
    dmDriverExtra: u16,
    dmFields: DWORD,
    _union_pad: [u8; 16],
    dmColor: i16,
    dmDuplex: i16,
    dmYResolution: i16,
    dmTTOption: i16,
    dmCollate: i16,
    dmFormName: [u16; 32],
    dmLogPixels: u16,
    dmBitsPerPel: DWORD,
    dmPelsWidth: DWORD,
    dmPelsHeight: DWORD,
    dmDisplayFlags: DWORD,
    dmDisplayFrequency: DWORD,
    dmICMMethod: DWORD,
    dmICMIntent: DWORD,
    dmMediaType: DWORD,
    dmDitherType: DWORD,
    dmReserved1: DWORD,
    dmReserved2: DWORD,
    dmPanningWidth: DWORD,
    dmPanningHeight: DWORD,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
    fn GetComputerNameW(lpBuffer: *mut u16, nSize: *mut DWORD) -> BOOL;
    fn GlobalMemoryStatusEx(lpBuffer: *mut MEMORYSTATUSEX) -> BOOL;
    fn GetTickCount64() -> u64;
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
        lpParam: *mut c_void,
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
    fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn FillRect(hDC: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn DrawTextW(
        hdc: HDC,
        lpchText: *const u16,
        cchText: i32,
        lprc: *mut RECT,
        format: UINT,
    ) -> i32;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    fn GetSystemMetrics(nIndex: i32) -> i32;
    fn SetProcessDPIAware() -> BOOL;
    fn GetDpiForWindow(hwnd: HWND) -> UINT;
    fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    fn SetTimer(hWnd: HWND, nIDEvent: usize, uElapse: UINT, lpTimerFunc: *mut c_void) -> usize;
    fn KillTimer(hWnd: HWND, uIDEvent: usize) -> BOOL;
    fn PostMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    fn SendMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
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
    fn MessageBeep(uType: UINT) -> BOOL;
    fn FindWindowW(lpClassName: *const u16, lpWindowName: *const u16) -> HWND;
    fn SystemParametersInfoW(
        uiAction: UINT,
        uiParam: UINT,
        pvParam: *mut c_void,
        fWinIni: UINT,
    ) -> BOOL;
    fn EnumDisplaySettingsW(
        lpszDeviceName: *const u16,
        iModeNum: DWORD,
        lpDevMode: *mut DEVMODEW,
    ) -> BOOL;
    fn GetKeyState(nVirtKey: i32) -> i16;
    fn SetCapture(hWnd: HWND) -> HWND;
    fn ReleaseCapture() -> BOOL;
    fn EnumDisplayDevicesW(
        lpDevice: *const u16,
        iDevNum: DWORD,
        lpDisplayDevice: *mut DISPLAY_DEVICEW,
        dwFlags: DWORD,
    ) -> BOOL;
    fn SendMessageTimeoutW(
        hWnd: HWND,
        Msg: UINT,
        wParam: WPARAM,
        lParam: *const u16,
        fuFlags: UINT,
        uTimeout: UINT,
        lpdwResult: *mut usize,
    ) -> LRESULT;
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
    fn StretchBlt(
        hdcDest: HDC,
        xDest: i32,
        yDest: i32,
        wDest: i32,
        hDest: i32,
        hdcSrc: HDC,
        xSrc: i32,
        ySrc: i32,
        wSrc: i32,
        hSrc: i32,
        rop: DWORD,
    ) -> BOOL;
    fn SetStretchBltMode(hdc: HDC, mode: i32) -> i32;
    fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> HGDIOBJ;
    fn SelectClipRgn(hdc: HDC, hrgn: HGDIOBJ) -> i32;
    fn CreateSolidBrush(color: u32) -> HBRUSH;
    fn CreatePen(iStyle: i32, cWidth: i32, color: u32) -> HPEN;
    fn RoundRect(
        hdc: HDC,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> BOOL;
    fn Rectangle(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    fn Ellipse(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    fn MoveToEx(hdc: HDC, x: i32, y: i32, lppt: *mut POINT) -> BOOL;
    fn LineTo(hdc: HDC, x: i32, y: i32) -> BOOL;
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
    fn SetTextColor(hdc: HDC, color: u32) -> u32;
    fn GetTextExtentPoint32W(hdc: HDC, lpString: *const u16, c: i32, psizl: *mut SIZE) -> BOOL;
    fn GetStockObject(i: i32) -> HGDIOBJ;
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
    fn GdipCreateHBITMAPFromBitmap(
        bitmap: *mut c_void,
        hbmReturn: *mut HBITMAP,
        background: u32,
    ) -> i32;
    fn GdipDisposeImage(image: *mut c_void) -> i32;
    fn GdipGetImageWidth(image: *mut c_void, width: *mut u32) -> i32;
    fn GdipGetImageHeight(image: *mut c_void, height: *mut u32) -> i32;
    fn GdipGetImageGraphicsContext(image: *mut c_void, graphics: *mut *mut c_void) -> i32;
    fn GdipSetInterpolationMode(graphics: *mut c_void, interpolationMode: i32) -> i32;
    fn GdipDrawImageRectRectI(
        graphics: *mut c_void,
        image: *mut c_void,
        dstx: i32,
        dsty: i32,
        dstwidth: i32,
        dstheight: i32,
        srcx: i32,
        srcy: i32,
        srcwidth: i32,
        srcheight: i32,
        srcUnit: i32,
        imageAttributes: *mut c_void,
        callback: *mut c_void,
        callbackData: *mut c_void,
    ) -> i32;
    fn GdipDeleteGraphics(graphics: *mut c_void) -> i32;
    fn GdipCreateFromHDC(hdc: HDC, graphics: *mut *mut c_void) -> i32;
    fn GdipSetSmoothingMode(graphics: *mut c_void, smoothingMode: i32) -> i32;
    fn GdipCreateSolidFill(color: u32, brush: *mut *mut c_void) -> i32;
    fn GdipDeleteBrush(brush: *mut c_void) -> i32;
    fn GdipFillEllipseI(
        graphics: *mut c_void,
        brush: *mut c_void,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> i32;
    fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut c_void) -> i32;
    fn GdipDeletePen(pen: *mut c_void) -> i32;
    fn GdipDrawEllipseI(
        graphics: *mut c_void,
        pen: *mut c_void,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> i32;
}

const SMOOTHING_ANTI_ALIAS: i32 = 4;

fn colorref_to_argb(c: u32) -> u32 {
    let r = c & 0xFF;
    let g = (c >> 8) & 0xFF;
    let b = (c >> 16) & 0xFF;
    0xFF00_0000 | (r << 16) | (g << 8) | b
}

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: *mut c_void,
    suppress_background_thread: BOOL,
    suppress_external_codecs: BOOL,
}

const PIXEL_FORMAT_32BPP_ARGB: i32 = 0x26200A;
const INTERP_HIGH_QUALITY_BICUBIC: i32 = 7;
const UNIT_PIXEL: i32 = 2;
const HALFTONE: i32 = 4;
const WP_THUMB_W: i32 = 220;
const WP_THUMB_H: i32 = 136;

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: *const c_void,
        cbAttribute: DWORD,
    ) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(
        hKey: HKEY,
        lpSubKey: *const u16,
        ulOptions: DWORD,
        samDesired: DWORD,
        phkResult: *mut HKEY,
    ) -> i32;
    fn RegCreateKeyExW(
        hKey: HKEY,
        lpSubKey: *const u16,
        Reserved: DWORD,
        lpClass: *const u16,
        dwOptions: DWORD,
        samDesired: DWORD,
        lpSecurityAttributes: *const c_void,
        phkResult: *mut HKEY,
        lpdwDisposition: *mut DWORD,
    ) -> i32;
    fn RegQueryValueExW(
        hKey: HKEY,
        lpValueName: *const u16,
        lpReserved: *mut DWORD,
        lpType: *mut DWORD,
        lpData: *mut u8,
        lpcbData: *mut DWORD,
    ) -> i32;
    fn RegSetValueExW(
        hKey: HKEY,
        lpValueName: *const u16,
        Reserved: DWORD,
        dwType: DWORD,
        lpData: *const u8,
        cbData: DWORD,
    ) -> i32;
    fn RegCloseKey(hKey: HKEY) -> i32;
    fn RegEnumValueW(
        hKey: HKEY,
        dwIndex: DWORD,
        lpValueName: *mut u16,
        lpcchValueName: *mut DWORD,
        lpReserved: *mut DWORD,
        lpType: *mut DWORD,
        lpData: *mut u8,
        lpcbData: *mut DWORD,
    ) -> i32;
    fn RegDeleteValueW(hKey: HKEY, lpValueName: *const u16) -> i32;
    fn RegDeleteTreeW(hKey: HKEY, lpSubKey: *const u16) -> i32;
}

#[link(name = "winmm")]
extern "system" {
    fn waveOutGetVolume(hwo: *mut c_void, pdwVolume: *mut DWORD) -> u32;
    fn waveOutSetVolume(hwo: *mut c_void, dwVolume: DWORD) -> u32;
    fn waveOutGetNumDevs() -> UINT;
    fn waveOutGetDevCapsW(uDeviceID: usize, pwoc: *mut WAVEOUTCAPSW, cbwoc: UINT) -> u32;
    fn waveInGetNumDevs() -> UINT;
    fn waveInGetDevCapsW(uDeviceID: usize, pwic: *mut WAVEINCAPSW, cbwic: UINT) -> u32;
}

#[repr(C)]
struct WAVEOUTCAPSW {
    wMid: u16,
    wPid: u16,
    vDriverVersion: DWORD,
    szPname: [u16; 32],
    dwFormats: DWORD,
    wChannels: u16,
    wReserved1: u16,
    dwSupport: DWORD,
}

#[repr(C)]
struct WAVEINCAPSW {
    wMid: u16,
    wPid: u16,
    vDriverVersion: DWORD,
    szPname: [u16; 32],
    dwFormats: DWORD,
    wChannels: u16,
    wReserved1: u16,
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(lpofn: *mut OPENFILENAMEW) -> BOOL;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetTimeZoneInformation(lpTimeZoneInformation: *mut TIME_ZONE_INFORMATION) -> DWORD;
    fn GetUserDefaultLocaleName(lpLocaleName: *mut u16, cchLocaleName: i32) -> i32;
    fn GetDiskFreeSpaceExW(
        lpDirectoryName: *const u16,
        lpFreeBytesAvailableToCaller: *mut u64,
        lpTotalNumberOfBytes: *mut u64,
        lpTotalNumberOfFreeBytes: *mut u64,
    ) -> BOOL;
}

#[repr(C)]
struct DISPLAY_DEVICEW {
    cb: DWORD,
    DeviceName: [u16; 32],
    DeviceString: [u16; 128],
    StateFlags: DWORD,
    DeviceID: [u16; 128],
    DeviceKey: [u16; 128],
}

#[repr(C)]
struct OPENFILENAMEW {
    lStructSize: DWORD,
    hwndOwner: HWND,
    hInstance: HINSTANCE,
    lpstrFilter: *const u16,
    lpstrCustomFilter: *mut u16,
    nMaxCustFilter: DWORD,
    nFilterIndex: DWORD,
    lpstrFile: *mut u16,
    nMaxFile: DWORD,
    lpstrFileTitle: *mut u16,
    nMaxFileTitle: DWORD,
    lpstrInitialDir: *const u16,
    lpstrTitle: *const u16,
    Flags: DWORD,
    nFileOffset: u16,
    nFileExtension: u16,
    lpstrDefExt: *const u16,
    lCustData: isize,
    lpfnHook: *mut c_void,
    lpTemplateName: *const u16,
    pvReserved: *mut c_void,
    dwReserved: DWORD,
    FlagsEx: DWORD,
}

#[repr(C)]
struct TIME_ZONE_INFORMATION {
    Bias: i32,
    StandardName: [u16; 32],
    StandardDate: [u16; 8],
    StandardBias: i32,
    DaylightName: [u16; 32],
    DaylightDate: [u16; 8],
    DaylightBias: i32,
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
    fn ExtractIconExW(
        lpszFile: *const u16,
        nIconIndex: i32,
        phiconLarge: *mut HICON,
        phiconSmall: *mut HICON,
        nIcons: UINT,
    ) -> UINT;
    fn SHChangeNotify(wEventId: i32, uFlags: UINT, dwItem1: *const c_void, dwItem2: *const c_void);
}

// Win32 Constants
const WS_OVERLAPPEDWINDOW: DWORD = 0x00CF_0000;
const WS_VISIBLE: DWORD = 0x1000_0000;
const CW_USEDEFAULT: i32 = -2147483648;
const SW_SHOW: i32 = 5;
const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;
const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;
const IDC_ARROW: *const u16 = 32512 as *const u16;
const IDC_HAND: *const u16 = 32649 as *const u16;
const IDC_IBEAM: *const u16 = 32513 as *const u16;

const WM_CREATE: UINT = 0x0001;
const WM_DESTROY: UINT = 0x0002;
const WM_SIZE: UINT = 0x0005;
const WM_PAINT: UINT = 0x000F;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_GETMINMAXINFO: UINT = 0x0024;
const WM_SETCURSOR: UINT = 0x0020;
const WM_KEYDOWN: UINT = 0x0100;
const WM_CHAR: UINT = 0x0102;
const WM_TIMER: UINT = 0x0113;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_MOUSEWHEEL: UINT = 0x020A;
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_SETTINGCHANGE: UINT = 0x001A;
const WM_SETICON: UINT = 0x0080;
const ICON_SMALL: WPARAM = 0;
const ICON_BIG: WPARAM = 1;
const DI_NORMAL: UINT = 0x0003;
const WM_APP_REFRESH: UINT = 0x8001;
const WM_APP_WALLPAPER: UINT = 0x8002;

const SPI_GETMOUSESPEED: UINT = 0x0070;
const SPI_SETMOUSESPEED: UINT = 0x0071;
const SPI_GETCLIENTAREAANIMATION: UINT = 0x1042;
const SPI_SETCLIENTAREAANIMATION: UINT = 0x1043;
const DISPLAY_DEVICE_ATTACHED_TO_DESKTOP: DWORD = 0x0001;
const DISPLAY_DEVICE_PRIMARY_DEVICE: DWORD = 0x0004;
const OFN_FILEMUSTEXIST: DWORD = 0x0000_1000;
const OFN_PATHMUSTEXIST: DWORD = 0x0000_0800;
const OFN_NOCHANGEDIR: DWORD = 0x0000_0008;
const WAVE_MAPPER: *mut c_void = 0xFFFF_FFFFusize as *mut c_void;

const VK_BACK: WPARAM = 0x08;
const VK_ESCAPE: WPARAM = 0x1B;
const VK_CONTROL: i32 = 0x11;
const VK_PRIOR: WPARAM = 0x21;
const VK_NEXT: WPARAM = 0x22;
const VK_DOWN: WPARAM = 0x28;
const VK_UP: WPARAM = 0x26;

const TME_LEAVE: DWORD = 0x0000_0002;
const SRCCOPY: DWORD = 0x00CC_0020;
const TRANSPARENT: i32 = 1;
const PS_SOLID: i32 = 0;
const PS_NULL: i32 = 5;
const NULL_BRUSH: i32 = 5;
const CLEARTYPE_QUALITY: DWORD = 5;
const DEFAULT_CHARSET: DWORD = 1;

const DT_LEFT: UINT = 0x0000;
const DT_CENTER: UINT = 0x0001;
const DT_RIGHT: UINT = 0x0002;
const DT_VCENTER: UINT = 0x0004;
const DT_WORDBREAK: UINT = 0x0010;
const DT_SINGLELINE: UINT = 0x0020;
const DT_NOPREFIX: UINT = 0x0800;
const DT_END_ELLIPSIS: UINT = 0x8000;

const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
const DWMWA_BORDER_COLOR: DWORD = 34;
const DWMWA_CAPTION_COLOR: DWORD = 35;

const SPI_GETDESKWALLPAPER: UINT = 0x0073;
const SPI_SETDESKWALLPAPER: UINT = 0x0014;
const SPIF_UPDATEINIFILE: UINT = 0x01;
const SPIF_SENDCHANGE: UINT = 0x02;
const ENUM_CURRENT_SETTINGS: DWORD = 0xFFFF_FFFF;

const HKEY_CURRENT_USER: HKEY = 0x8000_0001usize as HKEY;
const HKEY_LOCAL_MACHINE: HKEY = 0x8000_0002usize as HKEY;
const KEY_READ: DWORD = 0x20019;
const KEY_WRITE: DWORD = 0x20006;
const REG_SZ: DWORD = 1;
const REG_DWORD: DWORD = 4;

const TIMER_STATS: usize = 1;

// ---------------------------------------------------------------------------
// Helpers (pure Rust, unit-tested)
// ---------------------------------------------------------------------------

fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn from_wide_buf(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemePreset {
    pub name: &'static str,
    pub bg: &'static str,
    pub accent: &'static str,
}

pub const THEME_PRESETS: &[ThemePreset] = &[
    ThemePreset {
        name: "Ferris Teal",
        bg: "#122222",
        accent: "#E05A2B",
    },
    ThemePreset {
        name: "Obsidian Rust",
        bg: "#0F1115",
        accent: "#CE422B",
    },
    ThemePreset {
        name: "Nord",
        bg: "#1E222A",
        accent: "#88C0D0",
    },
    ThemePreset {
        name: "Win11 Graphite",
        bg: "#1C1C1F",
        accent: "#60CDFF",
    },
    ThemePreset {
        name: "Midnight",
        bg: "#15192B",
        accent: "#A78BFA",
    },
];

pub const ACCENT_SWATCHES: &[(&str, &str)] = &[
    ("Rust", "#E05A2B"),
    ("Blue", "#0078D4"),
    ("Emerald", "#10B981"),
    ("Violet", "#8B5CF6"),
    ("Amber", "#F59E0B"),
];

pub const POWER_PLANS: &[(&str, &str, &str)] = &[
    ("Zrównoważony", "381b4222-f694-41f0-9685-ff5bb260df2e", "Zalecany balans wydajności i zużycia energii"),
    ("Wysoka wydajność", "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c", "Maksymalna wydajność CPU (wyższy pobór mocy)"),
    ("Oszczędzanie energii", "a1841308-3541-4fab-bc81-f71556f20b4a", "Niższe taktowanie dla mniejszego zużycia energii"),
];

pub fn volume_pct_to_dword(pct: i32) -> u32 {
    volume_balance_to_dword(pct, 0)
}

/// Packs master volume (`0..=100`) and stereo balance (`-100..=100`) into a `waveOutSetVolume` DWORD.
pub fn volume_balance_to_dword(pct: i32, balance: i32) -> u32 {
    let p = pct.clamp(0, 100) as f64 / 100.0;
    let b = balance.clamp(-100, 100) as f64 / 100.0;
    let left_scale = if b > 0.0 { 1.0 - b } else { 1.0 };
    let right_scale = if b < 0.0 { 1.0 + b } else { 1.0 };
    let left = (p * left_scale * 65535.0).round().clamp(0.0, 65535.0) as u32;
    let right = (p * right_scale * 65535.0).round().clamp(0.0, 65535.0) as u32;
    left | (right << 16)
}

pub fn format_balance_label(balance: i32) -> String {
    let b = balance.clamp(-100, 100);
    if b == 0 {
        "Środek (0)".to_string()
    } else if b < 0 {
        format!("Lewy {}%", -b)
    } else {
        format!("Prawy {}%", b)
    }
}

pub fn dword_to_volume_pct(dw: u32) -> i32 {
    let left = dw & 0xFFFF;
    let right = (dw >> 16) & 0xFFFF;
    let avg = (left + right) / 2;
    ((avg * 100 + 32767) / 0xFFFF).clamp(0, 100) as i32
}

pub fn clamp_mouse_speed(v: i32) -> i32 {
    v.clamp(1, 20)
}

pub fn parse_power_plan_guid(output: &str) -> Option<String> {
    for tok in output.split_whitespace() {
        let t = tok.trim_matches(|c: char| !c.is_ascii_hexdigit() && c != '-');
        if t.len() == 36
            && t.chars().nth(8) == Some('-')
            && t.chars().nth(13) == Some('-')
            && t.chars().nth(18) == Some('-')
            && t.chars().nth(23) == Some('-')
        {
            return Some(t.to_ascii_lowercase());
        }
    }
    None
}

pub fn parse_hex_color(s: &str) -> Option<u32> {
    let s = s.trim();
    let hex = s.strip_prefix('#').unwrap_or(s);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(rgb(r, g, b))
}

pub fn format_uptime(ms: u64) -> String {
    let total_secs = ms / 1000;
    let days = total_secs / 86400;
    let hours = (total_secs % 86400) / 3600;
    let mins = (total_secs % 3600) / 60;
    if days > 0 {
        format!("{} d {} godz. {} min", days, hours, mins)
    } else if hours > 0 {
        format!("{} godz. {} min", hours, mins)
    } else {
        format!("{} min", mins)
    }
}

pub fn format_bytes_gb(bytes: u64) -> String {
    let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    format!("{:.1} GB", gb)
}

pub fn parse_bool_ini(v: &str) -> Option<bool> {
    match v.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

pub fn format_bool_ini(b: bool) -> &'static str {
    if b {
        "True"
    } else {
        "False"
    }
}

/// Preserves ordering and unknown keys when reading/writing `config.ini`.
#[derive(Debug, Clone)]
pub struct IniConfig {
    entries: Vec<(String, String)>,
}

impl IniConfig {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn parse(content: &str) -> Self {
        let mut entries = Vec::new();
        for raw in content.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            if let Some(eq) = line.find('=') {
                let k = line[..eq].trim().to_ascii_lowercase();
                let v = line[eq + 1..].trim().to_string();
                if !k.is_empty() {
                    if let Some(existing) = entries.iter_mut().find(|(ek, _)| ek == &k) {
                        existing.1 = v;
                    } else {
                        entries.push((k, v));
                    }
                }
            }
        }
        Self { entries }
    }

    pub fn serialize(&self) -> String {
        let mut out = String::new();
        for (k, v) in &self.entries {
            out.push_str(k);
            out.push('=');
            out.push_str(v);
            out.push_str("\r\n");
        }
        out
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        let k = key.to_ascii_lowercase();
        self.entries
            .iter()
            .find(|(ek, _)| ek == &k)
            .map(|(_, v)| v.as_str())
    }

    pub fn set_str(&mut self, key: &str, value: &str) {
        let k = key.to_ascii_lowercase();
        if let Some(existing) = self.entries.iter_mut().find(|(ek, _)| ek == &k) {
            existing.1 = value.to_string();
        } else {
            self.entries.push((k, value.to_string()));
        }
    }

    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        self.get_str(key).and_then(parse_bool_ini).unwrap_or(default)
    }

    pub fn set_bool(&mut self, key: &str, value: bool) {
        self.set_str(key, format_bool_ini(value));
    }

    pub fn get_height(&self) -> i32 {
        self.get_str("height")
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(48)
            .clamp(38, 64)
    }

    pub fn set_height(&mut self, h: i32) {
        self.set_str("height", &h.clamp(38, 64).to_string());
    }

    pub fn get_weather(&self) -> bool {
        if let Some(v) = self.get_str("enableweather").and_then(parse_bool_ini) {
            v
        } else if let Some(v) = self.get_str("showweather").and_then(parse_bool_ini) {
            v
        } else {
            true
        }
    }

    pub fn set_weather(&mut self, value: bool) {
        self.set_bool("enableweather", value);
        // Keep showweather synced if it already exists for FerrisBar.cs compatibility
        if self.get_str("showweather").is_some() {
            self.set_bool("showweather", value);
        }
    }

    pub fn load_from(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(_) => Self::new(),
        }
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(path, self.serialize())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetryInfo {
    pub enabled: bool,
    pub app_version: String,
    pub url_masked: String,
    pub key_status: String,
    pub file_present: bool,
}

impl Default for TelemetryInfo {
    fn default() -> Self {
        Self {
            enabled: false,
            app_version: "nieznana".to_string(),
            url_masked: "nie skonfigurowano".to_string(),
            key_status: "brak klucza".to_string(),
            file_present: false,
        }
    }
}

pub fn mask_url(url: &str) -> String {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return "nie skonfigurowano".to_string();
    }
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);
    let host = without_scheme.split('/').next().unwrap_or(without_scheme);
    if host.len() <= 10 {
        format!("https://{}...", &host[..host.len().min(4)])
    } else {
        let dot_pos = host.find('.').unwrap_or(host.len());
        let sub = &host[..dot_pos];
        let rest = &host[dot_pos..];
        let visible = sub.len().min(4);
        format!("https://{}****{}", &sub[..visible], rest)
    }
}

/// Never returns the raw key! Only status + masked prefix/suffix.
pub fn mask_key_status(key: &str) -> String {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return "brak klucza".to_string();
    }
    if trimmed.len() <= 8 {
        return "ustawiony (****)".to_string();
    }
    format!(
        "ustawiony ({}…{}, {} zn.)",
        &trimmed[..4],
        &trimmed[trimmed.len() - 4..],
        trimmed.len()
    )
}

pub fn parse_telemetry_env(content: &str) -> TelemetryInfo {
    let mut map = HashMap::new();
    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(eq) = line.find('=') {
            let k = line[..eq].trim().to_ascii_uppercase();
            let v = line[eq + 1..].trim().trim_matches('"').to_string();
            map.insert(k, v);
        }
    }
    let enabled = map
        .get("TELEMETRY_ENABLED")
        .and_then(|v| parse_bool_ini(v))
        .unwrap_or(false);
    let app_version = map
        .get("APP_VERSION")
        .filter(|v| !v.is_empty())
        .cloned()
        .unwrap_or_else(|| "nieznana".to_string());
    let url_masked = map
        .get("SUPABASE_URL")
        .map(|u| mask_url(u))
        .unwrap_or_else(|| "nie skonfigurowano".to_string());
    let key_status = map
        .get("SUPABASE_PUBLISHABLE_KEY")
        .map(|k| mask_key_status(k))
        .unwrap_or_else(|| "brak klucza".to_string());
    TelemetryInfo {
        enabled,
        app_version,
        url_masked,
        key_status,
        file_present: true,
    }
}

pub fn matches_search(title: &str, subtitle: &str, keywords: &str, query: &str) -> bool {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return true;
    }
    let hay = format!("{} {} {}", title, subtitle, keywords).to_ascii_lowercase();
    hay.contains(&q)
}

pub fn shorten_path(path: &str, max_chars: usize) -> String {
    let chars: Vec<char> = path.chars().collect();
    if chars.len() <= max_chars || max_chars < 12 {
        return path.to_string();
    }
    let keep = (max_chars - 1) / 2;
    let start: String = chars[..keep].iter().collect();
    let end: String = chars[chars.len() - (max_chars - 1 - keep)..].iter().collect();
    format!("{}…{}", start, end)
}

pub fn initials_from_name(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return "FS".to_string();
    }
    trimmed
        .chars()
        .take(2)
        .collect::<String>()
        .to_ascii_uppercase()
}

pub fn format_file_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

// ---------------------------------------------------------------------------
// Navigation Pages
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavPage {
    System = 0,
    Dzwiek = 1,
    Ekran = 2,
    Zasilanie = 3,
    Personalizacja = 4,
    Siec = 5,
    Aplikacje = 6,
    CzasDostepnosc = 7,
    FerrisShell = 8,
    Telemetria = 9,
    OSystemie = 10,
}

impl NavPage {
    const ALL: [NavPage; 11] = [
        NavPage::System,
        NavPage::Dzwiek,
        NavPage::Ekran,
        NavPage::Zasilanie,
        NavPage::Personalizacja,
        NavPage::Siec,
        NavPage::Aplikacje,
        NavPage::CzasDostepnosc,
        NavPage::FerrisShell,
        NavPage::Telemetria,
        NavPage::OSystemie,
    ];

    const fn title(self) -> &'static str {
        match self {
            NavPage::System => "System",
            NavPage::Dzwiek => "Dźwięk",
            NavPage::Ekran => "Ekran",
            NavPage::Zasilanie => "Zasilanie",
            NavPage::Personalizacja => "Personalizacja",
            NavPage::Siec => "Sieć i internet",
            NavPage::Aplikacje => "Aplikacje i Autostart",
            NavPage::CzasDostepnosc => "Czas i dostępność",
            NavPage::FerrisShell => "FerrisShell",
            NavPage::Telemetria => "Telemetria i Logi",
            NavPage::OSystemie => "O systemie",
        }
    }

    const fn subtitle(self) -> &'static str {
        match self {
            NavPage::System => "Informacje o urządzeniu, pamięci RAM i skrótach",
            NavPage::Dzwiek => "Głośność główna, wyciszenie i ustawienia audio",
            NavPage::Ekran => "Podłączone monitory, rozdzielczość i odświeżanie",
            NavPage::Zasilanie => "Plan zasilania systemu Windows",
            NavPage::Personalizacja => "Tapeta, tryb ciemny, akcent i motywy FerrisBar",
            NavPage::Siec => "Stan połączenia z internetem i aktywne karty sieciowe",
            NavPage::Aplikacje => "Wpisy autostartu, powłoka i szybkie uruchamianie",
            NavPage::CzasDostepnosc => "Strefa czasowa, język, mysz i animacje",
            NavPage::FerrisShell => "Ustawienia paska zadań i akcje sterowania",
            NavPage::Telemetria => "Konfiguracja telemetrii i dziennik zdarzeń",
            NavPage::OSystemie => "Wersja FerrisShell, środowisko Rust i dokumentacja",
        }
    }

    const fn keywords(self) -> &'static str {
        match self {
            NavPage::System => "pc komputer ram pamięć uptime taskmgr menedżer windows",
            NavPage::Dzwiek => "dźwięk audio głośność volume mute wycisz mmsys głośnik",
            NavPage::Ekran => "ekran monitor display rozdzielczość hz desk.cpl display3 display4",
            NavPage::Zasilanie => "zasilanie power bateria plan wydajność oszczędzanie zrównoważony powercfg",
            NavPage::Personalizacja => "tapeta wallpaper motyw theme dark ciemny kolor akcent rust blue emerald violet amber ferris teal obsidian nord graphite midnight",
            NavPage::Siec => "network wifi ethernet online adapter ip dns ferris-net ms-settings",
            NavPage::Aplikacje => "autostart startup run winlogon shell launch ferris-files ferris-explorer ferris-sh ferris-bench",
            NavPage::CzasDostepnosc => "czas język locale strefa timezone mysz prędkość animacje dostępność",
            NavPage::FerrisShell => "config.ini pasek taskbar dockanimation centericons showdate showseconds replacewinkey enableacrylic enableweather height restart przywróć",
            NavPage::Telemetria => "telemetry.env supabase log ferris.log readme prywatność wersja",
            NavPage::OSystemie => "about wersja ferrisshell v3 rust binaries undo.md informacje",
        }
    }

    const fn fluent_glyph(self) -> &'static str {
        match self {
            NavPage::System => "\u{E7F8}",
            NavPage::Dzwiek => "\u{E767}",
            NavPage::Ekran => "\u{E7F4}",
            NavPage::Zasilanie => "\u{E945}",
            NavPage::Personalizacja => "\u{E771}",
            NavPage::Siec => "\u{E774}",
            NavPage::Aplikacje => "\u{E71D}",
            NavPage::CzasDostepnosc => "\u{EC17}",
            NavPage::FerrisShell => "\u{E90F}",
            NavPage::Telemetria => "\u{E9D9}",
            NavPage::OSystemie => "\u{E946}",
        }
    }

    const fn glyph(self) -> &'static str {
        match self {
            NavPage::System => "SYS",
            NavPage::Dzwiek => "AUD",
            NavPage::Ekran => "DSP",
            NavPage::Zasilanie => "PWR",
            NavPage::Personalizacja => "CLR",
            NavPage::Siec => "NET",
            NavPage::Aplikacje => "APP",
            NavPage::CzasDostepnosc => "TIM",
            NavPage::FerrisShell => "BAR",
            NavPage::Telemetria => "LOG",
            NavPage::OSystemie => "INF",
        }
    }
}

// ---------------------------------------------------------------------------
// Hit Testing / Actions
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum SliderKind {
    Volume,
    Balance,
    MouseSpeed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Action {
    SelectPage(NavPage),
    FocusSearch,
    ClearSearch,
    OpenUri(String),
    LaunchExe(String, String), // (exe path or name, args)
    ChangeWallpaper,
    ToggleDarkMode,
    ApplyAccent(usize),
    ApplyTheme(usize),
    SetVolumeSlider(RECT),
    SetVolumePreset(i32),
    SetBalanceSlider(RECT),
    TestSound,
    RefreshAudioDevices,
    ToggleMute,
    SetPowerPlan(String, String), // (guid, name)
    RefreshDisplays,
    RemoveRunEntry(String),
    SetMouseSlider(RECT),
    ToggleAnimations,
    SetTimezone(String, String),
    SetLocale(String, String),
    SetFerrisLang(String),
    RegisterFerrisFileAssoc,
    UnregisterFerrisFileAssoc,
    ToggleWinPrivacy(String),
    RunTelemetryScript(bool),
    RefreshNet,
    ToggleConfigBool(String),
    AdjustBarHeight(i32),
    RestartFerrisBar,
    RestoreWindowsTaskbar,
    OpenFile(String),
    OpenLicense,
    OpenFerrisFolder,
}

#[derive(Debug, Clone)]
struct HitItem {
    rect: RECT,
    action: Action,
    is_text: bool,
}

// ---------------------------------------------------------------------------
// Win32 Registry & System Queries
// ---------------------------------------------------------------------------

fn reg_read_string(root: HKEY, subkey: &str, value_name: &str) -> Option<String> {
    let mut hkey: HKEY = null_mut();
    let sk = wide(subkey);
    if unsafe { RegOpenKeyExW(root, sk.as_ptr(), 0, KEY_READ, &mut hkey) } != 0 {
        return None;
    }
    let vn = wide(value_name);
    let mut size: DWORD = 0;
    let mut vtype: DWORD = 0;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            vn.as_ptr(),
            null_mut(),
            &mut vtype,
            null_mut(),
            &mut size,
        )
    };
    if status != 0 || size == 0 {
        unsafe { RegCloseKey(hkey) };
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let status2 = unsafe {
        RegQueryValueExW(
            hkey,
            vn.as_ptr(),
            null_mut(),
            &mut vtype,
            buf.as_mut_ptr(),
            &mut size,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if status2 != 0 {
        return None;
    }
    let u16_slice: Vec<u16> = buf
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    Some(from_wide_buf(&u16_slice))
}

fn reg_read_dword(root: HKEY, subkey: &str, value_name: &str) -> Option<u32> {
    let mut hkey: HKEY = null_mut();
    let sk = wide(subkey);
    if unsafe { RegOpenKeyExW(root, sk.as_ptr(), 0, KEY_READ, &mut hkey) } != 0 {
        return None;
    }
    let vn = wide(value_name);
    let mut data: u32 = 0;
    let mut size: DWORD = size_of::<u32>() as DWORD;
    let mut vtype: DWORD = 0;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            vn.as_ptr(),
            null_mut(),
            &mut vtype,
            (&mut data as *mut u32).cast(),
            &mut size,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if status == 0 && vtype == REG_DWORD {
        Some(data)
    } else {
        None
    }
}

fn reg_write_dword(root: HKEY, subkey: &str, value_name: &str, val: u32) -> bool {
    let mut hkey: HKEY = null_mut();
    let sk = wide(subkey);
    let mut disp: DWORD = 0;
    let status = unsafe {
        RegCreateKeyExW(
            root,
            sk.as_ptr(),
            0,
            null(),
            0,
            KEY_WRITE,
            null(),
            &mut hkey,
            &mut disp,
        )
    };
    if status != 0 {
        return false;
    }
    let vn = wide(value_name);
    let res = unsafe {
        RegSetValueExW(
            hkey,
            vn.as_ptr(),
            0,
            REG_DWORD,
            (&val as *const u32).cast(),
            size_of::<u32>() as DWORD,
        )
    };
    unsafe { RegCloseKey(hkey) };
    res == 0
}

fn reg_write_string(root: HKEY, subkey: &str, value_name: &str, val: &str) -> bool {
    let mut hkey: HKEY = null_mut();
    let sk = wide(subkey);
    let mut disp: DWORD = 0;
    let status = unsafe {
        RegCreateKeyExW(
            root,
            sk.as_ptr(),
            0,
            null(),
            0,
            KEY_WRITE,
            null(),
            &mut hkey,
            &mut disp,
        )
    };
    if status != 0 {
        return false;
    }
    let vn = if value_name.is_empty() {
        vec![0u16]
    } else {
        wide(value_name)
    };
    let data = wide(val);
    let byte_len = (data.len() * size_of::<u16>()) as DWORD;
    let res = unsafe {
        RegSetValueExW(
            hkey,
            if value_name.is_empty() { null() } else { vn.as_ptr() },
            0,
            REG_SZ,
            data.as_ptr().cast(),
            byte_len,
        )
    };
    unsafe { RegCloseKey(hkey) };
    res == 0
}

fn reg_delete_value(root: HKEY, subkey: &str, value_name: &str) -> bool {
    let mut hkey: HKEY = null_mut();
    let sk = wide(subkey);
    if unsafe { RegOpenKeyExW(root, sk.as_ptr(), 0, KEY_WRITE, &mut hkey) } != 0 {
        return false;
    }
    let vn = wide(value_name);
    let res = unsafe { RegDeleteValueW(hkey, vn.as_ptr()) };
    unsafe { RegCloseKey(hkey) };
    res == 0
}

fn reg_delete_tree(root: HKEY, subkey: &str) -> bool {
    let sk = wide(subkey);
    let res = unsafe { RegDeleteTreeW(root, sk.as_ptr()) };
    res == 0
}

fn normalize_ferris_lang(code: &str) -> &'static str {
    let cleaned = code.trim().trim_matches(|c| c == '"' || c == '\'').trim();
    if cleaned.is_empty() {
        return "pl";
    }
    let primary = cleaned
        .split(['-', '_'])
        .next()
        .unwrap_or(cleaned)
        .to_ascii_lowercase();
    FERRIS_LANGS
        .iter()
        .find(|(c, _, _)| *c == primary)
        .map(|(c, _, _)| *c)
        .unwrap_or("pl")
}

fn lang_native_label(code: &str) -> &'static str {
    let norm = normalize_ferris_lang(code);
    FERRIS_LANGS
        .iter()
        .find(|(c, _, _)| *c == norm)
        .map(|(_, _, name)| *name)
        .unwrap_or("Polski")
}

fn is_lang_ini_key(key: &str) -> bool {
    key.eq_ignore_ascii_case("lang") || key.eq_ignore_ascii_case("language")
}

fn parse_lang_ini(content: &str) -> String {
    let text = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut found: Option<&'static str> = None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty()
            || line.starts_with('#')
            || line.starts_with(';')
            || (line.starts_with('[') && line.ends_with(']'))
        {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if is_lang_ini_key(k.trim()) {
                found = Some(normalize_ferris_lang(v));
            }
        }
    }
    found.unwrap_or("pl").to_string()
}

fn write_lang_ini_str(content: &str, code: &str) -> String {
    let canonical = normalize_ferris_lang(code);
    let (bom, text) = match content.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", content),
    };
    let mut lines: Vec<String> = Vec::new();
    let mut replaced = false;
    for raw in text.lines() {
        let trimmed = raw.trim();
        let skip = trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with(';')
            || (trimmed.starts_with('[') && trimmed.ends_with(']'));
        if !skip {
            if let Some((k, _)) = trimmed.split_once('=') {
                if is_lang_ini_key(k.trim()) {
                    if !replaced {
                        lines.push(format!("lang={canonical}"));
                        replaced = true;
                    }
                    continue;
                }
            }
        }
        lines.push(raw.to_string());
    }
    if !replaced {
        lines.push(format!("lang={canonical}"));
    }
    let mut out = String::with_capacity(content.len() + 16);
    out.push_str(bom);
    for line in lines {
        out.push_str(&line);
        out.push_str("\r\n");
    }
    out
}

fn load_ferris_lang(path: &Path) -> String {
    fs::read_to_string(path)
        .map(|s| parse_lang_ini(&s))
        .unwrap_or_else(|_| "pl".to_string())
}

fn save_ferris_lang(path: &Path, code: &str) -> std::io::Result<()> {
    let existing = fs::read_to_string(path).unwrap_or_default();
    let updated = write_lang_ini_str(&existing, code);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(path, updated)
}

fn is_ferris_file_assoc_registered() -> bool {
    let note_cmd = reg_read_string(
        HKEY_CURRENT_USER,
        &format!(r"Software\Classes\{}\shell\open\command", NOTE_PROGID),
        "",
    );
    let view_cmd = reg_read_string(
        HKEY_CURRENT_USER,
        &format!(r"Software\Classes\{}\shell\open\command", VIEW_PROGID),
        "",
    );
    note_cmd.is_some() && view_cmd.is_some()
}

fn register_ferris_file_associations() -> bool {
    let note_exe = format!(r"{}\ferris-note.exe", FERRIS_DIR);
    let view_exe = format!(r"{}\ferris-view.exe", FERRIS_DIR);
    let note_cmd = format!("\"{}\" \"%1\"", note_exe);
    let view_cmd = format!("\"{}\" \"%1\"", view_exe);
    let note_icon = format!("\"{}\",0", note_exe);
    let view_icon = format!("\"{}\",0", view_exe);

    let mut ok = true;
    // Register non-destructive ProgIDs under HKCU\Software\Classes
    ok &= reg_write_string(HKEY_CURRENT_USER, &format!(r"Software\Classes\{}", NOTE_PROGID), "", "Dokument FerrisNote");
    ok &= reg_write_string(HKEY_CURRENT_USER, &format!(r"Software\Classes\{}\DefaultIcon", NOTE_PROGID), "", &note_icon);
    ok &= reg_write_string(HKEY_CURRENT_USER, &format!(r"Software\Classes\{}\shell\open\command", NOTE_PROGID), "", &note_cmd);
    ok &= reg_write_string(HKEY_CURRENT_USER, r"Software\Classes\Applications\ferris-note.exe", "FriendlyAppName", "FerrisNote");
    ok &= reg_write_string(HKEY_CURRENT_USER, r"Software\Classes\Applications\ferris-note.exe\shell\open\command", "", &note_cmd);

    ok &= reg_write_string(HKEY_CURRENT_USER, &format!(r"Software\Classes\{}", VIEW_PROGID), "", "Obraz FerrisView");
    ok &= reg_write_string(HKEY_CURRENT_USER, &format!(r"Software\Classes\{}\DefaultIcon", VIEW_PROGID), "", &view_icon);
    ok &= reg_write_string(HKEY_CURRENT_USER, &format!(r"Software\Classes\{}\shell\open\command", VIEW_PROGID), "", &view_cmd);
    ok &= reg_write_string(HKEY_CURRENT_USER, r"Software\Classes\Applications\ferris-view.exe", "FriendlyAppName", "FerrisView");
    ok &= reg_write_string(HKEY_CURRENT_USER, r"Software\Classes\Applications\ferris-view.exe\shell\open\command", "", &view_cmd);

    // Non-destructive OpenWithProgids entries (never overwrites UserChoice or HKLM)
    for ext in NOTE_EXTS {
        let key = format!(r"Software\Classes\{}\OpenWithProgids", ext);
        ok &= reg_write_string(HKEY_CURRENT_USER, &key, NOTE_PROGID, "");
    }
    for ext in VIEW_EXTS {
        let key = format!(r"Software\Classes\{}\OpenWithProgids", ext);
        ok &= reg_write_string(HKEY_CURRENT_USER, &key, VIEW_PROGID, "");
    }

    unsafe {
        // SHCNE_ASSOCCHANGED = 0x08000000, SHCNF_IDLIST = 0x0000
        SHChangeNotify(0x0800_0000, 0, null(), null());
    }
    ok
}

fn unregister_ferris_file_associations() {
    for ext in NOTE_EXTS {
        let key = format!(r"Software\Classes\{}\OpenWithProgids", ext);
        let _ = reg_delete_value(HKEY_CURRENT_USER, &key, NOTE_PROGID);
    }
    for ext in VIEW_EXTS {
        let key = format!(r"Software\Classes\{}\OpenWithProgids", ext);
        let _ = reg_delete_value(HKEY_CURRENT_USER, &key, VIEW_PROGID);
    }
    let _ = reg_delete_tree(HKEY_CURRENT_USER, &format!(r"Software\Classes\{}", NOTE_PROGID));
    let _ = reg_delete_tree(HKEY_CURRENT_USER, &format!(r"Software\Classes\{}", VIEW_PROGID));
    let _ = reg_delete_tree(HKEY_CURRENT_USER, r"Software\Classes\Applications\ferris-note.exe");
    let _ = reg_delete_tree(HKEY_CURRENT_USER, r"Software\Classes\Applications\ferris-view.exe");
    unsafe {
        SHChangeNotify(0x0800_0000, 0, null(), null());
    }
}

fn get_pc_name() -> String {
    let mut buf = vec![0u16; 64];
    let mut size: DWORD = buf.len() as DWORD;
    if unsafe { GetComputerNameW(buf.as_mut_ptr(), &mut size) } != 0 {
        from_wide_buf(&buf[..size as usize])
    } else {
        env::var("COMPUTERNAME").unwrap_or_else(|_| "PC".to_string())
    }
}

fn get_windows_version() -> String {
    let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let mut product = reg_read_string(HKEY_LOCAL_MACHINE, key, "ProductName")
        .unwrap_or_else(|| "Windows".to_string());
    let display_ver = reg_read_string(HKEY_LOCAL_MACHINE, key, "DisplayVersion").unwrap_or_default();
    let build_str = reg_read_string(HKEY_LOCAL_MACHINE, key, "CurrentBuild").unwrap_or_default();
    if let Ok(build_num) = build_str.parse::<u32>() {
        if build_num >= 22000 && product.contains("Windows 10") {
            product = product.replace("Windows 10", "Windows 11");
        }
    }
    match (display_ver.is_empty(), build_str.is_empty()) {
        (false, false) => format!("{} {} (build {})", product, display_ver, build_str),
        (true, false) => format!("{} (build {})", product, build_str),
        _ => product,
    }
}

fn get_memory_info() -> (u64, u64, u32) {
    let mut ms: MEMORYSTATUSEX = unsafe { zeroed() };
    ms.dwLength = size_of::<MEMORYSTATUSEX>() as DWORD;
    if unsafe { GlobalMemoryStatusEx(&mut ms) } != 0 {
        let used = ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys);
        (used, ms.ullTotalPhys, ms.dwMemoryLoad)
    } else {
        (0, 0, 0)
    }
}

fn get_display_info() -> String {
    let mut dm: DEVMODEW = unsafe { zeroed() };
    dm.dmSize = size_of::<DEVMODEW>() as u16;
    if unsafe { EnumDisplaySettingsW(null(), ENUM_CURRENT_SETTINGS, &mut dm) } != 0 {
        format!(
            "{} × {} @ {} Hz",
            dm.dmPelsWidth, dm.dmPelsHeight, dm.dmDisplayFrequency
        )
    } else {
        let w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        format!("{} × {}", w, h)
    }
}

fn resolve_wallpaper_file() -> Option<String> {
    let mut buf = vec![0u16; 512];
    if unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as UINT,
            buf.as_mut_ptr().cast(),
            0,
        )
    } != 0
    {
        let p = from_wide_buf(&buf);
        if !p.is_empty() && Path::new(&p).exists() {
            return Some(p);
        }
    }
    if let Some(p) = reg_read_string(HKEY_CURRENT_USER, r"Control Panel\Desktop", "WallPaper") {
        if !p.is_empty() && Path::new(&p).exists() {
            return Some(p);
        }
    }
    if let Ok(appdata) = env::var("APPDATA") {
        let transcoded = Path::new(&appdata).join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
        if transcoded.exists() {
            return Some(transcoded.to_string_lossy().to_string());
        }
    }
    None
}

fn load_wallpaper_thumbnail(path: &str, dst_w: i32, dst_h: i32) -> HBITMAP {
    unsafe {
        let wpath = wide(path);
        let mut src_img: *mut c_void = null_mut();
        if GdipCreateBitmapFromFile(wpath.as_ptr(), &mut src_img) != 0 || src_img.is_null() {
            return null_mut();
        }
        let mut sw: u32 = 0;
        let mut sh: u32 = 0;
        let _ = GdipGetImageWidth(src_img, &mut sw);
        let _ = GdipGetImageHeight(src_img, &mut sh);
        if sw == 0 || sh == 0 {
            let _ = GdipDisposeImage(src_img);
            return null_mut();
        }

        // Aspect-fill (center crop) into crisp thumbnail
        let src_aspect = sw as f64 / sh as f64;
        let dst_aspect = dst_w as f64 / dst_h as f64;
        let (sx, sy, cw, ch) = if src_aspect > dst_aspect {
            let cw = (sh as f64 * dst_aspect).round() as i32;
            let sx = ((sw as i32) - cw) / 2;
            (sx, 0, cw.max(1), sh as i32)
        } else {
            let ch = (sw as f64 / dst_aspect).round() as i32;
            let sy = ((sh as i32) - ch) / 2;
            (0, sy, sw as i32, ch.max(1))
        };

        let mut dst_bmp: *mut c_void = null_mut();
        let mut hbmp: HBITMAP = null_mut();
        if GdipCreateBitmapFromScan0(
            dst_w,
            dst_h,
            dst_w * 4,
            PIXEL_FORMAT_32BPP_ARGB,
            null_mut(),
            &mut dst_bmp,
        ) == 0
            && !dst_bmp.is_null()
        {
            let mut gfx: *mut c_void = null_mut();
            if GdipGetImageGraphicsContext(dst_bmp, &mut gfx) == 0 && !gfx.is_null() {
                let _ = GdipSetInterpolationMode(gfx, INTERP_HIGH_QUALITY_BICUBIC);
                let _ = GdipDrawImageRectRectI(
                    gfx,
                    src_img,
                    0,
                    0,
                    dst_w,
                    dst_h,
                    sx,
                    sy,
                    cw,
                    ch,
                    UNIT_PIXEL,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                );
                let _ = GdipDeleteGraphics(gfx);
            }
            let _ = GdipCreateHBITMAPFromBitmap(dst_bmp, &mut hbmp, 0xFF1A202C);
            let _ = GdipDisposeImage(dst_bmp);
        }
        let _ = GdipDisposeImage(src_img);
        hbmp
    }
}

fn get_wallpaper_path() -> String {
    let mut buf = vec![0u16; 512];
    if unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as UINT,
            buf.as_mut_ptr().cast(),
            0,
        )
    } != 0
    {
        let p = from_wide_buf(&buf);
        if p.is_empty() {
            "Brak tapety / jednolity kolor".to_string()
        } else {
            p
        }
    } else {
        "Nie udało się odczytać".to_string()
    }
}

fn is_dark_mode_enabled() -> bool {
    let key = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    reg_read_dword(HKEY_CURRENT_USER, key, "AppsUseLightTheme")
        .map(|v| v == 0)
        .unwrap_or(true)
}

fn set_dark_mode_enabled(dark: bool) {
    let key = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let val = if dark { 0 } else { 1 };
    reg_write_dword(HKEY_CURRENT_USER, key, "AppsUseLightTheme", val);
    reg_write_dword(HKEY_CURRENT_USER, key, "SystemUsesLightTheme", val);
    let param = wide("ImmersiveColorSet");
    let mut _res: usize = 0;
    unsafe {
        SendMessageTimeoutW(
            0xFFFFusize as HWND,
            WM_SETTINGCHANGE,
            0,
            param.as_ptr(),
            0x0002, // SMTO_ABORTIFHUNG
            1500,
            &mut _res,
        );
    }
}

fn shell_execute_open(target: &str, args: &str) {
    let op = wide("open");
    let file = wide(target);
    let params = wide(args);
    let params_ptr = if args.is_empty() {
        null()
    } else {
        params.as_ptr()
    };
    unsafe {
        ShellExecuteW(null_mut(), op.as_ptr(), file.as_ptr(), params_ptr, null(), SW_SHOW);
    }
}

fn ferris_bin_path(exe: &str) -> String {
    let full = Path::new(FERRIS_DIR).join(exe);
    if full.exists() {
        full.to_string_lossy().to_string()
    } else {
        exe.to_string()
    }
}

fn get_autostart_status() -> (bool, String) {
    let run_key = r"Software\Microsoft\Windows\CurrentVersion\Run";
    if let Some(val) = reg_read_string(HKEY_CURRENT_USER, run_key, "FerrisBar") {
        return (true, format!("HKCU\\...\\Run → {}", shorten_path(&val, 42)));
    }
    if let Ok(appdata) = env::var("APPDATA") {
        let startup = Path::new(&appdata)
            .join(r"Microsoft\Windows\Start Menu\Programs\Startup");
        for name in ["FerrisBar.lnk", "FerrisBar.cmd", "ferris-bar.lnk"] {
            if startup.join(name).exists() {
                return (true, format!("Folder Autostart → {}", name));
            }
        }
    }
    let task_ok = Command::new("schtasks")
        .args(["/Query", "/TN", "FerrisBar"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if task_ok {
        return (
            true,
            "Włączony (Harmonogram zadań — Admin) → \\FerrisBar".to_string(),
        );
    }
    (false, "Nie wykryto wpisu w HKCU\\Run, Autostarcie ani Harmonogramie zadań".to_string())
}

fn get_winlogon_shells() -> (String, String) {
    let key = r"Software\Microsoft\Windows NT\CurrentVersion\Winlogon";
    let hkcu = reg_read_string(HKEY_CURRENT_USER, key, "Shell")
        .unwrap_or_else(|| "(domyślny / nie ustawiono)".to_string());
    let hklm = reg_read_string(HKEY_LOCAL_MACHINE, key, "Shell")
        .unwrap_or_else(|| "explorer.exe".to_string());
    (hkcu, hklm)
}

fn get_volume_pct() -> i32 {
    let mut dw: DWORD = 0;
    if unsafe { waveOutGetVolume(WAVE_MAPPER, &mut dw) } == 0 {
        dword_to_volume_pct(dw)
    } else {
        75
    }
}

fn set_volume_and_balance(pct: i32, balance: i32) {
    let dw = volume_balance_to_dword(pct, balance);
    unsafe {
        let _ = waveOutSetVolume(WAVE_MAPPER, dw);
    }
}

fn enum_audio_outputs() -> Vec<(String, u16)> {
    let mut out = Vec::new();
    let count = unsafe { waveOutGetNumDevs() };
    for i in 0..count {
        let mut caps: WAVEOUTCAPSW = unsafe { zeroed() };
        if unsafe { waveOutGetDevCapsW(i as usize, &mut caps, size_of::<WAVEOUTCAPSW>() as UINT) } == 0 {
            let name = from_wide_buf(&caps.szPname);
            if !name.is_empty() {
                out.push((name, caps.wChannels));
            }
        }
    }
    out
}

fn enum_audio_inputs() -> Vec<(String, u16)> {
    let mut out = Vec::new();
    let count = unsafe { waveInGetNumDevs() };
    for i in 0..count {
        let mut caps: WAVEINCAPSW = unsafe { zeroed() };
        if unsafe { waveInGetDevCapsW(i as usize, &mut caps, size_of::<WAVEINCAPSW>() as UINT) } == 0 {
            let name = from_wide_buf(&caps.szPname);
            if !name.is_empty() {
                out.push((name, caps.wChannels));
            }
        }
    }
    out
}

fn format_channels(ch: u16) -> String {
    match ch {
        1 => "Mono (1 kan.)".to_string(),
        2 => "Stereo (2 kan.)".to_string(),
        6 => "5.1 (6 kan.)".to_string(),
        8 => "7.1 (8 kan.)".to_string(),
        n => format!("{} kan.", n),
    }
}

fn set_volume_pct(pct: i32) {
    let dw = volume_pct_to_dword(pct);
    unsafe {
        let _ = waveOutSetVolume(WAVE_MAPPER, dw);
    }
}

#[derive(Debug, Clone)]
struct DisplayMonitorInfo {
    device: String,
    friendly: String,
    resolution: String,
    hz: u32,
    pos: String,
    primary: bool,
}

fn enum_displays() -> Vec<DisplayMonitorInfo> {
    let mut out = Vec::new();
    let mut idx: DWORD = 0;
    loop {
        let mut dd: DISPLAY_DEVICEW = unsafe { zeroed() };
        dd.cb = size_of::<DISPLAY_DEVICEW>() as DWORD;
        if unsafe { EnumDisplayDevicesW(null(), idx, &mut dd, 0) } == 0 {
            break;
        }
        idx += 1;
        if (dd.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP) == 0 {
            continue;
        }
        let dev_name = from_wide_buf(&dd.DeviceName);
        let friendly = from_wide_buf(&dd.DeviceString);
        let primary = (dd.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE) != 0;
        let mut dm: DEVMODEW = unsafe { zeroed() };
        dm.dmSize = size_of::<DEVMODEW>() as u16;
        let dev_w = wide(&dev_name);
        let (resolution, hz, pos) = if unsafe {
            EnumDisplaySettingsW(dev_w.as_ptr(), ENUM_CURRENT_SETTINGS, &mut dm)
        } != 0
        {
            let px = i32::from_ne_bytes([
                dm._union_pad[0],
                dm._union_pad[1],
                dm._union_pad[2],
                dm._union_pad[3],
            ]);
            let py = i32::from_ne_bytes([
                dm._union_pad[4],
                dm._union_pad[5],
                dm._union_pad[6],
                dm._union_pad[7],
            ]);
            (
                format!("{} × {}", dm.dmPelsWidth, dm.dmPelsHeight),
                dm.dmDisplayFrequency,
                format!("({}, {})", px, py),
            )
        } else {
            ("nieznana".to_string(), 0, "(0, 0)".to_string())
        };
        let short_dev = dev_name.trim_start_matches(r"\\.\").to_string();
        out.push(DisplayMonitorInfo {
            device: short_dev,
            friendly,
            resolution,
            hz,
            pos,
            primary,
        });
    }
    out
}

fn get_active_power_plan() -> (String, String) {
    let out = Command::new("powercfg")
        .arg("/getactivescheme")
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    if let Ok(o) = out {
        if o.status.success() {
            let txt = String::from_utf8_lossy(&o.stdout);
            let guid = parse_power_plan_guid(&txt).unwrap_or_default();
            let name = POWER_PLANS
                .iter()
                .find(|(_, g, _)| *g == guid.as_str())
                .map(|(n, _, _)| n.to_string())
                .unwrap_or_else(|| {
                    if let Some(s) = txt.find('(') {
                        if let Some(e) = txt[s + 1..].find(')') {
                            return txt[s + 1..s + 1 + e].to_string();
                        }
                    }
                    "Plan niestandardowy".to_string()
                });
            return (guid, name);
        }
    }
    (String::new(), "Nieznany".to_string())
}

fn set_power_plan(guid: &str) -> bool {
    Command::new("powercfg")
        .args(["/setactive", guid])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn enum_hkcu_run() -> Vec<(String, String)> {
    let mut items = Vec::new();
    let mut hkey: HKEY = null_mut();
    let sk = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, sk.as_ptr(), 0, KEY_READ, &mut hkey) } != 0 {
        return items;
    }
    let mut idx: DWORD = 0;
    loop {
        let mut name_buf = vec![0u16; 260];
        let mut name_len: DWORD = name_buf.len() as DWORD;
        let mut vtype: DWORD = 0;
        let mut data_buf = vec![0u8; 1024];
        let mut data_len: DWORD = data_buf.len() as DWORD;
        let rc = unsafe {
            RegEnumValueW(
                hkey,
                idx,
                name_buf.as_mut_ptr(),
                &mut name_len,
                null_mut(),
                &mut vtype,
                data_buf.as_mut_ptr(),
                &mut data_len,
            )
        };
        if rc != 0 {
            break;
        }
        idx += 1;
        let name = from_wide_buf(&name_buf[..name_len as usize]);
        let u16s: Vec<u16> = data_buf[..data_len as usize]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let val = from_wide_buf(&u16s);
        if !name.is_empty() {
            items.push((name, val));
        }
    }
    unsafe { RegCloseKey(hkey) };
    items
}

fn delete_hkcu_run(name: &str) -> bool {
    let mut hkey: HKEY = null_mut();
    let sk = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, sk.as_ptr(), 0, KEY_WRITE, &mut hkey) } != 0 {
        return false;
    }
    let vn = wide(name);
    let rc = unsafe { RegDeleteValueW(hkey, vn.as_ptr()) };
    unsafe { RegCloseKey(hkey) };
    rc == 0
}

fn pick_wallpaper_dialog(hwnd: HWND) -> Option<String> {
    let mut file_buf = vec![0u16; 520];
    let filter_str = "Obrazy (*.png;*.jpg;*.jpeg;*.bmp)\0*.png;*.jpg;*.jpeg;*.bmp\0Wszystkie pliki (*.*)\0*.*\0\0";
    let filter: Vec<u16> = filter_str.encode_utf16().collect();
    let title = wide("Wybierz tapetę pulpitu");
    let mut ofn: OPENFILENAMEW = unsafe { zeroed() };
    ofn.lStructSize = size_of::<OPENFILENAMEW>() as DWORD;
    ofn.hwndOwner = hwnd;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as DWORD;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    if unsafe { GetOpenFileNameW(&mut ofn) } != 0 {
        let p = from_wide_buf(&file_buf);
        if !p.is_empty() {
            return Some(p);
        }
    }
    None
}

fn get_mouse_speed() -> i32 {
    let mut speed: i32 = 10;
    if unsafe {
        SystemParametersInfoW(SPI_GETMOUSESPEED, 0, (&mut speed as *mut i32).cast(), 0)
    } != 0
    {
        clamp_mouse_speed(speed)
    } else {
        10
    }
}

fn set_mouse_speed(speed: i32) {
    let s = clamp_mouse_speed(speed) as usize;
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_SETMOUSESPEED,
            0,
            s as *mut c_void,
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        );
    }
}

fn get_animations_enabled() -> bool {
    let mut enabled: BOOL = 1;
    if unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut BOOL).cast(),
            0,
        )
    } != 0
    {
        enabled != 0
    } else {
        true
    }
}

fn set_animations_enabled(enabled: bool) {
    let val: usize = if enabled { 1 } else { 0 };
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_SETCLIENTAREAANIMATION,
            0,
            val as *mut c_void,
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        );
    }
}

fn get_timezone_label() -> String {
    let mut tzi: TIME_ZONE_INFORMATION = unsafe { zeroed() };
    let _ = unsafe { GetTimeZoneInformation(&mut tzi) };
    let name = from_wide_buf(&tzi.StandardName);
    let offset_min = -tzi.Bias;
    let sign = if offset_min >= 0 { "+" } else { "-" };
    let abs = offset_min.abs();
    format!("{} (UTC{}{:02}:{:02})", name, sign, abs / 60, abs % 60)
}

fn get_timezone_id() -> String {
    let out = Command::new("tzutil")
        .arg("/g")
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        _ => String::new(),
    }
}

fn set_windows_timezone(tz_id: &str) -> bool {
    Command::new("tzutil")
        .args(["/s", tz_id])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn set_windows_locale(culture: &str) -> bool {
    if !culture
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return false;
    }
    let script = format!("Set-Culture {}", culture);
    Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[derive(Debug, Clone, Default)]
struct WinPrivacyState {
    ad_id_enabled: bool,
    tailored_enabled: bool,
    feedback_enabled: bool,
    track_progs_enabled: bool,
    hklm_allow_telemetry: Option<u32>,
}

fn read_win_privacy_state() -> WinPrivacyState {
    let ad = reg_read_dword(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo",
        "Enabled",
    )
    .map(|v| v != 0)
    .unwrap_or(true);
    let tailored = reg_read_dword(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\Privacy",
        "TailoredExperiencesWithDiagnosticDataEnabled",
    )
    .map(|v| v != 0)
    .unwrap_or(true);
    let feedback = reg_read_dword(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Siuf\Rules",
        "NumberOfSIUFInPeriod",
    )
    .map(|v| v != 0)
    .unwrap_or(true);
    let track = reg_read_dword(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        "Start_TrackProgs",
    )
    .map(|v| v != 0)
    .unwrap_or(true);
    let hklm = reg_read_dword(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Policies\Microsoft\Windows\DataCollection",
        "AllowTelemetry",
    );
    WinPrivacyState {
        ad_id_enabled: ad,
        tailored_enabled: tailored,
        feedback_enabled: feedback,
        track_progs_enabled: track,
        hklm_allow_telemetry: hklm,
    }
}

pub fn format_hklm_telemetry_badge(val: Option<u32>) -> &'static str {
    match val {
        Some(0) => "Wyłączona / Minimalna (0)",
        Some(_) => "Włączona (polityka)",
        None => "Domyślna (włączona)",
    }
}

fn shell_execute_runas(target: &str, args: &str) {
    let op = wide("runas");
    let file = wide(target);
    let params = wide(args);
    unsafe {
        ShellExecuteW(null_mut(), op.as_ptr(), file.as_ptr(), params.as_ptr(), null(), SW_SHOW);
    }
}

fn get_disk_c_info() -> (u64, u64, u32) {
    let root = wide("C:\\");
    let mut avail: u64 = 0;
    let mut total: u64 = 0;
    let mut free: u64 = 0;
    if unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut avail, &mut total, &mut free) } != 0
        && total > 0
    {
        let used = total.saturating_sub(free);
        let pct = ((used as u128 * 100) / total as u128) as u32;
        (used, total, pct)
    } else {
        (0, 0, 0)
    }
}

fn get_cpu_short_name() -> String {
    let raw = reg_read_string(
        HKEY_LOCAL_MACHINE,
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    )
    .unwrap_or_else(|| "CPU".to_string());
    let cleaned = raw
        .replace("6-Core Processor", "")
        .replace("8-Core Processor", "")
        .replace("12-Core Processor", "")
        .replace("16-Core Processor", "")
        .replace("(R)", "")
        .replace("(TM)", "");
    let s = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() {
        "CPU".to_string()
    } else {
        s
    }
}

fn extract_single_icon(candidates: &[(&str, i32)]) -> HICON {
    for &(path, index) in candidates {
        if Path::new(path).exists() {
            let p = wide(path);
            let mut large: HICON = null_mut();
            let mut small: HICON = null_mut();
            let count = unsafe { ExtractIconExW(p.as_ptr(), index, &mut large, &mut small, 1) };
            if count > 0 {
                if !small.is_null() {
                    if !large.is_null() {
                        unsafe { DestroyIcon(large) };
                    }
                    return small;
                }
                if !large.is_null() {
                    return large;
                }
            }
        }
    }
    null_mut()
}

fn load_nav_icons() -> ([HICON; 11], HICON) {
    let icons: [HICON; 11] = [
        extract_single_icon(&[(r"C:\Windows\System32\imageres.dll", 109), (r"C:\Windows\System32\shell32.dll", 15)]),
        extract_single_icon(&[(r"C:\Windows\System32\SndVol.exe", 0), (r"C:\Windows\System32\mmres.dll", 0)]),
        extract_single_icon(&[(r"C:\Windows\System32\desk.cpl", 0), (r"C:\Windows\System32\imageres.dll", 109)]),
        extract_single_icon(&[(r"C:\Windows\System32\powercpl.dll", 0), (r"C:\Windows\System32\imageres.dll", 109)]),
        extract_single_icon(&[(r"C:\Windows\System32\themecpl.dll", 0), (r"C:\Windows\System32\imageres.dll", 109)]),
        extract_single_icon(&[(r"C:\Windows\System32\netcenter.dll", 0), (r"C:\Windows\System32\shell32.dll", 17)]),
        extract_single_icon(&[(r"C:\Windows\System32\appwiz.cpl", 0), (r"C:\Windows\System32\shell32.dll", 2)]),
        extract_single_icon(&[(r"C:\Windows\System32\timedate.cpl", 0), (r"C:\Windows\System32\shell32.dll", 21)]),
        extract_single_icon(&[(r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe", 0), (r"C:\Windows\System32\control.exe", 0)]),
        extract_single_icon(&[(r"C:\Windows\System32\ActionCenterCPL.dll", 0), (r"C:\Windows\System32\imageres.dll", 78)]),
        extract_single_icon(&[(r"C:\Windows\System32\imageres.dll", 76), (r"C:\Windows\System32\shell32.dll", 277)]),
    ];
    let taskmgr = extract_single_icon(&[(r"C:\Windows\System32\taskmgr.exe", 0)]);
    (icons, taskmgr)
}

fn extract_settings_icons() -> (HICON, HICON) {
    for path in [
        r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe",
        r"C:\Windows\System32\control.exe",
    ] {
        if Path::new(path).exists() {
            let p = wide(path);
            let mut large: HICON = null_mut();
            let mut small: HICON = null_mut();
            let count = unsafe { ExtractIconExW(p.as_ptr(), 0, &mut large, &mut small, 1) };
            if count > 0 && (!large.is_null() || !small.is_null()) {
                return (large, small);
            }
        }
    }
    (null_mut(), null_mut())
}

fn get_locale_label() -> String {
    let mut buf = vec![0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if n > 0 {
        from_wide_buf(&buf)
    } else {
        "pl-PL".to_string()
    }
}

fn count_deployed_binaries() -> usize {
    let Ok(entries) = fs::read_dir(FERRIS_DIR) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| {
            e.path()
                .extension()
                .and_then(|x| x.to_str())
                .map(|x| x.eq_ignore_ascii_case("exe"))
                .unwrap_or(false)
        })
        .count()
}

fn get_rust_version() -> String {
    let out = Command::new("rustc")
        .arg("--version")
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    if let Ok(o) = out {
        if o.status.success() {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if !s.is_empty() {
                return s;
            }
        }
    }
    if let Ok(profile) = env::var("USERPROFILE") {
        let rustc = Path::new(&profile).join(r".cargo\bin\rustc.exe");
        if rustc.exists() {
            if let Ok(o) = Command::new(rustc)
                .arg("--version")
                .creation_flags(CREATE_NO_WINDOW)
                .output()
            {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if !s.is_empty() {
                    return s;
                }
            }
        }
    }
    "rustc (brak w PATH)".to_string()
}

fn get_log_summary() -> String {
    match fs::metadata(LOG_PATH) {
        Ok(m) => format!("Rozmiar: {} ({})", format_file_size(m.len()), LOG_PATH),
        Err(_) => "Plik ferris.log nie istnieje".to_string(),
    }
}

#[derive(Debug, Clone)]
struct NetStatus {
    checking: bool,
    online: bool,
    summary_lines: Vec<String>,
}

impl Default for NetStatus {
    fn default() -> Self {
        Self {
            checking: true,
            online: false,
            summary_lines: vec!["Sprawdzanie połączenia i kart sieciowych…".to_string()],
        }
    }
}

fn probe_network() -> NetStatus {
    let addrs = ["1.1.1.1:53", "8.8.8.8:53"];
    let mut online = false;
    for addr in addrs {
        if let Ok(sa) = addr.parse::<SocketAddr>() {
            if TcpStream::connect_timeout(&sa, Duration::from_millis(900)).is_ok() {
                online = true;
                break;
            }
        }
    }
    let mut lines = Vec::new();
    let fnet = Path::new(FERRIS_DIR).join("ferris-net.exe");
    if fnet.exists() {
        if let Ok(out) = Command::new(&fnet)
            .arg("info")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            for l in text.lines() {
                let t = l.trim();
                if !t.is_empty() && lines.len() < 8 {
                    lines.push(t.to_string());
                }
            }
        }
    }
    if lines.is_empty() {
        if let Ok(out) = Command::new("ipconfig")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            for l in text.lines() {
                let t = l.trim();
                if (t.contains("adapter")
                    || t.contains("IPv4")
                    || t.contains("Gateway")
                    || t.contains("Brama"))
                    && lines.len() < 8
                {
                    lines.push(t.to_string());
                }
            }
        }
    }
    if lines.is_empty() {
        lines.push("Brak aktywnych danych z ferris-net.exe / ipconfig.".to_string());
    }
    NetStatus {
        checking: false,
        online,
        summary_lines: lines,
    }
}

// ---------------------------------------------------------------------------
// Application State
// ---------------------------------------------------------------------------

struct AppState {
    hwnd: HWND,
    dpi: u32,
    page: NavPage,
    search: String,
    search_focused: bool,
    scroll_y: i32,
    max_scroll: i32,
    hover_idx: Option<usize>,
    hits: Vec<HitItem>,

    // Live data
    username: String,
    userprofile: String,
    pc_name: String,
    win_ver: String,
    ram_used: u64,
    ram_total: u64,
    ram_pct: u32,
    disk_used: u64,
    disk_total: u64,
    disk_pct: u32,
    cpu_name: String,
    uptime: String,
    display_info: String,
    wallpaper: String,
    dark_mode: bool,
    config: IniConfig,
    telemetry: TelemetryInfo,
    log_summary: String,
    autostart_ok: bool,
    autostart_detail: String,
    winlogon_hkcu: String,
    winlogon_hklm: String,
    bin_count: usize,
    rust_ver: String,
    net: Arc<Mutex<NetStatus>>,

    // Extended real inline settings
    accent_color: u32,
    volume_pct: i32,
    balance_lr: i32,
    volume_muted: bool,
    pre_mute_volume: i32,
    audio_outputs: Vec<(String, u16)>,
    audio_inputs: Vec<(String, u16)>,
    displays: Vec<DisplayMonitorInfo>,
    power_guid: String,
    power_name: String,
    run_entries: Vec<(String, String)>,
    mouse_speed: i32,
    animations_on: bool,
    timezone_label: String,
    timezone_id: String,
    locale_label: String,
    ferris_lang: String,
    file_assoc_registered: bool,
    win_privacy: WinPrivacyState,
    active_slider: Option<(SliderKind, RECT)>,
    scrollbar_track: Option<RECT>,
    scrollbar_thumb: Option<RECT>,
    scrollbar_drag: Option<(i32, i32)>,
    scrollbar_hover: bool,
    gdiplus_token: usize,
    wallpaper_bmp: HBITMAP,
    nav_icons: [HICON; 11],
    taskmgr_icon: HICON,
    ico_big: HICON,
    ico_sm: HICON,

    // Cached double-buffer backbuffer
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    buf_w: i32,
    buf_h: i32,

    // Status toast banner
    toast_msg: String,
    toast_ticks: u32,

    // Fonts
    font_title: HFONT,
    font_section: HFONT,
    font_body: HFONT,
    font_body_bold: HFONT,
    font_small: HFONT,
    font_mono: HFONT,
    font_icon: HFONT,
    font_icon_sm: HFONT,
    font_icon_lg: HFONT,
}

impl AppState {
    fn new(hwnd: HWND) -> Self {
        let username = env::var("USERNAME").unwrap_or_else(|_| "Użytkownik".to_string());
        let userprofile = env::var("USERPROFILE").unwrap_or_else(|_| r"C:\Users".to_string());
        let config = IniConfig::load_from(Path::new(CONFIG_INI));
        let telemetry = fs::read_to_string(TELEMETRY_ENV)
            .map(|c| parse_telemetry_env(&c))
            .unwrap_or_default();
        let (ram_used, ram_total, ram_pct) = get_memory_info();
        let (disk_used, disk_total, disk_pct) = get_disk_c_info();
        let cpu_name = get_cpu_short_name();
        let (autostart_ok, autostart_detail) = get_autostart_status();
        let (winlogon_hkcu, winlogon_hklm) = get_winlogon_shells();
        let accent_color = config
            .get_str("accent")
            .and_then(parse_hex_color)
            .unwrap_or(CLR_ACCENT);
        let vol = get_volume_pct();
        let (power_guid, power_name) = get_active_power_plan();

        let mut gdiplus_token: usize = 0;
        let startup = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: null_mut(),
            suppress_background_thread: 1,
            suppress_external_codecs: 0,
        };
        let _ = unsafe { GdiplusStartup(&mut gdiplus_token, &startup, null_mut()) };
        let wallpaper_bmp = if gdiplus_token != 0 {
            resolve_wallpaper_file()
                .map(|p| load_wallpaper_thumbnail(&p, WP_THUMB_W, WP_THUMB_H))
                .unwrap_or(null_mut())
        } else {
            null_mut()
        };

        let (nav_icons, taskmgr_icon) = load_nav_icons();
        let dpi = {
            let d = unsafe { GetDpiForWindow(hwnd) };
            if d >= 72 { d } else { 96 }
        };
        let mut s = Self {
            hwnd,
            dpi,
            page: NavPage::System,
            search: String::new(),
            search_focused: false,
            scroll_y: 0,
            max_scroll: 0,
            hover_idx: None,
            hits: Vec::new(),
            username,
            userprofile,
            pc_name: get_pc_name(),
            win_ver: get_windows_version(),
            ram_used,
            ram_total,
            ram_pct,
            disk_used,
            disk_total,
            disk_pct,
            cpu_name,
            uptime: format_uptime(unsafe { GetTickCount64() }),
            display_info: get_display_info(),
            wallpaper: get_wallpaper_path(),
            dark_mode: is_dark_mode_enabled(),
            config,
            telemetry,
            log_summary: get_log_summary(),
            autostart_ok,
            autostart_detail,
            winlogon_hkcu,
            winlogon_hklm,
            bin_count: count_deployed_binaries(),
            rust_ver: get_rust_version(),
            net: Arc::new(Mutex::new(NetStatus::default())),
            accent_color,
            volume_pct: vol,
            balance_lr: 0,
            volume_muted: vol == 0,
            pre_mute_volume: if vol > 0 { vol } else { 50 },
            audio_outputs: enum_audio_outputs(),
            audio_inputs: enum_audio_inputs(),
            displays: enum_displays(),
            power_guid,
            power_name,
            run_entries: enum_hkcu_run(),
            mouse_speed: get_mouse_speed(),
            animations_on: get_animations_enabled(),
            timezone_label: get_timezone_label(),
            timezone_id: get_timezone_id(),
            locale_label: get_locale_label(),
            ferris_lang: load_ferris_lang(Path::new(LANG_INI)),
            file_assoc_registered: is_ferris_file_assoc_registered(),
            win_privacy: read_win_privacy_state(),
            active_slider: None,
            scrollbar_track: None,
            scrollbar_thumb: None,
            scrollbar_drag: None,
            scrollbar_hover: false,
            gdiplus_token,
            wallpaper_bmp,
            nav_icons,
            taskmgr_icon,
            ico_big: null_mut(),
            ico_sm: null_mut(),
            mem_dc: null_mut(),
            mem_bmp: null_mut(),
            old_bmp: null_mut(),
            buf_w: 0,
            buf_h: 0,
            toast_msg: String::new(),
            toast_ticks: 0,
            font_title: null_mut(),
            font_section: null_mut(),
            font_body: null_mut(),
            font_body_bold: null_mut(),
            font_small: null_mut(),
            font_mono: null_mut(),
            font_icon: null_mut(),
            font_icon_sm: null_mut(),
            font_icon_lg: null_mut(),
        };
        s.rebuild_fonts();
        s.spawn_network_probe();
        s
    }

    fn sc(&self, px: i32) -> i32 {
        (px * self.dpi as i32 + 48) / 96
    }

    fn make_font(&self, pt_px: i32, weight: i32, face: &str) -> HFONT {
        let f = wide(face);
        unsafe {
            CreateFontW(
                -self.sc(pt_px),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                0,
                0,
                CLEARTYPE_QUALITY,
                0,
                f.as_ptr(),
            )
        }
    }

    fn free_icons(&mut self) {
        for ic in self.nav_icons.iter_mut() {
            if !ic.is_null() {
                unsafe { DestroyIcon(*ic) };
                *ic = null_mut();
            }
        }
        if !self.taskmgr_icon.is_null() {
            unsafe { DestroyIcon(self.taskmgr_icon) };
            self.taskmgr_icon = null_mut();
        }
        if !self.ico_big.is_null() {
            unsafe { DestroyIcon(self.ico_big) };
            self.ico_big = null_mut();
        }
        if !self.ico_sm.is_null() {
            unsafe { DestroyIcon(self.ico_sm) };
            self.ico_sm = null_mut();
        }
    }

    fn free_backbuffer(&mut self) {
        if !self.mem_dc.is_null() {
            unsafe {
                if !self.old_bmp.is_null() {
                    SelectObject(self.mem_dc, self.old_bmp);
                    self.old_bmp = null_mut();
                }
                if !self.mem_bmp.is_null() {
                    DeleteObject(self.mem_bmp.cast());
                    self.mem_bmp = null_mut();
                }
                DeleteDC(self.mem_dc);
            }
            self.mem_dc = null_mut();
        }
        self.buf_w = 0;
        self.buf_h = 0;
    }

    fn ensure_backbuffer(&mut self, screen_dc: HDC, w: i32, h: i32) {
        let w = w.max(1);
        let h = h.max(1);
        if !self.mem_dc.is_null() && !self.mem_bmp.is_null() && self.buf_w == w && self.buf_h == h {
            return;
        }
        self.free_backbuffer();
        unsafe {
            let mem_dc = CreateCompatibleDC(screen_dc);
            let bmp = CreateCompatibleBitmap(screen_dc, w, h);
            let old_bmp = SelectObject(mem_dc, bmp.cast());
            self.mem_dc = mem_dc;
            self.mem_bmp = bmp;
            self.old_bmp = old_bmp;
        }
        self.buf_w = w;
        self.buf_h = h;
    }

    fn free_wallpaper(&mut self) {
        if !self.wallpaper_bmp.is_null() {
            unsafe { DeleteObject(self.wallpaper_bmp.cast()) };
            self.wallpaper_bmp = null_mut();
        }
    }

    fn reload_wallpaper_preview(&mut self) {
        self.free_wallpaper();
        if self.gdiplus_token != 0 {
            if let Some(p) = resolve_wallpaper_file() {
                self.wallpaper_bmp = load_wallpaper_thumbnail(&p, WP_THUMB_W, WP_THUMB_H);
            }
        }
    }

    fn free_fonts(&mut self) {
        for f in [
            &mut self.font_title,
            &mut self.font_section,
            &mut self.font_body,
            &mut self.font_body_bold,
            &mut self.font_small,
            &mut self.font_mono,
            &mut self.font_icon,
            &mut self.font_icon_sm,
            &mut self.font_icon_lg,
        ] {
            if !f.is_null() {
                unsafe { DeleteObject((*f).cast()) };
                *f = null_mut();
            }
        }
    }

    fn rebuild_fonts(&mut self) {
        self.free_fonts();
        self.font_title = self.make_font(26, 600, "Segoe UI");
        self.font_section = self.make_font(15, 600, "Segoe UI");
        self.font_body = self.make_font(13, 400, "Segoe UI");
        self.font_body_bold = self.make_font(13, 600, "Segoe UI");
        self.font_small = self.make_font(12, 400, "Segoe UI");
        self.font_mono = self.make_font(12, 400, "Consolas");
        let icon_face = if Path::new(r"C:\Windows\Fonts\SegoeIcons.ttf").exists() {
            "Segoe Fluent Icons"
        } else {
            "Segoe MDL2 Assets"
        };
        self.font_icon = self.make_font(16, 400, icon_face);
        self.font_icon_sm = self.make_font(11, 400, icon_face);
        self.font_icon_lg = self.make_font(22, 400, icon_face);
    }

    fn refresh_live(&mut self) {
        let (used, total, pct) = get_memory_info();
        self.ram_used = used;
        self.ram_total = total;
        self.ram_pct = pct;
        let (du, dt, dp) = get_disk_c_info();
        self.disk_used = du;
        self.disk_total = dt;
        self.disk_pct = dp;
        self.uptime = format_uptime(unsafe { GetTickCount64() });
        self.display_info = get_display_info();
        if self.toast_ticks > 0 {
            self.toast_ticks -= 1;
            if self.toast_ticks == 0 {
                self.toast_msg.clear();
            }
        }
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast_msg = msg.into();
        self.toast_ticks = 2; // ~4 seconds on 2s timer
    }

    fn spawn_network_probe(&self) {
        {
            if let Ok(mut st) = self.net.lock() {
                st.checking = true;
                st.summary_lines = vec!["Sprawdzanie połączenia i kart sieciowych…".to_string()];
            }
        }
        let net_arc = Arc::clone(&self.net);
        let hwnd_val = self.hwnd as usize;
        thread::spawn(move || {
            let status = probe_network();
            if let Ok(mut st) = net_arc.lock() {
                *st = status;
            }
            unsafe {
                PostMessageW(hwnd_val as HWND, WM_APP_REFRESH, 0, 0);
            }
        });
    }

    fn execute(&mut self, action: Action) {
        match action {
            Action::SelectPage(p) => {
                self.page = p;
                self.scroll_y = 0;
                self.hover_idx = None;
                self.search_focused = false;
                if p == NavPage::Personalizacja {
                    self.wallpaper = get_wallpaper_path();
                    self.dark_mode = is_dark_mode_enabled();
                    self.config = IniConfig::load_from(Path::new(CONFIG_INI));
                } else if p == NavPage::FerrisShell {
                    self.config = IniConfig::load_from(Path::new(CONFIG_INI));
                } else if p == NavPage::Telemetria {
                    self.telemetry = fs::read_to_string(TELEMETRY_ENV)
                        .map(|c| parse_telemetry_env(&c))
                        .unwrap_or_default();
                    self.log_summary = get_log_summary();
                    self.win_privacy = read_win_privacy_state();
                } else if p == NavPage::OSystemie {
                    self.bin_count = count_deployed_binaries();
                } else if p == NavPage::Aplikacje {
                    let (ok, det) = get_autostart_status();
                    self.autostart_ok = ok;
                    self.autostart_detail = det;
                    let (hc, hl) = get_winlogon_shells();
                    self.winlogon_hkcu = hc;
                    self.winlogon_hklm = hl;
                    self.run_entries = enum_hkcu_run();
                    self.file_assoc_registered = is_ferris_file_assoc_registered();
                } else if p == NavPage::Dzwiek {
                    let v = get_volume_pct();
                    self.volume_pct = v;
                    self.volume_muted = v == 0;
                    self.audio_outputs = enum_audio_outputs();
                    self.audio_inputs = enum_audio_inputs();
                } else if p == NavPage::Ekran {
                    self.displays = enum_displays();
                } else if p == NavPage::Zasilanie {
                    let (pg, pn) = get_active_power_plan();
                    self.power_guid = pg;
                    self.power_name = pn;
                } else if p == NavPage::CzasDostepnosc {
                    self.mouse_speed = get_mouse_speed();
                    self.animations_on = get_animations_enabled();
                    self.timezone_label = get_timezone_label();
                    self.timezone_id = get_timezone_id();
                    self.locale_label = get_locale_label();
                    self.ferris_lang = load_ferris_lang(Path::new(LANG_INI));
                }
            }
            Action::FocusSearch => {
                self.search_focused = true;
            }
            Action::ClearSearch => {
                self.search.clear();
                self.search_focused = true;
            }
            Action::OpenUri(uri) => {
                shell_execute_open(&uri, "");
                self.set_toast(format!("Otwieranie: {}", uri));
            }
            Action::LaunchExe(exe, args) => {
                let target = if exe.contains('\\') || exe.contains(':') {
                    exe
                } else {
                    ferris_bin_path(&exe)
                };
                shell_execute_open(&target, &args);
                let label = Path::new(&target)
                    .file_name()
                    .and_then(|x| x.to_str())
                    .unwrap_or(&target);
                self.set_toast(format!("Uruchomiono: {}", label));
            }
            Action::ChangeWallpaper => {
                if let Some(selected) = pick_wallpaper_dialog(self.hwnd) {
                    let wp = wide(&selected);
                    unsafe {
                        SystemParametersInfoW(
                            SPI_SETDESKWALLPAPER,
                            0,
                            wp.as_ptr() as *mut c_void,
                            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
                        );
                    }
                    self.wallpaper = get_wallpaper_path();
                    self.reload_wallpaper_preview();
                    self.set_toast("Zaktualizowano tapetę pulpitu");
                }
            }
            Action::ApplyAccent(idx) => {
                if let Some((name, hex)) = ACCENT_SWATCHES.get(idx) {
                    if let Some(c) = parse_hex_color(hex) {
                        self.accent_color = c;
                    }
                    self.config.set_str("accent", hex);
                    if self.config.save_to(Path::new(CONFIG_INI)).is_ok() {
                        self.set_toast(format!("Kolor akcentu: {} ({})", name, hex));
                    }
                }
            }
            Action::SetVolumeSlider(rect) => {
                self.active_slider = Some((SliderKind::Volume, rect));
            }
            Action::SetVolumePreset(pct) => {
                let p = pct.clamp(0, 100);
                self.volume_pct = p;
                self.volume_muted = p == 0;
                if p > 0 {
                    self.pre_mute_volume = p;
                }
                set_volume_and_balance(p, self.balance_lr);
                self.set_toast(format!("Głośność: {}%", p));
            }
            Action::SetBalanceSlider(rect) => {
                self.active_slider = Some((SliderKind::Balance, rect));
            }
            Action::TestSound => {
                unsafe {
                    let _ = MessageBeep(0x40);
                }
                self.set_toast("Odtworzono dźwięk testowy");
            }
            Action::RefreshAudioDevices => {
                self.audio_outputs = enum_audio_outputs();
                self.audio_inputs = enum_audio_inputs();
                self.set_toast(format!(
                    "Audio: {} wyjść, {} wejść",
                    self.audio_outputs.len(),
                    self.audio_inputs.len()
                ));
            }
            Action::ToggleMute => {
                if self.volume_muted {
                    let restore = self.pre_mute_volume.max(10);
                    set_volume_and_balance(restore, self.balance_lr);
                    self.volume_pct = restore;
                    self.volume_muted = false;
                    self.set_toast(format!("Głośność przywrócona: {}%", restore));
                } else {
                    self.pre_mute_volume = self.volume_pct.max(10);
                    set_volume_and_balance(0, self.balance_lr);
                    self.volume_pct = 0;
                    self.volume_muted = true;
                    self.set_toast("Dźwięk wyciszony");
                }
            }
            Action::SetPowerPlan(guid, name) => {
                if set_power_plan(&guid) {
                    self.power_guid = guid;
                    self.power_name = name.clone();
                    self.set_toast(format!("Plan zasilania: {}", name));
                } else {
                    self.set_toast("Nie udało się zmienić planu zasilania");
                }
            }
            Action::RefreshDisplays => {
                self.displays = enum_displays();
                self.display_info = get_display_info();
                self.set_toast(format!("Wykryto monitorów: {}", self.displays.len()));
            }
            Action::RemoveRunEntry(name) => {
                if delete_hkcu_run(&name) {
                    self.run_entries = enum_hkcu_run();
                    self.set_toast(format!("Usunięto z autostartu: {}", name));
                } else {
                    self.set_toast("Nie udało się usunąć wpisu");
                }
            }
            Action::SetMouseSlider(rect) => {
                self.active_slider = Some((SliderKind::MouseSpeed, rect));
            }
            Action::ToggleAnimations => {
                let next = !self.animations_on;
                set_animations_enabled(next);
                self.animations_on = next;
                self.set_toast(if next {
                    "Włączono animacje interfejsu"
                } else {
                    "Wyłączono animacje interfejsu"
                });
            }
            Action::SetTimezone(label, tz_id) => {
                if set_windows_timezone(&tz_id) {
                    self.timezone_id = get_timezone_id();
                    self.timezone_label = get_timezone_label();
                    self.set_toast(format!("Strefa czasowa: {} ({})", label, tz_id));
                } else {
                    self.set_toast("Nie udało się zmienić strefy czasowej");
                }
            }
            Action::SetLocale(culture, lang_code) => {
                let loc_ok = set_windows_locale(&culture);
                let norm = normalize_ferris_lang(&lang_code).to_string();
                let ini_ok = save_ferris_lang(Path::new(LANG_INI), &norm).is_ok();
                if ini_ok {
                    self.ferris_lang = norm.clone();
                }
                self.locale_label = get_locale_label();
                if loc_ok {
                    self.set_toast(format!(
                        "Lokalizacja: {}  ·  lang.ini: {}",
                        culture,
                        norm.to_ascii_uppercase()
                    ));
                } else if ini_ok {
                    self.set_toast(format!(
                        "Zapisano lang.ini: {} (błąd Set-Culture)",
                        norm.to_ascii_uppercase()
                    ));
                } else {
                    self.set_toast("Nie udało się zmienić języka / lokalizacji");
                }
            }
            Action::SetFerrisLang(code) => {
                let norm = normalize_ferris_lang(&code).to_string();
                match save_ferris_lang(Path::new(LANG_INI), &norm) {
                    Ok(()) => {
                        self.ferris_lang = norm.clone();
                        self.set_toast(format!(
                            "Język FerrisShell: {} ({})",
                            norm.to_ascii_uppercase(),
                            lang_native_label(&norm)
                        ));
                    }
                    Err(e) => {
                        self.set_toast(format!("Błąd zapisu lang.ini: {}", e));
                    }
                }
            }
            Action::RegisterFerrisFileAssoc => {
                let ok = register_ferris_file_associations();
                self.file_assoc_registered = is_ferris_file_assoc_registered();
                if ok && self.file_assoc_registered {
                    self.set_toast("Zarejestrowano skojarzenia FerrisNote i FerrisView (HKCU)");
                } else {
                    self.set_toast("Nie udało się w pełni zarejestrować skojarzeń plików");
                }
            }
            Action::UnregisterFerrisFileAssoc => {
                unregister_ferris_file_associations();
                self.file_assoc_registered = is_ferris_file_assoc_registered();
                self.set_toast("Usunięto skojarzenia FerrisNote i FerrisView (HKCU)");
            }
            Action::ToggleWinPrivacy(kind) => {
                match kind.as_str() {
                    "advertising" => {
                        let next = if self.win_privacy.ad_id_enabled { 0 } else { 1 };
                        reg_write_dword(
                            HKEY_CURRENT_USER,
                            r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo",
                            "Enabled",
                            next,
                        );
                    }
                    "tailored" => {
                        let next = if self.win_privacy.tailored_enabled { 0 } else { 1 };
                        reg_write_dword(
                            HKEY_CURRENT_USER,
                            r"Software\Microsoft\Windows\CurrentVersion\Privacy",
                            "TailoredExperiencesWithDiagnosticDataEnabled",
                            next,
                        );
                    }
                    "feedback" => {
                        let next = if self.win_privacy.feedback_enabled { 0 } else { 1 };
                        reg_write_dword(
                            HKEY_CURRENT_USER,
                            r"Software\Microsoft\Siuf\Rules",
                            "NumberOfSIUFInPeriod",
                            next,
                        );
                    }
                    "tracking" => {
                        let next = if self.win_privacy.track_progs_enabled { 0 } else { 1 };
                        reg_write_dword(
                            HKEY_CURRENT_USER,
                            r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
                            "Start_TrackProgs",
                            next,
                        );
                        reg_write_dword(
                            HKEY_CURRENT_USER,
                            r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
                            "SystemPaneSuggestionsEnabled",
                            next,
                        );
                    }
                    _ => {}
                }
                self.win_privacy = read_win_privacy_state();
                self.set_toast("Zaktualizowano ustawienia prywatności Windows");
            }
            Action::RunTelemetryScript(apply) => {
                // Apply immediate HKCU updates inline so badges refresh instantly
                let val = if apply { 0 } else { 1 };
                reg_write_dword(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", val);
                reg_write_dword(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", val);
                reg_write_dword(HKEY_CURRENT_USER, r"Software\Microsoft\Siuf\Rules", "NumberOfSIUFInPeriod", val);
                reg_write_dword(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackProgs", val);
                reg_write_dword(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SystemPaneSuggestionsEnabled", val);
                self.win_privacy = read_win_privacy_state();
                if Path::new(TELEMETRY_SCRIPT).exists() {
                    let flag = if apply { "-Apply" } else { "-Restore" };
                    let args = format!("-ExecutionPolicy Bypass -File \"{}\" {}", TELEMETRY_SCRIPT, flag);
                    shell_execute_runas("powershell.exe", &args);
                    self.set_toast(if apply {
                        "Wyłączono HKCU; uruchomiono skrypt administratora (HKLM/usługi)"
                    } else {
                        "Przywrócono HKCU; uruchomiono skrypt przywracania"
                    });
                } else {
                    self.set_toast("Zaktualizowano ustawienia HKCU (brak disable-ms-telemetry.ps1)");
                }
            }
            Action::ToggleDarkMode => {
                let next = !self.dark_mode;
                set_dark_mode_enabled(next);
                self.dark_mode = next;
                self.set_toast(if next {
                    "Włączono tryb ciemny systemu"
                } else {
                    "Włączono tryb jasny systemu"
                });
            }
            Action::ApplyTheme(idx) => {
                if let Some(p) = THEME_PRESETS.get(idx) {
                    self.config.set_str("bg", p.bg);
                    self.config.set_str("accent", p.accent);
                    if self.config.save_to(Path::new(CONFIG_INI)).is_ok() {
                        self.set_toast(format!("Zapisano motyw: {} (Restartuj FerrisBar)", p.name));
                    } else {
                        self.set_toast("Błąd zapisu config.ini");
                    }
                }
            }
            Action::RefreshNet => {
                self.spawn_network_probe();
            }
            Action::ToggleConfigBool(key) => {
                if key == "enableweather" {
                    let next = !self.config.get_weather();
                    self.config.set_weather(next);
                } else {
                    let def = matches!(
                        key.as_str(),
                        "dockanimation" | "showdate" | "replacewinkey"
                    );
                    let next = !self.config.get_bool(&key, def);
                    self.config.set_bool(&key, next);
                }
                if self.config.save_to(Path::new(CONFIG_INI)).is_ok() {
                    self.set_toast(format!("Zapisano {} w config.ini", key));
                } else {
                    self.set_toast("Błąd zapisu config.ini");
                }
            }
            Action::AdjustBarHeight(delta) => {
                let next = (self.config.get_height() + delta).clamp(38, 64);
                self.config.set_height(next);
                if self.config.save_to(Path::new(CONFIG_INI)).is_ok() {
                    self.set_toast(format!("Wysokość paska: {} px", next));
                }
            }
            Action::RestartFerrisBar => {
                self.set_toast("Restartowanie FerrisBar…");
                thread::spawn(|| {
                    let _ = Command::new("taskkill")
                        .args(["/IM", "FerrisBar.exe", "/F"])
                        .creation_flags(CREATE_NO_WINDOW)
                        .status();
                    thread::sleep(Duration::from_millis(350));
                    let bar_exe = Path::new(FERRIS_DIR).join("FerrisBar.exe");
                    if bar_exe.exists() {
                        let _ = Command::new(bar_exe).spawn();
                    }
                });
            }
            Action::RestoreWindowsTaskbar => {
                let cls = wide("Shell_TrayWnd");
                let tb = unsafe { FindWindowW(cls.as_ptr(), null()) };
                if !tb.is_null() {
                    unsafe { ShowWindow(tb, SW_SHOW) };
                }
                let _ = Command::new("taskkill")
                    .args(["/IM", "FerrisBar.exe", "/F"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn();
                self.set_toast("Przywrócono pasek zadań Windows");
            }
            Action::OpenFile(path) => {
                if Path::new(&path).exists() {
                    shell_execute_open(&path, "");
                    self.set_toast(format!(
                        "Otwieranie: {}",
                        Path::new(&path)
                            .file_name()
                            .and_then(|x| x.to_str())
                            .unwrap_or(&path)
                    ));
                } else {
                    self.set_toast("Plik nie istnieje");
                }
            }
            Action::OpenLicense => {
                if Path::new(LICENSE_PATH).exists() {
                    let note = Path::new(FERRIS_DIR).join("ferris-note.exe");
                    let args = format!("\"{}\"", LICENSE_PATH);
                    if note.exists() {
                        shell_execute_open(&note.to_string_lossy(), &args);
                    } else {
                        shell_execute_open("notepad.exe", &args);
                    }
                    self.set_toast("Otwieranie: LICENSE (MPL-2.0)");
                } else {
                    self.set_toast("Plik LICENSE nie istnieje");
                }
            }
            Action::OpenFerrisFolder => {
                let ff = Path::new(FERRIS_DIR).join("ferris-files.exe");
                if ff.exists() {
                    shell_execute_open(&ff.to_string_lossy(), FERRIS_DIR);
                } else {
                    shell_execute_open("explorer.exe", FERRIS_DIR);
                }
            }
        }
        unsafe { InvalidateRect(self.hwnd, null(), 0) };
    }
}

// ---------------------------------------------------------------------------
// GDI Drawing Primitives
// ---------------------------------------------------------------------------

unsafe fn fill_rect_color(hdc: HDC, r: RECT, color: u32) {
    let br = CreateSolidBrush(color);
    FillRect(hdc, &r, br);
    DeleteObject(br.cast());
}

unsafe fn draw_round_rect(
    hdc: HDC,
    r: RECT,
    radius: i32,
    fill: u32,
    border: Option<u32>,
    border_w: i32,
) {
    let br = CreateSolidBrush(fill);
    let old_br = SelectObject(hdc, br.cast());
    let (pen, old_pen) = if let Some(bc) = border {
        let p = CreatePen(PS_SOLID, border_w.max(1), bc);
        (p, SelectObject(hdc, p.cast()))
    } else {
        let p = CreatePen(PS_NULL, 0, 0);
        (p, SelectObject(hdc, p.cast()))
    };
    RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
    SelectObject(hdc, old_br);
    SelectObject(hdc, old_pen);
    DeleteObject(br.cast());
    DeleteObject(pen.cast());
}

unsafe fn draw_circle(hdc: HDC, cx: i32, cy: i32, r: i32, fill: u32, border: Option<u32>) {
    let mut gfx: *mut c_void = null_mut();
    if GdipCreateFromHDC(hdc, &mut gfx) == 0 && !gfx.is_null() {
        let _ = GdipSetSmoothingMode(gfx, SMOOTHING_ANTI_ALIAS);
        let d = r * 2;
        let mut br: *mut c_void = null_mut();
        if GdipCreateSolidFill(colorref_to_argb(fill), &mut br) == 0 && !br.is_null() {
            let _ = GdipFillEllipseI(gfx, br, cx - r, cy - r, d, d);
            let _ = GdipDeleteBrush(br);
        }
        if let Some(bc) = border {
            let mut pen: *mut c_void = null_mut();
            if GdipCreatePen1(colorref_to_argb(bc), 1.2, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
                let _ = GdipDrawEllipseI(gfx, pen, cx - r, cy - r, d, d);
                let _ = GdipDeletePen(pen);
            }
        }
        let _ = GdipDeleteGraphics(gfx);
        return;
    }
    let br = CreateSolidBrush(fill);
    let old_br = SelectObject(hdc, br.cast());
    let pen = if let Some(bc) = border {
        CreatePen(PS_SOLID, 1, bc)
    } else {
        CreatePen(PS_NULL, 0, 0)
    };
    let old_pen = SelectObject(hdc, pen.cast());
    Ellipse(hdc, cx - r, cy - r, cx + r, cy + r);
    SelectObject(hdc, old_br);
    SelectObject(hdc, old_pen);
    DeleteObject(br.cast());
    DeleteObject(pen.cast());
}

unsafe fn draw_line(hdc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, color: u32) {
    let pen = CreatePen(PS_SOLID, 1, color);
    let old = SelectObject(hdc, pen.cast());
    MoveToEx(hdc, x1, y1, null_mut());
    LineTo(hdc, x2, y2);
    SelectObject(hdc, old);
    DeleteObject(pen.cast());
}

unsafe fn draw_text(hdc: HDC, text: &str, r: RECT, font: HFONT, color: u32, flags: UINT) {
    let old_font = SelectObject(hdc, font.cast());
    SetBkMode(hdc, TRANSPARENT);
    SetTextColor(hdc, color);
    let mut rc = r;
    let w = wide(text);
    DrawTextW(hdc, w.as_ptr(), (w.len() - 1) as i32, &mut rc, flags | DT_NOPREFIX);
    SelectObject(hdc, old_font);
}

unsafe fn draw_button(
    state: &mut AppState,
    hdc: HDC,
    rect: RECT,
    label: &str,
    action: Action,
    accent: bool,
    danger: bool,
) {
    let idx = state.hits.len();
    let hovered = state.hover_idx == Some(idx);
    let (bg, border, txt) = if accent {
        (
            if hovered { CLR_ACCENT_HOVER } else { CLR_ACCENT },
            Some(if hovered { CLR_ACCENT_HOVER } else { CLR_ACCENT }),
            rgb(255, 255, 255),
        )
    } else if danger {
        (
            if hovered {
                CLR_DANGER_HOVER
            } else {
                CLR_DANGER_BG
            },
            Some(CLR_DANGER),
            rgb(255, 210, 210),
        )
    } else {
        (
            if hovered { CLR_BTN_HOVER } else { CLR_BTN_BG },
            Some(if hovered {
                CLR_BORDER_STRONG
            } else {
                CLR_BORDER
            }),
            CLR_TEXT,
        )
    };
    let rad = state.sc(8);
    draw_round_rect(hdc, rect, rad, bg, border, 1);
    draw_text(
        hdc,
        label,
        rect,
        state.font_body_bold,
        txt,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    state.hits.push(HitItem {
        rect,
        action,
        is_text: false,
    });
}

unsafe fn draw_toggle(
    state: &mut AppState,
    hdc: HDC,
    x_right: i32,
    y_center: i32,
    on: bool,
    action: Action,
) {
    let w = state.sc(44);
    let h = state.sc(22);
    let rect = RECT::new(x_right - w, y_center - h / 2, x_right, y_center + h / 2);
    let idx = state.hits.len();
    let hovered = state.hover_idx == Some(idx);
    let (track, border, knob) = if on {
        (
            if hovered { CLR_ACCENT_HOVER } else { CLR_ACCENT },
            Some(CLR_ACCENT),
            rgb(255, 255, 255),
        )
    } else {
        (
            CLR_SWITCH_OFF,
            Some(if hovered {
                CLR_TEXT_MUTED
            } else {
                CLR_SWITCH_OFF_BORDER
            }),
            if hovered { CLR_TEXT } else { CLR_TEXT_MUTED },
        )
    };
    draw_round_rect(hdc, rect, h, track, border, 1);
    let kr = state.sc(6);
    let kx = if on {
        rect.right - h / 2
    } else {
        rect.left + h / 2
    };
    draw_circle(hdc, kx, y_center, kr, knob, None);
    state.hits.push(HitItem {
        rect,
        action,
        is_text: false,
    });
}

unsafe fn draw_card_kv(
    state: &AppState,
    hdc: HDC,
    x: i32,
    y: i32,
    w: i32,
    title: &str,
    value: &str,
    sub: Option<&str>,
) -> i32 {
    let h = if sub.is_some() {
        state.sc(72)
    } else {
        state.sc(58)
    };
    let r = RECT::new(x, y, x + w, y + h);
    draw_round_rect(hdc, r, state.sc(10), CLR_CARD, Some(CLR_BORDER), 1);
    let pad = state.sc(16);
    let title_r = RECT::new(x + pad, y + state.sc(10), x + w - pad, y + state.sc(30));
    draw_text(
        hdc,
        title,
        title_r,
        state.font_body_bold,
        CLR_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    let val_r = RECT::new(x + pad, y + state.sc(10), x + w - pad, y + state.sc(30));
    if sub.is_none() {
        let vr = RECT::new(x + pad, y + state.sc(28), x + w - pad, y + h - state.sc(8));
        draw_text(
            hdc,
            value,
            vr,
            state.font_small,
            CLR_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    } else {
        draw_text(
            hdc,
            value,
            val_r,
            state.font_body,
            CLR_ACCENT,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        if let Some(s) = sub {
            let sr = RECT::new(x + pad, y + state.sc(34), x + w - pad, y + h - state.sc(10));
            draw_text(
                hdc,
                s,
                sr,
                state.font_small,
                CLR_TEXT_MUTED,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
    }
    y + h + state.sc(10)
}

unsafe fn draw_toggle_card(
    state: &mut AppState,
    hdc: HDC,
    x: i32,
    y: i32,
    w: i32,
    title: &str,
    desc: &str,
    on: bool,
    action: Action,
) -> i32 {
    let h = state.sc(64);
    let r = RECT::new(x, y, x + w, y + h);
    draw_round_rect(hdc, r, state.sc(10), CLR_CARD, Some(CLR_BORDER), 1);
    let pad = state.sc(16);
    let text_right = x + w - state.sc(120);
    draw_text(
        hdc,
        title,
        RECT::new(x + pad, y + state.sc(11), text_right, y + state.sc(31)),
        state.font_body_bold,
        CLR_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    draw_text(
        hdc,
        desc,
        RECT::new(x + pad, y + state.sc(31), text_right, y + h - state.sc(10)),
        state.font_small,
        CLR_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    let state_lbl = if on { "Wł." } else { "Wył." };
    draw_text(
        hdc,
        state_lbl,
        RECT::new(
            x + w - state.sc(116),
            y,
            x + w - state.sc(68),
            y + h,
        ),
        state.font_small,
        if on { CLR_TEXT } else { CLR_TEXT_MUTED },
        DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
    );
    draw_toggle(state, hdc, x + w - pad, y + h / 2, on, action);
    y + h + state.sc(8)
}

unsafe fn draw_line_w(hdc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, color: u32, w: i32) {
    let pen = CreatePen(PS_SOLID, w.max(1), color);
    let old = SelectObject(hdc, pen.cast());
    MoveToEx(hdc, x1, y1, null_mut());
    LineTo(hdc, x2, y2);
    SelectObject(hdc, old);
    DeleteObject(pen.cast());
}

unsafe fn draw_outline_round_rect(hdc: HDC, r: RECT, radius: i32, color: u32, w: i32) {
    let br = GetStockObject(NULL_BRUSH);
    let old_br = SelectObject(hdc, br);
    let pen = CreatePen(PS_SOLID, w.max(1), color);
    let old_pen = SelectObject(hdc, pen.cast());
    RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
    SelectObject(hdc, old_br);
    SelectObject(hdc, old_pen);
    DeleteObject(pen.cast());
}

unsafe fn draw_outline_ellipse(hdc: HDC, l: i32, t: i32, r: i32, b: i32, color: u32, w: i32) {
    let br = GetStockObject(NULL_BRUSH);
    let old_br = SelectObject(hdc, br);
    let pen = CreatePen(PS_SOLID, w.max(1), color);
    let old_pen = SelectObject(hdc, pen.cast());
    Ellipse(hdc, l, t, r, b);
    SelectObject(hdc, old_br);
    SelectObject(hdc, old_pen);
    DeleteObject(pen.cast());
}

unsafe fn draw_chevron_right(hdc: HDC, cx: i32, cy: i32, s: i32, color: u32) {
    let d = (s / 2).max(3);
    let pen = CreatePen(PS_SOLID, 2, color);
    let old = SelectObject(hdc, pen.cast());
    MoveToEx(hdc, cx - d / 2, cy - d, null_mut());
    LineTo(hdc, cx + d / 2, cy);
    LineTo(hdc, cx - d / 2, cy + d);
    SelectObject(hdc, old);
    DeleteObject(pen.cast());
}

unsafe fn draw_search_icon(hdc: HDC, cx: i32, cy: i32, s: i32, color: u32) {
    let r = (s / 2 - 1).max(4);
    draw_outline_ellipse(hdc, cx - r - 1, cy - r - 1, cx + r - 1, cy + r - 1, color, 2);
    draw_line_w(hdc, cx + r - 2, cy + r - 2, cx + r + 3, cy + r + 3, color, 2);
}

unsafe fn draw_nav_icon(hdc: HDC, page: NavPage, cx: i32, cy: i32, s: i32, color: u32) {
    let h = (s / 2).max(6);
    match page {
        NavPage::System => {
            // Monitor + stand
            let scr = RECT::new(cx - h, cy - h + 1, cx + h, cy + h - 3);
            draw_outline_round_rect(hdc, scr, 3, color, 1);
            draw_line_w(hdc, cx, cy + h - 3, cx, cy + h, color, 1);
            draw_line_w(hdc, cx - h / 2, cy + h, cx + h / 2, cy + h, color, 2);
        }
        NavPage::Dzwiek => {
            // Speaker + sound waves
            draw_outline_round_rect(hdc, RECT::new(cx - h, cy - 3, cx - 2, cy + 3), 2, color, 1);
            draw_line_w(hdc, cx - 2, cy - 3, cx + 2, cy - h + 2, color, 1);
            draw_line_w(hdc, cx + 2, cy - h + 2, cx + 2, cy + h - 2, color, 1);
            draw_line_w(hdc, cx + 2, cy + h - 2, cx - 2, cy + 3, color, 1);
            draw_line_w(hdc, cx + 5, cy - 3, cx + 5, cy + 3, color, 1);
            draw_line_w(hdc, cx + h, cy - 5, cx + h, cy + 5, color, 1);
        }
        NavPage::Ekran => {
            // Dual-panel display
            let scr = RECT::new(cx - h, cy - h + 2, cx + h - 3, cy + h - 3);
            draw_outline_round_rect(hdc, scr, 2, color, 1);
            draw_line_w(hdc, cx + h - 1, cy - h + 4, cx + h, cy - h + 4, color, 1);
            draw_line_w(hdc, cx + h, cy - h + 4, cx + h, cy + h - 1, color, 1);
            draw_line_w(hdc, cx - h + 3, cy + h - 1, cx + h, cy + h - 1, color, 1);
        }
        NavPage::Zasilanie => {
            // Lightning bolt
            let pen = CreatePen(PS_SOLID, 2, color);
            let old = SelectObject(hdc, pen.cast());
            MoveToEx(hdc, cx + 1, cy - h + 1, null_mut());
            LineTo(hdc, cx - 4, cy + 1);
            LineTo(hdc, cx + 1, cy + 1);
            LineTo(hdc, cx - 2, cy + h - 1);
            SelectObject(hdc, old);
            DeleteObject(pen.cast());
        }
        NavPage::CzasDostepnosc => {
            // Clock circle + hands
            draw_outline_ellipse(hdc, cx - h, cy - h, cx + h, cy + h, color, 1);
            draw_line_w(hdc, cx, cy, cx, cy - h + 3, color, 1);
            draw_line_w(hdc, cx, cy, cx + h - 4, cy + 2, color, 1);
        }
        NavPage::Personalizacja => {
            // Palette with color dots
            draw_outline_ellipse(hdc, cx - h, cy - h + 1, cx + h, cy + h - 1, color, 1);
            draw_circle(hdc, cx - h / 2 + 1, cy - 2, 1, color, None);
            draw_circle(hdc, cx + 1, cy - h / 2 + 3, 1, color, None);
            draw_circle(hdc, cx + h / 2 - 1, cy - 1, 1, color, None);
            draw_circle(hdc, cx - 2, cy + 3, 2, CLR_SIDEBAR, Some(color));
        }
        NavPage::Siec => {
            // Globe with meridian & equator
            draw_outline_ellipse(hdc, cx - h, cy - h, cx + h, cy + h, color, 1);
            draw_outline_ellipse(hdc, cx - h / 2, cy - h, cx + h / 2, cy + h, color, 1);
            draw_line_w(hdc, cx - h + 1, cy, cx + h - 1, cy, color, 1);
        }
        NavPage::Aplikacje => {
            // 2x2 grid
            let g = 2;
            let b = (h - g).max(3);
            draw_outline_round_rect(hdc, RECT::new(cx - h, cy - h, cx - h + b, cy - h + b), 2, color, 1);
            draw_outline_round_rect(hdc, RECT::new(cx + g, cy - h, cx + g + b, cy - h + b), 2, color, 1);
            draw_outline_round_rect(hdc, RECT::new(cx - h, cy + g, cx - h + b, cy + g + b), 2, color, 1);
            draw_outline_round_rect(hdc, RECT::new(cx + g, cy + g, cx + g + b, cy + g + b), 2, color, 1);
        }
        NavPage::FerrisShell => {
            // Taskbar dock icon
            let bar = RECT::new(cx - h, cy - 1, cx + h, cy + h - 1);
            draw_outline_round_rect(hdc, bar, 4, color, 1);
            draw_circle(hdc, cx - h / 2, cy + (h - 2) / 2, 1, color, None);
            draw_circle(hdc, cx, cy + (h - 2) / 2, 1, color, None);
            draw_circle(hdc, cx + h / 2, cy + (h - 2) / 2, 1, color, None);
            draw_line_w(hdc, cx - h / 2, cy - h / 2, cx + h / 2, cy - h / 2, color, 1);
        }
        NavPage::Telemetria => {
            // Pulse wave inside subtle baseline
            let pen = CreatePen(PS_SOLID, 2, color);
            let old = SelectObject(hdc, pen.cast());
            MoveToEx(hdc, cx - h, cy, null_mut());
            LineTo(hdc, cx - h / 2 + 1, cy);
            LineTo(hdc, cx - 2, cy - h + 2);
            LineTo(hdc, cx + 2, cy + h - 2);
            LineTo(hdc, cx + h / 2, cy);
            LineTo(hdc, cx + h, cy);
            SelectObject(hdc, old);
            DeleteObject(pen.cast());
        }
        NavPage::OSystemie => {
            // Info circle
            draw_outline_ellipse(hdc, cx - h, cy - h, cx + h, cy + h, color, 1);
            draw_circle(hdc, cx, cy - h / 2 + 2, 1, color, None);
            draw_line_w(hdc, cx, cy - 1, cx, cy + h / 2 + 1, color, 2);
        }
    }
}

unsafe fn draw_fluent_glyph(hdc: HDC, glyph: &str, cx: i32, cy: i32, box_sz: i32, font: HFONT, color: u32) {
    let half = box_sz / 2;
    draw_text(
        hdc,
        glyph,
        RECT::new(cx - half, cy - half, cx + half, cy + half),
        font,
        color,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
}

unsafe fn draw_shortcut_card_badge(
    state: &mut AppState,
    hdc: HDC,
    rect: RECT,
    icon: HICON,
    glyph: &str,
    label: &str,
    sub_label: &str,
    badge: &str,
    action: Action,
) {
    let idx = state.hits.len();
    let hovered = state.hover_idx == Some(idx);
    draw_round_rect(
        hdc,
        rect,
        state.sc(8),
        if hovered { CLR_CARD_HOVER } else { CLR_CARD },
        Some(if hovered { CLR_BORDER_STRONG } else { CLR_BORDER }),
        1,
    );
    let cy = (rect.top + rect.bottom) / 2;
    draw_fluent_glyph(
        hdc,
        glyph,
        rect.left + state.sc(26),
        cy,
        state.sc(24),
        state.font_icon,
        if hovered { state.accent_color } else { rgb(0xC8, 0xCD, 0xD2) },
    );
    let _ = icon;
    let text_right = if badge.is_empty() {
        rect.right - state.sc(34)
    } else {
        rect.right - state.sc(138)
    };
    draw_text(
        hdc,
        label,
        RECT::new(rect.left + state.sc(52), rect.top + state.sc(10), text_right, rect.top + state.sc(31)),
        state.font_body_bold,
        CLR_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    draw_text(
        hdc,
        sub_label,
        RECT::new(rect.left + state.sc(52), rect.top + state.sc(30), text_right, rect.bottom - state.sc(8)),
        state.font_small,
        CLR_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    if !badge.is_empty() {
        draw_text(
            hdc,
            badge,
            RECT::new(rect.right - state.sc(136), rect.top, rect.right - state.sc(36), rect.bottom),
            state.font_small,
            CLR_TEXT_MUTED,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    }
    draw_fluent_glyph(
        hdc,
        "\u{E76C}",
        rect.right - state.sc(18),
        cy,
        state.sc(18),
        state.font_icon_sm,
        if hovered { CLR_TEXT } else { CLR_TEXT_DIM },
    );
    state.hits.push(HitItem {
        rect,
        action,
        is_text: false,
    });
}

unsafe fn draw_shortcut_card(
    state: &mut AppState,
    hdc: HDC,
    rect: RECT,
    page_icon: NavPage,
    label: &str,
    action: Action,
) {
    let idx = state.hits.len();
    let hovered = state.hover_idx == Some(idx);
    draw_round_rect(
        hdc,
        rect,
        state.sc(8),
        if hovered { CLR_CARD_HOVER } else { CLR_CARD },
        Some(if hovered { CLR_BORDER_STRONG } else { CLR_BORDER }),
        1,
    );
    let cy = (rect.top + rect.bottom) / 2;
    draw_fluent_glyph(
        hdc,
        page_icon.fluent_glyph(),
        rect.left + state.sc(24),
        cy,
        state.sc(22),
        state.font_icon,
        if hovered { state.accent_color } else { CLR_TEXT_MUTED },
    );
    draw_text(
        hdc,
        label,
        RECT::new(rect.left + state.sc(44), rect.top, rect.right - state.sc(32), rect.bottom),
        state.font_body_bold,
        CLR_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    draw_fluent_glyph(
        hdc,
        "\u{E76C}",
        rect.right - state.sc(18),
        cy,
        state.sc(18),
        state.font_icon_sm,
        if hovered { CLR_TEXT } else { CLR_TEXT_DIM },
    );
    state.hits.push(HitItem {
        rect,
        action,
        is_text: false,
    });
}

unsafe fn draw_slider_card(
    state: &mut AppState,
    hdc: HDC,
    x: i32,
    y: i32,
    w: i32,
    title: &str,
    value_label: &str,
    ratio: f64,
    make_action: fn(RECT) -> Action,
) -> i32 {
    let h = state.sc(84);
    let r = RECT::new(x, y, x + w, y + h);
    draw_round_rect(hdc, r, state.sc(10), CLR_CARD, Some(CLR_BORDER), 1);
    let pad = state.sc(16);
    draw_text(
        hdc,
        title,
        RECT::new(x + pad, y + state.sc(12), x + w - state.sc(120), y + state.sc(34)),
        state.font_body_bold,
        CLR_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text(
        hdc,
        value_label,
        RECT::new(x + pad, y + state.sc(12), x + w - pad, y + state.sc(34)),
        state.font_body_bold,
        state.accent_color,
        DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
    );
    let track_h = state.sc(6);
    let track_y = y + state.sc(52);
    let track_r = RECT::new(x + pad, track_y, x + w - pad, track_y + track_h);
    let hit_r = RECT::new(track_r.left - state.sc(6), track_y - state.sc(12), track_r.right + state.sc(6), track_y + track_h + state.sc(12));
    draw_round_rect(hdc, track_r, track_h, CLR_TRACK, Some(CLR_BORDER), 1);
    let cl = ratio.clamp(0.0, 1.0);
    let fill_w = (track_r.width() as f64 * cl) as i32;
    if fill_w > 2 {
        draw_round_rect(
            hdc,
            RECT::new(track_r.left, track_r.top, track_r.left + fill_w, track_r.bottom),
            track_h,
            state.accent_color,
            None,
            0,
        );
    }
    let kx = track_r.left + fill_w;
    let ky = track_y + track_h / 2;
    draw_circle(hdc, kx, ky, state.sc(9), CLR_TEXT, Some(state.accent_color));
    draw_circle(hdc, kx, ky, state.sc(4), state.accent_color, None);
    state.hits.push(HitItem {
        rect: hit_r,
        action: make_action(track_r),
        is_text: false,
    });
    y + h + state.sc(10)
}

unsafe fn render_dzwiek(state: &mut AppState, hdc: HDC, x: i32, mut y: i32, w: i32) -> i32 {
    let vol_lbl = if state.volume_muted {
        "Wyciszony".to_string()
    } else {
        format!("{}%", state.volume_pct)
    };
    y = draw_slider_card(
        state,
        hdc,
        x,
        y,
        w,
        "Głośność główna",
        &vol_lbl,
        state.volume_pct as f64 / 100.0,
        Action::SetVolumeSlider,
    );

    // Quick preset chips + Test sound button
    let gap = state.sc(8);
    let presets = [0, 25, 50, 75, 100];
    let test_w = state.sc(132);
    let chip_w = (w - test_w - gap * (presets.len() as i32)) / presets.len() as i32;
    let chip_h = state.sc(34);
    for (i, pct) in presets.into_iter().enumerate() {
        let cx = x + i as i32 * (chip_w + gap);
        let active = !state.volume_muted && state.volume_pct == pct || (pct == 0 && state.volume_muted);
        draw_button(
            state,
            hdc,
            RECT::new(cx, y, cx + chip_w, y + chip_h),
            &format!("{}%", pct),
            Action::SetVolumePreset(pct),
            active,
            false,
        );
    }
    draw_button(
        state,
        hdc,
        RECT::new(x + w - test_w, y, x + w, y + chip_h),
        "Testuj dźwięk",
        Action::TestSound,
        false,
        false,
    );
    y += chip_h + state.sc(12);

    // Stereo balance slider
    let bal_lbl = format_balance_label(state.balance_lr);
    y = draw_slider_card(
        state,
        hdc,
        x,
        y,
        w,
        "Balans kanałów (L / P)",
        &bal_lbl,
        (state.balance_lr + 100) as f64 / 200.0,
        Action::SetBalanceSlider,
    );

    let muted = state.volume_muted;
    y = draw_toggle_card(
        state,
        hdc,
        x,
        y,
        w,
        "Wycisz dźwięk",
        "Natychmiastowe wyciszenie wyjścia audio",
        muted,
        Action::ToggleMute,
    );

    // Output devices
    y = draw_section_label(state, hdc, x, y, w, "Urządzenia wyjściowe (Głośniki / Słuchawki)");
    let outs = state.audio_outputs.clone();
    if outs.is_empty() {
        y = draw_card_kv(state, hdc, x, y, w, "Brak wykrytych urządzeń wyjściowych", "Sprawdź sterowniki audio", None);
    } else {
        for (name, ch) in outs {
            y = draw_card_kv(state, hdc, x, y, w, &name, &format_channels(ch), None);
        }
    }

    // Input devices
    y = draw_section_label(state, hdc, x, y, w, "Urządzenia wejściowe (Mikrofony)");
    let ins = state.audio_inputs.clone();
    if ins.is_empty() {
        y = draw_card_kv(state, hdc, x, y, w, "Brak wykrytych mikrofonów", "Podłącz urządzenie wejściowe", None);
    } else {
        for (name, ch) in ins {
            y = draw_card_kv(state, hdc, x, y, w, &name, &format_channels(ch), None);
        }
    }

    // Advanced cards
    y = draw_section_label(state, hdc, x, y, w, "Zaawansowane");
    let bw = (w - gap * 2) / 3;
    let bh = state.sc(44);
    draw_button(
        state,
        hdc,
        RECT::new(x, y, x + bw, y + bh),
        "Mikser głośności",
        Action::LaunchExe("sndvol.exe".to_string(), String::new()),
        false,
        false,
    );
    draw_button(
        state,
        hdc,
        RECT::new(x + bw + gap, y, x + bw * 2 + gap, y + bh),
        "Panel dźwięku",
        Action::LaunchExe("mmsys.cpl".to_string(), String::new()),
        false,
        false,
    );
    draw_button(
        state,
        hdc,
        RECT::new(x + (bw + gap) * 2, y, x + w, y + bh),
        "Odśwież urządzenia",
        Action::RefreshAudioDevices,
        true,
        false,
    );
    y + bh + state.sc(16)
}

unsafe fn render_ekran(state: &mut AppState, hdc: HDC, x: i32, mut y: i32, w: i32) -> i32 {
    let list = state.displays.clone();
    if list.is_empty() {
        y = draw_card_kv(state, hdc, x, y, w, "Ekran główny", &state.display_info.clone(), None);
    } else {
        for m in list {
            let title = if m.primary {
                format!("{}  ·  Główny", m.device)
            } else {
                m.device.clone()
            };
            let val = if m.hz > 0 {
                format!("{} @ {} Hz", m.resolution, m.hz)
            } else {
                m.resolution.clone()
            };
            let sub = format!("{}  ·  Pozycja {}", m.friendly, m.pos);
            y = draw_card_kv(state, hdc, x, y, w, &title, &val, Some(&sub));
        }
    }
    let gap = state.sc(10);
    let bw = (w - gap * 2) / 3;
    let bh = state.sc(44);
    draw_button(
        state,
        hdc,
        RECT::new(x, y, x + bw, y + bh),
        "Odśwież ekrany",
        Action::RefreshDisplays,
        true,
        false,
    );
    draw_button(
        state,
        hdc,
        RECT::new(x + bw + gap, y, x + bw * 2 + gap, y + bh),
        "Ustawienia ekranu (desk.cpl)",
        Action::LaunchExe("desk.cpl".to_string(), String::new()),
        false,
        false,
    );
    draw_button(
        state,
        hdc,
        RECT::new(x + (bw + gap) * 2, y, x + w, y + bh),
        "Ekran Windows",
        Action::OpenUri("ms-settings:display".to_string()),
        false,
        false,
    );
    y + bh + state.sc(16)
}

unsafe fn render_zasilanie(state: &mut AppState, hdc: HDC, x: i32, mut y: i32, w: i32) -> i32 {
    y = draw_card_kv(
        state,
        hdc,
        x,
        y,
        w,
        "Aktywny plan zasilania",
        &state.power_name.clone(),
        None,
    );
    y = draw_section_label(state, hdc, x, y, w, "Wybierz plan zasilania");
    let cur_guid = state.power_guid.clone();
    for (name, guid, desc) in POWER_PLANS {
        let ch = state.sc(68);
        let r = RECT::new(x, y, x + w, y + ch);
        let active = cur_guid == *guid;
        let idx = state.hits.len();
        let hovered = state.hover_idx == Some(idx);
        draw_round_rect(
            hdc,
            r,
            state.sc(10),
            if hovered { CLR_CARD_HOVER } else { CLR_CARD },
            Some(if active {
                state.accent_color
            } else if hovered {
                CLR_BORDER_STRONG
            } else {
                CLR_BORDER
            }),
            if active { 2 } else { 1 },
        );
        let cx = x + state.sc(26);
        let cy = y + ch / 2;
        draw_outline_ellipse(
            hdc,
            cx - state.sc(9),
            cy - state.sc(9),
            cx + state.sc(9),
            cy + state.sc(9),
            if active { state.accent_color } else { CLR_TEXT_MUTED },
            2,
        );
        if active {
            draw_circle(hdc, cx, cy, state.sc(4), state.accent_color, None);
        }
        draw_text(
            hdc,
            name,
            RECT::new(x + state.sc(48), y + state.sc(12), x + w - state.sc(20), y + state.sc(34)),
            state.font_body_bold,
            CLR_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            hdc,
            desc,
            RECT::new(x + state.sc(48), y + state.sc(34), x + w - state.sc(20), y + ch - state.sc(12)),
            state.font_small,
            CLR_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        state.hits.push(HitItem {
            rect: r,
            action: Action::SetPowerPlan((*guid).to_string(), (*name).to_string()),
            is_text: false,
        });
        y += ch + state.sc(8);
    }
    y += state.sc(6);
    draw_shortcut_card(
        state,
        hdc,
        RECT::new(x, y, x + w, y + state.sc(48)),
        NavPage::Zasilanie,
        "Klasyczne opcje zasilania (powercfg.cpl)",
        Action::LaunchExe("powercfg.cpl".to_string(), String::new()),
    );
    y + state.sc(64)
}

unsafe fn render_czas_dostepnosc(state: &mut AppState, hdc: HDC, x: i32, mut y: i32, w: i32) -> i32 {
    // Editable Timezone card with preset pills + More button (timedate.cpl)
    {
        let ch = state.sc(104);
        let r = RECT::new(x, y, x + w, y + ch);
        draw_round_rect(hdc, r, state.sc(10), CLR_CARD, Some(CLR_BORDER), 1);
        let tz_lbl = state.timezone_label.clone();
        let tz_id = state.timezone_id.clone();
        draw_text(
            hdc,
            "Strefa czasowa",
            RECT::new(x + state.sc(16), y + state.sc(10), x + w - state.sc(118), y + state.sc(32)),
            state.font_body_bold,
            CLR_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            hdc,
            &tz_lbl,
            RECT::new(x + state.sc(16), y + state.sc(30), x + w - state.sc(118), y + state.sc(48)),
            state.font_small,
            CLR_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        draw_button(
            state,
            hdc,
            RECT::new(x + w - state.sc(106), y + state.sc(14), x + w - state.sc(16), y + state.sc(42)),
            "Więcej…",
            Action::LaunchExe("timedate.cpl".to_string(), String::new()),
            false,
            false,
        );

        let gap = state.sc(8);
        let count = TZ_PRESETS.len() as i32;
        let inner_w = w - state.sc(32);
        let pill_w = ((inner_w - gap * (count - 1)) / count).max(state.sc(48));
        let pill_h = state.sc(32);
        let pill_y = y + state.sc(58);
        let acc = state.accent_color;
        for (i, (label, id)) in TZ_PRESETS.iter().enumerate() {
            let px = x + state.sc(16) + i as i32 * (pill_w + gap);
            let pr = RECT::new(px, pill_y, px + pill_w, pill_y + pill_h);
            let active = !tz_id.is_empty() && tz_id.eq_ignore_ascii_case(id);
            let idx = state.hits.len();
            let hovered = state.hover_idx == Some(idx);
            let (bg, border, txt) = if active {
                (acc, Some(acc), rgb(255, 255, 255))
            } else if hovered {
                (CLR_BTN_HOVER, Some(CLR_BORDER_STRONG), CLR_TEXT)
            } else {
                (CLR_BTN_BG, Some(CLR_BORDER), CLR_TEXT)
            };
            draw_round_rect(hdc, pr, state.sc(16), bg, border, 1);
            draw_text(
                hdc,
                label,
                pr,
                if active { state.font_body_bold } else { state.font_body },
                txt,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            state.hits.push(HitItem {
                rect: pr,
                action: Action::SetTimezone((*label).to_string(), (*id).to_string()),
                is_text: false,
            });
        }
        y += ch + state.sc(10);
    }

    // Editable Locale card with preset pills + More button (intl.cpl)
    {
        let ch = state.sc(104);
        let r = RECT::new(x, y, x + w, y + ch);
        draw_round_rect(hdc, r, state.sc(10), CLR_CARD, Some(CLR_BORDER), 1);
        let loc_lbl = state.locale_label.clone();
        draw_text(
            hdc,
            "Język / lokalizacja",
            RECT::new(x + state.sc(16), y + state.sc(10), x + w - state.sc(118), y + state.sc(32)),
            state.font_body_bold,
            CLR_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            hdc,
            &format!("{}  ·  synchronizuje Set-Culture oraz lang.ini", loc_lbl),
            RECT::new(x + state.sc(16), y + state.sc(30), x + w - state.sc(118), y + state.sc(48)),
            state.font_small,
            CLR_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        draw_button(
            state,
            hdc,
            RECT::new(x + w - state.sc(106), y + state.sc(14), x + w - state.sc(16), y + state.sc(42)),
            "Więcej…",
            Action::LaunchExe("intl.cpl".to_string(), String::new()),
            false,
            false,
        );

        let gap = state.sc(8);
        let count = LOCALE_PRESETS.len() as i32;
        let inner_w = w - state.sc(32);
        let pill_w = ((inner_w - gap * (count - 1)) / count).max(state.sc(48));
        let pill_h = state.sc(32);
        let pill_y = y + state.sc(58);
        let acc = state.accent_color;
        for (i, (culture, lang_code)) in LOCALE_PRESETS.iter().enumerate() {
            let px = x + state.sc(16) + i as i32 * (pill_w + gap);
            let pr = RECT::new(px, pill_y, px + pill_w, pill_y + pill_h);
            let active = loc_lbl.eq_ignore_ascii_case(culture);
            let idx = state.hits.len();
            let hovered = state.hover_idx == Some(idx);
            let (bg, border, txt) = if active {
                (acc, Some(acc), rgb(255, 255, 255))
            } else if hovered {
                (CLR_BTN_HOVER, Some(CLR_BORDER_STRONG), CLR_TEXT)
            } else {
                (CLR_BTN_BG, Some(CLR_BORDER), CLR_TEXT)
            };
            draw_round_rect(hdc, pr, state.sc(16), bg, border, 1);
            draw_text(
                hdc,
                culture,
                pr,
                if active { state.font_body_bold } else { state.font_body },
                txt,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            state.hits.push(HitItem {
                rect: pr,
                action: Action::SetLocale((*culture).to_string(), (*lang_code).to_string()),
                is_text: false,
            });
        }
        y += ch + state.sc(10);
    }

    // FerrisShell Language selector card (reads/writes lang.ini)
    {
        let ch = state.sc(102);
        let r = RECT::new(x, y, x + w, y + ch);
        draw_round_rect(hdc, r, state.sc(10), CLR_CARD, Some(CLR_BORDER), 1);
        let cur_lang = state.ferris_lang.clone();
        let subtitle = format!(
            "Zapisywane w lang.ini  ·  Aktywny: {} ({})",
            cur_lang.to_ascii_uppercase(),
            lang_native_label(&cur_lang)
        );
        draw_text(
            hdc,
            "Język FerrisShell",
            RECT::new(x + state.sc(16), y + state.sc(10), x + w - state.sc(16), y + state.sc(32)),
            state.font_body_bold,
            CLR_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            hdc,
            &subtitle,
            RECT::new(x + state.sc(16), y + state.sc(30), x + w - state.sc(16), y + state.sc(48)),
            state.font_small,
            CLR_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let gap = state.sc(8);
        let count = FERRIS_LANGS.len() as i32;
        let inner_w = w - state.sc(32);
        let pill_w = ((inner_w - gap * (count - 1)) / count).max(state.sc(44));
        let pill_h = state.sc(32);
        let pill_y = y + state.sc(56);
        let acc = state.accent_color;
        for (i, (code, badge, _native)) in FERRIS_LANGS.iter().enumerate() {
            let px = x + state.sc(16) + i as i32 * (pill_w + gap);
            let pr = RECT::new(px, pill_y, px + pill_w, pill_y + pill_h);
            let active = cur_lang.eq_ignore_ascii_case(code);
            let idx = state.hits.len();
            let hovered = state.hover_idx == Some(idx);
            let (bg, border, txt) = if active {
                (acc, Some(acc), rgb(255, 255, 255))
            } else if hovered {
                (CLR_BTN_HOVER, Some(CLR_BORDER_STRONG), CLR_TEXT)
            } else {
                (CLR_BTN_BG, Some(CLR_BORDER), CLR_TEXT)
            };
            draw_round_rect(hdc, pr, state.sc(16), bg, border, 1);
            draw_text(
                hdc,
                badge,
                pr,
                if active { state.font_body_bold } else { state.font_body },
                txt,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            state.hits.push(HitItem {
                rect: pr,
                action: Action::SetFerrisLang((*code).to_string()),
                is_text: false,
            });
        }
        y += ch + state.sc(10);
    }

    y = draw_section_label(state, hdc, x, y, w, "Mysz i dostępność");
    y = draw_slider_card(
        state,
        hdc,
        x,
        y,
        w,
        "Szybkość wskaźnika myszy",
        &format!("{} / 20", state.mouse_speed),
        (state.mouse_speed - 1) as f64 / 19.0,
        Action::SetMouseSlider,
    );
    let anim = state.animations_on;
    y = draw_toggle_card(
        state,
        hdc,
        x,
        y,
        w,
        "Animacje interfejsu",
        "Płynne przejścia i animacje okien w systemie Windows",
        anim,
        Action::ToggleAnimations,
    );
    y + state.sc(12)
}

unsafe fn draw_section_label(state: &AppState, hdc: HDC, x: i32, y: i32, w: i32, text: &str) -> i32 {
    draw_text(
        hdc,
        text,
        RECT::new(x, y + state.sc(6), x + w, y + state.sc(28)),
        state.font_section,
        CLR_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    y + state.sc(34)
}

// ---------------------------------------------------------------------------
// Page Renderers
// ---------------------------------------------------------------------------

unsafe fn render_system(state: &mut AppState, hdc: HDC, x: i32, mut y: i32, w: i32) -> i32 {
    let acc = state.accent_color;
    // Hero banner card with miniature wallpaper preview monitor
    let hero_h = state.sc(118);
    let hero = RECT::new(x, y, x + w, y + hero_h);
    draw_round_rect(hdc, hero, state.sc(10), CLR_CARD, Some(CLR_BORDER), 1);

    // Stylized Win11 miniature monitor frame with layered accent wallpaper
    let mx = x + state.sc(20);
    let my = y + state.sc(20);
    let mw = state.sc(106);
    let mh = state.sc(68);
    draw_round_rect(hdc, RECT::new(mx, my, mx + mw, my + mh), state.sc(8), rgb(0x11, 0x11, 0x11), Some(rgb(0x4A, 0x4A, 0x4A)), 1);
    let scr = RECT::new(mx + state.sc(4), my + state.sc(4), mx + mw - state.sc(4), my + mh - state.sc(4));
    draw_round_rect(hdc, scr, state.sc(5), rgb(0x1A, 0x20, 0x2C), None, 0);
    if !state.wallpaper_bmp.is_null() {
        let rgn = CreateRoundRectRgn(scr.left, scr.top, scr.right + 1, scr.bottom + 1, state.sc(5), state.sc(5));
        SelectClipRgn(hdc, rgn);
        let wp_dc = CreateCompatibleDC(hdc);
        if !wp_dc.is_null() {
            let old_wp = SelectObject(wp_dc, state.wallpaper_bmp.cast());
            let old_mode = SetStretchBltMode(hdc, HALFTONE);
            StretchBlt(
                hdc,
                scr.left,
                scr.top,
                scr.width(),
                scr.height(),
                wp_dc,
                0,
                0,
                WP_THUMB_W,
                WP_THUMB_H,
                SRCCOPY,
            );
            SetStretchBltMode(hdc, old_mode);
            SelectObject(wp_dc, old_wp);
            DeleteDC(wp_dc);
        }
        SelectClipRgn(hdc, null_mut());
        DeleteObject(rgn);
    } else {
        // Fallback layered bloom ribbons inside screen
        draw_circle(hdc, scr.left + state.sc(34), scr.top + state.sc(36), state.sc(24), CLR_ACCENT_DIM, None);
        draw_circle(hdc, scr.left + state.sc(60), scr.top + state.sc(28), state.sc(19), acc, None);
        draw_circle(hdc, scr.left + state.sc(48), scr.top + state.sc(34), state.sc(12), rgb(0xFF, 0x8F, 0x5E), None);
    }
    // Mini taskbar strip at bottom of preview
    draw_round_rect(
        hdc,
        RECT::new(scr.left + state.sc(22), scr.bottom - state.sc(9), scr.right - state.sc(22), scr.bottom - state.sc(3)),
        state.sc(4),
        rgb(0x28, 0x28, 0x28),
        None,
        0,
    );
    // Monitor stand
    draw_line_w(hdc, mx + mw / 2, my + mh, mx + mw / 2, my + mh + state.sc(8), rgb(0x5A, 0x5A, 0x5A), 3);
    draw_line_w(hdc, mx + mw / 2 - state.sc(18), my + mh + state.sc(8), mx + mw / 2 + state.sc(18), my + mh + state.sc(8), rgb(0x5A, 0x5A, 0x5A), 2);

    // PC name + OS + hardware chips
    let tx = mx + mw + state.sc(22);
    let tr = x + w - state.sc(168);
    draw_text(
        hdc,
        &state.pc_name.clone(),
        RECT::new(tx, y + state.sc(18), tr, y + state.sc(48)),
        state.font_section,
        CLR_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    draw_text(
        hdc,
        &state.win_ver.clone(),
        RECT::new(tx, y + state.sc(44), tr, y + state.sc(66)),
        state.font_small,
        CLR_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    // Compact spec chips row
    let chips = [
        state.cpu_name.clone(),
        format!("{} RAM", format_bytes_gb(state.ram_total)),
        format!("Uptime: {}", state.uptime),
    ];
    let mut cx = tx;
    let cy_chip = y + state.sc(74);
    let chip_h = state.sc(24);
    for chip in chips {
        let approx_w = (chip.chars().count() as i32 * state.sc(6) + state.sc(18)).min(tr - cx);
        if approx_w < state.sc(46) {
            break;
        }
        let cr = RECT::new(cx, cy_chip, cx + approx_w, cy_chip + chip_h);
        draw_round_rect(hdc, cr, state.sc(6), rgb(0x32, 0x32, 0x32), Some(rgb(0x3F, 0x3F, 0x3F)), 1);
        draw_text(
            hdc,
            &chip,
            RECT::new(cr.left + state.sc(6), cr.top, cr.right - state.sc(6), cr.bottom),
            state.font_small,
            CLR_TEXT_MUTED,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        cx += approx_w + state.sc(6);
    }

    // Right-side quick action pills inside hero card
    let pill_w = state.sc(132);
    let pill_h = state.sc(30);
    let px = x + w - state.sc(20) - pill_w;
    draw_button(state, hdc, RECT::new(px, y + state.sc(24), px + pill_w, y + state.sc(24) + pill_h), "Ekran", Action::SelectPage(NavPage::Ekran), false, false);
    draw_button(state, hdc, RECT::new(px, y + state.sc(62), px + pill_w, y + state.sc(62) + pill_h), "Dźwięk", Action::SelectPage(NavPage::Dzwiek), false, false);
    y += hero_h + state.sc(14);

    // 2-column live telemetry cards: Pamięć RAM + Dysk C:
    let gap = state.sc(10);
    let half_w = (w - gap) / 2;
    let met_h = state.sc(84);

    // RAM card
    let ram_r = RECT::new(x, y, x + half_w, y + met_h);
    draw_round_rect(hdc, ram_r, state.sc(8), CLR_CARD, Some(CLR_BORDER), 1);
    let pad = state.sc(16);
    draw_text(
        hdc,
        "Pamięć RAM",
        RECT::new(ram_r.left + pad, ram_r.top + state.sc(12), ram_r.right - state.sc(70), ram_r.top + state.sc(32)),
        state.font_body_bold,
        CLR_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text(
        hdc,
        &format!("{}%", state.ram_pct),
        RECT::new(ram_r.right - state.sc(68), ram_r.top + state.sc(12), ram_r.right - pad, ram_r.top + state.sc(32)),
        state.font_body_bold,
        if state.ram_pct > 85 { CLR_DANGER } else { acc },
        DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
    );
    let bar_h = state.sc(6);
    let rbar = RECT::new(ram_r.left + pad, ram_r.top + state.sc(42), ram_r.right - pad, ram_r.top + state.sc(42) + bar_h);
    draw_round_rect(hdc, rbar, bar_h, CLR_TRACK, None, 0);
    let rfill = ((rbar.width() as u64) * (state.ram_pct.min(100) as u64) / 100) as i32;
    if rfill > 3 {
        let col = if state.ram_pct > 85 { CLR_DANGER } else if state.ram_pct > 70 { CLR_WARN } else { acc };
        draw_round_rect(hdc, RECT::new(rbar.left, rbar.top, rbar.left + rfill, rbar.bottom), bar_h, col, None, 0);
    }
    let ram_free = state.ram_total.saturating_sub(state.ram_used);
    draw_text(
        hdc,
        &format!("{} / {}  ·  Wolne: {}", format_bytes_gb(state.ram_used), format_bytes_gb(state.ram_total), format_bytes_gb(ram_free)),
        RECT::new(ram_r.left + pad, ram_r.top + state.sc(54), ram_r.right - pad, ram_r.bottom - state.sc(8)),
        state.font_small,
        CLR_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    // Disk C: card
    let disk_r = RECT::new(x + half_w + gap, y, x + w, y + met_h);
    draw_round_rect(hdc, disk_r, state.sc(8), CLR_CARD, Some(CLR_BORDER), 1);
    draw_text(
        hdc,
        "Dysk C:",
        RECT::new(disk_r.left + pad, disk_r.top + state.sc(12), disk_r.right - state.sc(70), disk_r.top + state.sc(32)),
        state.font_body_bold,
        CLR_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text(
        hdc,
        &format!("{}%", state.disk_pct),
        RECT::new(disk_r.right - state.sc(68), disk_r.top + state.sc(12), disk_r.right - pad, disk_r.top + state.sc(32)),
        state.font_body_bold,
        if state.disk_pct > 90 { CLR_DANGER } else { acc },
        DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
    );
    let dbar = RECT::new(disk_r.left + pad, disk_r.top + state.sc(42), disk_r.right - pad, disk_r.top + state.sc(42) + bar_h);
    draw_round_rect(hdc, dbar, bar_h, CLR_TRACK, None, 0);
    let dfill = ((dbar.width() as u64) * (state.disk_pct.min(100) as u64) / 100) as i32;
    if dfill > 3 {
        let col = if state.disk_pct > 90 { CLR_DANGER } else { acc };
        draw_round_rect(hdc, RECT::new(dbar.left, dbar.top, dbar.left + dfill, dbar.bottom), bar_h, col, None, 0);
    }
    let disk_free = state.disk_total.saturating_sub(state.disk_used);
    draw_text(
        hdc,
        &format!("{} / {}  ·  Wolne: {}", format_bytes_gb(state.disk_used), format_bytes_gb(state.disk_total), format_bytes_gb(disk_free)),
        RECT::new(disk_r.left + pad, disk_r.top + state.sc(54), disk_r.right - pad, disk_r.bottom - state.sc(8)),
        state.font_small,
        CLR_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    y += met_h + state.sc(14);

    // Rich Windows 11-style stacked list cards with live right-side badges
    let vol_badge = if state.volume_muted {
        "Wyciszony".to_string()
    } else {
        format!("Głośność: {}%", state.volume_pct)
    };
    let mon_count = state.displays.len();
    let disp_badge = if mon_count == 1 {
        "1 monitor".to_string()
    } else if (2..=4).contains(&mon_count) {
        format!("{} monitory", mon_count)
    } else {
        format!("{} monitorów", mon_count)
    };
    let row_h = state.sc(60);
    let rows: [(HICON, &str, &str, &str, String, Action); 4] = [
        (state.nav_icons[NavPage::Ekran as usize], "\u{E7F4}", "Ekran", "Monitory, rozdzielczość, częstotliwość odświeżania", disp_badge, Action::SelectPage(NavPage::Ekran)),
        (state.nav_icons[NavPage::Dzwiek as usize], "\u{E767}", "Dźwięk", "Poziom głośności, wyciszenie, urządzenia audio", vol_badge, Action::SelectPage(NavPage::Dzwiek)),
        (state.nav_icons[NavPage::Zasilanie as usize], "\u{E945}", "Zasilanie", "Plan zasilania i wydajność procesora", state.power_name.clone(), Action::SelectPage(NavPage::Zasilanie)),
        (state.taskmgr_icon, "\u{E9D2}", "Menedżer zadań", "Procesy, wydajność CPU, RAM i uruchamianie", "Otwórz".to_string(), Action::LaunchExe("ferris-taskmgr.exe".to_string(), String::new())),
    ];
    for (icon, glyph, title, sub, badge, act) in rows {
        draw_shortcut_card_badge(state, hdc, RECT::new(x, y, x + w, y + row_h), icon, glyph, title, sub, &badge, act);
        y += row_h + state.sc(6);
    }
    y + state.sc(10)
}

unsafe fn render_personalizacja(state: &mut AppState, hdc: HDC, x: i32, mut y: i32, w: i32) -> i32 {
    // Wallpaper card
    let wp_h = state.sc(76);
    let wp_r = RECT::new(x, y, x + w, y + wp_h);
    draw_round_rect(hdc, wp_r, state.sc(10), CLR_CARD, Some(CLR_BORDER), 1);
    let pad = state.sc(16);
    let btn_w = state.sc(148);
    let btn_h = state.sc(34);
    draw_text(
        hdc,
        "Tapeta pulpitu",
        RECT::new(x + pad, y + state.sc(12), x + w - btn_w - pad * 2, y + state.sc(34)),
        state.font_body_bold,
        CLR_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    let short_wp = shorten_path(&state.wallpaper, 58);
    draw_text(
        hdc,
        &short_wp,
        RECT::new(x + pad, y + state.sc(36), x + w - btn_w - pad * 2, y + wp_h - state.sc(12)),
        state.font_small,
        CLR_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    draw_button(
        state,
        hdc,
        RECT::new(
            x + w - pad - btn_w,
            y + (wp_h - btn_h) / 2,
            x + w - pad,
            y + (wp_h + btn_h) / 2,
        ),
        "Zmień tapetę…",
        Action::ChangeWallpaper,
        true,
        false,
    );
    y += wp_h + state.sc(10);

    // Dark mode toggle
    let dm = state.dark_mode;
    y = draw_toggle_card(
        state,
        hdc,
        x,
        y,
        w,
        "Tryb ciemny aplikacji",
        "Zmienia wygląd aplikacji i powłoki Windows",
        dm,
        Action::ToggleDarkMode,
    );

    // Accent color swatches
    y = draw_section_label(state, hdc, x, y, w, "Kolor akcentu");
    let sw_gap = state.sc(10);
    let sw_w = (w - sw_gap * (ACCENT_SWATCHES.len() as i32 - 1)) / ACCENT_SWATCHES.len() as i32;
    let sw_h = state.sc(52);
    for (i, (name, hex)) in ACCENT_SWATCHES.iter().enumerate() {
        let sx = x + i as i32 * (sw_w + sw_gap);
        let r = RECT::new(sx, y, sx + sw_w, y + sw_h);
        let col = parse_hex_color(hex).unwrap_or(CLR_ACCENT);
        let active = state.accent_color == col;
        let idx = state.hits.len();
        let hovered = state.hover_idx == Some(idx);
        draw_round_rect(
            hdc,
            r,
            state.sc(10),
            if hovered { CLR_CARD_HOVER } else { CLR_CARD },
            Some(if active { col } else if hovered { CLR_BORDER_STRONG } else { CLR_BORDER }),
            if active { 2 } else { 1 },
        );
        draw_circle(hdc, sx + state.sc(22), y + sw_h / 2, state.sc(9), col, Some(CLR_BG));
        draw_text(
            hdc,
            name,
            RECT::new(sx + state.sc(38), y, sx + sw_w - state.sc(8), y + sw_h),
            state.font_body_bold,
            CLR_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        state.hits.push(HitItem {
            rect: r,
            action: Action::ApplyAccent(i),
            is_text: false,
        });
    }
    y += sw_h + state.sc(12);

    // Theme presets
    y = draw_section_label(state, hdc, x, y, w, "Motywy FerrisBar");
    let cur_bg = state
        .config
        .get_str("bg")
        .unwrap_or("#122222")
        .to_ascii_lowercase();
    let cur_acc = state
        .config
        .get_str("accent")
        .unwrap_or("#E05A2B")
        .to_ascii_lowercase();

    let gap = state.sc(10);
    let cols: usize = 2;
    let cw = (w - gap) / cols as i32;
    let ch = state.sc(74);
    for (i, preset) in THEME_PRESETS.iter().enumerate() {
        let col = (i % cols) as i32;
        let row = (i / cols) as i32;
        let cx = x + col * (cw + gap);
        let cy = y + row * (ch + gap);
        let r = RECT::new(cx, cy, cx + cw, cy + ch);
        let active = cur_bg == preset.bg.to_ascii_lowercase()
            && cur_acc == preset.accent.to_ascii_lowercase();
        let idx = state.hits.len();
        let hovered = state.hover_idx == Some(idx);
        draw_round_rect(
            hdc,
            r,
            state.sc(10),
            if hovered { CLR_CARD_HOVER } else { CLR_CARD },
            Some(if active {
                CLR_ACCENT
            } else if hovered {
                CLR_BORDER_STRONG
            } else {
                CLR_BORDER
            }),
            if active { 2 } else { 1 },
        );
        // Swatches
        let sw1 = parse_hex_color(preset.bg).unwrap_or(CLR_BG);
        let sw2 = parse_hex_color(preset.accent).unwrap_or(CLR_ACCENT);
        draw_round_rect(
            hdc,
            RECT::new(cx + state.sc(14), cy + state.sc(18), cx + state.sc(48), cy + state.sc(56)),
            state.sc(6),
            sw1,
            Some(CLR_BORDER_STRONG),
            1,
        );
        draw_circle(hdc, cx + state.sc(48), cy + state.sc(46), state.sc(9), sw2, Some(CLR_CARD));

        draw_text(
            hdc,
            preset.name,
            RECT::new(cx + state.sc(66), cy + state.sc(16), cx + cw - state.sc(12), cy + state.sc(38)),
            state.font_body_bold,
            CLR_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        let sub = if active {
            format!("Aktywny  ·  {} / {}", preset.bg, preset.accent)
        } else {
            format!("{} / {}", preset.bg, preset.accent)
        };
        draw_text(
            hdc,
            &sub,
            RECT::new(cx + state.sc(66), cy + state.sc(38), cx + cw - state.sc(28), cy + state.sc(58)),
            state.font_small,
            if active { CLR_ACCENT } else { CLR_TEXT_MUTED },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        draw_chevron_right(
            hdc,
            cx + cw - state.sc(16),
            cy + ch / 2,
            state.sc(8),
            if active { CLR_ACCENT } else if hovered { CLR_TEXT } else { CLR_TEXT_DIM },
        );
        state.hits.push(HitItem {
            rect: r,
            action: Action::ApplyTheme(i),
            is_text: false,
        });
    }
    let rows = (THEME_PRESETS.len() + cols - 1) / cols;
    y + rows as i32 * (ch + gap) + state.sc(10)
}

unsafe fn render_siec(state: &mut AppState, hdc: HDC, x: i32, mut y: i32, w: i32) -> i32 {
    let snap = state.net.lock().map(|g| g.clone()).unwrap_or_default();
    let status_h = state.sc(76);
    let r = RECT::new(x, y, x + w, y + status_h);
    draw_round_rect(hdc, r, state.sc(10), CLR_CARD, Some(CLR_BORDER), 1);
    let dot_col = if snap.checking {
        CLR_WARN
    } else if snap.online {
        CLR_SUCCESS
    } else {
        CLR_DANGER
    };
    draw_circle(hdc, x + state.sc(28), y + status_h / 2, state.sc(8), dot_col, None);
    let title = if snap.checking {
        "Sprawdzanie połączenia…"
    } else if snap.online {
        "Połączono z internetem"
    } else {
        "Brak połączenia z internetem"
    };
    let sub = if snap.online {
        "Aktywne połączenie sieciowe"
    } else if snap.checking {
        "Trwa odpytywanie aktywnych adapterów i DNS"
    } else {
        "Sprawdź Wi-Fi, kabel Ethernet lub ustawienia proxy"
    };
    draw_text(
        hdc,
        title,
        RECT::new(x + state.sc(50), y + state.sc(14), x + w - state.sc(150), y + state.sc(38)),
        state.font_section,
        CLR_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text(
        hdc,
        sub,
        RECT::new(x + state.sc(50), y + state.sc(40), x + w - state.sc(150), y + state.sc(62)),
        state.font_small,
        CLR_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    draw_button(
        state,
        hdc,
        RECT::new(
            x + w - state.sc(132),
            y + state.sc(20),
            x + w - state.sc(16),
            y + status_h - state.sc(20),
        ),
        "Odśwież",
        Action::RefreshNet,
        false,
        false,
    );
    y += status_h + state.sc(12);

    // Adapter summary card
    let line_h = state.sc(22);
    let card_h = state.sc(46) + snap.summary_lines.len().max(1) as i32 * line_h + state.sc(12);
    let cr = RECT::new(x, y, x + w, y + card_h);
    draw_round_rect(hdc, cr, state.sc(10), CLR_CARD, Some(CLR_BORDER), 1);
    draw_text(
        hdc,
        "Podsumowanie kart sieciowych",
        RECT::new(x + state.sc(16), y + state.sc(12), x + w - state.sc(16), y + state.sc(34)),
        state.font_body_bold,
        CLR_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    let mut ly = y + state.sc(40);
    for l in &snap.summary_lines {
        draw_text(
            hdc,
            l,
            RECT::new(x + state.sc(16), ly, x + w - state.sc(16), ly + line_h),
            state.font_mono,
            CLR_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        ly += line_h;
    }
    y += card_h + state.sc(14);

    let gap = state.sc(10);
    let bw = (w - gap) / 2;
    let bh = state.sc(40);
    draw_button(
        state,
        hdc,
        RECT::new(x, y, x + bw, y + bh),
        "Uruchom ferris-net.exe info",
        Action::LaunchExe("ferris-sh.exe".to_string(), "-c \"ferris-net info; pause\"".to_string()),
        true,
        false,
    );
    draw_button(
        state,
        hdc,
        RECT::new(x + bw + gap, y, x + w, y + bh),
        "Otwórz ustawienia sieci",
        Action::OpenUri("ms-settings:network-status".to_string()),
        false,
        false,
    );
    y + bh + state.sc(16)
}

unsafe fn render_aplikacje(state: &mut AppState, hdc: HDC, x: i32, mut y: i32, w: i32) -> i32 {
    let badge = if state.autostart_ok {
        "Włączony"
    } else {
        "Wyłączony"
    };
    y = draw_card_kv(
        state,
        hdc,
        x,
        y,
        w,
        "Autostart FerrisBar",
        badge,
        Some(&state.autostart_detail.clone()),
    );
    y = draw_card_kv(
        state,
        hdc,
        x,
        y,
        w,
        "Winlogon\\Shell (HKCU)",
        &state.winlogon_hkcu.clone(),
        None,
    );
    y = draw_card_kv(
        state,
        hdc,
        x,
        y,
        w,
        "Winlogon\\Shell (HKLM)",
        &state.winlogon_hklm.clone(),
        None,
    );

    y = draw_section_label(state, hdc, x, y, w, "Wpisy autostartu (HKCU\\Run)");
    let run_list = state.run_entries.clone();
    if run_list.is_empty() {
        y = draw_card_kv(state, hdc, x, y, w, "Brak wpisów", "Klucz HKCU\\...\\Run jest pusty", None);
    } else {
        for (name, val) in run_list {
            let ch = state.sc(56);
            let r = RECT::new(x, y, x + w, y + ch);
            draw_round_rect(hdc, r, state.sc(10), CLR_CARD, Some(CLR_BORDER), 1);
            draw_text(
                hdc,
                &name,
                RECT::new(x + state.sc(16), y + state.sc(8), x + w - state.sc(126), y + state.sc(28)),
                state.font_body_bold,
                CLR_TEXT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            draw_text(
                hdc,
                &shorten_path(&val, 58),
                RECT::new(x + state.sc(16), y + state.sc(28), x + w - state.sc(126), y + ch - state.sc(8)),
                state.font_small,
                CLR_TEXT_MUTED,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            draw_button(
                state,
                hdc,
                RECT::new(x + w - state.sc(112), y + state.sc(12), x + w - state.sc(16), y + ch - state.sc(12)),
                "Usuń",
                Action::RemoveRunEntry(name),
                false,
                true,
            );
            y += ch + state.sc(8);
        }
    }
    draw_shortcut_card(
        state,
        hdc,
        RECT::new(x, y, x + w, y + state.sc(46)),
        NavPage::Aplikacje,
        "Otwórz folder Autostart (shell:startup)",
        Action::OpenUri("shell:startup".to_string()),
    );
    y += state.sc(58);

    y = draw_section_label(state, hdc, x, y, w, "Domyślne aplikacje FerrisShell");
    {
        let ch = state.sc(84);
        let r = RECT::new(x, y, x + w, y + ch);
        draw_round_rect(hdc, r, state.sc(10), CLR_CARD, Some(CLR_BORDER), 1);
        let reg_ok = state.file_assoc_registered;
        let status_txt = if reg_ok {
            "Zarejestrowane"
        } else {
            "Niezarejestrowane"
        };
        let status_clr = if reg_ok { CLR_SUCCESS } else { CLR_TEXT_MUTED };
        draw_text(
            hdc,
            "Skojarzenia plików (HKCU\\Software\\Classes)",
            RECT::new(x + state.sc(16), y + state.sc(10), x + w - state.sc(296), y + state.sc(32)),
            state.font_body_bold,
            CLR_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        draw_text(
            hdc,
            status_txt,
            RECT::new(x + w - state.sc(290), y + state.sc(10), x + w - state.sc(156), y + state.sc(32)),
            state.font_small,
            status_clr,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            hdc,
            ".txt  .md  .rs  .log  →  ferris-note.exe",
            RECT::new(x + state.sc(16), y + state.sc(34), x + w - state.sc(150), y + state.sc(52)),
            state.font_small,
            CLR_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            hdc,
            ".png  .jpg  .jpeg  .bmp  →  ferris-view.exe  (nieinwazyjne, odwracalne)",
            RECT::new(x + state.sc(16), y + state.sc(53), x + w - state.sc(150), y + state.sc(72)),
            state.font_small,
            CLR_TEXT_DIM,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        if reg_ok {
            draw_button(
                state,
                hdc,
                RECT::new(x + w - state.sc(138), y + state.sc(24), x + w - state.sc(16), y + state.sc(60)),
                "Cofnij",
                Action::UnregisterFerrisFileAssoc,
                false,
                true,
            );
        } else {
            draw_button(
                state,
                hdc,
                RECT::new(x + w - state.sc(138), y + state.sc(24), x + w - state.sc(16), y + state.sc(60)),
                "Zarejestruj",
                Action::RegisterFerrisFileAssoc,
                true,
                false,
            );
        }
        y += ch + state.sc(10);
    }

    y = draw_section_label(state, hdc, x, y, w, "Szybkie uruchamianie narzędzi FerrisShell");
    let apps = [
        ("ferris-files.exe", "Menedżer plików"),
        ("ferris-explorer.exe", "Eksplorator powłoki"),
        ("ferris-sh.exe", "Terminal FerrisShell"),
        ("ferris-bench.exe", "Benchmark wydajności"),
    ];
    for (exe, desc) in apps {
        let ch = state.sc(60);
        let r = RECT::new(x, y, x + w, y + ch);
        draw_round_rect(hdc, r, state.sc(10), CLR_CARD, Some(CLR_BORDER), 1);
        draw_text(
            hdc,
            exe,
            RECT::new(x + state.sc(16), y + state.sc(10), x + w - state.sc(140), y + state.sc(30)),
            state.font_body_bold,
            CLR_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            hdc,
            desc,
            RECT::new(x + state.sc(16), y + state.sc(30), x + w - state.sc(140), y + ch - state.sc(10)),
            state.font_small,
            CLR_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_button(
            state,
            hdc,
            RECT::new(x + w - state.sc(126), y + state.sc(13), x + w - state.sc(16), y + ch - state.sc(13)),
            "Uruchom",
            Action::LaunchExe(exe.to_string(), String::new()),
            false,
            false,
        );
        y += ch + state.sc(8);
    }
    y + state.sc(10)
}

unsafe fn render_ferrisshell(state: &mut AppState, hdc: HDC, x: i32, mut y: i32, w: i32) -> i32 {
    let toggles = [
        ("dockanimation", "Animacja powiększania doku", "Płynny efekt macOS dock przy najechaniu na ikony", true),
        ("centericons", "Wyśrodkowane ikony", "Ustawia ikony na środku paska (styl Windows 11)", false),
        ("showdate", "Pokaż datę przy zegarze", "Wyświetla datę pod godziną w zasobniku", true),
        ("showseconds", "Pokaż sekundy w zegarze", "Dodaje sekundy do zegara (HH:mm:ss)", false),
        ("replacewinkey", "Klawisz Win otwiera FerrisLauncher", "Przechwytuje pojedyncze naciśnięcie klawisza Win", true),
        ("enableacrylic", "Efekt Acrylic / Blur", "Półprzezroczyste rozmycie tła paska zadań", false),
        ("enableweather", "Widżet pogody", "Pokazuje pogodę i temperaturę na pasku FerrisBar", true),
    ];
    for (key, title, desc, def) in toggles {
        let on = if key == "enableweather" {
            state.config.get_weather()
        } else {
            state.config.get_bool(key, def)
        };
        y = draw_toggle_card(
            state,
            hdc,
            x,
            y,
            w,
            title,
            desc,
            on,
            Action::ToggleConfigBool(key.to_string()),
        );
    }

    // Height stepper card
    let hh = state.sc(64);
    let hr = RECT::new(x, y, x + w, y + hh);
    draw_round_rect(hdc, hr, state.sc(10), CLR_CARD, Some(CLR_BORDER), 1);
    draw_text(
        hdc,
        "Wysokość paska FerrisBar",
        RECT::new(x + state.sc(16), y + state.sc(10), x + w - state.sc(190), y + state.sc(30)),
        state.font_body_bold,
        CLR_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text(
        hdc,
        "Zakres: 38 – 64 px",
        RECT::new(x + state.sc(16), y + state.sc(31), x + w - state.sc(190), y + hh - state.sc(10)),
        state.font_small,
        CLR_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    let cur_h = state.config.get_height();
    let bh = state.sc(32);
    let by = y + (hh - bh) / 2;
    draw_button(
        state,
        hdc,
        RECT::new(x + w - state.sc(148), by, x + w - state.sc(110), by + bh),
        "−",
        Action::AdjustBarHeight(-2),
        false,
        false,
    );
    draw_text(
        hdc,
        &format!("{} px", cur_h),
        RECT::new(x + w - state.sc(108), by, x + w - state.sc(56), by + bh),
        state.font_body_bold,
        CLR_TEXT,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    draw_button(
        state,
        hdc,
        RECT::new(x + w - state.sc(54), by, x + w - state.sc(16), by + bh),
        "+",
        Action::AdjustBarHeight(2),
        false,
        false,
    );
    y += hh + state.sc(14);

    // Action buttons
    let gap = state.sc(12);
    let bw = (w - gap) / 2;
    let abh = state.sc(42);
    draw_button(
        state,
        hdc,
        RECT::new(x, y, x + bw, y + abh),
        "Restart FerrisBar",
        Action::RestartFerrisBar,
        true,
        false,
    );
    draw_button(
        state,
        hdc,
        RECT::new(x + bw + gap, y, x + w, y + abh),
        "Przywróć pasek Windowsa",
        Action::RestoreWindowsTaskbar,
        false,
        true,
    );
    y + abh + state.sc(16)
}

unsafe fn render_telemetria(state: &mut AppState, hdc: HDC, x: i32, mut y: i32, w: i32) -> i32 {
    // Windows Privacy & Telemetry section
    y = draw_section_label(state, hdc, x, y, w, "Prywatność i telemetria Windows");
    let wp = state.win_privacy.clone();
    y = draw_toggle_card(
        state,
        hdc,
        x,
        y,
        w,
        "Identyfikator reklamowy",
        "Pozwala aplikacjom używać identyfikatora reklamowego do personalizacji reklam",
        wp.ad_id_enabled,
        Action::ToggleWinPrivacy("advertising".to_string()),
    );
    y = draw_toggle_card(
        state,
        hdc,
        x,
        y,
        w,
        "Dopasowane środowiska",
        "Wysyła dane diagnostyczne w celu dopasowania wskazówek i rekomendacji",
        wp.tailored_enabled,
        Action::ToggleWinPrivacy("tailored".to_string()),
    );
    y = draw_toggle_card(
        state,
        hdc,
        x,
        y,
        w,
        "Powiadomienia o opiniach",
        "Częstotliwość zapytań Microsoftu o opinie o systemie Windows",
        wp.feedback_enabled,
        Action::ToggleWinPrivacy("feedback".to_string()),
    );
    y = draw_toggle_card(
        state,
        hdc,
        x,
        y,
        w,
        "Śledzenie aplikacji i sugestie",
        "Śledzi uruchamiane aplikacje i wyświetla sugestie w menu Start",
        wp.track_progs_enabled,
        Action::ToggleWinPrivacy("tracking".to_string()),
    );
    y = draw_card_kv(
        state,
        hdc,
        x,
        y,
        w,
        "Poziom telemetrii systemu (HKLM AllowTelemetry)",
        format_hklm_telemetry_badge(wp.hklm_allow_telemetry),
        Some("Zmiana polityki systemowej i usług DiagTrack wymaga uprawnień administratora."),
    );

    let gap = state.sc(12);
    let bw = (w - gap) / 2;
    let bh = state.sc(42);
    draw_button(
        state,
        hdc,
        RECT::new(x, y, x + bw, y + bh),
        "Wyłącz telemetrię MS",
        Action::RunTelemetryScript(true),
        true,
        false,
    );
    draw_button(
        state,
        hdc,
        RECT::new(x + bw + gap, y, x + w, y + bh),
        "Przywróć domyślne",
        Action::RunTelemetryScript(false),
        false,
        false,
    );
    y += bh + state.sc(16);

    // FerrisShell telemetry & logs section
    y = draw_section_label(state, hdc, x, y, w, "Telemetria FerrisShell i logi");
    let t = state.telemetry.clone();
    y = draw_card_kv(
        state,
        hdc,
        x,
        y,
        w,
        "Status telemetrii FerrisShell",
        "Aktywna (zawsze włączona)",
        Some("Telemetria aplikacji FerrisShell jest tylko do odczytu."),
    );
    y = draw_card_kv(state, hdc, x, y, w, "Wersja aplikacji", &t.app_version, None);
    y = draw_card_kv(
        state,
        hdc,
        x,
        y,
        w,
        "Endpoint Supabase",
        &t.url_masked,
        None,
    );
    y = draw_card_kv(
        state,
        hdc,
        x,
        y,
        w,
        "Klucz API",
        &t.key_status,
        Some("Surowy klucz pozostaje zamaskowany dla bezpieczeństwa."),
    );
    y = draw_card_kv(
        state,
        hdc,
        x,
        y,
        w,
        "Dziennik zdarzeń",
        &state.log_summary.clone(),
        None,
    );

    let bh2 = state.sc(40);
    draw_button(
        state,
        hdc,
        RECT::new(x, y, x + bw, y + bh2),
        "Otwórz ferris.log",
        Action::OpenFile(LOG_PATH.to_string()),
        true,
        false,
    );
    draw_button(
        state,
        hdc,
        RECT::new(x + bw + gap, y, x + w, y + bh2),
        "Otwórz README.md",
        Action::OpenFile(README_PATH.to_string()),
        false,
        false,
    );
    y + bh2 + state.sc(16)
}

unsafe fn render_o_systemie(state: &mut AppState, hdc: HDC, x: i32, mut y: i32, w: i32) -> i32 {
    // Banner
    let hero_h = state.sc(92);
    let hr = RECT::new(x, y, x + w, y + hero_h);
    draw_round_rect(hdc, hr, state.sc(12), CLR_CARD, Some(CLR_ACCENT), 1);
    let logo = RECT::new(
        x + state.sc(20),
        y + state.sc(20),
        x + state.sc(72),
        y + state.sc(72),
    );
    draw_round_rect(hdc, logo, state.sc(14), CLR_ACCENT, None, 0);
    let lcx = (logo.left + logo.right) / 2;
    let lcy = (logo.top + logo.bottom) / 2;
    draw_nav_icon(hdc, NavPage::FerrisShell, lcx, lcy, state.sc(24), rgb(255, 255, 255));
    draw_text(
        hdc,
        "FerrisShell v3",
        RECT::new(x + state.sc(88), y + state.sc(20), x + w - state.sc(20), y + state.sc(48)),
        state.font_title,
        CLR_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text(
        hdc,
        "Natywna powłoka dla systemu Windows 11",
        RECT::new(x + state.sc(88), y + state.sc(50), x + w - state.sc(20), y + state.sc(74)),
        state.font_small,
        CLR_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    y += hero_h + state.sc(14);

    y = draw_card_kv(state, hdc, x, y, w, "Kompilator Rust", &state.rust_ver.clone(), None);
    y = draw_card_kv(
        state,
        hdc,
        x,
        y,
        w,
        "Wdrożone binaria w ferris-bar\\",
        &format!("{} plików .exe", state.bin_count),
        Some(FERRIS_DIR),
    );
    y = draw_card_kv(
        state,
        hdc,
        x,
        y,
        w,
        "ferris-settings.exe",
        "Natywne ustawienia FerrisShell",
        None,
    );

    // License card (MPL-2.0)
    {
        let ch = state.sc(64);
        let r = RECT::new(x, y, x + w, y + ch);
        draw_round_rect(hdc, r, state.sc(10), CLR_CARD, Some(CLR_BORDER), 1);
        draw_text(
            hdc,
            "Licencja: Mozilla Public License 2.0 (MPL-2.0)",
            RECT::new(x + state.sc(16), y + state.sc(10), x + w - state.sc(164), y + state.sc(32)),
            state.font_body_bold,
            CLR_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        draw_text(
            hdc,
            LICENSE_PATH,
            RECT::new(x + state.sc(16), y + state.sc(32), x + w - state.sc(164), y + ch - state.sc(10)),
            state.font_small,
            CLR_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        draw_button(
            state,
            hdc,
            RECT::new(x + w - state.sc(152), y + state.sc(15), x + w - state.sc(16), y + ch - state.sc(15)),
            "Otwórz LICENSE",
            Action::OpenLicense,
            false,
            false,
        );
        y += ch + state.sc(10);
    }

    let gap = state.sc(12);
    let bw = (w - gap) / 2;
    let bh = state.sc(40);
    draw_button(
        state,
        hdc,
        RECT::new(x, y, x + bw, y + bh),
        "Otwórz UNDO.md (przywracanie)",
        Action::OpenFile(UNDO_PATH.to_string()),
        true,
        false,
    );
    draw_button(
        state,
        hdc,
        RECT::new(x + bw + gap, y, x + w, y + bh),
        "Otwórz folder ferris-bar\\",
        Action::OpenFerrisFolder,
        false,
        false,
    );
    y + bh + state.sc(16)
}

// ---------------------------------------------------------------------------
// Main Paint Routine (Double-Buffered)
// ---------------------------------------------------------------------------

unsafe fn paint(state: &mut AppState, hwnd: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let screen_dc = BeginPaint(hwnd, &mut ps);
    let mut client: RECT = zeroed();
    GetClientRect(hwnd, &mut client);
    let cw = client.width().max(1);
    let ch = client.height().max(1);

    state.ensure_backbuffer(screen_dc, cw, ch);
    let mem_dc = state.mem_dc;

    state.hits.clear();

    // Base background
    fill_rect_color(mem_dc, client, CLR_BG);

    // Sidebar
    let sb_w = state.sc(248).min(cw / 2);
    let sb_r = RECT::new(0, 0, sb_w, ch);
    fill_rect_color(mem_dc, sb_r, CLR_SIDEBAR);
    draw_line(mem_dc, sb_w, 0, sb_w, ch, CLR_BORDER);

    // User card
    let pad = state.sc(14);
    let user_r = RECT::new(pad, state.sc(16), sb_w - pad, state.sc(74));
    let av_cx = user_r.left + state.sc(22);
    let av_cy = user_r.top + state.sc(29);
    draw_circle(mem_dc, av_cx, av_cy, state.sc(21), CLR_ACCENT_DIM, Some(CLR_ACCENT));
    let ini = initials_from_name(&state.username);
    draw_text(
        mem_dc,
        &ini,
        RECT::new(av_cx - state.sc(20), av_cy - state.sc(20), av_cx + state.sc(20), av_cy + state.sc(20)),
        state.font_body_bold,
        CLR_ACCENT,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    draw_text(
        mem_dc,
        &state.username.clone(),
        RECT::new(user_r.left + state.sc(52), user_r.top + state.sc(8), user_r.right, user_r.top + state.sc(30)),
        state.font_body_bold,
        CLR_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    let short_prof = shorten_path(&state.userprofile, 28);
    draw_text(
        mem_dc,
        &short_prof,
        RECT::new(user_r.left + state.sc(52), user_r.top + state.sc(29), user_r.right, user_r.top + state.sc(49)),
        state.font_small,
        CLR_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    // Search box
    let s_rect = RECT::new(pad, state.sc(86), sb_w - pad, state.sc(122));
    draw_round_rect(
        mem_dc,
        s_rect,
        state.sc(8),
        CLR_INPUT_BG,
        Some(if state.search_focused {
            CLR_ACCENT
        } else {
            CLR_BORDER_STRONG
        }),
        1,
    );
    draw_fluent_glyph(
        mem_dc,
        "\u{E721}",
        s_rect.left + state.sc(18),
        (s_rect.top + s_rect.bottom) / 2,
        state.sc(20),
        state.font_icon_sm,
        if state.search_focused { state.accent_color } else { CLR_TEXT_DIM },
    );
    let search_txt_rect = RECT::new(
        s_rect.left + state.sc(34),
        s_rect.top,
        s_rect.right - state.sc(30),
        s_rect.bottom,
    );
    if state.search.is_empty() {
        draw_text(
            mem_dc,
            if state.search_focused {
                "Wpisz szukaną opcję…"
            } else {
                "Szukaj ustawień…"
            },
            search_txt_rect,
            state.font_body,
            CLR_TEXT_DIM,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
    } else {
        let disp = if state.search_focused {
            format!("{}|", state.search)
        } else {
            state.search.clone()
        };
        draw_text(
            mem_dc,
            &disp,
            search_txt_rect,
            state.font_body,
            CLR_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    }
    state.hits.push(HitItem {
        rect: s_rect,
        action: Action::FocusSearch,
        is_text: true,
    });
    if !state.search.is_empty() {
        let clr_r = RECT::new(s_rect.right - state.sc(28), s_rect.top + state.sc(4), s_rect.right - state.sc(4), s_rect.bottom - state.sc(4));
        draw_text(
            mem_dc,
            "×",
            clr_r,
            state.font_section,
            CLR_TEXT_MUTED,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        state.hits.push(HitItem {
            rect: clr_r,
            action: Action::ClearSearch,
            is_text: false,
        });
    }

    // Nav items
    let mut ny = state.sc(140);
    let q = state.search.clone();
    let mut shown = 0;
    for p in NavPage::ALL {
        if !matches_search(p.title(), p.subtitle(), p.keywords(), &q) {
            continue;
        }
        shown += 1;
        let nr = RECT::new(pad, ny, sb_w - pad, ny + state.sc(40));
        let idx = state.hits.len();
        let active = state.page == p;
        let hovered = state.hover_idx == Some(idx);
        if active || hovered {
            draw_round_rect(
                mem_dc,
                nr,
                state.sc(8),
                if active { CLR_NAV_ACTIVE } else { CLR_NAV_HOVER },
                None,
                0,
            );
        }
        if active {
            let pill = RECT::new(
                nr.left + state.sc(2),
                nr.top + state.sc(10),
                nr.left + state.sc(5),
                nr.bottom - state.sc(10),
            );
            draw_round_rect(mem_dc, pill, state.sc(4), CLR_ACCENT, None, 0);
        }
        // Crisp modern Windows 11 monochrome Segoe Fluent Icons
        draw_fluent_glyph(
            mem_dc,
            p.fluent_glyph(),
            nr.left + state.sc(24),
            (nr.top + nr.bottom) / 2,
            state.sc(22),
            state.font_icon,
            if active {
                state.accent_color
            } else if hovered {
                CLR_TEXT
            } else {
                rgb(0xC8, 0xCD, 0xD2)
            },
        );
        draw_text(
            mem_dc,
            p.title(),
            RECT::new(nr.left + state.sc(46), nr.top, nr.right - state.sc(10), nr.bottom),
            if active {
                state.font_body_bold
            } else {
                state.font_body
            },
            if active { CLR_TEXT } else { CLR_TEXT_MUTED },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        state.hits.push(HitItem {
            rect: nr,
            action: Action::SelectPage(p),
            is_text: false,
        });
        ny += state.sc(45);
    }
    if shown == 0 {
        draw_text(
            mem_dc,
            "Brak wyników",
            RECT::new(pad + state.sc(8), ny + state.sc(8), sb_w - pad, ny + state.sc(34)),
            state.font_small,
            CLR_TEXT_DIM,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
    }

    // Content area
    let content_x = sb_w + state.sc(32);
    let max_content_w = state.sc(760);
    let content_w = (cw - sb_w - state.sc(64)).min(max_content_w).max(state.sc(240));
    let header_h = state.sc(88);

    // Scrollable body
    let start_y = header_h - state.scroll_y;
    let end_y = match state.page {
        NavPage::System => render_system(state, mem_dc, content_x, start_y, content_w),
        NavPage::Dzwiek => render_dzwiek(state, mem_dc, content_x, start_y, content_w),
        NavPage::Ekran => render_ekran(state, mem_dc, content_x, start_y, content_w),
        NavPage::Zasilanie => render_zasilanie(state, mem_dc, content_x, start_y, content_w),
        NavPage::Personalizacja => render_personalizacja(state, mem_dc, content_x, start_y, content_w),
        NavPage::Siec => render_siec(state, mem_dc, content_x, start_y, content_w),
        NavPage::Aplikacje => render_aplikacje(state, mem_dc, content_x, start_y, content_w),
        NavPage::CzasDostepnosc => render_czas_dostepnosc(state, mem_dc, content_x, start_y, content_w),
        NavPage::FerrisShell => render_ferrisshell(state, mem_dc, content_x, start_y, content_w),
        NavPage::Telemetria => render_telemetria(state, mem_dc, content_x, start_y, content_w),
        NavPage::OSystemie => render_o_systemie(state, mem_dc, content_x, start_y, content_w),
    };
    let total_content_h = end_y - start_y;
    let viewport_h = (ch - header_h - state.sc(16)).max(1);
    state.max_scroll = (total_content_h - viewport_h).max(0);
    if state.scroll_y > state.max_scroll {
        state.scroll_y = state.max_scroll;
    }

    // Sticky top header drawn OVER scrolled body so scrolling clips cleanly
    fill_rect_color(mem_dc, RECT::new(sb_w + 1, 0, cw, header_h), CLR_BG);
    draw_text(
        mem_dc,
        state.page.title(),
        RECT::new(content_x, state.sc(18), cw - state.sc(28), state.sc(52)),
        state.font_title,
        CLR_TEXT,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    draw_text(
        mem_dc,
        state.page.subtitle(),
        RECT::new(content_x, state.sc(52), cw - state.sc(28), state.sc(76)),
        state.font_small,
        CLR_TEXT_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    draw_line(mem_dc, sb_w + 1, header_h - state.sc(4), cw, header_h - state.sc(4), CLR_BORDER);

    // Sleek rounded draggable scrollbar
    if state.max_scroll > 0 {
        let track_top = header_h + state.sc(6);
        let track_bot = ch - state.sc(10);
        let track_h = (track_bot - track_top).max(20);
        let thumb_h = ((viewport_h as f64 / (viewport_h + state.max_scroll) as f64) * track_h as f64)
            .max(state.sc(34) as f64) as i32;
        let thumb_y = track_top
            + ((state.scroll_y as f64 / state.max_scroll as f64) * (track_h - thumb_h) as f64)
                as i32;
        let track_hit = RECT::new(cw - state.sc(16), track_top, cw - state.sc(2), track_bot);
        let thumb_hit = RECT::new(cw - state.sc(14), thumb_y, cw - state.sc(4), thumb_y + thumb_h);
        state.scrollbar_track = Some(track_hit);
        state.scrollbar_thumb = Some(thumb_hit);
        draw_round_rect(
            mem_dc,
            RECT::new(cw - state.sc(11), track_top, cw - state.sc(5), track_bot),
            state.sc(6),
            rgb(0x23, 0x23, 0x23),
            None,
            0,
        );
        let dragging = state.scrollbar_drag.is_some();
        let (left, right, col) = if dragging || state.scrollbar_hover {
            (cw - state.sc(12), cw - state.sc(4), rgb(0x78, 0x78, 0x78))
        } else {
            (cw - state.sc(11), cw - state.sc(5), rgb(0x52, 0x52, 0x52))
        };
        draw_round_rect(
            mem_dc,
            RECT::new(left, thumb_y, right, thumb_y + thumb_h),
            state.sc(6),
            col,
            None,
            0,
        );
    } else {
        state.scrollbar_track = None;
        state.scrollbar_thumb = None;
        state.scrollbar_hover = false;
    }

    // Toast notification banner at bottom-right
    if !state.toast_msg.is_empty() {
        let tw = state.sc(340).min(cw - sb_w - state.sc(40));
        let th = state.sc(38);
        let tr = RECT::new(cw - tw - state.sc(22), ch - th - state.sc(16), cw - state.sc(22), ch - state.sc(16));
        draw_round_rect(mem_dc, tr, state.sc(8), CLR_CARD_HOVER, Some(CLR_ACCENT), 1);
        draw_text(
            mem_dc,
            &state.toast_msg.clone(),
            RECT::new(tr.left + state.sc(14), tr.top, tr.right - state.sc(14), tr.bottom),
            state.font_small,
            CLR_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    }

    BitBlt(screen_dc, 0, 0, cw, ch, mem_dc, 0, 0, SRCCOPY);
    EndPaint(hwnd, &ps);
}

// ---------------------------------------------------------------------------
// Window Procedure & Entry Point
// ---------------------------------------------------------------------------

static mut APP_STATE: *mut AppState = null_mut();

fn apply_dwm_dark(hwnd: HWND) {
    let dark: i32 = 1;
    let corners: i32 = 2; // DWMWCP_ROUND
    let caption: u32 = CLR_BG;
    let border: u32 = CLR_BORDER;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const i32).cast(),
            size_of::<i32>() as DWORD,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corners as *const i32).cast(),
            size_of::<i32>() as DWORD,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            (&caption as *const u32).cast(),
            size_of::<u32>() as DWORD,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&border as *const u32).cast(),
            size_of::<u32>() as DWORD,
        );
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            apply_dwm_dark(hwnd);
            let (ico_big, ico_sm) = extract_settings_icons();
            if !ico_big.is_null() {
                SendMessageW(hwnd, WM_SETICON, ICON_BIG, ico_big as LPARAM);
            }
            if !ico_sm.is_null() {
                SendMessageW(hwnd, WM_SETICON, ICON_SMALL, ico_sm as LPARAM);
            }
            let mut st = Box::new(AppState::new(hwnd));
            st.ico_big = ico_big;
            st.ico_sm = ico_sm;
            APP_STATE = Box::into_raw(st);
            SetTimer(hwnd, TIMER_STATS, 2000, null_mut());
            0
        }
        WM_ERASEBKGND => 1,
        WM_GETMINMAXINFO => {
            let mmi = &mut *(lparam as *mut MINMAXINFO);
            let sc = if !APP_STATE.is_null() {
                (*APP_STATE).dpi as i32
            } else {
                96
            };
            mmi.ptMinTrackSize.x = 800 * sc / 96;
            mmi.ptMinTrackSize.y = 520 * sc / 96;
            0
        }
        WM_SIZE => {
            if !APP_STATE.is_null() {
                let w = (lparam & 0xFFFF) as i32;
                let h = ((lparam >> 16) & 0xFFFF) as i32;
                let st = &mut *APP_STATE;
                if w > 0 && h > 0 && (st.buf_w != w || st.buf_h != h) {
                    st.free_backbuffer();
                }
            }
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_PAINT => {
            if !APP_STATE.is_null() {
                paint(&mut *APP_STATE, hwnd);
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_STATS && !APP_STATE.is_null() {
                let st = &mut *APP_STATE;
                st.refresh_live();
                if st.page == NavPage::System || !st.toast_msg.is_empty() {
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_APP_REFRESH => {
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_APP_WALLPAPER => {
            if !APP_STATE.is_null() {
                (*APP_STATE).wallpaper = get_wallpaper_path();
                (*APP_STATE).set_toast("Zaktualizowano tapetę pulpitu");
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_MOUSEMOVE => {
            if !APP_STATE.is_null() {
                let st = &mut *APP_STATE;
                let x = (lparam as u32 & 0xFFFF) as i16 as i32;
                let y = ((lparam as u32 >> 16) & 0xFFFF) as i16 as i32;
                if let Some((ref kind, track)) = st.active_slider.clone() {
                    let ratio = ((x - track.left) as f64 / track.width().max(1) as f64).clamp(0.0, 1.0);
                    match kind {
                        SliderKind::Volume => {
                            let pct = (ratio * 100.0).round() as i32;
                            if pct != st.volume_pct {
                                st.volume_pct = pct;
                                st.volume_muted = pct == 0;
                                set_volume_and_balance(pct, st.balance_lr);
                                InvalidateRect(hwnd, null(), 0);
                            }
                        }
                        SliderKind::Balance => {
                            let bal = ((ratio * 200.0) - 100.0).round() as i32;
                            if bal != st.balance_lr {
                                st.balance_lr = bal;
                                set_volume_and_balance(st.volume_pct, bal);
                                InvalidateRect(hwnd, null(), 0);
                            }
                        }
                        SliderKind::MouseSpeed => {
                            let spd = clamp_mouse_speed(1 + (ratio * 19.0).round() as i32);
                            if spd != st.mouse_speed {
                                st.mouse_speed = spd;
                                set_mouse_speed(spd);
                                InvalidateRect(hwnd, null(), 0);
                            }
                        }
                    }
                    return 0;
                }
                if let Some((start_y, start_scroll)) = st.scrollbar_drag {
                    if let (Some(track), Some(thumb)) = (st.scrollbar_track, st.scrollbar_thumb) {
                        let avail = (track.height() - thumb.height()).max(1);
                        let dy = y - start_y;
                        let next = start_scroll + ((dy as f64 / avail as f64) * st.max_scroll as f64).round() as i32;
                        st.scroll_y = next.clamp(0, st.max_scroll);
                        InvalidateRect(hwnd, null(), 0);
                    }
                    return 0;
                }
                let sb_hover = st.scrollbar_thumb.map(|r| r.contains(x, y)).unwrap_or(false)
                    || st.scrollbar_track.map(|r| r.contains(x, y)).unwrap_or(false);
                if sb_hover != st.scrollbar_hover {
                    st.scrollbar_hover = sb_hover;
                    InvalidateRect(hwnd, null(), 0);
                }
                let new_hover = st.hits.iter().rposition(|h| h.rect.contains(x, y));
                if new_hover != st.hover_idx {
                    st.hover_idx = new_hover;
                    InvalidateRect(hwnd, null(), 0);
                }
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as DWORD,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
            }
            0
        }
        WM_LBUTTONUP => {
            if !APP_STATE.is_null() {
                let st = &mut *APP_STATE;
                if st.active_slider.take().is_some() || st.scrollbar_drag.take().is_some() {
                    ReleaseCapture();
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if !APP_STATE.is_null() {
                let st = &mut *APP_STATE;
                if st.hover_idx.take().is_some() {
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_SETCURSOR => {
            if !APP_STATE.is_null() {
                let st = &*APP_STATE;
                if let Some(i) = st.hover_idx {
                    if let Some(h) = st.hits.get(i) {
                        let cur = if h.is_text { IDC_IBEAM } else { IDC_HAND };
                        SetCursor(LoadCursorW(null_mut(), cur));
                        return 1;
                    }
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            if !APP_STATE.is_null() {
                let st = &mut *APP_STATE;
                let x = (lparam as u32 & 0xFFFF) as i16 as i32;
                let y = ((lparam as u32 >> 16) & 0xFFFF) as i16 as i32;
                if let Some(thumb) = st.scrollbar_thumb {
                    if thumb.contains(x, y) {
                        st.scrollbar_drag = Some((y, st.scroll_y));
                        SetCapture(hwnd);
                        InvalidateRect(hwnd, null(), 0);
                        return 0;
                    }
                }
                if let (Some(track), Some(thumb)) = (st.scrollbar_track, st.scrollbar_thumb) {
                    if track.contains(x, y) && st.max_scroll > 0 {
                        let avail = (track.height() - thumb.height()).max(1);
                        let rel = (y - track.top - thumb.height() / 2).clamp(0, avail);
                        st.scroll_y = ((rel as f64 / avail as f64) * st.max_scroll as f64).round() as i32;
                        st.scrollbar_drag = Some((y, st.scroll_y));
                        SetCapture(hwnd);
                        InvalidateRect(hwnd, null(), 0);
                        return 0;
                    }
                }
                let hit = st
                    .hits
                    .iter()
                    .rev()
                    .find(|h| h.rect.contains(x, y))
                    .map(|h| h.action.clone());
                if let Some(action) = hit {
                    st.execute(action);
                    if let Some((ref kind, track)) = st.active_slider.clone() {
                        SetCapture(hwnd);
                        let ratio = ((x - track.left) as f64 / track.width().max(1) as f64).clamp(0.0, 1.0);
                        match kind {
                            SliderKind::Volume => {
                                let pct = (ratio * 100.0).round() as i32;
                                st.volume_pct = pct;
                                st.volume_muted = pct == 0;
                                set_volume_and_balance(pct, st.balance_lr);
                            }
                            SliderKind::Balance => {
                                let bal = ((ratio * 200.0) - 100.0).round() as i32;
                                st.balance_lr = bal;
                                set_volume_and_balance(st.volume_pct, bal);
                            }
                            SliderKind::MouseSpeed => {
                                let spd = clamp_mouse_speed(1 + (ratio * 19.0).round() as i32);
                                st.mouse_speed = spd;
                                set_mouse_speed(spd);
                            }
                        }
                        InvalidateRect(hwnd, null(), 0);
                    }
                } else if st.search_focused {
                    st.search_focused = false;
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_MOUSEWHEEL => {
            if !APP_STATE.is_null() {
                let st = &mut *APP_STATE;
                let delta = ((wparam >> 16) & 0xFFFF) as u16 as i16 as i32;
                let step = st.sc(52);
                st.scroll_y = (st.scroll_y - (delta / 120) * step).clamp(0, st.max_scroll);
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_KEYDOWN => {
            if !APP_STATE.is_null() {
                let st = &mut *APP_STATE;
                if wparam == VK_ESCAPE {
                    DestroyWindow(hwnd);
                    return 0;
                }
                if st.search_focused {
                    let ctrl = unsafe { GetKeyState(VK_CONTROL) } < 0;
                    if ctrl && (wparam == b'A' as WPARAM || wparam == b'L' as WPARAM) {
                        st.search.clear();
                        InvalidateRect(hwnd, null(), 0);
                    }
                } else if wparam == VK_DOWN || wparam == VK_NEXT {
                    let step = if wparam == VK_NEXT { st.sc(240) } else { st.sc(60) };
                    st.scroll_y = (st.scroll_y + step).clamp(0, st.max_scroll);
                    InvalidateRect(hwnd, null(), 0);
                } else if wparam == VK_UP || wparam == VK_PRIOR {
                    let step = if wparam == VK_PRIOR { st.sc(240) } else { st.sc(60) };
                    st.scroll_y = (st.scroll_y - step).clamp(0, st.max_scroll);
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_CHAR => {
            if !APP_STATE.is_null() {
                let st = &mut *APP_STATE;
                if st.search_focused {
                    if wparam == VK_BACK {
                        st.search.pop();
                        InvalidateRect(hwnd, null(), 0);
                    } else if wparam >= 0x20 {
                        if let Some(ch) = char::from_u32(wparam as u32) {
                            if st.search.len() < 48 {
                                st.search.push(ch);
                                InvalidateRect(hwnd, null(), 0);
                            }
                        }
                    }
                }
            }
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_STATS);
            if !APP_STATE.is_null() {
                let mut boxed = Box::from_raw(APP_STATE);
                boxed.free_backbuffer();
                boxed.free_icons();
                boxed.free_wallpaper();
                if boxed.gdiplus_token != 0 {
                    GdiplusShutdown(boxed.gdiplus_token);
                    boxed.gdiplus_token = 0;
                }
                boxed.free_fonts();
                APP_STATE = null_mut();
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    unsafe {
        let _ = SetProcessDPIAware();
        let hinst = GetModuleHandleW(null());
        let cls_name = wide("FerrisSettingsWnd");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls_name.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);

        let w = 1040;
        let h = 700;
        let sx = GetSystemMetrics(SM_CXSCREEN);
        let sy = GetSystemMetrics(SM_CYSCREEN);
        let x = ((sx - w) / 2).max(0);
        let y = ((sy - h) / 2).max(0);

        let title = wide("Ustawienia — FerrisShell");
        let hwnd = CreateWindowExW(
            0,
            cls_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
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

    #[test]
    fn test_ini_parse_and_roundtrip_preserves_unknown() {
        let raw = "\
# comment
bg=#231A18
accent=#E05A2B
height=48
showseconds=True
customkey=KeepMe
";
        let mut cfg = IniConfig::parse(raw);
        assert_eq!(cfg.get_str("bg"), Some("#231A18"));
        assert_eq!(cfg.get_str("customkey"), Some("KeepMe"));
        assert_eq!(cfg.get_height(), 48);
        assert!(cfg.get_bool("showseconds", false));
        cfg.set_bool("showseconds", false);
        cfg.set_height(99);
        assert_eq!(cfg.get_height(), 64); // clamped
        cfg.set_weather(false);
        let serialized = cfg.serialize();
        assert!(serialized.contains("customkey=KeepMe"));
        assert!(serialized.contains("showseconds=False"));
        assert!(serialized.contains("height=64"));
        assert!(serialized.contains("enableweather=False"));
    }

    #[test]
    fn test_ini_weather_fallback_to_showweather() {
        let cfg = IniConfig::parse("showweather=False\n");
        assert!(!cfg.get_weather());
        let mut cfg2 = IniConfig::parse("showweather=True\n");
        cfg2.set_weather(false);
        assert_eq!(cfg2.get_str("enableweather"), Some("False"));
        assert_eq!(cfg2.get_str("showweather"), Some("False"));
    }

    #[test]
    fn test_parse_bool_ini() {
        assert_eq!(parse_bool_ini("True"), Some(true));
        assert_eq!(parse_bool_ini("false"), Some(false));
        assert_eq!(parse_bool_ini("1"), Some(true));
        assert_eq!(parse_bool_ini("0"), Some(false));
        assert_eq!(parse_bool_ini("nope"), None);
    }

    #[test]
    fn test_parse_hex_color() {
        assert_eq!(parse_hex_color("#E05A2B"), Some(rgb(0xE0, 0x5A, 0x2B)));
        assert_eq!(parse_hex_color("122222"), Some(rgb(0x12, 0x22, 0x22)));
        assert_eq!(parse_hex_color("#XYZ"), None);
        assert_eq!(parse_hex_color("#1234"), None);
    }

    #[test]
    fn test_format_uptime() {
        assert_eq!(format_uptime(0), "0 min");
        assert_eq!(format_uptime(3_600_000 + 120_000), "1 godz. 2 min");
        assert_eq!(format_uptime(86_400_000 * 2 + 3_600_000 * 3 + 60_000 * 5), "2 d 3 godz. 5 min");
    }

    #[test]
    fn test_format_bytes_gb() {
        assert_eq!(format_bytes_gb(1024 * 1024 * 1024), "1.0 GB");
        assert_eq!(format_bytes_gb(16 * 1024 * 1024 * 1024), "16.0 GB");
    }

    #[test]
    fn test_telemetry_never_exposes_raw_key() {
        let env_txt = "\
# comment
SUPABASE_URL=https://kdbryyhhnoyjpajunadi.supabase.co
SUPABASE_PUBLISHABLE_KEY=sb_publishable_SECRETVALUE1234567890_XYZ
TELEMETRY_ENABLED=true
APP_VERSION=2.0.0
";
        let info = parse_telemetry_env(env_txt);
        assert!(info.enabled);
        assert_eq!(info.app_version, "2.0.0");
        assert!(!info.key_status.contains("SECRETVALUE"));
        assert!(info.key_status.contains("ustawiony"));
        assert!(info.url_masked.contains("****"));
        assert!(info.url_masked.contains(".supabase.co"));
    }

    #[test]
    fn test_mask_key_edge_cases() {
        assert_eq!(mask_key_status(""), "brak klucza");
        assert_eq!(mask_key_status("short"), "ustawiony (****)");
    }

    #[test]
    fn test_search_matching() {
        assert!(matches_search("System", "RAM i ekran", "memory hz", ""));
        assert!(matches_search("System", "RAM i ekran", "memory hz", "ram"));
        assert!(matches_search("FerrisShell", "config.ini", "dockanimation", "DOCK"));
        assert!(!matches_search("System", "RAM", "cpu", "supabase"));
    }

    #[test]
    fn test_shorten_path_and_initials() {
        let p = r"C:\Users\v3nn7\Pictures\Wallpapers\very_long_image_name_for_desktop.png";
        let s = shorten_path(p, 32);
        assert!(s.contains('…'));
        assert!(s.chars().count() <= 32);
        assert_eq!(initials_from_name("v3nn7"), "V3");
        assert_eq!(initials_from_name(""), "FS");
    }

    #[test]
    fn test_theme_presets_count_and_valid_hex() {
        assert_eq!(THEME_PRESETS.len(), 5);
        for t in THEME_PRESETS {
            assert!(parse_hex_color(t.bg).is_some(), "invalid bg for {}", t.name);
            assert!(parse_hex_color(t.accent).is_some(), "invalid accent for {}", t.name);
        }
    }

    #[test]
    fn test_volume_conversion_roundtrip() {
        assert_eq!(dword_to_volume_pct(volume_pct_to_dword(0)), 0);
        assert_eq!(dword_to_volume_pct(volume_pct_to_dword(50)), 50);
        assert_eq!(dword_to_volume_pct(volume_pct_to_dword(100)), 100);
        assert_eq!(dword_to_volume_pct(volume_pct_to_dword(150)), 100);
    }

    #[test]
    fn test_mouse_speed_clamping() {
        assert_eq!(clamp_mouse_speed(-5), 1);
        assert_eq!(clamp_mouse_speed(10), 10);
        assert_eq!(clamp_mouse_speed(99), 20);
    }

    #[test]
    fn test_parse_power_plan_guid() {
        let s = "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)";
        assert_eq!(
            parse_power_plan_guid(s),
            Some("381b4222-f694-41f0-9685-ff5bb260df2e".to_string())
        );
        assert_eq!(parse_power_plan_guid("no guid here"), None);
    }

    #[test]
    fn test_accent_swatches_valid_hex() {
        assert_eq!(ACCENT_SWATCHES.len(), 5);
        for (name, hex) in ACCENT_SWATCHES {
            assert!(parse_hex_color(hex).is_some(), "invalid accent for {}", name);
        }
    }

    #[test]
    fn test_hklm_telemetry_badge() {
        assert_eq!(format_hklm_telemetry_badge(Some(0)), "Wyłączona / Minimalna (0)");
        assert_eq!(format_hklm_telemetry_badge(Some(1)), "Włączona (polityka)");
        assert_eq!(format_hklm_telemetry_badge(None), "Domyślna (włączona)");
    }

    #[test]
    fn test_volume_balance_packing_and_label() {
        let center = volume_balance_to_dword(100, 0);
        assert_eq!(center & 0xFFFF, 65535);
        assert_eq!((center >> 16) & 0xFFFF, 65535);
        let full_left = volume_balance_to_dword(100, -100);
        assert_eq!(full_left & 0xFFFF, 65535);
        assert_eq!((full_left >> 16) & 0xFFFF, 0);
        let full_right = volume_balance_to_dword(100, 100);
        assert_eq!(full_right & 0xFFFF, 0);
        assert_eq!((full_right >> 16) & 0xFFFF, 65535);
        assert_eq!(format_balance_label(0), "Środek (0)");
        assert_eq!(format_balance_label(-50), "Lewy 50%");
        assert_eq!(format_balance_label(40), "Prawy 40%");
    }

    #[test]
    fn test_lang_ini_parse_write_roundtrip() {
        assert_eq!(parse_lang_ini(""), "pl");
        assert_eq!(parse_lang_ini("lang=en\r\n"), "en");
        assert_eq!(parse_lang_ini("  LANG = de-DE \n"), "de");
        assert_eq!(parse_lang_ini("language=\"uk\"\r\n"), "uk");
        assert_eq!(parse_lang_ini("# lang=en\r\nlang=fr\r\n"), "fr");
        assert_eq!(parse_lang_ini("lang=zz\r\n"), "pl");

        for (code, badge, _native) in FERRIS_LANGS {
            let written = write_lang_ini_str("# header\r\nlang=pl\r\n", code);
            assert!(written.contains(&format!("lang={code}")));
            assert!(written.contains("# header"));
            assert_eq!(parse_lang_ini(&written), code);
            assert_eq!(badge.len(), 2);
        }
    }
}
