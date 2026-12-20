#![cfg_attr(not(test), windows_subsystem = "windows")]

use std::ffi::c_void;
use std::ptr::{null, null_mut};

// ---------------------------------------------------------------------------
// Palette & Constants (Dark Fluent 2)
// ---------------------------------------------------------------------------

const DEFAULT_ACCENT: Rgb = Rgb::new(0xE0, 0x5A, 0x2B);
const SURFACE_BG: Rgb = Rgb::new(0x1E, 0x21, 0x24);
const BORDER_COLOR: Rgb = Rgb::new(0x33, 0x38, 0x3E);
const TILE_BASE_BG: Rgb = Rgb::new(0x25, 0x29, 0x2E);
const TILE_HOVER_BG: Rgb = Rgb::new(0x2E, 0x33, 0x39);
const TILE_BORDER_NORMAL: Rgb = Rgb::new(0x30, 0x35, 0x3B);
const RESTART_HOVER_BG: Rgb = Rgb::new(0x33, 0x24, 0x22);
const SHUTDOWN_HOVER_BG: Rgb = Rgb::new(0x38, 0x21, 0x23);
const WARN_HOVER_BG: Rgb = Rgb::new(0x30, 0x2A, 0x22);

const TEXT_PRIMARY: Rgb = Rgb::new(0xF2, 0xF4, 0xF7);
const TEXT_MUTED: Rgb = Rgb::new(0x9A, 0xA4, 0xB2);
const TEXT_HINT: Rgb = Rgb::new(0x74, 0x7E, 0x8C);
const WHITE: Rgb = Rgb::new(0xFF, 0xFF, 0xFF);

const TONE_WARN: Rgb = Rgb::new(0xE5, 0xA4, 0x4C);
const TONE_RESTART: Rgb = Rgb::new(0xE8, 0x70, 0x4A);
const TONE_DANGER: Rgb = Rgb::new(0xE5, 0x53, 0x53);

// Segoe Fluent Icons / MDL2 Assets glyphs
const GLYPH_LOCK: &str = "\u{E72E}";
const GLYPH_SLEEP: &str = "\u{E708}";
const GLYPH_SIGNOUT: &str = "\u{F3B1}";
const GLYPH_RESTART: &str = "\u{E777}";
const GLYPH_SHUTDOWN: &str = "\u{E7E8}";
const GLYPH_EXPLORER: &str = "\u{E72C}";
const GLYPH_CLOSE: &str = "\u{E8BB}";

// Logical dimensions (scaled by DPI / 96)
const CARD_W: i32 = 576;
const PAD_X: i32 = 24;
const PAD_TOP: i32 = 20;
const PAD_BOTTOM: i32 = 20;
const HEADER_H: i32 = 44;
const HEADER_GAP: i32 = 16;
const TILE_COLS: i32 = 3;
const TILE_ROWS: i32 = 2;
const TILE_H: i32 = 114;
const TILE_GAP: i32 = 10;
const SECTION_GAP: i32 = 14;
const CONFIRM_H: i32 = 62;
const DIVIDER_H: i32 = 1;
const FOOTER_H: i32 = 36;
const CARD_RADIUS: i32 = 14;
const TILE_RADIUS: i32 = 10;
const BTN_RADIUS: i32 = 7;

// ---------------------------------------------------------------------------
// Color & Geometry Helpers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rgb {
    r: u8,
    g: u8,
    b: u8,
}

impl Rgb {
    const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    const fn to_colorref(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }

    /// Blends `self` (foreground) over `bg` with alpha in 0..=255.
    fn over(self, bg: Rgb, alpha: u8) -> Rgb {
        let a = alpha as u32;
        let inv = 255 - a;
        let r = ((self.r as u32 * a + bg.r as u32 * inv + 127) / 255) as u8;
        let g = ((self.g as u32 * a + bg.g as u32 * inv + 127) / 255) as u8;
        let b = ((self.b as u32 * a + bg.b as u32 * inv + 127) / 255) as u8;
        Rgb { r, g, b }
    }
}

fn parse_hex_color(raw: &str) -> Option<Rgb> {
    let s = raw.trim();
    let hex = s.strip_prefix('#').unwrap_or(s);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Rgb::new(r, g, b))
}

fn parse_accent_from_args<I, S>(args: I) -> Rgb
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut iter = args.into_iter().map(|s| s.as_ref().to_string());
    while let Some(arg) = iter.next() {
        if let Some(val) = arg.strip_prefix("--accent=") {
            if let Some(c) = parse_hex_color(val) {
                return c;
            }
        } else if arg == "--accent" {
            if let Some(val) = iter.next() {
                if let Some(c) = parse_hex_color(&val) {
                    return c;
                }
            }
        }
    }
    DEFAULT_ACCENT
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BoxRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl BoxRect {
    const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    const fn height(self) -> i32 {
        self.bottom - self.top
    }

    const fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    fn to_win32(self) -> RECT {
        RECT {
            left: self.left,
            top: self.top,
            right: self.right,
            bottom: self.bottom,
        }
    }
}

fn scale_px(logical: i32, dpi: u32) -> i32 {
    let d = dpi.max(72) as i64;
    ((logical as i64 * d + 48) / 96) as i32
}

// ---------------------------------------------------------------------------
// Power Actions & Confirmation Model
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PowerAction {
    Lock,
    Sleep,
    Logoff,
    Restart,
    Shutdown,
    RestoreExplorer,
}

const ALL_ACTIONS: [PowerAction; 6] = [
    PowerAction::Lock,
    PowerAction::Sleep,
    PowerAction::Logoff,
    PowerAction::Restart,
    PowerAction::Shutdown,
    PowerAction::RestoreExplorer,
];

impl PowerAction {
    fn label(self) -> &'static str {
        match self {
            Self::Lock => "Zablokuj",
            Self::Sleep => "Uśpij",
            Self::Logoff => "Wyloguj",
            Self::Restart => "Uruchom ponownie",
            Self::Shutdown => "Zamknij",
            Self::RestoreExplorer => "Przywróć Explorera",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::Lock => "Ekran blokady",
            Self::Sleep => "Stan wstrzymania",
            Self::Logoff => "Zakończ sesję",
            Self::Restart => "Restart systemu",
            Self::Shutdown => "Zamknij komputer",
            Self::RestoreExplorer => "Uruchom explorer.exe",
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            Self::Lock => GLYPH_LOCK,
            Self::Sleep => GLYPH_SLEEP,
            Self::Logoff => GLYPH_SIGNOUT,
            Self::Restart => GLYPH_RESTART,
            Self::Shutdown => GLYPH_SHUTDOWN,
            Self::RestoreExplorer => GLYPH_EXPLORER,
        }
    }

    fn tone(self, accent: Rgb) -> Rgb {
        match self {
            Self::Lock | Self::Sleep | Self::RestoreExplorer => accent,
            Self::Logoff => TONE_WARN,
            Self::Restart => TONE_RESTART,
            Self::Shutdown => TONE_DANGER,
        }
    }

    fn hover_bg(self) -> Rgb {
        match self {
            Self::Logoff => WARN_HOVER_BG,
            Self::Restart => RESTART_HOVER_BG,
            Self::Shutdown => SHUTDOWN_HOVER_BG,
            _ => TILE_HOVER_BG,
        }
    }

    fn confirm_spec(self) -> Option<(&'static str, &'static str, &'static str)> {
        match self {
            Self::Logoff => Some((
                "Wylogować bieżącego użytkownika?",
                "Wszystkie otwarte aplikacje zostaną zamknięte.",
                "Wyloguj",
            )),
            Self::Restart => Some((
                "Uruchomić komputer ponownie?",
                "System Windows zostanie zrestartowany natychmiast.",
                "Restartuj",
            )),
            Self::Shutdown => Some((
                "Zamknąć komputer?",
                "Upewnij się, że wszystkie pliki zostały zapisane.",
                "Zamknij",
            )),
            Self::Lock | Self::Sleep | Self::RestoreExplorer => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HitTarget {
    None,
    Close,
    Tile(usize),
    ConfirmBack,
    ConfirmOk,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Layout {
    width: i32,
    height: i32,
    close_btn: BoxRect,
    tiles: [BoxRect; 6],
    confirm_panel: BoxRect,
    confirm_back: BoxRect,
    confirm_ok: BoxRect,
    divider_y: i32,
    cancel_btn: BoxRect,
}

impl Layout {
    fn compute(dpi: u32, confirm_open: bool) -> Self {
        let s = |v: i32| scale_px(v, dpi);
        let width = s(CARD_W);
        let pad_x = s(PAD_X);
        let pad_top = s(PAD_TOP);
        let pad_bottom = s(PAD_BOTTOM);
        let header_h = s(HEADER_H);
        let header_gap = s(HEADER_GAP);
        let tile_h = s(TILE_H);
        let tile_gap = s(TILE_GAP);
        let section_gap = s(SECTION_GAP);
        let confirm_h = s(CONFIRM_H);
        let divider_h = s(DIVIDER_H).max(1);
        let footer_h = s(FOOTER_H);

        let close_sz = s(30);
        let close_btn = BoxRect::new(
            width - pad_x - close_sz,
            pad_top,
            width - pad_x,
            pad_top + close_sz,
        );

        let inner_w = width - pad_x * 2;
        let tile_w = (inner_w - tile_gap * (TILE_COLS - 1)) / TILE_COLS;
        let grid_top = pad_top + header_h + header_gap;

        let mut tiles = [BoxRect::new(0, 0, 0, 0); 6];
        for row in 0..TILE_ROWS {
            for col in 0..TILE_COLS {
                let idx = (row * TILE_COLS + col) as usize;
                let left = pad_x + col * (tile_w + tile_gap);
                let top = grid_top + row * (tile_h + tile_gap);
                // Snap rightmost column to inner right edge to avoid rounding drift.
                let right = if col == TILE_COLS - 1 {
                    width - pad_x
                } else {
                    left + tile_w
                };
                tiles[idx] = BoxRect::new(left, top, right, top + tile_h);
            }
        }

        let grid_bottom = grid_top + TILE_ROWS * tile_h + (TILE_ROWS - 1) * tile_gap;
        let mut cursor_y = grid_bottom + section_gap;

        let (confirm_panel, confirm_back, confirm_ok) = if confirm_open {
            let panel = BoxRect::new(pad_x, cursor_y, width - pad_x, cursor_y + confirm_h);
            let btn_h = s(32);
            let btn_y = panel.top + (panel.height() - btn_h) / 2;
            let ok_w = s(98);
            let back_w = s(72);
            let btn_pad = s(12);
            let ok_rect = BoxRect::new(
                panel.right - btn_pad - ok_w,
                btn_y,
                panel.right - btn_pad,
                btn_y + btn_h,
            );
            let back_rect = BoxRect::new(
                ok_rect.left - s(8) - back_w,
                btn_y,
                ok_rect.left - s(8),
                btn_y + btn_h,
            );
            cursor_y = panel.bottom + section_gap;
            (panel, back_rect, ok_rect)
        } else {
            let zero = BoxRect::new(0, 0, 0, 0);
            (zero, zero, zero)
        };

        let divider_y = cursor_y;
        let footer_top = divider_y + divider_h + s(12);
        let cancel_w = s(96);
        let cancel_h = s(34);
        let cancel_top = footer_top + (footer_h - cancel_h) / 2;
        let cancel_btn = BoxRect::new(
            width - pad_x - cancel_w,
            cancel_top,
            width - pad_x,
            cancel_top + cancel_h,
        );

        let height = footer_top + footer_h + pad_bottom;

        Self {
            width,
            height,
            close_btn,
            tiles,
            confirm_panel,
            confirm_back,
            confirm_ok,
            divider_y,
            cancel_btn,
        }
    }

    fn hit_test(&self, x: i32, y: i32, confirm_open: bool) -> HitTarget {
        if self.close_btn.contains(x, y) {
            return HitTarget::Close;
        }
        for (i, rect) in self.tiles.iter().enumerate() {
            if rect.contains(x, y) {
                return HitTarget::Tile(i);
            }
        }
        if confirm_open {
            if self.confirm_ok.contains(x, y) {
                return HitTarget::ConfirmOk;
            }
            if self.confirm_back.contains(x, y) {
                return HitTarget::ConfirmBack;
            }
        }
        if self.cancel_btn.contains(x, y) {
            return HitTarget::Cancel;
        }
        HitTarget::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClickOutcome {
    None,
    Redraw,
    Close,
    Execute(PowerAction),
}

#[derive(Debug, Clone)]
struct MenuState {
    accent: Rgb,
    dpi: u32,
    hover: HitTarget,
    pending_confirm: Option<PowerAction>,
    dwm_rounded: bool,
}

impl MenuState {
    fn new(accent: Rgb, dpi: u32) -> Self {
        Self {
            accent,
            dpi,
            hover: HitTarget::None,
            pending_confirm: None,
            dwm_rounded: false,
        }
    }

    fn layout(&self) -> Layout {
        Layout::compute(self.dpi, self.pending_confirm.is_some())
    }

    fn on_escape(&mut self) -> ClickOutcome {
        if self.pending_confirm.is_some() {
            self.pending_confirm = None;
            ClickOutcome::Redraw
        } else {
            ClickOutcome::Close
        }
    }

    fn on_click(&mut self, target: HitTarget) -> ClickOutcome {
        match target {
            HitTarget::None => ClickOutcome::None,
            HitTarget::Close | HitTarget::Cancel => ClickOutcome::Close,
            HitTarget::ConfirmBack => {
                if self.pending_confirm.is_some() {
                    self.pending_confirm = None;
                    ClickOutcome::Redraw
                } else {
                    ClickOutcome::None
                }
            }
            HitTarget::ConfirmOk => {
                if let Some(action) = self.pending_confirm.take() {
                    ClickOutcome::Execute(action)
                } else {
                    ClickOutcome::None
                }
            }
            HitTarget::Tile(idx) => {
                if let Some(&action) = ALL_ACTIONS.get(idx) {
                    if action.confirm_spec().is_some() {
                        self.pending_confirm = Some(action);
                        ClickOutcome::Redraw
                    } else {
                        ClickOutcome::Execute(action)
                    }
                } else {
                    ClickOutcome::None
                }
            }
        }
    }

    fn on_enter(&mut self) -> ClickOutcome {
        if let Some(action) = self.pending_confirm.take() {
            ClickOutcome::Execute(action)
        } else {
            ClickOutcome::None
        }
    }
}

fn backbuffer_needs_realloc(cur_w: i32, cur_h: i32, req_w: i32, req_h: i32) -> bool {
    cur_w != req_w || cur_h != req_h
}

// ---------------------------------------------------------------------------
// Win32 FFI Bindings (zero external crates)
// ---------------------------------------------------------------------------

type HWND = *mut c_void;
type HDC = *mut c_void;
type HBITMAP = *mut c_void;
type HBRUSH = *mut c_void;
type HPEN = *mut c_void;
type HFONT = *mut c_void;
type HGDIOBJ = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HMODULE = *mut c_void;
type HMONITOR = *mut c_void;
type HRGN = *mut c_void;
type LPARAM = isize;
type WPARAM = usize;
type LRESULT = isize;
type BOOL = i32;
type DWORD = u32;
type UINT = u32;
type ATOM = u16;
type COLORREF = u32;
type HRESULT = i32;

const TRUE: BOOL = 1;
const FALSE: BOOL = 0;

const WS_POPUP: DWORD = 0x80000000;
const WS_EX_TOPMOST: DWORD = 0x00000008;
const WS_EX_TOOLWINDOW: DWORD = 0x00000080;

const WM_DESTROY: UINT = 0x0002;
const WM_ACTIVATE: UINT = 0x0006;
const WM_PAINT: UINT = 0x000F;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_SETCURSOR: UINT = 0x0020;
const WM_KEYDOWN: UINT = 0x0100;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_DPICHANGED: UINT = 0x02E0;
const WM_CLOSE: UINT = 0x0010;

const WA_INACTIVE: usize = 0;

const VK_RETURN: WPARAM = 0x0D;
const VK_ESCAPE: WPARAM = 0x1B;

const SW_SHOW: i32 = 5;
const SWP_NOZORDER: UINT = 0x0004;
const SWP_NOACTIVATE: UINT = 0x0010;

const TRANSPARENT: i32 = 1;
const NULL_BRUSH: i32 = 5;
const PS_SOLID: i32 = 0;
const PS_NULL: i32 = 5;
const SRCCOPY: DWORD = 0x00CC0020;

const DT_CENTER: UINT = 0x00000001;
const DT_VCENTER: UINT = 0x00000004;
const DT_SINGLELINE: UINT = 0x00000020;
const DT_NOPREFIX: UINT = 0x00000800;
const DT_END_ELLIPSIS: UINT = 0x00008000;

const FW_NORMAL: i32 = 400;
const FW_SEMIBOLD: i32 = 600;
const DEFAULT_CHARSET: DWORD = 1;
const OUT_DEFAULT_PRECIS: DWORD = 0;
const CLIP_DEFAULT_PRECIS: DWORD = 0;
const CLEARTYPE_QUALITY: DWORD = 5;
const DEFAULT_PITCH: DWORD = 0;

const IDC_ARROW: usize = 32512;
const IDC_HAND: usize = 32649;
const HTCLIENT: isize = 1;

const TME_LEAVE: DWORD = 0x00000002;
const MONITOR_DEFAULTTONEAREST: DWORD = 2;

const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
const DWMWA_BORDER_COLOR: DWORD = 34;
const DWMWCP_ROUND: DWORD = 2;

const GWLP_USERDATA: i32 = -21;
const EWX_LOGOFF: UINT = 0x00000000;

const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

#[repr(C)]
#[derive(Clone, Copy, Default)]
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
struct WNDCLASSEXW {
    cb_size: UINT,
    style: UINT,
    lpfn_wnd_proc: Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: HMODULE,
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
struct MONITORINFO {
    cb_size: DWORD,
    rc_monitor: RECT,
    rc_work: RECT,
    dw_flags: DWORD,
}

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
        menu: *mut c_void,
        instance: HMODULE,
        param: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
    fn ShowWindow(hwnd: HWND, cmd_show: i32) -> BOOL;
    fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    fn SetFocus(hwnd: HWND) -> HWND;
    fn UpdateWindow(hwnd: HWND) -> BOOL;
    fn DestroyWindow(hwnd: HWND) -> BOOL;
    fn PostQuitMessage(exit_code: i32);
    fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> BOOL;
    fn TranslateMessage(msg: *const MSG) -> BOOL;
    fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    fn BeginPaint(hwnd: HWND, ps: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hwnd: HWND, ps: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hwnd: HWND, rect: *const RECT, erase: BOOL) -> BOOL;
    fn LoadCursorW(instance: HMODULE, cursor_name: *const u16) -> HCURSOR;
    fn SetCursor(cursor: HCURSOR) -> HCURSOR;
    fn TrackMouseEvent(tme: *mut TRACKMOUSEEVENT) -> BOOL;
    fn SetWindowPos(
        hwnd: HWND,
        insert_after: HWND,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: UINT,
    ) -> BOOL;
    fn GetCursorPos(pt: *mut POINT) -> BOOL;
    fn MonitorFromPoint(pt: POINT, flags: DWORD) -> HMONITOR;
    fn GetMonitorInfoW(monitor: HMONITOR, mi: *mut MONITORINFO) -> BOOL;
    fn GetWindowLongPtrW(hwnd: HWND, index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: HWND, index: i32, new_long: isize) -> isize;
    fn DrawTextW(hdc: HDC, text: *const u16, count: i32, rect: *mut RECT, format: UINT) -> i32;
    fn SetWindowRgn(hwnd: HWND, hrgn: HRGN, redraw: BOOL) -> i32;
    fn SetProcessDPIAware() -> BOOL;
    fn LockWorkStation() -> BOOL;
    fn ExitWindowsEx(flags: UINT, reason: DWORD) -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn CreateCompatibleBitmap(hdc: HDC, width: i32, height: i32) -> HBITMAP;
    fn SelectObject(hdc: HDC, obj: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(obj: HGDIOBJ) -> BOOL;
    fn BitBlt(
        dst: HDC,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        src: HDC,
        x1: i32,
        y1: i32,
        rop: DWORD,
    ) -> BOOL;
    fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    fn CreatePen(style: i32, width: i32, color: COLORREF) -> HPEN;
    fn GetStockObject(index: i32) -> HGDIOBJ;
    fn RoundRect(
        hdc: HDC,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> BOOL;
    fn Ellipse(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    fn MoveToEx(hdc: HDC, x: i32, y: i32, pt: *mut POINT) -> BOOL;
    fn LineTo(hdc: HDC, x: i32, y: i32) -> BOOL;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: DWORD,
        underline: DWORD,
        strikeout: DWORD,
        charset: DWORD,
        out_precision: DWORD,
        clip_precision: DWORD,
        quality: DWORD,
        pitch_and_family: DWORD,
        face_name: *const u16,
    ) -> HFONT;
    fn CreateRoundRectRgn(
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        w: i32,
        h: i32,
    ) -> HRGN;
    fn GetDeviceCaps(hdc: HDC, index: i32) -> i32;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        attribute: DWORD,
        value: *const c_void,
        value_size: DWORD,
    ) -> HRESULT;
}

#[link(name = "powrprof")]
extern "system" {
    fn SetSuspendState(hibernate: u8, force_critical: u8, disable_wake_event: u8) -> u8;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: HWND,
        operation: *const u16,
        file: *const u16,
        parameters: *const u16,
        directory: *const u16,
        show_cmd: i32,
    ) -> isize;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(module_name: *const u16) -> HMODULE;
    fn GetProcAddress(module: HMODULE, proc_name: *const u8) -> *mut c_void;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn enable_dpi_awareness() {
    unsafe {
        let user32 = GetModuleHandleW(wide("user32.dll").as_ptr());
        if !user32.is_null() {
            let proc = GetProcAddress(user32, b"SetProcessDpiAwarenessContext\0".as_ptr());
            if !proc.is_null() {
                let f: extern "system" fn(isize) -> BOOL = std::mem::transmute(proc);
                if f(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) != 0 {
                    return;
                }
            }
        }
        SetProcessDPIAware();
    }
}

fn get_dpi_for_monitor_point(pt: POINT) -> u32 {
    unsafe {
        let user32 = GetModuleHandleW(wide("user32.dll").as_ptr());
        let shcore = GetModuleHandleW(wide("shcore.dll").as_ptr());
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        if !mon.is_null() && !shcore.is_null() {
            let proc = GetProcAddress(shcore, b"GetDpiForMonitor\0".as_ptr());
            if !proc.is_null() {
                let f: extern "system" fn(HMONITOR, u32, *mut u32, *mut u32) -> HRESULT =
                    std::mem::transmute(proc);
                let mut dpi_x = 96u32;
                let mut dpi_y = 96u32;
                if f(mon, 0, &mut dpi_x, &mut dpi_y) == 0 && dpi_x >= 72 {
                    return dpi_x;
                }
            }
        }
        if !user32.is_null() {
            let proc = GetProcAddress(user32, b"GetDpiForSystem\0".as_ptr());
            if !proc.is_null() {
                let f: extern "system" fn() -> u32 = std::mem::transmute(proc);
                let d = f();
                if d >= 72 {
                    return d;
                }
            }
        }
        // Fallback via screen DC
        let hdc = CreateCompatibleDC(null_mut());
        if !hdc.is_null() {
            const LOGPIXELSX: i32 = 88;
            let d = GetDeviceCaps(hdc, LOGPIXELSX);
            DeleteDC(hdc);
            if d >= 72 {
                return d as u32;
            }
        }
        96
    }
}

fn center_on_cursor_monitor(hwnd: HWND, width: i32, height: i32) {
    unsafe {
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cb_size: std::mem::size_of::<MONITORINFO>() as DWORD,
            rc_monitor: RECT::default(),
            rc_work: RECT::default(),
            dw_flags: 0,
        };
        if GetMonitorInfoW(mon, &mut mi) != 0 {
            let work = mi.rc_work;
            let x = work.left + ((work.right - work.left) - width) / 2;
            let y = work.top + ((work.bottom - work.top) - height) / 2;
            SetWindowPos(hwnd, null_mut(), x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

// ---------------------------------------------------------------------------
// GDI Backbuffer & Font Cache
// ---------------------------------------------------------------------------

struct Backbuffer {
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    width: i32,
    height: i32,
}

impl Backbuffer {
    fn new() -> Self {
        Self {
            mem_dc: null_mut(),
            mem_bmp: null_mut(),
            old_bmp: null_mut(),
            width: 0,
            height: 0,
        }
    }

    unsafe fn ensure(&mut self, ref_dc: HDC, width: i32, height: i32) -> bool {
        if !self.mem_dc.is_null() && !backbuffer_needs_realloc(self.width, self.height, width, height)
        {
            return true;
        }
        self.release();
        let mem_dc = CreateCompatibleDC(ref_dc);
        if mem_dc.is_null() {
            return false;
        }
        let mem_bmp = CreateCompatibleBitmap(ref_dc, width.max(1), height.max(1));
        if mem_bmp.is_null() {
            DeleteDC(mem_dc);
            return false;
        }
        let old_bmp = SelectObject(mem_dc, mem_bmp);
        self.mem_dc = mem_dc;
        self.mem_bmp = mem_bmp;
        self.old_bmp = old_bmp;
        self.width = width;
        self.height = height;
        true
    }

    unsafe fn release(&mut self) {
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
        }
        self.width = 0;
        self.height = 0;
    }
}

struct FontCache {
    dpi: u32,
    title: HFONT,
    subtitle: HFONT,
    tile_label: HFONT,
    tile_sub: HFONT,
    icon_lg: HFONT,
    icon_sm: HFONT,
    btn: HFONT,
    btn_bold: HFONT,
    hint: HFONT,
}

impl FontCache {
    fn new() -> Self {
        Self {
            dpi: 0,
            title: null_mut(),
            subtitle: null_mut(),
            tile_label: null_mut(),
            tile_sub: null_mut(),
            icon_lg: null_mut(),
            icon_sm: null_mut(),
            btn: null_mut(),
            btn_bold: null_mut(),
            hint: null_mut(),
        }
    }

    unsafe fn make_font(face: &str, px: i32, weight: i32) -> HFONT {
        CreateFontW(
            -px,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            DEFAULT_PITCH,
            wide(face).as_ptr(),
        )
    }

    unsafe fn ensure(&mut self, dpi: u32) {
        if self.dpi == dpi && !self.title.is_null() {
            return;
        }
        self.release();
        let s = |v: i32| scale_px(v, dpi);
        let ui = "Segoe UI";
        let icons = "Segoe Fluent Icons";
        self.title = Self::make_font(ui, s(18), FW_SEMIBOLD);
        self.subtitle = Self::make_font(ui, s(12), FW_NORMAL);
        self.tile_label = Self::make_font(ui, s(13), FW_SEMIBOLD);
        self.tile_sub = Self::make_font(ui, s(11), FW_NORMAL);
        self.icon_lg = Self::make_font(icons, s(20), FW_NORMAL);
        self.icon_sm = Self::make_font(icons, s(12), FW_NORMAL);
        self.btn = Self::make_font(ui, s(12), FW_NORMAL);
        self.btn_bold = Self::make_font(ui, s(12), FW_SEMIBOLD);
        self.hint = Self::make_font(ui, s(11), FW_NORMAL);
        self.dpi = dpi;
    }

    unsafe fn release(&mut self) {
        for f in [
            &mut self.title,
            &mut self.subtitle,
            &mut self.tile_label,
            &mut self.tile_sub,
            &mut self.icon_lg,
            &mut self.icon_sm,
            &mut self.btn,
            &mut self.btn_bold,
            &mut self.hint,
        ] {
            if !f.is_null() {
                DeleteObject(*f);
                *f = null_mut();
            }
        }
        self.dpi = 0;
    }
}

struct WindowCtx {
    state: MenuState,
    backbuf: Backbuffer,
    fonts: FontCache,
    tracking_mouse: bool,
    has_been_active: bool,
}

impl WindowCtx {
    fn new(accent: Rgb, dpi: u32) -> Self {
        Self {
            state: MenuState::new(accent, dpi),
            backbuf: Backbuffer::new(),
            fonts: FontCache::new(),
            tracking_mouse: false,
            has_been_active: false,
        }
    }
}

// ---------------------------------------------------------------------------
// GDI Drawing Primitives
// ---------------------------------------------------------------------------

unsafe fn fill_round_rect(
    hdc: HDC,
    rect: BoxRect,
    radius: i32,
    fill: Rgb,
    border: Option<Rgb>,
) {
    let brush = CreateSolidBrush(fill.to_colorref());
    let pen = match border {
        Some(c) => CreatePen(PS_SOLID, 1, c.to_colorref()),
        None => CreatePen(PS_NULL, 0, 0),
    };
    let old_brush = SelectObject(hdc, brush);
    let old_pen = SelectObject(hdc, pen);
    let d = radius * 2;
    RoundRect(hdc, rect.left, rect.top, rect.right, rect.bottom, d, d);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(brush);
    DeleteObject(pen);
}

unsafe fn fill_circle(
    hdc: HDC,
    cx: i32,
    cy: i32,
    r: i32,
    fill: Rgb,
    border: Option<Rgb>,
) {
    let brush = CreateSolidBrush(fill.to_colorref());
    let pen = match border {
        Some(c) => CreatePen(PS_SOLID, 1, c.to_colorref()),
        None => CreatePen(PS_NULL, 0, 0),
    };
    let old_brush = SelectObject(hdc, brush);
    let old_pen = SelectObject(hdc, pen);
    Ellipse(hdc, cx - r, cy - r, cx + r, cy + r);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(brush);
    DeleteObject(pen);
}

unsafe fn draw_hline(hdc: HDC, x1: i32, x2: i32, y: i32, color: Rgb) {
    let pen = CreatePen(PS_SOLID, 1, color.to_colorref());
    let old_pen = SelectObject(hdc, pen);
    MoveToEx(hdc, x1, y, null_mut());
    LineTo(hdc, x2, y);
    SelectObject(hdc, old_pen);
    DeleteObject(pen);
}

unsafe fn draw_text(
    hdc: HDC,
    text: &str,
    font: HFONT,
    color: Rgb,
    rect: BoxRect,
    flags: UINT,
) {
    let old_font = SelectObject(hdc, font);
    SetTextColor(hdc, color.to_colorref());
    let w = wide(text);
    let mut rc = rect.to_win32();
    DrawTextW(hdc, w.as_ptr(), (w.len() - 1) as i32, &mut rc, flags | DT_NOPREFIX);
    SelectObject(hdc, old_font);
}

unsafe fn draw_ui(hdc: HDC, ctx: &mut WindowCtx) {
    let layout = ctx.state.layout();
    let dpi = ctx.state.dpi;
    let accent = ctx.state.accent;
    let s = |v: i32| scale_px(v, dpi);
    ctx.fonts.ensure(dpi);

    SetBkMode(hdc, TRANSPARENT);

    // Card background + border
    let full = BoxRect::new(0, 0, layout.width, layout.height);
    if ctx.state.dwm_rounded {
        // DWM clips outer corners smoothly; fill full surface and draw clean hairline edge.
        let bg_brush = CreateSolidBrush(SURFACE_BG.to_colorref());
        let null_pen = CreatePen(PS_NULL, 0, 0);
        let old_b = SelectObject(hdc, bg_brush);
        let old_p = SelectObject(hdc, null_pen);
        RoundRect(hdc, 0, 0, layout.width + 1, layout.height + 1, 0, 0);
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        DeleteObject(bg_brush);
        DeleteObject(null_pen);

        // Subtle inner border matching DWM border color for consistency.
        let border_pen = CreatePen(PS_SOLID, 1, BORDER_COLOR.to_colorref());
        let hollow = GetStockObject(NULL_BRUSH);
        let old_p2 = SelectObject(hdc, border_pen);
        let old_b2 = SelectObject(hdc, hollow);
        let rad = s(CARD_RADIUS) * 2;
        RoundRect(hdc, 0, 0, layout.width, layout.height, rad, rad);
        SelectObject(hdc, old_p2);
        SelectObject(hdc, old_b2);
        DeleteObject(border_pen);
    } else {
        fill_round_rect(hdc, full, s(CARD_RADIUS), SURFACE_BG, Some(BORDER_COLOR));
    }

    // Header: accent bar + title + subtitle
    let pad_x = s(PAD_X);
    let pad_top = s(PAD_TOP);
    let bar_rect = BoxRect::new(pad_x, pad_top + s(4), pad_x + s(3), pad_top + s(21));
    fill_round_rect(hdc, bar_rect, s(1), accent, None);

    let title_rect = BoxRect::new(
        pad_x + s(12),
        pad_top,
        layout.close_btn.left - s(8),
        pad_top + s(24),
    );
    draw_text(
        hdc,
        "Zasilanie i sesja",
        ctx.fonts.title,
        TEXT_PRIMARY,
        title_rect,
        DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    let sub_rect = BoxRect::new(
        pad_x + s(12),
        pad_top + s(25),
        layout.close_btn.left - s(8),
        pad_top + s(44),
    );
    draw_text(
        hdc,
        "Wybierz akcję systemową lub zarządzaj sesją",
        ctx.fonts.subtitle,
        TEXT_MUTED,
        sub_rect,
        DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    // Close button (top right)
    let close_hover = ctx.state.hover == HitTarget::Close;
    if close_hover {
        fill_round_rect(hdc, layout.close_btn, s(BTN_RADIUS), TILE_HOVER_BG, None);
    }
    draw_text(
        hdc,
        GLYPH_CLOSE,
        ctx.fonts.icon_sm,
        if close_hover { TEXT_PRIMARY } else { TEXT_MUTED },
        layout.close_btn,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // 3x2 Power Action Tiles
    for (idx, action) in ALL_ACTIONS.iter().enumerate() {
        let rect = layout.tiles[idx];
        let hovered = ctx.state.hover == HitTarget::Tile(idx);
        let selected_confirm = ctx.state.pending_confirm == Some(*action);
        let tone = action.tone(accent);

        let bg = if hovered || selected_confirm {
            action.hover_bg()
        } else {
            TILE_BASE_BG
        };
        let border = if hovered || selected_confirm {
            tone.over(SURFACE_BG, 160)
        } else {
            TILE_BORDER_NORMAL
        };

        fill_round_rect(hdc, rect, s(TILE_RADIUS), bg, Some(border));

        let cx = (rect.left + rect.right) / 2;
        let badge_r = s(22);
        let badge_cy = rect.top + s(38);
        let badge_fill = if hovered || selected_confirm {
            tone.over(bg, 48)
        } else {
            tone.over(bg, 26)
        };
        let badge_border = if hovered || selected_confirm {
            tone.over(bg, 100)
        } else {
            tone.over(bg, 52)
        };
        fill_circle(hdc, cx, badge_cy, badge_r, badge_fill, Some(badge_border));

        let icon_rect = BoxRect::new(cx - badge_r, badge_cy - badge_r, cx + badge_r, badge_cy + badge_r);
        draw_text(
            hdc,
            action.glyph(),
            ctx.fonts.icon_lg,
            tone,
            icon_rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        let label_rect = BoxRect::new(
            rect.left + s(8),
            rect.top + s(66),
            rect.right - s(8),
            rect.top + s(86),
        );
        draw_text(
            hdc,
            action.label(),
            ctx.fonts.tile_label,
            TEXT_PRIMARY,
            label_rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        let sub_rect = BoxRect::new(
            rect.left + s(6),
            rect.top + s(86),
            rect.right - s(6),
            rect.top + s(104),
        );
        draw_text(
            hdc,
            action.subtitle(),
            ctx.fonts.tile_sub,
            TEXT_MUTED,
            sub_rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    }

    // Inline two-step confirmation bar
    if let Some(action) = ctx.state.pending_confirm {
        if let Some((ctitle, cdesc, ok_label)) = action.confirm_spec() {
            let tone = action.tone(accent);
            let panel = layout.confirm_panel;
            let panel_bg = tone.over(SURFACE_BG, 38);
            let panel_border = tone.over(SURFACE_BG, 125);
            fill_round_rect(hdc, panel, s(TILE_RADIUS), panel_bg, Some(panel_border));

            let text_right = layout.confirm_back.left - s(12);
            let ctitle_rect = BoxRect::new(
                panel.left + s(14),
                panel.top + s(10),
                text_right,
                panel.top + s(30),
            );
            draw_text(
                hdc,
                ctitle,
                ctx.fonts.tile_label,
                TEXT_PRIMARY,
                ctitle_rect,
                DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );

            let cdesc_rect = BoxRect::new(
                panel.left + s(14),
                panel.top + s(31),
                text_right,
                panel.top + s(50),
            );
            draw_text(
                hdc,
                cdesc,
                ctx.fonts.tile_sub,
                TEXT_MUTED,
                cdesc_rect,
                DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );

            // "Wróć" button
            let back_hover = ctx.state.hover == HitTarget::ConfirmBack;
            fill_round_rect(
                hdc,
                layout.confirm_back,
                s(BTN_RADIUS),
                if back_hover { TILE_HOVER_BG } else { TILE_BASE_BG },
                Some(BORDER_COLOR),
            );
            draw_text(
                hdc,
                "Wróć",
                ctx.fonts.btn,
                TEXT_PRIMARY,
                layout.confirm_back,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            // Confirm action button
            let ok_hover = ctx.state.hover == HitTarget::ConfirmOk;
            let ok_bg = if ok_hover {
                tone.over(WHITE, 220)
            } else {
                tone
            };
            fill_round_rect(hdc, layout.confirm_ok, s(BTN_RADIUS), ok_bg, None);
            draw_text(
                hdc,
                ok_label,
                ctx.fonts.btn_bold,
                WHITE,
                layout.confirm_ok,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }
    }

    // Divider
    draw_hline(hdc, pad_x, layout.width - pad_x, layout.divider_y, BORDER_COLOR);

    // Footer hint + Anuluj button
    let hint_rect = BoxRect::new(
        pad_x,
        layout.cancel_btn.top,
        layout.cancel_btn.left - s(12),
        layout.cancel_btn.bottom,
    );
    let hint_text = if ctx.state.pending_confirm.is_some() {
        "Enter — potwierdź  •  Esc — wróć"
    } else {
        "Esc — zamknij"
    };
    draw_text(
        hdc,
        hint_text,
        ctx.fonts.hint,
        TEXT_HINT,
        hint_rect,
        DT_VCENTER | DT_SINGLELINE,
    );

    let cancel_hover = ctx.state.hover == HitTarget::Cancel;
    fill_round_rect(
        hdc,
        layout.cancel_btn,
        s(BTN_RADIUS),
        if cancel_hover { TILE_HOVER_BG } else { TILE_BASE_BG },
        Some(BORDER_COLOR),
    );
    draw_text(
        hdc,
        "Anuluj",
        ctx.fonts.btn,
        TEXT_PRIMARY,
        layout.cancel_btn,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
}

// ---------------------------------------------------------------------------
// System Power Actions
// ---------------------------------------------------------------------------

fn run_hidden(exe: &str, args: &str) {
    unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(exe).as_ptr(),
            wide(args).as_ptr(),
            null(),
            0, // SW_HIDE
        );
    }
}

fn execute_power_action(action: PowerAction) {
    unsafe {
        match action {
            PowerAction::Lock => {
                LockWorkStation();
            }
            PowerAction::Sleep => {
                SetSuspendState(0, 0, 0);
            }
            PowerAction::Logoff => {
                if ExitWindowsEx(EWX_LOGOFF, 0) == 0 {
                    run_hidden("shutdown.exe", "/l");
                }
            }
            PowerAction::Restart => {
                run_hidden("shutdown.exe", "/r /t 0");
            }
            PowerAction::Shutdown => {
                run_hidden("shutdown.exe", "/s /t 0");
            }
            PowerAction::RestoreExplorer => {
                ShellExecuteW(
                    null_mut(),
                    wide("open").as_ptr(),
                    wide("explorer.exe").as_ptr(),
                    null(),
                    null(),
                    SW_SHOW,
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Window Helpers & WndProc
// ---------------------------------------------------------------------------

unsafe fn apply_window_rounding(hwnd: HWND, width: i32, height: i32, dpi: u32) -> bool {
    let dark: BOOL = TRUE;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &dark as *const _ as *const c_void,
        std::mem::size_of::<BOOL>() as DWORD,
    );

    let pref: DWORD = DWMWCP_ROUND;
    let hr = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &pref as *const _ as *const c_void,
        std::mem::size_of::<DWORD>() as DWORD,
    );
    if hr == 0 {
        let border = BORDER_COLOR.to_colorref();
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border as *const _ as *const c_void,
            std::mem::size_of::<COLORREF>() as DWORD,
        );
        return true;
    }

    let r = scale_px(CARD_RADIUS, dpi) * 2;
    let rgn = CreateRoundRectRgn(0, 0, width + 1, height + 1, r, r);
    if !rgn.is_null() {
        SetWindowRgn(hwnd, rgn, TRUE);
    }
    false
}

unsafe fn resize_and_center(hwnd: HWND, ctx: &mut WindowCtx) {
    let layout = ctx.state.layout();
    center_on_cursor_monitor(hwnd, layout.width, layout.height);
    if !ctx.state.dwm_rounded {
        let r = scale_px(CARD_RADIUS, ctx.state.dpi) * 2;
        let rgn = CreateRoundRectRgn(0, 0, layout.width + 1, layout.height + 1, r, r);
        if !rgn.is_null() {
            SetWindowRgn(hwnd, rgn, TRUE);
        }
    }
    InvalidateRect(hwnd, null(), FALSE);
}

unsafe fn get_ctx(hwnd: HWND) -> Option<&'static mut WindowCtx> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowCtx;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

unsafe fn handle_outcome(hwnd: HWND, ctx: &mut WindowCtx, outcome: ClickOutcome) {
    match outcome {
        ClickOutcome::None => {}
        ClickOutcome::Redraw => {
            resize_and_center(hwnd, ctx);
        }
        ClickOutcome::Close => {
            DestroyWindow(hwnd);
        }
        ClickOutcome::Execute(action) => {
            DestroyWindow(hwnd);
            execute_power_action(action);
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = std::mem::zeroed::<PAINTSTRUCT>();
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(ctx) = get_ctx(hwnd) {
                let layout = ctx.state.layout();
                if ctx.backbuf.ensure(hdc, layout.width, layout.height) {
                    draw_ui(ctx.backbuf.mem_dc, ctx);
                    BitBlt(
                        hdc,
                        0,
                        0,
                        layout.width,
                        layout.height,
                        ctx.backbuf.mem_dc,
                        0,
                        0,
                        SRCCOPY,
                    );
                }
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_SETCURSOR => {
            if (lparam & 0xFFFF) as isize == HTCLIENT {
                if let Some(ctx) = get_ctx(hwnd) {
                    let id = if ctx.state.hover != HitTarget::None {
                        IDC_HAND
                    } else {
                        IDC_ARROW
                    };
                    SetCursor(LoadCursorW(null_mut(), id as *const u16));
                    return 1;
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            if let Some(ctx) = get_ctx(hwnd) {
                if !ctx.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cb_size: std::mem::size_of::<TRACKMOUSEEVENT>() as DWORD,
                        dw_flags: TME_LEAVE,
                        hwnd_track: hwnd,
                        dw_hover_time: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    ctx.tracking_mouse = true;
                }
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                let layout = ctx.state.layout();
                let hit = layout.hit_test(x, y, ctx.state.pending_confirm.is_some());
                if hit != ctx.state.hover {
                    ctx.state.hover = hit;
                    InvalidateRect(hwnd, null(), FALSE);
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Some(ctx) = get_ctx(hwnd) {
                ctx.tracking_mouse = false;
                if ctx.state.hover != HitTarget::None {
                    ctx.state.hover = HitTarget::None;
                    InvalidateRect(hwnd, null(), FALSE);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            if let Some(ctx) = get_ctx(hwnd) {
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                let layout = ctx.state.layout();
                let hit = layout.hit_test(x, y, ctx.state.pending_confirm.is_some());
                let outcome = ctx.state.on_click(hit);
                handle_outcome(hwnd, ctx, outcome);
            }
            0
        }
        WM_KEYDOWN => {
            if let Some(ctx) = get_ctx(hwnd) {
                let outcome = match wparam {
                    VK_ESCAPE => ctx.state.on_escape(),
                    VK_RETURN => ctx.state.on_enter(),
                    _ => ClickOutcome::None,
                };
                handle_outcome(hwnd, ctx, outcome);
            }
            0
        }
        WM_ACTIVATE => {
            if let Some(ctx) = get_ctx(hwnd) {
                if (wparam & 0xFFFF) == WA_INACTIVE {
                    if ctx.has_been_active {
                        DestroyWindow(hwnd);
                    }
                } else {
                    ctx.has_been_active = true;
                }
            }
            0
        }
        WM_DPICHANGED => {
            if let Some(ctx) = get_ctx(hwnd) {
                let new_dpi = (wparam & 0xFFFF) as u32;
                if new_dpi >= 72 {
                    ctx.state.dpi = new_dpi;
                    resize_and_center(hwnd, ctx);
                }
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowCtx;
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let mut ctx = Box::from_raw(ptr);
                ctx.backbuf.release();
                ctx.fonts.release();
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    let accent = parse_accent_from_args(std::env::args().skip(1));
    enable_dpi_awareness();

    unsafe {
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        let dpi = get_dpi_for_monitor_point(pt);

        let hinstance = GetModuleHandleW(null());
        let class_name = wide("FerrisPowerWindowClass");
        let window_title = wide("FerrisPower");

        let wc = WNDCLASSEXW {
            cb_size: std::mem::size_of::<WNDCLASSEXW>() as UINT,
            style: 0,
            lpfn_wnd_proc: Some(wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hinstance,
            h_icon: null_mut(),
            h_cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
            hbr_background: null_mut(),
            lpsz_menu_name: null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: null_mut(),
        };
        RegisterClassExW(&wc);

        let mut ctx = Box::new(WindowCtx::new(accent, dpi));
        let layout = ctx.state.layout();

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            window_title.as_ptr(),
            WS_POPUP,
            0,
            0,
            layout.width,
            layout.height,
            null_mut(),
            null_mut(),
            hinstance,
            null_mut(),
        );
        if hwnd.is_null() {
            return;
        }

        ctx.state.dwm_rounded = apply_window_rounding(hwnd, layout.width, layout.height, dpi);
        let ctx_ptr = Box::into_raw(ctx);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ctx_ptr as isize);

        center_on_cursor_monitor(hwnd, layout.width, layout.height);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
        UpdateWindow(hwnd);

        let mut msg = std::mem::zeroed::<MSG>();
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
    fn test_parse_hex_color() {
        assert_eq!(parse_hex_color("#E05A2B"), Some(Rgb::new(0xE0, 0x5A, 0x2B)));
        assert_eq!(parse_hex_color("1e2124"), Some(Rgb::new(0x1E, 0x21, 0x24)));
        assert_eq!(parse_hex_color("  #33383E "), Some(Rgb::new(0x33, 0x38, 0x3E)));
        assert_eq!(parse_hex_color("#123"), None);
        assert_eq!(parse_hex_color("#GGGGGG"), None);
    }

    #[test]
    fn test_parse_accent_from_args() {
        assert_eq!(
            parse_accent_from_args(["--accent", "#112233"]),
            Rgb::new(0x11, 0x22, 0x33)
        );
        assert_eq!(
            parse_accent_from_args(["--accent=#445566"]),
            Rgb::new(0x44, 0x55, 0x66)
        );
        assert_eq!(parse_accent_from_args(["--unknown", "x"]), DEFAULT_ACCENT);
    }

    #[test]
    fn test_rgb_blend_and_colorref() {
        assert_eq!(Rgb::new(0x1E, 0x21, 0x24).to_colorref(), 0x0024211E);
        assert_eq!(WHITE.over(Rgb::new(0, 0, 0), 0), Rgb::new(0, 0, 0));
        assert_eq!(WHITE.over(Rgb::new(0, 0, 0), 255), WHITE);
    }

    #[test]
    fn test_all_six_tiles_and_hit_testing() {
        assert_eq!(ALL_ACTIONS.len(), 6);
        assert_eq!(ALL_ACTIONS[0].label(), "Zablokuj");
        assert_eq!(ALL_ACTIONS[1].label(), "Uśpij");
        assert_eq!(ALL_ACTIONS[2].label(), "Wyloguj");
        assert_eq!(ALL_ACTIONS[3].label(), "Uruchom ponownie");
        assert_eq!(ALL_ACTIONS[4].label(), "Zamknij");
        assert_eq!(ALL_ACTIONS[5].label(), "Przywróć Explorera");

        let layout = Layout::compute(96, false);
        for (i, rect) in layout.tiles.iter().enumerate() {
            let cx = (rect.left + rect.right) / 2;
            let cy = (rect.top + rect.bottom) / 2;
            assert_eq!(layout.hit_test(cx, cy, false), HitTarget::Tile(i));
        }

        let ccx = (layout.close_btn.left + layout.close_btn.right) / 2;
        let ccy = (layout.close_btn.top + layout.close_btn.bottom) / 2;
        assert_eq!(layout.hit_test(ccx, ccy, false), HitTarget::Close);

        let kcx = (layout.cancel_btn.left + layout.cancel_btn.right) / 2;
        let kcy = (layout.cancel_btn.top + layout.cancel_btn.bottom) / 2;
        assert_eq!(layout.hit_test(kcx, kcy, false), HitTarget::Cancel);
    }

    #[test]
    fn test_confirmation_state_machine() {
        let mut s = MenuState::new(DEFAULT_ACCENT, 96);
        let h_closed = s.layout().height;

        // Safe action executes immediately
        assert_eq!(
            s.on_click(HitTarget::Tile(0)),
            ClickOutcome::Execute(PowerAction::Lock)
        );
        assert_eq!(
            s.on_click(HitTarget::Tile(1)),
            ClickOutcome::Execute(PowerAction::Sleep)
        );
        assert_eq!(
            s.on_click(HitTarget::Tile(5)),
            ClickOutcome::Execute(PowerAction::RestoreExplorer)
        );

        // Destructive action enters inline confirmation and expands height
        assert_eq!(s.on_click(HitTarget::Tile(4)), ClickOutcome::Redraw);
        assert_eq!(s.pending_confirm, Some(PowerAction::Shutdown));
        assert!(s.layout().height > h_closed);

        // Esc cancels confirmation first instead of closing
        assert_eq!(s.on_escape(), ClickOutcome::Redraw);
        assert_eq!(s.pending_confirm, None);

        // Second Esc closes the window
        assert_eq!(s.on_escape(), ClickOutcome::Close);

        // ConfirmOk executes pending destructive action
        assert_eq!(s.on_click(HitTarget::Tile(3)), ClickOutcome::Redraw);
        assert_eq!(
            s.on_click(HitTarget::ConfirmOk),
            ClickOutcome::Execute(PowerAction::Restart)
        );
        assert_eq!(s.pending_confirm, None);

        // ConfirmBack cancels pending action
        assert_eq!(s.on_click(HitTarget::Tile(2)), ClickOutcome::Redraw);
        assert_eq!(s.on_click(HitTarget::ConfirmBack), ClickOutcome::Redraw);
        assert_eq!(s.pending_confirm, None);
    }

    #[test]
    fn test_confirm_hit_targets_when_open() {
        let layout = Layout::compute(144, true);
        let bx = (layout.confirm_back.left + layout.confirm_back.right) / 2;
        let by = (layout.confirm_back.top + layout.confirm_back.bottom) / 2;
        assert_eq!(layout.hit_test(bx, by, true), HitTarget::ConfirmBack);
        assert_eq!(layout.hit_test(bx, by, false), HitTarget::None);

        let ox = (layout.confirm_ok.left + layout.confirm_ok.right) / 2;
        let oy = (layout.confirm_ok.top + layout.confirm_ok.bottom) / 2;
        assert_eq!(layout.hit_test(ox, oy, true), HitTarget::ConfirmOk);
        assert_eq!(layout.hit_test(ox, oy, false), HitTarget::None);
    }

    #[test]
    fn test_backbuffer_needs_realloc() {
        assert!(!backbuffer_needs_realloc(576, 360, 576, 360));
        assert!(backbuffer_needs_realloc(576, 360, 576, 430));
        assert!(backbuffer_needs_realloc(0, 0, 576, 360));
    }
}
