#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(non_snake_case, non_camel_case_types, dead_code, clippy::upper_case_acronyms)]

use std::ffi::OsStr;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr::{null, null_mut};

// ---------------------------------------------------------------------------
// Win32 types & constants
// ---------------------------------------------------------------------------

type BOOL = i32;
type BYTE = u8;
type WORD = u16;
type DWORD = u32;
type UINT = u32;
type INT = i32;
type LONG = i32;
type ULONG_PTR = usize;
type LONG_PTR = isize;
type UINT_PTR = usize;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type ATOM = u16;
type COLORREF = u32;
type HANDLE = *mut core::ffi::c_void;
type HWND = HANDLE;
type HINSTANCE = HANDLE;
type HMODULE = HANDLE;
type HMENU = HANDLE;
type HDC = HANDLE;
type HBITMAP = HANDLE;
type HGDIOBJ = HANDLE;
type HBRUSH = HANDLE;
type HPEN = HANDLE;
type HFONT = HANDLE;
type HICON = HANDLE;
type HCURSOR = HANDLE;
type HRGN = HANDLE;
type HWAVEOUT = HANDLE;
type LPCWSTR = *const u16;

type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;
const CS_DROPSHADOW: UINT = 0x0002_0000;

const WS_POPUP: DWORD = 0x8000_0000;
const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
const WS_EX_TOPMOST: DWORD = 0x0000_0008;
const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;

const SW_SHOW: INT = 5;

const WM_CREATE: UINT = 0x0001;
const WM_DESTROY: UINT = 0x0002;
const WM_SIZE: UINT = 0x0005;
const WM_ACTIVATE: UINT = 0x0006;
const WM_PAINT: UINT = 0x000F;
const WM_CLOSE: UINT = 0x0010;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_SETCURSOR: UINT = 0x0020;
const WM_KEYDOWN: UINT = 0x0100;
const WM_TIMER: UINT = 0x0113;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_MOUSEWHEEL: UINT = 0x020A;
const WM_MOUSELEAVE: UINT = 0x02A3;

const WA_INACTIVE: u16 = 0;
const VK_ESCAPE: usize = 0x1B;
const VK_MEDIA_NEXT: BYTE = 0xB0;
const VK_MEDIA_PREV: BYTE = 0xB1;
const VK_MEDIA_PLAY_PAUSE: BYTE = 0xB3;
const KEYEVENTF_EXTENDEDKEY: DWORD = 0x0001;
const KEYEVENTF_KEYUP: DWORD = 0x0002;

const IDC_ARROW: LPCWSTR = 32512 as LPCWSTR;
const IDC_HAND: LPCWSTR = 32649 as LPCWSTR;

const SPI_GETWORKAREA: UINT = 0x0030;
const TME_LEAVE: DWORD = 0x0000_0002;

const SRCCOPY: DWORD = 0x00CC_0020;
const TRANSPARENT: INT = 1;
const PS_SOLID: INT = 0;
const NULL_BRUSH: INT = 5;
const NULL_PEN: INT = 8;
const CLEARTYPE_QUALITY: DWORD = 5;
const FW_NORMAL: INT = 400;
const FW_MEDIUM: INT = 500;
const FW_SEMIBOLD: INT = 600;
const FW_BOLD: INT = 700;
const DEFAULT_CHARSET: DWORD = 1;
const OUT_TT_PRECIS: DWORD = 4;
const CLIP_DEFAULT_PRECIS: DWORD = 0;
const DEFAULT_PITCH: DWORD = 0;
const FF_DONTCARE: DWORD = 0;

const DT_LEFT: UINT = 0x0000;
const DT_CENTER: UINT = 0x0001;
const DT_RIGHT: UINT = 0x0002;
const DT_VCENTER: UINT = 0x0004;
const DT_SINGLELINE: UINT = 0x0020;
const DT_NOPREFIX: UINT = 0x0800;
const DT_END_ELLIPSIS: UINT = 0x8000;

const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
const DWMWA_BORDER_COLOR: DWORD = 34;
const DWMWCP_ROUND: DWORD = 2;

const GWLP_USERDATA: INT = -21;
const TIMER_REFRESH: UINT_PTR = 1;
const WAVE_MAPPER: UINT = 0xFFFF_FFFF;
const MMSYSERR_NOERROR: UINT = 0;
const HTCLIENT: LRESULT = 1;

// ---------------------------------------------------------------------------
// Win32 structs
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Copy, Clone, Default, Debug, PartialEq, Eq)]
struct RECT {
    left: LONG,
    top: LONG,
    right: LONG,
    bottom: LONG,
}

impl RECT {
    const fn new(left: LONG, top: LONG, right: LONG, bottom: LONG) -> Self {
        Self { left, top, right, bottom }
    }

    const fn contains(&self, x: LONG, y: LONG) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct POINT {
    x: LONG,
    y: LONG,
}

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: UINT,
    style: UINT,
    lpfnWndProc: WNDPROC,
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
struct TRACKMOUSEEVENT {
    cbSize: DWORD,
    dwFlags: DWORD,
    hwndTrack: HWND,
    dwHoverTime: DWORD,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct WAVEOUTCAPSW {
    wMid: WORD,
    wPid: WORD,
    vDriverVersion: DWORD,
    szPname: [u16; 32],
    dwFormats: DWORD,
    wChannels: WORD,
    wReserved1: WORD,
    dwSupport: DWORD,
}

// ---------------------------------------------------------------------------
// Win32 FFI
// ---------------------------------------------------------------------------

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpWndClass: *const WNDCLASSEXW) -> ATOM;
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
        lpParam: *mut core::ffi::c_void,
    ) -> HWND;
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn ShowWindow(hWnd: HWND, nCmdShow: INT) -> BOOL;
    fn UpdateWindow(hWnd: HWND) -> BOOL;
    fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    fn DefWindowProcW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn PostQuitMessage(nExitCode: INT);
    fn PostMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    fn FindWindowW(lpClassName: LPCWSTR, lpWindowName: LPCWSTR) -> HWND;
    fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn GetDC(hWnd: HWND) -> HDC;
    fn ReleaseDC(hWnd: HWND, hDC: HDC) -> INT;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn FillRect(hDC: HDC, lprc: *const RECT, hbr: HBRUSH) -> INT;
    fn DrawTextW(hDC: HDC, lpchText: LPCWSTR, cchText: INT, lprc: *mut RECT, format: UINT) -> INT;
    fn SetWindowLongPtrW(hWnd: HWND, nIndex: INT, dwNewLong: LONG_PTR) -> LONG_PTR;
    fn GetWindowLongPtrW(hWnd: HWND, nIndex: INT) -> LONG_PTR;
    fn SetWindowRgn(hWnd: HWND, hRgn: HRGN, bRedraw: BOOL) -> INT;
    fn SetCapture(hWnd: HWND) -> HWND;
    fn ReleaseCapture() -> BOOL;
    fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    fn SetTimer(hWnd: HWND, nIDEvent: UINT_PTR, uElapse: UINT, lpTimerFunc: *const core::ffi::c_void) -> UINT_PTR;
    fn KillTimer(hWnd: HWND, uIDEvent: UINT_PTR) -> BOOL;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: LPCWSTR) -> HCURSOR;
    fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    fn SystemParametersInfoW(uiAction: UINT, uiParam: UINT, pvParam: *mut core::ffi::c_void, fWinIni: UINT) -> BOOL;
    fn SetProcessDPIAware() -> BOOL;
    fn keybd_event(bVk: BYTE, bScan: BYTE, dwFlags: DWORD, dwExtraInfo: ULONG_PTR);
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn CreateCompatibleBitmap(hdc: HDC, cx: INT, cy: INT) -> HBITMAP;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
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
    fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    fn CreatePen(iStyle: INT, cWidth: INT, color: COLORREF) -> HPEN;
    fn GetStockObject(i: INT) -> HGDIOBJ;
    fn RoundRect(hdc: HDC, left: INT, top: INT, right: INT, bottom: INT, width: INT, height: INT) -> BOOL;
    fn Ellipse(hdc: HDC, left: INT, top: INT, right: INT, bottom: INT) -> BOOL;
    fn CreateRoundRectRgn(x1: INT, y1: INT, x2: INT, y2: INT, w: INT, h: INT) -> HRGN;
    fn SetBkMode(hdc: HDC, mode: INT) -> INT;
    fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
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

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: *const core::ffi::c_void,
        cbAttribute: DWORD,
    ) -> LONG;
}

#[link(name = "winmm")]
extern "system" {
    fn waveOutGetVolume(hwo: HWAVEOUT, pdwVolume: *mut DWORD) -> UINT;
    fn waveOutSetVolume(hwo: HWAVEOUT, dwVolume: DWORD) -> UINT;
    fn waveOutGetDevCapsW(uDeviceID: UINT_PTR, pwoc: *mut WAVEOUTCAPSW, cbwoc: UINT) -> UINT;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: HWND,
        lpOperation: LPCWSTR,
        lpFile: LPCWSTR,
        lpParameters: LPCWSTR,
        lpDirectory: LPCWSTR,
        nShowCmd: INT,
    ) -> HINSTANCE;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: LPCWSTR) -> HMODULE;
}

// ---------------------------------------------------------------------------
// Palette (Fluent 2 Dark + Ferris Rust #E05A2B)
// ---------------------------------------------------------------------------

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const COL_BG: COLORREF = rgb(0x19, 0x19, 0x19);
const COL_CARD: COLORREF = rgb(0x25, 0x25, 0x25);
const COL_CARD_HOVER: COLORREF = rgb(0x33, 0x33, 0x33);
const COL_CARD_PRESSED: COLORREF = rgb(0x1E, 0x1E, 0x1E);
const COL_BORDER: COLORREF = rgb(0x33, 0x33, 0x33);
const COL_TRACK: COLORREF = rgb(0x38, 0x38, 0x38);
const COL_MUTED_FILL: COLORREF = rgb(0x5A, 0x62, 0x6C);
const COL_ACCENT: COLORREF = rgb(0xE0, 0x5A, 0x2B);
const COL_ACCENT_HOVER: COLORREF = rgb(0xEC, 0x6A, 0x3C);
const COL_ACCENT_TINT: COLORREF = rgb(0x3B, 0x23, 0x1B);
const COL_ACCENT_TINT_HOVER: COLORREF = rgb(0x4C, 0x2B, 0x1F);
const COL_ACCENT_TINT_BORDER: COLORREF = rgb(0x78, 0x3A, 0x24);
const COL_TEXT: COLORREF = rgb(0xF3, 0xF5, 0xF8);
const COL_TEXT_SUB: COLORREF = rgb(0xA6, 0xAE, 0xB8);
const COL_WHITE: COLORREF = rgb(0xFF, 0xFF, 0xFF);

// Segoe Fluent Icons
const GLYPH_CLOSE: &str = "\u{E711}";
const GLYPH_MUTE: &str = "\u{E74F}";
const GLYPH_VOL0: &str = "\u{E992}";
const GLYPH_VOL1: &str = "\u{E993}";
const GLYPH_VOL2: &str = "\u{E994}";
const GLYPH_VOL3: &str = "\u{E995}";
const GLYPH_DEVICE: &str = "\u{E7F5}";
const GLYPH_CHEVRON: &str = "\u{E76C}";
const GLYPH_PREV: &str = "\u{E892}";
const GLYPH_PLAY_PAUSE: &str = "\u{E768} \u{E769}";
const GLYPH_NEXT: &str = "\u{E893}";
const GLYPH_MIXER: &str = "\u{E9E9}";
const GLYPH_SETTINGS: &str = "\u{E713}";

// ---------------------------------------------------------------------------
// Layout & Hit-testing (pure, testable)
// ---------------------------------------------------------------------------

const WIN_W: i32 = 348;
const WIN_H: i32 = 312;
const PAD: i32 = 16;
const CORNER_R: i32 = 12;
const PRESETS: [u32; 4] = [25, 50, 75, 100];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum HitZone {
    None,
    CloseBtn,
    DeviceBadge,
    MuteBtn,
    VolumeSlider,
    Preset(usize),
    MediaPrev,
    MediaPlayPause,
    MediaNext,
    MixerBtn,
    SettingsBtn,
}

struct Layout {
    header_pip: RECT,
    header_title: RECT,
    header_sub: RECT,
    percent_text: RECT,
    close_btn: RECT,
    device_card: RECT,
    device_icon: RECT,
    device_text: RECT,
    device_chevron: RECT,
    slider_card: RECT,
    mute_btn: RECT,
    slider_hit: RECT,
    slider_track_left: i32,
    slider_track_right: i32,
    slider_center_y: i32,
    presets: [RECT; 4],
    media_card: RECT,
    media_btns: [RECT; 3],
    mixer_btn: RECT,
    settings_btn: RECT,
}

impl Layout {
    fn compute(w: i32, _h: i32) -> Self {
        let header_pip = RECT::new(PAD, 20, PAD + 3, 44);
        let close_btn = RECT::new(w - PAD - 26, 16, w - PAD, 42);
        let percent_text = RECT::new(close_btn.left - 66, 14, close_btn.left - 6, 48);
        let header_title = RECT::new(PAD + 11, 13, percent_text.left - 4, 34);
        let header_sub = RECT::new(PAD + 11, 33, percent_text.left - 4, 50);

        let device_top = 60;
        let device_h = 38;
        let device_card = RECT::new(PAD, device_top, w - PAD, device_top + device_h);
        let device_icon = RECT::new(device_card.left + 10, device_top, device_card.left + 30, device_top + device_h);
        let device_chevron = RECT::new(device_card.right - 24, device_top, device_card.right - 8, device_top + device_h);
        let device_text = RECT::new(device_icon.right + 4, device_top, device_chevron.left - 4, device_top + device_h);

        let slider_top = device_card.bottom + 10;
        let slider_h = 56;
        let slider_card = RECT::new(PAD, slider_top, w - PAD, slider_top + slider_h);
        let slider_cy = slider_top + slider_h / 2;
        let mute_btn = RECT::new(slider_card.left + 10, slider_cy - 19, slider_card.left + 48, slider_cy + 19);
        let slider_track_left = mute_btn.right + 16;
        let slider_track_right = slider_card.right - 16;
        let slider_hit = RECT::new(
            slider_track_left - 10,
            slider_top + 6,
            slider_track_right + 10,
            slider_top + slider_h - 6,
        );

        let presets_top = slider_card.bottom + 10;
        let preset_h = 32;
        let preset_gap = 6;
        let preset_w = (w - PAD * 2 - preset_gap * 3) / 4;
        let mut presets = [RECT::default(); 4];
        for i in 0..4 {
            let left = PAD + (i as i32) * (preset_w + preset_gap);
            let right = if i == 3 { w - PAD } else { left + preset_w };
            presets[i] = RECT::new(left, presets_top, right, presets_top + preset_h);
        }

        let media_top = presets_top + preset_h + 10;
        let media_h = 44;
        let media_card = RECT::new(PAD, media_top, w - PAD, media_top + media_h);
        let inner_pad = 6;
        let media_gap = 6;
        let btn_w = (media_card.right - media_card.left - inner_pad * 2 - media_gap * 2) / 3;
        let mut media_btns = [RECT::default(); 3];
        for i in 0..3 {
            let left = media_card.left + inner_pad + (i as i32) * (btn_w + media_gap);
            let right = if i == 2 {
                media_card.right - inner_pad
            } else {
                left + btn_w
            };
            media_btns[i] = RECT::new(left, media_top + 6, right, media_top + media_h - 6);
        }

        let actions_top = media_card.bottom + 10;
        let action_h = 36;
        let action_gap = 8;
        let action_w = (w - PAD * 2 - action_gap) / 2;
        let mixer_btn = RECT::new(PAD, actions_top, PAD + action_w, actions_top + action_h);
        let settings_btn = RECT::new(mixer_btn.right + action_gap, actions_top, w - PAD, actions_top + action_h);

        Self {
            header_pip,
            header_title,
            header_sub,
            percent_text,
            close_btn,
            device_card,
            device_icon,
            device_text,
            device_chevron,
            slider_card,
            mute_btn,
            slider_hit,
            slider_track_left,
            slider_track_right,
            slider_center_y: slider_cy,
            presets,
            media_card,
            media_btns,
            mixer_btn,
            settings_btn,
        }
    }

    fn hit_test(&self, x: i32, y: i32) -> HitZone {
        if self.close_btn.contains(x, y) {
            return HitZone::CloseBtn;
        }
        if self.device_card.contains(x, y) {
            return HitZone::DeviceBadge;
        }
        if self.mute_btn.contains(x, y) {
            return HitZone::MuteBtn;
        }
        if self.slider_hit.contains(x, y) {
            return HitZone::VolumeSlider;
        }
        for (i, r) in self.presets.iter().enumerate() {
            if r.contains(x, y) {
                return HitZone::Preset(i);
            }
        }
        if self.media_btns[0].contains(x, y) {
            return HitZone::MediaPrev;
        }
        if self.media_btns[1].contains(x, y) {
            return HitZone::MediaPlayPause;
        }
        if self.media_btns[2].contains(x, y) {
            return HitZone::MediaNext;
        }
        if self.mixer_btn.contains(x, y) {
            return HitZone::MixerBtn;
        }
        if self.settings_btn.contains(x, y) {
            return HitZone::SettingsBtn;
        }
        HitZone::None
    }
}

// ---------------------------------------------------------------------------
// Pure helpers
// ---------------------------------------------------------------------------

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn decode_wide_z(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end]).trim().to_string()
}

fn volume_raw_to_percent(raw: u32) -> u32 {
    let ch = raw & 0xFFFF;
    ((ch * 100 + 32767) / 65535).min(100)
}

fn percent_to_volume_raw(pct: u32) -> u32 {
    let clamped = pct.min(100);
    let ch = (clamped * 65535 + 50) / 100;
    ch | (ch << 16)
}

fn volume_from_x(x: i32, track_left: i32, track_right: i32) -> u32 {
    let span = (track_right - track_left).max(1);
    let rel = (x - track_left).clamp(0, span);
    ((rel as u32) * 100 + (span as u32 / 2)) / (span as u32)
}

fn step_volume(current: u32, delta_positive: bool) -> u32 {
    let step = if delta_positive { 2i32 } else { -2i32 };
    ((current as i32) + step).clamp(0, 100) as u32
}

fn is_preset_active(volume: u32, muted: bool, target: u32) -> bool {
    !muted && volume.abs_diff(target) <= 2
}

fn volume_glyph(pct: u32, muted: bool) -> &'static str {
    if muted {
        GLYPH_MUTE
    } else if pct == 0 {
        GLYPH_VOL0
    } else if pct < 34 {
        GLYPH_VOL1
    } else if pct < 67 {
        GLYPH_VOL2
    } else {
        GLYPH_VOL3
    }
}

fn loword(wp: WPARAM) -> u16 {
    (wp & 0xFFFF) as u16
}

fn hiword_i16(wp: WPARAM) -> i16 {
    ((wp >> 16) & 0xFFFF) as i16
}

fn get_x_lparam(lp: LPARAM) -> i32 {
    (lp & 0xFFFF) as i16 as i32
}

fn get_y_lparam(lp: LPARAM) -> i32 {
    ((lp >> 16) & 0xFFFF) as i16 as i32
}

// ---------------------------------------------------------------------------
// Win32 audio & shell helpers
// ---------------------------------------------------------------------------

unsafe fn read_volume() -> Option<u32> {
    let mut raw: DWORD = 0;
    let res = waveOutGetVolume(WAVE_MAPPER as usize as HWAVEOUT, &mut raw);
    if res == MMSYSERR_NOERROR {
        Some(volume_raw_to_percent(raw))
    } else {
        None
    }
}

unsafe fn write_volume(pct: u32) {
    let raw = percent_to_volume_raw(pct);
    waveOutSetVolume(WAVE_MAPPER as usize as HWAVEOUT, raw);
}

unsafe fn read_output_device_name() -> String {
    let mut caps: WAVEOUTCAPSW = zeroed();
    let res = waveOutGetDevCapsW(
        WAVE_MAPPER as UINT_PTR,
        &mut caps,
        size_of::<WAVEOUTCAPSW>() as UINT,
    );
    if res == MMSYSERR_NOERROR {
        let name = decode_wide_z(&caps.szPname);
        if !name.is_empty() {
            return name;
        }
    }
    "Domyślne wyjście audio".to_string()
}

unsafe fn send_media_key(vk: BYTE) {
    keybd_event(vk, 0, KEYEVENTF_EXTENDEDKEY, 0);
    keybd_event(vk, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0);
}

unsafe fn shell_open(target: &str) {
    let op = to_wide("open");
    let file = to_wide(target);
    ShellExecuteW(null_mut(), op.as_ptr(), file.as_ptr(), null(), null(), SW_SHOW);
}

fn sibling_exe_path(name: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let candidate = exe.parent()?.join(name);
    if candidate.exists() {
        Some(candidate)
    } else {
        None
    }
}

unsafe fn open_ferris_settings() {
    if let Some(p) = sibling_exe_path("ferris-settings.exe") {
        if let Some(s) = p.to_str() {
            shell_open(s);
            return;
        }
    }
    shell_open("ms-settings:sound");
}

// ---------------------------------------------------------------------------
// GDI resource cache & cached (mem_dc, mem_bmp) backbuffer
// ---------------------------------------------------------------------------

struct Resources {
    font_title: HFONT,
    font_pct: HFONT,
    font_body: HFONT,
    font_sub: HFONT,
    font_icon: HFONT,
    font_icon_lg: HFONT,
    font_icon_sm: HFONT,
    br_bg: HBRUSH,
    br_card: HBRUSH,
    br_hover: HBRUSH,
    br_pressed: HBRUSH,
    br_accent: HBRUSH,
    br_accent_hover: HBRUSH,
    br_accent_tint: HBRUSH,
    br_accent_tint_hover: HBRUSH,
    br_track: HBRUSH,
    br_muted_fill: HBRUSH,
    br_white: HBRUSH,
    pen_border: HPEN,
    pen_accent: HPEN,
    pen_accent_tint_border: HPEN,
    pen_null: HPEN,
    br_null: HBRUSH,
    cur_arrow: HCURSOR,
    cur_hand: HCURSOR,
}

impl Resources {
    unsafe fn new() -> Self {
        let ui = to_wide("Segoe UI");
        let icons = to_wide("Segoe Fluent Icons");
        let mk_font = |h: i32, w: i32, face: &[u16]| {
            CreateFontW(
                h,
                0,
                0,
                0,
                w,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_TT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                DEFAULT_PITCH | FF_DONTCARE,
                face.as_ptr(),
            )
        };
        Self {
            font_title: mk_font(-16, FW_SEMIBOLD, &ui),
            font_pct: mk_font(-20, FW_BOLD, &ui),
            font_body: mk_font(-12, FW_MEDIUM, &ui),
            font_sub: mk_font(-11, FW_NORMAL, &ui),
            font_icon: mk_font(-13, FW_NORMAL, &icons),
            font_icon_lg: mk_font(-17, FW_NORMAL, &icons),
            font_icon_sm: mk_font(-10, FW_NORMAL, &icons),
            br_bg: CreateSolidBrush(COL_BG),
            br_card: CreateSolidBrush(COL_CARD),
            br_hover: CreateSolidBrush(COL_CARD_HOVER),
            br_pressed: CreateSolidBrush(COL_CARD_PRESSED),
            br_accent: CreateSolidBrush(COL_ACCENT),
            br_accent_hover: CreateSolidBrush(COL_ACCENT_HOVER),
            br_accent_tint: CreateSolidBrush(COL_ACCENT_TINT),
            br_accent_tint_hover: CreateSolidBrush(COL_ACCENT_TINT_HOVER),
            br_track: CreateSolidBrush(COL_TRACK),
            br_muted_fill: CreateSolidBrush(COL_MUTED_FILL),
            br_white: CreateSolidBrush(COL_WHITE),
            pen_border: CreatePen(PS_SOLID, 1, COL_BORDER),
            pen_accent: CreatePen(PS_SOLID, 1, COL_ACCENT),
            pen_accent_tint_border: CreatePen(PS_SOLID, 1, COL_ACCENT_TINT_BORDER),
            pen_null: GetStockObject(NULL_PEN),
            br_null: GetStockObject(NULL_BRUSH),
            cur_arrow: LoadCursorW(null_mut(), IDC_ARROW),
            cur_hand: LoadCursorW(null_mut(), IDC_HAND),
        }
    }
}

impl Drop for Resources {
    fn drop(&mut self) {
        unsafe {
            for obj in [
                self.font_title,
                self.font_pct,
                self.font_body,
                self.font_sub,
                self.font_icon,
                self.font_icon_lg,
                self.font_icon_sm,
                self.br_bg,
                self.br_card,
                self.br_hover,
                self.br_pressed,
                self.br_accent,
                self.br_accent_hover,
                self.br_accent_tint,
                self.br_accent_tint_hover,
                self.br_track,
                self.br_muted_fill,
                self.br_white,
                self.pen_border,
                self.pen_accent,
                self.pen_accent_tint_border,
            ] {
                if !obj.is_null() {
                    DeleteObject(obj);
                }
            }
        }
    }
}

struct BackBuffer {
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    w: i32,
    h: i32,
}

impl BackBuffer {
    const fn empty() -> Self {
        Self {
            mem_dc: null_mut(),
            mem_bmp: null_mut(),
            old_bmp: null_mut(),
            w: 0,
            h: 0,
        }
    }

    unsafe fn ensure(&mut self, screen_dc: HDC, w: i32, h: i32) {
        if !self.mem_dc.is_null() && self.w == w && self.h == h {
            return;
        }
        self.release();
        let mem_dc = CreateCompatibleDC(screen_dc);
        let mem_bmp = CreateCompatibleBitmap(screen_dc, w.max(1), h.max(1));
        let old_bmp = SelectObject(mem_dc, mem_bmp);
        self.mem_dc = mem_dc;
        self.mem_bmp = mem_bmp;
        self.old_bmp = old_bmp;
        self.w = w;
        self.h = h;
    }

    unsafe fn release(&mut self) {
        if !self.mem_dc.is_null() {
            SelectObject(self.mem_dc, self.old_bmp);
            DeleteObject(self.mem_bmp);
            DeleteDC(self.mem_dc);
            self.mem_dc = null_mut();
            self.mem_bmp = null_mut();
            self.old_bmp = null_mut();
            self.w = 0;
            self.h = 0;
        }
    }
}

impl Drop for BackBuffer {
    fn drop(&mut self) {
        unsafe {
            self.release();
        }
    }
}

// ---------------------------------------------------------------------------
// Application state & rendering
// ---------------------------------------------------------------------------

struct AppState {
    hwnd: HWND,
    res: Resources,
    buf: BackBuffer,
    layout: Layout,
    volume: u32,
    pre_mute_volume: u32,
    muted: bool,
    audio_available: bool,
    device_name: String,
    hovered: HitZone,
    pressed: HitZone,
    dragging_slider: bool,
    tracking_leave: bool,
}

impl AppState {
    unsafe fn new(hwnd: HWND) -> Self {
        let (volume, audio_available) = match read_volume() {
            Some(v) => (v, true),
            None => (50, false),
        };
        let muted = audio_available && volume == 0;
        let pre_mute_volume = if volume > 0 { volume } else { 50 };
        Self {
            hwnd,
            res: Resources::new(),
            buf: BackBuffer::empty(),
            layout: Layout::compute(WIN_W, WIN_H),
            volume,
            pre_mute_volume,
            muted,
            audio_available,
            device_name: read_output_device_name(),
            hovered: HitZone::None,
            pressed: HitZone::None,
            dragging_slider: false,
            tracking_leave: false,
        }
    }

    unsafe fn apply_volume(&mut self, next: u32) {
        let clamped = next.min(100);
        self.volume = clamped;
        self.muted = clamped == 0;
        if clamped > 0 {
            self.pre_mute_volume = clamped;
        }
        if self.audio_available {
            write_volume(clamped);
        }
        InvalidateRect(self.hwnd, null(), 0);
    }

    unsafe fn toggle_mute(&mut self) {
        if self.muted || self.volume == 0 {
            let restore = if self.pre_mute_volume > 0 {
                self.pre_mute_volume
            } else {
                50
            };
            self.muted = false;
            self.volume = restore;
            if self.audio_available {
                write_volume(restore);
            }
        } else {
            self.pre_mute_volume = self.volume;
            self.muted = true;
            self.volume = 0;
            if self.audio_available {
                write_volume(0);
            }
        }
        InvalidateRect(self.hwnd, null(), 0);
    }

    unsafe fn refresh_audio(&mut self) {
        if self.dragging_slider {
            return;
        }
        let prev_vol = self.volume;
        let prev_mute = self.muted;
        if let Some(v) = read_volume() {
            self.audio_available = true;
            self.volume = v;
            self.muted = v == 0;
            if v > 0 {
                self.pre_mute_volume = v;
            }
        }
        let dev = read_output_device_name();
        let dev_changed = dev != self.device_name;
        if dev_changed {
            self.device_name = dev;
        }
        if self.volume != prev_vol || self.muted != prev_mute || dev_changed {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }

    unsafe fn handle_click(&mut self, zone: HitZone) {
        match zone {
            HitZone::CloseBtn => {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
            HitZone::DeviceBadge | HitZone::SettingsBtn => {
                open_ferris_settings();
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
            HitZone::MuteBtn => {
                self.toggle_mute();
            }
            HitZone::Preset(i) => {
                if let Some(&target) = PRESETS.get(i) {
                    self.apply_volume(target);
                }
            }
            HitZone::MediaPrev => send_media_key(VK_MEDIA_PREV),
            HitZone::MediaPlayPause => send_media_key(VK_MEDIA_PLAY_PAUSE),
            HitZone::MediaNext => send_media_key(VK_MEDIA_NEXT),
            HitZone::MixerBtn => {
                shell_open("sndvol.exe");
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
            HitZone::VolumeSlider | HitZone::None => {}
        }
    }

    unsafe fn draw_round_box(dc: HDC, r: RECT, radius: i32, brush: HBRUSH, pen: HPEN) {
        let old_br = SelectObject(dc, brush);
        let old_pen = SelectObject(dc, pen);
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
        SelectObject(dc, old_br);
        SelectObject(dc, old_pen);
    }

    unsafe fn draw_text_in(dc: HDC, text: &str, r: RECT, font: HFONT, color: COLORREF, flags: UINT) {
        let wide = to_wide(text);
        let mut rc = r;
        let old_f = SelectObject(dc, font);
        SetTextColor(dc, color);
        DrawTextW(dc, wide.as_ptr(), -1, &mut rc, flags | DT_NOPREFIX);
        SelectObject(dc, old_f);
    }

    unsafe fn paint(&mut self, screen_dc: HDC, w: i32, h: i32) {
        self.buf.ensure(screen_dc, w, h);
        let dc = self.buf.mem_dc;
        SetBkMode(dc, TRANSPARENT);

        let full = RECT::new(0, 0, w, h);
        FillRect(dc, &full, self.res.br_bg);
        Self::draw_round_box(dc, full, CORNER_R * 2, self.res.br_null, self.res.pen_border);

        // Header
        Self::draw_round_box(dc, self.layout.header_pip, 4, self.res.br_accent, self.res.pen_null);
        Self::draw_text_in(
            dc,
            "Dźwięk",
            self.layout.header_title,
            self.res.font_title,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let sub = if !self.audio_available {
            "Brak urządzenia audio"
        } else if self.muted || self.volume == 0 {
            "Dźwięk wyciszony"
        } else {
            "Głośność główna"
        };
        Self::draw_text_in(
            dc,
            sub,
            self.layout.header_sub,
            self.res.font_sub,
            COL_TEXT_SUB,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let pct_label = if self.muted {
            "Wyc.".to_string()
        } else {
            format!("{}%", self.volume)
        };
        Self::draw_text_in(
            dc,
            &pct_label,
            self.layout.percent_text,
            self.res.font_pct,
            if self.muted { COL_TEXT_SUB } else { COL_TEXT },
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );

        if self.hovered == HitZone::CloseBtn || self.pressed == HitZone::CloseBtn {
            let br = if self.pressed == HitZone::CloseBtn {
                self.res.br_pressed
            } else {
                self.res.br_hover
            };
            Self::draw_round_box(dc, self.layout.close_btn, 8, br, self.res.pen_border);
        }
        Self::draw_text_in(
            dc,
            GLYPH_CLOSE,
            self.layout.close_btn,
            self.res.font_icon_sm,
            if self.hovered == HitZone::CloseBtn { COL_TEXT } else { COL_TEXT_SUB },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // Output device badge
        let dev_br = match (self.hovered, self.pressed) {
            (_, HitZone::DeviceBadge) => self.res.br_pressed,
            (HitZone::DeviceBadge, _) => self.res.br_hover,
            _ => self.res.br_card,
        };
        Self::draw_round_box(dc, self.layout.device_card, 12, dev_br, self.res.pen_border);
        Self::draw_text_in(
            dc,
            GLYPH_DEVICE,
            self.layout.device_icon,
            self.res.font_icon,
            COL_ACCENT,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        Self::draw_text_in(
            dc,
            &self.device_name,
            self.layout.device_text,
            self.res.font_body,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        Self::draw_text_in(
            dc,
            GLYPH_CHEVRON,
            self.layout.device_chevron,
            self.res.font_icon_sm,
            COL_TEXT_SUB,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // Master volume slider card
        Self::draw_round_box(dc, self.layout.slider_card, 14, self.res.br_card, self.res.pen_border);

        let is_muted_state = self.muted || self.volume == 0;
        let (mute_br, mute_pen, mute_fg) = if is_muted_state {
            let br = if self.hovered == HitZone::MuteBtn {
                self.res.br_accent_hover
            } else {
                self.res.br_accent
            };
            (br, self.res.pen_accent, COL_WHITE)
        } else {
            let br = match (self.hovered, self.pressed) {
                (_, HitZone::MuteBtn) => self.res.br_pressed,
                (HitZone::MuteBtn, _) => self.res.br_hover,
                _ => self.res.br_bg,
            };
            (br, self.res.pen_border, COL_TEXT)
        };
        Self::draw_round_box(dc, self.layout.mute_btn, 10, mute_br, mute_pen);
        Self::draw_text_in(
            dc,
            volume_glyph(self.volume, self.muted),
            self.layout.mute_btn,
            self.res.font_icon_lg,
            mute_fg,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        let tl = self.layout.slider_track_left;
        let tr = self.layout.slider_track_right;
        let cy = self.layout.slider_center_y;
        let track_rect = RECT::new(tl, cy - 3, tr, cy + 3);
        Self::draw_round_box(dc, track_rect, 6, self.res.br_track, self.res.pen_null);

        let span = (tr - tl).max(1);
        let fill_pct = if self.muted { 0 } else { self.volume };
        let thumb_x = tl + (span * (fill_pct as i32) + 50) / 100;
        let fill_br = if is_muted_state {
            self.res.br_muted_fill
        } else {
            self.res.br_accent
        };
        if thumb_x > tl {
            let fill_rect = RECT::new(tl, cy - 3, thumb_x.min(tr), cy + 3);
            Self::draw_round_box(dc, fill_rect, 6, fill_br, self.res.pen_null);
        }

        // Thumb
        let old_br = SelectObject(dc, self.res.br_white);
        let old_pen = SelectObject(dc, self.res.pen_border);
        Ellipse(dc, thumb_x - 9, cy - 9, thumb_x + 9, cy + 9);
        let dot_r = if self.dragging_slider {
            4
        } else if self.hovered == HitZone::VolumeSlider {
            6
        } else {
            5
        };
        SelectObject(dc, fill_br);
        SelectObject(dc, self.res.pen_null);
        Ellipse(dc, thumb_x - dot_r, cy - dot_r, thumb_x + dot_r, cy + dot_r);
        SelectObject(dc, old_br);
        SelectObject(dc, old_pen);

        // Quick preset pills
        for (i, &target) in PRESETS.iter().enumerate() {
            let r = self.layout.presets[i];
            let zone = HitZone::Preset(i);
            let active = is_preset_active(self.volume, self.muted, target);
            let (br, pen, fg) = if active {
                let br = if self.hovered == zone {
                    self.res.br_accent_hover
                } else {
                    self.res.br_accent
                };
                (br, self.res.pen_accent, COL_WHITE)
            } else {
                let br = match (self.hovered == zone, self.pressed == zone) {
                    (_, true) => self.res.br_pressed,
                    (true, _) => self.res.br_hover,
                    _ => self.res.br_card,
                };
                (br, self.res.pen_border, COL_TEXT_SUB)
            };
            Self::draw_round_box(dc, r, 10, br, pen);
            Self::draw_text_in(
                dc,
                &format!("{}%", target),
                r,
                self.res.font_body,
                fg,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }

        // Media transport row
        Self::draw_round_box(dc, self.layout.media_card, 14, self.res.br_card, self.res.pen_border);
        let media_items = [
            (HitZone::MediaPrev, GLYPH_PREV, false),
            (HitZone::MediaPlayPause, GLYPH_PLAY_PAUSE, true),
            (HitZone::MediaNext, GLYPH_NEXT, false),
        ];
        for (i, &(zone, glyph, is_center)) in media_items.iter().enumerate() {
            let r = self.layout.media_btns[i];
            let hov = self.hovered == zone;
            let prs = self.pressed == zone;
            if is_center {
                let br = if hov || prs {
                    self.res.br_accent_tint_hover
                } else {
                    self.res.br_accent_tint
                };
                Self::draw_round_box(dc, r, 10, br, self.res.pen_accent_tint_border);
            } else if hov || prs {
                let br = if prs { self.res.br_pressed } else { self.res.br_hover };
                Self::draw_round_box(dc, r, 10, br, self.res.pen_border);
            }
            Self::draw_text_in(
                dc,
                glyph,
                r,
                if is_center { self.res.font_icon_sm } else { self.res.font_icon },
                COL_TEXT,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }

        // Quick action buttons
        self.draw_action_button(dc, self.layout.mixer_btn, HitZone::MixerBtn, GLYPH_MIXER, "Mikser");
        self.draw_action_button(dc, self.layout.settings_btn, HitZone::SettingsBtn, GLYPH_SETTINGS, "Ustawienia");

        BitBlt(screen_dc, 0, 0, w, h, dc, 0, 0, SRCCOPY);
    }

    unsafe fn draw_action_button(&self, dc: HDC, r: RECT, zone: HitZone, glyph: &str, label: &str) {
        let hov = self.hovered == zone;
        let prs = self.pressed == zone;
        let br = if prs {
            self.res.br_pressed
        } else if hov {
            self.res.br_hover
        } else {
            self.res.br_card
        };
        Self::draw_round_box(dc, r, 12, br, self.res.pen_border);
        let text_col = if hov { COL_TEXT } else { COL_TEXT_SUB };
        let icon_rc = RECT::new(r.left + 12, r.top, r.left + 36, r.bottom);
        let label_rc = RECT::new(r.left + 36, r.top, r.right - 10, r.bottom);
        Self::draw_text_in(
            dc,
            glyph,
            icon_rc,
            self.res.font_icon,
            text_col,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        Self::draw_text_in(
            dc,
            label,
            label_rc,
            self.res.font_body,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
    }
}

// ---------------------------------------------------------------------------
// Window procedure
// ---------------------------------------------------------------------------

unsafe fn get_state(hwnd: HWND) -> Option<&'static mut AppState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let state = Box::new(AppState::new(hwnd));
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as LONG_PTR);
            let dark: DWORD = 1;
            let corner: DWORD = DWMWCP_ROUND;
            let border: DWORD = COL_BORDER;
            DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const _, 4);
            DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as *const _, 4);
            DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &border as *const _ as *const _, 4);
            let rgn = CreateRoundRectRgn(0, 0, WIN_W + 1, WIN_H + 1, CORNER_R * 2, CORNER_R * 2);
            SetWindowRgn(hwnd, rgn, 1);
            SetTimer(hwnd, TIMER_REFRESH, 350, null());
            0
        }
        WM_SIZE => {
            if let Some(st) = get_state(hwnd) {
                let mut rc = RECT::default();
                GetClientRect(hwnd, &mut rc);
                st.layout = Layout::compute(rc.right, rc.bottom);
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(st) = get_state(hwnd) {
                let mut rc = RECT::default();
                GetClientRect(hwnd, &mut rc);
                st.paint(hdc, rc.right, rc.bottom);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_ACTIVATE => {
            if loword(wp) == WA_INACTIVE {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            0
        }
        WM_KEYDOWN => {
            if wp == VK_ESCAPE {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_TIMER => {
            if wp == TIMER_REFRESH {
                if let Some(st) = get_state(hwnd) {
                    st.refresh_audio();
                }
            }
            0
        }
        WM_SETCURSOR => {
            if (lp & 0xFFFF) as isize == HTCLIENT {
                if let Some(st) = get_state(hwnd) {
                    let cur = if st.hovered != HitZone::None || st.dragging_slider {
                        st.res.cur_hand
                    } else {
                        st.res.cur_arrow
                    };
                    SetCursor(cur);
                    return 1;
                }
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_MOUSEMOVE => {
            if let Some(st) = get_state(hwnd) {
                if !st.tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as DWORD,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    st.tracking_leave = true;
                }
                let x = get_x_lparam(lp);
                let y = get_y_lparam(lp);
                if st.dragging_slider {
                    let pct = volume_from_x(x, st.layout.slider_track_left, st.layout.slider_track_right);
                    st.apply_volume(pct);
                } else {
                    let zone = st.layout.hit_test(x, y);
                    if zone != st.hovered {
                        st.hovered = zone;
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Some(st) = get_state(hwnd) {
                st.tracking_leave = false;
                if st.hovered != HitZone::None {
                    st.hovered = HitZone::None;
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            if let Some(st) = get_state(hwnd) {
                let x = get_x_lparam(lp);
                let y = get_y_lparam(lp);
                let zone = st.layout.hit_test(x, y);
                st.pressed = zone;
                if zone == HitZone::VolumeSlider {
                    st.dragging_slider = true;
                    SetCapture(hwnd);
                    let pct = volume_from_x(x, st.layout.slider_track_left, st.layout.slider_track_right);
                    st.apply_volume(pct);
                } else {
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            if let Some(st) = get_state(hwnd) {
                let x = get_x_lparam(lp);
                let y = get_y_lparam(lp);
                if st.dragging_slider {
                    st.dragging_slider = false;
                    st.pressed = HitZone::None;
                    ReleaseCapture();
                    InvalidateRect(hwnd, null(), 0);
                } else {
                    let zone = st.layout.hit_test(x, y);
                    let was = st.pressed;
                    st.pressed = HitZone::None;
                    InvalidateRect(hwnd, null(), 0);
                    if zone == was && zone != HitZone::None {
                        st.handle_click(zone);
                    }
                }
            }
            0
        }
        WM_MOUSEWHEEL => {
            if let Some(st) = get_state(hwnd) {
                let delta = hiword_i16(wp);
                if delta != 0 {
                    let cur = if st.muted { 0 } else { st.volume };
                    let next = step_volume(cur, delta > 0);
                    st.apply_volume(next);
                }
            }
            0
        }
        WM_CLOSE => {
            KillTimer(hwnd, TIMER_REFRESH);
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            let ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut AppState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

#[cfg(not(test))]
fn main() {
    unsafe {
        SetProcessDPIAware();

        let class_name = to_wide("FerrisAudioWnd");
        let existing = FindWindowW(class_name.as_ptr(), null());
        if !existing.is_null() {
            PostMessageW(existing, WM_CLOSE, 0, 0);
            return;
        }

        let hinstance = GetModuleHandleW(null());
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);

        let mut work = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as *mut _, 0);
        let x = (work.right - WIN_W - 12).max(work.left);
        let y = (work.bottom - WIN_H - 12).max(work.top);

        let title = to_wide("Ferris Audio");
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            x,
            y,
            WIN_W,
            WIN_H,
            null_mut(),
            null_mut(),
            hinstance,
            null_mut(),
        );
        if hwnd.is_null() {
            return;
        }

        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_conversion_roundtrip() {
        assert_eq!(volume_raw_to_percent(0), 0);
        assert_eq!(volume_raw_to_percent(0xFFFF_FFFF), 100);
        for pct in [0, 2, 10, 25, 50, 75, 98, 100] {
            let raw = percent_to_volume_raw(pct);
            assert_eq!(raw & 0xFFFF, raw >> 16);
            assert_eq!(volume_raw_to_percent(raw), pct);
        }
    }

    #[test]
    fn slider_x_math_clamps_and_maps() {
        assert_eq!(volume_from_x(0, 100, 300), 0);
        assert_eq!(volume_from_x(100, 100, 300), 0);
        assert_eq!(volume_from_x(200, 100, 300), 50);
        assert_eq!(volume_from_x(300, 100, 300), 100);
        assert_eq!(volume_from_x(450, 100, 300), 100);
    }

    #[test]
    fn wheel_step_is_two_percent() {
        assert_eq!(step_volume(50, true), 52);
        assert_eq!(step_volume(50, false), 48);
        assert_eq!(step_volume(99, true), 100);
        assert_eq!(step_volume(1, false), 0);
    }

    #[test]
    fn preset_active_matching() {
        assert!(is_preset_active(50, false, 50));
        assert!(is_preset_active(52, false, 50));
        assert!(!is_preset_active(53, false, 50));
        assert!(!is_preset_active(50, true, 50));
    }

    #[test]
    fn volume_glyph_selection() {
        assert_eq!(volume_glyph(50, true), GLYPH_MUTE);
        assert_eq!(volume_glyph(0, false), GLYPH_VOL0);
        assert_eq!(volume_glyph(20, false), GLYPH_VOL1);
        assert_eq!(volume_glyph(50, false), GLYPH_VOL2);
        assert_eq!(volume_glyph(85, false), GLYPH_VOL3);
    }

    #[test]
    fn waveoutcapsw_layout_matches_win32() {
        assert_eq!(size_of::<WAVEOUTCAPSW>(), 84);
        let mut buf = [0u16; 32];
        let sample = "Speakers (Realtek)\0".encode_utf16().collect::<Vec<_>>();
        buf[..sample.len()].copy_from_slice(&sample);
        assert_eq!(decode_wide_z(&buf), "Speakers (Realtek)");
    }

    #[test]
    fn layout_bounds_and_hit_testing() {
        let l = Layout::compute(WIN_W, WIN_H);
        assert!(l.settings_btn.bottom <= WIN_H);
        assert!(l.mixer_btn.right < l.settings_btn.left);
        assert!(l.slider_track_right > l.slider_track_left + 80);

        assert_eq!(l.hit_test(l.close_btn.left + 4, l.close_btn.top + 4), HitZone::CloseBtn);
        assert_eq!(l.hit_test(l.device_card.left + 10, l.device_card.top + 10), HitZone::DeviceBadge);
        assert_eq!(l.hit_test(l.mute_btn.left + 5, l.mute_btn.top + 5), HitZone::MuteBtn);
        assert_eq!(l.hit_test(l.slider_track_left + 20, l.slider_center_y), HitZone::VolumeSlider);
        for i in 0..4 {
            assert_eq!(l.hit_test(l.presets[i].left + 4, l.presets[i].top + 4), HitZone::Preset(i));
        }
        assert_eq!(l.hit_test(l.media_btns[0].left + 5, l.media_btns[0].top + 5), HitZone::MediaPrev);
        assert_eq!(l.hit_test(l.media_btns[1].left + 5, l.media_btns[1].top + 5), HitZone::MediaPlayPause);
        assert_eq!(l.hit_test(l.media_btns[2].left + 5, l.media_btns[2].top + 5), HitZone::MediaNext);
        assert_eq!(l.hit_test(l.mixer_btn.left + 5, l.mixer_btn.top + 5), HitZone::MixerBtn);
        assert_eq!(l.hit_test(l.settings_btn.left + 5, l.settings_btn.top + 5), HitZone::SettingsBtn);
        assert_eq!(l.hit_test(2, 2), HitZone::None);
    }
}
