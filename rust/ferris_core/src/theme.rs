//! Safe RGB color parsing, manipulation, and WCAG contrast utilities (`std` only).
//!
//! Designed for dark-theme UI styling in `ferris_core` with zero panics and zero
//! external dependencies.

/// 8-bit per channel sRGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    /// Creates a new `Rgb` color from 8-bit channels.
    #[inline]
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Parses a hex color string (`#RGB`, `RGB`, `#RRGGBB`, `RRGGBB`,
    /// `#AARRGGBB`, or `AARRGGBB`). Leading/trailing ASCII whitespace is ignored.
    /// For 8-digit ARGB inputs, the alpha byte is ignored and RGB is returned.
    #[inline]
    pub fn from_hex(input: &str) -> Option<Self> {
        parse_hex_rgb(input)
    }

    /// Formats the color as an uppercase `#RRGGBB` string.
    #[inline]
    pub fn to_hex(self) -> String {
        format_hex_rgb(self)
    }

    /// Packs the color into `0x00RRGGBB`.
    #[inline]
    pub const fn to_u32(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    /// Unpacks `0xXXRRGGBB` into an `Rgb`, ignoring the highest byte.
    #[inline]
    pub const fn from_u32(packed: u32) -> Self {
        Self {
            r: ((packed >> 16) & 0xFF) as u8,
            g: ((packed >> 8) & 0xFF) as u8,
            b: (packed & 0xFF) as u8,
        }
    }
}

/// Pure black (`#000000`).
pub const BLACK: Rgb = Rgb::new(0, 0, 0);
/// Pure white (`#FFFFFF`).
pub const WHITE: Rgb = Rgb::new(255, 255, 255);

/// Safely clamps an `i32` channel value into `0..=255`.
#[inline]
pub fn clamp_u8(value: i32) -> u8 {
    if value <= 0 {
        0
    } else if value >= 255 {
        255
    } else {
        value as u8
    }
}

/// Safely clamps a floating-point unit value into `0.0..=1.0`.
/// `NaN` maps to `0.0`; `±Inf` saturate to `0.0` / `1.0`.
#[inline]
pub fn clamp_unit(value: f64) -> f64 {
    if value.is_nan() || value <= 0.0 {
        0.0
    } else if value >= 1.0 {
        1.0
    } else {
        value
    }
}

/// Parses a single ASCII hex digit into `0..=15`.
#[inline]
fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Parses two ASCII hex digits into `0..=255`.
#[inline]
fn hex_byte(hi: u8, lo: u8) -> Option<u8> {
    Some((hex_nibble(hi)? << 4) | hex_nibble(lo)?)
}

/// Parses a hex color string (`#RGB`, `RGB`, `#RRGGBB`, `RRGGBB`,
/// `#AARRGGBB`, or `AARRGGBB`). Returns `None` on invalid input.
pub fn parse_hex_rgb(input: &str) -> Option<Rgb> {
    let trimmed = input.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if !hex.is_ascii() {
        return None;
    }

    let bytes = hex.as_bytes();
    match bytes.len() {
        3 => {
            let r = hex_nibble(bytes[0])?;
            let g = hex_nibble(bytes[1])?;
            let b = hex_nibble(bytes[2])?;
            Some(Rgb::new((r << 4) | r, (g << 4) | g, (b << 4) | b))
        }
        6 => {
            let r = hex_byte(bytes[0], bytes[1])?;
            let g = hex_byte(bytes[2], bytes[3])?;
            let b = hex_byte(bytes[4], bytes[5])?;
            Some(Rgb::new(r, g, b))
        }
        8 => {
            // Skip alpha bytes (bytes[0..2]); validate they are valid hex.
            let _a = hex_byte(bytes[0], bytes[1])?;
            let r = hex_byte(bytes[2], bytes[3])?;
            let g = hex_byte(bytes[4], bytes[5])?;
            let b = hex_byte(bytes[6], bytes[7])?;
            Some(Rgb::new(r, g, b))
        }
        _ => None,
    }
}

/// Parses a hex color string, returning `fallback` if parsing fails.
#[inline]
pub fn parse_hex_or(input: &str, fallback: Rgb) -> Rgb {
    parse_hex_rgb(input).unwrap_or(fallback)
}

/// Formats an `Rgb` color as uppercase `#RRGGBB`.
pub fn format_hex_rgb(color: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b)
}

/// Shifts each RGB channel by `delta`, clamping to `0..=255`.
/// Positive values lighten; negative values darken.
#[inline]
pub fn shift_brightness(color: Rgb, delta: i32) -> Rgb {
    Rgb::new(
        clamp_u8(color.r as i32 + delta),
        clamp_u8(color.g as i32 + delta),
        clamp_u8(color.b as i32 + delta),
    )
}

/// Alpha-blends `fg` over `bg` in sRGB space.
/// `alpha` is safely clamped to `0.0..=1.0` (`0.0` = `bg`, `1.0` = `fg`).
pub fn alpha_blend(fg: Rgb, bg: Rgb, alpha: f64) -> Rgb {
    let a = clamp_unit(alpha);
    let inv = 1.0 - a;
    let r = (fg.r as f64 * a + bg.r as f64 * inv).round();
    let g = (fg.g as f64 * a + bg.g as f64 * inv).round();
    let b = (fg.b as f64 * a + bg.b as f64 * inv).round();
    Rgb::new(clamp_u8(r as i32), clamp_u8(g as i32), clamp_u8(b as i32))
}

/// Converts an 8-bit sRGB channel to linear light per WCAG 2.1.
#[inline]
fn srgb_to_linear(channel: u8) -> f64 {
    let s = channel as f64 / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// Computes WCAG 2.1 relative luminance in `[0.0, 1.0]`.
#[inline]
pub fn relative_luminance(color: Rgb) -> f64 {
    0.2126 * srgb_to_linear(color.r)
        + 0.7152 * srgb_to_linear(color.g)
        + 0.0722 * srgb_to_linear(color.b)
}

/// Computes WCAG 2.1 contrast ratio between two colors in `[1.0, 21.0]`.
pub fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (lighter, darker) = if la >= lb { (la, lb) } else { (lb, la) };
    (lighter + 0.05) / (darker + 0.05)
}

/// Returns `fg` if it already meets `min_ratio` contrast against `bg`.
/// Otherwise adjusts `fg` toward white (for dark backgrounds) or black
/// (for light backgrounds) in bounded steps until `min_ratio` is reached.
/// Falls back to the higher-contrast extreme (`WHITE` or `BLACK`) if even
/// the target cannot satisfy `min_ratio`.
///
/// Typical `min_ratio` values: `4.5` (WCAG AA normal text), `3.0` (AA large text),
/// `7.0` (AAA normal text).
pub fn ensure_readable_fg(bg: Rgb, fg: Rgb, min_ratio: f64) -> Rgb {
    let target_ratio = if min_ratio.is_nan() || min_ratio <= 1.0 {
        return fg;
    } else if min_ratio > 21.0 {
        21.0
    } else {
        min_ratio
    };

    if contrast_ratio(bg, fg) >= target_ratio {
        return fg;
    }

    // Choose white on dark themes (and whenever white yields equal or higher contrast).
    let white_ratio = contrast_ratio(bg, WHITE);
    let black_ratio = contrast_ratio(bg, BLACK);
    let target = if white_ratio >= black_ratio {
        WHITE
    } else {
        BLACK
    };

    // Binary search for the smallest blend factor t in [0.0, 1.0] that achieves target_ratio.
    if contrast_ratio(bg, target) < target_ratio {
        return target;
    }

    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    let mut best = target;

    for _ in 0..16 {
        let mid = 0.5 * (lo + hi);
        let candidate = alpha_blend(target, fg, mid);
        if contrast_ratio(bg, candidate) >= target_ratio {
            best = candidate;
            hi = mid;
        } else {
            lo = mid;
        }
    }

    best
}

/// Picks either high-contrast light text or dark text for `bg`, preferring
/// `light` on ties (suited for dark themes).
#[inline]
pub fn pick_contrast_fg(bg: Rgb, light: Rgb, dark: Rgb) -> Rgb {
    if contrast_ratio(bg, light) >= contrast_ratio(bg, dark) {
        light
    } else {
        dark
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hex_valid_formats() {
        assert_eq!(parse_hex_rgb("#122222"), Some(Rgb::new(0x12, 0x22, 0x22)));
        assert_eq!(parse_hex_rgb("e05a2b"), Some(Rgb::new(0xE0, 0x5A, 0x2B)));
        assert_eq!(parse_hex_rgb("  #fff  "), Some(WHITE));
        assert_eq!(parse_hex_rgb("000"), Some(BLACK));
        assert_eq!(parse_hex_rgb("#a8f"), Some(Rgb::new(0xAA, 0x88, 0xFF)));
        assert_eq!(parse_hex_rgb("#FF112233"), Some(Rgb::new(0x11, 0x22, 0x33)));
        assert_eq!(parse_hex_rgb("80ABCDEF"), Some(Rgb::new(0xAB, 0xCD, 0xEF)));
    }

    #[test]
    fn parse_hex_invalid_inputs() {
        assert_eq!(parse_hex_rgb(""), None);
        assert_eq!(parse_hex_rgb("#"), None);
        assert_eq!(parse_hex_rgb("#12"), None);
        assert_eq!(parse_hex_rgb("#1234"), None);
        assert_eq!(parse_hex_rgb("#12345"), None);
        assert_eq!(parse_hex_rgb("#1234567"), None);
        assert_eq!(parse_hex_rgb("#123456789"), None);
        assert_eq!(parse_hex_rgb("#GGGGGG"), None);
        assert_eq!(parse_hex_rgb("#12345Z"), None);
        assert_eq!(parse_hex_rgb("#12ó456"), None);
    }

    #[test]
    fn parse_hex_or_uses_fallback() {
        let fb = Rgb::new(0x12, 0x22, 0x22);
        assert_eq!(parse_hex_or("invalid", fb), fb);
        assert_eq!(parse_hex_or("#E05A2B", fb), Rgb::new(0xE0, 0x5A, 0x2B));
    }

    #[test]
    fn format_and_pack_roundtrip() {
        let c = Rgb::new(0x12, 0xAB, 0x0F);
        assert_eq!(c.to_hex(), "#12AB0F");
        assert_eq!(Rgb::from_u32(c.to_u32()), c);
        assert_eq!(Rgb::from_u32(0xFF12AB0F), c);
        assert_eq!(Rgb::from_hex(&c.to_hex()), Some(c));
    }

    #[test]
    fn clamp_helpers_are_safe() {
        assert_eq!(clamp_u8(-100), 0);
        assert_eq!(clamp_u8(0), 0);
        assert_eq!(clamp_u8(128), 128);
        assert_eq!(clamp_u8(255), 255);
        assert_eq!(clamp_u8(999), 255);

        assert_eq!(clamp_unit(f64::NAN), 0.0);
        assert_eq!(clamp_unit(f64::NEG_INFINITY), 0.0);
        assert_eq!(clamp_unit(-0.5), 0.0);
        assert_eq!(clamp_unit(0.25), 0.25);
        assert_eq!(clamp_unit(1.5), 1.0);
        assert_eq!(clamp_unit(f64::INFINITY), 1.0);
    }

    #[test]
    fn brightness_shift_saturates() {
        let c = Rgb::new(10, 200, 250);
        assert_eq!(shift_brightness(c, 0), c);
        assert_eq!(shift_brightness(c, 20), Rgb::new(30, 220, 255));
        assert_eq!(shift_brightness(c, -20), Rgb::new(0, 180, 230));
        assert_eq!(shift_brightness(BLACK, -100), BLACK);
        assert_eq!(shift_brightness(WHITE, 100), WHITE);
    }

    #[test]
    fn alpha_blend_handles_bounds_and_nan() {
        let bg = Rgb::new(0, 0, 0);
        let fg = Rgb::new(200, 100, 50);
        assert_eq!(alpha_blend(fg, bg, 0.0), bg);
        assert_eq!(alpha_blend(fg, bg, 1.0), fg);
        assert_eq!(alpha_blend(fg, bg, 0.5), Rgb::new(100, 50, 25));
        assert_eq!(alpha_blend(fg, bg, -5.0), bg);
        assert_eq!(alpha_blend(fg, bg, 5.0), fg);
        assert_eq!(alpha_blend(fg, bg, f64::NAN), bg);
    }

    #[test]
    fn relative_luminance_extremes_and_primaries() {
        assert!((relative_luminance(BLACK) - 0.0).abs() < 1e-12);
        assert!((relative_luminance(WHITE) - 1.0).abs() < 1e-12);
        assert!((relative_luminance(Rgb::new(255, 0, 0)) - 0.2126).abs() < 1e-6);
        assert!((relative_luminance(Rgb::new(0, 255, 0)) - 0.7152).abs() < 1e-6);
        assert!((relative_luminance(Rgb::new(0, 0, 255)) - 0.0722).abs() < 1e-6);
        // Linear segment below threshold 0.04045 (10/255 ≈ 0.0392157).
        let low = relative_luminance(Rgb::new(10, 10, 10));
        let expected_low = (10.0 / 255.0) / 12.92;
        assert!((low - expected_low).abs() < 1e-9);
    }

    #[test]
    fn contrast_ratio_properties() {
        let bw = contrast_ratio(BLACK, WHITE);
        let wb = contrast_ratio(WHITE, BLACK);
        assert!((bw - 21.0).abs() < 1e-9);
        assert!((wb - 21.0).abs() < 1e-9);
        assert!((contrast_ratio(BLACK, BLACK) - 1.0).abs() < 1e-9);
        assert!((contrast_ratio(WHITE, WHITE) - 1.0).abs() < 1e-9);

        let dark_bg = Rgb::new(0x12, 0x22, 0x22);
        let light_fg = Rgb::new(0xEB, 0xEF, 0xF4);
        assert!(contrast_ratio(dark_bg, light_fg) > 10.0);
    }

    #[test]
    fn ensure_readable_fg_preserves_good_and_fixes_poor_contrast() {
        let dark_bg = Rgb::new(0x12, 0x22, 0x22);
        let good_fg = Rgb::new(0xEB, 0xEF, 0xF4);
        assert_eq!(ensure_readable_fg(dark_bg, good_fg, 4.5), good_fg);

        let dim_fg = Rgb::new(0x30, 0x3A, 0x3A);
        assert!(contrast_ratio(dark_bg, dim_fg) < 4.5);
        let fixed = ensure_readable_fg(dark_bg, dim_fg, 4.5);
        assert!(contrast_ratio(dark_bg, fixed) >= 4.5);
        // Should be adjusted upward toward light, not needlessly jumping straight to pure white.
        assert!(relative_luminance(fixed) > relative_luminance(dim_fg));
        assert!(relative_luminance(fixed) < relative_luminance(WHITE));

        // AAA 7.0:1 on dark theme.
        let fixed_aaa = ensure_readable_fg(dark_bg, dim_fg, 7.0);
        assert!(contrast_ratio(dark_bg, fixed_aaa) >= 7.0);

        // Light background shifts dim light fg toward dark.
        let light_bg = Rgb::new(0xF5, 0xF5, 0xF5);
        let faint_fg = Rgb::new(0xCC, 0xCC, 0xCC);
        let fixed_light = ensure_readable_fg(light_bg, faint_fg, 4.5);
        assert!(contrast_ratio(light_bg, fixed_light) >= 4.5);
        assert!(relative_luminance(fixed_light) < relative_luminance(faint_fg));

        // Impossible min_ratio falls back cleanly to highest-contrast extreme.
        let fallback = ensure_readable_fg(dark_bg, dim_fg, 25.0);
        assert_eq!(fallback, WHITE);

        // NaN or <= 1.0 min_ratio returns original fg unchanged.
        assert_eq!(ensure_readable_fg(dark_bg, dim_fg, f64::NAN), dim_fg);
        assert_eq!(ensure_readable_fg(dark_bg, dim_fg, 1.0), dim_fg);
    }

    #[test]
    fn pick_contrast_fg_prefers_readable_option() {
        let dark_bg = Rgb::new(0x12, 0x22, 0x22);
        let light = Rgb::new(0xEB, 0xEF, 0xF4);
        let dark = Rgb::new(0x14, 0x18, 0x1C);
        assert_eq!(pick_contrast_fg(dark_bg, light, dark), light);
        assert_eq!(pick_contrast_fg(WHITE, light, dark), dark);
    }
}
