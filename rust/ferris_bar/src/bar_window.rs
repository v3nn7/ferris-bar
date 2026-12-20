//! AppBar dock window geometry, DPI scaling, extended window style helpers,
//! and primary/secondary monitor positioning for FerrisBar.
//!
//! Zero external crates: uses `std` plus direct Win32 `user32.dll` / `shell32.dll`
//! FFI on Windows.

#![allow(dead_code)]

use std::cmp::{max, min};

// ---------------------------------------------------------------------------
// Win32 constants
// ---------------------------------------------------------------------------

pub const BASE_DPI: u32 = 96;

// AppBar edges (ABE_*)
pub const ABE_LEFT: u32 = 0;
pub const ABE_TOP: u32 = 1;
pub const ABE_RIGHT: u32 = 2;
pub const ABE_BOTTOM: u32 = 3;

// AppBar messages (ABM_*)
pub const ABM_NEW: u32 = 0x0000_0000;
pub const ABM_REMOVE: u32 = 0x0000_0001;
pub const ABM_QUERYPOS: u32 = 0x0000_0002;
pub const ABM_SETPOS: u32 = 0x0000_0003;
pub const ABM_GETSTATE: u32 = 0x0000_0004;
pub const ABM_GETTASKBARPOS: u32 = 0x0000_0005;
pub const ABM_ACTIVATE: u32 = 0x0000_0006;
pub const ABM_WINDOWPOSCHANGED: u32 = 0x0000_0009;
pub const ABM_SETSTATE: u32 = 0x0000_000A;

// AppBar notifications (ABN_*)
pub const ABN_POSCHANGED: usize = 0x0001;
pub const ABN_FULLSCREENAPP: usize = 0x0002;

// Window styles (WS_*)
pub const WS_POPUP: u32 = 0x8000_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_CLIPCHILDREN: u32 = 0x0200_0000;
pub const WS_CLIPSIBLINGS: u32 = 0x0400_0000;

// Extended window styles (WS_EX_*)
pub const WS_EX_TOPMOST: u32 = 0x0000_0008;
pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
pub const WS_EX_LAYERED: u32 = 0x0008_0000;
pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;

// SetWindowPos flags (SWP_*)
pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SWP_FRAMECHANGED: u32 = 0x0020;
pub const SWP_SHOWWINDOW: u32 = 0x0040;
pub const SWP_HIDEWINDOW: u32 = 0x0080;

// Special HWNDs
pub const HWND_TOPMOST: isize = -1;
pub const HWND_NOTOPMOST: isize = -2;

// GetWindowLong / SetWindowLong indices
pub const GWL_STYLE: i32 = -16;
pub const GWL_EXSTYLE: i32 = -20;

// Window messages / activation return codes
pub const WM_MOUSEACTIVATE: u32 = 0x0021;
pub const WM_DPICHANGED: u32 = 0x02E0;
pub const MA_NOACTIVATE: isize = 3;

// Monitor flags
pub const MONITORINFOF_PRIMARY: u32 = 0x0000_0001;
pub const MONITOR_DEFAULTTONEAREST: u32 = 0x0000_0002;

// ---------------------------------------------------------------------------
// Core geometry types (ABI-compatible with Win32 RECT / POINT / SIZE)
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Size {
    pub cx: i32,
    pub cy: i32,
}

impl Size {
    pub const fn new(cx: i32, cy: i32) -> Self {
        Self { cx, cy }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn from_xywh(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        }
    }

    pub const fn width(&self) -> i32 {
        self.right - self.left
    }

    pub const fn height(&self) -> i32 {
        self.bottom - self.top
    }

    pub const fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    pub const fn contains_point(&self, pt: Point) -> bool {
        pt.x >= self.left && pt.x < self.right && pt.y >= self.top && pt.y < self.bottom
    }

    pub const fn intersects(&self, other: Rect) -> bool {
        !self.is_empty()
            && !other.is_empty()
            && self.left < other.right
            && self.right > other.left
            && self.top < other.bottom
            && self.bottom > other.top
    }

    pub fn offset(&self, dx: i32, dy: i32) -> Self {
        Self {
            left: self.left.saturating_add(dx),
            top: self.top.saturating_add(dy),
            right: self.right.saturating_add(dx),
            bottom: self.bottom.saturating_add(dy),
        }
    }

    pub fn inset(&self, dx: i32, dy: i32) -> Self {
        let left = self.left.saturating_add(dx);
        let top = self.top.saturating_add(dy);
        let right = max(left, self.right.saturating_sub(dx));
        let bottom = max(top, self.bottom.saturating_sub(dy));
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn union(&self, other: Rect) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return *self;
        }
        Self {
            left: min(self.left, other.left),
            top: min(self.top, other.top),
            right: max(self.right, other.right),
            bottom: max(self.bottom, other.bottom),
        }
    }
}

// ---------------------------------------------------------------------------
// Dock edge
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DockEdge {
    Left,
    Top,
    Right,
    #[default]
    Bottom,
}

impl DockEdge {
    pub const fn to_abe(self) -> u32 {
        match self {
            DockEdge::Left => ABE_LEFT,
            DockEdge::Top => ABE_TOP,
            DockEdge::Right => ABE_RIGHT,
            DockEdge::Bottom => ABE_BOTTOM,
        }
    }

    pub const fn from_abe(abe: u32) -> Option<Self> {
        match abe {
            ABE_LEFT => Some(DockEdge::Left),
            ABE_TOP => Some(DockEdge::Top),
            ABE_RIGHT => Some(DockEdge::Right),
            ABE_BOTTOM => Some(DockEdge::Bottom),
            _ => None,
        }
    }

    pub const fn is_horizontal(self) -> bool {
        matches!(self, DockEdge::Top | DockEdge::Bottom)
    }

    pub const fn is_vertical(self) -> bool {
        matches!(self, DockEdge::Left | DockEdge::Right)
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "left" => DockEdge::Left,
            "top" => DockEdge::Top,
            "right" => DockEdge::Right,
            _ => DockEdge::Bottom,
        }
    }
}

// ---------------------------------------------------------------------------
// DPI scaling
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DpiScale {
    dpi: u32,
}

impl Default for DpiScale {
    fn default() -> Self {
        Self { dpi: BASE_DPI }
    }
}

impl DpiScale {
    pub const fn new(dpi: u32) -> Self {
        let clamped = if dpi == 0 { BASE_DPI } else { dpi };
        Self { dpi: clamped }
    }

    pub const fn from_percent(percent: u32) -> Self {
        let pct = if percent == 0 { 100 } else { percent };
        let dpi = (pct * BASE_DPI + 50) / 100;
        Self::new(dpi)
    }

    pub const fn dpi(self) -> u32 {
        self.dpi
    }

    pub fn factor(self) -> f32 {
        self.dpi as f32 / BASE_DPI as f32
    }

    pub fn percent(self) -> u32 {
        ((self.dpi as f64 * 100.0) / BASE_DPI as f64).round() as u32
    }

    pub fn scale_i32(self, logical: i32) -> i32 {
        ((logical as f64 * self.dpi as f64) / BASE_DPI as f64).round() as i32
    }

    pub fn scale_u32(self, logical: u32) -> u32 {
        ((logical as f64 * self.dpi as f64) / BASE_DPI as f64)
            .round()
            .max(0.0) as u32
    }

    pub fn scale_f32(self, logical: f32) -> f32 {
        logical * self.factor()
    }

    pub fn unscale_i32(self, physical: i32) -> i32 {
        ((physical as f64 * BASE_DPI as f64) / self.dpi as f64).round() as i32
    }

    pub fn scale_size(self, logical: Size) -> Size {
        Size {
            cx: self.scale_i32(logical.cx),
            cy: self.scale_i32(logical.cy),
        }
    }

    pub fn scale_rect(self, logical: Rect) -> Rect {
        Rect {
            left: self.scale_i32(logical.left),
            top: self.scale_i32(logical.top),
            right: self.scale_i32(logical.right),
            bottom: self.scale_i32(logical.bottom),
        }
    }
}

pub fn scale_px(logical: i32, dpi: u32) -> i32 {
    DpiScale::new(dpi).scale_i32(logical)
}

pub fn dpi_factor(dpi: u32) -> f32 {
    DpiScale::new(dpi).factor()
}

// ---------------------------------------------------------------------------
// WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE style helpers
// ---------------------------------------------------------------------------

pub const fn dock_window_style(visible: bool) -> u32 {
    let base = WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
    if visible {
        base | WS_VISIBLE
    } else {
        base
    }
}

/// Returns extended styles for a dock/AppBar window, always enforcing
/// `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`.
pub const fn dock_window_ex_style(topmost: bool, layered: bool) -> u32 {
    let mut style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    if topmost {
        style |= WS_EX_TOPMOST;
    }
    if layered {
        style |= WS_EX_LAYERED;
    }
    style
}

/// Ensures `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` are set on an existing style bitmask.
pub const fn ensure_tool_noactivate(ex_style: u32) -> u32 {
    ex_style | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE
}

pub const fn is_toolwindow_style(ex_style: u32) -> bool {
    (ex_style & WS_EX_TOOLWINDOW) != 0
}

pub const fn is_noactivate_style(ex_style: u32) -> bool {
    (ex_style & WS_EX_NOACTIVATE) != 0
}

pub const fn has_tool_noactivate(ex_style: u32) -> bool {
    is_toolwindow_style(ex_style) && is_noactivate_style(ex_style)
}

pub const fn dock_set_window_pos_flags(show: bool) -> u32 {
    let visibility = if show { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
    SWP_NOACTIVATE | visibility
}

// ---------------------------------------------------------------------------
// Monitor positioning & AppBar geometry
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorInfo {
    pub bounds: Rect,
    pub work_area: Rect,
    pub dpi: u32,
    pub is_primary: bool,
    pub device_name: String,
}

impl MonitorInfo {
    pub fn new(bounds: Rect, work_area: Rect, dpi: u32, is_primary: bool, name: &str) -> Self {
        Self {
            bounds,
            work_area,
            dpi: if dpi == 0 { BASE_DPI } else { dpi },
            is_primary,
            device_name: name.to_string(),
        }
    }

    pub fn dpi_scale(&self) -> DpiScale {
        DpiScale::new(self.dpi)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DockPlacementConfig {
    pub edge: DockEdge,
    /// Logical (96-DPI) bar thickness: height for Top/Bottom, width for Left/Right.
    pub logical_thickness: i32,
    /// Horizontal outer inset when `floating` is true (or dock pill margin).
    pub logical_margin_x: i32,
    /// Vertical offset from the docked screen edge when `floating` is true.
    pub logical_margin_edge: i32,
    /// When true, the window floats slightly inset while still reserving edge space.
    pub floating: bool,
    /// Optional logical max width for centered horizontal floating docks.
    pub max_logical_width: Option<i32>,
}

impl Default for DockPlacementConfig {
    fn default() -> Self {
        Self {
            edge: DockEdge::Bottom,
            logical_thickness: 48,
            logical_margin_x: 0,
            logical_margin_edge: 0,
            floating: false,
            max_logical_width: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarGeometry {
    pub window_rect: Rect,
    pub appbar_reserved_rect: Rect,
    pub edge: DockEdge,
    pub dpi: u32,
    pub is_primary: bool,
}

/// Computes the full-edge AppBar strip rectangle for `monitor_bounds`.
pub fn compute_appbar_rect(monitor_bounds: Rect, edge: DockEdge, thickness_px: i32) -> Rect {
    let t = thickness_px.max(1);
    match edge {
        DockEdge::Bottom => {
            let top = max(monitor_bounds.top, monitor_bounds.bottom - t);
            Rect::new(monitor_bounds.left, top, monitor_bounds.right, monitor_bounds.bottom)
        }
        DockEdge::Top => {
            let bottom = min(monitor_bounds.bottom, monitor_bounds.top + t);
            Rect::new(monitor_bounds.left, monitor_bounds.top, monitor_bounds.right, bottom)
        }
        DockEdge::Left => {
            let right = min(monitor_bounds.right, monitor_bounds.left + t);
            Rect::new(monitor_bounds.left, monitor_bounds.top, right, monitor_bounds.bottom)
        }
        DockEdge::Right => {
            let left = max(monitor_bounds.left, monitor_bounds.right - t);
            Rect::new(left, monitor_bounds.top, monitor_bounds.right, monitor_bounds.bottom)
        }
    }
}

/// Computes both the reserved AppBar strip and the actual window rect on `monitor`.
pub fn compute_bar_geometry(monitor: &MonitorInfo, cfg: &DockPlacementConfig) -> BarGeometry {
    let scale = monitor.dpi_scale();
    let thickness = scale.scale_i32(cfg.logical_thickness.max(1));
    let margin_edge = if cfg.floating {
        scale.scale_i32(cfg.logical_margin_edge.max(0))
    } else {
        0
    };
    let margin_x = if cfg.floating {
        scale.scale_i32(cfg.logical_margin_x.max(0))
    } else {
        0
    };

    let reserved_thickness = thickness.saturating_add(margin_edge);
    let appbar_reserved_rect = compute_appbar_rect(monitor.bounds, cfg.edge, reserved_thickness);

    let mut window_rect = match cfg.edge {
        DockEdge::Bottom => {
            let bottom = monitor.bounds.bottom - margin_edge;
            let top = max(monitor.bounds.top, bottom - thickness);
            let mut left = monitor.bounds.left + margin_x;
            let mut right = monitor.bounds.right - margin_x;
            if let Some(max_w) = cfg.max_logical_width {
                let max_px = scale.scale_i32(max_w.max(1));
                let cur_w = right - left;
                if cur_w > max_px {
                    let extra = (cur_w - max_px) / 2;
                    left += extra;
                    right -= cur_w - max_px - extra;
                }
            }
            Rect::new(left, top, max(left, right), bottom)
        }
        DockEdge::Top => {
            let top = monitor.bounds.top + margin_edge;
            let bottom = min(monitor.bounds.bottom, top + thickness);
            let mut left = monitor.bounds.left + margin_x;
            let mut right = monitor.bounds.right - margin_x;
            if let Some(max_w) = cfg.max_logical_width {
                let max_px = scale.scale_i32(max_w.max(1));
                let cur_w = right - left;
                if cur_w > max_px {
                    let extra = (cur_w - max_px) / 2;
                    left += extra;
                    right -= cur_w - max_px - extra;
                }
            }
            Rect::new(left, top, max(left, right), bottom)
        }
        DockEdge::Left => {
            let left = monitor.bounds.left + margin_edge;
            let right = min(monitor.bounds.right, left + thickness);
            let top = monitor.bounds.top + margin_x;
            let bottom = monitor.bounds.bottom - margin_x;
            Rect::new(left, top, right, max(top, bottom))
        }
        DockEdge::Right => {
            let right = monitor.bounds.right - margin_edge;
            let left = max(monitor.bounds.left, right - thickness);
            let top = monitor.bounds.top + margin_x;
            let bottom = monitor.bounds.bottom - margin_x;
            Rect::new(left, top, right, max(top, bottom))
        }
    };

    window_rect = clamp_rect_to_bounds(window_rect, monitor.bounds);

    BarGeometry {
        window_rect,
        appbar_reserved_rect,
        edge: cfg.edge,
        dpi: scale.dpi(),
        is_primary: monitor.is_primary,
    }
}

/// Computes geometry for primary and all secondary monitors.
pub fn compute_all_bar_geometries(
    monitors: &[MonitorInfo],
    primary_cfg: &DockPlacementConfig,
    secondary_cfg: &DockPlacementConfig,
) -> Vec<BarGeometry> {
    monitors
        .iter()
        .map(|m| {
            let cfg = if m.is_primary {
                primary_cfg
            } else {
                secondary_cfg
            };
            compute_bar_geometry(m, cfg)
        })
        .collect()
}

pub fn primary_monitor(monitors: &[MonitorInfo]) -> Option<&MonitorInfo> {
    monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
}

pub fn secondary_monitors(monitors: &[MonitorInfo]) -> Vec<&MonitorInfo> {
    monitors.iter().filter(|m| !m.is_primary).collect()
}

pub fn monitor_at_point(monitors: &[MonitorInfo], pt: Point) -> Option<&MonitorInfo> {
    monitors
        .iter()
        .find(|m| m.bounds.contains_point(pt))
        .or_else(|| primary_monitor(monitors))
}

/// Clamps `rect` so it stays completely inside `bounds` while preserving size where possible.
pub fn clamp_rect_to_bounds(rect: Rect, bounds: Rect) -> Rect {
    let w = min(rect.width().max(0), bounds.width().max(0));
    let h = min(rect.height().max(0), bounds.height().max(0));
    let max_left = bounds.right - w;
    let max_top = bounds.bottom - h;
    let left = rect.left.clamp(bounds.left, max(bounds.left, max_left));
    let top = rect.top.clamp(bounds.top, max(bounds.top, max_top));
    Rect::from_xywh(left, top, w, h)
}

/// Slides `visible_rect` off-screen along `edge`, leaving `peek_px` visible for hover reveal.
pub fn compute_auto_hide_rect(visible_rect: Rect, edge: DockEdge, peek_px: i32) -> Rect {
    let peek = peek_px.max(0);
    match edge {
        DockEdge::Bottom => {
            let shift = (visible_rect.height() - peek).max(0);
            visible_rect.offset(0, shift)
        }
        DockEdge::Top => {
            let shift = (visible_rect.height() - peek).max(0);
            visible_rect.offset(0, -shift)
        }
        DockEdge::Left => {
            let shift = (visible_rect.width() - peek).max(0);
            visible_rect.offset(-shift, 0)
        }
        DockEdge::Right => {
            let shift = (visible_rect.width() - peek).max(0);
            visible_rect.offset(shift, 0)
        }
    }
}

// ---------------------------------------------------------------------------
// Win32 FFI (user32.dll + shell32.dll)
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod ffi {
    use super::*;
    use std::ffi::c_void;
    use std::mem::size_of;

    #[repr(C)]
    pub struct AppBarData {
        pub cb_size: u32,
        pub hwnd: isize,
        pub callback_message: u32,
        pub edge: u32,
        pub rc: Rect,
        pub lparam: isize,
    }

    impl AppBarData {
        pub fn new(hwnd: isize) -> Self {
            Self {
                cb_size: size_of::<Self>() as u32,
                hwnd,
                callback_message: 0,
                edge: ABE_BOTTOM,
                rc: Rect::default(),
                lparam: 0,
            }
        }
    }

    #[repr(C)]
    struct MonitorInfoExW {
        cb_size: u32,
        rc_monitor: Rect,
        rc_work: Rect,
        dw_flags: u32,
        sz_device: [u16; 32],
    }

    impl Default for MonitorInfoExW {
        fn default() -> Self {
            Self {
                cb_size: size_of::<Self>() as u32,
                rc_monitor: Rect::default(),
                rc_work: Rect::default(),
                dw_flags: 0,
                sz_device: [0; 32],
            }
        }
    }

    type MonitorEnumProc = unsafe extern "system" fn(isize, isize, *mut Rect, isize) -> i32;

    #[link(name = "shell32")]
    extern "system" {
        fn SHAppBarMessage(dw_message: u32, p_data: *mut AppBarData) -> usize;
    }

    #[link(name = "user32")]
    extern "system" {
        fn SetWindowPos(
            hwnd: isize,
            hwnd_insert_after: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
        fn GetWindowLongW(hwnd: isize, index: i32) -> i32;
        fn SetWindowLongW(hwnd: isize, index: i32, new_long: i32) -> i32;
        fn GetDpiForWindow(hwnd: isize) -> u32;
        fn GetDpiForSystem() -> u32;
        fn EnumDisplayMonitors(
            hdc: isize,
            lprc_clip: *const Rect,
            lpfn_enum: MonitorEnumProc,
            dw_data: isize,
        ) -> i32;
        fn GetMonitorInfoW(hmonitor: isize, lpmi: *mut c_void) -> i32;
    }

    pub fn appbar_register(hwnd: isize, callback_msg: u32) -> bool {
        if hwnd == 0 {
            return false;
        }
        let mut abd = AppBarData::new(hwnd);
        abd.callback_message = callback_msg;
        unsafe { SHAppBarMessage(ABM_NEW, &mut abd) != 0 }
    }

    pub fn appbar_unregister(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        let mut abd = AppBarData::new(hwnd);
        unsafe {
            let _ = SHAppBarMessage(ABM_REMOVE, &mut abd);
        }
    }

    pub fn appbar_query_and_set_pos(hwnd: isize, edge: DockEdge, desired: Rect) -> Rect {
        if hwnd == 0 {
            return desired;
        }
        let thickness = if edge.is_horizontal() {
            desired.height()
        } else {
            desired.width()
        };
        let mut abd = AppBarData::new(hwnd);
        abd.edge = edge.to_abe();
        abd.rc = desired;
        unsafe {
            let _ = SHAppBarMessage(ABM_QUERYPOS, &mut abd);
            abd.rc = compute_appbar_rect(abd.rc, edge, thickness);
            let _ = SHAppBarMessage(ABM_SETPOS, &mut abd);
        }
        abd.rc
    }

    pub fn appbar_window_pos_changed(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        let mut abd = AppBarData::new(hwnd);
        unsafe {
            let _ = SHAppBarMessage(ABM_WINDOWPOSCHANGED, &mut abd);
        }
    }

    pub fn apply_tool_noactivate(hwnd: isize, topmost: bool, layered: bool) -> bool {
        if hwnd == 0 {
            return false;
        }
        unsafe {
            let current = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            let mut next = ensure_tool_noactivate(current);
            if topmost {
                next |= WS_EX_TOPMOST;
            }
            if layered {
                next |= WS_EX_LAYERED;
            }
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, next as i32);
            let insert_after = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
            SetWindowPos(
                hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            ) != 0
        }
    }

    pub fn move_bar_window(hwnd: isize, rect: Rect, topmost: bool, show: bool) -> bool {
        if hwnd == 0 {
            return false;
        }
        let insert_after = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
        let flags = dock_set_window_pos_flags(show);
        unsafe {
            SetWindowPos(
                hwnd,
                insert_after,
                rect.left,
                rect.top,
                rect.width().max(0),
                rect.height().max(0),
                flags,
            ) != 0
        }
    }

    pub fn get_window_dpi(hwnd: isize) -> u32 {
        unsafe {
            let dpi = if hwnd != 0 {
                GetDpiForWindow(hwnd)
            } else {
                GetDpiForSystem()
            };
            if dpi == 0 {
                BASE_DPI
            } else {
                dpi
            }
        }
    }

    unsafe extern "system" fn enum_monitor_cb(
        hmonitor: isize,
        _hdc: isize,
        _lprc: *mut Rect,
        dw_data: isize,
    ) -> i32 {
        let out = &mut *(dw_data as *mut Vec<MonitorInfo>);
        let mut info = MonitorInfoExW::default();
        if GetMonitorInfoW(hmonitor, (&mut info as *mut MonitorInfoExW).cast()) != 0 {
            let end = info
                .sz_device
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(info.sz_device.len());
            let name = String::from_utf16_lossy(&info.sz_device[..end]);
            let is_primary = (info.dw_flags & MONITORINFOF_PRIMARY) != 0;
            let dpi = get_window_dpi(0);
            out.push(MonitorInfo::new(
                info.rc_monitor,
                info.rc_work,
                dpi,
                is_primary,
                &name,
            ));
        }
        1
    }

    pub fn enumerate_monitors() -> Vec<MonitorInfo> {
        let mut out: Vec<MonitorInfo> = Vec::new();
        unsafe {
            let ptr = (&mut out as *mut Vec<MonitorInfo>) as isize;
            let _ = EnumDisplayMonitors(0, std::ptr::null(), enum_monitor_cb, ptr);
        }
        out
    }
}

#[cfg(windows)]
pub use ffi::{
    appbar_query_and_set_pos, appbar_register, appbar_unregister, appbar_window_pos_changed,
    apply_tool_noactivate, enumerate_monitors, get_window_dpi, move_bar_window,
};

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn primary_1080p(dpi: u32) -> MonitorInfo {
        MonitorInfo::new(
            Rect::new(0, 0, 1920, 1080),
            Rect::new(0, 0, 1920, 1032),
            dpi,
            true,
            r"\\.\DISPLAY1",
        )
    }

    fn secondary_1440p_right(dpi: u32) -> MonitorInfo {
        MonitorInfo::new(
            Rect::new(1920, 0, 4480, 1440),
            Rect::new(1920, 0, 4480, 1440),
            dpi,
            false,
            r"\\.\DISPLAY2",
        )
    }

    #[test]
    fn rect_basics_and_intersections() {
        let r = Rect::from_xywh(10, 20, 100, 40);
        assert_eq!(r.width(), 100);
        assert_eq!(r.height(), 40);
        assert!(!r.is_empty());
        assert!(r.contains_point(Point::new(10, 20)));
        assert!(!r.contains_point(Point::new(110, 20)));
        assert!(r.intersects(Rect::from_xywh(50, 30, 10, 10)));
        assert!(!r.intersects(Rect::from_xywh(200, 200, 10, 10)));

        let u = r.union(Rect::from_xywh(50, 0, 100, 80));
        assert_eq!(u, Rect::new(10, 0, 150, 80));
        assert_eq!(r.inset(5, 5), Rect::new(15, 25, 105, 55));
    }

    #[test]
    fn dock_edge_conversions() {
        for edge in [
            DockEdge::Left,
            DockEdge::Top,
            DockEdge::Right,
            DockEdge::Bottom,
        ] {
            assert_eq!(DockEdge::from_abe(edge.to_abe()), Some(edge));
        }
        assert_eq!(DockEdge::from_abe(99), None);
        assert!(DockEdge::Top.is_horizontal());
        assert!(DockEdge::Bottom.is_horizontal());
        assert!(DockEdge::Left.is_vertical());
        assert!(DockEdge::Right.is_vertical());
        assert_eq!(DockEdge::from_str_lossy(" TOP "), DockEdge::Top);
        assert_eq!(DockEdge::from_str_lossy("unknown"), DockEdge::Bottom);
    }

    #[test]
    fn dpi_scaling_math() {
        assert_eq!(DpiScale::new(0).dpi(), BASE_DPI);
        let s125 = DpiScale::from_percent(125);
        assert_eq!(s125.dpi(), 120);
        assert_eq!(s125.percent(), 125);
        assert_eq!(s125.scale_i32(48), 60);
        assert_eq!(s125.unscale_i32(60), 48);

        let s150 = DpiScale::new(144);
        assert_eq!(s150.scale_i32(48), 72);
        assert_eq!(s150.scale_u32(10), 15);
        assert!((s150.scale_f32(10.0) - 15.0).abs() < 1e-4);
        assert_eq!(
            s150.scale_rect(Rect::from_xywh(10, 20, 100, 40)),
            Rect::from_xywh(15, 30, 150, 60)
        );
        assert_eq!(scale_px(48, 192), 96);
        assert!((dpi_factor(192) - 2.0).abs() < 1e-4);
    }

    #[test]
    fn toolwindow_noactivate_style_helpers() {
        let ex = dock_window_ex_style(true, true);
        assert!(has_tool_noactivate(ex));
        assert!(is_toolwindow_style(ex));
        assert!(is_noactivate_style(ex));
        assert_ne!(ex & WS_EX_TOPMOST, 0);
        assert_ne!(ex & WS_EX_LAYERED, 0);

        let ex_plain = dock_window_ex_style(false, false);
        assert!(has_tool_noactivate(ex_plain));
        assert_eq!(ex_plain & WS_EX_TOPMOST, 0);
        assert_eq!(ex_plain & WS_EX_LAYERED, 0);

        let patched = ensure_tool_noactivate(WS_EX_TOPMOST);
        assert!(has_tool_noactivate(patched));
        assert_ne!(patched & WS_EX_TOPMOST, 0);

        assert_eq!(dock_window_style(true) & WS_VISIBLE, WS_VISIBLE);
        assert_eq!(dock_window_style(false) & WS_VISIBLE, 0);
        assert_eq!(
            dock_set_window_pos_flags(true),
            SWP_NOACTIVATE | SWP_SHOWWINDOW
        );
        assert_eq!(
            dock_set_window_pos_flags(false),
            SWP_NOACTIVATE | SWP_HIDEWINDOW
        );
    }

    #[test]
    fn appbar_rect_all_edges() {
        let bounds = Rect::new(0, 0, 1920, 1080);
        assert_eq!(
            compute_appbar_rect(bounds, DockEdge::Bottom, 48),
            Rect::new(0, 1032, 1920, 1080)
        );
        assert_eq!(
            compute_appbar_rect(bounds, DockEdge::Top, 40),
            Rect::new(0, 0, 1920, 40)
        );
        assert_eq!(
            compute_appbar_rect(bounds, DockEdge::Left, 64),
            Rect::new(0, 0, 64, 1080)
        );
        assert_eq!(
            compute_appbar_rect(bounds, DockEdge::Right, 64),
            Rect::new(1856, 0, 1920, 1080)
        );
    }

    #[test]
    fn primary_and_secondary_positioning_with_dpi() {
        let monitors = vec![primary_1080p(120), secondary_1440p_right(96)];
        let primary_cfg = DockPlacementConfig {
            edge: DockEdge::Bottom,
            logical_thickness: 48,
            floating: true,
            logical_margin_x: 12,
            logical_margin_edge: 8,
            max_logical_width: Some(1200),
        };
        let secondary_cfg = DockPlacementConfig {
            edge: DockEdge::Top,
            logical_thickness: 40,
            floating: false,
            logical_margin_x: 0,
            logical_margin_edge: 0,
            max_logical_width: None,
        };

        let geos = compute_all_bar_geometries(&monitors, &primary_cfg, &secondary_cfg);
        assert_eq!(geos.len(), 2);

        // Primary at 125% DPI (120): thickness 60, margin_edge 10, max_width 1500
        let p = geos[0];
        assert!(p.is_primary);
        assert_eq!(p.appbar_reserved_rect, Rect::new(0, 1010, 1920, 1080));
        assert_eq!(p.window_rect.height(), 60);
        assert_eq!(p.window_rect.width(), 1500);
        assert_eq!(p.window_rect.bottom, 1070);
        assert_eq!(p.window_rect.left, 210);

        // Secondary at 100% DPI (96): top full width at x=1920..4480
        let s = geos[1];
        assert!(!s.is_primary);
        assert_eq!(s.window_rect, Rect::new(1920, 0, 4480, 40));
        assert_eq!(s.appbar_reserved_rect, Rect::new(1920, 0, 4480, 40));
    }

    #[test]
    fn monitor_lookup_and_auto_hide_rect() {
        let monitors = vec![primary_1080p(96), secondary_1440p_right(96)];
        assert!(primary_monitor(&monitors).unwrap().is_primary);
        assert_eq!(secondary_monitors(&monitors).len(), 1);
        assert_eq!(
            monitor_at_point(&monitors, Point::new(2500, 300))
                .unwrap()
                .device_name,
            r"\\.\DISPLAY2"
        );
        // Outside all monitors falls back to primary
        assert!(monitor_at_point(&monitors, Point::new(-500, -500))
            .unwrap()
            .is_primary);

        let bar = Rect::new(0, 1032, 1920, 1080);
        assert_eq!(
            compute_auto_hide_rect(bar, DockEdge::Bottom, 2),
            Rect::new(0, 1078, 1920, 1126)
        );
        let top_bar = Rect::new(0, 0, 1920, 48);
        assert_eq!(
            compute_auto_hide_rect(top_bar, DockEdge::Top, 2),
            Rect::new(0, -46, 1920, 2)
        );
    }

    #[test]
    fn clamp_rect_keeps_window_on_monitor() {
        let bounds = Rect::new(0, 0, 1920, 1080);
        assert_eq!(
            clamp_rect_to_bounds(Rect::from_xywh(-20, 1050, 200, 50), bounds),
            Rect::from_xywh(0, 1030, 200, 50)
        );
        assert_eq!(
            clamp_rect_to_bounds(Rect::from_xywh(0, 0, 3000, 2000), bounds),
            bounds
        );
    }
}
