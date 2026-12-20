//! Hot-path top-level window enumeration and minimized-window sweeper.
//!
//! Port of `FerrisBar.cs`'s 500ms `GetOpenWindows()` enumeration and
//! minimized-window off-screen sweep to pure Rust.
//!
//! Zero external crates: uses only `std` and direct Win32 `user32` / `dwmapi`
//! FFI bindings on Windows.
//!
//! # Wiring into `lib.rs` (panic-safe C ABI)
//!
//! Copy these wrappers into `lib.rs` once `pub mod win_enum;` is added:
//!
//! ```ignore
//! #[no_mangle]
//! pub extern "C" fn ferris_enum_app_windows(
//!     self_pid: u32,
//!     out: *mut win_enum::EnumWin,
//!     cap: usize,
//! ) -> i32 {
//!     guard(FERRIS_ERR_PANIC, || {
//!         if out.is_null() && cap != 0 {
//!             return FERRIS_ERR_INVALID_ARG;
//!         }
//!         let items = win_enum::enumerate_app_windows(self_pid);
//!         let len = items.len();
//!         if len > i32::MAX as usize {
//!             return FERRIS_ERR_TOO_LARGE;
//!         }
//!         if !out.is_null() && cap > 0 {
//!             let count = len.min(cap);
//!             // SAFETY: caller guarantees `out` is valid for writes of `cap`
//!             // `EnumWin` elements and does not overlap `items`.
//!             unsafe {
//!                 std::ptr::copy_nonoverlapping(items.as_ptr(), out, count);
//!             }
//!         }
//!         len as i32
//!     })
//! }
//!
//! #[no_mangle]
//! pub extern "C" fn ferris_sweep_minimized_windows(self_pid: u32) -> i32 {
//!     guard(FERRIS_ERR_PANIC, || {
//!         let swept = win_enum::sweep_minimized_windows(self_pid);
//!         swept.min(i32::MAX as usize) as i32
//!     })
//! }
//! ```

/// Extended window style flag indicating a floating tool window.
pub const WS_EX_TOOLWINDOW: isize = 0x0000_0080;

/// Window class names excluded from taskbar enumeration and minimized sweeping.
pub const EXCLUDED_SHELL_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
];

/// `SetWindowPos` flags used to sweep minimized windows off-screen:
/// `SWP_NOSIZE (0x0001) | SWP_NOZORDER (0x0004) | SWP_NOACTIVATE (0x0010)`.
pub const SWP_SWEEP_FLAGS: u32 = 0x0015;

/// Minimized windows with `RECT.top > MINIMIZED_TOP_THRESHOLD` are swept off-screen.
pub const MINIMIZED_TOP_THRESHOLD: i32 = -10_000;

/// Target X/Y coordinate for swept minimized windows.
pub const MINIMIZED_OFFSCREEN_XY: i32 = -32_000;

/// Initial UTF-16 scratch buffer length for window class names.
const CLASS_NAME_BUF_LEN: usize = 128;

/// Initial UTF-16 scratch buffer length for window titles.
const TITLE_BUF_LEN: usize = 256;

/// Summary record for a visible top-level application window.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnumWin {
    pub hwnd: usize,
    pub pid: u32,
    pub is_iconic: bool,
    pub is_active: bool,
}

#[cfg(windows)]
mod ffi {
    use std::ffi::c_void;

    pub type Hwnd = isize;
    pub type EnumWindowsProc = unsafe extern "system" fn(hwnd: Hwnd, l_param: isize) -> i32;

    pub const GWL_EXSTYLE: i32 = -20;
    pub const GW_OWNER: u32 = 4;
    pub const DWMWA_CLOAKED: u32 = 14;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct Rect {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn EnumWindows(lp_enum_func: EnumWindowsProc, l_param: isize) -> i32;
        pub fn GetForegroundWindow() -> Hwnd;
        pub fn IsWindowVisible(hwnd: Hwnd) -> i32;
        pub fn IsIconic(hwnd: Hwnd) -> i32;
        pub fn GetWindow(hwnd: Hwnd, cmd: u32) -> Hwnd;
        pub fn GetWindowThreadProcessId(hwnd: Hwnd, lpdw_process_id: *mut u32) -> u32;
        pub fn GetWindowTextLengthW(hwnd: Hwnd) -> i32;
        pub fn GetWindowTextW(hwnd: Hwnd, lp_string: *mut u16, n_max_count: i32) -> i32;
        pub fn GetClassNameW(hwnd: Hwnd, lp_class_name: *mut u16, n_max_count: i32) -> i32;
        pub fn GetWindowRect(hwnd: Hwnd, lp_rect: *mut Rect) -> i32;
        pub fn SetWindowPos(
            hwnd: Hwnd,
            hwnd_insert_after: Hwnd,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;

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

/// Returns `true` if `class_name` matches one of [`EXCLUDED_SHELL_CLASSES`]
/// (ASCII case-insensitive, matching Win32 window class semantics).
#[inline]
pub fn is_excluded_class(class_name: &str) -> bool {
    EXCLUDED_SHELL_CLASSES
        .iter()
        .any(|excluded| class_name.eq_ignore_ascii_case(excluded))
}

/// Returns `true` if `ex_style` has `WS_EX_TOOLWINDOW` set.
#[inline]
pub fn is_tool_window(ex_style: isize) -> bool {
    (ex_style & WS_EX_TOOLWINDOW) != 0
}

/// Returns `true` if `pid` belongs to the caller process (`self_pid != 0`).
#[inline]
pub fn should_skip_by_pid(pid: u32, self_pid: u32) -> bool {
    self_pid != 0 && pid == self_pid
}

/// Returns `true` if a minimized window's `RECT.top` should be swept off-screen.
#[inline]
pub fn should_sweep_rect_top(top: i32) -> bool {
    top > MINIMIZED_TOP_THRESHOLD
}

/// Decodes up to `len` UTF-16 code units from `buf` into a `String`.
#[inline]
fn decode_class_name(buf: &[u16], len: i32) -> Option<String> {
    if len <= 0 {
        return None;
    }
    let count = (len as usize).min(buf.len());
    Some(String::from_utf16_lossy(&buf[..count]))
}

/// Returns `true` if the decoded UTF-16 title contains at least one non-whitespace char.
#[inline]
fn has_non_empty_title(buf: &[u16], len: i32) -> bool {
    if len <= 0 {
        return false;
    }
    let count = (len as usize).min(buf.len());
    !String::from_utf16_lossy(&buf[..count]).trim().is_empty()
}

#[cfg(windows)]
#[inline]
unsafe fn get_ex_style(hwnd: ffi::Hwnd) -> isize {
    #[cfg(target_pointer_width = "64")]
    {
        // SAFETY: forwarded from caller.
        unsafe { ffi::GetWindowLongPtrW(hwnd, ffi::GWL_EXSTYLE) }
    }
    #[cfg(target_pointer_width = "32")]
    {
        // SAFETY: forwarded from caller.
        unsafe { ffi::GetWindowLongW(hwnd, ffi::GWL_EXSTYLE) as isize }
    }
}

#[cfg(windows)]
#[inline]
unsafe fn is_cloaked(hwnd: ffi::Hwnd) -> bool {
    let mut cloaked: u32 = 0;
    // SAFETY: `cloaked` is a valid writable `u32` whose exact byte size is passed.
    let hr = unsafe {
        ffi::DwmGetWindowAttribute(
            hwnd,
            ffi::DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast(),
            std::mem::size_of::<u32>() as u32,
        )
    };
    hr == 0 && cloaked != 0
}

#[cfg(windows)]
struct EnumCtx {
    self_pid: u32,
    fg: ffi::Hwnd,
    out: Vec<EnumWin>,
    title_buf: Vec<u16>,
    class_buf: Vec<u16>,
}

#[cfg(windows)]
struct SweepCtx {
    self_pid: u32,
    swept: usize,
    title_buf: Vec<u16>,
    class_buf: Vec<u16>,
}

/// Shared filter matching `FerrisBar.cs`'s `GetOpenWindows()` predicates.
#[cfg(windows)]
unsafe fn passes_app_window_filter(
    hwnd: ffi::Hwnd,
    self_pid: u32,
    title_buf: &mut Vec<u16>,
    class_buf: &mut [u16],
) -> Option<u32> {
    if hwnd == 0 {
        return None;
    }
    // SAFETY: Win32 handles invalid HWNDs gracefully by returning 0.
    if unsafe { ffi::IsWindowVisible(hwnd) } == 0 {
        return None;
    }

    let mut pid: u32 = 0;
    unsafe { ffi::GetWindowThreadProcessId(hwnd, &mut pid) };
    if should_skip_by_pid(pid, self_pid) {
        return None;
    }
    if unsafe { ffi::GetWindow(hwnd, ffi::GW_OWNER) } != 0 {
        return None;
    }
    if is_tool_window(unsafe { get_ex_style(hwnd) }) {
        return None;
    }
    if unsafe { is_cloaked(hwnd) } {
        return None;
    }

    let title_len = unsafe { ffi::GetWindowTextLengthW(hwnd) };
    if title_len <= 0 {
        return None;
    }
    let needed = (title_len as usize).saturating_add(1);
    if title_buf.len() < needed {
        title_buf.resize(needed, 0);
    }
    let read_title =
        unsafe { ffi::GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32) };
    if !has_non_empty_title(title_buf, read_title) {
        return None;
    }

    let read_class =
        unsafe { ffi::GetClassNameW(hwnd, class_buf.as_mut_ptr(), class_buf.len() as i32) };
    if let Some(cls) = decode_class_name(class_buf, read_class) {
        if is_excluded_class(&cls) {
            return None;
        }
    }

    Some(pid)
}

#[cfg(windows)]
unsafe extern "system" fn enum_app_windows_proc(hwnd: ffi::Hwnd, l_param: isize) -> i32 {
    if l_param == 0 {
        return 0;
    }
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // SAFETY: `l_param` points to `EnumCtx` owned by `enumerate_app_windows`
        // for the entire synchronous `EnumWindows` call.
        let ctx = unsafe { &mut *(l_param as *mut EnumCtx) };
        let Some(pid) = (unsafe {
            passes_app_window_filter(hwnd, ctx.self_pid, &mut ctx.title_buf, &mut ctx.class_buf)
        }) else {
            return;
        };
        let is_iconic = unsafe { ffi::IsIconic(hwnd) } != 0;
        ctx.out.push(EnumWin {
            hwnd: hwnd as usize,
            pid,
            is_iconic,
            is_active: hwnd == ctx.fg,
        });
    }));
    let _ = result;
    1
}

#[cfg(windows)]
unsafe extern "system" fn sweep_minimized_proc(hwnd: ffi::Hwnd, l_param: isize) -> i32 {
    if l_param == 0 {
        return 0;
    }
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // SAFETY: `l_param` points to `SweepCtx` owned by `sweep_minimized_windows`
        // for the entire synchronous `EnumWindows` call.
        let ctx = unsafe { &mut *(l_param as *mut SweepCtx) };
        if hwnd == 0 || unsafe { ffi::IsIconic(hwnd) } == 0 {
            return;
        }
        if unsafe {
            passes_app_window_filter(hwnd, ctx.self_pid, &mut ctx.title_buf, &mut ctx.class_buf)
        }
        .is_none()
        {
            return;
        }
        let mut rect = ffi::Rect::default();
        if unsafe { ffi::GetWindowRect(hwnd, &mut rect) } != 0 && should_sweep_rect_top(rect.top) {
            let moved = unsafe {
                ffi::SetWindowPos(
                    hwnd,
                    0,
                    MINIMIZED_OFFSCREEN_XY,
                    MINIMIZED_OFFSCREEN_XY,
                    0,
                    0,
                    SWP_SWEEP_FLAGS,
                )
            };
            if moved != 0 {
                ctx.swept += 1;
            }
        }
    }));
    let _ = result;
    1
}

/// Enumerates visible, uncloaked, titled top-level application windows.
///
/// Skips windows owned by `self_pid` (when non-zero), owned windows (`GW_OWNER`),
/// tool windows (`WS_EX_TOOLWINDOW`), DWM-cloaked windows (`DWMWA_CLOAKED`),
/// zero/whitespace-title windows, and excluded shell classes (`Progman`, `WorkerW`,
/// `Shell_TrayWnd`, `Shell_SecondaryTrayWnd`, `Windows.UI.Core.CoreWindow`).
pub fn enumerate_app_windows(self_pid: u32) -> Vec<EnumWin> {
    #[cfg(windows)]
    {
        // SAFETY: Win32 call with no pointer arguments.
        let fg = unsafe { ffi::GetForegroundWindow() };
        let mut ctx = EnumCtx {
            self_pid,
            fg,
            out: Vec::with_capacity(32),
            title_buf: vec![0u16; TITLE_BUF_LEN],
            class_buf: vec![0u16; CLASS_NAME_BUF_LEN],
        };
        let ptr = (&mut ctx as *mut EnumCtx) as isize;
        // SAFETY: `ctx` outlives the synchronous `EnumWindows` invocation.
        unsafe {
            ffi::EnumWindows(enum_app_windows_proc, ptr);
        }
        ctx.out
    }
    #[cfg(not(windows))]
    {
        let _ = self_pid;
        Vec::new()
    }
}

/// Pushes minimized (`IsIconic`) application windows whose `RECT.top > -10000`
/// off-screen to `(-32000, -32000)` via `SetWindowPos(..., 0x0015)`.
///
/// Returns the number of windows successfully moved.
pub fn sweep_minimized_windows(self_pid: u32) -> usize {
    #[cfg(windows)]
    {
        let mut ctx = SweepCtx {
            self_pid,
            swept: 0,
            title_buf: vec![0u16; TITLE_BUF_LEN],
            class_buf: vec![0u16; CLASS_NAME_BUF_LEN],
        };
        let ptr = (&mut ctx as *mut SweepCtx) as isize;
        // SAFETY: `ctx` outlives the synchronous `EnumWindows` invocation.
        unsafe {
            ffi::EnumWindows(sweep_minimized_proc, ptr);
        }
        ctx.swept
    }
    #[cfg(not(windows))]
    {
        let _ = self_pid;
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn constants_match_win32_spec() {
        assert_eq!(WS_EX_TOOLWINDOW, 0x0000_0080);
        assert_eq!(SWP_SWEEP_FLAGS, 0x0015);
        assert_eq!(MINIMIZED_TOP_THRESHOLD, -10_000);
        assert_eq!(MINIMIZED_OFFSCREEN_XY, -32_000);
    }

    #[test]
    fn excluded_shell_classes_match_case_insensitively() {
        assert!(is_excluded_class("Progman"));
        assert!(is_excluded_class("progman"));
        assert!(is_excluded_class("WorkerW"));
        assert!(is_excluded_class("Shell_TrayWnd"));
        assert!(is_excluded_class("Shell_SecondaryTrayWnd"));
        assert!(is_excluded_class("Windows.UI.Core.CoreWindow"));
        assert!(!is_excluded_class("Notepad"));
        assert!(!is_excluded_class(""));
    }

    #[test]
    fn tool_window_style_filter() {
        assert!(!is_tool_window(0));
        assert!(is_tool_window(WS_EX_TOOLWINDOW));
        assert!(is_tool_window(0x0004_0080));
        assert!(!is_tool_window(0x0004_0000));
    }

    #[test]
    fn pid_skip_logic() {
        assert!(!should_skip_by_pid(1234, 0));
        assert!(should_skip_by_pid(1234, 1234));
        assert!(!should_skip_by_pid(1234, 5678));
    }

    #[test]
    fn sweep_rect_top_threshold() {
        assert!(should_sweep_rect_top(0));
        assert!(should_sweep_rect_top(-9_999));
        assert!(!should_sweep_rect_top(-10_000));
        assert!(!should_sweep_rect_top(-32_000));
    }

    #[test]
    fn utf16_helpers_handle_empty_and_whitespace() {
        let empty: [u16; 4] = [0; 4];
        assert!(!has_non_empty_title(&empty, 0));
        assert!(!has_non_empty_title(&empty, -1));
        assert_eq!(decode_class_name(&empty, 0), None);

        let spaces: Vec<u16> = "   \t  ".encode_utf16().collect();
        assert!(!has_non_empty_title(&spaces, spaces.len() as i32));

        let title: Vec<u16> = "Ferris".encode_utf16().collect();
        assert!(has_non_empty_title(&title, title.len() as i32));
        assert_eq!(
            decode_class_name(&title, title.len() as i32).as_deref(),
            Some("Ferris")
        );
    }

    #[test]
    fn enum_win_is_repr_c_and_live_enum_excludes_self() {
        assert!(std::mem::size_of::<EnumWin>() >= std::mem::size_of::<usize>() + 4 + 2);
        let self_pid = std::process::id();
        let wins = enumerate_app_windows(self_pid);
        let mut seen = HashSet::new();
        for w in wins {
            assert_ne!(w.hwnd, 0);
            assert_ne!(w.pid, self_pid);
            assert!(seen.insert(w.hwnd), "duplicate hwnd returned");
        }
    }
}
