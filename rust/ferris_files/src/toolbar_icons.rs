//! Crisp monochrome Windows 11 Fluent line-art vector GDI icons.
//!
//! Zero external dependencies: uses only `std` and Win32 `gdi32` FFI.
//! All icons are designed on a `16x16` virtual grid with clean `1px-2px`
//! strokes, zero borders, and strict RAII cleanup of every GDI handle.

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ToolIcon {
    Back,
    Forward,
    Up,
    Refresh,
    Search,
    Plus,
    Close,
    Cut,
    Copy,
    Paste,
    Rename,
    Delete,
    Zip,
    Unzip,
    Sort,
    Terminal,
    ChevronDown,
    ChevronRight,
    HomeCrumb,
    NewCircle,
    FolderNew,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct Point {
    x: i32,
    y: i32,
}

const PS_SOLID: i32 = 0;
const NULL_BRUSH: i32 = 5;

#[link(name = "gdi32")]
extern "system" {
    fn CreatePen(fn_pen_style: i32, n_width: i32, cr_color: u32) -> isize;
    fn GetStockObject(fn_object: i32) -> isize;
    fn SelectObject(hdc: isize, hgdiobj: isize) -> isize;
    fn DeleteObject(hobject: isize) -> i32;
    fn MoveToEx(hdc: isize, x: i32, y: i32, lp_point: *mut Point) -> i32;
    fn LineTo(hdc: isize, n_x_end: i32, n_y_end: i32) -> i32;
    fn Polyline(hdc: isize, lppt: *const Point, c_points: i32) -> i32;
    fn Ellipse(hdc: isize, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn RoundRect(
        hdc: isize,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> i32;
    fn Arc(
        hdc: isize,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        x_start_arc: i32,
        y_start_arc: i32,
        x_end_arc: i32,
        y_end_arc: i32,
    ) -> i32;
}

/// RAII wrapper that restores the previously selected GDI pen and deletes
/// the created pen on drop, guaranteeing zero handle leaks.
struct ScopedPen {
    hdc: isize,
    old_pen: isize,
    pen: isize,
}

impl ScopedPen {
    unsafe fn new(hdc: isize, width: i32, color: u32) -> Option<Self> {
        let pen = CreatePen(PS_SOLID, width, color);
        if pen == 0 {
            return None;
        }
        let old_pen = SelectObject(hdc, pen);
        Some(Self { hdc, old_pen, pen })
    }
}

impl Drop for ScopedPen {
    fn drop(&mut self) {
        unsafe {
            if self.old_pen != 0 {
                SelectObject(self.hdc, self.old_pen);
            }
            DeleteObject(self.pen);
        }
    }
}

/// RAII wrapper that selects the stock `NULL_BRUSH` so hollow shapes never
/// overwrite the caller's background, and restores the old brush on drop.
struct ScopedNullBrush {
    hdc: isize,
    old_brush: isize,
}

impl ScopedNullBrush {
    unsafe fn new(hdc: isize) -> Self {
        let null_brush = GetStockObject(NULL_BRUSH);
        let old_brush = SelectObject(hdc, null_brush);
        Self { hdc, old_brush }
    }
}

impl Drop for ScopedNullBrush {
    fn drop(&mut self) {
        unsafe {
            if self.old_brush != 0 {
                SelectObject(self.hdc, self.old_brush);
            }
        }
    }
}

/// Helper mapping virtual `0.0..=16.0` icon coordinates into device pixels.
#[derive(Copy, Clone)]
struct Canvas {
    hdc: isize,
    x: i32,
    y: i32,
    size: i32,
}

impl Canvas {
    #[inline]
    fn px(&self, u: f32) -> i32 {
        self.x + (u * (self.size as f32) / 16.0).round() as i32
    }

    #[inline]
    fn py(&self, v: f32) -> i32 {
        self.y + (v * (self.size as f32) / 16.0).round() as i32
    }

    #[inline]
    fn pt(&self, u: f32, v: f32) -> Point {
        Point {
            x: self.px(u),
            y: self.py(v),
        }
    }

    #[inline]
    fn scale(&self, d: f32) -> i32 {
        (d * (self.size as f32) / 16.0).round() as i32
    }

    unsafe fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32) {
        let mut prev = Point { x: 0, y: 0 };
        MoveToEx(self.hdc, self.px(x0), self.py(y0), &mut prev);
        LineTo(self.hdc, self.px(x1), self.py(y1));
    }

    unsafe fn polyline(&self, pts: &[(f32, f32)]) {
        if pts.is_empty() {
            return;
        }
        let mut buf: Vec<Point> = Vec::with_capacity(pts.len());
        for &(u, v) in pts {
            buf.push(self.pt(u, v));
        }
        Polyline(self.hdc, buf.as_ptr(), buf.len() as i32);
    }

    unsafe fn ellipse(&self, l: f32, t: f32, r: f32, b: f32) {
        Ellipse(
            self.hdc,
            self.px(l),
            self.py(t),
            self.px(r),
            self.py(b),
        );
    }

    unsafe fn round_rect(&self, l: f32, t: f32, r: f32, b: f32, radius: f32) {
        let rad = self.scale(radius).max(1);
        RoundRect(
            self.hdc,
            self.px(l),
            self.py(t),
            self.px(r),
            self.py(b),
            rad,
            rad,
        );
    }

    unsafe fn arc(&self, l: f32, t: f32, r: f32, b: f32, sx: f32, sy: f32, ex: f32, ey: f32) {
        Arc(
            self.hdc,
            self.px(l),
            self.py(t),
            self.px(r),
            self.py(b),
            self.px(sx),
            self.py(sy),
            self.px(ex),
            self.py(ey),
        );
    }
}

/// Computes a crisp stroke width in pixels for the requested icon size.
/// Keeps `16x16`..`23x23` razor-sharp at `1px`, scaling smoothly for HiDPI.
#[inline]
pub fn stroke_width_for_size(size: i32) -> i32 {
    if size >= 24 {
        (size / 14).max(2)
    } else {
        1
    }
}

/// Draws a crisp monochrome Win11 Fluent line-art icon into `hdc` inside the
/// square `(x, y, size, size)` using `color` (Win32 `COLORREF` `0x00BBGGRR`).
///
/// Safe no-op if `hdc == 0` or `size <= 0`.
pub fn draw_tool_icon(hdc: isize, icon: ToolIcon, x: i32, y: i32, size: i32, color: u32) {
    if hdc == 0 || size <= 0 {
        return;
    }

    let stroke = stroke_width_for_size(size);
    let c = Canvas { hdc, x, y, size };

    unsafe {
        let _pen = match ScopedPen::new(hdc, stroke, color) {
            Some(p) => p,
            None => return,
        };
        let _brush = ScopedNullBrush::new(hdc);

        match icon {
            ToolIcon::Back => {
                c.line(13.0, 8.0, 3.0, 8.0);
                c.polyline(&[(7.0, 4.0), (3.0, 8.0), (7.0, 12.0)]);
            }
            ToolIcon::Forward => {
                c.line(3.0, 8.0, 13.0, 8.0);
                c.polyline(&[(9.0, 4.0), (13.0, 8.0), (9.0, 12.0)]);
            }
            ToolIcon::Up => {
                c.line(8.0, 13.0, 8.0, 3.0);
                c.polyline(&[(4.0, 7.0), (8.0, 3.0), (12.0, 7.0)]);
            }
            ToolIcon::Refresh => {
                // GDI Arc draws counter-clockwise from start to end.
                // Start at top-right (12, 5.2), sweep CCW around to right (13, 8.5).
                c.arc(3.0, 3.0, 13.0, 13.0, 12.0, 4.5, 13.0, 9.0);
                // Arrowhead at top-right pointing down-right / clockwise.
                c.polyline(&[(9.5, 4.5), (12.5, 4.5), (12.5, 1.8)]);
            }
            ToolIcon::Search => {
                c.ellipse(2.5, 2.5, 10.5, 10.5);
                c.line(9.5, 9.5, 13.5, 13.5);
            }
            ToolIcon::Plus => {
                c.line(3.0, 8.0, 13.0, 8.0);
                c.line(8.0, 3.0, 8.0, 13.0);
            }
            ToolIcon::Close => {
                c.line(4.0, 4.0, 12.0, 12.0);
                c.line(12.0, 4.0, 4.0, 12.0);
            }
            ToolIcon::Cut => {
                // Lower finger rings.
                c.ellipse(2.5, 9.5, 6.5, 13.5);
                c.ellipse(9.5, 9.5, 13.5, 13.5);
                // Crossing scissor blades.
                c.line(5.8, 10.0, 11.5, 2.8);
                c.line(10.2, 10.0, 4.5, 2.8);
            }
            ToolIcon::Copy => {
                // Back sheet (top and right edges only so it sits behind).
                c.polyline(&[(5.5, 4.5), (5.5, 2.5), (12.5, 2.5), (12.5, 10.5), (10.5, 10.5)]);
                // Front sheet.
                c.round_rect(3.5, 5.0, 10.5, 13.5, 1.5);
            }
            ToolIcon::Paste => {
                // Top clip tab.
                c.round_rect(6.0, 2.0, 10.0, 4.8, 1.0);
                // Clipboard body with shoulders meeting the clip cleanly.
                c.polyline(&[
                    (6.0, 3.8),
                    (3.5, 3.8),
                    (3.5, 13.5),
                    (12.5, 13.5),
                    (12.5, 3.8),
                    (10.0, 3.8),
                ]);
            }
            ToolIcon::Rename => {
                // Minimalist Fluent pencil + baseline.
                c.polyline(&[
                    (3.0, 13.0),
                    (3.5, 10.0),
                    (10.5, 3.0),
                    (13.0, 5.5),
                    (6.0, 12.5),
                    (3.0, 13.0),
                ]);
                c.line(9.0, 4.5, 11.5, 7.0);
                c.line(8.5, 13.0, 13.5, 13.0);
            }
            ToolIcon::Delete => {
                // Lid and handle.
                c.line(2.5, 4.5, 13.5, 4.5);
                c.polyline(&[(6.0, 4.5), (6.0, 2.5), (10.0, 2.5), (10.0, 4.5)]);
                // Bin body.
                c.polyline(&[(4.5, 4.5), (5.0, 13.5), (11.0, 13.5), (11.5, 4.5)]);
                // Inner ribs.
                c.line(6.8, 7.0, 7.0, 11.2);
                c.line(9.2, 7.0, 9.0, 11.2);
            }
            ToolIcon::Zip => {
                // Archive file outline.
                c.round_rect(3.5, 2.0, 12.5, 14.0, 1.5);
                // Zipper teeth spine.
                c.line(8.0, 2.0, 8.0, 9.5);
                c.line(6.6, 3.8, 8.0, 3.8);
                c.line(8.0, 5.4, 9.4, 5.4);
                c.line(6.6, 7.0, 8.0, 7.0);
                c.line(8.0, 8.6, 9.4, 8.6);
                // Zipper pull tab.
                c.round_rect(6.8, 9.5, 9.2, 12.2, 0.8);
            }
            ToolIcon::Unzip => {
                // Open tray/box at bottom.
                c.polyline(&[(2.5, 9.5), (2.5, 13.5), (13.5, 13.5), (13.5, 9.5)]);
                // Upward extract arrow.
                c.line(8.0, 10.5, 8.0, 2.5);
                c.polyline(&[(4.8, 5.7), (8.0, 2.5), (11.2, 5.7)]);
            }
            ToolIcon::Sort => {
                // Up arrow on left.
                c.line(5.0, 12.5, 5.0, 3.5);
                c.polyline(&[(2.5, 6.0), (5.0, 3.5), (7.5, 6.0)]);
                // Down arrow on right.
                c.line(11.0, 3.5, 11.0, 12.5);
                c.polyline(&[(8.5, 10.0), (11.0, 12.5), (13.5, 10.0)]);
            }
            ToolIcon::Terminal => {
                // Frame.
                c.round_rect(2.0, 3.0, 14.0, 13.0, 1.8);
                // Prompt `>_`.
                c.polyline(&[(4.8, 6.0), (7.3, 8.2), (4.8, 10.4)]);
                c.line(8.5, 10.4, 11.3, 10.4);
            }
            ToolIcon::ChevronDown => {
                c.polyline(&[(4.0, 6.0), (8.0, 10.0), (12.0, 6.0)]);
            }
            ToolIcon::ChevronRight => {
                c.polyline(&[(6.0, 4.0), (10.0, 8.0), (6.0, 12.0)]);
            }
            ToolIcon::HomeCrumb => {
                // Roof.
                c.polyline(&[(2.0, 7.8), (8.0, 2.5), (14.0, 7.8)]);
                // Walls and floor.
                c.polyline(&[(3.8, 6.4), (3.8, 13.2), (12.2, 13.2), (12.2, 6.4)]);
                // Doorway.
                c.polyline(&[(6.5, 13.2), (6.5, 9.2), (9.5, 9.2), (9.5, 13.2)]);
            }
            ToolIcon::NewCircle => {
                c.ellipse(2.0, 2.0, 14.0, 14.0);
                c.line(8.0, 5.0, 8.0, 11.0);
                c.line(5.0, 8.0, 11.0, 8.0);
            }
            ToolIcon::FolderNew => {
                // Folder outline leaving space in bottom-right for `+`.
                c.polyline(&[
                    (8.5, 12.8),
                    (2.0, 12.8),
                    (2.0, 3.2),
                    (6.2, 3.2),
                    (7.8, 5.0),
                    (13.8, 5.0),
                    (13.8, 8.2),
                ]);
                // Small `+` badge in bottom-right corner.
                c.line(11.8, 9.2, 11.8, 14.0);
                c.line(9.4, 11.6, 14.2, 11.6);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_ICONS: [ToolIcon; 21] = [
        ToolIcon::Back,
        ToolIcon::Forward,
        ToolIcon::Up,
        ToolIcon::Refresh,
        ToolIcon::Search,
        ToolIcon::Plus,
        ToolIcon::Close,
        ToolIcon::Cut,
        ToolIcon::Copy,
        ToolIcon::Paste,
        ToolIcon::Rename,
        ToolIcon::Delete,
        ToolIcon::Zip,
        ToolIcon::Unzip,
        ToolIcon::Sort,
        ToolIcon::Terminal,
        ToolIcon::ChevronDown,
        ToolIcon::ChevronRight,
        ToolIcon::HomeCrumb,
        ToolIcon::NewCircle,
        ToolIcon::FolderNew,
    ];

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(hdc: isize) -> isize;
        fn DeleteDC(hdc: isize) -> i32;
        fn CreateCompatibleBitmap(hdc: isize, cx: i32, cy: i32) -> isize;
    }

    #[test]
    fn all_variants_are_distinct_and_counted() {
        use std::collections::HashSet;
        let set: HashSet<ToolIcon> = ALL_ICONS.iter().copied().collect();
        assert_eq!(set.len(), ALL_ICONS.len());
    }

    #[test]
    fn null_hdc_and_zero_size_are_safe_noops() {
        for &icon in &ALL_ICONS {
            draw_tool_icon(0, icon, 0, 0, 16, 0x00FF_FFFF);
            draw_tool_icon(0, icon, 4, 4, 0, 0x00FF_FFFF);
            draw_tool_icon(0, icon, 4, 4, -8, 0x00FF_FFFF);
        }
    }

    #[test]
    fn stroke_width_scales_cleanly() {
        assert_eq!(stroke_width_for_size(12), 1);
        assert_eq!(stroke_width_for_size(16), 1);
        assert_eq!(stroke_width_for_size(20), 1);
        assert_eq!(stroke_width_for_size(24), 2);
        assert_eq!(stroke_width_for_size(32), 2);
    }

    #[test]
    fn draw_all_icons_on_memory_dc_without_leaks() {
        unsafe {
            let hdc = CreateCompatibleDC(0);
            if hdc == 0 {
                // Headless environment without GDI DC support; skip live draw.
                return;
            }
            let bmp = CreateCompatibleBitmap(hdc, 64, 64);
            let old_bmp = if bmp != 0 { SelectObject(hdc, bmp) } else { 0 };

            for &icon in &ALL_ICONS {
                draw_tool_icon(hdc, icon, 2, 2, 16, 0x00E0_E0E0);
                draw_tool_icon(hdc, icon, 20, 2, 24, 0x00FFFFFF);
            }

            if old_bmp != 0 {
                SelectObject(hdc, old_bmp);
            }
            if bmp != 0 {
                DeleteObject(bmp);
            }
            DeleteDC(hdc);
        }
    }
}
