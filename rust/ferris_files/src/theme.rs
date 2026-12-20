//! Windows 11 Fluent 2 neutral dark theme palette and GDI drawing helpers.
//!
//! Zero external dependencies; uses `std` plus Win32 `gdi32`/`user32` FFI.

use std::ffi::c_void;

// ============================================================================
// Color conversion helpers (Win32 COLORREF = 0x00BBGGRR)
// ============================================================================

/// Packs 8-bit RGB components into a Win32 `COLORREF` (`0x00BBGGRR`).
#[inline]
pub const fn colorref(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

/// Converts a `0xRRGGBB` hex literal into a Win32 `COLORREF` (`0x00BBGGRR`).
#[inline]
pub const fn hex(rgb: u32) -> u32 {
    let r = ((rgb >> 16) & 0xFF) as u8;
    let g = ((rgb >> 8) & 0xFF) as u8;
    let b = (rgb & 0xFF) as u8;
    colorref(r, g, b)
}

/// Extracts `(r, g, b)` components from a Win32 `COLORREF` (`0x00BBGGRR`).
#[inline]
pub const fn split_rgb(color: u32) -> (u8, u8, u8) {
    (
        (color & 0xFF) as u8,
        ((color >> 8) & 0xFF) as u8,
        ((color >> 16) & 0xFF) as u8,
    )
}

/// Linearly interpolates between two Win32 `COLORREF` values.
///
/// `t` is clamped to `[0.0, 1.0]`.
#[inline]
pub fn lerp_color(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let (ar, ag, ab) = split_rgb(a);
    let (br, bg, bb) = split_rgb(b);
    let ch = |c0: u8, c1: u8| -> u8 {
        let v = c0 as f32 + (c1 as f32 - c0 as f32) * t;
        v.round().clamp(0.0, 255.0) as u8
    };
    colorref(ch(ar, br), ch(ag, bg), ch(ab, bb))
}

// ============================================================================
// Theme palette
// ============================================================================

/// Color palette for the Windows 11 Fluent 2 dark File Explorer theme.
/// All fields are Win32 `COLORREF` values (`0x00BBGGRR`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub bg_list: u32,
    pub bg_chrome: u32,
    pub bg_tab_active: u32,
    pub bg_tab_hover: u32,
    pub bg_sidebar: u32,
    pub bg_input: u32,
    pub bg_cmd_hover: u32,
    pub bg_row_hover: u32,
    pub bg_row_selected: u32,
    pub border_row_selected: u32,
    pub border_subtle: u32,
    pub border_input: u32,
    pub text_primary: u32,
    pub text_secondary: u32,
    pub text_muted: u32,
    /// Subtle Windows 11 sky accent.
    pub accent: u32,
    /// Sparingly used Ferris accent for 3px indicator pills only.
    pub accent_ferris: u32,
    pub scrollbar_track: u32,
    pub scrollbar_thumb: u32,
    pub scrollbar_thumb_hover: u32,
}

/// Neutral charcoal dark palette matching Windows 11 File Explorer.
pub const DARK: Palette = Palette {
    bg_list: hex(0x191919),
    bg_chrome: hex(0x202020),
    bg_tab_active: hex(0x2B2B2B),
    bg_tab_hover: hex(0x272727),
    bg_sidebar: hex(0x1C1C1C),
    bg_input: hex(0x2C2C2C),
    bg_cmd_hover: hex(0x2E2E2E),
    bg_row_hover: hex(0x242424),
    bg_row_selected: hex(0x2E3338),
    border_row_selected: hex(0x464E56),
    border_subtle: hex(0x2F2F2F),
    border_input: hex(0x3A3A3A),
    text_primary: hex(0xF3F3F3),
    text_secondary: hex(0xB0B0B0),
    text_muted: hex(0x8A8A8A),
    accent: hex(0x60CDFF),
    accent_ferris: hex(0xE05A2B),
    scrollbar_track: hex(0x191919),
    scrollbar_thumb: hex(0x454545),
    scrollbar_thumb_hover: hex(0x5C5C5C),
};

// ============================================================================
// Win32 GDI / User32 FFI
// ============================================================================

const PS_SOLID: i32 = 0;
const NULL_BRUSH: i32 = 5;
const NULL_PEN: i32 = 8;

#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: u32) -> *mut c_void;
    fn CreatePen(style: i32, width: i32, color: u32) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, obj: *mut c_void) -> *mut c_void;
    fn DeleteObject(obj: *mut c_void) -> i32;
    fn GetStockObject(index: i32) -> *mut c_void;
    fn RoundRect(
        hdc: *mut c_void,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn FillRect(hdc: *mut c_void, lprc: *const Rect, hbr: *mut c_void) -> i32;
}

// ============================================================================
// Reusable GDI drawing helpers
// ============================================================================

#[inline]
fn clamp_diameter(w: i32, h: i32, radius: i32) -> i32 {
    if radius <= 0 {
        0
    } else {
        let max_r = w.min(h) / 2;
        radius.min(max_r) * 2
    }
}

/// Fills an axis-aligned rectangle with a solid `COLORREF` color.
pub fn fill_rect(hdc: isize, x: i32, y: i32, w: i32, h: i32, color: u32) {
    if hdc == 0 || w <= 0 || h <= 0 {
        return;
    }
    let rect = Rect {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    };
    unsafe {
        let brush = CreateSolidBrush(color);
        if !brush.is_null() {
            FillRect(hdc as *mut c_void, &rect, brush);
            DeleteObject(brush);
        }
    }
}

/// Fills a rounded rectangle with no border.
pub fn fill_round_rect(hdc: isize, x: i32, y: i32, w: i32, h: i32, radius: i32, color: u32) {
    if hdc == 0 || w <= 0 || h <= 0 {
        return;
    }
    let diam = clamp_diameter(w, h, radius);
    unsafe {
        let hdc_ptr = hdc as *mut c_void;
        let brush = CreateSolidBrush(color);
        if brush.is_null() {
            return;
        }
        let null_pen = GetStockObject(NULL_PEN);
        let old_brush = SelectObject(hdc_ptr, brush);
        let old_pen = SelectObject(hdc_ptr, null_pen);
        // RoundRect excludes the bottom/right edge when using a null pen.
        RoundRect(hdc_ptr, x, y, x + w + 1, y + h + 1, diam, diam);
        SelectObject(hdc_ptr, old_pen);
        SelectObject(hdc_ptr, old_brush);
        DeleteObject(brush);
    }
}

/// Strokes the outline of a rounded rectangle with a transparent interior.
pub fn stroke_round_rect(
    hdc: isize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius: i32,
    color: u32,
    thickness: i32,
) {
    if hdc == 0 || w <= 0 || h <= 0 || thickness <= 0 {
        return;
    }
    let diam = clamp_diameter(w, h, radius);
    unsafe {
        let hdc_ptr = hdc as *mut c_void;
        let pen = CreatePen(PS_SOLID, thickness, color);
        if pen.is_null() {
            return;
        }
        let null_brush = GetStockObject(NULL_BRUSH);
        let old_brush = SelectObject(hdc_ptr, null_brush);
        let old_pen = SelectObject(hdc_ptr, pen);
        RoundRect(hdc_ptr, x, y, x + w, y + h, diam, diam);
        SelectObject(hdc_ptr, old_pen);
        SelectObject(hdc_ptr, old_brush);
        DeleteObject(pen);
    }
}

/// Fills and strokes a rounded rectangle in a single GDI call.
#[allow(clippy::too_many_arguments)]
pub fn fill_stroke_round_rect(
    hdc: isize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    radius: i32,
    fill: u32,
    border: u32,
    thickness: i32,
) {
    if hdc == 0 || w <= 0 || h <= 0 {
        return;
    }
    if thickness <= 0 {
        fill_round_rect(hdc, x, y, w, h, radius, fill);
        return;
    }
    let diam = clamp_diameter(w, h, radius);
    unsafe {
        let hdc_ptr = hdc as *mut c_void;
        let brush = CreateSolidBrush(fill);
        if brush.is_null() {
            return;
        }
        let pen = CreatePen(PS_SOLID, thickness, border);
        if pen.is_null() {
            DeleteObject(brush);
            return;
        }
        let old_brush = SelectObject(hdc_ptr, brush);
        let old_pen = SelectObject(hdc_ptr, pen);
        RoundRect(hdc_ptr, x, y, x + w, y + h, diam, diam);
        SelectObject(hdc_ptr, old_pen);
        SelectObject(hdc_ptr, old_brush);
        DeleteObject(pen);
        DeleteObject(brush);
    }
}

/// Draws a 1px horizontal hairline starting at `(x, y)` with width `len`.
#[inline]
pub fn hline(hdc: isize, x: i32, y: i32, len: i32, color: u32) {
    fill_rect(hdc, x, y, len, 1, color);
}

/// Draws a 1px vertical hairline starting at `(x, y)` with height `len`.
#[inline]
pub fn vline(hdc: isize, x: i32, y: i32, len: i32, color: u32) {
    fill_rect(hdc, x, y, 1, len, color);
}

// ============================================================================
// Unit tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorref_packs_bgr_order() {
        assert_eq!(colorref(0x12, 0x34, 0x56), 0x0056_3412);
        assert_eq!(colorref(0xFF, 0x00, 0x00), 0x0000_00FF);
        assert_eq!(colorref(0x00, 0xFF, 0x00), 0x0000_FF00);
        assert_eq!(colorref(0x00, 0x00, 0xFF), 0x00FF_0000);
    }

    #[test]
    fn hex_converts_rrggbb_to_colorref() {
        assert_eq!(hex(0x60CDFF), colorref(0x60, 0xCD, 0xFF));
        assert_eq!(hex(0xE05A2B), colorref(0xE0, 0x5A, 0x2B));
        assert_eq!(hex(0x191919), colorref(0x19, 0x19, 0x19));
        assert_eq!(hex(0x000000), 0);
        assert_eq!(hex(0xFFFFFF), 0x00FF_FFFF);
    }

    #[test]
    fn split_rgb_round_trips() {
        for &(r, g, b) in &[(0, 0, 0), (0x60, 0xCD, 0xFF), (0xE0, 0x5A, 0x2B), (255, 255, 255)] {
            assert_eq!(split_rgb(colorref(r, g, b)), (r, g, b));
        }
    }

    #[test]
    fn dark_palette_matches_fluent_spec() {
        assert_eq!(DARK.bg_list, hex(0x191919));
        assert_eq!(DARK.bg_chrome, hex(0x202020));
        assert_eq!(DARK.bg_tab_active, hex(0x2B2B2B));
        assert_eq!(DARK.bg_tab_hover, hex(0x272727));
        assert_eq!(DARK.bg_sidebar, hex(0x1C1C1C));
        assert_eq!(DARK.bg_input, hex(0x2C2C2C));
        assert_eq!(DARK.bg_cmd_hover, hex(0x2E2E2E));
        assert_eq!(DARK.bg_row_hover, hex(0x242424));
        assert_eq!(DARK.bg_row_selected, hex(0x2E3338));
        assert_eq!(DARK.border_row_selected, hex(0x464E56));
        assert_eq!(DARK.border_subtle, hex(0x2F2F2F));
        assert_eq!(DARK.border_input, hex(0x3A3A3A));
        assert_eq!(DARK.text_primary, hex(0xF3F3F3));
        assert_eq!(DARK.text_secondary, hex(0xB0B0B0));
        assert_eq!(DARK.text_muted, hex(0x8A8A8A));
        assert_eq!(DARK.accent, hex(0x60CDFF));
        assert_eq!(DARK.accent_ferris, hex(0xE05A2B));
        assert_eq!(DARK.scrollbar_track, hex(0x191919));
        assert_eq!(DARK.scrollbar_thumb, hex(0x454545));
        assert_eq!(DARK.scrollbar_thumb_hover, hex(0x5C5C5C));
    }

    #[test]
    fn lerp_color_endpoints_and_midpoint() {
        let black = hex(0x000000);
        let white = hex(0xFFFFFF);
        assert_eq!(lerp_color(black, white, 0.0), black);
        assert_eq!(lerp_color(black, white, 1.0), white);
        assert_eq!(lerp_color(black, white, 0.5), colorref(128, 128, 128));
        assert_eq!(
            lerp_color(colorref(10, 20, 30), colorref(110, 120, 230), 0.5),
            colorref(60, 70, 130)
        );
    }

    #[test]
    fn lerp_color_clamps_t() {
        let a = hex(0x191919);
        let b = hex(0x60CDFF);
        assert_eq!(lerp_color(a, b, -2.5), a);
        assert_eq!(lerp_color(a, b, 3.0), b);
    }

    #[test]
    fn clamp_diameter_handles_bounds() {
        assert_eq!(clamp_diameter(20, 10, 0), 0);
        assert_eq!(clamp_diameter(20, 10, -4), 0);
        assert_eq!(clamp_diameter(20, 10, 3), 6);
        assert_eq!(clamp_diameter(20, 10, 99), 10);
    }

    #[test]
    fn draw_helpers_noop_on_null_dc() {
        fill_rect(0, 0, 0, 10, 10, DARK.bg_list);
        fill_round_rect(0, 0, 0, 10, 10, 4, DARK.bg_chrome);
        stroke_round_rect(0, 0, 0, 10, 10, 4, DARK.border_subtle, 1);
        fill_stroke_round_rect(0, 0, 0, 10, 10, 4, DARK.bg_input, DARK.border_input, 1);
        hline(0, 0, 0, 10, DARK.border_subtle);
        vline(0, 0, 0, 10, DARK.border_subtle);
    }
}
