#![cfg_attr(not(test), windows_subsystem = "windows")]

use std::ffi::{c_void, OsStr};
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

// ---------------------------------------------------------------------------
// Win32 & GDI+ Types and Constants
// ---------------------------------------------------------------------------

type Hwnd = *mut c_void;
type Hdc = *mut c_void;
type Hinstance = *mut c_void;
type Hcursor = *mut c_void;
type Hicon = *mut c_void;
type Hbrush = *mut c_void;
type Hbitmap = *mut c_void;
type Hfont = *mut c_void;
type Hpen = *mut c_void;
type Hgdiobj = *mut c_void;
type Hmenu = *mut c_void;
type GpImage = *mut c_void;
type GpGraphics = *mut c_void;
type Wparam = usize;
type Lparam = isize;
type Lresult = isize;
type Bool = i32;

const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;
const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const CW_USEDEFAULT: i32 = -2147483648;
const SW_SHOW: i32 = 5;

const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_PAINT: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_KEYDOWN: u32 = 0x0100;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_MOUSEWHEEL: u32 = 0x020A;

const VK_ESCAPE: usize = 0x1B;
const VK_LEFT: usize = 0x25;
const VK_RIGHT: usize = 0x27;
const VK_CONTROL: i32 = 0x11;
const VK_0: usize = 0x30;
const VK_1: usize = 0x31;
const VK_O: usize = 0x4F;
const VK_NUMPAD0: usize = 0x60;
const VK_NUMPAD1: usize = 0x61;

const IDC_ARROW: usize = 32512;
const IDC_SIZEALL: usize = 32646;

const GWLP_USERDATA: i32 = -21;

const SRCCOPY: u32 = 0x00CC_0020;
const TRANSPARENT: i32 = 1;
const PS_SOLID: i32 = 0;

const DT_LEFT: u32 = 0x0000_0000;
const DT_CENTER: u32 = 0x0000_0001;
const DT_RIGHT: u32 = 0x0000_0002;
const DT_VCENTER: u32 = 0x0000_0004;
const DT_SINGLELINE: u32 = 0x0000_0020;
const DT_END_ELLIPSIS: u32 = 0x0000_8000;
const DT_NOPREFIX: u32 = 0x0000_0800;

const FW_NORMAL: i32 = 400;
const FW_SEMIBOLD: i32 = 600;
const DEFAULT_CHARSET: u32 = 1;
const CLEARTYPE_QUALITY: u32 = 5;

const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWA_BORDER_COLOR: u32 = 34;
const DWMWA_CAPTION_COLOR: u32 = 35;
const DWMWA_TEXT_COLOR: u32 = 36;
const DWMWCP_ROUND: i32 = 2;

const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
const OFN_HIDEREADONLY: u32 = 0x0000_0004;

const INTERPOLATION_MODE_HIGH_QUALITY_BICUBIC: i32 = 7;
const SMOOTHING_MODE_HIGH_QUALITY: i32 = 2;
const PIXEL_OFFSET_MODE_HIGH_QUALITY: i32 = 2;

const STATUS_BAR_HEIGHT: i32 = 32;
const MIN_ZOOM: f64 = 0.10;
const MAX_ZOOM: f64 = 8.00;
const WHEEL_ZOOM_FACTOR: f64 = 1.15;

// Colors (COLORREF = 0x00BBGGRR, ARGB = 0xAARRGGBB)
const CANVAS_COLORREF: u32 = 0x0014_1414; // #141414
const CANVAS_ARGB: u32 = 0xFF14_1414;
const BAR_BG_COLORREF: u32 = 0x001C_1C1C; // #1C1C1C
const BAR_BORDER_COLORREF: u32 = 0x002B_2B2B; // #2B2B2B
const TEXT_PRIMARY_COLORREF: u32 = 0x00ED_EDED; // #EDEDED
const TEXT_MUTED_COLORREF: u32 = 0x00A8_A8A8; // #A8A8A8
const TEXT_HINT_COLORREF: u32 = 0x006E_6E6E; // #6E6E6E

const CAPTION_COLORREF: u32 = 0x0014_1414;
const CAPTION_TEXT_COLORREF: u32 = 0x00F0_F0F0;
const WINDOW_BORDER_COLORREF: u32 = 0x002C_2C2C;

const SUPPORTED_EXTS: &[&str] = &["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff"];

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
#[derive(Clone, Copy, Default)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct Msg {
    hwnd: Hwnd,
    message: u32,
    w_param: Wparam,
    l_param: Lparam,
    time: u32,
    pt: Point,
    l_private: u32,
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

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: usize,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

#[repr(C)]
struct GdiplusStartupOutput {
    notification_hook: Option<unsafe extern "system" fn(*mut usize) -> i32>,
    notification_unhook: Option<unsafe extern "system" fn(usize)>,
}

#[repr(C)]
struct OpenFileNameW {
    l_struct_size: u32,
    hwnd_owner: Hwnd,
    h_instance: Hinstance,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: Lparam,
    lpfn_hook: *const c_void,
    lp_template_name: *const u16,
    pv_reserved: *mut c_void,
    dw_reserved: u32,
    flags_ex: u32,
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
        h_wnd_parent: Hwnd,
        h_menu: Hmenu,
        h_instance: Hinstance,
        lp_param: *mut c_void,
    ) -> Hwnd;
    fn DefWindowProcW(hwnd: Hwnd, msg: u32, wparam: Wparam, lparam: Lparam) -> Lresult;
    fn ShowWindow(hwnd: Hwnd, cmd_show: i32) -> Bool;
    fn UpdateWindow(hwnd: Hwnd) -> Bool;
    fn GetMessageW(msg: *mut Msg, hwnd: Hwnd, msg_filter_min: u32, msg_filter_max: u32) -> Bool;
    fn TranslateMessage(msg: *const Msg) -> Bool;
    fn DispatchMessageW(msg: *const Msg) -> Lresult;
    fn PostQuitMessage(exit_code: i32);
    fn BeginPaint(hwnd: Hwnd, lp_paint: *mut PaintStruct) -> Hdc;
    fn EndPaint(hwnd: Hwnd, lp_paint: *const PaintStruct) -> Bool;
    fn InvalidateRect(hwnd: Hwnd, lp_rect: *const Rect, b_erase: Bool) -> Bool;
    fn GetClientRect(hwnd: Hwnd, lp_rect: *mut Rect) -> Bool;
    fn SetWindowLongPtrW(hwnd: Hwnd, n_index: i32, dw_new_long: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: Hwnd, n_index: i32) -> isize;
    fn LoadCursorW(h_instance: Hinstance, lp_cursor_name: *const u16) -> Hcursor;
    fn SetCursor(h_cursor: Hcursor) -> Hcursor;
    fn SetCapture(hwnd: Hwnd) -> Hwnd;
    fn ReleaseCapture() -> Bool;
    fn GetKeyState(n_virt_key: i32) -> i16;
    fn ScreenToClient(hwnd: Hwnd, lp_point: *mut Point) -> Bool;
    fn SetWindowTextW(hwnd: Hwnd, lp_string: *const u16) -> Bool;
    fn DestroyWindow(hwnd: Hwnd) -> Bool;
    fn FillRect(hdc: Hdc, lprc: *const Rect, hbr: Hbrush) -> i32;
    fn DrawTextW(hdc: Hdc, lpch_text: *const u16, cch_text: i32, lprc: *mut Rect, format: u32)
        -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: Hdc) -> Hdc;
    fn DeleteDC(hdc: Hdc) -> Bool;
    fn CreateCompatibleBitmap(hdc: Hdc, cx: i32, cy: i32) -> Hbitmap;
    fn SelectObject(hdc: Hdc, h: Hgdiobj) -> Hgdiobj;
    fn DeleteObject(ho: Hgdiobj) -> Bool;
    fn BitBlt(
        hdc: Hdc,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdc_src: Hdc,
        x1: i32,
        y1: i32,
        rop: u32,
    ) -> Bool;
    fn CreateSolidBrush(color: u32) -> Hbrush;
    fn CreatePen(style: i32, width: i32, color: u32) -> Hpen;
    fn MoveToEx(hdc: Hdc, x: i32, y: i32, lppt: *mut Point) -> Bool;
    fn LineTo(hdc: Hdc, x: i32, y: i32) -> Bool;
    fn SetBkMode(hdc: Hdc, mode: i32) -> i32;
    fn SetTextColor(hdc: Hdc, color: u32) -> u32;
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
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(
        token: *mut usize,
        input: *const GdiplusStartupInput,
        output: *mut GdiplusStartupOutput,
    ) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipLoadImageFromFile(filename: *const u16, image: *mut GpImage) -> i32;
    fn GdipDisposeImage(image: GpImage) -> i32;
    fn GdipGetImageWidth(image: GpImage, width: *mut u32) -> i32;
    fn GdipGetImageHeight(image: GpImage, height: *mut u32) -> i32;
    fn GdipCreateFromHDC(hdc: Hdc, graphics: *mut GpGraphics) -> i32;
    fn GdipDeleteGraphics(graphics: GpGraphics) -> i32;
    fn GdipSetInterpolationMode(graphics: GpGraphics, interpolation_mode: i32) -> i32;
    fn GdipSetSmoothingMode(graphics: GpGraphics, smoothing_mode: i32) -> i32;
    fn GdipSetPixelOffsetMode(graphics: GpGraphics, pixel_offset_mode: i32) -> i32;
    fn GdipDrawImageRectI(
        graphics: GpGraphics,
        image: GpImage,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> i32;
    fn GdipGraphicsClear(graphics: GpGraphics, color: u32) -> i32;
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(lpofn: *mut OpenFileNameW) -> Bool;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: Hwnd,
        dw_attribute: u32,
        pv_attribute: *const c_void,
        cb_attribute: u32,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> Hinstance;
}

// ---------------------------------------------------------------------------
// Helpers & Pure Logic
// ---------------------------------------------------------------------------

fn to_wide_null(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

fn str_to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn loword(l: Lparam) -> i16 {
    (l as u32 & 0xFFFF) as i16
}

fn hiword(l: Lparam) -> i16 {
    ((l as u32 >> 16) & 0xFFFF) as i16
}

fn hiword_wparam(w: Wparam) -> i16 {
    ((w as u32 >> 16) & 0xFFFF) as i16
}

fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            SUPPORTED_EXTS.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

fn collect_sibling_images(path: &Path) -> (Vec<PathBuf>, usize) {
    let abs = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let Some(parent) = abs.parent() else {
        return (vec![abs], 0);
    };

    let mut files: Vec<PathBuf> = match fs::read_dir(parent) {
        Ok(entries) => entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_file() && is_supported_image(p))
            .collect(),
        Err(_) => return (vec![abs], 0),
    };

    files.sort_by(|a, b| {
        let an = a
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let bn = b
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        an.cmp(&bn)
    });

    if files.is_empty() {
        return (vec![abs], 0);
    }

    let target_name = abs
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    let idx = files
        .iter()
        .position(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default()
                == target_name
        })
        .unwrap_or(0);

    (files, idx)
}

fn format_file_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if b < MB {
        format!("{:.1} KB", b / KB)
    } else if b < GB {
        format!("{:.2} MB", b / MB)
    } else {
        format!("{:.2} GB", b / GB)
    }
}

fn cycle_index(current: usize, len: usize, delta: isize) -> usize {
    if len == 0 {
        return 0;
    }
    let len_i = len as isize;
    ((current as isize + delta).rem_euclid(len_i)) as usize
}

fn format_status_right(
    img_w: u32,
    img_h: u32,
    file_size: u64,
    zoom: f64,
    index: usize,
    total: usize,
) -> String {
    let pct = (zoom * 100.0).round() as i32;
    let size = format_file_size(file_size);
    let idx_str = if total > 0 {
        format!("{} / {}", index + 1, total)
    } else {
        "0 / 0".to_string()
    };
    format!(
        "{}\u{00D7}{}    {}    {}%    {}",
        img_w, img_h, size, pct, idx_str
    )
}

#[derive(Clone, Debug)]
struct ViewState {
    zoom: f64,
    fit_mode: bool,
    pan_x: f64,
    pan_y: f64,
    img_w: u32,
    img_h: u32,
}

impl ViewState {
    fn new() -> Self {
        Self {
            zoom: 1.0,
            fit_mode: true,
            pan_x: 0.0,
            pan_y: 0.0,
            img_w: 0,
            img_h: 0,
        }
    }

    fn compute_fit_zoom(view_w: i32, view_h: i32, img_w: u32, img_h: u32) -> f64 {
        if img_w == 0 || img_h == 0 || view_w <= 0 || view_h <= 0 {
            return 1.0;
        }
        let sx = view_w as f64 / img_w as f64;
        let sy = view_h as f64 / img_h as f64;
        sx.min(sy).min(1.0).clamp(MIN_ZOOM, MAX_ZOOM)
    }

    fn reset_fit(&mut self, view_w: i32, view_h: i32) {
        self.fit_mode = true;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        self.zoom = Self::compute_fit_zoom(view_w, view_h, self.img_w, self.img_h);
    }

    fn set_actual_size(&mut self) {
        self.fit_mode = false;
        self.zoom = 1.0;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
    }

    fn update_for_resize(&mut self, view_w: i32, view_h: i32) {
        if self.fit_mode {
            self.zoom = Self::compute_fit_zoom(view_w, view_h, self.img_w, self.img_h);
            self.pan_x = 0.0;
            self.pan_y = 0.0;
        } else {
            self.clamp_pan(view_w, view_h);
        }
    }

    fn zoom_at_cursor(&mut self, steps: f64, cursor_x: f64, cursor_y: f64, view_w: i32, view_h: i32) {
        if self.img_w == 0 || self.img_h == 0 || view_w <= 0 || view_h <= 0 {
            return;
        }
        let old_zoom = self.zoom;
        let factor = WHEEL_ZOOM_FACTOR.powf(steps);
        let new_zoom = (old_zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        if (new_zoom - old_zoom).abs() < f64::EPSILON {
            return;
        }

        let cx = view_w as f64 * 0.5;
        let cy = view_h as f64 * 0.5;
        let rel_x = cursor_x - cx - self.pan_x;
        let rel_y = cursor_y - cy - self.pan_y;
        let ratio = new_zoom / old_zoom;

        self.pan_x = cursor_x - cx - rel_x * ratio;
        self.pan_y = cursor_y - cy - rel_y * ratio;
        self.zoom = new_zoom;
        self.fit_mode = false;
        self.clamp_pan(view_w, view_h);
    }

    fn can_pan(&self, view_w: i32, view_h: i32) -> bool {
        let dw = self.img_w as f64 * self.zoom;
        let dh = self.img_h as f64 * self.zoom;
        dw > view_w as f64 + 1.0 || dh > view_h as f64 + 1.0
    }

    fn clamp_pan(&mut self, view_w: i32, view_h: i32) {
        let dw = self.img_w as f64 * self.zoom;
        let dh = self.img_h as f64 * self.zoom;
        let max_x = ((dw - view_w as f64) * 0.5).max(0.0);
        let max_y = ((dh - view_h as f64) * 0.5).max(0.0);
        self.pan_x = self.pan_x.clamp(-max_x, max_x);
        self.pan_y = self.pan_y.clamp(-max_y, max_y);
    }

    fn image_rect(&self, view_w: i32, view_h: i32) -> (i32, i32, i32, i32) {
        let dw = (self.img_w as f64 * self.zoom).round().max(1.0);
        let dh = (self.img_h as f64 * self.zoom).round().max(1.0);
        let x = ((view_w as f64 - dw) * 0.5 + self.pan_x).round() as i32;
        let y = ((view_h as f64 - dh) * 0.5 + self.pan_y).round() as i32;
        (x, y, dw as i32, dh as i32)
    }
}

// ---------------------------------------------------------------------------
// Application State
// ---------------------------------------------------------------------------

struct AppState {
    hwnd: Hwnd,
    image: GpImage,
    files: Vec<PathBuf>,
    current_idx: usize,
    file_name: String,
    file_size: u64,
    error_msg: Option<String>,
    view: ViewState,

    // Cached backbuffer
    mem_dc: Hdc,
    mem_bmp: Hbitmap,
    old_bmp: Hgdiobj,
    buf_w: i32,
    buf_h: i32,
    dirty: bool,

    // GDI resources
    bar_brush: Hbrush,
    bar_pen: Hpen,
    canvas_brush: Hbrush,
    font_name: Hfont,
    font_meta: Hfont,
    font_hint: Hfont,

    // Drag state
    dragging: bool,
    drag_last_x: i32,
    drag_last_y: i32,

    // Cursors
    cursor_arrow: Hcursor,
    cursor_move: Hcursor,
}

impl AppState {
    unsafe fn new() -> Self {
        let segoe = str_to_wide_null("Segoe UI");
        Self {
            hwnd: null_mut(),
            image: null_mut(),
            files: Vec::new(),
            current_idx: 0,
            file_name: String::new(),
            file_size: 0,
            error_msg: None,
            view: ViewState::new(),

            mem_dc: null_mut(),
            mem_bmp: null_mut(),
            old_bmp: null_mut(),
            buf_w: 0,
            buf_h: 0,
            dirty: true,

            bar_brush: CreateSolidBrush(BAR_BG_COLORREF),
            bar_pen: CreatePen(PS_SOLID, 1, BAR_BORDER_COLORREF),
            canvas_brush: CreateSolidBrush(CANVAS_COLORREF),
            font_name: CreateFontW(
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
                segoe.as_ptr(),
            ),
            font_meta: CreateFontW(
                -12,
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
                segoe.as_ptr(),
            ),
            font_hint: CreateFontW(
                -15,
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
                segoe.as_ptr(),
            ),

            dragging: false,
            drag_last_x: 0,
            drag_last_y: 0,

            cursor_arrow: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
            cursor_move: LoadCursorW(null_mut(), IDC_SIZEALL as *const u16),
        }
    }

    unsafe fn dispose_image(&mut self) {
        if !self.image.is_null() {
            GdipDisposeImage(self.image);
            self.image = null_mut();
        }
    }

    unsafe fn release_backbuffer(&mut self) {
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
        self.buf_w = 0;
        self.buf_h = 0;
    }

    unsafe fn ensure_backbuffer(&mut self, hdc: Hdc, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        if !self.mem_dc.is_null() && self.buf_w == w && self.buf_h == h {
            return;
        }
        self.release_backbuffer();
        let dc = CreateCompatibleDC(hdc);
        if dc.is_null() {
            return;
        }
        let bmp = CreateCompatibleBitmap(hdc, w, h);
        if bmp.is_null() {
            DeleteDC(dc);
            return;
        }
        self.old_bmp = SelectObject(dc, bmp);
        self.mem_dc = dc;
        self.mem_bmp = bmp;
        self.buf_w = w;
        self.buf_h = h;
        self.dirty = true;
    }

    fn canvas_size(&self) -> (i32, i32) {
        let mut rc = Rect::default();
        unsafe {
            if !self.hwnd.is_null() {
                GetClientRect(self.hwnd, &mut rc);
            }
        }
        let w = (rc.right - rc.left).max(0);
        let h = (rc.bottom - rc.top - STATUS_BAR_HEIGHT).max(0);
        (w, h)
    }

    unsafe fn update_title(&self) {
        if self.hwnd.is_null() {
            return;
        }
        let title = if self.file_name.is_empty() {
            "ferris-view".to_string()
        } else {
            format!("{} — ferris-view", self.file_name)
        };
        let wide = str_to_wide_null(&title);
        SetWindowTextW(self.hwnd, wide.as_ptr());
    }

    unsafe fn load_file(&mut self, path: &Path, rescan_folder: bool) {
        self.dispose_image();
        self.error_msg = None;

        if rescan_folder {
            let (files, idx) = collect_sibling_images(path);
            self.files = files;
            self.current_idx = idx;
        }

        let target = if !self.files.is_empty() && !rescan_folder {
            self.files[self.current_idx].clone()
        } else {
            path.to_path_buf()
        };

        self.file_name = target
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| target.to_string_lossy().to_string());
        self.file_size = fs::metadata(&target).map(|m| m.len()).unwrap_or(0);

        let wide = to_wide_null(target.as_os_str());
        let mut img: GpImage = null_mut();
        let status = GdipLoadImageFromFile(wide.as_ptr(), &mut img);
        if status != 0 || img.is_null() {
            self.view.img_w = 0;
            self.view.img_h = 0;
            self.error_msg = Some(format!("Unable to load image (GDI+ status {})", status));
        } else {
            let mut w: u32 = 0;
            let mut h: u32 = 0;
            GdipGetImageWidth(img, &mut w);
            GdipGetImageHeight(img, &mut h);
            self.image = img;
            self.view.img_w = w;
            self.view.img_h = h;
            let (cw, ch) = self.canvas_size();
            self.view.reset_fit(cw, ch);
        }

        self.update_title();
        self.dirty = true;
        if !self.hwnd.is_null() {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }

    unsafe fn step_image(&mut self, delta: isize) {
        if self.files.len() <= 1 {
            return;
        }
        self.current_idx = cycle_index(self.current_idx, self.files.len(), delta);
        let next = self.files[self.current_idx].clone();
        self.load_file(&next, false);
    }

    unsafe fn open_file_dialog(&mut self) {
        let mut buf = vec![0u16; 1024];
        let filter = str_to_wide_null(
            "Images (*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.tif;*.tiff)\0*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.tif;*.tiff\0All Files (*.*)\0*.*",
        );
        let title = str_to_wide_null("Open Image");

        let mut ofn: OpenFileNameW = std::mem::zeroed();
        ofn.l_struct_size = std::mem::size_of::<OpenFileNameW>() as u32;
        ofn.hwnd_owner = self.hwnd;
        ofn.lpstr_filter = filter.as_ptr();
        ofn.lpstr_file = buf.as_mut_ptr();
        ofn.n_max_file = buf.len() as u32;
        ofn.lpstr_title = title.as_ptr();
        ofn.flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY;

        if GetOpenFileNameW(&mut ofn) != 0 {
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let selected = String::from_utf16_lossy(&buf[..end]);
            let path = PathBuf::from(selected);
            self.load_file(&path, true);
        }
    }

    unsafe fn render(&mut self, w: i32, h: i32) {
        let dc = self.mem_dc;
        if dc.is_null() || w <= 0 || h <= 0 {
            return;
        }

        let canvas_h = (h - STATUS_BAR_HEIGHT).max(0);

        if !self.image.is_null() && canvas_h > 0 {
            let mut gfx: GpGraphics = null_mut();
            if GdipCreateFromHDC(dc, &mut gfx) == 0 && !gfx.is_null() {
                GdipGraphicsClear(gfx, CANVAS_ARGB);
                GdipSetInterpolationMode(gfx, INTERPOLATION_MODE_HIGH_QUALITY_BICUBIC);
                GdipSetSmoothingMode(gfx, SMOOTHING_MODE_HIGH_QUALITY);
                GdipSetPixelOffsetMode(gfx, PIXEL_OFFSET_MODE_HIGH_QUALITY);

                let (ix, iy, iw, ih) = self.view.image_rect(w, canvas_h);
                GdipDrawImageRectI(gfx, self.image, ix, iy, iw, ih);
                GdipDeleteGraphics(gfx);
            } else {
                let rc = Rect {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: canvas_h,
                };
                FillRect(dc, &rc, self.canvas_brush);
            }
        } else {
            let mut rc = Rect {
                left: 0,
                top: 0,
                right: w,
                bottom: canvas_h,
            };
            FillRect(dc, &rc, self.canvas_brush);
            let old_font = SelectObject(dc, self.font_hint);
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, TEXT_HINT_COLORREF);
            let msg = self
                .error_msg
                .as_deref()
                .unwrap_or("Open an image (Ctrl+O)");
            let wide = str_to_wide_null(msg);
            DrawTextW(
                dc,
                wide.as_ptr(),
                -1,
                &mut rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            SelectObject(dc, old_font);
        }

        // Bottom minimal Fluent 2 status bar
        let bar_top = canvas_h;
        let bar_rc = Rect {
            left: 0,
            top: bar_top,
            right: w,
            bottom: h,
        };
        FillRect(dc, &bar_rc, self.bar_brush);

        let old_pen = SelectObject(dc, self.bar_pen);
        MoveToEx(dc, 0, bar_top, null_mut());
        LineTo(dc, w, bar_top);
        SelectObject(dc, old_pen);

        SetBkMode(dc, TRANSPARENT);

        let pad_x = 14;
        let right_text = if !self.image.is_null() {
            format_status_right(
                self.view.img_w,
                self.view.img_h,
                self.file_size,
                self.view.zoom,
                self.current_idx,
                self.files.len(),
            )
        } else {
            "Ctrl+O Open  |  Esc Close".to_string()
        };

        let right_wide = str_to_wide_null(&right_text);
        let left_text = if self.file_name.is_empty() {
            "ferris-view"
        } else {
            &self.file_name
        };
        let left_wide = str_to_wide_null(left_text);

        // Right metadata text
        let meta_reserve = (right_text.len() as i32 * 8).clamp(160, w / 2 + 80);
        let mut right_rc = Rect {
            left: (w - meta_reserve - pad_x).max(pad_x),
            top: bar_top,
            right: w - pad_x,
            bottom: h,
        };
        let old_font = SelectObject(dc, self.font_meta);
        SetTextColor(dc, TEXT_MUTED_COLORREF);
        DrawTextW(
            dc,
            right_wide.as_ptr(),
            -1,
            &mut right_rc,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        // Left filename text
        let mut left_rc = Rect {
            left: pad_x,
            top: bar_top,
            right: (right_rc.left - 12).max(pad_x),
            bottom: h,
        };
        SelectObject(dc, self.font_name);
        SetTextColor(dc, TEXT_PRIMARY_COLORREF);
        DrawTextW(
            dc,
            left_wide.as_ptr(),
            -1,
            &mut left_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(dc, old_font);

        self.dirty = false;
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        unsafe {
            self.dispose_image();
            self.release_backbuffer();
            if !self.bar_brush.is_null() {
                DeleteObject(self.bar_brush);
            }
            if !self.bar_pen.is_null() {
                DeleteObject(self.bar_pen);
            }
            if !self.canvas_brush.is_null() {
                DeleteObject(self.canvas_brush);
            }
            if !self.font_name.is_null() {
                DeleteObject(self.font_name);
            }
            if !self.font_meta.is_null() {
                DeleteObject(self.font_meta);
            }
            if !self.font_hint.is_null() {
                DeleteObject(self.font_hint);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Window Procedure & DWM Setup
// ---------------------------------------------------------------------------

unsafe fn apply_dwm_dark_theme(hwnd: Hwnd) {
    let dark: i32 = 1;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &dark as *const i32 as *const c_void,
        std::mem::size_of::<i32>() as u32,
    );
    let corner: i32 = DWMWCP_ROUND;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const i32 as *const c_void,
        std::mem::size_of::<i32>() as u32,
    );
    let caption = CAPTION_COLORREF;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_CAPTION_COLOR,
        &caption as *const u32 as *const c_void,
        std::mem::size_of::<u32>() as u32,
    );
    let text = CAPTION_TEXT_COLORREF;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_TEXT_COLOR,
        &text as *const u32 as *const c_void,
        std::mem::size_of::<u32>() as u32,
    );
    let border = WINDOW_BORDER_COLORREF;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_BORDER_COLOR,
        &border as *const u32 as *const c_void,
        std::mem::size_of::<u32>() as u32,
    );
}

unsafe extern "system" fn wnd_proc(
    hwnd: Hwnd,
    msg: u32,
    wparam: Wparam,
    lparam: Lparam,
) -> Lresult {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;

    match msg {
        WM_ERASEBKGND => 1,

        WM_SIZE => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                let (cw, ch) = state.canvas_size();
                state.view.update_for_resize(cw, ch);
                state.dirty = true;
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }

        WM_PAINT => {
            let mut ps: PaintStruct = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !ptr.is_null() && !hdc.is_null() {
                let state = &mut *ptr;
                let mut rc = Rect::default();
                GetClientRect(hwnd, &mut rc);
                let w = (rc.right - rc.left).max(0);
                let h = (rc.bottom - rc.top).max(0);
                state.ensure_backbuffer(hdc, w, h);
                if state.dirty {
                    state.render(w, h);
                }
                if !state.mem_dc.is_null() {
                    BitBlt(hdc, 0, 0, w, h, state.mem_dc, 0, 0, SRCCOPY);
                }
            }
            EndPaint(hwnd, &ps);
            0
        }

        WM_MOUSEWHEEL => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                let wheel_delta = hiword_wparam(wparam) as f64;
                let steps = wheel_delta / 120.0;
                let mut pt = Point {
                    x: loword(lparam) as i32,
                    y: hiword(lparam) as i32,
                };
                ScreenToClient(hwnd, &mut pt);
                let (cw, ch) = state.canvas_size();
                state
                    .view
                    .zoom_at_cursor(steps, pt.x as f64, pt.y as f64, cw, ch);
                state.dirty = true;
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }

        WM_LBUTTONDOWN => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                let (cw, ch) = state.canvas_size();
                if !state.image.is_null() && state.view.can_pan(cw, ch) {
                    state.dragging = true;
                    state.drag_last_x = loword(lparam) as i32;
                    state.drag_last_y = hiword(lparam) as i32;
                    SetCapture(hwnd);
                    SetCursor(state.cursor_move);
                }
            }
            0
        }

        WM_MOUSEMOVE => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                if state.dragging {
                    let x = loword(lparam) as i32;
                    let y = hiword(lparam) as i32;
                    let dx = (x - state.drag_last_x) as f64;
                    let dy = (y - state.drag_last_y) as f64;
                    state.drag_last_x = x;
                    state.drag_last_y = y;

                    let (cw, ch) = state.canvas_size();
                    state.view.pan_x += dx;
                    state.view.pan_y += dy;
                    state.view.clamp_pan(cw, ch);
                    state.dirty = true;
                    InvalidateRect(hwnd, null(), 0);
                    SetCursor(state.cursor_move);
                } else {
                    let (cw, ch) = state.canvas_size();
                    if !state.image.is_null() && state.view.can_pan(cw, ch) {
                        SetCursor(state.cursor_move);
                    } else {
                        SetCursor(state.cursor_arrow);
                    }
                }
            }
            0
        }

        WM_LBUTTONUP => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                if state.dragging {
                    state.dragging = false;
                    ReleaseCapture();
                }
            }
            0
        }

        WM_KEYDOWN => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                let ctrl = (GetKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
                match wparam {
                    VK_ESCAPE => {
                        DestroyWindow(hwnd);
                    }
                    VK_LEFT => {
                        state.step_image(-1);
                    }
                    VK_RIGHT => {
                        state.step_image(1);
                    }
                    VK_0 | VK_NUMPAD0 => {
                        let (cw, ch) = state.canvas_size();
                        state.view.reset_fit(cw, ch);
                        state.dirty = true;
                        InvalidateRect(hwnd, null(), 0);
                    }
                    VK_1 | VK_NUMPAD1 => {
                        state.view.set_actual_size();
                        state.dirty = true;
                        InvalidateRect(hwnd, null(), 0);
                    }
                    VK_O if ctrl => {
                        state.open_file_dialog();
                    }
                    _ => {}
                }
            }
            0
        }

        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }

        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ---------------------------------------------------------------------------
// Entry Point
// ---------------------------------------------------------------------------

fn main() {
    let cli_arg = std::env::args_os().nth(1);

    unsafe {
        let mut gdip_token: usize = 0;
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: 0,
            suppress_background_thread: 1,
            suppress_external_codecs: 0,
        };
        let mut output = GdiplusStartupOutput {
            notification_hook: None,
            notification_unhook: None,
        };
        if GdiplusStartup(&mut gdip_token, &input, &mut output) != 0 {
            return;
        }
        let mut hook_token: usize = 0;
        if let Some(hook) = output.notification_hook {
            let _ = hook(&mut hook_token);
        }

        let h_instance = GetModuleHandleW(null());
        let class_name = str_to_wide_null("FerrisViewClass");
        let title = str_to_wide_null("ferris-view");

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

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1160,
            780,
            null_mut(),
            null_mut(),
            h_instance,
            null_mut(),
        );

        if hwnd.is_null() {
            if let Some(unhook) = output.notification_unhook {
                unhook(hook_token);
            }
            GdiplusShutdown(gdip_token);
            return;
        }

        apply_dwm_dark_theme(hwnd);

        let mut state = Box::new(AppState::new());
        state.hwnd = hwnd;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *state as *mut AppState) as isize);

        if let Some(arg) = cli_arg {
            let path = PathBuf::from(arg);
            state.load_file(&path, true);
        }

        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        drop(state);
        if let Some(unhook) = output.notification_unhook {
            unhook(hook_token);
        }
        GdiplusShutdown(gdip_token);
    }
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_supported_image() {
        assert!(is_supported_image(Path::new("photo.png")));
        assert!(is_supported_image(Path::new("photo.PNG")));
        assert!(is_supported_image(Path::new("a/b/c.jpeg")));
        assert!(is_supported_image(Path::new("scan.TIFF")));
        assert!(is_supported_image(Path::new("anim.gif")));
        assert!(is_supported_image(Path::new("icon.bmp")));
        assert!(is_supported_image(Path::new("shot.jpg")));
        assert!(is_supported_image(Path::new("doc.tif")));
        assert!(!is_supported_image(Path::new("notes.txt")));
        assert!(!is_supported_image(Path::new("archive.zip")));
        assert!(!is_supported_image(Path::new("noext")));
    }

    #[test]
    fn test_format_file_size() {
        assert_eq!(format_file_size(0), "0 B");
        assert_eq!(format_file_size(512), "512 B");
        assert_eq!(format_file_size(2048), "2.0 KB");
        assert_eq!(format_file_size(1_572_864), "1.50 MB");
        assert_eq!(format_file_size(2_147_483_648), "2.00 GB");
    }

    #[test]
    fn test_cycle_index() {
        assert_eq!(cycle_index(0, 5, -1), 4);
        assert_eq!(cycle_index(4, 5, 1), 0);
        assert_eq!(cycle_index(2, 5, 1), 3);
        assert_eq!(cycle_index(0, 0, 1), 0);
    }

    #[test]
    fn test_fit_zoom_and_clamping() {
        // Large image scales down to fit viewport
        let z = ViewState::compute_fit_zoom(1000, 500, 2000, 2000);
        assert!((z - 0.25).abs() < 1e-6);

        // Small image stays at 100% in fit mode
        let z_small = ViewState::compute_fit_zoom(1000, 500, 200, 200);
        assert!((z_small - 1.0).abs() < 1e-6);

        // Very huge image clamps to MIN_ZOOM (10%)
        let z_tiny = ViewState::compute_fit_zoom(100, 100, 10000, 10000);
        assert!((z_tiny - MIN_ZOOM).abs() < 1e-6);
    }

    #[test]
    fn test_zoom_at_cursor_bounds() {
        let mut vs = ViewState::new();
        vs.img_w = 1000;
        vs.img_h = 800;
        vs.reset_fit(1000, 800);
        assert!(vs.fit_mode);

        vs.zoom_at_cursor(50.0, 500.0, 400.0, 1000, 800);
        assert!(!vs.fit_mode);
        assert!((vs.zoom - MAX_ZOOM).abs() < 1e-6);

        vs.zoom_at_cursor(-100.0, 500.0, 400.0, 1000, 800);
        assert!((vs.zoom - MIN_ZOOM).abs() < 1e-6);
    }

    #[test]
    fn test_format_status_right() {
        let s = format_status_right(1920, 1080, 2_097_152, 0.75, 2, 14);
        assert!(s.contains("1920\u{00D7}1080"));
        assert!(s.contains("2.00 MB"));
        assert!(s.contains("75%"));
        assert!(s.contains("3 / 14"));
    }

    #[test]
    fn test_image_rect_centered() {
        let mut vs = ViewState::new();
        vs.img_w = 400;
        vs.img_h = 200;
        vs.zoom = 1.0;
        assert_eq!(vs.image_rect(1000, 600), (300, 200, 400, 200));
    }

    #[test]
    fn test_collect_sibling_images() {
        let dir = std::env::temp_dir().join(format!("ferris_view_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let a = dir.join("b.png");
        let b = dir.join("a.jpg");
        let c = dir.join("notes.txt");
        fs::write(&a, b"1").unwrap();
        fs::write(&b, b"2").unwrap();
        fs::write(&c, b"3").unwrap();

        let (list, idx) = collect_sibling_images(&a);
        assert_eq!(list.len(), 2);
        assert_eq!(idx, 1); // a.jpg is index 0, b.png is index 1

        let _ = fs::remove_dir_all(&dir);
    }
}
