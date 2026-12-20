//! Zero-dependency ANSI color helpers with Win32 VT console enabling and `NO_COLOR` support.

use std::sync::atomic::{AtomicBool, Ordering};

const CODE_RUST: &str = "38;5;208";
const CODE_GREEN: &str = "32";
const CODE_RED: &str = "31";
const CODE_DIM: &str = "2";
const CODE_CYAN: &str = "36";
const CODE_YELLOW: &str = "33";

/// Set to `true` only if stdout is a Windows console whose VT mode cannot be enabled.
static VT_FAILED: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    pub const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    pub const STD_ERROR_HANDLE: u32 = -12i32 as u32;
    pub const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
    pub const INVALID_HANDLE_VALUE: *mut c_void = -1isize as *mut c_void;

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetStdHandle(n_std_handle: u32) -> *mut c_void;
        pub fn GetConsoleMode(h_console_handle: *mut c_void, lp_mode: *mut u32) -> i32;
        pub fn SetConsoleMode(h_console_handle: *mut c_void, dw_mode: u32) -> i32;
    }

    /// Attempt to enable VT processing on a standard handle.
    /// Returns `Some(true)` on success, `Some(false)` if the handle is a console but enabling
    /// failed, and `None` if the handle is missing or not a console (e.g. redirected/piped).
    pub fn try_enable_handle(std_handle: u32) -> Option<bool> {
        unsafe {
            let handle = GetStdHandle(std_handle);
            if handle.is_null() || handle == INVALID_HANDLE_VALUE {
                return None;
            }
            let mut mode: u32 = 0;
            if GetConsoleMode(handle, &mut mode) == 0 {
                return None;
            }
            if mode & ENABLE_VIRTUAL_TERMINAL_PROCESSING != 0 {
                return Some(true);
            }
            let ok = SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) != 0;
            Some(ok)
        }
    }
}

/// Enable ANSI/VT escape sequence processing on Windows console stdout/stderr.
///
/// Safe to call multiple times. On non-Windows targets this is a no-op.
pub fn enable_vt() {
    #[cfg(windows)]
    {
        if let Some(ok) = win::try_enable_handle(win::STD_OUTPUT_HANDLE) {
            VT_FAILED.store(!ok, Ordering::Relaxed);
        }
        let _ = win::try_enable_handle(win::STD_ERROR_HANDLE);
    }
}

/// Returns `true` when ANSI color output is enabled.
///
/// Respects the `NO_COLOR` environment variable (any non-empty value disables colors)
/// and disables output if enabling VT processing on a Windows console failed.
pub fn enabled() -> bool {
    if VT_FAILED.load(Ordering::Relaxed) {
        return false;
    }
    !no_color_env()
}

fn no_color_env() -> bool {
    std::env::var_os("NO_COLOR").map_or(false, |v| !v.is_empty())
}

fn paint(code: &str, s: &str) -> String {
    paint_with(enabled(), code, s)
}

fn paint_with(on: bool, code: &str, s: &str) -> String {
    if !on || s.is_empty() {
        return s.to_owned();
    }
    format!("\x1b[{code}m{s}\x1b[0m")
}

/// Render text in Rust orange (256-color index 208).
pub fn rust(s: &str) -> String {
    paint(CODE_RUST, s)
}

/// Render text in green.
pub fn green(s: &str) -> String {
    paint(CODE_GREEN, s)
}

/// Render text in red.
pub fn red(s: &str) -> String {
    paint(CODE_RED, s)
}

/// Render text in dim/faint style.
pub fn dim(s: &str) -> String {
    paint(CODE_DIM, s)
}

/// Render text in cyan.
pub fn cyan(s: &str) -> String {
    paint(CODE_CYAN, s)
}

/// Render text in yellow.
pub fn yellow(s: &str) -> String {
    paint(CODE_YELLOW, s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn paint_with_formats_ansi_when_enabled() {
        assert_eq!(paint_with(true, CODE_RUST, "ferris"), "\x1b[38;5;208mferris\x1b[0m");
        assert_eq!(paint_with(true, CODE_GREEN, "ok"), "\x1b[32mok\x1b[0m");
        assert_eq!(paint_with(true, CODE_RED, "err"), "\x1b[31merr\x1b[0m");
        assert_eq!(paint_with(true, CODE_DIM, "muted"), "\x1b[2mmuted\x1b[0m");
        assert_eq!(paint_with(true, CODE_CYAN, "path"), "\x1b[36mpath\x1b[0m");
        assert_eq!(paint_with(true, CODE_YELLOW, "warn"), "\x1b[33mwarn\x1b[0m");
    }

    #[test]
    fn paint_with_returns_plain_when_disabled_or_empty() {
        assert_eq!(paint_with(false, CODE_GREEN, "ok"), "ok");
        assert_eq!(paint_with(true, CODE_GREEN, ""), "");
        assert_eq!(paint_with(false, CODE_RED, ""), "");
    }

    #[test]
    fn respects_no_color_env_and_helpers() {
        let _guard = ENV_LOCK.lock().unwrap();
        let prev = std::env::var_os("NO_COLOR");
        let prev_vt = VT_FAILED.swap(false, Ordering::Relaxed);

        std::env::set_var("NO_COLOR", "1");
        assert!(!enabled());
        assert_eq!(rust("ferris"), "ferris");
        assert_eq!(green("ok"), "ok");
        assert_eq!(red("err"), "err");
        assert_eq!(dim("muted"), "muted");
        assert_eq!(cyan("info"), "info");
        assert_eq!(yellow("warn"), "warn");

        std::env::set_var("NO_COLOR", "");
        assert!(enabled());
        assert_eq!(rust("ferris"), "\x1b[38;5;208mferris\x1b[0m");
        assert_eq!(green("ok"), "\x1b[32mok\x1b[0m");
        assert_eq!(red("err"), "\x1b[31merr\x1b[0m");
        assert_eq!(dim("muted"), "\x1b[2mmuted\x1b[0m");
        assert_eq!(cyan("info"), "\x1b[36minfo\x1b[0m");
        assert_eq!(yellow("warn"), "\x1b[33mwarn\x1b[0m");

        std::env::remove_var("NO_COLOR");
        assert!(enabled());

        match prev {
            Some(v) => std::env::set_var("NO_COLOR", v),
            None => std::env::remove_var("NO_COLOR"),
        }
        VT_FAILED.store(prev_vt, Ordering::Relaxed);
    }

    #[test]
    fn enable_vt_is_idempotent_and_safe() {
        enable_vt();
        enable_vt();
    }
}
