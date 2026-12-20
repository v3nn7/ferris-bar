//! Distinct, colorful Win11-style vector GDI icons for the `ferris-files` sidebar.
//!
//! Zero external crates: uses only `std` and Win32 `gdi32` FFI (edition 2021).
//! Every temporary GDI pen and brush is restored and deleted via RAII guards.

#![allow(dead_code)]

use std::ffi::c_void;

// Win32 GDI constants
const PS_SOLID: i32 = 0;
const NULL_PEN: i32 = 8;
const NULL_BRUSH: i32 = 5;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct POINT {
    x: i32,
    y: i32,
}

#[link(name = "gdi32")]
extern "system" {
    fn CreatePen(i_style: i32, c_width: i32, color: u32) -> *mut c_void;
    fn CreateSolidBrush(color: u32) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, h: *mut c_void) -> *mut c_void;
    fn DeleteObject(ho: *mut c_void) -> i32;
    fn GetStockObject(i: i32) -> *mut c_void;
    fn RoundRect(
        hdc: *mut c_void,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> i32;
    fn Rectangle(hdc: *mut c_void, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn Ellipse(hdc: *mut c_void, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn Polygon(hdc: *mut c_void, apt: *const POINT, cpt: i32) -> i32;
    fn MoveToEx(hdc: *mut c_void, x: i32, y: i32, lppt: *mut POINT) -> i32;
    fn LineTo(hdc: *mut c_void, x: i32, y: i32) -> i32;
}

/// Converts 8-bit RGB channels to a Win32 `COLORREF` (`0x00BBGGRR`).
#[inline]
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

/// Icon variants for sidebar places, drives, and folders.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SidebarIconKind {
    Home,
    Desktop,
    Downloads,
    Documents,
    Pictures,
    Music,
    Videos,
    FerrisBar,
    Drive,
    Folder,
}

/// Maps a sidebar display label (Polish or English, case-insensitive) to its icon kind.
pub fn kind_from_label(label: &str) -> SidebarIconKind {
    let trimmed = label.trim();
    let lower = trimmed.to_lowercase();

    match lower.as_str() {
        "home" | "start" | "strona główna" | "główna" => SidebarIconKind::Home,
        "desktop" | "pulpit" => SidebarIconKind::Desktop,
        "downloads" | "pobrane" => SidebarIconKind::Downloads,
        "documents" | "dokumenty" => SidebarIconKind::Documents,
        "pictures" | "obrazy" | "zdjęcia" => SidebarIconKind::Pictures,
        "music" | "muzyka" => SidebarIconKind::Music,
        "videos" | "wideo" | "filmy" => SidebarIconKind::Videos,
        "ferrisbar" | "ferris-bar" | "ferris bar" => SidebarIconKind::FerrisBar,
        _ if is_drive_label(&lower) => SidebarIconKind::Drive,
        _ => SidebarIconKind::Folder,
    }
}

fn is_drive_label(lower: &str) -> bool {
    if lower.starts_with("dysk") || lower.starts_with("drive") {
        return true;
    }
    if lower.contains(":)") || lower.contains(":\\") || lower.contains(":/") {
        return true;
    }
    let bytes = lower.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// RAII guard for a temporarily selected GDI brush.
struct BrushGuard {
    hdc: *mut c_void,
    old: *mut c_void,
    owned: *mut c_void,
}

impl BrushGuard {
    unsafe fn solid(hdc: *mut c_void, color: u32) -> Self {
        let owned = CreateSolidBrush(color);
        let old = if !owned.is_null() {
            SelectObject(hdc, owned)
        } else {
            std::ptr::null_mut()
        };
        Self { hdc, old, owned }
    }

    unsafe fn null(hdc: *mut c_void) -> Self {
        let stock = GetStockObject(NULL_BRUSH);
        let old = SelectObject(hdc, stock);
        Self {
            hdc,
            old,
            owned: std::ptr::null_mut(),
        }
    }
}

impl Drop for BrushGuard {
    fn drop(&mut self) {
        unsafe {
            if !self.old.is_null() {
                SelectObject(self.hdc, self.old);
            }
            if !self.owned.is_null() {
                DeleteObject(self.owned);
            }
        }
    }
}

/// RAII guard for a temporarily selected GDI pen.
struct PenGuard {
    hdc: *mut c_void,
    old: *mut c_void,
    owned: *mut c_void,
}

impl PenGuard {
    unsafe fn solid(hdc: *mut c_void, color: u32, width: i32) -> Self {
        let owned = CreatePen(PS_SOLID, width.max(1), color);
        let old = if !owned.is_null() {
            SelectObject(hdc, owned)
        } else {
            std::ptr::null_mut()
        };
        Self { hdc, old, owned }
    }

    unsafe fn null(hdc: *mut c_void) -> Self {
        let stock = GetStockObject(NULL_PEN);
        let old = SelectObject(hdc, stock);
        Self {
            hdc,
            old,
            owned: std::ptr::null_mut(),
        }
    }
}

impl Drop for PenGuard {
    fn drop(&mut self) {
        unsafe {
            if !self.old.is_null() {
                SelectObject(self.hdc, self.old);
            }
            if !self.owned.is_null() {
                DeleteObject(self.owned);
            }
        }
    }
}

/// Scales a coordinate from normalized `0..=16` icon space into screen space.
#[inline]
fn sc(base: i32, size: i32, u: f32) -> i32 {
    base + ((u * size as f32) / 16.0).round() as i32
}

/// Scales a length/width from normalized `0..=16` icon space into pixels (at least 1).
#[inline]
fn sl(size: i32, u: f32) -> i32 {
    ((u * size as f32) / 16.0).round().max(1.0) as i32
}

#[derive(Clone, Copy)]
struct IconCanvas {
    hdc: *mut c_void,
    x: i32,
    y: i32,
    size: i32,
}

impl IconCanvas {
    #[inline]
    fn px(&self, u: f32) -> i32 {
        sc(self.x, self.size, u)
    }

    #[inline]
    fn py(&self, v: f32) -> i32 {
        sc(self.y, self.size, v)
    }

    #[inline]
    fn len(&self, u: f32) -> i32 {
        sl(self.size, u)
    }

    unsafe fn fill_rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, fill: u32) {
        let _b = BrushGuard::solid(self.hdc, fill);
        let _p = PenGuard::null(self.hdc);
        Rectangle(self.hdc, self.px(x0), self.py(y0), self.px(x1), self.py(y1));
    }

    unsafe fn round_rect(
        &self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        radius: f32,
        fill: u32,
        stroke: Option<(u32, f32)>,
    ) {
        let _b = BrushGuard::solid(self.hdc, fill);
        let _p = match stroke {
            Some((col, w)) => PenGuard::solid(self.hdc, col, self.len(w)),
            None => PenGuard::null(self.hdc),
        };
        let d = (self.len(radius) * 2).max(1);
        RoundRect(
            self.hdc,
            self.px(x0),
            self.py(y0),
            self.px(x1),
            self.py(y1),
            d,
            d,
        );
    }

    unsafe fn ellipse(
        &self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        fill: u32,
        stroke: Option<(u32, f32)>,
    ) {
        let _b = BrushGuard::solid(self.hdc, fill);
        let _p = match stroke {
            Some((col, w)) => PenGuard::solid(self.hdc, col, self.len(w)),
            None => PenGuard::null(self.hdc),
        };
        Ellipse(self.hdc, self.px(x0), self.py(y0), self.px(x1), self.py(y1));
    }

    unsafe fn polygon(
        &self,
        pts: &[(f32, f32)],
        fill: u32,
        stroke: Option<(u32, f32)>,
    ) {
        let mut gdi_pts = Vec::with_capacity(pts.len());
        for &(u, v) in pts {
            gdi_pts.push(POINT {
                x: self.px(u),
                y: self.py(v),
            });
        }
        let _b = BrushGuard::solid(self.hdc, fill);
        let _p = match stroke {
            Some((col, w)) => PenGuard::solid(self.hdc, col, self.len(w)),
            None => PenGuard::null(self.hdc),
        };
        Polygon(self.hdc, gdi_pts.as_ptr(), gdi_pts.len() as i32);
    }

    unsafe fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, color: u32, width: f32) {
        let _b = BrushGuard::null(self.hdc);
        let _p = PenGuard::solid(self.hdc, color, self.len(width));
        MoveToEx(self.hdc, self.px(x0), self.py(y0), std::ptr::null_mut());
        LineTo(self.hdc, self.px(x1), self.py(y1));
    }
}

/// Draws a distinct, colorful Win11-style vector icon at `(x, y)` scaled to `size x size`.
///
/// Safe no-op if `hdc == 0` or `size <= 0`.
pub fn draw_sidebar_icon(hdc: isize, kind: SidebarIconKind, x: i32, y: i32, size: i32) {
    if hdc == 0 || size <= 0 {
        return;
    }
    let c = IconCanvas {
        hdc: hdc as *mut c_void,
        x,
        y,
        size,
    };

    unsafe {
        match kind {
            SidebarIconKind::Home => draw_home(c),
            SidebarIconKind::Desktop => draw_desktop(c),
            SidebarIconKind::Downloads => draw_downloads(c),
            SidebarIconKind::Documents => draw_documents(c),
            SidebarIconKind::Pictures => draw_pictures(c),
            SidebarIconKind::Music => draw_music(c),
            SidebarIconKind::Videos => draw_videos(c),
            SidebarIconKind::FerrisBar => draw_ferris_bar(c),
            SidebarIconKind::Drive => draw_drive(c),
            SidebarIconKind::Folder => draw_folder(c),
        }
    }
}

/// Home: warm amber/orange house roof + cream door.
unsafe fn draw_home(c: IconCanvas) {
    // Chimney
    c.fill_rect(10.6, 2.8, 12.6, 6.2, rgb(206, 98, 28));
    // House body
    c.round_rect(
        3.0,
        6.6,
        13.0,
        14.2,
        1.2,
        rgb(244, 192, 92),
        Some((rgb(214, 146, 40), 0.7)),
    );
    // Warm orange roof
    c.polygon(
        &[(1.2, 7.6), (8.0, 1.6), (14.8, 7.6)],
        rgb(235, 122, 34),
        Some((rgb(252, 168, 76), 0.7)),
    );
    // Cream door
    c.round_rect(
        6.4,
        9.4,
        9.6,
        14.2,
        0.9,
        rgb(255, 244, 214),
        Some((rgb(208, 148, 56), 0.6)),
    );
}

/// Desktop: sky-blue monitor screen + dark stand.
unsafe fn draw_desktop(c: IconCanvas) {
    // Stand neck & base
    c.fill_rect(6.8, 10.8, 9.2, 13.0, rgb(76, 86, 100));
    c.round_rect(4.6, 12.4, 11.4, 14.2, 0.8, rgb(104, 116, 132), None);
    // Outer bezel
    c.round_rect(
        1.2,
        2.0,
        14.8,
        11.2,
        1.4,
        rgb(48, 58, 72),
        Some((rgb(108, 126, 148), 0.7)),
    );
    // Sky-blue screen
    c.round_rect(2.4, 3.2, 13.6, 10.0, 0.7, rgb(52, 168, 244), None);
    // Deeper horizon strip inside screen
    c.fill_rect(2.5, 7.4, 13.5, 9.9, rgb(28, 124, 214));
    // Subtle screen highlight line
    c.line(3.6, 4.5, 6.8, 4.5, rgb(156, 224, 255), 0.9);
}

/// Downloads: emerald-green downward arrow into tray.
unsafe fn draw_downloads(c: IconCanvas) {
    // Tray bottom & side lips
    let tray = rgb(36, 184, 124);
    c.round_rect(1.8, 11.8, 14.2, 14.0, 0.9, tray, None);
    c.round_rect(1.8, 9.4, 3.8, 13.8, 0.7, tray, None);
    c.round_rect(12.2, 9.4, 14.2, 13.8, 0.7, tray, None);
    // Arrow shaft
    c.fill_rect(6.2, 1.8, 9.8, 7.4, rgb(58, 216, 150));
    // Arrow head
    c.polygon(
        &[(3.4, 6.6), (12.6, 6.6), (8.0, 11.4)],
        rgb(58, 216, 150),
        Some((rgb(122, 240, 190), 0.6)),
    );
}

/// Documents: clean silver/blue-tinted document sheet with lines.
unsafe fn draw_documents(c: IconCanvas) {
    // Main sheet
    c.round_rect(
        2.8,
        1.4,
        13.2,
        14.6,
        1.2,
        rgb(220, 232, 246),
        Some((rgb(120, 152, 192), 0.7)),
    );
    // Folded top-right corner accent
    c.polygon(
        &[(9.4, 1.6), (13.0, 5.2), (9.4, 5.2)],
        rgb(164, 190, 222),
        None,
    );
    // Text lines
    let line_col = rgb(74, 126, 196);
    c.line(4.8, 6.8, 11.0, 6.8, line_col, 1.1);
    c.line(4.8, 9.4, 11.0, 9.4, line_col, 1.1);
    c.line(4.8, 12.0, 8.8, 12.0, line_col, 1.1);
}

/// Pictures: cyan/blue landscape frame with sun & mountain.
unsafe fn draw_pictures(c: IconCanvas) {
    // Cyan sky frame
    c.round_rect(
        1.4,
        2.4,
        14.6,
        13.6,
        1.4,
        rgb(56, 194, 232),
        Some((rgb(132, 226, 248), 0.7)),
    );
    // Sun
    c.ellipse(3.6, 4.2, 7.2, 7.8, rgb(255, 220, 74), None);
    // Back mountain
    c.polygon(
        &[(2.0, 13.0), (6.0, 7.8), (10.2, 13.0)],
        rgb(26, 128, 172),
        None,
    );
    // Front mountain
    c.polygon(
        &[(5.6, 13.0), (10.6, 6.6), (14.2, 13.0)],
        rgb(20, 94, 148),
        None,
    );
}

/// Music: magenta/pink beamed eighth note.
unsafe fn draw_music(c: IconCanvas) {
    let head = rgb(242, 78, 166);
    let stem = rgb(250, 118, 194);
    // Stems
    c.line(5.8, 11.6, 5.8, 3.8, stem, 1.5);
    c.line(12.6, 10.2, 12.6, 2.4, stem, 1.5);
    // Slanted top beam
    c.polygon(
        &[(5.1, 3.4), (13.3, 1.8), (13.3, 4.3), (5.1, 5.9)],
        rgb(255, 134, 206),
        None,
    );
    // Note heads
    c.ellipse(2.0, 10.4, 6.6, 14.0, head, None);
    c.ellipse(8.8, 9.0, 13.4, 12.6, head, None);
}

/// Videos: purple rounded film/clapper icon with play triangle.
unsafe fn draw_videos(c: IconCanvas) {
    // Film body
    c.round_rect(
        1.4,
        2.6,
        14.6,
        13.4,
        1.6,
        rgb(142, 84, 232),
        Some((rgb(186, 144, 250), 0.7)),
    );
    // Clapper header band
    c.round_rect(1.6, 2.8, 14.4, 5.8, 1.0, rgb(104, 54, 186), None);
    // Clapper diagonal stripes
    let stripe = rgb(216, 192, 255);
    c.line(4.4, 5.4, 5.8, 3.2, stripe, 1.0);
    c.line(8.2, 5.4, 9.6, 3.2, stripe, 1.0);
    c.line(12.0, 5.4, 13.4, 3.2, stripe, 1.0);
    // Centered play triangle
    c.polygon(
        &[(6.4, 7.0), (6.4, 12.0), (11.2, 9.5)],
        rgb(248, 244, 255),
        None,
    );
}

/// FerrisBar: sleek dark mini taskbar with tiny orange crab dot.
unsafe fn draw_ferris_bar(c: IconCanvas) {
    // Sleek dark taskbar pill
    c.round_rect(
        1.0,
        4.2,
        15.0,
        11.8,
        1.6,
        rgb(28, 30, 38),
        Some((rgb(98, 108, 126), 0.8)),
    );
    // Subtle taskbar workspace pills
    c.round_rect(7.0, 6.8, 9.8, 9.2, 0.7, rgb(88, 98, 118), None);
    c.round_rect(10.8, 6.8, 13.6, 9.2, 0.7, rgb(66, 74, 92), None);
    // Tiny orange Ferris crab dot + warm highlight
    c.ellipse(2.8, 6.0, 6.2, 9.4, rgb(244, 102, 44), None);
    c.ellipse(3.8, 6.8, 4.9, 7.9, rgb(255, 170, 98), None);
}

/// Drive: crisp gray metallic SSD/drive enclosure with tiny green LED.
unsafe fn draw_drive(c: IconCanvas) {
    // Top metallic angled shell
    c.polygon(
        &[(3.0, 3.8), (13.0, 3.8), (14.4, 8.6), (1.6, 8.6)],
        rgb(178, 186, 198),
        Some((rgb(122, 130, 144), 0.7)),
    );
    // Front bezel
    c.round_rect(
        1.6,
        8.2,
        14.4,
        13.0,
        1.1,
        rgb(104, 112, 126),
        Some((rgb(156, 166, 180), 0.7)),
    );
    // Front bay slot
    c.line(3.0, 10.6, 9.6, 10.6, rgb(52, 58, 68), 1.0);
    // Tiny green status LED
    c.ellipse(11.0, 9.6, 13.0, 11.6, rgb(68, 224, 124), None);
}

/// Folder: refined two-tone Win11 amber folder (soft back flap + front lip).
unsafe fn draw_folder(c: IconCanvas) {
    // Back flap with tab
    c.polygon(
        &[
            (1.4, 3.2),
            (6.4, 3.2),
            (7.8, 4.8),
            (14.6, 4.8),
            (14.6, 13.0),
            (1.4, 13.0),
        ],
        rgb(220, 152, 34),
        Some((rgb(198, 130, 24), 0.6)),
    );
    // Front lip
    c.round_rect(
        1.4,
        5.8,
        14.6,
        13.4,
        1.2,
        rgb(252, 200, 76),
        Some((rgb(232, 168, 40), 0.6)),
    );
    // Top rim highlight
    c.line(2.4, 6.4, 13.6, 6.4, rgb(255, 226, 132), 0.8);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_english_place_labels() {
        assert_eq!(kind_from_label("Home"), SidebarIconKind::Home);
        assert_eq!(kind_from_label("Desktop"), SidebarIconKind::Desktop);
        assert_eq!(kind_from_label("Downloads"), SidebarIconKind::Downloads);
        assert_eq!(kind_from_label("Documents"), SidebarIconKind::Documents);
        assert_eq!(kind_from_label("Pictures"), SidebarIconKind::Pictures);
        assert_eq!(kind_from_label("Music"), SidebarIconKind::Music);
        assert_eq!(kind_from_label("Videos"), SidebarIconKind::Videos);
        assert_eq!(kind_from_label("FerrisBar"), SidebarIconKind::FerrisBar);
    }

    #[test]
    fn maps_polish_place_labels_case_insensitive() {
        assert_eq!(kind_from_label("  pulpit "), SidebarIconKind::Desktop);
        assert_eq!(kind_from_label("Pobrane"), SidebarIconKind::Downloads);
        assert_eq!(kind_from_label("DOKUMENTY"), SidebarIconKind::Documents);
        assert_eq!(kind_from_label("Obrazy"), SidebarIconKind::Pictures);
        assert_eq!(kind_from_label("Muzyka"), SidebarIconKind::Music);
        assert_eq!(kind_from_label("Wideo"), SidebarIconKind::Videos);
        assert_eq!(kind_from_label("ferris-bar"), SidebarIconKind::FerrisBar);
    }

    #[test]
    fn maps_drive_labels() {
        assert_eq!(
            kind_from_label("Dysk lokalny (C:)"),
            SidebarIconKind::Drive
        );
        assert_eq!(kind_from_label("Windows (C:)"), SidebarIconKind::Drive);
        assert_eq!(kind_from_label("D:\\"), SidebarIconKind::Drive);
        assert_eq!(kind_from_label("E:"), SidebarIconKind::Drive);
        assert_eq!(kind_from_label("Drive F"), SidebarIconKind::Drive);
    }

    #[test]
    fn unknown_labels_default_to_folder() {
        assert_eq!(kind_from_label("Projects"), SidebarIconKind::Folder);
        assert_eq!(kind_from_label("Scratch"), SidebarIconKind::Folder);
        assert_eq!(kind_from_label(""), SidebarIconKind::Folder);
    }

    #[test]
    fn draw_sidebar_icon_handles_invalid_args_safely() {
        draw_sidebar_icon(0, SidebarIconKind::Home, 0, 0, 16);
        draw_sidebar_icon(1, SidebarIconKind::Folder, 0, 0, 0);
        draw_sidebar_icon(1, SidebarIconKind::Drive, 0, 0, -4);
    }
}
