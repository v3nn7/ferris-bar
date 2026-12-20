//! DPI scaling, font height calculation, and crisp rounded-rect pixel snapping.
//!
//! Pure Rust (`std` only, edition 2021). Designed for Win32 / GDI / Direct2D
//! per-monitor DPI awareness across standard Windows scale factors
//! (96 / 120 / 144 / 192 DPI, i.e., 100% / 125% / 150% / 200%).

/// Standard Windows baseline DPI (100% scaling).
pub const BASE_DPI: u32 = 96;

/// 100% scaling (96 DPI).
pub const DPI_100: u32 = 96;
/// 125% scaling (120 DPI).
pub const DPI_125: u32 = 120;
/// 150% scaling (144 DPI).
pub const DPI_150: u32 = 144;
/// 200% scaling (192 DPI).
pub const DPI_200: u32 = 192;

/// Canonical Windows DPI scale stops (100%, 125%, 150%, 200%).
pub const STANDARD_DPIS: [u32; 4] = [DPI_100, DPI_125, DPI_144, DPI_200];

/// Internal alias kept private for clarity in table definitions.
const DPI_144: u32 = DPI_150;

/// Minimum supported DPI value after normalization.
pub const MIN_DPI: u32 = 48;

/// Maximum supported DPI value after normalization.
pub const MAX_DPI: u32 = 480;

/// Typographic points per inch (PostScript / Win32 standard).
pub const POINTS_PER_INCH: f32 = 72.0;

/// Normalized DPI value clamped to `[MIN_DPI, MAX_DPI]`.
///
/// A value of `0` is treated as [`BASE_DPI`] (96).
#[inline]
pub const fn normalize_dpi(dpi: u32) -> u32 {
    if dpi == 0 {
        BASE_DPI
    } else if dpi < MIN_DPI {
        MIN_DPI
    } else if dpi > MAX_DPI {
        MAX_DPI
    } else {
        dpi
    }
}

/// Exact integer `round(value * mul / div)` using half-away-from-zero rounding,
/// matching Win32 `MulDiv` behavior without floating-point drift.
#[inline]
fn mul_div_round(value: i32, mul: u32, div: u32) -> i32 {
    debug_assert!(div > 0);
    let negative = value < 0;
    let abs_val = value.unsigned_abs() as u64;
    let div_u64 = div as u64;
    let num = abs_val
        .saturating_mul(mul as u64)
        .saturating_add(div_u64 / 2);
    let q = num / div_u64;
    if negative {
        if q >= (i32::MAX as u64) + 1 {
            i32::MIN
        } else {
            -(q as i32)
        }
    } else if q > i32::MAX as u64 {
        i32::MAX
    } else {
        q as i32
    }
}

/// Exact unsigned `round(value * mul / div)` using half-up rounding.
#[inline]
fn mul_div_round_u32(value: u32, mul: u32, div: u32) -> u32 {
    debug_assert!(div > 0);
    let div_u64 = div as u64;
    let num = (value as u64)
        .saturating_mul(mul as u64)
        .saturating_add(div_u64 / 2);
    let q = num / div_u64;
    if q > u32::MAX as u64 {
        u32::MAX
    } else {
        q as u32
    }
}

/// Returns the linear DPI scale factor relative to 96 DPI (e.g. `144 -> 1.5`).
#[inline]
pub fn scale_factor(dpi: u32) -> f32 {
    normalize_dpi(dpi) as f32 / BASE_DPI as f32
}

/// Returns the DPI scale percentage rounded to the nearest integer (e.g. `120 -> 125`).
#[inline]
pub const fn scale_percent(dpi: u32) -> u32 {
    let d = normalize_dpi(dpi) as u64;
    ((d * 100 + (BASE_DPI as u64 / 2)) / BASE_DPI as u64) as u32
}

/// Scales logical pixels to physical pixels at `dpi`, rounding half away from zero.
#[inline]
pub fn scale(px: i32, dpi: u32) -> i32 {
    mul_div_round(px, normalize_dpi(dpi), BASE_DPI)
}

/// Scales logical `f32` pixels to physical `f32` pixels at `dpi`.
#[inline]
pub fn scale_f32(px: f32, dpi: u32) -> f32 {
    px * scale_factor(dpi)
}

/// Scales unsigned logical pixels to physical pixels at `dpi`.
#[inline]
pub fn scale_u32(px: u32, dpi: u32) -> u32 {
    mul_div_round_u32(px, normalize_dpi(dpi), BASE_DPI)
}

/// Scales a logical `(width, height)` pair to physical pixels.
#[inline]
pub fn scale_size(width: i32, height: i32, dpi: u32) -> (i32, i32) {
    let d = normalize_dpi(dpi);
    (mul_div_round(width, d, BASE_DPI), mul_div_round(height, d, BASE_DPI))
}

/// Scales logical pixels while ensuring any non-zero input stays at least 1 physical pixel
/// in magnitude (useful for hairline borders and separators).
#[inline]
pub fn scale_nonzero(px: i32, dpi: u32) -> i32 {
    if px == 0 {
        return 0;
    }
    let scaled = scale(px, dpi);
    if scaled == 0 {
        px.signum()
    } else {
        scaled
    }
}

/// Converts physical pixels at `dpi` back to logical 96-DPI pixels, rounding half away from zero.
#[inline]
pub fn unscale(px: i32, dpi: u32) -> i32 {
    mul_div_round(px, BASE_DPI, normalize_dpi(dpi))
}

/// Converts physical `f32` pixels at `dpi` back to logical 96-DPI `f32` pixels.
#[inline]
pub fn unscale_f32(px: f32, dpi: u32) -> f32 {
    px * (BASE_DPI as f32 / normalize_dpi(dpi) as f32)
}

/// Converts unsigned physical pixels at `dpi` back to logical 96-DPI pixels.
#[inline]
pub fn unscale_u32(px: u32, dpi: u32) -> u32 {
    mul_div_round_u32(px, BASE_DPI, normalize_dpi(dpi))
}

/// Converts a physical `(width, height)` pair back to logical 96-DPI pixels.
#[inline]
pub fn unscale_size(width: i32, height: i32, dpi: u32) -> (i32, i32) {
    let d = normalize_dpi(dpi);
    (mul_div_round(width, BASE_DPI, d), mul_div_round(height, BASE_DPI, d))
}

/// Returns the positive pixel em-height for a font of `pt` points at `dpi`.
///
/// Formula: `round(pt * dpi / 72.0)`, minimum `1` for positive `pt`.
#[inline]
pub fn font_height_px(pt: f32, dpi: u32) -> u32 {
    if pt <= 0.0 || !pt.is_finite() {
        return 0;
    }
    let raw = (pt * normalize_dpi(dpi) as f32 / POINTS_PER_INCH).round();
    (raw.max(1.0)) as u32
}

/// Returns a Win32 `LOGFONT.lfHeight` (negative em-height) for a font of `pt` points at `dpi`.
///
/// Matches `-MulDiv(pt, dpi, 72)`.
#[inline]
pub fn font_height_from_pt(pt: f32, dpi: u32) -> i32 {
    -(font_height_px(pt, dpi) as i32)
}

/// Scales an existing 96-DPI `lfHeight` (positive or negative) to target `dpi`,
/// preserving its sign.
#[inline]
pub fn scale_font_height(lf_height_at_96: i32, dpi: u32) -> i32 {
    scale_nonzero(lf_height_at_96, dpi)
}

/// Computes `(dpi, lf_height)` pairs for all standard Windows DPIs (`96, 120, 144, 192`).
#[inline]
pub fn font_heights_for_standard_dpis(pt: f32) -> [(u32, i32); 4] {
    [
        (DPI_100, font_height_from_pt(pt, DPI_100)),
        (DPI_125, font_height_from_pt(pt, DPI_125)),
        (DPI_150, font_height_from_pt(pt, DPI_150)),
        (DPI_200, font_height_from_pt(pt, DPI_200)),
    ]
}

/// Derived pixel-space font metrics for a point size at a given DPI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontMetrics {
    pub dpi: u32,
    pub em_height_px: u32,
    /// Negative `LOGFONT.lfHeight` value suitable for `CreateFontW`.
    pub lf_height: i32,
    pub ascent_px: u32,
    pub descent_px: u32,
    pub line_height_px: u32,
}

impl FontMetrics {
    /// Computes crisp integer font metrics for `pt` at `dpi`.
    ///
    /// Uses Segoe UI-like proportions (~80% ascent, ~20% descent, ~1.33x line height).
    pub fn for_pt(pt: f32, dpi: u32) -> Self {
        let norm_dpi = normalize_dpi(dpi);
        let em = font_height_px(pt, norm_dpi);
        let ascent = ((em as f32) * 0.80).round() as u32;
        let descent = em.saturating_sub(ascent);
        let line_height = if em == 0 {
            0
        } else {
            ((em as f32) * 1.33).round().max(em as f32) as u32
        };
        Self {
            dpi: norm_dpi,
            em_height_px: em,
            lf_height: -(em as i32),
            ascent_px: ascent,
            descent_px: descent,
            line_height_px: line_height,
        }
    }
}

/// Integer-snapped physical pixel rectangle with a clamped corner radius.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SnapRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub radius: i32,
}

impl SnapRect {
    /// Right edge coordinate (`x + w`).
    #[inline]
    pub const fn right(self) -> i32 {
        self.x.saturating_add(self.w)
    }

    /// Bottom edge coordinate (`y + h`).
    #[inline]
    pub const fn bottom(self) -> i32 {
        self.y.saturating_add(self.h)
    }

    /// Returns `true` if the rectangle has zero or negative width or height.
    #[inline]
    pub const fn is_empty(self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    /// Returns a concentric inset rounded rectangle shrunk by `inset` pixels on all sides.
    pub fn inset(self, inset: i32) -> Self {
        let clamped_inset = inset.max(0);
        let new_w = self.w.saturating_sub(clamped_inset.saturating_mul(2)).max(0);
        let new_h = self.h.saturating_sub(clamped_inset.saturating_mul(2)).max(0);
        let max_r = new_w.min(new_h) / 2;
        let new_r = self.radius.saturating_sub(clamped_inset).clamp(0, max_r);
        Self {
            x: self.x.saturating_add(clamped_inset),
            y: self.y.saturating_add(clamped_inset),
            w: new_w,
            h: new_h,
            radius: new_r,
        }
    }
}

/// Subpixel-aligned physical float rectangle for crisp stroked rounded rects
/// (e.g., Direct2D / GDI+ where odd-pixel strokes sit on `.5` centers).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SnapRectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub radius: f32,
    pub stroke_width: f32,
}

impl SnapRectF {
    /// Right stroke centerline coordinate.
    #[inline]
    pub fn right(self) -> f32 {
        self.x + self.w
    }

    /// Bottom stroke centerline coordinate.
    #[inline]
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
}

/// Rounds a coordinate to the nearest integer physical pixel (half away from zero).
#[inline]
pub fn snap_px(value: f32) -> i32 {
    if !value.is_finite() {
        return 0;
    }
    value.round() as i32
}

/// Snaps a stroke centerline so that odd integer stroke widths land on `.5` pixel
/// centers and even integer stroke widths land on `.0` pixel boundaries.
#[inline]
pub fn snap_stroke_center(coord: f32, stroke_width_px: f32) -> f32 {
    if !coord.is_finite() {
        return 0.0;
    }
    let w_int = stroke_width_px.max(1.0).round() as i32;
    if w_int % 2 == 1 {
        coord.floor() + 0.5
    } else {
        coord.round()
    }
}

/// Scales a logical rectangle to physical pixels and snaps both edges independently
/// so adjacent rectangles share exact pixel seams without 1px gaps or overlaps.
pub fn snap_rect(x: f32, y: f32, w: f32, h: f32, dpi: u32) -> SnapRect {
    let s = scale_factor(dpi);
    let left = snap_px(x * s);
    let top = snap_px(y * s);
    let right = snap_px((x + w.max(0.0)) * s);
    let bottom = snap_px((y + h.max(0.0)) * s);
    SnapRect {
        x: left,
        y: top,
        w: (right - left).max(0),
        h: (bottom - top).max(0),
        radius: 0,
    }
}

/// Scales and snaps a rounded rectangle to crisp integer physical pixels,
/// clamping the corner radius to `[0, min(w, h) / 2]`.
pub fn snap_rounded_rect(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    dpi: u32,
) -> SnapRect {
    let mut r = snap_rect(x, y, w, h, dpi);
    let s = scale_factor(dpi);
    let max_r = r.w.min(r.h) / 2;
    let raw_r = if radius > 0.0 { snap_px(radius * s) } else { 0 };
    r.radius = raw_r.clamp(0, max_r);
    r
}

/// Scales and snaps a rounded rectangle border so its stroke sits cleanly inside
/// integer pixel bounds with odd strokes centered on `.5` pixel offsets.
pub fn snap_rounded_rect_stroke(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    stroke_width_logical: f32,
    dpi: u32,
) -> SnapRectF {
    let s = scale_factor(dpi);
    let stroke_px = if stroke_width_logical > 0.0 {
        (stroke_width_logical * s).round().max(1.0)
    } else {
        1.0
    };
    let half = stroke_px * 0.5;

    let outer = snap_rect(x, y, w, h, dpi);
    let inner_w = (outer.w as f32 - stroke_px).max(0.0);
    let inner_h = (outer.h as f32 - stroke_px).max(0.0);

    let sx = snap_stroke_center(outer.x as f32 + half, stroke_px);
    let sy = snap_stroke_center(outer.y as f32 + half, stroke_px);

    let max_r = inner_w.min(inner_h) * 0.5;
    let raw_r = if radius > 0.0 {
        (radius * s - half).max(0.0)
    } else {
        0.0
    };
    let clamped_r = raw_r.min(max_r);

    SnapRectF {
        x: sx,
        y: sy,
        w: inner_w,
        h: inner_h,
        radius: clamped_r,
        stroke_width: stroke_px,
    }
}

/// Copyable DPI scaling context holding a normalized DPI value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DpiScale {
    dpi: u32,
}

impl Default for DpiScale {
    fn default() -> Self {
        Self { dpi: BASE_DPI }
    }
}

impl DpiScale {
    /// Creates a scaling context for `dpi` (clamped to `[MIN_DPI, MAX_DPI]`).
    #[inline]
    pub const fn new(dpi: u32) -> Self {
        Self {
            dpi: normalize_dpi(dpi),
        }
    }

    /// Creates a scaling context from a percentage such as `100`, `125`, `150`, or `200`.
    #[inline]
    pub const fn from_percent(percent: u32) -> Self {
        let raw_dpi = ((percent as u64) * (BASE_DPI as u64) + 50) / 100;
        Self::new(raw_dpi as u32)
    }

    /// Normalized DPI value.
    #[inline]
    pub const fn dpi(self) -> u32 {
        self.dpi
    }

    /// Scale percentage (e.g. `150` for 144 DPI).
    #[inline]
    pub const fn percent(self) -> u32 {
        scale_percent(self.dpi)
    }

    /// Linear scale factor relative to 96 DPI.
    #[inline]
    pub fn factor(self) -> f32 {
        scale_factor(self.dpi)
    }

    /// Returns `true` when scaling is strictly above 96 DPI (100%).
    #[inline]
    pub const fn is_hidpi(self) -> bool {
        self.dpi > BASE_DPI
    }

    /// Returns the nearest canonical Windows DPI (`96`, `120`, `144`, or `192`).
    pub const fn nearest_standard(self) -> u32 {
        let mut best = STANDARD_DPIS[0];
        let mut best_diff = self.dpi.abs_diff(best);
        let mut i = 1;
        while i < STANDARD_DPIS.len() {
            let candidate = STANDARD_DPIS[i];
            let diff = self.dpi.abs_diff(candidate);
            if diff < best_diff {
                best = candidate;
                best_diff = diff;
            }
            i += 1;
        }
        best
    }

    /// Scales logical integer pixels to physical pixels.
    #[inline]
    pub fn scale(self, px: i32) -> i32 {
        scale(px, self.dpi)
    }

    /// Scales logical `f32` pixels to physical `f32` pixels.
    #[inline]
    pub fn scale_f32(self, px: f32) -> f32 {
        scale_f32(px, self.dpi)
    }

    /// Scales unsigned logical pixels to physical pixels.
    #[inline]
    pub fn scale_u32(self, px: u32) -> u32 {
        scale_u32(px, self.dpi)
    }

    /// Scales a logical `(width, height)` tuple to physical pixels.
    #[inline]
    pub fn scale_size(self, width: i32, height: i32) -> (i32, i32) {
        scale_size(width, height, self.dpi)
    }

    /// Scales logical pixels while preserving at least 1px magnitude for non-zero inputs.
    #[inline]
    pub fn scale_nonzero(self, px: i32) -> i32 {
        scale_nonzero(px, self.dpi)
    }

    /// Converts physical integer pixels back to logical 96-DPI pixels.
    #[inline]
    pub fn unscale(self, px: i32) -> i32 {
        unscale(px, self.dpi)
    }

    /// Converts physical `f32` pixels back to logical 96-DPI `f32` pixels.
    #[inline]
    pub fn unscale_f32(self, px: f32) -> f32 {
        unscale_f32(px, self.dpi)
    }

    /// Converts unsigned physical pixels back to logical 96-DPI pixels.
    #[inline]
    pub fn unscale_u32(self, px: u32) -> u32 {
        unscale_u32(px, self.dpi)
    }

    /// Converts a physical `(width, height)` tuple back to logical 96-DPI pixels.
    #[inline]
    pub fn unscale_size(self, width: i32, height: i32) -> (i32, i32) {
        unscale_size(width, height, self.dpi)
    }

    /// Returns a crisp integer stroke width of at least 1px for positive logical widths.
    #[inline]
    pub fn stroke_width(self, logical_px: f32) -> i32 {
        if logical_px <= 0.0 || !logical_px.is_finite() {
            return 0;
        }
        snap_px(self.scale_f32(logical_px)).max(1)
    }

    /// Returns positive pixel font em-height for `pt`.
    #[inline]
    pub fn font_height_px(self, pt: f32) -> u32 {
        font_height_px(pt, self.dpi)
    }

    /// Returns Win32 `LOGFONT.lfHeight` (negative em-height) for `pt`.
    #[inline]
    pub fn font_height_from_pt(self, pt: f32) -> i32 {
        font_height_from_pt(pt, self.dpi)
    }

    /// Returns full pixel-space [`FontMetrics`] for `pt`.
    #[inline]
    pub fn font_metrics(self, pt: f32) -> FontMetrics {
        FontMetrics::for_pt(pt, self.dpi)
    }

    /// Scales and snaps a logical rectangle to integer physical pixels.
    #[inline]
    pub fn snap_rect(self, x: f32, y: f32, w: f32, h: f32) -> SnapRect {
        snap_rect(x, y, w, h, self.dpi)
    }

    /// Scales and snaps a rounded rectangle to crisp integer physical pixels.
    #[inline]
    pub fn snap_rounded_rect(self, x: f32, y: f32, w: f32, h: f32, radius: f32) -> SnapRect {
        snap_rounded_rect(x, y, w, h, radius, self.dpi)
    }

    /// Scales and snaps a stroked rounded rectangle centerline to crisp pixel offsets.
    #[inline]
    pub fn snap_rounded_rect_stroke(
        self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        stroke_width_logical: f32,
    ) -> SnapRectF {
        snap_rounded_rect_stroke(x, y, w, h, radius, stroke_width_logical, self.dpi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_clamps_and_handles_zero() {
        assert_eq!(normalize_dpi(0), 96);
        assert_eq!(normalize_dpi(10), MIN_DPI);
        assert_eq!(normalize_dpi(96), 96);
        assert_eq!(normalize_dpi(1000), MAX_DPI);
    }

    #[test]
    fn scale_standard_dpis() {
        assert_eq!(scale(16, DPI_100), 16);
        assert_eq!(scale(16, DPI_125), 20);
        assert_eq!(scale(16, DPI_150), 24);
        assert_eq!(scale(16, DPI_200), 32);

        // Half-away-from-zero rounding
        assert_eq!(scale(1, DPI_150), 2);
        assert_eq!(scale(-1, DPI_150), -2);
        assert_eq!(scale(10, DPI_125), 13);
        assert_eq!(scale(-10, DPI_125), -13);
        assert_eq!(scale(0, DPI_200), 0);
    }

    #[test]
    fn scale_nonzero_preserves_hairlines() {
        assert_eq!(scale_nonzero(0, DPI_100), 0);
        assert_eq!(scale_nonzero(1, DPI_100), 1);
        assert_eq!(scale_nonzero(1, 48), 1); // 0.5 -> 1
        assert_eq!(scale_nonzero(-1, 48), -1);
    }

    #[test]
    fn scale_and_unscale_round_trip() {
        for dpi in STANDARD_DPIS {
            for px in [0, 8, 12, 16, 24, 32, 48, 100, 240] {
                let phys = scale(px, dpi);
                let back = unscale(phys, dpi);
                assert_eq!(back, px, "round-trip failed for px={px}, dpi={dpi}");
            }
        }
        assert_eq!(unscale(32, DPI_200), 16);
        assert_eq!(unscale(24, DPI_150), 16);
        assert_eq!(unscale(20, DPI_125), 16);
        assert_eq!(unscale(-32, DPI_200), -16);
    }

    #[test]
    fn scale_f32_and_u32_and_size() {
        assert!((scale_f32(10.0, DPI_150) - 15.0).abs() < 1e-6);
        assert!((unscale_f32(15.0, DPI_150) - 10.0).abs() < 1e-6);
        assert_eq!(scale_u32(12, DPI_125), 15);
        assert_eq!(unscale_u32(15, DPI_125), 12);
        assert_eq!(scale_size(100, 40, DPI_150), (150, 60));
        assert_eq!(unscale_size(150, 60, DPI_150), (100, 40));
    }

    #[test]
    fn scale_overflow_saturates() {
        assert_eq!(scale(i32::MAX, DPI_200), i32::MAX);
        assert_eq!(scale(i32::MIN, DPI_200), i32::MIN);
        assert_eq!(scale_u32(u32::MAX, DPI_200), u32::MAX);
    }

    #[test]
    fn font_heights_for_96_120_144_192() {
        // 9pt Segoe UI is standard Windows UI font:
        // 96:  9 * 96 / 72  = 12
        // 120: 9 * 120 / 72 = 15
        // 144: 9 * 144 / 72 = 18
        // 192: 9 * 192 / 72 = 24
        assert_eq!(
            font_heights_for_standard_dpis(9.0),
            [(96, -12), (120, -15), (144, -18), (192, -24)]
        );
        assert_eq!(font_height_px(9.0, DPI_100), 12);
        assert_eq!(font_height_px(9.0, DPI_125), 15);
        assert_eq!(font_height_px(9.0, DPI_150), 18);
        assert_eq!(font_height_px(9.0, DPI_200), 24);
        assert_eq!(font_height_px(0.0, DPI_150), 0);
        assert_eq!(font_height_px(-12.0, DPI_150), 0);
        assert_eq!(font_height_px(f32::NAN, DPI_150), 0);

        // Scaling existing lfHeight preserves negative sign
        assert_eq!(scale_font_height(-12, DPI_150), -18);
        assert_eq!(scale_font_height(12, DPI_200), 24);
    }

    #[test]
    fn font_metrics_proportions() {
        let m = FontMetrics::for_pt(9.0, DPI_150);
        assert_eq!(m.dpi, 144);
        assert_eq!(m.em_height_px, 18);
        assert_eq!(m.lf_height, -18);
        assert_eq!(m.ascent_px + m.descent_px, m.em_height_px);
        assert!(m.line_height_px >= m.em_height_px);
    }

    #[test]
    fn snap_rect_shares_exact_seams() {
        // Two adjacent 33px logical panels at 125% (120 DPI)
        let a = snap_rect(0.0, 0.0, 33.0, 20.0, DPI_125);
        let b = snap_rect(33.0, 0.0, 33.0, 20.0, DPI_125);
        assert_eq!(a.right(), b.x);
        assert_eq!(a.w + b.w, snap_rect(0.0, 0.0, 66.0, 20.0, DPI_125).w);
    }

    #[test]
    fn snap_rounded_rect_clamps_radius_and_insets_concentrically() {
        let r = snap_rounded_rect(10.0, 10.0, 20.0, 12.0, 50.0, DPI_150);
        assert_eq!(r.w, 30);
        assert_eq!(r.h, 18);
        assert_eq!(r.radius, 9); // min(30, 18) / 2

        let inner = r.inset(2);
        assert_eq!(inner.x, r.x + 2);
        assert_eq!(inner.y, r.y + 2);
        assert_eq!(inner.w, r.w - 4);
        assert_eq!(inner.h, r.h - 4);
        assert_eq!(inner.radius, 7);

        let empty = r.inset(100);
        assert!(empty.is_empty());
        assert_eq!(empty.radius, 0);
    }

    #[test]
    fn snap_stroke_centers_odd_and_even_widths() {
        assert_eq!(snap_stroke_center(10.0, 1.0), 10.5);
        assert_eq!(snap_stroke_center(10.5, 1.0), 10.5);
        assert_eq!(snap_stroke_center(10.2, 2.0), 10.0);
        assert_eq!(snap_stroke_center(10.6, 2.0), 11.0);

        let odd = snap_rounded_rect_stroke(10.0, 20.0, 100.0, 32.0, 6.0, 1.0, DPI_100);
        assert_eq!(odd.stroke_width, 1.0);
        assert_eq!(odd.x, 10.5);
        assert_eq!(odd.y, 20.5);
        assert_eq!(odd.w, 99.0);
        assert_eq!(odd.h, 31.0);
        assert_eq!(odd.radius, 5.5);

        let even = snap_rounded_rect_stroke(10.0, 20.0, 100.0, 32.0, 6.0, 1.0, DPI_200);
        assert_eq!(even.stroke_width, 2.0);
        assert_eq!(even.x, 21.0);
        assert_eq!(even.y, 41.0);
        assert_eq!(even.w, 198.0);
        assert_eq!(even.h, 62.0);
        assert_eq!(even.radius, 11.0);
    }

    #[test]
    fn dpi_scale_struct_helpers() {
        let s = DpiScale::from_percent(150);
        assert_eq!(s.dpi(), 144);
        assert_eq!(s.percent(), 150);
        assert!(s.is_hidpi());
        assert!((s.factor() - 1.5).abs() < 1e-6);
        assert_eq!(s.scale(24), 36);
        assert_eq!(s.unscale(36), 24);
        assert_eq!(s.stroke_width(0.5), 1);
        assert_eq!(s.stroke_width(0.0), 0);
        assert_eq!(s.font_height_from_pt(9.0), -18);

        assert_eq!(DpiScale::default().dpi(), 96);
        assert!(!DpiScale::default().is_hidpi());
        assert_eq!(DpiScale::new(110).nearest_standard(), 120);
        assert_eq!(DpiScale::new(135).nearest_standard(), 144);
        assert_eq!(DpiScale::new(180).nearest_standard(), 192);
    }
}
