//! Primary-monitor foreground fullscreen detection.
//!
//! Pure-Rust port of `FerrisBar.cs`'s 250ms `IsPrimaryForegroundFullscreen()`
//! check. Zero external crates: uses only `std` and direct Win32 `user32` FFI
//! on Windows.

/// Maximum UTF-16 code units read when querying a window class name.
#[cfg(any(windows, test))]
const CLASS_NAME_BUF_LEN: usize = 256;

/// Tolerance in pixels when comparing a window rectangle against monitor bounds.
const FULLSCREEN_TOLERANCE_PX: i32 = 1;

/// Shell and system window class names that should never trigger fullscreen hiding.
pub const IGNORED_SHELL_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
];

#[cfg(windows)]
mod ffi {
    pub type Hwnd = isize;
    pub type Hmonitor = isize;

    pub const MONITOR_DEFAULTTONEAREST: u32 = 2;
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
    #[derive(Clone, Copy, Default)]
    pub struct MonitorInfo {
        pub cb_size: u32,
        pub rc_monitor: Rect,
        pub rc_work: Rect,
        pub dw_flags: u32,
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn GetForegroundWindow() -> Hwnd;
        pub fn IsWindowVisible(hwnd: Hwnd) -> i32;
        pub fn IsIconic(hwnd: Hwnd) -> i32;
        pub fn GetWindowThreadProcessId(hwnd: Hwnd, lpdw_process_id: *mut u32) -> u32;
        pub fn GetClassNameW(hwnd: Hwnd, lp_class_name: *mut u16, max_count: i32) -> i32;
        pub fn MonitorFromWindow(hwnd: Hwnd, dw_flags: u32) -> Hmonitor;
        pub fn GetMonitorInfoW(hmonitor: Hmonitor, lpmi: *mut MonitorInfo) -> i32;
        pub fn GetWindowRect(hwnd: Hwnd, lp_rect: *mut Rect) -> i32;
    }
}

/// Returns `true` if window rect `(wl, wt, wr, wb)` covers monitor rect
/// `(ml, mt, mr, mb)` with a ±1 pixel tolerance.
///
/// Uses saturating arithmetic so extreme `i32` coordinates cannot overflow.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn is_rect_fullscreen(
    wl: i32,
    wt: i32,
    wr: i32,
    wb: i32,
    ml: i32,
    mt: i32,
    mr: i32,
    mb: i32,
) -> bool {
    wl <= ml.saturating_add(FULLSCREEN_TOLERANCE_PX)
        && wt <= mt.saturating_add(FULLSCREEN_TOLERANCE_PX)
        && wr >= mr.saturating_sub(FULLSCREEN_TOLERANCE_PX)
        && wb >= mb.saturating_sub(FULLSCREEN_TOLERANCE_PX)
}

/// Returns `true` if `cls` matches one of the ignored Windows shell classes.
///
/// Comparison is ASCII case-insensitive because Win32 window class names are
/// registered and matched case-insensitively.
#[inline]
pub fn is_ignored_shell_class(cls: &str) -> bool {
    IGNORED_SHELL_CLASSES
        .iter()
        .any(|ignored| cls.eq_ignore_ascii_case(ignored))
}

/// Safely decodes a UTF-16 class name slice up to `len` code units.
#[cfg(any(windows, test))]
fn decode_class_name(buf: &[u16], len: i32) -> Option<String> {
    if len <= 0 {
        return None;
    }
    let count = (len as usize).min(buf.len());
    buf.get(..count).map(String::from_utf16_lossy)
}

/// Returns `true` if the current foreground window is visible, non-iconic,
/// belongs to another process, is not an ignored shell class, sits on the
/// primary monitor, and covers that monitor's full `rcMonitor` rect (±1px).
pub fn is_primary_foreground_fullscreen(self_pid: u32) -> bool {
    #[cfg(windows)]
    {
        // SAFETY: Win32 query functions take no borrowed pointers or operate
        // strictly on valid stack-allocated buffers/structs with exact sizes.
        unsafe {
            let fg = ffi::GetForegroundWindow();
            if fg == 0 {
                return false;
            }
            if ffi::IsWindowVisible(fg) == 0 || ffi::IsIconic(fg) != 0 {
                return false;
            }

            let mut pid: u32 = 0;
            ffi::GetWindowThreadProcessId(fg, &mut pid);
            if pid == 0 || pid == self_pid {
                return false;
            }

            let mut buf = [0u16; CLASS_NAME_BUF_LEN];
            let len = ffi::GetClassNameW(fg, buf.as_mut_ptr(), CLASS_NAME_BUF_LEN as i32);
            if let Some(cls) = decode_class_name(&buf, len) {
                if is_ignored_shell_class(&cls) {
                    return false;
                }
            }

            let hmon = ffi::MonitorFromWindow(fg, ffi::MONITOR_DEFAULTTONEAREST);
            if hmon == 0 {
                return false;
            }

            let mut mi = ffi::MonitorInfo {
                cb_size: std::mem::size_of::<ffi::MonitorInfo>() as u32,
                ..Default::default()
            };
            if ffi::GetMonitorInfoW(hmon, &mut mi) == 0 {
                return false;
            }
            if (mi.dw_flags & ffi::MONITORINFOF_PRIMARY) == 0 {
                return false;
            }

            let mut rc = ffi::Rect::default();
            if ffi::GetWindowRect(fg, &mut rc) == 0 {
                return false;
            }

            is_rect_fullscreen(
                rc.left,
                rc.top,
                rc.right,
                rc.bottom,
                mi.rc_monitor.left,
                mi.rc_monitor.top,
                mi.rc_monitor.right,
                mi.rc_monitor.bottom,
            )
        }
    }
    #[cfg(not(windows))]
    {
        let _ = self_pid;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_fullscreen_exact_match() {
        assert!(is_rect_fullscreen(0, 0, 1920, 1080, 0, 0, 1920, 1080));
    }

    #[test]
    fn rect_fullscreen_within_one_pixel_tolerance() {
        assert!(is_rect_fullscreen(1, 1, 1919, 1079, 0, 0, 1920, 1080));
    }

    #[test]
    fn rect_fullscreen_oversized_window() {
        assert!(is_rect_fullscreen(-8, -8, 1928, 1088, 0, 0, 1920, 1080));
    }

    #[test]
    fn rect_fullscreen_short_by_two_pixels_on_each_edge() {
        assert!(!is_rect_fullscreen(2, 0, 1920, 1080, 0, 0, 1920, 1080));
        assert!(!is_rect_fullscreen(0, 2, 1920, 1080, 0, 0, 1920, 1080));
        assert!(!is_rect_fullscreen(0, 0, 1918, 1080, 0, 0, 1920, 1080));
        assert!(!is_rect_fullscreen(0, 0, 1920, 1078, 0, 0, 1920, 1080));
    }

    #[test]
    fn rect_fullscreen_negative_monitor_coords() {
        assert!(is_rect_fullscreen(
            -1920, 0, 0, 1080, -1920, 0, 0, 1080
        ));
        assert!(is_rect_fullscreen(
            -1919, 1, -1, 1079, -1920, 0, 0, 1080
        ));
        assert!(!is_rect_fullscreen(
            -1918, 0, 0, 1080, -1920, 0, 0, 1080
        ));
    }

    #[test]
    fn rect_fullscreen_extreme_bounds_no_overflow() {
        assert!(is_rect_fullscreen(
            i32::MIN,
            i32::MIN,
            i32::MAX,
            i32::MAX,
            i32::MIN,
            i32::MIN,
            i32::MAX,
            i32::MAX
        ));
        assert!(is_rect_fullscreen(
            i32::MAX,
            i32::MAX,
            i32::MIN,
            i32::MIN,
            i32::MAX,
            i32::MAX,
            i32::MIN,
            i32::MIN
        ));
    }

    #[test]
    fn ignored_shell_classes_exact_and_case_insensitive() {
        for cls in [
            "Progman",
            "WorkerW",
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
            "Windows.UI.Core.CoreWindow",
            "progman",
            "WORKERW",
            "shell_traywnd",
            "windows.ui.core.corewindow",
        ] {
            assert!(is_ignored_shell_class(cls), "expected ignored: {cls}");
        }
    }

    #[test]
    fn non_shell_classes_not_ignored() {
        for cls in [
            "",
            "Notepad",
            "Chrome_WidgetWin_1",
            "Progman2",
            "Shell_TrayWndEx",
            "MyWorkerW",
        ] {
            assert!(!is_ignored_shell_class(cls), "expected allowed: {cls}");
        }
    }

    #[test]
    fn decode_class_name_handles_valid_empty_and_clamped() {
        let utf16: Vec<u16> = "Progman".encode_utf16().collect();
        assert_eq!(decode_class_name(&utf16, 7).as_deref(), Some("Progman"));
        assert_eq!(decode_class_name(&utf16, 0), None);
        assert_eq!(decode_class_name(&utf16, -1), None);
        assert_eq!(decode_class_name(&utf16, 999).as_deref(), Some("Progman"));
    }

    #[cfg(windows)]
    #[test]
    fn win32_struct_sizes_match_abi() {
        assert_eq!(std::mem::size_of::<ffi::Rect>(), 16);
        assert_eq!(std::mem::size_of::<ffi::MonitorInfo>(), 40);
    }

    #[test]
    fn primary_foreground_fullscreen_smoke() {
        let _ = is_primary_foreground_fullscreen(std::process::id());
    }
}
