//! System information helpers backed directly by Win32 `kernel32` APIs.
//!
//! Zero external crates: uses `std` and direct `extern "system"` FFI bindings
//! to `GetSystemTimes`, `GlobalMemoryStatusEx`, `GetTickCount64`, and
//! `GetDiskFreeSpaceExW`.

/// Snapshot of cumulative system CPU times (100-nanosecond intervals).
///
/// On Windows, `kernel` includes `idle` time (matching `GetSystemTimes`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CpuTimes {
    pub idle: u64,
    pub kernel: u64,
    pub user: u64,
}

impl CpuTimes {
    /// Total elapsed CPU time across kernel (including idle) and user modes.
    #[inline]
    pub fn total(self) -> u64 {
        self.kernel.saturating_add(self.user)
    }

    /// Computes CPU utilization percentage in `[0.0, 100.0]` relative to `prev`.
    ///
    /// Returns `0.0` when there is no elapsed total time or if counters moved
    /// backwards.
    pub fn usage_percent_since(self, prev: CpuTimes) -> f64 {
        let idle_delta = self.idle.saturating_sub(prev.idle);
        let kernel_delta = self.kernel.saturating_sub(prev.kernel);
        let user_delta = self.user.saturating_sub(prev.user);

        // Windows kernel time includes idle time.
        let total_delta = kernel_delta.saturating_add(user_delta);
        if total_delta == 0 {
            return 0.0;
        }
        let busy_delta = total_delta.saturating_sub(idle_delta);
        let pct = (busy_delta as f64 / total_delta as f64) * 100.0;
        pct.clamp(0.0, 100.0)
    }
}

/// Stateful CPU usage sampler that tracks the previous `CpuTimes` snapshot.
#[derive(Debug, Clone, Copy, Default)]
pub struct CpuSampler {
    prev: Option<CpuTimes>,
}

impl CpuSampler {
    /// Creates a new sampler with no prior baseline snapshot.
    #[inline]
    pub const fn new() -> Self {
        Self { prev: None }
    }

    /// Reads current system CPU times and returns the usage percentage since
    /// the previous call. Returns `None` on the first sample or on OS failure.
    pub fn sample(&mut self) -> Option<f64> {
        let current = cpu_times()?;
        self.sample_with(current)
    }

    /// Updates the baseline with a caller-supplied snapshot and returns the
    /// usage percentage relative to the previous snapshot, if any.
    pub fn sample_with(&mut self, current: CpuTimes) -> Option<f64> {
        let prev = self.prev.replace(current)?;
        Some(current.usage_percent_since(prev))
    }

    /// Resets the stored baseline snapshot.
    #[inline]
    pub fn reset(&mut self) {
        self.prev = None;
    }
}

/// Snapshot of physical memory statistics.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MemStats {
    pub total_bytes: u64,
    pub avail_bytes: u64,
    pub used_bytes: u64,
    pub load_percent: u32,
}

impl MemStats {
    /// Constructs `MemStats` safely from total, available, and OS load percent.
    pub fn from_totals(total_bytes: u64, avail_bytes: u64, load_percent: u32) -> Self {
        let used_bytes = total_bytes.saturating_sub(avail_bytes);
        Self {
            total_bytes,
            avail_bytes,
            used_bytes,
            load_percent: load_percent.min(100),
        }
    }

    /// Computes exact used percentage in `[0.0, 100.0]`.
    pub fn used_percent(&self) -> f64 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        ((self.used_bytes as f64 / self.total_bytes as f64) * 100.0).clamp(0.0, 100.0)
    }
}

/// Snapshot of logical drive space statistics.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DiskStats {
    pub free_bytes_available: u64,
    pub total_bytes: u64,
    pub total_free_bytes: u64,
}

impl DiskStats {
    /// Returns used bytes (`total_bytes - total_free_bytes`), saturated at 0.
    #[inline]
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.total_free_bytes)
    }

    /// Returns used percentage in `[0.0, 100.0]`.
    pub fn used_percent(&self) -> f64 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        ((self.used_bytes() as f64 / self.total_bytes as f64) * 100.0).clamp(0.0, 100.0)
    }
}

/// Computes CPU usage percentage in `[0.0, 100.0]` between two snapshots.
#[inline]
pub fn cpu_usage_delta(prev: CpuTimes, curr: CpuTimes) -> f64 {
    curr.usage_percent_since(prev)
}

/// Normalizes a bare drive path such as `"C:"` by appending a trailing
/// backslash so `GetDiskFreeSpaceExW` queries the drive root instead of the
/// process's current working directory on that drive.
fn normalize_disk_path(path: &str) -> std::borrow::Cow<'_, str> {
    let bytes = path.as_bytes();
    if bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let mut owned = String::with_capacity(3);
        owned.push_str(path);
        owned.push('\\');
        std::borrow::Cow::Owned(owned)
    } else {
        std::borrow::Cow::Borrowed(path)
    }
}

#[cfg(windows)]
mod win {
    use super::{normalize_disk_path, CpuTimes, DiskStats, MemStats};
    use std::ffi::OsStr;
    use std::mem;
    use std::os::windows::ffi::OsStrExt;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct FileTime {
        dw_low_date_time: u32,
        dw_high_date_time: u32,
    }

    impl FileTime {
        #[inline]
        fn to_u64(self) -> u64 {
            ((self.dw_high_date_time as u64) << 32) | (self.dw_low_date_time as u64)
        }
    }

    #[repr(C)]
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
        fn GetSystemTimes(
            lp_idle_time: *mut FileTime,
            lp_kernel_time: *mut FileTime,
            lp_user_time: *mut FileTime,
        ) -> i32;

        fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;

        fn GetTickCount64() -> u64;

        fn GetDiskFreeSpaceExW(
            lp_directory_name: *const u16,
            lp_free_bytes_available_to_caller: *mut u64,
            lp_total_number_of_bytes: *mut u64,
            lp_total_number_of_free_bytes: *mut u64,
        ) -> i32;
    }

    pub fn cpu_times() -> Option<CpuTimes> {
        let mut idle = FileTime::default();
        let mut kernel = FileTime::default();
        let mut user = FileTime::default();

        // SAFETY: All three pointers refer to valid, writable stack locals.
        let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
        if ok == 0 {
            return None;
        }
        Some(CpuTimes {
            idle: idle.to_u64(),
            kernel: kernel.to_u64(),
            user: user.to_u64(),
        })
    }

    pub fn memory_stats() -> Option<MemStats> {
        let mut status = MemoryStatusEx {
            dw_length: mem::size_of::<MemoryStatusEx>() as u32,
            dw_memory_load: 0,
            ull_total_phys: 0,
            ull_avail_phys: 0,
            ull_total_page_file: 0,
            ull_avail_page_file: 0,
            ull_total_virtual: 0,
            ull_avail_virtual: 0,
            ull_avail_extended_virtual: 0,
        };

        // SAFETY: `status` is properly initialized with its exact byte size in `dw_length`.
        let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
        if ok == 0 {
            return None;
        }
        Some(MemStats::from_totals(
            status.ull_total_phys,
            status.ull_avail_phys,
            status.dw_memory_load,
        ))
    }

    #[inline]
    pub fn uptime_seconds() -> u64 {
        // SAFETY: `GetTickCount64` takes no pointers and cannot fail.
        unsafe { GetTickCount64() / 1000 }
    }

    pub fn disk_space(path: &str) -> Option<DiskStats> {
        if path.is_empty() || path.contains('\0') {
            return None;
        }

        let normalized = normalize_disk_path(path);
        let wide: Vec<u16> = OsStr::new(normalized.as_ref())
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let mut free_available: u64 = 0;
        let mut total_bytes: u64 = 0;
        let mut total_free: u64 = 0;

        // SAFETY: `wide` is NUL-terminated UTF-16 and output pointers are valid stack locals.
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free_available,
                &mut total_bytes,
                &mut total_free,
            )
        };
        if ok == 0 {
            return None;
        }
        Some(DiskStats {
            free_bytes_available: free_available,
            total_bytes,
            total_free_bytes: total_free,
        })
    }
}

#[cfg(not(windows))]
mod win {
    use super::{CpuTimes, DiskStats, MemStats};

    pub fn cpu_times() -> Option<CpuTimes> {
        None
    }

    pub fn memory_stats() -> Option<MemStats> {
        None
    }

    #[inline]
    pub fn uptime_seconds() -> u64 {
        0
    }

    pub fn disk_space(_path: &str) -> Option<DiskStats> {
        None
    }
}

/// Queries current cumulative system CPU times via `GetSystemTimes`.
#[inline]
pub fn cpu_times() -> Option<CpuTimes> {
    win::cpu_times()
}

/// Queries current physical RAM usage statistics via `GlobalMemoryStatusEx`.
#[inline]
pub fn memory_stats() -> Option<MemStats> {
    win::memory_stats()
}

/// Returns system uptime in whole seconds via `GetTickCount64`.
#[inline]
pub fn uptime_seconds() -> u64 {
    win::uptime_seconds()
}

/// Queries free and total bytes for a logical drive/directory path via
/// `GetDiskFreeSpaceExW` (for example, `"C:\\"`).
#[inline]
pub fn disk_space(path: &str) -> Option<DiskStats> {
    win::disk_space(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_usage_delta_computes_expected_percentage() {
        let prev = CpuTimes {
            idle: 100,
            kernel: 200,
            user: 100,
        };
        let curr = CpuTimes {
            idle: 150,   // +50 idle
            kernel: 300, // +100 kernel (includes 50 idle, so 50 busy kernel)
            user: 200,   // +100 user
        };
        // total_delta = 100 + 100 = 200, busy_delta = 200 - 50 = 150 => 75%
        let pct = cpu_usage_delta(prev, curr);
        assert!((pct - 75.0).abs() < 1e-6, "expected 75.0, got {pct}");
    }

    #[test]
    fn cpu_usage_delta_handles_zero_and_regression() {
        let same = CpuTimes {
            idle: 500,
            kernel: 800,
            user: 200,
        };
        assert_eq!(cpu_usage_delta(same, same), 0.0);

        let regressed = CpuTimes {
            idle: 100,
            kernel: 100,
            user: 50,
        };
        assert_eq!(cpu_usage_delta(same, regressed), 0.0);
    }

    #[test]
    fn cpu_sampler_first_sample_is_none_then_computes_delta() {
        let mut sampler = CpuSampler::new();
        assert_eq!(
            sampler.sample_with(CpuTimes {
                idle: 1000,
                kernel: 1200,
                user: 300,
            }),
            None
        );
        let pct = sampler
            .sample_with(CpuTimes {
                idle: 1080,   // +80 idle
                kernel: 1300, // +100 kernel
                user: 400,    // +100 user
            })
            .expect("second sample should return Some");
        // total = 200, busy = 120 => 60%
        assert!((pct - 60.0).abs() < 1e-6, "expected 60.0, got {pct}");

        sampler.reset();
        assert_eq!(
            sampler.sample_with(CpuTimes {
                idle: 2000,
                kernel: 2500,
                user: 500,
            }),
            None
        );
    }

    #[test]
    fn mem_stats_helpers_are_safe() {
        let m = MemStats::from_totals(1000, 250, 75);
        assert_eq!(m.used_bytes, 750);
        assert_eq!(m.load_percent, 75);
        assert!((m.used_percent() - 75.0).abs() < 1e-6);

        let overflow = MemStats::from_totals(100, 200, 150);
        assert_eq!(overflow.used_bytes, 0);
        assert_eq!(overflow.load_percent, 100);

        let empty = MemStats::from_totals(0, 0, 0);
        assert_eq!(empty.used_percent(), 0.0);
    }

    #[test]
    fn disk_stats_helpers_are_safe() {
        let d = DiskStats {
            free_bytes_available: 400,
            total_bytes: 1000,
            total_free_bytes: 400,
        };
        assert_eq!(d.used_bytes(), 600);
        assert!((d.used_percent() - 60.0).abs() < 1e-6);

        let zero = DiskStats::default();
        assert_eq!(zero.used_bytes(), 0);
        assert_eq!(zero.used_percent(), 0.0);
    }

    #[test]
    fn normalize_disk_path_appends_backslash_for_bare_drive() {
        assert_eq!(normalize_disk_path("C:").as_ref(), "C:\\");
        assert_eq!(normalize_disk_path("d:").as_ref(), "d:\\");
        assert_eq!(normalize_disk_path("C:\\").as_ref(), "C:\\");
        assert_eq!(normalize_disk_path("C:\\Users").as_ref(), "C:\\Users");
    }

    #[cfg(windows)]
    #[test]
    fn live_windows_queries_succeed() {
        let times = cpu_times().expect("GetSystemTimes should succeed");
        assert!(times.total() > 0);

        let mem = memory_stats().expect("GlobalMemoryStatusEx should succeed");
        assert!(mem.total_bytes > 0);
        assert!(mem.used_bytes <= mem.total_bytes);
        assert!(mem.load_percent <= 100);

        let up = uptime_seconds();
        assert!(up > 0);

        let disk = disk_space("C:\\").expect("GetDiskFreeSpaceExW(C:\\) should succeed");
        assert!(disk.total_bytes > 0);
        assert!(disk.total_free_bytes <= disk.total_bytes);

        let bare_disk = disk_space("C:").expect("GetDiskFreeSpaceExW(C:) should succeed");
        assert_eq!(bare_disk.total_bytes, disk.total_bytes);

        assert!(disk_space("").is_none());
        assert!(disk_space("C:\\\0bad").is_none());
    }
}
