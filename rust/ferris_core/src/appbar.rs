//! Win32 AppBar registration, positioning, and geometry helpers.
//!
//! Pure-Rust port of `FerrisAppBarApi.cs`. Zero external crates: uses only
//! `std` and direct Win32 `shell32` / `user32` / `gdi32` FFI on Windows.

use std::fmt;

/// Default Windows logical DPI (100% scaling).
pub const DEFAULT_DPI: u32 = 96;

/// `ABN_*` notification codes delivered as `wParam` of the callback message.
pub const ABN_STATECHANGE: i32 = 0;
pub const ABN_POSCHANGED: i32 = 1;
pub const ABN_FULLSCREENAPP: i32 = 2;
pub const ABN_WINDOWARRANGE: i32 = 3;

/// `ABS_*` state bits returned by [`get_taskbar_state`].
pub const ABS_AUTOHIDE: i32 = 0x1;
pub const ABS_ALWAYSONTOP: i32 = 0x2;

/// `ABM_*` message constants for `SHAppBarMessage`.
#[cfg(windows)]
const ABM_NEW: u32 = 0x00;
#[cfg(windows)]
const ABM_REMOVE: u32 = 0x01;
#[cfg(windows)]
const ABM_QUERYPOS: u32 = 0x02;
#[cfg(windows)]
const ABM_SETPOS: u32 = 0x03;
#[cfg(windows)]
const ABM_GETSTATE: u32 = 0x04;
#[cfg(windows)]
const ABM_GETTASKBARPOS: u32 = 0x05;
#[cfg(windows)]
const ABM_ACTIVATE: u32 = 0x06;
#[cfg(windows)]
const ABM_WINDOWPOSCHANGED: u32 = 0x09;

/// Default callback window message name when none is supplied.
#[cfg(windows)]
const DEFAULT_CALLBACK_MSG_NAME: &str = "FerrisShell.AppBarCallback";

/// Screen edge an AppBar docks to (values match Win32 `ABE_*` constants).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppBarEdge {
    Left = 0,
    Top = 1,
    Right = 2,
    Bottom = 3,
}

impl AppBarEdge {
    /// Converts a raw Win32 `ABE_*` edge value into an [`AppBarEdge`].
    #[inline]
    pub fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Left),
            1 => Some(Self::Top),
            2 => Some(Self::Right),
            3 => Some(Self::Bottom),
            _ => None,
        }
    }
}

/// Plain screen rectangle in physical pixels (layout-compatible with Win32 `RECT`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AppBarRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl AppBarRect {
    /// Constructs a rectangle from edge coordinates.
    #[inline]
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Constructs a rectangle from origin and dimensions using saturating addition.
    #[inline]
    pub const fn from_xywh(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            left: x,
            top: y,
            right: x.saturating_add(width),
            bottom: y.saturating_add(height),
        }
    }

    /// Width in pixels (`right - left`, saturating).
    #[inline]
    pub const fn width(self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    /// Height in pixels (`bottom - top`, saturating).
    #[inline]
    pub const fn height(self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }

    /// Returns `true` if either dimension is zero or negative.
    #[inline]
    pub const fn is_empty(self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    /// Returns `(left, top, right, bottom)`.
    #[inline]
    pub const fn to_tuple(self) -> (i32, i32, i32, i32) {
        (self.left, self.top, self.right, self.bottom)
    }
}

impl fmt::Display for AppBarRect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{{{},{},{},{} ({}x{})}}",
            self.left,
            self.top,
            self.right,
            self.bottom,
            self.width(),
            self.height()
        )
    }
}

/// Computes the docked bar rectangle `(left, top, right, bottom)` for a
/// horizontal bar of height `bar_h` on monitor `(mon_l, mon_t, mon_r, mon_b)`.
///
/// When `is_top` is `true` the bar docks to the top edge (`mon_t`); otherwise
/// it docks to the bottom edge (`mon_b`). `bar_h` is clamped to `[0, mon_height]`
/// using saturating arithmetic so extreme coordinates cannot overflow.
#[inline]
pub fn compute_bar_rect(
    mon_l: i32,
    mon_t: i32,
    mon_r: i32,
    mon_b: i32,
    bar_h: i32,
    is_top: bool,
) -> (i32, i32, i32, i32) {
    let mon_h = mon_b.saturating_sub(mon_t).max(0);
    let clamped_h = bar_h.max(0).min(mon_h);
    if is_top {
        (mon_l, mon_t, mon_r, mon_t.saturating_add(clamped_h))
    } else {
        (mon_l, mon_b.saturating_sub(clamped_h), mon_r, mon_b)
    }
}

/// Adjusts `rect` to span `thickness` pixels along `edge`.
#[inline]
pub fn apply_edge(mut rect: AppBarRect, edge: AppBarEdge, thickness: i32) -> AppBarRect {
    let t = thickness.max(0);
    match edge {
        AppBarEdge::Left => rect.right = rect.left.saturating_add(t),
        AppBarEdge::Right => rect.left = rect.right.saturating_sub(t),
        AppBarEdge::Bottom => rect.top = rect.bottom.saturating_sub(t),
        AppBarEdge::Top => rect.bottom = rect.top.saturating_add(t),
    }
    rect
}

/// Scales a 96-DPI logical value to `dpi` (rounded away from zero).
#[inline]
pub fn scale_dpi(logical: i32, dpi: u32) -> i32 {
    let d = if dpi == 0 { DEFAULT_DPI } else { dpi };
    ((logical as f64) * (d as f64) / (DEFAULT_DPI as f64)).round() as i32
}

/// Converts a physical value at `dpi` back to 96-DPI logical units (rounded away from zero).
#[inline]
pub fn unscale_dpi(physical: i32, dpi: u32) -> i32 {
    let d = if dpi == 0 { DEFAULT_DPI } else { dpi };
    ((physical as f64) * (DEFAULT_DPI as f64) / (d as f64)).round() as i32
}

#[cfg(windows)]
mod ffi {
    use super::AppBarRect;
    use std::mem;

    pub type Hwnd = isize;
    pub type Hmonitor = isize;
    pub type Hdc = isize;

    pub const SPI_GETWORKAREA: u32 = 0x0030;
    pub const MONITOR_DEFAULTTOPRIMARY: u32 = 1;
    pub const MONITOR_DEFAULTTONEAREST: u32 = 2;
    pub const LOGPIXELSX: i32 = 88;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct AppBarData {
        pub cb_size: u32,
        pub h_wnd: Hwnd,
        pub u_callback_message: u32,
        pub u_edge: u32,
        pub rc: AppBarRect,
        pub l_param: isize,
    }

    impl AppBarData {
        pub fn new(hwnd: Hwnd) -> Self {
            Self {
                cb_size: mem::size_of::<Self>() as u32,
                h_wnd: hwnd,
                u_callback_message: 0,
                u_edge: 0,
                rc: AppBarRect::default(),
                l_param: 0,
            }
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct MonitorInfo {
        pub cb_size: u32,
        pub rc_monitor: AppBarRect,
        pub rc_work: AppBarRect,
        pub dw_flags: u32,
    }

    #[link(name = "shell32")]
    extern "system" {
        pub fn SHAppBarMessage(dw_message: u32, p_data: *mut AppBarData) -> usize;
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn IsWindow(h_wnd: Hwnd) -> i32;
        pub fn RegisterWindowMessageW(lp_string: *const u16) -> u32;
        pub fn SystemParametersInfoW(
            ui_action: u32,
            ui_param: u32,
            pv_param: *mut AppBarRect,
            f_win_ini: u32,
        ) -> i32;
        pub fn MonitorFromWindow(hwnd: Hwnd, dw_flags: u32) -> Hmonitor;
        pub fn GetMonitorInfoW(hmonitor: Hmonitor, lpmi: *mut MonitorInfo) -> i32;
        pub fn GetDC(h_wnd: Hwnd) -> Hdc;
        pub fn ReleaseDC(h_wnd: Hwnd, h_dc: Hdc) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        pub fn GetDeviceCaps(hdc: Hdc, index: i32) -> i32;
    }
}

#[cfg(windows)]
fn valid_window(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    // SAFETY: IsWindow accepts any integer handle and does not dereference Rust memory.
    unsafe { ffi::IsWindow(hwnd) != 0 }
}

#[cfg(windows)]
fn send_appbar_message(msg: u32, data: &mut ffi::AppBarData) -> usize {
    // SAFETY: `data` is a properly initialized `AppBarData` with `cb_size` set to its exact size.
    unsafe { ffi::SHAppBarMessage(msg, data) }
}

/// Registers (or returns `0` on failure) a unique window message for AppBar callbacks.
pub fn register_callback_message(name: &str) -> u32 {
    #[cfg(windows)]
    {
        let label = if name.is_empty() {
            DEFAULT_CALLBACK_MSG_NAME
        } else {
            name
        };
        let wide: Vec<u16> = label.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: `wide` is a valid null-terminated UTF-16 buffer for the duration of the call.
        unsafe { ffi::RegisterWindowMessageW(wide.as_ptr()) }
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        0
    }
}

/// Sends `ABM_NEW` to register `hwnd` as an AppBar receiving `callback_message`.
pub fn register_appbar(hwnd: isize, callback_message: u32) -> bool {
    #[cfg(windows)]
    {
        if !valid_window(hwnd) {
            return false;
        }
        let mut data = ffi::AppBarData::new(hwnd);
        data.u_callback_message = callback_message;
        send_appbar_message(ABM_NEW, &mut data) != 0
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, callback_message);
        false
    }
}

/// Sends `ABM_REMOVE` to unregister `hwnd` as an AppBar. Safe if never registered.
pub fn remove_appbar(hwnd: isize) -> bool {
    #[cfg(windows)]
    {
        if hwnd == 0 {
            return false;
        }
        let mut data = ffi::AppBarData::new(hwnd);
        let _ = send_appbar_message(ABM_REMOVE, &mut data);
        true
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        false
    }
}

/// Sends `ABM_QUERYPOS`. The shell adjusts `rect` to avoid other AppBars.
pub fn query_appbar_pos(hwnd: isize, edge: AppBarEdge, rect: &mut AppBarRect) -> bool {
    #[cfg(windows)]
    {
        if !valid_window(hwnd) {
            return false;
        }
        let mut data = ffi::AppBarData::new(hwnd);
        data.u_edge = edge as u32;
        data.rc = *rect;
        let _ = send_appbar_message(ABM_QUERYPOS, &mut data);
        *rect = data.rc;
        true
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, edge, rect);
        false
    }
}

/// Sends `ABM_SETPOS` to reserve `rect`; the shell may adjust it (written back to `rect`).
pub fn set_appbar_pos(hwnd: isize, edge: AppBarEdge, rect: &mut AppBarRect) -> bool {
    #[cfg(windows)]
    {
        if !valid_window(hwnd) {
            return false;
        }
        let mut data = ffi::AppBarData::new(hwnd);
        data.u_edge = edge as u32;
        data.rc = *rect;
        let _ = send_appbar_message(ABM_SETPOS, &mut data);
        *rect = data.rc;
        true
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, edge, rect);
        false
    }
}

/// Sends `ABM_ACTIVATE`. Call on `WM_ACTIVATE`.
pub fn activate_appbar(hwnd: isize) -> bool {
    #[cfg(windows)]
    {
        if !valid_window(hwnd) {
            return false;
        }
        let mut data = ffi::AppBarData::new(hwnd);
        let _ = send_appbar_message(ABM_ACTIVATE, &mut data);
        true
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        false
    }
}

/// Sends `ABM_WINDOWPOSCHANGED`. Call on `WM_WINDOWPOSCHANGED`.
pub fn window_pos_changed(hwnd: isize) -> bool {
    #[cfg(windows)]
    {
        if !valid_window(hwnd) {
            return false;
        }
        let mut data = ffi::AppBarData::new(hwnd);
        let _ = send_appbar_message(ABM_WINDOWPOSCHANGED, &mut data);
        true
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        false
    }
}

/// Sends `ABM_GETTASKBARPOS`, returning the primary taskbar rect and edge.
pub fn get_taskbar_pos() -> Option<(AppBarRect, AppBarEdge)> {
    #[cfg(windows)]
    {
        let mut data = ffi::AppBarData::new(0);
        if send_appbar_message(ABM_GETTASKBARPOS, &mut data) == 0 {
            return None;
        }
        let edge = AppBarEdge::from_u32(data.u_edge).unwrap_or(AppBarEdge::Bottom);
        Some((data.rc, edge))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Sends `ABM_GETSTATE`, returning the `ABS_AUTOHIDE` / `ABS_ALWAYSONTOP` bitmask.
pub fn get_taskbar_state() -> i32 {
    #[cfg(windows)]
    {
        let mut data = ffi::AppBarData::new(0);
        (send_appbar_message(ABM_GETSTATE, &mut data) & 0xFFFF_FFFF) as i32
    }
    #[cfg(not(windows))]
    {
        0
    }
}

/// Returns `true` if the Windows taskbar is configured to auto-hide.
pub fn is_taskbar_autohide() -> bool {
    (get_taskbar_state() & ABS_AUTOHIDE) != 0
}

/// Returns `true` if the Windows taskbar is configured always-on-top.
pub fn is_taskbar_always_on_top() -> bool {
    (get_taskbar_state() & ABS_ALWAYSONTOP) != 0
}

/// Returns the primary monitor work area via `SPI_GETWORKAREA`.
pub fn get_primary_work_area() -> Option<AppBarRect> {
    #[cfg(windows)]
    {
        let mut rc = AppBarRect::default();
        // SAFETY: `rc` is a valid writable `AppBarRect` matching Win32 `RECT`.
        let ok = unsafe { ffi::SystemParametersInfoW(ffi::SPI_GETWORKAREA, 0, &mut rc, 0) };
        if ok == 0 {
            None
        } else {
            Some(rc)
        }
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Returns `(monitor_rect, work_rect)` for the monitor nearest to `hwnd`
/// (or the primary monitor when `hwnd` is invalid).
pub fn get_monitor_rects(hwnd: isize) -> Option<(AppBarRect, AppBarRect)> {
    #[cfg(windows)]
    {
        // SAFETY: Win32 monitor query functions operate on stack-allocated structs with exact cbSize.
        unsafe {
            let hmon = if valid_window(hwnd) {
                ffi::MonitorFromWindow(hwnd, ffi::MONITOR_DEFAULTTONEAREST)
            } else {
                ffi::MonitorFromWindow(0, ffi::MONITOR_DEFAULTTOPRIMARY)
            };
            if hmon == 0 {
                return None;
            }
            let mut mi = ffi::MonitorInfo {
                cb_size: std::mem::size_of::<ffi::MonitorInfo>() as u32,
                ..Default::default()
            };
            if ffi::GetMonitorInfoW(hmon, &mut mi) == 0 {
                return None;
            }
            Some((mi.rc_monitor, mi.rc_work))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        None
    }
}

/// Full `ABM_QUERYPOS` / adjust / `ABM_SETPOS` negotiation docking `hwnd` to
/// `edge` of its own monitor with the given `thickness` (physical pixels).
pub fn dock_appbar(hwnd: isize, edge: AppBarEdge, thickness: i32) -> Option<AppBarRect> {
    if thickness <= 0 {
        return None;
    }
    #[cfg(windows)]
    {
        if !valid_window(hwnd) {
            return None;
        }
        let (mon, _work) = get_monitor_rects(hwnd)?;
        let mut rc = apply_edge(mon, edge, thickness);
        if !query_appbar_pos(hwnd, edge, &mut rc) {
            return None;
        }
        rc = apply_edge(rc, edge, thickness);
        if !set_appbar_pos(hwnd, edge, &mut rc) {
            return None;
        }
        Some(rc)
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, edge);
        None
    }
}

/// Returns the system (primary) DPI via `GetDeviceCaps(LOGPIXELSX)`, defaulting to `96`.
pub fn get_system_dpi() -> u32 {
    #[cfg(windows)]
    {
        // SAFETY: DC obtained from `GetDC(0)` is always paired with `ReleaseDC(0, hdc)`.
        unsafe {
            let hdc = ffi::GetDC(0);
            if hdc == 0 {
                return DEFAULT_DPI;
            }
            let v = ffi::GetDeviceCaps(hdc, ffi::LOGPIXELSX);
            let _ = ffi::ReleaseDC(0, hdc);
            if v > 0 {
                v as u32
            } else {
                DEFAULT_DPI
            }
        }
    }
    #[cfg(not(windows))]
    {
        DEFAULT_DPI
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_bar_rect_top_and_bottom_primary() {
        assert_eq!(
            compute_bar_rect(0, 0, 1920, 1080, 36, true),
            (0, 0, 1920, 36)
        );
        assert_eq!(
            compute_bar_rect(0, 0, 1920, 1080, 36, false),
            (0, 1044, 1920, 1080)
        );
    }

    #[test]
    fn compute_bar_rect_negative_secondary_monitor() {
        assert_eq!(
            compute_bar_rect(-1920, -200, 0, 880, 32, true),
            (-1920, -200, 0, -168)
        );
        assert_eq!(
            compute_bar_rect(-1920, -200, 0, 880, 32, false),
            (-1920, 848, 0, 880)
        );
    }

    #[test]
    fn compute_bar_rect_clamps_height_and_handles_extremes() {
        assert_eq!(
            compute_bar_rect(0, 0, 1920, 1080, 0, true),
            (0, 0, 1920, 0)
        );
        assert_eq!(
            compute_bar_rect(0, 0, 1920, 1080, -10, false),
            (0, 1080, 1920, 1080)
        );
        assert_eq!(
            compute_bar_rect(0, 0, 1920, 1080, 5000, true),
            (0, 0, 1920, 1080)
        );
        assert_eq!(
            compute_bar_rect(0, 0, 1920, 1080, 5000, false),
            (0, 0, 1920, 1080)
        );
        // Inverted monitor rect yields zero-height bar without panicking.
        assert_eq!(
            compute_bar_rect(0, 500, 1920, 100, 36, true),
            (0, 500, 1920, 500)
        );
        // Extreme coordinates must not overflow.
        let _ = compute_bar_rect(i32::MIN, i32::MIN, i32::MAX, i32::MAX, i32::MAX, true);
        let _ = compute_bar_rect(i32::MIN, i32::MIN, i32::MAX, i32::MAX, i32::MAX, false);
    }

    #[test]
    fn apply_edge_all_four_edges() {
        let mon = AppBarRect::new(0, 0, 1920, 1080);
        assert_eq!(
            apply_edge(mon, AppBarEdge::Top, 40),
            AppBarRect::new(0, 0, 1920, 40)
        );
        assert_eq!(
            apply_edge(mon, AppBarEdge::Bottom, 40),
            AppBarRect::new(0, 1040, 1920, 1080)
        );
        assert_eq!(
            apply_edge(mon, AppBarEdge::Left, 48),
            AppBarRect::new(0, 0, 48, 1080)
        );
        assert_eq!(
            apply_edge(mon, AppBarEdge::Right, 48),
            AppBarRect::new(1872, 0, 1920, 1080)
        );
        assert_eq!(
            apply_edge(mon, AppBarEdge::Top, -5),
            AppBarRect::new(0, 0, 1920, 0)
        );
    }

    #[test]
    fn appbar_rect_helpers_and_display() {
        let r = AppBarRect::from_xywh(10, 20, 100, 50);
        assert_eq!(r.to_tuple(), (10, 20, 110, 70));
        assert_eq!(r.width(), 100);
        assert_eq!(r.height(), 50);
        assert!(!r.is_empty());
        assert_eq!(r.to_string(), "{10,20,110,70 (100x50)}");

        assert!(AppBarRect::new(10, 20, 10, 50).is_empty());
        assert!(AppBarRect::new(10, 20, 50, 20).is_empty());
        assert!(AppBarRect::new(10, 20, 5, 50).is_empty());
    }

    #[test]
    fn appbar_edge_from_u32() {
        assert_eq!(AppBarEdge::from_u32(0), Some(AppBarEdge::Left));
        assert_eq!(AppBarEdge::from_u32(1), Some(AppBarEdge::Top));
        assert_eq!(AppBarEdge::from_u32(2), Some(AppBarEdge::Right));
        assert_eq!(AppBarEdge::from_u32(3), Some(AppBarEdge::Bottom));
        assert_eq!(AppBarEdge::from_u32(4), None);
    }

    #[test]
    fn dpi_scaling_round_trips() {
        assert_eq!(scale_dpi(100, 0), 100);
        assert_eq!(scale_dpi(100, 96), 100);
        assert_eq!(scale_dpi(100, 144), 150);
        assert_eq!(scale_dpi(36, 120), 45);
        assert_eq!(unscale_dpi(150, 144), 100);
        assert_eq!(unscale_dpi(45, 120), 36);
        assert_eq!(unscale_dpi(100, 0), 100);
    }

    #[test]
    fn invalid_hwnd_calls_fail_safely() {
        assert!(!register_appbar(0, 0));
        assert!(!remove_appbar(0));
        let mut rc = AppBarRect::new(0, 0, 100, 32);
        assert!(!query_appbar_pos(0, AppBarEdge::Top, &mut rc));
        assert!(!set_appbar_pos(0, AppBarEdge::Top, &mut rc));
        assert!(!activate_appbar(0));
        assert!(!window_pos_changed(0));
        assert!(dock_appbar(0, AppBarEdge::Top, 32).is_none());
        assert!(dock_appbar(1234, AppBarEdge::Top, 0).is_none());
    }

    #[test]
    #[cfg(windows)]
    fn appbar_data_layout_and_smoke() {
        assert_eq!(
            std::mem::size_of::<AppBarRect>(),
            16,
            "AppBarRect must match Win32 RECT"
        );
        let expected_cb = if cfg!(target_pointer_width = "64") {
            48
        } else {
            36
        };
        assert_eq!(std::mem::size_of::<ffi::AppBarData>(), expected_cb);
        let _ = get_taskbar_state();
        let _ = get_primary_work_area();
        let _ = get_system_dpi();
    }
}
