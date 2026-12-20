//! `ferris_core` — panic-safe native core for Ferris Bar.
//!
//! Zero external crates (std only). Every `extern "C"` function in this file
//! wraps its body in [`std::panic::catch_unwind`], so a Rust panic can never
//! unwind across the FFI boundary into the C# host. On panic every function
//! returns a documented sentinel value instead.
//!
//! # Conventions
//! - Strings in: `(ptr: *const u8, len: usize)` UTF-8, not NUL-terminated.
//!   `ptr` may be null only when `len == 0`.
//! - Strings out: `(out: *mut u8, cap: usize)` caller buffer. Return value is
//!   the number of UTF-8 bytes of the full string (excluding NUL). The string
//!   plus a trailing NUL is written only if `ret + 1 <= cap`; otherwise nothing
//!   is written and the caller should retry with a buffer of `ret + 1` bytes.
//!   Pass `out = null, cap = 0` to query the required length.
//! - Negative `i32` returns are error codes (`FERRIS_ERR_*`).
//! - Colors are packed `0x00RRGGBB` `u32`.
//! - Booleans are `i32` (`1` true, `0` false, negative = error).

pub mod chacha_poly;
pub mod clip;
pub mod config;
pub mod fuzzy;
pub mod math;
pub mod proclist;
pub mod sysinfo;
pub mod theme;
pub mod winenum;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, OnceLock};

pub use fuzzy::ferris_fuzzy_score;
pub use proclist::ProcPathResult;
pub use sysinfo::{DiskStats, MemStats};

/// ABI version of this library. Bumped on any breaking change of exports.
pub const FERRIS_CORE_VERSION: u32 = 200;

/// Success.
pub const FERRIS_OK: i32 = 0;
/// Null pointer, invalid UTF-8 or otherwise invalid argument.
pub const FERRIS_ERR_INVALID_ARG: i32 = -1;
/// A Rust panic was caught at the FFI boundary.
pub const FERRIS_ERR_PANIC: i32 = -2;
/// The underlying operation failed (OS error, parse error, not found, ...).
pub const FERRIS_ERR_FAILED: i32 = -3;
/// Output does not fit into an `i32` length.
pub const FERRIS_ERR_TOO_LARGE: i32 = -4;

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

/// Runs `f`, converting any panic into `fallback`.
#[inline]
fn guard<T, F: FnOnce() -> T>(fallback: T, f: F) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(fallback)
}

/// Locks a mutex, recovering from poisoning (a previous caught panic must not
/// brick the library for the rest of the process lifetime).
#[inline]
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Borrows a caller byte slice. `None` if `ptr` is null with non-zero `len`.
///
/// # Safety
/// If `len > 0`, `ptr` must be valid for reads of `len` bytes for `'a`.
#[inline]
unsafe fn in_bytes<'a>(ptr: *const u8, len: usize) -> Option<&'a [u8]> {
    if len == 0 {
        Some(&[])
    } else if ptr.is_null() || len > isize::MAX as usize {
        None
    } else {
        // SAFETY: guaranteed by caller contract.
        Some(unsafe { std::slice::from_raw_parts(ptr, len) })
    }
}

/// Borrows a caller UTF-8 string. `None` on null pointer or invalid UTF-8.
///
/// # Safety
/// Same as [`in_bytes`].
#[inline]
unsafe fn in_str<'a>(ptr: *const u8, len: usize) -> Option<&'a str> {
    // SAFETY: forwarded caller contract.
    let bytes = unsafe { in_bytes(ptr, len) }?;
    std::str::from_utf8(bytes).ok()
}

/// Writes `s` + NUL into `out` if it fits. Returns `s.len()` (see module docs).
///
/// # Safety
/// If `cap > 0`, `out` must be valid for writes of `cap` bytes.
#[inline]
unsafe fn out_str(s: &str, out: *mut u8, cap: usize) -> i32 {
    if out.is_null() && cap != 0 {
        return FERRIS_ERR_INVALID_ARG;
    }
    let len = s.len();
    if len > (i32::MAX as usize) - 1 {
        return FERRIS_ERR_TOO_LARGE;
    }
    if !out.is_null() && cap > len {
        // SAFETY: `out` valid for `cap > len` bytes per caller contract;
        // source and destination cannot overlap (we own `s`'s borrow).
        unsafe {
            std::ptr::copy_nonoverlapping(s.as_ptr(), out, len);
            *out.add(len) = 0;
        }
    }
    len as i32
}

#[inline]
fn bool_i32(b: bool) -> i32 {
    if b {
        1
    } else {
        0
    }
}

// ---------------------------------------------------------------------------
// Version
// ---------------------------------------------------------------------------

/// Returns the ABI version (`200`).
#[no_mangle]
pub extern "C" fn ferris_core_version() -> u32 {
    FERRIS_CORE_VERSION
}

// ---------------------------------------------------------------------------
// sysinfo
// ---------------------------------------------------------------------------

static CPU_SAMPLER: Mutex<sysinfo::CpuSampler> = Mutex::new(sysinfo::CpuSampler::new());

/// CPU usage in percent (0..=100) since the previous call.
/// Returns `-1.0` on the very first call (baseline only), on OS failure, or on panic.
#[no_mangle]
pub extern "C" fn ferris_cpu_usage() -> f64 {
    guard(-1.0, || lock(&CPU_SAMPLER).sample().unwrap_or(-1.0))
}

/// Resets the CPU sampler baseline.
#[no_mangle]
pub extern "C" fn ferris_cpu_reset() {
    guard((), || lock(&CPU_SAMPLER).reset())
}

/// Fills `*out` with memory statistics. Returns `FERRIS_OK` or an error code.
///
/// # Safety
/// `out` must be null or a valid, writable, aligned `MemStats` pointer.
#[no_mangle]
pub unsafe extern "C" fn ferris_mem_stats(out: *mut MemStats) -> i32 {
    if out.is_null() {
        return FERRIS_ERR_INVALID_ARG;
    }
    guard(FERRIS_ERR_PANIC, || match sysinfo::memory_stats() {
        Some(stats) => {
            // SAFETY: non-null, caller guarantees validity.
            unsafe { out.write(stats) };
            FERRIS_OK
        }
        None => FERRIS_ERR_FAILED,
    })
}

/// System uptime in seconds (0 on panic).
#[no_mangle]
pub extern "C" fn ferris_uptime_seconds() -> u64 {
    guard(0, sysinfo::uptime_seconds)
}

/// Fills `*out` with disk space for the volume containing `path` (e.g. `"C:\\"`).
///
/// # Safety
/// `path_ptr`/`path_len` per module conventions; `out` null or valid `DiskStats`.
#[no_mangle]
pub unsafe extern "C" fn ferris_disk_space(
    path_ptr: *const u8,
    path_len: usize,
    out: *mut DiskStats,
) -> i32 {
    if out.is_null() {
        return FERRIS_ERR_INVALID_ARG;
    }
    guard(FERRIS_ERR_PANIC, || {
        // SAFETY: caller contract.
        let Some(path) = (unsafe { in_str(path_ptr, path_len) }) else {
            return FERRIS_ERR_INVALID_ARG;
        };
        match sysinfo::disk_space(path) {
            Some(stats) => {
                // SAFETY: non-null, caller guarantees validity.
                unsafe { out.write(stats) };
                FERRIS_OK
            }
            None => FERRIS_ERR_FAILED,
        }
    })
}

// ---------------------------------------------------------------------------
// proclist
// ---------------------------------------------------------------------------

/// Writes the full image path of `pid` (UTF-8 + NUL) into `out` using the
/// bounded PID cache. See [`ProcPathResult`] for status codes
/// (`0` ok, `1` buffer too small, `-1` invalid arg, `-2` not found / panic).
///
/// # Safety
/// If `out_cap > 0`, `out` must be valid for writes of `out_cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ferris_proc_path(pid: u32, out: *mut u8, out_cap: usize) -> ProcPathResult {
    if out.is_null() && out_cap != 0 {
        return ProcPathResult::invalid_arg();
    }
    guard(ProcPathResult::not_found(), || {
        let Some(path) = proclist::resolve_pid_path_cached(pid) else {
            return ProcPathResult::not_found();
        };
        if out_cap == 0 {
            return proclist::copy_path_utf8(&path, &mut []);
        }
        // SAFETY: non-null and valid for `out_cap` bytes per caller contract.
        let buf = unsafe { std::slice::from_raw_parts_mut(out, out_cap) };
        proclist::copy_path_utf8(&path, buf)
    })
}

/// Drops `pid` from the path cache (call when a process exits).
#[no_mangle]
pub extern "C" fn ferris_proc_cache_invalidate(pid: u32) {
    guard((), || proclist::invalidate_cached_pid(pid))
}

/// Clears the whole PID path cache.
#[no_mangle]
pub extern "C" fn ferris_proc_cache_clear() {
    guard((), proclist::clear_pid_cache)
}

// ---------------------------------------------------------------------------
// winenum
// ---------------------------------------------------------------------------

/// `1` if `hwnd` should appear on the taskbar, `0` otherwise (also on panic).
#[no_mangle]
pub extern "C" fn ferris_is_taskbar_candidate(hwnd: isize) -> i32 {
    guard(0, || bool_i32(winenum::is_taskbar_candidate(hwnd)))
}

/// Like [`ferris_is_taskbar_candidate`] but also excludes the shell's own
/// window / process.
#[no_mangle]
pub extern "C" fn ferris_is_taskbar_candidate_ex(hwnd: isize, self_hwnd: isize, self_pid: u32) -> i32 {
    guard(0, || {
        bool_i32(winenum::is_taskbar_candidate_for_process(hwnd, self_hwnd, self_pid))
    })
}

/// Owning process id of `hwnd` (`0` on failure / panic).
#[no_mangle]
pub extern "C" fn ferris_window_pid(hwnd: isize) -> u32 {
    guard(0, || winenum::get_window_pid(hwnd))
}

/// `1` if `hwnd` is DWM-cloaked (hidden UWP / other virtual desktop).
#[no_mangle]
pub extern "C" fn ferris_is_window_cloaked(hwnd: isize) -> i32 {
    guard(0, || bool_i32(winenum::is_window_cloaked(hwnd)))
}

// ---------------------------------------------------------------------------
// fuzzy — `ferris_fuzzy_score` is exported directly from `fuzzy.rs`:
//   int32_t ferris_fuzzy_score(const uint8_t* q, size_t q_len,
//                              const uint8_t* c, size_t c_len);
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// math
// ---------------------------------------------------------------------------

/// Evaluates a launcher math expression (optional leading `=`).
/// On success writes the value to `*out_value` and returns `FERRIS_OK`.
///
/// # Safety
/// String args per conventions; `out_value` null or a valid `f64` pointer.
#[no_mangle]
pub unsafe extern "C" fn ferris_math_eval(
    expr_ptr: *const u8,
    expr_len: usize,
    out_value: *mut f64,
) -> i32 {
    if out_value.is_null() {
        return FERRIS_ERR_INVALID_ARG;
    }
    guard(FERRIS_ERR_PANIC, || {
        // SAFETY: caller contract.
        let Some(expr) = (unsafe { in_str(expr_ptr, expr_len) }) else {
            return FERRIS_ERR_INVALID_ARG;
        };
        match math::eval(expr) {
            Ok(v) => {
                // SAFETY: non-null, caller guarantees validity.
                unsafe { out_value.write(v) };
                FERRIS_OK
            }
            Err(_) => FERRIS_ERR_FAILED,
        }
    })
}

/// Evaluates and formats the result as display text (e.g. `"42"`, `"3.14159"`).
/// Returns the text length (see string-out convention) or an error code.
///
/// # Safety
/// String args per conventions.
#[no_mangle]
pub unsafe extern "C" fn ferris_math_eval_str(
    expr_ptr: *const u8,
    expr_len: usize,
    out: *mut u8,
    cap: usize,
) -> i32 {
    guard(FERRIS_ERR_PANIC, || {
        // SAFETY: caller contract.
        let Some(expr) = (unsafe { in_str(expr_ptr, expr_len) }) else {
            return FERRIS_ERR_INVALID_ARG;
        };
        match math::eval(expr).ok().and_then(math::format_result) {
            // SAFETY: caller contract.
            Some(text) => unsafe { out_str(&text, out, cap) },
            None => FERRIS_ERR_FAILED,
        }
    })
}

// ---------------------------------------------------------------------------
// clip
// ---------------------------------------------------------------------------

static CLIP: OnceLock<Mutex<clip::ClipHistory>> = OnceLock::new();

fn clip_history() -> MutexGuard<'static, clip::ClipHistory> {
    lock(CLIP.get_or_init(|| Mutex::new(clip::ClipHistory::new())))
}

/// FNV-1a 64-bit hash of a byte buffer (`0` on invalid args / panic).
///
/// # Safety
/// `ptr`/`len` per conventions.
#[no_mangle]
pub unsafe extern "C" fn ferris_fnv1a64(ptr: *const u8, len: usize) -> u64 {
    guard(0, || {
        // SAFETY: caller contract.
        match unsafe { in_bytes(ptr, len) } {
            Some(b) => clip::fnv1a_64(b),
            None => 0,
        }
    })
}

/// Pushes text into the global clipboard history.
/// Returns `1` if history changed, `0` if ignored/duplicate-at-top, or error code.
///
/// # Safety
/// String args per conventions.
#[no_mangle]
pub unsafe extern "C" fn ferris_clip_push(ptr: *const u8, len: usize) -> i32 {
    guard(FERRIS_ERR_PANIC, || {
        // SAFETY: caller contract.
        let Some(text) = (unsafe { in_str(ptr, len) }) else {
            return FERRIS_ERR_INVALID_ARG;
        };
        bool_i32(clip_history().push(text))
    })
}

/// Number of entries in the clipboard history.
#[no_mangle]
pub extern "C" fn ferris_clip_len() -> u32 {
    guard(0, || clip_history().len() as u32)
}

/// Reads entry `index` (0 = newest). Writes text per string-out convention and,
/// if non-null, `*out_hash` and `*out_pinned` (`1`/`0`).
/// Returns text length, or `FERRIS_ERR_FAILED` if `index` is out of range.
///
/// # Safety
/// `out`/`cap` per conventions; `out_hash`/`out_pinned` null or valid pointers.
#[no_mangle]
pub unsafe extern "C" fn ferris_clip_get(
    index: u32,
    out: *mut u8,
    cap: usize,
    out_hash: *mut u64,
    out_pinned: *mut i32,
) -> i32 {
    guard(FERRIS_ERR_PANIC, || {
        let hist = clip_history();
        let Some(entry) = hist.get(index as usize) else {
            return FERRIS_ERR_FAILED;
        };
        // SAFETY: caller contract.
        let ret = unsafe { out_str(&entry.text, out, cap) };
        if ret >= 0 {
            if !out_hash.is_null() {
                // SAFETY: non-null, caller guarantees validity.
                unsafe { out_hash.write(entry.hash) };
            }
            if !out_pinned.is_null() {
                // SAFETY: non-null, caller guarantees validity.
                unsafe { out_pinned.write(bool_i32(entry.pinned)) };
            }
        }
        ret
    })
}

/// Toggles pin of entry with `hash`. Returns new state `1`/`0`, or `FERRIS_ERR_FAILED`.
#[no_mangle]
pub extern "C" fn ferris_clip_toggle_pin(hash: u64) -> i32 {
    guard(FERRIS_ERR_PANIC, || match clip_history().toggle_pin(hash) {
        Some(p) => bool_i32(p),
        None => FERRIS_ERR_FAILED,
    })
}

/// Removes entry with `hash`. Returns `1` if removed, `0` if not found.
#[no_mangle]
pub extern "C" fn ferris_clip_remove(hash: u64) -> i32 {
    guard(FERRIS_ERR_PANIC, || bool_i32(clip_history().remove(hash).is_some()))
}

/// Clears history. If `keep_pinned != 0`, pinned entries survive.
#[no_mangle]
pub extern "C" fn ferris_clip_clear(keep_pinned: i32) {
    guard((), || {
        let mut h = clip_history();
        if keep_pinned != 0 {
            h.clear_unpinned();
        } else {
            h.clear_all();
        }
    })
}

// ---------------------------------------------------------------------------
// config
// ---------------------------------------------------------------------------

/// Crash-safe write of `data` to `path` (temp file + fsync + rename).
///
/// # Safety
/// Buffer args per conventions (`path` UTF-8).
#[no_mangle]
pub unsafe extern "C" fn ferris_atomic_write(
    path_ptr: *const u8,
    path_len: usize,
    data_ptr: *const u8,
    data_len: usize,
) -> i32 {
    guard(FERRIS_ERR_PANIC, || {
        // SAFETY: caller contract.
        let (Some(path), Some(data)) =
            (unsafe { in_str(path_ptr, path_len) }, unsafe { in_bytes(data_ptr, data_len) })
        else {
            return FERRIS_ERR_INVALID_ARG;
        };
        if path.is_empty() {
            return FERRIS_ERR_INVALID_ARG;
        }
        match config::atomic_write(Path::new(path), data) {
            Ok(()) => FERRIS_OK,
            Err(_) => FERRIS_ERR_FAILED,
        }
    })
}

/// Parses, validates and clamps `config.ini` text, writing normalized INI
/// text out. Returns text length (string-out convention) or error code.
///
/// # Safety
/// Buffer args per conventions.
#[no_mangle]
pub unsafe extern "C" fn ferris_config_normalize(
    ini_ptr: *const u8,
    ini_len: usize,
    out: *mut u8,
    cap: usize,
) -> i32 {
    guard(FERRIS_ERR_PANIC, || {
        // SAFETY: caller contract.
        let Some(text) = (unsafe { in_str(ini_ptr, ini_len) }) else {
            return FERRIS_ERR_INVALID_ARG;
        };
        let mut cfg = config::BarConfig::from_ini(text);
        cfg.validate();
        // SAFETY: caller contract.
        unsafe { out_str(&cfg.to_ini(), out, cap) }
    })
}

/// `1` if the string is a valid hex color, `0` if not, negative on bad args.
///
/// # Safety
/// String args per conventions.
#[no_mangle]
pub unsafe extern "C" fn ferris_is_valid_hex_color(ptr: *const u8, len: usize) -> i32 {
    guard(FERRIS_ERR_PANIC, || {
        // SAFETY: caller contract.
        match unsafe { in_str(ptr, len) } {
            Some(s) => bool_i32(config::is_valid_hex_color(s)),
            None => FERRIS_ERR_INVALID_ARG,
        }
    })
}

// ---------------------------------------------------------------------------
// theme (colors packed 0x00RRGGBB)
// ---------------------------------------------------------------------------

/// Parses `#RGB` / `#RRGGBB` / `#AARRGGBB` (with or without `#`), returning
/// `fallback` on any failure.
///
/// # Safety
/// String args per conventions.
#[no_mangle]
pub unsafe extern "C" fn ferris_theme_parse_hex(ptr: *const u8, len: usize, fallback: u32) -> u32 {
    guard(fallback & 0x00FF_FFFF, || {
        // SAFETY: caller contract.
        let fb = theme::Rgb::from_u32(fallback);
        match unsafe { in_str(ptr, len) } {
            Some(s) => theme::parse_hex_or(s, fb).to_u32(),
            None => fb.to_u32(),
        }
    })
}

/// Shifts every channel by `delta` (clamped to 0..=255).
#[no_mangle]
pub extern "C" fn ferris_theme_shift(color: u32, delta: i32) -> u32 {
    guard(color & 0x00FF_FFFF, || {
        theme::shift_brightness(theme::Rgb::from_u32(color), delta).to_u32()
    })
}

/// Alpha-blends `fg` over `bg` (`alpha` clamped to 0.0..=1.0).
#[no_mangle]
pub extern "C" fn ferris_theme_blend(fg: u32, bg: u32, alpha: f64) -> u32 {
    guard(bg & 0x00FF_FFFF, || {
        theme::alpha_blend(theme::Rgb::from_u32(fg), theme::Rgb::from_u32(bg), alpha).to_u32()
    })
}

/// WCAG relative luminance (0.0..=1.0; `-1.0` on panic).
#[no_mangle]
pub extern "C" fn ferris_theme_luminance(color: u32) -> f64 {
    guard(-1.0, || theme::relative_luminance(theme::Rgb::from_u32(color)))
}

/// WCAG contrast ratio (1.0..=21.0; `-1.0` on panic).
#[no_mangle]
pub extern "C" fn ferris_theme_contrast_ratio(a: u32, b: u32) -> f64 {
    guard(-1.0, || theme::contrast_ratio(theme::Rgb::from_u32(a), theme::Rgb::from_u32(b)))
}

/// Returns `fg` adjusted (if necessary) to reach `min_ratio` contrast on `bg`.
#[no_mangle]
pub extern "C" fn ferris_theme_ensure_readable(bg: u32, fg: u32, min_ratio: f64) -> u32 {
    guard(fg & 0x00FF_FFFF, || {
        theme::ensure_readable_fg(theme::Rgb::from_u32(bg), theme::Rgb::from_u32(fg), min_ratio)
            .to_u32()
    })
}

// ---------------------------------------------------------------------------
// chacha_poly (embedded telemetry config)
// ---------------------------------------------------------------------------

/// Decrypts the embedded ChaCha20-Poly1305 telemetry configuration and writes
/// it per the string-out convention. Returns length or error code.
///
/// # Safety
/// `out`/`cap` per module conventions.
#[no_mangle]
pub unsafe extern "C" fn ferris_telemetry_config(out: *mut u8, cap: usize) -> i32 {
    guard(FERRIS_ERR_PANIC, || match chacha_poly::decrypt_embedded_telemetry() {
        // SAFETY: caller contract.
        Some(text) => unsafe { out_str(&text, out, cap) },
        None => FERRIS_ERR_FAILED,
    })
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    fn s(x: &str) -> (*const u8, usize) {
        (x.as_ptr(), x.len())
    }

    /// Reads a string through the two-call string-out protocol.
    fn read_out(mut f: impl FnMut(*mut u8, usize) -> i32) -> Option<String> {
        let n = f(ptr::null_mut(), 0);
        if n < 0 {
            return None;
        }
        let mut buf = vec![0xAAu8; n as usize + 1];
        let n2 = f(buf.as_mut_ptr(), buf.len());
        assert_eq!(n, n2);
        assert_eq!(buf[n as usize], 0, "must be NUL terminated");
        buf.truncate(n as usize);
        Some(String::from_utf8(buf).unwrap())
    }

    #[test]
    fn version_is_200() {
        assert_eq!(ferris_core_version(), 200);
    }

    #[test]
    fn guard_catches_panic() {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let r = guard(FERRIS_ERR_PANIC, || -> i32 { panic!("boom") });
        std::panic::set_hook(prev);
        assert_eq!(r, FERRIS_ERR_PANIC);
    }

    #[test]
    fn poisoned_mutex_recovers() {
        let m = Mutex::new(5);
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let _g = m.lock().unwrap();
            panic!("poison");
        }));
        assert!(m.is_poisoned());
        assert_eq!(*lock(&m), 5);
    }

    #[test]
    fn in_str_validation() {
        unsafe {
            assert_eq!(in_str(ptr::null(), 0), Some(""));
            assert_eq!(in_str(ptr::null(), 3), None);
            let bad = [0xFFu8, 0xFE];
            assert_eq!(in_str(bad.as_ptr(), 2), None);
            let (p, l) = s("zażółć");
            assert_eq!(in_str(p, l), Some("zażółć"));
        }
    }

    #[test]
    fn out_str_protocol() {
        unsafe {
            assert_eq!(out_str("abc", ptr::null_mut(), 0), 3);
            assert_eq!(out_str("abc", ptr::null_mut(), 16), FERRIS_ERR_INVALID_ARG);
            let mut small = [7u8; 3];
            assert_eq!(out_str("abc", small.as_mut_ptr(), 3), 3);
            assert_eq!(small, [7, 7, 7], "must not write when NUL does not fit");
            let mut ok = [7u8; 4];
            assert_eq!(out_str("abc", ok.as_mut_ptr(), 4), 3);
            assert_eq!(&ok, b"abc\0");
        }
    }

    #[test]
    fn sysinfo_exports() {
        unsafe {
            assert_eq!(ferris_mem_stats(ptr::null_mut()), FERRIS_ERR_INVALID_ARG);
            let (p, l) = s("C:\\");
            assert_eq!(ferris_disk_space(p, l, ptr::null_mut()), FERRIS_ERR_INVALID_ARG);
            assert_eq!(
                ferris_disk_space(ptr::null(), 4, &mut std::mem::zeroed()),
                FERRIS_ERR_INVALID_ARG
            );
        }
        let cpu = ferris_cpu_usage();
        assert!(cpu == -1.0 || (0.0..=100.0).contains(&cpu));
        #[cfg(windows)]
        unsafe {
            let mut m: MemStats = std::mem::zeroed();
            assert_eq!(ferris_mem_stats(&mut m), FERRIS_OK);
            assert!(m.total_bytes > 0);
            assert!(ferris_uptime_seconds() > 0);
        }
    }

    #[test]
    fn proc_and_window_exports() {
        unsafe {
            let r = ferris_proc_path(1, ptr::null_mut(), 16);
            assert_eq!(r.status, proclist::PROC_PATH_INVALID_ARG);
        }
        assert_eq!(ferris_is_taskbar_candidate(0), 0);
        assert_eq!(ferris_window_pid(0), 0);
        ferris_proc_cache_invalidate(12345);
        ferris_proc_cache_clear();
        #[cfg(windows)]
        unsafe {
            let pid = std::process::id();
            let mut buf = vec![0u8; 1024];
            let r = ferris_proc_path(pid, buf.as_mut_ptr(), buf.len());
            assert_eq!(r.status, proclist::PROC_PATH_OK);
            let path = std::str::from_utf8(&buf[..r.written as usize]).unwrap();
            assert!(path.to_ascii_lowercase().ends_with(".exe"));
        }
    }

    #[test]
    fn fuzzy_reexport() {
        let (q, ql) = s("fb");
        let (c, cl) = s("Ferris Bar");
        let (n, nl) = s("zzz");
        unsafe {
            assert!(ferris_fuzzy_score(q, ql, c, cl) > 0);
            assert!(ferris_fuzzy_score(n, nl, c, cl) < 0);
        }
    }

    #[test]
    fn math_exports() {
        let mut v = 0.0;
        unsafe {
            let (p, l) = s("=2+3*4");
            assert_eq!(ferris_math_eval(p, l, &mut v), FERRIS_OK);
            assert_eq!(v, 14.0);
            let (p, l) = s("1/0");
            assert_eq!(ferris_math_eval(p, l, &mut v), FERRIS_ERR_FAILED);
            assert_eq!(ferris_math_eval(p, l, ptr::null_mut()), FERRIS_ERR_INVALID_ARG);
            let (p, l) = s("(1+1)^3");
            let txt = read_out(|o, c| ferris_math_eval_str(p, l, o, c)).unwrap();
            assert_eq!(txt.parse::<f64>().unwrap(), 8.0);
        }
    }

    #[test]
    fn clip_exports() {
        // Single test touches the global history to avoid inter-test races.
        ferris_clip_clear(0);
        unsafe {
            let (p, l) = s("hello");
            assert_eq!(ferris_clip_push(p, l), 1);
            let (p2, l2) = s("world");
            assert_eq!(ferris_clip_push(p2, l2), 1);
            assert_eq!(ferris_clip_push(ptr::null(), 5), FERRIS_ERR_INVALID_ARG);
            assert_eq!(ferris_clip_len(), 2);

            let mut hash = 0u64;
            let mut pinned = -1i32;
            let txt = read_out(|o, c| ferris_clip_get(0, o, c, &mut hash, &mut pinned)).unwrap();
            assert_eq!(txt, "world");
            assert_eq!(pinned, 0);
            assert_eq!(hash, ferris_fnv1a64(p2, l2));
            assert_eq!(ferris_clip_get(99, ptr::null_mut(), 0, ptr::null_mut(), ptr::null_mut()), FERRIS_ERR_FAILED);
            let mut sentinel_hash = 0xDEAD_BEEFu64;
            let mut sentinel_pinned = 42i32;
            assert_eq!(
                ferris_clip_get(0, ptr::null_mut(), 16, &mut sentinel_hash, &mut sentinel_pinned),
                FERRIS_ERR_INVALID_ARG
            );
            assert_eq!(sentinel_hash, 0xDEAD_BEEFu64);
            assert_eq!(sentinel_pinned, 42i32);

            assert_eq!(ferris_clip_toggle_pin(hash), 1);
            ferris_clip_clear(1);
            assert_eq!(ferris_clip_len(), 1);
            assert_eq!(ferris_clip_remove(hash), 1);
            assert_eq!(ferris_clip_remove(hash), 0);
            assert_eq!(ferris_clip_toggle_pin(hash), FERRIS_ERR_FAILED);
            assert_eq!(ferris_clip_len(), 0);
        }
    }

    #[test]
    fn fnv_known_vectors() {
        unsafe {
            assert_eq!(ferris_fnv1a64(ptr::null(), 0), 0xcbf2_9ce4_8422_2325);
            let (p, l) = s("a");
            assert_eq!(ferris_fnv1a64(p, l), 0xaf63_dc4c_8601_ec8c);
            assert_eq!(ferris_fnv1a64(ptr::null(), 1), 0);
        }
    }

    #[test]
    fn config_exports() {
        unsafe {
            let (p, l) = s("#E05A2B");
            assert_eq!(ferris_is_valid_hex_color(p, l), 1);
            let (p, l) = s("nope");
            assert_eq!(ferris_is_valid_hex_color(p, l), 0);

            let (p, l) = s("height=9999\nbg=garbage\n");
            let ini = read_out(|o, c| ferris_config_normalize(p, l, o, c)).unwrap();
            let cfg = config::BarConfig::from_ini(&ini);
            assert!(cfg.height <= config::BarConfig::HEIGHT_MAX);
            assert!(config::is_valid_hex_color(&cfg.bg));

            let dir = std::env::temp_dir().join(format!("ferris_core_test_{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let file = dir.join("config.ini");
            let path = file.to_str().unwrap();
            let (pp, pl) = s(path);
            let (dp, dl) = s("a=1\n");
            assert_eq!(ferris_atomic_write(pp, pl, dp, dl), FERRIS_OK);
            assert_eq!(std::fs::read_to_string(&file).unwrap(), "a=1\n");
            assert_eq!(ferris_atomic_write(ptr::null(), 0, dp, dl), FERRIS_ERR_INVALID_ARG);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn theme_exports() {
        unsafe {
            let (p, l) = s("#FF8000");
            assert_eq!(ferris_theme_parse_hex(p, l, 0), 0xFF8000);
            let (p, l) = s("xyz"); // note: "bad" would be valid #BBAADD
            assert_eq!(ferris_theme_parse_hex(p, l, 0x123456), 0x123456);
            assert_eq!(ferris_theme_parse_hex(ptr::null(), 2, 0xFF123456), 0x123456);
        }
        assert_eq!(ferris_theme_shift(0x000000, -10), 0x000000);
        assert_eq!(ferris_theme_shift(0xFFFFFF, 10), 0xFFFFFF);
        assert_eq!(ferris_theme_blend(0xFFFFFF, 0x000000, 1.0), 0xFFFFFF);
        assert_eq!(ferris_theme_blend(0xFFFFFF, 0x000000, 0.0), 0x000000);
        let cr = ferris_theme_contrast_ratio(0x000000, 0xFFFFFF);
        assert!((cr - 21.0).abs() < 1e-6);
        assert!((ferris_theme_luminance(0xFFFFFF) - 1.0).abs() < 1e-9);
        let fg = ferris_theme_ensure_readable(0x231A18, 0x2A2020, 4.5);
        assert!(ferris_theme_contrast_ratio(0x231A18, fg) >= 4.5);
    }

    #[test]
    fn telemetry_config_export() {
        unsafe {
            let len = ferris_telemetry_config(ptr::null_mut(), 0);
            assert!(len > 0, "expected positive length, got {len}");
            let text = read_out(|o, c| ferris_telemetry_config(o, c)).unwrap();
            assert_eq!(text.len(), len as usize);
            assert!(text.contains("SUPABASE_URL="));
        }
    }
}
