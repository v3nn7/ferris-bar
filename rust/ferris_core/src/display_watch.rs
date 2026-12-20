//! Multi-monitor snapshot and configuration diff detector.
//!
//! Pure-Rust port of `FerrisDisplayWatcher.cs` monitor enumeration and change
//! detection. Zero external crates: uses only `std` and direct Win32 `user32`
//! FFI on Windows.

/// Default debounce window in milliseconds, matching `FerrisDisplayWatcher.DefaultDebounceMs`.
pub const DEFAULT_DEBOUNCE_MS: u32 = 300;

/// Win32 `CCHDEVICENAME` length in UTF-16 code units.
#[cfg(any(windows, test))]
const CCHDEVICENAME: usize = 32;

/// Immutable snapshot of a single connected display monitor.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonitorSnap {
    /// Device name (for example `\\.\DISPLAY1`).
    pub device: String,
    /// Full monitor rectangle left coordinate in virtual-screen pixels.
    pub left: i32,
    /// Full monitor rectangle top coordinate in virtual-screen pixels.
    pub top: i32,
    /// Full monitor rectangle right coordinate in virtual-screen pixels.
    pub right: i32,
    /// Full monitor rectangle bottom coordinate in virtual-screen pixels.
    pub bottom: i32,
    /// Work area left coordinate (excluding taskbar/docked bars).
    pub work_left: i32,
    /// Work area top coordinate.
    pub work_top: i32,
    /// Work area right coordinate.
    pub work_right: i32,
    /// Work area bottom coordinate.
    pub work_bottom: i32,
    /// `true` if this is the primary monitor (`MONITORINFOF_PRIMARY`).
    pub primary: bool,
}

impl MonitorSnap {
    /// Returns the full monitor width in pixels using saturating arithmetic.
    #[inline]
    pub fn width(&self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    /// Returns the full monitor height in pixels using saturating arithmetic.
    #[inline]
    pub fn height(&self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }

    /// Returns the work-area width in pixels using saturating arithmetic.
    #[inline]
    pub fn work_width(&self) -> i32 {
        self.work_right.saturating_sub(self.work_left)
    }

    /// Returns the work-area height in pixels using saturating arithmetic.
    #[inline]
    pub fn work_height(&self) -> i32 {
        self.work_bottom.saturating_sub(self.work_top)
    }
}

/// Normalizes a debounce interval in milliseconds; non-positive values fall back
/// to [`DEFAULT_DEBOUNCE_MS`] (matching `FerrisDisplayWatcher` constructor logic).
#[inline]
pub fn normalize_debounce_ms(debounce_ms: i32) -> u32 {
    if debounce_ms > 0 {
        debounce_ms as u32
    } else {
        DEFAULT_DEBOUNCE_MS
    }
}

/// Returns the number of monitors in the snapshot slice.
#[inline]
pub fn monitor_count(snaps: &[MonitorSnap]) -> usize {
    snaps.len()
}

/// Returns all non-primary monitors in `snaps` (empty when single-monitor).
pub fn non_primary_monitors(snaps: &[MonitorSnap]) -> Vec<&MonitorSnap> {
    snaps.iter().filter(|m| !m.primary).collect()
}

/// Decodes a NUL-terminated UTF-16 device name buffer from `MONITORINFOEXW`.
#[cfg(any(windows, test))]
fn decode_device_name(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// Canonical sort key so monitor comparisons are deterministic and
/// independent of Win32 enumeration order.
#[inline]
fn sort_key(m: &MonitorSnap) -> (bool, i32, i32, i32, i32, i32, i32, i32, i32, &str) {
    (
        !m.primary,
        m.left,
        m.top,
        m.right,
        m.bottom,
        m.work_left,
        m.work_top,
        m.work_right,
        m.work_bottom,
        m.device.as_str(),
    )
}

/// Returns `true` if the monitor configuration changed between `prev` and `curr`.
///
/// Comparison is order-independent and detects monitor add/remove, primary
/// switch, bounds/resolution changes, work-area changes, and device renames.
pub fn monitors_changed(prev: &[MonitorSnap], curr: &[MonitorSnap]) -> bool {
    if prev.len() != curr.len() {
        return true;
    }
    if prev == curr {
        return false;
    }

    let mut a: Vec<&MonitorSnap> = prev.iter().collect();
    let mut b: Vec<&MonitorSnap> = curr.iter().collect();
    a.sort_unstable_by_key(|m| sort_key(m));
    b.sort_unstable_by_key(|m| sort_key(m));
    a != b
}

#[cfg(windows)]
mod ffi {
    use super::CCHDEVICENAME;

    pub type Hmonitor = isize;
    pub type Hdc = isize;

    pub const MONITORINFOF_PRIMARY: u32 = 1;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct Rect {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct MonitorInfoExW {
        pub cb_size: u32,
        pub rc_monitor: Rect,
        pub rc_work: Rect,
        pub dw_flags: u32,
        pub sz_device: [u16; CCHDEVICENAME],
    }

    impl Default for MonitorInfoExW {
        fn default() -> Self {
            Self {
                cb_size: std::mem::size_of::<Self>() as u32,
                rc_monitor: Rect::default(),
                rc_work: Rect::default(),
                dw_flags: 0,
                sz_device: [0; CCHDEVICENAME],
            }
        }
    }

    pub type MonitorEnumProc =
        unsafe extern "system" fn(hmonitor: Hmonitor, hdc: Hdc, lprc: *mut Rect, dw_data: isize) -> i32;

    #[link(name = "user32")]
    extern "system" {
        pub fn EnumDisplayMonitors(
            hdc: Hdc,
            lprc_clip: *const Rect,
            lpfn_enum: MonitorEnumProc,
            dw_data: isize,
        ) -> i32;
        pub fn GetMonitorInfoW(hmonitor: Hmonitor, lpmi: *mut MonitorInfoExW) -> i32;
    }
}

#[cfg(windows)]
unsafe extern "system" fn enum_monitor_proc(
    hmonitor: ffi::Hmonitor,
    _hdc: ffi::Hdc,
    _lprc: *mut ffi::Rect,
    dw_data: isize,
) -> i32 {
    if dw_data == 0 {
        return 0;
    }

    let mut info = ffi::MonitorInfoExW::default();
    if ffi::GetMonitorInfoW(hmonitor, &mut info) != 0 {
        let out = &mut *(dw_data as *mut Vec<MonitorSnap>);
        out.push(MonitorSnap {
            device: decode_device_name(&info.sz_device),
            left: info.rc_monitor.left,
            top: info.rc_monitor.top,
            right: info.rc_monitor.right,
            bottom: info.rc_monitor.bottom,
            work_left: info.rc_work.left,
            work_top: info.rc_work.top,
            work_right: info.rc_work.right,
            work_bottom: info.rc_work.bottom,
            primary: (info.dw_flags & ffi::MONITORINFOF_PRIMARY) != 0,
        });
    }

    1
}

/// Enumerates all connected display monitors and returns a deterministically
/// sorted snapshot list (primary monitor first).
///
/// On non-Windows platforms this returns an empty vector.
pub fn enum_monitors() -> Vec<MonitorSnap> {
    #[cfg(windows)]
    {
        let mut out: Vec<MonitorSnap> = Vec::new();
        let data = (&mut out as *mut Vec<MonitorSnap>) as isize;
        // SAFETY: `out` lives for the entire synchronous duration of
        // `EnumDisplayMonitors`, and `enum_monitor_proc` only borrows it for
        // the callback duration without escaping the pointer.
        unsafe {
            let _ = ffi::EnumDisplayMonitors(0, std::ptr::null(), enum_monitor_proc, data);
        }
        out.sort_by(|a, b| sort_key(a).cmp(&sort_key(b)));
        out
    }

    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(device: &str, l: i32, t: i32, r: i32, b: i32, primary: bool) -> MonitorSnap {
        MonitorSnap {
            device: device.to_string(),
            left: l,
            top: t,
            right: r,
            bottom: b,
            work_left: l,
            work_top: t,
            work_right: r,
            work_bottom: b.saturating_sub(40),
            primary,
        }
    }

    #[test]
    fn unchanged_identical_slices() {
        let a = vec![snap(r"\\.\DISPLAY1", 0, 0, 1920, 1080, true)];
        let b = a.clone();
        assert!(!monitors_changed(&a, &b));
    }

    #[test]
    fn unchanged_empty_slices() {
        assert!(!monitors_changed(&[], &[]));
    }

    #[test]
    fn unchanged_different_order() {
        let m1 = snap(r"\\.\DISPLAY1", 0, 0, 1920, 1080, true);
        let m2 = snap(r"\\.\DISPLAY2", 1920, 0, 3840, 1080, false);
        assert!(!monitors_changed(&[m1.clone(), m2.clone()], &[m2, m1]));
    }

    #[test]
    fn detects_monitor_added_and_removed() {
        let m1 = snap(r"\\.\DISPLAY1", 0, 0, 1920, 1080, true);
        let m2 = snap(r"\\.\DISPLAY2", 1920, 0, 3840, 1080, false);
        assert!(monitors_changed(&[m1.clone()], &[m1.clone(), m2.clone()]));
        assert!(monitors_changed(&[m1.clone(), m2], &[m1]));
    }

    #[test]
    fn detects_resolution_change() {
        let a = [snap(r"\\.\DISPLAY1", 0, 0, 1920, 1080, true)];
        let b = [snap(r"\\.\DISPLAY1", 0, 0, 2560, 1440, true)];
        assert!(monitors_changed(&a, &b));
    }

    #[test]
    fn detects_position_change() {
        let m1 = snap(r"\\.\DISPLAY1", 0, 0, 1920, 1080, true);
        let m2_right = snap(r"\\.\DISPLAY2", 1920, 0, 3840, 1080, false);
        let m2_left = snap(r"\\.\DISPLAY2", -1920, 0, 0, 1080, false);
        assert!(monitors_changed(&[m1.clone(), m2_right], &[m1, m2_left]));
    }

    #[test]
    fn detects_primary_switch() {
        let a = [
            snap(r"\\.\DISPLAY1", 0, 0, 1920, 1080, true),
            snap(r"\\.\DISPLAY2", 1920, 0, 3840, 1080, false),
        ];
        let b = [
            snap(r"\\.\DISPLAY1", 0, 0, 1920, 1080, false),
            snap(r"\\.\DISPLAY2", 1920, 0, 3840, 1080, true),
        ];
        assert!(monitors_changed(&a, &b));
    }

    #[test]
    fn detects_work_area_change() {
        let a = [snap(r"\\.\DISPLAY1", 0, 0, 1920, 1080, true)];
        let mut b = a.clone();
        b[0].work_top = 36;
        assert!(monitors_changed(&a, &b));
    }

    #[test]
    fn detects_device_rename() {
        let a = [snap(r"\\.\DISPLAY1", 0, 0, 1920, 1080, true)];
        let b = [snap(r"\\.\DISPLAY3", 0, 0, 1920, 1080, true)];
        assert!(monitors_changed(&a, &b));
    }

    #[test]
    fn non_primary_and_count_helpers() {
        let m1 = snap(r"\\.\DISPLAY1", 0, 0, 1920, 1080, true);
        let m2 = snap(r"\\.\DISPLAY2", 1920, 0, 3840, 1080, false);
        let single = [m1.clone()];
        assert_eq!(monitor_count(&single), 1);
        assert!(non_primary_monitors(&single).is_empty());

        let dual = [m1, m2.clone()];
        assert_eq!(monitor_count(&dual), 2);
        assert_eq!(non_primary_monitors(&dual), vec![&m2]);
    }

    #[test]
    fn normalize_debounce_fallback() {
        assert_eq!(normalize_debounce_ms(0), DEFAULT_DEBOUNCE_MS);
        assert_eq!(normalize_debounce_ms(-50), DEFAULT_DEBOUNCE_MS);
        assert_eq!(normalize_debounce_ms(120), 120);
    }

    #[test]
    fn monitor_dimensions_saturate() {
        let m = snap(r"\\.\DISPLAY1", -1920, 0, 0, 1080, false);
        assert_eq!(m.width(), 1920);
        assert_eq!(m.height(), 1080);
        assert_eq!(m.work_width(), 1920);
        assert_eq!(m.work_height(), 1040);

        let extreme = MonitorSnap {
            left: i32::MIN,
            right: i32::MAX,
            ..m
        };
        assert_eq!(extreme.width(), i32::MAX);
    }

    #[test]
    fn decode_device_name_stops_at_nul() {
        let mut buf = [0u16; CCHDEVICENAME];
        for (i, unit) in r"\\.\DISPLAY1".encode_utf16().enumerate() {
            buf[i] = unit;
        }
        buf[20] = b'X' as u16;
        assert_eq!(decode_device_name(&buf), r"\\.\DISPLAY1");

        let full = [b'A' as u16; CCHDEVICENAME];
        assert_eq!(decode_device_name(&full).len(), CCHDEVICENAME);
    }

    #[cfg(windows)]
    #[test]
    fn monitor_info_ex_w_layout_size() {
        assert_eq!(std::mem::size_of::<ffi::MonitorInfoExW>(), 104);
    }

    #[cfg(windows)]
    #[test]
    fn enum_monitors_live_smoke() {
        let mons = enum_monitors();
        // Should never report a change against an identical snapshot.
        assert!(!monitors_changed(&mons, &mons));
        for m in &mons {
            assert!(m.width() > 0);
            assert!(m.height() > 0);
            assert!(!m.device.is_empty());
        }
    }
}
