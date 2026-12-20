//! ferris-explorer — a blazing-fast native terminal file explorer for Windows.
//!
//! Zero external crates: std + raw Win32 (kernel32 / shell32) FFI.
//! Inspired by Explorer and Yazi, painted in Rust orange.

use std::cmp::Ordering;
use std::ffi::OsStr;
use std::io::Write;
use std::path::{Path, PathBuf};

// ───────────────────────────── Win32 FFI ─────────────────────────────

#[cfg(windows)]
#[allow(non_snake_case, dead_code)]
mod win {
    use std::ffi::c_void;

    pub type Handle = *mut c_void;

    pub const STD_INPUT_HANDLE: u32 = -10i32 as u32;
    pub const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    pub const INVALID_HANDLE: isize = -1;

    // Input mode flags
    pub const ENABLE_PROCESSED_INPUT: u32 = 0x0001;
    pub const ENABLE_LINE_INPUT: u32 = 0x0002;
    pub const ENABLE_ECHO_INPUT: u32 = 0x0004;
    pub const ENABLE_WINDOW_INPUT: u32 = 0x0008;
    pub const ENABLE_MOUSE_INPUT: u32 = 0x0010;
    pub const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x0200;
    // Output mode flags
    pub const ENABLE_PROCESSED_OUTPUT: u32 = 0x0001;
    pub const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;

    pub const KEY_EVENT: u16 = 0x0001;
    pub const WINDOW_BUFFER_SIZE_EVENT: u16 = 0x0004;

    pub const LEFT_CTRL_PRESSED: u32 = 0x0008;
    pub const RIGHT_CTRL_PRESSED: u32 = 0x0004;

    // Clipboard
    pub const CF_UNICODETEXT: u32 = 13;
    pub const GMEM_MOVEABLE: u32 = 0x0002;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct Coord {
        pub x: i16,
        pub y: i16,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct SmallRect {
        pub left: i16,
        pub top: i16,
        pub right: i16,
        pub bottom: i16,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct ConsoleScreenBufferInfo {
        pub size: Coord,
        pub cursor: Coord,
        pub attributes: u16,
        pub window: SmallRect,
        pub max_size: Coord,
    }

    /// KEY_EVENT_RECORD (16 bytes) — also the largest member of the INPUT_RECORD union,
    /// so it doubles as the union storage.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct KeyEventRecord {
        pub key_down: i32,
        pub repeat_count: u16,
        pub vk: u16,
        pub scan: u16,
        pub uchar: u16,
        pub control_state: u32,
    }

    /// INPUT_RECORD: WORD EventType + (padding) + 16-byte union = 20 bytes.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct InputRecord {
        pub event_type: u16,
        pub event: KeyEventRecord,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct FileTime {
        pub low: u32,
        pub high: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct SystemTime {
        pub year: u16,
        pub month: u16,
        pub day_of_week: u16,
        pub day: u16,
        pub hour: u16,
        pub minute: u16,
        pub second: u16,
        pub milliseconds: u16,
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetStdHandle(n: u32) -> Handle;
        pub fn GetConsoleMode(h: Handle, mode: *mut u32) -> i32;
        pub fn SetConsoleMode(h: Handle, mode: u32) -> i32;
        pub fn ReadConsoleInputW(h: Handle, buf: *mut InputRecord, len: u32, read: *mut u32) -> i32;
        pub fn GetConsoleScreenBufferInfo(h: Handle, info: *mut ConsoleScreenBufferInfo) -> i32;
        pub fn GetLogicalDrives() -> u32;
        pub fn GetDriveTypeW(root: *const u16) -> u32;
        pub fn FileTimeToLocalFileTime(ft: *const FileTime, local: *mut FileTime) -> i32;
        pub fn FileTimeToSystemTime(ft: *const FileTime, st: *mut SystemTime) -> i32;
        pub fn GetConsoleOutputCP() -> u32;
        pub fn SetConsoleOutputCP(cp: u32) -> i32;
        pub fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
        pub fn GlobalLock(h: Handle) -> *mut c_void;
        pub fn GlobalUnlock(h: Handle) -> i32;
        pub fn GlobalFree(h: Handle) -> Handle;
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn OpenClipboard(owner: Handle) -> i32;
        pub fn CloseClipboard() -> i32;
        pub fn EmptyClipboard() -> i32;
        pub fn SetClipboardData(format: u32, mem: Handle) -> Handle;
    }

    #[link(name = "shell32")]
    extern "system" {
        pub fn ShellExecuteW(
            hwnd: Handle,
            op: *const u16,
            file: *const u16,
            params: *const u16,
            dir: *const u16,
            show: i32,
        ) -> Handle;
    }
}

// ───────────────────────────── Console RAII ─────────────────────────────

#[cfg(windows)]
mod console {
    use super::win::*;
    use std::io::Write;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    static ACTIVE: AtomicBool = AtomicBool::new(false);
    static ORIG_IN: AtomicU32 = AtomicU32::new(0);
    static ORIG_OUT: AtomicU32 = AtomicU32::new(0);
    static ORIG_CP: AtomicU32 = AtomicU32::new(0);

    const ENTER_SEQ: &str = "\x1b[?1049h\x1b[?7l\x1b[?25l\x1b[2J\x1b[H";
    const LEAVE_SEQ: &str = "\x1b[0m\x1b[?7h\x1b[?25h\x1b[?1049l";

    fn valid(h: Handle) -> bool {
        !h.is_null() && h as isize != INVALID_HANDLE
    }

    /// Restores the original console state. Idempotent and safe to call from a panic hook.
    pub fn restore() {
        if !ACTIVE.swap(false, Ordering::SeqCst) {
            return;
        }
        let mut out = std::io::stdout();
        let _ = out.write_all(LEAVE_SEQ.as_bytes());
        let _ = out.flush();
        unsafe {
            let hin = GetStdHandle(STD_INPUT_HANDLE);
            let hout = GetStdHandle(STD_OUTPUT_HANDLE);
            if valid(hin) {
                SetConsoleMode(hin, ORIG_IN.load(Ordering::SeqCst));
            }
            if valid(hout) {
                SetConsoleMode(hout, ORIG_OUT.load(Ordering::SeqCst));
            }
            let cp = ORIG_CP.load(Ordering::SeqCst);
            if cp != 0 {
                SetConsoleOutputCP(cp);
            }
        }
    }

    /// RAII guard: raw input + VT output + alternate screen while alive.
    pub struct Guard {
        pub input: Handle,
        pub output: Handle,
    }

    impl Guard {
        pub fn new() -> Result<Guard, String> {
            unsafe {
                let input = GetStdHandle(STD_INPUT_HANDLE);
                let output = GetStdHandle(STD_OUTPUT_HANDLE);
                if !valid(input) || !valid(output) {
                    return Err("no console handles available".into());
                }
                let (mut mi, mut mo) = (0u32, 0u32);
                if GetConsoleMode(input, &mut mi) == 0 {
                    return Err("stdin is not an interactive console".into());
                }
                if GetConsoleMode(output, &mut mo) == 0 {
                    return Err("stdout is not an interactive console".into());
                }
                ORIG_IN.store(mi, Ordering::SeqCst);
                ORIG_OUT.store(mo, Ordering::SeqCst);
                ORIG_CP.store(GetConsoleOutputCP(), Ordering::SeqCst);

                let raw_in = (mi
                    & !(ENABLE_PROCESSED_INPUT
                        | ENABLE_LINE_INPUT
                        | ENABLE_ECHO_INPUT
                        | ENABLE_MOUSE_INPUT
                        | ENABLE_VIRTUAL_TERMINAL_INPUT))
                    | ENABLE_WINDOW_INPUT;
                let vt_out = mo | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING;

                if SetConsoleMode(output, vt_out) == 0 {
                    return Err("console does not support VT sequences".into());
                }
                if SetConsoleMode(input, raw_in) == 0 {
                    SetConsoleMode(output, mo);
                    return Err("failed to enable raw console input".into());
                }
                SetConsoleOutputCP(65001);
                ACTIVE.store(true, Ordering::SeqCst);

                // Make sure a panic never leaves the terminal broken.
                let prev = std::panic::take_hook();
                std::panic::set_hook(Box::new(move |info| {
                    restore();
                    prev(info);
                }));

                let mut out = std::io::stdout();
                let _ = out.write_all(ENTER_SEQ.as_bytes());
                let _ = out.flush();
                Ok(Guard { input, output })
            }
        }

        /// Visible window size (cols, rows).
        pub fn size(&self) -> (usize, usize) {
            unsafe {
                let mut info = ConsoleScreenBufferInfo::default();
                if GetConsoleScreenBufferInfo(self.output, &mut info) != 0 {
                    let w = (info.window.right - info.window.left + 1).max(1) as usize;
                    let h = (info.window.bottom - info.window.top + 1).max(1) as usize;
                    (w, h)
                } else {
                    (80, 25)
                }
            }
        }

        /// Blocks until at least one input record arrives; returns translated keys.
        /// An empty vector means "redraw" (e.g. window resize).
        pub fn read_keys(&self) -> Vec<super::Key> {
            let mut buf = [InputRecord::default(); 64];
            let mut n = 0u32;
            let ok = unsafe { ReadConsoleInputW(self.input, buf.as_mut_ptr(), buf.len() as u32, &mut n) };
            if ok == 0 {
                return vec![super::Key::Quit];
            }
            let mut keys = Vec::new();
            for rec in &buf[..n as usize] {
                if rec.event_type == KEY_EVENT {
                    if let Some(k) = super::translate_key(&rec.event) {
                        let reps = rec.event.repeat_count.clamp(1, 32);
                        for _ in 0..reps {
                            keys.push(k);
                        }
                    }
                }
            }
            keys
        }
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            restore();
        }
    }
}

// ───────────────────────────── Clipboard RAII ─────────────────────────────

#[cfg(windows)]
mod clipboard {
    use super::win::*;

    /// Open clipboard; closed on drop no matter how we leave.
    struct OpenGuard;

    impl OpenGuard {
        fn acquire() -> Result<OpenGuard, String> {
            // Another process may hold the clipboard briefly: retry a few times.
            for _ in 0..10 {
                if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
                    return Ok(OpenGuard);
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            Err("clipboard is busy (OpenClipboard failed)".into())
        }
    }

    impl Drop for OpenGuard {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }

    /// Owned HGLOBAL; freed on drop unless ownership is handed to the system.
    struct GlobalMem(Handle);

    impl GlobalMem {
        fn release(self) {
            std::mem::forget(self);
        }
    }

    impl Drop for GlobalMem {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    GlobalFree(self.0);
                }
            }
        }
    }

    /// Puts `text` on the clipboard as CF_UNICODETEXT.
    pub fn set_text(text: &str) -> Result<(), String> {
        let wide = super::clipboard_payload(text);
        let mem = GlobalMem(unsafe { GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) });
        if mem.0.is_null() {
            return Err("GlobalAlloc failed".into());
        }
        unsafe {
            let p = GlobalLock(mem.0) as *mut u16;
            if p.is_null() {
                return Err("GlobalLock failed".into());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
            GlobalUnlock(mem.0);
        }
        let _open = OpenGuard::acquire()?;
        if unsafe { EmptyClipboard() } == 0 {
            return Err("EmptyClipboard failed".into());
        }
        if unsafe { SetClipboardData(CF_UNICODETEXT, mem.0) }.is_null() {
            return Err("SetClipboardData failed".into());
        }
        // The system owns the memory now; it must not be freed by us.
        mem.release();
        Ok(())
    }
}

fn copy_to_clipboard(text: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        clipboard::set_text(text)
    }
    #[cfg(not(windows))]
    {
        let _ = text;
        Err("unsupported platform".into())
    }
}

// ───────────────────────────── Keys ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    PgUp,
    PgDn,
    Home,
    End,
    Enter,
    Backspace,
    Esc,
    F5,
    Char(char),
    Quit,
}

#[cfg(windows)]
fn translate_key(k: &win::KeyEventRecord) -> Option<Key> {
    if k.key_down == 0 {
        return None;
    }
    let ctrl = k.control_state & (win::LEFT_CTRL_PRESSED | win::RIGHT_CTRL_PRESSED) != 0;
    Some(match k.vk {
        0x26 => Key::Up,
        0x28 => Key::Down,
        0x25 => Key::Left,
        0x27 => Key::Right,
        0x21 => Key::PgUp,
        0x22 => Key::PgDn,
        0x24 => Key::Home,
        0x23 => Key::End,
        0x0D => Key::Enter,
        0x08 => Key::Backspace,
        0x1B => Key::Esc,
        0x74 => Key::F5,
        _ => {
            if k.uchar == 3 || (ctrl && k.vk == b'C' as u16 && k.uchar < 32) {
                return Some(Key::Quit);
            }
            if k.uchar < 32 {
                return None;
            }
            match char::from_u32(k.uchar as u32) {
                Some(c) => Key::Char(c),
                None => return None, // lone surrogate halves are ignored
            }
        }
    })
}

// ───────────────────────────── Pure helpers ─────────────────────────────

/// Human-readable size with binary units: `512 B`, `1.5 KB`, `20.0 MB`.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    if bytes < 1024 {
        return format!("{} B", bytes);
    }
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if v >= 100.0 {
        format!("{:.0} {}", v, UNITS[i])
    } else {
        format!("{:.1} {}", v, UNITS[i])
    }
}

/// Case-insensitive natural ordering ("file2" < "file10").
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut da = String::new();
                while let Some(&c) = ai.peek() {
                    if !c.is_ascii_digit() {
                        break;
                    }
                    da.push(c);
                    ai.next();
                }
                let mut db = String::new();
                while let Some(&c) = bi.peek() {
                    if !c.is_ascii_digit() {
                        break;
                    }
                    db.push(c);
                    bi.next();
                }
                let ta = da.trim_start_matches('0');
                let tb = db.trim_start_matches('0');
                let ord = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(x), Some(y)) => {
                let xl = x.to_lowercase().next().unwrap_or(x);
                let yl = y.to_lowercase().next().unwrap_or(y);
                if xl != yl {
                    return xl.cmp(&yl);
                }
                ai.next();
                bi.next();
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub name: String,
    pub lower: String,
    pub is_dir: bool,
    pub is_link: bool,
    pub hidden: bool,
    pub size: u64,
    /// Windows FILETIME (100ns ticks since 1601); 0 = unknown.
    pub mtime: u64,
    /// Some(GetDriveType) for entries in the drives view.
    pub drive_type: Option<u32>,
    /// Some(label) for entries in the bookmarks view (`name` holds the full path).
    pub label: Option<String>,
}

impl Entry {
    pub fn new(name: &str, is_dir: bool) -> Entry {
        Entry {
            name: name.to_string(),
            lower: name.to_lowercase(),
            is_dir,
            ..Default::default()
        }
    }

    pub fn is_exe(&self) -> bool {
        if self.is_dir {
            return false;
        }
        match self.lower.rsplit_once('.') {
            Some((_, ext)) => matches!(ext, "exe" | "bat" | "cmd" | "com" | "ps1" | "msi" | "lnk"),
            None => false,
        }
    }
}

/// Directories first, then natural case-insensitive name order.
pub fn sort_entries(entries: &mut [Entry]) {
    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| natural_cmp(&a.name, &b.name)));
}

/// Case-insensitive substring match; `filter_lower` must already be lowercase.
pub fn matches_filter(name_lower: &str, filter_lower: &str) -> bool {
    filter_lower.is_empty() || name_lower.contains(filter_lower)
}

/// Indices of entries visible under the hidden-file toggle and filter.
pub fn visible_indices(entries: &[Entry], show_hidden: bool, filter: &str) -> Vec<usize> {
    let f = filter.to_lowercase();
    entries
        .iter()
        .enumerate()
        .filter(|(_, e)| (show_hidden || !e.hidden) && matches_filter(&e.lower, &f))
        .map(|(i, _)| i)
        .collect()
}

/// Joins a directory and a child name.
pub fn join_path(base: &Path, name: &str) -> PathBuf {
    base.join(name)
}

/// Parent directory, or None at a drive / share root.
pub fn parent_dir(p: &Path) -> Option<PathBuf> {
    p.parent().map(|x| x.to_path_buf()).filter(|x| !x.as_os_str().is_empty())
}

/// Approximate terminal cell width of a char.
pub fn char_width(c: char) -> usize {
    let u = c as u32;
    if u < 0x20 || (0x300..=0x36F).contains(&u) || (0x200B..=0x200F).contains(&u) || u == 0xFE0F {
        return 0;
    }
    let wide = (0x1100..=0x115F).contains(&u)
        || (0x2E80..=0xA4CF).contains(&u)
        || (0xAC00..=0xD7A3).contains(&u)
        || (0xF900..=0xFAFF).contains(&u)
        || (0xFE30..=0xFE4F).contains(&u)
        || (0xFF00..=0xFF60).contains(&u)
        || (0xFFE0..=0xFFE6).contains(&u)
        || (0x1F300..=0x1F64F).contains(&u)
        || (0x1F900..=0x1F9FF).contains(&u)
        || (0x20000..=0x3FFFD).contains(&u);
    if wide {
        2
    } else {
        1
    }
}

pub fn str_width(s: &str) -> usize {
    s.chars().map(char_width).sum()
}

/// Truncates (with `…`) and pads with spaces to exactly `width` cells.
pub fn fit(s: &str, width: usize) -> String {
    let mut out = String::with_capacity(width + 4);
    if str_width(s) <= width {
        out.push_str(s);
        let pad = width - str_width(s);
        out.extend(std::iter::repeat(' ').take(pad));
        return out;
    }
    if width == 0 {
        return out;
    }
    let mut used = 0;
    for c in s.chars() {
        let cw = char_width(c);
        if used + cw > width - 1 {
            break;
        }
        out.push(c);
        used += cw;
    }
    out.push('…');
    used += 1;
    out.extend(std::iter::repeat(' ').take(width.saturating_sub(used)));
    out
}

/// Right-aligns `s` in `width` cells (truncating if needed).
pub fn fit_right(s: &str, width: usize) -> String {
    let w = str_width(s);
    if w >= width {
        return fit(s, width);
    }
    let mut out: String = std::iter::repeat(' ').take(width - w).collect();
    out.push_str(s);
    out
}

/// Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Formats Unix seconds (UTC) as `YYYY-MM-DD HH:MM`.
pub fn format_unix_utc(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{:04}-{:02}-{:02} {:02}:{:02}", y, m, d, rem / 3600, (rem % 3600) / 60)
}

pub fn filetime_to_unix(ft: u64) -> i64 {
    (ft / 10_000_000) as i64 - 11_644_473_600
}

/// FILETIME → local `YYYY-MM-DD HH:MM` (falls back to UTC).
pub fn format_filetime(ft: u64) -> String {
    if ft == 0 {
        return String::new();
    }
    #[cfg(windows)]
    unsafe {
        let src = win::FileTime { low: ft as u32, high: (ft >> 32) as u32 };
        let mut local = win::FileTime::default();
        let mut st = win::SystemTime::default();
        if win::FileTimeToLocalFileTime(&src, &mut local) != 0 && win::FileTimeToSystemTime(&local, &mut st) != 0 {
            return format!("{:04}-{:02}-{:02} {:02}:{:02}", st.year, st.month, st.day, st.hour, st.minute);
        }
    }
    format_unix_utc(filetime_to_unix(ft))
}

pub fn drive_type_label(t: u32) -> &'static str {
    match t {
        2 => "removable",
        3 => "fixed",
        4 => "network",
        5 => "cd-rom",
        6 => "ramdisk",
        _ => "drive",
    }
}

/// NUL-terminated UTF-16 buffer for CF_UNICODETEXT.
pub fn clipboard_payload(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Validates a new file/folder name against Windows naming rules.
pub fn validate_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("name is empty".into());
    }
    if name == "." || name == ".." {
        return Err("'.' and '..' are reserved".into());
    }
    if let Some(c) = name.chars().find(|c| (*c as u32) < 32 || "<>:\"/\\|?*".contains(*c)) {
        return Err(format!("invalid character {:?}", c));
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err("name cannot end with '.' or space".into());
    }
    let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && matches!(stem.as_bytes()[3], b'1'..=b'9'));
    if reserved {
        return Err(format!("'{}' is a reserved device name", stem));
    }
    if name.chars().count() > 255 {
        return Err("name is too long".into());
    }
    Ok(())
}

/// Quick-access locations: (label, path), relative to the user profile.
pub fn bookmark_list(home: &Path) -> Vec<(String, PathBuf)> {
    let pick = |sub: &str| -> PathBuf {
        let plain = home.join(sub);
        let onedrive = home.join("OneDrive").join(sub);
        if !plain.is_dir() && onedrive.is_dir() {
            onedrive
        } else {
            plain
        }
    };
    vec![
        ("Home".into(), home.to_path_buf()),
        ("Desktop".into(), pick("Desktop")),
        ("Downloads".into(), home.join("Downloads")),
        ("Documents".into(), pick("Documents")),
        ("ferris-bar".into(), home.join(".config").join("ferris-bar")),
    ]
}

const TAR_EXE: &str = r"C:\Windows\System32\tar.exe";

/// True when `name` ends with `.zip` (case-insensitive) and has a non-empty stem.
pub fn is_zip_file(name: &str) -> bool {
    name.len() > 4 && name.as_bytes()[name.len() - 4..].eq_ignore_ascii_case(b".zip")
}

/// Returns a non-existing path based on `base`.
/// Appends ` (2)`, ` (3)`, ... before `.zip` (for zip archives) or at the end (for directories).
pub fn unique_zip_dest(base: &Path) -> PathBuf {
    if !base.exists() {
        return base.to_path_buf();
    }
    let parent = base.parent().unwrap_or_else(|| Path::new(""));
    let file_name = base.file_name().and_then(|s| s.to_str()).unwrap_or("archive");
    let (stem, ext) = if let Some((s, e)) = file_name.rsplit_once('.') {
        if !s.is_empty() && e.eq_ignore_ascii_case("zip") {
            (s, format!(".{}", e))
        } else {
            (file_name, String::new())
        }
    } else {
        (file_name, String::new())
    };
    for n in 2u32.. {
        let candidate = parent.join(format!("{} ({}){}", stem, n, ext));
        if !candidate.exists() {
            return candidate;
        }
    }
    base.to_path_buf()
}

/// Arguments for `tar.exe` to extract `zip` into `dest`.
pub fn extract_zip_args(zip: &Path, dest: &Path) -> Vec<String> {
    vec!["-xf".into(), zip.display().to_string(), "-C".into(), dest.display().to_string()]
}

/// Arguments for `tar.exe` to pack `parent\<name>` into `out_zip`.
pub fn pack_zip_args(out_zip: &Path, parent: &Path, name: &str) -> Vec<String> {
    vec![
        "-a".into(),
        "-cf".into(),
        out_zip.display().to_string(),
        "-C".into(),
        parent.display().to_string(),
        name.to_string(),
    ]
}

fn format_elapsed(d: std::time::Duration) -> String {
    let ms = d.as_millis();
    if ms < 1000 {
        format!("{} ms", ms)
    } else {
        format!("{:.2} s", d.as_secs_f64())
    }
}

fn run_tar(args: &[String]) -> Result<(), String> {
    let output = std::process::Command::new(TAR_EXE)
        .args(args)
        .output()
        .map_err(|e| format!("failed to run {}: {}", TAR_EXE, e))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if stderr.is_empty() {
            Err(format!("tar failed (exit {:?})", output.status.code()))
        } else {
            Err(format!("tar failed: {}", stderr))
        }
    }
}

fn to_wide(s: &OsStr) -> Vec<u16> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        s.encode_wide().chain(std::iter::once(0)).collect()
    }
    #[cfg(not(windows))]
    {
        s.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect()
    }
}

// ───────────────────────────── Filesystem ─────────────────────────────

fn read_directory(dir: &Path) -> std::io::Result<Vec<Entry>> {
    let mut out = Vec::with_capacity(128);
    for de in std::fs::read_dir(dir)? {
        let de = match de {
            Ok(d) => d,
            Err(_) => continue,
        };
        let name = de.file_name().to_string_lossy().into_owned();
        let mut e = Entry::new(&name, false);
        e.hidden = name.starts_with('.');
        match de.metadata() {
            Ok(md) => {
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    let attrs = md.file_attributes();
                    e.is_dir = attrs & 0x10 != 0;
                    e.is_link = attrs & 0x400 != 0;
                    e.hidden |= attrs & 0x2 != 0;
                    e.size = if e.is_dir { 0 } else { md.file_size() };
                    e.mtime = md.last_write_time();
                }
                #[cfg(not(windows))]
                {
                    e.is_dir = md.is_dir();
                    e.size = md.len();
                }
            }
            Err(_) => {
                e.is_dir = de.file_type().map(|t| t.is_dir()).unwrap_or(false);
            }
        }
        out.push(e);
    }
    sort_entries(&mut out);
    Ok(out)
}

fn list_drives() -> Vec<Entry> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        let mask = unsafe { win::GetLogicalDrives() };
        for i in 0..26u32 {
            if mask & (1 << i) != 0 {
                let letter = (b'A' + i as u8) as char;
                let root = format!("{}:\\", letter);
                let wide = to_wide(OsStr::new(&root));
                let t = unsafe { win::GetDriveTypeW(wide.as_ptr()) };
                let mut e = Entry::new(&root, true);
                e.drive_type = Some(t);
                out.push(e);
            }
        }
    }
    out
}

fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Users\\v3nn7"))
}

fn list_bookmarks() -> Vec<Entry> {
    bookmark_list(&home_dir())
        .into_iter()
        .map(|(label, path)| {
            let mut e = Entry::new(&path.display().to_string(), true);
            e.label = Some(label);
            e
        })
        .collect()
}

/// Number of direct children of a directory.
fn dir_child_count(dir: &Path) -> std::io::Result<usize> {
    Ok(std::fs::read_dir(dir)?.count())
}

fn shell_open(path: &Path, dir: Option<&Path>) -> Result<(), String> {
    #[cfg(windows)]
    {
        let op = to_wide(OsStr::new("open"));
        let file = to_wide(path.as_os_str());
        let wdir = dir.map(|d| to_wide(d.as_os_str()));
        let r = unsafe {
            win::ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                wdir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr()),
                1, // SW_SHOWNORMAL
            )
        };
        if r as isize > 32 {
            Ok(())
        } else {
            Err(format!("ShellExecute failed (code {})", r as isize))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (path, dir);
        Err("unsupported platform".into())
    }
}

fn open_terminal(dir: &Path) -> Result<(), String> {
    use std::process::Command;
    if Command::new("wt.exe").arg("-d").arg(dir).spawn().is_ok() {
        return Ok(());
    }
    let mut cmd = Command::new("powershell.exe");
    cmd.arg("-NoExit").current_dir(dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0000_0010); // CREATE_NEW_CONSOLE
    }
    cmd.spawn().map(|_| ()).map_err(|e| format!("cannot open terminal: {}", e))
}

// ───────────────────────────── App state ─────────────────────────────

// Palette (truecolor)
const ORANGE_BG: &str = "\x1b[48;2;247;76;0m";
const DARK_FG: &str = "\x1b[38;2;24;16;12m";
const BAR_BG: &str = "\x1b[48;2;42;30;24m";
const C_PATH: &str = "\x1b[38;2;255;186;130m";
const C_DIR: &str = "\x1b[1;38;2;255;130;40m";
const C_FILE: &str = "\x1b[38;2;226;214;204m";
const C_EXE: &str = "\x1b[38;2;150;222;120m";
const C_LINK: &str = "\x1b[38;2;110;200;225m";
const C_HIDDEN: &str = "\x1b[38;2;120;108;100m";
const C_DIM: &str = "\x1b[38;2;150;132;118m";
const C_DIMMER: &str = "\x1b[38;2;115;102;92m";
const C_ERR: &str = "\x1b[1;38;2;255;95;95m";
const C_OK: &str = "\x1b[38;2;150;222;120m";
const C_KEY: &str = "\x1b[1;38;2;247;110;40m";
const RESET: &str = "\x1b[0m";

/// Inline modal prompt shown on the status line.
#[derive(Clone, Debug, PartialEq)]
enum Prompt {
    /// Typing the name of a new folder.
    NewFolder(String),
    /// First `[y/N]` confirmation for deleting the selection.
    ConfirmDelete { path: PathBuf, name: String, is_dir: bool, is_link: bool },
    /// Second confirmation for a non-empty directory: user must type DELETE.
    ConfirmTree { path: PathBuf, name: String, count: usize, input: String },
}

const TREE_CONFIRM_WORD: &str = "DELETE";

struct App {
    /// None = drives or bookmarks view.
    cwd: Option<PathBuf>,
    /// Last real directory (to return to from the drives view).
    last_dir: Option<PathBuf>,
    all: Vec<Entry>,
    view: Vec<usize>,
    sel: usize,
    scroll: usize,
    page: usize,
    filter: String,
    filter_edit: bool,
    show_hidden: bool,
    status: Option<(String, bool)>,
    quit: bool,
    /// True while the bookmarks view is shown (cwd is None).
    bookmarks: bool,
    prompt: Option<Prompt>,
}

impl App {
    fn blank() -> App {
        App {
            cwd: None,
            last_dir: None,
            all: Vec::new(),
            view: Vec::new(),
            sel: 0,
            scroll: 0,
            page: 10,
            filter: String::new(),
            filter_edit: false,
            show_hidden: false,
            status: None,
            quit: false,
            bookmarks: false,
            prompt: None,
        }
    }

    fn new(start: PathBuf) -> App {
        let mut app = App::blank();
        if !app.change_dir(start, None) {
            app.show_drives();
        }
        app
    }

    fn selected(&self) -> Option<&Entry> {
        self.view.get(self.sel).map(|&i| &self.all[i])
    }

    fn rebuild_view(&mut self, keep: Option<String>) {
        let keep = keep.or_else(|| self.selected().map(|e| e.name.clone()));
        self.view = visible_indices(&self.all, self.show_hidden, &self.filter);
        self.sel = keep
            .and_then(|n| self.view.iter().position(|&i| self.all[i].name.eq_ignore_ascii_case(&n)))
            .unwrap_or(0);
    }

    /// Enters `dir`, selecting `select` if given. Returns false on failure (state unchanged).
    fn change_dir(&mut self, dir: PathBuf, select: Option<String>) -> bool {
        match read_directory(&dir) {
            Ok(entries) => {
                self.all = entries;
                self.filter.clear();
                self.filter_edit = false;
                self.scroll = 0;
                self.sel = 0;
                self.last_dir = Some(dir.clone());
                self.cwd = Some(dir);
                self.bookmarks = false;
                self.view.clear();
                self.rebuild_view(select);
                true
            }
            Err(e) => {
                self.status = Some((format!("{}: {}", dir.display(), e), true));
                false
            }
        }
    }

    fn show_drives(&mut self) {
        let select = self
            .cwd
            .as_ref()
            .and_then(|p| p.components().next())
            .map(|c| format!("{}\\", c.as_os_str().to_string_lossy()));
        self.cwd = None;
        self.bookmarks = false;
        self.all = list_drives();
        self.filter.clear();
        self.filter_edit = false;
        self.scroll = 0;
        self.view.clear();
        self.rebuild_view(select);
    }

    fn show_bookmarks(&mut self) {
        self.cwd = None;
        self.bookmarks = true;
        self.all = list_bookmarks();
        self.filter.clear();
        self.filter_edit = false;
        self.scroll = 0;
        self.sel = 0;
        self.view.clear();
        self.rebuild_view(None);
        self.status = Some(("bookmarks — ⏎ to jump, b to go back".into(), false));
    }

    /// Re-reads the current listing, selecting `keep` if it still exists.
    fn reload(&mut self, keep: Option<String>) -> Result<(), String> {
        match self.cwd.clone() {
            Some(dir) => {
                let entries = read_directory(&dir).map_err(|e| format!("refresh failed: {}", e))?;
                let old_sel = self.sel;
                self.all = entries;
                self.rebuild_view(keep.clone());
                // If the kept entry vanished, stay near the old position.
                let found = keep.map_or(true, |k| self.selected().is_some_and(|e| e.name.eq_ignore_ascii_case(&k)));
                if !found {
                    self.sel = old_sel.min(self.view.len().saturating_sub(1));
                }
            }
            None => {
                self.all = if self.bookmarks { list_bookmarks() } else { list_drives() };
                self.rebuild_view(keep);
            }
        }
        Ok(())
    }

    fn refresh(&mut self) {
        let keep = self.selected().map(|e| e.name.clone());
        self.status = Some(match self.reload(keep) {
            Ok(()) => ("refreshed".into(), false),
            Err(e) => (e, true),
        });
    }

    /// Full path of the selected entry (or the current dir if nothing is selected).
    fn selected_path(&self) -> Option<PathBuf> {
        match (self.selected(), &self.cwd) {
            (Some(e), Some(d)) => Some(join_path(d, &e.name)),
            (Some(e), None) => Some(PathBuf::from(&e.name)),
            (None, Some(d)) => Some(d.clone()),
            (None, None) => None,
        }
    }

    fn copy_path(&mut self) {
        let Some(p) = self.selected_path() else { return };
        let text = p.display().to_string();
        self.status = Some(match copy_to_clipboard(&text) {
            Ok(()) => (format!("copied: {}", text), false),
            Err(e) => (format!("copy failed: {}", e), true),
        });
    }

    fn extract_selected_zip(&mut self) {
        let Some(dir) = self.cwd.clone() else {
            self.status = Some(("unzip only works inside a folder".into(), true));
            return;
        };
        let Some(e) = self.selected().cloned() else { return };
        if e.is_dir || !is_zip_file(&e.name) {
            self.status = Some(("select a .zip file to extract".into(), true));
            return;
        }
        let zip_path = join_path(&dir, &e.name);
        let stem = Path::new(&e.name).file_stem().and_then(|s| s.to_str()).unwrap_or("extracted");
        let dest = unique_zip_dest(&join_path(&dir, stem));
        let dest_name = dest.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| stem.to_string());
        if let Err(err) = std::fs::create_dir_all(&dest) {
            self.status = Some((format!("cannot create {}: {}", dest_name, err), true));
            return;
        }
        let start = std::time::Instant::now();
        let args = extract_zip_args(&zip_path, &dest);
        match run_tar(&args) {
            Ok(()) => {
                let elapsed = format_elapsed(start.elapsed());
                let _ = self.reload(Some(dest_name.clone()));
                self.status = Some((format!("extracted {} → {}\\ ({})", e.name, dest_name, elapsed), false));
            }
            Err(err) => {
                let _ = std::fs::remove_dir(&dest);
                self.status = Some((format!("unzip failed: {}", err), true));
            }
        }
    }

    fn pack_selected_zip(&mut self) {
        let Some(dir) = self.cwd.clone() else {
            self.status = Some(("zip only works inside a folder".into(), true));
            return;
        };
        let Some(e) = self.selected().cloned() else { return };
        let base_zip = join_path(&dir, &format!("{}.zip", e.name));
        let out_zip = unique_zip_dest(&base_zip);
        let out_name = out_zip
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("{}.zip", e.name));
        let start = std::time::Instant::now();
        let args = pack_zip_args(&out_zip, &dir, &e.name);
        match run_tar(&args) {
            Ok(()) => {
                let elapsed = format_elapsed(start.elapsed());
                let size = std::fs::metadata(&out_zip).map(|m| human_size(m.len())).unwrap_or_else(|_| "?".into());
                let _ = self.reload(Some(out_name.clone()));
                self.status = Some((format!("packed {} → {} ({}, {})", e.name, out_name, size, elapsed), false));
            }
            Err(err) => {
                let _ = std::fs::remove_file(&out_zip);
                self.status = Some((format!("zip failed: {}", err), true));
            }
        }
    }

    fn begin_new_folder(&mut self) {
        if self.cwd.is_none() {
            self.status = Some(("open a folder first to create a new folder in it".into(), true));
            return;
        }
        self.prompt = Some(Prompt::NewFolder(String::new()));
    }

    fn create_folder(&mut self, name: &str) {
        let Some(dir) = self.cwd.clone() else { return };
        if let Err(e) = validate_name(name) {
            self.status = Some((format!("cannot create folder: {}", e), true));
            return;
        }
        let target = join_path(&dir, name);
        if target.exists() {
            self.status = Some((format!("'{}' already exists", name), true));
            return;
        }
        match std::fs::create_dir(&target) {
            Ok(()) => {
                let _ = self.reload(Some(name.to_string()));
                self.status = Some((format!("created folder {}", name), false));
            }
            Err(e) => self.status = Some((format!("cannot create folder: {}", e), true)),
        }
    }

    fn begin_delete(&mut self) {
        let Some(dir) = self.cwd.clone() else {
            self.status = Some(("delete only works inside a folder".into(), true));
            return;
        };
        let Some(e) = self.selected().cloned() else { return };
        self.prompt = Some(Prompt::ConfirmDelete {
            path: join_path(&dir, &e.name),
            name: e.name,
            is_dir: e.is_dir,
            is_link: e.is_link,
        });
    }

    /// After the first confirmation: delete files/links/empty dirs, escalate for non-empty dirs.
    fn confirm_delete(&mut self, path: PathBuf, name: String, is_dir: bool, is_link: bool) {
        let result = if is_link && is_dir {
            // Junction / dir symlink: remove the link itself, never its target.
            std::fs::remove_dir(&path)
        } else if is_dir {
            match dir_child_count(&path) {
                Ok(0) => std::fs::remove_dir(&path),
                Ok(count) => {
                    self.prompt = Some(Prompt::ConfirmTree { path, name, count, input: String::new() });
                    return;
                }
                Err(e) => Err(e),
            }
        } else {
            std::fs::remove_file(&path)
        };
        self.finish_delete(&name, result);
    }

    fn finish_delete(&mut self, name: &str, result: std::io::Result<()>) {
        match result {
            Ok(()) => {
                let _ = self.reload(Some(name.to_string()));
                self.status = Some((format!("deleted {}", name), false));
            }
            Err(e) => self.status = Some((format!("cannot delete {}: {}", name, e), true)),
        }
    }

    /// Routes a key to the active inline prompt.
    fn handle_prompt(&mut self, key: Key) {
        let Some(prompt) = self.prompt.take() else { return };
        match prompt {
            Prompt::NewFolder(mut name) => match key {
                Key::Char(c) => {
                    name.push(c);
                    self.prompt = Some(Prompt::NewFolder(name));
                }
                Key::Backspace => {
                    name.pop();
                    self.prompt = Some(Prompt::NewFolder(name));
                }
                Key::Enter => self.create_folder(name.trim()),
                Key::Esc => self.status = Some(("new folder cancelled".into(), false)),
                _ => self.prompt = Some(Prompt::NewFolder(name)),
            },
            Prompt::ConfirmDelete { path, name, is_dir, is_link } => match key {
                Key::Char('y') | Key::Char('Y') => self.confirm_delete(path, name, is_dir, is_link),
                _ => self.status = Some(("delete cancelled".into(), false)),
            },
            Prompt::ConfirmTree { path, name, count, mut input } => match key {
                Key::Char(c) => {
                    input.push(c);
                    self.prompt = Some(Prompt::ConfirmTree { path, name, count, input });
                }
                Key::Backspace => {
                    input.pop();
                    self.prompt = Some(Prompt::ConfirmTree { path, name, count, input });
                }
                Key::Enter if input == TREE_CONFIRM_WORD => {
                    let r = std::fs::remove_dir_all(&path);
                    self.finish_delete(&name, r);
                }
                Key::Enter => {
                    self.status = Some((format!("kept {} (confirmation did not match {})", name, TREE_CONFIRM_WORD), true))
                }
                _ => self.status = Some(("delete cancelled".into(), false)),
            },
        }
    }

    fn prompt_line(&self) -> Option<(String, String)> {
        Some(match self.prompt.as_ref()? {
            Prompt::NewFolder(name) => (" new folder ".into(), format!(" {}█", name)),
            Prompt::ConfirmDelete { name, is_dir, .. } => (
                " delete ".into(),
                format!(" {} {}{}?  [y/N]", if *is_dir { "folder" } else { "file" }, name, if *is_dir { "\\" } else { "" }),
            ),
            Prompt::ConfirmTree { name, count, input, .. } => (
                " ⚠ not empty ".into(),
                format!(
                    " {}\\ has {} item(s) — type {} + ⏎ to delete EVERYTHING inside, Esc cancels: {}█",
                    name, count, TREE_CONFIRM_WORD, input
                ),
            ),
        })
    }

    fn move_by(&mut self, delta: isize) {
        let n = self.view.len();
        if n == 0 {
            return;
        }
        self.sel = (self.sel as isize + delta).clamp(0, n as isize - 1) as usize;
    }

    fn activate(&mut self) {
        let Some(e) = self.selected().cloned() else { return };
        let target = match &self.cwd {
            Some(dir) => join_path(dir, &e.name),
            None => PathBuf::from(&e.name),
        };
        if e.is_dir {
            self.change_dir(target, None);
        } else {
            match shell_open(&target, self.cwd.as_deref()) {
                Ok(()) => self.status = Some((format!("opened {}", e.name), false)),
                Err(err) => self.status = Some((err, true)),
            }
        }
    }

    fn go_parent(&mut self) {
        let Some(dir) = self.cwd.clone() else { return };
        match parent_dir(&dir) {
            Some(parent) => {
                let child = dir.file_name().map(|n| n.to_string_lossy().into_owned());
                self.change_dir(parent, child);
            }
            None => self.show_drives(),
        }
    }

    fn handle(&mut self, key: Key) {
        if key == Key::Quit {
            self.quit = true;
            return;
        }
        let page = self.page.max(1) as isize;
        if self.prompt.is_some() {
            self.handle_prompt(key);
            return;
        }
        if self.filter_edit {
            match key {
                Key::Char(c) => {
                    self.filter.push(c);
                    self.rebuild_view(None);
                }
                Key::Backspace => {
                    if self.filter.pop().is_none() {
                        self.filter_edit = false;
                    }
                    self.rebuild_view(None);
                }
                Key::Enter => self.filter_edit = false,
                Key::Esc => {
                    self.filter.clear();
                    self.filter_edit = false;
                    self.rebuild_view(None);
                }
                Key::Up => self.move_by(-1),
                Key::Down => self.move_by(1),
                Key::PgUp => self.move_by(-page),
                Key::PgDn => self.move_by(page),
                _ => {}
            }
            return;
        }
        self.status = None;
        match key {
            Key::Up | Key::Char('k') => self.move_by(-1),
            Key::Down | Key::Char('j') => self.move_by(1),
            Key::PgUp => self.move_by(-page),
            Key::PgDn => self.move_by(page),
            Key::Home | Key::Char('g') => self.sel = 0,
            Key::End | Key::Char('G') => self.sel = self.view.len().saturating_sub(1),
            Key::Enter | Key::Right | Key::Char('l') => self.activate(),
            Key::Backspace | Key::Left => self.go_parent(),
            Key::Char('/') => self.filter_edit = true,
            Key::Char('h') => {
                self.show_hidden = !self.show_hidden;
                self.rebuild_view(None);
                let s = if self.show_hidden { "showing hidden files" } else { "hiding hidden files" };
                self.status = Some((s.into(), false));
            }
            Key::Char('d') => {
                if self.cwd.is_none() && !self.bookmarks {
                    if let Some(d) = self.last_dir.clone() {
                        self.change_dir(d, None);
                    }
                } else {
                    self.show_drives();
                }
            }
            Key::Char('b') => {
                if self.bookmarks {
                    match self.last_dir.clone() {
                        Some(d) => {
                            self.change_dir(d, None);
                        }
                        None => self.show_drives(),
                    }
                } else {
                    self.show_bookmarks();
                }
            }
            Key::Char('n') => self.begin_new_folder(),
            Key::Char('D') => self.begin_delete(),
            Key::Char('x') => self.extract_selected_zip(),
            Key::Char('z') => self.pack_selected_zip(),
            Key::Char('y') => self.copy_path(),
            Key::Char('~') => {
                if let Some(home) = std::env::var_os("USERPROFILE") {
                    self.change_dir(PathBuf::from(home), None);
                }
            }
            Key::Char('r') | Key::F5 => self.refresh(),
            Key::Char('o') => {
                let mut cmd = std::process::Command::new("explorer.exe");
                match &self.cwd {
                    Some(d) => cmd.arg(d),
                    None => cmd.arg("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"),
                };
                self.status = Some(match cmd.spawn() {
                    Ok(_) => ("opened in Explorer".into(), false),
                    Err(e) => (format!("explorer: {}", e), true),
                });
            }
            Key::Char('t') => {
                let dir = self.cwd.clone().or_else(|| self.last_dir.clone()).unwrap_or_else(|| PathBuf::from("C:\\"));
                self.status = Some(match open_terminal(&dir) {
                    Ok(()) => ("opened terminal".into(), false),
                    Err(e) => (e, true),
                });
            }
            Key::Char('q') => self.quit = true,
            Key::Esc => {
                if self.filter.is_empty() {
                    self.quit = true;
                } else {
                    self.filter.clear();
                    self.rebuild_view(None);
                }
            }
            _ => {}
        }
    }

    fn clamp_scroll(&mut self, list_h: usize) {
        let n = self.view.len();
        if n == 0 {
            self.sel = 0;
            self.scroll = 0;
            return;
        }
        self.sel = self.sel.min(n - 1);
        if self.sel < self.scroll {
            self.scroll = self.sel;
        }
        if self.sel >= self.scroll + list_h {
            self.scroll = self.sel + 1 - list_h;
        }
        if self.scroll + list_h > n {
            self.scroll = n.saturating_sub(list_h);
        }
    }

    fn render(&mut self, w: usize, h: usize) -> String {
        let w = w.max(20);
        let h = h.max(5);
        let list_h = h - 4;
        self.page = list_h;
        self.clamp_scroll(list_h);

        let mut out = String::with_capacity(w * h * 3);
        out.push_str("\x1b[?25l");

        // ── Header ──
        let title = match &self.cwd {
            Some(p) => p.display().to_string(),
            None if self.bookmarks => "★ Bookmarks".to_string(),
            None => "This PC — drives".to_string(),
        };
        let mut info = format!("{} items", self.view.len());
        if self.view.len() != self.all.len() {
            info = format!("{}/{} items", self.view.len(), self.all.len());
        }
        if !self.filter.is_empty() {
            info.push_str(&format!(" │ filter: {}", self.filter));
        }
        if self.show_hidden {
            info.push_str(" │ hidden");
        }
        let info = format!(" {} ", info);
        let badge = " 🦀 ferris ";
        let bw = str_width(badge);
        let iw = str_width(&info).min(w.saturating_sub(bw + 10));
        let pw = w.saturating_sub(bw + iw);
        out.push_str("\x1b[1;1H");
        out.push_str(&format!("{}{}\x1b[1m{}{}", ORANGE_BG, DARK_FG, badge, RESET));
        out.push_str(&format!("{}{}\x1b[1m{}{}", BAR_BG, C_PATH, fit(&format!(" {}", title), pw), RESET));
        out.push_str(&format!("{}{}{}{}", BAR_BG, C_DIM, fit_right(&info, iw), RESET));

        // ── Column titles ──
        let size_w = if w >= 34 { 11 } else { 0 };
        let date_w = if w >= 60 { 18 } else { 0 };
        let name_w = w.saturating_sub(3 + size_w + date_w);
        out.push_str("\x1b[2;1H");
        out.push_str(C_DIMMER);
        out.push_str("\x1b[4m");
        out.push_str(&fit("   Name", 3 + name_w));
        if size_w > 0 {
            out.push_str(&fit_right(if self.cwd.is_some() { "Size " } else { "Type " }, size_w));
        }
        if date_w > 0 {
            out.push_str(&fit("  Modified", date_w));
        }
        out.push_str(RESET);

        // ── List ──
        for row in 0..list_h {
            out.push_str(&format!("\x1b[{};1H", row + 3));
            let idx = self.scroll + row;
            let Some(&ei) = self.view.get(idx) else {
                if row == 0 && self.view.is_empty() {
                    let msg = if self.filter.is_empty() { "   (empty)" } else { "   (no matches)" };
                    out.push_str(C_DIMMER);
                    out.push_str(&fit(msg, w));
                    out.push_str(RESET);
                } else {
                    out.push_str(&" ".repeat(w));
                }
                continue;
            };
            let e = &self.all[ei];
            let selected = idx == self.sel;
            let (marker, color) = if e.label.is_some() {
                ("★", C_DIR)
            } else if e.drive_type.is_some() {
                ("◆", C_DIR)
            } else if e.is_link {
                ("↪", C_LINK)
            } else if e.is_dir {
                ("▸", C_DIR)
            } else if e.is_exe() {
                ("✱", C_EXE)
            } else {
                ("·", C_FILE)
            };
            let color = if e.hidden && !selected { C_HIDDEN } else { color };
            let mut name = match &e.label {
                Some(l) => format!("{:<11}{}", l, e.name),
                None => e.name.clone(),
            };
            if e.is_dir && e.drive_type.is_none() && e.label.is_none() {
                name.push('\\');
            }
            let size = match (e.drive_type, &e.label) {
                (Some(t), _) => drive_type_label(t).to_string(),
                (None, Some(_)) => {
                    if Path::new(&e.name).is_dir() { "bookmark" } else { "missing" }.to_string()
                }
                (None, None) if e.is_dir => "—".to_string(),
                (None, None) => human_size(e.size),
            };
            let date = format_filetime(e.mtime);

            if selected {
                out.push_str(ORANGE_BG);
                out.push_str(DARK_FG);
                out.push_str("\x1b[1m");
                out.push_str(&format!(" {} ", marker));
                out.push_str(&fit(&name, name_w));
                if size_w > 0 {
                    out.push_str(&fit_right(&format!("{} ", size), size_w));
                }
                if date_w > 0 {
                    out.push_str(&fit(&format!("  {}", date), date_w));
                }
            } else {
                out.push_str(color);
                out.push_str(&format!(" {} ", marker));
                out.push_str(&fit(&name, name_w));
                out.push_str(RESET);
                if size_w > 0 {
                    out.push_str(C_DIM);
                    out.push_str(&fit_right(&format!("{} ", size), size_w));
                }
                if date_w > 0 {
                    out.push_str(C_DIMMER);
                    out.push_str(&fit(&format!("  {}", date), date_w));
                }
            }
            out.push_str(RESET);
        }

        // ── Status line ──
        out.push_str(&format!("\x1b[{};1H", h - 1));
        if let Some((tag, body)) = self.prompt_line() {
            let tw = str_width(&tag).min(w);
            out.push_str(&format!("{}{}\x1b[1m{}{}", ORANGE_BG, DARK_FG, fit(&tag, tw), RESET));
            out.push_str(&format!("{}{}{}", BAR_BG, C_PATH, fit(&body, w - tw)));
        } else if self.filter_edit {
            out.push_str(&format!("{}{} / {}", BAR_BG, C_KEY, RESET));
            out.push_str(&format!("{}{}{}", BAR_BG, C_PATH, fit(&format!("{}█", self.filter), w.saturating_sub(3))));
        } else if let Some((msg, err)) = &self.status {
            out.push_str(BAR_BG);
            out.push_str(if *err { C_ERR } else { C_OK });
            out.push_str(&fit(&format!(" {}", msg), w));
        } else {
            let pos = if self.view.is_empty() {
                "0/0".to_string()
            } else {
                format!("{}/{}", self.sel + 1, self.view.len())
            };
            let detail = match (self.selected(), &self.cwd) {
                (Some(e), Some(d)) => {
                    let mut s = join_path(d, &e.name).display().to_string();
                    if !e.is_dir {
                        s.push_str(&format!("  ({} bytes)", e.size));
                    }
                    s
                }
                (Some(e), None) => e.name.clone(),
                _ => String::new(),
            };
            out.push_str(BAR_BG);
            out.push_str(C_DIM);
            out.push_str(&fit(&format!(" {}  {}", pos, detail), w));
        }
        out.push_str(RESET);

        // ── Footer ──
        out.push_str(&format!("\x1b[{};1H", h));
        let hints: &[(&str, &str)] = match &self.prompt {
            Some(Prompt::NewFolder(_)) => &[("type", "name"), ("⏎", "create"), ("Esc", "cancel")],
            Some(Prompt::ConfirmDelete { .. }) => &[("y", "delete"), ("any", "cancel")],
            Some(Prompt::ConfirmTree { .. }) => &[("DELETE ⏎", "delete all"), ("Esc", "cancel")],
            None if self.filter_edit => &[("type", "filter"), ("⏎", "accept"), ("Esc", "clear"), ("↑↓", "move")],
            None => &[
                ("↑↓/jk", "move"),
                ("⏎/→", "open"),
                ("⌫/←", "up"),
                ("/", "filter"),
                ("n", "new dir"),
                ("D", "delete"),
                ("x", "unzip"),
                ("z", "zip"),
                ("y", "copy path"),
                ("b", "bookmarks"),
                ("r/F5", "refresh"),
                ("h", "hidden"),
                ("d", "drives"),
                ("~", "home"),
                ("o", "explorer"),
                ("t", "term"),
                ("q", "quit"),
            ],
        };
        let mut used = 0;
        for (k, label) in hints {
            let seg_w = str_width(k) + str_width(label) + 3;
            if used + seg_w > w {
                break;
            }
            out.push_str(&format!(" {}{}{} {}{} ", C_KEY, k, RESET, C_DIMMER, label));
            out.push_str(RESET);
            used += seg_w;
        }
        out.push_str(&" ".repeat(w - used));
        out
    }
}

// ───────────────────────────── main ─────────────────────────────

#[cfg(windows)]
fn main() {
    let start = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("C:\\"));

    let guard = match console::Guard::new() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("ferris-explorer: {}", e);
            std::process::exit(1);
        }
    };

    let mut app = App::new(start);
    let stdout = std::io::stdout();
    while !app.quit {
        let (w, h) = guard.size();
        let frame = app.render(w, h);
        {
            let mut lock = stdout.lock();
            let _ = lock.write_all(frame.as_bytes());
            let _ = lock.flush();
        }
        for key in guard.read_keys() {
            app.handle(key);
            if app.quit {
                break;
            }
        }
    }
    drop(guard);
}

#[cfg(not(windows))]
fn main() {
    eprintln!("ferris-explorer only supports Windows");
}

// ───────────────────────────── Tests ─────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_formatting() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1023), "1023 B");
        assert_eq!(human_size(1024), "1.0 KB");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(10 * 1024 * 1024), "10.0 MB");
        assert_eq!(human_size(500 * 1024 * 1024), "500 MB");
        assert_eq!(human_size(3 * 1024 * 1024 * 1024), "3.0 GB");
        assert_eq!(human_size(u64::MAX), "16384 PB");
    }

    #[test]
    fn natural_ordering() {
        assert_eq!(natural_cmp("file2", "file10"), Ordering::Less);
        assert_eq!(natural_cmp("File10", "file9"), Ordering::Greater);
        assert_eq!(natural_cmp("abc", "ABD"), Ordering::Less);
        assert_eq!(natural_cmp("a", "ab"), Ordering::Less);
        assert_eq!(natural_cmp("img007", "img7"), Ordering::Less);
        assert_eq!(natural_cmp("v1.10", "v1.9"), Ordering::Greater);
        assert_ne!(natural_cmp("x", "X"), Ordering::Equal); // deterministic tiebreak
    }

    #[test]
    fn sorting_dirs_first() {
        let mut v = vec![
            Entry::new("zeta.txt", false),
            Entry::new("beta", true),
            Entry::new("Alpha.txt", false),
            Entry::new("alpha", true),
            Entry::new("doc10", false),
            Entry::new("doc2", false),
        ];
        sort_entries(&mut v);
        let names: Vec<_> = v.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["alpha", "beta", "Alpha.txt", "doc2", "doc10", "zeta.txt"]);
    }

    #[test]
    fn filtering() {
        assert!(matches_filter("readme.md", ""));
        assert!(matches_filter("readme.md", "read"));
        assert!(!matches_filter("readme.md", "xyz"));
        let mut hidden = Entry::new(".git", true);
        hidden.hidden = true;
        let v = vec![hidden, Entry::new("Cargo.toml", false), Entry::new("src", true)];
        assert_eq!(visible_indices(&v, false, ""), vec![1, 2]);
        assert_eq!(visible_indices(&v, true, ""), vec![0, 1, 2]);
        assert_eq!(visible_indices(&v, true, "CARGO"), vec![1]);
        assert_eq!(visible_indices(&v, false, "git"), Vec::<usize>::new());
    }

    #[test]
    fn path_joining() {
        assert_eq!(join_path(Path::new("C:\\"), "Users"), PathBuf::from("C:\\Users"));
        assert_eq!(join_path(Path::new("C:\\Users"), "v3nn7"), PathBuf::from("C:\\Users\\v3nn7"));
        assert_eq!(parent_dir(Path::new("C:\\Users\\v3nn7")), Some(PathBuf::from("C:\\Users")));
        assert_eq!(parent_dir(Path::new("C:\\Users")), Some(PathBuf::from("C:\\")));
        assert_eq!(parent_dir(Path::new("C:\\")), None);
    }

    #[test]
    fn fitting_text() {
        assert_eq!(fit("abc", 5), "abc  ");
        assert_eq!(fit("abcdef", 4), "abc…");
        assert_eq!(fit("abc", 0), "");
        assert_eq!(fit_right("7", 3), "  7");
        assert_eq!(str_width("日本"), 4);
        assert_eq!(str_width(&fit("日本語テキスト", 5)), 5);
    }

    #[test]
    fn dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(format_unix_utc(0), "1970-01-01 00:00");
        assert_eq!(format_unix_utc(951_782_400), "2000-02-29 00:00");
        assert_eq!(format_unix_utc(1_700_000_000), "2023-11-14 22:13");
        assert_eq!(filetime_to_unix(116_444_736_000_000_000), 0);
        assert_eq!(format_filetime(0), "");
    }

    #[test]
    fn exe_detection() {
        assert!(Entry::new("setup.EXE", false).is_exe());
        assert!(Entry::new("run.ps1", false).is_exe());
        assert!(!Entry::new("notes.txt", false).is_exe());
        assert!(!Entry::new("bin.exe", true).is_exe());
    }

    #[test]
    fn render_smoke() {
        let mut app = App::blank();
        app.cwd = Some(PathBuf::from("C:\\"));
        app.all = vec![Entry::new("dir", true), Entry::new("file.txt", false)];
        app.view = vec![0, 1];
        app.sel = 1;
        let frame = app.render(80, 10);
        assert!(frame.contains("file.txt"));
        app.handle(Key::Char('/'));
        app.handle(Key::Char('d'));
        app.handle(Key::Char('i'));
        assert_eq!(app.view, vec![0]);
        app.handle(Key::Esc);
        assert_eq!(app.view.len(), 2);
        app.handle(Key::Char('q'));
        assert!(app.quit);
        let _ = app.render(20, 3); // tiny terminal must not panic
    }

    /// Unique scratch dir under %TEMP%, removed on drop.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> TempDir {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let p = std::env::temp_dir().join(format!("ferris-explorer-test-{}-{}-{}", tag, std::process::id(), nanos));
            std::fs::create_dir_all(&p).unwrap();
            TempDir(p)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn type_str(app: &mut App, s: &str) {
        for c in s.chars() {
            app.handle(Key::Char(c));
        }
    }

    fn select(app: &mut App, name: &str) {
        app.sel = app.view.iter().position(|&i| app.all[i].name == name).expect("entry not listed");
    }

    #[test]
    fn name_validation() {
        assert!(validate_name("New folder").is_ok());
        assert!(validate_name("résumé 2024").is_ok());
        assert!(validate_name("con.d").is_err());
        assert!(validate_name("CON").is_err());
        assert!(validate_name("lpt1").is_err());
        assert!(validate_name("COM10").is_ok());
        assert!(validate_name("").is_err());
        assert!(validate_name("   ").is_err());
        assert!(validate_name("..").is_err());
        assert!(validate_name("a/b").is_err());
        assert!(validate_name("what?").is_err());
        assert!(validate_name("trail.").is_err());
        assert!(validate_name(&"x".repeat(256)).is_err());
    }

    #[test]
    fn clipboard_payload_is_nul_terminated_utf16() {
        assert_eq!(clipboard_payload(""), vec![0]);
        assert_eq!(clipboard_payload("C:\\"), vec![b'C' as u16, b':' as u16, b'\\' as u16, 0]);
        assert_eq!(clipboard_payload("🦀").len(), 3); // surrogate pair + NUL
    }

    #[test]
    fn bookmarks_layout() {
        let home = Path::new("Z:\\nonexistent\\user");
        let b = bookmark_list(home);
        let labels: Vec<_> = b.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(labels, ["Home", "Desktop", "Downloads", "Documents", "ferris-bar"]);
        assert_eq!(b[0].1, home);
        assert_eq!(b[2].1, home.join("Downloads"));
        assert_eq!(b[4].1, PathBuf::from("Z:\\nonexistent\\user\\.config\\ferris-bar"));
    }

    #[test]
    fn bookmarks_view_toggle_and_render() {
        let t = TempDir::new("bm");
        let mut app = App::new(t.0.clone());
        app.handle(Key::Char('b'));
        assert!(app.bookmarks && app.cwd.is_none());
        assert_eq!(app.view.len(), 5);
        let frame = app.render(100, 12);
        assert!(frame.contains("Bookmarks") && frame.contains("Downloads"));
        app.handle(Key::Char('D')); // delete is refused outside a folder
        assert!(app.prompt.is_none());
        app.handle(Key::Char('b'));
        assert!(!app.bookmarks);
        assert_eq!(app.cwd.as_deref(), Some(t.0.as_path()));
    }

    #[test]
    fn new_folder_prompt_flow() {
        let t = TempDir::new("mk");
        let mut app = App::new(t.0.clone());
        app.handle(Key::Char('n'));
        assert!(matches!(app.prompt, Some(Prompt::NewFolder(_))));
        type_str(&mut app, "qx"); // 'q' must not quit while typing
        app.handle(Key::Backspace);
        type_str(&mut app, "uux");
        let frame = app.render(80, 10);
        assert!(frame.contains("new folder"));
        app.handle(Key::Enter);
        assert!(!app.quit);
        assert!(app.prompt.is_none());
        assert!(t.0.join("quux").is_dir());
        assert_eq!(app.selected().map(|e| e.name.as_str()), Some("quux"));
        // duplicate and invalid names are rejected
        app.handle(Key::Char('n'));
        type_str(&mut app, "quux");
        app.handle(Key::Enter);
        assert!(app.status.as_ref().unwrap().1);
        app.handle(Key::Char('n'));
        type_str(&mut app, "bad|name");
        app.handle(Key::Enter);
        assert!(app.status.as_ref().unwrap().1);
        assert!(!t.0.join("bad|name").exists());
        // Esc cancels
        app.handle(Key::Char('n'));
        type_str(&mut app, "nope");
        app.handle(Key::Esc);
        assert!(app.prompt.is_none() && !app.quit);
        assert!(!t.0.join("nope").exists());
    }

    #[test]
    fn delete_file_and_empty_dir() {
        let t = TempDir::new("rm");
        std::fs::write(t.0.join("a.txt"), b"hi").unwrap();
        std::fs::create_dir(t.0.join("empty")).unwrap();
        let mut app = App::new(t.0.clone());
        select(&mut app, "a.txt");
        app.handle(Key::Char('D'));
        app.handle(Key::Char('n')); // anything but y cancels
        assert!(t.0.join("a.txt").exists());
        app.handle(Key::Char('D'));
        app.handle(Key::Char('y'));
        assert!(!t.0.join("a.txt").exists());
        select(&mut app, "empty");
        app.handle(Key::Char('D'));
        assert!(app.render(80, 10).contains("[y/N]"));
        app.handle(Key::Char('y'));
        assert!(!t.0.join("empty").exists());
        assert!(app.view.is_empty());
    }

    #[test]
    fn delete_non_empty_dir_needs_double_confirmation() {
        let t = TempDir::new("tree");
        let full = t.0.join("full");
        std::fs::create_dir_all(full.join("sub")).unwrap();
        std::fs::write(full.join("sub").join("f.txt"), b"x").unwrap();
        let mut app = App::new(t.0.clone());
        select(&mut app, "full");
        app.handle(Key::Char('D'));
        app.handle(Key::Char('y'));
        assert!(matches!(app.prompt, Some(Prompt::ConfirmTree { count: 1, .. })));
        assert!(full.exists());
        type_str(&mut app, "delete"); // wrong case does not count
        app.handle(Key::Enter);
        assert!(full.exists() && app.prompt.is_none());
        app.handle(Key::Char('D'));
        app.handle(Key::Char('y'));
        type_str(&mut app, "DEL");
        app.handle(Key::Esc);
        assert!(full.exists());
        app.handle(Key::Char('D'));
        app.handle(Key::Char('y'));
        type_str(&mut app, "DELETE");
        app.handle(Key::Enter);
        assert!(!full.exists());
    }

    #[test]
    fn refresh_picks_up_changes() {
        let t = TempDir::new("rf");
        let mut app = App::new(t.0.clone());
        assert!(app.view.is_empty());
        std::fs::write(t.0.join("new.txt"), b"").unwrap();
        app.handle(Key::F5);
        assert_eq!(app.view.len(), 1);
        std::fs::write(t.0.join("two.txt"), b"").unwrap();
        app.handle(Key::Char('r'));
        assert_eq!(app.view.len(), 2);
    }

    #[test]
    fn zip_helpers() {
        assert!(is_zip_file("archive.zip"));
        assert!(is_zip_file("ARCHIVE.ZIP"));
        assert!(is_zip_file("my.data.Zip"));
        assert!(!is_zip_file(".zip"));
        assert!(!is_zip_file("zip"));
        assert!(!is_zip_file("archive.tar.gz"));
        assert!(!is_zip_file("notes.txt"));

        let zip = Path::new(r"C:\tmp\foo.zip");
        let dest = Path::new(r"C:\tmp\foo");
        assert_eq!(
            extract_zip_args(zip, dest),
            vec!["-xf", r"C:\tmp\foo.zip", "-C", r"C:\tmp\foo"]
        );

        let out = Path::new(r"C:\tmp\src.zip");
        let parent = Path::new(r"C:\tmp");
        assert_eq!(
            pack_zip_args(out, parent, "src"),
            vec!["-a", "-cf", r"C:\tmp\src.zip", "-C", r"C:\tmp", "src"]
        );
    }

    #[test]
    fn unique_zip_dest_avoids_collisions() {
        let t = TempDir::new("uniq");
        let base_zip = t.0.join("bundle.zip");
        assert_eq!(unique_zip_dest(&base_zip), base_zip);
        std::fs::write(&base_zip, b"1").unwrap();
        let zip2 = t.0.join("bundle (2).zip");
        assert_eq!(unique_zip_dest(&base_zip), zip2);
        std::fs::write(&zip2, b"2").unwrap();
        assert_eq!(unique_zip_dest(&base_zip), t.0.join("bundle (3).zip"));

        let base_dir = t.0.join("my.folder");
        assert_eq!(unique_zip_dest(&base_dir), base_dir);
        std::fs::create_dir(&base_dir).unwrap();
        assert_eq!(unique_zip_dest(&base_dir), t.0.join("my.folder (2)"));
    }

    #[test]
    fn zip_pack_and_extract_roundtrip() {
        let t = TempDir::new("ziprt");
        let src = t.0.join("data");
        std::fs::create_dir_all(src.join("sub")).unwrap();
        std::fs::write(src.join("hello.txt"), b"hello world").unwrap();
        std::fs::write(src.join("sub").join("nested.txt"), b"nested").unwrap();

        let mut app = App::new(t.0.clone());
        select(&mut app, "data");
        app.handle(Key::Char('z'));
        let zip_path = t.0.join("data.zip");
        assert!(zip_path.is_file(), "status: {:?}", app.status);
        assert!(app.status.as_ref().is_some_and(|(m, err)| !err && m.contains("packed")));

        // Packing again must not overwrite data.zip; it creates data (2).zip
        select(&mut app, "data");
        app.handle(Key::Char('z'));
        assert!(t.0.join("data (2).zip").is_file());

        // Remove original folder and extract data.zip back
        std::fs::remove_dir_all(&src).unwrap();
        app.handle(Key::F5);
        select(&mut app, "data.zip");
        app.handle(Key::Char('x'));
        assert!(app.status.as_ref().is_some_and(|(m, err)| !err && m.contains("extracted")));
        assert_eq!(std::fs::read_to_string(t.0.join("data").join("data").join("hello.txt")).unwrap(), "hello world");
        assert_eq!(
            std::fs::read_to_string(t.0.join("data").join("data").join("sub").join("nested.txt")).unwrap(),
            "nested"
        );

        // `x` on a non-zip file reports an error
        select(&mut app, "data");
        app.handle(Key::Char('x'));
        assert!(app.status.as_ref().is_some_and(|(_, err)| *err));
    }
}
