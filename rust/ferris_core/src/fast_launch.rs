//! Fast Win32 process creation and OS file-cache warming.
//!
//! Zero external crates: uses only `std` and direct Win32 `kernel32` FFI bindings
//! on Windows. Ports `FerrisBar.cs`'s `TryFastCreateProcess` and `WarmExeCache`.

use std::io::{self, Read};
use std::path::Path;

/// Reusable sequential-read buffer size (64 KiB) matching `FerrisBar.cs`.
pub const WARM_BUF_SIZE: usize = 65_536;

/// Win32 `ERROR_INVALID_PARAMETER` code returned for malformed inputs.
const ERROR_INVALID_PARAMETER: u32 = 87;

#[cfg(not(windows))]
/// Win32 `ERROR_NOT_SUPPORTED` code returned on non-Windows targets.
const ERROR_NOT_SUPPORTED: u32 = 50;

#[cfg(windows)]
mod ffi {
    use std::ffi::c_void;

    pub const FILE_SHARE_READ: u32 = 0x0000_0001;
    pub const FILE_SHARE_WRITE: u32 = 0x0000_0002;
    pub const FILE_FLAG_SEQUENTIAL_SCAN: u32 = 0x0800_0000;

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct STARTUPINFOW {
        pub cb: u32,
        pub lp_reserved: *mut u16,
        pub lp_desktop: *mut u16,
        pub lp_title: *mut u16,
        pub dw_x: u32,
        pub dw_y: u32,
        pub dw_x_size: u32,
        pub dw_y_size: u32,
        pub dw_x_count_chars: u32,
        pub dw_y_count_chars: u32,
        pub dw_fill_attribute: u32,
        pub dw_flags: u32,
        pub w_show_window: u16,
        pub cb_reserved2: u16,
        pub lp_reserved2: *mut u8,
        pub h_std_input: *mut c_void,
        pub h_std_output: *mut c_void,
        pub h_std_error: *mut c_void,
    }

    impl Default for STARTUPINFOW {
        fn default() -> Self {
            Self {
                cb: std::mem::size_of::<Self>() as u32,
                lp_reserved: std::ptr::null_mut(),
                lp_desktop: std::ptr::null_mut(),
                lp_title: std::ptr::null_mut(),
                dw_x: 0,
                dw_y: 0,
                dw_x_size: 0,
                dw_y_size: 0,
                dw_x_count_chars: 0,
                dw_y_count_chars: 0,
                dw_fill_attribute: 0,
                dw_flags: 0,
                w_show_window: 0,
                cb_reserved2: 0,
                lp_reserved2: std::ptr::null_mut(),
                h_std_input: std::ptr::null_mut(),
                h_std_output: std::ptr::null_mut(),
                h_std_error: std::ptr::null_mut(),
            }
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct PROCESS_INFORMATION {
        pub h_process: *mut c_void,
        pub h_thread: *mut c_void,
        pub dw_process_id: u32,
        pub dw_thread_id: u32,
    }

    impl Default for PROCESS_INFORMATION {
        fn default() -> Self {
            Self {
                h_process: std::ptr::null_mut(),
                h_thread: std::ptr::null_mut(),
                dw_process_id: 0,
                dw_thread_id: 0,
            }
        }
    }

    /// RAII guard that ensures `h_thread` and `h_process` are always closed.
    pub struct ProcessHandles {
        pub info: PROCESS_INFORMATION,
    }

    impl ProcessHandles {
        pub fn new() -> Self {
            Self {
                info: PROCESS_INFORMATION::default(),
            }
        }
    }

    impl Drop for ProcessHandles {
        fn drop(&mut self) {
            unsafe {
                if !self.info.h_thread.is_null() {
                    let _ = CloseHandle(self.info.h_thread);
                    self.info.h_thread = std::ptr::null_mut();
                }
                if !self.info.h_process.is_null() {
                    let _ = CloseHandle(self.info.h_process);
                    self.info.h_process = std::ptr::null_mut();
                }
            }
        }
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn CreateProcessW(
            lp_application_name: *const u16,
            lp_command_line: *mut u16,
            lp_process_attributes: *mut c_void,
            lp_thread_attributes: *mut c_void,
            b_inherit_handles: i32,
            dw_creation_flags: u32,
            lp_environment: *mut c_void,
            lp_current_directory: *const u16,
            lp_startup_info: *const STARTUPINFOW,
            lp_process_information: *mut PROCESS_INFORMATION,
        ) -> i32;

        pub fn CloseHandle(h_object: *mut c_void) -> i32;

        pub fn GetLastError() -> u32;
    }
}

/// Appends `exe` wrapped in double quotes using safe Windows backslash/quote escaping.
fn append_quoted_exe(out: &mut String, exe: &str) {
    out.push('"');
    let mut backslashes = 0usize;
    for ch in exe.chars() {
        match ch {
            '\\' => {
                backslashes += 1;
            }
            '"' => {
                for _ in 0..(backslashes * 2 + 1) {
                    out.push('\\');
                }
                backslashes = 0;
                out.push('"');
            }
            _ => {
                for _ in 0..backslashes {
                    out.push('\\');
                }
                backslashes = 0;
                out.push(ch);
            }
        }
    }
    // Double any trailing backslashes so they do not escape the closing quote.
    for _ in 0..(backslashes * 2) {
        out.push('\\');
    }
    out.push('"');
}

/// Builds a safely quoted Windows command line from `exe_path` and pre-formatted `args`.
///
/// The executable path is always double-quoted with trailing backslashes and any
/// embedded double quotes safely escaped. Empty or whitespace-only `args` are omitted.
pub fn build_cmd_line(exe_path: &str, args: &str) -> String {
    if exe_path.is_empty() {
        return String::new();
    }
    let trimmed_args = args.trim_start();
    let mut cmd = String::with_capacity(exe_path.len() + trimmed_args.len() + 8);
    append_quoted_exe(&mut cmd, exe_path);
    if !trimmed_args.is_empty() {
        cmd.push(' ');
        cmd.push_str(trimmed_args);
    }
    cmd
}

/// Encodes a Rust string slice as a NUL-terminated UTF-16 buffer.
/// Returns `None` if the string contains an interior NUL character.
#[cfg(any(windows, test))]
fn to_wide_nul(s: &str) -> Option<Vec<u16>> {
    if s.contains('\0') {
        return None;
    }
    let mut wide: Vec<u16> = s.encode_utf16().collect();
    wide.push(0);
    Some(wide)
}

/// Launches `exe_path` directly via Win32 `CreateProcessW` without shell indirection.
///
/// Returns `Ok(pid)` on success, or `Err(win32_error_code)` on failure.
/// Both `hProcess` and `hThread` are always closed cleanly before returning.
///
/// When `work_dir` is `None`, the parent directory of `exe_path` is used if present,
/// matching `FerrisBar.cs`'s `TryFastCreateProcess`.
pub fn fast_create_process(
    exe_path: &str,
    args: &str,
    work_dir: Option<&str>,
) -> Result<u32, u32> {
    if exe_path.is_empty() {
        return Err(ERROR_INVALID_PARAMETER);
    }

    #[cfg(windows)]
    {
        let app_w = to_wide_nul(exe_path).ok_or(ERROR_INVALID_PARAMETER)?;
        if args.contains('\0') {
            return Err(ERROR_INVALID_PARAMETER);
        }
        let mut cmd_w = to_wide_nul(&build_cmd_line(exe_path, args))
            .ok_or(ERROR_INVALID_PARAMETER)?;

        let derived_dir = match work_dir {
            Some(dir) if !dir.is_empty() => Some(dir),
            Some(_) => None,
            None => Path::new(exe_path)
                .parent()
                .and_then(|p| p.to_str())
                .filter(|s| !s.is_empty()),
        };

        let dir_w = match derived_dir {
            Some(dir) => Some(to_wide_nul(dir).ok_or(ERROR_INVALID_PARAMETER)?),
            None => None,
        };
        let dir_ptr = dir_w
            .as_ref()
            .map_or(std::ptr::null(), |buf| buf.as_ptr());

        let si = ffi::STARTUPINFOW::default();
        let mut handles = ffi::ProcessHandles::new();

        let ok = unsafe {
            ffi::CreateProcessW(
                app_w.as_ptr(),
                cmd_w.as_mut_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0, // bInheritHandles = FALSE
                0, // dwCreationFlags = 0
                std::ptr::null_mut(),
                dir_ptr,
                &si,
                &mut handles.info,
            )
        };

        if ok != 0 {
            Ok(handles.info.dw_process_id)
        } else {
            // Capture GetLastError before ProcessHandles::drop calls CloseHandle.
            Err(unsafe { ffi::GetLastError() })
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (args, work_dir);
        Err(ERROR_NOT_SUPPORTED)
    }
}

/// Opens a file read-only with sequential-scan and shared read/write hints on Windows.
fn open_for_warm(path: &Path) -> io::Result<std::fs::File> {
    let mut opts = std::fs::OpenOptions::new();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(ffi::FILE_SHARE_READ | ffi::FILE_SHARE_WRITE)
            .custom_flags(ffi::FILE_FLAG_SEQUENTIAL_SCAN);
    }
    opts.open(path)
}

/// Sequentially reads each existing file in `paths` through a single 64 KiB buffer
/// to warm the OS file cache with zero permanent RAM retention.
///
/// Returns `(files_warmed, total_bytes)`. Unreadable or missing paths are skipped.
pub fn warm_file_cache(paths: &[&str]) -> (usize, u64) {
    if paths.is_empty() {
        return (0, 0);
    }

    let mut buf = vec![0u8; WARM_BUF_SIZE];
    let mut files_warmed = 0usize;
    let mut total_bytes = 0u64;

    for raw in paths {
        if raw.is_empty() {
            continue;
        }
        let path = Path::new(raw);
        let mut file = match open_for_warm(path) {
            Ok(f) => f,
            Err(_) => continue,
        };

        let mut file_bytes = 0u64;
        let completed = loop {
            match file.read(&mut buf) {
                Ok(0) => break true,
                Ok(n) => file_bytes += n as u64,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => break false,
            }
        };

        if completed {
            files_warmed += 1;
            total_bytes += file_bytes;
        }
    }

    (files_warmed, total_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(tag: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "ferris_fast_launch_{tag}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn build_cmd_line_empty_exe() {
        assert_eq!(build_cmd_line("", ""), "");
        assert_eq!(build_cmd_line("", "--flag"), "");
    }

    #[test]
    fn build_cmd_line_quotes_exe_with_and_without_spaces() {
        assert_eq!(
            build_cmd_line(r"C:\Tools\app.exe", ""),
            r#""C:\Tools\app.exe""#
        );
        assert_eq!(
            build_cmd_line(r"C:\Program Files\My App\app.exe", "--quiet"),
            r#""C:\Program Files\My App\app.exe" --quiet"#
        );
    }

    #[test]
    fn build_cmd_line_trims_leading_arg_whitespace() {
        assert_eq!(
            build_cmd_line(r"C:\app.exe", "   "),
            r#""C:\app.exe""#
        );
        assert_eq!(
            build_cmd_line(r"C:\app.exe", "   --a \"b c\""),
            r#""C:\app.exe" --a "b c""#
        );
    }

    #[test]
    fn build_cmd_line_escapes_trailing_backslashes_and_quotes() {
        assert_eq!(
            build_cmd_line(r"C:\Trailing\", "--x"),
            r#""C:\Trailing\\" --x"#
        );
        assert_eq!(
            build_cmd_line(r#"C:\Weird"Path\app.exe"#, ""),
            r#""C:\Weird\"Path\app.exe""#
        );
        assert_eq!(
            build_cmd_line(r#"C:\a\"b"#, ""),
            r#""C:\a\\\"b""#
        );
    }

    #[test]
    fn to_wide_nul_rejects_interior_nul() {
        assert_eq!(to_wide_nul("ok"), Some(vec![b'o' as u16, b'k' as u16, 0]));
        assert_eq!(to_wide_nul("bad\0str"), None);
    }

    #[test]
    fn fast_create_process_rejects_empty_and_nul() {
        assert_eq!(
            fast_create_process("", "", None),
            Err(ERROR_INVALID_PARAMETER)
        );
        #[cfg(windows)]
        {
            assert_eq!(
                fast_create_process("bad\0.exe", "", None),
                Err(ERROR_INVALID_PARAMETER)
            );
            assert_eq!(
                fast_create_process(r"C:\Windows\System32\cmd.exe", "a\0b", None),
                Err(ERROR_INVALID_PARAMETER)
            );
            assert_eq!(
                fast_create_process(r"C:\Windows\System32\cmd.exe", "", Some("c:\\bad\0dir")),
                Err(ERROR_INVALID_PARAMETER)
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn ffi_struct_sizes_match_win32_abi() {
        #[cfg(target_pointer_width = "64")]
        {
            assert_eq!(std::mem::size_of::<ffi::STARTUPINFOW>(), 104);
            assert_eq!(std::mem::size_of::<ffi::PROCESS_INFORMATION>(), 24);
        }
        #[cfg(target_pointer_width = "32")]
        {
            assert_eq!(std::mem::size_of::<ffi::STARTUPINFOW>(), 68);
            assert_eq!(std::mem::size_of::<ffi::PROCESS_INFORMATION>(), 16);
        }
    }

    #[cfg(windows)]
    #[test]
    fn fast_create_process_nonexistent_returns_win32_error() {
        let err = fast_create_process(r"C:\nonexistent_ferris_dir\nope.exe", "", None)
            .expect_err("expected failure for missing executable");
        assert!(err != 0, "expected non-zero Win32 error code");
    }

    #[cfg(windows)]
    #[test]
    fn fast_create_process_launches_cmd_and_creates_marker() {
        let dir = make_temp_dir("spawn");
        let marker = dir.join("launched.txt");
        let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
        let cmd_exe = format!(r"{sys_root}\System32\cmd.exe");
        let args = format!(r#"/C echo ok > "{}""#, marker.display());
        let work_dir = dir.to_str();

        let pid = fast_create_process(&cmd_exe, &args, work_dir)
            .expect("cmd.exe should launch via CreateProcessW");
        assert!(pid > 0, "expected non-zero PID");

        // Wait briefly (up to 3s) for cmd.exe to write the marker file.
        let mut created = false;
        for _ in 0..60 {
            if marker.exists() {
                created = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }

        let _ = fs::remove_dir_all(&dir);
        assert!(created, "spawned cmd.exe did not create marker file");
    }

    #[test]
    fn warm_file_cache_handles_empty_missing_and_multi_chunk_files() {
        assert_eq!(warm_file_cache(&[]), (0, 0));

        let dir = make_temp_dir("warm");
        let small = dir.join("small.bin");
        let large = dir.join("large.bin");
        let missing = dir.join("does_not_exist.bin");

        let small_data = vec![0xABu8; 1024];
        let large_data = vec![0xCDu8; WARM_BUF_SIZE * 2 + 123];

        fs::File::create(&small)
            .unwrap()
            .write_all(&small_data)
            .unwrap();
        fs::File::create(&large)
            .unwrap()
            .write_all(&large_data)
            .unwrap();

        let (warmed, bytes) = warm_file_cache(&[
            "",
            small.to_str().unwrap(),
            missing.to_str().unwrap(),
            large.to_str().unwrap(),
        ]);

        let _ = fs::remove_dir_all(&dir);

        assert_eq!(warmed, 2);
        assert_eq!(bytes, (small_data.len() + large_data.len()) as u64);
    }

    #[test]
    fn warm_file_cache_handles_zero_byte_file() {
        let dir = make_temp_dir("warm_empty");
        let empty = dir.join("empty.bin");
        fs::File::create(&empty).unwrap();

        let (warmed, bytes) = warm_file_cache(&[empty.to_str().unwrap()]);
        let _ = fs::remove_dir_all(&dir);

        assert_eq!(warmed, 1);
        assert_eq!(bytes, 0);
    }
}
