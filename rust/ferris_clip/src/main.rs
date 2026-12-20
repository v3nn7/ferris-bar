//! ferris-clip: fast native Windows clipboard CLI.
//!
//! Zero external crates: std + raw Win32 (user32 / kernel32) FFI.
//!
//! Usage:
//!   ferris-clip get              print clipboard text (UTF-8)
//!   ferris-clip set [text...|-]  set clipboard text (stdin when `-` or no arg)
//!   ferris-clip hash             FNV-1a 64-bit hex of clipboard text
//!   ferris-clip stats [--json]   bytes, chars, lines, words, hash
//!   ferris-clip clear            empty the clipboard

use std::fmt;
use std::io::{self, Read, Write};
use std::process::ExitCode;

// ---------------------------------------------------------------------------
// Win32 FFI
// ---------------------------------------------------------------------------

#[allow(clippy::upper_case_acronyms)]
mod ffi {
    use std::ffi::c_void;

    pub type BOOL = i32;
    pub type UINT = u32;
    pub type HANDLE = *mut c_void;
    pub type HWND = *mut c_void;

    pub const CF_UNICODETEXT: UINT = 13;
    pub const GMEM_MOVEABLE: UINT = 0x0002;

    #[link(name = "user32")]
    extern "system" {
        pub fn OpenClipboard(hwnd: HWND) -> BOOL;
        pub fn CloseClipboard() -> BOOL;
        pub fn EmptyClipboard() -> BOOL;
        pub fn GetClipboardData(format: UINT) -> HANDLE;
        pub fn SetClipboardData(format: UINT, mem: HANDLE) -> HANDLE;
        pub fn IsClipboardFormatAvailable(format: UINT) -> BOOL;
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GlobalAlloc(flags: UINT, bytes: usize) -> HANDLE;
        pub fn GlobalLock(mem: HANDLE) -> *mut c_void;
        pub fn GlobalUnlock(mem: HANDLE) -> BOOL;
        pub fn GlobalFree(mem: HANDLE) -> HANDLE;
        pub fn GlobalSize(mem: HANDLE) -> usize;
        pub fn GetLastError() -> u32;
        pub fn Sleep(ms: u32);
    }
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug)]
enum ClipError {
    Open(u32),
    Empty(u32),
    Alloc(u32),
    Lock(u32),
    Set(u32),
    Io(io::Error),
    Usage(String),
}

impl fmt::Display for ClipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClipError::Open(e) => write!(f, "OpenClipboard failed (win32 error {e})"),
            ClipError::Empty(e) => write!(f, "EmptyClipboard failed (win32 error {e})"),
            ClipError::Alloc(e) => write!(f, "GlobalAlloc failed (win32 error {e})"),
            ClipError::Lock(e) => write!(f, "GlobalLock failed (win32 error {e})"),
            ClipError::Set(e) => write!(f, "SetClipboardData failed (win32 error {e})"),
            ClipError::Io(e) => write!(f, "I/O error: {e}"),
            ClipError::Usage(m) => write!(f, "{m}"),
        }
    }
}

impl From<io::Error> for ClipError {
    fn from(e: io::Error) -> Self {
        ClipError::Io(e)
    }
}

fn last_error() -> u32 {
    // SAFETY: GetLastError has no preconditions.
    unsafe { ffi::GetLastError() }
}

// ---------------------------------------------------------------------------
// RAII guards
// ---------------------------------------------------------------------------

/// Holds the clipboard open; closes it on drop. `!Send`/`!Sync` via raw ptr
/// marker because clipboard ownership is per-thread.
struct ClipboardGuard {
    _not_send: std::marker::PhantomData<*const ()>,
}

impl ClipboardGuard {
    /// Opens the clipboard, retrying briefly since other processes
    /// (clipboard managers, RDP) commonly hold it for a few ms.
    fn open() -> Result<Self, ClipError> {
        const ATTEMPTS: u32 = 20;
        let mut err = 0;
        for i in 0..ATTEMPTS {
            // SAFETY: null HWND associates the clipboard with the current task.
            if unsafe { ffi::OpenClipboard(std::ptr::null_mut()) } != 0 {
                return Ok(ClipboardGuard { _not_send: std::marker::PhantomData });
            }
            err = last_error();
            if i + 1 < ATTEMPTS {
                // SAFETY: trivially safe.
                unsafe { ffi::Sleep(5 + i * 2) };
            }
        }
        Err(ClipError::Open(err))
    }

    fn read_text(&self) -> Result<Option<String>, ClipError> {
        // SAFETY: clipboard is open (guaranteed by &self).
        unsafe {
            if ffi::IsClipboardFormatAvailable(ffi::CF_UNICODETEXT) == 0 {
                return Ok(None);
            }
            let h = ffi::GetClipboardData(ffi::CF_UNICODETEXT);
            if h.is_null() {
                return Ok(None);
            }
            // The clipboard owns `h`; we only lock/unlock it, never free it.
            let lock = GlobalLockGuard::lock(h)?;
            let size = ffi::GlobalSize(h);
            let bytes = std::slice::from_raw_parts(lock.ptr as *const u8, size);
            Ok(Some(utf16_bytes_until_nul(bytes)))
        }
    }

    fn empty(&self) -> Result<(), ClipError> {
        // SAFETY: clipboard is open.
        if unsafe { ffi::EmptyClipboard() } == 0 {
            return Err(ClipError::Empty(last_error()));
        }
        Ok(())
    }

    fn write_text(&self, text: &str) -> Result<(), ClipError> {
        let wide = encode_utf16_nul(text);
        let bytes = wide.len().checked_mul(2).ok_or(ClipError::Alloc(0))?;
        let mem = OwnedGlobal::alloc(bytes)?;
        {
            let lock = GlobalLockGuard::lock(mem.0)?;
            // SAFETY: allocation is at least `bytes` long, regions don't overlap,
            // and u16 alignment is satisfied by GlobalAlloc (8/16-byte aligned).
            unsafe {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), lock.ptr as *mut u16, wide.len());
            }
        } // unlocked here
        self.empty()?;
        // SAFETY: clipboard is open and owned by us after EmptyClipboard.
        let r = unsafe { ffi::SetClipboardData(ffi::CF_UNICODETEXT, mem.0) };
        if r.is_null() {
            return Err(ClipError::Set(last_error())); // `mem` dropped => freed
        }
        // Success: the system now owns the memory; do not free it.
        mem.into_raw();
        Ok(())
    }
}

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        // SAFETY: we successfully opened the clipboard in `open`.
        unsafe {
            ffi::CloseClipboard();
        }
    }
}

/// A movable global allocation we own until handed to the clipboard.
struct OwnedGlobal(ffi::HANDLE);

impl OwnedGlobal {
    fn alloc(bytes: usize) -> Result<Self, ClipError> {
        // SAFETY: valid flags; size > 0 (always includes the NUL terminator).
        let h = unsafe { ffi::GlobalAlloc(ffi::GMEM_MOVEABLE, bytes.max(2)) };
        if h.is_null() {
            Err(ClipError::Alloc(last_error()))
        } else {
            Ok(OwnedGlobal(h))
        }
    }

    fn into_raw(self) -> ffi::HANDLE {
        let h = self.0;
        std::mem::forget(self);
        h
    }
}

impl Drop for OwnedGlobal {
    fn drop(&mut self) {
        // SAFETY: we own the handle and it's not locked (lock guard is scoped).
        unsafe {
            ffi::GlobalFree(self.0);
        }
    }
}

/// Scoped GlobalLock/GlobalUnlock.
struct GlobalLockGuard {
    handle: ffi::HANDLE,
    ptr: *mut std::ffi::c_void,
}

impl GlobalLockGuard {
    fn lock(handle: ffi::HANDLE) -> Result<Self, ClipError> {
        // SAFETY: handle is a valid HGLOBAL supplied by the caller.
        let ptr = unsafe { ffi::GlobalLock(handle) };
        if ptr.is_null() {
            Err(ClipError::Lock(last_error()))
        } else {
            Ok(GlobalLockGuard { handle, ptr })
        }
    }
}

impl Drop for GlobalLockGuard {
    fn drop(&mut self) {
        // SAFETY: matched with the successful GlobalLock above.
        unsafe {
            ffi::GlobalUnlock(self.handle);
        }
    }
}

// ---------------------------------------------------------------------------
// Pure helpers (unit-tested)
// ---------------------------------------------------------------------------

/// Decodes native-endian UTF-16 bytes up to the first NUL (or end of slice),
/// lossily. Ignores a trailing odd byte and requires no `u16` alignment.
fn utf16_bytes_until_nul(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_ne_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

/// Decodes UTF-16 up to the first NUL (or end of slice), lossily.
#[cfg(test)]
fn utf16_until_nul(units: &[u16]) -> String {
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// Encodes to UTF-16 with a trailing NUL terminator.
fn encode_utf16_nul(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = Vec::with_capacity(s.len() + 1);
    v.extend(s.encode_utf16());
    v.push(0);
    v
}

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// FNV-1a 64-bit over the given bytes.
fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = FNV_OFFSET;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

#[derive(Debug, PartialEq, Eq)]
struct Stats {
    bytes: usize,
    chars: usize,
    lines: usize,
    words: usize,
    hash: u64,
}

fn compute_stats(s: &str) -> Stats {
    Stats {
        bytes: s.len(),
        chars: s.chars().count(),
        lines: s.lines().count(),
        words: s.split_whitespace().count(),
        hash: fnv1a64(s.as_bytes()),
    }
}

#[cfg(test)]
fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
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

fn format_stats(st: &Stats, json: bool) -> String {
    if json {
        format!(
            "{{\"bytes\":{},\"chars\":{},\"lines\":{},\"words\":{},\"fnv1a64\":\"{:016x}\"}}\n",
            st.bytes, st.chars, st.lines, st.words, st.hash
        )
    } else {
        format!(
            "bytes:  {}\nchars:  {}\nlines:  {}\nwords:  {}\nfnv1a:  {:016x}\n",
            st.bytes, st.chars, st.lines, st.words, st.hash
        )
    }
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Get,
    Set(Option<String>), // None => read stdin
    Hash,
    Stats { json: bool },
    Clear,
    Help,
}

const USAGE: &str = "\
ferris-clip - fast native Windows clipboard CLI

USAGE:
  ferris-clip get              print clipboard text (UTF-8)
  ferris-clip set [text...|-]  set clipboard text (stdin when '-' or no arg)
  ferris-clip hash             FNV-1a 64-bit hex of clipboard text
  ferris-clip stats [--json]   bytes, chars, lines, words, FNV-1a hash
  ferris-clip clear            empty the clipboard
";

fn parse_args(args: &[String]) -> Result<Command, ClipError> {
    let Some(cmd) = args.first() else {
        return Ok(Command::Help);
    };
    let rest = &args[1..];
    let no_extra = |c: Command| {
        if rest.is_empty() {
            Ok(c)
        } else {
            Err(ClipError::Usage(format!("unexpected argument: {}", rest[0])))
        }
    };
    match cmd.as_str() {
        "get" => no_extra(Command::Get),
        "hash" => no_extra(Command::Hash),
        "clear" => no_extra(Command::Clear),
        "stats" => match rest {
            [] => Ok(Command::Stats { json: false }),
            [f] if f == "--json" => Ok(Command::Stats { json: true }),
            _ => Err(ClipError::Usage(format!("unexpected argument: {}", rest[0]))),
        },
        "set" => match rest {
            [] => Ok(Command::Set(None)),
            [d] if d == "-" => Ok(Command::Set(None)),
            _ => Ok(Command::Set(Some(rest.join(" ")))),
        },
        "-h" | "--help" | "help" => Ok(Command::Help),
        other => Err(ClipError::Usage(format!("unknown command: {other}"))),
    }
}

fn read_clipboard() -> Result<String, ClipError> {
    let guard = ClipboardGuard::open()?;
    Ok(guard.read_text()?.unwrap_or_default())
}

fn write_out(s: &str) -> Result<(), ClipError> {
    let mut out = io::stdout().lock();
    match out.write_all(s.as_bytes()).and_then(|_| out.flush()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(e.into()),
    }
}

fn run(cmd: Command) -> Result<(), ClipError> {
    match cmd {
        Command::Help => write_out(USAGE),
        Command::Get => write_out(&read_clipboard()?),
        Command::Hash => write_out(&format!("{:016x}\n", fnv1a64(read_clipboard()?.as_bytes()))),
        Command::Stats { json } => write_out(&format_stats(&compute_stats(&read_clipboard()?), json)),
        Command::Clear => ClipboardGuard::open()?.empty(),
        Command::Set(text) => {
            let text = match text {
                Some(t) => t,
                None => {
                    let mut buf = Vec::new();
                    io::stdin().lock().read_to_end(&mut buf)?;
                    match String::from_utf8(buf) {
                        Ok(s) => s,
                        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
                    }
                }
            };
            ClipboardGuard::open()?.write_text(&text)
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = parse_args(&args).and_then(run);
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e @ ClipError::Usage(_)) => {
            eprintln!("ferris-clip: {e}\n\n{USAGE}");
            ExitCode::from(2)
        }
        Err(e) => {
            eprintln!("ferris-clip: {e}");
            ExitCode::FAILURE
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn fnv_known_vectors() {
        assert_eq!(fnv1a64(b""), 0xcbf29ce484222325);
        assert_eq!(fnv1a64(b"a"), 0xaf63dc4c8601ec8c);
        assert_eq!(fnv1a64(b"foobar"), 0x85944171f73967e8);
    }

    #[test]
    fn utf16_roundtrip_with_nul() {
        let s = "héllo 🦀 wörld";
        let w = encode_utf16_nul(s);
        assert_eq!(*w.last().unwrap(), 0);
        assert_eq!(utf16_until_nul(&w), s);
    }

    #[test]
    fn utf16_stops_at_first_nul_and_handles_missing_nul() {
        let w: Vec<u16> = "ab\0cd".encode_utf16().collect();
        assert_eq!(utf16_until_nul(&w), "ab");
        let w: Vec<u16> = "xyz".encode_utf16().collect();
        assert_eq!(utf16_until_nul(&w), "xyz");
        assert_eq!(utf16_until_nul(&[]), "");
    }

    #[test]
    fn utf16_lone_surrogate_is_lossy() {
        assert_eq!(utf16_until_nul(&[0x61, 0xD800, 0x62, 0]), "a\u{FFFD}b");
    }

    #[test]
    fn utf16_bytes_stops_at_nul_and_handles_odd_len() {
        let mut bytes: Vec<u8> = Vec::new();
        for u in "ab\0cd".encode_utf16() {
            bytes.extend_from_slice(&u.to_ne_bytes());
        }
        assert_eq!(utf16_bytes_until_nul(&bytes), "ab");

        let mut odd: Vec<u8> = Vec::new();
        for u in "xy".encode_utf16() {
            odd.extend_from_slice(&u.to_ne_bytes());
        }
        odd.push(0x42);
        assert_eq!(utf16_bytes_until_nul(&odd), "xy");
    }

    #[test]
    fn stats_basic() {
        let st = compute_stats("hello world\r\nfoo 🦀\n");
        assert_eq!(st.bytes, 22);
        assert_eq!(st.chars, 19);
        assert_eq!(st.lines, 2);
        assert_eq!(st.words, 4);
        assert_eq!(st.hash, fnv1a64("hello world\r\nfoo 🦀\n".as_bytes()));
    }

    #[test]
    fn stats_empty() {
        let st = compute_stats("");
        assert_eq!((st.bytes, st.chars, st.lines, st.words), (0, 0, 0, 0));
        assert_eq!(st.hash, FNV_OFFSET);
    }

    #[test]
    fn stats_json_format() {
        let out = format_stats(&compute_stats("a"), true);
        assert_eq!(
            out,
            "{\"bytes\":1,\"chars\":1,\"lines\":1,\"words\":1,\"fnv1a64\":\"af63dc4c8601ec8c\"}\n"
        );
    }

    #[test]
    fn json_escape_controls() {
        assert_eq!(json_escape("a\"b\\c\n\x01"), "a\\\"b\\\\c\\n\\u0001");
    }

    #[test]
    fn parse_commands() {
        assert_eq!(parse_args(&a(&[])).unwrap(), Command::Help);
        assert_eq!(parse_args(&a(&["get"])).unwrap(), Command::Get);
        assert_eq!(parse_args(&a(&["hash"])).unwrap(), Command::Hash);
        assert_eq!(parse_args(&a(&["clear"])).unwrap(), Command::Clear);
        assert_eq!(parse_args(&a(&["stats"])).unwrap(), Command::Stats { json: false });
        assert_eq!(parse_args(&a(&["stats", "--json"])).unwrap(), Command::Stats { json: true });
        assert_eq!(parse_args(&a(&["set"])).unwrap(), Command::Set(None));
        assert_eq!(parse_args(&a(&["set", "-"])).unwrap(), Command::Set(None));
        assert_eq!(
            parse_args(&a(&["set", "hello", "world"])).unwrap(),
            Command::Set(Some("hello world".into()))
        );
    }

    #[test]
    fn parse_errors() {
        assert!(matches!(parse_args(&a(&["bogus"])), Err(ClipError::Usage(_))));
        assert!(matches!(parse_args(&a(&["get", "x"])), Err(ClipError::Usage(_))));
        assert!(matches!(parse_args(&a(&["stats", "--xml"])), Err(ClipError::Usage(_))));
    }

    /// Touches the real system clipboard; run with `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn clipboard_roundtrip() {
        let original = read_clipboard().unwrap_or_default();
        let probe = "ferris-clip ✓ 🦀 roundtrip\r\nline2";
        ClipboardGuard::open().unwrap().write_text(probe).unwrap();
        assert_eq!(read_clipboard().unwrap(), probe);
        ClipboardGuard::open().unwrap().write_text(&original).unwrap();
    }
}
