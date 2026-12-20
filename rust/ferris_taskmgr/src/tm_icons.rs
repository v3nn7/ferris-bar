//! Process icon cache and Win32 icon helpers for `ferris-taskmgr`.
//!
//! Zero external crates; uses `std` plus direct `kernel32`, `shell32`, and
//! `user32` FFI bindings.

use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::OsStr;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;

const MAX_CACHE_ENTRIES: usize = 256;

const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const SHGFI_ICON: u32 = 0x0000_0100;
const SHGFI_SMALLICON: u32 = 0x0000_0001;
const DI_NORMAL: u32 = 0x0003;
const TASKMGR_PATH: &str = r"C:\Windows\System32\taskmgr.exe";

#[repr(C)]
struct ShFileInfoW {
    h_icon: isize,
    i_icon: i32,
    dw_attributes: u32,
    sz_display_name: [u16; 260],
    sz_type_name: [u16; 80],
}

#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(desired_access: u32, inherit_handle: i32, process_id: u32) -> isize;
    fn CloseHandle(object: isize) -> i32;
    fn QueryFullProcessImageNameW(
        process: isize,
        flags: u32,
        exe_name: *mut u16,
        size: *mut u32,
    ) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn SHGetFileInfoW(
        psz_path: *const u16,
        file_attributes: u32,
        psfi: *mut ShFileInfoW,
        cb_file_info: u32,
        flags: u32,
    ) -> usize;
    fn ExtractIconExW(
        lpsz_file: *const u16,
        icon_index: i32,
        phicon_large: *mut isize,
        phicon_small: *mut isize,
        n_icons: u32,
    ) -> u32;
}

#[link(name = "user32")]
extern "system" {
    fn DestroyIcon(icon: isize) -> i32;
    fn DrawIconEx(
        hdc: isize,
        x_left: i32,
        y_top: i32,
        h_icon: isize,
        cx_width: i32,
        cy_width: i32,
        step_if_ani_cur: u32,
        hbr_flicker_free_draw: isize,
        flags: u32,
    ) -> i32;
}

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn destroy_icon(hicon: isize) {
    if hicon != 0 {
        unsafe {
            DestroyIcon(hicon);
        }
    }
}

/// Returns the full executable image path for `pid`, if accessible.
pub fn get_process_exe_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }

    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle == 0 {
        return None;
    }

    let mut buf = vec![0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) };
    unsafe {
        CloseHandle(handle);
    }

    if ok == 0 || len == 0 {
        return None;
    }

    buf.truncate(len as usize);
    Some(String::from_utf16_lossy(&buf))
}

fn load_small_icon(exe_path: &str) -> Option<isize> {
    let wide = to_wide_null(exe_path);
    let mut info: ShFileInfoW = unsafe { zeroed() };
    let res = unsafe {
        SHGetFileInfoW(
            wide.as_ptr(),
            0,
            &mut info,
            size_of::<ShFileInfoW>() as u32,
            SHGFI_ICON | SHGFI_SMALLICON,
        )
    };
    if res != 0 && info.h_icon != 0 {
        Some(info.h_icon)
    } else {
        None
    }
}

/// Loads `(big, small)` window icons from `C:\Windows\System32\taskmgr.exe`.
///
/// The caller owns any returned `HICON` handles and must free them with
/// `DestroyIcon`.
pub fn load_taskmgr_window_icon() -> (Option<isize>, Option<isize>) {
    let wide = to_wide_null(TASKMGR_PATH);
    let mut big: isize = 0;
    let mut small: isize = 0;
    let extracted = unsafe { ExtractIconExW(wide.as_ptr(), 0, &mut big, &mut small, 1) };
    if extracted == 0 {
        destroy_icon(big);
        destroy_icon(small);
        return (None, None);
    }
    (
        (big != 0).then_some(big),
        (small != 0).then_some(small),
    )
}

/// Draws `hicon` onto `hdc` at `(x, y)` scaled to `size x size`.
pub fn draw_icon(hdc: isize, hicon: isize, x: i32, y: i32, size: i32) {
    if hdc == 0 || hicon == 0 || size <= 0 {
        return;
    }
    unsafe {
        DrawIconEx(hdc, x, y, hicon, size, size, 0, 0, DI_NORMAL);
    }
}

/// Bounded FIFO cache of small process `HICON` handles keyed by lowercase exe path,
/// with a `pid -> Option<isize>` fast cache to avoid repeated `OpenProcess` /
/// `QueryFullProcessImageNameW` / `SHGetFileInfoW` calls during painting.
///
/// Holds at most 256 unique executable entries and destroys all cached icons on
/// `Drop` or `clear`.
pub struct ProcIconCache {
    by_path: HashMap<String, Option<isize>>,
    by_pid: HashMap<u32, Option<isize>>,
    order: VecDeque<String>,
}

impl Default for ProcIconCache {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcIconCache {
    /// Creates an empty icon cache.
    pub fn new() -> Self {
        Self {
            by_path: HashMap::new(),
            by_pid: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    /// Number of cached executable paths (including negative lookups).
    pub fn len(&self) -> usize {
        self.by_path.len()
    }

    /// Number of cached PID entries in the fast lookup table.
    #[allow(dead_code)]
    pub fn pid_cache_len(&self) -> usize {
        self.by_pid.len()
    }

    /// Returns `true` if the cache contains no entries.
    pub fn is_empty(&self) -> bool {
        self.by_path.is_empty()
    }

    /// Destroys all cached icon handles and empties both caches.
    pub fn clear(&mut self) {
        for hicon in self.by_path.values().flatten().copied() {
            destroy_icon(hicon);
        }
        self.by_path.clear();
        self.by_pid.clear();
        self.order.clear();
    }

    /// Removes entries for PIDs that are no longer alive from the PID fast cache.
    pub fn prune_dead_pids(&mut self, live_pids: &HashSet<u32>) {
        self.by_pid.retain(|pid, _| live_pids.contains(pid));
    }

    /// Returns a cached small `HICON` for `pid`, hitting the PID fast cache first
    /// and loading at most once per unique lowercase exe path.
    pub fn get_icon_for_pid(&mut self, pid: u32) -> Option<isize> {
        if let Some(&cached) = self.by_pid.get(&pid) {
            return cached;
        }
        let Some(exe_path) = get_process_exe_path(pid) else {
            self.by_pid.insert(pid, None);
            return None;
        };
        let key = exe_path.to_lowercase();
        let icon = if let Some(&cached) = self.by_path.get(&key) {
            cached
        } else {
            let loaded = load_small_icon(&exe_path);
            self.insert(key, loaded);
            loaded
        };
        self.by_pid.insert(pid, icon);
        icon
    }

    fn insert(&mut self, key: String, icon: Option<isize>) {
        if let Some(old) = self.by_path.insert(key.clone(), icon) {
            if let Some(h) = old {
                if icon != Some(h) {
                    self.by_pid.retain(|_, v| *v != Some(h));
                }
                destroy_icon(h);
            }
            return;
        }

        while self.by_path.len() > MAX_CACHE_ENTRIES {
            if let Some(evicted_key) = self.order.pop_front() {
                if let Some(Some(h)) = self.by_path.remove(&evicted_key) {
                    self.by_pid.retain(|_, v| *v != Some(h));
                    destroy_icon(h);
                }
            } else {
                break;
            }
        }
        self.order.push_back(key);
    }
}

impl Drop for ProcIconCache {
    fn drop(&mut self) {
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exe_path_for_self_and_pid_zero() {
        assert!(get_process_exe_path(0).is_none());
        let pid = std::process::id();
        let path = get_process_exe_path(pid).expect("current process exe path");
        assert!(path.to_lowercase().ends_with(".exe"), "unexpected path: {path}");
    }

    #[test]
    fn cache_reuses_handle_and_respects_cap() {
        let mut cache = ProcIconCache::new();
        assert!(cache.is_empty());

        let pid = std::process::id();
        let first = cache.get_icon_for_pid(pid);
        let second = cache.get_icon_for_pid(pid);
        assert_eq!(first, second);
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.pid_cache_len(), 1);
        assert!(first.is_some());

        // Negative lookup for PID 0 is cached in by_pid.
        assert!(cache.get_icon_for_pid(0).is_none());
        assert_eq!(cache.pid_cache_len(), 2);

        // Pruning dead PIDs drops PID 0 while keeping current PID.
        let mut live = HashSet::new();
        live.insert(pid);
        cache.prune_dead_pids(&live);
        assert_eq!(cache.pid_cache_len(), 1);

        for i in 0..300 {
            cache.insert(format!(r"c:\fake\proc_{i}.exe"), None);
        }
        assert_eq!(cache.len(), MAX_CACHE_ENTRIES);

        cache.clear();
        assert!(cache.is_empty());
        assert_eq!(cache.pid_cache_len(), 0);
    }

    #[test]
    fn load_taskmgr_icon_and_guard_draw() {
        let (big, small) = load_taskmgr_window_icon();
        assert!(big.is_some() || small.is_some());
        draw_icon(0, big.unwrap_or(0), 0, 0, 16);
        draw_icon(0, 0, 0, 0, -1);
        if let Some(h) = big {
            destroy_icon(h);
        }
        if let Some(h) = small {
            destroy_icon(h);
        }
    }
}
