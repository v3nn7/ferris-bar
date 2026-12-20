//! ferris-sys — native Rust system info CLI (std + kernel32 only).
//!
//! Usage: ferris-sys [--json] [--no-color] [--top N]

use std::fmt::Write as _;
use std::thread::sleep;
use std::time::Duration;

// ───────────────────────────── Win32 FFI ─────────────────────────────
#[allow(non_snake_case, clippy::upper_case_acronyms)]
mod ffi {
    pub type HANDLE = isize;
    pub type BOOL = i32;
    pub const INVALID_HANDLE_VALUE: HANDLE = -1;
    pub const TH32CS_SNAPPROCESS: u32 = 0x2;
    pub const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    pub const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    pub const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x4;
    pub const SEM_FAILCRITICALERRORS: u32 = 0x1;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct FILETIME {
        pub lo: u32,
        pub hi: u32,
    }
    impl FILETIME {
        pub fn as_u64(&self) -> u64 {
            ((self.hi as u64) << 32) | self.lo as u64
        }
    }

    #[repr(C)]
    pub struct MEMORYSTATUSEX {
        pub dwLength: u32,
        pub dwMemoryLoad: u32,
        pub ullTotalPhys: u64,
        pub ullAvailPhys: u64,
        pub ullTotalPageFile: u64,
        pub ullAvailPageFile: u64,
        pub ullTotalVirtual: u64,
        pub ullAvailVirtual: u64,
        pub ullAvailExtendedVirtual: u64,
    }

    #[repr(C)]
    pub struct PROCESSENTRY32W {
        pub dwSize: u32,
        pub cntUsage: u32,
        pub th32ProcessID: u32,
        pub th32DefaultHeapID: usize,
        pub th32ModuleID: u32,
        pub cntThreads: u32,
        pub th32ParentProcessID: u32,
        pub pcPriClassBase: i32,
        pub dwFlags: u32,
        pub szExeFile: [u16; 260],
    }

    #[repr(C)]
    #[derive(Default)]
    pub struct PROCESS_MEMORY_COUNTERS {
        pub cb: u32,
        pub PageFaultCount: u32,
        pub PeakWorkingSetSize: usize,
        pub WorkingSetSize: usize,
        pub QuotaPeakPagedPoolUsage: usize,
        pub QuotaPagedPoolUsage: usize,
        pub QuotaPeakNonPagedPoolUsage: usize,
        pub QuotaNonPagedPoolUsage: usize,
        pub PagefileUsage: usize,
        pub PeakPagefileUsage: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetSystemTimes(idle: *mut FILETIME, kernel: *mut FILETIME, user: *mut FILETIME) -> BOOL;
        pub fn GlobalMemoryStatusEx(buf: *mut MEMORYSTATUSEX) -> BOOL;
        pub fn GetTickCount64() -> u64;
        pub fn GetLogicalDrives() -> u32;
        pub fn GetDriveTypeW(root: *const u16) -> u32;
        pub fn GetDiskFreeSpaceExW(root: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> BOOL;
        pub fn SetErrorMode(mode: u32) -> u32;
        pub fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> HANDLE;
        pub fn Process32FirstW(snap: HANDLE, pe: *mut PROCESSENTRY32W) -> BOOL;
        pub fn Process32NextW(snap: HANDLE, pe: *mut PROCESSENTRY32W) -> BOOL;
        pub fn OpenProcess(access: u32, inherit: BOOL, pid: u32) -> HANDLE;
        pub fn K32GetProcessMemoryInfo(h: HANDLE, pmc: *mut PROCESS_MEMORY_COUNTERS, cb: u32) -> BOOL;
        pub fn CloseHandle(h: HANDLE) -> BOOL;
        pub fn GetStdHandle(n: u32) -> HANDLE;
        pub fn GetConsoleMode(h: HANDLE, mode: *mut u32) -> BOOL;
        pub fn SetConsoleMode(h: HANDLE, mode: u32) -> BOOL;
    }
}

// ───────────────────────────── Data model ─────────────────────────────
#[derive(Debug, Clone, PartialEq)]
struct Drive {
    letter: char,
    kind: &'static str,
    total: u64,
    free: u64,
}
impl Drive {
    fn used(&self) -> u64 {
        self.total.saturating_sub(self.free)
    }
    fn pct(&self) -> f64 {
        pct(self.used(), self.total)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Proc {
    pid: u32,
    name: String,
    mem: u64,
}

#[derive(Debug)]
struct Snapshot {
    cpu: f64,
    mem_total: u64,
    mem_used: u64,
    uptime_secs: u64,
    drives: Vec<Drive>,
    procs: Vec<Proc>,
    proc_count: usize,
}

// ───────────────────────────── Collectors ─────────────────────────────
fn system_times() -> Option<(u64, u64, u64)> {
    let (mut i, mut k, mut u) = (ffi::FILETIME::default(), ffi::FILETIME::default(), ffi::FILETIME::default());
    let ok = unsafe { ffi::GetSystemTimes(&mut i, &mut k, &mut u) };
    (ok != 0).then(|| (i.as_u64(), k.as_u64(), u.as_u64()))
}

/// CPU% from two (idle, kernel, user) samples. Kernel time includes idle time.
fn cpu_from_samples(a: (u64, u64, u64), b: (u64, u64, u64)) -> f64 {
    let idle = b.0.wrapping_sub(a.0);
    let total = b.1.wrapping_sub(a.1) + b.2.wrapping_sub(a.2);
    if total == 0 {
        return 0.0;
    }
    (100.0 * (total.saturating_sub(idle)) as f64 / total as f64).clamp(0.0, 100.0)
}

fn cpu_percent(interval_ms: u64) -> f64 {
    let Some(a) = system_times() else { return 0.0 };
    sleep(Duration::from_millis(interval_ms));
    let Some(b) = system_times() else { return 0.0 };
    cpu_from_samples(a, b)
}

fn memory() -> (u64, u64) {
    let mut m: ffi::MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<ffi::MEMORYSTATUSEX>() as u32;
    if unsafe { ffi::GlobalMemoryStatusEx(&mut m) } == 0 {
        return (0, 0);
    }
    (m.ullTotalPhys, m.ullTotalPhys.saturating_sub(m.ullAvailPhys))
}

fn drive_kind(t: u32) -> &'static str {
    match t {
        2 => "removable",
        3 => "fixed",
        4 => "network",
        5 => "cdrom",
        6 => "ramdisk",
        _ => "unknown",
    }
}

fn drives() -> Vec<Drive> {
    let mask = unsafe { ffi::GetLogicalDrives() };
    unsafe { ffi::SetErrorMode(ffi::SEM_FAILCRITICALERRORS) };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| {
            let letter = (b'A' + i) as char;
            let root: Vec<u16> = format!("{letter}:\\").encode_utf16().chain(Some(0)).collect();
            let kind = drive_kind(unsafe { ffi::GetDriveTypeW(root.as_ptr()) });
            let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
            let ok = unsafe { ffi::GetDiskFreeSpaceExW(root.as_ptr(), &mut avail, &mut total, &mut free) };
            (ok != 0 && total > 0).then_some(Drive { letter, kind, total, free })
        })
        .collect()
}

fn wide_to_string(w: &[u16]) -> String {
    let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..end])
}

fn processes() -> Vec<Proc> {
    let snap = unsafe { ffi::CreateToolhelp32Snapshot(ffi::TH32CS_SNAPPROCESS, 0) };
    if snap == ffi::INVALID_HANDLE_VALUE {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut pe: ffi::PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    pe.dwSize = std::mem::size_of::<ffi::PROCESSENTRY32W>() as u32;
    let mut more = unsafe { ffi::Process32FirstW(snap, &mut pe) } != 0;
    while more {
        let pid = pe.th32ProcessID;
        let mut mem = 0u64;
        if pid != 0 {
            let h = unsafe { ffi::OpenProcess(ffi::PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
            if h != 0 {
                let mut pmc = ffi::PROCESS_MEMORY_COUNTERS {
                    cb: std::mem::size_of::<ffi::PROCESS_MEMORY_COUNTERS>() as u32,
                    ..Default::default()
                };
                if unsafe { ffi::K32GetProcessMemoryInfo(h, &mut pmc, pmc.cb) } != 0 {
                    mem = pmc.WorkingSetSize as u64;
                }
                unsafe { ffi::CloseHandle(h) };
            }
        }
        out.push(Proc { pid, name: wide_to_string(&pe.szExeFile), mem });
        more = unsafe { ffi::Process32NextW(snap, &mut pe) } != 0;
    }
    unsafe { ffi::CloseHandle(snap) };
    out
}

fn top_by_mem(mut procs: Vec<Proc>, n: usize) -> Vec<Proc> {
    procs.sort_by(|a, b| b.mem.cmp(&a.mem).then(a.pid.cmp(&b.pid)));
    procs.truncate(n);
    procs
}

fn collect(top: usize) -> Snapshot {
    let cpu = cpu_percent(150);
    let (mem_total, mem_used) = memory();
    let all = processes();
    let proc_count = all.len();
    Snapshot {
        cpu,
        mem_total,
        mem_used,
        uptime_secs: unsafe { ffi::GetTickCount64() } / 1000,
        drives: drives(),
        procs: top_by_mem(all, top),
        proc_count,
    }
}

// ───────────────────────────── Formatting ─────────────────────────────
const GB: f64 = 1024.0 * 1024.0 * 1024.0;

fn pct(used: u64, total: u64) -> f64 {
    if total == 0 { 0.0 } else { 100.0 * used as f64 / total as f64 }
}

fn gb(b: u64) -> f64 {
    b as f64 / GB
}

fn fmt_bytes(b: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{b} B") } else { format!("{v:.1} {}", U[i]) }
}

fn fmt_uptime(s: u64) -> String {
    let (d, h, m, sec) = (s / 86400, s % 86400 / 3600, s % 3600 / 60, s % 60);
    if d > 0 {
        format!("{d}d {h}h {m}m")
    } else if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m}m {sec}s")
    }
}

/// Unicode bar of `width` cells (with 1/8 sub-cell precision).
fn bar(p: f64, width: usize) -> String {
    const PARTS: [char; 8] = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉'];
    let eighths = ((p.clamp(0.0, 100.0) / 100.0) * (width * 8) as f64).round() as usize;
    let full = eighths / 8;
    let rem = eighths % 8;
    let mut s = "█".repeat(full);
    if full < width {
        s.push(PARTS[rem]);
        s.push_str(&"·".repeat(width - full - 1));
    }
    s
}

fn json_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => { let _ = write!(o, "\\u{:04x}", c as u32); }
            c => o.push(c),
        }
    }
    o
}

fn to_json(s: &Snapshot) -> String {
    let mut o = String::new();
    let _ = write!(
        o,
        "{{\"cpu_percent\":{:.1},\"memory\":{{\"total_bytes\":{},\"used_bytes\":{},\"total_gb\":{:.2},\"used_gb\":{:.2},\"percent\":{:.1}}},\"uptime_secs\":{},\"uptime\":\"{}\",\"process_count\":{},\"drives\":[",
        s.cpu, s.mem_total, s.mem_used, gb(s.mem_total), gb(s.mem_used), pct(s.mem_used, s.mem_total),
        s.uptime_secs, fmt_uptime(s.uptime_secs), s.proc_count
    );
    for (i, d) in s.drives.iter().enumerate() {
        let _ = write!(
            o,
            "{}{{\"letter\":\"{}:\",\"type\":\"{}\",\"total_bytes\":{},\"free_bytes\":{},\"used_bytes\":{},\"percent\":{:.1}}}",
            if i > 0 { "," } else { "" }, d.letter, d.kind, d.total, d.free, d.used(), d.pct()
        );
    }
    o.push_str("],\"top_processes\":[");
    for (i, p) in s.procs.iter().enumerate() {
        let _ = write!(
            o,
            "{}{{\"pid\":{},\"name\":\"{}\",\"mem_bytes\":{}}}",
            if i > 0 { "," } else { "" }, p.pid, json_escape(&p.name), p.mem
        );
    }
    o.push_str("]}");
    o
}

struct Pal {
    or: &'static str,  // rust orange
    dim: &'static str,
    bold: &'static str,
    warn: &'static str,
    crit: &'static str,
    r: &'static str,
}
const COLOR: Pal = Pal {
    or: "\x1b[38;2;247;76;0m",
    dim: "\x1b[38;2;120;110;105m",
    bold: "\x1b[1m",
    warn: "\x1b[38;2;255;184;0m",
    crit: "\x1b[38;2;255;60;60m",
    r: "\x1b[0m",
};
const PLAIN: Pal = Pal { or: "", dim: "", bold: "", warn: "", crit: "", r: "" };

fn level<'a>(p: f64, c: &'a Pal) -> &'a str {
    if p >= 90.0 { c.crit } else if p >= 75.0 { c.warn } else { c.or }
}

fn render(s: &Snapshot, c: &Pal) -> String {
    let mut o = String::new();
    let line = "─".repeat(56);
    let _ = writeln!(o, "{}{}  🦀 ferris-sys{}  {}system dashboard{}", c.or, c.bold, c.r, c.dim, c.r);
    let _ = writeln!(o, "{}{line}{}", c.dim, c.r);

    let row = |o: &mut String, label: &str, p: f64, detail: String| {
        let _ = writeln!(
            o,
            "  {}{}{:<6}{} {}{}{} {:>5.1}%  {}{}{}",
            c.bold, c.or, label, c.r, level(p, c), bar(p, 24), c.r, p, c.dim, detail, c.r
        );
    };
    row(&mut o, "CPU", s.cpu, String::new());
    let mp = pct(s.mem_used, s.mem_total);
    row(&mut o, "RAM", mp, format!("{:.1} / {:.1} GB", gb(s.mem_used), gb(s.mem_total)));
    let _ = writeln!(
        o,
        "  {}{}{:<6}{} {}  {}· {} processes{}",
        c.bold, c.or, "UP", c.r, fmt_uptime(s.uptime_secs), c.dim, s.proc_count, c.r
    );

    let _ = writeln!(o, "\n{}{}  DRIVES{}", c.or, c.bold, c.r);
    for d in &s.drives {
        row(
            &mut o,
            &format!("{}:", d.letter),
            d.pct(),
            format!("{:.0} / {:.0} GB free  {}", gb(d.free), gb(d.total), d.kind),
        );
    }

    let _ = writeln!(o, "\n{}{}  TOP PROCESSES BY RAM{}", c.or, c.bold, c.r);
    let maxm = s.procs.first().map(|p| p.mem).unwrap_or(1).max(1);
    for p in &s.procs {
        let name: String = if p.name.chars().count() > 22 {
            p.name.chars().take(21).chain(Some('…')).collect()
        } else {
            p.name.clone()
        };
        let _ = writeln!(
            o,
            "  {}{:>6}{} {:<22} {}{}{} {:>9}",
            c.dim, p.pid, c.r, name, c.or, bar(pct(p.mem, maxm), 12), c.r, fmt_bytes(p.mem)
        );
    }
    let _ = write!(o, "{}{line}{}", c.dim, c.r);
    o
}

fn enable_vt() -> bool {
    unsafe {
        let h = ffi::GetStdHandle(ffi::STD_OUTPUT_HANDLE);
        let mut mode = 0u32;
        if ffi::GetConsoleMode(h, &mut mode) == 0 {
            return false; // redirected / not a console
        }
        ffi::SetConsoleMode(h, mode | ffi::ENABLE_VIRTUAL_TERMINAL_PROCESSING) != 0
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("ferris-sys — native system info\n\nUSAGE: ferris-sys [--json] [--no-color] [--top N]");
        return;
    }
    let json = args.iter().any(|a| a == "--json" || a == "-j");
    let top = args
        .iter()
        .position(|a| a == "--top")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(8);
    let snap = collect(top);
    if json {
        println!("{}", to_json(&snap));
    } else {
        let color = !args.iter().any(|a| a == "--no-color")
            && std::env::var_os("NO_COLOR").is_none()
            && enable_vt();
        println!("{}", render(&snap, if color { &COLOR } else { &PLAIN }));
    }
}

// ───────────────────────────── Tests ─────────────────────────────
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_math() {
        // 1000 total ticks, 250 idle → 75%
        assert!((cpu_from_samples((0, 0, 0), (250, 600, 400)) - 75.0).abs() < 1e-9);
        assert_eq!(cpu_from_samples((5, 5, 5), (5, 5, 5)), 0.0);
        assert_eq!(cpu_from_samples((0, 0, 0), (100, 100, 0)), 0.0);
    }

    #[test]
    fn bar_widths() {
        for p in [0.0, 12.5, 50.0, 99.9, 100.0, 150.0, -5.0] {
            assert_eq!(bar(p, 10).chars().count(), 10, "p={p}");
        }
        assert_eq!(bar(100.0, 4), "████");
        assert_eq!(bar(0.0, 4), " ···");
        assert_eq!(bar(50.0, 4), "██ ·");
    }

    #[test]
    fn formatting() {
        assert_eq!(fmt_bytes(512), "512 B");
        assert_eq!(fmt_bytes(1536), "1.5 KB");
        assert_eq!(fmt_bytes(3 * 1024 * 1024 * 1024), "3.0 GB");
        assert_eq!(fmt_uptime(59), "0m 59s");
        assert_eq!(fmt_uptime(3 * 3600 + 120), "3h 2m");
        assert_eq!(fmt_uptime(2 * 86400 + 3600 + 60), "2d 1h 1m");
        assert_eq!(pct(1, 0), 0.0);
        assert_eq!(pct(1, 4), 25.0);
    }

    #[test]
    fn json_escaping() {
        assert_eq!(json_escape(r#"a"b\c"#), r#"a\"b\\c"#);
        assert_eq!(json_escape("x\ny\u{1}"), "x\\ny\\u0001");
    }

    #[test]
    fn top_sorting() {
        let v = vec![
            Proc { pid: 1, name: "a".into(), mem: 10 },
            Proc { pid: 2, name: "b".into(), mem: 30 },
            Proc { pid: 3, name: "c".into(), mem: 20 },
        ];
        let t = top_by_mem(v, 2);
        assert_eq!(t.iter().map(|p| p.pid).collect::<Vec<_>>(), vec![2, 3]);
    }

    #[test]
    fn struct_sizes_match_win32() {
        #[cfg(target_pointer_width = "64")]
        {
            assert_eq!(std::mem::size_of::<ffi::PROCESSENTRY32W>(), 568);
            assert_eq!(std::mem::size_of::<ffi::PROCESS_MEMORY_COUNTERS>(), 72);
        }
        assert_eq!(std::mem::size_of::<ffi::MEMORYSTATUSEX>(), 64);
    }

    #[test]
    fn live_snapshot() {
        let s = collect(8);
        assert!(s.mem_total > 0 && s.mem_used <= s.mem_total);
        assert!((0.0..=100.0).contains(&s.cpu));
        assert!(s.uptime_secs > 0);
        assert!(!s.drives.is_empty());
        assert!(s.proc_count > 5 && !s.procs.is_empty() && s.procs.len() <= 8);
        assert!(s.procs.windows(2).all(|w| w[0].mem >= w[1].mem));
        let j = to_json(&s);
        assert!(j.starts_with('{') && j.ends_with('}') && j.contains("\"top_processes\""));
        let plain = render(&s, &PLAIN);
        assert!(!plain.contains('\x1b') && plain.contains("DRIVES"));
    }
}
