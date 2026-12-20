use std::env;
use std::ffi::OsString;
use std::fs;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr;

#[cfg(windows)]
mod win32 {
    use super::*;

    pub type HKEY = isize;
    pub type HWND = isize;
    pub type HANDLE = isize;
    pub type DWORD = u32;
    pub type LONG = i32;
    pub type BOOL = i32;
    pub type REGSAM = u32;

    pub const HKEY_CURRENT_USER: HKEY = 0x8000_0001u32 as i32 as isize;
    pub const HKEY_LOCAL_MACHINE: HKEY = 0x8000_0002u32 as i32 as isize;

    pub const KEY_READ: REGSAM = 0x20019;
    pub const KEY_WOW64_64KEY: REGSAM = 0x0100;

    pub const ERROR_SUCCESS: LONG = 0;
    pub const ERROR_FILE_NOT_FOUND: LONG = 2;
    pub const REG_SZ: DWORD = 1;
    pub const REG_EXPAND_SZ: DWORD = 2;

    pub const TH32CS_SNAPPROCESS: DWORD = 0x0000_0002;
    pub const INVALID_HANDLE_VALUE: HANDLE = -1;
    pub const MAX_PATH: usize = 260;

    #[repr(C)]
    pub struct ProcessEntry32W {
        pub dw_size: DWORD,
        pub cnt_usage: DWORD,
        pub th32_process_id: DWORD,
        pub th32_default_heap_id: usize,
        pub th32_module_id: DWORD,
        pub cnt_threads: DWORD,
        pub th32_parent_process_id: DWORD,
        pub pc_pri_class_base: LONG,
        pub dw_flags: DWORD,
        pub sz_exe_file: [u16; MAX_PATH],
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            h_key: HKEY,
            lp_sub_key: *const u16,
            ul_options: DWORD,
            sam_desired: REGSAM,
            phk_result: *mut HKEY,
        ) -> LONG;

        fn RegQueryValueExW(
            h_key: HKEY,
            lp_value_name: *const u16,
            lp_reserved: *mut DWORD,
            lp_type: *mut DWORD,
            lp_data: *mut u8,
            lpcb_data: *mut DWORD,
        ) -> LONG;

        fn RegCloseKey(h_key: HKEY) -> LONG;
    }

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(lp_class_name: *const u16, lp_window_name: *const u16) -> HWND;
        fn IsWindowVisible(h_wnd: HWND) -> BOOL;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(dw_flags: DWORD, th32_process_id: DWORD) -> HANDLE;
        fn Process32FirstW(h_snapshot: HANDLE, lppe: *mut ProcessEntry32W) -> BOOL;
        fn Process32NextW(h_snapshot: HANDLE, lppe: *mut ProcessEntry32W) -> BOOL;
        fn CloseHandle(h_object: HANDLE) -> BOOL;
    }

    struct RegKeyGuard(HKEY);

    impl Drop for RegKeyGuard {
        fn drop(&mut self) {
            if self.0 != 0 {
                unsafe {
                    let _ = RegCloseKey(self.0);
                }
            }
        }
    }

    struct HandleGuard(HANDLE);

    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if self.0 != 0 && self.0 != INVALID_HANDLE_VALUE {
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        OsString::from(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    pub enum RegReadResult {
        Value(String),
        NotFound,
        Error(i32),
    }

    pub fn read_reg_string(root: HKEY, subkey: &str, value_name: &str) -> RegReadResult {
        let subkey_w = to_wide(subkey);
        let value_w = to_wide(value_name);
        let mut hkey: HKEY = 0;

        let open_rc = unsafe {
            RegOpenKeyExW(
                root,
                subkey_w.as_ptr(),
                0,
                KEY_READ | KEY_WOW64_64KEY,
                &mut hkey,
            )
        };
        if open_rc == ERROR_FILE_NOT_FOUND {
            return RegReadResult::NotFound;
        }
        if open_rc != ERROR_SUCCESS {
            return RegReadResult::Error(open_rc);
        }
        let _guard = RegKeyGuard(hkey);

        let mut val_type: DWORD = 0;
        let mut size: DWORD = 0;
        let probe_rc = unsafe {
            RegQueryValueExW(
                hkey,
                value_w.as_ptr(),
                ptr::null_mut(),
                &mut val_type,
                ptr::null_mut(),
                &mut size,
            )
        };
        if probe_rc == ERROR_FILE_NOT_FOUND {
            return RegReadResult::NotFound;
        }
        if probe_rc != ERROR_SUCCESS {
            return RegReadResult::Error(probe_rc);
        }
        if val_type != REG_SZ && val_type != REG_EXPAND_SZ {
            return RegReadResult::Error(-1);
        }
        if size == 0 {
            return RegReadResult::Value(String::new());
        }

        let mut buf = vec![0u8; size as usize];
        let read_rc = unsafe {
            RegQueryValueExW(
                hkey,
                value_w.as_ptr(),
                ptr::null_mut(),
                &mut val_type,
                buf.as_mut_ptr(),
                &mut size,
            )
        };
        if read_rc != ERROR_SUCCESS {
            return RegReadResult::Error(read_rc);
        }

        let u16_len = (size as usize) / 2;
        let mut wide = Vec::with_capacity(u16_len);
        for i in 0..u16_len {
            wide.push(u16::from_le_bytes([buf[i * 2], buf[i * 2 + 1]]));
        }
        while wide.last() == Some(&0) {
            wide.pop();
        }
        RegReadResult::Value(OsString::from_wide(&wide).to_string_lossy().into_owned())
    }

    pub struct WindowState {
        pub exists: bool,
        pub visible: bool,
        pub hwnd: isize,
    }

    pub fn query_window_class(class_name: &str) -> WindowState {
        let cls_w = to_wide(class_name);
        let hwnd = unsafe { FindWindowW(cls_w.as_ptr(), ptr::null()) };
        if hwnd == 0 {
            return WindowState {
                exists: false,
                visible: false,
                hwnd: 0,
            };
        }
        let visible = unsafe { IsWindowVisible(hwnd) } != 0;
        WindowState {
            exists: true,
            visible,
            hwnd,
        }
    }

    pub fn list_processes_by_name(target_lower: &str) -> Vec<u32> {
        let mut pids = Vec::new();
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap == INVALID_HANDLE_VALUE || snap == 0 {
            return pids;
        }
        let _guard = HandleGuard(snap);

        let mut entry = ProcessEntry32W {
            dw_size: std::mem::size_of::<ProcessEntry32W>() as DWORD,
            cnt_usage: 0,
            th32_process_id: 0,
            th32_default_heap_id: 0,
            th32_module_id: 0,
            cnt_threads: 0,
            th32_parent_process_id: 0,
            pc_pri_class_base: 0,
            dw_flags: 0,
            sz_exe_file: [0u16; MAX_PATH],
        };

        let mut ok = unsafe { Process32FirstW(snap, &mut entry) };
        while ok != 0 {
            let end = entry
                .sz_exe_file
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(MAX_PATH);
            let name = OsString::from_wide(&entry.sz_exe_file[..end])
                .to_string_lossy()
                .to_lowercase();
            if name == target_lower {
                pids.push(entry.th32_process_id);
            }
            ok = unsafe { Process32NextW(snap, &mut entry) };
        }
        pids
    }
}

#[derive(Debug, Clone)]
struct CheckItem {
    name: String,
    ok: bool,
    detail: String,
}

#[derive(Debug, Clone)]
struct BinaryEntry {
    name: String,
    exists: bool,
    size_bytes: u64,
}

#[derive(Debug, Clone)]
struct ShellReport {
    base_dir: String,
    hkcu_shell: String,
    hklm_shell: String,
    autostart_run: String,
    shell_tray_exists: bool,
    shell_tray_visible: bool,
    secondary_tray_exists: bool,
    secondary_tray_visible: bool,
    explorer_pids: Vec<u32>,
    ferris_bar_pids: Vec<u32>,
    watchdog_pids: Vec<u32>,
    binaries: Vec<BinaryEntry>,
    checks: Vec<CheckItem>,
    passed: usize,
    total: usize,
    score_percent: u32,
}

const CORE_ARTIFACTS: &[&str] = &[
    "FerrisBar.exe",
    "ferris_core.dll",
    "ferris-watchdog.exe",
    "ferris-explorer.exe",
    "ferris-find.exe",
    "set-default-shell.ps1",
    "restore-taskbar.ps1",
];

fn ferris_base_dir() -> PathBuf {
    let profile = env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\v3nn7"));
    profile.join(".config").join("ferris-bar")
}

fn contains_ferris(s: &str) -> bool {
    let lower = s.to_lowercase();
    lower.contains("ferrisbar") || lower.contains("ferris-bar") || lower.contains("ferrisshell")
}

fn compute_score(checks: &[CheckItem]) -> (usize, usize, u32) {
    let total = checks.len();
    if total == 0 {
        return (0, 0, 0);
    }
    let passed = checks.iter().filter(|c| c.ok).count();
    let pct = ((passed * 100) + (total / 2)) / total;
    (passed, total, pct as u32)
}

fn format_reg_result(res: &win32::RegReadResult) -> String {
    match res {
        win32::RegReadResult::Value(v) => v.clone(),
        win32::RegReadResult::NotFound => "<not set>".to_string(),
        win32::RegReadResult::Error(code) => format!("<error {}>", code),
    }
}

fn collect_binaries(base: &Path) -> Vec<BinaryEntry> {
    let mut entries = Vec::new();
    let mut seen = Vec::new();

    if let Ok(rd) = fs::read_dir(base) {
        let mut found: Vec<(String, u64)> = Vec::new();
        for item in rd.flatten() {
            let file_name = item.file_name().to_string_lossy().into_owned();
            let lower = file_name.to_lowercase();
            let is_bin = lower.ends_with(".exe") || lower.ends_with(".dll");
            if is_bin {
                let sz = item.metadata().map(|m| m.len()).unwrap_or(0);
                found.push((file_name, sz));
            }
        }
        found.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        for (name, size_bytes) in found {
            seen.push(name.to_lowercase());
            entries.push(BinaryEntry {
                name,
                exists: true,
                size_bytes,
            });
        }
    }

    for &core in CORE_ARTIFACTS {
        let lower = core.to_lowercase();
        if (lower.ends_with(".exe") || lower.ends_with(".dll")) && !seen.contains(&lower) {
            entries.push(BinaryEntry {
                name: core.to_string(),
                exists: false,
                size_bytes: 0,
            });
        }
    }
    entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    entries
}

fn gather_report(base: &Path) -> ShellReport {
    let winlogon_key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon";
    let run_key = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";

    let hkcu_res = win32::read_reg_string(win32::HKEY_CURRENT_USER, winlogon_key, "Shell");
    let hklm_res = win32::read_reg_string(win32::HKEY_LOCAL_MACHINE, winlogon_key, "Shell");
    let run_res = win32::read_reg_string(win32::HKEY_CURRENT_USER, run_key, "FerrisBar");

    let hkcu_shell = format_reg_result(&hkcu_res);
    let hklm_shell = format_reg_result(&hklm_res);
    let autostart_run = format_reg_result(&run_res);

    let tray_primary = win32::query_window_class("Shell_TrayWnd");
    let tray_secondary = win32::query_window_class("Shell_SecondaryTrayWnd");

    let explorer_pids = win32::list_processes_by_name("explorer.exe");
    let ferris_bar_pids = win32::list_processes_by_name("ferrisbar.exe");
    let watchdog_pids = win32::list_processes_by_name("ferris-watchdog.exe");

    let binaries = collect_binaries(base);

    let mut checks = Vec::new();
    for &artifact in CORE_ARTIFACTS {
        let path = base.join(artifact);
        let meta = fs::metadata(&path).ok();
        let ok = meta.as_ref().map(|m| m.is_file() && m.len() > 0).unwrap_or(false);
        let detail = match meta {
            Some(m) if m.is_file() => format!("{} bytes", m.len()),
            _ => "missing".to_string(),
        };
        checks.push(CheckItem {
            name: artifact.to_string(),
            ok,
            detail,
        });
    }

    let hkcu_is_ferris = contains_ferris(&hkcu_shell);
    let hklm_is_ferris = contains_ferris(&hklm_shell);
    checks.push(CheckItem {
        name: "Winlogon\\Shell (HKCU)".to_string(),
        ok: hkcu_is_ferris,
        detail: hkcu_shell.clone(),
    });
    checks.push(CheckItem {
        name: "Winlogon\\Shell (HKLM)".to_string(),
        ok: hklm_is_ferris || !hklm_shell.starts_with("<error"),
        detail: hklm_shell.clone(),
    });

    let autostart_ok = matches!(run_res, win32::RegReadResult::Value(ref v) if !v.is_empty());
    checks.push(CheckItem {
        name: "Autostart Run\\FerrisBar".to_string(),
        ok: autostart_ok,
        detail: autostart_run.clone(),
    });

    checks.push(CheckItem {
        name: "Shell_TrayWnd".to_string(),
        ok: tray_primary.exists,
        detail: if !tray_primary.exists {
            "not found".to_string()
        } else if tray_primary.visible {
            format!("visible (0x{:X})", tray_primary.hwnd)
        } else {
            format!("hidden (0x{:X})", tray_primary.hwnd)
        },
    });

    checks.push(CheckItem {
        name: "explorer.exe".to_string(),
        ok: !explorer_pids.is_empty(),
        detail: if explorer_pids.is_empty() {
            "not running".to_string()
        } else {
            format!("running (pid {})", format_pids(&explorer_pids))
        },
    });

    checks.push(CheckItem {
        name: "FerrisBar.exe process".to_string(),
        ok: !ferris_bar_pids.is_empty(),
        detail: if ferris_bar_pids.is_empty() {
            "not running".to_string()
        } else {
            format!("running (pid {})", format_pids(&ferris_bar_pids))
        },
    });

    checks.push(CheckItem {
        name: "ferris-watchdog.exe process".to_string(),
        ok: !watchdog_pids.is_empty(),
        detail: if watchdog_pids.is_empty() {
            "not running".to_string()
        } else {
            format!("running (pid {})", format_pids(&watchdog_pids))
        },
    });

    let (passed, total, score_percent) = compute_score(&checks);

    ShellReport {
        base_dir: base.to_string_lossy().into_owned(),
        hkcu_shell,
        hklm_shell,
        autostart_run,
        shell_tray_exists: tray_primary.exists,
        shell_tray_visible: tray_primary.visible,
        secondary_tray_exists: tray_secondary.exists,
        secondary_tray_visible: tray_secondary.visible,
        explorer_pids,
        ferris_bar_pids,
        watchdog_pids,
        binaries,
        checks,
        passed,
        total,
        score_percent,
    }
}

fn format_pids(pids: &[u32]) -> String {
    pids.iter()
        .map(|p| p.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn format_json(r: &ShellReport) -> String {
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str(&format!("  \"base_dir\": \"{}\",\n", json_escape(&r.base_dir)));
    s.push_str(&format!("  \"score_percent\": {},\n", r.score_percent));
    s.push_str(&format!("  \"passed\": {},\n", r.passed));
    s.push_str(&format!("  \"total\": {},\n", r.total));
    s.push_str(&format!("  \"hkcu_winlogon_shell\": \"{}\",\n", json_escape(&r.hkcu_shell)));
    s.push_str(&format!("  \"hklm_winlogon_shell\": \"{}\",\n", json_escape(&r.hklm_shell)));
    s.push_str(&format!("  \"autostart_run_ferrisbar\": \"{}\",\n", json_escape(&r.autostart_run)));
    s.push_str(&format!(
        "  \"shell_tray_wnd\": {{\"exists\": {}, \"visible\": {}}},\n",
        r.shell_tray_exists, r.shell_tray_visible
    ));
    s.push_str(&format!(
        "  \"shell_secondary_tray_wnd\": {{\"exists\": {}, \"visible\": {}}},\n",
        r.secondary_tray_exists, r.secondary_tray_visible
    ));
    s.push_str(&format!("  \"explorer_pids\": [{}],\n", format_pids(&r.explorer_pids)));
    s.push_str(&format!("  \"ferris_bar_pids\": [{}],\n", format_pids(&r.ferris_bar_pids)));
    s.push_str(&format!("  \"watchdog_pids\": [{}],\n", format_pids(&r.watchdog_pids)));

    s.push_str("  \"binaries\": [\n");
    for (i, b) in r.binaries.iter().enumerate() {
        let comma = if i + 1 < r.binaries.len() { "," } else { "" };
        s.push_str(&format!(
            "    {{\"name\": \"{}\", \"exists\": {}, \"size_bytes\": {}}}{}\n",
            json_escape(&b.name),
            b.exists,
            b.size_bytes,
            comma
        ));
    }
    s.push_str("  ],\n");

    s.push_str("  \"checks\": [\n");
    for (i, c) in r.checks.iter().enumerate() {
        let comma = if i + 1 < r.checks.len() { "," } else { "" };
        s.push_str(&format!(
            "    {{\"name\": \"{}\", \"ok\": {}, \"detail\": \"{}\"}}{}\n",
            json_escape(&c.name),
            c.ok,
            json_escape(&c.detail),
            comma
        ));
    }
    s.push_str("  ]\n");
    s.push_str("}\n");
    s
}

fn format_text(r: &ShellReport) -> String {
    let mut s = String::new();
    s.push_str("FerrisShell Replacement Readiness\n");
    s.push_str("=================================\n");
    s.push_str(&format!("Base Dir : {}\n", r.base_dir));
    s.push_str(&format!(
        "Score    : {}% ({}/{})\n\n",
        r.score_percent, r.passed, r.total
    ));

    s.push_str("Checks:\n");
    for c in &r.checks {
        let tag = if c.ok { "[OK]" } else { "[--]" };
        s.push_str(&format!("  {} {:<30} {}\n", tag, c.name, c.detail));
    }

    s.push_str(&format!(
        "\nTray State:\n  Shell_TrayWnd          exists={} visible={}\n  Shell_SecondaryTrayWnd exists={} visible={}\n",
        r.shell_tray_exists, r.shell_tray_visible, r.secondary_tray_exists, r.secondary_tray_visible
    ));

    s.push_str(&format!("\nDeployed Binaries ({}):\n", r.binaries.len()));
    for b in &r.binaries {
        let status = if b.exists { "[OK]" } else { "[MISSING]" };
        s.push_str(&format!(
            "  {} {:<26} {:>10} bytes\n",
            status, b.name, b.size_bytes
        ));
    }
    s
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut json = false;
    for arg in &args {
        match arg.as_str() {
            "--json" => json = true,
            "-h" | "--help" => {
                println!("Usage: ferris-shell-info [--json]");
                println!("Checks FerrisShell replacement readiness and prints a score.");
                return;
            }
            other => {
                eprintln!("Unknown argument: {}", other);
                eprintln!("Usage: ferris-shell-info [--json]");
                std::process::exit(2);
            }
        }
    }

    let base = ferris_base_dir();
    let report = gather_report(&base);
    if json {
        print!("{}", format_json(&report));
    } else {
        print!("{}", format_text(&report));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_score_empty() {
        assert_eq!(compute_score(&[]), (0, 0, 0));
    }

    #[test]
    fn test_compute_score_partial() {
        let checks = vec![
            CheckItem { name: "a".into(), ok: true, detail: "ok".into() },
            CheckItem { name: "b".into(), ok: false, detail: "no".into() },
            CheckItem { name: "c".into(), ok: true, detail: "ok".into() },
        ];
        assert_eq!(compute_score(&checks), (2, 3, 67));
    }

    #[test]
    fn test_json_escape() {
        assert_eq!(
            json_escape("C:\\Users\\a\"b\n\t"),
            "C:\\\\Users\\\\a\\\"b\\n\\t"
        );
    }

    #[test]
    fn test_contains_ferris() {
        assert!(contains_ferris(r"C:\Users\x\.config\ferris-bar\FerrisBar.exe"));
        assert!(contains_ferris("FerrisShell.exe"));
        assert!(!contains_ferris("explorer.exe"));
    }

    #[test]
    fn test_format_pids() {
        assert_eq!(format_pids(&[]), "");
        assert_eq!(format_pids(&[100, 2048]), "100, 2048");
    }

    #[test]
    fn test_format_json_contains_fields() {
        let r = ShellReport {
            base_dir: r"C:\test".into(),
            hkcu_shell: "<not set>".into(),
            hklm_shell: "explorer.exe".into(),
            autostart_run: "<not set>".into(),
            shell_tray_exists: true,
            shell_tray_visible: true,
            secondary_tray_exists: false,
            secondary_tray_visible: false,
            explorer_pids: vec![1234],
            ferris_bar_pids: vec![],
            watchdog_pids: vec![],
            binaries: vec![BinaryEntry {
                name: "FerrisBar.exe".into(),
                exists: true,
                size_bytes: 123,
            }],
            checks: vec![CheckItem {
                name: "FerrisBar.exe".into(),
                ok: true,
                detail: "123 bytes".into(),
            }],
            passed: 1,
            total: 1,
            score_percent: 100,
        };
        let j = format_json(&r);
        assert!(j.contains("\"score_percent\": 100"));
        assert!(j.contains("\"explorer_pids\": [1234]"));
        assert!(j.contains("\"base_dir\": \"C:\\\\test\""));
    }
}
