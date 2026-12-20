//! Fast, panic-safe Windows process image path inspection with RAII handle
//! management, a bounded LRU-like PID cache, and an FFI-ready UTF-8 buffer API.
//!
//! Zero external crates: uses only `std` and direct `kernel32` bindings.

use std::sync::{Mutex, OnceLock};

/// Default maximum number of PID entries held in the global cache.
pub const DEFAULT_CACHE_CAPACITY: usize = 256;

/// Status code: UTF-8 path (and trailing NUL byte) written into caller buffer.
pub const PROC_PATH_OK: i32 = 0;
/// Status code: caller buffer was too small; `required` holds bytes needed (including NUL).
pub const PROC_PATH_BUFFER_TOO_SMALL: i32 = 1;
/// Status code: invalid argument (`pid == 0` or null buffer pointer with non-zero capacity).
pub const PROC_PATH_INVALID_ARG: i32 = -1;
/// Status code: process handle could not be opened or image path could not be queried.
pub const PROC_PATH_NOT_FOUND: i32 = -2;

/// FFI-ready result descriptor for writing a process path into a caller buffer.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcPathResult {
    /// One of `PROC_PATH_OK`, `PROC_PATH_BUFFER_TOO_SMALL`, `PROC_PATH_INVALID_ARG`,
    /// or `PROC_PATH_NOT_FOUND`.
    pub status: i32,
    /// Number of UTF-8 bytes written (excluding the trailing NUL byte).
    pub written: u32,
    /// Total bytes required to hold the full UTF-8 path plus trailing NUL byte.
    pub required: u32,
}

impl ProcPathResult {
    #[inline]
    pub const fn ok(written: u32, required: u32) -> Self {
        Self {
            status: PROC_PATH_OK,
            written,
            required,
        }
    }

    #[inline]
    pub const fn buffer_too_small(required: u32) -> Self {
        Self {
            status: PROC_PATH_BUFFER_TOO_SMALL,
            written: 0,
            required,
        }
    }

    #[inline]
    pub const fn invalid_arg() -> Self {
        Self {
            status: PROC_PATH_INVALID_ARG,
            written: 0,
            required: 0,
        }
    }

    #[inline]
    pub const fn not_found() -> Self {
        Self {
            status: PROC_PATH_NOT_FOUND,
            written: 0,
            required: 0,
        }
    }
}

#[cfg(windows)]
mod win32 {
    use std::ffi::c_void;

    pub type Handle = *mut c_void;
    pub type Dword = u32;
    pub type Bool = i32;

    pub const PROCESS_QUERY_LIMITED_INFORMATION: Dword = 0x1000;
    pub const ERROR_INSUFFICIENT_BUFFER: Dword = 122;
    pub const INVALID_HANDLE_VALUE: isize = -1;

    #[link(name = "kernel32")]
    extern "system" {
        pub fn OpenProcess(
            dw_desired_access: Dword,
            b_inherit_handle: Bool,
            dw_process_id: Dword,
        ) -> Handle;

        pub fn QueryFullProcessImageNameW(
            h_process: Handle,
            dw_flags: Dword,
            lp_exe_name: *mut u16,
            lpdw_size: *mut Dword,
        ) -> Bool;

        pub fn CloseHandle(h_object: Handle) -> Bool;

        pub fn GetLastError() -> Dword;
    }

    /// RAII guard for a Win32 `HANDLE`. Automatically calls `CloseHandle` on drop
    /// if the handle is non-null and not `INVALID_HANDLE_VALUE`.
    #[derive(Debug)]
    pub struct HandleGuard(Handle);

    impl HandleGuard {
        /// Wraps a raw handle. Returns `None` if null or `INVALID_HANDLE_VALUE`.
        #[inline]
        pub fn new(raw: Handle) -> Option<Self> {
            if raw.is_null() || (raw as isize) == INVALID_HANDLE_VALUE {
                None
            } else {
                Some(Self(raw))
            }
        }

        /// Returns the underlying raw handle for Win32 calls.
        #[inline]
        pub fn as_raw(&self) -> Handle {
            self.0
        }
    }

    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() && (self.0 as isize) != INVALID_HANDLE_VALUE {
                // SAFETY: `self.0` is owned exclusively by this guard and valid to close once.
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }
}

/// Resolves the full executable image path for `pid` using
/// `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` and `QueryFullProcessImageNameW`.
///
/// Returns `None` for `pid == 0`, inaccessible/exited processes, or non-Windows platforms.
#[cfg(windows)]
pub fn resolve_pid_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }

    // SAFETY: Standard Win32 call; returned handle is immediately wrapped in RAII `HandleGuard`.
    let raw = unsafe { win32::OpenProcess(win32::PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    let handle = win32::HandleGuard::new(raw)?;

    // Fast path: stack buffer covers virtually all Windows paths (MAX_PATH = 260).
    let mut stack_buf = [0u16; 512];
    let mut len: u32 = stack_buf.len() as u32;

    // SAFETY: `handle` is valid, `stack_buf` has capacity `len` UTF-16 code units.
    let ok = unsafe {
        win32::QueryFullProcessImageNameW(handle.as_raw(), 0, stack_buf.as_mut_ptr(), &mut len)
    };
    if ok != 0 {
        let actual = (len as usize).min(stack_buf.len());
        return Some(String::from_utf16_lossy(&stack_buf[..actual]));
    }

    // Fallback for extended-length paths (> 512 UTF-16 code units).
    // SAFETY: `GetLastError` is thread-local and has no preconditions.
    if unsafe { win32::GetLastError() } != win32::ERROR_INSUFFICIENT_BUFFER {
        return None;
    }

    let mut cap: usize = 1024;
    const MAX_CAP: usize = 32768;
    while cap <= MAX_CAP {
        let mut heap_buf = vec![0u16; cap];
        let mut hlen: u32 = cap as u32;

        // SAFETY: `handle` is valid, `heap_buf` has capacity `hlen` UTF-16 code units.
        let ok = unsafe {
            win32::QueryFullProcessImageNameW(handle.as_raw(), 0, heap_buf.as_mut_ptr(), &mut hlen)
        };
        if ok != 0 {
            let actual = (hlen as usize).min(heap_buf.len());
            return Some(String::from_utf16_lossy(&heap_buf[..actual]));
        }

        // SAFETY: `GetLastError` is thread-local and has no preconditions.
        if unsafe { win32::GetLastError() } != win32::ERROR_INSUFFICIENT_BUFFER {
            return None;
        }
        cap = cap.saturating_mul(2);
    }

    None
}

/// Non-Windows fallback that always returns `None`.
#[cfg(not(windows))]
pub fn resolve_pid_path(_pid: u32) -> Option<String> {
    None
}

#[derive(Debug, Clone)]
struct CacheEntry {
    pid: u32,
    path: String,
    last_used: u64,
}

/// Bounded LRU-like cache mapping process IDs (`u32`) to resolved image paths (`String`).
///
/// Evicts the least-recently-used entry when inserting past `capacity`.
/// Designed for desktop taskbar workloads (typically < 256 active processes) with
/// zero external dependencies and compact linear storage.
#[derive(Debug)]
pub struct PidCache {
    capacity: usize,
    tick: u64,
    entries: Vec<CacheEntry>,
}

impl PidCache {
    /// Creates a new bounded `PidCache` with the given maximum entry count.
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            tick: 0,
            entries: Vec::with_capacity(capacity.min(256)),
        }
    }

    /// Returns the maximum number of entries this cache can hold.
    #[inline]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Returns the current number of cached entries.
    #[inline]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the cache contains no entries.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Removes all cached entries.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.tick = 0;
    }

    /// Looks up `pid`, refreshing its LRU timestamp on a hit.
    pub fn get(&mut self, pid: u32) -> Option<&str> {
        if let Some(idx) = self.entries.iter().position(|e| e.pid == pid) {
            self.tick = self.tick.wrapping_add(1);
            self.entries[idx].last_used = self.tick;
            Some(self.entries[idx].path.as_str())
        } else {
            None
        }
    }

    /// Inserts or updates the cached path for `pid`, evicting the LRU entry if full.
    pub fn insert(&mut self, pid: u32, path: String) {
        if self.capacity == 0 || pid == 0 {
            return;
        }
        self.tick = self.tick.wrapping_add(1);
        let now = self.tick;

        if let Some(entry) = self.entries.iter_mut().find(|e| e.pid == pid) {
            entry.path = path;
            entry.last_used = now;
            return;
        }

        if self.entries.len() >= self.capacity {
            if let Some((evict_idx, _)) = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(_, e)| e.last_used)
            {
                self.entries[evict_idx] = CacheEntry {
                    pid,
                    path,
                    last_used: now,
                };
                return;
            }
        }

        self.entries.push(CacheEntry {
            pid,
            path,
            last_used: now,
        });
    }

    /// Removes `pid` from the cache, returning its previously cached path if present.
    pub fn remove(&mut self, pid: u32) -> Option<String> {
        if let Some(idx) = self.entries.iter().position(|e| e.pid == pid) {
            Some(self.entries.swap_remove(idx).path)
        } else {
            None
        }
    }

    /// Returns the cached path for `pid`, or resolves it with `resolve_pid_path` and caches it.
    pub fn get_or_resolve(&mut self, pid: u32) -> Option<String> {
        if pid == 0 {
            return None;
        }
        if let Some(cached) = self.get(pid) {
            return Some(cached.to_owned());
        }
        let resolved = resolve_pid_path(pid)?;
        self.insert(pid, resolved.clone());
        Some(resolved)
    }
}

fn global_cache() -> &'static Mutex<PidCache> {
    static CACHE: OnceLock<Mutex<PidCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(PidCache::new(DEFAULT_CACHE_CAPACITY)))
}

/// Resolves `pid`'s executable image path using the shared bounded LRU cache.
pub fn resolve_pid_path_cached(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    let mut cache = global_cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    cache.get_or_resolve(pid)
}

/// Evicts a single PID from the shared cache (e.g., after a process exits).
pub fn invalidate_cached_pid(pid: u32) {
    let mut cache = global_cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    cache.remove(pid);
}

/// Clears all entries from the shared PID cache.
pub fn clear_pid_cache() {
    let mut cache = global_cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    cache.clear();
}

/// Copies a UTF-8 path and trailing NUL terminator into `out`.
///
/// If `out` is too small for `path.len() + 1`, nothing is truncated mid-character;
/// `PROC_PATH_BUFFER_TOO_SMALL` is returned with `required` set to `path.len() + 1`.
pub fn copy_path_utf8(path: &str, out: &mut [u8]) -> ProcPathResult {
    let bytes = path.as_bytes();
    let required = match bytes.len().checked_add(1) {
        Some(n) if n <= u32::MAX as usize => n,
        _ => return ProcPathResult::invalid_arg(),
    };

    if out.len() < required {
        if !out.is_empty() {
            out[0] = 0;
        }
        return ProcPathResult::buffer_too_small(required as u32);
    }

    out[..bytes.len()].copy_from_slice(bytes);
    out[bytes.len()] = 0;
    ProcPathResult::ok(bytes.len() as u32, required as u32)
}

/// Safe helper that resolves `pid` (via the bounded cache) and writes its UTF-8
/// path (plus trailing NUL byte) into `out`.
pub fn write_pid_path_to_buf(pid: u32, out: &mut [u8]) -> ProcPathResult {
    if pid == 0 {
        return ProcPathResult::invalid_arg();
    }
    match resolve_pid_path_cached(pid) {
        Some(path) => copy_path_utf8(&path, out),
        None => ProcPathResult::not_found(),
    }
}

/// FFI-ready helper writing `pid`'s NUL-terminated UTF-8 image path into a caller buffer.
///
/// # Safety
/// If `out_cap > 0`, `out_ptr` must be valid for writes of `out_cap` bytes and must not
/// alias any live Rust reference. Passing `out_ptr = null` with `out_cap == 0` is safe
/// and can be used to query the required buffer size.
pub unsafe fn write_pid_path_raw(pid: u32, out_ptr: *mut u8, out_cap: usize) -> ProcPathResult {
    if pid == 0 {
        return ProcPathResult::invalid_arg();
    }
    if out_cap > 0 && out_ptr.is_null() {
        return ProcPathResult::invalid_arg();
    }
    if out_cap == 0 {
        return match resolve_pid_path_cached(pid) {
            Some(path) => copy_path_utf8(&path, &mut []),
            None => ProcPathResult::not_found(),
        };
    }

    // SAFETY: Caller guarantees `out_ptr` is valid for `out_cap` writable bytes.
    let buf = unsafe { std::slice::from_raw_parts_mut(out_ptr, out_cap) };
    write_pid_path_to_buf(pid, buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pid_cache_insert_get_and_update() {
        let mut cache = PidCache::new(4);
        assert!(cache.is_empty());
        assert_eq!(cache.capacity(), 4);

        cache.insert(10, "C:\\a.exe".to_owned());
        cache.insert(20, "C:\\b.exe".to_owned());
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get(10), Some("C:\\a.exe"));
        assert_eq!(cache.get(20), Some("C:\\b.exe"));
        assert_eq!(cache.get(99), None);

        cache.insert(10, "C:\\a_new.exe".to_owned());
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get(10), Some("C:\\a_new.exe"));
    }

    #[test]
    fn pid_cache_evicts_least_recently_used() {
        let mut cache = PidCache::new(2);
        cache.insert(1, "one.exe".to_owned());
        cache.insert(2, "two.exe".to_owned());

        // Touch PID 1 so PID 2 becomes least recently used.
        assert_eq!(cache.get(1), Some("one.exe"));

        cache.insert(3, "three.exe".to_owned());
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get(1), Some("one.exe"));
        assert_eq!(cache.get(2), None);
        assert_eq!(cache.get(3), Some("three.exe"));
    }

    #[test]
    fn pid_cache_remove_clear_and_zero_capacity() {
        let mut cache = PidCache::new(3);
        cache.insert(5, "five.exe".to_owned());
        assert_eq!(cache.remove(5).as_deref(), Some("five.exe"));
        assert!(cache.is_empty());

        cache.insert(6, "six.exe".to_owned());
        cache.clear();
        assert!(cache.is_empty());

        let mut zero = PidCache::new(0);
        zero.insert(1, "ignored.exe".to_owned());
        assert!(zero.is_empty());
        assert_eq!(zero.get(1), None);
    }

    #[test]
    fn copy_path_utf8_exact_fit_and_too_small() {
        let path = "C:\\Program Files\\żółć.exe";
        let expected_len = path.len();
        let mut buf = vec![0xAAu8; expected_len + 1];

        let res = copy_path_utf8(path, &mut buf);
        assert_eq!(res.status, PROC_PATH_OK);
        assert_eq!(res.written as usize, expected_len);
        assert_eq!(res.required as usize, expected_len + 1);
        assert_eq!(&buf[..expected_len], path.as_bytes());
        assert_eq!(buf[expected_len], 0);

        let mut small = vec![0xAAu8; expected_len];
        let res_small = copy_path_utf8(path, &mut small);
        assert_eq!(res_small.status, PROC_PATH_BUFFER_TOO_SMALL);
        assert_eq!(res_small.written, 0);
        assert_eq!(res_small.required as usize, expected_len + 1);
        assert_eq!(small[0], 0);

        let res_empty = copy_path_utf8(path, &mut []);
        assert_eq!(res_empty.status, PROC_PATH_BUFFER_TOO_SMALL);
        assert_eq!(res_empty.required as usize, expected_len + 1);
    }

    #[test]
    fn resolve_pid_zero_and_invalid_raw_args() {
        assert_eq!(resolve_pid_path(0), None);
        assert_eq!(resolve_pid_path_cached(0), None);

        let mut buf = [0u8; 64];
        assert_eq!(write_pid_path_to_buf(0, &mut buf).status, PROC_PATH_INVALID_ARG);

        // SAFETY: null pointer is explicitly handled when out_cap > 0.
        let null_res = unsafe { write_pid_path_raw(std::process::id(), std::ptr::null_mut(), 16) };
        assert_eq!(null_res.status, PROC_PATH_INVALID_ARG);
    }

    #[cfg(windows)]
    #[test]
    fn handle_guard_rejects_null_and_invalid() {
        assert!(win32::HandleGuard::new(std::ptr::null_mut()).is_none());
        assert!(win32::HandleGuard::new(win32::INVALID_HANDLE_VALUE as win32::Handle).is_none());
    }

    #[cfg(windows)]
    #[test]
    fn resolve_current_process_path_and_ffi_buffer() {
        let pid = std::process::id();
        let expected = std::env::current_exe().expect("current_exe should succeed");

        let resolved = resolve_pid_path(pid).expect("should resolve current process path");
        assert!(
            resolved.eq_ignore_ascii_case(&expected.to_string_lossy()),
            "resolved={resolved} expected={}",
            expected.display()
        );

        let cached = resolve_pid_path_cached(pid).expect("cached resolve should succeed");
        assert_eq!(cached, resolved);

        // Query required size with null pointer + 0 cap.
        // SAFETY: null pointer with zero capacity is explicitly documented as safe.
        let probe = unsafe { write_pid_path_raw(pid, std::ptr::null_mut(), 0) };
        assert_eq!(probe.status, PROC_PATH_BUFFER_TOO_SMALL);
        assert!(probe.required as usize >= resolved.len() + 1);

        let mut out = vec![0u8; probe.required as usize];
        // SAFETY: `out` has length `probe.required`.
        let written = unsafe { write_pid_path_raw(pid, out.as_mut_ptr(), out.len()) };
        assert_eq!(written.status, PROC_PATH_OK);
        assert_eq!(written.written as usize, resolved.len());
        assert_eq!(
            std::str::from_utf8(&out[..written.written as usize]).unwrap(),
            resolved
        );
        assert_eq!(out[written.written as usize], 0);
    }
}
