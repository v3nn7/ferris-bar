//! Multi-monitor arrangement visualizer & display-mode model for `ferris_settings`.
//!
//! Pure `std` module (edition 2021, zero external crates).

use std::collections::BTreeMap;
use std::fmt;

/// Virtual-desktop rectangle describing an attached monitor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorRect {
    /// Short device identifier, e.g. `"DISPLAY3"` or `"DISPLAY4"`.
    pub device: String,
    /// Left coordinate in virtual-desktop pixels (may be negative).
    pub x: i32,
    /// Top coordinate in virtual-desktop pixels (may be negative).
    pub y: i32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Current refresh rate in Hz.
    pub hz: u32,
    /// Whether this monitor is the primary desktop display.
    pub primary: bool,
}

impl MonitorRect {
    /// Creates a new `MonitorRect`.
    pub fn new(
        device: impl Into<String>,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        hz: u32,
        primary: bool,
    ) -> Self {
        Self {
            device: device.into(),
            x,
            y,
            width,
            height,
            hz,
            primary,
        }
    }

    /// Exclusive right edge in virtual-desktop coordinates.
    pub fn right(&self) -> i64 {
        self.x as i64 + self.width as i64
    }

    /// Exclusive bottom edge in virtual-desktop coordinates.
    pub fn bottom(&self) -> i64 {
        self.y as i64 + self.height as i64
    }

    /// Aspect ratio label such as `"16:9"`.
    pub fn aspect(&self) -> String {
        aspect_label(self.width, self.height)
    }

    /// Formatted resolution label, e.g. `"1920×1080"`.
    pub fn resolution_label(&self) -> String {
        format!("{}×{}", self.width, self.height)
    }

    /// Display number extracted from names like `"DISPLAY3"` -> `Some(3)`.
    pub fn display_number(&self) -> Option<u32> {
        let digits: String = self
            .device
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if digits.is_empty() {
            None
        } else {
            digits.parse::<u32>().ok()
        }
    }

    /// Returns `true` if virtual-desktop point `(px, py)` lies inside this monitor.
    pub fn contains(&self, px: i32, py: i32) -> bool {
        let px = px as i64;
        let py = py as i64;
        px >= self.x as i64 && px < self.right() && py >= self.y as i64 && py < self.bottom()
    }
}

/// A discrete display mode reported by the OS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DisplayMode {
    /// Horizontal resolution in pixels.
    pub width: u32,
    /// Vertical resolution in pixels.
    pub height: u32,
    /// Refresh rate in Hz.
    pub hz: u32,
    /// Bits per pixel (typically 32).
    pub bpp: u32,
}

impl DisplayMode {
    /// Creates a new `DisplayMode`.
    pub const fn new(width: u32, height: u32, hz: u32, bpp: u32) -> Self {
        Self {
            width,
            height,
            hz,
            bpp,
        }
    }

    /// Aspect ratio label such as `"16:9"`.
    pub fn aspect(&self) -> String {
        aspect_label(self.width, self.height)
    }

    /// Pixel count (`width * height`) used for sorting modes from largest to smallest.
    pub const fn area(&self) -> u64 {
        self.width as u64 * self.height as u64
    }

    /// Human-readable mode label, e.g. `"1920×1080 @ 144 Hz (16:9)"`.
    pub fn label(&self) -> String {
        let aspect = self.aspect();
        if self.hz > 0 {
            format!("{}×{} @ {} Hz ({})", self.width, self.height, self.hz, aspect)
        } else {
            format!("{}×{} ({})", self.width, self.height, aspect)
        }
    }
}

impl fmt::Display for DisplayMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label())
    }
}

/// Deduplicates display modes by `(width, height, hz)`, keeping the highest `bpp`
/// for each unique entry, drops zero-dimension modes, and sorts descending by
/// area, width, height, and refresh rate.
pub fn dedupe_modes(modes: &[DisplayMode]) -> Vec<DisplayMode> {
    let mut best: BTreeMap<(u32, u32, u32), DisplayMode> = BTreeMap::new();
    for &mode in modes {
        if mode.width == 0 || mode.height == 0 {
            continue;
        }
        let key = (mode.width, mode.height, mode.hz);
        best.entry(key)
            .and_modify(|existing| {
                if mode.bpp > existing.bpp {
                    *existing = mode;
                }
            })
            .or_insert(mode);
    }

    let mut out: Vec<DisplayMode> = best.into_values().collect();
    out.sort_by(|a, b| {
        b.area()
            .cmp(&a.area())
            .then_with(|| b.width.cmp(&a.width))
            .then_with(|| b.height.cmp(&a.height))
            .then_with(|| b.hz.cmp(&a.hz))
            .then_with(|| b.bpp.cmp(&a.bpp))
    });
    out
}

/// Returns unique `(width, height)` resolutions from `modes`, sorted descending.
pub fn unique_resolutions(modes: &[DisplayMode]) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for m in dedupe_modes(modes) {
        let res = (m.width, m.height);
        if out.last().copied() != Some(res) {
            out.push(res);
        }
    }
    out
}

/// Returns sorted descending refresh rates available for a given `(width, height)`.
pub fn refresh_rates_for(modes: &[DisplayMode], width: u32, height: u32) -> Vec<u32> {
    let mut rates: Vec<u32> = dedupe_modes(modes)
        .into_iter()
        .filter(|m| m.width == width && m.height == height)
        .map(|m| m.hz)
        .collect();
    rates.sort_by(|a, b| b.cmp(a));
    rates.dedup();
    rates
}

/// Computes greatest common divisor using Euclid's algorithm.
const fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// Returns a human-friendly aspect ratio label such as `"16:9"`, `"16:10"`,
/// `"21:9"`, `"32:9"`, `"4:3"`, `"5:4"`, or `"3:2"`.
///
/// Falls back to exact GCD-reduced `"W:H"` for uncommon ratios, or `"—"` if
/// either dimension is zero.
pub fn aspect_label(w: u32, h: u32) -> String {
    if w == 0 || h == 0 {
        return "—".to_string();
    }
    let ratio = w as f64 / h as f64;
    // Match well-known marketing aspect ratios (e.g. 1366×768 -> 16:9, 3440×1440 -> 21:9).
    const KNOWN: &[(f64, &str)] = &[
        (32.0 / 9.0, "32:9"),
        (21.0 / 9.0, "21:9"),
        (16.0 / 9.0, "16:9"),
        (16.0 / 10.0, "16:10"),
        (3.0 / 2.0, "3:2"),
        (4.0 / 3.0, "4:3"),
        (5.0 / 4.0, "5:4"),
        (9.0 / 16.0, "9:16"),
        (10.0 / 16.0, "10:16"),
        (2.0 / 3.0, "2:3"),
        (3.0 / 4.0, "3:4"),
        (1.0, "1:1"),
    ];
    for &(target, label) in KNOWN {
        if (ratio - target).abs() / target <= 0.025 {
            return label.to_string();
        }
    }
    let d = gcd(w, h);
    format!("{}:{}", w / d, h / d)
}

/// Bounding box of the virtual desktop spanning all valid monitors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutBounds {
    pub min_x: i64,
    pub min_y: i64,
    pub max_x: i64,
    pub max_y: i64,
}

impl LayoutBounds {
    pub const fn width(&self) -> i64 {
        self.max_x - self.min_x
    }

    pub const fn height(&self) -> i64 {
        self.max_y - self.min_y
    }
}

/// Computes the union bounding box across all monitors with non-zero dimensions.
pub fn layout_bounds(monitors: &[MonitorRect]) -> Option<LayoutBounds> {
    let mut iter = monitors.iter().filter(|m| m.width > 0 && m.height > 0);
    let first = iter.next()?;
    let mut bounds = LayoutBounds {
        min_x: first.x as i64,
        min_y: first.y as i64,
        max_x: first.right(),
        max_y: first.bottom(),
    };
    for m in iter {
        bounds.min_x = bounds.min_x.min(m.x as i64);
        bounds.min_y = bounds.min_y.min(m.y as i64);
        bounds.max_x = bounds.max_x.max(m.right());
        bounds.max_y = bounds.max_y.max(m.bottom());
    }
    Some(bounds)
}

/// Normalized rectangle positioned inside a preview card (in card-local pixels).
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewMonitor {
    /// Index into the original `monitors` slice passed to `normalize_layout_preview`.
    pub index: usize,
    /// Device name, e.g. `"DISPLAY3"`.
    pub device: String,
    /// Short numeric label, e.g. `"3"`, or fallback 1-based index.
    pub badge: String,
    /// Left offset in preview card coordinates.
    pub x: f32,
    /// Top offset in preview card coordinates.
    pub y: f32,
    /// Width in preview card coordinates.
    pub w: f32,
    /// Height in preview card coordinates.
    pub h: f32,
    /// Refresh rate in Hz.
    pub hz: u32,
    /// Whether this monitor is primary.
    pub primary: bool,
    /// Resolution summary string, e.g. `"1920×1080"`.
    pub resolution: String,
    /// Aspect ratio string, e.g. `"16:9"`.
    pub aspect: String,
}

impl PreviewMonitor {
    /// Right edge inside the preview card.
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    /// Bottom edge inside the preview card.
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// Returns `true` if point `(px, py)` hits this preview tile.
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }
}

/// Scales and centers `monitors` proportionally into a preview box of `(box_w, box_h)`.
///
/// Guarantees:
/// - Handles arbitrary virtual-desktop coordinates (including negative `x`/`y`).
/// - Preserves aspect ratio so `DISPLAY3` and `DISPLAY4` side-by-side render side-by-side
///   cleanly inside the card without clipping or stretching.
/// - Applies subtle card padding and insets touching edges slightly so borders stay crisp.
pub fn normalize_layout_preview(
    monitors: &[MonitorRect],
    box_w: f32,
    box_h: f32,
) -> Vec<PreviewMonitor> {
    if box_w <= 0.0 || box_h <= 0.0 {
        return Vec::new();
    }
    let Some(bounds) = layout_bounds(monitors) else {
        return Vec::new();
    };
    let total_w = bounds.width() as f32;
    let total_h = bounds.height() as f32;
    if total_w <= 0.0 || total_h <= 0.0 {
        return Vec::new();
    }

    let pad = (box_w.min(box_h) * 0.08).clamp(0.0, 12.0);
    let inner_w = (box_w - 2.0 * pad).max(1.0);
    let inner_h = (box_h - 2.0 * pad).max(1.0);

    let scale = (inner_w / total_w).min(inner_h / total_h);
    let scaled_w = total_w * scale;
    let scaled_h = total_h * scale;
    let offset_x = (box_w - scaled_w) * 0.5;
    let offset_y = (box_h - scaled_h) * 0.5;

    let mut out = Vec::with_capacity(monitors.len());
    for (index, m) in monitors.iter().enumerate() {
        if m.width == 0 || m.height == 0 {
            continue;
        }
        let raw_x = offset_x + (m.x as i64 - bounds.min_x) as f32 * scale;
        let raw_y = offset_y + (m.y as i64 - bounds.min_y) as f32 * scale;
        let raw_w = m.width as f32 * scale;
        let raw_h = m.height as f32 * scale;

        // Inset slightly so adjacent monitors (e.g. DISPLAY3 & DISPLAY4) have a crisp seam
        // while never collapsing tiny preview rectangles.
        let seam = (raw_w.min(raw_h) * 0.04).clamp(0.0, 2.0);
        let x = raw_x + seam;
        let y = raw_y + seam;
        let w = (raw_w - 2.0 * seam).max(1.0);
        let h = (raw_h - 2.0 * seam).max(1.0);

        let badge = m
            .display_number()
            .map(|n| n.to_string())
            .unwrap_or_else(|| (index + 1).to_string());

        out.push(PreviewMonitor {
            index,
            device: m.device.clone(),
            badge,
            x,
            y,
            w,
            h,
            hz: m.hz,
            primary: m.primary,
            resolution: m.resolution_label(),
            aspect: m.aspect(),
        });
    }
    out
}

/// Returns the index into `previews` of the monitor under `(px, py)`, if any.
pub fn hit_test_preview(previews: &[PreviewMonitor], px: f32, py: f32) -> Option<usize> {
    previews.iter().find(|p| p.contains(px, py)).map(|p| p.index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aspect_label_common_and_fallback() {
        assert_eq!(aspect_label(1920, 1080), "16:9");
        assert_eq!(aspect_label(1366, 768), "16:9");
        assert_eq!(aspect_label(2560, 1440), "16:9");
        assert_eq!(aspect_label(1920, 1200), "16:10");
        assert_eq!(aspect_label(3440, 1440), "21:9");
        assert_eq!(aspect_label(5120, 1440), "32:9");
        assert_eq!(aspect_label(1024, 768), "4:3");
        assert_eq!(aspect_label(1280, 1024), "5:4");
        assert_eq!(aspect_label(2160, 1440), "3:2");
        assert_eq!(aspect_label(1080, 1920), "9:16");
        assert_eq!(aspect_label(1000, 1000), "1:1");
        assert_eq!(aspect_label(1000, 700), "10:7");
        assert_eq!(aspect_label(0, 1080), "—");
        assert_eq!(aspect_label(1920, 0), "—");
    }

    #[test]
    fn dedupe_modes_keeps_highest_bpp_and_sorts_desc() {
        let modes = [
            DisplayMode::new(1920, 1080, 60, 16),
            DisplayMode::new(1920, 1080, 60, 32),
            DisplayMode::new(1920, 1080, 144, 32),
            DisplayMode::new(2560, 1440, 165, 32),
            DisplayMode::new(1280, 720, 60, 32),
            DisplayMode::new(0, 1080, 60, 32),
        ];
        let deduped = dedupe_modes(&modes);
        assert_eq!(deduped.len(), 4);
        assert_eq!(deduped[0], DisplayMode::new(2560, 1440, 165, 32));
        assert_eq!(deduped[1], DisplayMode::new(1920, 1080, 144, 32));
        assert_eq!(deduped[2], DisplayMode::new(1920, 1080, 60, 32));
        assert_eq!(deduped[3], DisplayMode::new(1280, 720, 60, 32));

        assert_eq!(
            unique_resolutions(&modes),
            vec![(2560, 1440), (1920, 1080), (1280, 720)]
        );
        assert_eq!(refresh_rates_for(&modes, 1920, 1080), vec![144, 60]);
    }

    #[test]
    fn display_mode_formatting() {
        let m = DisplayMode::new(1920, 1080, 144, 32);
        assert_eq!(m.label(), "1920×1080 @ 144 Hz (16:9)");
        assert_eq!(m.to_string(), "1920×1080 @ 144 Hz (16:9)");

        let no_hz = DisplayMode::new(1280, 1024, 0, 32);
        assert_eq!(no_hz.label(), "1280×1024 (5:4)");
    }

    #[test]
    fn normalize_layout_preview_display3_and_display4_side_by_side() {
        let monitors = [
            MonitorRect::new("DISPLAY3", 0, 0, 1920, 1080, 144, true),
            MonitorRect::new("DISPLAY4", 1920, 0, 1920, 1080, 60, false),
        ];
        let previews = normalize_layout_preview(&monitors, 420.0, 160.0);
        assert_eq!(previews.len(), 2);

        let d3 = &previews[0];
        let d4 = &previews[1];
        assert_eq!(d3.device, "DISPLAY3");
        assert_eq!(d3.badge, "3");
        assert!(d3.primary);
        assert_eq!(d3.aspect, "16:9");
        assert_eq!(d4.device, "DISPLAY4");
        assert_eq!(d4.badge, "4");
        assert!(!d4.primary);

        // Strictly side-by-side without overlap, vertically aligned, inside card bounds.
        assert!(d3.right() < d4.x, "DISPLAY3 should sit cleanly left of DISPLAY4");
        assert!((d3.y - d4.y).abs() < 0.01);
        assert!((d3.w - d4.w).abs() < 0.01);
        assert!((d3.h - d4.h).abs() < 0.01);
        assert!(d3.x >= 0.0 && d4.right() <= 420.0);
        assert!(d3.y >= 0.0 && d3.bottom() <= 160.0);

        // Centered horizontally inside the preview card.
        let left_margin = d3.x;
        let right_margin = 420.0 - d4.right();
        assert!((left_margin - right_margin).abs() < 0.5);

        // Hit-testing finds the right monitor index.
        assert_eq!(
            hit_test_preview(&previews, d3.x + d3.w * 0.5, d3.y + d3.h * 0.5),
            Some(0)
        );
        assert_eq!(
            hit_test_preview(&previews, d4.x + d4.w * 0.5, d4.y + d4.h * 0.5),
            Some(1)
        );
        assert_eq!(hit_test_preview(&previews, 1.0, 1.0), None);
    }

    #[test]
    fn normalize_layout_preview_handles_negative_offsets_and_mixed_heights() {
        let monitors = [
            MonitorRect::new("DISPLAY4", -1920, 360, 1920, 1080, 60, false),
            MonitorRect::new("DISPLAY3", 0, 0, 2560, 1440, 165, true),
        ];
        let previews = normalize_layout_preview(&monitors, 400.0, 180.0);
        assert_eq!(previews.len(), 2);

        let d4 = &previews[0];
        let d3 = &previews[1];
        assert!(d4.right() < d3.x);
        assert!(d3.h > d4.h);
        // Bottom-aligned in virtual coordinates (360 + 1080 == 1440).
        assert!((d3.bottom() - d4.bottom()).abs() < 0.01);
        assert!(d4.x >= 0.0 && d3.right() <= 400.0);
        assert!(d3.y >= 0.0 && d3.bottom() <= 180.0);
    }

    #[test]
    fn normalize_layout_preview_empty_and_zero_box() {
        let monitors = [MonitorRect::new("DISPLAY1", 0, 0, 1920, 1080, 60, true)];
        assert!(normalize_layout_preview(&[], 400.0, 200.0).is_empty());
        assert!(normalize_layout_preview(&monitors, 0.0, 200.0).is_empty());
        assert!(normalize_layout_preview(&monitors, 400.0, -10.0).is_empty());

        let zero_mon = [MonitorRect::new("DISPLAY1", 0, 0, 0, 0, 60, true)];
        assert!(normalize_layout_preview(&zero_mon, 400.0, 200.0).is_empty());
        assert!(layout_bounds(&zero_mon).is_none());
    }

    #[test]
    fn monitor_rect_geometry_helpers() {
        let m = MonitorRect::new("DISPLAY3", -100, 0, 1920, 1080, 120, true);
        assert_eq!(m.right(), 1820);
        assert_eq!(m.bottom(), 1080);
        assert_eq!(m.display_number(), Some(3));
        assert_eq!(m.resolution_label(), "1920×1080");
        assert!(m.contains(-100, 0));
        assert!(m.contains(1819, 1079));
        assert!(!m.contains(1820, 0));
        assert!(!m.contains(-101, 0));

        let custom = MonitorRect::new("PROJ", 0, 0, 1280, 720, 60, false);
        assert_eq!(custom.display_number(), None);
    }
}
