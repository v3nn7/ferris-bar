//! ferris-watchdog: tiny safety net for FerrisBar.
//!
//! Blocks (near 0% CPU) on the FerrisBar.exe process handle via WaitForSingleObject
//! with a 1s timeout. While FerrisBar.exe is alive, it also keeps companions alive
//! (with a 3s cooldown between restarts so updates/shutdowns never spam-loop):
//!   - ferris-desktop.exe when explorer.exe is NOT running and ferris-desktop.exe is missing
//!   - ferris-secbar.exe when multi-monitor (SM_CMONITORS > 1) and ferris-secbar.exe is missing
//!
//! When FerrisBar.exe ends - clean exit, `taskkill /f`, crash - it re-shows the
//! Windows taskbar (`Shell_TrayWnd` + every `Shell_SecondaryTrayWnd`), so the
//! user is never stranded without a taskbar.
//!
//! Usage:
//!   ferris-watchdog [--pid <PID>] [--name <EXE>] [--find-timeout <SECS>]
//!   ferris-watchdog --restore-now
//!   ferris-watchdog --status
//!   ferris-watchdog --help
//!
//! Exit codes: 0 ok, 1 bad args, 2 target process not found / not openable,
//!             3 wait failed (taskbar is still restored before exiting).

#![cfg_attr(not(test), windows_subsystem = "windows")]

use std::ffi::c_void;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------------------
// Minimal Win32 FFI (kernel32 + user32), no external crates.
// ---------------------------------------------------------------------------
#[allow(clippy::upper_case_acronyms)]
type HANDLE = *mut c_void;
#[allow(clippy::upper_case_acronyms)]
type HWND = *mut c_void;
#[allow(clippy::upper_case_acronyms)]
type BOOL = i32;

const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;
const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
const SYNCHRONIZE: u32 = 0x0010_0000;
const WAIT_OBJECT_0: u32 = 0;
const WAIT_TIMEOUT: u32 = 0x0000_0102;
const SW_SHOW: i32 = 5;
const SM_CMONITORS: i32 = 80;
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CF_UNICODETEXT: u32 = 13;
const MAX_PATH: usize = 260;

#[repr(C)]
#[allow(non_snake_case)]
struct PROCESSENTRY32W {
    dwSize: u32,
    cntUsage: u32,
    th32ProcessID: u32,
    th32DefaultHeapID: usize,
    th32ModuleID: u32,
    cntThreads: u32,
    th32ParentProcessID: u32,
    pcPriClassBase: i32,
    dwFlags: u32,
    szExeFile: [u16; MAX_PATH],
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateToolhelp32Snapshot(dwFlags: u32, th32ProcessID: u32) -> HANDLE;
    fn Process32FirstW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
    fn Process32NextW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
    fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: BOOL, dwProcessId: u32) -> HANDLE;
    fn WaitForSingleObject(hHandle: HANDLE, dwMilliseconds: u32) -> u32;
    fn CloseHandle(hObject: HANDLE) -> BOOL;
    fn GetLastError() -> u32;
    fn Sleep(dwMilliseconds: u32);
    fn GlobalLock(hMem: HANDLE) -> *const c_void;
    fn GlobalUnlock(hMem: HANDLE) -> BOOL;
    fn GlobalSize(hMem: HANDLE) -> usize;
}

#[link(name = "user32")]
extern "system" {
    fn FindWindowW(lpClassName: *const u16, lpWindowName: *const u16) -> HWND;
    fn FindWindowExW(
        hWndParent: HWND,
        hWndChildAfter: HWND,
        lpszClass: *const u16,
        lpszWindow: *const u16,
    ) -> HWND;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    fn IsWindowVisible(hWnd: HWND) -> BOOL;
    fn GetSystemMetrics(nIndex: i32) -> i32;
    fn GetClipboardSequenceNumber() -> u32;
    fn OpenClipboard(hWndNewOwner: HWND) -> BOOL;
    fn GetClipboardData(uFormat: u32) -> HANDLE;
    fn CloseClipboard() -> BOOL;
}

/// RAII wrapper so handles are always closed.
struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(self.0) };
        }
    }
}

// ---------------------------------------------------------------------------
// Pure helpers (unit-tested)
// ---------------------------------------------------------------------------
const DEFAULT_TARGET: &str = "FerrisBar.exe";
const DEFAULT_FIND_TIMEOUT_SECS: u32 = 10;
const EXPLORER_EXE_NAME: &str = "explorer.exe";
const DESKTOP_EXE_NAME: &str = "ferris-desktop.exe";
const SECBAR_EXE_NAME: &str = "ferris-secbar.exe";
const DESKTOP_EXE_PATH: &str = r"C:\Users\v3nn7\.config\ferris-bar\ferris-desktop.exe";
const SECBAR_EXE_PATH: &str = r"C:\Users\v3nn7\.config\ferris-bar\ferris-secbar.exe";
const CLIPBOARD_POLL_INTERVAL_MS: u32 = 500;
const COMPANION_CHECK_INTERVAL_MS: u32 = 4000;
const COMPANION_RESTART_COOLDOWN: Duration = Duration::from_secs(3);
const CLIP_MAX_ENTRIES: usize = 40;
const CLIP_MAX_TEXT_CHARS: usize = 32_768;

// ---------------------------------------------------------------------------
// Clipboard history watcher (matches ferris-clip-ui history.tsv format)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct ClipRecord {
    pinned: bool,
    timestamp_unix: i64,
    text: String,
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn escape_tsv_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn unescape_tsv_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn parse_history_tsv(data: &str) -> Vec<ClipRecord> {
    let mut out = Vec::new();
    for line in data.lines() {
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(3, '\t');
        let Some(flag) = parts.next() else { continue };
        let Some(ts_str) = parts.next() else { continue };
        let Some(raw_text) = parts.next() else { continue };
        let text = unescape_tsv_field(raw_text);
        if text.trim().is_empty() {
            continue;
        }
        if out.iter().any(|r: &ClipRecord| r.text == text) {
            continue;
        }
        out.push(ClipRecord {
            pinned: flag == "P",
            timestamp_unix: ts_str.parse::<i64>().unwrap_or(0),
            text,
        });
    }
    out
}

fn serialize_history_tsv(records: &[ClipRecord]) -> String {
    let mut out = String::new();
    for r in records {
        out.push(if r.pinned { 'P' } else { 'T' });
        out.push('\t');
        out.push_str(&r.timestamp_unix.to_string());
        out.push('\t');
        out.push_str(&escape_tsv_field(&r.text));
        out.push('\n');
    }
    out
}

fn record_clip_text(records: &mut Vec<ClipRecord>, raw: &str, now_unix: i64, max_entries: usize) -> bool {
    if raw.trim().is_empty() {
        return false;
    }
    let text: String = if raw.chars().count() > CLIP_MAX_TEXT_CHARS {
        raw.chars().take(CLIP_MAX_TEXT_CHARS).collect()
    } else {
        raw.to_string()
    };
    if let Some(pos) = records.iter().position(|r| r.text == text) {
        let mut existing = records.remove(pos);
        existing.timestamp_unix = now_unix;
        records.insert(0, existing);
    } else {
        records.insert(
            0,
            ClipRecord {
                pinned: false,
                timestamp_unix: now_unix,
                text,
            },
        );
    }
    while records.len() > max_entries {
        let remove_idx = records
            .iter()
            .rposition(|r| !r.pinned)
            .unwrap_or(records.len() - 1);
        records.remove(remove_idx);
    }
    true
}

fn clip_history_path() -> PathBuf {
    std::env::temp_dir()
        .join("ferris-clip-cache")
        .join("history.tsv")
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn read_clipboard_text() -> Option<String> {
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let h_data = GetClipboardData(CF_UNICODETEXT);
        let text = if !h_data.is_null() {
            let size = GlobalSize(h_data);
            let ptr = GlobalLock(h_data) as *const u16;
            if !ptr.is_null() && size >= 2 {
                let max_u16 = (size / 2).min(CLIP_MAX_TEXT_CHARS * 2 + 1);
                let slice = std::slice::from_raw_parts(ptr, max_u16);
                let len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
                let s = String::from_utf16_lossy(&slice[..len]);
                GlobalUnlock(h_data);
                Some(s)
            } else {
                if !ptr.is_null() {
                    GlobalUnlock(h_data);
                }
                None
            }
        } else {
            None
        };
        CloseClipboard();
        text
    }
}

fn save_history_atomic(path: &Path, records: &[ClipRecord]) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let data = serialize_history_tsv(records);
    let tmp = path.with_extension("tsv.tmp");
    if fs::write(&tmp, &data).is_ok() {
        if fs::rename(&tmp, path).is_err() {
            let _ = fs::remove_file(&tmp);
            let _ = fs::write(path, &data);
        }
    } else {
        let _ = fs::write(path, &data);
    }
}

struct ClipboardWatcher {
    history_path: PathBuf,
    last_seq: u32,
    last_hash: Option<u64>,
}

impl ClipboardWatcher {
    fn new() -> Self {
        let last_seq = unsafe { GetClipboardSequenceNumber() };
        Self {
            history_path: clip_history_path(),
            last_seq,
            last_hash: None,
        }
    }

    fn tick(&mut self) {
        let seq = unsafe { GetClipboardSequenceNumber() };
        if seq == self.last_seq {
            return;
        }
        self.last_seq = seq;

        let Some(text) = read_clipboard_text() else {
            return;
        };
        if text.trim().is_empty() {
            return;
        }
        let hash = fnv1a_64(text.as_bytes());
        if self.last_hash == Some(hash) {
            return;
        }
        self.last_hash = Some(hash);

        let mut records = fs::read_to_string(&self.history_path)
            .map(|s| parse_history_tsv(&s))
            .unwrap_or_default();
        if record_clip_text(&mut records, &text, now_unix_secs(), CLIP_MAX_ENTRIES) {
            save_history_atomic(&self.history_path, &records);
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct CompanionSnapshot {
    explorer_running: bool,
    desktop_running: bool,
    secbar_running: bool,
}

fn cooldown_elapsed(last_attempt: Option<Instant>, now: Instant, cooldown: Duration) -> bool {
    match last_attempt {
        None => true,
        Some(t) => now.saturating_duration_since(t) >= cooldown,
    }
}

fn should_restart_desktop(
    snap: &CompanionSnapshot,
    last_attempt: Option<Instant>,
    now: Instant,
    cooldown: Duration,
) -> bool {
    !snap.explorer_running && !snap.desktop_running && cooldown_elapsed(last_attempt, now, cooldown)
}

fn should_restart_secbar(
    snap: &CompanionSnapshot,
    monitor_count: i32,
    last_attempt: Option<Instant>,
    now: Instant,
    cooldown: Duration,
) -> bool {
    monitor_count > 1 && !snap.secbar_running && cooldown_elapsed(last_attempt, now, cooldown)
}

#[derive(Debug, PartialEq, Eq)]
enum Mode {
    Watch {
        pid: Option<u32>,
        name: String,
        find_timeout_secs: u32,
    },
    RestoreNow,
    Status,
    Help,
}

fn parse_args<I, S>(args: I) -> Result<Mode, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut pid = None;
    let mut name = DEFAULT_TARGET.to_string();
    let mut find_timeout_secs = DEFAULT_FIND_TIMEOUT_SECS;
    let mut restore = false;
    let mut status = false;
    let mut help = false;

    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        let arg = arg.as_ref();
        // Support both "--pid 123" and "--pid=123".
        let (key, inline) = match arg.split_once('=') {
            Some((k, v)) if k.starts_with("--") => (k, Some(v.to_string())),
            _ => (arg, None),
        };
        let mut value = |flag: &str| -> Result<String, String> {
            match inline.clone() {
                Some(v) => Ok(v),
                None => it
                    .next()
                    .map(|s| s.as_ref().to_string())
                    .ok_or_else(|| format!("{flag} requires a value")),
            }
        };
        match key {
            "--pid" | "-p" => {
                let v = value("--pid")?;
                let p = parse_pid(&v)?;
                pid = Some(p);
            }
            "--name" | "-n" => {
                let v = value("--name")?;
                if v.trim().is_empty() {
                    return Err("--name must not be empty".into());
                }
                name = v;
            }
            "--find-timeout" => {
                let v = value("--find-timeout")?;
                find_timeout_secs = v
                    .trim()
                    .parse()
                    .map_err(|_| format!("invalid --find-timeout value: {v:?}"))?;
            }
            "--restore-now" | "--restore" => restore = true,
            "--status" => status = true,
            "--help" | "-h" | "/?" => help = true,
            other => return Err(format!("unknown argument: {other:?}")),
        }
    }

    if help {
        return Ok(Mode::Help);
    }
    if restore && status {
        return Err("--restore-now and --status are mutually exclusive".into());
    }
    if restore {
        return Ok(Mode::RestoreNow);
    }
    if status {
        return Ok(Mode::Status);
    }
    Ok(Mode::Watch {
        pid,
        name,
        find_timeout_secs,
    })
}

fn parse_pid(s: &str) -> Result<u32, String> {
    match s.trim().parse::<u32>() {
        Ok(0) => Err("PID must be non-zero".into()),
        Ok(p) => Ok(p),
        Err(_) => Err(format!("invalid PID: {s:?}")),
    }
}

/// Null-terminated UTF-16 for Win32 W APIs.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Decode a fixed, null-terminated UTF-16 buffer.
fn from_wide_buf(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// Case-insensitive exe name match (Windows file names are case-insensitive).
fn exe_matches(candidate: &str, target: &str) -> bool {
    candidate.eq_ignore_ascii_case(target)
        || candidate.to_lowercase() == target.to_lowercase()
}

// ---------------------------------------------------------------------------
// Win32 operations
// ---------------------------------------------------------------------------

/// All taskbar windows: primary Shell_TrayWnd + Shell_SecondaryTrayWnd (multi-monitor).
fn taskbar_windows() -> Vec<(&'static str, HWND)> {
    let mut out = Vec::new();
    let primary = wide("Shell_TrayWnd");
    let hwnd = unsafe { FindWindowW(primary.as_ptr(), std::ptr::null()) };
    if !hwnd.is_null() {
        out.push(("Shell_TrayWnd", hwnd));
    }
    let secondary = wide("Shell_SecondaryTrayWnd");
    let mut after: HWND = std::ptr::null_mut();
    loop {
        let h = unsafe {
            FindWindowExW(
                std::ptr::null_mut(),
                after,
                secondary.as_ptr(),
                std::ptr::null(),
            )
        };
        if h.is_null() {
            break;
        }
        out.push(("Shell_SecondaryTrayWnd", h));
        after = h;
    }
    out
}

/// Show every taskbar window. Returns number of windows found.
fn restore_taskbar() -> usize {
    let wins = taskbar_windows();
    for (_, h) in &wins {
        unsafe { ShowWindow(*h, SW_SHOW) };
    }
    wins.len()
}

fn restore_and_report() {
    let n = restore_taskbar();
    if n == 0 {
        eprintln!("[ferris-watchdog] WARNING: Shell_TrayWnd not found (is explorer.exe running?)");
    } else {
        println!("[ferris-watchdog] taskbar restored ({n} window(s))");
    }
}

fn find_process_by_name(name: &str) -> Option<u32> {
    let snap = OwnedHandle(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) });
    if snap.0 == INVALID_HANDLE_VALUE {
        return None;
    }
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let me = std::process::id();
    let mut ok = unsafe { Process32FirstW(snap.0, &mut entry) };
    while ok != 0 {
        if entry.th32ProcessID != me && exe_matches(&from_wide_buf(&entry.szExeFile), name) {
            return Some(entry.th32ProcessID);
        }
        ok = unsafe { Process32NextW(snap.0, &mut entry) };
    }
    None
}

fn snapshot_companions() -> CompanionSnapshot {
    let mut state = CompanionSnapshot::default();
    let snap = OwnedHandle(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) });
    if snap.0 == INVALID_HANDLE_VALUE {
        return state;
    }
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let me = std::process::id();
    let mut ok = unsafe { Process32FirstW(snap.0, &mut entry) };
    while ok != 0 {
        if entry.th32ProcessID != me {
            let exe = from_wide_buf(&entry.szExeFile);
            if exe_matches(&exe, EXPLORER_EXE_NAME) {
                state.explorer_running = true;
            } else if exe_matches(&exe, DESKTOP_EXE_NAME) {
                state.desktop_running = true;
            } else if exe_matches(&exe, SECBAR_EXE_NAME) {
                state.secbar_running = true;
            }
            if state.explorer_running && state.desktop_running && state.secbar_running {
                break;
            }
        }
        ok = unsafe { Process32NextW(snap.0, &mut entry) };
    }
    state
}

fn monitor_count() -> i32 {
    unsafe { GetSystemMetrics(SM_CMONITORS) }
}

fn spawn_detached(exe_path: &str) -> std::io::Result<u32> {
    let path = Path::new(exe_path);
    if !path.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("executable not found: {exe_path}"),
        ));
    }
    let mut cmd = Command::new(path);
    if let Some(parent) = path.parent() {
        cmd.current_dir(parent);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    let child = cmd.spawn()?;
    Ok(child.id())
}

struct CompanionWatcher {
    last_desktop_attempt: Option<Instant>,
    last_secbar_attempt: Option<Instant>,
}

impl CompanionWatcher {
    fn new() -> Self {
        Self {
            last_desktop_attempt: None,
            last_secbar_attempt: None,
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        let snap = snapshot_companions();

        if should_restart_desktop(
            &snap,
            self.last_desktop_attempt,
            now,
            COMPANION_RESTART_COOLDOWN,
        ) {
            self.last_desktop_attempt = Some(now);
            match spawn_detached(DESKTOP_EXE_PATH) {
                Ok(child_pid) => {
                    println!("[ferris-watchdog] restarted ferris-desktop.exe (PID {child_pid})");
                }
                Err(e) => {
                    eprintln!("[ferris-watchdog] failed to restart ferris-desktop.exe: {e}");
                }
            }
        }

        let monitors = monitor_count();
        if should_restart_secbar(
            &snap,
            monitors,
            self.last_secbar_attempt,
            now,
            COMPANION_RESTART_COOLDOWN,
        ) {
            self.last_secbar_attempt = Some(now);
            match spawn_detached(SECBAR_EXE_PATH) {
                Ok(child_pid) => {
                    println!(
                        "[ferris-watchdog] restarted ferris-secbar.exe (PID {child_pid}, monitors={monitors})"
                    );
                }
                Err(e) => {
                    eprintln!("[ferris-watchdog] failed to restart ferris-secbar.exe: {e}");
                }
            }
        }
    }
}

fn print_usage() {
    println!(
        "ferris-watchdog - restores the Windows taskbar when FerrisBar exits\n\n\
         USAGE:\n  \
           ferris-watchdog [--pid <PID>] [--name <EXE>] [--find-timeout <SECS>]\n  \
           ferris-watchdog --restore-now   show Shell_TrayWnd immediately and exit\n  \
           ferris-watchdog --status        print taskbar visibility\n\n\
         Without --pid, looks up {DEFAULT_TARGET} (retrying up to --find-timeout secs, default {DEFAULT_FIND_TIMEOUT_SECS})."
    );
}

fn run_status() -> ExitCode {
    let wins = taskbar_windows();
    if wins.is_empty() {
        println!("Shell_TrayWnd: NOT FOUND");
        return ExitCode::from(2);
    }
    for (class, h) in &wins {
        let vis = unsafe { IsWindowVisible(*h) } != 0;
        println!(
            "{class} hwnd=0x{:X}: {}",
            *h as usize,
            if vis { "VISIBLE" } else { "HIDDEN" }
        );
    }
    ExitCode::SUCCESS
}

fn run_watch(pid: Option<u32>, name: &str, find_timeout_secs: u32) -> ExitCode {
    let by_name = pid.is_none();
    let pid = match pid {
        Some(p) => p,
        None => {
            // FerrisBar may be launched in parallel with us; retry briefly (1 Hz, not a busy loop).
            let mut found = find_process_by_name(name);
            let mut waited = 0;
            while found.is_none() && waited < find_timeout_secs {
                unsafe { Sleep(1000) };
                waited += 1;
                found = find_process_by_name(name);
            }
            match found {
                Some(p) => p,
                None => {
                    eprintln!("[ferris-watchdog] {name} not found after {find_timeout_secs}s");
                    return ExitCode::from(2);
                }
            }
        }
    };

    let proc_handle = OwnedHandle(unsafe { OpenProcess(SYNCHRONIZE, 0, pid) });
    if proc_handle.0.is_null() {
        let err = unsafe { GetLastError() };
        eprintln!("[ferris-watchdog] OpenProcess(SYNCHRONIZE, {pid}) failed: error {err}");
        // Process may already be gone: restoring the taskbar is always the safe choice.
        restore_and_report();
        return ExitCode::from(2);
    }

    if by_name {
        println!("[ferris-watchdog] watching PID {pid} ({name})");
    } else {
        println!("[ferris-watchdog] watching PID {pid}");
    }
    let watch_companions = exe_matches(name, DEFAULT_TARGET);
    let mut companions = CompanionWatcher::new();
    let mut clipboard = ClipboardWatcher::new();
    let companion_interval = Duration::from_millis(COMPANION_CHECK_INTERVAL_MS as u64);
    let mut last_companion_check = Instant::now();
    let rc = loop {
        let rc = unsafe { WaitForSingleObject(proc_handle.0, CLIPBOARD_POLL_INTERVAL_MS) };
        if rc == WAIT_TIMEOUT {
            clipboard.tick();
            if watch_companions {
                let now = Instant::now();
                if now.saturating_duration_since(last_companion_check) >= companion_interval {
                    last_companion_check = now;
                    companions.tick();
                }
            }
            continue;
        }
        break rc;
    };
    drop(proc_handle);

    // Whatever happened, bring the taskbar back.
    restore_and_report();
    if rc == WAIT_OBJECT_0 {
        println!("[ferris-watchdog] PID {pid} exited");
        ExitCode::SUCCESS
    } else {
        let err = unsafe { GetLastError() };
        eprintln!("[ferris-watchdog] WaitForSingleObject returned {rc:#X} (error {err})");
        ExitCode::from(3)
    }
}

fn main() -> ExitCode {
    match parse_args(std::env::args().skip(1)) {
        Ok(Mode::Help) => {
            print_usage();
            ExitCode::SUCCESS
        }
        Ok(Mode::RestoreNow) => {
            let n = restore_taskbar();
            if n == 0 {
                eprintln!("Shell_TrayWnd not found (is explorer.exe running?)");
                ExitCode::from(2)
            } else {
                println!("taskbar restored ({n} window(s))");
                ExitCode::SUCCESS
            }
        }
        Ok(Mode::Status) => run_status(),
        Ok(Mode::Watch {
            pid,
            name,
            find_timeout_secs,
        }) => run_watch(pid, &name, find_timeout_secs),
        Err(e) => {
            eprintln!("error: {e}\n");
            print_usage();
            ExitCode::from(1)
        }
    }
}

// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    fn watch(pid: Option<u32>) -> Mode {
        Mode::Watch {
            pid,
            name: DEFAULT_TARGET.into(),
            find_timeout_secs: DEFAULT_FIND_TIMEOUT_SECS,
        }
    }

    #[test]
    fn no_args_is_watch_default() {
        assert_eq!(parse_args(Vec::<&str>::new()), Ok(watch(None)));
    }

    #[test]
    fn pid_forms() {
        assert_eq!(parse_args(["--pid", "1234"]), Ok(watch(Some(1234))));
        assert_eq!(parse_args(["--pid=42"]), Ok(watch(Some(42))));
        assert_eq!(parse_args(["-p", " 7 "]), Ok(watch(Some(7))));
    }

    #[test]
    fn pid_errors() {
        assert!(parse_args(["--pid"]).is_err());
        assert!(parse_args(["--pid", "abc"]).is_err());
        assert!(parse_args(["--pid", "0"]).is_err());
        assert!(parse_args(["--pid", "-5"]).is_err());
        assert!(parse_args(["--pid", "99999999999"]).is_err());
    }

    #[test]
    fn flags() {
        assert_eq!(parse_args(["--restore-now"]), Ok(Mode::RestoreNow));
        assert_eq!(parse_args(["--status"]), Ok(Mode::Status));
        assert_eq!(parse_args(["--help"]), Ok(Mode::Help));
        assert_eq!(parse_args(["--status", "-h"]), Ok(Mode::Help));
        assert!(parse_args(["--status", "--restore-now"]).is_err());
        assert!(parse_args(["--bogus"]).is_err());
    }

    #[test]
    fn name_and_timeout() {
        assert_eq!(
            parse_args(["--name", "Other.exe", "--find-timeout=3", "--pid", "9"]),
            Ok(Mode::Watch {
                pid: Some(9),
                name: "Other.exe".into(),
                find_timeout_secs: 3
            })
        );
        assert!(parse_args(["--name", ""]).is_err());
        assert!(parse_args(["--find-timeout", "x"]).is_err());
    }

    #[test]
    fn wide_roundtrip() {
        let w = wide("Shell_TrayWnd");
        assert_eq!(*w.last().unwrap(), 0);
        assert_eq!(from_wide_buf(&w), "Shell_TrayWnd");
        let mut buf = [0u16; MAX_PATH];
        for (i, c) in "FerrisBar.exe".encode_utf16().enumerate() {
            buf[i] = c;
        }
        assert_eq!(from_wide_buf(&buf), "FerrisBar.exe");
        assert_eq!(from_wide_buf(&[0x41, 0x42]), "AB"); // no terminator
    }

    #[test]
    fn exe_match_case_insensitive() {
        assert!(exe_matches("ferrisbar.EXE", "FerrisBar.exe"));
        assert!(!exe_matches("FerrisBar2.exe", "FerrisBar.exe"));
    }

    #[test]
    fn struct_layout_matches_win32() {
        // PROCESSENTRY32W is 568 bytes on x64, 556 on x86.
        let expected = if cfg!(target_pointer_width = "64") { 568 } else { 556 };
        assert_eq!(std::mem::size_of::<PROCESSENTRY32W>(), expected);
    }

    #[test]
    fn finds_own_test_process_excluded_and_missing_none() {
        assert_eq!(find_process_by_name("definitely-not-running-xyz.exe"), None);
    }

    #[test]
    fn desktop_restart_rules() {
        let now = Instant::now();
        let cd = Duration::from_secs(3);

        // explorer missing & desktop missing & no prior attempt => restart
        let missing_both = CompanionSnapshot {
            explorer_running: false,
            desktop_running: false,
            secbar_running: true,
        };
        assert!(should_restart_desktop(&missing_both, None, now, cd));

        // explorer running => never restart desktop
        let with_explorer = CompanionSnapshot {
            explorer_running: true,
            desktop_running: false,
            secbar_running: true,
        };
        assert!(!should_restart_desktop(&with_explorer, None, now, cd));

        // desktop already running => do not restart
        let with_desktop = CompanionSnapshot {
            explorer_running: false,
            desktop_running: true,
            secbar_running: true,
        };
        assert!(!should_restart_desktop(&with_desktop, None, now, cd));

        // cooldown respected
        assert!(!should_restart_desktop(
            &missing_both,
            Some(now),
            now + Duration::from_secs(2),
            cd
        ));
        assert!(should_restart_desktop(
            &missing_both,
            Some(now),
            now + Duration::from_secs(3),
            cd
        ));
    }

    #[test]
    fn secbar_restart_rules() {
        let now = Instant::now();
        let cd = Duration::from_secs(3);

        let missing_secbar = CompanionSnapshot {
            explorer_running: false,
            desktop_running: true,
            secbar_running: false,
        };
        // multi-monitor & missing => restart
        assert!(should_restart_secbar(&missing_secbar, 2, None, now, cd));
        // single monitor => never restart
        assert!(!should_restart_secbar(&missing_secbar, 1, None, now, cd));
        assert!(!should_restart_secbar(&missing_secbar, 0, None, now, cd));

        // already running => do not restart
        let with_secbar = CompanionSnapshot {
            explorer_running: false,
            desktop_running: true,
            secbar_running: true,
        };
        assert!(!should_restart_secbar(&with_secbar, 2, None, now, cd));

        // cooldown respected
        assert!(!should_restart_secbar(
            &missing_secbar,
            2,
            Some(now),
            now + Duration::from_secs(2),
            cd
        ));
        assert!(should_restart_secbar(
            &missing_secbar,
            2,
            Some(now),
            now + Duration::from_secs(3),
            cd
        ));
    }

    #[test]
    fn monitor_count_returns_positive_on_windows() {
        assert!(monitor_count() >= 1);
    }

    #[test]
    fn clipboard_tsv_roundtrip_and_escaping() {
        let input = vec![
            ClipRecord {
                pinned: true,
                timestamp_unix: 1_700_000_001,
                text: "line1\nline2\t\\path\r\nend".into(),
            },
            ClipRecord {
                pinned: false,
                timestamp_unix: 1_700_000_002,
                text: "hello world".into(),
            },
        ];
        let tsv = serialize_history_tsv(&input);
        assert_eq!(parse_history_tsv(&tsv), input);
    }

    #[test]
    fn clipboard_record_dedupes_bumps_and_evicts_unpinned_first() {
        let mut records = vec![
            ClipRecord {
                pinned: true,
                timestamp_unix: 10,
                text: "keep-me".into(),
            },
            ClipRecord {
                pinned: false,
                timestamp_unix: 9,
                text: "old".into(),
            },
        ];
        assert!(!record_clip_text(&mut records, "   \n  ", 20, 2));
        assert!(record_clip_text(&mut records, "new", 21, 2));
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].text, "new");
        assert_eq!(records[1].text, "keep-me");
        assert!(records[1].pinned);

        // Re-copying pinned text bumps it to top while preserving pinned flag.
        assert!(record_clip_text(&mut records, "keep-me", 22, 2));
        assert_eq!(records[0].text, "keep-me");
        assert!(records[0].pinned);
        assert_eq!(records[0].timestamp_unix, 22);
    }

    #[test]
    fn fnv1a_hash_is_stable_and_distinct() {
        assert_eq!(fnv1a_64(b"ferris"), fnv1a_64(b"ferris"));
        assert_ne!(fnv1a_64(b"ferris"), fnv1a_64(b"bar"));
    }
}
