#![cfg_attr(not(test), windows_subsystem = "windows")]

use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

impl Op {
    pub fn symbol(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Sub => "\u{2212}",
            Op::Mul => "\u{00D7}",
            Op::Div => "\u{00F7}",
        }
    }

    pub fn apply(self, a: f64, b: f64) -> Result<f64, &'static str> {
        let res = match self {
            Op::Add => a + b,
            Op::Sub => a - b,
            Op::Mul => a * b,
            Op::Div => {
                if b == 0.0 {
                    return Err("Cannot divide by zero");
                }
                a / b
            }
        };
        if !res.is_finite() {
            return Err("Overflow");
        }
        Ok(res)
    }
}

pub fn format_number(value: f64) -> String {
    if !value.is_finite() {
        return "Overflow".to_string();
    }
    let v = if value == 0.0 { 0.0 } else { value };
    let abs = v.abs();

    if abs != 0.0 && (abs >= 1e15 || abs < 1e-10) {
        let s = format!("{:.10e}", v);
        if let Some((mantissa, exp)) = s.split_once('e') {
            let trimmed = mantissa.trim_end_matches('0').trim_end_matches('.');
            return format!("{}e{}", trimmed, exp);
        }
        return s;
    }

    // Format with 12 significant digits via scientific round-trip to strip IEEE-754 noise (e.g. 0.1+0.2)
    let raw = format!("{:.12e}", v);
    if let Some((m, e_str)) = raw.split_once('e') {
        if let Ok(exp) = e_str.parse::<i32>() {
            let neg = m.starts_with('-');
            let m_abs = m.strip_prefix('-').unwrap_or(m);
            let digits: String = m_abs.chars().filter(|c| c.is_ascii_digit()).collect();
            let mut out = String::new();
            if neg {
                out.push('-');
            }
            if exp >= 0 {
                let int_len = (exp as usize) + 1;
                if int_len >= digits.len() {
                    out.push_str(&digits);
                    for _ in 0..(int_len - digits.len()) {
                        out.push('0');
                    }
                } else {
                    out.push_str(&digits[..int_len]);
                    let frac = digits[int_len..].trim_end_matches('0');
                    if !frac.is_empty() {
                        out.push('.');
                        out.push_str(frac);
                    }
                }
            } else {
                out.push_str("0.");
                for _ in 0..((-exp - 1) as usize) {
                    out.push('0');
                }
                let frac = digits.trim_end_matches('0');
                if frac.is_empty() {
                    return "0".to_string();
                }
                out.push_str(frac);
            }
            return out;
        }
    }

    let s = format!("{}", v);
    if s == "-0" {
        "0".to_string()
    } else {
        s
    }
}

pub fn format_display_commas(raw: &str) -> String {
    if raw.contains('e') || raw.contains('E') {
        return raw.to_string();
    }
    let (neg, rest) = match raw.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, raw),
    };
    let (int_part, frac_part) = match rest.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (rest, None),
    };
    let mut out = String::with_capacity(raw.len() + 6);
    if neg {
        out.push('-');
    }
    let len = int_part.len();
    for (idx, ch) in int_part.chars().enumerate() {
        if idx > 0 && (len - idx) % 3 == 0 && ch.is_ascii_digit() {
            out.push(',');
        }
        out.push(ch);
    }
    if let Some(frac) = frac_part {
        out.push('.');
        out.push_str(frac);
    }
    out
}

pub struct CalcEngine {
    entry: String,
    accumulator: Option<f64>,
    pending_op: Option<Op>,
    last_op: Option<Op>,
    last_rhs: Option<f64>,
    new_entry: bool,
    after_equals: bool,
    expression: String,
    error: Option<&'static str>,
}

impl Default for CalcEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl CalcEngine {
    pub fn new() -> Self {
        Self {
            entry: "0".to_string(),
            accumulator: None,
            pending_op: None,
            last_op: None,
            last_rhs: None,
            new_entry: true,
            after_equals: false,
            expression: String::new(),
            error: None,
        }
    }

    pub fn display_text(&self) -> String {
        if let Some(err) = self.error {
            err.to_string()
        } else {
            format_display_commas(&self.entry)
        }
    }

    pub fn copy_text(&self) -> String {
        if let Some(err) = self.error {
            err.to_string()
        } else {
            self.entry.clone()
        }
    }

    pub fn expression_text(&self) -> &str {
        &self.expression
    }

    pub fn has_error(&self) -> bool {
        self.error.is_some()
    }

    fn current_value(&self) -> f64 {
        self.entry.parse::<f64>().unwrap_or(0.0)
    }

    fn set_error(&mut self, msg: &'static str) {
        self.error = Some(msg);
        self.accumulator = None;
        self.pending_op = None;
        self.last_op = None;
        self.last_rhs = None;
        self.new_entry = true;
        self.after_equals = false;
    }

    pub fn clear_all(&mut self) {
        self.entry.clear();
        self.entry.push('0');
        self.accumulator = None;
        self.pending_op = None;
        self.last_op = None;
        self.last_rhs = None;
        self.new_entry = true;
        self.after_equals = false;
        self.expression.clear();
        self.error = None;
    }

    pub fn clear_entry(&mut self) {
        if self.error.is_some() {
            self.clear_all();
            return;
        }
        self.entry.clear();
        self.entry.push('0');
        self.new_entry = true;
        if self.after_equals {
            self.expression.clear();
            self.after_equals = false;
        }
    }

    pub fn digit(&mut self, d: char) {
        if !d.is_ascii_digit() {
            return;
        }
        if self.error.is_some() {
            self.clear_all();
        }
        if self.after_equals {
            self.expression.clear();
            self.after_equals = false;
        }
        if self.new_entry {
            self.entry.clear();
            self.entry.push(d);
            self.new_entry = false;
            return;
        }
        let digit_count = self.entry.chars().filter(|c| c.is_ascii_digit()).count();
        if digit_count >= 16 {
            return;
        }
        if self.entry == "0" {
            self.entry.clear();
            self.entry.push(d);
        } else if self.entry == "-0" {
            self.entry.clear();
            self.entry.push('-');
            self.entry.push(d);
        } else {
            self.entry.push(d);
        }
    }

    pub fn decimal(&mut self) {
        if self.error.is_some() {
            self.clear_all();
        }
        if self.after_equals {
            self.expression.clear();
            self.after_equals = false;
        }
        if self.new_entry {
            self.entry.clear();
            self.entry.push_str("0.");
            self.new_entry = false;
            return;
        }
        if !self.entry.contains('.') && !self.entry.contains('e') {
            self.entry.push('.');
        }
    }

    pub fn backspace(&mut self) {
        if self.error.is_some() {
            self.clear_all();
            return;
        }
        if self.new_entry {
            if self.after_equals {
                self.expression.clear();
                self.after_equals = false;
            }
            return;
        }
        if self.entry.len() <= 1 || (self.entry.len() == 2 && self.entry.starts_with('-')) {
            self.entry.clear();
            self.entry.push('0');
            self.new_entry = true;
        } else {
            self.entry.pop();
            if self.entry == "-" {
                self.entry.clear();
                self.entry.push('0');
                self.new_entry = true;
            }
        }
    }

    pub fn negate(&mut self) {
        if self.error.is_some() {
            return;
        }
        let val = self.current_value();
        if val == 0.0 {
            self.entry = "0".to_string();
            return;
        }
        if let Some(stripped) = self.entry.strip_prefix('-') {
            self.entry = stripped.to_string();
        } else {
            self.entry.insert(0, '-');
        }
        if self.after_equals {
            self.expression = format!("negate({})", format_number(val));
            self.after_equals = false;
        }
    }

    pub fn percent(&mut self) {
        if self.error.is_some() {
            self.clear_all();
            return;
        }
        let cur = self.current_value();
        let res = match (self.accumulator, self.pending_op) {
            (Some(acc), Some(Op::Add | Op::Sub)) => acc * cur / 100.0,
            (Some(_), Some(Op::Mul | Op::Div)) => cur / 100.0,
            _ => 0.0,
        };
        if !res.is_finite() {
            self.set_error("Overflow");
            return;
        }
        self.entry = format_number(res);
        self.new_entry = true;
        if let (Some(acc), Some(op)) = (self.accumulator, self.pending_op) {
            self.expression.clear();
            let _ = write!(
                self.expression,
                "{} {} {}",
                format_number(acc),
                op.symbol(),
                self.entry
            );
        } else {
            self.expression = "0".to_string();
        }
    }

    pub fn reciprocal(&mut self) {
        if self.error.is_some() {
            self.clear_all();
            return;
        }
        let cur = self.current_value();
        let expr_arg = format_number(cur);
        if cur == 0.0 {
            self.expression = format!("1/({})", expr_arg);
            self.set_error("Cannot divide by zero");
            return;
        }
        let res = 1.0 / cur;
        if !res.is_finite() {
            self.expression = format!("1/({})", expr_arg);
            self.set_error("Overflow");
            return;
        }
        self.entry = format_number(res);
        self.new_entry = true;
        self.after_equals = false;
        if let (Some(acc), Some(op)) = (self.accumulator, self.pending_op) {
            self.expression = format!("{} {} 1/({})", format_number(acc), op.symbol(), expr_arg);
        } else {
            self.expression = format!("1/({})", expr_arg);
        }
    }

    pub fn square(&mut self) {
        if self.error.is_some() {
            self.clear_all();
            return;
        }
        let cur = self.current_value();
        let expr_arg = format_number(cur);
        let res = cur * cur;
        if !res.is_finite() {
            self.expression = format!("sqr({})", expr_arg);
            self.set_error("Overflow");
            return;
        }
        self.entry = format_number(res);
        self.new_entry = true;
        self.after_equals = false;
        if let (Some(acc), Some(op)) = (self.accumulator, self.pending_op) {
            self.expression = format!("{} {} sqr({})", format_number(acc), op.symbol(), expr_arg);
        } else {
            self.expression = format!("sqr({})", expr_arg);
        }
    }

    pub fn sqrt(&mut self) {
        if self.error.is_some() {
            self.clear_all();
            return;
        }
        let cur = self.current_value();
        let expr_arg = format_number(cur);
        if cur < 0.0 {
            self.expression = format!("\u{221A}({})", expr_arg);
            self.set_error("Invalid input");
            return;
        }
        let res = cur.sqrt();
        if !res.is_finite() {
            self.expression = format!("\u{221A}({})", expr_arg);
            self.set_error("Overflow");
            return;
        }
        self.entry = format_number(res);
        self.new_entry = true;
        self.after_equals = false;
        if let (Some(acc), Some(op)) = (self.accumulator, self.pending_op) {
            self.expression = format!(
                "{} {} \u{221A}({})",
                format_number(acc),
                op.symbol(),
                expr_arg
            );
        } else {
            self.expression = format!("\u{221A}({})", expr_arg);
        }
    }

    pub fn set_op(&mut self, op: Op) {
        if self.error.is_some() {
            return;
        }
        let cur = self.current_value();
        if let (Some(acc), Some(pending)) = (self.accumulator, self.pending_op) {
            if !self.new_entry {
                match pending.apply(acc, cur) {
                    Ok(res) => {
                        self.accumulator = Some(res);
                        self.entry = format_number(res);
                    }
                    Err(msg) => {
                        self.expression = format!("{} {} {} =", format_number(acc), pending.symbol(), format_number(cur));
                        self.set_error(msg);
                        return;
                    }
                }
            }
        } else {
            self.accumulator = Some(cur);
        }
        self.pending_op = Some(op);
        self.new_entry = true;
        self.after_equals = false;
        let acc_val = self.accumulator.unwrap_or(cur);
        self.expression = format!("{} {}", format_number(acc_val), op.symbol());
    }

    pub fn equals(&mut self) {
        if self.error.is_some() {
            self.clear_all();
            return;
        }
        let cur = self.current_value();
        if let (Some(acc), Some(op)) = (self.accumulator, self.pending_op) {
            match op.apply(acc, cur) {
                Ok(res) => {
                    self.expression = format!(
                        "{} {} {} =",
                        format_number(acc),
                        op.symbol(),
                        format_number(cur)
                    );
                    self.entry = format_number(res);
                    self.last_op = Some(op);
                    self.last_rhs = Some(cur);
                    self.accumulator = None;
                    self.pending_op = None;
                    self.new_entry = true;
                    self.after_equals = true;
                }
                Err(msg) => {
                    self.expression = format!(
                        "{} {} {} =",
                        format_number(acc),
                        op.symbol(),
                        format_number(cur)
                    );
                    self.set_error(msg);
                }
            }
        } else if let (Some(op), Some(rhs)) = (self.last_op, self.last_rhs) {
            match op.apply(cur, rhs) {
                Ok(res) => {
                    self.expression = format!(
                        "{} {} {} =",
                        format_number(cur),
                        op.symbol(),
                        format_number(rhs)
                    );
                    self.entry = format_number(res);
                    self.new_entry = true;
                    self.after_equals = true;
                }
                Err(msg) => {
                    self.expression = format!(
                        "{} {} {} =",
                        format_number(cur),
                        op.symbol(),
                        format_number(rhs)
                    );
                    self.set_error(msg);
                }
            }
        } else {
            self.expression = format!("{} =", format_number(cur));
            self.new_entry = true;
            self.after_equals = true;
        }
    }

    pub fn paste_text(&mut self, text: &str) {
        let cleaned: String = text.trim().chars().filter(|&c| c != ',').collect();
        if let Ok(val) = cleaned.parse::<f64>() {
            if val.is_finite() {
                if self.error.is_some() {
                    self.clear_all();
                }
                self.entry = format_number(val);
                self.new_entry = false;
                self.after_equals = false;
            }
        }
    }
}

#[cfg(not(test))]
mod win32 {
    use super::{CalcEngine, Op};
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    type BOOL = i32;
    type BYTE = u8;
    type DWORD = u32;
    type UINT = u32;
    type LONG = i32;
    type ATOM = u16;
    type WPARAM = usize;
    type LPARAM = isize;
    type LRESULT = isize;
    type HRESULT = i32;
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
    type HPEN = *mut c_void;
    type HGDIOBJ = *mut c_void;
    type HGLOBAL = *mut c_void;

    const CS_HREDRAW: UINT = 0x0002;
    const CS_VREDRAW: UINT = 0x0001;

    const WS_OVERLAPPEDWINDOW: DWORD = 0x00CF_0000;
    const WS_VISIBLE: DWORD = 0x1000_0000;
    const WS_CLIPCHILDREN: DWORD = 0x0200_0000;

    const CW_USEDEFAULT: i32 = -2147483648;
    const SW_SHOW: i32 = 5;

    const WM_DESTROY: UINT = 0x0002;
    const WM_SIZE: UINT = 0x0005;
    const WM_PAINT: UINT = 0x000F;
    const WM_ERASEBKGND: UINT = 0x0014;
    const WM_GETMINMAXINFO: UINT = 0x0024;
    const WM_KEYDOWN: UINT = 0x0100;
    const WM_CHAR: UINT = 0x0102;
    const WM_TIMER: UINT = 0x0113;
    const WM_MOUSEMOVE: UINT = 0x0200;
    const WM_LBUTTONDOWN: UINT = 0x0201;
    const WM_LBUTTONUP: UINT = 0x0202;
    const WM_MOUSELEAVE: UINT = 0x02A3;
    const WM_DPICHANGED: UINT = 0x02E0;
    const WM_NCCREATE: UINT = 0x0081;
    const WM_NCDESTROY: UINT = 0x0082;

    const GWLP_USERDATA: i32 = -21;
    const IDC_ARROW: *const u16 = 32512 as *const u16;
    const SM_CXSCREEN: i32 = 0;
    const SM_CYSCREEN: i32 = 1;

    const TME_LEAVE: DWORD = 0x0000_0002;
    const SRCCOPY: DWORD = 0x00CC_0020;
    const TRANSPARENT: i32 = 1;
    const PS_SOLID: i32 = 0;

    const DT_SINGLELINE: UINT = 0x0000_0020;
    const DT_CENTER: UINT = 0x0000_0001;
    const DT_RIGHT: UINT = 0x0000_0002;
    const DT_VCENTER: UINT = 0x0000_0004;
    const DT_NOPREFIX: UINT = 0x0000_0800;

    const FW_NORMAL: i32 = 400;
    const FW_MEDIUM: i32 = 500;
    const FW_SEMIBOLD: i32 = 600;
    const DEFAULT_CHARSET: DWORD = 1;
    const OUT_DEFAULT_PRECIS: DWORD = 0;
    const CLIP_DEFAULT_PRECIS: DWORD = 0;
    const CLEARTYPE_QUALITY: DWORD = 5;
    const DEFAULT_PITCH: DWORD = 0;

    const VK_BACK: usize = 0x08;
    const VK_RETURN: usize = 0x0D;
    const VK_CONTROL: i32 = 0x11;
    const VK_ESCAPE: usize = 0x1B;
    const VK_DELETE: usize = 0x2E;
    const VK_F9: usize = 0x78;
    const VK_C: usize = 0x43;
    const VK_V: usize = 0x56;

    const CF_UNICODETEXT: UINT = 13;
    const GMEM_MOVEABLE: UINT = 0x0002;

    const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
    const DWMWA_BORDER_COLOR: DWORD = 34;
    const DWMWA_CAPTION_COLOR: DWORD = 35;
    const DWMWA_TEXT_COLOR: DWORD = 36;
    const DWMWCP_ROUND: i32 = 2;

    const TIMER_COPY_FLASH: usize = 1;

    // Color palette (COLORREF = 0x00BBGGRR)
    const COL_BG: COLORREF = 0x001C1C1C; // #1C1C1C
    const COL_BTN_NUM: COLORREF = 0x003B3B3B; // #3B3B3B
    const COL_BTN_NUM_HOVER: COLORREF = 0x00454545; // #454545
    const COL_BTN_NUM_PRESS: COLORREF = 0x00323232; // #323232
    const COL_BTN_FN: COLORREF = 0x00323232; // #323232
    const COL_BTN_FN_HOVER: COLORREF = 0x003B3B3B; // #3B3B3B
    const COL_BTN_FN_PRESS: COLORREF = 0x002B2B2B; // #2B2B2B
    const COL_BTN_EQ: COLORREF = 0x002B5AE0; // #E05A2B Rust-orange
    const COL_BTN_EQ_HOVER: COLORREF = 0x003D6AEB; // #EB6A3D
    const COL_BTN_EQ_PRESS: COLORREF = 0x00224DC9; // #C94D22
    const COL_BTN_BORDER: COLORREF = 0x00464646; // #464646
    const COL_BTN_EQ_BORDER: COLORREF = 0x003B6AEF;
    const COL_TEXT: COLORREF = 0x00FFFFFF; // #FFFFFF
    const COL_TEXT_DIM: COLORREF = 0x00A6A6A6; // #A6A6A6
    const COL_TEXT_ACCENT: COLORREF = 0x002B5AE0; // #E05A2B
    const COL_TEXT_ERR: COLORREF = 0x00808AFF; // #FF8A80
    const COL_BORDER_DWM: COLORREF = 0x00303030;

    type WndProc = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

    #[repr(C)]
    struct WNDCLASSEXW {
        cb_size: UINT,
        style: UINT,
        lpfn_wnd_proc: WndProc,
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
    struct CREATESTRUCTW {
        lp_create_params: *mut c_void,
        h_instance: HINSTANCE,
        h_menu: HMENU,
        hwnd_parent: HWND,
        cy: i32,
        cx: i32,
        y: i32,
        x: i32,
        style: LONG,
        lpsz_name: *const u16,
        lpsz_class: *const u16,
        dw_ex_style: DWORD,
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
    struct POINT {
        x: LONG,
        y: LONG,
    }

    #[repr(C)]
    struct MINMAXINFO {
        pt_reserved: POINT,
        pt_max_size: POINT,
        pt_max_position: POINT,
        pt_min_track_size: POINT,
        pt_max_track_size: POINT,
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
    struct PAINTSTRUCT {
        hdc: HDC,
        f_erase: BOOL,
        rc_paint: RECT,
        f_restore: BOOL,
        f_inc_update: BOOL,
        rgb_reserved: [BYTE; 32],
    }

    #[repr(C)]
    struct TRACKMOUSEEVENT {
        cb_size: DWORD,
        dw_flags: DWORD,
        hwnd_track: HWND,
        dw_hover_time: DWORD,
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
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
        fn DefWindowProcW(hwnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
        fn ShowWindow(hwnd: HWND, n_cmd_show: i32) -> BOOL;
        fn UpdateWindow(hwnd: HWND) -> BOOL;
        fn GetMessageW(lp_msg: *mut MSG, hwnd: HWND, w_min: UINT, w_max: UINT) -> BOOL;
        fn TranslateMessage(lp_msg: *const MSG) -> BOOL;
        fn DispatchMessageW(lp_msg: *const MSG) -> LRESULT;
        fn PostQuitMessage(n_exit_code: i32);
        fn LoadCursorW(h_instance: HINSTANCE, lp_cursor_name: *const u16) -> HCURSOR;
        fn GetSystemMetrics(n_index: i32) -> i32;
        fn AdjustWindowRectEx(lp_rect: *mut RECT, dw_style: DWORD, b_menu: BOOL, dw_ex_style: DWORD) -> BOOL;
        fn GetClientRect(hwnd: HWND, lp_rect: *mut RECT) -> BOOL;
        fn InvalidateRect(hwnd: HWND, lp_rect: *const RECT, b_erase: BOOL) -> BOOL;
        fn BeginPaint(hwnd: HWND, lp_paint: *mut PAINTSTRUCT) -> HDC;
        fn EndPaint(hwnd: HWND, lp_paint: *const PAINTSTRUCT) -> BOOL;
        fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
        fn DrawTextW(hdc: HDC, lpch_text: *const u16, cch_text: i32, lprc: *mut RECT, format: UINT) -> i32;
        fn TrackMouseEvent(lp_event_track: *mut TRACKMOUSEEVENT) -> BOOL;
        fn SetCapture(hwnd: HWND) -> HWND;
        fn ReleaseCapture() -> BOOL;
        fn GetKeyState(n_virt_key: i32) -> i16;
        fn SetWindowLongPtrW(hwnd: HWND, n_index: i32, dw_new_long: isize) -> isize;
        fn GetWindowLongPtrW(hwnd: HWND, n_index: i32) -> isize;
        fn OpenClipboard(hwnd: HWND) -> BOOL;
        fn CloseClipboard() -> BOOL;
        fn EmptyClipboard() -> BOOL;
        fn SetClipboardData(u_format: UINT, h_mem: HANDLE) -> HANDLE;
        fn GetClipboardData(u_format: UINT) -> HANDLE;
        fn SetTimer(hwnd: HWND, n_id_event: usize, u_elapse: UINT, lp_timer_func: *const c_void) -> usize;
        fn KillTimer(hwnd: HWND, u_id_event: usize) -> BOOL;
        fn GetDpiForWindow(hwnd: HWND) -> UINT;
        fn SetProcessDpiAwarenessContext(value: isize) -> BOOL;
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
            hdc_src: HDC,
            x1: i32,
            y1: i32,
            rop: DWORD,
        ) -> BOOL;
        fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
        fn CreatePen(i_style: i32, c_width: i32, color: COLORREF) -> HPEN;
        fn RoundRect(
            hdc: HDC,
            left: i32,
            top: i32,
            right: i32,
            bottom: i32,
            width: i32,
            height: i32,
        ) -> BOOL;
        fn SetBkMode(hdc: HDC, mode: i32) -> i32;
        fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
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
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: HWND,
            dw_attribute: DWORD,
            pv_attribute: *const c_void,
            cb_attribute: DWORD,
        ) -> HRESULT;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
        fn GlobalAlloc(u_flags: UINT, dw_bytes: usize) -> HGLOBAL;
        fn GlobalLock(h_mem: HGLOBAL) -> *mut c_void;
        fn GlobalUnlock(h_mem: HGLOBAL) -> BOOL;
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    #[derive(Clone, Copy)]
    enum BtnKind {
        Num,
        Fn,
        Eq,
    }

    #[derive(Clone, Copy)]
    enum BtnAction {
        Digit(char),
        Decimal,
        Add,
        Sub,
        Mul,
        Div,
        Equals,
        Percent,
        ClearEntry,
        ClearAll,
        Backspace,
        Reciprocal,
        Square,
        Sqrt,
        Negate,
    }

    #[derive(Clone, Copy)]
    struct ButtonDef {
        label: &'static str,
        kind: BtnKind,
        action: BtnAction,
        small_font: bool,
    }

    const BUTTONS: [ButtonDef; 24] = [
        // Row 0
        ButtonDef { label: "%", kind: BtnKind::Fn, action: BtnAction::Percent, small_font: false },
        ButtonDef { label: "CE", kind: BtnKind::Fn, action: BtnAction::ClearEntry, small_font: true },
        ButtonDef { label: "C", kind: BtnKind::Fn, action: BtnAction::ClearAll, small_font: true },
        ButtonDef { label: "\u{232B}", kind: BtnKind::Fn, action: BtnAction::Backspace, small_font: false },
        // Row 1
        ButtonDef { label: "1/x", kind: BtnKind::Fn, action: BtnAction::Reciprocal, small_font: true },
        ButtonDef { label: "x\u{00B2}", kind: BtnKind::Fn, action: BtnAction::Square, small_font: true },
        ButtonDef { label: "\u{221A}x", kind: BtnKind::Fn, action: BtnAction::Sqrt, small_font: true },
        ButtonDef { label: "\u{00F7}", kind: BtnKind::Fn, action: BtnAction::Div, small_font: false },
        // Row 2
        ButtonDef { label: "7", kind: BtnKind::Num, action: BtnAction::Digit('7'), small_font: false },
        ButtonDef { label: "8", kind: BtnKind::Num, action: BtnAction::Digit('8'), small_font: false },
        ButtonDef { label: "9", kind: BtnKind::Num, action: BtnAction::Digit('9'), small_font: false },
        ButtonDef { label: "\u{00D7}", kind: BtnKind::Fn, action: BtnAction::Mul, small_font: false },
        // Row 3
        ButtonDef { label: "4", kind: BtnKind::Num, action: BtnAction::Digit('4'), small_font: false },
        ButtonDef { label: "5", kind: BtnKind::Num, action: BtnAction::Digit('5'), small_font: false },
        ButtonDef { label: "6", kind: BtnKind::Num, action: BtnAction::Digit('6'), small_font: false },
        ButtonDef { label: "\u{2212}", kind: BtnKind::Fn, action: BtnAction::Sub, small_font: false },
        // Row 4
        ButtonDef { label: "1", kind: BtnKind::Num, action: BtnAction::Digit('1'), small_font: false },
        ButtonDef { label: "2", kind: BtnKind::Num, action: BtnAction::Digit('2'), small_font: false },
        ButtonDef { label: "3", kind: BtnKind::Num, action: BtnAction::Digit('3'), small_font: false },
        ButtonDef { label: "+", kind: BtnKind::Fn, action: BtnAction::Add, small_font: false },
        // Row 5
        ButtonDef { label: "\u{00B1}", kind: BtnKind::Num, action: BtnAction::Negate, small_font: false },
        ButtonDef { label: "0", kind: BtnKind::Num, action: BtnAction::Digit('0'), small_font: false },
        ButtonDef { label: ".", kind: BtnKind::Num, action: BtnAction::Decimal, small_font: false },
        ButtonDef { label: "=", kind: BtnKind::Eq, action: BtnAction::Equals, small_font: false },
    ];

    struct AppState {
        engine: CalcEngine,
        hover_idx: Option<usize>,
        press_idx: Option<usize>,
        tracking_mouse: bool,
        copied_flash: bool,
        btn_rects: [RECT; 24],
        dpi: u32,
        // Cached backbuffer
        mem_dc: HDC,
        mem_bmp: HBITMAP,
        old_bmp: HGDIOBJ,
        buf_w: i32,
        buf_h: i32,
        // Cached fonts
        font_dpi: u32,
        font_title: HFONT,
        font_expr: HFONT,
        font_btn: HFONT,
        font_btn_small: HFONT,
        font_toast: HFONT,
        font_res_heights: [(i32, HFONT); 5],
    }

    impl AppState {
        fn new() -> Self {
            Self {
                engine: CalcEngine::new(),
                hover_idx: None,
                press_idx: None,
                tracking_mouse: false,
                copied_flash: false,
                btn_rects: [RECT::default(); 24],
                dpi: 96,
                mem_dc: null_mut(),
                mem_bmp: null_mut(),
                old_bmp: null_mut(),
                buf_w: 0,
                buf_h: 0,
                font_dpi: 0,
                font_title: null_mut(),
                font_expr: null_mut(),
                font_btn: null_mut(),
                font_btn_small: null_mut(),
                font_toast: null_mut(),
                font_res_heights: [(0, null_mut()); 5],
            }
        }

        fn scale(&self, px: i32) -> i32 {
            ((px as i64 * self.dpi as i64 + 48) / 96) as i32
        }

        unsafe fn ensure_fonts(&mut self) {
            if self.font_dpi == self.dpi && !self.font_btn.is_null() {
                return;
            }
            self.release_fonts();
            let face = to_wide("Segoe UI");
            let dpi = self.dpi;
            let mk = |px: i32, weight: i32| -> HFONT {
                let scaled = ((px as i64 * dpi as i64 + 48) / 96) as i32;
                CreateFontW(
                    -scaled,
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
            };
            self.font_title = mk(16, FW_SEMIBOLD);
            self.font_expr = mk(14, FW_NORMAL);
            self.font_btn = mk(19, FW_NORMAL);
            self.font_btn_small = mk(14, FW_NORMAL);
            self.font_toast = mk(12, FW_MEDIUM);
            let heights = [44, 36, 30, 25, 20];
            for (i, &h) in heights.iter().enumerate() {
                self.font_res_heights[i] = (h, mk(h, FW_SEMIBOLD));
            }
            self.font_dpi = self.dpi;
        }

        unsafe fn release_fonts(&mut self) {
            for f in [
                self.font_title,
                self.font_expr,
                self.font_btn,
                self.font_btn_small,
                self.font_toast,
            ] {
                if !f.is_null() {
                    DeleteObject(f as HGDIOBJ);
                }
            }
            self.font_title = null_mut();
            self.font_expr = null_mut();
            self.font_btn = null_mut();
            self.font_btn_small = null_mut();
            self.font_toast = null_mut();
            for entry in &mut self.font_res_heights {
                if !entry.1.is_null() {
                    DeleteObject(entry.1 as HGDIOBJ);
                    entry.1 = null_mut();
                }
            }
            self.font_dpi = 0;
        }

        unsafe fn ensure_backbuffer(&mut self, hdc_wnd: HDC, w: i32, h: i32) {
            if w <= 0 || h <= 0 {
                return;
            }
            if !self.mem_dc.is_null() && self.buf_w == w && self.buf_h == h {
                return;
            }
            self.release_backbuffer();
            self.mem_dc = CreateCompatibleDC(hdc_wnd);
            self.mem_bmp = CreateCompatibleBitmap(hdc_wnd, w, h);
            self.old_bmp = SelectObject(self.mem_dc, self.mem_bmp as HGDIOBJ);
            self.buf_w = w;
            self.buf_h = h;
        }

        unsafe fn release_backbuffer(&mut self) {
            if !self.mem_dc.is_null() {
                if !self.old_bmp.is_null() {
                    SelectObject(self.mem_dc, self.old_bmp);
                    self.old_bmp = null_mut();
                }
                if !self.mem_bmp.is_null() {
                    DeleteObject(self.mem_bmp as HGDIOBJ);
                    self.mem_bmp = null_mut();
                }
                DeleteDC(self.mem_dc);
                self.mem_dc = null_mut();
            }
            self.buf_w = 0;
            self.buf_h = 0;
        }

        fn layout(&mut self, w: i32, h: i32) {
            let pad = self.scale(4);
            let gap = self.scale(3);
            let top_area = ((h as f64) * 0.29).round() as i32;
            let min_top = self.scale(128);
            let grid_top = top_area.max(min_top);
            let grid_h = (h - grid_top - pad).max(1);
            let grid_w = (w - pad * 2).max(1);

            let cols = 4;
            let rows = 6;
            let btn_w = (grid_w - gap * (cols - 1)) / cols;
            let btn_h = (grid_h - gap * (rows - 1)) / rows;

            for r in 0..rows {
                for c in 0..cols {
                    let idx = (r * cols + c) as usize;
                    let left = pad + c * (btn_w + gap);
                    let top = grid_top + r * (btn_h + gap);
                    let right = if c == cols - 1 { w - pad } else { left + btn_w };
                    let bottom = if r == rows - 1 { h - pad } else { top + btn_h };
                    self.btn_rects[idx] = RECT { left, top, right, bottom };
                }
            }
        }

        fn hit_test(&self, x: i32, y: i32) -> Option<usize> {
            for (i, rc) in self.btn_rects.iter().enumerate() {
                if x >= rc.left && x < rc.right && y >= rc.top && y < rc.bottom {
                    return Some(i);
                }
            }
            None
        }

        fn apply_action(&mut self, action: BtnAction) {
            match action {
                BtnAction::Digit(d) => self.engine.digit(d),
                BtnAction::Decimal => self.engine.decimal(),
                BtnAction::Add => self.engine.set_op(Op::Add),
                BtnAction::Sub => self.engine.set_op(Op::Sub),
                BtnAction::Mul => self.engine.set_op(Op::Mul),
                BtnAction::Div => self.engine.set_op(Op::Div),
                BtnAction::Equals => self.engine.equals(),
                BtnAction::Percent => self.engine.percent(),
                BtnAction::ClearEntry => self.engine.clear_entry(),
                BtnAction::ClearAll => self.engine.clear_all(),
                BtnAction::Backspace => self.engine.backspace(),
                BtnAction::Reciprocal => self.engine.reciprocal(),
                BtnAction::Square => self.engine.square(),
                BtnAction::Sqrt => self.engine.sqrt(),
                BtnAction::Negate => self.engine.negate(),
            }
        }

        unsafe fn paint(&mut self, hdc_wnd: HDC, w: i32, h: i32) {
            self.ensure_fonts();
            self.ensure_backbuffer(hdc_wnd, w, h);
            if self.mem_dc.is_null() {
                return;
            }
            self.layout(w, h);
            let hdc = self.mem_dc;

            // Fill background
            let full = RECT { left: 0, top: 0, right: w, bottom: h };
            let bg_brush = CreateSolidBrush(COL_BG);
            FillRect(hdc, &full, bg_brush);
            DeleteObject(bg_brush as HGDIOBJ);

            SetBkMode(hdc, TRANSPARENT);

            // Header title "Standard"
            let margin = self.scale(16);
            let mut title_rc = RECT {
                left: margin,
                top: self.scale(10),
                right: w - margin,
                bottom: self.scale(38),
            };
            SelectObject(hdc, self.font_title as HGDIOBJ);
            SetTextColor(hdc, COL_TEXT);
            let title_w = to_wide("Standard");
            DrawTextW(hdc, title_w.as_ptr(), -1, &mut title_rc, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);

            // Subtle "Copied" toast pill
            if self.copied_flash {
                let mut toast_rc = RECT {
                    left: w - margin - self.scale(68),
                    top: self.scale(12),
                    right: w - margin,
                    bottom: self.scale(34),
                };
                let pill_brush = CreateSolidBrush(COL_BTN_EQ);
                let pill_pen = CreatePen(PS_SOLID, 1, COL_BTN_EQ_BORDER);
                let old_b = SelectObject(hdc, pill_brush as HGDIOBJ);
                let old_p = SelectObject(hdc, pill_pen as HGDIOBJ);
                let r = self.scale(10);
                RoundRect(hdc, toast_rc.left, toast_rc.top, toast_rc.right, toast_rc.bottom, r, r);
                SelectObject(hdc, old_b);
                SelectObject(hdc, old_p);
                DeleteObject(pill_brush as HGDIOBJ);
                DeleteObject(pill_pen as HGDIOBJ);

                SelectObject(hdc, self.font_toast as HGDIOBJ);
                SetTextColor(hdc, COL_TEXT);
                let copied_w = to_wide("Copied");
                DrawTextW(hdc, copied_w.as_ptr(), -1, &mut toast_rc, DT_SINGLELINE | DT_CENTER | DT_VCENTER | DT_NOPREFIX);
            }

            // Expression line
            let grid_top = self.btn_rects[0].top;
            let mut expr_rc = RECT {
                left: margin,
                top: self.scale(42),
                right: w - margin,
                bottom: self.scale(68),
            };
            SelectObject(hdc, self.font_expr as HGDIOBJ);
            SetTextColor(hdc, COL_TEXT_DIM);
            let expr_w = to_wide(self.engine.expression_text());
            DrawTextW(hdc, expr_w.as_ptr(), -1, &mut expr_rc, DT_SINGLELINE | DT_RIGHT | DT_VCENTER | DT_NOPREFIX);

            // Main display value (auto-fit font size)
            let display = self.engine.display_text();
            let disp_len = display.chars().count();
            let res_font = if self.engine.has_error() {
                if disp_len > 16 { self.font_res_heights[4].1 } else { self.font_res_heights[3].1 }
            } else if disp_len <= 11 {
                self.font_res_heights[0].1
            } else if disp_len <= 14 {
                self.font_res_heights[1].1
            } else if disp_len <= 17 {
                self.font_res_heights[2].1
            } else if disp_len <= 21 {
                self.font_res_heights[3].1
            } else {
                self.font_res_heights[4].1
            };

            let mut disp_rc = RECT {
                left: margin,
                top: self.scale(66),
                right: w - margin,
                bottom: (grid_top - self.scale(10)).max(self.scale(116)),
            };
            SelectObject(hdc, res_font as HGDIOBJ);
            SetTextColor(hdc, if self.engine.has_error() { COL_TEXT_ERR } else { COL_TEXT });
            let disp_w = to_wide(&display);
            DrawTextW(hdc, disp_w.as_ptr(), -1, &mut disp_rc, DT_SINGLELINE | DT_RIGHT | DT_VCENTER | DT_NOPREFIX);

            // Buttons (hover pills + rounded Fluent 2 styling)
            let radius = self.scale(8);
            let pen_norm = CreatePen(PS_SOLID, 1, COL_BTN_BORDER);
            let pen_eq = CreatePen(PS_SOLID, 1, COL_BTN_EQ_BORDER);

            for (i, def) in BUTTONS.iter().enumerate() {
                let mut rc = self.btn_rects[i];
                let hovered = self.hover_idx == Some(i);
                let pressed = self.press_idx == Some(i);

                let fill = match def.kind {
                    BtnKind::Num => {
                        if pressed { COL_BTN_NUM_PRESS }
                        else if hovered { COL_BTN_NUM_HOVER }
                        else { COL_BTN_NUM }
                    }
                    BtnKind::Fn => {
                        if pressed { COL_BTN_FN_PRESS }
                        else if hovered { COL_BTN_FN_HOVER }
                        else { COL_BTN_FN }
                    }
                    BtnKind::Eq => {
                        if pressed { COL_BTN_EQ_PRESS }
                        else if hovered { COL_BTN_EQ_HOVER }
                        else { COL_BTN_EQ }
                    }
                };

                let brush = CreateSolidBrush(fill);
                let pen = match def.kind {
                    BtnKind::Eq => pen_eq,
                    _ => pen_norm,
                };
                let old_b = SelectObject(hdc, brush as HGDIOBJ);
                let old_p = SelectObject(hdc, pen as HGDIOBJ);
                RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, radius, radius);
                SelectObject(hdc, old_b);
                SelectObject(hdc, old_p);
                DeleteObject(brush as HGDIOBJ);

                // Hover pill highlight accent bar on bottom edge of hovered non-eq button
                if hovered && !pressed && !matches!(def.kind, BtnKind::Eq) {
                    let bar_w = ((rc.right - rc.left) / 3).max(self.scale(14));
                    let cx = (rc.left + rc.right) / 2;
                    let pill = RECT {
                        left: cx - bar_w / 2,
                        top: rc.bottom - self.scale(4),
                        right: cx + bar_w / 2,
                        bottom: rc.bottom - self.scale(2),
                    };
                    let ab = CreateSolidBrush(COL_TEXT_ACCENT);
                    FillRect(hdc, &pill, ab);
                    DeleteObject(ab as HGDIOBJ);
                }

                SelectObject(
                    hdc,
                    if def.small_font { self.font_btn_small } else { self.font_btn } as HGDIOBJ,
                );
                SetTextColor(hdc, COL_TEXT);
                let lbl = to_wide(def.label);
                DrawTextW(hdc, lbl.as_ptr(), -1, &mut rc, DT_SINGLELINE | DT_CENTER | DT_VCENTER | DT_NOPREFIX);
            }

            DeleteObject(pen_norm as HGDIOBJ);
            DeleteObject(pen_eq as HGDIOBJ);

            BitBlt(hdc_wnd, 0, 0, w, h, hdc, 0, 0, SRCCOPY);
        }
    }

    impl Drop for AppState {
        fn drop(&mut self) {
            unsafe {
                self.release_backbuffer();
                self.release_fonts();
            }
        }
    }

    unsafe fn copy_to_clipboard(hwnd: HWND, text: &str) -> bool {
        if OpenClipboard(hwnd) == 0 {
            return false;
        }
        EmptyClipboard();
        let wide = to_wide(text);
        let bytes = wide.len() * std::mem::size_of::<u16>();
        let h_mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if !h_mem.is_null() {
            let ptr = GlobalLock(h_mem) as *mut u16;
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                GlobalUnlock(h_mem);
                SetClipboardData(CF_UNICODETEXT, h_mem);
                CloseClipboard();
                return true;
            }
        }
        CloseClipboard();
        false
    }

    unsafe fn read_clipboard(hwnd: HWND) -> Option<String> {
        if OpenClipboard(hwnd) == 0 {
            return None;
        }
        let h_mem = GetClipboardData(CF_UNICODETEXT);
        let mut out = None;
        if !h_mem.is_null() {
            let ptr = GlobalLock(h_mem) as *const u16;
            if !ptr.is_null() {
                let mut len = 0;
                while *ptr.add(len) != 0 && len < 64 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                out = Some(String::from_utf16_lossy(slice));
                GlobalUnlock(h_mem);
            }
        }
        CloseClipboard();
        out
    }

    unsafe fn apply_dwm_dark_frame(hwnd: HWND) {
        let dark: i32 = 1;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as DWORD,
        );
        let round: i32 = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &round as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as DWORD,
        );
        let border = COL_BORDER_DWM;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border as *const COLORREF as *const c_void,
            std::mem::size_of::<COLORREF>() as DWORD,
        );
        let caption = COL_BG;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            &caption as *const COLORREF as *const c_void,
            std::mem::size_of::<COLORREF>() as DWORD,
        );
        let text_col = COL_TEXT;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR,
            &text_col as *const COLORREF as *const c_void,
            std::mem::size_of::<COLORREF>() as DWORD,
        );
    }

    unsafe fn get_state(hwnd: HWND) -> *mut AppState {
        GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: UINT,
        w_param: WPARAM,
        l_param: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_NCCREATE => {
                let cs = &*(l_param as *const CREATESTRUCTW);
                let state = cs.lp_create_params as *mut AppState;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
                return 1;
            }
            WM_NCDESTROY => {
                let ptr = get_state(hwnd);
                if !ptr.is_null() {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(ptr));
                }
                return 0;
            }
            WM_DESTROY => {
                KillTimer(hwnd, TIMER_COPY_FLASH);
                PostQuitMessage(0);
                return 0;
            }
            WM_ERASEBKGND => return 1,
            WM_SIZE => {
                InvalidateRect(hwnd, null(), 0);
                return 0;
            }
            WM_GETMINMAXINFO => {
                let mmi = &mut *(l_param as *mut MINMAXINFO);
                let ptr = get_state(hwnd);
                if !ptr.is_null() {
                    let s = &*ptr;
                    mmi.pt_min_track_size.x = s.scale(290);
                    mmi.pt_min_track_size.y = s.scale(430);
                } else {
                    mmi.pt_min_track_size.x = 290;
                    mmi.pt_min_track_size.y = 430;
                }
                return 0;
            }
            WM_DPICHANGED => {
                let ptr = get_state(hwnd);
                if !ptr.is_null() {
                    (*ptr).dpi = (w_param & 0xFFFF) as u32;
                    InvalidateRect(hwnd, null(), 0);
                }
                return 0;
            }
            WM_TIMER => {
                if w_param == TIMER_COPY_FLASH {
                    KillTimer(hwnd, TIMER_COPY_FLASH);
                    let ptr = get_state(hwnd);
                    if !ptr.is_null() {
                        (*ptr).copied_flash = false;
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
                return 0;
            }
            WM_MOUSEMOVE => {
                let ptr = get_state(hwnd);
                if !ptr.is_null() {
                    let s = &mut *ptr;
                    if !s.tracking_mouse {
                        let mut tme = TRACKMOUSEEVENT {
                            cb_size: std::mem::size_of::<TRACKMOUSEEVENT>() as DWORD,
                            dw_flags: TME_LEAVE,
                            hwnd_track: hwnd,
                            dw_hover_time: 0,
                        };
                        TrackMouseEvent(&mut tme);
                        s.tracking_mouse = true;
                    }
                    let x = (l_param & 0xFFFF) as i16 as i32;
                    let y = ((l_param >> 16) & 0xFFFF) as i16 as i32;
                    let hit = s.hit_test(x, y);
                    if hit != s.hover_idx {
                        s.hover_idx = hit;
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
                return 0;
            }
            WM_MOUSELEAVE => {
                let ptr = get_state(hwnd);
                if !ptr.is_null() {
                    let s = &mut *ptr;
                    s.tracking_mouse = false;
                    if s.hover_idx.is_some() {
                        s.hover_idx = None;
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
                return 0;
            }
            WM_LBUTTONDOWN => {
                let ptr = get_state(hwnd);
                if !ptr.is_null() {
                    let s = &mut *ptr;
                    let x = (l_param & 0xFFFF) as i16 as i32;
                    let y = ((l_param >> 16) & 0xFFFF) as i16 as i32;
                    let hit = s.hit_test(x, y);
                    s.press_idx = hit;
                    if hit.is_some() {
                        SetCapture(hwnd);
                    }
                    InvalidateRect(hwnd, null(), 0);
                }
                return 0;
            }
            WM_LBUTTONUP => {
                let ptr = get_state(hwnd);
                if !ptr.is_null() {
                    let s = &mut *ptr;
                    let x = (l_param & 0xFFFF) as i16 as i32;
                    let y = ((l_param >> 16) & 0xFFFF) as i16 as i32;
                    let pressed = s.press_idx.take();
                    ReleaseCapture();
                    if let Some(idx) = pressed {
                        if s.hit_test(x, y) == Some(idx) {
                            s.apply_action(BUTTONS[idx].action);
                        }
                    }
                    InvalidateRect(hwnd, null(), 0);
                }
                return 0;
            }
            WM_KEYDOWN => {
                let ptr = get_state(hwnd);
                if !ptr.is_null() {
                    let s = &mut *ptr;
                    let ctrl = (GetKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
                    if ctrl && w_param == VK_C {
                        let txt = s.engine.copy_text();
                        if copy_to_clipboard(hwnd, &txt) {
                            s.copied_flash = true;
                            SetTimer(hwnd, TIMER_COPY_FLASH, 900, null());
                            InvalidateRect(hwnd, null(), 0);
                        }
                        return 0;
                    }
                    if ctrl && w_param == VK_V {
                        if let Some(txt) = read_clipboard(hwnd) {
                            s.engine.paste_text(&txt);
                            InvalidateRect(hwnd, null(), 0);
                        }
                        return 0;
                    }
                    match w_param {
                        VK_ESCAPE => {
                            s.engine.clear_all();
                            InvalidateRect(hwnd, null(), 0);
                            return 0;
                        }
                        VK_DELETE => {
                            s.engine.clear_entry();
                            InvalidateRect(hwnd, null(), 0);
                            return 0;
                        }
                        VK_BACK => {
                            s.engine.backspace();
                            InvalidateRect(hwnd, null(), 0);
                            return 0;
                        }
                        VK_RETURN => {
                            s.engine.equals();
                            InvalidateRect(hwnd, null(), 0);
                            return 0;
                        }
                        VK_F9 => {
                            s.engine.negate();
                            InvalidateRect(hwnd, null(), 0);
                            return 0;
                        }
                        _ => {}
                    }
                }
            }
            WM_CHAR => {
                let ptr = get_state(hwnd);
                if !ptr.is_null() {
                    let s = &mut *ptr;
                    let ctrl = (GetKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
                    if ctrl {
                        return 0;
                    }
                    if let Some(ch) = char::from_u32(w_param as u32) {
                        let handled = match ch {
                            '0'..='9' => { s.engine.digit(ch); true }
                            '.' => { s.engine.decimal(); true }
                            '+' => { s.engine.set_op(Op::Add); true }
                            '-' => { s.engine.set_op(Op::Sub); true }
                            '*' => { s.engine.set_op(Op::Mul); true }
                            '/' => { s.engine.set_op(Op::Div); true }
                            '%' => { s.engine.percent(); true }
                            '=' => { s.engine.equals(); true }
                            _ => false,
                        };
                        if handled {
                            InvalidateRect(hwnd, null(), 0);
                            return 0;
                        }
                    }
                }
            }
            WM_PAINT => {
                let ptr = get_state(hwnd);
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                if !ptr.is_null() {
                    let mut rc = RECT::default();
                    GetClientRect(hwnd, &mut rc);
                    (*ptr).paint(hdc, rc.right - rc.left, rc.bottom - rc.top);
                }
                EndPaint(hwnd, &ps);
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, w_param, l_param)
    }

    pub fn run() {
        unsafe {
            // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = -4
            let _ = SetProcessDpiAwarenessContext(-4);

            let h_instance = GetModuleHandleW(null());
            let class_name = to_wide("FerrisCalcWindowClass");
            let title = to_wide("Ferris Calc");

            let wc = WNDCLASSEXW {
                cb_size: std::mem::size_of::<WNDCLASSEXW>() as UINT,
                style: CS_HREDRAW | CS_VREDRAW,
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
            RegisterClassExW(&wc);

            let style = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;
            let mut wr = RECT { left: 0, top: 0, right: 320, bottom: 500 };
            AdjustWindowRectEx(&mut wr, style, 0, 0);
            let win_w = wr.right - wr.left;
            let win_h = wr.bottom - wr.top;
            let scr_w = GetSystemMetrics(SM_CXSCREEN);
            let scr_h = GetSystemMetrics(SM_CYSCREEN);
            let x = if scr_w > win_w { (scr_w - win_w) / 2 } else { CW_USEDEFAULT };
            let y = if scr_h > win_h { (scr_h - win_h) / 2 } else { CW_USEDEFAULT };

            let state = Box::into_raw(Box::new(AppState::new()));
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                title.as_ptr(),
                style | WS_VISIBLE,
                x,
                y,
                win_w,
                win_h,
                null_mut(),
                null_mut(),
                h_instance,
                state as *mut c_void,
            );
            if hwnd.is_null() {
                drop(Box::from_raw(state));
                return;
            }

            let dpi = GetDpiForWindow(hwnd);
            if dpi > 0 {
                (*state).dpi = dpi;
            }
            apply_dwm_dark_frame(hwnd);
            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

#[cfg(not(test))]
fn main() {
    win32::run();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_arithmetic_and_float_cleanup() {
        let mut c = CalcEngine::new();
        c.digit('0');
        c.decimal();
        c.digit('1');
        c.set_op(Op::Add);
        c.digit('0');
        c.decimal();
        c.digit('2');
        c.equals();
        assert_eq!(c.display_text(), "0.3");
        assert_eq!(c.expression_text(), "0.1 + 0.2 =");
    }

    #[test]
    fn chained_ops_and_repeat_equals() {
        let mut c = CalcEngine::new();
        c.digit('5');
        c.set_op(Op::Add);
        c.digit('3');
        c.set_op(Op::Mul);
        assert_eq!(c.display_text(), "8");
        c.digit('2');
        c.equals();
        assert_eq!(c.display_text(), "16");
        c.equals();
        assert_eq!(c.display_text(), "32");
    }

    #[test]
    fn div_by_zero_and_clear() {
        let mut c = CalcEngine::new();
        c.digit('9');
        c.set_op(Op::Div);
        c.digit('0');
        c.equals();
        assert!(c.has_error());
        assert_eq!(c.display_text(), "Cannot divide by zero");
        c.clear_all();
        assert!(!c.has_error());
        assert_eq!(c.display_text(), "0");
    }

    #[test]
    fn unary_operations() {
        let mut c = CalcEngine::new();
        c.digit('5');
        c.square();
        assert_eq!(c.display_text(), "25");
        c.sqrt();
        assert_eq!(c.display_text(), "5");
        c.clear_all();
        c.digit('4');
        c.reciprocal();
        assert_eq!(c.display_text(), "0.25");
        c.clear_all();
        c.digit('9');
        c.negate();
        c.sqrt();
        assert!(c.has_error());
        assert_eq!(c.display_text(), "Invalid input");
    }

    #[test]
    fn percent_behavior() {
        let mut c = CalcEngine::new();
        c.digit('2');
        c.digit('0');
        c.digit('0');
        c.set_op(Op::Add);
        c.digit('1');
        c.digit('0');
        c.percent();
        assert_eq!(c.display_text(), "20");
        c.equals();
        assert_eq!(c.display_text(), "220");
    }

    #[test]
    fn display_commas_and_backspace() {
        let mut c = CalcEngine::new();
        for ch in "1234567".chars() {
            c.digit(ch);
        }
        assert_eq!(c.display_text(), "1,234,567");
        assert_eq!(c.copy_text(), "1234567");
        c.backspace();
        assert_eq!(c.display_text(), "123,456");
    }

    #[test]
    fn paste_text_cleans_commas() {
        let mut c = CalcEngine::new();
        c.paste_text(" 1,024.5 ");
        assert_eq!(c.display_text(), "1,024.5");
        c.set_op(Op::Mul);
        c.digit('2');
        c.equals();
        assert_eq!(c.display_text(), "2,049");
    }
}
