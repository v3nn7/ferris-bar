//! Hardware-accelerated Direct2D (`d2d1.dll`) renderer for `ferris-desktop`.
//!
//! Dynamically loads `d2d1.dll` at runtime via `LoadLibraryW` + `GetProcAddress`
//! so the process degrades gracefully without crashing if Direct2D is absent.
//! Zero external crates: uses only `std` and minimal `repr(C)` COM vtable FFI.

#![allow(dead_code)]

use std::ffi::c_void;
use std::ptr::{null, null_mut};

// ---------------------------------------------------------------------------
// Win32 / COM Primitive Types
// ---------------------------------------------------------------------------

pub type HRESULT = i32;
pub type HWND = *mut c_void;
type HMODULE = *mut c_void;
type FARPROC = *mut c_void;
type ComPtr = *mut c_void;

pub const S_OK: HRESULT = 0;
/// `D2DERR_RECREATE_TARGET` (`0x8899000C`): render target must be recreated.
pub const D2DERR_RECREATE_TARGET: HRESULT = 0x8899_000C_u32 as i32;

const D2D1_FACTORY_TYPE_SINGLE_THREADED: u32 = 0;
const D2D1_RENDER_TARGET_TYPE_DEFAULT: u32 = 0;
const D2D1_RENDER_TARGET_USAGE_NONE: u32 = 0;
const D2D1_FEATURE_LEVEL_DEFAULT: u32 = 0;
const D2D1_PRESENT_OPTIONS_NONE: u32 = 0;

const DXGI_FORMAT_B8G8R8A8_UNORM: u32 = 87;
const D2D1_ALPHA_MODE_IGNORE: u32 = 3;
const D2D1_BITMAP_INTERPOLATION_MODE_LINEAR: u32 = 1;

// ---------------------------------------------------------------------------
// Win32 Structures & GUIDs
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// `IID_ID2D1Factory` = `{06152247-6f50-465a-9245-118bfd3b6007}`
pub const IID_ID2D1_FACTORY: GUID = GUID {
    data1: 0x0615_2247,
    data2: 0x6f50,
    data3: 0x465a,
    data4: [0x92, 0x45, 0x11, 0x8b, 0xfd, 0x3b, 0x60, 0x07],
};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct D2D1PixelFormat {
    format: u32,
    alpha_mode: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct D2D1RenderTargetProperties {
    rt_type: u32,
    pixel_format: D2D1PixelFormat,
    dpi_x: f32,
    dpi_y: f32,
    usage: u32,
    min_level: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct D2D1SizeU {
    width: u32,
    height: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct D2D1HwndRenderTargetProperties {
    hwnd: HWND,
    pixel_size: D2D1SizeU,
    present_options: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct D2D1BitmapProperties {
    pixel_format: D2D1PixelFormat,
    dpi_x: f32,
    dpi_y: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D2D1ColorF {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D2D1RectF {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D2D1RoundedRect {
    pub rect: D2D1RectF,
    pub radius_x: f32,
    pub radius_y: f32,
}

// ---------------------------------------------------------------------------
// Kernel32 Dynamic Loader FFI
// ---------------------------------------------------------------------------

#[cfg(windows)]
extern "system" {
    fn LoadLibraryW(lp_lib_file_name: *const u16) -> HMODULE;
    fn GetProcAddress(h_module: HMODULE, lp_proc_name: *const u8) -> FARPROC;
    fn FreeLibrary(h_lib_module: HMODULE) -> i32;
}

type D2D1CreateFactoryFn = unsafe extern "system" fn(
    factory_type: u32,
    riid: *const GUID,
    p_factory_options: *const c_void,
    pp_i_factory: *mut ComPtr,
) -> HRESULT;

// ---------------------------------------------------------------------------
// COM VTable Helpers (d2d1.h exact slot indices)
// ---------------------------------------------------------------------------

const VTBL_RELEASE: usize = 2;

const VTBL_FACTORY_CREATE_HWND_RT: usize = 14;

const VTBL_RT_CREATE_BITMAP: usize = 4;
const VTBL_RT_CREATE_SOLID_COLOR_BRUSH: usize = 8;
const VTBL_RT_DRAW_ROUNDED_RECT: usize = 18;
const VTBL_RT_FILL_ROUNDED_RECT: usize = 19;
const VTBL_RT_DRAW_BITMAP: usize = 26;
const VTBL_RT_CLEAR: usize = 47;
const VTBL_RT_BEGIN_DRAW: usize = 48;
const VTBL_RT_END_DRAW: usize = 49;
const VTBL_HWND_RT_RESIZE: usize = 58;

const VTBL_SOLID_BRUSH_SET_COLOR: usize = 8;

#[inline]
unsafe fn vtbl_slot(obj: ComPtr, index: usize) -> *const c_void {
    let vtbl = *(obj as *const *const *const c_void);
    *vtbl.add(index)
}

#[inline]
unsafe fn com_release(obj: ComPtr) {
    if !obj.is_null() {
        let f: unsafe extern "system" fn(ComPtr) -> u32 =
            std::mem::transmute(vtbl_slot(obj, VTBL_RELEASE));
        let _ = f(obj);
    }
}

#[inline]
unsafe fn factory_create_hwnd_rt(
    factory: ComPtr,
    rt_props: &D2D1RenderTargetProperties,
    hwnd_props: &D2D1HwndRenderTargetProperties,
) -> Result<ComPtr, HRESULT> {
    let f: unsafe extern "system" fn(
        ComPtr,
        *const D2D1RenderTargetProperties,
        *const D2D1HwndRenderTargetProperties,
        *mut ComPtr,
    ) -> HRESULT = std::mem::transmute(vtbl_slot(factory, VTBL_FACTORY_CREATE_HWND_RT));
    let mut rt: ComPtr = null_mut();
    let hr = f(factory, rt_props, hwnd_props, &mut rt);
    if hr >= 0 && !rt.is_null() {
        Ok(rt)
    } else {
        Err(hr)
    }
}

#[inline]
unsafe fn rt_create_solid_color_brush(rt: ComPtr, color: &D2D1ColorF) -> Result<ComPtr, HRESULT> {
    let f: unsafe extern "system" fn(
        ComPtr,
        *const D2D1ColorF,
        *const c_void,
        *mut ComPtr,
    ) -> HRESULT = std::mem::transmute(vtbl_slot(rt, VTBL_RT_CREATE_SOLID_COLOR_BRUSH));
    let mut brush: ComPtr = null_mut();
    let hr = f(rt, color, null(), &mut brush);
    if hr >= 0 && !brush.is_null() {
        Ok(brush)
    } else {
        Err(hr)
    }
}

#[inline]
unsafe fn rt_create_bitmap(
    rt: ComPtr,
    size: D2D1SizeU,
    src_data: *const u8,
    pitch: u32,
    props: &D2D1BitmapProperties,
) -> Result<ComPtr, HRESULT> {
    let f: unsafe extern "system" fn(
        ComPtr,
        D2D1SizeU,
        *const c_void,
        u32,
        *const D2D1BitmapProperties,
        *mut ComPtr,
    ) -> HRESULT = std::mem::transmute(vtbl_slot(rt, VTBL_RT_CREATE_BITMAP));
    let mut bmp: ComPtr = null_mut();
    let hr = f(rt, size, src_data as *const c_void, pitch, props, &mut bmp);
    if hr >= 0 && !bmp.is_null() {
        Ok(bmp)
    } else {
        Err(hr)
    }
}

#[inline]
unsafe fn solid_brush_set_color(brush: ComPtr, color: &D2D1ColorF) {
    let f: unsafe extern "system" fn(ComPtr, *const D2D1ColorF) =
        std::mem::transmute(vtbl_slot(brush, VTBL_SOLID_BRUSH_SET_COLOR));
    f(brush, color);
}

#[inline]
unsafe fn rt_begin_draw(rt: ComPtr) {
    let f: unsafe extern "system" fn(ComPtr) =
        std::mem::transmute(vtbl_slot(rt, VTBL_RT_BEGIN_DRAW));
    f(rt);
}

#[inline]
unsafe fn rt_end_draw(rt: ComPtr) -> HRESULT {
    let f: unsafe extern "system" fn(ComPtr, *mut u64, *mut u64) -> HRESULT =
        std::mem::transmute(vtbl_slot(rt, VTBL_RT_END_DRAW));
    f(rt, null_mut(), null_mut())
}

#[inline]
unsafe fn rt_clear(rt: ComPtr, color: &D2D1ColorF) {
    let f: unsafe extern "system" fn(ComPtr, *const D2D1ColorF) =
        std::mem::transmute(vtbl_slot(rt, VTBL_RT_CLEAR));
    f(rt, color);
}

#[inline]
unsafe fn rt_draw_bitmap(rt: ComPtr, bitmap: ComPtr, dst_rect: &D2D1RectF) {
    let f: unsafe extern "system" fn(
        ComPtr,
        ComPtr,
        *const D2D1RectF,
        f32,
        u32,
        *const D2D1RectF,
    ) = std::mem::transmute(vtbl_slot(rt, VTBL_RT_DRAW_BITMAP));
    f(
        rt,
        bitmap,
        dst_rect,
        1.0,
        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
        null(),
    );
}

#[inline]
unsafe fn rt_fill_rounded_rect(rt: ComPtr, rect: &D2D1RoundedRect, brush: ComPtr) {
    let f: unsafe extern "system" fn(ComPtr, *const D2D1RoundedRect, ComPtr) =
        std::mem::transmute(vtbl_slot(rt, VTBL_RT_FILL_ROUNDED_RECT));
    f(rt, rect, brush);
}

#[inline]
unsafe fn rt_draw_rounded_rect(
    rt: ComPtr,
    rect: &D2D1RoundedRect,
    brush: ComPtr,
    stroke_width: f32,
) {
    let f: unsafe extern "system" fn(ComPtr, *const D2D1RoundedRect, ComPtr, f32, ComPtr) =
        std::mem::transmute(vtbl_slot(rt, VTBL_RT_DRAW_ROUNDED_RECT));
    f(rt, rect, brush, stroke_width, null_mut());
}

#[inline]
unsafe fn hwnd_rt_resize(rt: ComPtr, size: &D2D1SizeU) -> HRESULT {
    let f: unsafe extern "system" fn(ComPtr, *const D2D1SizeU) -> HRESULT =
        std::mem::transmute(vtbl_slot(rt, VTBL_HWND_RT_RESIZE));
    f(rt, size)
}

// ---------------------------------------------------------------------------
// Conversion Helpers
// ---------------------------------------------------------------------------

/// Converts a packed `0xAARRGGBB` color into a normalized `D2D1ColorF`.
pub fn color_from_argb(argb: u32) -> D2D1ColorF {
    D2D1ColorF {
        r: ((argb >> 16) & 0xFF) as f32 / 255.0,
        g: ((argb >> 8) & 0xFF) as f32 / 255.0,
        b: (argb & 0xFF) as f32 / 255.0,
        a: ((argb >> 24) & 0xFF) as f32 / 255.0,
    }
}

/// Builds a `D2D1RectF` from origin `(x, y)` and non-negative size `(w, h)`.
pub fn rect_from_xywh(x: f32, y: f32, w: f32, h: f32) -> D2D1RectF {
    D2D1RectF {
        left: x,
        top: y,
        right: x + w.max(0.0),
        bottom: y + h.max(0.0),
    }
}

/// Builds a `D2D1RoundedRect` with radius clamped to half the shorter edge.
pub fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> D2D1RoundedRect {
    let rw = w.max(0.0);
    let rh = h.max(0.0);
    let rr = r.max(0.0).min(rw * 0.5).min(rh * 0.5);
    D2D1RoundedRect {
        rect: rect_from_xywh(x, y, rw, rh),
        radius_x: rr,
        radius_y: rr,
    }
}

/// Returns `true` when an `HRESULT` indicates `D2DERR_RECREATE_TARGET`.
pub fn is_recreate_target(hr: HRESULT) -> bool {
    hr == D2DERR_RECREATE_TARGET
}

// ---------------------------------------------------------------------------
// Dynamic `d2d1.dll` Loader
// ---------------------------------------------------------------------------

#[cfg(windows)]
fn load_d2d1_factory() -> Option<(HMODULE, ComPtr)> {
    const DLL_UTF16: &[u16] = &[
        b'd' as u16,
        b'2' as u16,
        b'd' as u16,
        b'1' as u16,
        b'.' as u16,
        b'd' as u16,
        b'l' as u16,
        b'l' as u16,
        0,
    ];
    const PROC_NAME: &[u8] = b"D2D1CreateFactory\0";

    unsafe {
        let module = LoadLibraryW(DLL_UTF16.as_ptr());
        if module.is_null() {
            return None;
        }
        let proc = GetProcAddress(module, PROC_NAME.as_ptr());
        if proc.is_null() {
            FreeLibrary(module);
            return None;
        }
        let create_factory: D2D1CreateFactoryFn = std::mem::transmute(proc);
        let mut factory: ComPtr = null_mut();
        let hr = create_factory(
            D2D1_FACTORY_TYPE_SINGLE_THREADED,
            &IID_ID2D1_FACTORY,
            null(),
            &mut factory,
        );
        if hr < 0 || factory.is_null() {
            FreeLibrary(module);
            return None;
        }
        Some((module, factory))
    }
}

/// Availability probe: attempts to load `d2d1.dll`, call `D2D1CreateFactory`,
/// and immediately release the factory and library handle.
#[cfg(windows)]
pub fn probe_d2d1_available() -> bool {
    if let Some((module, factory)) = load_d2d1_factory() {
        unsafe {
            com_release(factory);
            FreeLibrary(module);
        }
        true
    } else {
        false
    }
}

#[cfg(not(windows))]
pub fn probe_d2d1_available() -> bool {
    false
}

// ---------------------------------------------------------------------------
// Safe Wrapper: `D2dRenderer`
// ---------------------------------------------------------------------------

/// Hardware-preferred Direct2D `ID2D1HwndRenderTarget` wrapper.
pub struct D2dRenderer {
    d2d1_module: HMODULE,
    factory: ComPtr,
    rt: ComPtr,
    brush: ComPtr,
    wallpaper_bitmap: ComPtr,
    drawing: bool,
    width: u32,
    height: u32,
}

impl D2dRenderer {
    /// Creates a hardware-accelerated (`D2D1_RENDER_TARGET_TYPE_DEFAULT`)
    /// `ID2D1HwndRenderTarget` bound to `hwnd` with initial pixel size `(w, h)`.
    ///
    /// Returns `None` if `hwnd` is null, `d2d1.dll` cannot be loaded, or
    /// factory/render-target/brush creation fails.
    #[cfg(windows)]
    pub fn new(hwnd: HWND, w: u32, h: u32) -> Option<Self> {
        if hwnd.is_null() {
            return None;
        }
        let width = w.max(1);
        let height = h.max(1);

        let (d2d1_module, factory) = load_d2d1_factory()?;

        let rt_props = D2D1RenderTargetProperties {
            rt_type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixel_format: D2D1PixelFormat {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alpha_mode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpi_x: 96.0,
            dpi_y: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            min_level: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let hwnd_props = D2D1HwndRenderTargetProperties {
            hwnd,
            pixel_size: D2D1SizeU { width, height },
            present_options: D2D1_PRESENT_OPTIONS_NONE,
        };

        unsafe {
            let rt = match factory_create_hwnd_rt(factory, &rt_props, &hwnd_props) {
                Ok(rt) => rt,
                Err(_) => {
                    com_release(factory);
                    FreeLibrary(d2d1_module);
                    return None;
                }
            };
            let initial_color = color_from_argb(0xFFFF_FFFF);
            let brush = match rt_create_solid_color_brush(rt, &initial_color) {
                Ok(b) => b,
                Err(_) => {
                    com_release(rt);
                    com_release(factory);
                    FreeLibrary(d2d1_module);
                    return None;
                }
            };
            Some(Self {
                d2d1_module,
                factory,
                rt,
                brush,
                wallpaper_bitmap: null_mut(),
                drawing: false,
                width,
                height,
            })
        }
    }

    #[cfg(not(windows))]
    pub fn new(_hwnd: HWND, _w: u32, _h: u32) -> Option<Self> {
        None
    }

    /// Current render target pixel dimensions `(width, height)`.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Resizes the underlying `ID2D1HwndRenderTarget` swap chain.
    /// Returns `true` on success, `false` if the target failed or needs recreate.
    pub fn resize(&mut self, w: u32, h: u32) -> bool {
        let width = w.max(1);
        let height = h.max(1);
        let size = D2D1SizeU { width, height };
        let hr = unsafe { hwnd_rt_resize(self.rt, &size) };
        if hr >= 0 {
            self.width = width;
            self.height = height;
            true
        } else {
            false
        }
    }

    /// Uploads a BGRA32 wallpaper buffer (`w * h * 4` bytes) to a GPU bitmap.
    /// Replaces any previously uploaded wallpaper bitmap.
    pub fn upload_wallpaper_bgra(&mut self, w: u32, h: u32, bgra_bytes: &[u8]) -> bool {
        if w == 0 || h == 0 {
            return false;
        }
        let pitch = match w.checked_mul(4) {
            Some(p) => p,
            None => return false,
        };
        let required = match (pitch as usize).checked_mul(h as usize) {
            Some(n) => n,
            None => return false,
        };
        if bgra_bytes.len() < required {
            return false;
        }

        let props = D2D1BitmapProperties {
            pixel_format: D2D1PixelFormat {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alpha_mode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpi_x: 96.0,
            dpi_y: 96.0,
        };
        let size = D2D1SizeU {
            width: w,
            height: h,
        };
        unsafe {
            match rt_create_bitmap(self.rt, size, bgra_bytes.as_ptr(), pitch, &props) {
                Ok(new_bmp) => {
                    if !self.wallpaper_bitmap.is_null() {
                        com_release(self.wallpaper_bitmap);
                    }
                    self.wallpaper_bitmap = new_bmp;
                    true
                }
                Err(_) => false,
            }
        }
    }

    /// Clears the target to the given `0xAARRGGBB` color (must be inside `begin_draw`).
    pub fn clear(&mut self, argb: u32) {
        if !self.drawing {
            return;
        }
        let color = color_from_argb(argb);
        unsafe { rt_clear(self.rt, &color) };
    }

    /// Begins a Direct2D drawing batch.
    pub fn begin_draw(&mut self) {
        if self.drawing {
            return;
        }
        unsafe { rt_begin_draw(self.rt) };
        self.drawing = true;
    }

    /// Draws the uploaded wallpaper bitmap stretched to `(dst_w, dst_h)`.
    pub fn draw_wallpaper(&mut self, dst_w: f32, dst_h: f32) {
        if !self.drawing || self.wallpaper_bitmap.is_null() {
            return;
        }
        let dst = rect_from_xywh(0.0, 0.0, dst_w, dst_h);
        unsafe { rt_draw_bitmap(self.rt, self.wallpaper_bitmap, &dst) };
    }

    /// Fills a rounded rectangle with `0xAARRGGBB` color.
    pub fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, argb: u32) {
        if !self.drawing {
            return;
        }
        let color = color_from_argb(argb);
        let rr = rounded_rect(x, y, w, h, r);
        unsafe {
            solid_brush_set_color(self.brush, &color);
            rt_fill_rounded_rect(self.rt, &rr, self.brush);
        }
    }

    /// Strokes a rounded rectangle outline with `width` and `0xAARRGGBB` color.
    pub fn stroke_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        width: f32,
        argb: u32,
    ) {
        if !self.drawing || width <= 0.0 {
            return;
        }
        let color = color_from_argb(argb);
        let rr = rounded_rect(x, y, w, h, r);
        unsafe {
            solid_brush_set_color(self.brush, &color);
            rt_draw_rounded_rect(self.rt, &rr, self.brush, width);
        }
    }

    /// Ends the current drawing batch and presents the frame.
    ///
    /// Returns `true` on `S_OK`, or `false` when `D2DERR_RECREATE_TARGET`
    /// (or any other failure) occurs so the caller can recreate the renderer.
    pub fn end_draw(&mut self) -> bool {
        if !self.drawing {
            return true;
        }
        self.drawing = false;
        let hr = unsafe { rt_end_draw(self.rt) };
        if is_recreate_target(hr) {
            return false;
        }
        hr == S_OK
    }
}

impl Drop for D2dRenderer {
    fn drop(&mut self) {
        if self.drawing {
            let _ = unsafe { rt_end_draw(self.rt) };
            self.drawing = false;
        }
        unsafe {
            com_release(self.wallpaper_bitmap);
            self.wallpaper_bitmap = null_mut();
            com_release(self.brush);
            self.brush = null_mut();
            com_release(self.rt);
            self.rt = null_mut();
            com_release(self.factory);
            self.factory = null_mut();
            #[cfg(windows)]
            if !self.d2d1_module.is_null() {
                FreeLibrary(self.d2d1_module);
                self.d2d1_module = null_mut();
            }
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
    fn guid_bytes_match_id2d1_factory() {
        let mut bytes = [0u8; 16];
        bytes[0..4].copy_from_slice(&IID_ID2D1_FACTORY.data1.to_le_bytes());
        bytes[4..6].copy_from_slice(&IID_ID2D1_FACTORY.data2.to_le_bytes());
        bytes[6..8].copy_from_slice(&IID_ID2D1_FACTORY.data3.to_le_bytes());
        bytes[8..16].copy_from_slice(&IID_ID2D1_FACTORY.data4);
        assert_eq!(
            bytes,
            [
                0x47, 0x22, 0x15, 0x06, 0x50, 0x6f, 0x5a, 0x46, 0x92, 0x45, 0x11, 0x8b, 0xfd, 0x3b,
                0x60, 0x07
            ]
        );
    }

    #[test]
    fn color_from_argb_normalizes_channels() {
        let c = color_from_argb(0x80_E0_5A_2B);
        assert!((c.a - (0x80 as f32 / 255.0)).abs() < 1e-6);
        assert!((c.r - (0xE0 as f32 / 255.0)).abs() < 1e-6);
        assert!((c.g - (0x5A as f32 / 255.0)).abs() < 1e-6);
        assert!((c.b - (0x2B as f32 / 255.0)).abs() < 1e-6);

        let black = color_from_argb(0x0000_0000);
        assert_eq!(black, D2D1ColorF { r: 0.0, g: 0.0, b: 0.0, a: 0.0 });
        let white = color_from_argb(0xFFFF_FFFF);
        assert_eq!(white, D2D1ColorF { r: 1.0, g: 1.0, b: 1.0, a: 1.0 });
    }

    #[test]
    fn rect_and_rounded_rect_clamp_correctly() {
        let r = rect_from_xywh(10.0, 20.0, -5.0, 30.0);
        assert_eq!(
            r,
            D2D1RectF {
                left: 10.0,
                top: 20.0,
                right: 10.0,
                bottom: 50.0,
            }
        );

        let rr = rounded_rect(4.0, 6.0, 40.0, 20.0, 50.0);
        assert_eq!(rr.rect.left, 4.0);
        assert_eq!(rr.rect.right, 44.0);
        assert_eq!(rr.rect.top, 6.0);
        assert_eq!(rr.rect.bottom, 26.0);
        assert_eq!(rr.radius_x, 10.0);
        assert_eq!(rr.radius_y, 10.0);
    }

    #[test]
    fn recreate_target_hresult_matches_sdk() {
        assert_eq!(D2DERR_RECREATE_TARGET as u32, 0x8899_000C);
        assert!(is_recreate_target(D2DERR_RECREATE_TARGET));
        assert!(!is_recreate_target(S_OK));
    }

    #[test]
    fn null_hwnd_returns_none() {
        assert!(D2dRenderer::new(null_mut(), 800, 600).is_none());
    }

    #[test]
    fn d2d1_create_factory_smoke_check() {
        let available = probe_d2d1_available();
        println!("d2d1_available={available}");
        if cfg!(windows) {
            assert!(available, "expected d2d1.dll D2D1CreateFactory to succeed on Windows");
        }
    }
}
