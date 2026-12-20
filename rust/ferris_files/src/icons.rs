use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;

const SHGFI_SMALLICON: u32 = 0x0000_0001;
const SHGFI_USEFILEATTRIBUTES: u32 = 0x0000_0010;
const SHGFI_ICON: u32 = 0x0000_0100;

const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x0000_0010;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x0000_0080;

const DI_NORMAL: u32 = 0x0003;
const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;
const MAX_PATH: usize = 260;

#[repr(C)]
struct ShFileInfoW {
    h_icon: isize,
    i_icon: i32,
    dw_attributes: u32,
    sz_display_name: [u16; MAX_PATH],
    sz_type_name: [u16; 80],
}

#[repr(C)]
struct BitmapInfoHeader {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    bmi_header: BitmapInfoHeader,
    bmi_colors: [u32; 1],
}

#[repr(C)]
struct IconInfo {
    f_icon: i32,
    x_hotspot: u32,
    y_hotspot: u32,
    hbm_mask: isize,
    hbm_color: isize,
}

#[link(name = "shell32")]
extern "system" {
    fn SHGetFileInfoW(
        psz_path: *const u16,
        dw_file_attributes: u32,
        psfi: *mut ShFileInfoW,
        cb_file_info: u32,
        u_flags: u32,
    ) -> usize;
}

#[link(name = "user32")]
extern "system" {
    fn DrawIconEx(
        hdc: isize,
        x_left: i32,
        y_top: i32,
        h_icon: isize,
        cx_width: i32,
        cy_width: i32,
        istep_if_ani_cur: u32,
        hbr_flicker_free_draw: isize,
        di_flags: u32,
    ) -> i32;
    fn DestroyIcon(h_icon: isize) -> i32;
    fn CreateIconIndirect(piconinfo: *const IconInfo) -> isize;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateDIBSection(
        hdc: isize,
        pbmi: *const BitmapInfo,
        usage: u32,
        ppv_bits: *mut *mut c_void,
        h_section: isize,
        offset: u32,
    ) -> isize;
    fn CreateBitmap(
        n_width: i32,
        n_height: i32,
        n_planes: u32,
        n_bit_count: u32,
        lp_bits: *const c_void,
    ) -> isize;
    fn DeleteObject(ho: isize) -> i32;
}

/// Caches native Windows Shell `HICON` handles keyed by directory sentinel,
/// lowercase file extension, or full path (for per-file icon types such as
/// `.exe`, `.ico`, `.lnk`, `.scr`, and `.cpl`).
pub struct IconCache {
    icons: HashMap<String, Option<isize>>,
}

impl Default for IconCache {
    fn default() -> Self {
        Self::new()
    }
}

impl IconCache {
    pub fn new() -> Self {
        Self {
            icons: HashMap::new(),
        }
    }

    pub fn get_icon(&mut self, full_path: &str, is_dir: bool) -> Option<isize> {
        let (key, use_real_path) = cache_key(full_path, is_dir);
        if let Some(&cached) = self.icons.get(&key) {
            return cached;
        }

        let fetched = if is_dir {
            fetch_shell_icon("folder", FILE_ATTRIBUTE_DIRECTORY, true)
        } else if use_real_path {
            fetch_shell_icon(full_path, 0, false)
        } else if key == "::file" {
            fetch_shell_icon("file", FILE_ATTRIBUTE_NORMAL, true)
        } else {
            let synthetic = format!("file{}", key);
            fetch_shell_icon(&synthetic, FILE_ATTRIBUTE_NORMAL, true)
        };

        self.icons.insert(key, fetched);
        fetched
    }
}

impl Drop for IconCache {
    fn drop(&mut self) {
        for icon in self.icons.values().copied().flatten() {
            if icon != 0 {
                unsafe {
                    DestroyIcon(icon);
                }
            }
        }
        self.icons.clear();
    }
}

pub fn draw_icon(hdc: isize, hicon: isize, x: i32, y: i32, size: i32) {
    if hdc == 0 || hicon == 0 || size <= 0 {
        return;
    }
    unsafe {
        DrawIconEx(hdc, x, y, hicon, size, size, 0, 0, DI_NORMAL);
    }
}

/// Builds a crisp 32bpp premultiplied BGRA folder icon with a Ferris-orange accent
/// suitable for `WM_SETICON` on the window title bar and taskbar.
pub fn create_app_icon(size: i32) -> Option<isize> {
    if size <= 0 {
        return None;
    }

    let bmi = BitmapInfo {
        bmi_header: BitmapInfoHeader {
            bi_size: size_of::<BitmapInfoHeader>() as u32,
            bi_width: size,
            bi_height: -size, // top-down DIB
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: BI_RGB,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        },
        bmi_colors: [0],
    };

    let mut bits: *mut c_void = ptr::null_mut();
    let hbm_color = unsafe { CreateDIBSection(0, &bmi, DIB_RGB_COLORS, &mut bits, 0, 0) };
    if hbm_color == 0 || bits.is_null() {
        if hbm_color != 0 {
            unsafe {
                DeleteObject(hbm_color);
            }
        }
        return None;
    }

    let pixel_count = (size as usize).checked_mul(size as usize)?;
    let pixels = unsafe { std::slice::from_raw_parts_mut(bits as *mut u32, pixel_count) };
    render_app_icon_pixels(pixels, size as usize);

    let stride = ((size as usize + 15) / 16) * 2;
    let mask = vec![0u8; stride * size as usize];
    let hbm_mask = unsafe { CreateBitmap(size, size, 1, 1, mask.as_ptr() as *const c_void) };
    if hbm_mask == 0 {
        unsafe {
            DeleteObject(hbm_color);
        }
        return None;
    }

    let info = IconInfo {
        f_icon: 1,
        x_hotspot: 0,
        y_hotspot: 0,
        hbm_mask,
        hbm_color,
    };
    let hicon = unsafe { CreateIconIndirect(&info) };

    unsafe {
        DeleteObject(hbm_mask);
        DeleteObject(hbm_color);
    }

    if hicon == 0 {
        None
    } else {
        Some(hicon)
    }
}

fn cache_key(full_path: &str, is_dir: bool) -> (String, bool) {
    if is_dir {
        return ("::dir".to_string(), false);
    }
    if let Some(ext) = extract_extension(full_path) {
        if is_per_file_icon_ext(&ext) {
            (full_path.to_ascii_lowercase(), true)
        } else {
            (format!(".{}", ext), false)
        }
    } else {
        ("::file".to_string(), false)
    }
}

fn extract_extension(path: &str) -> Option<String> {
    let filename = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let (stem, ext) = filename.rsplit_once('.')?;
    if stem.is_empty() || ext.is_empty() {
        None
    } else {
        Some(ext.to_ascii_lowercase())
    }
}

fn is_per_file_icon_ext(ext: &str) -> bool {
    matches!(ext, "exe" | "ico" | "lnk" | "scr" | "cpl")
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn fetch_shell_icon(path: &str, file_attrs: u32, use_file_attributes: bool) -> Option<isize> {
    let wide = to_wide_null(path);
    let mut info = ShFileInfoW {
        h_icon: 0,
        i_icon: 0,
        dw_attributes: 0,
        sz_display_name: [0; MAX_PATH],
        sz_type_name: [0; 80],
    };
    let mut flags = SHGFI_ICON | SHGFI_SMALLICON;
    if use_file_attributes {
        flags |= SHGFI_USEFILEATTRIBUTES;
    }

    let ok = unsafe {
        SHGetFileInfoW(
            wide.as_ptr(),
            file_attrs,
            &mut info,
            size_of::<ShFileInfoW>() as u32,
            flags,
        )
    };
    if ok == 0 || info.h_icon == 0 {
        None
    } else {
        Some(info.h_icon)
    }
}

fn rounded_rect_sdf(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> f32 {
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let hw = (x1 - x0) * 0.5 - r;
    let hh = (y1 - y0) * 0.5 - r;
    let dx = (px - cx).abs() - hw;
    let dy = (py - cy).abs() - hh;
    let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
    let inside = dx.max(dy).min(0.0);
    outside + inside - r
}

fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

fn blend_over(dst: [f32; 4], src: [f32; 3], src_a: f32) -> [f32; 4] {
    let sa = clamp01(src_a);
    let inv = 1.0 - sa;
    [
        src[0] * sa + dst[0] * inv,
        src[1] * sa + dst[1] * inv,
        src[2] * sa + dst[2] * inv,
        sa + dst[3] * inv,
    ]
}

fn pack_bgra(premul_rgba: [f32; 4]) -> u32 {
    let r = (clamp01(premul_rgba[0]) * 255.0 + 0.5) as u32;
    let g = (clamp01(premul_rgba[1]) * 255.0 + 0.5) as u32;
    let b = (clamp01(premul_rgba[2]) * 255.0 + 0.5) as u32;
    let a = (clamp01(premul_rgba[3]) * 255.0 + 0.5) as u32;
    (a << 24) | (r << 16) | (g << 8) | b
}

fn render_app_icon_pixels(pixels: &mut [u32], size: usize) {
    let inv_s = 1.0 / size as f32;
    let aa = inv_s * 0.85;

    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) * inv_s;
            let v = (y as f32 + 0.5) * inv_s;
            let mut color = [0.0f32; 4];

            // Back folder plate with top-left tab in warm Ferris rust-orange.
            let back_body = rounded_rect_sdf(u, v, 0.08, 0.22, 0.92, 0.84, 0.09);
            let back_tab = rounded_rect_sdf(u, v, 0.08, 0.14, 0.44, 0.34, 0.07);
            let back_d = back_body.min(back_tab);
            let back_a = clamp01(0.5 - back_d / aa);
            if back_a > 0.0 {
                let t = clamp01((v - 0.14) / 0.70);
                let rgb = [
                    0.90 - 0.14 * t,
                    0.37 - 0.12 * t,
                    0.13 - 0.04 * t,
                ];
                color = blend_over(color, rgb, back_a);
            }

            // Crisp dark-slate folder front body.
            let front_d = rounded_rect_sdf(u, v, 0.08, 0.33, 0.92, 0.86, 0.09);
            let front_a = clamp01(0.5 - front_d / aa);
            if front_a > 0.0 {
                let t = clamp01((v - 0.33) / 0.53);
                let rgb = [
                    0.20 - 0.07 * t,
                    0.22 - 0.07 * t,
                    0.28 - 0.08 * t,
                ];
                color = blend_over(color, rgb, front_a);

                // Subtle Ferris-orange top accent stripe inside the front flap.
                let stripe_d = rounded_rect_sdf(u, v, 0.14, 0.38, 0.86, 0.45, 0.03);
                let stripe_a = clamp01(0.5 - stripe_d / aa) * front_a;
                if stripe_a > 0.0 {
                    let st = clamp01((u - 0.14) / 0.72);
                    let srgb = [
                        0.97 - 0.07 * st,
                        0.52 - 0.12 * st,
                        0.21 - 0.05 * st,
                    ];
                    color = blend_over(color, srgb, stripe_a);
                }

                // Small geometric Ferris badge pill on lower-right corner.
                let badge_d = rounded_rect_sdf(u, v, 0.56, 0.58, 0.82, 0.76, 0.045);
                let badge_a = clamp01(0.5 - badge_d / aa) * front_a;
                if badge_a > 0.0 {
                    color = blend_over(color, [0.95, 0.44, 0.17], badge_a);
                }
            }

            pixels[y * size + x] = pack_bgra(color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dir_uses_sentinel_key() {
        let (key, real) = cache_key(r"C:\Windows\System32", true);
        assert_eq!(key, "::dir");
        assert!(!real);
    }

    #[test]
    fn extension_keys_are_lowercased_and_attribute_based() {
        let (key, real) = cache_key(r"C:\Docs\Report.PDF", false);
        assert_eq!(key, ".pdf");
        assert!(!real);

        let (key2, real2) = cache_key(r"C:\src\main.rs", false);
        assert_eq!(key2, ".rs");
        assert!(!real2);
    }

    #[test]
    fn per_file_icon_types_use_full_path() {
        for path in [
            r"C:\Tools\App.EXE",
            r"C:\Icons\Logo.ico",
            r"C:\Desktop\Term.lnk",
            r"C:\Windows\Bubbles.scr",
            r"C:\Windows\System32\appwiz.cpl",
        ] {
            let (key, real) = cache_key(path, false);
            assert_eq!(key, path.to_ascii_lowercase());
            assert!(real);
        }
    }

    #[test]
    fn extensionless_and_dotfiles_use_generic_file_key() {
        let (key, real) = cache_key(r"C:\repo\Makefile", false);
        assert_eq!(key, "::file");
        assert!(!real);

        let (key2, real2) = cache_key(r"C:\repo\.gitignore", false);
        assert_eq!(key2, "::file");
        assert!(!real2);
    }

    #[test]
    fn create_app_icon_returns_valid_hicon_and_handles_invalid_size() {
        assert_eq!(create_app_icon(0), None);
        assert_eq!(create_app_icon(-16), None);

        let hicon = create_app_icon(32).expect("create_app_icon(32) should succeed");
        assert_ne!(hicon, 0);
        let destroyed = unsafe { DestroyIcon(hicon) };
        assert_ne!(destroyed, 0);
    }

    #[test]
    fn shfileinfo_layout_matches_win32() {
        assert_eq!(size_of::<ShFileInfoW>(), 696);
    }
}
