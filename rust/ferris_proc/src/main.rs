#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::env;
use std::ffi::c_void;
use std::io::{self, BufRead, Write};
use std::mem::{size_of, zeroed};
use std::process::ExitCode;

// Win32 constants
const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
const INVALID_HANDLE_VALUE: isize = -1;
const PROCESS_TERMINATE: u32 = 0x0001;
const PROCESS_VM_READ: u32 = 0x0010;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const MAX_PATH: usize = 260;

type HANDLE = *mut c_void;
type BOOL = i32;
type DWORD = u32;
type LONG = i32;
type WCHAR = u16;
type ULONG_PTR = usize;
type SIZE_T = usize;

#[repr(C)]
struct PROCESSENTRY32W {
    dwSize: DWORD,
    cntUsage: DWORD,
    th32ProcessID: DWORD,
    th32DefaultHeapID: ULONG_PTR,
    th32ModuleID: DWORD,
    cntThreads: DWORD,
    th32ParentProcessID: DWORD,
    pcPriClassBase: LONG,
    dwFlags: DWORD,
    szExeFile: [WCHAR; MAX_PATH],
}

#[repr(C)]
struct PROCESS_MEMORY_COUNTERS {
    cb: DWORD,
    PageFaultCount: DWORD,
    PeakWorkingSetSize: SIZE_T,
    WorkingSetSize: SIZE_T,
    QuotaPeakPagedPoolUsage: SIZE_T,
    QuotaPagedPoolUsage: SIZE_T,
    QuotaPeakNonPagedPoolUsage: SIZE_T,
    QuotaNonPagedPoolUsage: SIZE_T,
    PagefileUsage: SIZE_T,
    PeakPagefileUsage: SIZE_T,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FILETIME {
    dwLowDateTime: DWORD,
    dwHighDateTime: DWORD,
}

impl FILETIME {
    fn to_u64(self) -> u64 {
        ((self.dwHighDateTime as u64) << 32) | (self.dwLowDateTime as u64)
    }
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateToolhelp32Snapshot(dwFlags: DWORD, th32ProcessID: DWORD) -> HANDLE;
    fn Process32FirstW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
    fn Process32NextW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
    fn OpenProcess(dwDesiredAccess: DWORD, bInheritHandle: BOOL, dwProcessId: DWORD) -> HANDLE;
    fn CloseHandle(hObject: HANDLE) -> BOOL;
    fn TerminateProcess(hProcess: HANDLE, uExitCode: u32) -> BOOL;
    fn GetLastError() -> DWORD;
    fn QueryFullProcessImageNameW(
        hProcess: HANDLE,
        dwFlags: DWORD,
        lpExeName: *mut WCHAR,
        lpdwSize: *mut DWORD,
    ) -> BOOL;
    fn GetProcessTimes(
        hProcess: HANDLE,
        lpCreationTime: *mut FILETIME,
        lpExitTime: *mut FILETIME,
        lpKernelTime: *mut FILETIME,
        lpUserTime: *mut FILETIME,
    ) -> BOOL;
}

#[link(name = "psapi")]
extern "system" {
    fn GetProcessMemoryInfo(
        Process: HANDLE,
        ppsmemCounters: *mut PROCESS_MEMORY_COUNTERS,
        cb: DWORD,
    ) -> BOOL;
}

struct SafeHandle(HANDLE);

impl SafeHandle {
    fn is_valid(&self) -> bool {
        !self.0.is_null() && self.0 as isize != INVALID_HANDLE_VALUE
    }
}

impl Drop for SafeHandle {
    fn drop(&mut self) {
        if self.is_valid() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
struct ProcessInfo {
    pid: u32,
    ppid: u32,
    name: String,
    exe_path: Option<String>,
    threads: u32,
    priority: i32,
    working_set_bytes: u64,
    peak_working_set_bytes: u64,
    pagefile_bytes: u64,
    page_faults: u32,
    cpu_kernel_ms: u64,
    cpu_user_ms: u64,
}

fn wide_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

fn query_process_details(info: &mut ProcessInfo) {
    if info.pid == 0 {
        return;
    }

    // Try with VM_READ first for GetProcessMemoryInfo; fall back to QUERY_LIMITED_INFORMATION.
    let mut handle = SafeHandle(unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
            0,
            info.pid,
        )
    });
    if !handle.is_valid() {
        handle = SafeHandle(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, info.pid) });
    }
    if !handle.is_valid() {
        return;
    }

    // Memory info
    let mut pmc: PROCESS_MEMORY_COUNTERS = unsafe { zeroed() };
    pmc.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as DWORD;
    if unsafe { GetProcessMemoryInfo(handle.0, &mut pmc, pmc.cb) } != 0 {
        info.working_set_bytes = pmc.WorkingSetSize as u64;
        info.peak_working_set_bytes = pmc.PeakWorkingSetSize as u64;
        info.pagefile_bytes = pmc.PagefileUsage as u64;
        info.page_faults = pmc.PageFaultCount;
    }

    // Full image path
    let mut path_buf = vec![0u16; 1024];
    let mut size = path_buf.len() as DWORD;
    if unsafe { QueryFullProcessImageNameW(handle.0, 0, path_buf.as_mut_ptr(), &mut size) } != 0 {
        info.exe_path = Some(String::from_utf16_lossy(&path_buf[..size as usize]));
    }

    // CPU times (100-nanosecond intervals -> milliseconds)
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    if unsafe { GetProcessTimes(handle.0, &mut creation, &mut exit, &mut kernel, &mut user) } != 0 {
        info.cpu_kernel_ms = kernel.to_u64() / 10_000;
        info.cpu_user_ms = user.to_u64() / 10_000;
    }
}

fn list_processes() -> Result<Vec<ProcessInfo>, String> {
    let snap = SafeHandle(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) });
    if !snap.is_valid() {
        return Err(format!(
            "CreateToolhelp32Snapshot failed (error {})",
            unsafe { GetLastError() }
        ));
    }

    let mut entry: PROCESSENTRY32W = unsafe { zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as DWORD;

    let mut procs = Vec::new();
    let mut ok = unsafe { Process32FirstW(snap.0, &mut entry) };
    while ok != 0 {
        let mut info = ProcessInfo {
            pid: entry.th32ProcessID,
            ppid: entry.th32ParentProcessID,
            name: wide_to_string(&entry.szExeFile),
            threads: entry.cntThreads,
            priority: entry.pcPriClassBase,
            ..Default::default()
        };
        query_process_details(&mut info);
        procs.push(info);
        ok = unsafe { Process32NextW(snap.0, &mut entry) };
    }

    Ok(procs)
}

fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.1} KiB", b / KIB)
    } else {
        format!("{} B", bytes)
    }
}

fn format_duration_ms(ms: u64) -> String {
    let secs = ms / 1000;
    let rem_ms = ms % 1000;
    let mins = secs / 60;
    let rem_secs = secs % 60;
    let hours = mins / 60;
    let rem_mins = mins % 60;
    if hours > 0 {
        format!("{}:{:02}:{:02}.{:03}", hours, rem_mins, rem_secs, rem_ms)
    } else if mins > 0 {
        format!("{}:{:02}.{:03}", mins, rem_secs, rem_ms)
    } else {
        format!("{}.{:03}s", rem_secs, rem_ms)
    }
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

fn process_to_json(p: &ProcessInfo) -> String {
    let exe_json = match &p.exe_path {
        Some(path) => format!("\"{}\"", json_escape(path)),
        None => "null".to_string(),
    };
    format!(
        "{{\"pid\":{},\"ppid\":{},\"name\":\"{}\",\"exe_path\":{},\"threads\":{},\"priority\":{},\"working_set_bytes\":{},\"peak_working_set_bytes\":{},\"pagefile_bytes\":{},\"page_faults\":{},\"cpu_kernel_ms\":{},\"cpu_user_ms\":{}}}",
        p.pid,
        p.ppid,
        json_escape(&p.name),
        exe_json,
        p.threads,
        p.priority,
        p.working_set_bytes,
        p.peak_working_set_bytes,
        p.pagefile_bytes,
        p.page_faults,
        p.cpu_kernel_ms,
        p.cpu_user_ms
    )
}

fn processes_to_json(procs: &[ProcessInfo]) -> String {
    let items: Vec<String> = procs.iter().map(process_to_json).collect();
    format!("[{}]", items.join(","))
}

fn print_table(procs: &[ProcessInfo]) {
    println!(
        "{:>7} {:>7} {:>11} {:>7}  {}",
        "PID", "PPID", "RAM", "THREADS", "NAME"
    );
    println!("{}", "-".repeat(64));
    for p in procs {
        println!(
            "{:>7} {:>7} {:>11} {:>7}  {}",
            p.pid,
            p.ppid,
            format_bytes(p.working_set_bytes),
            p.threads,
            p.name
        );
    }
}

fn sort_by_ram_desc(procs: &mut [ProcessInfo]) {
    procs.sort_by(|a, b| {
        b.working_set_bytes
            .cmp(&a.working_set_bytes)
            .then_with(|| a.pid.cmp(&b.pid))
    });
}

fn filter_by_name(procs: &[ProcessInfo], needle: &str) -> Vec<ProcessInfo> {
    let lower = needle.to_lowercase();
    procs
        .iter()
        .filter(|p| {
            p.name.to_lowercase().contains(&lower)
                || p.exe_path
                    .as_deref()
                    .map(|path| path.to_lowercase().contains(&lower))
                    .unwrap_or(false)
        })
        .cloned()
        .collect()
}

fn parse_top_limit(args: &[String]) -> Result<(usize, bool), String> {
    let mut limit = 15usize;
    let mut json = false;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--json" {
            json = true;
        } else if a == "--limit" || a == "-n" {
            i += 1;
            let val = args
                .get(i)
                .ok_or_else(|| format!("missing value for {}", a))?;
            limit = val
                .parse::<usize>()
                .map_err(|_| format!("invalid limit '{}'", val))?;
        } else if let Some(val) = a.strip_prefix("--limit=") {
            limit = val
                .parse::<usize>()
                .map_err(|_| format!("invalid limit '{}'", val))?;
        } else {
            return Err(format!("unknown argument '{}' for top", a));
        }
        i += 1;
    }
    Ok((limit, json))
}

fn kill_process(pid: u32) -> Result<(), String> {
    if pid == 0 || pid == 4 {
        return Err(format!("refusing to terminate system process PID {}", pid));
    }
    let handle = SafeHandle(unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) });
    if !handle.is_valid() {
        return Err(format!(
            "OpenProcess({}) failed (error {})",
            pid,
            unsafe { GetLastError() }
        ));
    }
    if unsafe { TerminateProcess(handle.0, 1) } == 0 {
        return Err(format!(
            "TerminateProcess({}) failed (error {})",
            pid,
            unsafe { GetLastError() }
        ));
    }
    Ok(())
}

fn confirm_kill(pid: u32, name: Option<&str>) -> bool {
    match name {
        Some(n) => eprint!("Terminate process {} ({})? [y/N]: ", pid, n),
        None => eprint!("Terminate process {}? [y/N]: ", pid),
    }
    let _ = io::stderr().flush();
    let mut line = String::new();
    match io::stdin().lock().read_line(&mut line) {
        Ok(0) | Err(_) => false,
        Ok(_) => {
            let trimmed = line.trim().to_ascii_lowercase();
            trimmed == "y" || trimmed == "yes"
        }
    }
}

fn print_usage() {
    println!("ferris-proc - lightweight Windows process tool");
    println!();
    println!("USAGE:");
    println!("  ferris-proc list [--json]");
    println!("  ferris-proc top [--limit N] [--json]");
    println!("  ferris-proc find <name> [--json]");
    println!("  ferris-proc info <pid> [--json]");
    println!("  ferris-proc kill <pid> [--yes|-y]");
}

fn run(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        print_usage();
        return Ok(());
    }

    match args[0].as_str() {
        "-h" | "--help" | "help" => {
            print_usage();
            Ok(())
        }
        "list" => {
            let json = args[1..].iter().any(|a| a == "--json");
            let mut procs = list_processes()?;
            procs.sort_by_key(|p| p.pid);
            if json {
                println!("{}", processes_to_json(&procs));
            } else {
                print_table(&procs);
                println!("\nTotal: {} processes", procs.len());
            }
            Ok(())
        }
        "top" => {
            let (limit, json) = parse_top_limit(&args[1..])?;
            let mut procs = list_processes()?;
            sort_by_ram_desc(&mut procs);
            procs.truncate(limit);
            if json {
                println!("{}", processes_to_json(&procs));
            } else {
                print_table(&procs);
            }
            Ok(())
        }
        "find" => {
            let mut json = false;
            let mut name: Option<&str> = None;
            for a in &args[1..] {
                if a == "--json" {
                    json = true;
                } else if name.is_none() {
                    name = Some(a.as_str());
                } else {
                    return Err(format!("unexpected argument '{}' for find", a));
                }
            }
            let needle = name.ok_or_else(|| "missing <name> for find".to_string())?;
            let procs = list_processes()?;
            let matches = filter_by_name(&procs, needle);
            if json {
                println!("{}", processes_to_json(&matches));
            } else if matches.is_empty() {
                println!("No processes matching '{}'", needle);
            } else {
                print_table(&matches);
                println!("\nFound: {} process(es)", matches.len());
            }
            Ok(())
        }
        "info" => {
            let mut json = false;
            let mut pid_arg: Option<&str> = None;
            for a in &args[1..] {
                if a == "--json" {
                    json = true;
                } else if pid_arg.is_none() {
                    pid_arg = Some(a.as_str());
                } else {
                    return Err(format!("unexpected argument '{}' for info", a));
                }
            }
            let pid_str = pid_arg.ok_or_else(|| "missing <pid> for info".to_string())?;
            let pid: u32 = pid_str
                .parse()
                .map_err(|_| format!("invalid PID '{}'", pid_str))?;
            let procs = list_processes()?;
            let p = procs
                .into_iter()
                .find(|p| p.pid == pid)
                .ok_or_else(|| format!("process with PID {} not found", pid))?;
            if json {
                println!("{}", process_to_json(&p));
            } else {
                println!("PID:          {}", p.pid);
                println!("PPID:         {}", p.ppid);
                println!("Name:         {}", p.name);
                println!("Path:         {}", p.exe_path.as_deref().unwrap_or("<unavailable>"));
                println!("Threads:      {}", p.threads);
                println!("Priority:     {}", p.priority);
                println!("Working Set:  {} ({} B)", format_bytes(p.working_set_bytes), p.working_set_bytes);
                println!("Peak WS:      {} ({} B)", format_bytes(p.peak_working_set_bytes), p.peak_working_set_bytes);
                println!("Pagefile:     {} ({} B)", format_bytes(p.pagefile_bytes), p.pagefile_bytes);
                println!("Page Faults:  {}", p.page_faults);
                println!("CPU Kernel:   {}", format_duration_ms(p.cpu_kernel_ms));
                println!("CPU User:     {}", format_duration_ms(p.cpu_user_ms));
            }
            Ok(())
        }
        "kill" => {
            let mut yes = false;
            let mut pid_arg: Option<&str> = None;
            for a in &args[1..] {
                if a == "--yes" || a == "-y" {
                    yes = true;
                } else if pid_arg.is_none() {
                    pid_arg = Some(a.as_str());
                } else {
                    return Err(format!("unexpected argument '{}' for kill", a));
                }
            }
            let pid_str = pid_arg.ok_or_else(|| "missing <pid> for kill".to_string())?;
            let pid: u32 = pid_str
                .parse()
                .map_err(|_| format!("invalid PID '{}'", pid_str))?;
            if pid == 0 || pid == 4 {
                return Err(format!("refusing to terminate system process PID {}", pid));
            }
            let proc_name = list_processes()
                .ok()
                .and_then(|ps| ps.into_iter().find(|p| p.pid == pid).map(|p| p.name));
            if !yes && !confirm_kill(pid, proc_name.as_deref()) {
                return Err("aborted".to_string());
            }
            kill_process(pid)?;
            println!("Terminated PID {}", pid);
            Ok(())
        }
        other => Err(format!("unknown subcommand '{}'. Use --help for usage.", other)),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {}", e);
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KiB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MiB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.00 GiB");
    }

    #[test]
    fn test_format_duration_ms() {
        assert_eq!(format_duration_ms(42), "0.042s");
        assert_eq!(format_duration_ms(65_123), "1:05.123");
        assert_eq!(format_duration_ms(3_661_005), "1:01:01.005");
    }

    #[test]
    fn test_json_escape() {
        assert_eq!(json_escape("C:\\a\\\"b\"\n\t"), "C:\\\\a\\\\\\\"b\\\"\\n\\t");
    }

    #[test]
    fn test_wide_to_string() {
        let buf = [b'a' as u16, b'b' as u16, b'c' as u16, 0, b'z' as u16];
        assert_eq!(wide_to_string(&buf), "abc");
    }

    #[test]
    fn test_sort_and_filter() {
        let mut procs = vec![
            ProcessInfo {
                pid: 10,
                name: "alpha.exe".into(),
                working_set_bytes: 100,
                ..Default::default()
            },
            ProcessInfo {
                pid: 20,
                name: "Beta.exe".into(),
                exe_path: Some("C:\\Tools\\beta.exe".into()),
                working_set_bytes: 500,
                ..Default::default()
            },
            ProcessInfo {
                pid: 30,
                name: "gamma.exe".into(),
                working_set_bytes: 300,
                ..Default::default()
            },
        ];
        sort_by_ram_desc(&mut procs);
        assert_eq!(procs.iter().map(|p| p.pid).collect::<Vec<_>>(), vec![20, 30, 10]);
        let found = filter_by_name(&procs, "beta");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].pid, 20);
        let found_path = filter_by_name(&procs, "tools");
        assert_eq!(found_path.len(), 1);
        assert_eq!(found_path[0].pid, 20);
    }

    #[test]
    fn test_parse_top_limit() {
        let args: Vec<String> = vec!["--limit".into(), "5".into(), "--json".into()];
        assert_eq!(parse_top_limit(&args).unwrap(), (5, true));
        let args2: Vec<String> = vec!["--limit=8".into()];
        assert_eq!(parse_top_limit(&args2).unwrap(), (8, false));
        let bad: Vec<String> = vec!["--limit".into(), "abc".into()];
        assert!(parse_top_limit(&bad).is_err());
    }

    #[test]
    fn test_process_to_json_roundtrip_shape() {
        let p = ProcessInfo {
            pid: 42,
            ppid: 1,
            name: "test.exe".into(),
            exe_path: Some("C:\\test.exe".into()),
            threads: 4,
            priority: 8,
            working_set_bytes: 1024,
            ..Default::default()
        };
        let j = process_to_json(&p);
        assert!(j.contains("\"pid\":42"));
        assert!(j.contains("\"name\":\"test.exe\""));
        assert!(j.contains("\"exe_path\":\"C:\\\\test.exe\""));
        assert!(j.contains("\"working_set_bytes\":1024"));
    }

    #[test]
    fn test_list_processes_includes_self() {
        let my_pid = std::process::id();
        let procs = list_processes().expect("list_processes should succeed");
        assert!(!procs.is_empty());
        let me = procs.iter().find(|p| p.pid == my_pid).expect("current pid should be listed");
        assert!(me.working_set_bytes > 0);
        assert!(me.threads >= 1);
    }

    #[test]
    fn test_kill_refuses_system_pids() {
        assert!(kill_process(0).is_err());
        assert!(kill_process(4).is_err());
    }
}
