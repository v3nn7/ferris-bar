#![windows_subsystem = "windows"]

use std::ffi::c_void;
use std::ptr::{null, null_mut};

const DEFAULT_TIMEOUT_MS: u32 = 3500;
const DEFAULT_ACCENT: Rgb = Rgb { r: 0xE0, g: 0x5A, b: 0x2B };
const BG_COLOR: Rgb = Rgb { r: 0x12, g: 0x22, b: 0x22 };
const BORDER_COLOR: Rgb = Rgb { r: 0x24, g: 0x3D, b: 0x3D };
const TITLE_COLOR: Rgb = Rgb { r: 0xF0, g: 0xF6, b: 0xF6 };
const MSG_COLOR: Rgb = Rgb { r: 0xB8, g: 0xCE, b: 0xCE };

const TOAST_WIDTH: i32 = 340;
const TOAST_MARGIN: i32 = 14;
const TOAST_RADIUS: i32 = 10;
const STRIPE_WIDTH: i32 = 5;
const PAD_LEFT: i32 = 18;
const PAD_RIGHT: i32 = 16;
const PAD_Y: i32 = 14;
const TITLE_GAP: i32 = 4;
const MIN_HEIGHT: i32 = 74;
const MAX_HEIGHT: i32 = 220;
const TIMER_ID: usize = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rgb {
    r: u8,
    g: u8,
    b: u8,
}

impl Rgb {
    const fn to_colorref(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ToastConfig {
    title: String,
    msg: String,
    timeout_ms: u32,
    accent: Rgb,
}

impl Default for ToastConfig {
    fn default() -> Self {
        Self {
            title: String::from("Ferris Bar"),
            msg: String::new(),
            timeout_ms: DEFAULT_TIMEOUT_MS,
            accent: DEFAULT_ACCENT,
        }
    }
}

fn parse_hex_color(raw: &str) -> Result<Rgb, String> {
    let s = raw.trim();
    let hex = s.strip_prefix('#').unwrap_or(s);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("invalid hex color: {raw}"));
    }
    let r = u8::from_str_radix(&hex[0..2], 16).map_err(|e| e.to_string())?;
    let g = u8::from_str_radix(&hex[2..4], 16).map_err(|e| e.to_string())?;
    let b = u8::from_str_radix(&hex[4..6], 16).map_err(|e| e.to_string())?;
    Ok(Rgb { r, g, b })
}

fn parse_args<I, S>(args: I) -> Result<ToastConfig, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut cfg = ToastConfig::default();
    let mut iter = args.into_iter().map(|s| s.as_ref().to_string());

    while let Some(arg) = iter.next() {
        let (key, inline_val) = match arg.split_once('=') {
            Some((k, v)) if k.starts_with("--") => (k.to_string(), Some(v.to_string())),
            _ => (arg, None),
        };

        let mut next_val = |flag: &str| -> Result<String, String> {
            match inline_val.clone() {
                Some(v) => Ok(v),
                None => iter
                    .next()
                    .ok_or_else(|| format!("missing value for {flag}")),
            }
        };

        match key.as_str() {
            "--title" => cfg.title = next_val("--title")?,
            "--msg" => cfg.msg = next_val("--msg")?,
            "--timeout" => {
                let raw = next_val("--timeout")?;
                let ms: u32 = raw
                    .parse()
                    .map_err(|_| format!("invalid timeout ms: {raw}"))?;
                cfg.timeout_ms = ms.max(100);
            }
            "--accent" => {
                let raw = next_val("--accent")?;
                cfg.accent = parse_hex_color(&raw)?;
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    Ok(cfg)
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn toast_position(work_left: i32, work_top: i32, work_right: i32, work_bottom: i32, w: i32, h: i32) -> (i32, i32) {
    let x = (work_right - w - TOAST_MARGIN).max(work_left);
    let y = (work_bottom - h - TOAST_MARGIN).max(work_top);
    (x, y)
}

// --- Minimal Win32 FFI (user32 / gdi32 / kernel32) ---

type Hwnd = *mut c_void;
type Hdc = *mut c_void;
type Hinstance = *mut c_void;
type Hbrush = *mut c_void;
type Hfont = *mut c_void;
type Hpen = *mut c_void;
type Hrgn = *mut c_void;
type Hgdiobj = *mut c_void;
type Hcursor = *mut c_void;
type Hicon = *mut c_void;
type Hmenu = *mut c_void;
type Wparam = usize;
type Lparam = isize;
type Lresult = isize;
type Bool = i32;

const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;
const WS_POPUP: u32 = 0x8000_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const SW_SHOWNOACTIVATE: i32 = 4;
const SPI_GETWORKAREA: u32 = 0x0030;
const GWLP_USERDATA: i32 = -21;

const WM_DESTROY: u32 = 0x0002;
const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_TIMER: u32 = 0x0113;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_RBUTTONDOWN: u32 = 0x0204;

const DT_LEFT: u32 = 0x0000;
const DT_TOP: u32 = 0x0000;
const DT_WORDBREAK: u32 = 0x0010;
const DT_CALCRECT: u32 = 0x0400;
const DT_NOPREFIX: u32 = 0x0800;
const DT_END_ELLIPSIS: u32 = 0x8000;

const TRANSPARENT: i32 = 1;
const FW_NORMAL: i32 = 400;
const FW_SEMIBOLD: i32 = 600;
const DEFAULT_CHARSET: u32 = 1;
const OUT_DEFAULT_PRECIS: u32 = 0;
const CLIP_DEFAULT_PRECIS: u32 = 0;
const CLEARTYPE_QUALITY: u32 = 5;
const DEFAULT_PITCH: u32 = 0;
const PS_SOLID: i32 = 0;
const IDC_ARROW: usize = 32512;

#[repr(C)]
struct WndClassExW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: Option<unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult>,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: Hinstance,
    h_icon: Hicon,
    h_cursor: Hcursor,
    hbr_background: Hbrush,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: Hicon,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Msg {
    hwnd: Hwnd,
    message: u32,
    w_param: Wparam,
    l_param: Lparam,
    time: u32,
    pt: Point,
}

#[repr(C)]
struct PaintStruct {
    hdc: Hdc,
    f_erase: Bool,
    rc_paint: Rect,
    f_restore: Bool,
    f_inc_update: Bool,
    rgb_reserved: [u8; 32],
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> Hinstance;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WndClassExW) -> u16;
    fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        hwnd_parent: Hwnd,
        h_menu: Hmenu,
        h_instance: Hinstance,
        lp_param: *mut c_void,
    ) -> Hwnd;
    fn DefWindowProcW(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult;
    fn ShowWindow(hwnd: Hwnd, n_cmd_show: i32) -> Bool;
    fn UpdateWindow(hwnd: Hwnd) -> Bool;
    fn DestroyWindow(hwnd: Hwnd) -> Bool;
    fn PostQuitMessage(n_exit_code: i32);
    fn GetMessageW(lp_msg: *mut Msg, hwnd: Hwnd, msg_min: u32, msg_max: u32) -> Bool;
    fn TranslateMessage(lp_msg: *const Msg) -> Bool;
    fn DispatchMessageW(lp_msg: *const Msg) -> Lresult;
    fn BeginPaint(hwnd: Hwnd, lp_paint: *mut PaintStruct) -> Hdc;
    fn EndPaint(hwnd: Hwnd, lp_paint: *const PaintStruct) -> Bool;
    fn GetClientRect(hwnd: Hwnd, lp_rect: *mut Rect) -> Bool;
    fn FillRect(hdc: Hdc, lprc: *const Rect, hbr: Hbrush) -> i32;
    fn DrawTextW(hdc: Hdc, lpch_text: *const u16, cch_text: i32, lprc: *mut Rect, format: u32) -> i32;
    fn SetTimer(hwnd: Hwnd, id_event: usize, elapse: u32, timer_func: *const c_void) -> usize;
    fn KillTimer(hwnd: Hwnd, id_event: usize) -> Bool;
    fn SystemParametersInfoW(ui_action: u32, ui_param: u32, pv_param: *mut c_void, f_win_ini: u32) -> Bool;
    fn SetWindowRgn(hwnd: Hwnd, h_rgn: Hrgn, b_redraw: Bool) -> i32;
    fn LoadCursorW(h_instance: Hinstance, lp_cursor_name: *const u16) -> Hcursor;
    fn GetWindowLongPtrW(hwnd: Hwnd, n_index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: Hwnd, n_index: i32, dw_new_long: isize) -> isize;
    fn GetDC(hwnd: Hwnd) -> Hdc;
    fn ReleaseDC(hwnd: Hwnd, hdc: Hdc) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: u32) -> Hbrush;
    fn CreatePen(i_style: i32, c_width: i32, color: u32) -> Hpen;
    fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> Hrgn;
    fn RoundRect(hdc: Hdc, left: i32, top: i32, right: i32, bottom: i32, w: i32, h: i32) -> Bool;
    fn CreateFontW(
        c_height: i32,
        c_width: i32,
        c_escapement: i32,
        c_orientation: i32,
        c_weight: i32,
        b_italic: u32,
        b_underline: u32,
        b_strike_out: u32,
        i_char_set: u32,
        i_out_precision: u32,
        i_clip_precision: u32,
        i_quality: u32,
        i_pitch_and_family: u32,
        psz_face_name: *const u16,
    ) -> Hfont;
    fn SelectObject(hdc: Hdc, h: Hgdiobj) -> Hgdiobj;
    fn DeleteObject(ho: Hgdiobj) -> Bool;
    fn SetBkMode(hdc: Hdc, mode: i32) -> i32;
    fn SetTextColor(hdc: Hdc, color: u32) -> u32;
}

struct ToastState {
    title_w: Vec<u16>,
    msg_w: Vec<u16>,
    accent: Rgb,
    title_font: Hfont,
    msg_font: Hfont,
    title_h: i32,
}

unsafe fn create_segoe_font(height: i32, weight: i32) -> Hfont {
    let face = to_wide("Segoe UI");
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
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY,
        DEFAULT_PITCH,
        face.as_ptr(),
    )
}

unsafe fn measure_text_height(hdc: Hdc, font: Hfont, text_w: &[u16], width: i32, flags: u32) -> i32 {
    if text_w.len() <= 1 {
        return 0;
    }
    let old = SelectObject(hdc, font);
    let mut rc = Rect {
        left: 0,
        top: 0,
        right: width,
        bottom: 0,
    };
    DrawTextW(hdc, text_w.as_ptr(), (text_w.len() - 1) as i32, &mut rc, flags | DT_CALCRECT);
    SelectObject(hdc, old);
    rc.bottom - rc.top
}

unsafe extern "system" fn wnd_proc(hwnd: Hwnd, msg: u32, w_param: Wparam, l_param: Lparam) -> Lresult {
    match msg {
        WM_ERASEBKGND => 1,
        WM_TIMER => {
            KillTimer(hwnd, TIMER_ID);
            DestroyWindow(hwnd);
            0
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
            KillTimer(hwnd, TIMER_ID);
            DestroyWindow(hwnd);
            0
        }
        WM_PAINT => {
            let mut ps: PaintStruct = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const ToastState;
            if !state_ptr.is_null() {
                let state = &*state_ptr;
                let mut rc = Rect::default();
                GetClientRect(hwnd, &mut rc);

                let bg_brush = CreateSolidBrush(BG_COLOR.to_colorref());
                let border_pen = CreatePen(PS_SOLID, 1, BORDER_COLOR.to_colorref());
                let old_brush = SelectObject(hdc, bg_brush);
                let old_pen = SelectObject(hdc, border_pen);
                RoundRect(hdc, 0, 0, rc.right, rc.bottom, TOAST_RADIUS * 2, TOAST_RADIUS * 2);
                SelectObject(hdc, old_pen);
                SelectObject(hdc, old_brush);
                DeleteObject(border_pen);
                DeleteObject(bg_brush);

                // Left accent stripe (clipped cleanly by window rounded region)
                let accent_brush = CreateSolidBrush(state.accent.to_colorref());
                let stripe_rc = Rect {
                    left: 0,
                    top: 0,
                    right: STRIPE_WIDTH,
                    bottom: rc.bottom,
                };
                FillRect(hdc, &stripe_rc, accent_brush);
                DeleteObject(accent_brush);

                SetBkMode(hdc, TRANSPARENT);
                let mut y = PAD_Y;
                let text_left = PAD_LEFT;
                let text_right = rc.right - PAD_RIGHT;

                if state.title_w.len() > 1 {
                    let old_font = SelectObject(hdc, state.title_font);
                    SetTextColor(hdc, TITLE_COLOR.to_colorref());
                    let mut trc = Rect {
                        left: text_left,
                        top: y,
                        right: text_right,
                        bottom: y + state.title_h + 2,
                    };
                    DrawTextW(
                        hdc,
                        state.title_w.as_ptr(),
                        (state.title_w.len() - 1) as i32,
                        &mut trc,
                        DT_LEFT | DT_TOP | DT_NOPREFIX | DT_END_ELLIPSIS,
                    );
                    SelectObject(hdc, old_font);
                    y += state.title_h + TITLE_GAP;
                }

                if state.msg_w.len() > 1 {
                    let old_font = SelectObject(hdc, state.msg_font);
                    SetTextColor(hdc, MSG_COLOR.to_colorref());
                    let mut mrc = Rect {
                        left: text_left,
                        top: y,
                        right: text_right,
                        bottom: rc.bottom - PAD_Y + 2,
                    };
                    DrawTextW(
                        hdc,
                        state.msg_w.as_ptr(),
                        (state.msg_w.len() - 1) as i32,
                        &mut mrc,
                        DT_LEFT | DT_TOP | DT_WORDBREAK | DT_NOPREFIX | DT_END_ELLIPSIS,
                    );
                    SelectObject(hdc, old_font);
                }
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w_param, l_param),
    }
}

fn show_toast(cfg: ToastConfig) {
    unsafe {
        let h_instance = GetModuleHandleW(null());
        let class_name = to_wide("FerrisToastWindowClass");
        let wc = WndClassExW {
            cb_size: std::mem::size_of::<WndClassExW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfn_wnd_proc: Some(wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance,
            h_icon: null_mut(),
            h_cursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
            hbr_background: null_mut(),
            lpsz_menu_name: null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: null_mut(),
        };
        RegisterClassExW(&wc);

        let title_w = to_wide(&cfg.title);
        let msg_w = to_wide(&cfg.msg);
        let title_font = create_segoe_font(-15, FW_SEMIBOLD);
        let msg_font = create_segoe_font(-13, FW_NORMAL);

        let text_width = TOAST_WIDTH - PAD_LEFT - PAD_RIGHT;
        let screen_dc = GetDC(null_mut());
        let title_h = measure_text_height(
            screen_dc,
            title_font,
            &title_w,
            text_width,
            DT_LEFT | DT_TOP | DT_NOPREFIX,
        );
        let msg_h = measure_text_height(
            screen_dc,
            msg_font,
            &msg_w,
            text_width,
            DT_LEFT | DT_TOP | DT_WORDBREAK | DT_NOPREFIX,
        );
        ReleaseDC(null_mut(), screen_dc);

        let gap = if title_h > 0 && msg_h > 0 { TITLE_GAP } else { 0 };
        let height = (PAD_Y * 2 + title_h + gap + msg_h).clamp(MIN_HEIGHT, MAX_HEIGHT);

        let mut work = Rect::default();
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            &mut work as *mut Rect as *mut c_void,
            0,
        );
        let (x, y) = toast_position(work.left, work.top, work.right, work.bottom, TOAST_WIDTH, height);

        let state = Box::new(ToastState {
            title_w,
            msg_w,
            accent: cfg.accent,
            title_font,
            msg_font,
            title_h,
        });

        let win_title = to_wide("ferris-toast");
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            win_title.as_ptr(),
            WS_POPUP,
            x,
            y,
            TOAST_WIDTH,
            height,
            null_mut(),
            null_mut(),
            h_instance,
            null_mut(),
        );

        if !hwnd.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
            let rgn = CreateRoundRectRgn(0, 0, TOAST_WIDTH + 1, height + 1, TOAST_RADIUS * 2, TOAST_RADIUS * 2);
            if !rgn.is_null() {
                SetWindowRgn(hwnd, rgn, 1);
            }
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            UpdateWindow(hwnd);
            SetTimer(hwnd, TIMER_ID, cfg.timeout_ms, null());

            let mut msg: Msg = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            let raw = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ToastState;
            if !raw.is_null() {
                let s = Box::from_raw(raw);
                DeleteObject(s.title_font);
                DeleteObject(s.msg_font);
            }
        } else {
            DeleteObject(state.title_font);
            DeleteObject(state.msg_font);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Ok(cfg) = parse_args(args) {
        if !cfg.title.is_empty() || !cfg.msg.is_empty() {
            show_toast(cfg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hex_with_hash() {
        let c = parse_hex_color("#E05A2B").unwrap();
        assert_eq!(c, Rgb { r: 0xE0, g: 0x5A, b: 0x2B });
        assert_eq!(c.to_colorref(), 0x002B_5AE0);
    }

    #[test]
    fn parse_hex_without_hash_lowercase() {
        assert_eq!(
            parse_hex_color("122222").unwrap(),
            Rgb { r: 0x12, g: 0x22, b: 0x22 }
        );
        assert_eq!(
            parse_hex_color("ff00aa").unwrap(),
            Rgb { r: 0xFF, g: 0x00, b: 0xAA }
        );
    }

    #[test]
    fn parse_hex_rejects_invalid() {
        assert!(parse_hex_color("#FFF").is_err());
        assert!(parse_hex_color("ZZZZZZ").is_err());
        assert!(parse_hex_color("").is_err());
        assert!(parse_hex_color("#1234567").is_err());
    }

    #[test]
    fn parse_args_defaults_and_flags() {
        let cfg = parse_args(["--title", "Hello", "--msg", "World"]).unwrap();
        assert_eq!(cfg.title, "Hello");
        assert_eq!(cfg.msg, "World");
        assert_eq!(cfg.timeout_ms, DEFAULT_TIMEOUT_MS);
        assert_eq!(cfg.accent, DEFAULT_ACCENT);
    }

    #[test]
    fn parse_args_all_flags_and_equals() {
        let cfg = parse_args([
            "--title=Build",
            "--msg",
            "Release complete",
            "--timeout=5000",
            "--accent",
            "#22AA88",
        ])
        .unwrap();
        assert_eq!(cfg.title, "Build");
        assert_eq!(cfg.msg, "Release complete");
        assert_eq!(cfg.timeout_ms, 5000);
        assert_eq!(cfg.accent, Rgb { r: 0x22, g: 0xAA, b: 0x88 });
    }

    #[test]
    fn parse_args_clamps_small_timeout() {
        let cfg = parse_args(["--title", "T", "--timeout", "10"]).unwrap();
        assert_eq!(cfg.timeout_ms, 100);
    }

    #[test]
    fn parse_args_errors() {
        assert!(parse_args(["--unknown", "x"]).is_err());
        assert!(parse_args(["--title"]).is_err());
        assert!(parse_args(["--timeout", "abc"]).is_err());
        assert!(parse_args(["--accent", "bad"]).is_err());
    }

    #[test]
    fn bottom_right_position_respects_work_area() {
        let (x, y) = toast_position(0, 0, 1920, 1040, 340, 80);
        assert_eq!((x, y), (1566, 946));
    }
}
