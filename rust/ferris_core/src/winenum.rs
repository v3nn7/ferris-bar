//! Safe window-filtering helpers for taskbar candidate enumeration.
//!
//! Zero external crates: uses only `std` and direct Win32 `user32` / `dwmapi`
//! bindings on Windows.

/// Extended window style flag indicating a floating tool window.
pub const WS_EX_TOOLWINDOW: isize = 0x0000_0080;

/// Maximum UTF-16 code units read when querying a window class name.
const CLASS_NAME_BUF_LEN: usize = 256;

/// Shell and system window class names that should never appear as taskbar items.
pub const EXCLUDED_SHELL_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "DV2ControlHost",
    "TopLevelWindowForOverflowXamlIsland",
    "TaskListThumbnailWnd",
    "MultitaskingViewFrame",
];

#[cfg(windows)]
mod ffi {
    use std::ffi::c_void;

    pub type Hwnd = isize;

    pub const GWL_EXSTYLE: i32 = -20;
    pub const GW_OWNER: u32 = 4;
    pub const DWMWA_CLOAKED: u32 = 14;

    #[link(name = "user32")]
    extern "system" {
        pub fn IsWindowVisible(hwnd: Hwnd) -> i32;
        pub fn GetWindow(hwnd: Hwnd, cmd: u32) -> Hwnd;
        pub fn GetClassNameW(hwnd: Hwnd, lp_class_name: *mut u16, max_count: i32) -> i32;
        pub fn GetWindowThreadProcessId(hwnd: Hwnd, lpdw_process_id: *mut u32) -> u32;
        #[cfg(target_pointer_width = "64")]
        pub fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
        #[cfg(target_pointer_width = "32")]
        pub fn GetWindowLongW(hwnd: Hwnd, index: i32) -> i32;
    }

    #[link(name = "dwmapi")]
    extern "system" {
        pub fn DwmGetWindowAttribute(
            hwnd: Hwnd,
            dw_attribute: u32,
            pv_attribute: *mut c_void,
            cb_attribute: u32,
        ) -> i32;
    }
}

/// Returns `true` if `class_name` matches an excluded Windows shell/system class.
///
/// Comparison is ASCII case-insensitive because Win32 window class names are
/// registered and matched case-insensitively.
#[inline]
pub fn is_excluded_shell_class(class_name: &str) -> bool {
    EXCLUDED_SHELL_CLASSES
        .iter()
        .any(|excluded| class_name.eq_ignore_ascii_case(excluded))
}

/// Returns `true` if the window extended style excludes it from the taskbar
/// (specifically, when `WS_EX_TOOLWINDOW` is set).
#[inline]
pub fn is_excluded_ex_style(ex_style: isize) -> bool {
    (ex_style & WS_EX_TOOLWINDOW) != 0
}

/// Safely decodes a UTF-16 class name slice up to `len` code units.
fn decode_class_name(buf: &[u16], len: i32) -> Option<String> {
    if len <= 0 {
        return None;
    }
    let count = (len as usize).min(buf.len());
    buf.get(..count).map(String::from_utf16_lossy)
}

/// Returns the Win32 class name for `hwnd`, or `None` if invalid or unavailable.
pub fn get_window_class(hwnd: isize) -> Option<String> {
    if hwnd == 0 {
        return None;
    }
    #[cfg(windows)]
    {
        let mut buf = [0u16; CLASS_NAME_BUF_LEN];
        // SAFETY: `buf` is valid for `CLASS_NAME_BUF_LEN` writable `u16` elements
        // and fits within `i32::MAX`.
        let len = unsafe { ffi::GetClassNameW(hwnd, buf.as_mut_ptr(), CLASS_NAME_BUF_LEN as i32) };
        decode_class_name(&buf, len)
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        None
    }
}

/// Returns the extended style bits (`GWL_EXSTYLE`) for `hwnd`, or `0` on failure.
pub fn get_window_ex_style(hwnd: isize) -> isize {
    if hwnd == 0 {
        return 0;
    }
    #[cfg(windows)]
    {
        #[cfg(target_pointer_width = "64")]
        {
            // SAFETY: `GetWindowLongPtrW` accepts any integer HWND and returns 0 on error.
            unsafe { ffi::GetWindowLongPtrW(hwnd, ffi::GWL_EXSTYLE) }
        }
        #[cfg(target_pointer_width = "32")]
        {
            // SAFETY: `GetWindowLongW` accepts any integer HWND and returns 0 on error.
            unsafe { ffi::GetWindowLongW(hwnd, ffi::GWL_EXSTYLE) as isize }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        0
    }
}

/// Returns the owning process ID for `hwnd`, or `0` if invalid or unavailable.
pub fn get_window_pid(hwnd: isize) -> u32 {
    if hwnd == 0 {
        return 0;
    }
    #[cfg(windows)]
    {
        let mut pid: u32 = 0;
        // SAFETY: `pid` is a valid aligned `u32` stack variable.
        unsafe {
            ffi::GetWindowThreadProcessId(hwnd, &mut pid);
        }
        pid
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        0
    }
}

/// Returns `true` if `hwnd` is cloaked by DWM (`DWMWA_CLOAKED != 0`).
pub fn is_window_cloaked(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    #[cfg(windows)]
    {
        let mut cloaked: u32 = 0;
        let ptr = (&mut cloaked as *mut u32).cast::<std::ffi::c_void>();
        // SAFETY: `ptr` points to a valid `u32` whose byte size matches `cb_attribute`.
        let hr = unsafe {
            ffi::DwmGetWindowAttribute(
                hwnd,
                ffi::DWMWA_CLOAKED,
                ptr,
                std::mem::size_of::<u32>() as u32,
            )
        };
        hr == 0 && cloaked != 0
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        false
    }
}

/// Checks whether `hwnd` is a candidate for display on the taskbar.
///
/// A window is accepted only when all of the following hold:
/// - `hwnd` is non-zero
/// - `IsWindowVisible(hwnd)` is non-zero
/// - `GetWindow(hwnd, GW_OWNER)` is zero (unowned top-level window)
/// - `WS_EX_TOOLWINDOW` is not set
/// - `DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED)` reports not cloaked
/// - The window class name is readable, non-empty, and not in [`EXCLUDED_SHELL_CLASSES`]
pub fn is_taskbar_candidate(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    #[cfg(windows)]
    {
        // SAFETY: These user32 queries safely validate arbitrary HWND values
        // and return 0 when the handle is invalid or destroyed.
        unsafe {
            if ffi::IsWindowVisible(hwnd) == 0 {
                return false;
            }
            if ffi::GetWindow(hwnd, ffi::GW_OWNER) != 0 {
                return false;
            }
        }

        if is_excluded_ex_style(get_window_ex_style(hwnd)) {
            return false;
        }

        if is_window_cloaked(hwnd) {
            return false;
        }

        match get_window_class(hwnd) {
            Some(ref cls) if !cls.is_empty() => !is_excluded_shell_class(cls),
            _ => false,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        false
    }
}

/// Like [`is_taskbar_candidate`], also excluding `self_hwnd` and any window
/// belonging to `self_pid` (when `self_pid != 0`).
pub fn is_taskbar_candidate_for_process(hwnd: isize, self_hwnd: isize, self_pid: u32) -> bool {
    if hwnd == 0 || (self_hwnd != 0 && hwnd == self_hwnd) {
        return false;
    }
    if self_pid != 0 && get_window_pid(hwnd) == self_pid {
        return false;
    }
    is_taskbar_candidate(hwnd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_known_shell_classes_exact() {
        for cls in EXCLUDED_SHELL_CLASSES {
            assert!(
                is_excluded_shell_class(cls),
                "expected shell class '{cls}' to be excluded"
            );
        }
    }

    #[test]
    fn excludes_shell_classes_case_insensitive() {
        assert!(is_excluded_shell_class("shell_traywnd"));
        assert!(is_excluded_shell_class("SHELL_SECONDARYTRAYWND"));
        assert!(is_excluded_shell_class("progman"));
        assert!(is_excluded_shell_class("WORKERW"));
        assert!(is_excluded_shell_class("windows.ui.core.corewindow"));
    }

    #[test]
    fn allows_regular_application_classes() {
        let allowed = [
            "Chrome_WidgetWin_1",
            "Notepad",
            "MozillaWindowClass",
            "ApplicationFrameWindow",
            "CabinetWClass",
            "ConsoleWindowClass",
            "CASCADIA_HOSTING_WINDOW_CLASS",
            "",
        ];
        for cls in allowed {
            assert!(
                !is_excluded_shell_class(cls),
                "expected app class '{cls}' to be allowed"
            );
        }
    }

    #[test]
    fn does_not_exclude_near_miss_class_names() {
        assert!(!is_excluded_shell_class("ProgmanExtra"));
        assert!(!is_excluded_shell_class("MyShell_TrayWnd"));
        assert!(!is_excluded_shell_class("WorkerW2"));
        assert!(!is_excluded_shell_class("Progma"));
    }

    #[test]
    fn ex_style_toolwindow_filtering() {
        assert!(!is_excluded_ex_style(0));
        assert!(!is_excluded_ex_style(0x0004_0000)); // WS_EX_APPWINDOW
        assert!(is_excluded_ex_style(WS_EX_TOOLWINDOW));
        assert!(is_excluded_ex_style(WS_EX_TOOLWINDOW | 0x0000_0008)); // + WS_EX_TOPMOST
        assert!(is_excluded_ex_style(WS_EX_TOOLWINDOW | 0x0800_0000)); // + WS_EX_NOACTIVATE
    }

    #[test]
    fn decode_class_name_handles_bounds_and_invalid_utf16() {
        assert_eq!(decode_class_name(&[], 0), None);
        assert_eq!(decode_class_name(&[b'A' as u16], -1), None);

        let valid = ['N' as u16, 'o' as u16, 't' as u16, 'e' as u16, 0, 'X' as u16];
        assert_eq!(decode_class_name(&valid, 4).as_deref(), Some("Note"));
        // Clamps safely when reported length exceeds buffer.
        assert_eq!(
            decode_class_name(&[b'A' as u16, b'B' as u16], 99).as_deref(),
            Some("AB")
        );
        // Unpaired surrogate produces U+FFFD without panicking.
        assert_eq!(decode_class_name(&[0xD800], 1).as_deref(), Some("\u{FFFD}"));
    }

    #[test]
    fn zero_and_self_hwnd_are_safely_rejected() {
        assert!(!is_taskbar_candidate(0));
        assert!(!is_taskbar_candidate_for_process(0, 0, 0));
        assert!(!is_taskbar_candidate_for_process(0x1234, 0x1234, 0));
        assert_eq!(get_window_class(0), None);
        assert_eq!(get_window_ex_style(0), 0);
        assert_eq!(get_window_pid(0), 0);
        assert!(!is_window_cloaked(0));
    }
}
