#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::Path;
use std::ptr::{null, null_mut};

// ── Primitive Win32 types ────────────────────────────────────────────────────

type BOOL = i32;
type BOOLEAN = u8;
type BYTE = u8;
type WORD = u16;
type DWORD = u32;
type ULONG = u32;
type UINT = u32;
type INT = i32;
type LONG = i32;
type LONGLONG = i64;
type HRESULT = i32;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type COLORREF = u32;
type ATOM = u16;
type UINT_PTR = usize;
type DWORD_PTR = usize;

type HWND = *mut c_void;
type HINSTANCE = *mut c_void;
type HMODULE = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HBRUSH = *mut c_void;
type HPEN = *mut c_void;
type HFONT = *mut c_void;
type HGDIOBJ = *mut c_void;
type HBITMAP = *mut c_void;
type HDC = *mut c_void;
type HMENU = *mut c_void;
type HMONITOR = *mut c_void;
type HDROP = *mut c_void;
type LPCWSTR = *const u16;
type LPWSTR = *mut u16;
type LPVOID = *mut c_void;

const FALSE: BOOL = 0;
const TRUE: BOOL = 1;
const S_OK: HRESULT = 0;

// ── Structs ──────────────────────────────────────────────────────────────────

#[repr(C)]
#[derive(Clone, Copy)]
struct GUID {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

// Verified in Windows SDK mfplay.h line 721:
// EXTERN_GUID( MFP_POSITIONTYPE_100NS, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0 );
const MFP_POSITIONTYPE_100NS: GUID = GUID {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0; 8],
};

// Verified in Windows SDK mfplay.h lines 108-115
type MFP_MEDIAPLAYER_STATE = i32;
const MFP_MEDIAPLAYER_STATE_EMPTY: MFP_MEDIAPLAYER_STATE = 0;
const MFP_MEDIAPLAYER_STATE_STOPPED: MFP_MEDIAPLAYER_STATE = 1;
const MFP_MEDIAPLAYER_STATE_PLAYING: MFP_MEDIAPLAYER_STATE = 2;
const MFP_MEDIAPLAYER_STATE_PAUSED: MFP_MEDIAPLAYER_STATE = 3;
const MFP_MEDIAPLAYER_STATE_SHUTDOWN: MFP_MEDIAPLAYER_STATE = 4;

const VT_I8: WORD = 20;

#[repr(C)]
#[derive(Clone, Copy)]
struct PROPVARIANT {
    vt: WORD,
    wReserved1: WORD,
    wReserved2: WORD,
    wReserved3: WORD,
    hVal: LONGLONG,
    _pad: u64,
}

impl PROPVARIANT {
    fn empty() -> Self {
        Self {
            vt: 0,
            wReserved1: 0,
            wReserved2: 0,
            wReserved3: 0,
            hVal: 0,
            _pad: 0,
        }
    }

    fn from_i64(val: i64) -> Self {
        Self {
            vt: VT_I8,
            wReserved1: 0,
            wReserved2: 0,
            wReserved3: 0,
            hVal: val,
            _pad: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SIZE {
    cx: LONG,
    cy: LONG,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MFVideoNormalizedRect {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

// Verified slot-by-slot against Windows SDK 10.0.28000.0\um\mfplay.h lines 329-577
// Total: 39 methods (indices 0..38)
#[repr(C)]
struct IMFPMediaPlayerVtbl {
    /* 0  */ QueryInterface:
        unsafe extern "system" fn(*mut IMFPMediaPlayer, *const GUID, *mut *mut c_void) -> HRESULT,
    /* 1  */ AddRef: unsafe extern "system" fn(*mut IMFPMediaPlayer) -> ULONG,
    /* 2  */ Release: unsafe extern "system" fn(*mut IMFPMediaPlayer) -> ULONG,
    /* 3  */ Play: unsafe extern "system" fn(*mut IMFPMediaPlayer) -> HRESULT,
    /* 4  */ Pause: unsafe extern "system" fn(*mut IMFPMediaPlayer) -> HRESULT,
    /* 5  */ Stop: unsafe extern "system" fn(*mut IMFPMediaPlayer) -> HRESULT,
    /* 6  */ FrameStep: unsafe extern "system" fn(*mut IMFPMediaPlayer) -> HRESULT,
    /* 7  */ SetPosition:
        unsafe extern "system" fn(*mut IMFPMediaPlayer, *const GUID, *const PROPVARIANT) -> HRESULT,
    /* 8  */ GetPosition:
        unsafe extern "system" fn(*mut IMFPMediaPlayer, *const GUID, *mut PROPVARIANT) -> HRESULT,
    /* 9  */ GetDuration:
        unsafe extern "system" fn(*mut IMFPMediaPlayer, *const GUID, *mut PROPVARIANT) -> HRESULT,
    /* 10 */ SetRate: unsafe extern "system" fn(*mut IMFPMediaPlayer, f32) -> HRESULT,
    /* 11 */ GetRate: unsafe extern "system" fn(*mut IMFPMediaPlayer, *mut f32) -> HRESULT,
    /* 12 */ GetSupportedRates:
        unsafe extern "system" fn(*mut IMFPMediaPlayer, BOOL, *mut f32, *mut f32) -> HRESULT,
    /* 13 */ GetState:
        unsafe extern "system" fn(*mut IMFPMediaPlayer, *mut MFP_MEDIAPLAYER_STATE) -> HRESULT,
    /* 14 */ CreateMediaItemFromURL: unsafe extern "system" fn(
        *mut IMFPMediaPlayer,
        LPCWSTR,
        BOOL,
        DWORD_PTR,
        *mut *mut c_void,
    ) -> HRESULT,
    /* 15 */ CreateMediaItemFromObject: unsafe extern "system" fn(
        *mut IMFPMediaPlayer,
        *mut c_void,
        BOOL,
        DWORD_PTR,
        *mut *mut c_void,
    ) -> HRESULT,
    /* 16 */ SetMediaItem: unsafe extern "system" fn(*mut IMFPMediaPlayer, *mut c_void) -> HRESULT,
    /* 17 */ ClearMediaItem: unsafe extern "system" fn(*mut IMFPMediaPlayer) -> HRESULT,
    /* 18 */ GetMediaItem:
        unsafe extern "system" fn(*mut IMFPMediaPlayer, *mut *mut c_void) -> HRESULT,
    /* 19 */ GetVolume: unsafe extern "system" fn(*mut IMFPMediaPlayer, *mut f32) -> HRESULT,
    /* 20 */ SetVolume: unsafe extern "system" fn(*mut IMFPMediaPlayer, f32) -> HRESULT,
    /* 21 */ GetBalance: unsafe extern "system" fn(*mut IMFPMediaPlayer, *mut f32) -> HRESULT,
    /* 22 */ SetBalance: unsafe extern "system" fn(*mut IMFPMediaPlayer, f32) -> HRESULT,
    /* 23 */ GetMute: unsafe extern "system" fn(*mut IMFPMediaPlayer, *mut BOOL) -> HRESULT,
    /* 24 */ SetMute: unsafe extern "system" fn(*mut IMFPMediaPlayer, BOOL) -> HRESULT,
    /* 25 */ GetNativeVideoSize:
        unsafe extern "system" fn(*mut IMFPMediaPlayer, *mut SIZE, *mut SIZE) -> HRESULT,
    /* 26 */ GetIdealVideoSize:
        unsafe extern "system" fn(*mut IMFPMediaPlayer, *mut SIZE, *mut SIZE) -> HRESULT,
    /* 27 */ SetVideoSourceRect:
        unsafe extern "system" fn(*mut IMFPMediaPlayer, *const MFVideoNormalizedRect) -> HRESULT,
    /* 28 */ GetVideoSourceRect:
        unsafe extern "system" fn(*mut IMFPMediaPlayer, *mut MFVideoNormalizedRect) -> HRESULT,
    /* 29 */ SetAspectRatioMode: unsafe extern "system" fn(*mut IMFPMediaPlayer, DWORD) -> HRESULT,
    /* 30 */ GetAspectRatioMode:
        unsafe extern "system" fn(*mut IMFPMediaPlayer, *mut DWORD) -> HRESULT,
    /* 31 */ GetVideoWindow: unsafe extern "system" fn(*mut IMFPMediaPlayer, *mut HWND) -> HRESULT,
    /* 32 */ UpdateVideo: unsafe extern "system" fn(*mut IMFPMediaPlayer) -> HRESULT,
    /* 33 */ SetBorderColor: unsafe extern "system" fn(*mut IMFPMediaPlayer, COLORREF) -> HRESULT,
    /* 34 */ GetBorderColor:
        unsafe extern "system" fn(*mut IMFPMediaPlayer, *mut COLORREF) -> HRESULT,
    /* 35 */ InsertEffect:
        unsafe extern "system" fn(*mut IMFPMediaPlayer, *mut c_void, BOOL) -> HRESULT,
    /* 36 */ RemoveEffect: unsafe extern "system" fn(*mut IMFPMediaPlayer, *mut c_void) -> HRESULT,
    /* 37 */ RemoveAllEffects: unsafe extern "system" fn(*mut IMFPMediaPlayer) -> HRESULT,
    /* 38 */ Shutdown: unsafe extern "system" fn(*mut IMFPMediaPlayer) -> HRESULT,
}

#[repr(C)]
struct IMFPMediaPlayer {
    lpVtbl: *const IMFPMediaPlayerVtbl,
}

// ── Win32 GUI Structs ────────────────────────────────────────────────────────

type WNDPROC = unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT;

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: UINT,
    style: UINT,
    lpfnWndProc: Option<WNDPROC>,
    cbClsExtra: INT,
    cbWndExtra: INT,
    hInstance: HINSTANCE,
    hIcon: HICON,
    hCursor: HCURSOR,
    hbrBackground: HBRUSH,
    lpszMenuName: LPCWSTR,
    lpszClassName: LPCWSTR,
    hIconSm: HICON,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT {
    x: LONG,
    y: LONG,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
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
struct PAINTSTRUCT {
    hdc: HDC,
    fErase: BOOL,
    rcPaint: RECT,
    fRestore: BOOL,
    fIncUpdate: BOOL,
    rgbReserved: [BYTE; 32],
}

#[repr(C)]
struct MONITORINFO {
    cbSize: DWORD,
    rcMonitor: RECT,
    rcWork: RECT,
    dwFlags: DWORD,
}

#[repr(C)]
struct OPENFILENAMEW {
    lStructSize: DWORD,
    hwndOwner: HWND,
    hInstance: HINSTANCE,
    lpstrFilter: LPCWSTR,
    lpstrCustomFilter: LPWSTR,
    nMaxCustFilter: DWORD,
    nFilterIndex: DWORD,
    lpstrFile: LPWSTR,
    nMaxFile: DWORD,
    lpstrFileTitle: LPWSTR,
    nMaxFileTitle: DWORD,
    lpstrInitialDir: LPCWSTR,
    lpstrTitle: LPCWSTR,
    Flags: DWORD,
    nFileOffset: WORD,
    nFileExtension: WORD,
    lpstrDefExt: LPCWSTR,
    lCustData: LPARAM,
    lpfnHook: *mut c_void,
    lpTemplateName: LPCWSTR,
    pvReserved: *mut c_void,
    dwReserved: DWORD,
    FlagsEx: DWORD,
}

// ── Win32 Constants ──────────────────────────────────────────────────────────

const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;
const CS_DBLCLKS: UINT = 0x0008;

const WS_OVERLAPPEDWINDOW: DWORD = 0x00CF_0000;
const WS_POPUP: DWORD = 0x8000_0000;
const WS_CHILD: DWORD = 0x4000_0000;
const WS_VISIBLE: DWORD = 0x1000_0000;
const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
const WS_CLIPSIBLINGS: DWORD = 0x0400_0000;
const WS_EX_ACCEPTFILES: DWORD = 0x0000_0010;

const SW_SHOW: INT = 5;
const SW_HIDE: INT = 0;

const GWL_STYLE: INT = -16;
const GWLP_USERDATA: INT = -21;

const SWP_NOZORDER: UINT = 0x0004;
const SWP_NOACTIVATE: UINT = 0x0010;
const SWP_FRAMECHANGED: UINT = 0x0020;

const MONITOR_DEFAULTTONEAREST: DWORD = 2;

const SM_CXSCREEN: INT = 0;
const SM_CYSCREEN: INT = 1;

const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;

const COINIT_APARTMENTTHREADED: DWORD = 0x2;

const WM_CREATE: UINT = 0x0001;
const WM_DESTROY: UINT = 0x0002;
const WM_SIZE: UINT = 0x0005;
const WM_PAINT: UINT = 0x000F;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_GETMINMAXINFO: UINT = 0x0024;
const WM_KEYDOWN: UINT = 0x0100;
const WM_TIMER: UINT = 0x0113;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_LBUTTONDBLCLK: UINT = 0x0203;
const WM_MOUSEWHEEL: UINT = 0x020A;
const WM_DROPFILES: UINT = 0x0233;
const WM_CLOSE: UINT = 0x0010;
const WM_MOUSELEAVE: UINT = 0x02A3;

const VK_SPACE: WPARAM = 0x20;
const VK_ESCAPE: WPARAM = 0x1B;
const VK_LEFT: WPARAM = 0x25;
const VK_UP: WPARAM = 0x26;
const VK_RIGHT: WPARAM = 0x27;
const VK_DOWN: WPARAM = 0x28;
const VK_CONTROL: INT = 0x11;
const VK_F: WPARAM = 0x46;
const VK_M: WPARAM = 0x4D;
const VK_O: WPARAM = 0x4F;
const VK_F11: WPARAM = 0x7A;

const IDC_ARROW: LPCWSTR = 32512 as LPCWSTR;
const IDC_HAND: LPCWSTR = 32649 as LPCWSTR;

const OFN_FILEMUSTEXIST: DWORD = 0x0000_1000;
const OFN_PATHMUSTEXIST: DWORD = 0x0000_0800;
const OFN_NOCHANGEDIR: DWORD = 0x0000_0008;

const TRANSPARENT: INT = 1;
const DT_LEFT: UINT = 0x0000_0000;
const DT_CENTER: UINT = 0x0000_0001;
const DT_RIGHT: UINT = 0x0000_0002;
const DT_VCENTER: UINT = 0x0000_0004;
const DT_SINGLELINE: UINT = 0x0000_0020;

const FW_NORMAL: INT = 400;
const FW_MEDIUM: INT = 500;
const CLEARTYPE_QUALITY: DWORD = 5;
const DEFAULT_CHARSET: DWORD = 1;
const OUT_DEFAULT_PRECIS: DWORD = 0;
const CLIP_DEFAULT_PRECIS: DWORD = 0;
const DEFAULT_PITCH: DWORD = 0;

const PS_SOLID: INT = 0;
const NULL_PEN: INT = 8;

const TME_LEAVE: DWORD = 0x0000_0002;

#[repr(C)]
struct TRACKMOUSEEVENT {
    cbSize: DWORD,
    dwFlags: DWORD,
    hwndTrack: HWND,
    dwHoverTime: DWORD,
}

#[repr(C)]
struct MINMAXINFO {
    ptReserved: POINT,
    ptMaxSize: POINT,
    ptMaxPosition: POINT,
    ptMinTrackSize: POINT,
    ptMaxTrackSize: POINT,
}

// ── Imports ──────────────────────────────────────────────────────────────────

#[link(name = "mfplay")]
extern "system" {
    fn MFPCreateMediaPlayer(
        pwszURL: LPCWSTR,
        fStartPlayback: BOOL,
        creationOptions: DWORD,
        pCallback: *mut c_void,
        hWnd: HWND,
        ppMediaPlayer: *mut *mut IMFPMediaPlayer,
    ) -> HRESULT;
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(pvReserved: LPVOID, dwCoInit: DWORD) -> HRESULT;
    fn CoUninitialize();
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: *const c_void,
        cbAttribute: DWORD,
    ) -> HRESULT;
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(lpofn: *mut OPENFILENAMEW) -> BOOL;
}

#[link(name = "shell32")]
extern "system" {
    fn DragAcceptFiles(hWnd: HWND, fAccept: BOOL);
    fn DragQueryFileW(hDrop: HDROP, iFile: UINT, lpszFile: LPWSTR, cch: UINT) -> UINT;
    fn DragFinish(hDrop: HDROP);
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: LPCWSTR) -> HMODULE;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
    fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: LPCWSTR,
        lpWindowName: LPCWSTR,
        dwStyle: DWORD,
        X: INT,
        Y: INT,
        nWidth: INT,
        nHeight: INT,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: LPVOID,
    ) -> HWND;
    fn DefWindowProcW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn ShowWindow(hWnd: HWND, nCmdShow: INT) -> BOOL;
    fn UpdateWindow(hWnd: HWND) -> BOOL;
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn PostQuitMessage(nExitCode: INT);
    fn PostMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: LPCWSTR) -> HCURSOR;
    fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn GetWindowRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn SetWindowPos(
        hWnd: HWND,
        hWndInsertAfter: HWND,
        X: INT,
        Y: INT,
        cx: INT,
        cy: INT,
        uFlags: UINT,
    ) -> BOOL;
    fn GetWindowLongPtrW(hWnd: HWND, nIndex: INT) -> isize;
    fn SetWindowLongPtrW(hWnd: HWND, nIndex: INT, dwNewLong: isize) -> isize;
    fn SetWindowTextW(hWnd: HWND, lpString: LPCWSTR) -> BOOL;
    fn GetSystemMetrics(nIndex: INT) -> INT;
    fn MonitorFromWindow(hwnd: HWND, dwFlags: DWORD) -> HMONITOR;
    fn GetMonitorInfoW(hMonitor: HMONITOR, lpmi: *mut MONITORINFO) -> BOOL;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn FillRect(hDC: HDC, lprc: *const RECT, hbr: HBRUSH) -> INT;
    fn DrawTextW(
        hdc: HDC,
        lpchText: LPCWSTR,
        cchText: INT,
        lprc: *mut RECT,
        format: UINT,
    ) -> INT;
    fn SetTimer(hWnd: HWND, nIDEvent: UINT_PTR, uElapse: UINT, lpTimerFunc: *const c_void) -> UINT_PTR;
    fn KillTimer(hWnd: HWND, uIDEvent: UINT_PTR) -> BOOL;
    fn SetCapture(hWnd: HWND) -> HWND;
    fn ReleaseCapture() -> BOOL;
    fn GetKeyState(nVirtKey: INT) -> i16;
    fn SetFocus(hWnd: HWND) -> HWND;
    fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    fn CreatePen(iStyle: INT, cWidth: INT, color: COLORREF) -> HPEN;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn GetStockObject(i: INT) -> HGDIOBJ;
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn CreateCompatibleBitmap(hdc: HDC, cx: INT, cy: INT) -> HBITMAP;
    fn BitBlt(
        hdc: HDC,
        x: INT,
        y: INT,
        cx: INT,
        cy: INT,
        hdcSrc: HDC,
        x1: INT,
        y1: INT,
        rop: DWORD,
    ) -> BOOL;
    fn SetBkMode(hdc: HDC, mode: INT) -> INT;
    fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    fn Polygon(hdc: HDC, apt: *const POINT, cpt: INT) -> BOOL;
    fn RoundRect(
        hdc: HDC,
        left: INT,
        top: INT,
        right: INT,
        bottom: INT,
        width: INT,
        height: INT,
    ) -> BOOL;
    fn Ellipse(hdc: HDC, left: INT, top: INT, right: INT, bottom: INT) -> BOOL;
    fn MoveToEx(hdc: HDC, x: INT, y: INT, lppt: *mut POINT) -> BOOL;
    fn LineTo(hdc: HDC, x: INT, y: INT) -> BOOL;
    fn CreateFontW(
        cHeight: INT,
        cWidth: INT,
        cEscapement: INT,
        cOrientation: INT,
        cWeight: INT,
        bItalic: DWORD,
        bUnderline: DWORD,
        bStrikeOut: DWORD,
        iCharSet: DWORD,
        iOutPrecision: DWORD,
        iClipPrecision: DWORD,
        iQuality: DWORD,
        iPitchAndFamily: DWORD,
        pszFaceName: LPCWSTR,
    ) -> HFONT;
}

// ── Constants & Palette ──────────────────────────────────────────────────────

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const CLR_BG: COLORREF = rgb(0x10, 0x10, 0x12);
const CLR_BAR: COLORREF = rgb(0x16, 0x16, 0x1A);
const CLR_BAR_BORDER: COLORREF = rgb(0x28, 0x28, 0x30);
const CLR_BTN_HOVER: COLORREF = rgb(0x2A, 0x2A, 0x33);
const CLR_TRACK: COLORREF = rgb(0x32, 0x32, 0x3C);
const CLR_ACCENT: COLORREF = rgb(0xF0, 0x6A, 0x30);
const CLR_TEXT: COLORREF = rgb(0xE8, 0xE8, 0xEE);
const CLR_MUTED: COLORREF = rgb(0x90, 0x90, 0x9E);

const BAR_HEIGHT: INT = 44;
const DEFAULT_WIDTH: INT = 1120;
const DEFAULT_HEIGHT: INT = 660;
const TIMER_UPDATE: UINT_PTR = 1;
const SRCCOPY: DWORD = 0x00CC_0020;

const SUPPORTED_EXTS: &[&str] = &["mp4", "mkv", "webm", "avi", "mov", "m4v", "wmv"];

// ── Pure Helpers (unit-tested) ───────────────────────────────────────────────

pub fn format_time_mm_ss(hns: i64) -> String {
    let total_secs = if hns <= 0 { 0 } else { hns / 10_000_000 };
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        format!("{hours:02}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

pub fn is_supported_video_ext(path: &Path) -> bool {
    let Some(ext) = path.extension() else {
        return false;
    };
    let lower = ext.to_string_lossy().to_ascii_lowercase();
    SUPPORTED_EXTS.contains(&lower.as_str())
}

pub fn clamp_volume(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

pub fn ratio_to_hns(ratio: f64, duration_hns: i64) -> i64 {
    if duration_hns <= 0 {
        return 0;
    }
    let r = ratio.clamp(0.0, 1.0);
    (r * duration_hns as f64).round() as i64
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

// ── Control Bar Hit Zones ────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
enum HitZone {
    None,
    PlayPause,
    Seek,
    Mute,
    VolSlider,
    Open,
    Fullscreen,
}

#[derive(Clone, Copy, Default)]
struct BarLayout {
    play_rect: RECT,
    time_rect: RECT,
    seek_rect: RECT,
    mute_rect: RECT,
    vol_slider_rect: RECT,
    vol_rect: RECT,
    open_rect: RECT,
    fs_rect: RECT,
}

impl BarLayout {
    fn compute(w: INT, h: INT) -> Self {
        let btn_w = 34;
        let pad_x = 10;
        let play_rect = RECT {
            left: pad_x,
            top: 4,
            right: pad_x + btn_w,
            bottom: h - 4,
        };
        let time_w = 96;
        let time_rect = RECT {
            left: play_rect.right + 4,
            top: 0,
            right: play_rect.right + 4 + time_w,
            bottom: h,
        };

        let fs_rect = RECT {
            left: (w - pad_x - btn_w).max(0),
            top: 4,
            right: (w - pad_x).max(0),
            bottom: h - 4,
        };
        let open_rect = RECT {
            left: (fs_rect.left - 4 - btn_w).max(0),
            top: 4,
            right: (fs_rect.left - 4).max(0),
            bottom: h - 4,
        };
        let vol_w = 40;
        let vol_rect = RECT {
            left: (open_rect.left - 6 - vol_w).max(0),
            top: 0,
            right: (open_rect.left - 6).max(0),
            bottom: h,
        };
        let vol_slider_w = 80;
        let vol_slider_rect = RECT {
            left: (vol_rect.left - 8 - vol_slider_w).max(0),
            top: 0,
            right: (vol_rect.left - 8).max(0),
            bottom: h,
        };
        let mute_rect = RECT {
            left: (vol_slider_rect.left - 4 - btn_w).max(0),
            top: 4,
            right: (vol_slider_rect.left - 4).max(0),
            bottom: h - 4,
        };
        let seek_left = time_rect.right + 10;
        let seek_right = (mute_rect.left - 12).max(seek_left + 20);
        let seek_rect = RECT {
            left: seek_left,
            top: 0,
            right: seek_right,
            bottom: h,
        };

        Self {
            play_rect,
            time_rect,
            seek_rect,
            mute_rect,
            vol_slider_rect,
            vol_rect,
            open_rect,
            fs_rect,
        }
    }

    fn hit_test(&self, x: INT, y: INT) -> HitZone {
        if pt_in_rect(x, y, &self.play_rect) {
            HitZone::PlayPause
        } else if pt_in_rect(x, y, &self.seek_rect) {
            HitZone::Seek
        } else if pt_in_rect(x, y, &self.vol_slider_rect) {
            HitZone::VolSlider
        } else if pt_in_rect(x, y, &self.mute_rect) || pt_in_rect(x, y, &self.vol_rect) {
            HitZone::Mute
        } else if pt_in_rect(x, y, &self.open_rect) {
            HitZone::Open
        } else if pt_in_rect(x, y, &self.fs_rect) {
            HitZone::Fullscreen
        } else {
            HitZone::None
        }
    }
}

fn pt_in_rect(x: INT, y: INT, r: &RECT) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

// ── Player State ─────────────────────────────────────────────────────────────

struct AppState {
    hwnd_main: HWND,
    hwnd_video: HWND,
    hwnd_bar: HWND,
    player: *mut IMFPMediaPlayer,
    has_media: bool,
    is_playing: bool,
    is_muted: bool,
    volume: f32,
    position_hns: i64,
    duration_hns: i64,
    is_fullscreen: bool,
    saved_style: isize,
    saved_rect: RECT,
    dragging_seek: bool,
    dragging_vol: bool,
    hover_zone: HitZone,
    hover_seek: bool,
    current_title: String,
    font_ui: HFONT,
    font_prompt: HFONT,
    brush_bg: HBRUSH,
    brush_bar: HBRUSH,
}

impl AppState {
    fn new() -> Self {
        let segoe = wide("Segoe UI");
        let font_ui = unsafe {
            CreateFontW(
                -12,
                0,
                0,
                0,
                FW_MEDIUM,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                DEFAULT_PITCH,
                segoe.as_ptr(),
            )
        };
        let font_prompt = unsafe {
            CreateFontW(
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
                segoe.as_ptr(),
            )
        };
        let brush_bg = unsafe { CreateSolidBrush(CLR_BG) };
        let brush_bar = unsafe { CreateSolidBrush(CLR_BAR) };

        Self {
            hwnd_main: null_mut(),
            hwnd_video: null_mut(),
            hwnd_bar: null_mut(),
            player: null_mut(),
            has_media: false,
            is_playing: false,
            is_muted: false,
            volume: 1.0,
            position_hns: 0,
            duration_hns: 0,
            is_fullscreen: false,
            saved_style: WS_OVERLAPPEDWINDOW as isize,
            saved_rect: RECT::default(),
            dragging_seek: false,
            dragging_vol: false,
            hover_zone: HitZone::None,
            hover_seek: false,
            current_title: String::new(),
            font_ui,
            font_prompt,
            brush_bg,
            brush_bar,
        }
    }

    unsafe fn release_player(&mut self) {
        if !self.player.is_null() {
            let vtbl = (*self.player).lpVtbl;
            ((*vtbl).Shutdown)(self.player);
            ((*vtbl).Release)(self.player);
            self.player = null_mut();
        }
        self.has_media = false;
        self.is_playing = false;
        self.position_hns = 0;
        self.duration_hns = 0;
    }

    unsafe fn load_file(&mut self, path: &str) {
        if path.is_empty() {
            return;
        }
        self.release_player();

        let url = wide(path);
        let mut player: *mut IMFPMediaPlayer = null_mut();
        let hr = MFPCreateMediaPlayer(
            url.as_ptr(),
            TRUE, // fStartPlayback
            0,    // creationOptions
            null_mut(),
            self.hwnd_video,
            &mut player,
        );

        if hr == S_OK && !player.is_null() {
            self.player = player;
            self.has_media = true;
            self.is_playing = true;
            let vtbl = (*self.player).lpVtbl;
            ((*vtbl).SetBorderColor)(self.player, CLR_BG);
            ((*vtbl).SetVolume)(self.player, self.volume);
            ((*vtbl).SetMute)(self.player, if self.is_muted { TRUE } else { FALSE });
            ((*vtbl).UpdateVideo)(self.player);

            let fname = Path::new(path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_string());
            self.current_title = fname.clone();
            let title = wide(&format!("{fname} — ferris-play"));
            SetWindowTextW(self.hwnd_main, title.as_ptr());
        } else {
            self.current_title.clear();
            let title = wide(&format!("ferris-play (open failed: 0x{hr:08X})"));
            SetWindowTextW(self.hwnd_main, title.as_ptr());
        }
        self.poll_player();
        InvalidateRect(self.hwnd_video, null(), TRUE);
        InvalidateRect(self.hwnd_bar, null(), FALSE);
    }

    unsafe fn toggle_play_pause(&mut self) {
        if self.player.is_null() {
            self.open_file_dialog();
            return;
        }
        let vtbl = (*self.player).lpVtbl;
        let mut state: MFP_MEDIAPLAYER_STATE = MFP_MEDIAPLAYER_STATE_EMPTY;
        if ((*vtbl).GetState)(self.player, &mut state) == S_OK {
            if state == MFP_MEDIAPLAYER_STATE_PLAYING {
                ((*vtbl).Pause)(self.player);
                self.is_playing = false;
            } else {
                ((*vtbl).Play)(self.player);
                self.is_playing = true;
            }
        }
        InvalidateRect(self.hwnd_bar, null(), FALSE);
    }

    unsafe fn seek_to(&mut self, target_hns: i64) {
        if self.player.is_null() {
            return;
        }
        let clamped = if self.duration_hns > 0 {
            target_hns.clamp(0, self.duration_hns)
        } else {
            target_hns.max(0)
        };
        let pv = PROPVARIANT::from_i64(clamped);
        let vtbl = (*self.player).lpVtbl;
        if ((*vtbl).SetPosition)(self.player, &MFP_POSITIONTYPE_100NS, &pv) == S_OK {
            self.position_hns = clamped;
        }
        InvalidateRect(self.hwnd_bar, null(), FALSE);
    }

    unsafe fn seek_relative(&mut self, delta_secs: i64) {
        if self.player.is_null() {
            return;
        }
        self.seek_to(self.position_hns + delta_secs * 10_000_000);
    }

    unsafe fn set_volume(&mut self, new_vol: f32) {
        self.volume = clamp_volume(new_vol);
        if self.volume > 0.0 && self.is_muted {
            self.is_muted = false;
        }
        if !self.player.is_null() {
            let vtbl = (*self.player).lpVtbl;
            ((*vtbl).SetVolume)(self.player, self.volume);
            ((*vtbl).SetMute)(self.player, if self.is_muted { TRUE } else { FALSE });
        }
        InvalidateRect(self.hwnd_bar, null(), FALSE);
    }

    unsafe fn toggle_mute(&mut self) {
        self.is_muted = !self.is_muted;
        if !self.player.is_null() {
            let vtbl = (*self.player).lpVtbl;
            ((*vtbl).SetMute)(self.player, if self.is_muted { TRUE } else { FALSE });
        }
        InvalidateRect(self.hwnd_bar, null(), FALSE);
    }

    unsafe fn update_video(&mut self) {
        if !self.player.is_null() {
            let vtbl = (*self.player).lpVtbl;
            ((*vtbl).UpdateVideo)(self.player);
        }
    }

    unsafe fn poll_player(&mut self) {
        if self.player.is_null() {
            return;
        }
        let vtbl = (*self.player).lpVtbl;

        let mut state: MFP_MEDIAPLAYER_STATE = MFP_MEDIAPLAYER_STATE_EMPTY;
        if ((*vtbl).GetState)(self.player, &mut state) == S_OK {
            self.is_playing = state == MFP_MEDIAPLAYER_STATE_PLAYING;
        }

        if !self.dragging_seek {
            let mut pos = PROPVARIANT::empty();
            if ((*vtbl).GetPosition)(self.player, &MFP_POSITIONTYPE_100NS, &mut pos) == S_OK
                && pos.vt == VT_I8
            {
                self.position_hns = pos.hVal.max(0);
            }
        }

        let mut dur = PROPVARIANT::empty();
        if ((*vtbl).GetDuration)(self.player, &MFP_POSITIONTYPE_100NS, &mut dur) == S_OK
            && dur.vt == VT_I8
            && dur.hVal > 0
        {
            self.duration_hns = dur.hVal;
        }
    }

    unsafe fn layout_children(&mut self) {
        let mut rc = RECT::default();
        GetClientRect(self.hwnd_main, &mut rc);
        let w = (rc.right - rc.left).max(0);
        let h = (rc.bottom - rc.top).max(0);

        if self.is_fullscreen {
            ShowWindow(self.hwnd_bar, SW_HIDE);
            SetWindowPos(
                self.hwnd_video,
                null_mut(),
                0,
                0,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        } else {
            let video_h = (h - BAR_HEIGHT).max(0);
            SetWindowPos(
                self.hwnd_video,
                null_mut(),
                0,
                0,
                w,
                video_h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            SetWindowPos(
                self.hwnd_bar,
                null_mut(),
                0,
                video_h,
                w,
                BAR_HEIGHT,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            ShowWindow(self.hwnd_bar, SW_SHOW);
        }
        self.update_video();
    }

    unsafe fn toggle_fullscreen(&mut self) {
        if !self.is_fullscreen {
            self.saved_style = GetWindowLongPtrW(self.hwnd_main, GWL_STYLE);
            GetWindowRect(self.hwnd_main, &mut self.saved_rect);

            let mon = MonitorFromWindow(self.hwnd_main, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as DWORD,
                rcMonitor: RECT::default(),
                rcWork: RECT::default(),
                dwFlags: 0,
            };
            if GetMonitorInfoW(mon, &mut mi) != FALSE {
                self.is_fullscreen = true;
                SetWindowLongPtrW(
                    self.hwnd_main,
                    GWL_STYLE,
                    (WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN) as isize,
                );
                SetWindowPos(
                    self.hwnd_main,
                    null_mut(),
                    mi.rcMonitor.left,
                    mi.rcMonitor.top,
                    mi.rcMonitor.right - mi.rcMonitor.left,
                    mi.rcMonitor.bottom - mi.rcMonitor.top,
                    SWP_NOZORDER | SWP_FRAMECHANGED,
                );
                self.layout_children();
            }
        } else {
            self.is_fullscreen = false;
            SetWindowLongPtrW(self.hwnd_main, GWL_STYLE, self.saved_style);
            SetWindowPos(
                self.hwnd_main,
                null_mut(),
                self.saved_rect.left,
                self.saved_rect.top,
                self.saved_rect.right - self.saved_rect.left,
                self.saved_rect.bottom - self.saved_rect.top,
                SWP_NOZORDER | SWP_FRAMECHANGED,
            );
            self.layout_children();
        }
        InvalidateRect(self.hwnd_bar, null(), FALSE);
    }

    unsafe fn open_file_dialog(&mut self) {
        let mut buf: [u16; 1024] = [0; 1024];
        let filter = "Video Files (*.mp4;*.mkv;*.webm;*.avi;*.mov;*.m4v;*.wmv)\0*.mp4;*.mkv;*.webm;*.avi;*.mov;*.m4v;*.wmv\0All Files (*.*)\0*.*\0\0";
        let filter_w: Vec<u16> = filter.encode_utf16().collect();
        let title_w = wide("Open Video — ferris-play");

        let mut ofn: OPENFILENAMEW = zeroed();
        ofn.lStructSize = size_of::<OPENFILENAMEW>() as DWORD;
        ofn.hwndOwner = self.hwnd_main;
        ofn.lpstrFilter = filter_w.as_ptr();
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as DWORD;
        ofn.lpstrTitle = title_w.as_ptr();
        ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

        if GetOpenFileNameW(&mut ofn) != FALSE {
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let path = String::from_utf16_lossy(&buf[..len]);
            self.load_file(&path);
        }
    }

    unsafe fn handle_drop(&mut self, hdrop: HDROP) {
        let mut buf: [u16; 1024] = [0; 1024];
        let len = DragQueryFileW(hdrop, 0, buf.as_mut_ptr(), buf.len() as UINT);
        DragFinish(hdrop);
        if len > 0 {
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            self.load_file(&path);
        }
    }

    unsafe fn handle_key(&mut self, vk: WPARAM) {
        let ctrl_down = (GetKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
        match vk {
            VK_SPACE => self.toggle_play_pause(),
            VK_O if ctrl_down => self.open_file_dialog(),
            VK_F | VK_F11 => self.toggle_fullscreen(),
            VK_M => self.toggle_mute(),
            VK_LEFT => self.seek_relative(-5),
            VK_RIGHT => self.seek_relative(5),
            VK_UP => self.set_volume(self.volume + 0.05),
            VK_DOWN => self.set_volume(self.volume - 0.05),
            VK_ESCAPE => {
                if self.is_fullscreen {
                    self.toggle_fullscreen();
                } else {
                    PostMessageW(self.hwnd_main, WM_CLOSE, 0, 0);
                }
            }
            _ => {}
        }
    }

    unsafe fn handle_wheel(&mut self, wparam: WPARAM) {
        let delta = ((wparam >> 16) as u16) as i16;
        if delta > 0 {
            self.set_volume(self.volume + 0.05);
        } else if delta < 0 {
            self.set_volume(self.volume - 0.05);
        }
    }

    unsafe fn seek_from_bar_x(&mut self, x: INT, width: INT, height: INT) {
        let layout = BarLayout::compute(width, height);
        let span = (layout.seek_rect.right - layout.seek_rect.left).max(1);
        let ratio = (x - layout.seek_rect.left) as f64 / span as f64;
        let target = ratio_to_hns(ratio, self.duration_hns);
        self.seek_to(target);
    }

    unsafe fn paint_bar(&self, hwnd: HWND) {
        let mut ps: PAINTSTRUCT = zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        GetClientRect(hwnd, &mut rc);
        let w = (rc.right - rc.left).max(1);
        let h = (rc.bottom - rc.top).max(1);

        let mem_dc = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, w, h);
        let old_bmp = SelectObject(mem_dc, bmp);

        // Background
        FillRect(mem_dc, &rc, self.brush_bar);

        // Top hairline border
        let border_brush = CreateSolidBrush(CLR_BAR_BORDER);
        let border_rc = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: 1,
        };
        FillRect(mem_dc, &border_rc, border_brush);
        DeleteObject(border_brush);

        let layout = BarLayout::compute(w, h);
        let old_font = SelectObject(mem_dc, self.font_ui);
        SetBkMode(mem_dc, TRANSPARENT);

        let hover_brush = CreateSolidBrush(CLR_BTN_HOVER);
        let accent_brush = CreateSolidBrush(CLR_ACCENT);
        let track_brush = CreateSolidBrush(CLR_TRACK);
        let text_brush = CreateSolidBrush(CLR_TEXT);
        let muted_brush = CreateSolidBrush(CLR_MUTED);
        let null_pen = GetStockObject(NULL_PEN);
        let old_pen = SelectObject(mem_dc, null_pen);

        // 1. Play / Pause button
        if self.hover_zone == HitZone::PlayPause {
            SelectObject(mem_dc, hover_brush);
            RoundRect(
                mem_dc,
                layout.play_rect.left,
                layout.play_rect.top,
                layout.play_rect.right,
                layout.play_rect.bottom,
                6,
                6,
            );
        }
        let cx = (layout.play_rect.left + layout.play_rect.right) / 2;
        let cy = (layout.play_rect.top + layout.play_rect.bottom) / 2;
        SelectObject(mem_dc, text_brush);
        if self.is_playing {
            let b1 = RECT {
                left: cx - 5,
                top: cy - 6,
                right: cx - 2,
                bottom: cy + 6,
            };
            let b2 = RECT {
                left: cx + 2,
                top: cy - 6,
                right: cx + 5,
                bottom: cy + 6,
            };
            FillRect(mem_dc, &b1, text_brush);
            FillRect(mem_dc, &b2, text_brush);
        } else {
            let pts = [
                POINT { x: cx - 4, y: cy - 7 },
                POINT { x: cx + 6, y: cy },
                POINT { x: cx - 4, y: cy + 7 },
            ];
            Polygon(mem_dc, pts.as_ptr(), 3);
        }

        // 2. Time label MM:SS / MM:SS
        let time_str = format!(
            "{} / {}",
            format_time_mm_ss(self.position_hns),
            format_time_mm_ss(self.duration_hns)
        );
        let time_w = wide(&time_str);
        let mut tr = layout.time_rect;
        SetTextColor(mem_dc, CLR_MUTED);
        DrawTextW(
            mem_dc,
            time_w.as_ptr(),
            -1,
            &mut tr,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // 3. Seek bar
        let track_h = if self.hover_seek || self.dragging_seek {
            6
        } else {
            4
        };
        let track_top = (h - track_h) / 2;
        let track_rc = RECT {
            left: layout.seek_rect.left,
            top: track_top,
            right: layout.seek_rect.right,
            bottom: track_top + track_h,
        };
        SelectObject(mem_dc, track_brush);
        RoundRect(
            mem_dc,
            track_rc.left,
            track_rc.top,
            track_rc.right,
            track_rc.bottom,
            track_h,
            track_h,
        );

        let ratio = if self.duration_hns > 0 {
            (self.position_hns as f64 / self.duration_hns as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let span = (track_rc.right - track_rc.left).max(0);
        let fill_x = track_rc.left + (span as f64 * ratio).round() as INT;
        if fill_x > track_rc.left {
            SelectObject(mem_dc, accent_brush);
            RoundRect(
                mem_dc,
                track_rc.left,
                track_rc.top,
                fill_x,
                track_rc.bottom,
                track_h,
                track_h,
            );
        }
        if self.has_media && (self.hover_seek || self.dragging_seek) {
            let r = 6;
            SelectObject(mem_dc, text_brush);
            Ellipse(mem_dc, fill_x - r, h / 2 - r, fill_x + r, h / 2 + r);
        }

        // 4. Mute button + Volume %
        if self.hover_zone == HitZone::Mute {
            SelectObject(mem_dc, hover_brush);
            RoundRect(
                mem_dc,
                layout.mute_rect.left,
                layout.mute_rect.top,
                layout.mute_rect.right,
                layout.mute_rect.bottom,
                6,
                6,
            );
        }
        let mx = (layout.mute_rect.left + layout.mute_rect.right) / 2;
        let my = (layout.mute_rect.top + layout.mute_rect.bottom) / 2;
        SelectObject(mem_dc, if self.is_muted { muted_brush } else { text_brush });
        let spk = [
            POINT { x: mx - 6, y: my - 3 },
            POINT { x: mx - 3, y: my - 3 },
            POINT { x: mx + 1, y: my - 6 },
            POINT { x: mx + 1, y: my + 6 },
            POINT { x: mx - 3, y: my + 3 },
            POINT { x: mx - 6, y: my + 3 },
        ];
        Polygon(mem_dc, spk.as_ptr(), spk.len() as INT);
        let pen_col = if self.is_muted { CLR_ACCENT } else { CLR_TEXT };
        let pen = CreatePen(PS_SOLID, 1, pen_col);
        SelectObject(mem_dc, pen);
        if self.is_muted {
            MoveToEx(mem_dc, mx + 3, my - 3, null_mut());
            LineTo(mem_dc, mx + 8, my + 3);
            MoveToEx(mem_dc, mx + 8, my - 3, null_mut());
            LineTo(mem_dc, mx + 3, my + 3);
        } else {
            MoveToEx(mem_dc, mx + 4, my - 3, null_mut());
            LineTo(mem_dc, mx + 5, my);
            LineTo(mem_dc, mx + 4, my + 3);
        }
        SelectObject(mem_dc, null_pen);
        DeleteObject(pen);

        // Draw clickable/draggable volume slider
        let vs = layout.vol_slider_rect;
        let vs_cy = (vs.top + vs.bottom) / 2;
        let vs_h = 4;
        SelectObject(mem_dc, track_brush);
        RoundRect(mem_dc, vs.left, vs_cy - vs_h / 2, vs.right, vs_cy + vs_h / 2, 4, 4);
        let eff_vol = if self.is_muted { 0.0 } else { self.volume.clamp(0.0, 1.0) };
        let fill_right = vs.left + ((vs.right - vs.left) as f32 * eff_vol).round() as INT;
        if fill_right > vs.left {
            SelectObject(mem_dc, accent_brush);
            RoundRect(mem_dc, vs.left, vs_cy - vs_h / 2, fill_right, vs_cy + vs_h / 2, 4, 4);
        }
        let vr_knob = if self.hover_zone == HitZone::VolSlider || self.dragging_vol { 6 } else { 4 };
        SelectObject(mem_dc, text_brush);
        Ellipse(mem_dc, fill_right - vr_knob, vs_cy - vr_knob, fill_right + vr_knob, vs_cy + vr_knob);

        let vol_pct = if self.is_muted {
            "0%".to_string()
        } else {
            format!("{}%", (self.volume * 100.0).round() as INT)
        };
        let vol_w = wide(&vol_pct);
        let mut vr = layout.vol_rect;
        SetTextColor(mem_dc, CLR_MUTED);
        DrawTextW(
            mem_dc,
            vol_w.as_ptr(),
            -1,
            &mut vr,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        // 5. Open button
        if self.hover_zone == HitZone::Open {
            SelectObject(mem_dc, hover_brush);
            RoundRect(
                mem_dc,
                layout.open_rect.left,
                layout.open_rect.top,
                layout.open_rect.right,
                layout.open_rect.bottom,
                6,
                6,
            );
        }
        let open_w = wide("...");
        let mut or = layout.open_rect;
        SetTextColor(mem_dc, CLR_TEXT);
        DrawTextW(
            mem_dc,
            open_w.as_ptr(),
            -1,
            &mut or,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // 6. Fullscreen button
        if self.hover_zone == HitZone::Fullscreen {
            SelectObject(mem_dc, hover_brush);
            RoundRect(
                mem_dc,
                layout.fs_rect.left,
                layout.fs_rect.top,
                layout.fs_rect.right,
                layout.fs_rect.bottom,
                6,
                6,
            );
        }
        let fx = (layout.fs_rect.left + layout.fs_rect.right) / 2;
        let fy = (layout.fs_rect.top + layout.fs_rect.bottom) / 2;
        let fpen = CreatePen(PS_SOLID, 2, CLR_TEXT);
        SelectObject(mem_dc, fpen);
        let d = 5;
        let arm = 3;
        // Top-left
        MoveToEx(mem_dc, fx - d, fy - d + arm, null_mut());
        LineTo(mem_dc, fx - d, fy - d);
        LineTo(mem_dc, fx - d + arm, fy - d);
        // Top-right
        MoveToEx(mem_dc, fx + d - arm, fy - d, null_mut());
        LineTo(mem_dc, fx + d, fy - d);
        LineTo(mem_dc, fx + d, fy - d + arm);
        // Bottom-left
        MoveToEx(mem_dc, fx - d, fy + d - arm, null_mut());
        LineTo(mem_dc, fx - d, fy + d);
        LineTo(mem_dc, fx - d + arm, fy + d);
        // Bottom-right
        MoveToEx(mem_dc, fx + d - arm, fy + d, null_mut());
        LineTo(mem_dc, fx + d, fy + d);
        LineTo(mem_dc, fx + d, fy + d - arm);
        SelectObject(mem_dc, old_pen);
        DeleteObject(fpen);

        DeleteObject(hover_brush);
        DeleteObject(accent_brush);
        DeleteObject(track_brush);
        DeleteObject(text_brush);
        DeleteObject(muted_brush);
        SelectObject(mem_dc, old_font);

        BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        DeleteObject(bmp);
        DeleteDC(mem_dc);
        EndPaint(hwnd, &ps);
    }

    unsafe fn paint_video_bg(&mut self, hwnd: HWND) {
        let mut ps: PAINTSTRUCT = zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        if self.has_media && !self.player.is_null() {
            self.update_video();
        } else {
            let mut rc = RECT::default();
            GetClientRect(hwnd, &mut rc);
            FillRect(hdc, &rc, self.brush_bg);
            let old_font = SelectObject(hdc, self.font_prompt);
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, CLR_MUTED);
            let msg = wide("Drop a video file here or press Ctrl+O");
            DrawTextW(
                hdc,
                msg.as_ptr(),
                -1,
                &mut rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            SelectObject(hdc, old_font);
        }
        EndPaint(hwnd, &ps);
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        unsafe {
            self.release_player();
            if !self.font_ui.is_null() {
                DeleteObject(self.font_ui);
            }
            if !self.font_prompt.is_null() {
                DeleteObject(self.font_prompt);
            }
            if !self.brush_bg.is_null() {
                DeleteObject(self.brush_bg);
            }
            if !self.brush_bar.is_null() {
                DeleteObject(self.brush_bar);
            }
        }
    }
}

// ── Helpers to access AppState ───────────────────────────────────────────────

unsafe fn get_state<'a>(hwnd: HWND) -> Option<&'a mut AppState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

fn lo_i16(lp: LPARAM) -> INT {
    (lp & 0xFFFF) as i16 as INT
}

fn hi_i16(lp: LPARAM) -> INT {
    ((lp >> 16) & 0xFFFF) as i16 as INT
}

// ── Window Procedures ────────────────────────────────────────────────────────

unsafe extern "system" fn main_wndproc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let dark: i32 = 1;
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const i32 as *const c_void,
                size_of::<i32>() as DWORD,
            );
            DragAcceptFiles(hwnd, TRUE);
            SetTimer(hwnd, TIMER_UPDATE, 100, null());
            0
        }
        WM_GETMINMAXINFO => {
            let mmi = &mut *(lparam as *mut MINMAXINFO);
            mmi.ptMinTrackSize.x = 480;
            mmi.ptMinTrackSize.y = 300;
            0
        }
        WM_SIZE => {
            if let Some(st) = get_state(hwnd) {
                st.layout_children();
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_UPDATE {
                if let Some(st) = get_state(hwnd) {
                    st.poll_player();
                    InvalidateRect(st.hwnd_bar, null(), FALSE);
                }
            }
            0
        }
        WM_KEYDOWN => {
            if let Some(st) = get_state(hwnd) {
                st.handle_key(wparam);
            }
            0
        }
        WM_MOUSEWHEEL => {
            if let Some(st) = get_state(hwnd) {
                st.handle_wheel(wparam);
            }
            0
        }
        WM_DROPFILES => {
            if let Some(st) = get_state(hwnd) {
                st.handle_drop(wparam as HDROP);
            }
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_UPDATE);
            if let Some(st) = get_state(hwnd) {
                st.release_player();
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn video_wndproc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            if let Some(st) = get_state(hwnd) {
                st.paint_video_bg(hwnd);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_SIZE => {
            if let Some(st) = get_state(hwnd) {
                st.update_video();
            }
            0
        }
        WM_LBUTTONDOWN => {
            if let Some(st) = get_state(hwnd) {
                SetFocus(st.hwnd_main);
            }
            0
        }
        WM_LBUTTONDBLCLK => {
            if let Some(st) = get_state(hwnd) {
                st.toggle_fullscreen();
            }
            0
        }
        WM_MOUSEWHEEL => {
            if let Some(st) = get_state(hwnd) {
                st.handle_wheel(wparam);
            }
            0
        }
        WM_KEYDOWN => {
            if let Some(st) = get_state(hwnd) {
                st.handle_key(wparam);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn bar_wndproc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            if let Some(st) = get_state(hwnd) {
                st.paint_bar(hwnd);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            if let Some(st) = get_state(hwnd) {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as DWORD,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);

                let mut rc = RECT::default();
                GetClientRect(hwnd, &mut rc);
                let x = lo_i16(lparam);
                let y = hi_i16(lparam);
                let layout = BarLayout::compute(rc.right - rc.left, rc.bottom - rc.top);
                let zone = layout.hit_test(x, y);
                let new_hover_seek = zone == HitZone::Seek;
                let changed = zone != st.hover_zone || new_hover_seek != st.hover_seek;
                st.hover_zone = zone;
                st.hover_seek = new_hover_seek;

                if zone != HitZone::None {
                    SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                } else {
                    SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
                }

                if st.dragging_seek {
                    st.seek_from_bar_x(x, rc.right - rc.left, rc.bottom - rc.top);
                } else if st.dragging_vol {
                    let lay = BarLayout::compute(rc.right - rc.left, rc.bottom - rc.top);
                    let w = (lay.vol_slider_rect.right - lay.vol_slider_rect.left).max(1) as f32;
                    st.set_volume((x - lay.vol_slider_rect.left) as f32 / w);
                } else if changed {
                    InvalidateRect(hwnd, null(), FALSE);
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Some(st) = get_state(hwnd) {
                st.hover_zone = HitZone::None;
                st.hover_seek = false;
                InvalidateRect(hwnd, null(), FALSE);
            }
            0
        }
        WM_LBUTTONDOWN => {
            if let Some(st) = get_state(hwnd) {
                let mut rc = RECT::default();
                GetClientRect(hwnd, &mut rc);
                let x = lo_i16(lparam);
                let y = hi_i16(lparam);
                let layout = BarLayout::compute(rc.right - rc.left, rc.bottom - rc.top);
                match layout.hit_test(x, y) {
                    HitZone::PlayPause => st.toggle_play_pause(),
                    HitZone::Seek => {
                        st.dragging_seek = true;
                        SetCapture(hwnd);
                        st.seek_from_bar_x(x, rc.right - rc.left, rc.bottom - rc.top);
                    }
                    HitZone::VolSlider => {
                        st.dragging_vol = true;
                        SetCapture(hwnd);
                        let lay = BarLayout::compute(rc.right - rc.left, rc.bottom - rc.top);
                        let w = (lay.vol_slider_rect.right - lay.vol_slider_rect.left).max(1) as f32;
                        st.set_volume((x - lay.vol_slider_rect.left) as f32 / w);
                    }
                    HitZone::Mute => st.toggle_mute(),
                    HitZone::Open => st.open_file_dialog(),
                    HitZone::Fullscreen => st.toggle_fullscreen(),
                    HitZone::None => {}
                }
                SetFocus(st.hwnd_main);
            }
            0
        }
        WM_LBUTTONUP => {
            if let Some(st) = get_state(hwnd) {
                if st.dragging_seek || st.dragging_vol {
                    st.dragging_seek = false;
                    st.dragging_vol = false;
                    ReleaseCapture();
                    InvalidateRect(hwnd, null(), FALSE);
                }
            }
            0
        }
        WM_MOUSEWHEEL => {
            if let Some(st) = get_state(hwnd) {
                st.handle_wheel(wparam);
            }
            0
        }
        WM_KEYDOWN => {
            if let Some(st) = get_state(hwnd) {
                st.handle_key(wparam);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ── Entry Point ──────────────────────────────────────────────────────────────

fn main() {
    let initial_file = std::env::args().nth(1);

    unsafe {
        let _ = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED);

        let hinstance = GetModuleHandleW(null());
        let cls_main = wide("FerrisPlayMain");
        let cls_video = wide("FerrisPlayVideo");
        let cls_bar = wide("FerrisPlayBar");
        let title = wide("ferris-play");

        let bg_brush = CreateSolidBrush(CLR_BG);

        let wc_main = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(main_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: bg_brush,
            lpszMenuName: null(),
            lpszClassName: cls_main.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc_main);

        let wc_video = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(video_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: bg_brush,
            lpszMenuName: null(),
            lpszClassName: cls_video.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc_video);

        let wc_bar = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(bar_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls_bar.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc_bar);

        let sx = GetSystemMetrics(SM_CXSCREEN);
        let sy = GetSystemMetrics(SM_CYSCREEN);
        let x = ((sx - DEFAULT_WIDTH) / 2).max(0);
        let y = ((sy - DEFAULT_HEIGHT) / 2).max(0);

        let mut state = Box::new(AppState::new());
        let state_ptr: *mut AppState = &mut *state;

        let hwnd_main = CreateWindowExW(
            WS_EX_ACCEPTFILES,
            cls_main.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            x,
            y,
            DEFAULT_WIDTH,
            DEFAULT_HEIGHT,
            null_mut(),
            null_mut(),
            hinstance,
            null_mut(),
        );
        if hwnd_main.is_null() {
            DeleteObject(bg_brush);
            CoUninitialize();
            return;
        }
        state.hwnd_main = hwnd_main;
        SetWindowLongPtrW(hwnd_main, GWLP_USERDATA, state_ptr as isize);

        let hwnd_video = CreateWindowExW(
            0,
            cls_video.as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
            0,
            0,
            DEFAULT_WIDTH,
            DEFAULT_HEIGHT - BAR_HEIGHT,
            hwnd_main,
            null_mut(),
            hinstance,
            null_mut(),
        );
        state.hwnd_video = hwnd_video;
        SetWindowLongPtrW(hwnd_video, GWLP_USERDATA, state_ptr as isize);

        let hwnd_bar = CreateWindowExW(
            0,
            cls_bar.as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
            0,
            DEFAULT_HEIGHT - BAR_HEIGHT,
            DEFAULT_WIDTH,
            BAR_HEIGHT,
            hwnd_main,
            null_mut(),
            hinstance,
            null_mut(),
        );
        state.hwnd_bar = hwnd_bar;
        SetWindowLongPtrW(hwnd_bar, GWLP_USERDATA, state_ptr as isize);

        state.layout_children();
        ShowWindow(hwnd_main, SW_SHOW);
        UpdateWindow(hwnd_main);

        if let Some(ref path) = initial_file {
            state.load_file(path);
        }

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        // Clean teardown before CoUninitialize
        state.release_player();
        drop(state);
        DeleteObject(bg_brush);
        CoUninitialize();
    }
}

// ── Unit Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_time_mm_ss() {
        assert_eq!(format_time_mm_ss(0), "00:00");
        assert_eq!(format_time_mm_ss(-50_000_000), "00:00");
        assert_eq!(format_time_mm_ss(9 * 10_000_000), "00:09");
        assert_eq!(format_time_mm_ss(65 * 10_000_000), "01:05");
        assert_eq!(format_time_mm_ss(3661 * 10_000_000), "01:01:01");
    }

    #[test]
    fn test_is_supported_video_ext() {
        for name in [
            "clip.mp4",
            "movie.MKV",
            "demo.WebM",
            "old.avi",
            "cam.MOV",
            "show.m4v",
            "legacy.wmv",
        ] {
            assert!(
                is_supported_video_ext(Path::new(name)),
                "expected supported: {name}"
            );
        }
        for name in ["photo.png", "doc.txt", "song.mp3", "setup.exe", "README"] {
            assert!(
                !is_supported_video_ext(Path::new(name)),
                "expected unsupported: {name}"
            );
        }
    }

    #[test]
    fn test_volume_and_seek_helpers() {
        assert_eq!(clamp_volume(-0.2), 0.0);
        assert_eq!(clamp_volume(0.5), 0.5);
        assert_eq!(clamp_volume(1.8), 1.0);
        assert_eq!(ratio_to_hns(0.5, 100_000_000), 50_000_000);
        assert_eq!(ratio_to_hns(2.0, 100_000_000), 100_000_000);
        assert_eq!(ratio_to_hns(-0.5, 100_000_000), 0);
        assert_eq!(ratio_to_hns(0.5, 0), 0);
    }

    #[test]
    fn test_propvariant_layout() {
        assert_eq!(size_of::<PROPVARIANT>(), 24);
        let pv = PROPVARIANT::from_i64(123456);
        assert_eq!(pv.vt, VT_I8);
        assert_eq!(pv.hVal, 123456);
    }
}
