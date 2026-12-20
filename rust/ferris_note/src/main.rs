#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(non_snake_case, non_camel_case_types, dead_code, clippy::missing_safety_doc)]

use std::ffi::{c_void, OsStr};
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;

// ---------------------------------------------------------------------------
// Theme palette (COLORREF = 0x00BBGGRR) — Dark Fluent 2
// ---------------------------------------------------------------------------
const COL_BG_EDITOR: u32 = 0x00191919; // #191919
const COL_BG_BAR: u32 = 0x00202020; // #202020
const COL_BORDER: u32 = 0x00303030; // #303030
const COL_BTN_HOVER: u32 = 0x002D2D2D; // #2D2D2D
const COL_BTN_PRESS: u32 = 0x003A3A3A; // #3A3A3A
const COL_TEXT: u32 = 0x00E6E6E6; // #E6E6E6
const COL_TEXT_MUTED: u32 = 0x009A9A9A; // #9A9A9A
const COL_ACCENT: u32 = 0x00FFCD60; // #60CDFF (Fluent blue)

// ---------------------------------------------------------------------------
// Win32 types & constants
// ---------------------------------------------------------------------------
type BOOL = i32;
type UINT = u32;
type DWORD = u32;
type WORD = u16;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type HWND = *mut c_void;
type HDC = *mut c_void;
type HINSTANCE = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HBRUSH = *mut c_void;
type HFONT = *mut c_void;
type HGDIOBJ = *mut c_void;
type HPEN = *mut c_void;
type HMENU = *mut c_void;
type WndProc = unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT;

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
    w_param: WPARAM,
    l_param: LPARAM,
    time: DWORD,
    pt: POINT,
}

#[repr(C)]
struct WNDCLASSEXW {
    cb_size: UINT,
    style: UINT,
    lpfn_wnd_proc: Option<WndProc>,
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
struct TRACKMOUSEEVENT {
    cb_size: DWORD,
    dw_flags: DWORD,
    hwnd_track: HWND,
    dw_hover_time: DWORD,
}

#[repr(C)]
struct OPENFILENAMEW {
    l_struct_size: DWORD,
    hwnd_owner: HWND,
    h_instance: HINSTANCE,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: DWORD,
    n_filter_index: DWORD,
    lpstr_file: *mut u16,
    n_max_file: DWORD,
    lpstr_file_title: *mut u16,
    n_max_file_title: DWORD,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: DWORD,
    n_file_offset: WORD,
    n_file_extension: WORD,
    lpstr_def_ext: *const u16,
    l_cust_data: LPARAM,
    lpfn_hook: usize,
    lp_template_name: *const u16,
    pv_reserved: *mut c_void,
    dw_reserved: DWORD,
    flags_ex: DWORD,
}

// Window styles
const WS_OVERLAPPEDWINDOW: DWORD = 0x00CF_0000;
const WS_CHILD: DWORD = 0x4000_0000;
const WS_VISIBLE: DWORD = 0x1000_0000;
const WS_VSCROLL: DWORD = 0x0020_0000;
const WS_HSCROLL: DWORD = 0x0010_0000;
const WS_CLIPCHILDREN: DWORD = 0x0200_0000;

// Edit styles & messages
const ES_MULTILINE: DWORD = 0x0004;
const ES_AUTOVSCROLL: DWORD = 0x0040;
const ES_AUTOHSCROLL: DWORD = 0x0080;
const ES_NOHIDESEL: DWORD = 0x0100;
const ES_WANTRETURN: DWORD = 0x1000;

const EM_GETSEL: UINT = 0x00B0;
const EM_SETSEL: UINT = 0x00B1;
const EM_SETRECT: UINT = 0x00B3;
const EM_LINEFROMCHAR: UINT = 0x00C9;
const EM_LINEINDEX: UINT = 0x00BB;
const EM_SETLIMITTEXT: UINT = 0x00C5;
const EM_REPLACESEL: UINT = 0x00C2;
const EN_CHANGE: WORD = 0x0300;

// Window messages
const WM_CREATE: UINT = 0x0001;
const WM_DESTROY: UINT = 0x0002;
const WM_SIZE: UINT = 0x0005;
const WM_SETFOCUS: UINT = 0x0007;
const WM_PAINT: UINT = 0x000F;
const WM_CLOSE: UINT = 0x0010;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_SETFONT: UINT = 0x0030;
const WM_GETMINMAXINFO: UINT = 0x0024;
const WM_KEYDOWN: UINT = 0x0100;
const WM_KEYUP: UINT = 0x0101;
const WM_CHAR: UINT = 0x0102;
const WM_COMMAND: UINT = 0x0111;
const WM_CTLCOLOREDIT: UINT = 0x0133;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_CUT: UINT = 0x0300;
const WM_PASTE: UINT = 0x0302;
const WM_CLEAR: UINT = 0x0303;
const WM_UNDO: UINT = 0x0304;
const WM_USER: UINT = 0x0400;
const WM_APP_UPDATE_STATUS: UINT = WM_USER + 10;

// Misc Win32 constants
const CW_USEDEFAULT: i32 = 0x8000_0000u32 as i32;
const SW_SHOW: i32 = 5;
const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;
const IDC_ARROW: *const u16 = 32512 as *const u16;
const IDI_APPLICATION: *const u16 = 32512 as *const u16;
const GWLP_WNDPROC: i32 = -4;
const GWLP_USERDATA: i32 = -21;
const TRANSPARENT: i32 = 1;
const CLEARTYPE_QUALITY: DWORD = 5;
const DEFAULT_CHARSET: DWORD = 1;
const FW_NORMAL: i32 = 400;
const FW_SEMIBOLD: i32 = 600;
const PS_SOLID: i32 = 0;
const LOGPIXELSY: i32 = 90;
const TME_LEAVE: DWORD = 0x0000_0002;

const DT_LEFT: UINT = 0x0000_0000;
const DT_CENTER: UINT = 0x0000_0001;
const DT_RIGHT: UINT = 0x0000_0002;
const DT_VCENTER: UINT = 0x0000_0004;
const DT_SINGLELINE: UINT = 0x0000_0020;
const DT_END_ELLIPSIS: UINT = 0x0000_8000;
const DT_NOPREFIX: UINT = 0x0000_0800;

const VK_CONTROL: i32 = 0x11;
const VK_SHIFT: i32 = 0x10;
const VK_TAB: WPARAM = 0x09;

const MB_YESNOCANCEL: UINT = 0x0000_0003;
const MB_OK: UINT = 0x0000_0000;
const MB_ICONWARNING: UINT = 0x0000_0030;
const MB_ICONERROR: UINT = 0x0000_0010;
const IDYES: i32 = 6;
const IDNO: i32 = 7;

const OFN_FILEMUSTEXIST: DWORD = 0x0000_1000;
const OFN_PATHMUSTEXIST: DWORD = 0x0000_0800;
const OFN_OVERWRITEPROMPT: DWORD = 0x0000_0002;
const OFN_HIDEREADONLY: DWORD = 0x0000_0004;

// DWM attributes
const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
const DWMWA_BORDER_COLOR: DWORD = 34;
const DWMWA_CAPTION_COLOR: DWORD = 35;
const DWMWA_TEXT_COLOR: DWORD = 36;
const DWMWCP_ROUND: DWORD = 2;

const ID_EDIT: usize = 101;
const MAX_PATH_BUF: usize = 32768;

// Layout base dimensions (at 96 DPI)
const BASE_TOP_BAR_H: i32 = 38;
const BASE_STATUS_BAR_H: i32 = 26;
const BASE_PAD_X: i32 = 14;
const BASE_PAD_Y: i32 = 10;

// ---------------------------------------------------------------------------
// Win32 FFI imports
// ---------------------------------------------------------------------------
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
    fn MulDiv(n_number: i32, n_numerator: i32, n_denominator: i32) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn SetProcessDPIAware() -> BOOL;
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> WORD;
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
    fn DefWindowProcW(h_wnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
    fn CallWindowProcW(
        lp_prev_wnd_func: WndProc,
        h_wnd: HWND,
        msg: UINT,
        w_param: WPARAM,
        l_param: LPARAM,
    ) -> LRESULT;
    fn ShowWindow(h_wnd: HWND, n_cmd_show: i32) -> BOOL;
    fn UpdateWindow(h_wnd: HWND) -> BOOL;
    fn GetMessageW(lp_msg: *mut MSG, h_wnd: HWND, w_msg_filter_min: UINT, w_msg_filter_max: UINT) -> BOOL;
    fn TranslateMessage(lp_msg: *const MSG) -> BOOL;
    fn DispatchMessageW(lp_msg: *const MSG) -> LRESULT;
    fn PostQuitMessage(n_exit_code: i32);
    fn DestroyWindow(h_wnd: HWND) -> BOOL;
    fn LoadCursorW(h_instance: HINSTANCE, lp_cursor_name: *const u16) -> HCURSOR;
    fn LoadIconW(h_instance: HINSTANCE, lp_icon_name: *const u16) -> HICON;
    fn BeginPaint(h_wnd: HWND, lp_paint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(h_wnd: HWND, lp_paint: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(h_wnd: HWND, lp_rect: *const RECT, b_erase: BOOL) -> BOOL;
    fn GetClientRect(h_wnd: HWND, lp_rect: *mut RECT) -> BOOL;
    fn MoveWindow(h_wnd: HWND, x: i32, y: i32, n_width: i32, n_height: i32, b_repaint: BOOL) -> BOOL;
    fn SetFocus(h_wnd: HWND) -> HWND;
    fn SetWindowTextW(h_wnd: HWND, lp_string: *const u16) -> BOOL;
    fn GetWindowTextW(h_wnd: HWND, lp_string: *mut u16, n_max_count: i32) -> i32;
    fn GetWindowTextLengthW(h_wnd: HWND) -> i32;
    fn SendMessageW(h_wnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
    fn PostMessageW(h_wnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> BOOL;
    fn GetKeyState(n_virt_key: i32) -> i16;
    fn GetWindowLongPtrW(h_wnd: HWND, n_index: i32) -> isize;
    fn SetWindowLongPtrW(h_wnd: HWND, n_index: i32, dw_new_long: isize) -> isize;
    fn GetDC(h_wnd: HWND) -> HDC;
    fn ReleaseDC(h_wnd: HWND, h_dc: HDC) -> i32;
    fn FillRect(h_dc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn DrawTextW(h_dc: HDC, lpch_text: *const u16, cch_text: i32, lprc: *mut RECT, format: UINT) -> i32;
    fn MessageBoxW(h_wnd: HWND, lp_text: *const u16, lp_caption: *const u16, u_type: UINT) -> i32;
    fn TrackMouseEvent(lp_event_track: *mut TRACKMOUSEEVENT) -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: DWORD) -> HBRUSH;
    fn CreatePen(i_style: i32, c_width: i32, color: DWORD) -> HPEN;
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
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    fn SetTextColor(hdc: HDC, color: DWORD) -> DWORD;
    fn SetBkColor(hdc: HDC, color: DWORD) -> DWORD;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn MoveToEx(hdc: HDC, x: i32, y: i32, lppt: *mut POINT) -> BOOL;
    fn LineTo(hdc: HDC, x: i32, y: i32) -> BOOL;
    fn RoundRect(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32, width: i32, height: i32) -> BOOL;
    fn GetDeviceCaps(hdc: HDC, index: i32) -> i32;
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(lpofn: *mut OPENFILENAMEW) -> BOOL;
    fn GetSaveFileNameW(lpofn: *mut OPENFILENAMEW) -> BOOL;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dw_attribute: DWORD,
        pv_attribute: *const c_void,
        cb_attribute: DWORD,
    ) -> i32;
}

// ---------------------------------------------------------------------------
// Pure-Rust helpers (unit-tested)
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineEnding {
    Crlf,
    Lf,
}

impl LineEnding {
    fn as_str(self) -> &'static str {
        match self {
            LineEnding::Crlf => "CRLF",
            LineEnding::Lf => "LF",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToolbarAction {
    New,
    Open,
    Save,
    SaveAs,
}

#[derive(Clone, Copy, Debug)]
struct ToolbarButton {
    action: ToolbarAction,
    label: &'static str,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn from_wide_slice(s: &[u16]) -> String {
    let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..end])
}

fn detect_line_ending(text: &str) -> LineEnding {
    if text.contains("\r\n") {
        LineEnding::Crlf
    } else if text.contains('\n') {
        LineEnding::Lf
    } else {
        LineEnding::Crlf
    }
}

fn normalize_to_crlf(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev_cr = false;
    for ch in text.chars() {
        if ch == '\n' {
            if !prev_cr {
                out.push('\r');
            }
            out.push('\n');
            prev_cr = false;
        } else if ch == '\r' {
            out.push('\r');
            prev_cr = true;
        } else {
            if prev_cr {
                out.push('\n');
                prev_cr = false;
            }
            out.push(ch);
        }
    }
    if prev_cr {
        out.push('\n');
    }
    out
}

fn apply_line_ending(crlf_text: &str, target: LineEnding) -> String {
    match target {
        LineEnding::Crlf => normalize_to_crlf(crlf_text),
        LineEnding::Lf => crlf_text.replace("\r\n", "\n").replace('\r', "\n"),
    }
}

fn decode_utf8_file(bytes: &[u8]) -> (String, bool) {
    let (slice, had_bom) = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        (&bytes[3..], true)
    } else {
        (bytes, false)
    };
    (String::from_utf8_lossy(slice).into_owned(), had_bom)
}

fn encode_utf8_file(text: &str, write_bom: bool) -> Vec<u8> {
    if write_bom {
        let mut out = Vec::with_capacity(3 + text.len());
        out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
        out.extend_from_slice(text.as_bytes());
        out
    } else {
        text.as_bytes().to_vec()
    }
}

fn format_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn format_title(path: Option<&Path>, dirty: bool) -> String {
    let name = path
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Untitled".to_string());
    if dirty {
        format!("{name} * — ferris-note")
    } else {
        format!("{name} — ferris-note")
    }
}

fn display_filename(path: Option<&Path>) -> String {
    path.and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Untitled".to_string())
}

fn build_toolbar_buttons(top_bar_h: i32, scale: impl Fn(i32) -> i32) -> [ToolbarButton; 4] {
    let specs = [
        (ToolbarAction::New, "New", 54),
        (ToolbarAction::Open, "Open", 60),
        (ToolbarAction::Save, "Save", 58),
        (ToolbarAction::SaveAs, "Save As", 74),
    ];
    let pad_y = scale(5);
    let mut x = scale(8);
    let gap = scale(4);
    let top = pad_y;
    let bottom = top_bar_h - pad_y;
    let mut btns = [ToolbarButton {
        action: ToolbarAction::New,
        label: "",
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    }; 4];
    for (i, (action, label, w)) in specs.iter().enumerate() {
        let bw = scale(*w);
        btns[i] = ToolbarButton {
            action: *action,
            label,
            left: x,
            top,
            right: x + bw,
            bottom,
        };
        x += bw + gap;
    }
    btns
}

fn hit_test_toolbar(buttons: &[ToolbarButton], x: i32, y: i32) -> Option<usize> {
    buttons
        .iter()
        .position(|b| x >= b.left && x < b.right && y >= b.top && y < b.bottom)
}

#[cfg(test)]
fn compute_line_col(text: &str, char_pos: usize) -> (usize, usize) {
    let mut line = 1usize;
    let mut col = 1usize;
    for (i, ch) in text.chars().enumerate() {
        if i >= char_pos {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else if ch != '\r' {
            col += 1;
        }
    }
    (line, col)
}

// ---------------------------------------------------------------------------
// Application state
// ---------------------------------------------------------------------------
struct AppState {
    hwnd: HWND,
    edit_hwnd: HWND,
    orig_edit_proc: Option<WndProc>,
    dpi: i32,
    top_bar_h: i32,
    status_bar_h: i32,

    // GDI resources
    font_editor: HFONT,
    font_ui: HFONT,
    font_ui_bold: HFONT,
    br_editor: HBRUSH,
    br_bar: HBRUSH,
    br_hover: HBRUSH,
    br_press: HBRUSH,
    pen_border: HPEN,

    // Document state
    file_path: Option<PathBuf>,
    dirty: bool,
    suppress_change: bool,
    line_ending: LineEnding,
    has_bom: bool,
    line: usize,
    col: usize,
    size_bytes: usize,
    status_note: String,

    // Toolbar interaction
    buttons: [ToolbarButton; 4],
    hover_btn: Option<usize>,
    press_btn: Option<usize>,
    tracking_mouse: bool,
}

impl AppState {
    fn scale(&self, px: i32) -> i32 {
        unsafe { MulDiv(px, self.dpi, 96) }
    }

    fn refresh_title(&self) {
        let title = to_wide(&format_title(self.file_path.as_deref(), self.dirty));
        unsafe {
            SetWindowTextW(self.hwnd, title.as_ptr());
        }
    }

    fn invalidate_bars(&self) {
        let mut rc = RECT::default();
        unsafe {
            GetClientRect(self.hwnd, &mut rc);
        }
        let top_rc = RECT {
            left: 0,
            top: 0,
            right: rc.right,
            bottom: self.top_bar_h,
        };
        let bot_rc = RECT {
            left: 0,
            top: (rc.bottom - self.status_bar_h).max(0),
            right: rc.right,
            bottom: rc.bottom,
        };
        unsafe {
            InvalidateRect(self.hwnd, &top_rc, 0);
            InvalidateRect(self.hwnd, &bot_rc, 0);
        }
    }

    fn update_caret_and_size(&mut self) {
        if self.edit_hwnd.is_null() {
            return;
        }
        unsafe {
            let mut sel_start: DWORD = 0;
            let mut sel_end: DWORD = 0;
            SendMessageW(
                self.edit_hwnd,
                EM_GETSEL,
                &mut sel_start as *mut DWORD as WPARAM,
                &mut sel_end as *mut DWORD as LPARAM,
            );
            let line_idx = SendMessageW(self.edit_hwnd, EM_LINEFROMCHAR, sel_end as WPARAM, 0) as isize;
            let line_start = SendMessageW(self.edit_hwnd, EM_LINEINDEX, line_idx as WPARAM, 0) as isize;
            self.line = (line_idx.max(0) as usize) + 1;
            self.col = ((sel_end as isize - line_start).max(0) as usize) + 1;

            let len_utf16 = GetWindowTextLengthW(self.edit_hwnd);
            if len_utf16 <= 0 {
                self.size_bytes = 0;
            } else {
                // Fast approximate check for small/medium files: exact UTF-8 byte count
                if len_utf16 <= 262_144 {
                    let text = self.get_editor_text();
                    self.size_bytes = text.len();
                } else {
                    self.size_bytes = len_utf16 as usize;
                }
            }
        }
        self.invalidate_bars();
    }

    fn get_editor_text(&self) -> String {
        unsafe {
            let len = GetWindowTextLengthW(self.edit_hwnd);
            if len <= 0 {
                return String::new();
            }
            let mut buf = vec![0u16; (len as usize) + 1];
            let read = GetWindowTextW(self.edit_hwnd, buf.as_mut_ptr(), len + 1);
            if read <= 0 {
                return String::new();
            }
            from_wide_slice(&buf[..read as usize])
        }
    }

    fn set_editor_text(&mut self, text: &str) {
        self.suppress_change = true;
        let w = to_wide(text);
        unsafe {
            SetWindowTextW(self.edit_hwnd, w.as_ptr());
            SendMessageW(self.edit_hwnd, EM_SETSEL, 0, 0);
        }
        self.suppress_change = false;
        self.update_caret_and_size();
    }

    fn confirm_discard(&mut self) -> bool {
        if !self.dirty {
            return true;
        }
        let name = display_filename(self.file_path.as_deref());
        let msg = to_wide(&format!("Do you want to save changes to {name}?"));
        let cap = to_wide("ferris-note");
        let res = unsafe { MessageBoxW(self.hwnd, msg.as_ptr(), cap.as_ptr(), MB_YESNOCANCEL | MB_ICONWARNING) };
        match res {
            IDYES => self.action_save(),
            IDNO => true,
            _ => false,
        }
    }

    fn action_new(&mut self) {
        if !self.confirm_discard() {
            return;
        }
        self.file_path = None;
        self.dirty = false;
        self.line_ending = LineEnding::Crlf;
        self.has_bom = false;
        self.status_note = "New document".to_string();
        self.set_editor_text("");
        self.refresh_title();
        self.invalidate_bars();
        unsafe {
            SetFocus(self.edit_hwnd);
        }
    }

    fn action_open(&mut self) {
        if !self.confirm_discard() {
            return;
        }
        let mut file_buf = vec![0u16; MAX_PATH_BUF];
        let filter = to_wide("Text & Code (*.txt;*.md;*.rs;*.toml;*.json;*.log)\0*.txt;*.md;*.rs;*.toml;*.json;*.log\0All Files (*.*)\0*.*\0");
        let title = to_wide("Open File");
        let mut ofn = OPENFILENAMEW {
            l_struct_size: std::mem::size_of::<OPENFILENAMEW>() as DWORD,
            hwnd_owner: self.hwnd,
            h_instance: ptr::null_mut(),
            lpstr_filter: filter.as_ptr(),
            lpstr_custom_filter: ptr::null_mut(),
            n_max_cust_filter: 0,
            n_filter_index: 2,
            lpstr_file: file_buf.as_mut_ptr(),
            n_max_file: file_buf.len() as DWORD,
            lpstr_file_title: ptr::null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: ptr::null(),
            lpstr_title: title.as_ptr(),
            flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY,
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: ptr::null(),
            l_cust_data: 0,
            lpfn_hook: 0,
            lp_template_name: ptr::null(),
            pv_reserved: ptr::null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };
        let ok = unsafe { GetOpenFileNameW(&mut ofn) };
        if ok != 0 {
            let path = PathBuf::from(from_wide_slice(&file_buf));
            self.load_file(&path);
        }
        unsafe {
            SetFocus(self.edit_hwnd);
        }
    }

    fn load_file(&mut self, path: &Path) {
        match fs::read(path) {
            Ok(bytes) => {
                let (text, had_bom) = decode_utf8_file(&bytes);
                let ending = detect_line_ending(&text);
                let normalized = normalize_to_crlf(&text);
                self.file_path = Some(path.to_path_buf());
                self.has_bom = had_bom;
                self.line_ending = ending;
                self.dirty = false;
                self.status_note = format!("Opened {}", display_filename(Some(path)));
                self.set_editor_text(&normalized);
                self.size_bytes = bytes.len();
                self.refresh_title();
                self.invalidate_bars();
            }
            Err(e) => {
                // If CLI passed a non-existent file, treat as a new file targeting that path
                if e.kind() == std::io::ErrorKind::NotFound {
                    self.file_path = Some(path.to_path_buf());
                    self.has_bom = false;
                    self.line_ending = LineEnding::Crlf;
                    self.dirty = false;
                    self.status_note = format!("New file {}", display_filename(Some(path)));
                    self.set_editor_text("");
                    self.refresh_title();
                    self.invalidate_bars();
                } else {
                    let msg = to_wide(&format!("Could not open {}:\n{e}", path.display()));
                    let cap = to_wide("ferris-note");
                    unsafe {
                        MessageBoxW(self.hwnd, msg.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONERROR);
                    }
                }
            }
        }
    }

    fn action_save(&mut self) -> bool {
        if let Some(path) = self.file_path.clone() {
            self.write_file(&path)
        } else {
            self.action_save_as()
        }
    }

    fn action_save_as(&mut self) -> bool {
        let mut file_buf = vec![0u16; MAX_PATH_BUF];
        if let Some(ref p) = self.file_path {
            let w = to_wide(&p.to_string_lossy());
            let copy_len = w.len().min(file_buf.len() - 1);
            file_buf[..copy_len].copy_from_slice(&w[..copy_len]);
        }
        let filter = to_wide("Text Files (*.txt)\0*.txt\0All Files (*.*)\0*.*\0");
        let title = to_wide("Save As");
        let def_ext = to_wide("txt");
        let mut ofn = OPENFILENAMEW {
            l_struct_size: std::mem::size_of::<OPENFILENAMEW>() as DWORD,
            hwnd_owner: self.hwnd,
            h_instance: ptr::null_mut(),
            lpstr_filter: filter.as_ptr(),
            lpstr_custom_filter: ptr::null_mut(),
            n_max_cust_filter: 0,
            n_filter_index: 1,
            lpstr_file: file_buf.as_mut_ptr(),
            n_max_file: file_buf.len() as DWORD,
            lpstr_file_title: ptr::null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: ptr::null(),
            lpstr_title: title.as_ptr(),
            flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY,
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: def_ext.as_ptr(),
            l_cust_data: 0,
            lpfn_hook: 0,
            lp_template_name: ptr::null(),
            pv_reserved: ptr::null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };
        let ok = unsafe { GetSaveFileNameW(&mut ofn) };
        if ok != 0 {
            let path = PathBuf::from(from_wide_slice(&file_buf));
            let res = self.write_file(&path);
            unsafe {
                SetFocus(self.edit_hwnd);
            }
            res
        } else {
            false
        }
    }

    fn write_file(&mut self, path: &Path) -> bool {
        let raw = self.get_editor_text();
        let out_text = apply_line_ending(&raw, self.line_ending);
        let bytes = encode_utf8_file(&out_text, self.has_bom);
        match fs::write(path, &bytes) {
            Ok(()) => {
                self.file_path = Some(path.to_path_buf());
                self.dirty = false;
                self.size_bytes = bytes.len();
                self.status_note = format!("Saved {}", display_filename(Some(path)));
                self.refresh_title();
                self.invalidate_bars();
                true
            }
            Err(e) => {
                let msg = to_wide(&format!("Could not save {}:\n{e}", path.display()));
                let cap = to_wide("ferris-note");
                unsafe {
                    MessageBoxW(self.hwnd, msg.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONERROR);
                }
                false
            }
        }
    }

    fn run_toolbar_action(&mut self, action: ToolbarAction) {
        match action {
            ToolbarAction::New => self.action_new(),
            ToolbarAction::Open => self.action_open(),
            ToolbarAction::Save => {
                self.action_save();
            }
            ToolbarAction::SaveAs => {
                self.action_save_as();
            }
        }
    }

    fn layout_children(&self, width: i32, height: i32) {
        if self.edit_hwnd.is_null() {
            return;
        }
        let editor_top = self.top_bar_h + 1;
        let editor_h = (height - editor_top - self.status_bar_h - 1).max(0);
        unsafe {
            MoveWindow(self.edit_hwnd, 0, editor_top, width, editor_h, 1);
            let pad_x = self.scale(BASE_PAD_X);
            let pad_y = self.scale(BASE_PAD_Y);
            let rc = RECT {
                left: pad_x,
                top: pad_y,
                right: (width - pad_x - self.scale(14)).max(pad_x + 1),
                bottom: (editor_h - pad_y).max(pad_y + 1),
            };
            SendMessageW(
                self.edit_hwnd,
                EM_SETRECT,
                0,
                &rc as *const RECT as LPARAM,
            );
        }
    }

    fn paint(&self, hdc: HDC, client: &RECT) {
        let w = client.right;
        let h = client.bottom;

        // Top bar background
        let top_rc = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: self.top_bar_h,
        };
        unsafe {
            FillRect(hdc, &top_rc, self.br_bar);
        }

        // Status bar background
        let status_top = (h - self.status_bar_h).max(self.top_bar_h + 1);
        let bot_rc = RECT {
            left: 0,
            top: status_top,
            right: w,
            bottom: h,
        };
        unsafe {
            FillRect(hdc, &bot_rc, self.br_bar);
        }

        // Subtle 1px borders separating bars from #191919 editor
        unsafe {
            let old_pen = SelectObject(hdc, self.pen_border);
            MoveToEx(hdc, 0, self.top_bar_h, ptr::null_mut());
            LineTo(hdc, w, self.top_bar_h);
            MoveToEx(hdc, 0, status_top - 1, ptr::null_mut());
            LineTo(hdc, w, status_top - 1);
            SelectObject(hdc, old_pen);
        }

        // Draw top bar buttons
        unsafe {
            SetBkMode(hdc, TRANSPARENT);
            let old_font = SelectObject(hdc, self.font_ui);
            let old_pen = SelectObject(hdc, self.pen_border);
            for (i, btn) in self.buttons.iter().enumerate() {
                let is_hover = self.hover_btn == Some(i);
                let is_press = self.press_btn == Some(i);
                if is_hover || is_press {
                    let br = if is_press { self.br_press } else { self.br_hover };
                    let old_br = SelectObject(hdc, br);
                    let r = self.scale(6);
                    RoundRect(hdc, btn.left, btn.top, btn.right, btn.bottom, r, r);
                    SelectObject(hdc, old_br);
                }
                SetTextColor(hdc, COL_TEXT);
                let mut rc = RECT {
                    left: btn.left,
                    top: btn.top,
                    right: btn.right,
                    bottom: btn.bottom,
                };
                let label = to_wide(btn.label);
                DrawTextW(
                    hdc,
                    label.as_ptr(),
                    (label.len() - 1) as i32,
                    &mut rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
            }
            SelectObject(hdc, old_pen);

            // Right side of top bar: filename + dirty marker
            let right_left = self.buttons[3].right + self.scale(16);
            if right_left < w - self.scale(16) {
                let fname = display_filename(self.file_path.as_deref());
                let badge = if self.dirty {
                    format!("{fname}  *")
                } else {
                    fname
                };
                SelectObject(hdc, self.font_ui_bold);
                SetTextColor(hdc, if self.dirty { COL_ACCENT } else { COL_TEXT_MUTED });
                let mut trc = RECT {
                    left: right_left,
                    top: 0,
                    right: w - self.scale(14),
                    bottom: self.top_bar_h,
                };
                let bw = to_wide(&badge);
                DrawTextW(
                    hdc,
                    bw.as_ptr(),
                    (bw.len() - 1) as i32,
                    &mut trc,
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );
            }

            // Status bar text
            SelectObject(hdc, self.font_ui);
            SetTextColor(hdc, COL_TEXT_MUTED);

            let right_info = format!(
                "{}Ln {}, Col {}   |   {}   |   UTF-8   |   {}",
                if self.dirty { "*   |   " } else { "" },
                self.line,
                self.col,
                format_size(self.size_bytes),
                self.line_ending.as_str()
            );
            let right_w = self.scale(340);
            let mut r_rc = RECT {
                left: (w - right_w - self.scale(14)).max(self.scale(14)),
                top: status_top,
                right: w - self.scale(14),
                bottom: h,
            };
            let rw = to_wide(&right_info);
            DrawTextW(
                hdc,
                rw.as_ptr(),
                (rw.len() - 1) as i32,
                &mut r_rc,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            let left_info = self
                .file_path
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| self.status_note.clone());
            if r_rc.left > self.scale(40) {
                let mut l_rc = RECT {
                    left: self.scale(14),
                    top: status_top,
                    right: r_rc.left - self.scale(16),
                    bottom: h,
                };
                let lw = to_wide(&left_info);
                DrawTextW(
                    hdc,
                    lw.as_ptr(),
                    (lw.len() - 1) as i32,
                    &mut l_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );
            }

            SelectObject(hdc, old_font);
        }
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        unsafe {
            if !self.font_editor.is_null() {
                DeleteObject(self.font_editor);
            }
            if !self.font_ui.is_null() {
                DeleteObject(self.font_ui);
            }
            if !self.font_ui_bold.is_null() {
                DeleteObject(self.font_ui_bold);
            }
            if !self.br_editor.is_null() {
                DeleteObject(self.br_editor);
            }
            if !self.br_bar.is_null() {
                DeleteObject(self.br_bar);
            }
            if !self.br_hover.is_null() {
                DeleteObject(self.br_hover);
            }
            if !self.br_press.is_null() {
                DeleteObject(self.br_press);
            }
            if !self.pen_border.is_null() {
                DeleteObject(self.pen_border);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Subclass & Main Window Procedures
// ---------------------------------------------------------------------------
unsafe fn get_state<'a>(hwnd: HWND) -> Option<&'a mut AppState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

fn handle_shortcut(state: &mut AppState, vk: WPARAM) -> bool {
    let ctrl = unsafe { GetKeyState(VK_CONTROL) } < 0;
    let shift = unsafe { GetKeyState(VK_SHIFT) } < 0;
    if !ctrl {
        return false;
    }
    match vk as u8 {
        b'N' => {
            state.action_new();
            true
        }
        b'O' => {
            state.action_open();
            true
        }
        b'S' => {
            if shift {
                state.action_save_as();
            } else {
                state.action_save();
            }
            true
        }
        b'A' => {
            unsafe {
                SendMessageW(state.edit_hwnd, EM_SETSEL, 0, -1);
                PostMessageW(state.hwnd, WM_APP_UPDATE_STATUS, 0, 0);
            }
            true
        }
        _ => false,
    }
}

unsafe extern "system" fn edit_subclass_proc(
    hwnd: HWND,
    msg: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    let parent = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as HWND;
    let orig_opt = if !parent.is_null() {
        get_state(parent).and_then(|s| s.orig_edit_proc)
    } else {
        None
    };

    if msg == WM_KEYDOWN {
        if let Some(state) = get_state(parent) {
            if handle_shortcut(state, w_param) {
                return 0;
            }
            if w_param == VK_TAB {
                let indent = to_wide("    ");
                SendMessageW(hwnd, EM_REPLACESEL, 1, indent.as_ptr() as LPARAM);
                return 0;
            }
        }
    }

    // Swallow control character bell for Ctrl+N/O/S/A
    if msg == WM_CHAR {
        let ch = w_param as u32;
        if matches!(ch, 1 | 14 | 15 | 19) && GetKeyState(VK_CONTROL) < 0 {
            return 0;
        }
    }

    let res = if let Some(orig) = orig_opt {
        CallWindowProcW(orig, hwnd, msg, w_param, l_param)
    } else {
        DefWindowProcW(hwnd, msg, w_param, l_param)
    };

    if !parent.is_null() {
        match msg {
            WM_KEYUP | WM_LBUTTONUP | WM_CHAR | WM_PASTE | WM_CUT | WM_UNDO | WM_CLEAR => {
                PostMessageW(parent, WM_APP_UPDATE_STATUS, 0, 0);
            }
            _ => {}
        }
    }

    res
}

fn create_mono_font(height: i32) -> HFONT {
    let cascadia = to_wide("Cascadia Mono");
    let consolas = to_wide("Consolas");
    unsafe {
        let h = CreateFontW(
            height,
            0,
            0,
            0,
            FW_NORMAL,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            0,
            0,
            CLEARTYPE_QUALITY,
            0,
            cascadia.as_ptr(),
        );
        if !h.is_null() {
            return h;
        }
        CreateFontW(
            height,
            0,
            0,
            0,
            FW_NORMAL,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            0,
            0,
            CLEARTYPE_QUALITY,
            0,
            consolas.as_ptr(),
        )
    }
}

fn create_ui_font(height: i32, weight: i32) -> HFONT {
    let face = to_wide("Segoe UI Variable Text");
    unsafe {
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
            0,
            0,
            CLEARTYPE_QUALITY,
            0,
            face.as_ptr(),
        )
    }
}

unsafe fn apply_dwm_theme(hwnd: HWND) {
    let dark: BOOL = 1;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &dark as *const BOOL as *const c_void,
        std::mem::size_of::<BOOL>() as DWORD,
    );
    let corner: DWORD = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const DWORD as *const c_void,
        std::mem::size_of::<DWORD>() as DWORD,
    );
    let border: DWORD = COL_BORDER;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_BORDER_COLOR,
        &border as *const DWORD as *const c_void,
        std::mem::size_of::<DWORD>() as DWORD,
    );
    let caption: DWORD = COL_BG_BAR;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_CAPTION_COLOR,
        &caption as *const DWORD as *const c_void,
        std::mem::size_of::<DWORD>() as DWORD,
    );
    let text_col: DWORD = COL_TEXT;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_TEXT_COLOR,
        &text_col as *const DWORD as *const c_void,
        std::mem::size_of::<DWORD>() as DWORD,
    );
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let hdc = GetDC(hwnd);
            let dpi = if !hdc.is_null() {
                let d = GetDeviceCaps(hdc, LOGPIXELSY);
                ReleaseDC(hwnd, hdc);
                if d > 0 { d } else { 96 }
            } else {
                96
            };
            let scale = |px: i32| MulDiv(px, dpi, 96);
            let top_bar_h = scale(BASE_TOP_BAR_H);
            let status_bar_h = scale(BASE_STATUS_BAR_H);
            let buttons = build_toolbar_buttons(top_bar_h, scale);

            let h_instance = GetModuleHandleW(ptr::null());
            let edit_class = to_wide("EDIT");
            let edit_hwnd = CreateWindowExW(
                0,
                edit_class.as_ptr(),
                ptr::null(),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_VSCROLL
                    | WS_HSCROLL
                    | ES_MULTILINE
                    | ES_AUTOVSCROLL
                    | ES_AUTOHSCROLL
                    | ES_NOHIDESEL
                    | ES_WANTRETURN,
                0,
                top_bar_h + 1,
                800,
                500,
                hwnd,
                ID_EDIT as HMENU,
                h_instance,
                ptr::null_mut(),
            );

            let font_editor = create_mono_font(-MulDiv(11, dpi, 72));
            let font_ui = create_ui_font(-MulDiv(9, dpi, 72), FW_NORMAL);
            let font_ui_bold = create_ui_font(-MulDiv(9, dpi, 72), FW_SEMIBOLD);

            SendMessageW(edit_hwnd, WM_SETFONT, font_editor as WPARAM, 1);
            SendMessageW(edit_hwnd, EM_SETLIMITTEXT, 0, 0);

            let orig_proc_ptr = SetWindowLongPtrW(
                edit_hwnd,
                GWLP_WNDPROC,
                edit_subclass_proc as *const () as isize,
            );
            let orig_edit_proc = if orig_proc_ptr != 0 {
                Some(std::mem::transmute::<isize, WndProc>(orig_proc_ptr))
            } else {
                None
            };
            SetWindowLongPtrW(edit_hwnd, GWLP_USERDATA, hwnd as isize);

            let state = Box::new(AppState {
                hwnd,
                edit_hwnd,
                orig_edit_proc,
                dpi,
                top_bar_h,
                status_bar_h,
                font_editor,
                font_ui,
                font_ui_bold,
                br_editor: CreateSolidBrush(COL_BG_EDITOR),
                br_bar: CreateSolidBrush(COL_BG_BAR),
                br_hover: CreateSolidBrush(COL_BTN_HOVER),
                br_press: CreateSolidBrush(COL_BTN_PRESS),
                pen_border: CreatePen(PS_SOLID, 1, COL_BORDER),
                file_path: None,
                dirty: false,
                suppress_change: false,
                line_ending: LineEnding::Crlf,
                has_bom: false,
                line: 1,
                col: 1,
                size_bytes: 0,
                status_note: "Ready".to_string(),
                buttons,
                hover_btn: None,
                press_btn: None,
                tracking_mouse: false,
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

            apply_dwm_theme(hwnd);

            let mut rc = RECT::default();
            GetClientRect(hwnd, &mut rc);
            if let Some(st) = get_state(hwnd) {
                st.layout_children(rc.right, rc.bottom);
                if let Some(arg) = std::env::args_os().nth(1) {
                    let path = PathBuf::from(arg);
                    st.load_file(&path);
                } else {
                    st.refresh_title();
                }
            }
            0
        }
        WM_SIZE => {
            let width = (l_param & 0xFFFF) as i16 as i32;
            let height = ((l_param >> 16) & 0xFFFF) as i16 as i32;
            if let Some(st) = get_state(hwnd) {
                st.layout_children(width, height);
                st.invalidate_bars();
            }
            0
        }
        WM_GETMINMAXINFO => {
            #[repr(C)]
            struct MINMAXINFO {
                pt_reserved: POINT,
                pt_max_size: POINT,
                pt_max_position: POINT,
                pt_min_track_size: POINT,
                pt_max_track_size: POINT,
            }
            let mmi = &mut *(l_param as *mut MINMAXINFO);
            mmi.pt_min_track_size = POINT { x: 420, y: 260 };
            0
        }
        WM_SETFOCUS => {
            if let Some(st) = get_state(hwnd) {
                if !st.edit_hwnd.is_null() {
                    SetFocus(st.edit_hwnd);
                }
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT => {
            if let Some(st) = get_state(hwnd) {
                let hdc = w_param as HDC;
                SetTextColor(hdc, COL_TEXT);
                SetBkColor(hdc, COL_BG_EDITOR);
                return st.br_editor as LRESULT;
            }
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
        WM_COMMAND => {
            let id = (w_param & 0xFFFF) as usize;
            let code = ((w_param >> 16) & 0xFFFF) as WORD;
            if id == ID_EDIT && code == EN_CHANGE {
                if let Some(st) = get_state(hwnd) {
                    if !st.suppress_change {
                        let was_dirty = st.dirty;
                        st.dirty = true;
                        if !was_dirty {
                            st.refresh_title();
                        }
                        st.update_caret_and_size();
                    }
                }
            }
            0
        }
        WM_APP_UPDATE_STATUS => {
            if let Some(st) = get_state(hwnd) {
                st.update_caret_and_size();
            }
            0
        }
        WM_KEYDOWN => {
            if let Some(st) = get_state(hwnd) {
                if handle_shortcut(st, w_param) {
                    return 0;
                }
            }
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
        WM_MOUSEMOVE => {
            let x = (l_param & 0xFFFF) as i16 as i32;
            let y = ((l_param >> 16) & 0xFFFF) as i16 as i32;
            if let Some(st) = get_state(hwnd) {
                if !st.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cb_size: std::mem::size_of::<TRACKMOUSEEVENT>() as DWORD,
                        dw_flags: TME_LEAVE,
                        hwnd_track: hwnd,
                        dw_hover_time: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    st.tracking_mouse = true;
                }
                let hit = if y < st.top_bar_h {
                    hit_test_toolbar(&st.buttons, x, y)
                } else {
                    None
                };
                if hit != st.hover_btn {
                    st.hover_btn = hit;
                    st.invalidate_bars();
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Some(st) = get_state(hwnd) {
                st.tracking_mouse = false;
                if st.hover_btn.is_some() || st.press_btn.is_some() {
                    st.hover_btn = None;
                    st.press_btn = None;
                    st.invalidate_bars();
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (l_param & 0xFFFF) as i16 as i32;
            let y = ((l_param >> 16) & 0xFFFF) as i16 as i32;
            if let Some(st) = get_state(hwnd) {
                if y < st.top_bar_h {
                    let hit = hit_test_toolbar(&st.buttons, x, y);
                    st.press_btn = hit;
                    st.invalidate_bars();
                }
            }
            0
        }
        WM_LBUTTONUP => {
            let x = (l_param & 0xFFFF) as i16 as i32;
            let y = ((l_param >> 16) & 0xFFFF) as i16 as i32;
            if let Some(st) = get_state(hwnd) {
                let pressed = st.press_btn.take();
                st.invalidate_bars();
                if let Some(idx) = pressed {
                    if y < st.top_bar_h && hit_test_toolbar(&st.buttons, x, y) == Some(idx) {
                        let action = st.buttons[idx].action;
                        st.run_toolbar_action(action);
                    }
                }
            }
            0
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT {
                hdc: ptr::null_mut(),
                f_erase: 0,
                rc_paint: RECT::default(),
                f_restore: 0,
                f_inc_update: 0,
                rgb_reserved: [0; 32],
            };
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(st) = get_state(hwnd) {
                let mut rc = RECT::default();
                GetClientRect(hwnd, &mut rc);
                st.paint(hdc, &rc);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_CLOSE => {
            if let Some(st) = get_state(hwnd) {
                if !st.confirm_discard() {
                    return 0;
                }
            }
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
        _ => DefWindowProcW(hwnd, msg, w_param, l_param),
    }
}

fn main() {
    unsafe {
        let _ = SetProcessDPIAware();
        let h_instance = GetModuleHandleW(ptr::null());
        let class_name = to_wide("FerrisNoteWindowClass");
        let bg_brush = CreateSolidBrush(COL_BG_EDITOR);

        let wc = WNDCLASSEXW {
            cb_size: std::mem::size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfn_wnd_proc: Some(main_wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance,
            h_icon: LoadIconW(ptr::null_mut(), IDI_APPLICATION),
            h_cursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbr_background: bg_brush,
            lpsz_menu_name: ptr::null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: LoadIconW(ptr::null_mut(), IDI_APPLICATION),
        };
        RegisterClassExW(&wc);

        let title = to_wide("Untitled — ferris-note");
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            980,
            680,
            ptr::null_mut(),
            ptr::null_mut(),
            h_instance,
            ptr::null_mut(),
        );
        if hwnd.is_null() {
            return;
        }

        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg = MSG {
            hwnd: ptr::null_mut(),
            message: 0,
            w_param: 0,
            l_param: 0,
            time: 0,
            pt: POINT::default(),
        };
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_ending_detect_and_convert() {
        assert_eq!(detect_line_ending("hello\r\nworld"), LineEnding::Crlf);
        assert_eq!(detect_line_ending("hello\nworld"), LineEnding::Lf);
        assert_eq!(detect_line_ending("single line"), LineEnding::Crlf);

        assert_eq!(normalize_to_crlf("a\nb\r\nc\rd"), "a\r\nb\r\nc\r\nd");
        assert_eq!(apply_line_ending("a\r\nb\r\n", LineEnding::Lf), "a\nb\n");
        assert_eq!(apply_line_ending("a\nb", LineEnding::Crlf), "a\r\nb");
    }

    #[test]
    fn utf8_bom_roundtrip() {
        let raw = b"\xEF\xBB\xBFhello";
        let (decoded, bom) = decode_utf8_file(raw);
        assert!(bom);
        assert_eq!(decoded, "hello");
        assert_eq!(encode_utf8_file(&decoded, bom), raw);

        let plain = b"world";
        let (decoded2, bom2) = decode_utf8_file(plain);
        assert!(!bom2);
        assert_eq!(decoded2, "world");
        assert_eq!(encode_utf8_file(&decoded2, bom2), plain);
    }

    #[test]
    fn size_and_title_formatting() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(2048), "2.0 KB");
        assert_eq!(format_size(1_572_864), "1.50 MB");

        assert_eq!(format_title(None, false), "Untitled — ferris-note");
        assert_eq!(format_title(None, true), "Untitled * — ferris-note");
        let p = Path::new(r"C:\tmp\notes.md");
        assert_eq!(format_title(Some(p), false), "notes.md — ferris-note");
        assert_eq!(format_title(Some(p), true), "notes.md * — ferris-note");
    }

    #[test]
    fn toolbar_hit_testing() {
        let btns = build_toolbar_buttons(38, |v| v);
        assert_eq!(hit_test_toolbar(&btns, btns[0].left + 2, 10), Some(0));
        assert_eq!(hit_test_toolbar(&btns, btns[2].left + 2, 10), Some(2));
        assert_eq!(hit_test_toolbar(&btns, btns[3].right + 10, 10), None);
        assert_eq!(hit_test_toolbar(&btns, btns[0].left + 2, 0), None);
    }

    #[test]
    fn line_col_computation() {
        assert_eq!(compute_line_col("abc\r\ndef", 0), (1, 1));
        assert_eq!(compute_line_col("abc\r\ndef", 3), (1, 4));
        assert_eq!(compute_line_col("abc\r\ndef", 5), (2, 1));
        assert_eq!(compute_line_col("abc\r\ndef", 8), (2, 4));
    }
}
