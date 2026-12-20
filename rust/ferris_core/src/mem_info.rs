//! Hot system telemetry polling ported from `FerrisSysMon.cs`.
//!
//! Zero external crates: uses `std` and direct `extern "system"` FFI bindings
//! to `kernel32` (`GlobalMemoryStatusEx`, `GetTickCount64`, `GetSystemTimes`,
//! and `GetDiskFreeSpaceExW`).

/// Snapshot of system memory, uptime, and cumulative CPU times.
///
/// On Windows, `kernel_time` includes `idle_time` (matching `GetSystemTimes`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SysSnapshot {
    pub ram_pct: u32,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub uptime_secs: u64,
    pub idle_time: u64,
    pub kernel_time: u64,
    pub user_time: u64,
}

const BYTES_PER_MB: u64 = 1024 * 1024;

/// Computes CPU usage percentage in `0..=100` from two `(idle, kernel, user)`
/// snapshots returned by `GetSystemTimes`.
///
/// Returns `0` if the total elapsed delta is zero or if counters moved
/// backwards. On Windows, `kernel` includes `idle`.
pub fn compute_cpu_pct(prev: (u64, u64, u64), curr: (u64, u64, u64)) -> u32 {
    let d_idle = curr.0.saturating_sub(prev.0);
    let d_kernel = curr.1.saturating_sub(prev.1);
    let d_user = curr.2.saturating_sub(prev.2);

    let total = d_kernel.saturating_add(d_user);
    if total == 0 {
        return 0;
    }
    let busy = total.saturating_sub(d_idle);
    let pct = (u128::from(busy) * 100) / u128::from(total);
    pct.min(100) as u32
}

#[cfg(windows)]
mod win32 {
    use std::ffi::OsStr;
    use std::mem;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    use super::{SysSnapshot, BYTES_PER_MB};

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct FileTime {
        dw_low_date_time: u32,
        dw_high_date_time: u32,
    }

    impl FileTime {
        #[inline]
        fn to_u64(self) -> u64 {
            (u64::from(self.dw_high_date_time) << 32) | u64::from(self.dw_low_date_time)
        }
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
        fn GetTickCount64() -> u64;
        fn GetSystemTimes(
            lp_idle_time: *mut FileTime,
            lp_kernel_time: *mut FileTime,
            lp_user_time: *mut FileTime,
        ) -> i32;
        fn GetDiskFreeSpaceExW(
            lp_directory_name: *const u16,
            lp_free_bytes_available_to_caller: *mut u64,
            lp_total_number_of_bytes: *mut u64,
            lp_total_number_of_free_bytes: *mut u64,
        ) -> i32;
    }

    pub(super) fn read_sys_snapshot() -> SysSnapshot {
        let mut snap = SysSnapshot::default();

        // Memory status
        let mut mem_status = MemoryStatusEx {
            dw_length: mem::size_of::<MemoryStatusEx>() as u32,
            ..MemoryStatusEx::default()
        };
        // SAFETY: `mem_status` is properly initialized with its exact struct size
        // and lives for the duration of the call.
        let mem_ok = unsafe { GlobalMemoryStatusEx(&mut mem_status) != 0 };
        if mem_ok && mem_status.ull_total_phys > 0 {
            let used = mem_status
                .ull_total_phys
                .saturating_sub(mem_status.ull_avail_phys);
            snap.ram_total_mb = mem_status.ull_total_phys / BYTES_PER_MB;
            snap.ram_used_mb = used / BYTES_PER_MB;
            snap.ram_pct = ((u128::from(used) * 100) / u128::from(mem_status.ull_total_phys))
                .min(100) as u32;
        }

        // System uptime
        // SAFETY: `GetTickCount64` takes no parameters and has no preconditions.
        snap.uptime_secs = unsafe { GetTickCount64() } / 1000;

        // Cumulative CPU times
        let mut idle = FileTime::default();
        let mut kernel = FileTime::default();
        let mut user = FileTime::default();
        // SAFETY: All three out pointers are valid, aligned, and initialized.
        let cpu_ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) != 0 };
        if cpu_ok {
            snap.idle_time = idle.to_u64();
            snap.kernel_time = kernel.to_u64();
            snap.user_time = user.to_u64();
        }

        snap
    }

    pub(super) fn read_drive_space_bytes(root: &str) -> Option<(u64, u64)> {
        if root.is_empty() || root.contains('\0') {
            return None;
        }
        let mut wide: Vec<u16> = OsStr::new(root).encode_wide().collect();
        wide.push(0);

        let mut free_avail: u64 = 0;
        let mut total_bytes: u64 = 0;
        // SAFETY: `wide` is NUL-terminated and out-pointers are valid for the call.
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free_avail,
                &mut total_bytes,
                ptr::null_mut(),
            ) != 0
        };
        if ok {
            Some((free_avail, total_bytes))
        } else {
            None
        }
    }
}

/// Reads a snapshot of RAM usage, system uptime, and cumulative CPU times.
pub fn read_sys_snapshot() -> SysSnapshot {
    #[cfg(windows)]
    {
        win32::read_sys_snapshot()
    }
    #[cfg(not(windows))]
    {
        SysSnapshot::default()
    }
}

/// Returns `(free_bytes_available, total_bytes)` for the volume containing
/// `root` (e.g. `"C:\\"`), or `None` if the path is invalid or the OS call fails.
pub fn read_drive_space_bytes(root: &str) -> Option<(u64, u64)> {
    #[cfg(windows)]
    {
        win32::read_drive_space_bytes(root)
    }
    #[cfg(not(windows))]
    {
        let _ = root;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_pct_zero_delta_is_safe() {
        assert_eq!(compute_cpu_pct((100, 200, 50), (100, 200, 50)), 0);
        assert_eq!(compute_cpu_pct((0, 0, 0), (0, 0, 0)), 0);
    }

    #[test]
    fn cpu_pct_backwards_counters_clamped_to_zero() {
        assert_eq!(compute_cpu_pct((500, 1000, 200), (400, 900, 100)), 0);
    }

    #[test]
    fn cpu_pct_all_idle_is_zero() {
        // kernel delta = 100, user delta = 0, idle delta = 100 => 0% busy
        assert_eq!(compute_cpu_pct((100, 100, 50), (200, 200, 50)), 0);
    }

    #[test]
    fn cpu_pct_full_load_is_100() {
        // kernel delta = 50, user delta = 50, idle delta = 0 => 100% busy
        assert_eq!(compute_cpu_pct((100, 100, 100), (100, 150, 150)), 100);
    }

    #[test]
    fn cpu_pct_half_load() {
        // kernel delta = 80, user delta = 20, idle delta = 50 => 50% busy
        assert_eq!(compute_cpu_pct((0, 0, 0), (50, 80, 20)), 50);
    }

    #[test]
    fn cpu_pct_clamps_when_idle_exceeds_total() {
        // Defensive clamp: busy saturates at 0.
        assert_eq!(compute_cpu_pct((0, 0, 0), (500, 100, 50)), 0);
    }

    #[test]
    fn cpu_pct_handles_large_u64_values() {
        let base = u64::MAX - 1000;
        assert_eq!(
            compute_cpu_pct((base, base, base), (base + 25, base + 75, base + 25)),
            75
        );
    }

    #[cfg(windows)]
    #[test]
    fn read_sys_snapshot_returns_sane_values() {
        let s = read_sys_snapshot();
        assert!(s.ram_total_mb > 0, "expected non-zero total RAM");
        assert!(s.ram_used_mb <= s.ram_total_mb);
        assert!(s.ram_pct <= 100);
        assert!(s.uptime_secs > 0, "expected non-zero uptime");
        assert!(s.kernel_time > 0, "expected non-zero kernel time");
    }

    #[cfg(windows)]
    #[test]
    fn read_drive_space_bytes_system_drive_and_invalid() {
        let (free, total) = read_drive_space_bytes("C:\\").expect("C:\\ drive space");
        assert!(total > 0);
        assert!(free <= total);
        assert_eq!(read_drive_space_bytes(""), None);
        assert_eq!(read_drive_space_bytes("C:\\\0bad"), None);
    }
}
