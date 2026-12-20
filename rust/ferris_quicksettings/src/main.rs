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
type ULONG = u32;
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
type LPWSTR = *mut u16;

type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;
const CS_DROPSHADOW: UINT = 0x0002_0000;

const WS_POPUP: DWORD = 0x8000_0000;
const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
const WS_EX_TOPMOST: DWORD = 0x0000_0008;
const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;

const SW_SHOW: INT = 5;
const SW_HIDE: INT = 0;

const WM_DESTROY: UINT = 0x0002;
const WM_SIZE: UINT = 0x0005;
const WM_ACTIVATE: UINT = 0x0006;
const WM_PAINT: UINT = 0x000F;
const WM_CLOSE: UINT = 0x0010;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_KEYDOWN: UINT = 0x0100;
const WM_TIMER: UINT = 0x0113;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_MOUSEWHEEL: UINT = 0x020A;
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_CREATE: UINT = 0x0001;
const WM_SETCURSOR: UINT = 0x0020;

const WA_INACTIVE: u16 = 0;
const VK_ESCAPE: usize = 0x1B;
const VK_SHIFT: BYTE = 0x10;
const VK_S: BYTE = 0x53;
const VK_LWIN: BYTE = 0x5B;
const VK_VOLUME_MUTE: BYTE = 0xAD;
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
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    const fn width(&self) -> LONG {
        self.right - self.left
    }

    const fn height(&self) -> LONG {
        self.bottom - self.top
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
#[derive(Copy, Clone, Default)]
struct SYSTEM_POWER_STATUS {
    ac_line_status: BYTE,
    battery_flag: BYTE,
    battery_life_percent: BYTE,
    system_status_flag: BYTE,
    battery_life_time: DWORD,
    battery_full_life_time: DWORD,
}

// ---------------------------------------------------------------------------
// Win32 FFI imports (zero external crates)
// ---------------------------------------------------------------------------

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
    fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: LPCWSTR,
        lpWindowName: LPCWSTR,
        dwStyle: DWORD,
        x: INT,
        y: INT,
        nWidth: INT,
        nHeight: INT,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *mut core::ffi::c_void,
    ) -> HWND;
    fn DefWindowProcW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn ShowWindow(hWnd: HWND, nCmdShow: INT) -> BOOL;
    fn UpdateWindow(hWnd: HWND) -> BOOL;
    fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    fn FindWindowW(lpClassName: LPCWSTR, lpWindowName: LPCWSTR) -> HWND;
    fn PostMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    fn PostQuitMessage(nExitCode: INT);
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: LPCWSTR) -> HCURSOR;
    fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    fn SetCapture(hWnd: HWND) -> HWND;
    fn ReleaseCapture() -> BOOL;
    fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn SetWindowLongPtrW(hWnd: HWND, nIndex: INT, dwNewLong: LONG_PTR) -> LONG_PTR;
    fn GetWindowLongPtrW(hWnd: HWND, nIndex: INT) -> LONG_PTR;
    fn SetTimer(hWnd: HWND, nIDEvent: UINT_PTR, uElapse: UINT, lpTimerFunc: Option<unsafe extern "system" fn()>) -> UINT_PTR;
    fn KillTimer(hWnd: HWND, uIDEvent: UINT_PTR) -> BOOL;
    fn SystemParametersInfoW(uiAction: UINT, uiParam: UINT, pvParam: *mut core::ffi::c_void, fWinIni: UINT) -> BOOL;
    fn SetProcessDPIAware() -> BOOL;
    fn DrawTextW(hdc: HDC, lpchText: LPCWSTR, cchText: INT, lprc: *mut RECT, format: UINT) -> INT;
    fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> INT;
    fn LockWorkStation() -> BOOL;
    fn keybd_event(bVk: BYTE, bScan: BYTE, dwFlags: DWORD, dwExtraInfo: ULONG_PTR);
    fn SetWindowRgn(hWnd: HWND, hRgn: HRGN, bRedraw: BOOL) -> INT;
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
    fn GetSystemPowerStatus(lpSystemPowerStatus: *mut SYSTEM_POWER_STATUS) -> BOOL;
}

// ---------------------------------------------------------------------------
// Color palette (Fluent 2 Dark + Ferris Rust #E05A2B)
// ---------------------------------------------------------------------------

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const COL_BG: COLORREF = rgb(0x19, 0x19, 0x19);
const COL_CARD: COLORREF = rgb(0x25, 0x25, 0x25);
const COL_CARD_HOVER: COLORREF = rgb(0x33, 0x33, 0x33);
const COL_CARD_PRESSED: COLORREF = rgb(0x1E, 0x1E, 0x1E);
const COL_BORDER: COLORREF = rgb(0x33, 0x33, 0x33);
const COL_DIVIDER: COLORREF = rgb(0x2D, 0x2D, 0x2D);
const COL_TRACK: COLORREF = rgb(0x38, 0x38, 0x38);
const COL_ACCENT: COLORREF = rgb(0xE0, 0x5A, 0x2B);
const COL_ACCENT_HOVER: COLORREF = rgb(0xEC, 0x6A, 0x3C);
const COL_ACCENT_PRESSED: COLORREF = rgb(0xC5, 0x4A, 0x20);
const COL_TEXT: COLORREF = rgb(0xF3, 0xF5, 0xF8);
const COL_TEXT_SUB: COLORREF = rgb(0xB4, 0xBB, 0xC4);
const COL_TEXT_MUTED: COLORREF = rgb(0x7E, 0x86, 0x90);
const COL_GREEN: COLORREF = rgb(0x4C, 0xC3, 0x8A);
const COL_WHITE: COLORREF = rgb(0xFF, 0xFF, 0xFF);
const COL_THUMB_RING: COLORREF = rgb(0xE0, 0x5A, 0x2B);

// Segoe Fluent Icons code points
const GLYPH_CLOSE: &str = "\u{E711}";
const GLYPH_WIFI: &str = "\u{E701}";
const GLYPH_SETTINGS: &str = "\u{E713}";
const GLYPH_SNIP: &str = "\u{E7A8}";
const GLYPH_LOCK: &str = "\u{E72E}";
const GLYPH_POWER: &str = "\u{E7E8}";
const GLYPH_MUTE: &str = "\u{E74F}";
const GLYPH_VOL_LOW: &str = "\u{E993}";
const GLYPH_VOL_MED: &str = "\u{E994}";
const GLYPH_VOL_HIGH: &str = "\u{E995}";
const GLYPH_BATTERY_PLUGGED: &str = "\u{E83E}";
const GLYPH_BATTERY_CHARGING: &str = "\u{EA93}";

// ---------------------------------------------------------------------------
// Layout geometry (pure, testable)
// ---------------------------------------------------------------------------

const WIN_W: i32 = 348;
const WIN_H: i32 = 304;
const PAD: i32 = 16;
const CORNER_R: i32 = 12;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum HitZone {
    None,
    CloseBtn,
    Pill(usize), // 0..6
    MuteBtn,
    VolumeSlider,
}

#[derive(Copy, Clone, Debug)]
struct PillDef {
    label: &'static str,
    glyph: &'static str,
}

const PILLS: [PillDef; 6] = [
    PillDef { label: "Dźwięk", glyph: GLYPH_VOL_HIGH },
    PillDef { label: "Sieć", glyph: GLYPH_WIFI },
    PillDef { label: "Ustawienia", glyph: GLYPH_SETTINGS },
    PillDef { label: "Zrzut ekranu", glyph: GLYPH_SNIP },
    PillDef { label: "Zablokuj", glyph: GLYPH_LOCK },
    PillDef { label: "Zasilanie", glyph: GLYPH_POWER },
];

struct Layout {
    header_pip: RECT,
    header_title: RECT,
    close_btn: RECT,
    pills: [RECT; 6],
    vol_card: RECT,
    mute_btn: RECT,
    slider_hit: RECT,
    slider_track_left: i32,
    slider_track_right: i32,
    slider_center_y: i32,
    vol_pct_text: RECT,
    divider_y: i32,
    footer_left: RECT,
    footer_right: RECT,
}

impl Layout {
    fn compute(w: i32, h: i32) -> Self {
        let header_pip = RECT::new(PAD, 19, PAD + 3, 33);
        let header_title = RECT::new(PAD + 11, 14, w - PAD - 34, 38);
        let close_btn = RECT::new(w - PAD - 28, 12, w - PAD, 40);

        let gap_x = 8;
        let gap_y = 8;
        let grid_top = 52;
        let pill_w = (w - PAD * 2 - gap_x * 2) / 3;
        let pill_h = 62;
        let mut pills = [RECT::default(); 6];
        for i in 0..6 {
            let col = (i % 3) as i32;
            let row = (i / 3) as i32;
            let left = PAD + col * (pill_w + gap_x);
            let top = grid_top + row * (pill_h + gap_y);
            // Make last column absorb any integer division remainder
            let right = if col == 2 { w - PAD } else { left + pill_w };
            pills[i] = RECT::new(left, top, right, top + pill_h);
        }

        let vol_top = grid_top + pill_h * 2 + gap_y + 14;
        let vol_h = 54;
        let vol_card = RECT::new(PAD, vol_top, w - PAD, vol_top + vol_h);
        let vol_cy = vol_top + vol_h / 2;
        let mute_btn = RECT::new(vol_card.left + 8, vol_cy - 17, vol_card.left + 42, vol_cy + 17);
        let vol_pct_text = RECT::new(vol_card.right - 50, vol_top, vol_card.right - 12, vol_top + vol_h);
        let slider_track_left = mute_btn.right + 8;
        let slider_track_right = vol_pct_text.left - 8;
        let slider_hit = RECT::new(slider_track_left - 8, vol_top + 6, slider_track_right + 8, vol_top + vol_h - 6);

        let divider_y = vol_card.bottom + 14;
        let footer_top = divider_y + 6;
        let footer_bottom = h - 8;
        let footer_left = RECT::new(PAD, footer_top, w / 2 + 60, footer_bottom);
        let footer_right = RECT::new(w - PAD - 120, footer_top, w - PAD, footer_bottom);

        Self {
            header_pip,
            header_title,
            close_btn,
            pills,
            vol_card,
            mute_btn,
            slider_hit,
            slider_track_left,
            slider_track_right,
            slider_center_y: vol_cy,
            vol_pct_text,
            divider_y,
            footer_left,
            footer_right,
        }
    }

    fn hit_test(&self, x: i32, y: i32) -> HitZone {
        if self.close_btn.contains(x, y) {
            return HitZone::CloseBtn;
        }
        for (i, r) in self.pills.iter().enumerate() {
            if r.contains(x, y) {
                return HitZone::Pill(i);
            }
        }
        if self.mute_btn.contains(x, y) {
            return HitZone::MuteBtn;
        }
        if self.slider_hit.contains(x, y) {
            return HitZone::VolumeSlider;
        }
        HitZone::None
    }
}

// ---------------------------------------------------------------------------
// Pure helpers (audio, battery, strings)
// ---------------------------------------------------------------------------

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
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

fn volume_glyph(pct: u32, muted: bool) -> &'static str {
    if muted || pct == 0 {
        GLYPH_MUTE
    } else if pct < 34 {
        GLYPH_VOL_LOW
    } else if pct < 67 {
        GLYPH_VOL_MED
    } else {
        GLYPH_VOL_HIGH
    }
}

fn battery_glyph(sps: &SYSTEM_POWER_STATUS) -> &'static str {
    if (sps.battery_flag & 128) != 0 || sps.battery_life_percent == 255 {
        return GLYPH_BATTERY_PLUGGED;
    }
    if sps.ac_line_status == 1 {
        return GLYPH_BATTERY_CHARGING;
    }
    let level = (sps.battery_life_percent / 10).min(10);
    match level {
        0 => "\u{E850}",
        1 => "\u{E851}",
        2 => "\u{E852}",
        3 => "\u{E853}",
        4 => "\u{E854}",
        5 => "\u{E855}",
        6 => "\u{E856}",
        7 => "\u{E857}",
        8 => "\u{E858}",
        9 => "\u{E859}",
        _ => "\u{E83F}",
    }
}

fn format_battery_text(sps: &SYSTEM_POWER_STATUS) -> (String, bool) {
    if (sps.battery_flag & 128) != 0 || sps.battery_life_percent == 255 {
        return ("AC • Zasilanie sieciowe".to_string(), true);
    }
    let pct = sps.battery_life_percent.min(100);
    if sps.ac_line_status == 1 {
        (format!("{}% • Ładowanie", pct), true)
    } else {
        (format!("{}% • Bateria", pct), false)
    }
}

// ---------------------------------------------------------------------------
// Hardware / OS actions
// ---------------------------------------------------------------------------

fn read_volume() -> u32 {
    let mut raw: DWORD = 0;
    let res = unsafe { waveOutGetVolume(WAVE_MAPPER as HWAVEOUT, &mut raw) };
    if res == MMSYSERR_NOERROR {
        volume_raw_to_percent(raw)
    } else {
        50
    }
}

fn write_volume(pct: u32) {
    let raw = percent_to_volume_raw(pct);
    unsafe {
        let _ = waveOutSetVolume(WAVE_MAPPER as HWAVEOUT, raw);
    }
}

fn read_battery() -> SYSTEM_POWER_STATUS {
    let mut sps = SYSTEM_POWER_STATUS::default();
    unsafe {
        let _ = GetSystemPowerStatus(&mut sps);
    }
    sps
}

fn shell_open(target: &str) {
    let verb = to_wide("open");
    let file = to_wide(target);
    unsafe {
        let _ = ShellExecuteW(null_mut(), verb.as_ptr(), file.as_ptr(), null(), null(), SW_SHOW);
    }
}

fn launch_ferris_settings() {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate: PathBuf = dir.join("ferris-settings.exe");
            if candidate.exists() {
                shell_open(&candidate.to_string_lossy());
                return;
            }
        }
    }
    shell_open("ms-settings:");
}

fn send_snip_shortcut() {
    unsafe {
        keybd_event(VK_LWIN, 0, KEYEVENTF_EXTENDEDKEY, 0);
        keybd_event(VK_SHIFT, 0, 0, 0);
        keybd_event(VK_S, 0, 0, 0);
        keybd_event(VK_S, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_SHIFT, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_LWIN, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0);
    }
}

fn send_mute_key() {
    unsafe {
        keybd_event(VK_VOLUME_MUTE, 0, KEYEVENTF_EXTENDEDKEY, 0);
        keybd_event(VK_VOLUME_MUTE, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0);
    }
}

// ---------------------------------------------------------------------------
// Application state & cached GDI backbuffer
// ---------------------------------------------------------------------------

struct AppState {
    hwnd: HWND,
    layout: Layout,
    width: i32,
    height: i32,
    // Cached double buffer
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    buf_w: i32,
    buf_h: i32,
    // Cached fonts
    font_title: HFONT,
    font_label: HFONT,
    font_small: HFONT,
    font_icon: HFONT,
    font_icon_sm: HFONT,
    // Cached cursors
    cursor_arrow: HCURSOR,
    cursor_hand: HCURSOR,
    // Dynamic state
    volume: u32,
    muted: bool,
    pre_mute_volume: u32,
    battery: SYSTEM_POWER_STATUS,
    hover: HitZone,
    pressed: HitZone,
    dragging_slider: bool,
    tracking_mouse: bool,
}

impl AppState {
    unsafe fn new(hwnd: HWND) -> Box<Self> {
        let vol = read_volume();
        let muted = vol == 0;
        let pre_mute_volume = if vol > 0 { vol } else { 50 };
        let segoe = to_wide("Segoe UI");
        let fluent = to_wide("Segoe Fluent Icons");

        let make_font = |height: i32, weight: i32, face: &[u16]| -> HFONT {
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
                OUT_TT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                DEFAULT_PITCH | FF_DONTCARE,
                face.as_ptr(),
            )
        };

        Box::new(Self {
            hwnd,
            layout: Layout::compute(WIN_W, WIN_H),
            width: WIN_W,
            height: WIN_H,
            mem_dc: null_mut(),
            mem_bmp: null_mut(),
            old_bmp: null_mut(),
            buf_w: 0,
            buf_h: 0,
            font_title: make_font(-14, FW_SEMIBOLD, &segoe),
            font_label: make_font(-12, FW_MEDIUM, &segoe),
            font_small: make_font(-11, FW_NORMAL, &segoe),
            font_icon: make_font(-18, FW_NORMAL, &fluent),
            font_icon_sm: make_font(-12, FW_NORMAL, &fluent),
            cursor_arrow: LoadCursorW(null_mut(), IDC_ARROW),
            cursor_hand: LoadCursorW(null_mut(), IDC_HAND),
            volume: vol,
            muted,
            pre_mute_volume,
            battery: read_battery(),
            hover: HitZone::None,
            pressed: HitZone::None,
            dragging_slider: false,
            tracking_mouse: false,
        })
    }

    unsafe fn ensure_backbuffer(&mut self, hdc: HDC, w: i32, h: i32) {
        if !self.mem_dc.is_null() && self.buf_w == w && self.buf_h == h {
            return;
        }
        self.destroy_backbuffer();
        let mem_dc = CreateCompatibleDC(hdc);
        let mem_bmp = CreateCompatibleBitmap(hdc, w.max(1), h.max(1));
        let old_bmp = SelectObject(mem_dc, mem_bmp);
        self.mem_dc = mem_dc;
        self.mem_bmp = mem_bmp;
        self.old_bmp = old_bmp;
        self.buf_w = w;
        self.buf_h = h;
    }

    unsafe fn destroy_backbuffer(&mut self) {
        if !self.mem_dc.is_null() {
            if !self.old_bmp.is_null() {
                SelectObject(self.mem_dc, self.old_bmp);
                self.old_bmp = null_mut();
            }
            if !self.mem_bmp.is_null() {
                DeleteObject(self.mem_bmp);
                self.mem_bmp = null_mut();
            }
            DeleteDC(self.mem_dc);
            self.mem_dc = null_mut();
            self.buf_w = 0;
            self.buf_h = 0;
        }
    }

    unsafe fn toggle_mute(&mut self) {
        if self.muted || self.volume == 0 {
            self.muted = false;
            let restore = if self.pre_mute_volume == 0 {
                50
            } else {
                self.pre_mute_volume
            };
            self.volume = restore;
            write_volume(restore);
        } else {
            self.pre_mute_volume = self.volume;
            self.muted = true;
            self.volume = 0;
            write_volume(0);
            send_mute_key();
        }
        InvalidateRect(self.hwnd, null(), 0);
    }

    unsafe fn set_volume_from_cursor(&mut self, x: i32) {
        let pct = volume_from_x(x, self.layout.slider_track_left, self.layout.slider_track_right);
        if pct != self.volume || self.muted {
            self.volume = pct;
            self.muted = pct == 0;
            if pct > 0 {
                self.pre_mute_volume = pct;
            }
            write_volume(pct);
            InvalidateRect(self.hwnd, null(), 0);
        }
    }

    unsafe fn handle_click(&mut self, zone: HitZone) {
        match zone {
            HitZone::CloseBtn => {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
            HitZone::MuteBtn => {
                self.toggle_mute();
            }
            HitZone::Pill(0) => {
                // Dźwięk / Mute toggle
                self.toggle_mute();
            }
            HitZone::Pill(1) => {
                // Sieć
                ShowWindow(self.hwnd, SW_HIDE);
                shell_open("ms-settings:network-status");
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
            HitZone::Pill(2) => {
                // Ustawienia -> ferris-settings.exe
                ShowWindow(self.hwnd, SW_HIDE);
                launch_ferris_settings();
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
            HitZone::Pill(3) => {
                // Zrzut ekranu (Win+Shift+S)
                ShowWindow(self.hwnd, SW_HIDE);
                send_snip_shortcut();
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
            HitZone::Pill(4) => {
                // Zablokuj
                ShowWindow(self.hwnd, SW_HIDE);
                let _ = LockWorkStation();
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
            HitZone::Pill(5) => {
                // Zasilanie
                ShowWindow(self.hwnd, SW_HIDE);
                shell_open("ms-settings:powersleep");
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
            _ => {}
        }
    }

    unsafe fn paint(&mut self, hdc: HDC) {
        let mut rc = RECT::default();
        GetClientRect(self.hwnd, &mut rc);
        let w = rc.width().max(1);
        let h = rc.height().max(1);
        if w != self.width || h != self.height {
            self.width = w;
            self.height = h;
            self.layout = Layout::compute(w, h);
        }

        self.ensure_backbuffer(hdc, w, h);
        let dc = self.mem_dc;

        // Background fill
        let bg_brush = CreateSolidBrush(COL_BG);
        FillRect(dc, &rc, bg_brush);
        DeleteObject(bg_brush);

        // Outer crisp 1px rounded border
        let border_pen = CreatePen(PS_SOLID, 1, COL_BORDER);
        let null_brush = GetStockObject(NULL_BRUSH);
        let old_pen = SelectObject(dc, border_pen);
        let old_brush = SelectObject(dc, null_brush);
        RoundRect(dc, 0, 0, w, h, CORNER_R * 2, CORNER_R * 2);
        SelectObject(dc, old_pen);
        SelectObject(dc, old_brush);
        DeleteObject(border_pen);

        SetBkMode(dc, TRANSPARENT);

        // Header accent pip
        fill_round_rect(dc, &self.layout.header_pip, 3, COL_ACCENT, COL_ACCENT);

        // Header title
        draw_text(
            dc,
            "Szybkie ustawienia",
            &self.layout.header_title,
            self.font_title,
            COL_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        // Close button
        let close_bg = match (self.hover == HitZone::CloseBtn, self.pressed == HitZone::CloseBtn) {
            (_, true) => COL_CARD_PRESSED,
            (true, false) => COL_CARD_HOVER,
            _ => COL_BG,
        };
        if close_bg != COL_BG {
            fill_round_rect(dc, &self.layout.close_btn, 14, close_bg, close_bg);
        }
        draw_text(
            dc,
            GLYPH_CLOSE,
            &self.layout.close_btn,
            self.font_icon_sm,
            if self.hover == HitZone::CloseBtn { COL_TEXT } else { COL_TEXT_SUB },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        // 6 Quick toggle/action pills
        for (i, pill) in PILLS.iter().enumerate() {
            let r = self.layout.pills[i];
            let zone = HitZone::Pill(i);
            let is_active = i == 0 && !self.muted && self.volume > 0;
            let is_hover = self.hover == zone;
            let is_pressed = self.pressed == zone;

            let (fill, border, fg) = if is_active {
                let c = if is_pressed {
                    COL_ACCENT_PRESSED
                } else if is_hover {
                    COL_ACCENT_HOVER
                } else {
                    COL_ACCENT
                };
                (c, c, COL_WHITE)
            } else {
                let c = if is_pressed {
                    COL_CARD_PRESSED
                } else if is_hover {
                    COL_CARD_HOVER
                } else {
                    COL_CARD
                };
                (c, COL_BORDER, COL_TEXT)
            };

            fill_round_rect(dc, &r, 10, fill, border);

            let glyph = if i == 0 {
                volume_glyph(self.volume, self.muted)
            } else {
                pill.glyph
            };
            let label = if i == 0 && (self.muted || self.volume == 0) {
                "Wycisz"
            } else {
                pill.label
            };

            let icon_rc = RECT::new(r.left + 4, r.top + 9, r.right - 4, r.top + 35);
            let text_rc = RECT::new(r.left + 4, r.top + 34, r.right - 4, r.bottom - 7);
            draw_text(
                dc,
                glyph,
                &icon_rc,
                self.font_icon,
                fg,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            draw_text(
                dc,
                label,
                &text_rc,
                self.font_label,
                if is_active { COL_WHITE } else { COL_TEXT_SUB },
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
        }

        // Volume slider card
        fill_round_rect(dc, &self.layout.vol_card, 10, COL_CARD, COL_BORDER);

        // Mute button inside volume card
        let mute_bg = if self.pressed == HitZone::MuteBtn {
            COL_CARD_PRESSED
        } else if self.hover == HitZone::MuteBtn {
            COL_CARD_HOVER
        } else {
            COL_CARD
        };
        if mute_bg != COL_CARD {
            fill_round_rect(dc, &self.layout.mute_btn, 16, mute_bg, mute_bg);
        }
        draw_text(
            dc,
            volume_glyph(self.volume, self.muted),
            &self.layout.mute_btn,
            self.font_icon_sm,
            if self.muted || self.volume == 0 { COL_TEXT_MUTED } else { COL_TEXT },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        // Slider track
        let tl = self.layout.slider_track_left;
        let tr = self.layout.slider_track_right;
        let cy = self.layout.slider_center_y;
        let track_rc = RECT::new(tl, cy - 3, tr, cy + 3);
        fill_round_rect(dc, &track_rc, 6, COL_TRACK, COL_TRACK);

        let pct = if self.muted { 0 } else { self.volume.min(100) };
        let thumb_x = tl + ((tr - tl) * pct as i32) / 100;
        if pct > 0 && thumb_x > tl + 2 {
            let fill_rc = RECT::new(tl, cy - 3, thumb_x.max(tl + 6), cy + 3);
            fill_round_rect(dc, &fill_rc, 6, COL_ACCENT, COL_ACCENT);
        }

        // Slider thumb
        let thumb_r = if self.dragging_slider || self.hover == HitZone::VolumeSlider {
            9
        } else {
            8
        };
        let thumb_pen = CreatePen(PS_SOLID, 2, COL_THUMB_RING);
        let thumb_brush = CreateSolidBrush(COL_WHITE);
        let op = SelectObject(dc, thumb_pen);
        let ob = SelectObject(dc, thumb_brush);
        Ellipse(dc, thumb_x - thumb_r, cy - thumb_r, thumb_x + thumb_r, cy + thumb_r);
        SelectObject(dc, op);
        SelectObject(dc, ob);
        DeleteObject(thumb_pen);
        DeleteObject(thumb_brush);

        // Volume percentage label
        let vol_str = format!("{}%", pct);
        draw_text(
            dc,
            &vol_str,
            &self.layout.vol_pct_text,
            self.font_label,
            COL_TEXT,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        // Hairline divider
        let div_rc = RECT::new(PAD, self.layout.divider_y, w - PAD, self.layout.divider_y + 1);
        let div_brush = CreateSolidBrush(COL_DIVIDER);
        FillRect(dc, &div_rc, div_brush);
        DeleteObject(div_brush);

        // Live battery / AC footer
        let (bat_text, is_ac) = format_battery_text(&self.battery);
        let bat_glyph = battery_glyph(&self.battery);
        let fl = self.layout.footer_left;
        let glyph_rc = RECT::new(fl.left, fl.top, fl.left + 20, fl.bottom);
        let bat_text_rc = RECT::new(fl.left + 22, fl.top, fl.right, fl.bottom);
        draw_text(
            dc,
            bat_glyph,
            &glyph_rc,
            self.font_icon_sm,
            if is_ac { COL_GREEN } else { COL_TEXT_SUB },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        draw_text(
            dc,
            &bat_text,
            &bat_text_rc,
            self.font_small,
            COL_TEXT_SUB,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
        );

        draw_text(
            dc,
            "Esc — zamknij",
            &self.layout.footer_right,
            self.font_small,
            COL_TEXT_MUTED,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        // Blit cached backbuffer to window
        BitBlt(hdc, 0, 0, w, h, dc, 0, 0, SRCCOPY);
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        unsafe {
            self.destroy_backbuffer();
            for f in [
                self.font_title,
                self.font_label,
                self.font_small,
                self.font_icon,
                self.font_icon_sm,
            ] {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
        }
    }
}

unsafe fn fill_round_rect(hdc: HDC, rc: &RECT, radius: i32, fill: COLORREF, border: COLORREF) {
    let brush = CreateSolidBrush(fill);
    let pen = if border == fill {
        GetStockObject(NULL_PEN)
    } else {
        CreatePen(PS_SOLID, 1, border)
    };
    let old_b = SelectObject(hdc, brush);
    let old_p = SelectObject(hdc, pen);
    RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, radius, radius);
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(brush);
    if border != fill {
        DeleteObject(pen);
    }
}

unsafe fn draw_text(hdc: HDC, text: &str, rc: &RECT, font: HFONT, color: COLORREF, flags: UINT) {
    let wide = to_wide(text);
    let old_f = SelectObject(hdc, font);
    SetTextColor(hdc, color);
    let mut r = *rc;
    DrawTextW(hdc, wide.as_ptr(), (wide.len() - 1) as INT, &mut r, flags);
    SelectObject(hdc, old_f);
}

#[inline]
fn loword(val: usize) -> u16 {
    (val & 0xFFFF) as u16
}

#[inline]
fn hiword(val: usize) -> i16 {
    ((val >> 16) & 0xFFFF) as i16
}

#[inline]
fn get_x_lparam(lp: LPARAM) -> i32 {
    (lp & 0xFFFF) as i16 as i32
}

#[inline]
fn get_y_lparam(lp: LPARAM) -> i32 {
    ((lp >> 16) & 0xFFFF) as i16 as i32
}

unsafe fn get_state<'a>(hwnd: HWND) -> Option<&'a mut AppState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

// ---------------------------------------------------------------------------
// Window procedure
// ---------------------------------------------------------------------------

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let state = Box::new(*AppState::new(hwnd));
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as LONG_PTR);
            SetTimer(hwnd, TIMER_REFRESH, 2500, None);
            0
        }
        WM_ERASEBKGND => 1,
        WM_SIZE => {
            let w = loword(lp as usize) as i32;
            let h = hiword(lp as usize) as i32;
            if let Some(st) = get_state(hwnd) {
                st.width = w;
                st.height = h;
                st.layout = Layout::compute(w, h);
            }
            let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, CORNER_R * 2, CORNER_R * 2);
            SetWindowRgn(hwnd, rgn, 1);
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(st) = get_state(hwnd) {
                st.paint(hdc);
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
            }
            0
        }
        WM_TIMER => {
            if wp == TIMER_REFRESH {
                if let Some(st) = get_state(hwnd) {
                    st.battery = read_battery();
                    if !st.dragging_slider && !st.muted {
                        st.volume = read_volume();
                    }
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_SETCURSOR => {
            if loword(lp as usize) as LRESULT == HTCLIENT {
                if let Some(st) = get_state(hwnd) {
                    let cur = match st.hover {
                        HitZone::None => st.cursor_arrow,
                        _ => st.cursor_hand,
                    };
                    SetCursor(cur);
                    return 1;
                }
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_MOUSEMOVE => {
            if let Some(st) = get_state(hwnd) {
                if !st.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as DWORD,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    st.tracking_mouse = true;
                }
                let x = get_x_lparam(lp);
                let y = get_y_lparam(lp);
                if st.dragging_slider {
                    st.set_volume_from_cursor(x);
                } else {
                    let zone = st.layout.hit_test(x, y);
                    if zone != st.hover {
                        st.hover = zone;
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Some(st) = get_state(hwnd) {
                st.tracking_mouse = false;
                if st.hover != HitZone::None {
                    st.hover = HitZone::None;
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
                    st.set_volume_from_cursor(x);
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
                let delta = hiword(wp) as i32;
                let step = if delta > 0 { 4i32 } else { -4i32 };
                let cur = if st.muted { 0 } else { st.volume as i32 };
                let next = (cur + step).clamp(0, 100) as u32;
                st.volume = next;
                st.muted = next == 0;
                if next > 0 {
                    st.pre_mute_volume = next;
                }
                write_volume(next);
                InvalidateRect(hwnd, null(), 0);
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

        let class_name = to_wide("FerrisQuickSettingsWnd");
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

        let title = to_wide("Szybkie ustawienia");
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

        // Apply Fluent 2 dark mode, native rounded corners & subtle border
        let dark: BOOL = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const _ as *const _,
            size_of::<BOOL>() as DWORD,
        );
        let corner: DWORD = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            size_of::<DWORD>() as DWORD,
        );
        let border: COLORREF = COL_BORDER;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border as *const _ as *const _,
            size_of::<COLORREF>() as DWORD,
        );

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

#[cfg(test)]
fn main() {}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorref_bgr_order() {
        assert_eq!(rgb(0xE0, 0x5A, 0x2B), 0x002B_5AE0);
        assert_eq!(rgb(0x19, 0x19, 0x19), 0x0019_1919);
    }

    #[test]
    fn volume_conversion_roundtrip() {
        for pct in [0u32, 1, 10, 25, 50, 75, 99, 100] {
            let raw = percent_to_volume_raw(pct);
            assert_eq!(raw & 0xFFFF, raw >> 16);
            assert_eq!(volume_raw_to_percent(raw), pct);
        }
        assert_eq!(percent_to_volume_raw(150), 0xFFFF_FFFF);
    }

    #[test]
    fn volume_slider_coordinate_mapping() {
        assert_eq!(volume_from_x(0, 50, 250), 0);
        assert_eq!(volume_from_x(50, 50, 250), 0);
        assert_eq!(volume_from_x(150, 50, 250), 50);
        assert_eq!(volume_from_x(250, 50, 250), 100);
        assert_eq!(volume_from_x(400, 50, 250), 100);
    }

    #[test]
    fn volume_glyph_selection() {
        assert_eq!(volume_glyph(80, true), GLYPH_MUTE);
        assert_eq!(volume_glyph(0, false), GLYPH_MUTE);
        assert_eq!(volume_glyph(20, false), GLYPH_VOL_LOW);
        assert_eq!(volume_glyph(50, false), GLYPH_VOL_MED);
        assert_eq!(volume_glyph(90, false), GLYPH_VOL_HIGH);
    }

    #[test]
    fn battery_formatting_and_glyphs() {
        let mut sps = SYSTEM_POWER_STATUS::default();
        sps.battery_flag = 128;
        sps.battery_life_percent = 255;
        let (t, ac) = format_battery_text(&sps);
        assert!(ac);
        assert!(t.contains("AC"));
        assert_eq!(battery_glyph(&sps), GLYPH_BATTERY_PLUGGED);

        sps.battery_flag = 0;
        sps.battery_life_percent = 73;
        sps.ac_line_status = 1;
        let (t, ac) = format_battery_text(&sps);
        assert!(ac);
        assert_eq!(t, "73% • Ładowanie");
        assert_eq!(battery_glyph(&sps), GLYPH_BATTERY_CHARGING);

        sps.ac_line_status = 0;
        let (t, ac) = format_battery_text(&sps);
        assert!(!ac);
        assert_eq!(t, "73% • Bateria");
        assert_eq!(battery_glyph(&sps), "\u{E857}");
    }

    #[test]
    fn layout_invariants_and_hit_testing() {
        let layout = Layout::compute(WIN_W, WIN_H);
        assert_eq!(layout.pills.len(), 6);
        for (i, r) in layout.pills.iter().enumerate() {
            assert!(r.left >= PAD && r.right <= WIN_W - PAD);
            assert!(r.top >= 0 && r.bottom <= WIN_H);
            let cx = (r.left + r.right) / 2;
            let cy = (r.top + r.bottom) / 2;
            assert_eq!(layout.hit_test(cx, cy), HitZone::Pill(i));
            for (j, o) in layout.pills.iter().enumerate() {
                if i != j {
                    let overlaps = r.left < o.right && r.right > o.left && r.top < o.bottom && r.bottom > o.top;
                    assert!(!overlaps, "pill {} overlaps pill {}", i, j);
                }
            }
        }
        let close_cx = (layout.close_btn.left + layout.close_btn.right) / 2;
        let close_cy = (layout.close_btn.top + layout.close_btn.bottom) / 2;
        assert_eq!(layout.hit_test(close_cx, close_cy), HitZone::CloseBtn);
        let mute_cx = (layout.mute_btn.left + layout.mute_btn.right) / 2;
        let mute_cy = (layout.mute_btn.top + layout.mute_btn.bottom) / 2;
        assert_eq!(layout.hit_test(mute_cx, mute_cy), HitZone::MuteBtn);
        assert_eq!(
            layout.hit_test(
                (layout.slider_track_left + layout.slider_track_right) / 2,
                layout.slider_center_y
            ),
            HitZone::VolumeSlider
        );
        assert_eq!(layout.hit_test(2, 2), HitZone::None);
        assert!(layout.footer_left.bottom <= WIN_H);
    }
}
