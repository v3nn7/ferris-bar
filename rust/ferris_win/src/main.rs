//! ferris-win: fast native window control CLI for ferris-bar.
//!
//! Zero external crates: std + hand-written Win32 FFI (user32 / kernel32 / dwmapi).
//!
//! Usage:
//!   ferris-win list [--json]
//!   ferris-win active [--json]
//!   ferris-win focus <hwnd>
//!   ferris-win minimize <hwnd>
//!   ferris-win restore <hwnd>
//!   ferris-win close <hwnd>
//!   ferris-win hide-taskbar | show-taskbar | taskbar-status [--json]
//!
//! `<hwnd>` accepts decimal (`131234`) or hex (`0x200A2`).

#![cfg_attr(not(windows), allow(dead_code))]

use std::fmt::Write as _;
use std::process::ExitCode;

// ---------------------------------------------------------------------------
// Win32 FFI
// ---------------------------------------------------------------------------

#[allow(non_snake_case, clippy::upper_case_acronyms)]
mod ffi {
    use std::ffi::c_void;

    pub type HWND = isize;
    pub type HANDLE = isize;
    pub type BOOL = i32;
    pub type LPARAM = isize;
    pub type WPARAM = usize;
    pub type HRESULT = i32;
    pub type WNDENUMPROC = unsafe extern "system" fn(HWND, LPARAM) -> BOOL;

    pub const GW_OWNER: u32 = 4;
    pub const GWL_EXSTYLE: i32 = -20;
    pub const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
    pub const WS_EX_APPWINDOW: isize = 0x0004_0000;
    pub const SW_HIDE: i32 = 0;
    pub const SW_SHOW: i32 = 5;
    pub const SW_MINIMIZE: i32 = 6;
    pub const SW_RESTORE: i32 = 9;
    pub const WM_CLOSE: u32 = 0x0010;
    pub const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    pub const DWMWA_CLOAKED: u32 = 14;
    pub const ERROR_INSUFFICIENT_BUFFER: u32 = 122;

    #[link(name = "user32", kind = "raw-dylib")]
    extern "system" {
        pub fn EnumWindows(cb: WNDENUMPROC, lparam: LPARAM) -> BOOL;
        pub fn IsWindow(hwnd: HWND) -> BOOL;
        pub fn IsWindowVisible(hwnd: HWND) -> BOOL;
        pub fn IsIconic(hwnd: HWND) -> BOOL;
        pub fn GetWindow(hwnd: HWND, cmd: u32) -> HWND;
        pub fn GetWindowLongPtrW(hwnd: HWND, index: i32) -> isize;
        pub fn GetWindowTextLengthW(hwnd: HWND) -> i32;
        pub fn GetWindowTextW(hwnd: HWND, buf: *mut u16, max: i32) -> i32;
        pub fn GetWindowThreadProcessId(hwnd: HWND, pid: *mut u32) -> u32;
        pub fn GetForegroundWindow() -> HWND;
        pub fn SetForegroundWindow(hwnd: HWND) -> BOOL;
        pub fn BringWindowToTop(hwnd: HWND) -> BOOL;
        pub fn ShowWindow(hwnd: HWND, cmd: i32) -> BOOL;
        pub fn PostMessageW(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> BOOL;
        pub fn FindWindowW(class: *const u16, title: *const u16) -> HWND;
        pub fn FindWindowExW(parent: HWND, after: HWND, class: *const u16, title: *const u16)
            -> HWND;
        pub fn AttachThreadInput(attach: u32, to: u32, f_attach: BOOL) -> BOOL;
    }

    #[link(name = "kernel32", kind = "raw-dylib")]
    extern "system" {
        pub fn OpenProcess(access: u32, inherit: BOOL, pid: u32) -> HANDLE;
        pub fn CloseHandle(h: HANDLE) -> BOOL;
        pub fn QueryFullProcessImageNameW(h: HANDLE, flags: u32, buf: *mut u16, size: *mut u32)
            -> BOOL;
        pub fn GetCurrentThreadId() -> u32;
        pub fn GetLastError() -> u32;
    }

    #[link(name = "dwmapi", kind = "raw-dylib")]
    extern "system" {
        pub fn DwmGetWindowAttribute(hwnd: HWND, attr: u32, out: *mut c_void, size: u32)
            -> HRESULT;
    }
}

use ffi::*;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// RAII guard: closes a kernel HANDLE on drop.
struct HandleGuard(HANDLE);

impl HandleGuard {
    /// Returns `None` for NULL / INVALID_HANDLE_VALUE.
    fn new(h: HANDLE) -> Option<Self> {
        if h == 0 || h == -1 {
            None
        } else {
            Some(HandleGuard(h))
        }
    }
}

impl Drop for HandleGuard {
    fn drop(&mut self) {
        // SAFETY: we own a valid handle obtained from OpenProcess.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// Null-terminated UTF-16 string.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Basename of a Windows path (handles both separators).
fn basename(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Minimal JSON string escaper (RFC 8259).
fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Parse an HWND given as decimal or `0x`-prefixed hex.
fn parse_hwnd(s: &str) -> Result<HWND, String> {
    let t = s.trim();
    let v = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        usize::from_str_radix(h, 16)
    } else {
        t.parse::<usize>()
    };
    match v {
        Ok(0) => Err("hwnd must be non-zero".into()),
        Ok(v) if v > isize::MAX as usize => Err(format!("invalid hwnd: {s:?}")),
        Ok(v) => Ok(v as HWND),
        Err(_) => Err(format!("invalid hwnd: {s:?}")),
    }
}

// ---------------------------------------------------------------------------
// Window info
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
struct WinInfo {
    hwnd: HWND,
    pid: u32,
    exe: String,
    title: String,
}

impl WinInfo {
    fn to_json(&self) -> String {
        format!(
            "{{\"hwnd\":{},\"pid\":{},\"exe\":{},\"title\":{}}}",
            self.hwnd,
            self.pid,
            json_escape(&self.exe),
            json_escape(&self.title)
        )
    }

    fn to_line(&self) -> String {
        format!("{}\t{}\t{}\t{}", self.hwnd, self.pid, self.exe, self.title)
    }
}

fn window_title(hwnd: HWND) -> String {
    // SAFETY: plain Win32 calls with a correctly sized buffer.
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

fn window_pid(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    // SAFETY: pid is a valid out pointer.
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    pid
}

/// Full image path of a process, using least-privilege access.
fn process_image_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    // SAFETY: handle wrapped in an RAII guard immediately; buffer grows on ERROR_INSUFFICIENT_BUFFER.
    unsafe {
        let guard = HandleGuard::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid))?;
        let mut cap = 1024usize;
        const MAX_CAP: usize = 32768 + 1;
        loop {
            let mut buf = vec![0u16; cap];
            let mut size = buf.len() as u32;
            if QueryFullProcessImageNameW(guard.0, 0, buf.as_mut_ptr(), &mut size) != 0 {
                return Some(String::from_utf16_lossy(&buf[..size as usize]));
            }
            if GetLastError() != ERROR_INSUFFICIENT_BUFFER || cap >= MAX_CAP {
                return None;
            }
            cap = (cap * 2).min(MAX_CAP);
        }
    }
}

fn process_exe_name(pid: u32) -> String {
    process_image_path(pid)
        .map(|p| basename(&p).to_string())
        .unwrap_or_default()
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    // SAFETY: out buffer is a u32 of the declared size.
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
    };
    hr >= 0 && cloaked != 0
}

/// Heuristic matching what the taskbar shows.
fn is_taskbar_window(hwnd: HWND) -> bool {
    // SAFETY: read-only Win32 queries on an hwnd from EnumWindows.
    unsafe {
        if IsWindowVisible(hwnd) == 0 {
            return false;
        }
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let owner = GetWindow(hwnd, GW_OWNER);
        if ex & WS_EX_APPWINDOW == 0 && (owner != 0 || ex & WS_EX_TOOLWINDOW != 0) {
            return false;
        }
        if GetWindowTextLengthW(hwnd) <= 0 {
            return false;
        }
    }
    !is_cloaked(hwnd)
}

fn info(hwnd: HWND) -> WinInfo {
    let pid = window_pid(hwnd);
    WinInfo {
        hwnd,
        pid,
        exe: process_exe_name(pid),
        title: window_title(hwnd),
    }
}

unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam is &mut Vec<HWND> passed by list_windows for the duration of EnumWindows.
    let v = &mut *(lparam as *mut Vec<HWND>);
    if is_taskbar_window(hwnd) {
        v.push(hwnd);
    }
    1
}

fn list_windows() -> Vec<WinInfo> {
    let mut hwnds: Vec<HWND> = Vec::with_capacity(64);
    // SAFETY: callback only uses lparam during this synchronous call.
    unsafe {
        EnumWindows(enum_cb, &mut hwnds as *mut Vec<HWND> as LPARAM);
    }
    // Cache exe names per pid: many windows can share a process.
    let mut cache: Vec<(u32, String)> = Vec::new();
    hwnds
        .into_iter()
        .map(|h| {
            let pid = window_pid(h);
            let exe = match cache.iter().find(|(p, _)| *p == pid) {
                Some((_, e)) => e.clone(),
                None => {
                    let e = process_exe_name(pid);
                    cache.push((pid, e.clone()));
                    e
                }
            };
            WinInfo { hwnd: h, pid, exe, title: window_title(h) }
        })
        .collect()
}

fn require_window(hwnd: HWND) -> Result<(), String> {
    // SAFETY: IsWindow accepts any value.
    if unsafe { IsWindow(hwnd) } == 0 {
        Err(format!("not a window: {hwnd}"))
    } else {
        Ok(())
    }
}

fn focus(hwnd: HWND) -> Result<(), String> {
    require_window(hwnd)?;
    // SAFETY: Win32 calls on a validated hwnd; thread input is always detached again.
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        if SetForegroundWindow(hwnd) != 0 {
            return Ok(());
        }
        // Foreground lock workaround: attach to the foreground thread's input queue.
        let fg = GetForegroundWindow();
        let fg_tid = if fg != 0 { GetWindowThreadProcessId(fg, std::ptr::null_mut()) } else { 0 };
        let me = GetCurrentThreadId();
        let attached = fg_tid != 0 && fg_tid != me && AttachThreadInput(me, fg_tid, 1) != 0;
        BringWindowToTop(hwnd);
        let ok = SetForegroundWindow(hwnd);
        if attached {
            AttachThreadInput(me, fg_tid, 0);
        }
        if ok != 0 || GetForegroundWindow() == hwnd {
            Ok(())
        } else {
            Err(format!("SetForegroundWindow refused for {hwnd}"))
        }
    }
}

fn show(hwnd: HWND, cmd: i32) -> Result<(), String> {
    require_window(hwnd)?;
    // SAFETY: validated hwnd. ShowWindow's return is previous visibility, not success.
    unsafe {
        ShowWindow(hwnd, cmd);
    }
    Ok(())
}

fn close(hwnd: HWND) -> Result<(), String> {
    require_window(hwnd)?;
    // SAFETY: validated hwnd; WM_CLOSE asks the app politely.
    if unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) } == 0 {
        Err(format!("PostMessage(WM_CLOSE) failed for {hwnd}"))
    } else {
        Ok(())
    }
}

/// Primary + all secondary-monitor taskbars.
fn taskbars() -> Vec<HWND> {
    let mut out = Vec::new();
    let primary = wide("Shell_TrayWnd");
    let secondary = wide("Shell_SecondaryTrayWnd");
    // SAFETY: null-terminated class names, null titles.
    unsafe {
        let p = FindWindowW(primary.as_ptr(), std::ptr::null());
        if p != 0 {
            out.push(p);
        }
        let mut after = 0;
        loop {
            let h = FindWindowExW(0, after, secondary.as_ptr(), std::ptr::null());
            if h == 0 {
                break;
            }
            out.push(h);
            after = h;
        }
    }
    out
}

fn set_taskbar(visible: bool) -> Result<usize, String> {
    let bars = taskbars();
    if bars.is_empty() {
        return Err("taskbar window (Shell_TrayWnd) not found".into());
    }
    for &h in &bars {
        // SAFETY: hwnds from FindWindow.
        unsafe {
            ShowWindow(h, if visible { SW_SHOW } else { SW_HIDE });
        }
    }
    Ok(bars.len())
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

#[derive(Debug, PartialEq)]
enum Cmd {
    List { json: bool },
    Active { json: bool },
    Focus(HWND),
    Minimize(HWND),
    Restore(HWND),
    Close(HWND),
    HideTaskbar,
    ShowTaskbar,
    TaskbarStatus { json: bool },
    Help,
}

const USAGE: &str = "ferris-win - native window control\n\
\n\
USAGE:\n  ferris-win list [--json]\n  ferris-win active [--json]\n  ferris-win focus <hwnd>\n  \
ferris-win minimize <hwnd>\n  ferris-win restore <hwnd>\n  ferris-win close <hwnd>\n  \
ferris-win hide-taskbar\n  ferris-win show-taskbar\n  ferris-win taskbar-status [--json]\n\
\n<hwnd> may be decimal or 0x-prefixed hex. Plain list output is tab-separated: hwnd pid exe title.";

fn parse_args<S: AsRef<str>>(args: &[S]) -> Result<Cmd, String> {
    let args: Vec<&str> = args.iter().map(|s| s.as_ref()).collect();
    let json = args.iter().any(|a| *a == "--json" || *a == "-j");
    let pos: Vec<&str> = args.iter().copied().filter(|a| *a != "--json" && *a != "-j").collect();
    let hwnd_arg = |name: &str| -> Result<HWND, String> {
        match pos.get(1) {
            Some(s) => parse_hwnd(s),
            None => Err(format!("{name}: missing <hwnd>")),
        }
    };
    let cmd = match pos.first().copied() {
        None | Some("help" | "-h" | "--help") => Cmd::Help,
        Some("list" | "ls") => Cmd::List { json },
        Some("active") => Cmd::Active { json },
        Some("focus") => Cmd::Focus(hwnd_arg("focus")?),
        Some("minimize" | "min") => Cmd::Minimize(hwnd_arg("minimize")?),
        Some("restore") => Cmd::Restore(hwnd_arg("restore")?),
        Some("close") => Cmd::Close(hwnd_arg("close")?),
        Some("hide-taskbar") => Cmd::HideTaskbar,
        Some("show-taskbar") => Cmd::ShowTaskbar,
        Some("taskbar-status") => Cmd::TaskbarStatus { json },
        Some(other) => return Err(format!("unknown command: {other}")),
    };
    Ok(cmd)
}

fn run(cmd: Cmd) -> Result<(), String> {
    match cmd {
        Cmd::Help => println!("{USAGE}"),
        Cmd::List { json } => {
            let wins = list_windows();
            let mut out = String::with_capacity(wins.len() * 96);
            if json {
                out.push('[');
                for (i, w) in wins.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&w.to_json());
                }
                out.push(']');
            } else {
                for (i, w) in wins.iter().enumerate() {
                    if i > 0 {
                        out.push('\n');
                    }
                    out.push_str(&w.to_line());
                }
            }
            println!("{out}");
        }
        Cmd::Active { json } => {
            // SAFETY: no arguments.
            let h = unsafe { GetForegroundWindow() };
            if h == 0 {
                if json {
                    println!("null");
                    return Ok(());
                }
                return Err("no foreground window".into());
            }
            let w = info(h);
            println!("{}", if json { w.to_json() } else { w.to_line() });
        }
        Cmd::Focus(h) => focus(h)?,
        Cmd::Minimize(h) => show(h, SW_MINIMIZE)?,
        Cmd::Restore(h) => show(h, SW_RESTORE)?,
        Cmd::Close(h) => close(h)?,
        Cmd::HideTaskbar => {
            set_taskbar(false)?;
        }
        Cmd::ShowTaskbar => {
            set_taskbar(true)?;
        }
        Cmd::TaskbarStatus { json } => {
            let bars = taskbars();
            let h = *bars.first().ok_or("taskbar window (Shell_TrayWnd) not found")?;
            // SAFETY: hwnd from FindWindow.
            let v = unsafe { IsWindowVisible(h) } != 0;
            let s = if v { "visible" } else { "hidden" };
            if json {
                println!("{{\"visible\":{v},\"count\":{}}}", bars.len());
            } else {
                println!("{s}");
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = match parse_args(&args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(cmd) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hwnd_decimal_and_hex() {
        assert_eq!(parse_hwnd("131234"), Ok(131234));
        assert_eq!(parse_hwnd("0x200A2"), Ok(0x200A2));
        assert_eq!(parse_hwnd("0X1f"), Ok(0x1f));
        assert_eq!(parse_hwnd(" 42 "), Ok(42));
    }

    #[test]
    fn hwnd_rejects_bad_input() {
        assert!(parse_hwnd("0").is_err());
        assert!(parse_hwnd("0x").is_err());
        assert!(parse_hwnd("-1").is_err());
        assert!(parse_hwnd("-3").is_err());
        assert!(parse_hwnd("0x-1").is_err());
        assert!(parse_hwnd("0xFFFFFFFFFFFFFFFF").is_err());
        assert!(parse_hwnd("abc").is_err());
        assert!(parse_hwnd("").is_err());
    }

    #[test]
    fn json_escaping() {
        assert_eq!(json_escape("a\"b\\c"), r#""a\"b\\c""#);
        assert_eq!(json_escape("x\ny\tz"), r#""x\ny\tz""#);
        assert_eq!(json_escape("\u{1}"), r#""\u0001""#);
        assert_eq!(json_escape("zażółć — 🦀"), "\"zażółć — 🦀\"");
    }

    #[test]
    fn wininfo_json_and_line() {
        let w = WinInfo { hwnd: 10, pid: 20, exe: "a.exe".into(), title: "T \"q\"".into() };
        assert_eq!(w.to_json(), r#"{"hwnd":10,"pid":20,"exe":"a.exe","title":"T \"q\""}"#);
        assert_eq!(w.to_line(), "10\t20\ta.exe\tT \"q\"");
    }

    #[test]
    fn basename_works() {
        assert_eq!(basename(r"C:\Windows\explorer.exe"), "explorer.exe");
        assert_eq!(basename("C:/x/y.exe"), "y.exe");
        assert_eq!(basename("plain.exe"), "plain.exe");
    }

    #[test]
    fn wide_is_nul_terminated() {
        assert_eq!(wide("ab"), vec![b'a' as u16, b'b' as u16, 0]);
    }

    #[test]
    fn args_parse() {
        assert_eq!(parse_args::<&str>(&[]), Ok(Cmd::Help));
        assert_eq!(parse_args(&["list"]), Ok(Cmd::List { json: false }));
        assert_eq!(parse_args(&["list", "--json"]), Ok(Cmd::List { json: true }));
        assert_eq!(parse_args(&["--json", "active"]), Ok(Cmd::Active { json: true }));
        assert_eq!(parse_args(&["focus", "0x10"]), Ok(Cmd::Focus(16)));
        assert_eq!(parse_args(&["minimize", "5"]), Ok(Cmd::Minimize(5)));
        assert_eq!(parse_args(&["restore", "5"]), Ok(Cmd::Restore(5)));
        assert_eq!(parse_args(&["close", "7"]), Ok(Cmd::Close(7)));
        assert_eq!(parse_args(&["hide-taskbar"]), Ok(Cmd::HideTaskbar));
        assert_eq!(parse_args(&["show-taskbar"]), Ok(Cmd::ShowTaskbar));
        assert_eq!(parse_args(&["taskbar-status", "-j"]), Ok(Cmd::TaskbarStatus { json: true }));
        assert!(parse_args(&["focus"]).is_err());
        assert!(parse_args(&["bogus"]).is_err());
    }

    #[test]
    fn handle_guard_rejects_invalid() {
        assert!(HandleGuard::new(0).is_none());
        assert!(HandleGuard::new(-1).is_none());
    }

    #[test]
    fn own_process_image_path() {
        let p = process_image_path(std::process::id()).expect("own image path");
        assert!(p.to_ascii_lowercase().ends_with(".exe"), "{p}");
        assert_eq!(process_image_path(0), None);
    }

    #[test]
    fn list_does_not_panic_and_entries_are_sane() {
        for w in list_windows() {
            assert_ne!(w.hwnd, 0);
            assert!(!w.title.is_empty());
        }
    }

    #[test]
    fn invalid_hwnd_actions_fail() {
        // Very unlikely to be a live window handle.
        let bogus: HWND = 0x7FFF_FFF0;
        assert!(focus(bogus).is_err());
        assert!(show(bogus, SW_MINIMIZE).is_err());
        assert!(close(bogus).is_err());
    }
}
